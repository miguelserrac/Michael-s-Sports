//! Cómo va una moto de agua: gas, inercia, derrape, olas, rampas y chapuzones. Cuentas puras, a
//! paso fijo, en metros y segundos y en las coordenadas de la sede.

use bevy::prelude::*;

/// Paso fijo de la física.
pub const STEP: f32 = 1.0 / 60.0;
/// Velocidad punta, en m/s, sin rachas ni turbo.
pub const TOP: f32 = 17.0;
const GRAVITY: f32 = 13.0;
/// Lo que dura un turbo y cuánto sube la punta.
pub const TURBO: f32 = 1.7;
const TURBO_TOP: f32 = 1.38;
/// Turbos que caben.
pub const TANK: f32 = 3.0;
/// Lo que se tarda en volver a montar tras caerse.
pub const SPLASHED: f32 = 1.7;

/// Lo que pide quien conduce.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drive {
    /// De -1 (izquierda) a 1.
    pub wheel: f32,
    pub gas: bool,
    pub turbo: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ski {
    pub pos: Vec3,
    pub vel: Vec3,
    /// 0 mira a +Z, como el modelo.
    pub yaw: f32,
    /// Radianes por segundo.
    pub turn: f32,
    pub throttle: f32,
    /// Segundos de turbo que quedan, y turbos guardados.
    pub boost: f32,
    pub tank: f32,
    /// Segundos en el aire; 0, en el agua.
    pub air: f32,
    /// Segundos desde que se cayó.
    pub down: Option<f32>,
    /// Velocidad de lado, para la espuma del derrape.
    pub slide: f32,
    /// Cuánto se hunde al caer, y con qué rapidez: es un muelle, solo para verlo.
    pub dip: f32,
    dip_v: f32,
}

pub fn dir(yaw: f32) -> Vec3 {
    Vec3::new(yaw.sin(), 0.0, yaw.cos())
}

pub fn right(f: Vec3) -> Vec3 {
    Vec3::new(-f.z, 0.0, f.x)
}

/// Lo que le pasa a una moto en un paso.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Jolt {
    /// Despega; `ramp`, desde una rampa.
    Leap { ramp: bool },
    /// Cae al agua: segundos en el aire, golpe en m/s y si venía bien puesta.
    Land { air: f32, hit: f32, clean: bool },
    Spill,
    Turbo,
    Up,
}

/// Rampa flotante: sube a lo largo de `dir` y acaba en un labio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramp {
    /// Centro de la base, y hacia dónde sube.
    pub at: Vec3,
    pub dir: Vec3,
}

pub const RAMP: Vec3 = Vec3::new(5.6, 1.7, 8.0);

impl Ramp {
    /// De 0 (entrada) a 1 (labio) y metros a la derecha.
    fn place(&self, p: Vec3) -> (f32, f32) {
        let d = p - self.at;
        (d.dot(self.dir) / RAMP.z + 0.5, d.dot(right(self.dir)))
    }

    fn height(&self, p: Vec3) -> Option<f32> {
        let (k, side) = self.place(p);
        ((0.0..=1.0).contains(&k) && side.abs() <= RAMP.x / 2.0).then(|| ramp_curve(k))
    }
}

/// Perfil de la rampa: entra suave y acaba con cuesta.
pub fn ramp_curve(k: f32) -> f32 {
    -0.10 + (RAMP.y + 0.10) * k.powf(1.35)
}

/// Ola que cruza el recorrido una y otra vez: nace, avanza, y se deshace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roller {
    /// Por donde pasa en mitad de su viaje, y hacia dónde va.
    pub at: Vec3,
    pub dir: Vec3,
    /// De 0 a 1.
    pub phase: f32,
}

/// Altura, mitad de la cresta, grosor, lo que recorre y lo que tarda.
pub const WAVE_TALL: f32 = 0.95;
pub const WAVE_HALF: f32 = 11.0;
pub const WAVE_THICK: f32 = 2.7;
const WAVE_RUN: f32 = 22.0;
const WAVE_TIME: f32 = 6.0;

