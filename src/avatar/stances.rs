//! Posturas de base: lo que hace un avatar mientras no da un golpe. Cada una es una función del
//! tiempo que se repite sin costuras.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::anim::Anim;
use super::build::HIP;
use super::pose::*;

/// Lo que manda desde fuera sobre una postura.
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    pub t: f32,
    /// Altura del avatar: los vehículos miden siempre lo mismo y él se adapta.
    pub scale: f32,
    /// Inclinación del cuerpo: a la derecha y hacia delante, positivas.
    pub lean: Vec2,
    /// Puntería: a la derecha y hacia arriba, en radianes.
    pub aim: Vec2,
    /// Giro de las bielas de la bici, en radianes.
    pub crank: f32,
}

impl Default for Ctx {
    fn default() -> Self {
        Self { t: 0.0, scale: 1.0, lean: Vec2::ZERO, aim: Vec2::ZERO, crank: 0.0 }
    }
}

/// Medidas de los vehículos, en metros y con el origen en el suelo (o en el agua) bajo el piloto.
/// `gear` los construye con estas mismas: por eso manos y pies caen donde toca.
pub mod seat {
    use bevy::prelude::*;

    /// Bici: eje de las bielas, largo de la biela, pedal, manillar.
    pub const BIKE_CRANK: Vec3 = Vec3::new(0.0, 0.28, 0.0);
    pub const BIKE_ARM: f32 = 0.13;
    pub const BIKE_PEDAL_X: f32 = 0.115;
    pub const BIKE_BARS: Vec3 = Vec3::new(0.205, 0.91, 0.37);
    pub const BIKE_SADDLE_Z: f32 = -0.20;

    /// El sillín sube con la altura de quien monta.
    pub fn bike_saddle(scale: f32) -> f32 {
        0.165 + 0.645 * scale
    }

    /// Moto de agua: asiento, estribos y puños.
    pub const SCOOTER_SEAT: Vec3 = Vec3::new(0.0, 0.50, -0.16);
    pub const SCOOTER_FEET: Vec3 = Vec3::new(0.21, 0.17, 0.02);
    pub const SCOOTER_BARS: Vec3 = Vec3::new(0.27, 0.86, 0.34);

    /// Piragua: asiento y reposapiés, sobre la línea de flotación.
    pub const CANOE_SEAT: Vec3 = Vec3::new(0.0, 0.10, -0.12);
    pub const CANOE_FEET: Vec3 = Vec3::new(0.09, 0.09, 0.44);

    /// Avioneta: asiento, pedales y palanca.
    pub const PLANE_SEAT: Vec3 = Vec3::new(0.0, 0.30, 0.0);
    pub const PLANE_FEET: Vec3 = Vec3::new(0.10, 0.22, 0.50);
    pub const PLANE_STICK: Vec3 = Vec3::new(0.0, 0.62, 0.30);

    /// Altura de los mandos del paracaídas, por encima de los pies.
    pub const TOGGLES: Vec3 = Vec3::new(0.25, 1.58, 0.05);
}

/// Un bote del balón, en segundos.
pub const BOUNCE: f32 = 0.56;

/// Altura de la mano y del balón en un bote, con `t` en segundos.
pub fn bounce(t: f32) -> (f32, f32) {
    let u = (t / BOUNCE).rem_euclid(1.0);
    const R: f32 = 0.12;
    const TOP: f32 = 0.70;
    // Empuja, el balón baja, rebota y la mano lo recibe arriba.
    let hand = 0.76 - 0.10 * (1.0 - (u * TAU).cos()) * 0.5 * if u < 0.5 { 1.0 } else { 0.9 };
    let ball = if u < 0.12 {
        hand - 0.045
    } else {
        let k = (u - 0.12) / 0.88;
        let from = 0.76 - 0.10 * (1.0 - (0.12 * TAU).cos()) * 0.5 - 0.045;
        let d = (2.0 * k - 1.0).abs();
        R + (if k < 0.5 { from } else { TOP + 0.015 } - R) * d.powf(0.8)
    };
    (hand, ball.max(R))
}

/// Vaivén lento que nunca se repite igual, entre −1 y 1.
fn drift(t: f32, seed: f32) -> f32 {
    ((t * 0.71 + seed * 1.7).sin() + (t * 0.43 + seed * 4.1).sin() + (t * 1.13 + seed * 2.3).sin() * 0.5) / 2.5
}

/// De vez en cuando mira a otro sitio un rato y vuelve.
fn glance(t: f32, seed: f32) -> f32 {
    let k = ((t * 0.17 + seed).sin() * 3.0).clamp(-1.0, 1.0);
    let on = (((t * 0.31 + seed * 2.0).sin() - 0.1) * 4.0).clamp(0.0, 1.0);
    k * on * on * (3.0 - 2.0 * on)
}

fn breathe(t: f32) -> f32 {
    1.0 + 0.008 * (t * 0.42 * TAU).sin()
}

/// De pie, vivo: respira, cambia el peso y mira alrededor.
fn alive(t: f32) -> Pose {
    let w = drift(t * 0.8, 1.0);
    let look = glance(t, 0.4);
    let mut p = Pose::stand()
        .root(0.030 * w, -0.014 - 0.006 * w.abs(), 0.004 * drift(t, 6.0))
        .hips(0.0, 0.05 * w, -0.045 * w)
        .chest(0.015 + 0.012 * (t * 0.42 * TAU).sin(), -0.04 * w + 0.12 * look, 0.055 * w)
        .head(0.03 * drift(t, 3.0) - 0.03 * look.abs(), 0.10 * drift(t, 2.0) + 0.55 * look, 0.03 * drift(t, 5.0) - 0.05 * look)
        .squash(breathe(t));
    for i in 0..2 {
        p.hands[i] += v(0.0, 0.006 * (t * 0.42 * TAU).sin(), 0.022 * drift(t, 7.0 + i as f32));
    }
    p
}

