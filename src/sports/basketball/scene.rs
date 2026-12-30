//! La cancha de la playa: suelo pintado, canastas, gradas, focos, carros de balones y marcador.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::physics::*;
use crate::avatar::{Action, Anim, Limb, Target};
use crate::booth::View;
use crate::decor::*;
use crate::gear::{self, Look, Piece};
use crate::geo::*;
use crate::kit::Kit;
use crate::play::{crowd, fx};
use crate::props;
use crate::state::{Daytime, PLAYER_COLORS};
use crate::textures::Tex;

pub const SEA: Color = hex(0x2fa9b4);
const DEEP: Color = hex(0x1c7f93);
pub const CORAL: Color = hex(0xf26a4b);
const CREAM: Color = hex(0xfbf3e2);
const SAND: Color = hex(0xf0d9ae);
const NAVY: Color = hex(0x1d3b53);
pub const GOLD: Color = hex(0xffc233);

/// Radio de la línea de tres.
pub const THREE: f32 = 6.75;
/// Zona: medio ancho, y línea de tiros libres.
pub const LANE: f32 = 2.45;
pub const FREE: f32 = -HALF.y + 5.8;

/// Corona de `r0` a `r1` pintada en el suelo, entre dos ángulos. El ángulo 0 mira a +Z y crece
/// hacia +X.
fn arc(g: &mut Geo, c: Vec3, r0: f32, r1: f32, from: f32, to: f32, color: Color) {
    let n = (((to - from).abs() * r1 / 0.18) as usize).max(4);
    g.surface(n, 1, false, |u, v| { let a = from + (to - from) * u; c + Vec3::new(a.sin(), 0.0, a.cos()) * (r1 + (r0 - r1) * v) }, |_, _| color);
}

/// Sector relleno, de cara arriba.
fn pie(g: &mut Geo, c: Vec3, r: f32, from: f32, to: f32, color: Color) {
    let rim: Vec<Vec3> = (0..=56).map(|k| { let a = from + (to - from) * k as f32 / 56.0; c + Vec3::new(a.sin(), 0.0, a.cos()) * r }).collect();
    g.fan(c, &rim, |_| Vec3::Y, color);
}