impl Roller {
    /// Centro y altura (0–1) en el segundo `t`.
    pub fn now(&self, t: f32) -> (Vec3, f32) {
        let k = (t / WAVE_TIME + self.phase).rem_euclid(1.0);
        (self.at + self.dir * (k - 0.5) * WAVE_RUN, (k * std::f32::consts::PI).sin().powf(0.6))
    }

    fn height(&self, p: Vec3, t: f32) -> f32 {
        let (c, k) = self.now(t);
        let d = p - c;
        let (along, across) = (d.dot(self.dir) / WAVE_THICK, d.dot(right(self.dir)).abs() / WAVE_HALF);
        if across >= 1.0 || along.abs() > 3.0 { 0.0 } else { WAVE_TALL * k * (-along * along).exp() * (1.0 - across.powi(4)) }
    }
}

/// El agua y lo que hay en ella.
pub struct Sea<'a> {
    /// Oleaje que se dibuja: altura en (x, z) y segundo.
    pub swell: &'a dyn Fn(f32, f32, f32) -> f32,
    pub ramps: &'a [Ramp],
    pub rollers: &'a [Roller],
}

impl Sea<'_> {
    /// Altura de lo que se pisa, y si es una rampa.
    pub fn height(&self, p: Vec3, t: f32) -> (f32, bool) {
        let water = (self.swell)(p.x, p.z, t) + self.rollers.iter().map(|r| r.height(p, t)).fold(0.0, f32::max);
        match self.ramps.iter().find_map(|r| r.height(p)) {
            Some(h) if h > water => (h, true),
            _ => (water, false),
        }
    }

    /// Hacia dónde mira el agua bajo una moto: la inclinación con la que se dibuja.
    pub fn normal(&self, p: Vec3, f: Vec3, t: f32) -> Vec3 {
        let h = |d: Vec3| p.with_y(self.height(p + d, t).0) + d;
        let (a, b, r) = (h(f * 0.9), h(-f * 0.9), right(f) * 0.6);
        (a - b).cross(h(-r) - h(r)).normalize_or(Vec3::Y)
    }
}

impl Ski {
    pub fn new(pos: Vec3, facing: Vec3) -> Self {
        Self {
            pos, vel: Vec3::ZERO, yaw: facing.x.atan2(facing.z), turn: 0.0, throttle: 0.0, boost: 0.0, tank: 1.0, air: 0.0, down: None,
            slide: 0.0, dip: 0.0, dip_v: 0.0,
        }
    }

    pub fn dir(&self) -> Vec3 {
        dir(self.yaw)
    }

    pub fn speed(&self) -> f32 {
        self.vel.xz().length()
    }

    /// Tira a quien la lleva.
    pub fn spill(&mut self) -> Jolt {
        (self.down, self.boost, self.throttle) = (Some(0.0), 0.0, 0.0);
        Jolt::Spill
    }

