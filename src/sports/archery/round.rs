//! La partida: llegar al puesto, tirar por turnos, seguir la flecha y contar.

use std::collections::VecDeque;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::ai::{self, Plan};
use super::course::*;
use super::physics::{CALM, FAST, Flight, Hit, LEAST, Solid, Steady, speed, sway, tremble};
use super::rules::{self, Card};
use super::scene::{self, Breeze, Mill, tint};
use super::sight::{Show, Sight};
use crate::audio::{Sfx, sfx, sfx_with};
use crate::avatar::anim::{joy, woe};
use crate::avatar::{Action, Anim, AvatarAnim, Target};
use crate::catalog::Sport;
use crate::gear::{self, Bow, LEFT, Piece as Gear};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Source};
use crate::network::{Haptic, Pad};
use crate::play::hud::{Corner, Piece};
use crate::play::intro::Skip;
use crate::play::movers::Debris;
use crate::play::replay::{Recorded, Replay};
use crate::play::{Actor, Court, Report, crowd, fx, gauss};
use crate::progress::Progress;
use crate::sky;
use crate::state::*;
use crate::ui::scenery::CameraRig;

/// Segundos para tirar, cuándo se avisa y lo que se espera a quien ya ha dejado pasar una flecha.
const LIMIT: f32 = 20.0;
const WARN: f32 = 12.0;
const ABSENT: f32 = 7.0;
/// La flecha se ve más grande de lo que es, para que se siga desde el sofá.
const BIG: f32 = 2.3;
/// Lo que se clava la punta.
const DEEP: f32 = 0.2;
/// Metros por segundo al cambiar de sitio.
const PACE: f32 = 3.3;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// Presentación del puesto.
    Arrive,
    /// Quien tira ocupa la tarima.
    Walk,
    Aim,
    Fly,
    /// Se mira dónde ha dado.
    Look(f32),
    /// Balance de las tres flechas, con su gente detrás.
    Tally,
    Finale,
}

struct Shot {
    flight: Flight,
    /// Instante de las dianas en el que salió.
    start: f32,
    land: Landing,
    /// Se va lejos sin dar en nada: se cuenta en cuanto pasa la diana, sin esperar a que caiga.
    lost: bool,
    arrow: Entity,
}

#[derive(Resource)]
pub struct Round {
    course: usize,
    seed: usize,
    cards: Vec<Card>,
    /// Lo buena que es hoy cada CPU.
    form: Vec<f32>,
    avatars: Vec<Entity>,
    looks: Vec<gear::Look>,
    marks: Vec<Vec<Entity>>,
    stage: usize,
    /// Quiénes faltan por tirar en este puesto.
    queue: VecDeque<usize>,
    step: Step,
    /// Segundos en este paso.
    t: f32,
    /// Reloj de las dianas.
    clock: f32,
    broken: Vec<(usize, i32)>,
    /// Flechas clavadas: en qué diana y dónde.
    stuck: Vec<(Entity, usize, Transform)>,
    steady: Steady,
    /// Mira de los últimos instantes: al soltar el botón, la mano se mueve.
    trace: VecDeque<(f32, Vec2)>,
    aim: Vec2,
    draw: f32,
    full: f32,
    warned: bool,
    /// Segundos que quedan de recordar que hay que mantener pulsado.
    slip: f32,
    /// Ya ha dejado pasar alguna flecha sin tirar.
    absent: Vec<bool>,
    plan: Option<Plan>,
    shot: Option<Shot>,
    /// Quien mira quiere ir más deprisa.
    hurry: bool,
    /// Flechas desde la última repetición.
    since: usize,
    replayed: bool,
}

impl Round {
    fn stage(&self) -> &'static Stage {
        &COURSES[self.course][self.stage]
    }

    fn go(&mut self, s: Step) {
        (self.step, self.t) = (s, 0.0);
    }

    /// Flecha del turno que toca, desde 0.
    fn arrow(&self, i: usize) -> usize {
        // Mientras se mira dónde ha dado, sigue siendo la que se ha tirado.
        let seen = matches!(self.step, Step::Look(_)) as usize;
        self.cards[i].arrows.len().saturating_sub(self.stage * ARROWS + seen).min(ARROWS - 1)
    }

    fn wind(&self, i: usize) -> Vec3 {
        self.stage().wind(self.seed, self.arrow(i))
    }

    /// La última flecha de todas.
    fn last(&self, i: usize) -> bool {
        self.stage == STAGES - 1 && self.queue.is_empty() && self.arrow(i) == ARROWS - 1
    }

    fn rest(&mut self) {
        (self.draw, self.full, self.warned, self.plan) = (0.0, 0.0, false, None);
        self.trace.clear();
    }
}

/// Sitio de quien espera: en dos filas a la izquierda, fuera de la vista de quien apunta y detrás
/// de la raya. En los ejes del puesto.
fn bench(k: usize) -> Vec3 {
    Vec3::new(-3.1 - 0.95 * (k / 2) as f32 - 0.45 * (k % 2) as f32, FLOOR, 0.9 + 1.25 * (k % 2) as f32)
}

/// Colocación de cada uno en un puesto: `me` en la tarima y los demás esperando, mirando a la diana.
fn spot(s: &Stage, i: usize, me: Option<usize>) -> Transform {
    let f = s.frame();
    let local = if me == Some(i) { Vec3::ZERO } else { bench(i) };
    let to = Vec3::new(0.0, local.y, -s.far);
    let mut at = f.transform_point(local);
    if me != Some(i) && at.xz().length() < PATIO {
        at.y = 0.0;
    }
    Transform::from_translation(at).with_rotation(f.rotation * facing(to - local))
}

