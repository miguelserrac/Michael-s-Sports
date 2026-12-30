//! Maqueta para la foto de la tarjeta: el palo arriba, la bandera al fondo y el volcán detrás.

use bevy::prelude::*;

use crate::avatar::stances::golf_ball;
use crate::avatar::{Action, Anim, AvatarAnim, AvatarSpec};
use crate::booth::View;
use crate::gear;
use crate::geo::*;
use crate::kit::Kit;
use crate::textures::Tex;
use crate::{decor, props};

/// Prado con lomas, mar y volcán; lo comparten los dos golfes.
pub fn meadow(g: &mut Geo) {
    g.tex(Tex::Grass).disc(Vec3::NEG_Y * 0.05, 24.0, hex(0x86cb55));
    // Loma del fondo, con el green encima.
    g.tex(Tex::Grass).ellipsoid(Vec3::new(3.0, -0.7, -7.4), Vec3::new(8.6, 1.75, 5.0), hex(0x7cc44c));
    g.tex(Tex::Grass).ellipsoid(Vec3::new(2.5, -0.52, -6.6), Vec3::new(4.6, 1.72, 3.2), hex(0xb6e488));
    g.tex(Tex::Plain).disc(Vec3::new(0.0, -1.2, -40.0), 34.0, hex(0x3fbfd6));
    decor::hills(g, Tex::Grass, -3.6, -26.0, hex(0xa9cf9a));
    g.tex(Tex::Plain).lathe(Vec3::new(-6.0, -1.0, -46.0), &[(17.0, 0.0), (10.0, 3.0), (5.6, 6.4), (3.0, 9.4), (1.8, 11.0), (1.4, 11.1), (0.9, 10.5)], 40, hex(0xdf9d88));
    g.append(&props::palm(0.35), Transform::from_xyz(-4.3, -0.05, -4.4).with_scale(Vec3::splat(0.95)));
    for (k, (x, z, s)) in [(6.2f32, -6.4f32, 1.7f32), (-6.8, -7.5, 1.9), (-2.4, -10.5, 1.6), (8.6, -9.0, 2.0)].into_iter().enumerate() {
        g.append(&props::tree([hex(0x4fae46), hex(0x74bf4a)][k % 2], k as f32 * 1.7), Transform::from_xyz(x, if z < -9.0 { 0.3 } else { 0.4 }, z).with_scale(Vec3::splat(s)));
    }
    for (k, (x, y)) in [(-11.0f32, 8.6f32), (11.5, 9.4), (4.0, 11.0)].into_iter().enumerate() {
        g.append(&props::cloud(k), Transform::from_xyz(x, y, -38.0).with_scale(Vec3::splat(1.5)));
    }
    for (k, (x, z)) in [(-4.4f32, 0.4f32), (-3.6, -1.6), (4.3, 0.6), (3.3, 1.8), (-2.7, 2.2)].into_iter().enumerate() {
        let at = Transform::from_xyz(x, -0.04, z).with_scale(Vec3::splat(2.0));
        g.append(&props::flowers([hex(0xff7da6), hex(0xffd23f), hex(0xffffff)][k % 3], k as f32), at);
    }
}

pub fn golf(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    let mut g = Geo::new();
    meadow(&mut g);
    // Salida segada y un búnker.
    g.tex(Tex::Grass).disc(Vec3::new(-0.4, -0.03, 0.4), 2.7, hex(0xa9de78));
    g.tex(Tex::Sand).ellipsoid(Vec3::new(4.9, -0.12, -3.0), Vec3::new(2.1, 0.22, 0.9), hex(0xf6e3b4));
    // Bandera al viento.
    let foot = Vec3::new(1.75, 1.18, -5.6);
    g.tex(Tex::Plain).cylinder(foot, 0.035, 3.0, 0.01, hex(0xffffff));
    for s in [1.0f32, -1.0] {
        g.surface(14, 1, false, |u, v| {
            let u = if s > 0.0 { u } else { 1.0 - u };
            foot + Vec3::new(0.03 + 1.45 * u, 2.98 - 0.95 * v - 0.10 * u, 0.12 * (u * 6.0).sin() * u)
        }, |_, _| hex(0xff5f45));
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
    let color = hex(0xff5f45);
    let look = gear::Look::plain(color);
    let yaw = Quat::from_rotation_y(0.62);
    let feet = Vec3::new(-0.8, 0.0, 0.7);
    let e = kit.avatar_playing(&AvatarSpec::guest("golf", "Elsa Eagle", 13), Transform::from_translation(feet).with_rotation(yaw), Anim::GolfReady, 0.3);
    let mut anim = AvatarAnim::new(Anim::GolfReady, 0.3);
    anim.eyes = Some(true);
    anim.wind(Action::GolfSwing, 0.62);
    kit.commands.entity(e).insert(anim);
    gear::hold(kit, e, gear::RIGHT, gear::Piece::Driver, look);
    gear::suit_up(kit, e, crate::catalog::Sport::Golf, look);
    kids.push(e);
    // La bola, crecida para que se vea, sobre su soporte.
    let at = feet + yaw * golf_ball(false).with_y(0.0) + Vec3::Y * 0.09;
    kids.push(gear::spawn(kit, gear::Piece::GolfBall, look, Transform::from_translation(at).with_scale(Vec3::splat(2.6))));
    (Vec3::new(0.35, 1.55, 6.0), Vec3::new(0.25, 1.25, 0.0), 0.56, hex(0xbfe9ff))
}
