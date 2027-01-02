//! Generador de geometría procedural.
//!
//! `Geo` acumula primitivas suaves (esferas, cápsulas, cajas redondeadas, tornos,
//! tubos…) con color por vértice en una sola malla. Así cada objeto del juego es una
//! única entidad y casi todo comparte el mismo material.
//!
//! `tex` elige de qué está hecho lo siguiente que se añada (madera, tela, roca…).

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::textures::Tex;

/// Color a partir de un literal hexadecimal `0xRRGGBB`.
pub const fn hex(rgb: u32) -> Color {
    Color::srgb(
        ((rgb >> 16) & 0xff) as f32 / 255.0,
        ((rgb >> 8) & 0xff) as f32 / 255.0,
        (rgb & 0xff) as f32 / 255.0,
    )
}

/// Mezcla dos colores en espacio sRGB (lo que uno espera al hablar de "un poco más claro").
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let (a, b) = (a.to_srgba(), b.to_srgba());
    Color::srgba(
        a.red + (b.red - a.red) * t,
        a.green + (b.green - a.green) * t,
        a.blue + (b.blue - a.blue) * t,
        a.alpha + (b.alpha - a.alpha) * t,
    )
}

pub fn lighten(c: Color, t: f32) -> Color {
    mix(c, Color::WHITE, t)
}

pub fn darken(c: Color, t: f32) -> Color {
    mix(c, Color::BLACK, t)
}

#[derive(Clone, Default, Debug)]
pub struct Geo {
    pos: Vec<Vec3>,
    nor: Vec<Vec3>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
    /// Posición con la que se busca la textura: no gira al combinar piezas, así la veta
    /// acompaña a cada tabla.
    grain: Vec<Vec3>,
    layer: Vec<f32>,
    tex: Tex,
}

fn rgba(c: Color) -> [f32; 4] {
    c.to_linear().to_f32_array()
}

impl Geo {
    pub fn new() -> Self {
        Self::default()
    }

    /// Textura de las piezas que se añadan a partir de ahora.
    pub fn tex(&mut self, t: Tex) -> &mut Self {
        self.settle();
        self.tex = t;
        self
    }

    /// Asigna textura a los vértices que aún no la tienen.
    fn settle(&mut self) {
        let scale = self.tex.finish().scale;
        let from = self.grain.len();
        self.grain.extend(self.pos[from..].iter().map(|p| *p * scale));
        self.layer.resize(self.pos.len(), self.tex.layer());
    }

    /// Repite `k` veces más menudas las texturas de lo que hay hasta ahora: para piezas que
    /// luego se agrandan.
    pub fn finer(&mut self, k: f32) -> &mut Self {
        self.settle();
        self.grain.iter_mut().for_each(|g| *g *= k);
        self
    }

    /// Coordenadas propias (0 a 1, con V hacia abajo) para un material con su textura.
    pub fn map_uv(&mut self, f: impl Fn(Vec3) -> Vec2) -> &mut Self {
        self.grain = self.pos.iter().map(|p| f(*p).extend(0.0)).collect();
        self.layer = vec![Tex::Own.layer(); self.pos.len()];
        self
    }

    /// Dónde está cada vértice, para quien tenga que coserle algo más (los huesos).
    pub fn points(&self) -> &[Vec3] {
        &self.pos
    }

    /// Mueve los vértices ya puestos; las normales se quedan como estaban.
    pub fn nudge(&mut self, f: impl Fn(Vec3) -> Vec3) -> &mut Self {
        self.pos.iter_mut().for_each(|p| *p = f(*p));
        self
    }

    /// Cambia las normales: varias piezas de una misma forma se funden sin que se note la junta.
    pub fn relight(&mut self, f: impl Fn(Vec3, Vec3) -> Vec3) -> &mut Self {
        for (p, n) in self.pos.iter().zip(&mut self.nor) {
            *n = f(*p, *n);
        }
        self
    }

    /// Lo mismo visto en un espejo: la pieza de la otra mano.
    pub fn mirror(&mut self) -> &mut Self {
        self.pos.iter_mut().chain(&mut self.nor).for_each(|p| p.x = -p.x);
        self.idx.chunks_mut(3).for_each(|t| t.swap(1, 2));
        self
    }

    /// Todo son números y las normales miden 1.
    #[cfg(test)]
    pub fn sound(&self) -> bool {
        self.pos.iter().all(|p| p.is_finite()) && self.nor.iter().all(|n| (n.length() - 1.0).abs() < 0.01)
    }

    #[cfg(test)]
    pub fn color_sum(&self) -> [f32; 3] {
        self.col.iter().fold([0.0; 3], |s, c| std::array::from_fn(|k| s[k] + c[k]))
    }

    #[cfg(test)]
    pub fn normal(&self, i: usize) -> Vec3 {
        self.nor[i]
    }

