//! Lo que comparten todas las partidas de bolos: colocarse, balancear, soltar, seguir la bola,
//! recoger los bolos y volver al sitio. Cada actividad pone sus reglas encima: arranca un turno
//! con `Stage::invite`, llama a `Stage::run` en cada fotograma y atiende a los `Event`.
//!
//! ```ignore
//! let mut stage = Stage::new(&mut kit, &session, Setup { lanes: vec![Rig { x: 0.0, world, light: false }], feel: Feel::CLASSIC, table: true, half: lane::HALF });
//! stage.invite(&mut hall.court, 0, 0);
//! match stage.run(&mut hall, "Tira al bolsillo") {
//!     Some(Event::Thrown(launch)) => …,            // velocidad y efecto
//!     Some(Event::Done(result)) => …,              // cuántos han caído y cuáles quedan
//!     None => {}
//! }
//! ```

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::alley::{self, LIFT};
use super::lane::{self, LANE};
use super::physics::{Hit, Kind, Launch, World};
use super::throw;
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::anim::{joy, woe};
use crate::avatar::{Action, Anim, AvatarAnim, Target};
use crate::gear::{self, Look, Piece, RIGHT};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Pose, Source, Swing};
use crate::network::{Haptic, Pad, PadKey};
use crate::play::crowd::{self, Mood};
use crate::play::intro::Skip;
use crate::play::replay::{Recorded, Replay};
use crate::play::{Actor, Court, fx, gauss};
use crate::state::*;
use crate::ui::scenery::CameraRig;

/// Aviso y tope de cada turno, en segundos: pasado el tope, la bola sale sola.
const WARN: f32 = 12.0;
const LIMIT: f32 = 20.0;
/// Lo que tarda el brazo en soltar la bola desde que llega el gesto.
pub const SWING: f32 = 0.26;
/// Dónde pisa quien tira: antes de lanzar y al soltar. La mano queda a un lado.
const STAND: f32 = 1.35;
const FOUL: f32 = 0.30;
const HAND: Vec3 = Vec3::new(0.21, 0.42, -0.34);

/// Cómo responde la pista al gesto.
#[derive(Clone, Copy, Debug)]
pub struct Feel {
    /// Radianes de un brazo del todo cruzado.
    pub aim: f32,
    /// Con las flechas del teclado solo se pide efecto; el rumbo compensa esta parte.
    pub counter: f32,
    /// A qué velocidad corre el mundo hasta que la bola llega a los bolos.
    pub haste: f32,
}

impl Feel {
    pub const CLASSIC: Feel = Feel { aim: throw::AIM, counter: 0.0, haste: 1.25 };
    pub const GIANT: Feel = Feel { aim: 0.12, counter: 0.0, haste: 1.15 };
    pub const TRICKS: Feel = Feel { aim: super::courses::AIM, counter: 0.62, haste: 1.3 };
}

/// Todo lo que necesita una partida, en un solo parámetro de sistema.
#[derive(SystemParam)]
pub struct Hall<'w, 's> {
    pub court: Court<'w, 's>,
    pub kit: Kit<'w, 's>,
    pub rig: ResMut<'w, CameraRig>,
    pub replay: ResMut<'w, Replay>,
    pub mood: ResMut<'w, Mood>,
    pub loops: ResMut<'w, Loops>,
    skip: Skip<'w, 's>,
    actors: Query<'w, 's, (Entity, &'static Actor, &'static mut AvatarAnim, &'static mut Transform), Without<Prop>>,
    props: Query<'w, 's, (&'static mut Transform, &'static mut Visibility), With<Prop>>,
}

/// Lo que mueve la partida, y no es un avatar.
#[derive(Component)]
pub struct Prop;

/// Una pista en juego.
pub struct Run {
    pub world: World,
    /// Dónde cae en la sala.
    pub x: f32,
    pins: Vec<Entity>,
    /// Lo que se mueve solo: aspas y compuertas, con su pieza en la física.
    movers: Vec<(usize, Entity)>,
    rake: Option<Entity>,
    table: Option<Entity>,
    lights: Vec<Entity>,
    /// Recogida en marcha: segundos que lleva y si los bolos que quedan siguen valiendo.
    machine: Option<(f32, bool)>,
    /// Lo que planta la máquina la próxima vez, si no son los de siempre.
    next: Option<Vec<Option<Vec2>>>,
    /// Hasta dónde llega la barredora.
    deep: f32,
    light: bool,
    lamp: Entity,
}

impl Run {
    /// Monta lo que se mueve de una pista: bolos, máquina, luces y obstáculos.
    fn lay(kit: &mut Kit, root: Entity, r: Rig, table: bool, half: f32) -> Self {
        let pins: Vec<Entity> = r.world.pins.iter().map(|_| alley::pin(kit, r.light)).collect();
        let rake = Some(alley::rake(kit, half));
        let lights = if table && half < 0.6 { alley::lights(kit, r.x) } else { vec![] };
        let table = table.then(|| alley::table_of(kit, half));
        let movers = r.world.solids.iter().enumerate().filter(|(_, s)| s.motion != default()).map(|(k, s)| {
            let mut g = Geo::new();
            alley::solid(&mut g, &super::physics::Solid { at: Vec3::ZERO, rot: Quat::IDENTITY, ..*s });
            (k, kit.toy(g, Transform::IDENTITY))
        }).collect::<Vec<_>>();
        let deep = r.world.pins.iter().map(|p| -p.spot.y).fold(LANE, f32::max);
        let lamp = alley::glow(kit, r.x, LANE.max(deep - 1.0));
        let run = Self { deep, world: r.world, x: r.x, pins, movers, rake, table, lights, machine: None, next: None, light: r.light, lamp };
        let all = run.entities();
        for e in &all {
            kit.commands.entity(*e).insert((Prop, Visibility::Inherited));
        }
        for e in &run.pins {
            kit.commands.entity(*e).insert(Recorded);
        }
        kit.adopt(root, &all);
        run
    }

