//! El diamante de la isla: césped, tierra, bases, valla, gradas, banquillos, focos y marcador, y
//! las piezas sueltas del partido. El plato es el origen y el campo se abre hacia −Z.

use std::f32::consts::{FRAC_PI_4, PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::field::base;
use super::flight::{BASE, FENCE, HALF, MOUND, R, RISE, WALL, ZONE, fence};
use crate::avatar::{Action, Anim, AvatarSpec, Target};
use crate::booth::View;
use crate::decor::*;
use crate::gear::{self, Look, Piece};
use crate::geo::*;
use crate::kit::Kit;
use crate::play::replay::Recorded;
use crate::play::{crowd, fx};
use crate::props;
use crate::state::{Daytime, PLAYER_COLORS};
use crate::textures::Tex;

/// Los dos equipos: Olas y Soles.
pub const TEAMS: [&str; 2] = ["Olas", "Soles"];
pub const DYES: [Color; 2] = [hex(0x17a9b5), hex(0xf0653f)];
const OUTFIT: [u8; 2] = [6, 5];

const NAVY: Color = hex(0x1d3b53);
const CREAM: Color = hex(0xfbf3e2);
const DIRT: Color = hex(0xe3a878);
const GOLD: Color = hex(0xffc233);

/// Del borde de la línea de cal a la valla baja de las gradas.
const SIDE: f32 = 8.5;
/// Fondo, detrás de quien recibe.
const BACK: f32 = 6.4;

/// Un punto a lo largo de una línea de cal: `s` metros desde el plato y `out` hacia fuera.
fn along(side: f32, s: f32, out: f32) -> Vec3 {
    let k = std::f32::consts::FRAC_1_SQRT_2;
    Vec3::new(side * (s + out) * k, 0.0, (out - s) * k)
}

/// Hasta dónde llega el terreno en cada dirección.
fn edge(a: f32) -> f32 {
    let b = a.abs();
    if b <= FRAC_PI_4 {
        return fence(a);
    }
    let side = SIDE / (b - FRAC_PI_4).sin().max(1e-3);
    let back = if b > PI / 2.0 { BACK / -b.cos().min(-1e-3) } else { f32::MAX };
    side.min(back).min(FENCE[0])
}

fn polar(a: f32, r: f32, y: f32) -> Vec3 {
    Vec3::new(a.sin() * r, y, -a.cos() * r)
}

fn turf(kit: &mut Kit, kids: &mut Vec<Entity>) {
    // Césped hasta la valla, y una franja de tierra delante de ella.
    let mut g = Geo::new();
    g.tex(Tex::Lawn).surface(120, 9, true, |u, v| { let a = (u * 2.0 - 1.0) * PI; polar(a, edge(a) * v.max(0.001), 0.0) }, |_, _| hex(0xf3fff0));
    g.tex(Tex::Clay).surface(120, 1, true, |u, v| { let a = (u * 2.0 - 1.0) * PI; let e = edge(a); polar(a, e - (e * 0.3).min(2.8) * (1.0 - v), 0.010) }, |_, _| DIRT);
    kids.push(kit.toy(g, Transform::IDENTITY));
    let mut g = Geo::new();
    // Tierra del cuadro: un gran arco con centro en el montículo.
    let arc = |a: f32| MOUND * a.cos() + (21.0f32.powi(2) - (MOUND * a.sin()).powi(2)).sqrt();
    let wide = FRAC_PI_4 + 0.075;
    g.tex(Tex::Clay).surface(48, 5, false, |u, v| { let a = (u * 2.0 - 1.0) * wide; polar(a, arc(a) * v.max(0.001), 0.018) }, |_, _| DIRT);
    let round = |g: &mut Geo, c: Vec3, r: f32, y: f32| { g.fan(c.with_y(y), &(0..=40).map(|k| { let a = k as f32 / 40.0 * TAU; c.with_y(y) + Vec3::new(a.sin(), 0.0, a.cos()) * r }).collect::<Vec<_>>(), |_| Vec3::Y, DIRT); };
    round(&mut g, Vec3::new(0.0, 0.0, -0.3), 3.6, 0.022);
    // El césped de dentro, con las esquinas comidas por las bases.
    let c = Vec3::new(0.0, 0.026, -BASE * std::f32::consts::FRAC_1_SQRT_2);
    let half = 11.6;
    let rim: Vec<Vec3> = (0..=48).map(|k| {
        let a = k as f32 / 48.0 * TAU;
        // Un rombo de lados rectos y puntas romas.
        let r = half / (a.sin().abs() + a.cos().abs());
        c + Vec3::new(a.sin(), 0.0, a.cos()) * r.min(half * 0.90)
    }).collect();
    g.tex(Tex::Green).fan(c, &rim, |_| Vec3::Y, hex(0x9fe07a));
    // Senda del plato al montículo, y el montículo.
    g.tex(Tex::Clay).slat(Vec3::new(0.0, 0.027, -MOUND * 0.5), Vec3::new(0.75, 0.004, MOUND * 0.32), DIRT);
    g.lathe(Vec3::new(0.0, 0.02, -MOUND), &[(3.0, 0.0), (2.6, 0.03), (1.5, RISE - 0.05), (1.0, RISE - 0.02), (0.0, RISE - 0.02)], 40, lighten(DIRT, 0.06));
    // Cal: líneas de falta, cajas de bateo y la del que recibe.
    g.tex(Tex::Plain);
    for s in [-1.0f32, 1.0] {
        let q = Quat::from_rotation_y(-s * FRAC_PI_4);
        g.slat_q(along(s, (FENCE[0] + 1.6) / 2.0, 0.0).with_y(0.034), q, Vec3::new(0.06, 0.004, (FENCE[0] - 1.9) / 2.0), CREAM);
        for (x, z, w, d) in [(0.38, 0.0, 0.03, 0.95), (1.62, 0.0, 0.03, 0.95), (1.0, -0.95, 0.65, 0.03), (1.0, 0.95, 0.65, 0.03)] {
            g.slat(Vec3::new(s * x, 0.032, z), Vec3::new(w, 0.004, d), CREAM);
        }
        g.slat(Vec3::new(s * 0.62, 0.032, 2.0), Vec3::new(0.03, 0.004, 0.75), CREAM);
    }
    // El plato, la goma y las almohadillas.
    let home = [Vec2::new(-0.24, -0.24), Vec2::new(0.24, -0.24), Vec2::new(0.24, 0.0), Vec2::new(0.0, 0.24), Vec2::new(-0.24, 0.0)];
    let rim: Vec<Vec3> = home.iter().chain(home.first()).rev().map(|p| Vec3::new(p.x, 0.045, p.y)).collect();
    g.fan(Vec3::new(0.0, 0.045, 0.0), &rim, |_| Vec3::Y, Color::WHITE);
    g.rounded_box(Vec3::new(0.0, RISE + 0.01, -MOUND), Vec3::new(0.32, 0.03, 0.08), 0.02, Color::WHITE);
    for b in 1..=3u8 {
        g.rounded_box_q(base(b) + Vec3::Y * 0.05, Quat::from_rotation_y(FRAC_PI_4), Vec3::new(0.24, 0.05, 0.24), 0.04, Color::WHITE);
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
}

/// Valla acolchada del fondo, postes de falta y muretes de los lados.
fn walls(kit: &mut Kit, kids: &mut Vec<Entity>) {
    const N: usize = 30;
    let mut g = Geo::new();
    let at = |k: usize| { let a = (k as f32 / N as f32 * 2.0 - 1.0) * FRAC_PI_4; polar(a, fence(a) + 0.12, 0.0) };
    for k in 0..N {
        let (a, b) = (at(k), at(k + 1));
        let q = Quat::from_rotation_y((b - a).x.atan2((b - a).z) + PI / 2.0);
        let mid = (a + b) / 2.0;
        let c = [hex(0x1c7f93), hex(0x2394a4)][k % 2];
        g.tex(Tex::Leather).block_q(mid + Vec3::Y * WALL / 2.0, q, Vec3::new(a.distance(b) / 2.0 - 0.015, WALL / 2.0, 0.11), c);
        g.tex(Tex::Plain).slat_q(mid + Vec3::Y * WALL, q, Vec3::new(a.distance(b) / 2.0 + 0.02, 0.045, 0.14), GOLD);
        // Olas claras en los paneles.
        if k % 3 == 1 {
            let dir = (b - a).normalize();
            let wave: Vec<Vec3> = (0..=14).map(|j| { let t = j as f32 / 7.0 - 1.0; mid + dir * t * 1.55 + Vec3::Y * (1.05 + 0.24 * (t * 5.0).sin()) + mid.with_y(0.0).normalize() * -0.13 }).collect();
            g.tube(&wave, 0.055, CREAM);
        }
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
    let mut g = Geo::new();
    for s in [-1.0f32, 1.0] {
        let foot = polar(s * FRAC_PI_4, FENCE[0] + 0.1, 0.0);
        g.tex(Tex::Metal).capsule(foot, foot + Vec3::Y * 9.0, 0.10, 0.09, GOLD);
        g.capsule(foot + Vec3::new(s * -0.06, 3.0, -0.6), foot + Vec3::new(s * -0.06, 8.8, -0.6), 0.03, 0.03, GOLD);
        // Murete a lo largo de la línea, con hueco para el banquillo.
        let q = Quat::from_rotation_y(-s * FRAC_PI_4);
        for (from, to) in [(-0.4f32, 8.4f32), (19.6, 60.0)] {
            let n = ((to - from) / 4.0).round().max(1.0) as usize;
            for k in 0..n {
                let l = (to - from) / n as f32;
                let mid = along(s, from + (k as f32 + 0.5) * l, SIDE + 0.12);
                g.tex(Tex::Cloth).block_q(mid + Vec3::Y * 0.48, q, Vec3::new(0.10, 0.48, l / 2.0 - 0.02), [hex(0xf26a4b), hex(0xf58a5e)][k % 2]);
                g.tex(Tex::Wood).slat_q(mid + Vec3::Y * 0.98, q, Vec3::new(0.15, 0.035, l / 2.0), CREAM);
            }
        }
    }
    // Fondo de detrás del plato, con su red.
    g.tex(Tex::Cloth).block(Vec3::new(0.0, 0.48, BACK + 0.12), Vec3::new(5.9, 0.48, 0.10), NAVY);
    g.tex(Tex::Wood).slat(Vec3::new(0.0, 0.98, BACK + 0.12), Vec3::new(5.95, 0.035, 0.15), CREAM);
    for x in [-5.9f32, -2.0, 2.0, 5.9] {
        g.tex(Tex::Metal).capsule(Vec3::new(x, 0.0, BACK + 0.25), Vec3::new(x, 5.6, BACK + 0.25), 0.07, 0.06, NAVY);
    }
    g.capsule(Vec3::new(-5.9, 5.6, BACK + 0.25), Vec3::new(5.9, 5.6, BACK + 0.25), 0.05, 0.05, NAVY);
    kids.push(kit.toy(g, Transform::IDENTITY));
    let mut g = Geo::new();
    g.tex(Tex::Net).surface(12, 5, false, |u, v| Vec3::new((u * 2.0 - 1.0) * 5.9, 1.0 + 4.6 * v, BACK + 0.25), |_, _| hex(0xe9eef0));
    let net = kit.mats.net.clone();
    kids.push(kit.geo(g, &net, Transform::IDENTITY));
}

/// Banquillo con tejadillo, banco, bates y neveras.
fn dugout(k: usize) -> Geo {
    let c = DYES[k];
    let mut g = Geo::new();
    g.tex(Tex::Concrete).block(Vec3::new(0.0, 0.03, -1.4), Vec3::new(5.4, 0.05, 1.6), hex(0xe9dcc6));
    g.tex(Tex::Wood);
    for j in 0..18 {
        g.slat(Vec3::new((j as f32 / 17.0 * 2.0 - 1.0) * 5.2, 1.15, -2.92), Vec3::new(0.29, 1.12, 0.04), if j % 2 == 0 { hex(0xe8c08a) } else { hex(0xdfb27a) });
    }
    for y in [0.50f32, 0.92] {
        g.slat(Vec3::new(0.0, y, if y < 0.6 { -2.2 } else { -2.5 }), Vec3::new(4.6, 0.04, if y < 0.6 { 0.24 } else { 0.05 }), hex(0xc98f55));
    }
    for x in [-4.2f32, 0.0, 4.2] {
        g.block(Vec3::new(x, 0.24, -2.2), Vec3::new(0.07, 0.24, 0.20), hex(0xb27b46));
    }
    g.tex(Tex::Linen).block_q(Vec3::new(0.0, 2.50, -1.35), Quat::from_rotation_x(0.10), Vec3::new(5.6, 0.06, 1.85), c);
    for j in 0..14 {
        g.slat(Vec3::new((j as f32 / 13.0 * 2.0 - 1.0) * 5.2, 2.18, 0.47), Vec3::new(0.40, 0.14, 0.02), if j % 2 == 0 { c } else { CREAM });
    }
    g.tex(Tex::Metal);
    for x in [-5.3f32, 5.3] {
        g.capsule(Vec3::new(x, 0.0, 0.3), Vec3::new(x, 2.35, 0.3), 0.06, 0.06, CREAM);
    }
    // Barandilla de delante y bates apoyados.
    g.tube(&[Vec3::new(-3.6, 0.0, 0.3), Vec3::new(-3.6, 0.95, 0.3), Vec3::new(3.6, 0.95, 0.3), Vec3::new(3.6, 0.0, 0.3)], 0.045, CREAM);
    for j in 0..5 {
        let x = 2.0 + 0.28 * j as f32;
        g.tex(Tex::Wood).capsule(Vec3::new(x, 0.10, -0.05), Vec3::new(x + 0.03, 0.92, 0.22), 0.034, 0.016, [hex(0xd9a469), hex(0xb9743f), c][j % 3]);
    }
    g.tex(Tex::Plain).rounded_box(Vec3::new(-4.6, 0.34, -0.6), Vec3::new(0.34, 0.28, 0.26), 0.06, GOLD).rounded_box(Vec3::new(-4.6, 0.66, -0.6), Vec3::new(0.36, 0.05, 0.28), 0.03, CREAM);
    g
}

/// Las gradas: a los lados, tras los banquillos, y al fondo del plato.
const ROWS: usize = 4;
fn stands() -> [(Transform, f32); 5] {
    let side = |s: f32, a: f32, out: f32| Transform::from_translation(along(s, a, out)).with_rotation(Quat::from_rotation_y(-s * 0.75 * PI));
    [(side(-1.0, 13.8, 12.6), 11.0), (side(1.0, 13.8, 12.6), 11.0), (side(-1.0, 30.0, 10.2), 17.0), (side(1.0, 30.0, 10.2), 17.0), (Transform::from_xyz(0.0, 0.0, 8.3).with_rotation(Quat::from_rotation_y(PI)), 12.0)]
}

fn tiers(w: f32) -> Geo {
    let mut g = Geo::new();
    for r in 0..ROWS {
        let (y, z) = (r as f32 * 0.44, -(r as f32) * 0.92);
        g.tex(Tex::Concrete).block(Vec3::new(0.0, y / 2.0 - 0.6, z - 0.06), Vec3::new(w / 2.0 + 0.1, y / 2.0 + 0.6, 0.46), if r % 2 == 0 { hex(0xf1e4d2) } else { hex(0xe6d7c3) });
        for k in 0..3 {
            g.tex(Tex::Wood).slat(Vec3::new(0.0, y + 0.345, z - 0.10 - 0.125 * k as f32), Vec3::new(w / 2.0, 0.022, 0.054), [hex(0x2fa9b4), CREAM, hex(0x2fa9b4)][k]);
        }
        for k in 0..=(w / 1.8) as usize {
            g.tex(Tex::Metal).slat(Vec3::new((k as f32 / (w / 1.8).floor() - 0.5) * (w - 0.4), y + 0.16, z - 0.23), Vec3::new(0.03, 0.16, 0.16), NAVY);
        }
    }
    let (y, z) = ((ROWS - 1) as f32 * 0.44, -((ROWS - 1) as f32) * 0.92 - 0.56);
    let n = (w / 0.8) as usize;
    g.tex(Tex::Wood);
    for k in 0..n {
        let x = ((k as f32 + 0.5) / n as f32 - 0.5) * w;
        let h = 1.02 + 0.12 * (x * 0.8).sin();
        g.slat(Vec3::new(x, y + h / 2.0, z), Vec3::new(w / n as f32 / 2.0 - 0.02, h / 2.0, 0.03), [hex(0xf26a4b), hex(0xffa45c), GOLD, hex(0x6fcfc0), hex(0x2fa9b4), hex(0x6fcfc0), GOLD, hex(0xffa45c)][k % 8]);
    }
    g
}

/// Focos: dónde se clava cada torre.
fn towers() -> [Vec3; 6] {
    [along(-1.0, 23.0, 16.5), along(1.0, 23.0, 16.5), along(-1.0, 47.0, 12.5), along(1.0, 47.0, 12.5), Vec3::new(-25.0, 0.0, -78.0), Vec3::new(25.0, 0.0, -78.0)]
}

fn tower(at: Vec3) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Metal).cylinder(Vec3::NEG_Y * 1.0, 0.36, 1.5, 0.05, NAVY).capsule(Vec3::NEG_Y, Vec3::Y * 13.5, 0.17, 0.11, CREAM);
    let to = Vec3::new(0.0, 0.0, -26.0) - at;
    let face = Quat::from_rotation_y(to.x.atan2(to.z)) * Quat::from_rotation_x(0.42);
    g.block_q(Vec3::Y * 14.0, face, Vec3::new(1.75, 0.95, 0.10), NAVY);
    g.tex(Tex::Lamp);
    for k in 0..15 {
        g.block_q(Vec3::Y * 14.0 + face * Vec3::new((k % 5) as f32 * 0.66 - 1.32, (k / 5) as f32 * 0.58 - 0.58, 0.12), face, Vec3::new(0.27, 0.23, 0.02), hex(0xfff3cf));
    }
    g
}

/// Lo que se queda en la isla: se ve también desde el aire.
pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    turf(kit, kids);
    walls(kit, kids);
    for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        let at = Transform::from_translation(along(s, 14.0, SIDE)).with_rotation(Quat::from_rotation_y(-s * 0.75 * PI));
        kids.push(kit.toy(dugout(k), at));
    }
    for (at, w) in stands() {
        let mesh = kit.cached_kind("gradas del diamante", w as usize, || tiers(w));
        let toy = kit.mats.toy.clone();
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), at)).id());
    }
    for at in towers() {
        kids.push(kit.toy(tower(at), Transform::from_translation(at)));
    }
    board_frame(kit, kids);
    // Detrás de la valla: palmeras, flores y banderas de colores.
    for k in 0..13 {
        let a = (k as f32 / 6.0 - 1.0) * (FRAC_PI_4 + 0.05);
        if a.abs() < 0.14 {
            continue;
        }
        let r = fence(a) + 5.5 + 3.0 * dice(k);
        kids.push(kit.toy(props::palm(0.25 * (dice(k + 9) - 0.5)), Transform::from_translation(polar(a, r, -0.1)).with_rotation(Quat::from_rotation_y(k as f32 * 1.7)).with_scale(Vec3::splat(1.25 + 0.35 * dice(k + 3)))));
        kids.push(kit.toy(props::bush(hex(0x4fae4a), k as f32), Transform::from_translation(polar(a + 0.05, r - 2.6, -0.05)).with_scale(Vec3::splat(1.5))));
    }
    let mut g = Geo::new();
    for k in 0..11 {
        let a = (k as f32 / 5.0 - 1.0) * FRAC_PI_4 * 0.94;
        g.append(&flag([hex(0xf26a4b), GOLD, hex(0x2fa9b4), CREAM][k % 4], 2.6), Transform::from_translation(polar(a, fence(a) + 0.5, WALL - 0.4)).with_rotation(Quat::from_rotation_y(-a)));
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
    // Una bola gigante de recuerdo, junto al marcador.
    let at = Vec3::new(-15.5, 0.0, -80.0);
    kids.push(kit.toy(props::pedestal(2.0, 1.4, hex(0xf26a4b)), Transform::from_translation(at)));
    kids.push(gear::spawn(kit, Piece::Baseball, Look::plain(Color::WHITE), Transform::from_translation(at + Vec3::Y * 3.3).with_scale(Vec3::splat(2.0 / R)).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.5, 0.4, 0.2))));
}

