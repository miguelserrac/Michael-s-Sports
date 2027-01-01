//! Los cortes en pantalla: los dos en la tarima, con el tocón delante y la misma cámara, para que la
//! flecha se vea igual desde los dos sitios.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::arena::{Stuff, swordsman};
use super::cuts::*;
use super::rules;
use super::scene::{self, Bar, DAIS, Slash};
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::{Action, Anim, Target, anim};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Source};
use crate::network::{Haptic, Pad};
use crate::play::crowd::{Gaze, Mood};
use crate::play::movers::Debris;
use crate::play::{Cameras, Court, decimal, fx, rank};
use crate::progress::Progress;
use crate::state::*;

/// Tamaño de lo que se corta: que se lea desde el sofá.
const BIG: f32 = 1.35;
/// Alto del tocón.
const STUMP: f32 = 0.56;
/// Por debajo de esto, el corte cuenta como un rayo.
pub const LIGHTNING: f32 = 0.5;

/// Lo que hay en el tocón.
#[derive(Component)]
pub struct Block;

#[derive(Resource)]
pub struct Stall {
    pub t: Table,
    /// Qué se ve en el tocón y desde cuándo; si se va, hasta cuándo.
    shown: Option<(Thing, f32)>,
    leaving: Option<f32>,
    /// Un temblor por un golpe a la campana.
    ring: f32,
    prepared: bool,
    joys: usize,
}

fn spot(i: usize) -> Vec3 {
    Vec3::new([-0.74, 0.74][i], DAIS, 0.92)
}

/// Mirando al tocón.
fn stance(i: usize) -> Transform {
    let p = spot(i);
    Transform::from_translation(p).with_rotation(Quat::from_rotation_y((-p.x * 0.6).atan2(-p.z)))
}

fn middle(t: Thing) -> Vec3 {
    Vec3::Y * (DAIS + STUMP + scene::foot(t) * BIG)
}

fn frame() -> (Vec3, Vec3, f32) {
    (Vec3::new(0.0, DAIS + 2.35, 4.75), Vec3::new(0.0, DAIS + 0.98, -0.3), 0.60)
}

#[allow(clippy::too_many_arguments)]
pub fn setup(mut kit: Kit, session: Res<Session>, seats: Res<Seats>, lobby: Res<Lobby>, progress: Res<Progress>, game: Res<crate::play::Match>, mut cams: Cameras, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>) {
    let human: [bool; 2] = std::array::from_fn(|i| session.person(&seats, i));
    let level = lobby.difficulty;
    let skill = std::array::from_fn(|i| if game.champion == Some(i) { super::cuts::CHAMPION } else { level.pick(super::cuts::SKILLS[0], super::cuts::SKILLS[1], super::cuts::SKILLS[2]) });
    let root = fx::scene_root(&mut kit);
    let mut kids = vec![];
    scene::people(&mut kit, &session, &mut kids);
    scene::lights(&mut kit, lobby.daytime, &mut kids);
    kids.push(kit.toy(scene::stump(), Transform::from_xyz(0.0, DAIS, 0.0)));
    let (mesh, toy) = (scene::whole_mesh(&mut kit, Thing::Melon, 3), kit.mats.toy.clone());
    kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), Transform::from_scale(Vec3::splat(1e-3)), Block)).id());
    for (i, human) in human.into_iter().enumerate() {
        swordsman(&mut kit, &session, &progress, i, human, stance(i), &mut kids);
    }
    kit.adopt(root, &kids);
    cams.split(&[]);
    cams.main.fly(vec![(Vec3::new(-6.0, 3.6, 5.4), Vec3::new(0.0, 1.2, 0.0), 0.72), (Vec3::new(-1.6, 2.6, -3.2), Vec3::new(0.0, 1.8, 0.4), 0.70), frame()], 7.0);
    gaze.0 = Some(Vec3::Y * 1.7);
    mood.0 = 0.0;
    let mut t = Table::new(human, skill, level.pick(0.0, 0.5, 1.0), rand::random());
    (0..2).for_each(|i| t.men[i].aid = session.aided(i));
    kit.commands.insert_resource(Stall { t, shown: None, leaving: None, ring: -9.0, prepared: false, joys: rand::random::<u32>() as usize % 8 });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn play(mut kit: Kit, mut court: Court, mut stall: ResMut<Stall>, mut cams: Cameras, mut stuff: Stuff, mut block: Query<(&mut Transform, &mut Mesh3d), (With<Block>, Without<crate::avatar::AvatarAnim>, Without<Slash>, Without<Bar>)>, mut mood: ResMut<Mood>, mut loops: ResMut<Loops>) {
    let s = &mut *stall;
    if !s.prepared {
        s.prepared = true;
        stuff.record(&mut kit);
    }
    for (i, act) in court.moves() {
        if let Act::Swing(w) = act {
            s.t.swing(i, &w);
        }
    }
    (0..2).for_each(|i| s.t.men[i].human = !court.bot(i));
    s.t.advance(court.dt());
    for e in std::mem::take(&mut s.t.events) {
        tell(e, s, &mut kit, &mut court, &mut cams, &mut stuff, &mut mood);
    }
    if let Ok((mut at, mut mesh)) = block.single_mut() {
        stump(s, &mut kit, &mut at, &mut mesh);
    }
    let shown = matches!(s.t.stage, Stage::Shown(_)) && s.t.thing != Thing::Bell;
    for (m, mut t) in &mut stuff.slashes {
        if m.0 != 0 || !shown { t.scale = Vec3::splat(1e-3); continue }
        let Stage::Shown(since) = s.t.stage else { continue };
        let age = s.t.clock - since;
        let v = rules::way(s.t.dir).extend(0.0);
        // Aparece de golpe y empuja hacia donde hay que cortar.
        let top = middle(s.t.thing) + Vec3::Y * scene::cut_height(s.t.thing, s.t.layers() as usize - 1) * BIG;
        t.translation = top + Vec3::Z * 0.50 + v * 0.05 * (age * 9.0).sin();
        t.rotation = scene::aimed(rules::way(s.t.dir), 0.0);
        t.scale = Vec3::splat(0.30 * (1.0 + 0.5 * (-age * 14.0).exp()));
    }
    actors(s, &court, &mut stuff);
    pads(s, &mut court);
    board(s, &mut court);
    film(s, &mut cams);
    loops.hum(Loop::Murmur, 0, 0.3 + mood.0 * 0.4, 1.0 + mood.0 * 0.12);
    if s.t.stage == Stage::Over {
        finish(s, &mut court);
    }
}

