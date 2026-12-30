//! Las ruinas por código: lo fijo de la sede (patio, estanque, pérgola y templo), las dianas de cada
//! puesto y lo que enseña el viento.

use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::course::*;
use crate::decor::{self, dice};
use crate::geo::*;
use crate::kit::Kit;
use crate::play::fx;
use crate::play::movers::Sway;
use crate::props;
use crate::textures::Tex;

const MARBLE: Color = hex(0xf0e4cf);
const SAND: Color = hex(0xe3cda6);
const WOOD: Color = hex(0xa8703f);
const DARK: Color = hex(0x74492a);
const ROPE: Color = hex(0xd9bd85);
const VINE: Color = hex(0x4f9a3f);
/// Anillos de la diana, de fuera adentro.
pub const RINGS: [Color; 5] = [hex(0xfbf3e2), hex(0x17a3a8), hex(0x2c4f8f), hex(0xf2603f), hex(0xffc928)];

/// Color de unos puntos: el del anillo que los vale.
pub fn tint(points: u32) -> Color {
    match points {
        0 => hex(0x8b97a8),
        2 => hex(0xa9977a),
        p => RINGS[(p as usize / 2).clamp(1, 5) - 1],
    }
}

// ---------------------------------------------------------------- Piezas

/// Enredadera que sigue unos puntos, con sus hojas y alguna flor.
fn vine(g: &mut Geo, pts: &[Vec3], thick: f32, seed: usize) {
    g.tex(Tex::Bark).tube(pts, thick, hex(0x6d6a35));
    let n = pts.len() - 1;
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let leaves = (total * 9.0) as usize;
    for k in 0..leaves {
        let u = k as f32 / leaves as f32 * n as f32;
        let (i, f) = ((u as usize).min(n - 1), u.fract());
        let d = Vec3::new(dice(seed + k) - 0.5, dice(seed + k + 50) - 0.6, dice(seed + k + 90) - 0.5) * 0.34;
        let p = pts[i].lerp(pts[i + 1], f) + d;
        let s = 0.07 + 0.07 * dice(seed + k * 3);
        if dice(seed + k * 7) > 0.9 {
            let c = [hex(0xff7fa8), hex(0xffffff), hex(0xffb03a)][k % 3];
            g.tex(Tex::Plain).ellipsoid_res(p + d * 0.4, Vec3::new(s, s * 0.6, s), c, 8, 5);
        } else {
            g.tex(Tex::Leaf).ellipsoid_res(p, Vec3::new(s, s * 0.45, s * 0.8), mix(VINE, lighten(VINE, 0.3), dice(seed + k + 7)), 7, 5);
        }
    }
}

/// Enredadera en espiral alrededor de una columna.
fn climber(g: &mut Geo, foot: Vec3, r: f32, h: f32, seed: usize) {
    let a0 = dice(seed) * TAU;
    let pts: Vec<Vec3> = (0..16).map(|k| {
        let u = k as f32 / 15.0;
        let a = a0 + u * 5.0;
        foot + Vec3::new(a.cos() * r, u * h, a.sin() * r)
    }).collect();
    vine(g, &pts, 0.035, seed);
}

/// Tambor caído de una columna.
fn drum(g: &mut Geo, at: Vec3, yaw: f32, r: f32, half: f32) {
    let mut d = Geo::new();
    d.tex(Tex::Masonry).cylinder_z(Vec3::ZERO, r, half, MARBLE);
    g.append(&d, Transform::from_translation(at + Vec3::Y * (r - 0.06)).with_rotation(Quat::from_rotation_y(yaw)));
}

/// Pebetero de piedra; la llama va aparte.
fn brazier(g: &mut Geo, at: Vec3, h: f32) {
    g.tex(Tex::Masonry).lathe(at, &[(0.42, 0.0), (0.42, 0.14), (0.2, 0.22), (0.17, h * 0.7), (0.3, h * 0.8)], 20, SAND);
    g.tex(Tex::Metal).lathe(at + Vec3::Y * h * 0.8, &[(0.12, 0.0), (0.44, 0.16), (0.5, 0.34), (0.42, 0.34), (0.3, 0.2), (0.0, 0.18)], 24, hex(0x9a6a35));
}

/// Tarima redonda de quien tira, con la cara de arriba en y = 0.
fn dais() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(1.5, FLOOR - 0.3), (1.5, -0.03), (1.46, 0.0), (1.18, 0.0)], 40, MARBLE);
    g.tex(Tex::Tiles).lathe(Vec3::ZERO, &[(1.18, 0.0), (0.0, 0.0)], 40, hex(0xe9d3ae));
    g.tex(Tex::Plain).lathe(Vec3::Y * 0.004, &[(1.2, 0.0), (1.1, 0.0)], 40, RINGS[1]);
    // La raya de tiro, por delante.
    g.block(Vec3::new(0.0, 0.004, -0.62), Vec3::new(0.62, 0.006, 0.035), RINGS[3]);
    g
}

/// Cara de paja trenzada con sus cinco anillos. El frente queda en z = 0.
fn boss(r: f32) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Thatch).cylinder_z(Vec3::NEG_Z * 0.17, r * 1.07, 0.15, hex(0xe0b765));
    for k in 0..3 {
        g.tex(Tex::Thatch).torus_oriented(Vec3::NEG_Z * (0.06 + 0.1 * k as f32), Quat::from_rotation_x(PI / 2.0), r * 1.07, 0.035, [ROPE, hex(0xc89a4e), ROPE][k]);
    }
    for (k, c) in RINGS.into_iter().enumerate() {
        let (out, z) = (r * (1.0 - 0.2 * k as f32), -0.015 + 0.003 * k as f32);
        g.tex(Tex::Plain).disc_z(Vec3::Z * z, out, darken(c, 0.35)).tex(Tex::Plain).disc_z(Vec3::Z * (z + 0.0015), out - 0.014, c);
    }
    g.tex(Tex::Plain).disc_z(Vec3::NEG_Z * 0.0005, r * 0.035, hex(0x7a4a10));
    // El respaldo, por si gira.
    let mut back = Geo::new();
    back.tex(Tex::Wood).cylinder_z(Vec3::ZERO, r * 0.99, 0.03, WOOD);
    for x in [-0.45, 0.45] {
        back.block(Vec3::new(x * r, 0.0, -0.04), Vec3::new(0.07, r * 0.86, 0.03), DARK);
    }
    g.append(&back, Transform::from_xyz(0.0, 0.0, -0.35));
    g
}

