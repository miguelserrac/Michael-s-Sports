//! La partida, sin pantalla: motos, boyas, rachas, burbujas, golpes, puestos y reapariciones.

use bevy::prelude::*;

use super::ai::{Pilot, Rand};
use super::course::{Course, bay, course};
use super::physics::{Drive, Jolt, STEP, Sea, Ski, TANK};
use crate::play::race::{Pass, Race, bump, draft};

/// Segundos que cuesta saltarse una boya en el eslalon.
pub const FINE: f32 = 2.0;
/// Racha a partir de la cual ya no se corre más.
pub const FULL: u32 = 12;
/// Lo que se espera al resto desde que llega el primero, y tope de la partida.
const GRACE: f32 = 25.0;
const LIMIT: f32 = 200.0;
/// Lo que tarda en volver una burbuja.
const REFILL: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Boya bien pasada: racha, y si ha sido rozándola.
    Buoy { k: usize, combo: u32, close: bool },
    Missed { k: usize },
    Bubble { k: usize },
    Jolt(Jolt),
    /// Choque: contra otro, una rampa o una roca.
    Crash { at: Vec3, hit: f32, with: Option<usize> },
    /// Ha vuelto a la pista.
    Back,
    Pass(Pass),
}

pub struct Rider {
    pub ski: Ski,
    /// Para dibujar entre paso y paso.
    old: (Vec3, f32),
    pub pilot: Pilot,
    /// Boyas pasadas o falladas desde la salida: la siguiente es `next % boyas`.
    pub next: usize,
    pub combo: u32,
    pub missed: u32,
    pub jumps: u32,
    pub metres: f32,
    /// Lento un rato por saltarse una boya en la carrera.
    pub slow: f32,
    /// Lejos del recorrido o sin avanzar.
    lost: f32,
    idle: f32,
    far: f32,
    side: f32,
}

pub struct Run {
    pub course: Course,
    pub race: Race,
    pub riders: Vec<Rider>,
    /// Segundos que le quedan a cada burbuja para volver.
    pub bubbles: Vec<f32>,
    pub rand: Rand,
    /// Tiempo sin gastar del último fotograma.
    left: f32,
}

/// Lo que decide el marco sobre cada uno.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// `None`: lo lleva la CPU.
    pub drive: Option<Drive>,
    /// Lo bien que juega la CPU.
    pub skill: f32,
    /// Ayuda de volante a las personas, de 0 a 1.
    pub help: f32,
}

impl Run {
    pub fn new(option: usize, n: usize, seed: u64) -> Self {
        let (track, course) = (course(option).track, course(option));
        let mut rand = Rand(seed | 1);
        let riders = (0..n)
            .map(|i| {
                let (at, dir) = grid(&course, i, n);
                let ski = Ski::new(at, dir);
                let mut pilot = Pilot::default();
                pilot.think(0.5, &mut rand);
                Rider { old: (ski.pos, ski.yaw), ski, pilot, next: 0, combo: 0, missed: 0, jumps: 0, metres: 0.0, slow: 0.0, lost: 0.0, idle: 0.0, far: 0.0, side: 0.0 }
            })
            .collect();
        Self { bubbles: vec![0.0; course.bubbles.len()], race: Race::new(track, n), course, riders, rand, left: 0.0 }
    }

    /// Avanza un fotograma. `now` es el segundo del oleaje al acabarlo y `boats`, los veleros.
    pub fn advance(&mut self, dt: f32, now: f32, rules: &[Rule], swell: &dyn Fn(f32, f32, f32) -> f32, boats: &dyn Fn(f32) -> [Vec3; 3]) -> Vec<(usize, Event)> {
        self.left += dt;
        let mut out = vec![];
        while self.left >= STEP {
            self.left -= STEP;
            self.step(now - self.left, rules, swell, &boats(now - self.left), &mut out);
        }
        out
    }

    /// Dónde dibujar a uno: posición y rumbo.
    pub fn pose(&self, i: usize) -> (Vec3, f32) {
        let (r, k) = (&self.riders[i], self.left / STEP);
        (r.old.0.lerp(r.ski.pos, k), r.old.1 + (r.ski.yaw - r.old.1) * k)
    }

    /// Boya que le toca a uno, si le queda alguna.
    pub fn target(&self, i: usize) -> Option<usize> {
        let n = self.course.buoys.len();
        let next = self.riders[i].next;
        (next < n * self.race.track.laps && self.race.runners[i].end.is_none()).then_some(next % n)
    }

