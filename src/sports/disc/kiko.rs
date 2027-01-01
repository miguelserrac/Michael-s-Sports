//! La partida con Kiko: alguien lanza, el perro corre, salta, lo caza y vuelve con el disco.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::flight::{self, SOFT, Toss, solve, toss};
use super::rules::{self, Award, Card, Chase, Grab, HOME, Stage};
use super::scene::{self, Meadow, PUDDLE};
use crate::audio::{Sfx, sfx, sfx_with};
use crate::avatar::anim::{joy, woe};
use crate::avatar::dog::{self, Dog, Trick};
use crate::avatar::{Action, Anim, AvatarAnim, Target};
use crate::catalog::Sport;
use crate::decor::dice;
use crate::gear::{self, Look, Piece as Gear, RIGHT};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Source, Swing};
use crate::network::{Haptic, Pad};
use crate::play::hud::{Corner, Gauge, Piece};
use crate::play::intro::Skip;
use crate::play::replay::{APART, Recorded, Replay};
use crate::play::{Actor, Court, Report, crowd, fx, gauss, leaders, rank, untie};
use crate::progress::Progress;
use crate::sky;
use crate::sports::golf::craft::firm;
use crate::sports::golf::physics::{Event, Trace, Turf, turn};
use crate::sports::golf::scene::{Frame, beam, follow, hidden, lantern, name_only, smooth};
use crate::state::*;
use crate::ui::scenery::CameraRig;
use crate::ui::world::WorldLabel;

const LIMIT: f32 = 20.0;
const WARN: f32 = 12.0;
const PACE: f32 = 3.2;
const DOTS: usize = 22;
/// Boca de Kiko en pleno salto, respecto a sus patas: alto y adelante.
const MOUTH: Vec2 = Vec2::new(0.92, 0.42);
/// Se ve más grande de lo que es.
const SHOWN: f32 = 1.45;

type Actors<'w, 's, 'a, 'b, 'c> = Query<'w, 's, (&'a Actor, &'b mut Transform, &'c mut AvatarAnim), Without<Dog>>;
type Props<'w, 's, 'a> = Query<'w, 's, &'a mut Transform, (Without<Actor>, Without<Dog>)>;
type Hound<'w, 's, 'a, 'b> = Query<'w, 's, (&'a mut Transform, &'b mut Dog)>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Se enseña el prado.
    Arrive,
    Walk,
    Aim,
    Throw(f32),
    Fly,
    /// Kiko ya lo tiene: puntos y fiesta.
    Show(f32),
    Finale,
}

#[derive(Resource)]
pub struct Round {
    pub meadow: Meadow,
    pub cards: Vec<Card>,
    pub discs: usize,
    pub now: usize,
    pub stage: Stage,
    seed: usize,
    who: usize,
    pub step: Step,
    pub t: f32,
    /// Reloj de la diana.
    pub clock: f32,
    form: Vec<f32>,
    avatars: Vec<Entity>,
    looks: Vec<Look>,
    discs_e: Vec<Entity>,
    /// Los mismos, en la boca de Kiko.
    bites: Vec<Entity>,
    kiko: Entity,
    /// Luz que acompaña de noche a quien tira y luego a Kiko.
    beam: Entity,
    targets: [Entity; 2],
    balloons: Vec<Entity>,
    dots: Vec<Entity>,
    pub wind: Vec3,
    base: Vec2,
    angle: f32,
    pub need: f32,
    preview: Trace,
    seen: (f32, f32),
    power: f32,
    plan: Option<Toss>,
    shot: Option<Toss>,
    pub trace: Trace,
    pub chase: Chase,
    pops: Vec<(usize, f32)>,
    popped: usize,
    next: usize,
    from: Vec3,
    award: Award,
    /// Quién lleva Kiko en la boca.
    mouthful: Option<usize>,
    wet: bool,
    warned: bool,
    hurry: bool,
    side: f32,
    /// Toca repetir la atrapada, cuándo se repitió la última y si ya se graba a Kiko entero.
    replay: bool,
    last_replay: f32,
    prepared: bool,
}

impl Round {
    fn go(&mut self, s: Step) {
        (self.step, self.t) = (s, 0.0);
    }

    fn dir(&self) -> Vec2 {
        turn(self.base, self.angle)
    }

    pub fn center(&self, clock: f32) -> Vec3 {
        let p = self.stage.at(clock);
        p.with_y(self.meadow.height(p.xz()))
    }

    /// Adónde hay que tirar ahora para que llegue a la vez que la diana.
    pub fn lead(&self) -> Vec3 {
        self.center(self.clock + 0.55 + self.stage.spot.length() / 17.0)
    }

    fn read(&mut self, line: f32) {
        let to = self.lead();
        let best = solve(&self.meadow, Vec3::ZERO, SOFT, to, 1.1, self.wind);
        let straight = to.xz().normalize_or(Vec2::NEG_Y);
        self.base = straight.lerp(best.dir, line).normalize_or(straight);
        self.need = best.power;
        self.preview = toss(&self.meadow, Vec3::ZERO, &Toss { dir: self.dir(), ..best }, self.wind, false);
        self.seen = (self.t, self.angle);
    }

    fn framing(&self) -> (Vec3, Vec3, f32) {
        let d = self.dir();
        let (d, r) = (Vec3::new(d.x, 0.0, d.y), Vec3::new(-d.y, 0.0, d.x));
        (-d * 5.8 - r * 0.9 + Vec3::Y * 2.9, d * 9.0 + r * 0.6 - Vec3::Y * 0.1, 0.86)
    }

    fn spot(&self, i: usize, n: usize) -> Transform {
        if i == self.who {
            let d = self.dir();
            return Transform::from_rotation(Quat::from_rotation_y(d.x.atan2(d.y)));
        }
        // Los demás, a la izquierda, en filas de tres hacia delante.
        let k = (i + n - self.who) % n - 1;
        let p = Vec3::new(-2.6 - 1.05 * (k % 3) as f32 - 0.5 * (k / 3) as f32, 0.0, -0.9 - 1.7 * (k / 3) as f32 - 0.3 * (k % 3) as f32);
        let p = p.with_y(self.meadow.height(p.xz()));
        let to = Vec3::new(0.5, 0.0, -9.0) - p;
        Transform::from_translation(p).with_rotation(Quat::from_rotation_y(to.x.atan2(to.z)))
    }
}

