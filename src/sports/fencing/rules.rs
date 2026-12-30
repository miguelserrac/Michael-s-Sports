//! Cortes y guardias: geometría y números del combate, sin pantalla. Una dirección va de 0 a 7, en
//! el sentido del reloj desde arriba y vista **desde la espalda de quien ataca**.

use std::f32::consts::{FRAC_PI_4, PI};

use bevy::prelude::*;

use crate::motion::Swing;
use crate::sports::tennis::ai::mix;

/// Hacia dónde va un corte, en el plano de la pantalla de quien lo da (x a su derecha, y arriba).
pub fn way(dir: u8) -> Vec2 {
    let a = f32::from(dir % 8) * FRAC_PI_4;
    Vec2::new(a.sin(), a.cos())
}

/// La dirección más parecida a un vector.
pub fn nearest(v: Vec2) -> u8 {
    ((v.x.atan2(v.y) / FRAC_PI_4).round() as i32).rem_euclid(8) as u8
}

/// Cómo se dice, para el móvil.
pub fn label(dir: u8) -> &'static str {
    ["hacia arriba", "arriba a la derecha", "a la derecha", "abajo a la derecha", "hacia abajo", "abajo a la izquierda", "a la izquierda", "arriba a la izquierda"][dir as usize % 8]
}

/// El corte de un gesto. Una estocada sin barrido baja de frente.
pub fn cut_of(s: &Swing) -> (u8, Vec2) {
    let v = Vec2::new(s.side, s.lift);
    let v = if v.length() < 0.15 { Vec2::NEG_Y } else { v.normalize() };
    (nearest(v), v)
}

/// Cómo lo ve quien está enfrente.
pub fn mirror(v: Vec2) -> Vec2 {
    Vec2::new(-v.x, v.y)
}

/// La hoja, vista desde detrás de quien la lleva. Apuntando al frente no cruza nada: cuenta como
/// recta hacia arriba.
pub fn blade_line(q: Quat) -> Vec2 {
    let d = q * Vec3::NEG_Z;
    let v = Vec2::new(d.x, d.y);
    if v.length() < 0.30 { Vec2::Y } else { v.normalize() }
}

/// Lo cruzadas que están dos líneas: 0 la misma, 1 en escuadra.
pub fn crossing(a: Vec2, b: Vec2) -> f32 {
    a.perp_dot(b).abs()
}

/// Ángulo entre dos direcciones, en radianes.
pub fn between(a: Vec2, b: Vec2) -> f32 {
    a.angle_to(b).abs().min(PI)
}

/// Lo que cambia con el nivel, de 0 (fácil) a 1 (difícil).
#[derive(Clone, Copy, Debug)]
pub struct Tuning {
    /// Cruce mínimo para que la guardia de una persona pare un corte.
    pub cross: f32,
    /// Lo que se ve venir un golpe de la CPU.
    pub warn: f32,
    /// Lo que dura el tambaleo tras chocar con una guardia: el de una persona y el de la CPU.
    pub daze: [f32; 2],
    /// Metros que empuja la CPU, frente a los de una persona.
    pub might: f32,
}

impl Tuning {
    pub fn level(k: f32) -> Self {
        Self { cross: mix(0.42, 0.68, k), warn: mix(0.95, 0.50, k), daze: [mix(0.55, 0.95, k), mix(1.25, 0.90, k)], might: mix(0.62, 1.0, k) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_cuts_go_round_the_clock() {
        assert!(way(0).distance(Vec2::Y) < 1e-5 && way(2).distance(Vec2::X) < 1e-5 && way(4).distance(Vec2::NEG_Y) < 1e-5);
        assert!((0..8).all(|d| nearest(way(d)) == d && nearest(way(d) * 0.3 + way(d).perp() * 0.08) == d));
        assert_eq!(cut_of(&Swing::new(0.5).side(0.7).lift(0.7)).0, 1);
        assert_eq!(cut_of(&Swing::new(0.5)).0, 4);
    }

    #[test]
    fn a_crossed_blade_stops_a_cut_and_a_parallel_one_does_not() {
        let up = blade_line(Quat::from_rotation_x(1.3));
        assert!(up.distance(Vec2::Y) < 0.01);
        for k in [0.0, 0.5, 1.0] {
            let t = Tuning::level(k);
            assert!(crossing(up, way(2)) > t.cross && crossing(up, way(4)) < t.cross);
        }
        // En fácil también vale quedarse a medias.
        assert!(crossing(up, way(1)) > Tuning::level(0.5).cross && crossing(up, way(1)) > Tuning::level(1.0).cross);
    }

    #[test]
    fn who_is_in_front_sees_it_the_other_way() {
        assert_eq!(nearest(mirror(way(1))), 7);
        assert_eq!(nearest(mirror(way(4))), 4);
        // Las dos diagonales cambian de línea.
        assert!(crossing(mirror(way(1)), way(1)) > 0.99);
    }
}