/// Suelo entero con su dibujo y sus líneas.
pub fn floor() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Court).block(Vec3::new(0.0, -0.045, 0.0), Vec3::new(10.9, 0.035, 15.9), SAND);
    g.block(Vec3::new(0.0, -0.035, 0.0), Vec3::new(HALF.x + 0.55, 0.033, HALF.y + 0.55), CORAL);
    g.block(Vec3::new(0.0, -0.030, 0.0), Vec3::new(HALF.x, 0.034, HALF.y), SEA);
    // Olas claras de banda a banda en el centro.
    g.tex(Tex::Plain);
    for (k, c) in [lighten(SEA, 0.16), lighten(SEA, 0.30), lighten(SEA, 0.16)].into_iter().enumerate() {
        let z0 = (k as f32 - 1.0) * 1.05;
        g.surface(60, 1, false, |u, v| { let x = (u * 2.0 - 1.0) * HALF.x; Vec3::new(x, 0.0062, z0 + 0.42 * (x * 0.95 + k as f32 * 0.9).sin() - 0.22 + 0.44 * v) }, |_, _| c);
    }
    let corner = (HALF.x - 0.9) / THREE;
    for s in [1.0f32, -1.0] {
        let t = Quat::from_rotation_y(if s > 0.0 { 0.0 } else { PI });
        let mut h = Geo::new();
        let hoop = Vec3::new(0.0, 0.0085, HOOP.z);
        let a = corner.asin();
        // Dentro de la línea de tres, más oscuro; la zona, coral.
        h.tex(Tex::Court);
        pie(&mut h, hoop, THREE, -a, a, DEEP);
        let low = THREE * a.cos() + HOOP.z;
        h.block(Vec3::new(0.0, 0.0, (low - HALF.y) / 2.0), Vec3::new(HALF.x - 0.9, 0.0085, (low + HALF.y) / 2.0), DEEP);
        h.block(Vec3::new(0.0, 0.0, (FREE - HALF.y) / 2.0), Vec3::new(LANE, 0.0125, (FREE + HALF.y) / 2.0), CORAL);
        h.tex(Tex::Plain);
        let y = 0.0165;
        pie(&mut h, Vec3::new(0.0, 0.0130, FREE), 1.8, -FRAC_PI_2, FRAC_PI_2, mix(CORAL, SAND, 0.35));
        arc(&mut h, Vec3::new(0.0, y, HOOP.z), THREE - 0.06, THREE, -a, a, CREAM);
        arc(&mut h, Vec3::new(0.0, y, FREE), 1.74, 1.8, -FRAC_PI_2, FRAC_PI_2, CREAM);
        arc(&mut h, Vec3::new(0.0, y, HOOP.z), 1.20, 1.25, -FRAC_PI_2, FRAC_PI_2, CREAM);
        let mut line = |x: f32, z: f32, hx: f32, hz: f32| { h.block(Vec3::new(x, 0.0, z), Vec3::new(hx, y, hz), CREAM); };
        for k in [-1.0f32, 1.0] {
            line(k * (HALF.x - 0.93), (low - HALF.y) / 2.0, 0.03, (low + HALF.y) / 2.0);
            line(k * LANE, (FREE - HALF.y) / 2.0, 0.03, (FREE + HALF.y) / 2.0);
            line(k * (HALF.x - 0.03), -HALF.y / 2.0, 0.03, HALF.y / 2.0);
            // Marcas del rebote.
            for z in [2.2f32, 3.1, 4.0] {
                line(k * (LANE + 0.09), -HALF.y + z, 0.09, 0.03);
            }
        }
        line(0.0, FREE, LANE, 0.03);
        line(0.0, -HALF.y + 0.03, HALF.x, 0.03);
        g.append(&h, Transform::from_rotation(t));
    }
    g.tex(Tex::Plain).block(Vec3::ZERO, Vec3::new(HALF.x, 0.0150, 0.03), CREAM);
    // Sol en el círculo central.
    pie(&mut g, Vec3::Y * 0.0185, 1.8, 0.0, TAU, GOLD);
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        pie(&mut g, Vec3::Y * 0.0200, 1.62, a, a + TAU / 24.0, mix(GOLD, CORAL, 0.45));
    }
    pie(&mut g, Vec3::Y * 0.0215, 0.85, 0.0, TAU, mix(GOLD, CREAM, 0.35));
    arc(&mut g, Vec3::Y * 0.0215, 1.74, 1.8, 0.0, TAU, CREAM);
    g
}

/// La red de una canasta de la sede: `play` la mueve cuando entra un balón.
#[derive(Component)]
pub struct Net(pub bool);

/// Poste, brazo, tablero y aro, hacia −Z.
fn hoop() -> Geo {
    let mut g = Geo::new();
    let back = BOARD.z - PANEL.z;
    g.tex(Tex::Metal).cylinder(Vec3::new(POST.x, 0.0, POST.y), 0.42, 0.10, 0.03, NAVY);
    g.capsule(Vec3::new(POST.x, 0.05, POST.y), Vec3::new(POST.x, 3.0, POST.y), 0.11, 0.10, NAVY);
    for y in [3.0f32, 3.7] {
        g.tube(&[Vec3::new(0.0, 2.95, POST.y), Vec3::new(0.0, y - 0.05, POST.y + 0.55), Vec3::new(0.0, y, back - 0.045)], 0.055, NAVY);
    }
    for s in [-1.0f32, 1.0] {
        g.tube(&[Vec3::new(0.0, 3.2, POST.y + 0.9), Vec3::new(s * 0.6, 3.72, back - 0.02)], 0.03, NAVY);
    }
    // Funda acolchada, a rayas.
    for k in 0..4 {
        g.tex(Tex::Leather).rounded_box(Vec3::new(POST.x, 0.30 + 0.45 * k as f32, POST.y), Vec3::new(0.21, 0.225, 0.21), 0.07, if k % 2 == 0 { CORAL } else { CREAM });
    }
    // Tablero claro con marco y recuadro.
    let front = BOARD.z + PANEL.z;
    g.tex(Tex::Plain).rounded_box(BOARD, PANEL, 0.02, hex(0xf3f8fb));
    let mut frame = |c: Vec2, h: Vec2, color: Color| { g.block(Vec3::new(c.x, BOARD.y + c.y, front), Vec3::new(h.x, h.y, 0.006), color); };
    for s in [-1.0f32, 1.0] {
        frame(Vec2::new(s * (PANEL.x - 0.03), 0.0), Vec2::new(0.03, PANEL.y), DEEP);
        frame(Vec2::new(0.0, s * (PANEL.y - 0.03)), Vec2::new(PANEL.x, 0.03), DEEP);
        frame(Vec2::new(s * 0.275, -0.12), Vec2::new(0.025, 0.21), CORAL);
    }
    frame(Vec2::new(0.0, 0.07), Vec2::new(0.30, 0.025), CORAL);
    frame(Vec2::new(0.0, -0.31), Vec2::new(0.30, 0.025), CORAL);
    g.tex(Tex::Leather).rounded_box(Vec3::new(0.0, BOARD.y - PANEL.y, BOARD.z), Vec3::new(PANEL.x + 0.02, 0.035, PANEL.z + 0.025), 0.02, CORAL);
    // Aro, con su soporte.
    g.tex(Tex::Metal).torus(HOOP, RING, 0.018, hex(0xff5b2e));
    g.block(Vec3::new(0.0, HOOP.y - 0.02, (HOOP.z - RING + front) / 2.0), Vec3::new(0.10, 0.02, (HOOP.z - RING - front) / 2.0 + 0.02), hex(0xff5b2e));
    g
}

