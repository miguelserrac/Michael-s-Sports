//! El partido entero, sin pantalla: quién saca, quién va a por la bola, cuándo se golpea, dónde bota
//! y de quién es el punto. `Rally::advance` mueve el tiempo con paso fijo y deja en `events` lo que
//! ha pasado, para que la escena lo cuente. Así un partido se puede jugar mil veces en una prueba.

use bevy::prelude::*;

use super::ai::*;
use super::physics::*;
use super::rules::*;
use super::strokes::*;
use crate::motion::{Source, Swing};

/// Por qué se acaba un punto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Ace,
    DoubleFault,
    Net,
    Out,
    /// Nadie de enfrente la ha tocado.
    Winner,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// Todos en su sitio: se canta el marcador y se puede sacar.
    Set,
    Toss(usize),
    /// Nadie le ha dado a la bola lanzada: vuelve a la mano.
    Caught(usize),
    /// El brazo arranca: el impacto será dentro de `wait` segundos en `at`.
    Strike { who: usize, stroke: Stroke, when: f32, at: Vec3 },
    /// Impacto. `u` es el momento de una persona (0, perfecto); `None`, la CPU.
    Hit { who: usize, stroke: Stroke, shot: Shot, power: f32, u: Option<f32>, at: Vec3, when: f32 },
    /// Golpe al aire: pronto (−), tarde (+) o a una bola que no era suya.
    Air { who: usize, late: Option<f32> },
    Bounce { at: Vec3, hard: f32, good: bool },
    Net(Vec3),
    Cord(Vec3),
    Let,
    Fault,
    /// Punto para `team`. `by`: quien lo gana o quien lo falla.
    Point { team: usize, how: How, by: usize, won: Won },
    /// Los equipos cambian de lado.
    Change,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Caminan a su sitio.
    Walk,
    /// Quien saca tiene la bola en la mano, desde este momento.
    Ready(f32),
    /// La lanzó en este momento.
    Toss(f32),
    Live,
    /// Punto acabado: caras largas o abrazos, hasta este momento.
    Dead(f32),
    Change,
    Over,
}

/// Un tenista.
#[derive(Clone, Debug)]
pub struct Body {
    pub at: Vec2,
    pub v: Vec2,
    goal: Vec2,
    /// Paradas antes de `goal`: para rodear la red.
    route: Vec<Vec2>,
    hurry: f32,
    pub run: f32,
    pub skill: f32,
    pub human: bool,
    /// Sube a la red.
    pub front: bool,
    /// Lado que cubre, visto por él: +1, la derecha.
    lane: f32,
    /// Hasta cuándo no puede volver a golpear, ni arrancar a correr.
    rest: f32,
    frozen: f32,
    /// Se dejó pasar un turno de saque: a la siguiente se le espera menos.
    asleep: bool,
    /// Talla del tenista (`AvatarSpec::scale`).
    pub tall: f32,
    /// Lo que suele retrasarse: la tele y las manos de cada casa tienen su tiempo.
    habit: f32,
}

/// El golpe que se espera.
#[derive(Clone, Copy, Debug)]
pub struct Due {
    pub plan: Plan,
    /// Momento del impacto.
    pub when: f32,
    /// Lo que ya se sabe que va a salir.
    armed: Option<(Shot, f32, Option<f32>)>,
    /// Se ha quedado clavado: no llega.
    beaten: bool,
}

/// Lo que ha hecho cada uno.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub hits: u32,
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
    /// Cuándo empezó `track`.
    launched: f32,
    pub stage: Stage,
    pub score: Score,
    pub teams: [usize; 4],
    /// Fondo de cada equipo: +1 es el de `z` positivo.
    pub ends: [f32; 2],
    pub bodies: [Body; 4],
    pub due: Option<Due>,
    pub server: usize,
    first: usize,
    pub second: bool,
    /// Golpes del punto y último que ha dado.
    pub strokes: u32,
    pub last: usize,
    bounces: u32,
    /// Rozó la cinta en el saque.
    cord: bool,
    /// Lo que se le perdona a cada uno.
    touch: [Touchiness; 4],
    level: [f32; 4],
    ground: Surface,
    pub luck: Luck,
    pub tally: [Tally; 4],
    /// Juegos ganados en blanco por cada equipo, y peloteos más largos.
    pub love: [u32; 2],
    pub longest: u32,
    tosses: u32,
    pub events: Vec<News>,
}

/// Desde que se lanza la bola con la mano hasta que se separa de ella.
pub const RELEASE: f32 = 0.35;
/// Altura a la que se suelta.
const HAND: f32 = 1.62;
/// Segundos para sacar: el tope, tras el que se saca solo y suave, y lo que se avisa antes.
pub const LIMIT: f32 = 20.0;
/// Lo bien que juega el campeón: quien se maneja le gana alguna de cada tres o cuatro.
const CHAMPION: f32 = 0.94;
pub const WARN: f32 = 8.0;
/// Con cuánta antelación arranca el brazo de una CPU.
const WINDUP: f32 = 0.42;
/// Lo menos que tarda la raqueta en llegar a la bola desde que se decide el golpe.
const SOONEST: f32 = 0.05;
/// Con cuánta antelación se atiende a qué lado lleva la raqueta quien juega: antes puede ser el final
/// del golpe anterior, y después ya no da tiempo a cambiar de sitio.
const SWITCH: std::ops::Range<f32> = 0.30..1.0;
/// Lo más lejos de su sitio, en metros, a lo que se llega estirando el cuerpo y el brazo. En el revés
/// el brazo cruza el cuerpo y da menos de sí.
fn stretch(s: Stroke) -> f32 {
    if s == Stroke::Backhand { 0.36 } else { 0.55 }
}

