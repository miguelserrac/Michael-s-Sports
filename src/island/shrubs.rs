//! Lo que crece por debajo de los árboles, en metros: arbustos, que se plantan una vez, y matas de
//! sotobosque (`Patch`), de unos tres metros y medio de ancho, que `meadow` reparte alrededor de quien mira.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::trees::{Luck, Model};
use crate::geo::*;
use crate::textures::Tex;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shrub {
    /// Mata redonda del bosque.
    Round,
    /// Hibisco, adelfa y buganvilla: con flores.
    Bloom,
    Lavender,
    Agave,
    /// Chumbera, con higos.
    Prickly,
    /// Matorral seco de la ladera.
    Scrub,
    /// Helecho grande.
    Fern,
    /// Hojas anchas de la selva.
    Broad,
    /// Tronco caído, con musgo y setas.
    Log,
    /// Carrizo de la orilla.
    Reeds,
}

impl Shrub {
    #[cfg(test)]
    pub const ALL: [Shrub; 10] = [Shrub::Round, Shrub::Bloom, Shrub::Lavender, Shrub::Agave, Shrub::Prickly, Shrub::Scrub, Shrub::Fern, Shrub::Broad, Shrub::Log, Shrub::Reeds];

    pub fn forms(self) -> usize {
        match self { Shrub::Round => 3, Shrub::Bloom => 4, _ => 2 }
    }
}

fn round(a: f32) -> Vec3 {
    Vec3::new(a.cos(), 0.0, a.sin())
}

/// Masa de ramilletes sobre un bulto oscuro.
fn mound(m: &mut Model, l: &mut Luck, t: Tex, at: Vec3, r: Vec3, n: usize, size: f32, c: [Color; 2], petals: Option<Color>) {
    let s = at.dot(Vec3::new(3.1, 1.7, 2.3));
    m.wood.tex(Tex::Leaf).surface(7, 5, true, |u, v| {
        let d = sphere_dir(u, v);
        at + d * r * 0.82 * (1.0 + 0.16 * (d.x * 4.0 + d.z * 5.0 + s).sin())
    }, |_, n| mix(darken(c[0], 0.55), c[0], (0.4 + 0.5 * n.y).clamp(0.0, 1.0)));
    for i in 0..n {
        let y = 1.0 - 1.15 * (i as f32 + 0.5) / n as f32;
        let a = i as f32 * 2.399_963 + s;
        let d = Vec3::new(a.cos() * (1.0 - y * y).sqrt(), y, a.sin() * (1.0 - y * y).sqrt());
        let p = at + d * r * l.span(0.80, 1.02);
        let face = (d + Vec3::new(l.side(), l.side(), l.side()) * 0.75).normalize_or(Vec3::Y);
        let up = (Vec3::Y + round(l.next() * TAU) * 0.6).normalize();
        let up = (up - face * up.dot(face)).normalize_or(face.any_orthonormal_vector());
        let k = size * l.span(0.8, 1.2);
        let flower = petals.filter(|_| i % 3 == 0 && y > -0.05);
        let tint = flower.unwrap_or_else(|| mix(c[0], c[1], (0.35 + 0.4 * y + 0.35 * l.next()).clamp(0.0, 1.0)));
        let p = if flower.is_some() { p + d * 0.05 } else { p };
        let x = face.cross(up) * k / 2.0;
        let yy = up * k / 2.0;
        m.leaf.cut(t, [p - x - yy, p + x - yy, p + x + yy, p - x + yy], (d + Vec3::Y * 0.5).normalize(), [darken(tint, 0.2), tint]);
    }
}

/// Hoja larga y recia que sale del suelo.
fn spear(g: &mut Geo, at: Vec3, d: Vec3, len: f32, wide: f32, rise: f32, droop: f32, c: [Color; 2]) {
    let side = Vec3::new(-d.z, 0.0, d.x);
    let pos = |t: f32| at + d * len * t * (1.0 - 0.15 * t) + Vec3::Y * len * (rise * t - droop * t * t);
    g.leaf(Tex::Cloth, 2, 4, |u, v| {
        let x = (u - 0.5) * 2.0;
        pos(v) + side * x * wide * 0.5 * (1.0 - v).powf(0.55) * (0.65 + 1.1 * v).min(1.0) + Vec3::Y * x.abs() * wide * 0.16
    }, |p| ((p - at) * 0.8 + Vec3::Y * len * 0.5).normalize(), |x, v| mix(c[0], c[1], if x == 1 { v * 0.8 } else { 0.35 + 0.65 * v }));
}

