//! Lo que hace un avatar. Es lo único que necesitan los deportes: ponen órdenes en `AvatarAnim` y
//! aquí se convierten en movimiento, siempre continuo. Ninguna orden da saltos: se puede cambiar
//! de idea en cualquier fotograma y el cuerpo sigue con la velocidad que llevaba.
//!
//! Un avatar mide 1,8 (por su escala), con los pies en `y = 0` y mirando hacia **`+Z`**; su
//! izquierda es `+X`. Los tenistas, boxeadores, arqueros… miran al rival o a la diana. En golf y
//! bateo mira **a la bola o al plato**, con el hoyo o el lanzador **a su izquierda** (`+X`); en la
//! tabla, la lancha queda también a su izquierda. En los vehículos se coloca al avatar en el mismo
//! sitio que el vehículo de `gear`, que mira también hacia `+Z`.
//!
//! ```ignore
//! // Postura de base, que se repite sola. Repetir la misma no hace nada: se puede llamar siempre.
//! a.play(Anim::TennisReady);
//!
//! // Mover el avatar es mover su `Transform`: las zancadas salen solas, en cualquier dirección y a
//! // cualquier velocidad, sin patinar, y compatibles con lo que hagan los brazos.
//! t.translation += velocity * dt;
//!
//! // Un golpe que llega a la bola dentro de 0,4 s, justo donde va a estar.
//! a.strike(Action::Forehand, 0.4).meet(ball_then);
//! if a.struck() { /* este es el fotograma del impacto */ }
//!
//! // Un gesto sin prisas, a su ritmo. Devuelve los segundos que faltan para el momento clave.
//! let secs = a.act(Action::HighFive);
//!
//! // El palo sigue al mando: 0 en reposo, 1 arriba del todo. Al golpear, sale desde donde esté.
//! a.wind(Action::GolfSwing, control.draw);
//! a.strike(Action::GolfSwing, 0.2);
//! // Igual con el brazo de los bolos (`Bowl`), el arco (`Loose`), el disco (`DiscThrow`)…
//! // Y para soltarlo sin golpear: `a.relax()`. Para llevar el movimiento entero a mano: `scrub`.
//!
//! // Mirar, agarrar y pisar: un punto del mundo, del propio avatar o de otra entidad.
//! a.look = Some(Target::On(ball, Vec3::ZERO));
//! a.reach(Limb::LeftHand, Target::On(rail, Vec3::Y));
//! a.release(Limb::LeftHand);
//!
//! // La espada copia la orientación del móvil (`Control::blade`) y el cuerpo la acompaña.
//! a.play(Anim::SwordGuard);
//! a.blade = Some(control.blade);
//! a.strike(Action::Cut(2), 0.12);            // 0 arriba, 2 a su derecha, 4 abajo, 6 a su izquierda
//!
//! // Inclinarse (tabla, moto, bici, caída libre, esquivas de boxeo) y apuntar (arco).
//! a.lean = control.lean;
//! a.aim = Vec2::new(0.0, pitch);
//!
//! // Alegrías y chascos distintos para cada uno.
//! a.play(joy(seat));
//! a.play(woe(seat));
//! ```
//!
//! Botar: `Anim::Dribble` y `a.ball()` dice dónde está el balón. Golf: `golf_ball(putt)` dice dónde
//! poner la bola respecto al avatar. Las piezas se ponen en la mano con `gear::hold`.
//!
//! `Knockdown`, `Topple` y `Wipeout` acaban en el suelo o en el agua (`Down`, `Float`) y ahí se
//! quedan; para levantarse, `act(Action::GetUp)`, que vuelve a la postura de antes.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;

use super::AvatarSpec;
use super::build::HIP;
use super::face::{Blink, Expr};
use super::gait::Gait;
use super::moves::perform;
use super::pose::*;
use super::rig::*;
use super::stances::{Ctx, bounce, stance};
use crate::motion::Side;

/// Postura de base, que se mantiene hasta que se pide otra.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Anim {
    /// Esperando con naturalidad: respira, cambia el peso y mira alrededor.
    #[default]
    Idle,
    /// Lo mismo, con las manos en las caderas o los brazos cruzados.
    Hips,
    ArmsCrossed,
    Wave,
    Clap,
    /// Mano de visera, para seguir algo que se aleja.
    Watch,
    /// En el aire, brazos arriba.
    Jump,

    /// Alegrías: ver `joy`.
    Cheer,
    Party,
    FistPump,
    Twirl,
    Flex,
    /// Chascos: ver `woe`.
    Sad,
    FacePalm,
    Kneel,
    Shrug,
    Stomp,

    /// Con la bola de bolos entre las manos (la lleva la derecha).
    BowlReady,
    DiscReady,
    /// De perfil a la diana, con el arco bajo. Para tensar, `wind(Action::Loose, …)`.
    BowReady,
    GolfReady,
    PuttReady,
    /// Final del swing, siguiendo la bola con la mirada.
    GolfWatch,
    TennisReady,
    ServeReady,
    PaddleReady,
    SwordGuard,
    /// La hoja cruzada contra un corte que llega desde esa dirección (como `Action::Cut`).
    SwordBlock(u8),
    /// El balón entre las manos.
    HoldBall,
    Dribble,
    Defend,
    BatReady,
    PitchReady,
    /// Agachado, a la espera de la bola.
    FieldReady,
    /// Guardia de boxeo. `lean` esquiva.
    BoxGuard,
    BoxCover,
    /// Tumbado en la lona.
    Down,

    /// Sentado en la piragua, con la pala. Las paladas: `Action::Paddle`.
    Canoe,
    /// De lado en la tabla, tirando del asidero.
    Board,
    WaterScooter,
    /// Pedaleando sentado o de pie. `crank` lleva los pies con las bielas.
    Bike,
    BikeStand,
    Freefall,
    /// Colgado del paracaídas, con un mando en cada mano.
    Canopy,
    Pilot,
    /// En el agua, hasta el pecho.
    Float,
}

pub const JOYS: [Anim; 5] = [Anim::Cheer, Anim::FistPump, Anim::Twirl, Anim::Flex, Anim::Party];
pub const WOES: [Anim; 5] = [Anim::Sad, Anim::FacePalm, Anim::Shrug, Anim::Kneel, Anim::Stomp];

/// Una celebración; `k` puede ser el asiento, el turno… cualquier número.
pub fn joy(k: usize) -> Anim {
    JOYS[k % JOYS.len()]
}

pub fn woe(k: usize) -> Anim {
    WOES[k % WOES.len()]
}

impl Anim {
    /// Anda y corre si su `Transform` se mueve.
    fn roams(self) -> bool {
        use Anim::*;
        !matches!(self, Jump | Kneel | Down | Canoe | Board | WaterScooter | Bike | BikeStand | Freefall | Canopy | Pilot | Float | GolfWatch)
    }

    /// Cuánto acompañan los brazos a la carrera.
    fn arms(self) -> f32 {
        use Anim::*;
        match self {
            Idle | Hips | ArmsCrossed | Sad | Shrug | Clap | Watch => 1.0,
            FieldReady | Defend => 0.7,
            _ => 0.0,
        }
    }

    pub fn expr(self) -> Expr {
        use Anim::*;
        match self {
            Cheer | Party | FistPump | Twirl | Flex | Clap | Jump => Expr::Joy,
            Sad | FacePalm | Kneel | Shrug | Down => Expr::Sad,
            Stomp => Expr::Sad,
            Float => Expr::Surprise,
            BikeStand => Expr::Effort,
            Idle | Hips | ArmsCrossed | Wave | Watch | Freefall | Canopy | Pilot | WaterScooter | Canoe | Bike | HoldBall => Expr::Calm,
            // A la espera de la jugada: atentos y con ganas.
            _ => Expr::Ready,
        }
    }
}

