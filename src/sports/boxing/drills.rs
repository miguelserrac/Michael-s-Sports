//! Los tres retos de boxeo en pantalla: lleva `gym` al ring del polideportivo.

use std::f32::consts::PI;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::bout::Kind;
use super::gym::{Gym, LIVES, News};
use super::scene::{self, FLOOR, Sign, Warning};
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::{Action, Anim, AvatarAnim, Limb, Target, anim};
use crate::catalog::Sport;
use crate::gear;
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Side, Source, Swing};
use crate::network::{Haptic, Pad};
use crate::play::crowd::{Gaze, Mood};
use crate::play::hud::{Corner, Piece};
use crate::play::{Actor, Court, fx};
use crate::progress::Progress;
use crate::state::*;
use crate::textures::Tex;
use crate::training::Drill;
use crate::ui::scenery::CameraRig;

/// Sitio de quien juega, y de lo que tiene delante.
const SPOT: Vec3 = Vec3::new(0.0, FLOOR, 0.72);
const BAG: Vec3 = Vec3::new(0.0, FLOOR + 1.32, -0.32);
/// De donde cuelga el saco.
const HOOK: f32 = 1.55;
const COACH: Vec3 = Vec3::new(0.0, FLOOR, -0.62);
const MITT: Vec3 = Vec3::new(0.27, FLOOR + 1.46, -0.10);
/// Boca del lanzador de pelotas.
const MUZZLE: Vec3 = Vec3::new(0.0, FLOOR + 1.15, -2.0);
/// Radio de cada pelota de espuma, y las que se ven a la vez.
const FOAM: f32 = 0.14;
const POOL: usize = 6;
/// La despedida, antes de los resultados.
const FAREWELL: f32 = 2.0;
/// Los que pisan los bordes de la lona mientras otro juega.
const SACKS: [Color; 4] = [hex(0xd8365a), hex(0x1fb3ab), hex(0xf4a62a), hex(0x7a5bd0)];

#[derive(Resource)]
pub struct Class {
    g: Gym,
    /// Vaivén del saco: ángulo y velocidad, de lado y hacia atrás.
    swing: Vec2,
    pull: Vec2,
    /// Pelotas que ya han pasado o han dado: dónde, hacia dónde y desde cuándo.
    spent: Vec<(Vec3, Vec3, f32)>,
    /// Manopla tocada y cuándo.
    push: (Side, f32),
    kick: f32,
    shown: Option<(Side, bool)>,
    end: Option<f32>,
}

/// Lo que se mueve en los retos.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Bit {
    Bag,
    Foam(usize),
    Mitt(Side),
    Barrel,
}

#[derive(Component)]
pub struct Coach;

fn sign(s: Side) -> f32 {
    if s == Side::Right { 1.0 } else { -1.0 }
}

