//! La lancha con su torre, las dos olas de la estela, las rampas flotantes y la foto de la tarjeta.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;

use super::ride::wave;
use super::tow::{KICKER, Kicker, Tow, rise};
use crate::avatar::{Anim, Target};
use crate::booth::View;
use crate::catalog::Sport;
use crate::decor::*;
use crate::gear;
use crate::geo::*;
use crate::island::Ground;
use crate::kit::Kit;
use crate::props;
use crate::textures::Tex;

const PINK: Color = hex(0xff5f9e);
const TEAL: Color = hex(0x16b3ad);
const NAVY: Color = hex(0x23406b);
const STEEL: Color = hex(0xb9c2cd);
/// De donde sale el cabo, en la torre de la lancha.
pub const TOWER: Vec3 = Vec3::new(0.0, 2.35, -0.55);
/// Donde se sienta quien la lleva: el avatar va como en la moto.
pub const HELM: Vec3 = Vec3::new(0.42, 0.42, 0.75);
/// Y quien va de pie detrás, mirando a la tabla.
pub const SPOTTER: Vec3 = Vec3::new(-0.45, 0.50, -1.25);

/// Lancha de esquí, de 6,4 m, mirando hacia +Z y con el agua en y = 0.
pub fn boat() -> Geo {
    let mut g = Geo::new();
    // Media manga y quilla a lo largo, de popa a proa.
    let beam = |k: f32| 1.18 * (1.0 - ((k - 0.35).max(0.0) / 0.65).powf(2.4)).max(0.0).powf(0.62) * (0.90 + 0.10 * (k * 3.0).min(1.0));
    let keel = |k: f32| -0.38 + 0.62 * ((k - 0.55).max(0.0) / 0.45).powf(1.8);
    let gunwale = |k: f32| 0.82 + 0.26 * k * k;
    let z = |k: f32| -3.0 + 6.4 * k;
    let hull = |u: f32, v: f32| {
        // De una borda a la otra por debajo de la quilla.
        let a = u * PI;
        let (c, s) = (a.cos(), a.sin());
        let y = gunwale(v) + (keel(v) - gunwale(v)) * s.max(0.0).powf(0.62);
        Vec3::new(c.signum() * c.abs().powf(0.55) * beam(v), y, z(v))
    };
    let paint = |p: Vec3, _: Vec3| if p.y > 0.70 + 0.05 * p.z { Color::WHITE } else if p.y > 0.46 + 0.05 * p.z { PINK } else if p.y > 0.38 + 0.05 * p.z { hex(0xffd23f) } else { Color::WHITE };
    g.tex(Tex::Plain).surface(48, 60, false, hull, paint);
    // Espejo de popa, cubierta de proa y bañera.
    let rim: Vec<Vec3> = (0..=24).map(|i| hull(i as f32 / 24.0, 0.0)).collect();
    g.fan(Vec3::new(0.0, 0.40, z(0.0)), &rim, |_| Vec3::NEG_Z, Color::WHITE);
    g.surface(12, 24, false, |u, v| { let k = 0.62 + 0.38 * v; Vec3::new((u * 2.0 - 1.0) * beam(k), gunwale(k) + 0.10 * (1.0 - (u * 2.0 - 1.0).powi(2)) * (1.0 - v), z(k)) }, |p, _| if p.x.abs() < 0.16 { PINK } else { Color::WHITE });
    g.tex(Tex::WetWood).surface(6, 24, false, |u, v| { let k = 0.66 * v; Vec3::new((u * 2.0 - 1.0) * beam(k) * 0.97, 0.42, z(k)) }, |_, _| hex(0xc99b68));
    for s in [-1.0, 1.0] {
        // Bordas forradas por dentro y tubo de la regala.
        g.tex(Tex::Leather).surface(20, 3, false, |u, v| { let k = 0.66 * if s > 0.0 { u } else { 1.0 - u }; Vec3::new(s * beam(k) * 0.93, 0.42 + v * (gunwale(k) - 0.42), z(k)) }, |p, _| if p.y > 0.7 { PINK } else { CREAM });
        let rail: Vec<Vec3> = (0..=20).map(|i| { let k = i as f32 / 20.0 * 0.98; Vec3::new(s * beam(k), gunwale(k) + 0.02, z(k)) }).collect();
        g.tex(Tex::Plain).tube(&rail, 0.05, NAVY);
        // De noche se enciende.
        let strip: Vec<Vec3> = rail.iter().map(|p| *p + Vec3::new(s * 0.045, -0.10, 0.0)).collect();
        g.tex(Tex::Dusk).tube(&strip, 0.028, hex(0xffe2a6));
    }
    // Asientos, puesto de mando y parabrisas.
    g.tex(Tex::Leather).rounded_box(Vec3::new(0.0, 0.66, -2.35), Vec3::new(0.98, 0.20, 0.30), 0.12, CREAM);
    g.rounded_box(Vec3::new(0.0, 0.93, -2.62), Vec3::new(0.98, 0.20, 0.10), 0.09, PINK);
    g.rounded_box(HELM + Vec3::new(0.0, 0.26, -0.20), Vec3::new(0.27, 0.20, 0.24), 0.10, CREAM);
    g.rounded_box(HELM + Vec3::new(0.0, 0.72, -0.46), Vec3::new(0.27, 0.32, 0.07), 0.06, PINK);
    g.tex(Tex::Plain).rounded_box(HELM + Vec3::new(0.0, 0.42, 0.72), Vec3::new(0.40, 0.42, 0.20), 0.10, Color::WHITE);
    g.torus_oriented(HELM + Vec3::new(0.0, 0.86, 0.36), Quat::from_rotation_x(1.05), 0.24, 0.028, NAVY);
    g.rounded_box(Vec3::new(-0.52, 0.80, 1.45), Vec3::new(0.34, 0.40, 0.22), 0.10, Color::WHITE);
    let glass = |a: f32| { let k = 0.60 + 0.12 * a.sin(); Vec3::new(a.cos() * beam(k) * 0.90, gunwale(k) + 0.05, z(k) - 0.10) };
    for k in 0..16 {
        let (a, b) = (glass(k as f32 / 16.0 * PI), glass((k + 1) as f32 / 16.0 * PI));
        g.tex(Tex::Metal).capsule(a, b, 0.024, 0.024, STEEL);
        let up = Vec3::new(0.0, 0.42, -0.20);
        g.capsule(a + up, b + up, 0.020, 0.020, STEEL);
        if k % 4 == 0 { g.capsule(a, a + up, 0.018, 0.018, STEEL); }
    }
    // Torre: un arco en curva con su focos y el tope del cabo.
    let arch = |x: f32, dz: f32| { let k = x.abs(); Vec3::new(x * 1.08, 0.86 + 1.55 * (1.0 - k.powf(3.4)), -0.35 + dz * k - 0.20 * (1.0 - k)) };
    for dz in [-0.45, 0.65] {
        let pts: Vec<Vec3> = (0..=28).map(|i| arch(i as f32 / 14.0 - 1.0, dz)).collect();
        g.tex(Tex::Metal).tube(&pts, 0.045, NAVY);
    }
    g.tex(Tex::Metal).capsule(TOWER - Vec3::Y * 0.02, TOWER + Vec3::Y * 0.14, 0.05, 0.07, STEEL);
    for x in [-0.55, 0.55] {
        g.tex(Tex::Plain).ellipsoid(Vec3::new(x, 2.42, -0.32), Vec3::new(0.15, 0.13, 0.20), NAVY);
        g.tex(Tex::Dusk).ball(Vec3::new(x, 2.42, -0.46), 0.10, hex(0xfff2c0));
    }
    // Plataforma de baño y bandera.
    g.tex(Tex::WetWood).rounded_box(Vec3::new(0.0, 0.16, -3.32), Vec3::new(0.95, 0.05, 0.36), 0.04, hex(0xb98a5a));
    g.tex(Tex::Metal).capsule(Vec3::new(0.86, 0.85, -2.85), Vec3::new(0.92, 1.95, -3.05), 0.018, 0.014, STEEL);
    g.tex(Tex::Cloth).prism(&[Vec2::new(0.0, 0.0), Vec2::new(-0.62, -0.18), Vec2::new(0.0, -0.40)], 0.02, Transform::from_xyz(0.92, 1.92, -3.05).with_rotation(Quat::from_rotation_y(-PI / 2.0)), PINK);
    g
}

