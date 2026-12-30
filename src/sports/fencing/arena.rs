//! El duelo en pantalla: lleva `Bout` a la tarima, con sus esgrimistas, marcas, cámaras, sonidos,
//! mandos y marcador. Con dos personas, media pantalla para cada una, detrás de la suya.

use std::f32::consts::PI;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::bout::*;
use super::rules::*;
use super::scene::{self, Bar, DAIS, Slash, WATER};
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::{Action, Anim, AvatarAnim, AvatarParts, Target, anim};
use crate::catalog::Sport;
use crate::gear;
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Control, Gesture, Side, Source, Swing};
use crate::network::{Haptic, Pad};
use crate::play::crowd::{Gaze, Mood};
use crate::play::hud::{self, Corner, Piece};
use crate::play::replay::{Recorded, Replay};
use crate::play::{Actor, Cameras, Court, fx, rank};
use crate::progress::Progress;
use crate::state::*;
use crate::ui::scenery::CameraRig;
use crate::ui::world::{WorldLabel, tag};

pub const GOLD: Color = hex(0xffb800);
const RUST: Color = hex(0xe0704a);

#[derive(Resource)]
pub struct Arena {
    pub b: Bout,
    owners: Vec<usize>,
    view: f32,
    focus: f32,
    /// Quién cayó, cuándo y si ya ha salpicado.
    fallen: Option<(usize, f32, bool)>,
    /// Lo que lleva cada uno con el botón apretado.
    holds: [f32; 2],
    replay: Option<(f32, f32, (Vec3, Vec3, f32))>,
    closing: bool,
    prepared: bool,
    joys: u32,
}

/// Todo lo que se mueve. Lo usan las tres actividades.
#[derive(SystemParam)]
pub struct Stuff<'w, 's> {
    pub people: Query<'w, 's, (Entity, &'static Actor, &'static mut Transform, &'static mut AvatarAnim), (Without<Slash>, Without<Bar>)>,
    pub parts: Query<'w, 's, &'static AvatarParts, With<Actor>>,
    pub slashes: Query<'w, 's, (&'static Slash, &'static mut Transform), (Without<AvatarAnim>, Without<Bar>)>,
    pub bars: Query<'w, 's, (&'static Bar, &'static mut Transform), (Without<AvatarAnim>, Without<Slash>)>,
    pub trails: Query<'w, 's, (&'static Edge, &'static mut gear::Trail)>,
}

/// Estela de la espada de este jugador.
#[derive(Component)]
pub struct Edge(pub usize);

impl Stuff<'_, '_> {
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