/// Gong de bronce con los mismos anillos pintados.
fn gong(r: f32) -> Geo {
    let mut g = Geo::new();
    let q = Quat::from_rotation_x(PI / 2.0);
    let mut d = Geo::new();
    d.tex(Tex::Metal).lathe(Vec3::ZERO, &[(0.0, -0.09), (r * 0.9, -0.09), (r * 1.07, -0.2), (r * 1.1, -0.17), (r * 1.02, -0.02), (0.0, -0.02)], 48, hex(0xc98a35));
    g.append(&d, Transform::from_rotation(q));
    for (k, c) in RINGS.into_iter().enumerate() {
        let out = r * (1.0 - 0.2 * k as f32);
        g.tex(Tex::Metal).disc_z(Vec3::Z * (-0.015 + 0.003 * k as f32), out, darken(hex(0xc98a35), 0.3)).tex(Tex::Plain).disc_z(Vec3::Z * (-0.0135 + 0.003 * k as f32), out - 0.03, c);
    }
    g
}

/// Caballete de una diana cuyo centro está a `h` del suelo.
fn easel(g: &mut Geo, r: f32, h: f32) {
    let top = Vec3::new(0.0, r * 0.75, -0.42);
    for s in [-1.0, 1.0] {
        g.tex(Tex::Wood).capsule(top + Vec3::X * s * 0.12, Vec3::new(s * r * 0.95, -h, -0.18), 0.07, 0.07, WOOD);
    }
    g.capsule(top, Vec3::new(0.0, -h, -r * 1.25), 0.07, 0.07, DARK);
    g.block(Vec3::new(0.0, -h * 0.72, -0.24), Vec3::new(r * 0.86, 0.05, 0.05), DARK);
}

fn pineapple() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Plain).ellipsoid(Vec3::Y * 0.02, Vec3::new(0.21, 0.28, 0.21), hex(0xf2b01e));
    for row in 0..6 {
        let y = -0.18 + row as f32 * 0.08;
        let r = 0.21 * (1.0 - (y / 0.29).powi(2)).sqrt();
        for k in 0..9 {
            let a = (k as f32 + 0.5 * (row % 2) as f32) / 9.0 * TAU;
            g.ellipsoid_res(Vec3::new(a.cos() * r, y + 0.02, a.sin() * r), Vec3::splat(0.036), hex(0xffd75e), 7, 5);
        }
    }
    for k in 0..11 {
        let (a, up) = (k as f32 * 2.4, 0.2 + 0.018 * k as f32);
        let d = Vec3::new(a.cos(), 0.0, a.sin()) * (0.13 - 0.008 * k as f32);
        g.tex(Tex::Leaf).tube_tapered(&[Vec3::Y * 0.26 + d * 0.3, Vec3::Y * (0.3 + up * 0.5) + d, Vec3::Y * (0.3 + up) + d * 1.7], |t| 0.035 * (1.0 - 0.9 * t), hex(0x3f9d4a));
    }
    g
}

/// Fruta de madera pintada, colgada de una cuerda de `len`.
fn fruit(r: f32, points: u32, len: f32) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Wood);
    match points {
        10 => {
            // Cereza.
            g.ellipsoid(Vec3::ZERO, Vec3::new(r, r * 0.94, r), hex(0xe8283c));
        }
        8 => {
            g.ellipsoid(Vec3::ZERO, Vec3::splat(r), hex(0xff9320));
        }
        _ => {
            // Sandía.
            g.surface(36, 18, true, |u, v| {
                let (a, b) = (-u * TAU, (v - 0.5) * PI);
                Vec3::new(a.cos() * b.cos(), b.sin(), a.sin() * b.cos()) * r
            }, |p, _| if ((p.z.atan2(p.x) * 5.0).sin() + 0.35 * (p.y * 14.0).sin()) > 0.25 { hex(0x2c7d3c) } else { hex(0x7cc954) });
        }
    }
    g.tex(Tex::Wood).cylinder(Vec3::Y * r * 0.86, 0.045, r * 0.3, 0.01, DARK);
    for s in [-1.0f32, 1.0] {
        g.tex(Tex::Leaf).ellipsoid_res(Vec3::new(s * r * 0.4, r * 1.12, 0.03), Vec3::new(r * 0.4, 0.025, r * 0.18), hex(0x4fae3d), 10, 6);
    }
    g.tex(Tex::Thatch).capsule(Vec3::Y * r, Vec3::Y * len, 0.018, 0.018, ROPE);
    g
}

fn balloon(r: f32, points: u32) -> Geo {
    let mut g = Geo::new();
    let c = tint(points);
    g.append(&decor::balloon(c), Transform::from_xyz(0.0, -r * 1.02, 0.0).with_scale(Vec3::splat(r / 1.14)));
    // Franja clara, y una cestita que lo distingue de lejos.
    let mut band = Geo::new();
    band.tex(Tex::Plain).lathe(Vec3::ZERO, &[(r * 0.985, -r * 0.1), (r * 1.012, 0.0), (r * 0.985, r * 0.1)], 32, lighten(c, 0.6));
    g.append(&band, Transform::IDENTITY);
    g.tex(Tex::Thatch);
    for s in [-1.0f32, 1.0] {
        g.capsule(Vec3::new(s * r * 0.3, -r * 0.92, 0.0), Vec3::new(s * r * 0.17, -r * 1.75, 0.0), 0.01, 0.01, ROPE);
    }
    g.lathe(Vec3::Y * -r * 2.05, &[(0.0, 0.0), (r * 0.17, 0.0), (r * 0.23, r * 0.3), (r * 0.18, r * 0.3)], 16, hex(0xc98f4a));
    g
}