    fn entities(&self) -> Vec<Entity> {
        self.pins.iter().chain(&self.rake).chain(&self.table).chain(&self.lights).chain(self.movers.iter().map(|m| &m.1)).chain([&self.lamp]).copied().collect()
    }

    /// ¿Aún no están los bolos como van a quedar?
    pub fn sweeping(&self) -> bool {
        self.machine.is_some_and(|m| m.0 <= SWEPT)
    }

}

pub struct Rig {
    pub x: f32,
    pub world: World,
    /// Bolos ligeros, para cuando son muchos.
    pub light: bool,
}

pub struct Setup {
    pub lanes: Vec<Rig>,
    pub feel: Feel,
    /// Recoge con mesa y barredora (pistas de siempre) o solo con la barredora.
    pub table: bool,
    pub half: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Idle,
    /// Va a su sitio o ya está en él, con la bola en la mano.
    Aim,
    /// Brazo adelante: segundos hasta que la suelta.
    Swing(f32, Launch),
    /// Segundos desde que la soltó.
    Roll(f32),
    /// Se ve lo que ha pasado.
    After(f32),
}

/// Resultado de una bola.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    pub launch: Launch,
    pub before: usize,
    pub down: usize,
    /// Bolos que siguen en pie.
    pub left: usize,
    /// ¿Ha rozado algún obstáculo?
    pub bumped: bool,
    /// Se fue por el canalón sin tocar un bolo.
    pub gutter: bool,
    /// ¿Ha pasado por el camino largo? (lo mira cada pista con `Stage::spy`).
    pub spied: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Thrown(Launch),
    Done(Outcome),
}

#[derive(Resource)]
pub struct Stage {
    pub lanes: Vec<Run>,
    /// Pista en la que se juega.
    pub on: usize,
    pub feel: Feel,
    root: Entity,
    step: Step,
    player: usize,
    /// Cuánto se ha movido a un lado para apuntar.
    shift: f32,
    /// Bola en la mano y la de cada uno rodando.
    held: Option<Entity>,
    balls: Vec<Entity>,
    /// Bolas que vuelven: cuándo asoma cada una por la boca del retorno.
    back: Vec<Option<f32>>,
    /// El gesto llegó antes de que estuviera colocado: se guarda.
    pending: Option<Swing>,
    warned: bool,
    /// Lo más atrás que ha llevado el brazo en este agarre.
    pulled: f32,
    /// La CPU: cuándo tira y su tiro ya pensado.
    pub plan: Option<Launch>,
    wait: f32,
    thrown: Launch,
    before: usize,
    bumped: bool,
    spied: bool,
    /// Vigila la bola: devuelve verdadero si pasa por donde se dice.
    pub spy: Option<fn(Vec3) -> bool>,
    /// Lo que gritan los bolos: impactos del fotograma anterior, para el sonido.
    crash: f32,
    last: Option<Outcome>,
    /// Bolos en pie y cuánto hace que no cae ninguno.
    calm: (usize, f32),
    spots: Vec<Vec3>,
    /// A qué lado queda el retorno de bolas.
    rack: f32,
    five: Option<(usize, usize)>,
    t: f32,
    /// ¿Se ha pulsado algo en este fotograma?
    pub pressed: bool,
    /// Alguien ha pedido que los turnos de la CPU vayan más deprisa.
    hurry: bool,
    /// Bolas repartidas.
    dealt: usize,
}

/// A qué velocidad va el turno de la CPU: sola no se entretiene, y menos cuantos más juegan.
fn haste(bot: bool, hurry: bool, n: usize) -> f32 {
    match (bot, hurry) {
        (false, _) => 1.0,
        (_, true) => 2.2,
        _ => [1.0, 1.0, 1.15, 1.3, 1.4][(n / 2).min(4)],
    }
}

/// Sitio en el que espera cada uno: a los lados, donde se les ve sin que tapen.
fn spot(i: usize, n: usize) -> Vec3 {
    let k = if i.is_multiple_of(2) { -1.0f32 } else { 1.0 };
    let row = (i / 2) as f32;
    let z = if n > 4 { 0.75 + 0.55 * (i / 2 % 2) as f32 } else { 0.9 };
    Vec3::new(k * (2.35 + row * 0.82), LIFT, z)
}

