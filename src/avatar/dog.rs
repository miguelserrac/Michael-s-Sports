//! Kiko, el perro de la isla: un cachorro grandote de color canela con una oreja oscura y pañuelo
//! turquesa. Corre, salta a por el disco, se sienta y menea el rabo.
//!
//! ```ignore
//! let kiko = dog::spawn(kit, Transform::from_xyz(0.0, 0.0, -3.0));   // mira hacia +Z
//!
//! // Moverlo es mover su `Transform`: al paso, al trote o al galope según lo deprisa que vaya.
//! t.translation += velocity * dt;
//! // Saltar: `leap` va de 0 (se agacha) a 1 (ha caído); el arco lo pone quien mueve el `Transform`.
//! d.leap = Some(k);
//! d.open = 1.0;                          // abre la boca, y al cerrarla…
//! kit.commands.entity(disc).insert((ChildOf(d.mouth), Transform::IDENTITY));   // …lo lleva puesto
//! d.play(Trick::Sit);                    // sentado; también Stand, Bow, Lie y Shake
//! d.look = Some(disc_position);          // lo sigue con la cabeza
//! d.joy = 1.0;                           // rabo a mil; 0, quieto
//! ```

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::geo::*;
use crate::kit::Kit;
use crate::textures::Tex;

/// Lo que hace cuando no corre ni salta.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Trick {
    #[default]
    Stand,
    Sit,
    /// Pecho abajo y culo arriba: «¡venga, lánzalo!».
    Bow,
    Lie,
    /// Se sacude el agua.
    Shake,
}

#[derive(Component)]
pub struct Dog {
    /// Va aquí lo que lleve en la boca, con +Y hacia arriba.
    pub mouth: Entity,
    /// Progreso del salto, de 0 a 1.
    pub leap: Option<f32>,
    /// Boca abierta, de 0 a 1.
    pub open: f32,
    /// Alegría, de 0 a 1: lo que menea el rabo.
    pub joy: f32,
    /// Punto del mundo que mira.
    pub look: Option<Vec3>,
    trick: Trick,
    parts: Parts,
    now: Stance,
    /// Zancada, de 0 a 1, y velocidad suavizada.
    stride: f32,
    speed: f32,
    before: Option<Vec3>,
    gaze: Vec2,
    /// Orejas: inclinación y su velocidad.
    flop: Vec2,
    wag: f32,
    t: f32,
}

impl Dog {
    pub fn play(&mut self, trick: Trick) {
        self.trick = trick;
    }

    /// Metros por segundo a los que va.
    pub fn pace(&self) -> f32 {
        self.speed
    }
}

struct Parts {
    body: Entity,
    head: Entity,
    jaw: Entity,
    ears: [Entity; 2],
    tail: [Entity; 2],
    /// Cada pata, caña de arriba y de abajo: delante izquierda y derecha, detrás izquierda y derecha.
    legs: [[Entity; 2]; 4],
}

/// Altura del lomo en reposo, y dónde nacen las patas respecto a él.
const BACK: f32 = 0.50;
const HIPS: [Vec3; 4] = [Vec3::new(0.095, -0.06, 0.225), Vec3::new(-0.095, -0.06, 0.225), Vec3::new(0.100, -0.04, -0.265), Vec3::new(-0.100, -0.04, -0.265)];
/// Largo de las dos cañas; el pie mide 0,04 de alto.
const BONES: [f32; 2] = [0.215, 0.215];
const PAW: f32 = 0.040;
const NECK: Vec3 = Vec3::new(0.0, 0.130, 0.300);
const TAIL: Vec3 = Vec3::new(0.0, 0.085, -0.345);

/// Postura: dónde está el cuerpo y las cuatro patas, en el marco del perro.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stance {
    y: f32,
    z: f32,
    /// Cabeceo (positivo, morro arriba) y balanceo.
    pitch: f32,
    roll: f32,
    feet: [Vec3; 4],
    /// Cabeza respecto al cuerpo: positivo, arriba.
    nod: f32,
    tail: f32,
}

