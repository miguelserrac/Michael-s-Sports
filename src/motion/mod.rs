//! Movimiento: de lo que manda cada móvil (sensores o pantalla táctil), el ratón o las teclas a
//! dos cosas que los deportes entienden igual vengan de donde vengan:
//!
//! - `Move`: algo que pasa en un instante (coger, soltar, golpear, dar una palada…).
//! - `Controls`: cómo está ahora mismo el mando de cada uno (inclinación, puntería, hoja…).
//!
//! Los gestos se detectan aquí, en el PC, con funciones puras (`detect.rs`): el móvil solo
//! manda datos. `touch.rs` hace lo mismo con los gestos dibujados en la pantalla.
//!
//! **Ejes.** Una muestra ya normalizada (`Sample`) usa los ejes de la escena: +X a la derecha,
//! +Y arriba y −Z hacia la tele. `Control::blade` es la orientación del móvil respecto a cómo
//! estaba al centrarlo: la identidad es el móvil tumbado, con la pantalla hacia arriba y su
//! borde superior apuntando a la tele.
//!
//! El navegador da la orientación en ángulos `alpha`, `beta` y `gamma` y lo demás en los ejes del
//! móvil del W3C (x a la derecha de la pantalla, y hacia arriba, z hacia fuera). La web lo manda
//! ya como cuaternión, rad/s y m/s², con los signos del iPhone y de Android igualados, y aquí
//! `Sample::from_phone` lo pasa a los ejes de la escena: (x, z, −y).

pub mod detect;
pub mod lag;
pub mod touch;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::network::{Link, Os};
use crate::state::MAX_PLAYERS;

/// Familia de gestos de una actividad: decide qué se busca en los sensores, qué se dibuja en la
/// pantalla del móvil y qué hacen las teclas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Gesture {
    /// Mantener, balancear atrás y adelante y soltar; la muñeca da el efecto. → `Throw`
    #[default]
    Bowl,
    /// Golpe de raqueta de tenis. → `Swing`
    Racket,
    /// Golpe corto de tenis de mesa. → `Swing`
    Paddle,
    /// Apuntar y mantener para tensar; soltar dispara. → `Controls::{aim, draw}`, `Throw`
    Bow,
    /// La hoja copia la orientación; el botón bloquea. → `Controls::{blade, grip}`, `Swing`
    Blade,
    /// Palo de golf: atrás y adelante. → `Controls::draw`, `Swing`
    Golf,
    /// Mantener, gesto plano y soltar. → `Throw`
    Disc,
    /// Coger con el botón, tirar hacia arriba y soltar. → `Grab`, `Throw`. Sin nada en la mano, un
    /// tirón hacia arriba (saltar) o hacia abajo (robar, botar) es un `Swing` con ese `lift`.
    Hoop,
    /// Bate. → `Swing`
    Bat,
    /// Lanzamiento de béisbol: gesto y tipo de bola con las teclas. → `Key`, `Throw`
    Pitch,
    /// Puñetazos; inclinar esquiva. → `Swing`, `Controls::lean`
    Punch,
    /// Paladas alternas. → `Stroke`
    Canoe,
    /// Tabla: inclinar para cruzar y tirón hacia arriba para saltar. → `Controls::lean`, `Hop`
    Board,
    /// Manillar con gas. → `Controls::{wheel, grip}`
    Handlebar,
    /// Balancear al ritmo para pedalear e inclinar para girar. → `Stroke`, `Controls::wheel`
    Pedal,
    /// El móvil es el cuerpo de quien cae. → `Controls::lean`, `Key`
    FlyBody,
    /// El móvil es el avión. → `Controls::lean`, `Controls::grip`, `Key`
    FlyPlane,
}

impl Gesture {
    #[cfg(test)]
    pub const ALL: [Gesture; 17] = [
        Gesture::Bowl, Gesture::Racket, Gesture::Paddle, Gesture::Bow, Gesture::Blade, Gesture::Golf,
        Gesture::Disc, Gesture::Hoop, Gesture::Bat, Gesture::Pitch, Gesture::Punch, Gesture::Canoe,
        Gesture::Board, Gesture::Handlebar, Gesture::Pedal, Gesture::FlyBody, Gesture::FlyPlane,
    ];

    /// Se lanza al soltar el botón.
    pub fn releases(self) -> bool {
        matches!(self, Gesture::Bowl | Gesture::Bow | Gesture::Disc | Gesture::Hoop | Gesture::Pitch)
    }

    /// Se da un golpe, sin soltar nada.
    pub fn strikes(self) -> bool {
        matches!(self, Gesture::Racket | Gesture::Paddle | Gesture::Golf | Gesture::Bat | Gesture::Punch | Gesture::Blade)
    }

