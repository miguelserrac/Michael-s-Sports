//! Los tres retos de golf, con la física, los palos y el campo de siempre:
//!
//! - **Pulso firme**: diez putts, cada uno más largo y desde otro lado del hoyo.
//! - **Al green**: ocho golpes desde la calle; cuanto más cerca de la bandera, más puntos.
//! - **Islas flotantes**: desde una balsa en la bahía, a unas dianas que flotan. La que se acierta
//!   se hunde un poco y vale la mitad.

use std::f32::consts::TAU;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::ai;
use super::course::Field;
use super::craft::{Craft, Golf, Shot};
use super::physics::{Club, Event, Lie, Stroke, Trace, Tree, Turf, strike, turn};
use super::scene::{self, BALL, BIG, DOTS, Frame, Reading, Set, Tended, hidden, smooth};
use crate::audio::{Sfx, sfx, sfx_with};
use crate::avatar::anim::{joy, woe};
use crate::avatar::{Anim, AvatarAnim, Target};
use crate::catalog::Sport;
use crate::gear::{self, Look, Piece as Gear, RIGHT};
use crate::geo::*;
use crate::island;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Source, Swing};
use crate::network::{Haptic, Pad, PadKey};
use crate::play::crowd::{Gaze, Mood};
use crate::play::hud::{Corner, Gauge, Piece};
use crate::play::{Actor, Court, fx, gauss};
use crate::progress::Progress;
use crate::state::*;
use crate::textures::Tex;
use crate::training::Drill;
use crate::ui::scenery::CameraRig;

/// Metros de cada putt.
const PUTTS: [f32; 10] = [1.5, 2.0, 2.6, 3.2, 3.9, 4.6, 5.4, 6.2, 7.0, 8.0];
/// Metros de cada golpe al green.
const SHOTS: [f32; 8] = [24.0, 30.0, 37.0, 44.0, 34.0, 52.0, 60.0, 68.0];
/// Bolas en la bahía.
const BALLS: usize = 9;
/// Lo que se ayuda, igual para todo el mundo: aquí no hay nivel.
const AID: f32 = 0.5;
/// Segundos para tirar y cuándo se avisa.
const LIMIT: f32 = 14.0;
const WARN: f32 = 9.0;
/// Hoyo en el que se practica.
const HOLE: usize = 0;

/// Una isla flotante: dónde está, su radio y lo que vale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Islet {
    at: Vec3,
    r: f32,
    worth: u32,
}

/// La balsa de salida, en la isla, y su media anchura.
const RAFT: Vec3 = Vec3::new(-42.0, 1.0, 266.0);
const DECK: f32 = 3.4;
/// A ras de agua.
const AFLOAT: f32 = 0.42;
/// Metros hacia el volcán y a la derecha, radio y puntos: de la más fácil a la más difícil.
const ISLETS: [(f32, f32, f32, u32); 5] = [(34.0, -10.0, 7.0, 40), (46.0, 14.0, 6.6, 60), (60.0, -22.0, 6.4, 80), (72.0, 9.0, 6.0, 110), (90.0, -7.0, 5.8, 150)];

fn islets() -> Vec<Islet> {
    ISLETS.map(|(far, side, r, worth)| Islet { at: RAFT.with_y(AFLOAT) + Vec3::new(side, 0.0, -far), r, worth }).to_vec()
}

/// Donde se juega cada reto.
pub enum Place {
    Links(Box<Field>),
    Bay(Vec<Islet>),
}

impl Turf for Place {
    fn height(&self, p: Vec2) -> f32 {
        match self {
            Place::Links(f) => f.height(p),
            Place::Bay(_) if (p - RAFT.xz()).abs().max_element() < DECK => RAFT.y,
            Place::Bay(v) => if v.iter().any(|i| i.at.xz().distance(p) < i.r) { AFLOAT } else { 0.0 },
        }
    }

    fn normal(&self, p: Vec2) -> Vec3 {
        match self {
            Place::Links(f) => f.normal(p),
            Place::Bay(_) => Vec3::Y,
        }
    }

    fn lie(&self, p: Vec2) -> Lie {
        match self {
            Place::Links(f) => f.lie(p),
            Place::Bay(_) if (p - RAFT.xz()).abs().max_element() < DECK => Lie::Tee,
            Place::Bay(v) => if v.iter().any(|i| i.at.xz().distance(p) < i.r) { Lie::Rough } else { Lie::Water },
        }
    }

    fn cup(&self) -> Option<Vec3> {
        match self {
            Place::Links(f) => f.cup(),
            Place::Bay(_) => None,
        }
    }

    fn trees(&self) -> &[Tree] {
        match self {
            Place::Links(f) => f.trees(),
            Place::Bay(_) => &[],
        }
    }
}

/// El reto sin pantalla: desde dónde se tira, con qué, a dónde, y lo que vale cada golpe.
pub struct Range {
    drill: Drill,
    pub place: Place,
    pub ball: usize,
    pub mark: u32,
    pub row: u32,
    /// Isla a la que se apunta, y las veces que se ha acertado en cada una.
    pub aim: usize,
    hits: [u32; ISLETS.len()],
    pub from: Vec3,
    pub wind: Vec3,
    /// Giro de partida alrededor del hoyo.
    spin: f32,
}

/// Lo que ha dado de sí un golpe.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Result {
    pub points: u32,
    pub holed: bool,
    /// Metros hasta la bandera, o hasta el centro de la isla.
    pub off: f32,
    pub isle: Option<usize>,
    pub water: bool,
}

impl Range {
    pub fn new(drill: Drill, seed: f32) -> Self {
        let place = if drill == Drill::TargetGolf { Place::Bay(islets()) } else { Place::Links(Box::new(Field::new(HOLE))) };
        let mut r = Self { drill, place, ball: 0, mark: 0, row: 0, aim: 0, hits: default(), from: RAFT, wind: Vec3::ZERO, spin: seed * TAU };
        r.tee();
        r
    }

    pub fn total(&self) -> usize {
        match self.drill {
            Drill::Putting => PUTTS.len(),
            Drill::Approach => SHOTS.len(),
            _ => BALLS,
        }
    }

    pub fn over(&self) -> bool {
        self.ball >= self.total()
    }