fn rest() -> Stance {
    Stance { y: BACK, z: 0.0, pitch: 0.0, roll: 0.0, feet: HIPS.map(|h| Vec3::new(h.x, PAW, h.z + if h.z < 0.0 { -0.03 } else { 0.01 })), nod: 0.0, tail: 0.7 }
}

fn stay(trick: Trick, t: f32) -> Stance {
    let mut s = rest();
    let breath = (t * 2.6).sin();
    s.y += 0.004 * breath;
    s.nod = 0.03 * (t * 1.3).sin();
    match trick {
        Trick::Stand => {}
        Trick::Sit => {
            (s.y, s.z, s.pitch, s.nod, s.tail) = (0.365 + 0.003 * breath, -0.06, 0.72, -0.50, 0.1);
            for (k, f) in s.feet.iter_mut().enumerate() {
                *f = if k < 2 { Vec3::new(f.x, PAW, 0.10) } else { Vec3::new(f.x * 1.55, PAW, -0.05) };
            }
        }
        Trick::Bow => {
            let bounce = (t * 9.0).sin().max(0.0) * 0.02;
            (s.y, s.pitch, s.nod, s.tail) = (0.385 + bounce, -0.46, 0.62, 1.25);
            (s.feet[0].z, s.feet[1].z) = (0.46, 0.46);
        }
        Trick::Lie => {
            (s.y, s.pitch, s.nod, s.tail) = (0.175 + 0.004 * breath, 0.05, 0.05, 0.1);
            for (k, f) in s.feet.iter_mut().enumerate() {
                *f = if k < 2 { Vec3::new(f.x, PAW, 0.50) } else { Vec3::new(f.x * 1.7, PAW, -0.10) };
            }
        }
        Trick::Shake => s.roll = 0.30 * (t * 34.0).sin(),
    }
    s
}

/// Metros por zancada a esta velocidad.
fn stride(v: f32) -> f32 {
    0.55 + 0.27 * v
}

/// Andando, trotando o galopando: `p` es la fase de la zancada. Los pies que tocan el suelo van
/// hacia atrás justo a la velocidad del perro.
fn run(p: f32, v: f32) -> Stance {
    let mut s = rest();
    let gallop = ((v - 3.2) / 2.0).clamp(0.0, 1.0);
    // Cuanto más corre, menos rato pisa: la pata no da para más de 40 cm.
    let len = stride(v);
    let on = (0.40 / len).min(0.62);
    // Al trote van en diagonal; al galope, las de atrás y luego las de delante.
    let trot = [0.0, 0.5, 0.5, 0.0];
    let run = [0.55, 0.66, 0.0, 0.11];
    for k in 0..4 {
        let phase = (p + trot[k] + (run[k] - trot[k]) * gallop).rem_euclid(1.0);
        let reach = len * on * 0.5;
        let home = HIPS[k].z + if k < 2 { 0.03 } else { -0.03 };
        s.feet[k] = if phase < on {
            Vec3::new(HIPS[k].x * 0.85, PAW, home + reach - len * phase)
        } else {
            let q = (phase - on) / (1.0 - on);
            Vec3::new(HIPS[k].x * 0.85, PAW + (0.07 + 0.11 * gallop) * (q * PI).sin(), home - reach + 2.0 * reach * q * q * (3.0 - 2.0 * q))
        };
    }
    let wave = (p * TAU).sin();
    s.y -= 0.035 * (v / 3.0).min(1.0);
    s.y += 0.012 * (p * TAU * 2.0).cos() * (1.0 - gallop) + 0.055 * gallop * ((p - 0.05) * TAU).cos() - 0.02 * gallop;
    s.pitch = 0.17 * gallop * wave;
    s.nod = -0.13 * gallop * wave - 0.10 * gallop;
    s.tail = 0.8 + 0.35 * gallop;
    s
}

