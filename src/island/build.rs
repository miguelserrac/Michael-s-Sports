//! Edificios y muebles de la isla: pueblo, paseo, embarcadero, puente, faro y ruinas.

use std::f32::consts::{PI, TAU};

use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::relief::{PROMENADE, height, soil};
use super::town::{self, LIGHTHOUSE, PIER, houses, shore};
use super::{Curve, life::Afloat, river, road};
use crate::decor::{dice, put, xyz};
use crate::geo::*;
use crate::kit::Kit;
use crate::textures::Tex;

type Kids = Vec<Entity>;

pub(super) const LIME: Color = hex(0xfff6e6);
pub(super) const CLAY: Color = hex(0xf0a07a);
pub(super) const STONE: Color = hex(0xf0e6d2);
pub(super) const TIMBER: Color = hex(0xc99462);
pub(super) const IRON: Color = hex(0x3f5560);
pub(super) const WARM: Color = hex(0xffcf82);

pub(super) fn spawn(kit: &mut Kit, kids: &mut Kids) {
    town(kit, kids);
    promenade_front(kit, kids);
    plaza(kit, kids);
    pier(kit, kids);
    bridge(kit, kids);
    brook_bridge(kit, kids);
    lighthouse(kit, kids);
    ruins(kit, kids);
}

/// Pieza repetida: la malla se crea una vez y de lejos deja de dibujarse a los `far` metros.
pub(super) fn set(kit: &mut Kit, kids: &mut Kids, name: &'static str, kind: usize, near: f32, far: f32, at: Transform, make: impl FnOnce() -> Geo) -> Entity {
    let mesh = kit.cached_kind(name, kind, make);
    let m = kit.mats.toy.clone();
    let range = VisibilityRange { start_margin: near * 0.92..near, end_margin: far * 0.92..far, use_aabb: false };
    let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), at, range)).id();
    kids.push(e);
    e
}

/// Cara plana de cuatro esquinas, en sentido antihorario vistas de frente.
pub(super) fn quad(g: &mut Geo, p: [Vec3; 4], c: Color) {
    g.surface(1, 1, false, |u, v| p[0].lerp(p[1], u).lerp(p[3].lerp(p[2], u), v), |_, _| c);
}

fn cube(g: &mut Geo, t: Tex, at: [f32; 3], half: [f32; 3], c: Color) {
    chunk(g.tex(t), at.into(), Quat::IDENTITY, half.into(), c);
}

/// Caja con los cantos matados si es gruesa; si es un listón, de canto vivo, que nadie lo nota.
pub(super) fn chunk(g: &mut Geo, at: Vec3, q: Quat, half: Vec3, c: Color) {
    if half.min_element() > 0.3 { g.block_q(at, q, half, c) } else { g.slat_q(at, q, half, c) };
}

// ---------------------------------------------------------------- Pueblo

struct Plan {
    /// Semiancho, semifondo y pisos.
    size: (f32, f32, usize),
    wall: Color,
    trim: Color,
    /// Tejado: 0 a dos aguas, 1 a cuatro, 2 azotea.
    roof: usize,
}

const PLANS: [Plan; 6] = [
    Plan { size: (3.7, 3.1, 2), wall: hex(0xfff3df), trim: hex(0x3f9aa8), roof: 0 },
    Plan { size: (4.1, 2.9, 1), wall: hex(0xffd9b0), trim: hex(0x4f8a5b), roof: 1 },
    Plan { size: (3.1, 3.2, 3), wall: hex(0xffc4b0), trim: hex(0xfff6e6), roof: 1 },
    Plan { size: (3.9, 3.1, 2), wall: hex(0xfffaf0), trim: hex(0x3a78c0), roof: 2 },
    Plan { size: (3.4, 3.0, 2), wall: hex(0xffe38f), trim: hex(0xc4563c), roof: 0 },
    Plan { size: (4.0, 3.0, 2), wall: hex(0xbfe3e0), trim: hex(0xfff6e6), roof: 1 },
];
const FLOOR: f32 = 2.75;

/// Ventana en una pared que mira a +Z, con contraventanas y geranios.
fn window(g: &mut Geo, at: Transform, trim: Color, pots: bool) {
    let mut w = Geo::new();
    cube(&mut w, Tex::Wood, [0.0, 0.0, 0.0], [0.56, 0.76, 0.06], LIME);
    cube(&mut w, Tex::Window, [0.0, 0.0, 0.05], [0.46, 0.66, 0.03], WARM);
    cube(&mut w, Tex::Wood, [0.0, 0.0, 0.09], [0.03, 0.66, 0.02], LIME);
    cube(&mut w, Tex::Wood, [0.0, 0.12, 0.09], [0.46, 0.03, 0.02], LIME);
    for s in [-1.0, 1.0] {
        cube(&mut w, Tex::Wood, [s * 0.86, 0.0, 0.05], [0.27, 0.76, 0.04], trim);
    }
    if pots {
        cube(&mut w, Tex::Wood, [0.0, -0.86, 0.2], [0.62, 0.1, 0.16], TIMBER);
        for k in 0..4 {
            let x = -0.45 + k as f32 * 0.3;
            w.tex(Tex::Leaf).ellipsoid_res(Vec3::new(x, -0.7, 0.22), Vec3::new(0.19, 0.14, 0.17), hex(0x4f9a44), 7, 5);
            w.tex(Tex::Plain).ellipsoid_res(Vec3::new(x + 0.05, -0.6, 0.3), Vec3::splat(0.1), [hex(0xff4f6d), hex(0xff9ec0), hex(0xffffff)][k % 3], 6, 4);
        }
    }
    g.append(&w, at);
}