fn fern(g: &mut Geo, l: &mut Luck, at: Vec3, n: usize, len: f32, c: [Color; 2], steps: usize) {
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU + l.side() * 0.3;
        let (d, k) = (round(a), len * l.span(0.75, 1.1));
        let side = Vec3::new(-d.z, 0.0, d.x);
        let (rise, droop) = (l.span(0.85, 1.25), l.span(0.75, 1.05));
        let tint = mix(c[0], c[1], l.next());
        g.ribbon(Tex::Frond, steps, |u, v| {
            let x = (u - 0.5) * 2.0;
            at + d * k * v * (1.0 - 0.12 * v) + side * x * k * 0.17 + Vec3::Y * (k * (rise * v - droop * v * v) - x.abs() * k * 0.05)
        }, |p| ((p - at) * 0.6 + Vec3::Y * k).normalize(), |v| mix(darken(tint, 0.35), tint, (v * 1.8 + 0.1).min(1.0)));
    }
}

fn mushroom(g: &mut Geo, at: Vec3, k: f32, c: Color) {
    g.tex(Tex::Plain).stem(&[at - Vec3::Y * 0.02, at + Vec3::Y * 0.11 * k], |_| 0.018 * k, hex(0xf2e6d2));
    g.surface(8, 3, true, |u, v| {
        let (r, y) = [(0.0, 0.075), (0.075, 0.085), (0.055, 0.135), (0.0, 0.16)][(v * 3.0).round() as usize];
        at + round(-u * TAU) * r * k + Vec3::Y * y * k
    }, |_, n| if n.y > -0.2 { c } else { hex(0xf2e0c8) });
}

