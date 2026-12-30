//! La vuelta que da la lancha por la bahía y dónde quedan la tabla y las rampas flotantes.
//! En coordenadas de la sede.

use bevy::prelude::*;

use crate::island::{Curve, Spot};

/// Velocidad de la lancha, en m/s, y largo del cabo.
pub const SPEED: f32 = 11.5;
pub const ROPE: f32 = 17.0;
/// Rampas: metro de la vuelta (de 0 a 1) y metros a la derecha del rumbo.
const RAMPS: [(f32, f32); 5] = [(0.12, 6.3), (0.33, -6.3), (0.52, 6.3), (0.72, -6.3), (0.91, 6.3)];
/// Ancho, alto y largo de una rampa.
pub const KICKER: Vec3 = Vec3::new(2.8, 1.25, 4.6);

/// Catamaranes con público, apartados de la vuelta.
pub const DECKS: [(f32, f32); 3] = [(-20.0, -50.0), (22.0, -108.0), (-82.0, -178.0)];

const LOOP: [(f32, f32); 12] = [
    (0.0, -35.0), (4.0, -75.0), (0.0, -115.0), (-15.0, -160.0), (-50.0, -195.0), (-98.0, -198.0),
    (-135.0, -165.0), (-146.0, -115.0), (-135.0, -62.0), (-105.0, -20.0), (-62.0, 0.0), (-22.0, -2.0),
];

pub struct Tow {
    pub curve: Curve,
    /// Metro de la vuelta por el que va la lancha.
    pub s: f32,
    pub ramps: Vec<Kicker>,
}

#[derive(Clone, Copy, Debug)]
pub struct Kicker {
    pub s: f32,
    pub side: f32,
    pub at: Vec3,
    pub dir: Vec3,
}

impl Tow {
    pub fn new() -> Self {
        let control: Vec<(Vec3, f32)> = LOOP.iter().map(|(x, z)| (Vec3::new(*x, 0.0, *z), 12.0)).collect();
        let curve = Curve::new(&control, true, 2.0);
        let len = curve.length();
        let ramps = RAMPS.iter().map(|(k, side)| { let p = curve.at(k * len); Kicker { s: k * len, side: *side, at: p.beside(*side).with_y(0.0), dir: p.dir } }).collect();
        Self { curve, s: 0.0, ramps }
    }

    pub fn run(&mut self, dt: f32) {
        self.s = (self.s + SPEED * dt).rem_euclid(self.curve.length());
    }

    pub fn boat(&self) -> Spot {
        self.curve.at(self.s)
    }

    /// Metro por el que va la tabla: el cabo no estira, así que abrirse la adelanta un poco.
    pub fn trail(&self, x: f32) -> f32 {
        self.s - (ROPE * ROPE - x * x).max(1.0).sqrt()
    }

    /// Dónde está la tabla a `x` metros a la derecha del rumbo, y hacia dónde va el agua.
    pub fn board(&self, x: f32) -> (Vec3, Vec3) {
        let p = self.curve.at(self.trail(x).rem_euclid(self.curve.length()));
        (p.beside(x).with_y(0.0), p.dir)
    }

    /// Rampa que se pisa entre dos instantes, por el metro en el que iba y en el que va.
    pub fn kicked(&self, from: f32, to: f32, x: f32) -> Option<usize> {
        let len = self.curve.length();
        self.ramps.iter().position(|r| {
            let lip = r.s + KICKER.z / 2.0;
            let gap = (lip - from).rem_euclid(len);
            gap <= (to - from).rem_euclid(len).min(5.0) && (x - r.side).abs() < KICKER.x / 2.0 + 0.35
        })
    }

    /// Altura de la madera bajo la tabla, si está subiendo una rampa.
    pub fn deck(&self, s: f32, x: f32) -> Option<f32> {
        let len = self.curve.length();
        self.ramps.iter().find_map(|r| {
            let k = (s - r.s + KICKER.z / 2.0 + len / 2.0).rem_euclid(len) - len / 2.0;
            ((0.0..KICKER.z).contains(&k) && (x - r.side).abs() < KICKER.x / 2.0 + 0.35).then(|| rise(k / KICKER.z))
        })
    }
}

/// Perfil de la rampa, de 0 a 1.
pub fn rise(k: f32) -> f32 {
    KICKER.y * k.clamp(0.0, 1.0).powf(1.5)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Sport;
    use crate::island::{bay, sights::SIGHTS, venue};

    #[test]
    fn the_boat_keeps_clear_of_everything_in_the_bay() {
        let tow = Tow::new();
        let home = venue(Sport::Wakeboard).at;
        let (c, r) = bay();
        let len = tow.curve.length();
        println!("vuelta de {len:.0} m: {:.0} s", len / SPEED);
        let mut solid: Vec<(Vec3, f32)> = SIGHTS.iter().map(|s| s.at()).filter(|p| p.xz().distance(c.xz()) < r).map(|p| (p, 5.0)).collect();
        solid.push((venue(Sport::Fencing).at, 15.0));
        // Las gradas flotantes de las motos.
        solid.extend([(27.0, 88.0), (-26.0, 92.0)].map(|(x, z)| (Vec3::new(x, 0.0, z), 8.0)));
        solid.extend(DECKS.map(|(x, z)| (home + Vec3::new(x, 0.0, z), 6.0)));
        for s in 0..len as usize {
            let p = tow.curve.at(s as f32).pos + home;
            assert!(p.xz().distance(c.xz()) < r - 11.0, "{s} m: {}", p.xz().distance(c.xz()));
            for (at, q) in &solid {
                assert!(p.xz().distance(at.xz()) > q + 11.0, "a {s} m, {at} queda a {}", p.xz().distance(at.xz()));
            }
        }
    }

    #[test]
    fn the_rope_does_not_stretch_and_ramps_are_found() {
        let mut tow = Tow::new();
        tow.s = 90.0;
        for x in [-9.0, -3.0, 0.0, 6.0] {
            let d = tow.board(x).0.distance(tow.boat().pos);
            assert!((d - ROPE).abs() < 2.2, "{x}: {d}");
        }
        let r = tow.ramps[0];
        assert_eq!(tow.kicked(r.s + 1.0, r.s + 3.0, r.side), Some(0));
        assert_eq!(tow.kicked(r.s + 1.0, r.s + 3.0, r.side - 3.0), None);
        assert!(tow.deck(r.s + 2.0, r.side).is_some_and(|h| h > 0.8) && tow.deck(r.s + 9.0, r.side).is_none());
    }
}