/// Tejado de teja: a dos aguas, a cuatro, o azotea con pretil.
fn roof(g: &mut Geo, p: &Plan, h: f32) {
    let (x, z) = (p.size.0 + 0.45, p.size.1 + 0.5);
    let rise = z * 0.62;
    if p.roof == 2 {
        for (at, half) in [([0.0, h + 0.3, z - 0.5], [x - 0.4, 0.3, 0.14]), ([0.0, h + 0.3, 0.5 - z], [x - 0.4, 0.3, 0.14]), ([x - 0.45, h + 0.3, 0.0], [0.14, 0.3, z - 0.45]), ([0.45 - x, h + 0.3, 0.0], [0.14, 0.3, z - 0.45])] {
            cube(g, Tex::Concrete, at, half, p.wall);
        }
        cube(g, Tex::Tiles, [0.0, h + 0.03, 0.0], [x - 0.5, 0.04, z - 0.55], CLAY);
        return;
    }
    // La vertiente se dibuja tumbada y luego se inclina, para que las tejas bajen con ella.
    let inset = if p.roof == 1 { x * 0.62 } else { 0.0 };
    let slope = Vec2::new(z, rise);
    let lean = slope.y.atan2(slope.x);
    for s in [0.0, PI] {
        let mut t = Geo::new();
        let l = slope.length();
        t.tex(Tex::Roof);
        quad(&mut t, [Vec3::new(-x, 0.0, l), Vec3::new(x, 0.0, l), Vec3::new(x - inset, 0.0, 0.0), Vec3::new(inset - x, 0.0, 0.0)], CLAY);
        cube(&mut t, Tex::Roof, [0.0, -0.09, l - 0.02], [x, 0.09, 0.05], darken(CLAY, 0.25));
        g.append(&t, Transform::from_xyz(0.0, h + rise, 0.0).with_rotation(Quat::from_rotation_y(s) * Quat::from_rotation_x(lean)));
        // Por debajo, el alero.
        g.tex(Tex::Wood);
        let q = |x: f32, z: f32, y: f32| Quat::from_rotation_y(s) * Vec3::new(x, y, z);
        quad(g, [q(-x, z, h - 0.02), q(-x, 0.0, h + 0.1), q(x, 0.0, h + 0.1), q(x, z, h - 0.02)], darken(TIMBER, 0.2));
    }
    for s in [-1.0f32, 1.0] {
        let end = Quat::from_rotation_y(s * PI / 2.0);
        if p.roof == 1 {
            let mut t = Geo::new();
            let slope = Vec2::new(inset, rise);
            let l = slope.length();
            t.tex(Tex::Roof);
            quad(&mut t, [Vec3::new(-z, 0.0, l), Vec3::new(z, 0.0, l), Vec3::new(0.01, 0.0, 0.0), Vec3::new(-0.01, 0.0, 0.0)], CLAY);
            g.append(&t, Transform::from_translation(end * Vec3::new(0.0, 0.0, x - inset) + Vec3::Y * (h + rise)).with_rotation(end * Quat::from_rotation_x(slope.y.atan2(slope.x))));
        } else {
            let zz = p.size.1;
            g.tex(Tex::Concrete).prism(&[Vec2::new(-zz, 0.0), Vec2::new(zz, 0.0), Vec2::new(0.0, rise * 0.88)], 0.24, Transform::from_translation(Vec3::new(s * (p.size.0 - 0.12), h - 0.02, 0.0)).with_rotation(end), p.wall);
        }
    }
    g.tex(Tex::Roof).block(Vec3::Y * (h + rise + 0.03), Vec3::new(x - inset, 0.1, 0.13), darken(CLAY, 0.1));
    cube(g, Tex::Concrete, [p.size.0 * 0.5, h + rise * 0.8, -p.size.1 * 0.45], [0.35, 0.9, 0.35], p.wall);
    cube(g, Tex::Roof, [p.size.0 * 0.5, h + rise * 0.8 + 0.95, -p.size.1 * 0.45], [0.45, 0.08, 0.45], CLAY);
}

pub(super) fn house(k: usize) -> Geo {
    let p = &PLANS[k % 6];
    let (x, z, floors) = p.size;
    let h = floors as f32 * FLOOR + 0.35;
    let mut g = Geo::new();
    cube(&mut g, Tex::Concrete, [0.0, h / 2.0, 0.0], [x, h / 2.0, z], p.wall);
    cube(&mut g, Tex::Masonry, [0.0, -0.45, 0.0], [x + 0.08, 0.9, z + 0.08], STONE);
    for side in 0..4 {
        let q = Quat::from_rotation_y(side as f32 * PI / 2.0);
        let (half, out) = if side % 2 == 0 { (x, z) } else { (z, x) };
        let n = (half * 2.0 / 2.5).round() as usize;
        for f in 0..floors {
            for i in 0..n {
                let at = Vec3::new((i as f32 + 0.5) / n as f32 * 2.0 * half - half, f as f32 * FLOOR + 1.75, out + 0.02);
                if side == 0 && f == 0 && i == n / 2 {
                    // La puerta, con su escalón y su farolillo.
                    let mut d = Geo::new();
                    cube(&mut d, Tex::Masonry, [0.0, 1.2, 0.02], [0.78, 1.28, 0.08], STONE);
                    cube(&mut d, Tex::Wood, [0.0, 1.12, 0.08], [0.58, 1.12, 0.06], p.trim);
                    cube(&mut d, Tex::Masonry, [0.0, 0.0, 0.45], [0.95, 0.14, 0.5], STONE);
                    cube(&mut d, Tex::Dusk, [1.05, 2.1, 0.24], [0.1, 0.15, 0.1], WARM);
                    d.tex(Tex::Metal).ball(Vec3::new(0.4, 1.1, 0.17), 0.06, hex(0xffcf40));
                    g.append(&d, xyz(at.x, 0.35, at.z));
                } else if side != 2 || i % 2 == f % 2 {
                    window(&mut g, Transform::from_translation(q * at).with_rotation(q), p.trim, side == 0 || side == 1);
                }
            }
        }
    }
    if floors > 1 && k % 6 != 4 {
        // Balcón de madera.
        let y = FLOOR + 0.42;
        cube(&mut g, Tex::Wood, [0.0, y, z + 0.6], [x * 0.55, 0.08, 0.6], TIMBER);
        cube(&mut g, Tex::Wood, [0.0, y + 0.95, z + 1.15], [x * 0.55, 0.05, 0.05], p.trim);
        for i in 0..9 {
            cube(&mut g, Tex::Wood, [x * 0.55 * (i as f32 / 4.0 - 1.0), y + 0.5, z + 1.15], [0.035, 0.45, 0.035], p.trim);
        }
    }
    if p.roof == 2 {
        // Pérgola con buganvilla en la azotea.
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            cube(&mut g, Tex::Wood, [sx * 1.7 - 1.2, h + 1.2, sz * 1.5], [0.08, 1.2, 0.08], TIMBER);
        }
        for i in 0..6 {
            cube(&mut g, Tex::Wood, [-3.1 + i as f32 * 0.76, h + 2.42, 0.0], [0.05, 0.07, 1.9], TIMBER);
        }
        for i in 0..9 {
            g.tex(Tex::Leaf).ellipsoid_res(Vec3::new(-3.0 + 0.45 * i as f32, h + 2.5, 1.3 - 0.8 * dice(i)), Vec3::new(0.45, 0.22, 0.4), [hex(0xd84f9a), hex(0x5a9c48), hex(0xf07ab8)][i % 3], 8, 5);
        }
    }
    roof(&mut g, p, h);
    g
}

/// La misma casa para verla de lejos: volúmenes, tejado y ventanas pintadas.
pub(super) fn house_far(k: usize) -> Geo {
    let p = &PLANS[k % 6];
    let (x, z, floors) = p.size;
    let h = floors as f32 * FLOOR + 0.35;
    let mut g = Geo::new();
    g.tex(Tex::Concrete);
    for side in 0..4 {
        let q = Quat::from_rotation_y(side as f32 * PI / 2.0);
        let (half, out) = if side % 2 == 0 { (x, z) } else { (z, x) };
        let at = |x: f32, y: f32, o: f32| q * Vec3::new(x, y, out + o);
        g.tex(Tex::Concrete);
        quad(&mut g, [at(-half, -1.2, 0.0), at(half, -1.2, 0.0), at(half, h, 0.0), at(-half, h, 0.0)], p.wall);
        let n = (half * 2.0 / 2.5).round() as usize;
        g.tex(Tex::Window);
        for f in 0..floors {
            for i in 0..n {
                let (cx, y) = ((i as f32 + 0.5) / n as f32 * 2.0 * half - half, f as f32 * FLOOR + 1.1);
                quad(&mut g, [at(cx - 0.5, y, 0.06), at(cx + 0.5, y, 0.06), at(cx + 0.5, y + 1.35, 0.06), at(cx - 0.5, y + 1.35, 0.06)], WARM);
            }
        }
    }
    roof(&mut g, p, h);
    g
}

