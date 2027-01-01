//! Partido de dobles en pantalla: lleva `Rally` a la pista, con sus tenistas, cámaras, sonidos,
//! mandos y marcador.

use std::f32::consts::PI;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::crowd::Gaze;
use super::physics::*;
use super::rally::*;
use super::rules::*;
use super::scene::{self, Digit, InHand, Kid, MARKS, Prop, Streak};
use super::strokes::*;
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::{Action, Anim, AvatarAnim, AvatarParts, Target, anim, Racket};
use crate::catalog::Sport;
use crate::gear;
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Side, Swing};
use crate::network::{Haptic, Pad};
use crate::play::hud::{self, Corner, Piece};
use crate::play::replay::{Recorded, Replay};
use crate::play::{Actor, Cameras, Court, crowd::Mood, fx, rank};
use crate::progress::Progress;
use crate::state::*;
use crate::ui::scenery::CameraRig;
use crate::ui::world::{WorldLabel, name_pill};

/// Opciones de duración: juegos y si dos personas van a cada lado de la red.
pub const LENGTHS: [(u8, bool); 4] = [(1, false), (3, false), (5, false), (3, true)];

/// Un golpe ya dado: quién, cómo, dónde estaba la bola y cuándo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    pub who: usize,
    pub stroke: Stroke,
    pub at: Vec3,
    pub when: f32,
}

#[derive(Resource)]
pub struct Duel {
    pub r: Rally,
    /// El último golpe.
    pub hit: Option<Impact>,
    /// Cámaras: de quién es cada vista y desde qué fondo mira.
    owners: Vec<usize>,
    view: f32,
    focus: Vec3,
    /// Últimos botes: dónde y cuándo.
    marks: [(Vec3, f32); MARKS],
    next_mark: usize,
    /// Efecto de la bola en vuelo, para la estela.
    top: f32,
    speed: f32,
    /// Repetición pedida: cuándo, segundos y encuadre.
    replay: Option<(f32, f32, (Vec3, Vec3, f32))>,
    points: u32,
    last_replay: u32,
    from: Vec3,
    /// Marcador cantado y rótulo del punto en marcha.
    call: String,
    /// Un recogepelotas ya la tiene.
    picked: bool,
    prepared: bool,
    /// Ya se está con los ganadores.
    closing: bool,
    joys: [Option<bool>; 4],
    pub hands: [Grasp; 4],
}

/// La raqueta de quien juega moviendo el móvil.
#[derive(Clone, Copy, Debug, Default)]
pub struct Grasp {
    /// Cómo está el móvil ahora mismo y a cuántos rad/s gira. `None`: juega de otra forma.
    pub now: Option<(Quat, f32)>,
    /// Lado del cuerpo en el que la tiene quieta, +1 a la derecha, y cuánto lleva ahí.
    side: f32,
    still: f32,
    /// Por dónde pasa su golpe, y cuándo.
    pub hit: Option<(Vec3, f32)>,
}

impl Grasp {
    /// Lado al que la ha llevado, si no es de paso.
    pub fn follow(&mut self, now: Option<(Quat, f32)>, dt: f32) -> Option<bool> {
        self.now = now;
        let (q, speed) = now?;
        let x = (q * Vec3::NEG_Z).x;
        let side = if x.abs() > 0.6 { x.signum() } else { 0.0 };
        self.still = if side == self.side && speed < 5.0 { self.still + dt } else { 0.0 };
        self.side = side;
        (side != 0.0 && self.still > 0.12).then_some(side > 0.0)
    }

    /// ¿Ese gesto solo prepara el golpe? Con la bola aún lejos, llevar la raqueta a su lado del cuerpo, o
    /// arriba en un saque, no es darle.
    pub fn prepares(&self, s: &Swing, coming: Option<(Stroke, f32)>) -> bool {
        let (Some((q, _)), Some((stroke, left))) = (self.now, coming) else { return false };
        let x = (q * Vec3::NEG_Z).x;
        left > 0.16 && if stroke.reach().y > 2.0 { s.lift > 0.5 } else { x * stroke.reach().x.signum() > 0.45 }
    }

    /// Lo que tiene que hacer el brazo del tenista. `coming`: la bola que le llega, si aún no ha golpeado.
    pub fn racket(&self, clock: f32, high: bool, coming: Option<(Vec3, f32)>) -> Option<Racket> {
        let (hold, speed) = self.now?;
        let struck = self.hit.map(|(at, when)| (at, when - clock, 1.0)).filter(|h| h.1 > -0.2);
        // Aunque aún no haya golpe, el brazo busca la bola; y si ya se mueve, más.
        let ball = struck.or_else(|| coming.map(|(at, left)| (at, left, 0.6 + 0.35 * ((speed - 3.0) / 4.0).clamp(0.0, 1.0))));
        Some(Racket { hold, high: f32::from(high), ball })
    }
}

type Movers<'w, 's> = Query<'w, 's, (Entity, Option<&'static Actor>, Option<&'static mut Kid>, &'static mut Transform, &'static mut AvatarAnim), Without<Prop>>;

/// Todo lo que se mueve en la pista.
#[derive(SystemParam)]
pub struct Stuff<'w, 's> {
    people: Movers<'w, 's>,
    parts: Query<'w, 's, &'static AvatarParts, With<Actor>>,
    props: Query<'w, 's, (&'static Prop, &'static mut Transform), Without<AvatarAnim>>,
    hands: Query<'w, 's, (&'static InHand, &'static mut Visibility)>,
    streaks: Query<'w, 's, (&'static Streak, &'static mut gear::Trail)>,
}

