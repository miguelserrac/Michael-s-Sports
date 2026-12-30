//! Cómo juega la CPU, y las cuentas que también usan la barra de fuerza y la ayuda a las personas:
//! con qué dirección y qué fuerza llega la bola a un sitio.

use bevy::prelude::*;

use super::course::Field;
use super::physics::{CUP, Club, Lie, Stroke, Trace, Turf, strike, turn};

/// Azar de campana: recibe lo ancha que es.
pub type Dice<'a> = &'a mut dyn FnMut(f32) -> f32;

/// El palo que toca desde un sitio.
pub fn club(f: &Field, p: Vec3) -> Club {
    if f.putting(p) {
        return Club::Putter;
    }
    let lie = f.lie(p.xz());
    if lie == Lie::Sand && f.left(p) < Club::Wedge.reach() * 1.4 {
        return Club::Wedge;
    }
    let far = f.left(p) + (f.cup.y - p.y).max(0.0) * 0.8;
    [Club::Wedge, Club::Iron].into_iter().find(|c| far <= c.reach() * c.from(lie) * 0.97).unwrap_or(Club::Wood)
}

/// Adónde conviene mandarla con ese palo.
pub fn target(f: &Field, p: Vec3, c: Club) -> Vec3 {
    if c == Club::Putter {
        // Un poco pasado el hoyo: la que no llega no entra.
        let d = (f.cup - p).with_y(0.0);
        return f.cup + d.normalize_or_zero() * 0.45;
    }
    f.target(p, c.reach() * c.from(f.lie(p.xz())))
}

/// Dirección y fuerza que dejan la bola en `to`. Prueba, mira cuánto se ha ido y corrige.
pub fn solve(f: &impl Turf, from: Vec3, c: Club, to: Vec3, wind: Vec3) -> Stroke {
    let want = (to - from).xz();
    let far = want.length().max(0.05);
    let ease = c.from(f.lie(from.xz()));
    let (mut dir, mut meters) = (want / far, far);
    let mut best = (f32::MAX, Stroke { club: c, dir, power: 0.5, curve: 0.0 });
    for k in 0..9 {
        let s = Stroke { club: c, dir, power: c.power(meters / ease).clamp(0.03, 1.12), curve: 0.0 };
        let got = (strike(f, from, &s, wind, false).end - from).xz();
        let miss = got.distance(want);
        if miss < best.0 {
            best = (miss, s);
        }
        if miss < if c == Club::Putter { 0.05 } else { 0.7 } {
            break;
        }
        // Lo que se ha torcido, al otro lado; y lo que ha faltado, de más.
        let hold = if k < 4 { 0.9 } else { 0.55 };
        let off = want.perp_dot(got).atan2(want.dot(got));
        dir = turn(dir, -off * hold);
        meters = (meters + (far - got.length()) * hold).clamp(far * 0.3, far * 2.2);
    }
    best.1
}

/// Metros de la fuerza que hace falta en una dirección ya elegida: la marca de la barra.
pub fn power(f: &impl Turf, from: Vec3, c: Club, dir: Vec2, far: f32, wind: Vec3) -> f32 {
    let ease = c.from(f.lie(from.xz()));
    let reach = |p: f32| (strike(f, from, &Stroke { club: c, dir, power: p, curve: 0.0 }, wind, false).end - from).xz().dot(dir);
    let (mut a, mut b) = (0.0f32, 1.12f32);
    // Empieza cerca de lo que haría falta en llano.
    let guess = c.power(far / ease).clamp(0.05, 1.05);
    if reach(guess) > far { b = guess } else { a = guess }
    for _ in 0..7 {
        let m = (a + b) / 2.0;
        if reach(m) > far { b = m } else { a = m }
    }
    (a + b) / 2.0
}

/// Lo que se aparta de lo que quería hacer, según lo bien que juega: grados y parte de la fuerza.
fn slack(skill: f32, putt: bool) -> (f32, f32) {
    let k = (1.0 - skill).max(0.0);
    if putt { (0.5 + 4.5 * k, 0.06 + 0.32 * k) } else { (1.0 + 10.0 * k, 0.03 + 0.21 * k) }
}

/// El golpe de una CPU. `skill`, de 0 a 1.
pub fn plan(f: &Field, from: Vec3, wind: Vec3, skill: f32, dice: Dice) -> Stroke {
    let c = club(f, from);
    let mut to = target(f, from, c);
    let straight = (to - from).xz().normalize_or(Vec2::NEG_Y);
    // Las buenas tiran a la bandera; las otras, al centro del green.
    if c != Club::Putter && to.distance(f.cup) < 0.1 && skill < 0.9 {
        to = to.lerp(f.hole.green.0, 0.55 * (1.0 - skill));
    }
    let best = solve(f, from, c, to, wind);
    let (turnoff, force) = slack(skill, c == Club::Putter);
    // Peor jugador, peor lee la caída y el viento.
    let read = straight.lerp(best.dir, (0.35 + 0.75 * skill).min(1.0)).normalize_or(straight);
    Stroke {
        dir: turn(read, dice(turnoff.to_radians())),
        power: (best.power * (1.0 + dice(force))).clamp(0.05, 1.2),
        curve: if c == Club::Putter { 0.0 } else { dice(0.4 * (1.0 - skill)).clamp(-1.0, 1.0) },
        club: c,
    }
}

