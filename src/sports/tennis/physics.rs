//! Vuelo, bote y red de la pelota, en metros y segundos. Funciones puras: lo que calcula `over` es
//! exactamente lo que luego hace la bola, porque las dos usan el mismo paso fijo (`STEP`).
//!
//! La red está en `z = 0`, a lo ancho de `x`. El suelo es `y = 0`.

use bevy::prelude::*;

/// Mitad del ancho de la pista de dobles y de la de individuales.
pub const HALF: f32 = 5.485;
pub const SINGLES: f32 = 4.115;
/// De la red a la línea de fondo y a la de saque.
pub const LONG: f32 = 11.885;
pub const SERVICE: f32 = 6.40;
/// Postes: a qué distancia del centro y qué altura; en el centro, la cinta baja.
pub const POST: f32 = 6.40;
pub const POST_TOP: f32 = 1.07;
pub const NET_TOP: f32 = 0.914;

/// Radio con el que se ve y toca el suelo: casi el doble del real, para verla desde el sofá.
pub const RADIUS: f32 = 0.06;
/// El de verdad, para el giro.
const TRUE_RADIUS: f32 = 0.033;
/// Paso de la simulación.
pub const STEP: f32 = 1.0 / 240.0;

const GRAVITY: f32 = 9.81;
/// ½·ρ·S/m de una pelota de 58 g, y su coeficiente de rozamiento.
const AIR: f32 = 0.0354;
const DRAG: f32 = 0.55;
/// Giro de un liftado a tope, en rad/s: unas 2900 vueltas por minuto.
pub const TOPSPIN: f32 = 300.0;

/// Cómo bota una superficie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// Parte de la velocidad vertical que devuelve.
    pub bounce: f32,
    /// Rozamiento: la arcilla agarra y frena; la hierba resbala.
    pub grip: f32,
}

impl Surface {
    pub const HARD: Surface = Surface { bounce: 0.78, grip: 0.55 };
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Ball {
    pub at: Vec3,
    pub v: Vec3,
    /// Velocidad angular, en rad/s.
    pub spin: Vec3,
}

/// Lo que toca la bola en un paso.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    /// Bota: dónde y a qué velocidad llegaba al suelo.
    Ground(Vec3, f32),
    /// Se queda en la red.
    Net(Vec3),
    /// Roza la cinta y pasa.
    Cord(Vec3),
}

/// Altura de la red a esa distancia del centro.
pub fn net_height(x: f32) -> f32 {
    NET_TOP + (POST_TOP - NET_TOP) * (x.abs() / POST).min(1.0)
}

/// Eje de giro de una bola que va hacia `dir`: `top` de −1 (cortada) a 1 (liftada) y `side`, efecto
/// lateral, positivo si la curva se va a la derecha de quien la ve alejarse.
pub fn spin(dir: Vec3, top: f32, side: f32) -> Vec3 {
    let d = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::NEG_Z);
    (Vec3::Y.cross(d) * top - Vec3::Y * side) * TOPSPIN
}

impl Ball {
    fn pull(&self, v: Vec3) -> Vec3 {
        let speed = v.length();
        let mut a = Vec3::NEG_Y * GRAVITY - v * speed * AIR * DRAG;
        let turn = self.spin.length();
        if turn > 1.0 && speed > 0.1 {
            // Magnus: cuanto más gira respecto a lo que avanza, más tuerce.
            let lift = 1.0 / (2.0 + speed / (TRUE_RADIUS * turn));
            a += (self.spin / turn).cross(v) * speed * AIR * lift;
        }
        a
    }