/// En el aire: se agacha, se estira con las patas encogidas y cae de manos.
fn leaping(k: f32) -> Stance {
    let mix_ = |a: Stance, b: Stance, t: f32| blend(&a, &b, t * t * (3.0 - 2.0 * t));
    let mut crouch = rest();
    (crouch.y, crouch.pitch, crouch.nod) = (0.33, 0.10, 0.25);
    let mut up = rest();
    (up.y, up.pitch, up.nod, up.tail) = (BACK + 0.04, 0.55, 0.20, 0.2);
    up.feet = [Vec3::new(0.08, 0.42, 0.42), Vec3::new(-0.08, 0.38, 0.44), Vec3::new(0.09, 0.02, -0.52), Vec3::new(-0.09, 0.05, -0.55)];
    let mut down = rest();
    (down.y, down.pitch, down.nod, down.tail) = (BACK, -0.32, 0.25, 1.3);
    down.feet = [Vec3::new(0.09, 0.06, 0.40), Vec3::new(-0.09, 0.04, 0.36), Vec3::new(0.10, 0.32, -0.40), Vec3::new(-0.10, 0.30, -0.36)];
    match k {
        k if k < 0.14 => mix_(rest(), crouch, k / 0.14),
        k if k < 0.34 => mix_(crouch, up, (k - 0.14) / 0.20),
        k if k < 0.52 => up,
        k if k < 0.80 => mix_(up, down, (k - 0.52) / 0.28),
        k => mix_(down, rest(), (k - 0.80) / 0.20),
    }
}

fn blend(a: &Stance, b: &Stance, t: f32) -> Stance {
    let l = |x: f32, y: f32| x + (y - x) * t;
    Stance { y: l(a.y, b.y), z: l(a.z, b.z), pitch: l(a.pitch, b.pitch), roll: l(a.roll, b.roll), feet: std::array::from_fn(|k| a.feet[k].lerp(b.feet[k], t)), nod: l(a.nod, b.nod), tail: l(a.tail, b.tail) }
}

/// Giros de las dos cañas de una pata para que el pie llegue a `foot` desde `hip`, con el codo o el
/// corvejón hacia atrás.
fn limb(hip: Vec3, foot: Vec3) -> (Quat, Vec3, Quat) {
    let d = foot - hip;
    let len = d.length().clamp(0.08, BONES[0] + BONES[1] - 0.004);
    // Primero, de lado; luego, el plano de la pata.
    let side = d.x.atan2(-d.y.min(-0.02));
    let flat = Vec2::new(d.z, -(d.x * d.x + d.y * d.y).sqrt() * if d.y > 0.0 { -1.0 } else { 1.0 }).normalize_or(Vec2::NEG_Y) * len;
    let to = |v: Vec2| (-v.x).atan2(-v.y);
    let bend = ((BONES[0].powi(2) + len * len - BONES[1].powi(2)) / (2.0 * BONES[0] * len)).clamp(-1.0, 1.0).acos();
    let a = to(flat) + bend;
    let knee = Vec2::new(-a.sin(), -a.cos()) * BONES[0];
    let b = to(flat - knee);
    let lean = Quat::from_rotation_z(side);
    let q = lean * Quat::from_rotation_x(a);
    (q, hip + q * Vec3::NEG_Y * BONES[0], lean * Quat::from_rotation_x(b))
}

// -------------------------------------------------------------------------------- Modelo

const COAT: Color = hex(0xd9934a);
const BELLY: Color = hex(0xfbe9cf);
const DARK: Color = hex(0x6b3f23);
const NOSE: Color = hex(0x2a1c1a);
const SCARF: Color = hex(0x17b3a6);

fn bump(x: f32, c: f32, w: f32) -> f32 {
    (-((x - c) / w).powi(2)).exp()
}

