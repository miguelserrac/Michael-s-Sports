//! La bolera del paseo: tarima, ocho pistas, pabellón de madera y velas abierto al mar, y los
//! mecanismos que recogen y plantan los bolos.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::courses::Course;
use super::lane::{self, GUTTER, HALF, LANE};
use super::physics::{BALL, Kind, Motion, PIN_H, Shape, Solid};
use crate::decor::{self, dice, put, xyz};
use crate::gear::{self, Look};
use crate::geo::*;
use crate::kit::Kit;
use crate::state::PLAYER_COLORS;
use crate::textures::{Painter, Tex};
use crate::ui::scenery::CameraRig;

/// La tarima, sobre la explanada: deja sitio debajo a los canalones y al foso.
pub const LIFT: f32 = 0.45;
/// De una pista a la siguiente, y dónde están las dos en las que se juega.
const PITCH: f32 = 1.9;
pub const LANES: [f32; 2] = [-PITCH / 2.0, PITCH / 2.0];
/// Bordes de la tarima.
const SIDE: f32 = 7.75;
const BACK: f32 = 6.6;
const END: f32 = -21.9;
/// Panel que tapa los mecanismos: dónde está y de qué altura a qué altura.
const MASK: f32 = -17.35;
const MASK_Y: (f32, f32) = (1.02, 2.35);

const MAPLE: Color = hex(0xffd79a);
const DARK: Color = hex(0x9a6238);
const TEAK: Color = hex(0xc58a55);
/// Ancho del murete entre dos pistas, a cada lado.
const RIM: f32 = PITCH / 2.0 - HALF - GUTTER;
const POST: Color = hex(0xb87a48);
const NAVY: Color = hex(0x1f3350);
const RED: Color = hex(0xe5484d);
pub const CORAL: Color = hex(0xff7a66);
const SEA: Color = hex(0x2fb5b0);
const PEARL: Color = hex(0xfaf3e4);
const STEEL: Color = hex(0x8e99a6);

/// Lo fijo que se esconde mientras se juega encima.
#[derive(Component, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fixture {
    /// Los bolos quietos de las dos pistas del centro: ahí se plantan los de verdad.
    Pins,
    /// Las cuatro pistas del centro enteras, para dejar sitio a una gigante.
    Lanes,
}

/// Enseña y esconde lo fijo: hasta `Pins`, solo los bolos; hasta `Lanes`, todo el centro.
pub fn clear(q: &mut Query<(&Fixture, &mut Visibility)>, upto: Option<Fixture>) {
    for (f, mut v) in q {
        let want = if upto.is_some_and(|u| *f <= u) { Visibility::Hidden } else { Visibility::Inherited };
        v.set_if_neq(want);
    }
}

