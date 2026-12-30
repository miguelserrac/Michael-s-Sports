//! El Corro de los Duelos: tarima de piedra en medio de un estanque, gradas, estandartes y braseros.
//! También las marcas que dicen por dónde va un corte y cómo está puesta una guardia.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::cuts::Thing;
use super::rules::way;
use crate::avatar::{Action, Anim, AvatarAnim, AvatarSpec};
use crate::booth::View;
use crate::decor::*;
use crate::gear;
use crate::geo::*;
use crate::kit::Kit;
use crate::play::movers::Sway;
use crate::play::{crowd, fx};
use crate::props;
use crate::sports::table_tennis::scene::stranger;
use crate::state::*;
use crate::textures::Tex;

pub const MARBLE: Color = hex(0xf6ead2);
const SAND: Color = hex(0xe6cfa4);
pub const TEAL: Color = hex(0x18b8b0);
const DEEP: Color = hex(0x1f6f78);
pub const CORAL: Color = hex(0xf2694f);
const IRON: Color = hex(0x3c4a52);

/// Altura de la tarima y del agua del estanque.
pub const DAIS: f32 = 0.85;
pub const WATER: f32 = 0.20;
const ISLE: f32 = 3.55;
const SHORE: f32 = 7.0;

/// Orientación de una hoja que cruza con esta línea, vista desde la espalda de quien la lleva.
pub fn blade(line: Vec2) -> Quat {
    // Mejor con la punta hacia arriba.
    let l = if line.y < -0.05 { -line } else { line };
    Quat::from_rotation_arc(Vec3::NEG_Z, Vec3::new(l.x, l.y, -0.22).normalize())
}

