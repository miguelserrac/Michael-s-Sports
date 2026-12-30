//! Vehículos y paracaídas, con sus partes móviles. Las medidas de asientos, manillares y pedales
//! son las de `avatar::stances::seat`: por eso manos y pies caen donde toca.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::hand::wire;
use super::*;
use crate::avatar::stances::seat;
use crate::geo::*;
use crate::kit::Kit;
use crate::textures::Tex;

/// Radio de las ruedas de la bici.
pub const WHEEL: f32 = 0.335;
const REAR: Vec3 = Vec3::new(0.0, WHEEL, -0.46);
const FRONT: Vec3 = Vec3::new(0.0, WHEEL, 0.66);
/// Eje de la dirección, de la pipa a la horquilla.
const HEAD: [Vec3; 2] = [Vec3::new(0.0, 0.80, 0.40), Vec3::new(0.0, 0.60, 0.475)];
const COG: f32 = 0.066;
const SPROCKET: f32 = 0.030;
const LINK: f32 = 0.030;
const CHAIN_X: f32 = -0.050;
/// Punta del morro de la avioneta, donde gira la hélice.
const NOSE: Vec3 = Vec3::new(0.0, 0.62, 1.62);

/// Lo que se mueve en un vehículo. El deporte cambia estos números y las partes le siguen.
#[derive(Component, Default)]
pub struct Ride {
    /// Giro de las ruedas, en radianes: metros recorridos entre `WHEEL`.
    pub roll: f32,
    /// Giro de las bielas: el mismo número que `AvatarAnim::crank`.
    pub crank: f32,
    /// Manillar o timones, de −1 (izquierda) a 1 (derecha): el mismo que `AvatarAnim::lean.x`.
    pub steer: f32,
    /// Alerones y timón de profundidad: positivo, morro abajo.
    pub pitch: f32,
    /// Vueltas por segundo de la hélice.
    pub power: f32,
    /// Lo abierto que está el paracaídas, de 0 a 1.
    pub open: f32,
    parts: Vec<(Entity, Move)>,
    prop: f32,
}

#[derive(Clone, Copy)]
enum Move {
    Wheel,
    Crank,
    /// Pedal izquierdo o derecho: siempre horizontal.
    Pedal(f32),
    /// Tramo de arriba o de abajo de la cadena, que avanza hacia su dirección.
    Chain(Vec3, Vec3),
    /// Horquilla y manillar.
    Fork,
    Bars,
    Prop,
    Aileron(f32),
    Rudder,
    Elevator,
    Stick,
    Canopy,
}

pub(super) fn shines(piece: Piece, part: Part, skin: Skin) -> bool {
    match (piece, part) {
        (Piece::Bike, 0) => true,
        (Piece::Bike, p) => p != 3,
        (Piece::Plane, p) => matches!(p, 0 | 1 | 5),
        (Piece::Scooter, 0) => skin != Skin::Standard,
        (Piece::Scooter, _) => true,
        (Piece::Canopy | Piece::Canoe, _) => skin != Skin::Standard,
        _ => true,
    }
}