/// Rampa flotante: sube hacia +Z, con el centro en el agua.
fn kicker() -> Geo {
    let mut g = Geo::new();
    let (w, l) = (KICKER.x / 2.0, KICKER.z / 2.0);
    const N: usize = 14;
    let p = |k: usize| { let u = k as f32 / N as f32; Vec3::new(0.0, rise(u) - 0.02, -l + u * KICKER.z) };
    for k in 0..N {
        let (a, b) = (p(k), p(k + 1));
        let q = Quat::from_rotation_x(-(b.y - a.y).atan2(b.z - a.z));
        g.tex(Tex::Plain).block_q((a + b) / 2.0 - Vec3::Y * 0.05, q, Vec3::new(w, 0.05, a.distance(b) / 2.0 + 0.004), if k % 4 < 2 { PINK } else { Color::WHITE });
        for s in [-1.0, 1.0] {
            let y = (a.y + b.y) / 2.0;
            g.tex(Tex::Cloth).block(Vec3::new(s * (w - 0.04), y / 2.0 - 0.15, (a.z + b.z) / 2.0), Vec3::new(0.04, y / 2.0 + 0.10, (b.z - a.z) / 2.0), TEAL);
        }
    }
    g.tex(Tex::Lamp).block(Vec3::new(0.0, KICKER.y - 0.05, l), Vec3::new(w, 0.05, 0.05), hex(0xffe08a));
    g.tex(Tex::Cloth).block(Vec3::new(0.0, KICKER.y / 2.0 - 0.2, l - 0.05), Vec3::new(w, KICKER.y / 2.0 + 0.1, 0.04), darken(TEAL, 0.15));
    for s in [-1.0, 1.0] {
        g.tex(Tex::Plain).capsule(Vec3::new(s * (w + 0.1), 0.0, -l + 0.4), Vec3::new(s * (w + 0.1), 0.0, l), 0.24, 0.24, CREAM);
        g.tex(Tex::Metal).capsule(Vec3::new(s * (w + 0.1), 0.0, l), Vec3::new(s * (w + 0.1), KICKER.y + 1.3, l), 0.035, 0.03, CREAM);
        g.tex(Tex::Cloth).prism(&[Vec2::new(0.0, 0.0), Vec2::new(0.0, -0.45), Vec2::new(0.70, -0.22)], 0.02, Transform::from_xyz(s * (w + 0.1), KICKER.y + 1.28, l), if s > 0.0 { hex(0xffd23f) } else { PINK });
    }
    g
}

