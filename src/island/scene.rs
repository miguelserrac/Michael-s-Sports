//! Mallas del suelo y del agua: terreno por parcelas con tres niveles de detalle, mar, río,
//! cascada y asfalto.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use super::relief::{self, BAY, FALL_TOP, HALF, N, POOL, STEP, VOLCANO, land, smooth};
use super::{Curve, height, river, road};
use crate::geo::*;
use crate::kit::Kit;
use crate::textures::Tex;

/// Tramos de rejilla por lado de parcela, y metros que ocupa.
const CELLS: usize = 50;
const PLOT: f32 = CELLS as f32 * STEP;
/// Salto entre puntos de cada nivel y distancia hasta la que se usa.
const LEVELS: [(usize, f32); 3] = [(1, 210.0), (2, 480.0), (5, 1e6)];

pub(super) fn spawn(kit: &mut Kit, kids: &mut Vec<Entity>) {
    terrain(kit, kids);
    sea(kit, kids);
    stream(kit, kids);
    asphalt(kit, kids);
}

fn mesh(pos: Vec<Vec3>, nor: Vec<Vec3>, idx: Vec<u32>) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_indices(Indices::U32(idx))
}

fn terrain(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let plots = (N - 1) / CELLS;
    let l = land();
    let mut jobs = vec![];
    for z in 0..plots {
        for x in 0..plots {
            let dry = (0..=CELLS).any(|j| (0..=CELLS).any(|i| l.height[(z * CELLS + j) * N + x * CELLS + i] > -0.5));
            if dry {
                (0..LEVELS.len()).for_each(|k| jobs.push((x, z, k)));
            }
        }
    }
    let made = std::thread::scope(|s| {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let work: Vec<_> = jobs.chunks(jobs.len().div_ceil(threads)).map(|part| s.spawn(move || part.iter().map(|j| plot(j.0, j.1, LEVELS[j.2].0)).collect::<Vec<_>>())).collect();
        work.into_iter().flat_map(|w| w.join().expect("el terreno no falla")).collect::<Vec<_>>()
    });
    let mat = kit.mats.terrain.clone();
    for ((x, z, k), m) in jobs.into_iter().zip(made) {
        let at = Vec3::new((x as f32 + 0.5) * PLOT - HALF, 0.0, (z as f32 + 0.5) * PLOT - HALF);
        let near = if k == 0 { 0.0 } else { LEVELS[k - 1].1 };
        let m = kit.meshes.add(m);
        kids.push(kit.commands.spawn((Mesh3d(m), MeshMaterial3d(mat.clone()), Transform::from_translation(at), VisibilityRange::abrupt(near, LEVELS[k].1))).id());
    }
}

/// Una parcela con un punto de cada `skip`, y un faldón alrededor que tapa las rendijas con las
/// vecinas de otro nivel.
fn plot(x: usize, z: usize, skip: usize) -> Mesh {
    let l = land();
    let n = CELLS / skip;
    let (mut pos, mut nor, mut idx) = (vec![], vec![], vec![]);
    for j in 0..=n {
        for i in 0..=n {
            let (u, v) = (x * CELLS + i * skip, z * CELLS + j * skip);
            let p = Vec2::new(u as f32, v as f32) * STEP - HALF;
            // Con puntos más separados, el suelo asomaría por encima del asfalto.
            let sink = if skip > 1 && relief::soil(p.x, p.y).trod > 0.2 { 0.28 * skip as f32 } else { 0.0 };
            pos.push(Vec3::new((i * skip) as f32 * STEP - PLOT / 2.0, l.height[v * N + u] - sink, (j * skip) as f32 * STEP - PLOT / 2.0));
            nor.push(relief::normal(p.x, p.y));
        }
    }
    let at = |i: usize, j: usize| (j * (n + 1) + i) as u32;
    for j in 0..n {
        for i in 0..n {
            let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            if [a, b, c, d].iter().any(|k| pos[*k as usize].y > -1.2) {
                idx.extend([a, c, b, a, d, c]);
            }
        }
    }
    let drop = Vec3::Y * 2.0 * skip as f32;
    let mut skirt = |edge: Vec<u32>| {
        for w in edge.windows(2) {
            let k = pos.len() as u32;
            for e in w {
                pos.push(pos[*e as usize] - drop);
                nor.push(nor[*e as usize]);
            }
            idx.extend([w[0], w[1], k + 1, w[0], k + 1, k]);
        }
    };
    skirt((0..=n).map(|i| at(i, 0)).collect());
    skirt((0..=n).rev().map(|i| at(i, n)).collect());
    skirt((0..=n).rev().map(|j| at(0, j)).collect());
    skirt((0..=n).map(|j| at(n, j)).collect());
    mesh(pos, nor, idx)
}

