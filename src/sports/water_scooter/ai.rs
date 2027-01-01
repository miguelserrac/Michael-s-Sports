//! Cómo conduce la CPU, y la ayuda de volante a quien empieza: las dos siguen la buena trazada.

use bevy::prelude::*;

use super::course::Course;
use super::physics::{Drive, Ski};
use crate::play::race::steer;

/// Azar con semilla, para que las pruebas salgan siempre igual.
pub struct Rand(pub u64);

impl Rand {
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn gauss(&mut self, sd: f32) -> f32 {
        ((0..6).map(|_| self.unit()).sum::<f32>() - 3.0) * sd * std::f32::consts::SQRT_2
    }
}

/// Lo que tiene en la cabeza quien conduce solo.
#[derive(Clone, Debug, Default)]
pub struct Pilot {
    /// Metros que se va a equivocar en la próxima boya, y cuánto le deja.
    err: f32,
    room: f32,
    /// Con ganas de gastar un turbo.
    bold: bool,
    /// Volante del paso anterior: nadie gira de golpe.
    wheel: f32,
}

impl Pilot {
    /// Piensa la próxima boya.
    pub fn think(&mut self, skill: f32, rand: &mut Rand) {
        let clumsy = 1.0 - skill.clamp(0.0, 1.0);
        self.room = 2.0 + 1.8 * clumsy;
        self.err = rand.gauss(0.25 + 1.9 * clumsy);
        self.bold = rand.unit() < 1.2 * skill - 0.3;
    }

