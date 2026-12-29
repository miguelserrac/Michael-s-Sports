//! Almacén de decorados: piezas de `Geo` con su textura, pensadas para
//! juntarse en una sola malla por escena.

use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::avatar::spec::SKINS;
use crate::geo::*;
use crate::kit::Kit;
use crate::play::movers::{Cross, Sway};
use crate::props;
use crate::ui::widgets::GOLD;
use crate::state::PLAYER_COLORS;
use crate::textures::Tex;
use crate::ui::scenery::CameraRig;

/// Rojo, azul, verde y amarillo: los cuatro botones de Simón y de las teclas relámpago.
pub fn four(k: usize) -> Color {
    [hex(0xf5464f), hex(0x2f9bff), hex(0x35c065), hex(0xffc928)][k % 4]
}

/// Azar fijo entre 0 y 1 para colocar decorados.
pub fn dice(k: usize) -> f32 {
    let x = (k as f32 * 12.9898 + 4.1).sin() * 43_758.547;
    x - x.floor()
}

pub const OAK: Color = hex(0xd59a5e);
pub const WALNUT: Color = hex(0x8f5c38);
pub const CREAM: Color = hex(0xfff3dc);
const WARM: Color = hex(0xffd98a);
/// Negro suave de ojos, botones y chisteras.
pub const COAL: Color = hex(0x2a2530);

pub fn xyz(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}

/// Lo mismo, girado `yaw` y a escala `s`.
pub fn put(x: f32, y: f32, z: f32, yaw: f32, s: f32) -> Transform {
    Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(s))
}

/// Suelo enorme de una textura.
pub fn ground(g: &mut Geo, t: Tex, y: f32, r: f32, c: Color) {
    g.tex(t).disc(Vec3::Y * y, r, c);
}

/// Pared plana mirando a +Z, con la base en `y`.
pub fn wall(g: &mut Geo, t: Tex, c: Color, x: f32, y: f32, z: f32, w: f32, h: f32) {
    g.tex(t).block(Vec3::new(x, y + h / 2.0, z - 0.1), Vec3::new(w / 2.0, h / 2.0, 0.1), c);
}

/// Curva de una cuerda floja entre dos puntos.
fn rope(a: Vec3, b: Vec3, sag: f32, k: f32) -> Vec3 {
    a.lerp(b, k) - Vec3::Y * sag * 4.0 * k * (1.0 - k)
}

pub fn bunting(g: &mut Geo, a: Vec3, b: Vec3, sag: f32) {
    let n = (a.distance(b) / 0.5).ceil() as usize;
    let q = Quat::from_rotation_y(-(b.z - a.z).atan2(b.x - a.x));
    g.tex(Tex::Plain).tube(&(0..=12).map(|i| rope(a, b, sag, i as f32 / 12.0)).collect::<Vec<_>>(), 0.018, CREAM);
    g.tex(Tex::Cloth);
    for i in 0..n {
        let p = rope(a, b, sag, (i as f32 + 0.5) / n as f32);
        g.prism(&[Vec2::new(-0.19, 0.0), Vec2::new(0.0, -0.4), Vec2::new(0.19, 0.0)], 0.02, Transform::from_translation(p).with_rotation(q), PLAYER_COLORS[i % 8]);
    }
}

pub fn string_lights(g: &mut Geo, a: Vec3, b: Vec3, sag: f32) {
    let n = (a.distance(b) / 0.55).ceil() as usize;
    g.tex(Tex::Plain).tube(&(0..=14).map(|i| rope(a, b, sag, i as f32 / 14.0)).collect::<Vec<_>>(), 0.02, hex(0x4a3b3a));
    for i in 0..n {
        let p = rope(a, b, sag, (i as f32 + 0.5) / n as f32);
        g.tex(Tex::Plain).capsule(p, p - Vec3::Y * 0.06, 0.035, 0.035, hex(0x4a3b3a));
        g.tex(Tex::Lamp).ball(p - Vec3::Y * 0.15, 0.085, WARM);
    }
}

/// Farola de forja con la luz encendida, de 3,4 de alto.
pub fn lamp_post() -> Geo {
    let iron = hex(0x3b4a52);
    let mut g = Geo::new();
    g.tex(Tex::Metal);
    g.lathe(Vec3::ZERO, &[(0.0, 0.0), (0.26, 0.0), (0.26, 0.12), (0.16, 0.3), (0.09, 0.55), (0.06, 0.7), (0.055, 2.7), (0.12, 2.78), (0.0, 2.8)], 18, iron);
    g.torus(Vec3::Y * 1.2, 0.07, 0.03, iron);
    g.lathe(Vec3::Y * 3.25, &[(0.27, 0.0), (0.22, 0.1), (0.05, 0.22), (0.03, 0.32), (0.0, 0.34)], 6, iron);
    g.tex(Tex::Lamp).lathe(Vec3::Y * 2.78, &[(0.1, 0.0), (0.22, 0.47), (0.0, 0.47)], 6, WARM);
    g
}

/// Caja de tablas de lado `s`, abierta por arriba y llena de algo redondo.
pub fn crate_box(s: f32, fill: Option<Color>) -> Geo {
    let mut g = Geo::new();
    let h = s * 0.62;
    g.tex(Tex::Wood);
    for k in 0..4 {
        let q = Quat::from_rotation_y(k as f32 * PI / 2.0);
        for j in 0..3 {
            let y = h * (0.18 + 0.32 * j as f32);
            g.block_q(q * Vec3::new(0.0, 0.0, s / 2.0) + Vec3::Y * y, q, Vec3::new(s / 2.0, h * 0.13, 0.03), if j % 2 == 0 { OAK } else { darken(OAK, 0.1) });
        }
        g.block_q(q * Vec3::new(s / 2.0 - 0.03, 0.0, s / 2.0 - 0.03) + Vec3::Y * h / 2.0, q, Vec3::new(0.05, h / 2.0, 0.05), darken(OAK, 0.2));
    }
    g.block(Vec3::Y * 0.04, Vec3::new(s / 2.0, 0.03, s / 2.0), darken(OAK, 0.25));
    if let Some(c) = fill {
        g.tex(Tex::Plain);
        for i in 0..16 {
            let (x, z) = ((i % 4) as f32 / 3.0 - 0.5, (i / 4) as f32 / 3.0 - 0.5);
            let r = s * (0.13 + 0.03 * dice(i));
            g.ball(Vec3::new(x * s * 0.72, h * 0.86 + 0.05 * dice(i + 9), z * s * 0.72), r, mix(c, lighten(c, 0.3), dice(i + 40)));
        }
    }
    g
}

/// Paca de paja con sus cuerdas.
pub fn hay() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Hair).rounded_box(Vec3::Y * 0.36, Vec3::new(0.62, 0.36, 0.4), 0.09, hex(0xf0c65a));
    g.tex(Tex::Cloth);
    for x in [-0.3, 0.3] {
        g.rounded_box(Vec3::new(x, 0.36, 0.0), Vec3::new(0.025, 0.375, 0.415), 0.02, hex(0xb0522e));
    }
    g.tex(Tex::Plain);
    for i in 0..14 {
        let (a, r) = (dice(i) * TAU, 0.5 + 0.4 * dice(i + 20));
        let p = Vec3::new(a.cos() * r, 0.02, a.sin() * r * 0.8);
        g.capsule(p, p + Vec3::new(0.16 * dice(i + 3) - 0.08, 0.02, 0.14), 0.012, 0.008, hex(0xf6d779));
    }
    g
}

