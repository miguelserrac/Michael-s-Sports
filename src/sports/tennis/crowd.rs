//! Público que sigue la bola con la cabeza, se inclina cuando el punto aprieta y salta con los
//! golpazos. Todos comparten unas pocas mallas: cien personas cuestan como una.

use std::f32::consts::TAU;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::avatar::spec::SKINS;
use crate::decor::{COAL, dice};
use crate::geo::*;
use crate::kit::Kit;
use crate::play::crowd::{self, Mood};
use crate::textures::Tex;

/// Adónde miran todos.
#[derive(Resource, Default)]
pub struct Gaze(pub Vec3);

/// Alguien sentado; de pie de un salto cuando toca.
#[derive(Component)]
pub struct Fan {
    home: Vec3,
    k: usize,
    up: bool,
}

/// Su cabeza, y hacia dónde mira el cuerpo.
#[derive(Component)]
pub struct Face {
    yaw: f32,
    now: f32,
    quick: f32,
}

const SHIRTS: [Color; 8] = [hex(0xe8745a), hex(0x2fa7a0), hex(0xf4c04e), hex(0x4f7fd8), hex(0xf3efe6), hex(0x8f6bc7), hex(0x58b368), hex(0xe58fb0)];

/// Cuerpo sentado de cara a +Z, con las manos en las rodillas o los brazos en alto.
fn body(k: usize, up: bool) -> Geo {
    let (shirt, skin) = (SHIRTS[k % 8], hex(SKINS[(k * 5 + 2) % SKINS.len()]));
    let pants = [hex(0x3d4a63), hex(0xe9dcc4), hex(0x6b7f8f), hex(0x2f4858)][k % 4];
    let mut g = Geo::new();
    g.tex(Tex::Cloth).ellipsoid_res(Vec3::new(0.0, 0.34, 0.0), Vec3::new(0.21, 0.36, 0.15), shirt, 12, 8);
    for s in [-1.0f32, 1.0] {
        g.tex(Tex::Linen).capsule(Vec3::new(s * 0.10, 0.05, 0.02), Vec3::new(s * 0.12, 0.07, 0.40), 0.085, 0.07, pants);
        g.capsule(Vec3::new(s * 0.12, 0.05, 0.40), Vec3::new(s * 0.12, -0.36, 0.36), 0.065, 0.05, pants);
        g.tex(Tex::Leather).ellipsoid_res(Vec3::new(s * 0.12, -0.40, 0.42), Vec3::new(0.06, 0.05, 0.12), hex(0xf1ede2), 8, 6);
        let shoulder = Vec3::new(s * 0.20, 0.55, 0.0);
        let (elbow, hand) = if up { (Vec3::new(s * 0.34, 0.74, 0.05), Vec3::new(s * 0.25, 1.08, 0.08)) } else { (Vec3::new(s * 0.30, 0.32, 0.06), Vec3::new(s * 0.13, 0.16, 0.30)) };
        g.tex(Tex::Cloth).capsule(shoulder, shoulder.lerp(elbow, 0.7), 0.075, 0.06, shirt);
        g.tex(Tex::Skin).capsule(shoulder.lerp(elbow, 0.6), elbow, 0.048, 0.045, skin).capsule(elbow, hand, 0.045, 0.04, skin).ellipsoid_res(hand, Vec3::splat(0.055), skin, 8, 6);
    }
    g.tex(Tex::Skin).capsule(Vec3::Y * 0.62, Vec3::Y * 0.76, 0.06, 0.055, skin);
    g
}

/// Cabeza con el cuello en el origen, de cara a +Z.
fn head(k: usize) -> Geo {
    let skin = hex(SKINS[(k * 5 + 2) % SKINS.len()]);
    let hair = [hex(0x3a2a22), hex(0x7a4a2a), hex(0xe0b050), hex(0xb04a2a), hex(0x6f6a68)][k % 5];
    let mut g = Geo::new();
    g.tex(Tex::Skin).ellipsoid_res(Vec3::Y * 0.14, Vec3::new(0.125, 0.16, 0.135), skin, 14, 10);
    g.tex(Tex::Hair).ellipsoid_res(Vec3::new(0.0, 0.19, -0.025), Vec3::new(0.138, 0.135, 0.138), hair, 14, 8);
    if k % 3 == 1 {
        // Melena.
        g.ellipsoid_res(Vec3::new(0.0, 0.07, -0.07), Vec3::new(0.13, 0.19, 0.09), hair, 12, 8);
    }
    for s in [-1.0f32, 1.0] {
        g.tex(Tex::Plain).ellipsoid_res(Vec3::new(s * 0.047, 0.145, 0.124), Vec3::new(0.015, 0.021, 0.012), COAL, 6, 4);
    }
    g.ellipsoid_res(Vec3::new(0.0, 0.075, 0.120), Vec3::new(0.036, 0.013, 0.012), hex(0x9a4a48), 6, 4);
    if k.is_multiple_of(4) {
        // Gorra con visera, que aquí pega el sol.
        let c = SHIRTS[(k + 3) % 8];
        g.tex(Tex::Cloth).ellipsoid_res(Vec3::new(0.0, 0.215, -0.01), Vec3::new(0.146, 0.115, 0.150), c, 14, 7);
        g.ellipsoid_res(Vec3::new(0.0, 0.205, 0.15), Vec3::new(0.11, 0.014, 0.10), c, 10, 5);
    } else if k % 8 == 3 {
        // Sombrero de paja.
        g.tex(Tex::Thatch).lathe(Vec3::Y * 0.2, &[(0.0, 0.14), (0.10, 0.13), (0.135, 0.03), (0.26, 0.0), (0.26, -0.012), (0.0, -0.012)], 18, hex(0xe9c98a));
    }
    g
}

