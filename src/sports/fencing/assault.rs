//! El asalto en pantalla: quien juega avanza por el recorrido y la tripulación de la Marejada sale a
//! su encuentro. Los que caen, al agua; los que se marean, sentados.

use std::collections::BTreeMap;
use std::f32::consts::PI;

use bevy::prelude::*;

use super::arena::{Stuff, from_side, guard_of, label, real_cut, swordsman};
use super::course::{self, Course, NAMES, SEA};
use super::onslaught::*;
use super::rules::{mirror, way};
use super::scene::{self, Bar, Slash};
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::{Action, Anim, AvatarAnim, Target, anim};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Source};
use crate::network::{Haptic, Pad};
use crate::play::crowd::Gaze;
use crate::play::hud::{Corner, Gauge, Piece};
use crate::play::movers::Toss;
use crate::play::{Actor, Cameras, Court, fx, rank};
use crate::progress::Progress;
use crate::state::*;
use crate::ui::widgets::heart;
use crate::ui::world::WorldLabel;

/// Un rival en escena. Se reutiliza: `id` es de quién hace ahora.
#[derive(Component)]
pub struct Rogue {
    kind: Kind,
    id: Option<u32>,
    /// Fuera de combate: desde cuándo, dónde estaba y si se va al agua.
    out: Option<(f32, Vec3, bool)>,
    wet: bool,
}

/// Coco en vuelo de este rival.
#[derive(Component)]
pub struct Coconut(u32);

/// Los corazones y las vidas, en pantalla.
#[derive(Component)]
pub struct Hearts;

#[derive(Resource)]
pub struct Assault {
    pub r: Run,
    course: Course,
    prepared: bool,
    shown: (u8, u8),
    /// Cómo cae cada uno: al agua o mareado.
    fate: BTreeMap<u32, bool>,
    cast: u32,
    closing: Option<f32>,
    hold: f32,
    joy: usize,
    /// Cámara que salta en vez de volar: al volver al punto de control.
    jump: bool,
}

type Rogues<'w, 's> = Query<'w, 's, (Entity, &'static mut Rogue, &'static mut Transform, &'static mut AvatarAnim, &'static mut Visibility), (Without<Actor>, Without<Slash>, Without<Bar>)>;

fn frame(c: &Course, at: f32) -> (Vec3, Vec3, f32) {
    let side = if c.kind == 1 { 0.9 } else { 1.15 };
    (c.at(at - 3.5, side) + Vec3::Y * 2.45, c.at(at + 2.6, 0.0) + Vec3::Y * 1.0, 0.76)
}

/// Dónde está un rival.
fn place(c: &Course, at: f32, f: &Foe) -> Vec3 {
    let side = f32::from(f.slot);
    c.at(at + f.far * (1.0 - 0.14 * side.abs()), side * (0.85 + 0.12 * f.far.min(5.0)))
}

#[allow(clippy::too_many_arguments)]
pub fn setup(mut kit: Kit, session: Res<Session>, seats: Res<Seats>, lobby: Res<Lobby>, progress: Res<Progress>, game: Res<crate::play::Match>, mut cams: Cameras, mut gaze: ResMut<Gaze>) {
    let human = !session.automatic(&seats, 0);
    let level = lobby.difficulty;
    let kind = lobby.option.min(2);
    let c = Course::new(kind);
    let skill = if game.champion == Some(0) { 1.0 } else { level.pick(0.35, 0.62, 0.86) };
    let r = Run::new(kind, human, skill, level.pick(0.0, 0.5, 1.0), rand::random());
    let root = fx::scene_root(&mut kit);
    let mut kids = vec![];
    course::build(&mut kit, &c, lobby.daytime, &mut kids);
    let at = Transform::from_translation(c.at(0.0, 0.0)).with_rotation(Quat::from_rotation_y(c.yaw(0.0)));
    let e = swordsman(&mut kit, &session, &progress, 0, human, at, &mut kids);
    label(&mut kit, &session, 0, WorldLabel::over(e, 2.12));
    (1..=4).for_each(|k| scene::marks(&mut kit, k, &mut kids));
    // Los primeros esperan ya vestidos; los demás se van sumando.
    let mut cast = 0;
    for kind in [Kind::Rookie, Kind::Rookie, Kind::Guard, Kind::Guard, Kind::Thrower, Kind::Swift, Kind::Brute, Kind::Boss] {
        kids.push(rogue(&mut kit, kind, &mut cast));
    }
    kit.adopt(root, &kids);
    cams.split(&[]);
    let end = frame(&c, 0.0);
    let far = c.at(46.0, 0.0);
    let sweep = if kind == 1 { Vec3::new(27.0, 12.0, -22.0) } else { far + Vec3::new(17.0, 9.0, 12.0) };
    cams.main.fly(vec![(sweep, if kind == 1 { Vec3::new(0.0, 5.0, -50.0) } else { far + Vec3::Y * 1.5 }, 0.80), (c.at(16.0, 6.5) + Vec3::Y * 4.5, c.at(8.0, 0.0) + Vec3::Y, 0.74), end], 7.0);
    gaze.0 = None;
    kit.commands.insert_resource(Assault { r, course: c, prepared: false, shown: (0, 0), fate: default(), cast, closing: None, hold: 0.0, joy: rand::random::<u32>() as usize % 8, jump: false });
}