/// Cámara de siempre: detrás de los suyos y algo alta. `narrow`: media pantalla.
pub fn behind(end: f32, focus: Vec3, narrow: bool) -> (Vec3, Vec3, f32) {
    let x = focus.x;
    // Con la bola encima, se abre un poco.
    let lift = (focus.y - 3.0).clamp(0.0, 3.0);
    if narrow {
        (Vec3::new(x * 0.55, 6.9 + lift * 0.3, end * 20.9), Vec3::new(x * 0.62, lift * 0.3, end * 4.8), 0.68)
    } else {
        (Vec3::new(x * 0.12, 6.2 + lift * 0.35, end * 21.6), Vec3::new(x * 0.17, lift * 0.55, end * 3.6), 0.60)
    }
}

/// Quien se echa atrás más allá del fondo se lleva la cámara consigo: si no, se sale por abajo.
pub fn retreat((eye, look, fov): (Vec3, Vec3, f32), end: f32, z: f32) -> (Vec3, Vec3, f32) {
    let back = Vec3::Z * end * (z * end - 12.4).clamp(0.0, 4.0);
    (eye + back, look + back, fov)
}

pub fn facing(yaw: f32) -> Quat {
    Quat::from_rotation_y(yaw)
}

/// El giro de quien mira de su fondo a la red.
fn home_yaw(end: f32) -> f32 {
    if end > 0.0 { PI } else { 0.0 }
}

pub fn setup(mut kit: Kit, session: Res<Session>, seats: Res<Seats>, lobby: Res<Lobby>, progress: Res<Progress>, mut game: ResMut<crate::play::Match>, mut cams: Cameras, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>) {
    let (best_of, rivals) = LENGTHS[game.option.min(LENGTHS.len() - 1)];
    let human: [bool; 4] = std::array::from_fn(|i| session.person(&seats, i));
    let people: Vec<usize> = (0..4).filter(|i| human[*i]).collect();
    let teams = teams(&people, game.champion, rivals);
    game.teams = Some(teams.to_vec());
    let level = lobby.difficulty;
    let skill = cast(&teams, &human, game.champion, level.pick(0.35, 0.62, 0.86));
    let first = rand::random::<u32>() as usize % 4;
    let mut r = Rally::new(best_of, teams, first, human, skill, level.pick(0.0, 0.5, 1.0), rand::random());
    (0..4).filter(|i| session.aided(*i)).for_each(|i| r.help(i, session.ease(level, i, 0.0, 0.5, 1.0)));
    (0..4).for_each(|i| r.bodies[i].tall = session.players[i].spec.scale());

    let root = fx::scene_root(&mut kit);
    let mut kids = vec![];
    scene::people(&mut kit, &mut kids);
    scene::pieces(&mut kit, &mut kids);
    scene::lights(&mut kit, lobby.daytime, &mut kids);
    let pair = |t: usize| { let mut p = (0..4).filter(|i| teams[*i] == t); [0; 2].map(|_: i32| PLAYER_COLORS[p.next().unwrap_or(0)]) };
    scene::boards(&mut kit, [pair(0), pair(1)], &mut kids);
    // Media pantalla para cada equipo si hay gente en los dos.
    let owners: Vec<usize> = (0..2).filter_map(|t| people.iter().copied().find(|i| teams[*i] == t)).collect();
    let owners = if owners.len() > 1 { owners } else { vec![] };
    for i in 0..4 {
        let (b, end) = (&r.bodies[i], r.end(i));
        let at = Transform::from_xyz(b.at.x, 0.0, b.at.y).with_rotation(facing(home_yaw(end)));
        let e = fx::player(&mut kit, &session, i, at, Anim::TennisReady);
        let look = gear::Look::of(PLAYER_COLORS[i], if human[i] { progress.skill(&session.players[i].spec.id, Sport::Tennis) } else { 0.0 });
        gear::hold(&mut kit, e, gear::RIGHT, gear::Piece::Racket, look);
        let ball = gear::hold(&mut kit, e, gear::LEFT, gear::Piece::TennisBall, gear::Look::plain(scene::BALL));
        kit.commands.entity(ball).insert((InHand(i), Visibility::Hidden));
        scene::halo(&mut kit, e, i);
        name(&mut kit, e, i, &session, &teams, &owners);
        kids.push(e);
    }
    kit.adopt(root, &kids);
    cams.split(&owners);
    cams.main.fly(vec![(Vec3::new(9.8, 2.2, 9.0), Vec3::new(-3.0, 1.2, -2.0), 0.72), (Vec3::new(6.0, 3.6, 15.0), Vec3::new(-1.0, 1.2, -1.0), 0.68), (Vec3::new(1.2, 6.0, 22.0), Vec3::new(0.0, 0.5, 2.0), 0.62)], 7.0);
    let view = people.first().map_or(1.0, |i| r.end(*i));
    gaze.0 = Vec3::Y;
    mood.0 = 0.0;
    kit.commands.insert_resource(Duel {
        hit: None, owners, view, focus: Vec3::Y, marks: [(Vec3::ZERO, -99.0); MARKS], next_mark: 0, top: 0.0, speed: 0.0, replay: None, points: 0, last_replay: 0, from: Vec3::ZERO, call: String::new(), picked: false,
        prepared: false, closing: false, joys: [None; 4], hands: default(), r,
    });
}

/// El nombre, sobre la cabeza; a los pies en quienes se ven de espaldas, que encima llevan el aro
/// del saque.
fn name(kit: &mut Kit, e: Entity, i: usize, session: &Session, teams: &[usize; 4], owners: &[usize]) {
    let views: Vec<(Option<usize>, usize)> = if owners.is_empty() { vec![(None, 0)] } else { owners.iter().enumerate().map(|(k, o)| (Some(k), teams[*o])).collect() };
    for (view, near) in views {
        let label = WorldLabel { view, ..WorldLabel::over(e, if teams[i] == near { -0.32 } else { 2.15 }) };
        let t = name_pill(&mut kit.commands, label, session.name(i), PLAYER_COLORS[i]);
        kit.commands.entity(t).insert(DespawnOnExit(Screen::Match));
    }
}

