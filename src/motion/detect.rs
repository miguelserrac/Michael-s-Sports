//! Detectores de gestos: funciones puras de una serie de muestras a `Act` y `Control`.

use std::collections::VecDeque;

use bevy::prelude::*;

use super::{Act, Control, Gesture, Sample, Side, Signal, Source, Swing};

/// Segundos de movimiento que se recuerdan.
const MEMORY: f32 = 1.2;
/// Velocidad angular de un golpe pleno, en rad/s, con sensibilidad 1.
const FULL: f32 = 14.0;
/// Fracción del gesto pleno a partir de la que empieza a ser un golpe.
const START: f32 = 0.32;
/// Descanso tras un golpe: el brazo vuelve y no debe contar.
const REST: f32 = 0.45;
/// Segundos antes de soltar en los que se busca el gesto de un lanzamiento.
const RELEASE: f32 = 0.35;

/// Sigue el móvil de un jugador.
#[derive(Default)]
pub struct Tracker {
    samples: VecDeque<Sample>,
    /// Giro que lleva la dirección del móvil al centrarlo hacia la tele.
    zero: Option<Quat>,
    /// Golpe en marcha: velocidad máxima vista y cuándo.
    peak: Option<(f32, f32)>,
    /// Hasta cuándo no se admite otro golpe.
    rest: f32,
    /// Último lado de una palada o pedalada.
    last_side: Option<Side>,
    pub signal: Signal,
}

impl Tracker {
    /// Guarda la orientación actual como cero: el móvil apunta a la tele.
    pub fn center(&mut self) {
        self.zero = self.samples.back().map(|s| yaw_of(s.q).inverse());
        self.signal.centered = true;
    }

    /// Empieza de nuevo con otra actividad, sin olvidar el centro.
    pub fn reset(&mut self) {
        self.peak = None;
        self.rest = 0.0;
        self.last_side = None;
    }

    pub fn tick(&mut self, dt: f32) {
        if let Some(q) = &mut self.signal.quiet {
            *q += dt;
            if *q > 1.0 {
                self.signal.rate = 0.0;
            }
        }
    }

    /// Orientación respecto al centro.
    pub fn blade(&self, s: &Sample) -> Quat {
        (self.zero.unwrap_or_else(|| yaw_of(s.q).inverse()) * s.q).normalize()
    }

    /// Añade una muestra y deja en `out` lo que haya ocurrido con ella. `sensitivity`: 1 lo
    /// normal, más para quien hace gestos pequeños.
    pub fn feed(&mut self, s: Sample, gesture: Option<Gesture>, sensitivity: f32, control: &mut Control, out: &mut Vec<Act>) {
        if let Some(last) = self.samples.back() {
            let dt = s.t - last.t;
            if dt <= 0.0 {
                // El reloj del móvil ha vuelto atrás: otra página u otra sesión.
                if dt < -0.5 { self.samples.clear() } else { return }
            } else {
                let rate = 1.0 / dt.max(1e-3);
                self.signal.rate = if self.signal.rate == 0.0 { rate } else { self.signal.rate + (rate - self.signal.rate) * 0.08 };
            }
        }
        (self.signal.quiet, self.signal.spin, self.signal.accel) = (Some(0.0), s.spin, s.accel);
        self.samples.push_back(s);
        while self.samples.front().is_some_and(|f| s.t - f.t > MEMORY) {
            self.samples.pop_front();
        }
        control.source = Source::Sensors;
        control.blade = self.blade(&s);
        let up = control.blade * Vec3::Y;
        let nose = control.blade * Vec3::NEG_Z;
        control.lean = (Vec2::new(up.x, -up.z) * 1.6).clamp(-Vec2::ONE, Vec2::ONE);
        control.aim = (Vec2::new(nose.x, nose.y) * 2.4 * sensitivity).clamp(-Vec2::ONE, Vec2::ONE);
        control.wheel = wheel(s.q);
        let Some(g) = gesture else { return };
        let speed = s.spin.length() / FULL * sensitivity;
        if g.strikes() {
            self.strike(s, speed, sensitivity, out);
        } else if g.alternates() {
            self.alternate(&s, sensitivity, out);
        } else if g == Gesture::Board && s.accel.length() > 9.0 / sensitivity && s.t > self.rest && (s.q * s.accel).y > 0.0 {
            self.rest = s.t + 0.6;
            out.push(Act::Hop((s.accel.length() * sensitivity / 22.0).clamp(0.2, 1.0)));
        }
    }

    /// Un golpe se anuncia en cuanto su velocidad deja de crecer.
    fn strike(&mut self, s: Sample, speed: f32, sensitivity: f32, out: &mut Vec<Act>) {
        if s.t < self.rest {
            return;
        }
        match self.peak {
            None if speed > START => self.peak = Some((speed, s.t)),
            Some((top, _)) if speed >= top => self.peak = Some((speed, s.t)),
            Some((top, at)) if speed < top * 0.85 => {
                self.peak = None;
                self.rest = s.t + REST;
                out.push(Act::Swing(Swing { ago: s.t - at, ..self.shape(at, sensitivity) }));
            }
            _ => {}
        }
    }

