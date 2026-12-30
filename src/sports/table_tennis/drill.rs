//! El reto de devoluciones, sin pantalla: una máquina lanza cada vez más deprisa, con efectos y a los
//! rincones; hay blancos con premio y, a los tres fallos (cinco en fácil), se acaba. Con dos personas, cada una en su
//! mesa y con las mismas bolas.

use bevy::prelude::*;

use super::physics::*;
use super::rally::{Body, HOME, Plan, fence, plan};
use super::strokes::*;
use crate::motion::{Source, Swing};
use crate::sports::tennis::ai::{Luck, mix};

/// Fallos que se perdonan, según el nivel: a tres se acaba, y en fácil, a cinco.
pub fn lives(level: f32) -> u8 {
    if level < 0.25 { 5 } else { 3 }
}

/// Bolas que lleva la máquina: devolverlas todas la deja seca.
pub const LOAD: u32 = 150;
/// Boca de la máquina.
pub const MOUTH: Vec3 = Vec3::new(0.0, 1.16, -1.62);
/// Lo que cuenta como acertar en un blanco y en la lata.
pub const RING: f32 = 0.21;
pub const CAN: f32 = 0.16;
const CAN_POINTS: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// La máquina escupe una bola con ese efecto.
    Feed(Shot),
    Strike { stroke: Stroke, wait: f32, at: Vec3 },
    Hit { shot: Shot, u: Option<f32> },
    Air { late: Option<f32> },
    Bounce { at: Vec3, hard: f32, table: bool },
    Net(Vec3),
    /// Devuelta: puntos que da.
    Good { at: Vec3, points: u32 },
    Target { at: Vec3, points: u32 },
    Can { at: Vec3, points: u32 },
    /// Cada diez seguidas sube lo que vale cada bola.
    Raise(u32),
    Miss { left: u8 },
    /// Se acabó. `true`: la máquina se ha quedado sin bolas.
    Over(bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// La próxima bola sale en este momento.
    Wait(f32),
    Coming,
    Back,
    /// Fallada: se la ve irse hasta este momento.
    Gone(f32),
    Over,
}

#[derive(Clone, Copy, Debug)]
pub struct Due {
    pub plan: Plan,
    pub when: f32,
    armed: Option<(Shot, Option<f32>)>,
}

/// Un jugador con su mesa y su máquina, en las coordenadas de su mesa.
pub struct Lane {
    pub clock: f32,
    left: f32,
    pub body: Body,
    pub ball: Ball,
    track: Track,
    launched: f32,
    pub phase: Phase,
    pub due: Option<Due>,
    pub shot: Shot,
    pub lives: u8,
    /// Bolas lanzadas y devueltas.
    pub fed: u32,
    pub back: u32,
    pub streak: u32,
    pub best: u32,
    pub points: u32,
    pub targets: u32,
    pub cans: u32,
    pub perfect: u32,
    /// Blanco puesto en la mesa, y la bola tras la que se quita.
    pub ring: Option<(Vec2, u32)>,
    pub can: Option<(Vec2, u32)>,
    bounces: u32,
    level: f32,
    touch: Touchiness,
    order: Luck,
    luck: Luck,
    pub events: Vec<News>,
}

/// De 0 a 1: lo que ha apretado la máquina.
pub fn ramp(n: u32) -> f32 {
    1.0 - (-(n as f32) / 45.0).exp()
}

/// Lo que vale cada bola con esa racha.
pub fn worth(streak: u32) -> u32 {
    1 + (streak / 10).min(4)
}

