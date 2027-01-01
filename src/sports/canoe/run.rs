//! La partida, sin pantalla: piraguas, paladas, puertas, rocas, patos, puestos y reapariciones.

use bevy::prelude::*;

use super::ai::{Pilot, Rand};
use super::course::{Course, GATE, course};
use super::physics::{Canoe, STEP, Stroke};
use crate::motion::Side;
use crate::play::race::{self, Pass, Race, bump, draft};

/// Segundos que cuesta saltarse una puerta, y golpe a partir del que cuenta una roca.
pub const FINE: f32 = 2.0;
const HARD: f32 = 0.5;
/// Lo que se espera al resto desde que llega el primero, y tope de la partida.
const GRACE: f32 = 25.0;
const LIMIT: f32 = 210.0;
/// Lo que se ayuda a una persona en cada nivel.
pub const HELP: [f32; 3] = [1.0, 0.5, 0.35];
/// Lo que rinde cada palada de la CPU en el descenso y en la carrera: fácil, medio, difícil y
/// campeona. Salen de `canoes_balance`.
const RAPIDS: [f32; 4] = [0.57, 0.76, 0.70, 0.97];
const LAPS: [f32; 4] = [0.51, 0.71, 0.67, 0.765];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Stroke(Stroke),
    Gate { k: usize, streak: u32 },
    Missed { k: usize },
    /// Contra una roca, la orilla (sin número) u otra piragua.
    Rock { at: Vec3, hit: f32 },
    Bank { hit: f32 },
    Bump { at: Vec3, hit: f32, with: usize },
    /// Ha espantado a una familia de patos.
    Quack { k: usize },
    Back,
    Pass(Pass),
}

/// Lo que decide el marco sobre cada uno.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub bot: bool,
    /// Lo bien que juega la CPU.
    pub skill: f32,
    /// Ayuda de la corriente a las personas, de 0 a 1.
    pub help: f32,
}

pub struct Rider {
    pub boat: Canoe,
    old: (Vec3, f32),
    pub pilot: Pilot,
    pub next: usize,
    /// Puertas seguidas.
    pub streak: u32,
    pub missed: u32,
    pub hits: u32,
    pub perfect: u32,
    pub strokes: u32,
    far: f32,
    idle: f32,
    /// Tregua tras un golpe, para no contarlo dos veces.
    safe: f32,
}

pub struct Run {
    pub course: Course,
    pub race: Race,
    pub riders: Vec<Rider>,
    /// Segundos que les queda a los patos para volver.
    pub scared: Vec<f32>,
    pub rand: Rand,
    left: f32,
    now: f32,
}

impl Run {
    pub fn new(option: usize, n: usize, seed: u64) -> Self {
        let course = course(option);
        let race = Race::new(crate::play::race::Track::stretch(super::course::stream(), course.track.from, course.track.from + course.track.length), n);
        let riders = (0..n)
            .map(|i| {
                let (at, dir) = grid(&course, i, n);
                let boat = Canoe::new(at, dir);
                Rider { old: (boat.pos, boat.yaw), boat, pilot: Pilot::default(), next: 0, streak: 0, missed: 0, hits: 0, perfect: 0, strokes: 0, far: 0.0, idle: 0.0, safe: 0.0 }
            })
            .collect();
        Self { scared: vec![0.0; course.ducks.len()], course, race, riders, rand: Rand(seed | 1), left: 0.0, now: 0.0 }
    }

    /// Dónde dibujar a uno: posición y rumbo.
    pub fn pose(&self, i: usize) -> (Vec3, f32) {
        let (r, k) = (&self.riders[i], self.left / STEP);
        (r.old.0.lerp(r.boat.pos, k), r.old.1 + (r.boat.yaw - r.old.1) * k)
    }

