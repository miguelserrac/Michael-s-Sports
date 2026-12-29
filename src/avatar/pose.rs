//! Una postura y cómo se convierte en giros de huesos.
//!
//! La postura no guarda ángulos de codos y rodillas, sino **dónde están** las manos y los pies y
//! hacia dónde apunta lo que se agarra; los codos y las rodillas los calcula `solve` (IK de dos
//! huesos). Así un pie apoyado no patina, dos manos agarran de verdad el mismo palo y ninguna
//! articulación se rompe.
//!
//! Todo está en unidades del avatar sin escalar (mide 1,8), con los pies en `y = 0` y mirando
//! hacia `+Z`. Su izquierda es `+X`: `LEFT` es el índice 0 y `RIGHT` el 1.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::build::{HIP, NECK, THIGH, UPPER_ARM};
use super::rig::*;

pub const LEFT: usize = 0;
pub const RIGHT: usize = 1;

/// De la cadera a la línea de los hombros.
pub const CHEST_UP: f32 = 1.112 - HIP;
const FOREARM: f32 = WRIST_AT - UPPER_ARM;
const SHIN: f32 = ANKLE_AT - THIGH;
/// Altura del tobillo y dónde está la almohadilla del pie, con el pie en el suelo.
const ANKLE_UP: f32 = HIP - ANKLE_AT;
const BALL: f32 = 0.085;
/// De la muñeca al centro del puño: hacia la palma y hacia los dedos.
const PALM: f32 = 0.034;
const FIST: f32 = 0.066;
/// Lo más que se cruza un mango en la mano.
const SLIP: f32 = 0.70;

pub fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Signo de `X` de cada lado.
pub fn side(i: usize) -> f32 {
    if i == LEFT { 1.0 } else { -1.0 }
}

/// Cabeceo (hacia delante), giro (hacia su izquierda) y ladeo (hacia su derecha).
pub fn euler(a: Vec3) -> Quat {
    Quat::from_euler(EulerRot::YXZ, a.y, a.x, a.z)
}

const FIELDS: usize = 23;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Cadera respecto a su sitio de pie: `y` negativa agacha.
    pub root: Vec3,
    /// Giro de todo el cuerpo alrededor de la cadera: volteretas, tumbado, caída libre.
    pub body: Vec3,
    /// Giros de cadera, tronco y cabeza, cada uno sobre el anterior.
    pub hips: Vec3,
    pub chest: Vec3,
    pub head: Vec3,
    /// Centro de cada puño respecto al punto medio de los hombros, girando con el tronco.
    pub hands: [Vec3; 2],
    /// Hacia dónde sale el codo.
    pub elbows: [Vec3; 2],
    /// Hacia dónde apunta lo que se agarra (el lado del pulgar).
    pub tools: [Vec3; 2],
    /// Hacia dónde mira la palma. Cerca de cero, la muñeca elige lo más cómodo.
    pub palms: [Vec3; 2],
    /// Punto del suelo que pisa cada pie, y su cabeceo (talón arriba), giro y ladeo.
    pub feet: [Vec3; 2],
    pub toes: [Vec3; 2],
    /// Lo que se desvía la rodilla de donde apunta el pie.
    pub knees: [Vec3; 2],
    /// Dedos y pulgar cerrados, de 0 a 1.
    pub curl: [Vec3; 2],
    /// La mano izquierda agarra lo mismo que la derecha: peso y a qué distancia de ella.
    pub link: Vec3,
    /// Estirado (más de 1) o encogido.
    pub squash: Vec3,
}

impl Default for Pose {
    fn default() -> Self {
        Self::stand()
    }
}

impl Pose {
    pub const ZERO: Pose = Pose {
        root: Vec3::ZERO, body: Vec3::ZERO, hips: Vec3::ZERO, chest: Vec3::ZERO, head: Vec3::ZERO, hands: [Vec3::ZERO; 2], elbows: [Vec3::ZERO; 2], tools: [Vec3::ZERO; 2],
        palms: [Vec3::ZERO; 2], feet: [Vec3::ZERO; 2], toes: [Vec3::ZERO; 2], knees: [Vec3::ZERO; 2], curl: [Vec3::ZERO; 2], link: Vec3::ZERO, squash: Vec3::ZERO,
    };

