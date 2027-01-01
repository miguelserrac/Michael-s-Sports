//! El tres contra tres en pantalla: lleva `Street` a la cancha, con sus jugadores, cámara, sonidos,
//! mandos y marcador.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::feel::{self, Verdict};
use super::physics::{HOOP, R, Touch, ease};
use super::scene::{self, Digit, Net};
use super::street::{DUNK, Doing, Held, LOCK, News, RISE, Stage, Street};
use super::three_point::in_hands;
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::anim::{joy, woe};
use crate::avatar::{Action, Anim, AvatarAnim, AvatarParts, Limb, Target};
use crate::gear::{self, Look, Piece};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Side};
use crate::network::{Haptic, Pad};
use crate::play::crowd::{Gaze, Mood};
use crate::play::hud::{Corner, Piece as Plate};
use crate::play::replay::{Recorded, Replay};
use crate::play::{Actor, Court, Match, fx, rank, sides};
use crate::state::*;
use crate::ui::scenery::CameraRig;

/// Los dos equipos: Mareas y Brasas.
const TEAMS: [&str; 2] = ["Mareas", "Brasas"];
const DYES: [Color; 2] = [hex(0x17a9b5), hex(0xf0653f)];
const OUTFIT: [u8; 2] = [6, 5];
/// Lo que se está en el aire en un mate: subir y bajar.
const FALL: f32 = 0.40;

fn facing(d: Vec2) -> Quat {
    Quat::from_rotation_y(d.x.atan2(d.y))
}

#[derive(Component)]
pub struct Rock;

/// La sombra del balón, que es lo que dice dónde está de verdad, y la flecha (`true`) sobre quien
/// lo lleva.
#[derive(Component)]
pub struct Shade(bool);

#[derive(Resource)]
pub struct Scrap {
    pub s: Street,
    ball: Vec3,
    turn: Quat,
    /// Va botando: si el balón bajaba, para oír el bote.
    falling: bool,
    /// Red: lo que hace que entró la última.
    net: f32,
    /// Mate en marcha: quién y cuánto lleva desde que machaca.
    fall: Option<(usize, f32, f32)>,
    /// Repetición pedida: cuándo, y desde qué lado.
    replay: Option<f32>,
    last_replay: f32,
    /// La última canasta ha sido la que cierra el partido.
    last: bool,
    focus: Vec3,
    joys: [Option<bool>; 6],
    prepared: bool,
    done: bool,
    end: f32,
    board: [char; 4],
    /// De dónde sale el pase, para que el balón no salte de la mano.
    from: Vec3,
}

