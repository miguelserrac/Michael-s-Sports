//! Lo de siempre en el aire de la isla, lo alto con lo que se puede chocar, y las tres maquetas.

use std::sync::LazyLock;

use bevy::prelude::*;

use super::flight::turned;
use super::jump::{BANDS, PAD};
use crate::avatar::Anim;
use crate::booth::View;
use crate::decor::*;
use crate::gear::{self, Piece as Gear};
use crate::geo::*;
use crate::island::height;
use crate::kit::Kit;
use crate::props;
use crate::state::PLAYER_COLORS;
use crate::textures::Tex;

const CORAL: Color = hex(0xff7a5c);
const TEAL: Color = hex(0x18b6b0);
const GOLD: Color = hex(0xffc93c);

/// Lo alto y delgado de la isla: centro, radio y altura del remate.
pub fn posts() -> &'static [(Vec2, f32, f32)] {
    static POSTS: LazyLock<Vec<(Vec2, f32, f32)>> = LazyLock::new(|| {
        let mut v: Vec<(Vec2, f32, f32)> = [
            // Pilares del puente, faro, molino, coloso, reloj de la plaza y observatorio.
            (-78.0, 467.4, 1.8, 56.0), (-78.0, 480.6, 1.8, 56.0), (78.0, 467.4, 1.8, 56.0), (78.0, 480.6, 1.8, 56.0),
        ].map(|(x, z, r, top)| (Vec2::new(x, z), r, top)).to_vec();
        v.extend([(672.0, 212.0, 4.0, 30.0), (-352.0, -26.0, 5.0, 17.0), (420.0, 150.0, 3.0, 14.0), (-163.0, -43.0, 3.0, 17.0), (270.0, -330.0, 6.0, 12.0)].map(|(x, z, r, h): (f32, f32, f32, f32)| (Vec2::new(x, z), r, height(x, z).max(0.0) + h)));
        v
    });
    &POSTS
}

/// Centro de la diana, en la playa.
pub fn target() -> Vec3 {
    static AT: LazyLock<Vec3> = LazyLock::new(|| {
        let at = Vec2::new(240.0, 210.0);
        // La colchoneta tapa la cuesta de la playa.
        let top = (0..32).map(|k| at + Vec2::from_angle(k as f32 * 0.7854) * (PAD * [0.0, 0.45, 0.8, 1.0][k / 8])).map(|p| height(p.x, p.y)).fold(0.0, f32::max);
        Vec3::new(at.x, top + 0.18, at.y)
    });
    *AT
}

/// La diana: colchoneta de coronas de colores, con el borde hinchado.
fn bullseye() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Cloth).cylinder(Vec3::Y * -1.9, PAD, 1.88, 0.1, hex(0xf6efe0));
    let tones = [GOLD, CORAL, Color::WHITE, TEAL, hex(0x2f7fd1)];
    for (k, (r, _)) in BANDS.iter().enumerate() {
        g.disc(Vec3::Y * (0.045 - 0.008 * k as f32), *r, tones[k]);
    }
    g.tex(Tex::Plain).torus(Vec3::Y * 0.02, PAD - 0.35, 0.42, CORAL);
    for k in 0..16 {
        let d = Quat::from_rotation_y(k as f32 * 0.3927) * Vec3::X;
        g.capsule(d * (PAD - 0.75) + Vec3::Y * 0.16, d * (PAD + 0.05) + Vec3::Y * 0.16, 0.36, 0.36, Color::WHITE);
    }
    g
}

/// Lo que se queda siempre en la playa: la diana y sus banderolas.
pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let at = target();
    let mut g = bullseye();
    for k in 0..12 {
        let p = Quat::from_rotation_y(k as f32 * 0.5236 + 0.26) * Vec3::X * (PAD + 2.6);
        let y = height(at.x + p.x, at.z + p.z).max(-0.5) - at.y;
        let c = [CORAL, TEAL, GOLD][k % 3];
        g.tex(Tex::Metal).capsule(p.with_y(y - 0.4), p.with_y(y + 4.2), 0.05, 0.04, hex(0xf1f1ee));
        // Vela de playa, curvada en la punta.
        let d = Quat::from_rotation_y(k as f32 * 0.5236 + 1.2) * Vec3::X;
        for s in [1.0f32, -1.0] {
            let face = move |u: f32, v: f32| { let u = if s > 0.0 { u } else { 1.0 - u }; p.with_y(y + 1.0 + 3.3 * v) + d * (u * 0.85 * (1.0 - v * v * 0.75)) + d.cross(Vec3::Y) * 0.10 * (u * 3.0 + v * 4.0).sin() };
            g.tex(Tex::Cloth).surface(3, 8, false, face, move |q, _| if q.y > y + 3.4 { Color::WHITE } else { c });
        }
    }
    kids.push(kit.toy(g, Transform::from_translation(at)));
}