/// Lo que se corre en los últimos pasos, en m/s.
fn dash(run: f32) -> f32 {
    (run * 1.7).max(6.5)
}
/// Vallas del recinto.
pub const WALL: Vec2 = Vec2::new(11.2, 18.2);

/// Velocidad de una CPU, en m/s.
fn legs(skill: f32) -> f32 {
    mix(2.9, 5.1, skill)
}

/// Lo bien que juega cada CPU. En fácil, la pareja de una persona es algo mejor que los rivales;
/// en difícil, al revés.
pub fn cast(teams: &[usize; 4], human: &[bool; 4], champion: Option<usize>, prowess: f32) -> [f32; 4] {
    std::array::from_fn(|i| {
        let friend = (0..4).any(|k| k != i && human[k] && teams[k] == teams[i]);
        let foe = (0..4).any(|k| human[k] && teams[k] != teams[i]);
        match (friend, foe) {
            _ if champion == Some(i) => CHAMPION,
            (true, false) => mix(0.52, 0.66, prowess),
            (false, true) => (0.32 + (prowess - 0.35) * 1.9).clamp(0.0, 0.92),
            _ => prowess,
        }
    })
}

impl Rally {
    /// `level` va de 0 (fácil) a 1 (difícil) y decide lo que se le perdona a la gente.
    pub fn new(best_of: u8, teams: [usize; 4], first: usize, human: [bool; 4], skill: [f32; 4], level: f32, seed: u64) -> Self {
        let ends = [1.0, -1.0];
        let bodies = std::array::from_fn(|i| {
            let end = ends[teams[i]];
            let lane = if (0..i).any(|k| teams[k] == teams[i]) { -1.0 } else { 1.0 };
            let at = Vec2::new(lane * 1.7 * end, 6.0 * end);
            Body { at, v: Vec2::ZERO, goal: at, route: vec![], hurry: 1.0, run: if human[i] { 5.6 } else { legs(skill[i]) }, skill: skill[i], human: human[i], front: false, lane, rest: 0.0, frozen: 0.0, asleep: false, tall: 1.0, habit: 0.0 }
        });
        let mut r = Self {
            clock: 0.0,
            left: 0.0,
            ball: Ball::default(),
            track: Track::default(),
            launched: 0.0,
            stage: Stage::Walk,
            score: Score::new(best_of),
            teams,
            ends,
            bodies,
            due: None,
            server: first,
            first,
            second: false,
            strokes: 0,
            last: first,
            bounces: 0,
            cord: false,
            touch: [Touchiness::level(level); 4],
            level: [level; 4],
            ground: Surface::HARD,
            luck: Luck::new(seed),
            tally: default(),
            love: [0; 2],
            longest: 0,
            tosses: 0,
            events: vec![],
        };
        r.line_up();
        r
    }

    pub fn end(&self, i: usize) -> f32 {
        self.ends[self.teams[i]]
    }

    pub fn mate(&self, i: usize) -> usize {
        (0..4).find(|k| *k != i && self.teams[*k] == self.teams[i]).expect("van de dos en dos")
    }

    fn pair(&self, team: usize) -> [usize; 2] {
        let mut p = (0..4).filter(|i| self.teams[*i] == team);
        [p.next().expect("dos"), p.next().expect("dos")]
    }

    pub fn receiver(&self) -> usize {
        receiver(&self.teams, self.server, self.score.right_court())
    }

    /// +1 si se saca desde la derecha.
    pub fn side(&self) -> f32 {
        if self.score.right_court() { 1.0 } else { -1.0 }
    }

    /// Alguien coge o suelta su mando a mitad de partido.
    pub fn seat(&mut self, i: usize, human: bool) {
        if self.bodies[i].human != human {
            self.bodies[i].human = human;
            self.bodies[i].run = if human { 5.6 } else { legs(self.bodies[i].skill) };
        }
    }

    /// ¿Lleva la raqueta con el móvil?
    pub fn by_hand(&mut self, i: usize, arm: bool) {
        if self.touch[i].arm != arm {
            self.touch[i] = Touchiness::level(self.level[i]).by_hand(arm);
        }
    }

    /// Quien juega ha llevado la raqueta a un lado del cuerpo: su tenista se coloca para darle por ahí, si
    /// aún llega.
    pub fn prefer(&mut self, i: usize, right: bool) {
        let (end, body) = (self.end(i), &self.bodies[i]);
        let Some(d) = self.due.as_mut().filter(|d| d.plan.who == i && d.armed.is_none() && self.stage == Stage::Live) else { return };
        let (stroke, left) = (d.plan.stroke.on(right), d.when - self.clock);
        let stand = stroke.stand(d.plan.at, end, body.tall);
        if stroke == d.plan.stroke || !SWITCH.contains(&left) || need(body.at.distance(stand), body.run) > left + 0.05 {
            return;
        }
        (d.plan.stroke, d.plan.stand) = (stroke, stand);
        (self.bodies[i].goal, self.bodies[i].hurry) = (stand, 1.2);
    }

    /// Qué golpe le toca a este jugador y cuánto falta, el saque incluido.
    pub fn impact(&self, i: usize) -> Option<(Stroke, f32)> {
        match self.stage {
            Stage::Toss(at) if i == self.server => Some((Stroke::Serve, at + RELEASE + TOSS - self.clock)),
            _ => self.coming(i).map(|c| (c.0, c.2)),
        }
    }

