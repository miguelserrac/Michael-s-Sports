//! Texturas procedurales: se pintan en memoria al arrancar, sin ningún archivo.
//!
//! `atlas` genera una textura por capas (`Tex`) que comparten todos los objetos: cada
//! vértice dice de qué está hecho. `Painter` dibuja a mano alzada, con bordes
//! suavizados, lo que necesita un dibujo concreto: casillas y caras.

use std::f32::consts::TAU;
use std::sync::OnceLock;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension};

/// Material de una superficie: capa de la textura común.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tex {
    /// Pintura mate con leves variaciones.
    #[default]
    Plain,
    Grass,
    Rock,
    Sand,
    Wood,
    Bark,
    Leaf,
    Skin,
    Cloth,
    Hair,
    Basalt,
    Lava,
    Masonry,
    Water,
    Snow,
    /// Hielo azulado con grietas blancas.
    Ice,
    /// Ladrillo visto, ya con su color.
    Brick,
    /// Metal cepillado, sin brillos.
    Metal,
    /// Lona de feria a rayas rojas y crema.
    Stripes,
    /// Azulejo con su lechada.
    Tiles,
    Cobble,
    Parquet,
    /// Mantel a cuadros rojos.
    Gingham,
    Concrete,
    /// Terciopelo con pliegues, para telones y alfombras.
    Velvet,
    /// Luz propia del color del vértice: bombillas, ventanas, neones.
    Lamp,
    /// Sin capa: el color sale de la textura propia del material (caras, casillas).
    Own,
}

/// Cómo refleja la luz cada superficie.
#[derive(Clone, Copy, Debug)]
pub struct Finish {
    pub roughness: f32,
    pub reflectance: f32,
    /// Relieve aparente.
    pub bump: f32,
    /// Luz propia.
    pub glow: f32,
    /// Repeticiones de la textura por unidad de mundo.
    pub scale: f32,
}

impl Tex {
    pub const LAYERS: [Tex; 26] = [
        Tex::Plain, Tex::Grass, Tex::Rock, Tex::Sand, Tex::Wood, Tex::Bark, Tex::Leaf,
        Tex::Skin, Tex::Cloth, Tex::Hair, Tex::Basalt, Tex::Lava, Tex::Masonry, Tex::Water,
        Tex::Snow, Tex::Ice, Tex::Brick, Tex::Metal, Tex::Stripes, Tex::Tiles, Tex::Cobble, Tex::Parquet, Tex::Gingham,
        Tex::Concrete, Tex::Velvet, Tex::Lamp,
    ];

    pub fn layer(self) -> f32 {
        Self::LAYERS.iter().position(|t| *t == self).map_or(-1.0, |i| i as f32)
    }

    pub fn finish(self) -> Finish {
        let f = |roughness, reflectance, bump, glow, scale| Finish { roughness, reflectance, bump, glow, scale };
        match self {
            Tex::Plain | Tex::Own => f(0.82, 0.18, 0.15, 0.0, 0.5),
            Tex::Grass => f(0.94, 0.12, 0.5, 0.0, 0.3),
            Tex::Rock => f(0.96, 0.10, 1.0, 0.0, 0.3),
            Tex::Sand => f(0.92, 0.12, 0.35, 0.0, 0.4),
            Tex::Wood => f(0.88, 0.14, 0.6, 0.0, 0.8),
            Tex::Bark => f(0.90, 0.12, 0.9, 0.0, 1.2),
            Tex::Leaf => f(0.90, 0.14, 0.9, 0.0, 1.0),
            Tex::Skin => f(0.86, 0.16, 0.0, 0.0, 1.5),
            Tex::Cloth => f(0.94, 0.08, 0.0, 0.0, 0.9),
            Tex::Hair => f(0.80, 0.14, 0.12, 0.0, 1.6),
            Tex::Basalt => f(0.95, 0.10, 0.9, 0.0, 0.3),
            Tex::Lava => f(0.85, 0.10, 0.2, 2.6, 0.22),
            Tex::Masonry => f(0.92, 0.12, 0.8, 0.0, 0.55),
            Tex::Water => f(0.16, 0.45, 0.3, 0.0, 0.2),
            Tex::Snow => f(0.95, 0.12, 0.7, 0.0, 0.25),
            Tex::Ice => f(0.74, 0.20, 0.4, 0.0, 0.18),
            Tex::Brick => f(0.93, 0.10, 0.8, 0.0, 0.5),
            Tex::Metal => f(0.74, 0.20, 0.12, 0.0, 0.7),
            Tex::Stripes => f(0.94, 0.08, 0.1, 0.0, 0.42),
            Tex::Tiles => f(0.78, 0.18, 0.5, 0.0, 0.55),
            Tex::Cobble => f(0.94, 0.10, 1.0, 0.0, 0.28),
            Tex::Parquet => f(0.84, 0.15, 0.3, 0.0, 0.36),
            Tex::Gingham => f(0.94, 0.08, 0.08, 0.0, 1.1),
            Tex::Concrete => f(0.95, 0.10, 0.6, 0.0, 0.2),
            Tex::Velvet => f(0.96, 0.06, 0.5, 0.0, 0.6),
            Tex::Lamp => f(0.90, 0.05, 0.0, 1.35, 0.5),
        }
    }
}

// ---------------------------------------------------------------- Ruido que se repite

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ seed.wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

