//! Lo que ha construido la gente de Isla Brisa: pueblo, faro, embarcadero, ruinas, puente…

use std::sync::LazyLock;

use bevy::prelude::*;

use super::relief::{self, BAY, BAY_R, Pad, noise, smooth};
use crate::catalog::Sport;

/// El faro, en la punta este.
pub const LIGHTHOUSE: Vec3 = Vec3::new(672.0, 20.0, 212.0);

/// El embarcadero: ángulo en la bahía y largo.
pub const PIER: (f32, f32) = (-0.60, 48.0);

/// La plaza del paseo donde se reúnen los avatares en los menús, mirando a la bahía.
pub const PLAZA: Vec3 = Vec3::new(-30.0, 3.0, -69.0);

/// Una casa del pueblo o un chiringuito del paseo, con la fachada (+Z) hacia la bahía.
pub struct House {
    pub at: Vec3,
    pub yaw: f32,
    pub kind: usize,
}

/// Punto a `d` metros tierra adentro del borde de la bahía, y giro que lo encara al agua.
pub fn shore(angle: f32, d: f32) -> (Vec2, f32) {
    let out = Vec2::new(angle.sin(), -angle.cos());
    (BAY + out * (BAY_R + d), (-out.x).atan2(-out.y))
}

pub fn houses() -> &'static [House] {
    static HOUSES: LazyLock<Vec<House>> = LazyLock::new(|| {
        let mut v = vec![];
        // El pueblo sube por la ladera en tres filas; faltan casas donde hay plazas y huertos.
        for (row, (d, y, n)) in [(43.0, 4.4, 10), (63.0, 7.2, 10), (84.0, 10.2, 8)].into_iter().enumerate() {
            for k in 0..n {
                if [(0, 6), (1, 2), (1, 7), (2, 4)].contains(&(row, k)) { continue }
                let a = -0.93 + 0.5 * (k as f32 + 0.5 * (row % 2) as f32) / n as f32 + 0.004 * ((k * 7 + row * 3) % 5) as f32;
                let (p, yaw) = shore(a, d + ((k * 5 + row) % 3) as f32);
                v.push(House { at: Vec3::new(p.x, y, p.y), yaw, kind: (k * 3 + row * 2) % 6 });
            }
        }
        // Al otro lado del río, unas cuantas de playa.
        for k in 0..5 {
            let (p, yaw) = shore(0.56 + k as f32 * 0.085, 43.0);
            v.push(House { at: Vec3::new(p.x, 4.4, p.y), yaw, kind: (k + 1) % 6 });
        }
        v
    });
    &HOUSES
}

pub(super) fn pads() -> Vec<Pad> {
    let mut v: Vec<Pad> = houses().iter().map(|h| Pad { at: h.at.xz(), yaw: h.yaw, half: Vec2::new(5.0, 5.0), y: h.at.y, blend: 7.0 }).collect();
    v.push(Pad { at: LIGHTHOUSE.xz(), yaw: 0.0, half: Vec2::splat(11.0), y: LIGHTHOUSE.y, blend: 22.0 });
    v
}

/// Sitio del paseo donde caben farolas y bancos: fuera de las pistas y del embarcadero.
pub(super) fn open_square(p: Vec2) -> bool {
    p.distance(shore(PIER.0, 0.0).0) > 5.0
        && p.distance(PLAZA.xz()) > 15.0
        && [Sport::Bowling, Sport::TableTennis].iter().all(|s| {
            let v = super::venue(*s);
            v.center().xz().distance(p) > v.flat.max_element() + 1.5
        })
}

/// Metro de la carretera en el que cruza el río.
pub(super) fn crossing() -> f32 {
    let (road, river) = (super::road(), super::river());
    let gap = |s: f32| { let p = road.at(s).pos; river.nearest(p).1.abs() };
    (0..(road.length() / 2.0) as usize).map(|k| k as f32 * 2.0).min_by(|a, b| gap(*a).total_cmp(&gap(*b))).unwrap_or(0.0)
}