fn rogue(kit: &mut Kit, kind: Kind, cast: &mut u32) -> Entity {
    *cast += 1;
    let e = course::villain(kit, kind, Transform::from_xyz(0.0, -40.0, 0.0), *cast);
    kit.commands.entity(e).insert((Rogue { kind, id: None, out: None, wet: false }, Visibility::Hidden));
    e
}

#[allow(clippy::too_many_arguments)]
pub fn play(mut kit: Kit, mut court: Court, mut assault: ResMut<Assault>, mut cams: Cameras, mut stuff: Stuff, mut rogues: Rogues, cocos: Query<(Entity, &Coconut)>, hearts: Query<Entity, With<Hearts>>, mut loops: ResMut<Loops>) {
    let a = &mut *assault;
    if !a.prepared {
        a.prepared = true;
        stuff.record(&mut kit);
    }
    let dt = court.dt();
    for (_, act) in court.moves() {
        if let Act::Swing(s) = act && real_cut(&s, court.control(0).source, a.hold) {
            a.r.swing(&s);
        }
    }
    a.r.human = !court.bot(0);
    let line = guard_of(court.control(0));
    a.hold = if line.is_some() { a.hold + dt } else { 0.0 };
    a.r.block(line);
    a.r.advance(dt);
    for e in std::mem::take(&mut a.r.events) {
        tell(e, a, &mut kit, &mut court, &mut cams, &mut stuff, &mut rogues, &cocos);
    }
    foes(a, &mut kit, &mut rogues);
    hero(a, &court, &mut stuff);
    marks(a, &mut stuff, court.level());
    pad(a, &mut court);
    board(a, &mut kit, &mut court, &hearts);
    let busy = a.r.stage == Stage::Fight;
    loops.hum(Loop::Murmur, 0, if busy { 0.22 } else { 0.12 }, 0.9);
    film(a, &mut cams);
    if a.r.stage == Stage::Over {
        let until = *a.closing.get_or_insert(court.t() + 3.2);
        if court.t() > until {
            hearts.iter().for_each(|e| kit.commands.entity(e).despawn());
            finish(a, &mut court);
        }
    }
}

fn hero_at(a: &Assault) -> Vec3 {
    a.course.at(a.r.at, 0.0)
}

fn foe(a: &Assault, id: u32) -> Option<&Foe> {
    a.r.foes.iter().find(|f| f.id == id)
}

fn spot(a: &Assault, id: u32) -> Vec3 {
    foe(a, id).map_or(hero_at(a), |f| place(&a.course, a.r.at, f))
}

fn act_foe(rogues: &mut Rogues, id: u32, f: impl FnOnce(&mut AvatarAnim)) {
    if let Some(mut r) = rogues.iter_mut().find(|r| r.1.id == Some(id)) {
        f(&mut r.3);
    }
}

