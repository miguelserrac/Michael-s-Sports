//! Sobrevuelo libre, sin pantalla: qué rincones se han visto, el puente, el cráter y la ruta de la CPU.

use bevy::prelude::*;

use super::flight::{Plane, STEP, Sky, Stick, Touch, fly_to};
use crate::island::sights::SIGHTS;
use crate::state::Daytime;

/// Lo que dura el vuelo.
pub const TIME: f32 = 300.0;
/// Lo que se perdona al pasar cerca.
const NEAR: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Ha visto este rincón; `new`, que no lo tenía en su cuaderno.
    Found { sight: usize, new: bool },
    /// Por debajo del gran puente.
    Bridge,
    /// Dentro del volcán.
    Crater,
    Bounce,
}

pub struct Flyer {
    pub plane: Plane,
    /// Vistos en este vuelo, y los que tenía de antes.
    pub seen: Vec<bool>,
    pub known: Vec<bool>,
    pub bridge: bool,
    pub crater: bool,
    /// Último rincón visto y cuándo.
    pub last: Option<(usize, f32)>,
    pub gas: bool,
    /// Adónde va la CPU, y cuánto lleva intentándolo.
    goal: Option<(usize, f32)>,
}

pub struct Tour {
    pub flyers: Vec<Flyer>,
    pub clock: f32,
    pub daytime: Daytime,
    left: f32,
}

impl Flyer {
    fn new(pos: Vec3, yaw: f32, known: &[u16]) -> Self {
        let has = (0..SIGHTS.len()).map(|k| known.contains(&(k as u16))).collect();
        Self { plane: Plane::new(pos, yaw), seen: vec![false; SIGHTS.len()], known: has, bridge: false, crater: false, last: None, gas: false, goal: None }
    }

    /// Rincones vistos en este vuelo.
    pub fn count(&self) -> usize {
        self.seen.iter().filter(|s| **s).count()
    }

    /// Y en total, con los de otros días.
    pub fn total(&self) -> usize {
        self.seen.iter().zip(&self.known).filter(|(a, b)| **a || **b).count()
    }

    /// ¿Le falta este en el cuaderno?
    pub fn lacks(&self, k: usize) -> bool {
        !self.seen[k] && !self.known[k]
    }
}

impl Tour {
    /// `known`: lo que ya había descubierto cada uno.
    pub fn new(known: &[Vec<u16>], daytime: Daytime) -> Self {
        let n = known.len();
        // Sobre la bahía, de cara al pueblo y al volcán.
        let flyers = known.iter().enumerate().map(|(i, k)| Flyer::new(Vec3::new((i as f32 - (n as f32 - 1.0) / 2.0) * 16.0, 58.0, 300.0), std::f32::consts::PI, k)).collect();
        Self { flyers, clock: 0.0, daytime, left: 0.0 }
    }

    /// Los que se pueden ver ahora: los hay solo de día, al atardecer o de noche.
    pub fn open(&self, k: usize) -> bool {
        SIGHTS[k].when.at(self.daytime)
    }

    /// El rincón sin descubrir más cercano; si ya los tiene todos, el más cercano sin visitar hoy.
    pub fn nearest(&self, i: usize) -> Option<(usize, f32)> {
        let f = &self.flyers[i];
        let pick = |fresh: bool| (0..SIGHTS.len()).filter(|k| self.open(*k) && if fresh { f.lacks(*k) } else { !f.seen[*k] }).map(|k| (k, SIGHTS[k].at().distance(f.plane.pos))).min_by(|a, b| a.1.total_cmp(&b.1));
        pick(true).or_else(|| pick(false))
    }

    /// Lo que le falta a uno: de los de ahora y de los que hay que buscar a otra hora.
    pub fn missing(&self, i: usize) -> (usize, usize) {
        let f = &self.flyers[i];
        (0..SIGHTS.len()).filter(|k| f.lacks(*k)).fold((0, 0), |(a, b), k| if self.open(k) { (a + 1, b) } else { (a, b + 1) })
    }

    pub fn advance(&mut self, dt: f32, sticks: &[Option<Stick>], skill: &[f32], sky: &Sky) -> Vec<(usize, Event)> {
        self.left += dt;
        let mut out = vec![];
        while self.left >= STEP {
            self.left -= STEP;
            self.clock += STEP;
            for i in 0..self.flyers.len() {
                let stick = sticks[i].unwrap_or_else(|| self.pilot(i, skill[i]));
                self.step(i, &stick, sky, &mut out);
            }
        }
        out
    }

    /// Parte del paso siguiente que ya ha corrido, para dibujar entre medias.
    pub fn between(&self) -> f32 {
        self.left / STEP
    }

    fn step(&mut self, i: usize, stick: &Stick, sky: &Sky, out: &mut Vec<(usize, Event)>) {
        let clock = self.clock;
        let day = self.daytime;
        let f = &mut self.flyers[i];
        f.gas = stick.boost;
        if f.plane.step(stick, sky, 1.0, 1.0) == Some(Touch::Bounce) {
            out.push((i, Event::Bounce));
        }
        let p = f.plane.pos;
        for (k, s) in SIGHTS.iter().enumerate() {
            if !f.seen[k] && s.when.at(day) && s.at().distance_squared(p) < (s.radius + NEAR).powi(2) {
                let new = !f.known[k];
                f.seen[k] = true;
                f.last = Some((k, clock));
                out.push((i, Event::Found { sight: k, new }));
            }
        }
        if !f.bridge && sky.deck(p).is_some_and(|d| p.y < d) {
            f.bridge = true;
            out.push((i, Event::Bridge));
        }
        let hole = SIGHTS[0].at();
        if !f.crater && p.y < hole.y + 20.0 && p.xz().distance(hole.xz()) < 34.0 {
            f.crater = true;
            out.push((i, Event::Crater));
        }
    }