fn net() -> Geo {
    let mut g = Geo::new();
    let r = |v: f32| (RING + (NECK - RING) * (v * 1.35).min(1.0)) * (1.0 + 0.10 * (v - 0.75).max(0.0) * 4.0);
    g.tex(Tex::Net).finer(2.2).surface(28, 9, true, move |u, v| { let a = -u * TAU; Vec3::new(a.cos() * r(v), -v * NET, a.sin() * r(v)) }, |_, _| hex(0xffffff));
    g
}

const ROWS: usize = 2;
const STAND: f32 = 9.05;
const SPAN: f32 = 11.6;

/// Asientos: sitio que pisa cada fila y su alto.
fn row_at(r: usize) -> (f32, f32) {
    (STAND + r as f32 * 0.92, r as f32 * 0.44)
}

/// Lo que se queda en la isla: se ve también desde el aire.
pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    kids.push(kit.toy(floor(), Transform::IDENTITY));
    let (hoop, net) = (kit.cached("canasta", hoop), kit.cached("red de canasta", net));
    let (toy, mesh) = (kit.mats.toy.clone(), kit.mats.net.clone());
    for far in [true, false] {
        let turn = Transform::from_rotation(Quat::from_rotation_y(if far { 0.0 } else { PI }));
        kids.push(kit.commands.spawn((Mesh3d(hoop.clone()), MeshMaterial3d(toy.clone()), turn)).id());
        kids.push(kit.commands.spawn((Mesh3d(net.clone()), MeshMaterial3d(mesh.clone()), turn * Transform::from_translation(HOOP), Net(far))).id());
    }
    for s in [-1.0f32, 1.0] {
        kids.push(kit.toy(bleachers(), Transform::from_rotation(Quat::from_rotation_y(if s > 0.0 { 0.0 } else { PI }))));
    }
    fences(kit, kids);
    // Torres de luz, palmeras y guirnaldas.
    let mut lights = Geo::new();
    for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let at = Vec3::new(sx * 8.55, 0.0, sz * 15.5);
        let mut g = Geo::new();
        g.tex(Tex::Metal).cylinder(Vec3::ZERO, 0.24, 0.35, 0.05, NAVY).capsule(Vec3::ZERO, Vec3::Y * 7.4, 0.10, 0.07, CREAM);
        let face = Quat::from_rotation_y((-at.x).atan2(-at.z)) * Quat::from_rotation_x(0.55);
        g.block_q(Vec3::Y * 7.6, face, Vec3::new(0.80, 0.40, 0.07), NAVY);
        g.tex(Tex::Lamp);
        for k in 0..6 {
            g.block_q(Vec3::Y * 7.6 + face * Vec3::new((k % 3) as f32 * 0.50 - 0.50, (k / 3) as f32 * 0.36 - 0.18, 0.08), face, Vec3::new(0.20, 0.14, 0.015), hex(0xfff3cf));
        }
        kids.push(kit.toy(g, Transform::from_translation(at)));
        kids.push(kit.toy(props::palm(-sx * 0.30), put(sx * 10.3, -0.05, sz * 15.0, sx * sz, 1.1)));
        for k in 0..3 {
            let c = [hex(0xff8f6b), hex(0xffd15c), hex(0xf6f1ff)][k];
            kids.push(kit.toy(props::flowers(c, k as f32 + sx), put(sx * (9.7 - 0.75 * k as f32), -0.03, sz * (14.2 + 0.3 * k as f32), k as f32 * 2.0, 0.62)));
        }
    }
    for s in [-1.0f32, 1.0] {
        let p = |z: f32| Vec3::new(s * 8.55, 7.0, z);
        string_lights(&mut lights, p(-15.5), p(15.5), 2.1);
    }
    kids.push(kit.toy(lights, Transform::IDENTITY));
    kids.push(corner_bar(kit));
    kids.push(board_frame(kit));
}