pub fn shrub(kind: Shrub, form: usize) -> Model {
    let mut m = Model::default();
    let mut luck = Luck::new(kind as u32 * 131 + form as u32 * 17 + 900);
    let l = &mut luck;
    match kind {
        Shrub::Round => {
            let c = [[hex(0x4a8f3a), hex(0x86bd4c)], [hex(0x3c8244), hex(0x6aa84c)], [hex(0x568a38), hex(0x8fb24a)]][form % 3];
            for i in 0..3 {
                let a = i as f32 * 2.1 + form as f32;
                let r = l.span(0.50, 0.78);
                mound(&mut m, l, Tex::Sprig, round(a) * 0.5 + Vec3::Y * r * 0.62, Vec3::new(r * 1.1, r, r * 1.1), 11, 0.78, c, None);
            }
        }
        Shrub::Bloom => {
            let petals = [hex(0xff4f7a), hex(0xfff2f4), hex(0xd23fa8), hex(0xff8a3c)][form % 4];
            for i in 0..3 {
                let a = i as f32 * 2.1 + form as f32;
                let r = l.span(0.55, 0.8);
                mound(&mut m, l, Tex::Sprig, round(a) * 0.45 + Vec3::Y * r * 0.8, Vec3::new(r, r * 1.1, r), 15, 0.62, [hex(0x3f8a3c), hex(0x72ae46)], Some(petals));
            }
        }
        Shrub::Lavender => {
            mound(&mut m, l, Tex::Needles, Vec3::Y * 0.22, Vec3::new(0.58, 0.36, 0.58), 9, 0.6, [hex(0x6d8f6a), hex(0x9db58a)], None);
            for i in 0..26 {
                let a = i as f32 * 2.4;
                let r = 0.09 * (i as f32).sqrt();
                let p = round(a) * r;
                let top = p * 1.7 + Vec3::Y * (0.78 - 0.5 * r);
                let d = (top - p).normalize();
                m.leaf.ribbon(Tex::Cloth, 1, |u, v| p.lerp(top, v) + d.any_orthonormal_vector() * (u - 0.5) * 0.02, |_| Vec3::Y, |_| hex(0x7fa070));
                m.leaf.ribbon(Tex::Needles, 1, |u, v| top + d * (v * 0.34 - 0.12) + Quat::from_axis_angle(d, a) * d.any_orthonormal_vector() * (u - 0.5) * 0.20, |_| (d + Vec3::Y * 0.5).normalize(), |v| mix(hex(0x6f4fc0), hex(0xb092f0), v));
            }
        }
        Shrub::Agave => {
            let c = [[hex(0x5f8f86), hex(0xa9c9b0)], [hex(0x6a9660), hex(0xc4cf86)]][form % 2];
            for i in 0..19 {
                let k = i as f32 / 19.0;
                spear(&mut m.leaf, Vec3::Y * 0.05, round(i as f32 * 2.4), 1.05 - 0.35 * k, 0.20, 0.35 + 1.5 * k, 0.28 - 0.1 * k, c);
            }
            m.wood.tex(Tex::Leaf).surface(7, 3, true, |u, v| round(-u * TAU) * 0.52 * (1.0 - v) + Vec3::Y * (0.02 + 0.5 * v), |_, _| darken(c[0], 0.3));
        }
        Shrub::Prickly => {
            let mut pad = |at: Vec3, up: Vec3, a: f32, k: f32| {
                let c = mix(hex(0x5f9a58), hex(0x92b860), l.next());
                let q = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(a);
                m.wood.tex(Tex::Leather).surface(7, 4, true, |u, v| { let d = sphere_dir(u, v); at + q * ((d + Vec3::Y * 0.9) * Vec3::new(0.24, 0.30, 0.065) * k) }, |_, n| mix(darken(c, 0.25), c, (0.5 + 0.5 * n.y).clamp(0.0, 1.0)));
                for s in [-0.6f32, 0.1, 0.7] {
                    if l.next() < 0.5 { m.wood.tex(Tex::Plain).ellipsoid_res(at + q * Vec3::new(0.20 * s.sin() * k, (0.27 + 0.30 * s.cos()) * k, 0.0), Vec3::new(0.035, 0.05, 0.035), hex(0xe2486a), 5, 4); }
                }
                at + up * 0.52 * k
            };
            for i in 0..3 {
                let a = i as f32 * 2.2 + form as f32;
                let one = pad(round(a) * 0.28 - Vec3::Y * 0.1, (Vec3::Y + round(a) * 0.3).normalize(), a, 1.2);
                for s in [-0.6f32, 0.6] {
                    let two = pad(one + round(a + 1.57) * s * 0.14, (Vec3::Y + round(a + 1.57) * s + round(a) * 0.3).normalize(), a + s, 1.0);
                    if s > 0.0 || i == 0 { pad(two, (Vec3::Y * 1.2 + round(a + 1.57) * s * 0.5).normalize(), a - s, 0.8); }
                }
            }
        }
        Shrub::Scrub => {
            let c = [[hex(0x8a8f52), hex(0xb9b36a)], [hex(0x7d8a5c), hex(0xa8ad72)]][form % 2];
            for i in 0..3 {
                let a = i as f32 * 2.1 + form as f32;
                let r = l.span(0.34, 0.5);
                mound(&mut m, l, Tex::Needles, round(a) * 0.42 + Vec3::Y * r * 0.5, Vec3::new(r * 1.2, r * 0.85, r * 1.2), 9, 0.66, c, None);
            }
        }
        Shrub::Fern => {
            let c = [hex(0x3f8a3a), hex(0x86bd4c)];
            fern(&mut m.leaf, l, Vec3::ZERO, 11, 1.25, c, 4);
            fern(&mut m.leaf, l, Vec3::Y * 0.05, 7, 0.85, [hex(0x6aaa42), hex(0xa4cf5a)], 3);
            m.wood.tex(Tex::Leaf).surface(6, 2, true, |u, v| round(-u * TAU) * 0.5 * (1.0 - v) + Vec3::Y * 0.3 * v, |_, _| hex(0x2c5f2c));
        }
        Shrub::Broad => {
            // Hojas en forma de corazón sobre tallos largos.
            let c = [[hex(0x23662f), hex(0x4c9638)], [hex(0x2c7038), hex(0xb8406a)]][form % 2];
            for i in 0..13 {
                let a = i as f32 * 2.4 + l.side() * 0.2;
                let d = round(a);
                let h = l.span(0.45, 1.15);
                let hub = d * l.span(0.25, 0.75) + Vec3::Y * h;
                m.leaf.ribbon(Tex::Cloth, 2, |u, v| (d * 0.05).lerp(hub, v) + Vec3::Y * 0.10 * (v * PI).sin() + Vec3::new(-d.z, 0.0, d.x) * (u - 0.5) * 0.035, |_| Vec3::Y, |_| hex(0x5f9a42));
                let (len, side) = (l.span(0.50, 0.74), Vec3::new(-d.z, 0.0, d.x));
                m.leaf.leaf(Tex::Cloth, 4, 5, |u, v| {
                    let x = (u - 0.5) * 2.0;
                    let w = [0.42, 0.78, 0.84, 0.66, 0.36, 0.0][(v * 5.0).round() as usize] * 0.62;
                    hub + d * len * (v - 0.22 - 0.16 * x.abs() * (1.0 - v).powi(4)) + side * x * w * len + Vec3::Y * len * (0.10 * x.abs() - 0.55 * v * v + 0.05)
                }, |p| (Vec3::Y + d * 0.35 + (p - hub) * 0.4).normalize(), |x, v| mix(c[0], c[1], if x == 2 { 0.75 } else { 0.10 + 0.25 * v }));
            }
            m.wood.tex(Tex::Leaf).surface(6, 2, true, |u, v| round(-u * TAU) * 0.42 * (1.0 - 0.9 * v) + Vec3::Y * 0.34 * v, |_, _| hex(0x1f4a26));
        }
        Shrub::Log => {
            let (len, r) = (l.span(1.9, 2.7), 0.27);
            let bark = hex(0x7a5f48);
            m.wood.tex(Tex::Bark).surface(10, 6, true, |u, v| {
                let a = u * TAU;
                Vec3::new((v - 0.5) * 2.0 * len * 0.6, r * 0.75 + a.sin() * r * (1.0 - 0.18 * v), a.cos() * r * (1.0 - 0.18 * v) + 0.12 * (v * 3.0).sin())
            }, |p, n| mix(darken(bark, 0.3), mix(bark, hex(0x6f9a3e), 0.75 * crate::island::relief::smooth(0.35, 0.8, n.y) * (0.6 + 0.4 * (p.x * 3.0).sin())), (0.5 + 0.5 * n.y).clamp(0.0, 1.0)));
            for s in [-1.0f32, 1.0] {
                let rim: Vec<Vec3> = (0..10).map(|k| { let a = s * k as f32 / 10.0 * TAU; Vec3::new(s * len * 0.6, r * 0.75 + a.sin() * r * 0.9, a.cos() * r * 0.9 + if s > 0.0 { 0.017 } else { 0.0 }) }).collect();
                m.wood.tex(Tex::Wood).fan(Vec3::new(s * len * 0.6, r * 0.75, 0.0), &rim, |_| Vec3::X * s, hex(0xcaa26e));
            }
            for i in 0..5 {
                let x = l.side() * len * 0.5;
                mushroom(&mut m.wood, Vec3::new(x, r * 1.55 - 0.03, l.side() * 0.12), l.span(0.8, 1.5), [hex(0xe8643c), hex(0xf0b04a)][(i + form) % 2]);
            }
            fern(&mut m.leaf, l, Vec3::new(-len * 0.3, 0.0, 0.34), 6, 0.6, [hex(0x4a9440), hex(0x86bd4c)], 3);
        }
        Shrub::Reeds => {
            for i in 0..26 {
                let a = i as f32 * 2.4;
                let p = round(a) * 0.15 * (i as f32).sqrt() - Vec3::Y * 0.4;
                let h = l.span(1.5, 2.5);
                let d = round(a + l.side());
                let c = mix(hex(0x6c9a44), hex(0xb0b862), l.next());
                m.leaf.ribbon(Tex::Cloth, 3, |u, v| p + d * 0.35 * v * v * h * 0.5 + Vec3::new(-d.z, 0.0, d.x) * (u - 0.5) * 0.05 * (1.05 - v) + Vec3::Y * h * v, |_| (Vec3::Y + d).normalize(), |v| mix(darken(c, 0.35), c, v));
                if i % 4 == 0 { m.wood.tex(Tex::Cloth).capsule(p + d * 0.14 * h + Vec3::Y * h * 0.92, p + d * 0.16 * h + Vec3::Y * (h * 0.92 + 0.2), 0.035, 0.03, hex(0x8a5a38)); }
            }
        }
    }
    m
}

