//! El rincón del paseo: mesa, farolillos, barandilla y gente, la máquina del reto y todo lo que se
//! mueve en cada fotograma.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::physics::*;
use super::strokes::Shot;
use crate::avatar::{Action, Anim, AvatarAnim, AvatarSpec};
use crate::booth::View;
use crate::decor::*;
use crate::gear;
use crate::geo::*;
use crate::kit::Kit;
use crate::play::replay::Recorded;
use crate::play::{crowd, fx};
use crate::props;
use crate::sports::tennis::scene::digit;
use crate::state::*;
use crate::textures::Tex;

const BLUE: Color = hex(0x1c62b8);
const MAT: Color = hex(0x1f7d78);
const EDGE: Color = hex(0x14595c);
const LINE: Color = hex(0xfdfaf2);
const IRON: Color = hex(0x33434c);
const HONEY: Color = hex(0xc98f55);
pub const BALL: Color = hex(0xff9a2e);
/// Alfombra de juego.
const FIELD: Vec2 = Vec2::new(4.1, 5.6);
/// Farolillos.
const PAPER: [Color; 5] = [hex(0xff8f6b), hex(0xffd166), hex(0x6fd3c7), hex(0xfff0cf), hex(0xf58ab0)];

/// Mesa reglamentaria centrada en el origen, con su red.
pub fn table(kit: &mut Kit) -> Entity {
    let root = kit.root(Transform::IDENTITY);
    let mesh = kit.cached("mesa de ping-pong", table_mesh);
    let mesh_net = kit.cached("red de ping-pong", || {
        let mut g = Geo::new();
        g.tex(Tex::Net).surface(24, 3, false, |u, v| Vec3::new((u * 2.0 - 1.0) * POST, TABLE + 0.004 + v * (NET - 0.012), 0.0), |_, _| hex(0x1d2c36)).finer(5.0);
        g
    });
    let (toy, net) = (kit.mats.toy.clone(), kit.mats.net.clone());
    let a = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), Transform::IDENTITY)).id();
    let b = kit.commands.spawn((Mesh3d(mesh_net), MeshMaterial3d(net), Transform::IDENTITY)).id();
    kit.adopt(root, &[a, b]);
    root
}

fn table_mesh() -> Geo {
    let mut g = Geo::new();
    let top = |g: &mut Geo, x: f32, z: f32, hx: f32, hz: f32, up: f32, c: Color| { g.block(Vec3::new(x, TABLE - 0.0125 + up, z), Vec3::new(hx, 0.0125, hz), c); };
    g.tex(Tex::Plain);
    top(&mut g, 0.0, 0.0, HALF, LONG, 0.0, BLUE);
    for s in [-1.0, 1.0] {
        top(&mut g, s * (HALF - 0.010), 0.0, 0.011, LONG + 0.0005, 0.0012, LINE);
        top(&mut g, 0.0, s * (LONG - 0.010), HALF, 0.011, 0.0012, LINE);
    }
    top(&mut g, 0.0, 0.0, 0.004, LONG, 0.0012, LINE);
    // Canto y bastidor.
    g.tex(Tex::Metal);
    for s in [-1.0f32, 1.0] {
        g.block(Vec3::new(s * (HALF - 0.03), TABLE - 0.055, 0.0), Vec3::new(0.018, 0.03, LONG - 0.02), IRON);
        g.block(Vec3::new(0.0, TABLE - 0.055, s * (LONG - 0.03)), Vec3::new(HALF - 0.02, 0.03, 0.018), IRON);
        // Patas en uve con ruedas y tirantes.
        for x in [-0.56f32, 0.56] {
            g.capsule(Vec3::new(x, TABLE - 0.06, s * 0.98), Vec3::new(x, 0.07, s * 0.86), 0.026, 0.024, IRON);
            g.capsule(Vec3::new(x, TABLE - 0.08, s * 0.30), Vec3::new(x, 0.32, s * 0.90), 0.016, 0.016, IRON);
            g.torus_oriented(Vec3::new(x, 0.06, s * 0.86), Quat::from_rotation_z(FRAC_PI_2), 0.042, 0.018, hex(0x20282e));
        }
        g.capsule(Vec3::new(-0.56, 0.20, s * 0.88), Vec3::new(0.56, 0.20, s * 0.88), 0.018, 0.018, IRON);
        // Soporte de la red.
        g.capsule(Vec3::new(s * POST, TABLE - 0.05, 0.0), Vec3::new(s * POST, TABLE + NET, 0.0), 0.012, 0.011, IRON);
        g.block(Vec3::new(s * (HALF + 0.07), TABLE - 0.035, 0.0), Vec3::new(0.09, 0.018, 0.03), IRON);
    }
    // Cinta de la red.
    g.tex(Tex::Cloth).block(Vec3::new(0.0, TABLE + NET - 0.006, 0.0), Vec3::new(POST, 0.0075, 0.005), LINE);
    g
}

/// La mesa del centro, que se aparta cuando se juega en dos vecinas.
#[derive(Component)]
pub struct Central;