/// Gradas del lado de +X, de cara a la pista.
fn bleachers() -> Geo {
    let mut g = Geo::new();
    for r in 0..ROWS {
        let (x, y) = row_at(r);
        let c = if r == 0 { hex(0xf3e6cf) } else { hex(0xe4d2b4) };
        g.tex(Tex::Concrete).block(Vec3::new(x + 0.06, y / 2.0 - 0.02, 0.0), Vec3::new(0.46, y / 2.0 + 0.02, SPAN), c);
        for k in 0..3 {
            g.tex(Tex::Wood).slat(Vec3::new(x + 0.24 + 0.13 * k as f32, y + 0.345, 0.0), Vec3::new(0.056, 0.024, SPAN - 0.05), [SEA, CREAM, SEA][k]);
        }
        for k in 0..13 {
            g.tex(Tex::Metal).slat(Vec3::new(x + 0.37, y + 0.16, (k as f32 / 6.0 - 1.0) * (SPAN - 0.4)), Vec3::new(0.16, 0.16, 0.03), NAVY);
        }
    }
    // Respaldo con olas de colores: se ve desde fuera.
    let (x, y) = row_at(ROWS - 1);
    g.tex(Tex::Wood);
    for k in 0..29 {
        let z = (k as f32 / 14.0 - 1.0) * (SPAN - 0.38);
        let h = 0.98 + 0.13 * (z * 0.8).sin();
        g.slat(Vec3::new(x + 0.60, y + h / 2.0, z), Vec3::new(0.03, h / 2.0, 0.37), [CORAL, hex(0xffa45c), GOLD, hex(0x6fcfc0), SEA, hex(0x6fcfc0), GOLD, hex(0xffa45c)][k % 8]);
    }
    g
}

