//! Los árboles de Isla Brisa, especie por especie. Cada uno son dos mallas, en metros: la madera,
//! con una masa oscura de hojas por dentro, que es la que da la sombra, y las hojas recortadas de
//! fuera (`mats.leaf`). De lejos queda solo `far`, que cabe dentro de la de cerca: el cambio no se ve.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::geo::*;
use crate::textures::Tex;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tree {
    StonePine,
    Cypress,
    Olive,
    Ceiba,
    Jacaranda,
    Flame,
    Banana,
    Bamboo,
    Fern,
    Mangrove,
    Coconut,
    FanPalm,
    Laurel,
    Drago,
    HighPine,
    Willow,
    Orange,
    Snag,
}

impl Tree {
    #[cfg(test)]
    pub const ALL: [Tree; 18] = [
        Tree::StonePine, Tree::Cypress, Tree::Olive, Tree::Ceiba, Tree::Jacaranda, Tree::Flame, Tree::Banana, Tree::Bamboo, Tree::Fern,
        Tree::Mangrove, Tree::Coconut, Tree::FanPalm, Tree::Laurel, Tree::Drago, Tree::HighPine, Tree::Willow, Tree::Orange, Tree::Snag,
    ];

    /// Formas distintas de cada especie: de joven a viejo.
    pub fn forms(self) -> usize {
        match self {
            Tree::Ceiba => 2,
            Tree::Laurel | Tree::HighPine | Tree::Coconut => 5,
            Tree::StonePine | Tree::Olive => 4,
            _ => 3,
        }
    }

    /// Para chocar con él, en metros: grueso del tronco, centro de la copa y radio de esta.
    pub fn body(self) -> (f32, f32, f32) {
        match self {
            Tree::StonePine => (0.34, 7.6, 2.9),
            Tree::Cypress => (0.28, 4.6, 0.95),
            Tree::Olive => (0.46, 3.3, 2.0),
            Tree::Ceiba => (1.25, 15.0, 7.5),
            Tree::Jacaranda => (0.34, 5.1, 2.9),
            Tree::Flame => (0.36, 4.3, 3.4),
            Tree::Banana => (0.26, 2.9, 1.5),
            Tree::Bamboo => (0.60, 5.2, 1.6),
            Tree::Fern => (0.20, 2.7, 1.6),
            Tree::Mangrove => (0.34, 3.5, 2.1),
            Tree::Coconut => (0.24, 6.4, 1.9),
            Tree::FanPalm => (0.22, 2.4, 1.1),
            Tree::Laurel => (0.42, 5.5, 2.7),
            Tree::Drago => (0.50, 3.8, 2.2),
            Tree::HighPine => (0.36, 7.0, 1.9),
            Tree::Willow => (0.42, 4.4, 2.6),
            Tree::Orange => (0.20, 2.4, 1.1),
            Tree::Snag => (0.30, 3.0, 0.6),
        }
    }
}

/// Las mallas de un árbol.
#[derive(Default)]
pub struct Model {
    pub wood: Geo,
    pub leaf: Geo,
    pub far: Geo,
    /// Del otro lado de la isla: lo mismo con la mitad de caras.
    pub dot: Geo,
    /// Lo que da la sombra: con lo demás saldría carísima.
    pub shade: Geo,
}

/// Azar que se repite igual cada vez.
pub struct Luck(u32);

impl Luck {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B1) ^ 0x5bd1_e995)
    }

    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let mut h = self.0;
        h = (h ^ (h >> 15)).wrapping_mul(h | 1);
        h ^= h.wrapping_add((h ^ (h >> 7)).wrapping_mul(h | 61));
        ((h ^ (h >> 14)) & 0xff_ffff) as f32 / 16_777_215.0
    }

    /// Entre `a` y `b`.
    pub fn span(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }

    /// Entre −1 y 1.
    pub fn side(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }
}

fn round(a: f32) -> Vec3 {
    Vec3::new(a.cos(), 0.0, a.sin())
}

/// Tronco o rama sin tapas que sigue una polilínea, con raíces que se abren si `flare`.
fn limb(g: &mut Geo, t: Tex, pts: &[Vec3], r0: f32, r1: f32, flare: f32, sides: usize, c: Color) {
    let n = pts.len() - 1;
    let mut side = (pts[1] - pts[0]).normalize_or(Vec3::Y).any_orthonormal_vector();
    let frames: Vec<(Vec3, Vec3)> = (0..=n).map(|i| {
        let dir = (pts[(i + 1).min(n)] - pts[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        side = (side - dir * side.dot(dir)).normalize_or(dir.any_orthonormal_vector());
        (side, dir.cross(side))
    }).collect();
    g.tex(t).surface(sides, n, true, |u, v| {
        let i = (v * n as f32).round() as usize;
        let a = u * TAU;
        let r = (r0 + (r1 - r0) * v.powf(0.8)) * (1.0 + flare * (1.0 - v).powi(8) * (1.0 + 0.45 * (a * 3.0 + pts[0].x).sin()));
        pts[i] + (frames[i].0 * a.cos() + frames[i].1 * a.sin()) * r
    }, |p, n| mix(darken(c, 0.24), lighten(c, 0.08), (0.45 + 0.4 * n.y + 0.06 * p.y).clamp(0.0, 1.0)));
}

/// Camino curvado de `a` a `b`, con la barriga hacia `bow`.
fn bend(a: Vec3, b: Vec3, bow: Vec3, n: usize) -> Vec<Vec3> {
    (0..=n).map(|i| { let t = i as f32 / n as f32; a.lerp(b, t) + bow * (t * PI).sin() }).collect()
}

/// Una masa de copa.
struct Tuft {
    at: Vec3,
    r: Vec3,
    c: Color,
}

/// Cómo son las hojas de una copa.
struct Foliage {
    tex: Tex,
    /// Ramilletes por masa, y lo que miden.
    n: usize,
    size: f32,
    /// Cuánto cuelgan.
    hang: f32,
    /// Lo que ocupa la masa de dentro: menos, más se ve a través.
    core: f32,
    /// Lo que se estiran hacia arriba las masas de la versión de lejos.
    fill: f32,
}

/// Una masa irregular de pocas caras.
fn lump(g: &mut Geo, t: &Tuft, k: f32, nu: usize, nv: usize, low: f32) {
    let s = t.at.dot(Vec3::new(2.1, 3.7, 1.3));
    g.tex(Tex::Leaf).surface(nu, nv, true, |u, v| {
        let d = sphere_dir(u, v);
        let bump = 1.0 + 0.16 * (d.x * 4.0 + d.z * 3.0 + s).sin() + 0.09 * (d.y * 6.0 + d.z * 5.0 + s * 1.7).sin();
        t.at + d * t.r * (k * bump)
    }, |_, n| mix(darken(t.c, low), darken(t.c, low * 0.42), (0.42 + 0.6 * n.y).clamp(0.0, 1.0)));
}

/// Copa entera: masas oscuras por dentro, ramilletes por fuera y la versión de lejos. La luz la
/// recibe como un solo bulto, para que no parezca un montón de cartas.
fn crown(m: &mut Model, tufts: &[Tuft], f: &Foliage, luck: &mut Luck) {
    let n = tufts.len().max(1) as f32;
    let mid = tufts.iter().map(|t| t.at).sum::<Vec3>() / n;
    let (lo, hi) = tufts.iter().fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(t.at.y - t.r.y), b.max(t.at.y + t.r.y)));
    for t in tufts {
        lump(&mut m.wood, t, f.core, 6, 4, 0.52);
        lump(&mut m.shade, t, f.core + 0.04, 5, 4, 0.0);
        // De lejos, los pisos de un pino se juntan: si no, parecería una pila de platos.
        let t_far = Tuft { r: t.r * Vec3::new(1.0, f.fill, 1.0), ..*t };
        lump(&mut m.far, &t_far, 0.95, 6, 4, 0.38);
        lump(&mut m.dot, &t_far, 1.0, 4, 3, 0.38);
        let cards = f.n * 8 / 5;
        for i in 0..cards {
            // Repartidos por la masa, y menos por debajo, que apenas se ve.
            let y = 1.0 - 1.90 * (i as f32 + 0.5) / cards as f32;
            let a = i as f32 * 2.399_963 + t.at.x * 3.0 + t.at.z * 5.0;
            let d = Vec3::new(a.cos() * (1.0 - y * y).sqrt(), y, a.sin() * (1.0 - y * y).sqrt());
            let at = t.at + d * t.r * luck.span(0.78, 1.0);
            // Unos tumbados sobre la masa y otros de canto, que le deshacen el borde.
            let spin = Quat::from_axis_angle(d, luck.next() * TAU);
            let face = if i % 4 < 3 { d.any_orthonormal_vector() * luck.side() * 0.75 + d } else { spin * d.any_orthonormal_vector() + d * 0.25 }.normalize();
            let up = spin * face.any_orthonormal_vector() - Vec3::Y * f.hang * 2.0;
            let up = (up - face * up.dot(face)).normalize_or(face.any_orthonormal_vector());
            let s = f.size * luck.span(0.78, 1.25);
            let lit = ((at.y - lo) / (hi - lo).max(0.1)).clamp(0.0, 1.0);
            let c = mix(darken(t.c, 0.30), lighten(t.c, 0.16), (0.12 + 0.72 * lit + 0.30 * luck.side() + 0.12 * d.y).clamp(0.0, 1.0));
            let glow = ((at - mid) * Vec3::new(1.0, 1.25, 1.0)).normalize_or(Vec3::Y) * 0.62 + d * 0.5 + Vec3::Y * 0.25;
            card(&mut m.leaf, f.tex, at - Vec3::Y * f.hang * s * 0.3, face.cross(up), up, s, s, glow.normalize(), c);
        }
    }
}