    /// El golpe ya decidido de este jugador: por dónde pasa la bola y cuánto falta. Si ya ha pasado, por
    /// dónde va: aún se le puede dar tarde.
    pub fn coming(&self, i: usize) -> Option<(Stroke, Vec3, f32)> {
        self.due.filter(|d| d.plan.who == i && !d.beaten).map(|d| (d.plan.stroke, self.expected(d.when.max(self.clock), d.plan.stroke, i), d.when - self.clock))
    }

    /// Segundos que faltan para el golpe ideal de este jugador, y los que se le permiten antes.
    pub fn countdown(&self, i: usize) -> Option<(f32, f32)> {
        let ideal = match (self.stage, &self.due) {
            (Stage::Toss(t), _) if i == self.server => t + RELEASE + TOSS,
            (Stage::Live, Some(d)) if d.plan.who == i && d.armed.is_none() => d.when,
            _ => return None,
        } - self.touch[i].lead() + self.bodies[i].habit;
        Some((ideal - self.clock, self.touch[i].early))
    }

    // ------------------------------------------------------------ Colocarse

    /// A cada uno, su sitio para el saque.
    fn line_up(&mut self) {
        self.server = server(&self.teams, self.first, self.score.played());
        let (side, receiver) = (self.side(), self.receiver());
        for i in 0..4 {
            let end = self.end(i);
            let forward = self.bodies[i].skill > 0.5 || !self.bodies[i].human;
            let (right, depth, front) = if i == self.server {
                (side * 1.25, LONG + 0.22, false)
            } else if i == receiver {
                (side * 3.5, LONG + if self.second { -0.4 } else { 0.3 }, false)
            } else if self.teams[i] == self.teams[self.server] {
                (-side * 2.5, if forward { 3.3 } else { 10.8 }, forward)
            } else {
                (-side * 2.4, if forward { 5.6 } else { 10.8 }, forward)
            };
            let b = &mut self.bodies[i];
            (b.goal, b.lane, b.front, b.hurry) = (Vec2::new(right, depth) * end, right.signum(), front, 0.62);
        }
        self.due = None;
        self.strokes = 0;
        self.bounces = 0;
        self.cord = false;
        self.tosses = 0;
    }

    /// Mientras la bola va y viene, quien no la juega cubre su parte.
    fn cover(&mut self) {
        let ball = self.ball.at;
        for i in 0..4 {
            if self.due.is_some_and(|d| d.plan.who == i) {
                continue;
            }
            let end = self.end(i);
            let b = &mut self.bodies[i];
            let depth = if b.front { 3.4 } else { LONG + 0.1 };
            let shade = (ball.x * end * 0.24).clamp(-1.2, 1.2);
            (b.goal, b.hurry) = (Vec2::new(b.lane * 2.5 + shade, depth) * end, 0.85);
        }
    }

    /// Rodean los postes, un equipo por cada lado.
    fn swap_ends(&mut self) {
        self.ends = [self.ends[1], self.ends[0]];
        for i in 0..4 {
            let around = if self.teams[i] == 0 { 1.0 } else { -1.0 } * (POST + 0.9 + if self.bodies[i].lane > 0.0 { 0.0 } else { 0.8 });
            let z = self.bodies[i].at.y.signum();
            self.bodies[i].route = vec![Vec2::new(around, z * 1.6), Vec2::new(around, -z * 1.6)];
        }
        self.line_up();
        self.bodies.iter_mut().for_each(|b| b.hurry = 1.0);
    }

    fn walk(&mut self, dt: f32) {
        let clock = self.clock;
        let reach = self.closing_in();
        for (i, b) in self.bodies.iter_mut().enumerate() {
            if let Some((to, left)) = reach.filter(|r| r.0 == i).map(|r| (r.1, r.2)) {
                // Los últimos pasos, para llegar justo a la vez que la bola.
                let want = ((to - b.at) / left.max(0.03)).clamp_length_max(dash(b.run));
                b.v += (want - b.v).clamp_length_max(90.0 * dt);
                b.at += b.v * dt;
                continue;
            }
            let to = if clock < b.frozen { b.at } else { b.route.first().copied().unwrap_or(b.goal) };
            let d = to - b.at;
            let far = d.length();
            if !b.route.is_empty() && far < 0.5 {
                b.route.remove(0);
                continue;
            }
            // Frena a tiempo: v² = 2·a·d.
            let top = (b.run * b.hurry).min(if b.route.is_empty() { (2.0 * LEGS * 0.8 * far).sqrt() } else { 99.0 });
            let want = d.normalize_or_zero() * if far < 0.02 { 0.0 } else { top };
            let brake = if b.v.length() > b.run { 3.0 } else { 1.6 };
            b.v += (want - b.v).clamp_length_max(LEGS * brake * dt);
            b.at += b.v * dt;
        }
    }

    /// Quien está a punto de golpear, dónde tiene que poner los pies y cuánto le queda. Si una persona
    /// se retrasa, su tenista recula con la bola.
    fn closing_in(&self) -> Option<(usize, Vec2, f32)> {
        let d = self.due.filter(|d| self.stage == Stage::Live && !d.beaten)?;
        let human = self.bodies[d.plan.who].human;
        let when = if d.armed.is_some() { d.when } else { d.when.max(self.clock + SOONEST) };
        let near = d.armed.is_some() || human && when - self.clock < WINDUP;
        near.then(|| (d.plan.who, d.plan.stroke.stand(self.track.at(when - self.launched), self.end(d.plan.who), self.bodies[d.plan.who].tall), when - self.clock))
    }

    /// En el cambio de lado: ¿han pasado ya todos la red?
    pub fn crossed(&self) -> bool {
        self.bodies.iter().all(|b| b.route.is_empty())
    }

