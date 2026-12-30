//! La jugada de campo: quién llega a la bola, a qué base tira y hasta dónde corre cada uno. Se
//! decide entera en el momento del golpe y luego se va enseñando: por eso es siempre clara.

use bevy::prelude::*;

use super::flight::{BASE, MOUND, Path, R, RISE, bearing, fence};
use super::rules::Moves;

/// Puestos: lanza, recibe, los tres de las bases y los dos de fuera.
pub const PITCHER: usize = 0;
pub const CATCHER: usize = 1;
pub const FIELDERS: usize = 7;

const D: f32 = BASE * std::f32::consts::FRAC_1_SQRT_2;
pub const HOMES: [Vec3; FIELDERS] = [
    Vec3::new(0.0, RISE, -MOUND + 0.2),
    // Corrido a un lado: desde el sofá se ve la zona entre su hombro y quien batea.
    Vec3::new(0.58, 0.0, 1.55),
    Vec3::new(D - 0.6, 0.0, -D - 4.2),
    Vec3::new(-3.2, 0.0, -2.0 * D + 0.4),
    Vec3::new(-D + 0.6, 0.0, -D - 4.2),
    Vec3::new(-20.0, 0.0, -45.0),
    Vec3::new(17.0, 0.0, -46.0),
];

/// Las bases en orden de carrera: 0 y 4 son el plato.
pub fn base(b: u8) -> Vec3 {
    [Vec3::ZERO, Vec3::new(D, 0.0, -D), Vec3::new(0.0, 0.0, -2.0 * D), Vec3::new(-D, 0.0, -D), Vec3::ZERO][b.min(4) as usize]
}

/// Cómo corren y tiran.
const RUN: f32 = 6.9;
const CHASE: f32 = 5.9;
const REACT: f32 = 0.34;
const ARM: f32 = 27.0;
/// Alcance del guante: a los lados y en alto.
const GLOVE: f32 = 0.85;
const JUMP: f32 = 2.45;
/// Salida del bateador y ventaja de quien ya está en base.
const START: f32 = 0.40;
const LEAD: f32 = 2.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Foul,
    Homer,
    /// Atrapada al vuelo.
    FlyOut,
    GroundOut,
    DoublePlay,
    /// Batazo bueno, de tantas bases.
    Hit(u8),
    /// Base por bolas: nadie toca la bola.
    Walk,
}

/// Quién coge la bola, cuándo y dónde.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub who: usize,
    pub t: f32,
    pub at: Vec3,
    /// Sin que haya botado.
    pub air: bool,
}

/// Un tiro a una base (4, el plato).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Toss {
    pub by: usize,
    pub to: u8,
    pub cover: usize,
    pub t0: f32,
    pub t1: f32,
    pub from: Vec3,
}

/// Carrera de alguien: de qué base a cuál, cuándo sale y si lo eliminan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub from: u8,
    pub to: u8,
    pub start: f32,
    pub out: Option<f32>,
}

impl Run {
    /// Metros que lleva de ventaja al salir.
    fn lead(&self) -> f32 {
        if self.from == 0 { 0.0 } else { LEAD }
    }

    /// Cuándo pisa una base.
    pub fn reaches(&self, b: u8) -> f32 {
        self.start + (b.saturating_sub(self.from) as f32 * BASE - self.lead()) / RUN
    }

    /// Cuándo acaba de correr.
    pub fn done(&self) -> f32 {
        if self.to == self.from { 0.0 } else { self.reaches(self.to) }
    }

    /// Dónde está, y hacia dónde va si corre.
    pub fn at(&self, t: f32) -> (Vec3, Option<Vec3>) {
        let total = (self.to - self.from) as f32 * BASE;
        let mut gone = (self.lead() + (t - self.start).max(0.0) * RUN).min(total);
        if self.to == self.from {
            // Amaga y vuelve a la base.
            gone = LEAD * (1.0 - ((t - 0.2) / 1.0).clamp(0.0, 1.0)) * f32::from(self.from > 0);
        }
        let k = ((gone / BASE) as u8).min(3 - self.from.min(3));
        let (a, b) = (base(self.from + k), base(self.from + k + 1));
        let u = gone / BASE - k as f32;
        // Al doblar una base se abre un poco.
        let out = (b - a).cross(Vec3::Y).normalize_or_zero() * if self.to > self.from + 1 { 1.5 * (u * std::f32::consts::PI).sin() } else { 0.0 };
        let moving = self.to > self.from && t > self.start && gone < total;
        (a.lerp(b, u) + out, moving.then(|| (b - a).normalize()))
    }
}