/// La diana `m`, con lo que se mueve con ella.
pub fn mark(kit: &mut Kit, m: &Mark) -> Entity {
    let mut g = match m.kind {
        Kind::Board(r) => boss(r),
        Kind::Gong(r) => gong(r),
        Kind::Balloon(r, p) => balloon(r, p),
        Kind::Fruit(r, p) => fruit(r, p, if let Path::Swing(len, ..) = m.path { len } else { 1.0 }),
        Kind::Secret(_) => pineapple(),
    };
    let (r, h) = (m.kind.radius(), m.at.y - FLOOR);
    match (m.kind, m.path) {
        (Kind::Board(_), Path::Still) => easel(&mut g, r, h),
        (Kind::Board(_), Path::Slide(..)) => {
            easel(&mut g, r, h - 0.2);
            for x in [-0.95, 0.95] {
                g.tex(Tex::Wood).cylinder_z(Vec3::new(x * r, -h + 0.17, -0.18), 0.17, 0.05, DARK);
            }
        }
        (Kind::Board(_), Path::Float(..)) => {
            easel(&mut g, r, h);
            for k in 0..7 {
                let z = -1.5 + k as f32 * 0.42;
                g.tex(Tex::Bark).capsule(Vec3::new(-1.5, -h + 0.02, z), Vec3::new(1.5, -h + 0.02, z), 0.2, 0.2, mix(WOOD, DARK, dice(k)));
            }
            for x in [-1.1, 1.1] {
                g.tex(Tex::Thatch).capsule(Vec3::new(x, -h + 0.22, -1.6), Vec3::new(x, -h + 0.22, 1.1), 0.05, 0.05, ROPE);
            }
        }
        (Kind::Board(_) | Kind::Gong(_), Path::Swing(len, ..)) => {
            for s in [-1.0, 1.0] {
                g.tex(Tex::Thatch).capsule(Vec3::new(s * r * 0.72, r * 0.72, -0.17), Vec3::new(s * 0.5, len, -0.17), 0.035, 0.035, ROPE);
            }
        }
        (Kind::Board(_), Path::Pop(up, ..)) => {
            g.tex(Tex::Wood).block(Vec3::new(0.0, -r - up / 2.0, -0.2), Vec3::new(0.12, up / 2.0 + 0.5, 0.06), DARK);
        }
        _ => {}
    }
    kit.toy(g, m.pose(0.0))
}

/// Lo que no se mueve de un puesto: carriles, postes, columnas, muralla. En los ejes del puesto.
fn fixed(s: &Stage, temple: bool) -> Geo {
    let mut g = Geo::new();
    for (k, o) in s.solids.iter().enumerate() {
        match *o {
            // Las columnas del templo y los postes de la pérgola ya están en la sede.
            super::physics::Solid::Post(p, r, h) => {
                let secret = s.marks.iter().find(|m| matches!(m.kind, Kind::Secret(_)) && m.at.xz().distance(p.xz()) < 0.3);
                if secret.is_none() && (temple || r < 0.3) {
                    continue;
                }
                g.append(&decor::column(h, r * 0.95, MARBLE), Transform::from_translation(p));
                climber(&mut g, p, r * 1.05, h * (0.45 + 0.4 * dice(k + s.far as usize)), k * 13 + s.far as usize);
            }
            super::physics::Solid::Block(c, half) => battlements(&mut g, c, half),
        }
    }
    for m in s.marks {
        match m.path {
            Path::Slide(amp, _) => {
                let w = amp + m.kind.radius();
                for z in [0.0, -0.36] {
                    g.tex(Tex::Wood).block(Vec3::new(m.at.x, FLOOR + 0.07, m.at.z + z), Vec3::new(w, 0.07, 0.07), DARK);
                }
                for k in 0..=(w * 1.2) as usize {
                    g.block(Vec3::new(m.at.x - w + k as f32 / (w * 1.2).floor() * 2.0 * w, FLOOR + 0.03, m.at.z - 0.18), Vec3::new(0.1, 0.05, 0.42), WOOD);
                }
            }
            Path::Flip(..) => {
                // Dos montantes y el eje, por detrás de la cara.
                let (r, h) = (m.kind.radius(), m.at.y - FLOOR);
                for x in [-1.0, 1.0] {
                    g.tex(Tex::Wood).block(m.at + Vec3::new(x * (r + 0.24), -h / 2.0 + r * 0.6, -0.17), Vec3::new(0.08, h / 2.0 + r * 0.6, 0.08), WOOD);
                }
                for y in [r + 0.2, -r - 0.2] {
                    g.block(m.at + Vec3::new(0.0, y, -0.17), Vec3::new(r + 0.42, 0.08, 0.09), DARK);
                }
            }
            _ => {}
        }
    }
    // Eje y patas de la noria.
    if let Some(m) = s.marks.first().filter(|m| matches!(m.path, Path::Wheel(..))) {
        for (x, z) in [(-1.0, -0.75), (1.0, -0.75), (-1.0, -1.35), (1.0, -1.35)] {
            g.tex(Tex::Wood).capsule(m.at + Vec3::new(0.0, 0.0, z), Vec3::new(m.at.x + x * 1.9, FLOOR - 0.6, m.at.z + z), 0.14, 0.18, DARK);
        }
        g.cylinder_z(m.at + Vec3::NEG_Z * 0.95, 0.2, 0.6, WOOD);
    }
    g
}

/// Lienzo de muralla con almenas.
fn battlements(g: &mut Geo, c: Vec3, half: Vec3) {
    g.tex(Tex::Masonry).block(c - Vec3::Y * 0.1, half - Vec3::Y * 0.1, SAND);
    let n = (half.x / 0.75) as usize;
    for k in 0..=n {
        let x = c.x - half.x + 0.35 + k as f32 / n as f32 * (half.x * 2.0 - 0.7);
        g.stone(Vec3::new(x, c.y + half.y - 0.1, c.z), Quat::IDENTITY, Vec3::new(0.36, 0.22, half.z), 0.05, MARBLE);
    }
    for s in [-1.0, 1.0] {
        let p = Vec3::new(c.x + s * (half.x + 0.7), FLOOR, c.z);
        g.tex(Tex::Masonry).lathe(p, &[(1.15, 0.0), (1.02, 0.3), (0.98, 3.1), (1.2, 3.35), (1.2, 3.8), (0.95, 3.8), (0.95, 3.5), (0.0, 3.5)], 24, SAND);
        climber(g, p, 1.04, 2.6, 77 + (s > 0.0) as usize * 40);
    }
}

/// Pieza de un puesto: solo está mientras se tira en él, para que no tape a los demás.
#[derive(Component)]
pub struct Local(pub usize);