    /// Un paso. `power` multiplica la punta: rachas y goma elástica.
    pub fn step(&mut self, d: Drive, power: f32, sea: &Sea, t: f32) -> Option<Jolt> {
        let dt = STEP;
        let ease = |k: f32| 1.0 - (-k * dt).exp();
        let mut jolt = None;
        self.dip_v += (-90.0 * self.dip - 11.0 * self.dip_v) * dt;
        self.dip += self.dip_v * dt;
        let d = if let Some(s) = &mut self.down {
            *s += dt;
            if *s >= SPLASHED {
                self.down = None;
                self.vel = self.dir() * 5.0;
                jolt = Some(Jolt::Up);
            }
            Drive::default()
        } else {
            d
        };
        let fallen = self.down.is_some();
        self.boost = (self.boost - dt).max(0.0);
        if d.turbo && self.tank >= 1.0 && self.boost <= 0.0 && !fallen {
            self.tank -= 1.0;
            self.boost = TURBO;
            jolt = Some(Jolt::Turbo);
        }
        let boosted = self.boost > 0.0;
        // Sin gas avanza despacito: nadie se queda clavado.
        let want = if fallen { 0.0 } else if d.gas || boosted { 1.0 } else { 0.2 };
        self.throttle += (want - self.throttle) * ease(5.0);

        let f = self.dir();
        let flat = self.vel.with_y(0.0);
        let (mut along, mut side) = (flat.dot(f), flat.dot(right(f)));
        let grip = |v: f32| (v / 5.0).clamp(0.35, 1.0) * (1.0 - 0.22 * (v / 24.0).min(1.0));
        if self.air == 0.0 {
            let goal = TOP * power * self.throttle * if boosted { TURBO_TOP } else { 1.0 };
            along += (goal - along) * ease(if fallen { 1.6 } else if goal < along { 0.55 } else if boosted { 2.0 } else { 0.75 });
            // El derrape frena de lado y devuelve parte del empuje.
            let lost = side * ease(2.6);
            side -= lost;
            along += lost.abs() * 0.45;
            self.turn += (-d.wheel.clamp(-1.0, 1.0) * 1.65 * grip(along.abs()) - self.turn) * ease(6.5);
        } else {
            self.turn += (-d.wheel.clamp(-1.0, 1.0) * 0.9 - self.turn) * ease(2.0);
        }
        self.slide = side;
        let flat = f * along + right(f) * side;
        self.yaw += self.turn * dt;

        let next = self.pos + flat * dt;
        let (h, on_ramp) = sea.height(next, t + dt);
        let (was, ramp) = sea.height(self.pos, t);
        let mut y = self.vel.y;
        if self.air == 0.0 {
            // Pegada al agua, salvo que esta caiga más deprisa de lo que cae ella.
            let follow = (h - was) / dt + (was - self.pos.y) * 9.0;
            let free = y - GRAVITY * dt;
            if free > follow + if ramp && !on_ramp { 0.0 } else { 0.55 } && self.speed() > 6.0 && !fallen {
                (self.air, y) = (dt, free);
                jolt = jolt.or(Some(Jolt::Leap { ramp }));
            } else {
                y = follow.clamp(-14.0, 14.0);
            }
            self.pos = next.with_y(self.pos.y + y * dt);
        } else {
            y -= GRAVITY * dt;
            self.air += dt;
            self.pos = next.with_y(self.pos.y + y * dt);
            if self.pos.y <= h {
                let rise = (h - sea.height(next, t).0) / dt;
                let hit = (rise - y).max(0.0);
                // Muy atravesada, al agua.
                let off = if along.hypot(side) > 5.0 { side.abs().atan2(along) } else { 0.0 };
                jolt = Some(Jolt::Land { air: self.air, hit, clean: off < 0.35 });
                (self.pos.y, self.air, y) = (h, 0.0, rise);
                self.dip_v -= hit * 0.42;
                if off > 1.15 {
                    jolt = Some(self.spill());
                }
            }
        }
        self.vel = flat.with_y(y);
        jolt
    }

    /// Aparta la moto de algo redondo que no se mueve. Devuelve lo fuerte que le ha dado.
    pub fn shove(&mut self, at: Vec3, r: f32) -> Option<f32> {
        let d = (self.pos - at).with_y(0.0);
        let far = d.length();
        if far >= r || self.pos.y > 2.6 {
            return None;
        }
        let n = if far > 1e-3 { d / far } else { Vec3::X };
        self.pos += n * (r - far);
        let into = -self.vel.dot(n);
        if into > 0.0 {
            self.vel += n * into * 1.35;
            // Y enseña el morro hacia fuera, para salir solo.
            let f = self.dir();
            self.yaw += f.xz().angle_to((f + n * 0.8).xz()) * -0.35;
        }
        Some(into.max(0.0))
    }

