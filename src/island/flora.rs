//! Vegetación y rocas: se siembran con reglas (altura, pendiente, tipo de suelo) y se dibujan
//! repetidas. De cerca, cada planta es una copia de su modelo; de lejos, los árboles de cada
//! parcela son una sola malla de pocos polígonos.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::quality::Extra;
use super::relief::{self, HALF, height, noise, normal, soil};
use super::town;
use super::{river, road};
use crate::geo::*;
use crate::kit::Kit;
use crate::props;
use crate::textures::Tex;

/// Lado de las parcelas de árboles lejanos, y hasta dónde se ve cada árbol suelto.
const PLOT: f32 = 60.0;
const NEAR: f32 = 105.0;
/// Las matas de hierba y las flores solo se ven de cerca.
const SMALL: f32 = 62.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Palm,
    Tree,
    Pine,
    Bush,
    Flowers,
    Tuft,
    Rock,
}

struct Plant {
    kind: Kind,
    /// Variante del modelo.
    look: usize,
    at: Transform,
    roll: f32,
}

/// Azar fijo por punto de la isla.
fn dice(p: Vec2, seed: u32) -> f32 {
    let q = p.as_ivec2();
    let mut h = (q.x as u32).wrapping_mul(0x9E37_79B1) ^ (q.y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
}

/// Sitio libre para algo de radio `r`: ni camino, ni calle de golf, ni pista, ni agua.
fn free(p: Vec2, r: f32) -> bool {
    let clean = [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y].iter().all(|d| {
        let s = soil(p.x + d.x * r, p.y + d.y * r);
        s.mown < 0.12 && s.trod < 0.12
    });
    clean && super::links::basins().iter().all(|(c, half)| ((p - c) / (half + r + 0.5)).length() > 1.0) && relief::pads().iter().all(|k| k.outside(p) > r + 0.5) && super::sights::clear(p, r)
}

/// Distancia al borde de la carretera y del río.
fn verge(p: Vec2) -> f32 {
    let v = Vec3::new(p.x, 0.0, p.y);
    let (road, river) = (road(), river());
    let gap = |c: &super::Curve| { let s = c.nearest(v).0; let k = c.at(s); k.pos.xz().distance(p) - k.half };
    gap(road).min(gap(river) - 0.5)
}

/// Un árbol de los que paran una bola o un disco.
#[derive(Clone, Copy, Debug)]
pub struct Trunk {
    pub foot: Vec3,
    /// Grueso del tronco, centro de la copa y radio de esta.
    pub thick: f32,
    pub crown: Vec3,
    pub radius: f32,
}

/// Los árboles de toda la isla, en sus coordenadas.
pub fn trunks() -> &'static [Trunk] {
    static TRUNKS: LazyLock<Vec<Trunk>> = LazyLock::new(|| {
        sow().iter().filter_map(|p| {
            let (thick, high, wide) = match p.kind {
                Kind::Tree => (0.10, 1.16, 0.56),
                Kind::Pine => (0.09, 0.80, 0.36),
                Kind::Palm => (0.06, 1.85, 0.45),
                _ => return None,
            };
            let (foot, size) = (p.at.translation, p.at.scale.x);
            Some(Trunk { foot, thick: thick * size, crown: foot + Vec3::Y * high * size, radius: wide * size })
        }).collect()
    });
    &TRUNKS
}

