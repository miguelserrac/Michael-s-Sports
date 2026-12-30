//! El balón: vuelo, aro, tablero, red y botes de verdad, con paso fijo. El origen es el centro de la
//! pista y se ataca hacia −Z. Todo son funciones puras: lo mismo lanzado sale siempre igual.

use bevy::prelude::*;

pub const R: f32 = crate::gear::radius::BASKET;
const GRAVITY: f32 = 9.81;
/// Paso de la simulación.
const STEP: f32 = 1.0 / 300.0;

/// Mitad de la pista: ancho y largo.
pub const HALF: Vec2 = Vec2::new(7.5, 14.0);
/// Centro del aro y su radio, hasta el centro del hierro.
pub const HOOP: Vec3 = Vec3::new(0.0, 3.05, -12.425);
pub const RING: f32 = 0.238;
const IRON: f32 = 0.010;
/// Tablero: centro y semilados.
pub const BOARD: Vec3 = Vec3::new(0.0, 3.435, HOOP.z - RING - 0.15 - 0.025);
pub const PANEL: Vec3 = Vec3::new(0.90, 0.525, 0.025);
/// Poste de la canasta, acolchado.
pub const POST: Vec2 = Vec2::new(0.0, -15.1);
const PAD: f32 = 0.22;
/// Largo de la red y su boca de abajo.
pub const NET: f32 = 0.42;
pub const NECK: f32 = 0.145;

/// Lo que ha tocado el balón, con la fuerza del golpe en m/s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Rim(f32),
    Board(f32),
    Floor(f32),
    /// Ha entrado.
    Score,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    pub at: Vec3,
    pub v: Vec3,
    /// Giro, en rad/s.
    pub spin: Vec3,
    pub turn: Quat,
    /// Ya ha pasado por el aro: baja por la red.
    pub through: bool,
    /// Ha tocado el tablero, el aro.
    pub glass: bool,
    pub iron: bool,
    left: f32,
}

/// De 0 a 1 con salida y llegada suaves.
pub fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Punto más cercano de una caja.
fn on_box(p: Vec3, c: Vec3, half: Vec3) -> Vec3 {
    c + (p - c).clamp(-half, half)
}

impl Ball {
    pub fn new(at: Vec3, v: Vec3) -> Self {
        // Efecto hacia atrás, como sale de la mano.
        let side = v.cross(Vec3::Y).normalize_or(Vec3::X);
        Self { at, v, spin: side * 11.0, turn: Quat::IDENTITY, through: false, glass: false, iron: false, left: 0.0 }
    }

    /// Avanza `dt` segundos y apunta lo que toca.
    pub fn advance(&mut self, dt: f32, out: &mut Vec<Touch>) {
        self.left += dt.min(0.25);
        while self.left >= STEP {
            self.left -= STEP;
            self.step(out);
        }
    }

    fn step(&mut self, out: &mut Vec<Touch>) {
        let was = self.at;
        self.v.y -= GRAVITY * STEP;
        self.at += self.v * STEP;
        self.turn = (Quat::from_scaled_axis(self.spin * STEP) * self.turn).normalize();
        let low = HOOP.y - self.at.y;
        let flat = self.at.xz().distance(HOOP.xz());
        // Cruza el plano del aro, de arriba abajo y por dentro.
        if !self.through && was.y > HOOP.y && self.at.y <= HOOP.y && flat < RING - 0.03 {
            self.through = true;
            out.push(Touch::Score);
        }
        if self.through && low < NET + R {
            // La red lo frena y lo endereza.
            self.v *= Vec3::new(1.0 - 13.0 * STEP, 1.0 - if self.v.y < -2.4 { 5.5 * STEP } else { 0.0 }, 1.0 - 13.0 * STEP);
            let free = (0.16 - 0.35 * low.max(0.0)).max(0.02);
            if low > 0.0 && flat > free {
                let d = (self.at.xz() - HOOP.xz()) / flat;
                self.at.x = HOOP.x + d.x * free;
                self.at.z = HOOP.z + d.y * free;
                let out = self.v.xz().dot(d).max(0.0);
                self.v.x -= d.x * out * 1.2;
                self.v.z -= d.y * out * 1.2;
            }
            return;
        }
        // Aro.
        let d = self.at.xz() - HOOP.xz();
        let ring = HOOP + (d.normalize_or(Vec2::Y) * RING).extend(0.0).xzy();
        if self.bounce(ring, IRON, 0.52, 0.88).is_some_and(|hard| { out.push(Touch::Rim(hard)); true }) {
            self.iron = true;
        }
        // Soporte entre el aro y el tablero.
        let arm = on_box(self.at, Vec3::new(0.0, HOOP.y - 0.03, (HOOP.z - RING + BOARD.z) / 2.0), Vec3::new(0.09, 0.02, 0.08));
        if let Some(hard) = self.bounce(arm, 0.0, 0.5, 0.9) {
            out.push(Touch::Rim(hard));
        }
        if let Some(hard) = self.bounce(on_box(self.at, BOARD, PANEL), 0.0, 0.66, 0.92) {
            self.glass = true;
            out.push(Touch::Board(hard));
        }
        let post = Vec3::new(POST.x, self.at.y.clamp(0.0, 2.9), POST.y);
        if let Some(hard) = self.bounce(post, PAD, 0.35, 0.8) {
            out.push(Touch::Floor(hard * 0.5));
        }
        // Suelo.
        if self.at.y < R {
            self.at.y = R;
            let hard = -self.v.y;
            if hard > 0.0 {
                self.v.y = if hard > 0.45 { hard * 0.76 } else { 0.0 };
                if hard > 0.45 {
                    out.push(Touch::Floor(hard));
                }
                // El efecto se gasta en el bote y el balón acaba rodando.
                let roll = Vec3::new(self.v.x, 0.0, self.v.z);
                let slip = roll + self.spin.cross(Vec3::NEG_Y * R);
                let grip = if hard > 0.45 { 0.28 } else { 0.02 };
                self.v -= Vec3::new(slip.x, 0.0, slip.z) * grip;
                self.spin = self.spin.lerp(Vec3::Y.cross(roll) / R, if hard > 0.45 { 0.5 } else { 0.05 });
            }
            if self.v.y.abs() < 0.1 {
                self.v.x *= 1.0 - 0.35 * STEP;
                self.v.z *= 1.0 - 0.35 * STEP;
            }
        }
    }