/// Mueble de tubo en el plano YZ.
fn yz(y: f32, z: f32) -> Vec3 {
    Vec3::new(0.0, y, z)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn model(piece: Piece, part: Part, look: &Look, m: &mut Model) {
    match piece {
        Piece::Bike => bike(part, look, m),
        Piece::Scooter => scooter(part, look, m),
        Piece::Canoe => canoe(look, m),
        Piece::Plane => plane(part, look, m),
        Piece::Canopy => canopy(look, m),
        _ => {}
    }
}

// -------------------------------------------------------------------------------- Bici

fn bike(part: Part, look: &Look, m: &mut Model) {
    let fancy = look.skin != Skin::Standard;
    let steel = if fancy { GOLD } else { STEEL };
    let bb = seat::BIKE_CRANK;
    // Donde el tubo del sillín acaba; la tija sale de ahí.
    let top = yz(0.62, -0.135);
    let uv = |p: Vec3| Vec2::new((p.y - p.z) / 0.5, (p.y + p.z) / 0.30);
    match part {
        0 => {
            m.coated(Tex::Plain, look, uv, |_| look.color, |g| {
                let [a, b] = HEAD;
                g.capsule(a + (a - b) * 0.10, b, 0.026, 0.026, CREAM);
                for (p, q, r) in [(top, a - (a - b) * 0.22, 0.0195), (bb, b + (a - b) * 0.18, 0.0245), (bb, top + (top - bb) * 0.06, 0.0195)] {
                    let steps: Vec<Vec3> = (0..=16).map(|i| p.lerp(q, i as f32 / 16.0)).collect();
                    g.tube(&steps, r, CREAM);
                }
                for s in [-1.0, 1.0] {
                    let x = Vec3::X * s;
                    g.tube(&[bb + x * 0.018, bb.lerp(REAR, 0.35) + x * 0.036, REAR + x * 0.042], 0.0115, CREAM);
                    g.tube(&[top + x * 0.014, top.lerp(REAR, 0.4) + x * 0.034, REAR + x * 0.042], 0.0095, CREAM);
                }
            });
            m.shine.append(Geo::new().cylinder(Vec3::Y * -0.036, 0.026, 0.072, 0.004, STEEL), Transform::from_translation(bb).with_rotation(Quat::from_rotation_z(PI / 2.0)));
            m.shine.torus(top + Vec3::Y * 0.018, 0.0205, 0.006, steel);
            // Portabidón con su botella.
            let at = Transform::from_translation(bb.lerp(HEAD[1], 0.45) + Vec3::Y * 0.052).with_rotation(Quat::from_rotation_arc(Vec3::Y, (HEAD[1] - bb).normalize()));
            let mut b = Geo::new();
            b.tex(Tex::Plain).lathe(Vec3::Y * -0.085, &[(0.0, 0.0), (0.030, 0.0), (0.034, 0.006), (0.034, 0.060), (0.031, 0.070), (0.034, 0.080), (0.034, 0.130), (0.020, 0.146), (0.012, 0.150), (0.012, 0.165), (0.0, 0.167)], 20, CREAM);
            b.lathe(Vec3::Y * -0.085, &[(0.0345, 0.018), (0.0350, 0.020), (0.0350, 0.050), (0.0345, 0.052)], 20, look.color);
            m.matt.append(&b, at);
        }
        // Rueda, con el eje en X.
        1 => {
            let mut w = Geo::new();
            w.tex(Tex::Plain).torus(Vec3::ZERO, WHEEL - 0.021, 0.021, RUBBER);
            if fancy {
                w.lathe(Vec3::Y * -0.008, &[(WHEEL - 0.040, 0.0), (WHEEL - 0.075, 0.0), (WHEEL - 0.075, 0.016), (WHEEL - 0.040, 0.016), (WHEEL - 0.040, 0.0)], 48, look.color);
            }
            for i in 0..20 {
                let a = i as f32 / 20.0 * TAU;
                let out = Vec3::new(a.cos(), 0.0, a.sin());
                let s = if i % 2 == 0 { 1.0 } else { -1.0 };
                wire(&mut w, out * 0.018 + Vec3::Y * 0.026 * s, Vec3::new((a + 0.22).cos(), 0.0, (a + 0.22).sin()) * (WHEEL - 0.045), 0.0017, hex(0xcfd5dc));
            }
            let mut s = Geo::new();
            s.torus(Vec3::ZERO, WHEEL - 0.046, 0.0085, steel).cylinder(Vec3::Y * -0.032, 0.017, 0.064, 0.004, STEEL);
            let q = Transform::from_rotation(Quat::from_rotation_z(PI / 2.0));
            m.matt.append(&w, q);
            m.shine.append(&s, q);
        }
        // Plato y bielas: en ángulo 0, la biela derecha apunta arriba.
        2 => {
            let q = Quat::from_rotation_z(PI / 2.0);
            let ring = Transform::from_xyz(CHAIN_X, 0.0, 0.0).with_rotation(q);
            m.shine.append(Geo::new().torus(Vec3::ZERO, COG, 0.0045, steel).torus(Vec3::ZERO, 0.022, 0.008, STEEL), ring);
            for i in 0..5 {
                let a = i as f32 / 5.0 * TAU;
                m.shine.capsule(Vec3::new(CHAIN_X, 0.0, 0.0), Vec3::new(CHAIN_X, a.cos() * COG, a.sin() * COG), 0.0055, 0.0045, steel);
            }
            for i in 0..22 {
                let a = i as f32 / 22.0 * TAU;
                m.shine.append(Geo::new().block(Vec3::ZERO, Vec3::new(0.0025, 0.0055, 0.004), steel), Transform::from_xyz(CHAIN_X, a.cos() * (COG + 0.006), a.sin() * (COG + 0.006)).with_rotation(Quat::from_rotation_x(a)));
            }
            m.matt.tex(Tex::Plain);
            for s in [-1.0f32, 1.0] {
                m.matt.capsule(Vec3::new(s * 0.066, 0.0, 0.0), Vec3::new(s * 0.074, -s * seat::BIKE_ARM, 0.0), 0.0125, 0.0100, if fancy { NIGHT } else { INK });
            }
        }
        // Pedal.
        3 => {
            m.matt.tex(Tex::Plain).rounded_box(Vec3::ZERO, Vec3::new(0.040, 0.0085, 0.038), 0.006, INK);
            for z in [-0.028, 0.028] {
                m.matt.rounded_box(Vec3::new(0.0, 0.0, z), Vec3::new(0.041, 0.012, 0.005), 0.004, look.color);
            }
        }
        // Eslabones de un tramo de cadena, sobre +Z. Al avanzar menos de un eslabón, no se nota.
        4 => {
            let long = (REAR - bb).length() + 0.02;
            m.matt.tex(Tex::Plain);
            for i in 0..(long / LINK) as usize {
                m.matt.block(Vec3::new(0.0, 0.0, (i as f32 + 0.5) * LINK), Vec3::new(0.0030, 0.0042, LINK * 0.34), hex(0x596070));
            }
            for i in 0..(long / LINK) as usize {
                m.shine.block(Vec3::new(0.0, 0.0, (i as f32 + 1.0) * LINK), Vec3::new(0.0045, 0.0050, LINK * 0.20), STEEL);
            }
        }
        // Horquilla y manillar, con el origen en la pipa.
        5 => {
            let o = HEAD[0];
            m.coated(Tex::Plain, look, uv, |_| look.color, |g| {
                for s in [-1.0, 1.0] {
                    let x = Vec3::X * s;
                    let steps: Vec<Vec3> = (0..=12).map(|i| { let k = i as f32 / 12.0; HEAD[1].lerp(FRONT, k) + x * (0.020 + 0.022 * smooth(0.0, 0.3, k)) + yz(0.0, -0.035 * (k * PI).sin()) - o }).collect();
                    g.tube_tapered(&steps, |k| 0.0155 - 0.005 * k, CREAM);
                }
                g.capsule(HEAD[1] - o - Vec3::X * 0.024, HEAD[1] - o + Vec3::X * 0.024, 0.018, 0.018, CREAM);
            });
            let bars = seat::BIKE_BARS;
            let stem = yz(0.905, 0.405);
            m.matt.tex(Tex::Plain).capsule(HEAD[0] - o, stem - o, 0.017, 0.017, INK);
            // Manillar plano, algo echado hacia atrás donde se agarra.
            let grip = Vec3::new(-0.75, 0.10, 0.65).normalize();
            let half = |s: f32| {
                let f = |p: Vec3| Vec3::new(p.x * s, p.y, p.z) - o;
                let g = Vec3::new(grip.x, grip.y, grip.z);
                [f(stem.with_x(0.0)), f(stem + Vec3::X * 0.06), f(bars + g * 0.105), f(bars + g * 0.055), f(bars), f(bars - g * 0.062)]
            };
            for s in [-1.0, 1.0] {
                let p = half(s);
                m.shine.tube(&p[..4], 0.0125, steel);
                m.matt.tex(Tex::Cloth).tube(&p[3..], 0.0180, look.grip());
                m.shine.tube(&[p[3] + Vec3::Z * 0.012, p[4] + Vec3::new(s * 0.01, -0.012, 0.050)], 0.0050, STEEL);
            }
            m.matt.tex(Tex::Lamp).append(Geo::new().tex(Tex::Lamp).cylinder(Vec3::ZERO, 0.023, 0.012, 0.004, hex(0xfff3c4)), Transform::from_translation(yz(0.845, 0.455) - o).with_rotation(Quat::from_rotation_x(PI / 2.0)));
            m.matt.tex(Tex::Plain).capsule(yz(0.845, 0.425) - o, yz(0.845, 0.455) - o, 0.018, 0.024, INK);
        }
        // Sillín con su tija, con el origen en lo alto del asiento.
        _ => {
            m.shine.capsule(yz(-0.03, 0.0), top - yz(0.72, seat::BIKE_SADDLE_Z), 0.0125, 0.0125, STEEL);
            m.matt.tex(Tex::Cloth).surface(28, 22, true, |u, v| {
                let k = v * 2.0 - 1.0;
                let w = 0.022 + 0.058 * smooth(0.2, -0.75, k);
                let e = (1.0 - k.abs().powf(6.0)).max(0.0).sqrt();
                let a = u * TAU;
                Vec3::new(a.cos() * w * e, -0.022 + a.sin() * 0.022 * e + 0.010 * k * k, 0.015 + k * 0.135)
            }, |p, _| if p.x.abs() < 0.007 { darken(look.grip(), 0.4) } else if fancy && p.z < -0.085 { GOLD } else { look.grip() });
        }
    }
}

// -------------------------------------------------------------------------------- Moto de agua

fn scooter_half(z: f32) -> f32 {
    0.42 * (1.0 - smooth(0.25, 1.30, z).powf(1.6) * 0.93)
}

fn scooter_sheer(z: f32) -> f32 {
    0.285 + 0.17 * smooth(0.2, 1.3, z)
}

/// Luces de navegar de noche: una tira de su color por toda la borda y, en la moto y la piragua, un
/// farol a popa. La bombilla alumbra a quien va encima por la espalda, que es lo que ve la cámara.
pub fn night_lights(kit: &mut Kit, craft: Entity, piece: Piece, color: Color) {
    // Con el brillo propio encima, un color corriente se queda en blanco: más cargado.
    let c = color.to_linear().to_vec4().truncate();
    let c = (c * c / c.max_element().max(1e-3)).lerp(c, 0.25);
    let bright = Color::linear_rgb(c.x, c.y, c.z);
    let mast = match piece {
        Piece::Scooter => Some((Vec3::new(0.0, 0.26, -0.98), 0.62)),
        Piece::Canoe => Some((Vec3::new(0.0, 0.20, -1.52), 0.60)),
        _ => None,
    };
    let kind = (piece as usize) << 32 | Look::plain(color).key();
    let mesh = kit.cached_kind("luces de navegar", kind, || {
        let mut g = Geo::new();
        // La borda, de popa a proa por un lado y vuelta por el otro.
        let (from, to, thick) = match piece { Piece::Scooter => (-1.03, 1.27, 0.024), Piece::Canoe => (-1.76, 1.76, 0.017), _ => (-0.695, 0.695, 0.016) };
        let edge = |k: f32| {
            let a = k * TAU;
            let z = (from + to) * 0.5 - a.cos() * (to - from) * 0.5;
            let s = if k < 0.5 { 1.0 } else { -1.0 };
            match piece {
                Piece::Scooter => Vec3::new(s * (scooter_half(z) + 0.012), scooter_sheer(z) - 0.02, z),
                Piece::Canoe => Vec3::new(s * (beam(z) + 0.010), sheer(z) + 0.004, z),
                _ => Vec3::new(z, -0.012 + 0.085 * (z / 0.70).abs().powf(2.6), 0.045 + s * 0.225 * (1.0 - (z / 0.70).abs().powf(3.2)).max(0.0).powf(0.5)),
            }
        };
        let mut rail: Vec<Vec3> = (0..72).map(|i| edge(i as f32 / 72.0)).collect();
        rail.push(rail[0]);
        g.tex(Tex::Lamp).tube(&rail, thick, bright);
        if let Some((foot, high)) = mast {
            let top = foot + Vec3::Y * high;
            g.tex(Tex::Metal).capsule(foot, top, 0.014, 0.011, STEEL);
            g.tex(Tex::Lamp).ball(top + Vec3::Y * 0.05, 0.062, hex(0xffc062));
        }
        g
    });
    let toy = kit.mats.toy.clone();
    let mut own = vec![kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), Transform::IDENTITY, bevy::light::NotShadowCaster)).id()];
    if let Some((foot, high)) = mast {
        own.push(crate::play::fx::lamp(kit, foot + Vec3::new(0.0, high + 0.35, -0.25), hex(0xffe0b0), if piece == Piece::Canoe { 55_000.0 } else { 120_000.0 }, 7.0));
    }
    kit.adopt(craft, &own);
}

