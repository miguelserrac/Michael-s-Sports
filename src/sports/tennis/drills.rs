//! Los tres retos de tenis en pantalla: lleva `machine` a la pista central.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::crowd::Gaze;
use super::doubles::{Grasp, action, behind, facing, hoop, retreat};
use super::machine::{END, Ev, LIVES, MOUTH, Machine, times};
use super::physics::RADIUS;
use super::scene::{self, MARKS, Prop, Streak};
use super::strokes::SWEET;
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::{Anim, AvatarAnim, Target, anim};
use crate::catalog::Sport;
use crate::gear;
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture};
use crate::network::{Haptic, Pad};
use crate::play::hud::{Corner, Piece};
use crate::play::{Actor, Court, ball, crowd::Mood, fx};
use crate::progress::Progress;
use crate::state::*;
use crate::textures::Tex;
use crate::training::Drill;
use crate::ui::scenery::CameraRig;

const SEA: Color = hex(0x1fb5b0);
const REEF: Color = hex(0xff7468);
const PEARL: Color = hex(0xf8f3e8);

/// Bolas devueltas que se ven a la vez.
const RETURNS: usize = 3;
/// La despedida, antes de los resultados.
const FAREWELL: f32 = 2.0;

#[derive(Resource)]
pub struct Gym {
    drill: Drill,
    m: Machine,
    marks: [(Vec3, f32); MARKS],
    next_mark: usize,
    focus: Vec3,
    /// Cuándo escupió la última bola: el cañón recula.
    kick: f32,
    /// Efecto de la zona al acertar.
    flash: f32,
    end: Option<f32>,
    hand: Grasp,
}

/// Lo que se mueve y no sale en los partidos.
#[derive(Component)]
pub enum Bit {
    Return(usize),
    Zone,
    Barrel,
}

pub fn setup(mut kit: Kit, session: Res<Session>, game: Res<crate::play::Match>, lobby: Res<Lobby>, progress: Res<Progress>, mut rig: ResMut<CameraRig>, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>) {
    let Some(d) = game.drill else { return };
    let me = game.relay.now();
    let m = Machine::new(d, session.players[me].spec.scale(), rand::random());
    let root = fx::scene_root(&mut kit);
    let mut kids = vec![];
    scene::people(&mut kit, &mut kids);
    scene::pieces(&mut kit, &mut kids);
    scene::lights(&mut kit, lobby.daytime, &mut kids);
    launcher(&mut kit, &mut kids);
    for k in 0..RETURNS {
        let e = ball::spawn(&mut kit, gear::Piece::TennisBall, gear::Look::plain(scene::BALL), RADIUS, |_| 0.010, &mut kids);
        kit.commands.entity(e).insert(Bit::Return(k));
        kids.push(gear::trail(&mut kit, e, Vec3::ZERO, gear::Look::plain(PLAYER_COLORS[me])));
    }
    if d == Drill::TennisTargets {
        kids.push(zone(&mut kit));
    }
    let mut row = 0;
    for i in 0..session.len() {
        // Quien espera, junto a la pista, a los dos lados y sin tapar.
        let at = if i == me { Vec3::new(m.me.x, 0.0, m.me.y) } else {
            row += 1;
            let side = if row % 2 == 0 { -1.0 } else { 1.0 };
            Vec3::new(side * 7.5, 0.0, 9.6 - 1.25 * ((row - 1) / 2) as f32)
        };
        let yaw = if i == me { PI } else { (-at.x).atan2(-at.z * 0.6) };
        let e = fx::player(&mut kit, &session, i, Transform::from_translation(at).with_rotation(facing(yaw)), if i == me { Anim::TennisReady } else { waiting(i) });
        if i == me {
            gear::hold(&mut kit, e, gear::RIGHT, gear::Piece::Racket, gear::Look::of(PLAYER_COLORS[i], progress.skill(&session.players[i].spec.id, Sport::Tennis)));
        }
        scene::halo(&mut kit, e, i);
        if i != me {
            fx::name_over(&mut kit, e, i, &session, 2.1);
        }
        kids.push(e);
    }
    kit.adopt(root, &kids);
    rig.fly(vec![(MOUTH + Vec3::new(3.4, 1.4, -2.6), Vec3::new(-0.6, 0.9, 4.0), 0.72), (Vec3::new(6.6, 3.4, 6.0), Vec3::new(0.0, 1.0, 1.0), 0.7), behind(END, Vec3::Y, false)], 5.0);
    (gaze.0, mood.0) = (Vec3::Y, 0.0);
    kit.commands.insert_resource(Gym { drill: d, m, marks: [(Vec3::ZERO, -99.0); MARKS], next_mark: 0, focus: Vec3::Y, kick: -9.0, flash: 0.0, end: None, hand: default() });
}