#[allow(clippy::too_many_arguments)]
pub fn setup(mut kit: Kit, session: Res<Session>, game: Res<crate::play::Match>, lobby: Res<Lobby>, progress: Res<Progress>, mut rig: ResMut<CameraRig>, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>) {
    let Some(d) = game.drill else { return };
    let me = game.relay.now();
    let root = fx::scene_root(&mut kit);
    let mut kids = vec![];
    scene::people(&mut kit, &session, &mut kids);
    scene::lights(&mut kit, lobby.daytime, &mut kids);
    let mut row = 0;
    for i in 0..session.len() {
        let at = if i == me { SPOT } else {
            row += 1;
            Vec3::new(if row % 2 == 0 { -2.35 } else { 2.35 }, FLOOR, 1.4 - 0.85 * ((row - 1) / 2) as f32)
        };
        let to = if i == me { Vec3::NEG_Z } else { (BAG - at).with_y(0.0) };
        let e = fx::player(&mut kit, &session, i, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(to.x.atan2(to.z))), if i == me { Anim::BoxGuard } else { [Anim::Watch, Anim::ArmsCrossed, Anim::Hips][i % 3] });
        if i == me {
            scene::dress(&mut kit, e, gear::Look::of(PLAYER_COLORS[i], progress.skill(&session.players[i].spec.id, Sport::Boxing)));
            crate::sports::tennis::scene::halo(&mut kit, e, i);
        }
        if i != me {
            fx::name_over(&mut kit, e, i, &session, 2.05);
        }
        kids.push(e);
    }
    match d {
        Drill::HeavyBag => sack(&mut kit, &mut kids),
        Drill::Dodging => thrower(&mut kit, &mut kids),
        _ => mitts(&mut kit, &mut kids),
    }
    scene::warnings(&mut kit, 0, &mut kids);
    kit.adopt(root, &kids);
    let (eye, look, fov) = behind(d);
    rig.fly(vec![(Vec3::new(8.0, 5.6, 7.6), Vec3::new(0.0, 1.4, 0.0), 0.72), (Vec3::new(-3.4, 3.1, 2.4), Vec3::new(0.0, 2.0, -0.4), 0.72), (eye, look, fov)], 5.0);
    gaze.0 = Some(Vec3::Y * 2.0);
    mood.0 = 0.0;
    let g = Gym::new(d, rand::random());
    kit.commands.insert_resource(Class { g, swing: Vec2::ZERO, pull: Vec2::ZERO, spent: vec![], push: (Side::Left, -9.0), kick: -9.0, shown: None, end: None });
}

/// Por encima del hombro, como en el combate. Con manoplas, más de lado: si no, la cabeza tapa una.
fn behind(d: Drill) -> (Vec3, Vec3, f32) {
    if d == Drill::Mitts {
        return (Vec3::new(2.15, FLOOR + 2.2, 2.2), Vec3::new(0.05, FLOOR + 1.26, 0.05), 0.66);
    }
    (Vec3::new(1.05, FLOOR + 1.98, 2.85), Vec3::new(0.08, FLOOR + 1.24, -0.45), 0.66)
}

/// El saco, colgado de un arco de madera.
fn sack(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let frame = kit.cached("arco del saco", || {
        let mut g = Geo::new();
        let top = BAG.y - FLOOR + HOOK;
        for x in [-1.75f32, 1.75] {
            g.tex(Tex::Wood).tube(&[Vec3::new(x, 0.0, 0.0), Vec3::new(x, top, 0.0)], 0.075, hex(0xb98052));
            for z in [-0.75f32, 0.75] {
                g.capsule(Vec3::new(x, 0.04, z), Vec3::new(x, 0.75, 0.0), 0.05, 0.05, hex(0xa9744a));
            }
            g.tex(Tex::Leather).tube(&[Vec3::new(x, 0.35, 0.0), Vec3::new(x, 1.75, 0.0)], 0.12, hex(0xd8365a));
        }
        g.tex(Tex::Wood).tube(&[Vec3::new(-2.0, top, 0.0), Vec3::new(2.0, top, 0.0)], 0.085, hex(0xb98052));
        g.tex(Tex::Metal).torus_oriented(Vec3::new(0.0, top - 0.10, 0.0), Quat::IDENTITY, 0.06, 0.018, hex(0x9fb0bf));
        g
    });
    let toy = kit.mats.toy.clone();
    kids.push(kit.commands.spawn((Mesh3d(frame), MeshMaterial3d(toy.clone()), Transform::from_translation(BAG.with_y(FLOOR)))).id());
    let mesh = skin(kit, 0);
    kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), Transform::from_translation(BAG + Vec3::Y * HOOK), Bit::Bag)).id());
}

