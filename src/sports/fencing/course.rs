//! Los tres recorridos del asalto, tendidos sobre la bahía: el Puente Roto, la rampa de la Torre del
//! Vigía y la escalinata del Templo de la Brisa. Y la tripulación que los defiende.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::onslaught::{Kind, LEVELS, SPAN, checkpoint};
use super::scene::{CORAL, MARBLE, TEAL};
use crate::avatar::{Anim, AvatarSpec};
use crate::decor::{bunting, column, dice, put};
use crate::gear;
use crate::geo::*;
use crate::island::{Curve, Spot};
use crate::kit::Kit;
use crate::play::fx;
use crate::play::movers::Sway;
use crate::props;
use crate::state::Daytime;
use crate::textures::Tex;

/// El mar, visto desde la plataforma.
pub const SEA: f32 = -1.30;
/// Metros de camino antes de la salida, para la cámara.
const LEAD_IN: f32 = 6.0;
const TOWER: Vec3 = Vec3::new(0.0, 0.0, -50.0);
/// Radio del eje de la rampa y del cuerpo de la torre.
const RAMP: f32 = 11.0;
const WALL: f32 = 8.35;

pub const NAMES: [&str; 3] = ["El Puente Roto", "La Torre del Vigía", "El Templo de la Brisa"];

pub struct Course {
    pub kind: usize,
    curve: Curve,
}

impl Course {
    pub fn new(kind: usize) -> Self {
        let p = |x: f32, y: f32, z: f32| (Vec3::new(x, y, z), 2.6);
        let control: Vec<(Vec3, f32)> = match kind {
            0 => vec![p(0.0, 0.0, -15.0), p(0.0, 0.1, -30.0), p(3.0, 0.9, -52.0), p(1.0, 1.7, -74.0), p(-4.0, 1.4, -96.0), p(-5.0, 0.9, -124.0)],
            1 => {
                let mut v = vec![p(RAMP, 0.0, -15.0), p(RAMP, 0.1, -28.0), p(RAMP, 0.4, -40.0)];
                v.extend((0..=16).map(|k| {
                    let a = k as f32 / 13.0 * TAU;
                    (TOWER + Vec3::new(a.cos() * RAMP, 0.9 + 0.62 * k as f32, -a.sin() * RAMP), 2.6)
                }));
                v
            }
            _ => vec![p(0.0, 0.0, -15.0), p(0.0, 0.2, -27.0), p(0.0, 1.5, -45.0), p(0.0, 2.5, -63.0), p(0.0, 3.9, -81.0), p(0.0, 5.0, -99.0), p(0.0, 5.2, -126.0)],
        };
        Self { kind: kind.min(2), curve: Curve::new(&control, false, 0.5) }
    }

    pub fn spot(&self, s: f32) -> Spot {
        self.curve.at(s + LEAD_IN)
    }

    /// A `side` metros a la derecha del eje, con los pies en el suelo.
    pub fn at(&self, s: f32, side: f32) -> Vec3 {
        self.spot(s).beside(side)
    }

    /// Giro de un avatar que mira hacia delante.
    pub fn yaw(&self, s: f32) -> f32 {
        let d = self.spot(s).dir;
        d.x.atan2(d.z)
    }

    /// Por dónde se cae al agua quien está a ese lado: en la torre, solo por fuera.
    pub fn plunge(&self, side: f32) -> f32 {
        if self.kind == 1 { 1.0 } else { side.signum() }
    }

    fn end(&self) -> f32 {
        self.curve.length() - LEAD_IN
    }

    /// ¿Pasa este metro por encima de otro del mismo camino?
    fn over_itself(&self, s: f32) -> bool {
        let p = self.at(s, 0.0);
        (0..(s - 10.0).max(0.0) as i32).any(|k| self.at(k as f32, 0.0).xz().distance(p.xz()) < 6.0)
    }

    /// ¿Hay pretil en este metro de este lado? Roto a trozos, y nunca donde acaba.
    fn rail(&self, m: usize, right: bool) -> bool {
        match self.kind {
            0 => dice(m / 2 * 2 + usize::from(right) * 977) > 0.42,
            1 => right && dice(m / 3 * 5 + 11) > 0.45,
            _ => false,
        }
    }
}

const STONE: Color = hex(0xe9d9b8);
const WARM: Color = hex(0xdcc39a);

