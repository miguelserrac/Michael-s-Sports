//! La bola: cada lanzamiento hasta el plato, el golpe del bate y el vuelo de lo que se batea.
//! El origen es el plato y el campo se abre hacia −Z. Son funciones puras: lo usan el partido y
//! los retos de entrenamiento.

use bevy::prelude::*;

use crate::motion::Swing;
use crate::state::Difficulty;

pub const R: f32 = crate::gear::radius::BASEBALL;
const GRAVITY: f32 = 9.81;
/// Freno del aire, por metro.
const DRAG: f32 = 0.0052;
const STEP: f32 = 1.0 / 120.0;

/// Del plato al montículo, y de base a base. Algo más pequeño que el de verdad: se ve mejor.
pub const MOUND: f32 = 13.5;
pub const BASE: f32 = 20.0;
/// Altura del montículo.
pub const RISE: f32 = 0.22;
/// De dónde sale la bola de la mano de quien lanza.
pub const HAND: Vec3 = Vec3::new(-0.45, 1.72 + RISE, -MOUND + 1.15);

/// Zona de strike: centro y semilados.
pub const ZONE: Vec2 = Vec2::new(0.0, 0.88);
pub const HALF: Vec2 = Vec2::new(0.31, 0.33);

/// Hasta la valla en las líneas y en el centro.
pub const FENCE: [f32; 2] = [60.0, 73.0];
pub const WALL: f32 = 2.2;

/// Hasta dónde llega el campo en esa dirección: 0 al centro, ±45° en las líneas.
pub fn fence(angle: f32) -> f32 {
    let k = (angle.abs() / std::f32::consts::FRAC_PI_4).min(1.6);
    FENCE[1] + (FENCE[0] - FENCE[1]) * k * k
}

/// Hacia dónde cae un punto: 0 al centro, negativo a la izquierda (tercera).
pub fn bearing(p: Vec3) -> f32 {
    p.x.atan2(-p.z)
}

/// ¿Dentro de las líneas?
pub fn fair(p: Vec3) -> bool {
    p.z < 0.0 && p.x.abs() <= -p.z + 0.05
}

// ---------------------------------------------------------------- Lanzamientos

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Fast,
    Curve,
    Slider,
    Slow,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Fast, Kind::Curve, Kind::Slider, Kind::Slow];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Fast => "Recta",
            Kind::Curve => "Curva",
            Kind::Slider => "Slider",
            Kind::Slow => "Lenta",
        }
    }

    /// Cuánto tarda respecto a la recta, lo que se abomba y lo que se va de lado por el camino.
    fn shape(self) -> (f32, f32, f32) {
        match self {
            Kind::Fast => (1.0, 0.10, 0.0),
            Kind::Curve => (1.30, 0.85, -0.22),
            Kind::Slider => (1.12, 0.22, -0.55),
            Kind::Slow => (1.55, 0.62, 0.05),
        }
    }
}

/// Un lanzamiento en el aire.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pitch {
    pub kind: Kind,
    /// Por dónde pasa sobre el plato.
    pub target: Vec2,
    /// Segundos de la mano al plato.
    pub time: f32,
}

/// Segundos que tarda una recta a tope.
pub fn haste(level: Difficulty) -> f32 {
    level.pick(0.98, 0.84, 0.72)
}

impl Pitch {
    /// `force` de 0 a 1: lo rápida que va.
    pub fn new(kind: Kind, target: Vec2, force: f32, haste: f32) -> Self {
        Self { kind, target, time: haste * kind.shape().0 * (1.22 - 0.22 * force.clamp(0.0, 1.15)) }
    }

    pub fn at(&self, t: f32) -> Vec3 {
        let k = t / self.time;
        let (_, hump, side) = self.kind.shape();
        let to = Vec3::new(self.target.x, self.target.y, 0.0);
        // El efecto se nota al final: el arco no es simétrico, cae tarde.
        let bow = 4.0 * k * (1.0 - k) * (0.75 + 0.5 * k);
        let mut p = HAND + (to - HAND) * k + Vec3::new(side, hump, 0.0) * if k < 1.0 { bow } else { (1.0 - k) * 2.0 };
        p.y = p.y.max(R);
        p
    }