pub fn cactus(seed: f32) -> Geo {
    let mut g = Geo::new();
    let green = hex(0x4f9e58);
    let mut arm = |pts: &[Vec3], r: f32| {
        // Costillas: el radio cambia con el ángulo.
        for w in pts.windows(2) {
            g.tex(Tex::Leaf).capsule(w[0], w[1], r, r, green);
        }
    };
    arm(&[Vec3::ZERO, Vec3::Y * 2.1], 0.26);
    arm(&[Vec3::Y * 0.9, Vec3::new(0.62, 1.0, 0.0), Vec3::new(0.66, 1.6 + 0.2 * seed.sin(), 0.0)], 0.15);
    arm(&[Vec3::Y * 1.2, Vec3::new(-0.58, 1.3, 0.05), Vec3::new(-0.62, 1.95, 0.05)], 0.14);
    g.tex(Tex::Plain);
    for i in 0..46 {
        let a = i as f32 * 2.4;
        let p = Vec3::new(a.cos() * 0.26, 0.2 + i as f32 * 0.043, a.sin() * 0.26);
        g.capsule(p, p + Vec3::new(a.cos(), 0.1, a.sin()) * 0.07, 0.01, 0.004, CREAM);
    }
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU;
        g.ellipsoid_res(Vec3::new(a.cos() * 0.09, 2.38, a.sin() * 0.09), Vec3::new(0.08, 0.05, 0.08), hex(0xff6fa5), 8, 6);
    }
    g
}

/// Casita de fachada pastel con tejado a dos aguas, puerta, ventanas y macetas.
pub fn house(w: f32, h: f32, c: Color, seed: usize) -> Geo {
    let mut g = Geo::new();
    let d = 2.2;
    g.tex(Tex::Concrete).block(Vec3::new(0.0, h / 2.0, -d / 2.0), Vec3::new(w / 2.0, h / 2.0, d / 2.0), c);
    g.tex(Tex::Masonry).block(Vec3::new(0.0, 0.25, -d / 2.0), Vec3::new(w / 2.0 + 0.05, 0.25, d / 2.0 + 0.05), hex(0xe6d9c6));
    let roof = [hex(0xd8694a), hex(0xc4563c), hex(0x8b6fae), hex(0x4f8fa8)][seed % 4];
    let peak = w * 0.42;
    g.tex(Tex::Brick).prism(&[Vec2::new(-w / 2.0 - 0.22, 0.0), Vec2::new(w / 2.0 + 0.22, 0.0), Vec2::new(0.0, peak)], d + 0.4, xyz(0.0, h, -d / 2.0), mix(roof, Color::WHITE, 0.25));
    g.tex(Tex::Wood);
    g.block(Vec3::new(w * 0.24, 0.85, 0.02), Vec3::new(0.4, 0.8, 0.06), [hex(0x3e8f86), hex(0xa8443c), hex(0x5a6fb8)][seed % 3]);
    let rows = (h / 1.7) as usize;
    for r in 0..rows {
        for k in 0..2 {
            let (x, y) = (w * (k as f32 * 0.48 - 0.24), 1.25 + r as f32 * 1.6);
            if r == 0 && k == 1 {
                continue;
            }
            g.tex(Tex::Wood).block(Vec3::new(x, y, 0.0), Vec3::new(0.42, 0.5, 0.05), Color::WHITE);
            let lit = dice(seed * 7 + r * 3 + k) > 0.45;
            g.tex(if lit { Tex::Lamp } else { Tex::Plain }).block(Vec3::new(x, y, 0.04), Vec3::new(0.34, 0.42, 0.03), if lit { hex(0xffd691) } else { hex(0x86b9d8) });
            g.tex(Tex::Wood).block(Vec3::new(x, y, 0.07), Vec3::new(0.025, 0.42, 0.02), Color::WHITE);
            for s in [-1.0f32, 1.0] {
                g.block(Vec3::new(x + s * 0.55, y, 0.03), Vec3::new(0.13, 0.5, 0.04), mix(roof, Color::WHITE, 0.15));
            }
            g.block(Vec3::new(x, y - 0.58, 0.16), Vec3::new(0.46, 0.09, 0.14), WALNUT);
            for f in 0..5 {
                g.tex(Tex::Leaf).ball(Vec3::new(x - 0.36 + f as f32 * 0.18, y - 0.42, 0.17), 0.1, hex(0x59a84c));
                g.tex(Tex::Plain).ball(Vec3::new(x - 0.36 + f as f32 * 0.18, y - 0.33, 0.23), 0.05, PLAYER_COLORS[(f + seed) % 8]);
            }
        }
    }
    g
}

pub fn bench() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Wood);
    for k in 0..3 {
        g.block(Vec3::new(0.0, 0.46, -0.16 + k as f32 * 0.16), Vec3::new(0.9, 0.03, 0.07), OAK);
        g.block(Vec3::new(0.0, 0.66 + k as f32 * 0.16, -0.27 - k as f32 * 0.03), Vec3::new(0.9, 0.065, 0.025), OAK);
    }
    g.tex(Tex::Metal);
    for x in [-0.72, 0.72] {
        g.tube(&[Vec3::new(x, 0.0, 0.22), Vec3::new(x, 0.42, 0.18), Vec3::new(x, 0.42, -0.22), Vec3::new(x, 1.05, -0.34)], 0.035, hex(0x3b4a52));
        g.tube(&[Vec3::new(x, 0.42, -0.2), Vec3::new(x, 0.0, -0.3)], 0.035, hex(0x3b4a52));
    }
    g
}

/// Columna acanalada con basa y capitel.
pub fn column(h: f32, r: f32, c: Color) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Masonry);
    g.block(Vec3::Y * 0.12, Vec3::new(r * 1.45, 0.12, r * 1.45), c);
    g.torus(Vec3::Y * 0.3, r * 1.1, r * 0.2, c);
    g.surface(36, 6, true, |u, v| {
        let a = -u * TAU;
        let rr = r * (1.0 - 0.13 * v) * (1.0 - 0.07 * (a * 12.0).cos().abs());
        Vec3::new(a.cos() * rr, 0.3 + v * (h - 0.7), a.sin() * rr)
    }, |_, _| c);
    g.torus(Vec3::Y * (h - 0.36), r * 1.05, r * 0.2, c);
    g.block(Vec3::Y * (h - 0.13), Vec3::new(r * 1.5, 0.13, r * 1.5), c);
    g
}