/// Lo que se queda en la isla: se ve también desde el aire.
pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let mut g = Geo::new();
    // Brocal del estanque y tarima con su rueda de losas.
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(7.75, 0.0), (7.72, 0.34), (7.66, 0.42), (7.06, 0.42), (SHORE, 0.36), (SHORE, -0.1)], 64, MARBLE);
    g.lathe(Vec3::ZERO, &[(ISLE + 0.06, -0.1), (ISLE, 0.62), (ISLE + 0.10, 0.66), (ISLE + 0.12, 0.80), (ISLE + 0.06, DAIS), (ISLE - 0.40, DAIS)], 64, SAND);
    g.tex(Tex::Tiles).lathe(Vec3::ZERO, &[(ISLE - 0.40, DAIS), (1.35, DAIS), (0.0, DAIS)], 64, MARBLE);
    g.tex(Tex::Plain);
    for (a, b, c) in [(ISLE - 0.10, ISLE - 0.28, CORAL), (2.62, 2.54, DEEP), (1.38, 1.28, DEEP)] {
        g.lathe(Vec3::Y * (DAIS + 0.004), &[(a, 0.0), (b, 0.0)], 64, c);
    }
    // Ola de mosaico alrededor del centro y las dos rayas de salida.
    for k in 0..24 {
        let (a, b) = (k as f32 / 24.0 * TAU, (k as f32 + 0.62) / 24.0 * TAU);
        let on = |a: f32, r: f32| Vec3::new(a.cos() * r, DAIS + 0.004, a.sin() * r);
        g.fan(on(b, 1.72), &[on(b, 2.26), on(a, 2.0)], |_| Vec3::Y, if k % 2 == 0 { TEAL } else { hex(0x7fd6c8) });
    }
    for s in [-1.0f32, 1.0] {
        g.block(Vec3::new(0.0, DAIS + 0.003, s * 0.70), Vec3::new(0.42, 0.003, 0.025), IRON);
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
    // El agua del foso: el mar del juego se guía por el relieve de la isla y aquí solo daría espuma,
    // así que es una lámina ondulada que se aclara junto a la piedra.
    let wave = |p: Vec2| (p.y * 4.6 + (p.x * 3.1).sin() * 0.9).sin() * 0.55 + (p.x * 3.7 - p.y * 2.1).sin() * 0.45;
    let mut g = Geo::new();
    g.tex(Tex::Plain).surface(260, 40, true, |u, v| {
        let (a, r) = (-u * TAU, SHORE + 0.02 - (SHORE - ISLE + 0.1) * v);
        let p = Vec2::new(a.cos(), a.sin()) * r;
        Vec3::new(p.x, WATER + wave(p) * 0.012, p.y)
    }, |p, _| {
        let (k, r) = (wave(p.xz()), p.xz().length());
        let edge = 1.0 - ((r - ISLE).min(SHORE - r) * 1.6).clamp(0.0, 1.0);
        let c = mix(mix(hex(0x1190b4), hex(0x3cc4d4), (k * 0.5 + 0.5).clamp(0.0, 1.0)), hex(0x8fe6e4), edge * 0.7);
        mix(c, hex(0xd8f6f8), ((k - 0.45) * 1.8).clamp(0.0, 1.0).powi(2) * 0.55)
    });
    let e = kit.toy(g, Transform::IDENTITY);
    kit.commands.entity(e).insert(NotShadowCaster);
    kids.push(e);
    // Nenúfares, estandartes y braseros en el brocal.
    let mut g = Geo::new();
    for k in 0..16 {
        let (a, r) = (0.35 + k as f32 / 16.0 * TAU, 5.9 + 0.75 * dice(k + 3));
        if (a.sin()).abs() > 0.93 { continue }
        let p = Vec3::new(a.cos() * r, WATER + 0.015, a.sin() * r);
        let s = 0.20 + 0.12 * dice(k + 21);
        g.tex(Tex::Leaf).disc(p, s, hex(0x4e9f55)).disc(p + Vec3::new(s * 1.3, 0.002, s * 0.4), s * 0.6, hex(0x67b562));
        if k % 3 == 0 {
            for i in 0..7 {
                let b = i as f32 / 7.0 * TAU;
                g.tex(Tex::Plain).ellipsoid_res(p + Vec3::new(b.cos() * 0.07, 0.05, b.sin() * 0.07), Vec3::new(0.05, 0.06, 0.05), if k % 2 == 0 { hex(0xffd0e0) } else { Color::WHITE }, 8, 6);
            }
            g.ellipsoid_res(p + Vec3::Y * 0.07, Vec3::splat(0.04), hex(0xffd23f), 8, 6);
        }
    }
    for p in braziers() {
        g.tex(Tex::Masonry).lathe(p, &[(0.26, 0.0), (0.24, 0.10), (0.13, 0.18), (0.11, 0.62), (0.20, 0.70)], 18, MARBLE);
        g.tex(Tex::Metal).lathe(p + Vec3::Y * 0.68, &[(0.10, 0.0), (0.27, 0.16), (0.29, 0.22), (0.25, 0.20), (0.0, 0.12)], 20, IRON);
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
    for (k, a) in [0.62f32, PI - 0.62, PI + 0.62, -0.62].into_iter().enumerate() {
        let p = Vec3::new(a.cos() * 9.2, 0.0, a.sin() * 9.2);
        let e = kit.toy(standard(k), Transform::from_translation(p));
        kit.commands.entity(e).insert(Sway { base: Quat::from_rotation_y((-p.x).atan2(-p.z)), axis: Vec3::Z, amp: 0.018, speed: 1.3, phase: k as f32 });
        kids.push(e);
    }
}

fn braziers() -> [Vec3; 4] {
    [0.95f32, PI - 0.95, PI + 0.95, -0.95].map(|a| Vec3::new(a.cos() * 7.36, 0.42, a.sin() * 7.36))
}

/// Estandarte alto con dos espadas de espuma cruzadas.
fn standard(k: usize) -> Geo {
    let mut g = Geo::new();
    let c = if k.is_multiple_of(2) { TEAL } else { CORAL };
    g.tex(Tex::Wood).capsule(Vec3::ZERO, Vec3::Y * 4.3, 0.055, 0.045, hex(0x8a5f3c)).capsule(Vec3::new(-0.62, 4.12, 0.0), Vec3::new(0.62, 4.12, 0.0), 0.035, 0.035, hex(0x8a5f3c));
    g.tex(Tex::Plain).ball(Vec3::Y * 4.38, 0.09, hex(0xf4b63f));
    for f in [1.0f32, -1.0] {
        g.tex(Tex::Cloth).surface(8, 14, false, move |u, v| {
            let x = (u * 2.0 - 1.0) * 0.55 * f;
            let low = 1.75 + 0.35 * (x / 0.55).abs();
            Vec3::new(x, low + (4.08 - low) * v, f * 0.006 + 0.05 * (v * 7.0 + x * 2.0).sin() * (1.0 - v))
        }, move |p, _| if p.y > 3.92 || p.y < 1.87 + 0.35 * (p.x / 0.55).abs() { MARBLE } else { c });
        for s in [-1.0f32, 1.0] {
            let q = Quat::from_rotation_z(s * 0.62);
            g.tex(Tex::Plain).block_q(Vec3::new(0.0, 3.05, f * 0.075), q, Vec3::new(0.035, 0.42, 0.006), MARBLE).block_q(Vec3::new(0.0, 3.05, f * 0.075) + q * Vec3::Y * -0.24, q, Vec3::new(0.13, 0.025, 0.009), hex(0xf4b63f));
        }
    }
    g
}

/// Gradas a los lados y curiosos de pie.
pub fn people(kit: &mut Kit, session: &Session, kids: &mut Vec<Entity>) {
    for s in [-1.0f32, 1.0] {
        kids.push(crowd::stand(kit, put(s * 8.35, 0.0, 0.0, -s * FRAC_PI_2, 1.0), 7.0, 2));
    }
    for (k, a) in [-1.95f32, -1.72, -1.42, -1.18].into_iter().enumerate() {
        let p = Vec3::new(a.cos() * 9.0, 0.0, a.sin() * 9.0);
        let who = stranger(session, "corro", 1 + k * 3);
        kids.push(kit.avatar_playing(&who, Transform::from_translation(p).with_rotation(Quat::from_rotation_y((-p.x).atan2(-p.z))), if k % 2 == 0 { Anim::Clap } else { Anim::Idle }, k as f32 * 1.3));
    }
}

/// Fuego en los braseros y, con poca luz, lámparas de verdad.
pub fn lights(kit: &mut Kit, day: Daytime, kids: &mut Vec<Entity>) {
    let power = match day {
        Daytime::Day => 0.0,
        Daytime::Sunset => 160_000.0,
        Daytime::Night => 520_000.0,
    };
    for p in braziers() {
        fx::flame(kit, p + Vec3::Y * 0.84, 0.30, power, kids);
    }
    if day == Daytime::Night {
        kids.push(fx::lamp(kit, Vec3::new(0.0, 6.2, 1.5), hex(0xffe3bd), 900_000.0, 16.0));
    }
}

// ---------------------------------------------------------------- Marcas de corte y de guardia

/// Media luna que dice por dónde va un corte: de quién es.
#[derive(Component)]
pub struct Slash(pub usize);

/// Barra de luz sobre una hoja en guardia, o por donde hay que ponerla.
#[derive(Component)]
pub struct Bar(pub usize);

fn glowing(kit: &mut Kit, name: &'static str, c: Color) -> Handle<StandardMaterial> {
    kit.material(name, c, |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, depth_bias: 80.0, cull_mode: None, ..default() })
}

