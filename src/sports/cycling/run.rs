//! La etapa, sin pantalla: quién va dónde, rebufo, roces, botellines y llegada.

use bevy::prelude::*;

use super::ai::{Pilot, Rand, Sight};
use super::course::Course;
use super::physics::{Cadence, Legs, PACE, STEP, Way, bank};
use crate::motion::Side;
use crate::play::race::{Pass, Race, draft};

/// Lo que se espera a las demás personas desde que llega la primera.
const GRACE: f32 = 60.0;
/// Lo que tarda en volver un botellín.
const REFILL: f32 = 5.0;
/// Giro del manillar a tope, en radianes respecto a la carretera.
const TURN: f32 = 0.40;
/// Sitio que ocupa cada uno: a lo largo y a lo ancho.
const LONG: f32 = 1.75;
const WIDE: f32 = 0.66;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Drink(usize),
    /// Se ha quedado vacío.
    Blown,
    /// Roce con otro.
    Rub(usize),
    /// Se ha arrimado al bordillo.
    Edge,
    /// Ha dejado atrás a este por primera vez.
    Overtake(usize),
    Finish(usize),
}

pub struct Rider {
    pub legs: Legs,
    pub cadence: Cadence,
    pub pilot: Pilot,
    /// Metros desde la salida y a la derecha del eje.
    pub done: f32,
    pub side: f32,
    /// Rumbo respecto a la carretera, y manillar de −1 a 1.
    pub yaw: f32,
    pub wheel: f32,
    /// Lo tumbado que va, en radianes.
    pub bank: f32,
    pub crank: f32,
    pub draft: f32,
    pub blows: u32,
    /// A quién ha adelantado: 1, lo llevaba delante; 2, ya lo ha pasado.
    passed: Vec<u8>,
    /// Descanso entre avisos de roce.
    calm: f32,
    old: (f32, f32),
}

impl Rider {
    pub fn overtakes(&self) -> usize {
        self.passed.iter().filter(|p| **p == 2).count()
    }
}

/// Lo que decide el marco sobre cada uno de los que tienen asiento.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rule {
    /// Manillar de la persona que lo lleva. `None`: la CPU.
    pub wheel: Option<f32>,
    /// Ayuda en las curvas, de 0 a 1, y fuerza de más.
    pub help: f32,
    pub extra: f32,
}

pub struct Run {
    pub course: Course,
    pub race: Race,
    pub riders: Vec<Rider>,
    pub bottles: Vec<f32>,
    /// Cuántos tienen asiento: los demás son pelotón.
    pub seats: usize,
    rand: Rand,
    left: f32,
}

/// Ciclistas de más según cuántos juegan: con la pantalla partida hay que dibujarlos varias veces.
pub fn peloton(seats: usize) -> usize {
    match seats {
        1 => 13,
        2 => 9,
        3 => 7,
        n => 10 - n.min(8),
    }
}

impl Run {
    /// `skills`: lo bien que corre cada asiento si lo lleva la CPU. `level`, el nivel del pelotón.
    pub fn new(course: Course, skills: &[f32], level: f32, seed: u64) -> Self {
        let mut rand = Rand(seed | 1);
        let (seats, extra) = (skills.len(), peloton(skills.len()));
        let n = seats + extra;
        let riders = (0..n)
            .map(|i| {
                // El pelotón va de los que se descuelgan a los que mandan.
                let skill = skills.get(i).copied().unwrap_or_else(|| {
                    let k = (i - seats) as f32 / (extra - 1).max(1) as f32;
                    (level - 0.38 + 0.52 * k + rand.span(-0.04, 0.04)).clamp(0.0, 1.0)
                });
                let (done, side) = Self::start(i, seats, extra);
                Rider {
                    legs: Legs::default(), cadence: Cadence::default(), pilot: Pilot::new(skill, &mut rand), done, side, yaw: 0.0, wheel: 0.0, bank: 0.0,
                    crank: rand.span(0.0, 6.0), draft: 0.0, blows: 0, passed: vec![0; n], calm: 0.0, old: (done, side),
                }
            })
            .collect();
        Self { bottles: vec![0.0; course.bottles.len()], race: Race::new(course.copy(), n), course, riders, seats, rand, left: 0.0 }
    }

