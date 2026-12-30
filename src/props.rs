//! Objetos 3D reutilizables construidos con `Geo`.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::geo::*;
use crate::textures::Tex;

/// Cúmulo esponjoso de base plana, en tres formas distintas.
pub fn cloud(shape: usize) -> Geo {
    let mut g = Geo::new();
    let f = shape as f32;
    for i in 0..15 {
        let k = i as f32 / 14.0 * 2.0 - 1.0;
        let bulge = (1.0 - k * k).sqrt();
        let r = 0.2 + 0.27 * bulge * (0.75 + 0.35 * (i as f32 * 2.3 + f).sin().abs());
        let z = 0.26 * (i as f32 * 2.9 + f * 1.7).sin() * bulge;
        let y = r * 0.75 + 0.3 * bulge * (i as f32 * 1.9 + f * 2.1).cos().abs();
        g.ellipsoid_res(Vec3::new(k * 1.12, y - 0.3, z), Vec3::new(r, r * 0.9, r), Color::WHITE, 12, 8);
    }
    g.paint(|p, _| mix(hex(0xcfdcf2), Color::WHITE, ((p.y + 0.28) / 0.5).clamp(0.0, 1.0)));
    g
}

/// Tronco curvado con corteza.
fn trunk(g: &mut Geo, pts: &[Vec3], r0: f32, r1: f32, c: Color) {
    g.tex(Tex::Bark).tube_tapered(pts, |t| r0 + (r1 - r0) * t + 0.5 * r0 * (1.0 - t).powi(8), c);
}

pub fn palm(lean: f32) -> Geo {
    let mut g = Geo::new();
    let pts: Vec<Vec3> = (0..=10)
        .map(|i| {
            let t = i as f32 / 10.0;
            Vec3::new(lean * t * t, t * 1.75, 0.08 * (t * 3.0).sin())
        })
        .collect();
    trunk(&mut g, &pts, 0.1, 0.06, hex(0xc79a68));
    let top = pts[10];
    g.tex(Tex::Plain);
    for i in 0..11 {
        let a = i as f32 / 11.0 * TAU + 0.2;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let (len, droop) = (0.85 + 0.18 * (i as f32 * 1.7).sin(), 0.42 + 0.2 * (i as f32 * 2.3).cos());
        let green = mix(hex(0x3f9a3c), hex(0x8ed04f), (i % 4) as f32 / 3.0);
        let spine = |t: f32| top + d * (len * t) + Vec3::Y * (0.34 * (t * PI * 0.9).sin() - droop * t * t);
        for up in [1.0, -1.0] {
            // Hoja con el nervio hundido y el borde en dientes.
            g.surface(
                4,
                14,
                false,
                |u, v| {
                    let teeth = 1.0 - 0.42 * ((v * 28.0).round() % 2.0);
                    let w = 0.2 * (v * PI).sin().max(0.0).powf(0.6) * (1.0 - 0.35 * v) * teeth;
                    let x = (u - 0.5) * 2.0;
                    spine(v - 0.05 * x.abs() * v) + side * (up * x * w) - Vec3::Y * (x * x * 0.09)
                },
                |p, _| mix(darken(green, 0.15), green, ((p - top).length() / 0.6).min(1.0)),
            );
        }
    }
    g.tex(Tex::Bark);
    for i in 0..4 {
        let a = i as f32 * 1.6;
        g.ball(top + Vec3::new(a.cos() * 0.1, -0.09, a.sin() * 0.1), 0.075, hex(0x8a5a34));
    }
    g
}

/// Copa irregular: una masa de hojas con bultos, más clara por arriba.
fn crown(g: &mut Geo, at: Vec3, r: Vec3, c: Color, seed: f32) {
    g.tex(Tex::Leaf).surface(
        18,
        12,
        true,
        |u, v| {
            let d = sphere_dir(u, v);
            let lump = 0.5 * (d.x * 5.0 + seed).sin() * (d.y * 4.0 + seed * 1.7).cos() + 0.5 * (d.z * 6.0 + seed * 2.3).sin() * (d.x * 3.0 - d.y * 2.0).cos();
            at + d * r * (1.0 + 0.16 * lump)
        },
        |_, n| mix(darken(c, 0.34), lighten(c, 0.14), (0.5 + 0.55 * n.y).clamp(0.0, 1.0)),
    );
}

