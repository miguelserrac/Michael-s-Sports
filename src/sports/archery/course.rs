//! Los recorridos: doce puestos repartidos por las ruinas, con sus dianas, lo que estorba y el
//! viento. Todo va en los ejes del puesto: el origen son los pies de quien tira, que mira a −Z.

use bevy::prelude::*;

use super::physics::{FAST, Flight, Hit, Range, Shape, Solid};
use crate::decor::dice;

/// Flechas por puesto y puestos por recorrido.
pub const ARROWS: usize = 3;
pub const STAGES: usize = 4;
/// Altura del suelo de la sede y de la tarima de quien tira.
pub const GROUND: f32 = -0.08;
/// Radio del patio, que está a ras de y = 0.
pub const PATIO: f32 = 7.6;
const LIFT: f32 = 0.07;
/// El suelo, visto desde la tarima.
pub const FLOOR: f32 = GROUND - LIFT;
/// Desde dónde sale la flecha.
pub const HAND: Vec3 = Vec3::new(0.0, 1.55, -0.55);
/// Estanque: centro y radios, en los ejes de la sede.
pub const POND: (Vec2, Vec2) = (Vec2::new(1.5, -34.0), Vec2::new(10.0, 7.5));

/// Lo que se puede clavar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Diana de cinco anillos, con este radio.
    Board(f32),
    /// Lo mismo, de bronce: suena.
    Gong(f32),
    /// Radio y puntos.
    Balloon(f32, u32),
    /// Fruta de madera: radio y puntos.
    Fruit(f32, u32),
    /// La piña dorada: no está en el programa.
    Secret(f32),
}

/// Cómo se mueve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Path {
    Still,
    /// De lado a lado: metros a cada lado y segundos de ida y vuelta.
    Slide(f32, f32),
    /// Péndulo: largo de la cuerda, radianes a cada lado y segundos.
    Swing(f32, f32, f32),
    /// Rueda alrededor de su sitio: radio, segundos por vuelta y en qué parte de la vuelta empieza.
    Wheel(f32, f32, f32),
    /// Gira sobre su poste y enseña la espalda: segundos y en qué parte empieza.
    Flip(f32, f32),
    /// Flota y deriva: metros a cada lado y segundos.
    Float(f32, f32),
    /// Sube desde su sitio: metros por segundo, metros en total y en qué parte empieza.
    Rise(f32, f32, f32),
    /// Se asoma: metros que sube, segundos y en qué parte empieza.
    Pop(f32, f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub kind: Kind,
    pub at: Vec3,
    pub path: Path,
}

pub struct Stage {
    pub name: &'static str,
    /// Lo que hay que saber, en una línea.
    pub hint: &'static str,
    /// Pies de quien tira en la sede y grados que gira hacia la derecha.
    pub at: Vec2,
    pub turn: f32,
    /// Distancia para la que está calibrada la mira, y altura a la que mira la cámara.
    pub far: f32,
    pub high: f32,
    /// Metros que se ven a esa distancia por encima y por debajo del centro.
    pub half: f32,
    /// Viento de menos a más, en m/s.
    pub wind: (f32, f32),
    pub marks: &'static [Mark],
    pub solids: &'static [Solid],
}

const fn board(r: f32, x: f32, y: f32, z: f32, path: Path) -> Mark {
    Mark { kind: Kind::Board(r), at: Vec3::new(x, y, z), path }
}

const fn balloon(r: f32, points: u32, x: f32, z: f32, speed: f32, phase: f32) -> Mark {
    Mark { kind: Kind::Balloon(r, points), at: Vec3::new(x, 0.1, z), path: Path::Rise(speed, 8.5, phase) }
}

const fn fruit(r: f32, points: u32, x: f32, y: f32, z: f32, len: f32, seconds: f32) -> Mark {
    Mark { kind: Kind::Fruit(r, points), at: Vec3::new(x, y, z), path: Path::Swing(len, 0.16, seconds) }
}

