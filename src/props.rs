//! Objetos 3D reutilizables construidos con `Geo`.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::geo::*;
use crate::textures::Tex;

const WOOD: Color = hex(0xd59a5e);

/// Barril de 1,1 de alto y 0,5 de radio, con la base en `y = 0`.
pub fn barrel(band: Color) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Wood);
    let n = 14;
    for i in 0..n {
        // Cada duela tiene su tono: se nota que gira.
        let c = if i % 2 == 0 { WOOD } else { darken(WOOD, 0.09) };
        let (a0, a1) = (i as f32 / n as f32 * TAU, (i as f32 + 1.0) / n as f32 * TAU);
        g.surface(
            3,
            10,
            false,
            |u, v| {
                let a = -(a0 + (a1 - a0) * u);
                let r = 0.4 + 0.1 * (v * PI).sin();
                Vec3::new(r * a.cos(), v * 1.1, r * a.sin())
            },
            |_, _| c,
        );
    }
    for (y, r) in [(0.0, 0.4), (1.1, 0.4)] {
        g.cylinder(Vec3::Y * (y - 0.03), r - 0.02, 0.06, 0.01, darken(WOOD, 0.2));
    }
    g.tex(Tex::Plain);
    for y in [0.08, 0.36, 0.74, 1.02] {
        let r = 0.4 + 0.1 * (y / 1.1 * PI).sin();
        g.lathe(Vec3::Y * (y - 0.045), &[(r - 0.02, 0.0), (r + 0.022, 0.01), (r + 0.022, 0.08), (r - 0.02, 0.09)], 28, band);
    }
    g
}

/// Una duela suelta, para cuando el barril se rompe.
pub fn plank() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Wood);
    g.rounded_box(Vec3::ZERO, Vec3::new(0.1, 0.5, 0.03), 0.02, WOOD);
    g
}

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
        g.ellipsoid_res(Vec3::new(k * 1.12, y - 0.3, z), Vec3::new(r, r * 0.9, r), Color::WHITE, 18, 11);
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