/// Un cuadrado de hojas recortadas, visto por las dos caras.
fn card(g: &mut Geo, t: Tex, at: Vec3, x: Vec3, y: Vec3, w: f32, h: f32, n: Vec3, c: Color) {
    g.cut(t, [at - x * w / 2.0 - y * h / 2.0, at + x * w / 2.0 - y * h / 2.0, at + x * w / 2.0 + y * h / 2.0, at - x * w / 2.0 + y * h / 2.0], n, [darken(c, 0.14), c]);
}

/// Hoja de palma o de helecho de `len` metros: una tira doblada por el nervio.
struct Frond {
    len: f32,
    wide: f32,
    /// Lo que sube al salir y lo que cae la punta.
    lift: f32,
    droop: f32,
    c: Color,
}

fn frond(g: &mut Geo, top: Vec3, dir: Vec3, f: &Frond, steps: usize) {
    let side = Vec3::new(-dir.z, 0.0, dir.x);
    let spine = |t: f32| top + dir * f.len * (t - 0.14 * t * t) + Vec3::Y * f.len * (f.lift * t * (1.5 - t) - f.droop * t * t);
    g.ribbon(Tex::Frond, steps, |u, v| {
        let x = (u - 0.5) * 2.0;
        spine(v) + side * (x * f.wide * 0.5) - Vec3::Y * (x.abs() * f.wide * 0.24)
    }, |p| ((p - top) * Vec3::new(0.5, 0.0, 0.5) + Vec3::Y * f.len * 0.55).normalize(), |v| mix(darken(f.c, 0.30), f.c, (v * 2.2 + 0.15).min(1.0)));
}

/// Lo mismo de lejos: dos triángulos doblados por el nervio.
fn far_frond(g: &mut Geo, top: Vec3, dir: Vec3, f: &Frond) {
    let side = Vec3::new(-dir.z, 0.0, dir.x);
    let at = |t: f32| top + dir * f.len * 0.95 * (t - 0.14 * t * t) + Vec3::Y * f.len * (f.lift * t * (1.5 - t) - f.droop * t * t);
    for up in [1.0, -1.0] {
        g.tex(Tex::Leaf).surface(1, 2, false, |u, v| at(v) + side * (up * (u - 0.5) * f.wide * 0.72 * [0.35, 1.0, 0.1][(v * 2.0).round() as usize]), |_, _| f.c);
    }
}

fn far_trunk(g: &mut Geo, a: Vec3, b: Vec3, r: f32, c: Color) {
    limb(g, Tex::Bark, &[a, a.lerp(b, 0.5), b], r, r * 0.7, 0.0, 4, c);
}

const BARK: Color = hex(0x8d6a4a);

pub fn model(kind: Tree, form: usize) -> Model {
    let mut m = Model::default();
    let mut luck = Luck::new(kind as u32 * 97 + form as u32 * 13 + 5);
    let l = &mut luck;
    // De 0, joven, a 1, viejo.
    let age = form as f32 / (kind.forms() - 1).max(1) as f32;
    match kind {
        Tree::StonePine => stone_pine(&mut m, l, age),
        Tree::Cypress => cypress(&mut m, l, age),
        Tree::Olive => olive(&mut m, l, age),
        Tree::Ceiba => ceiba(&mut m, l, age),
        Tree::Jacaranda => vase(&mut m, l, age, 5.9, [hex(0x8465d8), hex(0x7150c8), hex(0x9577e4), hex(0x7fa850)], 0.72),
        Tree::Flame => flame(&mut m, l, age),
        Tree::Banana => banana(&mut m, l, age),
        Tree::Bamboo => bamboo(&mut m, l, age),
        Tree::Fern => tree_fern(&mut m, l, age),
        Tree::Mangrove => mangrove(&mut m, l, age),
        Tree::Coconut => coconut(&mut m, l, age),
        Tree::FanPalm => fan_palm(&mut m, l, age),
        Tree::Laurel => laurel(&mut m, l, age),
        Tree::Drago => drago(&mut m, l, age),
        Tree::HighPine => high_pine(&mut m, l, age),
        Tree::Willow => willow(&mut m, l, age),
        Tree::Orange => orange(&mut m, l, age),
        Tree::Snag => snag(&mut m, l, age),
    }
    let (_, high, _) = kind.body();
    if m.shade.points().is_empty() {
        m.shade.append(&m.far, Transform::from_xyz(0.0, -0.06, 0.0));
    } else if !matches!(kind, Tree::Coconut | Tree::Fern) {
        far_trunk(&mut m.shade, Vec3::ZERO, Vec3::Y * high, kind.body().0 * 0.8, BARK);
    }
    if m.dot.points().is_empty() {
        m.dot.append(&m.far, Transform::IDENTITY);
    } else {
        limb(&mut m.dot, Tex::Bark, &[Vec3::ZERO, Vec3::Y * high], 0.25, 0.2, 0.0, 3, BARK);
    }
    m
}