pub fn stance(anim: Anim, c: &Ctx) -> Pose {
    use Anim::*;
    let t = c.t;
    let s = |f: f32| (t * f * TAU).sin();
    let co = |f: f32| (t * f * TAU).cos();
    // Bote de puntillas de quien está a punto de moverse.
    let hop = |f: f32| (t * f * PI).sin().abs();
    // De metros a unidades del avatar.
    let m = |p: Vec3| p / c.scale;
    let on = |p: Vec3, i: usize| m(p * v(side(i), 1.0, 1.0));
    let sit = |p: Pose, at: Vec3| { let a = m(at) + v(0.0, 0.075 - HIP, 0.0); p.root(a.x, a.y, a.z) };
    match anim {
        Idle => alive(t),
        Hips => {
            let mut p = alive(t);
            p.chest.x -= 0.03;
            for (i, k) in [(LEFT, 1.0f32), (RIGHT, -1.0)] {
                p.hands[i] = v(k * 0.205, -0.31, 0.055);
                p.elbows[i] = v(k, 0.0, -0.55);
                p.tools[i] = v(k * 0.2, 0.75, -0.6).normalize();
                p.palms[i] = v(-k * 0.9, 0.0, 0.1);
            }
            p.stance_keep(0.15)
        }
        ArmsCrossed => {
            let p = alive(t).stance_keep(0.14);
            let b = 0.006 * s(0.42);
            p.r([0.075, 0.94 + b, 0.235], [0.35, 0.85, 0.2]).rp(0.3, 0.0, -1.0).elbow(RIGHT, -1.0, -0.7, 0.3).l([-0.095, 0.99 + b, 0.215], [-0.6, 0.6, 0.25]).lp(-0.2, -0.3, -1.0).elbow(LEFT, 1.0, -0.7, 0.4).grip(0.25, 0.3)
        }
        Wave => {
            let k = s(1.5);
            let mut p = alive(t).chest(-0.03, 0.05, 0.06);
            p.head = v(-0.03, 0.05, -0.10);
            p.r([-0.36 - 0.075 * k, 1.47 - 0.02 * k.abs(), 0.10], [0.95, 0.25 - 0.55 * k, 0.05]).rp(0.0, 0.0, 1.0).elbow(RIGHT, -1.0, -0.8, -0.1).grip(0.3, 0.04)
        }
        Clap => {
            let k = 0.5 + 0.5 * s(2.4);
            let b = 0.02 * hop(1.2);
            let w = 0.035 + 0.11 * k * k;
            alive(t).root(0.0, -0.02 - b, 0.0).chest(0.05, 0.05 * s(0.6), 0.03 * s(0.6)).head(-0.08, 0.0, 0.04 * s(0.6))
                .r([-w, 1.14 + 0.03 * k, 0.31], [0.25, 0.9, 0.35]).rp(1.0, 0.0, 0.0).l([w, 1.13 - 0.02 * k, 0.31], [-0.25, 0.85, 0.5]).lp(-1.0, 0.0, 0.0)
                .elbow(LEFT, 1.0, -0.7, -0.3).elbow(RIGHT, -1.0, -0.7, -0.3).grip(0.06, 0.06)
        }
        Root => {
            // Manos de bocina y puño al aire, por turnos.
            let k = ((t / 2.6).rem_euclid(1.0) * TAU).sin();
            let shout = (k * 4.0).clamp(-1.0, 1.0) * 0.5 + 0.5;
            let b = hop(1.7);
            let calls = Pose::stand().root(0.0, -0.05 + 0.03 * b, 0.02).chest(0.16 + 0.05 * b, 0.0, 0.0).head(-0.16, 0.0, 0.0).stance(0.15, 0.02)
                .r([-0.115, 1.36, 0.30], [0.2, 0.7, 0.7]).rp(1.0, 0.0, 0.0).l([0.115, 1.36, 0.30], [-0.2, 0.7, 0.7]).lp(-1.0, 0.0, 0.0).elbow(LEFT, 1.0, -0.7, 0.0).elbow(RIGHT, -1.0, -0.7, 0.0).grip(0.15, 0.15);
            let pump = Pose::stand().root(0.0, -0.03 + 0.05 * b, 0.0).chest(-0.05, 0.25, 0.0).head(-0.1, -0.15, 0.0).stance(0.15, 0.02)
                .r([-0.26, 1.42 + 0.16 * b, 0.14], [0.5, 0.2, 0.6]).rp(0.0, 0.0, 1.0).elbow(RIGHT, -1.0, -0.6, 0.0).l([0.26, 0.92, 0.22], [-0.3, 0.5, 0.8]).grip(0.9, 1.0);
            calls.lerp(&pump, shout)
        }
        Jump => Pose::stand().chest(-0.12, 0.0, 0.0).head(-0.18, 0.0, 0.0)
            .foot(LEFT, [0.11, 0.22, -0.16], [0.75, 0.15, 0.0]).foot(RIGHT, [-0.11, 0.16, 0.04], [0.55, -0.15, 0.0])
            .r([-0.34, 1.50 + 0.02 * s(2.6), 0.06], [0.4, 0.3, 0.8]).l([0.34, 1.50 - 0.02 * s(2.6), 0.06], [-0.4, 0.3, 0.8]).grip(0.05, 0.05),
        HoldHands => {
            let b = hop(1.1);
            alive(t).root(0.0, -0.02 - 0.03 * (1.0 - b), 0.0).chest(-0.04, 0.0, 0.05 * s(0.55)).r([-0.58, 1.02 + 0.03 * s(0.55), 0.12], [0.0, 0.2, 1.0]).rp(0.0, 0.8, 0.5).l([0.58, 1.02 - 0.03 * s(0.55), 0.12], [0.0, 0.2, 1.0]).lp(0.0, 0.8, 0.5).grip(0.1, 0.1)
        }
        Watch => {
            // Mano de visera para seguir algo que se aleja.
            let p = alive(t);
            p.chest(-0.03, 0.06, 0.0).head(-0.10, 0.02 * drift(t, 1.0), 0.0).r([-0.125, 1.625, 0.27], [0.75, 0.05, -0.2]).rp(0.05, -1.0, 0.1).elbow(RIGHT, -1.0, -0.35, 0.3).grip(0.3, 0.02)
        }
        // ------------------------------------------------------------ Alegrías
        Cheer => {
            let h = hop(1.45);
            let land = (1.0 - h).powi(3);
            let kick = ((t * 1.45).floor() % 2.0) * 2.0 - 1.0;
            let mut p = Pose::stand().root(0.0, 0.30 * h - 0.10 * land, 0.0).chest(-0.10 + 0.22 * land, 0.10 * kick * h, 0.05 * kick * h).head(-0.18 * h, 0.0, 0.06 * kick).squash(1.0 + 0.03 * h - 0.04 * land);
            for i in 0..2 {
                let k = side(i);
                let up = 0.30 * h * if k == kick { 1.35 } else { 0.85 };
                p.feet[i] = v(k * 0.12, up, -0.10 * h * if k == kick { 1.6 } else { 0.3 });
                p.toes[i] = v(0.7 * h, k * 0.2, 0.0);
                p.hands[i] = v(k * (0.30 - 0.05 * h), 0.36 + 0.10 * h - 0.10 * land, 0.04 + 0.08 * land);
                p.elbows[i] = v(k, -0.4, 0.1);
                p.tools[i] = v(-k * 0.5, 0.35, 0.8);
                p.palms[i] = v(-k * 0.4, 0.0, 0.9);
            }
            p.grip(0.9, 0.9)
        }
        Party => {
            // Baile: rodillas a los lados y brazos que giran por delante.
            let (k, q) = (s(0.95), co(1.9));
            Pose::stand().root(0.07 * k, -0.06 - 0.03 * q, 0.0).hips(0.0, 0.25 * k, 0.10 * k).chest(-0.04, -0.35 * k, -0.12 * k).head(-0.06, 0.15 * k, 0.14 * k).stance(0.17, 0.0)
                .foot(LEFT, [0.17, 0.0, 0.0], [0.45 * (-k).max(0.0), 0.35, 0.0]).foot(RIGHT, [-0.17, 0.0, 0.0], [0.45 * k.max(0.0), -0.35, 0.0])
                .r([-0.30 + 0.06 * k, 1.22 + 0.22 * s(1.9), 0.24], [0.6, 0.5, 0.4]).l([0.30 + 0.06 * k, 1.22 - 0.22 * s(1.9), 0.24], [-0.6, 0.5, 0.4]).elbow(LEFT, 1.0, -0.7, -0.2).elbow(RIGHT, -1.0, -0.7, -0.2).grip(0.75, 0.75)
        }
        FistPump => {
            // Rodilla arriba y codo al cuerpo: «¡toma!».
            let u = (t / 1.15).rem_euclid(1.0);
            let pull = (u * PI).sin().powi(3);
            Pose::stand().root(0.0, -0.05 - 0.05 * pull, 0.0).hips(0.0, 0.15, 0.0).chest(0.10 + 0.20 * pull, -0.30 + 0.45 * pull, 0.06).head(0.04 - 0.1 * pull, 0.12, 0.0)
                .foot(LEFT, [0.13, 0.0, 0.10], [0.0, 0.2, 0.0]).foot(RIGHT, [-0.13, 0.0, -0.12], [0.45, -0.3, 0.0])
                .r([-0.26, 1.30 - 0.30 * pull, 0.30 - 0.12 * pull], [0.45, 0.75, 0.2]).rp(0.7, 0.1, -0.8).elbow(RIGHT, -0.7, -0.8, -0.6).l([0.28, 0.88, 0.10], [-0.2, 0.3, 1.0]).grip(0.9, 1.0)
        }
        Twirl => {
            // Vuelta entera con los brazos abiertos y pose final.
            let u = (t / 2.1).rem_euclid(1.0);
            let e = (u / 0.55).min(1.0);
            let a = TAU * e * e * (3.0 - 2.0 * e);
            let fly = (PI * (u / 0.55).min(1.0)).sin();
            let mut p = Pose::stand().root(0.0, 0.10 * fly - 0.03, 0.0).chest(-0.08, 0.0, 0.0).head(-0.12, 0.0, 0.0);
            for i in 0..2 {
                let k = side(i);
                p.feet[i] = v(k * (0.10 + 0.05 * (1.0 - fly)), 0.10 * fly, 0.0);
                p.toes[i] = v(0.6 * fly, k * 0.25, 0.0);
            }
            p.r([-0.40 + 0.16 * fly, 1.36 + 0.06 * fly, 0.06], [0.3, 0.6, 0.6]).l([0.40 - 0.16 * fly, 1.36 + 0.06 * fly, 0.06], [-0.3, 0.6, 0.6]).elbow(LEFT, 1.0, -0.7, -0.1).elbow(RIGHT, -1.0, -0.7, -0.1).grip(0.2, 0.2).body(0.0, a, 0.0)
        }
        Flex => {
            // Enseña músculo a un lado y a otro.
            let k = (s(0.42) * 2.5).clamp(-1.0, 1.0);
            let b = 0.02 * s(1.7);
            Pose::stand().root(0.0, -0.05, 0.0).hips(0.0, 0.2 * k, 0.05 * k).chest(-0.10, 0.18 * k, -0.10 * k).head(0.02, 0.45 * k, 0.05 * k).stance(0.17, 0.0)
                .r([-0.36, 1.33 + b + 0.05 * k, 0.05], [0.7, 0.2, 0.4]).rp(0.9, -0.2, 0.3).elbow(RIGHT, -1.0, -0.25, 0.0).l([0.36, 1.33 + b - 0.05 * k, 0.05], [-0.7, 0.2, 0.4]).lp(-0.9, -0.2, 0.3).elbow(LEFT, 1.0, -0.25, 0.0).grip(1.0, 1.0)
        }
        // ------------------------------------------------------------ Chascos
        Sad => {
            let k = drift(t * 0.7, 2.0);
            Pose::stand().root(0.02 * k, -0.045, -0.01).chest(0.30, 0.05 * k, 0.03 * k).head(0.36, 0.16 * k, 0.04).squash(breathe(t * 0.7)).foot(LEFT, [0.09, 0.0, 0.0], [0.0, 0.05, 0.0]).foot(RIGHT, [-0.09, 0.0, 0.0], [0.0, -0.05, 0.0])
                .r([-0.21, 0.66, 0.20 + 0.02 * k], [0.2, -0.5, 0.8]).l([0.21, 0.66, 0.20 - 0.02 * k], [-0.2, -0.5, 0.8]).grip(0.15, 0.15)
        }
        FacePalm => {
            let k = drift(t, 4.0);
            Pose::stand().root(0.02, -0.03, 0.0).hips(0.0, 0.0, -0.05).chest(0.16, 0.06, 0.03).head(0.30 + 0.02 * k, 0.10 * s(0.7), 0.05).stance(0.13, 0.0)
                .r([-0.060, 1.400, 0.400], [0.45, 0.75, 0.1]).rp(0.1, -0.1, -1.0).elbow(RIGHT, -0.8, -0.9, 0.5).l([0.215, 0.80, 0.055], [0.3, 0.7, -0.6]).elbow(LEFT, 1.0, 0.0, -0.6).grip(0.3, 0.12)
        }
        Kneel => {
            // Rodillas al suelo y manos a la cabeza.
            let k = s(0.38);
            let mut p = Pose::stand().root(0.0, -0.40, -0.10).chest(0.14 + 0.03 * k, 0.0, 0.0).head(0.26, 0.10 * s(0.25), 0.0);
            for i in 0..2 {
                p.feet[i] = v(side(i) * 0.13, 0.055, -0.40);
                p.toes[i] = v(1.35, 0.0, 0.0);
            }
            p.r([-0.20, 1.10 + 0.01 * k, 0.12], [0.5, 0.3, -0.7]).rp(0.9, 0.0, -0.3).elbow(RIGHT, -1.0, 0.1, 0.5).l([0.20, 1.10 - 0.01 * k, 0.12], [-0.5, 0.3, -0.7]).lp(-0.9, 0.0, -0.3).elbow(LEFT, 1.0, 0.1, 0.5).grip(0.25, 0.25)
        }
        Shrug => {
            let k = (s(0.36) * 1.8).clamp(-0.3, 1.0).max(0.0);
            Pose::stand().root(0.0, -0.02, 0.0).chest(-0.02, 0.0, 0.03).head(0.05, 0.20 * s(0.5) * (1.0 - k), 0.20 * k).stance(0.12, 0.0)
                .r([-0.36, 0.86 + 0.13 * k, 0.24], [-0.7, 0.1, 0.7]).rp(0.0, 1.0, 0.2).elbow(RIGHT, -0.4, -1.0, -0.6).l([0.36, 0.86 + 0.13 * k, 0.24], [0.7, 0.1, 0.7]).lp(0.0, 1.0, 0.2).elbow(LEFT, 0.4, -1.0, -0.6).grip(0.12, 0.12)
        }
        Stomp => {
            // Pisotón de rabia y brazos tiesos.
            let u = (t / 0.95).rem_euclid(1.0);
            let up = if u < 0.55 { (u / 0.55 * PI * 0.5).sin() } else { 1.0 - ((u - 0.55) / 0.12).min(1.0) };
            Pose::stand().root(0.03, -0.03 - 0.02 * (1.0 - up), 0.0).hips(0.0, 0.0, 0.08 * up).chest(0.14, 0.10, -0.06 * up).head(0.16, 0.22 * s(1.05), 0.0)
                .foot(LEFT, [0.12, 0.0, 0.0], [0.0, 0.2, 0.0]).foot(RIGHT, [-0.13, 0.17 * up, 0.09 * up], [-0.15 * up, -0.2, 0.0])
                .r([-0.30, 0.68 + 0.05 * up, 0.02], [0.1, -0.2, 1.0]).l([0.30, 0.68 + 0.05 * up, 0.02], [-0.1, -0.2, 1.0]).grip(1.0, 1.0)
        }
        // ------------------------------------------------------------ Deportes de turno
        BowlReady => {
            let b = 0.008 * s(0.42);
            alive(t).root(0.0, -0.04, 0.0).hips(0.0, 0.0, 0.0).chest(0.14, 0.0, 0.0).head(0.02, 0.0, 0.0).foot(LEFT, [0.09, 0.0, 0.03], [0.0, 0.08, 0.0]).foot(RIGHT, [-0.09, 0.0, -0.05], [0.0, -0.08, 0.0])
                .r([-0.09, 0.84 + b, 0.31], [0.75, 0.1, 0.65]).rp(0.0, 1.0, 0.05).elbow(RIGHT, -0.3, -1.0, -0.5).l([0.075, 0.95 + b, 0.33], [-0.1, 0.7, 0.6]).lp(-1.0, -0.2, -0.05).elbow(LEFT, 0.7, -1.0, -0.3).grip(0.12, 0.30)
        }
        DiscReady => alive(t).root(0.0, -0.05, 0.0).hips(0.0, 0.35, 0.0).chest(0.10, 0.25, 0.0).head(0.0, -0.45, 0.0).stance(0.15, -0.06)
            .r([0.02, 0.92 + 0.008 * s(0.42), 0.36], [0.05, 0.95, 0.15]).rp(0.35, 0.0, -0.9).elbow(RIGHT, -0.9, -0.5, -0.3).l([0.20, 0.90, 0.30], [-0.4, 0.75, 0.3]).lp(-0.8, 0.0, 0.2).grip(0.25, 0.70),
        BowReady => {
            let p = alive(t);
            archer(p, 0.0, c.aim).0
        }
        GolfReady => address(t, false),
        PuttReady => address(t, true),
        GolfWatch => {
            // Remate sujeto: palo al hombro y ojos en la bola.
            let b = drift(t, 1.0) * 0.008;
            Pose::stand().root(0.075, -0.03, 0.0).hips(0.0, 1.05, 0.0).chest(-0.08, 0.35, 0.05).head(-0.10, 0.10, 0.0).foot(LEFT, [0.15, 0.0, 0.0], [0.0, 0.65, 0.0]).foot(RIGHT, [-0.13, 0.0, 0.03], [0.95, 0.75, 0.0])
                .r([0.17, 1.30 + b, 0.13], [-0.35, 0.10, -0.95]).elbow(RIGHT, -0.2, -1.0, 0.6).elbow(LEFT, 0.6, -0.8, 0.3).both(1.0, -0.075).grip(1.0, 1.0)
        }
        // ------------------------------------------------------------ Raqueta
        TennisReady => {
            let b = hop(1.5);
            Pose::stand().root(0.0, -0.085 + 0.022 * b, 0.0).chest(0.24, 0.03 * s(0.75), 0.0).head(-0.16, 0.0, 0.0).foot(LEFT, [0.20, 0.0, 0.03], [0.25, 0.25, 0.0]).foot(RIGHT, [-0.20, 0.0, 0.03], [0.25, -0.25, 0.0])
                .r([-0.075, 0.90 + 0.012 * b, 0.36], [0.55, 0.72, 0.40]).elbow(RIGHT, -0.9, -0.7, -0.4).elbow(LEFT, 0.9, -0.7, -0.3).both(1.0, 0.20).grip(0.45, 0.95)
        }
        ServeReady => Pose::stand().root(-0.02, -0.02, 0.0).hips(0.0, -0.75, 0.0).chest(0.06, -0.10, 0.0).head(0.0, 0.72, 0.0).foot(LEFT, [0.05, 0.0, 0.16], [0.0, -0.55, 0.0]).foot(RIGHT, [-0.09, 0.0, -0.15], [0.0, -1.25, 0.0])
            .r([-0.10, 0.93 + 0.008 * s(0.42), 0.30], [0.15, 0.55, 0.8]).l([0.075, 0.93 + 0.008 * s(0.42), 0.35], [-0.2, 0.7, 0.6]).lp(-0.2, 0.9, 0.0).elbow(LEFT, 0.8, -0.8, -0.3).grip(0.55, 0.95),
        PaddleReady => {
            let b = hop(1.9);
            Pose::stand().root(0.0, -0.10 + 0.018 * b, -0.02).hips(0.0, -0.08, 0.0).chest(0.36, 0.04 * s(0.95), 0.0).head(-0.24, 0.0, 0.0).foot(LEFT, [0.19, 0.0, 0.05], [0.2, 0.2, 0.0]).foot(RIGHT, [-0.19, 0.0, -0.03], [0.3, -0.25, 0.0])
                .r([-0.19, 0.88 + 0.01 * b, 0.38], [0.45, 0.62, 0.65]).elbow(RIGHT, -0.8, -0.9, -0.5).l([0.22, 0.88 + 0.01 * b, 0.34], [-0.4, 0.4, 0.8]).elbow(LEFT, 0.8, -0.9, -0.5).grip(0.25, 0.9)
        }
        // ------------------------------------------------------------ Esgrima
        SwordGuard => {
            let b = 0.01 * s(0.8);
            duelist(c, t).r([-0.15, 1.00 + b, 0.40], [0.18, 0.90, 0.38]).rp(0.95, 0.0, -0.1).elbow(RIGHT, -0.8, -0.9, -0.3).l([0.225, 0.80, 0.03], [0.2, 0.7, -0.6]).elbow(LEFT, 1.0, 0.0, -0.7).grip(0.3, 1.0)
        }
        SwordBlock(k) => {
            // La hoja cruza por delante, perpendicular al corte que llega.
            let a = compass(k);
            let across = v(-a.y, a.x, 0.0) * if a.x < -0.01 || (a.x.abs() < 0.01 && a.y > 0.0) { 1.0 } else { -1.0 };
            let at = v(-0.06, 1.12, 0.40) + v(a.x * 0.12, a.y * 0.13, 0.0) - across * 0.10;
            let b = 0.006 * s(6.0);
            duelist(c, t).root(0.0, -0.13, -0.03).r([at.x, at.y + b, at.z], [across.x, across.y, 0.18]).elbow(RIGHT, -0.7, -1.0, 0.0).l([at.x * 0.5 + 0.13, 1.00, 0.28], [-0.4, 0.8, 0.2]).lp(0.0, 0.0, 1.0).elbow(LEFT, 0.8, -0.8, 0.0).grip(0.15, 1.0)
        }
        // ------------------------------------------------------------ Baloncesto y béisbol
        HoldBall => {
            let b = 0.01 * s(0.7);
            Pose::stand().root(0.0, -0.10 + b, 0.0).chest(0.18, 0.10 * s(0.35), 0.0).head(-0.10, 0.12 * drift(t, 1.0), 0.0).stance(0.18, 0.02).foot(RIGHT, [-0.18, 0.0, -0.05], [0.25, -0.2, 0.0])
                .r([-0.135, 0.98 + b, 0.31], [0.15, 0.85, 0.35]).rp(1.0, 0.0, 0.1).elbow(RIGHT, -1.0, -0.5, -0.2).l([0.135, 0.98 + b, 0.31], [-0.15, 0.85, 0.35]).lp(-1.0, 0.0, 0.1).elbow(LEFT, 1.0, -0.5, -0.2).grip(0.12, 0.12)
        }
        Dribble => {
            let (hand, _) = bounce(t);
            Pose::stand().root(0.0, -0.13 - 0.02 * (0.76 - hand) * 5.0, 0.0).hips(0.0, 0.15, 0.0).chest(0.28, 0.12, 0.06).head(-0.20, -0.12 + 0.1 * drift(t, 2.0), 0.0).foot(LEFT, [0.17, 0.0, 0.10], [0.0, 0.2, 0.0]).foot(RIGHT, [-0.17, 0.0, -0.08], [0.3, -0.25, 0.0])
                .r([-0.345, hand + 0.045, 0.24], [0.75, 0.0, 0.5]).rp(0.0, -1.0, 0.05).elbow(RIGHT, -0.5, 0.2, -1.0).l([0.30, 1.00, 0.30], [-0.5, 0.75, 0.3]).lp(0.2, -0.4, 0.8).elbow(LEFT, 1.0, -0.4, -0.2).grip(0.1, 0.12)
        }
        Defend => {
            let k = s(1.15);
            Pose::stand().root(0.0, -0.17 + 0.01 * k, 0.0).chest(0.26, 0.0, 0.0).head(-0.18, 0.0, 0.0).foot(LEFT, [0.25, 0.0, 0.03], [0.15, 0.3, 0.0]).foot(RIGHT, [-0.25, 0.0, -0.03], [0.15, -0.3, 0.0])
                .r([-0.48, 1.10 + 0.05 * k, 0.30], [0.2, 0.9, 0.1]).rp(0.1, 0.0, 1.0).elbow(RIGHT, -0.5, -1.0, -0.2).l([0.50, 0.92 - 0.05 * k, 0.32], [-0.2, 0.9, 0.1]).lp(-0.1, 0.1, 1.0).elbow(LEFT, 0.5, -1.0, -0.2).grip(0.04, 0.04)
        }
        BatReady => {
            // Mira a su izquierda, que es por donde llega la bola.
            let (k, q) = (s(0.9), co(0.9));
            Pose::stand().root(-0.03, -0.11 + 0.01 * k, 0.0).hips(0.0, -0.12, 0.0).chest(0.18, -0.22, 0.0).head(-0.06, 1.42, 0.0).foot(LEFT, [0.21, 0.0, 0.0], [0.12, 0.20, 0.0]).foot(RIGHT, [-0.21, 0.0, 0.0], [0.0, -0.10, 0.0])
                .r([-0.225 + 0.012 * q, 1.13 + 0.014 * k, 0.17], [-0.25 + 0.10 * q, 0.92, -0.32 + 0.10 * k]).elbow(RIGHT, -0.8, -0.7, -0.2).elbow(LEFT, 0.3, -1.0, 0.5).both(1.0, -0.085).grip(1.0, 1.0)
        }
        PitchReady => Pose::stand().root(0.0, -0.03, 0.0).hips(0.0, -0.35, 0.0).chest(0.10, -0.20, 0.0).head(0.03, 0.52, 0.0).foot(LEFT, [0.11, 0.0, 0.05], [0.0, -0.1, 0.0]).foot(RIGHT, [-0.09, 0.0, -0.05], [0.0, -0.7, 0.0])
            .r([0.00, 0.99 + 0.008 * s(0.42), 0.30], [0.5, 0.7, 0.3]).rp(0.6, 0.0, 0.1).elbow(RIGHT, -0.9, -0.7, -0.2).l([0.075, 1.00 + 0.008 * s(0.42), 0.34], [-0.3, 0.9, 0.2]).lp(-0.7, 0.0, -0.4).elbow(LEFT, 0.9, -0.7, -0.2).grip(0.45, 0.85),
        FieldReady => Pose::stand().root(0.0, -0.20 + 0.01 * s(0.9), -0.05).chest(0.62, 0.0, 0.0).head(-0.48, 0.10 * drift(t, 3.0), 0.0).foot(LEFT, [0.23, 0.0, 0.04], [0.15, 0.25, 0.0]).foot(RIGHT, [-0.23, 0.0, -0.02], [0.15, -0.25, 0.0])
            .r([-0.20, 0.58, 0.34], [0.5, 0.0, 0.8]).rp(0.3, 0.1, 0.9).l([0.17, 0.54, 0.40], [-0.5, 0.0, 0.8]).lp(0.0, 0.3, 1.0).grip(0.25, 0.3),
        // ------------------------------------------------------------ Boxeo
        BoxGuard | BoxCover => {
            let (b, w) = (hop(1.7), s(0.85));
            let l = c.lean;
            let close = if anim == BoxCover { 1.0 } else { 0.0 };
            let mut p = Pose::stand().root(-0.13 * l.x + 0.015 * w, -0.08 + 0.022 * b - 0.05 * close - 0.10 * l.length().min(1.0), 0.04 * l.y).hips(0.0, -0.38, 0.0).chest(0.17 + 0.20 * close + 0.25 * l.y, -0.10 - 0.25 * l.x, 0.42 * l.x + 0.03 * w).head(-0.06 + 0.10 * close, 0.40 + 0.2 * l.x, -0.12 * l.x)
                .foot(LEFT, [0.13, 0.0, 0.17], [0.18, -0.10, 0.0]).foot(RIGHT, [-0.13, 0.0, -0.15], [0.40, -0.60, 0.0]);
            let near = |a: f32, b: f32| a + (b - a) * close;
            let set = |i: usize, at: Vec3, tool: Vec3, palm: Vec3| (i, at, tool, palm);
            for (i, at, tool, palm) in [
                set(LEFT, v(near(0.10, 0.10), near(0.20, 0.30), near(0.33, 0.23)), v(-0.55, 0.20, -0.80), v(-0.8, 0.0, 0.5)),
                set(RIGHT, v(near(-0.09, -0.10), near(0.17, 0.30), near(0.25, 0.23)), v(0.55, 0.20, -0.80), v(0.8, 0.0, 0.5)),
            ] {
                p.hands[i] = at + v(0.0, 0.010 * w * side(i), 0.0);
                p.tools[i] = tool.normalize();
                p.palms[i] = palm;
                p.elbows[i] = v(side(i) * 0.55, -1.0, 0.15);
            }
            p.grip(1.0, 1.0)
        }
        Down => {
            // Tumbado en la lona, boca arriba.
            let b = s(0.3);
            Pose::stand().root(0.0, -0.625, -0.10).body(-1.50, 0.0, 0.0).chest(0.05 + 0.02 * b, 0.0, 0.0).head(0.05, 0.35, 0.0)
                .foot(LEFT, [0.19, -0.59, 0.04], [0.5, 0.5, 0.0]).foot(RIGHT, [-0.16, -0.40, 0.03], [0.9, -0.3, 0.0])
                .hand_in(LEFT, v(0.52, -0.05, -0.03), v(0.1, 1.0, 0.1), v(0.0, 0.0, 1.0)).hand_in(RIGHT, v(-0.46, 0.18, -0.03), v(0.1, 1.0, 0.1), v(0.0, 0.0, 1.0)).grip(0.7, 0.7)
        }
        // ------------------------------------------------------------ Agua, ruta y aire
        Canoe => paddler(c, t),
        Board => {
            // De lado sobre la tabla: avanza hacia su izquierda y tira de la cuerda.
            let l = c.lean;
            let b = 0.012 * s(1.9);
            // Los talones o las puntas, según hacia dónde cruce.
            Pose::stand().root(-0.10 - 0.02 * l.y, -0.17 - 0.05 * l.x.abs() + b, -0.10 * l.x).hips(0.0, 0.45, 0.10).chest(0.20 + 0.10 * l.x, 0.30, 0.12).head(-0.12, 0.72, -0.05)
                .foot(LEFT, [0.25, 0.0, 0.0], [0.24 * l.x, 0.32, 0.0]).foot(RIGHT, [-0.25, 0.0, 0.0], [0.24 * l.x, -0.18, 0.0]).knee(LEFT, 0.0, 0.0, 0.3).knee(RIGHT, 0.0, 0.0, 0.3)
                .r([0.20, 0.94 + b, 0.22], [0.0, 0.05, 1.0]).rp(0.0, -1.0, 0.0).elbow(RIGHT, -0.7, -0.9, 0.0).elbow(LEFT, 0.1, -1.0, -0.4).both(1.0, 0.13).grip(1.0, 1.0)
        }
        WaterScooter => {
            let l = c.lean;
            let b = 0.012 * s(2.3) + 0.008 * s(3.7);
            let mut p = sit(Pose::stand(), seat::SCOOTER_SEAT).chest(0.36 + 0.10 * l.y, -0.10 * l.x, 0.16 * l.x).hips(0.05, 0.0, 0.10 * l.x).head(-0.26, -0.18 * l.x, -0.12 * l.x);
            p.root += v(-0.05 * l.x, b, 0.0);
            for i in 0..2 {
                p = p.foot(i, on(seat::SCOOTER_FEET, i).into(), [0.0, side(i) * 0.25, 0.0]).knee(i, side(i) * 0.45, 0.0, 0.0);
                // El manillar gira con el cuerpo.
                let bar = Quat::from_rotation_y(-0.35 * l.x) * v(side(i) * seat::SCOOTER_BARS.x, 0.0, 0.0) + seat::SCOOTER_BARS.with_x(0.0);
                p = p.hand(i, m(bar), v(-side(i), 0.0, -0.12)).palm(i, v(0.0, -1.0, 0.35)).elbow(i, side(i) * 0.9, -0.7, -0.3);
            }
            p.grip(0.95, 0.95)
        }
        Bike | BikeStand => {
            let l = c.lean;
            let up = if anim == BikeStand { 1.0 } else { 0.0 };
            let sway = (c.crank).sin() * (0.02 + 0.055 * up);
            let saddle = v(0.0, seat::bike_saddle(c.scale), seat::BIKE_SADDLE_Z);
            let mut p = sit(Pose::stand(), saddle).hips(0.42 - 0.12 * up, 0.0, 0.03 * c.crank.cos()).chest(0.42 + 0.06 * up, 0.0, -0.6 * sway).head(-0.62 + 0.1 * up, 0.08 * l.x, -0.12 * l.x);
            p.root += v(sway + 0.02 * l.x, 0.10 * up + 0.012 * (2.0 * c.crank).cos() * up, 0.17 * up);
            for i in 0..2 {
                let a = c.crank + if i == RIGHT { 0.0 } else { PI };
                let pedal = seat::BIKE_CRANK + v(side(i) * seat::BIKE_PEDAL_X, seat::BIKE_ARM * a.cos() + 0.018, seat::BIKE_ARM * a.sin() - 0.055);
                p = p.foot(i, m(pedal).into(), [0.22 - 0.22 * (a - 0.5).cos(), side(i) * 0.04, 0.0]).knee(i, side(i) * 0.05, 0.0, 0.0);
                let bar = m(seat::BIKE_BARS * v(side(i), 1.0, 1.0));
                p = p.hand(i, bar, v(-side(i) * 0.75, 0.10, 0.65)).palm(i, v(-side(i) * 0.15, -1.0, 0.1)).elbow(i, side(i) * 0.75, -0.6, -0.5);
            }
            p.grip(0.9, 0.9)
        }
        Freefall => {
            // Boca abajo, en equilibrio: brazos y piernas flexionados.
            let l = c.lean;
            let (a, b) = (0.02 * s(1.9) + 0.012 * s(3.1), 0.02 * s(2.3 + 0.1));
            let back = (-l.y).max(0.0);
            let dive = l.y.max(0.0);
            Pose::stand().body(1.42 + 0.35 * dive - 0.25 * back, 0.0, 0.30 * l.x).chest(-0.22 - 0.10 * back + 0.10 * dive, 0.0, 0.12 * l.x).head(-0.42 + 0.2 * dive, 0.0, 0.0).root(0.0, 0.0, 0.0)
                .foot(LEFT, [0.24 - 0.10 * dive, 0.17 + a - 0.12 * dive, -0.24 + 0.14 * dive], [0.9, 0.1, 0.0]).foot(RIGHT, [-0.24 + 0.10 * dive, 0.17 + b - 0.12 * dive, -0.24 + 0.14 * dive], [0.9, -0.1, 0.0])
                .hand_in(LEFT, v(0.47 - 0.17 * dive, 0.22 - 0.50 * dive - 0.08 * l.x + a, 0.05 - 0.10 * dive), v(-0.3, 0.9, 0.0), v(0.0, -0.1, 1.0)).hand_in(RIGHT, v(-0.47 + 0.17 * dive, 0.22 - 0.50 * dive + 0.08 * l.x + b, 0.05 - 0.10 * dive), v(0.3, 0.9, 0.0), v(0.0, -0.1, 1.0))
                .elbow(LEFT, 0.3, -1.0, -0.2).elbow(RIGHT, -0.3, -1.0, -0.2).grip(0.06, 0.06)
        }
        Canopy => {
            let l = c.lean;
            let k = s(0.35);
            let mut p = Pose::stand().root(0.0, 0.0, 0.0).body(-0.05 + 0.05 * k - 0.12 * l.y, 0.0, 0.10 * l.x).chest(-0.02, 0.0, 0.0).head(0.10, -0.25 * l.x, 0.0)
                .foot(LEFT, [0.11, 0.09, 0.10 + 0.03 * k], [0.55, 0.12, 0.0]).foot(RIGHT, [-0.11, 0.12, 0.05 - 0.03 * k], [0.6, -0.12, 0.0]);
            for i in 0..2 {
                // Tirar de un mando baja esa mano.
                let pull = (0.05 + 0.24 * (-side(i) * l.x).max(0.0) + 0.24 * (-l.y).max(0.0)).min(0.32);
                p = p.hand(i, m(seat::TOGGLES * v(side(i), 1.0, 1.0)) - v(0.0, pull, 0.0), v(-side(i), 0.1, 0.2)).palm(i, v(0.0, -0.2, 1.0)).elbow(i, side(i), -0.5, -0.1);
            }
            p.grip(1.0, 1.0)
        }
        Pilot => {
            let l = c.lean;
            let mut p = sit(Pose::stand(), seat::PLANE_SEAT).chest(-0.04, 0.0, 0.07 * l.x + 0.01 * s(1.3)).head(-0.02 - 0.08 * l.y, -0.25 * l.x, 0.10 * l.x);
            for i in 0..2 {
                p = p.foot(i, on(seat::PLANE_FEET, i).into(), [-0.45 - 0.12 * side(i) * l.x, side(i) * 0.08, 0.0]).knee(i, side(i) * 0.15, 0.4, 0.0);
            }
            let stick = m(seat::PLANE_STICK) + v(-0.09 * l.x, 0.0, 0.06 * l.y);
            p.hand(RIGHT, stick, v(-0.10 * l.x, 1.0, 0.15 * l.y)).palm(RIGHT, v(0.8, 0.0, 0.4)).elbow(RIGHT, -0.8, -0.9, -0.3).hand(LEFT, stick - Vec3::Y * 0.085 / c.scale, v(-0.10 * l.x, 1.0, 0.15 * l.y)).palm(LEFT, v(-0.8, 0.0, 0.4)).elbow(LEFT, 0.8, -0.9, -0.3).grip(0.95, 0.95)
        }
        Float => {
            // En el agua hasta el pecho, sin perder la sonrisa.
            let k = s(0.7);
            Pose::stand().root(0.0, -0.55 + 0.025 * s(0.5), 0.0).body(0.12, 0.0, 0.0).head(-0.10, 0.15 * drift(t, 1.0), 0.0)
                .foot(LEFT, [0.14, -0.45 + 0.05 * k, 0.12 * k], [0.6, 0.1, 0.0]).foot(RIGHT, [-0.14, -0.45 - 0.05 * k, -0.12 * k], [0.6, -0.1, 0.0])
                .hand_in(LEFT, v(0.40 + 0.06 * co(0.7), -0.10, 0.24 + 0.09 * k), v(-0.3, 0.0, 1.0), v(0.0, -1.0, 0.2)).hand_in(RIGHT, v(-0.40 - 0.06 * co(0.7), -0.10, 0.24 + 0.09 * k), v(0.3, 0.0, 1.0), v(0.0, -1.0, 0.2)).grip(0.05, 0.05)
        }
    }
}