/// Farolillo de papel con costillas, colgado de su cuerda.
fn lantern(g: &mut Geo, at: Vec3, r: f32, c: Color) {
    g.tex(Tex::Dusk).lathe(at, &[(r * 0.34, -r * 0.92), (r * 0.74, -r * 0.66), (r * 0.98, -r * 0.24), (r, 0.10 * r), (r * 0.84, r * 0.52), (r * 0.36, r * 0.92)], 14, c);
    g.tex(Tex::Wood);
    for (y, s) in [(-0.96f32, 0.36f32), (0.94, 0.38)] {
        g.cylinder(at + Vec3::Y * (y * r - 0.012), r * s, 0.024, 0.004, HONEY);
    }
    g.capsule(at + Vec3::Y * r * 0.95, at + Vec3::Y * (r + 0.12), 0.008, 0.008, IRON);
    g.tex(Tex::Cloth).capsule(at - Vec3::Y * r, at - Vec3::Y * (r + 0.16), 0.016, 0.006, c);
}

/// Cuerda con farolillos entre dos postes.
fn garland(g: &mut Geo, a: Vec3, b: Vec3, sag: f32, first: usize) {
    let at = |t: f32| a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
    g.tex(Tex::Plain).tube(&(0..=16).map(|k| at(k as f32 / 16.0)).collect::<Vec<_>>(), 0.012, IRON);
    let n = (a.distance(b) / 1.05).round() as usize;
    for k in 0..n {
        let p = at((k as f32 + 0.5) / n as f32);
        let r = [0.17, 0.13, 0.15][(k + first) % 3];
        lantern(g, p - Vec3::Y * (r + 0.12), r, PAPER[(k * 2 + first) % PAPER.len()]);
    }
}

/// Postes de los farolillos: a los lados, para que ninguna cuerda cruce por delante de la cámara.
const POSTS: [Vec3; 6] = [Vec3::new(-4.5, 0.0, -6.1), Vec3::new(4.5, 0.0, -6.1), Vec3::new(-4.8, 0.0, 0.0), Vec3::new(4.8, 0.0, 0.0), Vec3::new(-4.5, 0.0, 6.1), Vec3::new(4.5, 0.0, 6.1)];
const MAST: f32 = 3.9;

/// Lo que se queda en la isla: se ve también desde el aire.
pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    // Tarima de madera y alfombra de juego con su cenefa.
    let mut g = Geo::new();
    let n = 44;
    for k in 0..n {
        let z = (k as f32 + 0.5) / n as f32 * 15.6 - 7.8;
        g.tex(Tex::Wood).block(Vec3::new(0.0, -0.05, z), Vec3::new(8.4, 0.05, 7.8 / n as f32 - 0.006), mix(hex(0xc99a68), hex(0xe2bb8a), dice(k + 3)));
    }
    for s in [-1.0f32, 1.0] {
        g.block(Vec3::new(s * 8.45, -0.05, 0.0), Vec3::new(0.09, 0.08, 7.9), HONEY).block(Vec3::new(0.0, -0.05, s * 7.88), Vec3::new(8.5, 0.08, 0.09), HONEY);
    }
    g.tex(Tex::Court).block(Vec3::Y * 0.004, Vec3::new(FIELD.x, 0.012, FIELD.y), EDGE);
    g.block(Vec3::Y * 0.008, Vec3::new(FIELD.x - 0.28, 0.012, FIELD.y - 0.28), MAT);
    kids.push(kit.toy(g, Transform::IDENTITY));
    let e = table(kit);
    kit.commands.entity(e).insert(Central);
    kids.push(e);

    // Vallas bajas de lona en los fondos y a los lados, para que la bola no se vaya al mar.
    let mut g = Geo::new();
    let mut panel = |x: f32, z: f32, yaw: f32, k: usize| {
        let at = put(x, 0.0, z, yaw, 1.0);
        let mut p = Geo::new();
        p.tex(Tex::Cloth).block(Vec3::Y * 0.36, Vec3::new(0.66, 0.30, 0.014), if k.is_multiple_of(2) { hex(0x2f8fe8) } else { hex(0x2478c8) });
        p.tex(Tex::Metal);
        for s in [-1.0f32, 1.0] {
            p.capsule(Vec3::new(s * 0.67, 0.02, 0.0), Vec3::new(s * 0.67, 0.68, 0.0), 0.014, 0.014, CREAM);
            p.capsule(Vec3::new(s * 0.67, 0.03, -0.16), Vec3::new(s * 0.67, 0.03, 0.16), 0.014, 0.014, CREAM);
        }
        p.capsule(Vec3::new(-0.67, 0.68, 0.0), Vec3::new(0.67, 0.68, 0.0), 0.014, 0.014, CREAM);
        // Una ola a cada lado de la lona.
        for s in [-1.0f32, 1.0] {
            let wave: Vec<Vec3> = (0..=16).map(|k| { let x = (k as f32 / 8.0 - 1.0) * 0.62; Vec3::new(x, 0.34 + 0.07 * (x * 5.0).sin(), s * 0.016) }).collect();
            p.tex(Tex::Plain).tube(&wave, 0.012, hex(0xbfeaff));
        }
        g.append(&p, at);
    };
    for k in 0..6 {
        let x = (k as f32 - 2.5) * 1.36;
        panel(x, -FIELD.y - 0.1, 0.0, k);
    }
    for s in [-1.0f32, 1.0] {
        (0..8).for_each(|k| panel(s * (FIELD.x + 0.15), (k as f32 - 3.5) * 1.38, FRAC_PI_2, k));
    }
    kids.push(kit.toy(g, Transform::IDENTITY));

    // Postes, cuerdas y farolillos.
    let mut g = Geo::new();
    for (k, p) in POSTS.into_iter().enumerate() {
        g.tex(Tex::Wood).lathe(p, &[(0.0, 0.0), (0.075, 0.0), (0.06, MAST), (0.0, MAST + 0.02)], 10, hex(0x8a5f3c));
        g.tex(Tex::Plain).ellipsoid_res(p + Vec3::Y * (MAST + 0.06), Vec3::splat(0.09), hex(0xf4b63f), 12, 8);
        // Maceta con flores al pie.
        let pot = p + Vec3::new(p.x.signum() * 0.02, 0.0, 0.0);
        g.tex(Tex::Clay).lathe(pot, &[(0.0, 0.0), (0.22, 0.0), (0.30, 0.34), (0.33, 0.36), (0.33, 0.42), (0.27, 0.42), (0.26, 0.36), (0.0, 0.36)], 18, hex(0xd9805a));
        for i in 0..12 {
            let a = i as f32 * 2.4;
            let q = pot + Vec3::new(a.cos(), 0.0, a.sin()) * 0.075 * (i as f32).sqrt();
            g.tex(Tex::Leaf).ellipsoid_res(q + Vec3::Y * 0.46, Vec3::new(0.10, 0.09, 0.10), hex(0x559f45), 8, 6);
            g.tex(Tex::Plain).ellipsoid_res(q + Vec3::Y * (0.55 + 0.03 * dice(i + k)), Vec3::splat(0.045), [hex(0xff6f91), hex(0xffd23f), Color::WHITE][(i + k) % 3], 7, 5);
        }
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
    let mut g = Geo::new();
    let top = |k: usize| POSTS[k] + Vec3::Y * (MAST - 0.02);
    for (k, (a, b)) in [(0, 2), (2, 4), (1, 3), (3, 5), (0, 1)].into_iter().enumerate() {
        garland(&mut g, top(a), top(b), 0.16, k);
    }
    let e = kit.toy(g, Transform::IDENTITY);
    kit.commands.entity(e).insert(NotShadowCaster);
    kids.push(e);

    // Al fondo, puesto de zumos con su toldo; bancos y palmeras.
    kids.push(kit.toy(juice_bar(), put(-7.4, 0.0, -5.2, 0.62, 1.0)));
    kids.push(kit.toy(bench(), put(7.2, 0.0, -5.6, -0.7, 1.0)));
    for (x, z, lean, s) in [(-9.3f32, -8.6f32, -0.25f32, 1.0f32), (9.2, -8.4, 0.3, 1.08), (-9.4, 7.8, -0.3, 1.05), (9.5, 8.2, 0.22, 0.98)] {
        kids.push(kit.toy(props::palm(lean), put(x, -0.1, z, x + z, s)));
    }
    kids.push(kit.toy(paddle_rack(), put(6.9, 0.0, 6.4, -2.2, 1.0)));
}