type People<'w, 's> = Query<'w, 's, (Entity, &'static Actor, &'static mut Transform, &'static mut AvatarAnim), (Without<Rock>, Without<Net>, Without<Shade>)>;

#[derive(SystemParam)]
pub struct Stuff<'w, 's> {
    people: People<'w, 's>,
    parts: Query<'w, 's, &'static AvatarParts, With<Actor>>,
    rock: Query<'w, 's, (Entity, &'static mut Transform), (With<Rock>, Without<Net>, Without<Shade>)>,
    shade: Query<'w, 's, (&'static Shade, &'static mut Transform), Without<Net>>,
    nets: Query<'w, 's, (&'static Net, &'static mut Transform)>,
    digits: Query<'w, 's, (&'static Digit, &'static mut Mesh3d)>,
}

pub fn setup(mut kit: Kit, session: Res<Session>, seats: Res<Seats>, lobby: Res<Lobby>, mut game: ResMut<Match>, mut rig: ResMut<CameraRig>, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>) {
    let human: [bool; 6] = std::array::from_fn(|i| session.person(&seats, i));
    let people: Vec<usize> = (0..6).filter(|i| human[*i]).collect();
    let teams = sides(6, &people, game.champion, game.option == 1);
    game.teams = Some(teams.clone());
    let level = lobby.difficulty;
    let mut s = Street::new(std::array::from_fn(|i| teams[i]), human, [level.pick(0.35, 0.62, 0.86); 6], feel::aid(level));
    s.aid = std::array::from_fn(|i| feel::aid_of(&session, level, i));
    let root = fx::scene_root(&mut kit);
    let mut kids = vec![];
    scene::people(&mut kit, &mut kids);
    scene::lights(&mut kit, lobby.daytime, &mut kids);
    scene::board(&mut kit, DYES, &mut kids);
    for i in 0..6 {
        // Todos con la camiseta de su equipo: de quién es cada cual lo dicen la cara, el nombre y el aro.
        let mut spec = session.players[i].spec.clone();
        spec.outfit = OUTFIT[teams[i]];
        let at = Transform::from_xyz(s.bodies[i].at.x, 0.0, s.bodies[i].at.y);
        let e = kit.avatar_playing(&spec, at, Anim::Defend, i as f32 * 1.3);
        kit.commands.entity(e).insert(Actor(i));
        if human[i] {
            scene::halo(&mut kit, e, i);
        }
        // Con personas, solo sus nombres: así se sabe a la primera quién es cada cual.
        if human[i] || people.is_empty() {
            fx::name_over(&mut kit, e, i, &session, 2.05);
        }
        kids.push(e);
    }
    kids.push(gear::spawn(&mut kit, Piece::Basketball, Look::plain(scene::CORAL), Transform::from_xyz(0.0, 1.0, -5.0)));
    if let Some(e) = kids.last() {
        kit.commands.entity(*e).insert((Rock, Recorded));
    }
    for (e, arrow) in [(scene::shade(&mut kit), false), (scene::pointer(&mut kit), true)] {
        kit.commands.entity(e).insert(Shade(arrow));
        kids.push(e);
    }
    kit.adopt(root, &kids);
    rig.fly(vec![(Vec3::new(8.2, 2.0, -3.0), Vec3::new(-2.0, 1.6, -9.0), 0.84), (Vec3::new(3.0, 1.4, 1.5), Vec3::new(0.0, 2.2, -11.0), 0.76), wide(Vec3::new(0.0, 1.0, -7.0))], 6.0);
    gaze.0 = Some(HOOP);
    mood.0 = 0.0;
    kit.commands.insert_resource(Scrap {
        s, ball: Vec3::new(0.0, 1.0, -5.0), turn: Quat::IDENTITY, falling: false, net: 9.0, fall: None, replay: None, last_replay: -20.0, last: false, focus: Vec3::new(0.0, 1.0, -7.0), joys: [None; 6], prepared: false, done: false, end: 0.0, board: ['?'; 4], from: Vec3::ZERO,
    });
}

/// La cámara de siempre: desde el centro de la pista, algo alta, con el aro y los seis dentro. Se
/// acerca cuando el balón va hacia el aro.
fn wide(focus: Vec3) -> (Vec3, Vec3, f32) {
    // En las esquinas no se acerca: se perdería a quien espera en la otra.
    let zoom = if focus.z > -7.0 { 0.5 } else { 0.4 * (1.0 - focus.x.abs() / 6.0).max(0.0) };
    let high = (focus.y - 3.2).clamp(0.0, 2.5);
    (Vec3::new(focus.x * 0.36, 4.7 + high * 0.15, 0.9 + (focus.z + 7.0) * zoom), Vec3::new(focus.x * 0.42, 1.45 + high * 0.35, -9.2), 0.80)
}

pub fn play(mut kit: Kit, mut court: Court, mut scrap: ResMut<Scrap>, mut rig: ResMut<CameraRig>, mut replay: ResMut<Replay>, mut stuff: Stuff, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>, mut loops: ResMut<Loops>) {
    let c = &mut *scrap;
    let dt = court.dt();
    if !c.prepared {
        c.prepared = true;
        for (e, ..) in &stuff.people {
            kit.commands.entity(e).insert(Recorded);
        }
        for p in &stuff.parts {
            p.joints.iter().for_each(|j| { kit.commands.entity(*j).insert(Recorded); });
        }
    }
    for i in 0..6 {
        let b = &mut c.s.bodies[i];
        b.human = !court.bot(i);
        if !b.human {
            b.form = court.prowess(i);
        }
    }
    for (i, act) in court.moves() {
        match act {
            Act::Throw(g) => {
                // Sin balón, o sin poder tirar aún, vale como gesto hacia arriba.
                if !c.s.shoot(i, &g) && c.s.holder() != Some(i) {
                    c.s.swing(i, &g);
                }
            }
            Act::Swing(g) => c.s.swing(i, &g),
            _ => {}
        }
    }
    c.s.advance(dt);
    for e in std::mem::take(&mut c.s.news) {
        tell(e, c, &mut kit, &mut court, &mut rig, &mut stuff, &mut mood);
    }
    actors(c, &mut stuff, dt);
    ball(c, &mut kit, &mut stuff, dt);
    c.net += dt;
    for (n, mut t) in &mut stuff.nets {
        if n.0 {
            let k = (c.net * 9.0).sin() * (-c.net * 5.0).exp();
            t.scale = Vec3::new(1.0 - 0.16 * k, 1.0 + 0.34 * k, 1.0 - 0.16 * k);
        }
    }
    pads(c, &mut court);
    board(c, &mut kit, &mut court, &mut stuff);
    film(c, &mut rig, dt);
    gaze.0 = Some(c.focus);
    let tense = if c.s.clock < 20.0 || c.s.golden { 0.3 } else { 0.1 };
    loops.hum(Loop::Murmur, 0, 0.35 + tense + mood.0.max(0.0) * 0.5, 1.0 + mood.0 * 0.1);
    if let Some(at) = c.replay.filter(|at| c.s.time > *at) {
        c.replay = None;
        c.last_replay = at;
        let x = if c.ball.x > 0.0 { -1.0 } else { 1.0 };
        let (seconds, speed) = if c.last { (2.2, 0.75) } else { (1.9, 0.5) };
        replay.start(seconds, speed, (HOOP + Vec3::new(3.1 * x, -1.0, 2.7), HOOP + Vec3::new(0.0, -0.75, 0.5), 0.76), &mut rig);
    }
    if c.s.stage == Stage::Over {
        c.end += dt;
        if c.end > 4.2 && !c.done {
            c.done = true;
            finish(c, &mut court);
        }
    }
}

fn anim(stuff: &mut Stuff, i: usize, f: impl FnOnce(&mut AvatarAnim)) {
    if let Some(mut p) = stuff.people.iter_mut().find(|p| p.1.0 == i) {
        f(&mut p.3);
    }
}

/// Cuenta lo que acaba de pasar: gestos, sonidos, rótulos y datos.
fn tell(e: News, c: &mut Scrap, kit: &mut Kit, court: &mut Court, rig: &mut CameraRig, stuff: &mut Stuff, mood: &mut Mood) {
    let head = |i: usize| Vec3::new(c.s.bodies[i].at.x, 2.75, c.s.bodies[i].at.y);
    let blue = hex(0x3f6f8a);
    let names: Vec<String> = (0..6).map(|i| court.session.name(i).to_string()).collect();
    match e {
        News::Pass { from, to } => {
            c.from = c.ball;
            anim(stuff, from, |a| { a.strike(Action::Pass, 0.06); });
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.35, 1.2);
            if !court.bot(to) {
                court.buzz(to, Haptic::Turn);
            }
        }
        News::Caught(i) => {
            sfx_with(&mut kit.commands, Sfx::Catch, 0.45, 1.0);
            anim(stuff, i, |a| a.relax());
        }
        News::Dribble { by, won } => {
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.4, 0.9);
            fx::dust(kit, head(by).with_y(0.05), hex(0xf0d9ae), 0.5);
            if !court.bot(by) {
                fx::pop_text(kit, head(by), if won { "¡Regate!" } else { "Bien defendido" }, 26.0, if won { hex(0x2f9e6a) } else { blue }, 0.8);
                court.buzz(by, if won { Haptic::Good } else { Haptic::Hit });
            }
        }
        News::Windup { by, slam, .. } => {
            anim(stuff, by, |a| { a.strike(Action::JumpShot, if slam.is_some() { 0.42 } else { RISE }); });
            if slam.is_some() {
                c.fall = Some((by, -0.42, if slam == Some(true) { 1.28 } else { 0.62 }));
            }
        }
        News::Release(i) => {
            c.from = c.ball;
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.35, 1.1);
            court.buzz(i, Haptic::Hit);
            if let (false, Some(v)) = (court.bot(i), verdict(c, i)) {
                fx::pop_text(kit, head(i), v.text(), 26.0, if matches!(v, Verdict::Perfect) { hex(0xd98a00) } else { blue }, 0.9);
            }
        }
        News::Jump(i) => {
            anim(stuff, i, |a| { a.strike(Action::Rebound, 0.30); });
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.25, 0.8);
        }
        News::Reach(i) => {
            let to = c.s.ball_spot() - c.s.bodies[i].at;
            let right = (c.s.bodies[i].at.x + to.x).signum();
            anim(stuff, i, |a| { a.strike(Action::Steal(if right > 0.0 { Side::Right } else { Side::Left }), 0.14); });
        }
        News::Steal { by, .. } => {
            fx::shout(&mut kit.commands, "¡Robo!", DYES[c.s.bodies[by].team], 0.9);
            sfx_with(&mut kit.commands, Sfx::Clap, 0.8, 1.1);
            mood.cheer(0.45);
            court.stat(by, "steals", 1.0);
            court.buzz(by, Haptic::Good);
        }
        News::Block { by, from } => {
            fx::shout(&mut kit.commands, "¡Tapón!", DYES[c.s.bodies[by].team], 1.1);
            sfx_with(&mut kit.commands, Sfx::Block, 1.0, 0.9);
            sfx_with(&mut kit.commands, Sfx::Cheer, 0.7, 1.0);
            fx::burst(kit, c.ball, hex(0xfff4c2), 12, 0.07, 3.2);
            fx::slow_mo(kit, 0.4, 0.3);
            rig.shake = rig.shake.max(0.14);
            mood.cheer(0.7);
            court.stat(by, "blocks", 1.0);
            court.buzz(by, Haptic::Good);
            court.buzz(from, Haptic::Bad);
        }
        News::Rebound(i) => {
            sfx_with(&mut kit.commands, Sfx::Catch, 0.7, 0.9);
            court.stat(i, "rebounds", 1.0);
            if !court.bot(i) {
                fx::pop_text(kit, head(i), "¡Rebote!", 26.0, hex(0x2f9e6a), 0.8);
                court.buzz(i, Haptic::Good);
            }
        }
        News::Touch(t, at) => match t {
            Touch::Rim(v) => sfx_with(&mut kit.commands, Sfx::Rim, (v / 5.0).clamp(0.15, 0.9), 1.0),
            Touch::Board(v) => sfx_with(&mut kit.commands, Sfx::Board, (v / 5.0).clamp(0.2, 0.9), 1.0),
            Touch::Floor(v) if v > 1.0 => {
                sfx_with(&mut kit.commands, Sfx::Dribble, (v / 10.0).clamp(0.06, 0.6), 1.0);
                if v > 5.0 {
                    fx::dust(kit, at.with_y(0.03), hex(0xf0d9ae), 0.4);
                }
            }
            _ => {}
        },
        News::Score { by, worth, slam } => {
            c.net = 0.0;
            let team = c.s.bodies[by].team;
            let dunk = slam == Some(true);
            court.stat(by, "points", worth as f32);
            sfx_with(&mut kit.commands, Sfx::Swish, 1.0, 1.0);
            sfx_with(&mut kit.commands, Sfx::Cheer, if dunk || worth == 3 { 0.9 } else { 0.6 }, 1.0);
            fx::burst(kit, HOOP - Vec3::Y * 0.3, DYES[team], if dunk { 26 } else { 14 }, 0.08, 2.8);
            // Sobre el tablero y no en el centro: lo bonito está pasando debajo.
            let word = if dunk { "¡Mate! " } else if worth == 3 { "¡Triple! " } else { "" };
            fx::pop_text(kit, HOOP - Vec3::Y * 0.85, &format!("{word}+{worth} {}", names[by]), if word.is_empty() { 42.0 } else { 54.0 }, if dunk { hex(0xe09a00) } else { DYES[team] }, 1.6);
            mood.cheer(if dunk || worth == 3 { 0.9 } else { 0.55 });
            if dunk {
                rig.shake = rig.shake.max(0.22);
                sfx_with(&mut kit.commands, Sfx::Rim, 1.0, 0.8);
                court.stat(by, "dunks", 1.0);
            }
            if worth == 3 {
                court.stat(by, "threes", 1.0);
            }
            for i in 0..6 {
                c.joys[i] = Some(c.s.bodies[i].team == team);
                if !court.bot(i) {
                    court.buzz(i, if c.s.bodies[i].team == team { Haptic::Good } else { Haptic::Bad });
                }
            }
            // Un mate de vez en cuando y, siempre, la canasta que cierra el partido.
            c.last = c.s.clock <= 0.0 || c.s.golden;
            if c.last || dunk && c.s.time > c.last_replay + 32.0 {
                c.replay = Some(c.s.time + 0.75);
            }
        }
        News::Turnover { clock, .. } => {
            sfx_with(&mut kit.commands, if clock { Sfx::Bad } else { Sfx::Whistle }, 0.7, 1.0);
            fx::shout(&mut kit.commands, if clock { "Se acabó la posesión" } else { "Fuera" }, hex(0x5a6b8c), 1.0);
        }
        News::Golden => {
            fx::shout(&mut kit.commands, "¡Canasta de oro!", scene::GOLD, 1.8);
            sfx(&mut kit.commands, Sfx::Bell);
        }
        News::End => {
            let t = usize::from(c.s.score[1] > c.s.score[0]);
            court.hail((0..6).filter(|i| c.s.bodies[*i].team == t).collect());
            sfx(&mut kit.commands, Sfx::Fanfare);
            sfx_with(&mut kit.commands, Sfx::Cheer, 1.0, 1.0);
            mood.cheer(1.0);
            fx::hooray(kit, Vec3::new(0.0, 3.2, -6.0));
            for i in 0..6 {
                c.joys[i] = Some(c.s.bodies[i].team == t);
            }
        }
    }
}