#[derive(SystemParam)]
pub struct Stagecraft<'w> {
    rig: ResMut<'w, CameraRig>,
    crowd: ResMut<'w, crowd::Mood>,
    gaze: ResMut<'w, crowd::Gaze>,
    sky: ResMut<'w, sky::Mood>,
    lobby: Res<'w, Lobby>,
    replay: ResMut<'w, Replay>,
}

pub fn setup(mut kit: Kit, session: Res<Session>, game: Res<crate::play::Match>, progress: Res<Progress>, mut rig: ResMut<CameraRig>) {
    let kit = &mut kit;
    let root = fx::scene_root(kit);
    let n = session.len();
    let seed = if cfg!(test) { 3 } else { rand::random::<u16>() as usize };
    let discs = rules::discs(n);
    let meadow = Meadow(Frame::of(Sport::Disc));
    let looks: Vec<Look> = (0..n)
        .map(|i| Look::of(PLAYER_COLORS[i], if game.champion == Some(i) { crate::progress::skill::CHAMPION } else { progress.skill(&session.players[i].spec.id, Sport::Disc) }))
        .collect();
    let kiko = dog::spawn(kit, Transform::from_translation(HOME.with_y(meadow.height(HOME.xz()))).with_rotation(Quat::from_rotation_y(2.6)));
    kit.commands.entity(kiko).insert(Recorded);
    let mut kids = vec![kiko];
    let discs_e: Vec<Entity> = looks.iter().map(|l| gear::spawn(kit, Gear::Disc, *l, hidden())).collect();
    let bites: Vec<Entity> = looks.iter().map(|l| gear::spawn(kit, Gear::Disc, *l, hidden())).collect();
    for (e, l) in bites.iter().zip(&looks) {
        scene::shine(kit, *e, l.color);
    }
    for (e, l) in discs_e.iter().zip(&looks) {
        kit.commands.entity(*e).insert(Recorded);
        kids.push(*e);
        scene::shine(kit, *e, l.color);
        kids.push(gear::trail_like(kit, *e, Vec3::ZERO, lighten(l.color, 0.3).with_alpha(0.5), 0.08, 0.45));
    }
    let bitten = bites.clone();
    kit.commands.queue(move |w: &mut World| {
        if let Some(m) = w.get::<Dog>(kiko).map(|d| d.mouth) {
            for b in bitten {
                w.entity_mut(b).insert(ChildOf(m));
            }
        }
    });
    let targets = [false, true].map(|g| scene::target(kit, g));
    let balloons: Vec<Entity> = (0..4).map(|k| scene::balloon(kit, k)).collect();
    let (ball, white) = (kit.ball(), kit.paint(hex(0xffffff), true));
    let dots: Vec<Entity> = (0..DOTS).map(|_| kit.commands.spawn((Mesh3d(ball.clone()), MeshMaterial3d(white.clone()), hidden(), bevy::light::NotShadowCaster)).id()).collect();
    kids.extend(targets.iter().chain(&balloons).chain(&dots));
    for (x, z, a) in [(12.6f32, -7.0f32, -1.25f32), (-12.6, -22.0, 1.35)] {
        let p = Vec3::new(x, meadow.height(Vec2::new(x, z)), z);
        kids.push(crowd::stand(kit, Transform::from_translation(p).with_rotation(Quat::from_rotation_y(a)), 6.0, 2));
    }
    let beam = beam(kit);
    kids.push(beam);
    // De noche, cuatro farolas a cada lado del prado con guirnaldas de bombillas entre ellas.
    for side in [-1.0f32, 1.0] {
        let feet: Vec<Vec3> = [-2.5f32, -14.0, -25.5, -37.0].iter().map(|z| { let x = side * 10.5; Vec3::new(x, meadow.height(Vec2::new(x, *z)), *z) }).collect();
        kids.extend(feet.iter().map(|p| lantern(kit, *p, 1_100_000.0)));
        kids.push(scene::garland(kit, &feet.iter().map(|p| *p + Vec3::Y * 3.75).collect::<Vec<_>>()));
    }
    let stage = Stage::new(0, discs, |j| dice(j + seed * 977));
    let mut r = Round {
        meadow, cards: vec![Card::default(); n], discs, now: 0, stage, seed, who: 0, step: Step::Arrive, t: 0.0, clock: 0.0, form: vec![], avatars: vec![], looks,
        discs_e, bites, beam, kiko, targets, balloons, dots, wind: Vec3::ZERO, base: Vec2::NEG_Y, angle: 0.0, need: 0.5, preview: default(), seen: (0.0, 0.0), power: 0.0,
        plan: None, shot: None, trace: default(), chase: Chase { when: 9.0, at: Vec3::ZERO, how: Grab::Floor }, pops: vec![], popped: 0, next: 0, from: HOME, award: default(),
        mouthful: None, wet: false, warned: false, hurry: false, side: 1.0, replay: false, last_replay: -APART, prepared: false,
    };
    r.read(1.0);
    for i in 0..n {
        let at = r.spot(i, n);
        let e = fx::player(kit, &session, i, at, Anim::Idle);
        fx::name_over(kit, e, i, &session, 1.98);
        kit.commands.entity(e).insert(Recorded);
        r.avatars.push(e);
        kids.push(e);
    }
    gear::hold(kit, r.avatars[0], RIGHT, Gear::Disc, r.looks[0]);
    kit.adopt(root, &kids);
    let (eye, look, fov) = r.framing();
    rig.cut_to(eye, look, fov);
    kit.commands.insert_resource(r);
}