/// Flecha gruesa de `y` −1 a 1, apuntando a +Y, por las dos caras y con borde oscuro.
pub fn arrow() -> Geo {
    let mut g = Geo::new();
    let shape = |s: f32| [Vec2::new(-0.17 * s, -1.0 - 0.06 * (s - 1.0) * 5.0), Vec2::new(0.17 * s, -1.0 - 0.06 * (s - 1.0) * 5.0), Vec2::new(0.17 * s, 0.22), Vec2::new(0.50 * s, 0.22 - 0.10 * (s - 1.0)), Vec2::new(0.0, 1.0 + 0.45 * (s - 1.0)), Vec2::new(-0.50 * s, 0.22 - 0.10 * (s - 1.0)), Vec2::new(-0.17 * s, 0.22)];
    g.tex(Tex::Plain).prism(&shape(1.28), 0.02, Transform::IDENTITY, hex(0x12323c)).prism(&shape(1.0), 0.06, Transform::IDENTITY, Color::WHITE);
    g
}

pub fn marks(kit: &mut Kit, who: usize, kids: &mut Vec<Entity>) {
    let hidden = Transform::from_scale(Vec3::splat(1e-3));
    let mesh = kit.cached("flecha de corte", arrow);
    let m = glowing(kit, "flecha de corte", Color::LinearRgba(hex(0xffc021).to_linear() * 2.2));
    kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), hidden, Slash(who), NotShadowCaster)).id());
    let mesh = kit.cached("barra de guardia", || {
        let mut g = Geo::new();
        g.tex(Tex::Plain).capsule(Vec3::NEG_Y, Vec3::Y, 0.07, 0.07, Color::WHITE);
        g
    });
    let m = glowing(kit, "barra de guardia", hex(0x5ff0e2).with_alpha(0.55));
    kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), hidden, Bar(who), NotShadowCaster)).id());
}

