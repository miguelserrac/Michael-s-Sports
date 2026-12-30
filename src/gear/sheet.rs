//! Hojas de contactos del material: cada pieza en sus tres acabados, y las figuras con lo suyo en
//! la mano. `ONLY=gear cargo test shots`.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::*;
use crate::avatar::{Action, Anim};
use crate::kit::Kit;
use crate::shots::Studio;
use crate::state::PLAYER_COLORS;

fn look(i: usize) -> Look {
    Look { color: PLAYER_COLORS[i % 8], skin: [Skin::Standard, Skin::Pro, Skin::Legend][i % 3] }
}

/// Con qué sale cada movimiento en las tiras: lo que lleva en la mano y lo puesto.
pub fn dressed(kit: &mut Kit, e: Entity, i: usize, anim: Anim, action: Option<Action>) {
    use Piece::*;
    let l = look(i);
    let hold = |kit: &mut Kit, hand: usize, p: Piece| { super::hold(kit, e, hand, p, l); };
    match (anim, action) {
        (_, Some(Action::Bowl)) | (Anim::BowlReady, _) => if i <= 4 { hold(kit, RIGHT, BowlingBall) },
        (_, Some(Action::PaddleForehand | Action::PaddleBackhand | Action::PaddleServe)) => hold(kit, RIGHT, Paddle),
        (_, Some(Action::Forehand | Action::Backhand | Action::Volley(_) | Action::Serve | Action::Smash)) | (Anim::TennisReady, _) => hold(kit, RIGHT, Racket),
        (_, Some(Action::Loose)) => { hold(kit, LEFT, Bow); wear(kit, e, Quiver, l); }
        (_, Some(Action::Cut(_) | Action::Stagger | Action::Topple)) => hold(kit, RIGHT, Sword),
        (_, Some(Action::GolfSwing)) => { hold(kit, RIGHT, [Driver, Iron, Wedge][i % 3]); golf_ball(kit, e, false); }
        (_, Some(Action::Putt)) => { hold(kit, RIGHT, Putter); golf_ball(kit, e, true); }
        (_, Some(Action::DiscThrow)) => if i <= 4 { hold(kit, RIGHT, Disc) },
        (_, Some(Action::JumpShot | Action::Pass)) => if i <= 4 { hold(kit, RIGHT, Basketball) },
        (_, Some(Action::BatSwing)) => { hold(kit, RIGHT, Bat); wear(kit, e, BattingHelmet, l); }
        (_, Some(Action::Pitch)) => { hold(kit, LEFT, Mitt); if i <= 4 { hold(kit, RIGHT, Baseball) } }
        (_, Some(Action::Throw | Action::Scoop | Action::Catch)) => hold(kit, LEFT, Mitt),
        (_, Some(Action::Jab(_) | Action::Hook(_) | Action::Uppercut(_) | Action::Dodge(_) | Action::Duck | Action::Hurt(_) | Action::Knockdown | Action::GetUp)) | (Anim::BoxGuard, _) => suit_up(kit, e, Sport::Boxing, l),
        (_, Some(Action::Paddle(_))) | (Anim::Canoe, _) => { hold(kit, RIGHT, Oar); suit_up(kit, e, Sport::Canoe, l); ride(kit, e, Canoe, l); }
        (_, Some(Action::BoardJump | Action::Trick(_) | Action::Wipeout)) | (Anim::Board, _) => { hold(kit, RIGHT, TowHandle); wear(kit, e, Wakeboard, l); wear(kit, e, LifeVest, l); }
        (Anim::WaterScooter, _) => { wear(kit, e, LifeVest, l); ride(kit, e, Scooter, l); }
        (Anim::Bike | Anim::BikeStand, _) => {
            wear(kit, e, BikeHelmet, l);
            let b = ride(kit, e, Bike, l);
            fit_bike(kit, b, e);
        }
        (Anim::Freefall, _) | (_, Some(Action::Flare)) => { wear(kit, e, Backpack, l); wear(kit, e, JumpHelmet, l); }
        (Anim::Canopy, _) => { wear(kit, e, Backpack, l); wear(kit, e, JumpHelmet, l); wear(kit, e, Canopy, l); }
        (Anim::Pilot, _) => { wear(kit, e, JumpHelmet, l); ride(kit, e, Plane, l); }
        _ => {}
    }
}

fn golf_ball(kit: &mut Kit, e: Entity, putt: bool) {
    let b = spawn(kit, Piece::GolfBall, Look::plain(PLAYER_COLORS[0]), Transform::IDENTITY);
    kit.commands.queue(move |w: &mut World| {
        let s = w.get::<AvatarParts>(e).unwrap().scale;
        w.entity_mut(b).insert((Transform::from_translation(crate::avatar::stances::golf_ball(putt) * s), ChildOf(e)));
    });
}

/// Vehículo en el mismo sitio que su piloto. Las bielas, donde las lleva la postura.
fn ride(kit: &mut Kit, e: Entity, piece: Piece, l: Look) -> Entity {
    let v = spawn(kit, piece, l, Transform::IDENTITY);
    kit.commands.entity(v).insert(ChildOf(e));
    kit.commands.queue(move |w: &mut World| {
        let k = w.get::<AvatarAnim>(e).unwrap().crank_now();
        if let Some(mut r) = w.get_mut::<Ride>(v) {
            (r.crank, r.roll) = (k, k * 2.0);
        }
    });
    v
}

