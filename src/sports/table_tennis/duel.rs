//! El partido en pantalla: lleva `Rally` a la mesa, con sus jugadores, cámaras, sonidos, mandos y
//! marcador. Con dos personas, media pantalla para cada una, detrás de la suya.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::rally::*;
use super::rules::*;
use super::scene::{self, Central, Digit, InHand, MARKS, Prop, Sight, Streak};
use super::strokes::*;
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::{Action, Anim, AvatarAnim, AvatarParts, Target, anim};
use crate::catalog::Sport;
use crate::gear;
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture};
use crate::network::{Haptic, Pad};
use crate::play::crowd::{Gaze, Mood};
use crate::play::hud::{self, Corner, Piece};
use crate::play::replay::{Recorded, Replay};
use crate::play::{Actor, Cameras, Court, fx, rank};
use crate::progress::Progress;
use crate::state::*;
use crate::ui::scenery::CameraRig;

pub const GOLD: Color = hex(0xffb800);
const RUST: Color = hex(0xe0704a);
const LEAF: Color = hex(0x35b86a);
const SLATE: Color = hex(0x3f6f8a);

#[derive(Resource)]
pub struct Duel {
    pub r: Rally,
    /// Vistas partidas, de quién es cada una, y el fondo de la cámara única.
    owners: Vec<usize>,
    view: f32,
    focus: Vec3,
    marks: [(Vec3, f32); MARKS],
    next_mark: usize,
    kind: usize,
    /// Repetición pedida: cuándo, segundos y encuadre.
    replay: Option<(f32, f32, (Vec3, Vec3, f32))>,
    points: u32,
    last_replay: u32,
    from: Vec3,
    call: String,
    prepared: bool,
    closing: bool,
    /// Quién se alegra y quién no, tras el punto.
    joy: Option<usize>,
}

/// Todo lo que se mueve en la mesa. Lo usan el partido y el reto.
#[derive(SystemParam)]
pub struct Stuff<'w, 's> {
    pub people: Query<'w, 's, (Entity, &'static Actor, &'static mut Transform, &'static mut AvatarAnim), Without<Prop>>,
    pub parts: Query<'w, 's, &'static AvatarParts, With<Actor>>,
    pub props: Query<'w, 's, (&'static Prop, &'static mut Transform), Without<AvatarAnim>>,
    pub hands: Query<'w, 's, (&'static InHand, &'static mut Visibility)>,
    pub streaks: Query<'w, 's, (&'static Streak, &'static mut gear::Trail)>,
}

impl Stuff<'_, '_> {
    /// Los huesos también se graban: en la repetición se ve el golpe, no un maniquí.
    pub fn record(&self, kit: &mut Kit) {
        for p in &self.parts {
            p.joints.iter().for_each(|j| { kit.commands.entity(*j).insert(Recorded); });
        }
        self.people.iter().for_each(|p| { kit.commands.entity(p.0).insert(Recorded); });
    }

    pub fn act(&mut self, i: usize, f: impl FnOnce(&mut AvatarAnim)) {
        if let Some(mut p) = self.people.iter_mut().find(|p| p.1.0 == i) {
            f(&mut p.3);
        }
    }

