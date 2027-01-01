//! Iconos dibujados por código: siluetas blancas con dos tonos que cada uno tiñe con su color
//! (`ImageNode::with_color`). La letra del juego no trae emojis ni flechas.
//!
//! Cada icono es una lista de trazos en un cuadrado de lado 1, con la Y hacia abajo. Se pintan una
//! sola vez, con bordes suaves, y los guarda el fotomatón (`Photos::icon`).

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::catalog::{Sport, Test};
use crate::training::Drill;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Sport(Sport),
    // Metas de las insignias.
    Star,
    Bolt,
    Flame,
    Stack,
    Crown,
    Key,
    // Entrenamiento.
    Target,
    Clock,
    Shield,
    Dumbbell,
    // Menús.
    Trophy,
    Medal,
    Gear,
    Person,
    Chart,
    Lock,
    Check,
    Cross,
    Phone,
    Waves,
    Hand,
    Wifi,
    Note,
    Brush,
    Body,
    Flag,
    Sun,
    Sunset,
    Moon,
    /// Flecha hacia arriba: el viento la gira.
    Arrow,
    /// Olas del borde de las cabeceras: se repite de lado a lado.
    Surf,
    // Reacciones de los móviles. Los ojos y la boca son huecos: detrás se pone algo oscuro.
    Laugh,
    Scare,
    Clap,
}

impl Icon {
    #[cfg(test)]
    pub const PLAIN: [Icon; 34] = [
        Icon::Star, Icon::Bolt, Icon::Flame, Icon::Stack, Icon::Crown, Icon::Key, Icon::Target, Icon::Clock, Icon::Shield, Icon::Dumbbell, Icon::Trophy,
        Icon::Medal, Icon::Gear, Icon::Person, Icon::Chart, Icon::Lock, Icon::Check, Icon::Cross, Icon::Phone, Icon::Waves, Icon::Hand, Icon::Wifi,
        Icon::Note, Icon::Brush, Icon::Body, Icon::Flag, Icon::Sun, Icon::Sunset, Icon::Moon, Icon::Arrow, Icon::Surf,
        Icon::Laugh, Icon::Scare, Icon::Clap,
    ];

    /// El que cuenta cómo se gana una insignia; `k` es su puesto entre las cinco.
    pub fn badge(test: &Test, k: usize) -> Icon {
        match test {
            Test::Mark(_) => Icon::Star,
            Test::Stat(..) => [Icon::Bolt, Icon::Flame, Icon::Target][k % 3],
            Test::Total(..) => Icon::Stack,
            Test::Champion => Icon::Crown,
            Test::Secret(..) => Icon::Key,
        }
    }

    pub fn drill(d: Drill) -> Icon {
        match d {
            Drill::TennisReturn | Drill::Dodging => Icon::Shield,
            Drill::TennisTiming => Icon::Clock,
            Drill::TennisTargets | Drill::PitchControl | Drill::TargetGolf | Drill::Mitts => Icon::Target,
            Drill::HomeRuns | Drill::PowerBowl => Icon::Bolt,
            Drill::BatContact | Drill::Putting | Drill::Approach => Icon::Flag,
            Drill::Spares => Icon::Sport(Sport::Bowling),
            Drill::CurveBowl => Icon::Waves,
            Drill::HeavyBag => Icon::Dumbbell,
        }
    }
}

/// Lado de la imagen, en píxeles: de sobra para verlos a 60 en una tele 4K.
const SIDE: usize = 160;

struct Pen {
    /// Tono y opacidad de cada punto.
    px: Vec<(f32, f32)>,
    n: usize,
    /// Tono con el que pinta; negativo, borra.
    ink: f32,
}

const FULL: f32 = 1.0;
const SOFT: f32 = 0.78;
const CUT: f32 = -1.0;

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

impl Pen {
    fn new(n: usize) -> Self {
        Self { px: vec![(1.0, 0.0); n * n], n, ink: FULL }
    }

    fn ink(&mut self, ink: f32) -> &mut Self {
        self.ink = ink;
        self
    }

    /// Pinta donde la distancia es negativa, con un píxel de transición.
    fn fill(&mut self, d: impl Fn(Vec2) -> f32) -> &mut Self {
        let n = self.n as f32;
        for (i, p) in self.px.iter_mut().enumerate() {
            let at = v(((i % self.n) as f32 + 0.5) / n, ((i / self.n) as f32 + 0.5) / n);
            let k = (0.5 - d(at) * n).clamp(0.0, 1.0);
            if k <= 0.0 {
                continue;
            }
            if self.ink < 0.0 {
                p.1 *= 1.0 - k;
            } else {
                p.0 = if p.1 <= 0.0 { self.ink } else { p.0 + (self.ink - p.0) * k };
                p.1 += (1.0 - p.1) * k;
            }
        }
        self
    }

