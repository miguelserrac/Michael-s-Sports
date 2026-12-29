//! Peinados: un casquete fino y, encima, mechones planos y anchos que siguen el peinado, como
//! modelados en arcilla. Se hacen sobre la cabeza `BASE` y se ajustan a la real.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::body::cord;
use super::build::BASE;
use super::rig::smooth;
use super::spec::*;
use crate::geo::*;
use crate::textures::Tex;

/// Dirección desde el centro de la cabeza: `a` gira desde la frente hacia `+X`.
fn polar(a: f32, y: f32) -> Vec3 {
    let r = (1.0 - y * y).max(0.0).sqrt();
    Vec3::new(a.sin() * r, y, a.cos() * r)
}

/// Azar fijo: el mismo avatar sale siempre igual.
fn jitter(i: usize) -> f32 {
    ((i as f32 * 12.9898).sin() * 43758.547).fract()
}

/// Casquete: una esfera que asoma sobre la cabeza solo donde `region > 0`.
pub fn shell(g: &mut Geo, color: Color, thick: impl Fn(Vec3) -> f32, region: impl Fn(Vec3) -> f32) {
    g.surface(
        56,
        28,
        true,
        |u, v| {
            let d = sphere_dir(u, v);
            let k = smooth(-0.05, 0.06, region(d));
            d * BASE * (0.93 + (0.07 + thick(d)) * k)
        },
        |p, _| mix(darken(color, 0.18), color, smooth(-0.3, 0.3, p.y)),
    );
}

/// Mechón: una lengüeta gruesa por el centro y afilada en la punta. `up` es hacia fuera.
fn clump(g: &mut Geo, pts: &[Vec3], w: f32, h: f32, blunt: f32, c: Color) {
    clump_facing(g, pts, None, w, h, blunt, c);
}

/// Lo mismo, diciendo hacia dónde mira su cara ancha.
fn clump_facing(g: &mut Geo, pts: &[Vec3], face: Option<Vec3>, w: f32, h: f32, blunt: f32, c: Color) {
    let n = pts.len() - 1;
    let at = |t: f32| {
        let x = t * n as f32;
        let i = (x as usize).min(n - 1);
        let f = x - i as f32;
        let get = |k: isize| pts[(i as isize + k).clamp(0, n as isize) as usize];
        let (p0, p1, p2, p3) = (get(-1), get(0), get(1), get(2));
        p1 + 0.5 * f * (p2 - p0 + f * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + f * (3.0 * (p1 - p2) + p3 - p0)))
    };
    const ROWS: usize = 9;
    let (dark, light) = (darken(c, 0.20), lighten(c, 0.07));
    let mut frames = [(Vec3::ZERO, Vec3::X, Vec3::Y, 0.0, 0.0); ROWS + 1];
    for (k, f) in frames.iter_mut().enumerate() {
        let t = k as f32 / ROWS as f32;
        let p = at(t);
        let dir = (at((t + 0.03).min(1.0)) - at((t - 0.03).max(0.0))).normalize_or(Vec3::Y);
        let out = face.unwrap_or((Vec3::new(p.x, p.y.max(-0.1), p.z) / (BASE * BASE)).normalize_or(Vec3::Y));
        let side = dir.cross(out).normalize_or(dir.any_orthonormal_vector());
        // Nace estrecho, engorda enseguida y se afila; `blunt` deja la punta más llena.
        let tip = 1.0 - smooth(0.35 + 0.45 * blunt, 1.02, t).powf(1.0 + blunt);
        let wide = (0.5 + 0.5 * smooth(0.0, 0.28, t)) * tip;
        *f = (p, side, side.cross(dir), w * wide, h * (0.35 + 0.65 * wide) * if t > 0.99 { 0.0 } else { 1.0 });
    }
    g.surface(
        8,
        ROWS,
        true,
        |u, v| {
            let (p, side, out, w, h) = frames[(v * ROWS as f32).round() as usize];
            let (s, c) = (-u * TAU).sin_cos();
            // Por debajo, casi plano.
            p + side * c * w + out * s * h * if s > 0.0 || face.is_some() { 1.0 } else { 0.35 }
        },
        |p, n| {
            let out = (p / (BASE * BASE)).normalize_or(Vec3::Y);
            mix(dark, light, smooth(0.15, 1.0, face.map_or(n.dot(out), |f| n.dot(f).abs())))
        },
    );
}