    /// Sitio en la parrilla: quienes juegan, juntos en la última fila; el pelotón, delante, con los
    /// mejores primero.
    pub fn start(i: usize, seats: usize, extra: usize) -> (f32, f32) {
        const ROW: f32 = 2.6;
        let rows = extra.div_ceil(4);
        if i < seats {
            // Todos en la misma fila, aunque sean ocho: en el puente quedan 3,65 m a cada lado.
            let gap = (7.2 / (seats as f32 - 1.0).max(1.0)).min(1.7);
            (-2.0 - rows as f32 * ROW, (i as f32 - (seats as f32 - 1.0) / 2.0) * gap)
        } else {
            let k = extra - 1 - (i - seats);
            let (row, col) = (k / 4, k % 4);
            let shift = if row % 2 == 0 { -0.4 } else { 0.4 };
            (-1.5 - row as f32 * ROW, (col as f32 - 1.5) * 1.75 + shift)
        }
    }

    pub fn stroke(&mut self, i: usize, side: Side, force: f32) {
        self.riders[i].cadence.stroke(side, force);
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

    /// Metros y lado de uno en este instante, entre paso y paso.
    pub fn at(&self, i: usize) -> (f32, f32) {
        let (r, k) = (&self.riders[i], self.left / STEP);
        (r.old.0 + (r.done - r.old.0) * k, r.old.1 + (r.side - r.old.1) * k)
    }

    pub fn ended(&self, i: usize) -> bool {
        self.race.runners[i].end.is_some()
    }

    fn sight(&self, i: usize) -> Sight {
        let r = &self.riders[i];
        let ahead = self
            .riders
            .iter()
            .enumerate()
            .filter(|(j, o)| *j != i && (0.3..9.0).contains(&(o.done - r.done)) && (o.side - r.side).abs() < 0.95)
            .min_by(|a, b| a.1.done.total_cmp(&b.1.done))
            .map(|(_, o)| (o.done - r.done, o.side, o.legs.speed));
        let bottle = self.course.bottles.iter().zip(&self.bottles).filter(|(b, t)| **t <= 0.0 && b.done > r.done + 1.0).map(|(b, _)| (b.done - r.done, b.side)).min_by(|a, b| a.0.total_cmp(&b.0));
        Sight {
            speed: r.legs.speed,
            side: r.side,
            room: self.course.room(r.done),
            good: self.course.good_side(r.done + 8.0),
            stamina: r.legs.stamina,
            draft: r.draft,
            slope: self.course.shape(r.done).1,
            left: self.race.left(i),
            ahead,
            bottle,
        }
    }

    fn step(&mut self, rules: &[Rule], out: &mut Vec<(usize, Event)>) {
        self.race.tick(STEP);
        self.bottles.iter_mut().for_each(|b| *b = (*b - STEP).max(0.0));
        let n = self.riders.len();
        let people: Vec<usize> = (0..self.seats).filter(|i| rules[*i].wheel.is_some()).collect();
        // En la recta de la carretera, a lo largo es −Z y a la derecha, +X.
        let flat = |r: &Rider| Vec3::new(r.side, 0.0, -r.done);
        let places: Vec<Vec3> = self.riders.iter().map(flat).collect();
        for i in 0..n {
            let rule = rules.get(i).copied().unwrap_or_default();
            let ended = self.ended(i);
            let sight = self.sight(i);
            let leash = self.race.leash(i, &people);
            let r = &mut self.riders[i];
            r.old = (r.done, r.side);
            r.calm = (r.calm - STEP).max(0.0);
            r.draft = draft(places[i], Vec3::NEG_Z, places.iter().enumerate().filter(|(j, _)| *j != i).map(|p| *p.1), 9.0);
            let (bend, slope) = self.course.shape(r.done);
            let v = r.legs.speed;
            // En curva la bici se va hacia fuera: hay que inclinarse.
            let drift = -v * v * bend * 0.34;
            let (mut want, wheel, strong);
            if let Some(w) = rule.wheel.filter(|_| !ended) {
                r.cadence.tick(STEP);
                want = r.cadence.push();
                // Quien no pedalea no se queda tirado: la bici rueda suave.
                if r.cadence.idle() > 2.5 {
                    want = want.max(0.40);
                }
                let near = (r.side.abs() - (sight.room - 0.9)).max(0.0) * r.side.signum();
                let auto = -drift * rule.help - near * 1.6 * rule.help;
                wheel = w + auto / (v.max(3.0) * TURN);
                strong = 1.0 + rule.extra;
            } else {
                let to;
                (want, to) = r.pilot.ride(&sight, STEP, &mut self.rand);
                strong = r.pilot.strong() * leash;
                if ended {
                    // Pasada la meta, a rodar y a pararse un poco más allá.
                    let rest = (self.course.track.length + 46.0 + 4.0 * self.race.place(i).min(8) as f32 - r.done).max(0.0);
                    want = if v > (rest * 0.45).min(7.0) { 0.0 } else { 0.5 };
                    if v > 1.2 * (2.0 * 1.6 * rest).sqrt().min(9.0) { r.legs.speed = (v - 3.0 * STEP).max(0.0) }
                    if rest <= 0.0 { r.legs.speed = (v - 4.0 * STEP).max(0.0) }
                }
                let lat = ((to - r.side) * 1.1).clamp(-2.4, 2.4);
                wheel = (lat - drift) / (v.max(3.0) * TURN);
                // Los pedales van a su paso.
                let pace = PACE * want.max(0.0).powf(0.7);
                r.cadence.rate += (pace - r.cadence.rate) * 3.0 * STEP;
            }
            r.wheel += (wheel.clamp(-1.0, 1.0) - r.wheel) * (1.0 - (-7.0 * STEP).exp());
            let yaw = r.yaw;
            r.yaw += (r.wheel * TURN - r.yaw) * (1.0 - (-6.0 * STEP).exp());
            let rough = r.side.abs() > sight.room - 0.04;
            if r.legs.step(want, strong, Way { slope, draft: r.draft, rough }, STEP) {
                r.blows += 1;
                out.push((i, Event::Blown));
            }
            let v = r.legs.speed;
            r.done += v * r.yaw.cos() / (1.0 - r.side * bend).max(0.5) * STEP;
            r.side += (v * r.yaw.sin() + drift) * STEP;
            if r.side.abs() > sight.room {
                r.side = sight.room.copysign(r.side);
                if r.calm <= 0.0 && rule.wheel.is_some() && v > 5.0 {
                    r.calm = 0.5;
                    out.push((i, Event::Edge));
                }
            }
            let turn = bend * v + (r.yaw - yaw) / STEP;
            r.bank += (bank(v, turn * 1.5) - r.bank) * (1.0 - (-5.0 * STEP).exp());
            r.crank = (r.crank + if want > 0.08 { std::f32::consts::PI * r.cadence.rate * STEP } else { 0.0 }).rem_euclid(std::f32::consts::TAU);
        }
        self.jostle(rules, out);
        for i in 0..n {
            let r = &self.riders[i];
            let (pos, _) = self.course.spot(r.done, r.side);
            if let Pass::Finish(_) = self.race.follow(i, pos, STEP) {
                // El puesto, por el instante de la raya, no por el orden en que se miran.
                out.push((i, Event::Finish(1 + (0..n).filter(|j| *j != i && self.race.runners[*j].end.is_some_and(|e| e < self.race.time(i))).count())));
            }
            for (k, b) in self.course.bottles.iter().enumerate() {
                let r = &mut self.riders[i];
                // Una persona lo coge siempre que pase cerca; la CPU, si le hace falta.
                let person = rules.get(i).is_some_and(|r| r.wheel.is_some());
                if self.bottles[k] <= 0.0 && (r.done - b.done).abs() < 0.8 && (r.side - b.side).abs() < if person { 1.05 } else { 0.5 } && (person || r.legs.stamina < 0.7) {
                    self.bottles[k] = REFILL;
                    r.legs.drink();
                    out.push((i, Event::Drink(k)));
                }
            }
        }
        for i in 0..n {
            for j in 0..n {
                if i == j || self.ended(i) { continue }
                let gap = self.riders[j].done - self.riders[i].done;
                let p = &mut self.riders[i].passed[j];
                if *p == 0 && gap > 1.5 { *p = 1 }
                if *p == 1 && gap < -1.5 {
                    *p = 2;
                    out.push((i, Event::Overtake(j)));
                }
            }
        }
    }

    /// Nadie atraviesa a nadie: se apartan a los lados y quien va detrás no puede empujar.
    fn jostle(&mut self, rules: &[Rule], out: &mut Vec<(usize, Event)>) {
        let n = self.riders.len();
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = self.riders.split_at_mut(j);
                let (a, b) = (&mut a[i], &mut b[0]);
                let (along, across) = (b.done - a.done, b.side - a.side);
                if along.abs() >= LONG || across.abs() >= WIDE {
                    continue;
                }
                let way = if across.abs() > 0.02 { across.signum() } else if (i + j) % 2 == 0 { 1.0 } else { -1.0 };
                let push = (WIDE - across.abs()).min(1.6 * STEP) / 2.0;
                a.side -= way * push;
                b.side += way * push;
                let (back, front) = if along > 0.0 { (a, b) } else { (b, a) };
                let over = back.legs.speed - front.legs.speed;
                if over > 0.0 && across.abs() < 0.4 && along.abs() > 0.7 {
                    // El de detrás se frena casi del todo; el de delante nota un empujoncito.
                    back.legs.speed -= over * 0.2;
                    front.legs.speed += over * 0.03;
                }
                if back.calm <= 0.0 && [i, j].iter().any(|k| rules.get(*k).is_some_and(|r| r.wheel.is_some())) {
                    (back.calm, front.calm) = (0.9, 0.9);
                    out.push((i, Event::Rub(j)));
                }
            }
        }
        for r in &mut self.riders {
            let room = self.course.room(r.done);
            r.side = r.side.clamp(-room, room);
        }
    }

    /// ¿Se ha acabado para la gente? Con los segundos que hace que ha llegado la última persona.
    pub fn over(&self, people: &[usize], linger: f32) -> bool {
        let clock = self.race.clock;
        let ends: Vec<f32> = people.iter().filter_map(|i| self.race.runners[*i].end).collect();
        let (first, last) = (ends.iter().copied().fold(f32::MAX, f32::min), ends.iter().copied().fold(0.0, f32::max));
        clock > self.course.limit() || (ends.len() == people.len() && !people.is_empty() && clock > last + linger) || clock > first + GRACE || (people.is_empty() && self.race.done(3.0))
    }

    /// Segundos en meta de uno de los asientos. A una CPU que aún no ha llegado se le calcula por
    /// lo que llevaba; una persona que no llega se queda sin marca.
    pub fn time(&self, i: usize, person: bool) -> Option<f32> {
        let r = &self.race.runners[i];
        r.end.or_else(|| (!person && r.best > 1.0).then(|| self.race.clock + self.race.left(i) / (r.best / self.race.clock.max(1.0)).max(5.0)))
    }

    /// Velocidad media de una etapa hecha en `t` segundos, en km/h.
    pub fn mean(&self, t: f32) -> f32 {
        self.course.track.length / t.max(1.0) * 3.6
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::sports::cycling::course::plain;

    /// Una persona de mentira: a qué ritmo pedalea, si sabe dosificar y si gira.
    #[derive(Clone, Copy)]
    pub struct Dummy {
        pub rate: f32,
        pub clever: bool,
        pub steer: f32,
    }

    /// Una etapa entera. Devuelve la carrera y los puestos por orden de asiento.
    pub fn stage(option: usize, people: &[Dummy], bots: &[f32], level: f32, help: f32, extra: f32, seed: u64) -> (Run, Vec<(usize, Event)>) {
        let skills: Vec<f32> = people.iter().map(|_| 0.5).chain(bots.iter().copied()).collect();
        let mut run = Run::new(plain(option), &skills, level, seed);
        let who: Vec<usize> = (0..people.len()).collect();
        let (mut log, mut beat, mut side) = (vec![], vec![0.0f32; people.len()], Side::Left);
        while !run.over(&who, 3.0) {
            let mut rules = vec![Rule { help, extra, ..default() }; skills.len()];
            for (i, p) in people.iter().enumerate() {
                let s = run.sight(i);
                let sprint = p.clever && s.left < 190.0 && s.stamina > 0.05;
                let rate = if sprint { p.rate + 1.7 } else if p.clever && s.stamina > 0.85 { p.rate + 0.75 } else { p.rate };
                beat[i] += rate / 20.0;
                if beat[i] > 1.0 && rate > 0.0 {
                    beat[i] -= 1.0;
                    side = side.other();
                    run.stroke(i, side, 0.7);
                }
                let to = s.bottle.filter(|b| p.clever && b.0 < 40.0).map_or(s.ahead.map_or(s.good, |a| a.1), |b| b.1);
                rules[i].wheel = Some(((to - s.side) * 0.35).clamp(-1.0, 1.0) * p.steer);
            }
            log.extend(run.advance(0.05, &rules));
        }
        (run, log)
    }

    const FAMILY: Dummy = Dummy { rate: 1.9, clever: false, steer: 0.5 };
    const CLEVER: Dummy = Dummy { rate: 2.4, clever: true, steer: 1.0 };

    #[test]
    fn a_stage_ends_with_everybody_somewhere_sensible() {
        let (run, log) = stage(0, &[FAMILY], &[], 0.35, 1.0, 0.05, 5);
        let t = run.race.runners[0].end.expect("quien pedalea, llega");
        assert!((90.0..150.0).contains(&t), "{t}");
        assert!(run.riders.iter().all(|r| r.side.abs() < 4.7 && r.done > 900.0));
        assert!(log.iter().any(|e| matches!(e, (0, Event::Finish(_)))));
        assert!(run.riders.iter().all(|r| r.legs.speed.is_finite()));
    }

    /// Ocho personas salen juntas, sin pisarse y dentro de la calzada, también en el puente; y llegan.
    #[test]
    fn eight_start_side_by_side_and_get_home() {
        for option in 0..3 {
            let run = Run::new(plain(option), &[0.6; 8], 0.62, 4);
            for i in 0..8 {
                let (a, r) = (&run.riders[i], run.course.room(run.riders[i].done));
                assert!(a.side.abs() <= r && a.done == run.riders[0].done, "{option}: {} de {r}", a.side);
                assert!((0..i).all(|j| (run.riders[j].side - a.side).abs() > WIDE * 1.3));
            }
        }
        let (run, _) = stage(0, &[FAMILY, CLEVER, FAMILY, CLEVER, FAMILY, CLEVER, FAMILY, CLEVER], &[], 0.62, 0.8, 0.02, 8);
        assert!((0..8).all(|i| run.race.runners[i].end.is_some()), "llegan las ocho");
    }

    #[test]
    fn whoever_does_nothing_still_rolls_home_or_time_runs_out() {
        let (run, _) = stage(0, &[Dummy { rate: 0.0, clever: false, steer: 0.0 }], &[], 0.35, 1.0, 0.05, 6);
        assert!(run.race.clock <= run.course.limit() + 5.0 && run.riders[0].done > 700.0, "{} {}", run.race.clock, run.riders[0].done);
        assert!(run.race.runners[0].stuck < 1.0, "nadie se queda atascado");
    }

    /// Puesto medio de una persona en varias etapas.
    fn rank(option: usize, p: Dummy, level: f32, extra: f32, help: f32) -> (f32, f32) {
        let n = 6;
        let v: Vec<(f32, f32)> = (0..n)
            .map(|k| {
                let (run, _) = stage(option, &[p], &[], level, help, extra, 11 + k * 97);
                (run.race.place(0) as f32, run.race.time(0))
            })
            .collect();
        (v.iter().map(|x| x.0).sum::<f32>() / n as f32, v.iter().map(|x| x.1).sum::<f32>() / n as f32)
    }

    /// Quien juega bien consigue las insignias de una etapa.
    #[test]
    fn badges_can_be_won() {
        let (run, _) = stage(0, &[Dummy { rate: 2.5, ..CLEVER }], &[], 0.62, 0.8, 0.02, 3);
        assert!(run.race.time(0) < crate::sports::cycling::FAST, "{}", run.race.time(0));
        assert!(run.riders[0].blows == 0);
        // Adelantar a muchos, en la etapa larga y contra gente floja.
        assert!(run.riders[0].overtakes() >= 12, "{}", run.riders[0].overtakes());
    }

    #[test]
    #[ignore = "larga: para ajustar los niveles"]
    fn table() {
        for option in 0..3 {
            for (name, level, extra, help) in [("fácil", 0.35, 0.05, 1.0), ("medio", 0.62, 0.02, 0.8), ("difícil", 0.86, 0.0, 0.6)] {
                let (a, b) = (rank(option, FAMILY, level, extra, help), rank(option, CLEVER, level, extra, help));
                println!("etapa {option} {name}: familia {:.1}.º {:.0} s · con cabeza {:.1}.º {:.0} s", a.0, a.1, b.0, b.1);
            }
        }
        for skill in [0.35, 0.62, 0.86, 1.0] {
            let wins = (0..8).filter(|k| { let (r, _) = stage(0, &[CLEVER], &[skill], 0.62, 0.8, 0.02, 31 + k * 41); r.race.place(0) < r.race.place(1) }).count();
            println!("con cabeza contra {skill}: gana {wins} de 8");
        }
    }
}