    /// Avanza `STEP`. Si toca algo, lo dice, ya con la velocidad que le queda.
    pub fn step(&mut self, ground: &Surface) -> Option<Touch> {
        let was = self.at;
        // Punto medio: con este paso el error no llega al milímetro.
        let mid = self.v + self.pull(self.v) * STEP * 0.5;
        self.at += mid * STEP;
        self.v += self.pull(mid) * STEP;
        if was.z != 0.0 && was.z.signum() != self.at.z.signum() {
            let p = was.lerp(self.at, was.z / (was.z - self.at.z));
            let over = p.y - net_height(p.x);
            if p.x.abs() < POST && p.y > 0.0 {
                if over < 0.0 {
                    self.at = Vec3::new(p.x, p.y, was.z.signum() * (RADIUS + 0.02));
                    self.v = Vec3::new(self.v.x * 0.2, self.v.y.min(0.0) * 0.3, -self.v.z * 0.07);
                    self.spin = Vec3::ZERO;
                    return Some(Touch::Net(p));
                } else if over < RADIUS * 0.8 {
                    self.v = Vec3::new(self.v.x * 0.8, self.v.y.abs() * 0.35 + 1.3, self.v.z * 0.62);
                    self.spin *= 0.3;
                    return Some(Touch::Cord(p));
                }
            }
        }
        if self.at.y < RADIUS && self.v.y < 0.0 {
            self.at.y = RADIUS;
            let hard = -self.v.y;
            self.land(ground);
            return Some(Touch::Ground(self.at, hard));
        }
        None
    }

    /// Bote con agarre: el liftado sale disparado hacia delante y el cortado se frena y se queda bajo.
    fn land(&mut self, s: &Surface) {
        let hard = -self.v.y;
        let slip = Vec3::new(self.v.x, 0.0, self.v.z) + self.spin.cross(Vec3::NEG_Y * TRUE_RADIUS);
        let slip = Vec3::new(slip.x, 0.0, slip.z);
        // Una esfera hueca deja de resbalar al perder dos quintos del deslizamiento.
        let push = (s.grip * (1.0 + s.bounce) * hard).min(0.4 * slip.length());
        let way = slip.normalize_or_zero();
        self.v -= way * push;
        self.spin += Vec3::Y.cross(way) * push * 1.5 / TRUE_RADIUS;
        self.v.y = if hard < 0.35 { 0.0 } else { hard * (s.bounce - 0.006 * hard).max(0.5) };
    }
}

/// El camino que va a seguir la bola.
#[derive(Clone, Debug, Default)]
pub struct Track {
    /// Una posición cada `Track::TICK`.
    pub path: Vec<Vec3>,
    /// Cuándo y dónde bota.
    pub bounces: Vec<(f32, Vec3)>,
    /// Se queda en la red.
    pub netted: bool,
    /// Roza la cinta.
    pub cord: bool,
}

impl Track {
    const EVERY: usize = 4;
    pub const TICK: f32 = STEP * Self::EVERY as f32;

    /// Hasta el segundo bote, o `seconds`.
    pub fn of(mut ball: Ball, ground: &Surface, seconds: f32) -> Self {
        let mut t = Track { path: vec![ball.at], ..default() };
        for k in 1..=(seconds / STEP) as usize {
            match ball.step(ground) {
                Some(Touch::Ground(p, _)) => t.bounces.push((k as f32 * STEP, p)),
                Some(Touch::Net(_)) => t.netted = true,
                Some(Touch::Cord(_)) => t.cord = true,
                None => {}
            }
            if k % Self::EVERY == 0 {
                t.path.push(ball.at);
            }
            if t.bounces.len() > 1 {
                break;
            }
        }
        t
    }

    pub fn at(&self, t: f32) -> Vec3 {
        let k = (t / Self::TICK).max(0.0);
        let i = (k as usize).min(self.path.len() - 1);
        self.path[i].lerp(self.path[(i + 1).min(self.path.len() - 1)], k.fract())
    }

    pub fn seconds(&self) -> f32 {
        (self.path.len() - 1) as f32 * Self::TICK
    }
}

