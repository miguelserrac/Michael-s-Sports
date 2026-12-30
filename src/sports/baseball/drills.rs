//! Los tres retos de béisbol en pantalla: lleva `cage` al diamante de siempre.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::cage::{Cage, GAP, LANES, PANE, Result, flight, pane};
use super::field::HOMES;
use super::flight::{HAND, Hit, Path, ZONE};
use super::game::{LEAD, STANCE, facing};
use super::scene::{self, Prop};
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::anim::{joy, woe};
use crate::avatar::{Action, Anim, AvatarAnim, Target};
use crate::catalog::Sport;
use crate::gear::{self, LEFT, Look, Piece as Gear, RIGHT};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Swing};
use crate::network::{Haptic, Pad};
use crate::play::crowd::{Gaze, Mood};
use crate::play::hud::{Corner, Piece};
use crate::play::{Actor, Court, fx};
use crate::progress::Progress;
use crate::state::*;
use crate::textures::Tex;
use crate::training::Drill;
use crate::ui::scenery::CameraRig;

/// Segundos que tarda quien lanza en armar el brazo, y persona o CPU en soltarla.
const ARM: f32 = 0.62;
/// Para lanzar: cuándo se avisa y cuándo se lanza sola.
const WARN: f32 = 5.0;
const LIMIT: f32 = 8.0;
/// Lo que mide de lejos la franja del campo.
const NEAR: f32 = 9.0;
const FAR: f32 = 56.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Ready,
    Windup(f32),
    Flight,
    /// La bola bateada, o el rebote en las ventanas.
    Live,
    Look(f32),
    End,
}

/// El bate en marcha: cuándo pasa por el plato y lo que ha cogido.
#[derive(Clone, Copy, Debug)]
struct Cut {
    at: f32,
    late: f32,
    hit: Option<Hit>,
    shown: bool,
}

#[derive(Resource)]
pub struct Batting {
    c: Cage,
    step: Step,
    t: f32,
    air: f32,
    cut: Option<Cut>,
    path: Option<Path>,
    result: Result,
    ball: Vec3,
    focus: Vec3,
    /// Hueco que se ve pintado: cuál y con qué anchura.
    shown: Option<(usize, u32)>,
    warned: bool,
}

/// Lo que solo está en los retos.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Bit {
    Pane(usize),
    Lane,
}

/// Quien lanza en los retos de bate.
#[derive(Component)]
pub struct Feeder;