/// Telón con pliegues, de `w` por `h`, colgando de `y = h`.
pub fn curtain(w: f32, h: f32, c: Color) -> Geo {
    let mut g = Geo::new();
    let folds = (w * 2.2).round();
    g.tex(Tex::Velvet).surface(
        (folds * 8.0) as usize,
        6,
        false,
        |u, v| Vec3::new((u - 0.5) * w, v * h, 0.16 * (u * folds * TAU).sin() * (1.15 - 0.4 * v)),
        |p, n| mix(darken(c, 0.45), c, (0.55 + 0.45 * n.z.abs() + 0.12 * (p.y / h - 0.5)).clamp(0.0, 1.0)),
    );
    g
}

/// Un espectador de pocos polígonos, sentado o de pie, que saluda.
fn fan(g: &mut Geo, at: Vec3, k: usize) {
    let c = PLAYER_COLORS[(dice(k) * 8.0) as usize % 8];
    let skin = hex(SKINS[(dice(k + 77) * SKINS.len() as f32) as usize % SKINS.len()]);
    g.tex(Tex::Cloth).ellipsoid_res(at + Vec3::Y * 0.38, Vec3::new(0.24, 0.42, 0.18), c, 10, 7);
    g.tex(Tex::Skin).ellipsoid_res(at + Vec3::Y * 0.98, Vec3::new(0.18, 0.21, 0.18), skin, 10, 8);
    let hair = [hex(0x3a2a22), hex(0x7a4a2a), hex(0xe0b050), hex(0xb04a2a)][k % 4];
    g.tex(Tex::Hair).ellipsoid_res(at + Vec3::new(0.0, 1.06, -0.04), Vec3::new(0.2, 0.19, 0.19), hair, 10, 6);
    for s in [-1.0f32, 1.0] {
        g.tex(Tex::Plain).ellipsoid_res(at + Vec3::new(s * 0.068, 1.0, 0.165), Vec3::new(0.026, 0.038, 0.02), COAL, 6, 4);
    }
    g.ellipsoid_res(at + Vec3::new(0.0, 0.9, 0.158), Vec3::new(0.055, 0.03, 0.02), hex(0x8a2f3a), 6, 4);
    if dice(k + 5) > 0.5 {
        for s in [-1.0f32, 1.0] {
            g.tex(Tex::Skin).capsule(at + Vec3::new(s * 0.22, 0.62, 0.0), at + Vec3::new(s * 0.38, 1.18 + 0.15 * dice(k + 8), 0.05), 0.055, 0.05, skin);
        }
    }
}

/// Grada con público, de cara a +Z. Cada fila sube y se aleja.
pub fn stand(w: f32, rows: usize, seed: usize) -> Geo {
    let mut g = Geo::new();
    for r in 0..rows {
        let (y, z) = (r as f32 * 0.62, -(r as f32) * 0.95);
        g.tex(Tex::Concrete).block(Vec3::new(0.0, y / 2.0 + 0.2, z), Vec3::new(w / 2.0, y / 2.0 + 0.25, 0.48), if r % 2 == 0 { hex(0xf1e4d2) } else { hex(0xe2d2be) });
        let n = (w / 0.72) as usize;
        for k in 0..n {
            let id = seed + r * 61 + k;
            if dice(id + 300) < 0.86 {
                fan(&mut g, Vec3::new((k as f32 + 0.5) / n as f32 * w - w / 2.0 + 0.1 * (dice(id) - 0.5), y + 0.4, z), id);
            }
        }
    }
    g
}

/// Un foco colgado que apunta hacia abajo y adelante.
pub fn spotlight(c: Color) -> Geo {
    let mut g = Geo::new();
    let q = Quat::from_rotation_x(0.7);
    g.tex(Tex::Metal);
    let mut can = Geo::new();
    can.tex(Tex::Metal).lathe(Vec3::ZERO, &[(0.0, 0.5), (0.0, 0.5), (0.18, 0.45), (0.26, 0.0)], 20, hex(0x2f3340));
    can.lathe(Vec3::ZERO, &[(0.24, 0.02), (0.17, 0.42)].map(|(r, y)| (r, y)), 20, hex(0x2f3340));
    can.tex(Tex::Lamp).lathe(Vec3::Y * 0.03, &[(0.0, 0.0), (0.23, 0.0)], 20, c);
    g.append(&can, Transform::from_rotation(q));
    g.tex(Tex::Metal).tube(&[Vec3::Y * 0.3, Vec3::Y * 0.8], 0.03, hex(0x2f3340));
    g
}

/// Haz de luz de un foco: cono hacia abajo, para un material transparente.
pub fn beam(c: Color, len: f32, r: f32) -> Geo {
    let mut g = Geo::new();
    g.surface(28, 6, true, |u, v| {
        let a = -u * TAU;
        let rr = 0.15 + (r - 0.15) * v;
        Vec3::new(a.cos() * rr, -v * len, a.sin() * rr)
    }, |p, _| c.with_alpha(0.3 * (1.0 + p.y / len).powf(1.4)));
    g
}

/// Material para haces y brillos: se suma, sin tapar.
pub fn light_material(kit: &mut Kit) -> Handle<StandardMaterial> {
    kit.material("luz", Color::WHITE, |_| StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, fog_enabled: false, ..default() })
}

/// Caja de regalo con lazo; `half` son los semilados y la base queda en `y = 0`.
pub fn gift(half: Vec3, c: Color, ribbon: Color) -> Geo {
    let mut g = Geo::new();
    let m = Vec3::Y * half.y;
    g.tex(Tex::Cloth).rounded_box(m, half, 0.04, c);
    g.rounded_box(m + Vec3::Y * half.y * 0.78, half * Vec3::new(1.06, 0.24, 1.06), 0.03, lighten(c, 0.12));
    g.tex(Tex::Velvet);
    g.rounded_box(m, half * Vec3::new(0.16, 1.03, 1.075), 0.012, ribbon);
    g.rounded_box(m, half * Vec3::new(1.075, 1.03, 0.16), 0.012, ribbon);
    let top = Vec3::Y * half.y * 2.02;
    let r = half.x.min(half.z) * 0.42;
    for s in [-1.0f32, 1.0] {
        g.torus_oriented(top + Vec3::new(s * r * 0.95, r * 0.35, 0.0), Quat::from_rotation_z(s * 0.5) * Quat::from_rotation_x(PI / 2.0), r * 0.75, r * 0.24, ribbon);
    }
    g.ball(top + Vec3::Y * r * 0.25, r * 0.36, darken(ribbon, 0.1));
    g
}