/// Lo que decir de un tiro que acaba de salir.
fn verdict(c: &Scrap, i: usize) -> Option<Verdict> {
    c.said(i)
}

impl Scrap {
    /// El balón que acaba de salir de esa mano: si va bien, y si no, por qué.
    fn said(&self, i: usize) -> Option<Verdict> {
        let Held::Shot { by, ball, .. } = &self.s.held else { return None };
        if *by != i || self.fall.is_some() {
            return None;
        }
        let f = super::physics::fate(*ball);
        if f.good && f.clean {
            return Some(Verdict::Perfect);
        }
        // Dónde cruza la altura del aro.
        let (from, v) = (ball.at, ball.v);
        let at = from + v * super::physics::flight(from, v);
        let d = (HOOP - from).with_y(0.0).normalize_or(Vec3::NEG_Z);
        let (long, wide) = ((at - HOOP).dot(d), (at - HOOP).dot(d.cross(Vec3::Y)));
        Some(match () {
            _ if f.good => Verdict::Good,
            _ if wide.abs() > long.abs() => if wide > 0.0 { Verdict::Right } else { Verdict::Left },
            _ if long > 0.0 => Verdict::Long,
            _ => Verdict::Short,
        })
    }
}

/// Altura de los pies en un mate o una bandeja.
fn lift(fall: Option<(usize, f32, f32)>, i: usize) -> f32 {
    let Some((who, t, top)) = fall else { return 0.0 };
    if who != i { 0.0 } else if t < 0.0 { top * ease(((t + 0.42) / 0.42 - 0.25) / 0.75) } else { top * (1.0 - (t / FALL).clamp(0.0, 1.0).powi(2)) }
}