fn waiting(i: usize) -> Anim {
    [Anim::Idle, Anim::Hips, Anim::ArmsCrossed][i % 3]
}

fn launcher(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let [body, gun] = cart(kit);
    kit.commands.entity(body).insert(Transform::from_xyz(MOUTH.x, 0.0, MOUTH.z - 0.55));
    kit.commands.entity(gun).insert((Transform::from_translation(MOUTH - Vec3::Z * 0.4), Bit::Barrel));
    kids.extend([body, gun]);
}

/// La máquina: un carro turquesa con su tolva llena de bolas, y su cañón aparte para que recule.
pub fn cart(kit: &mut Kit) -> [Entity; 2] {
    let body = kit.cached("máquina de bolas", || {
        let v = Vec3::new;
        let mut g = Geo::new();
        g.tex(Tex::Plain).rounded_box(v(0.0, 0.55, 0.0), v(0.42, 0.36, 0.40), 0.09, SEA);
        g.rounded_box(v(0.0, 0.40, 0.405), v(0.30, 0.10, 0.02), 0.02, PEARL);
        g.rounded_box(v(0.0, 0.94, 0.0), v(0.46, 0.05, 0.44), 0.04, REEF);
        for (x, z) in [(-0.40, 0.26), (0.40, 0.26), (-0.40, -0.26), (0.40, -0.26)] {
            g.tex(Tex::Leather).ellipsoid(v(x, 0.15, z), v(0.07, 0.15, 0.15), hex(0x27313d));
        }
        // La tolva: cuatro listones y un montón de bolas.
        for k in [-1.0f32, 1.0] {
            g.tex(Tex::Plain).rounded_box(v(k * 0.40, 1.42, -0.02), v(0.03, 0.16, 0.38), 0.02, PEARL);
            g.rounded_box(v(0.0, 1.42, -0.02 + k * 0.38), v(0.40, 0.16, 0.03), 0.02, PEARL);
        }
        g.tex(Tex::Metal).tube(&[v(-0.3, 0.95, -0.25), v(-0.3, 1.30, -0.25)], 0.03, hex(0x9fb0bf)).tube(&[v(0.3, 0.95, -0.25), v(0.3, 1.30, -0.25)], 0.03, hex(0x9fb0bf));
        for k in 0..26 {
            let (a, r) = (k as f32 * 2.4, 0.31 * ((k % 13) as f32 / 13.0).sqrt());
            g.tex(Tex::Cloth).ellipsoid_res(v(r * a.cos(), 1.50 + 0.07 * (k / 13) as f32, -0.02 + r * a.sin()), Vec3::splat(0.075), scene::BALL, 10, 8);
        }
        g
    });
    let gun = kit.cached("cañón de bolas", || {
        let mut g = Geo::new();
        g.tex(Tex::Plain).tube(&[Vec3::new(0.0, 0.0, -0.45), Vec3::new(0.0, 0.0, 0.22)], 0.13, REEF);
        g.tube(&[Vec3::new(0.0, 0.0, 0.20), Vec3::new(0.0, 0.0, 0.30)], 0.16, PEARL);
        g
    });
    let toy = kit.mats.toy.clone();
    [body, gun].map(|m| kit.commands.spawn((Mesh3d(m), MeshMaterial3d(toy.clone()), Transform::default())).id())
}