fn sow() -> Vec<Plant> {
    let mut all: Vec<Plant> = vec![];
    let mut put = |kind: Kind, p: Vec2, looks: usize, size: f32, sink: f32| {
        let y = height(p.x, p.y);
        let yaw = dice(p, 90) * TAU;
        let look = (dice(p, 91) * looks as f32) as usize % looks;
        let at = Transform::from_xyz(p.x, y - sink * size, p.y).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(size));
        all.push(Plant { kind, look, at, roll: dice(p, 92) });
    };
    let grid = |cell: f32, seed: u32, mut f: Box<dyn FnMut(Vec2) + '_>| {
        let n = (HALF * 2.0 / cell) as i32;
        for j in 0..n {
            for i in 0..n {
                let c = Vec2::new(i as f32, j as f32) * cell - HALF;
                f(c + Vec2::new(dice(c, seed), dice(c, seed + 1)) * cell);
            }
        }
    };
    // Delante de cada salida no crece nada que tape la vista.
    let view = |p: Vec2| super::links::view(p);
    // Bosque: pinos en lo alto y al norte, frondosos abajo.
    grid(8.0, 1, Box::new(|p| {
        let y = height(p.x, p.y);
        if !(4.0..125.0).contains(&y) { return }
        let wood = town::forest(p, y);
        let lone = if p.x < -320.0 && p.y > -170.0 && p.y < 270.0 { 0.10 } else if p.x > 230.0 && p.y > -190.0 { 0.035 } else { 0.014 };
        if dice(p, 5) > wood * 0.86 + lone || normal(p.x, p.y).y < 0.80 || soil(p.x, p.y).sand > 0.2 { return }
        if verge(p) < 4.5 || !free(p, 2.2) { return }
        let high = relief::smooth(34.0, 78.0, y + 24.0 * noise(p, 90.0, 77) + if p.y < -300.0 { 16.0 } else { 0.0 });
        if dice(p, 6) < high { put(Kind::Pine, p, 2, 5.4 + 2.6 * dice(p, 7), 0.02) } else { put(Kind::Tree, p, 4, 4.4 + 1.9 * dice(p, 7), 0.02) }
    }));
    // Palmeras: detrás de la arena y en las islas.
    grid(9.0, 11, Box::new(|p| {
        let y = height(p.x, p.y);
        if !(1.3..7.5).contains(&y) { return }
        let sand = soil(p.x, p.y).sand;
        let line = relief::smooth(1.3, 2.6, y) * relief::smooth(7.5, 4.6, y);
        let grove = 0.10 + 0.55 * relief::smooth(0.05, 0.4, noise(p, 48.0, 31));
        if dice(p, 15) > line * grove * if sand > 0.3 { 0.7 } else { 0.9 } || normal(p.x, p.y).y < 0.88 { return }
        if verge(p) < 3.5 || !free(p, 1.0) { return }
        put(Kind::Palm, p, 3, 4.2 + 1.5 * dice(p, 16), 0.03);
    }));
    // Arbustos: linderos del bosque y praderas.
    grid(10.0, 21, Box::new(|p| {
        let y = height(p.x, p.y);
        if y < 3.4 || y > 118.0 { return }
        let n = normal(p.x, p.y).y;
        let odds = 0.10 + 0.34 * relief::smooth(0.0, 0.5, noise(p, 30.0, 41));
        if dice(p, 25) > odds || n < 0.72 || soil(p.x, p.y).sand > 0.35 || verge(p) < 2.4 || !free(p, 1.0) { return }
        if view(p) { return }
        put(Kind::Bush, p, 4, 2.6 + 2.2 * dice(p, 26), 0.04);
    }));
    // Flores y hierba alta, a corros.
    grid(6.0, 51, Box::new(|p| {
        let y = height(p.x, p.y);
        if y < 3.2 || y > 95.0 { return }
        let patch = noise(p, 26.0, 61);
        if dice(p, 55) > 0.10 + 0.6 * relief::smooth(0.05, 0.4, patch) || normal(p.x, p.y).y < 0.84 || soil(p.x, p.y).sand > 0.25 || verge(p) < 1.4 || !free(p, 0.6) { return }
        if dice(p, 56) < 0.42 { put(Kind::Flowers, p, 5, 2.6 + 1.2 * dice(p, 57), 0.0) } else { put(Kind::Tuft, p, 3, 1.5 + 0.8 * dice(p, 57), 0.02) }
    }));
    // Rocas: al pie de lo empinado, en la orilla brava y sueltas por el volcán.
    grid(11.0, 71, Box::new(|p| {
        let y = height(p.x, p.y);
        if y < -2.6 { return }
        let n = normal(p.x, p.y).y;
        let steep = relief::smooth(0.93, 0.80, n) * relief::smooth(0.55, 0.70, n);
        let brave = if y < 1.2 && p.distance(relief::BAY) > 260.0 { 0.16 } else { 0.0 };
        let ash = relief::smooth(90.0, 120.0, y) * 0.35;
        if dice(p, 75) > (0.02 + 0.34 * steep + brave + ash) || verge(p) < 3.2 || !free(p, 1.6) { return }
        if view(p) { return }
        let big = dice(p, 76).powi(3);
        put(Kind::Rock, p, 4, 1.6 + 5.4 * big, 0.12);
    }));
    // Palmeras del paseo, en hilera entre las farolas.
    for i in 0..26 {
        let a = -0.90 + 1.80 * i as f32 / 26.0 + 0.02;
        let p = town::shore(a, 9.5).0;
        if height(p.x, p.y) > 2.6 && verge(p) > 3.0 && soil(p.x, p.y).trod > 0.4 && town::open_square(p) && super::sights::clear(p, 1.5) {
            put(Kind::Palm, p, 3, 4.6 + 0.6 * dice(p, 16), 0.0);
        }
    }
    all
}