    pub fn hold(&mut self, i: usize, shown: bool) {
        for (_, mut v) in self.hands.iter_mut().filter(|h| h.0.0 == i) {
            let want = if shown { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
        }
    }
}

/// Cámara de siempre: detrás de los suyos y muy alta, y algo hacia donde va la bola, para que la cabeza
/// no la tape al llegar. `narrow`: media pantalla.
pub fn behind(end: f32, x: f32, focus: Vec3, narrow: bool) -> (Vec3, Vec3, f32) {
    let near = (focus.x - x).clamp(-1.6, 1.6);
    if narrow {
        (Vec3::new(x + near * 0.45, 5.05, end * 4.10), Vec3::new(x + near * 0.30, 0.74, end * 0.16), 0.64)
    } else {
        (Vec3::new(x + near * 0.50, 4.85, end * 3.85), Vec3::new(x + near * 0.32, 0.78, -end * 0.02), 0.69)
    }
}

pub fn facing(v: Vec2) -> Quat {
    Quat::from_rotation_y(v.x.atan2(v.y))
}

/// Gesto del avatar para cada golpe.
pub fn action(s: Stroke) -> Action {
    match s {
        Stroke::Forehand => Action::PaddleForehand,
        Stroke::Backhand => Action::PaddleBackhand,
        Stroke::Serve => Action::PaddleServe,
    }
}

/// Un jugador con su pala, su bola en la mano y su aro. El nombre ya está en el marcador.
pub fn seat(kit: &mut Kit, session: &Session, progress: &Progress, i: usize, human: bool, at: Transform) -> Entity {
    let e = fx::player(kit, session, i, at, Anim::PaddleReady);
    let look = gear::Look::of(PLAYER_COLORS[i], if human { progress.skill(&session.players[i].spec.id, Sport::TableTennis) } else { 0.0 });
    gear::hold(kit, e, gear::RIGHT, gear::Piece::Paddle, look);
    let ball = gear::hold(kit, e, gear::LEFT, gear::Piece::TableBall, gear::Look::plain(scene::BALL));
    kit.commands.entity(ball).insert((InHand(i), Visibility::Hidden));
    crate::sports::tennis::scene::halo(kit, e, i);
    e
}

pub fn setup(mut kit: Kit, session: Res<Session>, seats: Res<Seats>, lobby: Res<Lobby>, progress: Res<Progress>, game: Res<crate::play::Match>, mut cams: Cameras, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>, mut central: Query<&mut Visibility, With<Central>>) {
    let human: [bool; 2] = std::array::from_fn(|i| session.person(&seats, i));
    let level = lobby.difficulty;
    let skill = std::array::from_fn(|i| if game.champion == Some(i) { CHAMPION } else { level.pick(SKILLS[0], SKILLS[1], SKILLS[2]) });
    let first = usize::from(rand::random::<bool>());
    let mut r = Rally::new(TARGETS[game.option.min(TARGETS.len() - 1)], first, human, skill, level.pick(0.0, 0.6, 1.0), rand::random());
    (0..2).filter(|i| session.aided(*i)).for_each(|i| r.help(i, session.ease(level, i, 0.0, 0.5, 1.0)));

    central.iter_mut().for_each(|mut v| *v = Visibility::Inherited);
    let root = fx::scene_root(&mut kit);
    let mut kids = vec![];
    scene::people(&mut kit, &session, &mut kids);
    scene::pieces(&mut kit, 0, 0.0, &mut kids);
    scene::board(&mut kit, &session, &mut kids);
    scene::lights(&mut kit, lobby.daytime, &[0.0], &mut kids);
    let owners = if human == [true; 2] { vec![0, 1] } else { vec![] };
    let view = if human == [false, true] { -1.0 } else { 1.0 };
    for i in 0..2 {
        let b = &r.bodies[i];
        let at = Transform::from_xyz(b.at.x, 0.0, b.at.y).with_rotation(facing(Vec2::new(0.0, -end(i))));
        kids.push(seat(&mut kit, &session, &progress, i, human[i], at));
    }
    kit.adopt(root, &kids);
    cams.split(&owners);
    let v = view;
    cams.main.fly(vec![(Vec3::new(3.6, 1.5, -2.2 * v), Vec3::new(-1.2, 1.0, 0.4 * v), 0.75), (Vec3::new(3.5, 2.0, 3.2 * v), Vec3::new(-0.5, 1.0, -0.4 * v), 0.70), behind(v, 0.0, Vec3::Y, false)], 7.0);
    gaze.0 = Some(Vec3::Y);
    mood.0 = 0.0;
    kit.commands.insert_resource(Duel {
        r, owners, view, focus: Vec3::Y, marks: [(Vec3::ZERO, -99.0); MARKS], next_mark: 0, kind: 0, replay: None, points: 0, last_replay: 0, from: Vec3::ZERO, call: String::new(), prepared: false, closing: false, joy: None,
    });
}

#[allow(clippy::too_many_arguments)]
pub fn play(mut kit: Kit, mut court: Court, mut duel: ResMut<Duel>, mut cams: Cameras, mut replay: ResMut<Replay>, mut stuff: Stuff, mut digits: Query<(&Digit, &mut Mesh3d)>, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>, mut loops: ResMut<Loops>) {
    let duel = &mut *duel;
    if !duel.prepared {
        duel.prepared = true;
        stuff.record(&mut kit);
        let shot = behind(duel.view, 0.0, Vec3::Y, false);
        cams.main.aim(shot.0, shot.1, shot.2);
    }
    let dt = court.dt();
    for i in 0..2 {
        duel.r.seat(i, !court.bot(i));
    }
    for (i, act) in court.moves() {
        if let Act::Swing(s) = act {
            let source = court.control(i).source;
            duel.r.swing(i, &s, source);
        }
    }
    duel.r.advance(dt);
    for e in std::mem::take(&mut duel.r.events) {
        tell(e, duel, &mut kit, &mut court, &mut cams, &mut stuff, &mut mood);
    }
    pads(duel, &mut court);
    actors(duel, &mut stuff, dt);
    props(duel, &mut stuff, &cams, court.level() != Difficulty::Hard);
    scene::count(&mut kit, duel.r.score.points, &mut digits);
    scoreboard(duel, &mut court);
    film(duel, &mut cams, dt);
    if let Some((_, seconds, shot)) = duel.replay.filter(|r| duel.r.clock > r.0) {
        // Lo último: la repetición guarda la cámara y la devuelve al acabar.
        duel.replay = None;
        replay.start(seconds, 0.45, shot, &mut cams.main);
    }
    gaze.0 = Some(duel.focus);
    let tension = if duel.r.stage == Stage::Live { (duel.r.strokes as f32 / 20.0).min(0.5) } else { 0.2 };
    loops.hum(Loop::Murmur, 0, 0.25 + tension + mood.0 * 0.4, 1.0 + mood.0 * 0.12);
    if duel.r.stage == Stage::Over {
        finish(duel, &mut court);
    }
}

/// Un poco por encima de la cabeza.
fn head(at: Vec2) -> Vec3 {
    Vec3::new(at.x, 2.55, at.y)
}

/// Lo que se le dice a una persona de su golpe: el momento o el efecto.
pub fn verdict(u: f32, shot: &Shot) -> (&'static str, Color) {
    match shot.trick() {
        _ if u.abs() < SWEET => ("¡Perfecto!", hex(0xd98a00)),
        _ if u < -0.75 => ("Pronto", SLATE),
        _ if u > 0.75 => ("Tarde", SLATE),
        "" => ("", SLATE),
        t => (t, [SLATE, hex(0xd9741a), hex(0x1f8fc4), hex(0x7d56c9)][scene::kind(shot)]),
    }
}

/// Sonido, chispa y vibración de un impacto. `x`: sitio de la mesa.
pub fn impact(kit: &mut Kit, court: &mut Court, who: usize, at: Vec3, feet: Vec2, shot: &Shot, u: Option<f32>) {
    let hard = shot.power.clamp(0.0, 1.0);
    sfx_with(&mut kit.commands, Sfx::Paddle, 0.55 + 0.45 * hard, 0.94 + 0.2 * hard - if shot.top < -0.45 { 0.16 } else { 0.0 });
    if hard > 0.6 {
        fx::burst(kit, at, hex(0xfff4c2), 5, 0.028, 1.4);
    }
    let kind = scene::kind(shot);
    if kind > 0 {
        fx::burst(kit, at, scene::TRAILS[kind], 5, 0.026, 1.2);
    }
    let Some(u) = u else { return };
    court.buzz(who, if u.abs() < SWEET { Haptic::Good } else { Haptic::Hit });
    if u.abs() < SWEET {
        court.stat(who, "perfect", 1.0);
        fx::sparks(kit, at, Vec3::Y, PLAYER_COLORS[who], 0.5);
        fx::ring(kit, at, Vec3::Y, lighten(PLAYER_COLORS[who], 0.4), 0.32);
    }
    let (text, c) = verdict(u, shot);
    if !text.is_empty() {
        fx::pop_text(kit, head(feet), text, 26.0, c, 0.8);
    }
}

/// Golpe al aire: silbido y, a una persona, por qué.
pub fn whiff(kit: &mut Kit, court: &mut Court, who: usize, feet: Vec2, late: Option<f32>) {
    sfx_with(&mut kit.commands, Sfx::Whoosh, 0.6, 1.15);
    if let (Some(late), false) = (late, court.bot(who)) {
        fx::pop_text(kit, head(feet), if late < 0.0 { "¡Muy pronto!" } else { "¡Muy tarde!" }, 26.0, hex(0xc0453c), 0.9);
        court.buzz(who, Haptic::Hit);
    }
}

/// Bote: sonido, polvillo y, si es fuerte, huella.
pub fn bounce(kit: &mut Kit, at: Vec3, hard: f32, table: bool) {
    if table {
        sfx_with(&mut kit.commands, Sfx::TableBounce, (hard / 4.0).clamp(0.12, 0.9), 0.95 + 0.03 * hard);
    } else {
        sfx_with(&mut kit.commands, Sfx::TableBounce, (hard / 7.0).clamp(0.08, 0.5), 0.72);
    }
    if hard > 1.6 {
        fx::burst(kit, at, if table { hex(0xcfe6ff) } else { hex(0x9fd8cc) }, 3, 0.020, 0.7);
    }
}

/// Cuenta lo que acaba de pasar: sonidos, rótulos, animaciones y datos.
fn tell(e: News, duel: &mut Duel, kit: &mut Kit, court: &mut Court, cams: &mut Cameras, stuff: &mut Stuff, mood: &mut Mood) {
    match e {
        News::Set => {
            duel.call = duel.r.score.call();
            duel.joy = None;
            let s = duel.r.server();
            if !court.bot(s) {
                court.buzz(s, Haptic::Turn);
            }
        }
        News::Toss(_) => duel.kind = 0,
        News::Strike { who, stroke, wait, at } => {
            stuff.act(who, |a| { a.strike(action(stroke), wait).meet(at); });
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.22, 1.5);
        }
        News::Hit { who, shot, u } => {
            duel.from = duel.r.ball.at;
            duel.kind = scene::kind(&shot);
            impact(kit, court, who, duel.from, duel.r.bodies[who].at, &shot, u);
            if shot.spun() {
                court.stat(who, "spins", 1.0);
            }
            if shot.power > 0.85 {
                cams.each().for_each(|c| c.shake = c.shake.max(0.05));
            }
        }
        News::Air { who, late } => {
            let stroke = duel.r.waiting_for(who).map_or(Stroke::Forehand, |w| w.0);
            stuff.act(who, |a| { a.act(action(stroke)); });
            whiff(kit, court, who, duel.r.bodies[who].at, late);
        }
        News::Bounce { at, hard, table } => {
            bounce(kit, at, hard, table);
            if table && duel.r.stage != Stage::Walk && hard > 1.2 {
                duel.marks[duel.next_mark] = (at, duel.r.clock);
                duel.next_mark = (duel.next_mark + 1) % MARKS;
            }
        }
        News::Net(_) => sfx_with(&mut kit.commands, Sfx::NetHit, 0.7, 1.4),
        News::Cord(p) => {
            sfx_with(&mut kit.commands, Sfx::NetHit, 0.5, 1.8);
            fx::burst(kit, p, Color::WHITE, 5, 0.024, 0.8);
        }
        News::Point { to, how, by } => point(to, how, by, duel, kit, court, mood),
    }
}

fn point(to: usize, how: How, by: usize, duel: &mut Duel, kit: &mut Kit, court: &mut Court, mood: &mut Mood) {
    let r = &duel.r;
    let people: Vec<usize> = (0..2).filter(|i| !court.bot(*i)).collect();
    let ours = people.is_empty() || people.contains(&to);
    let long = r.strokes >= 10;
    let last = r.score.winner().is_some();
    let (text, c) = match how {
        _ if last => ("¡Partido!", GOLD),
        How::Ace => ("¡Saque directo!", GOLD),
        How::Net => ("Red", RUST),
        How::Out => ("¡Fuera!", RUST),
        How::Winner if long => ("¡Qué punto!", GOLD),
        How::Winner => ("¡Punto!", LEAF),
    };
    fx::shout(&mut kit.commands, text, c, if last { 1.9 } else { 0.95 });
    let great = matches!(how, How::Ace | How::Winner) || last || long;
    mood.cheer(if last { 1.0 } else if long { 0.9 } else if great { 0.55 } else { 0.2 });
    sfx_with(&mut kit.commands, if great { Sfx::Cheer } else { Sfx::Clap }, if great { 0.75 } else { 0.5 }, 1.05);
    if !ours {
        sfx_with(&mut kit.commands, Sfx::Aww, 0.35, 1.0);
    }
    match how {
        How::Ace => court.stat(by, "aces", 1.0),
        How::Winner => court.stat(by, "winners", 1.0),
        _ => {}
    }
    if last {
        let at = r.bodies[to].at;
        fx::hooray(kit, Vec3::new(at.x, 2.3, at.y));
        sfx(&mut kit.commands, Sfx::Fanfare);
    }
    duel.joy = Some(to);
    people.iter().for_each(|i| court.buzz(*i, if *i == to { Haptic::Good } else { Haptic::Hit }));
    duel.points += 1;
    // Repetición de lo mejor, y no todo el rato.
    let worth = matches!(how, How::Winner | How::Ace) && (long || r.shot.power > 0.7 || how == How::Ace);
    if last && duel.owners.is_empty() || !last && worth && duel.points >= duel.last_replay + 5 {
        duel.last_replay = duel.points;
        let end = duel.from.z.signum();
        let side = if duel.from.x > 0.0 { -1.0 } else { 1.0 };
        // Detrás del golpe, a ras de mesa, mirando adonde va.
        let shot = (Vec3::new(duel.from.x + side * 1.35, 2.30, duel.from.z + end * 1.7), Vec3::new(duel.from.x * 0.4, 0.85, duel.from.z - end * 2.0), 0.76);
        duel.replay = Some((r.clock + if last { 1.4 } else { 0.7 }, 1.9, shot));
    }
}

fn spin_tip(court: &Court, i: usize) -> &'static str {
    court.say(i, "Gira la muñeca para dar efecto.", "Curva el trazo para dar efecto.")
}