    pub fn strike(&self) -> bool {
        inside(self.target)
    }

    /// Kilómetros por hora de cara a la galería, en un campo a tamaño real.
    pub fn speed(&self) -> f32 {
        (98.0 / self.time).min(165.0)
    }
}

/// ¿Pasa por la zona? Rozarla vale.
pub fn inside(p: Vec2) -> bool {
    let d = (p - ZONE).abs() - HALF;
    d.x <= R && d.y <= R
}

/// Dónde manda la bola un gesto de lanzar: lado y altura eligen el sitio; la fuerza, lo rápida que
/// va, y si se pasa, se descontrola. `help` (0–1) la arrima a la zona. Quien lanza mira hacia +Z, así
/// que su derecha, y la de su cámara, es −X.
pub fn deliver(g: &Swing, kind: Kind, haste: f32, help: f32, noise: &mut dyn FnMut(f32) -> f32) -> Pitch {
    let wild = (g.power - 1.05).max(0.0) * 0.5;
    let want = Vec2::new(-g.side, g.lift.clamp(-1.0, 1.0)) * 1.30 * (1.0 - 0.42 * help);
    let slip = 0.06 + wild + 0.05 * (1.0 - help);
    let target = ZONE + want * HALF + Vec2::new(noise(slip), noise(slip));
    Pitch::new(kind, target.clamp(Vec2::new(-0.95, 0.14), Vec2::new(0.95, 1.95)), (g.power / 0.8).min(1.1), haste)
}

// ---------------------------------------------------------------- El golpe

/// Lo que se le perdona a quien batea: segundos de margen para darle.
pub fn margin(level: Difficulty) -> f32 {
    level.pick(0.165, 0.132, 0.112)
}

/// Una bola bateada: hacia dónde sale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub from: Vec3,
    pub v: Vec3,
    /// Lo bien que le ha dado, de 0 a 1.
    pub quality: f32,
}

/// Golpe a un lanzamiento. `late`: segundos de retraso respecto al momento justo (negativo, antes
/// de tiempo). El momento decide el lado; la fuerza y la altura del gesto, el vuelo. `None`: al aire.
pub fn contact(p: &Pitch, g: &Swing, late: f32, margin: f32, noise: &mut dyn FnMut(f32) -> f32) -> Option<Hit> {
    // Lo que se sale la bola de la zona: cuesta más darle, y de lejos no se llega.
    let far = ((p.target - ZONE).abs() - HALF).max(Vec2::ZERO).length();
    let reach = 1.0 - far / 0.36;
    // Las que cambian de sitio al final y las que pasan por el borde dejan menos margen.
    let rim = (((p.target - ZONE).abs() / HALF).max_element() - 0.55).clamp(0.0, 0.5);
    let tricky = match p.kind { Kind::Fast => 1.0, Kind::Slow => 0.92, Kind::Curve | Kind::Slider => 0.84 };
    let e = late / (margin * tricky * (1.0 - 0.45 * rim));
    if reach <= 0.0 || e.abs() > reach.sqrt() || g.power < 0.12 {
        return None;
    }
    // De lleno en medio; en los bordes, de refilón.
    let quality = ((1.0 - e * e * 0.80) * (0.45 + 0.55 * reach) * (1.0 - 0.45 * rim)).clamp(0.12, 1.0);
    // Pronto, a la izquierda; tarde, a la derecha. La mano lleva algo; lo que venga por fuera, también.
    let turn = e * 1.12 + g.side * 0.12 + p.target.x * 0.12 + noise(0.07);
    let low = (p.target.y - ZONE.y) / HALF.y;
    let up = 0.20 + g.lift.clamp(-0.9, 0.9) * 0.42 + low.clamp(-1.6, 1.6) * 0.10 + noise(0.10) + noise(0.30) * (1.0 - quality);
    let push = (g.power.clamp(0.0, 1.25) / 0.95).powf(0.7);
    let speed = (13.0 + 25.0 * push) * (0.42 + 0.58 * quality) + noise(0.8);
    let (s, c) = up.clamp(-0.6, 1.25).sin_cos();
    let from = Vec3::new(p.target.x, p.target.y, late.clamp(-0.05, 0.05) * 9.0 - 0.10);
    Some(Hit { from, v: Vec3::new(turn.sin() * c, s, -turn.cos() * c) * speed.max(7.0), quality })
}

