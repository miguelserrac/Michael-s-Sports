//! La CPU con la pala: lleva el compás, alterna y da dos seguidas del mismo lado para girar.

use bevy::prelude::*;

use super::course::Course;
use super::physics::{BEAT, Canoe, off};
use crate::motion::Side;

/// Azar propio, para que las pruebas se repitan.
#[derive(Clone, Copy, Debug)]
pub struct Rand(pub u64);

impl Rand {
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f32) / (1u64 << 31) as f32
    }

    /// Alrededor de cero, casi siempre entre −1 y 1.
    pub fn noise(&mut self) -> f32 {
        self.unit() + self.unit() + self.unit() - 1.5
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Pilot {
    /// Segundos hasta la próxima palada.
    wait: f32,
    /// Error de colocación de ahora mismo, y hasta cuándo.
    drift: f32,
    until: f32,
}

impl Pilot {
    /// ¿Mete la pala en este paso? `done`, el metro por el que va.
    pub fn stroke(&mut self, c: &Course, boat: &Canoe, done: f32, skill: f32, dt: f32, rand: &mut Rand) -> Option<Side> {
        self.wait -= dt;
        self.until -= dt;
        if self.until <= 0.0 {
            self.until = 1.5 + 2.0 * rand.unit();
            self.drift = rand.noise() * 3.6 * (1.05 - skill);
        }
        if self.wait > 0.0 {
            return None;
        }
        self.wait = (BEAT + 0.20 * (1.0 - skill) + 0.22 * (1.05 - skill) * rand.noise()).max(0.28);
        let ahead = 5.0 + boat.speed() * 1.0;
        let half = c.track.at(done + ahead).half - 1.6;
        let to = c.track.at(done + ahead).beside((c.lane(done + ahead) + self.drift).clamp(-half, half));
        let turn = off(boat.yaw + boat.spin * 0.35, to - boat.pos);
        let next = if boat.last == Some(Side::Left) { Side::Right } else { Side::Left };
        // La izquierda gira a la derecha.
        let want = if turn > 0.0 { Side::Right } else { Side::Left };
        Some(if turn.abs() > 0.16 { want } else { next })
    }
}
