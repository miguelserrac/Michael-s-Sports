//! Los retos de tenis sin pantalla: una máquina lanza bolas, quien entrena llega solo y golpea
//! cuando quiere. `drills` lo lleva a la pista.
//!
//! - **Muro humano**: devolver todo lo que se pueda con tres vidas, cada vez más deprisa.
//! - **Justo a tiempo**: dieciséis bolas de ritmos cambiantes; cuenta lo clavado del golpe.
//! - **Diana en la pista**: mandar la bola a la zona encendida, cada vez más estrecha.

use bevy::prelude::*;

use super::ai::{Luck, mix};
use super::physics::*;
use super::strokes::*;
use crate::motion::{Source, Swing};
use crate::training::Drill;

/// La boca de la máquina.
pub const MOUTH: Vec3 = Vec3::new(0.0, 1.15, -11.7);
/// Bolas de los retos que no van con vidas, y tope del que sí.
pub const TIMED: usize = 16;
pub const AIMED: usize = 18;
const ENOUGH: usize = 50;
pub const LIVES: u8 = 3;
/// Quien entrena está siempre en el fondo más cercano.
pub const END: f32 = 1.0;
/// Lo que corre, en m/s, y cuánto tarda en salir la primera bola.
const RUN: f32 = 6.4;
const START: f32 = 1.6;
/// Una de cada tantas dianas es de oro y vale doble.
const GOLDEN: usize = 5;

/// La bola que viene: con qué se le da, dónde, cuándo y desde dónde.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Due {
    pub stroke: Stroke,
    pub at: Vec3,
    pub when: f32,
    pub stand: Vec2,
    /// El golpe ya dado, a la espera del impacto.
    armed: Option<(Shot, f32)>,
    /// Ya ha fallado un intento.
    whiffed: bool,
}

/// Bola devuelta, camino del otro lado.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub ball: Ball,
    /// Cuándo llega, y si vale.
    lands: f32,
    good: bool,
    /// Lo que suma al caer.
    worth: u32,
    done: bool,
}

/// Zona encendida al otro lado.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub at: Vec2,
    /// Media anchura y medio fondo.
    pub half: Vec2,
    pub gold: bool,
}

impl Zone {
    fn holds(&self, p: Vec3) -> bool {
        let d = (Vec2::new(p.x, p.z) - self.at) / self.half;
        d.length_squared() <= 1.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    Feed,
    /// Empieza el brazo: con qué, cuándo le da y dónde.
    Strike(Stroke, f32, Vec3),
    /// Le ha dado: momento, de −1 a 1, y puntos si los da el momento.
    Hit { u: f32, at: Vec3, power: f32, points: u32 },
    /// Al aire: segundos de retraso.
    Air(f32),
    Bounce(Vec3, f32),
    /// Se le ha pasado.
    Missed,
    /// Ha caído al otro lado: dónde, si valía y cuánto suma.
    Landed { at: Vec3, good: bool, worth: u32 },
}

pub struct Machine {
    drill: Drill,
    pub clock: f32,
    pub ball: Ball,
    /// ¿Hay bola de la máquina en juego?
    pub live: bool,
    pub due: Option<Due>,
    pub flights: Vec<Flight>,
    /// Dónde están los pies de quien entrena.
    pub me: Vec2,
    tall: f32,
    /// Bolas lanzadas.
    pub fed: usize,
    next: f32,
    pub lives: u8,
    /// Aciertos seguidos.
    pub row: u32,
    pub best_row: u32,
    pub mark: u32,
    pub zone: Option<Zone>,
    rest: f32,
    luck: Luck,
    /// Lleva la raqueta con el móvil.
    pub arm: bool,
    /// Cuándo y con qué acierto golpea la CPU.
    auto: Option<(f32, Swing)>,
    left: f32,
    /// Fuerza del último golpe, para el sonido.
    power: f32,
    pub events: Vec<Ev>,
}

/// Puntos por lo clavado de un golpe: `row` son los perfectos seguidos, contando este.
pub fn points(u: f32, row: u32) -> u32 {
    match u.abs() {
        v if v < SWEET => 50 * times(row),
        v if v < 0.6 => 25,
        _ => 10,
    }
}

/// Por cuánto se multiplica: a partir del tercero seguido, doble; del sexto, triple.
pub fn times(row: u32) -> u32 {
    1 + (row / 3).min(2)
}

impl Machine {
    pub fn new(drill: Drill, tall: f32, seed: u64) -> Self {
        let mut m = Self {
            drill, clock: 0.0, ball: Ball { at: MOUTH, ..default() }, live: false, due: None, flights: vec![], me: Vec2::new(0.0, 12.4), tall, fed: 0, next: START, lives: LIVES, row: 0, best_row: 0, mark: 0,
            zone: None, rest: 0.0, luck: Luck::new(seed), arm: false, auto: None, left: 0.0, power: 0.0, events: vec![],
        };
        m.light();
        m
    }