impl Stage {
    pub fn new(kit: &mut Kit, session: &Session, setup: Setup) -> Self {
        let root = fx::scene_root(kit);
        let n = session.len();
        let mut kids = vec![];
        let mut lanes = vec![];
        for r in setup.lanes {
            lanes.push(Run::lay(kit, root, r, setup.table, setup.half));
        }
        // Con una sola pista en medio, el retorno va a la derecha.
        let rack = if lanes.len() == 1 { 1.68 } else { 0.0 };
        if rack > 0.0 {
            kids.push(alley::rack(kit, rack));
        }
        // Público a los dos lados, tras la barandilla.
        for k in [-1.0f32, 1.0] {
            let at = Transform::from_xyz(k * 8.75, 0.2, -5.6).with_rotation(Quat::from_rotation_y(-k * FRAC_PI_2));
            kids.push(crowd::stand(kit, at, 10.6, 3));
        }
        // Luz cálida de las guirnaldas: de día ni se nota y de noche da ambiente.
        for z in [1.8, -5.5, -12.5] {
            kids.push(fx::lamp(kit, Vec3::new(0.0, LIFT + 3.2, z), hex(0xffc68a), 190_000.0, 9.5));
        }
        let balls: Vec<Entity> = (0..n).map(|i| {
            let e = gear::spawn(kit, Piece::BowlingBall, Look::plain(PLAYER_COLORS[i]), Transform::from_translation(alley::slot(i) + Vec3::new(rack, LIFT, 0.0)));
            kit.commands.entity(e).insert((Prop, Recorded, Visibility::Inherited));
            e
        }).collect();
        kids.extend(&balls);
        let spots: Vec<Vec3> = (0..n).map(|i| spot(i, n)).collect();
        for (i, at) in spots.iter().enumerate() {
            let e = fx::player(kit, session, i, Transform::from_translation(*at).with_rotation(resting(*at)), waiting(i));
            fx::name_over(kit, e, i, session, 1.95);
            kids.push(e);
        }
        kit.adopt(root, &kids);
        Self {
            lanes, on: 0, feel: setup.feel, root, step: Step::Idle, player: 0, shift: 0.0, held: None, balls, back: vec![Some(0.0); n], pending: None, warned: false, pulled: 0.0, plan: None, wait: 0.0,
            thrown: throw::pocket(false), before: 0, bumped: false, spied: false, spy: None, crash: 0.0, last: None, calm: (0, 0.0), spots, rack, five: None, t: 0.0, pressed: false, hurry: false, dealt: 0,
        }
    }

    pub fn root(&self) -> Entity {
        self.root
    }

    /// ¿Se está viendo el resultado de una bola, o nadie tiene el turno?
    pub fn resting(&self) -> bool {
        matches!(self.step, Step::Idle)
    }

    /// Cambia la pista por otra: las diez de obstáculos se juegan en el mismo sitio.
    pub fn relay(&mut self, kit: &mut Kit, world: World) {
        let old = &self.lanes[self.on];
        old.entities().into_iter().for_each(|e| kit.commands.entity(e).despawn());
        let rig = Rig { x: old.x, world, light: old.light };
        self.lanes[self.on] = Run::lay(kit, self.root, rig, true, super::courses::HALF);
        self.step = Step::Idle;
    }

    /// Bolos que van cayendo con la bola que está en juego.
    pub fn falling(&self) -> Option<usize> {
        matches!(self.step, Step::Roll(_) | Step::After(_)).then(|| self.before.saturating_sub(self.lanes[self.on].world.standing()))
    }

    /// ¿Lleva la CPU un momento colocada, lista para tirar en cuanto vea el hueco?
    pub fn ripe(&self) -> bool {
        self.t > self.wait + 0.9
    }

    pub fn aiming(&self) -> bool {
        self.step == Step::Aim
    }

    pub fn lane(&mut self) -> &mut Run {
        &mut self.lanes[self.on]
    }

    /// Da la bola a un jugador en una pista. Vale también para que repita el mismo.
    pub fn invite(&mut self, court: &mut Court, player: usize, on: usize) {
        if court.game.turn != Some(player) {
            court.begin_turn(player);
            self.shift = 0.0;
        } else {
            // La segunda bola no pide centrar otra vez, pero sí estrena reloj.
            let centered = court.game.centered[player];
            court.begin_turn(player);
            court.game.centered[player] = centered;
        }
        (self.player, self.on, self.step) = (player, on, Step::Aim);
        (self.pending, self.warned, self.pulled, self.plan) = (None, false, 0.0, None);
        self.dealt += 1;
        self.wait = 0.55 + 0.35 * rand::random::<f32>();
        self.t = 0.0;
    }

    /// Al principio, cómo no esperar a la CPU.
    pub fn nudge(&self, court: &Court) -> String {
        let bot = court.game.turn.is_some_and(|i| court.bot(i));
        if bot && !self.hurry && !court.people().is_empty() && self.dealt <= 2 * court.n() { "Pulsa una tecla para ir más deprisa".into() } else { String::new() }
    }

    /// Recoge los bolos de una pista. Con `keep`, los que siguen en pie se quedan.
    pub fn collect(&mut self, on: usize, keep: bool) {
        self.lanes[on].machine = Some((0.0, keep));
    }

    /// Recoge y deja en pie otros bolos: uno por sitio, o ninguno.
    pub fn plant(&mut self, on: usize, spots: Vec<Option<Vec2>>) {
        self.collect(on, false);
        self.lanes[on].next = Some(spots);
    }

    /// Un paso de la partida. `tip` es lo que se lee en el mando de quien tira.
    pub fn run(&mut self, h: &mut Hall, tip: &str) -> Option<Event> {
        self.pressed = h.skip.pressed();
        let bot = h.court.game.turn.is_some_and(|i| h.court.bot(i));
        // Lo pedido vale hasta que le toque a una persona.
        self.hurry = bot && (self.hurry || self.pressed && self.step != Step::Idle);
        let n = h.court.n();
        let dt = h.court.dt() * if h.court.people().is_empty() { 1.0 } else { haste(bot, self.hurry, n) };
        self.t += dt;
        let moves = h.court.moves();
        let out = match self.step {
            Step::Idle => None,
            Step::Aim => self.aim(h, tip, &moves, dt),
            Step::Swing(t, l) => self.swing(h, t - dt, l),
            Step::Roll(t) => self.roll(h, t + dt, dt),
            Step::After(t) => {
                self.step = if t > 0.0 { Step::After(t - dt) } else { Step::Idle };
                None
            }
        };
        for k in 0..self.lanes.len() {
            self.service(h, k, dt);
        }
        self.people(h, dt);
        self.draw(h, dt);
        out
    }

    fn origin(&self) -> Vec3 {
        Vec3::new(self.lanes[self.on].x, LIFT, 0.0)
    }