fn model(kind: Kind, look: usize) -> Geo {
    let f = look as f32;
    let mut g = match kind {
        Kind::Palm => palm([0.12, 0.42, 0.7][look % 3], f),
        Kind::Tree => tree([hex(0x5fb03f), hex(0x7cc04a), hex(0x4a9a48), hex(0x93c552)][look % 4], 1.3 + f * 2.1),
        Kind::Pine => pine([hex(0x3f8f55), hex(0x2f7f58)][look % 2], f * 1.7),
        Kind::Bush => bush([hex(0x5aa845), hex(0x7dbb45), hex(0x3f9450), hex(0xe48ab8)][look % 4], f * 1.9 + 0.4),
        Kind::Flowers => flowers([hex(0xffffff), hex(0xff6fa0), hex(0xffc43a), hex(0x9f7bea), hex(0xff6a4a)][look % 5], f * 1.3),
        Kind::Tuft => tuft(look),
        Kind::Rock => props::rock([hex(0xe8dcc8), hex(0xcfc4b4), hex(0xb9a99a), hex(0xdccbb0)][look % 4], 1.0 + f * 1.7),
    };
    g.finer(match kind { Kind::Palm | Kind::Tree => 4.0, Kind::Pine => 5.0, Kind::Bush | Kind::Rock => 3.0, _ => 1.5 });
    g
}

/// Palmera de tronco anillado y hojas arqueadas, de unas 2 unidades de alto.
fn palm(lean: f32, seed: f32) -> Geo {
    let mut g = Geo::new();
    let pts: Vec<Vec3> = (0..=9).map(|i| { let t = i as f32 / 9.0; Vec3::new(lean * t * t, t * 1.9 - 0.12, 0.07 * (t * 3.0 + seed).sin()) }).collect();
    let rows = pts.len() * 2 - 2;
    g.tex(Tex::Bark).surface(8, rows, true, |u, v| {
        let k = (v * rows as f32).round() as usize;
        let p = pts[k / 2].lerp(pts[(k / 2 + 1).min(9)], if k % 2 == 1 { 0.5 } else { 0.0 });
        let r = (0.072 - 0.034 * v + 0.05 * (1.0 - v).powi(9)) * if k.is_multiple_of(2) { 1.12 } else { 0.94 };
        let a = u * TAU;
        p + Vec3::new(a.cos() * r, 0.0, -a.sin() * r)
    }, |p, _| mix(hex(0xb98a5c), hex(0xd9b184), (p.y / 1.9).clamp(0.0, 1.0)));
    let top = pts[9];
    g.tex(Tex::Leaf);
    const LEAVES: usize = 13;
    for i in 0..LEAVES {
        let f = i as f32;
        let a = f / LEAVES as f32 * TAU + 0.25 * (f * 2.7 + seed).sin();
        let (d, side) = (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new(-a.sin(), 0.0, a.cos()));
        let tier = (i % 3) as f32;
        let (len, lift, droop) = (1.02 - 0.10 * tier, 0.30 + 0.34 * tier, 0.95 - 0.12 * tier);
        let green = mix(hex(0x4f9d3a), hex(0x9ccc4a), 0.5 + 0.5 * (f * 1.9 + seed).sin());
        let spine = |t: f32| top + d * (len * (t - 0.16 * t * t)) + Vec3::Y * (lift * t * (1.6 - t) - droop * t * t * 0.62);
        for up in [1.0, -1.0] {
            g.surface(2, 7, false, |u, v| {
                // Dos faldones que caen a los lados del nervio.
                let w = 0.215 * (v * PI).sin().max(0.0).powf(0.55) * (1.0 - 0.30 * v);
                let x = (u - 0.5) * 2.0;
                spine(v) + side * (up * x * w) - Vec3::Y * (x.abs() * w * 0.75)
            }, |p, _| mix(darken(green, 0.28), green, ((p - top).length() / 0.55).min(1.0)));
        }
    }
    g.tex(Tex::Bark);
    for i in 0..4 {
        let a = i as f32 * 1.6;
        g.ellipsoid_res(top + Vec3::new(a.cos() * 0.08, -0.07, a.sin() * 0.08), Vec3::splat(0.06), hex(0x9a6a3c), 8, 6);
    }
    g
}