    /// Segundos desde el primer golpe pendiente de alguien (o hasta él): para armar el brazo.
    pub fn waiting_for(&self, i: usize) -> Option<(Stroke, f32)> {
        self.due.filter(|d| d.plan.who == i && d.armed.is_none() && !d.beaten).map(|d| (d.plan.stroke, d.when - self.clock))
    }

    /// Aún no se ha jugado nada.
    pub fn unplayed(&self) -> bool {
        self.last == self.first && self.tally.iter().all(|t| t.hits == 0)
    }

    fn in_place(&self) -> bool {
        self.bodies.iter().all(|b| b.route.is_empty() && b.at.distance(b.goal) < 0.25)
    }

    // ------------------------------------------------------------ Golpes

    /// Una persona ha dado un golpe con su mando.
    pub fn swing(&mut self, i: usize, s: &Swing, source: Source) {
        let made = self.clock - s.ago.clamp(0.0, 0.4);
        self.bodies[i].asleep = false;
        if self.clock < self.bodies[i].rest {
            return;
        }
        match self.stage {
            Stage::Ready(since) if i == self.server => {
                if self.clock > since + 0.25 {
                    self.toss();
                }
            }
            Stage::Toss(at) if i == self.server => {
                let late = made - (at + RELEASE + TOSS - self.touch[i].lead() + self.bodies[i].habit);
                // El final del gesto de lanzar no es todavía el golpe.
                if late < -0.75 || self.due.is_some() {
                    return;
                }
                match timing(late, &self.touch[i]) {
                    Some(u) => {
                        self.learn(i, late);
                        let from = self.serve_point();
                        let noise = self.luck.pair();
                        let shot = serve(s, source, u, from, self.end(i), self.side(), self.second, &self.touch[i], noise);
                        self.arm(i, Stroke::Serve, at + RELEASE + TOSS, shot, s.power / 1.3, Some(u));
                    }
                    None => self.air(i, Some(late)),
                }
            }
            Stage::Live => match self.due {
                Some(d) if d.plan.who == i && d.armed.is_none() => {
                    let late = made - (d.when - self.touch[i].lead() + self.bodies[i].habit);
                    match timing(late, &self.patience(&d)) {
                        // Pasa de largo: ni estirándose.
                        Some(_) if self.short(&d) > stretch(d.plan.stroke) => self.air(i, None),
                        Some(u) => {
                            self.learn(i, late);
                            let stretch = (-d.plan.spare * 2.0).clamp(0.0, 1.0);
                            let noise = self.luck.pair() * (1.0 + stretch);
                            let shot = hit(s, source, u, d.plan.stroke, d.plan.at, self.end(i), &self.touch[i], noise);
                            self.arm(i, d.plan.stroke, d.when, shot, s.power / 1.3, Some(u));
                        }
                        None => self.air(i, Some(late)),
                    }
                }
                Some(d) if d.plan.who == i => {}
                _ => self.air(i, None),
            },
            _ => {}
        }
    }

    /// Lo lejos que se va a quedar de su sitio al golpear, aunque se lance a por la bola.
    fn short(&self, d: &Due) -> f32 {
        let (who, b) = (d.plan.who, &self.bodies[d.plan.who]);
        let when = d.when.max(self.clock + SOONEST);
        let stand = d.plan.stroke.stand(self.track.at(when - self.launched), self.end(who), b.tall);
        // Lo que se pierde en arrancar, si no va ya hacia allí.
        let v = b.v.dot((stand - b.at).normalize_or_zero());
        (b.at.distance(stand) - (when - self.clock) * dash(b.run) + (dash(b.run) - v).powi(2) / 180.0).max(0.0)
    }

    /// Lo que se le perdona a una persona con esta bola: a una muy rápida no se le puede dar tarde,
    /// porque ya está a la espalda.
    fn patience(&self, d: &Due) -> Touchiness {
        let t = d.when - self.launched;
        let speed = (self.track.at(t + 0.05) - self.track.at(t)).length() / 0.05;
        let touch = self.touch[d.plan.who];
        Touchiness { late: touch.late.min(touch.lead() - SOONEST + 1.3 / speed.max(1.0)), ..touch }
    }

    /// El juego se acostumbra poco a poco a lo que tarda cada uno.
    fn learn(&mut self, i: usize, late: f32) {
        // Con la raqueta en la mano, lo que tarda la tele se nota entero.
        let arm = self.touch[i].arm;
        let b = &mut self.bodies[i];
        b.habit = (b.habit + late * 0.10).clamp(-0.05, if arm { 0.12 } else { 0.09 });
    }

    fn air(&mut self, i: usize, late: Option<f32>) {
        self.bodies[i].rest = self.clock + self.touch[i].rest;
        self.events.push(News::Air { who: i, late });
    }

    /// Mide a una persona con otro nivel que el de la partida.
    pub fn help(&mut self, i: usize, level: f32) {
        self.level[i] = level;
        self.touch[i] = Touchiness::level(level).by_hand(self.touch[i].arm);
    }

    /// Lo que se espera a que saque una persona.
    pub fn limit(&self) -> f32 {
        if self.bodies[self.server].asleep { 7.0 } else { LIMIT }
    }

    fn serve_point(&self) -> Vec3 {
        Stroke::Serve.contact(self.bodies[self.server].at, self.end(self.server), self.bodies[self.server].tall)
    }

    fn toss(&mut self) {
        self.stage = Stage::Toss(self.clock);
        self.due = None;
        self.events.push(News::Toss(self.server));
    }

