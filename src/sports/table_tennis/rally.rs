//! El partido entero, sin pantalla: saques, carreras, golpes, botes y puntos. `Rally::advance` mueve
//! el tiempo a paso fijo y deja en `events` lo que ha pasado, para que la escena lo cuente.

use bevy::prelude::*;

use super::physics::*;
use super::rules::*;
use super::strokes::*;
use crate::motion::{Source, Swing};
use crate::sports::tennis::ai::{Luck, mix};

/// Por qué se acaba un punto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Ace,
    Net,
    Out,
    /// El otro no la ha tocado.
    Winner,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// Los dos en su sitio: se canta el marcador y se puede sacar.
    Set,
    /// La bola sube de la mano: se golpeará dentro de `SERVE` segundos.
    Toss(usize),
    /// El brazo arranca: el impacto será dentro de `wait` segundos en `at`.
    Strike { who: usize, stroke: Stroke, wait: f32, at: Vec3 },
    /// Impacto. `u` es el momento de una persona (0, perfecto).
    Hit { who: usize, shot: Shot, u: Option<f32> },
    /// Golpe al aire: pronto (−), tarde (+) o sin bola.
    Air { who: usize, late: Option<f32> },
    Bounce { at: Vec3, hard: f32, table: bool },
    Net(Vec3),
    Cord(Vec3),
    /// Punto para `to`. `by`: quien lo gana o quien falla.
    Point { to: usize, how: How, by: usize },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Vuelven a su sitio.
    Walk,
    /// Quien saca tiene la bola en la mano, desde este momento.
    Ready(f32),
    /// La lanzó en este momento.
    Toss(f32),
    Live,
    /// Punto acabado, hasta este momento.
    Dead(f32),
    Over,
}

/// Un golpe por venir.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub stroke: Stroke,
    /// Segundos desde que salió la bola hasta el golpe.
    pub t: f32,
    pub at: Vec3,
    pub stand: Vec2,
}

/// El mejor golpe contra una bola que ya vuela, para quien está en `feet`. `None` si no hay quien
/// le dé: a la red o fuera.
pub fn plan(track: &Track, feet: Vec2, end: f32, bounce: usize) -> Option<Plan> {
    let (when, p) = *track.bounces.get(bounce)?;
    if track.netted && track.bounces.len() <= bounce || p.z * end < 0.0 {
        return None;
    }
    let mut best: Option<(f32, Plan)> = None;
    let mut t = when + 0.08;
    while t < track.seconds() - 0.03 && t < when + 0.75 {
        let at = track.at(t);
        let deep = at.z * end;
        if (0.84..1.36).contains(&at.y) {
            for stroke in Stroke::RALLY {
                let stand = stroke.stand(at, end);
                // Ni encima de la mesa ni en la valla; mejor en lo alto del bote y sin correr.
                let cost = (t - when - 0.25).abs() * 1.4 + (at.y - 1.05).abs() * 0.8 + (1.55 - deep).max(0.0) * 1.2 + (deep - 2.2).max(0.0) + stand.distance(feet) * 0.55;
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, Plan { stroke, t, at, stand }));
                }
            }
        }
        t += 0.02;
    }
    best.map(|b| b.1)
}

#[derive(Clone, Debug)]
pub struct Body {
    pub at: Vec2,
    pub v: Vec2,
    pub goal: Vec2,
    pub run: f32,
    pub skill: f32,
    pub human: bool,
    pub frozen: f32,
    rest: f32,
    /// Se dejó pasar un saque: a la siguiente se le espera menos.
    asleep: bool,
    /// Lo que suele retrasarse: la tele y las manos de cada casa tienen su tiempo.
    habit: f32,
}

/// Piernas de una persona, en m/s: el juego la lleva a la bola.
const HUMAN: f32 = 5.0;
const LEGS: f32 = 30.0;

impl Body {
    pub fn new(at: Vec2, skill: f32, human: bool) -> Self {
        let mut b = Self { at, v: Vec2::ZERO, goal: at, run: 0.0, skill, human, frozen: 0.0, rest: 0.0, asleep: false, habit: 0.0 };
        b.switch(human);
        b
    }

