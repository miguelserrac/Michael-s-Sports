//! Vuelo, bote y red de una bola de tenis de mesa, en metros y segundos. Pesa tan poco que el aire
//! la frena y el efecto la tuerce de verdad. Lo que calcula `over` es exactamente lo que luego hace
//! la bola: las dos usan el mismo paso fijo (`STEP`).
//!
//! La mesa está centrada en el origen, con la red en `z = 0`, a lo ancho de `x`; el suelo es `y = 0`.

use std::f32::consts::FRAC_1_SQRT_2;

use bevy::prelude::*;

/// Mitad del ancho y del largo de la mesa, y su altura.
pub const HALF: f32 = 0.7625;
pub const LONG: f32 = 1.37;
pub const TABLE: f32 = 0.76;
/// Alto de la red sobre la mesa, y hasta dónde sobresale por los lados.
pub const NET: f32 = 0.1525;
pub const POST: f32 = 0.915;
/// Radio con el que se toca la mesa; se dibuja algo mayor, para verla desde el sofá.
pub const RADIUS: f32 = 0.026;
const TRUE_RADIUS: f32 = 0.02;
pub const STEP: f32 = 1.0 / 240.0;

const GRAVITY: f32 = 9.81;
/// ½·ρ·S/m de una bola de 2,7 g y su rozamiento, algo menor que el real para que corra más.
const AIR: f32 = 0.27;
const DRAG: f32 = 0.42;
/// Giro de un efecto a tope, en rad/s.
pub const SPIN: f32 = 270.0;
const BOUNCE: f32 = 0.87;
const GRIP: f32 = 0.60;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Ball {
    pub at: Vec3,
    pub v: Vec3,
    /// Velocidad angular, en rad/s.
    pub spin: Vec3,
}

/// Lo que toca la bola en un paso.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    /// Bota en la mesa: dónde y a qué velocidad llegaba.
    Table(Vec3, f32),
    Floor(Vec3, f32),
    /// Se queda en la red.
    Net(Vec3),
    /// La roza y pasa.
    Cord(Vec3),
}

/// Efecto de una bola que va hacia `dir`: `top` de −1 (cortada) a 1 (liftada) y `side`, lateral,
/// positivo si se va a la derecha de quien la ve alejarse, en el aire y otra vez al botar.
pub fn spin(dir: Vec3, top: f32, side: f32) -> Vec3 {
    let d = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::NEG_Z);
    (Vec3::Y.cross(d) * top + (d - Vec3::Y) * side * FRAC_1_SQRT_2) * SPIN
}

pub fn on_table(p: Vec3) -> bool {
    p.x.abs() <= HALF + RADIUS * 0.5 && p.z.abs() <= LONG + RADIUS * 0.5
}

impl Ball {
    fn pull(&self, v: Vec3) -> Vec3 {
        let speed = v.length();
        let mut a = Vec3::NEG_Y * GRAVITY - v * speed * AIR * DRAG;
        let turn = self.spin.length();
        if turn > 1.0 && speed > 0.1 {
            // Magnus: cuanto más gira respecto a lo que avanza, más tuerce.
            let lift = 1.0 / (2.0 + speed / (TRUE_RADIUS * turn));
            a += (self.spin / turn).cross(v) * speed * AIR * lift;
        }
        a
    }

    fn drift(&mut self) {
        // Punto medio: con este paso el error no llega al milímetro.
        let mid = self.v + self.pull(self.v) * STEP * 0.5;
        self.at += mid * STEP;
        self.v += self.pull(mid) * STEP;
    }