pub fn ramp(kit: &mut Kit, r: &Kicker) -> Entity {
    let mesh = kit.cached("rampa de tabla", kicker);
    let toy = kit.mats.toy.clone();
    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), Transform::from_translation(r.at).with_rotation(Quat::from_rotation_y(r.dir.x.atan2(r.dir.z))))).id()
}

// ------------------------------------------------------------------------------ La estela

/// Las dos olas que levanta la lancha: una cinta que se dobla con su recorrido. Guarda de cada
/// vértice los metros a la derecha y por detrás de la lancha.
#[derive(Component)]
pub struct Ridges(Vec<Vec2>);

const ACROSS: usize = 64;
const ALONG: usize = 46;
/// Media anchura y largo de la cinta.
const HALF: f32 = 7.0;
const LONG: f32 = 46.0;

/// Cómo es la ola a `back` metros de la lancha: su altura (1 donde va la tabla) y lo abierta.
fn grown(back: f32) -> (f32, f32) {
    let up = ((back - 2.0) / 10.0).clamp(0.0, 1.0);
    let down = 1.0 - ((back - 22.0) / (LONG - 24.0)).clamp(0.0, 1.0);
    // Donde va la tabla está exactamente donde dice la física.
    let spread = if back < 13.0 { 0.42 + 0.58 * (back / 13.0) } else { 1.0 + ((back - 21.0).max(0.0) * 0.016) };
    (up * (2.0 - up) * down, spread)
}