/// De noche, los focos alumbran de verdad.
pub fn lights(kit: &mut Kit, day: Daytime, kids: &mut Vec<Entity>) {
    if day == Daytime::Night {
        for (x, z, power) in [(0.0f32, 1.0f32, 5_000_000.0f32), (-15.0, -20.0, 7_500_000.0), (15.0, -20.0, 7_500_000.0), (-21.0, -48.0, 8_500_000.0), (21.0, -48.0, 8_500_000.0)] {
            kids.push(fx::lamp(kit, Vec3::new(x, 14.0, z), hex(0xfff0d0), power, 48.0));
        }
    }
}

/// El público.
pub fn people(kit: &mut Kit, kids: &mut Vec<Entity>) {
    for (j, (at, w)) in stands().into_iter().enumerate() {
        let n = (w / 0.70) as usize;
        let spots: Vec<Transform> = (0..ROWS * n).map(|i| {
            let (r, k) = (i / n, i % n);
            Transform::from_xyz(((k as f32 + 0.5) / n as f32 - 0.5) * (w - 0.3) + 0.14 * (dice(i + j * 97) - 0.5), r as f32 * 0.44, -(r as f32) * 0.92)
        }).collect();
        kids.push(crowd::people(kit, at, &spots));
    }
}

// ---------------------------------------------------------------- Marcador