    #[cfg(test)]
    pub fn vertex_count(&self) -> usize {
        self.pos.len()
    }

    /// Caja que lo contiene todo.
    #[cfg(test)]
    pub fn triangles(&self) -> usize {
        self.idx.len() / 3
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        (self.pos.iter().copied().fold(Vec3::MAX, Vec3::min), self.pos.iter().copied().fold(Vec3::MIN, Vec3::max))
    }

    /// Superficie paramétrica `f(u, v)` con `u, v` en `[0, 1]`. Las normales se suavizan
    /// acumulando caras. Con `wrap_u` el borde `u = 1` se suelda con `u = 0`.
    pub fn surface(
        &mut self,
        nu: usize,
        nv: usize,
        wrap_u: bool,
        f: impl Fn(f32, f32) -> Vec3,
        color: impl Fn(Vec3, Vec3) -> Color,
    ) -> &mut Self {
        let base = self.pos.len();
        let cols = if wrap_u { nu } else { nu + 1 };
        for j in 0..=nv {
            for i in 0..cols {
                self.pos.push(f(i as f32 / nu as f32, j as f32 / nv as f32));
            }
        }
        let mut normals = vec![Vec3::ZERO; self.pos.len() - base];
        let at = |i: usize, j: usize| j * cols + if wrap_u { i % nu } else { i };
        for j in 0..nv {
            for i in 0..nu {
                let quad = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                for tri in [[0, 1, 2], [0, 2, 3]] {
                    let [a, b, c] = tri.map(|k| quad[k]);
                    let (pa, pb, pc) =
                        (self.pos[base + a], self.pos[base + b], self.pos[base + c]);
                    let n = (pb - pa).cross(pc - pa);
                    if n.length_squared() < 1e-14 {
                        continue;
                    }
                    for k in [a, b, c] {
                        normals[k] += n;
                    }
                    self.idx
                        .extend([a, b, c].map(|k| (base + k) as u32));
                }
            }
        }
        // Los polos degenerados repiten posición: se unifica su normal.
        for row in [0, nv] {
            let first = self.pos[base + at(0, row)];
            if (0..cols).all(|i| self.pos[base + at(i, row)].distance_squared(first) < 1e-10) {
                let sum: Vec3 = (0..cols).map(|i| normals[at(i, row)]).sum();
                (0..cols).for_each(|i| normals[at(i, row)] = sum);
            }
        }
        for (k, n) in normals.into_iter().enumerate() {
            let n = n.normalize_or(Vec3::Y);
            self.nor.push(n);
            self.col.push(rgba(color(self.pos[base + k], n)));
        }
        self
    }

    pub fn ellipsoid(&mut self, c: Vec3, r: Vec3, color: Color) -> &mut Self {
        self.ellipsoid_res(c, r, color, 24, 14)
    }

    pub fn sphere(&mut self, c: Vec3, r: f32, color: Color) -> &mut Self {
        self.ellipsoid(c, Vec3::splat(r), color)
    }

    /// Esfera de pocos polígonos para objetos pequeños o muy repetidos.
    pub fn ball(&mut self, c: Vec3, r: f32, color: Color) -> &mut Self {
        self.ellipsoid_res(c, Vec3::splat(r), color, 12, 8)
    }

    pub fn ellipsoid_res(&mut self, c: Vec3, r: Vec3, color: Color, nu: usize, nv: usize) -> &mut Self {
        self.surface(nu, nv, true, |u, v| c + sphere_dir(u, v) * r, |_, _| color)
    }

    /// Cápsula (o cono redondeado) entre `a` y `b` con radios distintos en cada extremo.
    pub fn capsule(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, color: Color) -> &mut Self {
        let len = a.distance(b).max(1e-4);
        let q = Quat::from_rotation_arc(Vec3::Y, (b - a) / len);
        let around = sides(ra.max(rb), 16);
        let cap = around * 3 / 8;
        let mut profile = Vec::with_capacity(cap * 2 + 2);
        for k in 0..=cap {
            let t = -PI / 2.0 + PI / 2.0 * k as f32 / cap as f32;
            profile.push((ra * t.cos(), ra * t.sin()));
        }
        for k in 0..=cap {
            let t = PI / 2.0 * k as f32 / cap as f32;
            profile.push((rb * t.cos(), len + rb * t.sin()));
        }
        let nv = profile.len() - 1;
        self.surface(
            around,
            nv,
            true,
            |u, v| {
                let (r, y) = profile[(v * nv as f32).round() as usize];
                let t = -u * TAU;
                a + q * Vec3::new(r * t.cos(), y, r * t.sin())
            },
            |_, _| color,
        )
    }