fn sea(kit: &mut Kit, kids: &mut Vec<Entity>) {
    kids.push(water(kit, -14.0, Vec2::new(260.0, 260.0), 2.0));
}

/// Una avioneta con su piloto, para las maquetas.
fn plane(kit: &mut Kit, k: usize, c: Color, at: Transform, kids: &mut Vec<Entity>) -> Entity {
    let look = gear::Look::plain(c);
    let e = gear::spawn(kit, Gear::Plane, look, at);
    let a = kit.avatar_playing(&crate::booth::cast(k), Transform::IDENTITY, Anim::Pilot, 0.4);
    gear::wear(kit, a, Gear::JumpHelmet, look);
    kit.adopt(e, &[a]);
    kids.push(e);
    e
}

/// Isla de maqueta, vista desde el aire: arena, monte y volcán.
fn isle(g: &mut Geo, at: Vec3, s: f32) {
    let part = |g: &mut Geo, t: Tex, y: f32, rows: &[(f32, f32)], c: Color| {
        g.tex(t).lathe(at + Vec3::Y * y * s, &rows.iter().map(|(r, h)| (r * s, h * s)).collect::<Vec<_>>(), 40, c);
    };
    part(g, Tex::Sand, 0.0, &[(13.0, -0.6), (12.0, 0.25), (9.5, 0.5), (0.0, 0.6)], hex(0xf3dfae));
    part(g, Tex::Grass, 0.0, &[(10.2, 0.3), (9.4, 1.0), (6.5, 1.9), (3.5, 2.8), (0.0, 3.0)], hex(0x7cc568));
    part(g, Tex::Rock, 2.0, &[(5.2, 0.0), (3.6, 2.2), (2.2, 5.0), (1.5, 6.1), (1.15, 6.1), (0.8, 5.3), (0.0, 5.1)], hex(0xb59a86));
    g.tex(Tex::Lamp).ellipsoid(at + Vec3::Y * 7.15 * s, Vec3::new(0.85, 0.12, 0.85) * s, hex(0xff8a3c));
    for k in 0..26 {
        let a = k as f32 * 2.4;
        let r = (5.6 + 3.2 * dice(k)) * s;
        let p = at + Vec3::new(a.cos() * r, (2.5 - r / s * 0.19) * s, a.sin() * r);
        g.tex(Tex::Leaf).ellipsoid_res(p, Vec3::splat((0.55 + 0.35 * dice(k + 30)) * s), if k % 3 == 0 { hex(0x4fa45a) } else { hex(0x63b85e) }, 10, 7);
    }
}

pub fn tour_poster(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    sea(kit, kids);
    let mut g = Geo::new();
    isle(&mut g, Vec3::new(9.0, -14.0, -30.0), 1.7);
    kids.push(kit.toy(g, Transform::IDENTITY));
    plane(kit, 6, CORAL, Transform::from_xyz(-0.6, -0.2, 0.0).with_rotation(turned(0.75, 0.10, -0.38)), kids);
    // Globo con interrogante de los rincones.
    kids.push(kit.toy(balloon(GOLD), put(4.9, 0.2, -5.5, 0.0, 1.0)));
    for (k, (x, y, z)) in [(-11.0f32, 3.4f32, -20.0f32), (7.5, 5.6, -26.0), (-4.0, -4.5, -13.0)].into_iter().enumerate() {
        kids.push(kit.toy(props::cloud(k), put(x, y, z, 0.0, 1.5)));
    }
    (Vec3::new(1.3, 1.9, 7.6), Vec3::new(0.35, 0.55, 0.0), 0.74, hex(0x8fd8f4))
}

