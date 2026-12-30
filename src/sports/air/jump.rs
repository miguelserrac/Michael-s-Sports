//! El salto, sin pantalla: caída con aros y fotos de grupo, paracaídas y aterrizaje en la diana.

use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

pub const STEP: f32 = 1.0 / 60.0;
/// Metros sobre el mar desde los que se salta.
pub const TOP: f32 = 1900.0;
/// Desde dónde se puede abrir, y dónde se abre solo.
pub const OPEN: f32 = 620.0;
pub const LAST: f32 = 210.0;
/// Caída en horizontal, y lo que se corre de lado a lado.
const FALL: f32 = 34.0;
const GLIDE: f32 = 15.0;
/// Alturas de las fotos, y segundos que se avisan.
pub const PHOTOS: [f32; 3] = [1500.0, 1080.0, 690.0];
pub const NOTICE: f32 = 4.0;
/// Alturas de los aros, y lo que se apartan del grupo.
const HOOPS: [(f32, f32, f32); 6] = [(1730.0, 14.0, 3.0), (1610.0, -10.0, 6.0), (1350.0, 17.0, -4.0), (1230.0, -8.0, 5.0), (930.0, -17.0, 0.0), (815.0, 9.0, 7.0)];
pub const HOOP: f32 = 6.5;
pub const HOOP_POINTS: u32 = 8;
/// Puntos por cada compañero en la foto.
const FRIEND: u32 = 4;
/// Gente en el aire, contando al club que forma el corro.
pub const CREW: usize = 6;
/// Radio del corro cogidos de la mano, y desde dónde te lo acercan.
const CIRCLE: f32 = 1.75;
const PULL: f32 = 8.0;
/// Coronas de la diana: radio y puntos.
pub const BANDS: [(f32, u32); 5] = [(1.2, 60), (3.0, 45), (6.0, 30), (10.0, 18), (16.0, 8)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// En el avión, hasta que le toca saltar.
    Aboard,
    Fall,
    Canopy,
    /// En el suelo, a tantos metros del centro.
    Down { far: f32, wet: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Leap,
    Hoop(usize),
    /// Foto número tal: con cuántos sale y los puntos.
    Photo { k: usize, group: usize, points: u32 },
    /// Abre, con los puntos por aguantar.
    Open { points: u32 },
    /// Frena justo antes de tocar.
    Flare,
    Land { far: f32, points: u32, soft: bool, wet: bool },
    Gull,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Hand {
    /// Inclinación: a la derecha y hacia delante, de −1 a 1.
    pub lean: Vec2,
    pub pull: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Rule {
    pub hand: Option<Hand>,
    pub skill: f32,
    /// Ayuda para llegar al centro, de 0 a 1.
    pub help: f32,
}

#[derive(Clone, Debug)]
pub struct Diver {
    pub pos: Vec3,
    pub vel: Vec3,
    /// Rumbo, como el de los aviones: 0 mira a +Z.
    pub yaw: f32,
    pub lean: Vec2,
    pub mode: Mode,
    /// Segundos en este modo.
    pub t: f32,
    pub score: u32,
    pub hoops: Vec<usize>,
    /// La foto con más gente.
    pub group: usize,
    pub flare: f32,
    pub gull: bool,
    /// Cogido al corro.
    pub joined: bool,
    old: (Vec3, f32),
    /// De la CPU: a qué altura abre, su fallo al aterrizar y lo que le atraen los aros.
    pull_at: f32,
    miss: Vec2,
    greedy: bool,
}

pub struct Jump {
    pub who: Vec<Diver>,
    /// Los que juegan; el resto es el club.
    pub seats: usize,
    pub target: Vec3,
    /// Dónde se salta, y hacia dónde queda la diana.
    pub from: Vec2,
    pub ahead: Vec2,
    pub hoops: Vec<Vec3>,
    pub gull: Vec3,
    pub wind: Vec2,
    pub clock: f32,
    /// Altura del grupo y su velocidad.
    pub level: f32,
    sink: f32,
    /// Fotos hechas.
    pub shots: usize,
    left: f32,
}

/// Radio de la colchoneta de la diana.
pub const PAD: f32 = 17.0;

/// Puntos de un aterrizaje a `far` metros del centro.
pub fn landing(far: f32) -> u32 {
    BANDS.iter().find(|b| far <= b.0).map_or(0, |b| b.1)
}

/// Puntos por abrir a esta altura: cuanto más se aguanta, más.
pub fn nerve(height: f32) -> u32 {
    (20.0 * ((OPEN - height) / (OPEN - LAST - 40.0)).clamp(0.0, 1.0)).round() as u32
}

impl Jump {
    pub fn new(seats: usize, from: Vec2, target: Vec3, seed: u64) -> Self {
        let mut rand = StdRng::seed_from_u64(seed);
        let ahead = (target.xz() - from).normalize_or(Vec2::Y);
        let a = rand.random_range(0.0..std::f32::consts::TAU);
        let mut j = Self {
            who: vec![], seats, target, from, ahead, hoops: vec![], gull: Vec3::ZERO, wind: Vec2::from_angle(a) * rand.random_range(0.6..2.4), clock: 0.0, level: TOP, sink: 0.0, shots: 0, left: 0.0,
        };
        j.hoops = HOOPS.iter().map(|(h, side, along)| { let c = j.center(*h) + j.right() * *side + j.ahead * *along; Vec3::new(c.x, *h, c.y) }).collect();
        for _ in 0..seats.max(1) + CREW - seats.clamp(1, CREW) {
            // Del club salen primero: el corro ya está hecho cuando saltan los demás.
            let pos = Vec3::new(from.x, TOP, from.y);
            j.who.push(Diver {
                pos, vel: Vec3::ZERO, yaw: ahead.x.atan2(ahead.y), lean: Vec2::ZERO, mode: Mode::Aboard, t: 0.0, score: 0, hoops: vec![], group: 0, flare: 0.0, gull: false, joined: false, old: (pos, 0.0),
                pull_at: rand.random_range(240.0..430.0), miss: Vec2::from_angle(rand.random_range(0.0..std::f32::consts::TAU)) * rand.random::<f32>().sqrt(), greedy: rand.random::<f32>() < 0.7,
            });
        }
        j.gull = j.gull_at(0.0);
        j
    }

    /// La derecha de quien mira a la diana, en planta (x, z).
    pub fn right(&self) -> Vec2 {
        Vec2::new(-self.ahead.y, self.ahead.x)
    }

    /// Por dónde baja el corro: serpentea del volcán a la playa.
    pub fn center(&self, height: f32) -> Vec2 {
        let k = ((TOP - height) / (TOP - OPEN)).clamp(0.0, 1.0);
        let far = self.from.distance(self.target.xz()) - 330.0;
        self.from + self.ahead * (far.max(40.0) * k) + self.right() * 13.0 * (k * 17.0).sin() * (k * 6.0).min(1.0)
    }

    /// Sitio de cada uno en el corro.
    pub fn slot(&self, i: usize) -> Vec3 {
        let c = self.center(self.level);
        let a = i as f32 / self.who.len().max(CREW) as f32 * std::f32::consts::TAU + self.clock * 0.12;
        let r = CIRCLE * (self.who.len() as f32 / CREW as f32).max(1.0);
        Vec3::new(c.x + a.sin() * r, self.level, c.y + a.cos() * r)
    }

    /// Una gaviota que da vueltas por donde se planea.
    fn gull_at(&self, t: f32) -> Vec3 {
        let c = self.target.xz() - self.ahead * 170.0 + self.right() * 45.0;
        Vec3::new(c.x + 26.0 * (t * 0.16).cos(), 128.0 + 5.0 * (t * 0.7).sin(), c.y + 26.0 * (t * 0.16).sin())
    }

    /// Segundos para la próxima foto, si ya se ha avisado.
    pub fn notice(&self) -> Option<f32> {
        let next = PHOTOS.get(self.shots)?;
        let t = (self.level - next) / self.sink.max(1.0);
        (t < NOTICE && self.sink > 20.0).then_some(t)
    }

    /// ¿Han acabado los que juegan?
    pub fn over(&self) -> bool {
        self.who[..self.seats].iter().all(|d| matches!(d.mode, Mode::Down { .. }))
    }

    pub fn between(&self) -> f32 {
        self.left / STEP
    }

    pub fn at(&self, i: usize) -> (Vec3, f32) {
        let (d, k) = (&self.who[i], self.between());
        (d.old.0.lerp(d.pos, k), d.old.1 + super::flight::swing(d.old.1, d.yaw) * k)
    }

    pub fn advance(&mut self, dt: f32, rules: &[Rule], height: &dyn Fn(f32, f32) -> f32) -> Vec<(usize, Event)> {
        self.left += dt;
        let mut out = vec![];
        while self.left >= STEP {
            self.left -= STEP;
            self.step(rules, height, &mut out);
        }
        out
    }

    fn step(&mut self, rules: &[Rule], height: &dyn Fn(f32, f32) -> f32, out: &mut Vec<(usize, Event)>) {
        self.clock += STEP;
        self.gull = self.gull_at(self.clock);
        // El club salta en el segundo 1; el grupo cae a su ritmo.
        if self.clock > 1.0 {
            self.sink += (FALL - self.sink) * (1.0 - (-0.55 * STEP).exp());
            self.level -= self.sink * STEP;
        }
        for i in 0..self.who.len() {
            let rule = rules.get(i).copied().unwrap_or(Rule { skill: 0.9, ..default() });
            let hand = if i >= self.seats { self.club(i) } else { rule.hand.unwrap_or_else(|| self.pilot(i, rule.skill)) };
            let d = &mut self.who[i];
            d.old = (d.pos, d.yaw);
            d.t += STEP;
            d.lean += (hand.lean.clamp(-Vec2::ONE, Vec2::ONE) - d.lean) * (1.0 - (-7.0 * STEP).exp());
            match d.mode {
                Mode::Aboard => self.aboard(i, out),
                Mode::Fall => self.fall(i, hand, out),
                Mode::Canopy => self.glide(i, hand, rule, height, out),
                Mode::Down { .. } => {}
            }
        }
        if PHOTOS.get(self.shots).is_some_and(|h| self.level < *h) {
            let k = self.shots;
            self.shots += 1;
            let group = self.who.iter().filter(|d| d.joined).count();
            for i in 0..self.seats {
                let d = &mut self.who[i];
                let points = if d.joined { FRIEND * (group - 1) as u32 } else { 0 };
                d.score += points;
                d.group = d.group.max(if d.joined { group } else { 0 });
                out.push((i, Event::Photo { k, group: if d.joined { group } else { 0 }, points }));
            }
        }
    }

    /// El avión sigue recto mientras van saltando.
    pub fn door(&self) -> Vec3 {
        let p = self.from + self.ahead * (22.0 * (self.clock - 1.0));
        Vec3::new(p.x, TOP, p.y)
    }

    fn aboard(&mut self, i: usize, out: &mut Vec<(usize, Event)>) {
        let turn = if i >= self.seats { 1.0 + 0.12 * (i - self.seats) as f32 } else { 1.7 + 0.35 * i as f32 };
        let (door, right) = (self.door(), self.right());
        let d = &mut self.who[i];
        d.pos = door;
        if self.clock > turn {
            let side = if i.is_multiple_of(2) { 5.0 } else { -5.0 };
            (d.mode, d.t) = (Mode::Fall, 0.0);
            d.vel = Vec3::new(self.ahead.x * 12.0 + right.x * side, 1.0, self.ahead.y * 12.0 + right.y * side);
            out.push((i, Event::Leap));
        }
    }

    fn fall(&mut self, i: usize, hand: Hand, out: &mut Vec<(usize, Event)>) {
        let (slot, center, level, sink) = (self.slot(i), self.center(self.level), self.level, self.sink);
        let (ahead, right) = (self.ahead, self.right());
        let shot = self.shots;
        // El aire lleva a todos por igual: quien no se inclina baja junto al corro.
        let drift = (self.center(level - 1.0) - self.center(level + 1.0)) / 2.0 * sink;
        let d = &mut self.who[i];
        let mut go = (right * d.lean.x + ahead * d.lean.y) * GLIDE;
        // Cerca del corro, los demás te tienden la mano; para soltarse basta con irse de verdad.
        let near = d.pos.xz().distance(center);
        d.joined = false;
        if near < PULL && shot < PHOTOS.len() && d.lean.length() < 0.85 {
            let k = 1.0 - (near / PULL).powi(3);
            let to = slot.xz() - d.pos.xz();
            go = go * (1.0 - 0.8 * k) + (to * 2.4).clamp_length_max(GLIDE) * k;
            d.joined = to.length() < 1.1 && (d.pos.y - level).abs() < 1.5;
        }
        let go = go + drift;
        let flat = d.vel.xz() + (go - d.vel.xz()) * (1.0 - (-2.6 * STEP).exp());
        // Todos acaban cayendo a la altura del grupo, un poco más deprisa inclinados.
        let to = -sink + ((level - d.pos.y) * 0.9).clamp(-16.0, 13.0) - if d.joined { 0.0 } else { 1.5 * d.lean.length() };
        let y = d.vel.y + (to - d.vel.y) * (1.0 - (-1.8 * STEP).exp());
        d.vel = Vec3::new(flat.x, y, flat.y);
        let from = d.pos;
        d.pos += d.vel * STEP;
        // De cara al centro en el corro; si no, hacia la diana, metiendo el hombro en los giros.
        let face = if d.joined { center - d.pos.xz() } else { ahead + right * 0.5 * d.lean.x };
        d.yaw += super::flight::swing(d.yaw, face.x.atan2(face.y)) * (1.0 - (-3.0 * STEP).exp());
        for (k, h) in self.hoops.iter().enumerate() {
            if from.y > h.y && d.pos.y <= h.y && d.pos.xz().distance(h.xz()) < HOOP && !d.hoops.contains(&k) {
                d.hoops.push(k);
                d.score += HOOP_POINTS;
                out.push((i, Event::Hoop(k)));
            }
        }
        if d.pos.y < LAST || hand.pull && d.pos.y < OPEN {
            let points = if d.pos.y < LAST { 0 } else { nerve(d.pos.y) };
            (d.mode, d.t, d.joined) = (Mode::Canopy, 0.0, false);
            d.yaw = ahead.x.atan2(ahead.y);
            d.score += points;
            out.push((i, Event::Open { points }));
        }
    }

    fn glide(&mut self, i: usize, hand: Hand, rule: Rule, height: &dyn Fn(f32, f32) -> f32, out: &mut Vec<(usize, Event)>) {
        let (target, wind, gull) = (self.target, self.wind, self.gull);
        let d = &mut self.who[i];
        // Dos segundos para llenarse de aire.
        let open = (d.t / 1.6).min(1.0);
        d.yaw -= d.lean.x * 1.05 * open * STEP;
        let back = (-d.lean.y).max(0.0);
        let dive = d.lean.y.max(0.0) + 0.35 * d.lean.x.abs();
        let ground = height(d.pos.x, d.pos.z).max(0.0);
        let up = d.pos.y - ground;
        d.flare = (d.flare - STEP).max(0.0);
        if (hand.pull || back > 0.8) && up < 7.0 && d.flare <= 0.0 && d.t > 3.0 {
            d.flare = 9.0;
            out.push((i, Event::Flare));
        }
        let soft = d.flare > 0.0;
        let (fwd, sink) = if soft { (4.0, 2.2) } else { (11.0 - 8.0 * back + 4.0 * dive, 5.6 - 1.2 * back + 3.4 * dive) };
        let dir = Vec2::new(d.yaw.sin(), d.yaw.cos());
        let mut flat = dir * fwd * open + wind * 0.8;
        // Un empujoncito hacia el centro cuando ya se va bien.
        let off = target.xz() - d.pos.xz();
        if rule.hand.is_some() && off.length() < 45.0 {
            flat += (off * 0.12).clamp_length_max(2.6) * rule.help;
        }
        let want = Vec3::new(flat.x, -sink, flat.y);
        d.vel += (want - d.vel) * (1.0 - (-(0.7 + 2.0 * open) * STEP).exp());
        d.pos += d.vel * STEP;
        if !d.gull && d.pos.distance(gull) < 9.0 {
            d.gull = true;
            out.push((i, Event::Gull));
        }
        let ground = height(d.pos.x, d.pos.z).max(if d.pos.xz().distance(target.xz()) < PAD { target.y } else { 0.0 });
        if d.pos.y <= ground {
            d.pos.y = ground;
            let far = d.pos.xz().distance(target.xz());
            let wet = height(d.pos.x, d.pos.z) < -0.2 && far > PAD;
            let points = landing(far) + if soft { 5 } else { 0 };
            d.score += points;
            (d.mode, d.t, d.vel) = (Mode::Down { far, wet }, 0.0, Vec3::ZERO);
            out.push((i, Event::Land { far, points, soft, wet }));
        }
    }

    /// El club: va a su sitio en el corro, y tras la última foto se abre en abanico y se va a lo suyo.
    fn club(&self, i: usize) -> Hand {
        let d = &self.who[i];
        match d.mode {
            Mode::Fall if self.shots < PHOTOS.len() => Hand { lean: self.lean_to(d, self.slot(i).xz(), 0.5), pull: false },
            Mode::Fall => {
                let a = i as f32 * 1.9;
                Hand { lean: Vec2::from_angle(a) * 0.9, pull: d.pos.y < 520.0 - 40.0 * (i - self.seats) as f32 }
            }
            _ => self.steer(d, self.target + Vec2::from_angle(i as f32 * 1.9).extend(0.0).xzy() * 19.0, 0.8),
        }
    }

    /// Dónde hay que estar ahora para pasar luego por `p`, si el aire lleva a todos.
    fn lined(&self, d: &Diver, p: Vec3) -> Vec2 {
        p.xz() + self.center(d.pos.y) - self.center(p.y)
    }

    /// Inclinación para ir a un punto en plena caída.
    fn lean_to(&self, d: &Diver, to: Vec2, k: f32) -> Vec2 {
        let drift = (self.center(d.pos.y - 1.0) - self.center(d.pos.y + 1.0)) / 2.0 * self.sink;
        let off = to - d.pos.xz() - (d.vel.xz() - drift) * 0.35;
        (Vec2::new(off.dot(self.right()), off.dot(self.ahead)) * k / 4.0).clamp_length_max(1.0)
    }

    /// Cómo lleva el paracaídas quien quiere llegar a `to`: da vueltas encima mientras
    /// le sobre altura y entra de frente, frenando lo justo.
    fn steer(&self, d: &Diver, to: Vec3, skill: f32) -> Hand {
        let up = (d.pos.y - to.y).max(0.0);
        // En el aire que se mueve con el viento, la diana viene hacia ti.
        let to = to.xz() - d.pos.xz() - self.wind * 0.8 * (up / 5.2);
        let far = to.length();
        // Metros que hay que avanzar por cada uno que se baja.
        let glide = far / (up - 1.5).max(1.0);
        let wait = up > 22.0 && glide < 0.95;
        let aim = if wait {
            // Tangente a un corro de veinte metros.
            to.perp() + to * ((far - 20.0) / 14.0).clamp(-0.9, 2.0)
        } else {
            to
        };
        let off = super::flight::swing(d.yaw, aim.x.atan2(aim.y));
        let brake = if wait { 0.0 } else { ((11.0 - 5.6 * glide) / (8.0 - 1.2 * glide)).clamp(0.0, 0.95) };
        let dive = if wait && up > 70.0 { 0.7 } else { 0.0 };
        Hand { lean: Vec2::new((-off * 1.8).clamp(-1.0, 1.0), dive - brake), pull: up < 3.0 && skill > 0.5 }
    }

    pub fn pilot(&self, i: usize, skill: f32) -> Hand {
        let d = &self.who[i];
        match d.mode {
            Mode::Fall => {
                let soon = PHOTOS.get(self.shots).map_or(f32::MAX, |h| (self.level - h) / FALL);
                // Un aro, si da tiempo a cogerlo y volver.
                let hoop = self.hoops.iter().filter(|h| h.y < d.pos.y - 10.0 && d.pos.y - h.y < 150.0).max_by(|a, b| a.y.total_cmp(&b.y));
                let to = match hoop {
                    Some(h) if d.greedy && soon > 1.5 + 2.0 * (1.0 - skill) => self.lined(d, *h),
                    // A los flojos se les pasa alguna foto.
                    _ if soon < 9.0 && (d.miss.x.abs() * 37.0 + 0.41 * self.shots as f32).fract() > 0.75 * (1.0 - skill) => self.slot(i).xz(),
                    _ => self.center(self.level) + self.right() * 9.0,
                };
                // Los flojos llegan tarde y se pasan.
                let lean = self.lean_to(d, to + d.miss * 11.0 * (1.0 - skill), 0.35 + 0.5 * skill);
                Hand { lean, pull: d.pos.y < d.pull_at + 140.0 * (1.0 - skill) }
            }
            _ => self.steer(d, self.target + d.miss.extend(0.0).xzy() * (0.8 + 22.0 * (1.0 - skill)), skill),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEACH: Vec3 = Vec3::new(254.0, 2.0, 148.0);
    const FROM: Vec2 = Vec2::new(-60.0, -440.0);

    fn salto(n: usize, rules: &dyn Fn(&Jump, usize) -> Rule, seed: u64) -> (Jump, Vec<(usize, Event)>) {
        let mut j = Jump::new(n, FROM, BEACH, seed);
        let mut log = vec![];
        while !j.over() {
            let r: Vec<Rule> = (0..n).map(|i| rules(&j, i)).collect();
            log.extend(j.advance(0.05, &r, &|_, _| 1.0));
            assert!(j.clock < 260.0, "alguien no llega al suelo");
            assert!(j.who.iter().all(|d| d.pos.is_finite() && d.vel.length() < 70.0));
        }
        (j, log)
    }

    #[test]
    fn a_hand_that_does_nothing_still_lands() {
        let (j, log) = salto(1, &|_, _| Rule { hand: Some(Hand::default()), ..default() }, 1);
        assert!(matches!(j.who[0].mode, Mode::Down { .. }) && j.clock > 60.0, "{}", j.clock);
        assert_eq!(log.iter().filter(|e| e.0 == 0 && matches!(e.1, Event::Photo { .. })).count(), 3);
        assert!(log.contains(&(0, Event::Open { points: 0 })));
    }

    #[test]
    fn the_club_holds_the_circle_for_every_photo() {
        let (_, log) = salto(1, &|j, i| Rule { hand: Some(Hand { lean: j.lean_to(&j.who[i], j.slot(i).xz(), 0.5), pull: false }), ..default() }, 2);
        let groups: Vec<usize> = log.iter().filter_map(|e| if let (0, Event::Photo { group, .. }) = e { Some(*group) } else { None }).collect();
        assert_eq!(groups, [CREW; 3]);
    }

    #[test]
    fn hoops_can_be_threaded() {
        let (j, _) = salto(1, &|j, i| {
            let d = &j.who[i];
            let h = j.hoops.iter().filter(|h| h.y < d.pos.y).max_by(|a, b| a.y.total_cmp(&b.y));
            Rule { hand: Some(Hand { lean: h.map_or(Vec2::ZERO, |h| j.lean_to(d, j.lined(d, *h), 1.0)), pull: false }), ..default() }
        }, 3);
        assert_eq!(j.who[0].hoops.len(), HOOPS.len());
    }

    #[test]
    fn better_pilots_score_more_and_the_badges_are_within_reach() {
        let mean = |skill: f32| (0..12).map(|k| { let (j, _) = salto(4, &|_, _| Rule { skill, ..default() }, 40 + k); j.who[..4].iter().map(|d| d.score as f32).sum::<f32>() / 4.0 }).sum::<f32>() / 12.0;
        let v = [0.35, 0.62, 0.86, 1.0].map(mean);
        println!("puntos por nivel: {v:?}");
        assert!(v.windows(2).all(|w| w[1] > w[0]), "{v:?}");
        assert!((30.0..95.0).contains(&v[0]) && v[3] > 135.0, "{v:?}");
        let best = (0..10).map(|k| salto(1, &|_, _| Rule { skill: 1.0, ..default() }, 90 + k).0).max_by_key(|j| j.who[0].score).unwrap();
        assert!(best.who[0].score >= 160, "{}", best.who[0].score);
        assert!(landing(1.0) == 60 && landing(30.0) == 0 && nerve(OPEN) == 0 && nerve(LAST + 1.0) == 20);
    }

    #[test]
    #[ignore = "para ajustar los niveles"]
    fn table() {
        for skill in [0.35, 0.62, 0.86, 1.0] {
            let all: Vec<Jump> = (0..12).map(|k| salto(4, &|_, _| Rule { skill, ..default() }, 40 + k).0).collect();
            let w: Vec<&Diver> = all.iter().flat_map(|j| &j.who[..4]).collect();
            let mean = |f: &dyn Fn(&Diver) -> f32| w.iter().map(|d| f(d)).sum::<f32>() / w.len() as f32;
            println!("puntos: CPU {skill}: aros {:.1}, foto {:.1}, a {:.1} m, {:.0} s", mean(&|d| d.hoops.len() as f32), mean(&|d| d.group as f32), mean(&|d| if let Mode::Down { far, .. } = d.mode { far } else { 0.0 }), all[0].clock);
        }
    }

    /// La gaviota se deja alcanzar por quien va a buscarla.
    #[test]
    fn the_gull_can_be_met() {
        let met = (0..6).any(|k| {
            let (j, _) = salto(1, &|j, i| {
                let d = &j.who[i];
                if d.mode != Mode::Canopy { return Rule { hand: Some(Hand { lean: Vec2::ZERO, pull: d.pos.y < 330.0 + 20.0 * k as f32 }), ..default() } }
                Rule { hand: Some(j.steer(d, j.gull, 0.0)), ..default() }
            }, 5 + k);
            j.who[0].gull
        });
        assert!(met);
    }
}
