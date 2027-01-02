//! El relieve de Isla Brisa: una rejilla de alturas y de tipos de suelo que se calcula una sola
//! vez, por capas: costa, volcán y terrazas; después el río y la carretera excavan su sitio y,
//! al final, cada sede y cada hoyo allanan el suyo.

use std::sync::LazyLock;

use bevy::prelude::*;

use super::curve::Curve;
use super::{links, town, venue};
use crate::catalog::Sport;
use crate::textures::wobble;

/// La isla cabe en un cuadrado de este semilado.
pub const HALF: f32 = 800.0;
/// Metros entre alturas. Las mallas cercanas usan exactamente estos puntos.
pub const STEP: f32 = 2.0;
/// Alturas por lado.
pub const N: usize = (HALF * 2.0 / STEP) as usize + 1;
/// Puntos de suelo por lado: más finos que las alturas, para que greens y caminos tengan borde.
pub const SOIL: usize = 2048;

/// La cima del volcán y el radio de su falda.
pub const VOLCANO: Vec2 = Vec2::new(-60.0, -440.0);
/// La poza al pie de la cascada, y la altura de su agua.
pub const POOL: Vec3 = Vec3::new(6.0, 9.0, -268.0);
/// Donde el agua se despeña.
pub const FALL_TOP: f32 = 64.0;
/// Bahía: centro y semiejes.
pub const BAY: Vec2 = Vec2::new(0.0, 190.0);
pub const BAY_R: Vec2 = Vec2::new(235.0, 245.0);

pub struct Land {
    pub height: Vec<f32>,
    /// Ceniza y roca volcánica, de 0 a 1.
    pub ash: Vec<f32>,
    /// Arena, siega (0,5 calle, 1 green), camino (0,5 tierra, 1 adoquín) y sombra de bosque.
    pub soil: Vec<[u8; 4]>,
}

pub fn land() -> &'static Land {
    static LAND: LazyLock<Land> = LazyLock::new(build);
    &LAND
}

/// Altura del terreno, idéntica a la de la malla que se dibuja de cerca.
pub fn height(x: f32, z: f32) -> f32 {
    sample(&land().height, x, z)
}

/// Interpola la rejilla con los mismos triángulos que la malla.
fn sample(h: &[f32], x: f32, z: f32) -> f32 {
    let (u, v) = ((x + HALF) / STEP, (z + HALF) / STEP);
    let (i, j) = ((u.max(0.0) as usize).min(N - 2), (v.max(0.0) as usize).min(N - 2));
    let (s, t) = ((u - i as f32).clamp(0.0, 1.0), (v - j as f32).clamp(0.0, 1.0));
    let at = |a: usize, b: usize| h[(j + b) * N + i + a];
    let (a, c) = (at(0, 0), at(1, 1));
    if s > t { a + (at(1, 0) - a) * s + (c - at(1, 0)) * t } else { a + (at(0, 1) - a) * t + (c - at(0, 1)) * s }
}

/// Altura de la orilla de un estanque: la del terreno, que se allana a su alrededor.
pub(super) fn shore(c: Vec2, half: Vec2) -> f32 {
    (0..16).map(|k| { let p = c + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0) * (half + 0.8); height(p.x, p.y) }).sum::<f32>() / 16.0
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// Máximo y mínimo con el encuentro redondeado `k` metros.
fn soft_max(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.max(b) + h * h * k * 0.25
}

fn soft_min(a: f32, b: f32, k: f32) -> f32 {
    -soft_max(-a, -b, k)
}

/// Ruido entre −1 y 1 con motas de unos `size` metros.
pub fn noise(p: Vec2, size: f32, seed: u32) -> f32 {
    wobble(p * 8.0 / size, seed)
}

pub fn segment(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    (p.distance(a + ab * t), t)
}