/// Pieza tumbada a lo largo de Z: se construye de pie para que el pelo corra a lo largo.
fn combed(make: impl Fn(&mut Geo, Quat)) -> Geo {
    let (lay, mut fur, mut g) = (Quat::from_rotation_x(PI / 2.0), Geo::new(), Geo::new());
    make(fur.tex(Tex::Hair), lay.inverse());
    g.append(&fur, Transform::from_rotation(lay));
    g
}

fn body() -> Geo {
    // Del rabo al pecho; el cuello sale hacia arriba.
    let mut g = combed(|g, up| { g.surface(30, 40, true, |u, v| {
        let z = -0.375 + 0.76 * v;
        let (s, c) = (u * TAU).sin_cos();
        let end = (1.0 - (2.0 * v - 1.0).abs().powf(5.0)).max(0.0).sqrt();
        let w = (0.128 + 0.026 * bump(z, 0.20, 0.16) + 0.014 * bump(z, -0.26, 0.12) - 0.012 * bump(z, -0.06, 0.12)) * end;
        let h = (0.135 + 0.040 * bump(z, 0.20, 0.17) + 0.010 * bump(z, -0.26, 0.12) - 0.012 * bump(z, -0.06, 0.12)) * end;
        up * Vec3::new(c * w, s * h - 0.018 * bump(z, 0.20, 0.17), z)
    }, |_, _| COAT); });
    g.tex(Tex::Hair).tube_tapered(&[Vec3::new(0.0, 0.01, 0.22), Vec3::new(0.0, 0.085, 0.285), NECK + Vec3::new(0.0, 0.02, 0.01)], |k| 0.122 - 0.026 * k, COAT);
    g.crisp(|p| if p.y < -0.055 - 0.06 * (p.z * 9.0).sin().abs() * 0.4 + 0.16 * bump(p.z, 0.40, 0.10) { BELLY } else if (p - Vec3::new(0.07, 0.12, -0.12)).length() < 0.105 { DARK } else { COAT });
    // Pañuelo con su pico y su nudo.
    let q = Quat::from_rotation_x(0.72);
    g.tex(Tex::Cloth).torus_oriented(Vec3::new(0.0, 0.080, 0.268), q, 0.112, 0.020, SCARF);
    g.surface(12, 8, false, |u, v| {
        let half = 0.105 * (1.0 - v) + 0.004;
        let x = (u - 0.5) * 2.0 * half;
        Vec3::new(x, 0.040 - 0.150 * v, 0.376 + 0.014 * (v * PI).sin() - 0.022 * v * v - 3.2 * x * x)
    }, |p, _| if (p.x * 34.0).sin() * (p.y * 34.0).sin() > 0.55 { hex(0xfff3d6) } else { SCARF });
    g
}

fn head() -> Geo {
    let mut g = Geo::new();
    // Cráneo, mejillas y hocico, con el origen en la nuca.
    let c = Vec3::new(0.0, 0.055, 0.060);
    g.tex(Tex::Hair).ellipsoid_res(c, Vec3::new(0.112, 0.106, 0.122), COAT, 28, 18);
    g.surface(24, 14, true, |u, v| {
        let d = sphere_dir(u, v);
        let taper = 1.0 - 0.22 * d.z.max(0.0);
        Vec3::new(0.0, 0.022, 0.165) + d * Vec3::new(0.066 * taper, 0.052 * taper, 0.112)
    }, |_, _| BELLY);
    g.crisp(|p| {
        let blaze = p.x.abs() < 0.018 + 0.05 * (p.z - 0.09).max(0.0) && p.y > 0.05;
        if p.z > 0.150 || blaze || (p.y < 0.0 && p.z > 0.05) { BELLY } else if p.x > 0.030 && p.y > 0.04 && p.z > 0.05 { DARK } else { COAT }
    });
    g.tex(Tex::Plain).ellipsoid_res(Vec3::new(0.0, 0.050, 0.272), Vec3::new(0.029, 0.021, 0.019), NOSE, 14, 9);
    for s in [-1.0f32, 1.0] {
        let e = Vec3::new(s * 0.049, 0.078, 0.158);
        g.ellipsoid_res(e, Vec3::new(0.0185, 0.0225, 0.0150), NOSE, 14, 9);
        g.ellipsoid_res(e + Vec3::new(0.005, 0.008, 0.0125), Vec3::splat(0.0052), Color::WHITE, 8, 6);
        g.capsule(e + Vec3::new(-s * 0.012, 0.036, 0.002), e + Vec3::new(s * 0.014, 0.034, -0.010), 0.0065, 0.005, DARK);
        // Comisura risueña.
        g.tube(&[Vec3::new(0.0, 0.012, 0.274), Vec3::new(s * 0.026, -0.004, 0.258), Vec3::new(s * 0.052, 0.002, 0.205), Vec3::new(s * 0.062, 0.014, 0.180)], 0.0032, NOSE);
    }
    g
}

