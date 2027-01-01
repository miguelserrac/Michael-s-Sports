//! El partido en pantalla: lanzar, batear y ver la jugada, con sus avatares, cámaras y marcador.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::ai;
use super::field::{self, CATCHER, HOMES, Moment, PITCHER, Play, base};
use super::flight::{self, HAND, HASTE, Hit, Kind, MARGIN, Pitch, ZONE, contact, deliver, fly};
use super::rules::{Call, Game, INNINGS, MERCY, Next, Verdict};
use super::scene::{self, DYES, Digit, Prop, TEAMS};
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::anim::{joy, woe};
use crate::avatar::{Action, Anim, AvatarAnim, AvatarParts, Limb, Target};
use crate::catalog::Sport;
use crate::gear::{self, LEFT, Look, Piece, RIGHT};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Swing};
use crate::network::{Haptic, Pad, PadKey};
use crate::play::crowd::{Gaze, Mood};
use crate::play::hud::{Corner, Diamond, Piece as Plate};
use crate::play::intro::Skip;
use crate::play::replay::{APART, Recorded, Replay};
use crate::play::{Cameras, Court, Match, fx, gauss, rank, sides};
use crate::progress::Progress;
use crate::state::*;
use crate::ui::world::WorldLabel;

/// Segundos sin lanzar antes del aviso y antes de que se lance solo.
const WARN: f32 = 7.0;
const LIMIT: f32 = 11.0;
/// Lo que se adelanta el gesto a la bola: el brazo tarda en llegar.
pub const LEAD: f32 = 0.09;
/// De decidir el lanzamiento a soltar la bola.
const ARM: f32 = 0.62;
/// Dónde se pone quien batea.
pub const STANCE: Vec3 = Vec3::new(-0.98, 0.0, 0.05);
/// Lo que se queda la cámara con el golpe antes de irse con la bola.
const HOLD: f32 = 0.42;
/// Compañeros que pone el juego en cada equipo.
const MATES: usize = 6;

/// Giro para que un avatar, que mira a +Z, mire hacia `d`.
pub fn facing(d: Vec3) -> Quat {
    Quat::from_rotation_y(d.x.atan2(d.z))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// Todos en su sitio: lanza cuando quiera.
    Ready,
    /// Arma el brazo: lo que falta para soltarla.
    Windup(f32),
    Flight,
    /// Ya está en el guante: se canta.
    Called,
    /// Bola en juego.
    Live,
    /// Un respiro entre bateadores.
    After,
    Switch,
    Over,
}

/// Lo que hace el bate en este lanzamiento.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cut {
    swing: Swing,
    late: f32,
    /// Segundos de vuelo en los que el bate pasa por el plato.
    at: f32,
    /// Ya se ha visto salir el brazo.
    shown: bool,
}

/// Quién es cada uno en el campo.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    /// Un jugador de la partida.
    Star(usize),
    /// Un compañero: equipo y número.
    Mate(usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Bat,
    Mitt,
    Ball,
    Helmet,
}

/// Una pieza que lleva alguien, y que se ve solo cuando toca.
#[derive(Component)]
pub struct Worn(Who, What);

/// Dónde está cada uno ahora mismo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Post {
    Field(usize),
    Bat,
    /// En una base: su sitio en `Play::runs`.
    Run(usize),
    /// Espera su turno.
    Deck(usize),
    Off,
}

#[derive(Resource)]
pub struct Ballpark {
    pub game: Game,
    /// Equipo de cada jugador.
    teams: Vec<usize>,
    /// Quién batea y quién lanza en cada equipo, por orden.
    lineup: [Vec<usize>; 2],
    human: Vec<bool>,
    form: Vec<f32>,
    step: Step,
    /// Segundos en el paso, y de vuelo del lanzamiento.
    t: f32,
    air: f32,
    /// Lo que espera la CPU antes de lanzar.
    pause: f32,
    kind: Kind,
    pitch: Pitch,
    last: Option<Kind>,
    cut: Option<Cut>,
    /// La CPU ya ha decidido si batea.
    decided: bool,
    hit: Option<Hit>,
    play: Option<Play>,
    told: usize,
    /// Rótulos de la jugada que ya han salido.
    cried: bool,
    next: Next,
    /// Qué compañero está en cada base.
    runners: [Option<usize>; 3],
    /// Quién batea y quién lanza ahora.
    pub batter: usize,
    pub pitcher: usize,
    /// Dueños de las vistas partidas.
    views: Vec<usize>,
    ball: Vec3,
    focus: Vec3,
    print: Option<Vec2>,
    /// Hay que cortar la cámara al sitio de salida.
    recut: bool,
    calls: String,
    board: [[char; 6]; 2],
    glove: Vec3,
    pitches: u32,
    trot: bool,
    /// Toca repetir el jonrón, y cuándo se repitió el último.
    replay: bool,
    last_replay: f32,
    prepared: bool,
    done: bool,
}

type People<'w, 's> = Query<'w, 's, (&'static Who, &'static mut Transform, &'static mut AvatarAnim, &'static mut Visibility)>;