impl Lane {
    /// Con la misma `seed`, las mismas bolas.
    pub fn new(human: bool, skill: f32, level: f32, seed: u64, own: u64) -> Self {
        let home = Vec2::new(0.0, HOME);
        Self {
            clock: 0.0, left: 0.0, body: Body::new(home, skill, human), ball: Ball { at: Vec3::NEG_Y * 9.0, ..default() }, track: default(), launched: 0.0, phase: Phase::Wait(1.0), due: None, shot: default(),
            lives: lives(level), fed: 0, back: 0, streak: 0, best: 0, points: 0, targets: 0, cans: 0, perfect: 0, ring: None, can: None, bounces: 0, level, touch: Touchiness::level(level),
            order: Luck::new(seed), luck: Luck::new(own), events: vec![],
        }
    }

    /// Alguien coge o suelta su mando.
    pub fn seat(&mut self, human: bool) {
        if self.body.human != human {
            self.body.switch(human);
        }
    }

    /// La ventana se estrecha según aprieta la máquina.
    fn window(&self) -> Touchiness {
        let k = mix(1.0, mix(0.72, 0.50, self.level), ramp(self.fed));
        Touchiness { early: self.touch.early * k, late: self.touch.late * k, ..self.touch }
    }

    pub fn countdown(&self) -> Option<(f32, f32)> {
        let d = self.due.filter(|d| self.phase == Phase::Coming && d.armed.is_none())?;
        Some((self.body.ideal(d.when) - self.clock, self.window().early))
    }

    pub fn waiting_for(&self) -> Option<(Stroke, f32)> {
        self.due.filter(|d| d.armed.is_none()).map(|d| (d.plan.stroke, d.when - self.clock))
    }

    pub fn swing(&mut self, s: &Swing, source: Source) {
        if self.phase != Phase::Coming || self.body.resting(self.clock) {
            return;
        }
        let Some(d) = self.due.filter(|d| d.armed.is_none()) else { return };
        let late = self.clock - s.ago.clamp(0.0, 0.3) - self.body.ideal(d.when);
        let t = self.window();
        let Some(u) = timing(late, &t) else {
            let clock = self.clock;
            self.body.miss(clock, &t);
            self.events.push(News::Air { late: Some(late) });
            return;
        };
        self.body.learn(late);
        let coming = Incoming { top: self.shot.top, drift: -self.shot.side };
        let noise = self.luck.pair();
        let mut shot = hit(s, source, u, d.plan.stroke, d.plan.at, 1.0, coming, &t, noise);
        shot.to = self.lure(shot.to);
        self.arm(d.when, shot, Some(u));
    }

    /// Lo que va cerca de un premio se deja llevar hacia él.
    fn lure(&self, to: Vec3) -> Vec3 {
        let prizes = [self.can, self.ring].into_iter().flatten().map(|p| p.0);
        let near = prizes.map(|p| (p, p.distance(to.xz()))).filter(|p| p.1 < mix(0.42, 0.24, self.level)).min_by(|a, b| a.1.total_cmp(&b.1));
        near.map_or(to, |(p, _)| to.lerp(Vec3::new(p.x, 0.0, p.y), mix(0.75, 0.45, self.level)))
    }

    fn arm(&mut self, when: f32, shot: Shot, u: Option<f32>) {
        let Some(d) = &mut self.due else { return };
        d.when = when.max(self.clock + 0.05);
        d.plan.at = self.track.at(d.when - self.launched);
        d.armed = Some((shot, u));
        let (stroke, wait, at) = (d.plan.stroke, d.when - self.clock, d.plan.at);
        self.events.push(News::Strike { stroke, wait, at });
    }