/// Bicicleta de paseo de cara a +X, con cesta. Las ruedas van aparte: `wheel`.
pub fn bicycle() -> Geo {
    let c = hex(0xf5464f);
    let mut g = Geo::new();
    let v = |x: f32, y: f32| Vec3::new(x, y, 0.0);
    g.tex(Tex::Metal);
    for p in [[v(-0.55, 0.36), v(-0.2, 0.36), v(-0.32, 0.86)], [v(-0.32, 0.8), v(-0.55, 0.36), v(-0.55, 0.36)], [v(-0.2, 0.36), v(0.42, 0.78), v(0.38, 0.92)], [v(-0.3, 0.76), v(0.4, 0.84), v(0.4, 0.84)], [v(0.36, 0.98), v(0.55, 0.36), v(0.55, 0.36)]] {
        g.tube(&p[..], 0.032, c);
    }
    g.tube(&[Vec3::new(0.26, 1.06, -0.26), Vec3::new(0.38, 1.04, -0.1), Vec3::new(0.38, 1.04, 0.1), Vec3::new(0.26, 1.06, 0.26)], 0.024, hex(0x4a4f5a));
    g.tex(Tex::Bark).ellipsoid(v(-0.34, 0.9), Vec3::new(0.19, 0.05, 0.11), WALNUT);
    g.tex(Tex::Wood).rounded_box(v(0.66, 0.92), Vec3::new(0.17, 0.13, 0.2), 0.04, OAK);
    g.append(&props::flowers(hex(0xffd23a), 2.0), put(0.66, 0.98, 0.0, 0.0, 0.45));
    g
}

/// Rueda de radio 0,36 en el plano XY.
pub fn wheel() -> Geo {
    let mut g = Geo::new();
    let q = Quat::from_rotation_x(PI / 2.0);
    g.tex(Tex::Plain).torus_oriented(Vec3::ZERO, q, 0.32, 0.04, hex(0x3a3a42));
    g.tex(Tex::Metal);
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU;
        g.capsule(Vec3::ZERO, Vec3::new(a.cos(), a.sin(), 0.0) * 0.31, 0.009, 0.009, hex(0xd8dce4));
    }
    g.ball(Vec3::ZERO, 0.045, hex(0x9aa0ac));
    g
}

pub fn igloo() -> Geo {
    let mut g = Geo::new();
    let r = 1.7;
    g.tex(Tex::Snow);
    for ring in 0..6 {
        let (a0, a1) = (ring as f32 / 6.0 * PI / 2.0, (ring as f32 + 0.93) / 6.0 * PI / 2.0);
        let n = (16.0 * a0.cos()).max(4.0) as usize;
        for k in 0..n {
            let (b0, b1) = ((k as f32 + 0.5 * (ring % 2) as f32) / n as f32 * TAU, (k as f32 + 0.95 + 0.5 * (ring % 2) as f32) / n as f32 * TAU);
            let tone = mix(hex(0xd3e8f8), Color::WHITE, dice(ring * 20 + k));
            g.surface(3, 3, false, |u, v| {
                let (a, b) = (a0 + (a1 - a0) * v, -(b0 + (b1 - b0) * u));
                let bulge = r * (1.0 + 0.045 * (u * PI).sin() * (v * PI).sin());
                Vec3::new(a.cos() * b.cos(), a.sin(), a.cos() * b.sin()) * bulge
            }, move |_, _| tone);
        }
    }
    g.ellipsoid(Vec3::ZERO, Vec3::splat(r * 0.985), hex(0xa9c9e2));
    // Túnel de entrada hacia +Z.
    let arch = |rr: f32, z: f32| (0..=10).map(|i| { let a = i as f32 / 10.0 * PI; Vec3::new(a.cos() * rr, a.sin() * rr, z) }).collect::<Vec<_>>();
    for z in [1.45, 1.85, 2.25] {
        g.tube(&arch(0.72, z), 0.2, mix(hex(0xe4f2fc), Color::WHITE, z - 1.4));
    }
    g.tex(Tex::Plain).disc_z(Vec3::new(0.0, 0.0, 2.3), 0.62, hex(0x33506e));
    g
}

pub fn snowman(s: f32) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Snow);
    g.sphere(Vec3::Y * 0.62 * s, 0.72 * s, Color::WHITE).sphere(Vec3::Y * 1.62 * s, 0.52 * s, Color::WHITE).sphere(Vec3::Y * 2.36 * s, 0.37 * s, Color::WHITE);
    g.tex(Tex::Plain);
    for x in [-0.13, 0.13] {
        g.ball(Vec3::new(x, 2.46, 0.33) * s, 0.05 * s, COAL);
    }
    for k in 0..5 {
        let a = -0.5 + k as f32 * 0.25;
        g.ball(Vec3::new(a.sin() * 0.24, 2.26 - 0.05 * a.cos(), 0.33) * s, 0.025 * s, COAL);
    }
    for y in [1.4, 1.6, 1.8] {
        g.ball(Vec3::new(0.0, y, 0.5) * s, 0.05 * s, COAL);
    }
    g.append(Geo::new().cone(Vec3::ZERO, 0.075 * s, 0.42 * s, hex(0xff8a2a)), xyz(0.0, 2.36 * s, 0.33 * s).with_rotation(Quat::from_rotation_x(PI / 2.0)));
    g.tex(Tex::Cloth).torus(Vec3::Y * 2.02 * s, 0.33 * s, 0.1 * s, hex(0xe0383f));
    g.rounded_box(Vec3::new(0.25, 1.72, 0.42) * s, Vec3::new(0.1, 0.3, 0.05) * s, 0.04 * s, hex(0xe0383f));
    g.tex(Tex::Velvet).cylinder(Vec3::Y * 2.62 * s, 0.42 * s, 0.05 * s, 0.02, COAL).cylinder(Vec3::Y * 2.65 * s, 0.27 * s, 0.42 * s, 0.03, COAL);
    g.tex(Tex::Bark);
    for x in [-1.0f32, 1.0] {
        g.tube(&[Vec3::new(x * 0.45, 1.7, 0.0) * s, Vec3::new(x * 0.9, 1.95, 0.05) * s, Vec3::new(x * 1.12, 2.25, 0.05) * s], 0.035 * s, WALNUT);
        g.tube(&[Vec3::new(x * 0.95, 2.0, 0.05) * s, Vec3::new(x * 1.18, 2.02, 0.1) * s], 0.025 * s, WALNUT);
    }
    g
}

/// Faro a franjas, de unos 7 de alto.
pub fn lighthouse() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Rock).ellipsoid(Vec3::Y * -0.1, Vec3::new(1.9, 0.7, 1.7), hex(0xb9c4d2));
    g.tex(Tex::Concrete);
    let r = |k: f32| 1.02 - 0.42 * k;
    for i in 0..5 {
        let (a, b) = (i as f32 / 5.0, (i as f32 + 1.0) / 5.0);
        g.lathe(Vec3::Y * 0.3, &[(r(a), a * 4.9), (r(b), b * 4.9)], 28, if i % 2 == 0 { hex(0xe23a3f) } else { Color::WHITE });
    }
    g.tex(Tex::Metal).cylinder(Vec3::Y * 5.2, 0.86, 0.14, 0.03, hex(0x3b4a52));
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        g.capsule(Vec3::new(a.cos() * 0.8, 5.3, a.sin() * 0.8), Vec3::new(a.cos() * 0.8, 5.65, a.sin() * 0.8), 0.02, 0.02, hex(0x3b4a52));
    }
    g.torus(Vec3::Y * 5.66, 0.8, 0.025, hex(0x3b4a52));
    g.tex(Tex::Lamp).lathe(Vec3::Y * 5.34, &[(0.42, 0.0), (0.42, 0.75)], 8, hex(0xffe28a));
    g.tex(Tex::Metal).lathe(Vec3::Y * 6.08, &[(0.62, 0.0), (0.5, 0.18), (0.1, 0.62), (0.0, 0.66)], 20, hex(0xe23a3f));
    g.tex(Tex::Wood).block(Vec3::new(0.0, 0.95, 0.93), Vec3::new(0.26, 0.5, 0.12), hex(0x3e6f8f));
    for y in [2.2, 3.6] {
        g.tex(Tex::Lamp).block(Vec3::new(0.0, y, r((y - 0.3) / 4.9)), Vec3::new(0.12, 0.2, 0.04), WARM);
    }
    g
}