pub fn change(breeze: Option<Res<Breeze>>, mut q: Query<(&Local, &mut Visibility)>) {
    let Some(b) = breeze else { return };
    for (k, mut v) in &mut q {
        v.set_if_neq(if k.0 == b.stage { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Ruedas que giran con las dianas: puesto y vuelta.
#[derive(Component)]
pub struct Mill(pub usize);

/// Un puesto entero en su sitio, listo para la partida. Devuelve las dianas.
pub fn stage(kit: &mut Kit, k: usize, s: &Stage, kids: &mut Vec<Entity>) -> Vec<Entity> {
    let frame = s.frame();
    let temple = s.solids.iter().any(|o| matches!(o, super::physics::Solid::Post(_, r, h) if *r == 0.6 && *h > 6.0));
    let mut own = vec![kit.toy(dais(), frame)];
    // En algún puesto no hay nada más que las dianas.
    if s.solids.iter().any(|_| !temple) || s.marks.iter().any(|m| matches!(m.path, Path::Slide(..) | Path::Flip(..) | Path::Wheel(..))) {
        own.push(kit.toy(fixed(s, temple), frame));
    }
    if let Some((m, Path::Wheel(r, ..))) = s.marks.first().map(|m| (m, m.path)) {
        let e = kit.toy(mill(r), frame * Transform::from_translation(m.at));
        kit.commands.entity(e).insert(Mill(k));
        own.push(e);
    }
    own.extend(sock(kit, k, frame.transform_point(s.beside(0.7, s.far.min(24.0) * 0.78)), 1.0));
    if s.far > 26.0 {
        own.extend(sock(kit, k, frame.transform_point(s.beside(-0.72, s.far * 0.86)), 1.5));
    }
    let marks: Vec<Entity> = s.marks.iter().map(|m| mark(kit, m)).collect();
    // Los globos adornan el cielo toda la partida.
    if !matches!(s.marks[0].kind, Kind::Balloon(..)) {
        own.extend(&marks);
    } else {
        kids.extend(&marks);
    }
    for e in &own {
        kit.commands.entity(*e).insert(Local(k));
    }
    kids.extend(own);
    marks
}

/// Rueda de madera con cangilones, detrás de las dianas.
fn mill(r: f32) -> Geo {
    let mut g = Geo::new();
    for z in [-0.55, -1.1] {
        for rr in [r * 0.62, r * 1.02] {
            g.tex(Tex::Wood).torus_oriented(Vec3::Z * z, Quat::from_rotation_x(PI / 2.0), rr, 0.075, WOOD);
        }
        for k in 0..8 {
            let d = Vec2::from_angle(k as f32 / 8.0 * TAU + PI / 2.0).extend(0.0);
            g.capsule(d * 0.1 + Vec3::Z * z, d * r * 1.12 + Vec3::Z * z, 0.06, 0.05, if k % 2 == 0 { DARK } else { WOOD });
        }
    }
    for k in 0..16 {
        let q = Quat::from_rotation_z(k as f32 / 16.0 * TAU);
        g.tex(Tex::Wood).block_q(q * Vec3::new(0.0, r * 1.06, 0.0) + Vec3::NEG_Z * 0.82, q, Vec3::new(0.24, 0.05, 0.3), mix(WOOD, ROPE, 0.4));
    }
    g
}

// ---------------------------------------------------------------- El viento

/// Manga de viento de un puesto: se tumba y gira con el aire de la flecha.
#[derive(Component)]
pub struct Sock(pub usize);

/// Pétalo que arrastra el viento.
#[derive(Component)]
pub struct Petal(pub usize);

/// Viento que hace ahora, en los ejes de la sede, y dónde se está tirando.
#[derive(Resource, Default)]
pub struct Breeze {
    pub want: Vec3,
    pub now: Vec3,
    pub stage: usize,
    /// Punto alrededor del que vuelan los pétalos.
    pub home: Vec3,
}

/// Poste con su manga a rayas, a un lado de la diana.
fn sock(kit: &mut Kit, k: usize, at: Vec3, size: f32) -> [Entity; 2] {
    let mut g = Geo::new();
    g.tex(Tex::Wood).capsule(Vec3::NEG_Y * 0.3, Vec3::Y * 3.3, 0.05, 0.04, hex(0xf6f1e6));
    g.tex(Tex::Plain).ball(Vec3::Y * 3.36, 0.08, RINGS[4]);
    let pole = kit.toy(g, Transform::from_translation(at).with_scale(Vec3::splat(size)));
    let mesh = kit.cached("manga de viento", || {
        let mut g = Geo::new();
        for i in 0..6 {
            let (a, b) = (i as f32 / 6.0, (i + 1) as f32 / 6.0);
            let r = |u: f32| 0.24 - 0.11 * u;
            let c = if i % 2 == 0 { hex(0xff6a3c) } else { hex(0xfff4e2) };
            let mut cone = Geo::new();
            cone.tex(Tex::Cloth).lathe(Vec3::ZERO, &[(r(a), a * 1.7), (r(b), b * 1.7)], 18, c).lathe(Vec3::ZERO, &[(r(b) - 0.005, b * 1.7), (r(a) - 0.005, a * 1.7)], 18, darken(c, 0.2));
            g.append(&cone, Transform::from_rotation(Quat::from_rotation_z(-PI / 2.0)));
        }
        g
    });
    let m = kit.mats.toy.clone();
    let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation(at + Vec3::Y * 3.12 * size).with_scale(Vec3::splat(size)), Sock(k))).id();
    [pole, e]
}

pub fn petals(kit: &mut Kit) -> Vec<Entity> {
    let mut mesh = |k: usize| kit.cached_kind("pétalo", k, || {
        let mut g = Geo::new();
        let c = [hex(0xff8fb4), hex(0xffd0dd), hex(0x8ccf5a)][k];
        g.tex(Tex::Plain).ellipsoid_res(Vec3::ZERO, Vec3::new(0.085, 0.012, 0.055), c, 8, 5);
        g
    });
    let meshes = [mesh(0), mesh(1), mesh(2)];
    let m = kit.mats.toy.clone();
    (0..46).map(|k| kit.commands.spawn((Mesh3d(meshes[k % 3].clone()), MeshMaterial3d(m.clone()), Transform::from_xyz(18.0 * dice(k), 6.4 * dice(k + 60), 18.0 * dice(k + 120)), Petal(k), NotShadowCaster)).id()).collect()
}

/// Mueve mangas y pétalos. Lo demás de la partida puede estar quieto; el aire, no.
pub fn blow(time: Res<Time>, breeze: Option<ResMut<Breeze>>, mut socks: Query<(&Sock, &mut Transform), Without<Petal>>, mut petals: Query<(&Petal, &mut Transform), Without<Sock>>) {
    let (Some(mut b), dt) = (breeze, time.delta_secs().min(0.1)) else { return };
    let t = time.elapsed_secs_wrapped();
    let want = b.want;
    b.now = b.now.lerp(want, 1.0 - (-2.6 * dt).exp());
    let v = b.now.length();
    let yaw = if v > 0.05 { (-b.now.z).atan2(b.now.x) } else { 0.0 };
    for (s, mut p) in &mut socks {
        // Las de los otros puestos se mueven menos: así se mira la que cuenta.
        let gust = v * (1.0 + 0.10 * (t * 2.3 + s.0 as f32).sin());
        let droop = 1.38 * (1.0 - (gust / 5.5).min(1.0)).powf(1.3) + 0.05 * (t * 6.0 + s.0 as f32).sin();
        p.rotation = Quat::from_rotation_y(yaw + 0.10 * (t * 1.7 + s.0 as f32 * 2.0).sin()) * Quat::from_rotation_z(-droop);
    }
    for (k, mut p) in &mut petals {
        let k = k.0;
        let half = Vec3::new(9.0, 3.2, 9.0);
        let mut d = p.translation - b.home;
        d += (b.now * 0.75 + Vec3::new(0.5 * (t * 1.3 + k as f32).sin(), -0.42 + 0.3 * (t * 2.1 + k as f32 * 1.7).sin(), 0.4 * (t * 1.1 + k as f32 * 0.6).cos())) * dt;
        // El que sale por un lado entra por el otro.
        d = (d + half).rem_euclid(half * 2.0) - half;
        p.translation = b.home + d;
        p.rotation = Quat::from_euler(EulerRot::XYZ, t * 1.9 + k as f32, t * 1.1 + k as f32 * 2.0, 0.4);
    }
}

// ---------------------------------------------------------------- La sede

/// El patio del principio: losas en rueda, bancos y macetones.
fn court() -> Geo {
    let mut g = Geo::new();
    let y = 0.0;
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(7.7, GROUND - 0.4), (7.7, y - 0.03), (7.62, y), (6.9, y)], 64, MARBLE);
    for (k, (a, b, c)) in [(6.9, 5.0, hex(0xe8cfa2)), (5.0, 4.6, RINGS[1]), (4.6, 2.6, hex(0xf1dfbd)), (2.6, 2.3, RINGS[3]), (2.3, 0.0, hex(0xe8cfa2))].into_iter().enumerate() {
        g.tex(if k % 2 == 0 { Tex::Cobble } else { Tex::Tiles }).lathe(Vec3::ZERO, &[(a, y), (b, y)], 64, c);
    }
    // Macetones con flores en el borde.
    for k in 0..10 {
        let a = (k as f32 + 0.5) / 10.0 * TAU;
        // Por delante, libre.
        if (a.sin() + 1.0).abs() < 0.25 {
            continue;
        }
        let p = Vec3::new(a.cos() * 7.1, y, a.sin() * 7.1);
        g.tex(Tex::Masonry).lathe(p, &[(0.26, 0.0), (0.4, 0.42), (0.46, 0.5), (0.4, 0.54), (0.0, 0.5)], 18, hex(0xd98a5c));
        g.append(&props::bush(hex(0x57a63f), k as f32), Transform::from_translation(p + Vec3::Y * 0.42).with_scale(Vec3::splat(1.35)));
        for i in 0..3 {
            let c = [hex(0xff6f9c), hex(0xffc531), hex(0xffffff), hex(0xb58cff)][(k + i) % 4];
            g.append(&props::flowers(c, (k * 3 + i) as f32), Transform::from_translation(p + Vec3::new((i as f32 - 1.0) * 0.2, 0.75, 0.12)).with_scale(Vec3::splat(1.7)));
        }
    }
    g
}