/// Barra de zumos: mostrador de tablas, toldo a rayas, vasos y fruta.
fn juice_bar() -> Geo {
    let mut g = Geo::new();
    for k in 0..9 {
        g.tex(Tex::Wood).rounded_box(Vec3::new((k as f32 - 4.0) * 0.235, 0.50, 0.0), Vec3::new(0.113, 0.50, 0.28), 0.012, mix(hex(0x58b9ad), hex(0x7dd0c4), dice(k + 41)));
    }
    g.rounded_box(Vec3::new(0.0, 1.03, 0.02), Vec3::new(1.18, 0.035, 0.38), 0.02, HONEY);
    for x in [-1.08f32, 1.08] {
        g.capsule(Vec3::new(x, 0.0, -0.32), Vec3::new(x, 2.35, -0.32), 0.04, 0.04, CREAM).capsule(Vec3::new(x, 1.0, 0.30), Vec3::new(x, 2.12, 0.30), 0.035, 0.035, CREAM);
    }
    g.tex(Tex::Cloth);
    for k in 0..10 {
        let (a, b) = ((k as f32 / 10.0 - 0.5) * 2.7, ((k + 1) as f32 / 10.0 - 0.5) * 2.7);
        let c = if k % 2 == 0 { hex(0xff7f66) } else { LINE };
        for flip in [false, true] {
            g.surface(1, 8, false, move |u, v| {
                let u = if flip { 1.0 - u } else { u };
                let z = -0.62 + 1.45 * v;
                Vec3::new(a + (b - a) * u, 2.56 - 0.34 * v * v - if v > 0.99 { 0.10 } else { 0.0 } - if flip { 0.006 } else { 0.0 }, z)
            }, |_, _| c);
        }
    }
    for (k, c) in [hex(0xff9a3c), hex(0xf25c78), hex(0x9bd65a), hex(0xffd23f)].into_iter().enumerate() {
        let at = Vec3::new(-0.85 + 0.22 * k as f32, 1.065, 0.16);
        g.tex(Tex::Plain).lathe(at, &[(0.0, 0.0), (0.045, 0.0), (0.06, 0.17), (0.0, 0.17)], 14, c);
        g.capsule(at + Vec3::Y * 0.12, at + Vec3::new(0.05, 0.27, 0.0), 0.006, 0.006, LINE);
    }
    for k in 0..7 {
        let at = Vec3::new(0.38 + 0.15 * (k % 4) as f32 + 0.07 * (k / 4) as f32, 1.13 + 0.10 * (k / 4) as f32, 0.05);
        g.tex(Tex::Plain).ellipsoid_res(at, Vec3::splat(0.075), [hex(0xff9a3c), hex(0xe8483f), hex(0xf5c93a)][k % 3], 12, 9);
    }
    g
}