/// Pino piñonero: tronco largo y desnudo y, arriba, una sombrilla.
fn stone_pine(m: &mut Model, l: &mut Luck, age: f32) {
    let bark = hex(0xa0694a);
    let h = 6.0 + 1.9 * age;
    let top = Vec3::new(l.side() * 1.1, h, l.side() * 1.1);
    limb(&mut m.wood, Tex::Bark, &bend(Vec3::NEG_Y * 0.3, top, Vec3::new(l.side(), 0.0, l.side()) * 0.45, 5), 0.30, 0.17, 0.7, 8, bark);
    far_trunk(&mut m.far, Vec3::ZERO, top, 0.26, bark);
    let (n, wide) = (5 + (age * 2.0) as usize, 2.0 + 0.9 * age);
    let mut tufts = vec![];
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU + l.side() * 0.3;
        let out = top + round(a) * wide * l.span(0.62, 0.9) + Vec3::Y * l.span(0.55, 1.0);
        limb(&mut m.wood, Tex::Bark, &bend(top - Vec3::Y * l.span(0.1, 1.0), out, round(a) * 0.25 - Vec3::Y * 0.15, 3), 0.12, 0.05, 0.0, 5, bark);
        tufts.push(Tuft { at: out, r: Vec3::new(1.25, 0.58, 1.25) * l.span(0.85, 1.15), c: mix(hex(0x4f8f3c), hex(0x6ba344), l.next()) });
    }
    tufts.push(Tuft { at: top + Vec3::Y * 1.25, r: Vec3::new(1.55, 0.72, 1.55), c: hex(0x639f42) });
    crown(m, &tufts, &Foliage { tex: Tex::Needles, n: 15, size: 1.25, hang: 0.0, core: 0.80, fill: 1.0 }, l);
}

/// Ciprés: una llama verde oscuro.
fn cypress(m: &mut Model, l: &mut Luck, age: f32) {
    let h = 6.6 + 3.0 * age;
    let wide = 0.72 + 0.20 * age;
    limb(&mut m.wood, Tex::Bark, &[Vec3::NEG_Y * 0.3, Vec3::Y * 1.0], 0.17, 0.14, 0.6, 6, hex(0x86684c));
    far_trunk(&mut m.far, Vec3::ZERO, Vec3::Y * 1.0, 0.16, hex(0x86684c));
    let c = mix(hex(0x2f6b40), hex(0x3d7a43), l.next());
    let lean = Vec3::new(l.side(), 0.0, l.side()) * 0.22;
    let skin = |k: f32, twist: f32| move |u: f32, v: f32| {
        let a = -u * TAU;
        let r = wide * k * (v * 1.08).min(1.0).powf(0.42) * (1.0 - v).powf(0.62) * 1.55 * (1.0 + 0.10 * (a * 4.0 + v * 9.0 + twist).sin());
        round(a) * r + Vec3::Y * (0.35 + (h - 0.35) * v) + lean * (v * v)
    };
    let tone = move |p: Vec3, n: Vec3| mix(darken(c, 0.42), lighten(c, 0.05), (0.25 + 0.5 * p.y / h + 0.3 * n.y).clamp(0.0, 1.0));
    m.wood.tex(Tex::Leaf).surface(9, 10, true, skin(0.80, age * 5.0), move |p, n| darken(tone(p, n), 0.22));
    m.far.tex(Tex::Leaf).surface(6, 5, true, skin(0.95, age * 5.0), tone);
    // Las puntas, todas hacia arriba.
    for i in 0..104 {
        let v = (i as f32 + 0.6) / 107.0;
        let u = i as f32 * 0.381_966;
        let p = skin(0.94, age * 5.0)(u, v);
        let d = round(-u * TAU);
        let x = Quat::from_rotation_y(l.side() * 0.9) * Vec3::new(-d.z, 0.0, d.x);
        let s = l.span(0.80, 1.15) * (1.0 - 0.45 * v);
        card(&mut m.leaf, Tex::Needles, p + Vec3::Y * s * 0.28, x, (Vec3::Y + d * 0.12).normalize(), s * 0.62, s * 1.5, (d + Vec3::Y * 0.5).normalize(), mix(darken(c, 0.25), lighten(c, 0.16), (v * 0.8 + 0.3 * l.next()).min(1.0)));
    }
}

/// Olivo: tronco retorcido, a veces doble, y copa plateada y abierta.
fn olive(m: &mut Model, l: &mut Luck, age: f32) {
    let bark = hex(0x8f8271);
    let trunks = 1 + (age * 2.2) as usize;
    let mut tufts = vec![];
    for k in 0..trunks {
        let a = k as f32 / trunks as f32 * TAU + l.next() * 2.0;
        let fork = round(a) * (0.15 + 0.55 * age) + Vec3::Y * l.span(1.2, 1.7);
        let knee = round(a + 1.3) * 0.28 + Vec3::Y * 0.7;
        limb(&mut m.wood, Tex::Bark, &[Vec3::NEG_Y * 0.3, round(a) * 0.1 + Vec3::Y * 0.25, knee, fork], 0.34 + 0.12 * age - 0.06 * k as f32, 0.17, 0.5, 8, bark);
        if k == 0 { far_trunk(&mut m.far, Vec3::ZERO, fork + Vec3::Y * 0.6, 0.30, bark) }
        for i in 0..3 {
            let b = a + (i as f32 - 1.0) * 1.5 + l.side() * 0.4;
            let out = fork + round(b) * l.span(0.8, 1.35) + Vec3::Y * l.span(0.9, 1.8);
            limb(&mut m.wood, Tex::Bark, &bend(fork - Vec3::Y * 0.1, out, round(b + 1.0) * 0.18, 3), 0.11, 0.04, 0.0, 5, bark);
            if trunks == 3 && i == 1 { continue }
            tufts.push(Tuft { at: out, r: Vec3::new(1.0, 0.80, 1.0) * l.span(0.8, 1.15), c: mix(hex(0x8fa578), hex(0x9db183), l.next()) });
        }
    }
    crown(m, &tufts, &Foliage { tex: Tex::Sprig, n: 13, size: 0.95, hang: 0.1, core: 0.66, fill: 1.0 }, l);
}