/// La zona encendida: tres anillos en el suelo, de radio uno.
fn zone(kit: &mut Kit) -> Entity {
    let mesh = kit.cached("diana de pista", || {
        let mut g = Geo::new();
        for (a, b, c) in [(1.0, 0.86, Color::WHITE), (0.86, 0.60, hex(0xffa23a)), (0.60, 0.34, Color::WHITE), (0.34, 0.0, hex(0xffa23a))] {
            g.lathe(Vec3::ZERO, &[(a, 0.0), (b, 0.0)], 48, c);
        }
        g
    });
    let m = kit.material("diana de pista", Color::WHITE, |_| StandardMaterial { base_color: Color::srgba(1.0, 1.0, 1.0, 0.82), unlit: true, alpha_mode: AlphaMode::Blend, depth_bias: 50.0, ..default() });
    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_scale(Vec3::splat(1e-3)), Bit::Zone, bevy::light::NotShadowCaster)).id()
}

type People<'w, 's> = Query<'w, 's, (&'static Actor, &'static mut Transform, &'static mut AvatarAnim), (Without<Prop>, Without<Bit>)>;

#[allow(clippy::too_many_arguments)]
pub fn play(mut kit: Kit, mut court: Court, mut gym: ResMut<Gym>, mut rig: ResMut<CameraRig>, mut people: People, mut props: Query<(&Prop, &mut Transform), Without<Bit>>, mut bits: Query<(&Bit, &mut Transform)>, mut streaks: Query<(&Streak, &mut gear::Trail)>, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>, mut loops: ResMut<Loops>) {
    let gym = &mut *gym;
    let (me, dt) = (court.runner(), court.dt());
    let hand = court.hand(me);
    gym.m.arm = hand.is_some();
    if let Some(right) = gym.hand.follow(hand, dt) {
        gym.m.prefer(right);
    }
    court.tally(&mut kit, gym.m.mark as f32);
    for (i, act) in court.moves() {
        if let (Act::Swing(s), true) = (act, i == me) {
            let source = court.control(i).source;
            let coming = gym.m.due.map(|d| (d.stroke, d.when - gym.m.clock));
            if !gym.hand.prepares(&s, coming) {
                gym.m.swing(&s, source);
            }
        }
    }
    if court.bot(me) {
        gym.m.automatic(court.prowess(me));
    }
    gym.m.advance(dt);
    for e in std::mem::take(&mut gym.m.events) {
        tell(e, gym, me, &mut kit, &mut court, &mut rig, &mut people, &mut mood);
    }
    pad(gym, &mut court, me);
    move_people(gym, me, &mut people, dt);
    dress(gym, &mut props, &mut bits, &mut streaks, court.t(), dt);
    show(gym, &mut court);
    // La cámara de los partidos, siguiendo un poco la bola.
    let goal = if gym.m.live { gym.m.ball.at } else { gym.m.flights.iter().rev().find(|f| f.ball.at.z > -11.0).map_or(Vec3::new(gym.m.me.x * 0.5, 1.0, 0.0), |f| f.ball.at) };
    gym.focus += (goal - gym.focus) * (1.0 - (-5.0 * dt).exp());
    gaze.0 = gym.focus;
    if let Some(t) = gym.end {
        let at = Vec3::new(gym.m.me.x, 0.0, gym.m.me.y);
        rig.speed = 2.4;
        rig.aim(at + Vec3::new(1.5, 1.9, -4.6), at + Vec3::Y * 1.1, 0.66);
        gym.end = Some(t - dt);
        if t <= 0.0 {
            court.complete(gym.m.mark as f32, detail(gym));
        }
    } else {
        let shot = retreat(behind(END, gym.focus, false), END, gym.m.me.y);
        rig.speed = 4.0;
        rig.aim(shot.0, shot.1, shot.2);
        if gym.m.over() {
            finish(gym, me, &mut kit, &mut people, &mut mood);
        }
    }
    loops.hum(Loop::Murmur, 0, 0.35 + (gym.m.row as f32 / 20.0).min(0.4) + mood.0 * 0.5, 1.0 + mood.0 * 0.12);
}

fn detail(gym: &Gym) -> String {
    let n = gym.m.mark;
    match gym.drill {
        Drill::TennisReturn => format!("{n} {}", if n == 1 { "bola devuelta" } else { "bolas devueltas" }),
        Drill::TennisTiming => format!("{n} puntos"),
        _ => format!("{n} {}", if n == 1 { "diana" } else { "dianas" }),
    }
}

fn finish(gym: &mut Gym, me: usize, kit: &mut Kit, people: &mut People, mood: &mut Mood) {
    gym.end = Some(FAREWELL);
    let medal = gym.drill.medal(gym.m.mark as f32) > 0;
    for (a, _, mut anim) in people.iter_mut() {
        anim.unwind();
        anim.play(if a.0 != me { Anim::Clap } else if medal { anim::joy(me + gym.m.mark as usize) } else { Anim::Wave });
    }
    if medal {
        fx::hooray(kit, Vec3::new(gym.m.me.x, 2.4, gym.m.me.y));
    }
    mood.cheer(if medal { 1.0 } else { 0.5 });
    sfx(&mut kit.commands, Sfx::Cheer);
}

/// Cuenta lo que acaba de pasar: sonidos, rótulos, animaciones y vibración.
#[allow(clippy::too_many_arguments)]
fn tell(e: Ev, gym: &mut Gym, me: usize, kit: &mut Kit, court: &mut Court, rig: &mut CameraRig, people: &mut People, mood: &mut Mood) {
    let clock = gym.m.clock;
    let head = Vec3::new(gym.m.me.x, 2.75, gym.m.me.y);
    let (gold, bad, soft) = (hex(0xd98a00), hex(0xc0453c), hex(0x3f6f8a));
    let mut mine = |f: &mut dyn FnMut(&mut AvatarAnim)| people.iter_mut().filter(|p| p.0.0 == me).for_each(|mut p| f(&mut p.2));
    match e {
        Ev::Feed => {
            gym.kick = clock;
            sfx_with(&mut kit.commands, Sfx::Pop, 0.8, 0.7);
            fx::burst(kit, MOUTH, Color::WHITE, 4, 0.05, 0.9);
        }
        Ev::Strike(stroke, when, at) => {
            gym.hand.hit = Some((at, when));
            if gym.hand.now.is_none() {
                mine(&mut |a| { a.strike(action(stroke), when - clock).meet(at); });
            }
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.35, 1.3);
        }
        Ev::Hit { u, at, power, points } => {
            sfx_with(&mut kit.commands, Sfx::Racket, 0.55 + 0.5 * power, 0.92 + 0.22 * power);
            let perfect = u.abs() < SWEET;
            court.buzz(me, if perfect { Haptic::Good } else { Haptic::Hit });
            let row = gym.m.row;
            let text = match gym.drill {
                Drill::TennisTiming if perfect && times(row) > 1 => format!("¡Perfecto! +{points} (x{})", times(row)),
                Drill::TennisTiming if perfect => format!("¡Perfecto! +{points}"),
                Drill::TennisTiming => format!("{} +{points}", if u < 0.0 { "Pronto" } else { "Tarde" }),
                _ if perfect && gym.drill == Drill::TennisReturn => "¡Perfecto!".into(),
                _ if u.abs() > 0.75 => (if u < 0.0 { "Pronto" } else { "Tarde" }).into(),
                _ => String::new(),
            };
            if perfect {
                fx::burst(kit, at, PLAYER_COLORS[me], 8, 0.06, 2.0);
                // El tono sube con la racha.
                sfx_with(&mut kit.commands, Sfx::Good, 0.35, 1.0 + 0.05 * row.min(10) as f32);
            }
            if !text.is_empty() {
                fx::pop_text(kit, head, &text, 27.0, if perfect { gold } else { soft }, 0.9);
            }
            if gym.drill == Drill::TennisTiming && row > 0 && row.is_multiple_of(3) && row <= 6 {
                fx::shout(&mut kit.commands, &format!("¡Puntos por {}!", times(row)), hex(0xffb800), 0.9);
            }
        }
        Ev::Air(late) => {
            if gym.hand.now.is_none() {
                mine(&mut |a| { a.act(crate::avatar::Action::Forehand); });
            }
            fx::pop_text(kit, head, if late < 0.0 { "¡Muy pronto!" } else { "¡Muy tarde!" }, 26.0, bad, 0.9);
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.7, 1.0);
        }
        Ev::Bounce(at, hard) => mark(gym, kit, at, hard),
        Ev::Missed => {
            court.buzz(me, Haptic::Bad);
            sfx_with(&mut kit.commands, Sfx::Aww, 0.5, 1.0);
            lost(gym, kit, rig, "¡Se te ha pasado!");
        }
        Ev::Landed { at, good, worth } => {
            mark(gym, kit, at, 6.0);
            match gym.drill {
                Drill::TennisReturn if good => {
                    if gym.m.row > 0 && gym.m.row.is_multiple_of(10) {
                        fx::shout(&mut kit.commands, &format!("¡{} seguidas!", gym.m.row), hex(0xffb800), 1.0);
                        mood.cheer(0.7);
                        sfx(&mut kit.commands, Sfx::Cheer);
                    }
                }
                Drill::TennisReturn => lost(gym, kit, rig, if at.z > 0.0 || at.z.abs() < 0.3 { "¡A la red!" } else { "¡Fuera!" }),
                Drill::TennisTargets if good => {
                    gym.flash = 1.0;
                    fx::burst(kit, at + Vec3::Y * 0.1, hex(0xffc93a), 14, 0.09, 3.2);
                    fx::pop_text(kit, at + Vec3::Y * 1.4, if worth > 1 { "¡Diana de oro! +2" } else { "¡Diana!" }, 30.0, gold, 1.0);
                    sfx_with(&mut kit.commands, Sfx::Good, 0.8, 1.0 + 0.06 * gym.m.row.min(8) as f32);
                    court.buzz(me, Haptic::Good);
                    mood.cheer(0.4);
                }
                Drill::TennisTargets => sfx_with(&mut kit.commands, Sfx::Bad, 0.25, 1.0),
                _ => {}
            }
        }
    }
}