    /// Contra el costado o la trasera de una rampa se resbala; de frente se sube.
    pub fn slip_off(&mut self, ramp: &Ramp) -> Option<f32> {
        let (k, side) = ramp.place(self.pos);
        let (wide, long) = (RAMP.x / 2.0 + 0.4, 0.5 / RAMP.z);
        if !(0.0..=1.0 + long).contains(&k) || side.abs() > wide || ramp_curve(k.min(1.0)) - self.pos.y < 0.6 {
            return None;
        }
        let r = right(ramp.dir);
        let (out, push) = if (1.0 + long - k) * RAMP.z < wide - side.abs() { (ramp.dir, (1.0 + long - k) * RAMP.z) } else { (r * side.signum(), wide - side.abs()) };
        self.pos += out * push;
        let into = -self.vel.dot(out);
        if into > 0.0 {
            self.vel += out * into * 1.3;
        }
        if out == ramp.dir {
            // De culo no se sube: resbala hacia el costado más cercano y enseña el morro.
            let way = r * if side < 0.0 { -1.0 } else { 1.0 };
            self.pos += way * 3.0 * STEP;
            self.yaw -= self.dir().xz().angle_to((self.dir() + way * 2.0).xz()) * 0.06;
        }
        Some(into.max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLAT: fn(f32, f32, f32) -> f32 = |_, _, _| 0.0;

    fn sea() -> Sea<'static> {
        Sea { swell: &FLAT, ramps: &[], rollers: &[] }
    }

    fn go(s: &mut Ski, d: Drive, sea: &Sea, seconds: f32) -> Vec<Jolt> {
        (0..(seconds / STEP) as usize).filter_map(|k| s.step(d, 1.0, sea, k as f32 * STEP)).collect()
    }

    const GAS: Drive = Drive { wheel: 0.0, gas: true, turbo: false };

    #[test]
    fn gas_speeds_up_and_letting_go_keeps_drifting() {
        let mut s = Ski::new(Vec3::ZERO, Vec3::NEG_Z);
        go(&mut s, GAS, &sea(), 1.0);
        assert!((6.0..13.0).contains(&s.speed()), "{}", s.speed());
        go(&mut s, GAS, &sea(), 7.0);
        assert!((s.speed() - TOP).abs() < 0.5 && s.pos.z < -90.0 && s.pos.x.abs() < 0.01, "{s:?}");
        go(&mut s, Drive::default(), &sea(), 1.0);
        assert!(s.speed() > 9.0, "tiene inercia: {}", s.speed());
        go(&mut s, Drive::default(), &sea(), 20.0);
        assert!((2.0..5.0).contains(&s.speed()), "nunca se queda clavada: {}", s.speed());
    }

    #[test]
    fn the_wheel_turns_to_its_side_and_the_tail_slides() {
        for k in [-1.0, 1.0f32] {
            let mut s = Ski::new(Vec3::ZERO, Vec3::NEG_Z);
            go(&mut s, GAS, &sea(), 4.0);
            let x = s.pos.x;
            go(&mut s, Drive { wheel: k, ..GAS }, &sea(), 0.8);
            assert!((s.pos.x - x) * k > 1.5, "{k}: {}", s.pos.x);
            // La velocidad se queda atrás respecto al morro: derrapa.
            assert!(s.slide * k < -1.0, "{k}: {}", s.slide);
            assert!(s.speed() > 12.0);
        }
    }

    #[test]
    fn the_turning_circle_fits_the_courses() {
        let mut s = Ski::new(Vec3::ZERO, Vec3::NEG_Z);
        go(&mut s, Drive { wheel: 1.0, ..GAS }, &sea(), 6.0);
        let r = s.speed() / s.turn.abs();
        assert!((8.0..15.0).contains(&r), "{r}");
    }

    #[test]
    fn turbo_spends_one_and_is_faster() {
        let mut s = Ski::new(Vec3::ZERO, Vec3::NEG_Z);
        go(&mut s, GAS, &sea(), 6.0);
        let j = go(&mut s, Drive { turbo: true, ..GAS }, &sea(), 1.5);
        assert_eq!(j, [Jolt::Turbo]);
        assert!(s.tank == 0.0 && s.speed() > TOP * 1.25, "{}", s.speed());
        assert!(go(&mut s, Drive { turbo: true, ..GAS }, &sea(), 3.0).is_empty(), "sin turbos no hay turbo");
    }

    #[test]
    fn a_ramp_throws_it_and_it_lands_well() {
        let ramps = [Ramp { at: Vec3::new(0.0, 0.0, -90.0), dir: Vec3::NEG_Z }];
        let sea = Sea { swell: &FLAT, ramps: &ramps, rollers: &[] };
        let mut s = Ski::new(Vec3::ZERO, Vec3::NEG_Z);
        let (mut top, mut seen) = (0.0f32, vec![]);
        for k in 0..600 {
            seen.extend(s.step(GAS, 1.0, &sea, k as f32 * STEP));
            top = top.max(s.pos.y);
        }
        assert!(matches!(seen[..], [Jolt::Leap { ramp: true }, Jolt::Land { clean: true, air, .. }] if (0.7..1.9).contains(&air)), "{seen:?}");
        assert!((2.0..4.5).contains(&top), "{top}");
    }

    #[test]
    fn a_wave_gives_a_hop_and_the_calm_swell_does_not() {
        let rollers = [Roller { at: Vec3::new(0.0, 0.0, -80.0), dir: Vec3::Z, phase: 0.0 }];
        let mut hops = 0;
        for start in 0..12 {
            let mut s = Ski::new(Vec3::ZERO, Vec3::NEG_Z);
            let sea = Sea { swell: &FLAT, ramps: &[], rollers: &rollers };
            let t0 = start as f32 * 0.5;
            hops += (0..600).filter_map(|k| s.step(GAS, 1.0, &sea, t0 + k as f32 * STEP)).filter(|j| matches!(j, Jolt::Land { air, .. } if *air > 0.3)).count();
        }
        assert!(hops >= 8, "{hops}");
        let swell = |x: f32, z: f32, t: f32| 0.085 * (x * 0.129 + z * 0.346 + t * 1.9).sin() + 0.05 * (x * -0.457 + z * 0.343 + t * 2.37).sin();
        let sea = Sea { swell: &swell, ramps: &[], rollers: &[] };
        let mut s = Ski::new(Vec3::ZERO, Vec3::NEG_Z);
        assert!(go(&mut s, GAS, &sea, 8.0).iter().all(|j| !matches!(j, Jolt::Land { air, .. } if *air > 0.3)));
        assert!((s.pos.y - swell(s.pos.x, s.pos.z, 8.0)).abs() < 0.08);
    }

    #[test]
    fn landing_sideways_is_a_dip_and_it_gets_up_alone() {
        let mut s = Ski::new(Vec3::Y * 3.0, Vec3::NEG_Z);
        (s.vel, s.air) = (Vec3::X * 12.0, 0.1);
        let j = go(&mut s, GAS, &sea(), 4.0);
        assert_eq!(j, [Jolt::Spill, Jolt::Up]);
        assert!(s.down.is_none() && s.speed() > 5.0);
    }

    #[test]
    fn bumps_are_soft_and_never_trap_it() {
        let ramp = Ramp { at: Vec3::new(0.0, 0.0, 60.0), dir: Vec3::NEG_Z };
        let ramps = [ramp];
        let sea = Sea { swell: &FLAT, ramps: &ramps, rollers: &[] };
        // Contra una roca, y contra la trasera de una rampa.
        for (facing, rock) in [(Vec3::NEG_Z, Some(Vec3::new(0.05, 0.0, -50.0))), (Vec3::Z, None)] {
            let mut s = Ski::new(Vec3::ZERO, facing);
            for k in 0..900 {
                s.step(GAS, 1.0, &sea, k as f32 * STEP);
                rock.map(|r| s.shove(r, 4.0));
                s.slip_off(&ramp);
                assert!(s.pos.is_finite() && s.pos.y < 3.0);
            }
            assert!(s.pos.distance(Vec3::ZERO) > 70.0 && s.speed() > 12.0, "{facing} {s:?}");
        }
    }
}