/// Lo del tocón: sube de un brinco, espera quieto y se va.
fn stump(s: &mut Stall, kit: &mut Kit, at: &mut Transform, mesh: &mut Mesh3d) {
    let now = s.t.clock;
    let gone = s.leaving.map(|t| ((now - t) / 0.35).max(0.0));
    let Some((thing, since)) = s.shown.filter(|_| gone.is_none_or(|k| k < 1.0)) else {
        at.scale = Vec3::splat(1e-3);
        return;
    };
    let want = scene::whole_mesh(kit, thing, if thing == Thing::Cake { s.t.layers() } else { 3 });
    if mesh.0 != want { mesh.0 = want }
    let age = now - since;
    let hop = ((age / 0.42).min(1.0) * PI).sin() * 0.55;
    let squash = 0.16 * (-(age - 0.42).max(0.0) * 9.0).exp() * ((age - 0.42) * 26.0).sin() * f32::from(age > 0.42);
    let shake = (now - s.ring).clamp(0.0, 1.0);
    at.translation = middle(thing) + Vec3::Y * (hop - gone.unwrap_or(0.0).powi(2) * 0.9);
    at.rotation = Quat::from_rotation_y(0.35 + 5.0 * (1.0 - (age / 0.42).min(1.0))) * Quat::from_rotation_z(0.30 * (1.0 - shake).powi(2) * (now * 34.0).sin());
    let k = BIG * (age / 0.20).clamp(0.05, 1.0) * (1.0 - gone.unwrap_or(0.0));
    at.scale = Vec3::new(1.0 + squash * 0.5, 1.0 - squash, 1.0 + squash * 0.5) * k.max(1e-3);
}

/// Dos mitades que salen volando por donde se cortó, con su jugo.
fn halves(kit: &mut Kit, thing: Thing, layer: usize, dir: u8) {
    let at = middle(thing) + Vec3::Y * scene::cut_height(thing, layer) * BIG;
    let along = rules::way(dir).extend(0.0);
    let toy = kit.mats.toy.clone();
    for right in [true, false] {
        let (mesh, n) = scene::half_mesh(kit, thing, layer, dir, right);
        let velocity = n * 1.9 + along * 1.1 + Vec3::new(0.0, 2.3, -0.7);
        let spin = Vec3::new(-1.5, if right { 2.0 } else { -2.0 }, -n.x.signum() * 3.4);
        let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_translation(at + n * 0.05).with_scale(Vec3::splat(BIG)), Debris { velocity, spin, floor: Some(DAIS + 0.12) }, fx::Ttl(2.4))).id();
        fx::loose(kit, e);
    }
    fx::burst(kit, at, scene::flesh(thing), 14, 0.055, 3.0);
    fx::sparks(kit, at, along, lighten(scene::flesh(thing), 0.3), 0.7);
}

fn head(i: usize) -> Vec3 {
    spot(i) + Vec3::Y * 2.35
}