/// Gesto del avatar para cada golpe.
pub fn action(s: Stroke) -> Action {
    match s {
        Stroke::Forehand => Action::Forehand,
        Stroke::Backhand => Action::Backhand,
        Stroke::VolleyRight => Action::Volley(Side::Right),
        Stroke::VolleyLeft => Action::Volley(Side::Left),
        Stroke::Smash => Action::Smash,
        Stroke::Serve => Action::Serve,
    }
}

pub fn play(mut kit: Kit, mut court: Court, mut duel: ResMut<Duel>, mut cams: Cameras, mut replay: ResMut<Replay>, mut stuff: Stuff, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>, mut loops: ResMut<Loops>) {
    let duel = &mut *duel;
    if !duel.prepared {
        duel.prepared = true;
        // Los huesos también se graban: en la repetición se ve el golpe, no un maniquí.
        for p in &stuff.parts {
            p.joints.iter().for_each(|j| { kit.commands.entity(*j).insert(Recorded); });
        }
        for (e, actor, ..) in &stuff.people {
            if actor.is_some() {
                kit.commands.entity(e).insert(Recorded);
            }
        }
        let shot = behind(duel.view, Vec3::Y, false);
        cams.main.aim(shot.0, shot.1, shot.2);
    }
    let dt = court.dt();
    for i in 0..4 {
        duel.r.seat(i, !court.bot(i));
        let hand = court.hand(i);
        duel.r.by_hand(i, hand.is_some());
        if let Some(right) = duel.hands[i].follow(hand, dt) {
            duel.r.prefer(i, right);
        }
    }
    for (i, act) in court.moves() {
        if let Act::Swing(s) = act {
            let source = court.control(i).source;
            if !duel.hands[i].prepares(&s, duel.r.impact(i)) {
                duel.r.swing(i, &s, source);
            }
        }
    }
    duel.r.advance(dt);
    for e in std::mem::take(&mut duel.r.events) {
        tell(e, duel, &mut kit, &mut court, &mut cams, &mut stuff, &mut mood);
    }
    pads(duel, &mut court);
    actors(duel, &mut stuff, dt);
    props(duel, &mut stuff, court.level() != Difficulty::Hard, court.t());
    scoreboard(duel, &mut court);
    film(duel, &mut cams, dt);
    if let Some((_, seconds, shot)) = duel.replay.filter(|r| duel.r.clock > r.0) {
        // Lo último: la repetición guarda la cámara y la devuelve al acabar.
        duel.replay = None;
        replay.start(seconds, 0.6, shot, &mut cams.main);
    }
    gaze.0 = duel.focus;
    let tension = if duel.r.stage == Stage::Live { (duel.r.strokes as f32 / 14.0).min(0.5) } else { 0.25 };
    loops.hum(Loop::Murmur, 0, 0.35 + tension + mood.0 * 0.5, 1.0 + mood.0 * 0.12);
    if duel.r.stage == Stage::Over {
        finish(duel, &mut court);
    }
}