fn scooter(part: Part, look: &Look, m: &mut Model) {
    let fancy = look.skin != Skin::Standard;
    let bars = seat::SCOOTER_BARS;
    if part == 1 {
        // Manillar, con el origen en su eje.
        let tilt = Vec3::new(-1.0, 0.0, -0.12).normalize();
        for s in [-1.0f32, 1.0] {
            let g = Vec3::new(tilt.x * s, 0.0, tilt.z);
            let hand = Vec3::new(s * bars.x, 0.0, 0.0);
            m.shine.tube(&[Vec3::new(0.0, -0.035, 0.03), Vec3::new(s * 0.09, -0.015, 0.02), hand + g * 0.06], 0.0135, if fancy { GOLD } else { STEEL });
            m.matt.tex(Tex::Cloth).capsule(hand + g * 0.062, hand - g * 0.062, 0.0185, 0.0190, look.grip());
            m.matt.tex(Tex::Plain).capsule(hand + Vec3::new(-s * 0.05, -0.012, 0.055), hand + Vec3::new(s * 0.05, -0.012, 0.045), 0.006, 0.006, INK);
        }
        m.matt.tex(Tex::Plain).rounded_box(yz(-0.015, 0.035), Vec3::new(0.070, 0.028, 0.040), 0.024, INK);
        m.matt.append(Geo::new().tex(Tex::Lamp).rounded_box(Vec3::ZERO, Vec3::new(0.045, 0.002, 0.020), 0.002, hex(0x8fe3ff)), Transform::from_xyz(0.0, 0.014, 0.030).with_rotation(Quat::from_rotation_x(0.35)));
        return;
    }
    // Una franja sube hacia el morro.
    let plain = |p: Vec3| { let k = p.y - 0.12 - 0.13 * p.z; if k.abs() < 0.030 { CREAM } else if k < 0.0 { darken(look.color, 0.32) } else { look.color } };
    let uv = |p: Vec3| Vec2::new(p.y / 0.9, p.z / 0.62);
    // Casco: quilla en V, borda alta y el morro levantado.
    let (half, sheer) = (scooter_half, scooter_sheer);
    m.coated(Tex::Plain, look, uv, plain, |g| {
        g.surface(44, 50, true, |u, v| {
            let z = -1.05 + 2.38 * v;
            let end = smooth(0.0, 0.03, v) * (1.0 - smooth(0.985, 1.0, v));
            let a = u * TAU;
            let (s, c) = a.sin_cos();
            let w = half(z) * end;
            let keel = -0.17 + 0.36 * smooth(0.45, 1.33, z).powi(2);
            let mid = sheer(z);
            // Abajo, V; arriba, cubierta con un pozo a cada lado para los pies.
            let x = c.signum() * c.abs().powf(0.65) * w;
            let y = if s < 0.0 {
                mid + (keel - mid) * s.abs().powf(0.8)
            } else {
                let inner = 1.0 - smooth(0.74, 0.90, (x / w.max(1e-3)).abs());
                let well = inner * smooth(-1.02, -0.92, z) * (1.0 - smooth(0.28, 0.46, z));
                mid + 0.035 * s - (mid - 0.155) * well
            };
            Vec3::new(x, mid + (y - mid) * end, z)
        }, |_, _| CREAM);
    });
    // Lomo central, del colín al carenado.
    m.coated(Tex::Plain, look, uv, |p| if p.y > 0.42 { darken(look.color, 0.12) } else { look.color }, |g| {
        g.surface(30, 40, true, |u, v| {
            let z = -1.0 + 1.75 * v;
            let a = u * TAU;
            let (s, c) = a.sin_cos();
            let w = 0.128 + 0.10 * smooth(0.10, 0.55, z);
            let top = 0.385 + 0.15 * smooth(0.02, 0.36, z) - 0.10 * smooth(0.45, 0.75, z) - 0.06 * smooth(-0.8, -1.0, z);
            let end = smooth(0.0, 0.05, v) * (1.0 - smooth(0.90, 1.0, v)).sqrt();
            Vec3::new(c.signum() * c.abs().powf(0.7) * w * (0.4 + 0.6 * end), 0.10 + (top - 0.10) * (s * 0.5 + 0.5).powf(0.75) * (0.55 + 0.45 * end), z)
        }, |_, _| CREAM);
        // Carenado con joroba para el manillar.
        g.surface(30, 24, true, |u, v| { let d = sphere_dir(u, v); yz(0.44, 0.60) + d * Vec3::new(0.255, 0.225 - 0.06 * d.z, 0.43) }, |_, _| CREAM);
        g.capsule(yz(0.58, 0.44), yz(0.80, 0.355), 0.085, 0.050, CREAM);
    });
    // Asiento de dos plazas.
    m.matt.tex(Tex::Cloth).surface(28, 34, true, |u, v| {
        let k = v * 2.0 - 1.0;
        let a = u * TAU;
        let (s, c) = a.sin_cos();
        let e = (1.0 - k.abs().powf(5.0)).max(0.0).sqrt();
        let z = -0.42 + k * 0.52;
        Vec3::new(c.signum() * c.abs().powf(0.75) * 0.130 * (0.35 + 0.65 * e), 0.430 + s * 0.052 * e + 0.055 * smooth(-0.30, -0.62, z) + 0.02, z)
    }, |p, _| if (p.z * 9.0).rem_euclid(1.0) < 0.10 { darken(INK, 0.3) } else if p.y < 0.43 { look.trim() } else { INK });
    // Goma de los pozos, parabrisas, faros, defensa y tobera.
    for s in [-1.0f32, 1.0] {
        m.matt.tex(Tex::Cloth).rounded_box(Vec3::new(s * 0.225, 0.158, -0.22), Vec3::new(0.075, 0.006, 0.44), 0.005, RUBBER);
        for i in 0..7 {
            m.matt.rounded_box(Vec3::new(s * 0.225, 0.166, -0.58 + i as f32 * 0.12), Vec3::new(0.065, 0.004, 0.012), 0.003, darken(RUBBER, 0.25));
        }
        m.matt.append(Geo::new().tex(Tex::Lamp).ellipsoid_res(Vec3::ZERO, Vec3::new(0.050, 0.022, 0.020), hex(0xfff3c4), 16, 8), Transform::from_xyz(s * 0.120, 0.500, 0.960).with_rotation(Quat::from_rotation_y(s * 0.45)));
        let rail: Vec<Vec3> = (0..=30).map(|i| { let z = -1.0 + i as f32 / 30.0 * 2.2; Vec3::new(s * (half(z) + 0.006), sheer(z) + 0.004, z) }).collect();
        m.matt.tex(Tex::Plain).tube(&rail, 0.019, INK);
        if fancy {
            m.shine.tube(&rail.iter().map(|p| *p + Vec3::Y * 0.024).collect::<Vec<_>>(), 0.0065, GOLD);
        }
    }
    m.matt.append(Geo::new().tex(Tex::Plain).surface(24, 8, false, |u, v| { let a = (u - 0.5) * 1.9; Vec3::new(-a.sin() * (0.205 - 0.03 * v), v * 0.150, a.cos() * (0.13 - 0.05 * v)) }, |_, _| hex(0x2c4a5e)), Transform::from_xyz(0.0, 0.600, 0.600).with_rotation(Quat::from_rotation_x(-0.45)));
    m.matt.tex(Tex::Metal).append(Geo::new().tex(Tex::Metal).lathe(Vec3::ZERO, &[(0.0, 0.02), (0.045, 0.02), (0.055, 0.14), (0.070, 0.14), (0.075, 0.0)], 22, hex(0x5b6472)), Transform::from_xyz(0.0, 0.02, -1.00).with_rotation(Quat::from_rotation_x(-PI / 2.0)));
}