/// Abeto de cuatro faldas con las puntas hacia abajo.
pub fn pine(c: Color, seed: f32) -> Geo {
    let mut g = Geo::new();
    trunk(&mut g, &[Vec3::NEG_Y * 0.1, Vec3::Y * 0.5], 0.1, 0.07, hex(0x80603f));
    g.tex(Tex::Leaf);
    for i in 0..4 {
        let k = i as f32;
        let (y, r, h) = (0.36 + k * 0.33, 0.5 - k * 0.105, 0.56 - k * 0.04);
        g.surface(
            26,
            5,
            true,
            |u, v| {
                let a = -u * TAU;
                // De dentro de la falda al borde y de ahí a la punta.
                let (rr, yy) = if v < 0.25 { (r * (0.2 + 3.2 * v), 0.06) } else { let t = (v - 0.25) / 0.75; (r * (1.0 - t).powf(1.25), h * t) };
                let wave = 1.0 + 0.13 * (a * 8.0 + seed + k).sin() * (rr / r);
                Vec3::new(a.cos() * rr * wave, y + yy - 0.07 * (rr / r) * (a * 8.0 + seed + k).sin().max(0.0), a.sin() * rr * wave)
            },
            |p, n| mix(darken(c, 0.3), lighten(c, 0.12), ((p.y - y) / h * 0.7 + n.y * 0.4).clamp(0.0, 1.0)),
        );
    }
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

/// Dado de lado 1 con cantos redondeados. El 1 mira a +Z y el 6 a -Z.
pub fn die(body: Color, pips: Color) -> Geo {
    let mut g = Geo::new();
    g.rounded_box(Vec3::ZERO, Vec3::splat(0.5), 0.14, body);
    for v in 1..=6u8 {
        let q = die_face(v).inverse();
        let d = 0.24;
        let spots: &[(f32, f32)] = match v {
            1 => &[(0.0, 0.0)],
            2 => &[(-1.0, -1.0), (1.0, 1.0)],
            3 => &[(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)],
            4 => &[(-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)],
            5 => &[(-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (0.0, 0.0)],
            _ => &[(-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, 0.0), (1.0, 0.0)],
        };
        let r = if v == 1 { 0.15 } else { 0.095 };
        let c = if v == 1 { hex(0xff4f6d) } else { pips };
        for (x, y) in spots {
            g.append(
                Geo::new().ellipsoid_res(Vec3::ZERO, Vec3::new(r, r, 0.025), c, 16, 8),
                Transform::from_translation(q * Vec3::new(x * d, y * d, 0.497)).with_rotation(q),
            );
        }
    }
    g
}

/// Rotación que pone la cara `v` mirando a +Z.
pub fn die_face(v: u8) -> Quat {
    match v {
        1 => Quat::IDENTITY,
        2 => Quat::from_rotation_y(-PI / 2.0),
        3 => Quat::from_rotation_x(PI / 2.0),
        4 => Quat::from_rotation_x(-PI / 2.0),
        5 => Quat::from_rotation_y(PI / 2.0),
        _ => Quat::from_rotation_y(PI),
    }
}

/// Peana redonda blanca con aro de color; la cara superior queda en `y = h`.
pub fn pedestal(r: f32, h: f32, ring: Color) -> Geo {
    let mut g = Geo::new();
    g.cylinder(Vec3::ZERO, r, h, 0.05, ring);
    g.cylinder(Vec3::Y * (h - 0.05), r * 0.82, 0.055, 0.02, Color::WHITE);
    g
}

pub fn chest() -> Geo {
    let (wood, gold) = (hex(0xa4603a), hex(0xffcf40));
    let mut g = Geo::new();
    g.tex(Tex::Wood).rounded_box(Vec3::new(0.0, 0.3, 0.0), Vec3::new(0.6, 0.3, 0.4), 0.06, wood);
    let mut lid = Geo::new();
    lid.tex(Tex::Wood);
    lid.surface(
        14,
        2,
        false,
        |u, v| Vec3::new(1.2 * (0.5 - v), 0.36 * (u * PI).sin(), 0.4 * (u * PI).cos()),
        |_, _| lighten(wood, 0.1),
    );
    for x in [-0.6, 0.6] {
        let rim: Vec<Vec3> = (0..=14)
            .map(|i| {
                let a = i as f32 / 14.0 * PI;
                Vec3::new(x, 0.36 * a.sin(), 0.4 * a.cos() * -x.signum())
            })
            .collect();
        lid.fan(Vec3::new(x, 0.0, 0.0), &rim, |_| Vec3::X * x.signum(), wood);
    }
    g.append(&lid, Transform::from_xyz(0.0, 0.62, -0.12).with_rotation(Quat::from_rotation_x(-0.75)));
    g.tex(Tex::Plain);
    for x in [-0.42, 0.42] {
        g.rounded_box(Vec3::new(x, 0.3, 0.0), Vec3::new(0.05, 0.31, 0.42), 0.02, gold);
    }
    g.rounded_box(Vec3::new(0.0, 0.42, 0.4), Vec3::new(0.09, 0.11, 0.04), 0.03, gold);
    for i in 0..26 {
        let a = i as f32 * 2.4;
        let r = 0.09 * (i as f32).sqrt();
        g.append(
            Geo::new().cylinder(Vec3::ZERO, 0.1, 0.035, 0.012, if i % 7 == 3 { hex(0xff5f7e) } else { gold }),
            Transform::from_xyz(a.cos() * r * 1.05, 0.6 + 0.12 * (1.0 - r / 0.5), a.sin() * r * 0.68)
                .with_rotation(Quat::from_euler(EulerRot::XYZ, a.sin() * 0.7, 0.0, a.cos() * 0.7)),
        );
    }
    g
}

pub fn phone(c: Color) -> Geo {
    let mut g = Geo::new();
    g.rounded_box(Vec3::ZERO, Vec3::new(0.32, 0.6, 0.05), 0.05, hex(0x3a3b48));
    g.rounded_box(Vec3::new(0.0, 0.0, 0.03), Vec3::new(0.28, 0.53, 0.03), 0.02, c);
    g
}

pub fn bomb() -> Geo {
    let mut g = Geo::new();
    g.sphere(Vec3::ZERO, 0.5, hex(0x34364a));
    g.cylinder(Vec3::Y * 0.44, 0.15, 0.14, 0.03, hex(0x7b7f97));
    g.tube(&[Vec3::Y * 0.55, Vec3::new(0.05, 0.72, 0.0), Vec3::new(0.2, 0.82, 0.0)], 0.03, hex(0xe8d9b8));
    g.prism(&star_outline(8, 0.2, 0.09), 0.06, Transform::from_xyz(0.24, 0.86, 0.0), hex(0xffb020));
    g
}

/// Reloj gigante sin manecillas (la aguja es una entidad aparte). Radio 2,4.
pub fn clock() -> Geo {
    let mut g = Geo::new();
    let q = Quat::from_rotation_x(PI / 2.0);
    let mut disc = Geo::new();
    disc.cylinder(Vec3::ZERO, 2.4, 0.4, 0.14, hex(0xff5f8f));
    disc.cylinder(Vec3::Y * 0.36, 2.1, 0.08, 0.02, Color::WHITE);
    g.append(&disc, Transform::from_rotation(q));
    for i in 0..12 {
        let a = i as f32 / 12.0 * TAU;
        let big = i % 3 == 0;
        g.rounded_box_q(
            Vec3::new(a.sin() * 1.78, a.cos() * 1.78, 0.45),
            Quat::from_rotation_z(-a),
            Vec3::new(if big { 0.07 } else { 0.04 }, if big { 0.2 } else { 0.12 }, 0.03),
            0.03,
            if big { hex(0x7a4fe0) } else { hex(0xc3b6e8) },
        );
    }
    for sx in [-1.0, 1.0] {
        g.sphere(Vec3::new(sx * 1.5, 2.25, 0.1), 0.62, hex(0xffc93a));
        g.capsule(Vec3::new(sx * 1.3, -1.9, 0.15), Vec3::new(sx * 1.75, -2.9, 0.15), 0.16, 0.13, hex(0xffc93a));
    }
    g.capsule(Vec3::new(0.0, 2.4, 0.1), Vec3::new(0.0, 2.85, 0.1), 0.12, 0.2, hex(0x7a4fe0));
    g
}

pub fn heart(c: Color) -> Geo {
    let mut g = Geo::new();
    g.prism(&heart_outline(1.0), 0.35, Transform::IDENTITY, c);
    g
}

/// Aguja del reloj apuntando a las 12, con el eje en el origen.
pub fn clock_hand() -> Geo {
    let mut g = Geo::new();
    g.capsule(Vec3::NEG_Y * 0.3, Vec3::Y * 1.45, 0.09, 0.05, hex(0x3d2f66));
    g.sphere(Vec3::ZERO, 0.2, hex(0x3d2f66));
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn die_faces_are_consistent() {
        // Las caras opuestas suman 7 y ninguna rotación se repite.
        let normal = |v| die_face(v).inverse() * Vec3::Z;
        for v in 1..=3u8 {
            assert!((normal(v) + normal(7 - v)).length() < 1e-4, "{v}");
        }
        for a in 1..=6u8 {
            for b in a + 1..=6 {
                assert!(normal(a).distance(normal(b)) > 1.0);
            }
        }
    }

    #[test]
    fn props_build() {
        for g in [barrel(WOOD), plank(), cloud(1), palm(0.4), tree(WOOD, 1.0), pine(WOOD, 1.0), bush(WOOD, 1.0), flowers(WOOD, 1.0), rock(WOOD, 1.0), torch(), flame(), die(WOOD, WOOD),
            pedestal(1.0, 0.2, WOOD), chest(), phone(WOOD), bomb(), clock(), heart(WOOD), clock_hand()]
        {
            assert!(g.vertex_count() > 0);
        }
    }
}