#[derive(SystemParam)]
pub struct Stuff<'w, 's> {
    people: People<'w, 's>,
    worn: Query<'w, 's, (&'static Worn, &'static mut Visibility), Without<AvatarAnim>>,
    props: Query<'w, 's, (&'static Prop, &'static mut Transform), Without<AvatarAnim>>,
    digits: Query<'w, 's, (&'static Digit, &'static mut Mesh3d)>,
    names: Query<'w, 's, &'static mut WorldLabel>,
    who: Query<'w, 's, &'static Who>,
    stars: Query<'w, 's, (Entity, &'static Who, &'static AvatarParts)>,
    bats: Query<'w, 's, (Entity, &'static Worn)>,
}

/// Quién batea y lanza: si hay personas en el equipo, solo ellas.
fn lineup(team: usize, teams: &[usize], human: &[bool]) -> Vec<usize> {
    let all: Vec<usize> = (0..teams.len()).filter(|i| teams[*i] == team).collect();
    let people: Vec<usize> = all.iter().copied().filter(|i| human[*i]).collect();
    if people.is_empty() { all } else { people }
}

pub fn setup(mut kit: Kit, session: Res<Session>, seats: Res<Seats>, lobby: Res<Lobby>, progress: Res<Progress>, mut game: ResMut<Match>, mut cams: Cameras, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>) {
    let n = session.players.len();
    let human: Vec<bool> = (0..n).map(|i| session.person(&seats, i)).collect();
    let people: Vec<usize> = (0..n).filter(|i| human[*i]).collect();
    let teams = sides(n, &people, game.champion, false);
    game.teams = Some(teams.clone());
    let root = fx::scene_root(&mut kit);
    let mut kids = vec![];
    scene::people(&mut kit, &mut kids);
    scene::pieces(&mut kit, &mut kids);
    scene::lights(&mut kit, lobby.daytime, &mut kids);
    let mut dress = |kit: &mut Kit, e: Entity, who: Who, team: usize, bat: Option<Look>| {
        let look = Look::plain(DYES[team]);
        let mitt = gear::hold(kit, e, LEFT, Piece::Mitt, Look::plain(hex(0xb9743f)));
        let helmet = gear::wear(kit, e, Piece::BattingHelmet, look);
        let ball = gear::hold(kit, e, RIGHT, Piece::Baseball, Look::plain(Color::WHITE));
        let mut worn = vec![(mitt, What::Mitt), (helmet, What::Helmet), (ball, What::Ball)];
        if let Some(l) = bat {
            worn.push((gear::hold(kit, e, RIGHT, Piece::Bat, l), What::Bat));
        }
        for (g, what) in worn {
            kit.commands.entity(g).insert((Worn(who, what), Visibility::Hidden));
        }
        kit.commands.entity(e).insert(who);
        kids.push(e);
    };
    for i in 0..n {
        let e = fx::player(&mut kit, &session, i, Transform::from_xyz(-3.0 - i as f32, 0.0, 3.0), Anim::Idle);
        let points = if human[i] { progress.skill(&session.players[i].spec.id, Sport::Baseball) } else { 0.0 };
        dress(&mut kit, e, Who::Star(i), teams[i], Some(Look::of(PLAYER_COLORS[i], points)));
        scene::ring(&mut kit, e, i);
        fx::name_over(&mut kit, e, i, &session, 1.95);
    }
    for (team, _) in TEAMS.iter().enumerate() {
        for k in 0..MATES {
            let e = kit.avatar_playing(&scene::mate(team, k), Transform::from_translation(HOMES[k + 1]), Anim::FieldReady, k as f32 * 0.7);
            dress(&mut kit, e, Who::Mate(team, k), team, None);
        }
    }
    kit.adopt(root, &kids);
    cams.join();
    cams.main.fly(vec![(Vec3::new(-30.0, 9.0, -52.0), Vec3::new(0.0, 2.0, -10.0), 0.80), (Vec3::new(-19.0, 5.0, -20.0), Vec3::new(0.0, 1.4, -8.0), 0.76), at_bat(false)], 7.0);
    gaze.0 = Some(Vec3::new(0.0, 1.0, -MOUND));
    mood.0 = 0.0;
    let lineup = [lineup(0, &teams, &human), lineup(1, &teams, &human)];
    let mut park = Ballpark {
        game: Game::default(), form: vec![0.5; n], step: Step::Ready, t: 0.0, air: 0.0, pause: 1.6, kind: Kind::Fast, pitch: Pitch::new(Kind::Fast, ZONE, 0.8, 0.84), last: None, cut: None, decided: false, hit: None, play: None,
        told: 0, cried: false, next: Next::Same, runners: [None; 3], batter: 0, pitcher: 0, views: vec![], ball: Vec3::NEG_Y * 50.0, focus: Vec3::new(0.0, 1.0, -8.0), print: None, recut: false, calls: String::new(),
        board: [['?'; 6]; 2], glove: Vec3::ZERO, pitches: 0, trot: false, replay: false, last_replay: -APART, prepared: false, done: false, teams, lineup, human,
    };
    park.cast();
    kit.commands.insert_resource(park);
}

const MOUND: f32 = flight::MOUND;

impl Ballpark {
    /// Quién batea y quién lanza.
    fn cast(&mut self) {
        let (b, f) = (self.game.bats(), 1 - self.game.bats());
        self.batter = self.lineup[b][self.game.order[b] % self.lineup[b].len()];
        self.pitcher = self.lineup[f][(self.game.inning as usize - 1) % self.lineup[f].len()];
    }

    /// Lo bien que juega un equipo entero: para correr y fildear.
    fn legs(&self, team: usize, level: Difficulty) -> f32 {
        let v: Vec<f32> = (0..self.teams.len()).filter(|i| self.teams[*i] == team).map(|i| if self.human[i] { level.pick(0.75, 0.6, 0.5) } else { self.form[i] }).collect();
        v.iter().sum::<f32>() / v.len().max(1) as f32
    }

    fn post(&self, who: Who) -> Post {
        let bats = self.game.bats();
        match who {
            Who::Star(i) if self.teams[i] == bats => if i == self.batter { Post::Bat } else { Post::Deck(i) },
            Who::Star(i) => if i == self.pitcher { Post::Field(PITCHER) } else { Post::Field(3) },
            Who::Mate(t, k) if t == bats => self.runners.iter().position(|r| *r == Some(k)).map_or(Post::Off, |b| Post::Run(b + 1)),
            // Su sitio lo ocupa un jugador de la partida.
            Who::Mate(t, 2) if (0..self.teams.len()).filter(|i| self.teams[*i] == t).count() > 1 => Post::Off,
            Who::Mate(_, k) => Post::Field(k + 1),
        }
    }

    fn go(&mut self, s: Step) {
        self.step = s;
        self.t = 0.0;
    }

    /// Segundos de jugada.
    fn live(&self) -> f32 {
        if self.step == Step::Live { self.t } else { 0.0 }
    }
}

#[cfg(test)]
impl Ballpark {
    /// Quién le está dando a la bola y dónde, mientras el bate va a por ella.
    pub fn contact(&self) -> Option<(Who, Vec3)> {
        let (h, c) = (self.hit?, self.cut?);
        (c.shown && (self.step == Step::Flight || self.step == Step::Live && self.t < 0.05)).then_some((Who::Star(self.batter), h.from))
    }

