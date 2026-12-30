//! La piragua: cada palada empuja y gira, el ritmo hace correr y la corriente se lo lleva todo río
//! abajo. Cuentas puras, a paso fijo.

use bevy::prelude::*;

use crate::motion::Side;

pub const STEP: f32 = 1.0 / 60.0;
/// Segundos entre dos paladas buenas, y lo que se perdona.
pub const BEAT: f32 = 0.62;
const LOOSE: f32 = 0.30;
/// Paladas más seguidas que esto solo salpican.
const RUSH: f32 = 0.24;
/// Radio con el que choca.
pub const HULL: f32 = 0.75;

/// Lo que ha salido de una palada.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub side: Side,
    /// A ritmo y al lado contrario que la anterior.
    pub perfect: bool,
    /// Seguida del mismo lado: gira.
    pub turn: bool,
    /// Lo que ha empujado, de 0 a 1.
    pub push: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Canoe {
    pub pos: Vec3,
    pub vel: Vec3,
    /// Con 0 mira a +Z; girar a la derecha lo baja.
    pub yaw: f32,
    pub spin: f32,
    /// Ritmo cogido, de 0 a 1: cada palada perfecta lo sube.
    pub flow: f32,
    /// Segundos desde la última palada, y de qué lado fue.
    pub since: f32,
    pub last: Option<Side>,
}

/// Rumbo de un giro.
pub fn dir(yaw: f32) -> Vec3 {
    Vec3::new(yaw.sin(), 0.0, yaw.cos())
}

pub fn right(f: Vec3) -> Vec3 {
    Vec3::new(-f.z, 0.0, f.x)
}