/// Giro para que un avatar, que mira a +Z, mire hacia `d`.
fn facing(d: Vec3) -> Quat {
    Quat::from_rotation_y(d.x.atan2(d.z))
}

/// Encuadre de quien tira, en los ejes de la sede.
fn framing(s: &Stage, v: View) -> (Vec3, Vec3, f32) {
    let f = s.frame();
    (f.transform_point(v.eye), f.transform_point(v.look), v.fov())
}

/// De frente a quien ha tirado, con los demás detrás.
fn portrait(s: &Stage, n: usize) -> (Vec3, Vec3, f32) {
    let f = s.frame();
    // Con más gente, más lejos y más a la izquierda.
    let k = (n as f32 - 1.0) / 7.0;
    (f.transform_point(Vec3::new(1.5 - 0.6 * k, 1.75, -4.4 - 2.6 * k)), f.transform_point(Vec3::new(-0.6 - 1.7 * k, 1.05, 0.4)), 0.62)
}

/// Plano de llegada: por encima de la diana y hasta el hombro de quien tira.
fn arrival(s: &Stage) -> Vec<(Vec3, Vec3, f32)> {
    let f = s.frame();
    let p = |x: f32, y: f32, z: f32| f.transform_point(Vec3::new(x, y, z));
    vec![
        (p(4.2, s.high + 1.6, -s.far + 7.5), p(-0.6, s.high, -s.far), 0.75),
        (p(3.4, s.high + 2.2, -s.far * 0.55), p(0.0, s.high, -s.far), 0.7),
        framing(s, s.view()),
    ]
}

pub fn setup(mut kit: Kit, session: Res<Session>, game: Res<crate::play::Match>, progress: Res<Progress>, mut rig: ResMut<CameraRig>) {
    let root = fx::scene_root(&mut kit);
    let course = game.option.min(COURSES.len() - 1);
    let mut kids = vec![];
    let marks = COURSES[course].iter().enumerate().map(|(k, s)| scene::stage(&mut kit, k, s, &mut kids)).collect::<Vec<_>>();
    for (k, s) in COURSES[course].iter().enumerate() {
        let f = s.frame();
        let near = f.transform_point(Vec3::new(4.9, FLOOR, -s.far.min(24.0) * 0.78));
        kids.extend(scene::sock(&mut kit, k, near, 1.0));
        if s.far > 26.0 {
            kids.extend(scene::sock(&mut kit, k, f.transform_point(Vec3::new(-4.6, FLOOR, -s.far * 0.86)), 1.5));
        }
    }
    kids.extend(scene::petals(&mut kit));
    scene::fires(&mut kit, &COURSES[course][STAGES - 1], &mut kids);
    let first = &COURSES[course][0];
    let (mut avatars, mut looks) = (vec![], vec![]);
    for i in 0..session.len() {
        let e = fx::player(&mut kit, &session, i, spot(first, i, Some(0)), if i == 0 { Anim::BowReady } else { Anim::Idle });
        let points = if game.champion == Some(i) { crate::progress::skill::CHAMPION } else { progress.skill(&session.players[i].spec.id, Sport::Archery) };
        let look = gear::Look::of(PLAYER_COLORS[i], points);
        gear::hold(&mut kit, e, LEFT, Gear::Bow, look);
        gear::suit_up(&mut kit, e, Sport::Archery, look);
        fx::name_over(&mut kit, e, i, &session, 1.98);
        kit.commands.entity(e).insert(Recorded);
        avatars.push(e);
        looks.push(look);
        kids.push(e);
    }
    for e in marks.iter().flatten() {
        kit.commands.entity(*e).insert(Recorded);
    }
    kit.adopt(root, &kids);
    super::sight::spawn(&mut kit.commands);
    let (eye, look, fov) = framing(first, first.view());
    rig.cut_to(eye, look, fov);
    let n = session.len();
    kit.commands.insert_resource(Sight::default());
    kit.commands.insert_resource(Breeze { home: first.frame().transform_point(Vec3::new(0.0, 2.8, -9.0)), ..default() });
    kit.commands.insert_resource(Round {
        course,
        seed: rand::random::<u16>() as usize,
        cards: vec![Card::default(); n],
        form: vec![],
        avatars,
        looks,
        marks,
        stage: 0,
        queue: (0..n).collect(),
        step: Step::Arrive,
        t: 0.0,
        clock: 0.0,
        broken: vec![],
        stuck: vec![],
        steady: default(),
        trace: default(),
        aim: Vec2::ZERO,
        draw: 0.0,
        full: 0.0,
        warned: false,
        slip: 0.0,
        absent: vec![false; n],
        plan: None,
        shot: None,
        hurry: false,
        since: 9,
        replayed: false,
    });
}