/// Aviso del efecto que trae la bola: cómo se le contesta.
pub fn advice(court: &Court, i: usize, shot: &Shot) -> &'static str {
    match scene::kind(shot) {
        1 => "Viene liftada: tápala hacia abajo.",
        2 => "Viene cortada: levántala hacia arriba.",
        3 => "Viene torcida: espérala.",
        _ => spin_tip(court, i),
    }
}

fn pads(duel: &Duel, court: &mut Court) {
    let r = &duel.r;
    for i in court.people() {
        let pad = || Pad::new(Gesture::Paddle);
        match r.stage {
            Stage::Ready(since) if i == r.server() => {
                let hint = if r.clock - since > r.limit() - WARN { "Golpea ya o sacará solo." } else { "Un golpe la lanza y saca." };
                court.pad(i, "¡Sacas tú!", "Golpea para sacar.", true, pad().hint(hint));
            }
            Stage::Live if r.countdown(i).is_some() => court.pad(i, "¡Tu bola!", "Golpea al cerrarse el aro.", true, pad().hint(advice(court, i, &r.shot))),
            Stage::Live | Stage::Toss(_) | Stage::Ready(_) => court.pad(i, "Atento", "Espera tu bola.", true, pad().hint("Pronto cruza; tarde, al otro lado.")),
            _ => court.pad(i, "Atento", "Prepárate para el punto.", false, pad().hint(spin_tip(court, i))),
        }
    }
}