    /// De pie, con los brazos sueltos.
    pub fn stand() -> Self {
        Self {
            root: v(0.0, -0.012, 0.0),
            hands: [v(0.245, -0.435, 0.055), v(-0.245, -0.435, 0.055)],
            elbows: [v(0.45, 0.0, -1.0), v(-0.45, 0.0, -1.0)],
            tools: [v(-0.25, -0.25, 1.0), v(0.25, -0.25, 1.0)],
            palms: [v(-1.0, 0.0, -0.2), v(1.0, 0.0, -0.2)],
            feet: [v(0.105, 0.0, 0.0), v(-0.105, 0.0, 0.0)],
            toes: [v(0.0, 0.16, 0.0), v(0.0, -0.16, 0.0)],
            curl: [v(0.30, 0.15, 0.0); 2],
            squash: v(1.0, 0.0, 0.0),
            ..Self::ZERO
        }
    }

    pub fn array(&self) -> [Vec3; FIELDS] {
        let [a, b, c, d, e, f, g, h] = [self.hands, self.elbows, self.tools, self.palms, self.feet, self.toes, self.knees, self.curl];
        [
            self.root, self.body, self.hips, self.chest, self.head, a[0], a[1], b[0], b[1], c[0], c[1], d[0], d[1], e[0], e[1], f[0], f[1], g[0], g[1], h[0], h[1], self.link, self.squash,
        ]
    }

    pub fn from_array(a: [Vec3; FIELDS]) -> Self {
        let two = |i: usize| [a[i], a[i + 1]];
        Self {
            root: a[0], body: a[1], hips: a[2], chest: a[3], head: a[4], hands: two(5), elbows: two(7), tools: two(9), palms: two(11), feet: two(13), toes: two(15), knees: two(17), curl: two(19),
            link: a[21], squash: a[22],
        }
    }

    pub fn zip(&self, o: &Pose, f: impl Fn(Vec3, Vec3) -> Vec3) -> Pose {
        let (a, b) = (self.array(), o.array());
        Self::from_array(std::array::from_fn(|i| f(a[i], b[i])))
    }

    pub fn lerp(&self, o: &Pose, k: f32) -> Pose {
        self.zip(o, |a, b| a + (b - a) * k)
    }

    pub fn is_finite(&self) -> bool {
        self.array().iter().all(|v| v.is_finite())
    }

    /// La mayor diferencia entre dos posturas.
    pub fn gap(&self, o: &Pose) -> f32 {
        self.array().iter().zip(o.array()).map(|(a, b)| (*a - b).length()).fold(0.0, f32::max)
    }

    /// La misma postura para el otro lado.
    pub fn mirror(&self) -> Pose {
        // Las posiciones cambian de signo en X; los giros, en guiñada y ladeo.
        let (p, r) = (v(-1.0, 1.0, 1.0), v(1.0, -1.0, -1.0));
        let swap = |a: [Vec3; 2], k: Vec3| [a[1] * k, a[0] * k];
        Pose {
            root: self.root * p, body: self.body * r, hips: self.hips * r, chest: self.chest * r, head: self.head * r,
            hands: swap(self.hands, p), elbows: swap(self.elbows, p), tools: swap(self.tools, p), palms: swap(self.palms, p),
            feet: swap(self.feet, p), toes: swap(self.toes, r), knees: swap(self.knees, p), curl: swap(self.curl, Vec3::ONE),
            link: self.link, squash: self.squash,
        }
    }

    // ------------------------------------------------------------ Para componer posturas

    pub fn root(mut self, x: f32, y: f32, z: f32) -> Self {
        self.root = v(x, y, z);
        self
    }