fn actors(c: &mut Scrap, stuff: &mut Stuff, dt: f32) {
    if let Some(f) = &mut c.fall {
        f.1 += dt;
        if f.1 > FALL {
            c.fall = None;
        }
    }
    let s = &c.s;
    let ball = c.ball;
    let holder = s.holder();
    let over = s.stage == Stage::Over;
    for (_, actor, mut t, mut a) in &mut stuff.people {
        let i = actor.0;
        let b = &s.bodies[i];
        let up = lift(c.fall, i);
        t.translation = Vec3::new(b.at.x, up, b.at.y);
        let me = holder == Some(i);
        let hoop = HOOP.xz() - b.at;
        let speed = b.v.length();
        let defending = b.team != s.ours && !matches!(s.held, Held::Shot { .. } | Held::Loose(_));
        let man = s.bodies[s.man(i)].at - b.at;
        let d = match () {
            _ if over => Vec2::new(-b.at.x * 0.4, 8.0),
            _ if matches!(b.doing, Doing::Shoot(..) | Doing::Slam(..)) || up > 0.0 => hoop,
            _ if me && speed > 1.5 => b.v * 0.6 + hoop.normalize_or_zero() * 1.5,
            _ if me => hoop,
            _ if defending && man.length() < 3.5 => man,
            _ if speed > 2.2 => b.v,
            _ => ball.xz() - b.at,
        };
        if d.length() > 0.1 {
            t.rotation = t.rotation.slerp(facing(d), 1.0 - (-11.0 * dt).exp());
        }
        let resting = matches!(s.stage, Stage::Dead(_)) || over;
        let base = match c.joys[i] {
            Some(true) if resting => joy(i + s.score[0] as usize),
            Some(false) if resting => woe(i + s.score[1] as usize),
            _ if me && matches!(s.stage, Stage::Check(_)) => Anim::HoldBall,
            _ if me => Anim::Dribble,
            _ if defending && speed < 3.2 && man.length() < 3.5 => Anim::Defend,
            _ if speed < 0.5 && b.team != s.ours => Anim::Defend,
            _ => Anim::Idle,
        };
        if !(resting && a.busy()) {
            a.play(base);
        }
        a.look = (!over).then_some(Target::World(ball));
        // En el mate, la mano va al aro y lo suelta al caer.
        let slam = matches!(c.fall, Some((w, t, top)) if w == i && top > 1.0 && (-0.16..0.16).contains(&t));
        if slam {
            a.reach(Limb::RightHand, Target::World(HOOP + Vec3::new(0.0, 0.10, 0.20)));
        } else {
            a.release(Limb::RightHand);
        }
    }
    if matches!(s.stage, Stage::Check(_)) {
        c.joys = [None; 6];
    }
}