/// Ceiba: la giganta de la selva, con contrafuertes y copa por pisos.
fn ceiba(m: &mut Model, l: &mut Luck, age: f32) {
    let bark = hex(0xb0a48c);
    let h = 13.0 + 3.0 * age;
    limb(&mut m.wood, Tex::Bark, &bend(Vec3::NEG_Y * 0.5, Vec3::Y * h, Vec3::new(0.4, 0.0, 0.2), 6), 1.0, 0.55, 0.5, 12, bark);
    far_trunk(&mut m.far, Vec3::ZERO, Vec3::Y * h, 0.95, bark);
    // Raíces como tablas.
    for i in 0..7 {
        let a = i as f32 / 7.0 * TAU + l.side() * 0.25;
        let (d, len, up) = (round(a), l.span(1.9, 3.0), l.span(2.2, 4.0));
        let s = Vec3::new(-d.z, 0.0, d.x);
        m.wood.tex(Tex::Bark).surface(4, 4, true, |u, v| {
            let k = 1.0 - v;
            let side = s * ((u * TAU).cos() * (0.13 + 0.16 * v));
            d * (0.55 + len * k.powf(1.6)) + side + Vec3::Y * ((u * TAU).sin() * 0.18 + up * v * v - 0.25)
        }, |p, _| mix(darken(bark, 0.25), bark, (p.y / 2.5).clamp(0.0, 1.0)));
    }
    let mut tufts = vec![];
    for i in 0..9 {
        let a = i as f32 * 2.4 + l.side() * 0.3;
        let floor = (i % 3) as f32;
        let out = Vec3::Y * (h - 2.4 + floor * 1.7) + round(a) * (6.0 - floor * 1.4) * l.span(0.75, 1.0);
        limb(&mut m.wood, Tex::Bark, &bend(Vec3::Y * (h - 3.8 + floor * 1.2), out, Vec3::NEG_Y * 0.5, 4), 0.36, 0.12, 0.0, 6, bark);
        tufts.push(Tuft { at: out + Vec3::Y * 0.5, r: Vec3::new(2.7, 1.25, 2.7) * l.span(0.85, 1.12), c: mix(hex(0x3f8f3c), hex(0x67ad45), l.next()) });
    }
    tufts.push(Tuft { at: Vec3::Y * (h + 2.4), r: Vec3::new(3.2, 1.7, 3.2), c: hex(0x63ab46) });
    crown(m, &tufts, &Foliage { tex: Tex::Sprig, n: 24, size: 2.0, hang: 0.1, core: 0.78, fill: 1.0 }, l);
}

/// Árbol de copa en jarrón: varias ramas que se abren desde abajo. `c` son tres tonos y el de las
/// hojas que asoman.
fn vase(m: &mut Model, l: &mut Luck, age: f32, h: f32, c: [Color; 4], core: f32) {
    let bark = hex(0x8a7866);
    let h = h * (0.82 + 0.3 * age);
    let fork = Vec3::new(l.side() * 0.2, h * 0.26, l.side() * 0.2);
    limb(&mut m.wood, Tex::Bark, &bend(Vec3::NEG_Y * 0.3, fork, Vec3::X * 0.08, 3), 0.28, 0.20, 0.6, 7, bark);
    far_trunk(&mut m.far, Vec3::ZERO, Vec3::Y * h * 0.75, 0.22, bark);
    let n = 5 + (age * 2.0) as usize;
    let mut tufts = vec![];
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU + l.side() * 0.35;
        let out = fork + round(a) * l.span(1.5, 2.2) + Vec3::Y * h * l.span(0.50, 0.68);
        limb(&mut m.wood, Tex::Bark, &bend(fork - Vec3::Y * 0.1, out, -round(a) * 0.35, 4), 0.14, 0.05, 0.0, 5, bark);
        tufts.push(Tuft { at: out, r: Vec3::new(1.25, 0.95, 1.25) * l.span(0.82, 1.15), c: c[i % 3] });
        if i % 3 == 1 { tufts.push(Tuft { at: out * Vec3::new(0.55, 0.88, 0.55), r: Vec3::new(0.9, 0.6, 0.9), c: c[3] }) }
    }
    tufts.push(Tuft { at: Vec3::Y * (fork.y + h * 0.72), r: Vec3::new(1.35, 0.95, 1.35), c: c[2] });
    crown(m, &tufts, &Foliage { tex: Tex::Sprig, n: 14, size: 1.15, hang: 0.15, core, fill: 1.0 }, l);
}

/// Flamboyán: parasol bajo y muy ancho, encendido de flores.
fn flame(m: &mut Model, l: &mut Luck, age: f32) {
    let bark = hex(0x9c8a74);
    let h = 3.5 + 0.9 * age;
    let fork = Vec3::new(l.side() * 0.3, 1.5, l.side() * 0.3);
    limb(&mut m.wood, Tex::Bark, &bend(Vec3::NEG_Y * 0.3, fork, Vec3::Z * 0.12, 3), 0.33, 0.24, 0.7, 8, bark);
    far_trunk(&mut m.far, Vec3::ZERO, Vec3::Y * h, 0.24, bark);
    let n = 7;
    let mut tufts = vec![];
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU + l.side() * 0.25;
        let reach = (2.2 + 0.8 * age) * l.span(0.8, 1.1);
        let out = Vec3::Y * (h + l.side() * 0.25) + round(a) * reach;
        limb(&mut m.wood, Tex::Bark, &bend(fork - Vec3::Y * 0.1, out, Vec3::Y * 0.5 - round(a) * 0.3, 4), 0.16, 0.05, 0.0, 5, bark);
        // Verde por debajo, y por encima las flores.
        tufts.push(Tuft { at: out, r: Vec3::new(1.25, 0.42, 1.25), c: hex(0x5fa244) });
        tufts.push(Tuft { at: out + Vec3::Y * 0.42 - round(a) * 0.2, r: Vec3::new(1.15, 0.40, 1.15) * l.span(0.85, 1.1), c: mix(hex(0xe63c22), hex(0xff6a2a), l.next()) });
    }
    tufts.push(Tuft { at: Vec3::Y * (h + 0.85), r: Vec3::new(1.7, 0.5, 1.7), c: hex(0xf04e26) });
    crown(m, &tufts, &Foliage { tex: Tex::Sprig, n: 9, size: 1.1, hang: 0.0, core: 0.78, fill: 1.0 }, l);
}