/// La jugada entera.
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    pub path: Path,
    pub kind: Kind,
    pub pick: Option<Pick>,
    pub throws: Vec<Toss>,
    /// El bateador y los de primera, segunda y tercera.
    pub runs: [Option<Run>; 4],
    /// Quién cubre cada base.
    pub cover: [usize; 5],
    pub end: f32,
}

impl Play {
    /// Base por bolas: cada uno a la suya, sin prisa ni peligro.
    pub fn stroll(m: &Moves) -> Self {
        let runs = [0, 1, 2, 3].map(|b| m[b].flatten().map(|to| Run { from: b as u8, to, start: 0.35, out: None }));
        let at = Vec3::new(0.0, 0.9, 1.2);
        let end = runs.iter().flatten().map(Run::done).fold(1.8, f32::max);
        Self { path: Path { points: vec![at], bounce: 99.0, ..default() }, kind: Kind::Walk, pick: Some(Pick { who: CATCHER, t: 0.0, at, air: false }), throws: vec![], runs, cover: covers(CATCHER), end }
    }

    /// Lo que hay que decirle al reglamento.
    pub fn moves(&self) -> Moves {
        self.runs.map(|r| r.map(|r| if r.out.is_some() { None } else { Some(r.to) }))
    }

    /// La bola, y quién la lleva si va en un guante.
    pub fn ball(&self, t: f32) -> (Vec3, Option<usize>) {
        let Some(p) = self.pick.filter(|p| t >= p.t) else { return (self.path.at(t), None) };
        let Some(k) = self.throws.iter().rposition(|x| t >= x.t0) else { return (p.at, Some(p.who)) };
        let x = self.throws[k];
        if t >= x.t1 {
            return (base(x.to) + Vec3::Y * 1.2, Some(x.cover));
        }
        let u = (t - x.t0) / (x.t1 - x.t0);
        let to = base(x.to) + Vec3::Y * 1.2;
        let arc = x.from.distance(to) * 0.045;
        (x.from.lerp(to, u) + Vec3::Y * arc * 4.0 * u * (1.0 - u), None)
    }

    /// Dónde está cada defensor.
    pub fn fielder(&self, k: usize, t: f32) -> Vec3 {
        let home = HOMES[k];
        let go = |to: Vec3, by: f32| {
            let t0 = REACT.min(by * 0.5);
            home.lerp(to, ((t - t0) / (by - t0).max(0.05)).clamp(0.0, 1.0))
        };
        if let Some(p) = self.pick.filter(|p| p.who == k) {
            // Llega justo a la vez que la bola: el cuerpo, un poco por detrás.
            let back = (p.at - home).with_y(0.0).normalize_or_zero() * 0.45;
            return go((p.at - back).with_y(0.0), p.t);
        }
        if let Some(b) = (1..=4u8).find(|b| self.cover[*b as usize] == k) {
            let spot = base(b) + (home - base(b)).with_y(0.0).normalize_or_zero() * 0.5;
            let far = home.distance(spot);
            return go(spot, REACT + far / CHASE);
        }
        // Los demás se arriman a la jugada.
        let toward = (self.pick.map_or(self.path.landing(), |p| p.at) - home).with_y(0.0);
        go(home + toward.clamp_length_max(5.0) * 0.5, 2.2).with_y(if k == PITCHER { RISE } else { 0.0 })
    }