fn pond_rim(a: f32, k: f32) -> Vec2 {
    let (c, r) = POND;
    c + Vec2::new(a.cos() * r.x, a.sin() * r.y) * k
}

/// Orilla de piedras, juncos y nenúfares.
fn pond() -> Geo {
    let mut g = Geo::new();
    for k in 0..64 {
        let a = k as f32 / 64.0 * TAU;
        let p = pond_rim(a, 1.02 + 0.02 * dice(k));
        let s = 0.42 + 0.2 * dice(k + 9);
        g.tex(Tex::Rock).stone(Vec3::new(p.x, GROUND + 0.02, p.y), Quat::from_rotation_y(-a + dice(k + 3)), Vec3::new(s * 0.8, 0.17 + 0.1 * dice(k + 21), s), 0.12, mix(MARBLE, hex(0xb8a88c), dice(k + 33)));
        if k % 3 == 0 && !(38..58).contains(&k) {
            let p = pond_rim(a, 1.09);
            g.append(&decor::tuft(hex(0x5aa845), k), Transform::from_xyz(p.x, GROUND, p.y).with_scale(Vec3::splat(1.6)));
        }
        // Juncos en las esquinas, donde no tapan.
        if matches!(k, 55..=60 | 26..=32) {
            for i in 0..4 {
                let p = pond_rim(a + 0.03 * i as f32, 0.9 + 0.03 * i as f32);
                let h = 1.0 + 0.7 * dice(k * 5 + i);
                let foot = Vec3::new(p.x, GROUND - 0.2, p.y);
                let top = foot + Vec3::new(0.15 * (dice(k + i) - 0.5), h, 0.1);
                g.tex(Tex::Leaf).capsule(foot, top, 0.022, 0.014, hex(0x6fae4a));
                g.tex(Tex::Bark).capsule(top, top + Vec3::Y * 0.26, 0.05, 0.045, hex(0x7a4a28));
            }
        }
    }
    for k in 0..26 {
        let (a, r) = (dice(k) * TAU, 0.35 + 0.52 * dice(k + 200));
        let p = pond_rim(a, r);
        let s = 0.3 + 0.28 * dice(k + 60);
        let at = Vec3::new(p.x, GROUND + 0.075 + 0.002 * k as f32, p.y);
        g.tex(Tex::Leaf).lathe(at, &[(s, 0.02), (s * 0.94, 0.0), (0.0, 0.005)], 18, mix(hex(0x3f9850), hex(0x79c257), dice(k + 4)));
        if k % 3 == 0 {
            for i in 0..8 {
                let q = Quat::from_rotation_y(i as f32 / 8.0 * TAU);
                g.tex(Tex::Plain).ellipsoid_res(at + q * Vec3::new(0.09, 0.09, 0.0), Vec3::new(0.05, 0.1, 0.05), if k % 2 == 0 { hex(0xff9ec2) } else { hex(0xfff4fa) }, 7, 5);
            }
            g.ball(at + Vec3::Y * 0.08, 0.055, hex(0xffc93a));
        }
    }
    g
}

