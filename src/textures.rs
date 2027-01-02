//! Texturas procedurales: se pintan en memoria al arrancar, sin ningún archivo.
//!
//! `atlas` genera una textura por capas (`Tex`) que comparten todos los objetos: cada
//! vértice dice de qué está hecho. `Painter` dibuja a mano alzada, con bordes
//! suavizados, lo que necesita un dibujo concreto: casillas y caras.

use std::f32::consts::TAU;
use std::sync::{LazyLock, OnceLock};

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
    /// Luz propia del color del vértice: bombillas, neones, pantallas. Siempre encendida.
    Lamp,
    /// Tablones de arce barnizados, a lo largo de Y: la pista de bolos. Tiene un reflejo suave.
    Varnish,
    /// Resina de pista de tenis o baloncesto: lisa, con su grano. El color lo pone el vértice.
    Court,
    /// Tierra batida, ya con su color.
    Clay,
    /// Lona de ring, con la trama y alguna rozadura.
    Canvas,
    /// Césped segado a franjas anchas, ya con su color.
    Lawn,
    /// Green de golf: hierba cortísima en damero fino.
    Green,
    /// Arena rastrillada de búnker.
    Bunker,
    /// Asfalto con su gravilla. Las líneas van aparte, con `Plain`.
    Asphalt,
    /// Adoquín de paseo marítimo, en ondas de dos tonos.
    Paving,
    /// Tela de lino, para toldos, velas y cojines.
    Linen,
    /// Cuero con poro y arrugas: guantes, balones, pelotas de béisbol.
    Leather,
    /// Malla de red: solo hilos. Úsala con `Mats::net`, que recorta los huecos.
    Net,
    /// Madera de muelle, oscura y mojada.
    WetWood,
    /// Tejas curvas, ya con su color.
    Roof,
    /// Paja de sombrilla y de chiringuito.
    Thatch,
    /// Cristal de ventana: azulado de día y encendido de noche.
    Window,
    /// Farola, farolillo o faro: apagado de día y con la luz del vértice de noche.
    Dusk,
    /// Ramillete de hojas ovaladas, con los huecos recortados. Para `Geo::cut` y `mats.leaf`.
    Sprig,
    /// Lo mismo, de agujas: pinos, bambú y matorral.
    Needles,
    /// Hoja de palma o de helecho de punta a punta, para `Geo::ribbon`.
    Frond,
    /// Manojo de briznas que nacen del borde de abajo, para `Geo::cut`.
    Blades,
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
    pub const LAYERS: [Tex; 47] = [
        Tex::Plain, Tex::Grass, Tex::Rock, Tex::Sand, Tex::Wood, Tex::Bark, Tex::Leaf,
        Tex::Skin, Tex::Cloth, Tex::Hair, Tex::Basalt, Tex::Lava, Tex::Masonry, Tex::Water,
        Tex::Snow, Tex::Ice, Tex::Brick, Tex::Metal, Tex::Stripes, Tex::Tiles, Tex::Cobble, Tex::Parquet, Tex::Gingham,
        Tex::Concrete, Tex::Velvet, Tex::Lamp,
        // El sombreador conoce algunas por su número: las nuevas, siempre al final.
        Tex::Varnish, Tex::Court, Tex::Clay, Tex::Canvas, Tex::Lawn, Tex::Green, Tex::Bunker, Tex::Asphalt, Tex::Paving,
        Tex::Linen, Tex::Leather, Tex::Net, Tex::WetWood, Tex::Roof, Tex::Thatch, Tex::Window, Tex::Dusk,
        Tex::Sprig, Tex::Needles, Tex::Frond, Tex::Blades,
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
            Tex::Varnish => f(0.38, 0.34, 0.06, 0.0, 0.9),
            Tex::Court => f(0.88, 0.14, 0.25, 0.0, 0.5),
            Tex::Clay => f(0.95, 0.08, 0.5, 0.0, 0.35),
            Tex::Canvas => f(0.93, 0.10, 0.2, 0.0, 0.5),
            Tex::Lawn => f(0.94, 0.12, 0.35, 0.0, 0.125),
            Tex::Green => f(0.93, 0.12, 0.2, 0.0, 0.25),
            Tex::Bunker => f(0.94, 0.10, 0.7, 0.0, 0.5),
            Tex::Asphalt => f(0.93, 0.12, 0.5, 0.0, 0.4),
            Tex::Paving => f(0.90, 0.13, 0.7, 0.0, 0.25),
            Tex::Linen => f(0.94, 0.08, 0.25, 0.0, 1.0),
            Tex::Leather => f(0.78, 0.18, 0.5, 0.0, 2.5),
            Tex::Net => f(0.90, 0.10, 0.3, 0.0, 1.0),
            Tex::WetWood => f(0.74, 0.20, 0.8, 0.0, 0.5),
            Tex::Roof => f(0.92, 0.12, 1.2, 0.0, 0.5),
            Tex::Thatch => f(0.96, 0.08, 1.0, 0.0, 0.8),
            Tex::Window => f(0.74, 0.20, 0.0, 1.5, 0.5),
            Tex::Dusk => f(0.86, 0.12, 0.0, 1.9, 0.5),
            Tex::Sprig | Tex::Needles | Tex::Frond | Tex::Blades => f(0.90, 0.10, 0.0, 0.0, 1.0),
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
            let (mut c, mut h) = (rgb(0x438f2d).lerp(rgb(0x6cb039), step(0.25, 0.75, tone)) * 0.90, 0.25);
            // Cuatro pasadas de briznas finas, casi todas hacia el mismo lado y acabadas en punta.
            for layer in 0..4 {
                let n = 40;
                let p = uv * n as f32 + Vec2::splat(layer as f32 * 0.37);
                let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
                for j in -2..=1 {
                    for i in -1..=1 {
                        let k = |s: u32| hash((x + i).rem_euclid(n), (y + j).rem_euclid(n), s + layer * 9);
                        let root = Vec2::new((x + i) as f32 + k(200), (y + j) as f32 + k(201));
                        let lean = Vec2::from_angle((k(202) - 0.5) * 1.3 + TAU * 0.25) * (0.8 + 0.4 * k(203));
                        let t = ((p - root).dot(lean) / lean.length_squared()).clamp(0.0, 1.0);
                        let d = (p - root - lean * t).length() - 0.085 * (1.0 - 0.8 * t);
                        let on = step(0.04, -0.03, d);
                        let blade = rgb(0x4b972f).lerp(rgb(0x92cb47), 0.35 * k(204) + 0.40 * t + 0.2 * tone);
                        c = c.lerp(blade, on);
                        h += (0.35 + 0.35 * t - h) * on;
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
        Tex::Sprig => {
            static LEAVES: LazyLock<Vec<Sprout>> = LazyLock::new(|| sprouts(74, 0.42, [0.125, 0.045], 0.46, 411));
            spray(uv, &LEAVES)
        }
        Tex::Needles => {
            static LEAVES: LazyLock<Vec<Sprout>> = LazyLock::new(|| sprouts(230, 0.40, [0.13, 0.06], 0.115, 421));
            spray(uv, &LEAVES)
        }
        Tex::Frond => {
            // Hojuelas a los dos lados del nervio, apuntando hacia la punta.
            let x = (uv.x - 0.5).abs() * 2.0;
            let wide = (uv.y * 1.02 + 0.03).min(1.0).powf(0.35) * (1.04 - uv.y).max(0.0).powf(0.45) * 1.02;
            let row = uv.y * 24.0 - x * 2.6 + if uv.x < 0.5 { 0.5 } else { 0.0 };
            let (k, f) = (row.floor(), (row.fract() - 0.5).abs() * 2.0);
            let long = wide * (0.86 + 0.14 * hash(k as i32, 3, 431));
            let blade = 0.80 * (1.0 - (x / long.max(0.01)).powi(4)).max(0.0).sqrt();
            let rib = step(0.050, 0.030, x) * step(1.0, 0.97, uv.y);
            let solid = (step(blade + 0.07, blade - 0.07, f) * step(long, long - 0.03, x)).max(rib);
            let v = 0.62 + 0.30 * (1.0 - f) + 0.12 * hash(k as i32, 5, 433) - 0.14 * step(0.5, 0.0, x);
            (Vec3::new(v * 1.02, v, v * 0.82) * (1.0 + 0.25 * rib), solid)
        }
        Tex::Blades => {
            let (mut tone, mut solid) = (0.5, 0.0f32);
            for k in 0..34 {
                let r = |s: u32| hash(k, 1, s);
                let foot = 0.05 + 0.90 * ((k * 13 % 34) as f32 + 0.5) / 34.0;
                // Más bajas hacia los lados, para que no se vea el corte.
                let high = (0.50 + 0.46 * r(441)) * (0.10 + 0.90 * (foot * std::f32::consts::PI).sin().powf(0.8));
                // Cada una sale de su altura: con todas en la misma raya se vería el filo de la lámina.
                let up = (uv.y - 0.13 * r(449)) / high;
                if !(0.0..1.0).contains(&up) { continue }
                // Cada una se vence hacia un lado, sin salirse.
                let x = foot + (r(443) - 0.5) * 0.30 * up * up * (foot * std::f32::consts::PI).sin();
                let half = (0.012 + 0.007 * r(445)) * (1.0 - up.powi(3)) * (0.35 + 0.65 * step(0.0, 0.35, up));
                let edge = half - (uv.x - x).abs();
                if edge <= -0.003 { continue }
                let inside = step(-0.003, 0.003, edge);
                let c = (0.66 + 0.24 * uv.y.powf(0.7) + 0.18 * r(447)) * if uv.x < x { 0.93 } else { 1.05 };
                tone += (c - tone) * inside;
                solid = solid.max(inside);
            }
            (Vec3::new(tone, tone, tone * 0.82), solid)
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
        Tex::Lamp | Tex::Dusk => (Vec3::splat(0.97 + 0.03 * noise(uv, 8, 8, 251)), 0.5),
        Tex::Varnish => {
            // Tablillas estrechas de arce, cada una con su veta y su largo.
            let n = 12.0;
            let k = (uv.x * n).floor();
            let f = uv.x * n - k;
            let joint = uv.y * 2.0 + hash(k as i32, 1, 261);
            let tone = hash(k as i32, (joint.floor() as i32).rem_euclid(2), 262);
            let ends = step(0.0, 0.004, (joint.fract()).min(1.0 - joint.fract()));
            let gap = step(0.0, 0.035, f.min(1.0 - f)) * (0.6 + 0.4 * ends);
            let grain = noise(Vec2::new(uv.x + 0.006 * (uv.y * TAU * 2.0 + k).sin(), uv.y + tone), 160, 7, 263);
            let ray = noise(uv, 220, 24, 264);
            let v = (0.86 + 0.13 * tone + 0.12 * (grain - 0.5) + 0.05 * (ray - 0.5)) * (0.72 + 0.28 * gap);
            (Vec3::new(v, v * 0.975, v * 0.93), 0.6 * gap + 0.2 * grain)
        }
        Tex::Court => {
            let (grit, n) = (noise(uv, 230, 230, 271), fbm(uv, 5, 4, 272));
            (Vec3::splat(0.88 + 0.07 * n + 0.07 * (grit - 0.5)), 0.7 * grit + 0.3 * n)
        }
        Tex::Clay => {
            let (grit, n) = (noise(uv, 200, 200, 281), fbm(warp(0.15, 283), 5, 5, 282));
            // Rastros de la estera.
            let drag = noise(Vec2::new(uv.x, uv.y + 0.01 * (uv.x * TAU).sin()), 6, 120, 284);
            let c = rgb(0xb4552f).lerp(rgb(0xdc8a55), 0.55 * n + 0.25 * drag + 0.2 * grit);
            (c, 0.4 * grit + 0.35 * drag + 0.25 * n)
        }
        Tex::Canvas => {
            let weave = 0.5 + 0.25 * (uv.x * TAU * 90.0).sin() + 0.25 * (uv.y * TAU * 90.0).sin();
            let n = fbm(uv, 4, 4, 291);
            let scuff = step(0.62, 0.8, fbm(warp(0.3, 293), 6, 4, 292));
            // La trama, casi solo de cerca: con más relieve hacía aguas a lo lejos.
            (Vec3::splat(0.86 + 0.08 * n + 0.012 * weave - 0.09 * scuff), 0.12 * weave + 0.6 * n)
        }
        Tex::Lawn | Tex::Green => {
            let blade = noise(Vec2::new(uv.x, uv.y + 0.01 * (uv.x * TAU * 5.0).sin()), 250, 90, 301);
            let n = fbm(uv, 7, 4, 302);
            let band = |x: f32, k: f32| step(-0.12, 0.12, (x * TAU * k).sin());
            let (c, v) = if t == Tex::Lawn {
                (rgb(0x4e9a34).lerp(rgb(0x86c651), 0.72 * band(uv.x, 1.0) + 0.28 * n), 0.86 + 0.22 * blade)
            } else {
                let check = 0.5 * band(uv.x, 2.0) + 0.5 * band(uv.y, 2.0);
                (rgb(0x74bf4b).lerp(rgb(0x9bdc68), 0.55 * check + 0.45 * n), 0.93 + 0.1 * blade)
            };
            (c * v, 0.7 * blade + 0.3 * n)
        }
        Tex::Bunker => {
            let rake = 0.5 + 0.5 * ((uv.y + 0.012 * (uv.x * TAU * 2.0).sin()) * TAU * 26.0).sin();
            let grain = noise(uv, 230, 230, 311);
            (rgb(0xeadba8).lerp(rgb(0xfff6d8), 0.55 * rake + 0.45 * fbm(uv, 5, 3, 312)) * (0.94 + 0.08 * grain), 0.75 * rake + 0.25 * grain)
        }
        Tex::Asphalt => {
            let (d1, d2, id) = cells(uv, 90, 321);
            let stone = step(0.05, 0.3, d2 - d1);
            let n = fbm(warp(0.2, 323), 4, 5, 322);
            let v = 0.27 + 0.10 * id * stone + 0.10 * n;
            (Vec3::new(v, v * 1.01, v * 1.05), stone * (0.5 + 0.5 * id) * 0.8 + 0.2 * n)
        }
        Tex::Paving => {
            // Losetas pequeñas en hileras que ondulan, claras y arena.
            let n = 20.0;
            let wave = Vec2::new(uv.x, uv.y + 0.012 * (uv.x * TAU).sin());
            let row = (wave.y * n).floor();
            let x = uv.x * n + 0.5 * (row as i32 & 1) as f32;
            let f = Vec2::new(x - x.floor(), wave.y * n - row);
            let e = f.x.min(1.0 - f.x).min(f.y.min(1.0 - f.y));
            let face = step(0.02, 0.10, e);
            let tone = hash((x.floor() as i32).rem_euclid(20), (row as i32).rem_euclid(20), 331);
            let dark = step(0.35, 0.65, 0.5 + 0.5 * ((wave.y * 2.0) * TAU).sin());
            let c = rgb(0xe2d2b6).lerp(rgb(0xf0e5d0), dark) * (0.86 + 0.16 * tone + 0.08 * (fbm(uv, 20, 3, 332) - 0.5));
            (rgb(0x9c8a70).lerp(c, face), face * (0.75 + 0.25 * tone))
        }
        Tex::Linen => {
            let (a, b) = ((uv.x * TAU * 70.0).sin(), (uv.y * TAU * 70.0).sin());
            let thread = 0.5 + 0.25 * a * (0.6 + 0.4 * noise(uv, 40, 120, 341)) + 0.25 * b * (0.6 + 0.4 * noise(uv, 120, 40, 342));
            (Vec3::splat(0.87 + 0.10 * thread + 0.03 * fbm(uv, 4, 3, 343)), thread)
        }
        Tex::Leather => {
            let (d1, d2, id) = cells(warp(0.06, 351), 34, 352);
            let pore = step(0.0, 0.22, d2 - d1);
            let fold = step(0.05, 0.0, (fbm(warp(0.25, 353), 5, 3, 354) - 0.5).abs());
            let v = 0.80 + 0.12 * pore + 0.06 * id - 0.10 * fold;
            (Vec3::new(v, v * 0.985, v * 0.96), pore * (0.8 - 0.4 * fold) + 0.1 * id)
        }
        Tex::Net => {
            // Cuadros de cuerda con su nudo; la altura dice dónde hay hilo.
            let f = (uv * 8.0).fract() - Vec2::splat(0.5);
            let twist = 0.5 + 0.5 * ((uv.x + uv.y) * TAU * 60.0).sin();
            let on = f.abs().max_element() > 0.40 || f.abs().min_element() > 0.36;
            (Vec3::splat(0.84 + 0.14 * twist), if on { 1.0 } else { 0.0 })
        }
        Tex::WetWood => {
            let boards = 3.0;
            let k = (uv.x * boards).floor();
            let edge = (uv.x * boards - k - 0.5).abs() * 2.0;
            let tone = hash(k as i32, 5, 361);
            let g = noise(Vec2::new(uv.x + 0.016 * (uv.y * TAU + k * 2.3).sin(), uv.y + tone), 60, 4, 362);
            let puddle = step(0.5, 0.66, fbm(warp(0.2, 364), 4, 4, 363));
            let gap = step(1.0, 0.90, edge);
            let v = (0.60 + 0.2 * tone + 0.26 * (g - 0.5)) * (0.35 + 0.65 * gap) * (1.0 - 0.26 * puddle);
            (Vec3::new(v * 1.04, v * 0.96, v * 0.86), (0.45 + 0.4 * g) * gap * (1.0 - 0.5 * puddle))
        }
        Tex::Roof => {
            let (nx, ny) = (8.0, 6.0);
            let row = (uv.y * ny).floor();
            let (fx, fy) = ((uv.x * nx).fract(), uv.y * ny - row);
            let bump = (fx * std::f32::consts::PI).sin().sqrt();
            let tone = hash((uv.x * nx) as i32, row as i32, 371);
            let lip = step(0.0, 0.16, fy);
            let c = rgb(0xb4532f).lerp(rgb(0xe2895a), 0.6 * tone + 0.4 * fbm(uv, 14, 3, 372));
            (c * (0.55 + 0.45 * bump) * (0.62 + 0.38 * lip), bump * (0.45 + 0.55 * (1.0 - fy)) * lip)
        }
        Tex::Thatch => {
            let straw = noise(Vec2::new(uv.x + 0.02 * (uv.y * TAU * 2.0).sin(), uv.y), 120, 7, 381);
            let fine = noise(uv, 230, 14, 382);
            let layer = (uv.y * 4.0 + 0.12 * noise(uv, 30, 4, 383)).fract();
            let c = rgb(0xa9813f).lerp(rgb(0xedce84), 0.6 * straw + 0.4 * fine);
            (c * (0.62 + 0.38 * step(0.0, 0.35, layer)), 0.5 * straw + 0.2 * fine + 0.3 * layer)
        }
        Tex::Window => {
            // Reflejo en diagonal del cielo.
            let shine = step(0.42, 0.5, (uv.x + uv.y).fract()) * step(0.72, 0.64, (uv.x + uv.y).fract());
            (Vec3::splat(0.86 + 0.14 * shine), 0.5)
        }
    }
}

/// Ramillete de `n` hojas abiertas desde el centro, unas sobre otras y con los bordes vacíos.
/// `leaf(k, r)` da dónde nace la hoja, lo larga que es y lo ancha que es para su largo.
fn spray(uv: Vec2, leaves: &[Sprout]) -> (Vec3, f32) {
    let p = uv - 0.5;
    let (mut color, mut solid) = (0.5, 0.0f32);
    for l in leaves {
        let q = (p - l.foot).rotate(l.turn) / l.len;
        if !(0.0..1.0).contains(&q.x) || q.y.abs() > l.wide { continue }
        let half = l.wide * 0.5 * (q.x * std::f32::consts::PI).sin().powf(0.7) * (1.15 - 0.5 * q.x);
        let edge = half - q.y.abs();
        if edge <= -0.01 { continue }
        let inside = step(-0.01, 0.012, edge);
        // Cada hoja, con su tono, su nervio claro y una mitad más oscura.
        let tone = l.tone + 0.07 * q.y.signum() * step(0.0, 0.03, q.y.abs()) + 0.10 * step(0.022, 0.0, q.y.abs()) - 0.20 * step(0.35, 0.0, q.x);
        color += (tone - color) * inside;
        solid = solid.max(inside);
    }
    (Vec3::new(color * (0.97 + 0.08 * color), color, color * 0.80), solid)
}

/// Una hoja del ramillete: de dónde sale, el giro que la tumba, su largo, su ancho y su tono.
struct Sprout {
    foot: Vec2,
    turn: Vec2,
    len: f32,
    wide: f32,
    tone: f32,
}

/// Las de fuera, primero: las del centro les quedan encima.
fn sprouts(n: i32, from: f32, len: [f32; 2], wide: f32, seed: u32) -> Vec<Sprout> {
    (0..n).map(|k| {
        let r = k as f32 / n as f32;
        let a = k as f32 * 2.399_963 + 0.7 * hash(k, 1, 401);
        Sprout {
            foot: Vec2::from_angle(a) * from * (1.0 - r).sqrt() * (0.55 + 0.45 * hash(k, 3, 405)),
            turn: Vec2::from_angle(-a - 0.9 * (hash(k, 2, 403) - 0.5)),
            len: len[0] + len[1] * hash(k, 7, seed),
            wide,
            tone: 0.66 + 0.30 * r + 0.22 * (hash(k, 4, 407) - 0.5),
        }
    }).collect()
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

/// Lo recortado adelgaza en las versiones pequeñas, y los árboles se quedarían calvos de lejos:
/// aquí se les sube lo macizo hasta que tapen lo mismo que de cerca.
fn keep_cover(px: &mut [u8], side: usize) {
    let cover = |px: &[u8], k: f32| px.as_chunks::<4>().0.iter().filter(|p| f32::from(p[3]) * k >= 127.5).count() as f32 / (px.len() / 4) as f32;
    let (mut from, mut n) = (side * side * 4, side / 2);
    let want = cover(&px[..from], 1.0);
    while n > 1 {
        let level = &mut px[from..from + n * n * 4];
        let (mut lo, mut hi) = (0.5f32, 6.0f32);
        for _ in 0..9 {
            let mid = (lo + hi) / 2.0;
            if cover(level, mid) < want { lo = mid } else { hi = mid }
        }
        level.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = (f32::from(p[3]) * hi).min(255.0) as u8);
        from += n * n * 4;
        n /= 2;
    }
}

/// En el agua, el verde y el azul llevan lo que se inclinan los rizos en cada eje (0,5 es llano):
/// así de lejos se calman solos y el brillo no saca cuadritos.
fn lean(px: &mut [u8]) {
    let ripple = |i: usize| {
        let uv = Vec2::new((i % SIDE) as f32, (i / SIDE) as f32) / SIDE as f32;
        let bend = Vec2::new(fbm(uv, 4, 3, 131) - 0.5, fbm(uv, 4, 3, 181) - 0.5) * 0.12;
        0.2 * cells(uv + bend, 6, 132).0.powi(2) + 0.6 * fbm(uv + bend, 6, 3, 133)
    };
    let h: Vec<f32> = (0..SIDE * SIDE).map(ripple).collect();
    let at = |x: usize, y: usize| h[y % SIDE * SIDE + x % SIDE];
    for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i % SIDE + SIDE, i / SIDE + SIDE);
        for (c, d) in [(1, at(x + 1, y) - at(x - 1, y)), (2, at(x, y + 1) - at(x, y - 1))] {
            p[c] = ((0.5 + d * SIDE as f32 / 2.0 / RIPPLE).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
}

/// Inclinación a la que se queda sin sitio el color; la conoce también `surface.wgsl`.
const RIPPLE: f32 = 24.0;

/// Lecturas por muestra en lo que se ve muy tumbado, como el suelo.
fn stretch() -> u16 {
    #[cfg(test)]
    if let Some(n) = std::env::var("ESTIRADO").ok().and_then(|n| n.parse().ok()) { return n }
    8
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
        anisotropy_clamp: stretch(),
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
                        if t == Tex::Water { lean(&mut px); }
                        let mut px = with_mips(px, SIDE);
                        if matches!(t, Tex::Sprig | Tex::Needles | Tex::Frond | Tex::Blades) { keep_cover(&mut px, SIDE); }
                        px
                    })
                })
                .collect();
            jobs.into_iter().flat_map(|j| j.join().expect("las texturas no fallan")).collect()
        })
    });
    image(data.clone(), SIDE, Tex::LAYERS.len(), ImageAddressMode::Repeat)
}