/// Plano de entrada, mientras salen las instrucciones: la bolera entera, con el volcán al fondo.
pub fn overview(rig: &mut CameraRig) {
    rig.cut_to(Vec3::new(2.9, LIFT + 2.75, 6.3), Vec3::new(-0.3, LIFT + 1.05, -9.0), 0.80);
    rig.drift(0.05, 0.06);
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Bloque entre dos esquinas.
fn slab(g: &mut Geo, a: Vec3, b: Vec3, c: Color) {
    g.block((a + b) / 2.0, (b - a).abs() / 2.0, c);
}

// ---------------------------------------------------------------- Pistas

/// Marcas de puntería: puntos cerca de la falta y siete flechas a cuatro metros y pico.
fn marks(g: &mut Geo, half: f32) {
    g.tex(Tex::Plain);
    for k in -3i32..=3 {
        let x = k as f32 * half * 0.27;
        g.disc(v(x, 0.004, -2.0), 0.016, DARK);
        let z = -4.75 + k.abs() as f32 * 0.17;
        let up = |p: Vec2| v(x + p.x, 0.004, z - p.y);
        g.fan(up(Vec2::new(0.0, 0.05)), &[up(Vec2::new(0.0, 0.17)), up(Vec2::new(-0.032, 0.0)), up(Vec2::new(0.032, 0.0)), up(Vec2::new(0.0, 0.17))], |_| Vec3::Y, DARK);
    }
}

/// Canalón de media caña a lo largo de Z.
fn gutter(g: &mut Geo, x: f32, a: f32, b: f32) {
    let r = GUTTER / 2.0;
    g.tex(Tex::Concrete).surface(14, 2, false, |u, w| {
        let t = PI * u;
        v(x + r * t.cos(), -0.015 - 0.085 * t.sin(), a + (b - a) * (1.0 - w))
    }, |_, _| hex(0x8592a3));
}

/// Una pista entera de media anchura `half`, con los bolos en `front` y las tablas hasta `end`.
fn boards(g: &mut Geo, half: f32, front: f32, end: f32) {
    // Arce claro al principio y al final; pino algo más tostado en medio, como las de siempre.
    for (a, b, c) in [(0.0, -4.6, MAPLE), (-4.6, -front + 0.6, mix(MAPLE, hex(0xe2ae6c), 0.55)), (-front + 0.6, -end, MAPLE)] {
        g.tex(Tex::Varnish);
        slab(g, v(-half, -0.2, a), v(half, 0.0, b), c);
    }
    g.tex(Tex::Plain);
    slab(g, v(-half, -0.05, 0.03), v(half, 0.003, -0.03), hex(0x2f2a2c));
    marks(g, half);
    for k in [-1.0f32, 1.0] {
        gutter(g, k * (half + GUTTER / 2.0), 0.0, -end);
        g.tex(Tex::Wood);
        slab(g, v(k * (half + GUTTER), -0.2, 0.0), v(k * (half + GUTTER + RIM), 0.055, -front + 0.7), hex(0xe9a467));
        g.tex(Tex::Plain);
        slab(g, v(k * (half + GUTTER + RIM - 0.05), 0.04, 0.0), v(k * (half + GUTTER + RIM), 0.062, -front + 0.7), SEA);
    }
}

/// Final de una pista: costados que guardan los bolos, foso y cortina.
fn pit(g: &mut Geo, half: f32, front: f32, rows: f32) {
    let (side, back) = (half + GUTTER, -front - rows - lane::PIT);
    for k in [-1.0f32, 1.0] {
        g.tex(Tex::Plain);
        slab(g, v(k * side, -0.35, -front + 0.7), v(k * (side + RIM), if rows > 0.0 { 0.75 } else { 1.05 }, back), hex(0x57c1c4));
        slab(g, v(k * (side - 0.004), 0.42, -front + 0.72), v(k * side, 0.50, back), PEARL);
        slab(g, v(k * (side - 0.004), 0.32, -front + 0.72), v(k * side, 0.38, back), CORAL);
    }
    g.tex(Tex::Velvet);
    slab(g, v(-side, -0.38, -front - rows - lane::DECK), v(side, -0.30, back), hex(0x2a3142));
    // Cortina con sus pliegues, para que los bolos no se escapen.
    let c = decor::curtain(side * 2.0, 1.5, hex(0x3f7fb0));
    g.append(&c, xyz(0.0, -0.35, back + 0.12));
}

/// El panel de una pista: un trozo del mural, con su número y su triángulo de luces.
fn mask(g: &mut Geo, half: f32) {
    g.tex(Tex::Wood);
    slab(g, v(-half, MASK_Y.0 - 0.07, MASK + 0.05), v(half, MASK_Y.0, MASK - 0.10), TEAK);
    slab(g, v(-half, MASK_Y.1, MASK + 0.07), v(half, MASK_Y.1 + 0.09, MASK - 0.12), TEAK);
    slab(g, v(-half, MASK_Y.0, MASK - 0.02), v(half, MASK_Y.1, MASK - 0.10), NAVY);
}

/// Mural de todo el ancho: olas, sol y bolos por el aire. Cada panel enseña su trozo.
fn mural() -> Image {
    let w = SIDE / (MASK_Y.1 - MASK_Y.0) * 2.0;
    let mut p = Painter::sized(1536, Vec2::new(w, 1.0), hex(0xb9ecf5));
    p.circle(Vec2::new(0.0, -0.25), 0.78, hex(0xffe3a1)).circle(Vec2::new(0.0, -0.25), 0.6, hex(0xffc857));
    let line = |k: f32, x: f32| -0.18 - 0.34 * k + 0.13 * (x * (1.7 - 0.2 * k) + k * 2.1).sin() + 0.05 * (x * 3.9 + k).sin();
    for (k, c) in [(0.0, hex(0x57c4d2)), (0.7, hex(0x2fa7bd)), (1.5, hex(0x1d7fa3))] {
        p.fill(PEARL, |q| q.y - line(k, q.x) - 0.045);
        p.fill(c, |q| q.y - line(k, q.x));
    }
    // Bolos y bolas saltando entre la espuma.
    for k in 0..15 {
        let x = -w + (k as f32 + 0.5) * w * 2.0 / 15.0 + 0.3 * (dice(k) - 0.5);
        let (y, a) = (0.18 + 0.4 * (dice(k + 40) - 0.4), (dice(k + 9) - 0.5) * 2.2);
        let at = |q: Vec2| Vec2::new(x, y) + Vec2::from_angle(a).rotate(q);
        if k % 4 == 2 {
            let c = PLAYER_COLORS[k % 8];
            p.circle(Vec2::new(x, y), 0.25, c).circle(Vec2::new(x - 0.07, y + 0.1), 0.028, NAVY).circle(Vec2::new(x + 0.02, y + 0.13), 0.028, NAVY).circle(Vec2::new(x + 0.03, y + 0.04), 0.028, NAVY);
        } else {
            p.line(&[at(Vec2::new(0.0, -0.2)), at(Vec2::new(0.0, -0.06))], 0.115, PEARL).line(&[at(Vec2::new(0.0, -0.06)), at(Vec2::new(0.0, 0.22))], 0.052, PEARL).circle(at(Vec2::new(0.0, 0.25)), 0.075, PEARL);
            p.line(&[at(Vec2::new(-0.05, 0.12)), at(Vec2::new(0.05, 0.12))], 0.017, RED);
        }
    }
    p.image()
}

fn mural_piece(kit: &mut Kit, x: f32, half: f32) -> Entity {
    let paint = kit.surface("mural de la bolera", 0, mural);
    let mut g = Geo::new();
    g.tex(Tex::Own).fan(v(0.0, (MASK_Y.0 + MASK_Y.1) / 2.0, 0.0), &[v(half, MASK_Y.0, 0.0), v(half, MASK_Y.1, 0.0), v(-half, MASK_Y.1, 0.0), v(-half, MASK_Y.0, 0.0), v(half, MASK_Y.0, 0.0)], |_| Vec3::Z, Color::WHITE);
    g.map_uv(|p| Vec2::new((p.x + x + SIDE) / (2.0 * SIDE), 1.0 - (p.y - MASK_Y.0) / (MASK_Y.1 - MASK_Y.0)));
    kit.geo(g, &paint, xyz(x, 0.0, MASK - 0.012))
}

/// El centro del mural en grande, tras el foso de una pista que ocupa cuatro.
pub fn backdrop(kit: &mut Kit) -> Entity {
    let paint = kit.surface("mural de la bolera", 0, mural);
    let mesh = kit.cached("fondo de pista", || {
        let (half, low, high) = (PITCH * 2.0 - 0.02, 1.0, 3.3);
        let mut g = Geo::new();
        g.tex(Tex::Own).fan(v(0.0, (low + high) / 2.0, 0.0), &[v(half, low, 0.0), v(half, high, 0.0), v(-half, high, 0.0), v(-half, low, 0.0), v(half, low, 0.0)], |_| Vec3::Z, Color::WHITE);
        // El sol queda en medio y se ven las olas de un lado a otro.
        g.map_uv(|p| Vec2::new(0.5 + p.x / (high - low) * (MASK_Y.1 - MASK_Y.0) / (2.0 * SIDE), 1.0 - (p.y - low) / (high - low)));
        g
    });
    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(paint), xyz(0.0, LIFT, END + 0.13))).id()
}

// ---------------------------------------------------------------- Bolos

