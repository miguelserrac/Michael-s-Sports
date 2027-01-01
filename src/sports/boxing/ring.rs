//! El combate en pantalla: dos boxeadores que giran en el centro del ring, con su árbitro, sus
//! señales, cámaras, sonidos, mandos y marcador. Con dos personas, media pantalla para cada una.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::bout::*;
use super::scene::{self, FLOOR, Sign, Warning};
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::{Action, Anim, AvatarAnim, AvatarParts, Target, anim};
use crate::catalog::Sport;
use crate::gear;
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Side};
use crate::network::{Haptic, Pad};
use crate::play::crowd::{Gaze, Mood};
use crate::play::hud::{self, Corner, Piece};
use crate::play::replay::{Recorded, Replay};
use crate::play::{Actor, Cameras, Court, fx, rank};
use crate::progress::Progress;
use crate::state::*;
use crate::ui::scenery::CameraRig;

/// Distancia de combate.
const GAP: f32 = 1.02;

#[derive(Component)]
pub struct Judge;

#[derive(Resource)]
pub struct Fight {
    pub b: Bout,
    owners: Vec<usize>,
    /// Giro del dúo en el ring, su centro y lo que retrocede cada uno.
    turn: f32,
    mid: Vec2,
    kick: [f32; 2],
    replay: Option<(f32, f32, (Vec3, Vec3, f32))>,
    prepared: bool,
    joy: usize,
    /// Sitio de cada uno en este momento.
    feet: [Vec3; 2],
    over: Option<f32>,
    /// Lo que lleva cada uno con el botón apretado.
    holds: [f32; 2],
    /// El último golpe de cada uno.
    pub last: [Option<Kind>; 2],
}

fn sign(i: usize) -> f32 {
    if i == 0 { 1.0 } else { -1.0 }
}

impl Fight {
    /// Del centro hacia el sitio de uno.
    fn axis(&self, i: usize) -> Vec3 {
        Vec3::new(self.turn.sin(), 0.0, self.turn.cos()) * sign(i)
    }

    fn spot(&self, i: usize) -> Vec3 {
        Vec3::new(self.mid.x, FLOOR, self.mid.y) + self.axis(i) * (GAP / 2.0 + self.kick[i])
    }

    /// Dónde le llega un golpe al otro.
    /// A la espalda de quién va la cámara a pantalla entera.
    fn viewer(&self) -> usize {
        usize::from(self.b.men[1].human && !self.b.men[0].human)
    }

    pub fn target(&self, i: usize, kind: Kind) -> Vec3 {
        self.spot(i) - self.axis(i) * 0.17 + Vec3::Y * scene::aim(kind)
    }

    fn head(&self, i: usize) -> Vec3 {
        self.feet[i] + Vec3::Y * 2.25
    }
}