/// Pérgola de madera con parras: de ella cuelga la fruta. En los ejes de su puesto.
fn pergola() -> Geo {
    let mut g = Geo::new();
    let (z, top) = (-18.0, 4.2);
    for x in [-3.9, 3.9] {
        for dz in [0.0, -2.6] {
            g.tex(Tex::Masonry).stone(Vec3::new(x, FLOOR + 0.2, z + dz), Quat::IDENTITY, Vec3::new(0.36, 0.3, 0.36), 0.06, MARBLE);
            g.tex(Tex::Wood).block(Vec3::new(x, top / 2.0, z + dz), Vec3::new(0.15, top / 2.0, 0.15), WOOD);
            climber(&mut g, Vec3::new(x, FLOOR, z + dz), 0.24, 4.0, (x * 10.0 + dz * 3.0 + 90.0) as usize);
        }
        g.tex(Tex::Wood).block(Vec3::new(x, top + 0.08, z - 1.3), Vec3::new(0.12, 0.13, 1.8), DARK);
    }
    for dz in [0.0, -2.6] {
        g.tex(Tex::Wood).block(Vec3::new(0.0, top + 0.02, z + dz), Vec3::new(4.5, 0.13, 0.12), DARK);
    }
    for k in 0..13 {
        g.block(Vec3::new(-4.2 + k as f32 * 0.7, top + 0.24, z - 1.3), Vec3::new(0.06, 0.09, 1.95), WOOD);
    }
    for k in 0..4 {
        let pts: Vec<Vec3> = (0..10).map(|i| {
            let u = i as f32 / 9.0;
            Vec3::new(-4.3 + 8.6 * u, top + 0.36 + 0.1 * (u * 9.0 + k as f32).sin(), z + 0.2 - k as f32 * 0.85 + 0.2 * (u * 7.0 + k as f32 * 2.0).sin())
        }).collect();
        vine(&mut g, &pts, 0.04, 300 + k * 70);
    }
    // Racimos.
    for k in 0..6 {
        let c = Vec3::new(-3.4 + k as f32 * 1.36, top - 0.12, z - 1.4 - 0.6 * dice(k));
        for i in 0..14 {
            let y = i as f32 / 14.0;
            let r = 0.12 * (1.0 - y);
            let a = i as f32 * 2.4;
            g.tex(Tex::Plain).ellipsoid_res(c + Vec3::new(a.cos() * r, -y * 0.42, a.sin() * r), Vec3::splat(0.055), hex(0x7b4bb8), 8, 6);
        }
    }
    g
}

/// Sitio del templo, en los ejes de la sede.
const TEMPLE: f32 = -84.0;

/// Portada del templo: escalinata, columnas y un arco abierto por el que se ve el volcán.
fn temple() -> Geo {
    let mut g = Geo::new();
    let floor = GROUND + 0.02;
    for k in 0..3 {
        let grow = 0.9 - 0.45 * k as f32;
        g.tex(Tex::Masonry).block(Vec3::new(0.0, floor - 0.32 + 0.1 * k as f32, TEMPLE - 2.4), Vec3::new(12.6 + grow, 0.36, 5.4 + grow), mix(MARBLE, SAND, 0.3 * k as f32));
    }
    let base = floor + 0.24;
    for k in 0..12 {
        g.tex(Tex::Tiles).block(Vec3::new(-11.4 + k as f32 * 2.07, base - 0.01, TEMPLE - 2.4), Vec3::new(1.0, 0.03, 5.2), if k % 2 == 0 { hex(0xead6b0) } else { hex(0xf4e7cd) });
    }
    // Delante, cuatro a cada lado del vano; las de fuera, rotas.
    for s in [-1.0, 1.0] {
        for (k, (x, h)) in [(4.6, 6.4), (7.6, 6.4), (10.6, if s > 0.0 { 3.1 } else { 6.4 })].into_iter().enumerate() {
            let p = Vec3::new(s * x, GROUND, TEMPLE);
            g.append(&decor::column(h, 0.6, MARBLE), Transform::from_translation(p));
            climber(&mut g, p, 0.64, h * (0.4 + 0.45 * dice(k + (s > 0.0) as usize * 7)), 500 + k * 31 + (s > 0.0) as usize * 11);
            let back = [4.2, 6.4, 2.4][(k + (s > 0.0) as usize) % 3];
            let p = Vec3::new(s * x, GROUND, TEMPLE - 5.6);
            g.append(&decor::column(back, 0.55, darken(MARBLE, 0.05)), Transform::from_translation(p));
        }
        let to = if s > 0.0 { 8.4 } else { 11.4 };
        let mid = (3.75 + to) / 2.0;
        g.tex(Tex::Masonry).block(Vec3::new(s * mid, 6.62, TEMPLE), Vec3::new((to - 3.75) / 2.0, 0.34, 0.8), MARBLE);
        g.block(Vec3::new(s * mid, 7.08, TEMPLE), Vec3::new((to - 3.75) / 2.0 + 0.16, 0.13, 0.98), SAND);
        // Friso de azulejos.
        for k in 0..((to - 3.9) / 0.62) as usize {
            g.tex(Tex::Tiles).block(Vec3::new(s * (4.2 + k as f32 * 0.62), 6.62, TEMPLE + 0.8), Vec3::new(0.2, 0.2, 0.03), [RINGS[1], RINGS[3], RINGS[4]][k % 3]);
        }
    }
    // Arco de dovelas.
    let n = 15;
    for k in 0..n {
        let a = PI * (k as f32 + 0.5) / n as f32;
        let c = Vec3::new(a.cos() * 4.05, 6.95 + a.sin() * 2.1, TEMPLE);
        let q = Quat::from_rotation_z((a.sin() * 2.1 * 1.4).atan2(a.cos() * 4.05) - PI / 2.0);
        let key = k == n / 2;
        g.tex(Tex::Masonry).stone(c, q, Vec3::new(0.46, if key { 0.56 } else { 0.42 }, 0.78), 0.05, if key { RINGS[4] } else { mix(MARBLE, SAND, dice(k)) });
    }
    // Viga de la que cuelga el péndulo.
    g.tex(Tex::Wood).block(Vec3::new(0.0, 7.12, TEMPLE + 1.0), Vec3::new(4.6, 0.16, 0.16), DARK);
    for s in [-1.0, 1.0] {
        g.block(Vec3::new(s * 4.5, 7.12, TEMPLE + 0.6), Vec3::new(0.16, 0.16, 0.6), DARK);
    }
    // Guirnaldas de enredadera entre columnas y sobre el arco.
    for (k, (a, b, sag)) in [(-10.6, -7.6, 0.9), (-7.6, -4.6, 0.7), (4.6, 7.6, 0.8)].into_iter().enumerate() {
        let pts: Vec<Vec3> = (0..9).map(|i| {
            let u = i as f32 / 8.0;
            Vec3::new(a + (b - a) * u, 6.2 - sag * 4.0 * u * (1.0 - u), TEMPLE + 0.62)
        }).collect();
        vine(&mut g, &pts, 0.04, 700 + k * 50);
    }
    let pts: Vec<Vec3> = (0..14).map(|i| {
        let a = PI * (0.1 + 0.55 * i as f32 / 13.0);
        Vec3::new(a.cos() * 4.5, 7.05 + a.sin() * 2.55, TEMPLE + 0.5)
    }).collect();
    vine(&mut g, &pts, 0.05, 910);
    // Restos por el suelo.
    for (k, (x, z, yaw)) in [(12.6, 2.8, 0.7), (13.6, 1.2, 2.0), (-13.2, 2.2, -0.6)].into_iter().enumerate() {
        drum(&mut g, Vec3::new(x, GROUND, TEMPLE + z), yaw, 0.55, 0.7 + 0.2 * k as f32);
    }
    for s in [-1.0, 1.0] {
        brazier(&mut g, Vec3::new(s * 6.1, GROUND + 0.2, TEMPLE + 1.9), 1.3);
    }
    g
}

