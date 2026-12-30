//! Vuelo de avioneta de juguete, sin pantalla: alabeo, morro, impulso y freno, y las ayudas para que
//! nadie se estrelle. Ante el monte, el mar o el puente, el avión corrige solo o rebota.

use bevy::prelude::*;

use crate::island::road;

pub const STEP: f32 = 1.0 / 60.0;
/// Metros por segundo de crucero, con impulso y frenando.
pub const CRUISE: f32 = 27.0;
pub const FAST: f32 = 46.0;
pub const SLOW: f32 = 16.0;
/// Metros que se dejan bajo las ruedas en tierra y en el mar.
const OVER_LAND: f32 = 7.0;
const OVER_SEA: f32 = 2.4;
/// Todo el mapa: centro, radio en el que se da la vuelta y techo.
pub const MAP: (Vec2, f32, f32) = (Vec2::ZERO, 850.0, 330.0);

/// Lo que mandan los mandos.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stick {
    /// A la derecha y hacia arriba, de −1 a 1.
    pub turn: f32,
    pub climb: f32,
    pub boost: bool,
    pub brake: bool,
}

/// Lo que hay debajo y alrededor.
pub struct Sky<'a> {
    /// Altura del terreno; por debajo de 0, mar.
    pub height: &'a dyn Fn(f32, f32) -> f32,
    /// Cosas altas y delgadas: centro, radio y altura del remate.
    pub posts: &'a [(Vec2, f32, f32)],
    /// Con el puente grande en su sitio.
    pub bridge: bool,
    /// Zona de vuelo: centro, radio y techo.
    pub zone: (Vec2, f32, f32),
}

impl Sky<'_> {
    /// Lo más bajo que se puede volar en un punto.
    pub fn floor(&self, x: f32, z: f32) -> f32 {
        let h = (self.height)(x, z);
        // Del mar a la tierra, sin escalón.
        h.max(0.0) + OVER_SEA + (OVER_LAND - OVER_SEA) * (h / 3.0).clamp(0.0, 1.0)
    }

    /// Tablero del puente en ese punto: su altura, si se está encima o debajo.
    pub fn deck(&self, p: Vec3) -> Option<f32> {
        if !self.bridge || p.x.abs() > 170.0 || (p.z - 474.0).abs() > 24.0 {
            return None;
        }
        // Ahí la carretera va casi recta, de oeste a este.
        let s = road().at(p.x);
        ((p.z - s.pos.z).abs() < s.half + 4.0).then_some(s.pos.y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    /// Ha rozado el suelo, el mar o algo alto.
    Bounce,
}

#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub pos: Vec3,
    /// Rumbo (0 mira a +Z y crece hacia la izquierda), morro (arriba, positivo) y alabeo (a la
    /// derecha, positivo).
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub speed: f32,
    /// Lo que le queda del rebote.
    pub shaken: f32,
    /// Fuera del mapa: está dando la vuelta sola.
    pub astray: bool,
    old: (Vec3, f32, f32, f32),
}

fn ease(k: f32) -> f32 {
    1.0 - (-k * STEP).exp()
}

