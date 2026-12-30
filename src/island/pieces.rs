//! Modelos de los rincones con nombre. Medidas en metros, con la base en y = 0.

use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::build::{CLAY, chunk, IRON, LIME, STONE, TIMBER, WARM, hull, kiosk, quad};
use super::life::{Leap, plume};
use super::relief::height;
use crate::decor::{self, dice, put, xyz};
use crate::geo::*;
use crate::kit::Kit;
use crate::play::movers::{Flicker, Spin, Sway};
use crate::props;
use crate::state::PLAYER_COLORS;
use crate::textures::Tex;

const SEAFOAM: Color = hex(0x3f9aa8);
const CORAL: Color = hex(0xff7f66);
const SUN: Color = hex(0xffd23f);
const LEAF: Color = hex(0x5aa845);
const COAL: Color = hex(0x2f2b36);

// ---------------------------------------------------------------- Ayudas

fn v(p: [f32; 3]) -> Vec3 {
    p.into()
}

fn cube(g: &mut Geo, t: Tex, at: [f32; 3], half: [f32; 3], c: Color) {
    chunk(g.tex(t), v(at), Quat::IDENTITY, v(half), c);
}

fn tilted(g: &mut Geo, t: Tex, at: [f32; 3], q: Quat, half: [f32; 3], c: Color) {
    chunk(g.tex(t), v(at), q, v(half), c);
}

fn ball(g: &mut Geo, t: Tex, at: [f32; 3], r: [f32; 3], c: Color) {
    let size = v(r).max_element();
    let (nu, nv) = if size < 0.2 { (6, 4) } else if size < 0.5 { (8, 6) } else { (12, 8) };
    g.tex(t).ellipsoid_res(v(at), v(r), c, nu, nv);
}

fn big(g: &mut Geo, t: Tex, at: [f32; 3], r: [f32; 3], c: Color) {
    g.tex(t).ellipsoid_res(v(at), v(r), c, 20, 12);
}

/// Palo entre dos puntos.
fn pole(g: &mut Geo, t: Tex, a: [f32; 3], b: [f32; 3], r: f32, c: Color) {
    let (a, b) = (v(a), v(b));
    let q = Quat::from_rotation_arc(Vec3::Y, (b - a).normalize());
    let mut p = Geo::new();
    p.tex(t).lathe(Vec3::ZERO, &[(0.0, 0.0), (r, 0.0), (r, a.distance(b)), (0.0, a.distance(b))], 8, c);
    g.append(&p, Transform::from_translation(a).with_rotation(q));
}

/// Tubo fino de seis caras, con las puntas cerradas en pico: patas, cuellos y cuerdas.
fn cord(g: &mut Geo, t: Tex, pts: &[[f32; 3]], r0: f32, r1: f32, c: Color) {
    let pts: Vec<Vec3> = pts.iter().map(|p| v(*p)).collect();
    let n = pts.len() - 1;
    g.tex(t).surface(6, n + 2, true, |u, w| {
        let k = (w * (n + 2) as f32).round() as usize;
        let i = k.saturating_sub(1).min(n);
        let dir = (pts[(i + 1).min(n)] - pts[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        let side = dir.any_orthonormal_vector();
        let (a, tip) = (u * TAU, k == 0 || k == n + 2);
        pts[i] + (side * a.cos() + side.cross(dir) * a.sin()) * if tip { 0.0 } else { r0 + (r1 - r0) * i as f32 / n as f32 }
    }, |_, _| c);
}

/// Rodillo tumbado a lo largo de X.
fn roller(g: &mut Geo, t: Tex, at: [f32; 3], r: f32, half: f32, c: Color) {
    pole(g, t, [at[0] - half, at[1], at[2]], [at[0] + half, at[1], at[2]], r, c);
}

/// Corro de `n` cosas a `r` del centro: ángulo y punto de cada una.
fn around(n: usize, r: f32) -> impl Iterator<Item = (usize, f32, Vec3)> {
    (0..n).map(move |k| { let a = k as f32 / n as f32 * TAU; (k, a, Vec3::new(a.cos() * r, 0.0, a.sin() * r)) })
}

/// Ojos de dibujo mirando a +Z.
fn eyes(g: &mut Geo, at: [f32; 3], gap: f32, r: f32) {
    for s in [-1.0, 1.0] {
        ball(g, Tex::Plain, [at[0] + s * gap, at[1], at[2]], [r, r * 1.15, r * 0.6], Color::WHITE);
        ball(g, Tex::Plain, [at[0] + s * gap * 0.95, at[1], at[2] + r * 0.45], [r * 0.5, r * 0.62, r * 0.3], COAL);
    }
}

/// Fuego de troncos con la llama viva, de `r` metros de radio.
fn fire(kit: &mut Kit, r: f32) -> Vec<Entity> {
    let mut g = Geo::new();
    for (k, a, p) in around(9, r) {
        g.tex(Tex::Rock).ellipsoid_res(p + Vec3::Y * 0.1 * r, Vec3::splat(r * (0.26 + 0.08 * dice(k))), hex(0xb9b0a6), 8, 6);
        if k % 2 == 0 { pole(&mut g, Tex::Bark, [a.cos() * r * 0.7, 0.05, a.sin() * r * 0.7], [-a.cos() * r * 0.1, r * 0.75, -a.sin() * r * 0.1], r * 0.11, hex(0x8a5e3c)); }
    }
    let mut all = vec![kit.toy(g, Transform::IDENTITY)];
    let glow = kit.mats.glow.clone();
    for (k, _, p) in around(3, r * 0.25) {
        let size = Vec3::splat(r * (3.6 + 0.8 * k as f32));
        let f = kit.cached("llama de hoguera", || { let mut f = Geo::new(); for q in 0..4 { f.append(&props::flame(), Transform::from_rotation(Quat::from_rotation_y(q as f32 * PI / 2.0))); } f });
        all.push(kit.commands.spawn((Mesh3d(f), MeshMaterial3d(glow.clone()), Transform::from_translation(p + Vec3::Y * r * 0.2).with_scale(size), Flicker(size, k as f32 * 2.0), NotShadowCaster)).id());
    }
    // La luz del corro, pintada en el suelo.
    let light = decor::light_material(kit);
    let mut h = Geo::new();
    h.surface(28, 4, true, |u, w| { let a = -u * TAU; Vec3::new(a.cos(), 0.0, a.sin()) * (1.0 - w) * r * 7.0 + Vec3::Y * 0.12 }, |p, _| Color::linear_rgba(1.0, 0.42, 0.10, 0.42 * (1.0 - p.xz().length() / (r * 7.0)).max(0.0).powi(2)));
    let e = kit.geo(h, &light, Transform::IDENTITY);
    kit.commands.entity(e).insert(NotShadowCaster);
    all.push(e);
    all
}

// ---------------------------------------------------------------- Volcán y bosque

pub(super) fn fumarole(kit: &mut Kit) -> Vec<Entity> {
    let mut g = Geo::new();
    for (k, a, p) in around(8, 2.2) {
        g.append(&props::rock(hex(0x8a7a78), k as f32), put(p.x, 0.2, p.z, a, 3.4 + dice(k)));
    }
    g.tex(Tex::Basalt).lathe(Vec3::ZERO, &[(3.2, -0.6), (2.0, 0.9), (1.4, 1.1), (1.0, 0.4), (0.0, 0.2)], 16, hex(0xa08a86));
    let mut all = vec![kit.toy(g, Transform::IDENTITY)];
    all.extend(plume(kit, 12, Vec3::Y * 1.0, Vec3::new(5.0, 17.0, 3.0), 0.5, 2.4, 8.0, Color::srgba(1.0, 0.98, 0.97, 0.22)));
    all
}

pub(super) fn telescope() -> Geo {
    let mut g = Geo::new();
    cube(&mut g, Tex::Wood, [0.0, 0.05, 0.0], [2.6, 0.16, 1.9], TIMBER);
    for x in [-2.4, -0.8, 0.8, 2.4] { cube(&mut g, Tex::Wood, [x, 0.6, 1.8], [0.06, 0.5, 0.06], LIME); }
    cube(&mut g, Tex::Wood, [0.0, 1.08, 1.8], [2.5, 0.05, 0.07], LIME);
    for a in [0.0, 2.1, 4.2f32] { pole(&mut g, Tex::Metal, [1.2 + a.cos() * 0.5, 0.2, a.sin() * 0.5 + 0.6], [1.2, 1.35, 0.6], 0.05, IRON); }
    pole(&mut g, Tex::Metal, [1.2, 1.15, -0.1], [1.2, 1.75, 1.4], 0.17, hex(0xe9b949));
    pole(&mut g, Tex::Metal, [1.2, 1.7, 1.27], [1.2, 1.78, 1.47], 0.22, hex(0xb8862f));
    g.append(&decor::bench(), put(-1.1, 0.2, 0.1, 0.0, 1.0));
    g
}

pub(super) fn rainbow(kit: &mut Kit) -> Vec<Entity> {
    let light = decor::light_material(kit);
    let mut g = Geo::new();
    let bands = [0xff4040u32, 0xff9a2e, 0xffe14a, 0x4fdc6a, 0x3fa8ff, 0x6a5cff, 0xb65cff];
    for (k, c) in bands.into_iter().enumerate() {
        let r = 30.0 - k as f32 * 0.9;
        g.surface(40, 1, false, |u, w| { let a = 0.05 + u * (PI - 0.1); Vec3::new(a.cos(), a.sin(), 0.0) * (r + 0.9 * w) - Vec3::Y * 3.0 }, move |p, _| { let l = hex(c).to_linear(); Color::linear_rgba(l.red, l.green, l.blue, 0.34 * ((p.y + 3.0) / 14.0).clamp(0.0, 1.0)) });
    }
    let e = kit.geo(g, &light, Transform::from_rotation(Quat::from_rotation_y(0.15)));
    kit.commands.entity(e).insert(NotShadowCaster);
    vec![e]
}

pub(super) fn dragon() -> Geo {
    let mut g = Geo::new();
    let c = hex(0xc9bda9);
    // Lomo en S medio enterrado, con placas.
    for k in 0..16 {
        let t = k as f32 / 15.0;
        let p = Vec3::new((t * 5.2).sin() * 3.4, 0.4 + 1.5 * (t * PI).sin(), 7.5 - t * 15.0);
        let r = 0.5 + 1.5 * (t * PI).sin();
        g.tex(Tex::Rock).ellipsoid_res(p, Vec3::new(r, r * 0.95, 1.05), c, 12, 8);
        if k % 2 == 0 { g.append(Geo::new().tex(Tex::Rock).cone(Vec3::ZERO, 0.42, 1.2 * r.min(1.2), darken(c, 0.2)), Transform::from_translation(p + Vec3::Y * r * 0.85)); }
    }
    let h = Vec3::new(-3.3, 1.1, -8.6);
    g.tex(Tex::Rock).ellipsoid_res(h, Vec3::new(1.3, 0.9, 1.7), c, 14, 9).ellipsoid_res(h + Vec3::new(0.0, -0.25, -1.6), Vec3::new(0.85, 0.5, 1.0), c, 12, 8);
    for s in [-1.0f32, 1.0] {
        g.append(Geo::new().tex(Tex::Rock).cone(Vec3::ZERO, 0.24, 1.3, darken(c, 0.25)), Transform::from_translation(h + Vec3::new(s * 0.6, 0.6, 0.7)).with_rotation(Quat::from_rotation_x(0.8)));
        // Párpados cerrados: duerme.
        g.tex(Tex::Plain).block_q(h + Vec3::new(s * 0.98, 0.35, -0.7), Quat::from_rotation_y(-s * 0.5), Vec3::new(0.09, 0.05, 0.3), COAL);
    }
    g
}

/// Tronco nudoso con raíces y ramas.
fn great_trunk(g: &mut Geo, r: f32, h: f32) {
    g.tex(Tex::Bark).surface(16, 6, true, |u, w| {
        let a = -u * TAU;
        let rr = r * (1.0 - 0.45 * w + 0.7 * (1.0 - w).powi(6) * (1.0 + 0.5 * (a * 5.0).cos()) + 0.07 * (a * 4.0).sin());
        Vec3::new(a.cos() * rr, w * h - 0.4, a.sin() * rr)
    }, |_, _| hex(0xa57c56));
}

pub(super) fn elder_tree() -> Geo {
    let mut g = Geo::new();
    great_trunk(&mut g, 1.9, 9.0);
    for (k, a, p) in around(6, 4.6) {
        pole(&mut g, Tex::Bark, [a.cos() * 0.6, 7.0, a.sin() * 0.6], [p.x, 9.6 + dice(k), p.z], 0.42, hex(0xa57c56));
        let mut t = Geo::new();
        t.tex(Tex::Leaf).surface(18, 11, true, |u, w| { let d = sphere_dir(u, w); d * Vec3::new(3.6, 2.7, 3.6) * (1.0 + 0.11 * (d.x * 6.0 + k as f32).sin() * (d.z * 5.0).cos()) }, |_, n| mix(hex(0x3f7f38), hex(0x86c350), (0.5 + 0.55 * n.y).clamp(0.0, 1.0)));
        g.append(&t, xyz(p.x * 1.1, 11.0 + 0.8 * dice(k + 4), p.z * 1.1));
    }
    let mut top = Geo::new();
    top.tex(Tex::Leaf).surface(20, 12, true, |u, w| { let d = sphere_dir(u, w); d * Vec3::new(5.0, 3.4, 5.0) * (1.0 + 0.10 * (d.x * 7.0).sin() * (d.z * 6.0).cos()) }, |_, n| mix(hex(0x4a8a3c), hex(0x9ad055), (0.5 + 0.55 * n.y).clamp(0.0, 1.0)));
    g.append(&top, xyz(0.0, 13.6, 0.0));
    // Cara de abuelo en la corteza.
    eyes(&mut g, [0.0, 3.3, 1.72], 0.55, 0.3);
    ball(&mut g, Tex::Bark, [0.0, 2.6, 1.95], [0.3, 0.45, 0.4], hex(0x8f6a48));
    for s in [-1.0, 1.0] { tilted(&mut g, Tex::Leaf, [s * 0.6, 3.85, 1.75], Quat::from_rotation_z(s * 0.25), [0.42, 0.13, 0.14], hex(0xeef0dc)); }
    ball(&mut g, Tex::Leaf, [0.0, 1.8, 1.95], [0.95, 0.42, 0.42], hex(0xeef0dc));
    g
}

pub(super) fn tree_house() -> Geo {
    let mut g = Geo::new();
    great_trunk(&mut g, 1.15, 10.0);
    cube(&mut g, Tex::Wood, [0.0, 5.0, 0.0], [2.9, 0.12, 2.9], TIMBER);
    for (_, _, p) in around(12, 2.8) { pole(&mut g, Tex::Wood, [p.x, 5.0, p.z], [p.x, 6.0, p.z], 0.05, LIME); }
    g.tex(Tex::Wood).torus(Vec3::Y * 6.0, 2.8, 0.06, LIME);
    cube(&mut g, Tex::Wood, [0.0, 6.4, -0.4], [1.75, 1.35, 1.5], hex(0xd7a26c));
    cube(&mut g, Tex::Window, [0.9, 6.6, 1.12], [0.42, 0.42, 0.05], WARM);
    cube(&mut g, Tex::Wood, [-0.6, 6.0, 1.12], [0.45, 0.9, 0.05], SEAFOAM);
    g.append(Geo::new().tex(Tex::Thatch).lathe(Vec3::ZERO, &[(3.0, -0.2), (2.9, 0.0), (1.3, 1.4), (0.0, 2.3)], 14, hex(0xe8c27a)), xyz(0.0, 7.7, -0.3));
    for k in 0..12 { cube(&mut g, Tex::Wood, [-1.9, 0.4 + k as f32 * 0.4, 2.95 - k as f32 * 0.012], [0.35, 0.05, 0.05], TIMBER); }
    for x in [-2.25, -1.55] { pole(&mut g, Tex::Wood, [x, 0.0, 3.0], [x, 5.2, 2.85], 0.05, TIMBER); }
    for (k, a, p) in around(5, 3.0) {
        let mut t = Geo::new();
        t.tex(Tex::Leaf).ellipsoid_res(Vec3::ZERO, Vec3::new(2.4, 1.7, 2.4), hex(0x69b143), 12, 8).paint(|_, n| mix(hex(0x3f7f38), hex(0x86c350), (0.5 + 0.55 * n.y).clamp(0.0, 1.0)));
        g.append(&t, put(p.x, 10.4 + dice(k), p.z, a, 1.0));
    }
    g
}

pub(super) fn stone_ring() -> Geo {
    let mut g = Geo::new();
    for (k, a, p) in around(12, 7.2) {
        let h = 1.5 + 0.5 * dice(k + 3);
        g.tex(Tex::Rock).stone(p + Vec3::Y * (h - 0.4), Quat::from_rotation_y(-a) * Quat::from_rotation_x(0.10 * (dice(k) - 0.5)), Vec3::new(0.42, h, 0.8), 0.16, hex(0xe2d8c6));
        if k % 3 == 0 {
            let q = (a + TAU / 24.0).sin_cos();
            g.tex(Tex::Rock).stone(Vec3::new(q.1 * 7.0, 3.35, q.0 * 7.0), Quat::from_rotation_y(-a - TAU / 24.0), Vec3::new(0.5, 0.3, 2.3), 0.14, hex(0xd6cab6));
        }
        ball(&mut g, Tex::Leaf, [p.x * 1.07, 0.3, p.z * 1.07], [0.7, 0.4, 0.7], hex(0x78a84a));
    }
    g.tex(Tex::Rock).stone(Vec3::Y * 0.25, Quat::from_rotation_y(0.5), Vec3::new(1.5, 0.5, 1.0), 0.15, hex(0xe2d8c6));
    g
}

pub(super) fn firefly_cave(kit: &mut Kit) -> Vec<Entity> {
    let mut g = Geo::new();
    for (k, a, p) in around(9, 4.0) {
        if (1..4).contains(&k) { continue }
        g.append(&props::rock(hex(0xb8aa9c), k as f32 * 1.3), put(p.x, 1.2, p.z, a, 7.0));
    }
    g.append(&props::rock(hex(0xa89a8c), 2.0), put(0.0, 4.6, -1.0, 0.3, 13.0).with_scale(Vec3::new(13.0, 7.0, 11.0)));
    cube(&mut g, Tex::Basalt, [0.0, 1.8, 0.4], [2.6, 2.4, 1.6], hex(0x2f2a36));
    let mut all = vec![kit.toy(g, Transform::IDENTITY)];
    let mesh = kit.cached("luciérnaga", || { let mut b = Geo::new(); b.tex(Tex::Lamp).ellipsoid_res(Vec3::ZERO, Vec3::splat(0.09), hex(0xd8ff6a), 7, 5); b });
    let toy = kit.mats.toy.clone();
    for k in 0..34 {
        let c = Vec3::new(7.0 * (dice(k) - 0.5), 0.8 + 3.4 * dice(k + 50), 2.0 + 6.0 * dice(k + 90));
        all.push(kit.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(toy.clone()), Transform::from_translation(c), NotShadowCaster, super::life::Circles { center: c, r: 0.4 + 0.9 * dice(k + 7), speed: 0.5 + dice(k + 8), phase: k as f32, bob: 0.5, bank: 0.0 })).id());
    }
    all
}