#[allow(clippy::too_many_arguments)]
fn tell(e: News, s: &mut Stall, kit: &mut Kit, court: &mut Court, cams: &mut Cameras, stuff: &mut Stuff, mood: &mut Mood) {
    let now = s.t.clock;
    match e {
        News::Round(n) => {
            (s.shown, s.leaving) = (None, None);
            let name = if n == 3 { "Ronda final" } else { ["Primera ronda", "Segunda ronda"][usize::from(n.clamp(1, 2)) - 1] };
            fx::shout(&mut kit.commands, name, scene::TEAL, 1.2);
            for i in 0..2 {
                stuff.act(i, |p| { p.relax(); p.play(Anim::SwordGuard); p.act(Action::Bow); });
            }
        }
        News::Go => {
            fx::shout(&mut kit.commands, "¡A cortar!", scene::CORAL, 0.8);
            sfx_with(&mut kit.commands, Sfx::Bell, 0.7, 1.2);
            court.people().into_iter().for_each(|i| court.buzz(i, Haptic::Turn));
        }
        News::Rise(thing) => {
            (s.shown, s.leaving) = (Some((thing, now)), None);
            sfx_with(&mut kit.commands, Sfx::Gate, 0.35, 1.3);
            if thing == Thing::Bell { fx::shout(&mut kit.commands, "¡La campana, no!", hex(0xc98d28), 0.9) }
        }
        News::Show { thing, .. } => {
            if thing != Thing::Bell { sfx_with(&mut kit.commands, Sfx::Tick, 0.8, 1.5) }
        }
        News::Swing { who, dir, wait } => {
            let at = middle(s.t.thing) + Vec3::Z * 0.12;
            stuff.act(who, |p| { p.strike(Action::Cut(dir), wait).meet(at); });
            stuff.glow(who, true);
            sfx_with(&mut kit.commands, Sfx::Slash, 0.4, 1.15);
        }
        News::Slice { who, dir, left } => {
            halves(kit, Thing::Cake, left as usize, dir);
            sfx_with(&mut kit.commands, Sfx::Slice, 0.8, 1.2);
            fx::pop_text(kit, head(who), if left == 2 { "¡Un piso!" } else { "¡Y dos!" }, 28.0, hex(0xd9578a), 0.7);
        }
        News::Cut { who, dir, thing, react, points } => {
            halves(kit, thing, 0, dir);
            s.shown = None;
            court.stat(who, "cuts", f32::from(points));
            if thing == Thing::Cake { court.stat(who, "cake", 1.0) }
            if react < LIGHTNING { court.best(who, "lightning", 1.0) }
            sfx_with(&mut kit.commands, Sfx::Slice, 1.0, 1.0);
            sfx_with(&mut kit.commands, Sfx::Good, 0.4, 1.0 + 0.04 * f32::from(s.t.men[who].points));
            let text = if thing == Thing::Cake { "¡Tarta! +2".to_string() } else if react < LIGHTNING { format!("¡Rayo! {} s", decimal(react, 2)) } else { format!("{} s", decimal(react, 2)) };
            fx::pop_text(kit, head(who), &text, 30.0, lighten(PLAYER_COLORS[who], 0.1), 0.9);
            fx::ring(kit, middle(thing), Vec3::Z, lighten(PLAYER_COLORS[who], 0.35), 0.8);
            cams.main.shake = cams.main.shake.max(0.05);
            mood.cheer(0.2);
            if !court.bot(who) { court.buzz(who, Haptic::Good) }
        }
        News::Wrong { who, why, .. } => {
            stuff.act(who, |p| { p.act(Action::Stagger); });
            let text = match why {
                Why::Side => "Por ahí no",
                Why::Early => "¡Muy pronto!",
                Why::Bell => "¡Tolón!",
            };
            fx::pop_text(kit, head(who), text, 30.0, hex(0xc0453c), 1.0);
            if why == Why::Bell {
                s.ring = now;
                sfx_with(&mut kit.commands, Sfx::Bell, 1.0, 0.6);
                mood.sigh();
            } else {
                sfx_with(&mut kit.commands, Sfx::Block, 0.7, 0.8);
                sfx_with(&mut kit.commands, Sfx::Bad, 0.35, 1.0);
            }
            cams.main.shake = cams.main.shake.max(0.05);
            if !court.bot(who) { court.buzz(who, Haptic::Hit) }
        }
        News::Late(who) => fx::pop_text(kit, head(who), "¡Por un pelo!", 24.0, hex(0x5c6a72), 0.6),
        News::Leave(thing) => {
            if s.shown.is_some() { s.leaving = Some(now + if thing == Thing::Bell && now - s.ring < 0.1 { 0.5 } else { 0.0 }) }
            sfx_with(&mut kit.commands, Sfx::Gate, 0.3, 0.9);
        }
        News::RoundTo(who) => {
            s.joys += 1;
            sfx(&mut kit.commands, Sfx::Cheer);
            mood.cheer(1.0);
            fx::hooray(kit, spot(who) + Vec3::Y * 2.0);
            let last = s.t.men[who].wins >= WINS;
            fx::shout(&mut kit.commands, &if last { format!("¡Gana {}!", court.session.name(who)) } else { format!("Ronda para {}", court.session.name(who)) }, lighten(PLAYER_COLORS[who], 0.05), 1.6);
            for i in 0..2 {
                let joys = s.joys + i;
                stuff.act(i, |p| { p.blade = None; p.play(if i == who { anim::joy(joys) } else { anim::woe(joys) }); });
            }
        }
        News::Over(_) => {}
    }
}

