//! El duelo, sin pantalla: dos esgrimistas en una línea, cortes, guardias, aguante y empujones hasta
//! que uno se va al agua. `Bout::advance` deja en `events` lo que ha pasado.

use bevy::prelude::*;

use super::rules::*;
use crate::motion::Swing;
use crate::sports::tennis::ai::{Luck, mix};

/// Lo buena que es la CPU y lo que se perdona, en fácil, medio y difícil.
pub const SKILLS: [f32; 3] = [0.45, 0.50, 0.68];
pub const LEVELS: [f32; 3] = [0.10, 0.20, 0.30];
pub const CHAMPION: f32 = 0.72;

/// Paso de la simulación.
pub const STEP: f32 = 1.0 / 120.0;
/// Borde de la tarima y distancia de combate.
pub const EDGE: f32 = 3.25;
pub const GAP: f32 = 1.32;
/// Asaltos para ganar.
pub const WINS: u8 = 2;
/// Del gesto al impacto.
pub const REACH: f32 = 0.17;
/// Lo que se tarda en poder volver a cortar.
const AGAIN: f32 = 0.40;
/// Desde aquí los golpes empujan más: nadie se queda bailando.
pub const HURRY: f32 = 40.0;
/// Y aquí se acaba: pierde quien esté más cerca del borde.
pub const LIMIT: f32 = 80.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// Saludo del asalto (1, 2 o 3) y «¡En guardia!».
    Round(u8),
    Go,
    /// La CPU arma un corte: se verá venir `secs` segundos.
    Wind { who: usize, dir: u8, secs: f32 },
    /// Cambia de idea a mitad: era una finta.
    Feint { who: usize, dir: u8 },
    Strike { who: usize, dir: u8, wait: f32 },
    /// Corte que entra. `counter`: pilló al otro armando el suyo o aturdido.
    Hit { who: usize, dir: u8, push: f32, counter: bool },
    Blocked { who: usize, by: usize, dir: u8 },
    Clash,
    /// Sin aguante: el corte sale flojo o la guardia se cae.
    Tired(usize),
    /// Un pie fuera: se tambalea en el borde.
    Edge(usize),
    Fall { who: usize, by: usize },
    /// Se acabó el tiempo del asalto: gana quien está más centrado.
    Time(usize),
    Over(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Saludo, hasta este momento.
    Salute(f32),
    Fight,
    /// Uno en el agua, hasta este momento.
    Down(f32),
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Free,
    /// Armando un corte que saldrá en `at`.
    Wind { dir: u8, at: f32 },
    /// Corte lanzado, con el impacto en `at`.
    Cut { dir: u8, line: Vec2, at: f32, force: f32 },
    /// Recogiendo el brazo.
    Back(f32),
    /// Aturdido.
    Daze(f32),
}

#[derive(Clone, Debug)]
pub struct Fighter {
    /// Sitio en la línea: el borde propio es positivo para el 0 y negativo para el 1.
    pub at: f32,
    pub v: f32,
    pub human: bool,
    pub skill: f32,
    pub doing: Move,
    /// Línea de la hoja, vista desde su espalda, si está en guardia.
    pub guard: Option<Vec2>,
    pub stamina: f32,
    /// Guardia rota por cansancio, hasta que recupere un poco.
    pub spent: bool,
    pub wins: u8,
    /// Para las insignias: golpes recibidos y paradas seguidas.
    pub hurt: u32,
    /// Asaltos ganados sin recibir un golpe.
    pub clean: u32,
    fresh: bool,
    pub blocks: u32,
    pub best_blocks: u32,
    pub hits: u32,
    /// Lo último que ha intentado, y cuántas veces seguidas.
    habit: (u8, u32),
    /// Cabeza de la CPU: hasta cuándo dura lo que está haciendo.
    think: f32,
    feint: bool,
    warned: bool,
}

/// Hacia dónde queda el borde propio.
pub fn end(i: usize) -> f32 {
    if i == 0 { 1.0 } else { -1.0 }
}

impl Fighter {
    pub fn new(i: usize, human: bool, skill: f32) -> Self {
        Self {
            at: end(i) * GAP / 2.0, v: 0.0, human, skill, doing: Move::Free, guard: None, stamina: 1.0, spent: false, wins: 0, hurt: 0, clean: 0, fresh: true, blocks: 0, best_blocks: 0, hits: 0, habit: (9, 0), think: 0.0, feint: false,
            warned: false,
        }
    }