/// Tablón con palas colgadas y un cesto de bolas.
fn paddle_rack() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Wood).rounded_box(Vec3::new(0.0, 1.05, 0.0), Vec3::new(0.80, 0.46, 0.03), 0.03, HONEY);
    for s in [-0.68f32, 0.68] {
        g.capsule(Vec3::new(s, 0.0, -0.05), Vec3::new(s, 1.62, -0.05), 0.035, 0.03, CREAM);
    }
    for (k, c) in [hex(0xe2483f), hex(0x2f6fd0), hex(0x36a869), hex(0xf0a92e)].into_iter().enumerate() {
        let at = Vec3::new(-0.52 + 0.35 * k as f32, 1.10, 0.05);
        g.tex(Tex::Plain).cylinder_z(at, 0.105, 0.012, c);
        g.tex(Tex::Wood).block(at - Vec3::Y * 0.16, Vec3::new(0.018, 0.07, 0.012), hex(0xd7a76b));
    }
    g.tex(Tex::Thatch).lathe(Vec3::new(0.0, 0.0, 0.22), &[(0.0, 0.02), (0.20, 0.0), (0.27, 0.40), (0.24, 0.40), (0.20, 0.30), (0.0, 0.30)], 20, hex(0xe1b875));
    for k in 0..16 {
        let a = k as f32 * 2.4;
        g.tex(Tex::Plain).ellipsoid_res(Vec3::new(a.cos() * 0.045 * (k as f32).sqrt(), 0.36 + 0.02 * dice(k), 0.22 + a.sin() * 0.045 * (k as f32).sqrt()), Vec3::splat(0.032), if k % 3 == 0 { LINE } else { BALL }, 10, 7);
    }
    g
}

/// Gradas a los lados y gente de pie al fondo.
/// Alguien que pasaba por allí y que no se parece a quienes juegan.
pub fn stranger(session: &Session, slug: &str, k: usize) -> AvatarSpec {
    let look = |j: usize| AvatarSpec::guest(slug, slug, j);
    (k..k + 4).map(look).find(|g| !session.players.iter().any(|p| p.spec.hair == g.hair && p.spec.hat == g.hat)).unwrap_or_else(|| look(k))
}

pub fn people(kit: &mut Kit, session: &Session, kids: &mut Vec<Entity>) {
    for s in [-1.0f32, 1.0] {
        kids.push(crowd::stand(kit, put(s * 5.55, 0.0, 0.0, -s * FRAC_PI_2, 1.0), 9.0, 2));
    }
    for (k, (x, z, yaw)) in [(-7.6f32, -6.2f32, 0.62f32), (-5.6, -6.9, 0.45), (6.1, -6.7, -0.6)].into_iter().enumerate() {
        let who = stranger(session, "paseo", 2 + k * 3);
        kids.push(kit.avatar_playing(&who, put(x, 0.0, z, yaw, 1.0), if k == 0 { Anim::Idle } else { Anim::Clap }, k as f32 * 1.7));
    }
}

/// De noche, los farolillos y las lámparas de la mesa alumbran de verdad.
pub fn lights(kit: &mut Kit, day: Daytime, tables: &[f32], kids: &mut Vec<Entity>) {
    if day == Daytime::Day {
        return;
    }
    let k = if day == Daytime::Night { 1.0 } else { 0.25 };
    for x in tables {
        kids.push(fx::lamp(kit, Vec3::new(*x, 4.2, 0.9), hex(0xffe9c4), 420_000.0 * k, 15.0));
    }
    for (s, z) in [(-1.0, -3.0), (1.0, -3.0), (-1.0, 3.2), (1.0, 3.2)] {
        kids.push(fx::lamp(kit, Vec3::new(s * 4.6, 3.1, z), hex(0xffb36b), 240_000.0 * k, 11.0));
    }
}

// ---------------------------------------------------------------- Marcador y juez

/// Cifra del marcador de mesa: jugador y lugar.
#[derive(Component)]
pub struct Digit(pub usize, pub usize);

const BOARD: Vec3 = Vec3::new(-2.75, 0.0, -0.55);

/// Mesita con el marcador de cartones y quien los pasa, sentado detrás.
pub fn board(kit: &mut Kit, session: &Session, kids: &mut Vec<Entity>) {
    let mut g = Geo::new();
    g.tex(Tex::Wood).rounded_box(Vec3::Y * 0.70, Vec3::new(0.52, 0.02, 0.24), 0.015, HONEY);
    for (x, z) in [(-0.46, -0.18), (0.46, -0.18), (-0.46, 0.18), (0.46, 0.18)] {
        g.capsule(Vec3::new(x, 0.0, z), Vec3::new(x, 0.69, z), 0.02, 0.02, CREAM);
    }
    let at = put(BOARD.x, 0.0, BOARD.z, 1.12, 1.0);
    for i in 0..2 {
        let x = (i as f32 - 0.5) * 0.47;
        g.tex(Tex::Plain).rounded_box(Vec3::new(x, 0.90, 0.06), Vec3::new(0.21, 0.175, 0.018), 0.02, PLAYER_COLORS[i]);
        g.block(Vec3::new(x, 0.89, 0.079), Vec3::new(0.175, 0.135, 0.004), hex(0x17343c));
    }
    kids.push(kit.toy(g, at));
    let glow = kit.mats.glow.clone();
    let blank = digit(kit, '0');
    for i in 0..2 {
        for place in 0..2 {
            let spot = Transform::from_xyz((i as f32 - 0.5) * 0.47 + (place as f32 - 0.5) * 0.165, 0.89, 0.086).with_scale(Vec3::splat(0.40));
            kids.push(kit.commands.spawn((Mesh3d(blank.clone()), MeshMaterial3d(glow.clone()), at * spot, Digit(i, place), NotShadowCaster)).id());
        }
    }
    let judge = stranger(session, "jueza", 12);
    kids.push(kit.avatar_playing(&judge, at * Transform::from_xyz(0.0, 0.0, -0.62), Anim::Idle, 0.4));
}