/// Bolo ligero, para los que solo adornan y para los cien.
pub fn light_pin(kit: &mut Kit) -> Handle<Mesh> {
    kit.cached("bolo ligero", || {
        let mut g = Geo::new();
        let rows = [(0.0, 0.0), (0.026, 0.0), (0.036, 0.03), (0.048, 0.07), (0.0605, 0.118), (0.056, 0.16), (0.036, 0.215), (0.0245, 0.243), (0.0225, 0.27), (0.0285, 0.31), (0.0322, 0.35), (0.026, 0.372), (0.0, PIN_H)];
        g.tex(Tex::Plain).surface(14, 26, true, |u, w| {
            let y = w * PIN_H;
            let k = rows.iter().rposition(|r| r.1 <= y).unwrap_or(1).clamp(1, rows.len() - 2);
            let (a, b) = (rows[k], rows[k + 1]);
            let r = a.0 + (b.0 - a.0) * ((y - a.1) / (b.1 - a.1)).clamp(0.0, 1.0);
            let t = -u * TAU;
            v(t.cos() * r, y, t.sin() * r)
        }, |p, _| if (0.228..0.248).contains(&p.y) || (0.258..0.278).contains(&p.y) { RED } else { hex(0xfbf8f0) });
        g
    })
}

// ---------------------------------------------------------------- Recinto

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let up = xyz(0.0, LIFT, 0.0);
    let mut g = Geo::new();
    floor(&mut g);
    pavilion(&mut g);
    furniture(&mut g);
    kids.push(kit.toy(g, up));
    // Las pistas, de una en una: las cuatro del centro se pueden esconder.
    let mesh = kit.cached("pista de bolos", || {
        let mut g = Geo::new();
        boards(&mut g, HALF, LANE, LANE + lane::DECK);
        pit(&mut g, HALF, LANE, 0.0);
        mask(&mut g, PITCH / 2.0);
        g
    });
    let (toy, pin) = (kit.mats.toy.clone(), light_pin(kit));
    let center = rack(kit, 0.0);
    kit.commands.entity(center).insert(Fixture::Lanes);
    kids.push(center);
    for k in 0..8 {
        let x = (k as f32 - 3.5) * PITCH;
        let lane = kit.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(toy.clone()), xyz(x, LIFT, 0.0), Visibility::Inherited)).id();
        let painted = mural_piece(kit, x, PITCH / 2.0);
        kit.commands.entity(painted).insert(xyz(0.0, 0.0, MASK - 0.012));
        let pins = kit.root(Transform::IDENTITY);
        for p in lane::ten() {
            let e = kit.commands.spawn((Mesh3d(pin.clone()), MeshMaterial3d(toy.clone()), xyz(p.x, 0.0, p.y))).id();
            kit.commands.entity(pins).add_child(e);
        }
        kit.adopt(lane, &[painted, pins]);
        if x.abs() < 1.0 {
            kit.commands.entity(pins).insert(Fixture::Pins);
        }
        if x.abs() < 3.0 {
            kit.commands.entity(lane).insert(Fixture::Lanes);
        }
        kids.push(lane);
    }
    let glass = kit.surface("rótulo de la bolera", 0, sign);
    let mut g = Geo::new();
    g.tex(Tex::Own).fan(Vec3::ZERO, &[v(1.7, -0.42, 0.0), v(1.7, 0.42, 0.0), v(-1.7, 0.42, 0.0), v(-1.7, -0.42, 0.0), v(1.7, -0.42, 0.0)], |_| Vec3::Z, Color::WHITE);
    g.map_uv(|p| Vec2::new(p.x / 3.4 + 0.5, 0.5 - p.y / 0.84));
    let mesh = kit.commands.spawn((MeshMaterial3d(glass), xyz(0.0, LIFT + 3.02, MASK + 0.2))).id();
    let board = kit.cached("rótulo de la bolera", || g);
    kit.commands.entity(mesh).insert(Mesh3d(board));
    kids.push(mesh);
}

fn sign() -> Image {
    let mut p = Painter::sized(768, Vec2::new(4.05, 1.0), NAVY);
    p.rect(Vec2::ZERO, Vec2::new(3.9, 0.86), 0.2, CORAL).rect(Vec2::ZERO, Vec2::new(3.74, 0.70), 0.14, hex(0xfff3dc));
    p.text("BOLERA DEL PASEO", Vec2::ZERO, 0.0, 0.46, hex(0xc93a35));
    p.image()
}

/// Tarima, zona de tiro y foso corrido bajo las pistas.
fn floor(g: &mut Geo) {
    // Zona de tiro: tarima barnizada, con su junta oscura en la falta.
    g.tex(Tex::Varnish);
    slab(g, v(-SIDE, -0.12, 0.0), v(SIDE, 0.0, 3.6), hex(0xe9bd84));
    g.tex(Tex::Wood);
    slab(g, v(-SIDE, -0.12, 3.6), v(SIDE, 0.0, BACK), TEAK);
    // Zócalo alrededor y suelo oscuro debajo de las pistas.
    g.tex(Tex::Concrete);
    slab(g, v(-SIDE, -LIFT - 0.1, BACK - 0.02), v(SIDE, -0.12, -0.2), hex(0xd8cbb6));
    slab(g, v(-SIDE, -LIFT - 0.1, 0.0), v(SIDE, -0.21, -LANE - lane::DECK), hex(0x4a505c));
    slab(g, v(-SIDE, -LIFT - 0.1, -LANE - lane::DECK), v(SIDE, -0.39, END), hex(0x3a404c));
    for k in [-1.0f32, 1.0] {
        g.tex(Tex::Wood);
        slab(g, v(k * (SIDE - 0.02), -LIFT - 0.1, BACK), v(k * (SIDE + 0.14), 0.05, END), POST);
        slab(g, v(k * 7.52, -0.2, 0.0), v(k * SIDE, 0.05, END), PEARL);
    }
    slab(g, v(-SIDE - 0.14, -LIFT - 0.1, END), v(SIDE + 0.14, MASK_Y.1, END - 0.14), PEARL);
    // Escalones hacia el paseo.
    for k in 0..3 {
        let y = -0.15 * (k + 1) as f32;
        slab(g, v(-3.2, -LIFT - 0.1, BACK - 0.05), v(3.2, y + 0.0, BACK + 0.32 * (k + 1) as f32), if k % 2 == 0 { TEAK } else { lighten(TEAK, 0.12) });
    }
}