    pub fn dazed(&self) -> bool {
        matches!(self.doing, Move::Daze(_))
    }

    /// Lo que le queda hasta su borde.
    pub fn room(&self, i: usize) -> f32 {
        EDGE - self.at * end(i)
    }
}

pub struct Bout {
    pub clock: f32,
    left: f32,
    pub stage: Stage,
    pub round: u8,
    pub since: f32,
    pub men: [Fighter; 2],
    /// Lo que se le perdona a cada uno.
    pub level: [Tuning; 2],
    luck: Luck,
    /// Asaltos que ha ganado cada uno en menos de diez segundos.
    pub quick: [u32; 2],
    pub splashes: [u32; 2],
    pub events: Vec<News>,
}

impl Bout {
    /// `level`, de 0 a 1, lo que se perdona a la gente; `skill`, lo buena que es cada CPU.
    pub fn new(human: [bool; 2], skill: [f32; 2], level: f32, seed: u64) -> Self {
        let men = std::array::from_fn(|i| Fighter::new(i, human[i], skill[i]));
        let mut b = Self { clock: 0.0, left: 0.0, stage: Stage::Salute(0.0), round: 0, since: 0.0, men, level: [Tuning::level(level); 2], luck: Luck::new(seed), quick: [0; 2], splashes: [0; 2], events: vec![] };
        b.salute();
        b
    }

    fn salute(&mut self) {
        self.round += 1;
        for (i, m) in self.men.iter_mut().enumerate() {
            (m.at, m.v, m.doing, m.guard, m.stamina, m.spent, m.habit, m.warned, m.fresh) = (end(i) * GAP / 2.0, 0.0, Move::Free, None, 1.0, false, (9, 0), false, true);
        }
        self.stage = Stage::Salute(self.clock + if self.round == 1 { 1.6 } else { 2.0 });
        self.events.push(News::Round(self.round));
    }

    /// Segundos de asalto.
    pub fn time(&self) -> f32 {
        if self.stage == Stage::Fight { self.clock - self.since } else { 0.0 }
    }

    /// Guardia de una persona: la línea de su hoja mientras mantiene el botón.
    pub fn guard(&mut self, i: usize, line: Option<Vec2>) {
        let free = matches!(self.men[i].doing, Move::Free | Move::Back(_));
        let m = &mut self.men[i];
        if m.human {
            m.guard = line.filter(|_| free && !m.spent);
        }
    }

    /// Corte de una persona.
    pub fn swing(&mut self, i: usize, s: &Swing) {
        if self.stage != Stage::Fight || self.men[i].doing != Move::Free || !self.men[i].human {
            return;
        }
        let (dir, line) = cut_of(s);
        self.cut(i, dir, line, mix(0.75, 1.15, (s.power / 1.1).clamp(0.0, 1.0)), (REACH - s.ago.clamp(0.0, 0.09)).max(0.08));
    }

    fn cut(&mut self, i: usize, dir: u8, line: Vec2, force: f32, wait: f32) {
        let m = &mut self.men[i];
        let weak = m.stamina < 0.15;
        m.stamina = (m.stamina - 0.15).max(0.0);
        m.habit = if m.habit.0 == dir { (dir, m.habit.1 + 1) } else { (dir, 1) };
        (m.guard, m.doing) = (None, Move::Cut { dir, line, at: self.clock + wait, force: if weak { force * 0.45 } else { force } });
        self.events.push(News::Strike { who: i, dir, wait });
        if weak {
            self.events.push(News::Tired(i));
        }
    }

    pub fn advance(&mut self, dt: f32) {
        self.left += dt;
        while self.left >= STEP && self.stage != Stage::Over {
            self.left -= STEP;
            self.tick();
        }
    }

    fn tick(&mut self) {
        self.clock += STEP;
        self.slide();
        match self.stage {
            Stage::Salute(until) if self.clock >= until => {
                (self.stage, self.since) = (Stage::Fight, self.clock);
                for m in &mut self.men {
                    m.think = self.clock + mix(1.1, 0.5, m.skill);
                }
                self.events.push(News::Go);
            }
            Stage::Fight => self.fight(),
            Stage::Down(until) if self.clock >= until => match (0..2).find(|i| self.men[*i].wins >= WINS) {
                Some(w) => {
                    self.stage = Stage::Over;
                    self.events.push(News::Over(w));
                }
                None => self.salute(),
            },
            _ => {}
        }
    }