/// Suelo de losas, costados en arco, pilares y pretil, por tramos para que se descarten de lejos.
fn deck(kit: &mut Kit, c: &Course, kids: &mut Vec<Entity>) {
    let end = c.end();
    let mut from = -LEAD_IN;
    let mut chunk = 0usize;
    while from < end - 0.1 {
        let to = (from + 18.0).min(end);
        let n = ((to - from) / 0.75).ceil() as usize;
        let mut g = Geo::new();
        let s = move |v: f32| from + (to - from) * v;
        // Cada franja de losas, un poco distinta.
        g.tex(Tex::Tiles).surface(4, n, false, |u, v| c.at(s(v), (u * 2.0 - 1.0) * (c.spot(s(v)).half - 0.24)), |p, _| {
            let k = ((p.z / 1.5).floor() as i32 * 7 + (p.x / 1.5).floor() as i32).rem_euclid(97) as usize;
            mix(STONE, MARBLE, dice(k * 3 + 1))
        });
        for side in [-1.0f32, 1.0] {
            g.surface(1, n, false, |u, v| c.at(s(v), side * c.spot(s(v)).half - side * 0.24 * if side > 0.0 { 1.0 - u } else { u }), |_, _| WARM);
        }
        // El arco de cada vano, entre pilar y pilar.
        let under = |s: f32| { let k = ((s + LEAD_IN) / SPAN).fract() * 2.0 - 1.0; 0.55 + 1.7 * k.abs().powf(2.6) };
        for side in [1.0f32, -1.0] {
            g.tex(Tex::Masonry).surface(n * 2, 3, false, |u, v| {
                let s = s(if side > 0.0 { u } else { 1.0 - u });
                let p = c.at(s, side * c.spot(s).half);
                p - Vec3::Y * under(s) * (1.0 - v)
            }, |_, _| WARM);
        }
        // Por debajo, para quien mire desde la rampa de arriba.
        g.surface(2, n, false, |u, v| {
            let q = s(1.0 - v);
            c.at(q, (u * 2.0 - 1.0) * c.spot(q).half) - Vec3::Y * under(q)
        }, |_, _| darken(WARM, 0.25));
        let first = from.ceil() as i32;
        for m in first..to.ceil() as i32 {
            for right in [true, false] {
                if m < -5 || !c.rail((m + 6) as usize, right) { continue }
                let spot = c.spot(m as f32 + 0.5);
                let p = spot.beside(if right { spot.half - 0.16 } else { 0.16 - spot.half });
                let q = Quat::from_rotation_y((-spot.dir.x).atan2(-spot.dir.z));
                let h = 0.26 + 0.05 * dice((m + 46) as usize);
                g.tex(Tex::Masonry).stone(p + Vec3::Y * h, q, Vec3::new(0.15, h, 0.49), 0.05, MARBLE).stone(p + Vec3::Y * (h * 2.0 + 0.04), q, Vec3::new(0.21, 0.05, 0.50), 0.03, STONE);
            }
        }
        // Pilares donde los arcos se juntan.
        let mut pier = (from / SPAN).ceil() * SPAN - LEAD_IN;
        while pier < to {
            if pier >= from {
                let p = c.at(pier, 0.0);
                let q = Quat::from_rotation_y(c.yaw(pier));
                if c.over_itself(pier) {
                    // Aquí la rampa pasa por encima de sí misma: una ménsula, y nada que baje hasta el agua.
                    g.tex(Tex::Masonry).stone(Vec3::new(p.x, p.y - 2.3, p.z), q, Vec3::new(2.3, 0.45, 0.75), 0.12, WARM);
                    pier += SPAN;
                    continue;
                }
                g.tex(Tex::Masonry).stone(Vec3::new(p.x, (p.y - 1.9 + SEA - 7.0) / 2.0, p.z), q, Vec3::new(2.3, (p.y - 1.9 - SEA + 7.0) / 2.0, 0.75), 0.12, WARM).stone(Vec3::new(p.x, SEA + 0.10, p.z), q, Vec3::new(2.65, 0.35, 1.10), 0.12, STONE);
            }
            pier += SPAN;
        }
        kids.push(kit.toy(g, Transform::IDENTITY));
        (from, chunk) = (to, chunk + 1);
    }
}