/// Sienta a alguien en `at` (el asiento), mirando hacia `yaw`.
pub fn sit(kit: &mut Kit, at: Vec3, yaw: f32, k: usize) -> Entity {
    let (kind, top) = ((dice(k * 3 + 1) * 8.0) as usize % 8, (dice(k * 3 + 2) * 15.0) as usize);
    let toy = kit.mats.toy.clone();
    let (b, h) = (kit.cached_kind("público", kind, || body(kind, false)), kit.cached_kind("cabeza de público", top % 5 * 8 + kind, || head(top % 5 * 8 + kind)));
    let size = 0.94 + 0.14 * dice(k + 31);
    let face = kit.commands.spawn((Mesh3d(h), MeshMaterial3d(toy.clone()), Transform::from_xyz(0.0, 0.72, 0.01), Face { yaw, now: 0.0, quick: 4.0 + 5.0 * dice(k + 60) }, NotShadowCaster)).id();
    let turned = yaw + (dice(k + 8) - 0.5) * 0.3;
    let e = kit.commands.spawn((Mesh3d(b), MeshMaterial3d(toy), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turned)).with_scale(Vec3::splat(size)), Visibility::default(), Fan { home: at, k, up: false })).id();
    kit.commands.entity(e).insert(Kind(kind)).add_child(face);
    crowd::cast_simply(kit, e, Transform::from_scale(Vec3::new(1.1, 1.14, 1.1)));
    e
}

#[derive(Component)]
pub struct Kind(usize);

/// Cabezas a la bola y saltos de alegría.
pub fn follow(time: Res<Time>, mut kit: Kit, gaze: Res<Gaze>, mood: Res<Mood>, mut fans: Query<(&mut Fan, &Kind, &mut Transform, &mut Mesh3d, &Children)>, mut faces: Query<(&mut Face, &mut Transform), Without<Fan>>) {
    let (dt, t) = (time.delta_secs(), time.elapsed_secs());
    for (mut f, kind, mut at, mut mesh, kids) in &mut fans {
        // Unos se emocionan antes que otros.
        let joy = ((mood.0 - 0.25 - 0.45 * dice(f.k + 17)) * 3.0).clamp(0.0, 1.0);
        let up = joy > 0.0;
        if up != f.up {
            f.up = up;
            mesh.0 = kit.cached_kind(if up { "público en pie" } else { "público" }, kind.0, || body(kind.0, up));
        }
        let hop = if up { (t * (6.5 + 2.0 * dice(f.k + 4)) + f.k as f32).sin().max(0.0) * 0.20 * joy + 0.12 * joy } else { 0.0 };
        if (at.translation.y - f.home.y - hop).abs() > 1e-3 {
            at.translation.y = f.home.y + hop;
        }
        for e in kids.iter() {
            let Ok((mut face, mut turn)) = faces.get_mut(e) else { continue };
            let to = gaze.0 - at.translation;
            let want = (to.x.atan2(to.z) - face.yaw + TAU * 1.5).rem_euclid(TAU) - TAU * 0.5;
            let want = want.clamp(-1.25, 1.25);
            let next = face.now + (want - face.now) * (1.0 - (-face.quick * dt).exp());
            if (next - face.now).abs() > 2e-3 {
                face.now = next;
                let pitch = ((at.translation.y + 0.8 - gaze.0.y) / to.xz().length().max(2.0)).clamp(-0.5, 0.6) * 0.7;
                turn.rotation = Quat::from_rotation_y(next) * Quat::from_rotation_x(pitch);
            }
        }
    }
}