#[allow(clippy::too_many_arguments)]
pub fn play(mut kit: Kit, mut court: Court, mut r: ResMut<Round>, mut w: Stagecraft, mut actors: Actors, mut hound: Hound, mut props: Props, mut skip: Skip, bones: Query<&Children>) {
    let r = &mut *r;
    if !std::mem::replace(&mut r.prepared, true) {
        bones.iter_descendants(r.kiko).for_each(|e| { kit.commands.entity(e).insert(Recorded); });
    }
    let n = court.n();
    if r.form.is_empty() {
        r.form = (0..n).map(|i| if court.game.champion == Some(i) { 1.0 } else { (court.prowess(i) + gauss(0.0, 0.07)).clamp(0.2, 0.97) }).collect();
    }
    let pressed = skip.pressed();
    let bot = court.game.turn.is_some_and(|i| court.bot(i));
    r.hurry = bot && (r.hurry || pressed);
    // El vuelo va siempre a su ritmo; lo de alrededor, más ligero con mucha gente.
    let haste = if r.hurry { 2.4 } else if bot && matches!(r.step, Step::Walk | Step::Aim | Step::Show(_)) { [1.1, 1.3, 1.5, 1.7][(n / 2).min(3)] } else { 1.0 };
    let dt = court.dt() * haste;
    let moves = court.moves();
    r.t += dt;
    r.clock += dt;
    match r.step {
        Step::Arrive => {
            if r.t - dt <= 0.0 {
                arrive(&mut kit, &mut court, r, &mut w);
            }
            // Cuando ya se ha ido el «¡ya!» de la salida.
            if r.t >= 0.9 && r.t - dt < 0.9 {
                fx::shout(&mut kit.commands, "¡A por él, Kiko!", hex(0xff7a2e), 1.6);
                sfx(&mut kit.commands, Sfx::Bark);
            }
            if r.t > 3.4 || pressed && r.t > 0.4 {
                next(&mut kit, &mut court, r, &mut w, &mut actors);
            }
        }
        Step::Walk => {
            let here = actors.iter().find(|a| a.0.0 == r.who).is_none_or(|a| a.1.translation.xz().length() < 0.08);
            if here && r.t > 0.3 || r.t > 2.4 {
                r.go(Step::Aim);
            }
        }
        Step::Aim => aim(&mut kit, &mut court, r, &mut w, &mut actors, &moves, dt),
        Step::Throw(wait) => {
            if r.t >= wait {
                launch(&mut kit, &mut court, r);
            }
        }
        Step::Fly => fly(&mut kit, &mut court, r, &mut w, &mut actors),
        Step::Show(wait) => {
            // La cámara baja con Kiko, y lo deja por debajo del rótulo.
            if let Ok((t, _)) = hound.get(r.kiko) {
                let eye = w.rig.eye;
                w.rig.speed = 3.0;
                w.rig.aim(eye, t.translation + Vec3::Y * 1.0, 0.72);
            }
            if r.replay && r.t > wait.min(0.95) {
                again(r, &court, &mut w);
            } else if r.t > wait {
                if r.now + 1 == r.discs && r.who + 1 == n {
                    finale(&mut kit, &mut court, r, &mut w, &mut actors);
                } else {
                    r.who += 1;
                    if r.who == n {
                        r.who = 0;
                        r.now += 1;
                        r.stage = Stage::new(r.now, r.discs, |j| dice(j + r.seed * 977));
                        new_stage(&mut kit, r, &mut w);
                    }
                    next(&mut kit, &mut court, r, &mut w, &mut actors);
                }
            }
        }
        Step::Finale => {
            if r.t > 3.0 {
                court.finish(reports(&r.cards));
            }
        }
    }
    stroll(r, &court, &mut actors, dt);
    run(&mut kit, r, &mut hound, dt);
    show(r, &court, &w.rig, &mut props);
    board(&mut court, r);
}

fn arrive(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft) {
    r.wind = breeze(court.level());
    let c = r.center(0.0);
    let end = r.framing();
    w.rig.fly(vec![
        (HOME + Vec3::new(-1.0, 0.75, -2.6), HOME + Vec3::Y * 0.55, 0.62),
        (HOME + Vec3::new(-2.6, 1.3, -4.6), HOME + Vec3::Y * 0.5, 0.72),
        (c + Vec3::new(5.0, 4.5, 8.0), c + Vec3::Y * 1.0, 0.85),
        end,
    ], 3.3);
    let c = &mut kit.commands;
    sfx(c, Sfx::Bark);
    for i in 0..court.n() {
        court.watch(i, format!("{} discos por persona", r.discs), "Kiko ya está listo. Mira la tele.");
    }
}

fn breeze(level: Difficulty) -> Vec3 {
    let a = rand::random::<f32>() * std::f32::consts::TAU;
    Vec3::new(a.cos(), 0.0, a.sin()) * level.pick(0.8, 2.0, 3.4) * rand::random::<f32>()
}

fn new_stage(kit: &mut Kit, r: &mut Round, w: &mut Stagecraft) {
    let c = &mut kit.commands;
    if r.stage.gold {
        fx::shout(c, "Última: vale doble", hex(0xffb300), 1.6);
        sfx(c, Sfx::Fanfare);
        w.sky.want = if w.lobby.daytime == Daytime::Day { sky::Look::SUNSET } else { sky::Look::NIGHT };
    } else if r.stage.sway.0 > 0.0 && r.now < 6 {
        fx::shout(c, "¡Se mueve!", hex(0x2bb8c4), 1.2);
    }
}