fn town(kit: &mut Kit, kids: &mut Kids) {
    for (i, h) in houses().iter().enumerate() {
        let at = put(h.at.x, h.at.y, h.at.z, h.yaw, 1.0);
        set(kit, kids, "casa", h.kind, 0.0, 120.0, at, || house(h.kind));
        set(kit, kids, "casa lejos", h.kind, 120.0, 1e5, at, || house_far(h.kind));
        // Una farola por cada dos casas, en la acera.
        if i % 2 == 0 {
            let p = h.at + Quat::from_rotation_y(h.yaw) * Vec3::new(4.6, 0.0, 5.6);
            lamp(kit, kids, p.xz());
        }
    }
}

/// Farola de brazo doble, de 4,2 m: alumbra de noche.
fn lamp_post() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Metal).lathe(Vec3::ZERO, &[(0.24, -0.6), (0.24, 0.16), (0.13, 0.4), (0.08, 0.75), (0.06, 3.7), (0.0, 3.75)], 9, IRON);
    g.tex(Tex::Metal).lathe(Vec3::Y * 4.28, &[(0.34, -0.06), (0.3, 0.06), (0.04, 0.26), (0.0, 0.4)], 9, IRON);
    g.tex(Tex::Dusk).lathe(Vec3::Y * 3.72, &[(0.12, 0.0), (0.27, 0.28), (0.24, 0.5), (0.0, 0.52)], 9, WARM);
    g
}

pub(super) fn lamp(kit: &mut Kit, kids: &mut Kids, p: Vec2) {
    set(kit, kids, "farola", 0, 0.0, 420.0, xyz(p.x, height(p.x, p.y), p.y), lamp_post);
    glow(kit, kids, xyz(p.x, height(p.x, p.y), p.y));
}

/// Luz de farola sin luz de verdad: el corro del suelo y el halo van pintados, y solo de noche.
fn glow(kit: &mut Kit, kids: &mut Kids, at: Transform) {
    let m = crate::decor::light_material(kit);
    let mesh = kit.cached("luz de farola", || {
        let mut g = Geo::new();
        let lit = |k: f32| Color::linear_rgba(1.0, 0.50, 0.16, k);
        g.surface(24, 6, true, |u, v| { let a = -u * TAU; Vec3::new(a.cos(), 0.0, a.sin()) * 7.5 * (1.0 - v) + Vec3::Y * 0.09 }, move |p, _| lit(0.95 * (1.0 - p.xz().length() / 7.5).max(0.0).powf(1.7)));
        for k in 0..3 {
            let q = Quat::from_rotation_y(k as f32 / 3.0 * PI);
            g.surface(16, 4, true, |u, v| { let a = u * TAU; q * Vec3::new(a.cos(), a.sin(), 0.0) * 1.3 * (1.0 - v) + Vec3::Y * 4.0 }, move |p, _| lit(0.35 * (1.0 - p.distance(Vec3::Y * 4.0) / 1.3).max(0.0).powi(2)));
        }
        g
    });
    let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), at, NotShadowCaster, super::life::Shown(super::sights::When::Night)));
    kids.push(e.id());
}

// ---------------------------------------------------------------- Paseo marítimo

/// Punto del paseo a `d` metros del borde, en el ángulo `a`.
fn quay(a: f32, d: f32) -> Vec3 {
    shore(a, d).0.extend(0.0).xzy()
}

fn promenade_front(kit: &mut Kit, kids: &mut Kids) {
    let r = river();
    let wet = |a: f32| {
        let p = quay(a, 0.0);
        let s = r.nearest(p).0;
        let spot = r.at(s);
        p.xz().distance(spot.pos.xz()) < spot.half + 5.0
    };
    // Tramos del muelle entre los extremos, la desembocadura y el embarcadero.
    let (from, to) = (PROMENADE.0 + 0.06, PROMENADE.1 - 0.06);
    let n = 240;
    let at = |k: usize| from + (to - from) * k as f32 / n as f32;
    let mut k = 0;
    while k < n {
        while k < n && wet(at(k)) { k += 1 }
        let start = k;
        while k < n && !wet(at(k)) && k - start < 34 { k += 1 }
        if k > start + 1 {
            kids.push(kit.toy(wall(at(start), at(k), k - start), Transform::IDENTITY));
        } else {
            k += 1;
        }
    }
    // Farolas, bancos y barandilla de cuerda.
    let steps = 26;
    for i in 0..steps {
        let a = from + 0.03 + (to - from - 0.06) * i as f32 / steps as f32;
        if wet(a) || wet(a + 0.03) || wet(a - 0.03) { continue }
        let (_, yaw) = shore(a, 0.0);
        let clear = |p: Vec3| soil(p.x, p.z).trod > 0.4 && town::open_square(p.xz());
        if clear(quay(a, 3.2)) { lamp(kit, kids, quay(a, 3.2).xz()) }
        let b = a + 0.033;
        let p = quay(b, 3.0);
        if clear(p) {
            set(kit, kids, "banco", 0, 0.0, 130.0, put(p.x, 3.04, p.z, yaw, 1.0), crate::decor::bench);
        }
    }
}

