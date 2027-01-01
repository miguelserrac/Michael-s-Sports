//! El tres contra tres sin escena: seis jugadores a un aro que se desmarcan, defienden, se ayudan y
//! van al rebote. Las personas ponen el pase, el regate, el tiro, el robo y el tapón; de moverse
//! se encarga el juego.

use bevy::prelude::*;

use super::feel::{self, Aid, Shot, Verdict};
use super::physics::{Ball, HALF, HOOP, Touch};
use crate::motion::Swing;

/// Lo que dura un partido, lo que dura un ataque y con cuántos segundos se avisa.
pub const MATCH: f32 = 180.0;
pub const ATTACK: f32 = 12.0;
/// Radio del triple.
pub const THREE: f32 = 6.75;
/// Hasta dónde llega un mate y un tiro a tablero de cerca.
pub const DUNK: f32 = 2.1;
/// Puntos del rival con los que ganar cuenta como «Candado».
pub const LOCK: u32 = 12;
const STEP: f32 = 1.0 / 60.0;
/// Del gesto a la suelta del balón.
pub const RISE: f32 = 0.38;
const SLAM: f32 = 0.42;

fn hoop() -> Vec2 {
    HOOP.xz()
}

/// Un sitio alrededor del aro: grados desde el centro y metros.
fn around(deg: f32, r: f32) -> Vec2 {
    let a = deg.to_radians();
    hoop() + Vec2::new(a.sin(), a.cos()) * r
}

/// Lo que está haciendo alguien con el cuerpo entero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Doing {
    Free,
    /// Tira: lo que falta para soltarla.
    Shoot(f32, Shot),
    /// Va para arriba a dejarla o a machacarla.
    Slam(f32, bool),
    /// Salta a taponar o al rebote: lo que lleva en el aire.
    Jump(f32),
    /// Mete la mano.
    Reach(f32),
    /// Se ha pasado de frenada: lo que le queda.
    Beaten(f32),
    /// Sale disparado con el balón.
    Burst(f32, Vec2),
}

#[derive(Clone, Debug)]
pub struct Body {
    pub at: Vec2,
    pub v: Vec2,
    pub team: usize,
    pub human: bool,
    /// Lo bien que juega si es la CPU, y lo que se le perdona si es una persona.
    pub form: f32,
    pub doing: Doing,
    /// Segundos hasta poder volver a robar, saltar o regatear.
    pub wait: f32,
    /// Su sitio en ataque, y hasta cuándo dura un corte hacia el aro.
    spot: usize,
    cut: f32,
    /// La fuerza a la que el juego se ha acostumbrado.
    usual: f32,
}

impl Body {
    pub fn far(&self) -> f32 {
        self.at.distance(hoop())
    }

    pub fn free(&self) -> bool {
        self.doing == Doing::Free
    }
}

#[derive(Clone, Debug)]
pub enum Held {
    By(usize),
    /// De quién, a quién, lo que lleva, lo que dura, y de dónde a dónde.
    Pass { from: usize, to: usize, t: f32, time: f32, a: Vec2, b: Vec2 },
    /// Tiro en el aire: de quién y lo que vale.
    Shot { by: usize, worth: u32, ball: Ball, t: f32 },
    Loose(Ball),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Saca el equipo desde arriba: lo que falta.
    Check(f32),
    Live,
    /// Canasta o fuera: lo que queda hasta sacar.
    Dead(f32),
    Over,
}

/// Lo que acaba de pasar, para contarlo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Pass { from: usize, to: usize },
    Caught(usize),
    /// Sale del regate. `won`: ha dejado atrás a quien le defendía.
    Dribble { by: usize, won: bool },
    Windup { by: usize, verdict: Option<Verdict>, slam: Option<bool>, hard: f32 },
    Release(usize),
    Jump(usize),
    Reach(usize),
    Steal { by: usize, from: usize },
    Block { by: usize, from: usize },
    Rebound(usize),
    Touch(Touch, Vec3),
    Score { by: usize, worth: u32, slam: Option<bool> },
    /// Se le ha acabado la posesión, o se ha ido fuera.
    Turnover { team: usize, clock: bool },
    /// Fin del tiempo con empate: gana la siguiente.
    Golden,
    End,
}

#[derive(Clone, Debug)]
pub struct Street {
    pub bodies: [Body; 6],
    pub held: Held,
    pub stage: Stage,
    /// Equipo que ataca.
    pub ours: usize,
    /// Hay que sacarla del arco antes de tirar.
    pub clear: bool,
    pub score: [u32; 2],
    pub clock: f32,
    pub attack: f32,
    pub golden: bool,
    pub news: Vec<News>,
    /// Segundos que la lleva quien la lleva, y hasta que la CPU vuelva a pensar.
    pub keep: f32,
    think: f32,
    pub aid: [Aid; 6],
    left: f32,
    pub time: f32,
    shuffle: f32,
}

/// Sitios de ataque: arriba, los dos lados y las dos esquinas.
const SPOTS: [(f32, f32); 5] = [(0.0, 7.6), (-48.0, 7.3), (48.0, 7.3), (-82.0, 6.95), (82.0, 6.95)];

fn dice() -> f32 {
    rand::random()
}

impl Street {
    pub fn new(teams: [usize; 6], human: [bool; 6], form: [f32; 6], aid: Aid) -> Self {
        let mut seen = [0; 2];
        let bodies = std::array::from_fn(|i| {
            let k = seen[teams[i]];
            seen[teams[i]] += 1;
            Body { at: Vec2::ZERO, v: Vec2::ZERO, team: teams[i], human: human[i], form: form[i], doing: Doing::Free, wait: 0.0, spot: k, cut: 0.0, usual: feel::RIGHT }
        });
        let mut s = Self { bodies, held: Held::By(0), stage: Stage::Dead(0.0), ours: 0, clear: true, score: [0; 2], clock: MATCH, attack: ATTACK, golden: false, news: vec![], keep: 0.0, think: 0.5, aid: [aid; 6], left: 0.0, time: 0.0, shuffle: 2.0 };
        s.line_up(usize::from(dice() < 0.5), 1.2);
        s.place();
        s
    }

    pub fn holder(&self) -> Option<usize> {
        if let Held::By(i) = self.held { Some(i) } else { None }
    }

    pub fn mates(&self, i: usize) -> [usize; 2] {
        let mut it = (0..6).filter(|j| *j != i && self.bodies[*j].team == self.bodies[i].team);
        [it.next().unwrap_or(i), it.next().unwrap_or(i)]
    }