const fn secret(x: f32, y: f32, z: f32) -> Mark {
    Mark { kind: Kind::Secret(0.3), at: Vec3::new(x, y, z), path: Path::Still }
}

const fn post(x: f32, z: f32, r: f32, h: f32) -> Solid {
    Solid::Post(Vec3::new(x, FLOOR, z), r, h)
}

const fn wall(x: f32, y: f32, z: f32, w: f32, h: f32) -> Solid {
    Solid::Block(Vec3::new(x, y, z), Vec3::new(w, h, 0.3))
}

/// Recorridos, en el orden de las opciones de la ficha.
pub static COURSES: [[Stage; STAGES]; 3] = [
    [
        Stage {
            name: "El patio", hint: "Tensa del todo y busca el centro.",
            at: Vec2::new(0.0, 0.0), turn: 0.0, far: 15.0, high: 1.9, half: 5.0, wind: (0.3, 1.2),
            marks: &[board(1.0, 0.0, 1.75, -15.0, Path::Still)],
            solids: &[],
        },
        Stage {
            name: "El estanque", hint: "La balsa va y viene: espérala.",
            at: Vec2::new(-9.0, -19.0), turn: 35.0, far: 18.0, high: 1.8, half: 5.2, wind: (0.8, 2.4),
            marks: &[board(1.0, 0.0, 1.55, -18.0, Path::Float(1.7, 9.0)), secret(4.6, 3.72, -20.0)],
            solids: &[post(4.6, -20.0, 0.45, 3.5)],
        },
        Stage {
            name: "El prado", hint: "Los globos pequeños valen más.",
            at: Vec2::new(2.0, -52.0), turn: -82.0, far: 16.0, high: 3.3, half: 5.5, wind: (0.8, 2.6),
            marks: &[
                balloon(0.42, 10, -3.6, -17.0, 0.95, 0.05), balloon(0.85, 6, -2.2, -15.0, 0.8, 0.55), balloon(0.6, 8, -0.9, -16.5, 0.9, 0.3),
                balloon(0.42, 10, 0.4, -15.5, 1.0, 0.72), balloon(0.85, 6, 1.6, -17.0, 0.8, 0.1), balloon(0.6, 8, 2.7, -15.5, 0.9, 0.85),
                balloon(0.42, 10, 3.8, -16.5, 0.95, 0.42),
            ],
            solids: &[],
        },
        Stage {
            name: "El arco del volcán", hint: "Cuélala cuando pase por el medio.",
            at: Vec2::new(0.0, -64.0), turn: 0.0, far: 19.0, high: 3.0, half: 5.7, wind: (0.5, 2.0),
            marks: &[board(1.05, 0.0, 2.7, -19.0, Path::Swing(4.4, 0.42, 4.6))],
            solids: &[post(-4.6, -20.0, 0.6, 6.6), post(4.6, -20.0, 0.6, 6.6)],
        },
    ],
    [
        Stage {
            name: "La columnata", hint: "Se esconde tras las columnas.",
            at: Vec2::new(0.0, 0.0), turn: 0.0, far: 22.0, high: 1.9, half: 5.6, wind: (0.5, 2.5),
            marks: &[board(1.05, 0.0, 1.75, -22.0, Path::Slide(4.6, 9.0))],
            solids: &[post(-4.6, -19.0, 0.42, 4.6), post(-1.55, -19.0, 0.42, 4.6), post(1.55, -19.0, 0.42, 4.6), post(4.6, -19.0, 0.42, 4.6)],
        },
        Stage {
            name: "La noria", hint: "Apunta por delante de la diana.",
            at: Vec2::new(9.0, -18.0), turn: -27.0, far: 21.0, high: 3.7, half: 6.0, wind: (1.0, 3.0),
            marks: &[
                board(0.9, 0.0, 3.7, -21.0, Path::Wheel(2.6, 13.0, 0.0)), board(0.9, 0.0, 3.7, -21.0, Path::Wheel(2.6, 13.0, 0.25)),
                board(0.9, 0.0, 3.7, -21.0, Path::Wheel(2.6, 13.0, 0.5)), board(0.9, 0.0, 3.7, -21.0, Path::Wheel(2.6, 13.0, 0.75)),
            ],
            solids: &[],
        },
        Stage {
            name: "La pérgola", hint: "Fruta de madera: la pequeña vale más.",
            at: Vec2::new(-8.0, -50.0), turn: 77.0, far: 18.0, high: 2.6, half: 5.0, wind: (1.0, 3.0),
            marks: &[
                fruit(0.30, 10, -2.9, 2.9, -18.0, 1.1, 2.7), fruit(0.58, 6, -1.75, 2.35, -18.0, 1.65, 3.3), fruit(0.44, 8, -0.6, 3.0, -18.0, 1.0, 2.9),
                fruit(0.30, 10, 0.45, 2.2, -18.0, 1.8, 3.1), fruit(0.58, 6, 1.65, 2.8, -18.0, 1.2, 3.4), fruit(0.30, 10, 2.8, 2.5, -18.0, 1.5, 2.6),
                secret(-5.1, 3.72, -20.5),
            ],
            solids: &[post(-3.9, -18.0, 0.2, 4.3), post(3.9, -18.0, 0.2, 4.3), post(-5.1, -20.5, 0.45, 3.5)],
        },
        Stage {
            name: "El templo", hint: "Dispara cuando te miren.",
            at: Vec2::new(0.0, -59.0), turn: 0.0, far: 24.0, high: 2.6, half: 5.8, wind: (1.0, 3.2),
            marks: &[
                board(0.95, -2.9, 1.9, -23.0, Path::Flip(5.2, 0.0)), board(0.95, 0.0, 3.3, -24.0, Path::Flip(5.2, 0.33)),
                board(0.95, 2.9, 1.9, -23.0, Path::Flip(5.2, 0.66)),
            ],
            solids: &[post(-4.6, -25.0, 0.6, 6.6), post(4.6, -25.0, 0.6, 6.6)],
        },
    ],
    [
        Stage {
            name: "La otra orilla", hint: "Está lejos y sopla fuerte: compensa.",
            at: Vec2::new(0.0, 0.0), turn: 0.0, far: 45.0, high: 2.4, half: 7.5, wind: (3.0, 6.0),
            marks: &[board(1.5, 0.0, 2.3, -45.0, Path::Still), secret(6.6, 3.72, -44.0)],
            solids: &[post(6.6, -44.0, 0.45, 3.5)],
        },
        Stage {
            name: "La muralla", hint: "Se asoman un momento.",
            at: Vec2::new(-5.0, -42.0), turn: 4.0, far: 34.0, high: 2.6, half: 6.6, wind: (2.5, 5.5),
            marks: &[
                board(1.15, -3.6, 3.3, -34.0, Path::Pop(2.6, 6.6, 0.0)), board(1.15, 0.0, 3.3, -34.0, Path::Pop(2.6, 6.6, 0.33)),
                board(1.15, 3.6, 3.3, -34.0, Path::Pop(2.6, 6.6, 0.66)),
            ],
            solids: &[wall(0.0, 0.95, -33.2, 6.0, 1.05)],
        },
        Stage {
            name: "La rendija", hint: "Cabe justa entre las columnas.",
            at: Vec2::new(12.0, -20.0), turn: -34.0, far: 36.0, high: 2.2, half: 6.6, wind: (2.5, 5.0),
            marks: &[board(1.3, 0.0, 2.1, -36.0, Path::Slide(1.3, 7.0))],
            solids: &[post(-1.75, -29.0, 0.5, 5.4), post(1.75, -29.0, 0.5, 5.4)],
        },
        Stage {
            name: "El gong", hint: "La última: haz que suene.",
            at: Vec2::new(0.0, -43.0), turn: 0.0, far: 40.0, high: 3.0, half: 7.2, wind: (3.0, 6.5),
            marks: &[Mark { kind: Kind::Gong(1.45), at: Vec3::new(0.0, 2.7, -40.0), path: Path::Swing(4.4, 0.36, 5.2) }],
            solids: &[post(-4.6, -41.0, 0.6, 6.6), post(4.6, -41.0, 0.6, 6.6)],
        },
    ],
];