fn jaw() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Hair).ellipsoid_res(Vec3::new(0.0, -0.006, 0.075), Vec3::new(0.047, 0.022, 0.085), BELLY, 18, 10);
    g.tex(Tex::Plain).ellipsoid_res(Vec3::new(0.0, 0.008, 0.088), Vec3::new(0.031, 0.011, 0.078), hex(0xf27c86), 14, 8);
    g
}

/// Oreja caída: nace arriba y cuelga.
fn ear(c: Color) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Hair).surface(16, 14, true, |u, v| {
        let (s, c) = (u * TAU).sin_cos();
        let w = 0.046 * (v * PI).sin().max(0.0).powf(0.55) * (0.75 + 0.45 * v);
        Vec3::new(-s * 0.013 * (v * PI).sin().max(0.0).powf(0.5), -0.150 * v, c * w + 0.012 * v)
    }, |_, _| c);
    g
}

fn tail(n: usize) -> Geo {
    let path = [[Vec3::ZERO, Vec3::new(0.0, 0.0, -0.09), Vec3::new(0.0, 0.008, -0.17)], [Vec3::ZERO, Vec3::new(0.0, 0.018, -0.07), Vec3::new(0.0, 0.060, -0.14)]][n];
    let thin = 0.024 * n as f32;
    let mut g = combed(|g, up| { g.tube_tapered(&path.map(|p| up * p), |k| 0.033 + 0.008 * (k * PI).sin() - thin * k, COAT); });
    if n == 1 {
        g.crisp(|p| if p.z < -0.075 { BELLY } else { COAT });
    }
    g
}

/// Caña de arriba o de abajo de una pata, hacia −Y.
fn leg(hind: bool, low: bool) -> Geo {
    let mut g = Geo::new();
    let r = if hind { 0.070 } else { 0.056 };
    if low {
        g.tex(Tex::Hair).capsule(Vec3::ZERO, Vec3::NEG_Y * (BONES[1] - 0.01), 0.036, 0.029, BELLY);
        g.ellipsoid_res(Vec3::new(0.0, -BONES[1] - 0.008, 0.016), Vec3::new(0.037, 0.031, 0.050), BELLY, 14, 9);
        for x in [-0.014, 0.014] {
            g.tex(Tex::Plain).capsule(Vec3::new(x, -BONES[1] - 0.012, 0.062), Vec3::new(x, -BONES[1] + 0.006, 0.054), 0.0022, 0.0018, DARK);
        }
    } else {
        g.tex(Tex::Hair).capsule(Vec3::new(0.0, 0.02, 0.0), Vec3::NEG_Y * BONES[0], r, 0.036, COAT);
    }
    g
}