/// Movimiento con principio y fin. Los que tienen lado lo dicen desde el punto de vista del avatar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    /// Aproximación, balanceo y suelta de la bola. `wind` lleva el brazo atrás.
    Bowl,
    Forehand,
    Backhand,
    Volley(Side),
    /// Lanza la bola con la izquierda y saca. La bola sale de la mano a un tercio del camino.
    Serve,
    Smash,
    PaddleForehand,
    PaddleBackhand,
    PaddleServe,
    /// Tensar y soltar la flecha.
    Loose,
    /// Corte **hacia** una de las ocho direcciones, en el sentido del reloj visto desde su espalda.
    Cut(u8),
    Stagger,
    /// Pierde el equilibrio de espaldas; acaba en `Float`.
    Topple,
    GolfSwing,
    Putt,
    DiscThrow,
    /// Recoge con la izquierda (el guante) algo que llega de frente.
    Catch,
    JumpShot,
    Pass,
    Steal(Side),
    Rebound,
    BatSwing,
    Pitch,
    /// Tiro de campo.
    Throw,
    /// Recoge una bola rasa.
    Scoop,
    Jab(Side),
    Hook(Side),
    Uppercut(Side),
    Dodge(Side),
    /// Recibe un golpe que le llega por ese lado.
    Hurt(Side),
    /// Cae a la lona; acaba en `Down`.
    Knockdown,
    GetUp,
    /// Palada por ese lado.
    Paddle(Side),
    BoardJump,
    /// Truco en el aire: 0 agarre, 1 giro, 2 voltereta, 3 tornillo con agarre.
    Trick(u8),
    /// Se cae de la tabla; acaba en `Float`.
    Wipeout,
    /// Frenada y toma de tierra con el paracaídas.
    Flare,
    HighFive,
    Bow,
}

impl Action {
    /// Uno de cada, para tests y muestrarios.
    #[cfg(test)]
    pub const ALL: [Action; 38] = {
        use Action::*;
        use Side::*;
        [
            Bowl, Forehand, Backhand, Volley(Right), Serve, Smash, PaddleForehand, PaddleBackhand, PaddleServe, Loose, Cut(1), Stagger, Topple, GolfSwing, Putt, DiscThrow, Catch, JumpShot, Pass,
            Steal(Left), Rebound, BatSwing, Pitch, Throw, Scoop, Jab(Left), Hook(Right), Uppercut(Right), Dodge(Left), Hurt(Right), Knockdown, GetUp, Paddle(Left), BoardJump, Trick(3), Wipeout,
            Flare, HighFive,
        ]
    };

    /// La postura desde la que se suele hacer.
    #[cfg(test)]
    pub fn home(self) -> Anim {
        use Action::*;
        match self {
            Bowl => Anim::BowlReady,
            Forehand | Backhand | Volley(_) | Smash => Anim::TennisReady,
            Serve => Anim::ServeReady,
            PaddleForehand | PaddleBackhand | PaddleServe => Anim::PaddleReady,
            Loose => Anim::BowReady,
            Cut(_) | Stagger | Topple => Anim::SwordGuard,
            GolfSwing => Anim::GolfReady,
            Putt => Anim::PuttReady,
            DiscThrow => Anim::DiscReady,
            JumpShot | Pass => Anim::HoldBall,
            Steal(_) | Rebound => Anim::Defend,
            BatSwing => Anim::BatReady,
            Pitch => Anim::PitchReady,
            Catch | Throw | Scoop => Anim::FieldReady,
            Jab(_) | Hook(_) | Uppercut(_) | Dodge(_) | Hurt(_) | Knockdown | GetUp => Anim::BoxGuard,
            Paddle(_) => Anim::Canoe,
            BoardJump | Trick(_) | Wipeout => Anim::Board,
            Flare => Anim::Canopy,
            _ => Anim::Idle,
        }
    }

    /// Los que no vuelven a la postura de base.
    fn lands_in(self) -> Option<Anim> {
        match self {
            Action::Knockdown => Some(Anim::Down),
            Action::Topple | Action::Wipeout => Some(Anim::Float),
            _ => None,
        }
    }

    fn expr(self, k: f32) -> Expr {
        use Action::*;
        let b = self.beat();
        match self {
            HighFive | Trick(_) => Expr::Joy,
            Hurt(_) | Stagger | Topple | Wipeout | Knockdown => Expr::Surprise,
            GetUp | Dodge(_) => Expr::Focus,
            Paddle(_) => Expr::Ready,
            Bow => Expr::Calm,
            Putt | Loose => Expr::Focus,
            // El esfuerzo es solo el instante del golpe.
            _ if k < b.hit - 0.45 * (b.hit - b.top) => Expr::Focus,
            _ if k < b.hit + 0.28 * (1.0 - b.hit) => Expr::Effort,
            _ => Expr::Ready,
        }
    }
}

/// Un punto al que mirar o llegar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    World(Vec3),
    /// Respecto al avatar, en metros y con sus ejes.
    Local(Vec3),
    /// Un punto de otra entidad, en sus ejes.
    On(Entity, Vec3),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limb {
    LeftHand,
    RightHand,
}

#[derive(Component)]
pub struct AvatarParts {
    /// Los huesos, en el orden de `rig`.
    pub joints: [Entity; BONES],
    /// Lleva falda: el vuelo se mueve y los brazos se separan un poco.
    pub skirt: bool,
    pub bones: Bones,
    pub face: Face,
    pub scale: f32,
    /// La cabeza (casco, gafas), el puño de cada mano y la tabla bajo los pies.
    pub head: Entity,
    pub grips: [Entity; 2],
    pub deck: Entity,
}

/// Cabeza pintada: parpadear o cambiar de gesto es cambiar de cara.
pub struct Face {
    pub skull: Entity,
    /// La cara de siempre, con los ojos abiertos y cerrados.
    pub blink: Blink,
    pub spec: AvatarSpec,
    pub mirrored: bool,
    /// Gesto y ojos abiertos: lo que toca y lo que lleva puesto.
    pub wanted: (Expr, bool),
    pub shown: (Expr, bool),
}

/// Centro del puño izquierdo respecto a la muñeca; el derecho, en espejo.
pub const GRIP: Vec3 = Vec3::new(-0.034, -0.066, 0.0);

/// Valor que persigue a otro sin tirones.
#[derive(Clone, Copy, Debug, Default)]
struct Chase {
    at: Vec3,
    speed: Vec3,
}

impl Chase {
    /// Muelle crítico, exacto para cualquier paso de tiempo.
    fn go(&mut self, to: Vec3, rate: f32, dt: f32) -> Vec3 {
        let x = self.at - to;
        let b = self.speed + x * rate;
        let e = (-rate * dt).exp();
        self.at = to + (x + b * dt) * e;
        self.speed = (self.speed - b * rate * dt) * e;
        self.at
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    /// Segundos desde que empezó, cuándo llega el golpe y desde qué progreso arranca.
    Timed { t: f32, lead: f32, from: f32, quick: bool },
    /// Progreso llevado desde fuera.
    Held(f32),
}

#[derive(Clone, Copy, Debug)]
struct Doing {
    action: Action,
    mode: Mode,
    k: f32,
    fresh: bool,
    meet: Option<Target>,
}

/// Una raqueta que copia el móvil: la mano, el brazo y el tronco la acompañan en el mismo fotograma.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Racket {
    /// Orientación del móvil, como la da `Control::blade`.
    pub hold: Quat,
    /// 1 para golpear por encima de la cabeza.
    pub high: f32,
    /// Por dónde tiene que pasar el cordaje, los segundos que faltan (negativos, los que hace) y cuánto
    /// se le ayuda, de 0 a 1.
    pub ball: Option<(Vec3, f32, f32)>,
}

