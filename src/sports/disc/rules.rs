//! Reglas del juego con Kiko: dónde sale cada diana, qué globos hay por el camino, adónde llega el
//! perro a tiempo y cuánto vale cada disco. Sin pantalla, en metros y en la explanada (hacia −Z).

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::sports::golf::physics::Trace;

/// Radio de cada zona de la diana y lo que vale cogerlo en ella.
pub const ZONES: [(f32, u32); 4] = [(1.3, 100), (2.8, 70), (4.6, 50), (7.0, 30)];
/// Fuera de la diana, por el esfuerzo.
pub const OUTSIDE: u32 = 10;
/// Lo que da un globo reventado por el camino.
pub const POP: u32 = 25;
/// Lo que da el supersalto.
pub const SUPER: u32 = 150;
/// Alturas a las que Kiko llega de un salto, y de un supersalto.
const LOW: f32 = 0.40;
const JUMP: f32 = 1.95;
const HIGH: (f32, f32) = (2.7, 3.9);
/// Lo que corre, y lo que tarda en reaccionar.
const RUN: f32 = 13.2;
const WAKE: f32 = 0.12;
/// Donde espera, junto a quien lanza.
pub const HOME: Vec3 = Vec3::new(1.7, 0.0, -1.1);
pub const BALLOON: f32 = 0.42;

/// Discos por persona: con mucha gente, menos, para que nadie se aburra.
pub fn discs(players: usize) -> usize {
    match players {
        0..=3 => 10,
        4..=5 => 8,
        _ => 6,
    }
}

/// Una ronda: la misma para todos.
#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    pub spot: Vec3,
    /// Metros que se mueve a cada lado y segundos que tarda en ir y volver. Cero, quieta.
    pub sway: (f32, f32),
    pub balloons: Vec<Vec3>,
    /// La última vale el doble.
    pub gold: bool,
}

impl Stage {
    /// Ronda `k` de `n`. `dice` da un azar de 0 a 1 para cada número.
    pub fn new(k: usize, n: usize, dice: impl Fn(usize) -> f32) -> Self {
        let r = |j: usize| dice(k * 16 + j);
        let on = k as f32 / (n - 1).max(1) as f32;
        // Se van alejando, con alguna corta de respiro.
        let far = 15.0 + 19.0 * on.sqrt() * (0.72 + 0.28 * r(0)) - if k % 4 == 3 { 6.0 } else { 0.0 };
        let side = (r(1) * 2.0 - 1.0) * (1.5 + 6.5 * on);
        let spot = Vec3::new(side, 0.0, -far);
        let gold = k + 1 == n;
        let sway = if gold || on > 0.35 && k % 2 == 1 { (1.6 + 1.8 * r(2), 5.0 + 2.0 * r(3)) } else { (0.0, 1.0) };
        let balloons = (0..if k == 0 { 0 } else { 1 + (r(4) * 2.0) as usize + gold as usize })
            .map(|j| {
                let t = 0.36 + 0.17 * j as f32 + 0.1 * r(5 + j);
                spot * t + Vec3::new((r(8 + j) - 0.5) * 2.4, 1.7 + 0.8 * r(11 + j), 0.0)
            })
            .collect();
        Self { spot, sway, balloons, gold }
    }

    /// Centro de la diana a los `t` segundos.
    pub fn at(&self, t: f32) -> Vec3 {
        self.spot + Vec3::X * self.sway.0 * (t * TAU / self.sway.1).sin()
    }
}

/// Puntos por zona a esa distancia del centro.
pub fn zone(off: f32) -> u32 {
    ZONES.iter().find(|z| off <= z.0).map_or(OUTSIDE, |z| z.1)
}

/// Globos que toca el disco: cuál y cuándo.
pub fn pops(t: &Trace, balloons: &[Vec3]) -> Vec<(usize, f32)> {
    let mut out: Vec<(usize, f32)> = balloons
        .iter()
        .enumerate()
        .filter_map(|(k, b)| {
            let steps = (t.time() / 0.02) as usize;
            (0..steps).map(|i| i as f32 * 0.02).find(|s| t.at(*s).distance(*b) < BALLOON + 0.22).map(|s| (k, s))
        })
        .collect();
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out
}

/// Lo que hace Kiko con un disco.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chase {
    /// Segundos desde que sale el disco, y dónde lo coge.
    pub when: f32,
    pub at: Vec3,
    pub how: Grab,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grab {
    /// Al vuelo.
    Air,
    /// Con el supersalto secreto.
    Super,
    /// No llega: lo recoge del suelo.
    Floor,
}