/// Curva suave de 0 a 1.
pub fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Kind {
    pub fn shape(self) -> Shape {
        match self {
            Kind::Board(r) | Kind::Gong(r) => Shape::Board(r),
            Kind::Balloon(r, _) | Kind::Fruit(r, _) | Kind::Secret(r) => Shape::Ball(r),
        }
    }

    pub fn radius(self) -> f32 {
        match self {
            Kind::Board(r) | Kind::Gong(r) | Kind::Balloon(r, _) | Kind::Fruit(r, _) | Kind::Secret(r) => r,
        }
    }

    /// Puntos de una flecha que da en este punto de la diana.
    pub fn points(self, local: Vec3) -> u32 {
        match self {
            Kind::Board(r) | Kind::Gong(r) => super::physics::ring(local.xy().length(), r),
            Kind::Balloon(_, p) | Kind::Fruit(_, p) => p,
            Kind::Secret(_) => 5,
        }
    }

    /// ¿Revienta o cae al darle?
    pub fn breaks(self) -> bool {
        !matches!(self, Kind::Board(_) | Kind::Gong(_))
    }
}

impl Mark {
    /// Dónde está en el instante `t`, con su +Z hacia quien tira.
    pub fn pose(&self, t: f32) -> Transform {
        let turn = |period: f32| (t / period).fract() * std::f32::consts::TAU;
        let mut p = Transform::from_translation(self.at);
        match self.path {
            Path::Still => {}
            Path::Slide(amp, period) => p.translation.x += amp * turn(period).sin(),
            Path::Swing(len, amp, period) => {
                // Cada una empieza en un sitio distinto, para que no vayan a la vez.
                let r = Quat::from_rotation_z(amp * (turn(period) + self.at.x * 1.7).sin());
                p.translation = self.at + Vec3::Y * len - r * (Vec3::Y * len);
                p.rotation = r;
            }
            Path::Wheel(r, period, phase) => {
                let q = Quat::from_rotation_z(-(turn(period) + phase * std::f32::consts::TAU));
                p.translation += q * (Vec3::Y * r);
                p.rotation = q;
            }
            Path::Flip(period, phase) => {
                // De cara algo más de la mitad del tiempo; los giros son rápidos.
                let u = (t / period + phase).fract();
                let half = ease((u - 0.56) / 0.09) + ease((u - 0.91) / 0.09);
                p.rotation = Quat::from_rotation_y(half * std::f32::consts::PI);
            }
            Path::Float(amp, period) => {
                let a = turn(period);
                p.translation += Vec3::new(amp * a.sin(), 0.05 * (t * 1.7).sin(), 0.0);
                p.rotation = Quat::from_rotation_z(0.035 * (t * 1.3).sin());
            }
            Path::Rise(speed, span, phase) => {
                let up = (t * speed / span + phase).fract() * span;
                p.translation += Vec3::new(0.22 * (t * 0.9 + self.at.x).sin(), up, 0.0);
                p.rotation = Quat::from_rotation_z(0.07 * (t * 1.4 + self.at.x).sin());
            }
            Path::Pop(up, period, phase) => {
                let u = (t / period + phase).fract();
                p.translation.y -= up * (1.0 - ease(u / 0.08) + ease((u - 0.44) / 0.08));
            }
        }
        p
    }

