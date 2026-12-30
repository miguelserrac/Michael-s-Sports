//! Lo que va en la mano, y bolas y dianas pequeñas.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::strand::{Strand, strand};
use super::*;
use crate::geo::*;
use crate::kit::Kit;
use crate::textures::Tex;

/// Largo de una flecha, con el origen en el culatín.
pub const ARROW: f32 = 0.62;
/// Radio del disco volador.
pub const DISC_R: f32 = 0.135;

/// Radio de cada bola.
pub mod radius {
    pub const BOWLING: f32 = 0.108;
    pub const TENNIS: f32 = 0.040;
    pub const TABLE: f32 = 0.026;
    pub const GOLF: f32 = 0.028;
    pub const BASKET: f32 = 0.120;
    pub const BASEBALL: f32 = 0.042;
}

/// Sólido de revolución sobre el eje Y con dibujo nítido: `f(v)` da `(radio, altura)`.
pub(super) fn turn(g: &mut Geo, nu: usize, nv: usize, f: impl Fn(f32) -> (f32, f32), c: Color) {
    g.surface(nu, nv, true, |u, v| { let (r, y) = f(v); let a = -u * TAU; Vec3::new(r * a.cos(), y, r * a.sin()) }, |_, _| c);
}

/// Vara entre dos alturas con las puntas redondeadas.
pub(super) fn rod(g: &mut Geo, y: [f32; 2], r: [f32; 2], nu: usize, nv: usize, c: Color) {
    let round = r[0].max(r[1]) * 0.6;
    turn(g, nu, nv, |v| {
        let h = y[0] + (y[1] - y[0]) * v;
        let near = ((h - y[0]).min(y[1] - h) / round).clamp(0.0, 1.0);
        ((r[0] + (r[1] - r[0]) * v) * (1.0 - (1.0 - near).powi(2)).sqrt(), h)
    }, c);
}

/// Curva suave por los puntos `(altura, valor)`.
pub(super) fn profile(rows: &[(f32, f32)], y: f32) -> f32 {
    let n = rows.len() - 1;
    let i = rows[1..n].iter().take_while(|r| r.0 <= y).count();
    let slope = |a: usize, b: usize| (rows[b].1 - rows[a].1) / (rows[b].0 - rows[a].0);
    let ((y0, a), (y1, b), w) = (rows[i], rows[i + 1], rows[i + 1].0 - rows[i].0);
    let (m0, m1) = (slope(i.saturating_sub(1), i + 1) * w, slope(i, (i + 2).min(n)) * w);
    let t = ((y - y0) / (y1 - y0)).clamp(0.0, 1.0);
    let (t2, t3) = (t * t, t * t * t);
    a * (2.0 * t3 - 3.0 * t2 + 1.0) + m0 * (t3 - 2.0 * t2 + t) + b * (3.0 * t2 - 2.0 * t3) + m1 * (t3 - t2)
}

/// Los mismos puntos unidos con una curva, `k` tramos entre cada dos.
pub(super) fn bend(pts: &[Vec3], k: usize) -> Vec<Vec3> {
    let n = pts.len() - 1;
    let axis = |f: fn(&Vec3) -> f32| pts.iter().enumerate().map(|(i, p)| (i as f32, f(p))).collect::<Vec<_>>();
    let (x, y, z) = (axis(|p| p.x), axis(|p| p.y), axis(|p| p.z));
    (0..=n * k).map(|i| { let t = i as f32 / k as f32; Vec3::new(profile(&x, t), profile(&y, t), profile(&z, t)) }).collect()
}

/// Alambre fino: cuerdas y radios.
pub(super) fn wire(g: &mut Geo, a: Vec3, b: Vec3, r: f32, c: Color) {
    let q = Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y));
    g.surface(5, 1, true, |u, v| { let t = -u * TAU; a.lerp(b, v) + q * Vec3::new(t.cos() * r, 0.0, t.sin() * r) }, |_, _| c);
}

/// Empuñadura encintada: una espiral con relieve.
fn wrap(g: &mut Geo, y: [f32; 2], r: f32, c: Color) {
    g.tex(Tex::Cloth);
    let turns = (y[1] - y[0]) / 0.022;
    g.surface(12, (turns * 7.0) as usize, true, |u, v| {
        let a = -u * TAU;
        let ridge = ((v * turns + u) * TAU).sin();
        let end = (v.min(1.0 - v) * 14.0).min(1.0);
        Vec3::new(a.cos(), 0.0, a.sin()) * (r + 0.0011 * ridge) * (0.80 + 0.20 * end) + Vec3::Y * (y[0] + (y[1] - y[0]) * v)
    }, |_, _| c);
    let c = darken(c, 0.15);
    g.ellipsoid_res(Vec3::Y * y[0], Vec3::new(r * 1.12, r * 0.6, r * 1.12), c, 12, 6);
    g.tex(Tex::Plain);
}