    /// Rebota contra algo de radio `r` centrado en `p`. Devuelve la fuerza del choque.
    fn bounce(&mut self, p: Vec3, r: f32, lively: f32, slide: f32) -> Option<f32> {
        let d = self.at - p;
        let far = d.length();
        if far >= R + r || far < 1e-5 {
            return None;
        }
        let n = d / far;
        self.at = p + n * (R + r);
        let into = -self.v.dot(n);
        if into <= 0.0 {
            return None;
        }
        // Lo que se desliza se frena un poco, y el efecto tira de él.
        let along = self.v + n * into;
        let drag = self.spin.cross(-n * R) * 0.10;
        self.v = along * slide - drag + n * into * lively;
        self.spin *= 0.7;
        Some(into)
    }
}

/// Velocidad para ir de `from` a `to` saliendo con ese ángulo hacia arriba.
pub fn aim(from: Vec3, to: Vec3, angle: f32) -> Vec3 {
    let d = to - from;
    let x = d.xz().length().max(0.05);
    // Cuanto más cerca del aro, más hay que levantarlo.
    let angle = angle.max((d.y / x).atan() + 0.25);
    let (s, c) = angle.sin_cos();
    let v2 = GRAVITY * x * x / (2.0 * c * (x * s - d.y * c)).max(0.05);
    let way = d.xz() / x;
    Vec3::new(way.x * c, s, way.y * c) * v2.sqrt()
}

/// Segundos de un tiro bueno hasta el aro, bajando.
pub fn flight(from: Vec3, v: Vec3) -> f32 {
    let h = HOOP.y - from.y;
    (v.y + (v.y * v.y - 2.0 * GRAVITY * h).max(0.0).sqrt()) / GRAVITY
}

/// Ángulo de un buen tiro.
pub const ARC: f32 = 0.905;

/// Un tiro que se desvía: `long` es cuánto sobra o falta de velocidad (0,02 es un dos por ciento) y
/// `side`, los radianes que se va a un lado (a la derecha es positivo).
pub fn shoot(from: Vec3, lift: f32, long: f32, side: f32) -> Vec3 {
    // Al fondo del aro mejor que al borde.
    let to = HOOP + (HOOP - from).with_y(0.0).normalize_or_zero() * 0.02;
    // De cerca, más bombeado: si no, entraría de lado.
    let steep = ((4.0 - from.xz().distance(HOOP.xz())) * 0.11).max(0.0);
    Quat::from_rotation_y(-side) * aim(from, to, ARC + steep + lift) * (1.0 + long)
}