// -------------------------------------------------------------------------------- Piragua

/// Semiancho de la piragua a lo largo.
fn beam(z: f32) -> f32 {
    0.305 * (1.0 - (z / 1.80).abs().powf(2.3)).max(0.0).powf(0.85)
}

fn sheer(z: f32) -> f32 {
    0.165 + 0.135 * (z / 1.80).abs().powf(3.0)
}

/// Dentro de la bañera: 1 en el centro y 0 fuera.
fn cockpit(x: f32, z: f32) -> f32 {
    let r = ((x / 0.228).powi(2) + ((z - 0.14) / 0.64).powi(2)).sqrt();
    1.0 - smooth(0.90, 1.02, r)
}

fn canoe(look: &Look, m: &mut Model) {
    let fancy = look.skin != Skin::Standard;
    let plain = |p: Vec3| {
        if p.y < 0.035 || (0.95..1.03).contains(&p.z.abs()) || (1.08..1.11).contains(&p.z.abs()) { CREAM } else { look.color }
    };
    m.coated(Tex::Plain, look, |p| Vec2::new(p.y / 0.8 + p.x / 1.2, p.z / 0.62), plain, |g| {
        g.surface(64, 110, true, |u, v| {
            let z = -1.80 + 3.60 * v;
            let (s, c) = (u * TAU).sin_cos();
            let w = beam(z).max(0.004);
            let x = c.signum() * c.abs().powf(0.8) * w;
            let top = sheer(z);
            let y = if s < 0.0 { top - (top + 0.115 - 0.16 * (z / 1.80).abs().powf(4.0)) * s.abs().powf(0.62) } else { top + 0.050 * (1.0 - (x / w).powi(2)) * smooth(0.0, 0.2, w) - (top + 0.020) * cockpit(x, z) * smooth(0.0, 0.25, s) };
            Vec3::new(x, y, z)
        }, |_, _| CREAM);
    });
    // Fondo de la bañera, borda, asiento, reposapiés y asas.
    let rim: Vec<Vec3> = (0..=56).map(|i| { let a = i as f32 / 56.0 * TAU; let (x, z) = (0.222 * a.cos(), 0.14 + 0.625 * a.sin()); Vec3::new(x, sheer(z) + 0.050 * (1.0 - (x / beam(z)).powi(2)) - 0.004, z) }).collect();
    m.matt.tex(Tex::Plain).tube(&rim, 0.0185, INK);
    if fancy {
        m.shine.tube(&rim.iter().map(|p| *p + Vec3::Y * 0.019).collect::<Vec<_>>(), 0.0065, GOLD);
    }
    let at = seat::CANOE_SEAT;
    m.matt.tex(Tex::Cloth).rounded_box(at - Vec3::Y * 0.030, Vec3::new(0.150, 0.026, 0.145), 0.024, INK);
    m.matt.append(Geo::new().tex(Tex::Cloth).rounded_box(Vec3::ZERO, Vec3::new(0.140, 0.085, 0.020), 0.018, INK), Transform::from_translation(at + yz(0.085, -0.165)).with_rotation(Quat::from_rotation_x(-0.18)));
    m.matt.tex(Tex::Plain).capsule(seat::CANOE_FEET * Vec3::new(-1.6, 0.8, 1.0) + Vec3::Z * 0.085, seat::CANOE_FEET * Vec3::new(1.6, 0.8, 1.0) + Vec3::Z * 0.085, 0.016, 0.016, look.trim());
    for z in [-1.62f32, 1.62] {
        m.matt.torus_oriented(Vec3::new(0.0, sheer(z) + 0.045, z), Quat::from_rotation_x(PI / 2.0), 0.032, 0.0075, INK);
    }
}