    /// Vuelta por la que va: un globo reventado vuelve en la siguiente.
    pub fn lap(&self, t: f32) -> i32 {
        match self.path {
            Path::Rise(speed, span, phase) => (t * speed / span + phase).floor() as i32,
            _ => 0,
        }
    }

    /// ¿Se le puede dar ahora? Ni de espaldas, ni escondida, ni saliendo del suelo.
    pub fn open(&self, t: f32) -> bool {
        let p = self.pose(t);
        match self.path {
            Path::Flip(..) => (p.rotation * Vec3::Z).z > 0.9,
            Path::Pop(up, ..) => self.at.y - p.translation.y < up * 0.05,
            Path::Rise(_, span, _) => (0.8..span - 1.4).contains(&(p.translation.y - self.at.y)),
            _ => true,
        }
    }
}

/// Ancho de la pantalla respecto a su alto.
const WIDE: f32 = 16.0 / 9.0;

/// Desde dónde se mira: ojo, centro y tangente de medio ángulo, en los ejes del puesto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub eye: Vec3,
    pub look: Vec3,
    pub tan: f32,
}

impl View {
    fn axes(&self) -> (Vec3, Vec3, Vec3) {
        let f = (self.look - self.eye).normalize();
        let r = f.cross(Vec3::Y).normalize();
        (f, r, r.cross(f))
    }