/// Pone las cifras del marcador.
pub fn count(kit: &mut Kit, points: [u8; 2], q: &mut Query<(&Digit, &mut Mesh3d)>) {
    for (d, mut m) in q {
        let label = format!("{:02}", points[d.0]);
        let mesh = digit(kit, label.as_bytes()[d.1] as char);
        if m.0 != mesh {
            m.0 = mesh;
        }
    }
}

// ---------------------------------------------------------------- La máquina del reto

/// Cabeza de la máquina, que apunta y recula. Lleva el número de su mesa.
#[derive(Component)]
pub struct Launcher(pub usize);

/// Faro de la máquina: se enciende al lanzar.
#[derive(Component)]
pub struct Lamp(pub usize);

/// Máquina de lanzar bolas con cara de buena persona, detrás de la mesa en `x`.
pub fn machine(kit: &mut Kit, x: f32, lane: usize, kids: &mut Vec<Entity>) {
    let mouth = super::drill::MOUTH;
    let base = Vec3::new(x, 0.0, mouth.z - 0.42);
    let mut g = Geo::new();
    // Peana con ruedas y tronco.
    g.tex(Tex::Metal).rounded_box(Vec3::Y * 0.10, Vec3::new(0.26, 0.05, 0.24), 0.03, IRON);
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        g.torus_oriented(Vec3::new(sx * 0.24, 0.055, sz * 0.19), Quat::from_rotation_z(FRAC_PI_2), 0.04, 0.018, hex(0x20282e));
    }
    g.tex(Tex::Plain).lathe(Vec3::Y * 0.14, &[(0.0, 0.0), (0.21, 0.0), (0.24, 0.10), (0.24, 0.52), (0.17, 0.66), (0.0, 0.66)], 28, hex(0xff7f66));
    g.lathe(Vec3::Y * 0.30, &[(0.243, 0.0), (0.25, 0.02), (0.25, 0.09), (0.243, 0.11)], 28, LINE);
    g.tex(Tex::Metal).cylinder(Vec3::Y * 0.78, 0.07, 0.14, 0.01, IRON);
    kids.push(kit.toy(g, Transform::from_translation(base)));
    // La cabeza: tolva llena de bolas, ojos y boca.
    let head = kit.root(Transform::from_xyz(x, mouth.y, base.z));
    let mut g = Geo::new();
    g.tex(Tex::Plain).rounded_box(Vec3::new(0.0, 0.0, 0.02), Vec3::new(0.24, 0.19, 0.20), 0.09, hex(0xff7f66));
    g.rounded_box(Vec3::new(0.0, 0.02, 0.20), Vec3::new(0.20, 0.14, 0.035), 0.03, hex(0x17343c));
    g.tex(Tex::Metal).torus_oriented(Vec3::new(0.0, -0.055, 0.30), Quat::from_rotation_x(FRAC_PI_2), 0.052, 0.018, hex(0xe9edf2));
    g.surface(20, 1, true, |u, v| { let a = u * TAU; Vec3::new(a.cos() * 0.052, a.sin() * 0.052 - 0.055, 0.21 + 0.10 * v) }, |_, _| hex(0xcfd6dd));
    g.tex(Tex::Plain).lathe(Vec3::Y * 0.17, &[(0.10, 0.0), (0.27, 0.20), (0.28, 0.24), (0.25, 0.23), (0.09, 0.03)], 28, hex(0x2f8fe8));
    for s in [-1.0f32, 1.0] {
        g.tex(Tex::Metal).cylinder(Vec3::new(s * 0.255, -0.04, 0.0), 0.05, 0.08, 0.01, IRON);
    }
    for k in 0..26 {
        let (a, r) = (k as f32 * 2.4, 0.044 * (k as f32).sqrt());
        g.tex(Tex::Plain).ellipsoid_res(Vec3::new(a.cos() * r, 0.405 - r * r * 0.7, a.sin() * r), Vec3::splat(0.034), if k % 4 == 0 { LINE } else { BALL }, 10, 7);
    }
    let body = kit.toy(g, Transform::IDENTITY);
    let glow = kit.mats.glow.clone();
    let eyes = kit.cached("ojos de la máquina", || {
        let mut g = Geo::new();
        for s in [-1.0f32, 1.0] {
            g.tex(Tex::Plain).ellipsoid_res(Vec3::new(s * 0.095, 0.075, 0.236), Vec3::new(0.034, 0.045, 0.012), hex(0x9ff7e6), 14, 10);
        }
        g
    });
    let eyes = kit.commands.spawn((Mesh3d(eyes), MeshMaterial3d(glow), Transform::IDENTITY, Lamp(lane), NotShadowCaster)).id();
    kit.adopt(head, &[body, eyes]);
    kit.commands.entity(head).insert((Launcher(lane), Recorded));
    kids.push(head);
}