fn next(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Actors) {
    let n = court.n();
    court.begin_turn(r.who);
    r.hurry &= court.bot(r.who);
    (r.plan, r.shot, r.power, r.warned, r.angle, r.popped, r.next) = (None, None, 0.0, false, 0.0, 0, 0);
    r.wind = r.wind * 0.6 + breeze(court.level()) * 0.5;
    r.read(line(court, r.who));
    r.side = if dice(r.now * 31 + r.who * 7 + r.seed) > 0.5 { 1.0 } else { -1.0 };
    let (eye, look, fov) = r.framing();
    if r.step == Step::Arrive {
        w.rig.aim(eye, look, fov);
    } else {
        w.rig.cut_to(eye, look, fov);
        for (a, mut t, mut anim) in actors.iter_mut() {
            *t = r.spot(a.0, n);
            if a.0 == r.who {
                let back = t.rotation * Vec3::new(0.9, 0.0, -1.0);
                t.translation += back;
            }
            anim.relax();
        }
    }
    gear::drop_all(&mut kit.commands, r.avatars[r.who]);
    gear::hold(kit, r.avatars[r.who], RIGHT, Gear::Disc, r.looks[r.who]);
    r.go(Step::Walk);
}

fn stroll(r: &Round, court: &Court, actors: &mut Actors, dt: f32) {
    if matches!(r.step, Step::Finale) {
        return;
    }
    let n = court.n();
    let what = if r.step == Step::Fly { r.trace.at(r.t) } else { HOME + Vec3::Y * 0.5 };
    for (a, mut t, mut anim) in actors.iter_mut() {
        let mine = a.0 == r.who;
        if mine && matches!(r.step, Step::Fly | Step::Show(_) | Step::Throw(_)) {
            if r.step == Step::Fly && r.t > 0.5 {
                anim.play(Anim::Watch);
                anim.look = Some(Target::World(what));
            }
            continue;
        }
        let goal = r.spot(a.0, n);
        let d = goal.translation - t.translation;
        let far = d.length();
        if far > 0.02 {
            t.translation += d * (PACE * dt / far).min(1.0);
        }
        let face = if far > 0.7 { Quat::from_rotation_y(d.x.atan2(d.z)) } else { goal.rotation };
        t.rotation = t.rotation.slerp(face, 1.0 - (-10.0 * dt).exp());
        if mine {
            anim.look = None;
            anim.play(if r.step == Step::Arrive { Anim::Wave } else { Anim::DiscReady });
        } else {
            anim.look = Some(Target::World(what));
            if !matches!(r.step, Step::Show(_)) {
                anim.play([Anim::Idle, Anim::Watch, Anim::ArmsCrossed, Anim::Hips][(a.0 + r.now) % 4]);
            }
        }
    }
}

/// Cuánto cuenta ya la línea de tiro con el viento: en difícil, eso es cosa de cada uno.
fn line(court: &Court, i: usize) -> f32 {
    court.ease(i, 1.0, 0.6, 0.15).min(1.0)
}

/// Del gesto al lanzamiento; `aid`, de 0 a 1, lo que se corrige.
fn shoot(r: &Round, g: Swing, source: Source, aid: f32) -> Toss {
    let side = match source {
        Source::Keys => 0.0,
        Source::Touch => firm(g.side) * 0.50,
        Source::Sensors => g.side * 0.34,
    } * (1.0 - 0.5 * aid);
    let off = (g.power - r.need) / r.need.max(0.2);
    let near = (1.0 - (off.abs() / 0.5).powi(2)).max(0.0);
    Toss {
        mold: SOFT,
        dir: turn(r.dir(), side),
        power: (g.power + (r.need - g.power) * near * aid).clamp(0.02, 1.15),
        bank: g.spin * (1.0 - 0.5 * aid),
        // Muy alto cuenta siempre: es el secreto de Kiko.
        loft: flight::slope(Vec3::ZERO, r.lead()) + 0.20 * ((g.lift - 0.35) / 0.65).clamp(0.0, 1.0),
    }
}

fn aim(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Actors, moves: &[(usize, Act)], dt: f32) {
    let i = r.who;
    if !court.ready() {
        r.t = 0.0;
        r.seen.0 = -1.0;
        return;
    }
    let mut fire: Option<(Toss, f32)> = None;
    if court.bot(i) {
        if r.plan.is_none() {
            let best = solve(&r.meadow, Vec3::ZERO, SOFT, r.center(r.clock + 0.9 + 0.55 + r.stage.spot.length() / 17.0), 1.1, r.wind);
            let (a, p, b) = rules::slack(r.form[i]);
            r.plan = Some(Toss { dir: turn(best.dir, gauss(0.0, a.to_radians())), power: (best.power * (1.0 + gauss(0.0, p))).clamp(0.05, 1.1), bank: gauss(0.0, b), ..best });
        }
        let Some(plan) = r.plan else { return };
        let want = r.base.perp_dot(plan.dir).atan2(r.base.dot(plan.dir));
        r.angle += (want - r.angle) * (1.0 - (-7.0 * dt).exp());
        r.power = plan.power * smooth(0.25, 0.85, r.t);
        if r.t > 0.9 {
            fire = Some((plan, 0.17));
        }
    } else {
        let c = *court.control(i);
        let (warn, limit) = court.limits(i, WARN, LIMIT);
        if c.source == Source::Keys {
            r.angle = (r.angle + c.lean.x * dt * 0.40).clamp(-0.8, 0.8);
        }
        let busy = c.grip || c.draw > 0.1 && c.source != Source::Sensors;
        r.power = c.draw;
        for act in moves.iter().filter(|m| m.0 == i).map(|m| m.1) {
            match act {
                Act::Grab => sfx_with(&mut kit.commands, Sfx::Bark, 0.5, 1.15),
                Act::Throw(g) if fire.is_none() => fire = Some((shoot(r, g, c.source, court.ease(i, 0.85, 0.5, 0.15).min(1.0)), if c.source == Source::Sensors { 0.06 } else { 0.15 })),
                _ => {}
            }
        }
        if fire.is_none() && (r.t > limit && !busy || r.t > limit + 5.0) {
            fire = Some((shoot(r, Swing { power: r.need * 0.7, side: 0.0, lift: 0.0, spin: 0.0, ago: 0.0 }, Source::Keys, 0.0), 0.17));
        }
        if r.t > warn && !r.warned && !busy {
            r.warned = true;
            court.buzz(i, Haptic::Turn);
            sfx(&mut kit.commands, Sfx::Tick);
        }
        let hint = if r.warned { "Se acaba el tiempo" } else { court.say(i, "Inclina para curvarlo", "Curva el trazo y girará") };
        court.pad(i, "¡Te toca!", court.say(i, "Gesto plano y suelta", "Desliza hacia arriba"), true, Pad::new(Gesture::Disc).grip("Coger el disco").hint(hint));
        if r.t - r.seen.0 > if r.stage.sway.0 > 0.0 { 0.12 } else { 0.5 } || (r.angle - r.seen.1).abs() > 0.01 && r.t - r.seen.0 > 0.08 {
            r.read(line(court, r.who));
        }
    }
    let (eye, look, fov) = r.framing();
    w.rig.speed = 3.2;
    w.rig.aim(eye, look, fov);
    for (_, _, mut anim) in actors.iter_mut().filter(|a| a.0.0 == i) {
        if let Some((_, wait)) = fire {
            anim.strike(Action::DiscThrow, wait);
        } else if r.power > 0.02 {
            anim.wind(Action::DiscThrow, r.power);
        } else {
            anim.unwind();
        }
    }
    if let Some((s, wait)) = fire {
        r.power = s.power;
        r.shot = Some(s);
        r.go(Step::Throw(wait));
    }
}