/// ¿Llega Kiko a ese sitio en ese tiempo?
fn reaches(at: Vec3, t: f32) -> bool {
    at.xz().distance(HOME.xz()) <= RUN * (t - WAKE).max(0.0)
}

/// Elige dónde lo coge: lo más cerca del centro de la diana de todo lo que alcanza. `target` da el
/// centro en cada instante del vuelo; `floor`, la altura del suelo.
pub fn chase(t: &Trace, target: impl Fn(f32) -> Vec3, floor: impl Fn(Vec2) -> f32) -> Chase {
    let steps = (t.air / 0.02) as usize;
    let points: Vec<(f32, Vec3, f32)> = (0..=steps).map(|k| k as f32 * 0.02).map(|s| { let p = t.at(s); (s, p, p.y - floor(p.xz())) }).collect();
    let off = |s: f32, p: Vec3| p.xz().distance(target(s).xz());
    // Alto y justo encima del centro: a eso no se resiste.
    let high = points.iter().filter(|(s, p, h)| (HIGH.0..HIGH.1).contains(h) && off(*s, *p) < ZONES[0].0 && reaches(*p, s - 0.15));
    if let Some((s, p, _)) = high.min_by(|a, b| off(a.0, a.1).total_cmp(&off(b.0, b.1))) {
        return Chase { when: *s, at: *p, how: Grab::Super };
    }
    let near = points.iter().filter(|(s, p, h)| (LOW..JUMP).contains(h) && *s > 0.45 && reaches(*p, *s));
    if let Some((s, p, _)) = near.min_by(|a, b| off(a.0, a.1).total_cmp(&off(b.0, b.1))) {
        return Chase { when: *s, at: *p, how: Grab::Air };
    }
    let run = WAKE + t.end.xz().distance(HOME.xz()) / RUN;
    Chase { when: run.max(t.time() + 0.1), at: t.end, how: Grab::Floor }
}

/// Lo que se lleva quien ha lanzado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Award {
    pub points: u32,
    pub center: bool,
    pub caught: bool,
}

pub fn award(c: &Chase, off: f32, pops: usize, gold: bool) -> Award {
    let base = match c.how {
        Grab::Super => SUPER,
        Grab::Air => zone(off),
        Grab::Floor => zone(off) / 2,
    };
    Award { points: (base + POP * pops as u32) * if gold { 2 } else { 1 }, center: c.how != Grab::Floor && off <= ZONES[0].0, caught: c.how != Grab::Floor }
}

/// Lo de una persona.
#[derive(Clone, Debug, Default)]
pub struct Card {
    pub points: u32,
    pub thrown: usize,
    pub catches: u32,
    pub row: u32,
}

impl Card {
    pub fn add(&mut self, a: Award) {
        self.points += a.points;
        self.thrown += 1;
        self.catches += a.caught as u32;
        self.row = if a.center { self.row + 1 } else { 0 };
    }
}

/// Lo que se aparta de lo que quería una CPU: grados, parte de la fuerza e inclinación.
pub fn slack(skill: f32) -> (f32, f32, f32) {
    let k = (1.0 - skill).max(0.0);
    (1.7 + 12.3 * k, 0.045 + 0.22 * k, 0.08 + 0.57 * k)
}

#[cfg(test)]
pub mod tests {
    use super::super::flight::{SOFT, Toss, solve, toss};
    use super::*;
    use crate::decor::dice;
    use crate::sports::golf::ai::tests::rng;
    use crate::sports::golf::physics::{Plain, turn};

    /// Una partida entera de una CPU, sin pantalla.
    fn alone(skill: f32, n: usize, seed: usize, luck: &mut dyn FnMut(f32) -> f32) -> (Card, u32) {
        let (mut card, mut best) = (Card::default(), 0);
        for k in 0..n {
            let s = Stage::new(k, n, |j| dice(j + seed * 977));
            let t0 = seed as f32 + k as f32;
            let eta = 0.6 + s.spot.length() / 17.0;
            let mut shot = solve(&Plain, Vec3::ZERO, SOFT, s.at(t0 + eta), 1.1, Vec3::ZERO);
            let (a, p, b) = slack(skill);
            shot = Toss { dir: turn(shot.dir, luck(a.to_radians())), power: shot.power * (1.0 + luck(p)), bank: luck(b), ..shot };
            let t = toss(&Plain, Vec3::ZERO, &shot, Vec3::ZERO, false);
            let c = chase(&t, |u| s.at(t0 + u), |_| 0.0);
            card.add(award(&c, c.at.xz().distance(s.at(t0 + c.when).xz()), pops(&t, &s.balloons).len(), s.gold));
            best = best.max(card.row);
        }
        (card, best)
    }