/// El saco número `k`, con el origen en el gancho.
fn skin(kit: &mut Kit, k: usize) -> Handle<Mesh> {
    kit.cached_kind("saco", k % SACKS.len(), || {
        let (mut g, c) = (Geo::new(), SACKS[k % SACKS.len()]);
        let at = Vec3::Y * -HOOK;
        g.tex(Tex::Leather).lathe(at, &[(0.0, -0.62), (0.20, -0.61), (0.25, -0.55), (0.262, -0.2), (0.262, 0.2), (0.25, 0.55), (0.20, 0.62), (0.0, 0.63)], 28, c);
        for y in [-0.42f32, 0.42] {
            g.lathe(at + Vec3::Y * y, &[(0.266, -0.05), (0.272, 0.0), (0.266, 0.05)], 28, lighten(c, 0.75));
        }
        // Un sol cosido en medio.
        g.tex(Tex::Plain).disc_z(at + Vec3::Z * 0.268, 0.10, hex(0xffd15c));
        for j in 0..4 {
            let a = PI / 4.0 + j as f32 * PI / 2.0;
            g.tex(Tex::Metal).capsule(at + Vec3::new(a.cos() * 0.19, 0.60, a.sin() * 0.19), Vec3::Y * -0.12, 0.012, 0.012, hex(0x9fb0bf));
        }
        g
    })
}

/// La máquina que lanza pelotas de espuma.
fn thrower(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let [body, barrel] = crate::sports::tennis::drills::cart(kit);
    kit.commands.entity(body).insert(Transform::from_translation(MUZZLE.with_y(FLOOR) - Vec3::Z * 0.45).with_scale(Vec3::splat(0.92)));
    kit.commands.entity(barrel).insert((Transform::from_translation(MUZZLE - Vec3::Z * 0.35), Bit::Barrel));
    kids.extend([body, barrel]);
    let toy = kit.mats.toy.clone();
    for k in 0..POOL {
        let mesh = kit.cached_kind("pelota de espuma", k % 3, || {
            let (mut g, c) = (Geo::new(), [hex(0xff7468), hex(0xffc93a), hex(0x1fb5b0)][k % 3]);
            g.tex(Tex::Cloth).ellipsoid_res(Vec3::ZERO, Vec3::splat(FOAM), c, 22, 14).lathe(Vec3::ZERO, &[(FOAM * 1.01, -0.03), (FOAM * 1.03, 0.0), (FOAM * 1.01, 0.03)], 24, Color::WHITE);
            g
        });
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), hidden(), Bit::Foam(k))).id());
    }
}

fn hidden() -> Transform {
    Transform::from_xyz(0.0, -50.0, 0.0).with_scale(Vec3::splat(1e-3))
}

/// Quien entrena, con las dos manoplas en alto.
fn mitts(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let e = kit.avatar_playing(&scene::judge(), Transform::from_translation(COACH), Anim::Watch, 0.0);
    kit.commands.entity(e).insert(Coach);
    kids.push(e);
    for s in [Side::Left, Side::Right] {
        let mesh = kit.cached("manopla", || {
            let mut g = Geo::new();
            g.tex(Tex::Leather).ellipsoid_res(Vec3::ZERO, Vec3::new(0.150, 0.175, 0.055), Color::WHITE, 24, 14);
            g
        });
        let m = paint(kit, None);
        let ring = kit.cached("cerco de manopla", || {
            let mut g = Geo::new();
            g.tex(Tex::Leather).torus_oriented(Vec3::ZERO, Quat::from_rotation_x(PI / 2.0), 0.155, 0.028, hex(0x24405e)).ellipsoid_res(Vec3::Z * -0.03, Vec3::new(0.15, 0.17, 0.05), hex(0x24405e), 20, 12);
            g
        });
        let toy = kit.mats.toy.clone();
        let rim = kit.commands.spawn((Mesh3d(ring), MeshMaterial3d(toy), Transform::default())).id();
        let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation(at(s)), Bit::Mitt(s))).id();
        kit.adopt(e, &[rim]);
        kids.push(e);
    }
}

fn at(s: Side) -> Vec3 {
    MITT * Vec3::new(sign(s), 1.0, 1.0)
}