#[allow(clippy::too_many_arguments)]
pub fn setup(mut kit: Kit, session: Res<Session>, game: Res<crate::play::Match>, lobby: Res<Lobby>, progress: Res<Progress>, mut rig: ResMut<CameraRig>, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>) {
    let Some(d) = game.drill else { return };
    let me = game.relay.now();
    let throwing = d == Drill::PitchControl;
    let root = fx::scene_root(&mut kit);
    let mut kids = vec![];
    scene::people(&mut kit, &mut kids);
    scene::pieces(&mut kit, &mut kids);
    scene::lights(&mut kit, lobby.daytime, &mut kids);
    let mut row = 0;
    for i in 0..session.len() {
        let at = match (i == me, throwing) {
            (true, false) => STANCE,
            (true, true) => HOMES[0],
            _ => {
                row += 1;
                // Quien espera mira desde un lado, sin tapar.
                Vec3::new(if row % 2 == 0 { -1.0 } else { 1.0 } * (4.2 + 0.3 * row as f32), 0.0, -3.4 - 0.9 * row as f32)
            }
        };
        let to = if i != me { Vec3::new(-at.x, 0.0, -1.0) } else if throwing { Vec3::Z } else { Vec3::X };
        let anim = if i != me { [Anim::Watch, Anim::Hips, Anim::ArmsCrossed][i % 3] } else if throwing { Anim::PitchReady } else { Anim::BatReady };
        let e = fx::player(&mut kit, &session, i, Transform::from_translation(at).with_rotation(facing(to)), anim);
        if i == me {
            let look = Look::of(PLAYER_COLORS[i], progress.skill(&session.players[i].spec.id, Sport::Baseball));
            if throwing {
                gear::hold(&mut kit, e, LEFT, Gear::Mitt, Look::plain(hex(0xb9743f)));
            } else {
                gear::hold(&mut kit, e, RIGHT, Gear::Bat, look);
                gear::wear(&mut kit, e, Gear::BattingHelmet, Look::plain(PLAYER_COLORS[i]));
            }
        }
        scene::ring(&mut kit, e, i);
        if i != me {
            fx::name_over(&mut kit, e, i, &session, 2.05);
        }
        kids.push(e);
    }
    if throwing {
        windows(&mut kit, &mut kids);
    } else {
        let e = kit.avatar_playing(&scene::mate(1, 0), Transform::from_translation(HOMES[0]), Anim::PitchReady, 0.0);
        gear::hold(&mut kit, e, LEFT, Gear::Mitt, Look::plain(hex(0xb9743f)));
        kit.commands.entity(e).insert(Feeder);
        kids.push(e);
    }
    if d == Drill::BatContact {
        let m = kit.material("hueco encendido", Color::srgba(1.0, 0.82, 0.16, 0.46), |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, depth_bias: 50.0, ..default() });
        let mesh = strip(&mut kit, 0.23);
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_xyz(0.0, 0.06, 0.0), Bit::Lane, NotShadowCaster)).id());
    }
    kit.adopt(root, &kids);
    let (eye, to, fov) = seat(throwing);
    rig.fly(vec![(Vec3::new(-24.0, 8.0, -40.0), Vec3::new(0.0, 1.6, -8.0), 0.80), (Vec3::new(-9.0, 3.6, -9.0), Vec3::new(0.0, 1.2, -3.0), 0.72), (eye, to, fov)], 5.0);
    (gaze.0, mood.0) = (Some(Vec3::new(0.0, 1.0, -6.0)), 0.0);
    let c = Cage::new(d, rand::random());
    kit.commands.insert_resource(Batting { c, step: Step::Ready, t: 0.0, air: 0.0, cut: None, path: None, result: default(), ball: Vec3::NEG_Y * 50.0, focus: Vec3::new(0.0, 1.0, -8.0), shown: None, warned: false });
}

/// Detrás del plato, o detrás de quien lanza.
fn seat(throwing: bool) -> (Vec3, Vec3, f32) {
    if throwing { (Vec3::new(1.55, 2.75, -17.6), Vec3::new(-0.05, 1.05, 0.0), 0.33) } else { (Vec3::new(-0.42, 2.75, 6.1), Vec3::new(0.05, 0.75, -6.0), 0.60) }
}

/// Franja del campo de media anchura `half`, apuntando al centro.
fn strip(kit: &mut Kit, half: f32) -> Handle<Mesh> {
    kit.cached_kind("hueco del campo", (half * 1000.0) as usize, || {
        let mut g = Geo::new();
        let at = move |a: f32, r: f32| Vec3::new(a.sin() * r, 0.0, -a.cos() * r);
        g.tex(Tex::Plain).surface(24, 10, false, |u, v| at((u * 2.0 - 1.0) * half, NEAR + (FAR - NEAR) * v), |_, _| Color::WHITE);
        g
    })
}