fn actors(duel: &mut Duel, stuff: &mut Stuff, dt: f32) {
    let r = &duel.r;
    let ball = r.ball.at;
    let held = matches!(r.stage, Stage::Walk | Stage::Ready(_)) || matches!(r.stage, Stage::Toss(t) if r.clock - t < RELEASE);
    (0..2).for_each(|i| stuff.hold(i, held && i == r.server()));
    for (_, actor, mut t, mut a) in &mut stuff.people {
        let i = actor.0;
        let (b, end) = (&r.bodies[i], end(i));
        t.translation = Vec3::new(b.at.x, 0.0, b.at.y);
        // De frente a la mesa, algo girado hacia la bola.
        let turn = Vec2::new((ball.x - b.at.x).clamp(-1.2, 1.2) * 0.35, -end * 2.2);
        t.rotation = t.rotation.slerp(facing(turn), 1.0 - (-10.0 * dt).exp());
        let base = match (duel.joy, r.stage) {
            (Some(j), Stage::Dead(_) | Stage::Over) if j == i => anim::joy(i + duel.points as usize),
            (Some(_), Stage::Dead(_) | Stage::Over) => anim::woe(i + duel.points as usize),
            _ => Anim::PaddleReady,
        };
        // Primero acaba el golpe; luego se celebra.
        if !(a.busy() && matches!(r.stage, Stage::Dead(_))) {
            a.play(base);
        }
        a.look = Some(Target::World(ball));
        match (r.stage, r.waiting_for(i)) {
            (Stage::Live, Some((stroke, left))) if left < 0.55 => a.wind(action(stroke), 1.0 - ((left - 0.16) / 0.35).clamp(0.0, 1.0)),
            _ => a.unwind(),
        }
    }
}

