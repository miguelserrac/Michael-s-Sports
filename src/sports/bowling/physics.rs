//! Física de la bolera: una bola que resbala, rueda y se engancha, y bolos rígidos que se golpean,
//! caen, ruedan y salen despedidos. Paso fijo y sin azar: la misma tirada acaba siempre igual.
//!
//! La pista va del origen (la línea de falta) hacia −Z, con la madera en `y = 0`. Todo lo que no
//! se mueve por su cuenta es una lista de `Solid`: cajas, postes y bolas, quietos o llevados por
//! un `Motion` (aspas, compuertas). Con eso se hacen todas las pistas, también las de obstáculos.
//!
//! El efecto no es un truco: la bola sale girando de lado, en la zona aceitada apenas agarra y al
//! llegar a la seca la fricción la lleva hacia un lado, como en una bolera de verdad.

use bevy::math::{Mat3, Quat, Vec2, Vec3};

/// Segundos de cada paso.
pub const STEP: f32 = 1.0 / 480.0;
const GRAVITY: f32 = 9.81;
/// Vueltas del repartidor de impulsos.
const ROUNDS: usize = 6;

/// Bola: radio y peso.
pub const BALL: f32 = 0.108;
const BALL_MASS: f32 = 6.4;
/// La de los cien bolos: más gorda y mucho más pesada.
pub const BIG: (f32, f32) = (0.17, 24.0);
/// Bolo: altura, centro de gravedad, peso y radios de giro al cuadrado (de pie y volcando),
/// calculados con su perfil.
pub const PIN_H: f32 = 0.385;
const PIN_CENTER: f32 = 0.153;
const PIN_MASS: f32 = 1.5;
const PIN_K: (f32, f32) = (0.00116, 0.0082);
const PIN_BASE: f32 = 0.026;
/// Lo más ancho de la panza.
pub const PIN_R: f32 = 0.0605;

/// Perfil del bolo, de la base a la coronilla: altura y radio.
const PROFILE: [(f32, f32); 13] = [
    (0.0, 0.0), (0.0, PIN_BASE), (0.03, 0.036), (0.10, 0.057), (0.118, PIN_R), (0.16, 0.056), (0.215, 0.036), (0.25, 0.0235), (0.275, 0.0225), (0.31, 0.0285), (0.35, 0.0322), (0.372, 0.024), (PIN_H, 0.0),
];
/// El mismo bolo hecho de bolas, para tocar otros bolos y lo que haya en la pista.
const BEADS: [(f32, f32); 9] = [(0.034, 0.034), (0.07, 0.048), (0.118, PIN_R), (0.158, 0.056), (0.20, 0.042), (0.24, 0.027), (0.28, 0.0235), (0.32, 0.030), (0.353, 0.032)];

/// Bolo de pie, a efectos de la hoja.
const UPRIGHT: f32 = 0.93;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Caja, con sus semilados.
    Box(Vec3),
    /// Cilindro de pie: radio y media altura.
    Post(f32, f32),
    Ball(f32),
}

/// Lo que se mueve solo, en función del tiempo del mundo.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Motion {
    #[default]
    Still,
    /// Gira alrededor de un punto: eje y radianes por segundo.
    Turn { pivot: Vec3, axis: Vec3, rate: f32 },
    /// Va y viene: hasta dónde llega a cada lado y cuántos radianes por segundo.
    Swing { way: Vec3, rate: f32, phase: f32 },
}

/// Pieza fija de la pista.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub shape: Shape,
    pub at: Vec3,
    pub rot: Quat,
    pub motion: Motion,
    pub kind: Kind,
}

/// De qué es una pieza: cómo agarra, cuánto rebota y cómo suena.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Pista encerada: aceite al principio, seca al final.
    Lane,
    /// Pista a medio encerar: el efecto trabaja todo el camino y la bola dibuja una curva.
    Dry,
    Gutter,
    /// Paredes que guardan los bolos.
    Wall,
    /// Cortina y fondo del foso: lo frena todo.
    Pit,
    /// Barreras y demás obstáculos de las pistas.
    Bumper,
}

impl Kind {
    fn grip(self) -> f32 {
        match self {
            Kind::Lane => 0.20,
            Kind::Dry => 0.075,
            Kind::Gutter => 0.12,
            Kind::Wall => 0.12,
            Kind::Bumper => 0.05,
            Kind::Pit => 0.7,
        }
    }

    fn bounce(self) -> f32 {
        match self {
            Kind::Lane | Kind::Dry => 0.28,
            Kind::Gutter => 0.15,
            Kind::Wall => 0.45,
            Kind::Bumper => 0.80,
            Kind::Pit => 0.02,
        }
    }
}