/// El mar: tupido en la bahía, donde hay olas de verdad, y a grandes losas fuera.
fn sea(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let mat = kit.mats.sea.clone();
    let mut tile = |kit: &mut Kit, lo: Vec2, cell: f32, n: usize, keep: &dyn Fn(Vec2) -> bool| {
        let mut ids = vec![u32::MAX; (n + 1) * (n + 1)];
        let (mut pos, mut idx) = (vec![], vec![]);
        for j in 0..n {
            for i in 0..n {
                if !keep(lo + Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * cell) { continue }
                let quad = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| {
                    let k = (j + b) * (n + 1) + i + a;
                    if ids[k] == u32::MAX {
                        ids[k] = pos.len() as u32;
                        pos.push(Vec3::new(lo.x + (i + a) as f32 * cell, 0.0, lo.y + (j + b) as f32 * cell));
                    }
                    ids[k]
                });
                let [a, b, c, d] = quad;
                idx.extend([a, c, b, a, d, c]);
            }
        }
        if idx.is_empty() { return }
        let nor = vec![Vec3::Y; pos.len()];
        let m = kit.meshes.add(mesh(pos, nor, idx));
        kids.push(kit.commands.spawn((Mesh3d(m), MeshMaterial3d(mat.clone()), Transform::IDENTITY, NotShadowCaster)).id());
    };
    // La bahía entera cabe en cuatro cuadros de 280 m.
    const SIDE: f32 = 280.0;
    let corner = BAY - SIDE;
    let wet = |p: Vec2, r: f32| [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().any(|d| { let q = p + *d * r; height(q.x, q.y) < 0.4 });
    for k in 0..4 {
        tile(kit, corner + Vec2::new((k % 2) as f32, (k / 2) as f32) * SIDE, 2.0, 140, &|p| wet(p, 2.0));
    }
    let outside = |p: Vec2| { let d = (p - BAY).abs(); d.x > SIDE || d.y > SIDE };
    tile(kit, BAY - 1120.0, 20.0, 112, &|p| outside(p) && ((p.abs().max_element() > 780.0) || (-1..=1).any(|i| (-1..=1).any(|j| height(p.x + i as f32 * 9.0, p.y + j as f32 * 9.0) < 0.3))));
    tile(kit, BAY - 8960.0, 280.0, 64, &|p| { let d = (p - BAY).abs(); d.x > 1120.0 || d.y > 1120.0 });
}