/// Platanera: tallos jugosos y hojas enormes, rasgadas por el viento, con su racimo.
fn banana(m: &mut Model, l: &mut Luck, age: f32) {
    let stems = 2 + (age * 2.0) as usize;
    for k in 0..stems {
        let a = k as f32 * 2.3 + l.next();
        let foot = round(a) * if k == 0 { 0.0 } else { l.span(0.5, 0.9) };
        let h = if k == 0 { 2.5 } else { l.span(1.1, 2.0) };
        let top = foot + Vec3::new(l.side() * 0.2, h, l.side() * 0.2);
        limb(&mut m.wood, Tex::Linen, &[foot - Vec3::Y * 0.2, foot.lerp(top, 0.5), top], 0.19, 0.11, 0.3, 7, hex(0xa9b56a));
        let n = if k == 0 { 9 } else { 6 };
        for i in 0..n {
            let b = i as f32 * 2.4 + a;
            let (d, old) = (round(b), i as f32 / n as f32);
            let (len, wide) = (h * l.span(0.72, 0.92), l.span(0.50, 0.62));
            let side = Vec3::new(-d.z, 0.0, d.x);
            let (lift, droop) = (1.05 - 0.6 * old, 0.45 + 0.75 * old);
            let c = mix(hex(0x5a9a2c), hex(0x2f7428), old);
            let at = move |t: f32| top + d * len * (t - 0.18 * t * t) + Vec3::Y * len * (lift * t * (1.35 - t * 0.6) - droop * t * t);
            let blade = move |u: f32, v: f32, rip: f32| {
                let x = (u - 0.5) * 2.0;
                let t = 0.14 + 0.86 * v;
                let w = wide * 0.5 * (v * PI).sin().max(0.0).powf(0.45) * if v < 0.02 { 0.1 } else { 1.0 };
                // Jirones: cada tramo de borde cae lo suyo.
                let torn = rip * x.abs() * (v * 21.0 + b).sin() * 0.16;
                at(t) + side * x * w - Vec3::Y * (x.abs() * w * (0.35 + torn.abs() * 2.0)) + d * torn * 0.5
            };
            m.leaf.leaf(Tex::Cloth, 4, 5, |u, v| blade(u, v, 1.0), |p| ((p - top) * 0.4 + Vec3::Y).normalize(), |x, v| { let c = mix(darken(c, 0.25), c, (v * 2.0 + 0.3).min(1.0)); if x == 2 { lighten(c, 0.14) } else { c } });
            // De lejos, y para la sombra.
            if i % 2 == 0 {
                let f = Frond { len, wide: wide * 0.9, lift: lift * 0.9, droop: droop * 0.9, c };
                far_frond(&mut m.far, top, d, &f);
            }
        }
        if k == 0 {
            far_trunk(&mut m.far, foot, top, 0.15, hex(0xa9b56a));
            let d = round(a + 0.9);
            let hook = bend(top, top + d * 0.62 - Vec3::Y * 0.62, d * 0.1 + Vec3::Y * 0.28, 4);
            limb(&mut m.wood, Tex::Linen, &hook, 0.04, 0.03, 0.0, 5, hex(0x7f9a3c));
            for r in 0..4 {
                for j in 0..7 {
                    let b = j as f32 / 7.0 * TAU + r as f32 * 0.4;
                    let p = hook[4] + Vec3::Y * (0.10 - r as f32 * 0.13) + round(b) * 0.10;
                    m.wood.tex(Tex::Plain).ellipsoid_res(p + Vec3::Y * 0.03, Vec3::new(0.035, 0.085, 0.035), mix(hex(0xf4cf3a), hex(0xa9c744), r as f32 / 3.0), 4, 3);
                }
            }
            m.wood.tex(Tex::Plain).ellipsoid_res(hook[4] - Vec3::Y * 0.52, Vec3::new(0.08, 0.14, 0.08), hex(0x8a2f52), 7, 5);
        }
    }
}

/// Mata de bambú: cañas con nudos que se abren y se doblan por arriba.
fn bamboo(m: &mut Model, l: &mut Luck, age: f32) {
    let n = 9 + (age * 6.0) as usize;
    for i in 0..n {
        let a = i as f32 * 2.4 + l.side() * 0.2;
        let foot = round(a) * 0.16 * (i as f32).sqrt();
        let h = l.span(5.0, 7.2) + 1.2 * age;
        let lean = round(a) * l.span(0.5, 1.7);
        let pts: Vec<Vec3> = (0..=6).map(|k| { let t = k as f32 / 6.0; foot + lean * t * t * t + Vec3::Y * (h * (t - 0.07 * t * t * t) - 0.2) }).collect();
        let c = mix(hex(0x9fc24a), hex(0xc8c25a), l.next());
        let steps = 10usize;
        let at = |v: f32| { let x = v * 6.0; let k = (x as usize).min(5); pts[k].lerp(pts[k + 1], x - k as f32) };
        m.wood.tex(Tex::Plain).surface(4, steps, true, |u, v| {
            let knot = if ((v * steps as f32).round() as usize).is_multiple_of(2) { 1.25 } else { 0.95 };
            at(v) + round(-u * TAU) * 0.055 * (1.0 - 0.55 * v) * knot
        }, |p, _| mix(darken(c, 0.25), c, (p.y / 3.0).clamp(0.0, 1.0)));
        if i % 3 == 0 { far_trunk(&mut m.far, pts[0], pts[6], 0.07, c) }
        for k in 0..10 {
            let v = 0.34 + 0.66 * k as f32 / 9.0;
            let b = k as f32 * 2.1 + a;
            let s = l.span(0.85, 1.35);
            let d = (round(b) + Vec3::NEG_Y * l.span(0.3, 0.9)).normalize();
            let p = at(v) + d * s * 0.42;
            let c = mix(hex(0x6fae3e), hex(0xa6cc55), l.next());
            card(&mut m.leaf, Tex::Needles, p, d.any_orthonormal_vector(), d, s * 0.8, s, (round(b) + Vec3::Y).normalize(), c);
        }
        let t = Tuft { at: at(0.84), r: Vec3::new(0.62, 1.15, 0.62), c: hex(0x86b948) };
        if i % 3 == 0 { lump(&mut m.far, &Tuft { r: t.r * 1.15, ..t }, 1.0, 6, 5, 0.3) }
    }
}

/// Helecho arborescente: un tronco fino y oscuro con su ruedo de plumas.
fn tree_fern(m: &mut Model, l: &mut Luck, age: f32) {
    let h = 2.3 + 2.2 * age;
    let top = Vec3::new(l.side() * 0.5, h, l.side() * 0.5);
    limb(&mut m.wood, Tex::Thatch, &bend(Vec3::NEG_Y * 0.25, top, Vec3::X * 0.12, 4), 0.17, 0.13, 0.5, 7, hex(0x6b4a36));
    for g in [&mut m.far, &mut m.shade] { far_trunk(g, Vec3::ZERO, top, 0.14, hex(0x6b4a36)) }
    crown_of_fronds(m, l, top, &[(9, 1.0, 0.30), (8, 0.84, 0.62)], 2.15, 0.78, 0.52, [hex(0x4f9a3c), hex(0x86c04c)]);
}

/// Hojas en corona: por pisos, cuántas, cuánto miden y cuánto se levantan.
#[expect(clippy::too_many_arguments)]
fn crown_of_fronds(m: &mut Model, l: &mut Luck, top: Vec3, tiers: &[(usize, f32, f32)], len: f32, wide: f32, droop: f32, c: [Color; 2]) {
    for (k, (n, size, lift)) in tiers.iter().enumerate() {
        for i in 0..*n {
            let a = (i as f32 + 0.5 * k as f32) / *n as f32 * TAU + l.side() * 0.16;
            let f = Frond { len: len * size * l.span(0.88, 1.1), wide, lift: lift * l.span(0.85, 1.15), droop: droop * l.span(0.85, 1.2), c: mix(c[0], c[1], (0.35 * k as f32 + 0.55 * l.next()).min(1.0)) };
            frond(&mut m.leaf, top, round(a), &f, 6);
            far_frond(&mut m.shade, top - Vec3::Y * 0.08, round(a), &Frond { wide: f.wide * 0.8, ..f });
            if (i + k).is_multiple_of(2) {
                far_frond(&mut m.far, top, round(a), &f);
            }
        }
    }
}