pub fn ridges(kit: &mut Kit) -> Entity {
    let mut g = Geo::new();
    // Se construye plana; la forma se la da `flow` en cada fotograma.
    g.tex(Tex::Plain).surface(ACROSS, ALONG, false, |u, v| Vec3::new((u * 2.0 - 1.0) * HALF, 0.0, -v * LONG), |p, _| {
        let k = wave(p.x) / super::ride::TALL;
        let lace = 0.10 * (p.z * 1.9 + p.x).sin() + 0.09 * (p.z * 4.3 - p.x * 2.0).sin() + 0.05 * (p.z * 9.1).sin();
        let foam = ((k + lace - 0.74) / 0.14).clamp(0.0, 1.0);
        // Entre las dos crestas, el agua que ha batido la hélice.
        let churn = ((1.0 - (p.x / 1.3).powi(2)).max(0.0) * (0.75 + 2.0 * lace) * (1.0 + p.z / 30.0).max(0.0)).clamp(0.0, 1.0);
        mix(mix(hex(0x33699c), hex(0x48b2c6), k.clamp(0.0, 1.0)), hex(0xf4fdff), foam.max(churn))
    });
    let spots = g.points().iter().map(|p| Vec2::new(p.x, -p.z)).collect();
    let mut mesh = g.build();
    // `flow` la retoca: tiene que quedarse también en este lado.
    mesh.asset_usage = RenderAssetUsages::default();
    let mesh = kit.meshes.add(mesh);
    let toy = kit.mats.toy.clone();
    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), Transform::IDENTITY, Ridges(spots), NoFrustumCulling, NotShadowCaster)).id()
}

/// Dobla la cinta por donde ha pasado la lancha.
pub fn flow(ridges: &Query<(&Ridges, &Mesh3d)>, meshes: &mut Assets<Mesh>, tow: &Tow, ground: &Ground, t: f32) {
    let len = tow.curve.length();
    for (r, mesh) in ridges {
        let Some(m) = meshes.get_mut(&mesh.0) else { continue };
        // El eje y la marcha de cada fila, una sola vez.
        let rows: Vec<_> = (0..=ALONG).map(|j| { let back = j as f32 / ALONG as f32 * LONG + 2.6; (tow.curve.at((tow.s - back).rem_euclid(len)), grown(back)) }).collect();
        let (mut pos, mut normals) = (Vec::with_capacity(r.0.len()), Vec::with_capacity(r.0.len()));
        for p in &r.0 {
            let (spot, (tall, open)) = &rows[((p.y / LONG * ALONG as f32).round() as usize).min(ALONG)];
            let at = spot.beside(p.x * open);
            let h = |x: f32| wave(x) * tall;
            let edge = ((HALF - p.x.abs()) / 1.2).clamp(0.0, 1.0);
            pos.push([at.x, ground.swell(at.x, at.z, t) + h(p.x) - 0.16 * (1.0 - edge) + 0.015 - 0.2 * (1.0 - (tall * 6.0).min(1.0)), at.z]);
            let slope = (h(p.x + 0.1) - h(p.x - 0.1)) / 0.2;
            normals.push((Vec3::Y - spot.right() * slope).normalize_or(Vec3::Y).to_array());
        }
        if let Some(VertexAttributeValues::Float32x3(old)) = m.attribute_mut(Mesh::ATTRIBUTE_POSITION) { *old = pos }
        if let Some(VertexAttributeValues::Float32x3(old)) = m.attribute_mut(Mesh::ATTRIBUTE_NORMAL) { *old = normals }
    }
}