/// Cinta a lo largo de una curva: `f` da, para cada metro y cada parte del ancho (de −1 a 1),
/// posición, `uv` y color.
fn ribbon(kit: &mut Kit, rows: usize, across: usize, f: impl Fn(usize, f32) -> (Vec3, Vec2, Vec4)) -> Entity {
    let mut pos = vec![];
    let (mut uv, mut col, mut idx) = (vec![], vec![], vec![]);
    for j in 0..=rows {
        for i in 0..=across {
            let (p, t, c) = f(j, i as f32 / across as f32 * 2.0 - 1.0);
            pos.push(p);
            uv.push(t.to_array());
            col.push(c.to_array());
        }
    }
    let w = across as u32 + 1;
    let mut nor = vec![Vec3::ZERO; pos.len()];
    for j in 0..rows as u32 {
        for i in 0..across as u32 {
            let k = j * w + i;
            for t in [[k, k + 1, k + w + 1], [k, k + w + 1, k + w]] {
                let [a, b, c] = t.map(|k| pos[k as usize]);
                t.iter().for_each(|v| nor[*v as usize] += (b - a).cross(c - a));
                idx.extend(t);
            }
        }
    }
    let nor: Vec<Vec3> = nor.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect();
    let m = kit.meshes.add(mesh(pos, nor, idx).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col));
    let mat = kit.mats.river.clone();
    kit.commands.spawn((Mesh3d(m), MeshMaterial3d(mat), Transform::IDENTITY, NotShadowCaster)).id()
}

/// Río, poza y cascada.
fn stream(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let r = river();
    let last = r.points.iter().position(|p| p.z > -47.0 && p.y < 0.1).unwrap_or(r.points.len() - 1);
    let first = 5;
    // Por tramos, para no dibujar el que no se ve.
    let mut k = first;
    while k < last {
        let end = (k + 60).min(last);
        kids.push(ribbon(kit, end - k, 10, |j, side| {
            let i = k + j;
            let spot = r.at(i as f32 * r.length() / (r.points.len() - 1) as f32);
            let wide = (spot.half + 3.4) * side;
            let sea = smooth(0.45, 0.05, spot.pos.y).max(smooth(26.0, 9.0, i as f32 * 2.0));
            // Blanca solo donde de verdad hay rápidos: el resto es agua verde que corre.
            let steep = 0.17 * smooth(0.014, 0.034, -spot.dir.y);
            (spot.beside(wide) + Vec3::Y * 0.012, Vec2::new(wide, i as f32 * 2.0), Vec4::new(steep * (1.0 - sea), (wide.abs() / spot.half).min(1.0) * 0.74 * (1.0 - sea), sea, 1.0))
        }));
        k = end;
    }
    let ahead = (VOLCANO - POOL.xz()).normalize();
    let right = Vec2::new(-ahead.y, ahead.x);
    let on = |a: f32, l: f32, y: f32| { let p = POOL.xz() + ahead * a + right * l; Vec3::new(p.x, y, p.y) };
    kids.push(ribbon(kit, 14, 28, |j, side| {
        // Discos de la poza: el borde queda bajo la orilla.
        let (d, a) = (21.0 * (1.0 - j as f32 / 14.0), -side * std::f32::consts::PI);
        let p = Vec2::from_angle(a) * d;
        let foot = smooth(11.0, 3.0, (p - ahead * 13.0).length());
        (Vec3::new(POOL.x + p.x, POOL.y, POOL.z + p.y), Vec2::new(p.x, p.y), Vec4::new(0.0, foot, 1.0, 1.0))
    }));
    // La cascada: arroyo hasta el borde y caída en parábola.
    let lip = FALL_TOP - 1.0;
    let path: Vec<(f32, f32, f32)> = (0..=60).map(|k| {
        if k <= 24 {
            let a = 60.0 - k as f32 / 24.0 * 37.0;
            let p = POOL.xz() + ahead * a;
            (a, height(p.x, p.y).max(lip - 0.2) + 0.7, 0.0)
        } else {
            let t = (k - 24) as f32 / 36.0;
            (23.0 - 10.5 * t.powf(0.62), lip + 0.25 - (lip + 0.6 - POOL.y) * t.powf(1.35), smooth(0.0, 0.10, t))
        }
    }).collect();
    let mut gone = vec![0.0f32];
    path.windows(2).for_each(|w| gone.push(gone[gone.len() - 1] + (w[0].0 - w[1].0).hypot(w[0].1 - w[1].1)));
    kids.push(ribbon(kit, 60, 16, |j, side| {
        let (a, y, drop) = path[j];
        let fall = (j as f32 - 24.0).max(0.0) / 36.0;
        // Bajando se abre y se deshilacha.
        let half = 3.0 * smooth(0.0, 8.0, j as f32) + 1.2 + 3.6 * fall;
        let bulge = drop * (0.9 * (side * 7.0 + 1.0).sin() + 0.5 * (side * 17.0).sin()) * (0.3 + 0.7 * fall);
        (on(a - bulge + drop * 1.2 * side * side, side * half, y), Vec2::new(side * half, gone[j]), Vec4::new(drop, side.abs().powi(4) * (1.0 - drop), 0.0, 1.0))
    }));
}

