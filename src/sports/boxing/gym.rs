//! Los tres retos de boxeo sin pantalla: el saco, las pelotas que hay que esquivar y las manoplas.
//! `Gym::advance` deja en `events` lo que ha pasado.

use bevy::prelude::*;

use super::bout::{Blow, Kind, blow_of};
use crate::motion::{Side, Source, Swing};
use crate::sports::tennis::ai::{Luck, mix};
use crate::training::Drill;

const STEP: f32 = 1.0 / 120.0;
/// Segundos de saco y de manoplas.
const BAGS: f32 = 60.0;
const PADS: f32 = 50.0;
/// Lo que tarda en poder salir el siguiente puño.
const PACE: f32 = 0.22;
/// Golpes más juntos que esto encadenan.
const CHAIN: f32 = 0.62;
/// Fallos que se perdonan esquivando, y pelotas que hay como mucho.
pub const LIVES: u32 = 3;
const BALLS: u32 = 90;
/// Con esto ya se está inclinado.
const LEAN: f32 = 0.35;
/// De golpe rapidísimo a la manopla: vale doble.
const QUICK: f32 = 0.42;

/// Una pelota de espuma de camino a la cabeza.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    /// Por dónde llega: −1 a su izquierda, 1 a su derecha y 0 al centro.
    pub side: f32,
    pub born: f32,
    pub due: f32,
}

/// Una manopla encendida.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub side: Side,
    pub red: bool,
    pub since: f32,
    pub until: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Punch(Blow, f32),
    /// Le da al saco: daño de 0 a 1 y golpes encadenados.
    Bag(Blow, f32, u32),
    Broken(u32),
    Throw(f32),
    Dodged(f32),
    Bonk(f32),
    Light(Cue),
    Mitt { side: Side, points: u32 },
    /// Ha tocado la roja.
    Wrong(Side),
    /// Se apaga sin que nadie la toque.
    Off(Cue),
}

pub struct Gym {
    pub drill: Drill,
    pub clock: f32,
    left: f32,
    pub mark: u32,
    pub row: u32,
    luck: Luck,
    // ---- Puños
    last: Option<(Side, f32)>,
    free: f32,
    flying: Option<(Blow, f32, Option<Cue>)>,
    chain: (u32, f32),
    // ---- Saco: lo que aguanta y lo que le queda; hasta cuándo no hay
    pub full: f32,
    pub sand: f32,
    pub hung: f32,
    // ---- Pelotas
    pub balls: Vec<Ball>,
    pub thrown: u32,
    pub lives: u32,
    next: f32,
    pub lean: f32,
    leaned: f32,
    stiff: f32,
    // ---- Manoplas
    pub cue: Option<Cue>,
    cues: u32,
    /// La cabeza de la CPU: lo que ha decidido para lo que viene.
    mind: Option<(f32, f32)>,
    pub events: Vec<News>,
}

impl Gym {
    pub fn new(drill: Drill, seed: u64) -> Self {
        let full = toughness(0);
        Self {
            drill, clock: 0.0, left: 0.0, mark: 0, row: 0, luck: Luck::new(seed), last: None, free: 0.0, flying: None, chain: (0, -9.0), full, sand: full, hung: 0.6, balls: vec![], thrown: 0, lives: LIVES, next: 1.4, lean: 0.0, leaned: 0.0, stiff: 0.0, cue: None,
            cues: 0, mind: None, events: vec![],
        }
    }

    /// Segundos que quedan; en las pelotas no hay reloj.
    pub fn time(&self) -> Option<f32> {
        match self.drill {
            Drill::HeavyBag => Some((BAGS - self.clock).max(0.0)),
            Drill::Mitts => Some((PADS - self.clock).max(0.0)),
            _ => None,
        }
    }

    pub fn over(&self) -> bool {
        self.time() == Some(0.0) || self.lives == 0 || self.thrown >= BALLS && self.balls.is_empty()
    }

    /// Golpes seguidos sin parar.
    pub fn chain(&self) -> u32 {
        if self.clock - self.chain.1 < CHAIN + 0.1 { self.chain.0 } else { 0 }
    }