    pub fn glow(&mut self, i: usize, on: bool) {
        self.trails.iter_mut().filter(|t| t.0.0 == i && t.1.on != on).for_each(|mut t| t.1.on = on);
    }
}

/// Un esgrimista con su espada, su estela, su aro y sus marcas.
pub fn swordsman(kit: &mut Kit, session: &Session, progress: &Progress, i: usize, human: bool, at: Transform, kids: &mut Vec<Entity>) -> Entity {
    let e = fx::player(kit, session, i, at, Anim::SwordGuard);
    let look = gear::Look::of(PLAYER_COLORS[i], if human { progress.skill(&session.players[i].spec.id, Sport::Fencing) } else { 0.0 });
    gear::suit_up(kit, e, Sport::Fencing, look);
    let sword = gear::hold(kit, e, gear::RIGHT, gear::Piece::Sword, look);
    let trail = gear::trail(kit, sword, Vec3::Y * 0.72, look);
    kit.commands.entity(trail).insert(Edge(i));
    crate::sports::tennis::scene::halo(kit, e, i);
    scene::marks(kit, i, kids);
    kids.extend([e, trail]);
    e
}

pub fn label(kit: &mut Kit, session: &Session, i: usize, l: WorldLabel) {
    let t = tag(&mut kit.commands, l, session.name(i), 20.0, lighten(PLAYER_COLORS[i], 0.1), Color::WHITE);
    kit.commands.entity(t).insert(DespawnOnExit(Screen::Match));
}

/// La guardia de una persona: la línea de su hoja mientras aprieta.
pub fn guard_of(c: &Control) -> Option<Vec2> {
    c.grip.then(|| blade_line(c.blade))
}

/// Con el teclado, soltar la tecla corta; pero si se ha estado bloqueando, solo se baja la guardia.
pub fn real_cut(s: &Swing, source: Source, held: f32) -> bool {
    source != Source::Keys || held < 0.28 || s.side.abs() + s.lift.abs() > 0.9
}

/// Detrás del hombro de uno, mirando al otro.
fn behind(end: f32, mid: f32, narrow: bool) -> (Vec3, Vec3, f32) {
    if narrow {
        (Vec3::new(end * 0.95, DAIS + 2.10, mid + end * 3.75), Vec3::new(end * 0.05, DAIS + 1.12, mid - end * 0.35), 0.72)
    } else {
        (Vec3::new(end * 1.55, DAIS + 1.95, mid + end * 3.35), Vec3::new(-end * 0.10, DAIS + 1.08, mid - end * 0.40), 0.66)
    }
}

fn yaw(i: usize) -> f32 {
    if i == 0 { PI } else { 0.0 }
}

pub fn setup(mut kit: Kit, session: Res<Session>, seats: Res<Seats>, lobby: Res<Lobby>, progress: Res<Progress>, game: Res<crate::play::Match>, mut cams: Cameras, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>) {
    let human: [bool; 2] = std::array::from_fn(|i| !session.automatic(&seats, i));
    let level = lobby.difficulty;
    let skill = std::array::from_fn(|i| if game.champion == Some(i) { 1.0 } else { level.pick(SKILLS[0], SKILLS[1], SKILLS[2]) });
    let b = Bout::new(human, skill, level.pick(LEVELS[0], LEVELS[1], LEVELS[2]), rand::random());
    let root = fx::scene_root(&mut kit);
    let mut kids = vec![];
    scene::people(&mut kit, &mut kids);
    scene::lights(&mut kit, lobby.daytime, &mut kids);
    let owners = if human == [true; 2] { vec![0, 1] } else { vec![] };
    let view = if human == [false, true] { -1.0 } else { 1.0 };
    for i in 0..2 {
        let at = Transform::from_xyz(0.0, DAIS, b.men[i].at).with_rotation(Quat::from_rotation_y(yaw(i)));
        let e = swordsman(&mut kit, &session, &progress, i, human[i], at, &mut kids);
        label(&mut kit, &session, i, WorldLabel::over(e, 2.12));
    }
    kit.adopt(root, &kids);
    cams.split(&owners);
    let v = view;
    cams.main.fly(vec![(Vec3::new(7.4, 3.4, -4.4 * v), Vec3::new(0.0, 1.5, 0.0), 0.72), (Vec3::new(4.4, 2.6, 2.4 * v), Vec3::new(0.0, 1.8, 0.0), 0.66), behind(v, 0.0, false)], 7.0);
    gaze.0 = Some(Vec3::Y * 1.8);
    mood.0 = 0.0;
    kit.commands.insert_resource(Arena { b, owners, view, focus: 0.0, fallen: None, holds: [0.0; 2], replay: None, closing: false, prepared: false, joys: rand::random::<u32>() % 8 });
}

#[allow(clippy::too_many_arguments)]
pub fn play(mut kit: Kit, mut court: Court, mut arena: ResMut<Arena>, mut cams: Cameras, mut replay: ResMut<Replay>, mut stuff: Stuff, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>, mut loops: ResMut<Loops>) {
    let a = &mut *arena;
    if !a.prepared {
        a.prepared = true;
        stuff.record(&mut kit);
    }
    let dt = court.dt();
    for (i, act) in court.moves() {
        if let Act::Swing(s) = act && real_cut(&s, court.control(i).source, a.holds[i]) {
            a.b.swing(i, &s);
        }
    }
    for i in 0..2 {
        a.b.men[i].human = !court.bot(i);
        let line = guard_of(court.control(i));
        a.holds[i] = if line.is_some() { a.holds[i] + dt } else { 0.0 };
        a.b.guard(i, line);
    }
    a.b.advance(dt);
    for e in std::mem::take(&mut a.b.events) {
        tell(e, a, &mut kit, &mut court, &mut cams, &mut stuff, &mut mood);
    }
    pads(a, &mut court);
    actors(a, &mut kit, &court, &mut stuff, &mut mood);
    marks(a, &mut stuff, court.level());
    board(a, &mut court);
    film(a, &mut cams, dt);
    if let Some((_, seconds, shot)) = a.replay.filter(|r| a.b.clock > r.0) {
        a.replay = None;
        replay.start(seconds, 0.45, shot, &mut cams.main);
    }
    gaze.0 = Some(Vec3::new(0.0, DAIS + 1.0, a.focus));
    let edge = (0..2).map(|i| a.b.men[i].room(i)).fold(9.0f32, f32::min);
    loops.hum(Loop::Murmur, 0, 0.3 + 0.35 * (1.0 - edge / 2.5).clamp(0.0, 1.0) + mood.0 * 0.4, 1.0 + mood.0 * 0.12);
    if a.b.stage == Stage::Over {
        finish(a, &mut court);
    }
}

/// Punto del pecho de uno, en la escena.
fn chest(a: &Arena, i: usize) -> Vec3 {
    Vec3::new(0.0, DAIS + 1.12, a.b.men[i].at)
}

fn head(a: &Arena, i: usize) -> Vec3 {
    Vec3::new(0.0, DAIS + 2.35, a.b.men[i].at)
}

/// Por qué lado le llega a quien está enfrente.
pub fn from_side(dir: u8) -> Side {
    if way(dir).x > 0.0 { Side::Right } else { Side::Left }
}

fn tell(e: News, a: &mut Arena, kit: &mut Kit, court: &mut Court, cams: &mut Cameras, stuff: &mut Stuff, mood: &mut Mood) {
    let who = |court: &Court, i: usize| !court.bot(i);
    match e {
        News::Round(n) => {
            a.fallen = None;
            fx::shout(&mut kit.commands, if n == 3 { "Asalto final" } else { ["Primer asalto", "Segundo asalto"][usize::from(n.clamp(1, 2)) - 1] }, hex(0x18b8b0), 1.2);
            for i in 0..2 {
                stuff.act(i, |p| {
                    p.relax();
                    p.play(Anim::SwordGuard);
                    p.act(Action::Bow);
                });
            }
        }
        News::Go => {
            fx::shout(&mut kit.commands, "¡En guardia!", RUST, 0.8);
            sfx_with(&mut kit.commands, Sfx::Bell, 0.7, 1.2);
            court.people().into_iter().for_each(|i| court.buzz(i, Haptic::Turn));
        }
        News::Wind { .. } => sfx_with(&mut kit.commands, Sfx::Whoosh, 0.25, 0.7),
        News::Feint { .. } => sfx_with(&mut kit.commands, Sfx::Whoosh, 0.3, 1.0),
        News::Strike { who, dir, wait } => {
            let at = chest(a, 1 - who).lerp(chest(a, who), 0.12) + blow(dir, who) * 0.10;
            stuff.act(who, |p| { p.strike(Action::Cut(dir), wait).meet(at); });
            stuff.glow(who, true);
            sfx_with(&mut kit.commands, Sfx::Slash, 0.45, 1.1);
        }
        News::Hit { who: w, dir, push, counter } => {
            let foe = 1 - w;
            let at = chest(a, foe).lerp(chest(a, w), 0.14);
            stuff.act(foe, |p| { p.act(Action::Hurt(from_side(dir))); });
            sfx_with(&mut kit.commands, Sfx::Bonk, 0.7 + 0.4 * push, if counter { 0.85 } else { 1.05 });
            fx::burst(kit, at, Color::WHITE, 10, 0.05, 2.0 + 2.0 * push);
            fx::ring(kit, at, Vec3::Z * end(w), lighten(PLAYER_COLORS[w], 0.3), 0.55);
            fx::dust(kit, Vec3::new(0.0, DAIS, a.b.men[foe].at), hex(0xf3e2c4), 0.7);
            cams.each().for_each(|c| c.shake = c.shake.max(0.05 + 0.12 * push));
            mood.cheer(0.12 + 0.3 * push);
            if counter {
                fx::pop_text(kit, head(a, w), "¡Contra!", 30.0, hex(0xd98a00), 0.9);
            }
            for i in [w, foe] {
                if who(court, i) { court.buzz(i, if i == w { Haptic::Good } else { Haptic::Hit }) }
            }
        }
        News::Blocked { who: w, by, dir } => {
            let at = chest(a, by).lerp(chest(a, w), 0.35);
            stuff.act(w, |p| { p.act(Action::Stagger); });
            sfx_with(&mut kit.commands, Sfx::Clash, 0.9, 1.0);
            fx::sparks(kit, at, blow(dir, w) + Vec3::Y * 0.4, hex(0xffd66b), 0.8);
            fx::ring(kit, at, Vec3::Z, hex(0x9ff7e6), 0.7);
            cams.each().for_each(|c| c.shake = c.shake.max(0.06));
            fx::pop_text(kit, head(a, by), "¡Parada!", 30.0, hex(0x15938c), 0.9);
            for i in [w, by] {
                if who(court, i) { court.buzz(i, if i == by { Haptic::Good } else { Haptic::Hit }) }
            }
            mood.cheer(0.25);
        }
        News::Clash => {
            let at = (chest(a, 0) + chest(a, 1)) / 2.0 + Vec3::Y * 0.15;
            sfx_with(&mut kit.commands, Sfx::Clash, 1.0, 0.85);
            fx::sparks(kit, at, Vec3::Y, hex(0xffe08a), 1.0);
            cams.each().for_each(|c| c.shake = c.shake.max(0.08));
            mood.cheer(0.3);
        }
        News::Tired(i) => {
            fx::pop_text(kit, head(a, i), "Sin aguante", 26.0, hex(0x8a5a3a), 0.9);
            sfx_with(&mut kit.commands, Sfx::Bad, 0.25, 0.9);
        }
        News::Edge(i) => {
            fx::pop_text(kit, head(a, i), "¡Al borde!", 28.0, hex(0xc0453c), 0.9);
            sfx_with(&mut kit.commands, Sfx::Gasp, 0.7, 1.0);
        }
        News::Time(_) => fx::shout(&mut kit.commands, "¡Tiempo!", RUST, 1.0),
        News::Fall { who: loser, by } => {
            a.fallen = Some((loser, a.b.clock, false));
            a.joys += 1;
            stuff.act(loser, |p| { p.blade = None; p.act(Action::Topple); });
            court.stat(by, "splashes", 1.0);
            if a.b.quick[by] > 0 { court.best(by, "quick", 1.0) }
            sfx(&mut kit.commands, Sfx::Gasp);
            let last = a.b.men[by].wins >= WINS;
            let side = if a.view > 0.0 { 1.0 } else { -1.0 };
            let e = end(loser);
            if last && a.owners.is_empty() {
                a.replay = Some((a.b.clock + 2.0, 2.6, (Vec3::new(side * 3.4, DAIS + 1.3, e * 4.6), Vec3::new(0.0, DAIS + 0.6, e * 3.3), 0.80)));
            }
        }
        News::Over(_) => {}
    }
}

/// Hacia dónde va un corte en la escena, según quién lo da.
fn blow(dir: u8, who: usize) -> Vec3 {
    let v = way(dir);
    Vec3::new(v.x * end(who), v.y, 0.0)
}

fn pads(a: &Arena, court: &mut Court) {
    for i in court.people() {
        let m = &a.b.men[i];
        let foe = &a.b.men[1 - i];
        let pad = |hint: &str| Pad::new(Gesture::Blade).grip("Bloquear").hint(hint).gauge(m.stamina);
        match a.b.stage {
            Stage::Fight => {
                let (title, text) = match foe.doing {
                    _ if m.dazed() => ("¡Aturdido!", "Aguanta un instante."),
                    _ if m.spent => ("Sin aguante", "Respira un momento."),
                    Move::Wind { .. } => ("¡Te ataca!", "Bloquea con la hoja cruzada."),
                    Move::Daze(_) => ("¡Ahora!", "Está aturdido: corta."),
                    _ if foe.guard.is_some() => ("Se cubre", "Corta por donde va su hoja."),
                    _ => ("¡A por él!", "Corta o bloquea."),
                };
                court.pad(i, title, text, true, pad("Mantén el botón para bloquear."));
            }
            Stage::Salute(_) => court.pad(i, "En guardia", "Prepárate.", false, pad("La espada copia el móvil.")),
            _ if a.fallen.is_some_and(|f| f.0 == i) => court.watch(i, "¡Al agua!", "Está fresquita."),
            _ => court.watch(i, "¡Bien!", "Asalto para ti."),
        }
    }
}

fn actors(a: &mut Arena, kit: &mut Kit, court: &Court, stuff: &mut Stuff, mood: &mut Mood) {
    let now = a.b.clock;
    for (_, actor, mut t, mut p) in &mut stuff.people {
        let i = actor.0;
        let m = &a.b.men[i];
        let e = end(i);
        t.translation = Vec3::new(0.0, DAIS, m.at);
        t.rotation = Quat::from_rotation_y(yaw(i));
        p.look = Some(Target::World(chest(a, 1 - i) + Vec3::Y * 0.35));
        if let Some((loser, when, wet)) = a.fallen {
            let s = now - when;
            if i != loser {
                p.blade = None;
                if s > 0.7 && !p.busy() { p.play(anim::joy(i + a.joys as usize)) }
                continue;
            }
            // Molinetes en el borde, vuelo de espaldas y al agua.
            const TEETER: f32 = 0.42;
            const FLY: f32 = 0.50;
            p.look = None;
            let from = (EDGE + 0.05) * e;
            if s < TEETER {
                t.translation.z = from + e * 0.12 * s / TEETER;
            } else {
                let k = ((s - TEETER) / FLY).min(1.0);
                let y = DAIS + 0.55 * k * (1.0 - k) * 2.0 + (WATER + 0.10 - DAIS) * k;
                t.translation = Vec3::new(0.0, y, from + e * (0.12 + 1.55 * k));
                if k >= 1.0 {
                    if !wet {
                        a.fallen = Some((loser, when, true));
                        fx::splash(kit, t.translation.with_y(WATER));
                        sfx_with(&mut kit.commands, Sfx::Cheer, 0.8, 1.0);
                        mood.cheer(1.0);
                    }
                    t.translation.y = WATER;
                    p.play(Anim::Float);
                    if s > 1.6 && p.acting().is_some_and(|x| x.0 == Action::Topple) { p.relax() }
                }
            }
            continue;
        }
        // Con mando de verdad la hoja copia el móvil; si no, se pone donde diga la guardia.
        let c = court.control(i);
        p.blade = match m.guard {
            Some(_) if m.human && c.source == Source::Sensors => Some(c.blade),
            Some(g) => Some(scene::blade(g)),
            None if m.human && c.source == Source::Sensors => Some(c.blade),
            None => None,
        };
        p.play(Anim::SwordGuard);
        match m.doing {
            Move::Wind { dir, at } => p.wind(Action::Cut(dir), 1.0 - ((at - now) / 0.45).clamp(0.0, 1.0) * 0.55),
            _ => p.unwind(),
        }
    }
    for i in 0..2 {
        let cutting = matches!(a.b.men[i].doing, Move::Cut { .. }) || matches!(a.b.men[i].doing, Move::Back(t) if t - now > 0.08);
        stuff.glow(i, cutting);
    }
}

/// Flecha del corte que viene y barra de cada guardia.
fn marks(a: &Arena, stuff: &mut Stuff, level: Difficulty) {
    let now = a.b.clock;
    let easy = level != Difficulty::Hard;
    for (s, mut t) in &mut stuff.slashes {
        let m = &a.b.men[s.0];
        // Solo hace falta avisar a una persona.
        let shown = match m.doing {
            Move::Wind { dir, at } if a.b.men[1 - s.0].human || !m.human => Some((dir, at)),
            _ => None,
        };
        let Some((dir, at)) = shown else { t.scale = Vec3::splat(1e-3); continue };
        let left = (at - now).max(0.0);
        let beat = 1.0 + 0.10 * (now * 22.0).sin() * (1.0 - left).clamp(0.0, 1.0);
        t.translation = Vec3::new(0.0, DAIS + 1.30, m.at - end(s.0) * 0.72);
        t.rotation = scene::aimed(way(dir), if s.0 == 0 { 0.0 } else { PI });
        let size = 0.44 * beat * (1.0 - (-(1.4 - left).max(0.05) * 9.0).exp());
        t.scale = Vec3::splat(size.max(1e-3));
    }
    for (s, mut t) in &mut stuff.bars {
        let i = s.0;
        let (m, foe) = (&a.b.men[i], &a.b.men[1 - i]);
        // En fácil se enseña dónde poner la hoja contra el corte que viene.
        let line = match (m.guard, foe.doing) {
            (Some(g), _) if easy || m.human => Some((g, 0.52)),
            (None, Move::Wind { dir, .. }) if m.human && level == Difficulty::Easy => Some((mirror(way(dir)).perp(), 0.42 + 0.06 * (now * 14.0).sin())),
            _ => None,
        };
        let Some((line, size)) = line else { t.scale = Vec3::splat(1e-3); continue };
        t.translation = Vec3::new(0.0, DAIS + 1.22, m.at - end(i) * 0.50);
        t.rotation = scene::aimed(line, if i == 0 { 0.0 } else { PI });
        t.scale = Vec3::splat(size);
    }
}

fn board(a: &Arena, court: &mut Court) {
    let b = &a.b;
    let side = |i: usize| hud::Fighter { player: i, health: None, stamina: Some(b.men[i].stamina), wins: (b.men[i].wins, WINS) };
    let left = (LIMIT - b.time()).max(0.0).ceil() as u32;
    let text = if b.stage == Stage::Fight && b.time() > HURRY { format!("¡Muerte súbita! {left}") } else { format!("Asalto {}", b.round) };
    court.hud.own_cards = true;
    court.hud.pin("duelo", 0, None, Corner::Top, Piece::Versus { sides: [side(0), side(1)], text });
}

fn film(a: &mut Arena, cams: &mut Cameras, dt: f32) {
    let mid = (a.b.men[0].at + a.b.men[1].at) / 2.0;
    a.focus += (mid - a.focus) * (1.0 - (-4.0 * dt).exp());
    if let Some((loser, when, _)) = a.fallen {
        let s = a.b.clock - when;
        let e = end(loser);
        let side = if a.view > 0.0 { 1.0 } else { -1.0 };
        let done = matches!(a.b.stage, Stage::Down(_) | Stage::Over) && a.b.men[1 - loser].wins >= WINS && s > 1.7;
        let shot = if done {
            // Con quien gana, a pantalla entera.
            let at = a.b.men[1 - loser].at;
            (Vec3::new(side * 1.4, DAIS + 1.5, at + e * 2.9), Vec3::new(0.0, DAIS + 1.15, at), 0.72)
        } else {
            (Vec3::new(side * 3.6, DAIS + 1.9, e * 1.4), Vec3::new(0.0, DAIS + 0.25, e * 4.2), 0.80)
        };
        cams.aside(true);
        if a.closing { cams.main.aim(shot.0, shot.1, shot.2) } else { cams.main.cut_to(shot.0, shot.1, shot.2) }
        (a.closing, cams.main.speed) = (true, 2.4);
        return;
    }
    let was = std::mem::replace(&mut a.closing, false);
    cams.aside(false);
    let fresh = |c: &mut CameraRig, s: (Vec3, Vec3, f32)| {
        if was || c.eye.z.signum() != s.0.z.signum() || c.eye.y < 0.5 { c.cut_to(s.0, s.1, s.2) } else { c.aim(s.0, s.1, s.2) }
        c.speed = 3.2;
    };
    if cams.on() {
        for i in a.owners.clone() {
            fresh(cams.rig(i), behind(end(i), a.focus, true));
        }
        return;
    }
    a.view = if a.b.men[0].human || !a.b.men[1].human { 1.0 } else { -1.0 };
    fresh(&mut cams.main, behind(a.view, a.focus, false));
}

fn finish(a: &Arena, court: &mut Court) {
    let m = &a.b.men;
    for i in 0..2 {
        court.best(i, "block_row", m[i].best_blocks as f32);
        if m[i].wins >= WINS && m[i].hurt == 0 {
            court.stat(i, "untouched", 1.0);
        }
    }
    let marks: Vec<Option<f32>> = m.iter().map(|m| Some(f32::from(m.wins))).collect();
    let detail = |i: usize| format!("{}-{} · {} golpes, {} paradas seguidas", m[i].wins, m[1 - i].wins, m[i].hits, m[i].best_blocks);
    court.finish(rank(&marks, false, detail));
}