/// Camino de losas del patio al templo, rodeando el estanque.
fn walk() -> Geo {
    let mut g = Geo::new();
    let path = [Vec2::new(0.0, -7.8), Vec2::new(-1.0, -17.0), Vec2::new(-7.0, -24.0), Vec2::new(-10.6, -33.0), Vec2::new(-8.5, -43.0), Vec2::new(-2.0, -51.0), Vec2::new(0.0, -60.0), Vec2::new(0.0, -77.4)];
    let mut k = 0;
    for w in path.windows(2) {
        let (d, q) = (w[1] - w[0], w[0].distance(w[1]));
        for i in 0..(q / 1.05) as usize {
            let p = w[0] + d * (i as f32 / (q / 1.05));
            for side in [-0.62f32, 0.62] {
                k += 1;
                let across = d.normalize().perp() * (side + 0.12 * (dice(k) - 0.5));
                let p = p + across;
                g.tex(Tex::Masonry).stone(Vec3::new(p.x, GROUND + 0.005, p.y), Quat::from_rotation_y(-d.to_angle() + 0.25 * (dice(k + 5) - 0.5)), Vec3::new(0.42 + 0.08 * dice(k + 8), 0.06, 0.5), 0.03, mix(SAND, MARBLE, dice(k + 70)));
            }
        }
    }
    g
}

/// Gradas de piedra con su gente, a los lados.
fn stands(kit: &mut Kit, kids: &mut Vec<Entity>) {
    for (k, (x, z, yaw, w, rows)) in [(-13.4, -8.0, 62.0, 9.0, 4), (13.4, -8.0, -62.0, 9.0, 4), (14.2, -70.0, -78.0, 8.0, 3), (-14.2, -70.0, 78.0, 8.0, 3)].into_iter().enumerate() {
        let (x, z, yaw): (f32, f32, f32) = (x, z, yaw);
        let at = Transform::from_xyz(x, GROUND, z).with_rotation(Quat::from_rotation_y(yaw.to_radians()));
        kids.push(crate::play::crowd::stand(kit, at * Transform::from_xyz(0.0, 0.42, 0.0), w, rows));
        for i in 0..3 {
            let p = at.transform_point(Vec3::new((i as f32 - 1.0) * (w / 2.0 + 0.1), 1.5 + if i == 1 { rows as f32 * 0.44 } else { 0.0 }, if i == 1 { -0.92 * rows as f32 + 0.3 } else { 0.35 }));
            kids.push(decor::pennant(kit, k * 3 + i, p));
        }
    }
}

/// Todo lo fijo de la sede: se ve también desde el aire.
pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    kids.push(kit.toy(court(), Transform::IDENTITY));
    kids.push(kit.toy(walk(), Transform::IDENTITY));
    kids.push(kit.toy(pond(), Transform::IDENTITY));
    kids.push(kit.toy(temple(), Transform::IDENTITY));
    kids.push(kit.toy(pergola(), COURSES[1][2].frame()));
    // Agua del estanque: poco profunda en la orilla.
    let mut g = Geo::new();
    let (c, r) = POND;
    g.tex(Tex::Water).surface(48, 14, true, |u, v| {
        let (a, k) = (-u * TAU, (1.0 - v).max(1e-3) * 1.03);
        Vec3::new(c.x + a.cos() * r.x * k, GROUND + 0.06, c.y + a.sin() * r.y * k)
    }, |_, _| Color::WHITE);
    g.weigh(move |p, _| Vec4::new((1.15 - ((p.xz() - c) / r).length()).clamp(0.14, 0.7), 0.0, 0.0, 1.0));
    let sea = kit.mats.sea.clone();
    let e = kit.geo(g, &sea, Transform::IDENTITY);
    kit.commands.entity(e).insert(NotShadowCaster);
    kids.push(e);
    stands(kit, kids);
    // Banderolas en la entrada y junto al templo.
    for (k, (x, z)) in [(-8.6f32, -3.0f32), (8.6, -3.0), (-10.4, -73.0), (10.4, -73.0)].into_iter().enumerate() {
        let e = kit.toy(decor::flag(RINGS[[1, 3, 4, 3][k]], 4.6), Transform::from_xyz(x, GROUND, z));
        let base = if x < 0.0 { Quat::IDENTITY } else { Quat::from_rotation_y(0.35) };
        kit.commands.entity(e).insert(Sway { base, axis: Vec3::Y, amp: 0.22, speed: 1.6, phase: k as f32 });
        kids.push(e);
    }
    let mut g = Geo::new();
    for (k, (x, z, h)) in [(-12.2f32, -27.0f32, 2.2f32), (12.8, -44.0, 3.4), (-12.6, -60.0, 1.6), (13.0, -26.0, 1.4)].into_iter().enumerate() {
        let p = Vec3::new(x, GROUND, z);
        g.tex(Tex::Masonry).append(&decor::column(h + 0.8, 0.5, MARBLE), Transform::from_translation(p));
        climber(&mut g, p, 0.54, h, 40 + k * 23);
        drum(&mut g, p + Vec3::new(1.5 * x.signum(), 0.0, 1.0), k as f32, 0.48, 0.8);
    }
    for k in 0..34 {
        // Matas y flores en los bordes del campo.
        let s = if k % 2 == 0 { -1.0 } else { 1.0 };
        let (x, z) = (s * (13.6 + 2.4 * dice(k + 11)), 6.0 - 90.0 * dice(k + 90));
        let at = Transform::from_xyz(x, GROUND, z).with_scale(Vec3::splat(1.6 + dice(k)));
        if k % 3 == 0 {
            g.append(&props::bush(hex(0x58a544), k as f32), at);
        } else {
            g.append(&props::flowers([hex(0xff7da6), hex(0xffd23f), hex(0xc79bff), hex(0xffffff)][k % 4], k as f32), at);
        }
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
}