/// Arco de entrada a un tramo con punto de control: dos columnas, dintel y paño.
fn gate(c: Color) -> Geo {
    let mut g = Geo::new();
    for s in [-1.0f32, 1.0] {
        g.append(&column(3.6, 0.26, MARBLE), Transform::from_xyz(s * 2.95, -0.3, 0.0));
        g.tex(Tex::Masonry).stone(Vec3::new(s * 2.95, -0.55, 0.0), Quat::IDENTITY, Vec3::new(0.50, 0.40, 0.50), 0.08, STONE);
    }
    g.tex(Tex::Masonry).stone(Vec3::Y * 3.75, Quat::IDENTITY, Vec3::new(3.55, 0.20, 0.42), 0.06, STONE).stone(Vec3::Y * 4.02, Quat::IDENTITY, Vec3::new(3.30, 0.10, 0.34), 0.04, MARBLE);
    for f in [1.0f32, -1.0] {
        g.tex(Tex::Cloth).surface(18, 5, false, move |u, v| {
            let x = (u * 2.0 - 1.0) * 2.55 * f;
            Vec3::new(x, 3.56 - (1.0 - v) * (0.42 + 0.14 * (x * 5.2).cos()), f * 0.012)
        }, move |p, _| if p.y < 3.56 - 0.78 * (0.42 + 0.14 * (p.x * 5.2).cos()) { MARBLE } else { c });
    }
    g
}

/// Farol de piedra en el borde.
fn lantern() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(0.24, -0.4), (0.24, 0.10), (0.12, 0.20), (0.10, 1.10), (0.22, 1.20), (0.22, 1.27), (0.0, 1.27)], 14, MARBLE);
    g.tex(Tex::Lamp).ellipsoid_res(Vec3::Y * 1.44, Vec3::new(0.15, 0.17, 0.15), hex(0xffe2a8), 14, 10);
    g.tex(Tex::Metal).lathe(Vec3::Y * 1.58, &[(0.20, 0.0), (0.05, 0.14), (0.0, 0.18)], 14, hex(0x3c4a52));
    g
}

pub fn build(kit: &mut Kit, c: &Course, day: Daytime, kids: &mut Vec<Entity>) {
    deck(kit, c, kids);
    for level in 1..=LEVELS {
        let s = (level - 1) as f32 * SPAN;
        let q = |s: f32| Quat::from_rotation_y((-c.spot(s).dir.x).atan2(-c.spot(s).dir.z));
        if checkpoint(level) {
            let color = if level == LEVELS { CORAL } else { TEAL };
            kids.push(kit.toy(gate(color), Transform::from_translation(c.at(s + 0.5, 0.0)).with_rotation(q(s + 0.5))));
        }
        for side in [-1.0f32, 1.0] {
            if c.kind == 1 && side < 0.0 { continue }
            let at = c.at(s + 7.2, side * 2.85);
            kids.push(kit.toy(lantern(), Transform::from_translation(at).with_rotation(q(s + 7.2))));
            if day != Daytime::Day && (side > 0.0) == level.is_multiple_of(2) || c.kind == 1 && day != Daytime::Day {
                kids.push(fx::lamp(kit, at + Vec3::Y * 1.9 - c.spot(s + 7.2).right() * side * 0.5, hex(0xffd49a), if day == Daytime::Night { 420_000.0 } else { 120_000.0 }, 13.0));
            }
        }
    }
    match c.kind {
        0 => bridge(kit, c, kids),
        1 => tower(kit, kids),
        _ => temple(kit, c, kids),
    }
}