    /// Dónde sale un punto en la pantalla, de −1 a 1.
    pub fn aim(&self, p: Vec3) -> Vec2 {
        let ((f, r, u), d) = (self.axes(), p - self.eye);
        Vec2::new(d.dot(r) / WIDE, d.dot(u)) / d.dot(f).max(0.1) / self.tan
    }

    /// Lo mismo con el aumento `zoom`, sin que `p` se mueva de su sitio en la pantalla.
    pub fn closer(&self, p: Vec3, zoom: f32) -> Self {
        let mut v = Self { tan: self.tan / zoom, ..*self };
        for _ in 0..4 {
            let ((_, r, u), off) = (v.axes(), v.aim(p) - self.aim(p));
            v.look += (r * off.x * WIDE + u * off.y) * v.tan * v.look.distance(v.eye);
        }
        v
    }

    pub fn fov(&self) -> f32 {
        2.0 * self.tan.atan()
    }
}

impl Stage {
    /// Por encima del hombro derecho de quien tira, que siempre ocupa lo mismo en pantalla.
    pub fn view(&self) -> View {
        let tan = (self.half - 1.35) / self.far;
        View { eye: Vec3::new(1.5, 1.98, 1.35 / tan), look: Vec3::new(0.0, self.high, -self.far), tan }
    }

    /// Punto al que apunta la mira cuando está en `aim`, de −1 a 1 en cada eje.
    pub fn point(&self, aim: Vec2) -> Vec3 {
        let v = self.view();
        let (f, r, u) = v.axes();
        let d = f + (r * aim.x * WIDE + u * aim.y) * v.tan;
        v.eye + d * ((-self.far - v.eye.z) / d.z)
    }

    /// Sitio en el suelo, a `z` metros, que se ve en la parte `side` del ancho de la pantalla.
    pub fn beside(&self, side: f32, z: f32) -> Vec3 {
        let (eye, p) = (self.view().eye, self.point(Vec2::X * side));
        eye.lerp(p, (eye.z + z) / (eye.z - p.z)).with_y(FLOOR)
    }

    /// Radio de una diana normal a esta distancia: con él se mide la puntería de la CPU.
    pub fn reach(&self) -> f32 {
        0.6 + 0.02 * self.far
    }

    /// Del puesto a la sede.
    pub fn frame(&self) -> Transform {
        Transform::from_xyz(self.at.x, LIFT, self.at.y).with_rotation(Quat::from_rotation_y(-self.turn.to_radians()))
    }