/// Pórticos de madera con velas entre ellos: dan sombra y dejan ver el mar y el volcán.
fn pavilion(g: &mut Geo) {
    let ribs = [6.2f32, 0.6, -5.0, -10.6, -16.2, -21.8];
    let (low, high) = (3.7, 5.3);
    let arch = |x: f32| low + (high - low) * (1.0 - (x / SIDE).powi(2));
    for z in ribs {
        g.tex(Tex::Wood);
        for k in [-1.0f32, 1.0] {
            g.block(v(k * SIDE, low / 2.0, z), v(0.12, low / 2.0, 0.12), POST);
            g.block(v(k * SIDE, 0.16, z), v(0.17, 0.16, 0.17), PEARL);
            g.tube(&[v(k * SIDE, low - 0.9, z), v(k * (SIDE - 0.5), low - 0.25, z), v(k * (SIDE - 1.2), arch(SIDE - 1.2) - 0.06, z)], 0.055, POST);
        }
        g.tube(&(0..=20).map(|i| { let x = (i as f32 / 10.0 - 1.0) * (SIDE + 0.35); v(x, arch(x), z) }).collect::<Vec<_>>(), 0.10, POST);
    }
    for x in [-SIDE, -SIDE / 2.0, 0.0, SIDE / 2.0, SIDE] {
        g.tube(&[v(x, arch(x) + 0.05, ribs[0] + 0.4), v(x, arch(x) + 0.05, ribs[5] - 0.3)], 0.06, POST);
    }
    // Velas de lino combadas, a franjas anchas con huecos por los que entra el sol.
    for (i, w) in ribs.windows(2).enumerate() {
        for k in 0..6 {
            if (k + i) % 3 == 2 {
                continue;
            }
            let (a, b) = ((k as f32 / 3.0 - 1.0) * SIDE + 0.12, ((k + 1) as f32 / 3.0 - 1.0) * SIDE - 0.12);
            let c = [hex(0xffe9b8), lighten(CORAL, 0.35), hex(0xffd37a), lighten(SEA, 0.5)][(k * 2 + i) % 4];
            for side in [1.0f32, -1.0] {
                g.tex(Tex::Linen).surface(10, 10, false, |u, q| {
                    let u = if side > 0.0 { u } else { 1.0 - u };
                    let (x, z) = (a + (b - a) * u, w[0] + (w[1] - w[0]) * q);
                    v(x, arch(x) + 0.12 - 0.34 * (PI * q).sin() * (PI * u).sin().max(0.0).sqrt() + side * 0.006, z)
                }, |_, _| if side > 0.0 { c } else { through(c) });
            }
        }
    }
    for w in ribs.windows(2).take(4) {
        for k in [-1.0f32, 1.0] {
            decor::string_lights(g, v(k * SIDE, low - 0.1, w[0]), v(k * SIDE, low - 0.1, w[1]), 0.45);
        }
    }
    decor::string_lights(g, v(-SIDE, low + 0.1, 0.6), v(SIDE, low + 0.1, 0.6), -0.9);
    // Barandilla con lona, abierta al frente del paseo.
    for k in [-1.0f32, 1.0] {
        for w in ribs.windows(2) {
            g.tex(Tex::Wood).tube(&[v(k * SIDE, 0.95, w[0]), v(k * SIDE, 0.95, w[1])], 0.045, POST);
            for i in 1..8 {
                let z = w[0] + (w[1] - w[0]) * i as f32 / 8.0;
                g.block(v(k * SIDE, 0.48, z), v(0.025, 0.46, 0.025), PEARL);
            }
        }
    }
}

/// El lino deja pasar el sol: por debajo se ve más vivo de lo que daría su sombra.
fn through(c: Color) -> Color {
    let c = c.to_linear();
    Color::linear_rgb(c.red * 2.3, c.green * 2.2, c.blue * 2.0)
}

/// Lo de la zona de tiro: retorno de bolas, sofás, mesas, estantería y plantas.
fn furniture(g: &mut Geo) {
    for x in [-PITCH * 2.0, PITCH * 2.0] {
        g.append(&ball_return(), xyz(x, 0.0, 0.0));
        for k in 0..5 {
            let c = PLAYER_COLORS[(k * 3 + (x > 0.0) as usize) % 8];
            g.tex(Tex::Plain).ellipsoid_res(slot(k) + v(x, 0.0, 0.0), Vec3::splat(BALL), mix(c, NAVY, 0.1), 24, 16);
        }
    }
    // Pantallas colgadas sobre cada par de pistas.
    for x in [-PITCH * 3.0, -PITCH, PITCH, PITCH * 3.0] {
        g.tex(Tex::Metal);
        for k in [-0.5f32, 0.5] {
            g.tube(&[v(x + k, 3.55, -3.2), v(x + k, 4.9, -3.2)], 0.018, STEEL);
        }
        g.tex(Tex::Wood).rounded_box(v(x, 3.24, -3.2), v(0.86, 0.33, 0.07), 0.04, POST);
        g.tex(Tex::Plain);
        slab(g, v(x - 0.80, 2.96, -3.125), v(x + 0.80, 3.52, -3.12), hex(0x15324a));
        g.tex(Tex::Lamp);
        for r in 0..3 {
            let c = PLAYER_COLORS[(r * 2 + (x > 0.0) as usize) % 8];
            slab(g, v(x - 0.74, 3.37 - r as f32 * 0.17, -3.12), v(x - 0.64, 3.46 - r as f32 * 0.17, -3.115), mix(c, NAVY, 0.25));
            for k in 0..10 {
                let a = x - 0.58 + k as f32 * 0.133;
                slab(g, v(a, 3.37 - r as f32 * 0.17, -3.12), v(a + 0.11, 3.46 - r as f32 * 0.17, -3.115), mix(hex(0x2f6f92), hex(0x9fe0ea), if dice(k + r * 11) > 0.6 { 0.7 } else { 0.1 }));
            }
        }
    }
    // Sofás corridos y mesas al fondo, junto a los escalones.
    for k in [-1.0f32, 1.0] {
        g.append(&sofa(), put(k * 5.4, 0.0, 5.7, PI, 1.0));
        g.append(&sofa(), put(k * 7.0, 0.0, 2.6, -k * PI / 2.0, 1.0));
        g.append(&table(k as i32), put(k * 5.4, 0.0, 4.45, 0.0, 1.0));
        g.append(&plant(3 + k as i32), xyz(k * 7.15, 0.0, 5.75));
        g.append(&plant(9 + k as i32), xyz(k * 3.65, 0.0, 6.1));
        g.append(&shelf(k as i32), put(k * 7.35, 0.0, 0.62, -k * PI / 2.0, 1.0));
    }
}