    /// Todo está en el momento: con una tecla, el golpe sale al pulsarla y no al soltarla.
    pub fn snaps(self) -> bool {
        matches!(self, Gesture::Racket | Gesture::Paddle | Gesture::Bat)
    }

    /// Un lado y luego el otro.
    pub fn alternates(self) -> bool {
        matches!(self, Gesture::Canoe | Gesture::Pedal)
    }

    /// Hay que mover el brazo con fuerza: antes se avisa de la correa o la funda.
    pub fn needs_strap(self) -> bool {
        self.releases() && self != Gesture::Bow || self.strikes()
    }
}

/// Muestra de los sensores, ya en los ejes de la escena.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Segundos en el reloj del móvil.
    pub t: f32,
    /// Del móvil a la escena.
    pub q: Quat,
    /// Velocidad angular en los ejes del móvil, en rad/s.
    pub spin: Vec3,
    /// Aceleración sin gravedad en los ejes del móvil, en m/s².
    pub accel: Vec3,
}

impl Sample {
    /// `[t, qx, qy, qz, qw, wx, wy, wz, ax, ay, az]` en los ejes del W3C: lo que en el móvil es
    /// «arriba de la pantalla» (y) es aquí −Z, y lo que sale de la pantalla (z), +Y. `clock` pasa
    /// la hora del móvil a la de las muestras. Descarta lo que no tenga sentido.
    pub fn from_phone(m: &[f64; 11], clock: impl FnOnce(f64) -> f32) -> Option<Self> {
        if !(m[0].abs() < 1e10 && m[1..].iter().all(|v| v.abs() < 1e6)) {
            return None;
        }
        let v = m.map(|v| v as f32);
        let turn = |x: f32, y: f32, z: f32| Vec3::new(x, z, -y);
        let axis = turn(v[1], v[2], v[3]);
        let q = Quat::from_xyzw(axis.x, axis.y, axis.z, v[4]);
        (q.length_squared() > 0.25).then(|| Self {
            t: clock(m[0]),
            q: q.normalize(),
            spin: turn(v[5], v[6], v[7]).clamp_length_max(60.0),
            accel: turn(v[8], v[9], v[10]).clamp_length_max(200.0),
        })
    }

    /// Lo contrario, para las trazas calculadas.
    #[cfg(test)]
    pub fn to_phone(self) -> [f64; 11] {
        let Self { t, q, spin: w, accel: a } = self;
        [t, q.x, -q.z, q.y, q.w, w.x, -w.z, w.y, a.x, -a.z, a.y].map(|v| v as f64)
    }
}

/// Lado de una palada, una pedalada o un puño.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn sign(self) -> f32 {
        if self == Side::Left { -1.0 } else { 1.0 }
    }

    pub fn other(self) -> Self {
        if self == Side::Left { Side::Right } else { Side::Left }
    }
}

/// Un golpe o un lanzamiento, sin unidades: lo mismo sale de un gesto que de un dedo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    /// Fuerza: 0 nada, 1 un gesto pleno; puede pasarse hasta 1,3.
    pub power: f32,
    /// Hacia dónde va, de −1 (izquierda) a 1 (derecha). En el tenis, adónde manda la bola.
    pub side: f32,
    /// De −1 (abajo) a 1 (arriba). En un lanzamiento, altura respecto a uno normal: 0 en los bolos.
    pub lift: f32,
    /// Giro de la muñeca, de −1 (a la izquierda) a 1 (a la derecha). En el disco, su inclinación.
    pub spin: f32,
    /// Segundos que hace que ocurrió, contando lo que tardó en llegar: para juzgar el momento sin
    /// culpar a la Wi-Fi.
    pub ago: f32,
}

impl Swing {
    pub const SOFT: Swing = Swing { power: 0.0, side: 0.0, lift: 0.0, spin: 0.0, ago: 0.0 };

    pub fn new(power: f32) -> Self {
        Self { power, ..Self::SOFT }
    }

    pub fn side(mut self, side: f32) -> Self {
        self.side = side;
        self
    }

    pub fn lift(mut self, lift: f32) -> Self {
        self.lift = lift;
        self
    }

    #[cfg(test)]
    pub fn spin(mut self, spin: f32) -> Self {
        self.spin = spin;
        self
    }
}

/// Lo que pasa en un instante.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// Ha pulsado el botón de agarrar.
    Grab,
    /// Lo ha soltado sin gesto: el lanzamiento se anula y puede repetir.
    Drop,
    /// Lo ha soltado en pleno gesto.
    Throw(Swing),
    /// Golpe de raqueta, palo, bate, puño u hoja.
    Swing(Swing),
    /// Palada o pedalada por un lado, con su fuerza de 0 a 1.
    Stroke(Side, f32),
    /// Tirón hacia arriba, con su fuerza de 0 a 1.
    Hop(f32),
    /// Una de las teclas del mando (`Pad::keys`).
    Key(u8),
}