/// Ruido de valor en `[0, 1]`; `nx`, `ny` son las celdas por lado y encaja al repetirse.
fn noise(uv: Vec2, nx: i32, ny: i32, seed: u32) -> f32 {
    let p = uv * Vec2::new(nx as f32, ny as f32);
    let i = p.floor();
    let f = p - i;
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let (x, y) = (i.x as i32, i.y as i32);
    let at = |dx: i32, dy: i32| hash((x + dx).rem_euclid(nx), (y + dy).rem_euclid(ny), seed);
    let a = at(0, 0) + (at(1, 0) - at(0, 0)) * f.x;
    let b = at(0, 1) + (at(1, 1) - at(0, 1)) * f.x;
    a + (b - a) * f.y
}

/// Suma de octavas de ruido, normalizada a `[0, 1]`.
fn fbm(uv: Vec2, base: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut total) = (0.0, 0.5, 0.0);
    for o in 0..octaves {
        sum += amp * noise(uv, base << o, base << o, seed + o * 17);
        total += amp;
        amp *= 0.5;
    }
    sum / total
}

/// Celdas de Voronoi: distancia a la semilla más cercana, a la segunda, y azar de la celda.
fn cells(uv: Vec2, n: i32, seed: u32) -> (f32, f32, f32) {
    let p = uv * n as f32;
    let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
    let (mut d1, mut d2, mut id) = (9.0f32, 9.0f32, 0.0);
    for j in -1..=1 {
        for i in -1..=1 {
            let (cx, cy) = ((x + i).rem_euclid(n), (y + j).rem_euclid(n));
            let c = Vec2::new((x + i) as f32 + hash(cx, cy, seed), (y + j) as f32 + hash(cx, cy, seed + 1));
            let d = c.distance(p);
            if d < d1 {
                (d1, d2, id) = (d, d1, hash(cx, cy, seed + 2));
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    (d1, d2, id)
}

/// Ruido continuo en el plano, para dar irregularidad a terrenos y siluetas.
pub fn wobble(p: Vec2, seed: u32) -> f32 {
    fbm(p / 64.0, 8, 3, seed) * 2.0 - 1.0
}

fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rgb(c: u32) -> Vec3 {
    Vec3::new((c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32) / 255.0
}

/// Color sRGB y altura de un punto de una capa.
fn texel(t: Tex, uv: Vec2) -> (Vec3, f32) {
    let warp = |k: f32, seed: u32| uv + Vec2::new(fbm(uv, 4, 3, seed) - 0.5, fbm(uv, 4, 3, seed + 50) - 0.5) * k;
    match t {
        Tex::Plain | Tex::Own => {
            let n = fbm(uv, 6, 4, 1);
            (Vec3::splat(0.93 + 0.07 * n), n)
        }
        Tex::Grass => {
            let tone = fbm(uv, 5, 4, 11);
            let (mut c, mut h) = (rgb(0x3f8a2c).lerp(rgb(0x6fb43a), step(0.25, 0.75, tone)) * 0.86, 0.25);
            // Tres pasadas de briznas sueltas, cada una con su tono e inclinación.
            for layer in 0..3 {
                let n = 34;
                let p = uv * n as f32 + Vec2::splat(layer as f32 * 0.37);
                let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
                for j in -1..=1 {
                    for i in -1..=1 {
                        let k = |s: u32| hash((x + i).rem_euclid(n), (y + j).rem_euclid(n), s + layer * 9);
                        let root = Vec2::new((x + i) as f32 + k(200), (y + j) as f32 + k(201));
                        let lean = Vec2::from_angle((k(202) - 0.5) * 2.2 + TAU * 0.25) * (0.7 + 0.5 * k(203));
                        let t = ((p - root).dot(lean) / lean.length_squared()).clamp(0.0, 1.0);
                        let d = (p - root - lean * t).length() - 0.12 * (1.0 - t);
                        let on = step(0.03, -0.03, d);
                        let blade = rgb(0x4d9a30).lerp(rgb(0xa6d94c), 0.35 * k(204) + 0.45 * t + 0.2 * tone);
                        c = c.lerp(blade, on);
                        h += (0.35 + 0.5 * t - h) * on;
                    }
                }
            }
            (c, h)
        }
        Tex::Rock => {
            // Estratos de grosor desigual, con cornisas en sombra y grietas verticales.
            let w = warp(0.07, 21);
            let y = w.y * 9.0 + 0.55 * (w.y * TAU * 2.0).sin();
            let (k, f) = ((y.floor() as i32).rem_euclid(9), y - y.floor());
            let tone = hash(k, 7, 22);
            let ledge = step(0.0, 0.16, f) * (1.0 - 0.35 * step(0.7, 1.0, f));
            let n = 3 + (hash(k, 9, 23) * 4.0) as i32;
            let x = w.x * n as f32 + hash(k, 11, 24) + 0.12 * (f * 5.0 + k as f32).sin();
            let (j, g) = ((x.floor() as i32).rem_euclid(n), (x - x.floor() - 0.5).abs());
            let split = if hash(j, k, 26) < 0.7 { step(0.0, 0.035, g) } else { 1.0 };
            let block = hash(j + 3, k, 27);
            let grain = fbm(uv, 22, 4, 25);
            let vein = step(0.02, 0.0, (fbm(warp(0.2, 28), 4, 3, 29) - 0.5).abs());
            let c = rgb(0x7f7568).lerp(rgb(0xc0a883), 0.6 * tone + 0.4 * block);
            let c = c * (0.5 + 0.5 * ledge) * (0.68 + 0.32 * split) * (0.78 + 0.4 * grain) + Vec3::splat(0.09) * vein;
            (c, (0.35 + 0.3 * tone + 0.15 * block + 0.2 * grain) * (0.35 + 0.65 * ledge) * (0.5 + 0.5 * split))
        }
        Tex::Sand => {
            let grain = noise(uv, 200, 200, 31);
            let dune = 0.5 + 0.5 * ((warp(0.22, 32).y * 9.0) * TAU).sin();
            let c = rgb(0xe6c78c).lerp(rgb(0xf8e6b8), 0.5 * dune + 0.5 * fbm(uv, 5, 3, 33));
            (c * (0.93 + 0.1 * grain), 0.6 * dune + 0.25 * grain)
        }
        Tex::Wood => {
            let boards = 4.0;
            let k = (uv.x * boards).floor();
            let edge = (uv.x * boards - k - 0.5).abs() * 2.0;
            let tone = hash(k as i32, 3, 41);
            let g = noise(Vec2::new(uv.x + 0.02 * (uv.y * TAU + k * 2.0).sin(), uv.y + tone), 72, 5, 42);
            let fine = noise(uv, 180, 10, 43);
            let gap = step(1.0, 0.93, edge);
            let v = (0.72 + 0.2 * tone + 0.2 * (g - 0.5) + 0.1 * (fine - 0.5)) * (0.45 + 0.55 * gap);
            (Vec3::new(v, v * 0.985, v * 0.96) * 1.08, (0.5 + 0.35 * g) * gap)
        }
        Tex::Bark => {
            let ridge = noise(Vec2::new(uv.x + 0.05 * (uv.y * TAU * 2.0).sin(), uv.y), 26, 6, 51);
            let ring = 0.5 + 0.5 * ((uv.y * 9.0 + 0.7 * fbm(uv, 4, 2, 52)) * TAU).sin();
            let v = 0.6 + 0.3 * ridge + 0.16 * ring;
            (Vec3::new(v, v * 0.97, v * 0.92), 0.6 * ridge + 0.4 * ring)
        }
        Tex::Leaf => {
            // Dos capas de hojitas superpuestas.
            let (a, b, id) = cells(warp(0.05, 60), 15, 61);
            let (c, d, id2) = cells(uv, 24, 63);
            let leaf = step(0.0, 0.3, b - a) * (1.0 - 0.6 * a);
            let small = step(0.0, 0.3, d - c) * (1.0 - 0.6 * c);
            let v = 0.52 + 0.42 * leaf + 0.18 * small + 0.2 * (id - 0.5) + 0.08 * id2;
            (Vec3::new(v * (0.96 + 0.1 * id), v, v * 0.88), 0.65 * leaf + 0.35 * small)
        }
        Tex::Skin => {
            let n = fbm(uv, 8, 4, 71);
            (Vec3::new(0.985 + 0.015 * n, 0.965 + 0.03 * n, 0.955 + 0.035 * n), n)
        }
        Tex::Cloth => {
            // Algodón liso: color limpio, con una variación tan leve que solo quita rigidez.
            let n = fbm(uv, 3, 2, 81);
            (Vec3::splat(0.965 + 0.035 * n), n)
        }
        Tex::Hair => {
            let s = noise(Vec2::new(uv.x + 0.02 * (uv.y * TAU).sin(), uv.y), 54, 3, 91);
            let f = noise(uv, 130, 4, 92);
            // Hebras suaves: el volumen lo ponen los mechones.
            let v = 0.90 + 0.09 * s + 0.03 * f;
            (Vec3::splat(v), 0.7 * s + 0.3 * f)
        }
        Tex::Basalt => {
            let (d1, d2, id) = cells(warp(0.1, 101), 7, 102);
            let crack = step(0.0, 0.08, d2 - d1);
            let n = fbm(uv, 12, 4, 103);
            let c = rgb(0x3a2f33).lerp(rgb(0x6d5a56), 0.6 * n + 0.4 * id) * (0.5 + 0.5 * crack);
            (c + rgb(0x3a1204) * (1.0 - crack), (0.4 + 0.4 * n + 0.2 * id - 0.15 * d1) * (0.4 + 0.6 * crack))
        }
        Tex::Lava => {
            let (d1, d2, id) = cells(warp(0.2, 111), 5, 112);
            let hot = 1.0 - step(0.02, 0.34, d2 - d1);
            let swirl = fbm(warp(0.3, 113), 6, 4, 114);
            let heat = (0.22 + 0.9 * hot + 0.5 * (swirl - 0.45) - 0.12 * id).clamp(0.0, 1.0);
            let c = if heat < 0.35 {
                rgb(0x3d0a04).lerp(rgb(0xc42a06), heat / 0.35)
            } else if heat < 0.7 {
                rgb(0xc42a06).lerp(rgb(0xff8a12), (heat - 0.35) / 0.35)
            } else {
                rgb(0xff8a12).lerp(rgb(0xffe680), (heat - 0.7) / 0.3)
            };
            (c, 1.0 - heat * 0.8 - 0.1 * d1)
        }
        Tex::Masonry => {
            let rows = 4.0;
            let r = (uv.y * rows).floor();
            let x = uv.x * 3.0 + if r as i32 % 2 == 0 { 0.0 } else { 0.5 };
            let k = x.floor().rem_euclid(3.0);
            let f = Vec2::new(x - x.floor(), uv.y * rows - r);
            let e = (f.x.min(1.0 - f.x) / 3.0).min(f.y.min(1.0 - f.y) / rows);
            let face = step(0.004, 0.018, e);
            let tone = hash(k as i32, r as i32, 121);
            let n = fbm(uv, 16, 4, 122);
            let v = (0.74 + 0.18 * tone + 0.16 * (n - 0.5)) * (0.55 + 0.45 * face);
            (Vec3::new(v, v * 0.985, v * 0.95) * 1.06, (0.5 + 0.3 * n + 0.15 * tone) * face)
        }
        Tex::Water => {
            let (d1, d2, _) = cells(warp(0.12, 131), 6, 132);
            let line = 1.0 - step(0.0, 0.28, d2 - d1);
            (Vec3::splat(line), 0.6 * d1 + 0.4 * fbm(uv, 5, 3, 133))
        }
        Tex::Snow => {
            let drift = fbm(warp(0.16, 140), 4, 4, 141);
            let grain = noise(uv, 170, 170, 142);
            let c = rgb(0xc9def2).lerp(rgb(0xffffff), step(0.22, 0.7, drift) * 0.8 + 0.2 * grain);
            // Algún cristalito suelto.
            (c + Vec3::splat(0.06) * step(0.93, 0.98, noise(uv, 110, 110, 143)), 0.8 * drift + 0.2 * grain)
        }
        Tex::Ice => {
            let (d1, d2, id) = cells(warp(0.14, 150), 5, 151);
            let crack = step(0.035, 0.0, d2 - d1);
            let depth = fbm(warp(0.2, 152), 5, 4, 153);
            let vein = step(0.02, 0.0, (fbm(warp(0.1, 154), 5, 3, 155) - 0.5).abs());
            let c = rgb(0x7cc3e6).lerp(rgb(0xd8f3ff), 0.75 * depth + 0.25 * id);
            (c.lerp(Vec3::ONE, 0.75 * crack + 0.45 * vein), 0.6 - 0.35 * crack - 0.15 * vein + 0.3 * depth)
        }
        Tex::Brick => {
            let (cols, rows) = (4.0, 10.0);
            let r = (uv.y * rows).floor();
            let x = uv.x * cols + if r as i32 % 2 == 0 { 0.0 } else { 0.5 };
            let k = x.floor().rem_euclid(cols);
            let f = Vec2::new(x - x.floor(), uv.y * rows - r);
            let e = (f.x.min(1.0 - f.x) / cols).min(f.y.min(1.0 - f.y) / rows);
            let face = step(0.004, 0.012, e + 0.004 * (noise(uv, 60, 60, 160) - 0.5));
            let (tone, n) = (hash(k as i32, r as i32, 161), fbm(uv, 24, 4, 162));
            let clay = rgb(0x9c4632).lerp(rgb(0xd98660), 0.65 * tone + 0.35 * n) * (0.82 + 0.3 * n);
            (rgb(0xcfc3b2).lerp(clay, face), (0.45 + 0.4 * n) * face)
        }
        Tex::Metal => {
            let brush = noise(uv, 5, 230, 171);
            let long = noise(uv, 2, 90, 172);
            let v = 0.8 + 0.12 * brush + 0.08 * long;
            (Vec3::new(v * 0.985, v, v * 1.015), 0.6 * brush + 0.4 * long)
        }
        Tex::Stripes => {
            let s = (uv.x * 4.0).fract();
            let red = step(0.0, 0.02, s) * step(0.5, 0.48, s);
            let weave = 0.93 + 0.07 * noise(uv, 150, 150, 181);
            (rgb(0xfff4df).lerp(rgb(0xe0393c), red) * weave, 0.5 + 0.5 * (weave - 0.93) / 0.07)
        }
        Tex::Tiles => {
            let n = 5.0;
            let (p, k) = (uv * n, (uv * n).floor());
            let f = p - k;
            let e = f.x.min(1.0 - f.x).min(f.y.min(1.0 - f.y));
            let face = step(0.02, 0.06, e);
            let tone = hash(k.x as i32, k.y as i32, 191);
            let glaze = fbm(uv, 9, 3, 192);
            let v = 0.86 + 0.09 * tone + 0.06 * glaze;
            // Uno de cada cuantos lleva una flor pintada.
            let q = f - Vec2::splat(0.5);
            let petal = q.length() - 0.2 - 0.07 * (q.to_angle() * 4.0).cos();
            let flower = if tone > 0.72 { step(0.025, 0.0, petal) * step(0.05, 0.08, q.length()) } else { 0.0 };
            let c = Vec3::new(v, v * 0.995, v * 0.98).lerp(rgb(0x4f8fc8), 0.75 * flower);
            (rgb(0xb9b2a6).lerp(c, face), 0.8 * face + 0.1 * glaze)
        }
        Tex::Cobble => {
            let (d1, d2, id) = cells(warp(0.03, 200), 8, 201);
            let stone = step(0.03, 0.22, d2 - d1);
            let n = fbm(uv, 20, 4, 202);
            let c = rgb(0x8f8577).lerp(rgb(0xd6c8b0), 0.6 * id + 0.4 * n) * (0.86 + 0.24 * n);
            (rgb(0x6b6250).lerp(c, stone), stone * (0.9 - 0.5 * d1) + 0.1 * n)
        }
        Tex::Parquet => {
            // Damero de grupos de tablillas, unas a lo largo y otras a lo ancho.
            let n = 6.0;
            let k = (uv * n).floor();
            let mut f = uv * n - k;
            if (k.x + k.y) as i32 % 2 == 0 {
                f = f.yx();
            }
            let s = (f.x * 4.0).floor();
            let e = (f.x * 4.0 - s).min(1.0 - f.x * 4.0 + s) / 4.0;
            let gap = step(0.0, 0.03, e.min(f.y).min(1.0 - f.y));
            let tone = hash(k.x as i32 * 7 + s as i32, k.y as i32, 211);
            let g = noise(if (k.x + k.y) as i32 % 2 == 0 { uv.yx() } else { uv }, 150, 9, 212);
            let v = (0.76 + 0.2 * tone + 0.1 * (g - 0.5)) * (0.55 + 0.45 * gap);
            (Vec3::new(v, v * 0.985, v * 0.955) * 1.05, (0.6 + 0.3 * g) * gap)
        }
        Tex::Gingham => {
            let on = |x: f32| (x * 6.0).fract() < 0.5;
            let c = match (on(uv.x), on(uv.y)) {
                (true, true) => rgb(0xd93a3f),
                (false, false) => rgb(0xfffaf2),
                _ => rgb(0xf0999a),
            };
            let weave = noise(uv, 180, 180, 221);
            (c * (0.93 + 0.07 * weave), weave)
        }
        Tex::Concrete => {
            let n = fbm(uv, 6, 5, 231);
            let pit = step(0.86, 0.93, noise(uv, 60, 60, 232));
            let p = uv * 2.0;
            let f = p - p.floor();
            let seam = step(0.0, 0.012, f.x.min(1.0 - f.x).min(f.y.min(1.0 - f.y)));
            let v = (0.74 + 0.26 * n - 0.14 * pit) * (0.62 + 0.38 * seam);
            (Vec3::new(v, v * 0.995, v * 0.975), (0.6 * n + 0.3 - 0.3 * pit) * seam)
        }
        Tex::Velvet => {
            let fold = 0.5 + 0.5 * ((uv.x + 0.012 * (uv.y * TAU).sin()) * TAU * 5.0).sin();
            let pile = noise(uv, 160, 160, 241);
            (Vec3::splat(0.6 + 0.34 * fold + 0.08 * pile), 0.85 * fold + 0.15 * pile)
        }
        Tex::Lamp => (Vec3::splat(0.97 + 0.03 * noise(uv, 8, 8, 251)), 0.5),
    }
}

const SIDE: usize = 512;

/// Añade detrás de `level0` sus versiones reducidas, para que de lejos no parpadee.
fn with_mips(level0: Vec<u8>, side: usize) -> Vec<u8> {
    let mut out = level0.clone();
    let (mut prev, mut n) = (level0, side);
    while n > 1 {
        let half = n / 2;
        let mut next = Vec::with_capacity(half * half * 4);
        for y in 0..half {
            for x in 0..half {
                for c in 0..4 {
                    let at = |dx: usize, dy: usize| prev[((y * 2 + dy) * n + x * 2 + dx) * 4 + c] as u32;
                    next.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
                }
            }
        }
        out.extend(&next);
        (prev, n) = (next, half);
    }
    out
}

fn image(data: Vec<u8>, side: usize, layers: usize, wrap: ImageAddressMode) -> Image {
    let mut img = Image { data: Some(data), ..default() };
    img.texture_descriptor.size = Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: layers as u32 };
    img.texture_descriptor.dimension = TextureDimension::D2;
    img.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
    img.texture_descriptor.mip_level_count = side.ilog2() + 1;
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: wrap,
        address_mode_v: wrap,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    img.asset_usage = RenderAssetUsages::RENDER_WORLD;
    if layers > 1 {
        img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
    }
    img
}

/// Textura con una capa por material. Se calcula una vez, repartida entre hilos.
pub fn atlas() -> Image {
    static DATA: OnceLock<Vec<u8>> = OnceLock::new();
    let data = DATA.get_or_init(|| {
        std::thread::scope(|s| {
            let jobs: Vec<_> = Tex::LAYERS
                .into_iter()
                .map(|t| {
                    s.spawn(move || {
                        let mut px = Vec::with_capacity(SIDE * SIDE * 4);
                        for i in 0..SIDE * SIDE {
                            let uv = Vec2::new((i % SIDE) as f32, (i / SIDE) as f32) / SIDE as f32;
                            let (c, h) = texel(t, uv);
                            px.extend(c.extend(h).to_array().map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
                        }
                        with_mips(px, SIDE)
                    })
                })
                .collect();
            jobs.into_iter().flat_map(|j| j.join().expect("las texturas no fallan")).collect()
        })
    });
    image(data.clone(), SIDE, Tex::LAYERS.len(), ImageAddressMode::Repeat)
}

// ---------------------------------------------------------------- Dibujo con formas

/// Lienzo cuadrado con el origen en el centro (Y hacia arriba) y formas de borde suave.
/// Cada forma es una función de distancia: negativa dentro, positiva fuera.
#[derive(Clone)]
pub struct Painter {
    side: usize,
    /// Coordenadas del borde: el lienzo va de `-half` a `half`.
    half: Vec2,
    px: Vec<Vec4>,
}

fn color4(c: Color) -> Vec4 {
    Vec4::from_array(c.to_srgba().to_f32_array())
}

impl Painter {
    /// Lienzo con coordenadas de -1 a 1.
    pub fn new(side: usize, background: Color) -> Self {
        Self::sized(side, Vec2::ONE, background)
    }

    pub fn sized(side: usize, half: Vec2, background: Color) -> Self {
        Self { side, half, px: vec![color4(background); side * side] }
    }

    fn point(&self, x: usize, y: usize) -> Vec2 {
        let n = self.side as f32;
        Vec2::new((x as f32 + 0.5) / n * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / n * 2.0) * self.half
    }

    /// Pinta donde `shape` sea negativa, solo dentro de la caja `center ± half`.
    pub fn fill_in(&mut self, center: Vec2, half: Vec2, color: Color, shape: impl Fn(Vec2) -> f32) -> &mut Self {
        let n = self.side as f32;
        let (center, half) = (center / self.half, half / self.half);
        let sharp = n * 0.5 / self.half.max_element();
        let to_px = |v: f32| ((v + 1.0) * 0.5 * n) as isize;
        let max = self.side as isize - 1;
        let (x0, x1) = (to_px(center.x - half.x).clamp(0, max), to_px(center.x + half.x).clamp(0, max));
        let (y0, y1) = (to_px(-center.y - half.y).clamp(0, max), to_px(-center.y + half.y).clamp(0, max));
        let c = color4(color);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let p = self.point(x as usize, y as usize);
                let a = (0.5 - shape(p) * sharp).clamp(0.0, 1.0) * c.w;
                if a > 0.0 {
                    let d = &mut self.px[y as usize * self.side + x as usize];
                    *d = d.truncate().lerp(c.truncate(), a).extend(d.w + (1.0 - d.w) * a);
                }
            }
        }
        self
    }

    pub fn fill(&mut self, color: Color, shape: impl Fn(Vec2) -> f32) -> &mut Self {
        self.fill_in(Vec2::ZERO, self.half, color, shape)
    }

    pub fn ellipse(&mut self, c: Vec2, r: Vec2, color: Color) -> &mut Self {
        self.fill_in(c, r + Vec2::splat(0.03), color, |p| ellipse(p - c, r))
    }

    pub fn circle(&mut self, c: Vec2, r: f32, color: Color) -> &mut Self {
        self.ellipse(c, Vec2::splat(r), color)
    }

    /// Trazo de grosor `w` (radio) por una lista de puntos.
    pub fn line(&mut self, pts: &[Vec2], w: f32, color: Color) -> &mut Self {
        let (c, h) = bounds(pts, w + 0.03);
        self.fill_in(c, h, color, |p| polyline(p, pts) - w)
    }

    pub fn polygon(&mut self, pts: &[Vec2], color: Color) -> &mut Self {
        self.polygon_grown(pts, 0.0, color)
    }

    /// Polígono con las esquinas redondeadas `grow` hacia fuera.
    pub fn polygon_grown(&mut self, pts: &[Vec2], grow: f32, color: Color) -> &mut Self {
        let (c, h) = bounds(pts, grow + 0.03);
        self.fill_in(c, h, color, |p| polygon(p, pts) - grow)
    }

    pub fn rect(&mut self, c: Vec2, half: Vec2, radius: f32, color: Color) -> &mut Self {
        self.fill_in(c, half + Vec2::splat(0.03), color, |p| rounded_rect(p - c, half, radius))
    }

    /// Texto con cifras, «+» y «-»; `h` es la altura de las cifras.
    pub fn number(&mut self, text: &str, c: Vec2, h: f32, w: f32, color: Color) -> &mut Self {
        let advance = h * 0.74;
        let x0 = c.x - advance * (text.chars().count() as f32 - 1.0) / 2.0;
        for (i, ch) in text.chars().enumerate() {
            let o = Vec2::new(x0 + advance * i as f32, c.y);
            for s in strokes(ch) {
                let pts: Vec<Vec2> = s.iter().map(|p| o + *p * h).collect();
                self.line(&pts, w, color);
            }
        }
        self
    }

    /// Texto con la letra gruesa del juego, girado `angle` alrededor de `c`. `h` es la altura de
    /// una mayúscula.
    pub fn text(&mut self, text: &str, c: Vec2, angle: f32, h: f32, color: Color) -> &mut Self {
        let turn = Vec2::from_angle(angle);
        for mut glyph in lettering(text, h) {
            glyph.iter_mut().flatten().for_each(|p| *p = c + turn.rotate(*p));
            let all: Vec<Vec2> = glyph.iter().flatten().copied().collect();
            let (mid, half) = bounds(&all, 0.01);
            self.fill_in(mid, half, color, |p| outline(p, &glyph));
        }
        self
    }

    /// Multiplica cada punto por un color; sirve para dar grano a todo el dibujo.
    pub fn tint(&mut self, f: impl Fn(Vec2) -> Vec3) -> &mut Self {
        for i in 0..self.px.len() {
            let k = f(self.point(i % self.side, i / self.side));
            let d = &mut self.px[i];
            *d = (d.truncate() * k).extend(d.w);
        }
        self
    }

    pub fn image(self) -> Image {
        let data = self.px.iter().flat_map(|c| c.to_array().map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)).collect();
        image(with_mips(data, self.side), self.side, 1, ImageAddressMode::ClampToEdge)
    }

    #[cfg(test)]
    pub fn pixels(&self) -> &[Vec4] {
        &self.px
    }
}

/// Imagen cuadrada calculada punto a punto, repartida entre hilos. `f` recibe la posición de 0 a
/// 1 (con Y hacia abajo) y devuelve el color sRGB. Para láminas grandes, donde `Painter` tarda.
pub fn shaded(side: usize, tiled: bool, f: impl Fn(Vec2) -> Vec4 + Sync) -> Image {
    let rows = side.div_ceil(std::thread::available_parallelism().map_or(4, |n| n.get()));
    let mut data = vec![0u8; side * side * 4];
    std::thread::scope(|s| {
        for (k, part) in data.chunks_mut(rows * side * 4).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (i, px) in part.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let at = Vec2::new((i % side) as f32 + 0.5, (k * rows + i / side) as f32 + 0.5) / side as f32;
                    *px = f(at).to_array().map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
                }
            });
        }
    });
    image(with_mips(data, side), side, 1, if tiled { ImageAddressMode::Repeat } else { ImageAddressMode::ClampToEdge })
}