/// Témpano facetado con el pie azulado.
pub fn iceberg(seed: usize) -> Geo {
    let mut g = Geo::new();
    let n = 7;
    let rim = |y: f32, k: usize| {
        let a = k as f32 / n as f32 * TAU + 0.4 * dice(seed);
        let r = (1.0 - y * 0.62) * (0.72 + 0.5 * dice(seed * 13 + k + (y * 10.0) as usize * 31));
        Vec3::new(a.cos() * r, y * (1.0 + 0.5 * dice(seed + k)), -a.sin() * r)
    };
    let mut tri = |a: Vec3, b: Vec3, c: Vec3| {
        let nn = (b - a).cross(c - a).normalize_or(Vec3::Y);
        g.tex(if nn.y > 0.55 { Tex::Snow } else { Tex::Ice }).fan(a, &[b, c], |_| nn, mix(hex(0x9fd4f2), Color::WHITE, (0.4 + 0.6 * nn.y).clamp(0.0, 1.0)));
    };
    for k in 0..n {
        let j = (k + 1) % n;
        for (lo, hi) in [(-0.2f32, 0.5f32), (0.5, 0.95)] {
            let (a, b, c, d) = (rim(lo, k), rim(lo, j), rim(hi, j), rim(hi, k));
            tri(a, b, c);
            tri(a, c, d);
        }
        tri(rim(0.95, k), rim(0.95, j), Vec3::Y * (1.25 + 0.4 * dice(seed + 50)));
    }
    g
}

/// Pingüino de pie, de 1 de alto, con bufanda.
pub fn penguin(scarf: Color) -> Geo {
    let mut g = Geo::new();
    let black = hex(0x2c3448);
    g.tex(Tex::Hair);
    g.ellipsoid(Vec3::Y * 0.4, Vec3::new(0.3, 0.4, 0.27), black).sphere(Vec3::Y * 0.82, 0.21, black);
    g.ellipsoid(Vec3::new(0.0, 0.38, 0.07), Vec3::new(0.24, 0.34, 0.225), Color::WHITE);
    for x in [-1.0f32, 1.0] {
        g.ellipsoid_res(Vec3::new(x * 0.075, 0.84, 0.115), Vec3::new(0.1, 0.12, 0.11), Color::WHITE, 14, 9);
        g.capsule(Vec3::new(x * 0.27, 0.58, 0.0), Vec3::new(x * 0.4, 0.26, 0.04), 0.07, 0.04, black);
        g.tex(Tex::Plain).ball(Vec3::new(x * 0.075, 0.87, 0.21), 0.032, COAL).ball(Vec3::new(x * 0.065, 0.882, 0.235), 0.011, Color::WHITE);
        g.ellipsoid_res(Vec3::new(x * 0.12, 0.025, 0.12), Vec3::new(0.1, 0.035, 0.15), hex(0xff9a2a), 12, 7).tex(Tex::Hair);
    }
    g.tex(Tex::Plain).append(Geo::new().cone(Vec3::ZERO, 0.06, 0.15, hex(0xff9a2a)), xyz(0.0, 0.79, 0.19).with_rotation(Quat::from_rotation_x(PI / 2.0)));
    g.tex(Tex::Cloth).torus(Vec3::Y * 0.65, 0.19, 0.055, scarf).rounded_box(Vec3::new(0.12, 0.53, 0.22), Vec3::new(0.05, 0.13, 0.025), 0.02, scarf);
    g
}

pub fn teddy(c: Color) -> Geo {
    let mut g = Geo::new();
    let pale = lighten(c, 0.45);
    g.tex(Tex::Hair);
    g.ellipsoid(Vec3::Y * 0.27, Vec3::new(0.23, 0.26, 0.2), c).sphere(Vec3::Y * 0.65, 0.21, c);
    g.ellipsoid_res(Vec3::new(0.0, 0.27, 0.07), Vec3::new(0.16, 0.19, 0.15), pale, 14, 9).ellipsoid_res(Vec3::new(0.0, 0.6, 0.16), Vec3::new(0.1, 0.08, 0.08), pale, 14, 9);
    for x in [-1.0f32, 1.0] {
        g.ball(Vec3::new(x * 0.16, 0.82, 0.0), 0.08, c).ball(Vec3::new(x * 0.16, 0.82, 0.04), 0.05, pale);
        g.capsule(Vec3::new(x * 0.2, 0.42, 0.04), Vec3::new(x * 0.32, 0.25, 0.14), 0.08, 0.075, c);
        g.capsule(Vec3::new(x * 0.13, 0.09, 0.08), Vec3::new(x * 0.18, 0.08, 0.28), 0.09, 0.095, c);
        g.tex(Tex::Plain).ball(Vec3::new(x * 0.075, 0.7, 0.185), 0.025, COAL).tex(Tex::Hair);
    }
    g.tex(Tex::Plain).ball(Vec3::new(0.0, 0.635, 0.235), 0.032, COAL);
    g
}

/// Globo de radio 1 con su nudo, anclado por abajo en el origen.
pub fn balloon(c: Color) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Plain).surface(28, 18, true, |u, v| {
        let d = sphere_dir(u, v);
        let pinch = 1.0 - 0.3 * (0.5 - 0.5 * d.y).powi(3);
        Vec3::new(d.x * pinch, 1.18 + d.y * 1.14, d.z * pinch)
    }, |p, n| mix(darken(c, 0.12), lighten(c, 0.32), ((p.y / 2.4) * 0.5 + 0.5 * n.dot(Vec3::new(0.4, 0.75, 0.52)).max(0.0)).clamp(0.0, 1.0)));
    g.cone(Vec3::NEG_Y * 0.05, 0.1, 0.16, darken(c, 0.15));
    g
}

pub fn trophy() -> Geo {
    let mut g = Geo::new();
    let c = hex(0xffc93a);
    g.lathe(Vec3::ZERO, &[(0.0, 0.0), (0.34, 0.0), (0.34, 0.12), (0.2, 0.2), (0.08, 0.34), (0.07, 0.6), (0.2, 0.72), (0.42, 0.95), (0.5, 1.5), (0.44, 1.5), (0.36, 1.0), (0.0, 0.82)], 32, c);
    for s in [-1.0f32, 1.0] {
        g.tube(&(0..=8).map(|i| { let a = -PI / 2.0 + i as f32 / 8.0 * PI; Vec3::new(s * (0.46 + 0.24 * a.cos()), 1.18 + 0.24 * a.sin(), 0.0) }).collect::<Vec<_>>(), 0.045, c);
    }
    g.prism(&star_outline(5, 0.2, 0.09), 0.08, xyz(0.0, 1.22, 0.47), lighten(c, 0.5));
    g
}