/// Giro de una marca para que apunte en esa dirección, vista desde la espalda de quien mira hacia
/// `yaw` (0, hacia −Z).
pub fn aimed(v: Vec2, yaw: f32) -> Quat {
    Quat::from_rotation_y(yaw) * Quat::from_rotation_z(-v.x.atan2(v.y))
}

// ---------------------------------------------------------------- Lo que se corta

/// Una pieza entera, de unos 35 cm, con el centro en el origen.
fn thing(t: Thing) -> Geo {
    let mut g = Geo::new();
    match t {
        Thing::Melon => {
            g.tex(Tex::Wood).surface(36, 20, true, |u, v| {
                let (a, b) = (-u * TAU, (v - 0.5) * PI);
                Vec3::new(a.cos() * b.cos() * 0.21, b.sin() * 0.19, a.sin() * b.cos() * 0.21)
            }, |p, _| if (p.z.atan2(p.x) / TAU * 9.0).rem_euclid(1.0) < 0.42 { hex(0x2f7d3f) } else { hex(0x7ac25a) });
        }
        Thing::Pineapple => {
            g.tex(Tex::Wood).surface(30, 18, true, |u, v| {
                let (a, b) = (-u * TAU, (v - 0.5) * PI);
                let k = 1.0 + 0.05 * ((u * 60.0 + v * 30.0).sin() * (u * 60.0 - v * 30.0).sin());
                Vec3::new(a.cos() * b.cos() * 0.145 * k, b.sin() * 0.20 - 0.03, a.sin() * b.cos() * 0.145 * k)
            }, |p, _| {
                let (u, v) = (p.z.atan2(p.x) / TAU, p.y / 0.40);
                let line = |k: f32| (k.rem_euclid(1.0) - 0.5).abs() < 0.12;
                if line(u * 10.0 + v * 6.0) || line(u * 10.0 - v * 6.0) { hex(0xb9731f) } else { hex(0xf0b53a) }
            });
            for k in 0..11 {
                let (a, r) = (k as f32 * 2.4, 0.02 + 0.006 * k as f32);
                let p = Vec3::new(a.cos() * r, 0.15, a.sin() * r);
                g.tex(Tex::Leaf).capsule(p, p + Vec3::new(a.cos() * 0.09, 0.19 - 0.010 * k as f32, a.sin() * 0.09), 0.020, 0.004, hex(0x4fa04a));
            }
        }
        Thing::Orange => {
            g.tex(Tex::Wood).ellipsoid_res(Vec3::ZERO, Vec3::new(0.17, 0.16, 0.17), hex(0xff9a2e), 30, 20);
            g.tex(Tex::Leaf).ellipsoid_res(Vec3::new(0.05, 0.17, 0.0), Vec3::new(0.06, 0.012, 0.03), hex(0x4fa04a), 10, 6);
        }
        Thing::Bread => {
            g.tex(Tex::Wood).ellipsoid_res(Vec3::ZERO, Vec3::new(0.25, 0.13, 0.16), hex(0xd99a4e), 30, 18);
            for k in 0..3 {
                g.tex(Tex::Plain).ellipsoid_res(Vec3::new(-0.10 + 0.10 * k as f32, 0.115, 0.0), Vec3::new(0.018, 0.022, 0.085), hex(0xf7dcaa), 10, 6);
            }
        }
        Thing::Cheese => {
            g.tex(Tex::Plain).lathe(Vec3::NEG_Y * 0.13, &[(0.0, 0.0), (0.20, 0.0), (0.225, 0.03), (0.225, 0.23), (0.20, 0.26), (0.0, 0.26)], 32, hex(0xffc93d));
            for k in 0..9 {
                let a = k as f32 * 2.4;
                g.ellipsoid_res(Vec3::new(a.cos() * 0.222, -0.07 + 0.15 * dice(k), a.sin() * 0.222), Vec3::splat(0.022 + 0.012 * dice(k + 5)), hex(0xe39f1f), 9, 7);
            }
        }
        Thing::Bamboo => {
            g.tex(Tex::Wood).lathe(Vec3::NEG_Y * 0.29, &[(0.0, 0.0), (0.078, 0.0), (0.074, 0.17), (0.086, 0.18), (0.075, 0.19), (0.075, 0.37), (0.086, 0.38), (0.074, 0.39), (0.075, 0.58), (0.0, 0.57)], 22, hex(0x8cc152));
            g.tex(Tex::Leaf).ellipsoid_res(Vec3::new(0.12, 0.12, 0.0), Vec3::new(0.075, 0.010, 0.025), hex(0x5da53f), 10, 6);
        }
        Thing::Log => {
            g.tex(Tex::WetWood).lathe(Vec3::NEG_Y * 0.21, &[(0.0, 0.0), (0.145, 0.0), (0.155, 0.02), (0.150, 0.40), (0.140, 0.42)], 22, hex(0x9a6a42));
            for (k, r) in [0.140f32, 0.100, 0.058].into_iter().enumerate() {
                g.tex(Tex::Wood).lathe(Vec3::Y * (0.21 + 0.001 * k as f32), &[(r, 0.0), (r - 0.036, 0.0), (0.0, 0.0)], 22, if k % 2 == 0 { hex(0xe9c48c) } else { hex(0xcf9f64) });
            }
        }
        Thing::Candle => {
            g.tex(Tex::Plain).lathe(Vec3::NEG_Y * 0.24, &[(0.0, 0.0), (0.105, 0.0), (0.105, 0.46), (0.095, 0.48), (0.0, 0.45)], 24, hex(0xfff0d6));
            for k in 0..5 {
                let a = k as f32 * 1.3;
                g.capsule(Vec3::new(a.cos() * 0.103, 0.21, a.sin() * 0.103), Vec3::new(a.cos() * 0.107, 0.10 - 0.05 * dice(k), a.sin() * 0.107), 0.016, 0.022, hex(0xffe6bd));
            }
            g.lathe(Vec3::NEG_Y * 0.10, &[(0.108, 0.0), (0.108, 0.07)], 24, TEAL).capsule(Vec3::Y * 0.20, Vec3::Y * 0.27, 0.007, 0.006, IRON);
        }
        Thing::Cake => (0..3).for_each(|k| tier(&mut g, k, TIERS[k])),
        Thing::Bell => {
            g.tex(Tex::Metal).lathe(Vec3::NEG_Y * 0.20, &[(0.17, 0.02), (0.205, 0.0), (0.19, 0.05), (0.145, 0.16), (0.125, 0.29), (0.08, 0.36), (0.0, 0.38)], 32, hex(0xf0bd4a));
            g.torus(Vec3::NEG_Y * 0.11, 0.166, 0.010, hex(0xc98d28)).torus_oriented(Vec3::Y * 0.22, Quat::from_rotation_x(FRAC_PI_2), 0.045, 0.014, hex(0xc98d28));
            g.ellipsoid_res(Vec3::NEG_Y * 0.21, Vec3::splat(0.045), hex(0x8f651c), 12, 9);
        }
    }
    g
}