    /// Se coloca, apunta y espera el gesto.
    fn aim(&mut self, h: &mut Hall, tip: &str, moves: &[(usize, Act)], dt: f32) -> Option<Event> {
        let me = self.player;
        let ready = h.court.ready();
        self.shot(h);
        self.hand_ball(h);
        if !ready {
            return None;
        }
        let t = h.court.turn_time();
        // La máquina recoge deprisa, pero no se tira contra ella.
        let clear = self.lanes[self.on].machine.is_none_or(|m| m.0 > 1.2);
        let placed = h.actors.iter().find(|a| a.1.0 == me).is_some_and(|a| (a.3.translation - self.stand()).length() < 0.45);
        let swing = if h.court.bot(me) {
            self.think(h, t, clear && placed)
        } else {
            self.listen(h, tip, moves, t, dt)
        };
        if let Some(s) = swing {
            self.pending = Some(s);
        }
        if !(clear && placed) {
            return None;
        }
        let launch = match self.pending.take() {
            Some(s) => {
                let l = throw::launch(&s, self.shift, self.feel.aim);
                // Entre obstáculos no hay un rumbo bueno al que corregir.
                if h.court.session.aided(me) && self.feel.counter == 0.0 { throw::steer(&self.lanes[self.on].world, l) } else { l }
            }
            None => self.plan.take_if(|_| h.court.bot(me) && t > self.wait + 0.5)?,
        };
        self.step = Step::Swing(SWING, launch);
        h.actors.iter_mut().filter(|a| a.1.0 == me).for_each(|mut a| {
            a.2.strike(Action::Bowl, SWING);
        });
        sfx(&mut h.kit.commands, Sfx::Whoosh);
        None
    }

    /// Lo que hace la persona: moverse a los lados, balancear y soltar.
    fn listen(&mut self, h: &mut Hall, tip: &str, moves: &[(usize, Act)], t: f32, dt: f32) -> Option<Swing> {
        let me = self.player;
        let c = *h.court.control(me);
        let mut out = None;
        for (_, act) in moves.iter().filter(|m| m.0 == me) {
            match act {
                Act::Throw(s) => {
                    let arrows = c.source == Source::Keys && c.lean.x.abs() > 0.1;
                    out = Some(if arrows { s.side(-s.spin * self.feel.counter) } else { *s });
                }
                Act::Key(k @ (0 | 1)) => self.shift = (self.shift + if *k == 0 { -0.1 } else { 0.1 }).clamp(-throw::SHIFT, throw::SHIFT),
                // Un gesto entrecortado también vale: si echó el brazo atrás y soltó, la bola sale floja.
                Act::Drop if self.pulled > 0.45 => out = Some(Swing::new(0.25 + 0.3 * self.pulled)),
                Act::Grab => self.pulled = 0.0,
                _ => {}
            }
        }
        if c.grip {
            self.pulled = self.pulled.max(c.draw);
        } else {
            let on = c.source != Source::Sensors || Pose::of(c.blade) == Pose::Flat;
            let v = if on { (c.lean.x.abs() - 0.22).max(0.0).copysign(c.lean.x) } else { 0.0 };
            self.shift = (self.shift + v * 1.1 * dt).clamp(-throw::SHIFT, throw::SHIFT);
        }
        let (warn, top) = h.court.limits(me, WARN, LIMIT);
        let late = t > warn;
        if late && !self.warned {
            self.warned = true;
            h.court.buzz(me, Haptic::Turn);
            sfx(&mut h.kit.commands, Sfx::Tick);
        }
        let end = top + if c.grip { 4.0 } else { 0.0 };
        if out.is_none() && self.pending.is_none() && t > end {
            out = Some(Swing::new(0.3).side(gauss(0.0, 0.2)));
        }
        let key = |label: &str, off: bool| PadKey { label: label.into(), off, ..default() };
        let title = if late { format!("Tira ya: {}", (end - t).ceil().max(0.0)) } else { "¡Te toca!".to_string() };
        let keys = vec![key("Izquierda", self.shift < -throw::SHIFT + 0.01), key("Derecha", self.shift > throw::SHIFT - 0.01)];
        // En cuanto hay tiro, aunque falte colocarse, el mando descansa.
        h.court.pad(me, title, tip, out.is_none() && self.pending.is_none(), Pad::new(Gesture::Bowl).grip("Coger la bola").keys(keys));
        if out.is_some() {
            h.court.buzz(me, Haptic::Good);
        }
        out
    }

    /// La CPU se coloca y espera su momento. El tiro lo pone la actividad en `plan`.
    fn think(&mut self, h: &mut Hall, t: f32, set: bool) -> Option<Swing> {
        if let Some(l) = self.plan {
            self.shift += (l.x.clamp(-throw::SHIFT, throw::SHIFT) - self.shift) * (1.0 - (-7.0 * h.court.dt()).exp());
        }
        if set && t > self.wait {
            let k = ((t - self.wait) / 0.5).clamp(0.0, 1.0);
            h.actors.iter_mut().filter(|a| a.1.0 == self.player).for_each(|mut a| a.2.wind(Action::Bowl, k));
        }
        // Sin tiro pensado a tiempo, sale recta antes que quedarse parada.
        (self.plan.is_none() && t > 6.0).then(|| Swing::new(0.6).side(gauss(0.0, 0.2)))
    }

    fn stand(&self) -> Vec3 {
        self.origin() + Vec3::new(self.shift - HAND.x, 0.0, STAND)
    }