fn tent(g: &mut Geo, at: Transform, c: Color) {
    let mut t = Geo::new();
    t.tex(Tex::Linen);
    for (s, k) in [(1.0f32, c), (-1.0, darken(c, 0.12))] {
        let (a, b) = (Vec3::new(s * 1.4, 0.0, 1.7), Vec3::new(s * 1.4, 0.0, -1.7));
        let (d, e) = (Vec3::new(0.0, 2.0, -1.7), Vec3::new(0.0, 2.0, 1.7));
        quad(&mut t, if s > 0.0 { [a, b, d, e] } else { [b, a, e, d] }, k);
    }
    t.fan(Vec3::new(0.0, 0.8, -1.7), &[Vec3::new(1.4, 0.0, -1.7), Vec3::new(-1.4, 0.0, -1.7), Vec3::new(0.0, 2.0, -1.7)], |_| Vec3::NEG_Z, c);
    t.tex(Tex::Dusk).fan(Vec3::new(0.0, 0.8, 1.2), &[Vec3::new(-1.35, 0.0, 1.2), Vec3::new(1.35, 0.0, 1.2), Vec3::new(0.0, 1.95, 1.2)], |_| Vec3::Z, hex(0xffb45a));
    g.append(&t, at);
}

fn log(g: &mut Geo, at: Transform) {
    let mut l = Geo::new();
    l.tex(Tex::Bark).cylinder_z(Vec3::Y * 0.3, 0.3, 1.1, hex(0xa57c56));
    g.append(&l, at);
}

pub(super) fn camp(kit: &mut Kit) -> Vec<Entity> {
    let mut g = Geo::new();
    for (k, a) in [0.4f32, 1.9, 3.5].into_iter().enumerate() {
        tent(&mut g, put(a.cos() * 5.0, 0.0, a.sin() * 5.0, -a - PI / 2.0, 1.0), [CORAL, SUN, SEAFOAM][k]);
    }
    for a in [1.1f32, 2.7, 4.6, 5.6] { log(&mut g, put(a.cos() * 2.5, 0.0, a.sin() * 2.5, -a, 1.0)); }
    let mut all = vec![kit.toy(g, Transform::IDENTITY)];
    all.extend(fire(kit, 0.75));
    all.extend(plume(kit, 7, Vec3::Y * 2.0, Vec3::new(2.0, 13.0, 1.0), 0.3, 1.1, 7.0, Color::srgba(0.8, 0.8, 0.9, 0.12)));
    all
}

pub(super) fn bonfire(kit: &mut Kit) -> Vec<Entity> {
    let mut g = Geo::new();
    for a in [0.4f32, 1.7, 3.0, 4.3, 5.5] { log(&mut g, put(a.cos() * 3.6, 0.0, a.sin() * 3.6, -a, 1.0)); }
    for (k, _, p) in around(5, 4.6) { pole(&mut g, Tex::Wood, [p.x, -0.3, p.z], [p.x, 2.0, p.z], 0.06, TIMBER); g.tex(Tex::Dusk).ball(p + Vec3::Y * 2.1, 0.2, [CORAL, SUN, hex(0x6fd8ff)][k % 3]); }
    let mut all = vec![kit.toy(g, Transform::IDENTITY)];
    all.extend(fire(kit, 1.05));
    all
}

pub(super) fn sleepy_bear() -> Geo {
    let mut g = Geo::new();
    let c = hex(0xa8754a);
    big(&mut g, Tex::Hair, [0.0, 1.0, 0.0], [2.0, 1.35, 1.5], c);
    big(&mut g, Tex::Hair, [1.9, 0.75, 0.7], [0.95, 0.8, 0.85], c);
    ball(&mut g, Tex::Hair, [2.5, 0.55, 1.25], [0.45, 0.36, 0.42], hex(0xe0b98a));
    ball(&mut g, Tex::Plain, [2.72, 0.68, 1.55], [0.17, 0.13, 0.11], COAL);
    for (x, z) in [(1.5, 0.05), (2.15, 0.15)] { ball(&mut g, Tex::Hair, [x, 1.45, z], [0.3, 0.3, 0.16], c); }
    for (x, z) in [(1.95, 1.42), (2.45, 1.02)] { tilted(&mut g, Tex::Plain, [x, 0.95, z], Quat::from_rotation_y(0.8), [0.16, 0.025, 0.05], COAL); }
    for (x, z) in [(1.1, 1.4), (-1.2, 1.3), (-1.5, -0.8)] { ball(&mut g, Tex::Hair, [x, 0.35, z], [0.75, 0.36, 0.45], darken(c, 0.12)); }
    // Manta a cuadros.
    g.tex(Tex::Gingham).surface(14, 6, false, |u, w| { let a = 0.35 + (1.0 - u) * (PI - 0.7); Vec3::new(-1.2 + 1.7 * w, 1.0 + 1.42 * a.sin() * (1.0 - 0.05 * w), 1.58 * a.cos()) }, |_, _| Color::WHITE);
    g
}

fn mushroom(g: &mut Geo, at: Transform, c: Color) {
    let mut m = Geo::new();
    m.tex(Tex::Plain).lathe(Vec3::ZERO, &[(0.55, -0.2), (0.4, 0.5), (0.34, 1.7), (0.42, 2.2)], 14, hex(0xfff3dc));
    m.lathe(Vec3::Y * 2.0, &[(0.4, 0.1), (1.7, 0.0), (1.75, 0.18), (1.35, 0.8), (0.7, 1.2), (0.0, 1.32)], 24, c);
    for k in 0..9 {
        let (a, w) = (k as f32 * 2.4, 0.25 + 0.3 * (k % 3) as f32);
        let r = 1.7 * (1.0 - w * w).sqrt();
        m.ellipsoid_res(Vec3::new(a.cos() * r * 0.92, 2.12 + 1.22 * w, a.sin() * r * 0.92), Vec3::splat(0.2), hex(0xfff8ea), 8, 6);
    }
    g.append(&m, at);
}

pub(super) fn mushrooms() -> Geo {
    let mut g = Geo::new();
    mushroom(&mut g, put(0.0, 0.0, 0.0, 0.0, 1.5), hex(0xe4473a));
    mushroom(&mut g, put(3.4, 0.0, 1.2, 1.0, 1.0), hex(0xf0803a));
    mushroom(&mut g, put(-2.6, 0.0, 2.2, 2.0, 0.8), hex(0xe4473a));
    mushroom(&mut g, put(1.2, 0.0, -3.3, 3.0, 0.65), hex(0x8f6ad8));
    g
}

pub(super) fn hot_spring(kit: &mut Kit) -> Vec<Entity> {
    let mut g = Geo::new();
    for (k, a, p) in around(16, 5.0) { g.append(&props::rock(hex(0xd8ccba), k as f32), put(p.x, 0.12, p.z, a, 2.4 + dice(k))); }
    g.tex(Tex::Plain).lathe(Vec3::ZERO, &[(4.9, 0.36), (2.6, 0.38), (0.0, 0.38)], 32, hex(0x5fd6cf));
    g.paint(|p, _| if p.y > 0.355 && p.xz().length() < 4.95 && p.y < 0.4 { mix(hex(0x36b6bd), hex(0xb8f2e4), (p.xz().length() / 4.9).powi(2)) } else { hex(0xd8ccba) });
    // Cubo, toallas y una cabeza de mono en remojo.
    ball(&mut g, Tex::Hair, [1.4, 0.62, 0.8], [0.42, 0.42, 0.4], hex(0x9a6a4a));
    ball(&mut g, Tex::Skin, [1.4, 0.58, 1.05], [0.28, 0.27, 0.2], hex(0xf0b090));
    eyes(&mut g, [1.4, 0.66, 1.2], 0.1, 0.06);
    cube(&mut g, Tex::Cloth, [1.4, 1.02, 0.8], [0.26, 0.07, 0.2], LIME);
    let mut all = vec![kit.toy(g, Transform::IDENTITY)];
    all.extend(plume(kit, 12, Vec3::Y * 0.4, Vec3::new(1.5, 6.5, 0.0), 3.2, 1.7, 6.0, Color::srgba(1.0, 1.0, 1.0, 0.16)));
    all
}

fn duckling(size: f32, c: Color, beak: Color) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Plain);
    big(&mut g, Tex::Plain, [0.0, 0.32 * size, 0.0], [0.62 * size, 0.48 * size, 0.85 * size], c);
    big(&mut g, Tex::Plain, [0.0, 1.05 * size, 0.42 * size], [0.42 * size, 0.42 * size, 0.42 * size], c);
    ball(&mut g, Tex::Plain, [0.0, 0.98 * size, 0.88 * size], [0.22 * size, 0.09 * size, 0.24 * size], beak);
    eyes(&mut g, [0.0, 1.16 * size, 0.76 * size], 0.17 * size, 0.085 * size);
    for s in [-1.0, 1.0] { ball(&mut g, Tex::Plain, [s * 0.56 * size, 0.42 * size, -0.12 * size], [0.13 * size, 0.27 * size, 0.5 * size], darken(c, 0.08)); }
    tilted(&mut g, Tex::Plain, [0.0, 0.62 * size, -0.82 * size], Quat::from_rotation_x(0.7), [0.2 * size, 0.06 * size, 0.24 * size], c);
    g
}

pub(super) fn ducks(kit: &mut Kit) -> Vec<Entity> {
    let (r, foot) = (super::river(), Vec3::new(17.0, 0.0, -113.0));
    let s0 = r.nearest(foot).0;
    let y = height(foot.x, foot.z).max(0.0);
    (0..6).map(|k| {
        let p = r.at(s0 + 16.0 - 2.4 * k as f32 - if k > 0 { 1.5 } else { 0.0 });
        let mesh = kit.cached_kind("pato", (k > 0) as usize, || if k > 0 { duckling(0.4, SUN, hex(0xff9a2e)) } else { duckling(0.8, hex(0xfaf6ee), hex(0xffa53a)) });
        let m = kit.mats.toy.clone();
        let base = Quat::from_rotation_y(p.dir.x.atan2(p.dir.z) + PI);
        let at = p.beside(0.5 * (k as f32 * 1.3).sin()) - Vec3::new(foot.x, y, foot.z);
        kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation(at).with_rotation(base), Sway { base, axis: Vec3::Z, amp: 0.09, speed: 2.4, phase: k as f32 })).id()
    }).collect()
}

pub(super) fn beaver_dam() -> Geo {
    let mut g = Geo::new();
    for k in 0..46 {
        let (x, y) = (12.0 * (dice(k) - 0.5), 1.5 * dice(k + 60));
        let q = Quat::from_euler(EulerRot::YXZ, 1.2 * (dice(k + 9) - 0.5) + if k % 3 == 0 { PI / 2.0 } else { 0.0 }, 0.5 * (dice(k + 20) - 0.5), 0.3 * (dice(k + 30) - 0.5));
        let mut l = Geo::new();
        l.tex(Tex::Bark).lathe(Vec3::ZERO, &{ let (r, h) = (0.13 + 0.1 * dice(k + 40), 1.3 + dice(k + 50)); [(0.0, -h), (r, -h), (r, h), (0.0, h)] }, 7, mix(hex(0x9a7350), hex(0xc7a172), dice(k + 70)));
        g.append(&l, Transform::from_xyz(x, y - 0.5, 1.2 * (dice(k + 80) - 0.5)).with_rotation(q * Quat::from_rotation_x(PI / 2.0)));
    }
    let c = hex(0x9a6238);
    big(&mut g, Tex::Hair, [1.0, 1.75, 0.0], [0.55, 0.62, 0.5], c);
    ball(&mut g, Tex::Hair, [1.0, 2.45, 0.2], [0.4, 0.36, 0.38], c);
    eyes(&mut g, [1.0, 2.55, 0.5], 0.14, 0.08);
    cube(&mut g, Tex::Plain, [1.0, 2.2, 0.56], [0.1, 0.11, 0.03], Color::WHITE);
    tilted(&mut g, Tex::Leather, [1.0, 1.4, -0.9], Quat::from_rotation_x(0.35), [0.34, 0.06, 0.55], darken(c, 0.4));
    g
}