impl Solid {
    pub fn new(kind: Kind, shape: Shape, at: Vec3) -> Self {
        Self { shape, at, rot: Quat::IDENTITY, motion: Motion::Still, kind }
    }

    /// Caja entre dos esquinas.
    pub fn slab(kind: Kind, a: Vec3, b: Vec3) -> Self {
        Self::new(kind, Shape::Box((b - a).abs() / 2.0), (a + b) / 2.0)
    }

    pub fn turned(mut self, rot: Quat) -> Self {
        self.rot = rot;
        self
    }

    pub fn moving(mut self, motion: Motion) -> Self {
        self.motion = motion;
        self
    }

    /// Dónde está en un instante.
    pub fn place(&self, t: f32) -> (Vec3, Quat) {
        match self.motion {
            Motion::Still => (self.at, self.rot),
            Motion::Turn { pivot, axis, rate } => {
                let q = Quat::from_axis_angle(axis, rate * t);
                (pivot + q * (self.at - pivot), q * self.rot)
            }
            Motion::Swing { way, rate, phase } => (self.at + way * (rate * t + phase).sin(), self.rot),
        }
    }

    /// Velocidad de uno de sus puntos.
    fn velocity(&self, t: f32, p: Vec3) -> Vec3 {
        match self.motion {
            Motion::Still => Vec3::ZERO,
            Motion::Turn { pivot, axis, rate } => (axis * rate).cross(p - pivot),
            Motion::Swing { way, rate, phase } => way * rate * (rate * t + phase).cos(),
        }
    }

    fn reach(&self) -> f32 {
        match self.shape {
            Shape::Box(h) => h.length(),
            Shape::Post(r, h) => r.hypot(h),
            Shape::Ball(r) => r,
        }
    }

    /// Punto de su superficie más cercano a `p`, normal hacia fuera y distancia (negativa, dentro).
    fn nearest(&self, at: Vec3, rot: Quat, p: Vec3) -> (Vec3, Vec3, f32) {
        let q = rot.inverse() * (p - at);
        let (s, n, d) = match self.shape {
            Shape::Ball(r) => {
                let n = q.normalize_or(Vec3::Y);
                (n * r, n, q.length() - r)
            }
            Shape::Post(r, h) => {
                let flat = Vec3::new(q.x, 0.0, q.z);
                let out = flat.normalize_or(Vec3::X);
                let (side, up) = (flat.length() - r, q.y.abs() - h);
                if side <= 0.0 && up <= 0.0 {
                    if side > up { (out * r + Vec3::Y * q.y, out, side) } else { (flat + Vec3::Y * h * q.y.signum(), Vec3::Y * q.y.signum(), up) }
                } else {
                    let s = out * flat.length().min(r) + Vec3::Y * q.y.clamp(-h, h);
                    let gap = q - s;
                    (s, gap.normalize_or(Vec3::Y), gap.length())
                }
            }
            Shape::Box(h) => {
                let s = q.clamp(-h, h);
                let gap = q - s;
                if gap != Vec3::ZERO {
                    (s, gap.normalize(), gap.length())
                } else {
                    // Dentro: sale por la cara más próxima.
                    let deep = h - q.abs();
                    let k = if deep.x <= deep.y && deep.x <= deep.z { 0 } else if deep.y <= deep.z { 1 } else { 2 };
                    let mut n = Vec3::ZERO;
                    n[k] = if q[k] < 0.0 { -1.0 } else { 1.0 };
                    let mut s = q;
                    s[k] = h[k] * n[k];
                    (s, n, -deep[k])
                }
            }
        };
        (at + rot * s, rot * n, d)
    }
}

/// Bola o bolo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Centro de gravedad.
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    /// Velocidad angular, en los ejes del mundo.
    pub spin: Vec3,
    pin: bool,
    /// Radio y peso de una bola.
    size: (f32, f32),
    /// Quieto: no cuesta nada hasta que algo lo toca.
    pub asleep: bool,
    calm: f32,
    /// Sitio en el que se puso, para volver a colocarlo.
    pub spot: Vec2,
}

impl Body {
    fn ball(pos: Vec3, size: (f32, f32)) -> Self {
        Self { size, pos, rot: Quat::IDENTITY, vel: Vec3::ZERO, spin: Vec3::ZERO, pin: false, asleep: false, calm: 0.0, spot: Vec2::ZERO }
    }