impl Pose {
    /// Abre los pies sin tocar lo demás.
    fn stance_keep(self, w: f32) -> Self {
        self.stance(w, 0.0)
    }

    /// Mano `i` directamente en el marco de los hombros.
    pub fn hand_in(mut self, i: usize, at: Vec3, tool: Vec3, palm: Vec3) -> Self {
        (self.hands[i], self.tools[i], self.palms[i]) = (at, tool.normalize(), palm.normalize());
        self
    }
}

/// Las ocho direcciones de la rosa, desde arriba y en el sentido del reloj **para quien mira al
/// avatar por la espalda**: 0 arriba, 2 a su derecha, 4 abajo, 6 a su izquierda.
pub fn compass(k: u8) -> Vec2 {
    let a = k as f32 * PI / 4.0;
    Vec2::new(-a.sin(), a.cos())
}

fn duelist(c: &Ctx, t: f32) -> Pose {
    let b = (t * 0.8 * PI).sin().abs();
    let l = c.lean;
    Pose::stand().root(-0.08 * l.x, -0.10 + 0.012 * b, 0.02 + 0.05 * l.y).hips(0.0, 0.42, 0.0).chest(0.12 + 0.1 * l.y, 0.05, 0.12 * l.x).head(-0.04, -0.40, 0.0).foot(LEFT, [0.13, 0.0, -0.17], [0.25, 0.95, 0.0]).foot(RIGHT, [-0.10, 0.0, 0.17], [0.0, 0.05, 0.0])
}

