//! Las cuentas del pedaleo, sin pantalla: ritmo, aguante, cuestas, aire y rebufo. Todo va en metros,
//! segundos y «empuje», donde 1 es un buen ritmo de paseo largo y 2 lo más que da un esprint.

use crate::motion::Side;

/// Paso fijo de la simulación.
pub const STEP: f32 = 1.0 / 60.0;
/// Pedaladas por segundo de un buen ritmo.
pub const PACE: f32 = 2.2;
/// Potencia de un empuje de 1, por kilo.
const POWER: f32 = 9.3;
/// Lo más que se acelera al salir.
const KICK: f32 = 2.4;
const ROLL: f32 = 0.15;
const AIR: f32 = 0.005;
const GRAVITY: f32 = 9.81;
/// Parte del aire que quita ir a rebufo.
const SHELTER: f32 = 0.27;
/// Aguante con el que se vuelve a pedalear fuerte después de vaciarse, y lo que se da mientras.
const AGAIN: f32 = 0.34;
const EMPTY: f32 = 0.55;
/// Lo que llena un botellín.
pub const DRINK: f32 = 0.34;

/// Ritmo de las pedaladas de una persona.
#[derive(Clone, Copy, Debug)]
pub struct Cadence {
    /// Pedaladas por segundo, suavizadas.
    pub rate: f32,
    /// Lo parejas que van, de 0 a 1.
    pub steady: f32,
    last: Option<Side>,
    gap: f32,
    since: f32,
}

impl Default for Cadence {
    fn default() -> Self {
        Self { rate: 0.0, steady: 0.5, last: None, gap: 0.0, since: 9.0 }
    }
}

impl Cadence {
    /// Una pedalada. Repetir lado vale la mitad: hay que alternar.
    pub fn stroke(&mut self, side: Side, force: f32) {
        let gap = self.since.clamp(0.12, 2.0);
        let worth = (0.9 + 0.2 * force) * if self.last == Some(side) { 0.5 } else { 1.0 };
        let now = worth / gap;
        // Arranca de golpe y después se afina.
        self.rate += (now - self.rate) * if self.rate < 0.6 { 0.75 } else { 0.38 };
        if self.gap > 0.0 {
            let even = 1.0 - ((gap / self.gap).ln().abs() / 0.5).min(1.0);
            self.steady += (even - self.steady) * 0.25;
        }
        (self.last, self.gap, self.since) = (Some(side), gap, 0.0);
    }

    pub fn tick(&mut self, dt: f32) {
        self.since += dt;
        // Si no llega la siguiente, el ritmo cae solo.
        self.rate = self.rate.min(1.15 / self.since.max(0.05));
        if self.since > 1.2 {
            self.rate = (self.rate - 2.0 * dt).max(0.0);
            self.steady = 0.5;
        }
    }

    /// Segundos sin pedalear.
    pub fn idle(&self) -> f32 {
        self.since
    }

    /// Empuje que sale de este ritmo.
    pub fn push(&self) -> f32 {
        push(self.rate) * (0.95 + 0.07 * self.steady)
    }
}

/// Del ritmo al empuje: crece deprisa hasta el buen ritmo, tiene una meseta cómoda y después sube
/// hasta el esprint.
pub fn push(rate: f32) -> f32 {
    const CURVE: [(f32, f32); 6] = [(0.0, 0.0), (0.9, 0.52), (1.6, 0.92), (2.6, 1.05), (3.4, 1.55), (4.4, 2.0)];
    let k = CURVE.partition_point(|p| p.0 <= rate).clamp(1, CURVE.len() - 1);
    let ((a, x), (b, y)) = (CURVE[k - 1], CURVE[k]);
    x + (y - x) * ((rate - a) / (b - a)).clamp(0.0, 1.0)
}

/// Lo que hay debajo y delante en este paso.
#[derive(Clone, Copy, Debug, Default)]
pub struct Way {
    /// Cuesta: metros que sube por metro.
    pub slope: f32,
    /// Rebufo, de 0 a 1.
    pub draft: f32,
    /// Roza el bordillo.
    pub rough: bool,
}

/// Las piernas y la bici de uno.
#[derive(Clone, Copy, Debug)]
pub struct Legs {
    pub speed: f32,
    /// Aguante, de 0 a 1.
    pub stamina: f32,
    /// Vaciado: no da más hasta que se recupera.
    pub blown: bool,
    /// Lo que está empujando de verdad.
    pub push: f32,
}

impl Default for Legs {
    fn default() -> Self {
        Self { speed: 0.0, stamina: 1.0, blown: false, push: 0.0 }
    }
}

impl Legs {
    /// Un paso. `want` es el empuje que pide y `strong`, lo fuerte que es. Devuelve si acaba de
    /// vaciarse.
    pub fn step(&mut self, want: f32, strong: f32, way: Way, dt: f32) -> bool {
        let want = if self.blown { want.min(EMPTY) } else { want };
        self.push += (want - self.push) * (1.0 - (-6.0 * dt).exp());
        let v = self.speed;
        let force = (POWER * strong * self.push / v.max(1.0)).min(KICK * (0.45 + 0.8 * self.push).min(1.25));
        let air = AIR * (1.0 - SHELTER * way.draft) * v * v;
        let drag = if v > 0.02 { ROLL + air + if way.rough { 1.1 } else { 0.0 } } else { 0.0 };
        self.speed = (v + (force - drag - GRAVITY * way.slope) * dt).clamp(0.0, 24.0);
        self.stamina = (self.stamina + self.breath(way) * dt).clamp(0.0, 1.0);
        if self.blown {
            self.blown = self.stamina < AGAIN;
        } else if self.stamina <= 0.0 {
            self.blown = true;
            return true;
        }
        false
    }