/// Luna creciente en el plano XY.
pub fn moon(c: Color) -> Geo {
    let mut g = Geo::new();
    let n = 18;
    // Dos arcos: el de fuera y, de vuelta, el de dentro.
    for i in 0..n {
        let p = |k: usize| {
            let a = -1.9 + 3.8 * k as f32 / n as f32;
            (Vec2::from_angle(a), Vec2::new(0.36, 0.0) * -1.0 + Vec2::from_angle(a) * Vec2::new(0.84, 0.9))
        };
        let ((a, b), (c1, d)) = (p(i), p(i + 1));
        g.tex(Tex::Lamp).prism(&[b, a, c1, d], 0.12, Transform::from_rotation(Quat::from_rotation_z(0.4)), c);
    }
    g
}

/// Estrella rellena con cuerpo.
pub fn star(r: f32, c: Color) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Lamp).prism(&star_outline(5, r, r * 0.48), r * 0.35, Transform::IDENTITY, c);
    g
}

/// Arco de meta con globos, de ancho interior `w`.
pub fn finish_arch(w: f32, h: f32) -> Geo {
    let mut g = Geo::new();
    let n = 26;
    for i in 0..=n {
        let a = i as f32 / n as f32 * PI;
        let p = Vec3::new(a.cos() * w / 2.0, a.sin() * h, 0.0);
        let c = PLAYER_COLORS[i % 8];
        for (k, o) in [Vec3::new(0.0, 0.0, 0.13), Vec3::new(0.12, 0.1, -0.08), Vec3::new(-0.12, -0.08, -0.05)].into_iter().enumerate() {
            g.tex(Tex::Plain).ellipsoid_res(p + o, Vec3::splat(0.19 + 0.05 * dice(i * 3 + k)), lighten(c, 0.1 * k as f32), 12, 8);
        }
    }
    g
}

/// Suelo a cuadros de meta entre dos esquinas.
pub fn checkers(g: &mut Geo, at: Vec3, nx: usize, nz: usize, s: f32) {
    g.tex(Tex::Cloth);
    for i in 0..nx * nz {
        let (x, z) = ((i % nx) as f32, (i / nx) as f32);
        let c = if (i % nx + i / nx).is_multiple_of(2) { Color::WHITE } else { COAL };
        g.block(at + Vec3::new((x + 0.5 - nx as f32 / 2.0) * s, 0.0, (z + 0.5 - nz as f32 / 2.0) * s), Vec3::new(s / 2.0, 0.02, s / 2.0), c);
    }
}

/// Bosquecillo sembrado en un rectángulo, sin pisar lo que diga `skip`.
pub fn grove(g: &mut Geo, n: usize, seed: usize, area: [f32; 4], size: f32, pines: bool, skip: impl Fn(Vec2) -> bool) {
    let [x0, x1, z0, z1] = area;
    for i in 0..n {
        let k = seed + i * 3;
        let p = Vec2::new(x0 + (x1 - x0) * dice(k), z0 + (z1 - z0) * dice(k + 1));
        if skip(p) {
            continue;
        }
        let s = size * (0.75 + 0.6 * dice(k + 2));
        let c = mix(hex(0x4f9b3c), hex(0x86c24a), dice(k + 7));
        let tree = if pines { props::pine(mix(c, hex(0x2f7a5a), 0.5), k as f32) } else { props::tree(c, k as f32) };
        g.append(&tree, put(p.x, 0.0, p.y, k as f32, s));
    }
}

/// Colinas suaves en el horizonte.
pub fn hills(g: &mut Geo, t: Tex, y: f32, z: f32, c: Color) {
    g.tex(t);
    for i in 0..7 {
        let x = (i as f32 - 3.0) * 15.0 + 6.0 * dice(i + 60);
        let r = 11.0 + 7.0 * dice(i + 70);
        g.ellipsoid(Vec3::new(x, y - r * 0.3, z - 8.0 * dice(i + 80)), Vec3::new(r, r * 0.62, r * 0.6), mix(c, lighten(c, 0.3), dice(i + 90)));
    }
}

// ---------------------------------------------------------------- Cámara y piezas de ambiente


/// Acerca la cámara a un punto hasta quedar a `far`, sin cambiar de lado: para el desenlace.
pub fn close_up(rig: &mut CameraRig, at: Vec3, far: f32) {
    let from = (rig.eye - rig.look).normalize_or(Vec3::Z);
    let fov = rig.fov;
    rig.speed = 1.5;
    rig.aim(at + from * far, at, fov);
}

/// Banderín que agita alguien de la grada, para que la afición no parezca de piedra.
pub fn pennant(kit: &mut Kit, k: usize, at: Vec3) -> Entity {
    let mesh = kit.cached_kind("banderín de grada", k % 8, || {
        let mut g = Geo::new();
        g.tex(Tex::Wood).capsule(Vec3::ZERO, Vec3::Y * 1.1, 0.025, 0.02, CREAM);
        g.tex(Tex::Cloth).prism(&[Vec2::new(0.0, 1.1), Vec2::new(0.0, 0.62), Vec2::new(0.75, 0.86)], 0.03, Transform::IDENTITY, PLAYER_COLORS[k % 8]);
        g
    });
    let m = kit.mats.toy.clone();
    let sway = Sway { base: Quat::IDENTITY, axis: Vec3::Z, amp: 0.5, speed: 4.0 + 2.0 * dice(k + 9), phase: k as f32 * 1.3 };
    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation(at), sway)).id()
}

/// Surtidor de fuente: un chorro que sube y una corona de arcos que caen a `r` del centro.
pub fn fountain_jet(h: f32, r: f32) -> Geo {
    let mut g = Geo::new();
    let c = hex(0xe2f6ff);
    g.tex(Tex::Snow).capsule(Vec3::ZERO, Vec3::Y * h, 0.07, 0.05, c).ball(Vec3::Y * h, 0.1, Color::WHITE);
    for k in 0..10 {
        let a = k as f32 / 10.0 * TAU;
        let line: Vec<Vec3> = (0..=9).map(|j| { let q = j as f32 / 9.0; Vec3::new(a.cos() * r * q, h * (1.0 + 0.9 * q - 2.2 * q * q), a.sin() * r * q) }).collect();
        g.tube_tapered(&line, |q| 0.022 + 0.03 * q, c);
        g.ball(line[9], 0.07, Color::WHITE);
    }
    g
}