fn actors(s: &Stall, court: &Court, stuff: &mut Stuff) {
    let won = matches!(s.t.stage, Stage::Won(_) | Stage::Over);
    for (_, actor, mut t, mut p) in &mut stuff.people {
        let i = actor.0;
        let want = if won { Quat::from_rotation_y(spot(i).x * 0.4) } else { stance(i).rotation };
        t.rotation = t.rotation.slerp(want, 0.15);
        if won { continue }
        let c = court.control(i);
        p.look = Some(Target::World(middle(s.t.thing)));
        p.blade = (!court.bot(i) && c.source == Source::Sensors).then_some(c.blade);
        p.play(Anim::SwordGuard);
    }
    for i in 0..2 {
        let busy = stuff.people.iter().find(|p| p.1.0 == i).is_some_and(|p| matches!(p.3.acting(), Some((Action::Cut(_), _))));
        stuff.glow(i, busy);
    }
}

fn pads(s: &Stall, court: &mut Court) {
    for i in court.people() {
        let stuck = s.t.clock < s.t.men[i].stuck;
        let pad = Pad::new(Gesture::Blade).hint("Un corte malo te para un momento.");
        match s.t.stage {
            Stage::Shown(_) | Stage::Risen(_) | Stage::Empty(_) if stuck => court.pad(i, "¡Ay!", "Un momento…", false, pad),
            Stage::Shown(_) if s.t.thing == Thing::Bell => court.pad(i, "¡Quieto!", "La campana no se corta.", true, pad),
            Stage::Shown(_) => court.pad(i, "¡Corta!", format!("Corta {}.", rules::label(s.t.dir)), true, pad),
            Stage::Risen(_) | Stage::Empty(_) => court.pad(i, "Espera", "Aún no se ve la flecha.", true, pad),
            Stage::Greet(_) => court.pad(i, "Prepárate", "Corta por donde diga la flecha.", false, pad),
            _ if s.t.men[i].points >= GOAL => court.watch(i, "¡Ronda tuya!", "Saluda."),
            _ => court.watch(i, "Casi", "A por la siguiente."),
        }
    }
}

fn board(s: &Stall, court: &mut Court) {
    court.hud.own_cards = false;
    for i in 0..2 {
        let m = &s.t.men[i];
        let score = format!("{}/{GOAL}", m.points);
        if court.hud.scores[i] != score { court.hud.scores[i] = score }
        let note = match m.wins {
            0 => "0 rondas".to_string(),
            1 => "1 ronda".into(),
            n => format!("{n} rondas"),
        };
        if court.hud.notes[i] != note { court.hud.notes[i] = note }
    }
    let clock = format!("Ronda {}", s.t.round);
    if court.hud.clock != clock { court.hud.clock = clock }
}

fn film(s: &Stall, cams: &mut Cameras) {
    let shot = match s.t.stage {
        Stage::Won(_) | Stage::Over => {
            let who = usize::from(s.t.men[1].points >= GOAL);
            let x = spot(who).x;
            (Vec3::new(x * 0.5, DAIS + 1.75, 4.1), Vec3::new(x, DAIS + 1.15, 0.9), 0.62)
        }
        _ => frame(),
    };
    cams.main.aim(shot.0, shot.1, shot.2);
    cams.main.speed = 2.6;
}

fn finish(s: &Stall, court: &mut Court) {
    let m = &s.t.men;
    for i in 0..2 {
        if m[i].errors == 0 && m[i].cuts >= 4 { court.stat(i, "no_miss", 1.0) }
    }
    // Manda quien gana las rondas; la marca son los cortes buenos.
    let order: Vec<Option<f32>> = m.iter().map(|m| Some(f32::from(m.wins))).collect();
    let detail = |i: usize| {
        let fast = if m[i].fastest < 90.0 { format!(", el mejor en {} s", decimal(m[i].fastest, 2)) } else { String::new() };
        format!("{} a {} · {} cortes{fast}", m[i].wins, m[1 - i].wins, m[i].cuts)
    };
    let mut reports = rank(&order, false, detail);
    reports.iter_mut().zip(m).for_each(|(r, m)| r.mark = Some(m.cuts as f32));
    court.finish(reports);
}