/// Dónde se dibuja el balón: en la mano, botando, de camino o en el aire.
fn ball(c: &mut Scrap, kit: &mut Kit, stuff: &mut Stuff, dt: f32) {
    let was = c.ball;
    let held = |i: usize, stuff: &Stuff| {
        stuff.people.iter().find(|p| p.1.0 == i).map(|(_, _, t, a)| t.transform_point(a.ball().unwrap_or_else(|| in_hands(a))))
    };
    let mut bouncing = false;
    match &c.s.held {
        Held::By(i) => {
            if let Some(p) = held(*i, stuff) {
                // De la mano que lo coge a la que bota, sin saltos.
                let k = if was.distance(p) > 3.0 { 1.0 } else { 1.0 - (-24.0 * dt).exp() };
                c.ball = was.lerp(p, k.max(if c.s.keep > 0.25 { 1.0 } else { 0.0 }));
                bouncing = c.s.bodies[*i].free() || matches!(c.s.bodies[*i].doing, Doing::Burst(..));
            }
        }
        Held::Pass { t, time, a, b, .. } => {
            let k = (t / time).clamp(0.0, 1.0);
            let line = a.lerp(*b, k);
            let to = Vec3::new(line.x, 1.25 + 0.35 * (k * std::f32::consts::PI).sin(), line.y);
            c.ball = c.from.lerp(to, (k * 4.0).min(1.0));
        }
        Held::Shot { ball, t, .. } => {
            let from = c.from + (ball.at - c.from) * (t / 0.10).clamp(0.0, 1.0);
            c.ball = if *t < 0.10 { from } else { ball.at };
            c.turn = ball.turn;
        }
        Held::Loose(ball) => {
            c.ball = if was.distance(ball.at) > 0.5 { was.lerp(ball.at, 1.0 - (-24.0 * dt).exp()) } else { ball.at };
            c.turn = ball.turn;
        }
    }
    let v = (c.ball - was) / dt.max(1e-3);
    if bouncing && c.falling && v.y > 0.0 && c.ball.y < 0.45 {
        sfx_with(&mut kit.commands, Sfx::Dribble, 0.28, 1.0);
    }
    c.falling = v.y < 0.0;
    if matches!(c.s.held, Held::By(_) | Held::Pass { .. }) {
        c.turn = Quat::from_scaled_axis(v.cross(Vec3::NEG_Y) * dt * 1.2) * c.turn;
    }
    for (_, mut t) in &mut stuff.rock {
        (t.translation, t.rotation) = (c.ball.with_y(c.ball.y.max(R)), c.turn);
    }
    let owner = c.s.holder().filter(|_| c.s.stage != Stage::Over).map(|i| (i, c.s.bodies[i].at));
    for (s, mut t) in &mut stuff.shade {
        if s.0 {
            // Más alta sobre una persona, que lleva su nombre.
            let hop = 0.06 * (c.s.time * 6.0).sin();
            t.translation = owner.map_or(Vec3::NEG_Y * 50.0, |(i, p)| Vec3::new(p.x, if c.s.bodies[i].human { 2.72 } else { 2.35 } + hop + lift(c.fall, i), p.y));
        } else {
            t.translation = c.ball.with_y(0.016);
            t.scale = Vec3::splat(0.13 + 0.03 * c.ball.y.clamp(0.0, 6.0));
        }
    }
}