    fn pin(at: Vec3) -> Self {
        Self { pin: true, asleep: true, spot: Vec2::new(at.x, at.z), ..Self::ball(at + Vec3::Y * PIN_CENTER, (0.0, 0.0)) }
    }

    pub fn radius(&self) -> f32 {
        self.size.0
    }

    fn mass(&self) -> f32 {
        if self.pin { PIN_MASS } else { self.size.1 }
    }

    pub fn up(&self) -> Vec3 {
        self.rot * Vec3::Y
    }

    /// Base de un bolo: donde se dibuja.
    pub fn foot(&self) -> Vec3 {
        self.pos - self.up() * PIN_CENTER
    }

    fn at(&self, r: Vec3) -> Vec3 {
        self.vel + self.spin.cross(r)
    }

    /// Lo que cambia su giro un impulso angular.
    fn yields(&self, l: Vec3) -> Vec3 {
        if self.pin {
            let up = self.up();
            let (ax, tr) = (1.0 / (PIN_MASS * PIN_K.0), 1.0 / (PIN_MASS * PIN_K.1));
            l * tr + up * (up.dot(l) * (ax - tr))
        } else {
            l * (2.5 / (self.size.1 * self.size.0 * self.size.0))
        }
    }

    fn push(&mut self, r: Vec3, j: Vec3) {
        self.vel += j / self.mass();
        self.spin += self.yields(r.cross(j));
    }

    /// Resistencia a un impulso en la dirección `n`.
    fn give(&self, r: Vec3, n: Vec3) -> f32 {
        1.0 / self.mass() + self.yields(r.cross(n)).cross(r).dot(n)
    }

    /// Ya lo han retirado.
    pub fn gone(&self) -> bool {
        self.pos.y < -50.0
    }

    /// De pie en su sitio, aunque se haya desplazado un poco.
    pub fn standing(&self, floor: f32) -> bool {
        self.pin && self.up().y > UPRIGHT && (self.foot().y - floor).abs() < 0.03
    }
}

/// Lo que suena.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knock {
    pub hit: Hit,
    pub at: Vec3,
    /// Velocidad del choque, en m/s.
    pub speed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// La bola con un bolo.
    BallPin,
    PinPin,
    /// La bola con una pieza de la pista, por su índice.
    BallSolid(usize),
    PinSolid(Kind),
}

#[derive(Clone, Copy, Debug)]
struct Touch {
    a: usize,
    /// El otro bolo, o nada si es una pieza fija.
    b: Option<usize>,
    ra: Vec3,
    rb: Vec3,
    /// De `b` hacia `a`.
    n: Vec3,
    depth: f32,
    /// Velocidad de la pieza fija en ese punto.
    drift: Vec3,
    target: f32,
    grip: f32,
    kn: f32,
    jn: f32,
    jt: Vec3,
}

/// Salida de la bola: desde dónde, con qué rumbo, a qué velocidad y con cuánto efecto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Launch {
    pub x: f32,
    /// Radianes respecto a la pista; a la derecha, positivo.
    pub angle: f32,
    /// Metros por segundo.
    pub speed: f32,
    /// De −1 (se irá a la izquierda) a 1.
    pub spin: f32,
}

/// Giro lateral de una bola con todo el efecto, en rad/s.
const HOOK: f32 = 22.0;

/// Una pista con su bola y sus bolos.
#[derive(Clone, Debug)]
pub struct World {
    pub solids: Vec<Solid>,
    boxes: Vec<(Vec3, f32)>,
    pub ball: Option<Body>,
    pub pins: Vec<Body>,
    /// Altura a la que están puestos los bolos.
    pub deck: f32,
    /// Metros de aceite desde la línea de falta.
    pub oil: f32,
    /// Cuánto gira la bola con todo el efecto; 1 en una pista de siempre.
    pub twist: f32,
    /// Cuesta abajo suave (en m/s²): ninguna bola se queda parada a medio camino.
    pub tilt: f32,
    /// Radio y peso de la bola.
    pub size: (f32, f32),
    pub t: f32,
    left: f32,
    pub knocks: Vec<Knock>,
    touches: Vec<Touch>,
}

impl World {
    pub fn new(solids: Vec<Solid>) -> Self {
        let boxes = solids.iter().map(|s| (s.at, if s.motion == Motion::Still { s.reach() } else { f32::MAX })).collect();
        Self { solids, boxes, ball: None, pins: vec![], deck: 0.0, oil: 11.0, twist: 1.0, tilt: 0.0, size: (BALL, BALL_MASS), t: 0.0, left: 0.0, knocks: vec![], touches: vec![] }
    }