    /// Le pone la bola en la mano y guarda la que esperaba en el retorno.
    fn hand_ball(&mut self, h: &mut Hall) {
        let me = self.player;
        let Some((e, _, mut a, at)) = h.actors.iter_mut().find(|a| a.1.0 == me) else { return };
        if self.held.is_none() && (at.translation - self.stand()).length() < 1.2 {
            let big = self.lanes[self.on].world.size.0 / super::physics::BALL;
            let b = gear::hold(&mut h.kit, e, RIGHT, Piece::BowlingBall, Look::plain(PLAYER_COLORS[me]));
            if big > 1.1 {
                // `hold` la ajusta a la mano; esta es más gorda.
                h.kit.commands.queue(move |world: &mut bevy::prelude::World| {
                    if let Some(mut t) = world.get_mut::<Transform>(b) {
                        t.scale *= big;
                        t.translation.x += (big - 1.0) * super::physics::BALL;
                    }
                });
            }
            (self.held, self.back[me]) = (Some(b), None);
            a.play(Anim::BowlReady);
        }
        let c = h.court.control(me);
        if !h.court.bot(me) && self.held.is_some() {
            if c.grip { a.wind(Action::Bowl, c.draw.max(0.12)) } else { a.relax() }
        }
        a.look = Some(Target::World(self.origin() + Vec3::new(0.0, 0.3, -LANE)));
    }

    /// Brazo adelante. Al soltar, la bola pasa de la mano a la física.
    fn swing(&mut self, h: &mut Hall, t: f32, l: Launch) -> Option<Event> {
        if t > 0.0 {
            self.step = Step::Swing(t, l);
            return None;
        }
        self.release(h, l);
        Some(Event::Thrown(l))
    }

    fn release(&mut self, h: &mut Hall, l: Launch) {
        self.held.take().into_iter().for_each(|b| h.kit.commands.entity(b).despawn());
        h.actors.iter_mut().filter(|a| a.1.0 == self.player).for_each(|mut a| a.2.clench = [0.0; 2]);
        let run = &mut self.lanes[self.on];
        run.world.knocks.clear();
        self.before = run.world.standing();
        run.world.launch(l);
        self.thrown = l;
        (self.bumped, self.spied, self.crash, self.calm) = (false, false, 0.0, (0, 0.0));
        self.step = Step::Roll(0.0);
        sfx_with(&mut h.kit.commands, Sfx::BallDown, 0.55 + 0.06 * l.speed, 1.15 - 0.03 * l.speed);
        h.court.buzz(self.player, Haptic::Hit);
        let at = self.origin() + Vec3::new(l.x, 0.03, -0.1);
        fx::burst(&mut h.kit, at, hex(0xfff0d0), 5, 0.035, 0.8);
    }

    /// La bola rueda y los bolos vuelan hasta que ya no va a caer ninguno más.
    fn roll(&mut self, h: &mut Hall, t: f32, dt: f32) -> Option<Event> {
        self.step = Step::Roll(t);
        let o = self.origin();
        let many = self.lanes[self.on].pins.len() > 20;
        let run = &mut self.lanes[self.on];
        let ball = run.world.ball?;
        let front = -LANE + 1.6;
        run.world.advance(dt * if ball.pos.z > front { self.feel.haste } else { 1.0 });
        let ball = run.world.ball?;
        self.spied |= self.spy.is_some_and(|f| f(ball.pos));
        self.noises(h, o, many);
        // Rumor de la bola por la madera.
        if ball.pos.y < 0.4 && ball.pos.z > -LANE - 1.0 {
            let v = ball.vel.length();
            h.loops.hum(Loop::Roll, 0, (v / 9.0).clamp(0.0, 1.0) * if many { 1.0 } else { 0.75 }, (0.65 + 0.045 * v) * if many { 0.7 } else { 1.0 });
        }
        self.follow(h, ball.pos + o, ball.vel);
        let run = &self.lanes[self.on].world;
        let past = ball.pos.z < -self.lanes[self.on].deep - 0.75 || ball.pos.y < -0.2;
        let stuck = ball.vel.length() < 0.35 && t > 1.5;
        let touched = run.pins.iter().any(|p| !p.asleep || !p.standing(run.deck));
        let limit = if many { 9.5 } else { 8.0 };
        let up = run.standing();
        self.calm = if self.calm.0 == up { (up, self.calm.1 + dt) } else { (up, 0.0) };
        // Un bolo que se queda temblando no hace esperar a nadie.
        let still = run.settled() || self.calm.1 > 1.2;
        if !((past || stuck) && still || t > limit) {
            return None;
        }
        let left = run.standing();
        let out = Outcome { launch: self.thrown, before: self.before, down: self.before.saturating_sub(left), left, bumped: self.bumped, gutter: !touched && self.before == left, spied: self.spied };
        self.last = Some(out);
        self.react(h, &out);
        self.back[self.player] = Some(-1.4);
        self.step = Step::After(if out.down == 0 { 0.45 } else { 0.7 });
        Some(Event::Done(out))
    }