    /// El golpe ya está decidido: el brazo arranca y el impacto llega a su hora.
    fn arm(&mut self, who: usize, stroke: Stroke, when: f32, shot: Shot, power: f32, u: Option<f32>) {
        // En un paso justo, para que la bola esté donde se ha dicho.
        let when = self.clock + ((when - self.clock).max(if matches!(stroke, Stroke::Serve | Stroke::Smash) && !(self.touch[who].arm && u.is_some()) { 0.09 } else { SOONEST }) / STEP).ceil() * STEP - STEP * 0.05;
        let at = self.expected(when, stroke, who);
        let plan = self.due.map_or(Plan { who, stroke, t: when - self.launched, at, stand: self.bodies[who].at, spare: 0.0 }, |d| d.plan);
        self.due = Some(Due { plan, when, armed: Some((shot, power, u)), beaten: false });
        self.events.push(News::Strike { who, stroke, when, at });
    }

    /// Dónde estará la bola en ese momento.
    fn expected(&self, when: f32, stroke: Stroke, who: usize) -> Vec3 {
        match self.stage {
            Stage::Toss(t) => {
                let k = when - t - RELEASE;
                let p = stroke.contact(self.bodies[who].at, self.end(who), self.bodies[who].tall);
                Vec3::new(p.x, toss_height(k, p.y).max(1.3), p.z)
            }
            _ => self.track.at(when - self.launched),
        }
    }

    fn launch(&mut self, shot: Shot, power: f32, u: Option<f32>, stroke: Stroke, who: usize) {
        let from = self.ball.at;
        // Un golpe tardío o estirado sale de más atrás; que siga cayendo donde se quería.
        self.ball = shot.launch(from);
        self.track = Track::of(self.ball, &self.ground, 6.0);
        self.launched = self.clock;
        self.stage = Stage::Live;
        self.last = who;
        self.strokes += 1;
        self.longest = self.longest.max(self.strokes);
        self.bounces = 0;
        self.cord = false;
        self.tally[who].hits += 1;
        if u.is_some_and(|u| u.abs() < SWEET) {
            self.tally[who].perfect += 1;
        }
        self.events.push(News::Hit { who, stroke, shot, power, u, at: from, when: self.clock });
        // Quien ha golpeado cerca de la red se queda; si no, vuelve atrás.
        let near = from.z.abs();
        let b = &mut self.bodies[who];
        b.front = near < 5.0 || b.front && near < 8.0;
        self.due = None;
        // Un golpe bueno deja clavado a quien no se lo espera.
        let bite = match (u, stroke) {
            (_, Stroke::Smash) => 0.45,
            (Some(u), Stroke::Serve) => (1.0 - u.abs()) * power.min(1.0) * 0.42,
            (Some(u), _) => (1.0 - u.abs()) * power.min(1.0) * 0.20,
            (None, Stroke::Serve) => 0.12 * self.bodies[who].skill,
            (None, _) => 0.10 * self.bodies[who].skill,
        };
        self.expect(who, bite);
    }

    /// Los de enfrente deciden quién va.
    fn expect(&mut self, hitter: usize, bite: f32) {
        let team = 1 - self.teams[hitter];
        let end = self.ends[team];
        let serve = self.strokes == 1;
        let pair = self.pair(team);
        let receiver = self.receiver();
        let runners: Vec<(usize, Runner)> = pair.iter().filter(|i| !serve || **i == receiver).map(|i| {
            let b = &self.bodies[*i];
            (*i, Runner { at: b.at, run: b.run, react: if b.human { 0.10 } else { mix(0.36, 0.18, b.skill) }, human: b.human, tall: b.tall })
        }).collect();
        // A un saque que se va fuera no se le tira.
        if serve && !self.in_box() {
            return;
        }
        let Some(plan) = plan(&self.track, &runners, end, 0.0, serve) else { return };
        let lane = if plan.stand.x * end >= 0.0 { 1.0 } else { -1.0 };
        for i in pair {
            self.bodies[i].lane = if i == plan.who { lane } else { -lane };
        }
        let beaten = self.luck.unit() < bite * mix(1.0, 0.5, self.bodies[plan.who].skill) + mix(0.08, 0.0, self.bodies[plan.who].skill) && (serve || plan.stand.distance(self.bodies[plan.who].at) > 1.0);
        let b = &mut self.bodies[plan.who];
        let human = b.human;
        // Una persona no maneja las piernas: si va justa, su tenista corre más.
        (b.goal, b.hurry) = (plan.stand, if b.human { 1.0 + (0.1 - plan.spare).clamp(0.0, 0.4) } else { 1.0 });
        if !b.human {
            b.frozen = self.clock + mix(0.36, 0.18, b.skill) + if beaten { 0.9 } else { 0.0 };
        }
        self.due = Some(Due { plan, when: self.clock + plan.t, armed: None, beaten: beaten && !human });
    }

    fn in_box(&self) -> bool {
        self.track.bounces.first().is_some_and(|(_, p)| !self.track.netted && self.good_serve(*p))
    }

    /// ¿Bota en el cuadro de enfrente, en diagonal? Lo que toca la línea es bueno.
    fn good_serve(&self, p: Vec3) -> bool {
        let end = self.end(self.server);
        let across = -p.x * end * self.side();
        p.z * end < 0.0 && p.z.abs() < SERVICE + RADIUS && across > -RADIUS && across < SINGLES + RADIUS
    }

    fn good(&self, p: Vec3, hitter: usize) -> bool {
        p.z * self.end(hitter) < 0.0 && p.z.abs() < LONG + RADIUS && p.x.abs() < HALF + RADIUS
    }