/// Vallas bajas de los fondos, con el nombre de la isla en olas y una puerta a cada lado.
fn fences(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let mut g = Geo::new();
    for s in [-1.0f32, 1.0] {
        let z = s * 15.75;
        for (x, w) in [(-4.9f32, 2.9f32), (4.9, 2.9)] {
            g.tex(Tex::Cloth).block(Vec3::new(x, 0.45, z), Vec3::new(w, 0.40, 0.04), if s < 0.0 { NAVY } else { CORAL });
            g.tex(Tex::Wood).block(Vec3::new(x, 0.90, z), Vec3::new(w + 0.06, 0.035, 0.09), CREAM);
            for k in 0..4 {
                g.tex(Tex::Metal).slat(Vec3::new(x + (k as f32 / 1.5 - 1.0) * w, 0.45, z), Vec3::new(0.04, 0.46, 0.07), CREAM);
            }
            let wave: Vec<Vec3> = (0..=24).map(|k| { let q = x + (k as f32 / 12.0 - 1.0) * (w - 0.1); Vec3::new(q, 0.44 + 0.13 * (q * 2.3).sin(), z - s * 0.045) }).collect();
            g.tex(Tex::Plain).tube(&wave, 0.03, if s < 0.0 { SEA } else { CREAM });
        }
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
}

/// Rincón del fondo con nevera, altavoz, bancos y balones sueltos.
fn corner_bar(kit: &mut Kit) -> Entity {
    let root = kit.root(Transform::IDENTITY);
    let mut kids = vec![];
    let mut g = Geo::new();
    // Altavoz y nevera, junto al poste.
    let at = Vec3::new(-2.6, 0.0, -15.2);
    g.tex(Tex::Plain).rounded_box(at + Vec3::new(0.0, 0.34, 0.0), Vec3::new(0.52, 0.32, 0.20), 0.08, NAVY);
    for s in [-0.27f32, 0.27] {
        g.cylinder_z(at + Vec3::new(s, 0.34, 0.20), 0.20, 0.02, hex(0x53677a)).cylinder_z(at + Vec3::new(s, 0.34, 0.22), 0.09, 0.015, GOLD);
    }
    g.tube(&[at + Vec3::new(-0.4, 0.62, 0.0), at + Vec3::new(-0.3, 0.80, 0.0), at + Vec3::new(0.3, 0.80, 0.0), at + Vec3::new(0.4, 0.62, 0.0)], 0.03, CREAM);
    let ice = Vec3::new(2.7, 0.0, -15.2);
    g.rounded_box(ice + Vec3::Y * 0.26, Vec3::new(0.42, 0.24, 0.26), 0.05, hex(0xe9f4f6)).rounded_box(ice + Vec3::Y * 0.52, Vec3::new(0.44, 0.05, 0.28), 0.03, CORAL);
    kids.push(kit.toy(g, Transform::IDENTITY));
    for (x, z, y) in [(-3.6f32, -15.3f32, 0.4f32), (-3.32, -15.25, 1.9)] {
        kids.push(gear::spawn(kit, Piece::Basketball, Look::plain(CORAL), Transform::from_xyz(x, R, z).with_rotation(Quat::from_rotation_y(y))));
    }
    kit.adopt(root, &kids);
    root
}

/// De noche, los focos alumbran de verdad.
pub fn lights(kit: &mut Kit, day: Daytime, kids: &mut Vec<Entity>) {
    if day == Daytime::Night {
        for (x, z, power) in [(-5.6f32, -12.0f32, 2_600_000.0f32), (5.6, -12.0, 2_600_000.0), (0.0, -3.5, 2_200_000.0), (0.0, 7.0, 1_000_000.0)] {
            kids.push(fx::lamp(kit, Vec3::new(x, 7.0, z), hex(0xfff0d0), power, 24.0));
        }
    }
}

/// Público de las dos gradas.
pub fn people(kit: &mut Kit, kids: &mut Vec<Entity>) {
    for s in [-1.0f32, 1.0] {
        let n = 26;
        let mut spots = vec![];
        for r in 0..ROWS {
            for k in 0..n {
                let id = r * 67 + k + if s > 0.0 { 500 } else { 0 };
                spots.push(Transform::from_xyz(((k as f32 + 0.5) / n as f32 * 2.0 - 1.0) * (SPAN - 0.3) + 0.14 * (dice(id) - 0.5), r as f32 * 0.44, -(r as f32) * 0.92));
            }
        }
        let at = Transform::from_xyz(s * STAND, 0.0, 0.0).with_rotation(Quat::from_rotation_y(-s * FRAC_PI_2));
        kids.push(crowd::people(kit, at, &spots));
    }
}

// ---------------------------------------------------------------- Marcador de la pista

/// El marcador, al fondo y de cara a la pista.
const PANELS: Vec3 = Vec3::new(4.9, 2.55, -15.95);

fn board_frame(kit: &mut Kit) -> Entity {
    let mut g = Geo::new();
    g.tex(Tex::Wood).rounded_box(Vec3::ZERO, Vec3::new(1.95, 0.92, 0.10), 0.07, hex(0xc48a52));
    g.tex(Tex::Plain).block(Vec3::Z * 0.10, Vec3::new(1.82, 0.79, 0.012), hex(0x14303c));
    g.tex(Tex::Metal);
    for s in [-1.4f32, 1.4] {
        g.capsule(Vec3::new(s, -PANELS.y, 0.0), Vec3::new(s, -0.9, 0.0), 0.07, 0.07, NAVY);
    }
    kit.toy(g, Transform::from_translation(PANELS).with_rotation(Quat::from_rotation_y(-0.12)))
}

/// Cifra luminosa del marcador: fila (0 arriba) y columna.
#[derive(Component)]
pub struct Digit(pub usize, pub usize);

/// Cifra de siete barras, de 0,5 de alto y de cara a +Z.
pub fn digit(kit: &mut Kit, c: char) -> Handle<Mesh> {
    kit.cached_kind("cifra de la cancha", c as usize, || {
        let on: &[usize] = match c {
            '0' => &[0, 1, 2, 4, 5, 6],
            '1' => &[2, 5],
            '2' => &[0, 2, 3, 4, 6],
            '3' => &[0, 2, 3, 5, 6],
            '4' => &[1, 2, 3, 5],
            '5' => &[0, 1, 3, 5, 6],
            '6' => &[0, 1, 3, 4, 5, 6],
            '7' => &[0, 2, 5],
            '8' => &[0, 1, 2, 3, 4, 5, 6],
            '9' => &[0, 1, 2, 3, 5, 6],
            _ => &[],
        };
        let mut g = Geo::new();
        // Una malla vacía no se puede dibujar: queda un punto que no se ve.
        g.block(Vec3::NEG_Z * 0.05, Vec3::splat(0.001), hex(0x14303c));
        for k in on {
            let (x, y, w, h) = [(0.0, 0.25, 0.11, 0.028), (-0.13, 0.125, 0.028, 0.10), (0.13, 0.125, 0.028, 0.10), (0.0, 0.0, 0.11, 0.028), (-0.13, -0.125, 0.028, 0.10), (0.13, -0.125, 0.028, 0.10), (0.0, -0.25, 0.11, 0.028)][*k];
            g.block(Vec3::new(x, y, 0.0), Vec3::new(w, h, 0.012), hex(0xffd66b));
        }
        g
    })
}

/// Cifras del marcador: dos números de dos cifras, uno sobre otro, con su color al lado.
pub fn board(kit: &mut Kit, colors: [Color; 2], kids: &mut Vec<Entity>) {
    let glow = kit.mats.glow.clone();
    let blank = digit(kit, '0');
    let at = Transform::from_translation(PANELS).with_rotation(Quat::from_rotation_y(-0.12));
    for (row, c) in colors.into_iter().enumerate() {
        let y = 0.38 - 0.76 * row as f32;
        let mut g = Geo::new();
        g.tex(Tex::Lamp).cylinder_z(Vec3::new(-1.25, y, 0.13), 0.24, 0.012, c);
        kids.push(kit.toy(g, at));
        for place in 0..2 {
            let t = at * Transform::from_xyz(0.35 + 0.62 * place as f32, y, 0.125).with_scale(Vec3::splat(1.25));
            kids.push(kit.commands.spawn((Mesh3d(blank.clone()), MeshMaterial3d(glow.clone()), t, Digit(row, place), NotShadowCaster)).id());
        }
    }
}

/// Las dos cifras de un número: sin cero delante.
pub fn figures(n: u32) -> [char; 2] {
    let d = |k: u32| char::from_digit(k % 10, 10).unwrap_or('0');
    [if n >= 10 { d(n / 10) } else { ' ' }, d(n)]
}

// ---------------------------------------------------------------- Carros

/// Lo que mide un carro: medio largo, alto de los balones y separación.
pub const TOP: f32 = 0.98;
pub const PITCH: f32 = 0.265;

/// Carro de cinco balones, a lo largo de Z.
pub fn cart() -> Geo {
    let mut g = Geo::new();
    let half = PITCH * 2.5 + 0.05;
    g.tex(Tex::Metal);
    for s in [-1.0f32, 1.0] {
        // Dos raíles por piso y las patas con ruedas.
        for y in [TOP - R * 0.82, 0.42] {
            g.capsule(Vec3::new(s * 0.085, y, -half), Vec3::new(s * 0.085, y, half), 0.017, 0.017, CREAM);
        }
        for z in [-half, half] {
            g.capsule(Vec3::new(s * 0.17, 0.10, z), Vec3::new(s * 0.10, TOP - 0.10, z), 0.022, 0.022, NAVY);
            g.capsule(Vec3::new(-0.17, 0.42, z), Vec3::new(0.17, 0.42, z), 0.017, 0.017, NAVY);
            g.ball(Vec3::new(s * 0.17, 0.055, z), 0.055, hex(0x2a2f36));
        }
    }
    // Chapa con la ola.
    g.tex(Tex::Plain).rounded_box(Vec3::new(0.0, 0.66, half + 0.02), Vec3::new(0.15, 0.13, 0.015), 0.03, CORAL);
    g.rounded_box(Vec3::new(0.0, 0.66, half + 0.035), Vec3::new(0.10, 0.03, 0.012), 0.02, CREAM);
    g
}

/// Aro de color a los pies de un jugador, colgado de él.
pub fn halo(kit: &mut Kit, avatar: Entity, i: usize) {
    let c = PLAYER_COLORS[i];
    let m = kit.material("aro de la cancha", c.with_alpha(0.85), |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, depth_bias: 60.0, ..default() });
    let mesh = kit.cached("aro de la cancha", || {
        let mut g = Geo::new();
        g.lathe(Vec3::ZERO, &[(1.0, 0.0), (0.78, 0.0)], 36, Color::WHITE);
        g
    });
    let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_xyz(0.0, 0.035, 0.0).with_scale(Vec3::new(0.55, 1.0, 0.55)), NotShadowCaster)).id();
    kit.commands.entity(avatar).add_child(e);
}