    /// Golpes de este fotograma: sonido, polvo y sacudida, en su justa medida.
    fn noises(&mut self, h: &mut Hall, o: Vec3, many: bool) {
        let run = &mut self.lanes[self.on];
        let knocks = std::mem::take(&mut run.world.knocks);
        let (mut wood, mut at) = (0.0f32, Vec3::ZERO);
        for k in &knocks {
            match k.hit {
                Hit::BallPin => {
                    wood += k.speed * 0.5;
                    at = k.at;
                }
                Hit::PinPin => wood += k.speed * if many { 0.05 } else { 0.12 },
                Hit::BallSolid(i) => match run.world.solids[i].kind {
                    Kind::Gutter if k.speed > 0.5 => sfx_with(&mut h.kit.commands, Sfx::Gutter, 0.8, 1.0),
                    Kind::Bumper => {
                        self.bumped |= run.world.solids[i].at.y > -0.05;
                        sfx_with(&mut h.kit.commands, Sfx::Bonk, (k.speed / 5.0).clamp(0.2, 1.0), 1.1);
                        fx::burst(&mut h.kit, k.at + o, hex(0xffd98a), 6, 0.03, 1.4);
                    }
                    _ => {}
                },
                Hit::PinSolid(_) => wood += k.speed * 0.02,
            }
        }
        // Un primer golpe seco y, detrás, el estruendo según lo que siga cayendo.
        self.crash = (self.crash - 0.5).max(0.0);
        if wood > 1.2 && wood > self.crash * 0.7 {
            self.crash = wood;
            let left = run.world.standing();
            let size = if wood > 9.0 || left < 3 && self.before > 7 { 2 } else { u8::from(wood > 3.0) };
            sfx_with(&mut h.kit.commands, Sfx::Pins(size), (0.35 + wood * 0.09).min(1.1), if many { 0.85 } else { 1.0 });
            h.rig.shake = h.rig.shake.max((wood * 0.006).min(if many { 0.09 } else { 0.05 }));
            if at != Vec3::ZERO {
                fx::burst(&mut h.kit, at + o, hex(0xffe9b8), if many { 9 } else { 6 }, 0.028, 1.6);
                if many { sfx_with(&mut h.kit.commands, Sfx::Quake, 0.35, 1.0) }
            }
        }
    }

    /// Alegría o chasco del que ha tirado y de los que miran.
    fn react(&mut self, h: &mut Hall, r: &Outcome) {
        let all = r.left == 0 && r.down > 0;
        let good = all || r.down * 10 >= r.before * 7;
        h.mood.cheer(if all { 0.9 } else if good { 0.35 } else { 0.0 });
        h.court.buzz(self.player, if good { Haptic::Good } else { Haptic::Bad });
        let me = self.player;
        for (_, a, mut anim, _) in &mut h.actors {
            anim.play(match (a.0 == me, all, good) {
                (true, true, _) => joy(me + r.before),
                (true, _, true) => Anim::FistPump,
                (true, ..) if r.down == 0 => woe(me + self.t as usize),
                (true, ..) => Anim::Hips,
                (_, true, _) => if a.0.is_multiple_of(2) { Anim::Cheer } else { Anim::Clap },
                (_, _, true) => Anim::Clap,
                _ => waiting(a.0),
            });
        }
        // Quien lo ha hecho bien choca la mano con el que tenga más cerca al volver.
        if good && self.spots.len() > 1 {
            let near = (0..self.spots.len()).filter(|k| *k != me).min_by(|a, b| self.spots[*a].distance(self.spots[me]).total_cmp(&self.spots[*b].distance(self.spots[me])));
            self.five = near.map(|k| (me, k));
        }
        sfx(&mut h.kit.commands, if all { Sfx::Cheer } else if good { Sfx::Clap } else if r.down == 0 { Sfx::Aww } else { Sfx::Pop });
    }

    /// Todos a su sitio: quien tira, a la línea; los demás, a los lados.
    fn people(&mut self, h: &mut Hall, dt: f32) {
        let busy = !matches!(self.step, Step::Idle);
        let ball = self.lanes[self.on].world.ball.filter(|_| matches!(self.step, Step::Roll(_))).map(|b| b.pos + self.origin());
        let here: Vec<Vec3> = { let mut v = vec![Vec3::ZERO; self.spots.len()]; h.actors.iter().for_each(|a| v[a.1.0] = a.3.translation); v };
        for (_, a, mut anim, mut t) in &mut h.actors {
            let mine = a.0 == self.player && busy;
            let goal = match self.step {
                Step::Aim if mine => self.stand(),
                Step::Swing(..) | Step::Roll(_) if mine => self.origin() + Vec3::new(self.shift - HAND.x, 0.0, FOUL),
                Step::After(_) if mine => t.translation,
                _ => self.spots[a.0],
            };
            let way = goal - t.translation;
            let far = way.length();
            // Al soltar entra en la falta de un paso largo.
            let speed = if matches!(self.step, Step::Swing(..)) && mine { (STAND - FOUL) / SWING * 0.8 } else if mine { 3.8 } else { 2.9 };
            let step = way.normalize_or_zero() * (speed * dt).min(far);
            t.translation += step;
            let walking = far > 0.12 && !(mine && far < 1.3);
            let face = if walking { Quat::from_rotation_y(way.x.atan2(way.z)) } else if mine { Quat::from_rotation_y(std::f32::consts::PI) } else { resting(self.spots[a.0]) };
            t.rotation = t.rotation.slerp(face, 1.0 - (-11.0 * dt).exp());
            if !mine {
                if walking && !matches!(anim.anim(), Anim::Idle | Anim::Hips) {
                    anim.play(Anim::Idle);
                }
                anim.look = Some(match ball {
                    Some(b) => Target::World(b),
                    None => Target::World(here[self.player] + Vec3::Y * 1.3),
                });
            } else if let Some(b) = ball {
                anim.look = Some(Target::World(b));
            }
        }
        // De vuelta en el sitio, la mano en alto.
        if let Some((a, b)) = self.five {
            let home = |k: usize| here[k].distance(self.spots[k]) < 0.3;
            if (self.player != a || !busy) && home(a) {
                for (_, who, mut anim, _) in &mut h.actors {
                    if (who.0 == a || who.0 == b) && !(busy && who.0 == self.player) {
                        anim.act(Action::HighFive);
                    }
                }
                self.five = None;
            }
        }
    }

    /// Deja a todos con su postura de espera al empezar otro turno.
    pub fn calm(&self, h: &mut Hall) {
        for (_, a, mut anim, _) in &mut h.actors {
            if a.0 != self.player {
                anim.play(waiting(a.0));
            }
        }
    }