/// Órdenes de un avatar. Ver los ejemplos de la cabecera del módulo.
#[derive(Component)]
pub struct AvatarAnim {
    anim: Anim,
    before: Anim,
    t: f32,
    /// Ritmo de la postura de base (no el de los golpes).
    pub speed: f32,
    clock: f32,
    /// Ojos abiertos o cerrados a la fuerza; sin nada, parpadea solo.
    pub eyes: Option<bool>,
    /// Gesto de la cara a la fuerza; sin nada, el que pega con lo que hace.
    pub expr: Option<Expr>,
    /// Inclinación del cuerpo, de −1 a 1: a la derecha y hacia delante, positivas.
    pub lean: Vec2,
    /// Puntería del arco: sube o baja `aim.y` radianes. Para apuntar a un lado se gira el avatar.
    pub aim: Vec2,
    /// Giro de las bielas, en radianes. Sin nada, pedalea a su ritmo.
    pub crank: Option<f32>,
    /// Adónde mira. Sin nada, lo que pida el movimiento.
    pub look: Option<Target>,
    /// Orientación de la hoja, como la da `Control::blade`.
    pub blade: Option<Quat>,
    /// La raqueta que lleva el móvil de quien juega. Manda sobre el brazo de cualquier golpe.
    pub racket: Option<Racket>,
    /// Lo cerrada que está cada mano como mínimo: lo pone `gear::hold`.
    pub clench: [f32; 2],
    limbs: [Option<Target>; 4],

    doing: Option<Doing>,
    struck: bool,
    /// Cambio de órdenes: lo que se hacía se funde con lo nuevo.
    cut: Option<f32>,
    pose: Option<Pose>,
    drift: Pose,
    offset: Pose,
    offset_v: Pose,
    rate: f32,
    /// Lo que se ha movido para que la pieza pase por la bola.
    fix: Pose,
    drag: [f32; 2],
    leaning: Chase,
    aiming: Chase,
    head: Chase,
    head_w: f32,
    sword: Vec3,
    sword_palm: Vec3,
    sword_w: f32,
    swung: Racket,
    swung_w: f32,
    /// Lo que la raqueta se acerca a la bola, de 0 a 1.
    sought: f32,
    held: [(Vec3, f32); 4],
    swinging: f32,
    gait: Gait,
    was: Option<Transform>,
    solved: Option<Solved>,
    scale: f32,
    #[cfg(test)]
    frozen: bool,
}

impl Default for AvatarAnim {
    fn default() -> Self {
        Self {
            anim: Anim::Idle, before: Anim::Idle, t: 0.0, speed: 1.0, clock: 0.0, eyes: None, expr: None, lean: Vec2::ZERO, aim: Vec2::ZERO, crank: None, look: None, blade: None, racket: None, clench: [0.0; 2],
            limbs: [None; 4], doing: None, struck: false, cut: None, pose: None, drift: Pose::ZERO, offset: Pose::ZERO, offset_v: Pose::ZERO, rate: RATE, fix: Pose::ZERO, drag: [0.0; 2], leaning: default(),
            aiming: default(), head: default(), head_w: 0.0, sword: Vec3::Z, sword_palm: Vec3::X, sword_w: 0.0, swung: Racket { hold: Quat::IDENTITY, high: 0.0, ball: None }, swung_w: 0.0, sought: 0.0, held: [(Vec3::ZERO, 0.0); 4], swinging: 1.0, gait: default(), was: None, solved: None,
            scale: 1.0,
            #[cfg(test)]
            frozen: false,
        }
    }
}

/// Rapidez con la que una postura se funde en la siguiente: unas tres décimas.
const RATE: f32 = 13.0;

impl AvatarAnim {
    pub fn new(anim: Anim, phase: f32) -> Self {
        Self { anim, before: anim, t: phase, clock: phase * 3.7, ..default() }
    }

    /// Cambia la postura de base; repetir la actual no la reinicia.
    pub fn play(&mut self, anim: Anim) {
        if self.anim != anim {
            if !matches!(self.anim, Anim::Down | Anim::Float) {
                self.before = self.anim;
            }
            self.anim = anim;
            self.t = 0.0;
            self.cut(RATE);
        }
    }

    /// Congelado a mitad de zancada, para las hojas de contactos.
    #[cfg(test)]
    pub fn pacing(anim: Anim, speed: Vec2, phase: f32) -> Self {
        let mut a = Self::new(anim, 0.0);
        (a.gait, a.frozen) = (Gait { speed, turn: 0.0, phase, weight: 1.0 }, true);
        a
    }

    pub fn anim(&self) -> Anim {
        self.anim
    }

    fn cut(&mut self, rate: f32) {
        self.cut = Some(self.cut.unwrap_or(0.0).max(rate));
    }

    /// Hace un movimiento a su ritmo natural. Devuelve los segundos que faltan para el golpe.
    pub fn act(&mut self, action: Action) -> f32 {
        let b = action.beat();
        self.strike(action, b.prep + b.down);
        b.prep + b.down
    }

    /// Hace un movimiento con el golpe exactamente dentro de `secs` segundos. Si queda mucho, se
    /// prepara sin prisa; si queda poco, abrevia la preparación. Si el movimiento ya estaba armado
    /// con `wind`, sale desde ahí.
    pub fn strike(&mut self, action: Action, secs: f32) -> &mut Self {
        let b = action.beat();
        let secs = secs.max(0.02);
        let (natural, longest) = (b.prep + b.down, b.prep * 1.8 + b.down);
        let wait = (secs - longest).max(0.0);
        let lead = secs - wait;
        let (from, quick) = match self.doing {
            Some(d) if d.action == action && matches!(d.mode, Mode::Held(_)) && d.k < b.hit => {
                // Ya no da tiempo a subir más: baja desde la altura equivalente.
                if d.k > b.top { (d.k, true) } else if lead < b.down + 0.4 * b.prep * (1.0 - d.k / b.top) { (b.hit - (b.hit - b.top) * d.k / b.top, true) } else { (d.k, false) }
            }
            _ => (b.top * 0.8 * (1.0 - lead / natural).max(0.0), false),
        };
        // Con el tiempo justo se recorre menos arco: ni la raqueta vuela ni frena en seco tras el impacto.
        let least = b.hit - (b.hit - b.top) * lead / b.down * 1.4;
        let (from, quick) = if least > from.max(b.top) { (least, true) } else { (from, quick) };
        if matches!(action, Action::GetUp) && matches!(self.anim, Anim::Down | Anim::Float) {
            self.anim = self.before;
        }
        self.doing = Some(Doing { action, mode: Mode::Timed { t: -wait, lead, from, quick }, k: from, fresh: true, meet: None });
        self.cut(RATE.max(3.6 / lead));
        self
    }

    /// Hace que la raqueta, el bate, la hoja… pase por ese punto en el momento del golpe. Se puede
    /// corregir mientras llega.
    pub fn meet(&mut self, point: Vec3) -> &mut Self {
        if let Some(d) = &mut self.doing {
            d.meet = Some(Target::World(point));
        }
        self
    }

    /// Lleva la preparación con el mando: 0 en reposo, 1 armado del todo.
    pub fn wind(&mut self, action: Action, draw: f32) {
        self.scrub(action, action.beat().top * draw.clamp(0.0, 1.0));
    }

    /// Lleva el movimiento entero, de 0 a 1.
    pub fn scrub(&mut self, action: Action, k: f32) {
        match &mut self.doing {
            // Un golpe en marcha no se frena en seco: primero acaba de pasar por el impacto.
            Some(Doing { mode: Mode::Timed { t, lead, .. }, action: a, .. }) if *a == action && *t < *lead => {}
            Some(d) if d.action == action && matches!(d.mode, Mode::Held(_)) => d.mode = Mode::Held(k),
            _ => {
                self.doing = Some(Doing { action, mode: Mode::Held(k), k: k.min(0.04), fresh: true, meet: None });
                self.cut(RATE);
            }
        }
    }

    /// Deja lo que esté haciendo y vuelve a la postura de base.
    pub fn relax(&mut self) {
        if self.doing.take().is_some() {
            self.cut(RATE * 0.7);
        }
    }