    pub fn body(mut self, x: f32, y: f32, z: f32) -> Self {
        self.body = v(x, y, z);
        self
    }

    pub fn hips(mut self, x: f32, y: f32, z: f32) -> Self {
        self.hips = v(x, y, z);
        self
    }

    pub fn chest(mut self, x: f32, y: f32, z: f32) -> Self {
        self.chest = v(x, y, z);
        self
    }

    pub fn head(mut self, x: f32, y: f32, z: f32) -> Self {
        self.head = v(x, y, z);
        self
    }

    /// Mano `i` en un punto del espacio del avatar (no del tronco), con la cadera y el tronco ya
    /// colocados. `tool` también va en ese espacio.
    pub fn hand(mut self, i: usize, at: Vec3, tool: Vec3) -> Self {
        let m = self.shoulders();
        self.hands[i] = m.rotation.inverse() * (at - m.translation);
        self.tools[i] = m.rotation.inverse() * tool.normalize_or(Vec3::Z);
        self.palms[i] = Vec3::ZERO;
        if i == LEFT {
            // Va por su cuenta, aunque la postura de partida agarre a dos manos.
            self.link.x = 0.0;
        }
        self
    }

    /// Hacia dónde mira la palma, en el espacio del avatar.
    pub fn palm(mut self, i: usize, to: Vec3) -> Self {
        self.palms[i] = self.shoulders().rotation.inverse() * to.normalize_or(Vec3::Y);
        self
    }

    pub fn elbow(mut self, i: usize, x: f32, y: f32, z: f32) -> Self {
        self.elbows[i] = v(x, y, z);
        self
    }

    /// La mano derecha y lo que lleva.
    pub fn r(self, at: [f32; 3], tool: [f32; 3]) -> Self {
        self.hand(RIGHT, at.into(), tool.into())
    }

    pub fn l(self, at: [f32; 3], tool: [f32; 3]) -> Self {
        self.hand(LEFT, at.into(), tool.into())
    }

    pub fn rp(self, x: f32, y: f32, z: f32) -> Self {
        self.palm(RIGHT, v(x, y, z))
    }

    pub fn lp(self, x: f32, y: f32, z: f32) -> Self {
        self.palm(LEFT, v(x, y, z))
    }

    /// Pie `i`: dónde pisa y su giro (talón, punta hacia dentro o fuera y ladeo).
    pub fn foot(mut self, i: usize, at: [f32; 3], turn: [f32; 3]) -> Self {
        (self.feet[i], self.toes[i]) = (at.into(), turn.into());
        self
    }

    pub fn knee(mut self, i: usize, x: f32, y: f32, z: f32) -> Self {
        self.knees[i] = v(x, y, z);
        self
    }

    /// Los pies abiertos `w` y uno por delante del otro `d` (positivo, el izquierdo).
    pub fn stance(self, w: f32, d: f32) -> Self {
        self.foot(LEFT, [w, 0.0, d], [0.0, 0.25, 0.0]).foot(RIGHT, [-w, 0.0, -d], [0.0, -0.25, 0.0])
    }

    /// Dedos cerrados: izquierda y derecha.
    pub fn grip(mut self, l: f32, r: f32) -> Self {
        self.curl = [v(l, l, 0.0), v(r, r, 0.0)];
        self
    }

    /// La izquierda agarra la misma pieza, `d` más allá que la derecha.
    pub fn both(mut self, w: f32, d: f32) -> Self {
        self.link = v(w, d, 0.0);
        self
    }

    pub fn squash(mut self, s: f32) -> Self {
        self.squash.x = s;
        self
    }

    /// Las piernas (y la altura de la cadera) de otra postura.
    pub fn legs_of(mut self, o: &Pose, k: f32) -> Self {
        for i in 0..2 {
            self.feet[i] = self.feet[i].lerp(o.feet[i], k);
            self.toes[i] = self.toes[i].lerp(o.toes[i], k);
            self.knees[i] = self.knees[i].lerp(o.knees[i], k);
        }
        self.root = self.root.lerp(o.root, k);
        self
    }