/// La plaza de los avatares: un sol de mosaico en el suelo, jardineras y guirnaldas de luces.
fn plaza(kit: &mut Kit, kids: &mut Kids) {
    let mut g = Geo::new();
    g.tex(Tex::Paving).lathe(Vec3::Y * 0.02, &[(7.4, -0.3), (7.4, 0.0), (0.0, 0.0)], 56, hex(0xf3dcb4));
    g.tex(Tex::Plain);
    for (y, a, b, c) in [(0.032, 7.3f32, 6.9f32, hex(0x2f9fa8)), (0.032, 4.9, 4.7, hex(0x2f9fa8))] { g.lathe(Vec3::Y * y, &[(a, 0.0), (b, 0.0)], 56, c); }
    g.lathe(Vec3::Y * 0.036, &[(2.3, 0.0), (0.0, 0.0)], 40, hex(0xffc94d));
    for k in 0..16 {
        let (a, w) = (k as f32 / 16.0 * TAU, 0.17);
        let at = |a: f32, r: f32| Vec3::new(a.cos() * r, 0.034, a.sin() * r);
        let tip = at(a, if k % 2 == 0 { 4.5 } else { 3.6 });
        quad(&mut g, [at(a + w, 2.4), tip, tip, at(a - w, 2.4)], if k % 2 == 0 { hex(0xff8a5c) } else { hex(0xffc94d) });
    }
    // Cuatro postes con farolillos de lado a lado, y flores al pie.
    let posts = [(-6.6f32, -3.4f32), (6.6, -3.4), (-8.6, 3.0), (8.6, 3.0)].map(|(x, z)| Vec3::new(x, 0.0, z));
    for (k, p) in posts.into_iter().enumerate() {
        g.tex(Tex::Masonry).lathe(p, &[(0.95, -0.3), (1.0, 0.5), (0.84, 0.52), (0.8, 0.4), (0.0, 0.46)], 18, STONE);
        g.tex(Tex::Wood).lathe(p, &[(0.09, 0.3), (0.07, 5.2), (0.0, 5.3)], 8, LIME);
        for i in 0..11 {
            let a = i as f32 * 2.4;
            let q = p + Vec3::new(a.cos(), 0.0, a.sin()) * 0.23 * (i as f32).sqrt();
            g.tex(Tex::Leaf).ellipsoid_res(q + Vec3::Y * 0.52, Vec3::new(0.24, 0.2, 0.24), hex(0x5aa845), 7, 5);
            g.tex(Tex::Plain).ellipsoid_res(q + Vec3::Y * 0.7, Vec3::splat(0.12), [hex(0xff6f91), hex(0xffd23f), Color::WHITE, hex(0xff8a3d)][(i + k) % 4], 7, 5);
        }
    }
    let top = |k: usize| posts[k] + Vec3::Y * 5.1;
    for (a, b) in [(0, 1), (0, 2), (1, 3)] {
        for i in 0..=14 {
            let t = i as f32 / 14.0;
            let at = |t: f32| top(a).lerp(top(b), t) - Vec3::Y * 3.2 * t * (1.0 - t);
            if i < 14 {
                let (p, q) = (at(t), at(t + 1.0 / 14.0));
                g.tex(Tex::Plain).slat_q((p + q) / 2.0, Quat::from_rotation_arc(Vec3::X, (q - p).normalize()), Vec3::new(p.distance(q) / 2.0, 0.015, 0.015), IRON);
            }
            g.tex(Tex::Dusk).ellipsoid_res(at(t) - Vec3::Y * 0.16, Vec3::new(0.12, 0.15, 0.12), [WARM, hex(0xff9f8a), hex(0x9fe8ff)][i % 3], 8, 6);
        }
    }
    kids.push(kit.toy(g, Transform::from_translation(town::PLAZA)));
    for p in posts { glow(kit, kids, Transform::from_translation(town::PLAZA + p).with_scale(Vec3::new(1.5, 1.27, 1.5))) }
}

/// Muro del muelle con su albardilla y sus bolardos, del ángulo `a` al `b`.
fn wall(a: f32, b: f32, n: usize) -> Geo {
    let mut g = Geo::new();
    let on = |u: f32, d: f32, y: f32| quay(a + (b - a) * u, d) + Vec3::Y * y;
    // De arriba al agua: losa, canto y paramento.
    const LINE: [(f32, f32); 7] = [(1.7, 3.0), (1.6, 3.1), (-2.5, 3.1), (-2.62, 3.04), (-2.62, 2.72), (-2.4, 2.66), (-2.0, -3.4)];
    for (k, w) in LINE.windows(2).enumerate() {
        g.tex(if k < 2 { Tex::Tiles } else { Tex::Masonry });
        g.surface(n, 1, false, |u, v| { let p = w[1 - v as usize]; on(u, p.0, p.1) }, |_, _| if k < 4 { STONE } else { hex(0xd8c8ac) });
    }
    let posts = (n / 5).max(1);
    for i in 0..posts {
        let u = (i as f32 + 0.5) / posts as f32;
        g.tex(Tex::Metal).lathe(on(u, -1.9, 3.08), &[(0.17, 0.0), (0.12, 0.12), (0.12, 0.4), (0.2, 0.46), (0.2, 0.56), (0.0, 0.62)], 9, IRON);
    }
    g
}

/// Tablero de muelle entre dos puntos, a la altura `y`.
fn planks(g: &mut Geo, a: Vec2, b: Vec2, half: f32, y: f32) {
    let len = a.distance(b);
    let yaw = (b.x - a.x).atan2(b.y - a.y);
    let n = (len / 0.44) as usize;
    let mut m = Geo::new();
    for k in 0..n {
        let z = (k as f32 + 0.5) / n as f32 * len;
        cube(&mut m, Tex::Wood, [0.05 * (dice(k) - 0.5), 0.0, z], [half + 0.06 * dice(k + 7), 0.06, 0.195], mix(hex(0xb98d62), hex(0xdcb58a), dice(k + 31)));
    }
    for s in [-1.0, 1.0] {
        cube(&mut m, Tex::WetWood, [s * (half - 0.25), -0.22, len / 2.0], [0.12, 0.16, len / 2.0], hex(0x9a7450));
        let posts = (len / 5.0).ceil() as usize;
        for k in 0..=posts {
            let z = k as f32 / posts as f32 * (len - 0.6) + 0.3;
            m.tex(Tex::WetWood).lathe(Vec3::new(s * (half + 0.05), -7.0, z), &[(0.19, 0.0), (0.17, 7.7), (0.12, 7.8), (0.0, 7.8)], 8, hex(0xa07a55));
        }
    }
    g.append(&m, Transform::from_xyz(a.x, y, a.y).with_rotation(Quat::from_rotation_y(yaw)));
}

fn pier(kit: &mut Kit, kids: &mut Kids) {
    let (at, yaw) = shore(PIER.0, -1.6);
    let mut g = Geo::new();
    let on = |x: f32, z: f32| Vec2::new(x, z);
    planks(&mut g, on(0.0, 0.0), on(0.0, PIER.1), 1.9, 2.75);
    planks(&mut g, on(-9.0, PIER.1 - 1.9), on(9.0, PIER.1 - 1.9), 1.9, 2.76);
    // Pantalanes bajos para subir a los barcos.
    for (z, s) in [(15.0, 1.0f32), (15.0, -1.0), (31.0, 1.0), (31.0, -1.0)] {
        planks(&mut g, on(s * 2.0, z), on(s * 11.0, z), 0.9, 1.1);
        for k in 0..4 {
            cube(&mut g, Tex::Wood, [s * (2.2 + 0.32 * k as f32), 2.4 - 0.38 * k as f32, z], [0.17, 0.05, 0.75], TIMBER);
        }
    }
    let place = Transform::from_xyz(at.x, 0.0, at.y).with_rotation(Quat::from_rotation_y(yaw));
    // Caseta del embarcadero, al final.
    let hut = kiosk(hex(0x3f9aa8), Tex::Roof);
    g.append(&hut, put(-6.2, 2.8, PIER.1 - 2.0, 0.0, 0.8));
    kids.push(kit.toy(g, place));
    for (x, z) in [(1.7, 8.0), (-1.7, 24.0), (1.7, 40.0), (8.4, PIER.1 - 3.4)] {
        let p = place.transform_point(Vec3::new(x, 2.8, z));
        set(kit, kids, "farola", 0, 0.0, 420.0, Transform::from_translation(p).with_scale(Vec3::splat(0.8)), lamp_post);
    }
    let boats = [(7.0, 11.6, 0, 1.0), (7.4, 18.2, 3, 0.9), (-7.0, 11.8, 4, 0.9), (-7.2, 18.4, 1, 0.85), (7.0, 27.4, 5, 0.9), (-7.0, 27.4, 2, 1.0), (-7.4, 34.8, 3, 0.9), (7.2, 34.8, 4, 1.0)];
    for (k, (x, z, kind, s)) in boats.into_iter().enumerate() {
        let p = place.transform_point(Vec3::new(x, 0.0, z));
        boat(kit, kids, kind, put(p.x, 0.0, p.z, yaw + PI / 2.0 * x.signum(), s), k as f32);
    }
}