/// Metros hasta la costa de fuera (mar abierto) y hasta la de la bahía; positivos en tierra.
pub fn coasts(p: Vec2) -> (f32, f32) {
    let q = p - Vec2::new(0.0, -40.0);
    let rho = ((q.x.abs() / 660.0).powf(2.4) + (q.y.abs() / 590.0).powf(2.4)).powf(1.0 / 2.4);
    let mut outer = (1.0 - rho) * 600.0 + 24.0 * noise(p, 120.0, 3) + 6.0 * noise(p, 30.0, 4);
    // La punta del faro, y calas que muerden la costa.
    outer = soft_max(outer, 44.0 + 7.0 * noise(p, 30.0, 4) - segment(p, Vec2::new(540.0, 190.0), Vec2::new(690.0, 214.0)).0, 30.0);
    for (c, r) in COVES {
        outer = soft_min(outer, p.distance(c) - r + 6.0 * noise(p, 40.0, 5), 40.0);
    }
    let b = (p - BAY) / BAY_R;
    // El paseo marítimo tiene un borde limpio; el resto de la bahía, playas irregulares.
    let wild = smooth(40.0, 110.0, p.y);
    let bay = (b.length() - 1.0) * 238.0 + wild * (11.0 * noise(p, 70.0, 6) + 3.0 * noise(p, 24.0, 7));
    let mouth = segment(p, Vec2::new(0.0, 340.0), Vec2::new(0.0, 1200.0)).0 - 138.0 - (p.y - 480.0).max(0.0) * 0.45 + smooth(490.0, 530.0, p.y) * 9.0 * noise(p, 40.0, 5);
    (outer, soft_min(bay, mouth, 30.0))
}

const COVES: [(Vec2, f32); 4] = [
    (Vec2::new(-708.0, 312.0), 120.0),
    (Vec2::new(520.0, 430.0), 95.0),
    (Vec2::new(470.0, -540.0), 130.0),
    (Vec2::new(690.0, 40.0), 60.0),
];

/// Islotes y farallones sueltos: centro, radio y altura.
pub const ISLETS: [(Vec2, f32, f32); 8] = [
    (Vec2::new(-712.0, -170.0), 17.0, 34.0),
    (Vec2::new(-738.0, -112.0), 12.0, 22.0),
    (Vec2::new(-360.0, 640.0), 34.0, 5.0),
    (Vec2::new(380.0, 640.0), 42.0, 6.0),
    (Vec2::new(430.0, 690.0), 15.0, 13.0),
    (Vec2::new(330.0, -700.0), 16.0, 30.0),
    (Vec2::new(376.0, -726.0), 10.0, 17.0),
    (Vec2::new(740.0, -230.0), 20.0, 15.0),
];