/// ¿Entra? Cuenta también si lo hizo tocando tablero y aro.
pub fn fate(mut b: Ball) -> Fate {
    let mut out = vec![];
    for _ in 0..(5.0 / 0.05) as usize {
        b.advance(0.05, &mut out);
        if b.through {
            return Fate { good: true, clean: !b.iron && !b.glass, lucky: b.iron && b.glass };
        }
        if b.at.y < 1.4 {
            break;
        }
    }
    Fate { good: false, clean: !b.iron && !b.glass, lucky: false }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fate {
    pub good: bool,
    /// Sin tocar ni aro ni tablero. Si no entra, ni lo ha olido.
    pub clean: bool,
    /// Ha tocado las dos cosas y ha entrado.
    pub lucky: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    const HAND: Vec3 = Vec3::new(0.0, 2.2, -5.4);

    fn shot(from: Vec3, long: f32, side: f32) -> Fate {
        fate(Ball::new(from, shoot(from, 0.0, long, side)))
    }

    #[test]
    fn a_good_shot_goes_in_from_everywhere() {
        for a in -12..=12 {
            let a = a as f32 / 12.0 * 1.5;
            for far in [1.4f32, 3.0, 5.0, 7.0, 9.0] {
                let from = Vec3::new(a.sin() * far, 2.2, HOOP.z + a.cos() * far);
                assert!(shot(from, 0.0, 0.0).good, "desde {from}");
                if far > 2.5 {
                    assert!(shot(from, 0.0, 0.0).clean, "limpio desde {from}");
                }
            }
        }
    }

    #[test]
    fn errors_miss_little_by_little() {
        let good = |f: &dyn Fn(f32) -> Fate| (0..200).map(|k| k as f32 / 200.0).take_while(|e| f(*e).good).count() as f32 / 200.0;
        // Lo que se puede pasar de fuerza y a un lado sin que deje de entrar.
        let (long, short, side) = (good(&|e| shot(HAND, e, 0.0)), good(&|e| shot(HAND, -e, 0.0)), good(&|e| shot(HAND, 0.0, e)));
        assert!((0.005..0.08).contains(&long) && (0.005..0.05).contains(&short) && (0.010..0.05).contains(&side), "{long} {short} {side}");
        assert!(!shot(HAND, -0.12, 0.0).good && !shot(HAND, 0.0, 0.12).good);
        assert!(shot(HAND, -0.12, 0.0).clean, "corto, no toca nada");
    }

    #[test]
    fn iron_and_glass_send_it_back() {
        let mut b = Ball::new(HAND, shoot(HAND, 0.0, 0.05, 0.0));
        let mut out = vec![];
        b.advance(0.2, &mut out);
        for _ in 0..40 {
            b.advance(0.05, &mut out);
        }
        assert!(b.glass && !b.at.is_nan(), "{out:?}");
        assert!(b.at.z > BOARD.z, "no atraviesa el tablero: {}", b.at);
        // Ningún rebote gana fuerza.
        let mut b = Ball::new(HOOP + Vec3::new(RING, 1.5, 0.0), Vec3::ZERO);
        b.spin = Vec3::ZERO;
        let energy = |b: &Ball| b.v.length_squared() / 2.0 + GRAVITY * b.at.y;
        let mut e = energy(&b);
        for _ in 0..200 {
            b.advance(0.02, &mut out);
            assert!(energy(&b) < e + 0.05, "{} > {e}", energy(&b));
            e = energy(&b);
        }
    }

    #[test]
    fn the_net_lets_it_down_softly() {
        let mut b = Ball::new(HAND, shoot(HAND, 0.0, 0.0, 0.0));
        let mut out = vec![];
        while !b.through {
            b.advance(1.0 / 60.0, &mut out);
        }
        while b.at.y > HOOP.y - NET - R {
            b.advance(1.0 / 60.0, &mut out);
            assert!(b.at.xz().distance(HOOP.xz()) < RING, "se sale de la red: {}", b.at);
        }
        assert!(b.v.xz().length() < 1.2 && b.v.y > -5.0, "{}", b.v);
        assert_eq!(out.iter().filter(|t| **t == Touch::Score).count(), 1);
        // Y acaba botando y parándose.
        for _ in 0..60 * 25 {
            b.advance(1.0 / 60.0, &mut out);
        }
        assert!(b.at.y < R + 0.05 && b.v.length() < 1.0, "{} {}", b.at, b.v);
        assert!(out.iter().filter(|t| matches!(t, Touch::Floor(_))).count() > 4);
    }

    #[test]
    fn frames_do_not_change_the_shot() {
        let run = |dt: f32| {
            let mut b = Ball::new(HAND, shoot(HAND, 0.0, 0.021, 0.006));
            let mut out = vec![];
            (0..(3.0 / dt).round() as usize).for_each(|_| b.advance(dt, &mut out));
            b
        };
        assert!(run(1.0 / 60.0).at.distance(run(1.0 / 20.0).at) < 0.08);
    }

    #[test]
    fn luck_exists() {
        let lucky = (0..60).flat_map(|i| (-10..=10).map(move |j| (i, j))).filter(|(i, j)| shot(HAND, *i as f32 * 0.002, *j as f32 * 0.003).lucky).count();
        assert!(lucky > 3, "{lucky}");
    }
}