    /// Los empujones resbalan y el otro avanza para no perder la distancia.
    fn slide(&mut self) {
        for m in &mut self.men {
            m.at += m.v * STEP;
            m.v *= (-STEP * 7.0).exp();
        }
        if self.stage != Stage::Fight {
            return;
        }
        let apart = self.men[0].at - self.men[1].at;
        let step = (apart - GAP).clamp(-2.4 * STEP, 1.9 * STEP);
        // Avanza quien no va para atrás; si los dos están quietos, a medias.
        let back = [self.men[0].v > 0.15, self.men[1].v < -0.15];
        let k = match back {
            [true, false] => 0.0,
            [false, true] => 1.0,
            _ => 0.5,
        };
        self.men[0].at -= step * k;
        self.men[1].at += step * (1.0 - k);
    }

    fn fight(&mut self) {
        let now = self.clock;
        for i in 0..2 {
            let m = &mut self.men[i];
            if let Move::Back(until) | Move::Daze(until) = m.doing && now >= until {
                m.doing = Move::Free;
            }
            // Atacar y aguantar cansan; quieto se recupera.
            let rate = if m.guard.is_some() { -0.07 } else if m.dazed() { 0.06 } else { 0.17 };
            m.stamina = (m.stamina + rate * STEP).clamp(0.0, 1.0);
            if m.guard.is_some() && m.stamina <= 0.0 {
                (m.guard, m.spent) = (None, true);
                self.events.push(News::Tired(i));
            }
            if m.spent && m.stamina > 0.22 {
                m.spent = false;
            }
        }
        (0..2).filter(|i| !self.men[*i].human).collect::<Vec<_>>().into_iter().for_each(|i| self.mind(i));
        self.land();
        for i in 0..2 {
            let room = self.men[i].room(i);
            if room < 0.0 {
                self.fall(i);
                return;
            }
            let near = room < 0.55;
            if near && !self.men[i].warned {
                self.events.push(News::Edge(i));
            }
            self.men[i].warned = near || self.men[i].warned && room < 0.9;
        }
        if now - self.since > LIMIT {
            let loser = usize::from(self.men[1].room(1) < self.men[0].room(0));
            self.events.push(News::Time(1 - loser));
            self.fall(loser);
        }
    }

    /// Impactos que tocan ahora.
    fn land(&mut self) {
        let now = self.clock;
        let cut = |m: &Fighter| if let Move::Cut { dir, line, at, force } = m.doing { Some((dir, line, at, force)) } else { None };
        let both = [cut(&self.men[0]), cut(&self.men[1])];
        // Los dos a la vez y cruzados: chocan las hojas.
        if let [Some(a), Some(b)] = both && (a.2 - b.2).abs() < 0.10 && now >= a.2.min(b.2) {
            for i in 0..2 {
                self.men[i].v += end(i) * 1.6;
                self.men[i].doing = Move::Back(now + 0.35);
            }
            self.events.push(News::Clash);
            return;
        }
        for i in 0..2 {
            let Some((dir, line, at, force)) = both[i] else { continue };
            if now < at {
                continue;
            }
            self.men[i].doing = Move::Back(now + AGAIN - REACH);
            self.touch(i, dir, line, force);
        }
    }

