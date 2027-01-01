//! Concurso de triples: cinco carros, veinticinco balones y un minuto. Por turnos.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::feel::{self, Shot, Verdict};
use super::physics::{Ball, HOOP, R, Touch, ease};
use super::rules::{self, BALLS, CARTS, Card, EACH, EXTRA_CART, EXTRA_SECONDS, Marks, SECONDS};
use super::scene::{self, Digit, Net};
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::anim::{joy, woe};
use crate::avatar::{Action, Anim, AvatarAnim, AvatarParts, Limb, Target};
use crate::gear::{self, LEFT, Look, Piece, RIGHT};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Source, Swing};
use crate::network::{Haptic, Pad};
use crate::play::crowd::{Gaze, Mood};
use crate::play::hud::{Corner, Gauge, Piece as Plate};
use crate::play::intro::Skip;
use crate::play::replay::{APART, Recorded, Replay};
use crate::play::{Actor, Court, Report, fx, gauss};
use crate::state::*;
use crate::ui::scenery::CameraRig;
use crate::ui::world::WorldLabel;

/// Segundos sin hacer nada antes del aviso y antes de que tire solo.
const WARN: f32 = 9.0;
const LIMIT: f32 = 15.0;
/// Distancia al aro de quien tira, y por dónde corre de carro a carro.
const RANGE: f32 = 6.98;
const DETOUR: f32 = 1.15;
/// Lo que tarda en ir al carro siguiente.
const RUN: f32 = 1.15;
/// De la mano al aire.
const FLICK: f32 = 0.24;
/// Balones que caben en el resumen de la racha.
const REEL: usize = 7;

/// Grados de cada puesto alrededor del aro: de esquina a esquina.
fn angle(cart: usize) -> f32 {
    [82.0f32, 45.0, 0.0, -45.0, -82.0][cart.min(CARTS - 1)].to_radians()
}

fn on_arc(a: f32, r: f32) -> Vec3 {
    Vec3::new(a.sin() * r, 0.0, HOOP.z + a.cos() * r)
}

fn spot(cart: usize) -> Vec3 {
    on_arc(angle(cart), RANGE)
}

/// Giro para que un avatar, que mira a +Z, mire hacia `d`.
fn facing(d: Vec3) -> Quat {
    Quat::from_rotation_y(d.x.atan2(d.z))
}

/// Dónde está el carro: a la derecha de quien tira, a lo largo de su tiro.
fn cart_at(cart: usize) -> Transform {
    let p = spot(cart);
    let f = (HOOP - p).with_y(0.0).normalize();
    Transform::from_translation(p + f.cross(Vec3::Y) * 0.74 + f * 0.12).looking_to(f, Vec3::Y)
}

/// Sitio de un balón en su carro. El dorado, el último, es el más cercano al aro.
fn shelf(ball: usize) -> Vec3 {
    let j = (ball % EACH) as f32 - 2.0;
    cart_at(ball / EACH).transform_point(Vec3::new(0.0, scene::TOP + 0.03, -j * scene::PITCH))
}

/// Sitio de quien espera: tras la línea de fondo, a los lados de la canasta y lejos de
/// las esquinas, donde taparían a quien tira.
fn bench(k: usize) -> Transform {
    let s = if k.is_multiple_of(2) { -1.0 } else { 1.0 };
    let at = Vec3::new(s * (1.75 + 0.82 * (k / 2) as f32), 0.0, -14.72);
    Transform::from_translation(at).with_rotation(facing(Vec3::new(-at.x * 0.6, 0.0, 9.0)))
}

/// Cámara por detrás de quien tira y corrida hacia el centro: tirador y aro grandes, de cintura para
/// arriba por encima de las tarjetas, y aire para ver el balón en lo más alto. Un encuadre por
/// carro: hacia qué lado se pone (del ángulo del carro), metros por detrás, altura, cuánto mira
/// hacia el aro, a qué altura, y ángulo. Entre dos carros, de uno a otro.
fn behind(a: f32) -> (Vec3, Vec3, f32) {
    const SHOTS: [[f32; 6]; CARTS] = [[0.45, 4.4, 2.4, 0.30, 2.1, 0.68], [0.50, 5.4, 2.1, 0.32, 2.0, 0.70], [0.55, 4.4, 2.0, 0.40, 1.8, 0.86], [0.60, 5.4, 1.8, 0.30, 2.0, 0.64], [0.67, 4.4, 2.0, 0.20, 2.0, 0.68]];
    let k = (0..CARTS - 2).find(|k| a >= angle(k + 1)).unwrap_or(CARTS - 2);
    let t = ease(((angle(k) - a) / (angle(k) - angle(k + 1))).clamp(0.0, 1.0));
    let v: [f32; 6] = std::array::from_fn(|j| SHOTS[k][j] + (SHOTS[k + 1][j] - SHOTS[k][j]) * t);
    (on_arc(a * v[0] + 0.08, RANGE + v[1]).with_y(v[2]), on_arc(a, RANGE).lerp(HOOP, v[3]).with_y(v[4]), v[5])
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hand {
    /// Vacía, desde hace tanto.
    Free(f32),
    /// Va a por el balón: lo que falta.
    Reach(f32),
    /// Con el balón, desde hace tanto.
    Hold(f32),
    /// Tirando: lo que falta para soltarlo.
    Shoot(f32, Shot),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    /// En su carro; crece al aparecer.
    Shelf(f32),
    Hand,
    Air,
    /// Ya ha contado: bota por ahí hasta que se quita.
    Done(f32),
    Gone,
}

struct Shell {
    place: Place,
    sim: Ball,
    /// Dónde estaba al empezar a cogerlo.
    from: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// Sale a la pista y va al primer carro.
    Enter,
    Play,
    /// Se acabó: se espera a los balones que van por el aire.
    Buzzer,
    /// Resumen de la mejor racha.
    Reel,
    Tally,
    Finale,
}

#[derive(Resource)]
pub struct Contest {
    cards: Vec<Card>,
    /// Lo que se ha acostumbrado el juego a la fuerza de cada uno, y lo buena que es hoy cada CPU.
    usual: Vec<f32>,
    form: Vec<f32>,
    /// Quien no hizo nada en su turno.
    absent: Vec<bool>,
    shells: Vec<Shell>,
    /// De cada balón tirado: desde dónde salió y a qué velocidad.
    tape: Vec<(Vec3, Vec3)>,
    /// Quiénes tiran en esta ronda, en orden, y cuántos han empezado ya.
    order: Vec<usize>,
    queue: usize,
    /// Puntos en los desempates de quien los juega, y el carro del que está en marcha.
    extras: Vec<Marks>,
    extra: Option<Card>,
    step: Step,
    t: f32,
    clock: f32,
    started: bool,
    /// Balón que toca y cuánto lleva corriendo hacia su carro.
    next: usize,
    walk: f32,
    hand: Hand,
    /// Gesto que llegó antes de tener el balón.
    pending: Option<Swing>,
    want: bool,
    idle: f32,
    auto: bool,
    wait: f32,
    last: Option<(f32, Verdict)>,
    slip: f32,
    hurry: bool,
    /// Muelle de la red: posición y velocidad.
    net: (f32, f32),
    reel: Vec<usize>,
    shown: usize,
    /// Cuánto ha salido el segundo carro, de 0 a 1.
    second: f32,
    joys: Vec<Option<Anim>>,
    /// Ya se ha repetido la última canasta de este turno.
    repeated: bool,
    last_replay: f32,
}

impl Contest {
    fn go(&mut self, s: Step) {
        (self.step, self.t) = (s, 0.0);
    }

    fn cart(&self) -> usize {
        (self.next / EACH).clamp(self.first(), self.last())
    }

    /// Primer y último carro de la ronda: en el desempate, uno solo.
    fn first(&self) -> usize {
        if self.extra.is_some() { EXTRA_CART } else { 0 }
    }

    fn last(&self) -> usize {
        if self.extra.is_some() { EXTRA_CART } else { CARTS - 1 }
    }

    /// El cartón en el que se apunta ahora.
    fn sheet(&self, i: usize) -> &Card {
        self.extra.as_ref().unwrap_or(&self.cards[i])
    }

    fn marks(&self) -> Vec<Marks> {
        self.cards.iter().zip(&self.extras).map(|(c, e)| [vec![c.points()], e.clone()].concat()).collect()
    }

    fn flying(&self) -> bool {
        self.shells.iter().any(|s| s.place == Place::Air)
    }

    fn flick(&mut self) {
        self.net.1 += 5.5;
    }
}

/// Por dónde va el turno, para las pruebas con personas de mentira.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glance {
    Free,
    Reach,
    Hold,
    Aimed,
    Release,
    Air,
    Run,
    Reel,
    Tally,
    Finale,
    Other,
}