/// Bola que sale de `from` y toca el suelo por primera vez en `to`, `time` segundos después, sin
/// contar con la red.
pub fn aim(from: Vec3, to: Vec3, time: f32, top: f32, side: f32) -> Ball {
    let to = Vec3::new(to.x, RADIUS, to.z);
    let mut ball = Ball { at: from, v: (to - from) / time + Vec3::Y * GRAVITY * time * 0.5, spin: spin(to - from, top, side) };
    let steps = (time / STEP).round().max(1.0);
    for _ in 0..12 {
        let mut b = ball;
        for _ in 0..steps as usize {
            let mid = b.v + b.pull(b.v) * STEP * 0.5;
            b.at += mid * STEP;
            b.v += b.pull(mid) * STEP;
        }
        let miss = to - b.at;
        ball.v += miss / time * 1.1;
        if miss.length() < 0.004 {
            break;
        }
    }
    ball
}

/// Altura a la que cruza la red, respecto a la cinta. `None` si no la cruza.
pub fn clearance(mut ball: Ball) -> Option<f32> {
    for _ in 0..1000 {
        let was = ball.at;
        ball.at += ball.v * STEP;
        ball.v += ball.pull(ball.v) * STEP;
        if was.z.signum() != ball.at.z.signum() {
            return Some(ball.at.y - net_height(ball.at.x));
        }
        if ball.at.y < 0.0 {
            return None;
        }
    }
    None
}

/// Como `aim`, pero pasa la red con al menos `margin` metros de sobra: si con ese tiempo no puede,
/// vuela más alta y más despacio. Devuelve también lo que tarda en botar.
pub fn over(from: Vec3, to: Vec3, time: f32, top: f32, side: f32, margin: f32) -> (Ball, f32) {
    let mut time = time;
    loop {
        let ball = aim(from, to, time, top, side);
        if from.z.signum() == to.z.signum() || time > 3.5 || clearance(ball).is_some_and(|c| c >= margin + RADIUS) {
            return (ball, time);
        }
        time *= 1.03;
    }
}