/// Mangle: se sostiene sobre un manojo de raíces en arco.
fn mangrove(m: &mut Model, l: &mut Luck, age: f32) {
    let bark = hex(0x7d6654);
    let fork = Vec3::Y * 1.7;
    limb(&mut m.wood, Tex::Bark, &[Vec3::Y * 1.0, fork, Vec3::new(l.side() * 0.3, 2.9, l.side() * 0.3)], 0.17, 0.12, 0.0, 7, bark);
    for i in 0..(9 + (age * 4.0) as usize) {
        let a = i as f32 * 2.4 + l.side() * 0.3;
        let reach = l.span(0.8, 2.0);
        let from = Vec3::Y * l.span(1.0, 1.9);
        limb(&mut m.wood, Tex::Bark, &bend(from, round(a) * reach - Vec3::Y * 1.1, round(a) * reach * 0.32 + Vec3::Y * 0.35, 5), 0.065, 0.045, 0.0, 5, darken(bark, 0.1));
    }
    far_trunk(&mut m.far, Vec3::NEG_Y * 0.4, Vec3::Y * 2.6, 0.55, darken(bark, 0.25));
    let mut tufts = vec![];
    let n = 5 + (age * 2.0) as usize;
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU + l.side() * 0.3;
        let out = Vec3::Y * l.span(2.9, 3.7) + round(a) * l.span(1.1, 1.7);
        limb(&mut m.wood, Tex::Bark, &bend(fork, out, Vec3::ZERO, 2), 0.09, 0.04, 0.0, 5, bark);
        tufts.push(Tuft { at: out, r: Vec3::new(1.15, 0.72, 1.15) * l.span(0.85, 1.15), c: mix(hex(0x3c8048), hex(0x5c9c48), l.next()) });
    }
    tufts.push(Tuft { at: Vec3::Y * 4.1, r: Vec3::new(1.2, 0.8, 1.2), c: hex(0x559a4a) });
    crown(m, &tufts, &Foliage { tex: Tex::Sprig, n: 14, size: 1.0, hang: 0.0, core: 0.82, fill: 1.0 }, l);
}

/// Cocotero alto: el tronco sale torcido, se endereza y remata en penacho con cocos.
fn coconut(m: &mut Model, l: &mut Luck, age: f32) {
    let h = 6.4 + 3.4 * age;
    let lean = round(l.next() * TAU) * l.span(0.9, 2.9);
    let bark = hex(0xb89a78);
    let pts: Vec<Vec3> = (0..=9).map(|i| { let t = i as f32 / 9.0; lean * (t * (2.0 - t)).powf(1.3) + Vec3::Y * (h * t.powf(1.08) - 0.25) }).collect();
    let rows = 18;
    m.wood.tex(Tex::Bark).surface(8, rows, true, |u, v| {
        let k = (v * rows as f32).round() as usize;
        let p = pts[k / 2].lerp(pts[(k / 2 + 1).min(9)], if k % 2 == 1 { 0.5 } else { 0.0 });
        let r = (0.21 - 0.08 * v + 0.20 * (1.0 - v).powi(10)) * if k.is_multiple_of(2) { 1.07 } else { 0.95 };
        p + round(-u * TAU) * r
    }, |p, _| mix(darken(bark, 0.22), lighten(bark, 0.1), (p.y / h).clamp(0.0, 1.0)));
    let top = pts[9];
    for g in [&mut m.far, &mut m.shade] { limb(g, Tex::Bark, &[pts[0], pts[3], pts[6], top], 0.20, 0.12, 0.0, 4, bark) }
    crown_of_fronds(m, l, top + Vec3::Y * 0.05, &[(7, 1.0, 0.10), (8, 1.05, 0.48), (5, 0.82, 0.95)], 3.0, 1.15, 0.66, [hex(0x5b9c38), hex(0x9cc64c)]);
    // Una hoja seca que aún cuelga.
    frond(&mut m.leaf, top, round(l.next() * TAU), &Frond { len: 1.9, wide: 0.7, lift: -0.35, droop: 0.75, c: hex(0xb89a5c) }, 4);
    for i in 0..6 {
        let d = round(i as f32 * 1.05 + 0.3);
        m.wood.tex(Tex::Linen).ellipsoid_res(top + d * 0.24 - Vec3::Y * (0.18 + 0.08 * (i % 2) as f32), Vec3::new(0.14, 0.17, 0.14), if i % 3 == 0 { hex(0xa6b24a) } else { hex(0x8a5c34) }, 8, 6);
    }
}

/// Palmera baja de abanico, casi siempre en grupo.
fn fan_palm(m: &mut Model, l: &mut Luck, age: f32) {
    let stems = 1 + (age * 2.4) as usize;
    for k in 0..stems {
        let a = k as f32 * 2.4 + l.next();
        let foot = round(a) * if k == 0 { 0.0 } else { 0.5 };
        let top = foot + round(a) * 0.35 + Vec3::Y * if k == 0 { l.span(1.4, 2.2) } else { l.span(0.5, 1.1) };
        limb(&mut m.wood, Tex::Thatch, &bend(foot - Vec3::Y * 0.2, top, Vec3::ZERO, 3), 0.17, 0.15, 0.2, 7, hex(0x8f6d4a));
        far_trunk(&mut m.far, foot, top, 0.15, hex(0x8f6d4a));
        for i in 0..11 {
            let b = i as f32 * 2.4;
            let up = 1.15 - 1.5 * i as f32 / 11.0;
            let d = (round(b) + Vec3::Y * up).normalize();
            let hub = top + d * l.span(0.62, 0.85);
            m.wood.tex(Tex::Plain).stem(&[top, hub], |_| 0.018, hex(0x9dbb55));
            let side = Vec3::Y.cross(d).normalize_or(Vec3::X);
            // El pecíolo sube y la hoja se vence.
            let d = (d - Vec3::Y * (0.95 - 0.35 * up)).normalize();
            let face = d.cross(side).normalize();
            let c = mix(hex(0x4a8f40), hex(0x79ab4c), l.next());
            let r = l.span(0.62, 0.78);
            const RAYS: usize = 14;
            let rim = |u: f32, k: f32| {
                let s = (u - 0.5) * 4.1;
                hub + (d * s.cos() + side * s.sin()) * r * k - Vec3::Y * 0.16 * k * k + face * if ((u * RAYS as f32).round() as usize).is_multiple_of(2) { 0.03 } else { -0.03 } * k
            };
            m.leaf.leaf(Tex::Cloth, RAYS, 2, |u, v| {
                let odd = !((u * RAYS as f32).round() as usize).is_multiple_of(2);
                rim(u, [0.02, 0.62, if odd { 0.66 } else { 1.0 }][(v * 2.0).round() as usize])
            }, |p| ((p - top) * 0.7 + Vec3::Y * 0.6).normalize(), |_, v| mix(darken(c, 0.3), c, (v * 1.6).min(1.0)));
            for s in [1.0, -1.0] {
                m.far.tex(Tex::Leaf).surface(1, 1, false, |u, v| hub + (d * (v * 0.9 - 0.1) + side * (s * (u - 0.5) * 1.5 * v)) * r, |_, _| c);
            }
        }
    }
}