    /// Deja solo un movimiento llevado con el mando; un golpe ya lanzado termina.
    pub fn unwind(&mut self) {
        if matches!(self.doing, Some(Doing { mode: Mode::Held(_), .. })) {
            self.relax();
        }
    }

    /// Acaba de pasar el momento del golpe (la suelta, el impacto, el despegue…).
    pub fn struck(&self) -> bool {
        self.struck
    }

    /// Qué movimiento tiene en marcha y por dónde va, de 0 a 1.
    pub fn acting(&self) -> Option<(Action, f32)> {
        self.doing.map(|d| (d.action, d.k))
    }

    pub fn busy(&self) -> bool {
        self.doing.is_some()
    }

    /// Lleva una mano o un pie a un punto y la mantiene ahí aunque se mueva.
    pub fn reach(&mut self, limb: Limb, to: Target) {
        self.limbs[limb as usize] = Some(to);
    }

    pub fn release(&mut self, limb: Limb) {
        self.limbs[limb as usize] = None;
    }

    /// Un puño (`LEFT` o `RIGHT`), en metros y respecto al avatar: `+Z` va hacia donde apunta lo
    /// que lleva en la mano.
    pub fn fist(&self, hand: usize) -> Transform {
        let mut t = self.solved.as_ref().map_or(Transform::IDENTITY, |s| s.grips[hand]);
        t.translation *= self.scale;
        t
    }

    /// Punto a `d` metros del puño a lo largo de lo que lleva en la mano, respecto al avatar.
    #[cfg(test)]
    pub fn tip(&self, hand: usize, d: f32) -> Vec3 {
        let f = self.fist(hand);
        f.translation + f.rotation * Vec3::Z * d
    }

    /// Giro de las bielas que lleva ahora, lo mande el deporte o vaya a su ritmo: es lo que hay que
    /// copiar en `gear::Ride::crank`.
    pub fn crank_now(&self) -> f32 {
        self.crank.unwrap_or(self.t * TAU * 1.15)
    }

    /// Dónde está el balón al botar (`Dribble`), respecto al avatar.
    pub fn ball(&self) -> Option<Vec3> {
        (self.anim == Anim::Dribble && self.doing.is_none()).then(|| {
            let hand = self.fist(RIGHT).translation;
            // Junto a la mano manda la mano; abajo, el bote.
            let y = bounce(self.t).1 * self.scale;
            v(hand.x, y.min(hand.y - 0.10), hand.z + 0.02)
        })
    }

    /// Dónde está la mano que tensa el arco, vista desde el arco (su cuerda queda hacia +X).
    pub fn nock(&self) -> Option<Vec3> {
        self.doing.filter(|d| d.action == Action::Loose && d.k > 0.10 && d.k <= d.action.beat().hit).map(|_| {
            let (bow, hand) = (self.fist(LEFT), self.fist(RIGHT).translation);
            (bow.rotation * Quat::from_rotation_x(PI / 2.0)).inverse() * (hand - bow.translation)
        })
    }

    /// Velocidad a la que corre, en m/s.
    #[cfg(test)]
    pub fn pace(&self) -> f32 {
        self.gait.speed.length() * self.scale
    }

    // ------------------------------------------------------------ Un fotograma

    /// Avanza el movimiento en marcha y dice si acaba de golpear.
    fn advance(&mut self, dt: f32) {
        self.struck = false;
        let Some(d) = &mut self.doing else { return };
        let b = d.action.beat();
        let step = if d.fresh { 0.0 } else { dt };
        d.fresh = false;
        let mut over = false;
        match &mut d.mode {
            Mode::Timed { t, lead, from, quick } => {
                let was = *t;
                *t += step;
                d.k = if *t < 0.0 {
                    0.0
                } else if *quick && *t < *lead {
                    let u = *t / *lead;
                    *from + (b.hit - *from) * (0.35 * u + 0.65 * u * u)
                } else {
                    b.at(*t, *lead, *from)
                };
                self.struck = was < *lead && *t >= *lead;
                over = *t >= *lead + b.after;
            }
            Mode::Held(to) => d.k += (*to - d.k) * (1.0 - (-24.0 * dt).exp()),
        }
        if over {
            if let Some(next) = d.action.lands_in() {
                if !matches!(self.anim, Anim::Down | Anim::Float) {
                    self.before = self.anim;
                }
                (self.anim, self.t) = (next, 0.0);
            }
            self.doing = None;
            self.cut(RATE);
        }
    }

    /// Mide a qué velocidad se mueve el avatar por el suelo.
    fn walk(&mut self, at: &Transform, grounded: f32, dt: f32) {
        let was = self.was.replace(*at).unwrap_or(*at);
        #[cfg(test)]
        if self.frozen {
            return;
        }
        if dt <= 0.0 {
            return;
        }
        let mut speed = at.rotation.inverse() * (at.translation - was.translation) / dt;
        let heading = |q: Quat| { let z = q * Vec3::Z; z.x.atan2(z.z) };
        let mut turn = heading(at.rotation) - heading(was.rotation);
        turn -= (turn / TAU).round() * TAU;
        turn /= dt;
        // Un cambio de sitio no es una carrera.
        if speed.length() > 14.0 || turn.abs() > 25.0 || !self.anim.roams() {
            (speed, turn) = (Vec3::ZERO, 0.0);
        }
        self.gait.advance(speed.xz() * grounded / self.scale, turn.clamp(-6.0, 6.0) * grounded, dt);
    }

    /// Postura de este fotograma. `find` lleva un objetivo al espacio del avatar, sin escala.
    fn step(&mut self, at: &Transform, scale: f32, dt: f32, find: &dyn Fn(Target) -> Option<Vec3>, solve: &dyn Fn(&Pose) -> Solved) -> Pose {
        self.scale = scale;
        if self.pose.is_some() {
            self.t += dt * self.speed;
        }
        self.clock += dt;
        self.advance(dt);
        let ctx = Ctx {
            t: self.t,
            scale,
            lean: self.leaning.go(self.lean.clamp(Vec2::NEG_ONE, Vec2::ONE).extend(0.0), 11.0, dt).xy(),
            aim: self.aiming.go(self.aim.extend(0.0), 18.0, dt).xy(),
            crank: self.crank_now(),
        };
        let base = stance(self.anim, &ctx);
        let mut pose = match self.doing {
            Some(d) => perform(d.action, d.k, &base, &ctx),
            None => base,
        };
        self.wield(&mut pose, dt);
        self.blend(&mut pose, dt);
        // Zancadas, sin tocar lo que hacen los brazos si están ocupados.
        let high = pose.feet[0].y.min(pose.feet[1].y);
        self.walk(at, 1.0 - smooth(0.03, 0.09, high), dt);
        let free = if self.doing.is_some() || self.blade.is_some() || self.racket.is_some() { 0.0 } else { self.anim.arms() };
        self.swinging += (free - self.swinging) * (1.0 - (-14.0 * dt).exp());
        pose = self.gait.apply(pose, self.swinging);
        // Al final, cuando ya se sabe dónde queda todo: así la zancada no aparta la raqueta.
        self.fix = Pose::ZERO;
        let was_free = pose;
        self.carry(&mut pose, dt, find, solve);
        if let Some(d) = self.doing
            && self.racket.is_none()
            && let Some(to) = d.meet.and_then(find)
        {
            let was = pose;
            // Lo que quede de la pose anterior ahora y en el impacto.
            let left = if let Mode::Timed { t, lead, .. } = d.mode { (lead - t).max(0.0) } else { 0.0 };
            let w = self.rate;
            let then = self.offset.zip(&self.offset_v, |x, v| (x + (v + x * w) * left) * (-w * left).exp());
            meet(&mut pose, &d, &base, &ctx, to, [&self.offset, &then], solve);
            self.fix = pose.zip(&was, |a, b| a - b);
        } else if self.swung_w > 0.0 {
            self.fix = Pose { link: Vec3::ZERO, ..pose.zip(&was_free, |a, b| a - b) };
        }
        self.gaze(&mut pose, dt, find);
        self.stretch(&mut pose, dt, find);
        for i in 0..2 {
            pose.curl[i] = pose.curl[i].max(v(self.clench[i], self.clench[i], 0.0));
        }
        pose
    }