/// Barco amarrado o fondeado: 0 a 2, veleros; 3 a 5, barcas de remo.
pub(super) fn boat(kit: &mut Kit, kids: &mut Kids, kind: usize, at: Transform, phase: f32) {
    let e = set(kit, kids, "barco", kind, 0.0, 1300.0, at, || if kind < 3 { sailboat([hex(0xffffff), hex(0xffb347), hex(0xff6f61)][kind], kind == 0) } else { rowboat([hex(0x3f9aa8), hex(0xe4574a), hex(0xf6c445)][kind - 3]) });
    kit.commands.entity(e).insert(Afloat { base: at, phase });
}

/// Casco de `len` por `beam`, con la proa a −Z y la línea de flotación en y = 0.
pub(super) fn hull(g: &mut Geo, len: f32, beam: f32, deep: f32, c: Color, stripe: Color) {
    let wide = |v: f32| beam / 2.0 * (1.0 - (1.0 - v).powf(2.4)).max(0.0) * (1.0 - 0.28 * v.powi(4));
    let sheer = |v: f32| deep * (0.62 + 0.42 * (1.0 - v).powi(2));
    g.tex(Tex::Wood);
    for inside in [false, true] {
        let k = if inside { 0.9 } else { 1.0 };
        g.surface(12, 14, false, |u, v| {
            let a = if inside { u } else { 1.0 - u } * PI;
            let y = -a.sin().max(0.0).powf(0.7) * (sheer(v) + deep * 0.45) * k + sheer(v);
            Vec3::new(a.cos() * wide(v) * k, y, (v - 0.5) * len * if inside { 0.97 } else { 1.0 })
        }, |p, _| if inside { lighten(TIMBER, 0.15) } else if p.y > deep * 0.3 { stripe } else { c });
    }
    // Espejo de popa y regala.
    let rim: Vec<Vec3> = (0..=12).map(|k| { let a = PI + k as f32 / 12.0 * PI; Vec3::new(a.cos() * wide(1.0), a.sin().abs().powf(0.7) * -(sheer(1.0) + deep * 0.45) + sheer(1.0), len / 2.0) }).collect();
    g.fan(Vec3::new(0.0, sheer(1.0) * 0.4, len / 2.0), &rim, |_| Vec3::Z, c);
    for s in [-1.0, 1.0] {
        let line: Vec<Vec3> = (0..=10).map(|k| { let v = k as f32 / 10.0; Vec3::new(s * wide(v), sheer(v) + 0.02, (v - 0.5) * len) }).collect();
        g.tex(Tex::Wood).tube(&line, 0.05, lighten(TIMBER, 0.2));
    }
}

/// Vela triangular con panza, por las dos caras.
fn sail(g: &mut Geo, tack: Vec3, head: Vec3, clew: Vec3, belly: f32, c: Color, band: Color) {
    g.tex(Tex::Linen);
    for side in [1.0f32, -1.0] {
        g.surface(6, 10, false, |u, v| {
            let u = if side > 0.0 { u } else { 1.0 - u };
            let p = tack.lerp(clew, u).lerp(head, v);
            p + Vec3::X * (belly * (u * PI).sin() * (1.0 - v) * (v * 2.5 + 0.3).min(1.0) + side * 0.012)
        }, |p, _| if ((p.y - tack.y) / 1.3).floor() as i32 % 3 == 1 { band } else { c });
    }
}

fn sailboat(c: Color, rigged: bool) -> Geo {
    let mut g = Geo::new();
    hull(&mut g, 7.4, 2.5, 0.85, hex(0xfffaf0), if rigged { hex(0x2f7fc4) } else { c });
    cube(&mut g, Tex::Wood, [0.0, 0.42, -0.6], [0.98, 0.04, 2.5], TIMBER);
    g.tex(Tex::Plain).rounded_box(Vec3::new(0.0, 0.78, -1.0), Vec3::new(0.7, 0.32, 1.2), 0.14, LIME);
    g.tex(Tex::Window);
    for s in [-1.0, 1.0] { g.block(Vec3::new(s * 0.69, 0.84, -1.0), Vec3::new(0.03, 0.1, 0.7), WARM); }
    g.tex(Tex::Metal).lathe(Vec3::new(0.0, 0.4, -0.9), &[(0.07, 0.0), (0.05, 8.2), (0.0, 8.25)], 8, hex(0xe9e4da));
    g.tube(&[Vec3::new(0.0, 1.55, -0.85), Vec3::new(0.0, 1.5, 2.9)], 0.05, hex(0xe9e4da));
    let band = if rigged { hex(0xffd23f) } else { darken(c, 0.12) };
    sail(&mut g, Vec3::new(0.0, 1.65, -0.78), Vec3::new(0.0, 8.3, -0.86), Vec3::new(0.0, 1.62, 2.8), 0.5, c, band);
    sail(&mut g, Vec3::new(0.0, 1.0, -3.6), Vec3::new(0.0, 7.4, -1.0), Vec3::new(0.0, 1.5, -1.15), 0.4, if rigged { hex(0xff7a59) } else { LIME }, if rigged { hex(0xff7a59) } else { LIME });
    g
}

fn rowboat(c: Color) -> Geo {
    let mut g = Geo::new();
    hull(&mut g, 4.4, 1.6, 0.55, LIME, c);
    for z in [-0.7, 0.6] { cube(&mut g, Tex::Wood, [0.0, 0.26, z], [0.68, 0.04, 0.17], TIMBER); }
    g.tex(Tex::Wood);
    for s in [-1.0, 1.0] {
        g.tube(&[Vec3::new(s * 0.45, 0.42, -1.2), Vec3::new(s * 0.5, 0.44, 1.5)], 0.035, TIMBER);
        g.block(Vec3::new(s * 0.45, 0.42, -1.5), Vec3::new(0.1, 0.02, 0.32), c);
    }
    g
}