/// Costura cerrada como la de una pelota de tenis o de béisbol.
fn seam(r: f32) -> Vec<Vec3> {
    (0..=72)
        .map(|i| {
            let t = i as f32 / 72.0 * TAU;
            const A: f32 = 0.70;
            let (b, c) = (1.0 - A, 2.0 * (A * (1.0 - A)).sqrt());
            Vec3::new(A * t.cos() + b * (3.0 * t).cos(), A * t.sin() - b * (3.0 * t).sin(), c * (2.0 * t).sin()).normalize() * r
        })
        .collect()
}

pub(super) fn model(piece: Piece, look: &Look, m: &mut Model) {
    let fancy = look.skin != Skin::Standard;
    let trim = look.trim();
    match piece {
        Piece::BowlingBall => {
            let r = radius::BOWLING;
            // Remolinos de resina: vetas de su color sobre un tono más oscuro.
            let deep = if fancy { mix(NIGHT, look.color, 0.2) } else { darken(look.color, 0.30) };
            m.clad_by(Tex::Plain, |p| {
                let q = p / r;
                let k = (q.x * 3.1 + 2.0 * (q.y * 2.3 + q.z).sin()).sin() * (q.z * 2.7 + 1.6 * (q.x * 2.9).cos()).sin();
                let c = mix(look.color, deep, smooth(-0.15, 0.35, k));
                if fancy { let c = mix(c, if look.skin == Skin::Legend { PEARL } else { NIGHT }, smooth(0.0, -0.4, k)); if look.skin == Skin::Legend { mix(c, GOLD, smooth(0.42, 0.52, k)) } else { c } } else { mix(c, lighten(look.color, 0.35), smooth(-0.35, -0.75, k)) }
            }, |g| { g.ellipsoid_res(Vec3::ZERO, Vec3::splat(r), CREAM, 100, 64); });
            // Los agujeros quedan del lado de los dedos.
            m.matt.tex(Tex::Plain);
            for (x, y) in [(-0.16, 0.13), (-0.16, -0.13), (0.30, 0.0)] {
                let n = Vec3::new(-0.93, y, x).normalize();
                let q = Quat::from_rotation_arc(Vec3::Y, n);
                m.matt.append(Geo::new().lathe(Vec3::ZERO, &[(0.0155, 0.0), (0.0150, 0.0010), (0.0128, 0.0008), (0.0125, 0.0003), (0.0, 0.0003)], 18, hex(0x15161c)), Transform::from_translation(n * r).with_rotation(q));
            }
            if fancy {
                m.shine.torus(Vec3::ZERO, r * 0.998, 0.0022, GOLD);
            }
        }
        Piece::Pin => {
            // Perfil reglamentario, estirado con cariño: base, panza, cuello y cabeza.
            let rows = [(0.0, 0.026), (0.03, 0.036), (0.10, 0.057), (0.118, 0.0605), (0.16, 0.056), (0.215, 0.036), (0.25, 0.0235), (0.275, 0.0225), (0.31, 0.0285), (0.35, 0.0322), (0.385, 0.030)];
            let stripe = if fancy { GOLD } else { look.color };
            m.clad_by(Tex::Plain, |p| {
                if (0.232..0.246).contains(&p.y) || (0.262..0.276).contains(&p.y) { stripe } else if look.skin == Skin::Legend && p.y < 0.02 { GOLD } else if fancy && p.y < 0.03 { NIGHT } else { hex(0xfbf8f0) }
            }, |g| turn(g, 28, 77, |v| {
                let y = v * 0.385;
                (if y > 0.35 { 0.0322 * (1.0 - ((y - 0.35) / 0.035).powi(2)).max(0.0).sqrt() } else { profile(&rows, y) }, y)
            }, CREAM));
            m.matt.tex(Tex::Plain).lathe(Vec3::ZERO, &[(0.0, 0.0), (0.026, 0.0)], 24, hex(0xd8d2c4));
            if fancy {
                m.shine.torus(Vec3::Y * 0.254, 0.0245, 0.003, GOLD);
            }
        }
        Piece::Racket => {
            let (up, h, w) = (0.47, 0.172, 0.132);
            wrap(&mut m.matt, [-0.115, 0.075], 0.0175, look.grip());
            let hoop = |a: f32| Vec3::new(0.0, up - h * a.cos(), w * a.sin());
            m.coated(Tex::Plain, look, |p| Vec2::new(p.z / 0.30, p.y / 0.21), |_| look.color, |g| {
                let ring: Vec<Vec3> = (0..=64).map(|i| hoop(i as f32 / 64.0 * TAU)).collect();
                g.tube(&ring, 0.0105, CREAM);
                // El corazón: dos brazos que nacen del mango y abrazan el aro.
                for s in [-1.0, 1.0] {
                    let to = hoop(s * 0.62);
                    let path: Vec<Vec3> = (0..=10).map(|i| {
                        let k = i as f32 / 10.0;
                        Vec3::new(0.0, 0.07 + (to.y - 0.07) * k, s * 0.006 + (to.z - s * 0.006) * k.powf(1.5))
                    }).collect();
                    g.tube(&path, 0.0098, CREAM);
                }
            });
            m.matt.tex(Tex::Plain).cylinder(Vec3::Y * 0.066, 0.0195, 0.016, 0.004, trim);
            let string = if look.skin == Skin::Legend { hex(0xf1cf6a) } else { hex(0xfdfbf2) };
            for i in 0..9 {
                let z = (i as f32 - 4.0) * 0.0285;
                let y = h * (1.0 - (z / w).powi(2)).max(0.0).sqrt();
                wire(&mut m.matt, Vec3::new(0.0009, up - y, z), Vec3::new(0.0009, up + y, z), 0.0021, string);
            }
            for i in 0..11 {
                let y = (i as f32 - 5.0) * 0.0305;
                let z = w * (1.0 - (y / h).powi(2)).max(0.0).sqrt();
                wire(&mut m.matt, Vec3::new(-0.0009, up + y, -z), Vec3::new(-0.0009, up + y, z), 0.0021, string);
            }
            if fancy {
                m.shine.cylinder(Vec3::Y * 0.066, 0.0202, 0.016, 0.004, GOLD);
                m.shine.tube(&(0..=14).map(|i| hoop(PI - 0.5 + i as f32 / 14.0) + Vec3::Y * 0.0045).collect::<Vec<_>>(), 0.0092, GOLD);
            }
        }
        Piece::TennisBall => {
            let r = radius::TENNIS;
            m.matt.tex(Tex::Velvet).ellipsoid_res(Vec3::ZERO, Vec3::splat(r), hex(0xd8ee3c), 28, 18);
            m.matt.tex(Tex::Plain).tube(&seam(r * 0.985), 0.0021, hex(0xfafbf0));
        }
        Piece::Paddle => {
            wrap(&mut m.matt, [-0.055, 0.045], 0.0145, if fancy { look.grip() } else { hex(0xb97f4a) });
            let up = 0.15;
            // Contorno de la hoja: redonda, con los hombros recogidos hacia el mango.
            let edge = |a: f32| {
                let low = (a.cos()).max(0.0).powi(3);
                Vec2::new(a.sin() * (0.080 - 0.018 * low), up - a.cos() * (0.084 + 0.012 * low))
            };
            let plate = |g: &mut Geo, x: f32, thick: f32, k: f32, c: Color| {
                let rim: Vec<Vec2> = (0..44).map(|i| { let p = edge(i as f32 / 44.0 * TAU); Vec2::new(p.x, p.y - up) * k }).collect();
                g.prism(&rim, thick, Transform::from_xyz(x, up, 0.0).with_rotation(Quat::from_rotation_y(-PI / 2.0)), c);
            };
            m.matt.tex(Tex::Wood);
            plate(&mut m.matt, 0.0, 0.008, 1.0, hex(0xd9a866));
            m.matt.tex(Tex::Plain);
            plate(&mut m.matt, 0.0055, 0.004, 0.975, if fancy { mix(look.color, NIGHT, 0.12) } else { look.color });
            plate(&mut m.matt, -0.0055, 0.004, 0.975, if look.skin == Skin::Legend { PEARL } else { INK });
            // Banda del canto y hombros de madera.
            m.matt.tex(Tex::Wood).capsule(Vec3::Y * 0.035, Vec3::Y * 0.078, 0.0135, 0.017, hex(0xc98f52));
            let band: Vec<Vec3> = (4..=40).map(|i| { let p = edge(i as f32 / 44.0 * TAU); Vec3::new(0.0, p.y, p.x) }).collect();
            m.matt.tex(Tex::Plain).tube(&band, 0.0042, trim);
            if look.skin == Skin::Legend {
                for (x, c) in [(-0.0076, GOLD), (0.0076, PEARL)] {
                    let wave: Vec<Vec3> = (0..=20).map(|i| { let k = i as f32 / 20.0 * 2.0 - 1.0; Vec3::new(x, up + 0.016 * (k * PI * 1.5).sin(), k * 0.064) }).collect();
                    m.matt.tube(&wave, 0.0024, c);
                }
            }
            if fancy {
                m.shine.tube(&band[8..29], 0.0047, GOLD);
            }
        }
        Piece::TableBall => { m.matt.tex(Tex::Plain).ellipsoid_res(Vec3::ZERO, Vec3::splat(radius::TABLE), hex(0xff9a2e), 22, 14); }
        Piece::GolfBall => {
            // Hoyuelos de verdad: la superficie se hunde un pelo.
            let r = radius::GOLF;
            m.matt.tex(Tex::Plain).surface(60, 40, true, |u, v| {
                let d = sphere_dir(u, v);
                let k = (u * TAU * 13.0).cos() * ((v - 0.5) * PI * 13.0).cos() * (1.0 - d.y * d.y).sqrt();
                d * r * (1.0 - 0.028 * k.max(0.0))
            }, |_, _| hex(0xfcfcf8));
            m.matt.torus(Vec3::ZERO, r * 0.985, 0.0014, look.color);
        }
        Piece::Flag => {
            m.matt.tex(Tex::Plain);
            rod(&mut m.matt, [0.0, 2.15], [0.014, 0.010], 10, 24, CREAM);
            // La tela ya va movida por la brisa.
            let cloth = |k: f32, y: f32| Vec3::new(0.05 * (k * 5.2 + y * 1.6).sin() * k, y - 0.05 * k * k, 0.01 + 0.52 * k);
            for flip in [false, true] {
                m.coated(Tex::Cloth, look, |p| Vec2::new(p.y / 0.5, p.z / 0.30), |_| look.color, |g| {
                    g.surface(22, 10, false, |u, v| { let k = if flip { 1.0 - u } else { u }; cloth(k, 1.72 + (0.40 - 0.10 * k) * v + 0.05 * k) + Vec3::X * if flip { -0.001 } else { 0.001 } }, |_, _| CREAM);
                });
            }
            m.shine.sphere(Vec3::Y * 2.165, 0.026, GOLD);
        }
        Piece::Disc => {
            let r = DISC_R;
            let profile = [(0.0, 0.010), (0.45, 0.0098), (0.74, 0.0080), (0.90, 0.0040), (0.985, -0.0030), (1.0, -0.0085), (0.985, -0.0135), (0.955, -0.0140), (0.935, -0.0110), (0.915, 0.0010), (0.86, 0.0045), (0.5, 0.0060), (0.0, 0.0062)];
            m.clad_by(Tex::Plain, |p| {
                let k = p.xz().length() / r;
                let a = p.z.atan2(p.x) / TAU;
                match look.skin {
                    Skin::Standard => if (0.62..0.72).contains(&k) || (k < 0.40 && k > 0.33) { CREAM } else { look.color },
                    Skin::Pro => if (a * 6.0 + k * 1.2 + 0.03).rem_euclid(1.0) < 0.31 && k > 0.3 && k < 0.9 { look.color } else { NIGHT },
                    Skin::Legend => { let w = (a * 5.0 + 1.44 * k + 0.02).rem_euclid(1.0); if k > 0.93 || k < 0.2 { GOLD } else if w < 0.22 { look.color } else if w < 0.32 { GOLD } else { PEARL } }
                }
            }, |g| { g.surface(100, 60, true, |u, v| {
                let x = v * (profile.len() - 1) as f32;
                let i = (x as usize).min(profile.len() - 2);
                let (a, b) = (profile[i], profile[i + 1]);
                let k = x - i as f32;
                let (q, y) = (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
                // La malla se retuerce con las aspas, y sus bordes salen limpios.
                let t = (u - q * match look.skin { Skin::Standard => 0.0, Skin::Pro => 1.2 / 6.0, Skin::Legend => 1.44 / 5.0 }) * TAU;
                Vec3::new(q * r * t.cos(), y, q * r * t.sin())
            }, |_, _| CREAM); });
            if fancy {
                m.shine.torus(Vec3::Y * 0.0098, r * 0.55, 0.0016, GOLD);
            }
        }
        Piece::Basketball => {
            let r = radius::BASKET;
            let leather = match look.skin { Skin::Standard => hex(0xe0752f), Skin::Pro => NIGHT, Skin::Legend => PEARL };
            m.clad_by(Tex::Cloth, |p| if look.skin == Skin::Standard { leather } else if p.x.abs() * 0.85 > p.yz().length() * (0.62 + 0.26 * (2.0 * p.z.atan2(p.y)).cos()) { look.color } else { leather }, |g| { g.ellipsoid_res(Vec3::ZERO, Vec3::splat(r), leather, if fancy { 110 } else { 44 }, if fancy { 72 } else { 30 }); });
            let line = if fancy { GOLD } else { hex(0x2a2320) };
            m.matt.tex(Tex::Plain);
            let circle = |f: &dyn Fn(f32) -> Vec3| (0..=56).map(|i| f(i as f32 / 56.0 * TAU).normalize() * r * 0.995).collect::<Vec<_>>();
            m.matt.tube(&circle(&|t| Vec3::new(t.cos(), t.sin(), 0.0)), 0.0032, line);
            m.matt.tube(&circle(&|t| Vec3::new(0.0, t.cos(), t.sin())), 0.0032, line);
            for s in [-1.0, 1.0] {
                m.matt.tube(&circle(&|t| Vec3::new(s * (0.62 + 0.26 * (2.0 * t).cos()), 0.85 * t.cos(), 0.85 * t.sin())), 0.0032, line);
            }
        }
        Piece::Baseball => {
            let r = radius::BASEBALL;
            m.matt.tex(Tex::Skin).ellipsoid_res(Vec3::ZERO, Vec3::splat(r), hex(0xfaf6ea), 28, 18);
            m.matt.tex(Tex::Plain);
            let line = seam(r);
            for i in 0..line.len() - 1 {
                let (p, q) = (line[i], line[i + 1]);
                let n = p.normalize();
                let along = (q - p).normalize_or(Vec3::X);
                let across = n.cross(along) * 0.0062;
                wire(&mut m.matt, p + across + along * 0.0015, p, 0.0009, hex(0xd8343a));
                wire(&mut m.matt, p - across + along * 0.0015, p, 0.0009, hex(0xd8343a));
            }
        }
        Piece::Bat => {
            wrap(&mut m.matt, [-0.115, 0.095], 0.0150, look.grip());
            m.matt.tex(Tex::Wood).ellipsoid_res(Vec3::Y * -0.122, Vec3::new(0.026, 0.013, 0.026), hex(0xc98f52), 18, 8);
            m.coated(Tex::Wood, look, |p| Vec2::new(p.x / 0.09, p.y / 0.26), |p| {
                if (0.285..0.30).contains(&p.y) || (0.31..0.316).contains(&p.y) || (0.655..0.665).contains(&p.y) { look.color } else { hex(0xe0b06a) }
            }, |g| turn(g, 22, 64, |v| {
                let y = 0.09 + v * 0.62;
                let r = 0.0145 + 0.0235 * smooth(0.12, 0.48, y);
                (r * (1.0 - ((v - 0.95) / 0.05).max(0.0).powi(2)).max(0.0).sqrt(), y)
            }, CREAM));
            if fancy {
                m.shine.cylinder(Vec3::Y * 0.098, 0.0175, 0.012, 0.003, GOLD);
                m.shine.lathe(Vec3::Y * 0.66, &[(0.0386, 0.0), (0.0394, 0.003), (0.0394, 0.009), (0.0386, 0.012)], 22, GOLD);
            }
        }
        Piece::Sword => {
            wrap(&mut m.matt, [-0.085, 0.060], 0.0175, look.grip());
            m.matt.tex(Tex::Plain).ellipsoid_res(Vec3::Y * -0.098, Vec3::new(0.026, 0.022, 0.026), trim, 18, 10);
            // Guarda acolchada y hoja de espuma, gorda y blandita.
            m.clad_by(Tex::Cloth, |_| if fancy { NIGHT } else { look.color }, |g| { g.torus(Vec3::Y * 0.082, 0.045, 0.0165, CREAM); });
            m.matt.tex(Tex::Cloth).cylinder(Vec3::Y * 0.070, 0.044, 0.024, 0.008, trim);
            // La malla gira con la franja: así el borde de la espiral queda limpio.
            const TURN: f32 = 0.17;
            m.coated(Tex::Cloth, look, |p| Vec2::new(p.x / 0.085, p.y / 0.19), |p| if (p.x.atan2(p.z) / TAU + p.y / TURN + 0.013).rem_euclid(1.0) < 0.37 { CREAM } else { look.color }, |g| {
                g.surface(28, 72, true, |u, v| {
                    let y = 0.095 + v * 0.735;
                    let tip = ((y - 0.79) / 0.04).clamp(0.0, 1.0);
                    let r = (0.0300 + 0.0035 * v) * (1.0 - tip * tip).max(0.0).sqrt();
                    let a = (u - y / TURN) * TAU;
                    Vec3::new(a.sin() * r, y, a.cos() * r)
                }, |_, _| CREAM);
            });
            if fancy {
                m.shine.torus(Vec3::Y * 0.098, 0.031, 0.006, GOLD);
            }
        }
        Piece::Driver | Piece::Iron | Piece::Wedge | Piece::Putter => club(piece, look, m),
        Piece::Bow => {
            wrap(&mut m.matt, [-0.060, 0.055], 0.0165, look.grip());
            // Palas recurvadas en el plano XY; la cuerda queda hacia +X, del lado del arquero.
            for s in [-1.0f32, 1.0] {
                m.coated(Tex::Wood, look, |p| Vec2::new(p.x / 0.3, p.y / 0.22), |p| if (0.36..0.40).contains(&p.y.abs()) { CREAM } else { look.color }, |g| {
                    let path: Vec<Vec3> = (0..=26).map(|i| { let k = i as f32 / 26.0; limb(k) * Vec3::new(1.0, s, 1.0) }).collect();
                    g.tube_tapered(&path, |k| 0.0165 - 0.0085 * k, CREAM);
                });
                m.shine.cylinder(limb(1.0) * Vec3::new(1.0, s, 1.0) - Vec3::Y * 0.012, 0.0115, 0.024, 0.005, if fancy { GOLD } else { STEEL });
            }
            m.shine.capsule(Vec3::new(0.0, 0.075, 0.0), Vec3::new(-0.030, 0.075, 0.022), 0.0055, 0.0045, if fancy { GOLD } else { STEEL });
        }
        Piece::Arrow => {
            m.coated(Tex::Wood, look, |p| Vec2::new(p.x, p.y / 0.2), |_| hex(0xe3bd80), |g| rod(g, [0.0, ARROW - 0.03], [0.0058, 0.0058], 8, 24, CREAM));
            m.shine.lathe(Vec3::Y * (ARROW - 0.045), &[(0.0, 0.0), (0.0085, 0.0), (0.0085, 0.012), (0.0, 0.045)], 12, if fancy { GOLD } else { STEEL });
            m.matt.tex(Tex::Cloth);
            for k in 0..3 {
                let q = Quat::from_rotation_y(k as f32 / 3.0 * TAU);
                let c = if k == 0 { trim } else { look.color };
                let vane = [Vec2::new(0.004, 0.018), Vec2::new(0.032, 0.022), Vec2::new(0.034, 0.075), Vec2::new(0.004, 0.125)];
                m.matt.prism(&vane, 0.0028, Transform::from_rotation(q), c);
            }
        }
        Piece::Oar => {
            // Centro de la pala entre las dos manos: la derecha agarra a −0,23.
            let mid = crate::avatar::stances::PADDLE_GRIP * 0.5;
            m.shine.tube(&[Vec3::Y * (mid - 0.72), Vec3::Y * mid, Vec3::Y * (mid + 0.72)], 0.0135, if fancy { GOLD } else { STEEL });
            for y in [0.0, 2.0 * mid] {
                wrap(&mut m.matt, [y - 0.055, y + 0.055], 0.0165, look.grip());
            }
            for s in [-1.0f32, 1.0] {
                m.matt.tex(Tex::Plain).torus(Vec3::Y * (mid + s * 0.53), 0.017, 0.006, RUBBER);
                m.coated(Tex::Plain, look, |p| Vec2::new(p.x / 0.25, (p.y - mid) / 0.26), |p| if ((p.y - mid).abs() - 0.98).abs() < 0.022 { CREAM } else { look.color }, |g| {
                    let flat = |u: f32, v: f32| {
                        // Hoja con nervio y algo cóncava; la otra, igual.
                        let k = v;
                        let w = 0.088 * (k * PI).sin().max(0.0).powf(0.55) * (0.72 + 0.28 * k);
                        let a = -u * TAU * s;
                        let x = a.cos() * w;
                        Vec3::new(x + 0.0, 0.70 + 0.44 * k, a.sin() * (0.006 + 0.007 * (1.0 - k)) + 0.05 * (x / 0.09).powi(2) * 0.25 - 0.012 * (k * PI).sin())
                    };
                    g.surface(28, 26, true, |u, v| { let p = flat(u, v); Vec3::new(p.x, mid + s * p.y, p.z) }, |_, _| CREAM);
                });
            }
        }
        Piece::TowHandle => {
            // Barra que se agarra a dos manos, con el triángulo de cuerda hacia el lado de la lancha.
            m.matt.tex(Tex::Plain);
            for y in [0.0, 0.13] {
                wrap(&mut m.matt, [y - 0.055, y + 0.055], 0.0165, look.grip());
            }
            rod(&mut m.matt, [-0.085, 0.215], [0.0135, 0.0135], 12, 10, look.color);
            m.matt.tex(Tex::Cloth);
            for y in [-0.075, 0.205] {
                m.matt.tube(&[Vec3::new(0.0, y, 0.0), Vec3::new(0.0, 0.065, -0.30)], 0.007, trim);
            }
            m.shine.torus_oriented(Vec3::new(0.0, 0.065, -0.315), Quat::from_rotation_z(PI / 2.0), 0.018, 0.005, STEEL);
        }
        Piece::Balloon => {
            m.coated(Tex::Plain, look, |p| Vec2::new(p.x / 0.62, p.y / 0.42), |_| look.color, |g| turn(g, 30, 30, |v| {
                let a = (v - 0.5) * PI;
                let low = smooth(0.1, -1.0, a.sin());
                (0.30 * a.cos() * (1.0 - 0.22 * low), 0.36 * a.sin() * (1.0 + 0.10 * low))
            }, CREAM));
            m.matt.tex(Tex::Plain).lathe(Vec3::Y * -0.432, &[(0.036, 0.0), (0.028, 0.012), (0.010, 0.030), (0.016, 0.044)], 14, darken(look.color, 0.12));
            let cord: Vec<Vec3> = (0..=18).map(|i| { let k = i as f32 / 18.0; Vec3::new(0.022 * (k * 9.0).sin() * k, -0.43 - 0.75 * k, 0.016 * (k * 7.0).cos() * k) }).collect();
            m.matt.tube(&cord, 0.0035, CREAM);
        }
        Piece::Phone => {
            // Un poco más grande que el de verdad, para que se lea desde el sofá.
            let c = if fancy { NIGHT } else { mix(look.color, INK, 0.15) };
            m.matt.tex(Tex::Plain).rounded_box(Vec3::Y * 0.035, Vec3::new(0.0075, 0.106, 0.052), 0.0072, c);
            // Pantalla hacia fuera de la palma, con el botón grande.
            m.matt.tex(Tex::Lamp).rounded_box(Vec3::new(0.0072, 0.035, 0.0), Vec3::new(0.0016, 0.097, 0.0455), 0.0015, hex(0x17324a));
            m.matt.append(Geo::new().tex(Tex::Lamp).cylinder(Vec3::ZERO, 0.031, 0.002, 0.0009, look.color), Transform::from_xyz(0.0086, 0.020, 0.0).with_rotation(Quat::from_rotation_z(-PI / 2.0)));
            for y in [0.088, 0.103] {
                m.matt.tex(Tex::Lamp).rounded_box(Vec3::new(0.0090, y, 0.0), Vec3::new(0.0008, 0.0035, if y > 0.1 { 0.022 } else { 0.030 }), 0.0007, hex(0xd9f3ff));
            }
            m.matt.tex(Tex::Plain).rounded_box(Vec3::new(-0.0082, 0.112, 0.024), Vec3::new(0.0028, 0.017, 0.017), 0.0026, darken(c, 0.25));
            for y in [0.104, 0.120] {
                m.matt.ball(Vec3::new(-0.0108, y, 0.024), 0.0055, hex(0x10141c));
            }
        }
        _ => {}
    }
}

/// Punto de la pala de arriba: `k` va de la empuñadura a la punta.
fn limb(k: f32) -> Vec3 {
    let back = -0.030 * (k * PI).sin() + 0.17 * smooth(0.12, 0.92, k) - 0.030 * smooth(0.86, 1.0, k);
    Vec3::new(back, 0.045 + 0.565 * k, 0.0)
}

fn club(piece: Piece, look: &Look, m: &mut Model) {
    let fancy = look.skin != Skin::Standard;
    let steel = if fancy { GOLD } else { STEEL };
    let putt = piece == Piece::Putter;
    let ball = crate::avatar::stances::golf_ball(putt);
    let down = ball - crate::avatar::stances::golf_hands(putt);
    let far = down.length();
    let d = down / far;
    // Ejes de la cabeza vistos desde la varilla: la cara hacia +X, la suela en horizontal.
    let back = Vec3::X.cross(d);
    let seen = |w: Vec3| Vec3::new(w.x, w.dot(d), w.dot(back));
    let (up, toe) = (seen(Vec3::Y), seen(Vec3::Z));
    let head = Transform::from_translation(Vec3::Y * (far - 0.004)).with_rotation(Quat::from_mat3(&Mat3::from_cols(Vec3::X, up, toe)));
    wrap(&mut m.matt, [-0.135, 0.085], 0.0155, look.grip());
    m.shine.tube_tapered(&[Vec3::Y * 0.08, Vec3::Y * 0.3, head.transform_point(Vec3::new(-0.012, 0.055, -0.045))], |k| 0.0085 - 0.002 * k, STEEL);
    m.matt.tex(Tex::Plain).cylinder(Vec3::Y * 0.080, 0.0165, 0.014, 0.004, look.trim());
    let uv = |p: Vec3| Vec2::new(p.x / 0.12, p.z / 0.11);
    let mut body = Model::default();
    match piece {
        Piece::Driver => {
            body.coated(Tex::Plain, look, uv, |_| look.color, |g| {
                g.surface(30, 20, true, |u, v| {
                    let s = sphere_dir(u, v);
                    // Cara plana y panza hacia atrás.
                    Vec3::new((s.x * 0.058 - 0.044).min(-0.004), 0.008 + s.y * if s.y > 0.0 { 0.036 } else { 0.030 }, s.z * 0.066)
                }, |_, _| CREAM);
            });
            body.shine.rounded_box(Vec3::new(-0.004, 0.006, 0.0), Vec3::new(0.0035, 0.024, 0.047), 0.003, steel);
            body.shine.capsule(Vec3::new(-0.012, 0.030, -0.043), Vec3::new(-0.012, 0.060, -0.046), 0.0125, 0.0095, STEEL);
        }
        Piece::Iron | Piece::Wedge => {
            // Hoja inclinada: más, en el wedge.
            let loft = if piece == Piece::Iron { 0.45 } else { 0.85 };
            let blade = [Vec2::new(-0.050, -0.026), Vec2::new(0.040, -0.030), Vec2::new(0.058, -0.012), Vec2::new(0.056, 0.030), Vec2::new(0.036, 0.040), Vec2::new(-0.040, 0.006), Vec2::new(-0.052, -0.006)];
            let q = Quat::from_rotation_z(loft) * Quat::from_rotation_y(-PI / 2.0);
            let flip: Vec<Vec2> = blade.iter().map(|p| Vec2::new(p.x, p.y)).collect();
            body.shine.prism(&flip, 0.011, Transform::from_xyz(-0.012, 0.004, 0.0).with_rotation(q), STEEL);
            body.coated(Tex::Plain, look, uv, |_| look.color, |g| { g.rounded_box_q(Vec3::new(-0.021, 0.002, 0.012), Quat::from_rotation_z(loft), Vec3::new(0.004, 0.013, 0.032), 0.0035, CREAM); });
            // Estrías de la cara.
            for i in 0..4 {
                let y = -0.014 + i as f32 * 0.009;
                let n = Quat::from_rotation_z(loft);
                wire(&mut body.matt, Vec3::new(-0.012, 0.004, 0.0) + n * Vec3::new(0.0056, y, -0.026), Vec3::new(-0.012, 0.004, 0.0) + n * Vec3::new(0.0056, y, 0.040), 0.0011, INK);
            }
            body.shine.capsule(Vec3::new(-0.012, 0.000, -0.046), Vec3::new(-0.012, 0.058, -0.047), 0.0105, 0.0088, steel);
        }
        _ => {
            // Mazo con línea para apuntar.
            body.coated(Tex::Plain, look, uv, |_| look.color, |g| { g.rounded_box(Vec3::new(-0.030, -0.008, 0.0), Vec3::new(0.024, 0.013, 0.050), 0.011, CREAM); });
            body.shine.rounded_box(Vec3::new(-0.004, -0.006, 0.0), Vec3::new(0.004, 0.017, 0.056), 0.0035, steel);
            body.matt.tex(Tex::Plain).rounded_box(Vec3::new(-0.030, 0.0056, 0.0), Vec3::new(0.022, 0.0012, 0.003), 0.001, CREAM);
            body.shine.capsule(Vec3::new(-0.010, 0.002, -0.044), Vec3::new(-0.012, 0.055, -0.045), 0.0085, 0.0075, steel);
        }
    }
    m.matt.append(&body.matt, head);
    m.shine.append(&body.shine, head);
    m.coat.append(&body.coat, head);
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Arco en la mano: su cuerda y su flecha.
#[derive(Component)]
pub struct Bow {
    /// Con la flecha puesta en la cuerda. Al soltarla el deporte, se pone a `false` y la flecha
    /// que vuela es otra pieza.
    pub loaded: bool,
    string: Entity,
    arrow: Entity,
    /// Cuánto se ha tensado, y a qué velocidad vibra la cuerda al soltarla.
    draw: f32,
    speed: f32,
    /// Giro en el puño para que la cuerda mire a la mano que tensa.
    turn: f32,
}

pub(super) fn string_bow(kit: &mut Kit, bow: Entity, look: Look) {
    let string = strand(kit, 3, if look.skin == Skin::Standard { CREAM } else { GOLD });
    let arrow = super::spawn(kit, Piece::Arrow, look, Transform::IDENTITY);
    kit.adopt(bow, &[string, arrow]);
    kit.commands.entity(bow).insert(Bow { loaded: true, string, arrow, draw: 0.0, speed: 0.0, turn: 0.0 });
}

/// La cuerda va de punta a punta pasando por los dedos que la tensan; al soltarla, vibra.
pub(super) fn bowstrings(time: Res<Time>, mut bows: Query<(&mut Bow, &mut Transform, Option<&Held>)>, archers: Query<(&AvatarAnim, &AvatarParts)>, mut strands: Query<&mut Strand>, mut arrows: Query<(&mut Transform, &mut Visibility), Without<Bow>>) {
    let dt = time.delta_secs().min(0.05);
    for (mut bow, mut at, held) in &mut bows {
        let brace = limb(1.0).x;
        let hand = held.and_then(|h| archers.get(h.by).ok()).and_then(|(a, p)| a.nock().map(|d| d / p.scale));
        let turn = hand.map_or(0.0, |d| f32::atan2(-d.z, d.x));
        let turn = bow.turn + (turn - bow.turn) * (1.0 - (-if hand.is_some() { 16.0 } else { 3.0 } * dt).exp());
        if (turn - bow.turn).abs() > 1e-5 {
            bow.turn = turn;
            at.rotation = Quat::from_rotation_y(turn);
        }
        let pull = hand.map(|d| (d.length() - 0.02 - brace).max(0.0));
        let (mut x, mut speed) = (bow.draw, bow.speed);
        match pull {
            Some(p) => (x, speed) = (p, 0.0),
            None => {
                for _ in 0..4 {
                    speed += (-x * 9000.0 - speed * 34.0) * dt / 4.0;
                    speed = speed.clamp(-9.0, 9.0);
                    x += speed * dt / 4.0;
                }
            }
        }
        if (bow.draw, bow.speed) != (x, speed) {
            (bow.draw, bow.speed) = (x, speed);
        }
        let nock = Vec3::new(brace + x, 0.0, 0.0);
        if let Ok(mut s) = strands.get_mut(bow.string) {
            let to = [limb(1.0), nock, limb(1.0) * Vec3::new(1.0, -1.0, 1.0)];
            if s.points.iter().zip(to).any(|(a, b)| a.0 != b) {
                s.points = to.iter().map(|p| (*p, 0.0032)).collect();
            }
        }
        if let Ok((mut t, mut v)) = arrows.get_mut(bow.arrow) {
            // Sale por encima del puño, apoyada en el reposaflechas.
            let rest = Vec3::new(-0.02, 0.080, 0.022);
            *t = Transform::from_translation(nock).with_rotation(Quat::from_rotation_arc(Vec3::Y, (rest - nock).normalize()));
            v.set_if_neq(if bow.loaded { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}