/// Cuenta lo que acaba de pasar: sonidos, rótulos, animaciones y datos.
fn tell(e: News, duel: &mut Duel, kit: &mut Kit, court: &mut Court, cams: &mut Cameras, stuff: &mut Stuff, mood: &mut Mood) {
    let human = |court: &Court, i: usize| !court.bot(i);
    let clock = duel.r.clock;
    let mut anim = |i: usize, f: &mut dyn FnMut(&mut AvatarAnim)| stuff.people.iter_mut().filter(|p| p.1.is_some_and(|a| a.0 == i)).for_each(|mut p| f(&mut p.4));
    match e {
        News::Set => {
            duel.call = if duel.r.second { "Segundo saque".into() } else { duel.r.score.call(duel.r.teams[duel.r.server]) };
            duel.joys = [None; 4];
            duel.picked = false;
            if human(court, duel.r.server) {
                court.buzz(duel.r.server, Haptic::Turn);
            }
        }
        News::Toss(_) => {
            duel.top = 0.0;
            duel.speed = 0.0;
        }
        News::Caught(i) => {
            anim(i, &mut |a| a.unwind());
            if human(court, i) {
                fx::pop_text(kit, head(duel, i), "Otra vez", 26.0, hex(0x3f6f8a), 1.0);
            }
        }
        News::Strike { who, stroke, when, at } => {
            // Desde ahora, no desde que se decidió: entre medias ha corrido el fotograma.
            duel.hands[who].hit = Some((at, when));
            // Con la raqueta en el móvil, el brazo es el suyo; en un saque, el cuerpo sí acompaña.
            if duel.hands[who].now.is_none() || stroke.reach().y > 2.0 {
                anim(who, &mut |a| { a.strike(action(stroke), when - clock).meet(at); });
            }
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.35, 1.3);
        }
        News::Hit { who, stroke, shot, power, u, at, when } => {
            duel.from = at;
            duel.hit = Some(Impact { who, stroke, at, when });
            duel.top = shot.top;
            duel.speed = duel.r.ball.v.length();
            let hard = power.clamp(0.0, 1.0);
            sfx_with(&mut kit.commands, Sfx::Racket, 0.55 + 0.5 * hard, if shot.style == Style::Drop { 0.8 } else { 0.92 + 0.22 * hard });
            court.stat(who, "hits", 1.0);
            if hard > 0.62 || stroke == Stroke::Smash {
                fx::burst(kit, at, hex(0xfff4c2), 6, 0.05, 1.6);
            }
            if stroke == Stroke::Smash {
                cams.each().for_each(|c| c.shake = c.shake.max(0.16));
            }
            if let Some(u) = u {
                court.buzz(who, if u.abs() < SWEET { Haptic::Good } else { Haptic::Hit });
                let text = match shot.style {
                    _ if u.abs() < SWEET => "¡Perfecto!",
                    Style::Lob => "Globo",
                    Style::Drop => "Dejada",
                    _ if u < -0.75 => "Pronto",
                    _ if u > 0.75 => "Tarde",
                    _ if shot.top > 0.75 => "Liftada",
                    _ if shot.top < -0.35 => "Cortada",
                    _ => "",
                };
                if u.abs() < SWEET {
                    court.stat(who, "perfect", 1.0);
                    fx::burst(kit, at, PLAYER_COLORS[who], 8, 0.06, 2.0);
                }
                if !text.is_empty() {
                    fx::pop_text(kit, head(duel, who), text, 26.0, if u.abs() < SWEET { hex(0xd98a00) } else { hex(0x3f6f8a) }, 0.9);
                }
            }
        }
        News::Air { who, late } => {
            let stroke = duel.r.waiting_for(who).map_or(Stroke::Forehand, |w| w.0);
            if duel.hands[who].now.is_none() {
                anim(who, &mut |a| { a.act(action(stroke)); });
            }
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.7, 1.0);
            if let (Some(late), true) = (late, human(court, who)) {
                fx::pop_text(kit, head(duel, who), if late < 0.0 { "¡Muy pronto!" } else { "¡Muy tarde!" }, 26.0, hex(0xc0453c), 1.0);
                court.buzz(who, Haptic::Hit);
            }
        }
        News::Bounce { at, hard, good } => {
            sfx_with(&mut kit.commands, Sfx::Bounce, (hard / 9.0).clamp(0.12, 1.0), 0.9 + 0.02 * hard);
            if duel.r.stage != Stage::Walk && hard > 2.0 {
                duel.marks[duel.next_mark] = (at, clock);
                duel.next_mark = (duel.next_mark + 1) % MARKS;
                fx::burst(kit, at, if good { hex(0xf3b49c) } else { hex(0x9fd8cc) }, 4, 0.045, 0.9);
            }
        }
        News::Net(_) => sfx(&mut kit.commands, Sfx::NetHit),
        News::Cord(p) => {
            sfx_with(&mut kit.commands, Sfx::NetHit, 0.6, 1.4);
            fx::burst(kit, p, Color::WHITE, 6, 0.04, 1.0);
        }
        News::Let => fx::shout(&mut kit.commands, "Red: se repite", hex(0x3a9bd0), 1.0),
        News::Fault => {
            fx::shout(&mut kit.commands, "Falta", hex(0xe0704a), 0.9);
            sfx_with(&mut kit.commands, Sfx::Aww, 0.4, 1.1);
        }
        News::Point { team, how, by, won } => point(team, how, by, won, duel, kit, court, mood),
        News::Change => {
            fx::shout(&mut kit.commands, "Cambio de lado", hex(0x2fa7a0), 1.8);
            let old = -duel.r.end(0);
            cams.aside(true);
            cams.main.cut_to(Vec3::new(10.6, 5.8, old * 13.6), Vec3::new(-0.2, 0.3, old), 0.74);
            cams.main.drift(0.05, 0.10);
        }
    }
}

/// Un poco por encima de la cabeza.
fn head(duel: &Duel, i: usize) -> Vec3 {
    let at = duel.r.bodies[i].at;
    Vec3::new(at.x, 2.75, at.y)
}

#[allow(clippy::too_many_arguments)]
fn point(team: usize, how: How, by: usize, won: Won, duel: &mut Duel, kit: &mut Kit, court: &mut Court, mood: &mut Mood) {
    let r = &duel.r;
    let people: Vec<usize> = (0..4).filter(|i| !court.bot(*i)).collect();
    // Alegría o fastidio según a quién miremos: con gente en los dos lados, siempre alegría.
    let ours = people.is_empty() || people.iter().any(|i| r.teams[*i] == team);
    let long = r.strokes >= 8;
    let (text, c) = match how {
        How::Ace => ("¡Saque directo!", hex(0xffb800)),
        How::DoubleFault => ("Doble falta", hex(0xe0704a)),
        How::Net => ("Red", hex(0xe0704a)),
        How::Out => ("¡Fuera!", hex(0xe0704a)),
        How::Winner if long => ("¡Qué punto!", hex(0xffb800)),
        How::Winner => ("¡Punto!", hex(0x35b86a)),
    };
    let text = match won {
        Won::Match => "¡Partido!",
        Won::Game if r.score.points == [0; 2] => "¡Juego!",
        _ => text,
    };
    fx::shout(&mut kit.commands, text, if won == Won::Point { c } else { hex(0xffb800) }, if won == Won::Point { 1.2 } else { 1.8 });
    let great = matches!(how, How::Ace | How::Winner) || won != Won::Point || long;
    mood.cheer(if won != Won::Point { 1.0 } else if long { 0.9 } else if great { 0.6 } else { 0.22 });
    sfx_with(&mut kit.commands, if great { Sfx::Cheer } else { Sfx::Clap }, if great { 0.9 } else { 0.6 }, 1.0);
    if !ours {
        sfx_with(&mut kit.commands, Sfx::Aww, 0.35, 1.0);
    }
    if how == How::Ace {
        court.stat(by, "aces", 1.0);
    }
    if how == How::Winner {
        court.stat(by, "winners", 1.0);
    }
    if won != Won::Point {
        for i in (0..4).filter(|i| r.teams[*i] == team) {
            let at = r.bodies[i].at;
            fx::hooray(kit, Vec3::new(at.x, 2.4, at.y));
        }
    }
    for i in 0..4 {
        duel.joys[i] = Some(r.teams[i] == team);
        if !court.bot(i) {
            court.buzz(i, if r.teams[i] == team { Haptic::Good } else { Haptic::Hit });
        }
    }
    duel.points += 1;
    // Repetición de lo mejor, y no todo el rato.
    let worth = matches!(how, How::Winner | How::Ace) && r.strokes != 2 && (long || how == How::Ace || r.ball.v.length() > 9.0);
    if won == Won::Match && duel.owners.is_empty() || won != Won::Match && worth && duel.points >= duel.last_replay + 4 {
        duel.last_replay = duel.points;
        let end = duel.from.z.signum();
        let side = if duel.from.x > 0.0 { -1.0 } else { 1.0 };
        let shot = match how {
            // Detrás del golpe, a ras de pista, mirando adonde va.
            How::Winner | How::Ace => (Vec3::new(duel.from.x + side * 1.2, 2.0, duel.from.z + end * 4.8), Vec3::new((duel.from.x + r.ball.at.x.clamp(-5.0, 5.0)) * 0.5, 0.8, duel.from.z - end * 6.0), 0.74),
            _ => (Vec3::new(8.0, 2.0, end * 3.0), Vec3::new(0.0, 0.9, end * 1.0), 0.80),
        };
        duel.replay = Some((r.clock + if won == Won::Match { 1.4 } else { 0.9 }, 2.7, shot));
    }
}