    /// Pone la bola en su sitio para el golpe que toca.
    fn tee(&mut self) {
        let k = self.ball.min(self.total() - 1);
        match &self.place {
            Place::Links(f) if self.drill == Drill::Putting => {
                // Alrededor del hoyo, siempre dentro del green.
                let start = self.spin + k as f32 * 2.4;
                let at = |a: f32, far: f32| f.cup.xz() + Vec2::from_angle(a) * far;
                let inside = |a: &f32, far: f32| (0..8).all(|j| f.lie(at(*a, far) + Vec2::from_angle(j as f32 * TAU / 8.0) * 0.5) == Lie::Green);
                // Si en ese green no cabe un putt tan largo, el más largo que quepa.
                let (a, far) = (0..12).map(|i| PUTTS[k] * (1.0 - 0.06 * i as f32)).find_map(|far| (0..48).map(|j| start + j as f32 * TAU / 48.0).find(|a| inside(a, far)).map(|a| (a, far))).unwrap_or((start, 1.0));
                self.from = f.ground(at(a, far).extend(0.0).xzy());
            }
            Place::Links(f) => {
                let axis = &f.hole.fairway;
                let side = [0.0, 4.0, -4.5, 2.0, -3.0, 5.0, -2.0, 0.0][k % 8];
                self.from = f.ground(axis.at((axis.length() - SHOTS[k]).max(1.0)).beside(side));
            }
            Place::Bay(_) => {
                self.from = RAFT;
                // El viento entra a mitad del reto y va creciendo.
                let gust = (k as f32 - 2.0).max(0.0) * 0.55;
                self.wind = Vec3::new(if k.is_multiple_of(2) { gust } else { -gust }, 0.0, 0.0);
                self.aim = k % ISLETS.len();
            }
        }
    }

    /// Adónde se apunta.
    pub fn goal(&self) -> Vec3 {
        match &self.place {
            Place::Links(f) if self.drill == Drill::Putting => ai::target(f, self.from, Club::Putter),
            Place::Links(f) => f.cup,
            Place::Bay(v) => v[self.aim].at,
        }
    }

    pub fn club(&self) -> Club {
        let far = self.goal().xz().distance(self.from.xz());
        match self.drill {
            Drill::Putting => Club::Putter,
            _ if far < 38.0 => Club::Wedge,
            _ if far < 62.0 => Club::Iron,
            _ => Club::Wood,
        }
    }

    /// Lo que vale ahora mismo una isla.
    pub fn worth(&self, k: usize) -> u32 {
        ISLETS[k].3 / (1 + self.hits[k].min(1))
    }

    /// El golpe que deja la bola en el sitio.
    pub fn best(&self) -> Stroke {
        ai::solve(&self.place, self.from, self.club(), self.goal(), self.wind)
    }

    /// Un golpe y sus puntos.
    pub fn hit(&mut self, s: &Stroke) -> (Trace, Result) {
        let t = strike(&self.place, self.from, s, self.wind, true);
        let mut out = Result { holed: t.holed, water: t.lie == Lie::Water, ..default() };
        match &self.place {
            Place::Links(f) if self.drill == Drill::Putting => {
                out.off = f.left(t.end);
                out.points = u32::from(t.holed);
            }
            Place::Links(f) => {
                out.off = if t.holed { 0.0 } else { f.left(t.end) };
                out.points = if t.holed { 200 } else if out.water { 0 } else { nearness(out.off) };
            }
            Place::Bay(v) => {
                // Cuenta donde cae, como en una diana.
                let land = t.landing().xz();
                out.isle = v.iter().position(|i| i.at.xz().distance(land) < i.r);
                if let Some(k) = out.isle {
                    out.off = v[k].at.xz().distance(land);
                    out.points = ring(out.off / v[k].r, self.worth(k));
                    self.hits[k] += 1;
                    out.water = false;
                }
            }
        }
        self.mark += out.points;
        self.row = if out.points > 0 { self.row + 1 } else { 0 };
        (t, out)
    }

    pub fn next(&mut self) {
        self.ball += 1;
        if !self.over() {
            self.tee();
        }
    }
}

/// Puntos por quedarse a esos metros de la bandera.
fn nearness(d: f32) -> u32 {
    (100.0 - 7.0 * d).max(0.0).round() as u32
}

/// Lo que da una isla según lo centrado que cae: el corazón lo da todo.
fn ring(k: f32, worth: u32) -> u32 {
    (worth as f32 * if k < 0.30 { 1.0 } else if k < 0.65 { 0.75 } else { 0.5 }).round() as u32
}

// ---------------------------------------------------------------- En pantalla

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Aim,
    Strike(f32),
    Fly,
    Look(f32),
    End,
}

#[derive(Resource)]
pub struct Practice {
    r: Range,
    frame: Frame,
    set: Set,
    look: Look,
    held: Option<Club>,
    step: Step,
    t: f32,
    best: Stroke,
    base: Vec2,
    angle: f32,
    need: f32,
    preview: Trace,
    seen: (f32, f32),
    power: f32,
    ready: Option<Stroke>,
    plan: Option<Stroke>,
    trace: Trace,
    next: usize,
    result: Result,
    gripped: f32,
    practice: f32,
    warned: bool,
    /// Lo que se hunde cada isla al acertarle.
    dip: [f32; ISLETS.len()],
    eye: Vec3,
}

/// Una isla flotante y su letrero de puntos.
#[derive(Component)]
pub struct Float(usize);

/// Flecha que baila sobre la isla elegida.
#[derive(Component)]
pub struct Pointer;