const PANEL: Vec3 = Vec3::new(0.0, 7.2, -79.0);

fn board_frame(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let mut g = Geo::new();
    g.tex(Tex::Wood).rounded_box(Vec3::ZERO, Vec3::new(9.4, 3.4, 0.35), 0.25, hex(0xc48a52));
    g.tex(Tex::Plain).block(Vec3::Z * 0.36, Vec3::new(8.9, 2.95, 0.03), hex(0x14303c));
    g.block(Vec3::new(3.9, 0.0, 0.40), Vec3::new(0.05, 2.6, 0.02), CREAM).block(Vec3::new(0.0, 0.0, 0.40), Vec3::new(8.4, 0.04, 0.02), CREAM);
    g.tex(Tex::Metal);
    for x in [-7.0f32, 0.0, 7.0] {
        g.capsule(Vec3::new(x, -8.0, -0.2), Vec3::new(x, -3.0, -0.2), 0.28, 0.28, NAVY);
    }
    // Cresta de olas y un sol.
    g.tex(Tex::Plain);
    for k in 0..9 {
        let x = k as f32 * 2.0 - 8.0;
        let wave: Vec<Vec3> = (0..=10).map(|j| { let a = j as f32 / 10.0 * PI; Vec3::new(x - a.cos(), 3.45 + 0.75 * a.sin(), 0.0) }).collect();
        g.tube(&wave, 0.17, if k % 2 == 0 { hex(0x2fa9b4) } else { hex(0x6fcfc0) });
    }
    g.tex(Tex::Lamp);
    for (row, c) in DYES.into_iter().enumerate() {
        g.cylinder_z(Vec3::new(-7.7, 1.42 - 2.84 * row as f32, 0.42), 0.72, 0.03, c);
    }
    kids.push(kit.toy(g, Transform::from_translation(PANEL)));
}