fn mark(gym: &mut Gym, kit: &mut Kit, at: Vec3, hard: f32) {
    if hard < 2.0 {
        return;
    }
    sfx_with(&mut kit.commands, Sfx::Bounce, (hard / 9.0).clamp(0.12, 1.0), 0.9 + 0.02 * hard);
    gym.marks[gym.next_mark] = (at, gym.m.clock);
    gym.next_mark = (gym.next_mark + 1) % MARKS;
    fx::burst(kit, at, hex(0xf3b49c), 4, 0.045, 0.9);
}

/// Un fallo. En el muro, además, se va una vida.
fn lost(gym: &Gym, kit: &mut Kit, rig: &mut CameraRig, text: &str) {
    if gym.drill != Drill::TennisReturn {
        return;
    }
    rig.shake = rig.shake.max(0.05);
    sfx_with(&mut kit.commands, Sfx::Bad, 0.6, 1.0);
    let left = match gym.m.lives {
        0 => "¡Se acabó!".into(),
        1 => format!("{text} Te queda una vida"),
        n => format!("{text} Te quedan {n} vidas"),
    };
    fx::shout(&mut kit.commands, &left, hex(0xe0704a), 1.1);
}

fn pad(gym: &Gym, court: &mut Court, me: usize) {
    let hint = match gym.drill {
        Drill::TennisReturn => format!("Vidas: {}", gym.m.lives),
        Drill::TennisTiming => "Clávalo tres veces seguidas y los puntos se doblan.".into(),
        _ => court.say(me, "Va hacia donde lleves el golpe.", "Pronto va a un lado; tarde, al otro.").into(),
    };
    if gym.end.is_some() {
        court.watch(me, "¡Se acabó!", "Mira la tele.");
        return;
    }
    let mine = gym.m.countdown().is_some_and(|t| t < 1.2);
    court.pad(me, if mine { "¡Tu bola!" } else { "Atento" }, "Golpea cuando se cierre el aro.", true, Pad::new(Gesture::Racket).hint(hint));
}