    /// Mejor puntuación que se puede sacar con una flecha.
    #[cfg(test)]
    pub fn best(&self) -> u32 {
        self.marks.iter().map(|m| m.kind.points(Vec3::ZERO)).max().unwrap_or(0)
    }

    /// Viento de la flecha `k`, en los ejes del puesto: el mismo para todos. Casi siempre de lado.
    pub fn wind(&self, seed: usize, k: usize) -> Vec3 {
        let d = |n: usize| dice(seed % 1000 + k * 37 + n * 101 + self.name.len() * 7);
        let side = if d(1) < 0.5 { -1.0 } else { 1.0 };
        let v = self.wind.0 + (self.wind.1 - self.wind.0) * d(2);
        let a = (d(3) - 0.5) * 1.1;
        Vec3::new(side * v * a.cos(), 0.0, v * a.sin())
    }
}

/// Dónde acaba una flecha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    /// Segundos de vuelo, punto del puesto y con qué da.
    pub t: f32,
    pub at: Vec3,
    pub hit: Hit,
    pub points: u32,
}

impl Stage {
    /// Vuelo entero de una flecha que sale en el instante `clock`. `gone(k, t)`: la diana `k` ya
    /// no está en ese instante.
    pub fn land(&self, f: &Flight, clock: f32, gone: &dyn Fn(usize, f32) -> bool) -> Landing {
        let shapes: Vec<Shape> = self.marks.iter().map(|m| m.kind.shape()).collect();
        let pose = |k: usize, t: f32| (!gone(k, clock + t)).then(|| self.marks[k].pose(clock + t));
        let r = Range { shapes: &shapes, pose: &pose, solids: self.solids, ground: &|_| FLOOR };
        let (t, at, hit) = r.sweep(f, 0.0, 4.0).unwrap_or((4.0, f.at(4.0), Hit::Ground));
        let points = if let Hit::Mark(k, p) = hit { self.marks[k].kind.points(p) } else { 0 };
        Landing { t, at, hit, points }
    }

    /// Flecha perfecta al centro de la diana `k` soltando en el instante `clock`.
    pub fn perfect(&self, k: usize, clock: f32, wind: Vec3) -> (Flight, f32) {
        let mut out = Flight::through(HAND, self.marks[k].pose(clock + self.far / FAST).translation, wind, FAST);
        for _ in 0..5 {
            out = Flight::through(HAND, self.marks[k].pose(clock + out.1).translation, wind, FAST);
        }
        out
    }

    /// Velocidad a tope de la flecha que, sin viento, pasaría por el punto `p` que marca la mira.
    pub fn sight(&self, p: Vec3) -> Vec3 {
        Flight::through(HAND, p, Vec3::ZERO, FAST).0.v
    }

    /// Al revés: qué punto marca la mira para que la flecha salga con la velocidad `v`.
    pub fn sighted(&self, v: Vec3) -> Vec3 {
        let f = Flight { from: HAND, v, wind: Vec3::ZERO };
        let (mut a, mut b) = (0.0f32, 4.0f32);
        for _ in 0..24 {
            let m = (a + b) / 2.0;
            if f.at(m).z > -self.far { a = m } else { b = m }
        }
        f.at(a)
    }
}