    fn alternate(&mut self, s: &Sample, sensitivity: f32, out: &mut Vec<Act>) {
        // Balanceo alrededor del eje que apunta a la tele.
        let roll = (self.blade(s) * s.spin).z * sensitivity;
        let side = if roll > 0.0 { Side::Left } else { Side::Right };
        if roll.abs() > 2.4 && self.last_side != Some(side) && s.t > self.rest {
            self.last_side = Some(side);
            self.rest = s.t + 0.14;
            out.push(Act::Stroke(side, (roll.abs() / 9.0).clamp(0.2, 1.0)));
        }
    }

    /// Se ha soltado el botón: ¿era un lanzamiento?
    pub fn release(&mut self, sensitivity: f32) -> Act {
        let Some(now) = self.samples.back().map(|s| s.t) else { return Act::Drop };
        let best = self.samples.iter().filter(|s| now - s.t <= RELEASE).max_by(|a, b| a.spin.length().total_cmp(&b.spin.length()));
        match best {
            Some(s) if s.spin.length() / FULL * sensitivity > START * 0.7 => Act::Throw(Swing { ago: 0.0, ..self.shape(s.t, sensitivity) }),
            _ => Act::Drop,
        }
    }

    /// Fuerza, dirección y efecto del gesto que tuvo su máximo en `at`.
    fn shape(&self, at: f32, sensitivity: f32) -> Swing {
        let Some(s) = self.samples.iter().min_by(|a, b| (a.t - at).abs().total_cmp(&(b.t - at).abs())) else { return Swing::SOFT };
        let blade = self.blade(s);
        let turn = blade * s.spin;
        // Hacia dónde barre el gesto visto desde el jugador: ω × «hacia la tele». Con la punta
        // del móvil no valdría: a mitad de un golpe amplio ya apunta a otro lado.
        let tip = turn.cross(Vec3::NEG_Z);
        let way = tip.normalize_or_zero();
        // Muñeca: giro alrededor del eje largo del móvil, sumado durante el gesto.
        let wrist: f32 = self
            .samples
            .iter()
            .zip(self.samples.iter().skip(1))
            .filter(|(a, _)| (at - 0.25..=at + 0.05).contains(&a.t))
            .map(|(a, b)| -a.spin.z * (b.t - a.t))
            .sum();
        Swing {
            power: (s.spin.length() / FULL * sensitivity).clamp(0.0, 1.3),
            side: way.x.clamp(-1.0, 1.0),
            lift: way.y.clamp(-1.0, 1.0),
            spin: (wrist * 1.1 * sensitivity).clamp(-1.0, 1.0),
            ago: 0.0,
        }
    }
}

/// Parte horizontal de la orientación: hacia dónde apunta el borde superior del móvil.
fn yaw_of(q: Quat) -> Quat {
    let nose = q * Vec3::NEG_Z;
    // Con el móvil de pie, lo que apunta a la tele es su espalda.
    let way = if nose.y.abs() > 0.9 { q * Vec3::NEG_Y * nose.y.signum() } else { nose };
    Quat::from_rotation_y(f32::atan2(-way.x, -way.z))
}