/// Sitio de cada bola en el retorno.
pub fn slot(k: usize) -> Vec3 {
    v(0.0, 0.66, 1.62 + (k % 8) as f32 * 0.225)
}

/// Un retorno suelto: en la pista grande va a un lado para no taparla.
pub fn rack(kit: &mut Kit, x: f32) -> Entity {
    let mesh = kit.cached("retorno de bolas", ball_return);
    let toy = kit.mats.toy.clone();
    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), xyz(x, LIFT, 0.0), Visibility::Inherited)).id()
}

/// Retorno de bolas: la boca por la que salen y el carril en el que esperan.
fn ball_return() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Wood).rounded_box(v(0.0, 0.25, 2.35), v(0.10, 0.25, 0.95), 0.04, NAVY);
    g.tex(Tex::Plain).rounded_box(v(0.0, 0.47, 2.38), v(0.17, 0.035, 1.07), 0.03, CORAL);
    g.tex(Tex::Metal);
    for k in [-1.0f32, 1.0] {
        g.tube(&[v(k * 0.075, 0.545, 1.35), v(k * 0.075, 0.585, 1.5), v(k * 0.075, 0.585, 3.32), v(k * 0.075, 0.66, 3.42)], 0.016, STEEL);
    }
    // Capota redondeada con la boca oscura.
    g.tex(Tex::Plain).surface(20, 14, false, |u, w| {
        let a = PI * (1.0 - u);
        let open = (w * PI / 2.0).sin();
        v(0.235 * a.cos() * open, 0.44 + (0.16 + 0.24 * open) * a.sin(), 0.92 + 0.42 * w)
    }, |p, _| if p.z > 1.27 { PEARL } else { CORAL });
    g.fan(v(0.0, 0.58, 1.33), &(0..=16).map(|i| { let a = PI * i as f32 / 16.0; v(0.225 * a.cos(), 0.45 + 0.385 * a.sin(), 1.33) }).collect::<Vec<_>>(), |_| Vec3::Z, hex(0x1a2030));
    g
}

fn sofa() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Wood);
    slab(&mut g, v(-1.35, 0.0, -0.36), v(1.35, 0.14, 0.34), POST);
    g.tex(Tex::Linen);
    for k in 0..3 {
        let x = (k as f32 - 1.0) * 0.88;
        g.rounded_box(v(x, 0.29, 0.0), v(0.42, 0.14, 0.36), 0.07, SEA);
        g.rounded_box_q(v(x, 0.66, -0.30), Quat::from_rotation_x(-0.18), v(0.42, 0.28, 0.10), 0.07, lighten(SEA, 0.12));
    }
    for (x, c) in [(-1.0, CORAL), (0.95, hex(0xffd166))] {
        g.rounded_box_q(v(x, 0.60, -0.10), Quat::from_euler(EulerRot::YXZ, 0.3 * x, -0.35, 0.2), v(0.19, 0.19, 0.07), 0.06, c);
    }
    g
}

/// Mesita con vasos.
fn table(seed: i32) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Metal).cylinder(Vec3::ZERO, 0.24, 0.03, 0.01, STEEL).cylinder(Vec3::ZERO, 0.035, 0.62, 0.01, STEEL);
    g.tex(Tex::Wood).cylinder(v(0.0, 0.62, 0.0), 0.46, 0.05, 0.02, lighten(TEAK, 0.15));
    for k in 0..3 {
        let a = k as f32 * 2.1 + seed as f32;
        let at = v(0.24 * a.cos(), 0.67, 0.24 * a.sin());
        let c = [CORAL, hex(0xffc857), SEA][k];
        g.tex(Tex::Plain).lathe(at, &[(0.0, 0.0), (0.035, 0.0), (0.045, 0.13), (0.040, 0.13), (0.0, 0.115)], 16, c);
        g.tube(&[at + v(0.0, 0.10, 0.0), at + v(0.03, 0.21, 0.01)], 0.005, PEARL);
    }
    g
}

fn plant(seed: i32) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Concrete).lathe(Vec3::ZERO, &[(0.0, 0.0), (0.17, 0.0), (0.24, 0.42), (0.20, 0.42), (0.19, 0.36), (0.0, 0.36)], 24, PEARL);
    for k in 0..11 {
        let a = k as f32 * 2.4 + seed as f32;
        let (out, high) = (0.34 + 0.22 * dice(k + 60), 0.75 + 0.5 * dice(k + seed.unsigned_abs() as usize));
        let dir = v(a.cos(), 0.0, a.sin());
        let c = mix(hex(0x2f8f4e), hex(0x7cc35a), dice(k + 13));
        for side in [1.0f32, -1.0] {
            g.tex(Tex::Leaf).surface(4, 8, false, |u, w| {
                let wide = 0.085 * (PI * (0.08 + 0.92 * w)).sin() * (u - 0.5) * 2.0 * side;
                let across = v(-dir.z, 0.0, dir.x);
                Vec3::Y * (0.36 + high * (1.6 * w - w * w * 0.95)) + dir * (out * w * w + 0.04) + across * wide + Vec3::Y * wide.abs() * 0.35
            }, |_, _| c);
        }
    }
    g
}

/// Estantería con bolas de todos los colores.
fn shelf(seed: i32) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Wood);
    for x in [-0.62f32, 0.62] {
        slab(&mut g, v(x - 0.03, 0.0, -0.17), v(x + 0.03, 1.32, 0.17), POST);
    }
    for r in 0..3 {
        let y = 0.16 + r as f32 * 0.42;
        g.tex(Tex::Wood);
        slab(&mut g, v(-0.6, y, -0.16), v(0.6, y + 0.04, 0.16), TEAK);
        for k in 0..5 {
            let c = PLAYER_COLORS[(k * 3 + r * 5 + seed.unsigned_abs() as usize) % 8];
            g.tex(Tex::Plain).ellipsoid_res(v((k as f32 - 2.0) * 0.235, y + 0.04 + BALL, 0.0), Vec3::splat(BALL), mix(c, if (k + r) % 3 == 0 { PEARL } else { NAVY }, 0.18), 20, 14);
        }
    }
    g
}