    /// Pasa a llevarlo una persona o la CPU.
    pub fn switch(&mut self, human: bool) {
        (self.human, self.run) = (human, if human { HUMAN } else { mix(1.20, 2.7, self.skill.powf(0.8)) });
    }

    pub fn walk(&mut self, clock: f32, dt: f32) {
        let d = if clock < self.frozen { Vec2::ZERO } else { self.goal - self.at };
        let far = d.length();
        let top = self.run.min((2.0 * LEGS * 0.7 * far).sqrt());
        let want = if far < 0.01 { Vec2::ZERO } else { d / far * top };
        self.v += (want - self.v).clamp_length_max(LEGS * 1.4 * dt);
        self.at += self.v * dt;
    }

    /// El instante bueno de esta persona para un impacto en `when`.
    pub fn ideal(&self, when: f32) -> f32 {
        when - LEAD + self.habit
    }

    pub fn learn(&mut self, late: f32) {
        self.habit = (self.habit + late * 0.10).clamp(-0.05, 0.08);
    }

    pub fn resting(&self, clock: f32) -> bool {
        clock < self.rest
    }

    pub fn miss(&mut self, clock: f32, t: &Touchiness) {
        self.rest = clock + t.rest;
    }
}

/// El golpe que se espera.
#[derive(Clone, Copy, Debug)]
pub struct Due {
    pub who: usize,
    pub plan: Plan,
    pub when: f32,
    armed: Option<(Shot, Option<f32>)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub hits: u32,
    pub spins: u32,
    pub aces: u32,
    pub winners: u32,
    pub errors: u32,
    pub perfect: u32,
}

pub struct Rally {
    pub clock: f32,
    left: f32,
    pub ball: Ball,
    pub track: Track,
    launched: f32,
    pub stage: Stage,
    pub score: Score,
    pub bodies: [Body; 2],
    pub due: Option<Due>,
    pub strokes: u32,
    pub last: usize,
    /// Último golpe, que dice el efecto que lleva la bola.
    pub shot: Shot,
    bounces: u32,
    /// Lo que se le perdona a cada uno.
    touch: [Touchiness; 2],
    pub luck: Luck,
    pub tally: [Tally; 2],
    pub longest: u32,
    pub events: Vec<News>,
}

/// Del gesto de sacar al impacto; la bola se suelta de la mano a los `RELEASE`.
pub const SERVE: f32 = 0.62;
pub const RELEASE: f32 = 0.34;
/// Mano izquierda al soltar la bola: a su derecha, arriba y hacia la red.
const HAND: Vec3 = Vec3::new(-0.10, 1.14, 0.44);
pub const LIMIT: f32 = 20.0;
/// Lo bien que juega la CPU en cada nivel, y el campeón.
pub const SKILLS: [f32; 3] = [0.35, 0.62, 0.80];
pub const CHAMPION: f32 = 0.88;
pub const WARN: f32 = 8.0;
/// Con cuánta antelación arranca el brazo de una CPU.
const WINDUP: f32 = 0.26;
/// A lo que se queda la bola que se escapa.
pub const WALL: Vec2 = Vec2::new(3.6, 5.2);
/// Distancia de la red a la que se espera.
pub const HOME: f32 = 2.12;

/// El fondo de cada uno.
pub fn end(i: usize) -> f32 {
    if i == 0 { 1.0 } else { -1.0 }
}

impl Rally {
    /// `level` va de 0 (fácil) a 1 (difícil): lo que se perdona a la gente.
    pub fn new(to: u8, first: usize, human: [bool; 2], skill: [f32; 2], level: f32, seed: u64) -> Self {
        let bodies = std::array::from_fn(|i| Body::new(Vec2::new(0.9 * end(i), end(i) * 3.0), skill[i], human[i]));
        let mut r = Self {
            clock: 0.0, left: 0.0, ball: Ball::default(), track: Track::default(), launched: 0.0, stage: Stage::Walk, score: Score::new(to, first), bodies, due: None, strokes: 0, last: first, shot: default(), bounces: 0,
            touch: [Touchiness::level(level); 2], luck: Luck::new(seed), tally: default(), longest: 0, events: vec![],
        };
        r.line_up();
        r
    }

