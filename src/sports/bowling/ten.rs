//! Diez entradas.

use bevy::prelude::*;

use super::rules::Sheet;
use crate::audio::{Sfx, sfx};
use crate::avatar::{Anim, AvatarAnim};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Swing};
use crate::network::{Haptic, Pad};
use crate::play::{Actor, Court, fx, gauss, rank};
use crate::state::*;
use crate::textures::Tex;
use crate::ui::scenery::CameraRig;

/// Media anchura de la pista y distancia de la falta al primer bolo, en metros.
const HALF: f32 = 0.53;
const LANE: f32 = 18.3;
const BALL: f32 = 0.108;

/// Sitio de cada bolo.
fn spots() -> [Vec2; 10] {
    let mut v = [Vec2::ZERO; 10];
    let mut k = 0;
    for row in 0..4 {
        for i in 0..=row {
            v[k] = Vec2::new((i as f32 - row as f32 / 2.0) * 0.305, -LANE - row as f32 * 0.264);
            k += 1;
        }
    }
    v
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Aim,
    Roll { at: Vec2, v: Vec2, curve: f32 },
    Look(f32),
}

#[derive(Resource)]
pub struct Bowl {
    sheets: Vec<Sheet>,
    up: [bool; 10],
    step: Step,
    /// Cuándo tira la CPU.
    wait: f32,
}

#[derive(Component)]
pub struct Pin(usize, f32);

#[derive(Component)]
pub struct Ball;

pub fn setup(mut kit: Kit, session: Res<Session>, mut rig: ResMut<CameraRig>) {
    let root = fx::scene_root(&mut kit);
    let mut g = Geo::new();
    g.tex(Tex::Wood).block(Vec3::new(0.0, 0.015, -LANE / 2.0 - 0.5), Vec3::new(HALF, 0.015, LANE / 2.0 + 1.0), hex(0xe2b070));
    g.tex(Tex::Wood).block(Vec3::new(0.0, 0.0, 2.9), Vec3::new(6.0, 0.03, 2.4), hex(0xc98f52));
    let mut kids = vec![kit.toy(g, Transform::IDENTITY)];
    for (k, p) in spots().into_iter().enumerate() {
        let mut g = Geo::new();
        g.lathe(Vec3::ZERO, &[(0.0, 0.0), (0.03, 0.0), (0.06, 0.12), (0.024, 0.26), (0.032, 0.34), (0.0, 0.38)], 20, Color::WHITE);
        let e = kit.toy(g, Transform::from_xyz(p.x, 0.03, p.y));
        kit.commands.entity(e).insert(Pin(k, 0.0));
        kids.push(e);
    }
    let mut g = Geo::new();
    g.ball(Vec3::ZERO, BALL, hex(0x2f6fe8));
    let ball = kit.toy(g, Transform::from_xyz(0.25, BALL + 0.03, 0.6));
    kit.commands.entity(ball).insert(Ball);
    kids.push(ball);
    for i in 0..session.len() {
        let x = if i == 0 { 0.0 } else { -2.0 - i as f32 * 0.5 };
        let e = fx::player(&mut kit, &session, i, Transform::from_xyz(x, 0.03, 1.2).looking_to(Vec3::Z, Vec3::Y), Anim::Idle);
        kids.push(e);
    }
    kit.adopt(root, &kids);
    rig.cut_to(Vec3::new(0.0, 1.9, 4.2), Vec3::new(0.0, 0.6, -8.0), 0.62);
    kit.commands.insert_resource(Bowl { sheets: vec![Sheet::default(); session.len()], up: [true; 10], step: Step::Aim, wait: 1.5 });
}