fn pads(c: &Scrap, court: &mut Court) {
    let s = &c.s;
    for i in court.people() {
        let b = &s.bodies[i];
        let pad = || Pad::new(Gesture::Hoop).grip("Mantén y tira");
        let live = s.stage == Stage::Live;
        let gauge = (s.attack / super::street::ATTACK).clamp(0.0, 1.0);
        match () {
            _ if s.stage == Stage::Over => court.watch(i, "Final", "Mira la tele."),
            _ if !live => court.pad(i, if b.team == s.ours { "Atacáis" } else { "Defendéis" }, "Prepárate.", false, pad()),
            _ if s.holder() == Some(i) && s.clear => court.pad(i, "¡Es tuyo!", "Tu jugador sale del arco.", true, pad().gauge(gauge).hint("A un lado, pase.")),
            _ if s.holder() == Some(i) => {
                let text = if b.far() < DUNK { court.say(i, "¡Machaca! Levanta y suelta.", "¡Machaca! Desliza arriba.") } else if s.cover(i) < 0.35 { court.say(i, "¡Solo! Levanta y suelta.", "¡Solo! Desliza arriba.") } else { "Regatea o pasa." };
                court.pad(i, "¡Tienes el balón!", text, true, pad().gauge(gauge).hint("Arriba, tiro. Abajo, regate. A un lado, pase."));
            }
            _ if matches!(s.held, Held::Shot { .. } | Held::Loose(_)) => court.pad(i, "¡Rebote!", court.say(i, "Levanta el móvil para saltar.", "Desliza arriba para saltar."), true, pad().hint("Salta cuando caiga el balón.")),
            _ if b.team == s.ours => court.pad(i, "Atacáis", court.say(i, "Agita para pedir el balón.", "Desliza para pedir el balón."), true, pad().hint("Si te dejan solo, pídela.")),
            _ if s.holder().is_some_and(|h| s.bodies[h].at.distance(b.at) < 2.2) => {
                let shooting = s.holder().is_some_and(|h| matches!(s.bodies[h].doing, Doing::Shoot(..) | Doing::Slam(..)));
                court.pad(i, if shooting { "¡Tapona!" } else { "¡Es tu rival!" }, if shooting { court.say(i, "Levanta el móvil, ¡ya!", "Desliza arriba, ¡ya!") } else { "A un lado, roba." }, true, pad().hint("Arriba, tapón. A un lado, robo."));
            }
            _ => court.pad(i, "Defendéis", "Tu jugador marca al suyo.", true, pad().hint("Arriba, tapón. A un lado, robo.")),
        }
    }
}