fn bridge(kit: &mut Kit, c: &Course, kids: &mut Vec<Entity>) {
    // Columnas a los lados, enteras o rotas, con guirnaldas entre algunas y plantas al pie.
    for k in 0..11 {
        let s = 2.0 + k as f32 * 9.0;
        let mut g = Geo::new();
        let spot = c.spot(s);
        for side in [-1.0f32, 1.0] {
            let tall = dice(k * 3 + usize::from(side > 0.0)) > 0.45;
            let h = if tall { 3.4 } else { 1.0 + 1.1 * dice(k + 70) };
            let p = spot.beside(side * 3.15);
            g.tex(Tex::Masonry).stone(p - Vec3::Y * 0.75, Quat::from_rotation_y((-spot.dir.x).atan2(-spot.dir.z)), Vec3::new(0.62, 0.75, 0.62), 0.10, STONE);
            if tall { g.append(&column(h, 0.27, MARBLE), Transform::from_translation(p)); } else { g.tex(Tex::Masonry).lathe(p, &[(0.40, 0.0), (0.38, 0.16), (0.27, 0.24), (0.25, h), (0.12, h + 0.16), (0.0, h + 0.05)], 16, MARBLE); }
            g.append(&props::bush(hex(0x5f9a48), k as f32 + side), Transform::from_translation(p + spot.dir * 0.7 - Vec3::Y * 0.1).with_scale(Vec3::splat(0.34)));
        }
        if k % 3 == 1 { bunting(&mut g, spot.beside(-3.0) + Vec3::Y * 3.5, spot.beside(3.0) + Vec3::Y * 3.5, 0.5); }
        kids.push(kit.toy(g, Transform::IDENTITY));
    }
}