pub fn setup(mut kit: Kit, session: Res<Session>, game: Res<crate::play::Match>, progress: Res<Progress>, mut rig: ResMut<CameraRig>) {
    let Some(d) = game.drill else { return };
    let me = game.relay.now();
    let r = Range::new(d, rand::random());
    let frame = Frame::of(Sport::Golf);
    let look = Look::of(PLAYER_COLORS[me], progress.skill(&session.players[me].spec.id, Sport::Golf));
    let root = fx::scene_root(&mut kit);
    let mut set = scene::props(&mut kit, &[look], Gear::GolfBall);
    let mut kids: Vec<Entity> = set.balls.iter().chain(&set.coins).chain(&set.dots).chain([&set.ring]).copied().collect();
    let t = gear::trail_like(&mut kit, set.balls[0], Vec3::ZERO, lighten(look.color, 0.3).with_alpha(0.72), 0.085, 0.6);
    kids.push(t);
    match &r.place {
        Place::Links(f) => {
            kids.extend(scene::stands(&mut kit, f.hole, &frame));
            if d == Drill::Putting {
                set.grid = scene::grid(&mut kit, f, &frame);
                kids.extend(set.grid.iter().copied());
                set.grid.iter().for_each(|e| { kit.commands.entity(*e).insert(Visibility::Inherited); });
            }
        }
        Place::Bay(v) => bay(&mut kit, v, &frame, &mut kids),
    }
    for i in 0..session.len() {
        let e = fx::player(&mut kit, &session, i, Transform::from_xyz(0.0, -900.0, 0.0), if i == me { Anim::GolfReady } else { [Anim::Idle, Anim::Hips, Anim::Watch][i % 3] });
        if i != me {
            fx::name_over(&mut kit, e, i, &session, 1.98);
        }
        kids.push(e);
    }
    kit.adopt(root, &kids);
    kit.commands.insert_resource(Tended { hole: HOLE, out: d == Drill::Putting });
    kit.commands.insert_resource(Reading(d == Drill::Putting));
    let best = r.best();
    let mut p = Practice {
        r, frame, set, look, held: None, step: Step::Aim, t: 0.0, best, base: best.dir, angle: 0.0, need: best.power, preview: default(), seen: (f32::MAX, 0.0), power: 0.0, ready: None, plan: None, trace: default(), next: 0,
        result: default(), gripped: -9.0, practice: 0.0, warned: false, dip: default(), eye: Vec3::ZERO,
    };
    p.read();
    let (eye, to, fov) = p.framing();
    rig.cut_to(eye + Vec3::Y * 2.2, to, fov + 0.08);
    rig.aim(eye, to, fov);
    kit.commands.insert_resource(p);
}

/// Balsa de salida e islas.
fn bay(kit: &mut Kit, v: &[Islet], f: &Frame, kids: &mut Vec<Entity>) {
    let raft = kit.cached("balsa de golf", || {
        let mut g = Geo::new();
        for k in 0..12 {
            let x = (k as f32 - 5.5) * DECK / 6.0;
            g.tex(Tex::Wood).rounded_box(Vec3::new(x, -0.07, 0.0), Vec3::new(DECK / 12.5, 0.07, DECK), 0.02, if k % 2 == 0 { hex(0xd2a070) } else { hex(0xc49263) });
        }
        g.tex(Tex::Plain).rounded_box(Vec3::new(0.0, 0.012, 0.0), Vec3::new(1.5, 0.016, 1.3), 0.015, hex(0x59b04c));
        for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            g.tex(Tex::Plain).tube(&[Vec3::new(x * (DECK - 0.5), -0.62, z * DECK), Vec3::new(x * (DECK - 0.5), -0.62, 0.0)], 0.52, hex(0xff7468));
            let post = Vec3::new(x * (DECK - 0.12), 0.0, z * (DECK - 0.12));
            g.tex(Tex::Wood).capsule(post, post + Vec3::Y * 0.85, 0.07, 0.06, hex(0xb98a5c));
            g.tex(Tex::Plain).ball(post + Vec3::Y * 0.92, 0.10, hex(0xffd23f));
        }
        g
    });
    let toy = kit.mats.toy.clone();
    kids.push(kit.commands.spawn((Mesh3d(raft), MeshMaterial3d(toy.clone()), f.place(Transform::from_translation(RAFT)))).id());
    for (k, i) in v.iter().enumerate() {
        let mesh = kit.cached_kind("isla flotante", k, || {
            let mut g = Geo::new();
            // Flotador, y encima una diana de césped y arena.
            g.tex(Tex::Plain).lathe(Vec3::ZERO, &[(i.r * 0.9, -0.7), (i.r + 0.35, -0.45), (i.r + 0.42, -0.1), (i.r + 0.2, 0.06), (i.r, 0.0)], 48, if k % 2 == 0 { hex(0xff7468) } else { hex(0x1fb5b0) });
            for (a, b, c) in [(1.0, 0.65, hex(0xf6e3b4)), (0.65, 0.30, hex(0x5fb84e)), (0.30, 0.0, hex(0xffc93a))] {
                g.tex(Tex::Plain).lathe(Vec3::Y * 0.01, &[(i.r * a, 0.0), (i.r * b, 0.02)], 48, c);
            }
            g
        });
        let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), f.place(Transform::from_translation(i.at)), Float(k))).id();
        let flag = gear::spawn(kit, Gear::Flag, Look::plain(scene::CLOTH[k]), Transform::from_scale(Vec3::splat(1.5)));
        kit.adopt(e, &[flag]);
        kids.push(e);
    }
    let arrow = kit.cached("señal de isla", || {
        let mut g = Geo::new();
        g.tex(Tex::Plain).lathe(Vec3::ZERO, &[(0.0, 0.0), (0.75, 1.3), (0.62, 1.45), (0.0, 1.45)], 28, hex(0xffc93a));
        g
    });
    let glow = kit.mats.glow.clone();
    kids.push(kit.commands.spawn((Mesh3d(arrow), MeshMaterial3d(glow), hidden(), Pointer, NotShadowCaster)).id());
}

impl Practice {
    fn go(&mut self, s: Step) {
        (self.step, self.t) = (s, 0.0);
    }

    fn putt(&self) -> bool {
        self.r.drill == Drill::Putting
    }

    fn dir(&self) -> Vec2 {
        turn(self.base, self.angle)
    }

    /// Prepara el golpe: la línea cuenta con parte de la caída y del viento.
    fn read(&mut self) {
        self.best = self.r.best();
        let straight = (self.r.goal() - self.r.from).xz().normalize_or(Vec2::NEG_Y);
        self.base = straight.lerp(self.best.dir, 0.55).normalize_or(straight);
        (self.angle, self.need, self.seen) = (0.0, self.best.power, (f32::MAX, 0.0));
    }

    fn refresh(&mut self, live: f32) {
        let angle = self.angle + live;
        if (angle - self.seen.0).abs() < 0.004 || self.seen.0 != f32::MAX && self.t - self.seen.1 < 0.09 {
            return;
        }
        self.seen = (angle, self.t);
        let (dir, club) = (turn(self.base, angle), self.r.club());
        let far = (self.r.goal() - self.r.from).xz().length();
        self.need = ai::power(&self.r.place, self.r.from, club, dir, far, self.r.wind);
        self.preview = strike(&self.r.place, self.r.from, &Stroke { club, dir, power: self.need, curve: 0.0 }, self.r.wind, true);
    }