    fn feed(&mut self) {
        let n = self.fed;
        let k = ramp(n);
        let o = &mut self.order;
        let (x, z, spin, kind) = (o.both(), o.unit(), o.unit(), (o.unit() * 3.0) as u32);
        // Primero al centro y sin efecto; luego, a los lados y con todo.
        let to = Vec3::new(x * mix(0.15, 0.58, k), 0.0, mix(0.72, 1.10, z));
        let strong = mix(0.55, 0.9, k);
        let fancy = n > 12 && spin < mix(0.15, 0.6, k);
        let (top, side) = match kind {
            0 if fancy => (strong, 0.0),
            1 if fancy => (-strong, 0.0),
            _ if fancy => (0.0, strong * if x < 0.0 { 1.0 } else { -1.0 }),
            _ => (0.1, 0.0),
        };
        let time = mix(0.66, mix(0.38, 0.29, self.level), k);
        self.shot = Shot { to, time, top, side, margin: 0.05, power: k, ..default() };
        self.ball = self.shot.launch(MOUTH);
        self.track = Track::of(self.ball, 2);
        (self.launched, self.phase, self.bounces) = (self.clock, Phase::Coming, 0);
        self.fed += 1;
        self.events.push(News::Feed(self.shot));
        self.due = plan(&self.track, self.body.at, 1.0, 0).map(|p| Due { plan: p, when: self.clock + p.t, armed: None });
        if let Some(d) = self.due {
            self.body.goal = d.plan.stand;
        }
        self.prizes();
    }

    /// Pone y quita blancos.
    fn prizes(&mut self) {
        let n = self.fed;
        let gone = |p: &Option<(Vec2, u32)>| p.is_some_and(|p| n > p.1);
        let (a, b) = (self.order.unit(), self.order.unit());
        if gone(&self.ring) {
            self.ring = None;
        }
        if gone(&self.can) {
            self.can = None;
        }
        if self.ring.is_none() && n >= 4 && n.is_multiple_of(4) {
            let x = [-0.48, 0.0, 0.48][(a * 3.0) as usize % 3];
            self.ring = Some((Vec2::new(x, -mix(0.62, 1.05, b)), n + 7));
        }
        if self.can.is_none() && n % 25 == 18 {
            let side = if a < 0.5 { -1.0 } else { 1.0 };
            self.can = Some((Vec2::new(side * 0.60, -1.16), n + 8));
            // Que no se tapen.
            self.ring = self.ring.filter(|r| r.0.distance(Vec2::new(side * 0.60, -1.16)) > 0.45);
        }
    }

    fn miss(&mut self) {
        self.lives = self.lives.saturating_sub(1);
        self.streak = 0;
        self.due = None;
        self.phase = Phase::Gone(self.clock + 1.0);
        self.events.push(News::Miss { left: self.lives });
    }

    pub fn advance(&mut self, dt: f32) {
        self.left += dt;
        while self.left >= STEP && self.phase != Phase::Over {
            self.left -= STEP;
            self.tick();
        }
    }

    fn tick(&mut self) {
        self.clock += STEP;
        self.body.walk(self.clock, STEP);
        match self.phase {
            Phase::Wait(at) => {
                if self.ball.at.y > -1.0 {
                    self.ball.step();
                    fence(&mut self.ball);
                }
                if self.clock >= at {
                    self.feed();
                }
            }
            Phase::Coming | Phase::Back => {
                self.fly();
                if self.phase == Phase::Coming {
                    self.strike();
                }
            }
            Phase::Gone(until) => {
                if let Some(Touch::Table(at, hard) | Touch::Floor(at, hard)) = self.ball.step()
                    && hard > 0.7
                {
                    self.events.push(News::Bounce { at, hard: hard * 0.5, table: at.y > 0.5 });
                }
                fence(&mut self.ball);
                if self.clock > until {
                    self.rest(0.35);
                }
            }
            Phase::Over => {}
        }
    }

    /// Hasta la siguiente, o hasta aquí.
    fn rest(&mut self, extra: f32) {
        self.body.goal = Vec2::new(0.0, HOME);
        let dry = self.fed >= LOAD;
        if self.lives == 0 || dry {
            self.phase = Phase::Over;
            self.events.push(News::Over(dry && self.lives > 0));
        } else {
            self.phase = Phase::Wait(self.clock + extra + mix(0.42, 0.06, ramp(self.fed)));
        }
    }