    /// Torno: gira el perfil `(radio, y)` (de abajo arriba) alrededor del eje Y en `c`.
    /// Las aristas con ángulo marcado se mantienen nítidas.
    pub fn lathe(&mut self, c: Vec3, profile: &[(f32, f32)], segs: usize, color: Color) -> &mut Self {
        let normal = |i: usize| {
            let ((r0, y0), (r1, y1)) = (profile[i], profile[i + 1]);
            Vec2::new(y1 - y0, r0 - r1).normalize_or_zero()
        };
        let col = rgba(color);
        let n = profile.len() - 1;
        for i in 0..n {
            let own = normal(i);
            if own == Vec2::ZERO {
                continue;
            }
            let blend = |other: Option<Vec2>| match other {
                Some(o) if o.dot(own) > 0.75 => (own + o).normalize(),
                _ => own,
            };
            let lo = blend((i > 0).then(|| normal(i - 1)));
            let hi = blend((i + 1 < n).then(|| normal(i + 1)));
            let base = self.pos.len() as u32;
            for s in 0..=segs {
                let t = -(s as f32) / segs as f32 * TAU;
                let (cos, sin) = (t.cos(), t.sin());
                for ((r, y), nn) in [(profile[i], lo), (profile[i + 1], hi)] {
                    self.pos.push(c + Vec3::new(r * cos, y, r * sin));
                    self.nor.push(Vec3::new(nn.x * cos, nn.y, nn.x * sin));
                    self.col.push(col);
                }
            }
            for s in 0..segs as u32 {
                let k = base + s * 2;
                self.idx.extend([k, k + 2, k + 3, k, k + 3, k + 1]);
            }
        }
        self
    }

    /// Cilindro con cantos biselados; `y` es la base.
    pub fn cylinder(&mut self, base: Vec3, r: f32, h: f32, bevel: f32, color: Color) -> &mut Self {
        let b = bevel.min(r).min(h / 2.0);
        let mut p = vec![(0.0, 0.0)];
        let n = bevel_steps(b);
        for k in 0..=n {
            let t = PI / 2.0 * k as f32 / n as f32;
            p.push((r - b + b * t.sin(), b - b * t.cos()));
        }
        for k in 0..=n {
            let t = PI / 2.0 * k as f32 / n as f32;
            p.push((r - b + b * t.cos(), h - b + b * t.sin()));
        }
        p.push((0.0, h));
        self.lathe(base, &p, if r < 0.04 { 20 } else if r < 0.12 { 28 } else { 40 }, color)
    }

    pub fn cone(&mut self, base: Vec3, r: f32, h: f32, color: Color) -> &mut Self {
        self.lathe(base, &[(0.0, 0.0), (r * 0.94, 0.0), (r, h * 0.05), (r * 0.06, h * 0.97), (0.0, h)], 20, color)
    }

    /// Toro en el plano XZ.
    pub fn torus(&mut self, c: Vec3, r: f32, thick: f32, color: Color) -> &mut Self {
        self.torus_oriented(c, Quat::IDENTITY, r, thick, color)
    }

    pub fn torus_oriented(&mut self, c: Vec3, q: Quat, r: f32, thick: f32, color: Color) -> &mut Self {
        self.surface(
            if r < 0.05 { 24 } else if r < 0.15 { 32 } else { 48 },
            sides(thick, 12),
            true,
            |u, v| {
                let (a, b) = (-u * TAU, v * TAU);
                let rr = r - thick * b.cos();
                c + q * Vec3::new(rr * a.cos(), -thick * b.sin(), rr * a.sin())
            },
            |_, _| color,
        )
    }

    /// Tubo de sección circular que sigue una polilínea, con extremos redondeados.
    pub fn tube(&mut self, pts: &[Vec3], r: f32, color: Color) -> &mut Self {
        self.tube_tapered(pts, |_| r, color)
    }

    pub fn tube_tapered(&mut self, pts: &[Vec3], r: impl Fn(f32) -> f32, color: Color) -> &mut Self {
        if pts.len() < 2 {
            return self;
        }
        let n = pts.len() - 1;
        let mut frames = Vec::with_capacity(pts.len());
        let mut side = (pts[1] - pts[0]).normalize_or(Vec3::Y).any_orthonormal_vector();
        for i in 0..=n {
            let dir = (pts[(i + 1).min(n)] - pts[i.saturating_sub(1)]).normalize_or(Vec3::Y);
            side = (side - dir * side.dot(dir)).normalize_or(dir.any_orthonormal_vector());
            frames.push((side, dir.cross(side)));
        }
        let fat = [0.0, 0.5, 1.0].map(&r).into_iter().fold(0.0, f32::max);
        let around = sides(fat, 10);
        self.surface(
            around,
            n,
            true,
            |u, v| {
                let i = (v * n as f32).round() as usize;
                let (s, t) = frames[i];
                let a = u * TAU;
                pts[i] + (s * a.cos() + t * a.sin()) * r(v)
            },
            |_, _| color,
        );
        for (p, r) in [(pts[0], r(0.0)), (pts[n], r(1.0))] {
            self.ellipsoid_res(p, Vec3::splat(r), color, around + around / 5, around * 4 / 5);
        }
        self
    }