    /// La hoja copia la orientación del móvil; el puño la acompaña.
    fn wield(&mut self, pose: &mut Pose, dt: f32) {
        // Durante un golpe manda el golpe.
        let on = self.blade.is_some() && self.doing.is_none_or(|d| matches!(d.mode, Mode::Timed { t, .. } if t < 0.0));
        self.sword_w += (f32::from(on) - self.sword_w) * (1.0 - (-18.0 * dt).exp());
        if let Some(q) = self.blade {
            // De los ejes de la escena (la tele en −Z) a los del avatar, que mira hacia la tele.
            let turn = Quat::from_rotation_y(PI);
            let near = 1.0 - (-30.0 * dt).exp();
            self.sword = self.sword.lerp(turn * q * Vec3::NEG_Z, near).normalize_or(Vec3::Z);
            self.sword_palm = self.sword_palm.lerp(turn * q * Vec3::NEG_X, near).normalize_or(Vec3::X);
        }
        if self.sword_w < 0.002 {
            return;
        }
        let m = pose.shoulders();
        let back = m.rotation.inverse();
        let dir = self.sword;
        // Un gesto más amplio que el de la muñeca: el puño va hacia donde apunta la hoja.
        let at = v(-0.12 + 0.20 * dir.x, 1.04 + 0.17 * dir.y, 0.40 - 0.10 * (dir.x.abs() + dir.y.abs()) * 0.5);
        let w = self.sword_w;
        pose.hands[RIGHT] = pose.hands[RIGHT].lerp(back * (at - m.translation), w);
        pose.tools[RIGHT] = pose.tools[RIGHT].lerp(back * dir, w);
        // La palma, a medias: que la muñeca no se retuerza.
        pose.palms[RIGHT] = pose.palms[RIGHT].lerp(back * self.sword_palm * 0.55, w);
        pose.chest.y += 0.18 * dir.x * w;
    }

    /// La raqueta está como el móvil, sin esperas: ni muelles ni filtros. El puño va hacia donde apunta
    /// y el tronco gira con él; cerca de la bola, el brazo se estira lo justo para que el cordaje pase
    /// por ella.
    fn carry(&mut self, pose: &mut Pose, dt: f32, find: &dyn Fn(Target) -> Option<Vec3>, solve: &dyn Fn(&Pose) -> Solved) {
        self.swung_w += (f32::from(self.racket.is_some()) - self.swung_w) * (1.0 - (-16.0 * dt).exp());
        if let Some(r) = self.racket {
            // Al irse la bola, el brazo la suelta poco a poco.
            let ball = r.ball.or(self.swung.ball.map(|b| (b.0, f32::MIN, 0.0)));
            self.swung = Racket { high: self.swung.high + (r.high - self.swung.high) * (1.0 - (-12.0 * dt).exp()), ball, ..r };
        }
        if self.swung_w < 0.004 {
            (self.swung_w, self.sought) = (0.0, 0.0);
            return;
        }
        let (r, w) = (self.swung, self.swung_w);
        // De los ejes de la escena (la tele en −Z) a los del avatar, que mira hacia la tele.
        let hold = Quat::from_rotation_y(PI) * r.hold;
        let (dir, face) = (hold * Vec3::NEG_Z, hold * Vec3::Y);
        let twist = dir.x * (1.0 + 0.5 * (-dir.z).max(0.0)) * (1.0 - 0.6 * r.high);
        pose.hips.y += (0.16 * twist - pose.hips.y) * w * (1.0 - r.high);
        pose.chest.y += (0.42 * twist - pose.chest.y) * w * (1.0 - 0.5 * r.high);
        let m = pose.shoulders();
        let back = m.rotation.inverse();
        let mut at = v(-0.17 + 0.34 * dir.x, 1.0 + 0.22 * dir.y + r.high * (0.26 + 0.26 * dir.y.max(0.0)), 0.12 + 0.32 * dir.z);
        // Por delante del cuerpo, no a través.
        at.z += (at.z.max(0.34) - at.z) * smooth(-0.28, -0.05, at.x);
        let hand = back * (at + pose.root - m.translation);
        pose.hands[RIGHT] = pose.hands[RIGHT].lerp(hand, w);
        pose.tools[RIGHT] = pose.tools[RIGHT].lerp(back * dir, w);
        pose.palms[RIGHT] = pose.palms[RIGHT].lerp(back * face * 0.6, w);
        pose.elbows[RIGHT] = pose.elbows[RIGHT].lerp(v(-0.9, -0.7, -0.4), w);
        // El revés, a dos manos; en lo demás, la izquierda equilibra. Por encima de la cabeza la lleva el golpe.
        let low = w * (1.0 - r.high);
        let both = smooth(-0.24, -0.04, at.x);
        pose.link = pose.link.lerp(v(both, 0.20, 0.0), low);
        pose.hands[LEFT] = pose.hands[LEFT].lerp(back * (v(0.27, 1.0, 0.30) + pose.root - m.translation), low);
        pose.tools[LEFT] = pose.tools[LEFT].lerp(back * v(-0.4, 0.4, 0.8), low);
        let Some((to, left, help)) = r.ball.and_then(|b| Some((find(Target::World(b.0))?, b.1, b.2))) else { return };
        let near = help * if left >= 0.0 { 1.0 - smooth(0.02, 0.26, left) } else { 1.0 - smooth(0.03, 0.26, -left) };
        // En el golpe tiene que estar; en lo demás, sin tirones.
        self.sought = if help >= 1.0 && left.abs() < 0.03 { near } else { self.sought + (near - self.sought).clamp(-7.0 * dt, 11.0 * dt) };
        let near = self.sought * w;
        if near > 0.0 {
            let far = Action::Forehand.reach() / self.scale;
            let now = tip(solve, pose, RIGHT, far);
            pull(pose, RIGHT, far, now + (to - now).clamp_length_max(1.3) * near, if r.high > 0.5 { (-0.26, 0.45) } else { (-0.20, 0.10) }, 0.75, solve);
        }
    }

    /// Funde lo que hacía el cuerpo con lo que se le pide ahora, con la inercia que llevaba.
    fn blend(&mut self, pose: &mut Pose, dt: f32) {
        let last = self.pose.unwrap_or(*pose);
        if let Some(rate) = self.cut.take()
            && self.pose.is_some()
        {
            // Con lo que se había corregido para llegar a la bola: si no, daría un salto.
            self.offset = last.zip(&self.fix, |a, b| a + b).zip(pose, |a, b| a - b);
            self.offset.body = unwind(self.offset.body);
            self.offset_v = self.drift.zip(&Pose::ZERO, |a, _| a.clamp_length_max(6.0));
            self.rate = rate;
            self.drag = [0, 1].map(|i| {
                let low = last.feet[i].y < 0.05 && pose.feet[i].y < 0.05;
                if low && self.gait.weight < 0.5 && self.anim.roams() { self.offset.feet[i].xz().length() } else { 0.0 }
            });
        }
        let (w, e) = (self.rate, (-self.rate * dt).exp());
        let b = self.offset_v.zip(&self.offset, |v, x| v + x * w);
        self.offset = self.offset.zip(&b, |x, b| (x + b * dt) * e);
        self.offset_v = self.offset_v.zip(&b, |v, b| (v - b * w * dt) * e);
        // Lo más hondo que puede llegar cada pie: el suelo, salvo que venga de estar tumbado o vaya a estarlo.
        let floor = [0, 1].map(|i| pose.feet[i].y.min(0.0) + self.offset.feet[i].y.min(0.0));
        *pose = pose.zip(&self.offset, |a, b| a + b);
        for i in 0..2 {
            // Un pie que cambia de sitio se levanta; no se arrastra.
            if self.drag[i] > 0.03 {
                let left = (self.offset.feet[i].xz().length() / self.drag[i]).min(1.0);
                pose.feet[i].y += (0.30 * self.drag[i]).min(0.09) * (PI * left).sin().max(0.0);
            }
            if self.anim.roams() {
                pose.feet[i].y = pose.feet[i].y.max(floor[i]);
            }
            for d in [&mut pose.tools[i], &mut pose.palms[i]] {
                *d = d.clamp_length_max(1.0);
            }
            // Para dar la vuelta a la muñeca se pasa por un lado, no por el centro.
            let t = pose.tools[i];
            let short = 0.45 - t.length();
            if short > 0.0 {
                pose.tools[i] = t + v(-side(i) * 0.6, 0.6, 0.5) * short;
            }
        }
        if dt > 0.0 {
            self.drift = pose.zip(&last, |a, b| (a - b) / dt);
            self.drift.body = unwind(pose.body - last.body) / dt;
        }
        self.pose = Some(*pose);
    }