/// Las dianas y las ruedas, donde toca en este instante. Las de los demás puestos también se mueven.
fn pose(r: &Round, marks: &mut Query<&mut Transform, (Without<Actor>, Without<Mill>)>, mills: &mut Query<(&Mill, &mut Transform), Without<Actor>>) {
    for (k, (s, list)) in COURSES[r.course].iter().zip(&r.marks).enumerate() {
        let frame = s.frame();
        for (i, (m, e)) in s.marks.iter().zip(list).enumerate() {
            let Ok(mut t) = marks.get_mut(*e) else { continue };
            let mut p = m.pose(r.clock);
            // Los globos salen y se van sin aparecer de golpe.
            if let Path::Rise(_, span, _) = m.path {
                let up = p.translation.y - m.at.y;
                p.scale = Vec3::splat((ease(up / 0.7) * ease((span - up) / 0.9)).max(1e-3));
            }
            // Las dianas de los otros puestos no están, para no confundir; los globos sí adornan.
            if (k != r.stage && !matches!(m.path, Path::Rise(..))) || (k == r.stage && r.broken.contains(&(i, m.lap(r.clock)))) {
                p.scale = Vec3::splat(1e-3);
            }
            *t = frame * p;
        }
    }
    for (m, mut t) in mills {
        if let Some(Path::Wheel(..)) = COURSES[r.course][m.0].marks.first().map(|m| m.path) {
            t.rotation = COURSES[r.course][m.0].frame().rotation * COURSES[r.course][m.0].marks[0].pose(r.clock).rotation;
        }
    }
    for (e, k, at) in &r.stuck {
        if let (Some(m), Ok(mut t)) = (r.stage().marks.get(*k), marks.get_mut(*e)) {
            *t = r.stage().frame() * m.pose(r.clock) * *at;
        }
    }
}

/// Flecha con la punta en `tip`, que va hacia `d`.
fn arrow_at(tip: Vec3, d: Vec3) -> Transform {
    let q = Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::NEG_Z));
    Transform::from_translation(tip - q * Vec3::Y * gear::ARROW * BIG).with_rotation(q).with_scale(Vec3::splat(BIG))
}

/// Lo que rodea a la partida y no es ni el mando ni la escena.
#[derive(SystemParam)]
pub struct Stagecraft<'w> {
    rig: ResMut<'w, CameraRig>,
    crowd: ResMut<'w, crowd::Mood>,
    sky: ResMut<'w, sky::Mood>,
    lobby: Res<'w, Lobby>,
    replay: ResMut<'w, Replay>,
    breeze: ResMut<'w, Breeze>,
    sight: ResMut<'w, Sight>,
}