    /// Hace avanzar el golpe pendiente.
    fn strike(&mut self) {
        let Some(d) = self.due else { return };
        let who = d.plan.who;
        let body = &self.bodies[who];
        let left = d.when - self.clock;
        if d.armed.is_none() && !body.human && left < WINDUP {
            // Lo lejos que se va a quedar.
            let end = self.end(who);
            let short = (body.at.distance(d.plan.stand) - body.run * left.max(0.0)).max(0.0);
            if short > 0.75 || d.beaten {
                if left < 0.05 {
                    self.due = None;
                    self.events.push(News::Air { who, late: None });
                }
                return;
            }
            let rivals = self.pair(1 - self.teams[who]).map(|k| (self.bodies[k].at, self.bodies[k].human));
            let scene = Scene { from: d.plan.at, end, stroke: d.plan.stroke, rivals, skill: body.skill, strokes: self.strokes, stretch: (short + (0.1 - d.plan.spare).max(0.0) + (0.95 - d.plan.t).max(0.0) * 0.7).clamp(0.0, 1.0) };
            let shot = think(&scene, &mut self.luck);
            let power = (22.0 / shot.time.max(0.3) / 30.0).clamp(0.3, 1.0);
            self.arm(who, d.plan.stroke, d.when, shot, power, None);
            return;
        }
        let late = -left;
        match d.armed {
            Some((shot, power, u)) if left <= 0.0 => self.launch(shot, power, u, d.plan.stroke, who),
            None if late > 0.0 => {
                // La persona aún puede llegar tarde.
                if late > self.patience(&d).late - self.touch[who].lead() + self.bodies[who].habit + 0.06 {
                    self.due = None;
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ Tiempo

    pub fn advance(&mut self, dt: f32) {
        self.left += dt;
        while self.left >= STEP && self.stage != Stage::Over {
            self.left -= STEP;
            self.tick();
        }
    }

    fn tick(&mut self) {
        self.clock += STEP;
        self.walk(STEP);
        match self.stage {
            Stage::Walk | Stage::Change => {
                self.roll();
                if self.in_place() {
                    self.stage = Stage::Ready(self.clock);
                    self.bodies.iter_mut().for_each(|b| b.v = Vec2::ZERO);
                    self.events.push(News::Set);
                }
            }
            Stage::Ready(since) => {
                let gone = self.clock - since;
                let human = self.bodies[self.server].human;
                if gone > if human { self.limit() } else { 0.75 } {
                    if human {
                        // Nadie contesta: saca el juego, y suave.
                        self.tosses = 2;
                        self.bodies[self.server].asleep = true;
                    }
                    self.toss();
                }
            }
            Stage::Toss(at) => self.serving(self.clock - at),
            Stage::Live => {
                self.fly();
                if self.stage == Stage::Live {
                    self.cover();
                    self.strike();
                }
            }
            Stage::Dead(until) => {
                self.roll();
                if self.clock > until {
                    self.next();
                }
            }
            Stage::Over => {}
        }
    }

    /// La bola ya no cuenta, pero sigue botando.
    fn roll(&mut self) {
        if self.ball.v.length_squared() < 0.01 && self.ball.at.y <= RADIUS + 0.01 {
            return;
        }
        if let Some(Touch::Ground(at, hard)) = self.ball.step(&self.ground)
            && hard > 1.2
        {
            self.events.push(News::Bounce { at, hard: hard * 0.6, good: false });
        }
        self.fence();
        if self.ball.at.y <= RADIUS + 0.02 {
            self.ball.v *= 0.992;
        }
    }

    fn fence(&mut self) {
        let b = &mut self.ball;
        for (p, v, wall) in [(&mut b.at.x, &mut b.v.x, WALL.x), (&mut b.at.z, &mut b.v.z, WALL.y)] {
            if p.abs() > wall && *v * *p > 0.0 {
                *p = wall * p.signum();
                *v *= -0.35;
            }
        }
    }

    fn serving(&mut self, t: f32) {
        let who = self.server;
        let at = self.serve_point();
        self.ball = Ball { at: Vec3::new(at.x, toss_height((t - RELEASE).max(0.0), at.y), at.z), ..default() };
        let auto = !self.bodies[who].human || self.tosses >= 2 && t > 0.6;
        if auto && self.due.is_none() && t > RELEASE + TOSS - 0.38 {
            let end = self.end(who);
            let skill = if self.bodies[who].human { 0.2 } else { self.bodies[who].skill };
            // Si saca solo por una persona, que entre.
            let shot = think_serve(at, end, self.side(), self.second || self.bodies[who].human, skill, &mut self.luck);
            self.arm(who, Stroke::Serve, self.clock - t + RELEASE + TOSS, shot, (0.62 / shot.time).min(1.0), None);
        }
        if let Some(Due { when, armed: Some((shot, power, u)), .. }) = self.due {
            if self.clock >= when {
                self.launch(shot, power, u, Stroke::Serve, who);
            }
        } else if t > RELEASE + TOSS - self.touch[who].lead() + self.touch[who].late + self.bodies[who].habit + 0.08 {
            self.tosses += 1;
            self.stage = Stage::Ready(self.clock - if self.tosses >= 2 { self.limit() - 1.0 } else { 0.0 });
            self.ball.v = Vec3::ZERO;
            self.events.push(News::Caught(who));
        }
    }

    fn fly(&mut self) {
        let touch = self.ball.step(&self.ground);
        self.fence();
        let serve = self.strokes == 1;
        let (team, other) = (self.teams[self.last], 1 - self.teams[self.last]);
        match touch {
            None => {}
            Some(Touch::Cord(p)) => {
                self.cord = true;
                self.events.push(News::Cord(p));
            }
            Some(Touch::Net(p)) => {
                self.events.push(News::Net(p));
                if serve { self.fault() } else { self.point(other, How::Net, self.last) }
            }
            Some(Touch::Ground(at, hard)) => {
                self.bounces += 1;
                let good = if serve && self.bounces == 1 { self.good_serve(at) } else { self.good(at, self.last) };
                self.events.push(News::Bounce { at, hard, good });
                match (self.bounces, good) {
                    (1, false) if serve => self.fault(),
                    (1, false) => self.point(other, How::Out, self.last),
                    (1, true) if serve && self.cord => {
                        self.events.push(News::Let);
                        self.again(1.1);
                    }
                    (1, true) => {}
                    _ => self.point(team, if serve { How::Ace } else { How::Winner }, self.last),
                }
            }
        }
    }

    /// Se repite el saque.
    fn again(&mut self, wait: f32) {
        self.due = None;
        self.stage = Stage::Dead(self.clock + wait);
        self.bodies.iter_mut().for_each(|b| b.goal = b.at);
    }

    fn fault(&mut self) {
        if self.second {
            self.point(1 - self.teams[self.server], How::DoubleFault, self.server);
        } else {
            self.second = true;
            self.events.push(News::Fault);
            self.again(0.9);
        }
    }

    fn point(&mut self, team: usize, how: How, by: usize) {
        let love = self.score.points[1 - team] == 0;
        let won = self.score.point(team);
        if won != Won::Point && love {
            self.love[team] += 1;
        }
        match how {
            How::Ace => self.tally[by].aces += 1,
            How::Winner => self.tally[by].winners += 1,
            _ => self.tally[by].errors += 1,
        }
        self.second = false;
        self.events.push(News::Point { team, how, by, won });
        self.again(if won == Won::Point { 1.7 } else { 2.6 });
    }

    /// Tras un punto: al siguiente, al cambio de lado o al final.
    fn next(&mut self) {
        if self.score.winner().is_some() {
            self.stage = Stage::Over;
            return;
        }
        let new_game = self.score.points == [0; 2] && self.score.played() > 0 && self.strokes > 0 && !self.second && self.server != server(&self.teams, self.first, self.score.played());
        if new_game && self.score.played() % 2 == 1 {
            self.stage = Stage::Change;
            self.events.push(News::Change);
            self.swap_ends();
        } else {
            self.stage = Stage::Walk;
            self.line_up();
        }
    }
}

/// Altura de la bola lanzada, a los `t` segundos de soltarla: a los `TOSS` pasa por la raqueta, que
/// está a `top`.
pub fn toss_height(t: f32, top: f32) -> f32 {
    let v = (top - HAND) / TOSS + 4.905 * TOSS;
    HAND + v * t - 4.905 * t * t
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
        pub seconds: f32,
        pub hows: Vec<(How, usize)>,
    }

    pub fn play(best: u8, human: [bool; 4], skill: [f32; 4], level: f32, hand: Hand, seed: u64) -> Played {
        let people: Vec<usize> = (0..4).filter(|i| human[*i]).collect();
        let teams = teams(&people, None, false);
        let mut r = Rally::new(best, teams, 0, human, skill, level, seed);
        let mut luck = Luck::new(seed + 99);
        let mut go: [Option<f32>; 4] = [None; 4];
        let mut out = (vec![], vec![]);
        while r.stage != Stage::Over && r.clock < 1500.0 {
            r.advance(1.0 / 60.0);
            for e in std::mem::take(&mut r.events) {
                if let News::Point { how, by, .. } = e {
                    out.0.push(r.strokes);
                    out.1.push((how, by));
                }
            }
            for i in people.iter().copied() {
                if matches!(r.stage, Stage::Ready(t) if i == r.server && r.clock > t + 1.0) {
                    r.swing(i, &Swing::new(0.5), Source::Sensors);
                }
                match (r.countdown(i), go[i]) {
                    (Some((left, _)), None) => go[i] = Some(if luck.unit() < hand.lapse { 9.0 } else { r.clock + left + luck.gauss() * hand.sd }),
                    (Some(_), Some(t)) if r.clock >= t => {
                        r.swing(i, &Swing { power: 0.4 + 0.8 * luck.unit(), side: 0.0, lift: luck.both() * 0.7, spin: luck.both() * 0.5, ago: 0.0 }, Source::Sensors);
                        go[i] = Some(f32::MAX);
                    }
                    (None, _) => go[i] = None,
                    _ => {}
                }
            }
        }
        Played { seconds: r.clock, r, rallies: out.0, hows: out.1 }
    }

    const NOBODY: Hand = Hand { sd: 0.0, lapse: 1.0 };

    fn mean(v: impl IntoIterator<Item = f32>) -> f32 {
        let v: Vec<f32> = v.into_iter().collect();
        v.iter().sum::<f32>() / v.len() as f32
    }

    /// Entre CPU de cualquier nivel los puntos duran de cuatro a diez golpes, hay de todo y ningún
    /// peloteo es eterno.
    #[test]
    fn rallies_have_a_sensible_length_at_every_level() {
        for skill in [0.35, 0.62, 0.86, 1.0] {
            let games: Vec<_> = (0..14).map(|s| play(3, [false; 4], [skill; 4], 0.5, NOBODY, s * 7 + 1)).collect();
            assert!(games.iter().all(|g| g.r.score.winner().is_some()));
            let all: Vec<f32> = games.iter().flat_map(|g| g.rallies.iter().map(|n| *n as f32)).collect();
            let count = |how: How| games.iter().flat_map(|g| &g.hows).filter(|h| h.0 == how).count() as f32 / all.len() as f32;
            let hits = mean(all.iter().copied());
            let info = format!("{skill}: {hits:.1} golpes, máx {:.0}, {:.0} s, ganadores {:.2}, fuera {:.2}, red {:.2}, directos {:.2}, dobles {:.2}", all.iter().fold(0.0f32, |a, b| a.max(*b)), mean(games.iter().map(|g| g.seconds)), count(How::Winner), count(How::Out), count(How::Net), count(How::Ace), count(How::DoubleFault));
            println!("{info}");
            assert!((4.0..10.0).contains(&hits), "{info}");
            assert!(all.iter().all(|n| *n < 60.0) && count(How::Winner) > 0.12 && count(How::DoubleFault) < 0.12 && count(How::Ace) < 0.2, "{info}");
        }
    }

    /// Con todo el mundo de cañas, el partido sigue y se acaba.
    #[test]
    fn nobody_can_stop_a_match() {
        let mut r = Rally::new(3, [0, 0, 1, 1], 0, [true; 4], [0.5; 4], 0.0, 5);
        let mut last = 0.0f32;
        let mut points = 0;
        while r.stage != Stage::Over {
            r.advance(0.1);
            for e in std::mem::take(&mut r.events) {
                if let News::Point { .. } = e {
                    assert!(r.clock - last < 50.0, "un punto de {} s", r.clock - last);
                    (last, points) = (r.clock, points + 1);
                }
            }
        }
        assert!(points >= 8 && r.clock < 450.0, "{points} puntos en {} s", r.clock);
    }

    /// Quien lanza la bola y no le da puede repetir; y un golpe a destiempo se ve.
    #[test]
    fn a_missed_toss_comes_back() {
        let mut r = Rally::new(1, [0, 0, 1, 1], 0, [true; 4], [0.5; 4], 0.0, 5);
        let mut seen = vec![];
        let mut swings = 0;
        for _ in 0..60 * 12 {
            r.advance(1.0 / 60.0);
            if matches!(r.stage, Stage::Ready(t) if r.clock > t + 0.5) {
                r.swing(0, &Swing::new(0.6), Source::Touch);
            }
            if matches!(r.stage, Stage::Toss(t) if r.clock > t + 0.65 && swings == 0) {
                r.swing(0, &Swing::new(0.6), Source::Touch);
                swings = 1;
            }
            seen.append(&mut r.events);
        }
        let first = |f: fn(&News) -> bool| seen.iter().position(f).expect("tenía que pasar");
        assert!(first(|e| matches!(e, News::Toss(0))) < first(|e| matches!(e, News::Air { who: 0, late: Some(l) } if *l < 0.0)));
        assert!(first(|e| matches!(e, News::Air { .. })) < first(|e| matches!(e, News::Caught(0))));
        assert!(seen.iter().any(|e| matches!(e, News::Hit { who: 0, stroke: Stroke::Serve, .. })), "a la tercera saca solo");
    }

    /// Cuántos partidos gana una persona sola, con su pareja y sus rivales de CPU.
    fn wins(cpu: f32, champion: bool, level: f32, hand: Hand) -> f32 {
        let n = 24;
        (0..n).filter(|s| play(3, [true, false, false, false], cast(&[0, 0, 1, 1], &[true, false, false, false], champion.then_some(2), cpu), level, hand, s * 13 + 5).r.score.winner() == Some(0)).count() as f32 / n as f32
    }

    #[test]
    #[ignore]
    fn who_makes_the_points() {
        for (name, cpu, champion, level, sd, lapse) in [("niño fácil", 0.35, false, 0.0, 0.15, 0.08), ("bueno medio", 0.62, false, 0.5, 0.09, 0.02), ("bueno difícil", 0.86, false, 1.0, 0.09, 0.02), ("campeón", 0.86, true, 1.0, 0.09, 0.02), ("regular medio", 0.62, false, 0.5, 0.12, 0.05)] {
            let mut t = [Tally::default(); 4];
            let (mut points, mut hits, mut secs, mut won) = (0, 0, 0.0, 0);
            for s in 0..24 {
                let g = play(3, [true, false, false, false], cast(&[0, 0, 1, 1], &[true, false, false, false], champion.then_some(2), cpu), level, Hand { sd, lapse }, s * 13 + 5);
                points += g.rallies.len();
                hits += g.rallies.iter().sum::<u32>();
                secs += g.seconds / 24.0;
                won += usize::from(g.r.score.winner() == Some(0));
                for i in 0..4 {
                    let a = g.r.tally[i];
                    t[i] = Tally { hits: t[i].hits + a.hits, aces: t[i].aces + a.aces, winners: t[i].winners + a.winners, errors: t[i].errors + a.errors, perfect: t[i].perfect + a.perfect };
                }
            }
            println!("{name}: gana {won}/24, {points} puntos, {:.1} golpes, {secs:.0} s", hits as f32 / points as f32);
            t.iter().for_each(|t| println!("   {t:?}"));
        }
    }

    #[test]
    fn a_child_wins_on_easy_and_the_champion_is_hard() {
        let (child, good) = (Hand { sd: 0.15, lapse: 0.08 }, Hand { sd: 0.09, lapse: 0.02 });
        let (easy, medium, hard, champion) = (wins(0.35, false, 0.0, child), wins(0.62, false, 0.5, good), wins(0.86, false, 1.0, good), wins(0.86, true, 1.0, good));
        println!("fácil {easy:.2}, medio {medium:.2}, difícil {hard:.2}, campeón {champion:.2}; niño en difícil {:.2}", wins(0.86, false, 1.0, child));
        assert!(easy > 0.6, "{easy}");
        assert!((0.35..0.95).contains(&medium) && hard <= medium + 0.1 && champion <= hard + 0.1 && (0.02..0.6).contains(&champion), "{medium} {hard} {champion}");
    }
}