    /// Alguien coge o suelta su mando a mitad de partido.
    pub fn seat(&mut self, i: usize, human: bool) {
        if self.bodies[i].human != human {
            self.bodies[i].switch(human);
        }
    }

    /// Mide a una persona con otro nivel que el de la partida.
    pub fn help(&mut self, i: usize, level: f32) {
        self.touch[i] = Touchiness::level(level);
    }

    pub fn server(&self) -> usize {
        self.score.server()
    }

    /// Segundos que faltan para el golpe ideal de este jugador, y los que se le permiten antes.
    pub fn countdown(&self, i: usize) -> Option<(f32, f32)> {
        let d = self.due.filter(|d| self.stage == Stage::Live && d.who == i && d.armed.is_none())?;
        Some((self.bodies[i].ideal(d.when) - self.clock, self.touch[i].early))
    }

    /// Golpe pendiente y lo que falta: para armar el brazo.
    pub fn waiting_for(&self, i: usize) -> Option<(Stroke, f32)> {
        self.due.filter(|d| d.who == i && d.armed.is_none()).map(|d| (d.plan.stroke, d.when - self.clock))
    }

    /// Efecto de la bola que va hacia `i`, si le toca a él.
    pub fn coming(&self) -> Incoming {
        Incoming { top: self.shot.top, drift: self.shot.side * end(self.last) }
    }

    pub fn limit(&self) -> f32 {
        if self.bodies[self.server()].asleep { 6.0 } else { LIMIT }
    }

    fn line_up(&mut self) {
        let server = self.server();
        for (i, b) in self.bodies.iter_mut().enumerate() {
            b.goal = Vec2::new(if i == server { -0.25 } else { 0.0 }, HOME) * end(i);
            b.frozen = 0.0;
        }
        (self.due, self.strokes, self.bounces) = (None, 0, 0);
    }

    /// Bola en la mano o en el aire al sacar.
    fn held(&self, t: f32) -> Vec3 {
        let who = self.server();
        let (feet, e) = (self.bodies[who].at, end(who));
        let hand = Vec3::new(feet.x + HAND.x * e, HAND.y, feet.y - HAND.z * e);
        if t < RELEASE {
            return hand - Vec3::Y * 0.20 * (1.0 - (t / RELEASE).clamp(0.0, 1.0)).powi(2);
        }
        let (to, span) = (Stroke::Serve.contact(feet, e), SERVE - RELEASE);
        let k = t - RELEASE;
        let up = (to.y - hand.y) / span + 4.905 * span;
        Vec3::new(mix(hand.x, to.x, k / span), hand.y + up * k - 4.905 * k * k, mix(hand.z, to.z, k / span))
    }

    /// Una persona ha dado un golpe con su mando.
    pub fn swing(&mut self, i: usize, s: &Swing, source: Source) {
        let made = self.clock - s.ago.clamp(0.0, 0.4);
        self.bodies[i].asleep = false;
        if self.bodies[i].resting(self.clock) {
            return;
        }
        match self.stage {
            Stage::Ready(since) if i == self.server() && self.clock > since + 0.25 => {
                let noise = self.luck.pair();
                self.toss(first(s, source, end(i), noise));
            }
            Stage::Live => match self.due {
                Some(d) if d.who == i && d.armed.is_none() => {
                    let late = made - self.bodies[i].ideal(d.when);
                    match timing(late, &self.touch[i]) {
                        Some(u) => {
                            self.bodies[i].learn(late);
                            let noise = self.luck.pair();
                            let shot = hit(s, source, u, d.plan.stroke, d.plan.at, end(i), self.coming(), &self.touch[i], noise);
                            self.arm(d.when, shot, Some(u));
                        }
                        None => self.air(i, Some(late)),
                    }
                }
                Some(d) if d.who == i => {}
                // El final del gesto anterior no es un golpe al aire.
                _ if self.last == i && self.clock - self.launched < 0.35 => {}
                _ => self.air(i, None),
            },
            _ => {}
        }
    }

    fn air(&mut self, i: usize, late: Option<f32>) {
        let clock = self.clock;
        self.bodies[i].miss(clock, &self.touch[i]);
        self.events.push(News::Air { who: i, late });
    }