// ---------------------------------------------------------------- Mecanismos

/// Barredora: una pala con sus dos brazos.
pub fn rake(kit: &mut Kit, half: f32) -> Entity {
    let mut g = Geo::new();
    let w = half + GUTTER - 0.03;
    g.tex(Tex::Plain).rounded_box(v(0.0, 0.15, 0.0), v(w, 0.14, 0.03), 0.02, CORAL);
    g.tex(Tex::Plain);
    slab(&mut g, v(-w * 0.96, 0.13, 0.031), v(w * 0.96, 0.17, 0.034), PEARL);
    g.tex(Tex::Metal);
    for k in [-1.0f32, 1.0] {
        g.tube(&[v(k * w * 0.92, 0.2, 0.0), v(k * w * 0.92, 1.35, -0.05)], 0.022, STEEL);
    }
    kit.toy(g, xyz(0.0, 5.0, 0.0))
}

/// Mesa que sujeta los bolos por el cuello, con un hueco para cada uno. Su origen es la madera
/// cuando está abajo del todo.
pub fn table_of(kit: &mut Kit, half: f32) -> Entity {
    let mut g = Geo::new();
    let w = half + GUTTER - 0.05;
    let z = -LANE - 1.5 * lane::ROW;
    g.tex(Tex::Metal).rounded_box(v(0.0, 0.50, z), v(w, 0.05, 0.62), 0.03, STEEL);
    g.tex(Tex::Plain).rounded_box(v(0.0, 0.46, z + 0.62), v(w, 0.07, 0.02), 0.015, SEA);
    for p in lane::ten() {
        g.tex(Tex::Metal).lathe(v(p.x, 0.30, p.y), &[(0.056, 0.0), (0.056, 0.15), (0.050, 0.15), (0.050, 0.0), (0.056, 0.0)], 14, mix(STEEL, NAVY, 0.35));
    }
    kit.toy(g, xyz(0.0, 5.0, 0.0))
}

/// Diez luces sobre la pista que dicen qué bolos siguen en pie: las apagadas van en una sola
/// malla y cada encendida es una entidad.
pub fn lights(kit: &mut Kit, x: f32) -> Vec<Entity> {
    let at = |p: Vec2| v(p.x * 0.72, 2.12 + (p.y + LANE) * 0.68, 0.0);
    let mut g = Geo::new();
    g.tex(Tex::Plain).rounded_box(v(0.0, 1.85, 0.0), v(0.45, 0.42, 0.02), 0.02, hex(0x14263c));
    for p in lane::ten() {
        g.disc_z(at(p) + Vec3::Z * 0.022, 0.066, hex(0x33465c));
    }
    let board = kit.toy(g, xyz(x, LIFT, MASK + 0.02));
    let mesh = kit.cached("luz de bolo", || {
        let mut g = Geo::new();
        g.tex(Tex::Lamp).disc_z(Vec3::ZERO, 0.056, hex(0xfff1c4));
        g
    });
    let toy = kit.mats.toy.clone();
    let mut out: Vec<Entity> = lane::ten().into_iter().map(|p| kit.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(toy.clone()), Transform::from_translation(at(p) + v(x, LIFT, MASK + 0.046)))).id()).collect();
    out.push(board);
    out
}

/// Focos que alumbran los bolos de una pista en juego, escondidos tras el panel.
pub fn glow(kit: &mut Kit, x: f32, deep: f32) -> Entity {
    let (z, power) = if deep > LANE { (-deep + 1.0, 95_000.0) } else { (-deep + 0.3, 48_000.0) };
    crate::play::fx::lamp(kit, v(x, LIFT + 1.35, z), hex(0xfff0d2), power, 5.5)
}

/// Bolo de verdad, de los que caen.
pub fn pin(kit: &mut Kit, light: bool) -> Entity {
    if light {
        let (mesh, toy) = (light_pin(kit), kit.mats.toy.clone());
        return kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), xyz(0.0, -5.0, 0.0))).id();
    }
    gear::spawn(kit, gear::Piece::Pin, Look::plain(RED), xyz(0.0, -5.0, 0.0))
}

// ---------------------------------------------------------------- Pistas especiales

/// Relleno a los lados de una pista que ocupa el centro: tarima hasta las pistas de fuera.
fn aprons(g: &mut Geo, half: f32) {
    let out = PITCH * 2.0;
    for k in [-1.0f32, 1.0] {
        g.tex(Tex::Wood);
        slab(g, v(k * half, -0.2, 0.0), v(k * out, 0.0, END + 0.05), mix(TEAK, DARK, 0.35));
        g.tex(Tex::Plain);
        slab(g, v(k * (out - 0.1), 0.0, 0.0), v(k * (out - 0.04), 0.012, END + 0.05), CORAL);
        for i in 0..6 {
            let at = v(k * (half + out) / 2.0, 0.0, -2.6 - i as f32 * 3.3);
            if out - half > 1.0 {
                g.append(&plant(i * 3 + k as i32), Transform::from_translation(at).with_scale(Vec3::splat(0.8)));
            }
        }
    }
}