    // ------------------------------------------------------------ Dónde está cada cosa

    /// Marco de los hombros en el espacio del avatar.
    pub fn shoulders(&self) -> Transform {
        let q = euler(self.body) * euler(self.hips) * euler(self.chest);
        Transform::from_translation(v(0.0, HIP, 0.0) + self.root + q * (Vec3::Y * CHEST_UP)).with_rotation(q)
    }
}

/// Postura ya convertida en giros.
#[derive(Clone, Copy, Debug)]
pub struct Solved {
    /// Giro de cada hueso respecto al que lo sostiene. El de `BODY` va en `body`.
    pub turns: [Quat; BONES],
    /// Los hombros suben y se adelantan un poco al estirar el brazo.
    pub shrug: [Vec3; 2],
    pub body: Transform,
    /// Puños y pies en el espacio del avatar, sin escalar: `+Z` hacia donde apunta la pieza (el
    /// pulgar) y la palma hacia ∓X, en la mano izquierda y en la derecha.
    pub grips: [Transform; 2],
    pub soles: [Transform; 2],
    /// Lo que gira la pieza dentro del puño cuando la muñeca no da más: el mango queda en diagonal.
    pub slips: [Quat; 2],
    /// Lo que hubo que forzar una muñeca, en radianes: sirve para afinar los movimientos.
    pub strain: [f32; 2],
    pub memory: Memory,
}

fn arc(a: Vec3, b: Vec3) -> Quat {
    Quat::from_rotation_arc(a, b)
}

/// Cómo quedaron los brazos en el fotograma anterior. Una muñeca y un codo tienen dos salidas para
/// casi todo; recordar la última evita que cambien de una a otra de golpe.
#[derive(Clone, Copy, Debug)]
pub struct Memory {
    pub hands: [Quat; 2],
    pub elbows: [Vec3; 2],
}

/// Gira `from` alrededor de `axis` hacia `to`, sin pasarse de rápido.
fn follow(from: Vec3, to: Vec3, axis: Vec3, dt: f32) -> Vec3 {
    let from = (from - axis * from.dot(axis)).normalize_or(to);
    let angle = from.cross(to).dot(axis).atan2(from.dot(to));
    Quat::from_axis_angle(axis, (angle * (1.0 - (-24.0 * dt).exp())).clamp(-22.0 * dt, 22.0 * dt)) * from
}

/// Articulación de dos huesos: dirección del primero y del segundo para llegar a `d`.
fn two_bone(d: Vec3, a: f32, b: f32, pole: Vec3, last: Option<(Vec3, f32)>) -> (Vec3, Vec3, Vec3) {
    let len = d.length().clamp((a - b).abs() + 0.07, a + b - 0.0015);
    let dir = d.normalize_or(Vec3::NEG_Y);
    let along = (a * a - b * b + len * len) / (2.0 * len);
    let out = (a * a - along * along).max(0.0).sqrt();
    let mut perp = (pole - dir * pole.dot(dir)).normalize_or(dir.any_orthonormal_vector());
    if let Some((last, dt)) = last {
        perp = follow(last, perp, dir, dt);
    }
    let joint = dir * along + perp * out;
    (joint / a, (dir * len - joint) / b, perp)
}

/// Giro alrededor del eje Y que lleva dentro una rotación.
fn twist(q: Quat) -> f32 {
    let q = if q.w < 0.0 { -q } else { q };
    2.0 * q.y.atan2(q.w)
}

fn soften(q: Quat, most: f32) -> Quat {
    let q = if q.w < 0.0 { -q } else { q };
    let (axis, angle) = q.to_axis_angle();
    Quat::from_axis_angle(axis, angle.min(most))
}

/// Una muñeca no se dobla más de unos 75 grados: lo que falte se lo ahorra la mano.
fn ease_wrist(turn: Quat, forearm: Vec3) -> (Quat, f32) {
    let fingers = turn * Vec3::NEG_Y;
    let over = (fingers.angle_between(forearm) - 1.30).max(0.0);
    let axis = fingers.cross(forearm).normalize_or(turn * Vec3::Z);
    (Quat::from_axis_angle(axis, over) * turn, over)
}