    fn strike(&mut self) {
        let Some(d) = self.due else { return };
        let left = d.when - self.clock;
        match d.armed {
            Some((shot, u)) if left <= 0.0 => {
                self.ball = shot.launch(self.ball.at);
                (self.phase, self.bounces, self.due, self.shot) = (Phase::Back, 0, None, shot);
                self.perfect += u32::from(u.is_some_and(|u| u.abs() < SWEET));
                self.events.push(News::Hit { shot, u });
                self.body.goal = Vec2::new(0.0, HOME);
            }
            None if !self.body.human && left < 0.26 => {
                let (k, skill) = (ramp(self.fed), self.body.skill);
                let bad = self.luck.unit() < mix(0.075, 0.006, skill.powf(0.7)) * (1.0 + 2.5 * k);
                let scene = Scene { from: d.plan.at, end: 1.0, rival: Vec2::ZERO, skill, strokes: 0, stretch: 0.0, coming: default(), pace: 0.0 };
                let mut shot = think(&scene, &mut self.luck);
                shot.net = bad;
                shot.to = if bad { shot.to } else { Vec3::new(shot.to.x.clamp(-0.66, 0.66), 0.0, shot.to.z.clamp(-1.25, -0.4)) };
                if self.luck.unit() < skill * 0.6 {
                    shot.to = self.lure(shot.to);
                }
                self.arm(d.when, shot, None);
            }
            None if left < 0.0 => {
                self.body.goal = d.plan.stroke.stand(self.ball.at, 1.0);
                if self.clock - self.body.ideal(d.when) > self.window().late + 0.05 {
                    self.due = None;
                }
            }
            _ => {}
        }
    }

    fn fly(&mut self) {
        let touch = self.ball.step();
        fence(&mut self.ball);
        let back = self.phase == Phase::Back;
        match touch {
            Some(Touch::Net(p)) => {
                self.events.push(News::Net(p));
                self.miss();
            }
            Some(Touch::Table(at, hard)) => {
                self.bounces += 1;
                self.events.push(News::Bounce { at, hard, table: true });
                if back && at.z < 0.0 { self.good(at) } else if back || self.bounces > 1 { self.miss() }
            }
            Some(Touch::Floor(at, hard)) => {
                self.events.push(News::Bounce { at, hard, table: false });
                self.miss();
            }
            _ => {}
        }
    }