    fn framing(&self) -> (Vec3, Vec3, f32) {
        let (p, d) = (self.r.from, self.dir());
        let (d, r) = (Vec3::new(d.x, 0.0, d.y), Vec3::new(-d.y, 0.0, d.x));
        let w = |p| self.frame.world(p);
        if self.putt() {
            let far = PUTTS[self.r.ball.min(PUTTS.len() - 1)];
            return (w(p - d * (3.4 + 0.08 * far) + r * 0.75 + Vec3::Y * (1.95 + 0.04 * far)), w(p + d * (0.9 + far * 0.55) + Vec3::Y * 0.35), 0.80);
        }
        let eye = p - d * 6.0 + r * 0.8 + Vec3::Y * 3.0;
        let floor = self.r.place.height(eye.xz()) + 0.9;
        (w(eye.with_y(eye.y.max(floor))), w(p + d * 12.0 - Vec3::Y * 0.7), 0.84)
    }

    /// Sitio de quien juega y de quienes miran.
    fn spot(&self, i: usize, me: usize, scale: f32) -> Transform {
        let (p, d) = (self.r.from, self.dir());
        let r = Vec2::new(-d.y, d.x);
        let t = if i == me { Golf.stance(self.r.club() as usize, p, d, scale) } else {
            let k = if i > me { i - 1 } else { i } as f32;
            let q = match self.r.place {
                Place::Bay(_) => RAFT.xz() + Vec2::new(2.7 - 0.12 * k, -1.6 + 0.75 * k),
                _ => p.xz() + r * (3.2 + 0.85 * (k % 3.0)) + d * (0.8 + 1.3 * (k / 3.0).floor()),
            };
            let to = p.xz() + d * 1.5 - q;
            Transform::from_xyz(q.x, 0.0, q.y).with_rotation(Quat::from_rotation_y(to.x.atan2(to.y)))
        };
        self.frame.place(Transform { translation: t.translation.with_y(self.r.place.height(t.translation.xz())), ..t })
    }
}