    fn rivals(&self, team: usize) -> impl Iterator<Item = usize> + '_ {
        (0..6).filter(move |j| self.bodies[*j].team != team)
    }

    /// Metros hasta el rival más cercano, y quién es.
    pub fn nearest_rival(&self, i: usize) -> (usize, f32) {
        self.rivals(self.bodies[i].team).map(|j| (j, self.bodies[j].at.distance(self.bodies[i].at))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((i, 99.0))
    }

    /// Lo que molesta la defensa a quien tire desde ahí ahora mismo, de 0 a 1.
    pub fn cover(&self, i: usize) -> f32 {
        let me = &self.bodies[i];
        let to = (hoop() - me.at).normalize_or_zero();
        self.rivals(me.team).map(|j| {
            let b = &self.bodies[j];
            let d = b.at - me.at;
            // Molesta más quien está delante y quien salta.
            let front = 0.55 + 0.45 * d.normalize_or_zero().dot(to).max(0.0);
            let up = if matches!(b.doing, Doing::Jump(_)) { 1.25 } else if matches!(b.doing, Doing::Beaten(_)) { 0.3 } else { 1.0 };
            ((2.3 - d.length()) / 1.5).clamp(0.0, 1.0) * front * up
        }).fold(0.0, f32::max).min(1.0)
    }

    /// ¿Puede tirar ya? Quien roba o coge un rebote en su aro tiene que salir del arco.
    pub fn may_shoot(&self, i: usize) -> bool {
        self.stage == Stage::Live && self.holder() == Some(i) && self.bodies[i].free() && !self.clear
    }

    /// Cada equipo a su sitio, con el balón en manos de quien saca.
    fn line_up(&mut self, team: usize, wait: f32) {
        self.ours = team;
        self.stage = Stage::Check(wait);
        self.attack = ATTACK;
        self.clear = false;
        self.keep = 0.0;
        self.think = 0.5;
        let mut spots = [0, 1, 2];
        spots.rotate_left((dice() * 3.0) as usize % 3);
        let mut k = 0;
        for b in &mut self.bodies {
            (b.doing, b.wait, b.cut) = (Doing::Free, 0.4, 0.0);
            if b.team == team {
                b.spot = spots[k % 3];
                k += 1;
            }
        }
        let who = (0..6).find(|i| self.bodies[*i].team == team && self.bodies[*i].spot == 0).unwrap_or(0);
        self.held = Held::By(who);
    }

    /// Coloca a todos de golpe: solo al empezar.
    fn place(&mut self) {
        for i in 0..6 {
            self.bodies[i].at = self.want(i);
        }
    }

    /// A quién defiende cada uno: su pareja en la lista del otro equipo.
    pub fn man(&self, i: usize) -> usize {
        let t = self.bodies[i].team;
        let k = (0..i).filter(|j| self.bodies[*j].team == t).count();
        self.rivals(t).nth(k).unwrap_or(i)
    }

    /// Adónde quiere ir cada uno.
    fn want(&self, i: usize) -> Vec2 {
        let me = &self.bodies[i];
        let hoop = hoop();
        match &self.held {
            // Al rebote y a por el balón suelto.
            Held::Shot { by, ball, t, .. } => {
                if *by == i && *t < 0.7 {
                    return me.at;
                }
                let d = (me.at - hoop).normalize_or(Vec2::Y);
                let slot = if me.team == self.bodies[*by].team { 2.6 } else { 1.7 };
                if ball.v.y < 0.0 && ball.at.y < HOOP.y + 0.6 && *t > 0.6 { self.landing(ball) + d * 0.25 } else { hoop + d * slot }
            }
            Held::Loose(ball) => {
                // Van los dos más cercanos de cada equipo; el otro guarda el sitio.
                let to = self.landing(ball);
                let rank = (0..6).filter(|j| self.bodies[*j].team == me.team && self.bodies[*j].at.distance(to) < me.at.distance(to)).count();
                if rank == 0 { to } else { me.at.lerp(around(if me.at.x < 0.0 { -40.0 } else { 40.0 }, 5.0), 0.3) }
            }
            Held::Pass { to, b, .. } if *to == i => *b,
            _ if me.team == self.ours => self.attack_spot(i),
            _ => self.guard(i),
        }
    }

    /// Dónde va a caer un balón, a la altura de las manos.
    fn landing(&self, b: &Ball) -> Vec2 {
        let h = (b.at.y - 1.4).max(0.0);
        let t = (b.v.y + (b.v.y * b.v.y + 2.0 * 9.81 * h).max(0.0).sqrt()) / 9.81;
        let p = b.at.xz() + b.v.xz() * t.min(1.2);
        Vec2::new(p.x.clamp(-HALF.x + 0.4, HALF.x - 0.4), p.y.clamp(-HALF.y + 0.4, 0.5))
    }

    fn attack_spot(&self, i: usize) -> Vec2 {
        let me = &self.bodies[i];
        if self.holder() == Some(i) {
            if self.clear {
                // A sacarla del arco por el lado más cercano.
                let d = (me.at - hoop()).normalize_or(Vec2::Y);
                return hoop() + Vec2::new(d.x, d.y.max(0.25)).normalize() * (THREE + 0.9);
            }
            if let Doing::Burst(_, to) = me.doing {
                return to;
            }
            // Amenaza cerca de su sitio, moviéndose un poco.
            let (deg, r) = SPOTS[me.spot];
            let sway = (self.time * 1.3 + i as f32).sin() * 7.0;
            let close = if me.human { 0.0 } else { 0.4 };
            return around(deg + sway, if self.keep > 1.2 && me.far() < 5.0 { me.far() } else { r - close });
        }
        if me.cut > 0.0 {
            // Corta por delante del aro y sale por el otro lado.
            let side = SPOTS[me.spot].0.signum() * if me.cut > 0.9 { 1.0 } else { -1.0 };
            return around(28.0 * side, if me.cut > 0.9 { 2.4 } else { 3.4 });
        }
        let (deg, r) = SPOTS[me.spot];
        around(deg + (self.time * 0.9 + i as f32 * 2.0).sin() * 5.0, r)
    }

    /// Defensa: entre su pareja y el aro; de lejos del balón, se ayuda más.
    fn guard(&self, i: usize) -> Vec2 {
        let man = self.man(i);
        let m = &self.bodies[man];
        let to = (hoop() - m.at).normalize_or(Vec2::NEG_Y);
        let ball = self.ball_spot();
        let hot = self.holder() == Some(man) || matches!(self.held, Held::Pass { to, .. } if to == man);
        if hot {
            // Encima, más cerca cuanto mejor defiende.
            let gap = if m.far() < 3.0 { 0.75 } else { 1.30 - 0.35 * self.bodies[i].form };
            return m.at + to * gap;
        }
        // Si a un compañero le han dejado atrás, el más cercano al aro sale a tapar.
        if let Some(h) = self.holder() {
            let first = (0..6).find(|j| self.bodies[*j].team != self.bodies[h].team && self.man(*j) == h);
            let past = first.is_some_and(|f| self.bodies[f].far() > self.bodies[h].far() + 0.15 || matches!(self.bodies[f].doing, Doing::Beaten(_)));
            let helper = (0..6).filter(|j| self.bodies[*j].team == self.bodies[i].team && Some(*j) != first).min_by(|a, b| self.bodies[*a].far().total_cmp(&self.bodies[*b].far()));
            if past && helper == Some(i) && self.bodies[h].far() < 5.6 {
                return self.bodies[h].at.lerp(hoop(), 0.42);
            }
        }
        let sag = 0.16 + 0.12 * self.bodies[i].form;
        (m.at + to * 1.1).lerp(ball.lerp(hoop(), 0.45), sag)
    }

    /// Sobre qué punto del suelo está el balón.
    pub fn ball_spot(&self) -> Vec2 {
        match &self.held {
            Held::By(i) => self.bodies[*i].at,
            Held::Pass { t, time, a, b, .. } => a.lerp(*b, (t / time).clamp(0.0, 1.0)),
            Held::Shot { ball, .. } | Held::Loose(ball) => ball.at.xz(),
        }
    }

    // ------------------------------------------------------------ Lo que hace la gente

    /// Tira hacia arriba con el botón: tiro, bandeja o mate.
    pub fn shoot(&mut self, i: usize, g: &Swing) -> bool {
        if !self.may_shoot(i) {
            return false;
        }
        let hard = self.cover(i);
        let me = &self.bodies[i];
        if me.far() < DUNK {
            self.rise(i, g.power > 0.62, hard);
            return true;
        }
        // De cerca el tiro perdona más.
        let near = 1.0 + 0.6 * (1.0 - (me.far() / THREE).min(1.0));
        let aid = Aid { slack: self.aid[i].slack * near, lane: self.aid[i].lane * near, ..self.aid[i] };
        let shot = feel::read(g, me.usual, hard, aid, &mut |sd| crate::play::gauss(0.0, sd));
        self.bodies[i].usual = feel::settle(me.usual, g.power, self.aid[i]);
        self.bodies[i].doing = Doing::Shoot(RISE, shot);
        self.news.push(News::Windup { by: i, verdict: Some(shot.verdict), slam: None, hard });
        true
    }

    fn rise(&mut self, i: usize, dunk: bool, hard: f32) {
        self.bodies[i].doing = Doing::Slam(SLAM, dunk);
        self.news.push(News::Windup { by: i, verdict: None, slam: Some(dunk), hard });
    }

    /// Gesto sin botón. Con balón: a un lado pasa, hacia abajo regatea. Sin él, en defensa: hacia
    /// arriba tapona y lo demás roba; en ataque, pide el balón.
    pub fn swing(&mut self, i: usize, g: &Swing) {
        if self.stage != Stage::Live || !self.bodies[i].free() {
            return;
        }
        if self.holder() == Some(i) {
            if g.side.abs() > 0.45 && g.side.abs() > -g.lift {
                // Al compañero de ese lado, visto desde la cámara; si no hay, al que haya.
                let x = |j: usize| (self.bodies[j].at.x - self.bodies[i].at.x) * g.side.signum();
                let [a, b] = self.mates(i);
                self.pass(i, if x(a) >= x(b) { a } else { b });
            } else {
                self.dribble(i, g.side);
            }
        } else if matches!(self.held, Held::Shot { .. } | Held::Loose(_)) || self.bodies[i].team != self.ours && g.lift > 0.35 {
            self.jump(i);
        } else if self.bodies[i].team != self.ours {
            self.reach(i);
        } else if let Some(h) = self.holder().filter(|h| !self.bodies[*h].human && self.bodies[*h].free() && self.keep > 0.25) {
            self.pass(h, i);
        }
    }

    pub fn pass(&mut self, i: usize, to: usize) {
        if self.holder() != Some(i) || !self.bodies[i].free() || i == to {
            return;
        }
        let a = self.bodies[i].at;
        // Un poco por delante de quien corre.
        let time = (a.distance(self.bodies[to].at) / 11.5).clamp(0.22, 0.9);
        let b = (self.bodies[to].at + self.bodies[to].v * time * 0.7).clamp(Vec2::new(-HALF.x + 0.35, -HALF.y + 0.5), Vec2::new(HALF.x - 0.35, 0.0));
        self.held = Held::Pass { from: i, to, t: 0.0, time, a, b };
        self.bodies[to].cut = 0.0;
        self.news.push(News::Pass { from: i, to });
    }

    /// Cambio de ritmo: si sale bien, deja atrás a quien defiende.
    pub fn dribble(&mut self, i: usize, side: f32) {
        if self.holder() != Some(i) || self.bodies[i].wait > 0.0 || !self.bodies[i].free() {
            return;
        }
        let me = &self.bodies[i];
        let (d, gap) = self.nearest_rival(i);
        let to = (hoop() - me.at).normalize_or(Vec2::NEG_Y);
        let right = Vec2::new(-to.y, to.x);
        // Por el lado que pide, o por el que deja libre la defensa.
        let s = if side.abs() > 0.2 { side.signum() * right.x.signum() } else if (self.bodies[d].at - me.at).dot(right) > 0.0 { -1.0 } else { 1.0 };
        let skill = if me.human { 0.66 } else { 0.38 + 0.30 * me.form };
        let won = gap > 2.2 || dice() < skill - 0.26 * (self.bodies[d].form - 0.5);
        let far = me.far();
        let goal = hoop() - to * (far - 4.0).max(1.2) + right * s * 0.9 * (far / 6.0).min(1.0);
        self.bodies[i].doing = Doing::Burst(if won { 1.15 } else { 0.55 }, goal);
        self.bodies[i].wait = if won { 1.5 } else { 1.1 };
        if won && gap < 2.2 {
            self.bodies[d].doing = Doing::Beaten(0.65);
        }
        self.news.push(News::Dribble { by: i, won });
    }

    pub fn jump(&mut self, i: usize) {
        if self.bodies[i].wait > 0.0 || !self.bodies[i].free() {
            return;
        }
        self.bodies[i].doing = Doing::Jump(0.0);
        self.bodies[i].wait = 1.1;
        self.news.push(News::Jump(i));
    }

    /// Mete la mano: o la roba, o se queda vendido.
    pub fn reach(&mut self, i: usize) {
        if self.bodies[i].wait > 0.0 || !self.bodies[i].free() {
            return;
        }
        self.bodies[i].doing = Doing::Reach(0.30);
        self.bodies[i].wait = 1.3;
        self.news.push(News::Reach(i));
        let Some(h) = self.holder().filter(|h| self.bodies[*h].team != self.bodies[i].team) else { return };
        let (me, him) = (&self.bodies[i], &self.bodies[h]);
        let d = me.at.distance(him.at);
        if d > 1.9 || !matches!(him.doing, Doing::Free | Doing::Burst(..)) {
            return;
        }
        let skill = if me.human { 0.40 } else { 0.10 + 0.22 * me.form };
        // Más fácil si acaba de regatear mal o la lleva mucho rato.
        let loose = if matches!(him.doing, Doing::Burst(..)) { 0.10 } else { 0.04 * self.keep.min(4.0) };
        if dice() < skill + loose - 0.18 * him.form + 0.10 * (1.4 - d) {
            self.news.push(News::Steal { by: i, from: h });
            self.bodies[h].doing = Doing::Beaten(0.5);
            self.gain(i);
        } else {
            self.bodies[i].doing = Doing::Beaten(0.55);
        }
    }

    /// Alguien se hace con el balón.
    fn gain(&mut self, i: usize) {
        let team = self.bodies[i].team;
        if team != self.ours {
            // Cambia la posesión: hay que sacarla del arco.
            (self.ours, self.attack, self.clear) = (team, ATTACK, self.bodies[i].far() < THREE);
            self.spread(i);
        }
        self.held = Held::By(i);
        (self.keep, self.think) = (0.0, 0.35);
        if !matches!(self.bodies[i].doing, Doing::Jump(_)) {
            self.bodies[i].doing = Doing::Free;
        }
    }

    /// Reparte los sitios de ataque: cada uno, al que le pilla más cerca.
    fn spread(&mut self, holder: usize) {
        let team = self.bodies[holder].team;
        let mut free = [true; 5];
        let order: Vec<usize> = std::iter::once(holder).chain(self.mates(holder)).collect();
        for i in order {
            let at = self.bodies[i].at;
            let best = (0..5).filter(|k| free[*k]).min_by(|a, b| around(SPOTS[*a].0, SPOTS[*a].1).distance(at).total_cmp(&around(SPOTS[*b].0, SPOTS[*b].1).distance(at))).unwrap_or(0);
            // Los dos sitios de un mismo lado están pegados: con uno basta.
            free[best] = false;
            if let Some(twin) = [None, Some(3), Some(4), Some(1), Some(2)][best] {
                free[twin] = false;
            }
            self.bodies[i].spot = best;
        }
        debug_assert!(self.bodies[holder].team == team);
    }

    // ------------------------------------------------------------ La CPU

    fn robot(&mut self, i: usize) {
        let me = &self.bodies[i];
        let (form, far) = (me.form, me.far());
        let cover = self.cover(i);
        let rush = self.attack < 2.6 || self.clock < 2.0;
        // Lo que espera sacar de tirar ya, frente a lo que suele sacar su equipo.
        let sure = |far: f32, cover: f32| {
            let open = 0.32 + 0.48 * form + (1.0 - far / THREE).max(0.0) * 0.30;
            let shut = 0.16 + 0.17 * form + (1.0 - far / THREE).max(0.0) * 0.20;
            (open + (shut - open) * cover) * if far > THREE { 3.0 } else { 2.0 }
        };
        if far < DUNK && cover < 0.95 || far < 1.3 {
            return self.rise(i, dice() < 0.25 + 0.55 * form && cover < 0.6, cover);
        }
        // Con el camino libre, hasta dentro.
        if far < 5.4 && cover < 0.45 && self.bodies[i].wait < 0.9 && dice() < 0.35 + 0.4 * form {
            self.bodies[i].doing = Doing::Burst(0.9, hoop() + (self.bodies[i].at - hoop()).normalize_or(Vec2::Y) * 1.2);
            return;
        }
        let value = sure(far, cover);
        let patience = (self.attack / ATTACK).clamp(0.0, 1.0);
        let bar = 0.95 + 0.75 * form * patience;
        if rush || value > bar && dice() < 0.35 + 0.5 * form {
            let shot = feel::robot(form, cover, &mut |sd| crate::play::gauss(0.0, sd));
            self.bodies[i].doing = Doing::Shoot(RISE, shot);
            self.news.push(News::Windup { by: i, verdict: None, slam: None, hard: cover });
            return;
        }
        // Un compañero solo, o que corta: pase, si no hay nadie en medio. A las personas, antes.
        let best = self.mates(i).into_iter().filter(|j| self.lane(i, *j) > 0.75).map(|j| {
            let b = &self.bodies[j];
            (j, sure(b.far(), self.cover(j)) + if b.human { 0.35 } else { 0.0 } + if b.cut > 0.9 { 0.3 } else { 0.0 })
        }).max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((j, v)) = best && self.keep > 0.7 && (v > value + 0.30 || self.keep > 2.8) && dice() < 0.18 + 0.20 * form {
            return self.pass(i, j);
        }
        if cover > 0.2 && self.keep > 0.6 && dice() < 0.20 + 0.20 * form {
            self.dribble(i, 0.0);
        }
    }

    /// Lo despejado que está un pase: metros al rival más cercano a su línea.
    pub fn lane(&self, i: usize, j: usize) -> f32 {
        let (a, b) = (self.bodies[i].at, self.bodies[j].at);
        self.rivals(self.bodies[i].team).map(|k| {
            let p = self.bodies[k].at;
            let u = ((p - a).dot(b - a) / (b - a).length_squared().max(0.01)).clamp(0.12, 0.92);
            p.distance(a.lerp(b, u))
        }).fold(9.0, f32::min)
    }

    // ------------------------------------------------------------ El reloj y la física

    pub fn advance(&mut self, dt: f32) {
        self.left += dt.min(0.25);
        while self.left >= STEP {
            self.left -= STEP;
            self.tick(STEP);
        }
    }

    fn tick(&mut self, dt: f32) {
        self.time += dt;
        match self.stage {
            Stage::Over => {}
            Stage::Check(t) => self.stage = if t > dt { Stage::Check(t - dt) } else { Stage::Live },
            Stage::Dead(t) if t > dt => self.stage = Stage::Dead(t - dt),
            Stage::Dead(_) => {
                if self.done() {
                    self.stage = Stage::Over;
                    self.news.push(News::End);
                } else {
                    self.line_up(self.ours, 1.0);
                }
            }
            Stage::Live => {
                if !self.golden {
                    self.clock = (self.clock - dt).max(0.0);
                }
                if matches!(self.held, Held::By(_) | Held::Pass { .. }) {
                    self.attack -= dt;
                    self.keep += dt;
                }
                self.rules();
                self.minds(dt);
            }
        }
        self.walk(dt);
        self.carry(dt);
    }

    /// ¿Se ha acabado el partido?
    fn done(&self) -> bool {
        (self.clock <= 0.0 || self.golden) && self.score[0] != self.score[1]
    }

    fn rules(&mut self) {
        // El último tiro vale si ya había salido de la mano.
        let flying = matches!(self.held, Held::Shot { .. }) || self.holder().is_some_and(|h| matches!(self.bodies[h].doing, Doing::Shoot(..) | Doing::Slam(..)));
        if self.clock <= 0.0 && !flying && !self.golden {
            if self.score[0] == self.score[1] {
                self.golden = true;
                self.news.push(News::Golden);
                let next = 1 - self.ours;
                self.dead(next, 1.6);
            } else {
                self.stage = Stage::Over;
                self.news.push(News::End);
            }
            return;
        }
        if self.attack <= 0.0 && !flying {
            self.news.push(News::Turnover { team: self.ours, clock: true });
            let next = 1 - self.ours;
            self.dead(next, 1.1);
        }
        if self.clear && let Some(h) = self.holder() && self.bodies[h].far() > THREE + 0.25 {
            self.clear = false;
            self.spread(h);
        }
    }

    /// Se para el juego y saca `team`.
    fn dead(&mut self, team: usize, wait: f32) {
        self.ours = team;
        self.stage = Stage::Dead(wait);
    }

    /// Lo que deciden las CPU, y lo que hacen solas las personas si se les acaba el tiempo.
    fn minds(&mut self, dt: f32) {
        self.shuffle -= dt;
        if let Some(h) = self.holder() {
            self.think -= dt;
            let me = &self.bodies[h];
            let free = matches!(me.doing, Doing::Free) || matches!(me.doing, Doing::Burst(t, _) if t < 0.5 || me.far() < DUNK);
            if free && !self.clear && self.think <= 0.0 {
                self.think = 0.30 - 0.10 * me.form;
                if !me.human {
                    self.bodies[h].doing = if matches!(me.doing, Doing::Burst(..)) && me.far() > DUNK { me.doing } else { Doing::Free };
                    if self.bodies[h].free() || self.bodies[h].far() < DUNK + 0.5 {
                        self.bodies[h].doing = Doing::Free;
                        self.robot(h);
                    }
                } else if self.attack < 1.2 {
                    // Se acaba la posesión: tira sola, flojito.
                    self.bodies[h].doing = Doing::Free;
                    let shot = feel::robot(0.2, self.cover(h), &mut |sd| crate::play::gauss(0.0, sd));
                    if self.bodies[h].far() < DUNK {
                        self.rise(h, false, self.cover(h));
                    } else {
                        self.bodies[h].doing = Doing::Shoot(RISE, shot);
                        self.news.push(News::Windup { by: h, verdict: None, slam: None, hard: self.cover(h) });
                    }
                }
            }
        }
        // Cada poco, un compañero corta hacia el aro o cambian de sitio.
        if self.shuffle <= 0.0 && let Some(h) = self.holder().filter(|_| !self.clear) {
            self.shuffle = 1.7 + 1.6 * dice();
            let [a, b] = self.mates(h);
            let who = if dice() < 0.5 { a } else { b };
            if self.bodies[who].cut <= 0.0 && self.bodies[if who == a { b } else { a }].cut <= 0.0 {
                self.bodies[who].cut = 1.7;
            }
        }
        for i in 0..6 {
            if self.bodies[i].cut > 0.0 {
                self.bodies[i].cut -= dt;
                if self.bodies[i].cut <= 0.0 {
                    // Sale al lado contrario.
                    let s = self.bodies[i].spot;
                    let taken = |k: usize| self.mates(i).iter().any(|j| self.bodies[*j].spot == k || [0, 3, 4, 1, 2][self.bodies[*j].spot] == k && k != 0);
                    let to = [0, 2, 1, 4, 3][s];
                    self.bodies[i].spot = if taken(to) { s } else { to };
                }
            }
            let b = &self.bodies[i];
            if b.human || !b.free() || b.wait > 0.0 {
                continue;
            }
            let (form, team, at) = (b.form, b.team, b.at);
            // Defensa y rebote: con sus reflejos y no siempre.
            let threat = self.holder().filter(|h| self.bodies[*h].team != team && self.bodies[*h].at.distance(at) < 1.7);
            if let Some(h) = threat {
                match self.bodies[h].doing {
                    Doing::Shoot(left, _) | Doing::Slam(left, _) if left < 0.26 => {
                        if dice() < (0.8 + 2.2 * form) * dt * 3.0 { self.jump(i) }
                    }
                    Doing::Free if dice() < (0.05 + 0.13 * form) * dt => self.reach(i),
                    _ => {}
                }
            }
            if let Held::Shot { ball, t, .. } = &self.held && *t > 0.7 && ball.v.y < 0.0 && (1.9..3.0).contains(&ball.at.y) && ball.at.xz().distance(at) < 1.3 && !ball.through && dice() < 9.0 * dt {
                self.jump(i);
            }
        }
    }

    /// Todos hacia donde quieren ir, sin pisarse.
    fn walk(&mut self, dt: f32) {
        let live = matches!(self.stage, Stage::Live);
        let goals: [Vec2; 6] = std::array::from_fn(|i| if self.stage == Stage::Over { self.bodies[i].at } else { self.want(i) });
        let spots: [Vec2; 6] = std::array::from_fn(|i| self.bodies[i].at);
        for i in 0..6 {
            let holder = self.holder() == Some(i);
            let ours = self.bodies[i].team == self.ours;
            let b = &mut self.bodies[i];
            b.wait = (b.wait - dt).max(0.0);
            let (mut top, mut grip) = if holder { (4.3, 16.0) } else if ours { (4.9, 15.0) } else { (4.25 + 0.65 * b.form, 17.0) };
            b.doing = match b.doing {
                Doing::Jump(t) => if t + dt > 0.75 { Doing::Free } else { Doing::Jump(t + dt) },
                Doing::Reach(t) => if t < dt { Doing::Free } else { Doing::Reach(t - dt) },
                Doing::Beaten(t) => if t < dt { Doing::Free } else { Doing::Beaten(t - dt) },
                Doing::Burst(t, g) => if t < dt || b.at.distance(g) < 0.3 { Doing::Free } else { Doing::Burst(t - dt, g) },
                d => d,
            };
            match b.doing {
                Doing::Shoot(..) => (top, grip) = (0.0, 9.0),
                Doing::Jump(_) => (top, grip) = (1.6, 4.0),
                Doing::Beaten(_) => (top, grip) = (1.1, 9.0),
                Doing::Reach(_) => top = 2.5,
                Doing::Burst(..) => (top, grip) = (6.1, 26.0),
                Doing::Slam(..) => (top, grip) = (4.8, 20.0),
                Doing::Free => {}
            }
            let goal = if matches!(b.doing, Doing::Slam(..)) { hoop() + (b.at - hoop()).normalize_or(Vec2::Y) * 0.62 } else { goals[i] };
            let mut d = goal - b.at;
            // Que corra el aire: nadie se amontona.
            for (j, p) in spots.iter().enumerate().filter(|(j, _)| *j != i) {
                let away = b.at - p;
                let room = if j == i { 0.0 } else { 0.95 };
                if away.length() < room {
                    d += away.normalize_or(Vec2::X) * (room - away.length()) * 4.0;
                }
            }
            let speed = (d.length() * 4.0).min(top) * if live || matches!(self.stage, Stage::Over) { 1.0 } else { 0.85 };
            let to = d.normalize_or_zero() * speed;
            b.v += (to - b.v).clamp_length_max(grip * dt);
            b.at += b.v * dt;
            b.at.x = b.at.x.clamp(-HALF.x + 0.35, HALF.x - 0.35);
            b.at.y = b.at.y.clamp(-HALF.y + 0.5, 0.0);
        }
        // Dos cuerpos no caben en el mismo sitio.
        for i in 0..6 {
            for j in i + 1..6 {
                let d = self.bodies[j].at - self.bodies[i].at;
                let over = 0.78 - d.length();
                if over > 0.0 {
                    let push = d.normalize_or(Vec2::X) * over * 0.5;
                    self.bodies[i].at -= push;
                    self.bodies[j].at += push;
                    for k in [i, j] {
                        self.bodies[k].at = self.bodies[k].at.clamp(Vec2::new(-HALF.x + 0.35, -HALF.y + 0.5), Vec2::new(HALF.x - 0.35, 0.0));
                    }
                }
            }
        }
    }

    /// Manos en alto de alguien: metros sobre el suelo.
    pub fn tall(&self, i: usize) -> f32 {
        let up = match self.bodies[i].doing { Doing::Jump(t) => (t / 0.75 * std::f32::consts::PI).sin(), _ => 0.0 };
        2.15 + 0.75 * up
    }

    /// De dónde sale un tiro.
    pub fn hand(&self, i: usize) -> Vec3 {
        let b = &self.bodies[i];
        let to = (hoop() - b.at).normalize_or(Vec2::NEG_Y);
        let right = Vec2::new(-to.y, to.x);
        let p = b.at + to * 0.36 + right * 0.10;
        Vec3::new(p.x, 2.14, p.y)
    }

    fn carry(&mut self, dt: f32) {
        match self.held.clone() {
            Held::By(i) => self.finish(i, dt),
            Held::Pass { from, to, t, time, a, b } => {
                let t = t + dt;
                // Un defensor en la línea la puede cortar; las personas, más si han saltado a por ella.
                let at = a.lerp(b, (t / time).min(1.0));
                let cut = self.rivals(self.bodies[from].team).find(|j| {
                    let d = &self.bodies[*j];
                    let eager = matches!(d.doing, Doing::Reach(_) | Doing::Jump(_));
                    d.at.distance(at) < if eager { 1.15 } else { 0.62 } && t > 0.10 && t < time - 0.05 && dice() < (if eager { 16.0 } else { 1.2 + 3.4 * d.form }) * dt
                });
                if let Some(j) = cut {
                    self.news.push(News::Steal { by: j, from });
                    self.gain(j);
                } else if t >= time {
                    if self.bodies[to].at.distance(b) < 1.6 || self.stage != Stage::Live {
                        self.news.push(News::Caught(to));
                        self.bodies[to].at = self.bodies[to].at.lerp(b, 0.25);
                        self.gain(to);
                        self.think = 0.28;
                    } else {
                        self.held = Held::Loose(Ball::new(Vec3::new(b.x, 1.1, b.y), Vec3::new((b - a).x, 1.0, (b - a).y)));
                    }
                } else {
                    self.held = Held::Pass { from, to, t, time, a, b };
                }
            }
            Held::Shot { by, worth, mut ball, t } => {
                let was = ball.at;
                let mut out = vec![];
                ball.advance(dt, &mut out);
                let mut scored = false;
                for x in out {
                    scored |= x == Touch::Score;
                    self.news.push(News::Touch(x, ball.at));
                }
                self.held = Held::Shot { by, worth, ball, t: t + dt };
                if scored {
                    self.basket(by, worth, None);
                } else if self.stage == Stage::Live && t > 6.0 {
                    // Se ha quedado en equilibrio sobre el tablero: se empuja.
                    self.held = Held::Loose(Ball::new(ball.at + Vec3::Z * 0.5, Vec3::new(0.6, 0.5, 2.2)));
                } else if self.stage == Stage::Live && t > 0.5 && !ball.through && was.y > 0.0 {
                    self.rebound(&ball, Some(by));
                }
            }
            Held::Loose(mut ball) => {
                let mut out = vec![];
                ball.advance(dt, &mut out);
                for x in out.into_iter().filter(|x| *x != Touch::Score) {
                    self.news.push(News::Touch(x, ball.at));
                }
                self.held = Held::Loose(ball);
                if self.stage == Stage::Live {
                    self.rebound(&ball, None);
                }
            }
        }
    }

    /// Alguien llega al balón que cae, o se va fuera.
    fn rebound(&mut self, ball: &Ball, by: Option<usize>) {
        let p = ball.at.xz();
        if p.x.abs() > HALF.x + 0.3 || !(-HALF.y - 0.5..=2.5).contains(&p.y) {
            // Fuera: para quien no la tocó el último; en un tiro, para la defensa.
            let team = by.map_or(self.ours, |b| self.bodies[b].team);
            self.news.push(News::Turnover { team, clock: false });
            return self.dead(1 - team, 1.0);
        }
        // En la subida hacia el aro no se toca.
        if by.is_some() && !ball.iron && !ball.glass && ball.at.y > 2.4 {
            return;
        }
        let got = (0..6).filter(|i| !matches!(self.bodies[*i].doing, Doing::Beaten(_)) && ball.at.y < self.tall(*i)).map(|i| {
            let jump = matches!(self.bodies[i].doing, Doing::Jump(_));
            (i, self.bodies[i].at.distance(p) - if jump { 0.55 } else { 0.0 })
        }).filter(|x| x.1 < 0.70).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = got {
            self.news.push(News::Rebound(i));
            // En ataque se puede tirar otra vez sin salir.
            let again = self.bodies[i].team == self.ours;
            self.gain(i);
            if again {
                (self.clear, self.attack) = (false, self.attack.max(7.0));
            }
        }
    }

    fn basket(&mut self, by: usize, worth: u32, slam: Option<bool>) {
        let team = self.bodies[by].team;
        self.score[team] += worth;
        self.news.push(News::Score { by, worth, slam });
        self.dead(1 - team, if slam == Some(true) { 2.1 } else { 1.8 });
    }

    /// Lleva el tiro de quien tiene el balón hasta la suelta, con su tapón si lo hay.
    fn finish(&mut self, i: usize, dt: f32) {
        let (left, slam) = match self.bodies[i].doing {
            Doing::Shoot(t, _) => (t - dt, None),
            Doing::Slam(t, dunk) => (t - dt, Some(dunk)),
            _ => return,
        };
        // Tapón: alguien arriba, cerca y a tiempo.
        if left < 0.16 && self.stage == Stage::Live {
            let me = self.bodies[i].at;
            let hit = self.rivals(self.bodies[i].team).find(|j| {
                let d = &self.bodies[*j];
                let up = matches!(d.doing, Doing::Jump(t) if (0.05..0.55).contains(&t));
                let skill = if d.human { 9.0 } else { 1.2 + 3.6 * d.form };
                up && d.at.distance(me) < 1.45 && dice() < 0.62 * skill * if slam == Some(true) { 0.45 } else { 1.0 } * dt
            });
            if let Some(j) = hit {
                self.news.push(News::Block { by: j, from: i });
                self.bodies[i].doing = Doing::Beaten(0.5);
                let away = (me - self.bodies[j].at).normalize_or(Vec2::Y) * 3.4 + Vec2::new(dice() - 0.5, 0.8) * 2.4;
                self.held = Held::Loose(Ball::new(self.hand(i) + Vec3::Y * 0.15, Vec3::new(away.x, 1.6, away.y)));
                return;
            }
        }
        if left > 0.0 {
            self.bodies[i].doing = match self.bodies[i].doing {
                Doing::Shoot(_, s) => Doing::Shoot(left, s),
                _ => Doing::Slam(left, slam == Some(true)),
            };
            return;
        }
        let worth = if self.bodies[i].far() > THREE - 0.05 { 3 } else { 2 };
        match self.bodies[i].doing {
            Doing::Shoot(_, s) => {
                let from = self.hand(i);
                self.held = Held::Shot { by: i, worth, ball: Ball::new(from, s.launch(from)), t: 0.0 };
                self.news.push(News::Release(i));
            }
            _ => {
                // Un mate entra; una bandeja, casi siempre.
                let cover = self.cover(i);
                let form = if self.bodies[i].human { 0.75 } else { self.bodies[i].form };
                if slam == Some(true) && dice() > 0.10 * cover {
                    let ball = Ball::new(HOOP + Vec3::Y * 0.12, Vec3::NEG_Y * 5.0);
                    self.held = Held::Shot { by: i, worth, ball, t: 0.6 };
                    self.news.push(News::Release(i));
                    if let Held::Shot { ball, .. } = &mut self.held {
                        ball.through = true;
                    }
                    self.basket(i, worth, slam);
                } else {
                    let ok = dice() < 0.90 - 0.42 * cover * (1.25 - 0.5 * form);
                    let from = Vec3::new(self.bodies[i].at.x, 2.55, self.bodies[i].at.y);
                    let s = Shot { long: if ok { 0.0 } else { 0.10 + 0.08 * dice() }, side: if ok { 0.0 } else { 0.10 * (dice() - 0.5) }, lift: 0.0, verdict: Verdict::Good };
                    self.held = Held::Shot { by: i, worth, ball: Ball::new(from, s.launch(from)), t: 0.0 };
                    self.news.push(News::Release(i));
                }
            }
        }
        self.bodies[i].doing = Doing::Free;
        self.bodies[i].wait = 0.7;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Difficulty;

    const TEAMS: [usize; 6] = [0, 0, 0, 1, 1, 1];

    /// Una persona de mentira: tira cuando está sola, pasa si la tapan y salta a los tiros.
    fn person(s: &mut Street, i: usize, sharp: f32, dt: f32) {
        let often = |rate: f32| dice() < rate * dt;
        let sd = 0.30 - 0.18 * sharp;
        let swing = |power: f32, side: f32, lift: f32| Swing { power, side, lift, spin: 0.0, ago: 0.0 };
        if s.may_shoot(i) {
            let c = s.cover(i);
            if c < 0.35 && often(2.5) || s.bodies[i].far() < DUNK && often(6.0) || often(0.25) {
                s.shoot(i, &swing(feel::RIGHT + crate::play::gauss(0.0, sd), crate::play::gauss(0.0, sd * 0.6), 0.7));
            } else if c > 0.4 && often(0.9) {
                s.swing(i, &swing(0.8, 0.0, -0.8));
            } else if c > 0.4 && often(0.7) {
                s.swing(i, &swing(0.8, if dice() < 0.5 { 0.9 } else { -0.9 }, 0.0));
            }
        } else if s.bodies[i].team != s.ours && let Some(h) = s.holder() {
            let near = s.bodies[h].at.distance(s.bodies[i].at) < 1.6;
            if near && matches!(s.bodies[h].doing, Doing::Shoot(..) | Doing::Slam(..)) && often(1.0 + 4.0 * sharp) {
                s.swing(i, &swing(0.8, 0.0, 0.8));
            } else if near && often(0.35) {
                s.swing(i, &swing(0.8, 0.5, 0.0));
            }
        }
    }

    #[derive(Default, Debug)]
    struct Tally {
        score: [f32; 2],
        shots: [u32; 2],
        threes: u32,
        dunks: u32,
        blocks: u32,
        steals: u32,
        rebounds: u32,
        passes: u32,
        late: u32,
        crowd: f32,
        seconds: f32,
        /// Partidos con tres tapones de la persona, con el candado echado y ganados por quince.
        feats: [u32; 3],
        mine: u32,
    }

    fn game(human: &[usize], sharp: f32, form: [f32; 6], level: Difficulty, tally: &mut Tally) -> Street {
        let h = std::array::from_fn(|i| human.contains(&i));
        let mut s = Street::new(TEAMS, h, form, feel::aid(level));
        let dt = 1.0 / 60.0;
        for n in 0.. {
            for i in human {
                person(&mut s, *i, sharp, dt);
            }
            s.advance(dt);
            for e in std::mem::take(&mut s.news) {
                match e {
                    News::Windup { by, slam, .. } => {
                        tally.shots[s.bodies[by].team] += 1;
                        tally.dunks += u32::from(slam == Some(true));
                    }
                    News::Score { worth: 3, .. } => tally.threes += 1,
                    News::Block { by, .. } => { tally.blocks += 1; tally.mine += u32::from(by == 0) }
                    News::Steal { .. } => tally.steals += 1,
                    News::Rebound(_) => tally.rebounds += 1,
                    News::Pass { .. } => tally.passes += 1,
                    News::Turnover { clock: true, .. } => tally.late += 1,
                    _ => {}
                }
            }
            for b in &s.bodies {
                assert!(b.at.is_finite() && b.at.x.abs() <= HALF.x && b.at.y >= -HALF.y && b.at.y <= 0.1, "{b:?}");
            }
            let close = (0..6).flat_map(|i| (i + 1..6).map(move |j| (i, j))).filter(|(i, j)| s.bodies[*i].at.distance(s.bodies[*j].at) < 0.7).count();
            tally.crowd += close as f32 * dt;
            tally.seconds += dt;
            if s.stage == Stage::Over {
                break;
            }
            assert!(n < 60 * 900, "el partido no se acaba: {:?} {:?}", s.stage, s.held);
        }
        let [a, b] = s.score;
        tally.feats[0] += u32::from(std::mem::take(&mut tally.mine) >= 3);
        tally.feats[1] += u32::from(a > b && b <= LOCK);
        tally.feats[2] += u32::from(a >= b + 15);
        tally.score[0] += s.score[0] as f32;
        tally.score[1] += s.score[1] as f32;
        s
    }

    fn season(n: usize, human: &[usize], sharp: f32, a: f32, b: f32, level: Difficulty) -> (f32, Tally) {
        let mut t = Tally::default();
        let won = (0..n).filter(|_| {
            let s = game(human, sharp, [a, a, a, b, b, b], level, &mut t);
            s.score[0] > s.score[1]
        }).count();
        (won as f32 / n as f32, t)
    }

    #[test]
    fn games_look_like_basketball() {
        let n = 12;
        let (_, t) = season(n, &[], 0.0, 0.62, 0.62, Difficulty::Medium);
        let per = |v: f32| v / n as f32;
        let points = per(t.score[0] + t.score[1]) / 2.0;
        assert!((14.0..42.0).contains(&points), "puntos por equipo: {points} {t:?}");
        assert!(per(t.passes as f32) > 15.0 && per(t.rebounds as f32) > 6.0 && per(t.threes as f32) > 2.0, "{t:?}");
        assert!(per(t.late as f32) < 2.0, "{t:?}");
        assert!(t.crowd / t.seconds < 0.12, "se amontonan: {}", t.crowd / t.seconds);
        assert!((180.0..330.0).contains(&per(t.seconds)), "{}", per(t.seconds));
    }

    #[test]
    fn better_teams_win_and_a_first_timer_has_a_chance() {
        let (w, t) = season(24, &[], 0.0, 0.86, 0.35, Difficulty::Medium);
        assert!(w > 0.8, "difícil contra fácil: {w} {t:?}");
        let (w, t) = season(24, &[0], 0.2, 0.5, 0.35, Difficulty::Easy);
        assert!(w > 0.45, "la primera vez, en fácil: {w} {t:?}");
    }

    #[test]
    fn badges_can_be_won() {
        let (_, t) = season(60, &[0], 0.9, 0.5, 0.35, Difficulty::Easy);
        assert!(t.feats.iter().all(|n| (1..50).contains(n)), "tapones, candado y paliza: {:?} de 60", t.feats);
    }

    #[test]
    fn an_idle_person_never_stops_the_game() {
        let mut t = Tally::default();
        let h = [true, false, false, false, false, false];
        let mut s = Street::new(TEAMS, h, [0.5; 6], feel::aid(Difficulty::Easy));
        for _ in 0..60 * 500 {
            s.advance(1.0 / 60.0);
            if s.stage == Stage::Over { break }
        }
        assert_eq!(s.stage, Stage::Over);
        game(&[], 0.0, [0.0; 6], Difficulty::Easy, &mut t);
    }

    #[test]
    fn gestures_mean_what_the_lesson_says() {
        let mut s = Street::new(TEAMS, [true; 6], [0.5; 6], feel::aid(Difficulty::Easy));
        while s.stage != Stage::Live { s.advance(1.0 / 60.0) }
        s.news.clear();
        let h = s.holder().unwrap();
        let g = |side: f32, lift: f32| Swing { power: 0.8, side, lift, spin: 0.0, ago: 0.0 };
        // A la derecha, al compañero de la derecha.
        let mut a = s.clone();
        a.swing(h, &g(0.9, 0.0));
        let Held::Pass { to, .. } = a.held else { panic!("{:?}", a.held) };
        let other = a.mates(h).into_iter().find(|j| *j != to).unwrap();
        assert!(a.bodies[to].at.x >= a.bodies[other].at.x);
        // Hacia abajo, regate; hacia arriba con el botón, tiro.
        let mut b = s.clone();
        b.swing(h, &g(0.1, -0.8));
        assert!(matches!(b.news[0], News::Dribble { .. }));
        let mut c = s.clone();
        assert!(c.shoot(h, &g(0.0, 0.7)));
        assert!(matches!(c.bodies[h].doing, Doing::Shoot(..)));
        // En defensa, arriba salta y a un lado mete la mano.
        let d = (0..6).find(|i| s.bodies[*i].team != s.ours).unwrap();
        s.bodies[d].wait = 0.0;
        let mut e = s.clone();
        e.swing(d, &g(0.0, 0.8));
        assert!(matches!(e.news[0], News::Jump(_)));
        s.swing(d, &g(0.6, 0.0));
        assert!(matches!(s.news[0], News::Reach(_)));
    }

    #[test]
    fn the_last_shot_counts_if_it_left_in_time() {
        let mut s = Street::new(TEAMS, [true; 6], [0.5; 6], feel::aid(Difficulty::Easy));
        while s.stage != Stage::Live { s.advance(1.0 / 60.0) }
        s.clock = 0.2;
        let h = s.holder().unwrap();
        for i in 0..6 {
            if s.bodies[i].team != s.ours { s.bodies[i].at = Vec2::new(-6.0, -1.0) }
        }
        assert!(s.shoot(h, &Swing { power: feel::RIGHT, side: 0.0, lift: 0.7, spin: 0.0, ago: 0.0 }));
        for _ in 0..60 * 8 { s.advance(1.0 / 60.0) }
        assert_eq!((s.stage, s.score[s.bodies[h].team]), (Stage::Over, 3), "{:?}", s.held);
    }

    /// `cargo test league -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn league() {
        for (name, human, sharp, mates, rival, l) in [("CPU 0,35", 9, 0.0, 0.35, 0.35, Difficulty::Easy), ("CPU 0,62", 9, 0.0, 0.62, 0.62, Difficulty::Medium), ("CPU 1", 9, 0.0, 1.0, 1.0, Difficulty::Hard), ("novato en fácil", 0, 0.2, 0.5, 0.35, Difficulty::Easy), ("novato en intermedio", 0, 0.2, 0.62, 0.62, Difficulty::Medium), ("normal en intermedio", 0, 0.6, 0.62, 0.62, Difficulty::Medium), ("experto en difícil", 0, 1.0, 0.8, 0.86, Difficulty::Hard), ("experto y campeona", 0, 1.0, 0.8, 1.0, Difficulty::Hard)] {
            let n = 60;
            let people: Vec<usize> = if human < 6 { vec![human] } else { vec![] };
            let (w, t) = season(n, &people, sharp, mates, rival, l);
            let per = |v: u32| v as f32 / n as f32;
            println!("{name}: gana {w:.2}; {:.1}-{:.1} en {:.0} s; tiros {:.0}/{:.0}, triples {:.1}, mates {:.1}, tapones {:.1}, robos {:.1}, rebotes {:.1}, pases {:.0}, fuera de tiempo {:.1}, amontonados {:.2}; insignias {:?}", t.score[0] / n as f32, t.score[1] / n as f32, t.seconds / n as f32, per(t.shots[0]), per(t.shots[1]), per(t.threes), per(t.dunks), per(t.blocks), per(t.steals), per(t.rebounds), per(t.passes), per(t.late), t.crowd / t.seconds, t.feats);
        }
    }
}