/// Grano de piedra muy suave, para `Painter::tint`.
pub fn grain(p: Vec2) -> Vec3 {
    Vec3::splat(0.93 + 0.1 * fbm(p * 0.5 + 0.5, 12, 4, 7))
}

/// Contornos de cada letra de un texto centrado en el origen.
pub fn lettering(text: &str, h: f32) -> Vec<Vec<Vec<Vec2>>> {
    struct Pen {
        loops: Vec<Vec<Vec2>>,
        at: Vec2,
    }
    impl Pen {
        fn curve(&mut self, to: Vec2, f: impl Fn(f32) -> Vec2) {
            if let Some(l) = self.loops.last_mut() {
                l.extend((1..=5).map(|i| f(i as f32 / 5.0)));
            }
            self.at = to;
        }
    }
    impl ttf_parser::OutlineBuilder for Pen {
        fn move_to(&mut self, x: f32, y: f32) {
            self.at = Vec2::new(x, y);
            self.loops.push(vec![self.at]);
        }
        fn line_to(&mut self, x: f32, y: f32) {
            let to = Vec2::new(x, y);
            self.curve(to, |_| to);
        }
        fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
            let (a, b, c) = (self.at, Vec2::new(x1, y1), Vec2::new(x, y));
            self.curve(c, |t| a.lerp(b, t).lerp(b.lerp(c, t), t));
        }
        fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
            let (a, b, c, d) = (self.at, Vec2::new(x1, y1), Vec2::new(x2, y2), Vec2::new(x, y));
            self.curve(d, |t| {
                let (p, q, r) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
                p.lerp(q, t).lerp(q.lerp(r, t), t)
            });
        }
        fn close(&mut self) {}
    }
    let Ok(face) = ttf_parser::Face::parse(crate::kit::FONT_BOLD_BYTES, 0) else { return vec![] };
    let cap = face.capital_height().filter(|c| *c > 0).unwrap_or(700) as f32;
    let (mut x, mut out) = (0.0, vec![]);
    for ch in text.chars() {
        let Some(id) = face.glyph_index(ch) else { continue };
        let mut pen = Pen { loops: vec![], at: Vec2::ZERO };
        face.outline_glyph(id, &mut pen);
        pen.loops.iter_mut().flatten().for_each(|p| p.x += x);
        x += face.glyph_hor_advance(id).unwrap_or(0) as f32;
        pen.loops.iter_mut().for_each(|l| l.dedup());
        if !pen.loops.is_empty() {
            out.push(pen.loops);
        }
    }
    let k = h / cap;
    out.iter_mut().flatten().flatten().for_each(|p| *p = (*p - Vec2::new(x, cap) / 2.0) * k);
    out
}