/// Lo que hay que girar para ir de un rumbo a otro, por el lado corto.
pub fn swing(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

pub fn heading(d: Vec3) -> f32 {
    d.x.atan2(d.z)
}

impl Plane {
    pub fn new(pos: Vec3, yaw: f32) -> Self {
        Self { pos, yaw, pitch: 0.0, roll: 0.0, speed: CRUISE, shaken: 0.0, astray: false, old: (pos, yaw, 0.0, 0.0) }
    }

    pub fn dir(&self) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(s * self.pitch.cos(), self.pitch.sin(), c * self.pitch.cos())
    }

    pub fn rotation(&self) -> Quat {
        turned(self.yaw, self.pitch, self.roll)
    }

    /// Dónde dibujarlo, a una parte `k` del último paso.
    pub fn pose(&self, k: f32) -> Transform {
        let (p, yaw, pitch, roll) = self.old;
        let mid = |a: f32, b: f32| a + (b - a) * k;
        Transform::from_translation(p.lerp(self.pos, k)).with_rotation(turned(yaw + swing(yaw, self.yaw) * k, mid(pitch, self.pitch), mid(roll, self.roll)))
    }

    /// Un paso. `agile` multiplica lo cerrado que gira y `quick`, lo que corre.
    pub fn step(&mut self, stick: &Stick, sky: &Sky, agile: f32, quick: f32) -> Option<Touch> {
        self.old = (self.pos, self.yaw, self.pitch, self.roll);
        self.shaken = (self.shaken - STEP).max(0.0);
        let (mut turn, mut climb) = (stick.turn.clamp(-1.0, 1.0), stick.climb.clamp(-1.0, 1.0));
        // Al salir del mapa, vuelve sola y con suavidad.
        let (center, edge, top) = sky.zone;
        let away = self.pos.xz() - center;
        self.astray = away.length() > edge;
        if self.astray {
            let k = ((away.length() - edge) / 50.0).min(1.0);
            let home = swing(self.yaw, (-away.x).atan2(-away.y));
            turn += ((-home * 1.6).clamp(-1.0, 1.0) - turn) * k;
        }
        if self.pos.y > top - 40.0 {
            climb = climb.min((top - self.pos.y) / 40.0);
        }
        self.roll += (turn * 1.05 - self.roll) * ease(4.2);
        self.yaw -= self.roll.sin() * 1.18 * agile * (CRUISE / self.speed).clamp(0.7, 1.35) * STEP;
        let mut want = climb * 0.66;
        // El terreno que viene: se levanta el morro lo que haga falta.
        let flat = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        for t in [0.35f32, 0.8, 1.4, 2.1] {
            let far = self.speed * t;
            let p = self.pos + flat * far;
            let need = sky.floor(p.x, p.z) + 0.6 - self.pos.y;
            if need > -far * 0.9 {
                want = want.max((need / far).atan().min(1.05));
            }
            // El tablero del puente: por debajo o por encima, lo que pille más cerca.
            if let Some(deck) = sky.deck(p) {
                let way = self.pos.y + want.sin() * far - deck;
                if way.abs() < 5.5 {
                    let to = deck + if self.pos.y > deck - 0.5 { 6.0 } else { -6.5 };
                    want = ((to - self.pos.y) / far).atan();
                }
            }
        }
        self.pitch += (want - self.pitch) * ease(if want > climb * 0.66 + 0.02 { 6.0 } else { 3.4 });
        let to = quick * if stick.boost { FAST } else if stick.brake { SLOW } else { CRUISE };
        self.speed += (to - self.speed) * ease(if stick.boost { 1.5 } else { 0.9 }) - 7.5 * self.pitch.sin() * STEP;
        self.speed = self.speed.clamp(12.0, 62.0);
        self.pos += self.dir() * self.speed * STEP;
        self.settle(sky)
    }

    /// Nada se atraviesa: se rebota.
    fn settle(&mut self, sky: &Sky) -> Option<Touch> {
        let mut hit = false;
        let floor = sky.floor(self.pos.x, self.pos.z);
        if self.pos.y < floor {
            hit = self.pitch < -0.12;
            self.pos.y = floor;
            self.pitch = self.pitch.max(0.0);
        }
        for (at, r, top) in sky.posts {
            let d = self.pos.xz() - *at;
            let r = r + 2.4;
            if self.pos.y < *top && d.length_squared() < r * r {
                let away = d.normalize_or(Vec2::X);
                self.pos = (*at + away * r).extend(self.pos.y).xzy();
                self.yaw += swing(self.yaw, away.x.atan2(away.y)) * 0.5;
                self.speed *= 0.75;
                hit = true;
            }
        }
        if let Some(deck) = sky.deck(self.pos) {
            let up = self.pos.y - deck;
            if (-3.6..3.2).contains(&up) {
                let way = if up > -0.5 { 1.0 } else { -1.0 };
                self.pos.y = deck + if way > 0.0 { 3.2 } else { -3.6 };
                hit = self.pitch * way < -0.05;
                self.pitch = 0.18 * way;
            }
        }
        if hit && self.shaken == 0.0 {
            self.shaken = 0.8;
            self.speed *= 0.88;
            return Some(Touch::Bounce);
        }
        None
    }
}

/// Rumbo, morro y alabeo de algo que mira a +Z.
pub fn turned(yaw: f32, pitch: f32, roll: f32) -> Quat {
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch) * Quat::from_rotation_z(roll)
}

/// Mandos para ir a un punto, como los llevaría la CPU.
pub fn fly_to(p: &Plane, to: Vec3, sharp: f32) -> Stick {
    let d = to - p.pos;
    let off = swing(p.yaw, heading(d));
    let rise = (d.y / d.xz().length().max(8.0)).atan();
    Stick { turn: (-off * sharp).clamp(-1.0, 1.0), climb: ((rise + (rise - p.pitch) * 0.6) / 0.6).clamp(-1.0, 1.0), ..default() }
}