/// La misma bola, desviada lo justo para que se estrelle en la red.
pub fn into_net(ball: Ball) -> Ball {
    let mut b = ball;
    for _ in 0..40 {
        if clearance(b).is_none_or(|c| c < -0.12) {
            break;
        }
        b.v.y -= 0.25;
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn landing(b: Ball) -> (f32, Vec3) {
        Track::of(b, &Surface::HARD, 5.0).bounces[0]
    }

    /// Golpes de fondo, voleas, globos, dejadas y saques: caen donde dicen y cuando dicen.
    #[test]
    fn shots_land_where_they_are_aimed() {
        for (from, to, time, top, side) in [
            (Vec3::new(1.0, 0.9, 12.0), Vec3::new(-3.0, 0.0, -10.0), 1.3, 0.4, 0.0),
            (Vec3::new(-4.0, 0.7, 12.5), Vec3::new(4.8, 0.0, -9.0), 1.6, 0.9, 0.0),
            (Vec3::new(2.0, 1.4, 3.0), Vec3::new(-1.0, 0.0, -8.0), 0.7, -0.2, 0.0),
            (Vec3::new(0.0, 0.8, 11.0), Vec3::new(2.0, 0.0, -10.5), 2.4, 0.1, 0.0),
            (Vec3::new(1.0, 1.0, -11.0), Vec3::new(0.0, 0.0, 3.0), 1.7, -0.9, 0.2),
            (Vec3::new(1.4, 2.15, 11.8), Vec3::new(-2.5, 0.0, -5.6), 0.75, 0.4, 0.3),
        ] {
            let (b, t) = over(from, to, time, top, side, 0.2);
            let (when, at) = landing(b);
            assert!(at.xz().distance(to.xz()) < 0.12, "{from} → {to}: cae en {at}");
            assert!((when - t).abs() < 0.03 && t >= time, "{when} y no {t}");
            assert!(clearance(b).unwrap() >= 0.2);
        }
    }

    #[test]
    fn an_ordinary_shot_clears_the_net_with_room() {
        let (b, t) = over(Vec3::new(0.5, 0.9, 12.0), Vec3::new(0.0, 0.0, -9.5), 1.35, 0.3, 0.0, 0.25);
        assert!((0.4..2.4).contains(&clearance(b).unwrap()), "{:?}", clearance(b));
        assert!(t < 1.5 && (12.0..30.0).contains(&b.v.length()), "{t} {}", b.v.length());
        assert!(!Track::of(b, &Surface::HARD, 4.0).netted);
    }

    #[test]
    fn hard_serves_fit_in_the_box() {
        let (b, t) = over(Vec3::new(1.4, 2.15, 11.8), Vec3::new(-0.4, 0.0, -5.9), 0.5, 0.35, 0.0, 0.08);
        let (_, at) = landing(b);
        assert!(at.z > -SERVICE && at.x < 0.0, "{at}");
        assert!((0.5..0.85).contains(&t) && b.v.length() * 3.6 > 100.0, "{t} s, {} km/h", b.v.length() * 3.6);
    }

    #[test]
    fn topspin_dips_and_kicks_and_slice_floats_and_stays_low() {
        let shot = |top| {
            let b = Ball { at: Vec3::new(0.0, 1.0, 11.0), v: Vec3::new(0.0, 5.0, -20.0), spin: spin(Vec3::NEG_Z, top, 0.0) };
            let t = Track::of(b, &Surface::HARD, 5.0);
            let (when, at) = t.bounces[0];
            (at.z, t.at(when + 0.05).z - t.at(when + 0.25).z)
        };
        let (top, flat, cut) = (shot(0.9), shot(0.0), shot(-0.9));
        assert!(top.0 > flat.0 + 1.0 && flat.0 > cut.0 + 1.0, "{top:?} {flat:?} {cut:?}");
        assert!(top.1 > cut.1 * 1.3, "y sale más deprisa: {top:?} {cut:?}");
    }

    #[test]
    fn side_spin_curves() {
        let end = |side| landing(Ball { at: Vec3::new(0.0, 2.0, 11.0), v: Vec3::new(0.0, 2.0, -22.0), spin: spin(Vec3::NEG_Z, 0.0, side) }).1.x;
        assert!(end(0.6) > 0.3 && end(-0.6) < -0.3, "{} {}", end(0.6), end(-0.6));
    }

    #[test]
    fn low_balls_stay_in_the_net_and_the_cord_lets_them_pass() {
        let low = Ball { at: Vec3::new(0.0, 0.6, 4.0), v: Vec3::new(0.0, 0.0, -15.0), spin: Vec3::ZERO };
        let t = Track::of(low, &Surface::HARD, 4.0);
        assert!(t.netted && t.bounces[0].1.z > 0.0);
        let mut found = false;
        for k in 0..400 {
            let t = Track::of(Ball { v: Vec3::new(0.0, 1.5 + 0.005 * k as f32, -15.0), ..low }, &Surface::HARD, 4.0);
            if t.cord {
                found = true;
                assert!(t.bounces[0].1.z < 0.0, "roza y pasa: {}", t.bounces[0].1);
            }
        }
        assert!(found);
        // Junto a los postes la red es más alta.
        assert!(net_height(5.0) > net_height(0.0) && net_height(99.0) == POST_TOP);
        let (fine, _) = over(Vec3::new(0.0, 0.9, 11.0), Vec3::new(1.0, 0.0, -9.0), 1.3, 0.3, 0.0, 0.3);
        assert!(Track::of(into_net(fine), &Surface::HARD, 4.0).netted);
    }

    #[test]
    fn a_dropped_ball_bounces_less_each_time_and_never_sinks() {
        let mut b = Ball { at: Vec3::new(0.0, 2.54, 5.0), ..default() };
        let (mut tops, mut top) = (vec![], 0.0f32);
        for _ in 0..240 * 8 {
            let touch = b.step(&Surface::HARD);
            assert!(b.at.y >= RADIUS - 1e-4 && b.at.is_finite());
            top = top.max(b.at.y);
            if touch.is_some() {
                tops.push(std::mem::take(&mut top));
            }
        }
        // La de reglamento sube a algo más de 1,3 m al soltarla desde 2,54.
        assert!((1.25..1.6).contains(&tops[1]), "{tops:?}");
        assert!(tops.windows(2).all(|w| w[1] <= w[0] + 1e-3));
    }
}