    fn disc(&mut self, x: f32, y: f32, r: f32) -> &mut Self {
        self.fill(|p| (p - v(x, y)).length() - r)
    }

    fn ring(&mut self, x: f32, y: f32, r: f32, w: f32) -> &mut Self {
        self.fill(|p| ((p - v(x, y)).length() - r).abs() - w / 2.0)
    }

    /// Óvalo girado `a` radianes.
    fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, a: f32) -> &mut Self {
        self.fill(|p| oval(p, v(x, y), v(rx, ry), a))
    }

    fn hoop(&mut self, x: f32, y: f32, rx: f32, ry: f32, a: f32, w: f32) -> &mut Self {
        self.fill(|p| oval(p, v(x, y), v(rx, ry), a).max(-oval(p, v(x, y), v(rx - w, ry - w), a)))
    }

    fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32) -> &mut Self {
        let (a, b) = (v(a.0, a.1), v(b.0, b.1));
        self.fill(|p| segment(p, a, b) - w / 2.0)
    }

    /// Trazo que pasa por varios puntos.
    fn path(&mut self, pts: &[(f32, f32)], w: f32) -> &mut Self {
        self.fill(|p| pts.windows(2).map(|s| segment(p, v(s[0].0, s[0].1), v(s[1].0, s[1].1))).fold(9.0, f32::min) - w / 2.0)
    }

    /// Caja de centro, medio lado, esquina y giro.
    fn slab(&mut self, x: f32, y: f32, hw: f32, hh: f32, r: f32, a: f32) -> &mut Self {
        self.fill(|p| {
            let q = Vec2::from_angle(-a).rotate(p - v(x, y)).abs() - v(hw - r, hh - r);
            q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0) - r
        })
    }

    /// Arco de anillo entre dos ángulos (0 a la derecha, hacia abajo).
    fn arc(&mut self, x: f32, y: f32, r: f32, w: f32, from: f32, to: f32) -> &mut Self {
        let n = 24;
        let pts: Vec<(f32, f32)> = (0..=n).map(|k| from + (to - from) * k as f32 / n as f32).map(|a| (x + r * a.cos(), y + r * a.sin())).collect();
        self.path(&pts, w)
    }

    /// Polígono con las esquinas redondeadas `r`.
    fn poly(&mut self, pts: &[(f32, f32)], r: f32) -> &mut Self {
        self.fill(|p| polygon(p, pts) - r)
    }

    fn star(&mut self, x: f32, y: f32, outer: f32, inner: f32, r: f32) -> &mut Self {
        let pts: Vec<(f32, f32)> = (0..10).map(|k| {
            let (a, q) = (k as f32 * std::f32::consts::PI / 5.0 - std::f32::consts::FRAC_PI_2, if k % 2 == 0 { outer } else { inner });
            (x + q * a.cos(), y + q * a.sin())
        }).collect();
        self.poly(&pts, r)
    }
}

/// Distancia aproximada a un óvalo: basta cerca del borde, que es donde se mira.
fn oval(p: Vec2, c: Vec2, r: Vec2, a: f32) -> f32 {
    let q = Vec2::from_angle(-a).rotate(p - c);
    let k = (q / r).length();
    let g = (q / (r * r)).length();
    if g < 1e-5 { -r.min_element() } else { k * (k - 1.0) / g }
}

fn segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let (pa, ba) = (p - a, b - a);
    (pa - ba * (pa.dot(ba) / ba.length_squared().max(1e-9)).clamp(0.0, 1.0)).length()
}

fn polygon(p: Vec2, pts: &[(f32, f32)]) -> f32 {
    let at = |i: usize| v(pts[i].0, pts[i].1);
    let (mut d, mut inside) = (f32::MAX, false);
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (a, b) = (at(i), at(j));
        d = d.min(segment(p, a, b));
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    if inside { -d } else { d }
}

pub fn image(icon: Icon) -> Image {
    let mut p = Pen::new(SIDE);
    draw(&mut p, icon);
    p.image()
}

