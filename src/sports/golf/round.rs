//! El recorrido: presentar el hoyo, apuntar, golpear, seguir la bola, embocar y pasar al siguiente.
//! Vale para el golf y para el golf con disco; lo que cambia lo pone `Craft`.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::chart::{self, Chart, Plan};
use super::course::{Field, NAMES};
use super::craft::{Craft, Shot, Words, clear};
use super::physics::{Event, Lie, Trace, Turf, turn};
use super::rules::{self, Card, Play, cap, gimme, signed};
use super::scene::{self, BALL, BIG, DOTS, Frame, Reading, Set, Tended, hidden, smooth};
use crate::audio::{Sfx, sfx, sfx_with};
use crate::avatar::anim::{joy, woe};
use crate::avatar::{Anim, AvatarAnim, Target};
use crate::gear::{self, Look, RIGHT};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Source, Swing};
use crate::network::{Haptic, Pad, PadKey};
use crate::play::hud::{Corner, Gauge, Piece};
use crate::play::intro::Skip;
use crate::play::replay::{Recorded, Replay};
use crate::play::{Actor, Court, crowd, fx, gauss, rank};
use crate::progress::Progress;
use crate::sky;
use crate::state::*;
use crate::ui::scenery::CameraRig;
use crate::ui::world::WorldLabel;

/// Segundos para tirar, cuándo se avisa y lo que se espera a quien ya ha dejado pasar un turno.
const LIMIT: f32 = 22.0;
const WARN: f32 = 13.0;
const ABSENT: f32 = 6.0;
/// Metros por segundo al andar.
const PACE: f32 = 3.2;

type Actors<'w, 's, 'a, 'b, 'c> = Query<'w, 's, (&'a Actor, &'b mut Transform, &'c mut AvatarAnim)>;
type Props<'w, 's, 'a> = Query<'w, 's, &'a mut Transform, Without<Actor>>;
type Framing = (Vec3, Vec3, f32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// La cámara enseña el hoyo.
    Present,
    /// Quien tira llega a su bola.
    Walk,
    Aim,
    /// El palo ya baja: faltan estos segundos.
    Strike(f32),
    Fly,
    /// Se mira cómo ha quedado.
    Look(f32),
    /// Tarjeta del hoyo.
    Tally,
    Finale,
}

#[derive(Resource)]
pub struct Round {
    pub craft: &'static dyn Craft,
    pub frame: Frame,
    pub field: Field,
    /// Hoyos que se juegan y por cuál se va.
    pub holes: Vec<usize>,
    pub now: usize,
    pub pars: Vec<u8>,
    pub cards: Vec<Card>,
    pub plays: Vec<Play>,
    /// Dónde está la bola de cada uno, en la isla.
    pub balls: Vec<Vec3>,
    order: Vec<usize>,
    last: Option<usize>,
    pub step: Step,
    /// Segundos en este paso.
    pub t: f32,
    /// Lo buena que es hoy cada CPU.
    form: Vec<f32>,
    avatars: Vec<Entity>,
    scales: Vec<f32>,
    looks: Vec<Look>,
    /// Palo que lleva cada uno.
    held: Vec<Option<usize>>,
    set: Set,
    /// Dónde está la cámara, y el resplandor que acompaña a la bola.
    pub eye: Vec3,
    halo: Entity,
    /// Viento de este hoyo y de este golpe, en la isla.
    breeze: Vec3,
    pub wind: Vec3,
    // ---- Golpe que se prepara
    pub tool: usize,
    /// Dirección de partida y lo que se ha movido desde ella.
    base: Vec2,
    angle: f32,
    /// A dónde se tira y la fuerza que hace falta.
    to: Vec3,
    pub need: f32,
    preview: Trace,
    /// Con qué se calculó lo anterior, y cuándo.
    seen: (usize, f32, f32),
    power: f32,
    plan: Option<Shot>,
    ready: Option<(Shot, Vec3)>,
    pub trace: Trace,
    /// Suceso del vuelo que toca y altura máxima ya pasada.
    next: usize,
    /// Plano de llegada: ya se ha cortado a él.
    reception: Option<Framing>,
    gripped: f32,
    practice: f32,
    warned: bool,
    absent: Vec<bool>,
    hurry: bool,
    since: usize,
    replayed: bool,
    /// Gana quien está en esa situación: para el consejo del último hoyo.
    grid: bool,
    /// Lo que se ve al acabar un golpe.
    verdict: Verdict,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Verdict {
    holed: bool,
    gift: bool,
    lost: bool,
    gave_up: bool,
}

impl Round {
    fn go(&mut self, s: Step) {
        (self.step, self.t) = (s, 0.0);
    }

    pub fn par(&self) -> u8 {
        self.field.par
    }

    fn dir(&self) -> Vec2 {
        turn(self.base, self.angle)
    }

    fn w(&self, p: Vec3) -> Vec3 {
        self.frame.world(p)
    }

    /// Lo de cada uno contra el par, contando solo hoyos acabados.
    pub fn over(&self) -> Vec<i32> {
        self.cards.iter().map(|c| c.over(&self.pars)).collect()
    }

    fn last_hole(&self) -> bool {
        self.now + 1 == self.holes.len()
    }

    /// Encuadre de quien apunta: detrás de la bola, con la línea de tiro al frente.
    fn framing(&self) -> Framing {
        let (p, d) = (self.balls_at(), self.dir());
        let (d, r) = (Vec3::new(d.x, 0.0, d.y), Vec3::new(-d.y, 0.0, d.x));
        if self.craft.putts(self.tool) {
            let far = self.field.left(p).min(14.0);
            let eye = p - d * (3.4 + 0.08 * far) + r * 0.75 + Vec3::Y * (1.95 + 0.04 * far);
            let look = p + d * (0.9 + far * 0.55) + Vec3::Y * 0.35;
            return (self.w(eye), self.w(look), 0.80);
        }
        let look = p + d * 12.0 + Vec3::Y * 0.2;
        let spots = [(6.6, 2.9, 0.8), (6.6, 2.9, -0.5), (5.4, 2.7, 1.0), (4.6, 2.6, 0.8), (4.0, 2.5, -0.5), (3.4, 2.5, 0.6), (5.0, 4.0, 0.6)];
        let at = |(back, up, side): (f32, f32, f32)| p - d * back + r * side + Vec3::Y * up;
        let eye = spots.into_iter().map(at).find(|e| clear(&self.field, *e, p + Vec3::Y)).unwrap_or_else(|| at(spots[4]));
        let floor = self.field.height(eye.xz()) + 0.9;
        (self.w(eye.with_y(eye.y.max(floor))), self.w(look), 0.84)
    }

    fn balls_at(&self) -> Vec3 {
        self.last.map_or(self.field.tee, |i| self.balls[i])
    }

    /// Sitio de quien mira: a un lado de quien tira o, en el green, alrededor del hoyo.
    fn gallery(&self, i: usize, me: usize, n: usize) -> Transform {
        let k = (i + n - me) % n - 1;
        let (p, d) = (self.balls[me], self.dir());
        let r = Vec2::new(-d.y, d.x);
        let (q, eyes) = if self.craft.putts(self.tool) {
            let away = 3.3 + 0.25 * (k % 3) as f32;
            let side = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
            let a = side * (0.62 + 0.38 * (k / 2) as f32);
            (self.field.cup.xz() + turn(d, a) * away, p)
        } else {
            // De tres en fondo y hacia delante: así caben a la izquierda de la barra de fuerza.
            let (row, col) = (k / 3, k % 3);
            (p.xz() + r * (2.55 + 0.88 * col as f32 + 0.25 * row as f32) + d * (0.7 + 1.35 * row as f32 - 0.2 * col as f32), p + Vec3::new(d.x, 0.0, d.y) * 1.5)
        };
        let q = if self.field.lie(q) == Lie::Water { p.xz() - d * (1.5 + 0.8 * k as f32) + r * 2.0 } else { q };
        let at = Vec3::new(q.x, self.field.height(q), q.y);
        let to = eyes - at;
        Transform::from_translation(at).with_rotation(Quat::from_rotation_y(to.x.atan2(to.z)))
    }