    /// Por cuánto se multiplica la punta de uno.
    fn power(&self, i: usize, rule: &Rule, people: &[usize]) -> f32 {
        let r = &self.riders[i];
        let mut k = 1.0 + 0.012 * r.combo.min(FULL) as f32;
        if rule.drive.is_none() {
            // En los eslálones las personas se dejan algún segundo en las boyas; la CPU, casi nunca.
            k *= if self.course.race { 0.50 + 0.46 * rule.skill } else { 0.42 + 0.50 * rule.skill };
            k *= self.race.leash(i, people);
        }
        if self.course.race {
            let others = self.riders.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, o)| o.ski.pos);
            k *= 1.0 + 0.07 * draft(r.ski.pos, r.ski.dir(), others, 14.0);
        }
        if r.slow > 0.0 { k *= 0.6 }
        if self.race.runners[i].end.is_some() { k *= 0.6 }
        k
    }

    fn step(&mut self, t: f32, rules: &[Rule], swell: &dyn Fn(f32, f32, f32) -> f32, boats: &[Vec3], out: &mut Vec<(usize, Event)>) {
        let n = self.riders.len();
        self.race.tick(STEP);
        self.bubbles.iter_mut().for_each(|b| *b = (*b - STEP).max(0.0));
        let people: Vec<usize> = (0..n).filter(|i| rules[*i].drive.is_some()).collect();
        let sea = Sea { swell, ramps: &self.course.ramps, rollers: &self.course.rollers };
        for i in 0..n {
            let ended = self.race.runners[i].end.is_some();
            let mut power = self.power(i, &rules[i], &people);
            let done = self.race.runners[i].done;
            let r = &mut self.riders[i];
            r.old = (r.ski.pos, r.ski.yaw);
            let auto = r.pilot.drive(&self.course, &r.ski, done, r.next, boats, if ended { 0.7 } else { rules[i].skill });
            let drive = match rules[i].drive.filter(|_| !ended) {
                Some(d) => {
                    // Con el manillar casi recto, la ayuda acaba de enderezar hacia la buena trazada.
                    let k = rules[i].help * (1.0 - d.wheel.abs()).max(0.0);
                    if d.gas { Drive { wheel: (d.wheel + auto.wheel * k).clamp(-1.0, 1.0), ..d } } else { d }
                }
                None => auto,
            };
            r.slow = (r.slow - STEP).max(0.0);
            if r.ski.boost > 0.0 { power = power.max(1.0) }
            if let Some(j) = r.ski.step(drive, power, &sea, t) {
                if let Jolt::Land { air, clean, .. } = j && air > 0.3 {
                    r.jumps += 1;
                    r.ski.tank = (r.ski.tank + if clean && air > 0.6 { 0.2 } else { 0.05 }).min(TANK);
                }
                if matches!(j, Jolt::Spill) { r.combo = 0 }
                out.push((i, Event::Jolt(j)));
            }
            for ramp in &self.course.ramps {
                if let Some(hit) = r.ski.slip_off(ramp) && hit > 2.0 {
                    out.push((i, Event::Crash { at: r.ski.pos, hit, with: None }));
                }
            }
            let rocks = self.course.rocks.iter().map(|(p, q)| (*p, q + 1.0)).chain(boats.iter().map(|p| (*p, 4.6)));
            for (at, q) in rocks {
                if let Some(hit) = r.ski.shove(at, q) && hit > 2.0 {
                    out.push((i, Event::Crash { at: r.ski.pos, hit, with: None }));
                }
            }
            // Las boyas son blandas: se apartan y frenan un poco.
            for b in &self.course.buoys {
                let d = (r.ski.pos - b.at).with_y(0.0);
                if d.length() < 1.1 && r.ski.pos.y < 1.4 {
                    let hit = -r.ski.vel.dot(d.normalize_or(Vec3::X));
                    if hit > 2.0 {
                        r.ski.vel *= 0.86;
                        r.ski.pos += d.normalize_or(Vec3::X) * (1.1 - d.length());
                        out.push((i, Event::Crash { at: b.at, hit: hit * 0.4, with: None }));
                    }
                }
            }
            // La orilla devuelve sin golpe.
            let (c, wide) = bay();
            let off = (r.ski.pos - c).with_y(0.0);
            if off.length() > wide - 2.0 {
                let n = off.normalize();
                r.ski.pos -= n * (off.length() - wide + 2.0).min(0.3);
                r.ski.vel -= n * r.ski.vel.dot(n).max(0.0) * 0.2;
            }
        }
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = self.riders.split_at_mut(j);
                let (a, b) = (&mut a[i].ski, &mut b[0].ski);
                if let Some(hit) = bump((&mut a.pos, &mut a.vel), (&mut b.pos, &mut b.vel), 1.9) && hit > 1.5 {
                    let at = (a.pos + b.pos) / 2.0;
                    out.push((i, Event::Crash { at, hit, with: Some(j) }));
                }
            }
        }
        for i in 0..n {
            self.follow(i, rules[i].skill, out);
        }
    }

    /// Lo que se cuenta tras moverse: boyas, burbujas, vueltas y si se ha perdido.
    fn follow(&mut self, i: usize, skill: f32, out: &mut Vec<(usize, Event)>) {
        let len = self.race.track.lap_length();
        let nb = self.course.buoys.len();
        let r = &mut self.riders[i];
        if self.race.runners[i].end.is_none() {
            r.metres += r.ski.speed() * STEP;
        }
        let pass = self.race.follow(i, r.ski.pos, STEP);
        let (done, side) = (self.race.runners[i].done, self.race.runners[i].side);
        let ended = self.race.runners[i].end.is_some();
        while r.next < nb * self.race.track.laps {
            let k = r.next % nb;
            let b = self.course.buoys[k];
            let at = (r.next / nb) as f32 * len + b.s;
            if done < at {
                break;
            }
            let gap = (side - b.side) * b.way();
            r.next += 1;
            r.pilot.think(skill, &mut self.rand);
            if (0.0..16.0).contains(&gap) {
                r.combo += 1;
                let close = gap < 3.0;
                r.ski.tank = (r.ski.tank + if close { 0.20 } else { 0.10 }).min(TANK);
                out.push((i, Event::Buoy { k, combo: r.combo, close }));
            } else {
                (r.combo, r.missed) = (0, r.missed + 1);
                if self.course.race { r.slow = 1.6 } else { self.race.runners[i].penalty += FINE }
                out.push((i, Event::Missed { k }));
            }
        }
        (r.far, r.side) = (r.far.max(done), side);
        for (k, p) in self.course.bubbles.iter().enumerate() {
            if self.bubbles[k] <= 0.0 && p.distance(r.ski.pos + Vec3::Y * 0.7) < 1.9 {
                self.bubbles[k] = REFILL;
                r.ski.tank = (r.ski.tank + 0.4).min(TANK);
                out.push((i, Event::Bubble { k }));
            }
        }
        if pass != Pass::On {
            out.push((i, Event::Pass(pass)));
        }
        if ended {
            return;
        }
        r.lost = if side.abs() > 38.0 { r.lost + STEP } else { 0.0 };
        r.idle = if done < r.far - 1.0 || self.race.runners[i].stuck > 0.0 { r.idle + STEP } else { 0.0 };
        if r.lost > 2.5 || r.idle > 7.0 {
            self.rescue(i);
            out.push((i, Event::Back));
        }
    }

    /// Devuelve a uno al recorrido, donde iba, ya en marcha.
    pub fn rescue(&mut self, i: usize) {
        let r = &mut self.riders[i];
        let done = (r.far - 2.0).max(0.0);
        let s = self.race.put(i, done);
        let tank = r.ski.tank;
        r.ski = Ski::new(s.pos, s.dir);
        r.ski.tank = tank;
        r.ski.vel = s.dir * 7.0;
        r.old = (r.ski.pos, r.ski.yaw);
        (r.lost, r.idle, r.combo) = (0.0, 0.0, 0);
    }

    /// ¿Se ha acabado? En cuanto llegan todas las personas, no se espera a la CPU.
    pub fn over(&self, people: &[usize]) -> bool {
        (!people.is_empty() && self.race.home(people)) || self.race.done(GRACE) || self.race.clock > LIMIT
    }

    /// Corre lo que le falte a la CPU sin que se vea, para que nadie salga sin tiempo.
    pub fn hurry(&mut self, rules: &[Rule], swell: &dyn Fn(f32, f32, f32) -> f32) {
        let (mut quiet, from) = (vec![], self.race.clock);
        // Quien es persona y no ha llegado se queda donde estaba.
        let bots: Vec<usize> = (0..self.riders.len()).filter(|i| rules[*i].drive.is_none()).collect();
        while !self.race.home(&bots) && self.race.clock < from + 60.0 {
            let ends: Vec<(usize, f32, f32)> = (0..self.riders.len()).filter(|i| !bots.contains(i)).map(|i| (i, self.race.runners[i].done, self.race.runners[i].best)).collect();
            self.step(self.race.clock, rules, swell, &[], &mut quiet);
            quiet.clear();
            for (i, done, best) in ends {
                if self.race.runners[i].end.is_none() {
                    (self.race.runners[i].done, self.race.runners[i].best) = (done, best);
                }
            }
        }
    }
}

/// Sitio en la salida de cada uno: todos en línea, con sitio de sobra.
pub fn grid(course: &Course, i: usize, n: usize) -> (Vec3, Vec3) {
    let s = course.track.at(-6.0);
    let side = (i as f32 - (n as f32 - 1.0) / 2.0) * 4.0;
    (s.beside(side).with_y(0.0), s.dir)
}