pub fn duel_poster(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    sea(kit, kids);
    for (k, c, at) in [
        (3usize, TEAL, Transform::from_xyz(-1.9, 0.6, -1.0).with_rotation(turned(0.95, 0.12, -0.55))),
        (9, GOLD, Transform::from_xyz(3.6, 1.9, -8.0).with_rotation(turned(0.55, -0.05, 0.45))),
    ] {
        plane(kit, k, c, at, kids);
        let mut g = Geo::new();
        // Los globos, detrás de la cola, cada uno con su cuerda.
        let tail = at.transform_point(Vec3::new(0.0, 0.7, -2.5));
        let back = -(at.rotation * Vec3::Z);
        for j in 0..3 {
            let p = tail + back * (1.4 + 1.1 * j as f32) + Vec3::new((j as f32 - 1.0) * 0.9, 0.9 + 0.35 * j as f32, 0.0);
            g.tex(Tex::Plain).tube(&[tail, tail.lerp(p, 0.5) - Vec3::Y * 0.2, p], 0.018, CREAM);
            g.append(&balloon(lighten(c, 0.1 * j as f32)), Transform::from_translation(p).with_scale(Vec3::splat(0.55)));
        }
        kids.push(kit.toy(g, Transform::IDENTITY));
    }
    let mut g = Geo::new();
    // Pinchazo.
    for k in 0..14 {
        let a = k as f32 / 14.0 * std::f32::consts::TAU;
        let d = Vec3::new(a.cos(), a.sin(), 0.25 * (a * 3.0).sin());
        g.tex(Tex::Lamp).capsule(Vec3::new(2.0, 0.2, 0.6) + d * 0.35, Vec3::new(2.0, 0.2, 0.6) + d * (0.62 + 0.2 * dice(k)), 0.05, 0.015, if k % 2 == 0 { CORAL } else { Color::WHITE });
    }
    isle(&mut g, Vec3::new(-16.0, -14.0, -46.0), 1.6);
    kids.push(kit.toy(g, Transform::IDENTITY));
    for (k, (x, y, z)) in [(-9.0f32, 4.6f32, -20.0f32), (9.5, -2.0, -22.0)].into_iter().enumerate() {
        kids.push(kit.toy(props::cloud(k + 1), put(x, y, z, 0.0, 1.6)));
    }
    (Vec3::new(1.6, 1.6, 7.8), Vec3::new(0.25, 1.05, 0.0), 0.76, hex(0x7ccbf2))
}

pub fn jump_poster(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    sea(kit, kids);
    let mut g = Geo::new();
    isle(&mut g, Vec3::new(2.0, -15.0, -17.0), 1.15);
    kids.push(kit.toy(g, Transform::IDENTITY));
    // Tres en corro, cayendo.
    for k in 0..3 {
        let a = k as f32 / 3.0 * std::f32::consts::TAU + 0.5;
        let look = gear::Look::plain([CORAL, TEAL, GOLD][k]);
        let at = Vec3::new(a.sin() * 1.15, 0.1 + 0.1 * k as f32, a.cos() * 1.15);
        // De cara al centro.
        let e = kit.avatar_playing(&crate::booth::cast(k * 4 + 2), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(a + std::f32::consts::PI)), Anim::Freefall, k as f32);
        gear::wear(kit, e, Gear::Backpack, look);
        gear::wear(kit, e, Gear::JumpHelmet, look);
        kids.push(e);
    }
    let look = gear::Look::plain(PLAYER_COLORS[4]);
    let e = kit.avatar_playing(&crate::booth::cast(8), put(-4.4, 0.4, -6.5, 0.5, 1.0), Anim::Canopy, 0.2);
    gear::wear(kit, e, Gear::Canopy, look);
    kids.push(e);
    for (k, (x, y, z)) in [(-9.0f32, -3.0f32, -14.0f32), (8.5, 1.2, -16.0)].into_iter().enumerate() {
        kids.push(kit.toy(props::cloud(k), put(x, y, z, 0.0, 1.5)));
    }
    (Vec3::new(1.2, 3.6, 5.0), Vec3::new(0.0, 0.75, 0.0), 0.78, hex(0x8fd8f4))
}

#[cfg(test)]
mod probe {
    use super::*;
    #[test]
    fn beaches() {
        let mut v = vec![];
        for i in -80..80 {
            for j in -80..80 {
                let p = Vec2::new(i as f32 * 8.0, j as f32 * 8.0);
                let h: Vec<f32> = (0..16).flat_map(|k| [8.0, 15.0].map(|r| p + Vec2::from_angle(k as f32 * 0.3927) * r)).map(|q| height(q.x, q.y)).collect();
                let (a, b) = h.iter().fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(*y), b.max(*y)));
                if a < 0.6 || b > 5.0 || b - a > 1.6 { continue }
                let s = crate::island::sights::SIGHTS.iter().map(|s| (s.at().xz().distance(p), s.name)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                let ven = Sport_all().into_iter().map(|s| (crate::island::venue(s).center().xz().distance(p), format!("{s:?}"))).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                let c = crate::island::road();
                let q = c.at(c.nearest(p.extend(0.0).xzy()).0).pos.xz().distance(p);
                if s.0 > 26.0 && ven.0 > 50.0 && q > 24.0 { v.push((p, a, b, s, ven, q)); }
            }
        }
        for x in v { println!("PLAYA {:?}", x); }
    }
    #[allow(non_snake_case)]
    fn Sport_all() -> Vec<crate::catalog::Sport> { crate::catalog::Sport::ALL.to_vec() }
}