// -------------------------------------------------------------------------------- Avioneta

fn wing(g: &mut Geo, at: Vec3, half: f32, chord: f32, rise: f32) {
    // Perfil gordito, con las puntas redondas y algo de diedro.
    g.surface(30, 60, true, |u, v| {
        let k = v * 2.0 - 1.0;
        let a = u * TAU;
        let (s, c) = a.sin_cos();
        let e = (1.0 - k.abs().powf(9.0)).max(0.0).sqrt();
        let fat = 0.055 * (0.55 + 0.45 * c);
        at + Vec3::new(-k * half, s * fat * e + rise * k.abs() + 0.018 * (1.0 - s.abs()), c * chord * 0.5 * (0.35 + 0.65 * e))
    }, |_, _| CREAM);
}

fn plane(part: Part, look: &Look, m: &mut Model) {
    let fancy = look.skin != Skin::Standard;
    let steel = if fancy { GOLD } else { STEEL };
    let dark = if fancy { NIGHT } else { darken(look.color, 0.28) };
    let bands = |p: Vec3| if (1.45..1.62).contains(&p.x.abs()) || (1.72..1.78).contains(&p.x.abs()) { CREAM } else { look.color };
    match part {
        0 => {
            // Fuselaje: motor redondo, bañera abierta y cola fina.
            let size = |z: f32| {
                let k = smooth(-2.55, -0.55, z);
                Vec2::new(0.075 + 0.275 * k - 0.045 * smooth(0.9, 1.5, z), 0.105 + 0.265 * k - 0.050 * smooth(0.9, 1.5, z))
            };
            let mid = |z: f32| 0.62 + 0.12 * smooth(-0.6, -2.5, z);
            m.coated(Tex::Plain, look, |p| Vec2::new(p.y / 1.2, p.z / 0.80), |p| if p.z > 1.05 { dark } else if (p.y - mid(p.z)).abs() < 0.045 { CREAM } else { look.color }, |g| {
                g.surface(44, 90, true, |u, v| {
                    let z = -2.55 + 4.05 * v;
                    let (s, c) = (u * TAU).sin_cos();
                    let r = size(z) * smooth(0.0, 0.02, v).sqrt();
                    let x = c * r.x;
                    let y = s * r.y;
                    // Hueco del piloto.
                    let hole = 1.0 - smooth(0.88, 1.02, ((x / 0.225).powi(2) + ((z - 0.08) / 0.40).powi(2)).sqrt());
                    let y = if s > 0.0 { y - (y + 0.30) * hole } else { y };
                    Vec3::new(x, mid(z) + y, z)
                }, |_, _| CREAM);
            });
            let rim: Vec<Vec3> = (0..=44).map(|i| { let a = i as f32 / 44.0 * TAU; let (x, z) = (0.218 * a.cos(), 0.08 + 0.39 * a.sin()); let r = size(z); Vec3::new(x, mid(z) + r.y * (1.0 - (x / r.x).powi(2)).max(0.0).sqrt() - 0.004, z) }).collect();
            m.matt.tex(Tex::Cloth).tube(&rim, 0.024, hex(0x6b4326));
            // Morro con rejilla y cilindros.
            m.matt.append(Geo::new().tex(Tex::Plain).lathe(Vec3::ZERO, &[(0.0, 0.10), (0.14, 0.10), (0.16, 0.04), (0.285, 0.02), (0.317, -0.03), (0.322, -0.10)], 40, dark), Transform::from_xyz(0.0, 0.62, 1.50).with_rotation(Quat::from_rotation_x(PI / 2.0)));
            for i in 0..9 {
                let a = i as f32 / 9.0 * TAU;
                let d = Vec3::new(a.cos(), a.sin(), 0.0);
                m.shine.append(Geo::new().lathe(Vec3::ZERO, &[(0.030, 0.0), (0.040, 0.004), (0.040, 0.012), (0.030, 0.016), (0.040, 0.020), (0.040, 0.028), (0.030, 0.032), (0.024, 0.046), (0.0, 0.048)], 12, STEEL), Transform::from_translation(yz(0.62, 1.30) + d * 0.300).with_rotation(Quat::from_rotation_arc(Vec3::Y, d)));
            }
            // Alas, montantes y tirantes.
            m.coated(Tex::Cloth, look, |p| Vec2::new(p.z / 1.1, p.x / 0.80), bands, |g| {
                wing(g, yz(0.36, 0.42), 2.25, 0.88, 0.06);
                wing(g, yz(1.66, 0.58), 2.45, 0.92, 0.03);
            });
            m.matt.tex(Tex::Wood);
            for s in [-1.0f32, 1.0] {
                for z in [0.20, 0.72] {
                    m.matt.capsule(Vec3::new(s * 1.62, 0.44, z), Vec3::new(s * 1.70, 1.64, z + 0.14), 0.022, 0.022, hex(0xb9803f));
                    m.matt.capsule(Vec3::new(s * 0.20, 0.90, z + 0.06), Vec3::new(s * 0.42, 1.64, z + 0.14), 0.018, 0.018, hex(0xb9803f));
                }
                wire(&mut m.shine, Vec3::new(s * 0.30, 0.52, 0.45), Vec3::new(s * 1.68, 1.62, 0.60), 0.005, STEEL);
                wire(&mut m.shine, Vec3::new(s * 1.62, 0.46, 0.45), Vec3::new(s * 0.42, 1.62, 0.60), 0.005, STEEL);
                // Tren de aterrizaje.
                m.matt.capsule(Vec3::new(s * 0.18, 0.32, 0.62), Vec3::new(s * 0.46, -0.10, 0.72), 0.022, 0.020, dark);
                m.matt.capsule(Vec3::new(s * 0.18, 0.32, 0.95), Vec3::new(s * 0.46, -0.10, 0.74), 0.018, 0.018, dark);
                let q = Quat::from_rotation_z(PI / 2.0);
                m.matt.append(Geo::new().tex(Tex::Plain).torus(Vec3::ZERO, 0.135, 0.050, RUBBER), Transform::from_xyz(s * 0.53, -0.115, 0.73).with_rotation(q));
                m.shine.append(Geo::new().cylinder(Vec3::Y * -0.03, 0.095, 0.06, 0.02, steel), Transform::from_xyz(s * 0.53, -0.115, 0.73).with_rotation(q));
            }
            m.matt.tex(Tex::Plain).capsule(Vec3::new(-0.46, -0.10, 0.73), Vec3::new(0.46, -0.10, 0.73), 0.018, 0.018, dark);
            m.matt.capsule(yz(0.60, -2.35), yz(0.42, -2.48), 0.014, 0.012, dark).ball(yz(0.40, -2.49), 0.045, RUBBER);
            // Cola fija.
            m.coated(Tex::Cloth, look, |p| Vec2::new((p.x + p.z) / 0.7, p.y / 0.40), |p| if p.y > 1.12 { CREAM } else { look.color }, |g| {
                g.surface(24, 24, true, |u, v| { let (s, c) = (u * TAU).sin_cos(); let w = 0.21 * (1.0 - v * v * 0.75) * (1.0 - smooth(0.94, 1.0, v)).sqrt(); Vec3::new(-s * 0.026 * (1.0 - v * 0.6), 0.74 + 0.52 * v, -2.30 + 0.20 * c * w / 0.21 - 0.10 * v) }, |_, _| CREAM);
                wing(g, yz(0.80, -2.24), 0.78, 0.36, 0.0);
            });
            // Parabrisas y cuadro.
            m.matt.append(Geo::new().tex(Tex::Plain).surface(20, 6, false, |u, v| { let a = (u - 0.5) * 2.0; Vec3::new(-a.sin() * (0.22 - 0.05 * v), v * 0.17, a.cos() * 0.14) }, |_, _| hex(0x9fd4e8)), Transform::from_xyz(0.0, 0.945, 0.40).with_rotation(Quat::from_rotation_x(-0.5)));
            m.matt.tex(Tex::Wood).rounded_box(yz(0.80, 0.415), Vec3::new(0.190, 0.085, 0.018), 0.012, hex(0xa56a34));
            for x in [-0.115, 0.0, 0.115] {
                let q = Quat::from_rotation_x(-PI / 2.0);
                m.shine.append(Geo::new().torus(Vec3::ZERO, 0.040, 0.007, steel), Transform::from_xyz(x, 0.815, 0.394).with_rotation(q));
                m.matt.append(Geo::new().tex(Tex::Plain).cylinder(Vec3::ZERO, 0.038, 0.004, 0.001, CREAM), Transform::from_xyz(x, 0.815, 0.397).with_rotation(q));
                wire(&mut m.matt, Vec3::new(x, 0.815, 0.390), Vec3::new(x + 0.018, 0.838, 0.390), 0.003, hex(0xd8343a));
            }
            m.matt.tex(Tex::Cloth).rounded_box(seat::PLANE_SEAT - Vec3::Y * 0.045, Vec3::new(0.165, 0.040, 0.165), 0.035, hex(0x7a4a28));
            m.matt.append(Geo::new().tex(Tex::Cloth).rounded_box(Vec3::ZERO, Vec3::new(0.160, 0.260, 0.030), 0.028, hex(0x7a4a28)), Transform::from_translation(seat::PLANE_SEAT + yz(0.24, -0.205)).with_rotation(Quat::from_rotation_x(-0.10)));
        }
        // Hélice, girando sobre Z.
        1 => {
            m.matt.tex(Tex::Wood);
            for s in [-1.0f32, 1.0] {
                m.matt.surface(16, 22, true, |u, v| {
                    let (sn, c) = (u * TAU).sin_cos();
                    let r = 0.05 + 0.78 * v;
                    let w = 0.085 * (v * PI).sin().max(0.0).powf(0.6) + 0.012;
                    let q = Quat::from_rotation_y((0.95 - 0.65 * v) * 1.0);
                    let p = q * Vec3::new(c * w, 0.0, sn * 0.014) + Vec3::Y * r;
                    // La otra pala, girada media vuelta.
                    if s > 0.0 { Vec3::new(p.x, p.y, p.z) } else { Vec3::new(-p.x, -p.y, p.z) }
                }, |p, _| if p.y.abs() > 0.72 { if fancy { GOLD } else { hex(0xffd23f) } } else { hex(0xb9763a) });
            }
            m.shine.append(Geo::new().lathe(Vec3::ZERO, &[(0.0, -0.06), (0.085, -0.06), (0.088, 0.0), (0.070, 0.07), (0.035, 0.12), (0.0, 0.135)], 26, steel), Transform::from_rotation(Quat::from_rotation_x(PI / 2.0)));
        }
        // Alerón: bisagra en el origen, hacia atrás.
        2 => {
            m.clad_by(Tex::Cloth, |_| dark, |g| { g.rounded_box(yz(0.0, -0.075), Vec3::new(0.50, 0.014, 0.080), 0.013, CREAM); });
        }
        3 => {
            m.coated(Tex::Cloth, look, |p| Vec2::new(p.z / 0.7, p.y / 0.40), |_| dark, |g| { g.rounded_box(yz(0.20, -0.105), Vec3::new(0.014, 0.225, 0.110), 0.013, CREAM); });
        }
        4 => {
            m.clad_by(Tex::Cloth, |_| dark, |g| { g.rounded_box(yz(0.0, -0.075), Vec3::new(0.66, 0.013, 0.080), 0.012, CREAM); });
        }
        // Palanca, con la bisagra en el suelo.
        _ => {
            m.shine.tube(&[Vec3::ZERO, Vec3::Y * 0.18, Vec3::Y * 0.30], 0.012, STEEL);
            m.matt.tex(Tex::Cloth).capsule(Vec3::Y * 0.225, Vec3::Y * 0.405, 0.018, 0.019, look.grip());
            m.matt.tex(Tex::Plain).ball(Vec3::Y * 0.420, 0.014, hex(0xd8343a));
        }
    }
}