/// Terreno antes de que nadie lo toque: altura y ceniza.
fn wild(p: Vec2) -> (f32, f32) {
    let (outer, inner) = coasts(p);
    let d = soft_min(outer, inner, 24.0);
    let (big, mid) = (noise(p, 110.0, 8), noise(p, 26.0, 9));

    // Tierra adentro: llanura ondulada, terrazas al oeste, ruinas al suroeste y colinas.
    let mut land = 6.5 + 2.6 * big + 0.7 * mid;
    let north = smooth(-60.0, -220.0, p.y);
    let west = smooth(lerp(-318.0, -215.0, north), lerp(-372.0, -420.0, north), p.x + 14.0 * big) * smooth(268.0, 236.0, p.y + 10.0 * big);
    if west > 0.0 {
        let ramp = 13.0 + (-p.x - 330.0) / 290.0 * 15.0 + (240.0 - p.y) / 480.0 * 24.0 + 5.0 * big;
        // Bancales: rellanos anchos con taludes entre uno y otro.
        let (step, t) = (7.5, ramp / 7.5);
        land = lerp(land, (t.floor() + smooth(0.55, 0.95, t.fract())) * step + 0.5 * mid, west);
    }
    let hill = |c: Vec2, r: f32, h: f32| h * smooth(1.0, 0.0, p.distance(c) / r);
    land += hill(Vec2::new(-300.0, 400.0), 150.0, 10.0) + hill(Vec2::new(360.0, -400.0), 190.0, 44.0) + hill(Vec2::new(-330.0, -430.0), 190.0, 40.0);
    land += hill(Vec2::new(645.0, 210.0), 90.0, 13.0) + hill(Vec2::new(590.0, 130.0), 110.0, 8.0) + hill(Vec2::new(-190.0, -210.0), 120.0, 12.0);

    // El volcán: cono cóncavo con barrancos y cráter.
    let v = p - VOLCANO;
    let r = v.length();
    let mut ash = 0.0;
    if r < 300.0 {
        let a = v.to_angle();
        let gully = (a * 7.0 + 3.4 * big + 0.012 * r).sin() * 0.45 + (a * 13.0 + 2.6 * mid + 2.0 * big).sin() * 0.3 + 0.5 * mid;
        let k = (1.0 - r / 272.0).max(0.0);
        let cone = 262.0 * k.powf(1.75) * (1.0 + 0.075 * gully * smooth(20.0, 90.0, r) * smooth(270.0, 190.0, r)) + 3.0 * mid * smooth(0.0, 0.3, k);
        // La boca, con el borde mellado.
        let rim = 178.0 + 5.0 * (a * 3.0 + 0.8).sin() + 3.0 * (a * 7.0).sin();
        let bowl = 146.0 + 34.0 * smooth(14.0, 40.0, r);
        land += soft_min(soft_min(cone, rim, 10.0), if r < 46.0 { lerp(bowl, 400.0, smooth(38.0, 46.0, r)) } else { 400.0 }, 6.0);
        ash = smooth(52.0, 104.0, land + 9.0 * mid + 6.0 * gully);
        // La pared de la cascada: un frente de roca hasta la poza.
        let ahead = (VOLCANO - POOL.xz()).normalize();
        let (a, l) = ((p - POOL.xz()).dot(ahead), ahead.perp_dot(p - POOL.xz()));
        if a > -30.0 && a < 95.0 && l.abs() < 70.0 {
            let shelf = FALL_TOP + (a - 24.0).max(0.0) * 0.55 + 1.6 * mid;
            let wall = smooth(17.0 + 2.5 * mid + l.abs() * 0.10, 24.0 + 2.5 * mid + l.abs() * 0.34, a);
            let wide = smooth(66.0, 26.0, l.abs() + 6.0 * mid);
            land = lerp(land, shelf, wall * wide * smooth(95.0, 55.0, a));
            // El arroyo que baja hasta el borde.
            land -= 1.5 * smooth(6.5, 3.0, l.abs()) * smooth(17.0, 23.0, a);
        }
    }

    // La orilla: playa tendida o acantilado.
    let beach = {
        let foot = if d < 0.0 { -14.0 * (1.0 - (d / 120.0).exp()) } else { 2.7 * (1.0 - (-d / 24.0).exp()) };
        lerp(foot, land, smooth(24.0, 92.0, d))
    };
    let e = d + 5.0 * mid + 2.0;
    let cliff = if e < 0.0 { -14.0 * (1.0 - (e / 120.0).exp()) - 2.2 * smooth(0.0, -7.0, e) } else { land.max(5.0) * smooth(0.0, 15.0, e).powf(0.8) + 0.4 };
    let sandy = COVES.iter().map(|(c, r)| smooth(r + 105.0, r + 45.0, p.distance(*c))).fold(0.0f32, f32::max);
    let ruins = smooth(-120.0, -185.0, p.x) * smooth(262.0, 300.0, p.y) * smooth(424.0, 386.0, p.y) * 0.75;
    let shore = lerp(ruins, 1.0 - sandy, smooth(-25.0, 25.0, inner - outer));
    let mut h = lerp(beach, cliff, smooth(0.25, 0.75, shore));
    for (c, r, top) in ISLETS {
        let t = p.distance(c) / r + 0.22 * mid;
        if t < 3.0 {
            let mound = if top > 10.0 { top * smooth(1.05, 0.55, t) - 9.0 * smooth(0.7, 2.6, t) } else { top - 0.3 - (top + 2.4) * t * t * 0.8 };
            h = h.max(mound.max(-14.0));
        }
    }
    (h, ash * smooth(4.0, 30.0, d))
}