pub fn play(mut commands: Commands, mut court: Court, mut b: ResMut<Bowl>, mut pins: Query<(&mut Pin, &mut Transform), Without<Ball>>, mut ball: Single<&mut Transform, With<Ball>>, mut actors: Query<(&Actor, &mut AvatarAnim)>, mut rig: ResMut<CameraRig>) {
    let dt = court.dt();
    let moves = court.moves();
    let Some(me) = court.game.turn else {
        court.begin_turn(0);
        return;
    };
    let ready = court.ready();
    for i in 0..court.n() {
        court.hud.scores[i] = b.sheets[i].score().to_string();
    }
    court.hud.clock = format!("Entrada {}", b.sheets[me].next().0 + 1);
    match b.step {
        Step::Aim => {
            ball.translation = Vec3::new(0.25, BALL + 0.03, 0.6);
            if !ready {
                return;
            }
            if !court.bot(me) {
                court.pad(me, "¡Te toca!", "Balancea y suelta.", true, Pad::new(Gesture::Bowl).grip("Coger la bola"));
            }
            let level = court.prowess(me);
            let swing = if court.bot(me) {
                (court.turn_time() > b.wait).then(|| Swing::new(0.8).side(gauss(0.0, 0.03 * (1.4 - level))).spin(gauss(0.0, 0.2)))
            } else {
                moves.iter().find_map(|(i, a)| match a {
                    Act::Throw(s) if *i == me => Some(*s),
                    _ => None,
                })
            };
            if let Some(s) = swing {
                let v = Vec2::new(s.side * 0.5, -(4.0 + 5.0 * s.power));
                b.step = Step::Roll { at: Vec2::new(0.0, 0.0), v, curve: s.spin * 0.25 };
                sfx(&mut commands, Sfx::Whoosh);
                court.buzz(me, Haptic::Good);
                rig.aim(Vec3::new(0.0, 1.7, -7.0), Vec3::new(0.0, 0.2, -LANE), 0.5);
            }
        }
        Step::Roll { mut at, mut v, curve } => {
            v.x += curve * dt;
            at += v * dt;
            let gutter = at.x.abs() > HALF;
            if !gutter {
                for (mut pin, _) in &mut pins {
                    let p = spots()[pin.0];
                    if b.up[pin.0] && (p - at).length() < 0.32 && at.y < p.y + 0.3 {
                        b.up[pin.0] = false;
                        pin.1 = 0.01;
                        sfx(&mut commands, Sfx::Pins(0));
                    }
                }
            }
            ball.translation = Vec3::new(at.x, if gutter { -0.05 } else { BALL + 0.03 }, at.y);
            ball.rotate_x(v.y * dt / BALL);
            b.step = Step::Roll { at, v, curve };
            if at.y < -LANE - 1.6 {
                let down = b.sheets[me].next().1 - b.up.iter().filter(|u| **u).count() as u8;
                let fresh = b.sheets[me].next().1 == 10;
                b.sheets[me].roll(down);
                court.stat(me, "pins", down as f32);
                if fresh && down == 10 {
                    court.stat(me, "strikes", 1.0);
                    fx::shout(&mut commands, "¡Pleno!", hex(0xffb800), 1.4);
                }
                actors.iter_mut().filter(|(a, _)| a.0 == me).for_each(|(_, mut a)| a.play(if down > 6 { Anim::Cheer } else { Anim::Idle }));
                b.step = Step::Look(1.6);
            }
        }
        Step::Look(t) => {
            b.step = Step::Look(t - dt);
            if t > 0.0 {
                return;
            }
            b.step = Step::Aim;
            rig.aim(Vec3::new(0.0, 1.9, 4.2), Vec3::new(0.0, 0.6, -8.0), 0.62);
            let turn_over = b.sheets[me].next().1 == 10 && b.sheets[me].next().0 != 9 || b.sheets[me].done();
            if b.sheets[me].next().1 == 10 || b.sheets[me].done() {
                b.up = [true; 10];
                pins.iter_mut().for_each(|(mut p, _)| p.1 = 0.0);
            }
            if b.sheets.iter().all(Sheet::done) {
                let marks: Vec<_> = b.sheets.iter().map(|s| Some(s.score() as f32)).collect();
                court.finish(rank(&marks, false, |i| format!("{} puntos", b.sheets[i].score())));
                return;
            }
            let frame = b.sheets[me].next().0;
            let last_open = frame == 9 && !b.sheets[me].done() && b.sheets[me].starts_tenth();
            if turn_over && !last_open {
                let next = (1..=court.n()).map(|k| (me + k) % court.n()).find(|i| !b.sheets[*i].done()).unwrap_or(me);
                court.begin_turn(next);
            } else {
                court.game.centered[me] = false;
            }
        }
    }
    for (mut p, mut t) in &mut pins {
        if p.1 > 0.0 {
            p.1 += dt;
            t.rotation = Quat::from_rotation_x(-(p.1 * 5.0).min(1.5));
            t.scale = Vec3::splat(if p.1 > 1.2 { 0.0 } else { 1.0 });
        } else {
            (t.rotation, t.scale) = (Quat::IDENTITY, Vec3::ONE);
        }
    }
}