/// Colocación ante la bola de golf, que queda delante de los pies; el hoyo, a su izquierda.
fn address(t: f32, putt: bool) -> Pose {
    let w = (t * 0.55 * TAU).sin();
    let look = (((t * 0.21 * TAU).sin() - 0.55) * 5.0).clamp(0.0, 1.0);
    let look = look * look * (3.0 - 2.0 * look);
    let bend = if putt { 0.62 } else { 0.50 };
    let p = Pose::stand().root(0.0, -0.055, -0.075).chest(bend, 0.0, 0.0).head(0.16 - 0.35 * look, 1.05 * look, -0.25 * look).foot(LEFT, [if putt { 0.13 } else { 0.17 }, 0.0, 0.0], [0.0, 0.22, 0.0]).foot(RIGHT, [if putt { -0.13 } else { -0.17 }, 0.0, 0.0], [0.0, -0.12, 0.0]);
    let ball = golf_ball(putt);
    let hands = golf_hands(putt) + v(0.010 * w, 0.0, 0.0);
    let p = p.hand(RIGHT, hands, ball - hands);
    p.elbow(RIGHT, -0.3, -0.5, -1.0).elbow(LEFT, 0.3, -0.5, -1.0).both(1.0, -0.075).grip(1.0, 1.0)
}