/// Triángulo de forma: tres notas de 0 a 1 sobre sus tres ejes, con las guías detrás.
pub fn radar(v: [f32; 3]) -> Image {
    let mut p = Pen::new(SIDE * 2);
    let spoke = |k: usize, r: f32| {
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / 3.0;
        (0.5 + 0.47 * r * a.cos(), 0.6 + 0.47 * r * a.sin())
    };
    let ring = |v: [f32; 3]| [spoke(0, v[0]), spoke(1, v[1]), spoke(2, v[2]), spoke(0, v[0])];
    p.ink(0.86).poly(&ring([1.0; 3])[..3], 0.01);
    p.ink(0.95).poly(&ring([0.985; 3])[..3], 0.005);
    for r in [0.33, 0.66] {
        p.ink(0.82).path(&ring([r; 3]), 0.008);
    }
    p.ink(0.8);
    (0..3).for_each(|k| { p.line((0.5, 0.6), spoke(k, 1.0), 0.008); });
    // Las notas, más oscuras: quien lo pinta le da el color de la casa.
    let v = v.map(|x| x.clamp(0.04, 1.0));
    p.ink(0.55).poly(&ring(v)[..3], 0.006);
    p.ink(0.3).path(&ring(v), 0.02);
    (0..3).for_each(|k| { let (x, y) = spoke(k, v[k]); p.disc(x, y, 0.022); });
    p.image()
}

/// Trazado de un minimapa: la pista clara con su borde oscuro. Los puntos van de 0 a 1.
pub fn track(pts: &[(f32, f32)]) -> Image {
    let mut p = Pen::new(SIDE * 2);
    if pts.len() > 1 {
        p.ink(0.12).path(pts, 0.085).ink(FULL).path(pts, 0.05);
    }
    p.image()
}