    /// Añade una rejilla de `nu` por `nv` con sus normales y colores ya decididos, y la textura
    /// `grain(u, v)` si va a medida. Para hojas: una sola cara, que `mats.leaf` enseña por las dos.
    fn sheet(&mut self, t: Tex, [nu, nv]: [usize; 2], f: impl Fn(f32, f32) -> Vec3, normal: impl Fn(Vec3) -> Vec3, color: impl Fn(usize, f32) -> Color, fitted: bool) -> &mut Self {
        self.settle();
        let base = self.pos.len() as u32;
        for j in 0..=nv {
            for i in 0..=nu {
                let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
                let p = f(u, v);
                self.pos.push(p);
                self.nor.push(normal(p));
                self.col.push(rgba(color(i, v)));
                self.grain.push(if fitted { Vec3::new(u, v, 0.0) } else { p * t.finish().scale });
                self.layer.push(t.layer());
            }
        }
        let cols = nu as u32 + 1;
        for j in 0..nv as u32 {
            for i in 0..nu as u32 {
                let k = base + j * cols + i;
                self.idx.extend([k, k + 1, k + cols + 1, k, k + cols + 1, k + cols]);
            }
        }
        self
    }

    /// Cuadrado con una textura recortada entera: esquinas desde abajo a la izquierda, y color de
    /// abajo y de arriba.
    pub fn cut(&mut self, t: Tex, at: [Vec3; 4], n: Vec3, c: [Color; 2]) -> &mut Self {
        self.sheet(t, [1, 1], |u, v| at[if v < 0.5 { 0 } else { 3 }].lerp(at[if v < 0.5 { 1 } else { 2 }], u), |_| n, |_, v| c[usize::from(v > 0.5)], true)
    }

    /// Tira doblada a lo largo por el nervio, con una textura recortada de punta a punta.
    pub fn ribbon(&mut self, t: Tex, steps: usize, f: impl Fn(f32, f32) -> Vec3, normal: impl Fn(Vec3) -> Vec3, color: impl Fn(f32) -> Color) -> &mut Self {
        self.sheet(t, [2, steps], f, normal, |_, v| color(v), true)
    }

    /// Hoja maciza, con la textura de siempre. El color sabe en qué columna está.
    pub fn leaf(&mut self, t: Tex, nu: usize, nv: usize, f: impl Fn(f32, f32) -> Vec3, normal: impl Fn(Vec3) -> Vec3, color: impl Fn(usize, f32) -> Color) -> &mut Self {
        self.sheet(t, [nu, nv], f, normal, color, false)
    }

    /// Brizna o tallo: cinco lados y sin tapas, para lo menudo que se repite cientos de veces.
    pub fn stem(&mut self, pts: &[Vec3], r: impl Fn(f32) -> f32, color: Color) -> &mut Self {
        let n = pts.len() - 1;
        let side = (pts[n] - pts[0]).normalize_or(Vec3::Y).any_orthonormal_pair();
        self.surface(5, n, true, |u, v| pts[(v * n as f32).round() as usize] + (side.0 * (u * TAU).cos() + side.1 * (u * TAU).sin()) * r(v), |_, _| color)
    }

    /// Caja con aristas y esquinas redondeadas.
    pub fn rounded_box(&mut self, c: Vec3, half: Vec3, radius: f32, color: Color) -> &mut Self {
        self.rounded_box_q(c, Quat::IDENTITY, half, radius, color)
    }

    pub fn rounded_box_q(&mut self, c: Vec3, q: Quat, half: Vec3, radius: f32, color: Color) -> &mut Self {
        match bevel_steps(radius.min(half.min_element())) {
            1 => self.box_res::<1>(c, q, half, radius, color),
            2 => self.box_res::<2>(c, q, half, radius, color),
            3 => self.box_res::<3>(c, q, half, radius, color),
            _ => self.box_res::<4>(c, q, half, radius, color),
        }
    }

    /// Caja de pocos polígonos con el canto matado: para decorados con muchas piezas.
    pub fn block(&mut self, c: Vec3, half: Vec3, color: Color) -> &mut Self {
        self.block_q(c, Quat::IDENTITY, half, color)
    }

    pub fn block_q(&mut self, c: Vec3, q: Quat, half: Vec3, color: Color) -> &mut Self {
        // En lo más fino el canto no se vería.
        if half.min_element() < 0.012 { return self.slat_q(c, q, half, color) }
        self.box_res::<1>(c, q, half, (half.min_element() * 0.3).min(0.05), color)
    }

    /// Sillar: pocos polígonos, girado y con el canto tan mellado como se pida.
    pub fn stone(&mut self, c: Vec3, q: Quat, half: Vec3, radius: f32, color: Color) -> &mut Self {
        self.box_res::<1>(c, q, half, radius, color)
    }