/// Distancia al borde de una letra, con sus huecos.
pub fn outline(p: Vec2, loops: &[Vec<Vec2>]) -> f32 {
    let (mut d, mut winding) = (f32::MAX, 0);
    for l in loops {
        for i in 0..l.len() {
            let (a, b) = (l[i], l[(i + 1) % l.len()]);
            d = d.min(segment(p, a, b));
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                winding += if a.y < b.y { 1 } else { -1 };
            }
        }
    }
    if winding != 0 { -d } else { d }
}

fn bounds(pts: &[Vec2], margin: f32) -> (Vec2, Vec2) {
    let lo = pts.iter().copied().fold(Vec2::splat(9.0), Vec2::min);
    let hi = pts.iter().copied().fold(Vec2::splat(-9.0), Vec2::max);
    ((lo + hi) / 2.0, (hi - lo) / 2.0 + Vec2::splat(margin))
}

pub fn ellipse(p: Vec2, r: Vec2) -> f32 {
    // Aproximación de primer orden: exacta en el borde, que es donde importa.
    let k0 = (p / r).length();
    let k1 = (p / (r * r)).length();
    if k1 < 1e-6 { -r.min_element() } else { k0 * (k0 - 1.0) / k1 }
}

fn segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let (pa, ba) = (p - a, b - a);
    let t = (pa.dot(ba) / ba.length_squared().max(1e-9)).clamp(0.0, 1.0);
    (pa - ba * t).length()
}