    fn good(&mut self, at: Vec3) {
        let value = worth(self.streak);
        self.back += 1;
        self.streak += 1;
        self.best = self.best.max(self.streak);
        self.points += value;
        self.events.push(News::Good { at, points: value });
        let near = |p: Option<(Vec2, u32)>, r: f32| p.is_some_and(|p| p.0.distance(at.xz()) < r);
        if near(self.can, CAN) {
            (self.can, self.cans) = (None, self.cans + 1);
            self.points += CAN_POINTS;
            self.events.push(News::Can { at, points: CAN_POINTS });
        } else if near(self.ring, RING) {
            (self.ring, self.targets) = (None, self.targets + 1);
            self.points += 3 * value;
            self.events.push(News::Target { at, points: 3 * value });
        }
        if worth(self.streak) > value {
            self.events.push(News::Raise(worth(self.streak)));
        }
        self.rest(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sports::table_tennis::rally::tests::Hand;

    fn play(human: bool, skill: f32, level: f32, hand: Hand, seed: u64) -> Lane {
        let mut l = Lane::new(human, skill, level, seed, seed + 7);
        let mut luck = Luck::new(seed + 99);
        let mut go: Option<f32> = None;
        while l.phase != Phase::Over && l.clock < 900.0 {
            l.advance(1.0 / 60.0);
            if !human {
                continue;
            }
            match (l.countdown(), go) {
                (Some((left, _)), None) => go = Some(if luck.unit() < hand.lapse { 9999.0 } else { l.clock + left + luck.gauss() * hand.sd }),
                (Some(_), Some(t)) if l.clock >= t => {
                    let s = Swing { power: 0.4 + 0.6 * luck.unit(), side: luck.both() * 0.7, lift: luck.both() * 0.6 + 0.3, spin: luck.both() * 0.7, ago: 0.0 };
                    l.swing(&s, Source::Sensors);
                    go = Some(f32::MAX);
                }
                (None, _) => go = None,
                _ => {}
            }
        }
        assert!(l.phase == Phase::Over, "no se acaba: {:?}", l.phase);
        l
    }

    fn middle(mut v: Vec<f32>) -> f32 {
        v.sort_by(f32::total_cmp);
        v[v.len() / 2]
    }

    #[test]
    fn three_misses_and_it_is_over() {
        let l = play(true, 0.5, 0.5, Hand { sd: 0.0, lapse: 1.0 }, 3);
        assert_eq!((l.lives, l.back, l.points, l.fed), (0, 0, 0, 3));
        assert!(l.clock < 15.0);
    }

    #[test]
    fn a_perfect_machine_empties_the_other_one() {
        let l = play(true, 0.5, 0.0, Hand { sd: 0.0, lapse: 0.0 }, 3);
        println!("{} puntos, {} blancos, {} latas en {:.0} s", l.points, l.targets, l.cans, l.clock);
        assert_eq!((l.back, l.lives, l.best), (LOAD, 5, LOAD));
        assert!(l.targets > 5 && l.clock < 240.0);
    }

    #[test]
    fn a_streak_is_worth_more() {
        assert_eq!([0, 9, 10, 25, 40, 99].map(worth), [1, 1, 2, 3, 5, 5]);
    }

    #[test]
    fn both_lanes_get_the_same_balls() {
        let feeds = |own| {
            let mut l = Lane::new(false, 1.0, 0.5, 11, own);
            let mut v = vec![];
            while v.len() < 30 && l.phase != Phase::Over {
                l.advance(0.05);
                v.extend(l.events.drain(..).filter_map(|e| if let News::Feed(s) = e { Some(s) } else { None }));
            }
            v
        };
        let (a, b) = (feeds(1), feeds(2));
        let n = a.len().min(b.len());
        assert!(n > 10 && a[..n] == b[..n]);
    }

    /// Un niño en fácil pasa un buen rato; alguien bueno llega lejos pero no es eterno; la CPU
    /// mejora con el nivel. De aquí salen los umbrales de la ficha.
    #[test]
    fn scores_grow_with_skill() {
        let run = |human, skill, level, sd, lapse| {
            let l: Vec<Lane> = (0..15).map(|s| play(human, skill, level, Hand { sd, lapse }, s * 5 + 1)).collect();
            let m = |f: fn(&Lane) -> f32| middle(l.iter().map(f).collect());
            let r = (m(|l| l.back as f32), m(|l| l.points as f32), m(|l| l.clock), m(|l| l.best as f32), l.iter().map(|l| l.cans).sum::<u32>());
            println!("persona {human}, {skill}, nivel {level}, {sd}: devueltas {}, puntos {}, {:.0} s, racha {}, latas {}", r.0, r.1, r.2, r.3, r.4);
            r
        };
        let child = run(true, 0.5, 0.0, 0.13, 0.08);
        let good = run(true, 0.5, 0.5, 0.07, 0.01);
        let hard = run(true, 0.5, 1.0, 0.07, 0.01);
        let great = run(true, 0.5, 0.5, 0.045, 0.0);
        let cpu: Vec<f32> = [0.35, 0.62, 0.86, 1.0].map(|k| run(false, k, 0.5, 0.0, 0.0).0).into();
        assert!((14.0..70.0).contains(&child.0) && child.2 > 30.0, "{child:?}");
        assert!(good.0 > child.0 && hard.0 < good.0 && great.0 > good.0 && great.2 < 260.0);
        assert!(cpu.windows(2).all(|w| w[0] < w[1]) && cpu[0] > 8.0, "{cpu:?}");
    }
}
