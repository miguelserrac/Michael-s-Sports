//! Las fotos de las tres tarjetas: una jugada congelada de cada actividad, sacada de la física.

use bevy::prelude::*;

use super::alley;
use super::courses::Course;
use super::lane::{self, LANE};
use super::physics::{Kind, Launch, Solid, World};
use super::{hundred, throw};
use crate::avatar::Anim;
use crate::booth::{View, cast};
use crate::catalog::ActivityId;
use crate::gear::{self, Look, Piece};
use crate::geo::*;
use crate::kit::Kit;
use crate::textures::Tex;

pub fn poster(kit: &mut Kit, id: ActivityId, kids: &mut Vec<Entity>) -> View {
    match id {
        ActivityId::HundredPins => avalanche(kit, kids),
        ActivityId::TrickLanes => mill(kit, kids),
        _ => strike(kit, kids),
    }
}

/// Juega una bola hasta `until` segundos después de que toque el primer bolo.
fn freeze(mut w: World, l: Launch, until: f32) -> World {
    w.launch(l);
    let mut since = 0.0;
    while since < until && w.t < 12.0 {
        w.step();
        if w.pins.iter().any(|p| !p.asleep) {
            since += super::physics::STEP;
        }
    }
    w
}

/// Pone en la foto la bola y los bolos de una jugada, con el primer bolo en el origen.
fn cast_play(kit: &mut Kit, w: &World, color: Color, kids: &mut Vec<Entity>) {
    let o = Vec3::Z * LANE;
    for p in &w.pins {
        let e = alley::pin(kit, true);
        kit.commands.entity(e).insert(Transform::from_translation(o + p.foot()).with_rotation(p.rot));
        kids.push(e);
    }
    if let Some(b) = w.ball {
        kids.push(gear::spawn(kit, Piece::BowlingBall, Look::plain(color), Transform::from_translation(o + b.pos).with_rotation(b.rot).with_scale(Vec3::splat(b.radius() / super::physics::BALL))));
    }
}

fn floor(kit: &mut Kit, half: f32, kids: &mut Vec<Entity>) {
    let mut g = Geo::new();
    g.tex(Tex::Varnish);
    let n = (half * 2.0 / 1.06).ceil() as i32;
    for k in 0..n {
        let x = -half + (k as f32 + 0.5) * half * 2.0 / n as f32;
        g.block(Vec3::new(x, -0.1, 0.0), Vec3::new(half / n as f32, 0.1, 9.0), hex(0xf0cf98));
    }
    for k in [-1.0f32, 1.0] {
        g.tex(Tex::Concrete).block(Vec3::new(k * (half + 0.12), -0.16, 0.0), Vec3::new(0.12, 0.05, 9.0), hex(0x5b6470));
        g.tex(Tex::Plain).block(Vec3::new(k * (half + 0.36), -0.05, 0.0), Vec3::new(0.12, 0.12, 9.0), alley::CORAL);
        g.tex(Tex::Wood).block(Vec3::new(k * (half + 6.5), -0.12, 0.0), Vec3::new(6.0, 0.1, 9.0), hex(0x2b6f86));
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
    let back = alley::backdrop(kit);
    // Más grande cuanto más abierta es la foto, para que no asome el borde.
    let k = if half > 1.0 { 1.4 } else { 1.05 };
    kit.commands.entity(back).insert(Transform::from_xyz(2.0, -0.15 - k, -5.2).with_scale(Vec3::splat(k)));
    kids.push(back);
}

fn strike(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    let mut w = World::new(throw::classic());
    w.rack(&lane::ten());
    let w = freeze(w, throw::pocket(false), 0.17);
    cast_play(kit, &w, hex(0x2f7be8), kids);
    floor(kit, lane::HALF, kids);
    (Vec3::new(-0.72, 0.36, 1.35), Vec3::new(0.02, 0.20, -0.30), 0.50, hex(0x7fd3e6))
}

fn avalanche(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    let w = freeze(hundred::world(), Launch { x: 0.0, angle: 0.003, speed: 9.0, spin: 0.0 }, 0.42);
    cast_play(kit, &w, hex(0xff5a4f), kids);
    floor(kit, lane::WIDE, kids);
    (Vec3::new(-1.35, 1.15, 2.1), Vec3::new(0.12, 0.05, -1.0), 0.66, hex(0xffc98a))
}

fn mill(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    let c = Course::Mill;
    let mut g = alley::course(c);
    let w = c.world();
    for s in w.solids.iter().filter(|s| s.kind == Kind::Bumper) {
        let (at, rot) = s.place(0.62);
        alley::solid(&mut g, &Solid { at, rot, ..*s });
    }
    let o = Vec3::Z * 9.5;
    kids.push(kit.toy(g, Transform::from_translation(o)));
    let ball = Transform::from_xyz(-0.35, 0.108, 1.7).with_rotation(Quat::from_rotation_x(1.0));
    kids.push(gear::spawn(kit, Piece::BowlingBall, Look::plain(hex(0x8b5cf6)), ball));
    // Estela de la curva que trae.
    let mut t = Geo::new();
    t.tex(Tex::Lamp);
    for i in 0..9 {
        let k = i as f32 / 9.0;
        t.disc(Vec3::new(-0.35 - 0.55 * k * k, 0.012, 1.95 + k * 2.2), 0.075 * (1.0 - 0.7 * k), mix(hex(0xffd166), hex(0xf0cf98), k));
    }
    kids.push(kit.toy(t, Transform::IDENTITY));
    kids.push(kit.avatar_playing(&cast(3), Transform::from_xyz(1.75, 0.0, 2.2).with_rotation(Quat::from_rotation_y(-0.7)), Anim::Cheer, 0.5));
    (Vec3::new(-1.7, 1.75, 5.9), Vec3::new(0.15, 1.15, 0.0), 0.62, hex(0x9be0c8))
}