/// Mechón peinado sobre el cráneo, de una dirección a otra.
fn comb(g: &mut Geo, from: Vec3, to: Vec3, lift: f32, w: f32, c: Color) {
    let (a, b) = (from.normalize(), to.normalize());
    let q = Quat::from_rotation_arc(a, b);
    let pts: Vec<Vec3> = (0..=6)
        .map(|i| {
            let t = i as f32 / 6.0;
            (Quat::IDENTITY.slerp(q, t) * a) * BASE * (1.02 + lift * (0.45 + 0.55 * (t * PI).sin()) * (1.0 - 0.5 * t))
        })
        .collect();
    clump(g, &pts, w, w * 0.52, 0.35, c);
}

/// Mechón que cae desde la sien o la nuca, por fuera del cuello.
fn drape(g: &mut Geo, a: f32, len: f32, wave: f32, flick: f32, w: f32, c: Color) {
    let back = smooth(1.2, 2.4, a.abs());
    // Nace en lo alto de la cabeza, pegado a ella, para que no se vea dónde empieza.
    let mut pts = vec![polar(a, 0.80) * BASE * 1.03, polar(a, 0.52) * BASE * 1.09];
    pts.extend((0..=7).map(|k| {
            let t = k as f32 / 7.0;
            let bend = wave * (t * TAU * 1.35 + a * 2.0).sin() * (0.25 + 0.75 * t);
            let r = 1.04 + 0.10 * (t * PI).sin() + flick * t * t;
            Vec3::new(a.sin() * 0.350 * r + bend * a.cos(), 0.06 - (len - 0.16) * t, (a.cos() * 0.325 - 0.03) * r - 0.05 * back * t - bend * a.sin())
        }));
    clump(g, &pts, w, w * 0.42, 0.9, c);
}

/// Rizo: bolita con una acanaladura en espiral.
fn curl(g: &mut Geo, at: Vec3, r: f32, seed: usize, c: Color) {
    let q = Quat::from_rotation_arc(Vec3::Y, at.normalize_or(Vec3::Y)) * Quat::from_rotation_z(jitter(seed) * 0.9 - 0.45);
    let turn = jitter(seed + 7) * TAU;
    g.surface(
        11,
        8,
        true,
        |u, v| {
            let d = sphere_dir(u, v);
            at + q * d * r * (1.0 + 0.13 * (u * TAU + v * 11.0 + turn).sin())
        },
        |p, _| mix(darken(c, 0.24), c, smooth(-0.8, 0.7, ((p - at) / r).dot(at.normalize_or(Vec3::Y)))),
    );
}

/// Línea de nacimiento del pelo: alta en la frente, baja en la nuca.
fn hairline(d: Vec3, front: f32, back: f32) -> f32 {
    d.y - (back + (front - back) * smooth(-0.35, 0.55, d.z))
}