/// Orientación de una mano: `+Z` hacia la pieza y la palma hacia `palm`. Sin palma, la que menos
/// doble la muñeca para un antebrazo que viene por `forearm`.
fn hand_turn(i: usize, tool: Vec3, palm: Vec3, forearm: Vec3) -> Quat {
    let z = tool.normalize_or(Vec3::Z);
    let flat = |a: Vec3| a - z * a.dot(z);
    let y = -flat(forearm);
    // Cuanto más de punta va el antebrazo con la pieza, menos dice sobre la palma.
    let easy = y.cross(z).normalize_or(z.any_orthonormal_vector());
    let x = flat(-side(i) * palm) + easy * (1.0 - palm.length()).clamp(0.02, 1.0);
    let x = x.normalize_or(easy);
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
}

/// Cuánto gira el paño de una falda para que la pierna no lo atraviese: se deja llevar un
/// poco y, cuando el muslo llega a la tela, la empuja.
pub fn swing(leg: f32) -> [f32; 2] {
    let push = |x: f32| (x - 0.34).max(x * 0.28);
    let (front, back) = (leg.max(0.0), (-leg).max(0.0));
    // Al sentarse, el paño de atrás también se va hacia delante.
    [push(front) - 0.30 * back, (0.28 * front + 1.25 * (front - 0.75).max(0.0)).min(front * 0.95) - push(back)]
}

/// Los pies en el suelo mandan: si no llegan, baja la cadera.
fn settle(p: &Pose, bones: &Bones) -> Vec3 {
    let mut root = p.root;
    // En el aire o tumbado, el suelo no manda.
    let upright = 1.0 - smooth(0.05, 0.40, p.body.x.abs() + p.body.z.abs());
    let hips = euler(p.body) * euler(p.hips);
    for _ in 0..2 {
        let mut drop = 0.0f32;
        for i in 0..2 {
            let low = upright * (1.0 - smooth(0.03, 0.09, p.feet[i].y.abs()));
            let hip = v(0.0, HIP, 0.0) + root + hips * (bones.hip * v(side(i), 0.0, 1.0)).with_y(0.0);
            let ankle = ankle(p, i);
            let flat = (hip - ankle).xz().length().min(ANKLE_AT - 0.02);
            let reach = ((ANKLE_AT - 0.003).powi(2) - flat * flat).sqrt();
            drop = drop.max((hip.y - ankle.y - reach) * low);
        }
        root.y -= drop.min(0.4);
    }
    root
}

fn foot_turn(p: &Pose, i: usize) -> Quat {
    euler(p.toes[i])
}

/// Tobillo, en el espacio del avatar antes de `body`. Al levantar el talón, el pie gira sobre la
/// almohadilla; al levantar la punta, sobre el talón.
fn ankle(p: &Pose, i: usize) -> Vec3 {
    let pivot = Vec3::Z * if p.toes[i].x > 0.0 { BALL } else { -0.05 };
    let yaw = Quat::from_rotation_y(p.toes[i].y);
    p.feet[i] + yaw * pivot + foot_turn(p, i) * (Vec3::Y * ANKLE_UP - pivot)
}

/// `last`: cómo estaban los brazos y cuánto hace.
pub fn solve(p: &Pose, bones: &Bones, skirt: bool, last: Option<(Memory, f32)>) -> Solved {
    let mut s = settled(p, bones, skirt, last);
    if last.is_none() {
        // La primera vez, hasta que codos y muñecas encuentren su sitio.
        for _ in 0..60 {
            s = settled(p, bones, skirt, Some((s.memory, 0.012)));
        }
    }
    s
}