    /// Planta un bolo en cada sitio.
    pub fn rack(&mut self, spots: &[Vec2]) {
        self.pins = spots.iter().map(|p| Body::pin(Vec3::new(p.x, self.deck, p.y))).collect();
    }

    /// Vuelve a plantar cada bolo donde se dice, o lo retira. Conserva los sitios de origen.
    pub fn replant(&mut self, at: &[Option<Vec2>]) {
        let deck = self.deck;
        for (p, to) in self.pins.iter_mut().zip(at) {
            let spot = p.spot;
            let y = if to.is_some() { deck } else { -100.0 };
            let q = to.unwrap_or(spot);
            *p = Body { spot, ..Body::pin(Vec3::new(q.x, y, q.y)) };
        }
    }

    pub fn launch(&mut self, l: Launch) {
        self.launch_from(l, Vec3::new(l.x, self.size.0, -0.05));
    }

    pub fn launch_from(&mut self, l: Launch, at: Vec3) {
        let way = Vec3::new(l.angle.sin(), 0.0, -l.angle.cos());
        let right = Vec3::new(-way.z, 0.0, way.x);
        let mut b = Body::ball(at, self.size);
        b.vel = way * l.speed;
        // Sale medio rodando, con el giro lateral de la muñeca alrededor de su rumbo.
        b.spin = right * (-0.45 * l.speed / self.size.0) + way * (l.spin * HOOK * self.twist);
        self.ball = Some(b);
    }

    /// Bolos en pie.
    pub fn up(&self) -> Vec<bool> {
        self.pins.iter().map(|p| p.standing(self.deck)).collect()
    }

    pub fn standing(&self) -> usize {
        self.pins.iter().filter(|p| p.standing(self.deck)).count()
    }

    /// Ya no va a caer ninguno más: todos quietos, o tumbados y lejos de los que siguen en pie.
    pub fn settled(&self) -> bool {
        self.pins.iter().all(|p| p.asleep || p.foot().y < self.deck - 0.06 || p.up().y < 0.75 && p.vel.length() < 0.9 && p.spin.length() < 9.0 || p.up().y > 0.99 && p.vel.length() < 0.1 && p.spin.length() < 0.5)
    }

    /// Avanza en pasos fijos; lo que sobra, para la próxima.
    pub fn advance(&mut self, dt: f32) {
        self.left = (self.left + dt).min(0.12);
        while self.left >= STEP {
            self.left -= STEP;
            self.step();
        }
    }

    pub fn step(&mut self) {
        let h = STEP;
        self.t += h;
        for b in self.ball.iter_mut().chain(self.pins.iter_mut()).filter(|b| !b.asleep) {
            b.vel.y -= GRAVITY * h;
        }
        if let Some(b) = &mut self.ball {
            b.vel.z -= self.tilt * h;
        }
        self.find();
        self.solve();
        self.integrate(h);
    }

    fn body(&self, i: usize) -> &Body {
        if i == 0 { self.ball.as_ref().expect("solo hay contactos de la bola si hay bola") } else { &self.pins[i - 1] }
    }