/// El panel de nueve ventanas, sobre el plato y de cara a quien lanza.
fn windows(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let frame = kit.cached("panel de ventanas", || {
        let (mut g, w) = (Geo::new(), GAP * 1.5);
        let (cream, coral) = (hex(0xfff3dc), hex(0xff7468));
        g.tex(Tex::Wood);
        for k in 0..4 {
            let s = k as f32 - 1.5;
            let c = if k == 0 || k == 3 { coral } else { cream };
            let r = if k == 0 || k == 3 { 0.035 } else { 0.014 };
            g.capsule(ZONE.extend(0.0) + Vec3::new(s * GAP.x, -w.y, 0.0), ZONE.extend(0.0) + Vec3::new(s * GAP.x, w.y, 0.0), r, r, c);
            g.capsule(ZONE.extend(0.0) + Vec3::new(-w.x, s * GAP.y, 0.0), ZONE.extend(0.0) + Vec3::new(w.x, s * GAP.y, 0.0), r, r, c);
        }
        // Patas y un tejadillo con su sol.
        for x in [-w.x, w.x] {
            g.capsule(Vec3::new(x, 0.02, 0.0), Vec3::new(x, ZONE.y - w.y, 0.0), 0.04, 0.035, hex(0xb98052));
            g.capsule(Vec3::new(x, 0.03, 0.55), Vec3::new(x, ZONE.y - w.y * 0.4, 0.0), 0.03, 0.03, hex(0xb98052));
        }
        g.tex(Tex::Plain).rounded_box(Vec3::new(0.0, ZONE.y + w.y + 0.10, 0.0), Vec3::new(w.x + 0.12, 0.05, 0.12), 0.03, coral);
        g.ball(Vec3::new(0.0, ZONE.y + w.y + 0.24, 0.0), 0.10, hex(0xffd23f));
        g
    });
    let toy = kit.mats.toy.clone();
    kids.push(kit.commands.spawn((Mesh3d(frame), MeshMaterial3d(toy), Transform::default())).id());
    let glass = kit.cached("ventana", || {
        let mut g = Geo::new();
        g.tex(Tex::Plain).rounded_box(Vec3::ZERO, Vec3::new(PANE.x, PANE.y, 0.014), 0.012, Color::WHITE);
        g
    });
    let m = tint(kit, false);
    for k in 0..9 {
        kids.push(kit.commands.spawn((Mesh3d(glass.clone()), MeshMaterial3d(m.clone()), Transform::from_translation(pane(k).extend(0.0)), Bit::Pane(k))).id());
    }
}

/// Ventana encendida o apagada.
fn tint(kit: &mut Kit, lit: bool) -> Handle<StandardMaterial> {
    let (name, c, glow) = if lit { ("ventana encendida", hex(0xffc21a), 1.0) } else { ("ventana apagada", hex(0x8fd6ea), 0.08) };
    kit.material(name, c, |c| StandardMaterial { base_color: c, emissive: c.to_linear() * glow, perceptual_roughness: 0.75, ..default() })
}

type People<'w, 's> = Query<'w, 's, (&'static Actor, &'static mut Transform, &'static mut AvatarAnim), (Without<Bit>, Without<Prop>, Without<Feeder>)>;
type Feeders<'w, 's> = Query<'w, 's, &'static mut AvatarAnim, (With<Feeder>, Without<Actor>)>;
type Bits<'w, 's> = Query<'w, 's, (Entity, &'static Bit, &'static mut Transform), Without<Prop>>;

impl Batting {
    fn go(&mut self, s: Step) {
        (self.step, self.t) = (s, 0.0);
    }

    fn throwing(&self) -> bool {
        self.c.drill == Drill::PitchControl
    }
}

#[allow(clippy::too_many_arguments)]
pub fn play(mut kit: Kit, mut court: Court, mut batting: ResMut<Batting>, mut rig: ResMut<CameraRig>, mut people: People, mut feeder: Feeders, mut bits: Bits, mut props: Query<(&Prop, &mut Transform), Without<Bit>>, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>, mut loops: ResMut<Loops>) {
    let p = &mut *batting;
    let (me, dt) = (court.runner(), court.dt());
    court.tally(&mut kit, p.c.mark as f32);
    p.t += dt;
    for (_, act) in court.moves().into_iter().filter(|m| m.0 == me) {
        match (act, p.step) {
            (Act::Throw(g), Step::Ready) if p.throwing() && p.t > 0.3 => pitch(p, &mut people, me, g, 0.42),
            (Act::Swing(g), Step::Flight) if !p.throwing() && p.cut.is_none() => {
                let late = p.air - g.ago - (p.c.pitch.time - LEAD);
                swing(p, g, late);
            }
            (Act::Swing(_), Step::Windup(_)) if !p.throwing() => fx::pop_text(&mut kit, STANCE + Vec3::Y * 2.35, "Espera la bola", 26.0, hex(0x3f6f8a), 0.8),
            _ => {}
        }
    }
    match p.step {
        Step::Ready if p.throwing() => {
            let robot = court.bot(me);
            if robot && p.t > 1.0 {
                let (g, _) = p.c.robot(court.prowess(me));
                pitch(p, &mut people, me, g, ARM);
            } else if p.t > LIMIT {
                pitch(p, &mut people, me, Swing::new(0.7), ARM);
            } else if p.t > WARN && !p.warned {
                p.warned = true;
                court.buzz(me, Haptic::Turn);
                sfx(&mut kit.commands, Sfx::Tick);
            }
        }
        Step::Ready if p.t > 0.75 => {
            p.go(Step::Windup(ARM));
            if let Ok(mut a) = feeder.single_mut() {
                a.strike(Action::Pitch, ARM).meet(HAND);
            }
        }
        Step::Ready => {}
        Step::Windup(wait) if p.t >= wait => {
            p.air = p.t - wait;
            p.go(Step::Flight);
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.45, 1.1);
        }
        Step::Windup(_) => {}
        Step::Flight => {
            p.air += dt;
            fly_in(p, &mut kit, &mut court, &mut rig, &mut people, &mut bits, &mut mood, me);
        }
        Step::Live => live(p, &mut kit, &mut court, &mut people, &mut mood, me, dt),
        Step::Look(wait) if p.t >= wait => {
            p.c.next();
            (p.cut, p.path, p.warned) = (None, None, false);
            if p.c.over() {
                farewell(p, &mut kit, &mut people, &mut mood, me);
            } else {
                p.go(Step::Ready);
                court.buzz(me, Haptic::Turn);
                for (_, _, mut a) in &mut people {
                    a.relax();
                }
            }
        }
        Step::Look(_) => {}
        Step::End if p.t > 2.0 => court.complete(p.c.mark as f32, detail(p.c.drill, p.c.mark)),
        Step::End => {}
    }
    pose(p, &mut people, me);
    dress(p, &mut kit, &mut bits, &mut props, court.t());
    film(p, &mut rig, dt);
    pad(p, &mut court, me);
    show(p, &mut court);
    gaze.0 = Some(p.focus);
    loops.hum(Loop::Murmur, 0, 0.35 + (p.c.row as f32 * 0.04).min(0.25) + mood.0.max(0.0) * 0.5, 1.0 + mood.0 * 0.1);
}