pub fn spawn(kit: &mut Kit, at: Transform) -> Entity {
    let toy = kit.mats.toy.clone();
    let mut put = |name: &'static str, kind: usize, make: &dyn Fn() -> Geo, at: Transform| {
        let mesh = kit.cached_kind(name, kind, make);
        kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), at)).id()
    };
    let o = Transform::IDENTITY;
    let trunk = put("kiko: cuerpo", 0, &body, Transform::from_xyz(0.0, BACK, 0.0));
    let skull = put("kiko: cabeza", 0, &head, Transform::from_translation(NECK).with_scale(Vec3::splat(1.16)));
    let chin = put("kiko: quijada", 0, &jaw, Transform::from_xyz(0.0, -0.022, 0.125));
    let ears = [1.0f32, -1.0].map(|s| put("kiko: oreja", usize::from(s > 0.0), &|| ear(if s > 0.0 { DARK } else { darken(COAT, 0.12) }), Transform::from_xyz(s * 0.094, 0.122, 0.030)));
    let tails = [0, 1].map(|n| put("kiko: rabo", n, &|| tail(n), Transform::from_translation(if n == 0 { TAIL } else { Vec3::new(0.0, 0.008, -0.165) })));
    let legs = [0, 1, 2, 3].map(|k| [false, true].map(|low| put("kiko: pata", usize::from(k > 1) * 2 + usize::from(low), &|| leg(k > 1, low), o)));
    let mouth = kit.root(Transform::from_xyz(0.0, -0.010, 0.235));
    let root = kit.root(at);
    kit.adopt(skull, &[chin, ears[0], ears[1], mouth]);
    kit.adopt(tails[0], &[tails[1]]);
    kit.adopt(trunk, &[skull, tails[0]]);
    kit.adopt(root, &[trunk]);
    kit.adopt(root, legs.as_flattened());
    let parts = Parts { body: trunk, head: skull, jaw: chin, ears, tail: tails, legs };
    kit.commands.entity(root).insert(Dog { mouth, leap: None, open: 0.0, joy: 0.5, look: None, trick: Trick::Stand, parts, now: rest(), stride: 0.0, speed: 0.0, before: None, gaze: Vec2::ZERO, flop: Vec2::ZERO, wag: 0.0, t: at.translation.x });
    root
}

/// Lo que haría ahora mismo si nada le frenase.
fn wish(d: &Dog) -> Stance {
    match d.leap {
        Some(k) => leaping(k.clamp(0.0, 1.0)),
        None if d.speed > 0.15 => {
            let go = run(d.stride, d.speed);
            blend(&stay(Trick::Stand, d.t), &go, (d.speed / 0.6).min(1.0))
        }
        None => stay(d.trick, d.t),
    }
}

pub fn animate(time: Res<Time>, mut dogs: Query<(&mut Dog, &Transform)>, mut parts: Query<&mut Transform, Without<Dog>>) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    for (mut d, at) in &mut dogs {
        d.t += dt;
        let step = d.before.map_or(Vec3::ZERO, |b| at.translation - b);
        d.before = Some(at.translation);
        // Un salto de escena no es una carrera.
        let v = if step.length() > 3.0 { 0.0 } else { step.with_y(0.0).length() / dt };
        d.speed += (v - d.speed) * (1.0 - (-10.0 * dt).exp());
        d.stride = (d.stride + d.speed * dt / stride(d.speed)).rem_euclid(1.0);
        let next = wish(&d);
        // Corriendo o saltando, la postura ya es continua; al cambiar de cosa, se funde.
        let quick = if d.leap.is_some() || d.speed > 1.0 { 26.0 } else if d.trick == Trick::Shake { 40.0 } else { 9.0 };
        d.now = blend(&d.now, &next, 1.0 - (-quick * dt).exp());
        let want = d.look.map_or(Vec2::ZERO, |p| {
            let q = at.compute_affine().inverse().transform_point3(p) - Vec3::new(0.0, BACK + 0.2, 0.3);
            Vec2::new(q.x.atan2(q.z).clamp(-1.0, 1.0), (q.y / q.with_y(0.0).length().max(0.3)).atan().clamp(-0.5, 0.8))
        });
        let ease = 1.0 - (-8.0 * dt).exp();
        d.gaze = d.gaze + (want - d.gaze) * ease;
        let run = (d.speed / 6.0).min(1.0);
        d.wag = (d.wag + (4.0 + 15.0 * d.joy) * dt).rem_euclid(TAU);
        // Las orejas van con retraso: caen, y al correr se echan atrás.
        let pull = (0.75 * run + 0.6 * d.now.pitch.abs() + 0.10 * run * (d.stride * TAU).sin() + d.now.roll.abs() * 1.5 - d.flop.x) * 160.0 - d.flop.y * 14.0;
        d.flop.y += pull * dt;
        d.flop.x = (d.flop.x + d.flop.y * dt).clamp(-0.4, 1.5);
        dress(&d, &mut parts);
    }
}

