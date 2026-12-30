//! Combate de globos, sin pantalla: estelas de globos, dardos blandos, premios y la CPU que caza y
//! huye.

use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::flight::{Plane, STEP, Sky, Stick, Touch, fly_to, heading, swing};

/// Lo que dura, y desde cuándo todo vale doble.
pub const TIME: f32 = 180.0;
pub const RUSH: f32 = 30.0;
/// Globos de cada uno, y lo que tarda en volver la ristra entera.
pub const STRING: usize = 5;
const AGAIN: f32 = 5.0;
/// Dónde se pelea: centro de la bahía, radio y techo.
pub const ZONE: (Vec2, f32, f32) = (Vec2::new(0.0, 235.0), 200.0, 135.0);
pub const PRIZES: usize = 2;
/// Radio de un globo atado y del dorado.
pub const SMALL: f32 = 0.75;
pub const BIG: f32 = 1.7;
const DART: f32 = 62.0;
const RELOAD: f32 = 0.42;
/// Segundos de cada acelerón y lo que tarda en llenarse el depósito.
const BURST: f32 = 1.5;
const FILL: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Shot,
    /// Le ha pinchado un globo a otro, en este sitio.
    Pop { of: usize, at: Vec3, worth: u32 },
    /// Se ha llevado el globo dorado.
    Gold { at: Vec3, worth: u32 },
    /// Se ha quedado sin globos, o ya los tiene otra vez.
    Bare,
    Fresh,
    Boost,
    Bounce,
    /// Choque entre dos avionetas.
    Clash(usize),
}

/// Lo que pide una persona.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hand {
    pub stick: Stick,
    pub fire: bool,
    pub burst: bool,
}