// -------------------------------------------------------------------------------- Paracaídas

const CELLS: usize = 9;

/// Punto del ala: `x` de −1 a 1 a lo ancho y `z` de 0 (borde de salida) a 1 (de ataque).
fn sail(x: f32, z: f32) -> Vec3 {
    let a = x * 0.62;
    let r = 4.0;
    Vec3::new(a.sin() * r, 1.2 + 3.3 + (a.cos() - 1.0) * r * 0.9, -0.62 + 1.75 * z)
}

/// Dentro del modelo, el origen son los pies de quien cuelga.
fn canopy(look: &Look, m: &mut Model) {
    let fancy = look.skin != Skin::Standard;
    let color = |x: f32, z: f32| {
        let cell = ((x + 1.0) * 0.5 * CELLS as f32).floor() as usize;
        match look.skin {
            Skin::Standard => if cell % 2 == 1 { CREAM } else { look.color },
            Skin::Pro => if cell == CELLS / 2 { GOLD } else if cell % 2 == 1 { look.color } else { NIGHT },
            Skin::Legend => { let w = (z * 1.6 + 0.12 * (x * 9.0).sin()).rem_euclid(1.0); if w < 0.14 { GOLD } else if w < 0.42 { look.color } else { PEARL } }
        }
    };
    // Celdas infladas: por arriba, abombadas; por abajo, casi planas.
    let puff = |x: f32| ((x + 1.0) * 0.5 * CELLS as f32 * PI).sin().abs().powf(0.6);
    let mut g = Geo::new();
    g.tex(Tex::Cloth).surface(28, 108, true, |u, v| {
        let x = v * 2.0 - 1.0;
        let (s, c) = (-u * TAU).sin_cos();
        let z = (0.5 + 0.5 * c).max(0.0);
        let fat = if s > 0.0 { 0.24 * z.powf(0.35) * (0.62 + 0.38 * puff(x)) } else { 0.035 + 0.02 * puff(x) };
        let a = x * 0.62;
        sail(x, z) + Vec3::new(a.sin(), a.cos(), 0.0) * s * fat * (1.0 - x.abs().powi(10))
    }, |_, _| CREAM);
    g.crisp(|p| color((p.x / 4.0).clamp(-1.0, 1.0).asin() / 0.62, (p.z + 0.62) / 1.75));
    m.matt.append(&g, Transform::IDENTITY);
    // Bocas de las celdas en el borde de ataque.
    m.matt.tex(Tex::Cloth);
    for i in 0..CELLS {
        let x = (i as f32 + 0.5) / CELLS as f32 * 2.0 - 1.0;
        let p = sail(x, 0.985);
        m.matt.append(Geo::new().tex(Tex::Cloth).ellipsoid_res(Vec3::ZERO, Vec3::new(0.185, 0.060, 0.050), INK, 16, 8), Transform::from_translation(p + Vec3::Y * 0.055).with_rotation(Quat::from_rotation_z(-x * 0.62)));
    }
    // Cordaje: de la vela a cuatro bandas sobre los hombros, y los mandos.
    for s in [-1.0f32, 1.0] {
        for (z, foot) in [(0.86, 0.035), (0.30, -0.055)] {
            let riser = Vec3::new(s * 0.155, 1.62, foot);
            m.matt.tex(Tex::Cloth).tube(&[Vec3::new(s * 0.115, 1.19, foot * 0.6), riser], 0.0095, INK);
            let knot = Vec3::new(s * 0.62, 2.9, (z - 0.5) * 0.75 + 0.05);
            for k in 0..3 {
                let x = s * (0.16 + 0.33 * k as f32);
                let mid = knot + Vec3::X * s * (k as f32 - 1.0) * 0.38;
                wire(&mut m.matt, riser, mid, 0.0032, CREAM);
                for d in [-0.10, 0.10] {
                    wire(&mut m.matt, mid, sail((x + d).clamp(-0.98, 0.98), z), 0.0026, CREAM);
                }
            }
        }
        let grip = seat::TOGGLES * Vec3::new(s, 1.0, 1.0);
        m.matt.tex(Tex::Cloth).capsule(grip - Vec3::X * 0.05, grip + Vec3::X * 0.05, 0.013, 0.013, look.color);
        wire(&mut m.matt, grip, sail(s * 0.72, 0.02), 0.0032, look.color);
        if fancy {
            m.shine.torus_oriented(Vec3::new(s * 0.155, 1.62, 0.035), Quat::from_rotation_x(PI / 2.0), 0.020, 0.005, GOLD);
        }
    }
}