#[cfg(test)]
impl Glance {
    pub fn name(self) -> &'static str {
        match self {
            Glance::Free => "libre",
            Glance::Reach => "coge",
            Glance::Hold => "tiene",
            Glance::Aimed => "apunta",
            Glance::Release => "tiro",
            Glance::Air => "aire",
            Glance::Run => "corre",
            Glance::Reel => "racha",
            Glance::Tally => "puntos",
            Glance::Finale => "final",
            Glance::Other => "nada",
        }
    }
}

#[cfg(test)]
impl Contest {
    /// Da por acabado el minuto de todos con estos puntos.
    pub fn level(&mut self, points: &[usize]) {
        for (c, p) in self.cards.iter_mut().zip(points) {
            // Un balón de cada cinco vale doble: seis puntos por carro.
            c.shots = (0..BALLS).map(|k| k < p / 6 * EACH + p % 6).collect();
        }
        self.queue = self.order.len();
        self.go(Step::Tally);
    }

    pub fn glance(&self) -> Glance {
        match (self.step, self.hand) {
            (Step::Play, _) if self.walk < 1.0 => if self.walk > 0.45 { Glance::Run } else { Glance::Other },
            (Step::Play, Hand::Free(t)) => if t > 0.28 { Glance::Free } else if t > 0.14 { Glance::Air } else { Glance::Other },
            (Step::Play, Hand::Reach(t)) => if t < 0.08 { Glance::Reach } else { Glance::Other },
            (Step::Play, Hand::Hold(t)) => if t > 0.45 { Glance::Aimed } else if t > 0.25 { Glance::Hold } else { Glance::Other },
            (Step::Play, Hand::Shoot(t, _)) => if t < 0.05 { Glance::Release } else { Glance::Other },
            (Step::Reel, _) if self.t > 1.9 => Glance::Reel,
            (Step::Tally, _) if self.t > 0.7 && self.queue > 0 => Glance::Tally,
            (Step::Finale, _) if self.t > 2.4 => Glance::Finale,
            _ => Glance::Other,
        }
    }
}

/// Balón del concurso, con su número.
#[derive(Component)]
pub struct Loose(usize);

/// El segundo carro: desde el primero queda justo delante de la cámara, así que sale al correr hacia él.
#[derive(Component)]
pub struct Second;