/// Pelo corto que nace de la coronilla y cae en dos capas hasta la línea del pelo.
fn mop(g: &mut Geo, tone: &dyn Fn(usize) -> Color, crown: Vec3, front: f32, side: f32, back: f32, lift: f32, top: bool) {
    let edge = |a: f32| {
        let c = a.cos();
        if c > 0.0 { side + (front - side) * smooth(0.25, 0.75, c) } else { side + (back - side) * smooth(0.0, 0.7, -c) }
    };
    let n = 17;
    for i in 0..n {
        let a = (i as f32 + 0.25 * jitter(i)) / n as f32 * TAU;
        let e = edge(a);
        comb(g, polar(a - 0.12, (e + 0.62).min(0.93)), polar(a + 0.06, e - 0.05 * jitter(i + 3)), lift, 0.092, tone(i));
    }
    let m = if top { 13 } else { 0 };
    for i in 0..m {
        let a = (i as f32 + 0.4 * jitter(i + 9)) / m as f32 * TAU;
        let e = edge(a);
        comb(g, crown + polar(a, 0.0) * 0.06, polar(a + 0.22, e + 0.30), lift * 1.35, 0.112, tone(i + 1));
    }
}

/// Raya a un lado y pelo recogido hacia un punto (moños y coletas).
fn gathered(g: &mut Geo, tone: &dyn Fn(usize) -> Color, to: Vec3, n: usize, front: f32) {
    for i in 0..n {
        let a = (i as f32 + 0.5) / n as f32 * TAU;
        let y = if a.cos() > 0.0 { 0.02 + (front - 0.02) * smooth(0.2, 0.8, a.cos()) } else { 0.02 - 0.40 * -a.cos() };
        let from = polar(a, y);
        let q = Quat::from_rotation_arc(from, to.normalize());
        // Mechones que se estrechan al llegar a la goma.
        let pts: Vec<Vec3> = (0..=6).map(|k| { let t = k as f32 / 6.0; Quat::IDENTITY.slerp(q, t) * from * BASE * (0.965 + 0.06 * smooth(0.0, 0.12, t) + 0.045 * (t * PI).sin()) }).collect();
        clump(g, &pts, 0.088, 0.036, 0.9, tone(i));
    }
}

/// Cola de pelo: mechones que salen juntos de `root` y pasan por `path`.
fn tail(g: &mut Geo, tone: &dyn Fn(usize) -> Color, root: Vec3, path: [Vec3; 4], w: f32, n: usize) {
    g.ellipsoid_res((root + path[0]) * 0.5, Vec3::splat(w * 0.9), tone(1), 12, 8);
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU;
        let off = Vec3::new(a.cos(), 0.25 * a.sin(), a.sin()) * w * 0.55;
        let end = if i % 2 == 0 { 1.0 } else { 0.9 };
        clump(g, &[root, path[0] + off, path[1] + off * 1.35, path[2].lerp(path[1], 1.0 - end) + off * 1.1, path[3].lerp(path[2], 1.0 - end) + off * 0.3], w * 0.80, w * 0.62, 0.55, tone(i));
    }
}