    /// Caja de canto vivo, 12 triángulos: listones, tablas y todo lo fino que se repite. `block`
    /// mata los cantos y cuesta 108.
    pub fn slat(&mut self, c: Vec3, half: Vec3, color: Color) -> &mut Self {
        self.slat_q(c, Quat::IDENTITY, half, color)
    }

    pub fn slat_q(&mut self, c: Vec3, q: Quat, half: Vec3, color: Color) -> &mut Self {
        let col = rgba(color);
        for axis in 0..3 {
            for sign in [-1.0f32, 1.0] {
                let base = self.pos.len() as u32;
                for (u, v) in [(-1.0, -1.0), (sign, -sign), (1.0, 1.0), (-sign, sign)] {
                    let mut p = Vec3::ZERO;
                    (p[axis], p[(axis + 1) % 3], p[(axis + 2) % 3]) = (sign, u, v);
                    let mut n = Vec3::ZERO;
                    n[axis] = sign;
                    self.pos.push(c + q * (p * half));
                    self.nor.push(q * n);
                    self.col.push(col);
                }
                self.idx.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
            }
        }
        self
    }

    /// Disco plano mirando hacia arriba.
    pub fn disc(&mut self, c: Vec3, r: f32, color: Color) -> &mut Self {
        self.lathe(c, &[(r, 0.0), (0.0, 0.0)], 40, color)
    }

    fn box_res<const M: usize>(&mut self, c: Vec3, q: Quat, half: Vec3, radius: f32, color: Color) -> &mut Self {
        let r = radius.min(half.min_element()).max(1e-3);
        let inner = half - Vec3::splat(r);
        let coords = |h: f32| -> Vec<f32> {
            let mut v: Vec<f32> = (0..=M)
                .map(|k| -h + r * (1.0 - (PI / 4.0 * (1.0 - k as f32 / M as f32)).tan()))
                .collect();
            v.extend(v.clone().into_iter().rev().map(|x| -x));
            v
        };
        let col = rgba(color);
        for axis in 0..3 {
            for sign in [-1.0f32, 1.0] {
                let (ua, va) = ((axis + 1) % 3, (axis + 2) % 3);
                let (us, vs) = (coords(half[ua]), coords(half[va]));
                let base = self.pos.len() as u32;
                for &v in &vs {
                    for &u in &us {
                        let mut p = Vec3::ZERO;
                        p[axis] = sign * half[axis];
                        p[ua] = u;
                        p[va] = v;
                        let core = p.clamp(-inner, inner);
                        let n = (p - core).normalize_or(Vec3::Y);
                        self.pos.push(c + q * (core + n * r));
                        self.nor.push(q * n);
                        self.col.push(col);
                    }
                }
                let w = us.len() as u32;
                for j in 0..vs.len() as u32 - 1 {
                    for i in 0..w - 1 {
                        let k = base + j * w + i;
                        let (a, b, c, d) = (k, k + 1, k + w + 1, k + w);
                        if sign > 0.0 {
                            self.idx.extend([a, b, c, a, c, d]);
                        } else {
                            self.idx.extend([a, c, b, a, d, c]);
                        }
                    }
                }
            }
        }
        self
    }

    /// Polígono convexo relleno (en abanico) con normal dada.
    pub fn fan(&mut self, center: Vec3, rim: &[Vec3], normal: impl Fn(Vec3) -> Vec3, color: Color) -> &mut Self {
        let base = self.pos.len() as u32;
        let col = rgba(color);
        for p in std::iter::once(&center).chain(rim) {
            self.pos.push(*p);
            self.nor.push(normal(*p).normalize_or(Vec3::Z));
            self.col.push(col);
        }
        let n = rim.len() as u32;
        for i in 0..n {
            self.idx.extend([base, base + 1 + i, base + 1 + (i + 1) % n]);
        }
        self
    }

    /// Prisma extruido en Z a partir de un contorno en el plano XY, en cualquiera de los dos
    /// sentidos.
    pub fn prism(&mut self, outline: &[Vec2], depth: f32, at: Transform, color: Color) -> &mut Self {
        let mut outline = outline.to_vec();
        let area: f32 = (0..outline.len()).map(|i| outline[i].perp_dot(outline[(i + 1) % outline.len()])).sum();
        if area < 0.0 {
            outline.reverse();
        }
        let mut g = Geo::new();
        g.tex = self.tex;
        let mid = outline.iter().sum::<Vec2>() / outline.len() as f32;
        for (z, flip) in [(depth / 2.0, false), (-depth / 2.0, true)] {
            let mut rim: Vec<Vec3> = outline.iter().map(|p| p.extend(z)).collect();
            if flip {
                rim.reverse();
            }
            g.fan(mid.extend(z), &rim, |_| Vec3::Z * z.signum(), color);
        }
        let n = outline.len();
        for i in 0..n {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let nn = Vec3::new(b.y - a.y, a.x - b.x, 0.0).normalize_or(Vec3::X);
            let k = g.pos.len() as u32;
            for (p, z) in [(a, -1.0), (b, -1.0), (b, 1.0), (a, 1.0)] {
                g.pos.push(p.extend(z * depth / 2.0));
                g.nor.push(nn);
                g.col.push(rgba(color));
            }
            g.idx.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
        }
        self.append(&g, at)
    }