    /// La CPU va de rincón en rincón; cuanto mejor es, menos se entretiene.
    fn pilot(&mut self, i: usize, skill: f32) -> Stick {
        // Tras cada hallazgo da una vuelta para mirarlo, como haría cualquiera.
        if self.flyers[i].last.is_some_and(|l| self.clock - l.1 < 3.0 + 26.0 * (1.0 - skill)) {
            return Stick { turn: 0.75, climb: ((55.0 - self.flyers[i].plane.pos.y) / 40.0).clamp(-0.4, 0.4), ..default() };
        }
        let done = |t: &Self, k: usize| t.flyers[i].seen[k];
        if self.flyers[i].goal.is_none_or(|(k, t)| done(self, k) || t > 26.0) {
            // El siguiente, y nunca el que se le acaba de resistir.
            let tired = self.flyers[i].goal.map(|g| g.0);
            let p = self.flyers[i].plane;
            let next = (0..SIGHTS.len()).filter(|k| self.open(*k) && !done(self, *k) && Some(*k) != tired).min_by(|a, b| {
                // Mejor lo que queda por delante.
                let cost = |k: usize| { let d = SIGHTS[k].at() - p.pos; d.length() * (1.5 - 0.5 * d.normalize_or_zero().dot(p.dir())) };
                cost(*a).total_cmp(&cost(*b))
            });
            self.flyers[i].goal = next.map(|k| (k, 0.0));
        }
        let f = &mut self.flyers[i];
        let Some((k, t)) = &mut f.goal else { return Stick { turn: 0.4, ..default() } };
        *t += STEP;
        let to = SIGHTS[*k].at();
        let far = to.distance(f.plane.pos);
        let ahead = (to - f.plane.pos).normalize_or_zero().dot(f.plane.dir());
        Stick { boost: far > 260.0 - 120.0 * skill && ahead > 0.8, brake: far < 90.0 && ahead < 0.55, ..fly_to(&f.plane, to + Vec3::Y * 4.0, 1.0 + skill) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::flight::MAP;
    use crate::island::height;

    fn sky() -> Sky<'static> {
        Sky { height: &|x, z| height(x, z), posts: &[], bridge: true, zone: MAP }
    }

    #[test]
    fn flying_around_fills_the_notebook() {
        let mut t = Tour::new(&[vec![0, 3, 200], vec![]], Daytime::Day);
        let mut found = [0, 0];
        while t.clock < TIME {
            for (i, e) in t.advance(0.05, &[None, None], &[1.0, 0.35], &sky()) {
                if let Event::Found { sight, new } = e {
                    assert!(t.open(sight) && new == !t.flyers[i].known[sight]);
                    found[i] += 1;
                }
            }
        }
        for i in 0..2 {
            assert_eq!(t.flyers[i].count(), found[i]);
        }
        // Un buen piloto llega a la insignia de 25.
        println!("rincones de la CPU, la mejor y la peor: {found:?}");
        assert!((25..=60).contains(&found[0]) && (6..=24).contains(&found[1]), "{found:?}");
        assert!(t.flyers[0].total() >= found[0]);
    }

    /// Se puede volar lo bastante cerca de cada rincón, por debajo del puente y dentro del volcán.
    #[test]
    fn every_place_can_be_reached() {
        let sky = sky();
        for t in Daytime::ALL {
            for (k, s) in SIGHTS.iter().enumerate().filter(|s| s.1.when.at(t)) {
                let at = s.at();
                // El punto más bajo al que se puede llegar justo encima.
                let low = Vec3::new(at.x, at.y.max(sky.floor(at.x, at.z)), at.z);
                assert!(low.distance(at) < s.radius + NEAR - 4.0, "{k} {}: {}", s.name, low.distance(at));
            }
        }
        let mut t = Tour::new(&[vec![]], Daytime::Day);
        let mut got = vec![];
        t.flyers[0].plane = Plane::new(Vec3::new(0.0, 7.0, 380.0), 0.0);
        (0..100).for_each(|_| got.extend(t.advance(0.05, &[Some(Stick::default())], &[0.0], &sky)));
        assert!(got.iter().any(|e| e.1 == Event::Bridge));
        let hole = SIGHTS[0].at();
        t.flyers[0].plane = Plane::new(hole + Vec3::new(0.0, 60.0, 170.0), std::f32::consts::PI);
        for _ in 0..240 {
            let s = Stick { brake: true, ..fly_to(&t.flyers[0].plane, hole + Vec3::Y * 8.0, 2.0) };
            got.extend(t.advance(0.05, &[Some(s)], &[0.0], &sky));
        }
        assert!(got.iter().any(|e| e.1 == Event::Crater), "se puede entrar en el volcán");
    }
}