/// Árbol de copa ancha hecha de varias masas de hojas, con ramas a la vista.
pub fn tree(c: Color, seed: f32) -> Geo {
    let mut g = Geo::new();
    let s = |k: f32| (seed * k).sin();
    let bark = hex(0x9a7350);
    let fork = Vec3::new(0.06 * s(1.0), 0.62, 0.05 * s(2.0));
    trunk(&mut g, &[Vec3::NEG_Y * 0.1, Vec3::new(0.03, 0.3, 0.0), fork], 0.11, 0.08, bark);
    for i in 0..4 {
        let a = i as f32 * 1.57 + seed;
        let out = Vec3::new(a.cos() * 0.33, 0.95 + 0.12 * s(i as f32 + 3.0), a.sin() * 0.33);
        g.tex(Tex::Bark).tube_tapered(&[fork - Vec3::Y * 0.06, fork.lerp(out, 0.6), out], |t| 0.055 * (1.0 - 0.5 * t), bark);
        crown(&mut g, out + Vec3::Y * 0.08, Vec3::new(0.33, 0.27, 0.33), mix(c, hex(0xb6d84a), 0.18 * (i % 2) as f32), seed + i as f32);
    }
    crown(&mut g, Vec3::new(0.05 * s(4.0), 1.28, 0.0), Vec3::new(0.42, 0.36, 0.42), c, seed + 7.0);
    g
}

pub fn bush(c: Color, seed: f32) -> Geo {
    let mut g = Geo::new();
    for i in 0..4 {
        let a = i as f32 * 1.7 + seed;
        let r = 0.17 + 0.05 * (seed + i as f32).sin();
        crown(&mut g, Vec3::new(a.cos() * 0.17, r * 0.8, a.sin() * 0.17), Vec3::new(r, r * 0.9, r), c, seed + i as f32);
    }
    g
}

/// Mata de flores de un color.
pub fn flowers(c: Color, seed: f32) -> Geo {
    let mut g = Geo::new();
    for i in 0..7 {
        let a = i as f32 * 2.4 + seed;
        let r = 0.075 * (i as f32).sqrt();
        let h = 0.15 + 0.07 * (a * 1.3).sin().abs();
        let top = Vec3::new(a.cos() * r * 1.3, h, a.sin() * r * 1.3);
        g.tex(Tex::Leaf).tube_tapered(&[Vec3::new(a.cos() * r, -0.03, a.sin() * r), top], |_| 0.009, hex(0x5fa83c));
        g.tex(Tex::Plain);
        for k in 0..5 {
            let b = k as f32 * TAU / 5.0 + a;
            g.ellipsoid_res(top + Vec3::new(b.cos() * 0.032, 0.0, b.sin() * 0.032), Vec3::new(0.026, 0.012, 0.026), c, 8, 5);
        }
        g.ellipsoid_res(top + Vec3::Y * 0.008, Vec3::splat(0.017), hex(0xffd23a), 8, 5);
    }
    g
}

/// Peñasco facetado; `c` tiñe la textura de roca.
pub fn rock(c: Color, seed: f32) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Rock).surface(
        16,
        11,
        true,
        |u, v| {
            let d = sphere_dir(u, v);
            // Recortada por varios planos para que tenga caras.
            let cut = (0..7).fold(1.0f32, |m, k| {
                let k = k as f32;
                let n = Vec3::new((k * 2.4 + seed).cos(), 0.5 * (k * 1.7 + seed).sin(), (k * 2.4 + seed).sin()).normalize();
                m.min((0.8 + 0.1 * (k * 3.1 + seed).sin()) / d.dot(n).max(0.05))
            });
            d * Vec3::new(0.42, 0.36, 0.38) * cut
        },
        |_, n| lighten(c, n.y.max(0.0) * 0.25),
    );
    g
}

/// Antorcha de pie; la llama va aparte.
pub fn torch() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Wood).capsule(Vec3::NEG_Y * 0.1, Vec3::Y * 0.95, 0.05, 0.06, hex(0x8a5e3c));
    g.tex(Tex::Rock).lathe(Vec3::Y * 0.9, &[(0.05, 0.0), (0.13, 0.08), (0.15, 0.2), (0.11, 0.2), (0.08, 0.1)], 14, hex(0x6d6470));
    g
}

/// Llama con el corazón claro.
pub fn flame() -> Geo {
    let mut g = Geo::new();
    for (r, h, c) in [(0.13f32, 0.46f32, hex(0xff6a1a)), (0.09, 0.33, hex(0xffb52e)), (0.05, 0.2, hex(0xfff0a0))] {
        g.lathe(Vec3::Z * (0.13 - r), &[(0.0, 0.0), (r * 0.8, h * 0.08), (r, h * 0.28), (r * 0.6, h * 0.62), (0.0, h)], 14, c);
    }
    g
}

/// Peana redonda blanca con aro de color; la cara superior queda en `y = h`.
pub fn pedestal(r: f32, h: f32, ring: Color) -> Geo {
    let mut g = Geo::new();
    g.cylinder(Vec3::ZERO, r, h, 0.05, ring);
    g.cylinder(Vec3::Y * (h - 0.05), r * 0.82, 0.055, 0.02, Color::WHITE);
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn props_build() {
        let c = Color::WHITE;
        for g in [cloud(1), palm(0.4), tree(c, 1.0), bush(c, 1.0), flowers(c, 1.0), rock(c, 1.0), torch(), flame(), pedestal(1.0, 0.2, c)] {
            assert!(g.vertex_count() > 0);
        }
    }
}