/// `Act` de un jugador.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub seat: usize,
    pub act: Act,
}

/// De dónde sale lo que hace un jugador.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Source {
    #[default]
    Keys,
    Touch,
    Sensors,
}

/// Cómo está el mando de un jugador ahora mismo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Control {
    pub source: Source,
    /// Punto que señala, de −1 a 1 en cada eje; arriba es positivo.
    pub aim: Vec2,
    /// Inclinación del cuerpo: a la derecha y hacia delante son positivas.
    pub lean: Vec2,
    /// Manillar o volante: a la derecha es positivo.
    pub wheel: f32,
    /// Orientación del móvil desde que se centró (ver los ejes arriba).
    pub blade: Quat,
    /// Tiene pulsado el botón grande.
    pub grip: bool,
    /// Segundos que lleva pulsado.
    pub held: f32,
    /// Cuánto ha tensado o echado atrás el brazo, de 0 a 1.
    pub draw: f32,
}

impl Default for Control {
    fn default() -> Self {
        Self { source: Source::Keys, aim: Vec2::ZERO, lean: Vec2::ZERO, wheel: 0.0, blade: Quat::IDENTITY, grip: false, held: 0.0, draw: 0.0 }
    }
}

/// El mando de cada asiento.
#[derive(Resource, Default)]
pub struct Controls(pub [Control; MAX_PLAYERS]);

/// Qué gesto se le pide ahora a cada asiento. Lo escribe el marco de la partida a partir del
/// mando que tiene en pantalla; sin gesto, nadie detecta nada.
#[derive(Resource, Default)]
pub struct Listening(pub [Option<Gesture>; MAX_PLAYERS]);

/// Cómo está puesto un móvil.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pose {
    #[default]
    Flat,
    FaceDown,
    Upright,
    UpsideDown,
    Sideways,
}

impl Pose {
    pub fn of(blade: Quat) -> Self {
        let (face, nose, side) = (blade * Vec3::Y, blade * Vec3::NEG_Z, blade * Vec3::X);
        if face.y.abs() > nose.y.abs().max(side.y.abs()) {
            if face.y > 0.0 { Pose::Flat } else { Pose::FaceDown }
        } else if side.y.abs() > nose.y.abs() {
            Pose::Sideways
        } else if nose.y > 0.0 {
            Pose::Upright
        } else {
            Pose::UpsideDown
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Pose::Flat => "boca arriba",
            Pose::FaceDown => "boca abajo",
            Pose::Upright => "de pie",
            Pose::UpsideDown => "del revés",
            Pose::Sideways => "apaisado",
        }
    }
}

/// Todo lo que se sabe de la señal de un móvil, para la «Prueba de mando».
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Signal {
    /// Muestras por segundo que toma el móvil, según su reloj.
    pub rate: f32,
    /// Muestras por segundo que llegan al PC, contadas en el último segundo.
    pub arrivals: f32,
    /// Segundos que tardan en llegar los datos, aproximadamente.
    pub delay: f32,
    /// Segundos de ida y vuelta del último latido. También lo hay sin sensores.
    pub rtt: Option<f32>,
    /// Segundos desde la última muestra; `None` si nunca ha llegado ninguna.
    pub quiet: Option<f32>,
    /// Última velocidad angular y aceleración, para dibujarlas.
    pub spin: Vec3,
    pub accel: Vec3,
    /// El jugador ha centrado el mando.
    pub centered: bool,
    pub pose: Pose,
    /// Cómo se ha conectado y con qué sistema.
    pub link: Link,
    pub os: Os,
}

/// Estado del detector y de la señal de cada asiento.
#[derive(Resource, Default)]
pub struct Trackers(pub [detect::Tracker; MAX_PLAYERS]);

impl Trackers {
    /// ¿Están llegando datos de sensores?
    pub fn live(&self, i: usize) -> bool {
        self.0[i].signal.quiet.is_some_and(|q| q < 1.0)
    }
}

pub fn plugin(app: &mut App) {
    app.add_message::<Move>()
        .init_resource::<Controls>()
        .init_resource::<Listening>()
        .init_resource::<Trackers>()
        .init_resource::<lag::Lag>()
        .add_systems(First, hold_clock);
}

/// Cuenta cuánto lleva cada uno con el botón pulsado y cuánto hace que calla su móvil.
fn hold_clock(time: Res<Time<Real>>, mut controls: ResMut<Controls>, mut trackers: ResMut<Trackers>) {
    let dt = time.delta_secs();
    for c in &mut controls.0 {
        c.held = if c.grip { c.held + dt } else { 0.0 };
    }
    for t in &mut trackers.0 {
        t.tick(dt);
    }
}