/// La pista gigante de los cien bolos, con su portada de bombillas.
pub fn giant() -> Geo {
    let mut g = Geo::new();
    let half = lane::WIDE;
    boards(&mut g, half, LANE, LANE + lane::DEEP + lane::DECK);
    pit(&mut g, half, LANE, lane::DEEP - lane::PIT + 1.6);
    aprons(&mut g, half + GUTTER + RIM);
    // Tablero blanco que remata el mural por arriba.
    g.tex(Tex::Wood);
    slab(&mut g, v(-PITCH * 2.0, 3.28, END + 0.16), v(PITCH * 2.0, 3.42, END), TEAK);
    slab(&mut g, v(-PITCH * 2.0, 2.3, END + 0.1), v(PITCH * 2.0, 3.3, END), PEARL);
    let (w, z) = (half + GUTTER + 0.2, -17.3);
    for k in [-1.0f32, 1.0] {
        g.tex(Tex::Wood).block(v(k * w, 1.45, z), v(0.12, 1.45, 0.12), POST);
        g.tex(Tex::Plain).ellipsoid(v(k * w, 3.02, z), Vec3::splat(0.17), hex(0xffc857));
    }
    let arc = |t: f32, r: f32| v(-(t * PI).cos() * (w + r), 2.55 + (t * PI).sin() * (0.75 + r), z);
    g.tex(Tex::Wood).tube(&(0..=24).map(|i| arc(i as f32 / 24.0, 0.0)).collect::<Vec<_>>(), 0.11, CORAL);
    for i in 1..18 {
        g.tex(Tex::Lamp).ball(arc(i as f32 / 18.0, 0.02) + Vec3::Z * 0.12, 0.05, hex(0xffe9a8));
    }
    g
}

/// Una pista de obstáculos, tal y como la ve la física. Lo que se mueve no entra aquí.
pub fn course(c: Course) -> Geo {
    let mut g = Geo::new();
    let solids = c.solids();
    let wide = solids.iter().filter(|s| s.kind == Kind::Wall).filter_map(|s| if let Shape::Box(h) = s.shape { Some(s.at.x.abs() + h.x) } else { None }).fold(1.3f32, f32::max);
    for s in solids.iter().filter(|s| s.motion == default() && s.kind != Kind::Pit) {
        // La física empieza un poco antes de la falta; lo que se ve, en ella.
        let mut s = *s;
        if let Shape::Box(h) = &mut s.shape {
            let over = s.at.z + h.z;
            if over > 0.0 && s.rot == Quat::IDENTITY {
                h.z -= over / 2.0;
                s.at.z -= over / 2.0;
            }
        }
        solid(&mut g, &s);
    }
    g.tex(Tex::Plain);
    slab(&mut g, v(-wide, -0.05, 0.03), v(wide, 0.003, -0.03), hex(0x2f2a2c));
    // Agua clara en lo que queda abierto: se ve por los huecos de la pista.
    pool(&mut g, wide);
    aprons(&mut g, wide + 0.02);
    let back = decor::curtain(wide * 2.0, 1.6, hex(0x3f7fb0));
    g.append(&back, xyz(0.0, -0.35, -LANE - lane::PIT + 0.12));
    housing(&mut g, wide, c.deck());
    extras(&mut g, c);
    g
}

/// Caseta de la máquina que planta los bolos, sobre el final de una pista de obstáculos.
fn housing(g: &mut Geo, wide: f32, deck: f32) {
    let (a, b, low) = (-LANE + 0.75, -LANE - 1.6, deck + 1.25);
    g.tex(Tex::Plain).rounded_box(v(0.0, low + 0.42, (a + b) / 2.0), v(wide + 0.05, 0.42, (a - b) / 2.0), 0.06, SEA);
    g.rounded_box(v(0.0, low + 0.06, a + 0.01), v(wide + 0.07, 0.06, 0.03), 0.02, PEARL);
    for i in 0..9 {
        g.tex(Tex::Lamp).ball(v((i as f32 / 4.0 - 1.0) * (wide - 0.15), low + 0.42, a + 0.02), 0.045, hex(0xffe9a8));
    }
    for k in [-1.0f32, 1.0] {
        g.tex(Tex::Plain);
        slab(g, v(k * wide, -0.2, -LANE + 0.7), v(k * (wide + 0.08), low + 0.1, b), hex(0x57c1c4));
    }
}

/// Fondo del estanque, con teselas claras.
fn pool(g: &mut Geo, wide: f32) {
    g.tex(Tex::Tiles);
    slab(g, v(-wide, -0.44, 0.0), v(wide, -0.38, END + 0.05), hex(0x9fe3e6));
}

/// ¿Se ve agua en esta pista? Entonces lleva una lámina de verdad.
pub fn wet(c: Course) -> Option<(Vec2, f32)> {
    match c {
        Course::Bridge => Some((Vec2::new(1.24, 5.0), -9.0)),
        Course::Islands => Some((Vec2::new(0.32, 3.5), -8.5)),
        Course::Ramp => Some((Vec2::new(1.0, 0.7), -11.3)),
        _ => None,
    }
}

/// Agua turquesa con crestas claras. El mar del juego se guía por el relieve de la isla y aquí
/// arriba solo daría espuma, así que esta es una lámina ondulada.
pub fn pond(kit: &mut Kit, half: Vec2) -> Entity {
    let wave = |x: f32, z: f32| (z * 5.2 + (x * 3.4).sin() * 0.9).sin() * 0.6 + (x * 4.1 - z * 2.3).sin() * 0.4;
    let at = |a: f32, b: f32| Vec2::new((a * 2.0 - 1.0) * half.x, (1.0 - 2.0 * b) * half.y);
    let mut g = Geo::new();
    g.tex(Tex::Plain).surface(48, 200, false, |a, b| { let p = at(a, b); v(p.x, wave(p.x, p.y) * 0.014, p.y) }, |p, _| {
        let k = wave(p.x, p.z);
        if k > 0.80 { hex(0xe6fbfb) } else { mix(hex(0x0f8fb8), hex(0x45cfdc), (k * 0.5 + 0.5).clamp(0.0, 1.0)) }
    });
    kit.toy(g, Transform::IDENTITY)
}