/// Quiosco de playa de 4 × 3 con mostrador y tejado, de cara a +Z.
pub(super) fn kiosk(c: Color, top: Tex) -> Geo {
    let mut g = Geo::new();
    cube(&mut g, Tex::Wood, [0.0, 0.55, 0.0], [2.0, 0.6, 1.4], c);
    cube(&mut g, Tex::Wood, [0.0, 1.2, 0.25], [2.2, 0.07, 1.55], lighten(TIMBER, 0.1));
    cube(&mut g, Tex::Wood, [0.0, 1.9, -1.3], [2.0, 0.75, 0.08], c);
    for (x, z) in [(-1.9, -1.3), (1.9, -1.3), (-1.9, 1.3), (1.9, 1.3)] { cube(&mut g, Tex::Wood, [x, 1.4, z], [0.08, 1.4, 0.08], TIMBER); }
    // Estantes con botellas y vasos.
    for i in 0..9 { g.tex(Tex::Plain).lathe(Vec3::new(-1.6 + 0.4 * i as f32, 1.75, -1.1), &[(0.07, 0.0), (0.07, 0.22), (0.03, 0.32), (0.0, 0.32)], 7, [hex(0xff6f61), hex(0xffd23f), hex(0x35c065), hex(0x2f9bff)][i % 4]); }
    cube(&mut g, Tex::Wood, [0.0, 1.72, -1.1], [1.9, 0.03, 0.16], TIMBER);
    let roof = if top == Tex::Roof { CLAY } else { hex(0xf0cf8a) };
    g.append(Geo::new().tex(top).lathe(Vec3::ZERO, &[(1.42, -0.12), (1.44, 0.0), (0.75, 0.62), (0.08, 1.05), (0.0, 1.05)], if top == Tex::Roof { 4 } else { 14 }, roof), Transform::from_xyz(0.0, 2.85, 0.0).with_scale(Vec3::new(2.15, 1.35, 1.65)).with_rotation(Quat::from_rotation_y(if top == Tex::Roof { PI / 4.0 } else { 0.0 })));
    for x in [-1.3, 0.0, 1.3] { g.tex(Tex::Dusk).ball(Vec3::new(x, 2.45, 1.45), 0.13, WARM); }
    for x in [-1.2, 0.0, 1.2] {
        g.tex(Tex::Wood).lathe(Vec3::new(x, 0.0, 2.45), &[(0.22, 0.0), (0.05, 0.08), (0.05, 0.72), (0.24, 0.76), (0.24, 0.84), (0.0, 0.85)], 9, c);
    }
    g
}

// ---------------------------------------------------------------- Puentes

/// Hasta dónde vuela el tablero a cada lado del centro del gran puente.
fn span() -> f32 {
    let r = road();
    (1..200).map(|k| k as f32 * 2.0).find(|s| [*s, -*s].iter().all(|s| { let p = r.at(*s).pos; height(p.x, p.z) > p.y - 1.2 })).unwrap_or(150.0)
}

/// Pilares del gran puente, a esta distancia del centro.
pub(super) const TOWERS: f32 = 78.0;
const RISE: f32 = 34.0;

fn bridge(kit: &mut Kit, kids: &mut Kids) {
    let r = road();
    let end = span() + 6.0;
    let white = hex(0xfff7ea);
    let coral = hex(0xff7f66);
    let mut deck = Geo::new();
    let n = (end * 2.0 / 4.0) as usize;
    let on = |u: f32, side: f32, y: f32| { let s = r.at((u * 2.0 - 1.0) * end); s.beside(side * (s.half + 1.5)) + Vec3::Y * y };
    // Tablero: aceras, cantos y panza.
    let line = [(-0.0, -0.05), (1.0, -0.05), (1.0, 0.16), (1.06, 0.16), (1.06, -0.75), (0.7, -1.5), (-0.7, -1.5), (-1.06, -0.75), (-1.06, 0.16), (-1.0, 0.16), (-1.0, -0.05), (0.0, -0.05)];
    for w in line.windows(2) {
        deck.tex(Tex::Plain).surface(1, n, false, |u, v| { let p = w[u as usize]; on(1.0 - v, p.0, p.1) }, |_, _| white);
    }
    kids.push(kit.toy(deck, Transform::IDENTITY));
    let mut rail = Geo::new();
    rail.tex(Tex::Metal);
    for side in [-1.0f32, 1.0] {
        for y in [0.62, 1.1] {
            for f in [0.0, 1.0] {
                rail.surface(n, 1, false, |u, v| on(if f > 0.0 { u } else { 1.0 - u }, side * 1.03, y + 0.09 * v), |_, _| coral);
            }
        }
        for k in 0..n {
            let p = on((k as f32 + 0.5) / n as f32, side * 1.03, 0.65);
            rail.slat(p, Vec3::new(0.05, 0.5, 0.05), white);
        }
    }
    // Cables: parábola en el centro y tirantes rectos hasta los estribos.
    let sag = |s: f32| {
        let k = s.abs() / TOWERS;
        if k <= 1.0 { 3.2 + (RISE - 3.2) * k * k } else { RISE + (1.0 - RISE) * ((s.abs() - TOWERS) / (end - 4.0 - TOWERS)).min(1.0) }
    };
    for side in [-1.0f32, 1.0] {
        let cable = |s: f32| { let p = r.at(s); p.beside(side * (p.half + 2.1)) + Vec3::Y * sag(s) };
        let pts: Vec<Vec3> = (0..=80).map(|k| cable((k as f32 / 40.0 - 1.0) * (end - 4.0))).collect();
        rail.tex(Tex::Metal).surface(6, 80, true, |u, v| {
            let k = (v * 80.0).round() as usize;
            let dir = (pts[(k + 1).min(80)] - pts[k.saturating_sub(1)]).normalize();
            let across = dir.cross(Vec3::Y).normalize();
            let a = u * TAU;
            pts[k] + (across * a.cos() + across.cross(dir) * a.sin()) * 0.24
        }, |_, _| white);
        let m = ((end - 8.0) * 2.0 / 6.5) as usize;
        for k in 0..=m {
            let s = (k as f32 / m as f32 * 2.0 - 1.0) * (end - 8.0);
            let (top, foot) = (cable(s), { let p = r.at(s); p.beside(side * (p.half + 1.8)) });
            if top.y - foot.y > 1.5 {
                rail.slat((top + foot) / 2.0, Vec3::new(0.055, (top.y - foot.y) / 2.0, 0.055), hex(0xe9e4da));
            }
        }
    }
    kids.push(kit.toy(rail, Transform::IDENTITY));
    for s in [-TOWERS, TOWERS] {
        let spot = r.at(s);
        let mut t = Geo::new();
        for side in [-1.0f32, 1.0] {
            let x = side * (spot.half + 2.4);
            let foot = -16.0 - spot.pos.y;
            t.tex(Tex::Plain);
            t.append(Geo::new().tex(Tex::Plain).lathe(Vec3::ZERO, &[(1.9, foot), (1.75, -2.0), (1.35, RISE - 1.0), (1.5, RISE - 0.8), (1.5, RISE + 0.6), (0.9, RISE + 1.6), (0.0, RISE + 2.6)], 4, white), Transform::from_xyz(x, 0.0, 0.0).with_rotation(Quat::from_rotation_y(PI / 4.0)));
            cube(&mut t, Tex::Masonry, [x, 2.0 - spot.pos.y, 0.0], [2.6, 3.0, 3.4], STONE);
            t.tex(Tex::Dusk).ball(Vec3::new(x, RISE + 2.9, 0.0), 0.5, hex(0xff5a48));
        }
        for (y, h) in [(-2.6, 0.9), (13.0, 0.8), (RISE - 3.0, 1.0)] {
            cube(&mut t, Tex::Plain, [0.0, y, 0.0], [spot.half + 1.8, h, 0.85], coral);
        }
        kids.push(kit.toy(t, spot.transform()));
    }
    // Machones de los viaductos de acceso, y farolas.
    let mut s = TOWERS + 26.0;
    while s < end - 8.0 {
        for s in [-s, s] {
            let spot = r.at(s);
            let deep = height(spot.pos.x, spot.pos.z).min(0.0) - 2.0 - spot.pos.y;
            let mut p = Geo::new();
            cube(&mut p, Tex::Plain, [0.0, (deep - 1.4) / 2.0, 0.0], [spot.half * 0.8, (-1.4 - deep) / 2.0, 1.0], white);
            kids.push(kit.toy(p, spot.transform()));
        }
        s += 26.0;
    }
    let m = (end / 13.0) as i32;
    for k in -m..=m {
        let spot = r.at(k as f32 * 13.0 + 6.5);
        let p = spot.beside(if k % 2 == 0 { 1.0 } else { -1.0 } * (spot.half + 1.0));
        set(kit, kids, "farola", 0, 0.0, 420.0, Transform::from_translation(p), lamp_post);
    }
}