fn tower(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let top = 14.5;
    let mut g = Geo::new();
    g.tex(Tex::Masonry).lathe(TOWER, &[(WALL + 0.9, -9.0), (WALL + 0.8, -0.2), (WALL, 0.4), (WALL, 6.0), (WALL + 0.12, 6.1), (WALL + 0.12, 6.4), (WALL, 6.5), (WALL, top - 0.9), (WALL + 0.55, top - 0.3), (WALL + 0.55, top + 0.4), (WALL - 0.2, top + 0.4), (WALL - 0.2, top - 0.2), (0.0, top - 0.2)], 72, STONE);
    // Almenas y ventanas con su luz.
    for k in 0..20 {
        let a = k as f32 / 20.0 * TAU;
        let q = Quat::from_rotation_y(-a);
        g.stone(TOWER + q * Vec3::new(WALL + 0.2, top + 0.85, 0.0), q, Vec3::new(0.32, 0.48, 0.72), 0.07, MARBLE);
    }
    for k in 0..15 {
        let a = 0.25 + k as f32 / 15.0 * TAU;
        let q = Quat::from_rotation_y(-a);
        // Por encima de la rampa que pasa por ahí.
        let y = 0.9 + 0.62 * a.rem_euclid(TAU) / TAU * 13.0 + 2.5;
        let at = TOWER + q * Vec3::new(WALL + 0.02, y.min(top - 2.4), 0.0);
        g.tex(Tex::Masonry).stone(at, q, Vec3::new(0.12, 0.78, 0.50), 0.05, MARBLE);
        g.tex(if k % 3 == 0 { Tex::Window } else { Tex::Plain }).block_q(at + q * Vec3::X * 0.09, q, Vec3::new(0.05, 0.60, 0.32), if k % 3 == 0 { hex(0xffd98a) } else { hex(0x2f5561) });
        if k % 2 == 1 {
            // Pendones entre ventanas.
            let q = Quat::from_rotation_y(-(a + 0.21));
            g.tex(Tex::Cloth).block_q(TOWER + q * Vec3::new(WALL + 0.06, (y + 0.1).min(top - 2.4), 0.0), q, Vec3::new(0.03, 0.95, 0.42), if k % 4 == 1 { TEAL } else { CORAL });
        }
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
    // Tejado en punta y su bandera.
    let mut g = Geo::new();
    g.tex(Tex::Masonry).lathe(Vec3::ZERO, &[(4.2, 0.0), (4.2, 3.2), (4.5, 3.4)], 40, STONE);
    g.tex(Tex::Roof).lathe(Vec3::Y * 3.3, &[(5.2, 0.0), (4.9, 0.25), (2.4, 3.2), (0.0, 6.4)], 40, hex(0xd8684a));
    g.tex(Tex::Wood).capsule(Vec3::Y * 9.4, Vec3::Y * 12.2, 0.09, 0.06, hex(0x8a5f3c));
    kids.push(kit.toy(g, Transform::from_translation(TOWER + Vec3::Y * (top - 0.2))));
    let e = kit.toy(crate::decor::flag(CORAL, 2.4), Transform::from_translation(TOWER + Vec3::Y * (top + 11.0)).with_scale(Vec3::splat(1.3)));
    kit.commands.entity(e).insert(Sway { base: Quat::IDENTITY, axis: Vec3::Y, amp: 0.25, speed: 1.1, phase: 0.0 });
    kids.push(e);
}

fn temple(kit: &mut Kit, c: &Course, kids: &mut Vec<Entity>) {
    // Columnata a los dos lados, con su cornisa a trozos.
    for k in 0..12 {
        let s = k as f32 * 8.0;
        let mut g = Geo::new();
        for side in [-1.0f32, 1.0] {
            for j in 0..2 {
                let p = c.at(s + j as f32 * 4.0, side * 3.25);
                g.tex(Tex::Masonry).stone(p - Vec3::Y * 0.9, Quat::IDENTITY, Vec3::new(0.62, 0.9, 0.62), 0.08, STONE).append(&column(4.3, 0.33, MARBLE), Transform::from_translation(p));
            }
            if k > 0 && dice(k * 2 + usize::from(side > 0.0)) > 0.25 {
                let (a, b) = (c.at(s - 0.3, side * 3.25), c.at(s + 4.3, side * 3.25));
                let tilt = ((b.y - a.y) / 4.6).atan();
                g.tex(Tex::Masonry).stone((a + b) / 2.0 + Vec3::Y * 4.62, Quat::from_rotation_x(tilt), Vec3::new(0.48, 0.24, 2.6), 0.05, STONE).stone((a + b) / 2.0 + Vec3::Y * 4.93, Quat::from_rotation_x(tilt), Vec3::new(0.58, 0.08, 2.65), 0.03, MARBLE);
            }
        }
        // Escalones marcados en cada rampa.
        for j in 0..5 {
            let p = c.at(s + 4.6 + j as f32 * 0.55, 0.0);
            g.tex(Tex::Plain).block(p + Vec3::Y * 0.012, Vec3::new(2.35, 0.012, 0.05), WARM);
        }
        kids.push(kit.toy(g, Transform::IDENTITY));
    }
    // Al fondo, el molinillo dorado de la Brisa sobre su altar.
    let p = c.at(97.0, 0.0);
    let mut g = Geo::new();
    g.tex(Tex::Masonry).stone(Vec3::Y * 0.3, Quat::IDENTITY, Vec3::new(2.4, 0.3, 1.3), 0.06, STONE).stone(Vec3::Y * 0.85, Quat::IDENTITY, Vec3::new(1.6, 0.3, 0.9), 0.06, MARBLE).append(&column(2.4, 0.34, MARBLE), Transform::from_xyz(0.0, 1.1, 0.0));
    kids.push(kit.toy(g, Transform::from_translation(p)));
    let mut g = Geo::new();
    for k in 0..8 {
        let q = Quat::from_rotation_z(k as f32 / 8.0 * TAU);
        g.tex(Tex::Metal).block_q(q * Vec3::Y * 1.05, q * Quat::from_rotation_y(0.5), Vec3::new(0.30, 0.75, 0.04), hex(0xf4b63f));
    }
    g.ball(Vec3::ZERO, 0.32, hex(0xffd874)).torus_oriented(Vec3::ZERO, Quat::from_rotation_x(FRAC_PI_2), 1.85, 0.07, hex(0xe09a2c));
    let e = kit.toy(g, Transform::from_translation(p + Vec3::new(0.0, 5.2, 0.45)));
    kit.commands.entity(e).insert(crate::play::movers::Spin(Vec3::Z * 0.6));
    kids.push(e);
}

/// Un trozo de recorrido para la foto de la tarjeta.
pub fn poster_set(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let mut g = Geo::new();
    g.tex(Tex::Tiles).block(Vec3::new(0.0, -0.2, -3.0), Vec3::new(2.6, 0.2, 7.0), STONE);
    for (k, z) in [2.0f32, 0.9, -0.2, -1.3, -4.6, -5.7].into_iter().enumerate() {
        g.tex(Tex::Masonry).stone(Vec3::new(-2.45, 0.28, z), Quat::IDENTITY, Vec3::new(0.15, 0.28, 0.5), 0.05, MARBLE);
        if k % 2 == 0 { g.stone(Vec3::new(2.45, 0.28, z), Quat::IDENTITY, Vec3::new(0.15, 0.28, 0.5), 0.05, MARBLE); }
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
    kids.push(kit.toy(gate(CORAL), Transform::from_xyz(0.0, 0.0, -3.4)));
    kids.push(kit.toy(lantern(), put(-2.9, 0.0, -1.4, 0.0, 1.0)));
}

// ---------------------------------------------------------------- La tripulación

/// Aspecto de cada clase de rival, con algo de variedad.
fn dress(kind: Kind, k: u32) -> AvatarSpec {
    let base = AvatarSpec::guest("marejada", kind.title(), 2 + k as usize * 5);
    match kind {
        Kind::Rookie => AvatarSpec { outfit: 11, hat: 9, height: 2, ..base },
        Kind::Guard => AvatarSpec { outfit: 8, hat: 0, height: 3, cut: 1, ..base },
        Kind::Brute => AvatarSpec { outfit: 5, hat: 0, height: 4, detail: 4, body: 0, ..base },
        Kind::Swift => AvatarSpec { outfit: 4, hat: 7, height: 1, ..base },
        Kind::Thrower => AvatarSpec { outfit: 10, hat: 8, height: 2, ..base },
        Kind::Boss => AvatarSpec { outfit: 1, hat: 1, height: 4, body: 1, hair: 9, hair_color: 5, eyes: 2, brows: 2, mouth: 2, cut: 1, ..base },
    }
}

pub fn size(kind: Kind) -> f32 {
    match kind {
        Kind::Brute => 1.14,
        Kind::Boss => 1.20,
        Kind::Swift => 0.92,
        _ => 1.0,
    }
}

pub fn color(kind: Kind) -> Color {
    match kind {
        Kind::Rookie => hex(0xa6e04a),
        Kind::Guard => hex(0x5a76b8),
        Kind::Brute => hex(0xff8a2a),
        Kind::Swift => hex(0x9b5cf0),
        Kind::Thrower => hex(0x8a5a3c),
        Kind::Boss => hex(0xf5464f),
    }
}

pub fn villain(kit: &mut Kit, kind: Kind, at: Transform, k: u32) -> Entity {
    let e = kit.avatar_playing(&dress(kind, k), at.with_scale(Vec3::splat(size(kind))), Anim::SwordGuard, k as f32 * 0.7);
    let look = gear::Look::plain(color(kind));
    if kind != Kind::Thrower { gear::hold(kit, e, gear::RIGHT, gear::Piece::Sword, look); }
    if matches!(kind, Kind::Guard | Kind::Brute) { gear::wear(kit, e, gear::Piece::Headguard, look); }
    e
}

/// Un coco, con sus tres puntitos.
pub fn coconut() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Wood).ellipsoid_res(Vec3::ZERO, Vec3::new(0.15, 0.16, 0.15), hex(0x7a5034), 18, 12);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + 0.4;
        g.tex(Tex::Plain).ellipsoid_res(Vec3::new(a.cos() * 0.05, 0.145, a.sin() * 0.05), Vec3::new(0.02, 0.016, 0.02), hex(0x3a2417), 7, 5);
    }
    g
}