    pub fn swing(&mut self, s: &Swing, source: Source) {
        if self.drill == Drill::Dodging || self.over() || self.clock < self.free {
            return;
        }
        let now = self.clock;
        let mut blow = blow_of(s, source, self.last.map(|l| (l.0, now - l.1)), 0.0);
        let cue = self.cue.filter(|c| self.drill == Drill::Mitts && now >= c.since);
        if let Some(c) = cue {
            // La mano la pone el juego: lo que cuenta es dar a tiempo, y a la que toca.
            blow = Blow { kind: if blow.kind == Kind::Body { Kind::Jab } else { blow.kind }, hand: c.side, ..blow };
        }
        let wait = (blow.kind.lead() - s.ago.clamp(0.0, 0.08)).max(0.07);
        self.last = Some((blow.hand, now));
        self.free = now + PACE;
        self.flying = Some((blow, now + wait, cue));
        self.events.push(News::Punch(blow, wait));
        if cue.is_some() {
            // Ya está decidido: no se apaga por el camino.
            self.cue = None;
        } else if self.drill == Drill::Mitts {
            // Al aire: se pierde un instante.
            self.free = now + 0.45;
            self.row = 0;
        }
    }

    /// Cintura de una persona: como en el combate, nadie se queda a vivir inclinado.
    pub fn stance(&mut self, lean: f32) {
        let now = self.clock;
        let want = if lean.abs() > LEAN { lean.signum() } else { 0.0 };
        if want == 0.0 || want == -self.lean {
            if self.lean != 0.0 && want == 0.0 { self.stiff = now + 0.10 }
            (self.lean, self.leaned) = (want, now);
        } else if self.lean == want {
            if now - self.leaned > 0.95 { (self.lean, self.stiff) = (0.0, now + 0.45) }
        } else if now > self.stiff {
            (self.lean, self.leaned) = (want, now);
        }
    }

    pub fn advance(&mut self, dt: f32) {
        self.left += dt;
        while self.left >= STEP && !self.over() {
            self.left -= STEP;
            self.clock += STEP;
            if let Some((blow, at, cue)) = self.flying && self.clock >= at {
                self.flying = None;
                self.land(blow, cue);
            }
            match self.drill {
                Drill::Dodging => self.rain(),
                Drill::Mitts => self.lights(),
                _ => {}
            }
        }
    }

    fn land(&mut self, blow: Blow, cue: Option<Cue>) {
        let now = self.clock;
        if self.drill == Drill::HeavyBag {
            if now < self.hung {
                return;
            }
            self.chain = (if now - self.chain.1 < CHAIN { self.chain.0 + 1 } else { 1 }, now);
            // Sin parar, cada golpe hace más daño.
            let harm = sting(blow) * mix(1.0, 1.7, (self.chain.0 as f32 / 12.0).min(1.0));
            self.sand -= harm;
            self.events.push(News::Bag(blow, (harm / 12.0).min(1.0), self.chain.0));
            if self.sand <= 0.0 {
                self.mark += 1;
                self.full = toughness(self.mark);
                (self.sand, self.hung) = (self.full, now + 0.55);
                self.chain.1 = now + 0.55;
                self.events.push(News::Broken(self.mark));
            }
            return;
        }
        let Some(c) = cue else { return };
        if c.red {
            self.row = 0;
            self.mark = self.mark.saturating_sub(2);
            self.free = now + 0.8;
            self.events.push(News::Wrong(c.side));
        } else {
            self.row += 1;
            let points = if now - blow.kind.lead() - c.since < QUICK { 2 } else { 1 };
            self.mark += points;
            self.events.push(News::Mitt { side: c.side, points });
        }
        self.next = now + mix(0.22, 0.50, self.luck.unit());
    }

    /// Segundos entre pelota y pelota, y lo que tardan en llegar.
    fn storm(k: u32) -> (f32, f32) {
        let hard = (k as f32 / 50.0).min(1.0);
        (mix(1.45, 0.55, hard.powf(0.7)), mix(1.15, 0.48, hard))
    }

    fn rain(&mut self) {
        let now = self.clock;
        if now >= self.next && self.thrown < BALLS {
            let (gap, fly) = Self::storm(self.thrown);
            let r = self.luck.unit();
            // Al centro valen los dos lados; al principio, casi todas van a uno.
            let centre = mix(0.10, 0.30, (self.thrown as f32 / 30.0).min(1.0));
            let side = if r < centre { 0.0 } else if r < centre + (1.0 - centre) / 2.0 { -1.0 } else { 1.0 };
            self.balls.push(Ball { side, born: now, due: now + fly });
            self.events.push(News::Throw(side));
            self.thrown += 1;
            self.next = now + gap * mix(0.88, 1.12, self.luck.unit());
        }
        while let Some(b) = self.balls.first().copied().filter(|b| now >= b.due) {
            self.balls.remove(0);
            self.mind = None;
            if self.lean != 0.0 && self.lean != b.side {
                self.mark += 1;
                self.row += 1;
                self.events.push(News::Dodged(b.side));
            } else {
                self.row = 0;
                self.lives -= 1;
                self.events.push(News::Bonk(b.side));
                if self.lives == 0 {
                    return;
                }
            }
        }
    }