/// Si algo en ese sitio se pondría entre quien tira y las dianas.
fn blocks(s: &Stage, at: Vec3) -> bool {
    let p = s.frame().compute_affine().inverse().transform_point3(at);
    p.z < 0.0 && p.z > -s.far - 1.5 && p.x.abs() < s.half * 0.95 * (-p.z / s.far).max(0.2) + 0.5
}

/// Fuego del templo, del patio y del último puesto, donde no estorbe: solo durante la partida.
pub fn fires(kit: &mut Kit, stages: &[Stage; STAGES], kids: &mut Vec<Entity>) {
    for s in [-1.0, 1.0] {
        fx::flame(kit, Vec3::new(s * 6.1, GROUND + 1.5, TEMPLE + 1.9), 2.1, 900_000.0, kids);
    }
    let first = kids.len();
    let torch = |kit: &mut Kit, kids: &mut Vec<Entity>, p: Vec3| {
        kids.push(kit.toy(props::torch(), Transform::from_translation(p).with_scale(Vec3::splat(1.5))));
        fx::flame(kit, p + Vec3::Y * 1.55, 1.35, 260_000.0, kids);
    };
    // La del último puesto se enciende con él.
    torch(kit, kids, stages[STAGES - 1].frame().transform_point(Vec3::new(-2.7, GROUND, -1.3)));
    for e in &kids[first..] {
        kit.commands.entity(*e).insert(Local(STAGES - 1));
    }
    for (x, z) in [(-9.2, TEMPLE + 3.4), (9.2, TEMPLE + 3.4), (-5.6, -2.4), (5.6, -2.4)] {
        let p = Vec3::new(x, GROUND, z);
        if !stages.iter().any(|s| blocks(s, p)) {
            torch(kit, kids, p);
        }
    }
}

/// Foto de la tarjeta: la arquera a punto de soltar, la diana con tres flechas y las ruinas detrás.
pub fn poster(kit: &mut Kit, kids: &mut Vec<Entity>) -> crate::booth::View {
    use crate::avatar::{Action, Anim, AvatarAnim, AvatarSpec};
    use crate::gear;
    let mut g = Geo::new();
    g.tex(Tex::Grass).disc(Vec3::NEG_Y * 0.02, 16.0, hex(0x8fce62));
    g.tex(Tex::Cobble).lathe(Vec3::ZERO, &[(3.6, -0.01), (3.55, 0.03), (0.0, 0.03)], 48, hex(0xf0d9b0));
    for (k, (x, z, h)) in [(-4.4f32, -3.4f32, 5.2f32), (-1.5, -4.4, 5.2), (1.5, -4.4, 5.2), (4.6, -3.2, 2.4)].into_iter().enumerate() {
        let p = Vec3::new(x, 0.0, z);
        g.append(&decor::column(h, 0.5, MARBLE), Transform::from_translation(p));
        climber(&mut g, p, 0.54, h * 0.75, 20 + k * 31);
    }
    g.tex(Tex::Masonry).block(Vec3::new(-1.5, 5.4, -4.1), Vec3::new(3.9, 0.28, 0.62), SAND);
    for (k, x) in [-3.4f32, -2.6, 2.9, 3.7, 0.4].into_iter().enumerate() {
        let at = Transform::from_xyz(x, 0.0, 1.5 - 0.5 * k as f32 * (k % 2) as f32).with_scale(Vec3::splat(2.0));
        g.append(&props::flowers([hex(0xff7da6), hex(0xffd23f), hex(0xffffff)][k % 3], k as f32), at);
    }
    // El volcán y las lomas, a lo lejos.
    decor::hills(&mut g, Tex::Grass, -3.6, -26.0, hex(0xa9cf9a));
    g.tex(Tex::Plain).lathe(Vec3::new(-0.8, -1.0, -46.0), &[(19.0, 0.0), (11.0, 3.0), (6.0, 6.4), (3.2, 9.4), (1.9, 11.2), (1.5, 11.3), (1.0, 10.7)], 40, hex(0xdf9d88));
    kids.push(kit.toy(g, Transform::IDENTITY));
    let face = Transform::from_xyz(1.75, 1.42, -0.5).with_rotation(Quat::from_rotation_y(-0.62));
    let mut t = boss(1.12);
    easel(&mut t, 1.12, 1.42);
    kids.push(kit.toy(t, face));
    let look = gear::Look::plain(hex(0xff5f45));
    for p in [Vec2::new(0.06, 0.05), Vec2::new(-0.12, -0.06), Vec2::new(0.35, 0.28)] {
        let q = face.rotation * Quat::from_rotation_arc(Vec3::Y, Vec3::new(0.05, -0.08, -1.0).normalize());
        let tip = face.transform_point(p.extend(-0.1));
        kids.push(gear::spawn(kit, gear::Piece::Arrow, look, Transform::from_translation(tip - q * Vec3::Y * gear::ARROW * 1.9).with_rotation(q).with_scale(Vec3::splat(1.9))));
    }
    let e = kit.avatar_playing(&AvatarSpec::guest("arco", "Nadia Flecha", 9), Transform::from_xyz(-1.6, 0.03, 1.05).with_rotation(Quat::from_rotation_y(1.15)), Anim::BowReady, 0.3);
    let mut anim = AvatarAnim::new(Anim::BowReady, 0.3);
    anim.eyes = Some(true);
    anim.wind(Action::Loose, 1.0);
    kit.commands.entity(e).insert(anim);
    gear::hold(kit, e, gear::LEFT, gear::Piece::Bow, look);
    gear::suit_up(kit, e, crate::catalog::Sport::Archery, look);
    kids.push(e);
    (Vec3::new(-0.2, 1.75, 6.6), Vec3::new(0.0, 1.35, 0.0), 0.56, hex(0xffc9a0))
}