/// Una mata de sotobosque.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Patch {
    /// Hierba alta y suelta.
    Grass,
    /// La misma, con margaritas, amapolas, campanillas o botones de oro.
    Meadow,
    Ferns,
    /// Hojas caídas, ramitas y setas.
    Litter,
    /// Hojas anchas a ras de suelo.
    Jungle,
    /// Pinocha con piñas.
    Cones,
    /// Hierba seca con piedras.
    Dry,
    /// Barrón de las dunas.
    Dune,
    /// Piedras volcánicas y alguna mata.
    Cinder,
}

impl Patch {
    pub const ALL: [Patch; 9] = [Patch::Grass, Patch::Meadow, Patch::Ferns, Patch::Litter, Patch::Jungle, Patch::Cones, Patch::Dry, Patch::Dune, Patch::Cinder];

    pub fn forms(self) -> usize {
        match self { Patch::Grass => 3, Patch::Meadow => 5, _ => 2 }
    }
}

const WIDE: f32 = 1.9;

/// Sitios repartidos por la mata.
fn spots(l: &mut Luck, n: usize) -> Vec<Vec3> {
    (0..n).map(|i| round(i as f32 * 2.399_963 + l.side() * 0.4) * WIDE * ((i as f32 + 0.5) / n as f32).sqrt()).collect()
}