/// Apagada, verde o roja.
fn paint(kit: &mut Kit, lit: Option<bool>) -> Handle<StandardMaterial> {
    let (name, c, glow) = match lit {
        None => ("manopla apagada", hex(0xe9dcc4), 0.0),
        Some(false) => ("manopla verde", hex(0x19d08a), 0.9),
        Some(true) => ("manopla roja", hex(0xf03a3a), 0.9),
    };
    kit.material(name, c, |c| StandardMaterial { base_color: c, emissive: c.to_linear() * glow, perceptual_roughness: 0.8, ..default() })
}

type People<'w, 's> = Query<'w, 's, (&'static Actor, &'static mut Transform, &'static mut AvatarAnim), (Without<Bit>, Without<Warning>, Without<Coach>)>;
type Coaches<'w, 's> = Query<'w, 's, &'static mut AvatarAnim, (With<Coach>, Without<Actor>)>;
type Bits<'w, 's> = Query<'w, 's, (Entity, &'static Bit, &'static mut Transform), Without<Warning>>;

#[allow(clippy::too_many_arguments)]
pub fn play(mut kit: Kit, mut court: Court, mut class: ResMut<Class>, mut rig: ResMut<CameraRig>, mut people: People, mut coach: Coaches, mut bits: Bits, mut signs: Query<(&Warning, &mut Transform), Without<Bit>>, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>, mut loops: ResMut<Loops>) {
    let c = &mut *class;
    let (me, dt) = (court.runner(), court.dt());
    court.tally(&mut kit, c.g.mark as f32);
    let control = *court.control(me);
    if court.bot(me) {
        c.g.automatic(court.prowess(me));
    } else {
        c.g.stance(control.lean.x);
    }
    for (_, act) in court.moves().into_iter().filter(|m| m.0 == me) {
        match act {
            Act::Swing(s) => c.g.swing(&s, control.source),
            Act::Stroke(side, power) => c.g.swing(&Swing::new(power.max(0.75)).side(sign(side)), Source::Touch),
            _ => {}
        }
    }
    c.g.advance(dt);
    for e in std::mem::take(&mut c.g.events) {
        tell(e, c, me, &mut kit, &mut court, &mut rig, &mut people, &mut bits, &mut mood);
    }
    // Quien juega se inclina, y mira lo que tiene delante.
    for (a, mut t, mut p) in &mut people {
        if a.0 != me || c.end.is_some() {
            continue;
        }
        let lean = p.lean;
        p.lean = lean + (Vec2::new(c.g.lean * 0.95, 0.0) - lean) * (1.0 - (-18.0 * dt).exp());
        p.look = Some(Target::World(if c.g.drill == Drill::Dodging { MUZZLE } else { BAG }));
        t.translation = SPOT;
    }
    if let Ok(mut a) = coach.single_mut() {
        a.look = Some(Target::World(SPOT + Vec3::Y * 1.5));
        // Su mano derecha queda a la izquierda de quien pega.
        a.reach(Limb::RightHand, Target::World(at(Side::Left) - Vec3::Z * 0.07));
        a.reach(Limb::LeftHand, Target::World(at(Side::Right) - Vec3::Z * 0.07));
    }
    dress(c, &mut kit, &mut bits, dt);
    warn(c, &mut signs);
    pad(c, &mut court, me);
    show(c, &mut court);
    gaze.0 = Some(BAG);
    loops.hum(Loop::Murmur, 0, 0.35 + (c.g.row.max(c.g.chain()) as f32 / 40.0).min(0.35) + mood.0 * 0.4, 1.0 + mood.0 * 0.12);
    if let Some(t) = c.end {
        c.end = Some(t - dt);
        rig.speed = 2.6;
        rig.aim(SPOT + Vec3::new(1.5, 1.7, -3.2), SPOT + Vec3::Y * 1.1, 0.70);
        if t <= 0.0 {
            court.complete(c.g.mark as f32, detail(c.g.drill, c.g.mark));
        }
    } else {
        let (eye, look, fov) = behind(c.g.drill);
        rig.speed = 4.0;
        rig.aim(eye, look, fov);
        if c.g.over() {
            finish(c, me, &mut kit, &mut people, &mut mood);
        }
    }
}

fn detail(d: Drill, n: u32) -> String {
    let (one, many) = match d {
        Drill::HeavyBag => ("saco roto", "sacos rotos"),
        Drill::Dodging => ("pelota esquivada", "pelotas esquivadas"),
        _ => ("punto", "puntos"),
    };
    format!("{n} {}", if n == 1 { one } else { many })
}

fn finish(c: &mut Class, me: usize, kit: &mut Kit, people: &mut People, mood: &mut Mood) {
    c.end = Some(FAREWELL);
    let medal = c.g.drill.medal(c.g.mark as f32) > 0;
    sfx_with(&mut kit.commands, Sfx::Bell, 1.0, 1.0);
    sfx(&mut kit.commands, Sfx::Cheer);
    for (a, mut t, mut p) in people.iter_mut() {
        p.relax();
        p.look = None;
        if a.0 == me {
            p.lean = Vec2::ZERO;
            t.rotation = Quat::from_rotation_y(PI - 0.35);
        }
        p.play(if a.0 != me { Anim::Clap } else if medal { anim::joy(me + c.g.mark as usize) } else { Anim::Wave });
    }
    if medal {
        fx::hooray(kit, SPOT + Vec3::Y * 2.4);
    }
    mood.cheer(if medal { 1.0 } else { 0.5 });
}

/// Cuenta lo que acaba de pasar.
#[allow(clippy::too_many_arguments)]
fn tell(e: News, c: &mut Class, me: usize, kit: &mut Kit, court: &mut Court, rig: &mut CameraRig, people: &mut People, bits: &mut Bits, mood: &mut Mood) {
    let head = SPOT + Vec3::Y * 2.2;
    let (gold, bad, teal) = (hex(0xd98a00), hex(0xc0453c), hex(0x15938c));
    let mut mine = |f: &mut dyn FnMut(&mut AvatarAnim)| people.iter_mut().filter(|p| p.0.0 == me).for_each(|mut p| f(&mut p.2));
    match e {
        News::Punch(blow, wait) => {
            let to = match c.g.drill {
                Drill::HeavyBag => BAG + Vec3::new(sign(blow.hand) * 0.10, if blow.kind == Kind::Body { -0.25 } else { 0.18 }, 0.27),
                _ => at(blow.hand) + Vec3::Z * 0.05,
            };
            mine(&mut |a| { a.strike(scene::action(blow), wait).meet(to); });
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.35, if blow.kind == Kind::Jab { 1.4 } else { 1.1 });
        }
        News::Bag(blow, harm, chain) => {
            let hand = sign(blow.hand);
            let hit = BAG + Vec3::new(hand * 0.10, 0.18, 0.27);
            c.pull += Vec2::new(-hand * if blow.kind == Kind::Hook { 2.2 } else { 0.5 }, -(1.0 + 2.6 * harm));
            sfx_with(&mut kit.commands, Sfx::Punch, 0.6 + 0.5 * harm, 0.85 + 0.02 * chain.min(12) as f32);
            fx::burst(kit, hit, Color::WHITE, 6, 0.04, 1.6 + 2.0 * harm);
            fx::ring(kit, hit, Vec3::Z, lighten(PLAYER_COLORS[me], 0.3), 0.3 + 0.4 * harm);
            rig.shake = rig.shake.max(0.02 + 0.05 * harm);
            court.buzz(me, Haptic::Hit);
            if chain > 0 && chain.is_multiple_of(10) {
                fx::pop_text(kit, head, &format!("¡{chain} sin parar!"), 28.0, gold, 0.9);
                mood.cheer(0.3);
            }
        }
        News::Broken(n) => {
            for k in 0..3 {
                fx::burst(kit, BAG + Vec3::Y * (0.35 * k as f32 - 0.35), hex(0xf0d6a0), 14, 0.07, 3.6);
            }
            fx::dust(kit, BAG.with_y(FLOOR + 0.1), hex(0xf0d6a0), 1.4);
            sfx_with(&mut kit.commands, Sfx::Sand, 1.0, 0.8);
            sfx_with(&mut kit.commands, Sfx::Good, 0.8, 1.0 + 0.04 * n.min(12) as f32);
            fx::pop_text(kit, BAG + Vec3::Y * 1.0, if n == 1 { "¡Primer saco!" } else { "¡Saco roto!" }, 32.0, gold, 0.9);
            court.buzz(me, Haptic::Good);
            rig.shake = rig.shake.max(0.14);
            mood.cheer(0.45);
            // El siguiente baja del arco con otro color.
            let mesh = skin(kit, n as usize);
            bits.iter().filter(|b| *b.1 == Bit::Bag).for_each(|b| { kit.commands.entity(b.0).insert(Mesh3d(mesh.clone())); });
            (c.swing, c.pull) = (Vec2::ZERO, Vec2::ZERO);
        }
        News::Throw(_) => {
            c.kick = c.g.clock;
            sfx_with(&mut kit.commands, Sfx::Pop, 0.8, 0.75);
            fx::burst(kit, MUZZLE, Color::WHITE, 4, 0.05, 0.9);
        }
        News::Dodged(side) => {
            c.spent.push((head_at(side), Vec3::new(side * 0.5, 0.4, 5.6), c.g.clock));
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.6, 1.5);
            sfx_with(&mut kit.commands, Sfx::Good, 0.3, 1.0 + 0.04 * c.g.row.min(15) as f32);
            court.buzz(me, Haptic::Good);
            if c.g.row.is_multiple_of(10) {
                fx::shout(&mut kit.commands, &format!("¡{} seguidas!", c.g.row), hex(0xffb800), 0.9);
                mood.cheer(0.6);
            } else if c.g.row <= 3 {
                fx::pop_text(kit, head, "¡Esquiva!", 28.0, teal, 0.7);
            }
        }
        News::Bonk(side) => {
            c.spent.push((head_at(side), Vec3::new(if side == 0.0 { 1.2 } else { side * 1.8 }, 2.6, -2.4), c.g.clock));
            mine(&mut |a| { a.act(Action::Hurt(if side < 0.0 { Side::Left } else { Side::Right })); });
            sfx_with(&mut kit.commands, Sfx::Bonk, 0.9, 1.2);
            court.buzz(me, Haptic::Bad);
            rig.shake = rig.shake.max(0.12);
            mood.sigh();
            let text = match c.g.lives {
                0 => "¡Se acabó!".to_string(),
                1 => "¡Ay! Te queda una vida".into(),
                n => format!("¡Ay! Te quedan {n} vidas"),
            };
            fx::shout(&mut kit.commands, &text, hex(0xe0704a), 1.0);
        }
        News::Light(cue) => sfx_with(&mut kit.commands, Sfx::Tick, 0.7, if cue.red { 0.6 } else { 1.3 }),
        News::Mitt { side, points } => {
            c.push = (side, c.g.clock);
            let hit = at(side) + Vec3::Z * 0.05;
            sfx_with(&mut kit.commands, Sfx::Punch, 0.8, 1.15);
            sfx_with(&mut kit.commands, Sfx::Good, 0.3, 1.0 + 0.04 * c.g.row.min(15) as f32);
            fx::ring(kit, hit, Vec3::Z, hex(0x7ff0c4), 0.55);
            fx::burst(kit, hit, Color::WHITE, 8, 0.045, 2.0);
            fx::pop_text(kit, hit + Vec3::Y * 0.42, if points > 1 { "¡Rapidísimo! +2" } else { "+1" }, 28.0, if points > 1 { gold } else { teal }, 0.7);
            court.buzz(me, Haptic::Good);
            if c.g.row.is_multiple_of(10) {
                fx::shout(&mut kit.commands, &format!("¡{} seguidos!", c.g.row), hex(0xffb800), 0.9);
                mood.cheer(0.6);
            }
        }
        News::Wrong(side) => {
            c.push = (side, c.g.clock);
            sfx_with(&mut kit.commands, Sfx::Bad, 0.8, 1.0);
            fx::pop_text(kit, at(side) + Vec3::Y * 0.42, "¡La roja no! −2", 28.0, bad, 1.0);
            court.buzz(me, Haptic::Bad);
            rig.shake = rig.shake.max(0.08);
            mood.sigh();
        }
        News::Off(cue) if cue.red => fx::pop_text(kit, at(cue.side) + Vec3::Y * 0.42, "¡Bien visto!", 24.0, teal, 0.6),
        News::Off(cue) => {
            fx::pop_text(kit, at(cue.side) + Vec3::Y * 0.42, "Tarde", 24.0, bad, 0.6);
            sfx_with(&mut kit.commands, Sfx::Bad, 0.25, 1.1);
        }
    }
}