/// Alturas de los tres pisos de la tarta.
const TIERS: [f32; 3] = [-0.24, -0.06, 0.12];

/// Un piso de la tarta, con la base a esa altura; el de arriba, con su guinda.
fn tier(g: &mut Geo, k: usize, y: f32) {
    let (r, c, cream) = [(0.27f32, hex(0xffb3c8), Color::WHITE), (0.20, hex(0xfff3dc), hex(0xff7fa3)), (0.13, hex(0xffb3c8), Color::WHITE)][k];
    g.tex(Tex::Plain).lathe(Vec3::Y * y, &[(0.0, 0.0), (r, 0.0), (r, 0.16), (r - 0.02, 0.18), (0.0, 0.18)], 32, c);
    let n = 14 - k * 4;
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU;
        g.ellipsoid_res(Vec3::new(a.cos() * (r - 0.01), y + 0.175, a.sin() * (r - 0.01)), Vec3::splat(0.027), cream, 9, 7);
    }
    if k == 2 { g.ellipsoid_res(Vec3::Y * (y + 0.215), Vec3::splat(0.042), hex(0xe23b3b), 12, 9); }
}

/// Lo que mide de la base al centro.
pub fn foot(t: Thing) -> f32 {
    match t {
        Thing::Melon => 0.19,
        Thing::Pineapple => 0.23,
        Thing::Orange => 0.16,
        Thing::Bread | Thing::Cheese => 0.13,
        Thing::Bamboo => 0.29,
        Thing::Log => 0.21,
        Thing::Candle | Thing::Cake => 0.24,
        Thing::Bell => 0.24,
    }
}