    /// Busca todos los contactos de este paso.
    fn find(&mut self) {
        let mut touches = std::mem::take(&mut self.touches);
        touches.clear();
        let mut wake: Vec<usize> = vec![];
        if let Some(ball) = &self.ball {
            for (k, p) in self.pins.iter().enumerate() {
                let gap = p.pos - ball.pos;
                if gap.length_squared() > (ball.size.0 + 0.25).powi(2) {
                    continue;
                }
                let deep = |back: f32| {
                    let (c, foot, rot) = (ball.pos - ball.vel * back, p.foot() - p.vel * back, p.rot);
                    let (n, d) = pin_gap(rot.inverse() * (c - foot));
                    (rot * n, ball.size.0 - d)
                };
                let (mut n, depth) = deep(0.0);
                if depth <= 0.0 {
                    continue;
                }
                // A esta velocidad se ha metido unos milímetros: la normal buena es la de cuando
                // se tocaron.
                let u = -(ball.vel - p.vel).dot(n);
                if u > 0.5 {
                    n = deep((depth / u).min(STEP)).0;
                }
                let ra = -n * ball.size.0;
                self.knocks.extend((u > 0.35 && self.knocks.len() < 64).then_some(Knock { hit: Hit::BallPin, at: ball.pos + ra, speed: u }));
                touches.push(Touch::new(0, Some(k + 1), ra, ball.pos + ra - p.pos, n, depth));
                if p.asleep {
                    wake.push(k);
                }
            }
        }
        for i in 0..self.pins.len() {
            let a = &self.pins[i];
            for (j, b) in self.pins.iter().enumerate().skip(i + 1) {
                if a.asleep && b.asleep || (a.pos - b.pos).length_squared() > 0.20 {
                    continue;
                }
                let Some((n, depth, at)) = pins_touch(a, b) else { continue };
                let u = -(a.at(at - a.pos) - b.at(at - b.pos)).dot(n);
                // Apoyarse despacio en uno plantado no lo despierta.
                if a.asleep != b.asleep && u > 0.04 {
                    wake.push(if a.asleep { i } else { j });
                }
                self.knocks.extend((u > 0.5 && self.knocks.len() < 64).then_some(Knock { hit: Hit::PinPin, at, speed: u }));
                touches.push(Touch::new(i + 1, Some(j + 1), at - a.pos, at - b.pos, n, depth));
            }
        }
        for k in wake {
            (self.pins[k].asleep, self.pins[k].calm) = (false, 0.0);
        }
        self.find_solids(&mut touches);
        for t in &mut touches {
            let (a, b) = (self.body(t.a), t.b.map(|b| self.body(b)));
            let hard = |b: &Body| if b.asleep { 0.0 } else { b.give(t.rb, t.n) };
            t.kn = 1.0 / (if a.asleep { 0.0 } else { a.give(t.ra, t.n) } + b.map_or(0.0, hard)).max(1e-5);
            let v = (a.at(t.ra) - b.map_or(t.drift, |b| b.at(t.rb))).dot(t.n);
            // Por debajo de esto no rebota: se queda apoyado.
            t.target = if v < -0.22 { -v * t.target } else { 0.0 };
        }
        self.touches = touches;
    }

    fn find_solids(&mut self, touches: &mut Vec<Touch>) {
        let t = self.t;
        if let Some(ball) = &self.ball {
            let from = touches.len();
            let mut on: Vec<(usize, Vec3, f32)> = vec![];
            for (k, s) in self.solids.iter().enumerate() {
                let (c, r) = self.boxes[k];
                if r != f32::MAX && c.distance_squared(ball.pos) > (r + ball.size.0).powi(2) {
                    continue;
                }
                let (at, rot) = s.place(t);
                let (p, n, d) = s.nearest(at, rot, ball.pos);
                if d >= ball.size.0 {
                    continue;
                }
                let mut c = Touch::new(0, None, p - ball.pos, Vec3::ZERO, n, ball.size.0 - d);
                (c.grip, c.target) = (self.hold(s.kind, ball.pos.z), s.kind.bounce());
                c.drift = s.velocity(t, p);
                on.push((k, p, d));
                touches.push(c);
            }
            // El canto de una pieza tapada por la de al lado no existe: es la junta de dos tablas.
            let seam = |k: usize, p: Vec3, d: f32| on.iter().any(|&(o, _, e)| {
                let (at, rot) = self.solids[o].place(t);
                o != k && e < d - 1e-5 && self.solids[o].nearest(at, rot, p).2 < 1e-4
            });
            for (i, &(k, p, d)) in on.iter().enumerate().rev() {
                let c = &touches[from + i];
                let u = -(ball.at(c.ra) - c.drift).dot(c.n);
                if seam(k, p, d) {
                    touches.remove(from + i);
                } else if u > 0.35 && self.knocks.len() < 64 {
                    self.knocks.push(Knock { hit: Hit::BallSolid(k), at: p, speed: u });
                }
            }
        }
        for (i, b) in self.pins.iter().enumerate().filter(|(_, b)| !b.asleep) {
            let (foot, up) = (b.foot(), b.up());
            for (k, s) in self.solids.iter().enumerate() {
                let (c, r) = self.boxes[k];
                if r != f32::MAX && c.distance_squared(b.pos) > (r + 0.26).powi(2) {
                    continue;
                }
                let (at, rot) = s.place(t);
                let far = s.nearest(at, rot, b.pos).2;
                if far > 0.25 {
                    continue;
                }
                let mut add = |p: Vec3, n: Vec3, depth: f32| {
                    let mut c = Touch::new(i + 1, None, p - b.pos, Vec3::ZERO, n, depth);
                    (c.grip, c.target) = (if s.kind == Kind::Pit { 0.7 } else { 0.26 }, s.kind.bounce().min(0.4));
                    c.drift = s.velocity(t, p);
                    let u = -(b.at(c.ra) - c.drift).dot(n);
                    if u > 0.8 && self.knocks.len() < 64 {
                        self.knocks.push(Knock { hit: Hit::PinSolid(s.kind), at: p, speed: u });
                    }
                    touches.push(c);
                };
                for (y, r) in BEADS {
                    let (p, n, d) = s.nearest(at, rot, foot + up * y);
                    if d < r {
                        add(p, n, r - d);
                    }
                }
                // El borde de la base, desde su punto más bajo: es lo que lo tiene en pie.
                let low = (up * up.y - Vec3::Y).normalize_or(b.rot * Vec3::X);
                let side = up.cross(low);
                for d in [low, side, -low, -side] {
                    let p = foot + d * PIN_BASE;
                    let (_, n, d) = s.nearest(at, rot, p);
                    if d < 0.0 {
                        add(p, n, -d);
                    }
                }
            }
        }
    }