fn detail(d: Drill, n: u32) -> String {
    let (one, many) = match d {
        Drill::HomeRuns => ("jonrón", "jonrones"),
        _ => ("punto", "puntos"),
    };
    format!("{n} {}", if n == 1 { one } else { many })
}

fn pitch(p: &mut Batting, people: &mut People, me: usize, g: Swing, secs: f32) {
    p.c.throw(&g);
    p.go(Step::Windup(secs));
    people.iter_mut().filter(|x| x.0.0 == me).for_each(|mut x| { x.2.strike(Action::Pitch, secs).meet(HAND); });
}

/// Apunta el golpe de bate, como en el partido.
fn swing(p: &mut Batting, g: Swing, late: f32) {
    let at = (p.c.pitch.time + late.clamp(-0.05, 0.06)).max(p.air + 0.05);
    let at = if late < -0.2 { (p.air + LEAD).min(at) } else { at };
    let hit = p.c.bat(&g, late);
    p.cut = Some(Cut { at, late, hit, shown: false });
}

#[allow(clippy::too_many_arguments)]
fn fly_in(p: &mut Batting, kit: &mut Kit, court: &mut Court, rig: &mut CameraRig, people: &mut People, bits: &mut Bits, mood: &mut Mood, me: usize) {
    let time = p.c.pitch.time;
    if p.throwing() {
        if p.air >= time {
            let lit = p.c.lit;
            p.result = p.c.smash();
            shatter(p, lit, kit, court, rig, people, mood, me);
            // Con el panel entero otra vez, las ventanas vuelven a su sitio de un salto.
            if p.result.cleared {
                bits.iter_mut().for_each(|mut b| b.2.scale = Vec3::splat(1e-3));
            }
        }
        return;
    }
    if court.bot(me) && p.cut.is_none() && p.air > time * 0.4 {
        let (g, late) = p.c.robot(court.prowess(me));
        swing(p, g, late);
    }
    if let Some(c) = &mut p.cut {
        let left = c.at - p.air;
        if !c.shown && left < 0.24 {
            c.shown = true;
            let to = p.c.pitch.at(c.at);
            people.iter_mut().filter(|x| x.0.0 == me).for_each(|mut x| { x.2.strike(Action::BatSwing, left.max(0.03)).meet(to); });
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.6, 0.9);
        }
    }
    if let Some((c, h)) = p.cut.and_then(|c| Some((c, c.hit?))) {
        if p.air >= c.at {
            let q = h.quality;
            sfx_with(&mut kit.commands, Sfx::Bat, 0.5 + 0.5 * q, 0.86 + 0.2 * q);
            let from = p.c.pitch.at(c.at);
            fx::sparks(kit, from, h.v.normalize_or(Vec3::NEG_Z), hex(0xffe08a), 0.3 + 0.7 * q);
            if q > 0.8 {
                fx::perfect(kit, from, Vec3::Z, hex(0xffd15c));
            }
            court.buzz(me, if q > 0.6 { Haptic::Good } else { Haptic::Hit });
            rig.shake = rig.shake.max(0.05 + 0.16 * q);
            p.path = Some(flight(h, from));
            p.go(Step::Live);
        }
        return;
    }
    if p.air < time + 0.12 {
        return;
    }
    p.result = p.c.judge(None);
    let why = match p.cut {
        Some(c) if c.late < -0.02 => "¡Pronto!",
        Some(c) if c.late > 0.02 => "¡Tarde!",
        Some(_) => "¡Se escapó!",
        None => "¡Batea!",
    };
    sfx_with(&mut kit.commands, Sfx::Glove, 0.8, 1.0);
    fx::shout(&mut kit.commands, why, hex(0x8794a8), 0.8);
    court.buzz(me, Haptic::Bad);
    mood.sigh();
    p.go(Step::Look(0.8));
}