/// Por dónde pasa una pelota al llegar.
fn head_at(side: f32) -> Vec3 {
    SPOT + Vec3::new(side * 0.16, 1.52, -0.12)
}

/// Saco, pelotas y manoplas.
fn dress(c: &mut Class, kit: &mut Kit, bits: &mut Bits, dt: f32) {
    let now = c.g.clock;
    // Un péndulo que se va parando.
    c.pull += (c.swing * -34.0 - c.pull * 2.2) * dt;
    c.swing = (c.swing + c.pull * dt).clamp(Vec2::splat(-0.55), Vec2::splat(0.55));
    c.spent.retain(|s| now - s.2 < 0.8);
    let lit = c.g.cue.map(|q| (q.side, q.red));
    if lit != c.shown {
        c.shown = lit;
        for (e, b, _) in bits.iter() {
            if let Bit::Mitt(s) = *b {
                let m = paint(kit, lit.filter(|l| l.0 == s).map(|l| l.1));
                kit.commands.entity(e).insert(MeshMaterial3d(m));
            }
        }
    }
    let fly = |k: usize| -> Option<Vec3> {
        if let Some(b) = c.g.balls.get(k) {
            let t = ((now - b.born) / (b.due - b.born)).clamp(0.0, 1.0);
            return Some(MUZZLE.lerp(head_at(b.side), t) + Vec3::Y * 0.55 * 4.0 * t * (1.0 - t));
        }
        let (p, v, t) = *c.spent.get(k - c.g.balls.len())?;
        let t = now - t;
        Some(p + v * t - Vec3::Y * 4.0 * t * t)
    };
    for (_, b, mut t) in bits {
        match *b {
            Bit::Bag => {
                // El nuevo baja de golpe del arco y rebota.
                let k = ((c.g.hung - now) / 0.55).clamp(0.0, 1.0);
                t.translation = BAG + Vec3::Y * (HOOK + 2.6 * k * k);
                t.rotation = Quat::from_rotation_z(c.swing.x) * Quat::from_rotation_x(-c.swing.y);
                let worn = 1.0 - (c.g.sand / c.g.full).clamp(0.0, 1.0);
                t.scale = Vec3::new(1.0 + 0.05 * worn, 1.0 - 0.04 * worn, 1.0 + 0.05 * worn);
            }
            Bit::Foam(k) => match fly(k) {
                Some(p) => *t = Transform::from_translation(p).with_rotation(Quat::from_rotation_x(now * 9.0)),
                None => *t = hidden(),
            },
            Bit::Mitt(s) => {
                let push = if c.push.0 == s { (-(now - c.push.1) * 9.0).exp().min(1.0) } else { 0.0 };
                let on = lit.is_some_and(|l| l.0 == s);
                t.translation = at(s) - Vec3::Z * 0.16 * push;
                t.scale = Vec3::splat(if on { 1.16 + 0.05 * (now * 16.0).sin() } else { 1.0 });
            }
            Bit::Barrel => t.translation.z = MUZZLE.z - 0.35 - 0.2 * (-(now - c.kick) * 9.0).exp().min(1.0),
        }
    }
}