/// Jirones de niebla a ras de suelo que cruzan despacio el escenario; `half` es lo que ocupan.
pub fn mist(kit: &mut Kit, n: usize, c: Color, half: Vec3) -> Vec<Entity> {
    let mesh = kit.cached("niebla", || {
        let mut g = Geo::new();
        g.surface(32, 8, true, |u, v| {
            let a = -u * TAU;
            Vec3::new(a.cos(), 0.0, a.sin()) * (1.0 - v) * (1.0 + 0.12 * (a * 3.0).sin())
        }, |p, _| Color::WHITE.with_alpha((1.0 - p.length() / 1.12).clamp(0.0, 1.0).powi(2)));
        g
    });
    let m = kit.material("niebla", c, |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, fog_enabled: false, ..default() });
    (0..n)
        .map(|k| {
            let at = Vec3::new((dice(k + 11) * 2.0 - 1.0) * half.x, half.y * (0.4 + 0.6 * dice(k + 21)), (dice(k + 31) * 2.0 - 1.0) * half.z);
            let pace = (0.25 + 0.35 * dice(k)) * if k % 2 == 0 { 1.0 } else { -1.0 };
            kit.commands
                .spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(m.clone()),
                    Transform::from_translation(at).with_scale(Vec3::new(3.2 + 2.4 * dice(k + 3), 1.0, 1.3 + 1.1 * dice(k + 5))),
                    Cross { velocity: Vec3::X * pace, limit: half.x },
                    NotShadowCaster,
                ))
                .id()
        })
        .collect()
}

/// Mata de hierba alta, con sus briznas dobladas.
pub fn tuft(c: Color, seed: usize) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Leaf);
    for k in 0..9 {
        let (a, h) = (dice(seed + k) * TAU, 0.3 + 0.28 * dice(seed + k + 30));
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        g.tube_tapered(&[d * 0.05, d * 0.1 + Vec3::Y * h * 0.6, d * (0.16 + 0.2 * h) + Vec3::Y * h], |t| 0.03 * (1.0 - 0.85 * t), mix(c, lighten(c, 0.25), dice(seed + k + 60)));
    }
    g
}

/// Dientes de un engranaje de radio `r`, de cara a +Z, con sus radios y su buje.
pub fn gear(r: f32, teeth: usize, c: Color) -> Geo {
    let mut g = Geo::new();
    let q = Quat::from_rotation_x(PI / 2.0);
    let ring = r * 0.8;
    g.tex(Tex::Metal).lathe(Vec3::ZERO, &[(ring * 0.78, -r * 0.1), (ring, -r * 0.1), (ring, r * 0.1), (ring * 0.78, r * 0.1), (ring * 0.78, -r * 0.1)], 40, c);
    let mut out = Geo::new();
    out.append(&g, Transform::from_rotation(q));
    out.tex(Tex::Metal);
    for k in 0..teeth {
        let a = Quat::from_rotation_z(k as f32 / teeth as f32 * TAU);
        out.rounded_box_q(a * Vec3::Y * r * 0.88, a, Vec3::new(r * PI * 0.4 / teeth as f32, r * 0.14, r * 0.1), r * 0.03, c);
    }
    for k in 0..5 {
        let a = Quat::from_rotation_z(k as f32 / 5.0 * TAU);
        out.block_q(a * Vec3::Y * r * 0.36, a, Vec3::new(r * 0.07, r * 0.32, r * 0.06), darken(c, 0.12));
    }
    out.cylinder_z(Vec3::ZERO, r * 0.2, r * 0.13, lighten(c, 0.2));
    out
}

impl Geo {
    /// Disco vertical mirando a +Z.
    pub fn disc_z(&mut self, c: Vec3, r: f32, color: Color) -> &mut Self {
        let rim: Vec<Vec3> = (0..32).map(|i| c + (Vec2::from_angle(i as f32 / 32.0 * TAU) * r).extend(0.0)).collect();
        self.fan(c, &rim, |_| Vec3::Z, color)
    }

    /// Cilindro tumbado a lo largo de Z, centrado en `c`; `half` es la mitad de su largo.
    pub fn cylinder_z(&mut self, c: Vec3, r: f32, half: f32, color: Color) -> &mut Self {
        let mut g = Geo::new();
        g.cylinder(Vec3::NEG_Y * half, r, half * 2.0, (r * 0.15).min(half * 0.3), color);
        self.append(&g, Transform::from_translation(c).with_rotation(Quat::from_rotation_x(PI / 2.0)))
    }
}

/// Acercamiento al desenlace: encuadra a los que se quiera ver, mirando desde `back`.
pub fn gather(rig: &mut CameraRig, who: &[Vec3], back: Vec3, near: f32) {
    if who.is_empty() {
        return;
    }
    let c = who.iter().sum::<Vec3>() / who.len() as f32 + Vec3::Y * 1.0;
    let wide = who.iter().map(|p| (p.x - c.x).abs()).fold(0.0, f32::max) + 1.6;
    let (dir, fov) = (back.normalize(), 0.56f32);
    let far = (wide / ((fov / 2.0).tan() * 16.0 / 9.0)).max(near);
    rig.speed = 1.6;
    rig.aim(c + dir * far, c, fov);
}

/// Bola de espejos de radio 1.
pub fn mirror_ball() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Metal).sphere(Vec3::ZERO, 0.95, hex(0x7f86b8));
    for r in 0..9 {
        let b = (r as f32 - 4.0) / 4.6 * PI / 2.0;
        let n = (20.0 * b.cos()).max(4.0) as usize;
        for k in 0..n {
            let q = Quat::from_rotation_y(k as f32 / n as f32 * TAU) * Quat::from_rotation_x(-b);
            let lit = dice(r * 31 + k) > 0.6;
            let c = if lit { [Color::WHITE, hex(0xffd6f2), hex(0xbfeaff)][k % 3] } else { hex(0xaab4de) };
            g.tex(if lit { Tex::Lamp } else { Tex::Metal }).block_q(q * Vec3::Z * 0.96, q, Vec3::new(0.125, 0.14, 0.04), c);
        }
    }
    g
}

/// Primera fila de público, de espaldas a la cámara: solo asoman cabezas y brazos.
pub fn front_row(g: &mut Geo, half: f32, y: f32, z: f32) {
    let n = (half * 2.0 / 0.95) as usize;
    for k in (0..n).filter(|k| dice(k + 610) < 0.85) {
        let mut f = Geo::new();
        fan(&mut f, Vec3::ZERO, k * 3 + 400);
        g.append(&f, put((k as f32 + 0.5) * 0.95 - half, y + 0.2 * dice(k + 90), z + 0.4 * dice(k), PI, 1.15));
    }
}

/// Sol (o luna) enorme en el horizonte, con su halo.
pub fn great_sun(kit: &mut Kit, at: Vec3, r: f32, c: Color) -> Vec<Entity> {
    let light = light_material(kit);
    let mut g = Geo::new();
    g.disc_z(Vec3::ZERO, r, c);
    let mut h = Geo::new();
    h.surface(48, 6, true, |u, v| {
        let a = -u * TAU;
        Vec3::new(a.cos(), -a.sin(), 0.0) * r * (3.2 - 2.25 * v)
    }, |p, _| c.with_alpha(0.5 * ((3.2 - p.length() / r) / 2.25).clamp(0.0, 1.0).powi(2)));
    let (a, b) = (kit.geo(g, &light, Transform::from_translation(at)), kit.geo(h, &light, Transform::from_translation(at - Vec3::Z * 0.5)));
    for e in [a, b] {
        kit.commands.entity(e).insert(bevy::light::NotShadowCaster);
    }
    vec![a, b]
}