/// Curso del río, de la poza a la bahía.
pub(super) fn river() -> Curve {
    let c = |x: f32, z: f32, y: f32, half: f32| (Vec3::new(x, y, z), half);
    Curve::new(&[
        c(6.0, -262.0, 9.0, 11.0), c(44.0, -246.0, 8.9, 8.5), c(110.0, -270.0, 7.6, 8.0), c(182.0, -260.0, 6.4, 8.0), c(226.0, -214.0, 5.2, 8.5),
        c(198.0, -162.0, 4.2, 8.0), c(140.0, -152.0, 3.3, 8.0), c(82.0, -172.0, 2.4, 8.0), c(36.0, -158.0, 1.6, 8.0), c(22.0, -118.0, 0.9, 8.5),
        c(38.0, -82.0, 0.35, 9.0), c(50.0, -48.0, 0.06, 11.0), c(54.0, -16.0, 0.0, 14.0),
    ], false, 2.0).eased(8).falling()
}

/// Carretera costera y puente.
pub(super) fn road() -> Curve {
    let c = |x: f32, z: f32, y: f32| (Vec3::new(x, y, z), if (z - 474.0).abs() < 4.0 { 4.2 } else { 4.6 });
    Curve::new(&[
        c(0.0, 474.0, 21.0), c(76.0, 474.0, 19.0), c(152.0, 474.0, 14.5), c(236.0, 462.0, 10.5), c(330.0, 402.0, 8.5), c(424.0, 340.0, 9.0),
        c(516.0, 262.0, 13.0), c(578.0, 164.0, 17.0), c(596.0, 40.0, 15.0), c(574.0, -90.0, 12.0), c(508.0, -192.0, 12.0), c(404.0, -222.0, 12.0),
        c(308.0, -172.0, 10.0), c(218.0, -106.0, 7.5), c(122.0, -104.0, 7.0), c(24.0, -114.0, 7.0), c(-70.0, -132.0, 8.0), c(-162.0, -160.0, 12.0),
        c(-250.0, -136.0, 18.0), c(-304.0, -58.0, 23.0), c(-314.0, 50.0, 24.0), c(-326.0, 160.0, 21.0), c(-386.0, 262.0, 18.0), c(-444.0, 352.0, 17.0),
        c(-398.0, 440.0, 16.0), c(-306.0, 486.0, 14.0), c(-222.0, 480.0, 13.5), c(-152.0, 474.0, 14.5), c(-76.0, 474.0, 19.0),
    ], true, 2.0).eased(30)
}

/// Lo más cerca que pasa una curva de cada punto de una rejilla: distancia y número de punto.
struct Near {
    d: Vec<f32>,
    i: Vec<u32>,
}

fn near(c: &Curve, n: usize, gap: f32, reach: f32) -> Near {
    let mut out = Near { d: vec![f32::MAX; n * n], i: vec![0; n * n] };
    let last = if c.closed { c.points.len() } else { c.points.len() - 1 };
    for k in 0..last {
        let (a, b) = (c.points[k].xz(), c.points[(k + 1) % c.points.len()].xz());
        stamp(n, gap, a.min(b) - reach, a.max(b) + reach, |id, p| {
            let (d, t) = segment(p, a, b);
            if d < out.d[id] {
                (out.d[id], out.i[id]) = (d, ((k + (t > 0.5) as usize) % c.points.len()) as u32);
            }
        });
    }
    out
}

/// Recorre los puntos de una rejilla que caen en una caja.
fn stamp(n: usize, gap: f32, lo: Vec2, hi: Vec2, mut f: impl FnMut(usize, Vec2)) {
    let to = |v: f32| ((v + HALF) / gap).clamp(0.0, n as f32 - 1.0);
    for j in to(lo.y).ceil() as usize..=to(hi.y) as usize {
        for i in to(lo.x).ceil() as usize..=to(hi.x) as usize {
            f(j * n + i, Vec2::new(i as f32, j as f32) * gap - HALF);
        }
    }
}

/// Reparte las filas de una rejilla entre hilos.
fn rows<T: Send>(data: &mut [T], n: usize, f: impl Fn(usize, usize) -> T + Sync) {
    let part = n.div_ceil(std::thread::available_parallelism().map_or(4, |c| c.get()) * 3);
    let work = std::sync::Mutex::new(data.chunks_mut(part * n).enumerate());
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |c| c.get()) {
            s.spawn(|| while let Some((k, chunk)) = work.lock().ok().and_then(|mut w| w.next()) {
                chunk.iter_mut().enumerate().for_each(|(q, v)| *v = f(q % n, k * part + q / n));
            });
        }
    });
}