#[allow(clippy::too_many_arguments)]
fn tell(e: News, a: &mut Assault, kit: &mut Kit, court: &mut Court, cams: &mut Cameras, stuff: &mut Stuff, rogues: &mut Rogues, cocos: &Query<(Entity, &Coconut)>) {
    let me = hero_at(a) + Vec3::Y * 1.12;
    let ahead = a.course.spot(a.r.at).dir;
    let person = !court.bot(0);
    let gone = |kit: &mut Kit, id: u32| cocos.iter().filter(|c| c.1.0 == id).for_each(|c| kit.commands.entity(c.0).despawn());
    match e {
        News::Level(n) => {
            if n == 1 { fx::shout(&mut kit.commands, NAMES[a.course.kind], scene::TEAL, 1.6) }
            if n > 1 { sfx_with(&mut kit.commands, Sfx::Good, 0.5, 0.9 + 0.04 * n as f32) }
            if n == 4 && a.r.swings == 0 { court.best(0, "peaceful", 1.0) }
        }
        News::Checkpoint(n) => {
            fx::shout(&mut kit.commands, "Punto de control", scene::TEAL, 1.2);
            sfx_with(&mut kit.commands, Sfx::Fanfare, 0.5, 1.2);
            fx::hooray(kit, a.course.at((n - 1) as f32 * SPAN + 0.5, 0.0) + Vec3::Y * 3.6);
        }
        News::Boss => {
            fx::shout(&mut kit.commands, "¡Capitana Marejada!", scene::CORAL, 1.6);
            sfx_with(&mut kit.commands, Sfx::Quake, 0.7, 1.2);
        }
        News::Born(id) => {
            let Some(kind) = foe(a, id).map(|f| f.kind) else { return };
            sfx_with(&mut kit.commands, Sfx::Gate, 0.2, 1.4);
            let at = spot(a, id);
            fx::dust(kit, at, hex(0xf3e2c4), 0.8);
            if let Some(mut r) = rogues.iter_mut().find(|r| r.1.kind == kind && r.1.id.is_none()) {
                (r.1.id, r.1.out, r.1.wet) = (Some(id), None, false);
                r.3.relax();
                r.3.play(Anim::SwordGuard);
                (r.2.translation, *r.4) = (at, Visibility::Inherited);
            } else {
                // No quedaba ninguno libre de esa clase: otro más a la compañía.
                let e = rogue(kit, kind, &mut a.cast);
                kit.commands.entity(e).insert((Rogue { kind, id: Some(id), out: None, wet: false }, Visibility::Inherited, Transform::from_translation(at).with_scale(Vec3::splat(course::size(kind)))));
                fx::loose(kit, e);
            }
        }
        News::Wind { foe: id, .. } => {
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.3, 0.7);
            if foe(a, id).is_some_and(|f| f.kind == Kind::Thrower) {
                fx::pop_text(kit, spot(a, id) + Vec3::Y * 2.3, "¡Coco va!", 26.0, hex(0x8a5a3c), 0.8);
            }
        }
        News::Strike { foe: id, dir, wait } => {
            act_foe(rogues, id, |p| { p.strike(Action::Cut(dir), wait).meet(me + ahead * 0.15); });
            sfx_with(&mut kit.commands, Sfx::Slash, 0.4, 1.0);
        }
        News::Throw { foe: id, wait } => {
            act_foe(rogues, id, |p| { p.act(Action::Throw); });
            let mesh = kit.cached("coco", course::coconut);
            let toy = kit.mats.toy.clone();
            let from = spot(a, id) + Vec3::Y * 1.75;
            let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), Transform::from_translation(from), Toss { from, to: me + ahead * 0.35, height: 0.75, spin: Vec3::new(9.0, 2.0, 0.0), t: 0.0, seconds: wait, vanish: true }, Coconut(id))).id();
            fx::loose(kit, e);
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.5, 0.9);
        }
        News::Swing { dir, wait } => {
            let near = a.r.foes.iter().filter(|f| !f.out() && f.far < 2.4).min_by(|x, y| x.far.total_cmp(&y.far));
            let at = near.map_or(me + ahead * 1.1, |f| place(&a.course, a.r.at, f) + Vec3::Y * 1.12 - ahead * 0.15);
            stuff.act(0, |p| { p.strike(Action::Cut(dir), wait).meet(at); });
            stuff.glow(0, true);
            sfx_with(&mut kit.commands, Sfx::Slash, 0.45, 1.15);
        }
        News::Hit { foe: id, dir, down } => {
            let at = spot(a, id) + Vec3::Y * 1.15;
            sfx_with(&mut kit.commands, Sfx::Bonk, if down { 1.0 } else { 0.8 }, if down { 0.9 } else { 1.1 });
            fx::burst(kit, at, Color::WHITE, 10, 0.05, 3.0);
            fx::ring(kit, at - ahead * 0.2, -ahead, lighten(PLAYER_COLORS[0], 0.3), 0.6);
            cams.main.shake = cams.main.shake.max(0.07);
            if person { court.buzz(0, Haptic::Good) }
            if down {
                a.fate.insert(id, true);
                court.stat(0, "foes", 1.0);
                if a.r.streak.is_multiple_of(5) { fx::pop_text(kit, me + Vec3::Y * 1.3, &format!("¡{} seguidos!", a.r.streak), 30.0, hex(0xd98a00), 1.0) }
            } else {
                act_foe(rogues, id, |p| { p.act(Action::Hurt(from_side(dir))); });
            }
        }
        News::Parried { foe: id, .. } => {
            let at = (spot(a, id) + Vec3::Y * 1.2).lerp(me, 0.4);
            stuff.act(0, |p| { p.act(Action::Stagger); });
            sfx_with(&mut kit.commands, Sfx::Clash, 0.9, 1.0);
            fx::sparks(kit, at, Vec3::Y - ahead * 0.4, hex(0xffd66b), 0.8);
            fx::pop_text(kit, spot(a, id) + Vec3::Y * 2.3, "¡Parado!", 26.0, hex(0xc0453c), 0.8);
            if person { court.buzz(0, Haptic::Hit) }
        }
        News::Blocked { foe: id } => {
            let at = (spot(a, id) + Vec3::Y * 1.2).lerp(me, 0.75);
            sfx_with(&mut kit.commands, Sfx::Clash, 0.9, 1.1);
            fx::sparks(kit, at, ahead + Vec3::Y * 0.5, hex(0xffd66b), 0.8);
            fx::ring(kit, at, ahead, hex(0x9ff7e6), 0.7);
            gone(kit, id);
            if foe(a, id).is_some_and(|f| f.kind != Kind::Thrower) { act_foe(rogues, id, |p| { p.act(Action::Stagger); }) }
            if person { court.buzz(0, Haptic::Good) }
        }
        News::Dizzy(id) => {
            a.fate.insert(id, false);
            court.stat(0, "foes", 1.0);
            fx::pop_text(kit, spot(a, id) + Vec3::Y * 2.2, "Mareado", 26.0, hex(0x15938c), 0.9);
        }
        News::Return(id) => {
            a.fate.insert(id, true);
            court.stat(0, "foes", 1.0);
            gone(kit, id);
            let to = spot(a, id) + Vec3::Y * 1.3;
            let (mesh, toy) = (kit.cached("coco", course::coconut), kit.mats.toy.clone());
            let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), Transform::from_translation(me + ahead * 0.8), Toss { from: me + ahead * 0.8, to, height: 0.3, spin: Vec3::new(-14.0, 0.0, 3.0), t: 0.0, seconds: 0.22, vanish: true })).id();
            fx::loose(kit, e);
            sfx_with(&mut kit.commands, Sfx::Bonk, 1.0, 1.3);
            fx::pop_text(kit, to + Vec3::Y, "¡Devuelto!", 30.0, hex(0xd98a00), 1.0);
        }
        News::Hurt { left, .. } => {
            stuff.act(0, |p| { p.act(Action::Hurt(crate::motion::Side::Right)); });
            sfx_with(&mut kit.commands, Sfx::Bonk, 1.0, 0.7);
            sfx_with(&mut kit.commands, Sfx::Bad, 0.4, 0.9);
            fx::burst(kit, me, hex(0xff8a7a), 10, 0.05, 2.5);
            cams.main.shake = cams.main.shake.max(0.16);
            if person { court.buzz(0, Haptic::Hit) }
            if left == 0 {
                stuff.act(0, |p| { p.blade = None; p.act(Action::Knockdown); });
                fx::shout(&mut kit.commands, "¡Al suelo!", scene::CORAL, 1.2);
            } else if left == 1 {
                fx::pop_text(kit, me + Vec3::Y * 1.3, "¡Último corazón!", 28.0, hex(0xc0453c), 1.1);
            }
        }
        News::Retry { lives, .. } => {
            stuff.act(0, |p| { p.relax(); p.play(Anim::SwordGuard); });
            fx::shout(&mut kit.commands, if lives == 1 { "Última vida" } else { "¡Otra vez!" }, scene::TEAL, 1.2);
            for mut r in rogues.iter_mut() {
                (r.1.id, r.1.out, *r.4) = (None, None, Visibility::Hidden);
            }
            cocos.iter().for_each(|c| kit.commands.entity(c.0).despawn());
            a.jump = true;
        }
        News::Heart => {
            fx::pop_text(kit, me + Vec3::Y * 1.3, if a.r.stage == Stage::Walk { "Corazones llenos" } else { "Un corazón más" }, 28.0, hex(0xd9465f), 1.2);
            sfx_with(&mut kit.commands, Sfx::Good, 0.8, 1.3);
        }
        News::Over(won) => {
            stuff.act(0, |p| {
                p.blade = None;
                if won { p.play(anim::joy(a.joy)) }
            });
            fx::shout(&mut kit.commands, if won { "¡Recorrido superado!" } else { "Hasta aquí" }, if won { scene::TEAL } else { scene::CORAL }, 2.0);
            if won {
                sfx(&mut kit.commands, Sfx::Fanfare);
                for k in 0..3 {
                    let side = [-2.4, 0.0, 2.4][k];
                    fx::firework(kit, a.course.at(a.r.at + 5.0, side) + Vec3::Y * (4.4 + 0.6 * k as f32), PLAYER_COLORS[k], 1.4);
                }
            } else {
                sfx(&mut kit.commands, Sfx::Aww);
            }
        }
    }
}