fn move_people(gym: &Gym, me: usize, people: &mut People, dt: f32) {
    let ball = if gym.m.live { gym.m.ball.at } else { gym.focus };
    for (a, mut t, mut anim) in people {
        anim.look = Some(Target::World(ball));
        let coming = gym.m.due.map(|d| (if gym.m.clock > d.when { gym.m.ball.at } else { d.at }, d.when - gym.m.clock));
        anim.racket = if a.0 == me && gym.end.is_none() { gym.hand.racket(gym.m.clock, false, coming) } else { None };
        if a.0 != me || gym.end.is_some() {
            continue;
        }
        t.translation = Vec3::new(gym.m.me.x, 0.0, gym.m.me.y);
        let yaw = ((ball.x - gym.m.me.x).clamp(-4.0, 4.0) * 0.28).atan2(-7.0);
        t.rotation = t.rotation.slerp(facing(yaw), 1.0 - (-10.0 * dt).exp());
        if anim.busy() {
            continue;
        }
        anim.play(Anim::TennisReady);
        match (gym.m.due, gym.m.countdown()) {
            (Some(d), Some(left)) if left < 0.7 && anim.racket.is_none() => anim.wind(action(d.stroke), 1.0 - ((left - 0.04) / 0.6).clamp(0.0, 1.0)),
            _ => anim.unwind(),
        }
    }
}