    /// Palada de una persona.
    pub fn paddle(&mut self, i: usize, side: Side, power: f32) -> Option<Event> {
        if self.race.runners[i].end.is_some() {
            return None;
        }
        let r = &mut self.riders[i];
        let s = r.boat.stroke(side, power, 1.0);
        r.strokes += 1;
        r.perfect += s.perfect as u32;
        Some(Event::Stroke(s))
    }

    /// Puerta que le toca a uno, si le queda alguna.
    pub fn target(&self, i: usize) -> Option<usize> {
        (self.riders[i].next < self.course.gates.len() && self.race.runners[i].end.is_none()).then_some(self.riders[i].next)
    }

    pub fn advance(&mut self, dt: f32, rules: &[Rule]) -> Vec<(usize, Event)> {
        self.left += dt;
        let mut out = vec![];
        while self.left >= STEP {
            self.left -= STEP;
            self.step(rules, &mut out);
        }
        out
    }

    fn step(&mut self, rules: &[Rule], out: &mut Vec<(usize, Event)>) {
        let n = self.riders.len();
        self.race.tick(STEP);
        self.now += STEP;
        self.scared.iter_mut().for_each(|s| *s = (*s - STEP).max(0.0));
        let people: Vec<usize> = (0..n).filter(|i| !rules[*i].bot).collect();
        let spots: Vec<Vec3> = self.riders.iter().map(|r| r.boat.pos).collect();
        for i in 0..n {
            let q = &self.race.runners[i];
            let (done, side, ended) = (q.done, q.side, q.end.is_some());
            let leash = if rules[i].bot { self.race.leash(i, &people) } else { 1.0 };
            let r = &mut self.riders[i];
            r.old = (r.boat.pos, r.boat.yaw);
            r.safe = (r.safe - STEP).max(0.0);
            if rules[i].bot && !ended {
                let skill = rules[i].skill;
                if let Some(s) = r.pilot.stroke(&self.course, &r.boat, done, skill, STEP, &mut self.rand) {
                    let s = r.boat.stroke(s, 0.55 + 0.4 * skill, race::rung(skill, if self.course.race { LAPS } else { RAPIDS }) * leash);
                    r.strokes += 1;
                    r.perfect += s.perfect as u32;
                    out.push((i, Event::Stroke(s)));
                }
            }
            // La corriente encara la piragua; con ayuda, además, hacia el buen camino.
            let help = if rules[i].bot || ended { 0.15 } else { rules[i].help };
            let ahead = self.course.track.at(done + 9.0);
            let lane = self.course.lane(done + 9.0) * help + side * 0.75 * (1.0 - help);
            let to = ahead.beside(lane.clamp(1.8 - ahead.half, ahead.half - 1.8)) - r.boat.pos;
            let mut current = self.course.current(done, side);
            if self.course.race && !ended {
                // A rebufo cuesta menos.
                let others = spots.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, p)| *p);
                current *= 1.0 + 0.25 * draft(r.boat.pos, r.boat.dir(), others, 9.0);
            }
            r.boat.step(current, to, 0.42 + 0.9 * help);
            for k in &self.course.rocks {
                if (k.s - done).abs() < 6.0 && let Some(hit) = r.boat.shove(k.at, k.r) && hit > HARD && r.safe == 0.0 && !ended {
                    (r.hits, r.safe) = (r.hits + 1, 0.8);
                    r.boat.flow *= 0.4;
                    out.push((i, Event::Rock { at: r.boat.pos.lerp(k.at, 0.5), hit }));
                }
            }
            let spot = self.course.track.at(done);
            if let Some(hit) = r.boat.bank(side, spot.half, spot.right()) && hit > 0.9 && r.safe == 0.0 {
                r.safe = 0.8;
                out.push((i, Event::Bank { hit }));
            }
            // El agua baja con el río.
            r.boat.pos.y += (spot.pos.y - r.boat.pos.y) * (1.0 - (-12.0 * STEP).exp());
        }
        if self.course.race {
            for i in 0..n {
                for j in i + 1..n {
                    let (a, b) = self.riders.split_at_mut(j);
                    let (a, b) = (&mut a[i].boat, &mut b[0].boat);
                    if let Some(hit) = bump((&mut a.pos, &mut a.vel), (&mut b.pos, &mut b.vel), 1.7) && hit > 0.7 {
                        out.push((i, Event::Bump { at: (a.pos + b.pos) / 2.0, hit, with: j }));
                    }
                }
            }
        }
        for i in 0..n {
            self.follow(i, out);
        }
    }

    fn follow(&mut self, i: usize, out: &mut Vec<(usize, Event)>) {
        let r = &mut self.riders[i];
        let pass = self.race.follow(i, r.boat.pos, STEP);
        let q = &mut self.race.runners[i];
        let (done, side) = (q.done, q.side);
        while let Some(g) = self.course.gates.get(r.next).filter(|g| done >= g.s) {
            let k = r.next;
            r.next += 1;
            if (side - g.side).abs() < GATE + 0.25 {
                r.streak += 1;
                // Pasar por el medio da un empujón.
                r.boat.vel += r.boat.dir() * 0.7;
                r.boat.flow = (r.boat.flow + 0.2).min(1.0);
                out.push((i, Event::Gate { k, streak: r.streak }));
            } else {
                (r.streak, r.missed) = (0, r.missed + 1);
                q.penalty += FINE;
                out.push((i, Event::Missed { k }));
            }
        }
        for (k, d) in self.course.ducks.iter().enumerate() {
            if self.scared[k] == 0.0 && (d.s - done).abs() < 1.8 && (self.course.duck(k, self.now).0 - side).abs() < 2.2 {
                self.scared[k] = 6.0;
                out.push((i, Event::Quack { k }));
            }
        }
        if pass != Pass::On {
            out.push((i, Event::Pass(pass)));
        }
        if q.end.is_some() {
            return;
        }
        if done > r.far + 0.3 { (r.far, r.idle) = (done, 0.0) } else { r.idle += STEP }
        if r.idle > 6.0 {
            self.rescue(i);
            out.push((i, Event::Back));
        }
    }

    /// Reloj de los patos.
    pub fn now(&self) -> f32 {
        self.now
    }

    /// Devuelve a uno al centro del río, donde iba.
    pub fn rescue(&mut self, i: usize) {
        let r = &mut self.riders[i];
        let done = (r.far + 1.0).max(0.0);
        let s = self.race.put(i, done);
        let at = s.beside(self.course.lane(done));
        r.boat = Canoe { flow: r.boat.flow * 0.5, ..Canoe::new(at, s.dir) };
        r.boat.vel = self.course.current(done, 0.0);
        r.old = (r.boat.pos, r.boat.yaw);
        (r.idle, r.safe) = (0.0, 1.0);
    }

    /// ¿Se ha acabado? En cuanto llegan todas las personas, no se espera a la CPU.
    pub fn over(&self, people: &[usize]) -> bool {
        (!people.is_empty() && self.race.home(people)) || self.race.done(GRACE) || self.race.clock > LIMIT
    }

    /// Corre lo que le falte a la CPU sin que se vea, para que nadie salga sin tiempo.
    pub fn hurry(&mut self, rules: &[Rule]) {
        let (mut quiet, from) = (vec![], self.race.clock);
        let bots: Vec<usize> = (0..self.riders.len()).filter(|i| rules[*i].bot).collect();
        while !self.race.home(&bots) && self.race.clock < from + 70.0 {
            // Quien es persona y no ha llegado se queda donde estaba.
            let ends: Vec<(usize, f32, f32)> = (0..self.riders.len()).filter(|i| !bots.contains(i)).map(|i| (i, self.race.runners[i].done, self.race.runners[i].best)).collect();
            self.step(rules, &mut quiet);
            quiet.clear();
            for (i, done, best) in ends {
                if self.race.runners[i].end.is_none() {
                    (self.race.runners[i].done, self.race.runners[i].best) = (done, best);
                }
            }
        }
    }
}