    fn toss(&mut self, shot: Shot) {
        let who = self.server();
        self.stage = Stage::Toss(self.clock);
        let at = Stroke::Serve.contact(self.bodies[who].at, end(who));
        self.shot = Shot::default();
        self.due = Some(Due { who, plan: Plan { stroke: Stroke::Serve, t: SERVE, at, stand: self.bodies[who].at }, when: self.clock + SERVE, armed: Some((shot, None)) });
        self.events.push(News::Toss(who));
        self.events.push(News::Strike { who, stroke: Stroke::Serve, wait: SERVE, at });
    }

    /// El golpe ya está decidido: el brazo arranca y el impacto llega a su hora.
    fn arm(&mut self, when: f32, shot: Shot, u: Option<f32>) {
        let Some(d) = &mut self.due else { return };
        d.when = when.max(self.clock + 0.05);
        d.plan.at = self.track.at(d.when - self.launched);
        d.armed = Some((shot, u));
        let (who, stroke, wait, at) = (d.who, d.plan.stroke, d.when - self.clock, d.plan.at);
        self.events.push(News::Strike { who, stroke, wait, at });
    }

    fn launch(&mut self, who: usize, shot: Shot, u: Option<f32>) {
        self.ball = shot.launch(self.ball.at);
        self.track = Track::of(self.ball, if shot.serve { 3 } else { 2 });
        (self.launched, self.stage, self.last, self.shot, self.due) = (self.clock, Stage::Live, who, shot, None);
        self.strokes += 1;
        self.longest = self.longest.max(self.strokes);
        self.bounces = 0;
        let t = &mut self.tally[who];
        t.hits += 1;
        t.spins += u32::from(shot.spun());
        t.perfect += u32::from(u.is_some_and(|u| u.abs() < SWEET));
        self.events.push(News::Hit { who, shot, u });
        self.bodies[who].goal = Vec2::new(self.ball.at.x * 0.25, end(who) * HOME);
        let other = 1 - who;
        let Some(p) = plan(&self.track, self.bodies[other].at, end(other), usize::from(shot.serve)) else { return };
        // Una bola rápida y lejos de donde está lo pilla a contrapié.
        let surprise = shot.power * mix(0.50, 0.16, self.bodies[other].skill) * (p.stand.distance(self.bodies[other].at) / 0.45).min(1.2);
        let unlucky = self.luck.unit() < surprise * u.map_or(0.8, |u| 1.3 - u.abs());
        let b = &mut self.bodies[other];
        b.goal = p.stand;
        if !b.human {
            b.frozen = self.clock + mix(0.27, 0.12, b.skill) + if unlucky { 0.60 } else { 0.0 };
        }
        self.due = Some(Due { who: other, plan: p, when: self.clock + p.t, armed: None });
    }

    /// Hace avanzar el golpe pendiente.
    fn strike(&mut self) {
        let Some(d) = self.due else { return };
        let left = d.when - self.clock;
        let body = &self.bodies[d.who];
        match d.armed {
            Some((shot, u)) if left <= 0.0 => self.launch(d.who, shot, u),
            None if !body.human && left < WINDUP => {
                // Mientras está clavado no avanza.
                let free = (left - (body.frozen - self.clock).max(0.0)).max(0.0);
                let short = (body.at.distance(d.plan.stand) - body.run * free).max(0.0);
                if short > 0.26 {
                    // No llega: se estira y la ve pasar.
                    if left < 0.10 {
                        self.due = None;
                        self.events.push(News::Air { who: d.who, late: None });
                    }
                    return;
                }
                let scene = Scene { from: d.plan.at, end: end(d.who), rival: self.bodies[1 - d.who].at, skill: body.skill, strokes: self.strokes, stretch: (short * 3.4).min(1.0), coming: self.coming(), pace: self.shot.power };
                let shot = think(&scene, &mut self.luck);
                self.arm(d.when, shot, None);
            }
            None if left < 0.0 => {
                // La persona aún puede llegar tarde: su jugador recula con la bola.
                let e = end(d.who);
                self.bodies[d.who].goal = d.plan.stroke.stand(self.ball.at, e);
                if self.clock - self.bodies[d.who].ideal(d.when) > self.touch[d.who].late + 0.05 {
                    self.due = None;
                }
            }
            _ => {}
        }
    }