/// Lo que se ayuda a una persona: `aid` de 0 a 1. Casi clavar la fuerza la clava, y el efecto se
/// suaviza.
pub fn help(s: Stroke, need: f32, aid: f32) -> Stroke {
    let off = (s.power - need) / need.max(0.12);
    let near = (1.0 - (off.abs() / 0.34).powi(2)).max(0.0);
    Stroke { power: s.power + (need - s.power) * near * aid, curve: s.curve * (1.0 - 0.75 * aid), ..s }
}

/// ¿Ha sido un putt de los que se quedan al borde?
pub fn close_call(f: &Field, t: &Trace) -> bool {
    !t.holed && t.nearest(f.cup) < CUP * 1.6
}

#[cfg(test)]
pub mod tests {
    use super::super::rules::{Card, cap, gimme};
    use super::*;

    pub fn rng(seed: u64) -> impl FnMut(f32) -> f32 {
        let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut flat = move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 40) as f32 / (1u64 << 24) as f32
        };
        move |sd| ((0..12).map(|_| flat()).sum::<f32>() - 6.0) * sd
    }

    /// Un hoyo entero sin pantalla: golpes y segundos de bola en movimiento.
    pub fn alone(f: &Field, wind: Vec3, players: usize, mut shoot: impl FnMut(&Field, Vec3) -> Stroke) -> (u8, f32) {
        let (mut p, mut n, mut time) = (f.tee, 0u8, 0.0);
        while n < cap(f.par) {
            if n > 0 && f.left(p) < gimme(players) {
                return (n + 1, time);
            }
            let t = strike(f, p, &shoot(f, p), wind, true);
            n += 1;
            time += t.time();
            if t.holed {
                return (n, time);
            }
            if t.lie == Lie::Water || f.out(t.end) {
                n += 1;
                p = f.drop(&t.path);
            } else {
                p = f.nudge(t.end);
            }
        }
        (cap(f.par), time)
    }

    pub fn breeze(k: usize) -> Vec3 {
        let a = k as f32 * 2.4;
        Vec3::new(a.sin(), 0.0, a.cos()) * (k % 5) as f32
    }

    #[test]
    fn the_right_swing_can_be_worked_out_from_anywhere() {
        for k in [0, 4, 8, 13] {
            let f = Field::new(k);
            for t in [0.0, 0.5, 0.8] {
                let p = f.hole.fairway.at(f.hole.fairway.length() * t).pos;
                let c = club(&f, p);
                let to = target(&f, p, c);
                let s = solve(&f, p, c, to, breeze(k));
                let end = strike(&f, p, &s, breeze(k), false).end;
                assert!(end.xz().distance(to.xz()) < 5.0, "hoyo {} desde {t}: {:?} se va a {}", k + 1, s, end.xz().distance(to.xz()));
                let q = power(&f, p, c, s.dir, (to - p).xz().length(), breeze(k));
                assert!((q - s.power).abs() < 0.12, "{q} {}", s.power);
            }
        }
    }

    /// Lo que cuesta rehacer la barra y la línea mientras se apunta: se hace varias veces por segundo.
    #[test]
    #[ignore]
    fn cost() {
        for k in [0, 11, 17] {
            let f = Field::new(k);
            let c = club(&f, f.tee);
            let s = solve(&f, f.tee, c, target(&f, f.tee, c), breeze(3));
            let clock = std::time::Instant::now();
            for _ in 0..20 {
                std::hint::black_box(power(&f, f.tee, c, s.dir, 60.0, breeze(3)));
            }
            println!("hoyo {}: {:?} por marca de fuerza, {} árboles", k + 1, clock.elapsed() / 20, f.trees().len());
        }
    }

    /// Golpes sobre el par en tres hoyos, por nivel.
    pub fn table(rounds: usize) -> Vec<(f32, f32, f32)> {
        let fields: Vec<Field> = (0..18).map(Field::new).collect();
        [0.35, 0.62, 0.86, 1.0].map(|skill| {
            let mut dice = rng(7 + (skill * 100.0) as u64);
            let (mut over, mut time, mut aces) = (vec![], 0.0, 0);
            for r in 0..rounds {
                let mut c = Card::default();
                let hs = super::super::rules::course(0, r);
                let pars: Vec<u8> = hs.clone().map(|k| fields[k].par).collect();
                for k in hs {
                    let (n, t) = alone(&fields[k], breeze(r + k), 1, |f, p| plan(f, p, breeze(r + k), skill, &mut dice));
                    aces += (n == 1) as u32;
                    time += t;
                    c.holes.push(n);
                }
                over.push(c.over(&pars));
            }
            over.sort();
            let mean = over.iter().sum::<i32>() as f32 / rounds as f32;
            println!("CPU {skill}: {mean:+.2} de media en 3 hoyos (de {} a {}), {aces} hoyos en uno en {}, {:.0} s de bola por hoyo", over[rounds / 10], over[rounds * 9 / 10], rounds * 3, time / rounds as f32 / 3.0);
            (mean, over[rounds / 10] as f32, over[rounds * 9 / 10] as f32)
        }).to_vec()
    }

    #[test]
    fn each_level_plays_better_than_the_one_below() {
        let t = table(36);
        assert!(t.windows(2).all(|w| w[0].0 > w[1].0 + 0.4), "{t:?}");
        assert!((1.8..6.5).contains(&t[0].0), "la fácil se deja ganar: {t:?}");
        assert!((-3.4..-0.6).contains(&t[3].0), "la campeona baja del par: {t:?}");
        // Y «Bajo par» y «Pajarería» (tres seguidos) se pueden ganar.
        assert!(t[2].1 <= -1.0 && t[3].1 <= -3.0, "{t:?}");
    }
}