    /// Agarre de la bola según la pieza y, en la pista encerada, según por dónde vaya.
    fn hold(&self, kind: Kind, z: f32) -> f32 {
        match kind {
            Kind::Lane => 0.035 + (kind.grip() - 0.035) * ((-z - self.oil) / 1.5).clamp(0.0, 1.0),
            _ => kind.grip(),
        }
    }

    fn solve(&mut self) {
        let mut touches = std::mem::take(&mut self.touches);
        for _ in 0..ROUNDS {
            for c in &mut touches {
                let v = self.body(c.a).at(c.ra) - c.b.map_or(c.drift, |b| self.body(b).at(c.rb));
                let jn = (c.jn + (c.target - v.dot(c.n)) * c.kn).max(0.0);
                let mut j = c.n * (jn - c.jn);
                c.jn = jn;
                // Rozamiento: frena lo que resbala, hasta donde agarre.
                let slip = v - c.n * v.dot(c.n);
                let speed = slip.length();
                if speed > 1e-4 {
                    let dir = slip / speed;
                    let (a, b) = (self.body(c.a), c.b.map(|b| self.body(b)));
                    let k = if a.asleep { 0.0 } else { a.give(c.ra, dir) } + b.map_or(0.0, |b| if b.asleep { 0.0 } else { b.give(c.rb, dir) });
                    let jt = (c.jt - slip / k.max(1e-5)).clamp_length_max(c.grip * c.jn);
                    j += jt - c.jt;
                    c.jt = jt;
                }
                self.kick(c.a, c.ra, j);
                if let Some(b) = c.b {
                    self.kick(b, c.rb, -j);
                }
            }
        }
        // Lo que haya quedado metido sale sin ganar velocidad.
        for c in &touches {
            let out = (c.depth - 4e-4).max(0.0) * 0.35;
            let light = |b: &Body| if b.asleep { 0.0 } else { 1.0 / b.mass() };
            let (a, b) = (light(self.body(c.a)), c.b.map_or(0.0, |b| light(self.body(b))));
            if a + b > 0.0 {
                self.shift(c.a, c.n * out * a / (a + b));
                if let Some(k) = c.b {
                    self.shift(k, -c.n * out * b / (a + b));
                }
            }
        }
        self.touches = touches;
    }

    fn body_mut(&mut self, i: usize) -> Option<&mut Body> {
        if i == 0 { self.ball.as_mut() } else { self.pins.get_mut(i - 1) }.filter(|b| !b.asleep)
    }

    fn kick(&mut self, i: usize, r: Vec3, j: Vec3) {
        if let Some(b) = self.body_mut(i) {
            b.push(r, j);
        }
    }

    fn shift(&mut self, i: usize, d: Vec3) {
        if let Some(b) = self.body_mut(i) {
            b.pos += d;
        }
    }