/// Mar o río animado a la altura `y`. `calm` baja la profundidad (y el color) cerca del centro.
pub fn water(kit: &mut Kit, y: f32, half: Vec2, calm: f32) -> Entity {
    let mut g = Geo::new();
    g.tex(Tex::Water).surface(40, 40, false, |u, v| Vec3::new((u * 2.0 - 1.0) * half.x, y, (1.0 - 2.0 * v) * half.y), |_, _| Color::WHITE);
    g.weigh(|p, _| Vec4::new(((Vec2::new(p.x, p.z).length() - calm) / (calm * 1.4 + 6.0)).clamp(0.12, 1.0), 0.0, 0.0, 1.0));
    let m = kit.mats.sea.clone();
    kit.geo(g, &m, Transform::IDENTITY)
}

/// Valla de postes y dos travesaños.
pub fn fence(g: &mut Geo, a: Vec3, b: Vec3, h: f32, c: Color) {
    let n = (a.distance(b) / 1.3).ceil().max(1.0) as usize;
    g.tex(Tex::Wood);
    for k in 0..=n {
        let p = a.lerp(b, k as f32 / n as f32);
        g.capsule(p, p + Vec3::Y * h, 0.07, 0.06, c);
    }
    for y in [0.42, 0.82] {
        g.capsule(a + Vec3::Y * h * y, b + Vec3::Y * h * y, 0.045, 0.045, lighten(c, 0.12));
    }
}

/// Bandera en su mástil, ondeando hacia +X.
pub fn flag(c: Color, h: f32) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Wood).capsule(Vec3::ZERO, Vec3::Y * h, 0.06, 0.05, CREAM);
    g.tex(Tex::Plain).ball(Vec3::Y * (h + 0.06), 0.1, GOLD);
    g.tex(Tex::Cloth).surface(12, 5, false, |u, v| Vec3::new(u * h * 0.42, h - 0.08 - (1.0 - v) * h * 0.27, 0.07 * (u * 7.0).sin() * u), |_, _| c);
    g.surface(12, 5, false, |u, v| Vec3::new((1.0 - u) * h * 0.42, h - 0.08 - (1.0 - v) * h * 0.27, 0.07 * ((1.0 - u) * 7.0).sin() * (1.0 - u) - 0.01), |_, _| darken(c, 0.08));
    g
}

/// Prado con ondulaciones suaves, plano en el centro.
pub fn meadow(g: &mut Geo, t: Tex, y: f32, flat: f32, r: f32, c: Color) {
    g.tex(t).surface(56, 24, true, |u, v| {
        let (a, d) = (-u * TAU, (1.0 - v) * r);
        let k = ((d - flat) / 14.0).clamp(0.0, 1.0);
        Vec3::new(a.cos() * d, y + k * (0.5 * (a * 5.0 + d * 0.3).sin() + 0.4 * (a * 9.0).cos() + 0.3), a.sin() * d)
    }, move |p, _| mix(c, darken(c, 0.14), 0.5 + 0.5 * (p.x * 0.33 + (p.z * 0.27).sin() * 2.0).sin()));
}

/// Globo aerostático o dirigible sencillo, con su cesta.
pub fn blimp(c: Color) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Cloth).ellipsoid(Vec3::Y * 1.2, Vec3::new(2.1, 0.95, 0.95), c);
    for k in 0..3 {
        g.torus_oriented(Vec3::new(-0.9 + k as f32 * 0.9, 1.2, 0.0), Quat::from_rotation_z(PI / 2.0), [0.87, 0.95, 0.87][k], 0.035, CREAM);
    }
    for q in 0..4 {
        let a = q as f32 * PI / 2.0;
        g.prism(&[Vec2::new(0.0, 0.0), Vec2::new(0.75, 0.3), Vec2::new(0.75, 0.85), Vec2::new(0.1, 0.75)], 0.05, Transform::from_xyz(1.45, 1.2, 0.0).with_rotation(Quat::from_rotation_x(a)), darken(c, 0.12));
    }
    g.tex(Tex::Wood).rounded_box(Vec3::Y * -0.05, Vec3::new(0.7, 0.26, 0.36), 0.08, WALNUT);
    g.rounded_box(Vec3::Y * 0.2, Vec3::new(0.76, 0.05, 0.42), 0.04, OAK);
    for (x, z) in [(-0.55, -0.3), (0.55, -0.3), (-0.55, 0.3), (0.55, 0.3)] {
        g.capsule(Vec3::new(x, 0.2, z), Vec3::new(x * 1.1, 0.65, z), 0.02, 0.02, COAL);
    }
    g
}

/// Gaviota planeando hacia +X.
pub fn gull() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Plain).ellipsoid(Vec3::ZERO, Vec3::new(0.34, 0.1, 0.1), Color::WHITE).ball(Vec3::new(0.32, 0.05, 0.0), 0.09, Color::WHITE);
    g.cone(Vec3::new(0.4, 0.03, 0.0), 0.035, 0.06, hex(0xff9a2e));
    for s in [-1.0f32, 1.0] {
        g.tube(&[Vec3::new(0.05, 0.05, s * 0.05), Vec3::new(0.0, 0.24, s * 0.42), Vec3::new(-0.12, 0.16, s * 0.85)], 0.05, hex(0xe8eef5));
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decor_builds_with_finite_normals() {
        let mut g = Geo::new();
        ground(&mut g, Tex::Cobble, 0.0, 5.0, Color::WHITE);
        bunting(&mut g, Vec3::ZERO, Vec3::X * 4.0, 0.4);
        string_lights(&mut g, Vec3::ZERO, Vec3::X * 4.0, 0.4);
        checkers(&mut g, Vec3::ZERO, 4, 2, 0.5);
        grove(&mut g, 3, 1, [0.0, 5.0, 0.0, 5.0], 1.0, true, |_| false);
        hills(&mut g, Tex::Grass, 0.0, -20.0, Color::WHITE);
        let c = OAK;
        for p in [lamp_post(), crate_box(1.0, Some(c)), hay(), cactus(1.0), house(3.0, 4.0, c, 1), bench(), column(4.0, 0.4, c), curtain(3.0, 3.0, c),
            stand(4.0, 2, 1), spotlight(c), beam(c, 4.0, 1.0), gift(Vec3::splat(0.3), c, c), bicycle(), wheel(), igloo(), snowman(1.0), lighthouse(),
            iceberg(2), penguin(c), teddy(c), balloon(c), trophy(), moon(c), star(1.0, c), finish_arch(4.0, 3.0), mirror_ball(), tuft(c, 3), gear(1.0, 12, c)]
        {
            assert!(p.vertex_count() > 0);
            g.append(&p, Transform::IDENTITY);
        }
        assert!((0..g.vertex_count()).all(|i| g.normal(i).is_finite()));
    }
}