fn settled(p: &Pose, bones: &Bones, skirt: bool, last: Option<(Memory, f32)>) -> Solved {
    let mut turns = [Quat::IDENTITY; BONES];
    let root = settle(p, bones);
    let (whole, hips, chest) = (euler(p.body), euler(p.hips), euler(p.chest));
    let pelvis = v(0.0, HIP, 0.0) + root;
    let body_q = whole * hips;
    let body = Transform::from_translation(pelvis - body_q * (Vec3::Y * HIP)).with_rotation(body_q);
    turns[TORSO] = chest;
    turns[NECK_BONE] = euler(p.head);

    // ---------------------------------------------------------------- Brazos
    let frame = Transform::from_translation(pelvis + body_q * chest * (Vec3::Y * CHEST_UP)).with_rotation(body_q * chest);
    let mut out = Solved { turns, shrug: [Vec3::ZERO; 2], body, grips: [Transform::IDENTITY; 2], soles: [Transform::IDENTITY; 2], slips: [Quat::IDENTITY; 2], strain: [0.0; 2], memory: Memory { hands: [Quat::IDENTITY; 2], elbows: [Vec3::NEG_Z; 2] } };
    let mut right = Transform::IDENTITY;
    for i in [RIGHT, LEFT] {
        let s = side(i);
        let mut grip = p.hands[i];
        let (mut tool, mut palm, mut pole) = (p.tools[i], p.palms[i], p.elbows[i]);
        if i == LEFT && p.link.x > 0.0 {
            // Agarra lo mismo que la derecha.
            let axis = right.rotation * Vec3::Z;
            grip = grip.lerp(right.translation + axis * p.link.y, p.link.x);
            tool = tool.lerp(axis, p.link.x);
            palm *= 1.0 - p.link.x;
            pole = pole.lerp(v(0.9, -0.7, -0.3), p.link.x * 0.5);
        }
        if skirt && grip.y < -0.26 && grip.z.abs() < 0.22 {
            // Brazos caídos: que las manos no se metan en la falda.
            let low = ((-0.26 - grip.y) / 0.12).clamp(0.0, 1.0) * (1.0 - grip.z.abs() / 0.22);
            grip.x = s * (grip.x * s).max((bones.shoulder.x + 0.15) * low);
        }
        grip = outside(grip);
        // El hombro acompaña: sube con el brazo en alto y se adelanta al estirarlo.
        let joint = bones.shoulder.with_y(0.0) * v(s, 1.0, 1.0);
        let up = smooth(-0.05, 0.40, grip.y);
        let far = (grip - joint).length();
        let shrug = v(-s * 0.030 * up, 0.045 * up, 0.0) + (grip - joint).with_y(0.0).normalize_or(Vec3::ZERO) * 0.035 * smooth(0.36, 0.50, far);
        let joint = joint + shrug;
        let mut wrist = grip;
        let mut turn = Quat::IDENTITY;
        let turn_of = |palm: Vec3, lower: Vec3| hand_turn(i, tool, palm, lower);
        let (mut upper, mut lower, mut out_to) = (Vec3::NEG_Y, Vec3::NEG_Y, Vec3::NEG_Z);
        let (mut wanted, mut strain) = (turn, 0.0);
        for k in 0..6 {
            (upper, lower, out_to) = two_bone(wrist - joint, UPPER_ARM, FOREARM, pole, last.map(|(m, dt)| (m.elbows[i], dt)));
            // Si la palma pedida dobla demasiado la muñeca, cede hacia lo cómodo.
            let bent = (turn_of(palm, lower) * Vec3::NEG_Y).angle_between(lower);
            turn = turn_of(palm * (1.0 - 0.9 * smooth(0.8, 2.3, bent)), lower);
            if let Some((m, dt)) = last {
                // La pieza va donde se pide; el giro alrededor de ella, con calma.
                let z = turn * Vec3::Z;
                let x = follow(arc(m.hands[i] * Vec3::Z, z) * m.hands[i] * Vec3::X, turn * Vec3::X, z, dt);
                turn = Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z));
            }
            wanted = turn;
            (turn, strain) = ease_wrist(turn, lower);
            // A medias: la muñeca y el antebrazo dependen el uno del otro y podrían no ponerse de acuerdo.
            wrist = wrist.lerp(grip - turn * v(-s * PALM, -FIST, 0.0), if k == 0 { 1.0 } else { 0.5 });
        }
        let rest = Quat::from_rotation_z(s * ARM_REST);
        let arm = arc(rest * Vec3::NEG_Y, upper) * rest;
        let bend = arc(Vec3::NEG_Y, arm.inverse() * lower);
        let round = twist((arm * bend).inverse() * turn);
        // El giro del antebrazo se reparte: un poco el brazo, casi todo la muñeca.
        let share = round * 0.2;
        let bent = Quat::from_rotation_y(-share);
        let elbow = bent * bend * Quat::from_rotation_y(round);
        let arm = arm * Quat::from_rotation_y(share);
        let hand = (arm * elbow).inverse() * turn;
        let half = |q: Quat| Quat::IDENTITY.slerp(q * rest.inverse(), 0.5) * rest;
        out.turns[ARM + i] = arm;
        out.turns[HALF_ARM + i] = half(arm);
        out.turns[ELBOW + i] = elbow;
        out.turns[HALF_ELBOW + i] = bent * Quat::IDENTITY.slerp(bend, 0.5) * Quat::from_rotation_y(share + (round - share) * 0.5);
        out.turns[WRIST + i] = hand;
        let curl = p.curl[i];
        out.turns[KNUCKLE + i] = Quat::from_rotation_z(-s * 1.35 * curl.x);
        out.turns[TIP + i] = Quat::from_rotation_z(-s * 1.65 * curl.x);
        out.turns[THUMB + i] = Quat::from_rotation_z(-s * 0.95 * curl.y) * Quat::from_rotation_x(0.35 * curl.y);
        out.shrug[i] = shrug;
        // Lo que no da la muñeca lo da el mango, cruzado en la mano.
        let slip = soften(turn.inverse() * wanted, SLIP);
        out.slips[i] = slip;
        out.strain[i] = (strain - SLIP).max(0.0);
        (out.memory.hands[i], out.memory.elbows[i]) = (wanted, out_to);
        // Dónde ha acabado el puño de verdad.
        let q = arm * elbow * hand;
        let w = joint + upper * UPPER_ARM + lower * FOREARM;
        let own = Transform::from_translation(w + q * v(-s * PALM, -FIST, 0.0)).with_rotation(q * slip);
        if i == RIGHT {
            right = own;
        }
        out.grips[i] = frame * own;
    }

    // ---------------------------------------------------------------- Piernas
    for i in 0..2 {
        let s = side(i);
        let hip = bones.hip.with_y(0.0) * v(s, 1.0, 1.0);
        let back = hips.inverse();
        let foot_q = back * foot_turn(p, i);
        let to = back * (ankle(p, i) - pelvis) - hip;
        let front = back * (Quat::from_rotation_y(p.toes[i].y * 0.75) * Vec3::Z + v(s * 0.10, 0.0, 0.0) + p.knees[i]);
        let (thigh, shin, _) = two_bone(to, THIGH, SHIN, front, None);
        let rest = Quat::from_rotation_z(s * LEG_REST);
        let leg = arc(rest * Vec3::NEG_Y, thigh) * rest;
        let bend = arc(Vec3::NEG_Y, leg.inverse() * shin);
        let round = twist((leg * bend).inverse() * foot_q).clamp(-1.3, 1.3);
        let knee = bend * Quat::from_rotation_y(round * 0.85);
        out.turns[LEG + i] = leg;
        out.turns[HALF_LEG + i] = Quat::IDENTITY.slerp(leg * rest.inverse(), 0.5) * rest;
        out.turns[KNEE + i] = knee;
        out.turns[HALF_KNEE + i] = Quat::IDENTITY.slerp(bend, 0.5) * Quat::from_rotation_y(round * 0.42);
        out.turns[FOOT + i] = soften((leg * knee).inverse() * foot_q, 1.15);
        let sole = hip + thigh * THIGH + shin * SHIN + foot_q * v(0.0, -ANKLE_UP, 0.0);
        out.soles[i] = Transform::from_translation(pelvis + body_q * sole).with_rotation(body_q * foot_q);
        if skirt {
            let forward = thigh.z.atan2(-thigh.y.min(-0.05));
            let [a, b] = swing(forward);
            let open = (thigh.x * s).asin();
            let wide = (open - 0.24).max(open * 0.25);
            for (k, x) in [(0, a), (2, b)] {
                out.turns[SKIRT + k + i] = Quat::from_rotation_z(s * wide) * Quat::from_rotation_x(-x);
            }
        }
    }
    out
}