/// Terreno llano: centro, giro, semilados, altura y metros de talud.
pub struct Pad {
    pub at: Vec2,
    pub yaw: f32,
    pub half: Vec2,
    pub y: f32,
    pub blend: f32,
}

impl Pad {
    /// Metros fuera del rectángulo; dentro, negativos.
    pub fn outside(&self, p: Vec2) -> f32 {
        let q = Vec2::from_angle(self.yaw).rotate(p - self.at);
        let d = q.abs() - self.half;
        d.max(Vec2::ZERO).length() + d.max_element().min(0.0)
    }
}

/// Explanadas de las sedes en tierra, más las del faro y las casas.
pub(super) fn pads() -> &'static [Pad] {
    static PADS: LazyLock<Vec<Pad>> = LazyLock::new(|| {
        let mut v = courts().map(|s| {
            let v = venue(s);
            Pad { at: v.center().xz(), yaw: v.yaw, half: v.flat, y: v.at.y - 0.05, blend: 20.0 }
        }).into_iter().collect::<Vec<_>>();
        v.extend(town::pads());
        v
    });
    &PADS
}

/// Deportes con explanada propia en tierra. El golf sale del propio campo.
fn courts() -> [Sport; 8] {
    [Sport::Tennis, Sport::Basketball, Sport::Boxing, Sport::Bowling, Sport::TableTennis, Sport::Baseball, Sport::Archery, Sport::Disc]
}

/// El borde del paseo marítimo, de oeste a este: ángulo sobre la elipse de la bahía.
pub const PROMENADE: (f32, f32) = (-0.98, 1.02);

/// Metros tierra adentro desde el borde del paseo, si se está en su tramo.
pub fn promenade(p: Vec2) -> Option<f32> {
    let b = (p - BAY) / BAY_R;
    let a = b.x.atan2(-b.y);
    (PROMENADE.0..PROMENADE.1).contains(&a).then(|| (b.length() - 1.0) * 238.0)
}