/// ¿Es agua este punto de la sede?
pub fn wet(p: Vec3) -> bool {
    ((p.xz() - POND.0) / POND.1).length_squared() < 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stages() -> impl Iterator<Item = &'static Stage> {
        COURSES.iter().flatten()
    }

    #[test]
    fn every_course_can_be_perfect() {
        for (k, c) in COURSES.iter().enumerate() {
            assert!(c.iter().all(|s| s.best() == 10), "recorrido {k}");
            assert_eq!(c.iter().flat_map(|s| s.marks).filter(|m| matches!(m.kind, Kind::Secret(_))).count(), 1, "una piña en el recorrido {k}");
            // Cada vez más lejos.
            assert!(k == 0 || c.iter().map(|s| s.far).sum::<f32>() > COURSES[k - 1].iter().map(|s| s.far).sum::<f32>() + 8.0);
        }
        // Lo que se rompe llega para tres dieces en el mismo turno.
        for s in stages().filter(|s| s.marks[0].kind.breaks()) {
            assert!(s.marks.iter().filter(|m| m.kind.points(Vec3::ZERO) == 10).count() >= ARROWS, "{}", s.name);
        }
    }

    /// Desde cada puesto se le puede dar a todo, con su viento, sin que estorbe nada, y no hay que
    /// esperar más de unos segundos.
    #[test]
    fn every_target_can_be_hit_soon() {
        for s in stages() {
            for (k, m) in s.marks.iter().enumerate() {
                let mut last = 0.0f32;
                for seed in 0..3 {
                    for step in 0..120 {
                        let t = step as f32 * 0.2;
                        let (f, fly) = s.perfect(k, t, s.wind(seed, 1));
                        let l = s.land(&f, t, &|_, _| false);
                        if m.open(t + fly) && matches!(l.hit, Hit::Mark(i, _) if i == k) && l.points == m.kind.points(Vec3::ZERO) {
                            last = t;
                        }
                        assert!(t - last < 9.5, "{}: la diana {k} tarda en ponerse a tiro ({t})", s.name);
                    }
                }
            }
        }
    }

    /// Todo se ve en pantalla cuando está a tiro, lejos de los bordes.
    #[test]
    fn targets_are_on_screen() {
        for s in stages() {
            for m in s.marks {
                for t in (0..200).map(|k| k as f32 * 0.1).filter(|t| m.open(*t)) {
                    let p = s.view().aim(m.pose(t).translation);
                    assert!(p.x.abs() < 0.72 && (-0.7..0.8).contains(&p.y), "{}: {p}", s.name);
                }
            }
        }
    }

    #[test]
    fn the_sight_goes_both_ways() {
        for s in stages() {
            for a in [Vec2::ZERO, Vec2::new(0.6, -0.4), Vec2::new(-1.0, 1.0)] {
                let p = s.point(a);
                assert!((p.z + s.far).abs() < 1e-3 && s.view().aim(p).distance(a) < 1e-3);
                // Al acercarse, la mira no se mueve de su sitio.
                assert!(s.view().closer(p, 1.25).aim(p).distance(a) < 0.02, "{}", s.name);
            }
            let p = Vec3::new(1.2, 2.4, -s.far);
            assert!(s.sighted(s.sight(p)).distance(p) < 0.03, "{}", s.name);
        }
    }

    #[test]
    fn poses_never_jump() {
        for (s, m) in stages().flat_map(|s| s.marks.iter().map(move |m| (s, m))) {
            for k in 0..2000 {
                let (a, b) = (m.pose(k as f32 * 0.02), m.pose((k + 1) as f32 * 0.02));
                let same = m.lap(k as f32 * 0.02) == m.lap((k + 1) as f32 * 0.02);
                assert!(!same || a.translation.distance(b.translation) < 0.25, "{} salta", s.name);
            }
        }
    }

    #[test]
    fn wind_is_the_same_for_everyone_and_stays_in_range() {
        for s in stages() {
            for (seed, k) in (0..200).flat_map(|a| (0..ARROWS).map(move |b| (a, b))) {
                let w = s.wind(seed, k);
                assert_eq!(w, s.wind(seed, k));
                assert!((s.wind.0 - 0.01..=s.wind.1 + 0.01).contains(&w.length()) && w.x.abs() >= w.z.abs());
            }
        }
    }

    #[test]
    fn the_pond_is_where_the_raft_floats() {
        let s = &COURSES[0][1];
        for t in 0..20 {
            assert!(wet(s.frame().transform_point(s.marks[0].pose(t as f32 * 0.5).translation)));
        }
        assert!(stages().all(|s| !wet(s.frame().translation)), "nadie tira con los pies en el agua");
    }
}
