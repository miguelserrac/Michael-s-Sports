//! Andar y correr en cualquier dirección sin que patinen los pies: mientras un pie está apoyado,
//! retrocede respecto al cuerpo justo lo que avanza el avatar.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::pose::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct Gait {
    /// Velocidad en el suelo, en los ejes del avatar y en sus unidades. Suavizada.
    pub speed: Vec2,
    /// Giro sobre sí mismo, en radianes por segundo.
    pub turn: f32,
    /// Por dónde va el ciclo, de 0 a 1.
    pub phase: f32,
    /// Lo que pesa la carrera sobre la postura de base, de 0 a 1.
    pub weight: f32,
}

/// Ciclos por segundo y parte del ciclo con el pie apoyado.
fn cadence(s: f32, sideways: f32) -> (f32, f32) {
    let duty = 0.62 + (0.27 - 0.62) * ((s - 0.8) / 3.6).clamp(0.0, 1.0);
    // Zancada más larga que la pierna, imposible: antes se dan más pasos.
    let longest = 0.60 - 0.22 * sideways;
    ((0.85 + 0.30 * s).max(s * duty / longest), duty)
}

/// Un pie: avance por su línea, altura y talón arriba.
fn step(phase: f32, duty: f32, travel: f32, lift: f32) -> (f32, f32, f32) {
    let p = phase.rem_euclid(1.0);
    if p < duty {
        let u = p / duty;
        return (travel * (0.5 - u), 0.0, 0.55 * ((u - 0.55) / 0.45).clamp(0.0, 1.0).powi(2));
    }
    // En el aire: sale y llega con la velocidad del suelo, para que no resbale al posarse.
    let u = (p - duty) / (1.0 - duty);
    let m = -travel * (1.0 - duty) / duty;
    let (u2, u3) = (u * u, u * u * u);
    let along = (2.0 * u3 - 3.0 * u2 + 1.0) * (-travel / 2.0) + (u3 - 2.0 * u2 + u) * m + (3.0 * u2 - 2.0 * u3) * (travel / 2.0) + (u3 - u2) * m;
    let up = (PI * u).sin();
    (along, lift * up * (1.15 - 0.55 * u), 0.55 * (1.0 - u).powi(2) + (0.9 * lift / 0.26) * (PI * u.sqrt()).sin().max(0.0) * (1.0 - u))
}

impl Gait {
    /// `speed`: velocidad real de este fotograma; `turn`: lo que gira por segundo.
    pub fn advance(&mut self, speed: Vec2, turn: f32, dt: f32) {
        // La velocidad se sigue de cerca: si se retrasa, los pies patinan.
        let near = 1.0 - (-28.0 * dt).exp();
        self.speed += (speed - self.speed) * near;
        self.turn += (turn - self.turn) * (1.0 - (-10.0 * dt).exp());
        let s = self.speed.length();
        let busy = s.max(self.turn.abs() * 0.16);
        let want = ((busy - 0.12) / 0.45).clamp(0.0, 1.0);
        self.weight += (want - self.weight) * (1.0 - (-(if want > self.weight { 16.0 } else { 9.0 }) * dt).exp());
        if self.weight < 1e-3 {
            // El próximo primer paso sale siempre del mismo sitio.
            (self.weight, self.phase) = (0.0, 0.32);
        } else {
            self.phase = (self.phase + cadence(busy, self.sideways()).0 * dt).fract();
        }
    }

    fn sideways(&self) -> f32 {
        let s = self.speed.length();
        if s < 0.05 { 0.0 } else { (self.speed.x / s).abs() }
    }