/// Cifra del marcador: equipo y casilla. De la 0 a la 3, entradas; 4 y 5, el total.
#[derive(Component)]
pub struct Digit(pub usize, pub usize);

/// Cifra de siete barras, de 1,8 de alto y de cara a +Z.
pub fn digit(kit: &mut Kit, c: char) -> Handle<Mesh> {
    kit.cached_kind("cifra del diamante", c as usize, || {
        const BARS: [&[usize]; 10] = [&[0, 1, 2, 4, 5, 6], &[2, 5], &[0, 2, 3, 4, 6], &[0, 2, 3, 5, 6], &[1, 2, 3, 5], &[0, 1, 3, 5, 6], &[0, 1, 3, 4, 5, 6], &[0, 2, 5], &[0, 1, 2, 3, 4, 5, 6], &[0, 1, 2, 3, 5, 6]];
        let mut g = Geo::new();
        // Una malla vacía no se puede dibujar: queda un punto que no se ve.
        g.block(Vec3::NEG_Z * 0.1, Vec3::splat(0.001), hex(0x14303c));
        for k in c.to_digit(10).map_or(&[][..], |d| BARS[d as usize]) {
            let (x, y, w, h) = [(0.0, 0.9, 0.36, 0.10), (-0.46, 0.45, 0.10, 0.34), (0.46, 0.45, 0.10, 0.34), (0.0, 0.0, 0.36, 0.10), (-0.46, -0.45, 0.10, 0.34), (0.46, -0.45, 0.10, 0.34), (0.0, -0.9, 0.36, 0.10)][*k];
            g.block(Vec3::new(x, y, 0.0), Vec3::new(w, h, 0.03), hex(0xffd66b));
        }
        g
    })
}