/// Caminos: extremos, media anchura y firme (0,5 tierra, 1 adoquín).
pub(super) fn paths() -> Vec<(Vec2, Vec2, f32, f32)> {
    let mut v = vec![];
    let mut trail = |pts: &[(f32, f32)], w: f32, kind: f32| {
        v.extend(pts.windows(2).map(|s| (Vec2::from(s[0]), Vec2::from(s[1]), w, kind)));
    };
    // Calles del pueblo y cuestas que las cosen.
    for d in [53.0, 74.0] {
        let arc: Vec<(f32, f32)> = (0..=8).map(|k| shore(-0.95 + 0.54 * k as f32 / 8.0, d).0.into()).collect();
        trail(&arc, 2.6, 1.0);
    }
    for a in [-0.93, -0.79, -0.645, -0.5] {
        trail(&[shore(a, 28.0).0.into(), shore(a, 92.0).0.into()], 1.8, 1.0);
    }
    // Del paseo al polideportivo, y entre sus pistas.
    trail(&[(218.0, 96.0), (262.0, 60.0), (300.0, 20.0), (330.0, -20.0)], 2.2, 0.5);
    trail(&[(262.0, 60.0), (306.0, 120.0), (330.0, 150.0), (372.0, 196.0), (395.0, 210.0)], 2.2, 0.5);
    trail(&[(300.0, 20.0), (380.0, 66.0), (412.0, 82.0)], 2.2, 0.5);
    // Al faro.
    trail(&[(582.0, 176.0), (612.0, 192.0), (642.0, 204.0), (666.0, 211.0)], 2.0, 0.5);
    // A las ruinas, desde la carretera y desde la playa.
    trail(&[(-386.0, 300.0), (-350.0, 340.0), (-318.0, 392.0), (-300.0, 432.0)], 2.0, 0.5);
    trail(&[(-318.0, 392.0), (-262.0, 372.0), (-214.0, 350.0), (-186.0, 340.0)], 2.0, 0.5);
    // Senda del río hasta la cascada, y la que sube en zigzag al cráter.
    trail(&[(8.0, -132.0), (4.0, -170.0), (30.0, -200.0), (60.0, -222.0), (34.0, -262.0)], 1.5, 0.5);
    trail(&[(-162.0, -168.0), (-176.0, -230.0), (-150.0, -290.0), (-196.0, -330.0), (-150.0, -360.0), (-180.0, -410.0), (-128.0, -420.0), (-108.0, -440.0)], 1.5, 0.5);
    // Por las terrazas.
    trail(&[(-330.0, 176.0), (-356.0, 186.0), (-362.0, 200.0)], 1.8, 0.5);
    trail(&[(-318.0, 40.0), (-344.0, 44.0), (-352.0, 66.0)], 1.8, 0.5);
    trail(&[(-306.0, -92.0), (-350.0, -110.0), (-420.0, -190.0), (-500.0, -196.0), (-548.0, -200.0)], 1.8, 0.5);
    v
}

/// Lo cerrado que es el bosque, de 0 a 1.
pub(super) fn forest(p: Vec2, y: f32) -> f32 {
    let mut bias: f32 = -0.12;
    bias += 0.55 * smooth(-90.0, -170.0, p.y);
    bias -= 0.35 * smooth(270.0, 320.0, p.x) * smooth(-190.0, -120.0, p.y);
    bias -= 0.28 * smooth(-318.0, -350.0, p.x) * smooth(250.0, 200.0, p.y);
    if relief::promenade(p).is_some_and(|d| d < 100.0) { bias -= 1.0 }
    smooth(0.0, 0.42, noise(p, 64.0, 21) + 0.25 * noise(p, 20.0, 22) + bias) * smooth(3.5, 6.0, y) * smooth(112.0, 84.0, y)
}