/// Saca una mano del tronco si ha quedado dentro.
fn outside(p: Vec3) -> Vec3 {
    let (rx, rz) = (0.215, 0.175);
    let deep = smooth(-0.42, -0.36, p.y) * (1.0 - smooth(0.02, 0.09, p.y));
    let r = Vec2::new(p.x / rx, p.z / rz);
    let k = r.length();
    if deep <= 0.0 || k >= 1.0 {
        return p;
    }
    let out = if k < 1e-3 { Vec2::Y } else { r / k };
    p.lerp(v(out.x * rx, p.y, out.y * rz), deep)
}

/// Curva que pasa por posturas clave `(instante, postura)`: sale y llega con suavidad y no hace
/// falta que estén a la misma distancia.
pub fn along(keys: &[(f32, Pose)], t: f32) -> Pose {
    let n = keys.len() - 1;
    let i = keys[1..n].iter().take_while(|k| k.0 <= t).count();
    let ((t1, p1), (t2, p2)) = (&keys[i], &keys[i + 1]);
    let w = (t2 - t1).max(1e-4);
    let x = ((t - t1) / w).clamp(0.0, 1.0);
    let (x2, x3) = (x * x, x * x * x);
    let h = [2.0 * x3 - 3.0 * x2 + 1.0, x3 - 2.0 * x2 + x, 3.0 * x2 - 2.0 * x3, x3 - x2];
    let slope = |a: usize, b: usize, c: usize| -> Pose {
        // Pendiente media de los dos lados, sin pasarse del más lento.
        let (d1, d2) = (keys[b].0 - keys[a].0, keys[c].0 - keys[b].0);
        let (pa, pb, pc) = (keys[a].1.array(), keys[b].1.array(), keys[c].1.array());
        Pose::from_array(std::array::from_fn(|k| {
            let (s1, s2) = ((pb[k] - pa[k]) / d1.max(1e-4), (pc[k] - pb[k]) / d2.max(1e-4));
            let one = |a: f32, b: f32| if a * b <= 0.0 { 0.0 } else { (0.5 * (a + b)).clamp(-3.0 * a.abs().min(b.abs()), 3.0 * a.abs().min(b.abs())) };
            v(one(s1.x, s2.x), one(s1.y, s2.y), one(s1.z, s2.z))
        }))
    };
    let m1 = if i > 0 { slope(i - 1, i, i + 1) } else { Pose::ZERO };
    let m2 = if i + 2 <= n { slope(i, i + 1, i + 2) } else { Pose::ZERO };
    let (a, b, c, d) = (p1.array(), m1.array(), p2.array(), m2.array());
    Pose::from_array(std::array::from_fn(|k| a[k] * h[0] + b[k] * (h[1] * w) + c[k] * h[2] + d[k] * (h[3] * w)))
}

/// Deja un giro entre −π y π.
pub fn unwind(a: Vec3) -> Vec3 {
    a.map(|x| x - (x / (2.0 * PI)).round() * 2.0 * PI)
}

/// Cabeza de un avatar respecto a los hombros: sirve para mirar a un punto.
pub fn eyes_up() -> Vec3 {
    Vec3::Y * (NECK - CHEST_UP + 0.28)
}