/// Puente de piedra donde la carretera cruza el río: tajamares, pretil y arcos.
fn brook_bridge(kit: &mut Kit, kids: &mut Kids) {
    let (road, river): (&Curve, &Curve) = (road(), river());
    let s = town::crossing();
    let spot = road.at(s);
    let water = river.at(river.nearest(spot.pos).0);
    let mut g = Geo::new();
    let reach = water.half + 7.0;
    let half = spot.half + 0.9;
    let drop = spot.pos.y - water.pos.y;
    // Bóveda y tímpanos, con un arco rebajado.
    let arch = |x: f32| (drop - 0.8) * (1.0 - (x / (reach - 3.0)).clamp(-1.0, 1.0).powi(2)).max(0.0).sqrt() - drop - 0.2;
    let n = 24;
    let on = |u: f32, side: f32, y: f32| { let p = road.at(s + (u * 2.0 - 1.0) * reach); p.beside(side) + Vec3::Y * (spot.pos.y - p.pos.y + y) };
    for side in [-1.0f32, 1.0] {
        g.tex(Tex::Masonry).surface(n, 1, false, |u, v| {
            let u = if side > 0.0 { u } else { 1.0 - u };
            on(u, side * half, if v < 0.5 { arch((u * 2.0 - 1.0) * reach).min(-0.4) - if u <= 0.01 || u >= 0.99 { 4.0 } else { 0.0 } } else { 0.0 })
        }, |_, _| STONE);
        // Pretil de sillares.
        for (d, y0, y1) in [(0.0f32, 0.0f32, 0.85f32), (0.42, 0.0, 0.85)] {
            let out = (d < 0.1) == (side > 0.0);
            g.surface(n, 1, false, |u, v| on(if out { u } else { 1.0 - u }, side * (half - d), y0 + (y1 - y0) * v), |_, _| STONE);
        }
        g.surface(n, 1, false, |u, v| on(u, side * half - 0.42 * if side > 0.0 { 1.0 - v } else { -v }, 0.86), |_, _| lighten(STONE, 0.3));
    }
    g.tex(Tex::Masonry).surface(1, n, false, |u, v| on(v, (u * 2.0 - 1.0) * half, arch((v * 2.0 - 1.0) * reach).min(-0.4)), |_, _| darken(STONE, 0.2));
    g.tex(Tex::Concrete).surface(1, n, false, |u, v| on(1.0 - v, (u * 2.0 - 1.0) * half, -0.03), |_, _| STONE);
    kids.push(kit.toy(g, Transform::IDENTITY));
}

// ---------------------------------------------------------------- Faro

fn lighthouse(kit: &mut Kit, kids: &mut Kids) {
    let mut g = Geo::new();
    let r = |y: f32| 4.0 - 1.5 * (y / 24.0).powf(0.8);
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(5.4, -2.0), (5.2, 0.7), (4.7, 0.8), (4.6, 1.3), (r(1.3), 1.4)], 28, STONE);
    for k in 0..6 {
        let (a, b) = (1.3 + 3.8 * k as f32, 5.1 + 3.8 * k as f32);
        g.tex(Tex::Concrete).lathe(Vec3::ZERO, &[(r(a), a), (r((a + b) / 2.0), (a + b) / 2.0), (r(b), b)], 28, if k % 2 == 0 { LIME } else { hex(0xf2694f) });
    }
    // Galería, linterna y cúpula.
    g.tex(Tex::Concrete).lathe(Vec3::ZERO, &[(2.5, 23.6), (3.6, 24.5), (3.7, 24.9), (3.6, 25.0), (0.0, 25.0)], 28, LIME);
    for k in 0..14 {
        let a = k as f32 / 14.0 * TAU;
        g.tex(Tex::Metal).block(Vec3::new(a.cos() * 3.45, 25.5, a.sin() * 3.45), Vec3::new(0.04, 0.55, 0.04), IRON);
    }
    for y in [25.55, 26.05] { g.torus(Vec3::Y * y, 3.45, 0.05, IRON); }
    g.tex(Tex::Window).lathe(Vec3::ZERO, &[(1.75, 25.4), (1.75, 28.0)], 10, hex(0xfff0c0));
    g.tex(Tex::Concrete).lathe(Vec3::ZERO, &[(1.95, 25.0), (1.95, 25.4), (1.7, 25.4)], 20, LIME);
    for k in 0..10 {
        let a = k as f32 / 10.0 * TAU;
        g.tex(Tex::Metal).block_q(Vec3::new(a.cos() * 1.78, 26.7, a.sin() * 1.78), Quat::from_rotation_y(-a), Vec3::new(0.06, 1.3, 0.06), IRON);
    }
    g.tex(Tex::Metal).lathe(Vec3::ZERO, &[(2.2, 27.95), (2.15, 28.15), (1.5, 29.1), (0.4, 29.8), (0.12, 30.0), (0.1, 31.4), (0.0, 31.5)], 20, hex(0xf2694f));
    // Puerta y ventanucos en espiral.
    for k in 0..5 {
        let y = 5.0 + k as f32 * 4.1;
        let q = Quat::from_rotation_y(k as f32 * 1.4 + 0.5);
        g.tex(Tex::Masonry).block_q(q * Vec3::new(0.0, y, r(y) - 0.02), q, Vec3::new(0.48, 0.8, 0.12), STONE);
        g.tex(Tex::Window).block_q(q * Vec3::new(0.0, y, r(y) + 0.08), q, Vec3::new(0.32, 0.62, 0.06), WARM);
    }
    cube(&mut g, Tex::Masonry, [0.0, 2.0, 4.0], [1.1, 1.9, 0.9], STONE);
    cube(&mut g, Tex::Wood, [0.0, 1.8, 4.92], [0.7, 1.45, 0.06], hex(0x3f9aa8));
    let door = Quat::from_rotation_y(-PI * 0.55);
    kids.push(kit.toy(g, Transform::from_translation(LIGHTHOUSE).with_rotation(door)));
    super::life::beam(kit, kids, LIGHTHOUSE + Vec3::Y * 26.7);
    // La casa del farero, y la tapia que evita sustos.
    let at = put(LIGHTHOUSE.x - 9.5, LIGHTHOUSE.y, LIGHTHOUSE.z - 7.5, -1.2, 0.85);
    set(kit, kids, "casa", 1, 0.0, 120.0, at, || house(1));
    set(kit, kids, "casa lejos", 1, 120.0, 1e5, at, || house_far(1));
    let mut w = Geo::new();
    w.tex(Tex::Masonry);
    for k in 0..20 {
        let a = -1.9 + k as f32 * 0.19;
        let p = LIGHTHOUSE + Vec3::new(a.cos() * 13.0, 0.0, a.sin() * 13.0);
        w.block_q(Vec3::new(p.x, height(p.x, p.z) + 0.2, p.z), Quat::from_rotation_y(-a), Vec3::new(0.3, 0.85, 1.32), LIME);
    }
    kids.push(kit.toy(w, Transform::IDENTITY));
}