fn launch(kit: &mut Kit, court: &mut Court, r: &mut Round) {
    let Some(s) = r.shot.take() else { return };
    let i = r.who;
    r.trace = toss(&r.meadow, Vec3::ZERO, &s, r.wind, false);
    let clock = r.clock;
    r.chase = rules::chase(&r.trace, |t| r.stage.at(clock + t), |p| r.meadow.height(p));
    let mut t = r.trace.clone();
    t.path.truncate((r.chase.when * 60.0) as usize + 1);
    r.pops = rules::pops(&t, &r.stage.balloons);
    r.award = rules::award(&r.chase, r.chase.at.xz().distance(r.stage.at(clock + r.chase.when).xz()), r.pops.len(), r.stage.gold);
    r.from = HOME;
    r.wet = r.chase.at.xz().distance(PUDDLE.0.xz()) < PUDDLE.1 + 0.6;
    gear::drop_all(&mut kit.commands, r.avatars[i]);
    sfx_with(&mut kit.commands, Sfx::Whoosh, 0.6 + 0.4 * s.power.min(1.0), 1.05);
    court.buzz(i, Haptic::Hit);
    r.go(Step::Fly);
}

/// Segundos de salto y altura de las patas en lo más alto.
fn leap(r: &Round) -> (f32, f32) {
    let up = (r.chase.at.y - r.meadow.height(r.chase.at.xz()) - MOUTH.x).max(0.0);
    match r.chase.how {
        Grab::Super => (1.05, up),
        Grab::Air if up > 0.12 => (0.42 + 0.22 * up, up),
        _ => (0.0, 0.0),
    }
}

fn fly(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Actors) {
    let (t, end) = (r.t, r.chase.when);
    let now = r.trace.at(t);
    w.gaze.0 = Some(now);
    while r.popped < r.pops.len() && r.pops[r.popped].1 <= t {
        let b = r.stage.balloons[r.pops[r.popped].0];
        r.popped += 1;
        sfx(&mut kit.commands, Sfx::Burst);
        fx::burst(kit, b, hex(0xffc42e), 16, 0.07, 3.2);
        fx::pop_text(kit, b + Vec3::Y * 0.6, &format!("+{}", rules::POP), 44.0, hex(0x8b5cf0), 1.0);
        w.crowd.cheer(0.25);
    }
    while let Some(&(at, e)) = r.trace.events.get(r.next).filter(|e| e.0 <= t) {
        r.next += 1;
        if let Event::Bounce(..) = e {
            sfx_with(&mut kit.commands, Sfx::Bounce, 0.4, 0.7);
            fx::burst(kit, r.trace.at(at), hex(0x6fb845), 8, 0.05, 1.6);
        }
    }
    // Detrás del disco y, al llegar, de lado para ver el salto.
    let c = r.chase.at;
    if end - t < 0.85 && end > 1.0 {
        let d = c.with_y(0.0).normalize_or(Vec3::NEG_Z);
        let side = Vec3::new(-d.z, 0.0, d.x) * r.side;
        let eye = c.with_y(r.meadow.height(c.xz())) + side * 4.6 + d * 2.6 + Vec3::Y * 1.0;
        let look = c.lerp(now, 0.35).with_y((c.y * 0.6 + 0.35).max(0.7));
        if end - t + court.dt() >= 0.85 {
            w.rig.cut_to(eye, look, 0.80);
        } else {
            w.rig.speed = 4.0;
            w.rig.aim(eye, look, 0.72);
        }
    } else if t > 0.25 && end - t >= 0.85 {
        let d = r.trace.velocity(t).with_y(0.0).normalize_or(Vec3::NEG_Z);
        let mut eye = now - d * 6.0 + Vec3::new(-d.z, 0.0, d.x) * 1.4 + Vec3::Y * 1.2;
        eye.y = eye.y.max(r.meadow.height(eye.xz()) + 1.3);
        w.rig.speed = 2.6;
        w.rig.aim(eye, now + d * 4.0 - Vec3::Y * 0.4, 0.86);
    }
    if t >= end {
        caught(kit, court, r, w, actors);
    }
}