/// Dibuja una pieza de la física.
pub fn solid(g: &mut Geo, s: &Solid) {
    match (s.shape, s.kind) {
        (Shape::Box(h), Kind::Bumper) => {
            // Tablones coral y crema, a rayas, con una tapa clara por encima.
            let (axis, long) = if h.y > h.x && h.y > h.z { (Vec3::Y, h.y) } else if h.x > h.z { (Vec3::X, h.x) } else { (Vec3::Z, h.z) };
            let n = ((long / 0.085).round() as i32 | 1).max(3);
            let half = h - axis * (h - axis * long / n as f32).dot(axis);
            for i in 0..n {
                let at = axis * long * ((2 * i + 1) as f32 / n as f32 - 1.0);
                g.tex(Tex::Wood).block_q(s.at + s.rot * at, s.rot, half, if i % 2 == 0 { hex(0xff6f5e) } else { hex(0xfff6e6) });
            }
            if axis != Vec3::Y {
                g.tex(Tex::Plain).rounded_box_q(s.at + s.rot * (Vec3::Y * (h.y + 0.012)), s.rot, v(h.x + 0.02, 0.02, h.z + 0.02), 0.015, SEA);
            }
            if matches!(s.motion, Motion::Turn { .. }) {
                // Brazo del aspa hasta el buje, con su listón cruzado.
                let hub = s.at + s.rot * v(0.0, -h.y - 0.30, 0.0);
                g.tex(Tex::Wood).tube(&[hub, s.at + s.rot * v(0.0, h.y * 0.9, 0.0)], 0.045, POST);
                for k in -2..=2 {
                    let y = k as f32 * h.y * 0.4;
                    g.tex(Tex::Wood).block_q(s.at + s.rot * v(0.0, y, h.z + 0.008), s.rot, v(h.x + 0.03, 0.018, 0.012), POST);
                }
            }
        }
        (Shape::Box(h), k) => {
            let (tex, c) = match k {
                Kind::Lane | Kind::Dry => (Tex::Varnish, MAPLE),
                Kind::Gutter => (Tex::Concrete, hex(0x93a3b5)),
                _ => (Tex::Wood, PEARL),
            };
            g.tex(tex).block_q(s.at, s.rot, h, c);
        }
        (Shape::Post(r, h), _) => {
            let base = s.at - Vec3::Y * h;
            g.tex(Tex::Plain).cylinder(base, r * 0.92, h * 2.0, 0.02, PEARL).torus(s.at, r * 0.86, r * 0.14, CORAL).torus(s.at + Vec3::Y * h * 0.5, r * 0.86, r * 0.14, CORAL);
            g.tex(Tex::Lamp).ellipsoid_res(base + Vec3::Y * h * 2.0, v(r * 0.7, r * 0.4, r * 0.7), hex(0xffd166), 18, 10);
        }
        (Shape::Ball(r), _) => {
            g.tex(Tex::Plain).sphere(s.at, r, CORAL);
        }
    }
}

/// Lo que hace que cada pista se entienda de un vistazo.
fn extras(g: &mut Geo, c: Course) {
    match c {
        Course::Barrier | Course::Slalom | Course::Bank => {
            // Banderines sobre cada muro.
            for s in c.solids().iter().filter(|s| s.kind == Kind::Bumper) {
                let Shape::Box(h) = s.shape else { continue };
                if h.x < 0.15 || h.x < h.z {
                    continue;
                }
                for k in [-1.0f32, 1.0] {
                    let at = s.at + v(k * (h.x - 0.05), h.y, 0.0);
                    g.tex(Tex::Metal).tube(&[at, at + Vec3::Y * 0.4], 0.012, STEEL);
                    g.tex(Tex::Linen).prism(&[Vec2::ZERO, Vec2::new(0.22, 0.08), Vec2::new(0.0, 0.16)], 0.012, Transform::from_translation(at + Vec3::Y * 0.23), hex(0xffc857));
                }
            }
        }
        Course::Mill => {
            // La torre queda detrás de las aspas, a horcajadas sobre la pista.
            let z = -10.1;
            for k in [-1.0f32, 1.0] {
                g.tex(Tex::Masonry);
                g.block_q(v(k * 1.42, 1.1, z), Quat::from_rotation_z(k * 0.10), v(0.20, 1.15, 0.36), PEARL);
            }
            g.tex(Tex::Masonry).block(v(0.0, 2.22, z), v(1.42, 0.28, 0.38), PEARL);
            g.tex(Tex::Roof).cone(v(0.0, 2.5, z), 1.35, 1.0, hex(0xd96a4a));
            g.tex(Tex::Window).rounded_box(v(0.75, 2.24, z + 0.37), v(0.13, 0.15, 0.03), 0.02, hex(0x9fd4ea));
            g.tex(Tex::Window).rounded_box(v(-0.75, 2.24, z + 0.37), v(0.13, 0.15, 0.03), 0.02, hex(0x9fd4ea));
            g.tex(Tex::Metal).cylinder_z(v(0.0, 1.75, -9.7), 0.07, 0.35, STEEL);
        }
        Course::Ramp => {
            for k in [-1.0f32, 1.0] {
                for i in 0..5 {
                    let d = 8.3 + i as f32 * 0.5;
                    let y = 0.03 + ((d - 8.0) / 2.6).max(0.0) * 0.52;
                    let up = |p: Vec2| v(k * 0.55 + p.x, y + 0.045 + p.y * 0.20, -d - p.y);
                    g.tex(Tex::Plain).fan(up(Vec2::new(0.0, 0.1)), &[up(Vec2::new(0.0, 0.24)), up(Vec2::new(-0.16, 0.0)), up(Vec2::new(0.16, 0.0)), up(Vec2::new(0.0, 0.24))], |_| Vec3::Y, CORAL);
                }
            }
        }
        Course::Floors => {
            g.tex(Tex::Wood);
            for d in [8.0f32, 10.2, 12.9] {
                for k in [-1.0f32, 1.0] {
                    slab(g, v(k * 0.73, 0.0, -d), v(k * 0.80, 0.78, -d - 0.09), POST);
                }
            }
            // El túnel de la izquierda: el camino largo.
            g.tex(Tex::Lamp);
            for i in 0..8 {
                g.ball(v(-0.86, 0.66, -5.0 - i as f32 * 1.05), 0.03, hex(0xffe9a8));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ni un vértice perdido, en ninguna pista.
    #[test]
    fn every_mesh_is_sound() {
        let made = |f: &dyn Fn(&mut Geo)| { let mut g = Geo::new(); f(&mut g); g };
        for (name, g) in [("suelo", made(&floor)), ("pabellón", made(&pavilion)), ("muebles", made(&furniture)), ("pista", made(&|g| { boards(g, HALF, LANE, LANE + lane::DECK); pit(g, HALF, LANE, 0.0); mask(g, 0.9); })), ("cien", giant())] {
            assert!(g.sound(), "{name}");
        }
        for c in Course::ALL {
            assert!(course(c).sound(), "{c:?}");
        }
    }
}
