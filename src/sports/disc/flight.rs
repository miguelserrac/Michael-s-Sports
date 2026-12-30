//! El vuelo del disco: sustentación según cómo le da el aire, el giro que lo mantiene plano y la
//! caída a un lado cuando pierde velocidad. Funciones puras a paso fijo: el lanzamiento se calcula
//! entero al soltarlo, igual que un golpe de golf, y devuelve la misma `Trace`.

use bevy::prelude::*;

use crate::sports::golf::physics::{DT, Event, KEEP, Lie, Trace, Turf, trunk, turn};

const G: f32 = 9.8;
/// Media densidad del aire por la superficie, entre el peso: 1/m.
const AIR: f32 = 0.154;
/// Ningún vuelo dura más.
const LONGEST: f32 = 14.0;
/// Altura de la mano al soltar.
pub const HAND: f32 = 1.15;

/// Un disco: lo que corre, lo que planea y lo que se tuerce.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mold {
    /// Metros por segundo con la barra llena.
    pub speed: f32,
    /// Sustentación plano y por radián, y resistencia plano y por radián al cuadrado.
    lift: (f32, f32),
    drag: (f32, f32),
    /// Vuelco a la derecha mientras va deprisa y a la izquierda al perder velocidad, en rad/s.
    turn: f32,
    fade: f32,
    /// Subida de salida, en radianes.
    pitch: f32,
}

/// El de Kiko: grande, blando y flotón.
pub const SOFT: Mold = Mold { speed: 23.0, lift: (0.17, 1.5), drag: (0.075, 1.9), turn: 0.10, fade: 0.32, pitch: 0.13 };
/// Los tres del golf con disco: rápido, medio y lento.
pub const GOLF: [Mold; 3] = [
    Mold { speed: 34.0, lift: (0.11, 1.45), drag: (0.045, 1.7), turn: 0.16, fade: 0.55, pitch: 0.12 },
    Mold { speed: 27.0, lift: (0.14, 1.45), drag: (0.062, 1.8), turn: 0.10, fade: 0.36, pitch: 0.12 },
    Mold { speed: 20.0, lift: (0.16, 1.5), drag: (0.085, 1.9), turn: 0.02, fade: 0.16, pitch: 0.14 },
];

/// Un lanzamiento ya decidido.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Toss {
    pub mold: Mold,
    /// En planta y con largo 1.
    pub dir: Vec2,
    pub power: f32,
    /// Inclinación, de −1 (se va a la izquierda) a 1 (a la derecha).
    pub bank: f32,
    /// Radianes que se suman a la subida de siempre.
    pub loft: f32,
}

impl Mold {
    /// Rapidez de salida: con la barra vacía aún llega a un par de metros.
    pub fn launch(&self, power: f32) -> f32 {
        3.5 + (self.speed - 3.5) * power.clamp(0.0, 1.15)
    }
}

/// Altura de las cadenas sobre el pie de la cesta, su radio, y lo que aguantan sin que rebote.
pub const CHAINS: (f32, f32, f32) = (0.80, 1.62, 0.40);
const HOLDS: f32 = 17.0;