fn caught(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Actors) {
    let (i, a, at) = (r.who, r.award, r.chase.at);
    r.mouthful = Some(i);
    r.cards[i].add(a);
    court.stat(i, "catches", a.caught as u32 as f32);
    court.best(i, "centers_row", r.cards[i].row as f32);
    let up = at + Vec3::Y * 0.9;
    let c = &mut kit.commands;
    let mut wait: f32 = if court.bot(i) { 1.25 } else { 1.7 };
    let color = if a.center { hex(0xff5f4a) } else if a.points >= 50 { hex(0x1fa9b8) } else { hex(0x5b6b88) };
    match r.chase.how {
        Grab::Super => {
            court.stat(i, "super_jump", 1.0);
            fx::shout(c, "¡Supersalto!", hex(0xffb300), 1.6);
            sfx(c, Sfx::Catch);
            sfx(c, Sfx::Fanfare);
            sfx(c, Sfx::Cheer);
            w.crowd.cheer(1.0);
            fx::sparks(kit, at, Vec3::Y, hex(0xffe27a), 1.0);
            fx::hooray(kit, up);
            fx::slow_mo(kit, 0.35, 0.8);
            wait = 2.4;
        }
        Grab::Air => {
            sfx(c, Sfx::Catch);
            if a.center {
                sfx(c, Sfx::Good);
                sfx_with(c, Sfx::Cheer, 0.6, 1.0);
                w.crowd.cheer(0.7);
                fx::petals(kit, up, 18);
                fx::slow_mo(kit, 0.45, 0.35);
                let row = r.cards[i].row;
                if row >= 3 {
                    fx::shout(&mut kit.commands, &format!("{row} centros seguidos"), hex(0xff5f4a), 1.3);
                }
            } else {
                sfx_with(c, Sfx::Clap, 0.5, 1.0);
                w.crowd.cheer(0.3);
            }
        }
        Grab::Floor => {
            sfx_with(c, Sfx::Aww, 0.5, 1.0);
            w.crowd.sigh();
        }
    }
    fx::pop_text(kit, up, &format!("+{}", a.points), if a.center { 72.0 } else { 56.0 }, color, wait.min(1.6));
    if r.wet {
        sfx(&mut kit.commands, Sfx::Splash);
        fx::splash(kit, PUDDLE.0.with_y(r.meadow.height(PUDDLE.0.xz())) + Vec3::Y * 0.1);
        wait += 0.6;
    }
    court.buzz(i, if a.caught { Haptic::Good } else { Haptic::Bad });
    for (who, _, mut anim) in actors.iter_mut() {
        anim.unwind();
        anim.look = None;
        anim.play(match (who.0 == i, a.caught) {
            (true, true) if a.points >= 70 => joy(i + r.now),
            (true, true) => Anim::Clap,
            (true, false) => woe(i + r.now),
            (false, true) => [Anim::Clap, Anim::Cheer][(who.0 + r.now) % 2],
            _ => Anim::Idle,
        });
    }
    // Las buenas de verdad, de vez en cuando: un supersalto o un centro en el aire.
    r.replay = !r.hurry && (r.chase.how == Grab::Super || a.center && r.chase.how == Grab::Air && at.y > 1.5) && court.t() > r.last_replay + APART;
    r.go(Step::Show(wait));
}

/// La atrapada otra vez, desde el otro lado y a ras de hierba.
fn again(r: &mut Round, court: &Court, w: &mut Stagecraft) {
    (r.replay, r.last_replay) = (false, court.t());
    let c = r.chase.at;
    let d = c.with_y(0.0).normalize_or(Vec3::NEG_Z);
    let side = Vec3::new(-d.z, 0.0, d.x) * -r.side;
    let eye = (c + side * 3.9 - d * 1.6).with_y(0.0);
    let eye = eye.with_y(r.meadow.height(eye.xz()) + 0.65);
    w.replay.start(1.75, 0.65, (eye, (c - d * 0.5).with_y(c.y * 0.55 + 0.35), 0.80), &mut w.rig);
}