// ---------------------------------------------------------------- Lo que se mueve

pub const MARKS: usize = 4;

/// Piezas que el juego coloca en cada fotograma: de qué mesa son y qué son.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Prop(pub usize, pub Part);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Ball,
    /// Sombra redonda bajo la bola, siempre a la vista.
    Shadow,
    /// Huella de los últimos botes.
    Mark(usize),
    /// Aro que se cierra sobre la bola en el momento ideal, y el de llegada.
    Ring,
    Goal,
    /// Premios del reto: la diana de la mesa y la lata.
    Target,
    Can,
}

/// Bola que alguien lleva en la mano izquierda.
#[derive(Component)]
pub struct InHand(pub usize);

/// Estela de la bola de una mesa: 0 plana, 1 liftada, 2 cortada, 3 lateral.
#[derive(Component)]
pub struct Streak(pub usize, pub usize);

pub const TRAILS: [Color; 4] = [hex(0xffffff), hex(0xffa23a), hex(0x4fd6ff), hex(0xc39bff)];

/// Qué estela le toca a un golpe.
pub fn kind(s: &Shot) -> usize {
    match s {
        s if s.side.abs() > 0.4 && s.side.abs() > s.top.abs() => 3,
        s if s.top > 0.45 => 1,
        s if s.top < -0.45 => 2,
        _ => 0,
    }
}

fn unlit(kit: &mut Kit, name: &'static str, c: Color) -> Handle<StandardMaterial> {
    kit.material(name, c, |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, depth_bias: 60.0, ..default() })
}

/// Corona plana y de dos caras, de radio 1, en el plano XY.
fn hoop(inner: f32) -> Geo {
    let mut g = Geo::new();
    for s in [1.0f32, -1.0] {
        g.surface(48, 1, true, move |u, v| { let a = s * u * TAU; Vec3::new(a.cos(), a.sin(), 0.0) * (inner + (1.0 - inner) * v) }, |_, _| Color::WHITE);
    }
    g
}

/// Bola, sombra, huellas y aros de una mesa.
pub fn ball(kit: &mut Kit, lane: usize, kids: &mut Vec<Entity>) {
    let model = kit.root(Transform::from_xyz(0.0, -50.0, 0.0));
    let skin = gear::spawn(kit, gear::Piece::TableBall, gear::Look::plain(BALL), Transform::IDENTITY);
    kit.adopt(model, &[skin]);
    kit.commands.entity(model).insert((Prop(lane, Part::Ball), Recorded));
    kids.push(model);
    for (k, c) in TRAILS.into_iter().enumerate() {
        let e = gear::trail(kit, model, Vec3::ZERO, gear::Look::plain(c));
        let m = unlit(kit, "estela de mesa", c.with_alpha(0.6));
        kit.commands.entity(e).insert((Streak(lane, k), MeshMaterial3d(m)));
        kids.push(e);
    }
    let dark = unlit(kit, "sombra de bola", Color::srgba(0.03, 0.05, 0.12, 0.55));
    let disc = kit.cached("disco de sombra", || {
        let mut g = Geo::new();
        g.disc(Vec3::ZERO, 1.0, Color::WHITE);
        g
    });
    let mark = unlit(kit, "huella de bola", Color::srgba(1.0, 0.98, 0.86, 0.85));
    let print = kit.cached("huella", || {
        let mut g = Geo::new();
        g.lathe(Vec3::ZERO, &[(1.0, 0.0), (0.62, 0.0)], 28, Color::WHITE);
        g
    });
    let (ring, goal) = (kit.cached("aro de pala", || hoop(0.86)), kit.cached("diana de pala", || hoop(0.68)));
    let (soft, gold) = (unlit(kit, "aro", Color::srgba(1.0, 1.0, 1.0, 0.92)), unlit(kit, "aro", Color::srgba(1.0, 0.86, 0.10, 1.0)));
    let hidden = Transform::from_scale(Vec3::splat(1e-3));
    let mut add = |mesh: &Handle<Mesh>, m: &Handle<StandardMaterial>, p: Part| kids.push(kit.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(m.clone()), hidden, Prop(lane, p), NotShadowCaster)).id());
    add(&disc, &dark, Part::Shadow);
    (0..MARKS).for_each(|k| add(&print, &mark, Part::Mark(k)));
    add(&ring, &soft, Part::Ring);
    add(&goal, &gold, Part::Goal);
}

/// Diana de la mesa y lata del reto.
pub fn prizes(kit: &mut Kit, lane: usize, kids: &mut Vec<Entity>) {
    let glow = kit.mats.glow.clone();
    let hidden = Transform::from_xyz(0.0, -50.0, 0.0);
    let target = kit.cached("diana de mesa", || {
        let mut g = Geo::new();
        for (k, (a, b, c)) in [(1.0f32, 0.70f32, hex(0xff6f5e)), (0.70, 0.38, LINE), (0.38, 0.0, hex(0xffc83d))].into_iter().enumerate() {
            g.tex(Tex::Plain).lathe(Vec3::Y * (0.002 + 0.001 * k as f32), &[(a, 0.0), (b, 0.0)], 40, c);
        }
        g
    });
    let e = kit.commands.spawn((Mesh3d(target), MeshMaterial3d(glow), hidden, Prop(lane, Part::Target), NotShadowCaster)).id();
    kids.push(e);
    let mesh = kit.cached("lata", can);
    let toy = kit.mats.toy.clone();
    kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), hidden, Prop(lane, Part::Can))).id());
}