pub(super) fn observatory() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(6.6, -1.5), (6.6, 0.5), (6.0, 0.6)], 36, STONE);
    g.tex(Tex::Concrete).lathe(Vec3::ZERO, &[(5.9, 0.5), (5.9, 5.2), (6.3, 5.4), (6.3, 5.8), (5.7, 5.85)], 36, LIME);
    // Cúpula con la ranura abierta y el telescopio asomado.
    g.tex(Tex::Metal).surface(36, 10, false, |u, w| {
        let (a, b) = (0.16 - PI / 2.0 - u * (TAU - 0.32), w * PI / 2.0);
        Vec3::new(a.cos() * b.cos(), b.sin(), a.sin() * b.cos()) * 5.7 + Vec3::Y * 5.8
    }, |_, _| hex(0x7fc0c8));
    g.surface(36, 6, false, |u, w| {
        let (a, b) = (0.16 - PI / 2.0 - (1.0 - u) * (TAU - 0.32), w * PI / 2.0);
        Vec3::new(a.cos() * b.cos(), b.sin(), a.sin() * b.cos()) * 5.55 + Vec3::Y * 5.8
    }, |_, _| hex(0x3a4660));
    pole(&mut g, Tex::Metal, [0.0, 6.6, 0.5], [0.0, 11.5, -5.2], 0.62, LIME);
    pole(&mut g, Tex::Metal, [0.0, 11.2, -4.85], [0.0, 11.9, -5.7], 0.82, hex(0xe9b949));
    for k in 0..9 {
        let q = Quat::from_rotation_y(k as f32 / 9.0 * TAU);
        if k == 0 {
            g.tex(Tex::Wood).block_q(q * Vec3::new(0.0, 1.7, 5.95), q, Vec3::new(0.75, 1.2, 0.08), SEAFOAM);
        } else {
            g.tex(Tex::Window).block_q(q * Vec3::new(0.0, 3.2, 5.93), q, Vec3::new(0.55, 0.85, 0.06), WARM);
        }
    }
    g
}

pub(super) fn saucer() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Metal).lathe(Vec3::ZERO, &[(0.0, -1.0), (1.8, -0.9), (5.0, 0.0), (5.0, 0.18), (2.4, 1.0), (2.0, 1.1)], 32, hex(0xc4cfe0));
    g.tex(Tex::Dusk).ellipsoid_res(Vec3::Y * 1.1, Vec3::new(2.0, 1.4, 2.0), hex(0x8affd0), 18, 10);
    for (k, _, p) in around(12, 4.3) { g.tex(Tex::Lamp).ball(p - Vec3::Y * 0.2, 0.32, [hex(0xff5fa8), hex(0x6fe8ff), SUN][k % 3]); }
    g.append(&decor::beam(hex(0x8affd0), 1.0, 1.6), xyz(0.0, -1.0, 0.0));
    g
}

// ---------------------------------------------------------------- Terrazas

pub(super) fn windmill(kit: &mut Kit) -> Vec<Entity> {
    let mut g = Geo::new();
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(4.0, -1.0), (3.9, 0.8), (3.6, 0.9)], 24, STONE);
    g.tex(Tex::Concrete).lathe(Vec3::ZERO, &[(3.55, 0.8), (2.6, 9.0)], 24, LIME);
    g.tex(Tex::Thatch).lathe(Vec3::Y * 8.9, &[(3.2, 0.0), (3.1, 0.25), (1.5, 2.1), (0.0, 3.2)], 24, hex(0xd8a560));
    cube(&mut g, Tex::Wood, [0.0, 1.9, 3.35], [0.75, 1.3, 0.2], SEAFOAM);
    for (y, a) in [(4.4, 0.0f32), (6.6, 0.9), (4.4, 2.0), (6.4, 4.0)] {
        let q = Quat::from_rotation_y(a);
        let r = 3.55 - 0.95 * (y - 0.8) / 8.2;
        g.tex(Tex::Window).block_q(q * Vec3::new(0.0, y, r - 0.02), q, Vec3::new(0.38, 0.5, 0.08), WARM);
    }
    pole(&mut g, Tex::Wood, [0.0, 9.6, 1.0], [0.0, 9.9, 4.1], 0.22, TIMBER);
    let mut w = Geo::new();
    w.tex(Tex::Wood).ball(Vec3::ZERO, 0.45, darken(TIMBER, 0.2));
    for k in 0..4 {
        let q = Quat::from_rotation_z(k as f32 * PI / 2.0);
        w.tex(Tex::Wood).block_q(q * Vec3::Y * 3.6, q, Vec3::new(0.09, 3.6, 0.07), TIMBER);
        for j in 0..8 { w.block_q(q * Vec3::new(0.62, 1.4 + 0.78 * j as f32, 0.0), q, Vec3::new(0.62, 0.035, 0.04), TIMBER); }
        w.tex(Tex::Linen).block_q(q * Vec3::new(0.66, 4.15, 0.06), q, Vec3::new(0.56, 2.8, 0.02), if k % 2 == 0 { LIME } else { CORAL });
    }
    let body = kit.toy(g, Transform::IDENTITY);
    let sails = kit.toy(w, xyz(0.0, 9.95, 4.2));
    kit.commands.entity(sails).insert(Spin(Vec3::Z * 0.55));
    let tilt = kit.root(Transform::from_rotation(Quat::from_rotation_y(1.2)));
    kit.adopt(tilt, &[body, sails]);
    vec![tilt]
}

pub(super) fn giant_ball() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Plain).lathe(Vec3::ZERO, &[(0.2, -0.5), (0.35, 0.6), (1.3, 1.5), (1.35, 1.7), (0.9, 1.6)], 20, CORAL);
    big(&mut g, Tex::Plain, [0.0, 3.7, 0.0], [2.4, 2.4, 2.4], Color::WHITE);
    for k in 1..90 {
        let y = 1.0 - 2.0 * k as f32 / 90.0;
        let (r, a) = ((1.0 - y * y).sqrt(), k as f32 * 2.4);
        let d = Vec3::new(a.cos() * r, y, a.sin() * r);
        g.tex(Tex::Plain).ellipsoid_res(Vec3::Y * 3.7 + d * 2.33, Vec3::splat(0.13), hex(0xd5dbe6), 5, 3);
    }
    g
}

fn wheels(g: &mut Geo, x: f32, z: f32, r: f32) {
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let mut w = Geo::new();
        roller(&mut w, Tex::Leather, [0.0; 3], r, 0.12, COAL);
        roller(&mut w, Tex::Plain, [0.0; 3], r * 0.55, 0.14, LIME);
        g.append(&w, Transform::from_xyz(sx * x, r, sz * z));
    }
}

pub(super) fn golf_cart() -> Geo {
    let mut g = Geo::new();
    wheels(&mut g, 0.62, 0.85, 0.27);
    g.tex(Tex::Plain).rounded_box(Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.66, 0.17, 1.25), 0.1, LIME);
    g.rounded_box(Vec3::new(0.0, 0.72, -0.95), Vec3::new(0.62, 0.26, 0.3), 0.12, SEAFOAM);
    g.tex(Tex::Leather).rounded_box(Vec3::new(0.0, 0.82, 0.3), Vec3::new(0.6, 0.1, 0.28), 0.08, hex(0xe8c39a));
    g.rounded_box(Vec3::new(0.0, 1.1, 0.6), Vec3::new(0.6, 0.28, 0.07), 0.06, hex(0xe8c39a));
    for (x, z) in [(-0.58, -0.75), (0.58, -0.75), (-0.58, 0.75), (0.58, 0.75)] { pole(&mut g, Tex::Metal, [x, 0.7, z], [x, 1.95, z * 0.9], 0.03, IRON); }
    g.tex(Tex::Stripes).rounded_box(Vec3::Y * 1.99, Vec3::new(0.72, 0.05, 1.0), 0.04, Color::WHITE);
    for (k, x) in [-0.3, 0.3].into_iter().enumerate() {
        g.tex(Tex::Leather).lathe(Vec3::new(x, 0.65, 1.12), &[(0.16, 0.0), (0.18, 0.75), (0.0, 0.76)], 10, [CORAL, hex(0x3a78c0)][k]);
        for j in 0..3 { pole(&mut g, Tex::Metal, [x + 0.05 * (j as f32 - 1.0), 1.2, 1.12], [x + 0.10 * (j as f32 - 1.0), 1.75, 1.1], 0.014, IRON); }
    }
    g
}

pub(super) fn gnome() -> Geo {
    let mut g = Geo::new();
    for s in [-1.0, 1.0] { ball(&mut g, Tex::Leather, [s * 0.3, 0.16, 0.12], [0.26, 0.18, 0.4], hex(0x7a5236)); }
    g.tex(Tex::Cloth).lathe(Vec3::ZERO, &[(0.62, 0.2), (0.68, 0.7), (0.4, 1.5), (0.0, 1.6)], 18, hex(0x3a78c0));
    g.tex(Tex::Leather).torus(Vec3::Y * 0.72, 0.66, 0.06, COAL);
    ball(&mut g, Tex::Skin, [0.0, 1.75, 0.0], [0.42, 0.4, 0.4], hex(0xf6b894));
    ball(&mut g, Tex::Hair, [0.0, 1.42, 0.24], [0.4, 0.5, 0.26], Color::WHITE);
    ball(&mut g, Tex::Skin, [0.0, 1.76, 0.42], [0.11, 0.1, 0.1], hex(0xf09a78));
    eyes(&mut g, [0.0, 1.9, 0.34], 0.15, 0.07);
    g.tex(Tex::Cloth).lathe(Vec3::Y * 1.95, &[(0.47, 0.0), (0.42, 0.12), (0.22, 0.8), (0.0, 1.4)], 16, hex(0xe4473a));
    pole(&mut g, Tex::Wood, [0.75, 0.0, 0.3], [0.75, 2.7, 0.3], 0.03, LIME);
    g.tex(Tex::Cloth).prism(&[Vec2::ZERO, Vec2::new(0.75, -0.25), Vec2::new(0.0, -0.5)], 0.03, xyz(0.76, 2.68, 0.3), SUN);
    ball(&mut g, Tex::Cloth, [0.55, 1.15, 0.2], [0.18, 0.16, 0.18], hex(0x3a78c0));
    g
}

pub(super) fn mole_town() -> Geo {
    let mut g = Geo::new();
    for k in 0..14 {
        let a = k as f32 * 2.4;
        let r = 1.25 * (k as f32).sqrt();
        let (x, z) = (a.cos() * r, a.sin() * r);
        g.append(Geo::new().tex(Tex::Clay).lathe(Vec3::ZERO, &[(0.85, -0.25), (0.6, 0.18), (0.25, 0.4), (0.0, 0.42)], 12, hex(0xc49a72)), put(x, 0.0, z, a, 0.8 + 0.4 * dice(k)));
        if k % 4 == 1 {
            ball(&mut g, Tex::Hair, [x, 0.55, z], [0.27, 0.36, 0.26], hex(0x5c4a52));
            ball(&mut g, Tex::Plain, [x, 0.6, z + 0.27], [0.08, 0.07, 0.07], hex(0xff8fa8));
            for s in [-1.0, 1.0] { ball(&mut g, Tex::Skin, [x + s * 0.27, 0.42, z + 0.16], [0.12, 0.06, 0.12], hex(0xf2a898)); }
        } else if k % 4 == 3 {
            pole(&mut g, Tex::Metal, [x, 0.2, z], [x, 1.0, z], 0.07, IRON);
            g.tex(Tex::Metal).lathe(Vec3::new(x, 1.0, z), &[(0.15, 0.0), (0.0, 0.14)], 8, IRON);
        }
    }
    g
}

pub(super) fn scarecrow() -> Geo {
    let mut g = Geo::new();
    // Surcos de trigo alrededor.
    for i in 0..9 {
        for j in 0..13 {
            let (x, z) = (i as f32 * 1.6 - 6.4 + 0.3 * dice(i * 13 + j), j as f32 * 1.0 - 6.0);
            if x * x + z * z < 4.0 || x * x + z * z > 58.0 { continue }
            g.tex(Tex::Thatch).lathe(Vec3::new(x, 0.0, z), &[(0.16, -0.2), (0.24, 0.75), (0.34, 1.05), (0.0, 1.2)], 5, mix(hex(0xf0c860), hex(0xe0a840), dice(i + j * 3)));
        }
    }
    pole(&mut g, Tex::Wood, [0.0, -0.3, 0.0], [0.0, 2.6, 0.0], 0.07, TIMBER);
    pole(&mut g, Tex::Wood, [-1.25, 2.0, 0.0], [1.25, 2.15, 0.0], 0.05, TIMBER);
    g.tex(Tex::Gingham).lathe(Vec3::Y * 1.05, &[(0.42, 0.0), (0.36, 0.7), (0.24, 1.1), (0.0, 1.15)], 12, Color::WHITE);
    for s in [-1.0f32, 1.0] { g.tex(Tex::Gingham).capsule(Vec3::new(s * 0.2, 2.03, 0.0), Vec3::new(s * 0.95, 2.05 + 0.05 * s, 0.0), 0.15, 0.13, Color::WHITE); ball(&mut g, Tex::Thatch, [s * 1.18, 2.06 + 0.06 * s, 0.0], [0.2, 0.13, 0.13], hex(0xf0c860)); }
    ball(&mut g, Tex::Linen, [0.0, 2.6, 0.0], [0.36, 0.4, 0.35], hex(0xf2d9a4));
    eyes(&mut g, [0.0, 2.68, 0.3], 0.13, 0.07);
    cube(&mut g, Tex::Plain, [0.0, 2.44, 0.33], [0.13, 0.02, 0.03], hex(0xc4563c));
    g.tex(Tex::Thatch).lathe(Vec3::Y * 2.85, &[(0.72, 0.0), (0.7, 0.06), (0.34, 0.1), (0.28, 0.42), (0.0, 0.46)], 16, hex(0xe0a840));
    // El cuervo amigo.
    ball(&mut g, Tex::Plain, [0.9, 2.42, 0.0], [0.13, 0.15, 0.24], COAL);
    ball(&mut g, Tex::Plain, [0.9, 2.62, 0.14], [0.1, 0.1, 0.1], COAL);
    g.tex(Tex::Plain).ellipsoid_res(Vec3::new(0.9, 2.6, 0.28), Vec3::new(0.03, 0.03, 0.09), SUN, 6, 4);
    g
}

pub(super) fn hives() -> Geo {
    let mut g = Geo::new();
    for k in 0..5 {
        let (x, z) = (k as f32 * 1.7 - 3.4, 0.5 * (k as f32 * 1.7).sin());
        cube(&mut g, Tex::Wood, [x, 0.3, z], [0.62, 0.07, 0.55], TIMBER);
        for s in [-0.45, 0.45] { cube(&mut g, Tex::Wood, [x + s, 0.05, z], [0.06, 0.25, 0.4], TIMBER); }
        for j in 0..5 { let r = 0.62 - 0.025 * (j * j) as f32; g.tex(Tex::Thatch).lathe(Vec3::new(x, 0.38 + j as f32 * 0.22, z), &[(r * 0.86, 0.0), (r, 0.07), (r, 0.16), (r * 0.84, 0.23)], 14, [hex(0xf0c860), hex(0xe8b04a)][j % 2]); }
        ball(&mut g, Tex::Thatch, [x, 1.5, z], [0.24, 0.16, 0.24], hex(0xe8b04a));
        ball(&mut g, Tex::Plain, [x, 0.62, z + 0.58], [0.13, 0.11, 0.05], COAL);
        for b in 0..3 { let i = k * 3 + b; let p = [x + 1.4 * (dice(i) - 0.5), 1.2 + dice(i + 9), z + 0.8 + 0.6 * dice(i + 4)]; ball(&mut g, Tex::Plain, p, [0.05, 0.05, 0.085], SUN); }
    }
    g
}