/// Lo que hace Kiko en cada momento.
fn run(kit: &mut Kit, r: &mut Round, hound: &mut Hound, dt: f32) {
    let Ok((mut t, mut d)) = hound.get_mut(r.kiko) else { return };
    let ground = |p: Vec3| p.with_y(r.meadow.height(p.xz()));
    let face = |t: &mut Transform, to: Vec3, k: f32| {
        let v = (to - t.translation).with_y(0.0);
        if v.length() > 0.05 {
            t.rotation = t.rotation.slerp(Quat::from_rotation_y(v.x.atan2(v.z)), 1.0 - (-k * dt).exp());
        }
    };
    match r.step {
        Step::Arrive | Step::Walk | Step::Aim | Step::Throw(_) => {
            // Viene al trote con el disco, lo suelta y espera a su manera.
            if r.step == Step::Walk && r.t <= dt * 1.5 {
                if r.mouthful.is_some() {
                    t.translation = ground(HOME + Vec3::new(1.6, 0.0, -7.5));
                }
                (d.leap, d.open) = (None, 0.0);
            }
            let v = (HOME - t.translation).with_y(0.0);
            if v.length() > 0.08 {
                face(&mut t, HOME, 14.0);
                let p = t.translation + v.clamp_length_max(6.5 * dt);
                t.translation = ground(p);
                d.play(Trick::Stand);
                d.joy = 0.8;
                return;
            }
            r.mouthful = None;
            face(&mut t, Vec3::ZERO + Vec3::Y, 7.0);
            d.look = Some(Vec3::new(0.0, 1.15, 0.2));
            d.joy = if r.power > 0.05 { 1.0 } else { 0.6 };
            d.play(match r.t {
                _ if r.step == Step::Arrive => Trick::Sit,
                _ if r.power > 0.05 => Trick::Bow,
                x if x > 9.0 => Trick::Lie,
                x if x > 3.5 => Trick::Sit,
                _ => Trick::Bow,
            });
        }
        Step::Fly => {
            if r.t <= dt * 0.5 {
                r.from = t.translation;
            }
            let (when, c) = (r.chase.when, r.chase.at);
            let flat = (c - r.from).with_y(0.0);
            let way = flat.normalize_or(Vec3::NEG_Z);
            let goal = r.from + flat - way * MOUTH.y;
            let (air, top) = leap(r);
            // Llega justo a tiempo: arranca, coge ritmo y salta sin frenar.
            let u = ((r.t - 0.16) / (when - 0.16).max(0.1)).clamp(0.0, 1.0);
            let p = r.from.lerp(goal, u.powf(1.12));
            let mut at = ground(p);
            if air > 0.0 && when - r.t < air / 2.0 {
                let k = 0.5 - (when - r.t) / air;
                at.y += top * 4.0 * k * (1.0 - k);
                d.leap = Some(k);
            }
            face(&mut t, r.from + flat + way * 3.0, 12.0);
            t.translation = at;
            d.play(Trick::Stand);
            d.look = Some(r.trace.at(r.t));
            d.open = smooth(0.35, 0.08, when - r.t);
            if r.t % 0.16 < dt && d.leap.is_none() && r.t > 0.3 {
                fx::dust(kit, at, hex(0xa9cf7a), 0.35);
            }
        }
        Step::Show(_) => {
            d.open = 0.0;
            d.joy = 1.0;
            let (air, top) = leap(r);
            let way = (r.chase.at - r.from).with_y(0.0).normalize_or(Vec3::NEG_Z);
            if air > 0.0 && r.t < air / 2.0 {
                // Cae con el impulso que llevaba; en el supersalto, con voltereta.
                let k = 0.5 + r.t / air;
                let p = t.translation + way * 4.5 * dt * (1.0 - r.t);
                t.translation = ground(p) + Vec3::Y * top * 4.0 * k * (1.0 - k);
                d.leap = Some(k);
                if r.chase.how == Grab::Super {
                    let spin = smooth(0.5, 0.97, k) * std::f32::consts::TAU;
                    t.rotation = Quat::from_rotation_y(way.x.atan2(way.z)) * Quat::from_rotation_x(-spin);
                }
                return;
            }
            if d.leap.take().is_some() {
                t.translation = ground(t.translation);
                fx::dust(kit, t.translation, hex(0xa9cf7a), 0.8);
                t.rotation = Quat::from_rotation_y(way.x.atan2(way.z));
            }
            d.look = None;
            let after = r.t - air / 2.0;
            if r.wet && after < 1.1 {
                d.play(Trick::Shake);
                if r.t % 0.12 < dt {
                    fx::drops(kit, t.translation + Vec3::Y * 0.5, Vec3::Y, 0.35);
                }
            } else {
                // Vuelve orgulloso con el disco.
                face(&mut t, HOME, 6.0);
                let v = (HOME - t.translation).with_y(0.0);
                let p = t.translation + v.clamp_length_max(smooth(0.1, 0.7, after) * 7.5 * dt);
                t.translation = ground(p);
                d.play(Trick::Stand);
            }
        }
        Step::Finale => {
            d.joy = 1.0;
            d.look = None;
            (d.leap, d.open) = (None, 0.0);
            d.play(if r.t < 1.3 { Trick::Sit } else { Trick::Bow });
        }
    }
}

/// Nombres a la vista: el de quien tira, y los de todos al presentar y al final.
pub fn names(r: Option<Res<Round>>, mut labels: Query<&mut WorldLabel>) {
    if let Some(r) = r {
        name_only(&mut labels, &r.avatars, (!matches!(r.step, Step::Arrive | Step::Finale)).then_some(r.who));
    }
}

/// Con los mismos puntos, gana quien más haya hecho coger al vuelo.
fn reports(cards: &[Card]) -> Vec<Report> {
    let marks: Vec<Option<f32>> = cards.iter().map(|c| Some(c.points as f32)).collect();
    let mut v = rank(&marks, false, |i| if cards.len() < 5 { format!("{} puntos, {} al vuelo", cards[i].points, cards[i].catches) } else { format!("{} puntos", cards[i].points) });
    untie(&mut v, |i| cards[i].catches, |i| format!("desempata con {} al vuelo", cards[i].catches));
    v
}

fn finale(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Actors) {
    let n = court.n();
    court.game.turn = None;
    court.hud.turn = None;
    r.mouthful = None;
    let top = r.cards.iter().map(|c| c.points).max().unwrap_or(0);
    let low = r.cards.iter().map(|c| c.points).min().unwrap_or(0);
    let won = leaders(&reports(&r.cards));
    court.hail(won.clone());
    let c = &mut kit.commands;
    if n == 1 { fx::shout(c, &format!("{top} puntos"), PLAYER_COLORS[0], 2.8) }
    [Sfx::Fanfare, Sfx::Cheer, Sfx::Bark].into_iter().for_each(|s| sfx(c, s));
    w.crowd.cheer(1.0);
    let kiko = r.kiko;
    let mid = Vec3::new(0.0, 0.0, -3.0);
    let at = mid.with_y(r.meadow.height(mid.xz()));
    c.queue(move |world: &mut World| {
        if let Some(mut t) = world.get_mut::<Transform>(kiko) {
            *t = Transform::from_translation(at + Vec3::Z * 1.25);
        }
    });
    let mut hats = vec![];
    for (a, mut t, mut anim) in actors.iter_mut() {
        let x = (a.0 as f32 - (n as f32 - 1.0) / 2.0) * 0.95;
        let p = mid + Vec3::new(x, 0.0, if n == 1 { 0.3 } else { -0.35 * (a.0 % 2) as f32 });
        *t = Transform::from_translation(p.with_y(r.meadow.height(p.xz())));
        anim.relax();
        anim.look = None;
        let mine = r.cards[a.0].points;
        anim.play(if won.contains(&a.0) { joy(a.0) } else if mine == low { woe(a.0) } else { Anim::Clap });
        if won.contains(&a.0) {
            hats.push(t.translation + Vec3::Y * 2.4);
        }
    }
    hats.into_iter().for_each(|p| fx::hooray(kit, p));
    // Enteros entre el rótulo y las tarjetas.
    let far = 8.2 + 0.26 * n as f32;
    let look = at + Vec3::Y * 0.226 * far;
    w.rig.fly(vec![(at + Vec3::new(1.2, 2.8, far + 1.0), look, 0.76), (at + Vec3::new(0.0, 1.5, far), look, 0.66)], 2.8);
    r.go(Step::Finale);
}