    fn lights(&mut self) {
        let now = self.clock;
        if let Some(c) = self.cue {
            if now >= c.until {
                self.cue = None;
                self.mind = None;
                if !c.red { self.row = 0 }
                self.next = now + mix(0.25, 0.60, self.luck.unit());
                self.events.push(News::Off(c));
            }
            return;
        }
        if now < self.next || self.flying.is_some() {
            return;
        }
        self.cues += 1;
        let hard = (now / PADS).min(1.0);
        // Nunca empieza por una roja, ni salen casi siempre.
        let red = self.cues > 3 && self.luck.unit() < mix(0.18, 0.34, hard);
        let side = if self.luck.unit() < 0.5 { Side::Left } else { Side::Right };
        let c = Cue { side, red, since: now, until: now + if red { 0.75 } else { mix(1.25, 0.70, hard) } };
        self.cue = Some(c);
        self.mind = None;
        self.events.push(News::Light(c));
    }

    /// Lo que hace la CPU cuando le toca a ella. `k`, de 0 a 1, lo bien que juega.
    pub fn automatic(&mut self, k: f32) {
        let now = self.clock;
        match self.drill {
            Drill::HeavyBag => {
                if now >= self.free + mix(0.35, 0.02, k) && now > self.hung - 0.1 {
                    let hook = self.luck.unit() < 0.3;
                    self.swing(&Swing::new(mix(0.6, 1.0, k)).side(if hook { 0.8 } else { 0.0 }), Source::Sensors);
                }
            }
            Drill::Dodging => {
                let Some(b) = self.balls.first().copied() else { return self.stance(0.0) };
                let (react, way) = *self.mind.get_or_insert_with(|| {
                    let slip = self.luck.unit() < mix(0.10, 0.015, k);
                    let good = if b.side != 0.0 { -b.side } else if self.luck.unit() < 0.5 { 1.0 } else { -1.0 };
                    (mix(0.42, 0.20, k) + 0.06 * self.luck.gauss(), if slip { -good } else { good })
                });
                let on = now > b.born + react && b.due - now < 0.55;
                self.stance(if on { way } else { 0.0 });
            }
            _ => {
                let Some(c) = self.cue else { return };
                let (react, fooled) = *self.mind.get_or_insert_with(|| (mix(0.55, 0.24, k) + 0.07 * self.luck.gauss(), f32::from(self.luck.unit() < mix(0.25, 0.03, k))));
                if now > c.since + react.max(0.15) && (!c.red || fooled > 0.5) {
                    self.swing(&Swing::new(0.8), Source::Sensors);
                }
            }
        }
    }
}

/// Lo que duele un golpe al saco.
fn sting(b: Blow) -> f32 {
    b.force * match b.kind {
        Kind::Jab => 4.5,
        Kind::Body => 4.8,
        Kind::Hook => 5.6,
        Kind::Upper => 5.8,
    }
}