/// Móvil apaisado y sujeto por los bordes, como un manillar: cuánto se ha girado, de −1 a 1. Vale
/// con cualquiera de los dos lados arriba. Tumbado sobre la mesa, cuenta hacia dónde se inclina.
fn wheel(q: Quat) -> f32 {
    // Dónde está el cielo visto desde el móvil. Su borde superior es −Z y su derecha, +X.
    let up = q.inverse() * Vec3::Y;
    let face = Vec2::new(up.x, -up.z);
    if face.length() < 0.3 {
        return (-up.x * 2.0).clamp(-1.0, 1.0);
    }
    let turn = f32::atan2(face.x, face.y);
    let off = turn - std::f32::consts::FRAC_PI_2 * turn.signum();
    (-off / 50f32.to_radians()).clamp(-1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gesto sintético: 60 muestras por segundo girando alrededor de `axis` (ejes de la escena)
    /// con un pico de `top` rad/s.
    fn trace(axis: Vec3, top: f32, roll: f32) -> Vec<Sample> {
        let mut q = Quat::IDENTITY;
        (0..60)
            .map(|k| {
                let t = k as f32 / 60.0;
                let v = top * (-((t - 0.5) / 0.12).powi(2)).exp();
                // La velocidad angular llega en los ejes del móvil.
                let spin = q.inverse() * (axis * v) + Vec3::NEG_Z * roll * (v / top);
                q = (q * Quat::from_scaled_axis(spin / 60.0)).normalize();
                Sample { t, q, spin, accel: Vec3::ZERO }
            })
            .collect()
    }

    fn run(g: Gesture, samples: &[Sample]) -> Vec<Act> {
        let (mut t, mut c, mut out) = (Tracker::default(), Control::default(), vec![]);
        for (k, s) in samples.iter().enumerate() {
            t.feed(*s, Some(g), 1.0, &mut c, &mut out);
            if k == 0 {
                t.center();
            }
        }
        out
    }

    #[test]
    fn one_swing_is_one_hit_with_its_direction() {
        // Giro alrededor de la vertical hacia la izquierda: la punta va a la izquierda.
        let out = run(Gesture::Racket, &trace(Vec3::Y, 14.0, 0.0));
        let [Act::Swing(s)] = out[..] else { panic!("{out:?}") };
        assert!(s.side < -0.8 && (0.8..1.2).contains(&s.power) && s.ago < 0.15, "{s:?}");
        let out = run(Gesture::Racket, &trace(Vec3::NEG_Y, 9.0, 0.0));
        let [Act::Swing(s)] = out[..] else { panic!("{out:?}") };
        assert!(s.side > 0.8 && s.power < 0.8, "{s:?}");
    }

    #[test]
    fn a_still_hand_does_nothing() {
        assert!(run(Gesture::Racket, &trace(Vec3::Y, 2.0, 0.0)).is_empty());
    }

    #[test]
    fn releasing_mid_gesture_throws_and_standing_still_drops() {
        let feed = |samples: &[Sample]| {
            let (mut t, mut c, mut out) = (Tracker::default(), Control::default(), vec![]);
            samples.iter().for_each(|s| t.feed(*s, Some(Gesture::Bowl), 1.0, &mut c, &mut out));
            t.release(1.0)
        };
        let throw = trace(Vec3::X, 12.0, 0.0);
        assert!(matches!(feed(&throw[..34]), Act::Throw(s) if s.power > 0.6 && s.lift > 0.5));
        assert_eq!(feed(&trace(Vec3::X, 1.0, 0.0)[..34]), Act::Drop);
        assert_eq!(Tracker::default().release(1.0), Act::Drop);
    }

    #[test]
    fn the_wrist_gives_spin_to_its_side() {
        let spin = |roll| match run(Gesture::Racket, &trace(Vec3::X, 12.0, roll))[..] {
            [Act::Swing(s)] => s.spin,
            ref o => panic!("{o:?}"),
        };
        assert!(spin(6.0) > 0.3 && spin(-6.0) < -0.3 && spin(0.0).abs() < 0.1);
    }

    #[test]
    fn strokes_alternate_sides() {
        let samples: Vec<_> = (0..180)
            .map(|k| {
                let t = k as f32 / 60.0;
                Sample { t, q: Quat::IDENTITY, spin: Vec3::Z * 6.0 * (t * std::f32::consts::TAU).sin(), accel: Vec3::ZERO }
            })
            .collect();
        let sides: Vec<_> = run(Gesture::Canoe, &samples).iter().map(|a| match a { Act::Stroke(s, _) => *s, o => panic!("{o:?}") }).collect();
        assert_eq!(sides.len(), 6);
        assert!(sides.windows(2).all(|w| w[0] != w[1]));
    }

    #[test]
    fn the_wheel_turns_with_either_side_up() {
        // De pie frente a la cara, apaisado con cada lado arriba, y girado 25° a la derecha.
        for side in [-1.0, 1.0] {
            let stand = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_y(side * std::f32::consts::FRAC_PI_2);
            assert!(wheel(stand).abs() < 0.02, "{}", wheel(stand));
            let right = Quat::from_rotation_z(-25f32.to_radians()) * stand;
            assert!((wheel(right) - 0.5).abs() < 0.05, "{}", wheel(right));
        }
    }

    #[test]
    fn centring_removes_the_compass_heading() {
        let q = Quat::from_rotation_y(1.3);
        let s = Sample { t: 0.0, q, spin: Vec3::ZERO, accel: Vec3::ZERO };
        let (mut t, mut c, mut out) = (Tracker::default(), Control::default(), vec![]);
        t.feed(s, None, 1.0, &mut c, &mut out);
        t.center();
        let right = Sample { t: 0.02, q: q * Quat::from_rotation_y(-0.2), ..s };
        t.feed(right, None, 1.0, &mut c, &mut out);
        assert!(c.aim.x > 0.3 && c.aim.y.abs() < 0.01, "{:?}", c.aim);
    }

    #[test]
    fn a_clock_that_goes_back_starts_again() {
        let (mut t, mut c, mut out) = (Tracker::default(), Control::default(), vec![]);
        for s in trace(Vec3::Y, 14.0, 0.0).into_iter().chain(trace(Vec3::Y, 14.0, 0.0)) {
            t.feed(Sample { t: s.t + 50.0 * (out.is_empty() as u8 as f32), ..s }, Some(Gesture::Racket), 1.0, &mut c, &mut out);
        }
        assert!(!out.is_empty());
    }
}