/// Detrás de uno, por encima del hombro.
fn behind(f: &Fight, i: usize, narrow: bool) -> (Vec3, Vec3, f32) {
    let a = f.axis(i);
    let side = Vec3::new(a.z, 0.0, -a.x);
    let mid = Vec3::new(f.mid.x, FLOOR, f.mid.y);
    if narrow {
        (mid + a * 2.0 + side * 3.0 + Vec3::Y * 2.80, mid - a * 0.20 + side * 0.05 + Vec3::Y * 0.95, 0.78)
    } else {
        (mid + a * 1.75 + side * 2.7 + Vec3::Y * 2.70, mid - a * 0.45 + side * 0.05 + Vec3::Y * 1.02, 0.64)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn setup(mut kit: Kit, session: Res<Session>, seats: Res<Seats>, lobby: Res<Lobby>, progress: Res<Progress>, game: Res<crate::play::Match>, mut cams: Cameras, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>) {
    let human: [bool; 2] = std::array::from_fn(|i| session.person(&seats, i));
    let level = lobby.difficulty;
    let skill = std::array::from_fn(|i| if game.champion == Some(i) { super::bout::CHAMPION } else { level.pick(SKILLS[0], SKILLS[1], SKILLS[2]) });
    let mut b = Bout::new(human, skill, level.pick(LEVELS[0], LEVELS[1], LEVELS[2]), rand::random());
    (0..2).for_each(|i| b.men[i].aid = session.aided(i));
    let owners = if human == [true; 2] { vec![0, 1] } else { vec![] };
    let mut f = Fight { b, owners, turn: 0.0, mid: Vec2::ZERO, kick: [0.0; 2], replay: None, prepared: false, joy: rand::random::<u32>() as usize % 8, feet: [Vec3::ZERO; 2], over: None, holds: [0.0; 2], last: [None; 2] };
    let root = fx::scene_root(&mut kit);
    let mut kids = vec![];
    scene::people(&mut kit, &session, &mut kids);
    scene::lights(&mut kit, lobby.daytime, &mut kids);
    for i in 0..2 {
        f.feet[i] = scene::corner(i);
        let at = Transform::from_translation(f.feet[i]).with_rotation(Quat::from_rotation_y(if i == 0 { PI } else { 0.0 }));
        let e = fx::player(&mut kit, &session, i, at, Anim::BoxGuard);
        let look = gear::Look::of(PLAYER_COLORS[i], if human[i] { progress.skill(&session.players[i].spec.id, Sport::Boxing) } else { 0.0 });
        scene::dress(&mut kit, e, look);
        crate::sports::tennis::scene::halo(&mut kit, e, i);
        scene::warnings(&mut kit, i, &mut kids);
        kids.push(e);
    }
    let judge = kit.avatar_playing(&scene::judge(), Transform::from_xyz(-1.9, FLOOR, 0.0), Anim::Watch, 0.0);
    kit.commands.entity(judge).insert(Judge);
    kids.push(judge);
    kit.adopt(root, &kids);
    cams.split(&f.owners);
    let who = usize::from(human == [false, true]);
    let end = behind(&f, who, false);
    cams.main.fly(vec![(Vec3::new(9.0, 6.2, 8.5), Vec3::new(0.0, 1.4, 0.0), 0.72), (Vec3::new(-3.6, 3.3, 3.9), Vec3::new(0.0, 1.9, 0.0), 0.72), end], 7.0);
    gaze.0 = Some(Vec3::Y * 2.0);
    mood.0 = 0.0;
    kit.commands.insert_resource(f);
}

type People<'w, 's> = Query<'w, 's, (Entity, &'static Actor, &'static mut Transform, &'static mut AvatarAnim), (Without<Warning>, Without<Judge>)>;
type Signs<'w, 's> = Query<'w, 's, (&'static Warning, &'static mut Transform), (Without<AvatarAnim>, Without<Judge>)>;
type Referee<'w, 's> = Query<'w, 's, (&'static mut Transform, &'static mut AvatarAnim), (With<Judge>, Without<Actor>, Without<Warning>)>;

#[allow(clippy::too_many_arguments)]
pub fn play(mut kit: Kit, mut court: Court, mut fight: ResMut<Fight>, mut cams: Cameras, mut replay: ResMut<Replay>, mut people: People, parts: Query<&AvatarParts, With<Actor>>, mut signs: Signs, mut judge: Referee, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>, mut loops: ResMut<Loops>) {
    let f = &mut *fight;
    if !f.prepared {
        f.prepared = true;
        for p in &parts {
            p.joints.iter().for_each(|j| { kit.commands.entity(*j).insert(Recorded); });
        }
        people.iter().for_each(|p| { kit.commands.entity(p.0).insert(Recorded); });
    }
    let dt = court.dt();
    for i in 0..2 {
        f.b.men[i].human = !court.bot(i);
        let c = court.control(i);
        f.b.stance(i, c.grip, c.lean.x);
    }
    for (i, act) in court.moves() {
        match act {
            // Soltar la tecla tras cubrirse un rato no es un puñetazo.
            Act::Swing(s) if crate::sports::fencing::arena::real_cut(&s, court.control(i).source, f.holds[i]) => f.b.swing(i, &s, court.control(i).source),
            Act::Stroke(side, power) => f.b.swing(i, &crate::motion::Swing::new(power.max(0.75)).side(if side == Side::Right { 1.0 } else { -1.0 }), crate::motion::Source::Touch),
            _ => {}
        }
    }
    for i in 0..2 {
        f.holds[i] = if court.control(i).grip { f.holds[i] + dt } else { 0.0 };
    }
    f.b.advance(dt);
    for e in std::mem::take(&mut f.b.events) {
        tell(e, f, &mut kit, &mut court, &mut cams, &mut people, &mut judge, &mut mood);
    }
    walk(f, dt);
    actors(f, &mut people, dt);
    referee(f, &mut judge, dt);
    // El aro va con el puño que viene, sin taparlo.
    let fists: [Vec3; 2] = std::array::from_fn(|i| {
        let hand = if let Move::Wind { blow: Blow { hand: Side::Right, .. }, .. } = f.b.men[i].doing { gear::RIGHT } else { gear::LEFT };
        people.iter().find(|p| p.1.0 == i).map_or(Vec3::ZERO, |(_, _, t, a)| t.transform_point(a.fist(hand).translation))
    });
    warn(f, &mut signs, court.level(), fists);
    pads(f, &mut court);
    board(f, &mut court);
    film(f, &mut cams);
    if let Some((_, seconds, shot)) = f.replay.filter(|r| f.b.clock > r.0) {
        f.replay = None;
        replay.start(seconds, 0.4, shot, &mut cams.main);
    }
    gaze.0 = Some(Vec3::new(f.mid.x, FLOOR + 1.2, f.mid.y));
    let low = f.b.men.iter().map(|m| m.health).fold(1.0, f32::min);
    loops.hum(Loop::Murmur, 0, 0.35 + 0.25 * (1.0 - low) + mood.0 * 0.4, 1.0 + mood.0 * 0.12);
    if f.b.stage == Stage::Over {
        // Un rato para la reverencia: la partida ya está decidida.
        let until = *f.over.get_or_insert(court.t() + 3.6);
        if court.t() > until { finish(f, &mut court) }
    }
}

fn act(people: &mut People, i: usize, f: impl FnOnce(&mut AvatarAnim)) {
    if let Some(mut p) = people.iter_mut().find(|p| p.1.0 == i) {
        f(&mut p.3);
    }
}

#[allow(clippy::too_many_arguments)]
fn tell(e: News, f: &mut Fight, kit: &mut Kit, court: &mut Court, cams: &mut Cameras, people: &mut People, judge: &mut Referee, mood: &mut Mood) {
    match e {
        News::Round(n) => {
            fx::shout(&mut kit.commands, ["Primer asalto", "Segundo asalto", "Último asalto"][usize::from(n.clamp(1, 3)) - 1], hex(0xd8365a), 1.2);
            for i in 0..2 {
                act(people, i, |p| { p.relax(); p.play(Anim::BoxGuard); });
            }
        }
        News::Go => {
            fx::shout(&mut kit.commands, "¡A boxear!", hex(0x18a39b), 0.8);
            sfx_with(&mut kit.commands, Sfx::Bell, 0.9, 1.0);
            court.people().into_iter().for_each(|i| court.buzz(i, Haptic::Turn));
        }
        News::Wind { .. } => sfx_with(&mut kit.commands, Sfx::Whoosh, 0.22, 0.7),
        News::Feint { .. } => sfx_with(&mut kit.commands, Sfx::Whoosh, 0.28, 1.0),
        News::Punch { who, blow, wait } => {
            f.last[who] = Some(blow.kind);
            let at = f.target(1 - who, blow.kind);
            act(people, who, |p| { p.strike(scene::action(blow), wait).meet(at); });
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.35, if blow.kind == Kind::Jab { 1.4 } else { 1.1 });
        }
        News::Hit { who, blow, harm, counter } => {
            let foe = 1 - who;
            let at = f.target(foe, blow.kind);
            f.kick[foe] += 0.06 + harm * 1.6;
            f.mid -= f.axis(who).xz() * harm * 0.9;
            // El puño derecho pega en la izquierda del otro.
            act(people, foe, |p| { p.act(Action::Hurt(other(blow.hand))); });
            sfx_with(&mut kit.commands, Sfx::Punch, (0.55 + harm * 4.0).min(1.1), if counter { 0.8 } else { 1.15 - harm });
            fx::burst(kit, at, Color::WHITE, 8, 0.045, 1.8 + harm * 14.0);
            fx::ring(kit, at, f.axis(foe), lighten(PLAYER_COLORS[who], 0.3), 0.35 + harm * 2.5);
            cams.each().for_each(|c| c.shake = c.shake.max(0.03 + harm * 0.9));
            mood.cheer(0.08 + harm);
            court.stat(who, "punches", 1.0);
            if counter {
                court.stat(who, "counters", 1.0);
                fx::pop_text(kit, f.head(who), "¡Contragolpe!", 30.0, hex(0xd98a00), 0.9);
                fx::sparks(kit, at, Vec3::Y, hex(0xffd66b), 0.9);
                mood.cheer(0.3);
            }
            for i in [who, foe] {
                if !court.bot(i) { court.buzz(i, if i == who { Haptic::Good } else { Haptic::Hit }) }
            }
        }
        News::Covered { who, blow } => {
            f.kick[1 - who] += 0.05;
            sfx_with(&mut kit.commands, Sfx::Block, 0.6, 1.0);
            fx::burst(kit, f.target(1 - who, blow.kind) + f.axis(who) * 0.12, hex(0xbfe9ff), 6, 0.035, 1.4);
            if !court.bot(who) && f.b.men[who].habit_of(blow.kind) > 2 { fx::pop_text(kit, f.head(1 - who), "¡Al cuerpo!", 24.0, hex(0x5c6a72), 0.7) }
        }
        News::Dodged { who, blow } => {
            let foe = 1 - who;
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.6, 1.5);
            fx::pop_text(kit, f.head(foe), "¡Esquiva!", 28.0, hex(0x15938c), 0.8);
            act(people, foe, |p| { p.act(Action::Dodge(if blow.hand == Side::Right { Side::Right } else { Side::Left })); });
            if !court.bot(foe) { court.buzz(foe, Haptic::Good) }
            mood.cheer(0.2);
        }
        News::Tired(i) => {
            fx::pop_text(kit, f.head(i), "Sin aire", 26.0, hex(0x8a5a3a), 0.9);
            sfx_with(&mut kit.commands, Sfx::Bad, 0.25, 0.9);
        }
        News::Down(i) => {
            act(people, i, |p| { p.lean = Vec2::ZERO; p.act(Action::Knockdown); });
            act(people, 1 - i, |p| { p.lean = Vec2::ZERO; p.relax(); });
            sfx(&mut kit.commands, Sfx::Gasp);
            fx::shout(&mut kit.commands, "¡A la lona!", hex(0xd8365a), 0.9);
            fx::dust(kit, f.spot(i), hex(0xfbf3e4), 1.2);
            fx::slow_mo(kit, 0.45, 0.7);
            // El primer derribo de cada uno se vuelve a ver de lado.
            if f.owners.is_empty() && f.b.men[i].downs == 1 {
                let (a, m) = (f.axis(1 - i), f.spot(i));
                let side = Vec3::new(a.z, 0.0, -a.x);
                f.replay = Some((f.b.clock + 1.3, 2.2, (m + side * 2.6 + a * 0.6 + Vec3::Y * 1.5, m + a * 0.3 + Vec3::Y * 0.9, 0.78)));
            }
            cams.each().for_each(|c| c.shake = c.shake.max(0.22));
            mood.cheer(0.7);
        }
        News::Count(n) => {
            fx::shout(&mut kit.commands, &n.to_string(), if n < 7 { hex(0x24405e) } else { hex(0xd8365a) }, 0.55);
            sfx_with(&mut kit.commands, Sfx::Tick, 1.0, 0.8 + 0.05 * f32::from(n));
            if let Ok((_, mut a)) = judge.single_mut() { a.act(Action::Jab(Side::Right)); }
        }
        News::Up(i) => {
            act(people, i, |p| { p.act(Action::GetUp); });
            fx::shout(&mut kit.commands, "¡Arriba!", hex(0x18a39b), 0.9);
            sfx(&mut kit.commands, Sfx::Cheer);
            mood.cheer(0.8);
        }
        News::Bell { to, round } => {
            sfx_with(&mut kit.commands, Sfx::Bell, 1.0, 0.9);
            if round < ROUNDS {
                let text = to.map_or("Asalto igualado".to_string(), |i| format!("Asalto para {}", court.session.name(i)));
                fx::shout(&mut kit.commands, &text, to.map_or(hex(0x24405e), |i| lighten(PLAYER_COLORS[i], 0.05)), 1.8);
            }
            for i in 0..2 {
                act(people, i, |p| { p.lean = Vec2::ZERO; p.relax(); p.play(Anim::Idle); });
            }
        }
        News::Over { winner, how } => {
            sfx_with(&mut kit.commands, Sfx::Bell, 1.0, 1.0);
            sfx(&mut kit.commands, Sfx::Fanfare);
            let text = match how {
                How::Points => "¡A los puntos!",
                _ => "¡Fuera de combate!",
            };
            fx::shout(&mut kit.commands, text, hex(0xd8365a), 1.6);
            fx::hooray(kit, f.spot(winner) + Vec3::Y * 2.4);
            mood.cheer(1.0);
            let joy = f.joy;
            act(people, winner, |p| { p.lean = Vec2::ZERO; p.play(anim::joy(joy)); });
            if how == How::Points {
                act(people, 1 - winner, |p| { p.lean = Vec2::ZERO; p.play(anim::woe(joy)); });
            }
        }
    }
}

/// Dan vueltas uno alrededor del otro, sin salirse; en los descansos, cada uno a su rincón.
fn walk(f: &mut Fight, dt: f32) {
    let t = f.b.clock;
    if f.b.stage == Stage::Fight {
        f.turn += dt * (0.16 * (t * 0.31).sin() + 0.09 * (t * 0.83 + 1.0).sin());
        f.mid += Vec2::new((t * 0.23).sin(), (t * 0.29 + 2.0).cos()) * 0.10 * dt;
        f.mid = f.mid.clamp_length_max(1.05);
    } else if matches!(f.b.stage, Stage::Rest(_) | Stage::Greet(_)) {
        let k = 1.0 - (-1.5 * dt).exp();
        f.turn -= f.turn * k;
        let mid = f.mid;
        f.mid -= mid * k;
    }
    f.kick = f.kick.map(|k| (k * (-5.5 * dt).exp()).min(0.5));
    for i in 0..2 {
        let goal = match f.b.stage {
            Stage::Rest(at) if at - t > 1.3 => scene::corner(i),
            // Quien ha tirado al otro espera a un par de pasos.
            Stage::Floor { who, .. } if who != i => f.spot(i) + f.axis(i) * 0.75,
            _ => f.spot(i),
        };
        let speed = if f.b.stage == Stage::Fight { 14.0 } else { 3.2 };
        let step = (goal - f.feet[i]) * (1.0 - (-speed * dt).exp());
        f.feet[i] += if f.b.stage == Stage::Fight { step } else { step.clamp_length_max(2.4 * dt) };
    }
}

fn actors(f: &Fight, people: &mut People, dt: f32) {
    let now = f.b.clock;
    for (_, actor, mut t, mut p) in people {
        let i = actor.0;
        let m = &f.b.men[i];
        t.translation = f.feet[i];
        let resting = matches!(f.b.stage, Stage::Rest(at) if at - now > 1.3);
        let d = if resting { -f.feet[i].with_y(0.0) } else { f.feet[1 - i] - f.feet[i] };
        t.rotation = t.rotation.slerp(Quat::from_rotation_y(d.x.atan2(d.z)), 1.0 - (-12.0 * dt).exp());
        let down = matches!(f.b.stage, Stage::Floor { who, .. } if who == i) || matches!(f.b.stage, Stage::Rise(_));
        if down || resting || f.b.stage == Stage::Over { p.look = None; continue }
        p.look = Some(Target::World(f.feet[1 - i] + Vec3::Y * 1.5));
        let want = Vec2::new(m.lean * 0.9, 0.0);
        let lean = p.lean;
        p.lean = lean + (want - lean) * (1.0 - (-16.0 * dt).exp());
        p.play(if m.cover { Anim::BoxCover } else { Anim::BoxGuard });
        match m.doing {
            // Se ve venir: el puño atrás, quieto un instante.
            Move::Wind { blow, at } => p.wind(scene::action(blow), 1.0 - ((at - now) / 0.40).clamp(0.0, 1.0) * 0.6),
            // El otro se mueve mientras llega el guante.
            Move::Punch { blow, .. } => { p.meet(f.target(1 - i, blow.kind)); }
            _ => p.unwind(),
        }
    }
}

fn referee(f: &Fight, judge: &mut Referee, dt: f32) {
    let Ok((mut t, mut a)) = judge.single_mut() else { return };
    let mid = Vec3::new(f.mid.x, FLOOR, f.mid.y);
    let axis = f.axis(0);
    let side = Vec3::new(axis.z, 0.0, -axis.x);
    let (goal, look) = match f.b.stage {
        Stage::Floor { who, .. } => (f.spot(who) - side * 1.25, f.spot(who)),
        // Fuera del plano de quien mira, por su izquierda.
        _ if f.owners.is_empty() => { let a = f.axis(f.viewer()); (mid + a * 2.1 - Vec3::new(a.z, 0.0, -a.x) * 1.4, mid) }
        // Con pantalla partida, la única esquina que no ve ninguna de las dos cámaras.
        _ => (mid + axis * 2.2 - side * 1.4, mid),
    };
    let goal = Vec3::new(goal.x.clamp(-2.35, 2.35), FLOOR, goal.z.clamp(-2.35, 2.35));
    let step = ((goal - t.translation) * (1.0 - (-3.0 * dt).exp())).clamp_length_max(2.6 * dt);
    t.translation += step;
    let d = look - t.translation;
    t.rotation = t.rotation.slerp(Quat::from_rotation_y(d.x.atan2(d.z)), 1.0 - (-8.0 * dt).exp());
    a.look = Some(Target::World(look + Vec3::Y * if matches!(f.b.stage, Stage::Floor { .. }) { 0.3 } else { 1.3 }));
}

/// Por dónde viene el golpe y hacia dónde quitarse.
fn warn(f: &Fight, signs: &mut Signs, level: Difficulty, fists: [Vec3; 2]) {
    let now = f.b.clock;
    for (w, mut t) in signs {
        let foe = &f.b.men[1 - w.0];
        let coming = match foe.doing {
            Move::Wind { blow, at } if f.b.men[w.0].human && f.b.stage == Stage::Fight => Some((blow, at)),
            _ => None,
        };
        let Some((blow, at)) = coming else { t.scale = Vec3::splat(1e-3); continue };
        let left = (at - now).max(0.0);
        let beat = 1.0 + 0.12 * (now * 22.0).sin() * (1.0 - left).clamp(0.0, 1.0);
        let axis = f.axis(w.0);
        let right = Vec3::new(axis.z, 0.0, -axis.x);
        // Del puño izquierdo del otro, que viene por la derecha, se sale hacia la izquierda.
        let away = if blow.hand == Side::Right { 1.0 } else { -1.0 };
        match w.1 {
            Sign::Slip if blow.kind != Kind::Body && level != Difficulty::Hard => {
                t.translation = f.feet[1 - w.0] + axis * 0.45 + right * away * 0.80 + Vec3::Y * 1.35;
                t.rotation = crate::sports::fencing::scene::aimed(Vec2::X * away, f.axis(w.0).x.atan2(f.axis(w.0).z));
                t.scale = Vec3::splat(0.24 * beat);
            }
            Sign::Mark => {
                t.translation = fists[1 - w.0];
                t.rotation = Quat::from_rotation_arc(Vec3::Z, axis);
                t.scale = Vec3::splat(0.20 * beat + 0.22 * left.min(0.6));
            }
            _ => t.scale = Vec3::splat(1e-3),
        }
    }
}

fn pads(f: &Fight, court: &mut Court) {
    let b = &f.b;
    for i in court.people() {
        let (m, foe) = (&b.men[i], &b.men[1 - i]);
        let pad = |hint: &str, gauge: f32| Pad::new(Gesture::Punch).grip("Cubrirte").hint(hint).gauge(gauge);
        match b.stage {
            Stage::Floor { who, .. } if who == i => court.pad(i, "¡Arriba!", "Golpea para levantarte.", true, pad("Cada golpe ayuda.", m.effort)),
            Stage::Floor { .. } => court.watch(i, "¡A la lona!", "Respira mientras cuentan."),
            Stage::Fight => {
                let (title, text) = match foe.doing {
                    _ if m.open() => ("¡Uy!", "Has quedado al descubierto."),
                    _ if m.stamina < 0.12 => ("Sin aire", "Cúbrete y respira."),
                    Move::Wind { blow, .. } if blow.kind == Kind::Body => ("¡Al cuerpo!", "Pega tú antes."),
                    Move::Wind { .. } => ("¡Ojo!", "Esquiva o cúbrete."),
                    Move::Open(_) => ("¡Ahora!", "Está al descubierto."),
                    _ if foe.cover => ("Se cubre", "Golpea abajo, al cuerpo."),
                    _ => ("¡Golpea!", court.say(i, "Inclínate para esquivar.", "Cúbrete y desliza para esquivar.")),
                };
                court.pad(i, title, text, true, pad(court.say(i, "Inclinado, golpeas al cuerpo.", "Mientras esquivas, golpeas al cuerpo."), m.stamina));
            }
            Stage::Greet(_) | Stage::Rise(_) => court.pad(i, "En guardia", "Ya casi.", false, pad("Mantén para cubrirte.", m.stamina)),
            Stage::Rest(_) => court.watch(i, "Descanso", "Recuperas aire y algo de vida."),
            Stage::Over => court.watch(i, if b.result.is_some_and(|r| r.0 == i) { "¡Has ganado!" } else { "Buen combate" }, "Saluda al público."),
        }
    }
}

fn board(f: &Fight, court: &mut Court) {
    let b = &f.b;
    let side = |i: usize| hud::Fighter { player: i, health: Some(b.men[i].health.max(0.0)), stamina: Some(b.men[i].stamina), wins: (b.men[i].rounds, ROUNDS) };
    let left = b.time.max(0.0).ceil() as u32;
    let text = match b.stage {
        Stage::Rest(_) => "Descanso".to_string(),
        _ => format!("0:{left:02}\nAsalto {}", b.round),
    };
    court.hud.own_cards = true;
    court.hud.pin("combate", 0, None, Corner::Top, Piece::Versus { sides: [side(0), side(1)], text });
}

fn film(f: &mut Fight, cams: &mut Cameras) {
    let b = &f.b;
    let wide = match b.stage {
        Stage::Floor { who, .. } => {
            let (a, p) = (f.axis(who), f.feet[who]);
            // Desde la cabeza y por el lado contrario al árbitro.
            let side = Vec3::new(f.axis(0).z, 0.0, -f.axis(0).x);
            Some((p + side * 3.0 + a * 1.5 + Vec3::Y * 2.3, p - a * 0.35 + Vec3::Y * 1.0, 0.90))
        }
        Stage::Rest(_) => Some((Vec3::new(5.4, 4.3, 5.4), Vec3::new(0.0, FLOOR + 0.7, 0.0), 0.72)),
        Stage::Over => {
            let w = b.result.map_or(0, |r| r.0);
            let (a, p) = (f.axis(w), f.feet[w]);
            Some((p - a * 2.9 + Vec3::new(a.z, 0.0, -a.x) * 1.2 + Vec3::Y * 1.7, p + Vec3::Y * 1.45, 0.72))
        }
        _ => None,
    };
    if let Some(s) = wide {
        cams.aside(true);
        cams.main.aim(s.0, s.1, s.2);
        cams.main.speed = 2.6;
        return;
    }
    cams.aside(false);
    let set = |c: &mut CameraRig, s: (Vec3, Vec3, f32)| {
        c.aim(s.0, s.1, s.2);
        c.speed = 4.0;
    };
    if cams.on() {
        for i in f.owners.clone() {
            set(cams.rig(i), behind(f, i, true));
        }
        return;
    }
    set(&mut cams.main, behind(f, f.viewer(), false));
}

fn finish(f: &Fight, court: &mut Court) {
    let b = &f.b;
    let Some((w, how)) = b.result else { return };
    if how != How::Points { court.stat(w, "knockout", 1.0) }
    if b.men[w].downs == 0 { court.stat(w, "no_down", 1.0) }
    let order: Vec<Option<f32>> = (0..2).map(|i| Some(f32::from(i == w))).collect();
    let detail = |i: usize| {
        let m = &b.men[i];
        let end = match how {
            How::Points => format!("{} a {} puntos", m.points, b.men[1 - i].points),
            _ if i == w => "Fuera de combate".into(),
            _ => format!("Cae en el asalto {}", b.round),
        };
        format!("{end} · {} golpes", m.clean)
    };
    let mut reports = rank(&order, false, detail);
    reports.iter_mut().zip(&b.men).for_each(|(r, m)| r.mark = Some(f32::from(m.rounds)));
    court.finish(reports);
}