fn polyline(p: Vec2, pts: &[Vec2]) -> f32 {
    pts.windows(2).map(|s| segment(p, s[0], s[1])).fold(f32::MAX, f32::min)
}

fn polygon(p: Vec2, pts: &[Vec2]) -> f32 {
    let mut d = f32::MAX;
    let mut inside = false;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        d = d.min(segment(p, a, b));
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    if inside { -d } else { d }
}

pub fn rounded_rect(p: Vec2, half: Vec2, r: f32) -> f32 {
    let q = p.abs() - half + Vec2::splat(r);
    q.max(Vec2::ZERO).length() + q.max_element().min(0.0) - r
}

/// Arco de elipse muestreado; ángulos en vueltas.
pub fn arc(c: Vec2, r: Vec2, from: f32, to: f32) -> Vec<Vec2> {
    (0..=16).map(|i| c + Vec2::from_angle((from + (to - from) * i as f32 / 16.0) * TAU) * r).collect()
}

/// Trazos de una cifra dentro de una caja de altura 1.
fn strokes(ch: char) -> Vec<Vec<Vec2>> {
    let v = |x: f32, y: f32| Vec2::new(x, y);
    let chain = |mut a: Vec<Vec2>, b: &[Vec2]| {
        a.extend(b);
        a
    };
    match ch {
        '0' => vec![arc(v(0.0, 0.0), v(0.25, 0.42), 0.0, 1.0)],
        '1' => vec![vec![v(-0.16, 0.24), v(0.04, 0.42), v(0.04, -0.42)]],
        '2' => vec![chain(arc(v(0.0, 0.18), v(0.24, 0.24), 0.45, -0.1), &[v(-0.25, -0.42), v(0.26, -0.42)])],
        '3' => vec![arc(v(-0.02, 0.2), v(0.23, 0.22), 0.42, -0.25), arc(v(-0.02, -0.2), v(0.26, 0.22), 0.25, -0.42)],
        '4' => vec![vec![v(0.12, -0.42), v(0.12, 0.42), v(-0.28, -0.16), v(0.28, -0.16)]],
        '5' => vec![chain(vec![v(0.22, 0.42), v(-0.18, 0.42), v(-0.22, 0.06)], &arc(v(-0.02, -0.14), v(0.26, 0.27), 0.32, -0.4))],
        '6' => vec![arc(v(0.0, -0.17), v(0.25, 0.25), 0.0, 1.0), vec![v(-0.24, -0.12), v(-0.12, 0.2), v(0.12, 0.42)]],
        '7' => vec![vec![v(-0.24, 0.42), v(0.25, 0.42), v(-0.06, -0.42)]],
        '8' => vec![arc(v(0.0, 0.21), v(0.2, 0.2), 0.0, 1.0), arc(v(0.0, -0.2), v(0.25, 0.22), 0.0, 1.0)],
        '9' => vec![arc(v(0.0, 0.17), v(0.25, 0.25), 0.0, 1.0), vec![v(0.24, 0.12), v(0.12, -0.2), v(-0.12, -0.42)]],
        '+' => vec![vec![v(-0.26, 0.0), v(0.26, 0.0)], vec![v(0.0, -0.26), v(0.0, 0.26)]],
        '-' => vec![vec![v(-0.24, 0.0), v(0.24, 0.0)]],
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::hex;

    #[test]
    fn atlas_has_every_layer_with_mips() {
        let img = atlas();
        let texels: usize = (0..=SIDE.ilog2()).map(|k| (SIDE >> k).pow(2)).sum();
        assert_eq!(img.data.unwrap().len(), texels * 4 * Tex::LAYERS.len());
        assert_eq!(img.texture_descriptor.mip_level_count, 10);
    }

    /// Las superficies del día a día son mates: nada de brillo de plástico.
    #[test]
    fn everyday_surfaces_are_matte() {
        for t in Tex::LAYERS.into_iter().filter(|t| *t != Tex::Water) {
            let f = t.finish();
            assert!(f.roughness >= 0.72 && f.reflectance <= 0.2, "{t:?} brilla demasiado");
        }
        assert!(Tex::Skin.finish().roughness >= 0.86 && Tex::Cloth.finish().roughness >= 0.94);
    }

    /// Al repetirse no se debe notar la junta.
    #[test]
    fn layers_tile_seamlessly() {
        for t in [Tex::Grass, Tex::Rock, Tex::Sand, Tex::Bark, Tex::Leaf, Tex::Basalt, Tex::Lava, Tex::Water, Tex::Snow, Tex::Ice, Tex::Metal, Tex::Cobble, Tex::Velvet] {
            let mut jump = 0.0;
            for i in 0..64 {
                let k = i as f32 / 64.0;
                let e = 0.5 / SIDE as f32;
                jump += texel(t, Vec2::new(e, k)).0.distance(texel(t, Vec2::new(1.0 - e, k)).0);
                jump += texel(t, Vec2::new(k, e)).0.distance(texel(t, Vec2::new(k, 1.0 - e)).0);
            }
            assert!(jump / 128.0 < 0.12, "{t:?}: {}", jump / 128.0);
        }
    }

    #[test]
    fn painter_draws_inside_and_not_outside() {
        let mut p = Painter::new(64, Color::BLACK);
        p.circle(Vec2::ZERO, 0.5, Color::WHITE).number("+4", Vec2::new(0.0, 0.8), 0.2, 0.03, hex(0xff0000));
        assert!(p.pixels()[32 * 64 + 32].x > 0.999);
        assert_eq!(p.pixels()[63 * 64].x, 0.0);
        assert!(p.pixels().iter().any(|c| c.x > 0.9 && c.y < 0.1));
        assert!("0123456789+-".chars().all(|c| !strokes(c).is_empty()));
    }
}