/// Catamarán con gradas, toldo y banderas; el público mira hacia +Z.
fn deck() -> Geo {
    let mut g = Geo::new();
    for x in [-3.4f32, 3.4] {
        // Los dos cascos, afilados por las dos puntas.
        g.tex(Tex::Plain).surface(24, 14, true, |u, v| {
            let (a, z) = (u * TAU, v * 2.0 - 1.0);
            let r = (1.0 - z.powi(4)).max(0.0).sqrt();
            Vec3::new(x + a.sin() * 0.62 * r, 0.10 - a.cos() * 0.48 * r + 0.25 * z.powi(4), z * 4.6)
        }, |p, _| if p.y > 0.22 { PINK } else { Color::WHITE });
    }
    for k in 0..9 {
        g.tex(Tex::Wood).slat(Vec3::new((k as f32 - 4.0) * 1.06, 0.62, -0.2), Vec3::new(0.50, 0.06, 3.3), if k % 2 == 0 { hex(0xd2a878) } else { hex(0xc3966a) });
    }
    for s in [-1.0f32, 1.0] {
        for (z, h) in [(-3.2, 4.4), (2.9, 3.7)] {
            g.tex(Tex::Metal).capsule(Vec3::new(s * 4.6, 0.6, z), Vec3::new(s * 4.6, h, z), 0.06, 0.05, CREAM);
        }
        g.tex(Tex::Dusk).ball(Vec3::new(s * 4.6, 3.85, 2.9), 0.15, hex(0xffd98a));
    }
    let sail = |u: f32, v: f32| Vec3::new((u - 0.5) * 9.4, 4.45 - 0.75 * v - 0.30 * (v * PI).sin() + 0.25 * (u * PI).sin(), -3.3 + v * 6.3);
    g.tex(Tex::Stripes).surface(24, 8, false, sail, |_, _| hex(0xffe3ee));
    g.surface(24, 8, false, |u, v| sail(1.0 - u, v) - Vec3::Y * 0.04, |_, _| hex(0xe9cdd8));
    bunting(&mut g, Vec3::new(-4.6, 3.6, 2.95), Vec3::new(4.6, 3.6, 2.95), 0.4);
    g
}

/// Lo que se queda siempre en la bahía: el público flotante.
pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    // Cada uno mira al trozo de vuelta que tiene más cerca.
    let turns = [Vec3::new(0.0, 0.0, -50.0), Vec3::new(0.0, 0.0, -108.0), Vec3::new(-75.0, 0.0, -197.0)];
    for ((x, z), to) in super::tow::DECKS.into_iter().zip(turns) {
        let d = to - Vec3::new(x, 0.0, z);
        let at = Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(d.x.atan2(d.z)));
        let mesh = kit.cached("catamarán", deck);
        let toy = kit.mats.toy.clone();
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), at)).id());
        kids.push(crate::play::crowd::stand(kit, at * Transform::from_xyz(0.0, 0.68, 1.4), 8.0, 3));
    }
}

/// Lancha con quien la lleva y quien anima desde popa.
pub fn crew(kit: &mut Kit, at: Transform) -> Entity {
    let mesh = kit.cached("lancha", boat);
    let toy = kit.mats.toy.clone();
    let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), at)).id();
    let skipper = kit.avatar_playing(&crate::booth::cast(5), Transform::from_translation(HELM), Anim::WaterScooter, 0.0);
    let fan = kit.avatar_playing(&crate::booth::cast(8), Transform::from_translation(SPOTTER).with_rotation(Quat::from_rotation_y(PI)), Anim::Watch, 0.7);
    let look = gear::Look::plain(TEAL);
    gear::suit_up(kit, skipper, Sport::Wakeboard, look);
    gear::suit_up(kit, fan, Sport::Wakeboard, look);
    kit.adopt(e, &[skipper, fan]);
    e
}

/// Quien va en la tabla, equipado, y su asidero. De noche, el canto de la tabla lleva luz.
pub fn equip(kit: &mut Kit, avatar: Entity, look: gear::Look, night: bool) -> Entity {
    gear::suit_up(kit, avatar, Sport::Wakeboard, look);
    let board = gear::wear(kit, avatar, gear::Piece::Wakeboard, look);
    if night { gear::night_lights(kit, board, gear::Piece::Wakeboard, look.color); }
    gear::hold(kit, avatar, gear::RIGHT, gear::Piece::TowHandle, look)
}