fn digits(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let (glow, blank) = (kit.mats.glow.clone(), digit(kit, ' '));
    for row in 0..2 {
        for col in 0..6 {
            let x = if col < 4 { -5.4 + 2.35 * col as f32 } else { 5.35 + 1.6 * (col - 4) as f32 };
            let t = Transform::from_translation(PANEL + Vec3::new(x, 1.42 - 2.84 * row as f32, 0.44));
            kids.push(kit.commands.spawn((Mesh3d(blank.clone()), MeshMaterial3d(glow.clone()), t, Digit(row, col), NotShadowCaster)).id());
        }
    }
}

// ---------------------------------------------------------------- Piezas del partido

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prop {
    Ball,
    Shadow,
    /// Marco de la zona de strike.
    Zone,
    /// Por dónde ha pasado el último lanzamiento.
    Print,
    /// Por dónde va a pasar, y el aro que se cierra encima.
    Goal,
    Ring,
}

fn unlit(kit: &mut Kit, name: &'static str, c: Color) -> Handle<StandardMaterial> {
    kit.material(name, c, |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, ..default() })
}

/// Lo que flota sobre el plato: un aro plano de cara a quien mira, de radio 1.
fn flat_ring(inner: f32) -> Geo {
    let mut g = Geo::new();
    g.surface(44, 1, true, |u, v| { let a = u * TAU; Vec3::new(a.cos(), a.sin(), 0.0) * (inner + (1.0 - inner) * v) }, |_, _| Color::WHITE);
    g
}