// ---------------------------------------------------------------- Ruinas

const MARBLE: Color = hex(0xf6ead2);

/// Columna acanalada rota a la altura `h`; entera, con capitel.
fn pillar(h: f32, whole: bool, seed: usize) -> Geo {
    let mut g = Geo::new();
    let r = 0.62;
    cube(&mut g, Tex::Masonry, [0.0, -0.6, 0.0], [r * 1.5, 0.9, r * 1.5], MARBLE);
    g.tex(Tex::Concrete).surface(20, 7, true, |u, v| {
        let a = -u * TAU;
        let rr = r * (1.0 - 0.14 * v) * if (u * 20.0).round() as i32 % 2 == 0 { 1.0 } else { 0.9 };
        let jag = if whole { 0.0 } else { v * 0.5 * ((a * 2.0 + seed as f32).sin() + 0.6 * (a * 5.0).sin()) };
        Vec3::new(a.cos() * rr, 0.3 + v * h + jag, a.sin() * rr)
    }, |_, _| MARBLE);
    if whole {
        g.tex(Tex::Masonry).lathe(Vec3::Y * (h + 0.3), &[(r * 0.86, 0.0), (r * 1.3, 0.3), (r * 1.3, 0.36), (0.0, 0.36)], 16, MARBLE);
        cube(&mut g, Tex::Masonry, [0.0, h + 0.78, 0.0], [r * 1.4, 0.15, r * 1.4], MARBLE);
    } else {
        g.tex(Tex::Masonry).lathe(Vec3::Y * (h - 0.2), &[(r * 0.86, 0.0), (0.0, 0.6)], 12, darken(MARBLE, 0.15));
    }
    // Hiedra.
    for k in 0..(4 + seed % 4) {
        let a = dice(seed * 9 + k) * TAU;
        g.tex(Tex::Leaf).ellipsoid_res(Vec3::new(a.cos() * r, 0.2 + dice(seed + k * 5) * h * 0.55, a.sin() * r), Vec3::new(0.3, 0.42, 0.3), hex(0x5f9a48), 7, 5);
    }
    g
}

fn ruins(kit: &mut Kit, kids: &mut Kids) {
    let mut column = |kit: &mut Kit, p: Vec2, y: Option<f32>, k: usize| {
        let whole = k % 3 != 1;
        let at = put(p.x, y.unwrap_or(height(p.x, p.y)), p.y, k as f32 * 1.7, 1.0);
        set(kit, kids, "columna", k % 6, 0.0, 700.0, at, || pillar(if whole { 5.2 } else { 1.6 + (k % 6) as f32 * 0.5 }, whole, k % 6));
    };
    // Avenida de columnas de la playa a la explanada del arco.
    for k in 0..7 {
        let p = Vec2::new(-196.0, 344.0).lerp(Vec2::new(-256.0, 369.0), k as f32 / 6.0);
        let side = Vec2::new(0.385, -0.923) * 4.6;
        column(kit, p + side, None, k);
        column(kit, p - side, None, k * 2 + 1);
    }
    // Dos hileras a los lados del campo de tiro.
    let v = super::venue(crate::catalog::Sport::Archery);
    for k in 0..6 {
        for s in [-1.0, 1.0] {
            let p = v.transform().transform_point(Vec3::new(s * 20.5, 0.0, 4.0 - 16.0 * k as f32));
            column(kit, p.xz(), None, k * 5 + (s > 0.0) as usize * 2);
        }
    }
    let v = super::venue(crate::catalog::Sport::Fencing);
    for k in 0..11 {
        let a = (k as f32 + 0.5) / 12.0 * TAU + v.yaw + 0.26;
        let p = v.at.xz() + Vec2::from_angle(-a - PI / 2.0) * 12.6;
        if k != 0 { column(kit, p, Some(0.75), k * 2 + 1 + (k % 4)) }
    }
    kids.push(kit.toy(platform(), Transform::from_translation(v.at).with_rotation(Quat::from_rotation_y(v.yaw))));
    // Pasarela de losas hasta la playa.
    let mut g = Geo::new();
    let to = Vec2::new(-186.0, 340.0);
    for k in 0..5 {
        let p = v.at.xz().lerp(to, 0.52 + k as f32 * 0.115);
        g.tex(Tex::Masonry).stone(Vec3::new(p.x, 0.0, p.y), Quat::from_rotation_y(0.2 * k as f32), Vec3::new(1.5, 0.85 - 0.02 * k as f32, 1.3), 0.12, MARBLE);
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
}

/// Plataforma redonda sobre el agua, con la cara de arriba en y = 0 y tres gradas.
fn platform() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(14.2, -8.0), (14.2, -0.62), (14.0, -0.55), (12.2, -0.55), (12.2, -0.55), (11.4, -0.54), (11.4, -0.3), (11.2, -0.27), (10.9, -0.27), (10.9, -0.04), (10.8, 0.0), (10.2, 0.0)], 56, MARBLE);
    // Suelo de losas en rueda: tres anillos de dos tonos.
    for (k, (a, b)) in [(10.2, 7.4), (7.4, 4.2), (4.2, 0.0)].into_iter().enumerate() {
        g.tex(Tex::Tiles).lathe(Vec3::ZERO, &[(a, 0.0), (b, 0.0)], 56, [hex(0xf3e2c4), hex(0xe8c9a0), hex(0xf3e2c4)][k]);
    }
    g.tex(Tex::Plain).lathe(Vec3::ZERO, &[(7.6, 0.0), (7.55, 0.012), (7.25, 0.012), (7.2, 0.0)], 56, hex(0x3f9aa8));
    g
}

/// Lo que está plantado en el agua, para la espuma.
pub(super) fn posts() -> Vec<(Vec2, f32)> {
    let mut v = vec![];
    let f = super::venue(crate::catalog::Sport::Fencing).at.xz();
    v.push((f, 14.2));
    for s in [-TOWERS, TOWERS] {
        let spot = road().at(s);
        for side in [-1.0, 1.0] {
            let p = spot.beside(side * (spot.half + 2.4)).xz();
            v.push((p, 3.2));
        }
    }
    let (at, yaw) = shore(PIER.0, -1.6);
    let q = Quat::from_rotation_y(yaw);
    for k in 1..10 {
        for x in [-2.0, 2.0] {
            let p = q * Vec3::new(x, 0.0, k as f32 * 5.0);
            v.push((at + p.xz(), 0.2));
        }
    }
    v
}