    fn touch(&mut self, i: usize, dir: u8, line: Vec2, force: f32) {
        let (now, foe) = (self.clock, 1 - i);
        let need = if self.men[foe].human { self.level[foe].cross } else { 0.60 };
        let stopped = self.men[foe].guard.is_some_and(|g| crossing(g, mirror(line)) > need);
        if stopped {
            // Cuenta lo que se le perdona a la persona: quien ataca o, si ataca la CPU, quien para.
            let daze = self.level[if self.men[i].human { i } else { foe }].daze[usize::from(!self.men[i].human)];
            self.men[i].doing = Move::Daze(now + daze);
            self.men[i].v += end(i) * 1.5;
            let d = &mut self.men[foe];
            d.stamina = (d.stamina + 0.10).min(1.0);
            d.blocks += 1;
            d.best_blocks = d.best_blocks.max(d.blocks);
            // Tiempo de sobra para contestar.
            d.think = now + mix(0.45, 0.16, d.skill);
            self.events.push(News::Blocked { who: i, by: foe, dir });
            return;
        }
        let open = matches!(self.men[foe].doing, Move::Wind { .. } | Move::Daze(_));
        let guarded = self.men[foe].guard.is_some();
        let hurry = 1.0 + ((now - self.since - HURRY) / 20.0).max(0.0) * 0.7;
        let might = if self.men[i].human { 1.0 } else { self.level[foe].might * mix(0.85, 1.15, self.men[i].skill) };
        let push = 0.42 * force * might * hurry * if open { 1.30 } else if guarded { 0.75 } else { 1.0 };
        let was = self.men[foe].dazed();
        let d = &mut self.men[foe];
        d.v += end(foe) * push * 7.0;
        d.stamina = (d.stamina - 0.06).max(0.0);
        d.hurt += 1;
        d.fresh = false;
        d.blocks = 0;
        // Un aturdido se despeja con el segundo golpe: no hay racha sin fin.
        d.doing = if was { Move::Free } else { Move::Back(now + 0.26) };
        d.guard = None;
        d.think = now + mix(0.75, 0.30, d.skill);
        self.men[i].hits += 1;
        self.events.push(News::Hit { who: i, dir, push, counter: open });
    }

    fn fall(&mut self, i: usize) {
        let w = 1 - i;
        self.men[w].wins += 1;
        self.men[w].clean += u32::from(self.men[w].fresh);
        self.splashes[w] += 1;
        self.quick[w] += u32::from(self.clock - self.since < 10.0);
        self.men[i].v = end(i) * 2.2;
        self.men.iter_mut().for_each(|m| (m.doing, m.guard) = (Move::Free, None));
        self.stage = Stage::Down(self.clock + if self.men[w].wins >= WINS { 3.4 } else { 2.6 });
        self.events.push(News::Fall { who: i, by: w });
    }

    /// La cabeza de una CPU: guardias que se ven, cortes que se ven venir y castigo a quien falla.
    fn mind(&mut self, i: usize) {
        let now = self.clock;
        let foe = 1 - i;
        let k = self.men[i].skill;
        // Un corte que viene: puede que cambie la guardia a tiempo.
        if let Move::Cut { dir, line, at, .. } = self.men[foe].doing
            && matches!(self.men[i].doing, Move::Free) && at - now <= STEP * 1.5
        {
            let seen = self.men[foe].habit.1.saturating_sub(1).min(4) as f32;
            let chance = mix(0.04, 0.34, k) + seen * mix(0.06, 0.16, k);
            let already = self.men[i].guard.is_some_and(|g| crossing(g, mirror(line)) > 0.60);
            if !already && self.luck.unit() < chance && self.men[i].stamina > 0.1 {
                self.men[i].guard = Some(mirror(way(dir)).perp());
            }
            return;
        }
        match self.men[i].doing {
            Move::Wind { dir, at } => {
                if self.men[i].feint && at - now < 0.30 {
                    // La finta: cambia de lado y vuelve a avisar.
                    let to = (dir + 2 + 2 * (self.luck.unit() * 3.0) as u8) % 8;
                    self.men[i].feint = false;
                    self.men[i].doing = Move::Wind { dir: to, at: now + 0.40 };
                    self.events.push(News::Feint { who: i, dir: to });
                } else if now >= at {
                    self.cut(i, dir, way(dir), 1.0, REACH);
                }
            }
            Move::Free if now >= self.men[i].think => self.decide(i),
            _ => {}
        }
    }