    /// Pone la zancada sobre una postura. `arms`: los brazos van sueltos y acompañan.
    pub fn apply(&self, base: Pose, arms: f32) -> Pose {
        if self.weight <= 0.0 {
            return base;
        }
        let s = self.speed.length();
        let busy = s.max(self.turn.abs() * 0.16);
        let dir = if s > 0.05 { self.speed / s } else { Vec2::Y };
        let sideways = self.sideways();
        let (rate, duty) = cadence(busy, sideways);
        let run = ((s - 1.4) / 2.6).clamp(0.0, 1.0);
        let travel = s * duty / rate;
        let lift = 0.045 + 0.19 * run * (1.0 - 0.6 * sideways) + 0.03 * sideways;
        let mut p = base;
        let forward = dir.y;
        let half = 0.085 - 0.03 * run * forward.abs() + 0.10 * sideways;
        for i in 0..2 {
            let (a, up, heel) = step(self.phase + i as f32 * 0.5, duty, travel, lift);
            // Hacia atrás se pisa con la punta.
            let heel = if forward < -0.3 { 0.25 + 0.3 * up / lift } else { heel * forward.max(0.25) };
            p.feet[i] = v(side(i) * half + dir.x * a, up, dir.y * a);
            p.toes[i] = v(heel, side(i) * 0.10 + dir.x * 0.25 * forward.max(0.0), 0.0);
            p.knees[i] = Vec3::ZERO;
        }
        // La cadera sube en el vuelo y baja al recibir el peso: dos veces por ciclo.
        let beat = (self.phase - duty * 0.5) * 2.0 * TAU;
        p.root.y = base.root.y.min(0.0) * 0.55 - 0.028 - 0.045 * run - 0.05 * sideways * (0.4 + run) - (0.012 + 0.026 * run) * beat.cos();
        let swing = ((self.phase - duty * 0.5 + 0.25) * TAU).sin();
        // Tronco hacia donde va; la cadera acompaña a la pierna y los hombros van al revés.
        let lean = 0.05 + 0.20 * run;
        p.hips.y += 0.16 * swing * forward * (0.4 + 0.6 * run);
        p.hips.z += 0.035 * swing;
        p.chest.x += lean * forward;
        p.chest.z -= lean * 0.8 * dir.x;
        p.chest.y -= 0.30 * swing * forward * (0.4 + 0.6 * run);
        p.head.x -= lean * 0.7 * forward;
        p.head.z += lean * 0.5 * dir.x;
        p.head.y += 0.13 * swing * forward * (0.4 + 0.6 * run);
        if arms > 0.0 {
            for i in 0..2 {
                // Cada brazo, con la pierna contraria.
                let k = swing * -side(i) * forward.signum();
                let walk = v(side(i) * 0.245, -0.425 + 0.035 * k.abs(), 0.05 + 0.17 * k);
                let fast = v(side(i) * (0.235 - 0.09 * k), -0.225 + 0.115 * k, 0.09 + 0.235 * k);
                let run = (run * 1.5).min(1.0);
                p.hands[i] = p.hands[i].lerp(walk.lerp(fast, run), arms);
                p.elbows[i] = p.elbows[i].lerp(v(side(i) * 0.30, 0.1, -1.0), arms);
                let thumb = v(-side(i) * 0.25, -0.25 + 1.3 * run, 1.0 - 0.3 * run);
                p.tools[i] = p.tools[i].lerp(thumb.normalize(), arms);
                p.palms[i] = p.palms[i].lerp(v(-side(i), 0.0, -0.1), arms);
                p.curl[i] = p.curl[i].lerp(Vec3::splat(0.3 + 0.45 * run), arms);
            }
        }
        for i in 0..2 {
            p.hands[i].y += (1.0 - arms) * 0.014 * beat.cos() * (0.4 + run);
        }
        base.lerp(&p, self.weight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Con el avatar en marcha, un pie apoyado se queda quieto en el mundo.
    #[test]
    fn planted_feet_do_not_skate() {
        for (vx, vz) in [(0.0, 1.0), (0.0, 3.0), (0.0, 6.0), (2.0, 0.0), (0.0, -2.0), (-1.5, 2.0)] {
            let (mut g, dt) = (Gait::default(), 1.0 / 120.0);
            let speed = Vec2::new(vx, vz);
            let mut at = Vec2::ZERO;
            let mut last: [Option<Vec2>; 2] = [None; 2];
            let mut worst = 0.0f32;
            let mut steps = 0;
            for k in 0..600 {
                g.advance(speed, 0.0, dt);
                at += speed * dt;
                let p = g.apply(Pose::stand(), 1.0);
                assert!(p.is_finite());
                for i in 0..2 {
                    let world = p.feet[i].xz() + at;
                    let down = p.feet[i].y < 1e-4;
                    if let (true, Some(was), true) = (down, last[i], k > 240) {
                        worst = worst.max(world.distance(was) / dt);
                        steps += 1;
                    }
                    last[i] = down.then_some(world);
                }
            }
            assert!(steps > 50 && worst < 0.25, "{vx} {vz}: patina a {worst} m/s ({steps})");
        }
    }
}