    pub fn total(&self) -> usize {
        match self.drill {
            Drill::TennisTiming => TIMED,
            Drill::TennisTargets => AIMED,
            _ => ENOUGH,
        }
    }

    /// Dificultad de la bola que toca, de 0 a 1.
    fn heat(&self) -> f32 {
        let full = match self.drill { Drill::TennisReturn => 28.0, _ => self.total() as f32 };
        (self.fed.saturating_sub(1) as f32 / full).min(1.0)
    }

    /// Lo que se perdona: en el muro, cada vez menos; en los demás, lo de siempre en fácil, para
    /// que cuente la puntería y no la red.
    pub fn touch(&self) -> Touchiness {
        Touchiness { rest: 0.3, ..Touchiness::level(if self.drill == Drill::TennisReturn { self.heat() } else { 0.0 }) }.by_hand(self.arm)
    }

    pub fn over(&self) -> bool {
        (self.lives == 0 || self.fed >= self.total()) && !self.live && self.due.is_none() && self.flights.iter().all(|f| f.done)
    }

    /// Segundos hasta el momento ideal de golpear.
    pub fn countdown(&self) -> Option<f32> {
        self.due.filter(|d| d.armed.is_none()).map(|d| d.when - self.touch().lead() - self.clock)
    }

    /// Enciende la zona de la bola siguiente.
    fn light(&mut self) {
        if self.drill != Drill::TennisTargets {
            return;
        }
        let k = self.fed as f32 / AIMED as f32;
        let gold = (self.fed + 1).is_multiple_of(GOLDEN);
        let spots = [-3.4, 3.4, 0.0, -2.0, 2.0];
        // Al principio, solo a un lado o a otro; nunca dos veces la misma.
        let last = self.zone.map_or(9.0, |z| z.at.x);
        let n = if self.fed < 6 { 3 } else { 5 };
        let x = loop {
            let x = spots[(self.luck.unit() * n as f32) as usize % n];
            if x != last { break x }
        };
        self.zone = Some(Zone { at: Vec2::new(x, -8.9), half: Vec2::new(mix(2.1, 1.25, k), 3.1), gold });
    }

    fn feed(&mut self) {
        self.fed += 1;
        let k = self.heat();
        // Cerca de quien juega, y cada vez más abierta y más rápida.
        let (wide, time) = match self.drill {
            Drill::TennisReturn => (mix(1.6, 4.3, k), mix(1.45, 0.88, k)),
            // El ritmo cambia sin avisar.
            Drill::TennisTiming => (1.8, [1.25, 1.6, 1.0, 1.4, 0.9, 1.75][(self.luck.unit() * 6.0) as usize % 6]),
            _ => (1.4, mix(1.45, 1.2, k)),
        };
        let x = (self.me.x + self.luck.both() * wide).clamp(-4.0, 4.0);
        let to = Vec3::new(x, 0.0, 7.6 + 1.5 * self.luck.unit());
        let (ball, _) = over(MOUTH, to, time, 0.25 + 0.3 * self.luck.unit(), 0.0, 0.35);
        (self.ball, self.live) = (ball, true);
        self.due = self.meet(&Track::of(ball, &Surface::HARD, 4.0));
        self.events.push(Ev::Feed);
    }