impl Pen {
    fn image(&self) -> Image {
        let n = self.n as u32;
        let data = self.px.iter().flat_map(|(tone, a)| {
            let t = (tone.clamp(0.0, 1.0) * 255.0) as u8;
            [t, t, t, (a * 255.0).round() as u8]
        }).collect();
        let mut image = Image::new(Extent3d { width: n, height: n, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
        image.sampler = bevy::image::ImageSampler::linear();
        image
    }
}

fn draw(p: &mut Pen, icon: Icon) {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
    match icon {
        Icon::Sport(s) => sport(p, s),
        Icon::Star => { p.star(0.5, 0.53, 0.4, 0.19, 0.045); }
        Icon::Bolt => { p.poly(&[(0.6, 0.07), (0.22, 0.56), (0.45, 0.56), (0.38, 0.93), (0.78, 0.42), (0.54, 0.42)], 0.03); }
        Icon::Flame => {
            p.oval(0.5, 0.63, 0.29, 0.3, 0.0).poly(&[(0.52, 0.06), (0.24, 0.5), (0.3, 0.72), (0.72, 0.72), (0.78, 0.5), (0.68, 0.32), (0.62, 0.42)], 0.02);
            p.ink(CUT).oval(0.5, 0.75, 0.13, 0.15, 0.0).poly(&[(0.5, 0.45), (0.385, 0.7), (0.615, 0.7)], 0.012);
        }
        Icon::Stack => {
            for (y, tone) in [(0.72, SOFT), (0.52, SOFT), (0.32, FULL)] {
                p.ink(CUT).poly(&[(0.5, y - 0.18), (0.94, y), (0.5, y + 0.18), (0.06, y)], 0.055);
                p.ink(tone).poly(&[(0.5, y - 0.18), (0.88, y), (0.5, y + 0.18), (0.12, y)], 0.025);
            }
        }
        Icon::Crown => {
            p.poly(&[(0.12, 0.3), (0.32, 0.48), (0.5, 0.18), (0.68, 0.48), (0.88, 0.3), (0.8, 0.72), (0.2, 0.72)], 0.025);
            p.disc(0.12, 0.28, 0.065).disc(0.5, 0.15, 0.07).disc(0.88, 0.28, 0.065);
            p.ink(SOFT).slab(0.5, 0.83, 0.32, 0.05, 0.03, 0.0);
        }
        Icon::Key => {
            p.ring(0.33, 0.35, 0.17, 0.12).line((0.46, 0.48), (0.82, 0.84), 0.12).line((0.66, 0.68), (0.78, 0.56), 0.1).line((0.79, 0.81), (0.9, 0.7), 0.1);
        }
        Icon::Target => {
            p.disc(0.5, 0.5, 0.42).ink(CUT).ring(0.5, 0.5, 0.31, 0.09).ring(0.5, 0.5, 0.15, 0.08);
        }
        Icon::Clock => {
            p.disc(0.5, 0.53, 0.38).ink(CUT).disc(0.5, 0.53, 0.28).ink(FULL).path(&[(0.5, 0.34), (0.5, 0.53), (0.63, 0.61)], 0.075).slab(0.5, 0.09, 0.1, 0.04, 0.03, 0.0);
        }
        Icon::Shield => {
            p.poly(&[(0.5, 0.1), (0.82, 0.2), (0.8, 0.55), (0.66, 0.78), (0.5, 0.9), (0.34, 0.78), (0.2, 0.55), (0.18, 0.2)], 0.03);
            p.ink(SOFT).poly(&[(0.5, 0.2), (0.74, 0.27), (0.72, 0.54), (0.61, 0.71), (0.5, 0.79)], 0.015);
        }
        Icon::Dumbbell => {
            p.line((0.3, 0.7), (0.7, 0.3), 0.1);
            for (x, y) in [(0.28, 0.72), (0.72, 0.28)] {
                p.slab(x, y, 0.07, 0.21, 0.05, -FRAC_PI_4);
            }
            p.ink(SOFT);
            for (x, y) in [(0.18, 0.82), (0.82, 0.18)] {
                p.slab(x, y, 0.045, 0.12, 0.04, -FRAC_PI_4);
            }
        }
        Icon::Trophy => {
            p.ink(SOFT).ring(0.26, 0.31, 0.13, 0.07).ring(0.74, 0.31, 0.13, 0.07);
            p.ink(FULL).poly(&[(0.27, 0.12), (0.73, 0.12), (0.7, 0.42), (0.58, 0.58), (0.42, 0.58), (0.3, 0.42)], 0.025).line((0.5, 0.55), (0.5, 0.78), 0.1).slab(0.5, 0.85, 0.22, 0.055, 0.03, 0.0);
            p.ink(CUT).star(0.5, 0.31, 0.115, 0.052, 0.01);
        }
        Icon::Medal => {
            p.ink(SOFT).poly(&[(0.24, 0.07), (0.42, 0.07), (0.57, 0.4), (0.42, 0.46)], 0.01).poly(&[(0.76, 0.07), (0.58, 0.07), (0.43, 0.4), (0.58, 0.46)], 0.01);
            p.ink(CUT).disc(0.5, 0.64, 0.32).ink(FULL).disc(0.5, 0.64, 0.28).ink(CUT).star(0.5, 0.65, 0.16, 0.075, 0.015);
        }
        Icon::Gear => {
            for k in 0..8 {
                let a = k as f32 * FRAC_PI_4;
                p.slab(0.5 + 0.34 * a.cos(), 0.5 + 0.34 * a.sin(), 0.09, 0.075, 0.03, a);
            }
            p.disc(0.5, 0.5, 0.31).ink(CUT).disc(0.5, 0.5, 0.135);
        }
        Icon::Person => { p.disc(0.5, 0.29, 0.19).fill(|q| oval(q, v(0.5, 0.9), v(0.36, 0.36), 0.0).max(q.y - 0.9)); }
        Icon::Chart => {
            p.ink(SOFT).slab(0.24, 0.72, 0.07, 0.16, 0.03, 0.0).slab(0.48, 0.65, 0.07, 0.23, 0.03, 0.0).slab(0.72, 0.56, 0.07, 0.32, 0.03, 0.0);
            p.ink(FULL).path(&[(0.14, 0.45), (0.38, 0.28), (0.55, 0.34), (0.83, 0.12)], 0.07).disc(0.83, 0.12, 0.065);
        }
        Icon::Lock => {
            p.ink(SOFT).arc(0.5, 0.36, 0.18, 0.09, PI, TAU).line((0.32, 0.36), (0.32, 0.5), 0.09).line((0.68, 0.36), (0.68, 0.5), 0.09);
            p.ink(FULL).slab(0.5, 0.67, 0.29, 0.22, 0.07, 0.0).ink(CUT).disc(0.5, 0.63, 0.055).line((0.5, 0.63), (0.5, 0.75), 0.05);
        }
        Icon::Check => { p.path(&[(0.17, 0.53), (0.41, 0.76), (0.84, 0.27)], 0.17); }
        Icon::Cross => { p.line((0.23, 0.23), (0.77, 0.77), 0.17).line((0.77, 0.23), (0.23, 0.77), 0.17); }
        Icon::Phone => { p.slab(0.5, 0.5, 0.25, 0.43, 0.08, 0.0).ink(CUT).slab(0.5, 0.47, 0.19, 0.31, 0.03, 0.0).ink(SOFT).slab(0.5, 0.47, 0.165, 0.285, 0.02, 0.0).ink(CUT).line((0.44, 0.86), (0.56, 0.86), 0.035); }
        Icon::Waves => {
            // Un móvil que se mueve: ondas a los dos lados.
            p.slab(0.5, 0.5, 0.15, 0.27, 0.05, 0.3).ink(CUT).slab(0.5, 0.49, 0.105, 0.19, 0.02, 0.3).ink(FULL);
            for (r, tone) in [(0.31, FULL), (0.44, SOFT)] {
                p.ink(tone).arc(0.5, 0.5, r, 0.065, -0.95, 0.35).arc(0.5, 0.5, r, 0.065, PI - 0.95, PI + 0.35);
            }
        }
        Icon::Hand => {
            p.ink(SOFT).ring(0.4, 0.26, 0.2, 0.055);
            p.ink(CUT).line((0.4, 0.27), (0.4, 0.62), 0.2);
            p.ink(FULL).line((0.4, 0.27), (0.4, 0.65), 0.125).slab(0.57, 0.71, 0.225, 0.18, 0.11, 0.0).line((0.23, 0.55), (0.42, 0.78), 0.13);
            for x in [0.535, 0.66, 0.75] {
                p.line((x, 0.53 + (x - 0.53) * 0.25), (x, 0.7), 0.1);
            }
        }
        Icon::Wifi => {
            p.disc(0.5, 0.78, 0.075);
            for (r, w) in [(0.24, 0.09), (0.42, 0.09), (0.6, 0.09)] {
                p.arc(0.5, 0.78, r, w, -FRAC_PI_2 - 0.78, -FRAC_PI_2 + 0.78);
            }
        }
        Icon::Note => { p.oval(0.3, 0.76, 0.14, 0.11, -0.35).oval(0.72, 0.68, 0.14, 0.11, -0.35).line((0.41, 0.74), (0.41, 0.24), 0.07).line((0.83, 0.66), (0.83, 0.16), 0.07).poly(&[(0.4, 0.2), (0.84, 0.12), (0.84, 0.25), (0.4, 0.33)], 0.02); }
        Icon::Brush => {
            p.line((0.52, 0.5), (0.84, 0.16), 0.13).ink(SOFT).slab(0.45, 0.57, 0.1, 0.08, 0.02, -0.8);
            p.ink(FULL).oval(0.3, 0.71, 0.17, 0.15, -0.7).poly(&[(0.12, 0.88), (0.2, 0.7), (0.4, 0.82)], 0.02);
        }
        Icon::Body => {
            // Quien estira los brazos: el test de forma.
            p.disc(0.5, 0.17, 0.105).path(&[(0.14, 0.2), (0.34, 0.38), (0.66, 0.38), (0.86, 0.2)], 0.105).line((0.5, 0.4), (0.5, 0.6), 0.23).path(&[(0.34, 0.92), (0.44, 0.62)], 0.115).path(&[(0.66, 0.92), (0.56, 0.62)], 0.115);
        }
        Icon::Flag => { p.line((0.28, 0.1), (0.28, 0.9), 0.075).ink(SOFT).poly(&[(0.33, 0.14), (0.82, 0.28), (0.33, 0.5)], 0.02); }
        Icon::Sun => {
            p.disc(0.5, 0.5, 0.2);
            for k in 0..8 {
                let a = k as f32 * FRAC_PI_4;
                p.line((0.5 + 0.31 * a.cos(), 0.5 + 0.31 * a.sin()), (0.5 + 0.41 * a.cos(), 0.5 + 0.41 * a.sin()), 0.08);
            }
        }
        Icon::Sunset => {
            p.fill(|q| ((q - v(0.5, 0.6)).length() - 0.21).max(q.y - 0.6));
            for k in 0..5 {
                let a = PI + (k as f32 + 0.0) * FRAC_PI_4;
                p.line((0.5 + 0.31 * a.cos(), 0.58 + 0.31 * a.sin()), (0.5 + 0.41 * a.cos(), 0.58 + 0.41 * a.sin()), 0.075);
            }
            p.line((0.12, 0.7), (0.88, 0.7), 0.065).ink(SOFT).line((0.24, 0.83), (0.76, 0.83), 0.065);
        }
        Icon::Moon => { p.disc(0.47, 0.52, 0.36).ink(CUT).disc(0.62, 0.41, 0.31).ink(SOFT).star(0.74, 0.27, 0.115, 0.045, 0.01); }
        Icon::Arrow => { p.poly(&[(0.5, 0.08), (0.84, 0.46), (0.62, 0.46), (0.62, 0.9), (0.38, 0.9), (0.38, 0.46), (0.16, 0.46)], 0.03); }
        Icon::Surf => {
            // Cresta de lado a lado que casa con su vecina.
            p.fill(|q| q.y - 0.5 - 0.05 * (q.x * TAU).sin() - 0.012 * (q.x * 2.0 * TAU).sin());
        }
        Icon::Laugh => {
            p.disc(0.5, 0.5, 0.43).ink(CUT).arc(0.33, 0.43, 0.085, 0.055, PI, TAU).arc(0.67, 0.43, 0.085, 0.055, PI, TAU);
            p.fill(|q| ((q - v(0.5, 0.56)).length() - 0.26).max(0.56 - q.y));
            p.ink(SOFT).fill(|q| oval(q, v(0.5, 0.83), v(0.15, 0.1), 0.0).max((q - v(0.5, 0.56)).length() - 0.245));
        }
        Icon::Scare => {
            p.disc(0.5, 0.48, 0.42).ink(CUT).oval(0.35, 0.37, 0.09, 0.115, 0.0).oval(0.65, 0.37, 0.09, 0.115, 0.0).oval(0.5, 0.68, 0.1, 0.15, 0.0);
            p.ink(FULL).disc(0.36, 0.34, 0.035).disc(0.66, 0.34, 0.035);
            // Las manos en la cara.
            for (x, a) in [(0.17, 0.3), (0.83, -0.3)] {
                p.ink(CUT).oval(x, 0.72, 0.125, 0.225, a).ink(SOFT).oval(x, 0.72, 0.095, 0.195, a);
            }
        }
        Icon::Clap => {
            for (x, lean, tone) in [(0.42, 0.34, SOFT), (0.58, -0.34, FULL)] {
                let way = Vec2::from_angle(lean);
                let spot = |u: f32, w: f32| v(x, 0.62) + way.rotate(v(u, w));
                p.ink(CUT).slab(x, 0.62, 0.165, 0.215, 0.1, lean);
                p.ink(tone).slab(x, 0.62, 0.135, 0.185, 0.08, lean);
                for u in [-0.1, -0.034, 0.034, 0.1] {
                    let (a, b) = (spot(u, -0.1), spot(u, -0.3 + 0.35 * u.abs()));
                    p.line(a.into(), b.into(), 0.06);
                }
                let side = x.signum() * if x < 0.5 { -1.0 } else { 1.0 };
                let (a, b) = (spot(side * 0.1, 0.06), spot(side * 0.22, -0.07));
                p.line(a.into(), b.into(), 0.07);
            }
            p.ink(FULL).line((0.5, 0.05), (0.5, 0.16), 0.055).line((0.3, 0.07), (0.36, 0.17), 0.055).line((0.7, 0.07), (0.64, 0.17), 0.055);
        }
    }
}

fn sport(p: &mut Pen, s: Sport) {
    use std::f32::consts::{FRAC_PI_4, PI, TAU};
    match s {
        Sport::Bowling => {
            p.oval(0.68, 0.64, 0.135, 0.27, 0.0).poly(&[(0.625, 0.3), (0.735, 0.3), (0.77, 0.52), (0.59, 0.52)], 0.02).oval(0.68, 0.205, 0.088, 0.115, 0.0);
            p.ink(CUT).line((0.56, 0.315), (0.8, 0.315), 0.04).line((0.56, 0.395), (0.8, 0.395), 0.04);
            p.disc(0.34, 0.66, 0.29).ink(FULL).disc(0.34, 0.66, 0.25);
            p.ink(CUT).disc(0.3, 0.52, 0.035).disc(0.4, 0.53, 0.035).disc(0.33, 0.62, 0.035);
        }
        Sport::Tennis => {
            p.hoop(0.41, 0.38, 0.26, 0.33, 0.785, 0.075).ink(SOFT);
            for k in -2..=2 {
                let d = k as f32 * 0.085;
                p.fill(|q| (segment(q, v(0.2 + d, 0.17 - d * 0.2), v(0.62 + d, 0.6 - d * 0.2)) - 0.012).max(oval(q, v(0.41, 0.38), v(0.24, 0.31), 0.785)));
                p.fill(|q| (segment(q, v(0.64 + d, 0.17 + d), v(0.2 + d, 0.6 + d)) - 0.012).max(oval(q, v(0.41, 0.38), v(0.24, 0.31), 0.785)));
            }
            p.ink(FULL).path(&[(0.63, 0.6), (0.68, 0.65)], 0.12).line((0.7, 0.67), (0.88, 0.85), 0.115).disc(0.82, 0.24, 0.115).ink(CUT).arc(0.94, 0.24, 0.13, 0.03, 2.3, 4.0);
        }
        Sport::TableTennis => {
            p.disc(0.42, 0.4, 0.31).slab(0.71, 0.7, 0.075, 0.2, 0.05, -FRAC_PI_4).ink(CUT).line((0.44, 0.73), (0.75, 0.42), 0.04);
            p.ink(SOFT).disc(0.24, 0.82, 0.1);
        }
        Sport::Archery => {
            p.arc(0.28, 0.5, 0.42, 0.085, -1.18, 1.18).ink(SOFT).path(&[(0.44, 0.11), (0.2, 0.5), (0.44, 0.89)], 0.035);
            p.ink(FULL).line((0.14, 0.5), (0.84, 0.5), 0.06).poly(&[(0.96, 0.5), (0.8, 0.4), (0.8, 0.6)], 0.012).ink(SOFT).line((0.14, 0.5), (0.07, 0.42), 0.05).line((0.14, 0.5), (0.07, 0.58), 0.05);
        }
        Sport::Fencing => {
            for (sx, tone) in [(1.0f32, SOFT), (-1.0, FULL)] {
                let x = |u: f32| 0.5 + sx * (u - 0.5);
                p.ink(CUT).line((x(0.27), 0.7), (x(0.86), 0.1), 0.13);
                p.ink(tone).line((x(0.27), 0.7), (x(0.86), 0.1), 0.07).line((x(0.17), 0.59), (x(0.38), 0.8), 0.075).line((x(0.24), 0.74), (x(0.11), 0.88), 0.09);
            }
        }
        Sport::Golf => {
            p.ink(SOFT).oval(0.5, 0.82, 0.41, 0.12, 0.0).ink(CUT).oval(0.42, 0.8, 0.12, 0.04, 0.0);
            p.ink(FULL).line((0.42, 0.1), (0.42, 0.8), 0.055).poly(&[(0.45, 0.11), (0.82, 0.25), (0.45, 0.42)], 0.015).ink(CUT).disc(0.72, 0.74, 0.115).ink(FULL).disc(0.72, 0.74, 0.085);
        }
        Sport::Disc => {
            p.oval(0.55, 0.42, 0.38, 0.2, -0.32).ink(SOFT).oval(0.55, 0.38, 0.27, 0.11, -0.32).ink(CUT).hoop(0.55, 0.39, 0.29, 0.135, -0.32, 0.025);
            p.ink(SOFT).line((0.1, 0.7), (0.34, 0.63), 0.055).line((0.2, 0.84), (0.55, 0.74), 0.055);
        }
        Sport::Basketball => {
            p.disc(0.5, 0.5, 0.41).ink(CUT).line((0.5, 0.05), (0.5, 0.95), 0.042).line((0.05, 0.5), (0.95, 0.5), 0.042).ring(0.05, 0.5, 0.28, 0.042).ring(0.95, 0.5, 0.28, 0.042);
        }
        Sport::Baseball => {
            p.poly(&[(0.88, 0.1), (0.94, 0.16), (0.9, 0.27), (0.36, 0.78), (0.28, 0.7), (0.79, 0.12)], 0.035).line((0.34, 0.72), (0.15, 0.89), 0.065).line((0.1, 0.84), (0.2, 0.94), 0.075);
            p.ink(CUT).disc(0.3, 0.29, 0.225).ink(FULL).disc(0.3, 0.29, 0.19).ink(CUT).arc(0.08, 0.29, 0.13, 0.03, -0.9, 0.9).arc(0.52, 0.29, 0.13, 0.03, PI - 0.9, PI + 0.9);
        }
        Sport::Boxing => {
            p.slab(0.5, 0.36, 0.27, 0.25, 0.19, 0.0).slab(0.55, 0.52, 0.21, 0.16, 0.08, 0.0).ink(CUT).oval(0.27, 0.47, 0.14, 0.17, -0.35).ink(FULL).oval(0.27, 0.46, 0.105, 0.135, -0.35);
            p.ink(SOFT).slab(0.55, 0.81, 0.2, 0.085, 0.04, 0.0);
        }
        Sport::Canoe => {
            p.poly(&[(0.04, 0.5), (0.25, 0.56), (0.75, 0.56), (0.96, 0.5), (0.8, 0.72), (0.2, 0.72)], 0.025).ink(CUT).oval(0.5, 0.56, 0.15, 0.035, 0.0);
            p.line((0.26, 0.86), (0.74, 0.14), 0.12).ink(SOFT).line((0.3, 0.8), (0.7, 0.2), 0.05).oval(0.75, 0.13, 0.065, 0.125, 0.588).oval(0.25, 0.87, 0.065, 0.125, 0.588);
        }
        Sport::Wakeboard => {
            p.slab(0.53, 0.4, 0.43, 0.115, 0.11, -0.42).ink(CUT).slab(0.39, 0.46, 0.03, 0.09, 0.02, -0.42).slab(0.66, 0.34, 0.03, 0.09, 0.02, -0.42);
            p.ink(SOFT).path(&wave(0.08, 0.92, 0.76, 0.05, 2.0), 0.065).ink(FULL).path(&wave(0.2, 0.8, 0.9, 0.04, 1.5), 0.055);
        }
        Sport::WaterScooter => {
            p.poly(&[(0.08, 0.5), (0.4, 0.46), (0.56, 0.38), (0.7, 0.4), (0.94, 0.58), (0.8, 0.7), (0.16, 0.7)], 0.025).line((0.57, 0.4), (0.5, 0.2), 0.065).line((0.42, 0.18), (0.6, 0.2), 0.075);
            p.ink(CUT).line((0.2, 0.585), (0.74, 0.585), 0.035).ink(SOFT).path(&wave(0.05, 0.95, 0.85, 0.045, 2.5), 0.065);
        }
        Sport::Cycling => {
            p.ring(0.23, 0.65, 0.185, 0.06).ring(0.77, 0.65, 0.185, 0.06).path(&[(0.23, 0.65), (0.39, 0.38), (0.66, 0.38), (0.47, 0.65), (0.23, 0.65)], 0.05).path(&[(0.47, 0.65), (0.36, 0.28)], 0.05).path(&[(0.77, 0.65), (0.64, 0.25), (0.75, 0.22)], 0.05).line((0.28, 0.27), (0.43, 0.27), 0.065);
            p.ink(SOFT).disc(0.47, 0.65, 0.055);
        }
        Sport::Air => {
            p.fill(|q| ((q - v(0.5, 0.46)).length() - 0.4).max(q.y - 0.46)).ink(CUT);
            for x in [0.2, 0.4, 0.6, 0.8] {
                p.disc(x, 0.49, 0.095);
            }
            p.line((0.4, 0.42), (0.45, 0.06), 0.022).line((0.6, 0.42), (0.55, 0.06), 0.022);
            p.ink(SOFT).line((0.115, 0.44), (0.47, 0.76), 0.03).line((0.885, 0.44), (0.53, 0.76), 0.03).line((0.3, 0.44), (0.48, 0.76), 0.03).line((0.7, 0.44), (0.52, 0.76), 0.03);
            p.ink(FULL).disc(0.5, 0.75, 0.065).slab(0.5, 0.87, 0.06, 0.08, 0.04, 0.0);
        }
    }
    let _ = TAU;
}

fn wave(from: f32, to: f32, y: f32, h: f32, turns: f32) -> Vec<(f32, f32)> {
    (0..=32).map(|k| k as f32 / 32.0).map(|u| (from + (to - from) * u, y + h * (u * turns * std::f32::consts::TAU).sin())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ni vacíos, ni cortados por el borde, ni manchas.
    #[test]
    fn every_icon_is_drawn_inside_its_square() {
        for icon in Icon::PLAIN.into_iter().chain(Sport::ALL.map(Icon::Sport)) {
            let mut p = Pen::new(64);
            draw(&mut p, icon);
            let ink = p.px.iter().map(|q| q.1).sum::<f32>() / 4096.0;
            assert!((0.1..0.75).contains(&ink), "{icon:?}: {ink}");
            if icon != Icon::Surf {
                let edge = (0..64).any(|k| [k, 63 * 64 + k, k * 64, k * 64 + 63].iter().any(|i| p.px[*i].1 > 0.3));
                assert!(!edge, "{icon:?} se sale");
            }
        }
    }

    #[test]
    fn the_surf_repeats_without_a_seam() {
        let mut p = Pen::new(64);
        draw(&mut p, Icon::Surf);
        assert!((0..64).all(|y| (p.px[y * 64].1 - p.px[y * 64 + 63].1).abs() < 0.8));
    }

    /// Hoja con todos, para mirarlos: `SHEET=/ruta/hoja.ppm cargo test icon_sheet -- --ignored`.
    #[test]
    #[ignore = "deja una imagen para mirarla"]
    fn icon_sheet() {
        let all: Vec<Icon> = Sport::ALL.map(Icon::Sport).into_iter().chain(Icon::PLAIN).collect();
        let (cols, n) = (10, 128);
        let rows = all.len().div_ceil(cols);
        let mut out = vec![0u8; cols * n * rows * n * 3];
        for (k, icon) in all.into_iter().enumerate() {
            let mut p = Pen::new(n);
            draw(&mut p, icon);
            for (i, (t, a)) in p.px.iter().enumerate() {
                let at = ((k / cols * n + i / n) * cols * n + k % cols * n + i % n) * 3;
                for (c, base) in [20.0, 140.0, 150.0].into_iter().enumerate() {
                    out[at + c] = (base * (1.0 - a) + 255.0 * t * a) as u8;
                }
            }
        }
        let mut ppm = format!("P6 {} {} 255\n", cols * n, rows * n).into_bytes();
        ppm.extend(out);
        std::fs::write(std::env::var("SHEET").unwrap(), ppm).unwrap();
    }
}