fn build() -> Land {
    let (river, road) = (super::river(), super::road());
    let mut both = vec![(0.0f32, 0.0f32); N * N];
    rows(&mut both, N, |i, j| wild(Vec2::new(i as f32, j as f32) * STEP - HALF));
    let (mut h, ash): (Vec<f32>, Vec<f32>) = both.into_iter().unzip();

    // Paseo marítimo: llano hasta el mismo borde, con un muro al agua.
    stamp(N, STEP, Vec2::new(-260.0, -110.0), Vec2::new(260.0, 80.0), |id, p| {
        let Some(d) = promenade(p) else { return };
        let ends = smooth(PROMENADE.0, PROMENADE.0 + 0.12, angle(p)).min(smooth(PROMENADE.1, PROMENADE.1 - 0.12, angle(p)));
        if d > 0.0 {
            h[id] = lerp(h[id], 3.0, ends * smooth(52.0, 34.0, d));
        } else {
            h[id] = lerp(h[id], (-2.4 + d * 0.06).max(-14.0), ends);
        }
    });

    // El río excava su cauce y levanta orillas donde el terreno queda bajo.
    let close = near(river, N, STEP, 46.0);
    for id in 0..N * N {
        if close.d[id] > 46.0 { continue }
        let i = close.i[id] as usize;
        let (water, half, d) = (river.points[i].y, river.half[i], close.d[id]);
        let mouth = smooth(0.0, 0.5, water);
        let bank = lerp(h[id], h[id].min(water + 3.0 + (d - half) * 1.1).max(water + 0.7), mouth);
        let bed = water - 0.35 - 2.3 * (1.0 - (d / (half + 1.0)).powi(2)).max(0.0);
        let dry = lerp(bank, lerp(h[id], h[id].max(water + 0.5), mouth), smooth(half + 12.0, half + 36.0, d));
        h[id] = if d < half + 1.0 { bed.min(h[id].max(-1.0)) } else { lerp(bed, dry, smooth(half + 0.5, half + 5.0, d)) };
    }
    // Y la poza, redonda y honda.
    stamp(N, STEP, POOL.xz() - 40.0, POOL.xz() + 40.0, |id, p| {
        let d = p.distance(POOL.xz());
        if d < 18.5 {
            h[id] = h[id].min(POOL.y - 0.4 - 2.6 * (1.0 - (d / 18.5).powi(2)));
        } else if close.d[id] > 10.0 {
            h[id] = h[id].max(POOL.y + 0.6 * smooth(18.5, 22.0, d));
        }
    });

    // La carretera hace sus desmontes y terraplenes, salvo en los puentes.
    let lane = near(road, N, STEP, 40.0);
    for id in 0..N * N {
        if lane.d[id] > 40.0 { continue }
        let i = lane.i[id] as usize;
        let p = Vec2::new((id % N) as f32, (id / N) as f32) * STEP - HALF;
        let over_water = smooth(4.0, 14.0, close.d[id] - river.half[close.i[id] as usize]).min(if p.y > 400.0 { smooth(141.0, 158.0, p.x.abs()) } else { 1.0 });
        if over_water <= 0.0 { continue }
        let (y, half, d) = (road.points[i].y - 0.18, road.half[i] + 2.4, lane.d[id]);
        let k = smooth(half + 17.0, half, d) * over_water;
        h[id] = lerp(h[id], y, k);
    }

    // Las calles del golf siguen la ladera sin sobresaltos.
    let lies = links::lies();
    let raw = h.clone();
    for l in &lies {
        let ends = [l.axis[0], l.axis[l.axis.len() - 1]].map(|p| disc_mean(&raw, p, 7.0));
        let spans: f32 = l.axis.windows(2).map(|w| w[0].distance(w[1])).sum();
        let (lo, hi) = l.axis.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        stamp(N, STEP, lo - 34.0, hi + 34.0, |id, p| {
            let (mut best, mut gone) = ((f32::MAX, 0.0), 0.0);
            for w in l.axis.windows(2) {
                let (d, t) = segment(p, w[0], w[1]);
                let len = w[0].distance(w[1]);
                if d < best.0 { best = (d, (gone + t * len) / spans) }
                gone += len;
            }
            let (d, t) = best;
            let flat = smooth(l.green.1 + 3.0, l.green.1 - 1.0, p.distance(l.green.0)).max(smooth(6.0, 3.5, p.distance(l.axis[0])));
            let line = lerp(ends[0], ends[1], smooth(0.08, 0.86, t)) + 0.45 * noise(p, 26.0, 9) * (1.0 - flat) + 0.12 * noise(p, 14.0, 11) * flat;
            h[id] = lerp(h[id], line, smooth(26.0, 11.0, d) * smooth(7.5, 14.0, lane.d[id]));
        });
    }
    // Lo último, greens y tees: el hoyo de al lado no los inclina.
    for l in &lies {
        for (c, r, tilt) in [(l.axis[0], 3.5, Vec2::ZERO), (l.green.0, l.green.1, l.tilt)] {
            let y = disc_mean(&h, c, r);
            stamp(N, STEP, c - (r + 8.0), c + (r + 8.0), |id, p| h[id] = lerp(h[id], y + tilt.dot(p - c) + 0.14 * noise(p, 14.0, 11), smooth(r + 7.0, r + 1.5, p.distance(c)) * smooth(6.5, 9.0, lane.d[id])));
        }
        for (c, r) in &l.bunkers {
            stamp(N, STEP, *c - (*r + 4.0), *c + (*r + 4.0), |id, p| {
                let d = p.distance(*c) / r;
                h[id] += 0.35 * smooth(1.7, 1.05, d) - 1.05 * smooth(1.1, 0.35, d);
            });
        }
    }

    // Los estanques del golf: la orilla a un nivel y el fondo, hondo.
    for (c, half) in links::basins() {
        let y = disc_mean(&h, c, half.min_element());
        stamp(N, STEP, c - half - 9.0, c + half + 9.0, |id, p| {
            let q = ((p - c) / half).length();
            let out = (q - 1.0) * half.min_element();
            h[id] = lerp(h[id], y, smooth(8.0, 1.5, out)) - 2.2 * (1.0 - q * q).max(0.0).sqrt();
        });
    }

    for pad in pads() {
        let reach = pad.half.length() + pad.blend;
        stamp(N, STEP, pad.at - reach, pad.at + reach, |id, p| {
            let k = smooth(pad.blend, 1.5, pad.outside(p));
            // Sin pisar el río ni la carretera.
            let keep = smooth(2.0, 9.0, lane.d[id] - 4.6) * if close.d[id] > 40.0 { 1.0 } else { smooth(5.0, 14.0, close.d[id] - river.half[close.i[id] as usize]) };
            h[id] = lerp(h[id], pad.y, k * if pad.outside(p) < 1.0 { 1.0 } else { keep });
        });
    }
    // Estanque entre las ruinas del tiro con arco.
    let (site, (mid, r)) = (venue(Sport::Archery), crate::sports::archery::POND);
    let c = site.transform().transform_point(Vec3::new(mid.x, 0.0, mid.y)).xz();
    stamp(N, STEP, c - r.x - 2.0, c + r.x + 2.0, |id, p| {
        let q = (Vec2::from_angle(site.yaw).rotate(p - c) / r).length_squared();
        h[id] -= 1.9 * (1.0 - q).max(0.0).sqrt();
    });

    // El suelo, más fino que las alturas.
    let gap = HALF * 2.0 / (SOIL - 1) as f32;
    let (lane, close) = std::thread::scope(|s| {
        let a = s.spawn(|| near(road, SOIL, gap, 9.0));
        let b = s.spawn(|| near(river, SOIL, gap, 22.0));
        (a.join().expect("sin fallos"), b.join().expect("sin fallos"))
    });
    let paths = town::paths();
    // Los caminos se marcan antes, cada uno en su franja: mirarlos todos en cada punto costaría mucho.
    let mut ways = vec![0.0f32; SOIL * SOIL];
    for (a, b, w, kind) in &paths {
        stamp(SOIL, gap, a.min(*b) - w - 2.0, a.max(*b) + w + 2.0, |id, p| {
            let d = segment(p, *a, *b).0 + 0.4 * noise(p, 26.0, 9);
            if d < w + 1.5 { ways[id] = ways[id].max(smooth(w + 0.9, w - 0.6, d) * kind) }
        });
    }
    let courts = &pads()[..courts().len()];
    let mut soil = vec![[0u8; 4]; SOIL * SOIL];
    rows(&mut soil, SOIL, |i, j| {
        let (p, id) = (Vec2::new(i as f32, j as f32) * gap - HALF, j * SOIL + i);
        let y = sample(&h, p.x, p.y);
        if y < -3.0 {
            return [255, 0, 0, 0];
        }
        let (outer, inner) = coasts(p);
        let mid = noise(p, 26.0, 9);
        let islet = ISLETS.iter().any(|(c, r, _)| p.distance(*c) < r * 2.0);
        let d = if islet { 0.0 } else { outer.min(inner) };
        let mut sand = smooth(3.6, 2.2, y + 0.7 * mid) * smooth(70.0, 48.0, d + 6.0 * mid);
        let mut trod = smooth(9.0, 5.2, lane.d[id]) * 0.42;
        let mut mown = 0.0f32;
        if let Some(d) = promenade(p) {
            let edge = 30.0 + 2.0 * mid;
            if d > -2.0 && d < edge + 3.0 && close.d[id] > 12.0 {
                trod = trod.max(smooth(edge + 2.0, edge - 0.5, d));
                sand *= smooth(edge - 2.0, edge + 2.0, d);
            }
        }
        // Orilla del río: arena gruesa y pisada.
        if close.d[id] < 22.0 {
            let half = river.half[close.i[id] as usize];
            sand = sand.max(smooth(half + 5.5, half + 2.0, close.d[id] + 1.5 * mid) * 0.8);
        }
        trod = trod.max(ways[id]);
        // Las explanadas: adoquín en las cinco primeras, césped cuidado en las demás.
        for (k, pad) in courts.iter().enumerate() {
            let d = pad.outside(p);
            if d > 6.0 { continue }
            sand *= smooth(0.0, 5.0, d);
            if k < 5 { trod = trod.max(smooth(3.0, 1.0, d + 0.6 * mid)) } else { mown = mown.max(0.5 * smooth(4.0, 2.5, d + mid)) }
        }
        for l in &lies {
            let (gd, r) = (p.distance(l.green.0), l.green.1);
            if gd > 170.0 { continue }
            let mut fair = 0.0f32;
            let mut gone = 0.0;
            for w in l.axis.windows(2) {
                let (d, t) = segment(p, w[0], w[1]);
                gone += t * w[0].distance(w[1]);
                fair = fair.max(smooth(links::MOWN + 0.6, links::MOWN - 0.6, d + 1.6 * mid) * if w[0] == l.axis[0] { smooth(14.0, 18.0, gone) } else { 1.0 });
            }
            let wob = gd + 0.7 * noise(p, 14.0, 11);
            let tee = segment(p, l.axis[0] - (l.axis[1] - l.axis[0]).normalize() * 2.0, l.axis[0] + (l.axis[1] - l.axis[0]).normalize() * 2.0).0;
            mown = mown.max(fair * 0.5).max(smooth(r + 3.6, r + 2.6, wob) * 0.5).max(smooth(r + 0.6, r - 0.4, wob)).max(smooth(3.4, 2.7, tee));
            for (c, br) in &l.bunkers {
                let k = smooth(br * 1.08, br * 0.92, p.distance(*c) + 0.6 * mid);
                sand = sand.max(k);
                mown *= 1.0 - k;
            }
        }
        let shade = town::forest(p, y) * (1.0 - sand) * (1.0 - smooth(0.2, 0.6, trod)) * (1.0 - smooth(0.1, 0.4, mown));
        [sand, mown, trod, shade].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
    });

    Land { height: h, ash, soil }
}