    /// Cómo va el partido, para las pruebas con personas de mentira, y si es momento de batear.
    pub fn glance(&self) -> (&'static str, bool) {
        use field::Kind as K;
        let ideal = self.step == Step::Flight && self.cut.is_none() && self.air > self.pitch.time - LEAD - 0.04 && self.pitch.strike();
        let name = match self.step {
            Step::Ready if self.t > 0.45 => "listo-ya",
            Step::Ready if self.t > 0.2 => "listos",
            Step::Windup(left) if left < 0.12 => "suelta",
            Step::Windup(left) if left < 0.36 => "arma",
            Step::Flight if self.cut.is_some_and(|c| c.at - self.air < 0.055) => "golpe",
            Step::Flight if self.air > self.pitch.time * 0.5 => "llega",
            Step::Called if self.t > 0.3 => "cantado",
            Step::Switch if self.t > 1.4 => "cambio",
            Step::Over if self.t > 1.5 => "fin",
            Step::Live => {
                let Some(x) = &self.play else { return ("", false) };
                match x.kind {
                    K::Homer if self.trot && self.t > x.path.gone.unwrap_or(0.0) + 2.2 => "vuelta",
                    K::Homer if x.path.gone.is_some_and(|g| self.t > g - 0.1) && !self.trot => "jonron",
                    K::FlyOut if x.pick.is_some_and(|p| self.t > p.t) => "atrapada",
                    K::GroundOut if x.throws.first().is_some_and(|y| self.t > y.t1) => "eliminado",
                    K::DoublePlay if x.throws.last().is_some_and(|y| self.t > y.t1) => "doble",
                    K::GroundOut | K::DoublePlay if x.throws.first().is_some_and(|y| self.t > y.t0 + 0.15) => "tiro",
                    K::Hit(_) if x.pick.is_some_and(|p| self.t > p.t) => "bueno",
                    K::Walk if self.t > 1.2 => "bolas",
                    _ if self.t > 0.5 => "vuela",
                    _ => "",
                }
            }
            _ => "",
        };
        (name, ideal)
    }
}

pub fn play(mut kit: Kit, mut court: Court, mut park: ResMut<Ballpark>, mut cams: Cameras, mut s: Stuff, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>, mut loops: ResMut<Loops>, mut skip: Skip, mut replay: ResMut<Replay>) {
    let p = &mut *park;
    if !std::mem::replace(&mut p.prepared, true) {
        s.record(&mut kit);
    }
    let dt = court.dt();
    let hurry = skip.pressed();
    p.t += dt;
    for i in 0..court.n() {
        p.human[i] = !court.bot(i);
        p.form[i] = court.prowess(i);
    }
    for (i, act) in court.moves() {
        gesture(p, &mut kit, &mut court, &mut s, i, act);
    }
    advance(p, &mut kit, &mut court, &mut s, &mut cams, &mut mood, hurry, dt);
    pads(p, &mut court);
    actors(p, &mut s, dt);
    wear(p, &mut s);
    props(p, &mut s, court.level(), court.t());
    digits(p, &mut kit, &mut s);
    hud(p, &mut court);
    film(p, &mut cams, dt);
    tags(p, &mut s);
    gaze.0 = Some(p.focus);
    let tense = p.game.bases.iter().filter(|b| **b).count() as f32 * 0.08 + if p.game.inning >= INNINGS { 0.12 } else { 0.0 };
    loops.hum(Loop::Murmur, 0, 0.35 + tense + mood.0.max(0.0) * 0.5, 1.0 + mood.0 * 0.1);
    if p.step == Step::Over && (p.t > 5.0 || p.t > 1.5 && hurry) && !p.done {
        p.done = true;
        finish(p, &mut court);
    }
    if std::mem::take(&mut p.replay) && let Some(x) = &p.play {
        // El golpe y cómo sale la bola, por detrás de quien batea y sin la espalda de quien recibe.
        p.last_replay = court.t();
        let away = x.path.at(0.9);
        let shot = (Vec3::new(-3.4, 1.3, 2.0), Vec3::new(0.4 + away.x * 0.10, 1.6 + away.y * 0.08, -4.0), 0.88);
        replay.clip(p.t + 0.55, 2.3, 0.85, shot, &mut cams.main);
    }
}

impl Stuff<'_, '_> {
    /// Solo quien juega y lo que lleva: al bate no van los compañeros.
    fn record(&self, kit: &mut Kit) {
        for (e, who, parts) in &self.stars {
            if matches!(who, Who::Star(_)) {
                kit.commands.entity(e).insert(Recorded);
                parts.joints.iter().for_each(|j| { kit.commands.entity(*j).insert(Recorded); });
            }
        }
        for (e, w) in &self.bats {
            if matches!((w.0, w.1), (Who::Star(_), What::Bat)) {
                kit.commands.entity(e).insert(Recorded);
            }
        }
    }
}

fn anim(s: &mut Stuff, who: Who, f: impl FnOnce(&mut AvatarAnim)) {
    if let Some(mut a) = s.people.iter_mut().find(|p| *p.0 == who) {
        f(&mut a.2);
    }
}

fn head(p: Vec3) -> Vec3 {
    p + Vec3::Y * 2.35
}

/// Lo que tarda una recta: a quien batea con ayuda, más.
fn pace(court: &Court, batter: usize) -> f32 {
    let [a, b, c] = HASTE;
    court.ease(batter, a, b, c)
}

/// Lo que hace una persona.
fn gesture(p: &mut Ballpark, kit: &mut Kit, court: &mut Court, s: &mut Stuff, i: usize, act: Act) {
    if i == p.pitcher && p.step == Step::Ready {
        match act {
            Act::Key(k) => if let Some(kind) = Kind::ALL.get(k as usize) {
                p.kind = *kind;
                sfx_with(&mut kit.commands, Sfx::Move, 0.5, 1.0);
            },
            Act::Throw(g) if p.t > 0.35 => {
                let [a, b, c] = ai::AIM_HELP;
                p.pitch = deliver(&g, p.kind, pace(court, p.batter), court.ease(i, a, b, c), &mut |sd| gauss(0.0, sd));
                windup(p, s, 0.42);
            }
            _ => {}
        }
        return;
    }
    let Act::Swing(g) = act else { return };
    if i != p.batter || p.cut.is_some() {
        return;
    }
    match p.step {
        Step::Windup(_) => fx::pop_text(kit, head(STANCE), "Espera la bola", 26.0, hex(0x3f6f8a), 0.8),
        Step::Flight => {
            let late = p.air - g.ago - (p.pitch.time - LEAD);
            let [a, b, c] = MARGIN;
            swing(p, court.level(), g, late, court.ease(i, a, b, c));
        }
        _ => {}
    }
}

/// Apunta un golpe de bate: si le da, y cuándo pasa por el plato.
fn swing(p: &mut Ballpark, _level: Difficulty, g: Swing, late: f32, room: f32) {
    let at = (p.pitch.time + late.clamp(-0.05, 0.06)).max(p.air + 0.05);
    let at = if late < -0.2 { (p.air + LEAD).min(at) } else { at };
    p.hit = contact(&p.pitch, &g, late, room, &mut |sd| gauss(0.0, sd));
    if let Some(h) = &mut p.hit {
        h.from = p.pitch.at(at);
    }
    p.cut = Some(Cut { swing: g, late, at, shown: false });
}

fn windup(p: &mut Ballpark, s: &mut Stuff, secs: f32) {
    p.pitches += 1;
    p.cut = None;
    p.hit = None;
    p.decided = false;
    p.air = 0.0;
    p.go(Step::Windup(secs));
    let kind = p.pitch.kind;
    anim(s, Who::Star(p.pitcher), |a| {
        a.strike(Action::Pitch, secs).meet(HAND);
        // La postura delata lo que viene: el guante, alto en la curva, abierto en la slider y
        // pegado al pecho en la lenta.
        match kind {
            Kind::Fast => a.release(Limb::LeftHand),
            Kind::Curve => a.reach(Limb::LeftHand, Target::Local(Vec3::new(0.12, 1.86, 0.30))),
            Kind::Slider => a.reach(Limb::LeftHand, Target::Local(Vec3::new(0.62, 1.25, 0.22))),
            Kind::Slow => a.reach(Limb::LeftHand, Target::Local(Vec3::new(0.05, 1.12, 0.22))),
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn advance(p: &mut Ballpark, kit: &mut Kit, court: &mut Court, s: &mut Stuff, cams: &mut Cameras, mood: &mut Mood, hurry: bool, dt: f32) {
    let mut noise = |sd: f32| gauss(0.0, sd);
    match p.step {
        Step::Ready => {
            let robot = !p.human[p.pitcher];
            let limit = if robot { LIMIT } else { court.limits(p.pitcher, WARN, LIMIT).1 };
            if robot && p.t > p.pause || p.t > limit && !court.control(p.pitcher).grip || p.t > LIMIT {
                let form = if robot { p.form[p.pitcher] } else { 0.35 };
                court.lapse(p.pitcher);
                p.pitch = ai::pitch(form, &p.game, p.last, pace(court, p.batter), &mut noise);
                windup(p, s, ARM + if p.pitch.kind == Kind::Slow { 0.12 } else { 0.0 });
            }
        }
        Step::Windup(left) => {
            let left = left - dt;
            p.step = Step::Windup(left);
            if left <= 0.0 {
                p.air = -left;
                p.go(Step::Flight);
                sfx_with(&mut kit.commands, Sfx::Whoosh, 0.45, 1.1);
                anim(s, Who::Star(p.pitcher), |a| a.release(Limb::LeftHand));
            }
        }
        Step::Flight => {
            p.air += dt;
            fly_in(p, kit, court, s, cams, mood, &mut noise);
        }
        Step::Called => {
            p.air += dt;
            if p.t > 1.05 {
                p.go(Step::Ready);
                p.pause = 0.5 + 0.7 * rand::random::<f32>();
            }
        }
        Step::Live => live(p, kit, court, s, cams, mood, hurry),
        Step::After => {
            if p.t > 0.9 || hurry && p.t > 0.3 {
                match p.next {
                    Next::Switch => {
                        p.game.switch();
                        p.runners = [None; 3];
                        p.go(Step::Switch);
                        p.cast();
                        let (text, c) = if p.game.inning > INNINGS && !p.game.bottom { ("¡Entrada extra!".to_string(), hex(0xffb800)) } else { (format!("Batean los {}", TEAMS[p.game.bats()]), DYES[p.game.bats()]) };
                        fx::shout(&mut kit.commands, &text.replace("los Olas", "las Olas"), c, 1.9);
                        sfx(&mut kit.commands, Sfx::Slide);
                        cams.aside(true);
                        cams.main.cut_to(Vec3::new(15.0, 7.5, -30.0), Vec3::new(-1.0, 1.5, -6.0), 0.85);
                        cams.main.aim(Vec3::new(9.0, 5.0, -22.0), Vec3::new(-1.0, 1.2, -4.0), 0.75);
                        cams.main.speed = 0.9;
                    }
                    Next::Over => over(p, kit, court, cams, mood),
                    _ => {
                        p.cast();
                        p.go(Step::Ready);
                        p.pause = 1.0 + 0.5 * rand::random::<f32>();
                        p.recut = true;
                    }
                }
                p.play = None;
                p.print = None;
            }
        }
        Step::Switch => {
            if p.t > 2.6 || hurry && p.t > 0.5 {
                p.go(Step::Ready);
                p.pause = 1.0;
                p.recut = true;
                p.last = None;
                for i in [p.batter, p.pitcher] {
                    if p.human[i] {
                        court.buzz(i, Haptic::Turn);
                    }
                }
            }
        }
        Step::Over => {
            if p.t > 1.0 && (p.t / 0.45) as u32 != ((p.t - dt) / 0.45) as u32 && p.t < 4.5 {
                let r = rand::random::<f32>;
                fx::firework(kit, Vec3::new(r() * 40.0 - 20.0, 14.0 + r() * 8.0, -58.0 - r() * 14.0), DYES[p.game.winner().unwrap_or(0)], 1.8);
            }
        }
    }
}

/// La bola viene: el bate, el guante y lo que se canta.
fn fly_in(p: &mut Ballpark, kit: &mut Kit, court: &mut Court, s: &mut Stuff, cams: &mut Cameras, mood: &mut Mood, noise: &mut dyn FnMut(f32) -> f32) {
    if !p.human[p.batter] && !p.decided && p.air > p.pitch.time * 0.35 {
        p.decided = true;
        if let Some(c) = ai::bat(p.form[p.batter], &p.pitch, &p.game, p.last, noise) {
            swing(p, court.level(), c.swing, c.late, ai::MARGIN);
        }
    }
    if let Some(c) = &mut p.cut {
        let left = c.at - p.air;
        if !c.shown && left < 0.24 {
            c.shown = true;
            let to = p.hit.map_or_else(|| p.pitch.at(c.at) + Vec3::new(0.0, if c.swing.lift > 0.0 { 0.16 } else { -0.14 }, 0.0), |h| h.from);
            anim(s, Who::Star(p.batter), |a| { a.strike(Action::BatSwing, left.max(0.03)).meet(to); });
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.6, 0.9);
        }
    }
    if let (Some(h), Some(c)) = (p.hit, p.cut) {
        if p.air >= c.at {
            crack(p, kit, court, cams, mood, h, c, noise);
        }
        return;
    }
    if p.air < p.pitch.time + 0.12 {
        return;
    }
    // Al guante.
    let c = if p.cut.is_some() || p.pitch.strike() { Call::Strike } else { Call::Ball };
    sfx_with(&mut kit.commands, Sfx::Glove, 0.9, 1.0);
    fx::dust(kit, Vec3::new(p.pitch.target.x, p.pitch.target.y, 1.1), hex(0xf0d6b4), 0.5);
    p.last = Some(p.pitch.kind);
    p.print = Some(p.pitch.target);
    let (batter, pitcher) = (p.batter, p.pitcher);
    let swung = p.cut;
    let verdict = p.game.call(c);
    let why = match swung {
        Some(c) if c.late < -0.02 => "Pronto",
        Some(c) if c.late > 0.02 => "Tarde",
        Some(_) => "Se escapó",
        None => "",
    };
    if p.human[batter] && !why.is_empty() {
        fx::pop_text(kit, head(STANCE), why, 26.0, hex(0xc0453c), 1.0);
    }
    match verdict {
        Verdict::Stay => {
            let (text, color) = if c == Call::Strike { ("¡Strike!", hex(0xf0653f)) } else { ("Bola", hex(0x3a9bd0)) };
            fx::shout(&mut kit.commands, text, color, 0.85);
            sfx_with(&mut kit.commands, if c == Call::Strike { Sfx::Clap } else { Sfx::Aww }, 0.45, 1.1);
            court.buzz(pitcher, if c == Call::Strike { Haptic::Good } else { Haptic::Hit });
            p.go(Step::Called);
        }
        Verdict::Out => {
            fx::shout(&mut kit.commands, "¡Ponche!", hex(0xf0653f), 1.3);
            sfx_with(&mut kit.commands, Sfx::Cheer, 0.7, 1.0);
            mood.cheer(0.6);
            court.stat(pitcher, "fans", 1.0);
            court.buzz(pitcher, Haptic::Good);
            court.buzz(batter, Haptic::Bad);
            anim(s, Who::Star(batter), |a| a.play(woe(1)));
            anim(s, Who::Star(pitcher), |a| a.play(joy(2)));
            let stay = |b: usize| p.game.bases[b].then_some(Some(b as u8 + 1));
            let m = [Some(None), stay(0), stay(1), stay(2)];
            p.next = p.game.settle(&m).1;
            p.go(Step::After);
        }
        Verdict::Walk => {
            fx::shout(&mut kit.commands, "Base por bolas", hex(0x3a9bd0), 1.2);
            sfx_with(&mut kit.commands, Sfx::Clap, 0.6, 1.0);
            let play = Play::stroll(&p.game.walk());
            start(p, play);
        }
    }
}

fn start(p: &mut Ballpark, play: Play) {
    p.play = Some(play);
    (p.told, p.cried, p.trot) = (0, false, false);
    p.go(Step::Live);
}

/// ¡Le ha dado!
#[allow(clippy::too_many_arguments)]
fn crack(p: &mut Ballpark, kit: &mut Kit, court: &mut Court, cams: &mut Cameras, mood: &mut Mood, h: Hit, c: Cut, noise: &mut dyn FnMut(f32) -> f32) {
    let legs = ai::legs(p.legs(1 - p.game.bats(), court.level()));
    let play = field::resolve(fly(&h), p.game.bases, p.game.outs, legs, noise);
    let q = h.quality;
    sfx_with(&mut kit.commands, Sfx::Bat, 0.5 + 0.5 * q, 0.86 + 0.2 * q);
    fx::sparks(kit, h.from, h.v.normalize_or(Vec3::NEG_Z), hex(0xffe08a), 0.3 + 0.7 * q);
    court.buzz(p.batter, if q > 0.6 { Haptic::Good } else { Haptic::Hit });
    cams.each().for_each(|r| r.shake = r.shake.max(0.05 + 0.16 * q));
    if q > 0.78 && h.v.length() > 27.0 {
        fx::perfect(kit, h.from, Vec3::Z, hex(0xffd15c));
        mood.cheer(0.4);
    }
    if p.human[p.batter] {
        let (text, color) = match () {
            _ if q > 0.85 => ("¡De lleno!", hex(0xd98a00)),
            _ if c.late < -0.045 => ("Pronto", hex(0x3f6f8a)),
            _ if c.late > 0.045 => ("Tarde", hex(0x3f6f8a)),
            _ => ("¡Buen golpe!", hex(0x2f9e6a)),
        };
        fx::pop_text(kit, head(STANCE), text, 26.0, color, 1.0);
    }
    if play.kind != field::Kind::Foul {
        court.stat(p.batter, "hits", 1.0);
    }
    p.last = Some(p.pitch.kind);
    p.print = None;
    start(p, play);
}

fn named(b: u8) -> &'static str {
    ["", "primera", "segunda", "tercera", "casa"][b.min(4) as usize]
}

/// La bola en juego: se canta lo que va pasando y, al acabar, se apunta.
fn live(p: &mut Ballpark, kit: &mut Kit, court: &mut Court, s: &mut Stuff, cams: &mut Cameras, mood: &mut Mood, hurry: bool) {
    let Some(play) = p.play.clone() else { return p.go(Step::After) };
    use field::Kind as K;
    let t = p.t;
    // Botes, atrapadas y tiros.
    let was = t - court.dt();
    let now = |at: f32| was < at && t >= at;
    if play.kind != K::Walk {
        if now(play.path.bounce) && play.pick.is_none_or(|k| k.t > play.path.bounce) {
            let at = play.path.landing();
            sfx_with(&mut kit.commands, Sfx::Bounce, 0.35, 0.8);
            fx::dust(kit, at, if at.xz().length() < 26.0 { hex(0xe3a878) } else { hex(0x9ccf7a) }, 0.7);
        }
        if let Some(at) = play.path.wall && now(at) {
            sfx_with(&mut kit.commands, Sfx::Bonk, 0.8, 0.8);
        }
        if let Some(k) = play.pick && now(k.t) {
            sfx_with(&mut kit.commands, Sfx::Glove, 0.9, 1.0);
            if k.air {
                fx::shout(&mut kit.commands, "¡Atrapada!", hex(0x2f9e6a), 1.1);
            }
        }
        for x in &play.throws {
            if now(x.t0) {
                sfx_with(&mut kit.commands, Sfx::Whoosh, 0.35, 1.2);
            }
            if now(x.t1) {
                sfx_with(&mut kit.commands, Sfx::Glove, 0.8, 1.1);
                fx::dust(kit, base(x.to), hex(0xe3a878), 0.8);
            }
        }
    }
    let moments = play.moments();
    while let Some((at, m)) = moments.get(p.told).copied().filter(|m| t >= m.0) {
        p.told += 1;
        match m {
            Moment::Out(i, b) => {
                mood.cheer(0.35);
                court.buzz(p.pitcher, Haptic::Good);
                if i == 0 {
                    court.buzz(p.batter, Haptic::Bad);
                }
                if play.pick.is_none_or(|k| !k.air || at > k.t + 0.1) {
                    let first = moments[..p.told - 1].iter().any(|m| matches!(m.1, Moment::Out(..)));
                    let text = if first { "¡Doble jugada!".into() } else { format!("¡Eliminado en {}!", named(b)) };
                    fx::shout(&mut kit.commands, &text, hex(0xf0653f), 1.2);
                    sfx_with(&mut kit.commands, Sfx::Clap, 0.8, 1.0);
                }
            }
            Moment::Run(_) => {
                sfx_with(&mut kit.commands, Sfx::Good, 0.8, 1.0);
                mood.cheer(0.5);
                if play.kind != K::Homer {
                    fx::shout(&mut kit.commands, "¡Carrera!", hex(0xffb800), 1.1);
                }
                fx::burst(kit, Vec3::new(0.0, 1.2, 0.0), DYES[p.game.bats()], 14, 0.07, 3.0);
            }
        }
    }
    if !p.cried {
        let safe = play.runs[0].filter(|r| r.out.is_none()).map(|r| r.done());
        match play.kind {
            K::Foul if t > 0.55 => {
                p.cried = true;
                fx::shout(&mut kit.commands, "Falta", hex(0x3a9bd0), 0.8);
            }
            K::Homer if t > play.path.gone.unwrap_or(0.0) - 0.15 => {
                p.cried = true;
                let slam = p.game.bases == [true; 3];
                fx::shout(&mut kit.commands, if slam { "¡GRAN JONRÓN!" } else { "¡JONRÓN!" }, hex(0xffb800), 2.2);
                sfx(&mut kit.commands, Sfx::Fanfare);
                sfx_with(&mut kit.commands, Sfx::Cheer, 1.0, 1.0);
                mood.cheer(1.0);
                court.stat(p.batter, "homers", 1.0);
                if p.game.bases.iter().filter(|b| **b).count() >= 2 {
                    court.stat(p.batter, "big_homer", 1.0);
                }
                for k in 0..4 {
                    fx::firework(kit, Vec3::new(k as f32 * 11.0 - 16.0, 15.0 + (k % 2) as f32 * 4.0, -76.0), [DYES[p.game.bats()], hex(0xffc233)][k % 2], 2.0);
                }
            }
            K::Hit(n) if safe.is_some_and(|at| t > at.min(3.4)) => {
                p.cried = true;
                fx::shout(&mut kit.commands, ["¡Batazo!", "¡Doble!", "¡Triple!"][(n as usize).clamp(1, 3) - 1], hex(0x2f9e6a), 1.2);
                sfx_with(&mut kit.commands, Sfx::Cheer, 0.5 + 0.15 * n as f32, 1.0);
                mood.cheer(0.4 + 0.2 * n as f32);
            }
            _ => {}
        }
    }
    // Tras el jonrón, un corte a quien da la vuelta al cuadro.
    let homer = play.kind == K::Homer;
    if homer && !p.trot && t > play.path.gone.unwrap_or(0.0) + 0.9 {
        p.trot = true;
        p.replay = court.t() > p.last_replay + APART;
        cams.main.cut_to(Vec3::new(4.5, 1.7, -17.0), Vec3::new(12.0, 1.3, -14.0), 0.55);
    }
    let end = play.end + if homer { 2.6 } else { 0.0 };
    if t < end && !(hurry && t > play.end * 0.6 + 0.8) {
        return;
    }
    if play.kind == K::Foul {
        p.game.call(Call::Foul);
        p.go(Step::Ready);
        p.pause = 0.7;
        p.play = None;
        p.recut = true;
        anim(s, Who::Star(p.batter), |a| a.relax());
        return;
    }
    let m = play.moves();
    let (_, next) = p.game.settle(&m);
    p.next = next;
    // Quién se queda en cada base: el que ya corría, o un relevo por quien ha bateado.
    let old = p.runners;
    let mut fresh = [None; 3];
    for b in 1..4 {
        if let Some(Some(Some(to @ 1..=3))) = m.get(b) {
            fresh[*to as usize - 1] = old[b - 1];
        }
    }
    if let Some(Some(to @ 1..=3)) = m[0] {
        let used: Vec<usize> = fresh.iter().flatten().copied().collect();
        fresh[to as usize - 1] = (0..MATES).find(|k| *k != 2 && !used.contains(k));
    }
    p.runners = fresh;
    p.go(Step::After);
    // La jugada se queda quieta en su final hasta el corte.
    p.t = 0.45;
}

fn over(p: &mut Ballpark, kit: &mut Kit, court: &mut Court, cams: &mut Cameras, mood: &mut Mood) {
    p.go(Step::Over);
    court.hail((0..court.n()).filter(|i| p.game.winner().is_none_or(|t| p.teams[*i] == t)).collect());
    sfx(&mut kit.commands, Sfx::Fanfare);
    sfx_with(&mut kit.commands, Sfx::Cheer, 1.0, 1.0);
    mood.cheer(1.0);
    fx::hooray(kit, Vec3::new(0.0, 3.2, -5.0));
    cams.aside(true);
    cams.main.cut_to(Vec3::new(3.5, 2.1, 1.6), Vec3::new(0.0, 1.2, -5.5), 0.72);
    cams.main.drift(0.10, 0.08);
}

fn finish(p: &Ballpark, court: &mut Court) {
    let g = &p.game;
    let runs = [g.runs(0), g.runs(1)];
    let marks: Vec<Option<f32>> = p.teams.iter().map(|t| Some(runs[*t] as f32 - runs[1 - *t] as f32)).collect();
    for (i, t) in p.teams.iter().enumerate() {
        if g.winner() == Some(*t) && runs[1 - *t] == 0 {
            court.stat(i, "shutout", 1.0);
        }
    }
    let reports = rank(&marks, false, |i| {
        let t = p.teams[i];
        format!("{} {} a {}", TEAMS[t], runs[t], runs[1 - t])
    });
    court.finish(reports);
}

fn pads(p: &Ballpark, court: &mut Court) {
    for i in court.people() {
        if i == p.batter {
            let pad = Pad::new(Gesture::Bat).hint("Pronto va a la izquierda; tarde, a la derecha.");
            match p.step {
                Step::Ready | Step::Windup(_) => court.pad(i, "¡Al bate!", "Espera la bola.", true, pad),
                Step::Flight => court.pad(i, "¡Ahora!", "Batea si viene buena.", true, pad),
                _ => court.pad(i, "Al bate", "Mira la jugada.", false, pad),
            }
        } else if i == p.pitcher {
            let ready = p.step == Step::Ready;
            let keys = Kind::ALL.iter().map(|k| PadKey::new(k.label()).on(*k == p.kind).off(!ready)).collect();
            let hint = if ready && p.t > WARN { "Lanza ya o se lanzará sola." } else { "El lado y la altura del gesto mandan la bola." };
            let pad = Pad::new(Gesture::Pitch).grip("Mantén y lanza").keys(keys).hint(hint);
            let (title, text) = if ready { ("¡Lanzas tú!", "Elige la bola y haz el gesto.") } else { ("Lanzas tú", "Mira la jugada.") };
            court.pad(i, title, text, ready, pad);
        } else if p.teams[i] == p.game.bats() {
            court.watch(i, "Enseguida bateas", "Anima a tu equipo.");
        } else {
            court.watch(i, "En el campo", "Tu jugador defiende solo.");
        }
    }
}

/// Adónde va cada uno y lo que hace.
fn actors(p: &mut Ballpark, s: &mut Stuff, dt: f32) {
    let (t, live) = (p.live(), p.step == Step::Live || p.step == Step::After && p.play.is_some());
    let t = if p.step == Step::After { p.play.as_ref().map_or(0.0, |x| x.end) } else { t };
    let mut held = None;
    let play = p.play.clone().filter(|_| live);
    for (who, mut tr, mut a, mut vis) in &mut s.people {
        let post = if p.step == Step::Over { curtain(p, *who, &mut tr, &mut a) } else { p.post(*who) };
        let want = if post == Post::Off { Visibility::Hidden } else { Visibility::Inherited };
        if *vis != want {
            *vis = want;
        }
        if p.step == Step::Over {
            continue;
        }
        match post {
            Post::Field(k) => {
                let at = play.as_ref().map_or(HOMES[k], |x| x.fielder(k, t));
                let v = (at - tr.translation).with_y(0.0) / dt.max(1e-3);
                let jump = v.length() > 25.0;
                tr.translation = at;
                let running = v.length() > 0.8 && !jump;
                let d = if running { v } else { p.ball.with_y(0.0) - at.with_y(0.0) };
                let d = if k == PITCHER && !live { Vec3::Z } else if d.length() < 0.6 { -at.with_y(0.0) + Vec3::Z } else { d };
                tr.rotation = tr.rotation.slerp(facing(d), if jump { 1.0 } else { 1.0 - (-12.0 * dt).exp() });
                a.play(if k == PITCHER && !live { Anim::PitchReady } else if running { Anim::Idle } else { Anim::FieldReady });
                a.look = Some(Target::World(if p.step == Step::Ready { Vec3::new(0.0, 1.2, 0.0) } else { p.ball }));
                if let Some(x) = &play {
                    defend(k, x, t, dt, &mut a);
                    if x.ball(t).1 == Some(k) {
                        held = Some(tr.transform_point(a.fist(LEFT).translation));
                    }
                } else if k == CATCHER {
                    // El guante va adonde llega la bola.
                    let due = matches!(p.step, Step::Flight | Step::Called) && p.hit.is_none();
                    let goal = if due { Vec3::new(p.pitch.target.x, p.pitch.target.y.max(0.25), 1.12) } else { Vec3::new(0.0, 0.8, 1.15) };
                    p.glove = if p.glove == Vec3::ZERO { goal } else { p.glove.lerp(goal, 1.0 - (-9.0 * dt).exp()) };
                    a.reach(Limb::LeftHand, Target::World(p.glove));
                    held = matches!(p.step, Step::Called | Step::After).then(|| tr.transform_point(a.fist(LEFT).translation)).or(held);
                } else if k != PITCHER {
                    a.release(Limb::LeftHand);
                }
            }
            Post::Bat => match play.as_ref().and_then(|x| x.runs[0]) {
                Some(r) if t > r.start => runner(&r, t, dt, &mut tr, &mut a, p.ball),
                _ => {
                    let striking = a.acting().is_some_and(|x| x.0 == Action::BatSwing);
                    tr.translation = STANCE;
                    tr.rotation = facing(Vec3::X);
                    if p.step != Step::After {
                        a.play(Anim::BatReady);
                    }
                    a.look = Some(Target::World(if p.ball.y > -5.0 { p.ball } else { HAND }));
                    let load = match p.step { Step::Windup(left) => 1.0 - (left / ARM).clamp(0.0, 1.0), Step::Flight if p.cut.is_none() => 1.0, _ => 0.0 };
                    if load > 0.0 && !striking || p.step == Step::Flight && p.cut.is_none_or(|c| !c.shown) {
                        a.wind(Action::BatSwing, load);
                    } else {
                        a.unwind();
                    }
                }
            },
            Post::Run(b) => {
                let still = field::Run { from: b as u8, to: b as u8, start: 0.0, out: None };
                let r = play.as_ref().and_then(|x| x.runs[b]).unwrap_or(still);
                runner(&r, if play.is_some() { t } else { 0.0 }, dt, &mut tr, &mut a, p.ball);
            }
            Post::Deck(i) => {
                let side = if p.game.bottom { 1.0 } else { -1.0 };
                tr.translation = Vec3::new(side * (4.4 + 0.8 * (i % 2) as f32), 0.0, 1.8);
                tr.rotation = facing(-tr.translation.with_y(0.0) + Vec3::Z * -2.0);
                a.play(Anim::Watch);
                a.look = Some(Target::World(p.ball));
            }
            Post::Off => {}
        }
    }
    p.ball = match (&play, p.step) {
        _ if held.is_some() => {
            let to = held.unwrap_or_default();
            if p.ball.distance(to) > 4.0 { to } else { p.ball.lerp(to, 1.0 - (-28.0 * dt).exp()) }
        }
        (Some(x), _) => x.ball(t).0,
        (None, Step::Flight) => p.pitch.at(p.air),
        (None, Step::Over) => Vec3::NEG_Y * 50.0,
        _ => HAND + Vec3::Y * -60.0,
    };
}

/// Corre, celebra o se marcha.
fn runner(r: &field::Run, t: f32, dt: f32, tr: &mut Transform, a: &mut AvatarAnim, ball: Vec3) {
    let t = r.out.map_or(t, |o| t.min(o + 0.25));
    let (at, dir) = r.at(t);
    let jump = tr.translation.distance(at) > 4.0;
    tr.translation = at;
    let d = dir.unwrap_or(if r.to == 4 { Vec3::X } else { base(r.to.min(3) + 1) - base(r.to.min(3)) });
    tr.rotation = tr.rotation.slerp(facing(d), if jump { 1.0 } else { 1.0 - (-11.0 * dt).exp() });
    a.unwind();
    a.play(match (dir, r.out) {
        (Some(_), _) => Anim::Idle,
        (None, Some(o)) if t >= o => woe(r.from as usize),
        (None, _) if t > 0.6 && r.to > r.from => joy(r.from as usize),
        _ => Anim::FieldReady,
    });
    a.look = Some(Target::World(ball));
}

/// Coger, tirar y recibir, cada cosa en su instante.
fn defend(k: usize, x: &Play, t: f32, dt: f32, a: &mut AvatarAnim) {
    a.release(Limb::LeftHand);
    let soon = |at: f32, lead: f32| t < at - lead + dt && t >= at - lead;
    if let Some(p) = x.pick.filter(|p| p.who == k && x.kind != field::Kind::Walk) {
        let low = p.at.y < 0.7;
        if soon(p.t, 0.32) || t <= dt && p.t < 0.32 {
            a.strike(if low { Action::Scoop } else { Action::Catch }, (p.t - t).max(0.05)).meet(p.at);
        }
    }
    for y in &x.throws {
        if y.by == k && soon(y.t0, 0.30) {
            a.strike(Action::Throw, (y.t0 - t).max(0.05));
        }
        if y.cover == k && soon(y.t1, 0.30) {
            a.strike(Action::Catch, (y.t1 - t).max(0.05)).meet(base(y.to) + Vec3::Y * 1.2);
        }
    }
}

/// El final: los que ganan, juntos junto al plato; los otros, más atrás.
fn curtain(p: &Ballpark, who: Who, tr: &mut Transform, a: &mut AvatarAnim) -> Post {
    let (team, k) = match who {
        Who::Star(i) => (p.teams[i], i % 2),
        Who::Mate(t, k) => (t, k + 2),
    };
    let win = p.game.winner().is_none_or(|w| w == team);
    if !win && k > 3 {
        return Post::Off;
    }
    let at = if win {
        let (row, col) = (k / 4, k % 4);
        Vec3::new((col as f32 - 1.5) * 1.15 + 0.5 * row as f32 - 0.4, 0.0, -4.6 - 1.2 * row as f32)
    } else {
        Vec3::new(-6.0 - 0.9 * k as f32, 0.0, -10.5)
    };
    tr.translation = at + if p.game.winner().is_none() && team == 1 { Vec3::new(0.3, 0.0, -2.6) } else { Vec3::ZERO };
    tr.rotation = facing(Vec3::new(3.5, 0.0, 1.6) - at);
    a.look = None;
    a.unwind();
    a.release(Limb::LeftHand);
    a.play(if win { joy(k) } else { woe(k) });
    Post::Deck(0)
}

fn wear(p: &Ballpark, s: &mut Stuff) {
    let running = p.play.as_ref().is_some_and(|x| x.runs[0].is_some_and(|r| p.t > r.start) && p.step == Step::Live) || p.step == Step::After && p.play.is_some();
    for (w, mut vis) in &mut s.worn {
        let post = p.post(w.0);
        let over = p.step == Step::Over;
        let on = match w.1 {
            What::Bat => post == Post::Bat && !running && !over,
            What::Mitt => matches!(post, Post::Field(_)) && !over,
            What::Helmet => matches!(post, Post::Bat | Post::Run(_)) && !over,
            What::Ball => post == Post::Field(PITCHER) && matches!(p.step, Step::Ready | Step::Windup(_) | Step::Switch),
        };
        let want = if on { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}

fn props(p: &Ballpark, s: &mut Stuff, level: Difficulty, t: f32) {
    let duel = matches!(p.step, Step::Ready | Step::Windup(_) | Step::Flight | Step::Called);
    let guide = p.human[p.batter] && level != Difficulty::Hard && p.step == Step::Flight && p.cut.is_none();
    let left = p.pitch.time - p.air;
    for (prop, mut tr) in &mut s.props {
        match prop {
            Prop::Ball => {
                tr.translation = p.ball;
                tr.scale = Vec3::splat(if p.step == Step::Live { swell(p.ball) } else { 1.0 });
                tr.rotate_x(-0.35);
            }
            Prop::Zone => tr.scale = Vec3::splat(if duel { 1.0 } else { 1e-3 }),
            Prop::Print => {
                let at = p.print.filter(|_| duel && p.step != Step::Flight);
                tr.translation = at.map_or(Vec3::NEG_Y * 50.0, |q| q.extend(0.02));
                tr.scale = Vec3::splat(0.055);
            }
            Prop::Goal | Prop::Ring => {
                tr.translation = p.pitch.target.extend(0.03);
                let k = (left / 0.8).clamp(0.0, 1.0);
                let near = left < 0.16;
                tr.scale = Vec3::splat(if !guide || left > 0.8 { 1e-3 } else if *prop == Prop::Goal { 0.085 * if near { 1.2 + 0.1 * (t * 26.0).sin() } else { 1.0 } } else { 0.085 + 0.55 * k });
            }
        }
    }
}

fn digits(p: &mut Ballpark, kit: &mut Kit, s: &mut Stuff) {
    let row = |t: usize| {
        let g = &p.game;
        let cell = |k: usize| g.line[t].get(k).map_or(' ', |r| char::from_digit((*r).min(9), 10).unwrap_or(' '));
        let n = g.runs(t).min(99);
        [cell(0), cell(1), cell(2), cell(3), if n > 9 { char::from_digit(n / 10, 10).unwrap_or(' ') } else { ' ' }, char::from_digit(n % 10, 10).unwrap_or(' ')]
    };
    let now = [row(0), row(1)];
    if now == p.board {
        return;
    }
    p.board = now;
    for (d, mut m) in &mut s.digits {
        m.0 = scene::digit(kit, now[d.0][d.1]);
    }
}

fn hud(p: &mut Ballpark, court: &mut Court) {
    let g = &p.game;
    court.hud.own_cards = true;
    let d = Diamond { balls: g.balls.min(3), strikes: g.strikes.min(2), outs: g.outs.min(2), bases: g.bases, inning: g.title(), runs: (0..2).map(|t| (TEAMS[t].to_string(), g.runs(t), DYES[t])).collect() };
    court.hud.pin("béisbol", 0, None, Corner::TopLeft, Plate::Baseball(d));
    let quiet = matches!(p.step, Step::Ready | Step::Windup(_));
    let sub = if quiet { format!("Batea {} · Lanza {}", court.session.name(p.batter), court.session.name(p.pitcher)) } else { String::new() };
    if court.hud.subtitle != sub {
        court.hud.subtitle = sub;
    }
    let hint = if p.step == Step::Ready && p.human[p.pitcher] && p.t > WARN {
        format!("{}: lanza ya o se lanzará sola", court.session.name(p.pitcher))
    } else if quiet && p.pitches < 3 && p.human[p.batter] {
        "Batea cuando la bola llegue al plato. Si viene mala, déjala pasar.".into()
    } else if quiet && p.pitches < 3 && p.human[p.pitcher] {
        "Elige la bola y lanza: el lado y la altura del gesto mandan.".into()
    } else if quiet && g.frame() + 1 >= MERCY {
        format!("Con {MERCY} carreras se cambia de campo")
    } else {
        String::new()
    };
    if court.hud.hint != hint {
        court.hud.hint = hint;
    }
    p.calls.clear();
}

/// Detrás del plato: quien batea a la izquierda, y enfrente quien lanza.
pub fn at_bat(narrow: bool) -> (Vec3, Vec3, f32) {
    if narrow { (Vec3::new(-0.42, 2.70, 5.6), Vec3::new(-0.10, 0.80, -6.0), 0.70) } else { (Vec3::new(-0.42, 2.70, 5.6), Vec3::new(0.05, 0.75, -6.0), 0.57) }
}

/// Detrás de quien lanza: la zona, al fondo, y quien batea.
pub fn on_mound(narrow: bool) -> (Vec3, Vec3, f32) {
    if narrow { (Vec3::new(1.15, 2.95, -18.6), Vec3::new(-0.10, 1.05, 0.0), 0.42) } else { (Vec3::new(1.7, 2.9, -18.8), Vec3::new(-0.35, 1.05, 0.0), 0.36) }
}

/// Siguiendo a la bola por el campo: cuanto más lejos la jugada, más se adentra y más cierra el plano.
pub fn chase(focus: Vec3) -> (Vec3, Vec3, f32) {
    let far = focus.xz().length();
    let eye = Vec3::new(focus.x * 0.36, 7.8 + focus.y * 0.12, 8.0 - far * 0.48);
    (eye, Vec3::new(focus.x, focus.y * 0.7 + 0.4, focus.z.min(-3.0)), 0.60 - 0.25 * ((far - 14.0) / 45.0).clamp(0.0, 1.0))
}

/// Cuánto se agranda la bola bateada según se aleja: en un estadio, de las gradas al plato, se pierde.
pub fn swell(ball: Vec3) -> f32 {
    1.0 + 1.7 * (ball.xz().length() / 45.0).min(1.0)
}

/// ¿Se está en el duelo entre quien lanza y quien batea, o ya en la jugada?
fn dueling(p: &Ballpark) -> bool {
    matches!(p.step, Step::Ready | Step::Windup(_) | Step::Flight | Step::Called) || p.step == Step::After && p.play.is_none() || p.step == Step::Live && p.t < HOLD
}

/// Con la pantalla partida, cada nombre sale en la vista de la otra persona: el propio solo taparía.
fn tags(p: &Ballpark, s: &mut Stuff) {
    for mut l in &mut s.names {
        let Some(Who::Star(i)) = l.follow.and_then(|e| s.who.get(e).ok()) else { continue };
        let view = p.views.iter().position(|v| v == i).filter(|_| dueling(p)).map(|k| 1 - k);
        if l.view != view {
            l.view = view;
        }
    }
}

fn film(p: &mut Ballpark, cams: &mut Cameras, dt: f32) {
    let duel = dueling(p);
    let goal = match p.step {
        Step::Live if p.trot => p.play.as_ref().and_then(|x| x.runs[0]).map_or(p.ball, |r| r.at(p.t).0 + Vec3::Y * 1.2),
        Step::Live | Step::After if p.play.is_some() => p.ball,
        _ => Vec3::new(0.0, 1.0, -8.0),
    };
    p.focus += (goal - p.focus) * (1.0 - (-9.0 * dt).exp());
    // Con personas en los dos lados, media pantalla para cada una.
    let both = p.human[p.batter] && p.human[p.pitcher];
    let want = if both { vec![p.batter, p.pitcher] } else { vec![] };
    if want != p.views && p.step == Step::Ready {
        if want.is_empty() { cams.join() } else { cams.split(&want) }
        p.views = want;
        p.recut = true;
    }
    if duel {
        cams.aside(false);
        if !p.views.is_empty() {
            for (i, shot) in [(p.batter, at_bat(true)), (p.pitcher, on_mound(true))] {
                let rig = cams.rig(i);
                if p.recut { rig.cut_to(shot.0, shot.1, shot.2) } else { rig.aim(shot.0, shot.1, shot.2) }
                rig.speed = 3.0;
            }
        } else {
            // Se mira desde quien juega; si batea la CPU a otra CPU, desde el plato.
            let shot = if p.human[p.pitcher] && !p.human[p.batter] { on_mound(false) } else { at_bat(false) };
            if p.recut { cams.main.cut_to(shot.0, shot.1, shot.2) } else { cams.main.aim(shot.0, shot.1, shot.2) }
            cams.main.speed = 3.0;
        }
        p.recut = false;
        return;
    }
    if matches!(p.step, Step::Switch | Step::Over) || p.play.is_none() {
        return;
    }
    let first = p.step == Step::Live && p.t < HOLD + 1.5 * dt;
    cams.aside(true);
    if p.trot {
        cams.main.aim(p.focus * 0.55 + Vec3::new(0.0, 1.4, -6.5), p.focus, 0.52);
        cams.main.speed = 3.0;
        return;
    }
    let (eye, look, fov) = chase(p.focus);
    // Desde detrás de quien lanza no se cruza el campo volando: se corta.
    if first && (cams.main.eye.z < -5.0 || !p.views.is_empty()) { cams.main.cut_to(eye, look, 0.66) } else { cams.main.aim(eye, look, fov) }
    cams.main.speed = 4.5;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::ball;

    /// La bola se ve desde el sofá cuando importa, a pantalla entera y en media.
    #[test]
    fn the_ball_can_be_seen() {
        let radius = 2.5 * flight::R;
        let pitch = [("en la mano", HAND), ("a medio camino", Vec3::new(-0.1, 1.9, -9.0)), ("sobre el plato", ZONE.extend(0.0))];
        for (pane, narrow) in [(Vec2::ONE, false), (Vec2::new(0.5, 1.0), true)] {
            ball::check(at_bat(narrow), pane, radius, &pitch);
            ball::check(on_mound(narrow), pane, radius, &pitch[1..]);
        }
        for (name, at) in [("batazo", Vec3::new(4.0, 5.0, -18.0)), ("al fondo", Vec3::new(-18.0, 9.0, -50.0)), ("jonrón", Vec3::new(12.0, 14.0, -78.0))] {
            ball::check(chase(at), Vec2::ONE, radius * swell(at), &[(name, at)]);
        }
    }

    /// Gesto a la derecha, bola a la derecha de quien lanza y de su pantalla, con cualquier bola y
    /// también con el dedo; quien batea la ve venir por su otro lado.
    #[test]
    fn a_throw_to_the_right_goes_right_on_screen() {
        use crate::motion::touch::{Swipe, swipe};
        let right = |(eye, look, _): (Vec3, Vec3, f32), p: Vec3| Transform::from_translation(eye).looking_at(look, Vec3::Y).to_matrix().inverse().transform_point3(p);
        let screen = |v: (Vec3, Vec3, f32), p: Vec3| { let q = right(v, p); q.x / -q.z };
        for kind in Kind::ALL {
            let send = |g: Swing| deliver(&g, kind, 0.84, 0.0, &mut |_| 0.0);
            let finger = |x: f32| {
                let Some(Act::Throw(g)) = swipe(Gesture::Pitch, Swipe { way: Vec2::new(x, 0.45), speed: 2.6, curve: 0.0 }) else { panic!("no lanza") };
                send(g)
            };
            let arm = |side: f32| send(Swing { side, ..Swing::new(0.8) });
            for (l, r) in [(arm(-0.7), arm(0.7)), (finger(-0.3), finger(0.3))] {
                for narrow in [false, true] {
                    let x = |p: &Pitch| screen(on_mound(narrow), p.at(p.time));
                    assert!(x(&r) > x(&l) + 0.01, "{kind:?}: a la derecha {} y a la izquierda {}", x(&r), x(&l));
                    let x = |p: &Pitch| screen(at_bat(narrow), p.at(p.time));
                    assert!(x(&r) < x(&l), "{kind:?}: quien batea lo ve al revés");
                }
            }
        }
        // La curva y la slider acaban yéndose hacia el lado del guante, a la izquierda de quien
        // lanza: lo que se aparta de la línea recta en el último tramo.
        let late = |kind: Kind| {
            let p = Pitch::new(kind, ZONE, 0.8, 0.84);
            let line = HAND.lerp(ZONE.extend(0.0), 0.75);
            screen(on_mound(false), p.at(p.time * 0.75)) - screen(on_mound(false), line)
        };
        assert!(late(Kind::Slider) > late(Kind::Curve) && late(Kind::Curve) > 0.0 && late(Kind::Fast).abs() < 1e-4);
    }

    #[test]
    fn only_people_bat_and_pitch_if_there_are_any() {
        assert_eq!(lineup(0, &[0, 1, 1, 0], &[true, false, false, false]), [0]);
        assert_eq!(lineup(1, &[0, 1, 1, 0], &[true, false, false, false]), [1, 2]);
    }
}