    pub fn drive(&mut self, c: &Course, ski: &Ski, done: f32, next: usize, boats: &[Vec3], skill: f32) -> Drive {
        let len = c.track.lap_length();
        let v = ski.speed();
        let ahead = 6.0 + v * 0.62;
        let s = done + ahead;
        // El sitio bueno a esa distancia puede ser ya el de la boya de después.
        let n = c.buoys.len();
        let at = |k: usize| (k / n) as f32 * len + c.buoys[k % n].s;
        let mut k = next;
        while at(k) < s && k < next + 3 { k += 1 }
        let side = c.ideal(s.rem_euclid(len), k, self.room) + self.err;
        let mut to = c.track.at(s).beside(side);
        for b in boats {
            // Un velero en el camino se bordea por donde haya más sitio.
            let d = (to - *b).with_y(0.0);
            if d.length() < 8.0 {
                to += d.normalize_or(Vec3::X) * (8.0 - d.length());
            }
        }
        let f = if v > 3.0 { (ski.dir() * 0.5 + ski.vel.with_y(0.0) / v * 0.5).normalize_or(ski.dir()) } else { ski.dir() };
        let want = steer(ski.pos, f, to, 0.62);
        // Los reflejos dependen de lo bien que juega.
        self.wheel += (want - self.wheel) * (0.10 + 0.22 * skill);
        let sharp = want.abs() > 0.85 && v > 12.0;
        Drive { wheel: self.wheel, gas: !sharp, turbo: self.bold && want.abs() < 0.3 && ski.tank >= 1.0 && v > 9.0 && ski.air == 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::super::physics::Jolt;
    use super::super::run::{Event, Rule, Run};
    use super::*;
    use crate::play::race::Pass;

    const CALM: fn(f32, f32, f32) -> f32 = |_, _, _| 0.0;

    /// Personas de mentira: criatura de siete años, adulto que empieza y quien ya le ha cogido el truco.
    #[derive(Clone, Copy)]
    struct Fake {
        /// Error al apuntar (m), retraso (0–1 por paso) y cada cuánto usa el turbo.
        sloppy: f32,
        slow: f32,
        turbo: bool,
        help: f32,
    }

    const KID: Fake = Fake { sloppy: 3.4, slow: 0.05, turbo: false, help: 0.35 };
    const ADULT: Fake = Fake { sloppy: 1.7, slow: 0.09, turbo: true, help: 0.2 };
    const ACE: Fake = Fake { sloppy: 0.5, slow: 0.2, turbo: true, help: 0.0 };

    /// Una partida entera: el 0 es la persona, si la hay. Devuelve el puesto y los tiempos.
    fn play(option: usize, who: Option<Fake>, skills: &[f32], seed: u64) -> (Run, Vec<(usize, Event)>) {
        let n = skills.len();
        let mut run = Run::new(option, n, seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut rules: Vec<Rule> = skills.iter().map(|s| Rule { drive: None, skill: *s, help: 0.0 }).collect();
        let (mut mind, mut hand, mut seen, mut rand) = (Pilot::default(), 0.0f32, 99, Rand(seed * 77 + 5));
        let mut all = vec![];
        let people: Vec<usize> = who.iter().map(|_| 0).collect();
        while !run.over(&people) {
            if let Some(f) = who {
                let r = &run.riders[0];
                if r.next != seen {
                    seen = r.next;
                    (mind.err, mind.room) = (rand.gauss(f.sloppy), 3.0);
                }
                let d = mind.drive(&run.course, &r.ski, run.race.runners[0].done, r.next, &[], 1.0);
                hand += (d.wheel - hand) * f.slow;
                rules[0] = Rule { drive: Some(Drive { wheel: hand, gas: true, turbo: f.turbo && d.wheel.abs() < 0.3 && rand.unit() < 0.02 }), skill: 0.0, help: f.help };
            }
            all.extend(run.advance(1.0 / 60.0, run.race.clock, &rules, &CALM, &|_| [Vec3::splat(1e6); 3]));
        }
        run.hurry(&rules, &CALM);
        (run, all)
    }

    #[test]
    fn the_cpu_finishes_every_course_without_getting_lost() {
        for option in 0..3 {
            for skill in [0.35, 1.0] {
                let (run, seen) = play(option, None, &[skill; 4], 3);
                assert!(run.race.runners.iter().all(|r| r.end.is_some()), "{option} {skill}");
                assert!(!seen.iter().any(|e| e.1 == Event::Back), "{option} {skill}: se pierde");
                assert_eq!(seen.iter().filter(|e| matches!(e.1, Event::Pass(Pass::Finish(_)))).count(), 4);
            }
        }
    }

    /// Con ocho en la salida hay más roces, pero nadie se queda por el camino.
    #[test]
    fn eight_race_without_getting_lost() {
        for option in 0..3 {
            let (run, seen) = play(option, None, &[0.35, 0.5, 0.62, 0.7, 0.8, 0.86, 0.95, 1.0], 3);
            assert!(run.race.runners.iter().all(|r| r.end.is_some()), "{option}");
            assert!(seen.iter().filter(|e| e.1 == Event::Back).count() <= 1, "{option}: se pierden");
        }
    }

    #[test]
    fn fast_and_slow_frames_play_the_same() {
        let run = |fps: f32| {
            let mut run = Run::new(0, 2, 9);
            let rules = [Rule { drive: None, skill: 0.8, help: 0.0 }; 2];
            for _ in 0..(20.0 * fps) as usize {
                run.advance(1.0 / fps, run.race.clock, &rules, &CALM, &|_| [Vec3::splat(1e6); 3]);
            }
            run.race.runners[0].done
        };
        let (a, b) = (run(60.0), run(20.0));
        assert!((a - b).abs() < 3.0, "{a} {b}");
    }

    /// En qué boyas falla quien conduce bien: si una se lleva todos los fallos, está mal puesta.
    #[test]
    #[ignore = "para ajustar los recorridos"]
    fn skis_misses() {
        for option in 0..3 {
            for (name, who, skill) in [("campeona", None, 1.0), ("as", Some(ACE), 0.0), ("adulto", Some(ADULT), 0.0)] {
                let mut count = vec![0; 20];
                for k in 1..=10 {
                    let (_, seen) = play(option, who, &[skill], k);
                    seen.iter().for_each(|e| if let Event::Missed { k } = e.1 { count[k] += 1 });
                }
                println!("{option} {name}: {count:?}");
            }
            let c = super::super::course::course(option);
            println!("   {:?}", c.buoys.iter().map(|b| (b.s as i32, (b.side * 10.0) as i32)).collect::<Vec<_>>());
            println!("   rampas {:?}", c.ramps.iter().map(|r| c.track.curve.nearest(r.at).0 as i32).collect::<Vec<_>>());
        }
    }

    /// En los tres recorridos, una criatura gana en fácil, quien empieza se lo pasa bien en medio y
    /// quien ya le ha cogido el truco puede con difícil.
    #[test]
    fn every_level_has_someone_who_wins() {
        for option in 0..3 {
            let wins = |f: Fake, skill: f32| (1..=12).filter(|k| play(option, Some(f), &[0.0, skill, skill, skill], k * 31 + option as u64).0.race.reports(|_| default())[0].place == 1).count();
            let (easy, medium, hard) = (wins(KID, 0.35), wins(ADULT, 0.62), wins(ACE, 0.86));
            assert!(easy >= 5 && (3..=10).contains(&medium) && hard >= 3, "{option}: de 12, {easy} {medium} {hard}");
        }
    }

    /// Reparto de resultados. `cargo test skis_balance -- --ignored --nocapture`
    #[test]
    #[ignore = "simulación larga"]
    fn skis_balance() {
        for option in 0..3 {
            for (name, skill) in [("fácil", 0.35), ("medio", 0.62), ("difícil", 0.86), ("campeona", 1.0)] {
                let times: Vec<f32> = (1..9).flat_map(|k| { let r = play(option, None, &[skill; 2], k).0; [r.race.time(0), r.race.time(1)] }).collect();
                let mut line = format!("{option} {name}: CPU {:.1} s;", times.iter().sum::<f32>() / times.len() as f32);
                for (who, f) in [("cría", KID), ("adulto", ADULT), ("as", ACE)] {
                    let (mut won, mut time, mut missed, mut jumps, mut spills) = (0, 0.0, 0, 0, 0);
                    for k in 1..=12 {
                        let (r, seen) = play(option, Some(f), &[0.0, skill, skill, skill][..if skill == 1.0 { 2 } else { 4 }], k * 31 + option as u64);
                        won += usize::from(r.race.reports(|_| default())[0].place == 1);
                        (time, missed, jumps) = (time + r.race.time(0), missed + r.riders[0].missed, jumps + r.riders[0].jumps);
                        spills += seen.iter().filter(|e| e.0 == 0 && e.1 == Event::Jolt(Jolt::Spill)).count();
                    }
                    line += &format!(" {who} gana {}% en {:.1} s, falla {:.1}, salta {:.1}, cae {:.1};", won * 100 / 12, time / 12.0, missed as f32 / 12.0, jumps as f32 / 12.0, spills as f32 / 12.0);
                }
                println!("{line}");
            }
        }
    }
}