pub fn hair(g: &mut Geo, s: &AvatarSpec) {
    let c = hex(HAIR_COLORS[s.hair_color as usize]);
    let (dark, light) = (darken(c, 0.10), lighten(c, 0.08));
    let tone = |i: usize| [c, dark, light, c, dark][i % 5];
    // Con chistera, gorra, corona o paja se quita lo que atravesaría el sombrero.
    let covered = matches!(s.hat, 1..=3 | 8);
    let cap = matches!(s.hat, 1 | 2);
    let tie = hex(dye(s.outfit));
    let v = Vec3::new;
    match s.hair {
        1 => {
            shell(g, dark, |_| 0.045, |d| hairline(d, 0.56, -0.46));
            mop(g, &tone, v(0.18, 1.0, -0.2), 0.58, 0.05, -0.50, 0.055, !covered);
            // Flequillo corto con raya a un lado.
            for i in 0..if cap { 0 } else { 7 } {
                let t = i as f32 / 6.0;
                comb(g, v(0.52, 0.85, 0.30 - 0.10 * t), v(0.42 - 1.15 * t, 0.62 - 0.12 * t * t, 0.80 - 0.18 * t), 0.13 + 0.03 * jitter(i), 0.095, tone(i));
            }
            if !cap {
                comb(g, v(0.50, 0.88, 0.25), v(0.88, 0.40, 0.42), 0.08, 0.085, dark);
            }
        }
        2 => {
            shell(g, dark, |_| 0.05, |d| hairline(d, 0.50, -0.50));
            mop(g, &tone, v(0.25, 1.0, -0.15), 0.52, -0.02, -0.55, 0.07, !covered);
            // Flequillo largo que cruza la frente.
            for i in 0..if cap { 0 } else { 9 } {
                let t = i as f32 / 8.0;
                comb(g, v(0.55, 0.86, 0.35 - 0.25 * t), v(0.46 - 1.42 * t, 0.42 - 0.26 * t * t, 0.86 - 0.34 * t), 0.17 + 0.05 * jitter(i), 0.105, tone(i + 1));
            }
            for sx in [-1.0f32, 1.0] {
                comb(g, v(sx, 0.55, 0.18), v(sx, -0.22, 0.30), 0.07, 0.062, dark);
            }
        }
        3 => {
            shell(g, dark, |_| 0.05, |d| hairline(d, 0.54, -0.44));
            mop(g, &tone, v(0.0, 1.0, -0.1), 0.56, 0.05, -0.50, 0.05, false);
            for i in 0..if covered { 0 } else { 30 } {
                let y = 0.98 - i as f32 / 30.0 * 0.62;
                let a = i as f32 * 2.399;
                let d = polar(a, y);
                if hairline(d, 0.58, 0.1) < 0.0 {
                    continue;
                }
                // Cada punta, a su aire.
                let tip = (d + v(0.25 + 0.5 * (jitter(i) - 0.5), 0.55, 0.12)).normalize();
                let len = 0.15 + 0.07 * jitter(i + 5);
                let root = d * BASE;
                clump(g, &[root * 0.96 - tip * 0.03, root * 1.09 + tip * len * 0.15, root * 1.12 + tip * len * 0.6, root * 1.10 + tip * len * 1.15], 0.090, 0.062, 0.15, tone(i));
            }
        }
        4 | 12 => {
            let afro = s.hair == 12;
            let grow = if afro { 0.17 } else { 0.06 };
            shell(g, dark, |d| grow * smooth(1.0, 0.15, d.z.max(0.0)), |d| hairline(d, 0.48, -0.5));
            let n = if afro { 92 } else { 74 };
            for i in 0..n {
                let y = 1.0 - (i as f32 + 0.5) / n as f32 * if afro { 1.52 } else { 1.58 };
                let d = polar(i as f32 * 2.399, y);
                if hairline(d, if afro { 0.52 } else { 0.50 }, -0.46) > 0.0 && !(covered && y > 0.3) {
                    let r = if afro { 0.090 } else { 0.084 } + 0.014 * jitter(i);
                    curl(g, d * (BASE + if afro { 0.105 } else { 0.03 } + 0.022 * jitter(i + 2)), r, i, tone(i));
                }
            }
        }
        5 | 13 => {
            // Melena larga, lisa u ondulada.
            let wavy = s.hair == 13;
            shell(g, dark, |_| 0.06, |d| hairline(d, 0.52 - 0.26 * d.x.abs(), -0.85));
            let (len, wave, w) = if wavy { (0.90, 0.034, 0.112) } else { (0.92, 0.0, 0.108) };
            for sx in [-1.0f32, 1.0] {
                for i in 0..7 {
                    let a = 1.02 + i as f32 * 0.35;
                    // Por delante de los hombros, más corta; por la espalda, entera.
                    let long = len * (0.80 + 0.20 * smooth(1.2, 2.0, a)) * (0.95 + 0.08 * jitter(i));
                    drape(g, sx * a, long, wave * sx, if wavy { 0.10 } else { 0.0 }, w, tone(i));
                }
                // Raya casi en medio y el pelo cayendo a los lados.
                for i in 0..if cap { 2 } else { 6 } {
                    let t = i as f32 / 5.0;
                    let to = v(sx * (0.93 + 0.1 * t), 0.20 - 0.10 * t, 0.62 - 1.25 * t);
                    comb(g, v(sx * 0.05 + 0.12, 1.0, 0.52 - 0.85 * t), to, 0.10 + 0.02 * jitter(i), 0.125, tone(i + 2));
                }
                if !cap {
                    // Mechón que enmarca la cara.
                    comb(g, v(sx * 0.02 + 0.12, 0.88, 0.62), v(sx, 0.02, 0.50), 0.14, 0.088, light);
                }
            }
        }
        6 => {
            shell(g, dark, |_| 0.045, |d| hairline(d, 0.54, -0.46));
            for sx in [-1.0f32, 1.0] {
                for i in 0..6 {
                    let t = i as f32 / 5.0;
                    comb(g, v(sx * 0.03, 1.0, 0.62 - 1.35 * t), v(sx * 1.0, 0.10, 0.34 - 0.62 * t), 0.075, 0.105, tone(i));
                }
                for i in 0..3 {
                    comb(g, v(sx * 0.10, -0.30 + 0.12 * i as f32, -1.0), v(sx, 0.02, -0.24), 0.07, 0.09, tone(i + 1));
                }
                if !cap {
                    comb(g, v(sx * 0.02, 0.86, 0.62), v(sx * 0.62, 0.42, 0.80), 0.10, 0.082, light);
                }
                let root = v(sx * 0.375, 0.07, -0.05);
                g.tex(Tex::Cloth).ellipsoid_res(root, Vec3::new(0.045, 0.062, 0.062), tie, 14, 9).tex(Tex::Hair);
                tail(g, &tone, root, [root + v(sx * 0.10, 0.03, 0.0), root + v(sx * 0.175, -0.12, 0.0), root + v(sx * 0.165, -0.30, 0.0), root + v(sx * 0.10, -0.46, 0.02)], 0.098, 6);
            }
        }
        7 => {
            shell(g, dark, |_| 0.045, |d| hairline(d, 0.54, -0.46));
            gathered(g, &tone, v(0.0, 1.0, -0.25), 17, 0.56);
            if !covered {
                let at = v(0.0, 0.475, -0.125);
                g.tex(Tex::Cloth).torus_oriented(v(0.0, 0.375, -0.10), Quat::from_rotation_x(-0.22), 0.092, 0.026, tie).tex(Tex::Hair);
                g.ellipsoid_res(at, Vec3::new(0.125, 0.105, 0.125), dark, 16, 10);
                // El moño se enrosca.
                for i in 0..7 {
                    let a = i as f32 / 7.0 * TAU;
                    let pts: Vec<Vec3> = (0..=5).map(|k| { let t = k as f32 / 5.0; let (b, e) = (a + 1.5 * t, -0.75 + 2.1 * t); at + v(b.sin() * e.cos() * 0.128, e.sin() * 0.108, b.cos() * e.cos() * 0.128) }).collect();
                    cord(g, &pts, |t| 0.052 * (0.25 + 0.75 * (t * PI).sin()), tone(i));
                }
            }
        }
        8 => {
            shell(g, mix(dark, hex(SKINS[s.skin as usize]), 0.18), |_| 0.004, |d| hairline(d, 0.60, -0.34));
            // Cresta: púas en abanico, de la frente a la nuca.
            for i in 0..if covered { 0 } else { 13 } {
                let a = 0.95 - i as f32 * 0.19;
                let d = v(0.0, a.cos(), a.sin());
                let h = 0.27 - 0.0052 * (i as f32 - 4.0).powi(2) + if i % 2 == 0 { 0.0 } else { -0.035 };
                let root = d * BASE;
                let x = if i % 2 == 0 { 0.012 } else { -0.012 };
                clump_facing(g, &[root * 0.92, root + d * h * 0.35 + v(x, 0.0, 0.0), root + d * h * 0.75 - v(0.0, 0.0, 0.025), root + d * h * 1.12 - v(0.0, 0.0, 0.085)], Some(Vec3::X), 0.098, 0.062, 0.2, tone(i));
            }
        }
        9 => {
            // Tupé: lados cortos y todo el volumen hacia arriba y hacia atrás.
            shell(g, dark, |d| 0.02 + 0.05 * smooth(0.45, 0.95, d.y), |d| hairline(d, 0.58, -0.42));
            mop(g, &tone, v(0.0, 1.0, 0.0), 0.60, 0.10, -0.46, 0.03, false);
            for i in 0..if covered { 0 } else { 13 } {
                let x = -0.60 + i as f32 * 0.10;
                let dome = (1.0 - (x / 0.74).powi(2)).max(0.0).sqrt();
                let a = v(x, 0.62 + 0.06 * dome, 0.80).normalize() * BASE;
                let lift = 0.19 * dome + 0.025 * jitter(i);
                clump(g, &[a * 0.98, a * 1.05 + v(0.0, 0.05 + lift * 0.45, 0.075), v(x * 0.38, BASE.y + lift, 0.21), v(x * 0.40, BASE.y + lift * 0.80, 0.0), v(x * 0.34, BASE.y * 0.92, -0.20)], 0.074, 0.056, 0.8, tone(i));
            }
        }
        10 => {
            // Media melena a la altura de la barbilla, con flequillo ladeado.
            shell(g, dark, |d| 0.06 + 0.04 * smooth(0.2, -0.6, d.y), |d| hairline(d, 0.50 - 0.20 * d.x.abs(), -0.74));
            for sx in [-1.0f32, 1.0] {
                for i in 0..7 {
                    // Las puntas se meten hacia el cuello.
                    drape(g, sx * (1.0 + i as f32 * 0.35), 0.62 + 0.03 * jitter(i), 0.0, -0.16, 0.112, tone(i));
                }
                for i in 0..6 {
                    let t = i as f32 / 5.0;
                    comb(g, v(0.30, 1.0, 0.30 - 0.7 * t), v(sx * (0.93 + 0.1 * t), 0.16, 0.45 - 1.05 * t), 0.115, 0.125, tone(i + 2));
                }
            }
            for i in 0..if cap { 0 } else { 8 } {
                let t = i as f32 / 7.0;
                comb(g, v(0.42, 0.92, 0.32 - 0.12 * t), v(0.60 - 1.48 * t, 0.46 - 0.26 * t, 0.84 - 0.28 * t), 0.15 + 0.03 * jitter(i), 0.10, tone(i));
            }
        }
        11 => {
            // Coleta alta que cae por la espalda.
            shell(g, dark, |_| 0.045, |d| hairline(d, 0.54, -0.46));
            gathered(g, &tone, v(0.0, 0.80, -0.62), 17, 0.56);
            if !covered {
                let root = v(0.0, 0.315, -0.235);
                g.tex(Tex::Cloth).torus_oriented(root, Quat::from_rotation_x(-0.75), 0.066, 0.026, tie).tex(Tex::Hair);
                tail(g, &tone, root, [root + v(0.0, 0.10, -0.10), root + v(0.0, 0.02, -0.235), root + v(0.0, -0.28, -0.25), root + v(0.0, -0.62, -0.16)], 0.105, 7);
            }
            for sx in [-1.0f32, 1.0] {
                comb(g, v(sx * 0.5, 0.62, 0.62), v(sx, -0.10, 0.44), 0.05, 0.034, light);
            }
        }
        14 => {
            // Pañuelo anudado atrás, con el pelo asomando por la frente.
            shell(g, c, |_| 0.03, |d| hairline(d, 0.50, -0.5));
            for i in 0..7 {
                let x = -0.62 + i as f32 * 0.19;
                comb(g, v(0.30 + x * 0.5, 0.85, 0.6), v(x - 0.05, 0.46 - 0.10 * (x - 0.3).abs(), 0.86), 0.09, 0.075, tone(i));
            }
            for sx in [-1.0f32, 1.0] {
                comb(g, v(sx, 0.35, 0.40), v(sx, -0.30, 0.42), 0.06, 0.060, dark);
            }
            let edge = |d: Vec3| 0.62 * smooth(-0.3, 0.9, d.z);
            g.tex(Tex::Cloth);
            shell(g, tie, |d| 0.105 + 0.012 * (d.x * 9.0 + d.z * 5.0).sin() * smooth(0.9, 0.2, d.y), |d| d.y - edge(d) + 0.02);
            if !covered {
                for sx in [-1.0f32, 1.0] {
                    clump(g, &[v(0.0, 0.01, -0.37), v(sx * 0.07, -0.05, -0.45), v(sx * 0.15, -0.24, -0.45)], 0.062, 0.022, 1.0, darken(tie, 0.06));
                }
                g.ellipsoid_res(v(0.0, 0.0, -0.39), v(0.052, 0.044, 0.040), darken(tie, 0.12), 12, 8);
                // Lunares.
                for i in 0..22 {
                    let d = polar(i as f32 * 2.399, 0.97 - 0.040 * i as f32);
                    if d.y > edge(d) + 0.13 {
                        let q = Quat::from_rotation_arc(Vec3::Y, d);
                        g.append(Geo::new().tex(Tex::Cloth).ellipsoid_res(Vec3::ZERO, v(0.030, 0.007, 0.030), Color::WHITE, 10, 6), Transform::from_translation(d * BASE * 1.112).with_rotation(q));
                    }
                }
            }
            g.tex(Tex::Hair);
        }
        15 => {
            // Gorro de lana con canalé, vuelta y pompón.
            shell(g, dark, |_| 0.04, |d| hairline(d, 0.42, -0.5));
            for i in 0..8 {
                let x = -0.70 + i as f32 * 0.20;
                comb(g, v(x, 0.50, 0.80), v(x - 0.14, 0.32 + 0.04 * jitter(i), 0.90), 0.035, 0.072, tone(i));
            }
            for sx in [-1.0f32, 1.0] {
                comb(g, v(sx, 0.30, 0.25), v(sx, -0.26, 0.30), 0.06, 0.062, dark);
                comb(g, v(sx * 0.8, 0.20, -0.5), v(sx * 0.55, -0.48, -0.72), 0.06, 0.10, tone(2));
            }
            g.tex(Tex::Cloth);
            let knit = |a: f32| 0.5 + 0.5 * (a * 22.0).cos();
            g.surface(88, 10, true, |u, w| { let a = u * TAU; let d = polar(a, 0.34 + 0.66 * w.powf(0.8)); d * BASE * (1.155 + 0.035 * d.y + 0.018 * knit(a) * (1.0 - w * w)) }, |_, _| tie);
            let rim = darken(tie, 0.10);
            g.surface(88, 6, true, |u, w| {
                let a = u * TAU;
                let e = w * PI;
                Vec3::new(a.sin() * BASE.x, 0.0, a.cos() * BASE.z) * (1.075 + 0.105 * e.sin() + 0.022 * knit(a) * e.sin()) + Vec3::Y * (0.095 + 0.128 * w - 0.02 * a.cos())
            }, |_, _| rim);
            if !covered {
                for i in 0..14 {
                    curl(g, v(0.0, 0.475, -0.01) + polar(i as f32 * 2.399, 1.0 - i as f32 / 7.0) * 0.058, 0.055, i, hex(0xfdf6e8));
                }
            }
            g.tex(Tex::Hair);
        }
        16 => shell(g, mix(dark, hex(SKINS[s.skin as usize]), 0.30), |d| 0.012 + 0.07 * smooth(0.0, -0.6, d.y), |d| hairline(d, 0.58 - 0.12 * smooth(0.45, 0.62, d.x.abs()), -0.42)),
        _ => {}
    }
}