fn props(duel: &Duel, stuff: &mut Stuff, cams: &Cameras, guide: bool) {
    let r = &duel.r;
    let hidden = matches!(r.stage, Stage::Ready(_)) || matches!(r.stage, Stage::Toss(t) if r.clock - t < RELEASE) || r.stage == Stage::Walk;
    // A quién le toca golpear, si es una persona: el aro se cierra sobre su punto de impacto.
    let cue = (0..2).filter(|i| r.bodies[*i].human && guide).find_map(|i| r.countdown(i).map(|(left, early)| (i, left, early)));
    let spot = cue.and_then(|(_, left, early)| r.due.map(|d| (if d.when > r.clock { d.plan.at } else { r.ball.at }, left, early)));
    let end = match cue {
        Some((i, ..)) if cams.on() => end(i),
        _ => duel.view,
    };
    let eye = behind(end, 0.0, duel.focus, cams.on()).0;
    let sight = Sight { lane: 0, x: 0.0, at: (!hidden).then_some(r.ball.at), spin: r.ball.spin, kind: duel.kind, speed: r.ball.v.length(), eye, cue: spot, marks: &duel.marks, clock: r.clock };
    scene::show(&sight, &mut stuff.props, &mut stuff.streaks);
}

fn scoreboard(duel: &mut Duel, court: &mut Court) {
    let r = &duel.r;
    let row = |i: usize| hud::Side { players: vec![i], games: vec![], points: r.score.points[i].to_string(), serving: r.server() == i };
    court.hud.own_cards = true;
    court.hud.pin("mesa", 0, None, Corner::TopLeft, Piece::Rally(vec![row(0), row(1)]));
    let quiet = matches!(r.stage, Stage::Ready(_) | Stage::Toss(_));
    let clock = match (0..2).find(|i| r.score.match_point(*i)) {
        _ if !quiet || duel.call.is_empty() => String::new(),
        Some(i) => format!("Punto de partido para {}", court.session.name(i)),
        None => duel.call.clone(),
    };
    let sub = if quiet && r.score.deuce() { "Hay que ganar por dos" } else { "" };
    if court.hud.clock != clock {
        court.hud.clock = clock;
    }
    if court.hud.subtitle != sub {
        court.hud.subtitle = sub.into();
    }
    if r.stage == Stage::Live && r.strokes >= 6 {
        court.hud.pin("peloteo", 0, None, Corner::TopRight, Piece::Combo { n: r.strokes, text: "golpes".into() });
    } else {
        court.hud.drop("peloteo");
    }
    let hint = match r.stage {
        Stage::Ready(since) if !court.bot(r.server()) => {
            let who = court.session.name(r.server());
            if r.clock - since > r.limit() - WARN { format!("{who}: golpea o se sacará solo") } else { format!("Saca {who}: un golpe la lanza y saca") }
        }
        _ => String::new(),
    };
    if court.hud.hint != hint {
        court.hud.hint = hint;
    }
}