/// Flecha que señala desde arriba a quien lleva el balón.
pub fn pointer(kit: &mut Kit) -> Entity {
    let glow = kit.mats.glow.clone();
    let mesh = kit.cached("flecha del balón", || {
        let mut g = Geo::new();
        let mut c = Geo::new();
        c.cone(Vec3::ZERO, 0.15, 0.24, hex(0xffb020));
        g.append(&c, Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::PI)));
        g
    });
    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(glow), Transform::from_xyz(0.0, -50.0, 0.0), NotShadowCaster)).id()
}

/// Sombra del balón: un disco de radio 1 pegado al suelo.
pub fn shade(kit: &mut Kit) -> Entity {
    let m = kit.material("sombra de balón", Color::srgba(0.05, 0.08, 0.12, 0.40), |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, depth_bias: 40.0, ..default() });
    let mesh = kit.cached("sombra de balón", || { let mut g = Geo::new(); g.disc(Vec3::ZERO, 1.0, Color::WHITE); g });
    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_scale(Vec3::splat(0.1)), NotShadowCaster)).id()
}

// ---------------------------------------------------------------- Fotos de las tarjetas

/// Escena de tarjeta: la canasta a la izquierda y la playa detrás.
fn shore(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let (hoop, net) = (kit.cached("canasta", hoop), kit.cached("red de canasta", net));
    let (toy, mesh, glow) = (kit.mats.toy.clone(), kit.mats.net.clone(), kit.mats.glow.clone());
    // El aro queda en (−1,75, 3,05, −0,9) y mira hacia quien tira.
    let turn = Quat::from_rotation_y(1.05);
    let at = Transform::from_translation(Vec3::new(-1.75, 0.0, -0.9) - turn * HOOP.with_y(0.0)).with_rotation(turn);
    kids.push(kit.commands.spawn((Mesh3d(hoop), MeshMaterial3d(toy), at)).id());
    kids.push(kit.commands.spawn((Mesh3d(net), MeshMaterial3d(mesh), at * Transform::from_translation(HOOP))).id());
    let mut g = Geo::new();
    g.tex(Tex::Court).block(Vec3::new(0.0, -0.05, -3.0), Vec3::new(14.0, 0.05, 9.0), SEA);
    g.block(Vec3::new(-2.6, -0.045, -1.4), Vec3::new(3.0, 0.05, 2.4), CORAL);
    arc(&mut g, Vec3::new(-1.75, 0.012, -0.9), 3.55, 3.63, 0.0, TAU, CREAM);
    g.tex(Tex::Sand).block(Vec3::new(0.0, -0.06, -16.0), Vec3::new(40.0, 0.05, 6.0), hex(0xf6e2b4));
    g.tex(Tex::Wood);
    for k in 0..33 {
        g.slat(Vec3::new(k as f32 * 0.8 - 13.0, 0.5, -10.6), Vec3::new(0.37, 0.52 + 0.1 * (k as f32 * 0.9).sin(), 0.04), [CORAL, hex(0xffa45c), GOLD, hex(0x6fcfc0), SEA, hex(0x6fcfc0), GOLD, hex(0xffa45c)][k % 8]);
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
    let mut g = Geo::new();
    g.tex(Tex::Plain).block(Vec3::new(0.0, 0.9, -34.0), Vec3::new(70.0, 1.9, 0.2), hex(0x3fb6cf));
    kids.push(kit.geo(g, &glow, Transform::IDENTITY));
    for (k, x) in [-7.8f32, 4.6, 7.8].into_iter().enumerate() {
        kids.push(kit.toy(props::palm(x.signum() * 0.3), put(x, 0.0, -13.0 - (k % 2) as f32 * 1.6, k as f32, 1.25)));
    }
    for (k, (x, y)) in [(-9.0f32, 8.6f32), (3.0, 9.6), (13.0, 7.4)].into_iter().enumerate() {
        kids.push(kit.toy(props::cloud(k), put(x, y, -30.0, 0.0, 1.5)));
    }
}

/// Alguien congelado a mitad de un gesto.
fn caught(kit: &mut Kit, who: usize, at: Transform, anim: Anim, action: Action, k: f32) -> Entity {
    let e = kit.avatar_playing(&crate::booth::cast(who), at, anim, 0.3);
    kit.commands.queue(move |world: &mut World| {
        if let Some(mut a) = world.get_mut::<crate::avatar::AvatarAnim>(e) {
            a.scrub(action, k);
        }
    });
    e
}

fn trail(kit: &mut Kit, path: &[Vec3], wide: f32, kids: &mut Vec<Entity>) {
    let mut g = Geo::new();
    g.tex(Tex::Plain).tube_tapered(path, |t| 0.01 + wide * t, Color::WHITE);
    let m = kit.material("estela de tarjeta", Color::srgba(1.0, 1.0, 1.0, 0.42), |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
    kids.push(kit.geo(g, &m, Transform::IDENTITY));
}

/// Un triple que va para dentro, con el carro al lado.
pub fn poster_threes(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    shore(kit, kids);
    let turn = Quat::from_rotation_y(-0.80);
    kids.push(caught(kit, 5, Transform::from_xyz(1.55, 0.24, 1.0).with_rotation(turn), Anim::Idle, Action::JumpShot, 0.66));
    let c = Transform::from_xyz(2.45, 0.0, 0.1).with_rotation(Quat::from_rotation_y(1.1));
    kids.push(kit.toy(cart(), c));
    for j in 0..4 {
        let gold = j == 3;
        let at = c.transform_point(Vec3::new(0.0, TOP + 0.03, (j as f32 - 1.5) * PITCH));
        kids.push(gear::spawn(kit, Piece::Basketball, Look::plain(if gold { GOLD } else { CORAL }), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(j as f32))));
    }
    let (from, to) = (Vec3::new(1.25, 2.35, 1.3), Vec3::new(-0.72, 3.72, 0.35));
    let path: Vec<Vec3> = (0..=18).map(|k| { let t = k as f32 / 18.0; from.lerp(to, t) + Vec3::Y * 0.9 * t * (1.0 - t) }).collect();
    trail(kit, &path, 0.11, kids);
    kids.push(gear::spawn(kit, Piece::Basketball, Look::plain(CORAL), Transform::from_translation(to).with_scale(Vec3::splat(1.5)).with_rotation(Quat::from_rotation_z(0.6))));
    (Vec3::new(0.35, 1.75, 7.6), Vec3::new(0.12, 2.02, 0.0), 0.60, hex(0xa6e1f2))
}

/// Un mate por encima de la defensa.
pub fn poster_street(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    shore(kit, kids);
    let rim = Vec3::new(-1.75, 3.05, -0.9);
    let at = Transform::from_xyz(-1.00, 1.62, -0.45).with_rotation(Quat::from_rotation_y(-1.15));
    let flyer = caught(kit, 1, at, Anim::Idle, Action::JumpShot, 0.50);
    let ball = rim + Vec3::new(0.24, 0.32, 0.16);
    let hand = at.compute_affine().inverse().transform_point3(ball + Vec3::new(0.10, 0.13, 0.04));
    kit.commands.queue(move |world: &mut World| {
        if let Some(mut a) = world.get_mut::<crate::avatar::AvatarAnim>(flyer) {
            a.reach(Limb::RightHand, Target::Local(hand));
            a.reach(Limb::LeftHand, Target::Local(Vec3::new(0.55, 1.35, 0.10)));
        }
    });
    kids.push(flyer);
    kids.push(gear::spawn(kit, Piece::Basketball, Look::plain(CORAL), Transform::from_translation(ball).with_scale(Vec3::splat(1.15))));
    kids.push(caught(kit, 2, Transform::from_xyz(0.85, 0.22, -0.7).with_rotation(Quat::from_rotation_y(-0.9)), Anim::Defend, Action::Rebound, 0.5));
    kids.push(kit.avatar_playing(&crate::booth::cast(4), Transform::from_xyz(2.35, 0.0, 0.9).with_rotation(Quat::from_rotation_y(-0.7)), Anim::Cheer, 0.45));
    let path: Vec<Vec3> = (0..=18).map(|k| { let t = k as f32 / 18.0; Vec3::new(2.6, 0.7, 1.6).lerp(Vec3::new(-0.9, 1.9, -0.1), t) + Vec3::Y * 1.3 * t * (1.0 - t) }).collect();
    trail(kit, &path, 0.16, kids);
    (Vec3::new(0.35, 1.45, 7.4), Vec3::new(0.10, 1.98, 0.0), 0.60, hex(0xffd9b8))
}