    pub fn advance(&mut self, dt: f32) {
        self.left += dt;
        while self.left >= STEP && self.stage != Stage::Over {
            self.left -= STEP;
            self.tick();
        }
    }

    fn tick(&mut self) {
        self.clock += STEP;
        let clock = self.clock;
        self.bodies.iter_mut().for_each(|b| b.walk(clock, STEP));
        match self.stage {
            Stage::Walk => {
                self.roll();
                if self.bodies.iter().all(|b| b.at.distance(b.goal) < 0.06) {
                    self.stage = Stage::Ready(self.clock);
                    self.events.push(News::Set);
                }
            }
            Stage::Ready(since) => {
                self.ball = Ball { at: self.held(0.0), ..default() };
                let who = self.server();
                let human = self.bodies[who].human;
                if self.clock - since > if human { self.limit() } else { 0.8 } {
                    self.bodies[who].asleep = human;
                    let skill = if human { 0.1 } else { self.bodies[who].skill };
                    let shot = think_serve(end(who), skill, &mut self.luck);
                    self.toss(shot);
                }
            }
            Stage::Toss(at) => {
                self.ball = Ball { at: self.held(self.clock - at), ..default() };
                self.strike();
            }
            Stage::Live => {
                self.fly();
                if self.stage == Stage::Live {
                    self.strike();
                }
            }
            Stage::Dead(until) => {
                self.roll();
                if self.clock > until {
                    self.stage = if self.score.winner().is_some() { Stage::Over } else { Stage::Walk };
                    self.line_up();
                }
            }
            Stage::Over => {}
        }
    }

    /// La bola ya no cuenta, pero sigue botando.
    fn roll(&mut self) {
        if self.ball.v.length_squared() < 0.004 && self.ball.at.y <= RADIUS + 0.01 {
            return;
        }
        match self.ball.step() {
            Some(Touch::Table(at, hard)) if hard > 0.7 => self.events.push(News::Bounce { at, hard: hard * 0.6, table: true }),
            Some(Touch::Floor(at, hard)) if hard > 0.7 => self.events.push(News::Bounce { at, hard: hard * 0.5, table: false }),
            _ => {}
        }
        fence(&mut self.ball);
    }

    fn fly(&mut self) {
        let touch = self.ball.step();
        fence(&mut self.ball);
        let (me, other) = (self.last, 1 - self.last);
        let serve = self.strokes == 1;
        // Botes que tiene que dar en el campo contrario (y antes, en un saque, en el propio).
        let good = if serve { 2 } else { 1 };
        match touch {
            None => {}
            Some(Touch::Cord(p)) => self.events.push(News::Cord(p)),
            Some(Touch::Net(p)) => {
                self.events.push(News::Net(p));
                self.point(other, How::Net, me);
            }
            Some(Touch::Table(at, hard)) => {
                self.bounces += 1;
                self.events.push(News::Bounce { at, hard, table: true });
                let mine = at.z * end(me) > 0.0;
                match self.bounces {
                    n if n < good => {}
                    n if n == good && mine => self.point(other, How::Net, me),
                    n if n == good => {}
                    _ => self.point(me, if serve { How::Ace } else { How::Winner }, me),
                }
            }
            Some(Touch::Floor(at, hard)) => {
                self.events.push(News::Bounce { at, hard, table: false });
                if self.bounces >= good {
                    self.point(me, if serve { How::Ace } else { How::Winner }, me);
                } else {
                    self.point(other, How::Out, me);
                }
            }
        }
    }

    fn point(&mut self, to: usize, how: How, by: usize) {
        self.score.point(to);
        let t = &mut self.tally[by];
        match how {
            How::Ace => t.aces += 1,
            How::Winner => t.winners += 1,
            _ => t.errors += 1,
        }
        self.due = None;
        self.stage = Stage::Dead(self.clock + if self.score.winner().is_some() { 2.8 } else { 1.25 });
        self.events.push(News::Point { to, how, by });
    }
}

