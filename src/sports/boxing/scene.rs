//! El ring del polideportivo, al aire libre: lona, cuerdas, esquinas, gradas y focos. También las
//! señales que dicen por dónde viene un golpe.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::bout::{Blow, Kind};
use crate::avatar::{Action, Anim, AvatarAnim, AvatarSpec};
use crate::booth::View;
use crate::decor::*;
use crate::gear;
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::Side;
use crate::play::{crowd, fx};
use crate::sports::table_tennis::scene::stranger;
use crate::state::*;
use crate::textures::Tex;

/// Altura de la lona y media anchura entre cuerdas.
pub const FLOOR: f32 = 0.95;
pub const HALF: f32 = 2.75;
const APRON: f32 = 3.45;
const ROSE: Color = hex(0xd8365a);
const CREAM: Color = hex(0xfbf3e4);
const NAVY: Color = hex(0x24405e);
const TEAL: Color = hex(0x1fb3ab);
const IRON: Color = hex(0x44525c);

/// Rincón de cada uno: el 0, rosa y a este lado; el 1, azul y al otro.
pub fn corner(i: usize) -> Vec3 {
    let s = if i == 0 { 1.0 } else { -1.0 };
    Vec3::new(-s * 2.05, FLOOR, s * 2.05)
}

pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let mut g = Geo::new();
    // Solera, tarima y faldón con ondas.
    g.tex(Tex::Paving).lathe(Vec3::ZERO, &[(9.6, -0.1), (9.6, 0.05), (9.4, 0.07), (0.0, 0.07)], 64, hex(0xf0dfc2));
    g.tex(Tex::Plain).lathe(Vec3::Y * 0.074, &[(8.9, 0.0), (8.75, 0.0)], 64, TEAL);
    g.tex(Tex::Wood).stone(Vec3::Y * (FLOOR - 0.06), Quat::IDENTITY, Vec3::new(APRON, 0.05, APRON), 0.03, hex(0x9a6a42));
    for k in 0..4 {
        let q = Quat::from_rotation_y(k as f32 * FRAC_PI_2);
        g.tex(Tex::Cloth).surface(60, 4, false, |u, v| {
            let x = (u * 2.0 - 1.0) * (APRON - 0.02);
            q * Vec3::new(x, 0.08 + v * (FLOOR - 0.12), APRON - 0.02 + 0.035 * (x * 9.0).sin() * (1.0 - v))
        }, |p, _| if p.y > 0.08 + 0.80 * (FLOOR - 0.12) { CREAM } else if ((q.inverse() * p).x * 1.45).rem_euclid(2.0) < 1.0 { ROSE } else { darken(ROSE, 0.10) });
    }
    // Lona con su dibujo: un sol con olas, y los rincones de cada color.
    g.tex(Tex::Canvas).stone(Vec3::Y * (FLOOR - 0.02), Quat::IDENTITY, Vec3::new(APRON - 0.02, 0.02, APRON - 0.02), 0.015, CREAM);
    let up = FLOOR + 0.003;
    g.tex(Tex::Canvas).lathe(Vec3::Y * up, &[(1.10, 0.0), (1.02, 0.0)], 48, TEAL);
    g.lathe(Vec3::Y * up, &[(0.42, 0.0), (0.0, 0.0)], 32, hex(0xffc857));
    for k in 0..12 {
        let q = Quat::from_rotation_y(k as f32 / 12.0 * TAU);
        g.block_q(q * Vec3::new(0.0, up, 0.70), q, Vec3::new(0.045, 0.002, 0.15), hex(0xffc857));
    }
    for (i, c) in [ROSE, hex(0x2f7fd0)].into_iter().enumerate() {
        let s = corner(i).with_y(0.0).signum();
        let p = |x: f32, z: f32| Vec3::new(s.x * x, up, s.z * z);
        let rim = [p(HALF, HALF - 1.25), p(HALF - 1.25, HALF)];
        g.fan(p(HALF, HALF), &if i == 0 { [rim[0], rim[1]] } else { [rim[0], rim[1]] }, |_| Vec3::Y, c).fan(p(HALF, HALF), &[rim[1], rim[0]], |_| Vec3::Y, c);
    }
    // Postes, cuerdas y protectores.
    for (k, (x, z)) in [(-1.0f32, 1.0f32), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)].into_iter().enumerate() {
        let p = Vec3::new(x * (HALF + 0.22), FLOOR, z * (HALF + 0.22));
        let c = [ROSE, CREAM, hex(0x2f7fd0), CREAM][k];
        g.tex(Tex::Metal).capsule(p, p + Vec3::Y * 1.38, 0.055, 0.055, IRON).ball(p + Vec3::Y * 1.44, 0.075, hex(0xf4b63f));
        let q = Quat::from_rotation_y((-x).atan2(-z));
        g.tex(Tex::Leather).stone(p + q * Vec3::new(0.0, 0.80, 0.16), q, Vec3::new(0.13, 0.52, 0.075), 0.06, c);
    }
    for k in 0..4 {
        let q = Quat::from_rotation_y(k as f32 * FRAC_PI_2);
        for (j, y) in [0.42f32, 0.80, 1.18].into_iter().enumerate() {
            let c = [CREAM, ROSE, CREAM][j];
            let at = |t: f32| q * Vec3::new((t * 2.0 - 1.0) * (HALF + 0.17), FLOOR + y - 0.05 * (1.0 - (t * 2.0 - 1.0).powi(2)), HALF + 0.17);
            for s in 0..8 {
                g.tex(Tex::Plain).capsule(at(s as f32 / 8.0), at((s + 1) as f32 / 8.0), 0.026, 0.026, c);
            }
        }
        for t in [0.33, 0.67] {
            g.tex(Tex::Cloth).block_q(q * Vec3::new((t * 2.0 - 1.0) * HALF, FLOOR + 0.76, HALF + 0.17), q, Vec3::new(0.022, 0.37, 0.012), NAVY);
        }
    }
    // Escalerillas y banquetas en los dos rincones.
    for i in 0..2 {
        let c = corner(i).with_y(0.0).signum();
        let q = Quat::from_rotation_y(c.x.atan2(c.z));
        for k in 0..3 {
            let up = 0.08 + 0.29 * (k as f32 + 1.0);
            g.tex(Tex::Wood).block_q(q * Vec3::new(0.0, up / 2.0 + 0.04, 5.75 - 0.27 * k as f32), q, Vec3::new(0.48, up / 2.0, 0.135), hex(0xb98052));
        }
    }
    // Mesa del jurado con su campana.
    g.tex(Tex::Wood).block(Vec3::new(5.0, 0.80, 0.0), Vec3::new(0.38, 0.03, 1.25), hex(0xc98f55));
    for z in [-1.1f32, 1.1] { g.block(Vec3::new(5.0, 0.43, z), Vec3::new(0.32, 0.37, 0.03), hex(0xa9744a)); }
    g.tex(Tex::Cloth).block(Vec3::new(4.62, 0.55, 0.0), Vec3::new(0.015, 0.26, 1.2), TEAL);
    g.tex(Tex::Metal).ellipsoid_res(Vec3::new(4.95, 0.90, -0.55), Vec3::new(0.14, 0.12, 0.14), hex(0xf0bd4a), 20, 12).capsule(Vec3::new(4.95, 0.98, -0.55), Vec3::new(4.95, 1.06, -0.55), 0.02, 0.02, IRON);
    kids.push(kit.toy(g, Transform::IDENTITY));
    // Cuatro torres con focos y banderines entre ellas.
    let mut g = Geo::new();
    let tower = |k: usize| { let a = FRAC_PI_2 * k as f32 + PI / 4.0; Vec3::new(a.sin() * 8.1, 0.0, a.cos() * 8.1) };
    for k in 0..4 {
        let p = tower(k);
        let q = Quat::from_rotation_y((-p.x).atan2(-p.z));
        g.tex(Tex::Metal).stone(p + Vec3::Y * 0.2, q, Vec3::new(0.30, 0.2, 0.30), 0.05, CREAM);
        for (x, z) in [(-0.16f32, -0.16f32), (0.16, -0.16), (0.16, 0.16), (-0.16, 0.16)] {
            g.capsule(p + q * Vec3::new(x, 0.3, z), p + q * Vec3::new(x, 5.6, z), 0.028, 0.028, CREAM);
        }
        for j in 0..9 {
            let y = 0.45 + j as f32 * 0.6;
            let s = if j % 2 == 0 { 1.0 } else { -1.0 };
            g.capsule(p + q * Vec3::new(-0.16 * s, y, 0.16), p + q * Vec3::new(0.16 * s, y + 0.6, 0.16), 0.016, 0.016, CREAM).capsule(p + q * Vec3::new(0.16, y, -0.16 * s), p + q * Vec3::new(0.16, y + 0.6, 0.16 * s), 0.016, 0.016, CREAM);
        }
        let tilt = q * Quat::from_rotation_x(0.55);
        for x in [-0.42f32, 0.42] {
            let c = p + q * Vec3::new(x, 5.75, 0.12);
            g.tex(Tex::Metal).stone(c, tilt, Vec3::new(0.34, 0.26, 0.10), 0.05, IRON).tex(Tex::Lamp).block_q(c + tilt * Vec3::Z * 0.10, tilt, Vec3::new(0.28, 0.20, 0.012), hex(0xfff3d6));
        }
        bunting(&mut g, p + Vec3::Y * 5.4, tower((k + 1) % 4) + Vec3::Y * 5.4, 0.9);
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
}