/// Datos para el sombreador, listos para subir a la tarjeta gráfica.
pub(super) fn maps() -> (Vec<Vec4>, Vec<u8>) {
    let l = land();
    let mut relief = vec![Vec4::ZERO; N * N];
    let posts = super::build::posts();
    rows(&mut relief, N, |i, j| {
        let p = Vec2::new(i as f32, j as f32) * STEP - HALF;
        let (y, n) = (l.height[j * N + i], normal(p.x, p.y));
        let foam = if y < 0.0 { posts.iter().map(|(c, r)| smooth(r + 2.6, r + 0.4, p.distance(*c))).fold(0.0, f32::max) } else { l.ash[j * N + i] };
        Vec4::new(y, n.x, n.z, foam)
    });
    (relief, l.soil.iter().flatten().copied().collect())
}

/// Ángulo de un punto en la elipse de la bahía, con el norte en 0.
pub fn angle(p: Vec2) -> f32 {
    let b = (p - BAY) / BAY_R;
    b.x.atan2(-b.y)
}

/// Altura media alrededor de un punto.
fn disc_mean(h: &[f32], c: Vec2, r: f32) -> f32 {
    let (mut sum, mut n) = (0.0, 0.0);
    stamp(N, STEP, c - r, c + r, |id, p| {
        if p.distance(c) < r {
            sum += h[id];
            n += 1.0;
        }
    });
    sum / f32::max(n, 1.0)
}

/// Lo que hay en el suelo de un punto de la isla.
#[derive(Clone, Copy, Debug, Default)]
pub struct Soil {
    pub sand: f32,
    /// 0 silvestre, 0,5 calle, 1 green.
    pub mown: f32,
    /// 0,5 tierra pisada, 1 adoquín.
    pub trod: f32,
    #[cfg_attr(not(test), allow(dead_code))]
    pub shade: f32,
}

pub fn soil(x: f32, z: f32) -> Soil {
    let to = |v: f32| ((v + HALF) / (HALF * 2.0) * (SOIL - 1) as f32 + 0.5).clamp(0.0, SOIL as f32 - 1.0) as usize;
    let [sand, mown, trod, shade] = land().soil[to(z) * SOIL + to(x)].map(|v| v as f32 / 255.0);
    Soil { sand, mown, trod, shade }
}

/// Normal del terreno, suavizada: con la que ruedan bien las bolas.
pub fn normal(x: f32, z: f32) -> Vec3 {
    let e = STEP;
    Vec3::new(height(x - e, z) - height(x + e, z), 2.0 * e, height(x, z - e) - height(x, z + e)).normalize()
}