    /// Instantes que se cantan: eliminados y carreras, por orden.
    pub fn moments(&self) -> Vec<(f32, Moment)> {
        let mut v: Vec<(f32, Moment)> = vec![];
        for (i, r) in self.runs.iter().enumerate() {
            let Some(r) = r else { continue };
            match r.out {
                Some(t) => v.push((t, Moment::Out(i, r.to))),
                None if r.to == 4 => v.push((r.reaches(4), Moment::Run(i))),
                None => {}
            }
        }
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// Eliminado: quién (0, el bateador) y en qué base.
    Out(usize, u8),
    Run(usize),
}

/// Quién llega antes a la bola.
fn chase(path: &Path, legs: f32) -> Option<Pick> {
    let speed = CHASE * legs;
    let mut t = 0.12;
    let stop = path.gone.unwrap_or(f32::MAX).min(path.end());
    while t <= stop + 6.0 {
        let p = path.at(t.min(path.end()));
        let air = t < path.bounce;
        // La jugada la hace quien tenga más tiempo de sobra.
        let best = (0..FIELDERS)
            .filter(|k| *k != CATCHER || t > 1.2 || p.z > -3.0)
            .map(|k| (k, t - REACT - ((HOMES[k].xz().distance(p.xz()) - GLOVE).max(0.0) / speed)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|b| b.1 >= 0.0 && p.y < JUMP);
        if let Some((who, _)) = best {
            return Some(Pick { who, t, at: p.with_y(p.y.max(R + 0.05)), air });
        }
        t += 1.0 / 60.0;
    }
    None
}

/// Quién cubre cada base si la bola la coge `who`.
fn covers(who: usize) -> [usize; 5] {
    let first = if who == 2 { PITCHER } else { 2 };
    let second = if who == 3 { PITCHER } else { 3 };
    let third = if who == 4 { PITCHER } else { 4 };
    let home = if who == CATCHER { PITCHER } else { CATCHER };
    [CATCHER, first, second, third, home]
}

/// Resuelve una bola bateada. `legs` es lo rápida que es la defensa (1, lo normal) y `noise` lo que
/// puede salir un poco mejor o peor.
pub fn resolve(path: Path, bases: [bool; 3], outs: u8, legs: f32, noise: &mut dyn FnMut(f32) -> f32) -> Play {
    let stay = |b: u8| Run { from: b, to: b, start: 0.2, out: None };
    let mut runs: [Option<Run>; 4] = [Some(Run { from: 0, to: 1, start: START, out: None }), None, None, None];
    for b in 1..=3u8 {
        runs[b as usize] = bases[b as usize - 1].then(|| stay(b));
    }
    let mut play = Play { kind: Kind::Foul, pick: None, throws: vec![], runs, cover: covers(FIELDERS), end: 0.0, path };
    if play.path.homer() {
        for r in play.runs.iter_mut().flatten() {
            (r.to, r.start) = (4, 0.4);
        }
        play.kind = Kind::Homer;
        play.end = play.path.gone.unwrap_or(2.0) + 1.6;
        return play;
    }
    let pick = chase(&play.path, legs);
    if !play.path.fair() {
        // Una falta alta y cercana también se puede atrapar.
        play.runs = [None; 4];
        let caught = pick.filter(|p| p.air && p.t > 1.3 && p.at.x.abs() < 32.0 && p.at.z < 6.0 && p.at.z > -50.0);
        let Some(p) = caught else {
            play.end = play.path.gone.unwrap_or(play.path.bounce).clamp(0.7, 1.5);
            return play;
        };
        for b in 1..=3u8 {
            play.runs[b as usize] = bases[b as usize - 1].then(|| stay(b));
        }
        play.runs[0] = Some(Run { from: 0, to: 1, start: START, out: Some(p.t) });
        (play.kind, play.pick, play.cover, play.end) = (Kind::FlyOut, Some(p), covers(p.who), p.t + 0.9);
        return play;
    }
    let p = pick.unwrap_or(Pick { who: 5, t: play.path.end(), at: *play.path.points.last().unwrap_or(&Vec3::ZERO), air: false });
    (play.pick, play.cover) = (Some(p), covers(p.who));
    let cover = play.cover;
    // Segundos hasta que la bola está en una base, desde que alguien la tiene en `at`.
    let relay = |at: Vec3, t: f32, to: u8, rush: f32| {
        let far = at.xz().distance(base(to).xz());
        let there = REACT + HOMES[cover[to as usize]].xz().distance(base(to).xz()) / (CHASE * legs);
        (t + rush + far / ARM + if far > 34.0 { 0.45 } else { 0.0 }).max(there)
    };
    let toss = |by: usize, at: Vec3, t: f32, to: u8, rush: f32| Toss { by, to, cover: cover[to as usize], t0: t + rush, t1: relay(at, t, to, rush), from: at.with_y(1.65) };
    const RUSH: f32 = 0.58;
    let go = |from: u8, start: f32| Run { from, to: from, start, out: None };
    if p.air {
        play.kind = Kind::FlyOut;
        if let Some(b) = &mut play.runs[0] {
            b.out = Some(p.t);
        }
        play.end = p.t + 0.9;
        // Desde tercera se puede salir en cuanto la atrapan: pisa y corre.
        if outs < 2 && bases[2] {
            let r = Run { to: 4, ..go(3, p.t + 0.1 + LEAD / RUN) };
            let ball = relay(p.at, p.t, 4, RUSH) + noise(0.12);
            if ball > r.reaches(4) - 0.10 {
                let safe = ball > r.reaches(4);
                play.throws.push(toss(p.who, p.at, p.t, 4, RUSH));
                play.runs[3] = Some(Run { out: (!safe).then_some(ball), ..r });
                play.end = r.reaches(4).max(ball) + 0.7;
            }
        }
        return play;
    }
    // Rasa o que ha caído. ¿Quién está obligado a correr?
    let forced = [true, bases[0], bases[0] && bases[1], bases[0] && bases[1] && bases[2]];
    let start = |b: u8| if b == 0 { START } else { 0.18 };
    let arrives = |from: u8, to: u8| go(from, start(from)).reaches(to);
    let ball = |to: u8| relay(p.at, p.t, to, RUSH);
    // El eliminado más adelantado que se pueda; con dos fuera, el más seguro.
    let sure = |b: u8| arrives(b, b + 1) - ball(b + 1);
    let mut options: Vec<u8> = (0..4u8).filter(|b| forced[*b as usize] && sure(*b) > if *b == 0 { 0.0 } else { 0.14 }).collect();
    if outs == 2 {
        options.sort_by(|a, b| sure(*a).total_cmp(&sure(*b)));
    }
    if let Some(b) = options.pop() {
        play.kind = Kind::GroundOut;
        let first = toss(p.who, p.at, p.t, b + 1, RUSH);
        play.throws.push(first);
        for k in 0..4u8 {
            if runs[k as usize].is_some() && forced[k as usize] {
                play.runs[k as usize] = Some(Run { to: k + 1, ..go(k, start(k)) });
            }
        }
        if let Some(r) = &mut play.runs[b as usize] {
            r.out = Some(first.t1);
        }
        // Y si da tiempo, el doble en primera.
        if b > 0 && outs < 2 {
            let second = toss(first.cover, base(b + 1), first.t1, 1, 0.50);
            if second.t1 < arrives(0, 1) - 0.02 {
                play.kind = Kind::DoublePlay;
                play.throws.push(second);
                if let Some(r) = &mut play.runs[0] {
                    r.out = Some(second.t1);
                }
            }
        }
        // Los que no estaban obligados avanzan si la bola va a otro sitio.
        if outs < 2 && b == 0 {
            for k in 1..4u8 {
                let Some(r) = play.runs[k as usize].filter(|_| !forced[k as usize]) else { continue };
                let free = k == 3 || play.runs[k as usize + 1].is_none_or(|n| n.to > k + 1);
                if free && ball(k + 1) > arrives(k, k + 1) - 0.25 {
                    play.runs[k as usize] = Some(Run { to: k + 1, start: start(k), ..r });
                }
            }
        }
        play.end = play.throws.last().map_or(p.t, |x| x.t1) + 0.8;
        return play;
    }
    // Bola buena: cada uno corre todo lo que puede. El de delante es quien arriesga.
    let mut limit = 5u8;
    let mut last = 0.0f32;
    let mut risky: Option<(usize, f32)> = None;
    for k in (0..4u8).rev() {
        let i = k as usize;
        if runs[i].is_none() {
            continue;
        }
        let least = if forced[i] { k + 1 } else { k };
        let mut to = least;
        while to < 4 && to + 1 < limit {
            let spare = ball(to + 1) - arrives(k, to + 1);
            // Quien va primero se la juega de vez en cuando.
            let dare = if limit == 5 && outs > 0 { 0.10 + noise(0.18).abs() } else { -0.12 };
            if spare < -dare || to == 3 && k == 0 && spare < 0.3 {
                break;
            }
            to += 1;
            if spare < 0.12 && limit == 5 {
                risky = Some((i, ball(to) + noise(0.14)));
                break;
            }
        }
        limit = if to == 4 { 5 } else { to.max(1) };
        let r = Run { to, ..go(k, start(k)) };
        last = last.max(r.done());
        play.runs[i] = Some(r);
    }
    let bases_hit = play.runs[0].map_or(1, |r| r.to.min(3));
    play.kind = Kind::Hit(bases_hit);
    // El tiro va a donde hay jugada; si no la hay, a segunda para que nadie siga.
    let (to, when) = match risky {
        Some((i, t)) => {
            let r = play.runs[i].as_mut().expect("el que arriesga existe");
            let safe = t >= r.reaches(r.to);
            r.out = (!safe).then_some(t);
            (r.to, t)
        }
        None => (if bases_hit >= 2 { 3 } else { 2 }, 0.0),
    };
    let mut x = toss(p.who, p.at, p.t, to, RUSH);
    if when > 0.0 {
        x.t1 = when.max(x.t0 + 0.2);
    }
    play.end = last.max(if when > 0.0 { x.t1 } else { p.t + 0.4 }) + 0.7;
    play.throws.push(x);
    play
}

/// ¿Va hacia la valla? Entonces los de fuera se dan la vuelta y miran cómo se va.
pub fn deep(path: &Path) -> bool {
    let land = path.landing();
    land.xz().length() > fence(bearing(land)) - 4.0
}

#[cfg(test)]
mod tests {
    use super::super::flight::{Hit, ZONE, fly};
    use super::super::rules::{Game, Next};
    use super::*;
    use crate::play::gauss;

    fn still(_: f32) -> f32 {
        0.0
    }

    fn noise(sd: f32) -> f32 {
        gauss(0.0, sd)
    }

    /// Batazo con esa velocidad, altura y lado, en grados.
    fn hit(speed: f32, up: f32, side: f32) -> Path {
        let (u, a) = (up.to_radians(), side.to_radians());
        fly(&Hit { from: Vec3::new(0.0, ZONE.y, -0.1), v: Vec3::new(a.sin() * u.cos(), u.sin(), -a.cos() * u.cos()) * speed, quality: 1.0 })
    }

    fn play(speed: f32, up: f32, side: f32, bases: [bool; 3], outs: u8) -> Play {
        resolve(hit(speed, up, side), bases, outs, 1.0, &mut still)
    }

    #[test]
    fn grounders_to_the_infield_are_out_at_first() {
        for side in [-30.0, -4.0, 32.0] {
            let p = play(26.0, -4.0, side, [false; 3], 0);
            assert_eq!(p.kind, Kind::GroundOut, "{side}: {:?} {:?}", p.pick, p.throws);
            assert_eq!((p.throws[0].to, p.moves()[0]), (1, Some(None)));
            assert!(p.end < 5.5, "se cuenta rápido: {}", p.end);
        }
    }

    #[test]
    fn high_flies_are_caught_and_big_ones_leave() {
        for side in [-25.0, 25.0] {
            let p = play(25.0, 48.0, side, [false; 3], 0);
            assert_eq!(p.kind, Kind::FlyOut, "{side}");
            assert!(p.pick.unwrap().air);
        }
        let p = play(40.0, 32.0, 0.0, [true, false, true], 1);
        assert_eq!((p.kind, p.moves()), (Kind::Homer, [Some(Some(4)), Some(Some(4)), None, Some(Some(4))]));
    }

    #[test]
    fn liners_to_the_gap_are_hits() {
        let kinds: Vec<Kind> = (-8..=8).map(|k| play(27.0, 12.0, k as f32 * 5.0, [false; 3], 0).kind).collect();
        assert!(kinds.iter().filter(|k| matches!(k, Kind::Hit(_))).count() >= 4, "{kinds:?}");
        let double = play(37.0, 14.0, 0.0, [false; 3], 0);
        assert!(matches!(double.kind, Kind::Hit(2 | 3)), "{:?} {:?}", double.kind, double.pick);
        // Desde segunda se marca casi siempre con un batazo bueno.
        let p = play(37.0, 14.0, 0.0, [false, true, false], 0);
        assert_eq!(p.moves()[2], Some(Some(4)));
    }

    #[test]
    fn double_plays_happen() {
        let doubles = [-36.0, -30.0, -6.0, 0.0, 34.0].into_iter().filter(|s| play(30.0, -3.0, *s, [true, false, false], 0).kind == Kind::DoublePlay).count();
        assert!(doubles >= 2, "{doubles}");
        let p = play(30.0, -3.0, -30.0, [true, false, false], 2);
        assert!(p.moves().iter().flatten().filter(|m| m.is_none()).count() == 1, "con dos fuera basta uno");
    }

    #[test]
    fn a_long_fly_brings_in_the_runner_from_third() {
        let p = play(30.0, 42.0, -18.0, [false, false, true], 1);
        assert_eq!((p.kind, p.moves()[3]), (Kind::FlyOut, Some(Some(4))), "{:?}", p.pick);
        // Con dos fuera ya no hay carrera que valga.
        assert_eq!(play(30.0, 42.0, -18.0, [false, false, true], 2).moves()[3], Some(Some(3)));
    }

    #[test]
    fn every_play_is_legal_quick_and_continuous() {
        let mut long = 0.0f32;
        for n in 0..4000 {
            let bases = [0, 1, 2].map(|k| n >> k & 1 == 1);
            let outs = (n / 8 % 3) as u8;
            let p = resolve(hit(12.0 + 28.0 * rand::random::<f32>(), -12.0 + 65.0 * rand::random::<f32>(), -60.0 + 120.0 * rand::random::<f32>()), bases, outs, 1.0, &mut noise);
            let m = p.moves();
            let what = || format!("{:?} con {bases:?}: {m:?}", p.kind);
            if p.kind != Kind::Foul {
                // Nadie desaparece, nadie retrocede y no hay dos en la misma base.
                assert!((1..4).all(|b| m[b].is_some() == bases[b - 1]), "{}", what());
                assert!((1..4).all(|b| m[b].flatten().is_none_or(|to| to as usize >= b)), "{}", what());
                for b in 1..=3u8 {
                    assert!(m.iter().filter(|r| **r == Some(Some(b))).count() <= 1, "{}", what());
                }
                // Ni se adelanta a quien va delante.
                let order: Vec<u8> = m.iter().flatten().flatten().copied().collect();
                assert!(order.windows(2).all(|w| w[0] < w[1] || w[1] == 4), "{}", what());
            } else {
                assert!(m.iter().all(Option::is_none));
            }
            long = long.max(p.end);
            // Sin saltos: ni la bola, ni los corredores, ni la defensa.
            for k in 0..(p.end * 30.0) as usize {
                let (a, b) = (k as f32 / 30.0, (k + 1) as f32 / 30.0);
                assert!((p.ball(a).0 - p.ball(b).0).length() < 2.6, "{} salto de la bola en {a}: {} {}", what(), p.ball(a).0, p.ball(b).0);
                for f in 0..FIELDERS {
                    assert!((p.fielder(f, a) - p.fielder(f, b)).length() < 0.75, "{} {f} en {a}: {} {}", what(), p.fielder(f, a), p.fielder(f, b));
                }
                for r in p.runs.iter().flatten() {
                    assert!((r.at(a).0 - r.at(b).0).length() < 0.6, "{} {r:?} en {a}", what());
                }
            }
            let mut g = Game { bases, outs, ..Game::default() };
            if p.kind != Kind::Foul {
                let (runs, next) = g.settle(&m);
                assert!(runs <= 4 && next != Next::Same);
            }
        }
        assert!(long < 13.0, "la más larga dura {long}");
    }

    /// Reparto de resultados: `cargo test spread_of_plays -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn spread_of_plays() {
        let mut count = std::collections::BTreeMap::<String, (u32, f32)>::new();
        for _ in 0..4000 {
            let p = resolve(hit(18.0 + 18.0 * rand::random::<f32>(), 10.0 + noise(18.0), noise(26.0)), [true, false, false], 0, 1.0, &mut noise);
            let e = count.entry(format!("{:?}", p.kind)).or_default();
            *e = (e.0 + 1, e.1 + p.end);
        }
        for (k, (n, t)) in count {
            println!("{k}: {:.1} %, {:.1} s", n as f32 / 40.0, t / n as f32);
        }
    }
}