/// Hierba: `n` manojos recortados, lo que miden y sus colores. La luz les da como al suelo.
fn blades(g: &mut Geo, l: &mut Luck, n: usize, h: [f32; 2], c: [Color; 2]) {
    for p in spots(l, n) {
        let c = mix(c[0], c[1], l.next());
        let (a, high) = (l.next() * TAU, l.span(h[0], h[1]));
        let (x, lean) = (round(a) * l.span(0.36, 0.52), round(a + 1.57) * l.side() * 0.22 * high);
        let p = p - Vec3::Y * 0.05 * high;
        g.cut(Tex::Blades, [p - x, p + x, p + x + lean + Vec3::Y * high, p - x + lean + Vec3::Y * high], Vec3::Y, [darken(c, 0.10), c]);
    }
}

/// Flor abierta hacia el cielo, de `n` pétalos.
fn bloom(g: &mut Geo, at: Vec3, r: f32, n: usize, c: Color, eye: Color, turn: f32) {
    let tilt = Quat::from_rotation_arc(Vec3::Y, (Vec3::Y * 2.0 + round(turn)).normalize());
    let rim: Vec<Vec3> = (0..n * 2).map(|k| at + tilt * (round(-(k as f32) / (n * 2) as f32 * TAU) * if k % 2 == 0 { r } else { r * 0.52 } + Vec3::Y * if k % 2 == 0 { r * 0.25 } else { 0.0 })).collect();
    g.tex(Tex::Plain).fan(at, &rim, |_| tilt * Vec3::Y, c);
    let rim: Vec<Vec3> = (0..5).map(|k| at + tilt * (round(-(k as f32) / 5.0 * TAU) * r * 0.3 + Vec3::Y * 0.012)).collect();
    g.fan(at + tilt * Vec3::Y * 0.02, &rim, |_| tilt * Vec3::Y, eye);
}