/// Donde rompe la cascada.
pub(super) fn fall_foot() -> Vec3 {
    let p = POOL.xz() + (VOLCANO - POOL.xz()).normalize() * 12.0;
    Vec3::new(p.x, POOL.y, p.y)
}

/// Asfalto de la carretera, con sus líneas. El tablero del puente lo pone `town`.
fn asphalt(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let r: &Curve = road();
    let n = r.points.len();
    let step = r.length() / n as f32;
    const PART: usize = 40;
    for k in 0..n.div_ceil(PART) {
        let (from, to) = (k * PART, ((k + 1) * PART).min(n));
        let mut g = Geo::new();
        let strip = |g: &mut Geo, a: f32, b: f32, lift: f32, s0: f32, s1: f32, c: Color| {
            let rows = (((s1 - s0) / step).round() as usize).max(1);
            g.surface(rows, 1, false, |u, v| {
                let s = r.at(s0 + (s1 - s0) * u);
                s.beside((b + (a - b) * v) * if a.abs().max(b.abs()) > 1.5 { s.half } else { 1.0 }) + Vec3::Y * lift
            }, move |_, _| c);
        };
        let (s0, s1) = (from as f32 * step, to as f32 * step);
        // La calzada, y un bordillo de tierra que se hunde en el arcén. Las anchuras de más de
        // 1,5 van en metros a una calzada de media anchura 1.
        g.tex(Tex::Asphalt);
        g.surface(to - from, 4, false, |u, v| {
            let s = r.at(s0 + (s1 - s0) * u);
            let x = 1.0 - v * 2.0;
            s.beside(x * s.half) + Vec3::Y * 0.05 * (1.0 - x * x)
        }, |_, _| hex(0xf2efe9));
        g.tex(Tex::Concrete);
        for side in [-1.0f32, 1.0] {
            g.surface(to - from, 2, false, |u, v| {
                let s = r.at(s0 + (s1 - s0) * u);
                // De dentro afuera: canto, y caída hasta enterrarse.
                let v = if side > 0.0 { 1.0 - v } else { v };
                let (x, y) = [(0.0, 0.0), (0.35, 0.02), (0.75, -0.9)][(v * 2.0).round() as usize];
                s.beside(side * (s.half + x)) + Vec3::Y * y
            }, |_, _| hex(0xe9dcc4));
        }
        g.tex(Tex::Plain);
        for side in [-1.0f32, 1.0] {
            let white = hex(0xf6f3ea);
            g.surface(to - from, 1, false, |u, v| {
                let s = r.at(s0 + (s1 - s0) * u);
                s.beside(side * (s.half - 0.34) + 0.07 - 0.14 * v) + Vec3::Y * 0.028
            }, move |_, _| white);
        }
        let mut s = (s0 / 9.0).ceil() * 9.0;
        while s + 3.2 < s1 {
            strip(&mut g, -0.07, 0.07, 0.066, s, s + 3.2, hex(0xffd23f));
            s += 9.0;
        }
        let e = kit.toy(g, Transform::IDENTITY);
        kit.commands.entity(e).insert(NotShadowCaster);
        kids.push(e);
    }
}