/// Sitio en la salida de cada uno: en línea, de orilla a orilla.
pub fn grid(course: &Course, i: usize, n: usize) -> (Vec3, Vec3) {
    let s = course.track.at(-4.0);
    let gap = (13.0 / (n as f32 - 1.0).max(1.0)).min(3.0);
    let side = (i as f32 - (n as f32 - 1.0) / 2.0) * gap;
    (s.beside(side), s.dir)
}

#[cfg(test)]
mod tests {
    use super::super::physics::BEAT;
    use super::*;

    fn bots(skills: &[f32]) -> Vec<Rule> {
        skills.iter().map(|s| Rule { bot: true, skill: *s, help: 0.0 }).collect()
    }

    /// Una persona de mentira: palada cada tanto, con su error, siguiendo la flecha.
    struct Person {
        /// Lo que se le va el compás, cada cuánto rema y a partir de qué desvío corrige.
        loose: f32,
        gap: f32,
        late: f32,
        wait: f32,
    }

    fn game(option: usize, person: Option<(&mut Person, f32)>, skills: &[f32], seed: u64) -> (Run, Vec<(usize, Event)>) {
        let n = skills.len() + person.is_some() as usize;
        let mut run = Run::new(option, n, seed);
        let mut rand = Rand(seed * 31 + 7);
        let mut rules = bots(skills);
        let mut who = person;
        if let Some((_, help)) = &who { rules.insert(0, Rule { bot: false, skill: 1.0, help: *help }) }
        let mut all = vec![];
        while !run.over(&[]) && run.race.clock < 200.0 {
            if let Some((p, _)) = &mut who {
                p.wait -= STEP;
                if p.wait <= 0.0 {
                    p.wait = (p.gap + p.loose * rand.noise()).max(0.2);
                    let (b, q) = (&run.riders[0].boat, &run.race.runners[0]);
                    let to = run.course.track.at(q.done + 11.0).beside(run.course.lane(q.done + 11.0));
                    let e = super::super::physics::off(b.yaw, to - b.pos);
                    let next = if b.last == Some(Side::Left) { Side::Right } else { Side::Left };
                    let side = if e.abs() > p.late { if e > 0.0 { Side::Right } else { Side::Left } } else { next };
                    if let Some(e) = run.paddle(0, side, 0.6) { all.push((0, e)) }
                }
            }
            all.extend(run.advance(STEP, &rules));
        }
        run.hurry(&rules);
        (run, all)
    }