/// Lata de refresco de limón, de 13 cm.
pub fn can() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Metal).lathe(Vec3::ZERO, &[(0.0, 0.0), (0.026, 0.0), (0.034, 0.012), (0.034, 0.112), (0.028, 0.126), (0.026, 0.124), (0.0, 0.122)], 20, hex(0xdfe6ea));
    g.tex(Tex::Plain).lathe(Vec3::ZERO, &[(0.0345, 0.016), (0.0345, 0.106)], 20, hex(0x2fb67c));
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        g.ellipsoid_res(Vec3::new(a.cos() * 0.032, 0.062, a.sin() * 0.032), Vec3::new(0.018, 0.022, 0.018), hex(0xffd93b), 10, 7);
    }
    g
}

/// Lo que hay que enseñar de una bola en este fotograma, en coordenadas de la escena.
pub struct Sight<'a> {
    pub lane: usize,
    /// Desplazamiento de la mesa.
    pub x: f32,
    pub at: Option<Vec3>,
    pub spin: Vec3,
    pub kind: usize,
    pub speed: f32,
    /// Cámara desde la que se mira, para acercarle los aros y agrandar la bola lejana.
    pub eye: Vec3,
    /// Impacto que espera una persona: dónde, segundos que faltan y cuándo empieza a valer.
    pub cue: Option<(Vec3, f32, f32)>,
    pub marks: &'a [(Vec3, f32); MARKS],
    pub clock: f32,
}

/// Lo que se acerca el aro a la cámara, de 0 a 1.
const NEARER: f32 = 0.20;
const TINY: Vec3 = Vec3::splat(1e-3);

pub fn show(v: &Sight, props: &mut Query<(&Prop, &mut Transform), Without<AvatarAnim>>, trails: &mut Query<(&Streak, &mut gear::Trail)>) {
    let side = Vec3::X * v.x;
    for (p, mut tr) in props.iter_mut().filter(|p| p.0.0 == v.lane) {
        match p.1 {
            Part::Ball => {
                let Some(at) = v.at else { tr.translation = Vec3::NEG_Y * 50.0; continue };
                // Lejos se dibuja algo mayor: desde el sofá hay que verla venir.
                let far = ((v.eye.distance(at + side) - 3.0) / 5.0).clamp(0.0, 1.0);
                tr.translation = at + side + Vec3::Y * RADIUS * far * 0.7;
                tr.scale = Vec3::splat(1.15 + 0.75 * far);
                tr.rotate(Quat::from_scaled_axis(v.spin * 0.003));
            }
            Part::Shadow => {
                let Some(at) = v.at else { tr.translation = Vec3::NEG_Y * 50.0; continue };
                let y = if on_table(at) && at.y > TABLE { TABLE + 0.004 } else { 0.026 };
                tr.translation = Vec3::new(at.x + v.x, y, at.z);
                tr.scale = Vec3::splat(0.040 + 0.025 * (at.y - y).clamp(0.0, 2.0));
            }
            Part::Mark(k) => {
                let (at, when) = v.marks[k];
                let age = v.clock - when;
                let s = (age * 14.0).clamp(0.0, 1.0) * (1.0 - ((age - 0.8) / 0.5).clamp(0.0, 1.0));
                tr.translation = Vec3::new(at.x + v.x, if at.y > 0.5 { TABLE + 0.003 } else { 0.025 } + 0.0004 * k as f32, at.z);
                tr.scale = Vec3::new(0.062, 1.0, 0.075) * s.max(1e-3);
            }
            Part::Ring | Part::Goal => {
                let Some((spot, left, early)) = v.cue.filter(|c| c.1 < 0.75) else { tr.scale = TINY; continue };
                // Más cerca de la cámara y más pequeño: se ve igual, y ni el cuerpo ni la mesa lo tapan.
                let spot = spot + side;
                tr.translation = spot.lerp(v.eye, NEARER);
                tr.rotation = Quat::from_rotation_arc(Vec3::Z, (v.eye - spot).normalize_or(Vec3::Z));
                let near = left < early;
                let s = match p.1 {
                    Part::Goal => 0.115 * if near { 1.12 + 0.08 * (v.clock * 26.0).sin() } else { 0.9 },
                    _ if left > -0.05 => 0.115 + 0.52 * (left / 0.75).clamp(0.0, 1.0),
                    _ => 1e-3,
                };
                tr.scale = Vec3::splat((1.0 - NEARER) * s);
            }
            _ => {}
        }
    }
    for (_, mut trail) in trails.iter_mut().filter(|t| t.0.0 == v.lane && (t.0.1 != v.kind || v.at.is_none())) {
        if trail.on {
            trail.on = false;
        }
    }
    for (_, mut trail) in trails.iter_mut().filter(|t| t.0.0 == v.lane && t.0.1 == v.kind && v.at.is_some()) {
        trail.on = true;
        let fancy = if v.kind > 0 { 1.5 } else { 1.0 };
        (trail.life, trail.thick) = ((0.13 + 0.008 * v.speed) * fancy, (0.013 + 0.0008 * v.speed) * fancy);
    }
}