/// Mata de hierba de hojas planas.
fn tuft(look: usize) -> Geo {
    let mut g = Geo::new();
    let c = [hex(0x8cc84a), hex(0x6db545), hex(0xc4cf62)][look % 3];
    g.tex(Tex::Leaf);
    for k in 0..11 {
        let a = k as f32 * 2.4 + look as f32;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos()) * 0.028;
        let h = 0.30 + 0.22 * (a * 3.1).sin().abs();
        for s in [1.0, -1.0] {
            g.surface(1, 3, false, |u, v| d * (0.03 + 0.05 * (k % 3) as f32 + 0.30 * h * v * v) + side * (s * (u * 2.0 - 1.0) * (1.0 - v * 0.95)) + Vec3::Y * (h * v - 0.03), |p, _| mix(darken(c, 0.35), c, (p.y / h * 1.4).clamp(0.0, 1.0)));
        }
    }
    g.relight(|p, n| (n * 0.3 + Vec3::Y + p * 0.4).normalize());
    g
}

/// Masa de copa con bultos, más clara por arriba; `n` son sus caras por vuelta.
fn puff(g: &mut Geo, n: usize, c: Vec3, r: Vec3, tint: Color, seed: f32) {
    g.tex(Tex::Leaf).surface(n, n * 2 / 3 + 1, true, |u, v| {
        let d = sphere_dir(u, v);
        c + d * r * (1.0 + 0.14 * (d.x * 5.0 + d.z * 4.0 + seed).sin())
    }, |_, n| mix(darken(tint, 0.34), lighten(tint, 0.14), (0.5 + 0.55 * n.y).clamp(0.0, 1.0)));
}

/// Árbol frondoso de 1,7 de alto: tronco abierto en ramas y copa de varias masas.
fn tree(c: Color, seed: f32) -> Geo {
    let mut g = Geo::new();
    let bark = hex(0x9a7350);
    let limb = |g: &mut Geo, a: Vec3, b: Vec3, ra: f32, rb: f32| {
        let q = Quat::from_rotation_arc(Vec3::Y, (b - a).normalize());
        g.tex(Tex::Bark).surface(6, 2, true, |u, v| {
            let t = u * TAU;
            a.lerp(b, v) + q * Vec3::new(t.cos(), 0.0, -t.sin()) * (ra + (rb - ra) * v.sqrt())
        }, |_, _| bark);
    };
    let fork = Vec3::new(0.05 * seed.sin(), 0.62, 0.05 * seed.cos());
    limb(&mut g, Vec3::NEG_Y * 0.12, fork, 0.13, 0.075);
    for i in 0..4 {
        let f = i as f32;
        let a = f * 1.57 + seed;
        let out = Vec3::new(a.cos() * 0.34, 0.98 + 0.13 * (seed * 3.0 + f * 1.9).sin(), a.sin() * 0.34);
        limb(&mut g, fork - Vec3::Y * 0.05, out, 0.055, 0.03);
        puff(&mut g, 9, out + Vec3::Y * 0.06, Vec3::new(0.34, 0.27, 0.34), mix(c, hex(0xc6dc52), 0.16 * (i % 2) as f32), seed + f);
    }
    puff(&mut g, 11, Vec3::new(0.05 * (seed * 4.0).sin(), 1.32, 0.0), Vec3::new(0.43, 0.36, 0.43), lighten(c, 0.05), seed + 7.0);
    g
}