/// Laurel: el frondoso de la isla, ancho, de ramas abiertas.
fn laurel(m: &mut Model, l: &mut Luck, age: f32) {
    let h = 4.0 + 2.1 * age;
    let fork = Vec3::new(l.side() * 0.35, h * l.span(0.34, 0.48), l.side() * 0.35);
    limb(&mut m.wood, Tex::Bark, &bend(Vec3::NEG_Y * 0.3, fork, Vec3::new(l.side(), 0.0, l.side()) * 0.15, 3), 0.27 + 0.12 * age, 0.2, 0.7, 8, BARK);
    far_trunk(&mut m.far, Vec3::ZERO, Vec3::Y * h * 0.8, 0.27, BARK);
    let n = 4 + (age * 3.0) as usize;
    let tone = [hex(0x4f9a3c), hex(0x66ab42), hex(0x7db648)][(l.next() * 2.99) as usize];
    let mut tufts = vec![];
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU + l.side() * 0.5;
        let out = Vec3::Y * h * l.span(0.72, 1.0) + round(a) * l.span(1.1, 1.9) * (0.75 + 0.35 * age);
        limb(&mut m.wood, Tex::Bark, &bend(fork - Vec3::Y * 0.15, out, Vec3::NEG_Y * 0.2, 3), 0.15, 0.06, 0.0, 5, BARK);
        tufts.push(Tuft { at: out, r: Vec3::new(1.35, 1.02, 1.35) * l.span(0.78, 1.15), c: mix(tone, hex(0x8fbf4c), 0.3 * l.next()) });
    }
    tufts.push(Tuft { at: Vec3::new(l.side() * 0.4, h * 1.2, l.side() * 0.4), r: Vec3::new(1.5, 1.1, 1.5), c: lighten(tone, 0.04) });
    crown(m, &tufts, &Foliage { tex: Tex::Sprig, n: 17, size: 1.25, hang: 0.05, core: 0.82, fill: 1.0 }, l);
}

/// Drago: tronco liso que se abre en brazos gordos, cada uno con su erizo de hojas.
fn drago(m: &mut Model, l: &mut Luck, age: f32) {
    let bark = hex(0xb3a794);
    let fork = Vec3::Y * (1.8 + 0.9 * age);
    limb(&mut m.wood, Tex::Linen, &[Vec3::NEG_Y * 0.3, fork * 0.5, fork], 0.42 + 0.12 * age, 0.34, 0.4, 10, bark);
    far_trunk(&mut m.far, Vec3::ZERO, Vec3::Y * 3.6, 0.36, bark);
    let mut tufts = vec![];
    let n = 5 + (age * 2.0) as usize;
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU + l.side() * 0.2;
        let mid = fork + round(a) * 0.75 + Vec3::Y * l.span(0.7, 1.0);
        limb(&mut m.wood, Tex::Linen, &bend(fork - Vec3::Y * 0.25, mid, round(a) * 0.15, 3), 0.20, 0.14, 0.0, 6, bark);
        for s in [-0.5f32, 0.5] {
            let out = mid + round(a + s) * l.span(0.65, 0.95) + Vec3::Y * l.span(0.7, 1.05);
            limb(&mut m.wood, Tex::Linen, &bend(mid - Vec3::Y * 0.08, out, round(a + s) * 0.10, 2), 0.13, 0.10, 0.0, 6, bark);
            tufts.push(Tuft { at: out + Vec3::Y * 0.22, r: Vec3::new(0.62, 0.42, 0.62), c: mix(hex(0x5f9a66), hex(0x86b078), l.next()) });
        }
    }
    tufts.push(Tuft { at: fork + Vec3::Y * 1.75, r: Vec3::new(1.0, 0.34, 1.0), c: hex(0x6f9f6c) });
    crown(m, &tufts, &Foliage { tex: Tex::Needles, n: 11, size: 1.15, hang: 0.0, core: 0.74, fill: 1.0 }, l);
}

/// Pino de la montaña: alto y estrecho, por pisos desiguales.
fn high_pine(m: &mut Model, l: &mut Luck, age: f32) {
    let bark = hex(0x94593f);
    let h = 7.2 + 5.0 * age;
    let top = Vec3::new(l.side() * 0.5, h, l.side() * 0.5);
    limb(&mut m.wood, Tex::Bark, &bend(Vec3::NEG_Y * 0.3, top, Vec3::new(l.side(), 0.0, l.side()) * 0.25, 5), 0.24 + 0.09 * age, 0.06, 0.6, 7, bark);
    far_trunk(&mut m.far, Vec3::ZERO, top * 0.9, 0.22, bark);
    let floors = 4 + (age * 2.0) as usize;
    let c = mix(hex(0x3d7f4a), hex(0x578f48), l.next());
    let mut tufts = vec![];
    for k in 0..floors {
        let v = 0.34 + 0.62 * k as f32 / floors as f32;
        let wide = (1.75 + 0.3 * age) * (1.12 - v) * 1.35;
        for i in 0..3 {
            let a = i as f32 * 2.094 + k as f32 * 1.1 + l.side() * 0.4;
            let out = top * Vec3::new(v, v, v) + round(a) * wide * l.span(0.55, 0.85);
            limb(&mut m.wood, Tex::Bark, &[top * v - Vec3::Y * 0.1, out], 0.06, 0.03, 0.0, 4, bark);
            tufts.push(Tuft { at: out, r: Vec3::new(0.95, 0.46, 0.95) * (0.55 + 0.35 * wide), c: mix(darken(c, 0.1), lighten(c, 0.08), v * 0.6 + 0.4 * l.next()) });
        }
    }
    tufts.push(Tuft { at: top, r: Vec3::new(0.5, 0.85, 0.5), c: lighten(c, 0.08) });
    crown(m, &tufts, &Foliage { tex: Tex::Needles, n: 9, size: 1.25, hang: 0.12, core: 0.70, fill: 1.75 }, l);
}