/// Lanza desde `from`, que es el pie de quien lanza. Con `basket`, las cadenas lo pueden coger.
pub fn toss(turf: &impl Turf, from: Vec3, s: &Toss, wind: Vec3, basket: bool) -> Trace {
    let mut out = Trace { path: Vec::with_capacity(500), up: Vec::with_capacity(500), ..default() };
    let m = s.mold;
    let d = Vec3::new(s.dir.x, 0.0, s.dir.y);
    let right = Vec3::new(-d.z, 0.0, d.x);
    let (sin, cos) = (m.pitch + s.loft).sin_cos();
    let mut v = (d * cos + Vec3::Y * sin) * m.launch(s.power);
    // Sale casi alineado con su camino, con el morro un pelo alto, e inclinado lo que se diga.
    let nose = m.pitch * 0.75 + s.loft + 0.035;
    let mut n = Quat::from_axis_angle(d, s.bank.clamp(-1.3, 1.3) * 0.50) * (Vec3::Y * nose.cos() - d * nose.sin());
    let mut p = from + Vec3::Y * HAND + d * 0.45 + right * 0.1;
    let hole = turf.cup().filter(|_| basket);
    let (mut flying, mut leafy, mut rattled) = (true, false, false);
    let mut lie = turf.lie(from.xz());
    for k in 0..(LONGEST / DT) as usize {
        let t = k as f32 * DT;
        if k % KEEP == 0 {
            out.path.push(p);
            out.up.push(n);
        }
        if let Some(c) = hole.filter(|_| !rattled) {
            let q = p - c;
            let near = q.xz().length();
            if near < CHAINS.2 && q.y > CHAINS.0 && q.y < CHAINS.1 && v.length() < HOLDS {
                caught(&mut out, t, p, c);
                return out;
            }
            // En el borde de la bandeja, en el aro de arriba o demasiado fuerte: rebota.
            let chains = q.y > CHAINS.0 && q.y < CHAINS.1 && v.length() < HOLDS;
            if near < CHAINS.2 + 0.04 && q.y > CHAINS.0 - 0.22 && q.y < CHAINS.1 + 0.18 && !chains {
                rattled = true;
                out.events.push((t, Event::Pole));
                v = Vec3::new(-v.x * 0.16, v.y * 0.3 + 0.4, -v.z * 0.16);
            }
        }
        if flying {
            let air = v - wind;
            let speed = air.length().max(0.01);
            let way = air / speed;
            let alpha = (-way.dot(n)).clamp(-1.0, 1.0).asin();
            let lift = m.lift.0 + m.lift.1 * alpha.clamp(-0.5, 0.45);
            let drag = m.drag.0 + m.drag.1 * (alpha + 0.06).powi(2).min(0.35);
            let up = (n - way * n.dot(way)).normalize_or_zero();
            let mut a = Vec3::NEG_Y * G + (up * lift - way * drag) * AIR * speed * speed;
            // Rápido se abre; lento se cierra: es el dibujo en S de un disco de verdad.
            let r = speed / m.speed;
            let roll = m.turn * ((r - 0.72) / 0.28).clamp(0.0, 1.3) - m.fade * (1.0 - r / 0.72).clamp(0.0, 1.0);
            let flat = Vec3::new(way.x, 0.0, way.z).normalize_or(d);
            n = (Quat::from_axis_angle(flat, roll * DT) * n).normalize();
            for tree in turf.trees() {
                if p.distance_squared(tree.crown) < tree.radius * tree.radius {
                    a -= v * 3.0;
                    if !leafy {
                        out.events.push((t, Event::Leaves));
                    }
                    leafy = true;
                }
                trunk(tree, p, &mut v, t, &mut out.events);
            }
            v += a * DT;
            p += v * DT;
            let floor = turf.height(p.xz()) + 0.02;
            if p.y <= floor {
                p.y = floor;
                if out.air == 0.0 {
                    out.air = t;
                }
                lie = turf.lie(p.xz());
                if lie == Lie::Water {
                    out.events.push((t, Event::Splash));
                    break;
                }
                let ground = turf.normal(p.xz());
                let vn = v.dot(ground);
                out.events.push((t, Event::Bounce(lie, -vn)));
                v = (v - ground * vn) * if lie == Lie::Sand { 0.18 } else { 0.42 } - ground * vn * 0.16;
                n = n.lerp(ground, 0.6).normalize();
                if v.dot(ground) < 0.7 {
                    flying = false;
                    out.events.push((t, Event::Roll));
                }
            }
            continue;
        }
        // Resbala plano hasta pararse.
        lie = turf.lie(p.xz());
        if lie == Lie::Water {
            out.events.push((t, Event::Splash));
            break;
        }
        let ground = turf.normal(p.xz());
        n = n.lerp(ground, 0.12).normalize();
        let stop = match lie { Lie::Rough => 11.0, Lie::Sand => 16.0, Lie::Green | Lie::Tee => 6.0, _ => 7.5 };
        let u = v.xz();
        if u.length() <= stop * DT {
            break;
        }
        let u = u - u.normalize() * stop * DT;
        let mut w = Vec3::new(u.x, 0.0, u.y);
        for tree in turf.trees() {
            trunk(tree, p, &mut w, t, &mut out.events);
        }
        v = w;
        p += w * DT;
        p.y = turf.height(p.xz()) + 0.02;
    }
    (out.end, out.lie) = (p, lie);
    out.path.push(p);
    out.up.push(n);
    out
}

/// Las cadenas lo frenan y cae a la bandeja.
fn caught(out: &mut Trace, t: f32, p: Vec3, c: Vec3) {
    out.events.push((t, Event::Cup));
    let tray = c + Vec3::new((p.x - c.x) * 0.45, CHAINS.0 - 0.10, (p.z - c.z) * 0.45);
    let n = *out.up.last().unwrap_or(&Vec3::Y);
    if out.air == 0.0 {
        out.air = t;
    }
    for k in 1..=24 {
        let s = k as f32 / 24.0;
        let fall = ((s - 0.3) / 0.7).max(0.0);
        out.path.push(p.lerp(tray, s.sqrt()).with_y(p.y + (tray.y - p.y) * fall * fall));
        out.up.push(n.lerp(Vec3::new(0.15, 1.0, 0.1), s).normalize());
    }
    (out.end, out.lie, out.holed) = (tray, Lie::Green, true);
}

/// Dónde baja a `height` metros sobre el suelo de `to`, en planta y respecto a `from`. Si ya sale
/// por debajo o no llega, lo que haya volado.
fn descent(t: &Trace, from: Vec3, y: f32) -> Vec2 {
    let top = t.path.iter().enumerate().max_by(|a, b| a.1.y.total_cmp(&b.1.y)).map_or(0, |k| k.0);
    let k = t.path[top..].iter().position(|p| p.y <= y).map_or(t.path.len() - 1, |k| k + top);
    (t.path[k] - from).xz()
}

/// Subida de más para salvar la cuesta hasta el objetivo.
pub fn slope(from: Vec3, to: Vec3) -> f32 {
    let far = from.xz().distance(to.xz()).max(3.0);
    ((to.y - from.y) / far).atan().clamp(-0.22, 0.30)
}

