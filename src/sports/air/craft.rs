//! Las avionetas en pantalla: quien las pilota, la hélice, la cámara que las sigue y el viento.

use bevy::prelude::*;

use super::flight::{CRUISE, FAST, Plane};
use crate::audio::{Loop, Loops};
use crate::avatar::{Anim, AvatarAnim};
use crate::catalog::Sport;
use crate::gear::{self, Piece as Gear, Ride};
use crate::geo::*;
use crate::kit::Kit;
use crate::play::replay::Recorded;
use crate::play::rush::{self, Rush};
use crate::play::{Match, fx};
use crate::progress::Progress;
use crate::state::*;
use crate::textures::Tex;

/// Rapidez de la cámara que persigue.
pub const CHASE: f32 = 7.0;

pub struct Craft {
    pub plane: Entity,
    pub avatar: Entity,
    rush: Entity,
    /// Hacia dónde mira su cámara, suavizado.
    pub heading: Vec3,
    prop: f32,
}

/// Una avioneta con su piloto. `views`: en cuántas vistas hay que rotular su nombre; 0, en una.
pub fn spawn(kit: &mut Kit, session: &Session, game: &Match, progress: &Progress, i: usize, p: &Plane, views: usize) -> Craft {
    let points = if game.champion == Some(i) { crate::progress::skill::CHAMPION } else { progress.skill(&session.players[i].spec.id, Sport::Air) };
    let look = gear::Look::of(PLAYER_COLORS[i], points);
    let plane = gear::spawn(kit, Gear::Plane, look, p.pose(1.0));
    let avatar = fx::player(kit, session, i, Transform::IDENTITY, Anim::Pilot);
    gear::wear(kit, avatar, Gear::JumpHelmet, look);
    kit.adopt(plane, &[avatar]);
    kit.commands.entity(plane).insert(Recorded);
    for x in [-2.35, 2.35] {
        gear::trail(kit, plane, Vec3::new(x, 1.7, 0.2), look);
    }
    if views > 0 { fx::name_in_views(kit, avatar, i, session, 2.6, views) } else if session.len() > 1 { fx::name_over(kit, avatar, i, session, 2.6) }
    let rush = rush::spawn(kit, 4.2);
    Craft { plane, avatar, rush, heading: p.dir(), prop: 0.0 }
}

impl Craft {
    /// Lo que va suelto en la escena.
    pub fn parts(&self) -> [Entity; 2] {
        [self.plane, self.rush]
    }

    /// Coloca el avión. `gas`: con impulso; `human`, si lo lleva una persona, que oye el suyo.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, i: usize, p: &Plane, at: Transform, gas: bool, human: bool, rides: &mut Query<(&mut Transform, &mut Ride), Without<AvatarAnim>>, actors: &mut Query<&mut AvatarAnim>, rushes: &mut Query<&mut Rush>, loops: &mut Loops, dt: f32) {
        let ease = |k: f32| 1.0 - (-k * dt).exp();
        let steer = (p.roll / 1.05).clamp(-1.0, 1.0);
        self.prop += ((if gas { 15.0 } else { 10.0 }) - self.prop) * ease(3.0);
        if let Ok((mut t, mut ride)) = rides.get_mut(self.plane) {
            *t = at;
            // Un temblor de motor, y un buen meneo al rebotar.
            if p.shaken > 0.0 {
                t.rotation *= Quat::from_rotation_z(0.30 * p.shaken * (p.shaken * 26.0).sin());
            }
            ride.steer += (steer - ride.steer) * ease(10.0);
            ride.pitch += ((-p.pitch * 1.4).clamp(-1.0, 1.0) - ride.pitch) * ease(8.0);
            ride.power = self.prop;
        }
        if let Ok(mut a) = actors.get_mut(self.avatar) {
            a.lean = Vec2::new(steer, (-p.pitch * 1.4).clamp(-1.0, 1.0));
        }
        let k = (p.speed - CRUISE - 2.0) / (FAST - CRUISE);
        if let Ok(mut r) = rushes.get_mut(self.rush) {
            r.set(at.translation + Vec3::Y * 1.4, p.dir(), p.speed * 1.2, if human { k } else { 0.0 });
        }
        let share = if human { 0.30 } else { 0.08 };
        loops.hum(Loop::Propeller, i, share * if gas { 1.25 } else { 1.0 }, 0.72 + 0.011 * p.speed);
        if human {
            loops.hum(Loop::Wind, i, 0.10 + 0.34 * k.max(0.0), 0.7 + 0.012 * p.speed);
        }
    }

    /// Encuadre desde detrás. El muelle de la cámara se retrasa: se le pide adelantado.
    pub fn behind(&mut self, p: &Plane, at: Vec3, dt: f32) -> (Vec3, Vec3, f32) {
        let d = p.dir();
        let flat = d.with_y(d.y * 0.65).normalize_or(d);
        self.heading = self.heading.lerp(flat, 1.0 - (-4.5 * dt).exp()).normalize_or(flat);
        let v = (p.speed / FAST).min(1.2);
        let lead = d * p.speed * 2.0 / (CHASE * 1.75);
        let h = self.heading;
        let eye = at + lead - h * (8.6 + 1.6 * v) + Vec3::Y * 2.9;
        (eye, at + lead + h * 14.0 + Vec3::Y * 1.1, 0.88 + 0.22 * v * v)
    }
}

/// Flecha gorda con la punta en −Z, para señalar hacia algo.
pub fn arrow(kit: &mut Kit, c: Color, kind: usize) -> Handle<Mesh> {
    kit.cached_kind("flecha de vuelo", kind, || {
        let mut g = Geo::new();
        let outline = [Vec2::new(0.0, 0.62), Vec2::new(0.42, 0.02), Vec2::new(0.17, 0.02), Vec2::new(0.17, -0.5), Vec2::new(-0.17, -0.5), Vec2::new(-0.17, 0.02), Vec2::new(-0.42, 0.02)];
        g.tex(Tex::Lamp).prism(&outline, 0.14, Transform::from_xyz(0.0, 0.07, 0.0).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)), lighten(c, 0.1));
        g
    })
}
