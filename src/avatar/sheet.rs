//! Hojas de contactos para revisar los movimientos a ojo: cada tira es una acción en ocho
//! instantes, de frente (arriba) y de perfil (abajo). `ONLY=pose-golf cargo test shots`.

use bevy::prelude::*;

use super::anim::*;
use super::spec;
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::Side;
use crate::shots::Studio;
use crate::textures::Tex;

const N: usize = 8;

/// Qué hace cada figura de la tira, y el giro con el que se ve «de frente».
#[derive(Clone, Copy)]
pub enum Reel {
    Act(Anim, Action),
    Loop(Anim, f32),
    /// Corre con esta velocidad (izquierda, adelante).
    Run(Anim, f32, f32),
}

/// Adorno de cada figura: material en la mano, vehículo…
pub type Dress = fn(&mut Kit, Entity, usize) -> Vec<Entity>;

pub fn strip(s: &mut Studio, name: &str, reel: Reel, dress: Dress) {
    let (eye, look) = (Vec3::new(0.0, 3.4, 26.0), Vec3::new(0.0, 2.02, 0.0));
    s.stage(name, eye, look, 0.168, move |kit| {
        let mut v = vec![];
        for row in 0..2 {
            for i in 0..N {
                let at = Vec3::new((i as f32 - (N as f32 - 1.0) / 2.0) * 0.97, if row == 0 { 2.2 } else { 0.0 }, 0.0);
                let mut g = Geo::new();
                g.tex(Tex::Cloth).cylinder(Vec3::NEG_Y * 0.04, 0.46, 0.04, 0.01, hex(0x8fc7a0));
                v.push(kit.toy(g, Transform::from_translation(at)));
                let turn = Quat::from_rotation_y(if row == 0 { 0.0 } else { std::f32::consts::FRAC_PI_2 });
                let e = kit.avatar(&spec::presets()[[0, 3, 5, 1, 2, 7, 11, 6][i]], Transform::from_translation(at).with_rotation(turn));
                let k = i as f32 / (N as f32 - 1.0);
                let a = match reel {
                    Reel::Act(home, action) => {
                        let mut a = AvatarAnim::new(home, 0.4);
                        a.speed = 0.0;
                        // El golpe cae siempre en la quinta figura.
                        let hit = action.beat().hit;
                        a.scrub(action, if i <= 4 { hit * i as f32 / 4.0 } else { hit + (1.0 - hit) * (i - 4) as f32 / 3.5 });
                        a
                    }
                    Reel::Loop(anim, secs) => {
                        let mut a = AvatarAnim::new(anim, k * secs);
                        a.speed = 0.0;
                        a
                    }
                    Reel::Run(anim, x, z) => AvatarAnim::pacing(anim, Vec2::new(x, z), k),
                };
                kit.commands.entity(e).insert(a);
                v.push(e);
                v.extend(dress(kit, e, i));
            }
        }
        v
    });
}

pub fn sheets(s: &mut Studio) {
    use Action::*;
    use Side::*;
    let bare: Dress = |_, _, _| vec![];
    for (name, a) in [
        ("bowl", Bowl), ("forehand", Forehand), ("backhand", Backhand), ("volley-r", Volley(Right)), ("volley-l", Volley(Left)), ("serve", Serve), ("smash", Smash), ("table-fore", PaddleForehand),
        ("table-back", PaddleBackhand), ("table-serve", PaddleServe), ("bow", Loose), ("cut-0", Cut(0)), ("cut-2", Cut(2)), ("cut-4", Cut(4)), ("cut-6", Cut(6)), ("cut-7", Cut(7)), ("stagger", Stagger),
        ("topple", Topple), ("golf", GolfSwing), ("putt", Putt), ("disc", DiscThrow), ("catch", Catch), ("shot", JumpShot), ("pass", Pass), ("steal", Steal(Right)), ("rebound", Rebound),
        ("bat", BatSwing), ("pitch", Pitch), ("throw", Throw), ("scoop", Scoop), ("jab", Jab(Left)), ("cross", Jab(Right)), ("hook-l", Hook(Left)), ("hook-r", Hook(Right)), ("uppercut", Uppercut(Right)),
        ("dodge", Dodge(Right)), ("duck", Duck), ("hurt", Hurt(Right)), ("knockdown", Knockdown), ("getup", GetUp), ("paddle", Paddle(Right)), ("hop", BoardJump), ("trick-0", Trick(0)),
        ("trick-1", Trick(1)), ("trick-2", Trick(2)), ("trick-3", Trick(3)), ("wipeout", Wipeout), ("flare", Flare), ("five", HighFive), ("shake", Congratulate), ("bowing", Bow), ("pickup", PickUp),
    ] {
        strip(s, &format!("pose-{name}"), Reel::Act(a.home(), a), bare);
    }
    for (name, a, secs) in [
        ("cheer", Anim::Cheer, 1.2), ("pump", Anim::FistPump, 1.1), ("twirl", Anim::Twirl, 2.0), ("flex", Anim::Flex, 2.3), ("party", Anim::Party, 1.0), ("sad", Anim::Sad, 3.0), ("facepalm", Anim::FacePalm, 2.0),
        ("shrug", Anim::Shrug, 2.4), ("kneel", Anim::Kneel, 2.0), ("stomp", Anim::Stomp, 0.95), ("idle", Anim::Idle, 14.0), ("hips", Anim::Hips, 14.0), ("arms", Anim::ArmsCrossed, 14.0), ("wave", Anim::Wave, 0.6),
        ("clap", Anim::Clap, 0.4), ("root", Anim::Root, 2.6), ("watch", Anim::Watch, 4.0), ("dribble", Anim::Dribble, 0.56), ("guard", Anim::BoxGuard, 1.2), ("canoe", Anim::Canoe, 2.0), ("board", Anim::Board, 1.0),
        ("scooter", Anim::WaterScooter, 1.0), ("bike", Anim::Bike, 0.87), ("bike-up", Anim::BikeStand, 0.87), ("fall", Anim::Freefall, 1.0), ("canopy", Anim::Canopy, 2.8), ("pilot", Anim::Pilot, 1.0),
        ("float", Anim::Float, 1.4),
    ] {
        strip(s, &format!("pose-{name}"), Reel::Loop(a, secs), bare);
    }
    for (name, a, x, z) in [("walk", Anim::Idle, 0.0, 1.3), ("run", Anim::Idle, 0.0, 5.0), ("side", Anim::TennisReady, 2.5, 0.0), ("back", Anim::BoxGuard, 0.0, -1.5)] {
        strip(s, &format!("pose-{name}"), Reel::Run(a, x, z), bare);
    }
}