/// Dirección y fuerza para que pase por `to` bajando, a `high` metros de su suelo.
pub fn solve(turf: &impl Turf, from: Vec3, mold: Mold, to: Vec3, high: f32, wind: Vec3) -> Toss {
    let want = (to - from).xz();
    let far = want.length().max(0.5);
    let loft = slope(from, to);
    let mut dir = want / far;
    let mut out = Toss { mold, dir, power: 0.5, bank: 0.0, loft };
    for _ in 0..4 {
        out.power = power(turf, from, &Toss { dir, ..out }, to, high, wind);
        out.dir = dir;
        let got = descent(&toss(turf, from, &out, wind, false), from, to.y + high);
        let off = want.perp_dot(got).atan2(want.dot(got));
        if off.abs() * far < 0.06 {
            break;
        }
        dir = turn(dir, -off * 0.95);
    }
    out
}

/// La fuerza que hace falta en una dirección ya elegida: la marca de la barra.
pub fn power(turf: &impl Turf, from: Vec3, s: &Toss, to: Vec3, high: f32, wind: Vec3) -> f32 {
    let far = (to - from).xz().length();
    let reach = |p: f32| descent(&toss(turf, from, &Toss { power: p, ..*s }, wind, false), from, to.y + high).dot(s.dir);
    let (mut a, mut b) = (0.0f32, 1.05f32);
    for _ in 0..9 {
        let m = (a + b) / 2.0;
        if reach(m) > far { b = m } else { a = m }
    }
    (a + b) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sports::golf::physics::Plain;

    fn throw(mold: Mold, power: f32, bank: f32) -> Trace {
        toss(&Plain, Vec3::ZERO, &Toss { mold, dir: Vec2::NEG_Y, power, bank, loft: 0.0 }, Vec3::ZERO, false)
    }

    #[test]
    fn the_disc_glides_farther_than_a_ball_would() {
        for m in GOLF.into_iter().chain([SOFT]) {
            let t = throw(m, 1.0, 0.0);
            let v = m.speed;
            let ball = v * v * (2.0 * m.pitch).sin() / G;
            println!("a {v} m/s: {:.0} m, {:.1} s, alto {:.1}, de lado {:.1}", -t.end.z, t.time(), t.path.iter().map(|p| p.y).fold(0.0, f32::max), t.end.x);
            assert!(-t.end.z > ball * 1.2, "{} {ball}", -t.end.z);
            assert!(t.path.iter().all(|p| p.y < 14.0 && p.is_finite()));
        }
    }

    #[test]
    fn fast_discs_go_farther_and_more_power_too() {
        let far = |m: Mold, p: f32| -throw(m, p, 0.0).end.z;
        assert!(far(GOLF[0], 1.0) > far(GOLF[1], 1.0) + 8.0 && far(GOLF[1], 1.0) > far(GOLF[2], 1.0) + 8.0);
        for m in GOLF {
            assert!((1..10).all(|k| far(m, k as f32 / 10.0) < far(m, (k + 1) as f32 / 10.0) + 0.3));
        }
    }

    #[test]
    fn it_fades_left_when_it_slows_down() {
        let t = throw(GOLF[0], 1.0, 0.0);
        let side = |k: f32| t.at(t.air * k).x;
        assert!(side(1.0) < side(0.75) && side(0.75) - side(1.0) > side(0.5) - side(0.75), "se cierra al final");
    }

    #[test]
    fn tilting_it_bends_the_flight() {
        for m in GOLF.into_iter().chain([SOFT]) {
            let (l, c, r) = (throw(m, 0.9, -0.7).end.x, throw(m, 0.9, 0.0).end.x, throw(m, 0.9, 0.7).end.x);
            assert!(l < c - 3.0 && r > c + 3.0, "{l} {c} {r}");
        }
    }

    #[test]
    fn wind_pushes_it() {
        let s = Toss { mold: SOFT, dir: Vec2::NEG_Y, power: 0.9, bank: 0.0, loft: 0.0 };
        let still = toss(&Plain, Vec3::ZERO, &s, Vec3::ZERO, false).end;
        assert!(toss(&Plain, Vec3::ZERO, &s, Vec3::X * 4.0, false).end.x > still.x + 2.0);
    }

    #[test]
    fn the_right_throw_can_be_worked_out() {
        for (m, far) in [(GOLF[0], 60.0), (GOLF[1], 35.0), (GOLF[2], 6.0), (GOLF[2], 15.0), (SOFT, 28.0)] {
            let to = Vec3::new(3.0, 0.0, -far);
            let wind = Vec3::new(2.0, 0.0, 1.0);
            let s = solve(&Plain, Vec3::ZERO, m, to, 1.2, wind);
            let near = toss(&Plain, Vec3::ZERO, &s, wind, false).path.iter().map(|p| p.distance(to + Vec3::Y * 1.2)).fold(f32::MAX, f32::min);
            assert!(near < 0.5, "a {far} m se queda a {near}: {s:?}");
        }
    }
}