/// Todos los rivales en su sitio: los que pelean, los que vuelan al agua y los que se sientan.
fn foes(a: &mut Assault, kit: &mut Kit, rogues: &mut Rogues) {
    let now = a.r.clock;
    let me = hero_at(a);
    let c = &a.course;
    let up = c.spot(a.r.at).right();
    for (_, mut r, mut t, mut p, mut vis) in rogues.iter_mut() {
        let Some(id) = r.id else { continue };
        let Some(f) = a.r.foes.iter().find(|f| f.id == id) else {
            // Ya no está en la partida: libre para otro papel.
            (r.id, r.out, *vis) = (None, None, Visibility::Hidden);
            continue;
        };
        let size = course::size(f.kind);
        let Doing::Out(since) = f.doing else {
            let at = place(c, a.r.at, f);
            t.translation = at;
            t.scale = Vec3::splat(size);
            let d = me - at;
            t.rotation = Quat::from_rotation_y(d.x.atan2(d.z));
            p.look = Some(Target::World(me + Vec3::Y * 1.5));
            p.blade = f.guard.filter(|_| f.kind != Kind::Thrower).map(scene::blade);
            match f.doing {
                Doing::Wind { dir, at } if f.kind != Kind::Thrower => p.wind(Action::Cut(dir), 1.0 - ((at - now) / 0.45).clamp(0.0, 1.0) * 0.55),
                Doing::Wind { at, .. } => p.wind(Action::Throw, 1.0 - ((at - now) / 0.6).clamp(0.0, 1.0)),
                _ => p.unwind(),
            }
            continue;
        };
        let s = now - since;
        let water = a.fate.get(&id).copied().unwrap_or(true);
        if r.out.is_none() {
            r.out = Some((since, t.translation, water));
            (p.blade, p.look) = (None, None);
            p.act(if water { Action::Topple } else { Action::Knockdown });
        }
        let Some((_, from, water)) = r.out else { continue };
        if !water {
            // Sentado un momento, y se retira en una nube.
            let k = ((s - 1.5) / 0.35).clamp(0.0, 1.0);
            if k > 0.0 && k < 0.12 { fx::smoke(kit, from + Vec3::Y * 0.4, Color::WHITE, 0.8) }
            t.scale = Vec3::splat((size * (1.0 - k)).max(1e-3));
            continue;
        }
        // Por encima del pretil y al agua.
        let side = f.slot.signum() as f32;
        let out = c.plunge(if side == 0.0 { if id.is_multiple_of(2) { 1.0 } else { -1.0 } } else { side });
        let s = s.max(0.0);
        let at = from + up * out * 4.6 * s + Vec3::Y * (4.6 * s - 6.4 * s * s);
        if at.y > SEA - 0.4 {
            t.translation = at;
            t.rotation = Quat::from_rotation_y((-up.x * out).atan2(-up.z * out)) * Quat::from_rotation_x(-2.2 * s.min(1.2));
        } else if !r.wet {
            r.wet = true;
            fx::splash(kit, at.with_y(SEA));
            sfx_with(&mut kit.commands, Sfx::Splash, 0.6, 1.1);
            *vis = Visibility::Hidden;
        }
    }
}