/// Media vuelta, para quien mira hacia atrás.
pub const BACK: f32 = PI;

#[cfg(test)]
mod tests {
    use super::*;

    /// La torre da más de una vuelta: el tramo de arriba no planta pilares en el de abajo.
    #[test]
    fn only_the_tower_goes_over_itself() {
        let over = |k| { let c = Course::new(k); (0..c.end() as i32).filter(|s| c.over_itself(*s as f32)).count() };
        assert!(over(0) == 0 && over(1) > 5 && over(2) == 0, "{} {} {}", over(0), over(1), over(2));
    }

    /// Cabe el recorrido entero, el suelo no hace escalones y se sale del agua.
    #[test]
    fn the_paths_are_long_and_smooth() {
        for k in 0..3 {
            let c = Course::new(k);
            assert!(c.end() > (LEVELS - 1) as f32 * SPAN + 4.0 + 8.5, "recorrido {k}: {}", c.end());
            let mut s = -5.0;
            while s < c.end() - 1.0 {
                let (a, b) = (c.spot(s), c.spot(s + 0.5));
                assert!(a.pos.y > SEA + 1.0 && (a.pos.distance(b.pos) - 0.5).abs() < 0.05 && a.dir.dot(b.dir) > 0.99 && a.dir.y.abs() < 0.2, "recorrido {k} en {s}: {a:?}");
                s += 0.5;
            }
        }
    }
}