/// Lo que decide el marco sobre cada uno.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rule {
    pub hand: Option<Hand>,
    /// Lo bien que juega, si lo lleva la CPU.
    pub skill: f32,
    /// Lo que se corrigen los dardos de una persona, de 0 a 1.
    pub help: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Ball {
    pub pos: Vec3,
    vel: Vec3,
    pub up: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Dart {
    pub owner: usize,
    pub pos: Vec3,
    pub vel: Vec3,
    life: f32,
    help: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Gold {
    pub pos: Vec3,
    /// Lo que le falta para volver a salir.
    pub wait: f32,
}

pub struct Fighter {
    pub plane: Plane,
    pub balls: [Ball; STRING],
    pub score: u32,
    pub pops: u32,
    pub lost: u32,
    /// De 0 a 1: con el depósito lleno se puede acelerar.
    pub tank: f32,
    pub boost: f32,
    reload: f32,
    /// Lo que le falta para volver a tener globos.
    bare: f32,
    /// Segundos en los que ha pinchado los últimos.
    streak: [f32; 3],
    pub triple: bool,
    brain: Brain,
}

#[derive(Clone, Copy, Debug, Default)]
struct Brain {
    think: f32,
    prey: Option<usize>,
    /// Fallo de puntería de este rato.
    miss: Vec3,
    dodge: f32,
    way: f32,
    chatter: f32,
    /// Lo que lleva sin tener a nadie a tiro, y adónde se va para romper el corro.
    dry: f32,
    away: Option<(Vec3, f32)>,
}

impl Fighter {
    /// De dónde cuelgan los globos.
    pub fn tail(&self) -> Vec3 {
        self.plane.pos + self.plane.rotation() * Vec3::new(0.0, 0.75, -2.5)
    }

    pub fn left(&self) -> usize {
        self.balls.iter().filter(|b| b.up).count()
    }

    /// Dónde le toca ir al globo `k`: en abanico tras la cola, sin tapar la vista a quien vuela.
    fn place(&self, k: usize) -> Vec3 {
        let q = self.plane.rotation();
        self.tail() + q * Vec3::new([0.0, 1.75, -1.75, 3.3, -3.3][k], [1.9, 1.15, 1.15, 0.3, 0.3][k], [-2.3, -2.0, -2.0, -1.5, -1.5][k])
    }

    fn dress(&mut self) {
        for k in 0..STRING {
            self.balls[k] = Ball { pos: self.place(k), vel: self.plane.dir() * self.plane.speed, up: true };
        }
    }
}

pub struct Duel {
    pub who: Vec<Fighter>,
    pub darts: Vec<Dart>,
    pub golds: [Gold; PRIZES],
    pub clock: f32,
    rand: StdRng,
    left: f32,
}

impl Duel {
    pub fn new(n: usize, seed: u64) -> Self {
        let mut rand = StdRng::seed_from_u64(seed);
        let who = (0..n)
            .map(|i| {
                // En corro, de cara al centro.
                let a = i as f32 / n as f32 * std::f32::consts::TAU + 0.6;
                let at = Vec3::new(ZONE.0.x + a.sin() * 120.0, 48.0 + 5.0 * i as f32, ZONE.0.y + a.cos() * 120.0);
                let plane = Plane::new(at, heading((ZONE.0 - at.xz()).extend(0.0).xzy()) + 1.1);
                let mut f = Fighter { plane, balls: default(), score: 0, pops: 0, lost: 0, tank: 1.0, boost: 0.0, reload: 0.0, bare: 0.0, streak: [-9.0; 3], triple: false, brain: default() };
                f.dress();
                f
            })
            .collect();
        let golds = std::array::from_fn(|k| Gold { pos: gold_at(&mut rand), wait: 6.0 + 7.0 * k as f32 });
        Self { who, darts: vec![], golds, clock: 0.0, rand, left: 0.0 }
    }

    /// Lo que vale ahora un globo.
    pub fn worth(&self) -> u32 {
        if self.clock > TIME - RUSH { 2 } else { 1 }
    }

    pub fn between(&self) -> f32 {
        self.left / STEP
    }

    pub fn advance(&mut self, dt: f32, rules: &[Rule], sky: &Sky) -> Vec<(usize, Event)> {
        self.left += dt;
        let mut out = vec![];
        while self.left >= STEP {
            self.left -= STEP;
            self.step(rules, sky, &mut out);
        }
        out
    }

    fn step(&mut self, rules: &[Rule], sky: &Sky, out: &mut Vec<(usize, Event)>) {
        self.clock += STEP;
        let n = self.who.len();
        for i in 0..n {
            let hand = rules[i].hand.unwrap_or_else(|| self.pilot(i, rules[i].skill));
            let f = &mut self.who[i];
            f.tank = (f.tank + STEP / FILL).min(1.0);
            f.boost = (f.boost - STEP).max(0.0);
            if hand.burst && f.tank >= 1.0 {
                (f.tank, f.boost) = (0.0, BURST);
                out.push((i, Event::Boost));
            }
            let stick = Stick { boost: f.boost > 0.0, ..hand.stick };
            // La CPU floja gira más abierto.
            let agile = if rules[i].hand.is_some() { 1.12 } else { 0.86 + 0.26 * rules[i].skill };
            if f.plane.step(&stick, sky, agile, 1.0) == Some(Touch::Bounce) {
                out.push((i, Event::Bounce));
            }
            f.reload -= STEP;
            if hand.fire && f.reload <= 0.0 {
                f.reload = RELOAD;
                let d = f.plane.dir();
                self.darts.push(Dart { owner: i, pos: f.plane.pos + f.plane.rotation() * Vec3::new(0.0, 0.7, 2.2), vel: d * (DART + f.plane.speed), life: 1.25, help: if rules[i].hand.is_some() { rules[i].help } else { 0.15 } });
                out.push((i, Event::Shot));
            }
            self.string(i, out);
        }
        self.crash(out);
        self.fly(out);
        self.graze(out);
        for g in &mut self.golds {
            if g.wait > 0.0 {
                g.wait -= STEP;
                if g.wait <= 0.0 {
                    g.pos = gold_at(&mut self.rand);
                }
            }
        }
    }

    /// Los globos de uno siguen a su cola, con su inercia.
    fn string(&mut self, i: usize, out: &mut Vec<(usize, Event)>) {
        let f = &mut self.who[i];
        for k in 0..STRING {
            let to = f.place(k);
            let vel = f.plane.dir() * f.plane.speed;
            let b = &mut f.balls[k];
            if b.up {
                let pull = (to - b.pos) * 60.0 + (vel - b.vel) * 11.0;
                b.vel += pull * STEP;
                b.pos += b.vel * STEP;
            }
        }
        if f.bare > 0.0 {
            f.bare -= STEP;
            if f.bare <= 0.0 {
                f.dress();
                out.push((i, Event::Fresh));
            }
        }
    }

    fn crash(&mut self, out: &mut Vec<(usize, Event)>) {
        for i in 0..self.who.len() {
            for j in i + 1..self.who.len() {
                let d = self.who[j].plane.pos - self.who[i].plane.pos;
                if d.length_squared() < 4.4f32.powi(2) {
                    let away = d.normalize_or(Vec3::Y);
                    let push = (4.4 - d.length()) / 2.0;
                    self.who[i].plane.pos -= away * push;
                    self.who[j].plane.pos += away * push;
                    if self.who[i].plane.shaken == 0.0 {
                        for (k, s) in [(i, -1.0), (j, 1.0)] {
                            let p = &mut self.who[k].plane;
                            p.shaken = 0.8;
                            p.speed *= 0.85;
                            let side = p.dir().cross(Vec3::Y).dot(away * s);
                            p.yaw -= 0.25 * side.signum();
                        }
                        out.push((i, Event::Clash(j)));
                    }
                }
            }
        }
    }

    fn fly(&mut self, out: &mut Vec<(usize, Event)>) {
        let mut darts = std::mem::take(&mut self.darts);
        darts.retain_mut(|d| {
            let from = d.pos;
            d.life -= STEP;
            // Se curvan un poco hacia el globo que tengan más de frente.
            if d.help > 0.0
                && let Some(to) = self.target(d.owner, d.pos, d.vel, 0.16 + 0.10 * d.help)
            {
                let v = d.vel.length();
                let want = (to - d.pos).normalize_or_zero();
                d.vel = (d.vel / v).lerp(want, (6.0 * d.help * STEP).min(1.0)).normalize_or_zero() * v;
            }
            d.pos += d.vel * STEP;
            for j in 0..self.who.len() {
                if j == d.owner {
                    continue;
                }
                if let Some(k) = (0..STRING).find(|k| { let b = &self.who[j].balls[*k]; b.up && gap(from, d.pos, b.pos) < SMALL + 0.35 }) {
                    self.pop(d.owner, j, k, out);
                    return false;
                }
            }
            if let Some(k) = (0..PRIZES).find(|k| self.golds[*k].wait <= 0.0 && gap(from, d.pos, self.golds[*k].pos) < BIG + 0.3) {
                self.prize(d.owner, k, out);
                return false;
            }
            d.life > 0.0 && d.pos.y > 0.0
        });
        self.darts = darts;
    }

    /// Globo ajeno más centrado en la trayectoria, dentro de un cono.
    fn target(&self, owner: usize, from: Vec3, dir: Vec3, cone: f32) -> Option<Vec3> {
        let dir = dir.normalize_or_zero();
        let balls = self.who.iter().enumerate().filter(|(j, _)| *j != owner).flat_map(|(_, f)| f.balls.iter().filter(|b| b.up).map(|b| b.pos));
        balls
            .chain(self.golds.iter().filter(|g| g.wait <= 0.0).map(|g| g.pos))
            .filter_map(|p| { let d = p - from; let far = d.length(); (far < 85.0).then(|| (p, d.angle_between(dir))).filter(|x| x.1 < cone) })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }

    /// También se pincha con la hélice, y el dorado, al pasar.
    fn graze(&mut self, out: &mut Vec<(usize, Event)>) {
        for i in 0..self.who.len() {
            let nose = self.who[i].plane.pos + self.who[i].plane.rotation() * Vec3::new(0.0, 0.9, 1.2);
            for j in 0..self.who.len() {
                if i != j && let Some(k) = (0..STRING).find(|k| { let b = &self.who[j].balls[*k]; b.up && b.pos.distance_squared(nose) < 2.1f32.powi(2) }) {
                    self.pop(i, j, k, out);
                }
            }
            if let Some(k) = (0..PRIZES).find(|k| self.golds[*k].wait <= 0.0 && self.golds[*k].pos.distance_squared(nose) < 4.0f32.powi(2)) {
                self.prize(i, k, out);
            }
        }
    }

    fn pop(&mut self, by: usize, of: usize, k: usize, out: &mut Vec<(usize, Event)>) {
        let (worth, now) = (self.worth(), self.clock);
        let f = &mut self.who[of];
        f.balls[k].up = false;
        f.lost += 1;
        let at = f.balls[k].pos;
        if f.left() == 0 {
            f.bare = AGAIN;
        }
        let bare = f.left() == 0;
        let me = &mut self.who[by];
        me.score += worth;
        me.pops += 1;
        me.streak = [me.streak[1], me.streak[2], now];
        me.triple |= now - me.streak[0] <= 1.05;
        out.push((by, Event::Pop { of, at, worth }));
        if bare {
            out.push((of, Event::Bare));
        }
    }

    fn prize(&mut self, by: usize, k: usize, out: &mut Vec<(usize, Event)>) {
        let worth = 2 * self.worth();
        let at = self.golds[k].pos;
        self.golds[k].wait = 15.0;
        let f = &mut self.who[by];
        f.score += worth;
        // Devuelve un globo.
        if f.bare <= 0.0
            && let Some(j) = (0..STRING).find(|j| !f.balls[*j].up)
        {
            f.balls[j] = Ball { pos: f.place(j), vel: f.plane.dir() * f.plane.speed, up: true };
        }
        out.push((by, Event::Gold { at, worth }));
    }

    /// ¿Quién lo tiene a tiro por detrás?
    pub fn hunter(&self, i: usize) -> Option<usize> {
        let me = self.who[i].plane.pos;
        (0..self.who.len()).filter(|j| *j != i).find(|j| {
            let p = &self.who[*j].plane;
            let d = me - p.pos;
            d.length() < 75.0 && d.angle_between(p.dir()) < 0.30
        })
    }

    /// Caza al que tenga mejor puesto, huye si le pisan la cola y no le hace ascos a un dorado.
    fn pilot(&mut self, i: usize, skill: f32) -> Hand {
        let mut b = self.who[i].brain;
        let me = self.who[i].plane;
        b.think -= STEP;
        b.dodge = (b.dodge - STEP).max(0.0);
        b.chatter -= STEP;
        if b.think <= 0.0 {
            b.think = 1.4 - 0.7 * skill + 0.6 * self.rand.random::<f32>();
            let lead = self.who.iter().map(|f| f.score).max().unwrap_or(0);
            let cost = |j: usize| {
                let f = &self.who[j];
                let d = f.plane.pos - me.pos;
                let ahead = d.normalize_or_zero().dot(me.dir());
                d.length() * (1.4 - 0.5 * ahead) + if f.left() == 0 { 160.0 } else { 0.0 } - if f.score == lead && lead > 0 { 30.0 * skill } else { 0.0 } - if b.prey == Some(j) { 15.0 } else { 0.0 }
            };
            b.prey = (0..self.who.len()).filter(|j| *j != i).min_by(|x, y| cost(*x).total_cmp(&cost(*y)));
            let wild = 0.17 * (1.0 - skill) + 0.012;
            b.miss = Vec3::new(self.rand.random_range(-1.0..1.0), self.rand.random_range(-0.7..0.7), self.rand.random_range(-1.0..1.0)) * wild;
            // Los buenos se dan cuenta antes de que los siguen.
            if b.dodge <= 0.0 && self.hunter(i).is_some() && self.rand.random::<f32>() < 0.12 + 0.55 * skill {
                b.dodge = 1.0 + 1.1 * skill;
                b.way = if self.rand.random::<bool>() { 1.0 } else { -1.0 };
            }
        }
        b.dry += STEP;
        if b.dry > 7.0 - 3.0 * skill {
            // Dando vueltas uno detrás de otro no se acaba nunca: sale recto y vuelve a entrar.
            b.dry = 0.0;
            let to = ZONE.0 - (me.pos.xz() - ZONE.0) * 0.7;
            b.away = Some((Vec3::new(to.x, self.rand.random_range(30.0..90.0), to.y), 2.2 + 1.4 * self.rand.random::<f32>()));
        }
        b.away = b.away.map(|(p, t)| (p, t - STEP)).filter(|x| x.1 > 0.0);
        let mut hand = Hand::default();
        // El dorado, si pilla cerca y de cara.
        let gold = self.golds.iter().filter(|g| g.wait <= 0.0).map(|g| g.pos).filter(|p| { let d = *p - me.pos; d.length() < 25.0 + 95.0 * skill && d.angle_between(me.dir()) < 0.9 }).min_by(|a, b| a.distance(me.pos).total_cmp(&b.distance(me.pos)));
        let aim = if let Some(p) = gold {
            Some(p)
        } else if let Some((p, _)) = b.away {
            Some(p)
        } else {
            b.prey.map(|j| {
                let f = &self.who[j];
                let far = f.plane.pos.distance(me.pos);
                // Adonde estarán sus globos cuando llegue el dardo.
                let balls = f.balls.iter().find(|b| b.up).map_or(f.tail(), |b| b.pos);
                balls + f.plane.dir() * f.plane.speed * (far / (DART + me.speed)) * (0.35 + 0.65 * skill) + b.miss * far
            })
        };
        if let Some(to) = aim {
            hand.stick = fly_to(&me, to, 1.5 + 1.2 * skill);
            let d = to - me.pos;
            let off = d.angle_between(me.dir());
            if b.away.is_none() && off < 0.10 + 0.05 * (1.0 - skill) && d.length() < 50.0 + 30.0 * skill {
                b.dry = 0.0;
                if b.chatter < -0.35 {
                    b.chatter = 0.35 + 1.0 * (1.0 - skill);
                }
                hand.fire = b.chatter < 0.0 || skill > 0.9;
            }
            hand.burst = d.length() > 95.0 && off < 0.5 && skill > 0.3;
            hand.stick.brake = d.length() < 24.0 && off > 0.7;
        }
        if b.dodge > 0.0 {
            // Tirabuzón: giro cerrado con cambio de altura.
            let wave = (b.dodge * 3.2).sin();
            hand.stick = Stick { turn: b.way, climb: 0.7 * wave, ..default() };
            hand.burst = skill > 0.5;
        }
        // Lejos del centro, hacia dentro.
        let out = me.pos.xz() - ZONE.0;
        if out.length() > ZONE.1 - 25.0 {
            let home = swing(me.yaw, (-out.x).atan2(-out.y));
            hand.stick.turn = (-home * 1.5).clamp(-1.0, 1.0);
        }
        self.who[i].brain = b;
        hand
    }
}

fn gold_at(rand: &mut StdRng) -> Vec3 {
    let a = rand.random_range(0.0..std::f32::consts::TAU);
    let r = ZONE.1 * 0.75 * rand.random::<f32>().sqrt();
    Vec3::new(ZONE.0.x + r * a.cos(), rand.random_range(26.0..85.0), ZONE.0.y + r * a.sin())
}

/// Lo cerca que pasa un tramo de un punto.
fn gap(a: Vec3, b: Vec3, p: Vec3) -> f32 {
    let d = b - a;
    let k = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + d * k).distance(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sky() -> Sky<'static> {
        Sky { height: &|x, z| crate::island::height(x, z), posts: &[], bridge: true, zone: ZONE }
    }

    /// Un combate entero. `human`: qué hace el primero, si lo lleva una persona.
    fn fight(skills: &[f32], seed: u64, human: Option<fn(&Duel) -> Hand>) -> Duel {
        let sky = sky();
        let mut d = Duel::new(skills.len(), seed);
        while d.clock < TIME {
            let rules: Vec<Rule> = skills.iter().enumerate().map(|(i, s)| Rule { hand: human.filter(|_| i == 0).map(|h| h(&d)), skill: *s, help: 0.6 }).collect();
            d.advance(0.05, &rules, &sky);
            assert!(d.who.iter().all(|f| f.plane.pos.is_finite() && f.balls.iter().filter(|b| b.up).all(|b| b.pos.is_finite() && b.pos.distance(f.plane.pos) < 30.0)));
            assert!(d.who.iter().all(|f| (f.plane.pos.xz() - ZONE.0).length() < ZONE.1 + 90.0));
        }
        d
    }

    /// Una persona que persigue al más cercano sin mucha maña y dispara todo el rato.
    fn casual(d: &Duel) -> Hand {
        let me = &d.who[0].plane;
        let to = d.who[1..].iter().map(|f| f.balls.iter().find(|b| b.up).map_or(f.tail(), |b| b.pos)).min_by(|a, b| a.distance(me.pos).total_cmp(&b.distance(me.pos))).unwrap();
        Hand { stick: Stick { brake: false, ..fly_to(me, to, 1.1) }, fire: true, burst: false }
    }

    /// Y otra que además apunta por delante y frena al llegar.
    fn sharp(d: &Duel) -> Hand {
        let me = &d.who[0].plane;
        let (to, v) = d.who[1..].iter().filter(|f| f.left() > 0).map(|f| (f.balls.iter().find(|b| b.up).map_or(f.tail(), |b| b.pos), f.plane.dir() * f.plane.speed)).min_by(|a, b| a.0.distance(me.pos).total_cmp(&b.0.distance(me.pos))).unwrap_or((ZONE.0.extend(50.0).xzy(), Vec3::ZERO));
        let far = to.distance(me.pos);
        let aim = to + v * far / 90.0;
        let off = (aim - me.pos).angle_between(me.dir());
        Hand { stick: Stick { brake: far < 22.0, ..fly_to(me, aim, 2.4) }, fire: off < 0.2, burst: far > 80.0 }
    }

    #[test]
    fn darts_pop_only_other_peoples_balloons() {
        let sky = sky();
        let mut d = Duel::new(2, 3);
        d.golds.iter_mut().for_each(|g| g.wait = 99.0);
        // Uno detrás del otro, a treinta metros.
        d.who[0].plane = Plane::new(Vec3::new(0.0, 60.0, 150.0), 0.0);
        d.who[1].plane = Plane::new(Vec3::new(0.0, 60.0, 185.0), 0.0);
        d.who.iter_mut().for_each(Fighter::dress);
        let hold = Hand { fire: true, ..default() };
        let rules = [Rule { hand: Some(hold), help: 1.0, ..default() }, Rule { hand: Some(Hand::default()), ..default() }];
        let mut log = vec![];
        (0..60).for_each(|_| log.extend(d.advance(0.05, &rules, &sky)));
        assert!(d.who[0].pops >= 2 && d.who[0].left() == STRING && d.who[1].left() < STRING, "{} {}", d.who[0].pops, d.who[1].left());
        assert_eq!(d.who[0].pops, log.iter().filter(|e| matches!(e, (0, Event::Pop { of: 1, .. }))).count() as u32);
    }

    #[test]
    fn a_fight_is_lively_and_everybody_gets_a_share() {
        let d = fight(&[0.6; 4], 5, None);
        let pops: Vec<u32> = d.who.iter().map(|f| f.pops).collect();
        assert!(pops.iter().sum::<u32>() >= 15 && pops.iter().all(|p| *p >= 1), "{pops:?}");
        assert!(d.who.iter().all(|f| f.score >= f.pops));
    }

    #[test]
    #[ignore = "larga: para ajustar los niveles"]
    fn table() {
        for (name, me) in [("sin maña", casual as fn(&Duel) -> Hand), ("con maña", sharp)] {
            for n in [2, 4] {
                for skill in [0.35, 0.62, 0.86, 1.0] {
                    let all: Vec<Duel> = (0..8).map(|k| fight(&vec![skill; n], 100 + k, Some(me))).collect();
                    let mean = |f: &dyn Fn(&Duel) -> f32| all.iter().map(f).sum::<f32>() / all.len() as f32;
                    let wins = all.iter().filter(|d| d.who[1..].iter().all(|f| f.score < d.who[0].score)).count();
                    println!("{name}, {n} aviones, CPU {skill}: gana {wins} de 8, {:.1} puntos, {:.1} globos, pierde {:.1}; la mejor CPU {:.1}; triples {}, sin perder ninguno {}", mean(&|d| d.who[0].score as f32), mean(&|d| d.who[0].pops as f32), mean(&|d| d.who[0].lost as f32), mean(&|d| d.who[1..].iter().map(|f| f.score).max().unwrap() as f32), all.iter().filter(|d| d.who[0].triple).count(), all.iter().filter(|d| d.who[0].lost == 0).count());
                }
            }
        }
    }
}