    pub fn append(&mut self, other: &Geo, at: Transform) -> &mut Self {
        self.settle();
        let base = self.pos.len() as u32;
        let inv = at.scale.recip();
        let from = other.grain.len();
        let scale = other.tex.finish().scale;
        self.grain.extend(other.grain.iter().map(|g| *g * at.scale));
        self.grain.extend(other.pos[from..].iter().map(|p| *p * at.scale * scale));
        self.layer.extend(&other.layer);
        self.layer.resize(self.grain.len(), other.tex.layer());
        self.pos.extend(other.pos.iter().map(|p| at.transform_point(*p)));
        self.nor
            .extend(other.nor.iter().map(|n| (at.rotation * (*n * inv)).normalize_or(Vec3::Y)));
        self.col.extend(&other.col);
        self.idx.extend(other.idx.iter().map(|i| i + base));
        self
    }

    /// Lo mismo, tiñendo lo añadido.
    pub fn append_tinted(&mut self, other: &Geo, at: Transform, tint: Vec3) -> &mut Self {
        let from = self.pos.len();
        self.append(other, at);
        for c in &mut self.col[from..] {
            (0..3).for_each(|k| c[k] *= tint[k]);
        }
        self
    }

    /// Quita los triángulos con los tres vértices donde diga `f`: lo que no se va a ver nunca.
    pub fn hollow(&mut self, f: impl Fn(Vec3) -> bool) -> &mut Self {
        self.settle();
        let old = std::mem::take(self);
        let mut own = vec![u32::MAX; old.pos.len()];
        self.tex = old.tex;
        for t in old.idx.chunks(3).filter(|t| !t.iter().all(|i| f(old.pos[*i as usize]))) {
            for i in t.iter().map(|i| *i as usize) {
                if own[i] == u32::MAX {
                    own[i] = self.pos.len() as u32;
                    self.pos.push(old.pos[i]);
                    self.nor.push(old.nor[i]);
                    self.col.push(old.col[i]);
                    self.grain.push(old.grain[i]);
                    self.layer.push(old.layer[i]);
                }
                self.idx.push(own[i]);
            }
        }
        self
    }

    /// Recolorea cada vértice según su posición y normal.
    pub fn paint(&mut self, f: impl Fn(Vec3, Vec3) -> Color) -> &mut Self {
        for i in 0..self.pos.len() {
            self.col[i] = rgba(f(self.pos[i], self.nor[i]));
        }
        self
    }

    /// Pinta con colores lisos y corta los triángulos justo donde cambian, para que el borde del
    /// dibujo quede limpio aunque la malla sea basta. Para degradados, `paint`.
    pub fn crisp(&mut self, f: impl Fn(Vec3) -> Color) -> &mut Self {
        self.settle();
        self.paint(|p, _| f(p));
        let color = |p: Vec3| rgba(f(p));
        let mut idx = Vec::with_capacity(self.idx.len());
        for t in std::mem::take(&mut self.idx).chunks(3) {
            // El vértice que se queda solo, si los otros dos son del mismo color.
            let c = [0, 1, 2].map(|k| self.col[t[k] as usize]);
            let far = |a: [f32; 4], b: [f32; 4]| (0..4).any(|k| (a[k] - b[k]).abs() > 0.03);
            let Some(k) = (0..3).find(|k| far(c[*k], c[(k + 1) % 3]) && c[(k + 1) % 3] == c[(k + 2) % 3]) else {
                idx.extend_from_slice(t);
                continue;
            };
            let [a, b, d] = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
            let [p, q] = [b, d].map(|to| {
                let (from, end) = (self.pos[a as usize], self.pos[to as usize]);
                let (mut lo, mut hi) = (0.0, 1.0);
                for _ in 0..9 {
                    let mid = (lo + hi) * 0.5;
                    if color(from.lerp(end, mid)) == c[k] { lo = mid } else { hi = mid }
                }
                self.between(a, to, lo)
            });
            idx.extend([a, p, q, p + 1, b, d, p + 1, d, q + 1]);
        }
        self.idx = idx;
        self
    }