fn film(duel: &mut Duel, cams: &mut Cameras, dt: f32) {
    let r = &duel.r;
    let goal = match r.stage {
        Stage::Ready(_) | Stage::Walk => Vec3::new(r.bodies[r.server()].at.x * 0.5, 1.0, 0.0),
        _ => r.ball.at,
    };
    duel.focus += (goal - duel.focus) * (1.0 - (-6.0 * dt).exp());
    if let (Stage::Dead(_) | Stage::Over, Some(w)) = (r.stage, r.score.winner()) {
        // Final: con quien gana, a pantalla entera.
        cams.aside(true);
        let (at, end) = (r.bodies[w].at, end(w));
        let shot = (Vec3::new(at.x + 1.1, 1.75, at.y - end * 3.1), Vec3::new(at.x, 1.15, at.y), 0.70);
        if !duel.closing { cams.main.cut_to(shot.0, shot.1, shot.2) } else { cams.main.aim(shot.0, shot.1, shot.2) }
        duel.closing = true;
        cams.main.speed = 1.8;
        return;
    }
    cams.aside(false);
    let fresh = |c: &mut CameraRig, s: (Vec3, Vec3, f32)| {
        if c.eye.z.signum() != s.0.z.signum() || c.eye.y < 0.5 { c.cut_to(s.0, s.1, s.2) } else { c.aim(s.0, s.1, s.2) }
        c.speed = 3.0;
    };
    if cams.on() {
        for i in duel.owners.clone() {
            fresh(cams.rig(i), behind(end(i), 0.0, duel.focus, true));
        }
        return;
    }
    duel.view = if r.bodies[0].human || !r.bodies[1].human { 1.0 } else { -1.0 };
    let shot = behind(duel.view, 0.0, duel.focus, false);
    fresh(&mut cams.main, shot);
}