fn show(r: &mut Round, court: &Court, rig: &CameraRig, props: &mut Props) {
    let mut set = |e: Entity, t: Transform| {
        if let Ok(mut q) = props.get_mut(e) {
            *q = t;
        }
    };
    for (i, e) in r.discs_e.iter().enumerate() {
        let on = r.step == Step::Fly && i == r.who;
        set(*e, if on {
            let q = Quat::from_rotation_arc(Vec3::Y, r.trace.up_at(r.t)) * Quat::from_rotation_y(-r.t * 30.0);
            Transform::from_translation(r.trace.at(r.t)).with_rotation(q).with_scale(Vec3::splat(1.0 + (SHOWN - 1.0) * (r.t / 0.25).min(1.0)))
        } else {
            hidden()
        });
    }
    for (i, e) in r.bites.iter().enumerate() {
        set(*e, if r.mouthful == Some(i) { Transform::from_scale(Vec3::splat(1.25)) } else { hidden() });
    }
    let c = r.center(r.clock);
    let lie = Quat::from_rotation_arc(Vec3::Y, r.meadow.normal(c.xz()));
    for (k, e) in r.targets.iter().enumerate() {
        let on = r.stage.gold == (k == 1) && r.step != Step::Finale;
        set(*e, if on { Transform::from_translation(c).with_rotation(lie) } else { hidden() });
    }
    for (k, e) in r.balloons.iter().enumerate() {
        let gone = matches!(r.step, Step::Fly | Step::Show(_)) && r.pops[..r.popped.min(r.pops.len())].iter().any(|p| p.0 == k);
        set(*e, match r.stage.balloons.get(k).filter(|_| !gone && r.step != Step::Finale) {
            Some(b) => Transform::from_translation(*b + Vec3::Y * 0.05 * (r.clock * 1.7 + k as f32).sin()),
            None => hidden(),
        });
    }
    // De noche, el foco va con Kiko en cuanto sale corriendo.
    let star = match r.step {
        Step::Fly => Some(r.trace.at(r.t).lerp(r.chase.at, 0.5)),
        Step::Show(_) => Some(r.chase.at),
        _ => None,
    };
    set(r.beam, match star {
        Some(p) => Transform::from_translation(p + (rig.eye - p).with_y(0.0).clamp_length_max(3.2) + Vec3::Y * 4.2),
        None => follow(rig),
    });
    let line = r.step == Step::Aim && !court.bot(r.who) && !r.preview.path.is_empty();
    let reach = court.ease(r.who, 1.0, 0.55, 0.28).min(1.0) * r.preview.air;
    let march = (court.t() * 0.9).fract();
    for (k, e) in r.dots.iter().enumerate() {
        let s = (k as f32 + march) / DOTS as f32;
        let size = (0.05 + 0.09 * s) * smooth(0.0, 0.08, s) * smooth(1.0, 0.9, s);
        set(*e, if line { Transform::from_translation(r.preview.at(s * reach)).with_scale(Vec3::splat(size.max(1e-3))) } else { hidden() });
    }
}

fn board(court: &mut Court, r: &Round) {
    for i in 0..court.n() {
        court.hud.scores[i] = r.cards[i].points.to_string();
        court.hud.notes[i] = match r.cards[i].row {
            0 | 1 => String::new(),
            k => format!("{k} centros"),
        };
    }
    if matches!(r.step, Step::Arrive | Step::Finale) {
        ["discos", "viento", "fuerza", "diana"].into_iter().for_each(|k| court.hud.drop(k));
        court.hud.hint.clear();
        return;
    }
    court.hud.pin("discos", 0, None, Corner::TopLeft, Piece::Fact(if r.stage.gold { "Vale doble".into() } else { "Disco".into() }, format!("{} de {}", r.now + 1, r.discs)));
    court.hud.pin("diana", 0, None, Corner::TopLeft, Piece::Fact("Diana".into(), format!("{:.0} m", r.stage.spot.length())));
    let d = r.dir();
    let (ahead, right) = (r.wind.xz().dot(d), d.perp_dot(r.wind.xz()));
    court.hud.put("viento", 0, Rect::new(930.0, 12.0, 1098.0, 84.0), Piece::Wind { angle: (right.atan2(ahead) * 12.0).round() / 12.0, speed: (r.wind.length() * 10.0).round() / 10.0 });
    if matches!(r.step, Step::Aim | Step::Throw(_)) || r.step == Step::Fly && r.t < 0.6 {
        let wide = court.ease(r.who, 0.09, 0.06, 0.04);
        let need = r.need.clamp(0.05, 1.0);
        let color = if r.power > 1.0 { hex(0xe5484d) } else if (r.power - r.need).abs() < wide { hex(0x2fbf62) } else { hex(0xff9d2e) };
        let sweet = Some(((need - wide).max(0.0), (need + wide).min(1.0)));
        court.hud.put("fuerza", 0, Rect::new(1172.0, 336.0, 1264.0, 616.0), Piece::Power(Gauge { label: "Fuerza".into(), value: (r.power * 60.0).round() / 60.0, color, sweet }));
    } else {
        court.hud.drop("fuerza");
    }
    let bot = court.bot(r.who);
    let last = r.now + 1 == r.discs && r.who + 1 == court.n() && court.n() > 1;
    let best = (0..court.n()).filter(|k| *k != r.who).map(|k| r.cards[k].points).max().unwrap_or(0);
    court.hud.hint = match r.step {
        Step::Aim if last && best >= r.cards[r.who].points => format!("Con {} puntos, gana", best - r.cards[r.who].points + 1),
        Step::Aim if last => "¡Va ganando!".into(),
        Step::Aim if !bot && r.warned => "¡Se acaba el tiempo!".into(),
        Step::Aim if !bot && r.now == 0 && r.power < 0.05 => "Kiko lo coge en la diana si se lo pones fácil".into(),
        Step::Aim | Step::Fly if bot && r.now == 0 && !court.people().is_empty() && !r.hurry => "Pulsa una tecla para ir más deprisa".into(),
        _ => String::new(),
    };
}