fn dress(gym: &mut Gym, props: &mut Query<(&Prop, &mut Transform), Without<Bit>>, bits: &mut Query<(&Bit, &mut Transform)>, streaks: &mut Query<(&Streak, &mut gear::Trail)>, t: f32, dt: f32) {
    let m = &gym.m;
    let at = m.ball.at;
    let cue = m.due.zip(m.countdown());
    for (p, mut tr) in props {
        match *p {
            Prop::Ball => {
                tr.translation = if m.live { at } else { Vec3::NEG_Y * 50.0 };
                tr.rotate(Quat::from_scaled_axis(m.ball.spin * 0.004));
            }
            Prop::Mark(k) => {
                let (p, when) = gym.marks[k];
                let age = m.clock - when;
                let s = (age * 14.0).clamp(0.0, 1.0) * (1.0 - ((age - 1.6) / 0.6).clamp(0.0, 1.0));
                tr.translation = Vec3::new(p.x, 0.013 + 0.001 * k as f32, p.z);
                tr.scale = Vec3::new(0.19, 1.0, 0.26) * s.max(1e-3);
            }
            Prop::Ring | Prop::Goal => match cue {
                Some((d, left)) => *tr = hoop(*p, d.at, END, left, m.touch().early, t),
                None => tr.scale = Vec3::splat(1e-3),
            },
        }
    }
    gym.flash = (gym.flash - 2.2 * dt).max(0.0);
    for (b, mut tr) in bits {
        match *b {
            Bit::Return(k) => match m.flights.iter().rev().nth(k).filter(|f| f.ball.at.z > -16.0) {
                Some(f) => tr.translation = f.ball.at,
                None => tr.translation.y = -50.0,
            },
            Bit::Barrel => tr.translation.z = MOUTH.z - 0.4 - 0.22 * (-(m.clock - gym.kick) * 9.0).exp().min(1.0),
            Bit::Zone => {
                let Some(z) = m.zone.filter(|_| gym.end.is_none()) else {
                    tr.scale = Vec3::splat(1e-3);
                    continue;
                };
                // Aparece de un salto y late; la de oro, más.
                let beat = 1.0 + if z.gold { 0.07 } else { 0.03 } * (t * if z.gold { 9.0 } else { 5.0 }).sin() + 0.18 * gym.flash;
                let to = Vec3::new(z.at.x, 0.02, z.at.y);
                if tr.translation.distance(to) > 0.01 && gym.flash <= 0.0 {
                    (tr.translation, tr.scale) = (to, Vec3::splat(1e-3));
                }
                let want = Vec3::new(z.half.x, 1.0, z.half.y) * beat;
                tr.scale = tr.scale.lerp(want, 1.0 - (-11.0 * dt).exp());
            }
        }
    }
    for (s, mut trail) in streaks {
        let on = m.live && s.0 == 0;
        if trail.on != on {
            trail.on = on;
        }
        (trail.life, trail.thick) = (0.26, 0.05);
    }
}

fn show(gym: &Gym, court: &mut Court) {
    let m = &gym.m;
    let hud = &mut court.hud;
    let (clock, sub) = match gym.drill {
        Drill::TennisReturn => (format!("{} de {LIVES}", m.lives), if m.lives == 1 { "vida" } else { "vidas" }.to_string()),
        _ => (format!("Bola {}", m.fed.max(1)), format!("de {}", m.total())),
    };
    (hud.clock, hud.subtitle) = (clock, sub);
    if m.row >= 3 {
        hud.pin("racha", 0, None, Corner::TopRight, Piece::Combo { n: m.row, text: "seguidas".into() });
    } else {
        hud.drop("racha");
    }
    hud.hint = match (gym.drill, m.zone) {
        (Drill::TennisTargets, Some(z)) if z.gold && gym.end.is_none() => "¡Diana de oro! Vale por dos".into(),
        _ => String::new(),
    };
}