pub(super) fn giant_chair() -> Geo {
    let mut g = Geo::new();
    let c = hex(0x3a78c0);
    for (x, z) in [(-2.0, 2.0), (2.0, 2.0)] { cube(&mut g, Tex::Wood, [x, 1.6, z], [0.26, 1.9, 0.26], c); }
    for x in [-2.0, 2.0] { cube(&mut g, Tex::Wood, [x, 4.2, -2.0], [0.26, 4.6, 0.26], c); }
    cube(&mut g, Tex::Wood, [0.0, 3.6, 0.0], [2.5, 0.22, 2.5], lighten(c, 0.1));
    for y in [5.4, 6.7, 8.0] { cube(&mut g, Tex::Wood, [0.0, y, -2.0], [1.9, 0.38, 0.14], lighten(c, 0.15)); }
    for z in [-2.0, 2.0] { cube(&mut g, Tex::Wood, [0.0, 1.5, z], [1.9, 0.14, 0.14], c); }
    g.tex(Tex::Gingham).rounded_box(Vec3::new(0.0, 4.02, 0.0), Vec3::new(2.1, 0.24, 2.1), 0.2, Color::WHITE);
    g
}

// ---------------------------------------------------------------- Pueblo y paseo

pub(super) fn clock_tower() -> Geo {
    let mut g = Geo::new();
    cube(&mut g, Tex::Masonry, [0.0, 0.2, 0.0], [2.3, 1.4, 2.3], STONE);
    cube(&mut g, Tex::Concrete, [0.0, 6.0, 0.0], [1.9, 5.0, 1.9], hex(0xffe8c8));
    cube(&mut g, Tex::Masonry, [0.0, 11.1, 0.0], [2.25, 0.25, 2.25], STONE);
    for k in 0..4 {
        let q = Quat::from_rotation_y(k as f32 * PI / 2.0);
        let mut f = Geo::new();
        f.tex(Tex::Dusk).disc_z(Vec3::new(0.0, 9.2, 1.96), 1.15, hex(0xfff0c8));
        f.append(Geo::new().tex(Tex::Metal).lathe(Vec3::ZERO, &[(1.32, 0.0), (1.28, 0.1), (1.12, 0.1), (1.1, 0.0)], 28, SEAFOAM), Transform::from_xyz(0.0, 9.2, 1.93).with_rotation(Quat::from_rotation_x(PI / 2.0)));
        for h in 0..12 { let a = h as f32 / 12.0 * TAU; f.tex(Tex::Plain).slat_q(Vec3::new(a.sin() * 0.94, 9.2 + a.cos() * 0.94, 1.98), Quat::from_rotation_z(-a), Vec3::new(0.035, 0.1, 0.02), COAL); }
        for (a, l) in [(1.0f32, 0.62), (-0.7, 0.86)] { f.tex(Tex::Plain).slat_q(Vec3::new(a.sin() * l / 2.0, 9.2 + a.cos() * l / 2.0, 2.0), Quat::from_rotation_z(-a), Vec3::new(0.05, l / 2.0, 0.02), COAL); }
        // Arcos del campanario.
        for x in [-1.75, 1.75] { cube(&mut f, Tex::Concrete, [x, 12.6, 1.75], [0.28, 1.4, 0.28], hex(0xffe8c8)); }
        cube(&mut f, Tex::Window, [0.0, 5.4, 1.92], [0.35, 0.8, 0.05], WARM);
        g.append(&f, Transform::from_rotation(q));
    }
    cube(&mut g, Tex::Wood, [0.0, 1.9, 1.95], [0.75, 1.45, 0.08], SEAFOAM);
    g.tex(Tex::Metal).lathe(Vec3::Y * 12.0, &[(0.75, 0.0), (0.6, 0.25), (0.42, 0.9), (0.12, 1.15), (0.0, 1.2)], 16, hex(0xe9b949));
    g.append(Geo::new().tex(Tex::Roof).lathe(Vec3::ZERO, &[(3.1, 0.0), (3.1, 0.15), (0.0, 3.4)], 4, CLAY), Transform::from_xyz(0.0, 14.0, 0.0).with_rotation(Quat::from_rotation_y(PI / 4.0)));
    pole(&mut g, Tex::Metal, [0.0, 17.2, 0.0], [0.0, 18.6, 0.0], 0.05, IRON);
    cube(&mut g, Tex::Metal, [0.35, 18.2, 0.0], [0.45, 0.13, 0.02], IRON);
    g
}

fn awning(g: &mut Geo, at: Transform, w: f32, c: Color) {
    let mut a = Geo::new();
    for (x, z) in [(-w, -0.9), (w, -0.9), (-w, 0.9), (w, 0.9)] { cube(&mut a, Tex::Wood, [x, 1.2, z], [0.05, 1.25, 0.05], TIMBER); }
    for k in 0..8 {
        let x = (k as f32 + 0.5) / 4.0 * w - w;
        tilted(&mut a, Tex::Linen, [x, 2.55, 0.15], Quat::from_rotation_x(0.3), [w / 8.0, 0.03, 1.35], if k % 2 == 0 { c } else { LIME });
    }
    cube(&mut a, Tex::Wood, [0.0, 0.8, 0.3], [w, 0.06, 0.6], TIMBER);
    cube(&mut a, Tex::Linen, [0.0, 0.42, 0.86], [w, 0.38, 0.03], lighten(c, 0.3));
    for k in 0..14 {
        let (x, z) = (((k % 7) as f32 + 0.5) / 3.5 * w * 0.92 - w * 0.92, 0.1 + 0.4 * (k / 7) as f32);
        a.tex(Tex::Plain).ellipsoid_res(Vec3::new(x, 0.98, z), Vec3::splat(0.15), [hex(0xe4473a), hex(0xffa53a), SUN, hex(0x7ec850), hex(0x8f6ad8)][(k + (w * 3.0) as usize) % 5], 8, 6);
    }
    g.append(&a, at);
}

/// Cajón de fruta de medio metro.
fn fruit_box() -> Geo {
    let mut g = Geo::new();
    for (at, half) in [([0.0, 0.25, 0.36], [0.4, 0.24, 0.03]), ([0.0, 0.25, -0.36], [0.4, 0.24, 0.03]), ([0.4, 0.25, 0.0], [0.03, 0.24, 0.39]), ([-0.4, 0.25, 0.0], [0.03, 0.24, 0.39]), ([0.0, 0.2, 0.0], [0.38, 0.18, 0.34])] { cube(&mut g, Tex::Wood, at, half, TIMBER); }
    for k in 0..12 { ball(&mut g, Tex::Plain, [(k % 4) as f32 * 0.2 - 0.3, 0.44 + 0.04 * dice(k), (k / 4) as f32 * 0.24 - 0.24], [0.12, 0.12, 0.12], hex(0xffa53a)); }
    g
}

/// Valla baja a lo largo de Z.
fn fence(g: &mut Geo, x: f32) {
    for y in [0.35, 0.7] { cube(g, Tex::Wood, [x, y, 0.0], [0.03, 0.05, 4.8], LIME); }
    for k in 0..13 { cube(g, Tex::Wood, [x, 0.4, k as f32 * 0.8 - 4.8], [0.05, 0.5, 0.05], LIME); }
}

pub(super) fn market() -> Geo {
    let mut g = Geo::new();
    for (k, (x, z, yaw)) in [(-3.4, 0.0, 0.35), (0.0, -1.6, 0.0), (3.4, 0.0, -0.35), (-2.0, 4.0, 2.9), (2.2, 4.1, 3.4)].into_iter().enumerate() {
        awning(&mut g, put(x, 0.0, z, yaw, 1.0), 1.4, [CORAL, SEAFOAM, SUN, hex(0x7a5cc8), hex(0x5aa845)][k]);
    }
    for (x, z) in [(-1.6, 1.2), (1.4, 1.0), (4.6, 2.2)] { g.append(&fruit_box(), put(x, 0.0, z, x, 1.0)); }
    g
}

pub(super) fn well() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(1.3, -0.5), (1.3, 0.9), (1.4, 0.95), (1.4, 1.1), (0.98, 1.1), (0.95, 0.4)], 20, STONE);
    g.tex(Tex::Plain).lathe(Vec3::Y * 0.5, &[(0.97, 0.0), (0.0, 0.0)], 20, hex(0x2f8fa8));
    for x in [-1.2, 1.2] { cube(&mut g, Tex::Wood, [x, 1.9, 0.0], [0.09, 1.0, 0.09], TIMBER); }
    pole(&mut g, Tex::Wood, [-1.35, 2.3, 0.0], [1.35, 2.3, 0.0], 0.1, TIMBER);
    for s in [-1.0f32, 1.0] { tilted(&mut g, Tex::Roof, [0.0, 3.2, s * 0.62], Quat::from_rotation_x(s * 0.65), [1.6, 0.06, 0.85], CLAY); }
    pole(&mut g, Tex::Linen, [0.0, 2.3, 0.0], [0.0, 1.55, 0.0], 0.03, LIME);
    g.tex(Tex::Wood).lathe(Vec3::Y * 1.15, &[(0.18, 0.0), (0.25, 0.42), (0.21, 0.42)], 12, TIMBER);
    g
}

pub(super) fn vegetable_patch() -> Geo {
    let mut g = Geo::new();
    for r in 0..5 {
        let z = r as f32 * 1.9 - 3.8;
        roller(&mut g, Tex::Clay, [0.0, -0.18, z], 0.5, 4.4, hex(0xb98a66));
        for k in 0..8 {
            let x = k as f32 * 1.1 - 3.85;
            let i = r * 8 + k;
            if r % 2 == 0 {
                pole(&mut g, Tex::Wood, [x, 0.0, z], [x, 1.7, z], 0.03, TIMBER);
                ball(&mut g, Tex::Leaf, [x, 0.9, z], [0.36, 0.7, 0.34], LEAF);
                for j in 0..4 { let a = (i + j) as f32 * 2.4; ball(&mut g, Tex::Plain, [x + a.cos() * 0.33, 0.55 + 0.25 * j as f32, z + a.sin() * 0.33], [0.12, 0.11, 0.12], hex(0xe43a2e)); }
            } else {
                ball(&mut g, Tex::Leaf, [x, 0.42, z], [0.36, 0.26, 0.36], [hex(0x9ad055), hex(0xb05a9a)][k % 2]);
            }
        }
    }
    for x in [-4.9f32, 4.9] { fence(&mut g, x); }
    g
}

pub(super) fn fountain(kit: &mut Kit) -> Vec<Entity> {
    let mut g = Geo::new();
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(4.1, -0.4), (4.1, 0.62), (4.2, 0.7), (4.2, 0.85), (3.7, 0.85), (3.65, 0.3)], 40, STONE);
    g.lathe(Vec3::ZERO, &[(0.7, 0.2), (0.5, 0.9), (0.4, 1.9), (1.9, 2.3), (2.0, 2.5), (1.75, 2.5), (1.7, 2.35)], 28, STONE);
    g.lathe(Vec3::ZERO, &[(0.3, 2.2), (0.24, 3.3), (0.95, 3.6), (1.02, 3.75), (0.84, 3.75)], 24, STONE);
    for (r, y) in [(3.7, 0.62), (1.76, 2.42), (0.86, 3.7)] { g.tex(Tex::Plain).lathe(Vec3::Y * y, &[(r, 0.0), (0.0, 0.0)], 28, hex(0x5fd0e0)); }
    let mut all = vec![kit.toy(g, Transform::IDENTITY)];
    for (h, r, y) in [(1.5, 0.75, 3.7), (0.5, 1.6, 2.6), (0.6, 3.1, 1.7)] {
        let mut j = Geo::new();
        j.append(&decor::fountain_jet(h, r), Transform::IDENTITY);
        let e = kit.toy(j, xyz(0.0, y - 0.3, 0.0));
        kit.commands.entity(e).insert((Flicker(Vec3::ONE, r), NotShadowCaster));
        all.push(e);
    }
    all
}

pub(super) fn ice_cream_stand() -> Geo {
    let mut g = kiosk(hex(0xffb3cf), Tex::Stripes);
    // Un cucurucho gigante en el tejado.
    g.append(Geo::new().tex(Tex::Tiles).lathe(Vec3::ZERO, &[(0.02, 0.0), (0.6, 1.7), (0.52, 1.7)], 16, hex(0xe8b06a)), xyz(0.0, 4.1, 0.0));
    for (x, y, z, c) in [(-0.27, 5.95, 0.1, hex(0xfff3dc)), (0.27, 5.95, 0.1, hex(0xff8fb8)), (0.0, 6.4, 0.0, hex(0x9fe0c8))] { ball(&mut g, Tex::Plain, [x, y, z], [0.44, 0.4, 0.44], c); }
    ball(&mut g, Tex::Plain, [0.0, 6.86, 0.0], [0.13, 0.13, 0.13], hex(0xe4303a));
    g
}

/// Sombrilla de paja o de tela de 2,6 m.
fn parasol(g: &mut Geo, at: Transform, c: Color, t: Tex) {
    let mut p = Geo::new();
    pole(&mut p, Tex::Wood, [0.0, -0.4, 0.0], [0.0, 2.7, 0.0], 0.05, LIME);
    for k in 0..10 {
        let (a, b) = (k as f32 / 10.0 * TAU, (k + 1) as f32 / 10.0 * TAU);
        let (p0, p1, top) = (Vec3::new(a.cos() * 1.6, 2.15, a.sin() * 1.6), Vec3::new(b.cos() * 1.6, 2.15, b.sin() * 1.6), Vec3::Y * 2.75);
        let col = if t == Tex::Thatch || k % 2 == 0 { c } else { LIME };
        p.tex(t);
        quad(&mut p, [p1, p0, top, top], col);
        quad(&mut p, [p0, p1, top, top], darken(col, 0.15));
        quad(&mut p, [p1 - Vec3::Y * 0.18, p0 - Vec3::Y * 0.18, p0, p1], darken(col, 0.06));
    }
    g.append(&p, at);
}

pub(super) fn beach_bar() -> Geo {
    let mut g = kiosk(SEAFOAM, Tex::Thatch);
    for (x, z) in [(-3.2, 2.6), (3.2, 2.8)] {
        parasol(&mut g, put(x, 0.0, z, x, 1.0), hex(0xf0cf8a), Tex::Thatch);
        g.tex(Tex::Wood).lathe(Vec3::new(x, 0.0, z), &[(0.3, 0.0), (0.06, 0.1), (0.06, 0.8), (0.6, 0.86), (0.6, 0.92), (0.0, 0.93)], 14, TIMBER);
        for s in [-1.0, 1.0] { g.append(Geo::new().tex(Tex::Wood).lathe(Vec3::ZERO, &[(0.24, 0.0), (0.2, 0.45), (0.26, 0.5), (0.0, 0.51)], 10, CORAL), xyz(x + s * 1.0, 0.0, z)); }
    }
    // Medusa de cartel.
    g.tex(Tex::Dusk).ellipsoid_res(Vec3::new(0.0, 4.9, 0.4), Vec3::new(0.75, 0.55, 0.4), hex(0xff9ad0), 16, 10);
    for k in 0..5 { let x = -0.5 + 0.25 * k as f32; pole(&mut g, Tex::Plain, [x, 4.8, 0.4], [x * 1.1 + 0.05, 4.05 + 0.15 * (k % 2) as f32, 0.4], 0.05, hex(0xffc0e0)); }
    eyes(&mut g, [0.0, 4.85, 0.75], 0.22, 0.12);
    g
}