    /// Avanza `STEP`. Si toca algo, lo dice, ya con la velocidad que le queda.
    pub fn step(&mut self) -> Option<Touch> {
        let was = self.at;
        self.drift();
        if was.z != 0.0 && was.z.signum() != self.at.z.signum() {
            let p = was.lerp(self.at, was.z / (was.z - self.at.z));
            let over = p.y - TABLE - NET;
            if p.x.abs() < POST && p.y > TABLE {
                if over < 0.0 {
                    self.at = Vec3::new(p.x, p.y, was.z.signum() * (RADIUS + 0.01));
                    self.v = Vec3::new(self.v.x * 0.2, self.v.y.min(0.0) * 0.3, -self.v.z * 0.06);
                    self.spin = Vec3::ZERO;
                    return Some(Touch::Net(p));
                } else if over < RADIUS * 0.6 {
                    self.v = Vec3::new(self.v.x * 0.8, self.v.y.abs() * 0.3 + 0.7, self.v.z * 0.6);
                    self.spin *= 0.3;
                    return Some(Touch::Cord(p));
                }
            }
        }
        let top = TABLE + RADIUS;
        if was.y >= top - 1e-4 && self.at.y < top && on_table(self.at) {
            self.at.y = top;
            let hard = -self.v.y;
            self.land(BOUNCE, GRIP);
            return Some(Touch::Table(self.at, hard));
        }
        if self.at.y < RADIUS && self.v.y < 0.0 {
            self.at.y = RADIUS;
            let hard = -self.v.y;
            self.land(0.72, 0.5);
            return Some(Touch::Floor(self.at, hard));
        }
        None
    }

    /// Bote con agarre: la liftada sale disparada, la cortada se frena y la lateral se va de lado.
    fn land(&mut self, bounce: f32, grip: f32) {
        let hard = -self.v.y;
        let slip = Vec3::new(self.v.x, 0.0, self.v.z) + self.spin.cross(Vec3::NEG_Y * TRUE_RADIUS);
        let slip = Vec3::new(slip.x, 0.0, slip.z);
        // Una esfera hueca deja de resbalar al perder dos quintos del deslizamiento.
        let push = (grip * (1.0 + bounce) * hard).min(0.4 * slip.length());
        let way = slip.normalize_or_zero();
        self.v -= way * push;
        self.spin += Vec3::Y.cross(way) * push * 1.5 / TRUE_RADIUS;
        self.v.y = if hard < 0.25 { 0.0 } else { hard * bounce };
    }
}

/// El camino que va a seguir la bola.
#[derive(Clone, Debug, Default)]
pub struct Track {
    /// Una posición cada `Track::TICK`.
    pub path: Vec<Vec3>,
    /// Cuándo y dónde bota en la mesa.
    pub bounces: Vec<(f32, Vec3)>,
    /// Cuándo y dónde llega al suelo.
    pub floor: Option<(f32, Vec3)>,
    pub netted: bool,
    pub cord: bool,
}

impl Track {
    const EVERY: usize = 2;
    pub const TICK: f32 = STEP * Self::EVERY as f32;

    /// Hasta que llega al suelo o bota `bounces` veces.
    pub fn of(mut ball: Ball, bounces: usize) -> Self {
        let mut t = Track { path: vec![ball.at], ..default() };
        for k in 1..=(4.0 / STEP) as usize {
            let now = k as f32 * STEP;
            match ball.step() {
                Some(Touch::Table(p, _)) => t.bounces.push((now, p)),
                Some(Touch::Floor(p, _)) => t.floor = Some((now, p)),
                Some(Touch::Net(_)) => t.netted = true,
                Some(Touch::Cord(_)) => t.cord = true,
                None => {}
            }
            if k % Self::EVERY == 0 {
                t.path.push(ball.at);
            }
            if t.bounces.len() >= bounces || t.floor.is_some() {
                break;
            }
        }
        t
    }

    pub fn at(&self, t: f32) -> Vec3 {
        let k = (t / Self::TICK).max(0.0);
        let i = (k as usize).min(self.path.len().saturating_sub(1));
        match self.path.get(i) {
            Some(p) => p.lerp(self.path[(i + 1).min(self.path.len() - 1)], k.fract()),
            None => Vec3::ZERO,
        }
    }

    pub fn seconds(&self) -> f32 {
        self.path.len().saturating_sub(1) as f32 * Self::TICK
    }
}