fn hero(a: &Assault, court: &Court, stuff: &mut Stuff) {
    let r = &a.r;
    for (_, _, mut t, mut p) in &mut stuff.people {
        t.translation = hero_at(a);
        t.rotation = Quat::from_rotation_y(a.course.yaw(r.at) + if a.closing.is_some() { PI } else { 0.0 });
        if matches!(r.stage, Stage::Down(_) | Stage::Over) { p.look = None; continue }
        let near = r.foes.iter().filter(|f| !f.out()).min_by(|x, y| x.far.total_cmp(&y.far));
        p.look = near.map(|f| Target::World(place(&a.course, r.at, f) + Vec3::Y * 1.45));
        let c = court.control(0);
        let sensors = r.human && c.source == Source::Sensors;
        p.blade = if sensors { Some(c.blade) } else { r.guard.map(scene::blade) };
        p.play(Anim::SwordGuard);
    }
    let cutting = stuff.people.iter().next().is_some_and(|p| matches!(p.3.acting(), Some((Action::Cut(_), _))));
    stuff.glow(0, cutting);
}

/// La flecha del golpe que viene, y las guardias.
fn marks(a: &Assault, stuff: &mut Stuff, level: Difficulty) {
    let (r, c) = (&a.r, &a.course);
    let now = r.clock;
    let me = hero_at(a);
    let hide = Vec3::splat(1e-3);
    let facing = |at: Vec3| { let d = me - at; d.x.atan2(d.z) + PI };
    let winding = r.foes.iter().find_map(|f| match f.doing { Doing::Wind { dir, at } if f.kind != Kind::Thrower => Some((f, dir, at)), _ => None });
    for (s, mut t) in &mut stuff.slashes {
        let Some((f, dir, at)) = winding.filter(|_| s.0 == 1) else { t.scale = hide; continue };
        let p = place(c, r.at, f);
        let toward = (me - p).with_y(0.0).normalize_or(Vec3::Z);
        let left = (at - now).max(0.0);
        t.translation = p + toward * 0.75 + Vec3::Y * 1.32 * course::size(f.kind);
        t.rotation = scene::aimed(way(dir), facing(p));
        t.scale = Vec3::splat(0.42 * (1.0 + 0.10 * (now * 22.0).sin() * (1.0 - left).clamp(0.0, 1.0)));
    }
    let guards: Vec<&Foe> = r.foes.iter().filter(|f| f.guard.is_some() && !f.out()).collect();
    for (s, mut t) in &mut stuff.bars {
        if s.0 == 0 {
            // La propia o, en fácil, dónde ponerla.
            let line = match (r.guard, winding) {
                (Some(g), _) => Some((g, 0.50)),
                (None, Some((_, dir, _))) if r.human && level == Difficulty::Easy => Some((mirror(way(dir)).perp(), 0.40 + 0.06 * (now * 14.0).sin())),
                _ => None,
            };
            let Some((line, size)) = line else { t.scale = hide; continue };
            let d = c.spot(r.at).dir;
            t.translation = me + d * 0.52 + Vec3::Y * 1.22;
            t.rotation = scene::aimed(line, c.yaw(r.at) + PI);
            t.scale = Vec3::splat(size);
            continue;
        }
        let Some(f) = guards.get(s.0 - 1) else { t.scale = hide; continue };
        let p = place(c, r.at, f);
        let toward = (me - p).with_y(0.0).normalize_or(Vec3::Z);
        t.translation = p + toward * 0.52 + Vec3::Y * 1.22 * course::size(f.kind);
        t.rotation = scene::aimed(f.guard.unwrap_or(Vec2::Y), facing(p));
        t.scale = Vec3::splat(0.50);
    }
}