type People<'w, 's> = Query<'w, 's, (&'static Actor, &'static mut Transform, &'static mut AvatarAnim, Entity)>;
type Floats<'w, 's> = Query<'w, 's, (&'static Float, &'static mut Transform), Without<Actor>>;
type Props<'w, 's> = Query<'w, 's, (&'static mut Transform, Has<Pointer>), (Without<Actor>, Without<Float>)>;

#[allow(clippy::too_many_arguments)]
pub fn play(mut kit: Kit, mut court: Court, mut p: ResMut<Practice>, session: Res<Session>, time: Res<Time>, mut rig: ResMut<CameraRig>, mut people: People, mut floats: Floats, mut props: Props, pointer: Query<Entity, With<Pointer>>, mut mood: ResMut<Mood>, mut gaze: ResMut<Gaze>) {
    let p = &mut *p;
    let (me, dt) = (court.runner(), court.dt());
    let scale = session.players[me].spec.scale();
    // Los puntos salen cuando la bola llega, no al golpearla.
    let coming = if p.step == Step::Fly { p.result.points } else { 0 };
    court.tally(&mut kit, (p.r.mark - coming) as f32);
    p.t += dt;
    p.practice -= dt;
    let moves = court.moves();
    if p.held != Some(p.r.club()) {
        // Cambia de palo solo.
        if let Some(e) = people.iter().find(|x| x.0.0 == me).map(|x| x.3) {
            if p.held.is_some() {
                gear::drop_all(&mut kit.commands, e);
            }
            gear::hold(&mut kit, e, RIGHT, Golf.piece(p.r.club() as usize), p.look);
            p.held = Some(p.r.club());
        }
    }
    match p.step {
        Step::Aim => aim(p, &mut kit, &mut court, &mut people, &moves, me, dt),
        Step::Strike(wait) if p.t >= wait => launch(p, &mut kit, &mut court, &mut rig, me),
        Step::Strike(_) => {}
        Step::Fly => fly(p, &mut kit, &mut court, &mut rig, &mut people, &mut mood, me),
        Step::Look(wait) if p.t >= wait => {
            p.r.next();
            if p.r.over() {
                farewell(p, &mut kit, &mut rig, &mut people, &mut mood, me);
            } else {
                p.read();
                (p.plan, p.warned, p.power, p.gripped) = (None, false, 0.0, -9.0);
                p.go(Step::Aim);
                for (_, _, mut a, _) in &mut people {
                    a.relax();
                    a.look = None;
                }
                let (eye, to, fov) = p.framing();
                rig.cut_to(eye, to, fov);
                court.buzz(me, Haptic::Turn);
            }
        }
        Step::Look(_) => {}
        Step::End => {
            if p.t > 2.0 {
                court.complete(p.r.mark as f32, detail(p.r.drill, p.r.mark));
            }
        }
    }
    if matches!(p.step, Step::Aim | Step::Strike(_)) {
        let (eye, to, fov) = p.framing();
        rig.speed = 4.0;
        rig.aim(eye, to, fov);
        for (a, mut t, mut anim, _) in &mut people {
            let goal = p.spot(a.0, me, scale);
            *t = Transform { scale: t.scale, ..goal };
            if a.0 == me && !anim.busy() {
                anim.play(Golf.poses(p.r.club() as usize).0);
            }
        }
    } else {
        court.watch(me, if p.step == Step::End { "¡Se acabó!" } else { "Allá va" }, "Mira la tele.");
    }
    dress(p, &mut floats, &mut props, pointer.single().ok(), time.elapsed_secs_wrapped());
    p.eye = rig.eye;
    let ball = if p.step == Step::Fly { p.trace.at(p.t) } else { p.r.from };
    gaze.0 = Some(p.frame.world(ball));
    show(p, &mut court);
}

fn detail(d: Drill, n: u32) -> String {
    match d {
        Drill::Putting => format!("{n} {}", if n == 1 { "putt dentro" } else { "putts dentro" }),
        _ => format!("{n} puntos"),
    }
}

/// Lo que se equivoca quien lleva la CPU.
fn slip(s: Stroke, prowess: f32, r: [f32; 3]) -> Stroke {
    let k = (1.0 - prowess).max(0.0);
    let putt = s.club == Club::Putter;
    let (a, b) = if putt { (0.5 + 4.0 * k, 0.05 + 0.25 * k) } else { (0.8 + 7.0 * k, 0.03 + 0.18 * k) };
    Stroke { power: s.power * (1.0 + b * r[1]), curve: if putt { 0.0 } else { 0.4 * k * r[2] }, ..s.turned((a * r[0]).to_radians()) }
}

fn aim(p: &mut Practice, kit: &mut Kit, court: &mut Court, people: &mut People, moves: &[(usize, Act)], me: usize, dt: f32) {
    let mut fire: Option<(Stroke, f32)> = None;
    let mut live = 0.0;
    let (club, tool) = (p.r.club(), p.r.club() as usize);
    if court.bot(me) {
        let prowess = court.prowess(me);
        let best = p.best;
        let s = *p.plan.get_or_insert_with(|| slip(best, prowess, std::array::from_fn(|_| gauss(0.0, 1.0))));
        let want = p.base.perp_dot(s.dir).atan2(p.base.dot(s.dir));
        p.angle += (want - p.angle) * (1.0 - (-7.0 * dt).exp());
        p.power = s.power * smooth(0.35, 0.95, p.t);
        if p.t > 1.1 {
            p.angle = want;
            fire = Some((s, 0.24));
        }
    } else {
        let c = *court.control(me);
        if c.source == Source::Keys && !c.grip {
            p.angle += c.lean.x * dt * if p.putt() { 0.22 } else { 0.34 };
        }
        live = Golf.live(tool, &c);
        let busy = c.grip || c.draw > 0.1 && c.source != Source::Sensors;
        if c.grip {
            p.gripped = p.t;
        }
        p.power = c.draw;
        for act in moves.iter().filter(|m| m.0 == me).map(|m| m.1) {
            match act {
                Act::Key(k) => {
                    let way = if k == 0 { -1.0 } else { 1.0 };
                    if let Place::Bay(v) = &p.r.place {
                        // Los botones pasan de una isla a la de al lado.
                        let mut by: Vec<usize> = (0..v.len()).collect();
                        by.sort_by(|a, b| (v[*a].at.x).total_cmp(&v[*b].at.x));
                        let at = by.iter().position(|j| *j == p.r.aim).unwrap_or(0) as i32 + way as i32;
                        p.r.aim = by[at.rem_euclid(by.len() as i32) as usize];
                        p.read();
                        sfx_with(&mut kit.commands, Sfx::Move, 0.6, 1.1);
                        return;
                    }
                    p.angle += way * if p.putt() { 0.02 } else { 0.045 };
                    sfx_with(&mut kit.commands, Sfx::Tick, 0.4, 1.2);
                }
                Act::Swing(g) | Act::Throw(g) if fire.is_none() => {
                    if c.source == Source::Sensors && p.t - p.gripped > 0.45 {
                        // Sin el botón pulsado es un golpe de práctica.
                        p.practice = 2.6;
                        people.iter_mut().filter(|x| x.0.0 == me).for_each(|mut x| { x.2.strike(Golf.poses(tool).1, 0.15); });
                        sfx_with(&mut kit.commands, Sfx::Whoosh, 0.5, 1.1);
                        continue;
                    }
                    p.refresh(live);
                    fire = Some((shoot(club, p.dir(), g, c.source, p.need), if c.source == Source::Sensors { 0.07 } else { Golf.delay(tool) }));
                }
                _ => {}
            }
        }
        p.angle = p.angle.clamp(-0.9, 0.9);
        if fire.is_none() && (p.t > LIMIT && !busy || p.t > LIMIT + 5.0) {
            let g = Swing { power: p.need * 0.8, side: 0.0, lift: 0.0, spin: 0.0, ago: 0.0 };
            fire = Some((shoot(club, p.dir(), g, Source::Keys, p.need), 0.24));
        }
        if p.t > WARN && !p.warned && !busy {
            p.warned = true;
            court.buzz(me, Haptic::Turn);
            sfx(&mut kit.commands, Sfx::Tick);
        }
        let hint = if p.practice > 0.0 { "Era de práctica: mantén pulsado" } else if p.warned { "Se acaba el tiempo" } else { court.say(me, Golf.words(tool).hint, "") };
        let keys = if p.r.drill == Drill::TargetGolf { ["Isla anterior", "Isla siguiente"] } else { ["Izquierda", "Derecha"] };
        court.pad(me, "¡Te toca!", Golf.words(tool).text, true, Pad::new(Gesture::Golf).grip("Dar a la bola").keys(keys.map(PadKey::new).to_vec()).hint(hint));
    }
    p.refresh(live);
    let action = Golf.poses(tool).1;
    if p.practice <= 1.4 {
        for mut x in people.iter_mut().filter(|x| x.0.0 == me) {
            if let Some((_, wait)) = fire {
                x.2.strike(action, wait).meet(p.frame.world(p.r.from) + Vec3::Y * BALL);
            } else if p.power > 0.02 {
                x.2.wind(action, p.power);
            } else {
                x.2.unwind();
            }
        }
    }
    if let Some((s, wait)) = fire {
        p.power = s.power;
        p.ready = Some(s);
        p.go(Step::Strike(wait));
    }
}

/// Del gesto al golpe, con la misma ayuda para todos.
fn shoot(club: Club, dir: Vec2, g: Swing, source: Source, need: f32) -> Stroke {
    let Shot { dir, power, curve, .. } = Golf.shoot(club as usize, dir, g, source, need, AID);
    Stroke { club, dir, power, curve }
}

fn launch(p: &mut Practice, kit: &mut Kit, court: &mut Court, rig: &mut CameraRig, me: usize) {
    let Some(s) = p.ready.take() else { return p.go(Step::Look(0.0)) };
    let at = p.frame.world(p.r.from);
    Golf.sound(kit, s.club as usize, s.power);
    (p.trace, p.result) = p.r.hit(&s);
    p.next = 0;
    if !p.putt() {
        fx::burst(kit, at + Vec3::Y * 0.05, if p.r.drill == Drill::TargetGolf { Color::WHITE } else { hex(0x6fb845) }, 10, 0.05, 2.0);
        fx::sparks(kit, at + Vec3::Y * BALL, p.frame.way(Vec3::new(s.dir.x, 0.0, s.dir.y)), Color::WHITE, 0.25 + 0.4 * s.power.min(1.0));
        rig.shake += 0.03 * s.power;
    }
    court.buzz(me, Haptic::Hit);
    p.go(Step::Fly);
}

/// Hasta cuándo se sigue la bola: en la bahía, basta con ver dónde cae.
fn until(p: &Practice) -> f32 {
    if p.r.drill == Drill::TargetGolf { p.trace.air + 0.12 } else { p.trace.time() }
}

fn fly(p: &mut Practice, kit: &mut Kit, court: &mut Court, rig: &mut CameraRig, people: &mut People, mood: &mut Mood, me: usize) {
    let (t, total) = (p.t, until(p));
    let now = p.trace.at(t);
    while let Some(&(at, e)) = p.trace.events.get(p.next).filter(|e| e.0 <= t) {
        p.next += 1;
        happen(kit, p.frame.world(p.trace.at(at)), e, mood);
    }
    let from = p.r.from;
    let d = (p.trace.at(total) - from).with_y(0.0).normalize_or(Vec3::new(p.dir().x, 0.0, p.dir().y));
    let side = Vec3::new(-d.z, 0.0, d.x);
    if p.putt() {
        let (eye, look, fov) = p.framing();
        let k = smooth(0.1, 1.0, t / total.max(0.4));
        let near = p.r.goal() - d * 2.9 + side * 0.8 + Vec3::Y * 1.5;
        rig.speed = 3.2;
        rig.aim(eye.lerp(p.frame.world(near), k * 0.8), look.lerp(p.frame.world(now), 0.35 + 0.5 * k), fov - 0.08 * k);
    } else {
        for mut x in people.iter_mut().filter(|x| t > 0.45 && x.0.0 == me) {
            x.2.play(Anim::GolfWatch);
            x.2.look = Some(Target::World(p.frame.world(now)));
        }
        if t > 0.32 {
            let k = smooth(p.trace.air * 0.6, p.trace.air + 0.5, t);
            let lead = p.trace.at((t + 0.12).min(total));
            let mut eye = lead - d * (8.5 - 1.6 * k) + side * 1.2 + Vec3::Y * (1.9 + 1.6 * k);
            eye.y = eye.y.max(p.r.place.height(eye.xz()) + 1.6);
            rig.speed = 2.2 + 2.6 * smooth(0.3, 1.1, t);
            rig.aim(p.frame.world(eye), p.frame.world(lead + d * 1.8), 0.80 - 0.08 * k);
        }
    }
    if t >= total {
        settle(p, kit, court, people, mood, me);
    }
}

fn happen(kit: &mut Kit, at: Vec3, e: Event, mood: &mut Mood) {
    let c = &mut kit.commands;
    match e {
        Event::Bounce(Lie::Sand, _) => {
            sfx_with(c, Sfx::Sand, 0.8, 1.0);
            fx::dust(kit, at, hex(0xf3dfae), 1.4);
        }
        Event::Bounce(_, v) => sfx_with(c, Sfx::Bounce, 0.55 * (v / 12.0).clamp(0.05, 1.0), 0.8),
        Event::Leaves => sfx_with(c, Sfx::Sand, 0.6, 1.7),
        Event::Trunk => sfx(c, Sfx::Bonk),
        Event::Pole => {
            Golf.pole(kit, at);
            mood.cheer(0.4);
        }
        Event::Lip => sfx_with(c, Sfx::Gasp, 0.7, 1.0),
        Event::Splash => {
            sfx(c, Sfx::Splash);
            fx::splash(kit, at + Vec3::Y * 0.2);
            fx::ring(kit, at + Vec3::Y * 0.3, Vec3::Y, hex(0xd8fbff), 1.4);
        }
        Event::Cup | Event::Roll => {}
    }
}

/// La bola ha llegado: puntos y rótulo.
fn settle(p: &mut Practice, kit: &mut Kit, court: &mut Court, people: &mut People, mood: &mut Mood, me: usize) {
    let r = p.result;
    let (gold, teal, grey) = (hex(0xffb800), hex(0x2fb5b0), hex(0x8794a8));
    let at = p.frame.world(p.trace.at(until(p)));
    let (text, c) = match p.r.drill {
        Drill::Putting if r.holed => (if p.r.row > 2 { format!("¡{} seguidos!", p.r.row) } else { "¡Dentro!".into() }, if p.r.row > 2 { gold } else { teal }),
        Drill::Putting => (if r.off < 0.35 { "¡Uy, por poco!".into() } else { format!("Se queda a {} m", crate::play::decimal(r.off, 1)) }, grey),
        Drill::Approach if r.holed => (format!("¡Directa al hoyo! +{}", r.points), gold),
        Drill::Approach if r.water => ("¡Al agua!".into(), grey),
        Drill::Approach => (format!("A {} m: +{}", crate::play::decimal(r.off, 1), r.points), if r.points >= 80 { gold } else if r.points > 0 { teal } else { grey }),
        _ => match r.isle {
            Some(k) => (format!("{} +{}", if r.off < ISLETS[k].2 * 0.30 { "¡En el centro!" } else { "¡En la isla!" }, r.points), if r.off < ISLETS[k].2 * 0.30 { gold } else { teal }),
            None => ("¡Al agua!".into(), grey),
        },
    };
    let good = r.points > 0;
    // Junto al hoyo, el letrero grande taparía justo lo que se quiere ver.
    if p.putt() && !r.holed {
        fx::pop_text(kit, at + Vec3::Y * 0.42, &text, 44.0, c, 1.1);
    } else {
        fx::shout(&mut kit.commands, &text, c, 1.1);
    }
    if r.holed {
        Golf.sink(kit, at);
    } else if good {
        sfx_with(&mut kit.commands, Sfx::Good, 0.8, 1.0 + 0.05 * p.r.row.min(8) as f32);
    }
    if let Some(k) = r.isle {
        p.dip[k] = 1.0;
        fx::burst(kit, at + Vec3::Y * 0.2, hex(0xffc93a), 16, 0.12, 4.0);
        fx::ring(kit, at + Vec3::Y * 0.1, Vec3::Y, hex(0xffe04a), 2.0);
    }
    court.buzz(me, if good { Haptic::Good } else { Haptic::Bad });
    if good {
        mood.cheer(0.25 + if c == gold { 0.4 } else { 0.0 });
    }
    for mut x in people.iter_mut() {
        x.2.unwind();
        if x.0.0 == me && !(r.holed || c == gold) {
            if !good {
                x.2.play(woe(p.r.ball));
            }
            continue;
        }
        if good {
            x.2.play(if x.0.0 == me { joy(p.r.ball) } else { Anim::Clap });
        }
    }
    p.go(Step::Look(1.35));
}

fn farewell(p: &mut Practice, kit: &mut Kit, rig: &mut CameraRig, people: &mut People, mood: &mut Mood, me: usize) {
    let medal = p.r.drill.medal(p.r.mark as f32) > 0;
    for mut x in people.iter_mut() {
        x.2.relax();
        x.2.look = None;
        x.2.play(if x.0.0 != me { Anim::Clap } else if medal { joy(p.r.mark as usize) } else { Anim::Wave });
        if x.0.0 == me {
            let at = x.1.translation;
            let d = p.dir();
            let front = p.frame.way(Vec3::new(d.x, 0.0, d.y));
            // De cara a la cámara, que lo mira desde delante.
            x.1.rotation = Quat::from_rotation_y(front.x.atan2(front.z));
            rig.cut_to(at + front * 4.6 + Vec3::new(-front.z, 0.0, front.x) * 1.6 + Vec3::Y * 2.0, at + Vec3::Y * 1.1, 0.66);
            if medal {
                fx::hooray(kit, at + Vec3::Y * 2.4);
            }
        }
    }
    mood.cheer(if medal { 1.0 } else { 0.4 });
    sfx(&mut kit.commands, Sfx::Cheer);
    p.go(Step::End);
}

/// Bola, línea de tiro, aro e islas.
fn dress(p: &mut Practice, floats: &mut Floats, props: &mut Props, pointer: Option<Entity>, t: f32) {
    let mut set = |e: Entity, to: Transform| {
        if let Ok(mut q) = props.get_mut(e) {
            *q.0 = to;
        }
    };
    let flying = p.step == Step::Fly;
    let at = match p.step {
        Step::Fly => p.trace.at(p.t),
        Step::Look(_) => p.trace.at(until(p)),
        _ => p.r.from,
    };
    let gone = p.step == Step::End || matches!(p.step, Step::Look(_)) && (p.result.holed || p.result.water || p.r.drill == Drill::TargetGolf && p.result.isle.is_none());
    let big = (p.eye.distance(p.frame.world(at)) * 0.0085 / BALL).clamp(1.0, 5.0);
    set(p.set.balls[0], if gone { hidden() } else { Transform::from_translation(p.frame.world(at) + Vec3::Y * BALL * big).with_rotation(if flying { Quat::from_rotation_x(-p.t * 14.0) } else { Quat::IDENTITY }).with_scale(Vec3::splat(BIG * big)) });
    let line = p.step == Step::Aim && !p.preview.path.is_empty();
    let putt = p.putt();
    let span = if putt { p.preview.time() } else { p.preview.air.max(0.5) } * 0.7;
    for (k, e) in p.set.dots.iter().enumerate() {
        let s = (k as f32 + (t * 0.9).fract()) / DOTS as f32;
        let size = if putt { 0.034 } else { 0.09 + 0.24 * s } * smooth(0.0, 0.08, s) * smooth(1.0, 0.9, s);
        set(*e, if line { Transform::from_translation(p.frame.world(p.preview.at(s * span + 0.03)) + Vec3::Y * BALL).with_scale(Vec3::splat(size.max(1e-3))) } else { hidden() });
    }
    let end = p.preview.landing();
    set(p.set.ring, if line && !putt { Transform::from_translation(p.frame.world(end.with_y(p.r.place.height(end.xz()))) + Vec3::Y * 0.10).with_scale(Vec3::splat(1.5 + 0.12 * (t * 5.0).sin())) } else { hidden() });
    for (f, mut tr) in floats {
        let i = ISLETS[f.0];
        let spot = RAFT + Vec3::new(i.1, 0.0, -i.0);
        p.dip[f.0] = (p.dip[f.0] - 0.02).max(0.0);
        let y = AFLOAT + island::swell(spot.x, spot.z, t) - 0.35 * p.dip[f.0] * (p.dip[f.0] * 14.0).sin().abs();
        tr.translation = p.frame.world(spot.with_y(y));
    }
    if let (Some(e), Place::Bay(v)) = (pointer, &p.r.place) {
        let i = v[p.r.aim];
        set(e, if p.step == Step::Aim { Transform::from_translation(p.frame.world(i.at) + Vec3::Y * (6.2 + 0.5 * (t * 4.0).sin())).with_rotation(Quat::from_rotation_y(t * 1.5)).with_scale(Vec3::splat(1.3)) } else { hidden() });
    }
}

fn show(p: &Practice, court: &mut Court) {
    let r = &p.r;
    let far = r.goal().xz().distance(r.from.xz());
    let hud = &mut court.hud;
    (hud.clock, hud.subtitle) = (format!("Bola {}", (r.ball + 1).min(r.total())), format!("de {}", r.total()));
    let on = matches!(p.step, Step::Aim | Step::Strike(_));
    let text = match r.drill {
        Drill::Putting => format!("{} m", crate::play::decimal(far, 1)),
        _ => format!("{far:.0} m"),
    };
    if on {
        hud.pin("distancia", 0, None, Corner::TopRight, Piece::Fact(if r.drill == Drill::TargetGolf { format!("Vale {}", r.worth(r.aim)) } else { "Al hoyo".into() }, text));
    }
    if r.drill == Drill::TargetGolf && on && r.wind.length() > 0.1 {
        let d = p.dir();
        let (ahead, right) = (r.wind.xz().dot(d), -r.wind.xz().perp_dot(d));
        hud.pin("viento", 0, None, Corner::TopRight, Piece::Wind { angle: (right.atan2(ahead) * 12.0).round() / 12.0, speed: (r.wind.length() * 10.0).round() / 10.0 });
    } else {
        hud.drop("viento");
    }
    if r.row >= 3 {
        hud.pin("racha", 0, None, Corner::TopRight, Piece::Combo { n: r.row, text: "seguidas".into() });
    } else {
        hud.drop("racha");
    }
    if on || p.step == Step::Fly && p.t < 0.7 {
        let need = p.need.clamp(0.05, 1.0);
        let wide = 0.055;
        let good = (p.power - p.need).abs() < wide;
        let color = if p.power > 1.0 { hex(0xe5484d) } else if good { hex(0x2fbf62) } else { hex(0xff9d2e) };
        let sweet = Some(((need - wide).max(0.0), (need + wide).min(1.0)));
        hud.put("fuerza", 0, Rect::new(1172.0, 336.0, 1264.0, 616.0), Piece::Power(Gauge { label: "Fuerza".into(), value: (p.power * 60.0).round() / 60.0, color, sweet }));
    } else {
        hud.drop("fuerza");
    }
    court.hud.hint = if p.practice > 0.0 && on { "Golpe de práctica: mantén pulsado el botón para dar a la bola".into() } else if p.warned && on { "¡Se acaba el tiempo!".into() } else { String::new() };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sports::golf::ai::tests::rng;

    /// Alguien que juega: lo que falla de fuerza (en parte de lo que hacía falta) y de lado.
    #[derive(Clone, Copy)]
    struct Hand {
        power: f32,
        side: f32,
        spin: f32,
    }

    const KID: Hand = Hand { power: 0.24, side: 0.42, spin: 0.35 };
    const ADULT: Hand = Hand { power: 0.13, side: 0.20, spin: 0.18 };
    const EXPERT: Hand = Hand { power: 0.045, side: 0.07, spin: 0.05 };

    fn whole(d: Drill, h: Hand, seed: u64) -> f32 {
        let mut dice = rng(seed);
        let mut r = Range::new(d, 0.13 * (seed % 7) as f32);
        while !r.over() {
            let best = r.best();
            let straight = (r.goal() - r.from).xz().normalize_or(Vec2::NEG_Y);
            let base = straight.lerp(best.dir, 0.55).normalize_or(straight);
            // Quien sabe corrige lo que falta de la caída.
            let read = base.lerp(best.dir, 1.0 - (h.side * 2.2).min(1.0)).normalize_or(base);
            let g = Swing { power: best.power * (1.0 + dice(h.power)), side: dice(h.side), lift: 0.0, spin: dice(h.spin), ago: 0.0 };
            let s = shoot(r.club(), read, g, Source::Touch, best.power);
            r.hit(&s);
            r.next();
        }
        r.mark as f32
    }

    /// El niño saca bronce a la primera, quien se maneja plata u oro, y el platino existe.
    #[test]
    fn medals_match_the_hands() {
        let mut wrong = vec![];
        for d in [Drill::Putting, Drill::Approach, Drill::TargetGolf] {
            let all = [KID, ADULT, EXPERT].map(|h| {
                let mut v: Vec<f32> = (0..25).map(|s| whole(d, h, s * 7 + 3)).collect();
                v.sort_by(f32::total_cmp);
                v
            });
            println!("{d:?}: {:?}", all.iter().map(|v| [v[0], v[6], v[12], v[18], v[24]]).collect::<Vec<_>>());
            if d.medal(all[0][12]) != 1 { wrong.push(format!("{d:?}: niño {}", all[0][12])) }
            if !((2..=3).contains(&d.medal(all[1][12]))) { wrong.push(format!("{d:?}: {}", all[1][12])) }
            if !(d.medal(all[2][12]) >= 3 && d.medal(all[2][24]) == 4) { wrong.push(format!("{d:?}: {:?}", all[2])) }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// En la bahía hay también catamaranes con público, gradas flotantes y rincones que descubrir.
    #[test]
    fn nothing_floats_among_the_islands() {
        // Los del wakeboard y los de las motos, en metros de la isla.
        let mut busy: Vec<(Vec2, f32)> = [(-20.0, 250.0), (22.0, 192.0), (-82.0, 122.0), (27.0, 88.0), (-26.0, 92.0)].map(|(x, z)| (Vec2::new(x, z), 12.0)).to_vec();
        busy.extend(crate::island::sights::SIGHTS.iter().map(|s| (s.at().xz(), 4.0)));
        // Los tres veleros dan vueltas a la bahía: la escena cabe dentro del círculo del primero.
        let sail = |k: u32| crate::island::sailboats(k as f32 * 3.0)[0].xz();
        let ours = islets().into_iter().map(|i| (i.at.xz(), i.r)).chain([(RAFT.xz(), DECK)]);
        for (p, r) in ours {
            assert!((0..16).all(|k| { let q = p + Vec2::from_angle(k as f32 * TAU / 16.0) * (r + 2.0); crate::island::height(q.x, q.y) < -0.8 }), "{p} no está en el agua");
            assert!((0..110).all(|k| p.distance(sail(k)) > r + 4.0), "{p}: por ahí pasa un velero");
            for (q, other) in &busy {
                assert!(p.distance(*q) > r + other, "{p} choca con {q}");
                // Ni tapan la vista desde la balsa.
                let (a, ab) = (RAFT.xz(), p - RAFT.xz());
                let k = ((*q - a).dot(ab) / ab.length_squared().max(1.0)).clamp(0.0, 1.0);
                assert!((a + ab * k).distance(*q) > *other, "{q} tapa {p}");
            }
        }
    }

    #[test]
    fn every_shot_starts_somewhere_playable() {
        for s in 0..6 {
            for d in [Drill::Putting, Drill::Approach, Drill::TargetGolf] {
                let mut r = Range::new(d, s as f32 / 6.0);
                while !r.over() {
                    assert_ne!(r.place.lie(r.from.xz()), Lie::Water);
                    if let (Place::Links(f), Drill::Putting) = (&r.place, d) {
                        assert_eq!(f.lie(r.from.xz()), Lie::Green, "{}", r.ball);
                    }
                    let best = r.best();
                    assert!((0.03..=1.1).contains(&best.power), "{d:?} {}: {}", r.ball, best.power);
                    let (_, got) = r.hit(&best);
                    assert!(got.points > 0, "{d:?} {}: ni con el golpe bueno", r.ball);
                    r.next();
                }
            }
        }
    }

    #[test]
    fn islands_pay_by_the_ring_and_lose_value() {
        assert_eq!([0.1, 0.5, 0.9].map(|k| ring(k, 100)), [100, 75, 50]);
        assert_eq!([0.0, 5.0, 30.0].map(nearness), [100, 65, 0]);
        let mut r = Range::new(Drill::TargetGolf, 0.0);
        let first = r.worth(0);
        r.hits[0] = 3;
        assert_eq!(r.worth(0), first / 2);
    }
}