/// La barandilla de alrededor devuelve la bola.
pub fn fence(b: &mut Ball) {
    for (p, v, wall) in [(&mut b.at.x, &mut b.v.x, WALL.x), (&mut b.at.z, &mut b.v.z, WALL.y)] {
        if p.abs() > wall && *v * *p > 0.0 {
            *p = wall * p.signum();
            *v *= -0.4;
        }
    }
    if b.at.y <= RADIUS + 0.01 {
        b.v *= 0.993;
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Una persona de mentira: golpea a su hora con este desvío (segundos) y a veces ni se entera.
    #[derive(Clone, Copy)]
    pub struct Hand {
        pub sd: f32,
        pub lapse: f32,
    }

    pub struct Played {
        pub r: Rally,
        pub rallies: Vec<u32>,
        pub hows: Vec<How>,
        pub gaps: Vec<f32>,
    }

    pub fn play(to: u8, human: [bool; 2], skill: [f32; 2], level: f32, hand: Hand, seed: u64) -> Played {
        let mut r = Rally::new(to, seed as usize % 2, human, skill, level, seed);
        let mut luck = Luck::new(seed + 99);
        let mut go: [Option<f32>; 2] = [None; 2];
        let (mut rallies, mut hows, mut gaps, mut last) = (vec![], vec![], vec![], 0.0);
        while r.stage != Stage::Over && r.clock < 1800.0 {
            r.advance(1.0 / 60.0);
            for e in std::mem::take(&mut r.events) {
                match e {
                    News::Point { how, .. } => {
                        rallies.push(r.strokes);
                        hows.push(how);
                    }
                    News::Hit { .. } => {
                        if r.strokes > 1 {
                            gaps.push(r.clock - last);
                        }
                        last = r.clock;
                    }
                    _ => {}
                }
            }
            for i in (0..2).filter(|i| human[*i]) {
                let gesture = |luck: &mut Luck| Swing { power: 0.4 + 0.6 * luck.unit(), side: luck.both() * 0.7, lift: luck.both() * 0.7 + 0.2, spin: luck.both() * 0.8, ago: 0.0 };
                if matches!(r.stage, Stage::Ready(t) if i == r.server() && r.clock > t + 0.8) {
                    r.swing(i, &gesture(&mut luck), Source::Sensors);
                }
                match (r.countdown(i), go[i]) {
                    (Some((left, _)), None) => go[i] = Some(if luck.unit() < hand.lapse { 9999.0 } else { r.clock + left + luck.gauss() * hand.sd }),
                    (Some(_), Some(t)) if r.clock >= t => {
                        r.swing(i, &gesture(&mut luck), Source::Sensors);
                        go[i] = Some(f32::MAX);
                    }
                    (None, _) => go[i] = None,
                    _ => {}
                }
            }
        }
        Played { r, rallies, hows, gaps }
    }

    fn mean(v: impl IntoIterator<Item = f32>) -> f32 {
        let v: Vec<f32> = v.into_iter().collect();
        v.iter().sum::<f32>() / v.len().max(1) as f32
    }

    const NOBODY: Hand = Hand { sd: 0.0, lapse: 1.0 };

    /// Entre CPU los peloteos son vivos a cualquier nivel, hay puntos de todas clases y se acaban.
    #[test]
    fn rallies_are_lively_at_every_level() {
        for skill in [0.35, 0.62, 0.86, 1.0] {
            let games: Vec<_> = (0..8).map(|s| play(11, [false; 2], [skill; 2], 0.5, NOBODY, s * 7 + 1)).collect();
            assert!(games.iter().all(|g| g.r.score.winner().is_some()));
            let all: Vec<f32> = games.iter().flat_map(|g| g.rallies.iter().map(|n| *n as f32)).collect();
            let count = |how: How| games.iter().flat_map(|g| &g.hows).filter(|h| **h == how).count() as f32 / all.len() as f32;
            let (hits, gap) = (mean(all.iter().copied()), mean(games.iter().flat_map(|g| g.gaps.iter().copied())));
            let info = format!("{skill}: {hits:.1} golpes, máx {:.0}, cada {gap:.2} s, {:.0} s, ganadores {:.2}, fuera {:.2}, red {:.2}, directos {:.2}", all.iter().fold(0.0f32, |a, b| a.max(*b)), mean(games.iter().map(|g| g.r.clock)), count(How::Winner), count(How::Out), count(How::Net), count(How::Ace));
            println!("{info}");
            assert!((3.5..11.0).contains(&hits) && (0.45..1.1).contains(&gap), "{info}");
            assert!(all.iter().all(|n| *n < 70.0) && count(How::Winner) > 0.05 && count(How::Ace) < 0.2 && count(How::Net) > 0.05, "{info}");
        }
    }

    /// Con todo el mundo de cañas, el partido sigue y se acaba.
    #[test]
    fn nobody_can_stop_a_match() {
        let mut r = Rally::new(6, 0, [true; 2], [0.5; 2], 0.0, 5);
        let mut last = 0.0f32;
        while r.stage != Stage::Over {
            r.advance(0.1);
            for e in std::mem::take(&mut r.events) {
                if let News::Point { .. } = e {
                    assert!(r.clock - last < 28.0, "un punto de {} s", r.clock - last);
                    last = r.clock;
                }
            }
        }
        assert!(r.clock < 160.0, "{} s", r.clock);
    }

    #[test]
    fn a_ball_at_the_right_moment_comes_back() {
        let mut r = Rally::new(6, 1, [true, false], [0.5; 2], 0.0, 8);
        let mut done = false;
        for _ in 0..60 * 20 {
            r.advance(1.0 / 60.0);
            if !done && r.countdown(0).is_some_and(|(left, _)| left <= 0.0) {
                r.swing(0, &Swing::new(0.7), Source::Touch);
                done = true;
                assert!(r.events.iter().any(|e| matches!(e, News::Strike { who: 0, .. })));
            }
            if r.events.iter().any(|e| matches!(e, News::Hit { who: 0, u: Some(u), .. } if u.abs() < SWEET)) {
                // Y la pala llega: los pies están donde toca.
                let hit = r.bodies[0].at;
                assert!(hit.y > LONG && r.last == 0, "{hit}");
                return;
            }
            r.events.clear();
        }
        panic!("no la ha devuelto");
    }

    fn wins(cpu: f32, level: f32, hand: Hand) -> f32 {
        let n = 60;
        (0..n).filter(|s| play(11, [true, false], [0.5, cpu], level, hand, s * 13 + 5).r.score.winner() == Some(0)).count() as f32 / n as f32
    }

    /// En fácil gana un niño a la primera; en normal, cualquiera con algo de práctica, más veces que
    /// no; en difícil hay que jugar bien, y al campeón, solo a veces.
    #[test]
    fn a_child_wins_on_easy_and_the_champion_is_hard() {
        let (child, casual, good) = (Hand { sd: 0.13, lapse: 0.08 }, Hand { sd: 0.10, lapse: 0.05 }, Hand { sd: 0.07, lapse: 0.01 });
        let (easy, medium, hard, champion) = (wins(SKILLS[0], 0.0, child), wins(SKILLS[1], 0.6, casual), wins(SKILLS[2], 1.0, good), wins(CHAMPION, 1.0, good));
        println!("fácil {easy:.2}, medio {medium:.2}, difícil {hard:.2}, campeón {champion:.2}");
        assert!(easy > 0.65 && (0.4..0.97).contains(&medium), "{easy} {medium}");
        assert!((0.15..0.85).contains(&hard) && champion <= hard + 0.05 && (0.18..0.50).contains(&champion), "{medium} {hard} {champion}");
    }

    /// Los pies siempre llegan a una distancia de la bola que la pala alcanza.
    #[test]
    fn the_paddle_can_reach_every_ball_it_hits() {
        let mut worst = 0.0f32;
        let mut far = vec![];
        for seed in 0..6 {
            let mut r = Rally::new(11, 0, [false; 2], [0.86, 0.5], 0.5, seed);
            while r.stage != Stage::Over {
                let was = r.due;
                r.advance(1.0 / 60.0);
                for e in std::mem::take(&mut r.events) {
                    if let (News::Hit { who, .. }, Some(d)) = (e, was) {
                        let reach = d.plan.stroke.contact(r.bodies[who].at, end(who)).distance(d.plan.at);
                        worst = worst.max(reach);
                        far.push(reach);
                        assert!(r.bodies[who].at.y * end(who) > LONG + 0.2, "dentro de la mesa");
                    }
                }
            }
        }
        println!("de media {:.2} m, lo peor {worst:.2}", mean(far));
        assert!(worst < 0.62, "{worst}");
    }
}