fn pads(duel: &Duel, court: &mut Court) {
    let r = &duel.r;
    for i in (0..4).filter(|i| !court.bot(*i)).collect::<Vec<_>>() {
        let pad = || Pad::new(Gesture::Racket);
        let way = court.say(i, "Va hacia donde lleves el golpe.", "Pronto va a un lado; tarde, al otro.");
        let mine = r.countdown(i).is_some();
        match r.stage {
            Stage::Ready(since) if i == r.server => {
                let hint = if r.clock - since > r.limit() - WARN { "Golpea ya o sacará solo." } else { "Primero la lanzas; luego le das arriba." };
                court.pad(i, "¡Sacas tú!", "Golpea para lanzar la bola.", true, pad().hint(hint));
            }
            Stage::Toss(_) if i == r.server => court.pad(i, "¡Ahora!", "Dale cuando se cierre el aro.", true, pad()),
            Stage::Live if mine => court.pad(i, "¡Tu bola!", "Golpea cuando se cierre el aro.", true, pad().hint(way)),
            Stage::Live | Stage::Toss(_) | Stage::Ready(_) => court.pad(i, "Atento", "Espera tu bola.", true, pad().hint(way)),
            Stage::Change => court.watch(i, "Cambio de lado", "Respira un momento."),
            _ => court.pad(i, "Atento", "Prepárate para el punto.", false, pad().hint(way)),
        }
    }
}

/// El siguiente paso de quien va corriendo a un sitio sin atravesar la red.
fn around_net(at: Vec2, to: Vec2) -> Vec2 {
    const OUT: f32 = POST + 0.6;
    let side = |v: f32| if v < 0.0 { -1.0 } else { 1.0 };
    let (inside, reaches) = (at.x.abs() < OUT, to.x.abs() < OUT);
    // Junto a la malla, a un palmo como poco.
    let to = if reaches { Vec2::new(to.x, side(to.y) * to.y.abs().max(0.45)) } else { to };
    if at.y * to.y > 0.0 || !inside && !reaches {
        to
    } else if inside {
        // Al otro lado se pasa por fuera del poste: el que pilla más cerca, o el de donde se va.
        Vec2::new(side(if reaches { at.x } else { to.x }) * (OUT + 0.1), side(at.y) * 0.6)
    } else {
        Vec2::new(at.x, side(to.y) * 0.5)
    }
}