/// Color de dentro, el que se ve en el corte.
pub fn flesh(t: Thing) -> Color {
    match t {
        Thing::Melon => hex(0xff5f63),
        Thing::Pineapple => hex(0xffe27a),
        Thing::Orange => hex(0xffc061),
        Thing::Bread => hex(0xfff0cf),
        Thing::Cheese => hex(0xffe68f),
        Thing::Bamboo => hex(0xe9f2c0),
        Thing::Log => hex(0xefcd96),
        Thing::Candle => hex(0xfff8e8),
        Thing::Cake => hex(0xffe0ea),
        Thing::Bell => hex(0xf0bd4a),
    }
}

/// Piezas enteras. De la tarta, los pisos que quedan.
pub fn whole_mesh(kit: &mut Kit, t: Thing, left: u8) -> Handle<Mesh> {
    if t == Thing::Cake && left < 3 {
        return kit.cached_kind("tarta empezada", left as usize, || {
            let mut g = Geo::new();
            (0..left as usize).for_each(|k| tier(&mut g, k, TIERS[k]));
            g
        });
    }
    kit.cached_kind("cosa que se corta", t as usize, || thing(t))
}

/// Mitad de una pieza, partida por una línea que pasa por el centro, y hacia dónde sale. De la
/// tarta, el piso `layer`.
pub fn half_mesh(kit: &mut Kit, t: Thing, layer: usize, dir: u8, right: bool) -> (Handle<Mesh>, Vec3) {
    // Ida y vuelta son la misma línea, con los lados cambiados.
    let line = dir % 4;
    let side = if right == (dir < 4) { 1.0 } else { -1.0 };
    let along = way(line);
    let n = Vec3::new(along.y, -along.x, 0.0) * side;
    let key = (t as usize * 4 + layer) * 8 + line as usize * 2 + usize::from(side > 0.0);
    let mesh = kit.cached_kind("mitad", key, || {
        let mut g = Geo::new();
        if t == Thing::Cake { tier(&mut g, layer, -0.09) } else { g = thing(t) }
        g.sliced(n, flesh(t))
    });
    (mesh, n)
}

/// Altura del centro de lo que se ha cortado, desde el centro de la pieza entera.
pub fn cut_height(t: Thing, layer: usize) -> f32 {
    if t == Thing::Cake { TIERS[layer] + 0.09 } else { 0.0 }
}

/// Tocón donde sube lo que se corta, con la tarima detrás.
pub fn stump() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::WetWood).lathe(Vec3::ZERO, &[(0.40, 0.0), (0.33, 0.10), (0.30, 0.50), (0.31, 0.56)], 26, hex(0x9a6a42));
    for (k, r) in [0.31f32, 0.24, 0.16, 0.08].into_iter().enumerate() {
        g.tex(Tex::Wood).lathe(Vec3::Y * (0.56 + 0.001 * k as f32), &[(r, 0.0), (r - 0.07, 0.0), (0.0, 0.0)], 26, if k % 2 == 0 { hex(0xe9c48c) } else { hex(0xd3a56b) });
    }
    g
}

// ---------------------------------------------------------------- Fotos

/// Un esgrimista congelado a mitad de un gesto.
fn frozen(kit: &mut Kit, who: usize, at: Transform, action: Option<(Action, f32)>, guard: Option<Vec2>, c: Color, kids: &mut Vec<Entity>) {
    let e = kit.avatar_playing(&crate::booth::cast(who), at, Anim::SwordGuard, 0.3);
    gear::hold(kit, e, gear::RIGHT, gear::Piece::Sword, gear::Look::plain(c));
    kit.commands.queue(move |world: &mut World| {
        if let Some(mut a) = world.get_mut::<AvatarAnim>(e) {
            a.blade = guard.map(blade);
            if let Some((action, k)) = action { a.scrub(action, k) }
        }
    });
    kids.push(e);
}