pub(super) fn bandstand() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(4.6, -0.5), (4.6, 0.45), (4.1, 0.45), (4.1, 0.9), (3.9, 0.95), (0.0, 0.95)], 8, STONE);
    for (_, a, p) in around(8, 3.55) {
        pole(&mut g, Tex::Metal, [p.x, 0.9, p.z], [p.x, 4.4, p.z], 0.09, LIME);
        let q = Quat::from_rotation_y(-a - TAU / 16.0);
        if a > 0.3 { let m = Vec3::new((a + TAU / 16.0).cos(), 0.0, (a + TAU / 16.0).sin()) * 3.3; g.tex(Tex::Metal).block_q(m + Vec3::Y * 1.75, q, Vec3::new(0.04, 0.05, 1.3), SEAFOAM).block_q(m + Vec3::Y * 1.3, q, Vec3::new(0.03, 0.35, 1.3), LIME); }
        g.tex(Tex::Dusk).ball(p * 1.0 + Vec3::Y * 4.2, 0.15, WARM);
    }
    g.tex(Tex::Metal).lathe(Vec3::Y * 4.3, &[(4.2, 0.0), (4.15, 0.25), (2.2, 1.2), (1.1, 1.5), (1.0, 2.0), (0.55, 2.6), (0.0, 3.1)], 8, SEAFOAM);
    ball(&mut g, Tex::Metal, [0.0, 7.5, 0.0], [0.16, 0.2, 0.16], hex(0xe9b949));
    g
}

pub(super) fn lanterns(kit: &mut Kit) -> Vec<Entity> {
    let mesh = kit.cached("farolillo volador", || {
        let mut g = Geo::new();
        // El papel, más claro abajo, donde va la vela; y el aro de madera, que le da forma de cerca.
        g.tex(Tex::Lamp).lathe(Vec3::ZERO, &[(0.40, 0.0), (0.56, 0.38)], 14, hex(0xffb347));
        g.lathe(Vec3::ZERO, &[(0.56, 0.38), (0.62, 0.7), (0.60, 0.86)], 14, hex(0xf58a35));
        g.lathe(Vec3::ZERO, &[(0.60, 0.86), (0.5, 1.15), (0.3, 1.28), (0.0, 1.33)], 14, hex(0xd95f22));
        g.tex(Tex::Wood).lathe(Vec3::Y * -0.07, &[(0.36, 0.0), (0.44, 0.02), (0.44, 0.09), (0.36, 0.1)], 14, hex(0x6a4326));
        g
    });
    let toy = kit.mats.toy.clone();
    (0..44).map(|k| {
        let c = Vec3::new(60.0 * (dice(k) - 0.5), 2.0 + 26.0 * dice(k + 100).powf(1.6), 50.0 * (dice(k + 200) - 0.5));
        kit.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(toy.clone()), Transform::from_translation(c), NotShadowCaster, super::life::Circles { center: c, r: 1.0 + 2.0 * dice(k + 7), speed: 0.10 + 0.08 * dice(k + 8), phase: k as f32, bob: 1.2, bank: 0.0 })).id()
    }).collect()
}

// ---------------------------------------------------------------- Bahía

pub(super) fn duck() -> Geo {
    duckling(4.0, hex(0xffd638), hex(0xff8a2e))
}

pub(super) fn mermaid() -> Geo {
    let mut g = Geo::new();
    g.append(&props::rock(hex(0xc9bda9), 1.0), put(0.0, -0.4, 0.0, 0.0, 6.0));
    g.tex(Tex::Metal).lathe(Vec3::Y * -8.0, &[(1.4, 0.0), (1.2, 8.0)], 12, IRON);
    let skin = hex(0xe8b48e);
    // Cola que cae por la roca.
    let tail: Vec<Vec3> = [[0.0, 1.75, 0.1], [0.55, 1.6, 0.6], [1.3, 1.1, 0.95], [1.9, 0.5, 0.8], [2.4, 0.4, 0.4]].map(v).to_vec();
    g.tex(Tex::Tiles).tube_tapered(&tail, |t| 0.42 * (1.0 - 0.72 * t), SEAFOAM);
    for s in [-1.0f32, 1.0] { tilted(&mut g, Tex::Plain, [2.75, 0.62, 0.3 + s * 0.35], Quat::from_rotation_y(s * 0.8), [0.42, 0.06, 0.22], lighten(SEAFOAM, 0.2)); }
    ball(&mut g, Tex::Skin, [0.0, 2.3, 0.0], [0.36, 0.55, 0.28], skin);
    for s in [-1.0, 1.0] { ball(&mut g, Tex::Plain, [s * 0.16, 2.48, 0.22], [0.16, 0.14, 0.12], CORAL); }
    ball(&mut g, Tex::Skin, [0.0, 3.15, 0.0], [0.34, 0.37, 0.33], skin);
    eyes(&mut g, [0.0, 3.18, 0.28], 0.13, 0.075);
    ball(&mut g, Tex::Plain, [0.0, 2.98, 0.31], [0.08, 0.06, 0.04], hex(0xc43a4a));
    ball(&mut g, Tex::Hair, [0.0, 3.3, -0.1], [0.42, 0.36, 0.38], hex(0xd8482e));
    ball(&mut g, Tex::Hair, [0.0, 2.6, -0.3], [0.38, 0.8, 0.2], hex(0xd8482e));
    for s in [-1.0f32, 1.0] { g.tex(Tex::Skin).capsule(Vec3::new(s * 0.34, 2.6, 0.0), Vec3::new(s * 0.62, 1.95, 0.25), 0.1, 0.08, skin); }
    g
}

pub(super) fn periscope() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Metal).lathe(Vec3::ZERO, &[(0.95, -2.0), (0.9, 0.1), (0.7, 0.4), (0.0, 0.5)], 18, hex(0xf0a030));
    g.tube(&[[0.0, 0.3, 0.0], [0.0, 2.2, 0.0], [0.0, 2.55, 0.15], [0.0, 2.65, 0.6]].map(v), 0.26, hex(0xf0a030));
    g.tex(Tex::Plain).ellipsoid_res(Vec3::new(0.0, 2.65, 0.78), Vec3::new(0.3, 0.3, 0.12), Color::WHITE, 14, 8);
    ball(&mut g, Tex::Plain, [0.0, 2.65, 0.88], [0.15, 0.17, 0.07], COAL);
    g
}

pub(super) fn bell_buoy() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Metal).lathe(Vec3::ZERO, &[(0.9, -0.8), (1.5, -0.1), (1.5, 0.35), (1.2, 0.55), (0.0, 0.6)], 20, hex(0xe4473a));
    for (_, _, p) in around(4, 0.95) { pole(&mut g, Tex::Metal, [p.x, 0.5, p.z], [p.x * 0.25, 3.4, p.z * 0.25], 0.07, LIME); }
    g.tex(Tex::Metal).lathe(Vec3::Y * 1.7, &[(0.52, 0.0), (0.4, 0.2), (0.28, 0.75), (0.0, 0.9)], 14, hex(0xe9b949));
    ball(&mut g, Tex::Dusk, [0.0, 3.6, 0.0], [0.28, 0.32, 0.28], hex(0xff5a48));
    g
}

pub(super) fn jellyfish(kit: &mut Kit) -> Vec<Entity> {
    let toy = kit.mats.toy.clone();
    (0..16).map(|k| {
        let mesh = kit.cached_kind("medusa de luz", k % 3, || {
            let c = [hex(0x6fe0ff), hex(0xff9ae0), hex(0xa8ff9a)][k % 3];
            let mut g = Geo::new();
            g.tex(Tex::Lamp).lathe(Vec3::ZERO, &[(0.5, 0.0), (0.75, 0.05), (0.62, 0.4), (0.0, 0.62)], 14, darken(c, 0.25));
            g
        });
        let c = Vec3::new(34.0 * (dice(k) - 0.5), -0.12, 34.0 * (dice(k + 30) - 0.5));
        kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_translation(c).with_scale(Vec3::splat(0.8 + 0.8 * dice(k + 60))), NotShadowCaster, super::life::Circles { center: c, r: 1.5, speed: 0.15, phase: k as f32, bob: 0.12, bank: 0.0 })).id()
    }).collect()
}

pub(super) fn serpent() -> Geo {
    let mut g = Geo::new();
    let c = hex(0x2fa58a);
    for k in 0..3 {
        let z = 3.2 + k as f32 * 4.0;
        let r = 1.0 - 0.18 * k as f32;
        let arc: Vec<Vec3> = (0..=10).map(|i| { let a = i as f32 / 10.0 * PI; Vec3::new(0.0, a.sin() * 2.3 * r - 0.5, z + a.cos() * 1.6) }).collect();
        g.tex(Tex::Tiles).tube(&arc, 0.62 * r, c);
        for i in 2..9 { let p = arc[i]; ball(&mut g, Tex::Plain, [0.0, p.y + 0.66 * r, p.z], [0.09, 0.3, 0.2], SUN); }
    }
    g.tex(Tex::Tiles).tube_tapered(&[[0.0, -1.0, 0.2], [0.0, 1.4, 0.0], [0.0, 3.2, -0.5], [0.0, 4.2, -1.3]].map(v), |t| 0.75 - 0.2 * t, c);
    big(&mut g, Tex::Tiles, [0.0, 4.4, -2.0], [0.75, 0.62, 1.15], c);
    for s in [-1.0, 1.0] {
        ball(&mut g, Tex::Plain, [s * 0.42, 4.95, -1.75], [0.26, 0.28, 0.24], Color::WHITE);
        ball(&mut g, Tex::Plain, [s * 0.5, 4.97, -1.93], [0.13, 0.16, 0.1], COAL);
        ball(&mut g, Tex::Plain, [s * 0.22, 4.55, -3.08], [0.08, 0.07, 0.05], darken(c, 0.4));
        ball(&mut g, Tex::Plain, [s * 0.75, 4.7, -1.2], [0.12, 0.35, 0.3], SUN);
    }
    g
}

fn lounger(g: &mut Geo, at: Transform, c: Color) {
    let mut l = Geo::new();
    cube(&mut l, Tex::Wood, [0.0, 0.3, 0.3], [0.36, 0.04, 0.75], TIMBER);
    tilted(&mut l, Tex::Wood, [0.0, 0.55, -0.72], Quat::from_rotation_x(-0.75), [0.36, 0.04, 0.42], TIMBER);
    cube(&mut l, Tex::Cloth, [0.0, 0.36, 0.3], [0.32, 0.04, 0.72], c);
    tilted(&mut l, Tex::Cloth, [0.0, 0.61, -0.7], Quat::from_rotation_x(-0.75), [0.32, 0.04, 0.4], c);
    for (x, z) in [(-0.3, -0.3), (0.3, -0.3), (-0.3, 0.9), (0.3, 0.9)] { cube(&mut l, Tex::Wood, [x, 0.12, z], [0.04, 0.18, 0.04], TIMBER); }
    g.append(&l, at);
}

pub(super) fn beach_day() -> Geo {
    let mut g = Geo::new();
    for k in 0..5 {
        let (x, z) = (k as f32 * 3.0 - 6.0, 0.9 * (k as f32 * 2.0).sin());
        parasol(&mut g, put(x, 0.0, z, k as f32, 1.0), [CORAL, SEAFOAM, SUN, hex(0x3a78c0), hex(0xff8fb8)][k], Tex::Linen);
        lounger(&mut g, put(x + 0.9, 0.0, z + 0.3, 0.1 * k as f32, 1.0), PLAYER_COLORS[k]);
        cube(&mut g, Tex::Stripes, [x - 1.1, 0.05, z + 0.8], [0.45, 0.02, 0.95], Color::WHITE);
    }
    big(&mut g, Tex::Plain, [1.5, 0.45, 3.4], [0.45, 0.45, 0.45], SUN);
    g
}

pub(super) fn sand_castle() -> Geo {
    let mut g = Geo::new();
    let c = hex(0xf6d79a);
    g.tex(Tex::Sand).lathe(Vec3::ZERO, &[(5.4, -0.4), (4.6, 0.55), (3.9, 0.6), (0.0, 0.7)], 28, c);
    let tower = |g: &mut Geo, x: f32, z: f32, r: f32, h: f32| {
        g.tex(Tex::Sand).lathe(Vec3::new(x, 0.4, z), &[(r * 1.12, 0.0), (r, h), (r * 1.2, h + 0.1), (r * 1.2, h + 0.35), (0.0, h + 0.35)], 16, c);
        for (_, a, p) in around(7, r * 1.02) { g.tex(Tex::Sand).block_q(Vec3::new(x, h + 0.9, z) + p, Quat::from_rotation_y(-a), Vec3::new(0.12, 0.18, 0.16), c); }
    };
    for (x, z) in [(-2.5, -2.5), (2.5, -2.5), (-2.5, 2.5), (2.5, 2.5)] { tower(&mut g, x, z, 0.8, 1.9); }
    tower(&mut g, 0.0, -0.4, 1.35, 3.2);
    for (at, half) in [([0.0, 1.1, -2.5], [2.0, 0.85, 0.3]), ([0.0, 1.1, 2.5], [2.0, 0.85, 0.3]), ([-2.5, 1.1, 0.0], [0.3, 0.85, 2.0]), ([2.5, 1.1, 0.0], [0.3, 0.85, 2.0])] { cube(&mut g, Tex::Sand, at, half, c); }
    ball(&mut g, Tex::Plain, [0.0, 0.95, 2.8], [0.5, 0.75, 0.08], hex(0xa87a4a));
    pole(&mut g, Tex::Wood, [0.0, 3.8, -0.4], [0.0, 5.6, -0.4], 0.04, LIME);
    g.tex(Tex::Cloth).prism(&[Vec2::ZERO, Vec2::new(0.95, -0.3), Vec2::new(0.0, -0.6)], 0.03, xyz(0.03, 5.55, -0.4), CORAL);
    // Cubo y pala.
    g.tex(Tex::Plain).lathe(Vec3::new(4.8, 0.1, 2.6), &[(0.38, 0.0), (0.52, 0.85), (0.44, 0.85), (0.34, 0.2)], 16, hex(0x3a78c0));
    tilted(&mut g, Tex::Plain, [4.2, 0.55, 3.6], Quat::from_rotation_z(0.5), [0.05, 0.6, 0.05], SUN);
    g
}

pub(super) fn lifeguard() -> Geo {
    let mut g = Geo::new();
    for (x, z) in [(-1.2, -1.2), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2)] { pole(&mut g, Tex::Wood, [x * 1.25, -0.3, z * 1.25], [x, 2.4, z], 0.1, LIME); }
    cube(&mut g, Tex::Wood, [0.0, 2.4, 0.2], [1.6, 0.09, 1.7], TIMBER);
    cube(&mut g, Tex::Wood, [0.0, 3.4, -0.3], [1.15, 0.95, 1.0], hex(0xe4473a));
    cube(&mut g, Tex::Window, [0.0, 3.6, 0.72], [0.8, 0.42, 0.04], WARM);
    for s in [-1.0f32, 1.0] { tilted(&mut g, Tex::Wood, [s * 0.68, 4.62, -0.2], Quat::from_rotation_z(-s * 0.42), [0.85, 0.06, 1.35], LIME); }
    for k in 0..6 { cube(&mut g, Tex::Wood, [0.0, 0.3 + k as f32 * 0.4, 2.6 - k as f32 * 0.17], [0.5, 0.04, 0.12], TIMBER); }
    pole(&mut g, Tex::Wood, [1.4, 2.4, 1.6], [1.4, 5.6, 1.6], 0.045, LIME);
    g.tex(Tex::Cloth).block(Vec3::new(2.0, 5.2, 1.6), Vec3::new(0.6, 0.35, 0.02), SUN);
    g.tex(Tex::Plain).torus_oriented(Vec3::new(-1.2, 3.3, 0.2), Quat::from_rotation_z(PI / 2.0), 0.38, 0.11, hex(0xff7a4a));
    g
}