fn pad(a: &Assault, court: &mut Court) {
    if court.bot(0) {
        return;
    }
    let r = &a.r;
    let near = r.foes.iter().filter(|f| !f.out() && f.far < 2.3).min_by(|x, y| x.far.total_cmp(&y.far));
    let (title, text) = match r.stage {
        Stage::Down(_) => ("¡Al suelo!", "Ahora te levantas."),
        Stage::Over => ("Se acabó", "¡Buena pelea!"),
        Stage::Walk => ("Adelante", "Coge aire."),
        Stage::Fight if r.clock < r.daze => ("¡Parado!", "Aguanta un instante."),
        Stage::Fight => match near {
            _ if r.foes.iter().any(|f| f.kind == Kind::Thrower && matches!(f.doing, Doing::Cut { .. })) => ("¡Coco!", "Córtalo o bloquea."),
            _ if r.foes.iter().any(|f| matches!(f.doing, Doing::Wind { .. })) => ("¡Te atacan!", "Bloquea con la hoja cruzada."),
            Some(f) if f.guard.is_some() => ("Se cubre", "Corta por donde va su hoja."),
            Some(_) => ("¡Corta!", "Está a tu alcance."),
            None => ("¡Ya vienen!", "Prepárate."),
        },
    };
    let on = matches!(r.stage, Stage::Fight | Stage::Walk);
    if on {
        court.pad(0, title, text, true, Pad::new(Gesture::Blade).grip("Bloquear").hint("Mantén el botón para bloquear.").gauge(r.stamina));
    } else {
        court.watch(0, title, text);
    }
}