pub fn poster(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    kids.push(water(kit, 0.0, Vec2::new(70.0, 70.0), 0.8));
    // En pleno agarre, por encima de la ola, con la lancha al fondo.
    let look = gear::Look::plain(PINK);
    let at = Transform::from_xyz(-0.35, 1.15, 0.0).with_rotation(Quat::from_rotation_y(-0.35) * Quat::from_rotation_x(-0.30));
    let e = kit.avatar_playing(&crate::booth::cast(4), at, Anim::Board, 0.4);
    gear::suit_up(kit, e, Sport::Wakeboard, look);
    gear::wear(kit, e, gear::Piece::Wakeboard, look);
    gear::hold(kit, e, gear::LEFT, gear::Piece::TowHandle, look);
    kit.commands.queue(move |world: &mut World| {
        if let Some(mut a) = world.get_mut::<crate::avatar::AvatarAnim>(e) {
            a.scrub(crate::avatar::Action::Trick(0), 0.47);
            a.look = Some(Target::World(Vec3::new(1.5, 1.6, 6.0)));
        }
    });
    let hull = kit.toy(boat(), put(5.4, 0.0, -7.2, 1.95, 1.0));
    kids.extend([e, hull]);
    let mut g = Geo::new();
    // El cabo, de la mano a la torre, con algo de comba.
    let rope = |t: f32| Vec3::new(0.32, 2.17, 0.2).lerp(Vec3::new(4.89, 2.35, -7.0), t) - Vec3::Y * 1.6 * t * (1.0 - t);
    for k in 0..24 {
        g.tex(Tex::Plain).capsule(rope(k as f32 / 24.0), rope((k + 1) as f32 / 24.0), 0.022, 0.022, hex(0xffe08a));
    }
    g.tex(Tex::Plain).surface(80, 30, false, |u, v| {
        let (x, z) = ((u * 2.0 - 1.0) * 9.0, 1.6 - v * 3.2);
        Vec3::new(x, 0.62 * (-((z + 0.1) / 0.75).powi(2)).exp() * (1.0 - (x / 9.0).powi(4)) - 0.08, z - 0.4)
    }, |p, _| {
        let k = (p.y + 0.05) / 0.62 + 0.10 * (p.x * 3.1).sin() + 0.06 * (p.x * 7.3).sin();
        mix(mix(hex(0x33699c), hex(0x48b2c6), k.clamp(0.0, 1.0)), hex(0xf4fdff), ((k - 0.80) / 0.12).clamp(0.0, 1.0))
    });
    let mut spray = vec![];
    for k in 0..340 {
        // Abanico de gotas que deja la tabla al despegar.
        let (t, way) = (dice(k), [Vec3::new(-1.6, 1.5, 0.4), Vec3::new(-2.6, 0.8, 0.0), Vec3::new(-0.7, 0.9, 0.7)][k % 3]);
        let p = Vec3::new(-0.7, 0.45, -0.1) + way * t * 1.15 - Vec3::Y * 0.8 * t * t + (Vec3::new(dice(k + 291), dice(k + 582), dice(k + 873)) - 0.5) * 1.2 * t;
        if p.y > 0.1 { spray.push((p, 0.012 + 0.042 * dice(k + 142).powi(2) * (1.0 - 0.6 * t))) }
    }
    kids.push(crate::play::wake::still(kit, &spray));
    hills(&mut g, Tex::Grass, -0.4, -46.0, hex(0x6fbf73));
    kids.push(kit.toy(g, Transform::IDENTITY));
    for (k, (x, y)) in [(-12.0f32, 9.0f32), (2.0, 11.0), (15.0, 8.0)].into_iter().enumerate() {
        kids.push(kit.toy(props::cloud(k), put(x, y, -38.0, 0.0, 1.9)));
    }
    (Vec3::new(0.7, 1.0, 5.4), Vec3::new(0.35, 1.75, 0.0), 0.66, hex(0x86d6f2))
}