type Cast<'w, 's> = Query<'w, 's, (&'static Actor, &'static mut Transform, &'static mut AvatarAnim)>;

#[derive(SystemParam)]
pub struct Stuff<'w, 's> {
    rig: ResMut<'w, CameraRig>,
    mood: ResMut<'w, Mood>,
    gaze: ResMut<'w, Gaze>,
    loops: ResMut<'w, Loops>,
    actors: Cast<'w, 's>,
    balls: Query<'w, 's, (&'static Loose, &'static mut Transform), Without<Actor>>,
    second: Query<'w, 's, &'static mut Transform, (With<Second>, Without<Actor>, Without<Loose>, Without<Net>)>,
    nets: Query<'w, 's, (&'static Net, &'static mut Transform), (Without<Actor>, Without<Loose>)>,
    digits: Query<'w, 's, (&'static Digit, &'static mut Mesh3d)>,
    who: Query<'w, 's, (Entity, &'static Actor)>,
    names: Query<'w, 's, (Entity, &'static WorldLabel)>,
    parts: Query<'w, 's, (Entity, &'static Actor, &'static AvatarParts)>,
    replay: ResMut<'w, Replay>,
}

pub fn setup(mut kit: Kit, session: Res<Session>, lobby: Res<Lobby>, mut rig: ResMut<CameraRig>) {
    let root = fx::scene_root(&mut kit);
    let mut kids = vec![];
    let cart = kit.cached("carro de balones", scene::cart);
    let toy = kit.mats.toy.clone();
    for c in 0..CARTS {
        let e = kit.commands.spawn((Mesh3d(cart.clone()), MeshMaterial3d(toy.clone()), cart_at(c))).id();
        if c == 1 { kit.commands.entity(e).insert(Second); }
        kids.push(e);
    }
    let balls: Vec<Entity> = (0..BALLS).map(|k| {
        let look = if rules::is_money(k) { Look::of(scene::GOLD, crate::progress::skill::PRO) } else { Look::plain(scene::CORAL) };
        let e = gear::spawn(&mut kit, Piece::Basketball, look, Transform::from_translation(shelf(k)));
        kit.commands.entity(e).insert((Loose(k), Recorded));
        e
    }).collect();
    kids.extend(&balls);
    scene::people(&mut kit, &mut kids);
    scene::lights(&mut kit, lobby.daytime, &mut kids);
    scene::board(&mut kit, [scene::CORAL, scene::GOLD], &mut kids);
    for i in 0..session.len() {
        let e = fx::player(&mut kit, &session, i, bench(i), Anim::Idle);
        kids.push(e);
    }
    kit.adopt(root, &kids);
    let (eye, look, fov) = behind(angle(0));
    rig.cut_to(eye, look, fov);
    let n = session.len();
    kit.commands.insert_resource(Contest {
        cards: vec![Card::default(); n],
        usual: vec![feel::RIGHT; n],
        form: vec![],
        absent: vec![false; n],
        shells: (0..BALLS).map(|k| Shell { place: Place::Shelf(1.0), sim: Ball::new(shelf(k), Vec3::ZERO), from: shelf(k) }).collect(),
        tape: vec![],
        order: (0..n).collect(),
        queue: 0,
        extras: vec![vec![]; n],
        extra: None,
        step: Step::Tally,
        t: 9.0,
        clock: SECONDS,
        started: false,
        next: 0,
        walk: 1.0,
        hand: Hand::Free(1.0),
        pending: None,
        want: false,
        idle: 0.0,
        auto: false,
        wait: 0.0,
        last: None,
        slip: 0.0,
        hurry: false,
        net: (0.0, 0.0),
        reel: vec![],
        shown: 0,
        second: 1.0,
        joys: vec![None; n],
        repeated: false,
        last_replay: -APART,
    });
}

pub fn play(mut kit: Kit, mut court: Court, mut c: ResMut<Contest>, mut s: Stuff, mut skip: Skip) {
    let c = &mut *c;
    let n = court.n();
    if c.form.is_empty() {
        c.form = (0..n).map(|i| if court.game.champion == Some(i) { 1.0 } else { (court.prowess(i) + gauss(0.0, 0.05)).clamp(0.05, 0.95) }).collect();
    }
    let pressed = skip.pressed();
    let bot = court.game.turn.is_none_or(|i| court.bot(i));
    // El turno de una CPU pasa deprisa por el medio, y con una tecla, entero.
    c.hurry = bot && c.step != Step::Finale && (c.hurry || pressed);
    let middle = bot && c.step == Step::Play && c.started && (1..CARTS - 1).contains(&c.cart()) && !court.people().is_empty();
    if c.hurry || middle {
        fx::slow_mo(&mut kit, if c.hurry { 2.8 } else { 2.0 }, 0.25);
    }
    let dt = court.dt();
    c.t += dt;
    c.slip -= dt;
    let moves = court.moves();
    match c.step {
        Step::Enter => enter(&mut kit, &mut court, c, &mut s),
        Step::Play => shoot_out(&mut kit, &mut court, c, &mut s, &moves, dt),
        Step::Buzzer => {
            if again(&court, c, &mut s) {
                // La última, sobre la bocina: se ve otra vez y se sigue.
            } else if !c.flying() || c.t > 3.0 {
                summary(&mut kit, &mut court, c, &mut s);
            }
        }
        Step::Reel => reel(&mut kit, c, &mut s, pressed),
        Step::Tally => {
            if c.t > 1.9 || c.hurry && c.t > 0.8 {
                if c.queue >= c.order.len() && !play_off(&mut kit, c) {
                    finale(&mut kit, &mut court, c, &mut s);
                } else {
                    next_shooter(&mut kit, &mut court, c, &mut s);
                }
            }
        }
        Step::Finale => {
            if c.t > 3.4 {
                court.finish(reports(c));
            }
        }
    }
    fly(&mut kit, &mut court, c, &mut s, dt);
    people(&court, c, &mut s, dt);
    props(c, &mut s, dt);
    board(&mut kit, &mut court, c, &mut s);
    let lively = if c.step == Step::Play { 0.30 } else { 0.22 };
    s.loops.hum(Loop::Murmur, 0, lively + 0.35 * s.mood.0.max(0.0), 1.0);
}

/// Empate en cabeza: otra ronda entre quienes empatan, de un carro cada uno. `false`: ya está decidido.
fn play_off(kit: &mut Kit, c: &mut Contest) -> bool {
    let tied = rules::playoff(&c.marks());
    if tied.is_empty() {
        return false;
    }
    fx::shout(&mut kit.commands, "¡Desempate!", scene::GOLD, 1.5);
    sfx(&mut kit.commands, Sfx::Bell);
    (c.order, c.queue, c.extra) = (tied, 0, Some(Card::default()));
    true
}

fn reports(c: &Contest) -> Vec<Report> {
    let (marks, n) = (c.marks(), c.cards.len());
    let detail = |i: usize| {
        let (points, made) = (c.cards[i].points(), c.cards[i].made());
        let points = if points == 1 { "1 punto".into() } else { format!("{points} puntos") };
        let extra: Vec<String> = c.extras[i].iter().map(u32::to_string).collect();
        if !extra.is_empty() {
            return format!("{points} y {} en el desempate", extra.join(", "));
        }
        if n > 4 { points } else { format!("{points}, {made} de {BALLS}") }
    };
    rules::standings(&marks).into_iter().enumerate().map(|(i, place)| Report { place, mark: Some(c.cards[i].points() as f32), detail: detail(i), stats: default() }).collect()
}

fn next_shooter(kit: &mut Kit, court: &mut Court, c: &mut Contest, s: &mut Stuff) {
    let i = c.order[c.queue];
    c.queue += 1;
    if let Some(x) = &mut c.extra {
        *x = Card::default();
    }
    court.begin_turn(i);
    c.hurry = false;
    c.tape.clear();
    for (k, x) in c.shells.iter_mut().enumerate() {
        *x = Shell { place: Place::Shelf(-0.02 * k as f32), sim: Ball::new(shelf(k), Vec3::ZERO), from: shelf(k) };
    }
    let from = c.first();
    if c.extra.is_some() {
        // Solo está su carro: los demás balones, fuera.
        c.shells.iter_mut().enumerate().filter(|(k, _)| k / EACH != from).for_each(|(_, x)| x.place = Place::Gone);
    }
    (c.clock, c.started, c.next, c.walk, c.hand, c.pending, c.want) = (if c.extra.is_some() { EXTRA_SECONDS } else { SECONDS }, false, from * EACH, 1.0, Hand::Free(1.0), None, false);
    (c.idle, c.auto, c.wait, c.last, c.slip) = (0.0, false, 0.4, None, 0.0);
    c.joys.fill(None);
    c.repeated = false;
    for (e, _, parts) in s.parts.iter().filter(|p| p.1.0 == i) {
        kit.commands.entity(e).insert(Recorded);
        parts.joints.iter().for_each(|j| { kit.commands.entity(*j).insert(Recorded); });
    }
    // Sale desde detrás del primer carro, sin cruzar media pista.
    for (a, mut t, mut anim) in &mut s.actors {
        anim.relax();
        if a.0 == i {
            t.translation = on_arc(angle(from) - 0.42, RANGE + 1.6);
            t.rotation = facing(spot(from) - t.translation);
            anim.play(Anim::Idle);
        }
    }
    // Solo se lee el nombre de quien tira: los del banquillo se pisarían.
    for (e, l) in &s.names {
        if l.follow.is_some_and(|f| s.who.contains(f)) {
            kit.commands.entity(e).despawn();
        }
    }
    if let Some(e) = s.who.iter().find(|w| w.1.0 == i).map(|w| w.0) {
        fx::name_over(kit, e, i, &court.session, 2.05);
    }
    let (eye, look, fov) = behind(angle(from));
    if c.queue > 1 || c.extra.is_some() {
        s.rig.cut_to(eye + Vec3::new(-0.9, 0.7, 1.6), look, fov);
        sfx(&mut kit.commands, Sfx::Whoosh);
    }
    s.rig.speed = 2.6;
    s.rig.aim(eye, look, fov);
    c.go(Step::Enter);
}

fn enter(kit: &mut Kit, court: &mut Court, c: &mut Contest, s: &mut Stuff) {
    let Some(i) = court.game.turn else { return };
    let ready = court.ready();
    if ready && !court.bot(i) {
        court.pad(i, "Prepárate", "Pulsa para coger un balón", false, pad(court, i));
    }
    let there = s.actors.iter().find(|a| a.0.0 == i).is_none_or(|a| a.1.translation.distance(spot(c.first())) < 0.1);
    // A una persona se le deja leer que le toca antes de que corra el reloj.
    let wait = if court.bot(i) || court.n() == 1 { 1.0 } else { 2.0 };
    if ready && there && c.t > wait || c.t > 12.0 {
        sfx(&mut kit.commands, Sfx::Whistle);
        fx::shout(&mut kit.commands, "¡Ya!", scene::CORAL, 0.8);
        c.go(Step::Play);
    }
}

fn pad(court: &Court, i: usize) -> Pad {
    let keys = court.control(i).source == Source::Keys;
    Pad::new(Gesture::Hoop).grip(if keys { "Mantén y suelta" } else { "Coger balón" })
}

/// El minuto de tiros.
fn shoot_out(kit: &mut Kit, court: &mut Court, c: &mut Contest, s: &mut Stuff, moves: &[(usize, Act)], dt: f32) {
    let Some(i) = court.game.turn else { return };
    let bot = court.bot(i);
    let level = court.level();
    let aid = feel::aid_of(&court.session, level, i);
    let noise = &mut |sd: f32| gauss(0.0, sd);
    // Lo que hace la persona. Un gesto sin botón o demasiado pronto también vale: se guarda.
    let mut active = false;
    for a in moves.iter().filter(|m| m.0 == i).map(|m| m.1) {
        match a {
            Act::Grab => (c.want, active) = (true, true),
            Act::Throw(g) => (c.pending, c.want, active) = (Some(g), true, true),
            Act::Swing(g) if g.lift > 0.2 => (c.pending, c.want, active) = (Some(g), true, true),
            Act::Swing(_) | Act::Drop => (c.slip, active) = (1.6, true),
            _ => {}
        }
    }
    let grip = !bot && court.control(i).grip;
    if active || grip {
        (c.idle, c.auto) = (0.0, false);
        c.absent[i] = false;
    }
    if !bot {
        c.idle += dt;
        if c.idle > if c.absent[i] { WARN / 2.0 } else { LIMIT } && !c.auto {
            (c.auto, c.absent[i]) = (true, true);
        }
        if c.idle > WARN && c.idle - dt <= WARN && !c.auto {
            court.buzz(i, Haptic::Turn);
        }
    }
    let robot = bot || c.auto;
    // El reloj arranca con el primer balón, o solo.
    if !c.started && (c.want || grip || robot || c.t > 3.0) {
        c.started = true;
        sfx(&mut kit.commands, Sfx::Go);
    }
    if c.started {
        let before = c.clock;
        c.clock -= dt;
        if before.ceil() != c.clock.ceil() && c.clock < 10.0 && c.clock > 0.0 {
            sfx_with(&mut kit.commands, Sfx::Tick, 0.8, if c.clock < 5.0 { 1.35 } else { 1.0 });
        }
    }
    if c.auto {
        // Nadie al otro lado: que no se haga eterno.
        fx::slow_mo(kit, 2.0, 0.25);
    }
    // De carro a carro.
    let done = c.next >= (c.last() + 1) * EACH;
    if c.walk < 1.0 {
        c.walk = (c.walk + dt / RUN).min(1.0);
        if c.walk >= 1.0 {
            c.hand = Hand::Free(0.3);
        }
    }
    let me = s.actors.iter().find(|a| a.0.0 == i).map(|a| (*a.1, in_hands(a.2)));
    match c.hand {
        Hand::Free(t) => {
            c.hand = Hand::Free(t + dt);
            if c.walk >= 1.0 && t > 0.26 && !done && c.clock > 0.0 && (c.want || grip || robot || c.pending.is_some()) {
                c.want = false;
                c.shells[c.next].place = Place::Hand;
                c.shells[c.next].from = shelf(c.next);
                c.hand = Hand::Reach(0.20);
                sfx_with(&mut kit.commands, Sfx::Catch, 0.45, 1.1);
            }
        }
        Hand::Reach(t) => {
            c.hand = if t - dt > 0.0 { Hand::Reach(t - dt) } else { Hand::Hold(0.0) };
            if c.hand == Hand::Hold(0.0) && robot {
                c.wait = if c.auto { 1.1 } else { feel::beat(c.form[i], noise) };
            }
        }
        Hand::Hold(t) => {
            c.hand = Hand::Hold(t + dt);
            let shot = if robot {
                (t > c.wait).then(|| feel::robot(if c.auto { 0.0 } else { c.form[i] }, 0.0, noise))
            } else {
                c.pending.take().map(|g| {
                    let shot = feel::read(&g, c.usual[i], 0.0, aid, noise);
                    c.usual[i] = feel::settle(c.usual[i], g.power, aid);
                    c.last = Some((g.power, shot.verdict));
                    shot
                })
            };
            if let Some(shot) = shot {
                c.hand = Hand::Shoot(FLICK, shot);
                if let Some((_, _, mut a)) = s.actors.iter_mut().find(|a| a.0.0 == i) {
                    a.strike(Action::JumpShot, FLICK);
                }
            } else if c.clock <= 0.0 {
                // Se queda con él en las manos.
                c.shells[c.next].place = Place::Hand;
            }
        }
        Hand::Shoot(t, shot) => {
            c.hand = Hand::Shoot(t - dt, shot);
            if t - dt <= 0.0 && let Some((at, hold)) = me {
                let from = at.transform_point(hold);
                let v = shot.launch(from);
                let x = &mut c.shells[c.next];
                x.sim = Ball::new(from, v);
                x.place = Place::Air;
                c.tape.push((from, v));
                c.next += 1;
                c.hand = Hand::Free(0.0);
                sfx_with(&mut kit.commands, Sfx::Whoosh, 0.35, 1.3);
                court.buzz(i, Haptic::Hit);
                if c.next.is_multiple_of(EACH) && c.next < (c.last() + 1) * EACH {
                    c.walk = -0.32 / RUN;
                    let left = CARTS - c.next / EACH;
                    if left == 1 {
                        fx::pop_text(kit, spot(CARTS - 1) + Vec3::Y * 2.9, "¡Último carro!", 40.0, scene::CORAL, 1.5);
                    }
                }
            }
        }
    }
    if c.clock <= 0.0 && !matches!(c.hand, Hand::Shoot(..)) || done {
        if c.clock <= 0.0 {
            sfx(&mut kit.commands, Sfx::Whistle);
            fx::shout(&mut kit.commands, "¡Tiempo!", scene::CORAL, 1.0);
        }
        // El último tiro, a cámara lenta si aún va por el aire.
        if c.flying() && !c.hurry {
            fx::slow_mo(kit, 0.5, 0.8);
            s.rig.speed = 2.4;
            s.rig.aim(HOOP + Vec3::new(2.6, 0.5, 3.6), HOOP + Vec3::Y * 0.1, 0.72);
        }
        c.go(Step::Buzzer);
        return;
    }
    if !bot {
        person_pad(court, c, i);
    }
    // La cámara va con quien tira, abre un poco al correr y se arrima al apuntar.
    let u = c.walk.clamp(0.0, 1.0);
    let k = c.cart();
    let a = if u < 1.0 && k > 0 { angle(k - 1) + (angle(k) - angle(k - 1)) * ease(u) } else { angle(k) };
    let (eye, look, fov) = behind(a);
    let near = if matches!(c.hand, Hand::Hold(_) | Hand::Shoot(..)) { 0.06 } else { 0.0 };
    s.rig.speed = 3.6;
    s.rig.aim(eye.lerp(look, near), look, fov);
}

fn person_pad(court: &mut Court, c: &Contest, i: usize) {
    let ctl = *court.control(i);
    let text = match c.hand {
        _ if c.walk < 1.0 => "Al siguiente carro",
        Hand::Hold(_) if ctl.source == Source::Keys => "Suelta con la fuerza justa",
        Hand::Hold(_) if ctl.source == Source::Touch => "Desliza hacia arriba",
        Hand::Hold(_) => "Arriba y suelta",
        _ => "Coge el balón",
    };
    let hint = if c.slip > 0.0 {
        "Tira hacia arriba, con más fuerza"
    } else if c.idle > WARN && !c.auto {
        "¡Tira o tirará solo!"
    } else if rules::is_money(c.next) {
        "Dorado: vale doble"
    } else if let Some((_, v)) = c.last {
        v.text()
    } else {
        ""
    };
    let mut p = pad(court, i).hint(hint);
    if ctl.source == Source::Keys && ctl.grip {
        p = p.gauge(ctl.draw / 1.1);
    }
    court.pad(i, "¡Te toca!", text, true, p);
}

/// Dónde lleva el balón un avatar, en sus ejes: entre las manos, y sobre la derecha al tirar.
pub fn in_hands(a: &AvatarAnim) -> Vec3 {
    let (l, r) = (a.fist(LEFT).translation, a.fist(RIGHT).translation);
    let both = (l + r) / 2.0 + Vec3::new(0.0, 0.02, 0.07);
    let Some((Action::JumpShot, k)) = a.acting() else { return both };
    let up = ((k - 0.42) / 0.16).clamp(0.0, 1.0);
    let dir = Vec3::new(0.14, 0.95 - 0.35 * up, 0.25 + 0.55 * up).normalize();
    let over = r + dir * (R + 0.035);
    both.lerp(over, ((k - 0.04) / 0.16).clamp(0.0, 1.0))
}

/// Los balones que van sueltos: vuelo, sonidos y puntos.
fn fly(kit: &mut Kit, court: &mut Court, c: &mut Contest, s: &mut Stuff, dt: f32) {
    let Some(i) = court.game.turn else { return };
    let mut gaze = None;
    for k in 0..BALLS {
        let place = c.shells[k].place;
        let air = place == Place::Air;
        if !air && !matches!(place, Place::Done(_)) {
            continue;
        }
        let mut touched = vec![];
        c.shells[k].sim.advance(dt, &mut touched);
        for t in touched {
            let far = if air { 1.0 } else { 0.45 };
            match t {
                Touch::Rim(v) => sfx_with(&mut kit.commands, Sfx::Rim, (v / 5.0).clamp(0.15, 0.9) * far, 1.0),
                Touch::Board(v) => sfx_with(&mut kit.commands, Sfx::Board, (v / 5.0).clamp(0.2, 0.9) * far, 1.0),
                Touch::Floor(v) if v > 1.2 => sfx_with(&mut kit.commands, Sfx::Dribble, (v / 12.0).clamp(0.05, 0.55), 1.0),
                Touch::Score if c.step == Step::Reel => {
                    c.flick();
                    c.shown += 1;
                    sfx_with(&mut kit.commands, Sfx::Swish, 0.9, 1.0 + 0.06 * c.shown as f32);
                    fx::burst(kit, HOOP - Vec3::Y * 0.3, scene::GOLD, 9, 0.035, 1.8);
                }
                Touch::Score if air => {
                    c.flick();
                    count(kit, court, c, s, i, k, true);
                }
                _ => {}
            }
        }
        let b = c.shells[k].sim;
        if air {
            gaze = Some(b.at);
            // Ya baja por fuera del aro: ese no entra.
            if !b.through && b.at.y < HOOP.y - 0.45 && b.v.y < 0.0 {
                count(kit, court, c, s, i, k, false);
            } else if b.through {
                c.shells[k].place = Place::Done(0.0);
            }
        } else if let Place::Done(t) = c.shells[k].place {
            let gone = t > 2.6 || b.at.x.abs() > 9.0 || b.at.z.abs() > 15.4;
            c.shells[k].place = if t > 3.0 { Place::Gone } else { Place::Done(if gone { t.max(2.6) + dt } else { t + dt }) };
        }
    }
    s.gaze.0 = gaze.or(Some(on_arc(angle(c.cart()), RANGE).with_y(1.5)));
}

/// Un balón ha entrado o se ha ido fuera.
fn count(kit: &mut Kit, court: &mut Court, c: &mut Contest, s: &mut Stuff, i: usize, k: usize, good: bool) {
    if c.shells[k].place != Place::Air {
        return;
    }
    c.shells[k].place = Place::Done(0.0);
    let b = c.shells[k].sim;
    let extra = c.extra.is_some();
    let card = c.extra.as_mut().unwrap_or(&mut c.cards[i]);
    // Los balones vuelan casi lo mismo, pero uno que baila en el aro puede contar después.
    while card.shots.len() <= k {
        card.shots.push(false);
    }
    card.shots[k] = good;
    let (hot, money) = (card.hot(), rules::is_money(k));
    let quick = if c.hurry { 0.5 } else { 1.0 };
    let cmd = &mut kit.commands;
    if !good {
        sfx_with(cmd, Sfx::Aww, if money { 0.5 } else { 0.22 } * quick, 1.0);
        if !court.bot(i) {
            court.buzz(i, Haptic::Bad);
            if let Some((_, v)) = c.last.filter(|v| !matches!(v.1, Verdict::Perfect | Verdict::Good)) {
                fx::pop_text(kit, HOOP + Vec3::Y * 1.25, v.text(), 34.0, hex(0x5a6b8c), 0.9);
            }
        }
        if b.iron && c.clock < 8.0 {
            s.mood.sigh();
        }
        return;
    }
    court.stat(i, "threes", 1.0);
    if !extra {
        court.best(i, "streak", c.cards[i].streak().1 as f32);
    }
    let lucky = b.iron && b.glass;
    if lucky {
        court.stat(i, "lucky", 1.0);
    }
    court.buzz(i, Haptic::Good);
    let clean = !b.iron && !b.glass;
    sfx_with(&mut kit.commands, Sfx::Swish, if clean { 1.0 } else { 0.7 }, 1.0);
    sfx_with(&mut kit.commands, Sfx::Clap, (0.25 + 0.08 * hot as f32).min(0.7) * quick, 1.0);
    fx::pop_text(kit, HOOP + Vec3::new(0.0, 1.25, 0.0), if lucky { "¡De carambola!" } else if money { "+2" } else { "+1" }, if money { 64.0 } else { 46.0 }, if money { hex(0xe09a00) } else { scene::CORAL }, 0.8);
    fx::burst(kit, HOOP - Vec3::Y * 0.35, if money { scene::GOLD } else { Color::WHITE }, if money { 16 } else { 7 }, 0.07, 2.2);
    if money {
        sfx_with(&mut kit.commands, Sfx::Good, 0.55, 1.0);
    }
    s.mood.cheer(0.16 + 0.05 * hot as f32);
    if hot >= 5 && hot.is_multiple_of(5) {
        // Sobre el tablero: en el centro taparía el siguiente tiro.
        fx::pop_text(kit, HOOP + Vec3::Y * 2.3, &format!("¡{hot} seguidos!"), 58.0, scene::CORAL, 1.4);
        sfx_with(&mut kit.commands, Sfx::Cheer, 0.8, 1.0);
        s.rig.shake += 0.05;
    }
}

/// Acaba el turno: si ha habido buena racha, se vuelve a ver toda seguida.
/// Si el último balón ha entrado, su repetición, de la mano a la red. Con racha larga no hace falta:
/// ya sale en su resumen. Dice si hay que esperar todavía.
fn again(court: &Court, c: &mut Contest, s: &mut Stuff) -> bool {
    let Some(i) = court.game.turn else { return false };
    let Some(k) = c.sheet(i).shots.len().checked_sub(1).filter(|k| c.sheet(i).shots[*k]) else { return false };
    // En el desempate solo está el último carro.
    let Place::Done(since) = c.shells[c.first() * EACH + k].place else { return false };
    if c.repeated || court.t() < c.last_replay + APART || c.hurry || c.auto || !court.people().contains(&i) || c.extra.is_none() && c.cards[i].streak().1 >= 4 || c.flying() {
        return false;
    }
    if since > 0.45 {
        (c.repeated, c.last_replay) = (true, court.t());
        let from = c.tape[k].0;
        let f = (from - HOOP).with_y(0.0).normalize();
        // Por encima del hombro de quien tira, con el aro al fondo.
        let shot = ((from + f * 4.0 + f.cross(Vec3::Y) * 0.9).with_y(1.9), from.lerp(HOOP, 0.65).with_y(2.5), 0.64);
        s.replay.start(since + super::physics::flight(from, c.tape[k].1) + 0.45, 0.8, shot, &mut s.rig);
    }
    true
}

fn summary(kit: &mut Kit, court: &mut Court, c: &mut Contest, s: &mut Stuff) {
    let Some(i) = court.game.turn else { return };
    let (first, best) = c.cards[i].streak();
    if let Some(x) = &c.extra {
        c.extras[i].push(x.points());
        tally(kit, court, c, s);
    } else if best >= 4 && !c.hurry && !c.auto && c.tape.len() >= first + best {
        c.reel = (first + best - best.min(REEL)..first + best).collect();
        c.shown = 0;
        for x in &mut c.shells {
            x.place = Place::Gone;
        }
        fx::shout(&mut kit.commands, &format!("Racha de {best}"), scene::CORAL, 1.6);
        s.rig.cut_to(HOOP + Vec3::new(2.5, 0.75, 1.9), HOOP + Vec3::new(-0.2, 0.15, 0.3), 0.82);
        s.rig.drift(0.10, 0.10);
        court.watch(i, "Tu mejor racha", "Mírala en la tele.");
        c.go(Step::Reel);
    } else {
        tally(kit, court, c, s);
    }
}

fn reel(kit: &mut Kit, c: &mut Contest, s: &mut Stuff, pressed: bool) {
    const EVERY: f32 = 0.42;
    for (j, k) in c.reel.iter().enumerate() {
        let at = j as f32 * EVERY;
        if c.t >= at && c.shells[*k].place == Place::Gone {
            let (from, v) = c.tape[*k];
            c.shells[*k].sim = Ball::new(from, v);
            c.shells[*k].place = Place::Done(0.0);
        }
    }
    if c.t > c.reel.len() as f32 * EVERY + 1.5 || pressed && c.t > 0.4 {
        c.go(Step::Tally);
        sfx_with(&mut kit.commands, Sfx::Clap, 0.8, 1.0);
        show_off(c, s);
    }
}

fn tally(kit: &mut Kit, court: &mut Court, c: &mut Contest, s: &mut Stuff) {
    let Some(i) = court.game.turn else { return };
    c.go(Step::Tally);
    court.watch(i, format!("{} puntos", c.sheet(i).points()), "¡Buen turno!");
    sfx_with(&mut kit.commands, Sfx::Clap, 0.8, 1.0);
    show_off(c, s);
}

/// De frente a quien acaba de tirar, que lo celebra o se lamenta.
fn show_off(c: &mut Contest, s: &mut Stuff) {
    let i = c.order[c.queue - 1];
    let points = c.sheet(i).points();
    let best = c.order[..c.queue].iter().map(|k| if c.extra.is_some() { c.extras[*k].last().copied().unwrap_or(0) } else { c.cards[*k].points() }).max().unwrap_or(0);
    let (good, poor) = if c.extra.is_some() { (3, 2) } else { (12, 8) };
    c.joys[i] = Some(if points >= good && points == best { joy(i) } else if points < poor { woe(i) } else { Anim::Clap });
    s.mood.cheer(points as f32 / 26.0);
    let Some(at) = s.actors.iter().find(|a| a.0.0 == i).map(|a| a.1.translation) else { return };
    let f = (HOOP - at).with_y(0.0).normalize();
    s.rig.cut_to(at + f * 3.6 + f.cross(Vec3::Y) * 1.2 + Vec3::Y * 1.7, at + Vec3::Y * 1.15, 0.62);
    s.rig.drift(0.05, 0.10);
}

fn finale(kit: &mut Kit, court: &mut Court, c: &mut Contest, s: &mut Stuff) {
    court.game.turn = None;
    court.hud.turn = None;
    let n = court.n();
    let place = rules::standings(&c.marks());
    court.hail((0..n).filter(|i| place[*i] == 1).collect());
    if n == 1 {
        fx::shout(&mut kit.commands, &format!("{} puntos", c.cards[0].points()), PLAYER_COLORS[0], 2.8);
    }
    sfx(&mut kit.commands, Sfx::Fanfare);
    sfx(&mut kit.commands, Sfx::Cheer);
    s.mood.cheer(1.0);
    s.gaze.wave();
    let last = place.iter().max().copied().unwrap_or(1);
    for i in 0..n {
        c.joys[i] = Some(if place[i] == 1 { joy(i) } else if place[i] == last { woe(i) } else { Anim::Clap });
        let title = if place[i] == 1 { "¡Has ganado!" } else { "¡Se acabó!" };
        court.watch(i, title, format!("{} puntos", c.cards[i].points()));
    }
    // Todos en el tiro libre, de cara a la cámara y con la canasta detrás.
    for (a, mut t, mut anim) in &mut s.actors {
        anim.relax();
        *t = line_up(a.0, n, place[a.0] == 1);
        t.translation -= Vec3::Z * 1.6;
        if place[a.0] == 1 {
            fx::hooray(kit, line_up(a.0, n, true).translation + Vec3::Y * 2.4);
        }
    }
    let wide = 4.6 + 0.62 * n as f32;
    let z = scene::FREE + 0.6;
    s.rig.fly(vec![(Vec3::new(2.4, 1.5, z + wide + 1.4), Vec3::new(0.0, 1.5, z), 0.72), (Vec3::new(-0.4, 1.9, z + wide), Vec3::new(0.0, 1.35, z), 0.70)], 3.0);
    c.go(Step::Finale);
}

fn line_up(i: usize, n: usize, winner: bool) -> Transform {
    Transform::from_xyz(fx::row(n, if n > 5 { 0.92 } else { 1.15 })[i], 0.0, scene::FREE + if winner { 1.3 } else { 0.4 })
}

/// Cada uno a su sitio, con el cuerpo que toca.
fn people(court: &Court, c: &mut Contest, s: &mut Stuff, dt: f32) {
    let n = court.n();
    let me = court.game.turn;
    let ball = (c.next < BALLS).then(|| c.shells[c.next].from);
    for (a, mut t, mut anim) in &mut s.actors {
        let i = a.0;
        if c.step == Step::Finale {
            let goal = line_up(i, n, matches!(c.joys[i], Some(j) if j == joy(i)));
            stride(&mut t, goal, 3.0, dt);
            anim.look = None;
            if t.translation.distance(goal.translation) < 0.05 {
                anim.play(c.joys[i].unwrap_or(Anim::Clap));
            }
            continue;
        }
        if me != Some(i) {
            let goal = bench(i);
            if t.translation.distance(goal.translation) > 6.0 {
                *t = goal;
            }
            stride(&mut t, goal, 3.4, dt);
            anim.look = s.gaze.0.map(Target::World);
            let cheer = me.is_some_and(|m| c.sheet(m).hot() >= 3);
            anim.play(if cheer { Anim::Clap } else { [Anim::Watch, Anim::ArmsCrossed, Anim::Hips, Anim::Idle][(i + c.queue) % 4] });
            continue;
        }
        let k = c.cart();
        match c.step {
            Step::Enter => {
                let at = spot(c.first());
                let goal = Transform::from_translation(at).with_rotation(facing(HOOP - at));
                stride(&mut t, goal, 4.5, dt);
                anim.look = Some(Target::World(HOOP));
                anim.play(Anim::Idle);
            }
            Step::Play | Step::Buzzer if c.walk < 1.0 && k > 0 => {
                // Rodea el carro por fuera y llega por detrás.
                let u = c.walk.max(0.0);
                if c.walk > 0.0 {
                    let out = (u.min(1.0 - u) * 4.2).min(1.0);
                    let turn = ease(((u - 0.10) / 0.80).clamp(0.0, 1.0));
                    let to = on_arc(angle(k - 1) + (angle(k) - angle(k - 1)) * turn, RANGE + DETOUR * out * out * (3.0 - 2.0 * out));
                    let d = to - t.translation;
                    let face = if u > 0.86 || d.length() < 1e-4 { facing(HOOP - to) } else { facing(d) };
                    t.rotation = t.rotation.slerp(face, 1.0 - (-14.0 * dt).exp());
                    t.translation = to;
                    anim.play(Anim::Idle);
                }
                anim.look = None;
                anim.release(Limb::RightHand);
            }
            Step::Play | Step::Buzzer => {
                let p = spot(k);
                t.translation = t.translation.lerp(p, 1.0 - (-16.0 * dt).exp());
                let face = facing(HOOP - p);
                t.rotation = t.rotation.slerp(face, 1.0 - (-14.0 * dt).exp());
                anim.look = Some(Target::World(HOOP));
                match (c.hand, ball) {
                    (Hand::Reach(_), Some(b)) => {
                        anim.reach(Limb::RightHand, Target::World(b));
                        anim.look = Some(Target::World(b));
                    }
                    (Hand::Hold(_), _) => {
                        anim.release(Limb::RightHand);
                        anim.play(Anim::HoldBall);
                        // Con el botón pulsado ya lo tiene arriba, a punto.
                        let ctl = court.control(i);
                        let draw = if court.bot(i) || c.auto { 0.75 } else if ctl.source == Source::Keys { 0.35 + 0.6 * ctl.draw } else { 0.75 };
                        anim.wind(Action::JumpShot, draw);
                    }
                    (Hand::Free(x), Some(b)) if x > 0.30 && c.step == Step::Play => {
                        // La mano ya va hacia el siguiente.
                        anim.play(Anim::Idle);
                        anim.reach(Limb::RightHand, Target::World(b + Vec3::Y * 0.16));
                    }
                    _ => anim.release(Limb::RightHand),
                }
            }
            _ => {
                anim.release(Limb::RightHand);
                anim.unwind();
                anim.look = None;
                anim.play(c.joys[i].unwrap_or(Anim::Idle));
            }
        }
    }
}

/// Anda o corre hasta un sitio y se queda mirando hacia donde toca.
fn stride(t: &mut Transform, goal: Transform, speed: f32, dt: f32) {
    let d = (goal.translation - t.translation).with_y(0.0);
    let far = d.length();
    if far > 0.02 {
        t.translation += d * (speed * dt / far).min(1.0);
    }
    let face = if far > 0.4 { facing(d) } else { goal.rotation };
    t.rotation = t.rotation.slerp(face, 1.0 - (-10.0 * dt).exp());
}

/// Balones y red, donde toca.
fn props(c: &mut Contest, s: &mut Stuff, dt: f32) {
    let i = c.order[c.queue.saturating_sub(1)];
    let hold = s.actors.iter().find(|a| a.0.0 == i).map(|a| a.1.transform_point(in_hands(a.2)));
    let away = matches!(c.step, Step::Enter | Step::Play) && c.cart() == 0;
    c.second = (c.second + if away { -dt } else { dt } / 0.35).clamp(0.0, 1.0);
    let grown = pop(c.second).max(1e-3);
    s.second.iter_mut().for_each(|mut t| t.scale = Vec3::splat(grown));
    for (l, mut t) in &mut s.balls {
        let x = &mut c.shells[l.0];
        let mut size = 1.0;
        let (at, turn) = match x.place {
            Place::Shelf(age) => {
                x.place = Place::Shelf(age + dt);
                size = pop(((age + 0.1) / 0.35).clamp(0.0, 1.0)) * if l.0 / EACH == 1 { grown } else { 1.0 };
                (shelf(l.0), Quat::from_rotation_y(l.0 as f32 * 1.7) * Quat::from_rotation_x(l.0 as f32))
            }
            Place::Hand => {
                let k = if let Hand::Reach(left) = c.hand { 1.0 - left / 0.20 } else { 1.0 };
                let to = hold.unwrap_or(x.from);
                (x.from.lerp(to, ease(k)) + Vec3::Y * 0.10 * (k * std::f32::consts::PI).sin(), t.rotation)
            }
            Place::Air | Place::Done(_) => {
                if let Place::Done(t) = x.place {
                    size = ((3.0 - t) / 0.4).clamp(0.0, 1.0);
                }
                (x.sim.at, x.sim.turn)
            }
            Place::Gone => {
                size = 0.0;
                (t.translation, t.rotation)
            }
        };
        *t = Transform { translation: at, rotation: turn, scale: Vec3::splat(size.max(1e-3)) };
    }
    sway(&mut c.net, dt);
    for (n, mut t) in &mut s.nets {
        if n.0 {
            t.scale = net_shape(c.net.0);
        }
    }
}

/// Muelle de la red.
pub fn sway(net: &mut (f32, f32), dt: f32) {
    let steps = (dt / 0.01).ceil().max(1.0);
    for _ in 0..steps as usize {
        let h = dt / steps;
        net.1 += (-190.0 * net.0 - 7.5 * net.1) * h;
        net.0 += net.1 * h;
    }
}

/// Cómo se deforma la red con ese tirón: se estira, se encoge y se abre.
pub fn net_shape(k: f32) -> Vec3 {
    let k = k.clamp(-0.45, 0.6);
    Vec3::new(1.0 - 0.35 * k, 1.0 + 0.55 * k, 1.0 - 0.35 * k)
}

/// Aparece con un pequeño rebote.
fn pop(k: f32) -> f32 {
    ease(k) * (1.0 + 0.25 * (k * std::f32::consts::PI).sin())
}

fn board(kit: &mut Kit, court: &mut Court, c: &Contest, s: &mut Stuff) {
    let n = court.n();
    for i in 0..n {
        court.hud.scores[i] = c.cards[i].points().to_string();
        // Lo del desempate, debajo: no cambia los puntos del minuto.
        let mut extra: Vec<String> = c.extras[i].iter().map(u32::to_string).collect();
        if let Some(x) = c.extra.as_ref().filter(|_| court.game.turn == Some(i) && matches!(c.step, Step::Enter | Step::Play | Step::Buzzer)) {
            extra.push(x.points().to_string());
        }
        court.hud.notes[i] = if extra.is_empty() { String::new() } else { format!("y {}", extra.join(" · ")) };
    }
    let on = matches!(c.step, Step::Enter | Step::Play | Step::Buzzer);
    let left = c.clock.max(0.0).ceil() as u32;
    let points = c.sheet(c.order[c.queue.saturating_sub(1)]).points();
    let want = [scene::figures(left), scene::figures(points)];
    for (d, mut m) in &mut s.digits {
        let mesh = scene::digit(kit, want[d.0][d.1]);
        if m.0 != mesh {
            m.0 = mesh;
        }
    }
    let Some(i) = court.game.turn.filter(|_| on) else {
        (court.hud.clock, court.hud.subtitle, court.hud.hint) = (String::new(), String::new(), String::new());
        court.hud.gauges.clear();
        ["carros", "racha", "fuerza"].into_iter().for_each(|k| court.hud.drop(k));
        return;
    };
    court.hud.clock = left.to_string();
    court.hud.subtitle = if c.extra.is_some() { "Desempate".into() } else { format!("Carro {} de {CARTS}", c.cart() + 1) };
    let shots = c.sheet(i).shots.iter().skip(c.first() * EACH).copied().collect();
    court.hud.pin("carros", 0, None, Corner::TopLeft, Plate::Racks { shots, carts: c.last() + 1 - c.first(), each: EACH });
    let hot = c.sheet(i).hot();
    if hot >= 3 {
        court.hud.pin("racha", 0, None, Corner::TopLeft, Plate::Combo { n: hot as u32, text: "¡Seguidos!".into() });
    } else {
        court.hud.drop("racha");
    }
    let bot = court.bot(i);
    if bot {
        court.hud.drop("fuerza");
    } else {
        // La fuerza que lleva, o la del último tiro, y cuál era la buena.
        let ctl = court.control(i);
        let power = if ctl.source == Source::Keys && ctl.grip { ctl.held.min(0.88) / 0.8 } else { c.last.map_or(0.0, |l| l.0) };
        let a = feel::aid_of(&court.session, court.level(), i);
        let k = |v: f32| (v / 1.3).clamp(0.0, 1.0);
        let good = (power - c.usual[i]).abs() < a.slack;
        let g = Gauge { label: "Fuerza".into(), value: (k(power) * 50.0).round() / 50.0, color: if good { hex(0x35c98f) } else { hex(0xff8a5c) }, sweet: Some((k(c.usual[i] - a.slack), k(c.usual[i] + a.slack))) };
        court.hud.pin("fuerza", 0, None, Corner::BottomLeft, Plate::Power(g));
    }
    let last = c.queue == n && n > 1 && c.extra.is_none();
    court.hud.hint = if bot && !court.people().is_empty() && !c.hurry {
        "Pulsa una tecla para ir más deprisa".into()
    } else if !bot && !c.started && c.step == Step::Play {
        "Coge un balón y tira".into()
    } else if !bot && c.idle > WARN && !c.auto {
        "¡Tira o tirará solo!".into()
    } else if let Some(p) = rules::needs(&c.cards, i).filter(|p| last && c.next >= EACH * 3 && c.cards[i].most() >= c.cards[i].points() + p) {
        if p == 1 { "¡Un punto más y gana!".into() } else { format!("Hacen falta {p} puntos para ganar") }
    } else {
        String::new()
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carts_stay_clear_of_the_shooter_and_the_way() {
        for k in 0..CARTS {
            let (p, c) = (spot(k), cart_at(k));
            assert!(p.xz().distance(c.translation.xz()) > 0.6);
            for b in 0..EACH {
                let q = shelf(k * EACH + b);
                assert!(p.distance(q.with_y(0.0)) < 1.0, "se alcanza el {b} del carro {k}");
                // El balón no roza el tiro.
                assert!(q.xz().distance(p.xz()) > 0.45);
            }
            // Siempre se tira de tres y desde dentro de la pista.
            assert!(p.xz().distance(HOOP.xz()) > scene::THREE && p.x.abs() < 7.2, "{p}");
        }
    }

    #[test]
    fn camera_sees_shooter_and_hoop() {
        for k in 0..CARTS {
            let (eye, look, fov) = behind(angle(k));
            let view = Transform::from_translation(eye).looking_at(look, Vec3::Y);
            assert!(eye.x.abs() < 8.9, "se mete en la grada: {eye}");
            let top = ((spot(k) + HOOP) / 2.0).with_y(4.7);
            for p in [HOOP + Vec3::Y * 0.9, spot(k) + Vec3::Y * 0.75, spot(k) + Vec3::Y * 2.2, top] {
                let q = view.rotation.inverse() * (p - eye);
                let (x, y) = (q.x / -q.z / (fov / 2.0).tan() / (16.0 / 9.0), q.y / -q.z / (fov / 2.0).tan());
                assert!(p.xz() != spot(k).xz() || x.abs() < 0.45, "quien tira, muy a un lado: {x:.2}");
                assert!(q.z < 0.0 && x.abs() < 0.72 && (-0.66..0.92).contains(&y), "carro {k}: {p} cae en {x:.2}, {y:.2}");
            }
        }
    }

    #[test]
    fn a_full_round_fits_in_a_minute() {
        // Lo que tarda cada balón: coger, apuntar un segundo y soltar; y cuatro carreras.
        let ball = 0.26 + 0.20 + 1.0 + FLICK;
        assert!(ball * EACH as f32 + 2.0 < EXTRA_SECONDS);
        assert!(ball * BALLS as f32 + (RUN + 0.3) * 4.0 < SECONDS);
    }

    #[test]
    fn the_net_comes_back_to_rest() {
        let mut n = (0.0, 5.5);
        let mut top = 0.0f32;
        for _ in 0..120 {
            sway(&mut n, 1.0 / 60.0);
            top = top.max(n.0);
        }
        assert!((0.15..0.6).contains(&top) && n.0.abs() < 0.02, "{top} {n:?}");
        let mut slow = (0.0, 5.5);
        (0..40).for_each(|_| sway(&mut slow, 0.05));
        assert!(slow.0.abs() < 0.05);
    }
}