    /// Fin de la partida: la cámara se va con quien ha ganado.
    pub fn farewell(&mut self, h: &mut Hall, winner: usize) {
        (self.step, self.player) = (Step::Idle, winner);
        let at = self.spots[winner];
        for (_, a, mut anim, _) in &mut h.actors {
            anim.play(if a.0 == winner { joy(winner) } else { Anim::Clap });
            anim.look = (a.0 != winner).then_some(Target::World(at + Vec3::Y * 1.4));
        }
        h.mood.cheer(1.0);
        h.rig.speed = 2.6;
        h.rig.aim(at + Vec3::new(-0.9 * at.x.signum(), 1.55, -3.4), at + Vec3::Y * 1.05, 0.62);
        fx::hooray(&mut h.kit, at + Vec3::Y * 2.6);
        h.court.hud.clock = "¡Se acabó!".into();
        (0..h.court.n()).for_each(|i| h.court.watch(i, "¡Se acabó!", "Mira la tele."));
    }

    // ------------------------------------------------------------ Cámara

    fn shot(&mut self, h: &mut Hall) {
        let o = self.origin();
        h.rig.speed = 3.2;
        let wide = if self.lanes[self.on].pins.len() > 20 { 0.35 } else { 0.0 };
        h.rig.aim(o + Vec3::new(0.62 + self.shift * 0.4, 2.15 + wide, 4.95 + wide), o + Vec3::new(self.shift * 0.35, -0.35, -8.0), 0.70);
    }

    /// Detrás de la bola, por encima de quien ha tirado y bajando con ella, y quieta en cuanto llega a los bolos.
    fn follow(&mut self, h: &mut Hall, ball: Vec3, vel: Vec3) {
        let o = self.origin();
        let many = self.lanes[self.on].pins.len() > 20;
        let stop = if many { -LANE + 5.0 } else { -LANE + 2.75 };
        let k = ((ball.z + LANE) / LANE).clamp(0.0, 1.0);
        let z = (ball.z + 3.3 + 1.2 * k + vel.z * 0.05).max(stop);
        let high = if many { 1.75 } else { 1.0 };
        h.rig.speed = 5.0;
        h.rig.aim(Vec3::new(o.x + (ball.x - o.x) * 0.5 * k + 0.30 + 0.45 * k, LIFT + high + (2.45 - high) * k, z), Vec3::new(o.x + (ball.x - o.x) * 0.35 * k, LIFT + 0.22, (ball.z - 6.0).max(-LANE - 0.5)), if many { 0.66 } else { 0.56 + 0.14 * k });
    }

    /// Vuelve a pasar la última jugada, desde el lado de los bolos.
    pub fn again(&self, h: &mut Hall, seconds: f32) {
        let o = self.origin();
        let many = self.lanes[self.on].pins.len() > 20;
        let deck = self.lanes[self.on].world.deck;
        let shot = if many { (o + Vec3::new(-1.9, 2.3, -LANE + 3.6), o + Vec3::new(0.3, 0.1, -LANE - 1.2), 0.8) } else { (o + Vec3::new(-0.55, 0.92 + deck, -LANE + 1.75), o + Vec3::new(0.05, 0.12 + deck, -LANE - 0.45), 0.74) };
        h.replay.start(seconds, 0.55, shot, &mut h.rig);
    }

    // ------------------------------------------------------------ Máquina y dibujo

    /// Barredora y mesa: aparta los caídos y vuelve a plantar los que toque.
    fn service(&mut self, h: &mut Hall, k: usize, dt: f32) {
        let playing = k == self.on && matches!(self.step, Step::Roll(_) | Step::After(_));
        let run = &mut self.lanes[k];
        if !playing {
            // Las aspas y compuertas no paran.
            run.world.advance(dt);
            run.world.knocks.clear();
        }
        let Some((t, keep)) = run.machine else { return };
        let was = t;
        let t = t + dt;
        run.machine = (t < LONG).then_some((t, keep));
        let at = |s: f32| was < s && t >= s;
        if at(0.02) {
            run.world.ball = None;
            sfx_with(&mut h.kit.commands, Sfx::Slide, 0.35, 0.7);
        }
        if at(SWEPT) {
            // Fuera de la vista, los bolos cambian: los que quedaban, en su sitio, o los diez.
            let deck = run.world.deck;
            let spots = run.next.take().unwrap_or_else(|| run.world.pins.iter().map(|p| if !keep { Some(p.spot) } else { p.standing(deck).then(|| Vec2::new(p.foot().x, p.foot().z)) }).collect());
            run.world.replant(&spots);
            sfx_with(&mut h.kit.commands, Sfx::Pop, 0.25, 0.6);
        }
    }