    /// Aguante que se gana o se pierde por segundo.
    pub fn breath(&self, way: Way) -> f32 {
        let hard = (self.push - 1.06).max(0.0);
        let rest = (0.9 - self.push).max(0.0);
        let hill = if way.slope > 0.0 { -0.30 * way.slope * self.push } else { -0.75 * way.slope };
        let base = 0.004 + 0.075 * rest - 0.098 * hard + 0.045 * way.draft + hill;
        if self.blown { base.max(0.055) } else { base }
    }

    pub fn drink(&mut self) {
        self.stamina = (self.stamina + DRINK).min(1.0);
        self.blown = false;
    }
}

/// Lo que se tumba la bici en una curva, en radianes: `turn` es la velocidad de giro, positiva a la
/// derecha.
pub fn bank(speed: f32, turn: f32) -> f32 {
    (speed * turn / GRAVITY).atan().clamp(-0.62, 0.62)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Velocidad y aguante tras `secs` segundos.
    fn ride(legs: Legs, want: f32, way: Way, secs: f32) -> Legs {
        let mut l = legs;
        (0..(secs / STEP) as usize).for_each(|_| { l.step(want, 1.0, way, STEP); });
        l
    }

    fn kmh(want: f32, way: Way) -> f32 {
        // Con las piernas siempre frescas, para ver a cuánto se pone.
        let mut l = Legs::default();
        for _ in 0..6000 {
            l.stamina = 1.0;
            l.step(want, 1.0, way, STEP);
        }
        l.speed * 3.6
    }

    #[test]
    fn speeds_are_those_of_a_brisk_ride() {
        let flat = Way::default();
        assert!((38.0..44.0).contains(&kmh(1.0, flat)), "{}", kmh(1.0, flat));
        assert!((52.0..62.0).contains(&kmh(2.0, flat)), "{}", kmh(2.0, flat));
        assert!(kmh(1.0, Way { draft: 1.0, ..flat }) > kmh(1.0, flat) + 2.5);
        let (up, down) = (kmh(1.0, Way { slope: 0.06, ..flat }), kmh(1.0, Way { slope: -0.06, ..flat }));
        assert!((22.0..34.0).contains(&up) && (48.0..70.0).contains(&down), "{up} {down}");
        assert!(kmh(0.35, Way { slope: 0.08, ..flat }) > 7.0, "ni flojo ni cuesta arriba se para nadie");
        // En cuatro segundos ya se va a buen paso.
        assert!(ride(Legs::default(), 1.0, flat, 4.0).speed > 6.5);
    }

    #[test]
    fn sprinting_empties_you_and_resting_brings_you_back() {
        let flat = Way::default();
        let cruise = ride(Legs::default(), 1.0, flat, 60.0);
        assert!(cruise.stamina > 0.95 && !cruise.blown);
        let hard = ride(Legs::default(), 2.0, flat, 8.0);
        assert!((0.1..0.5).contains(&hard.stamina), "{}", hard.stamina);
        let mut l = Legs::default();
        let burst = (0..3000).find(|_| l.step(2.0, 1.0, flat, STEP)).expect("nadie esprinta para siempre");
        assert!((8.0..16.0).contains(&(burst as f32 * STEP)));
        // Vaciado se va más despacio que a ritmo, aunque se pedalee como un loco…
        let tired = ride(l, 2.0, flat, 4.0);
        assert!(tired.blown && tired.push < 0.6);
        // … y a los pocos segundos se vuelve.
        assert!(!ride(l, 0.9, flat, 8.0).blown);
        l.drink();
        assert!(!l.blown);
        let half = Legs { stamina: 0.4, speed: 11.0, ..Legs::default() };
        assert!(ride(half, 1.0, Way { draft: 1.0, ..flat }, 5.0).stamina > ride(half, 1.0, flat, 5.0).stamina + 0.15);
        assert!(ride(half, 0.0, flat, 4.0).stamina > 0.6);
        assert!(ride(half, 1.0, Way { slope: -0.06, ..flat }, 4.0).stamina > 0.55);
    }

    #[test]
    fn a_steady_beat_pushes_and_silence_does_not() {
        let mut c = Cadence::default();
        let beat = |c: &mut Cadence, gap: f32, n: usize| {
            for k in 0..n {
                c.stroke(if k % 2 == 0 { Side::Left } else { Side::Right }, 0.7);
                (0..(gap / STEP) as usize).for_each(|_| c.tick(STEP));
            }
        };
        beat(&mut c, 1.0 / PACE, 8);
        assert!((0.93..1.12).contains(&c.push()) && c.steady > 0.8, "{} {}", c.push(), c.rate);
        beat(&mut c, 0.25, 10);
        assert!(c.push() > 1.6, "{}", c.push());
        (0..240).for_each(|_| c.tick(STEP));
        assert!(c.push() < 0.05);
        // Machacar siempre el mismo pedal no sirve.
        let mut one = Cadence::default();
        for _ in 0..12 {
            one.stroke(Side::Left, 0.7);
            (0..27).for_each(|_| one.tick(STEP));
        }
        assert!(one.push() < 0.75, "{}", one.push());
    }

    #[test]
    fn bikes_lean_into_the_corner() {
        assert!(bank(12.0, 0.2) > 0.2 && bank(12.0, -0.2) < -0.2 && bank(12.0, 0.0) == 0.0);
    }
}