pub fn golf_hands(putt: bool) -> Vec3 {
    if putt { v(0.01, 0.60, 0.29) } else { v(0.02, 0.615, 0.265) }
}

/// Sitio de la bola de golf respecto a quien va a golpear, con el avatar mirando hacia ella.
/// Hay que multiplicarlo por la escala del avatar.
pub fn golf_ball(putt: bool) -> Vec3 {
    if putt { v(0.03, 0.03, 0.50) } else { v(0.03, 0.03, 0.68) }
}

/// De perfil a la diana y tensando `draw`. Devuelve también hacia dónde sale la flecha.
pub fn archer(base: Pose, draw: f32, aim: Vec2) -> (Pose, Vec3) {
    let ready = (draw * 5.0).clamp(0.0, 1.0);
    let ready = ready * ready * (3.0 - 2.0 * ready);
    let up = aim.y;
    let mut p = base;
    p.root = p.root * 0.5 + v(0.0, -0.01, 0.0);
    p = p.hips(0.0, -1.10, 0.0).chest(0.0, -0.47, 0.35 * up).head(0.02 - 0.75 * up, 1.36, 0.06).foot(LEFT, [0.02, 0.0, 0.16], [0.0, -1.10, 0.0]).foot(RIGHT, [-0.02, 0.0, -0.16], [0.0, -1.45, 0.0]);
    // En el marco del tronco, la diana queda a +X.
    let tilt = Quat::from_rotation_z(up * 0.65);
    let dir = tilt * Vec3::X;
    let k = draw.clamp(0.0, 1.0);
    let bow = tilt * v(0.615, 0.085, 0.135);
    let nock = bow - dir * (0.17 + 0.405 * k);
    let low = v(0.40, -0.30, 0.22);
    p.hands[LEFT] = low.lerp(bow, ready);
    p.tools[LEFT] = v(0.35, 0.8, 0.5).normalize().lerp(tilt * v(0.0, 1.0, 0.12), ready).normalize();
    p.palms[LEFT] = Vec3::ZERO.lerp(tilt * v(1.0, 0.0, 0.0), ready);
    p.elbows[LEFT] = v(0.1, -1.0, -0.6);
    p.hands[RIGHT] = v(0.20, -0.30, 0.24).lerp(nock - dir * 0.02, ready);
    p.tools[RIGHT] = v(0.4, 0.75, 0.3).normalize().lerp(tilt * v(0.1, 1.0, 0.0), ready).normalize();
    p.palms[RIGHT] = Vec3::ZERO.lerp(tilt * v(-0.35, 0.0, -0.9), ready);
    p.elbows[RIGHT] = v(-0.9, 0.12, 0.25);
    (p.grip(0.9, 0.62 * ready.max(0.4)), dir)
}