/// Bola que sale de `from` y llega a la mesa en `to`, `time` segundos después, sin contar con la red.
pub fn aim(from: Vec3, to: Vec3, time: f32, top: f32, side: f32) -> Ball {
    let to = Vec3::new(to.x, TABLE + RADIUS, to.z);
    let mut ball = Ball { at: from, v: (to - from) / time + Vec3::Y * GRAVITY * time * 0.5, spin: spin(to - from, top, side) };
    let steps = (time / STEP).round().max(1.0) as usize;
    for _ in 0..12 {
        let mut b = ball;
        (0..steps).for_each(|_| b.drift());
        let miss = to - b.at;
        ball.v += miss / time;
        if miss.length() < 0.002 {
            break;
        }
    }
    ball
}

/// Altura a la que cruza la red, respecto a la cinta. `None` si no la cruza.
pub fn clearance(mut ball: Ball) -> Option<f32> {
    for _ in 0..700 {
        let was = ball.at;
        ball.drift();
        if was.z.signum() != ball.at.z.signum() {
            return Some(ball.at.y - TABLE - NET);
        }
        if ball.at.y < 0.0 {
            return None;
        }
    }
    None
}

/// Lo mismo que `aim`, pero más despacio si hace falta para pasar la red con ese margen. Devuelve
/// también lo que tarda.
pub fn over(from: Vec3, to: Vec3, time: f32, top: f32, side: f32, margin: f32) -> (Ball, f32) {
    let mut time = time;
    for _ in 0..24 {
        let ball = aim(from, to, time, top, side);
        if clearance(ball).is_some_and(|c| c >= margin) {
            return (ball, time);
        }
        time *= 1.07;
    }
    (aim(from, to, time, top, side), time)
}

/// El mismo golpe, pero se queda en la red.
pub fn into_net(ball: Ball) -> Ball {
    let mut b = ball;
    for _ in 0..40 {
        if clearance(b).is_none_or(|c| c < -0.05) {
            break;
        }
        b.v.y -= 0.12;
    }
    b
}

/// Dónde y cuándo llega la bola por segunda vez a la altura de la mesa, como si esta no tuviera fin.
/// `None` si se queda en la red.
fn second(mut b: Ball) -> Option<(f32, Vec3)> {
    let mut landed = false;
    for k in 1..=360 {
        let was = b.at;
        b.drift();
        if was.z * b.at.z < 0.0 && b.at.y < TABLE + NET + RADIUS {
            return None;
        }
        if b.at.y < TABLE + RADIUS && b.v.y < 0.0 {
            if landed {
                return Some((k as f32 * STEP, b.at));
            }
            landed = true;
            b.at.y = TABLE + RADIUS;
            b.land(BOUNCE, GRIP);
        }
    }
    None
}