/// Flecha hacia el lado bueno, mientras llega la pelota.
fn warn(c: &Class, signs: &mut Query<(&Warning, &mut Transform), Without<Bit>>) {
    let ball = c.g.balls.first().filter(|_| c.g.drill == Drill::Dodging && c.end.is_none());
    for (w, mut t) in signs {
        t.scale = Vec3::splat(1e-3);
        if let (Some(b), Sign::Slip) = (ball, w.1) {
            // Al centro valen los dos lados: se enseña uno.
            let away = if b.side > 0.0 { -1.0 } else { 1.0 };
            let beat = 1.0 + 0.12 * (c.g.clock * 22.0).sin();
            t.translation = SPOT + Vec3::new(away * 0.72, 1.62, -0.35);
            t.rotation = crate::sports::fencing::scene::aimed(Vec2::X * away, 0.0);
            t.scale = Vec3::splat(0.22 * beat);
        }
    }
}

fn pad(c: &Class, court: &mut Court, me: usize) {
    if c.end.is_some() {
        court.watch(me, "¡Se acabó!", "Mira la tele.");
        return;
    }
    let g = &c.g;
    let (title, text, hint) = match g.drill {
        Drill::HeavyBag => ("¡Dale al saco!", "Pega sin parar.", format!("Saco {}", g.mark + 1)),
        Drill::Dodging => match g.balls.first().map(|b| b.side) {
            Some(s) if s < 0.0 => ("¡A la derecha!", "Inclínate a un lado.", format!("Vidas: {}", g.lives)),
            Some(s) if s > 0.0 => ("¡A la izquierda!", "Inclínate a un lado.", format!("Vidas: {}", g.lives)),
            Some(_) => ("¡A un lado!", "Inclínate a un lado.", format!("Vidas: {}", g.lives)),
            None => ("Atento", "Inclínate a un lado.", format!("Vidas: {}", g.lives)),
        },
        _ => match g.cue {
            Some(q) if q.red => ("¡Quieto!", "La roja no se toca.", "Verde, pega. Roja, quieto.".into()),
            Some(_) => ("¡Ahora!", "¡Golpea!", "Verde, pega. Roja, quieto.".into()),
            None => ("Atento", "Espera a que se encienda.", "Verde, pega. Roja, quieto.".into()),
        },
    };
    let sand = if g.drill == Drill::HeavyBag { (g.sand / g.full).clamp(0.0, 1.0) } else { 0.0 };
    let mut p = Pad::new(Gesture::Punch).hint(hint);
    if g.drill == Drill::HeavyBag {
        p = p.gauge(sand);
    }
    court.pad(me, title, text, true, p);
}

fn show(c: &Class, court: &mut Court) {
    let g = &c.g;
    let hud = &mut court.hud;
    (hud.clock, hud.subtitle) = match g.time() {
        Some(t) => (format!("{}", t.ceil() as u32), "segundos".into()),
        None => (format!("{} de {LIVES}", g.lives), if g.lives == 1 { "vida".into() } else { "vidas".into() }),
    };
    let row = if g.drill == Drill::HeavyBag { g.chain() } else { g.row };
    if row >= 3 {
        hud.pin("racha", 0, None, Corner::TopRight, Piece::Combo { n: row, text: if g.drill == Drill::Dodging { "seguidas" } else { "seguidos" }.into() });
    } else {
        hud.drop("racha");
    }
    hud.hint = if g.drill == Drill::HeavyBag && c.end.is_none() { format!("Saco {}: queda un {:.0} %", g.mark + 1, (g.sand / g.full * 10.0).ceil().max(0.0) * 10.0) } else { String::new() };
}