fn actors(duel: &mut Duel, stuff: &mut Stuff, dt: f32) {
    let r = &duel.r;
    let ball = r.ball.at;
    let held = matches!(r.stage, Stage::Walk | Stage::Change | Stage::Ready(_)) || matches!(r.stage, Stage::Toss(t) if r.clock - t < RELEASE);
    for (h, mut v) in &mut stuff.hands {
        let want = if held && h.0 == r.server { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    let resting = matches!(r.stage, Stage::Dead(_) | Stage::Walk) && ball.y < 0.4 && !duel.picked;
    let nearest = stuff.people.iter().filter_map(|(e, _, k, t, _)| k.map(|_| (e, t.translation.xz().distance(ball.xz())))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|k| k.0);
    for (e, actor, kid, mut t, mut a) in &mut stuff.people {
        if let Some(kid) = kid {
            // Corre a por la bola muerta y vuelve a su sitio.
            let at = t.translation.xz();
            let fetch = resting && nearest == Some(e);
            let d = around_net(at, if fetch { ball.xz() } else { kid.home }) - at;
            let step = d.clamp_length_max(5.4 * dt);
            t.translation += Vec3::new(step.x, 0.0, step.y);
            if fetch && t.translation.xz().distance(ball.xz()) < 0.6 {
                duel.picked = true;
            }
            let look = if d.length() > 0.3 { d } else { ball.xz() - at };
            t.rotation = t.rotation.slerp(facing(look.x.atan2(look.y)), 1.0 - (-9.0 * dt).exp());
            a.play(if d.length() > 0.3 { Anim::Idle } else { Anim::FieldReady });
            a.look = Some(Target::World(ball));
            continue;
        }
        let Some(i) = actor.map(|a| a.0) else { continue };
        let b = &r.bodies[i];
        let end = r.end(i);
        t.translation = Vec3::new(b.at.x, 0.0, b.at.y);
        // De frente a la red, algo girado hacia la bola; en los paseos, hacia donde camina.
        let strolling = matches!(r.stage, Stage::Walk | Stage::Change) && b.v.length() > 1.2;
        let d = if strolling { b.v } else { Vec2::new((ball.x - b.at.x).clamp(-4.0, 4.0) * 0.28, -end * 7.0) };
        t.rotation = t.rotation.slerp(facing(d.x.atan2(d.y)), 1.0 - (-10.0 * dt).exp());
        let serving = i == r.server && matches!(r.stage, Stage::Ready(_) | Stage::Toss(_));
        let base = match (duel.joys[i], r.stage) {
            (Some(true), Stage::Dead(_) | Stage::Over) => anim::joy(i + duel.points as usize),
            (Some(false), Stage::Dead(_) | Stage::Over) => anim::woe(i + duel.points as usize),
            (_, Stage::Walk | Stage::Change) if b.v.length() > 0.4 => Anim::Idle,
            _ if serving => Anim::ServeReady,
            _ => Anim::TennisReady,
        };
        // Primero acaba el golpe; luego se celebra.
        if !(a.busy() && matches!(r.stage, Stage::Dead(_))) {
            a.play(base);
        }
        a.look = (!strolling).then_some(Target::World(ball));
        let by_hand = duel.hands[i].now.is_some();
        let high = serving && matches!(r.stage, Stage::Toss(_)) || r.coming(i).is_some_and(|c| c.0.reach().y > 2.0 && c.2 < 0.7);
        // Se celebra con todo el cuerpo, pero primero acaba el golpe.
        let done = duel.joys[i].is_some() && matches!(r.stage, Stage::Dead(_) | Stage::Over) && duel.hands[i].hit.is_none_or(|h| r.clock - h.1 > 0.5);
        a.racket = if done || r.stage == Stage::Over { None } else { duel.hands[i].racket(r.clock, high, r.coming(i).map(|c| (c.1, c.2))) };
        match (r.stage, r.waiting_for(i)) {
            (Stage::Toss(at), _) if i == r.server && r.countdown(i).is_some() && r.due.is_none() => {
                let k = r.clock - at;
                let top = Action::Serve.beat().top;
                // Si la persona se retrasa, la raqueta ya va cayendo por detrás, lista para subir.
                let late = ((k - RELEASE - TOSS + LEAD) / 0.10).clamp(0.0, 1.0);
                a.scrub(Action::Serve, if k < RELEASE { 0.31 * k / RELEASE } else { 0.31 + (top - 0.31) * ((k - RELEASE) / 0.35).min(1.0) + 0.07 * late });
            }
            // Un remate con retraso: la raqueta ya va cayendo por detrás.
            (Stage::Live, Some((Stroke::Smash, left))) if left < LEAD => a.scrub(Action::Smash, Action::Smash.beat().top + 0.07 * ((LEAD - left) / 0.10).min(1.0)),
            (Stage::Live, Some((stroke, left))) if left < 0.85 && !by_hand => a.wind(action(stroke), 1.0 - ((left - 0.22) / 0.6).clamp(0.0, 1.0)),
            _ => a.unwind(),
        }
    }
}

/// Lo que se acerca el aro a la cámara, de 0 a 1.
const NEARER: f32 = 0.18;

/// El aro que se cierra sobre el golpe, o la diana de llegada. `left` son los segundos que faltan
/// para el momento ideal y `early`, desde cuándo vale.
pub fn hoop(p: Prop, spot: Vec3, end: f32, left: f32, early: f32, t: f32) -> Transform {
    // Más cerca de la cámara y más pequeño: se ve igual, y ni el cuerpo ni el suelo lo tapan.
    let eye = Vec3::new(spot.x * 0.4, 6.6, end * 22.0);
    let k = (left / 0.9).clamp(0.0, 1.0);
    let near = left < early;
    let size = match p {
        Prop::Goal => if left < 0.9 { 0.21 * if near { 1.12 + 0.08 * (t * 26.0).sin() } else { 0.9 } } else { 1e-3 },
        _ => if left < 0.9 && left > -0.05 { 0.21 + 1.15 * k } else { 1e-3 },
    };
    Transform::from_translation(spot.lerp(eye, NEARER)).with_scale(Vec3::splat((1.0 - NEARER) * size))
}

fn props(duel: &Duel, stuff: &mut Stuff, guide: bool, t: f32) {
    let r = &duel.r;
    let hidden = duel.picked || matches!(r.stage, Stage::Ready(_) | Stage::Change) || matches!(r.stage, Stage::Toss(t) if r.clock - t < RELEASE) || r.unplayed() && r.stage == Stage::Walk;
    let at = r.ball.at;
    // A quién le toca golpear, si es una persona: el aro se cierra sobre su punto de impacto.
    let cue = (0..4).filter(|i| r.bodies[*i].human && guide).find_map(|i| r.countdown(i).map(|(left, early)| (i, left, early)));
    let spot = cue.map(|(i, ..)| match (r.stage, r.due) {
        (Stage::Live, Some(d)) => if d.when > r.clock { d.plan.at } else { at },
        _ => Stroke::Serve.contact(r.bodies[i].at, r.end(i), r.bodies[i].tall),
    });
    for (p, mut tr) in &mut stuff.props {
        match *p {
            Prop::Ball => {
                tr.translation = if hidden { Vec3::NEG_Y * 50.0 } else { at };
                tr.rotate(Quat::from_scaled_axis(r.ball.spin * 0.004));
            }
            Prop::Mark(k) => {
                let (p, when) = duel.marks[k];
                let age = r.clock - when;
                let s = (age * 14.0).clamp(0.0, 1.0) * (1.0 - ((age - 1.6) / 0.6).clamp(0.0, 1.0));
                tr.translation = Vec3::new(p.x, 0.013 + 0.001 * k as f32, p.z);
                tr.scale = Vec3::new(0.19, 1.0, 0.26) * s.max(1e-3);
            }
            Prop::Ring | Prop::Goal => {
                let Some(((i, left, early), spot)) = cue.zip(spot) else {
                    tr.scale = Vec3::splat(1e-3);
                    continue;
                };
                *tr = hoop(*p, spot, r.end(i), left, early, t);
            }
        }
    }
    let kind = if duel.top > 0.5 { 1 } else if duel.top < -0.2 { 2 } else { 0 };
    for (s, mut trail) in &mut stuff.streaks {
        let on = !hidden && matches!(r.stage, Stage::Live | Stage::Dead(_)) && s.0 == kind;
        if trail.on != on {
            trail.on = on;
        }
        (trail.life, trail.thick) = (0.16 + 0.006 * duel.speed, 0.028 + 0.0012 * duel.speed);
    }
}

fn scoreboard(duel: &mut Duel, court: &mut Court) {
    let r = &duel.r;
    let row = |t: usize| hud::Side { players: (0..4).filter(|i| r.teams[*i] == t).collect(), games: vec![r.score.games[t]], points: r.score.label(t).into(), serving: r.teams[r.server] == t };
    court.hud.own_cards = true;
    court.hud.pin("tenis", 0, None, Corner::TopLeft, Piece::Rally(vec![row(0), row(1)]));
    // Media pantalla es de una pareja, no de una sola persona.
    for &i in &duel.owners {
        let note = format!("con {}", court.session.name(r.mate(i)));
        if court.hud.notes[i] != note {
            court.hud.notes[i] = note;
        }
    }
    // Entre puntos, lo que canta la jueza y si el que viene decide algo.
    let quiet = matches!(r.stage, Stage::Ready(_) | Stage::Toss(_));
    let big = (0..2).find(|t| r.score.match_point(*t)).map(|_| "Punto de partido").or((0..2).find(|t| r.score.game_point(*t)).map(|_| "Punto de juego"));
    let (clock, sub) = match big {
        _ if !quiet || duel.call.is_empty() => (String::new(), String::new()),
        _ if r.score.golden() => (if (0..2).any(|t| r.score.match_point(t)) { "Punto de partido".into() } else { "Punto de oro".into() }, "Iguales: quien lo gane se lleva el juego".into()),
        Some(b) => (b.into(), duel.call.clone()),
        None => (duel.call.clone(), String::new()),
    };
    if court.hud.clock != clock {
        court.hud.clock = clock;
    }
    if court.hud.subtitle != sub {
        court.hud.subtitle = sub;
    }
    if r.stage == Stage::Live && r.strokes >= 5 {
        court.hud.pin("peloteo", 0, None, Corner::TopRight, Piece::Combo { n: r.strokes, text: "golpes".into() });
    } else {
        court.hud.drop("peloteo");
    }
    let hint = match r.stage {
        Stage::Ready(since) if !court.bot(r.server) => {
            let who = court.session.name(r.server);
            if r.clock - since > r.limit() - WARN { format!("{who}: golpea o se sacará solo") } else { format!("Saca {who}: golpea para lanzar la bola") }
        }
        _ => String::new(),
    };
    if court.hud.hint != hint {
        court.hud.hint = hint;
    }
}

/// Cifras de los marcadores de la pista: aparte, porque necesitan `Kit`.
pub fn digits(mut kit: Kit, duel: Option<Res<Duel>>, mut q: Query<(&Digit, &mut Mesh3d)>) {
    let Some(duel) = duel else { return };
    let s = &duel.r.score;
    for (d, mut m) in &mut q {
        let label = format!("{:>2}", s.label(d.team));
        let c = match d.place {
            0 => (b'0' + s.games[d.team]) as char,
            k => label.as_bytes()[k - 1] as char,
        };
        let mesh = scene::digit(&mut kit, c);
        if m.0 != mesh {
            m.0 = mesh;
        }
    }
}

fn film(duel: &mut Duel, cams: &mut Cameras, dt: f32) {
    let r = &duel.r;
    let goal = match r.stage {
        Stage::Ready(_) | Stage::Walk => Vec3::new(r.bodies[r.server].at.x * 0.5, 1.0, 0.0),
        _ => r.ball.at,
    };
    duel.focus += (goal - duel.focus) * (1.0 - (-7.0 * dt).exp());
    if r.stage == Stage::Change && !r.crossed() {
        return;
    }
    if let (Stage::Dead(_) | Stage::Over, Some(team)) = (r.stage, r.score.winner()) {
        // Final: con los ganadores, a pantalla entera.
        cams.aside(true);
        let w: Vec<Vec2> = (0..4).filter(|i| r.teams[*i] == team).map(|i| r.bodies[i].at).collect();
        let (mid, end) = ((w[0] + w[1]) / 2.0, r.ends[team]);
        let shot = (Vec3::new(mid.x * 0.6 + 1.5, 2.4, mid.y - end * (6.0 + w[0].distance(w[1]) * 0.6)), Vec3::new(mid.x, 1.1, mid.y), 0.7);
        if duel.owners.is_empty() { cams.main.aim(shot.0, shot.1, shot.2) } else if !duel.closing { cams.main.cut_to(shot.0, shot.1, shot.2) }
        duel.closing = true;
        cams.main.speed = 1.8;
        return;
    }
    cams.aside(false);
    // Tras el cambio de lado, un corte: la cámara no cruza la pista volando.
    let fresh = |c: &mut CameraRig, s: (Vec3, Vec3, f32)| {
        if (c.eye.y - 5.6).abs() < 1e-3 || c.eye.z.signum() != s.0.z.signum() { c.cut_to(s.0, s.1, s.2) } else { c.aim(s.0, s.1, s.2) }
        c.speed = 2.6;
    };
    if cams.on() {
        for i in duel.owners.clone() {
            // Entre la bola y su gente: así nadie pierde de vista a su tenista.
            let own = r.bodies[i].at;
            let look = Vec3::new(own.x * 0.55 + duel.focus.x * 0.45, duel.focus.y, 0.0);
            fresh(cams.rig(i), retreat(behind(r.end(i), look, true), r.end(i), own.y));
        }
        return;
    }
    duel.view = (0..4).find(|i| r.bodies[*i].human).map_or(r.ends[0], |i| r.end(i));
    let last = (0..4).map(|i| r.bodies[i].at.y * duel.view).fold(0.0, f32::max);
    let shot = retreat(behind(duel.view, duel.focus, false), duel.view, last * duel.view);
    fresh(&mut cams.main, shot);
}

fn finish(duel: &Duel, court: &mut Court) {
    let r = &duel.r;
    let games = |i: usize| (r.score.games[r.teams[i]], r.score.games[1 - r.teams[i]]);
    for i in 0..4 {
        let (won, lost) = games(i);
        court.stat(i, "love_games", r.love[r.teams[i]] as f32);
        if won > lost && lost == 0 {
            court.stat(i, "clean_sheet", 1.0);
        }
        court.best(i, "rally", r.longest as f32);
    }
    let marks: Vec<Option<f32>> = (0..4).map(|i| { let (a, b) = games(i); Some(a as f32 - b as f32) }).collect();
    let detail = |i: usize| {
        let ((a, b), t) = (games(i), r.tally[i]);
        let extra = match t {
            Tally { aces, .. } if aces > 1 => format!("{aces} saques directos"),
            Tally { winners, .. } if winners > 1 => format!("{winners} golpes ganadores"),
            Tally { perfect, .. } if perfect > 1 => format!("{perfect} golpes perfectos"),
            Tally { hits, .. } => format!("{hits} golpes"),
        };
        format!("{a}-{b} · {extra}")
    };
    court.finish(rank(&marks, false, detail));
}

/// Origen de los datos de cada insignia, para las pruebas.
#[cfg(test)]
pub const STATS: [&str; 4] = ["hits", "aces", "love_games", "clean_sheet"];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::ball;
    use crate::motion::Source;
    use crate::catalog::{ActivityId, Test};

    /// La bola se ve desde el sofá cuando importa, a pantalla entera y en media.
    #[test]
    fn the_ball_can_be_seen() {
        for end in [1.0, -1.0] {
            for (pane, narrow) in [(Vec2::ONE, false), (Vec2::new(0.5, 1.0), true)] {
                let moments = [("golpeo", Vec3::new(0.8, 1.0, 11.2)), ("bote propio", Vec3::new(-2.5, RADIUS, 8.5)), ("sobre la red", Vec3::new(0.0, 1.3, 0.0)), ("golpe del rival", Vec3::new(1.5, 1.0, -11.8)), ("bote lejano", Vec3::new(-3.0, RADIUS, -9.5)), ("globo", Vec3::new(0.0, 6.5, -4.0))];
                for (name, p) in moments {
                    let at = Vec3::new(p.x * end, p.y, p.z * end);
                    ball::check(behind(end, at, narrow), pane, RADIUS, &[(name, at)]);
                }
            }
        }
    }

    /// Cada insignia mira un dato que el partido apunta de verdad.
    #[test]
    fn badges_use_numbers_the_match_keeps() {
        for b in &ActivityId::Tennis.spec().badges {
            if let Test::Stat(name, _) | Test::Total(name, _) = b.test {
                assert!(STATS.contains(&name), "{}: {name}", b.title);
            }
        }
        assert_eq!(ActivityId::Tennis.spec().options.list.len(), LENGTHS.len());
    }

    /// Todas se pueden ganar: jugando bien salen en unas cuantas partidas.
    #[test]
    fn badges_are_within_reach() {
        use super::super::rally::tests::{Hand, play};
        let good = Hand { sd: 0.07, lapse: 0.0 };
        let (mut aces, mut love, mut clean, mut hits) = (0, 0, 0, 0);
        for seed in 0..30 {
            let g = play(3, [true, false, false, false], cast(&[0, 0, 1, 1], &[true, false, false, false], None, 0.35), 0.0, good, seed * 3 + 1).r;
            aces = aces.max(g.tally[0].aces);
            love += g.love[0];
            clean += u32::from(g.score.games == [2, 0]);
            hits += g.tally[0].hits;
        }
        assert!(aces >= 3 && love > 0 && clean > 0 && hits > 500, "{aces} {love} {clean} {hits}");
    }

    #[test]
    fn ball_kids_go_round_the_net() {
        let spots = [Vec2::new(9.0, 0.0), Vec2::new(-3.0, 17.0), Vec2::new(3.0, -17.0), Vec2::new(0.0, 0.1), Vec2::new(-5.0, -2.0), Vec2::new(6.2, 8.0), Vec2::new(-9.5, -4.0)];
        for from in spots {
            for to in spots {
                let mut at = if from.x.abs() < 7.0 && from.y.abs() < 0.45 { Vec2::new(from.x, 0.45) } else { from };
                let mut left = 700;
                while at.distance(to) > 0.6 {
                    let next = at + (around_net(at, to) - at).clamp_length_max(0.09);
                    assert!(at.y * next.y > 0.0 || at.x.abs().min(next.x.abs()) > POST, "de {from} a {to}: cruza la red en {at}");
                    at = next;
                    left -= 1;
                    assert!(left > 0, "de {from} a {to}: no llega, se queda en {at}");
                }
            }
        }
    }

    #[test]
    fn sources_are_all_playable() {
        // Con el brazo, con el dedo y con las teclas: señalar a la derecha la lleva a la derecha.
        let t = Touchiness::level(0.0);
        let s = crate::motion::Swing::new(0.8).side(0.9);
        let x = |src| hit(&s, src, 0.0, Stroke::Forehand, Vec3::new(0.0, 0.9, 11.0), 1.0, &t, Vec2::ZERO).to.x;
        assert!(x(Source::Sensors) > 3.0 && x(Source::Touch) > 1.0 && x(Source::Keys) > 1.0);
    }
}