    fn integrate(&mut self, h: f32) {
        let mut held = vec![false; self.pins.len() + 1];
        for c in &self.touches {
            held[c.a] = true;
            c.b.into_iter().for_each(|b| held[b] = true);
        }
        let deck = self.deck;
        for (i, b) in self.ball.iter_mut().map(|b| (0, b)).chain(self.pins.iter_mut().enumerate().map(|(i, p)| (i + 1, p))) {
            if b.asleep {
                continue;
            }
            let still = b.vel.length_squared() < 0.0036 && b.spin.length_squared() < 0.12;
            if b.pin {
                // Un bolo tumbado rueda poco: la madera y su forma lo paran.
                let lying = held[i] && b.up().y < 0.6;
                // Y uno que solo se tambalea acaba plantándose.
                let wobbling = held[i] && b.up().y > 0.985 && b.vel.length_squared() < 0.04 && b.spin.length_squared() < 1.0;
                let drag = if lying { 1.6 } else if wobbling { 7.0 } else { 0.12 };
                b.spin *= 1.0 - drag * h;
                b.vel *= 1.0 - drag * 0.4 * h;
                b.calm = if held[i] && still { b.calm + h } else { 0.0 };
                if b.calm > 0.2 {
                    (b.asleep, b.vel, b.spin) = (true, Vec3::ZERO, Vec3::ZERO);
                    if b.standing(deck) {
                        // Se queda bien plantado donde haya acabado.
                        let foot = b.foot();
                        let (yaw, _) = twist(b.rot);
                        b.rot = yaw;
                        b.pos = Vec3::new(foot.x, deck + PIN_CENTER, foot.z);
                    }
                    continue;
                }
            } else if held[0] {
                b.spin *= 1.0 - 0.05 * h;
            }
            b.vel = b.vel.clamp_length_max(16.0);
            b.spin = b.spin.clamp_length_max(120.0);
            b.pos += b.vel * h;
            b.rot = (Quat::from_scaled_axis(b.spin * h) * b.rot).normalize();
        }
    }
}

/// Giro alrededor de la vertical, y lo que queda.
fn twist(q: Quat) -> (Quat, Quat) {
    let yaw = Quat::from_xyzw(0.0, q.y, 0.0, q.w);
    let yaw = if yaw.length_squared() > 1e-6 { yaw.normalize() } else { Quat::IDENTITY };
    (yaw, q * yaw.inverse())
}

impl Touch {
    fn new(a: usize, b: Option<usize>, ra: Vec3, rb: Vec3, n: Vec3, depth: f32) -> Self {
        // Madera plastificada contra bola o contra otro bolo.
        let (bounce, grip) = if a == 0 { (0.62, 0.10) } else { (0.66, 0.14) };
        Self { a, b, ra, rb, n, depth, drift: Vec3::ZERO, target: bounce, grip, kn: 0.0, jn: 0.0, jt: Vec3::ZERO }
    }
}