/// Gradas a los lados, jurado y curiosos.
pub fn people(kit: &mut Kit, session: &Session, kids: &mut Vec<Entity>) {
    kids.push(crowd::stand(kit, put(-6.6, 0.07, 0.0, FRAC_PI_2, 1.0), 7.5, 3));
    kids.push(crowd::stand(kit, put(7.3, 0.07, 0.0, -FRAC_PI_2, 1.0), 7.5, 2));
    for (x, yaw) in [(-3.4f32, 0.35f32), (3.4, -0.35)] {
        kids.push(crowd::stand(kit, put(x, 0.07, -7.3, yaw, 1.0), 3.6, 2));
    }
    for (k, z) in [-0.6f32, 0.6].into_iter().enumerate() {
        let who = stranger(session, "jurado", 6 + k * 5);
        kids.push(kit.avatar_playing(&who, put(5.55, 0.07, z, -FRAC_PI_2, 1.0), Anim::Watch, k as f32));
    }
}

pub fn lights(kit: &mut Kit, day: Daytime, kids: &mut Vec<Entity>) {
    let power = match day {
        Daytime::Day => return,
        Daytime::Sunset => 350_000.0,
        Daytime::Night => 1_300_000.0,
    };
    for (x, z) in [(1.0f32, 1.0f32), (-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0)] {
        kids.push(fx::lamp(kit, Vec3::new(x * 3.4, FLOOR + 5.2, z * 3.4), hex(0xfff0d8), power, 15.0));
    }
}