    /// Dos vértices a medio camino entre `a` y `b`: el primero con el color de `a`; el segundo,
    /// con el de `b`.
    fn between(&mut self, a: u32, b: u32, k: f32) -> u32 {
        let (i, j, n) = (a as usize, b as usize, self.pos.len() as u32);
        for from in [i, j] {
            self.pos.push(self.pos[i].lerp(self.pos[j], k));
            self.nor.push(self.nor[i].lerp(self.nor[j], k).try_normalize().unwrap_or(self.nor[i]));
            self.grain.push(self.grain[i].lerp(self.grain[j], k));
            self.layer.push(self.layer[from]);
            self.col.push(self.col[from]);
        }
        n
    }

    /// La mitad que queda del lado de `n` al partir por un plano que pasa por el origen, con la
    /// tapa del corte lisa y de color `inside`. Para piezas macizas y más o menos convexas.
    pub fn sliced(mut self, n: Vec3, inside: Color) -> Self {
        self.settle();
        let (mut idx, mut rim) = (vec![], vec![]);
        for t in std::mem::take(&mut self.idx).chunks(3) {
            let d = [0, 1, 2].map(|k| self.pos[t[k] as usize].dot(n));
            let mut poly = vec![];
            for k in 0..3 {
                let j = (k + 1) % 3;
                if d[k] >= 0.0 {
                    poly.push(t[k]);
                }
                if (d[k] >= 0.0) != (d[j] >= 0.0) {
                    let v = self.between(t[k], t[j], d[k] / (d[k] - d[j]));
                    rim.push(self.pos[v as usize]);
                    poly.push(v);
                }
            }
            (2..poly.len()).for_each(|k| idx.extend([poly[0], poly[k - 1], poly[k]]));
        }
        self.idx = idx;
        let mid = rim.iter().sum::<Vec3>() / rim.len().max(1) as f32;
        self.tex(Tex::Plain);
        for e in rim.as_chunks::<2>().0 {
            let (a, b) = if (e[0] - mid).cross(e[1] - mid).dot(n) < 0.0 { (e[0], e[1]) } else { (e[1], e[0]) };
            self.fan(mid, &[a, b], |_| -n, inside);
        }
        self
    }

    /// Pesos por vértice (sin espacio de color) que interpreta el sombreador de terreno.
    pub fn weigh(&mut self, f: impl Fn(Vec3, Vec3) -> Vec4) -> &mut Self {
        for i in 0..self.pos.len() {
            self.col[i] = f(self.pos[i], self.nor[i]).to_array();
        }
        self
    }