/// Un saque: bota primero en el campo propio y luego en `to`. `quick`, de 0 a 1, lo rápido que se
/// quiere.
pub fn serve(from: Vec3, to: Vec3, quick: f32, top: f32, side: f32) -> Ball {
    let end = from.z.signum();
    let mut best = (f32::MAX, aim(from, to, 0.5, top, side));
    for a in 0..7 {
        let near = 0.62 + 0.10 * a as f32;
        for k in 0..12 {
            let t = 0.07 + 0.02 * k as f32;
            let mut x = from.x + (to.x - from.x) * 0.35;
            // El efecto la desvía: se corrige apuntando a otro lado.
            for _ in 0..5 {
                let b = aim(from, Vec3::new(x, 0.0, near * end), t, top, side);
                let Some((when, p)) = second(b) else { break };
                let cost = (p.z - to.z).abs() + (p.x - to.x).abs() + 0.3 * (when - (0.80 - 0.30 * quick)).abs();
                if cost < best.0 && x.abs() < HALF && p.x.abs() < HALF - 0.03 && p.z.abs() < LONG - 0.03 {
                    best = (cost, b);
                }
                x += (to.x - p.x) * 0.6;
            }
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: Vec3 = Vec3::new(0.1, 1.06, 1.75);

    /// Dónde está la bola `t` segundos después de su primer bote.
    fn after(b: Ball, t: f32) -> (Vec3, Vec3) {
        let track = Track::of(b, 2);
        let (when, p) = track.bounces[0];
        (p, track.at(when + t))
    }

    #[test]
    fn a_shot_lands_where_it_is_aimed() {
        for (top, side) in [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.2, 0.9), (0.0, -0.9)] {
            for (x, z) in [(-0.6, -1.2), (0.6, -0.5), (0.0, -0.9)] {
                let (b, t) = over(FROM, Vec3::new(x, 0.0, z), 0.42, top, side, 0.03);
                let track = Track::of(b, 1);
                let (when, p) = track.bounces[0];
                assert!(!track.netted && !track.cord && (when - t).abs() < 0.03, "{top} {side} {x} {z}: {track:?}");
                assert!((p.x - x).abs() < 0.03 && (p.z - z).abs() < 0.05, "{top} {side}: {p} y no {x} {z}");
            }
        }
    }

    #[test]
    fn spin_shows_after_the_bounce() {
        let go = |top, side| after(over(FROM, Vec3::new(0.0, 0.0, -0.8), 0.5, top, side, 0.05).0, 0.25);
        let run = |top| { let (a, b) = go(top, 0.0); a.z - b.z };
        println!("liftada {:.2}, plana {:.2}, cortada {:.2}, lateral {:.2}", run(1.0), run(0.0), run(-1.0), go(0.0, 1.0).1.x - go(0.0, 1.0).0.x);
        assert!(run(1.0) > run(0.0) + 0.15 && run(0.0) > run(-1.0) + 0.07);
        // Se va a la derecha de quien la ha golpeado, que mira hacia −z: +x.
        let kick = |side| { let (a, b) = go(0.0, side); b.x - a.x };
        assert!(kick(1.0) > kick(0.0) + 0.12 && kick(-1.0) < kick(0.0) - 0.12);
    }

    #[test]
    fn side_spin_curves_in_the_air_towards_the_same_side() {
        let straight = aim(FROM, Vec3::new(0.0, 0.0, -1.0), 0.5, 0.0, 0.0);
        let mut curved = Ball { spin: spin(Vec3::NEG_Z, 0.0, 1.0), ..straight };
        let mut plain = straight;
        (0..100).for_each(|_| { curved.drift(); plain.drift(); });
        assert!(curved.at.x > plain.at.x + 0.08, "{} {}", curved.at.x, plain.at.x);
    }

    #[test]
    fn a_serve_bounces_on_both_sides() {
        for end in [1.0f32, -1.0] {
            for quick in [0.0, 0.5, 1.0] {
                for (x, z) in [(-0.5, 0.95), (0.5, 1.15), (0.0, 0.7)] {
                    for (top, side) in [(0.0, 0.0), (0.7, 0.0), (-0.8, 0.3), (0.0, 0.8)] {
                        let to = Vec3::new(x, 0.0, -z * end);
                        let t = Track::of(serve(Vec3::new(0.3 * end, 1.0, 1.62 * end), to, quick, top, side), 2);
                        assert!(t.bounces.len() == 2 && !t.netted && !t.cord, "{to} {quick} {top} {side}: {:?}", t.bounces);
                        assert!(t.bounces[0].1.z * end > 0.0 && t.bounces[1].1.distance(to.with_y(TABLE)) < 0.4, "{to}: {:?}", t.bounces);
                    }
                }
            }
        }
    }

    #[test]
    fn the_net_stops_and_the_cord_slows() {
        let b = into_net(over(FROM, Vec3::new(0.0, 0.0, -1.0), 0.4, 0.0, 0.0, 0.03).0);
        assert!(Track::of(b, 2).netted);
        let mut low = Ball { at: Vec3::new(0.0, TABLE + NET + 0.015, 0.02), v: Vec3::new(0.0, -0.5, -5.0), spin: Vec3::ZERO };
        let touch = (0..10).find_map(|_| low.step());
        assert!(matches!(touch, Some(Touch::Cord(_))) && low.v.z < 0.0 && low.v.y > 0.0, "{touch:?}");
    }

    #[test]
    fn a_dead_ball_comes_to_rest() {
        let mut b = aim(FROM, Vec3::new(0.0, 0.0, -1.2), 0.4, 0.3, 0.0);
        for _ in 0..240 * 30 {
            b.step();
            assert!(b.at.is_finite() && b.at.y >= 0.0 && b.at.y < 3.0);
        }
        assert!(b.v.y.abs() < 0.3);
    }
}
