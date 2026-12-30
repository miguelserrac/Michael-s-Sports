//! La demostración del tutorial: un avatar repite el gesto en bucle y, a su lado, un móvil enorme
//! enseña a la vez cómo se mueve el de verdad y cuándo se toca. Se dibuja aparte, en una imagen
//! transparente que la interfaz pone sobre la sede.
//!
//! Cada gesto es una función pura del tiempo (`frame`) y unos golpes con su instante (`cues`): los
//! tres pasos de la ficha duran lo mismo y van al compás.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::camera::RenderTarget;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;

use crate::avatar::spec::SKINS;
use crate::avatar::{Action, Anim, AvatarAnim, AvatarSpec, Limb, Target};
use crate::gear::{self, LEFT, Look, Piece, RIGHT, Ride, Skin};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Gesture, Side};
use crate::play::Ttl;
use crate::play::movers::Debris;
use crate::textures::Tex;
use crate::ui::scenery::SceneRoot;

/// Lo que dura el bucle y cada uno de sus tres pasos.
pub const LOOP: f32 = 10.0;
const STEP: f32 = LOOP / 3.0;
/// Instante en que sale lo que se lanza al soltar el botón.
const HIT: f32 = 7.4;
/// Lo que tarda un golpe desde que arranca.
const LEAD: f32 = 0.42;

/// Forma de jugar que se enseña.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum How {
    #[default]
    Sensors,
    Touch,
}

/// El paso que toca, de 0 a 2.
pub fn step(t: f32) -> usize {
    ((t.rem_euclid(LOOP) / STEP) as usize).min(2)
}