    pub fn build(mut self) -> Mesh {
        self.settle();
        // Un solo vértice que no sea un número hace desaparecer la malla entera.
        debug_assert!(self.pos.iter().chain(&self.nor).chain(&self.grain).all(|v| v.is_finite()), "malla con vértices sin sentido");
        let uv: Vec<[f32; 2]> = self.grain.iter().map(|g| [g.x, g.y]).collect();
        let uv_b: Vec<[f32; 2]> = self.grain.iter().zip(&self.layer).map(|(g, l)| [g.z, *l]).collect();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, uv_b)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Lados de algo redondo de radio `r`, en metros: `full` si es grueso, y menos en lo fino, que en la
/// tele no pasa de unos pocos puntos.
fn sides(r: f32, full: usize) -> usize {
    if r < 0.013 { 6 } else if r < 0.03 { 8 } else if r < 0.06 { full.min(10) } else { full }
}

/// Lo mismo con un canto matado: en cuántos tramos se redondea.
fn bevel_steps(r: f32) -> usize {
    if r < 0.007 { 1 } else if r < 0.03 { 2 } else if r < 0.10 { 3 } else { 4 }
}

/// Dirección unitaria: `v = 0` es el polo sur, `v = 1` el norte y `u = 0` mira a +X.
pub fn sphere_dir(u: f32, v: f32) -> Vec3 {
    let (a, b) = (-u * TAU, (v - 0.5) * PI);
    Vec3::new(b.cos() * a.cos(), b.sin(), b.cos() * a.sin())
}

/// Contorno de estrella de `n` puntas.
pub fn star_outline(n: usize, outer: f32, inner: f32) -> Vec<Vec2> {
    (0..n * 2)
        .map(|i| {
            let a = PI / 2.0 + PI * i as f32 / n as f32;
            Vec2::from_angle(a) * if i % 2 == 0 { outer } else { inner }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sliced_ball_is_a_closed_half() {
        let mut g = Geo::new();
        g.ellipsoid_res(Vec3::ZERO, Vec3::ONE, Color::WHITE, 24, 16);
        let half = g.sliced(Vec3::new(0.6, 0.8, 0.0), Color::BLACK);
        assert!(half.sound() && half.pos.iter().enumerate().all(|(i, p)| !half.idx.contains(&(i as u32)) || p.dot(Vec3::new(0.6, 0.8, 0.0)) > -1e-4));
        // El volumen de media bola, contando la tapa.
        let volume: f32 = half.idx.chunks(3).map(|t| { let [a, b, c] = [0, 1, 2].map(|k| half.pos[t[k] as usize]); a.dot(b.cross(c)) / 6.0 }).sum();
        assert!((1.9..2.12).contains(&volume), "{volume}");
    }

    #[test]
    fn a_slat_is_a_closed_box_facing_out() {
        let mut g = Geo::new();
        g.slat(Vec3::ZERO, Vec3::new(1.0, 2.0, 3.0), Color::WHITE);
        assert_eq!(g.triangles(), 12);
        for t in g.idx.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| g.pos[t[i] as usize]);
            let n = (b - a).cross(c - a).normalize();
            assert!(n.dot(g.nor[t[0] as usize]) > 0.99 && n.dot(a) > 0.0);
        }
    }

    /// Las caras deben mirar hacia fuera; si no, el motor las descartaría.
    fn outward(g: &Geo) -> f32 {
        let mid = g.pos.iter().sum::<Vec3>() / g.pos.len() as f32;
        let good = g
            .idx
            .chunks(3)
            .filter(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| g.pos[i as usize]);
                (b - a).cross(c - a).dot((a + b + c) / 3.0 - mid) >= -1e-9
            })
            .count();
        good as f32 / (g.idx.len() / 3) as f32
    }

    fn check(name: &str, f: impl Fn(&mut Geo)) {
        let mut g = Geo::new();
        f(&mut g);
        assert_eq!(g.pos.len(), g.nor.len());
        assert_eq!(g.pos.len(), g.col.len());
        assert!(g.nor.iter().all(|n| (n.length() - 1.0).abs() < 1e-3), "{name}: normales");
        assert!(outward(&g) > 0.99, "{name}: caras hacia dentro ({})", outward(&g));
        let mid = g.pos.iter().sum::<Vec3>() / g.pos.len() as f32;
        let ok = g.pos.iter().zip(&g.nor).filter(|(p, n)| (**p - mid).dot(**n) > -1e-3).count();
        assert!(ok as f32 / g.pos.len() as f32 > 0.97, "{name}: normales hacia dentro");
    }

    #[test]
    fn primitives_face_outwards() {
        let w = Color::WHITE;
        check("esfera", |g| { g.sphere(Vec3::ONE, 0.5, w); });
        check("cápsula", |g| { g.capsule(Vec3::ZERO, Vec3::new(0.3, 1.0, 0.2), 0.2, 0.1, w); });
        check("cilindro", |g| { g.cylinder(Vec3::ZERO, 1.0, 0.4, 0.1, w); });
        check("bloque", |g| { g.block(Vec3::ZERO, Vec3::new(1.0, 2.0, 0.5), w); });
        check("caja", |g| { g.rounded_box(Vec3::ZERO, Vec3::new(1.0, 2.0, 0.5), 0.2, w); });
        check("prisma", |g| { g.prism(&[Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y], 0.5, Transform::IDENTITY, w); });
    }

    #[test]
    fn textures_follow_each_piece() {
        let mut part = Geo::new();
        part.tex(Tex::Wood).ball(Vec3::ZERO, 1.0, Color::WHITE);
        let n = part.pos.len();
        let mut g = Geo::new();
        g.tex(Tex::Rock).append(&part, Transform::from_xyz(5.0, 0.0, 0.0)).ball(Vec3::ZERO, 1.0, Color::WHITE);
        g.settle();
        assert!(g.layer[..n].iter().all(|l| *l == Tex::Wood.layer()));
        assert!(g.layer[n..].iter().all(|l| *l == Tex::Rock.layer()));
        assert_eq!(g.grain.len(), g.pos.len());
    }

    #[test]
    fn tube_faces_away_from_its_axis() {
        let mut g = Geo::new();
        g.tube(&[Vec3::ZERO, Vec3::Y, Vec3::Y * 2.0], 0.1, Color::WHITE);
        // Las bolas de los extremos quedan medio enterradas: se mira solo la pared.
        for t in g.idx[..10 * 2 * 6].chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| g.pos[i as usize]);
            assert!((b - a).cross(c - a).dot((a + b + c) * Vec3::new(1.0, 0.0, 1.0)) > 0.0);
        }
    }

    #[test]
    fn torus_and_outlines_are_counter_clockwise() {
        let mut g = Geo::new();
        g.torus(Vec3::ZERO, 1.0, 0.2, Color::WHITE);
        // En un toro la normal apunta fuera del anillo, no del centro.
        for (p, n) in g.pos.iter().zip(&g.nor) {
            let ring = Vec3::new(p.x, 0.0, p.z).normalize();
            assert!((*p - ring).dot(*n) > 0.0);
        }
        let o = star_outline(5, 1.0, 0.5);
        assert!((0..o.len()).map(|i| o[i].perp_dot(o[(i + 1) % o.len()])).sum::<f32>() > 0.0);
    }
}