// ---------------------------------------------------------------- Fotos

/// Fondo de las fotos: el mar, el horizonte y la barandilla con farolillos.
fn seaside(kit: &mut Kit, kids: &mut Vec<Entity>, sea: Color) {
    let glow = kit.mats.glow.clone();
    let mut g = Geo::new();
    g.tex(Tex::Plain).block(Vec3::new(0.0, 0.2, -26.0), Vec3::new(50.0, 1.2, 0.2), sea).block(Vec3::new(0.0, 1.32, -25.9), Vec3::new(50.0, 0.05, 0.1), lighten(sea, 0.5));
    kids.push(kit.geo(g, &glow, Transform::IDENTITY));
    let mut g = Geo::new();
    g.tex(Tex::Wood).block(Vec3::new(0.0, -0.05, -3.0), Vec3::new(14.0, 0.05, 9.0), hex(0xd8ab78));
    g.tex(Tex::Court).block(Vec3::Y * 0.004, Vec3::new(FIELD.x, 0.012, FIELD.y), MAT);
    fence(&mut g, Vec3::new(-14.0, 0.0, -8.5), Vec3::new(14.0, 0.0, -8.5), 1.0, CREAM);
    garland(&mut g, Vec3::new(-7.0, 3.5, -5.5), Vec3::new(7.0, 3.5, -5.5), 0.22, 0);
    kids.push(kit.toy(g, Transform::IDENTITY));
    for (k, x) in [-6.4f32, 6.8].into_iter().enumerate() {
        kids.push(kit.toy(props::palm(x.signum() * 0.35), put(x, 0.0, -10.0, k as f32, 1.1)));
    }
}

/// Estela gruesa hacia quien mira.
fn comet(kit: &mut Kit, from: Vec3, to: Vec3, c: Color, w: f32, kids: &mut Vec<Entity>) {
    let path: Vec<Vec3> = (0..=16).map(|k| { let t = k as f32 / 16.0; from.lerp(to, t) + Vec3::Y * 0.35 * t * (1.0 - t) }).collect();
    let mut g = Geo::new();
    g.tex(Tex::Plain).tube_tapered(&path, |t| 0.004 + w * t, Color::WHITE);
    let m = unlit(kit, "estela", c.with_alpha(0.5));
    kids.push(kit.geo(g, &m, Transform::IDENTITY));
    kids.push(gear::spawn(kit, gear::Piece::TableBall, gear::Look::plain(BALL), Transform::from_translation(to).with_scale(Vec3::splat(w / RADIUS * 1.25))));
}

/// Un jugador congelado a mitad de un golpe.
fn frozen(kit: &mut Kit, who: usize, at: Transform, action: Action, k: f32, grip: Color, kids: &mut Vec<Entity>) {
    let e = kit.avatar_playing(&crate::booth::cast(who), at, Anim::PaddleReady, 0.3);
    gear::hold(kit, e, gear::RIGHT, gear::Piece::Paddle, gear::Look::plain(grip));
    kit.commands.queue(move |world: &mut World| {
        if let Some(mut a) = world.get_mut::<AvatarAnim>(e) {
            a.scrub(action, k);
        }
    });
    kids.push(e);
}

/// Partido: una derecha liftada que se viene encima, por encima de la red.
pub fn poster(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    seaside(kit, kids, hex(0x3fb6cf));
    kids.push(table(kit));
    frozen(kit, 1, put(0.22, 0.0, -1.95, 0.12, 1.0), Action::PaddleForehand, 0.52, hex(0xe2483f), kids);
    comet(kit, Vec3::new(-0.15, 1.05, -1.45), Vec3::new(-0.40, 1.28, 0.95), TRAILS[1], 0.066, kids);
    (Vec3::new(0.30, 1.52, 2.35), Vec3::new(-0.02, 1.13, -1.0), 0.62, hex(0x9adcf0))
}

/// Reto: la máquina en primer plano, tres bolas en el aire y quien las espera, al atardecer.
pub fn poster_drill(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    seaside(kit, kids, hex(0xff8f7a));
    let turn = Quat::from_rotation_y(PI);
    let t = table(kit);
    kids.push(t);
    let holder = kit.root(Transform::from_rotation(turn));
    let mut parts = vec![];
    machine(kit, 0.0, 9, &mut parts);
    kit.adopt(holder, &parts);
    kids.push(holder);
    frozen(kit, 4, put(-0.55, 0.0, -2.05, 0.15, 1.0), Action::PaddleBackhand, 0.40, hex(0x2f6fd0), kids);
    let mouth = turn * (super::drill::MOUTH - Vec3::Y * 0.05);
    for (to, c, w) in [(Vec3::new(-0.62, 1.18, -1.05), TRAILS[0], 0.030), (Vec3::new(0.45, 1.05, -0.35), TRAILS[2], 0.036), (Vec3::new(0.08, 1.42, 0.55), TRAILS[1], 0.042)] {
        comet(kit, mouth, to, c, w, kids);
    }
    (Vec3::new(1.75, 1.95, 3.35), Vec3::new(-0.05, 1.02, 0.0), 0.60, hex(0xffd2a0))
}