// -------------------------------------------------------------------------------- Montaje y movimiento

pub(super) fn assemble(kit: &mut Kit, e: Entity, piece: Piece, look: &Look) {
    let mut kids: Vec<(Entity, Option<Move>)> = vec![];
    let mut add = |kit: &mut Kit, n: Part, at: Transform, mv: Option<Move>| kids.push((part(kit, piece, n, look, false, at), mv));
    let at = Transform::from_translation;
    match piece {
        Piece::Bike => {
            let bb = seat::BIKE_CRANK;
            add(kit, 1, at(REAR), Some(Move::Wheel));
            add(kit, 2, at(bb), Some(Move::Crank));
            for s in [-1.0, 1.0] {
                add(kit, 3, at(bb), Some(Move::Pedal(s)));
            }
            // Los dos tramos rectos de la cadena, tangentes al plato y al piñón.
            for s in [-1.0f32, 1.0] {
                let (a, b) = (bb + Vec3::new(CHAIN_X, s * COG, 0.0), REAR + Vec3::new(CHAIN_X, s * SPROCKET, 0.0));
                let (from, to) = if s > 0.0 { (b, a) } else { (a, b) };
                add(kit, 4, at(from), Some(Move::Chain(from, (to - from).normalize())));
            }
            add(kit, 5, at(HEAD[0]), Some(Move::Fork));
            add(kit, 6, at(yz(0.72, seat::BIKE_SADDLE_Z)), None);
            // La rueda de delante gira con la horquilla.
            let front = part(kit, piece, 1, look, false, at(FRONT - HEAD[0]));
            let fork = kids[kids.len() - 2].0;
            kit.commands.entity(fork).add_child(front);
            let parts = kids.iter().filter_map(|(k, m)| m.map(|m| (*k, m))).chain([(front, Move::Wheel)]).collect();
            kit.commands.entity(e).insert((Ride { parts, ..default() }, Saddle(kids[kids.len() - 1].0)));
            kit.adopt(e, &kids.iter().map(|k| k.0).collect::<Vec<_>>());
            return;
        }
        Piece::Scooter => add(kit, 1, at(seat::SCOOTER_BARS.with_x(0.0)), Some(Move::Bars)),
        Piece::Plane => {
            add(kit, 1, at(NOSE), Some(Move::Prop));
            for s in [-1.0, 1.0] {
                add(kit, 2, at(Vec3::new(s * 1.55, 1.685, 0.155)), Some(Move::Aileron(s)));
            }
            add(kit, 3, at(yz(0.80, -2.48)), Some(Move::Rudder));
            add(kit, 4, at(yz(0.81, -2.41)), Some(Move::Elevator));
            add(kit, 5, at(seat::PLANE_STICK - Vec3::Y * 0.30), Some(Move::Stick));
        }
        Piece::Canopy => {
            kit.commands.entity(e).insert(Ride { open: 1.0, parts: vec![(e, Move::Canopy)], ..default() });
            return;
        }
        Piece::Canoe => {
            kit.commands.entity(e).insert(Ride::default());
            return;
        }
        _ => return,
    }
    let parts = kids.iter().filter_map(|(k, m)| m.map(|m| (*k, m))).collect();
    kit.commands.entity(e).insert(Ride { parts, power: 0.0, ..default() });
    kit.adopt(e, &kids.iter().map(|k| k.0).collect::<Vec<_>>());
}