fn finish(duel: &Duel, court: &mut Court) {
    let r = &duel.r;
    let p = r.score.points;
    for i in 0..2 {
        if r.score.winner() == Some(i) && p[1 - i] == 0 {
            court.stat(i, "shutout", 1.0);
        }
        court.best(i, "rally", r.longest as f32);
    }
    let marks: Vec<Option<f32>> = (0..2).map(|i| Some(f32::from(p[i]) - f32::from(p[1 - i]))).collect();
    let detail = |i: usize| {
        let extra = match r.tally[i] {
            Tally { aces, .. } if aces > 1 => format!("{aces} saques directos"),
            Tally { spins, .. } if spins > 4 => format!("{spins} golpes con efecto"),
            Tally { winners, .. } if winners > 1 => format!("{winners} golpes ganadores"),
            Tally { perfect, .. } if perfect > 1 => format!("{perfect} golpes perfectos"),
            Tally { hits, .. } => format!("{hits} golpes"),
        };
        format!("{}-{} · {extra}", p[i], p[1 - i])
    };
    court.finish(rank(&marks, false, detail));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::ball;
    use crate::sports::table_tennis::physics::{RADIUS, TABLE};

    /// La bola se ve desde el sofá cuando importa, a pantalla entera y en media.
    #[test]
    fn the_ball_can_be_seen() {
        for (pane, narrow) in [(Vec2::ONE, false), (Vec2::new(0.5, 1.0), true)] {
            let moments = [("golpeo", Vec3::new(0.3, 1.0, 1.65)), ("bote propio", Vec3::new(-0.4, TABLE + RADIUS, 0.9)), ("sobre la red", Vec3::new(0.0, 1.0, 0.0)), ("bote lejano", Vec3::new(0.5, TABLE + RADIUS, -1.1)), ("golpe del rival", Vec3::new(-0.3, 1.0, -1.7))];
            for (name, at) in moments {
                ball::check(behind(1.0, 0.0, at, narrow), pane, 1.15 * RADIUS, &[(name, at)]);
            }
        }
    }
}