    /// Dónde y cuándo se le da a una bola: tras el bote, cómoda, y sin que haya que esprintar.
    fn meet(&self, track: &Track) -> Option<Due> {
        let (bounce, _) = *track.bounces.first()?;
        let mut best: Option<(f32, Due)> = None;
        for k in 0..60 {
            let t = bounce + 0.16 + 0.015 * k as f32;
            if t >= track.seconds() {
                break;
            }
            let at = track.at(t);
            for stroke in [Stroke::Forehand, Stroke::Backhand] {
                let (lo, hi) = stroke.heights(self.tall);
                let stand = stroke.stand(at, END, self.tall);
                if !(lo..hi).contains(&at.y) || stand.y > 15.5 {
                    continue;
                }
                let ideal = stroke.contact(stand, END, self.tall).y;
                let late = (stand.distance(self.me) - RUN * (t - 0.12)).max(0.0);
                let cost = 2.0 * (at.y - ideal).abs() + 0.12 * (stand.y - 12.6).abs() + 0.10 * stand.distance(self.me) + 9.0 * late;
                if best.as_ref().is_none_or(|b| cost < b.0) {
                    best = Some((cost, Due { stroke, at, when: self.clock + t, stand, armed: None, whiffed: false }));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Quien juega ha llevado la raqueta a ese lado: se le da por ahí, si da tiempo.
    pub fn prefer(&mut self, right: bool) {
        let Some(d) = self.due.as_mut().filter(|d| d.armed.is_none()) else { return };
        let (stroke, left) = (d.stroke.on(right), d.when - self.clock);
        let stand = stroke.stand(d.at, END, self.tall);
        if stroke != d.stroke && (0.30..1.0).contains(&left) && stand.distance(self.me) < RUN * (left - 0.05) {
            (d.stroke, d.stand) = (stroke, stand);
        }
    }

    /// Golpe de la persona.
    pub fn swing(&mut self, s: &Swing, source: Source) {
        if self.clock < self.rest {
            return;
        }
        let Some(d) = self.due.filter(|d| d.armed.is_none()) else { return };
        let late = self.clock - s.ago.clamp(0.0, 0.4) - (d.when - self.touch().lead());
        // Muy lejos del momento ni cuenta como intento: estaría recolocando el brazo.
        if late < -0.9 {
            return;
        }
        let touch = self.touch();
        let Some(u) = timing(late, &touch) else {
            self.rest = self.clock + touch.rest;
            self.due = Some(Due { whiffed: true, ..d });
            self.events.push(Ev::Air(late));
            return;
        };
        let noise = self.luck.pair();
        let shot = hit(s, source, u, d.stroke, d.at, END, &touch, noise);
        self.due = Some(Due { armed: Some((shot, u)), ..d });
        self.events.push(Ev::Strike(d.stroke, d.when.max(self.clock + 0.02), d.at));
        self.auto = None;
        self.power = s.power;
    }

    /// Si nadie lleva el mando, golpea la CPU: `prowess` es lo bien que mide.
    pub fn automatic(&mut self, prowess: f32) {
        let Some(d) = self.due.filter(|d| d.armed.is_none()) else { return };
        if self.auto.is_none() {
            let t = self.touch();
            // Para la diana, adelanta o retrasa el golpe lo que haga falta.
            let want = self.zone.map_or(0.0, |z| lean(z.at.x, &d));
            let off = want + self.luck.gauss() * (1.12 - prowess) * 0.45;
            self.auto = Some((d.when - t.lead() + off * if off < 0.0 { t.early } else { t.late }, Swing::new(0.6 + 0.4 * self.luck.unit())));
        }
        if let Some((_, s)) = self.auto.filter(|a| self.clock >= a.0) {
            self.auto = None;
            self.rest = 0.0;
            self.swing(&s, Source::Keys);
        }
    }

    pub fn advance(&mut self, dt: f32) {
        self.left += dt;
        while self.left >= STEP {
            self.left -= STEP;
            self.tick();
        }
    }

    fn tick(&mut self) {
        self.clock += STEP;
        if !self.live && self.due.is_none() && self.clock >= self.next && self.lives > 0 && self.fed < self.total() {
            self.feed();
        }
        // A por la bola, o de vuelta al centro.
        let goal = self.due.map_or(Vec2::new(self.me.x * 0.4, 12.4), |d| d.stand);
        let pace = if self.due.is_some() { RUN } else { 3.0 };
        self.me += (goal - self.me).clamp_length_max(pace * STEP);
        for f in &mut self.flights {
            f.ball.step(&Surface::HARD);
        }
        self.settle();
        if !self.live {
            return;
        }
        if let Some(Touch::Ground(p, hard)) = self.ball.step(&Surface::HARD) {
            self.events.push(Ev::Bounce(p, hard));
        }
        match self.due {
            Some(Due { armed: Some((shot, u)), when, .. }) if self.clock >= when => self.launch(shot, u),
            Some(Due { armed: None, when, .. }) if self.clock > when - self.touch().lead() + self.touch().late + 0.05 => self.miss(),
            None if self.ball.at.z > 16.0 || self.ball.at.y < 0.1 && self.ball.v.length() < 0.6 => self.live = false,
            _ => {}
        }
    }

    /// La bola sale de la raqueta. Se sabe ya dónde va a caer; se cuenta cuando caiga.
    fn launch(&mut self, shot: Shot, u: f32) {
        let at = self.ball.at;
        let ball = shot.launch(at);
        let track = Track::of(ball, &Surface::HARD, 5.0);
        let (t, p) = track.bounces.first().copied().unwrap_or((0.6, at));
        let inside = !track.netted && p.z < 0.0 && p.z > -LONG - 0.1 && p.x.abs() < HALF + 0.1;
        let (good, worth) = match (self.drill, self.zone) {
            (Drill::TennisTargets, Some(z)) => (inside && z.holds(p), if z.gold { 2 } else { 1 }),
            (Drill::TennisTiming, _) => (true, 0),
            _ => (inside, 1),
        };
        self.flights.retain(|f| self.clock < f.lands + 1.2);
        self.flights.push(Flight { ball, lands: self.clock + t, good, worth, done: false });
        let mut points_ = 0;
        if self.drill == Drill::TennisTiming {
            self.streak(u.abs() < SWEET);
            points_ = points(u, self.row);
            self.mark += points_;
        }
        self.events.push(Ev::Hit { u, at, power: self.power / 1.3, points: points_ });
        (self.live, self.due) = (false, None);
        // La siguiente, enseguida: en la diana hay que ver antes dónde cae y qué zona toca.
        self.next = self.clock + match self.drill {
            Drill::TennisReturn => mix(0.75, 0.12, self.heat()),
            Drill::TennisTiming => 0.55,
            _ => t + 0.35,
        };
    }

    fn streak(&mut self, good: bool) {
        self.row = if good { self.row + 1 } else { 0 };
        self.best_row = self.best_row.max(self.row);
    }

    fn miss(&mut self) {
        self.due = None;
        self.auto = None;
        self.streak(false);
        self.lose();
        self.events.push(Ev::Missed);
        self.next = self.clock + 1.0;
        self.light();
    }

    fn lose(&mut self) {
        if self.drill == Drill::TennisReturn {
            self.lives = self.lives.saturating_sub(1);
        }
    }

    /// Las devueltas que ya han caído.
    fn settle(&mut self) {
        for k in 0..self.flights.len() {
            let f = self.flights[k];
            if f.done || self.clock < f.lands {
                continue;
            }
            self.flights[k].done = true;
            if self.drill != Drill::TennisTiming {
                self.streak(f.good);
                if f.good { self.mark += f.worth } else { self.lose() }
            }
            self.events.push(Ev::Landed { at: f.ball.at, good: f.good, worth: f.worth });
            self.light();
        }
    }
}

/// El momento que manda la bola hacia esa `x`: lo contrario de `hit`, a ojo.
fn lean(x: f32, d: &Due) -> f32 {
    let hand = if d.stroke == Stroke::Backhand { -1.0 } else { 1.0 };
    let right = (x - d.at.x * 0.45) / 5.4;
    (right / (0.75 + 0.25 * right.abs()) * hand).clamp(-0.95, 0.95)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Quien juega: segundos que falla al medir, y si apunta a la diana.
    #[derive(Clone, Copy)]
    struct Hand {
        slip: f32,
        lag: f32,
        aims: bool,
        /// Una de cada tantas se le va el santo al cielo.
        lapse: f32,
        /// Con el móvil en la mano: cuánto se le va el brazo de donde quería.
        arm: Option<f32>,
    }

    const KID: Hand = Hand { slip: 0.17, lag: 0.05, aims: false, lapse: 0.06, arm: None };
    const ADULT: Hand = Hand { slip: 0.085, lag: 0.02, aims: true, lapse: 0.02, arm: None };
    const EXPERT: Hand = Hand { slip: 0.035, lag: 0.0, aims: true, lapse: 0.0, arm: None };

    fn run(d: Drill, h: Hand, seed: u64) -> (f32, f32) {
        let mut m = Machine::new(d, 1.0, seed);
        m.arm = h.arm.is_some();
        let mut luck = Luck::new(seed ^ 0x5bd1_e995);
        let mut plan: Option<(usize, f32)> = None;
        while !m.over() {
            m.advance(1.0 / 60.0);
            assert!(m.clock < 200.0, "{d:?} no acaba");
            m.events.clear();
            let Some(due) = m.due.filter(|d| d.armed.is_none()) else { continue };
            if plan.is_none_or(|p| p.0 != m.fed) {
                let t = m.touch();
                let u = if h.aims { m.zone.map_or(0.0, |z| lean(z.at.x, &due)) } else { 0.0 };
                let when = due.when - t.lead() + if h.arm.is_some() { 0.0 } else { u } * if u < 0.0 { t.early } else { t.late } + h.lag + h.slip * luck.gauss();
                plan = Some((m.fed, if luck.unit() < h.lapse { 1e9 } else { when }));
            }
            if m.clock >= plan.unwrap().1 {
                plan = Some((m.fed, 1e9));
                let s = Swing::new(0.5 + 0.5 * luck.unit()).spin(0.3 * luck.both());
                let (s, source) = match (h.arm, m.due) {
                    // El brazo lleva la bola a la diana; quien no apunta, a donde caiga.
                    (Some(slip), Some(d)) => {
                        let hand = if d.stroke == Stroke::Backhand { -1.0 } else { 1.0 };
                        let want = if h.aims { m.zone.map_or(0.0, |z| lean(z.at.x, &d) * hand) } else { 0.0 };
                        (s.side(want + slip * luck.gauss()), Source::Sensors)
                    }
                    _ => (s, Source::Touch),
                };
                m.swing(&s, source);
            }
        }
        (m.mark as f32, m.clock)
    }

    fn middle(d: Drill, h: Hand) -> (f32, f32) {
        let mut v: Vec<(f32, f32)> = (1..=31).map(|s| run(d, h, s * 7919)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("{d:?}: {:?} … {:?} … {:?}", v[3], v[15], v[27]);
        v[15]
    }

    /// Un niño saca el bronce a la primera; quien se maneja, plata u oro; el platino, casi nadie.
    #[test]
    fn medals_match_the_hands() {
        let mut wrong = vec![];
        for (d, arm) in [Drill::TennisReturn, Drill::TennisTiming, Drill::TennisTargets].into_iter().flat_map(|d| [(d, false), (d, true)]) {
            let [kid, adult, expert] = [(KID, 0.5), (ADULT, 0.28), (EXPERT, 0.1)].map(|(h, slip)| middle(d, Hand { arm: arm.then_some(slip), ..h }));
            let medals = [kid, adult, expert].map(|m| d.medal(m.0));
            let top = (1..=40).map(|s| run(d, Hand { slip: 0.02, arm: arm.then_some(0.06), ..EXPERT }, s * 31).0).fold(0.0, f32::max);
            let long = [kid, adult, expert].iter().any(|m| !(12.0..95.0).contains(&m.1));
            if medals[0] != 1 || !(2..=3).contains(&medals[1]) || medals[2] < 3 || d.medal(top) != 4 || long {
                wrong.push(format!("{d:?}, con el brazo {arm}: {kid:?} {adult:?} {expert:?}, a lo sumo {top}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Sin tocar nada también se acaba, y con la CPU se hace algo digno.
    #[test]
    fn it_always_ends() {
        for d in [Drill::TennisReturn, Drill::TennisTiming, Drill::TennisTargets] {
            let mut m = Machine::new(d, 0.84, 5);
            while !m.over() {
                m.advance(0.05);
                assert!(m.clock < 90.0);
            }
            assert_eq!(m.mark, 0);
            let mut m = Machine::new(d, 1.0, 5);
            while !m.over() {
                m.automatic(0.86);
                m.advance(1.0 / 60.0);
                assert!(m.clock < 200.0);
            }
            assert!(d.medal(m.mark as f32) >= 1, "{d:?}: la CPU saca {}", m.mark);
        }
    }

    #[test]
    fn every_ball_can_be_reached() {
        let mut m = Machine::new(Drill::TennisReturn, 0.84, 11);
        for _ in 0..200 {
            m.feed();
            let d = m.due.expect("toda bola tiene golpe");
            assert!(d.stand.distance(m.me) <= RUN * (d.when - m.clock) + 0.3, "{:?}", d);
            m.me = d.stand;
            m.clock = d.when;
        }
    }

    #[test]
    fn chains_multiply() {
        assert_eq!([points(0.1, 1), points(0.1, 3), points(-0.2, 7), points(0.4, 0), points(0.9, 0)], [50, 100, 150, 25, 10]);
    }
}