#[derive(Component)]
struct Saddle(Entity);

/// Sube o baja el sillín a la altura de quien monta.
pub fn fit_bike(kit: &mut Kit, bike: Entity, rider: Entity) {
    kit.commands.queue(move |world: &mut World| {
        let (Some(s), Some(p)) = (world.get::<Saddle>(bike).map(|s| s.0), world.get::<AvatarParts>(rider).map(|p| p.scale)) else { return };
        if let Some(mut t) = world.get_mut::<Transform>(s) {
            t.translation.y = seat::bike_saddle(p);
        }
    });
}

pub(super) fn turn_parts(time: Res<Time>, mut rides: Query<&mut Ride>, mut parts: Query<&mut Transform>) {
    for mut r in &mut rides {
        if r.power != 0.0 {
            let step = r.power * TAU * time.delta_secs();
            r.prop = (r.prop + step).rem_euclid(TAU);
        }
        for (e, mv) in &r.parts {
            let Ok(mut t) = parts.get_mut(*e) else { continue };
            let steer = r.steer.clamp(-1.0, 1.0);
            match *mv {
                Move::Wheel => t.rotation = Quat::from_rotation_x(r.roll),
                Move::Crank => t.rotation = Quat::from_rotation_x(r.crank),
                Move::Pedal(s) => {
                    let a = r.crank + if s < 0.0 { 0.0 } else { PI };
                    t.translation = seat::BIKE_CRANK + Vec3::new(s * seat::BIKE_PEDAL_X, seat::BIKE_ARM * a.cos(), seat::BIKE_ARM * a.sin());
                    // Acompaña un poco al pie.
                    t.rotation = Quat::from_rotation_x(0.12 - 0.20 * (a - 0.5).cos());
                }
                Move::Chain(from, dir) => {
                    t.rotation = Quat::from_rotation_arc(Vec3::Z, dir);
                    t.translation = from + dir * (r.crank * COG).rem_euclid(LINK);
                }
                Move::Fork => t.rotation = Quat::from_axis_angle((HEAD[0] - HEAD[1]).normalize(), -0.10 * steer),
                Move::Bars => t.rotation = Quat::from_rotation_y(-0.35 * steer),
                Move::Prop => t.rotation = Quat::from_rotation_z(r.prop),
                Move::Aileron(s) => t.rotation = Quat::from_rotation_x(0.45 * steer * s),
                Move::Rudder => t.rotation = Quat::from_rotation_y(0.45 * steer),
                Move::Elevator => t.rotation = Quat::from_rotation_x(-0.40 * r.pitch.clamp(-1.0, 1.0)),
                Move::Stick => t.rotation = Quat::from_rotation_z(0.30 * steer) * Quat::from_rotation_x(0.20 * r.pitch.clamp(-1.0, 1.0)),
                Move::Canopy => {
                    // Se abre como un acordeón: primero sube estirada y luego se llena de aire.
                    let k = r.open.clamp(0.0, 1.0);
                    let wide = smooth(0.35, 1.0, k).max(0.04) * (1.0 + 0.06 * (k * PI * 3.0).sin() * (1.0 - k));
                    t.scale = Vec3::new(wide, smooth(0.0, 0.55, k).max(0.02), wide.max(0.10));
                    t.translation.y = 1.2 * (1.0 - t.scale.y);
                }
            }
        }
    }
}