// ---------------------------------------------------------------- Bola en juego

/// Trayectoria de una bola bateada, a pasos iguales.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    pub points: Vec<Vec3>,
    /// Primer bote: cuándo.
    pub bounce: f32,
    /// Pasa la valla sin tocar el suelo: cuándo.
    pub gone: Option<f32>,
    /// Da en la valla.
    pub wall: Option<f32>,
}

/// Cada cuánto se apunta un punto.
pub const TICK: f32 = 1.0 / 60.0;

impl Path {
    pub fn at(&self, t: f32) -> Vec3 {
        let k = (t / TICK).max(0.0);
        let last = self.points.len() - 1;
        let i = (k as usize).min(last);
        self.points[i].lerp(self.points[(i + 1).min(last)], k.fract())
    }

    pub fn end(&self) -> f32 {
        (self.points.len() - 1) as f32 * TICK
    }

    /// Dónde toca el suelo, o la valla, por primera vez.
    pub fn landing(&self) -> Vec3 {
        self.at(self.bounce)
    }

    pub fn homer(&self) -> bool {
        self.gone.is_some_and(|t| fair(self.at(t)))
    }

    /// Buena o falta: donde bota si ya ha pasado las bases; si no, por donde las pasa.
    pub fn fair(&self) -> bool {
        if let Some(t) = self.gone {
            return fair(self.at(t));
        }
        let land = self.landing();
        if -land.z.min(0.0) + land.x.abs() > BASE * 1.3 {
            return fair(land);
        }
        let out = |p: &&Vec3| p.x.abs() - p.z > BASE * 1.35;
        fair(*self.points.iter().find(out).unwrap_or(&self.points[self.points.len() - 1]))
    }

    /// Metros hasta donde cae, contando lo que habría volado sin valla.
    pub fn carry(&self) -> f32 {
        self.landing().xz().length()
    }
}