/// Textura de datos con un solo color por punto (sin espacio de color): el suelo de la isla.
pub fn data_map(data: Vec<u8>, side: usize) -> Image {
    let mut img = image(with_mips(data, side), side, 1, ImageAddressMode::ClampToEdge);
    img.texture_descriptor.format = TextureFormat::Rgba8Unorm;
    img
}

/// Textura de números con decimales, para alturas y normales.
pub fn float_map(mut data: Vec<Vec4>, side: usize) -> Image {
    let (mut bytes, mut n, mut levels) = (vec![], side, 0);
    loop {
        bytes.extend(data.iter().flat_map(|v| v.to_array()).flat_map(|v| half_float(v).to_le_bytes()));
        levels += 1;
        if n == 1 { break }
        let half = n / 2;
        data = (0..half * half).map(|k| {
            let at = |dx: usize, dy: usize| data[(k / half * 2 + dy) * n + k % half * 2 + dx];
            (at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4.0
        }).collect();
        n = half;
    }
    let mut img = image(bytes, side, 1, ImageAddressMode::ClampToEdge);
    img.texture_descriptor.format = TextureFormat::Rgba16Float;
    img.texture_descriptor.mip_level_count = levels;
    img
}

/// Número de 16 bits, redondeado y sin casos raros: aquí todo está entre −1000 y 1000.
fn half_float(v: f32) -> u16 {
    let b = v.to_bits();
    let sign = (b >> 16 & 0x8000) as u16;
    let e = (b >> 23 & 0xff) as i32 - 112;
    if e <= 0 { return sign }
    sign | (((e as u32) << 10 | (b >> 13 & 0x3ff)) + (b >> 12 & 1)) as u16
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

    pub fn rect(&mut self, c: Vec2, half: Vec2, radius: f32, color: Color) -> &mut Self {
        self.fill_in(c, half + Vec2::splat(0.03), color, |p| rounded_rect(p - c, half, radius))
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

pub fn rounded_rect(p: Vec2, half: Vec2, r: f32) -> f32 {
    let q = p.abs() - half + Vec2::splat(r);
    q.max(Vec2::ZERO).length() + q.max_element().min(0.0) - r
}

/// Arco de elipse muestreado; ángulos en vueltas.
pub fn arc(c: Vec2, r: Vec2, from: f32, to: f32) -> Vec<Vec2> {
    (0..=16).map(|i| c + Vec2::from_angle((from + (to - from) * i as f32 / 16.0) * TAU) * r).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
        for t in Tex::LAYERS.into_iter().filter(|t| ![Tex::Water, Tex::Varnish].contains(t)) {
            let f = t.finish();
            assert!(f.roughness >= 0.72 && f.reflectance <= 0.2, "{t:?} brilla demasiado");
        }
        assert!(Tex::Skin.finish().roughness >= 0.86 && Tex::Cloth.finish().roughness >= 0.94);
    }

    /// Al repetirse no se debe notar la junta. Las tejas no entran: la suya cae justo entre dos
    /// filas, donde ya hay un escalón.
    #[test]
    fn layers_tile_seamlessly() {
        for t in [Tex::Grass, Tex::Rock, Tex::Sand, Tex::Bark, Tex::Leaf, Tex::Basalt, Tex::Lava, Tex::Water, Tex::Snow, Tex::Ice, Tex::Metal, Tex::Cobble, Tex::Velvet,
            Tex::Varnish, Tex::Court, Tex::Clay, Tex::Canvas, Tex::Lawn, Tex::Green, Tex::Bunker, Tex::Asphalt, Tex::Paving, Tex::Linen, Tex::Leather, Tex::WetWood, Tex::Thatch] {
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
    fn half_floats_keep_heights() {
        let back = |h: u16| {
            let (e, m) = ((h >> 10 & 31) as i32, (h & 0x3ff) as f32 / 1024.0);
            (1.0 + m) * 2f32.powi(e - 15) * if h & 0x8000 != 0 { -1.0 } else { 1.0 }
        };
        for v in [1.0f32, -13.7, 0.031, 189.9, -0.5, 64.02] {
            assert!((back(half_float(v)) - v).abs() < v.abs() * 0.001, "{v}");
        }
        assert_eq!(half_float(0.0), 0);
    }

    #[test]
    fn painter_draws_inside_and_not_outside() {
        let mut p = Painter::new(64, Color::BLACK);
        p.circle(Vec2::ZERO, 0.5, Color::WHITE);
        assert!(p.pixels()[32 * 64 + 32].x > 0.999);
        assert_eq!(p.pixels()[63 * 64].x, 0.0);
    }
}