fn board(c: &mut Scrap, kit: &mut Kit, court: &mut Court, stuff: &mut Stuff) {
    let s = &c.s;
    court.hud.own_cards = true;
    let row = |t: usize| (TEAMS[t].to_string(), s.score[t], DYES[t]);
    let list = |t: usize| (0..6).filter(|i| s.bodies[*i].team == t).collect();
    court.hud.pin("equipos", 0, None, Corner::TopLeft, Plate::Teams { rows: [row(0), row(1)], players: [list(0), list(1)], ball: Some(s.ours) });
    let left = s.clock.ceil() as u32;
    let clock = if s.golden { "Canasta de oro".into() } else { format!("{}:{:02}", left / 60, left % 60) };
    if court.hud.clock != clock {
        court.hud.clock = clock;
    }
    let shot = s.attack.ceil().max(0.0) as u32;
    let sub = if s.stage == Stage::Live && matches!(s.held, Held::By(_) | Held::Pass { .. }) { format!("Posesión: {shot}") } else { "Posesión".into() };
    if court.hud.subtitle != sub {
        court.hud.subtitle = sub;
    }
    let hint = if s.time < 14.0 && !court.people().is_empty() { "Arriba, tiro o tapón. Abajo, regate. A un lado, pase o robo.".to_string() } else { String::new() };
    if court.hud.hint != hint {
        court.hud.hint = hint;
    }
    let [a, b] = [scene::figures(s.score[0]), scene::figures(s.score[1])];
    let now = [a[0], a[1], b[0], b[1]];
    if now != c.board {
        c.board = now;
        for (d, mut m) in &mut stuff.digits {
            m.0 = scene::digit(kit, now[d.0 * 2 + d.1]);
        }
    }
}