/// Lo que hay que girar para ir de `yaw` hacia `to`: positivo, a la izquierda.
pub fn off(yaw: f32, to: Vec3) -> f32 {
    let d = to.x.atan2(to.z) - yaw;
    (d + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

impl Canoe {
    pub fn new(pos: Vec3, to: Vec3) -> Self {
        Self { pos, vel: Vec3::ZERO, yaw: to.x.atan2(to.z), spin: 0.0, flow: 0.0, since: 9.0, last: None }
    }

    pub fn dir(&self) -> Vec3 {
        dir(self.yaw)
    }

    pub fn speed(&self) -> f32 {
        self.vel.with_y(0.0).length()
    }

    /// Mete la pala. `power`, lo fuerte del gesto (0–1); `skill`, lo que rinde (1 en las personas).
    pub fn stroke(&mut self, side: Side, power: f32, skill: f32) -> Stroke {
        let gap = std::mem::replace(&mut self.since, 0.0);
        let turn = self.last == Some(side);
        self.last = Some(side);
        // La izquierda empuja el morro a la derecha, y al revés.
        let way = if side == Side::Left { -1.0 } else { 1.0 };
        if gap < RUSH {
            self.flow *= 0.8;
            return Stroke { side, perfect: false, turn, push: 0.1 };
        }
        let timing = (1.0 - ((gap - BEAT).abs() - 0.10).max(0.0) / LOOSE).clamp(0.0, 1.0);
        let perfect = !turn && timing > 0.6;
        self.flow = if perfect { (self.flow + 0.14).min(1.0) } else if turn { self.flow * 0.85 } else { self.flow * 0.70 };
        // Ir más despacio que el compás no castiga: cada palada empuja entera.
        let push = (0.70 + 0.30 * power.clamp(0.0, 1.0)) * (0.62 + 0.13 * timing + 0.25 * self.flow) * skill;
        self.vel += self.dir() * push * 1.95;
        self.spin += way * if turn { 0.62 } else { 0.24 };
        Stroke { side, perfect, turn, push }
    }

    /// Un paso. `current` es la velocidad del agua; `to`, hacia dónde encara la corriente, con
    /// `align` de fuerza.
    pub fn step(&mut self, current: Vec3, to: Vec3, align: f32) {
        let dt = STEP;
        self.since += dt;
        if self.since > 1.4 {
            self.flow = (self.flow - 0.5 * dt).max(0.0);
        }
        let f = self.dir();
        let r = right(f);
        let rel = self.vel - current;
        let (ahead, slide) = (rel.dot(f), rel.dot(r));
        // El agua frena de proa mucho menos que de lado.
        let ahead = ahead - (0.13 * ahead.abs() + 0.10) * ahead * dt;
        let slide = slide * (-2.6 * dt).exp();
        self.vel = current + f * ahead + r * slide;
        self.spin *= (-2.3 * dt).exp();
        self.yaw += (self.spin + off(self.yaw, to).clamp(-0.9, 0.9) * align) * dt;
        self.pos += self.vel * dt;
    }

    /// Empujón blando para salir de algo redondo. Devuelve la fuerza del golpe si lo había.
    pub fn shove(&mut self, at: Vec3, r: f32) -> Option<f32> {
        let d = (self.pos - at).with_y(0.0);
        if d.length() >= r + HULL {
            return None;
        }
        let out = d.normalize_or(right(self.dir()));
        self.pos += out * (r + HULL - d.length());
        let into = -self.vel.dot(out);
        if into > 0.0 {
            self.vel += out * into * 1.25;
            // De frente siempre resbala hacia un lado: nunca se queda clavada.
            let side = if out.dot(right(self.dir())) >= 0.0 { 1.0 } else { -1.0 };
            self.vel += right(self.dir()) * side * 0.5;
            self.spin -= side * 0.35;
        }
        Some(into.max(0.0))
    }

    /// La orilla: `side` metros a la derecha del eje de un río que va hacia `along`.
    pub fn bank(&mut self, side: f32, half: f32, across: Vec3) -> Option<f32> {
        let over = side.abs() - (half - 1.0);
        if over <= 0.0 {
            return None;
        }
        let inward = -across * side.signum();
        self.pos += inward * over.min(0.25);
        let into = -self.vel.dot(inward);
        if into > 0.0 {
            self.vel += inward * into * 1.1;
            self.vel *= 0.985;
        }
        Some(into.max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rema `seconds` con lo que diga `f` de cada palada: el lado y los segundos hasta la siguiente.
    fn paddle(seconds: f32, current: Vec3, align: f32, f: impl Fn(usize) -> (Side, f32)) -> Canoe {
        let mut c = Canoe::new(Vec3::ZERO, Vec3::Z);
        let (mut k, mut wait) = (0, 0.0);
        for _ in 0..(seconds / STEP) as usize {
            wait -= STEP;
            if wait <= 0.0 {
                let (side, gap) = f(k);
                c.stroke(side, 0.7, 1.0);
                (k, wait) = (k + 1, wait + gap);
            }
            c.step(current, Vec3::Z, align);
        }
        c
    }

    fn both(k: usize) -> Side {
        if k.is_multiple_of(2) { Side::Left } else { Side::Right }
    }

    #[test]
    fn alternating_in_rhythm_is_fast_and_straight() {
        let good = paddle(20.0, Vec3::ZERO, 0.0, |k| (both(k), BEAT));
        assert!(good.pos.x.abs() < 6.0 && good.flow > 0.95, "{good:?}");
        assert!((3.6..6.0).contains(&good.speed()), "{}", good.speed());
        let slow = paddle(20.0, Vec3::ZERO, 0.0, |k| (both(k), 1.2));
        let mad = paddle(20.0, Vec3::ZERO, 0.0, |k| (both(k), 0.15));
        assert!(good.pos.z > slow.pos.z * 1.2 && good.pos.z > mad.pos.z * 1.2, "{} {} {}", good.pos.z, slow.pos.z, mad.pos.z);
        assert!(slow.pos.z > 30.0, "despacio también se llega");
    }

    #[test]
    fn two_on_the_same_side_turn_the_other_way() {
        let l = paddle(3.0, Vec3::ZERO, 0.0, |_| (Side::Left, BEAT));
        let r = paddle(3.0, Vec3::ZERO, 0.0, |_| (Side::Right, BEAT));
        // Mirando a +Z, la derecha es −X.
        assert!(l.yaw < -0.6 && l.pos.x < -0.5 && (l.yaw + r.yaw).abs() < 1e-3, "{l:?}");
    }

    #[test]
    fn the_current_carries_and_faces_it_downstream() {
        let mut c = Canoe::new(Vec3::ZERO, Vec3::X);
        for _ in 0..600 {
            c.step(Vec3::Z * 2.0, Vec3::Z, 0.6);
        }
        assert!((c.speed() - 2.0).abs() < 0.1 && off(c.yaw, Vec3::Z).abs() < 0.1 && c.pos.z > 15.0);
    }

    #[test]
    fn rocks_and_banks_are_soft_and_never_trap_it() {
        let rock = Vec3::new(0.02, 0.0, 6.0);
        let mut c = Canoe::new(Vec3::ZERO, Vec3::Z);
        let mut hits = 0;
        for k in 0..(12.0 / STEP) as usize {
            if k % 37 == 0 { c.stroke(both(k / 37), 0.7, 1.0); }
            c.step(Vec3::Z * 1.5, Vec3::Z, 0.5);
            hits += c.shove(rock, 1.0).is_some_and(|h| h > 0.5) as usize;
            // Mirando a +Z, la derecha es −X.
            c.bank(-c.pos.x, 8.0, Vec3::NEG_X);
        }
        assert!(hits >= 1 && c.pos.z > 30.0 && c.pos.x.abs() < 7.3, "{hits} {c:?}");
    }
}