fn pebble(g: &mut Geo, at: Vec3, r: f32, t: Tex, c: Color, s: f32) {
    g.tex(t).surface(6, 4, true, |u, v| { let d = sphere_dir(u, v); at + d * Vec3::new(r, r * 0.62, r * 0.85) * (1.0 + 0.2 * (d.x * 5.0 + d.z * 4.0 + s).sin()) }, |_, n| mix(darken(c, 0.25), c, (0.5 + 0.5 * n.y).clamp(0.0, 1.0)));
}

/// Una hoja seca en el suelo.
fn fallen(g: &mut Geo, p: Vec3, a: f32, r: f32, c: Color) {
    let (d, side) = (round(a) * r, round(a + 1.57) * r * 0.5);
    let lift = Vec3::Y * (0.02 + r * 0.16);
    g.cut(Tex::Cloth, [p - d, p + side + lift, p + d + Vec3::Y * 0.02, p - side + lift], Vec3::Y, [c, c]);
}

/// Todo lo de una mata va en una sola malla, con el material de las hojas.
pub fn patch(kind: Patch, form: usize) -> Geo {
    let mut g = Geo::new();
    let mut luck = Luck::new(kind as u32 * 211 + form as u32 * 29 + 4000);
    let l = &mut luck;
    let green = [hex(0x4f9a2c), hex(0x84c042)];
    match kind {
        Patch::Grass => {
            let c = [green, [hex(0x639c34), hex(0xa4c254)], [hex(0x3f8a34), hex(0x74b648)]][form % 3];
            blades(&mut g, l, 30, [0.34, 0.74], c);
        }
        Patch::Meadow => {
            blades(&mut g, l, 24, [0.28, 0.58], green);
            let (c, eye, n) = [(hex(0xffffff), hex(0xffc62e), 7), (hex(0xf0432c), hex(0x3a2030), 4), (hex(0x8a78f0), hex(0xfff0b0), 5), (hex(0xffd02c), hex(0xf29a1e), 5), (hex(0xff8ab8), hex(0xfff0c0), 5)][form % 5];
            for (i, p) in spots(l, 15).into_iter().enumerate() {
                let top = p + round(i as f32) * 0.05 + Vec3::Y * l.span(0.26, 0.50);
                let side = round(i as f32 * 1.9) * 0.010;
                g.cut(Tex::Cloth, [p - side, p + side, top + side, top - side], Vec3::Y, [hex(0x4f8a34), hex(0x6fa844)]);
                bloom(&mut g, top, l.span(0.055, 0.085), n, if i % 5 == 4 { lighten(c, 0.35) } else { c }, eye, i as f32 * 2.1);
            }
        }
        Patch::Ferns => {
            for (i, p) in spots(l, 4).into_iter().enumerate() {
                let len = l.span(0.55, 0.95);
                fern(&mut g, l, p, 7 - i % 2, len, [hex(0x42893a), hex(0x8abf4e)], 3);
            }
            blades(&mut g, l, 12, [0.18, 0.40], [hex(0x4f8f3c), hex(0x7fb548)]);
            for (i, p) in spots(l, 7).into_iter().enumerate() {
                fallen(&mut g, p * 0.95, i as f32 * 1.9, 0.10, mix(hex(0xa9803f), hex(0x6f5a34), l.next()));
            }
        }
        Patch::Litter => {
            for (i, p) in spots(l, 42).into_iter().enumerate() {
                fallen(&mut g, p, i as f32 * 1.7, l.span(0.07, 0.13), mix(hex(0xc08a3c), hex(0x7a5a36), l.next()));
            }
            for p in spots(l, 3) {
                let (a, k) = (l.next() * TAU, l.span(0.3, 0.6));
                g.tex(Tex::Bark).stem(&[p + Vec3::Y * 0.02, p + round(a) * k * 0.6 + Vec3::Y * 0.05, p + round(a + 0.5) * k + Vec3::Y * 0.02], |v| 0.018 - 0.008 * v, hex(0x7a5f48));
            }
            let at = round(form as f32 * 2.0 + 0.5) * 0.9;
            for i in 0..4 {
                mushroom(&mut g, at + round(i as f32 * 1.8) * 0.14, l.span(0.8, 1.6), [hex(0xd84a34), hex(0xe9b76a)][form % 2]);
            }
            blades(&mut g, l, 11, [0.18, 0.40], [hex(0x4f8f3c), hex(0x7fb548)]);
        }
        Patch::Jungle => {
            for (i, p) in spots(l, 6).into_iter().enumerate() {
                let c = [[hex(0x2f7a38), hex(0x5faa46)], [hex(0x3f8f46), hex(0x8cc456)]][i % 2];
                for k in 0..5 {
                    spear(&mut g, p, round(k as f32 * 1.05 + i as f32), l.span(0.35, 0.62), 0.17, 1.05, 0.85, c);
                }
            }
            fern(&mut g, l, round(form as f32 * 3.0) * 0.9, 7, 0.8, [hex(0x42893a), hex(0x8abf4e)], 3);
            for (i, p) in spots(l, 9).into_iter().enumerate() {
                fallen(&mut g, p, i as f32 * 1.9, 0.12, mix(hex(0xa9803f), hex(0x6f5a34), l.next()));
            }
        }
        Patch::Cones => {
            for (i, p) in spots(l, 46).into_iter().enumerate() {
                let (d, s) = (round(i as f32 * 2.2) * 0.13, round(i as f32 * 2.2 + 1.57) * 0.009);
                let c = mix(hex(0xb0703a), hex(0x8a5a34), l.next());
                g.cut(Tex::Cloth, [p - d - s + Vec3::Y * 0.02, p + d - s + Vec3::Y * 0.03, p + d + s + Vec3::Y * 0.03, p - d + s + Vec3::Y * 0.02], Vec3::Y, [c, c]);
            }
            for p in spots(l, 4) {
                g.tex(Tex::Bark).ellipsoid_res(p + Vec3::Y * 0.05, Vec3::new(0.06, 0.055, 0.085), hex(0x7a5236), 6, 5);
            }
            blades(&mut g, l, 11, [0.20, 0.44], [hex(0x6a9a42), hex(0xa4b85a)]);
        }
        Patch::Dry => {
            blades(&mut g, l, 26, [0.28, 0.66], [hex(0xa89c4a), hex(0xd8c878)]);
            for (i, p) in spots(l, 5).into_iter().enumerate() {
                pebble(&mut g, p, l.span(0.05, 0.14), Tex::Rock, hex(0xd6c8ae), i as f32);
            }
        }
        Patch::Dune => {
            blades(&mut g, l, 15, [0.50, 1.10], [hex(0x9aa85a), hex(0xd0cc84)]);
            for (i, p) in spots(l, 4).into_iter().enumerate() {
                if i % 2 == 0 { pebble(&mut g, p, l.span(0.03, 0.06), Tex::Plain, hex(0xf6e2d0), i as f32) }
            }
        }
        Patch::Cinder => {
            for (i, p) in spots(l, 9).into_iter().enumerate() {
                pebble(&mut g, p, l.span(0.05, 0.22), Tex::Basalt, mix(hex(0x6a5c5c), hex(0x8a5a4a), l.next()), i as f32);
            }
            blades(&mut g, l, 7, [0.22, 0.46], [hex(0x93985a), hex(0xc0b870)]);
        }
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrubs_and_patches_are_sound_and_light() {
        for k in Shrub::ALL {
            for f in 0..k.forms() {
                let m = shrub(k, f);
                assert!(m.wood.sound() && m.leaf.sound(), "{k:?}");
                let n = m.wood.triangles() + m.leaf.triangles();
                assert!(n < 1300, "{k:?}: {n}");
            }
        }
        for k in Patch::ALL {
            for f in 0..k.forms() {
                let g = patch(k, f);
                let (lo, hi) = g.bounds();
                assert!(g.sound() && g.triangles() < 620, "{k:?}: {}", g.triangles());
                assert!(lo.y > -0.3 && hi.y < 1.3 && (hi.xz() - lo.xz()).max_element() < 6.0, "{k:?}: {lo} {hi}");
            }
        }
    }
}