/// La bola llega al panel de ventanas.
#[allow(clippy::too_many_arguments)]
fn shatter(p: &mut Batting, lit: usize, kit: &mut Kit, court: &mut Court, rig: &mut CameraRig, people: &mut People, mood: &mut Mood, me: usize) {
    let r = p.result;
    if let Some(k) = r.pane {
        let at = pane(k).extend(0.0);
        let c = if r.lit { hex(0xffc21a) } else { hex(0x8fd6ea) };
        fx::burst(kit, at, c, 18, 0.05, 3.2);
        fx::burst(kit, at, Color::WHITE, 8, 0.035, 2.2);
        fx::ring(kit, at - Vec3::Z * 0.06, Vec3::NEG_Z, c, 0.45);
        sfx_with(&mut kit.commands, Sfx::Pop, 0.9, 1.1);
        sfx_with(&mut kit.commands, Sfx::Good, if r.lit { 0.8 } else { 0.4 }, 1.0 + 0.05 * p.c.row.min(10) as f32);
        rig.shake = rig.shake.max(0.03);
        court.buzz(me, Haptic::Good);
        let text = if r.cleared { "¡Panel completo!" } else if r.lit { "¡La encendida! +2" } else { "¡Ventana! +1" };
        fx::shout(&mut kit.commands, text, if r.lit || r.cleared { hex(0xffb800) } else { hex(0x2fb5b0) }, 0.9);
        mood.cheer(if r.cleared { 0.9 } else if r.lit { 0.4 } else { 0.2 });
        if r.cleared {
            fx::hooray(kit, Vec3::new(0.0, 2.2, 0.0));
        }
    } else {
        sfx_with(&mut kit.commands, Sfx::Bonk, 0.6, 1.1);
        court.buzz(me, Haptic::Bad);
        mood.sigh();
        // Quien lanza mira hacia +Z: su izquierda es la derecha del plato.
        let off = p.c.pitch.target - pane(lit);
        let text = if off.x.abs() > off.y.abs() { if off.x > 0.0 { "Se va a la izquierda" } else { "Se va a la derecha" } } else if off.y > 0.0 { "Demasiado alta" } else { "Demasiado baja" };
        fx::shout(&mut kit.commands, text, hex(0x8794a8), 0.9);
    }
    people.iter_mut().filter(|x| x.0.0 != me && r.pane.is_some()).for_each(|mut x| x.2.play(Anim::Clap));
    p.go(Step::Look(1.0));
}