/// Abeto de cuatro faldas.
fn pine(c: Color, seed: f32) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Bark).surface(7, 1, true, |u, v| { let a = u * TAU; Vec3::new(a.cos(), 0.0, -a.sin()) * (0.10 - 0.03 * v) + Vec3::Y * (0.6 * v - 0.12) }, |_, _| hex(0x80603f));
    g.tex(Tex::Leaf);
    for i in 0..4 {
        let k = i as f32;
        let (y, r, h) = (0.36 + k * 0.33, 0.5 - k * 0.105, 0.56 - k * 0.04);
        g.surface(16, 3, true, |u, v| {
            let a = -u * TAU;
            let (rr, yy) = [(r * 0.25, 0.10), (r, 0.0), (r * 0.42, h * 0.52), (0.0, h)][(v * 3.0).round() as usize];
            let wave = 1.0 + 0.10 * (u * 16.0 * PI).cos() * rr / r;
            Vec3::new(a.cos() * rr * wave, y + yy - 0.05 * (u * 16.0 * PI).cos() * rr / r + 0.02 * (a * 2.0 + seed + k).sin(), a.sin() * rr * wave)
        }, |p, n| mix(darken(c, 0.32), lighten(c, 0.12), ((p.y - y) / h * 0.7 + n.y * 0.4).clamp(0.0, 1.0)));
    }
    g
}

fn bush(c: Color, seed: f32) -> Geo {
    let mut g = Geo::new();
    for i in 0..4 {
        let a = i as f32 * 1.7 + seed;
        let r = 0.18 + 0.05 * (seed + i as f32).sin();
        puff(&mut g, 8, Vec3::new(a.cos() * 0.17, r * 0.75, a.sin() * 0.17), Vec3::new(r, r * 0.9, r), if i == 3 && c.to_srgba().red > 0.8 { hex(0x5aa845) } else { c }, seed + i as f32);
    }
    g
}

/// Corro de margaritas de cinco pétalos sobre hojas.
fn flowers(c: Color, seed: f32) -> Geo {
    let mut g = Geo::new();
    g.append(&tuft(seed as usize), Transform::from_scale(Vec3::new(0.55, 0.32, 0.55)));
    for i in 0..9 {
        let a = i as f32 * 2.4 + seed;
        let r = 0.075 * (i as f32).sqrt();
        let top = Vec3::new(a.cos() * r * 1.4, 0.13 + 0.07 * (a * 1.3).sin().abs(), a.sin() * r * 1.4);
        let lean = Quat::from_rotation_arc(Vec3::Y, (Vec3::Y * 1.6 + Vec3::new(a.cos(), 0.0, a.sin())).normalize());
        let rim: Vec<Vec3> = (0..10).map(|k| { let b = -k as f32 / 10.0 * TAU; top + lean * Vec3::new(b.cos(), 0.0, b.sin()) * if k % 2 == 0 { 0.062 } else { 0.034 } }).collect();
        g.tex(Tex::Plain).fan(top, &rim, |_| lean * Vec3::Y, c);
        let rim: Vec<Vec3> = (0..5).map(|k| { let b = -k as f32 / 5.0 * TAU; top + lean * Vec3::new(b.cos() * 0.02, 0.008, b.sin() * 0.02) }).collect();
        g.fan(top + lean * Vec3::Y * 0.016, &rim, |_| lean * Vec3::Y, hex(0xffc62e));
    }
    g
}