fn board(a: &mut Assault, kit: &mut Kit, court: &mut Court, hearts: &Query<Entity, With<Hearts>>) {
    let r = &a.r;
    if a.shown != (r.hearts, r.lives) && r.stage != Stage::Over {
        a.shown = (r.hearts, r.lives);
        hearts.iter().for_each(|e| kit.commands.entity(e).despawn());
        let (left, lives) = a.shown;
        let e = crate::ui::canvas(&mut kit.commands, 8, |p| {
            for k in 0..HEARTS {
                let full = k < left;
                heart(p, 44.0 + 54.0 * f32::from(k), 640.0, 46.0, if full { hex(0xf5465f) } else { hex(0x31434d) });
            }
            p.spawn((crate::ui::widgets::at(44.0, 604.0, 260.0, 30.0), Text::new(if lives == 1 { "Última vida".to_string() } else { format!("{lives} vidas") }), TextFont { font_size: 24.0, ..default() }, TextColor(Color::WHITE)));
        });
        kit.commands.entity(e).insert((Hearts, crate::ui::scenery::SceneRoot, DespawnOnExit(Screen::Match)));
    }
    let score = r.score.to_string();
    if court.hud.scores[0] != score { court.hud.scores[0] = score }
    let note = if r.streak >= 3 { format!("{} seguidos", r.streak) } else { "rivales".into() };
    if court.hud.notes[0] != note { court.hud.notes[0] = note }
    let clock = if r.level == LEVELS { "Tramo final".to_string() } else { format!("Tramo {} de {LEVELS}", r.level) };
    if court.hud.clock != clock { court.hud.clock = clock }
    match r.boss() {
        Some(b) => court.hud.pin("jefa", 0, None, Corner::Bottom, Piece::Bar(Gauge { label: Kind::Boss.title().into(), value: f32::from(b.hp) / f32::from(Kind::Boss.hp()), color: course::color(Kind::Boss), sweet: None })),
        None => court.hud.drop("jefa"),
    }
}

fn film(a: &mut Assault, cams: &mut Cameras) {
    let shot = if a.closing.is_some() {
        let s = a.r.at;
        (a.course.at(s - 3.4, 0.9) + Vec3::Y * 1.5, a.course.at(s, 0.0) + Vec3::Y * if a.r.lives > 0 { 1.15 } else { 0.5 }, 0.72)
    } else {
        frame(&a.course, a.r.at)
    };
    if std::mem::take(&mut a.jump) { cams.main.cut_to(shot.0, shot.1, shot.2) } else { cams.main.aim(shot.0, shot.1, shot.2) }
    cams.main.speed = if a.closing.is_some() { 2.4 } else { 5.0 };
}

fn finish(a: &Assault, court: &mut Court) {
    let r = &a.r;
    court.best(0, "streak", r.best as f32);
    let won = r.lives > 0;
    if won && r.hearts == HEARTS { court.stat(0, "full_hearts", 1.0) }
    let detail = |_| if won { format!("Recorrido superado · {} seguidos", r.best) } else { format!("Hasta el tramo {} · {} seguidos", r.level, r.best) };
    court.finish(rank(&[Some(r.score as f32)], false, detail));
}