    /// Vuelve la cabeza (y un poco los hombros) hacia lo que mira.
    fn gaze(&mut self, pose: &mut Pose, dt: f32, find: &dyn Fn(Target) -> Option<Vec3>) {
        let mut want = 0.0;
        if let Some(p) = self.look.and_then(find) {
            let m = pose.shoulders();
            let d = m.rotation.inverse() * (p - m.translation) - eyes_up();
            let (yaw, pitch) = (d.x.atan2(d.z), -d.y.atan2(d.xz().length()));
            // Lo que queda a la espalda no se sigue.
            want = 1.0 - smooth(2.0, 2.6, yaw.abs());
            let to = v(pitch.clamp(-0.75, 0.65), yaw.clamp(-1.25, 1.25), 0.0);
            if self.head_w < 0.02 {
                self.head = Chase { at: to, speed: Vec3::ZERO };
            }
            self.head.go(to, 16.0, dt);
        }
        self.head_w += (want - self.head_w) * (1.0 - (-8.0 * dt).exp());
        let w = self.head_w * 0.92;
        if w > 0.005 {
            pose.head = pose.head.lerp(self.head.at + v(0.0, 0.0, pose.head.z * 0.4), w);
        }
    }

    /// Manos y pies que alguien ha mandado a un sitio concreto.
    fn stretch(&mut self, pose: &mut Pose, dt: f32, find: &dyn Fn(Target) -> Option<Vec3>) {
        let m = pose.shoulders();
        for i in 0..4 {
            let to = self.limbs[i].and_then(find);
            let (at, w) = &mut self.held[i];
            if let Some(p) = to {
                *at = if *w < 0.01 { p } else { at.lerp(p, 1.0 - (-45.0 * dt).exp()) };
            }
            *w += (f32::from(to.is_some()) - *w) * (1.0 - (-11.0 * dt).exp());
            if *w < 0.004 {
                continue;
            }
            let k = *w * *w * (3.0 - 2.0 * *w);
            if i < 2 {
                pose.hands[i] = pose.hands[i].lerp(m.rotation.inverse() * (*at - m.translation), k);
                if i == LEFT {
                    pose.link.x *= 1.0 - k;
                }
            } else {
                pose.feet[i - 2] = pose.feet[i - 2].lerp(*at, k);
            }
        }
    }

    /// Gesto de la cara y ojos abiertos.
    fn look_like(&self, e: Entity) -> (Expr, bool) {
        let expr = self.expr.unwrap_or_else(|| self.doing.map_or(self.anim.expr(), |d| d.action.expr(d.k)));
        // Cada avatar parpadea a su ritmo.
        (expr, self.eyes.unwrap_or_else(|| eyes_open(self.clock + (e.index_u32() % 17) as f32 * 0.41)))
    }
}

/// Corrige un golpe para que la pieza pase por `to` en el impacto: un poco el cuerpo, y el resto a
/// medias entre el brazo y la dirección de la pieza. Se comprueba con el esqueleto ya resuelto, que
/// es quien sabe hasta dónde llegan el brazo y la muñeca. Lejos del impacto no se nota. `rest`: lo que
/// queda de la pose de antes, ahora y en el impacto.
fn meet(p: &mut Pose, d: &Doing, base: &Pose, ctx: &Ctx, to: Vec3, rest: [&Pose; 2], solve: &dyn Fn(&Pose) -> Solved) {
    let b = d.action.beat();
    // Entera desde un poco antes hasta un poco después: en un golpe apurado, de un fotograma a otro se avanza mucho.
    let after = (d.k - b.hit) / (1.0 - b.hit);
    let near = if d.k < b.hit { smooth(b.top * 0.7, b.top + 0.7 * (b.hit - b.top), d.k) } else { 1.0 - smooth(0.08, 0.60, after) };
    if near <= 0.0 {
        return;
    }
    let (i, far) = (d.action.hand(), d.action.reach() / ctx.scale);
    let drawn = |k: f32, rest: &Pose| { let q = perform(d.action, k, base, ctx).zip(rest, |a, b| a + b); q.shoulders().transform_point(q.hands[i] + q.tools[i].normalize_or(Vec3::Z) * far) };
    // Por dónde pasaría en el impacto si nadie hiciera nada, con lo que ahora lo desvía el resto.
    let now = tip(solve, p, i, far);
    let miss = to - (drawn(b.hit, rest[1]) + now - drawn(d.k, rest[0]));
    let want = now + miss.clamp_length_max(MOST) * near;
    // Agacharse o estirarse ayuda; en un remate ya se está en el aire.
    pull(p, i, far, want, if d.action == Action::Smash { (-0.26, 0.45) } else { (-0.16, 0.07) }, LEAN, solve);
}

/// Dónde está el punto a `far` del puño `i`, con el esqueleto ya resuelto.
fn tip(solve: &dyn Fn(&Pose) -> Solved, p: &Pose, i: usize, far: f32) -> Vec3 {
    let g = solve(p).grips[i];
    g.translation + g.rotation * Vec3::Z * far
}

/// Mueve el cuerpo y el brazo para que el punto a `far` del puño `i` quede en `want`. `low` y `high`: lo
/// que se puede agachar y estirar. `step`: lo que se puede ir hacia un lado; pasado `LEAN`, dando un paso.
fn pull(p: &mut Pose, i: usize, far: f32, want: Vec3, (low, high): (f32, f32), step: f32, solve: &dyn Fn(&Pose) -> Solved) {
    let mut moved = Vec3::ZERO;
    for k in 0..if step > LEAN { 12 } else { 8 } {
        let gap = want - tip(solve, p, i, far);
        if gap.length_squared() < 2.5e-5 {
            break;
        }
        // Lo que el brazo no alcance en las primeras vueltas lo va poniendo el cuerpo.
        let share = if k == 0 { v(0.20, 0.35, 0.20) } else { Vec3::splat(0.4) };
        let next = moved + gap * share;
        let next = next.xz().clamp_length_max(step).extend(next.y.clamp(low, high)).xzy();
        p.root += next - moved;
        // Lo que no dan las piernas se salta. Va aquí porque con los pies en el aire el cuerpo queda más alto.
        let hop = (next.y - 0.05).max(0.0) - (moved.y - 0.05).max(0.0);
        let foot = |m: Vec3| m.xz() - m.xz().clamp_length_max(LEAN);
        let walk = foot(next) - foot(moved);
        p.feet.iter_mut().for_each(|f| *f += v(walk.x, hop, walk.y));
        let left = p.shoulders().rotation.inverse() * (gap - (next - moved));
        moved = next;
        if far > 0.05 {
            // A lo largo de la pieza solo puede ir la mano; a los lados, también la muñeca.
            let long = p.tools[i].length().max(0.2);
            let axis = p.tools[i] / long;
            let turn = left.reject_from(axis.normalize_or(Vec3::Z)) * 0.4;
            p.hands[i] += left - turn;
            p.tools[i] = (axis * far + turn).normalize_or(Vec3::Z) * long;
        } else {
            p.hands[i] += left;
        }
    }
}