pub(super) fn surfboards() -> Geo {
    let mut g = Geo::new();
    for k in 0..7 {
        let (x, z) = (k as f32 * 1.1 - 3.3, 0.35 * (k as f32 * 2.3).sin());
        let c = PLAYER_COLORS[k % 8];
        let q = Quat::from_euler(EulerRot::YXZ, 0.3 * (dice(k) - 0.5), 0.12, 0.10 * (dice(k + 5) - 0.5));
        let mut b = Geo::new();
        b.tex(Tex::Plain).ellipsoid_res(Vec3::Y * 1.15, Vec3::new(0.30, 1.45, 0.05), c, 16, 14);
        b.block(Vec3::new(0.0, 1.15, 0.048), Vec3::new(0.05, 1.1, 0.008), LIME);
        b.block(Vec3::new(0.0, 1.6, 0.046), Vec3::new(0.24, 0.07, 0.01), lighten(c, 0.6));
        g.append(&b, Transform::from_xyz(x, -0.1, z).with_rotation(q));
    }
    g
}

// ---------------------------------------------------------------- Ruinas

const MARBLE: Color = hex(0xf6ead2);

/// Columna con basa y capitel; de lejos y de cerca, 200 triángulos.
fn column(h: f32) -> Geo {
    let mut g = Geo::new();
    cube(&mut g, Tex::Masonry, [0.0, 0.12, 0.0], [0.58, 0.14, 0.58], MARBLE);
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(0.52, 0.24), (0.52, 0.36), (0.42, 0.44), (0.36, h - 0.42), (0.52, h - 0.24)], 14, MARBLE);
    cube(&mut g, Tex::Masonry, [0.0, h - 0.13, 0.0], [0.58, 0.13, 0.58], MARBLE);
    g
}

pub(super) fn temple() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(6.8, -2.0), (6.8, 0.3), (6.3, 0.3), (6.3, 0.6), (5.8, 0.6), (5.8, 0.9), (0.0, 0.9)], 36, MARBLE);
    for (k, a, p) in around(10, 4.9) {
        let broken = k == 3 || k == 4;
        g.append(&column(if broken { 2.4 } else { 5.2 }), put(p.x, 0.9, p.z, a, 1.0));
        if !broken && k != 2 {
            let m = a + TAU / 20.0;
            g.tex(Tex::Masonry).block_q(Vec3::new(m.cos() * 4.75, 6.4, m.sin() * 4.75), Quat::from_rotation_y(-m), Vec3::new(0.5, 0.36, 1.62), MARBLE);
        }
    }
    // Media cúpula, abierta donde cayeron las columnas.
    g.tex(Tex::Concrete);
    for f in [0.0, 1.0] {
        let r = 5.3 - 0.35 * f;
        g.surface(26, 7, false, |u, w| {
            let u = if f > 0.0 { 1.0 - u } else { u };
            let (a, b) = (0.75 - u * 4.55, w * 1.35);
            Vec3::new(a.cos() * b.cos() * r, 6.7 + b.sin() * r * 0.62, a.sin() * b.cos() * r)
        }, |_, _| mix(MARBLE, CLAY, 0.15));
    }
    // La diosa y su ventilador.
    g.tex(Tex::Masonry).lathe(Vec3::Y * 0.9, &[(0.9, 0.0), (0.8, 0.9), (0.0, 0.95)], 16, MARBLE);
    g.tex(Tex::Concrete).lathe(Vec3::Y * 1.8, &[(0.55, 0.0), (0.34, 1.1), (0.4, 1.5), (0.0, 1.7)], 14, STONE);
    ball(&mut g, Tex::Concrete, [0.0, 3.75, 0.0], [0.27, 0.32, 0.27], STONE);
    for k in 0..3 { let q = Quat::from_rotation_z(k as f32 * TAU / 3.0); tilted(&mut g, Tex::Concrete, [(q * Vec3::Y * 0.4).x + 0.75, 3.2 + (q * Vec3::Y * 0.4).y, 0.4], q, [0.14, 0.34, 0.04], hex(0xe9b949)); }
    g
}

pub(super) fn arch() -> Geo {
    let mut g = Geo::new();
    for s in [-1.0, 1.0] {
        cube(&mut g, Tex::Masonry, [s * 3.6, 0.3, 0.0], [1.25, 1.3, 1.25], MARBLE);
        cube(&mut g, Tex::Masonry, [s * 3.6, 3.2, 0.0], [0.95, 2.2, 0.95], MARBLE);
    }
    for k in 0..11 {
        let a = (k as f32 + 0.5) / 11.0 * PI;
        g.tex(Tex::Masonry).stone(Vec3::new(a.cos() * 3.55, 5.2 + a.sin() * 3.3, 0.0), Quat::from_rotation_z(a), Vec3::new(0.95, 0.52, 0.9), 0.08, if k == 5 { CLAY } else { MARBLE });
    }
    cube(&mut g, Tex::Masonry, [-1.0, 9.75, 0.0], [2.4, 0.35, 1.0], MARBLE);
    for k in 0..7 { ball(&mut g, Tex::Leaf, [3.6 + 0.5 * (k as f32 * 2.0).sin(), 1.0 + k as f32 * 0.85, 0.95 * (k as f32 * 1.4).cos()], [0.6, 0.7, 0.45], LEAF); }
    g
}

pub(super) fn stone_head() -> Geo {
    let mut g = Geo::new();
    let c = hex(0xd6cab6);
    let mut h = Geo::new();
    h.tex(Tex::Rock).rounded_box(Vec3::Y * 2.6, Vec3::new(1.7, 3.0, 1.5), 0.8, c);
    h.rounded_box(Vec3::new(0.0, 4.4, 1.3), Vec3::new(1.55, 0.3, 0.45), 0.2, c);
    h.rounded_box(Vec3::new(0.0, 3.2, 1.75), Vec3::new(0.42, 0.95, 0.42), 0.25, c);
    for s in [-1.0f32, 1.0] {
        ball(&mut h, Tex::Basalt, [s * 0.85, 3.75, 1.42], [0.4, 0.22, 0.14], hex(0x6a5f66));
        h.tex(Tex::Rock).rounded_box(Vec3::new(s * 1.8, 3.1, 0.0), Vec3::new(0.2, 1.0, 0.5), 0.15, c);
        // Mofletes de aguantar la risa.
        ball(&mut h, Tex::Rock, [s * 0.95, 2.1, 1.45], [0.62, 0.55, 0.4], lighten(c, 0.1));
    }
    h.tex(Tex::Basalt).tube(&[[-0.75, 1.75, 1.62], [-0.35, 1.5, 1.72], [0.35, 1.5, 1.72], [0.75, 1.75, 1.62]].map(v), 0.09, hex(0x6a5f66));
    g.append(&h, Transform::from_xyz(0.0, -0.5, 0.0).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.0, -0.10, 0.07)));
    g.tex(Tex::Leaf).ellipsoid_res(Vec3::new(-0.2, 5.1, 0.0), Vec3::new(1.4, 0.4, 1.2), LEAF, 14, 8);
    g
}

pub(super) fn sundial() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(3.6, -0.6), (3.6, 0.35), (3.4, 0.42), (0.0, 0.42)], 36, MARBLE);
    for k in 0..12 {
        let q = Quat::from_rotation_y(k as f32 / 12.0 * TAU);
        g.tex(Tex::Plain).block_q(q * Vec3::new(0.0, 0.43, 2.85), q, Vec3::new(0.09, 0.02, if k % 3 == 0 { 0.42 } else { 0.24 }), if k % 3 == 0 { CORAL } else { IRON });
    }
    g.tex(Tex::Metal).prism(&[Vec2::new(0.0, 0.0), Vec2::new(2.2, 0.0), Vec2::new(0.0, 2.6)], 0.14, Transform::from_xyz(0.0, 0.42, 0.9).with_rotation(Quat::from_rotation_y(PI / 2.0)), hex(0xe9b949));
    g
}

pub(super) fn amphitheatre() -> Geo {
    let mut g = Geo::new();
    for r in 0..4 {
        let (d, y) = (4.2 + r as f32 * 1.25, 0.1 + r as f32 * 0.55);
        for k in 0..14 {
            let a = (k as f32 + 0.5) / 14.0 * PI + PI;
            if r == 3 && [3, 4, 10].contains(&k) { continue }
            g.tex(Tex::Masonry).block_q(Vec3::new(a.cos() * d, y, a.sin() * d), Quat::from_rotation_y(-a), Vec3::new(0.62, 0.4, d * PI / 28.0 * 0.98), if (k + r) % 5 == 0 { darken(MARBLE, 0.08) } else { MARBLE });
        }
    }
    g.tex(Tex::Tiles).lathe(Vec3::ZERO, &[(3.5, -0.4), (3.5, 0.2), (0.0, 0.22)], 28, hex(0xe8c9a0));
    // El público.
    for k in 0..6 {
        let a = PI + 0.4 + 0.42 * k as f32;
        let r = k % 3;
        let (d, y) = (4.2 + r as f32 * 1.25, 0.56 + r as f32 * 0.55);
        let mut l = Geo::new();
        ball(&mut l, Tex::Tiles, [0.0, 0.1, 0.0], [0.12, 0.09, 0.32], hex(0x7ab84a));
        ball(&mut l, Tex::Tiles, [0.0, 0.2, 0.36], [0.1, 0.09, 0.14], hex(0x8fcc55));
        cord(&mut l, Tex::Tiles, &[[0.0, 0.08, -0.25], [0.1, 0.05, -0.55], [-0.05, 0.05, -0.8]], 0.06, 0.012, hex(0x7ab84a));
        g.append(&l, put(a.cos() * d, y, a.sin() * d, -a - PI / 2.0, 1.2));
    }
    g
}

// ---------------------------------------------------------------- Polideportivo y este

pub(super) fn colossus() -> Geo {
    let mut g = Geo::new();
    cube(&mut g, Tex::Masonry, [0.0, 0.9, 0.0], [1.9, 1.3, 1.9], STONE);
    cube(&mut g, Tex::Masonry, [0.0, 2.3, 0.0], [2.1, 0.16, 2.1], STONE);
    let c = hex(0xd9a441);
    let mut limb = |a: [f32; 3], b: [f32; 3], r0: f32, r1: f32| { g.tex(Tex::Metal).capsule(v(a), v(b), r0, r1, c); };
    limb([-0.5, 2.6, 0.7], [-0.55, 4.0, 0.95], 0.26, 0.34);
    limb([-0.55, 4.0, 0.95], [-0.1, 5.2, 0.0], 0.34, 0.45);
    limb([0.75, 2.6, -1.0], [0.6, 3.9, -0.35], 0.26, 0.33);
    limb([0.6, 3.9, -0.35], [0.1, 5.2, 0.0], 0.33, 0.45);
    limb([0.0, 5.2, 0.0], [0.15, 6.9, 0.45], 0.52, 0.66);
    limb([0.55, 7.1, 0.35], [1.7, 7.4, -0.55], 0.27, 0.22);
    limb([1.7, 7.4, -0.55], [2.3, 8.4, -1.3], 0.22, 0.18);
    limb([-0.3, 7.0, 0.6], [-0.9, 5.9, 1.3], 0.26, 0.2);
    limb([-0.9, 5.9, 1.3], [-0.3, 5.0, 1.5], 0.2, 0.16);
    ball(&mut g, Tex::Metal, [0.05, 7.95, 0.6], [0.42, 0.5, 0.45], c);
    ball(&mut g, Tex::Metal, [0.05, 8.2, 0.5], [0.46, 0.3, 0.48], darken(c, 0.25));
    g.append(Geo::new().tex(Tex::Metal).lathe(Vec3::ZERO, &[(0.0, -0.13), (0.55, -0.08), (0.7, 0.0), (0.55, 0.08), (0.0, 0.13)], 20, hex(0xf2cf74)), Transform::from_xyz(2.5, 8.75, -1.45).with_rotation(Quat::from_rotation_z(0.9)));
    g
}

pub(super) fn playground() -> Geo {
    let mut g = Geo::new();
    // Tobogán.
    for (x, z) in [(-3.5, -0.6), (-2.3, -0.6), (-3.5, 0.6), (-2.3, 0.6)] { pole(&mut g, Tex::Metal, [x, 0.0, z], [x, 3.4, z], 0.07, SEAFOAM); }
    cube(&mut g, Tex::Wood, [-2.9, 2.0, 0.0], [0.65, 0.07, 0.65], TIMBER);
    g.append(Geo::new().tex(Tex::Stripes).lathe(Vec3::ZERO, &[(1.2, 0.0), (0.0, 1.0)], 4, Color::WHITE), Transform::from_xyz(-2.9, 3.4, 0.0).with_rotation(Quat::from_rotation_y(PI / 4.0)));
    g.tex(Tex::Plain).surface(6, 12, false, |u, w| { let a = PI + u * PI; let k = w * w * (3.0 - 2.0 * w); Vec3::new(-2.9 + 0.5 * -a.cos(), 2.2 - 1.95 * k + 0.32 * (a.sin() + 0.6).max(0.0) + 0.2 * a.sin().abs().mul_add(-1.0, 1.0), 0.6 + 3.6 * w) }, |_, _| CORAL);
    for k in 0..6 { cube(&mut g, Tex::Metal, [-2.9, 0.3 + 0.32 * k as f32, -0.75], [0.45, 0.035, 0.035], SUN); }
    // Columpios.
    for x in [0.4, 4.6] { for z in [-1.0, 1.0] { pole(&mut g, Tex::Metal, [x, 0.0, z], [x, 3.0, 0.0], 0.07, SUN); } }
    pole(&mut g, Tex::Metal, [0.2, 3.0, 0.0], [4.8, 3.0, 0.0], 0.08, SUN);
    for (k, x) in [1.5f32, 3.4].into_iter().enumerate() {
        let swing = [0.35f32, -0.25][k];
        let (dy, dz) = (2.3 * swing.cos(), 2.3 * swing.sin());
        for s in [-0.3, 0.3] { pole(&mut g, Tex::Metal, [x + s, 3.0, 0.0], [x + s, 3.0 - dy, dz], 0.02, IRON); }
        tilted(&mut g, Tex::Wood, [x, 3.0 - dy, dz], Quat::from_rotation_x(-swing), [0.36, 0.04, 0.16], CORAL);
    }
    // Balancín.
    cube(&mut g, Tex::Metal, [0.5, 0.35, 4.0], [0.12, 0.4, 0.25], IRON);
    tilted(&mut g, Tex::Wood, [0.5, 0.75, 4.0], Quat::from_rotation_z(0.2), [2.0, 0.06, 0.18], SEAFOAM);
    g
}

pub(super) fn stork_nest() -> Geo {
    let mut g = Geo::new();
    pole(&mut g, Tex::Wood, [0.0, -0.4, 0.0], [0.0, 8.4, 0.0], 0.16, TIMBER);
    for k in 0..26 {
        let a = k as f32 * 2.4;
        tilted(&mut g, Tex::Bark, [a.cos() * 0.85, 8.5 + 0.13 * (k % 4) as f32, a.sin() * 0.85], Quat::from_rotation_y(-a + 0.4) * Quat::from_rotation_x(0.2), [0.05, 0.05, 0.75], mix(hex(0x9a7350), hex(0xc7a172), dice(k)));
    }
    for (x, s) in [(-0.3, 1.0f32), (0.45, -0.8)] {
        for d in [-0.1, 0.1] { pole(&mut g, Tex::Plain, [x + d, 8.7, 0.0], [x + d, 9.6, 0.0], 0.025, CORAL); }
        ball(&mut g, Tex::Plain, [x, 9.85, 0.0], [0.27, 0.27, 0.48], Color::WHITE);
        ball(&mut g, Tex::Plain, [x, 9.85, -0.4 * s], [0.2, 0.15, 0.3], COAL);
        cord(&mut g, Tex::Plain, &[[x, 10.0, 0.3 * s], [x, 10.5, 0.5 * s], [x, 10.85, 0.45 * s]], 0.07, 0.07, Color::WHITE);
        ball(&mut g, Tex::Plain, [x, 10.95, 0.5 * s], [0.13, 0.13, 0.15], Color::WHITE);
        cord(&mut g, Tex::Plain, &[[x, 10.93, 0.6 * s], [x, 10.85, 1.15 * s]], 0.05, 0.01, CORAL);
    }
    g
}