/// La bola bateada, hasta que cae o se va.
fn live(p: &mut Batting, kit: &mut Kit, court: &mut Court, people: &mut People, mood: &mut Mood, me: usize, dt: f32) {
    let Some(path) = p.path.clone() else { return p.go(Step::Look(0.3)) };
    let down = path.gone.unwrap_or(path.bounce.max(0.0));
    if p.t < down || p.t - dt >= down {
        if p.t > down + 0.45 {
            p.go(Step::Look(0.55));
        }
        return;
    }
    let drill = p.c.drill;
    let golden = p.c.golden();
    let r = p.c.judge(Some(&path));
    p.result = r;
    let at = path.at(down);
    let (gold, teal, grey) = (hex(0xffb800), hex(0x2fb5b0), hex(0x8794a8));
    let (text, c) = match drill {
        Drill::HomeRuns if r.homer && golden => ("¡Jonrón de oro! +2".to_string(), gold),
        Drill::HomeRuns if r.homer => (if p.c.row > 2 { format!("¡{} jonrones seguidos!", p.c.row) } else { "¡Jonrón!".into() }, gold),
        _ if !r.fair => ("Fuera de las líneas".into(), grey),
        Drill::HomeRuns => (format!("{:.0} metros", r.carry), grey),
        _ if r.lit => (format!("¡Al hueco! +{}", r.points), if p.c.row > 2 { gold } else { teal }),
        _ if r.points > 0 => (format!("¡Por poco! +{}", r.points), teal),
        _ => ("Ahí no era".into(), grey),
    };
    fx::shout(&mut kit.commands, &text, c, 1.1);
    let good = r.points > 0;
    if good {
        sfx_with(&mut kit.commands, Sfx::Good, 0.8, 1.0 + 0.05 * p.c.row.min(10) as f32);
        fx::burst(kit, at, c, 16, 0.22, 6.0);
        mood.cheer(if r.homer { 0.9 } else { 0.35 });
    } else {
        mood.sigh();
    }
    if r.homer {
        sfx(&mut kit.commands, Sfx::Cheer);
        fx::firework(kit, at + Vec3::new(0.0, 7.0, -6.0), PLAYER_COLORS[me], 1.8);
    } else {
        sfx_with(&mut kit.commands, Sfx::Bounce, 0.35, 0.8);
        fx::dust(kit, at, hex(0x9ccf7a), 0.8);
    }
    court.buzz(me, if good { Haptic::Good } else { Haptic::Bad });
    for (a, _, mut x) in people.iter_mut() {
        if a.0 == me {
            x.relax();
            x.play(if r.homer || r.lit { joy(p.c.ball) } else if good { Anim::Clap } else { woe(p.c.ball) });
        } else if good {
            x.play(Anim::Clap);
        }
    }
}

fn farewell(p: &mut Batting, kit: &mut Kit, people: &mut People, mood: &mut Mood, me: usize) {
    let medal = p.c.drill.medal(p.c.mark as f32) > 0;
    for (a, mut t, mut x) in people.iter_mut() {
        x.relax();
        x.look = None;
        x.play(if a.0 != me { Anim::Clap } else if medal { joy(p.c.mark as usize) } else { Anim::Wave });
        if a.0 == me {
            t.rotation = facing(if p.throwing() { Vec3::new(0.4, 0.0, 1.0) } else { Vec3::new(0.5, 0.0, -1.0) });
            if medal {
                fx::hooray(kit, t.translation + Vec3::Y * 2.4);
            }
        }
    }
    mood.cheer(if medal { 1.0 } else { 0.4 });
    sfx(&mut kit.commands, Sfx::Cheer);
    p.go(Step::End);
}