    #[test]
    fn the_cpu_gets_home_in_every_course() {
        for option in 0..2 {
            let (run, all) = game(option, None, &[0.35, 0.62, 0.86, 1.0], 3);
            let times: Vec<f32> = (0..4).map(|i| run.race.time(i)).collect();
            println!("{option}: {times:?} golpes {:?} falladas {:?} perfectas {:?}", run.riders.iter().map(|r| r.hits).collect::<Vec<_>>(), run.riders.iter().map(|r| r.missed).collect::<Vec<_>>(), run.riders.iter().map(|r| r.perfect).collect::<Vec<_>>());
            assert!(run.race.runners.iter().all(|r| r.end.is_some()), "{times:?}");
            assert!(times.iter().all(|t| (45.0..140.0).contains(t)) && times[3] < times[0], "{times:?}");
            assert!(!all.iter().any(|e| e.1 == Event::Back), "ninguna se atasca");
        }
    }

    /// Ocho caben en la salida sin tocarse ni varar, y llegan todas.
    #[test]
    fn eight_fit_in_the_river() {
        for option in 0..2 {
            let c = course(option);
            let spots: Vec<Vec3> = (0..8).map(|i| grid(&c, i, 8).0).collect();
            let s = c.track.at(-4.0);
            assert!(spots.iter().all(|p| p.distance(s.pos) < s.half - 1.0), "{option}: río de {}", s.half);
            assert!((1..8).all(|i| spots[i].distance(spots[i - 1]) > 1.7), "{option}");
            let (run, all) = game(option, None, &[0.35, 0.5, 0.62, 0.7, 0.8, 0.86, 0.95, 1.0], 3);
            assert!(run.race.runners.iter().all(|r| r.end.is_some()), "{option}");
            let stuck = all.iter().filter(|e| e.1 == Event::Back).count();
            assert!(stuck <= 1, "{option}: {stuck} atascos");
        }
    }