/// Normal y distancia de un punto a la superficie de un bolo, en los ejes del bolo.
fn pin_gap(p: Vec3) -> (Vec3, f32) {
    let q = Vec2::new(p.y, (p.x * p.x + p.z * p.z).sqrt());
    let mut best = (f32::MAX, Vec2::X, false);
    for w in PROFILE.windows(2) {
        let (a, b) = (Vec2::from(w[0]), Vec2::from(w[1]));
        let ab = b - a;
        let s = a + ab * ((q - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
        let d = q.distance_squared(s);
        if d < best.0 {
            // Hacia fuera, recorriendo el perfil de abajo arriba.
            let out = Vec2::new(-ab.y, ab.x);
            let inside = (q - s).dot(out) < 0.0;
            best = (d, if d > 1e-10 && !inside { (q - s).normalize() } else { out.normalize() }, inside);
        }
    }
    let (d, n, inside) = best;
    let out = Vec3::new(p.x, 0.0, p.z).normalize_or(Vec3::X);
    (out * n.y + Vec3::Y * n.x, if inside { -d.sqrt() } else { d.sqrt() })
}

/// El contacto más profundo entre dos bolos: normal de `b` a `a`, profundidad y punto.
fn pins_touch(a: &Body, b: &Body) -> Option<(Vec3, f32, Vec3)> {
    let (fa, ua, fb) = (a.foot(), a.up(), b.foot());
    let back = Mat3::from_quat(b.rot.inverse());
    let mut best: Option<(Vec3, f32, Vec3)> = None;
    for (y, r) in BEADS {
        let c = fa + ua * y;
        let q = back * (c - fb);
        if q.x * q.x + q.z * q.z > (r + PIN_R).powi(2) || q.y < -r || q.y > PIN_H + r {
            continue;
        }
        let (n, d) = pin_gap(q);
        let depth = r - d;
        if depth > best.map_or(0.0, |b| b.1) {
            let n = b.rot * n;
            best = Some((n, depth, c - n * r));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sports::bowling::{lane, throw};

    fn alley() -> World {
        let mut w = World::new(throw::classic());
        w.rack(&lane::ten());
        w
    }

    /// Bolos que caen y sitio por el que la bola llega a ellos.
    fn roll(l: Launch) -> (usize, f32) {
        let mut w = alley();
        w.launch(l);
        let mut x = 0.0;
        for _ in 0..480 * 7 {
            w.step();
            let b = w.ball.unwrap();
            if b.pos.z > -lane::LANE + 0.2 {
                x = b.pos.x;
            }
        }
        (10 - w.standing(), x)
    }

    fn straight(x: f32) -> Launch {
        Launch { x, angle: 0.0, speed: 7.5, spin: 0.0 }
    }

    #[test]
    fn pins_stand_still_until_something_hits_them() {
        let mut w = alley();
        w.pins.iter_mut().for_each(|p| p.asleep = false);
        for _ in 0..480 * 3 {
            w.step();
        }
        assert_eq!(w.standing(), 10);
        assert!(w.pins.iter().all(|p| (Vec2::new(p.pos.x, p.pos.z) - p.spot).length() < 0.004));
    }

    /// Una bola con efecto al bolsillo tira muchos más que una lenta al centro, y el canalón, cero.
    #[test]
    fn the_pocket_beats_a_slow_ball_in_the_middle() {
        let mean = |l: fn(f32) -> Launch| (0..9).map(|k| roll(l(k as f32 / 4.0 - 1.0)).0).sum::<usize>() as f32 / 9.0;
        let pocket = mean(|k| { let p = throw::pocket(false); Launch { angle: p.angle + 0.0012 * k, ..p } });
        let slow = mean(|k| Launch { x: 0.03 * k, angle: 0.0, speed: 3.6, spin: 0.0 });
        assert!(pocket > 8.7, "{pocket}");
        assert!(slow < pocket - 1.0, "{slow} frente a {pocket}");
        for side in [-1.0, 1.0] {
            assert_eq!(roll(Launch { angle: 0.06 * side, ..straight(0.0) }).0, 0, "por el canalón no cae nada");
        }
    }

    #[test]
    fn spin_bends_the_ball_late_and_to_its_side() {
        let (left, none, right) = (roll(Launch { spin: -0.4, ..straight(0.0) }).1, roll(straight(0.0)).1, roll(Launch { spin: 0.4, ..straight(0.0) }).1);
        assert!(left < -0.15 && none.abs() < 1e-3 && right > 0.15, "{left} {none} {right}");
        // En la zona aceitada casi no se nota.
        let mut w = alley();
        w.launch(Launch { spin: 0.4, ..straight(0.0) });
        while w.ball.unwrap().pos.z > -9.0 {
            w.step();
        }
        assert!(w.ball.unwrap().pos.x < 0.35 * right);
        // Y despacio muerde más que deprisa.
        assert!(roll(Launch { spin: 0.3, speed: 5.5, ..straight(0.0) }).1 > roll(Launch { spin: 0.3, speed: 9.0, ..straight(0.0) }).1 + 0.05);
    }

    /// La misma tirada acaba igual, vaya el juego a los fotogramas que vaya.
    #[test]
    fn a_throw_can_be_repeated_at_any_frame_rate() {
        let run = |dt: f32| {
            let mut w = alley();
            w.launch(throw::pocket(true));
            while w.t < 6.0 {
                w.advance(dt);
            }
            (w.up(), w.pins.iter().map(|p| p.pos).collect::<Vec<_>>())
        };
        let (a, b, c) = (run(1.0 / 60.0), run(1.0 / 60.0), run(1.0 / 23.0));
        assert_eq!(a, b);
        assert_eq!(a.0, c.0);
    }

    #[test]
    fn a_hundred_pins_fall_like_an_avalanche() {
        let mut w = World::new(lane::hundred_solids());
        w.size = BIG;
        w.rack(&lane::hundred());
        assert_eq!(w.pins.len(), 100);
        w.launch(Launch { x: 0.0, angle: 0.003, speed: 7.9, spin: 0.0 });
        for _ in 0..480 * 8 {
            w.step();
            assert!(w.pins.iter().all(|p| p.pos.is_finite() && p.vel.length() < 17.0));
        }
        assert!(100 - w.standing() > 60, "{} en pie", w.standing());
    }

    #[test]
    fn a_ball_hits_what_moves() {
        let post = Solid::new(Kind::Bumper, Shape::Box(Vec3::new(0.3, 0.3, 0.05)), Vec3::new(0.0, 0.3, -6.0)).moving(Motion::Swing { way: Vec3::X * 0.2, rate: 1.0, phase: 0.0 });
        assert!((post.place(std::f32::consts::FRAC_PI_2).0.x - 0.2).abs() < 1e-4);
        let mut w = World::new(throw::classic().into_iter().chain([post]).collect());
        w.launch(straight(0.0));
        let mut hit = false;
        for _ in 0..480 {
            w.step();
            hit |= w.knocks.iter().any(|k| matches!(k.hit, Hit::BallSolid(i) if w.solids[i].kind == Kind::Bumper));
        }
        assert!(hit);
    }
}
