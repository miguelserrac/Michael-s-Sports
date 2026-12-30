//! El río: el tramo de cada modo, su corriente, las rocas, las puertas y los patos. En coordenadas
//! de la sede.

use bevy::prelude::*;

use crate::catalog::Sport;
use crate::decor::dice;
use crate::island::{Curve, Ground, river};
use crate::play::race::Track;

/// Dos palos colgados sobre el agua: hay que pasar por el medio.
#[derive(Clone, Copy, Debug)]
pub struct Gate {
    pub s: f32,
    pub side: f32,
    pub at: Vec3,
    pub dir: Vec3,
}

/// Media anchura de una puerta, y lo que se perdona.
pub const GATE: f32 = 1.9;

#[derive(Clone, Copy, Debug)]
pub struct Rock {
    pub s: f32,
    pub side: f32,
    pub at: Vec3,
    pub r: f32,
}

/// Una familia de patos que cruza de orilla a orilla.
#[derive(Clone, Copy, Debug)]
pub struct Ducks {
    pub s: f32,
    pub phase: f32,
}

pub struct Course {
    pub track: Track,
    pub gates: Vec<Gate>,
    pub rocks: Vec<Rock>,
    pub ducks: Vec<Ducks>,
    /// Todos a la vez y con empujones, sin puertas.
    pub race: bool,
}

/// El río entero, visto desde la sede.
pub fn stream() -> Curve {
    let ground = Ground { sport: Some(Sport::Canoe), view: None };
    let r = river();
    let points: Vec<(Vec3, f32)> = r.points.iter().zip(&r.half).map(|(p, h)| (ground.to_world(*p), *h)).collect();
    Curve::new(&points, false, 2.0)
}

/// El descenso sale de la poza de la cascada; la carrera acaba en la desembocadura, en la bahía.
pub fn course(option: usize) -> Course {
    let race = option == 1;
    let curve = stream();
    let len = curve.length();
    let (from, to) = if race { (len - 26.0 - 440.0, len - 26.0) } else { (24.0, 24.0 + 440.0) };
    let track = Track::stretch(curve, from, to);
    let mut gates = vec![];
    if !race {
        let mut s = 36.0;
        while s < track.length - 25.0 {
            let k = gates.len();
            let p = track.at(s);
            let wide = (p.half - GATE - 2.2).max(0.0);
            // De lado a lado, cada vez más.
            let side = if k % 2 == 0 { 1.0 } else { -1.0 } * wide * (0.35 + 0.6 * dice(k * 3 + 1)) * (0.5 + 0.5 * s / track.length);
            gates.push(Gate { s, side, at: p.beside(side), dir: p.dir });
            s += 37.0;
        }
    }
    let mut rocks = vec![];
    let mut s = 24.0;
    while s < track.length - 22.0 {
        let k = rocks.len();
        let p = track.at(s);
        // Lejos de las puertas y siempre con paso de sobra por un lado.
        if gates.iter().all(|g: &Gate| (g.s - s).abs() > 9.0) {
            let side = (0.18 + 0.50 * dice(k * 7 + 5)) * p.half * if k % 2 == 0 { -1.0 } else { 1.0 };
            rocks.push(Rock { s, side, at: p.beside(side), r: 0.75 + 0.55 * dice(k * 5 + 2) });
            s += if race { 23.0 } else { 18.5 };
        } else {
            s += 4.0;
        }
    }
    let ducks = [0.27, 0.58, 0.83].map(|k| Ducks { s: k * track.length, phase: k * 7.0 }).to_vec();
    Course { track, gates, rocks, ducks, race }
}

impl Course {
    /// Velocidad del agua: corre más donde más cae el río, y en el centro más que en la orilla.
    pub fn current(&self, done: f32, side: f32) -> Vec3 {
        let p = self.track.at(done);
        let fall = (-p.dir.y).clamp(0.0, 0.06);
        let edge = 1.0 - 0.45 * (side / p.half).powi(2).min(1.0);
        p.dir.with_y(0.0).normalize_or(Vec3::Z) * (0.8 + 62.0 * fall) * edge
    }

    /// Lo revuelta que baja el agua, de 0 a 1.
    pub fn rough(&self, done: f32) -> f32 {
        ((-self.track.at(done).dir.y - 0.012) / 0.014).clamp(0.0, 1.0)
    }

    /// Por dónde conviene ir, en metros a la derecha del eje: por las puertas y lejos de las rocas.
    pub fn lane(&self, done: f32) -> f32 {
        let after = self.gates.iter().position(|g| g.s > done);
        let side = match after {
            None => self.gates.last().map_or(0.0, |g| g.side * (1.0 - (done - g.s) / 25.0).clamp(0.0, 1.0)),
            Some(k) => {
                let (b, a) = (self.gates[k], if k > 0 { (self.gates[k - 1].s, self.gates[k - 1].side) } else { (0.0, 0.0) });
                let u = ((done - a.0) / (b.s - a.0).max(1.0)).clamp(0.0, 1.0);
                a.1 + (b.side - a.1) * u * u * (3.0 - 2.0 * u)
            }
        };
        self.rocks.iter().filter(|r| (r.s - done).abs() < 11.0).fold(side, |v, r| {
            let near = 1.0 - ((r.s - done).abs() - 3.5).max(0.0) / 7.5;
            let room = r.r + 1.9;
            let gap = v - r.side;
            if gap.abs() > room { return v }
            // Por el lado del centro, que siempre tiene sitio.
            let to = r.side - r.side.signum() * room;
            v + (to - v) * near.clamp(0.0, 1.0)
        })
    }

    /// Dónde está la familia de patos `k`, cuánto a la derecha y hacia dónde nada.
    pub fn duck(&self, k: usize, t: f32) -> (f32, f32) {
        let d = self.ducks[k];
        let half = self.track.at(d.s).half - 2.0;
        let a = t * 0.28 + d.phase;
        (a.sin() * half, a.cos().signum())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_courses_fit_the_river_and_always_leave_a_way() {
        for option in 0..2 {
            let c = course(option);
            println!("{option}: {} puertas, {} rocas, río de {:.0} m", c.gates.len(), c.rocks.len(), c.track.curve.length());
            assert!(c.track.from > 10.0 && c.track.from + c.track.length < c.track.curve.length() - 8.0);
            assert!(c.rocks.len() >= 10);
            for r in &c.rocks {
                let half = c.track.at(r.s).half;
                assert!(half - 1.0 + r.side.abs() - r.r > 4.0, "a la roca de {} no se le ve paso", r.s);
                assert!(c.gates.iter().all(|g| g.at.distance(r.at) > GATE + r.r + 1.5));
            }
            for s in 0..c.track.length as usize {
                let (s, half) = (s as f32, c.track.at(s as f32).half);
                let side = c.lane(s);
                assert!(side.abs() < half - 1.2, "{s}: {side} de {half}");
                for r in c.rocks.iter().filter(|r| (r.s - s).abs() < 1.0) {
                    assert!((side - r.side).abs() > r.r + 1.0, "{option}: la trazada pisa la roca de {}", r.s);
                }
                for g in c.gates.iter().filter(|g| (g.s - s).abs() < 0.6) {
                    assert!((side - g.side).abs() < 0.8, "{option}: la trazada se salta la puerta de {}", g.s);
                }
                // La corriente empuja río abajo y nunca es imposible.
                let v = c.current(s, 0.0);
                assert!((0.7..5.0).contains(&v.length()) && v.dot(c.track.at(s).dir) > 0.0, "{s} {v}");
            }
        }
        assert!(course(0).gates.len() >= 9);
    }
}