    fn decide(&mut self, i: usize) {
        let (now, foe, k) = (self.clock, 1 - i, self.men[i].skill);
        let tired = self.men[i].stamina < 0.30;
        let u = self.luck.unit();
        if self.men[foe].dazed() || !tired && u < mix(0.42, 0.62, k) {
            // Ataca: contra una guardia puesta, los buenos buscan el hueco.
            let mut dir = (self.luck.unit() * 8.0) as u8 % 8;
            if let Some(g) = self.men[foe].guard && self.luck.unit() < mix(0.15, 0.85, k) {
                dir = nearest(mirror(g));
                if self.luck.unit() < 0.5 { dir = (dir + 4) % 8 }
            }
            let secs = if self.men[foe].dazed() { mix(0.45, 0.20, k) } else { self.level[foe].warn * mix(1.15, 0.85, k) };
            self.men[i].feint = !self.men[foe].dazed() && self.luck.unit() < mix(-0.25, 0.32, k);
            (self.men[i].guard, self.men[i].doing) = (None, Move::Wind { dir, at: now + secs });
            self.men[i].think = now + secs + mix(1.15, 0.45, k);
            self.events.push(News::Wind { who: i, dir, secs: secs + REACH });
        } else if u < 0.90 && self.men[i].stamina > 0.12 {
            // Se cubre un rato, con la hoja bien a la vista.
            let line = way((self.luck.unit() * 4.0) as u8);
            self.men[i].guard = Some(line);
            self.men[i].think = now + mix(1.3, 0.75, k) * (0.8 + 0.5 * self.luck.unit());
        } else {
            self.men[i].guard = None;
            self.men[i].think = now + mix(0.9, 0.35, k);
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Una persona de mentira: tarda en ver las cosas y acierta a veces.
    #[derive(Clone, Copy)]
    pub struct Hand {
        /// Segundos en reaccionar.
        pub react: f32,
        /// Parte de las veces que para un corte que ve venir, y que corta por el hueco.
        pub block: f32,
        pub read: f32,
        /// Segundos entre cortes cuando no pasa nada.
        pub pause: f32,
    }

    pub const CHILD: Hand = Hand { react: 0.60, block: 0.25, read: 0.25, pause: 0.75 };
    pub const GOOD: Hand = Hand { react: 0.33, block: 0.80, read: 0.75, pause: 0.55 };

    pub fn play(human: [bool; 2], skill: [f32; 2], level: f32, hand: Hand, seed: u64) -> (Bout, Vec<News>) {
        let mut b = Bout::new(human, skill, level, seed);
        let mut luck = Luck::new(seed + 41);
        let mut all = vec![];
        let mut next = [0.0f32; 2];
        let mut raise: [Option<(f32, f32, Vec2)>; 2] = [None; 2];
        while b.stage != Stage::Over && b.clock < 900.0 {
            b.advance(1.0 / 60.0);
            for i in (0..2).filter(|i| human[*i]) {
                let foe = b.men[1 - i].clone();
                // Ve venir un corte y, si acierta, cruza la hoja.
                for e in &b.events {
                    if let News::Wind { who, dir, secs } | News::Strike { who, dir, wait: secs } = *e && who != i && luck.unit() < hand.block {
                        raise[i] = Some((b.clock + hand.react, b.clock + secs + 0.25, mirror(way(dir)).perp()));
                    }
                }
                let line = raise[i].filter(|r| b.clock > r.0 && b.clock < r.1).map(|r| r.2);
                b.guard(i, line);
                if raise[i].is_some_and(|r| b.clock < r.1) {
                    continue;
                }
                raise[i] = None;
                let eager = foe.dazed();
                if b.clock > next[i] && b.men[i].stamina > 0.2 {
                    let mut dir = (luck.unit() * 8.0) as u8 % 8;
                    if let Some(g) = foe.guard && luck.unit() < hand.read { dir = nearest(mirror(g)) }
                    let w = way(dir);
                    b.swing(i, &Swing::new(0.8).side(w.x).lift(w.y));
                    next[i] = b.clock + if eager { 0.42 } else { hand.pause * (0.7 + 0.6 * luck.unit()) };
                }
            }
            all.append(&mut b.events);
        }
        (b, all)
    }

    fn cut(b: &mut Bout, i: usize, dir: u8) {
        let w = way(dir);
        b.swing(i, &Swing::new(0.8).side(w.x).lift(w.y));
    }

    fn ready(human: [bool; 2]) -> Bout {
        let mut b = Bout::new(human, [0.5; 2], 0.5, 3);
        while b.stage != Stage::Fight {
            b.advance(STEP);
        }
        b.events.clear();
        b
    }

    #[test]
    fn a_good_guard_dazes_the_attacker_and_a_bad_one_lets_it_in() {
        // El 0 corta hacia su derecha: el 1 la para con la hoja recta y no con la tumbada.
        for (line, stops) in [(Vec2::Y, true), (Vec2::X, false)] {
            let mut b = ready([true; 2]);
            let was = b.men[1].at;
            for k in 0..60 {
                b.guard(1, Some(line));
                if k == 5 {
                    cut(&mut b, 0, 2);
                }
                b.advance(STEP);
            }
            assert_eq!(b.men[0].dazed(), stops);
            assert_eq!(b.events.iter().any(|e| matches!(e, News::Blocked { who: 0, by: 1, .. })), stops);
            assert_eq!(b.events.iter().any(|e| matches!(e, News::Hit { who: 0, .. })), !stops);
            assert!(stops == (b.men[1].at > was - 0.12), "{was} {}", b.men[1].at);
        }
    }

    #[test]
    fn crossed_blades_clash_and_nobody_wins_ground() {
        let mut b = ready([true; 2]);
        cut(&mut b, 0, 1);
        cut(&mut b, 1, 3);
        (0..40).for_each(|_| b.advance(STEP));
        assert!(b.events.contains(&News::Clash) && b.men.iter().all(|m| m.hurt == 0));
    }

    #[test]
    fn hits_push_to_the_water_and_the_bout_goes_to_two() {
        let mut b = ready([true; 2]);
        let mut hits = 0;
        while b.stage != Stage::Over {
            if b.men[0].stamina > 0.4 {
                cut(&mut b, 0, 2);
            }
            b.advance(1.0 / 60.0);
            hits += b.events.drain(..).filter(|e| matches!(e, News::Hit { .. })).count();
        }
        assert_eq!((b.men[0].wins, b.men[1].wins, b.splashes[0]), (2, 0, 2));
        assert!((8..=20).contains(&hits), "{hits} golpes para dos asaltos");
    }

    #[test]
    fn mashing_runs_out_of_breath() {
        let mut b = ready([true; 2]);
        let mut tired = false;
        for _ in 0..60 * 6 {
            cut(&mut b, 0, 2);
            b.guard(1, Some(Vec2::Y));
            b.advance(1.0 / 60.0);
            b.men[0].at = GAP / 2.0;
            b.men[1].at = -GAP / 2.0;
            if b.men[0].dazed() {
                b.men[0].doing = Move::Free;
            }
            tired |= b.events.drain(..).any(|e| e == News::Tired(0));
        }
        assert!(tired);
    }

    /// Dos móviles sin tocar: los asaltos se acaban solos.
    #[test]
    fn nobody_can_stop_a_bout() {
        let mut b = Bout::new([true; 2], [0.5; 2], 0.0, 1);
        while b.stage != Stage::Over {
            b.advance(0.1);
            assert!(b.clock < 300.0);
        }
    }

    fn table(skill: f32, level: f32, hand: Hand) -> (f32, f32, f32) {
        let n = 40;
        let games: Vec<Bout> = (0..n).map(|s| play([true, false], [0.5, skill], level, hand, s * 11 + 2).0).collect();
        let won = games.iter().filter(|b| b.men[0].wins == WINS).count() as f32 / n as f32;
        let time = games.iter().map(|b| b.clock).sum::<f32>() / n as f32;
        let three = games.iter().filter(|b| b.round == 3).count() as f32 / n as f32;
        println!("cpu {skill}, nivel {level}: gana {won:.2}, {time:.0} s, a tres asaltos {three:.2}");
        (won, time, three)
    }

    #[test]
    fn a_child_wins_on_easy_and_the_champion_is_hard() {
        let (easy, medium, hard, champion) = (table(SKILLS[0], LEVELS[0], CHILD), table(SKILLS[1], LEVELS[1], GOOD), table(SKILLS[2], LEVELS[2], GOOD), table(CHAMPION, LEVELS[2], GOOD));
        assert!(easy.0 > 0.65 && (0.45..0.95).contains(&medium.0));
        assert!(hard.0 <= medium.0 + 0.05 && champion.0 <= hard.0 + 0.08 && (0.05..0.60).contains(&champion.0));
        assert!([easy, medium, hard, champion].iter().all(|t| (25.0..160.0).contains(&t.1)));
    }

    #[test]
    fn cpus_fight_with_everything() {
        let mut all = vec![];
        for s in 0..20 {
            all.extend(play([false; 2], [0.86; 2], 0.5, GOOD, s).1);
        }
        let n = |f: fn(&News) -> bool| all.iter().filter(|e| f(e)).count();
        let (hit, block, feint, clash) = (n(|e| matches!(e, News::Hit { .. })), n(|e| matches!(e, News::Blocked { .. })), n(|e| matches!(e, News::Feint { .. })), n(|e| *e == News::Clash));
        println!("{hit} golpes, {block} paradas, {feint} fintas, {clash} choques");
        assert!(hit > 100 && block > 40 && feint > 5 && clash > 0);
    }
}