    #[test]
    fn fast_and_slow_frames_play_the_same() {
        let go = |dt: f32| {
            let mut run = Run::new(1, 2, 9);
            let rules = bots(&[0.9, 0.5]);
            for _ in 0..(12.0 / dt).round() as usize { run.advance(dt, &rules); }
            run.race.runners[0].done
        };
        assert!((go(1.0 / 60.0) - go(1.0 / 20.0)).abs() < 1.5);
    }

    #[test]
    fn someone_who_does_nothing_still_drifts_home() {
        let mut run = Run::new(0, 1, 1);
        let rules = [Rule { bot: false, skill: 1.0, help: 1.0 }];
        for _ in 0..(60.0 / STEP) as usize { run.advance(STEP, &rules); }
        assert!(run.race.runners[0].done > 60.0, "{}", run.race.runners[0].done);
    }

    /// Una criatura gana en fácil las más de las veces; quien empieza, a veces en difícil, y quien
    /// domina la pala puede con la campeona sin que sea un paseo.
    #[test]
    fn every_level_has_someone_who_wins() {
        let wins = |option: usize, (loose, gap, late): (f32, f32, f32), help: f32, skills: [f32; 3]| {
            (1..=12).filter(|seed| game(option, Some((&mut Person { loose, gap, late, wait: 0.0 }, help)), &skills, *seed).0.race.place(0) == 1).count()
        };
        let (kid, adult, ace) = ((0.30, 0.95, 0.60), (0.14, 0.72, 0.28), (0.05, BEAT, 0.15));
        for option in 0..2 {
            let easy = wins(option, kid, HELP[0], [0.35; 3]);
            let medium = wins(option, adult, HELP[1], [0.62; 3]);
            let hard = wins(option, adult, HELP[2], [0.86; 3]);
            let queen = wins(option, ace, HELP[2], [1.0, 0.86, 0.86]);
            assert!(easy >= 7 && medium >= 6 && (1..=8).contains(&hard) && queen >= 3, "{option}: de 12, {easy} {medium} {hard} {queen}");
        }
    }

    #[test]
    #[ignore = "simulación larga"]
    fn canoes_balance() {
        for option in 0..2 {
            for (name, help, skills) in [("fácil", HELP[0], [0.35; 3]), ("medio", HELP[1], [0.62; 3]), ("difícil", HELP[2], [0.86; 3]), ("campeona", HELP[2], [1.0, 0.86, 0.86])] {
                let mut line = String::new();
                for (who, loose, gap, late) in [("cría", 0.30, 0.95, 0.60), ("adulto", 0.14, 0.72, 0.28), ("as", 0.05, BEAT, 0.15)] {
                    let (mut won, mut time, mut hits, mut missed, mut perfect) = (0, 0.0, 0, 0, 0);
                    for seed in 1..=10 {
                        let (run, _) = game(option, Some((&mut Person { loose, gap, late, wait: 0.0 }, help)), &skills, seed);
                        won += (run.race.place(0) == 1) as u32;
                        time += run.race.time(0);
                        hits += run.riders[0].hits;
                        missed += run.riders[0].missed;
                        perfect += run.riders[0].perfect;
                    }
                    line += &format!(" {who}: gana {}%, {:.0} s, golpes {:.1}, falladas {:.1}, perfectas {};", won * 10, time / 10.0, hits as f32 / 10.0, missed as f32 / 10.0, perfect / 10);
                }
                println!("{option} {name}:{line}");
            }
        }
    }
}