/// Espera, carga del brazo y mirada.
fn pose(p: &Batting, people: &mut People, me: usize) {
    let to = if p.ball.y > -5.0 { p.ball } else if p.throwing() { ZONE.extend(0.0) } else { HAND };
    for (a, _, mut x) in people.iter_mut() {
        if p.step == Step::End {
            continue;
        }
        x.look = Some(Target::World(to));
        if a.0 != me || matches!(p.step, Step::Live | Step::Look(_)) {
            continue;
        }
        if p.throwing() {
            if !x.busy() { x.play(Anim::PitchReady) }
            continue;
        }
        x.play(Anim::BatReady);
        let striking = x.acting().is_some_and(|q| q.0 == Action::BatSwing);
        match p.step {
            Step::Windup(w) if !striking || p.cut.is_none() => x.wind(Action::BatSwing, (p.t / w).clamp(0.0, 1.0)),
            Step::Flight if p.cut.is_none_or(|c| !c.shown) => x.wind(Action::BatSwing, 1.0),
            Step::Ready => x.unwind(),
            _ => {}
        }
    }
}

/// Bola, ayudas, ventanas y hueco.
fn dress(p: &mut Batting, kit: &mut Kit, bits: &mut Bits, props: &mut Query<(&Prop, &mut Transform), Without<Bit>>, t: f32) {
    p.ball = match (p.step, &p.path) {
        (Step::Flight, _) => p.c.pitch.at(p.air),
        (Step::Live, Some(x)) => x.at(p.t),
        (Step::Look(_), Some(x)) => x.at(x.gone.unwrap_or(x.bounce.max(0.0)) + 0.45 + p.t),
        _ => Vec3::NEG_Y * 50.0,
    };
    let left = p.c.pitch.time - p.air;
    let guide = !p.throwing() && p.step == Step::Flight && p.cut.is_none();
    let golden = p.c.golden();
    for (prop, mut tr) in props {
        match prop {
            Prop::Ball => {
                let far = if p.path.is_some() { (p.ball.xz().length() / 45.0).clamp(0.0, 1.0) } else { 0.12 };
                tr.translation = p.ball;
                tr.scale = Vec3::splat((2.5 + 4.2 * far) * if golden { 1.45 } else { 1.0 });
                tr.rotate_x(-0.35);
            }
            Prop::Shadow => {
                tr.translation = Vec3::new(p.ball.x, if p.ball.y < -5.0 { -50.0 } else { 0.045 }, p.ball.z);
                tr.scale = Vec3::splat(0.10 + 0.030 * p.ball.y.clamp(0.0, 14.0));
            }
            Prop::Zone => tr.scale = Vec3::splat(if !p.throwing() && matches!(p.step, Step::Ready | Step::Windup(_) | Step::Flight) { 1.0 } else { 1e-3 }),
            Prop::Print => tr.scale = Vec3::splat(1e-3),
            Prop::Goal | Prop::Ring => {
                tr.translation = p.c.pitch.target.extend(0.03);
                let near = left < 0.16;
                tr.scale = Vec3::splat(if !guide || left > 0.8 { 1e-3 } else if *prop == Prop::Goal { 0.085 * if near { 1.2 + 0.1 * (t * 26.0).sin() } else { 1.0 } } else { 0.085 + 0.55 * (left / 0.8).clamp(0.0, 1.0) });
            }
        }
    }
    let lane = (p.c.lane, (p.c.half() * 1000.0) as u32);
    let fresh = p.shown != Some(if p.throwing() { (p.c.lit, 0) } else { lane });
    for (e, b, mut tr) in bits.iter_mut() {
        match *b {
            Bit::Pane(k) => {
                let lit = k == p.c.lit;
                let up = p.c.panes[k];
                if fresh {
                    let m = tint(kit, lit);
                    kit.commands.entity(e).insert(MeshMaterial3d(m));
                }
                let want = if !up { 1e-3 } else if lit { 1.0 + 0.05 * (t * 7.0).sin() } else { 0.94 };
                // Al volver el panel, crecen; al romperse, desaparecen de golpe.
                tr.scale = Vec3::splat(if up { tr.scale.x + (want - tr.scale.x) * 0.2 } else { want });
            }
            Bit::Lane => {
                if fresh {
                    let mesh = strip(kit, p.c.half());
                    kit.commands.entity(e).insert(Mesh3d(mesh));
                }
                let on = !matches!(p.step, Step::End);
                tr.rotation = Quat::from_rotation_y(-LANES[p.c.lane]);
                tr.translation.y = if on { 0.06 } else { -5.0 };
                tr.scale = Vec3::new(1.0, 1.0, 1.0 + 0.015 * (t * 5.0).sin());
            }
        }
    }
    if fresh {
        p.shown = Some(if p.throwing() { (p.c.lit, 0) } else { lane });
    }
}