/// Los árboles de una parcela, simplificados.
fn far_model(kind: Kind, look: usize) -> Geo {
    let f = look as f32;
    let mut g = Geo::new();
    match kind {
        Kind::Palm => {
            let lean = [0.12, 0.42, 0.7][look % 3];
            let top = Vec3::new(lean, 1.78, 0.0);
            g.tex(Tex::Bark).surface(4, 2, true, |u, v| {
                let a = u * TAU;
                Vec3::new(lean * v * v + a.cos() * 0.06, 1.78 * v, -a.sin() * 0.06)
            }, |_, _| hex(0xc79a68));
            g.tex(Tex::Leaf);
            for i in 0..7 {
                let a = i as f32 / 7.0 * TAU;
                let (d, s) = (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new(-a.sin(), 0.0, a.cos()));
                for up in [1.0, -1.0] {
                    g.surface(1, 2, false, |u, v| top + d * v * 0.86 + s * (up * (u - 0.5) * 0.42 * (1.0 - (v * 2.0 - 0.8).powi(2)).max(0.1)) + Vec3::Y * (0.5 * v - 0.86 * v * v), |_, _| [hex(0x62ab40), hex(0x86c048)][i % 2]);
                }
            }
        }
        Kind::Pine => {
            let c = [hex(0x3f8f55), hex(0x2f7f58)][look % 2];
            g.tex(Tex::Leaf);
            for (y, r, h) in [(0.34, 0.48, 0.72), (0.86, 0.34, 0.80)] {
                g.surface(7, 1, true, |u, v| { let a = -u * TAU; Vec3::new(a.cos() * r * (1.0 - v), y + h * v, a.sin() * r * (1.0 - v)) }, |p, _| mix(darken(c, 0.25), lighten(c, 0.08), ((p.y - y) / h).clamp(0.0, 1.0)));
            }
        }
        _ => {
            let c = [hex(0x5fb03f), hex(0x7cc04a), hex(0x4a9a48), hex(0x93c552)][look % 4];
            g.tex(Tex::Bark).surface(4, 1, true, |u, v| { let a = u * TAU; Vec3::new(a.cos() * 0.09, v * 0.9 - 0.1, -a.sin() * 0.09) }, |_, _| hex(0x9a7350));
            puff(&mut g, 6, Vec3::new(0.0, 1.06, 0.0), Vec3::new(0.62, 0.36, 0.60), c, f);
            puff(&mut g, 5, Vec3::new(0.05, 1.34, 0.0), Vec3::new(0.42, 0.33, 0.42), c, f + 2.0);
        }
    }
    g.finer(4.0);
    g
}

pub(super) fn spawn(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let toy = kit.mats.toy.clone();
    let mut plots: HashMap<IVec2, Geo> = HashMap::new();
    let mut far: HashMap<(usize, usize), Geo> = HashMap::new();
    let center = |k: IVec2| { let p = (k.as_vec2() + 0.5) * PLOT; Vec3::new(p.x, height(p.x, p.y).max(0.0), p.y) };
    for p in sow() {
        let Plant { kind, look, at, roll } = p;
        let mesh = kit.cached_kind(["palmera isleña", "árbol isleño", "pino isleño", "arbusto isleño", "flores isleñas", "hierba isleña", "roca isleña"][kind as usize], look, || model(kind, look));
        let reach = match kind { Kind::Palm | Kind::Tree | Kind::Pine => NEAR, Kind::Bush => 230.0, Kind::Rock => 110.0 + 130.0 * at.scale.x, _ => SMALL };
        let range = VisibilityRange { start_margin: 0.0..0.0, end_margin: reach * 0.9..reach, use_aabb: false };
        let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), at, range)).id();
        kids.push(e);
        match kind {
            Kind::Palm | Kind::Tree | Kind::Pine => {
                let cell = (at.translation.xz() / PLOT).floor().as_ivec2();
                let g = far.entry((kind as usize, look)).or_insert_with(|| far_model(kind, look));
                plots.entry(cell).or_default().append(g, at.with_translation(at.translation - center(cell)));
            }
            Kind::Flowers | Kind::Tuft => { kit.commands.entity(e).insert((Extra(roll), NotShadowCaster)); }
            Kind::Bush => { kit.commands.entity(e).insert(Extra(roll * 0.9)); }
            Kind::Rock => {}
        }
    }
    for (cell, g) in plots {
        let e = kit.toy(g, Transform::from_translation(center(cell)));
        // Entra antes de que se vaya el último árbol suelto de la parcela.
        let from = NEAR * 0.9 - PLOT * 0.71;
        kit.commands.entity(e).insert(VisibilityRange { start_margin: from - 6.0..from, end_margin: 1e5..1e5, use_aabb: false });
        kids.push(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_grows_on_roads_courts_or_water() {
        let all = sow();
        let count = |k: Kind| all.iter().filter(|p| p.kind == k).count();
        let n = [Kind::Palm, Kind::Tree, Kind::Pine, Kind::Bush, Kind::Flowers, Kind::Tuft, Kind::Rock].map(count);
        assert!(n.iter().all(|n| *n > 60), "{n:?}");
        assert!(all.len() < 10_000, "{n:?}");
        for p in all.iter().filter(|p| p.kind != Kind::Rock) {
            let q = p.at.translation;
            assert!(q.y > 0.6, "{:?} en el agua: {q}", p.kind);
            assert!(verge(q.xz()) > 1.0, "{:?} en la calzada: {q}", p.kind);
        }
        println!("{n:?}");
    }
}