fn film(c: &mut Scrap, rig: &mut CameraRig, dt: f32) {
    let s = &c.s;
    let goal = match (&s.held, s.stage) {
        (_, Stage::Dead(_) | Stage::Check(_)) => Vec3::new(c.ball.x * 0.4, 1.0, -7.0),
        _ => c.ball,
    };
    c.focus += (goal - c.focus) * (1.0 - (-4.5 * dt).exp());
    if s.stage == Stage::Over {
        // Con los ganadores.
        let team = usize::from(s.score[1] > s.score[0]);
        let w: Vec<Vec2> = s.bodies.iter().filter(|b| b.team == team).map(|b| b.at).collect();
        let mid = w.iter().sum::<Vec2>() / w.len().max(1) as f32;
        let wide = w.iter().map(|p| p.distance(mid)).fold(0.0, f32::max);
        rig.aim(Vec3::new(mid.x * 0.6 + 1.0, 2.2, (mid.y + 4.6 + wide * 1.3).min(1.8)), Vec3::new(mid.x, 1.15, mid.y), 0.72);
        rig.speed = 1.6;
        return;
    }
    let shot = wide(c.focus);
    rig.aim(shot.0, shot.1, shot.2);
    rig.speed = 3.0;
}

fn finish(c: &Scrap, court: &mut Court) {
    let score = c.s.score;
    let team = |i: usize| c.s.bodies[i].team;
    let marks: Vec<Option<f32>> = (0..6).map(|i| Some(score[team(i)] as f32 - score[1 - team(i)] as f32)).collect();
    for i in 0..6 {
        if score[team(i)] > score[1 - team(i)] && score[1 - team(i)] <= LOCK {
            court.stat(i, "lockdown", 1.0);
        }
    }
    let points: Vec<f32> = (0..6).map(|i| court.game.stats[i].get("points").copied().unwrap_or(0.0)).collect();
    let reports = rank(&marks, false, |i| format!("{} {} a {}, {} suyos", TEAMS[team(i)], score[team(i)], score[1 - team(i)], points[i]));
    court.finish(reports);
}

#[cfg(test)]
impl Scrap {
    /// Cómo va la jugada, para las pruebas con personas de mentira.
    pub fn glance(&self) -> &'static str {
        match (&self.s.held, self.s.stage) {
            (_, Stage::Over) if self.end > 1.6 => "fin",
            (_, Stage::Dead(_)) if self.net < 0.4 => "canasta",
            (_, Stage::Check(_)) => "saque",
            (Held::By(i), Stage::Live) => match self.s.bodies[*i].doing {
                Doing::Slam(t, true) if t < 0.06 => "mate",
                Doing::Slam(t, false) if t < 0.08 => "bandeja",
                Doing::Shoot(t, _) if t < 0.08 => "suelta",
                Doing::Burst(..) => "regate",
                Doing::Free if self.s.keep > 0.6 => "bota",
                _ => "",
            },
            (Held::Pass { t, .. }, Stage::Live) if *t > 0.12 => "pase",
            (Held::Shot { t, .. }, Stage::Live) if *t > 0.5 => "vuela",
            (Held::Loose(_), Stage::Live) => "suelto",
            _ => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dunker_reaches_the_ring() {
        // En el momento de machacar, con los pies a esa altura, el brazo llega de sobra.
        assert!(lift(Some((0, 0.0, 1.28)), 0) + 1.95 > HOOP.y + 0.1);
        assert_eq!((lift(Some((0, FALL, 1.28)), 0), lift(None, 0), lift(Some((1, 0.0, 1.28)), 0)), (0.0, 0.0, 0.0));
    }

    #[test]
    fn the_camera_holds_the_whole_half_court() {
        use super::super::physics::HALF;
        for focus in [Vec3::new(-6.0, 1.0, -8.0), Vec3::new(6.0, 1.0, -12.0), Vec3::new(0.0, 1.0, -5.0), Vec3::new(0.0, 4.4, -9.0)] {
            let (eye, look, fov) = wide(focus);
            let view = Transform::from_translation(eye).looking_at(look, Vec3::Y).to_matrix().inverse();
            for p in [HOOP + Vec3::Y * 0.9, Vec3::new(focus.x, 0.2, focus.z), Vec3::new(-focus.x * 0.6, 1.0, -9.0), Vec3::new(HALF.x * 0.6 * focus.x.signum(), 1.0, -11.0)] {
                let q = view.transform_point3(p);
                let (x, y) = (q.x / -q.z / (fov / 2.0).tan() / (16.0 / 9.0), q.y / -q.z / (fov / 2.0).tan());
                assert!(q.z < 0.0 && x.abs() < 0.97 && y.abs() < 0.97, "{focus}: {p} cae en {x:.2}, {y:.2}");
            }
        }
    }
}