    /// Dónde ha de estar cada uno, en el mundo.
    fn spot(&self, i: usize, n: usize) -> Transform {
        let me = self.last.unwrap_or(self.order[0]);
        let t = if i == me { self.craft.stance(self.tool, self.balls[i], self.dir(), self.scales[i]) } else { self.gallery(i, me, n) };
        let t = Transform { translation: t.translation.with_y(self.field.height(t.translation.xz())), ..t };
        self.frame.place(t)
    }

    /// Prepara el golpe que toca: palo, dirección y fuerza.
    fn read(&mut self, tool: usize, level: Difficulty) {
        self.tool = tool;
        let p = self.balls_at();
        self.to = self.craft.target(&self.field, p, tool);
        let straight = (self.to - p).xz().normalize_or(Vec2::NEG_Y);
        let best = self.craft.solve(&self.field, p, tool, self.to, self.wind);
        // En fácil, la línea ya cuenta con la caída y el viento; en difícil, eso es cosa tuya.
        self.base = straight.lerp(best.dir, level.pick(1.0, 0.55, 0.0)).normalize_or(straight);
        (self.angle, self.need) = (0.0, best.power);
        self.seen = (usize::MAX, 0.0, 0.0);
    }

    /// Rehace la fuerza y la línea si ha cambiado algo, sin hacerlo en cada fotograma.
    fn refresh(&mut self, live: f32) {
        let key = (self.tool, self.angle + live, self.t);
        let moved = key.0 != self.seen.0 || (key.1 - self.seen.1).abs() > 0.004;
        if !moved || key.0 == self.seen.0 && self.t - self.seen.2 < 0.09 {
            return;
        }
        self.seen = key;
        let p = self.balls_at();
        let dir = turn(self.base, self.angle + live);
        let far = (self.to - p).xz().length();
        self.need = self.craft.need(&self.field, p, self.tool, dir, far, self.wind);
        self.preview = self.craft.run(&self.field, p, &Shot { tool: self.tool, dir, power: self.need, curve: 0.0, loft: 0.0 }, self.wind, true);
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
    chart: ResMut<'w, Chart>,
    tended: ResMut<'w, Tended>,
    reading: ResMut<'w, Reading>,
}

/// Monta la partida. `first` elige el tramo del campo.
pub fn start(kit: &mut Kit, session: &Session, game: &crate::play::Match, progress: &Progress, rig: &mut CameraRig, craft: &'static dyn Craft, first: usize) {
    let root = fx::scene_root(kit);
    let n = session.len();
    let holes: Vec<usize> = rules::course(game.option, first).collect();
    let fields: Vec<Field> = holes.iter().map(|k| craft.field(*k)).collect();
    let pars = fields.iter().map(|f| f.par).collect();
    let field = craft.field(holes[0]);
    let frame = Frame::of(craft.sport());
    let looks: Vec<Look> = (0..n)
        .map(|i| {
            let points = if game.champion == Some(i) { crate::progress::skill::CHAMPION } else { progress.skill(&session.players[i].spec.id, craft.sport()) };
            Look::of(PLAYER_COLORS[i], points)
        })
        .collect();
    let set = scene::props(kit, &looks, craft.ball());
    let (round, glow) = (kit.ball(), kit.material("resplandor", Color::WHITE.with_alpha(0.30), |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, ..default() }));
    let halo = kit.commands.spawn((Mesh3d(round), MeshMaterial3d(glow), hidden(), bevy::light::NotShadowCaster)).id();
    let tee = field.tee;
    let mut kids: Vec<Entity> = set.balls.iter().chain(&set.coins).chain(&set.dots).chain([&set.ring, &halo, &set.beam, &set.pin]).copied().collect();
    for (b, l) in set.balls.iter().zip(&looks) {
        kit.commands.entity(*b).insert(Recorded);
        if craft.leaves_hand() {
            crate::sports::disc::scene::shine(kit, *b, l.color);
        }
        let t = gear::trail_like(kit, *b, Vec3::ZERO, lighten(l.color, 0.3).with_alpha(0.72), 0.085, 0.6);
        kids.push(t);
    }
    // Gradas junto al último green.
    let end = &crate::island::links::holes()[*holes.last().unwrap_or(&0)];
    kids.extend(scene::stands(kit, end, &frame));
    let mut r = Round {
        craft,
        frame,
        pars,
        holes,
        now: 0,
        cards: vec![Card::default(); n],
        plays: vec![],
        balls: vec![tee; n],
        order: (0..n).collect(),
        last: None,
        step: Step::Present,
        t: 0.0,
        form: vec![],
        avatars: vec![],
        scales: session.players.iter().map(|p| p.spec.scale()).collect(),
        looks,
        held: vec![None; n],
        set,
        eye: Vec3::ZERO,
        halo,
        breeze: Vec3::ZERO,
        wind: Vec3::ZERO,
        tool: 0,
        base: Vec2::NEG_Y,
        angle: 0.0,
        to: tee,
        need: 0.5,
        preview: default(),
        seen: (usize::MAX, 0.0, 0.0),
        power: 0.0,
        plan: None,
        ready: None,
        trace: default(),
        next: 0,
        reception: None,
        gripped: 0.0,
        practice: 0.0,
        warned: false,
        absent: vec![false; n],
        hurry: false,
        since: 9,
        replayed: false,
        grid: false,
        verdict: default(),
        field,
    };
    r.read(craft.choose(&r.field, tee), Difficulty::Easy);
    for i in 0..n {
        let at = r.spot(i, n);
        let e = fx::player(kit, session, i, at, if i == 0 { craft.poses(r.tool).0 } else { Anim::Idle });
        fx::name_over(kit, e, i, session, 1.98);
        kit.commands.entity(e).insert(Recorded);
        r.avatars.push(e);
        kids.push(e);
        equip(kit, &mut r, i);
    }
    kit.adopt(root, &kids);
    let (eye, look, fov) = r.framing();
    rig.cut_to(eye, look, fov);
    chart::spawn(&mut kit.commands);
    kit.commands.insert_resource(Chart::default());
    kit.commands.insert_resource(Tended::default());
    kit.commands.insert_resource(Reading::default());
    kit.commands.insert_resource(r);
}

/// Le pone en la mano lo que toca.
fn equip(kit: &mut Kit, r: &mut Round, i: usize) {
    if r.held[i] == Some(r.tool) {
        return;
    }
    if r.held[i].is_some() {
        gear::drop_all(&mut kit.commands, r.avatars[i]);
    }
    gear::hold(kit, r.avatars[i], RIGHT, r.craft.piece(r.tool), r.looks[i]);
    r.held[i] = Some(r.tool);
}

/// Una hora más tarde: el último hoyo se juega con otra luz.
fn later(d: Daytime) -> sky::Look {
    match d {
        Daytime::Day => sky::Look::SUNSET,
        _ => sky::Look::NIGHT,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn play(mut kit: Kit, mut court: Court, mut r: ResMut<Round>, mut w: Stagecraft, mut actors: Actors, mut props: Props, mut skip: Skip) {
    let r = &mut *r;
    let n = court.n();
    if r.form.is_empty() {
        r.form = (0..n).map(|i| if court.game.champion == Some(i) { 1.0 } else { (court.prowess(i) + gauss(0.0, 0.07)).clamp(0.2, 0.97) }).collect();
    }
    let pressed = skip.pressed();
    let bot = court.game.turn.is_none_or(|i| court.bot(i));
    r.hurry = bot && !matches!(r.step, Step::Finale | Step::Present | Step::Tally) && (r.hurry || pressed);
    // La CPU no se entretiene, y menos cuantos más juegan.
    let haste = if r.hurry { 2.6 } else if bot && !matches!(r.step, Step::Present | Step::Tally | Step::Finale) { [1.0, 1.15, 1.3, 1.5][(n / 2).min(3)] } else { 1.0 };
    let dt = court.dt() * haste;
    let moves = court.moves();
    r.t += dt;
    r.practice -= dt;
    match r.step {
        Step::Present => {
            if r.t - dt <= 0.0 {
                present(&mut kit, &mut court, r, &mut w);
            }
            // El primero espera a que se vaya el «¡ya!» de la salida.
            let when = if r.now == 0 { 0.9 } else { 0.05 };
            if r.t >= when && r.t - dt < when {
                let k = r.holes[r.now];
                fx::shout(&mut kit.commands, &format!("Hoyo {}: {}", k + 1, NAMES[k]), scene::CLOTH[k / 3], if n > 4 { 1.7 } else { 2.0 });
            }
            let long = if r.now == 0 { 3.6 } else if n > 4 { 2.4 } else { 3.0 };
            if r.t > long || pressed && r.t > 0.4 {
                next(&mut kit, &mut court, r, &mut w, &mut actors);
            }
        }
        Step::Walk => {
            let me = court.game.turn.unwrap_or(0);
            let goal = r.spot(me, n).translation;
            let there = actors.iter().find(|a| a.0.0 == me).is_none_or(|a| a.1.translation.distance(goal) < 0.06);
            if there && r.t > 0.2 || r.t > 3.2 {
                r.go(Step::Aim);
            }
        }
        Step::Aim => aim(&mut kit, &mut court, r, &mut w, &mut actors, &moves, dt),
        Step::Strike(wait) => {
            if r.t >= wait {
                launch(&mut kit, &mut court, r, &mut w);
            }
        }
        Step::Fly => fly(&mut kit, &mut court, r, &mut w, &mut actors),
        Step::Look(wait) => look(&mut kit, &mut court, r, &mut w, &mut actors, wait),
        Step::Tally => {
            if r.t > if n > 4 { 2.6 } else { 3.2 } || pressed && r.t > 0.5 {
                court.hud.drop("tarjeta de golf");
                court.hud.own_cards = false;
                if r.last_hole() {
                    finale(&mut kit, &mut court, r, &mut w, &mut actors);
                } else {
                    r.now += 1;
                    tee_up(&mut kit, r);
                    r.go(Step::Present);
                }
            }
        }
        Step::Finale => {
            if r.t > 3.0 {
                let over = r.over();
                let marks: Vec<Option<f32>> = over.iter().map(|o| Some(*o as f32)).collect();
                let (cards, word) = (r.cards.clone(), r.craft.stroke());
                court.finish(rank(&marks, true, |i| {
                    let under = if over[i] == 0 { "Al par".to_string() } else { signed(over[i]) };
                    if n < 5 { format!("{under}, {} {word}s", cards[i].strokes()) } else { under }
                }));
            }
        }
    }
    stroll(r, &court, &mut actors, dt);
    show(&mut kit, r, &court, &mut w, &mut props);
    board(&mut court, r);
}

/// Cambia de hoyo: bolas en la salida y orden según el anterior.
fn tee_up(kit: &mut Kit, r: &mut Round) {
    r.order = rules::honour(&r.cards, &r.order);
    r.field = r.craft.field(r.holes[r.now]);
    r.balls.fill(r.field.tee);
    r.last = None;
    r.plays.clear();
    r.trace = default();
    for e in r.set.grid.drain(..).chain(r.set.lamps.drain(..)) {
        kit.commands.entity(e).try_despawn();
    }
}

/// Vuelo de la bandera a la salida, con el nombre del hoyo.
fn present(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft) {
    let n = court.n();
    court.game.turn = None;
    court.hud.turn = None;
    r.plays = vec![Play { strokes: 0, left: r.field.length(), done: false }; n];
    let k = r.holes[r.now];
    // Brisa propia de cada hoyo, con algo de azar.
    let a = rand::random::<f32>() * std::f32::consts::TAU;
    let force = court.level().pick(2.0, 3.6, 5.2) * rand::random::<f32>();
    r.breeze = Vec3::new(a.cos(), 0.0, a.sin()) * force;
    r.wind = r.breeze;
    if (0..r.craft.tools().len()).any(|t| r.craft.putts(t)) {
        r.set.grid = scene::grid(kit, &r.field, &r.frame);
        for e in &r.set.grid {
            fx::loose(kit, *e);
        }
    }
    // Dos faroles tras el green y dos en la salida, por si se hace de noche.
    let d = (r.field.cup - r.field.tee).with_y(0.0).normalize_or(Vec3::NEG_Z);
    let s = Vec3::new(-d.z, 0.0, d.x);
    for p in [r.field.cup + d * 7.0 + s * 6.5, r.field.cup + d * 7.0 - s * 6.5, r.field.tee + d * 3.5 + s * 6.0, r.field.tee + d * 3.5 - s * 6.0] {
        let e = scene::lantern(kit, r.w(p.with_y(r.field.height(p.xz()))), 900_000.0);
        fx::loose(kit, e);
        r.set.lamps.push(e);
    }
    r.grid = false;
    let plan = Plan::new(&r.field);
    let image = kit.images.add(chart::picture(&r.field));
    *w.chart = Chart { plan: Some(plan), image, cup: r.field.cup, shown: false, ..default() };
    *w.tended = Tended { hole: k, out: false };
    r.tool = r.craft.choose(&r.field, r.field.tee);
    r.read(r.tool, court.level());
    let f = &r.field;
    let back = (f.tee - f.cup).with_y(0.0).normalize_or(Vec3::Z);
    let side = Vec3::new(-back.z, 0.0, back.x);
    let over = |p: Vec3, up: f32| p.with_y(p.y.max(f.height(p.xz())) + up);
    let mid = f.hole.fairway.at(f.hole.fairway.length() * 0.45).pos;
    let end = r.framing();
    let path = vec![
        (r.w(over(f.cup + back * 9.0 + side * 6.0, 3.4)), r.w(f.cup + Vec3::Y * 1.2), 0.72),
        (r.w(over(f.cup + back * 17.0 + side * 3.0, 7.0)), r.w(f.cup + Vec3::Y), 0.76),
        (r.w(over(mid, 15.0)), r.w(f.cup.lerp(mid, 0.3)), 0.85),
        end,
    ];
    w.rig.fly(path, if r.now == 0 { 3.4 } else if n > 4 { 2.3 } else { 2.9 });
    let c = &mut kit.commands;
    sfx(c, Sfx::Whoosh);
    if r.last_hole() && r.holes.len() > 1 {
        w.sky.want = later(w.lobby.daytime);
    }
    for i in 0..n {
        court.watch(i, format!("Hoyo {} de {}", r.now + 1, r.holes.len()), format!("Par {}. Mira la tele.", f.par));
    }
}

/// Da el turno a quien toca, o acaba el hoyo.
fn next(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Actors) {
    let n = court.n();
    let before = r.last;
    let Some(i) = rules::next(&r.order, &r.plays, r.last) else {
        tally(kit, court, r, w, actors);
        return;
    };
    r.last = Some(i);
    court.begin_turn(i);
    r.hurry &= court.bot(i);
    (r.plan, r.ready, r.power, r.warned, r.gripped) = (None, None, 0.0, false, -9.0);
    // El viento cambia un poco de un golpe a otro.
    r.wind = r.breeze * (0.85 + 0.3 * rand::random::<f32>());
    let ball = r.balls[i];
    r.read(r.craft.choose(&r.field, ball), court.level());
    equip(kit, r, i);
    let (eye, look, fov) = r.framing();
    // Si la siguiente bola está al lado, se va andando; si no, se corta.
    let goal = r.spot(i, n).translation;
    let near = r.step != Step::Present && before.is_some() && r.field.left(ball) < 14.0 && actors.iter().all(|(a, t, _)| t.translation.distance(goal) < if a.0 == i { 9.0 } else { 16.0 });
    if near {
        w.rig.speed = 2.6;
        w.rig.aim(eye, look, fov);
    } else {
        if r.step == Step::Present {
            w.rig.aim(eye, look, fov);
        } else {
            w.rig.cut_to(eye, look, fov);
        }
        for (a, mut t, mut anim) in actors.iter_mut() {
            *t = r.spot(a.0, n);
            if a.0 == i {
                // Llega andando los dos últimos pasos.
                let back = t.rotation * Vec3::new(-0.4, 0.0, -1.5);
                t.translation += back;
            }
            anim.relax();
        }
    }
    w.tended.out = r.craft.putts(r.tool);
    r.reception = None;
    r.go(Step::Walk);
}

/// Cada uno anda hasta su sitio y mira lo que toca.
fn stroll(r: &Round, court: &Court, actors: &mut Actors, dt: f32) {
    let n = court.n();
    if matches!(r.step, Step::Tally | Step::Finale) || r.last.is_none() && r.step != Step::Present {
        return;
    }
    let me = court.game.turn;
    let ball = r.w(if r.step == Step::Fly { r.trace.at(r.t) } else { r.balls_at() });
    for (a, mut t, mut anim) in actors.iter_mut() {
        if r.step == Step::Present {
            // Se colocan mientras la cámara mira a otro lado.
            if r.t < 0.3 {
                *t = r.spot(a.0, n);
                anim.relax();
                anim.play([Anim::Idle, Anim::Hips, Anim::ArmsCrossed, Anim::Wave][(a.0 + r.now) % 4]);
            }
            continue;
        }
        let mine = me == Some(a.0);
        if mine && matches!(r.step, Step::Fly | Step::Look(_)) {
            continue;
        }
        let goal = r.spot(a.0, n);
        let d = goal.translation - t.translation;
        let far = d.length();
        if far > 0.02 {
            let rush = if far > 5.0 { 2.0 } else { 1.0 };
            t.translation += d * (PACE * rush * dt / far).min(1.0);
        }
        let face = if far > 0.7 { Quat::from_rotation_y(d.x.atan2(d.z)) } else { goal.rotation };
        t.rotation = t.rotation.slerp(face, 1.0 - (-10.0 * dt).exp());
        anim.look = (!mine).then_some(Target::World(ball + Vec3::Y * 0.3));
        if mine {
            if matches!(r.step, Step::Walk | Step::Aim) {
                anim.play(r.craft.poses(r.tool).0);
            }
        } else if matches!(r.step, Step::Walk | Step::Aim) {
            anim.play([Anim::Idle, Anim::Watch, Anim::ArmsCrossed, Anim::Hips][(a.0 + r.now) % 4]);
        }
    }
}

/// Puntería, palo y fuerza de quien tira.
fn aim(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Actors, moves: &[(usize, Act)], dt: f32) {
    let Some(i) = court.game.turn else { return };
    if !court.ready() {
        r.t = 0.0;
        r.seen.2 = -1.0;
        return;
    }
    let mut live = 0.0;
    let mut fire: Option<(Shot, f32)> = None;
    if court.bot(i) {
        let shot = *r.plan.get_or_insert_with(|| r.craft.plan(&r.field, r.balls[i], r.wind, r.form[i], &mut |sd| gauss(0.0, sd)));
        if shot.tool != r.tool {
            r.read(shot.tool, court.level());
            equip(kit, r, i);
        }
        // Va llevando la línea a su sitio y levanta el palo.
        let want = r.base.perp_dot(shot.dir).atan2(r.base.dot(shot.dir));
        r.angle += (want - r.angle) * (1.0 - (-7.0 * dt).exp());
        r.power = shot.power * smooth(0.35, 0.95, r.t);
        if r.t > 1.0 {
            r.angle = want;
            fire = Some((shot, 0.24));
        }
    } else {
        let c = *court.control(i);
        let limit = if r.absent[i] { ABSENT } else { LIMIT };
        if c.source == Source::Keys && !c.grip {
            r.angle += c.lean.x * dt * if r.craft.putts(r.tool) { 0.22 } else { 0.34 };
        }
        live = r.craft.live(r.tool, &c);
        // Con el dedo no hay botón: vale con que esté arrastrando.
        let busy = c.grip || c.draw > 0.1 && c.source != Source::Sensors;
        if c.grip {
            r.gripped = r.t;
        }
        r.absent[i] &= !busy;
        r.power = c.draw;
        for act in moves.iter().filter(|m| m.0 == i).map(|m| m.1) {
            let tools = r.craft.tools().len();
            match act {
                Act::Key(k) if (k as usize) < tools => {
                    let angle = r.angle;
                    r.read(k as usize, court.level());
                    r.angle = angle;
                    equip(kit, r, i);
                    w.tended.out = r.craft.putts(r.tool);
                    sfx_with(&mut kit.commands, Sfx::Tick, 0.5, 1.2);
                    r.absent[i] = false;
                }
                Act::Key(k) => {
                    let step = if r.craft.putts(r.tool) { 0.02 } else { 0.045 };
                    r.angle += step * if k as usize == tools { -1.0 } else { 1.0 };
                    r.absent[i] = false;
                }
                Act::Swing(g) | Act::Throw(g) if fire.is_none() => {
                    // Con sensores, sin el botón pulsado es un golpe de práctica.
                    if c.source == Source::Sensors && r.t - r.gripped > 0.45 {
                        r.practice = 2.6;
                        r.absent[i] = false;
                        for (a, _, mut anim) in actors.iter_mut() {
                            if a.0 == i {
                                anim.strike(r.craft.poses(r.tool).1, 0.15);
                            }
                        }
                        sfx_with(&mut kit.commands, Sfx::Whoosh, 0.5, 1.1);
                        continue;
                    }
                    r.refresh(live);
                    let aid = court.level().pick(0.85, 0.5, 0.12);
                    let shot = r.craft.shoot(r.tool, r.dir(), g, c.source, r.need, aid);
                    fire = Some((shot, if c.source == Source::Sensors { 0.07 } else { r.craft.delay(r.tool) }));
                }
                _ => {}
            }
        }
        r.angle = r.angle.clamp(-0.9, 0.9);
        if fire.is_none() && (r.t > limit && !busy || r.t > limit + 6.0) {
            // Se acabó el tiempo: sale floja.
            let g = Swing { power: r.need * 0.82, side: 0.0, lift: 0.0, spin: 0.0, ago: 0.0 };
            fire = Some((r.craft.shoot(r.tool, r.dir(), g, Source::Keys, r.need, 0.0), 0.24));
            r.absent[i] = true;
        }
        if r.t > limit - (LIMIT - WARN) && !r.warned && !busy {
            r.warned = true;
            court.buzz(i, Haptic::Turn);
            sfx(&mut kit.commands, Sfx::Tick);
        }
        let Words { text, grip, hint } = r.craft.words(r.tool);
        let hint = if r.practice > 0.0 { "Era de práctica: mantén pulsado" } else if r.warned { "Se acaba el tiempo" } else { court.say(i, hint, "") };
        let keys = r.craft.tools().iter().enumerate().map(|(k, t)| PadKey::new(*t).on(k == r.tool)).chain(["Izquierda", "Derecha"].map(PadKey::new)).collect();
        court.pad(i, "¡Te toca!", text, true, Pad::new(r.craft.gesture()).grip(grip).keys(keys).hint(hint));
    }
    r.refresh(live);
    // La cámara gira con la línea.
    let (eye, look, fov) = r.framing();
    w.rig.speed = if r.t < 0.5 { 3.4 } else { 4.5 };
    w.rig.aim(eye, look, fov);
    let action = r.craft.poses(r.tool).1;
    for (a, _, mut anim) in actors.iter_mut() {
        if a.0 != i || r.practice > 1.4 {
            continue;
        }
        if let Some((_, wait)) = fire {
            let strike = anim.strike(action, wait / if court.bot(i) { 1.15 } else { 1.0 });
            if !r.craft.leaves_hand() {
                strike.meet(r.w(r.balls[i]) + Vec3::Y * BALL);
            }
        } else if r.power > 0.02 {
            anim.wind(action, r.power);
        } else {
            anim.unwind();
        }
    }
    if let Some((shot, wait)) = fire {
        r.power = shot.power;
        r.ready = Some((shot, r.balls[i]));
        r.go(Step::Strike(wait));
    }
}

/// El palo llega a la bola: sale.
fn launch(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft) {
    let (Some(i), Some((shot, from))) = (court.game.turn, r.ready.take()) else { return };
    r.trace = r.craft.run(&r.field, from, &shot, r.wind, true);
    r.next = 0;
    r.plays[i].strokes += 1;
    let at = r.w(from);
    let putt = r.craft.putts(r.tool);
    r.craft.sound(kit, shot.tool, shot.power);
    if !putt && !r.craft.leaves_hand() {
        let d = r.frame.way(Vec3::new(shot.dir.x, 0.0, shot.dir.y));
        let lie = r.field.lie(from.xz());
        if lie == Lie::Sand {
            sfx(&mut kit.commands, Sfx::Sand);
            fx::dust(kit, at, hex(0xf3dfae), 1.4);
        } else {
            fx::burst(kit, at + Vec3::Y * 0.05, hex(0x6fb845), 10, 0.05, 2.0);
        }
        fx::sparks(kit, at + Vec3::Y * BALL, d, hex(0xffffff), 0.25 + 0.4 * shot.power.min(1.0));
        w.rig.shake += 0.03 * shot.power;
    }
    if r.craft.leaves_hand() {
        gear::drop_all(&mut kit.commands, r.avatars[i]);
        r.held[i] = None;
    }
    court.buzz(i, Haptic::Hit);
    r.go(Step::Fly);
}

fn fly(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Actors) {
    let Some(i) = court.game.turn else { return };
    let (t, total) = (r.t, r.trace.time());
    let now = r.trace.at(t);
    while let Some(&(at, e)) = r.trace.events.get(r.next).filter(|e| e.0 <= t) {
        r.next += 1;
        happen(kit, r, w, r.trace.at(at), e);
    }
    w.gaze.0 = Some(r.w(now));
    if t > 0.45 && !r.craft.putts(r.tool) {
        for (a, _, mut anim) in actors.iter_mut() {
            if a.0 == i {
                anim.play(if r.craft.leaves_hand() { Anim::Watch } else { Anim::GolfWatch });
                anim.look = Some(Target::World(r.w(now)));
            }
        }
    }
    // Cámara: arranca detrás de quien tira, persigue la bola y la espera donde cae.
    let from = r.balls[i];
    let (end, way) = (r.trace.end, (r.trace.end - from).with_y(0.0));
    let d = way.normalize_or(Vec3::new(r.dir().x, 0.0, r.dir().y));
    let side = Vec3::new(-d.z, 0.0, d.x);
    if r.craft.putts(r.tool) {
        let (eye, look, fov) = r.framing();
        // Mira a la bola, y se acerca con ella al hoyo.
        let k = smooth(0.1, 1.0, t / total.max(0.4));
        w.rig.speed = 3.2;
        let near = r.field.cup - Vec3::new(r.dir().x, 0.0, r.dir().y) * 2.7 + side * 0.8 + Vec3::Y * 1.5;
        w.rig.aim(eye.lerp(r.w(near), k * 0.85), look.lerp(r.w(now), 0.35 + 0.5 * k), fov - 0.08 * k);
    } else if t > 0.32 {
        let air = r.trace.air.max(0.3);
        let long = way.length() > 38.0;
        let green = r.field.left(end) < 22.0;
        if long && green && r.reception.is_none() && t > air * 0.52 && (r.since + i).is_multiple_of(2) {
            // La espera junto al green, con la bandera a la vista.
            let spots = [(7.0, 6.0, 2.8), (7.0, -6.0, 2.8), (10.0, 4.0, 4.0), (10.0, -4.0, 4.0), (5.0, 9.0, 5.0)];
            let eye = |(a, b, up): (f32, f32, f32)| { let p = end + d * a + side * b; p.with_y(r.field.height(p.xz()) + up) };
            // Sin la bandera pegada al objetivo.
            let flag = |e: Vec3| { let (a, b, c) = (e.xz(), end.xz(), r.field.cup.xz()); let k = ((c - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 0.8); c.distance(a.lerp(b, k)) > 1.0 && c.distance(a) > 4.0 };
            if let Some(e) = spots.into_iter().map(eye).find(|e| flag(*e) && clear(&r.field, *e, end + Vec3::Y * 0.5)) {
                let shot = (r.w(e), r.w(now), 0.62);
                r.reception = Some(shot);
                w.rig.cut_to(shot.0, shot.1, shot.2);
            } else {
                r.reception = Some((Vec3::ZERO, Vec3::ZERO, 0.0));
            }
        }
        if let Some((eye, _, fov)) = r.reception.filter(|f| f.2 > 0.0) {
            w.rig.speed = 7.0;
            w.rig.aim(eye, r.w(now + Vec3::Y * 0.3), fov - 0.16 * smooth(air, total, t));
        } else {
            // Detrás de la bola; al caer, por encima y más cerca.
            let k = smooth(air * 0.75, air + 0.8, t);
            let lead = r.trace.at(t + 0.12);
            // Si acaba cerca del hoyo, se va poniendo detrás para que la bandera salga en el plano.
            let flag = (r.field.cup - lead).with_y(0.0);
            let near = k * smooth(45.0, 25.0, r.field.left(end));
            let d = if flag.length() > 2.0 { d.lerp(flag.normalize(), 0.85 * near).normalize_or(d) } else { d };
            let side = Vec3::new(-d.z, 0.0, d.x);
            let mut eye = lead - d * (8.0 - 2.4 * k) + side * 1.2 + Vec3::Y * (1.7 + 0.4 * k);
            eye.y = eye.y.max(r.field.height(eye.xz()) + 1.6);
            w.rig.speed = 2.2 + 2.6 * smooth(0.3, 1.1, t);
            w.rig.aim(r.w(eye), r.w(lead + d * (1.6 + 0.9 * near) + Vec3::Y * 0.1 * near), 0.80 - 0.08 * k);
        }
    }
    if t >= total {
        settle(kit, court, r, w, actors);
    }
}

/// Algo que le pasa a la bola por el camino.
fn happen(kit: &mut Kit, r: &Round, w: &mut Stagecraft, p: Vec3, e: Event) {
    let at = r.w(p);
    match e {
        Event::Bounce(lie, v) => {
            let k = (v / 12.0).clamp(0.05, 1.0);
            match lie {
                Lie::Sand => {
                    sfx_with(&mut kit.commands, Sfx::Sand, 0.5 + 0.5 * k, 1.0);
                    fx::dust(kit, at, hex(0xf3dfae), 1.0 + k);
                }
                Lie::Rough => {
                    sfx_with(&mut kit.commands, Sfx::Bounce, 0.35 * k, 0.55);
                    fx::burst(kit, at, hex(0x5fa03d), (4.0 + 8.0 * k) as usize, 0.06, 1.6);
                }
                _ => {
                    sfx_with(&mut kit.commands, Sfx::Bounce, 0.55 * k, 0.8);
                    if k > 0.4 {
                        fx::ring(kit, at + Vec3::Y * 0.03, Vec3::Y, Color::WHITE, 0.35 * k);
                        fx::burst(kit, at, hex(0x8ed061), 5, 0.045, 1.5);
                    }
                }
            }
        }
        Event::Leaves => {
            sfx_with(&mut kit.commands, Sfx::Sand, 0.6, 1.7);
            fx::burst(kit, at, hex(0x6bb04a), 16, 0.12, 2.2);
        }
        Event::Trunk => {
            sfx(&mut kit.commands, Sfx::Bonk);
            fx::burst(kit, at, hex(0xb98a5c), 9, 0.06, 2.2);
            w.rig.shake += 0.05;
        }
        Event::Pole => {
            r.craft.pole(kit, at);
            fx::sparks(kit, at, Vec3::Y, hex(0xffe9a0), 0.6);
            w.crowd.cheer(0.4);
        }
        Event::Lip => {
            sfx_with(&mut kit.commands, Sfx::Tick, 0.7, 0.8);
            sfx_with(&mut kit.commands, Sfx::Gasp, 0.7, 1.0);
        }
        Event::Splash => {
            sfx(&mut kit.commands, Sfx::Splash);
            fx::splash(kit, at + Vec3::Y * 0.2);
            fx::ring(kit, at + Vec3::Y * 0.3, Vec3::Y, hex(0xd8fbff), 1.4);
        }
        Event::Cup => r.craft.chime(kit),
        Event::Roll => {}
    }
}

/// La bola se ha parado: se apunta el golpe y se celebra o se lamenta.
fn settle(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Actors) {
    let Some(i) = court.game.turn else { return };
    let (n, par, cup) = (court.n(), r.par(), r.field.cup);
    let from = r.balls[i];
    let far = r.field.left(from);
    let mut v = Verdict { holed: r.trace.holed, ..default() };
    let end = r.trace.end;
    r.craft.thrown(court, i, from.xz().distance(end.xz()));
    let mut say: Option<(String, Color)> = None;
    if v.holed {
        r.balls[i] = cup;
        r.craft.sink(kit, r.w(cup));
    } else if r.trace.lie == Lie::Water || r.field.out(end) {
        v.lost = true;
        r.plays[i].strokes += 1;
        say = Some((if r.trace.lie == Lie::Water { "Al agua: +1".into() } else { "Fuera: +1".into() }, hex(0x2a8fd0)));
        r.balls[i] = r.field.drop(&r.trace.path);
    } else {
        r.balls[i] = r.field.nudge(r.field.ground(end));
    }
    let left = r.field.left(r.balls[i]);
    if !v.holed && !v.lost && left < r.craft.gimme(gimme(n)) && r.plays[i].strokes < cap(par) {
        // Tan cerca que se da por metida.
        v.gift = true;
        r.plays[i].strokes += 1;
    }
    if !v.holed && r.plays[i].strokes >= cap(par) && !v.gift {
        v.gave_up = true;
        r.plays[i].strokes = cap(par);
    }
    r.plays[i].left = left;
    let done = v.holed || v.gift || v.gave_up;
    let strokes = r.plays[i].strokes;
    let at = r.w(if v.holed { cup } else { end });
    let c = &mut kit.commands;
    let mut wait = if court.bot(i) { 0.55 } else { 0.9 };
    if done {
        r.plays[i].done = true;
        r.cards[i].holes.push(strokes);
        court.stat(i, "holes", 1.0);
        court.best(i, "birdies_row", r.cards[i].streak(&r.pars) as f32);
        let over = strokes as i32 - par as i32;
        if strokes == 1 {
            court.stat(i, "ace", 1.0);
        }
        r.craft.stats(court, i, far, v.holed);
        let name = rules::called(strokes, par);
        if v.holed {
            let good = over < 0;
            if good {
                fx::shout(c, name, if strokes == 1 { hex(0xffb800) } else { hex(0x1fb573) }, 1.5);
                sfx(c, if strokes == 1 { Sfx::Fanfare } else { Sfx::Good });
                sfx_with(c, Sfx::Cheer, if strokes == 1 { 1.0 } else { 0.7 }, 1.0);
                w.crowd.cheer(if strokes == 1 { 1.0 } else { 0.7 });
                wait = 1.5;
            } else {
                say = Some((name.into(), if over == 0 { hex(0x17a3a8) } else { hex(0x7b6fd6) }));
                sfx_with(c, Sfx::Clap, if far > 3.0 { 0.8 } else { 0.4 }, 1.0);
                w.crowd.cheer(0.3);
                wait = if court.bot(i) { 0.8 } else { 1.1 };
            }
            court.buzz(i, Haptic::Good);
        } else if v.gift {
            say = Some((format!("Dada. {name}"), hex(0x17a3a8)));
        } else {
            say = Some((if r.craft.leaves_hand() { "Recoge el disco" } else { "Recoge la bola" }.into(), hex(0x8a93a8)));
            court.buzz(i, Haptic::Bad);
        }
    } else if v.lost {
        sfx_with(c, Sfx::Aww, 0.7, 1.0);
        w.crowd.sigh();
        court.buzz(i, Haptic::Bad);
        wait = 1.2;
    } else if r.trace.nearest(cup) < 0.35 && far > 1.0 {
        // Por un pelo.
        sfx_with(c, Sfx::Aww, 0.6, 1.0);
        w.crowd.sigh();
        say = Some(("¡Por poco!".into(), hex(0xff8a3c)));
    } else {
        let text = if left < 10.0 { format!("A {} m", crate::play::decimal(left, 1)) } else { format!("A {left:.0} m") };
        let good = left < (0.10 * far).max(1.6) && far > 15.0;
        if good {
            sfx_with(c, Sfx::Clap, 0.6, 1.0);
            w.crowd.cheer(0.35);
        }
        say = Some((text, if good { hex(0x1fb573) } else { hex(0x4a6a8a) }));
    }
    if let Some((text, color)) = say {
        fx::pop_text(kit, at + Vec3::Y * if r.craft.putts(r.tool) { 0.55 } else { 1.1 }, &text, if text.chars().count() > 12 { 40.0 } else { 50.0 }, color, wait + 0.4);
    }
    if v.holed && strokes == 1 {
        fx::hooray(kit, at + Vec3::Y * 1.5);
        fx::firework(kit, at + Vec3::new(3.0, 12.0, -4.0), hex(0xffd23f), 1.0);
        fx::firework(kit, at + Vec3::new(-4.0, 14.0, 2.0), hex(0xff6a5a), 1.0);
    } else if v.holed {
        fx::petals(kit, at + Vec3::Y * 0.3, if strokes < par { 26 } else { 8 });
    }
    for (a, _, mut anim) in actors.iter_mut() {
        let mine = a.0 == i;
        anim.unwind();
        let pose = match (mine, v) {
            (true, Verdict { holed: true, .. }) if strokes <= par => joy(i + r.now),
            (true, Verdict { holed: true, .. }) => Anim::FistPump,
            (true, Verdict { lost: true, .. } | Verdict { gave_up: true, .. }) => woe(i + r.now),
            (true, Verdict { gift: true, .. }) => Anim::Clap,
            (true, _) => continue,
            (false, Verdict { holed: true, .. }) => [Anim::Clap, Anim::Cheer, Anim::Clap][(a.0 + r.now) % 3],
            (false, _) => continue,
        };
        anim.play(pose);
    }
    r.since += 1;
    r.replayed = !(v.holed && (strokes < par && far > 4.0 || strokes == 1 || far > 9.0)) || r.hurry;
    r.verdict = v;
    r.go(Step::Look(wait));
}

fn look(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Actors, wait: f32) {
    let v = r.verdict;
    if !r.replayed && r.t > 0.7 {
        // Las que entran de lejos se ven otra vez, desde el otro lado del hoyo.
        r.replayed = true;
        if r.since > 3 || r.plays[r.last.unwrap_or(0)].strokes == 1 {
            r.since = 0;
            let cup = r.field.cup;
            let secs = r.trace.time().clamp(1.6, 3.4) + 0.7;
            let from = r.trace.at((r.trace.time() - 2.0).max(0.0));
            let d = (cup - from).with_y(0.0).normalize_or(Vec3::X);
            let p = cup + turn(d.xz(), 0.9).extend(0.0).xzy() * 3.6;
            let eye = p.with_y(r.field.height(p.xz()) + 1.15);
            w.replay.start(secs.min(3.6), 0.6, (r.w(eye), r.w(cup + Vec3::Y * 0.35), 0.72), &mut w.rig);
            return;
        }
    }
    if r.t > wait {
        next(kit, court, r, w, actors);
    } else if v.holed && r.t < 0.05 {
        // La cámara busca a quien la ha metido.
        if let Some((_, t, _)) = actors.iter().find(|a| court.game.turn == Some(a.0.0)) {
            let (me, cup) = (t.translation, r.w(r.field.cup));
            if me.distance(cup) < 12.0 {
                let d = (cup - me).with_y(0.0).normalize_or(Vec3::Z);
                let eye = cup + d * 1.6 + Vec3::new(-d.z, 0.0, d.x) * 1.5 + Vec3::Y * 1.3;
                w.rig.speed = 2.4;
                w.rig.aim(eye, me + Vec3::Y * 1.0, 0.72);
            }
        }
    }
}

/// Se acaba el hoyo: todos junto a la bandera y la tarjeta a la vista.
fn tally(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Actors) {
    let n = court.n();
    court.game.turn = None;
    court.hud.turn = None;
    r.last = None;
    w.tended.out = false;
    let rows = (0..n).map(|i| (i, (0..r.pars.len()).map(|k| r.cards[i].holes.get(k).copied()).collect())).collect();
    court.hud.drop("hoyo");
    court.hud.pin("tarjeta de golf", 0, None, Corner::Top, Piece::Golf { pars: r.pars.clone(), rows, hole: r.now });
    court.hud.own_cards = true;
    let (eye, look, fov) = group(r, n, actors, true);
    w.rig.cut_to(eye, look, fov);
    w.rig.drift(0.05, 0.03);
    let best = (0..n).filter_map(|i| r.cards[i].holes.last()).min().copied().unwrap_or(0);
    for (a, _, mut anim) in actors.iter_mut() {
        let mine = r.cards[a.0].holes.last().copied().unwrap_or(0);
        anim.relax();
        anim.look = None;
        anim.play(if n > 1 && mine == best || mine < r.par() { joy(a.0 + r.now) } else if mine > r.par() + 1 { woe(a.0) } else { Anim::Clap });
    }
    sfx_with(&mut kit.commands, Sfx::Slide, 0.7, 1.0);
    r.go(Step::Tally);
}

/// Los coloca en fila junto a la bandera, mirando a la cámara, y devuelve el encuadre.
fn group(r: &Round, n: usize, actors: &mut Actors, table: bool) -> Framing {
    let f = &r.field;
    // El fondo más bonito: hacia donde el terreno baja.
    let c = f.cup;
    let view = (0..8).map(|k| Vec2::from_angle(k as f32 * 0.785)).max_by(|a, b| {
        let open = |d: &Vec2| { let far = c.xz() + *d * 60.0; -f.height(far) - if clear(f, c + Vec3::Y * 1.6 - Vec3::new(d.x, -0.06, d.y) * (4.8 + 0.7 * n as f32), c + Vec3::Y) { 0.0 } else { 50.0 } };
        open(a).total_cmp(&open(b))
    }).unwrap_or(Vec2::X);
    let (d, side) = (Vec3::new(view.x, 0.0, view.y), Vec3::new(-view.y, 0.0, view.x));
    for (a, mut t, _) in actors.iter_mut() {
        let x = (a.0 as f32 - (n as f32 - 1.0) / 2.0) * 0.95;
        let p = c + side * x - d * (0.8 + 0.35 * (a.0 % 2) as f32);
        let to = -d;
        *t = r.frame.place(Transform::from_translation(f.ground(p)).with_rotation(Quat::from_rotation_y(to.x.atan2(to.z))));
    }
    if table {
        // Enteros por debajo de la tarjeta, que mide 86 y 44 por jugador; los nombres, también.
        let scale = (690.0 - (175.0 + 44.0 * n as f32)) / 2.1;
        let far = (360.0 / 0.33f32.tan() / scale).max(4.4);
        let scale = 360.0 / 0.33f32.tan() / far;
        let mid = c - d * 1.0;
        let eye = mid - d * far + Vec3::Y * 1.6;
        let eye = eye.with_y(eye.y.max(f.height(eye.xz()) + 0.9));
        return (r.w(eye), r.w(mid + Vec3::Y * 330.0 / scale), 0.66);
    }
    // Enteros entre el rótulo y las tarjetas.
    let far = 8.2 + 0.26 * n as f32;
    let mid = c - d * 1.0;
    let eye = mid - d * far + Vec3::Y * 1.6;
    let eye = eye.with_y(eye.y.max(f.height(eye.xz()) + 1.0));
    (r.w(eye), r.w(mid + Vec3::Y * 0.226 * far), 0.66)
}

/// Nombres a la vista: el de quien juega, y los de todos con la tarjeta y al final.
pub fn names(r: Option<Res<Round>>, mut labels: Query<&mut WorldLabel>) {
    if let Some(r) = r {
        scene::name_only(&mut labels, &r.avatars, r.last.filter(|_| !matches!(r.step, Step::Present | Step::Tally | Step::Finale)));
    }
}

fn finale(kit: &mut Kit, court: &mut Court, r: &mut Round, w: &mut Stagecraft, actors: &mut Actors) {
    let n = court.n();
    let over = r.over();
    let places = rules::places(&over);
    let first = places.iter().position(|p| *p == 1).unwrap_or(0);
    let tie = places.iter().filter(|p| **p == 1).count() > 1;
    let text = if n == 1 { if over[0] == 0 { "¡Al par!".into() } else { format!("{} al par", signed(over[0])) } } else if tie { "¡Empate!".into() } else { format!("¡Gana {}!", court.session.name(first)) };
    let c = &mut kit.commands;
    fx::shout(c, &text, PLAYER_COLORS[first], 2.8);
    sfx(c, Sfx::Fanfare);
    sfx(c, Sfx::Cheer);
    w.crowd.cheer(1.0);
    let (eye, look, fov) = group(r, n, actors, false);
    let mut won = vec![];
    for (a, t, mut anim) in actors.iter_mut() {
        anim.relax();
        anim.play(if places[a.0] == 1 { joy(a.0) } else if places[a.0] == n { woe(a.0) } else { Anim::Clap });
        if places[a.0] == 1 {
            won.push(t.translation + Vec3::Y * 2.4);
        }
    }
    won.into_iter().for_each(|p| fx::hooray(kit, p));
    w.rig.fly(vec![(eye.lerp(look, -0.15) + Vec3::Y * 1.6, look, fov + 0.1), (eye, look, fov)], 2.8);
    r.go(Step::Finale);
}

/// Coloca lo que se mueve: bolas, monedas, línea de tiro, aro, rejilla y plano.
fn show(kit: &mut Kit, r: &mut Round, court: &Court, w: &mut Stagecraft, props: &mut Props) {
    let me = court.game.turn;
    let putt = r.craft.putts(r.tool);
    let turn_on = matches!(r.step, Step::Walk | Step::Aim | Step::Strike(_));
    r.eye = w.rig.eye;
    let green = putt && matches!(r.step, Step::Walk | Step::Aim | Step::Strike(_) | Step::Fly);
    if green != r.grid {
        r.grid = green;
        w.reading.0 = green;
        for e in &r.set.grid {
            kit.commands.entity(*e).try_insert(if green { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
    let mut set = |e: Entity, t: Transform| {
        if let Ok(mut q) = props.get_mut(e) {
            *q = t;
        }
    };
    for i in 0..court.n() {
        let mine = me == Some(i);
        let flying = mine && r.step == Step::Fly;
        let gone = r.plays.get(i).is_some_and(|p| p.done) && !(mine && matches!(r.step, Step::Look(_)) && !r.verdict.holed);
        // En la salida solo se ve la de quien tira.
        let waits = r.plays.get(i).is_none_or(|p| p.strokes == 0) && !mine;
        let ball = if flying { r.trace.at(r.t) } else { r.balls[i] };
        let coin = !mine && putt && !gone && !waits && r.field.putting(ball);
        let shown = !gone && !waits && !coin && !matches!(r.step, Step::Present | Step::Tally | Step::Finale);
        let held = mine && matches!(r.step, Step::Walk | Step::Aim | Step::Strike(_));
        set(r.set.balls[i], if shown { r.craft.pose(r, ball, flying, held) } else { hidden() });
        set(r.set.coins[i], if coin { Transform::from_translation(r.w(ball) + Vec3::Y * 0.012) } else { hidden() });
        w.chart.balls[i] = (!gone && !waits).then_some(ball);
    }
    // Resplandor de la que se está siguiendo.
    let follow = matches!(r.step, Step::Fly | Step::Look(_)) && !(r.verdict.holed && r.step != Step::Fly) && !r.craft.leaves_hand();
    set(r.halo, if follow {
        let p = if r.step == Step::Fly { r.trace.at(r.t) } else { r.balls_at() };
        let big = BALL * grown(r, p);
        Transform::from_translation(r.w(p) + Vec3::Y * big).with_scale(Vec3::splat(big * (1.75 + 0.12 * (court.t() * 7.0).sin())))
    } else {
        hidden()
    });
    // Línea de tiro, de persona: cuanto más difícil, menos se enseña.
    let human = me.is_some_and(|i| !court.bot(i));
    let line = turn_on && human && r.step == Step::Aim && !r.preview.path.is_empty();
    let reach = court.level().pick(1.0, 0.55, 0.28);
    let total = r.preview.time();
    let span = if putt { total } else { r.preview.air.max(0.5) } * reach;
    let march = (court.t() * 0.9).fract();
    for (k, e) in r.set.dots.iter().enumerate() {
        let s = (k as f32 + march) / DOTS as f32;
        let t = if line {
            let p = r.preview.at(s * span + 0.03);
            let size = if putt { 0.034 } else { 0.09 + 0.24 * s } * smooth(0.0, 0.08, s) * smooth(1.0, 0.9, s);
            Transform::from_translation(r.w(p) + Vec3::Y * BALL).with_scale(Vec3::splat(size.max(1e-3)))
        } else {
            hidden()
        };
        set(*e, t);
    }
    // Una flecha sobre la bandera, que se ve igual de grande desde lejos.
    let far = r.field.left(r.balls[r.last.unwrap_or(0)]);
    let pin = r.w(r.field.cup) + Vec3::Y * scene::MAST;
    let size = w.rig.eye.distance(pin) * 0.022;
    set(r.set.pin, if turn_on && !putt && far > 22.0 {
        Transform::from_translation(pin + Vec3::Y * size * (0.5 + 0.35 * (court.t() * 3.0).sin())).with_rotation(Quat::from_rotation_y(court.t())).with_scale(Vec3::splat(size))
    } else {
        hidden()
    });
    set(r.set.beam, scene::follow(&w.rig));
    // El aro marca hasta dónde llega con la fuerza justa.
    let ring = line && !putt && court.level() != Difficulty::Hard;
    let end = r.preview.end;
    set(r.set.ring, if ring {
        let n = r.frame.way(r.field.normal(end.xz()));
        Transform::from_translation(r.w(r.field.ground(end)) + Vec3::Y * 0.06).with_rotation(Quat::from_rotation_arc(Vec3::Y, n)).with_scale(Vec3::splat(1.9 + 0.15 * (court.t() * 5.0).sin()))
    } else {
        hidden()
    });
    w.chart.turn = me;
    w.chart.line = (line && !putt).then_some((r.balls_at(), end));
    w.chart.shown = !matches!(r.step, Step::Present | Step::Tally | Step::Finale);
}

/// Marcador: hoyo, par, golpe, viento, palo, suelo y fuerza.
fn board(court: &mut Court, r: &Round) {
    for i in 0..court.n() {
        court.hud.scores[i] = signed(r.cards[i].over(&r.pars));
        court.hud.notes[i] = match r.plays.get(i) {
            Some(p) if p.done => "Ya está".into(),
            Some(p) if p.strokes > 0 => format!("{} {}{}", p.strokes, r.craft.stroke(), if p.strokes == 1 { "" } else { "s" }),
            _ => String::new(),
        };
    }
    let on = matches!(r.step, Step::Walk | Step::Aim | Step::Strike(_) | Step::Fly | Step::Look(_));
    let Some(i) = court.game.turn.filter(|_| on) else {
        ["hoyo", "viento", "fuerza", "palo", "suelo"].into_iter().for_each(|k| court.hud.drop(k));
        court.hud.hint.clear();
        return;
    };
    let (bot, putt) = (court.bot(i), r.craft.putts(r.tool));
    let ball = if r.step == Step::Fly { r.trace.at(r.t) } else { r.balls[i] };
    let strokes = r.plays[i].strokes;
    let stroke = if matches!(r.step, Step::Fly | Step::Look(_)) { strokes } else { strokes + 1 };
    let meters = r.field.left(ball);
    // De metro en metro mientras vuela: así no se redibuja sin parar.
    let meters = if meters > 10.0 { meters.round() } else { (meters * 10.0).round() / 10.0 };
    court.hud.pin("hoyo", 0, None, Corner::TopLeft, Piece::Hole { hole: r.holes[r.now] + 1, par: r.par(), stroke: stroke.max(1), meters, word: if r.craft.leaves_hand() { "Tiro" } else { "Golpe" } });
    let d = r.dir();
    let (ahead, right) = (r.wind.xz().dot(d), -r.wind.xz().perp_dot(d));
    let speed = (r.wind.length() * 10.0).round() / 10.0;
    if putt {
        court.hud.drop("viento");
    } else {
        court.hud.put("viento", 0, Rect::new(930.0, 12.0, 1098.0, 84.0), Piece::Wind { angle: (right.atan2(ahead) * 12.0).round() / 12.0, speed });
    }
    court.hud.pin("palo", 0, None, Corner::TopLeft, Piece::Fact(r.craft.label().into(), r.craft.tools()[r.tool].into()));
    let lie = r.field.lie(r.balls[i].xz());
    if matches!(r.step, Step::Aim | Step::Walk) && !matches!(lie, Lie::Tee | Lie::Green) {
        court.hud.pin("suelo", 0, None, Corner::TopLeft, Piece::Fact("Suelo".into(), lie.name().into()));
    } else {
        court.hud.drop("suelo");
    }
    let gauge = matches!(r.step, Step::Aim | Step::Strike(_)) || r.step == Step::Fly && r.t < 0.7;
    if gauge {
        let wide = court.level().pick(0.085, 0.055, 0.035);
        let need = r.need.clamp(0.05, 1.0);
        let good = (r.power - r.need).abs() < wide;
        let color = if r.power > 1.0 { hex(0xe5484d) } else if good { hex(0x2fbf62) } else { hex(0xff9d2e) };
        let sweet = Some(((need - wide).max(0.0), (need + wide).min(1.0)));
        court.hud.put("fuerza", 0, Rect::new(1172.0, 336.0, 1264.0, 616.0), Piece::Power(Gauge { label: "Fuerza".into(), value: (r.power * 60.0).round() / 60.0, color, sweet }));
    } else {
        court.hud.drop("fuerza");
    }
    // En el último hoyo, lo que hace falta para ganar.
    let rest = (0..court.n()).filter(|k| *k != i);
    let decided = r.last_hole() && court.n() > 1 && rest.clone().all(|k| r.plays[k].done);
    let over = r.over();
    let win = rest.map(|k| over[k]).min().unwrap_or(0) - over[i] + r.par() as i32 - 1 - strokes as i32;
    let hint = match r.step {
        Step::Aim if !bot && r.practice > 0.0 => "Golpe de práctica: mantén pulsado el botón para dar a la bola".into(),
        Step::Aim if !bot && r.warned => "¡Se acaba el tiempo!".into(),
        Step::Aim if decided && win == 1 => "¡Si la mete, gana!".into(),
        Step::Aim if decided && win == 0 => "Si la mete, empata".into(),
        Step::Aim if decided && win > 1 => format!("Le valen {win} {}s para ganar", r.craft.stroke()),
        Step::Aim if !bot && r.power < 0.05 && r.now == 0 && strokes == 0 => r.craft.advice().into(),
        Step::Aim | Step::Fly if bot && !court.people().is_empty() && !r.hurry && r.now == 0 => "Pulsa una tecla para ir más deprisa".into(),
        _ => String::new(),
    };
    court.hud.hint = hint;
}

/// Lo que se agranda la bola para que desde el sofá se vea siempre de un tamaño decente: su radio
/// nunca baja de unos siete puntos de los 720 de alto.
pub fn grown(r: &Round, p: Vec3) -> f32 {
    (r.eye.distance(r.w(p)) * 0.0085 / BALL).clamp(1.0, 5.0)
}

/// Bola en la isla, dibujada sobre el suelo y girando al volar.
pub fn ball(r: &Round, p: Vec3, flying: bool) -> Transform {
    let spin = if flying { Quat::from_axis_angle(r.frame.way(Vec3::new(-r.dir().y, 0.0, r.dir().x)), -r.t * 14.0) } else { Quat::IDENTITY };
    let big = grown(r, p);
    Transform::from_translation(r.w(p) + Vec3::Y * BALL * big).with_rotation(spin).with_scale(Vec3::splat(BIG * big))
}