/// Globo aerostático con cesta para dos, de unos 12 m de alto.
pub fn hot_air_balloon(colors: [Color; 2]) -> Geo {
    let mut g = Geo::new();
    let mut top = Geo::new();
    envelope(&mut top, [colors[0], colors[1], colors[0], colors[1]]);
    g.append(&top, Transform::from_xyz(0.0, 1.8, 0.0).with_scale(Vec3::splat(0.5)));
    // La cesta es más ancha y baja que la del otro: que se vea a los pasajeros.
    for (x, z) in [(-1.15, -0.65), (1.15, -0.65), (-1.15, 0.65), (1.15, 0.65)] { pole(&mut g, Tex::Linen, [x, 0.9, z], [x * 0.5, 3.6, z * 0.6], 0.025, IRON); }
    g.tex(Tex::Thatch).rounded_box(Vec3::Y * 0.42, Vec3::new(1.2, 0.52, 0.7), 0.14, TIMBER);
    g.tex(Tex::Leather).rounded_box(Vec3::Y * 0.96, Vec3::new(1.27, 0.08, 0.77), 0.07, hex(0x8a5a3c));
    g
}

/// La lona, a gajos, con la boca a 3,4 m.
fn envelope(g: &mut Geo, colors: [Color; 4]) {
    const N: usize = 16;
    let shape = |w: f32| { let a = w * PI; (7.0 * a.sin().max(0.0).powf(0.85) * (0.72 + 0.28 * w).min(1.0) + 0.9 * (1.0 - w).powi(4), 8.0 - 8.3 * a.cos()) };
    for k in 0..N {
        let c = colors[k % 4];
        g.tex(Tex::Linen).surface(3, 16, false, |u, w| {
            let a = -(k as f32 + u) / N as f32 * TAU;
            let (r, y) = shape(w);
            let r = r * (1.0 + 0.035 * (u * PI).sin());
            Vec3::new(a.cos() * r, y + 3.4, a.sin() * r)
        }, move |_, _| c);
    }
}

pub(super) fn balloon() -> Geo {
    let mut g = Geo::new();
    envelope(&mut g, [CORAL, LIME, SUN, LIME]);
    for (_, a, _) in around(4, 1.0) { pole(&mut g, Tex::Linen, [a.cos() * 0.8, 1.0, a.sin() * 0.8], [a.cos() * 0.95, 3.6, a.sin() * 0.95], 0.03, IRON); }
    g.tex(Tex::Thatch).rounded_box(Vec3::Y * 0.4, Vec3::new(0.85, 0.65, 0.85), 0.15, TIMBER);
    g.tex(Tex::Leather).rounded_box(Vec3::Y * 1.05, Vec3::new(0.92, 0.09, 0.92), 0.08, hex(0x8a5a3c));
    g.tex(Tex::Lamp).lathe(Vec3::Y * 2.6, &[(0.16, 0.0), (0.2, 0.3), (0.0, 0.95)], 8, hex(0xffa53a));
    g
}

pub(super) fn kites(kit: &mut Kit) -> Vec<Entity> {
    let toy = kit.mats.toy.clone();
    (0..6).map(|k| {
        let mesh = kit.cached_kind("cometa", k, || {
            let (a, b) = (PLAYER_COLORS[k], PLAYER_COLORS[(k + 3) % 8]);
            let mut g = Geo::new();
            g.tex(Tex::Linen);
            let p = [[0.0f32, 1.5], [0.95, 0.4], [0.0, -1.4], [-0.95, 0.4]].map(Vec2::from);
            for i in 0..4 { g.prism(&[Vec2::new(0.0, 0.4), p[i], p[(i + 1) % 4]], 0.04, Transform::IDENTITY, if i % 2 == 0 { a } else { b }); }
            let tail: Vec<Vec3> = (0..=10).map(|i| { let t = i as f32 / 10.0; Vec3::new(0.35 * (t * 9.0).sin(), -1.4 - 3.4 * t, 0.3 * t) }).collect();
            g.tex(Tex::Plain).tube(&tail, 0.025, LIME);
            for (i, q) in tail.iter().enumerate().skip(1).step_by(2) { g.tex(Tex::Cloth).block_q(*q, Quat::from_rotation_z(0.6 + i as f32), Vec3::new(0.26, 0.08, 0.02), PLAYER_COLORS[(k + i) % 8]); }
            g
        });
        let c = Vec3::new((k as f32 - 2.5) * 6.0, 18.0 + 16.0 * dice(k + 3), 9.0 * (dice(k) - 0.5));
        let base = Quat::from_rotation_y(0.8) * Quat::from_rotation_x(-0.45);
        kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_translation(c).with_rotation(base).with_scale(Vec3::splat(1.5)), Sway { base, axis: Vec3::Z, amp: 0.30, speed: 1.3 + 0.5 * dice(k + 8), phase: k as f32 })).id()
    }).collect()
}

pub(super) fn camper() -> Geo {
    let mut g = Geo::new();
    wheels(&mut g, 0.9, 1.35, 0.38);
    g.tex(Tex::Plain).rounded_box(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.98, 0.52, 2.25), 0.25, hex(0x49b5a8));
    g.rounded_box(Vec3::new(0.0, 1.75, 0.05), Vec3::new(0.94, 0.62, 2.1), 0.32, LIME);
    g.tex(Tex::Window);
    for s in [-1.0, 1.0] { for z in [-1.3, -0.3, 0.7, 1.55] { g.block(Vec3::new(s * 0.93, 1.85, z), Vec3::new(0.03, 0.27, 0.36), WARM); } }
    for s in [-1.0, 1.0] { g.block(Vec3::new(s * 0.42, 1.85, -2.03), Vec3::new(0.36, 0.3, 0.05), WARM); }
    for s in [-1.0, 1.0] { ball(&mut g, Tex::Dusk, [s * 0.62, 1.05, -2.22], [0.18, 0.18, 0.07], hex(0xfff0c8)); }
    cube(&mut g, Tex::Metal, [0.0, 0.62, -2.28], [0.95, 0.09, 0.07], LIME);
    cube(&mut g, Tex::Metal, [0.0, 0.62, 2.28], [0.95, 0.09, 0.07], LIME);
    // Tablas en la baca, toldo y silla.
    for (k, x) in [-0.35, 0.3].into_iter().enumerate() { ball(&mut g, Tex::Plain, [x, 2.5, 0.0], [0.28, 0.06, 1.5], [CORAL, SUN][k]); }
    tilted(&mut g, Tex::Stripes, [1.9, 2.15, 0.2], Quat::from_rotation_z(-0.14), [1.0, 0.03, 1.4], Color::WHITE);
    for z in [-1.1, 1.5] { pole(&mut g, Tex::Metal, [2.8, 0.0, z], [2.8, 2.02, z], 0.03, IRON); }
    lounger(&mut g, put(2.1, 0.0, 0.3, 0.5, 0.9), SEAFOAM);
    g
}

pub(super) fn sunset_bench() -> Geo {
    let mut g = Geo::new();
    g.append(&decor::bench(), put(0.0, 0.0, 0.0, 0.0, 1.25));
    // Dos gaviotas muy juntas.
    for (s, c) in [(-1.0f32, Color::WHITE), (1.0, hex(0xe6edf4))] {
        ball(&mut g, Tex::Plain, [s * 0.2, 0.86, 0.0], [0.15, 0.2, 0.26], c);
        ball(&mut g, Tex::Plain, [s * 0.15, 1.14, 0.12], [0.11, 0.11, 0.12], Color::WHITE);
        ball(&mut g, Tex::Plain, [s * 0.15, 1.12, 0.27], [0.035, 0.03, 0.08], hex(0xffa53a));
    }
    g
}

pub(super) fn sunflowers() -> Geo {
    let mut g = Geo::new();
    for i in 0..9 {
        for j in 0..9 {
            let k = i * 9 + j;
            let (x, z) = (i as f32 * 2.1 - 8.4 + 0.5 * dice(k), j as f32 * 2.1 - 8.4 + 0.5 * dice(k + 90));
            if x * x + z * z > 86.0 { continue }
            let h = 1.7 + 0.5 * dice(k + 40);
            g.tex(Tex::Leaf).lathe(Vec3::new(x, -0.3, z), &[(0.05, 0.0), (0.04, h + 0.25)], 5, hex(0x6aa83c));
            for s in [-1.0f32, 1.0] { g.ellipsoid_res(Vec3::new(x + s * 0.26, h * 0.5, z), Vec3::new(0.27, 0.05, 0.14), hex(0x6aa83c), 5, 3); }
            let q = Quat::from_euler(EulerRot::YXZ, 0.65, 0.35 + 0.1 * dice(k), 0.0);
            let mut f = Geo::new();
            let rim: Vec<Vec3> = (0..16).map(|p| { let a = p as f32 / 16.0 * TAU; (Vec2::from_angle(a) * if p % 2 == 0 { 0.44 } else { 0.27 }).extend(0.0) }).collect();
            f.tex(Tex::Plain).fan(Vec3::Z * 0.03, &rim, |_| Vec3::Z, SUN);
            let back: Vec<Vec3> = rim.iter().rev().copied().collect();
            f.fan(Vec3::NEG_Z * 0.04, &back, |_| Vec3::NEG_Z, hex(0x8ab84a));
            f.ellipsoid_res(Vec3::Z * 0.04, Vec3::new(0.18, 0.18, 0.06), hex(0x7a4a2a), 9, 5);
            g.append(&f, Transform::from_xyz(x, h, z).with_rotation(q));
        }
    }
    g
}

/// Juncos de la charca.
fn reeds(c: Color, k: usize) -> Geo {
    let mut g = Geo::new();
    for i in 0..7 {
        let (a, h) = ((i + k) as f32 * 2.4, 0.25 + 0.2 * dice(i + k * 7));
        cord(&mut g, Tex::Leaf, &[[a.cos() * 0.06, -0.05, a.sin() * 0.06], [a.cos() * 0.10, h * 0.6, a.sin() * 0.10], [a.cos() * 0.19, h, a.sin() * 0.19]], 0.014, 0.003, c);
    }
    g
}

pub(super) fn flamingos() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Plain).lathe(Vec3::ZERO, &[(7.6, 0.10), (4.0, 0.14), (0.0, 0.15)], 32, hex(0x55b8c8));
    for (k, a, p) in around(18, 7.8) { if k % 2 == 0 { g.append(&props::rock(hex(0xd8ccba), k as f32), put(p.x, 0.05, p.z, a, 1.8 + dice(k))); } else { g.append(&reeds(hex(0x8cc84a), k), put(p.x, 0.0, p.z, a, 2.4)); } }
    for k in 0..7 {
        let a = k as f32 * 2.4;
        let r = 1.3 + 1.6 * (k as f32).sqrt();
        let mut f = Geo::new();
        let c = mix(hex(0xff7fa0), hex(0xffa8b8), dice(k));
        pole(&mut f, Tex::Plain, [0.0, 0.0, 0.0], [0.0, 1.15, 0.0], 0.03, hex(0xf06080));
        cord(&mut f, Tex::Plain, &[[0.0, 1.1, 0.06], [0.0, 0.75, 0.22], [0.0, 1.02, 0.0]], 0.03, 0.03, hex(0xf06080));
        ball(&mut f, Tex::Plain, [0.0, 1.35, 0.0], [0.24, 0.26, 0.42], c);
        cord(&mut f, Tex::Plain, &[[0.0, 1.45, 0.3], [0.0, 1.75, 0.55], [0.0, 2.1, 0.4], [0.0, 2.35, 0.5], [0.0, 2.3, 0.7]], 0.07, 0.06, c);
        ball(&mut f, Tex::Plain, [0.0, 2.3, 0.72], [0.1, 0.1, 0.13], c);
        cord(&mut f, Tex::Plain, &[[0.0, 2.28, 0.82], [0.0, 2.15, 0.98]], 0.05, 0.02, COAL);
        g.append(&f, put(a.cos() * r, 0.05, a.sin() * r, a * 1.7, 0.95));
    }
    g
}

pub(super) fn hammock() -> Geo {
    let mut g = Geo::new();
    for x in [-2.4, 2.4] { pole(&mut g, Tex::Bark, [x * 1.12, -0.4, 0.0], [x, 2.6, 0.0], 0.13, hex(0xc79a68)); ball(&mut g, Tex::Leaf, [x, 2.8, 0.0], [0.7, 0.35, 0.7], LEAF); }
    let line = |t: f32| Vec3::new((t * 2.0 - 1.0) * 2.35, 1.75 - 1.05 * (1.0 - (t * 2.0 - 1.0).powi(2)), 0.0);
    for f in [0.0, 1.0] {
        g.tex(Tex::Stripes).surface(16, 6, false, |u, w| {
            let w = if f > 0.0 { 1.0 - w } else { w };
            let (t, x) = (0.14 + 0.72 * u, (w - 0.5) * 2.0);
            line(t) + Vec3::new(0.0, 0.18 * x * x, x * 0.55 * (u * PI).sin().max(0.15))
        }, |_, _| Color::WHITE);
    }
    for t in [0.0, 1.0f32] { let (a, b) = (line(t), line(0.14 + 0.72 * t)); pole(&mut g, Tex::Linen, a.to_array(), b.to_array(), 0.03, LIME); }
    g.append(Geo::new().tex(Tex::Wood).lathe(Vec3::ZERO, &[(0.3, 0.0), (0.3, 0.5), (0.0, 0.52)], 12, TIMBER), xyz(0.4, 0.0, 1.3));
    ball(&mut g, Tex::Bark, [0.4, 0.66, 1.3], [0.17, 0.16, 0.17], hex(0x8a5a34));
    g
}

// ---------------------------------------------------------------- Mar abierto

pub(super) fn shipwreck() -> Geo {
    let mut g = Geo::new();
    let mut h = Geo::new();
    hull(&mut h, 22.0, 6.4, 2.6, hex(0x9a6f4c), hex(0x7d5638));
    for (z, tall) in [(-4.0f32, 8.0f32), (3.5, 5.0)] {
        pole(&mut h, Tex::Wood, [0.0, 0.5, z], [0.3, tall + 1.0, z + 0.5], 0.26, hex(0xa57c56));
        cube(&mut h, Tex::Wood, [0.25, tall * 0.72, z + 0.3], [2.6, 0.13, 0.13], hex(0xa57c56));
        h.tex(Tex::Linen);
        for f in [1.0f32, -1.0] { h.surface(8, 6, false, |u, w| { let u = if f > 0.0 { u } else { 1.0 - u }; Vec3::new((u - 0.5) * 4.6 + 0.25, tall * 0.70 - (1.0 - w) * 2.6 * (0.75 + 0.35 * (u * 13.0).sin().abs()), z + 0.35 + f * 0.02 + 0.5 * (u * PI).sin() * (1.0 - w)) }, |_, _| hex(0xe6dcc6)); }
    }
    cube(&mut h, Tex::Wood, [0.0, 2.3, 8.0], [2.2, 1.2, 2.2], hex(0x9a6f4c));
    for x in [-1.1, 1.1] { cube(&mut h, Tex::Window, [x, 2.5, 10.24], [0.5, 0.4, 0.06], WARM); }
    for k in 0..14 { let q = Quat::from_rotation_z(0.1 * (dice(k) - 0.5)); h.tex(Tex::Wood).block_q(Vec3::new(0.0, 1.25, -7.0 + k as f32 * 0.98), q, Vec3::new(2.4 - 0.08 * (k as f32 - 7.0).abs(), 0.05, 0.42), if dice(k + 9) > 0.2 { hex(0xb98d62) } else { hex(0x5d4532) }); }
    g.append(&h, Transform::from_xyz(0.0, 0.3, 0.0).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.0, 0.20, 0.34)));
    for k in 0..6 { g.append(&props::rock(hex(0xb9a99a), k as f32), put(-5.0 + 2.2 * k as f32, -0.6, -6.0 + 2.4 * (k % 3) as f32, k as f32, 5.0)); }
    g
}