fn ramp(a: f32, b: f32, t: f32) -> f32 {
    let k = ((t - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Lo que hay en un instante del bucle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub base: Anim,
    /// Botón pulsado.
    pub grip: bool,
    /// Brazo atrás, palo arriba, cuerda tensa…
    pub draw: Option<f32>,
    /// Inclinación, como en `Control::lean`.
    pub lean: Vec2,
    /// Dedo en la pantalla, de −1 a 1 en cada eje, y si la toca.
    pub finger: Vec2,
    pub down: bool,
}

/// Golpes del bucle, con su instante.
pub fn cues(g: Gesture) -> &'static [(f32, Action)] {
    use Action::*;
    use Side::*;
    match g {
        Gesture::Bowl => &[(HIT, Bowl)],
        Gesture::Bow => &[(HIT, Loose)],
        Gesture::Disc => &[(HIT, DiscThrow)],
        Gesture::Hoop => &[(HIT, JumpShot)],
        Gesture::Pitch => &[(HIT, Pitch)],
        Gesture::Golf => &[(HIT, GolfSwing)],
        Gesture::Racket => &[(5.0, Forehand), (8.3, Backhand)],
        Gesture::Paddle => &[(4.2, PaddleForehand), (5.6, PaddleBackhand), (8.0, PaddleForehand)],
        Gesture::Bat => &[(5.2, BatSwing), (8.4, BatSwing)],
        Gesture::Blade => &[(1.6, Cut(2)), (2.8, Cut(6)), (8.6, Cut(4))],
        Gesture::Punch => &[(1.0, Jab(Left)), (1.8, Jab(Right)), (2.6, Jab(Left))],
        Gesture::Canoe => &[(0.9, Paddle(Left)), (2.1, Paddle(Right)), (3.9, Paddle(Left)), (5.0, Paddle(Right)), (6.1, Paddle(Left)), (7.5, Paddle(Right)), (8.6, Paddle(Right))],
        Gesture::Board => &[(5.2, BoardJump)],
        Gesture::Handlebar | Gesture::Pedal | Gesture::FlyBody | Gesture::FlyPlane => &[],
    }
}

/// Lo que se carga antes de soltar.
fn winding(g: Gesture) -> Option<Action> {
    (g.releases() || g == Gesture::Golf).then(|| cues(g)[0].1)
}

/// Vaivén de un lado a otro, de −1 a 1.
fn sway(t: f32, secs: f32) -> f32 {
    (t / secs * TAU).sin()
}

pub fn frame(g: Gesture, how: How, t: f32) -> Frame {
    let mut f = Frame { base: Anim::Idle, grip: false, draw: None, lean: Vec2::ZERO, finger: Vec2::new(0.0, -0.15), down: false };
    // Trazo rápido que acaba justo en el golpe.
    let flick = |at: f32| (t > at - 0.42 && t < at + 0.05).then(|| ramp(at - 0.36, at, t));
    if winding(g).is_some() {
        f.base = match g {
            Gesture::Bowl => Anim::BowlReady,
            Gesture::Bow => Anim::BowReady,
            Gesture::Disc => Anim::DiscReady,
            Gesture::Hoop => Anim::HoldBall,
            Gesture::Pitch => Anim::PitchReady,
            _ if t < HIT + 0.2 => Anim::GolfReady,
            _ => Anim::GolfWatch,
        };
        f.grip = g != Gesture::Golf && (0.9..HIT).contains(&t);
        // El brazo va atrás en el segundo paso y espera al tercero.
        f.draw = (t < HIT - LEAD && t > 3.0).then(|| ramp(STEP, 5.3, t));
        let back = ramp(STEP, 5.3, t);
        f.down = (0.9..HIT + 0.02).contains(&t);
        f.finger = match g {
            // Como un tirachinas: se arrastra hacia abajo y se suelta.
            Gesture::Bow | Gesture::Golf => Vec2::new(if g == Gesture::Bow { 0.10 * sway(t, 1.7) * back } else { 0.0 }, 0.15 - 0.85 * back),
            _ => {
                let go = ramp(HIT - 0.34, HIT, t);
                Vec2::new(0.34 * (go * PI).sin() + 0.10 * go, -0.15 - 0.45 * back + 1.35 * go)
            }
        };
        return f;
    }
    match g {
        Gesture::Racket | Gesture::Paddle | Gesture::Bat => {
            f.base = match g { Gesture::Racket => Anim::TennisReady, Gesture::Paddle => Anim::PaddleReady, _ => Anim::BatReady };
            for (k, (at, _)) in cues(g).iter().enumerate() {
                if let Some(k_) = flick(*at) {
                    let s = if k % 2 == 0 { 1.0 } else { -1.0 };
                    (f.down, f.finger) = (true, Vec2::new(s * (0.55 - 0.9 * k_), -0.45 + 0.95 * k_));
                }
            }
        }
        Gesture::Blade => {
            f.base = if (4.0..7.4).contains(&t) { Anim::SwordBlock(0) } else { Anim::SwordGuard };
            f.grip = (4.0..7.4).contains(&t);
            f.down = f.grip;
            for (at, a) in cues(g) {
                if let (Some(k), Action::Cut(d)) = (flick(*at), a) {
                    let way = Vec2::from_angle(FRAC_PI_2 - f32::from(*d) * PI / 4.0);
                    (f.down, f.finger) = (true, way * (1.3 * k - 0.65));
                }
            }
        }
        Gesture::Punch => {
            f.base = if t > 2.0 * STEP + 0.2 && t < 9.4 { Anim::BoxCover } else { Anim::BoxGuard };
            f.grip = f.base == Anim::BoxCover;
            f.down = f.grip;
            if (STEP + 0.2..2.0 * STEP).contains(&t) {
                f.lean.x = sway(t - STEP - 0.2, STEP - 0.2);
                (f.down, f.finger) = (true, Vec2::new(0.55 * f.lean.x, -0.1));
            }
            for (at, a) in cues(g) {
                if let (Some(_), Action::Jab(s)) = (flick(*at), a) {
                    (f.down, f.finger) = (t > at - 0.2, Vec2::new(0.5 * s.sign(), -0.62));
                }
            }
        }
        Gesture::Canoe => {
            f.base = Anim::Canoe;
            for (at, a) in cues(g) {
                if let (Some(_), Action::Paddle(s)) = (flick(*at), a) {
                    (f.down, f.finger) = (t > at - 0.25, Vec2::new(0.5 * s.sign(), -0.3));
                }
            }
        }
        Gesture::Board => {
            f.base = Anim::Board;
            let calm = 1.0 - ramp(4.2, 4.9, t) + ramp(7.0, 7.8, t);
            f.lean.x = 0.9 * sway(t, 2.9) * calm.clamp(0.0, 1.0);
            (f.down, f.finger) = (true, Vec2::new(0.6 * f.lean.x, -0.55));
            if (4.4..5.6).contains(&t) {
                (f.down, f.finger) = ((4.95..5.3).contains(&t), Vec2::new(0.45, 0.35));
            }
        }
        Gesture::Handlebar => {
            f.base = Anim::WaterScooter;
            f.lean.x = 0.9 * if t < STEP { sway(t, STEP) } else if t < 2.0 * STEP { 0.0 } else { sway(t - 2.0 * STEP, STEP / 1.5) };
            f.grip = t > STEP + 0.3;
            f.down = true;
            f.finger = if t < STEP { Vec2::new(0.6 * f.lean.x, 0.2) } else { Vec2::new(0.45, -0.6) };
        }
        Gesture::Pedal => {
            f.base = Anim::Bike;
            f.lean.x = if t < 2.0 * STEP { 0.30 * sway(t, 1.1) } else { 0.8 * sway(t - 2.0 * STEP, STEP) };
            let beat = sway(t, 1.1);
            (f.down, f.finger) = (beat.abs() > 0.4, Vec2::new(0.5 * beat.signum(), -0.3));
        }
        Gesture::FlyBody => {
            f.base = if t > 7.2 { Anim::Canopy } else { Anim::Freefall };
            f.lean = Vec2::new(0.9 * sway(t, STEP), 0.6 * sway(t + 0.8, 5.0)) * (1.0 - 0.5 * ramp(7.0, 7.6, t));
            f.grip = (7.0..7.4).contains(&t);
            (f.down, f.finger) = if (6.7..7.9).contains(&t) { (f.grip, Vec2::new(0.45, 0.45)) } else { (true, f.lean * 0.5 + Vec2::NEG_Y * 0.3) };
        }
        _ => {
            f.lean = Vec2::new(0.9 * sway(t, STEP), 0.55 * sway(t + 0.8, 5.0));
            f.grip = t > STEP + 0.2 && t < 2.0 * STEP;
            // Con el dedo, hacia arriba es subir: el morro va al revés que al inclinar el móvil.
            let tip = if how == How::Touch { Vec2::new(f.lean.x, -f.lean.y) } else { f.lean };
            (f.down, f.finger) = (true, tip * 0.5 + Vec2::NEG_Y * 0.3);
        }
    }
    if how == How::Sensors && !f.grip {
        f.down = false;
    }
    f
}

/// Rótulo de lo que hay que hacer en este instante.
pub fn note(g: Gesture, how: How, t: f32) -> &'static str {
    let f = frame(g, how, t);
    if g.releases() {
        return match t {
            t if t < 0.9 => "Prepárate",
            t if t < STEP => if how == How::Touch { "Pon el dedo" } else { "Mantén el botón" },
            t if t < HIT - LEAD => match (how, g) {
                (_, Gesture::Bow) => "Tensa y apunta",
                (How::Touch, _) => "Sin levantar el dedo",
                (_, Gesture::Hoop) => "Coge impulso",
                _ => "Brazo atrás",
            },
            t if t < HIT + 1.2 => if how == How::Touch { "¡Desliza y levanta!" } else { "¡Suelta el botón!" },
            _ => "¡Así!",
        };
    }
    let striking = cues(g).iter().any(|c| t > c.0 - 0.7 && t < c.0 + 0.5);
    match g {
        Gesture::Golf => match t {
            t if t < STEP => "Prepárate",
            t if t < HIT - LEAD => "Atrás: más fuerza",
            t if t < HIT + 1.2 => "¡Golpea!",
            _ => "¡Así!",
        },
        Gesture::Blade | Gesture::Punch if f.grip => if how == How::Touch { "Mantén para cubrirte" } else { "Mantén el botón" },
        Gesture::Punch if f.lean.x != 0.0 => "Esquiva",
        Gesture::Canoe if t > 2.0 * STEP => "Dos del mismo lado: giras",
        Gesture::Canoe => if f.down || striking { "¡Rema!" } else { "A un lado y al otro" },
        Gesture::Board => if striking { "¡Salta!" } else { "Inclina" },
        Gesture::Handlebar => if f.grip { "Mantén el gas" } else { "Gira" },
        Gesture::Pedal => if t < 2.0 * STEP { "Uno, dos, uno, dos…" } else { "Inclina para girar" },
        Gesture::FlyBody => if t > 7.0 { "¡Abre el paracaídas!" } else { "Inclina" },
        Gesture::FlyPlane => if f.grip { "Mantén para acelerar" } else { "Inclina" },
        _ => if striking { if how == How::Touch { "¡Desliza!" } else { "¡Golpea!" } } else { "Espera la bola" },
    }
}