fn dress(d: &Dog, parts: &mut Query<&mut Transform, Without<Dog>>) {
    let mut set = |e: Entity, t: Vec3, r: Quat| {
        if let Ok(mut m) = parts.get_mut(e) {
            (m.translation, m.rotation) = (t, r);
        }
    };
    let (s, p) = (&d.now, &d.parts);
    let q = Quat::from_rotation_x(-s.pitch) * Quat::from_rotation_z(s.roll);
    let at = Vec3::new(0.0, s.y, s.z);
    set(p.body, at, q);
    // La cabeza compensa el cabeceo, mira y ladea un poco.
    set(p.head, NECK, Quat::from_rotation_y(d.gaze.x) * Quat::from_rotation_x(-s.nod - d.gaze.y) * Quat::from_rotation_z(-s.roll * 0.6 + 0.12 * d.gaze.x));
    let pant = 0.10 * d.joy * (0.6 + 0.4 * (d.t * 15.0).sin());
    set(p.jaw, Vec3::new(0.0, -0.022, 0.125), Quat::from_rotation_x(0.55 * d.open.max(pant)));
    for (k, side) in [1.0f32, -1.0].into_iter().enumerate() {
        set(p.ears[k], Vec3::new(side * 0.094, 0.122, 0.030), Quat::from_rotation_z(side * (0.30 + 0.55 * d.flop.x.max(0.0))) * Quat::from_rotation_x(0.9 * d.flop.x));
    }
    let wag = (0.12 + 0.62 * d.joy) * d.wag.sin();
    set(p.tail[0], TAIL, Quat::from_rotation_y(wag) * Quat::from_rotation_x(s.tail));
    set(p.tail[1], Vec3::new(0.0, 0.008, -0.165), Quat::from_rotation_y(0.7 * (0.12 + 0.62 * d.joy) * (d.wag - 0.9).sin()) * Quat::from_rotation_x(0.35));
    for k in 0..4 {
        let (up, knee, low) = limb(at + q * HIPS[k], s.feet[k]);
        set(p.legs[k][0], at + q * HIPS[k], up);
        set(p.legs[k][1], knee, low);
    }
}

#[cfg(test)]
pub fn sheets(s: &mut crate::shots::Studio) {
    s.stage("dog-tricks", Vec3::new(0.0, 1.5, 6.6), Vec3::new(0.0, 0.42, 0.0), 0.42, |kit| {
        let mut v = vec![];
        for (i, t) in [Trick::Stand, Trick::Sit, Trick::Bow, Trick::Lie].into_iter().enumerate() {
            let at = Transform::from_xyz(i as f32 * 1.25 - 1.9, 0.0, 0.0).with_rotation(Quat::from_rotation_y(0.75));
            let e = spawn(kit, at);
            kit.commands.queue(move |w: &mut World| w.get_mut::<Dog>(e).unwrap().play(t));
            v.push(e);
            v.push(kit.toy(crate::props::pedestal(0.58, 0.06, hex(0x8fd0a8)), Transform::from_xyz(at.translation.x, -0.06, 0.0)));
        }
        v
    });
    // Zancada y salto, fotograma a fotograma.
    for name in ["run", "trot", "leap"] {
        s.stage(&format!("dog-{name}"), Vec3::new(0.0, 1.3, 9.0), Vec3::new(0.0, 0.65, 0.0), 0.36, move |kit| {
            let mut v = vec![];
            for i in 0..8usize {
                let k = i as f32 / 8.0;
                let (x, row) = ((i % 4) as f32 * 1.35 - 2.0, i / 4);
                let e = spawn(kit, Transform::from_xyz(x, if row == 0 { 0.85 } else { -0.15 }, 0.0).with_rotation(Quat::from_rotation_y(PI / 2.0)));
                kit.commands.entity(e).insert(Still(match name { "run" => run(k, 7.0), "trot" => run(k, 2.4), _ => leaping(k * 8.0 / 7.0) }));
                v.push(e);
            }
            v
        });
    }
}