/// Cofre entornado, rebosante.
fn chest() -> Geo {
    let mut g = Geo::new();
    cube(&mut g, Tex::Wood, [0.0, 0.25, 0.0], [0.5, 0.25, 0.32], hex(0xa8683a));
    tilted(&mut g, Tex::Wood, [0.0, 0.68, -0.3], Quat::from_rotation_x(-0.7), [0.5, 0.1, 0.32], hex(0xa8683a));
    for x in [-0.42, 0.42] { cube(&mut g, Tex::Metal, [x, 0.25, 0.0], [0.05, 0.26, 0.335], hex(0xe9b949)); }
    cube(&mut g, Tex::Metal, [0.0, 0.36, 0.33], [0.08, 0.1, 0.02], hex(0xe9b949));
    for k in 0..22 { let a = k as f32 * 2.4; let r = 0.075 * (k as f32).sqrt(); ball(&mut g, Tex::Metal, [a.cos() * r, 0.52 + 0.05 * dice(k), a.sin() * r * 0.65], [0.07, 0.03, 0.07], SUN); }
    g
}

fn barrel() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Wood).lathe(Vec3::ZERO, &[(0.3, 0.0), (0.4, 0.3), (0.4, 0.6), (0.3, 0.9), (0.0, 0.9)], 14, TIMBER);
    for y in [0.16, 0.72] { g.tex(Tex::Metal).lathe(Vec3::Y * y, &[(0.375, -0.035), (0.385, 0.035)], 14, IRON); }
    g
}

pub(super) fn treasure() -> Geo {
    let mut g = Geo::new();
    for s in [-1.0f32, 1.0] { tilted(&mut g, Tex::Plain, [0.0, 0.12, 0.0], Quat::from_rotation_y(s * PI / 4.0), [0.42, 0.10, 2.8], hex(0xe4303a)); }
    g.append(&chest(), put(2.8, 0.1, -2.2, -0.6, 2.0));
    g.append(&barrel(), put(-3.0, 0.0, -2.4, 0.4, 1.3));
    pole(&mut g, Tex::Wood, [-2.6, -0.3, 2.4], [-2.4, 3.2, 2.4], 0.07, TIMBER);
    for (k, y) in [2.7, 2.1].into_iter().enumerate() { tilted(&mut g, Tex::Wood, [-2.2, y, 2.5], Quat::from_rotation_y(0.4 - k as f32), [0.85, 0.2, 0.05], lighten(TIMBER, 0.2)); }
    tilted(&mut g, Tex::Wood, [1.3, 0.8, 2.0], Quat::from_rotation_z(0.35), [0.05, 0.9, 0.05], TIMBER);
    ball(&mut g, Tex::Metal, [1.0, 1.7, 2.0], [0.24, 0.34, 0.06], IRON);
    g
}

pub(super) fn lonely_isle() -> Geo {
    let mut g = Geo::new();
    lounger(&mut g, put(1.6, 0.0, 1.0, 0.4, 1.3), CORAL);
    parasol(&mut g, put(0.2, 0.0, 0.4, 0.0, 1.1), SUN, Tex::Linen);
    cube(&mut g, Tex::Wood, [-2.8, 1.4, -1.0], [0.07, 1.6, 0.07], TIMBER);
    tilted(&mut g, Tex::Wood, [-2.8, 2.6, -0.9], Quat::from_rotation_z(0.08), [1.0, 0.35, 0.05], LIME);
    // Botella con mensaje.
    let mut b = Geo::new();
    b.tex(Tex::Plain).lathe(Vec3::ZERO, &[(0.2, 0.0), (0.2, 0.5), (0.07, 0.7), (0.07, 0.9), (0.0, 0.9)], 12, hex(0x7ed0a8));
    b.tex(Tex::Wood).lathe(Vec3::Y * 0.88, &[(0.06, 0.0), (0.06, 0.13), (0.0, 0.13)], 8, TIMBER);
    g.append(&b, Transform::from_xyz(3.2, 0.12, 3.0).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.6, 1.35, 0.0)));
    g
}

pub(super) fn seals() -> Geo {
    let mut g = Geo::new();
    for k in 0..7 { let a = k as f32 * 2.4; let r = 2.2 * (k as f32).sqrt(); g.append(&props::rock(hex(0x9a9298), k as f32), put(a.cos() * r, -0.5, a.sin() * r, a, 9.0)); }
    for (k, (x, z, y)) in [(0.0, 0.0, 2.2), (3.2, 1.6, 1.6), (-3.2, -1.2, 1.8), (0.8, 4.2, 1.5)].into_iter().enumerate() {
        let c = [hex(0x8a93a6), hex(0xa89a8a), hex(0x76808f), hex(0xb9a898)][k];
        let mut f = Geo::new();
        f.tex(Tex::Skin).tube_tapered(&[[0.0, 0.3, -1.5], [0.0, 0.42, -0.6], [0.0, 0.55, 0.3], [0.0, 1.05, 0.95], [0.0, 1.45, 1.1]].map(v), |t| [0.14, 0.42, 0.5, 0.4, 0.3][(t * 4.0).round() as usize], c);
        ball(&mut f, Tex::Skin, [0.0, 1.5, 1.28], [0.28, 0.26, 0.33], c);
        eyes(&mut f, [0.0, 1.6, 1.52], 0.12, 0.06);
        ball(&mut f, Tex::Plain, [0.0, 1.47, 1.62], [0.07, 0.05, 0.05], COAL);
        for s in [-1.0f32, 1.0] { tilted(&mut f, Tex::Skin, [s * 0.6, 0.3, 0.55], Quat::from_rotation_z(-s * 0.4), [0.34, 0.05, 0.17], darken(c, 0.15)); tilted(&mut f, Tex::Skin, [s * 0.2, 0.3, -1.75], Quat::from_rotation_y(-s * 0.5), [0.12, 0.04, 0.3], darken(c, 0.15)); }
        g.append(&f, put(x, y, z, k as f32 * 1.9, 1.25));
    }
    g
}

pub(super) fn whale(kit: &mut Kit) -> Vec<Entity> {
    let mut g = Geo::new();
    let c = hex(0x3f6a96);
    g.tex(Tex::Skin).surface(26, 16, true, |u, w| {
        let d = sphere_dir(u, w);
        Vec3::new(d.x * 3.4, d.y * 2.7, d.z * 9.0) * Vec3::new(1.0 - 0.45 * d.z.max(0.0), 1.0 - 0.35 * d.z.max(0.0), 1.0)
    }, |_, n| if n.y < -0.35 { hex(0xe8eef2) } else { c });
    for s in [-1.0f32, 1.0] {
        ball(&mut g, Tex::Plain, [s * 2.95, 0.6, -4.6], [0.2, 0.26, 0.26], Color::WHITE);
        ball(&mut g, Tex::Plain, [s * 3.08, 0.6, -4.7], [0.11, 0.16, 0.16], COAL);
        // La cola, fuera del agua.
        tilted(&mut g, Tex::Skin, [s * 1.7, 4.3, 11.2], Quat::from_rotation_y(-s * 0.45) * Quat::from_rotation_z(s * 0.35), [1.9, 0.18, 0.85], c);
    }
    g.tex(Tex::Skin).tube_tapered(&[[0.0, 0.6, 7.0], [0.0, 1.6, 9.4], [0.0, 3.9, 10.9]].map(v), |t| 1.7 - 1.25 * t, c);
    let body = kit.toy(g, xyz(0.0, 0.7, 0.0));
    kit.commands.entity(body).insert(Sway { base: Quat::IDENTITY, axis: Vec3::X, amp: 0.05, speed: 0.6, phase: 0.0 });
    let mut all = vec![body];
    all.extend(plume(kit, 16, Vec3::new(0.0, 3.3, -3.6), Vec3::new(0.0, 11.0, -3.2), 0.5, 1.3, 2.4, Color::srgba(0.95, 0.98, 1.0, 0.45)));
    all
}

pub(super) fn dolphins(kit: &mut Kit) -> Vec<Entity> {
    let mesh = kit.cached("delfín", || {
        let mut g = Geo::new();
        let c = hex(0x6f9ac0);
        g.tex(Tex::Skin).surface(16, 12, true, |u, w| { let d = sphere_dir(u, w); let k = 1.0 - 0.55 * d.z.abs().powi(2); Vec3::new(d.x * 0.52 * k, d.y * 0.6 * k - 0.35 * d.z * d.z, d.z * 1.9) }, |_, n| if n.y < -0.3 { hex(0xeef3f6) } else { c });
        ball(&mut g, Tex::Skin, [0.0, -0.42, -1.95], [0.14, 0.11, 0.42], c);
        g.tex(Tex::Skin).prism(&[Vec2::new(0.0, 0.0), Vec2::new(0.75, 0.0), Vec2::new(0.8, 0.62)], 0.08, Transform::from_xyz(0.0, 0.42, -0.25).with_rotation(Quat::from_rotation_y(-PI / 2.0)), c);
        for s in [-1.0f32, 1.0] { tilted(&mut g, Tex::Skin, [s * 0.35, -0.45, 1.95], Quat::from_rotation_y(-s * 0.5), [0.42, 0.05, 0.18], c); tilted(&mut g, Tex::Skin, [s * 0.6, -0.25, -0.5], Quat::from_rotation_z(s * 0.5), [0.36, 0.05, 0.16], c); ball(&mut g, Tex::Plain, [s * 0.33, 0.0, -1.3], [0.06, 0.07, 0.07], COAL); }
        g
    });
    let toy = kit.mats.toy.clone();
    (0..5).map(|k| {
        let f = k as f32;
        kit.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(toy.clone()), Transform::default(), Leap { from: Vec3::new(f * 3.2 - 6.4, 0.0, 11.0 - f * 1.5), run: Vec3::NEG_Z * 26.0, height: 4.2 + 0.6 * dice(k), seconds: 3.4, phase: f * 0.13 })).id()
    }).collect()
}

pub(super) fn fishing_boat() -> Geo {
    let mut g = Geo::new();
    hull(&mut g, 9.5, 3.4, 1.25, hex(0x3a78c0), LIME);
    cube(&mut g, Tex::Wood, [0.0, 0.62, 0.0], [1.35, 0.06, 3.6], TIMBER);
    cube(&mut g, Tex::Wood, [0.0, 1.75, -1.3], [0.95, 1.1, 1.0], LIME);
    for (x, z, q) in [(0.0, -2.33, 0.0f32), (0.98, -1.3, PI / 2.0), (-0.98, -1.3, PI / 2.0)] { tilted(&mut g, Tex::Window, [x, 2.15, z], Quat::from_rotation_y(q), [0.6, 0.36, 0.05], WARM); }
    cube(&mut g, Tex::Wood, [0.0, 2.95, -1.3], [1.15, 0.09, 1.25], CORAL);
    pole(&mut g, Tex::Wood, [0.0, 0.6, 1.2], [0.0, 5.0, 1.2], 0.08, TIMBER);
    pole(&mut g, Tex::Wood, [0.0, 1.6, 1.2], [0.0, 4.3, 4.6], 0.06, TIMBER);
    ball(&mut g, Tex::Dusk, [0.0, 5.1, 1.2], [0.17, 0.2, 0.17], WARM);
    // Don Anzuelo, sentado a popa con su caña.
    ball(&mut g, Tex::Cloth, [0.35, 1.35, 3.3], [0.32, 0.45, 0.28], SUN);
    ball(&mut g, Tex::Skin, [0.35, 2.0, 3.3], [0.24, 0.26, 0.24], hex(0xf0b090));
    ball(&mut g, Tex::Hair, [0.35, 1.86, 3.45], [0.22, 0.18, 0.14], Color::WHITE);
    g.tex(Tex::Cloth).lathe(Vec3::new(0.35, 2.15, 3.3), &[(0.4, 0.0), (0.24, 0.06), (0.2, 0.26), (0.0, 0.3)], 12, SUN);
    pole(&mut g, Tex::Wood, [0.6, 1.4, 3.5], [1.6, 3.4, 6.2], 0.03, TIMBER);
    pole(&mut g, Tex::Plain, [1.6, 3.4, 6.2], [1.7, 0.0, 6.6], 0.012, LIME);
    g
}

pub(super) fn sea_arch() -> Geo {
    let mut g = Geo::new();
    let c = hex(0xf0dcc0);
    let spine = |t: f32| { let a = t * PI; Vec3::new(-a.cos() * 13.0, a.sin().max(0.0).powf(0.75) * 17.0 - 6.0, 2.0 * (t * 5.0).sin()) };
    g.tex(Tex::Rock).surface(18, 26, true, |u, w| {
        let (p, q) = (spine(w), (spine((w + 0.02).min(1.0)) - spine((w - 0.02).max(0.0))).normalize());
        let (n, b) = (q.cross(Vec3::Z).normalize(), Vec3::Z);
        let a = u * TAU;
        let r = 3.1 + 2.0 * (2.0 * w - 1.0).powi(4) + 0.8 * (w * 17.0 + a * 2.0).sin() + 0.5 * (a * 3.0 + w * 31.0).sin();
        p + (n * a.cos() + b * a.sin() * 1.15) * r
    }, |p, n| if n.y > 0.72 && p.y > 6.0 { hex(0x8fc85a) } else if p.y < 0.8 { darken(c, 0.4) } else { c });
    for k in 0..5 { g.append(&props::rock(c, k as f32), put(-18.0 + 8.0 * k as f32, -0.6, 7.0 * (k as f32 * 2.1).sin(), k as f32, 9.0)); }
    for k in 0..4 { ball(&mut g, Tex::Leaf, [-4.0 + 2.6 * k as f32, 14.2 - 0.3 * (k as f32 - 1.5).powi(2), 0.4], [1.7, 0.9, 1.6], LEAF); }
    g
}

pub(super) fn sheep_cloud() -> Geo {
    let mut g = Geo::new();
    for k in 0..34 {
        let y = 1.0 - 2.0 * (k as f32 + 0.5) / 34.0;
        let (r, a) = ((1.0 - y * y).sqrt(), k as f32 * 2.4);
        g.tex(Tex::Snow).ellipsoid_res(Vec3::new(a.cos() * r * 13.0, y * 7.0, a.sin() * r * 8.0), Vec3::splat(4.6), Color::WHITE, 12, 8);
    }
    ball(&mut g, Tex::Snow, [16.0, 4.0, 0.0], [4.4, 4.6, 3.8], hex(0x8f98b0));
    for s in [-1.0, 1.0] {
        ball(&mut g, Tex::Snow, [15.0, 6.6, s * 4.4], [1.2, 0.9, 2.2], hex(0x8f98b0));
        ball(&mut g, Tex::Plain, [19.6, 5.2, s * 1.6], [0.8, 1.1, 0.9], Color::WHITE);
        ball(&mut g, Tex::Plain, [20.2, 5.2, s * 1.5], [0.4, 0.6, 0.5], COAL);
        for x in [-7.0, 7.0] { ball(&mut g, Tex::Snow, [x, -8.4, s * 4.0], [1.7, 3.0, 1.7], hex(0xa8b2c8)); }
    }
    ball(&mut g, Tex::Snow, [14.6, 9.0, 0.0], [3.2, 2.6, 3.2], Color::WHITE);
    g
}