/// Bola, sombra, zona y ayudas.
pub fn pieces(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let ball = kit.root(Transform::from_xyz(0.0, -50.0, 0.0));
    let skin = gear::spawn(kit, Piece::Baseball, Look::plain(Color::WHITE), Transform::IDENTITY);
    kit.adopt(ball, &[skin]);
    kit.commands.entity(ball).insert((Prop::Ball, Recorded));
    kids.push(ball);
    let streak = gear::trail(kit, ball, Vec3::ZERO, Look::plain(Color::WHITE));
    let m = unlit(kit, "estela de béisbol", Color::srgba(1.0, 1.0, 1.0, 0.5));
    kit.commands.entity(streak).insert(MeshMaterial3d(m));
    kids.push(streak);
    let dark = unlit(kit, "sombra de béisbol", Color::srgba(0.05, 0.08, 0.12, 0.45));
    let disc = kit.cached("sombra de béisbol", || { let mut g = Geo::new(); g.disc(Vec3::ZERO, 1.0, Color::WHITE); g });
    let frame = kit.cached("zona de strike", || {
        let (mut g, c, h) = (Geo::new(), ZONE.extend(0.0), HALF + Vec2::splat(R));
        let corner = |x: f32, y: f32| c + Vec3::new(x * h.x, y * h.y, 0.0);
        for (a, b) in [((-1.0, -1.0), (1.0, -1.0)), ((1.0, -1.0), (1.0, 1.0)), ((1.0, 1.0), (-1.0, 1.0)), ((-1.0, 1.0), (-1.0, -1.0))] {
            g.capsule(corner(a.0, a.1), corner(b.0, b.1), 0.012, 0.012, Color::WHITE);
        }
        for k in [-1.0f32, 1.0] {
            g.capsule(corner(k / 3.0, -1.0), corner(k / 3.0, 1.0), 0.004, 0.004, Color::WHITE).capsule(corner(-1.0, k / 3.0), corner(1.0, k / 3.0), 0.004, 0.004, Color::WHITE);
        }
        g
    });
    let (dot, thin, thick) = (kit.cached_kind("aro de béisbol", 0, || flat_ring(0.0)), kit.cached_kind("aro de béisbol", 1, || flat_ring(0.86)), kit.cached_kind("aro de béisbol", 2, || flat_ring(0.66)));
    let white = unlit(kit, "aro de béisbol", Color::srgba(1.0, 1.0, 1.0, 0.85));
    let gold = unlit(kit, "aro de béisbol", Color::srgba(1.0, 0.80, 0.10, 1.0));
    let print = unlit(kit, "aro de béisbol", Color::srgba(1.0, 0.45, 0.25, 0.85));
    let hidden = Transform::from_scale(Vec3::splat(1e-3));
    for (mesh, m, p) in [(disc, dark, Prop::Shadow), (frame, white.clone(), Prop::Zone), (dot, print, Prop::Print), (thick, gold, Prop::Goal), (thin, white, Prop::Ring)] {
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), hidden, p, NotShadowCaster)).id());
    }
    digits(kit, kids);
}