fn film(p: &mut Batting, rig: &mut CameraRig, dt: f32) {
    let flying = p.path.is_some() && matches!(p.step, Step::Live | Step::Look(_));
    let goal = if flying { p.ball } else { Vec3::new(0.0, 1.0, -8.0) };
    p.focus += (goal - p.focus) * (1.0 - (-9.0 * dt).exp());
    if p.step == Step::End {
        let at = if p.throwing() { HOMES[0] } else { STANCE };
        let side = if p.throwing() { Vec3::new(1.8, 1.9, 4.6) } else { Vec3::new(2.0, 1.9, -4.6) };
        if p.t < 2.0 * dt { rig.cut_to(at + side * 1.15, at + Vec3::Y * 1.1, 0.70) }
        rig.speed = 2.0;
        rig.aim(at + side, at + Vec3::Y * 1.1, 0.66);
    } else if flying {
        let far = p.focus.xz().length();
        rig.speed = 4.5;
        rig.aim(Vec3::new(p.focus.x * 0.32, 8.2 + p.focus.y * 0.12, 9.0 - far * 0.42), Vec3::new(p.focus.x, p.focus.y * 0.7 + 0.4, p.focus.z.min(-3.0)), 0.60);
    } else {
        let (eye, to, fov) = seat(p.throwing());
        if p.step == Step::Ready && p.t < 2.0 * dt && p.c.ball > 0 && !p.throwing() { rig.cut_to(eye, to, fov) }
        rig.speed = 3.0;
        rig.aim(eye, to, fov);
    }
}

fn pad(p: &Batting, court: &mut Court, me: usize) {
    if p.step == Step::End {
        return court.watch(me, "¡Se acabó!", "Mira la tele.");
    }
    if p.throwing() {
        let ready = p.step == Step::Ready;
        let hint = if ready && p.warned { "Lanza ya o se lanzará sola." } else { "El lado y la altura del gesto mandan la bola." };
        let pad = Pad::new(Gesture::Pitch).grip("Mantén y lanza").hint(hint);
        return court.pad(me, if ready { "¡Lanza!" } else { "Allá va" }, if ready { "A la ventana encendida." } else { "Mira la tele." }, ready, pad);
    }
    let hint = if p.c.drill == Drill::HomeRuns { "Con fuerza y hacia arriba." } else { "Pronto va a la izquierda; tarde, a la derecha." };
    let pad = Pad::new(Gesture::Bat).hint(hint);
    match p.step {
        Step::Flight => court.pad(me, "¡Ahora!", "¡Batea!", true, pad),
        Step::Ready | Step::Windup(_) => court.pad(me, "¡Al bate!", if p.c.drill == Drill::HomeRuns { "Espera la bola." } else { ["Al hueco de la izquierda.", "Al centro.", "Al hueco de la derecha."][p.c.lane] }, true, pad),
        _ => court.pad(me, "Al bate", "Mira la bola.", false, pad),
    }
}

fn show(p: &Batting, court: &mut Court) {
    let c = &p.c;
    let hud = &mut court.hud;
    (hud.clock, hud.subtitle) = (format!("Bola {}", (c.ball + 1).min(c.total())), format!("de {}", c.total()));
    if c.row >= 3 {
        hud.pin("racha", 0, None, Corner::TopRight, Piece::Combo { n: c.row, text: "seguidas".into() });
    } else {
        hud.drop("racha");
    }
    let busy = matches!(p.step, Step::Ready | Step::Windup(_) | Step::Flight);
    hud.hint = if c.golden() && busy { "¡Bola de oro! Vale doble".into() } else if p.throwing() && p.warned && p.step == Step::Ready { "¡Se acaba el tiempo!".into() } else { String::new() };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_points_at_its_gap() {
        for a in LANES {
            let d = Quat::from_rotation_y(-a) * Vec3::NEG_Z;
            assert!((super::super::flight::bearing(d * 30.0) - a).abs() < 1e-4);
        }
        assert!(facing(Vec3::Z).angle_between(Quat::IDENTITY) < 1e-3);
    }
}