#[cfg(test)]
#[derive(Component)]
pub struct Still(Stance);

/// Postura fija para las fotos.
#[cfg(test)]
pub fn hold_still(mut dogs: Query<(&mut Dog, &Still)>, mut parts: Query<&mut Transform, Without<Dog>>) {
    for (mut d, s) in &mut dogs {
        d.now = s.0;
        dress(&d, &mut parts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stances() -> Vec<Stance> {
        let tricks = [Trick::Stand, Trick::Sit, Trick::Bow, Trick::Lie].map(|t| stay(t, 0.4));
        let runs = [0.5, 2.0, 4.0, 8.0].into_iter().flat_map(|v| (0..40).map(move |k| run(k as f32 / 40.0, v)));
        tricks.into_iter().chain(runs).chain((0..=60).map(|k| leaping(k as f32 / 60.0))).collect()
    }

    /// Las patas llegan a su sitio (o casi) y ninguna se mete en el suelo.
    #[test]
    fn paws_reach_their_place() {
        for s in stances() {
            let q = Quat::from_rotation_x(-s.pitch) * Quat::from_rotation_z(s.roll);
            for k in 0..4 {
                let hip = Vec3::new(0.0, s.y, s.z) + q * HIPS[k];
                let (_, knee, low) = limb(hip, s.feet[k]);
                let foot = knee + low * Vec3::NEG_Y * BONES[1];
                assert!(foot.is_finite());
                let miss = foot.distance(s.feet[k]);
                assert!(miss < 0.11, "pata {k} a {miss} de su sitio en {s:?}");
                assert!((knee.distance(hip) - BONES[0]).abs() < 1e-3);
            }
        }
    }

    /// Mientras un pie está en el suelo, va hacia atrás a la velocidad del perro: no patina.
    #[test]
    fn paws_do_not_slide() {
        for v in [0.8, 2.4, 5.0, 8.0] {
            let dp = 0.002;
            for i in 0..500 {
                let p = i as f32 * dp;
                let (a, b) = (run(p, v), run(p + dp, v));
                for k in 0..4 {
                    if a.feet[k].y == PAW && b.feet[k].y == PAW {
                        let back = (a.feet[k].z - b.feet[k].z) / (dp * stride(v));
                        assert!((back - 1.0).abs() < 0.02, "a {v} m/s el pie {k} resbala: {back}");
                    }
                    assert!(a.feet[k].distance(b.feet[k]) < 0.06, "salto del pie {k}");
                }
            }
        }
    }

    #[test]
    fn leaping_is_continuous() {
        for i in 0..1000 {
            let (a, b) = (leaping(i as f32 / 1000.0), leaping((i + 1) as f32 / 1000.0));
            assert!((a.y - b.y).abs() < 0.01 && (a.pitch - b.pitch).abs() < 0.02);
        }
    }

    #[test]
    fn kiko_is_well_built() {
        for g in [body(), head(), jaw(), ear(DARK), tail(0), tail(1), leg(true, true), leg(false, false)] {
            assert!(g.sound() && g.vertex_count() > 100);
        }
    }
}