/// Aro de color a los pies de un jugador, colgado de él.
pub fn ring(kit: &mut Kit, avatar: Entity, i: usize) {
    let m = kit.material("aro del diamante", PLAYER_COLORS[i].with_alpha(0.85), |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, depth_bias: 60.0, ..default() });
    let mesh = kit.cached("aro del diamante", || { let mut g = Geo::new(); g.lathe(Vec3::ZERO, &[(0.55, 0.0), (0.43, 0.0)], 36, Color::WHITE); g });
    let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_xyz(0.0, 0.05, 0.0), NotShadowCaster)).id();
    kit.commands.entity(avatar).add_child(e);
}

/// Alguien del equipo: siempre los mismos seis, con la ropa de su color.
pub fn mate(team: usize, k: usize) -> AvatarSpec {
    let mut s = AvatarSpec::guest(&format!("diamante-{team}-{k}"), "", 3 + team * 6 + k * 5);
    (s.outfit, s.hat, s.height) = (OUTFIT[team], 2, 1 + ((k + team) % 3) as u8);
    s
}

// ---------------------------------------------------------------- Foto de la tarjeta

/// Un batazo con todo, la bola saliendo hacia quien mira.
pub fn poster(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    let mut g = Geo::new();
    g.tex(Tex::Lawn).block(Vec3::new(0.0, -0.06, -14.0), Vec3::new(40.0, 0.05, 30.0), hex(0xf3fff0));
    g.tex(Tex::Clay).cylinder(Vec3::new(0.0, -0.10, 0.0), 4.2, 0.11, 0.01, DIRT);
    g.tex(Tex::Plain).rounded_box(Vec3::new(0.0, 0.02, 0.9), Vec3::new(0.24, 0.02, 0.24), 0.01, Color::WHITE);
    for x in [-0.42f32, -1.72] {
        g.slat(Vec3::new(x, 0.016, 0.0), Vec3::new(0.035, 0.005, 1.3), CREAM);
    }
    g.tex(Tex::Leather);
    for k in 0..18 {
        g.block(Vec3::new(k as f32 * 2.0 - 17.0, 1.0, -17.0), Vec3::new(0.985, 1.05, 0.10), [hex(0x1c7f93), hex(0x2394a4)][k % 2]);
    }
    g.tex(Tex::Plain).slat(Vec3::new(0.0, 2.08, -17.0), Vec3::new(18.0, 0.05, 0.14), GOLD);
    kids.push(kit.toy(g, Transform::IDENTITY));
    for (k, x) in [-9.0f32, -4.6, 6.4, 10.0].into_iter().enumerate() {
        kids.push(kit.toy(props::palm(x.signum() * 0.3), put(x, 0.0, -20.0 - (k % 2) as f32 * 2.0, k as f32, 1.35)));
    }
    kids.push(kit.toy(tower(Vec3::new(4.0, 0.0, -30.0)), put(3.0, -5.0, -24.0, PI, 0.8)));
    for (k, (x, y)) in [(-10.0f32, 9.0f32), (1.0, 11.0), (13.0, 8.0)].into_iter().enumerate() {
        kids.push(kit.toy(props::cloud(k), put(x, y, -34.0, 0.0, 1.7)));
    }
    // De perfil abierto: se ve la cara, los brazos y el bate por delante.
    let who = kit.avatar_playing(&crate::booth::cast(3), Transform::from_xyz(-0.75, 0.0, 0.0).with_rotation(Quat::from_rotation_y(0.35)), Anim::BatReady, 0.3);
    gear::hold(kit, who, gear::RIGHT, Piece::Bat, Look::plain(hex(0xf0653f)));
    gear::wear(kit, who, Piece::BattingHelmet, Look::plain(DYES[0]));
    let ball = Vec3::new(0.95, 1.50, 2.5);
    kit.commands.queue(move |world: &mut World| {
        if let Some(mut a) = world.get_mut::<crate::avatar::AvatarAnim>(who) {
            a.scrub(Action::BatSwing, 0.60);
            a.look = Some(Target::Local(Vec3::new(1.2, 1.4, 2.4)));
        }
    });
    kids.push(who);
    let from = Vec3::new(-0.35, 0.95, 0.95);
    let path: Vec<Vec3> = (0..=16).map(|k| { let t = k as f32 / 16.0; from.lerp(ball, t) + Vec3::Y * 0.22 * t * (1.0 - t) }).collect();
    let mut g = Geo::new();
    g.tex(Tex::Plain).tube_tapered(&path, |t| 0.008 + 0.085 * t, Color::WHITE);
    let m = unlit(kit, "estela de tarjeta de béisbol", Color::srgba(1.0, 1.0, 1.0, 0.42));
    kids.push(kit.geo(g, &m, Transform::IDENTITY));
    kids.push(gear::spawn(kit, Piece::Baseball, Look::plain(Color::WHITE), Transform::from_translation(ball).with_scale(Vec3::splat(3.4)).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.6, 0.5, 0.2))));
    (Vec3::new(0.35, 1.35, 5.4), Vec3::new(-0.02, 1.18, 0.0), 0.60, hex(0x9adcf0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_fits_its_place_on_the_island() {
        for k in 0..720 {
            let a = (k as f32 / 360.0 - 1.0) * PI;
            let p = polar(a, edge(a), 0.0);
            assert!(p.x.abs() <= 52.0 && p.z <= 7.0 && p.z >= -101.0, "{a}: {p}");
        }
    }
}