/// Pieza expuesta: cuánto se agranda y cómo se gira para verla bien.
fn pose(p: Piece) -> (f32, Quat) {
    use Piece::*;
    let y = Quat::from_rotation_y;
    match p {
        BowlingBall | Basketball => (3.6, y(-1.0)),
        TennisBall | Baseball | GolfBall | TableBall => (9.0, y(0.5)),
        Pin => (2.6, y(0.0)),
        Racket | Paddle => (if p == Paddle { 4.0 } else { 1.7 }, y(-PI / 2.0 + 0.35)),
        Phone => (5.0, y(-PI / 2.0 + 0.4)),
        Bow => (0.9, y(0.5)),
        Arrow => (1.7, Quat::from_rotation_z(-0.5)),
        Oar => (0.75, Quat::from_rotation_z(0.5)),
        Driver | Iron | Wedge | Putter => (1.5, y(-1.1) * Quat::from_rotation_x(PI)),
        Disc => (3.4, Quat::from_rotation_x(1.0)),
        Flag => (0.5, y(-PI / 2.0 + 0.4)),
        Bat | Sword => (1.4, Quat::from_rotation_z(-0.4)),
        Mitt | BoxingGlove => (4.2, y(-0.7) * Quat::from_rotation_x(-0.9)),
        BattingHelmet | Headguard | BikeHelmet | WaterHelmet | JumpHelmet => (2.0, y(0.55)),
        LifeVest | Quiver => (2.0, y(if p == Quiver { PI - 0.5 } else { 0.4 })),
        Backpack => (2.0, y(PI - 0.6)),
        Wakeboard => (0.75, y(0.3) * Quat::from_rotation_x(1.0)),
        TowHandle => (3.0, y(0.5) * Quat::from_rotation_z(-PI / 2.0)),
        Bike => (0.75, y(-PI / 2.0 + 0.35)),
        Scooter => (0.55, y(-0.9)),
        Canoe => (0.36, y(-0.95) * Quat::from_rotation_x(0.2)),
        Plane => (0.27, y(-0.65)),
        Canopy => (0.17, y(0.4)),
        Balloon => (1.1, y(0.0)),
    }
}

pub fn sheets(s: &mut Studio) {
    use Piece::*;
    // Cada peinado con cada casco, por delante y por detrás: nada debe atravesar la chapa.
    for (n, turn) in [(0, -0.6), (1, PI + 0.6)] {
        s.stage(&format!("gear-hair-{n}"), Vec3::new(0.0, 3.6, 18.0), Vec3::new(0.0, 2.05, 0.0), 0.245, move |kit| {
            let mut v = vec![];
            for (j, p) in [BattingHelmet, BikeHelmet, WaterHelmet, Headguard].into_iter().enumerate() {
                for hair in 0..17u8 {
                    let spec = crate::avatar::AvatarSpec { hair, ..default() };
                    let at = Vec3::new((f32::from(hair) - 8.0) * 0.49, 1.95 - j as f32 * 1.0, j as f32 * 0.4);
                    let e = kit.avatar(&spec, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)));
                    wear(kit, e, p, look(j * 3));
                    v.push(e);
                }
            }
            v
        });
    }
    for (name, row) in [
        ("balls", &[BowlingBall, Basketball, TennisBall, Baseball, GolfBall, TableBall][..]),
        ("sticks", &[Racket, Paddle, Sword, Bat, Pin, Disc]),
        ("golf", &[Driver, Iron, Wedge, Putter, Flag, Phone]),
        ("shoot", &[Bow, Arrow, Quiver, Oar, TowHandle, Balloon]),
        ("worn", &[BattingHelmet, Headguard, BikeHelmet, WaterHelmet, JumpHelmet, LifeVest]),
        ("gloves", &[BoxingGlove, Mitt, Backpack, Wakeboard, Canoe, Canopy]),
        ("rides", &[Bike, Scooter, Plane]),
    ] {
        s.stage(&format!("gear-{name}"), Vec3::new(0.0, 2.7, 18.0), Vec3::new(0.0, 2.05, 0.0), 0.245, move |kit| {
            let mut v = vec![];
            let gap = 7.4 / row.len() as f32;
            for (i, p) in row.iter().enumerate() {
                for (j, skin) in [Skin::Standard, Skin::Pro, Skin::Legend].into_iter().enumerate() {
                    let (k, q) = pose(*p);
                    let k = if row.len() == 3 { k * 1.35 } else { k };
                    let at = Vec3::new((i as f32 - (row.len() as f32 - 1.0) / 2.0) * gap, 3.35 - j as f32 * 1.36, 0.0);
                    let look = Look { color: PLAYER_COLORS[(i * 2 + j) % 8], skin };
                    let e = spawn(kit, *p, look, Transform::IDENTITY);
                    // Se centra la pieza en su hueco.
                    let mid = middle(*p);
                    kit.commands.entity(e).insert(Transform::from_translation(at - q * mid * k).with_rotation(q).with_scale(Vec3::splat(k)));
                    v.push(e);
                }
            }
            v
        });
    }
}

fn middle(p: Piece) -> Vec3 {
    let (a, b) = model(p, 0, &Look::plain(Color::WHITE)).matt.bounds();
    (a + b) * 0.5
}