fn backdrop(kit: &mut Kit, kids: &mut Vec<Entity>, sea: Color) {
    let glow = kit.mats.glow.clone();
    let mut g = Geo::new();
    g.tex(Tex::Plain).block(Vec3::new(0.0, 0.0, -30.0), Vec3::new(60.0, 1.6, 0.2), sea).block(Vec3::new(0.0, 1.62, -29.9), Vec3::new(60.0, 0.05, 0.1), lighten(sea, 0.5));
    kids.push(kit.geo(g, &glow, Transform::IDENTITY));
    let mut g = Geo::new();
    for (k, (x, z, h)) in [(-4.6f32, -7.5f32, 3.6f32), (-1.6, -9.0, 2.2), (4.9, -8.0, 4.2)].into_iter().enumerate() {
        g.tex(Tex::Masonry).append(&column(h, 0.42, MARBLE), Transform::from_xyz(x, 0.0, z));
        g.append(&props::bush(hex(0x58a544), k as f32), Transform::from_xyz(x + 0.8, 0.0, z + 0.3).with_scale(Vec3::splat(0.7)));
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
}

pub fn poster_duel(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    venue(kit, kids);
    backdrop(kit, kids, hex(0x3fb6cf));
    let side = FRAC_PI_2;
    frozen(kit, 1, put(-0.66, DAIS, 0.0, side, 1.0), Some((Action::Cut(4), 0.50)), None, PLAYER_COLORS[0], kids);
    frozen(kit, 5, put(0.72, DAIS, 0.0, -side, 1.0), None, Some(Vec2::new(0.95, 0.3)), PLAYER_COLORS[1], kids);
    (Vec3::new(0.35, 2.25, 4.3), Vec3::new(0.0, 1.95, 0.0), 0.50, hex(0x9adcf0))
}

pub fn poster_cuts(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    venue(kit, kids);
    backdrop(kit, kids, hex(0x58c4c0));
    let toy = kit.mats.toy.clone();
    kids.push(kit.toy(stump(), Transform::from_xyz(0.15, DAIS, 0.35)));
    // Una sandía que se abre en diagonal, y lo demás por los aires.
    for (right, x) in [(true, 1.0f32), (false, -1.0)] {
        let (m, n) = half_mesh(kit, Thing::Melon, 0, 3, right);
        kids.push(kit.commands.spawn((Mesh3d(m), MeshMaterial3d(toy.clone()), Transform::from_translation(Vec3::new(0.15, DAIS + 1.02, 0.35) + n * 0.13).with_rotation(Quat::from_rotation_y(x * 0.35) * Quat::from_rotation_z(-x * 0.16)).with_scale(Vec3::splat(1.25)))).id());
    }
    for (t, at, tilt) in [(Thing::Orange, Vec3::new(0.95, DAIS + 1.55, 0.2), 0.4f32), (Thing::Pineapple, Vec3::new(1.25, DAIS + 0.75, 0.5), -0.5), (Thing::Cake, Vec3::new(-1.15, DAIS + 0.55, 1.0), 0.12)] {
        let m = whole_mesh(kit, t, 3);
        kids.push(kit.commands.spawn((Mesh3d(m), MeshMaterial3d(toy.clone()), Transform::from_translation(at).with_rotation(Quat::from_rotation_z(tilt)))).id());
    }
    frozen(kit, 3, put(-0.30, DAIS, -0.75, 0.25, 1.0), Some((Action::Cut(3), 0.60)), None, PLAYER_COLORS[2], kids);
    (Vec3::new(0.20, 2.35, 3.7), Vec3::new(0.10, 1.80, 0.0), 0.54, hex(0xa5e6e0))
}

pub fn poster_onslaught(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    backdrop(kit, kids, hex(0xe58f6a));
    super::course::poster_set(kit, kids);
    frozen(kit, 0, put(0.55, 0.0, 0.9, PI - 0.55, 1.0), Some((Action::Cut(6), 0.30)), None, PLAYER_COLORS[0], kids);
    for (k, (x, z, yaw)) in [(-0.45f32, -0.75f32, 0.25f32), (-1.35, -1.5, 0.45), (0.75, -2.1, -0.1)].into_iter().enumerate() {
        let e = super::course::villain(kit, [super::onslaught::Kind::Guard, super::onslaught::Kind::Brute, super::onslaught::Kind::Swift][k], put(x, 0.0, z, yaw, 1.0), k as u32);
        kids.push(e);
    }
    (Vec3::new(1.55, 1.75, 3.1), Vec3::new(-0.15, 1.10, 0.0), 0.62, hex(0xffc9a0))
}