/// Sauce: una cabellera que llega casi al suelo.
fn willow(m: &mut Model, l: &mut Luck, age: f32) {
    let h = 4.4 + 1.2 * age;
    let fork = Vec3::new(l.side() * 0.3, h * 0.5, l.side() * 0.3);
    limb(&mut m.wood, Tex::Bark, &bend(Vec3::NEG_Y * 0.3, fork, Vec3::X * 0.15, 3), 0.36, 0.24, 0.6, 8, BARK);
    far_trunk(&mut m.far, Vec3::ZERO, Vec3::Y * h * 0.8, 0.28, BARK);
    let mut tufts = vec![];
    let c = hex(0x93bd4e);
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU + l.side() * 0.3;
        let out = Vec3::Y * h * l.span(0.86, 1.0) + round(a) * 1.5;
        limb(&mut m.wood, Tex::Bark, &bend(fork, out, Vec3::Y * 0.25, 3), 0.14, 0.05, 0.0, 5, BARK);
        tufts.push(Tuft { at: out, r: Vec3::new(1.15, 0.8, 1.15), c });
        // Las ramas que cuelgan, en dos ruedos.
        for j in 0..5 {
            let b = a + (j as f32 - 2.0) * 0.21 + l.side() * 0.06;
            let reach = l.span(1.9, 2.75);
            let (top, len) = (h * l.span(0.86, 1.0), l.span(2.0, 3.3));
            let d = round(b);
            let n = (d + Vec3::Y * 0.5).normalize();
            let tint = mix(hex(0x7fae44), hex(0xb0cf5e), l.next());
            m.leaf.ribbon(Tex::Frond, 3, |u, v| d * (reach + 0.35 * (v * 2.2).sin()) + Vec3::new(-d.z, 0.0, d.x) * (u - 0.5) * 0.95 + Vec3::Y * (top - len * v), |_| n, |v| mix(tint, darken(tint, 0.2), v));
        }
        lump(&mut m.far, &Tuft { at: Vec3::Y * h * 0.62 + round(a) * 1.75, r: Vec3::new(0.95, 1.5, 0.95), c }, 1.0, 6, 4, 0.3);
        lump(&mut m.wood, &Tuft { at: Vec3::Y * h * 0.66 + round(a) * 1.55, r: Vec3::new(0.7, 1.2, 0.7), c }, 1.0, 6, 4, 0.5);
    }
    tufts.push(Tuft { at: Vec3::Y * h * 1.06, r: Vec3::new(1.6, 0.85, 1.6), c: lighten(c, 0.05) });
    crown(m, &tufts, &Foliage { tex: Tex::Sprig, n: 11, size: 1.05, hang: 0.3, core: 0.85, fill: 1.0 }, l);
}

/// Naranjo de jardín: copa redonda con sus naranjas.
fn orange(m: &mut Model, l: &mut Luck, age: f32) {
    let h = 1.9 + 0.5 * age;
    limb(&mut m.wood, Tex::Bark, &bend(Vec3::NEG_Y * 0.2, Vec3::Y * h * 0.8, Vec3::X * 0.06, 3), 0.13, 0.09, 0.5, 6, BARK);
    far_trunk(&mut m.far, Vec3::ZERO, Vec3::Y * h * 0.8, 0.11, BARK);
    let c = hex(0x3f8b3c);
    let tufts = [
        Tuft { at: Vec3::new(0.0, h + 0.35, 0.0), r: Vec3::new(1.0, 0.86, 1.0), c },
        Tuft { at: Vec3::new(0.42, h + 0.1, 0.25), r: Vec3::new(0.7, 0.62, 0.7), c: lighten(c, 0.05) },
        Tuft { at: Vec3::new(-0.38, h + 0.15, -0.28), r: Vec3::new(0.72, 0.62, 0.72), c },
    ];
    crown(m, &tufts, &Foliage { tex: Tex::Sprig, n: 17, size: 0.78, hang: 0.0, core: 0.88, fill: 1.0 }, l);
    for i in 0..(10 + (age * 6.0) as usize) {
        let d = sphere_dir(i as f32 * 0.382, 0.24 + 0.5 * l.next());
        m.wood.tex(Tex::Plain).ellipsoid_res(tufts[0].at - Vec3::Y * 0.1 + d * Vec3::new(1.13, 0.90, 1.13), Vec3::splat(0.085), hex(0xff9420), 7, 5);
    }
}

/// Tronco seco, blanqueado por el sol y la ceniza.
fn snag(m: &mut Model, l: &mut Luck, age: f32) {
    let c = hex(0xb5a898);
    let h = 3.0 + 2.2 * age;
    let top = Vec3::new(l.side() * 0.6, h, l.side() * 0.6);
    limb(&mut m.wood, Tex::Bark, &bend(Vec3::NEG_Y * 0.3, top, Vec3::new(l.side(), 0.0, l.side()) * 0.35, 5), 0.27, 0.05, 0.9, 7, c);
    far_trunk(&mut m.far, Vec3::ZERO, top, 0.18, c);
    for i in 0..5 {
        let v = 0.42 + 0.11 * i as f32;
        let a = i as f32 * 2.4 + l.next();
        let (from, len) = (top * v, l.span(0.7, 1.5) * (1.15 - v * 0.6));
        let out = from + round(a) * len + Vec3::Y * len * 0.75;
        limb(&mut m.wood, Tex::Bark, &bend(from, out, round(a + 1.2) * 0.14, 3), 0.085, 0.02, 0.0, 5, c);
        if i % 2 == 0 { limb(&mut m.wood, Tex::Bark, &[from.lerp(out, 0.55), out + round(a + 1.4) * 0.5], 0.035, 0.012, 0.0, 4, c) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada especie tiene su silueta: ninguna se confunde con otra a contraluz.
    #[test]
    fn every_species_has_its_own_outline() {
        // La anchura a doce alturas, con la altura total como unidad.
        let shape = |k: Tree| {
            let m = model(k, 0);
            let pts: Vec<Vec3> = m.wood.points().iter().chain(m.leaf.points()).copied().collect();
            let h = pts.iter().map(|p| p.y).fold(0.0, f32::max);
            let mut wide = [0.0f32; 13];
            for p in &pts {
                let b = (p.y.max(0.0) / h * 11.0) as usize;
                wide[b] = wide[b].max(p.xz().length() / h);
            }
            wide[12] = h / 12.0;
            wide
        };
        let all: Vec<_> = Tree::ALL.iter().map(|k| (*k, shape(*k))).collect();
        for (i, (a, s)) in all.iter().enumerate() {
            for (b, t) in &all[..i] {
                let gap = s.iter().zip(t).map(|(x, y)| (x - y).powi(2)).sum::<f32>().sqrt();
                assert!(gap > 0.12, "{a:?} y {b:?} se parecen: {gap}");
            }
        }
    }

    #[test]
    fn trees_are_sound_light_and_fit_their_body() {
        for k in Tree::ALL {
            for f in 0..k.forms() {
                let m = model(k, f);
                assert!(m.wood.sound() && m.leaf.sound() && m.far.sound(), "{k:?} {f}");
                let (near, far) = (m.wood.triangles() + m.leaf.triangles(), m.far.triangles());
                let most = if k == Tree::Ceiba { 3000 } else { 2400 };
                assert!(near < most && far < 800, "{k:?} {f}: {near} y {far} triángulos");
                // La copa contra la que se choca está donde está la que se ve.
                let (_, high, wide) = k.body();
                let (lo, hi) = m.far.bounds();
                println!("{k:?} {f}: alto {:.1} de {high} ancho {:.1} de {wide}, {near}/{far}/{}/{}", hi.y, (hi.xz() - lo.xz()).max_element() / 2.0, m.dot.triangles(), m.shade.triangles());
                assert!(hi.y > high && hi.y < high * 2.4, "{k:?} {f}: {hi}");
                assert!((hi.xz() - lo.xz()).max_element() / 2.0 > wide * 0.45, "{k:?} {f}: {lo} {hi}");
            }
        }
    }
}