/// Una hora más tarde: el último puesto se tira con otra luz.
fn later(d: Daytime) -> sky::Look {
    match d {
        Daytime::Day => sky::Look::SUNSET,
        _ => sky::Look::NIGHT,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn play(
    mut kit: Kit,
    mut court: Court,
    mut r: ResMut<Round>,
    mut w: Stagecraft,
    mut actors: Query<(&Actor, &mut Transform, &mut AvatarAnim)>,
    mut marks: Query<&mut Transform, (Without<Actor>, Without<Mill>)>,
    mut mills: Query<(&Mill, &mut Transform), Without<Actor>>,
    mut bows: Query<(&mut Bow, &gear::Held)>,
    mut skip: Skip,
) {
    let r = &mut *r;
    let n = court.n();
    if r.form.is_empty() {
        r.form = (0..n).map(|i| if court.game.champion == Some(i) { 1.0 } else { ai::form(court.prowess(i), &mut |sd| gauss(0.0, sd)) }).collect();
    }
    let pressed = skip.pressed();
    let me = court.game.turn;
    let bot = me.is_none_or(|i| court.bot(i));
    // Con una tecla, el turno de la CPU va más deprisa.
    r.hurry = bot && r.step != Step::Finale && (r.hurry || pressed);
    let dt = court.dt() * if r.hurry { 2.2 } else { 1.0 };
    let moves = court.moves();
    r.t += dt;
    r.clock += dt;
    r.slip -= dt;
    w.sight.0 = Show { color: Color::WHITE, ..default() };
    let s = r.stage();
    let frame = s.frame();
    w.breeze.stage = r.stage;
    if let Some(i) = me {
        w.breeze.want = frame.rotation * r.wind(i);
    }

    match r.step {
        Step::Arrive => {
            if r.t - dt <= 0.0 {
                arrive(&mut kit, &mut court, r, &mut w, &mut actors);
            }
            if r.t > if r.stage == 0 { 1.7 } else { 2.9 } {
                next_archer(&mut court, r, &mut w);
            }
        }
        Step::Walk => {
            let me = me.unwrap_or(0);
            let there = actors.iter().find(|a| a.0.0 == me).is_none_or(|a| a.1.translation.distance(frame.translation) < 0.15);
            if there && r.t > 0.25 || r.t > 3.0 {
                r.go(Step::Aim);
            }
        }
        Step::Aim => aim(&mut kit, &mut court, r, &mut w, &mut actors, &mut bows, &moves, dt),
        Step::Fly => fly(&mut kit, &mut court, r, &mut w, &mut actors, &mut marks),
        Step::Look(wait) => look(&mut court, r, &mut w, wait),
        Step::Tally => {
            if r.t > 1.5 {
                if !r.queue.is_empty() {
                    next_archer(&mut court, r, &mut w);
                } else if r.stage + 1 < STAGES {
                    r.stage += 1;
                    r.queue = rules::order(&r.cards, r.stage).into();
                    r.go(Step::Arrive);
                } else {
                    finale(&mut kit, &mut court, r, &mut w, &mut actors);
                }
            }
        }
        Step::Finale => {
            if r.t > 2.8 {
                let places = rules::places(&r.cards);
                let reports = r.cards.iter().zip(places).map(|(c, place)| Report { place, mark: Some(c.total() as f32), detail: format!("{} puntos, {}", c.total(), if c.tens() == 1 { "un diez".into() } else { format!("{} dieces", c.tens()) }), stats: default() }).collect();
                w.sight.0.at = None;
                court.finish(reports);
            }
        }
    }
    stroll(r, &court, &mut actors, dt);
    pose(r, &mut marks, &mut mills);
    board(&mut court, r);
}

/// Llegada a un puesto: vuelo de cámara, viento nuevo y todos andando hasta su sitio.
fn arrive(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Query<(&Actor, &mut Transform, &mut AvatarAnim)>) {
    let s = r.stage();
    court.game.turn = None;
    r.broken.clear();
    for (e, ..) in r.stuck.drain(..) {
        kit.commands.entity(e).try_despawn();
    }
    (0..court.n()).for_each(|i| court.watch(i, s.name, s.hint));
    w.breeze.home = s.frame().transform_point(Vec3::new(0.0, 2.8, -9.0));
    w.breeze.want = s.frame().rotation * s.wind(r.seed, 0);
    if r.stage == 0 {
        let (eye, look, fov) = framing(s, s.view());
        w.rig.speed = 3.0;
        w.rig.aim(eye, look, fov);
    } else {
        w.rig.fly(arrival(s), 2.6);
        sfx(&mut kit.commands, Sfx::Whoosh);
        // La cámara corta al puesto cuando ya están llegando.
        for (a, mut t, _) in actors.iter_mut() {
            *t = spot(s, a.0, None);
            let back = t.rotation * Vec3::NEG_Z * 3.0;
            t.translation += back;
        }
    }
    if r.stage == STAGES - 1 {
        w.sky.want = later(w.lobby.daytime);
    }
    fx::shout(&mut kit.commands, s.name, if r.stage == STAGES - 1 { hex(0xff6a3c) } else { hex(0x17a3a8) }, 2.0);
}

fn next_archer(court: &mut Court, r: &mut Round, w: &mut Stagecraft) {
    let Some(i) = r.queue.pop_front() else { return };
    court.begin_turn(i);
    r.rest();
    r.steady = default();
    r.aim = Vec2::new(0.0, -0.35);
    r.broken.clear();
    r.hurry &= court.bot(i);
    let s = r.stage();
    let (eye, look, fov) = framing(s, s.view());
    w.rig.speed = 2.6;
    w.rig.aim(eye, look, fov);
    r.go(Step::Walk);
}

/// Cada uno anda hasta donde le toca y mira a la diana. Quien apunta gira con la mira.
fn stroll(r: &Round, court: &Court, actors: &mut Query<(&Actor, &mut Transform, &mut AvatarAnim)>, dt: f32) {
    let s = r.stage();
    let me = court.game.turn;
    let watched = r.shot.as_ref().map(|x| s.frame().transform_point(x.flight.at((r.clock - x.start).clamp(0.0, x.land.t))));
    for (a, mut t, mut anim) in actors.iter_mut() {
        let mut goal = spot(s, a.0, me);
        let front = matches!(r.step, Step::Tally | Step::Finale);
        if me == Some(a.0) && matches!(r.step, Step::Aim | Step::Fly | Step::Look(_)) {
            let to = s.point(r.aim) - Vec3::Y * 1.5;
            goal.rotation = s.frame().rotation * facing(to);
            anim.aim = Vec2::new(0.0, (to.y / to.xz().length()).atan());
        } else if front {
            // De cara a la cámara para celebrarlo.
            goal.rotation = s.frame().rotation * facing(Vec3::new(1.0, 0.0, -4.0) - s.frame().compute_affine().inverse().transform_point3(goal.translation));
            anim.aim = Vec2::ZERO;
        }
        let d = goal.translation - t.translation;
        let far = d.length();
        let rush = if far > 7.0 { 2.0 } else { 1.0 };
        if far > 0.02 {
            t.translation += d * (PACE * rush * dt / far).min(1.0);
        }
        let face = if far > 0.5 { facing(d) } else { goal.rotation };
        t.rotation = t.rotation.slerp(face, 1.0 - (-9.0 * dt).exp());
        anim.look = (me != Some(a.0) && !front).then(|| Target::World(watched.unwrap_or(s.frame().transform_point(Vec3::new(0.0, 1.6, if r.step == Step::Aim { 0.0 } else { -s.far })))));
        if me != Some(a.0) && matches!(r.step, Step::Aim | Step::Walk) {
            anim.play([Anim::Idle, Anim::Watch, Anim::ArmsCrossed, Anim::Hips][(a.0 + r.stage) % 4]);
        }
        if me == Some(a.0) && r.step == Step::Walk {
            anim.play(Anim::BowReady);
        }
    }
}

/// Tensión y puntería de quien tira.
#[allow(clippy::too_many_arguments)]
fn aim(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Query<(&Actor, &mut Transform, &mut AvatarAnim)>, bows: &mut Query<(&mut Bow, &gear::Held)>, moves: &[(usize, Act)], dt: f32) {
    let Some(i) = court.game.turn else { return };
    let s = r.stage();
    let ready = court.ready();
    let wind = r.wind(i);
    if !ready {
        r.t = 0.0;
        return;
    }
    for (mut b, h) in bows.iter_mut() {
        if h.by == r.avatars[i] && !b.loaded && r.t > 0.12 {
            b.loaded = true;
        }
    }
    let broken = r.broken.clone();
    let gone = move |k: usize, t: f32| broken.contains(&(k, s.marks[k].lap(t)));
    let before = r.draw;
    // Lo que sale al soltar: velocidad e instante exacto.
    let mut loose: Option<(Vec3, f32)> = None;
    if court.bot(i) {
        let skill = r.form[i];
        let clock = r.clock;
        let p = *r.plan.get_or_insert_with(|| ai::plan(s, wind, clock, skill, &gone, &mut |sd| gauss(0.0, sd)));
        let left = p.release - r.clock;
        let want = s.view().aim(s.sighted(p.v));
        // Va llegando con algún titubeo, más cuanto peor juega.
        let doubt = Vec2::new((r.clock * 2.1).sin(), (r.clock * 2.9 + 1.0).cos()) * 0.05 * (1.3 - skill) * (left / 0.6).clamp(0.0, 1.0);
        let k = 1.0 - (-(if left < 0.45 { 11.0 } else { 3.4 }) * dt).exp();
        r.aim = r.aim.lerp(want + doubt, k);
        r.draw = r.draw.max(ease(1.0 - (left - 0.35) / 0.75));
        if left <= 0.0 {
            loose = Some((p.v, p.release));
        }
    } else {
        let c = *court.control(i);
        let limit = if r.absent[i] { ABSENT } else { LIMIT };
        // Adónde apunta la mano. Con sensores y dedo, más fino; el ratón va donde está el puntero.
        let raw = match c.source {
            Source::Sensors => Some(c.aim * 0.72),
            // El dedo tensa tirando hacia abajo: lo que baja por tensar no es apuntar.
            Source::Touch => (c.grip && c.draw > 0.2).then(|| (c.aim + Vec2::Y * (1.0 - c.draw) * 1.235) * 0.8),
            Source::Keys => Some(c.aim),
        };
        if let Some(p) = raw {
            r.aim = r.steady.follow(p.clamp(Vec2::splat(-1.0), Vec2::ONE), dt);
        }
        if c.grip {
            let pull = if c.source == Source::Touch { c.draw } else { c.draw.max((c.held / 0.9).min(1.0)) };
            r.draw = if c.source == Source::Touch { r.draw + (pull - r.draw) * (1.0 - (-18.0 * dt).exp()) } else { pull };
            r.absent[i] = false;
        }
        r.full = if r.draw > 0.97 { r.full + dt } else { 0.0 };
        let shake = sway(r.t, tremble(r.draw, r.full) * court.level().pick(0.6, 1.0, 1.25));
        let point = (r.aim + shake).clamp(Vec2::splat(-1.0), Vec2::ONE);
        r.trace.push_back((r.t, point));
        while r.trace.len() > 40 {
            r.trace.pop_front();
        }
        let act = moves.iter().filter(|m| m.0 == i).map(|m| m.1).next_back();
        match act {
            Some(Act::Throw(g)) if r.draw.max(g.power) >= LEAST => {
                let draw = if r.draw >= LEAST { r.draw } else { g.power.min(1.0) };
                // Al soltar el botón el móvil da un tirón: vale la mira de justo antes.
                let at = if c.source == Source::Sensors { r.trace.iter().rev().find(|p| p.0 <= r.t - 0.09).map_or(point, |p| p.1) } else { point };
                loose = Some((s.sight(s.point(at)).normalize() * speed(draw), r.clock));
                r.draw = draw;
            }
            Some(Act::Throw(_) | Act::Drop) => {
                r.draw = 0.0;
                r.slip = 2.0;
            }
            _ => {}
        }
        if loose.is_none() && (!c.grip && r.t > limit || r.t > limit + 5.0) {
            // Se acabó el tiempo: sale floja.
            loose = Some((s.sight(s.point(point)).normalize() * speed(0.62), r.clock));
            r.absent[i] = true;
        }
        if r.t > limit - (LIMIT - WARN) && !r.warned && !c.grip {
            r.warned = true;
            court.buzz(i, Haptic::Turn);
            sfx(&mut kit.commands, Sfx::Tick);
        }
        let hint = if r.full > CALM.1 { "Suelta ya" } else if r.draw > 0.97 { "Suelta para tirar" } else if r.warned { "Se acaba el tiempo" } else { "" };
        court.pad(i, "¡Te toca!", "Apunta, tensa y suelta", true, Pad::new(Gesture::Bow).grip("Tensar").hint(hint));
        w.sight.0.color = if r.warned { hex(0xff7a5c) } else { Color::WHITE };
        r.aim = if loose.is_some() { point } else { r.aim };
        let shown = s.point(point);
        w.sight.0.at = Some(s.frame().transform_point(shown));
        if court.level() == Difficulty::Easy {
            // Adónde la llevaría el viento.
            let v = s.sight(shown);
            let (mut a, mut b) = (0.0f32, 4.0f32);
            let f = Flight { from: HAND, v: v.normalize() * speed(r.draw.max(0.98)), wind };
            for _ in 0..18 {
                let m = (a + b) / 2.0;
                if f.at(m).z > -s.far { a = m } else { b = m }
            }
            w.sight.0.drift = Some(s.frame().transform_point(f.at(a)));
        }
    }
    let shown = r.trace.back().filter(|_| !court.bot(i)).map_or(r.aim, |p| p.1);
    let p = s.point(shown);
    if court.bot(i) {
        w.sight.0.at = Some(s.frame().transform_point(p));
        w.sight.0.color = lighten(PLAYER_COLORS[i], 0.35);
    }
    w.sight.0.draw = r.draw;
    w.sight.0.calm = r.full > CALM.0 && r.full < CALM.1;
    if before < 0.03 && r.draw >= 0.03 {
        sfx_with(&mut kit.commands, Sfx::BowDraw, 0.8, 1.0);
    }
    if before < 0.97 && r.draw >= 0.97 && !court.bot(i) {
        court.buzz(i, Haptic::Hit);
        sfx_with(&mut kit.commands, Sfx::Tick, 0.35, 1.5);
    }
    // La cámara se acerca al tensar, sin que la mira se mueva de la pantalla.
    let (eye, look, fov) = framing(s, s.view().closer(p, 1.0 + 0.24 * ease(r.draw)));
    w.rig.speed = if r.t < 0.6 { 4.5 } else { 7.0 };
    w.rig.aim(eye, look, fov);
    for (a, _, mut anim) in actors.iter_mut() {
        if a.0 != i {
            continue;
        }
        anim.play(Anim::BowReady);
        if loose.is_some() {
            anim.strike(Action::Loose, 0.03);
        } else if r.draw > 0.02 {
            anim.wind(Action::Loose, r.draw);
        } else {
            anim.unwind();
        }
    }
    let Some((v, start)) = loose else { return };
    let mut flight = Flight { from: HAND, v, wind };
    if !court.bot(i) {
        flight = ai::help(s, flight, start, &gone, super::aid(court.level()));
    }
    let mut land = s.land(&flight, start, &gone);
    let past = s.far / v.length() * 1.05 + 0.3;
    let lost = land.points == 0 && land.t > past;
    if lost {
        (land.t, land.at) = (past, flight.at(past));
    }
    let look = r.looks[i];
    let arrow = gear::spawn(kit, Gear::Arrow, look, s.frame() * arrow_at(HAND, v));
    kit.commands.entity(arrow).insert(Recorded);
    fx::loose(kit, arrow);
    gear::trail(kit, arrow, Vec3::Y * 0.1, look);
    for (mut b, h) in bows.iter_mut() {
        if h.by == r.avatars[i] {
            b.loaded = false;
        }
    }
    sfx(&mut kit.commands, Sfx::BowString);
    sfx_with(&mut kit.commands, Sfx::Whoosh, 0.5, 1.0 + 0.4 * v.length() / FAST);
    court.buzz(i, Haptic::Good);
    court.stat(i, "arrows", 1.0);
    w.rig.shake += 0.02;
    r.shot = Some(Shot { flight, start, land, lost, arrow });
    r.go(Step::Fly);
}

/// Encuadre de cerca del sitio donde ha dado, por donde ninguna columna lo tape.
fn close(s: &Stage, l: &Landing) -> (Vec3, Vec3, f32) {
    let f = s.frame();
    let side = if l.at.x > 0.4 { -1.0 } else { 1.0 };
    let spots: [(f32, f32); 5] = if l.points > 0 { [(4.6, 1.0), (4.6, -1.0), (3.4, 1.0), (3.4, -1.0), (2.4, 1.0)] } else { [(8.5, 1.0), (8.5, -1.0), (6.0, 1.0), (6.0, -1.0), (3.0, 1.0)] };
    let eye = |(back, turn): (f32, f32)| {
        let up = if l.points > 0 { 0.12 * back } else { 0.22 * back };
        let p = l.at + Vec3::new(side * turn * back * 0.42, up, back);
        p.with_y(p.y.max(0.7))
    };
    // Ni con algo por medio ni pegada a una columna.
    let clear = |p: Vec3| {
        s.solids.iter().all(|o| {
            let near = matches!(o, Solid::Post(foot, r, _) if foot.xz().distance(p.xz()) < r + 1.0);
            !near && o.hit(p, l.at + (p - l.at) * 0.12).is_none()
        })
    };
    let at = spots.into_iter().map(eye).find(|p| clear(*p)).unwrap_or_else(|| eye(spots[0]));
    (f.transform_point(at), f.transform_point(l.at), 0.66)
}

fn fly(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Query<(&Actor, &mut Transform, &mut AvatarAnim)>, marks: &mut Query<&mut Transform, (Without<Actor>, Without<Mill>)>) {
    let (s, Some(shot)) = (r.stage(), &r.shot) else { return };
    let t = (r.clock - shot.start).max(0.0);
    let (l, frame) = (shot.land, s.frame());
    let now = t.min(l.t);
    if let Ok(mut a) = marks.get_mut(shot.arrow) {
        // Un temblor de flecha recién salida.
        let q = Quat::from_rotation_x(0.05 * (t * 70.0).sin() * (-t * 7.0).exp());
        let p = arrow_at(shot.flight.at(now), shot.flight.velocity(now));
        *a = frame * Transform { rotation: p.rotation * q, ..p };
    }
    // La cámara sale detrás de la flecha y llega con ella; si va mal, se queda a medio camino.
    let (from, to) = (framing(s, s.view()), close(s, &l));
    let k = ease(t / l.t.max(0.35)) * if l.points > 0 { 1.0 } else if shot.lost { 0.2 } else { 0.55 };
    w.rig.speed = 9.0;
    w.rig.aim(from.0.lerp(to.0, k), from.1.lerp(to.1, ease(t / l.t.max(0.35) * 1.6)), from.2 + (to.2 - from.2) * k);
    if t >= l.t {
        land(kit, court, r, w, actors, marks);
    }
}

/// La flecha llega: se clava, revienta, se hunde o rebota.
fn land(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Query<(&Actor, &mut Transform, &mut AvatarAnim)>, marks: &mut Query<&mut Transform, (Without<Actor>, Without<Mill>)>) {
    let (Some(i), Some(shot)) = (court.game.turn, r.shot.take()) else { return };
    let s = r.stage();
    let (l, frame) = (shot.land, s.frame());
    let when = shot.start + l.t;
    let at = frame.transform_point(l.at);
    let d = shot.flight.velocity(l.t).normalize();
    let color = tint(l.points);
    let c = &mut kit.commands;
    let mut keep = arrow_at(l.at + d * DEEP, d);
    match l.hit {
        Hit::Mark(k, _) if !shot.lost => {
            let m = &s.marks[k];
            if m.kind.breaks() {
                r.broken.push((k, m.lap(when)));
                c.entity(shot.arrow).insert(Debris { velocity: frame.rotation * (d * 9.0 + Vec3::Y * 1.5), spin: Vec3::new(3.0, 1.0, 5.0), floor: Some(FLOOR + 0.05) });
                let mid = frame.transform_point(m.pose(when).translation);
                match m.kind {
                    Kind::Balloon(size, _) => {
                        sfx(c, Sfx::Burst);
                        fx::burst(kit, mid, color, 22, 0.11, 3.0 + size);
                        fx::burst(kit, mid, Color::WHITE, 8, 0.07, 2.4);
                    }
                    Kind::Fruit(size, _) => {
                        sfx(c, Sfx::Bonk);
                        sfx_with(c, Sfx::ArrowHit, 0.8, 1.2);
                        fx::burst(kit, mid, color, 14, size * 0.4, 3.0);
                        fx::burst(kit, mid, hex(0xd9a066), 14, 0.08, 3.6);
                    }
                    _ => {
                        sfx(c, Sfx::Fanfare);
                        fx::burst(kit, mid, hex(0xffd23f), 30, 0.13, 4.5);
                        fx::hooray(kit, mid);
                    }
                }
            } else {
                // Se clava en la diana y va con ella.
                let local = m.pose(when).compute_affine().inverse() * keep.compute_affine();
                r.stuck.push((shot.arrow, k, Transform::from_matrix(local.into())));
                if matches!(m.kind, Kind::Gong(_)) {
                    sfx_with(c, Sfx::Bell, 1.0, 0.45);
                    w.rig.shake += 0.10;
                }
                sfx(c, Sfx::ArrowHit);
                fx::burst(kit, at, hex(0xe8c377), 9, 0.05, 1.7);
                w.rig.shake += 0.05;
            }
        }
        _ if shot.lost => {
            // Sigue su camino.
            c.entity(shot.arrow).insert((Debris { velocity: frame.rotation * shot.flight.velocity(l.t), spin: Vec3::ZERO, floor: None }, fx::Ttl(1.6)));
        }
        Hit::Ground if wet(at) => {
            c.entity(shot.arrow).insert(fx::Ttl(0.05));
            fx::splash(kit, at.with_y(FLOOR + 0.1));
        }
        Hit::Ground => {
            keep = arrow_at(l.at + d * DEEP * 1.6, d);
            r.stuck.push((shot.arrow, usize::MAX, keep));
            if let Ok(mut t) = marks.get_mut(shot.arrow) {
                *t = frame * keep;
            }
            sfx_with(c, Sfx::ArrowHit, 0.45, 0.7);
            fx::burst(kit, at, hex(0x7cb64a), 9, 0.06, 1.8);
        }
        Hit::Mark(..) | Hit::Solid => {
            c.entity(shot.arrow).insert(Debris { velocity: frame.rotation * Vec3::new(d.x * 2.0 + gauss(0.0, 1.0), 2.4, 3.2), spin: Vec3::new(9.0, 2.0, 7.0), floor: Some(FLOOR + 0.05) });
            sfx(c, Sfx::Bonk);
            fx::burst(kit, at, hex(0xf3e6cc), 14, 0.07, 2.6);
            w.rig.shake += 0.05;
        }
    }
    score(kit, court, r, w, i, &l, at);
    let points = l.points;
    for (a, _, mut anim) in actors.iter_mut() {
        if a.0 != i && points != 6 && points != 4 {
            anim.play(if points >= 8 { [Anim::Clap, Anim::Cheer, Anim::Clap][(a.0 + r.since) % 3] } else { Anim::Watch });
        }
    }
    r.replayed = false;
    r.since += 1;
    let wait = if court.bot(i) { 0.95 } else { 1.25 } + if points == 10 { 0.25 } else { 0.0 };
    r.go(Step::Look(wait));
}

/// Apunta los puntos y los celebra.
fn score(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, i: usize, l: &Landing, at: Vec3) {
    let last = r.last(i);
    let secret = matches!(l.hit, Hit::Mark(k, _) if matches!(r.stage().marks[k].kind, Kind::Secret(_)));
    r.cards[i].arrows.push(l.points);
    let row = r.cards[i].row();
    court.best(i, "tens_row", row as f32);
    if l.points == 10 {
        court.stat(i, "bulls", 1.0);
    }
    if secret && !r.cards[i].fruit {
        r.cards[i].fruit = true;
        court.stat(i, "fruit", 1.0);
    }
    let c = &mut kit.commands;
    match l.points {
        _ if secret => fx::shout(c, "¡La piña dorada!", hex(0xffb800), 1.5),
        10 if row >= 3 => fx::shout(c, &format!("¡{row} seguidas!"), hex(0xff6a3c), 1.3),
        10 => fx::shout(c, "¡Diez!", hex(0xffb800), 1.1),
        _ => {}
    }
    let text = if l.points == 0 { "Fuera".to_string() } else { format!("+{}", l.points) };
    fx::pop_text(kit, at + Vec3::Y * if l.points == 0 { 0.7 } else { 0.95 }, &text, if l.points >= 8 { 74.0 } else { 54.0 }, darken(tint(l.points), if l.points == 2 { 0.0 } else { 0.08 }), 1.2);
    let c = &mut kit.commands;
    match l.points {
        10 => {
            sfx(c, Sfx::Good);
            sfx_with(c, Sfx::Cheer, if last { 1.0 } else { 0.7 }, 1.0);
        }
        8 => sfx_with(c, Sfx::Clap, 0.7, 1.0),
        0 => sfx_with(c, Sfx::Aww, 0.6, 1.0),
        _ => {}
    }
    court.buzz(i, if l.points >= 6 { Haptic::Good } else if l.points == 0 { Haptic::Bad } else { Haptic::Hit });
    w.crowd.cheer(l.points as f32 / 14.0);
}

fn look(court: &mut Court, r: &mut Round, w: &mut Stagecraft, wait: f32) {
    let Some(i) = court.game.turn else { return };
    let s = r.stage();
    let points = r.cards[i].arrows.last().copied().unwrap_or(0);
    let done = r.cards[i].done(r.stage);
    let end = done && r.stage == STAGES - 1 && r.queue.is_empty();
    // Un pleno de vez en cuando, y el de la última flecha, se vuelve a ver.
    if !r.replayed && r.t > 0.45 && points == 10 && !r.hurry && (r.since > 9 || end) {
        r.replayed = true;
        if let Some(&(_, k, at)) = r.stuck.last().filter(|x| x.1 < s.marks.len()) {
            r.since = 0;
            let p = s.frame() * s.marks[k].pose(r.clock) * at.transform_point(Vec3::Y * gear::ARROW);
            let side = s.frame().rotation * Vec3::new(2.1, 0.35, 2.4);
            w.replay.start(1.05, 0.32, (p + side, p + s.frame().rotation * Vec3::Z * 0.5, 0.72), &mut w.rig);
        }
    }
    if r.t < wait {
        return;
    }
    if !done {
        r.rest();
        r.steady = default();
        let (eye, look, fov) = framing(s, s.view());
        w.rig.speed = 5.0;
        w.rig.aim(eye, look, fov);
        r.go(Step::Aim);
        return;
    }
    // Tres flechas: se ve a quien ha tirado con todos los demás.
    let (eye, look, fov) = portrait(s, court.n());
    w.rig.cut_to(eye, look, fov);
    w.rig.drift(0.05, 0.05);
    r.go(Step::Tally);
}

fn finale(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Query<(&Actor, &mut Transform, &mut AvatarAnim)>) {
    let places = rules::places(&r.cards);
    let first = places.iter().position(|p| *p == 1).unwrap_or(0);
    let tie = places.iter().filter(|p| **p == 1).count() > 1;
    let text = if court.n() == 1 { format!("{} puntos", r.cards[0].total()) } else if tie { "¡Empate!".into() } else { format!("¡Gana {}!", court.session.name(first)) };
    fx::shout(&mut kit.commands, &text, PLAYER_COLORS[first], 2.6);
    sfx(&mut kit.commands, Sfx::Fanfare);
    sfx(&mut kit.commands, Sfx::Cheer);
    w.crowd.cheer(1.0);
    let s = r.stage();
    for (a, t, mut anim) in actors.iter_mut() {
        anim.relax();
        anim.play(if places[a.0] == 1 { joy(a.0) } else if places[a.0] == court.n() { woe(a.0) } else { Anim::Clap });
        if places[a.0] == 1 {
            fx::hooray(kit, t.translation + Vec3::Y * 2.4);
        }
    }
    let (eye, look, fov) = portrait(s, court.n());
    let near = eye.lerp(look, 0.16);
    w.rig.fly(vec![(eye, look, fov), (near, look + Vec3::Y * 0.1, fov)], 2.8);
    r.go(Step::Finale);
}

/// Marcador, flechas que quedan, viento y lo que hace falta para ganar.
fn board(court: &mut Court, r: &Round) {
    let s = r.stage();
    for i in 0..court.n() {
        court.hud.scores[i] = r.cards[i].total().to_string();
        let here: Vec<String> = r.cards[i].arrows.iter().skip(r.stage * ARROWS).map(u32::to_string).collect();
        court.hud.notes[i] = here.join(" · ");
    }
    court.hud.clock = s.name.into();
    court.hud.subtitle = format!("Puesto {} de {STAGES} · {} m", r.stage + 1, s.far.round());
    court.hud.hint = String::new();
    let shooting = matches!(r.step, Step::Walk | Step::Aim | Step::Fly | Step::Look(_));
    let Some(i) = court.game.turn.filter(|_| shooting) else {
        ["flechas", "viento", "turno"].into_iter().for_each(|k| court.hud.drop(k));
        return;
    };
    let k = r.arrow(i);
    let (wind, bot) = (r.wind(i), court.bot(i));
    court.hud.pin("viento", 0, None, Corner::TopRight, Piece::Wind { angle: wind.x.atan2(-wind.z), speed: wind.length() });
    court.hud.pin("flechas", 0, None, Corner::TopLeft, Piece::Fact("Flecha".into(), format!("{} de {ARROWS}", k + 1)));
    let left = ARROWS - (r.cards[i].arrows.len() - r.stage * ARROWS).min(ARROWS);
    let need = (r.stage == STAGES - 1 && r.queue.is_empty()).then(|| rules::needs(&r.cards, i, left)).flatten();
    let hint = if r.step != Step::Aim {
        String::new()
    } else if r.slip > 0.0 {
        "Mantén pulsado para tensar".into()
    } else if let Some(p) = need {
        if left == 1 { format!("Última flecha: hacen falta {p} para ganar") } else { format!("Hacen falta {p} para ponerse delante") }
    } else if r.last(i) {
        "¡La última flecha!".into()
    } else if bot {
        if court.people().is_empty() || r.hurry { String::new() } else { "Pulsa una tecla para ir más deprisa".into() }
    } else if r.warned {
        "¡Se acaba el tiempo!".into()
    } else if r.draw < 0.1 && k == 0 {
        s.hint.into()
    } else {
        String::new()
    };
    court.hud.hint = hint;
}