/// Arena que lleva el saco número `k`.
fn toughness(k: u32) -> f32 {
    24.0 + 5.5 * k as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Alguien que juega: segundos entre golpes, lo que tarda en ver las cosas y lo que se equivoca.
    #[derive(Clone, Copy)]
    struct Hand {
        pause: f32,
        power: f32,
        react: f32,
        wobble: f32,
        slip: f32,
    }

    const KID: Hand = Hand { pause: 0.50, power: 0.5, react: 0.62, wobble: 0.13, slip: 0.07 };
    const ADULT: Hand = Hand { pause: 0.33, power: 0.85, react: 0.42, wobble: 0.08, slip: 0.025 };
    const EXPERT: Hand = Hand { pause: 0.235, power: 1.1, react: 0.27, wobble: 0.04, slip: 0.004 };

    fn run(d: Drill, h: Hand, seed: u64) -> (f32, f32) {
        let mut g = Gym::new(d, seed);
        let mut luck = Luck::new(seed * 31 + 7);
        let (mut next, mut plan): (f32, Option<(f32, f32, f32)>) = (0.8, None);
        while !g.over() {
            let now = g.clock;
            match d {
                Drill::HeavyBag => if now > next {
                    g.swing(&Swing::new(h.power).side(if luck.unit() < 0.25 { 0.8 } else { 0.0 }), Source::Sensors);
                    // El brazo se cansa.
                    next = now + h.pause * (1.0 + 0.25 * now / BAGS) + h.wobble * 0.4 * luck.gauss();
                },
                Drill::Dodging => match g.balls.first() {
                    Some(b) => {
                        let p = plan.filter(|p| p.0 == b.born).unwrap_or_else(|| {
                            let good = if b.side != 0.0 { -b.side } else { 1.0 };
                            (b.born, h.react + h.wobble * luck.gauss(), if luck.unit() < h.slip { -good } else { good })
                        });
                        plan = Some(p);
                        g.stance(if now > b.born + p.1 && b.due - now < 0.6 { p.2 } else { 0.0 });
                    }
                    None => g.stance(0.0),
                },
                _ => if let Some(c) = g.cue {
                    let p = plan.filter(|p| p.0 == c.since).unwrap_or_else(|| (c.since, h.react * 1.05 + h.wobble * luck.gauss(), if luck.unit() < h.slip * 3.0 { 1.0 } else { 0.0 }));
                    plan = Some(p);
                    if now > c.since + p.1 && (!c.red || p.2 > 0.5) { g.swing(&Swing::new(h.power), Source::Sensors) }
                },
            }
            g.advance(1.0 / 60.0);
            g.events.clear();
        }
        (g.mark as f32, g.clock)
    }

    /// El niño saca bronce a la primera, quien se maneja plata u oro, y el platino existe.
    #[test]
    fn medals_match_the_fists() {
        let mut wrong = vec![];
        for d in [Drill::HeavyBag, Drill::Dodging, Drill::Mitts] {
            let all = [KID, ADULT, EXPERT].map(|h| {
                let mut v: Vec<(f32, f32)> = (1..40).map(|s| run(d, h, s * 13)).collect();
                v.sort_by(|a, b| a.0.total_cmp(&b.0));
                v
            });
            println!("{d:?}: {:?}", all.iter().map(|v| [v[0], v[10], v[19], v[29], v[38]]).collect::<Vec<_>>());
            let mid = |k: usize| all[k][19];
            if d.medal(mid(0).0) != 1 { wrong.push(format!("{d:?}: niño {:?}", mid(0))) }
            if !((2..=3).contains(&d.medal(mid(1).0))) { wrong.push(format!("{d:?}: {:?}", mid(1))) }
            if !(d.medal(mid(2).0) >= 3 && d.medal(all[2][38].0) == 4) { wrong.push(format!("{d:?}: {:?} {:?}", mid(2), all[2][38])) }
            if !(all.iter().flatten().all(|m| (3.0..95.0).contains(&m.1))) { wrong.push(format!("{d:?}")) }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn standing_still_ends_and_the_cpu_does_well() {
        for d in [Drill::HeavyBag, Drill::Dodging, Drill::Mitts] {
            let mut g = Gym::new(d, 3);
            while !g.over() { g.advance(0.05) }
            assert!(g.mark == 0 && g.clock < 70.0);
            let mut g = Gym::new(d, 3);
            while !g.over() {
                g.automatic(0.86);
                g.advance(1.0 / 60.0);
            }
            assert!(d.medal(g.mark as f32) >= 1, "{d:?}: {}", g.mark);
        }
    }

    #[test]
    fn red_mitts_cost_and_quick_hits_pay_double() {
        let mut g = Gym::new(Drill::Mitts, 9);
        while g.cue.is_none() { g.advance(STEP) }
        g.advance(0.05);
        g.swing(&Swing::new(0.8), Source::Touch);
        g.advance(0.3);
        assert_eq!((g.mark, g.row), (2, 1));
        while g.cue.is_none_or(|c| !c.red) { g.advance(STEP) }
        g.row = 4;
        g.swing(&Swing::new(0.8), Source::Touch);
        g.advance(0.3);
        assert_eq!((g.mark, g.row), (0, 0));
    }

    #[test]
    fn leaning_the_right_way_dodges() {
        for (lean, lost) in [(-1.0, 1.0), (1.0, -1.0)] {
            let mut g = Gym::new(Drill::Dodging, 1);
            g.next = 99.0;
            g.balls = vec![Ball { side: 1.0, born: 0.0, due: 0.5 }];
            g.advance(0.2);
            g.stance(lean);
            g.advance(0.4);
            assert_eq!((g.mark, g.lives), if lost > 0.0 { (1, LIVES) } else { (0, LIVES - 1) });
        }
    }
}