/// Lo que se inclina el cuerpo sin mover los pies, en metros de avatar.
const LEAN: f32 = 0.36;
/// Lo más que se desvía un golpe para llegar a la bola, en metros de avatar.
const MOST: f32 = 0.85;

/// ¿Tiene los ojos abiertos? Los cierra ~0,12 s cada pocos segundos.
fn eyes_open(clock: f32) -> bool {
    clock.rem_euclid(3.4) > 0.12
}

pub fn animate_avatars(time: Res<Time>, mut avatars: Query<(Entity, &Transform, &mut AvatarParts, &mut AvatarAnim)>, mut world: ParamSet<(TransformHelper, Query<&mut Transform, Without<AvatarAnim>>)>) {
    let dt = time.delta_secs();
    for (e, at, mut ids, mut a) in &mut avatars {
        let scale = ids.scale;
        let pose = {
            let places = world.p0();
            // Solo se calcula dónde está todo si hay algo a lo que mirar o llegar.
            let seeks = a.look.is_some() || a.limbs.iter().any(Option::is_some) || a.doing.is_some_and(|d| d.meet.is_some()) || a.racket.is_some_and(|r| r.ball.is_some());
            let home = if seeks { places.compute_global_transform(e).ok().map(|g| g.affine().inverse()) } else { None };
            let find = |t: Target| {
                let p = match t {
                    Target::Local(p) => p,
                    Target::World(p) => home?.transform_point3(p),
                    Target::On(o, p) => home?.transform_point3(places.compute_global_transform(o).ok()?.transform_point(p)),
                };
                Some(p / scale)
            };
            let (last, a) = (a.solved.map(|s| (s.memory, dt)), &mut *a);
            a.step(at, scale, dt, &find, &|p| solve(p, &ids.bones, ids.skirt, last))
        };
        let s = solve(&pose, &ids.bones, ids.skirt, a.solved.map(|s| (s.memory, dt)));
        a.solved = Some(s);
        let mut parts = world.p1();
        let mut put = |bone: usize, f: &mut dyn FnMut(&mut Transform)| {
            if let Ok(mut t) = parts.get_mut(ids.joints[bone]) {
                f(&mut t);
            }
        };
        // Conserva el volumen al estirar o encoger, siempre desde el suelo.
        let tall = pose.squash.x.max(0.15);
        let wide = 1.0 / tall.sqrt();
        let q = s.body.rotation;
        let pelvis = s.body.translation + q * (Vec3::Y * HIP);
        put(BODY, &mut |t| {
            t.scale = v(wide, tall, wide) * scale;
            t.rotation = q;
            t.translation = (pelvis * v(1.0, tall, 1.0) - q * (Vec3::Y * HIP * tall)) * scale;
        });
        for bone in 1..BONES {
            put(bone, &mut |t| t.rotation = s.turns[bone]);
        }
        for i in 0..2 {
            let rest = ids.bones.shoulder - Vec3::Y * HIP;
            for bone in [ARM + i, HALF_ARM + i] {
                put(bone, &mut |t| t.translation = rest * v(side(i), 1.0, 1.0) + s.shrug[i]);
            }
        }
        for (e, slip) in ids.grips.iter().zip(s.slips) {
            if let Ok(mut t) = parts.get_mut(*e) {
                t.rotation = slip * Quat::from_rotation_x(PI / 2.0);
            }
        }
        if let Ok(mut t) = parts.get_mut(ids.deck) {
            let [l, r] = s.soles;
            let whole = euler(pose.body);
            let up = whole.inverse() * (l.rotation * Vec3::Y + r.rotation * Vec3::Y).normalize_or(Vec3::Y);
            *t = Transform::from_translation((l.translation + r.translation) * 0.5 * scale).with_rotation(whole * Quat::from_rotation_arc(Vec3::Y, up));
        }
        let wanted = a.look_like(e);
        if ids.face.wanted != wanted {
            ids.face.wanted = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 120.0;

    /// Todas las posturas de base.
    const STANCES: [Anim; 45] = {
        use Anim::*;
        [
            Idle, Hips, ArmsCrossed, Wave, Clap, Watch, Jump, Cheer, Party, FistPump, Twirl, Flex, Sad, FacePalm, Kneel, Shrug, Stomp, BowlReady, DiscReady, BowReady, GolfReady,
            PuttReady, GolfWatch, TennisReady, ServeReady, PaddleReady, SwordGuard, SwordBlock(3), HoldBall, Dribble, Defend, BatReady, PitchReady, FieldReady, BoxGuard, BoxCover, Down, Canoe, Board,
            WaterScooter, Bike, BikeStand, Freefall, Canopy, Pilot,
        ]
    };

    /// Un avatar fuera del juego: avanza y mide lo más deprisa que se mueven sus manos y su cabeza.
    struct Puppet {
        which: usize,
        a: AvatarAnim,
        at: Transform,
        last: Option<[Vec3; 4]>,
        fast: f32,
        strain: f32,
        bones: Bones,
    }

    impl Puppet {
        fn new(anim: Anim) -> Self {
            Self { a: AvatarAnim::new(anim, 0.0), at: Transform::IDENTITY, last: None, which: 0, fast: 0.0, strain: 0.0, bones: Bones::new(false) }
        }

        fn tick(&mut self) -> Solved {
            let at = self.at;
            let find = |t: Target| match t {
                Target::World(p) => Some(at.compute_affine().inverse().transform_point3(p)),
                Target::Local(p) => Some(p),
                Target::On(..) => None,
            };
            let (last, bones) = (self.a.solved.map(|s| (s.memory, DT)), self.bones);
            let p = self.a.step(&at, 1.0, DT, &find, &|p| solve(p, &bones, false, last));
            assert!(p.is_finite(), "{:?} {:?}", self.a.anim, self.a.acting());
            let s = solve(&p, &self.bones, false, self.a.solved.map(|s| (s.memory, DT)));
            assert!(s.turns.iter().all(|q| q.is_finite() && q.is_normalized()), "{:?} {:?}", self.a.anim, self.a.acting());
            self.a.solved = Some(s);
            let head = s.body.transform_point(Vec3::Y * HIP) + s.body.rotation * s.turns[TORSO] * (Vec3::Y * 0.7);
            let now = [s.grips[0].translation, s.grips[1].translation, s.soles[0].translation, head];
            if let Some(last) = self.last {
                for (i, (a, b)) in now.iter().zip(last).enumerate() {
                    let fast = a.distance(b) / DT;
                    if fast > self.fast {
                        (self.fast, self.which) = (fast, i);
                    }
                }
            }
            self.strain = self.strain.max(s.strain[0]).max(s.strain[1]);
            self.last = Some(now);
            s
        }

        fn run(&mut self, secs: f32) {
            for _ in 0..(secs / DT) as usize {
                self.tick();
            }
        }
    }

    /// Ninguna postura tiembla, se rompe ni atraviesa el suelo.
    #[test]
    fn stances_are_smooth() {
        for anim in STANCES {
            for girl in [false, true] {
                let mut p = Puppet::new(anim);
                p.bones = Bones::new(girl);
                for k in 0..900 {
                    p.a.lean = Vec2::new((k as f32 * 0.02).sin(), (k as f32 * 0.013).cos());
                    p.a.aim.y = 0.3 * (k as f32 * 0.02).sin();
                    let s = p.tick();
                    if anim.roams() {
                        assert!(s.soles.iter().all(|t| t.translation.y > -0.03), "{anim:?}: pie a {:?}", s.soles.map(|t| t.translation.y));
                    }
                }
                assert!(p.fast < 9.0, "{anim:?} se mueve a {} m/s", p.fast);
                // En caída libre las manos van abiertas y sueltas: no importa hacia dónde.
                assert!(p.strain < if anim == Anim::Freefall { 1.0 } else { 0.05 }, "{anim:?} tuerce una muñeca {} de más", p.strain);
            }
        }
    }

    /// Pasar de cualquier cosa a cualquier otra nunca es un salto.
    #[test]
    fn changes_never_jump() {
        for (i, from) in STANCES.into_iter().enumerate() {
            for to in STANCES.into_iter().skip(i % 5).step_by(5) {
                let mut p = Puppet::new(from);
                p.run(0.4);
                p.a.play(to);
                p.run(0.5);
                assert!(p.fast < 13.0, "de {from:?} a {to:?}: {} m/s", p.fast);
            }
        }
    }

    /// El golpe llega cuando se ha pedido, se avisa una sola vez y el movimiento se acaba.
    #[test]
    fn strikes_land_on_time() {
        for action in Action::ALL {
            for secs in [0.08, 0.3, 1.0, 3.0] {
                if secs < 0.1 && (action.lands_in().is_some() || matches!(action, Action::Trick(_) | Action::GetUp)) {
                    continue; // Nadie se cae ni da una voltereta en menos de una décima.
                }
                let mut p = Puppet::new(action.home());
                p.run(0.2);
                p.a.strike(action, secs);
                let mut hits = vec![];
                for k in 0..900 {
                    p.tick();
                    if p.a.struck() {
                        hits.push(k as f32 * DT);
                    }
                }
                assert!(hits.len() == 1 && (hits[0] - secs).abs() < DT * 1.5, "{action:?} en {secs}: {hits:?}");
                assert!(!p.a.busy() && p.fast < 60.0, "{action:?} en {secs}: {} m/s", p.fast);
                assert_eq!(p.a.anim, action.lands_in().unwrap_or(action.home()));
            }
            let mut p = Puppet::new(action.home());
            p.run(0.2);
            p.a.act(action);
            p.run(3.5);
            assert!(p.fast < 24.0, "{action:?} a su ritmo: {} m/s", p.fast);
        }
    }

    /// La raqueta pasa por la bola, esté alta, baja o algo lejos.
    #[test]
    fn tools_meet_the_ball() {
        for action in [Action::Forehand, Action::Backhand, Action::PaddleForehand, Action::BatSwing, Action::Smash, Action::Cut(2)] {
            let mut p = Puppet::new(action.home());
            p.run(0.2);
            p.a.strike(action, 0.5);
            let mut spot = Vec3::ZERO;
            for _ in 0..62 {
                p.tick();
                if p.a.struck() {
                    spot = p.a.tip(action.hand(), action.reach());
                }
            }
            for off in [v(0.0, 0.0, 0.0), v(0.12, 0.15, 0.05), v(-0.10, -0.22, 0.08), v(0.05, 0.10, -0.12)] {
                let mut p = Puppet::new(action.home());
                p.run(0.2);
                p.a.strike(action, 0.5).meet(spot + off);
                let mut miss = 9.0f32;
                let mut was = p.a.tip(action.hand(), action.reach());
                for _ in 0..70 {
                    p.tick();
                    // Entre un fotograma y el siguiente la raqueta recorre un buen trecho.
                    let now = p.a.tip(action.hand(), action.reach());
                    let k = ((spot + off - was).dot(now - was) / (now - was).length_squared().max(1e-6)).clamp(0.0, 1.0);
                    miss = miss.min(was.lerp(now, k).distance(spot + off));
                    was = now;
                }
                assert!(miss < 0.14, "{action:?} falla la bola {off} por {miss}");
            }
        }
    }

    /// El palo sigue al mando sin escalones y sale desde donde esté.
    #[test]
    fn winding_follows_and_releases() {
        for action in [Action::Bowl, Action::GolfSwing, Action::Putt, Action::Loose, Action::DiscThrow] {
            for most in [0.35, 1.0] {
                let mut p = Puppet::new(action.home());
                p.run(0.2);
                for k in 0..90 {
                    p.a.wind(action, most * (k as f32 / 60.0).min(1.0));
                    p.tick();
                }
                assert!((p.a.acting().unwrap().1 - action.beat().top * most).abs() < 0.03);
                p.a.strike(action, 0.18);
                p.run(3.0);
                assert!(!p.a.busy() && p.fast < 32.0, "{action:?} {most}: {} m/s", p.fast);
                p.a.wind(action, 0.6);
                p.run(0.3);
                p.a.unwind();
                p.run(0.6);
                assert!(!p.a.busy());
            }
        }
    }

    /// Mirar, agarrar un punto fijo y seguir agarrado aunque el cuerpo se mueva.
    #[test]
    fn hands_and_eyes_find_their_target() {
        let mut p = Puppet::new(Anim::Idle);
        let rail = v(0.35, 1.05, 0.30);
        p.a.look = Some(Target::World(v(4.0, 1.5, 4.0)));
        p.a.reach(Limb::LeftHand, Target::World(rail));
        p.run(1.5);
        for _ in 0..120 {
            let s = p.tick();
            assert!(s.grips[LEFT].translation.distance(rail) < 0.03, "{}", s.grips[LEFT].translation);
        }
        assert!((p.a.head.at.y - 0.785).abs() < 0.25);
        p.a.release(Limb::LeftHand);
        p.run(1.0);
        assert!(p.a.fist(LEFT).translation.distance(rail) > 0.2 && p.fast < 8.0);
    }

    /// Corre con los brazos ocupados, y se para sin dejar un pie en el aire.
    #[test]
    fn runs_while_doing_something_else() {
        let mut p = Puppet::new(Anim::TennisReady);
        for k in 0..240 {
            p.at.translation.x += 4.0 * DT;
            if k == 100 {
                p.a.strike(Action::Forehand, 0.35);
            }
            p.tick();
        }
        assert!(p.a.gait.weight > 0.95 && p.a.pace() > 3.8);
        p.run(1.0);
        assert!(p.a.gait.weight < 0.02 && p.a.fist(RIGHT).translation.is_finite());
        // Cambiar de sitio de golpe no es correr.
        p.at.translation.x += 30.0;
        p.tick();
        assert!(p.a.gait.weight < 0.05);
    }

    /// Lo que cae se queda en el suelo hasta que se levanta, y vuelve a lo que hacía.
    #[test]
    fn falls_and_gets_up() {
        let mut p = Puppet::new(Anim::BoxGuard);
        p.a.act(Action::Knockdown);
        p.run(2.0);
        assert_eq!(p.a.anim(), Anim::Down);
        let head = p.last.unwrap()[3];
        assert!(head.y < 0.35, "{head}");
        p.a.act(Action::GetUp);
        p.run(2.5);
        assert_eq!(p.a.anim(), Anim::BoxGuard);
        assert!(p.last.unwrap()[3].y > 1.2 && p.fast < 18.0, "{}", p.fast);
    }

    /// El balón sube y baja con la mano.
    #[test]
    fn dribbles() {
        let mut p = Puppet::new(Anim::Dribble);
        p.run(0.5);
        let ys: Vec<f32> = (0..140).map(|_| { p.tick(); p.a.ball().unwrap().y }).collect();
        assert!(ys.iter().any(|y| *y < 0.13) && ys.iter().any(|y| *y > 0.55));
        assert!(ys.windows(2).all(|w| (w[0] - w[1]).abs() < 0.12));
    }

    #[test]
    fn eyes_blink() {
        let closed = (0..340).filter(|i| !eyes_open(*i as f32 * 0.01)).count();
        assert!((8..20).contains(&closed));
        // La falda siempre va por delante del muslo.
        for i in -40..60 {
            let leg = i as f32 * 0.04;
            let [front, back] = swing(leg);
            assert!(front >= leg - 0.341 && back <= leg.max(0.0) + 1e-5 && back <= (leg + 0.341).max(leg * 0.99), "{leg}: {front} {back}");
        }
    }
}