    #[test]
    fn every_level_scores_more_and_the_badges_can_be_won() {
        let mut means = vec![];
        for skill in [0.35, 0.62, 0.86, 1.0] {
            let mut luck = rng(11 + (skill * 100.0) as u64);
            let games: Vec<(Card, u32)> = (0..30).map(|s| alone(skill, 10, s, &mut luck)).collect();
            let mut points: Vec<u32> = games.iter().map(|g| g.0.points).collect();
            points.sort();
            let mean = points.iter().sum::<u32>() / 30;
            let all = games.iter().filter(|g| g.0.catches == 10).count();
            println!("CPU {skill}: {mean} puntos (de {} a {}), {all} con diez de diez, {} con tres centros", points[3], points[26], games.iter().filter(|g| g.1 >= 3).count());
            means.push(mean);
        }
        assert!(means.windows(2).all(|w| w[1] > w[0] + 40), "{means:?}");
        assert!((250..620).contains(&means[0]) && means[3] > 800, "{means:?}");
    }

    #[test]
    fn a_good_throw_is_caught_in_the_center() {
        for far in [13.0, 20.0, 27.0, 34.0] {
            let to = Vec3::new(2.0, 0.0, -far);
            let t = toss(&Plain, Vec3::ZERO, &solve(&Plain, Vec3::ZERO, SOFT, to, 1.1, Vec3::ZERO), Vec3::ZERO, false);
            let c = chase(&t, |_| to, |_| 0.0);
            assert_eq!(c.how, Grab::Air, "a {far} m");
            assert!(c.at.xz().distance(to.xz()) < 0.6, "a {far} m: {c:?}");
        }
    }

    #[test]
    fn a_high_disc_over_the_center_wakes_the_super_jump() {
        let to = Vec3::new(0.0, 0.0, -20.0);
        let found = (0..60).any(|k| {
            let s = Toss { mold: SOFT, dir: Vec2::NEG_Y, power: 0.5 + 0.01 * k as f32, bank: 0.05, loft: 0.12 };
            chase(&toss(&Plain, Vec3::ZERO, &s, Vec3::ZERO, false), |_| to, |_| 0.0).how == Grab::Super
        });
        assert!(found, "se puede descubrir");
        let c = Chase { when: 1.0, at: to, how: Grab::Super };
        assert_eq!(award(&c, 0.0, 0, false).points, 150);
    }

    #[test]
    fn far_from_everything_it_is_only_picked_up() {
        let s = Toss { mold: SOFT, dir: Vec2::X, power: 1.1, bank: -0.2, loft: -0.13 };
        let c = chase(&toss(&Plain, Vec3::ZERO, &s, Vec3::ZERO, false), |_| Vec3::new(0.0, 0.0, -20.0), |_| 0.0);
        let a = award(&c, 20.0, 0, false);
        assert!(a.points <= OUTSIDE && !a.center);
    }

    #[test]
    fn points_and_streaks_add_up() {
        let mut c = Card::default();
        let hit = Award { points: 100, center: true, caught: true };
        [hit, hit, Award { points: 5, ..default() }, hit].into_iter().for_each(|a| c.add(a));
        assert_eq!((c.points, c.thrown, c.catches, c.row), (305, 4, 3, 1));
        assert_eq!((zone(0.5), zone(2.0), zone(4.0), zone(6.5), zone(20.0)), (100, 70, 50, 30, 10));
        let c = Chase { when: 1.0, at: Vec3::ZERO, how: Grab::Air };
        assert_eq!(award(&c, 1.0, 2, true).points, 300, "la dorada vale doble, con sus globos");
    }

    #[test]
    fn targets_stay_on_the_meadow() {
        for seed in 0..40 {
            for k in 0..10 {
                let s = Stage::new(k, 10, |j| dice(j + seed * 977));
                for t in 0..20 {
                    let p = s.at(t as f32 * 0.4);
                    assert!(p.x.abs() < 12.5 && (-36.0..-6.0).contains(&p.z), "{p}");
                }
                assert_eq!(s.gold, k == 9);
            }
        }
    }
}