    /// Lleva todo a donde dice la física.
    fn draw(&mut self, h: &mut Hall, dt: f32) {
        for run in &self.lanes {
            let o = Vec3::new(run.x, LIFT, 0.0);
            let deck = Vec3::Y * run.world.deck;
            let m = run.machine.map(|(t, keep)| Cycle::at(t, keep, run));
            for (e, p) in run.pins.iter().zip(&run.world.pins) {
                let Ok((mut t, _)) = h.props.get_mut(*e) else { continue };
                let mut to = Transform::from_translation(o + p.foot()).with_rotation(p.rot);
                if p.gone() {
                    to.translation.y = -6.0;
                }
                if let Some(m) = &m {
                    let up = p.standing(run.world.deck);
                    if m.held && up {
                        to.translation.y += m.lift;
                    } else if m.swept && !up || m.swept && !m.held {
                        // La barredora empuja lo que encuentra hacia el foso.
                        let z = (m.rake - 0.12).min(p.foot().z);
                        if z < p.foot().z {
                            to.translation.z = z;
                            to.translation.y = (LIFT + 0.05 - ((-z) - run.deep - lane::DECK).max(0.0) * 1.4).max(LIFT - 0.6);
                        }
                    }
                }
                t.set_if_neq(to);
            }
            for (i, e) in &run.movers {
                let (at, rot) = run.world.solids[*i].place(run.world.t);
                if let Ok((mut t, _)) = h.props.get_mut(*e) { *t = Transform::from_translation(o + at).with_rotation(rot) }
            }
            let (rake, table) = m.map_or((Vec3::new(0.0, if run.light { 3.6 } else { 1.35 }, -LANE + 0.42), 1.55), |m| (Vec3::new(0.0, m.rake_y, m.rake), m.table));
            for (e, at) in run.rake.iter().map(|e| (e, rake)).chain(run.table.iter().map(|e| (e, Vec3::Y * table))) {
                if let Ok((mut t, _)) = h.props.get_mut(*e) { t.set_if_neq(Transform::from_translation(o + deck + at)); }
            }
            if !run.lights.is_empty() {
                for (e, p) in run.lights.iter().zip(&run.world.pins) {
                    let on = if p.standing(run.world.deck) { Visibility::Inherited } else { Visibility::Hidden };
                    if let Ok((_, mut v)) = h.props.get_mut(*e) { v.set_if_neq(on); }
                }
            }
        }
        self.draw_balls(h, dt);
    }

    fn draw_balls(&mut self, h: &mut Hall, dt: f32) {
        let o = self.origin();
        let rolling = matches!(self.step, Step::Roll(_) | Step::After(_) | Step::Idle).then_some(self.player);
        for i in 0..self.balls.len() {
            let Ok((mut t, _)) = h.props.get_mut(self.balls[i]) else { continue };
            if let Some(s) = &mut self.back[i] {
                *s += dt;
            }
            let live = self.lanes[self.on].world.ball.filter(|_| rolling == Some(i));
            let (at, turn) = match (live, self.back[i]) {
                (Some(b), _) => {
                    // Del brazo a la pista sin escalón.
                    let k = if let Step::Roll(s) = self.step { (s / 0.14).min(1.0) } else { 1.0 };
                    let hand = Vec3::new(b.pos.x, HAND.y - 0.1, b.pos.z.max(-0.4));
                    (o + hand.lerp(b.pos, k * k * (3.0 - 2.0 * k)), b.rot)
                }
                (None, Some(s)) if s > -0.5 => {
                    // Asoma por la boca del retorno y rueda hasta su sitio.
                    let k = ((s + 0.5) / 0.9).clamp(0.0, 1.0);
                    let to = alley::slot(i) + Vec3::new(self.rack, LIFT, 0.0);
                    let z = 1.2 + (to.z - 1.2) * (1.0 - (1.0 - k) * (1.0 - k));
                    (Vec3::new(to.x, to.y, z), Quat::from_rotation_x(z / 0.108))
                }
                _ => (Vec3::new(0.0, -6.0, 0.0), Quat::IDENTITY),
            };
            // En el retorno, hasta la gorda se queda en su hueco.
            let scale = Vec3::splat(if live.is_some() { self.lanes[self.on].world.size.0 / super::physics::BALL } else { 1.0 });
            t.set_if_neq(Transform { translation: at, rotation: turn, scale });
        }
    }
}

/// Lo que tarda la máquina, y cuándo ha apartado ya los caídos.
pub const LONG: f32 = 1.9;
const SWEPT: f32 = 1.05;

/// Dónde está cada pieza de la máquina en un instante.
struct Cycle {
    rake: f32,
    rake_y: f32,
    table: f32,
    /// Bolos en alto, sujetos por la mesa.
    lift: f32,
    held: bool,
    swept: bool,
}

impl Cycle {
    fn at(t: f32, keep: bool, run: &Run) -> Self {
        let deep = run.deep;
        let ease = |a: f32, b: f32| { let k = ((t - a) / (b - a)).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) };
        let front = -LANE + 0.42;
        // Baja la pala, la mesa levanta los que quedan, barre, vuelve y la mesa los deja.
        let down = ease(0.0, 0.18) - ease(LONG - 0.2, LONG);
        let push = ease(0.5, 0.95) - ease(1.05, 1.4);
        let high = 1.55;
        let reach = if keep { ease(0.12, 0.34) - ease(0.36, 0.52) } else { 0.0 };
        let place = ease(1.1, 1.45) - ease(1.5, 1.8);
        let lift = if t < SWEPT { if keep { high * ease(0.36, 0.52) } else { 0.0 } } else { high * (1.0 - ease(1.1, 1.45)) };
        Self {
            rake: front + (-deep - lane::DECK - front) * push, rake_y: if run.light { 3.6 } else { 1.35 } * (1.0 - down), table: if run.table.is_some() { high * (1.0 - reach.max(place)) } else { high },
            lift, held: keep && t < SWEPT || t >= SWEPT, swept: t < SWEPT && t > 0.18,
        }
    }
}

/// Postura de espera de cada uno.
fn waiting(i: usize) -> Anim {
    [Anim::Idle, Anim::Hips, Anim::ArmsCrossed, Anim::Idle][i % 4]
}

/// En su sitio miran a la pista, algo vueltos hacia quien tira.
fn resting(at: Vec3) -> Quat {
    Quat::from_rotation_y(PI + at.x.signum() * 0.55)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Con siete CPU delante no se espera lo mismo que con una, y con una tecla, menos de la mitad.
    #[test]
    fn nobody_waits_long_for_the_cpu() {
        for n in 1..=8 {
            assert_eq!(haste(false, true, n), 1.0, "a las personas no se las apura");
            assert!(haste(true, false, n) <= haste(true, false, 8) && haste(true, true, n) > 2.0);
        }
        assert!(haste(true, false, 8) > 1.3 && haste(true, false, 2) == 1.0);
    }
}
