//! Cómo tira la CPU, y la ayuda que se da a quien empieza. Las dos salen de lo mismo: se sabe cuál
//! es la flecha perfecta y se decide cuánto se parece la de verdad.

use bevy::prelude::*;

use super::course::{Kind, Stage};
use super::physics::{Flight, FAST};

/// Lo que va a hacer la CPU: a qué diana tira, cuándo suelta y con qué velocidad sale la flecha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub mark: usize,
    pub release: f32,
    pub v: Vec3,
}

/// Dispersión, en partes del radio de una diana normal, según lo buena que sea (0–1).
pub fn spread(skill: f32) -> f32 {
    let k = 1.0 - skill.clamp(0.0, 1.0);
    0.13 + 0.48 * k + 0.16 * k * k
}

/// Lo buena que es hoy: todo el mundo tiene días mejores y peores.
pub fn form(skill: f32, noise: &mut dyn FnMut(f32) -> f32) -> f32 {
    (skill + noise(0.07).clamp(-0.12, 0.12)).clamp(0.05, 1.0)
}

/// Piensa la flecha. `gone` dice qué dianas ya no están y `noise(sd)` es un número al azar.
pub fn plan(s: &Stage, wind: Vec3, clock: f32, skill: f32, gone: &dyn Fn(usize, f32) -> bool, noise: &mut dyn FnMut(f32) -> f32) -> Plan {
    // Quien juega bien va a por lo que más vale; quien no, a por lo grande.
    let bold = skill + noise(0.12);
    let worth = |k: usize| {
        let kind = s.marks[k].kind;
        if matches!(kind, Kind::Secret(_)) { f32::MIN } else { kind.points(Vec3::ZERO) as f32 + kind.radius() * 22.0 * (0.85 - bold).max(0.0) }
    };
    let ready = clock + 1.1 + 0.7 * (1.0 - skill) + noise(0.12).abs();
    let good = |k: usize, t: f32| {
        let (f, d) = s.perfect(k, t, wind);
        let l = s.land(&f, t, gone);
        s.marks[k].open(t + d) && l.points > 0 && matches!(l.hit, super::physics::Hit::Mark(i, _) if i == k)
    };
    // Lo antes posible, y entre lo que está a tiro, lo mejor.
    let (mark, mut release) = (0..90)
        .find_map(|n| {
            let t = ready + n as f32 * 0.1;
            (0..s.marks.len()).filter(|k| good(*k, t)).max_by(|a, b| worth(*a).total_cmp(&worth(*b))).map(|k| (k, t))
        })
        .unwrap_or((0, ready));
    let clumsy = 1.0 - skill.min(1.0);
    release += noise(0.02 + 0.07 * clumsy).max(-0.4);
    // Calcula el viento a ojo: quien empieza se queda corto.
    let guess = wind * (1.0 - 0.45 * clumsy + noise(0.05 + 0.4 * clumsy));
    let (f, t) = s.perfect(mark, release, guess);
    let sd = spread(skill) * s.half * 0.27;
    let to = f.at(t) + Vec3::new(noise(sd), noise(sd), 0.0);
    Plan { mark, release, v: Flight::through(f.from, to, guess, FAST).0.v }
}

/// Ayuda al soltar: acerca la flecha a la perfecta una parte `k`, solo si ya iba cerca de una diana.
pub fn help(s: &Stage, f: Flight, clock: f32, gone: &dyn Fn(usize, f32) -> bool, k: f32) -> Flight {
    let power = f.v.length();
    if k <= 0.0 || power < FAST * 0.9 {
        return f;
    }
    let near = (0..s.marks.len())
        .filter(|i| !matches!(s.marks[*i].kind, Kind::Secret(_)))
        .filter_map(|i| {
            let (best, t) = s.perfect(i, clock, f.wind);
            let to = s.marks[i].pose(clock + t).translation;
            let off = f.at(t).xy().distance(to.xy()) / s.marks[i].kind.radius().max(0.6);
            (off < 1.6 && s.marks[i].open(clock + t) && !gone(i, clock + t)).then_some((off, best))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, best)) = near else { return f };
    Flight { v: f.v.lerp(best.v.normalize() * power, k), ..f }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::gauss;
    use crate::sports::archery::course::{ARROWS, COURSES};
    use crate::state::Difficulty;

    /// Un recorrido entero de la CPU.
    fn course(option: usize, skill: f32) -> u32 {
        let seed = rand::random::<u16>() as usize;
        let skill = form(skill, &mut |sd| gauss(0.0, sd));
        let mut sum = 0;
        for s in &COURSES[option] {
            let mut broken: Vec<(usize, i32)> = vec![];
            let mut clock = rand::random::<f32>() * 20.0;
            for k in 0..ARROWS {
                let wind = s.wind(seed, k);
                let gone = |m: usize, t: f32| broken.contains(&(m, s.marks[m].lap(t)));
                let p = plan(s, wind, clock, skill, &gone, &mut |sd| gauss(0.0, sd));
                assert!(p.release - clock < 10.5, "{}: tarda {}", s.name, p.release - clock);
                let l = s.land(&Flight { from: super::super::course::HAND, v: p.v, wind }, p.release, &gone);
                if let super::super::physics::Hit::Mark(m, _) = l.hit
                    && s.marks[m].kind.breaks()
                {
                    broken.push((m, s.marks[m].lap(p.release + l.t)));
                }
                sum += l.points;
                clock = p.release + l.t + 1.5;
            }
        }
        sum
    }

    fn mean(option: usize, skill: f32) -> f32 {
        (0..80).map(|_| course(option, skill) as f32).sum::<f32>() / 80.0
    }

    /// Fácil se gana a la primera, difícil exige y con la campeona casi no se puede fallar.
    #[test]
    fn levels_are_far_apart() {
        for option in 0..3 {
            let m = [0.35, 0.62, 0.86, 1.0].map(|s| mean(option, s));
            println!("recorrido {option}: {m:?}");
            assert!((38.0..64.0).contains(&m[0]), "fácil {m:?}");
            assert!((58.0..88.0).contains(&m[1]), "medio {m:?}");
            assert!((82.0..110.0).contains(&m[2]), "difícil {m:?}");
            assert!((100.0..118.0).contains(&m[3]), "campeona {m:?}");
        }
    }

    #[test]
    fn nobody_always_wins() {
        let beats = |a: f32, b: f32| (0..150).filter(|_| course(0, a) > course(0, b)).count();
        let n = beats(0.62, 0.86);
        assert!((2..60).contains(&n), "el medio gana {n} de 150 al difícil");
    }

    /// La ayuda acerca, nunca aleja, y a quien tira lejos de todo no le regala nada.
    #[test]
    fn help_only_helps() {
        let s = &COURSES[0][0];
        let none = |_: usize, _: f32| false;
        let far = |k: f32, off: f32| {
            let wind = Vec3::X * 1.0;
            let f = Flight { from: super::super::course::HAND, v: s.sight(Vec3::new(off, 1.75, -15.0)), wind };
            let l = s.land(&help(s, f, 0.0, &none, k), 0.0, &none);
            l.at.x.abs()
        };
        let [none, medium, easy] = [Difficulty::Hard, Difficulty::Medium, Difficulty::Easy].map(|d| far(crate::sports::archery::aid(d), 0.6));
        assert!(easy < medium && medium < none && easy > 0.3, "{easy} {medium} {none}");
        assert_eq!(far(0.35, 3.0), far(0.0, 3.0));
    }
}