/// Cómo se coloca el móvil enorme cuando se juega con el movimiento.
#[derive(Clone, Copy, PartialEq)]
enum Hold {
    /// Copia al que lleva en la mano.
    Hand,
    /// Apaisado, como un manillar, entre las dos manos.
    Wheel,
    /// Tumbado, con la pantalla hacia arriba.
    Flat,
}

fn holding(g: Gesture) -> Hold {
    match g {
        Gesture::Handlebar | Gesture::Pedal => Hold::Wheel,
        Gesture::FlyBody | Gesture::FlyPlane | Gesture::Board => Hold::Flat,
        _ => Hold::Hand,
    }
}

/// El móvil tiene la pantalla hacia +X y el largo en +Y: así queda con la pantalla hacia `face` y
/// el largo hacia `long`.
fn laid(face: Vec3, long: Vec3) -> Quat {
    let y = long.normalize();
    let x = (face - y * face.dot(y)).normalize();
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

/// Giro del móvil para una inclinación, en el marco de quien lo lleva (que mira hacia +Z).
fn tilt(hold: Hold, lean: Vec2) -> Quat {
    match hold {
        // La izquierda de quien lo lleva es +X.
        Hold::Wheel => Quat::from_rotation_z(0.75 * lean.x) * laid(Vec3::new(0.0, 0.62, -1.0), Vec3::X),
        _ => Quat::from_rotation_z(0.60 * lean.x) * Quat::from_rotation_x(0.45 * lean.y) * laid(Vec3::Y, Vec3::Z),
    }
}

/// Una clase en marcha.
#[derive(Component)]
pub struct Demo {
    pub gesture: Gesture,
    pub how: How,
    pub clock: f32,
    /// Vueltas completas.
    pub laps: usize,
    /// Siguiente golpe de la lista.
    next: usize,
    avatar: Entity,
    yaw: f32,
    /// El móvil enorme, el dedo que lo toca y el pequeño, en la mano.
    big: Entity,
    finger: Entity,
    small: Option<Entity>,
    ride: Option<Entity>,
    /// Avioneta en miniatura que hace lo mismo que el móvil.
    toy: Option<Entity>,
    /// Lo que sale volando, ya en la mano.
    loose: Option<(Entity, Piece)>,
    canopy: Option<Entity>,
    look: Look,
}

/// Dónde está el móvil enorme y cuánto se agranda.
pub const BIG: Vec3 = Vec3::new(1.22, 1.30, 0.55);
const ZOOM: f32 = 5.4;

/// Encuadre: ojo, mira y ángulo.
pub const VIEW: (Vec3, Vec3, f32) = (Vec3::new(0.22, 1.95, 7.4), Vec3::new(0.22, 0.90, 0.0), 0.335);

/// La avioneta va sobre el móvil o, si se juega con el dedo, a su lado para no taparlo.
fn plane_spot(how: How) -> Transform {
    match how {
        How::Sensors => Transform::from_translation(BIG + Vec3::new(-0.10, 0.42, 0.0)).with_scale(Vec3::splat(0.23)),
        How::Touch => Transform::from_xyz(0.36, 1.72, 0.35).with_scale(Vec3::splat(0.16)),
    }
}

fn throws(g: Gesture) -> Option<Piece> {
    match g {
        Gesture::Bowl => Some(Piece::BowlingBall),
        Gesture::Disc => Some(Piece::Disc),
        Gesture::Hoop => Some(Piece::Basketball),
        Gesture::Pitch => Some(Piece::Baseball),
        _ => None,
    }
}

/// Monta la clase: devuelve su raíz, con todo colgado.
pub fn stage(kit: &mut Kit, g: Gesture, how: How, spec: &AvatarSpec, color: Color, at: Transform) -> Entity {
    let look = Look { color, skin: Skin::Standard };
    let root = kit.root(at);
    let wet = matches!(g, Gesture::Canoe | Gesture::Board | Gesture::Handlebar);
    let floor = kit.cached_kind("peana de clase", usize::from(wet), || {
        let mut m = Geo::new();
        m.tex(Tex::Cloth).cylinder(Vec3::NEG_Y * 0.10, 0.98, 0.10, 0.03, if wet { hex(0x35b8d8) } else { hex(0x58c795) });
        m.tex(Tex::Plain).torus(Vec3::NEG_Y * 0.045, 0.97, 0.030, hex(0xfff6e4));
        m
    });
    let toy_mat = kit.mats.toy.clone();
    let x = -0.55;
    let floor = kit.commands.spawn((Mesh3d(floor), MeshMaterial3d(toy_mat.clone()), Transform::from_xyz(x, 0.0, 0.0))).id();
    // De tres cuartos, con el golpe hacia el móvil. En golf, bate y tabla la jugada va a su izquierda.
    let yaw = match g {
        Gesture::Golf | Gesture::Bat | Gesture::Board => 0.15,
        Gesture::Bow => 0.55,
        Gesture::FlyBody => 0.5,
        _ => 0.80,
    };
    let f = frame(g, how, 0.0);
    let high = if g == Gesture::FlyBody { 0.95 } else { 0.0 };
    let avatar = kit.avatar_playing(spec, Transform::from_xyz(x, high, 0.0).with_rotation(Quat::from_rotation_y(yaw)), f.base, 0.4);
    let hold = holding(g);
    let mut kids = vec![floor, avatar];
    let small = (how == How::Sensors).then(|| {
        if hold == Hold::Hand || matches!(g, Gesture::FlyBody | Gesture::Board) {
            let e = gear::hold(kit, avatar, RIGHT, Piece::Phone, look);
            // Lo que se lanza va a lo largo de la mano; lo que se blande, como un mango.
            if throws(g).is_some() {
                let along = Transform::from_xyz(0.0, 0.0, -0.01).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
                kit.commands.entity(e).insert(Piece::Phone.rest(RIGHT) * along);
            }
            return e;
        }
        // Entre las dos manos, delante del pecho.
        let e = gear::spawn(kit, Piece::Phone, look, Transform::IDENTITY);
        kit.commands.entity(e).insert(ChildOf(avatar));
        e
    });
    let mut loose = None;
    if how == How::Touch {
        let held = match g {
            Gesture::Racket => Some((RIGHT, Piece::Racket)),
            Gesture::Paddle => Some((RIGHT, Piece::Paddle)),
            Gesture::Blade => Some((RIGHT, Piece::Sword)),
            Gesture::Golf => Some((RIGHT, Piece::Iron)),
            Gesture::Bat => Some((RIGHT, Piece::Bat)),
            Gesture::Bow => Some((LEFT, Piece::Bow)),
            Gesture::Canoe => Some((RIGHT, Piece::Oar)),
            Gesture::Board => Some((RIGHT, Piece::TowHandle)),
            _ => None,
        };
        if let Some((hand, p)) = held {
            gear::hold(kit, avatar, hand, p, look);
        }
        loose = throws(g).map(|p| (gear::hold(kit, avatar, RIGHT, p, look), p));
    }
    if g == Gesture::Punch {
        gear::wear(kit, avatar, Piece::Headguard, look);
        if how == How::Touch {
            gear::wear(kit, avatar, Piece::BoxingGlove, look);
        }
    }
    if g == Gesture::Board {
        gear::wear(kit, avatar, Piece::Wakeboard, look);
        gear::wear(kit, avatar, Piece::LifeVest, look);
    }
    let canopy = (g == Gesture::FlyBody).then(|| {
        gear::wear(kit, avatar, Piece::Backpack, look);
        gear::wear(kit, avatar, Piece::JumpHelmet, look);
        let c = gear::wear(kit, avatar, Piece::Canopy, look);
        kit.commands.entity(c).insert(Visibility::Hidden);
        c
    });
    let ride = match g {
        Gesture::Canoe => Some(Piece::Canoe),
        Gesture::Handlebar => Some(Piece::Scooter),
        Gesture::Pedal => Some(Piece::Bike),
        _ => None,
    }
    .map(|p| {
        let e = gear::spawn(kit, p, look, Transform::IDENTITY);
        kit.commands.entity(e).insert(ChildOf(avatar));
        if p == Piece::Bike {
            gear::fit_bike(kit, e, avatar);
        }
        e
    });
    let toy = (g == Gesture::FlyPlane).then(|| gear::spawn(kit, Piece::Plane, look, plane_spot(how)));
    kids.extend(toy);

    let big = gear::spawn(kit, Piece::Phone, look, Transform::from_translation(BIG).with_scale(Vec3::splat(ZOOM)));
    let skin = usize::from(spec.skin);
    let tip = kit.cached_kind("dedo de clase", skin, || {
        let c = hex(SKINS[skin]);
        let mut m = Geo::new();
        // La yema en el origen; la mano, hacia abajo y hacia fuera, con los otros dedos recogidos.
        let out = Vec3::new(0.42, -1.0, -0.34).normalize();
        let side = (Vec3::NEG_Z - out * out.dot(Vec3::NEG_Z)).normalize();
        let front = side.cross(out);
        let p = |a: f32, b: f32, f: f32| out * a + side * b + front * f;
        m.tex(Tex::Skin).capsule(p(0.011, 0.0, 0.0), p(0.066, 0.002, 0.0), 0.0102, 0.0122, c);
        m.ellipsoid_res(p(0.092, 0.020, 0.0), Vec3::new(0.022, 0.032, 0.032), c, 18, 12);
        for k in 0..3 {
            let s = 0.020 + 0.018 * k as f32;
            m.capsule(p(0.074 + 0.003 * k as f32, s, 0.010), p(0.080 + 0.003 * k as f32, s, -0.014), 0.0112, 0.0105, darken(c, 0.04));
        }
        m.capsule(p(0.100, -0.006, -0.010), p(0.066, 0.016, -0.026), 0.0118, 0.0098, c);
        m.capsule(p(0.110, 0.020, 0.0), p(0.150, 0.022, 0.0), 0.021, 0.020, c);
        m.tex(Tex::Cloth).capsule(p(0.152, 0.022, 0.0), p(0.205, 0.024, 0.0), 0.027, 0.030, hex(0xfffaf0));
        m
    });
    let finger = kit.commands.spawn((Mesh3d(tip), MeshMaterial3d(toy_mat), Transform::IDENTITY, ChildOf(big))).id();
    if how == How::Touch {
        kids.push(gear::trail(kit, finger, Vec3::X * 0.004, look));
    }
    // Luz propia: de noche también se tiene que ver.
    kids.push(kit.commands.spawn((PointLight { color: hex(0xfff1dc), intensity: 260_000.0, range: 14.0, shadows_enabled: false, ..default() }, Transform::from_xyz(1.6, 3.6, 4.6))).id());
    kids.push(big);
    kit.adopt(root, &kids);
    kit.commands.entity(root).insert(Demo { gesture: g, how, clock: 0.0, laps: 0, next: 0, avatar, yaw, big, finger, small, ride, toy, loose, canopy, look });
    root
}

/// La cámara que dibuja la clase en `image`, con el fondo transparente.
pub fn camera(kit: &mut Kit, root: Entity, image: Handle<Image>) {
    let (eye, look, fov) = VIEW;
    kit.commands.spawn((
        Camera3d::default(),
        Camera { order: -5, clear_color: ClearColorConfig::Custom(Color::srgba(1.0, 1.0, 1.0, 0.0)), ..default() },
        RenderTarget::Image(image.into()),
        Projection::Perspective(PerspectiveProjection { fov, far: 60.0, ..default() }),
        Tonemapping::None,
        Transform::from_translation(eye).looking_at(look, Vec3::Y),
        ChildOf(root),
    ));
}

pub fn perform(
    mut commands: Commands,
    time: Res<Time>,
    mut demos: Query<&mut Demo>,
    mut avatars: Query<&mut AvatarAnim>,
    mut rides: Query<&mut Ride>,
    mut places: Query<&mut Transform>,
    globals: Query<&GlobalTransform>,
    mut seen: Query<&mut Visibility>,
    mut kit: Kit,
) {
    for mut d in &mut demos {
        d.clock += time.delta_secs();
        if d.clock >= LOOP {
            d.clock -= LOOP;
            (d.next, d.laps) = (0, d.laps + 1);
            // Vuelve a tener en la mano lo que lanzó.
            if let Some(mut v) = d.loose.and_then(|l| seen.get_mut(l.0).ok()) {
                *v = Visibility::Inherited;
            }
        }
        let (g, t) = (d.gesture, d.clock);
        let f = frame(g, d.how, t);
        let Ok(mut a) = avatars.get_mut(d.avatar) else { continue };
        a.play(f.base);
        a.lean = f.lean;
        if let (Some(w), Some(draw)) = (winding(g), f.draw) {
            a.wind(w, draw);
        }
        if let Some((at, action)) = cues(g).get(d.next)
            && t >= at - LEAD
        {
            // Si se entra a mitad de bucle, lo que ya pasó no se repite.
            if t < at + 0.1 {
                a.strike(*action, (at - t).max(0.05));
            }
            d.next += 1;
        }
        if a.struck()
            && let Some((held, piece)) = d.loose
        {
            launch(&mut kit, &d, held, piece, &globals);
            commands.entity(held).insert(Visibility::Hidden);
        }
        if g == Gesture::Pedal {
            a.crank = Some(t / 1.1 * TAU);
        }
        let hold = holding(g);
        if let Some(e) = d.small.filter(|_| hold == Hold::Wheel || g == Gesture::FlyPlane) {
            let at = if hold == Hold::Wheel { Vec3::new(0.0, 1.06, 0.40) } else { Vec3::new(0.0, 1.08, 0.40) };
            if let Ok(mut m) = places.get_mut(e) {
                *m = Transform::from_translation(at).with_rotation(tilt(hold, f.lean));
            }
            // Las manos lo cogen por los extremos.
            for (limb, s) in [(Limb::LeftHand, 1.0f32), (Limb::RightHand, -1.0)] {
                let p = if hold == Hold::Wheel { Vec3::new(-0.012, 0.035 + s * 0.095, 0.0) } else { Vec3::new(-0.012, 0.0, s * 0.055) };
                a.reach(limb, Target::On(e, p));
            }
        }
        if let Some(mut r) = d.ride.and_then(|e| rides.get_mut(e).ok()) {
            (r.steer, r.crank) = (f.lean.x, a.crank_now());
            r.roll = r.crank * 2.0;
        }
        if let Some(mut r) = d.canopy.and_then(|e| rides.get_mut(e).ok()) {
            r.open = ramp(7.2, 8.0, t);
        }
        // El paracaídas, a media escala: el de verdad no cabe.
        if let Some(mut m) = d.canopy.and_then(|e| places.get_mut(e).ok()) {
            m.scale = Vec3::splat(0.42);
        }
        if let Some(mut v) = d.canopy.and_then(|e| seen.get_mut(e).ok()) {
            v.set_if_neq(if t > 7.2 { Visibility::Inherited } else { Visibility::Hidden });
        }
        // El móvil enorme: de cara con el dedo, o igual que el de verdad.
        let ease = 1.0 - (-16.0 * time.delta_secs()).exp();
        let front = Quat::from_rotation_y(-FRAC_PI_2 - 0.22);
        let want = match (d.how, hold) {
            (How::Touch, _) => front,
            (_, Hold::Hand) => d.small.and_then(|e| Some((globals.get(e).ok()?, globals.get(d.avatar).ok()?))).map_or(front, |(g, _)| Quat::from_rotation_x(0.28) * g.rotation()),
            // Hacia el público, para que se vea bien el giro.
            (_, Hold::Wheel) => Quat::from_rotation_z(-0.75 * f.lean.x) * laid(Vec3::new(-0.18, 0.12, 1.0), Vec3::X),
            // Un poco vencido hacia el público: de canto no se vería la pantalla.
            (_, Hold::Flat) => Quat::from_rotation_x(0.55) * Quat::from_rotation_y(d.yaw) * tilt(hold, f.lean),
        };
        if let Ok(mut m) = places.get_mut(d.big) {
            m.rotation = m.rotation.slerp(want, ease);
            // Late al pulsar.
            let k = ZOOM * if f.grip { 1.03 } else { 1.0 };
            m.scale = m.scale.lerp(Vec3::splat(k), ease);
        }
        if let Some(e) = d.toy
            && let Ok(mut m) = places.get_mut(e)
        {
            let q = Quat::from_rotation_y(d.yaw) * Quat::from_rotation_z(0.60 * f.lean.x) * Quat::from_rotation_x(0.45 * f.lean.y);
            m.rotation = m.rotation.slerp(q, ease);
            m.translation.y = plane_spot(d.how).translation.y + 0.03 * (t * 2.0).sin();
        }
        if let Some(mut r) = d.toy.and_then(|e| rides.get_mut(e).ok()) {
            (r.power, r.steer, r.pitch) = (if f.grip { 5.0 } else { 2.2 }, f.lean.x, f.lean.y);
        }
        // El dedo se acerca, toca y se levanta.
        let uses = d.how == How::Touch || g.releases() || matches!(g, Gesture::Blade | Gesture::Punch | Gesture::Handlebar | Gesture::FlyBody | Gesture::FlyPlane);
        if let Ok(mut v) = seen.get_mut(d.finger) {
            v.set_if_neq(if uses { Visibility::Inherited } else { Visibility::Hidden });
        }
        if let Ok(mut m) = places.get_mut(d.finger) {
            let spot = if d.how == How::Touch { f.finger } else { Vec2::new(0.0, -0.155) };
            // Vista de frente, la derecha de la pantalla es −Z.
            let to = Vec3::new(if f.down || f.grip { 0.0092 } else { 0.034 }, 0.035 + spot.y * 0.097, -spot.x * 0.0455);
            let quick = 1.0 - (-28.0 * time.delta_secs()).exp();
            m.translation = m.translation.lerp(to, quick);
        }
    }
}

/// Lo lanzado sale volando y rueda.
fn launch(kit: &mut Kit, d: &Demo, held: Entity, piece: Piece, globals: &Query<&GlobalTransform>) {
    let Ok(at) = globals.get(held) else { return };
    let ahead = globals.get(d.avatar).map_or(Vec3::Z, |g| g.rotation() * Vec3::Z);
    let (speed, up, spin) = match piece {
        Piece::BowlingBall => (4.2, -0.6, 9.0),
        Piece::Basketball => (1.8, 5.2, -5.0),
        Piece::Disc => (5.5, 1.2, 0.0),
        _ => (7.5, 0.8, 12.0),
    };
    let base = globals.get(d.avatar).map_or(0.0, |g| g.translation().y);
    let e = gear::spawn(kit, piece, d.look, Transform::from_translation(at.translation()).with_rotation(at.rotation()));
    let side = ahead.cross(Vec3::Y);
    kit.commands.entity(e).insert((Debris { velocity: ahead * speed + Vec3::Y * up, spin: if piece == Piece::Disc { Vec3::Y * 16.0 } else { -side * spin }, floor: (piece == Piece::BowlingBall).then_some(base + gear::radius::BOWLING) }, Ttl(1.3), SceneRoot));
}

/// Tiras de cada gesto: arriba, con el movimiento; abajo, con el dedo.
#[cfg(test)]
pub fn sheets(s: &mut crate::shots::Studio) {
    for g in Gesture::ALL {
        let name = format!("{g:?}").to_lowercase();
        s.stage(&format!("lesson-{name}"), Vec3::new(0.0, 4.2, 30.0), Vec3::new(0.0, 2.72, 0.0), 0.222, move |kit| {
            let mut v = vec![];
            for (row, how) in [How::Sensors, How::Touch].into_iter().enumerate() {
                for i in 0..4usize {
                    let at = Vec3::new(i as f32 * 2.75 - 4.4, if row == 0 { 2.95 } else { 0.0 }, 0.0);
                    let who = &crate::avatar::spec::presets()[[0, 3, 5, 2][i]];
                    let e = stage(kit, g, how, who, crate::state::PLAYER_COLORS[i], Transform::from_translation(at));
                    // Un segundo antes de la foto: así cada figura llega con su golpe en marcha.
                    let start = [1.6, 4.6, HIT - 0.15, 8.4][i] - 1.0;
                    kit.commands.queue(move |w: &mut World| {
                        let mut d = w.get_mut::<Demo>(e).unwrap();
                        d.clock = start;
                        d.next = cues(g).iter().filter(|c| c.0 < start).count();
                    });
                    v.push(e);
                }
            }
            v
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gesture_has_its_lesson() {
        for g in Gesture::ALL {
            for how in [How::Sensors, How::Touch] {
                let mut notes = std::collections::HashSet::new();
                let mut pressed = false;
                let mut last = frame(g, how, 0.0);
                for i in 0..=1000 {
                    let t = i as f32 / 1000.0 * (LOOP - 1e-3);
                    let f = frame(g, how, t);
                    assert!(f.finger.abs().max_element() <= 0.95, "{g:?}: el dedo se sale de la pantalla en {t}");
                    assert!(f.draw.is_none_or(|d| (0.0..=1.0).contains(&d)) && f.lean.abs().max_element() <= 1.0);
                    assert!(f.lean.distance(last.lean) < 0.12, "{g:?}: tirón en {t}");
                    pressed |= f.down;
                    notes.insert(note(g, how, t));
                    last = f;
                }
                assert!(notes.len() >= 2, "{g:?} no explica nada");
                assert!(how == How::Sensors || pressed, "{g:?}: nadie toca la pantalla");
            }
            let c = cues(g);
            assert!(c.windows(2).all(|w| w[1].0 - w[0].0 > 0.7) && c.iter().all(|c| c.0 - LEAD > 0.0 && c.0 < LOOP - 1.0));
        }
        assert_eq!([0.0, 3.4, 9.99, 10.1].map(step), [0, 1, 2, 0]);
    }

    /// Lo que se lanza se suelta justo cuando se suelta el botón, en el tercer paso.
    #[test]
    fn the_button_is_released_on_the_throw() {
        for g in Gesture::ALL.into_iter().filter(|g| g.releases()) {
            let (before, after) = (frame(g, How::Sensors, HIT - 0.02), frame(g, How::Sensors, HIT + 0.02));
            assert!(before.grip && !after.grip && step(HIT) == 2, "{g:?}");
            assert_eq!(cues(g), [(HIT, cues(g)[0].1)]);
            assert_eq!(note(g, How::Sensors, HIT), "¡Suelta el botón!");
        }
    }

    #[test]
    fn the_phone_lies_as_it_should() {
        let q = laid(Vec3::Y, Vec3::Z);
        assert!((q * Vec3::X).distance(Vec3::Y) < 1e-5 && (q * Vec3::Y).distance(Vec3::Z) < 1e-5);
        // Al inclinar a la derecha (−X para quien mira hacia +Z), baja ese lado.
        let right = tilt(Hold::Flat, Vec2::X) * laid(Vec3::Y, Vec3::Z).inverse() * Vec3::NEG_X;
        assert!(right.y < -0.3, "{right}");
    }
}