/// Quien arbitra: camisa blanca y pajarita.
pub fn judge() -> AvatarSpec {
    AvatarSpec { outfit: 9, hat: 0, cut: 1, detail: 0, ..AvatarSpec::guest("arbitro", "Don Ramón", 8) }
}

/// Un boxeador con guantes grandes y casco.
pub fn dress(kit: &mut Kit, e: Entity, look: gear::Look) {
    // Sin casco: así se ven las caras. Los guantes ya son enormes.
    gear::wear(kit, e, gear::Piece::BoxingGlove, look);
}

// ---------------------------------------------------------------- Señales

/// Aviso de un golpe contra este jugador: hacia dónde quitarse, o que viene al cuerpo.
#[derive(Component)]
pub struct Warning(pub usize, pub Sign);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sign {
    /// Flecha hacia el lado bueno.
    Slip,
    /// Aro sobre lo que van a golpear.
    Mark,
}

pub fn warnings(kit: &mut Kit, who: usize, kids: &mut Vec<Entity>) {
    let hidden = Transform::from_scale(Vec3::splat(1e-3));
    let bright = |c: u32| Color::LinearRgba(hex(c).to_linear() * 2.0);
    let mut glow = |name: &'static str, c: Color| kit.material(name, c, |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, depth_bias: 80.0, cull_mode: None, ..default() });
    let (green, amber) = (glow("flecha de esquiva", bright(0x3fe0c8)), glow("aro de golpe", bright(0xffb020)));
    let mesh = kit.cached("flecha de esquiva", crate::sports::fencing::scene::arrow);
    kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(green), hidden, Warning(who, Sign::Slip), NotShadowCaster)).id());
    let mesh = kit.cached("aro de golpe", || {
        let mut g = Geo::new();
        g.tex(Tex::Plain).torus_oriented(Vec3::ZERO, Quat::from_rotation_x(FRAC_PI_2), 1.0, 0.13, Color::WHITE).torus_oriented(Vec3::ZERO, Quat::from_rotation_x(FRAC_PI_2), 0.42, 0.13, Color::WHITE);
        g
    });
    kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(amber), hidden, Warning(who, Sign::Mark), NotShadowCaster)).id());
}

/// El movimiento de cada golpe.
pub fn action(b: Blow) -> Action {
    match b.kind {
        Kind::Jab => Action::Jab(b.hand),
        Kind::Hook | Kind::Body => Action::Hook(b.hand),
        Kind::Upper => Action::Uppercut(b.hand),
    }
}

/// Altura a la que llega, desde los pies de quien lo recibe.
pub fn aim(kind: Kind) -> f32 {
    match kind {
        Kind::Jab => 1.50,
        Kind::Hook => 1.52,
        Kind::Upper => 1.42,
        Kind::Body => 1.10,
    }
}

// ---------------------------------------------------------------- Foto

pub fn poster(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    venue(kit, kids);
    let glow = kit.mats.glow.clone();
    let mut g = Geo::new();
    g.tex(Tex::Plain).block(Vec3::new(0.0, 0.0, -40.0), Vec3::new(80.0, 2.4, 0.2), hex(0x3fb6cf));
    kids.push(kit.geo(g, &glow, Transform::IDENTITY));
    for (i, (x, action, k)) in [(-0.52f32, Action::Hook(Side::Right), 0.54f32), (0.50, Action::Hurt(Side::Left), 0.30)].into_iter().enumerate() {
        let yaw = if i == 0 { FRAC_PI_2 - 0.15 } else { -FRAC_PI_2 + 0.10 };
        let e = kit.avatar_playing(&crate::booth::cast([2, 6][i]), put(x, FLOOR, 0.6, yaw, 1.0), Anim::BoxGuard, 0.4);
        dress(kit, e, gear::Look::plain([ROSE, hex(0x2f7fd0)][i]));
        kit.commands.queue(move |world: &mut World| {
            if let Some(mut a) = world.get_mut::<AvatarAnim>(e) { a.scrub(action, k) }
        });
        kids.push(e);
    }
    (Vec3::new(0.25, FLOOR + 1.45, 4.6), Vec3::new(0.0, FLOOR + 1.12, 0.0), 0.48, hex(0xa9dff2))
}