/// Lo que piden los mandos de una persona. Con el móvil en la mano, inclinarlo hacia delante baja el
/// morro; con el dedo o las flechas, hacia arriba es subir.
pub fn held(c: &crate::motion::Control) -> Stick {
    let soft = |v: f32| v * (0.55 + 0.45 * v.abs());
    let climb = if c.source == crate::motion::Source::Sensors { -c.lean.y } else { c.lean.y };
    Stick { turn: soft(c.lean.x), climb: soft(climb), boost: c.grip, brake: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fly(p: &mut Plane, stick: Stick, sky: &Sky, secs: f32) -> usize {
        (0..(secs / STEP) as usize).filter(|_| p.step(&stick, sky, 1.0, 1.0).is_some()).count()
    }

    const SEA: Sky = Sky { height: &|_, _| -10.0, posts: &[], bridge: false, zone: MAP };

    #[test]
    fn the_stick_does_what_it_says() {
        let mut p = Plane::new(Vec3::Y * 80.0, 0.0);
        fly(&mut p, Stick { turn: 1.0, ..default() }, &SEA, 1.0);
        // Mirando a +Z, la derecha es −X.
        assert!(p.pos.x < -1.0 && p.roll > 0.5);
        let mut p = Plane::new(Vec3::Y * 80.0, 0.0);
        fly(&mut p, Stick { climb: 1.0, ..default() }, &SEA, 2.0);
        assert!(p.pos.y > 95.0);
        let run = |s: Stick| { let mut p = Plane::new(Vec3::Y * 80.0, 0.0); fly(&mut p, s, &SEA, 5.0); p.speed };
        assert!(run(Stick { boost: true, ..default() }) > run(Stick::default()) + 14.0);
        assert!(run(Stick { brake: true, ..default() }) < run(Stick::default()) - 8.0);
    }

    #[test]
    fn nobody_crashes_whatever_they_do() {
        // Un monte de paredes casi rectas en mitad del mar.
        let hill = |x: f32, z: f32| 160.0 - (Vec2::new(x, z).length() - 60.0).max(0.0) * 2.4;
        let sky = Sky { height: &hill, posts: &[(Vec2::new(0.0, -260.0), 3.0, 60.0)], bridge: false, zone: MAP };
        for (k, stick) in [Stick::default(), Stick { climb: -1.0, boost: true, ..default() }, Stick { turn: 0.3, climb: -1.0, ..default() }, Stick { turn: -1.0, climb: -0.5, boost: true, ..default() }].into_iter().enumerate() {
            let mut p = Plane::new(Vec3::new(0.0, 20.0, -500.0), 0.0);
            let mut last = p.pos;
            for _ in 0..60 * 60 {
                p.step(&stick, &sky, 1.0, 1.0);
                assert!(p.pos.is_finite() && p.pos.y > hill(p.pos.x, p.pos.z).max(0.0) + 1.0, "caso {k}: {}", p.pos);
                assert!(p.pos.distance(last) < 8.0, "caso {k}: salto de {}", p.pos.distance(last));
                last = p.pos;
            }
        }
    }

    #[test]
    fn the_map_has_soft_edges_and_a_ceiling() {
        let mut p = Plane::new(Vec3::new(700.0, 100.0, 0.0), std::f32::consts::FRAC_PI_2);
        let mut far = 0.0f32;
        for _ in 0..60 * 40 {
            p.step(&Stick { climb: 1.0, boost: true, ..default() }, &SEA, 1.0, 1.0);
            far = far.max(p.pos.x);
        }
        assert!(far < 1040.0 && p.pos.y < MAP.2 + 6.0, "{far} {}", p.pos.y);
    }

    #[test]
    fn under_or_over_the_bridge_but_never_through_it() {
        let sky = Sky { height: &|x, z| crate::island::height(x, z), posts: &[], bridge: true, zone: MAP };
        for y in [6.0, 14.0, 19.0, 21.0, 24.0, 40.0] {
            let mut p = Plane::new(Vec3::new(0.0, y, 380.0), 0.0);
            let mut under = None;
            for _ in 0..60 * 6 {
                p.step(&Stick::default(), &sky, 1.0, 1.0);
                if let Some(deck) = sky.deck(p.pos) {
                    let up = p.pos.y - deck;
                    assert!(!(-3.5..3.1).contains(&up), "atraviesa el tablero desde {y}");
                    under = under.or(Some(up < 0.0));
                }
            }
            assert_eq!(under, Some(y < 20.0), "desde {y}");
        }
    }

    #[test]
    fn the_autopilot_arrives() {
        for to in [Vec3::new(200.0, 60.0, 150.0), Vec3::new(-250.0, 120.0, -90.0), Vec3::new(30.0, 40.0, -200.0)] {
            let mut p = Plane::new(Vec3::Y * 80.0, 0.0);
            let near = (0..60 * 30).map(|_| { let s = fly_to(&p, to, 1.8); p.step(&s, &SEA, 1.0, 1.0); p.pos.distance(to) }).fold(f32::MAX, f32::min);
            assert!(near < 12.0, "{to}: {near}");
        }
    }
}
