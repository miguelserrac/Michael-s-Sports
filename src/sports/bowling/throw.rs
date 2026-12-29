//! Del gesto a la bola: qué tiro sale de un balanceo, cómo apunta la CPU y cuánto falla. Sin
//! azar propio: quien llama pone los números.

use bevy::math::{Vec2, Vec3};

use super::lane::{self, LANE};
use super::physics::{Kind, Launch, Solid, World};
use crate::motion::Swing;

/// Radianes de un brazo del todo cruzado.
const AIM: f32 = 0.085;

/// Lo que se puede mover quien tira a cada lado antes de lanzar.
pub const SHIFT: f32 = 0.40;

/// Sube despacio cerca de cero: un temblor de la muñeca no cuenta, un gesto claro sí.
fn eased(v: f32, k: f32) -> f32 {
    v * (k + (1.0 - k) * v.abs())
}

/// La bola que sale de un gesto hecho desde `x`. La fuerza da la velocidad; la dirección del
/// brazo, el rumbo; y la muñeca, el efecto.
pub fn launch(s: &Swing, x: f32) -> Launch {
    Launch { x, angle: AIM * eased(s.side, 0.45), speed: 4.8 + 4.2 * s.power.clamp(0.1, 1.25), spin: eased(s.spin, 0.25) }
}

pub fn kmh(speed: f32) -> f32 {
    speed * 3.6
}

/// Lo que falla una CPU según lo bien que juega: cuatro números al azar de media 0 y desviación 1
/// se convierten en un pequeño error de sitio, rumbo, fuerza y efecto.
pub fn slip(l: Launch, prowess: f32, r: [f32; 4]) -> Launch {
    let k = (1.06 - prowess).max(0.0);
    Launch { x: l.x + 0.012 * k * r[0], angle: l.angle + (0.0010 + 0.0125 * k) * r[1], speed: l.speed * (1.0 + 0.07 * k * r[2]), spin: (l.spin + (0.01 + 0.16 * k) * r[3]).clamp(-1.0, 1.0) }
}

/// Tiro de libro para un pleno: entra por el bolsillo con algo de efecto. `left`, en espejo.
pub fn pocket(left: bool) -> Launch {
    let k = if left { -1.0 } else { 1.0 };
    Launch { x: 0.20 * k, angle: 0.0046 * k, speed: 7.6, spin: -0.42 * k }
}

/// Lo que cae con un tiro, jugándolo entero en una copia de la pista.
pub fn preview(w: &World, l: Launch) -> usize {
    let mut w = w.clone();
    let up = w.standing();
    w.launch(l);
    for k in 0..480 * 6 {
        w.step();
        if k % 24 == 0 && w.ball.is_some_and(|b| b.pos.y < -0.2 || b.pos.z < -LANE - 1.2) && w.settled() {
            break;
        }
    }
    up - w.standing()
}

/// Tiros que prueba la CPU cuando quedan bolos sueltos: rectos, de lado a lado de la pista.
pub fn candidates(up: &[Vec2]) -> Vec<Launch> {
    let mut v = vec![];
    for p in up {
        for off in [-0.11, -0.055, 0.0, 0.055, 0.11] {
            let to = p.x + off;
            if to.abs() > lane::HALF - 0.04 || v.iter().any(|l: &Launch| (l.x + l.angle * -p.y - to).abs() < 0.02) {
                continue;
            }
            // Cruzando la pista hay más madera que pisar.
            let x = (-0.7 * to).clamp(-SHIFT, SHIFT);
            v.push(Launch { x, angle: ((to - x) / -p.y).atan(), speed: 7.2, spin: 0.0 });
        }
    }
    v
}

/// De los tiros probados, el que más tira; y entre iguales, el que tiene mejores vecinos: el que
/// perdona un fallo.
pub fn choose(tried: &[(Launch, usize)]) -> Option<Launch> {
    let near = |l: &Launch| tried.iter().filter(|(o, _)| (o.angle - l.angle).abs() < 0.0045).map(|(_, n)| *n as f32).sum::<f32>() / tried.iter().filter(|(o, _)| (o.angle - l.angle).abs() < 0.0045).count().max(1) as f32;
    tried.iter().max_by(|a, b| (a.1 as f32 + 0.8 * near(&a.0)).total_cmp(&(b.1 as f32 + 0.8 * near(&b.0)))).map(|t| t.0)
}

/// Pista de siempre, con sus canalones y su foso, y sin bolos.
pub fn classic() -> Vec<Solid> {
    lane::solids(lane::HALF, Kind::Lane, -1.0..LANE)
}

/// Punto de la pista por el que pasaría la bola a `z` metros, sin contar el efecto.
pub fn line(l: &Launch, z: f32) -> Vec3 {
    Vec3::new(l.x + l.angle.tan() * z, 0.0, -z)
}