/// Sentado en la piragua con la pala de dos hojas cruzada por delante.
pub fn paddler(c: &Ctx, t: f32) -> Pose {
    let m = |p: Vec3| p / c.scale;
    let a = m(seat::CANOE_SEAT) + v(0.0, 0.075 - HIP, 0.0);
    let b = 0.008 * (t * 0.45 * TAU).sin();
    let mut p = Pose::stand().root(a.x - 0.02 * c.lean.x, a.y, a.z).chest(0.16, 0.0, 0.10 * c.lean.x).head(-0.06, 0.0, -0.05 * c.lean.x);
    for i in 0..2 {
        p = p.foot(i, (m(seat::CANOE_FEET * v(side(i), 1.0, 1.0))).into(), [-0.75, side(i) * 0.12, 0.0]).knee(i, side(i) * 0.25, 1.0, 0.0);
    }
    let y = p.shoulders().translation.y;
    p.r([-0.23, y - 0.21 + b, 0.27], [1.0, 0.0, 0.0]).rp(0.0, -0.9, 0.4).elbow(RIGHT, -0.8, -0.9, -0.2).elbow(LEFT, 0.8, -0.9, -0.2).both(1.0, PADDLE_GRIP).grip(0.95, 0.95)
}

/// Separación de las manos en la pala.
pub const PADDLE_GRIP: f32 = 0.46;