/// Deja volar, botar y rodar una bola bateada.
pub fn fly(h: &Hit) -> Path {
    let (mut p, mut v) = (h.from, h.v);
    let mut out = Path { points: vec![p], bounce: -1.0, ..default() };
    let each = (TICK / STEP).round() as usize;
    for n in 1..60 * 14 * each {
        let t = n as f32 * STEP;
        let was = p;
        v -= (v * v.length() * DRAG + Vec3::Y * GRAVITY) * STEP;
        p += v * STEP;
        if p.y < R {
            p.y = R;
            if out.bounce < 0.0 {
                out.bounce = t;
            }
            // La hierba frena: bota poco y luego rueda.
            let hard = -v.y;
            v.y = if hard > 1.2 { hard * 0.42 } else { 0.0 };
            let keep = if hard > 1.2 { 0.72 } else { 1.0 - 0.62 * STEP };
            (v.x, v.z) = (v.x * keep, v.z * keep);
            if v.y == 0.0 {
                let slow = (v.xz().length() - 1.6 * STEP).max(0.0) / v.xz().length().max(1e-4);
                (v.x, v.z) = (v.x * slow, v.z * slow);
            }
        }
        let limit = fence(bearing(p));
        if out.gone.is_none() && out.wall.is_none() && was.xz().length() < limit && p.xz().length() >= limit && p.z < 0.0 {
            if p.y > WALL && out.bounce < 0.0 {
                out.gone = Some(t);
            } else if p.y > WALL + 1.0 {
                // Bota y pasa por encima: se da por parada en la valla.
                v = Vec3::new(0.0, v.y.min(0.0), 0.0);
                out.wall = Some(t);
            } else {
                let n = Vec3::new(p.x, 0.0, p.z).normalize();
                v -= n * v.dot(n) * 1.35;
                v *= 0.7;
                p = was;
                out.wall = Some(t);
                if out.bounce < 0.0 {
                    out.bounce = t;
                }
            }
        }
        // Rodando pegada a la valla, que se cierra hacia las líneas: no la atraviesa.
        if out.gone.is_none() && out.wall.is_some() && p.z < 0.0 && p.xz().length() > limit {
            let n = Vec3::new(p.x, 0.0, p.z).normalize();
            p -= n * (p.xz().length() - limit);
            v -= n * v.dot(n).max(0.0);
        }
        if n % each == 0 {
            out.points.push(p);
        }
        if out.bounce >= 0.0 && v.length() < 0.25 || out.gone.is_some_and(|g| t > g + 2.5) || p.xz().length() > 130.0 {
            break;
        }
    }
    if out.bounce < 0.0 {
        out.bounce = out.end();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::gauss;

    fn still(_: f32) -> f32 {
        0.0
    }

    fn noise(sd: f32) -> f32 {
        gauss(0.0, sd)
    }

    fn swing(power: f32, lift: f32) -> Swing {
        Swing { power, side: 0.0, lift, spin: 0.0, ago: 0.0 }
    }

    fn middle(kind: Kind) -> Pitch {
        Pitch::new(kind, ZONE, 1.0, 0.84)
    }

    #[test]
    fn every_pitch_leaves_the_hand_and_crosses_where_it_was_sent() {
        for kind in Kind::ALL {
            let p = Pitch::new(kind, Vec2::new(0.25, 0.7), 1.0, 0.84);
            assert!(p.at(0.0).distance(HAND) < 1e-3 && p.at(p.time).distance(Vec3::new(0.25, 0.7, 0.0)) < 1e-3, "{kind:?}");
            // Siempre hacia el plato, sin saltos y sin enterrarse.
            for k in 0..60 {
                let (a, b) = (p.at(p.time * k as f32 / 50.0), p.at(p.time * (k + 1) as f32 / 50.0));
                assert!(b.z > a.z && a.distance(b) < 0.9 && a.y >= R, "{kind:?} {k}: {a} {b}");
            }
        }
        // La lenta llega la última, y la curva cae más que la recta al final.
        assert!(middle(Kind::Slow).time > middle(Kind::Curve).time && middle(Kind::Slider).time > middle(Kind::Fast).time);
        let drop = |k: Kind| { let p = middle(k); p.at(p.time * 0.8).y - p.at(p.time).y };
        assert!(drop(Kind::Curve) > drop(Kind::Fast) + 0.25);
        let slide = |k: Kind| { let p = middle(k); (p.at(p.time * 0.75).x - p.at(p.time).x).abs() };
        assert!(slide(Kind::Slider) > slide(Kind::Fast) + 0.15);
    }

    #[test]
    fn the_arm_chooses_where_it_goes() {
        let send = |side: f32, lift: f32, power: f32, help: f32| deliver(&Swing { power, side, lift, spin: 0.0, ago: 0.0 }, Kind::Fast, 0.84, help, &mut still);
        let (l, r) = (send(-0.8, 0.0, 0.8, 0.0), send(0.8, 0.0, 0.8, 0.0));
        assert!(l.target.x > 0.2 && r.target.x < -0.2 && send(0.0, 0.8, 0.8, 0.0).target.y > send(0.0, -0.8, 0.8, 0.0).target.y + 0.4);
        assert!(send(0.0, 0.0, 1.0, 0.0).time < send(0.0, 0.0, 0.3, 0.0).time, "con más fuerza, antes");
        // La ayuda mete en la zona un tiro que se iba.
        assert!(!send(1.0, 0.0, 0.8, 0.0).strike() && send(1.0, 0.0, 0.8, 1.0).strike());
        // Pasarse de fuerza descontrola.
        let spread = |power: f32| (0..300).map(|_| deliver(&swing(power, 0.0), Kind::Fast, 0.84, 0.0, &mut noise).target.distance(ZONE)).sum::<f32>() / 300.0;
        assert!(spread(1.3) > spread(0.9) * 1.4);
    }

    #[test]
    fn timing_decides_the_side() {
        let p = middle(Kind::Fast);
        let turn = |late: f32| contact(&p, &swing(0.9, 0.2), late, 0.14, &mut still).map(|h| bearing(h.v));
        let (early, right, late) = (turn(-0.08).unwrap(), turn(0.0).unwrap(), turn(0.08).unwrap());
        assert!(early < -0.35 && right.abs() < 0.05 && late > 0.35, "{early} {right} {late}");
        assert_eq!((turn(0.16), turn(-0.16)), (None, None));
        // Una curva deja menos margen que una recta.
        let still_there = |k: Kind| contact(&middle(k), &swing(0.9, 0.2), 0.125, 0.14, &mut still).is_some();
        assert!(still_there(Kind::Fast) && !still_there(Kind::Curve));
        // En los bordes sale en falta.
        assert!(!fly(&contact(&p, &swing(0.9, 0.2), 0.13, 0.14, &mut still).unwrap()).fair());
    }

    #[test]
    fn strength_and_height_decide_the_flight() {
        let p = middle(Kind::Fast);
        let run = |power: f32, lift: f32| fly(&contact(&p, &swing(power, lift), 0.0, 0.14, &mut still).unwrap());
        assert!(run(1.1, 0.7).homer(), "a tope y hacia arriba se va: {}", run(1.1, 0.7).carry());
        assert!(!run(0.45, 0.7).homer() && run(1.1, 0.7).carry() > run(0.6, 0.7).carry() + 12.0);
        let (roller, fly_ball) = (run(0.8, -0.8), run(0.8, 0.9));
        assert!(roller.bounce < 0.4 && fly_ball.bounce > 2.0, "{} {}", roller.bounce, fly_ball.bounce);
        // Una muy mala no se alcanza ni en el momento justo.
        let wide = Pitch::new(Kind::Fast, Vec2::new(0.95, 0.2), 1.0, 0.84);
        assert_eq!(contact(&wide, &swing(1.0, 0.0), 0.0, 0.14, &mut still), None);
    }

    #[test]
    fn balls_stay_inside_the_park() {
        for k in (0..400).cycle().take(4000) {
            let p = Pitch::new(Kind::Fast, ZONE + Vec2::new(noise(0.2), noise(0.2)), 1.0, 0.84);
            let Some(h) = contact(&p, &swing(0.3 + k as f32 / 400.0, noise(0.5)), noise(0.05), 0.14, &mut noise) else { continue };
            let path = fly(&h);
            assert!(path.points.iter().all(|p| p.is_finite() && p.y >= R - 1e-3));
            if path.fair() && !path.homer() {
                let end = *path.points.last().unwrap();
                assert!(end.xz().length() < fence(bearing(end)) + 0.5, "{end}");
            }
            assert!(path.end() < 14.0);
        }
    }

    #[test]
    fn the_strike_zone_is_where_it_says() {
        assert!(inside(ZONE) && inside(ZONE + HALF) && !inside(ZONE + HALF * 1.3) && !inside(Vec2::new(0.0, 1.6)));
    }

    /// Qué sale de los golpes buenos: `cargo test what_hits_become -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn what_hits_become() {
        for power in [0.4, 0.6, 0.75, 0.9, 1.05, 1.2] {
            for lift in [-0.3, 0.0, 0.3, 0.6] {
                let n = 400;
                let (mut foul, mut homer, mut carry, mut miss) = (0, 0, 0.0, 0);
                for _ in 0..n {
                    match contact(&middle(Kind::Fast), &swing(power, lift), noise(0.05), 0.14, &mut noise) {
                        None => miss += 1,
                        Some(h) => {
                            let p = fly(&h);
                            foul += i32::from(!p.fair());
                            homer += i32::from(p.homer());
                            carry += p.carry();
                        }
                    }
                }
                println!("fuerza {power} altura {lift}: fallos {miss}, faltas {foul}, jonrones {homer} de {n}; {:.0} m", carry / (n - miss) as f32);
            }
        }
    }
}
