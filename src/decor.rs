//! Almacén de decorados: piezas de `Geo` con su textura, pensadas para
//! juntarse en una sola malla por escena.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::geo::*;
use crate::kit::Kit;
use crate::play::movers::Sway;
use crate::ui::widgets::GOLD;
use crate::state::PLAYER_COLORS;
use crate::textures::Tex;

/// Azar fijo entre 0 y 1 para colocar decorados.
pub fn dice(k: usize) -> f32 {
    let x = (k as f32 * 12.9898 + 4.1).sin() * 43_758.547;
    x - x.floor()
}

pub const OAK: Color = hex(0xd59a5e);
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
        g.tex(Tex::Plain).lathe(p - Vec3::Y * 0.095, &[(0.035, 0.0), (0.035, 0.11), (0.0, 0.13)], 8, hex(0x4a3b3a));
        g.tex(Tex::Lamp).ellipsoid_res(p - Vec3::Y * 0.15, Vec3::splat(0.085), WARM, 10, 7);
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
    // Las molduras: medio aro, que lo de dentro no se ve.
    let ring = |g: &mut Geo, y: f32, k: f32| { g.lathe(Vec3::Y * y, &(0..=6).map(|i| { let (s, c) = (PI * (i as f32 / 6.0 - 0.5)).sin_cos(); (r * (k + 0.2 * c), r * 0.2 * s) }).collect::<Vec<_>>(), 32, c); };
    ring(&mut g, 0.3, 1.1);
    g.surface(36, 6, true, |u, v| {
        let a = -u * TAU;
        let rr = r * (1.0 - 0.13 * v) * (1.0 - 0.07 * (a * 12.0).cos().abs());
        Vec3::new(a.cos() * rr, 0.3 + v * (h - 0.7), a.sin() * rr)
    }, |_, _| c);
    ring(&mut g, h - 0.36, 1.05);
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

/// Estrella rellena con cuerpo.
pub fn star(r: f32, c: Color) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Lamp).prism(&star_outline(5, r, r * 0.48), r * 0.35, Transform::IDENTITY, c);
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

/// Mata de hierba alta, con sus briznas dobladas.
pub fn tuft(c: Color, seed: usize) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Leaf);
    for k in 0..9 {
        let (a, h) = (dice(seed + k) * TAU, 0.3 + 0.28 * dice(seed + k + 30));
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        g.stem(&[d * 0.05, d * 0.1 + Vec3::Y * h * 0.6, d * (0.16 + 0.2 * h) + Vec3::Y * h], |t| 0.03 * (1.0 - 0.85 * t), mix(c, lighten(c, 0.25), dice(seed + k + 60)));
    }
    g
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
        bunting(&mut g, Vec3::ZERO, Vec3::X * 4.0, 0.4);
        string_lights(&mut g, Vec3::ZERO, Vec3::X * 4.0, 0.4);
        checkers(&mut g, Vec3::ZERO, 4, 2, 0.5);
        hills(&mut g, Tex::Grass, 0.0, -20.0, Color::WHITE);
        let c = OAK;
        for p in [lamp_post(), hay(), bench(), column(4.0, 0.4, c), curtain(3.0, 3.0, c), beam(c, 4.0, 1.0), balloon(c), trophy(), star(1.0, c), tuft(c, 3)] {
            assert!(p.vertex_count() > 0);
            g.append(&p, Transform::IDENTITY);
        }
        assert!((0..g.vertex_count()).all(|i| g.normal(i).is_finite()));
    }
}
