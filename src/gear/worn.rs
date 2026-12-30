//! Lo que se lleva puesto. Los cascos están en el espacio de la cabeza; el chaleco, la mochila y
//! el carcaj, en el del tronco (con la cadera en `y = 0`); la tabla, entre las dos suelas.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::hand::{bend, wire};
use super::*;
use crate::geo::*;
use crate::textures::Tex;

/// Altura de la cadera en el patrón: los huesos del tronco miden desde ahí.
const HIP: f32 = crate::avatar::build::HIP;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Contorno del pecho a una altura (desde los pies): semiancho y semifondo.
fn girth(y: f32) -> Vec2 {
    const ROWS: [[f32; 3]; 6] = [[0.84, 0.163, 0.121], [0.92, 0.163, 0.119], [1.00, 0.175, 0.126], [1.07, 0.187, 0.129], [1.13, 0.172, 0.116], [1.19, 0.110, 0.088]];
    let i = ROWS[1..5].iter().take_while(|r| r[0] <= y).count();
    let (a, b) = (ROWS[i], ROWS[i + 1]);
    let k = ((y - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0);
    Vec2::new(a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k)
}

/// Punto pegado al pecho, a `lift` de la ropa. `a` = 0 es el frente y crece hacia su izquierda.
fn chest(y: f32, a: f32, lift: f32) -> Vec3 {
    let r = girth(y) + Vec2::splat(lift);
    let (s, c) = a.sin_cos();
    let k = (s.abs().powf(2.25) + c.abs().powf(2.25)).powf(-1.0 / 2.25);
    Vec3::new(s * r.x * k, y - HIP, c * r.y * k)
}

/// Casquete de semiejes `r` que acaba en `rim(frente)`, con `frente` de −1 (nuca) a 1 (cara).
fn dome(g: &mut Geo, nu: usize, r: Vec3, rim: impl Fn(f32, f32) -> f32, bump: impl Fn(Vec3) -> f32) {
    let c = Vec3::new(0.0, 0.012, -0.006);
    let at = |u: f32, v: f32| {
        let a = -u * TAU;
        let (x, z) = (a.cos(), a.sin());
        let low = (rim(z, x) / r.y).clamp(-0.95, 0.95).asin();
        let el = low + (PI / 2.0 - low) * v;
        let d = Vec3::new(x * el.cos(), el.sin(), z * el.cos());
        c + d * r * (1.0 + bump(d))
    };
    g.surface(nu, 18, true, at, |_, _| CREAM);
    // Canto acolchado.
    let edge: Vec<Vec3> = (0..=nu).map(|i| at(i as f32 / nu as f32, 0.0) * 0.985).collect();
    g.tube(&edge, 0.0085, CREAM);
}

/// Borde de cada casco, para que el pelo que cae dentro no lo atraviese (`build::under_helmet`).
pub(super) fn rim(piece: Piece) -> crate::avatar::build::Rim {
    match piece {
        Piece::BattingHelmet => [0.095, 0.010, -0.045, 0.150],
        Piece::BikeHelmet => [0.120, 0.025, -0.035, 0.0],
        Piece::Headguard => [0.105, -0.160, -0.160, 0.0],
        _ => [0.040, -0.105, -0.065, 0.0],
    }
}

/// Barbuquejo: dos tiras de la oreja a la barbilla.
fn strap(g: &mut Geo, c: Color) {
    g.tex(Tex::Cloth);
    for s in [-1.0, 1.0] {
        for z in [-0.045, 0.055] {
            g.tube(&bend(&[Vec3::new(s * 0.224, 0.010, z), Vec3::new(s * 0.214, -0.080, 0.022), Vec3::new(s * 0.165, -0.165, 0.055), Vec3::new(s * 0.075, -0.236, 0.092), Vec3::new(0.0, -0.250, 0.102)], 4), 0.0052, c);
        }
    }
    g.tex(Tex::Plain);
}

pub(super) fn model(piece: Piece, look: &Look, m: &mut Model) {
    let fancy = look.skin != Skin::Standard;
    let trim = look.trim();
    // Franjas que cruzan el casco de lado a lado, echadas hacia atrás.
    let over = |p: Vec3| Vec2::new(p.x / 0.62, (p.z + p.y * 0.35) / 0.30 + 0.1);
    match piece {
        Piece::BattingHelmet => {
            // Orejera hacia el lanzador, que queda a su izquierda.
            let rim = |z: f32, x: f32| 0.105 * smooth(0.25, 0.75, z) - 0.055 * smooth(0.0, -0.9, z) - 0.150 * smooth(0.72, 0.95, x) * smooth(0.62, 0.30, z.abs());
            m.coated(Tex::Plain, look, over, |_| look.color, |g| dome(g, 44, Vec3::new(0.240, 0.268, 0.252), rim, |_| 0.0));
            m.matt.tex(Tex::Plain).append(Geo::new().ellipsoid_res(Vec3::ZERO, Vec3::new(0.165, 0.011, 0.120), if fancy { NIGHT } else { darken(look.color, 0.12) }, 30, 8), Transform::from_xyz(0.0, 0.112, 0.225).with_rotation(Quat::from_rotation_x(0.16)));
            m.matt.lathe(Vec3::Y * 0.278, &[(0.016, -0.004), (0.014, 0.006), (0.0, 0.009)], 14, trim);
            if fancy {
                m.shine.append(Geo::new().ellipsoid_res(Vec3::ZERO, Vec3::new(0.040, 0.040, 0.006), GOLD, 24, 8), Transform::from_xyz(0.0, 0.180, 0.198).with_rotation(Quat::from_rotation_x(-0.72)));
            }
        }
        Piece::BikeHelmet => {
            // Costillas a lo largo y canales de ventilación.
            let rib = |d: Vec3| (d.x * 13.0).cos() * smooth(0.18, 0.45, d.y) * smooth(-1.0, -0.6, d.z);
            let rim = |z: f32, _: f32| 0.112 * smooth(-0.1, 0.8, z) + 0.018 - 0.060 * smooth(-0.2, -0.95, z);
            m.coated(Tex::Plain, look, over, |p| if rib((p / Vec3::new(0.24, 0.265, 0.275)).normalize()) < -0.42 { INK } else { look.color }, |g| dome(g, 56, Vec3::new(0.237, 0.262, 0.262), rim, |d| 0.030 * rib(d) + 0.10 * smooth(-0.35, -1.0, d.z) * smooth(0.1, 0.5, d.y)));
            strap(&mut m.matt, INK);
            if fancy {
                m.shine.torus_oriented(Vec3::new(0.0, 0.140, 0.222), Quat::from_rotation_x(1.0), 0.020, 0.005, GOLD);
            }
        }
        Piece::WaterHelmet | Piece::JumpHelmet => {
            let jump = piece == Piece::JumpHelmet;
            let rim = |z: f32, x: f32| 0.112 * smooth(0.15, 0.75, z) - 0.055 - 0.040 * smooth(0.5, 0.95, x.abs()) * smooth(0.6, 0.2, z.abs());
            m.coated(Tex::Plain, look, over, |p| if !jump && p.x.abs() < 0.035 { CREAM } else { look.color }, |g| dome(g, 44, Vec3::new(0.240, 0.266, 0.252), rim, |_| 0.0));
            strap(&mut m.matt, INK);
            if jump {
                // Gafas de salto, subidas sobre la frente para que se vea la cara.
                let q = Quat::from_rotation_x(-0.50);
                m.matt.tex(Tex::Plain);
                m.matt.append(Geo::new().tex(Tex::Plain).rounded_box(Vec3::ZERO, Vec3::new(0.128, 0.044, 0.026), 0.025, INK), Transform::from_xyz(0.0, 0.168, 0.196).with_rotation(q));
                m.shine.append(Geo::new().ellipsoid_res(Vec3::ZERO, Vec3::new(0.112, 0.034, 0.030), if fancy { GOLD } else { hex(0x6fc4e8) }, 28, 12), Transform::from_xyz(0.0, 0.170, 0.205).with_rotation(q));
                let band: Vec<Vec3> = (0..=30).map(|i| { let a = 0.62 + i as f32 / 30.0 * (TAU - 1.24); Vec3::new(a.sin() * 0.243, 0.135 - 0.02 * a.cos(), a.cos() * 0.240 - 0.006) }).collect();
                m.matt.tex(Tex::Cloth).tube(&band, 0.0125, INK);
            } else {
                for s in [-1.0, 1.0] {
                    for z in [-0.06, 0.02, 0.10] {
                        let d = Vec3::new(s * 0.72, 0.62, z * 4.0).normalize();
                        m.matt.append(Geo::new().ellipsoid_res(Vec3::ZERO, Vec3::new(0.014, 0.004, 0.020), INK, 12, 5), Transform::from_translation(Vec3::new(0.0, 0.012, -0.006) + d * Vec3::new(0.240, 0.266, 0.252)).with_rotation(Quat::from_rotation_arc(Vec3::Y, d)));
                    }
                }
            }
            if fancy && !jump {
                m.shine.torus_oriented(Vec3::new(0.0, 0.165, 0.205), Quat::from_rotation_x(0.85), 0.024, 0.005, GOLD);
            }
        }
        Piece::Headguard => {
            // Abierto por la cara y por la coronilla, muy acolchado.
            m.coated(Tex::Cloth, look, over, |_| look.color, |g| {
                let open = 0.74;
                g.surface(44, 18, false, |u, v| {
                    // Por la nuca, de una mejilla a otra.
                    let a = -(open + u * (TAU - 2.0 * open)) + PI / 2.0;
                    let cheek = (1.0 - (u.min(1.0 - u) * 5.0).min(1.0)).powi(2);
                    let y = -0.150 - 0.015 * cheek + v * (0.300 + 0.02 * cheek);
                    let fat = 0.040 * (v * PI).sin().max(0.0).powf(0.45) * (0.45 + 0.55 * (u.min(1.0 - u) * 10.0).min(1.0));
                    let k = (1.0 - (y / 0.262).powi(2)).max(0.0).sqrt();
                    Vec3::new(a.cos() * (0.206 * k + fat), y, a.sin() * (0.214 * k + fat) - 0.004)
                }, |_, _| CREAM);
                let brow: Vec<Vec3> = (0..=18).map(|i| { let a = (i as f32 / 18.0 * 2.0 - 1.0) * 0.86; Vec3::new(a.sin() * 0.205, 0.128, a.cos() * 0.212) }).collect();
                g.tube(&brow, 0.032, CREAM);
                for s in [-1.0, 1.0] {
                    g.tube_tapered(&bend(&[Vec3::new(s * 0.172, 0.128, 0.128), Vec3::new(s * 0.198, 0.040, 0.108), Vec3::new(s * 0.190, -0.050, 0.124), Vec3::new(s * 0.138, -0.140, 0.150)], 5), |k| 0.026 + 0.013 * smooth(0.45, 0.85, k), CREAM);
                    let over: Vec<Vec3> = (0..=16).map(|i| { let a = i as f32 / 16.0 * PI; Vec3::new(a.cos() * 0.222, 0.10 + 0.168 * a.sin(), s * 0.055 - 0.01) }).collect();
                    g.tube(&over, 0.015, CREAM);
                }
            });
            m.matt.tex(Tex::Plain).append(Geo::new().tex(Tex::Plain).rounded_box(Vec3::ZERO, Vec3::new(0.062, 0.017, 0.010), 0.009, trim), Transform::from_xyz(0.0, 0.130, 0.238));
            strap(&mut m.matt, INK);
            if fancy {
                m.shine.append(Geo::new().rounded_box(Vec3::ZERO, Vec3::new(0.050, 0.009, 0.006), 0.005, GOLD), Transform::from_xyz(0.0, 0.130, 0.247));
            }
        }
        Piece::LifeVest => {
            // Los flotadores se abomban y el borde se remete.
            let top = |a: f32| 1.165 - 0.120 * smooth(0.50, 0.86, a.sin().abs());
            let lift = |y: f32, a: f32| {
                let puff = ((y - 0.868) / (top(a) - 0.868) * PI).sin().max(0.0).powf(0.35);
                let quilt = 0.5 + 0.5 * ((y - 0.868) / 0.098 * TAU).cos();
                -0.004 + 0.040 * puff - 0.007 * quilt * puff
            };
            let panel = |g: &mut Geo| {
                g.surface(64, 22, true, |u, v| {
                    let a = u * TAU;
                    let y = 0.868 + (top(a) - 0.868) * v;
                    chest(y, a, lift(y, a))
                }, |_, _| CREAM);
                for s in [-1.0f32, 1.0] {
                    let over: Vec<Vec3> = (0..=14).map(|i| {
                        let a = i as f32 / 14.0 * PI;
                        Vec3::new(s * (0.098 - 0.012 * a.sin()), 1.140 + 0.088 * a.sin() - HIP, 0.108 * a.cos())
                    }).collect();
                    g.tube_tapered(&over, |k| 0.024 + 0.004 * (k * PI).sin(), CREAM);
                }
            };
            m.coated(Tex::Cloth, look, |p| Vec2::new(p.x / 0.45, p.y / 0.21), |_| look.color, panel);
            m.matt.tex(Tex::Cloth);
            for y in [0.925, 1.022] {
                let belt: Vec<Vec3> = (0..=48).map(|i| { let a = i as f32 / 48.0 * TAU; chest(y, a, lift(y, a) + 0.001) }).collect();
                m.matt.tube(&belt, 0.0075, INK);
                m.shine.append(Geo::new().rounded_box(Vec3::ZERO, Vec3::new(0.024, 0.015, 0.008), 0.006, if fancy { GOLD } else { STEEL }), Transform::from_translation(chest(y, 0.0, 0.044)));
            }
            // Cremallera y reflectantes.
            m.matt.tex(Tex::Plain);
            let zip: Vec<Vec3> = (0..=14).map(|i| { let y = 0.885 + 0.25 * i as f32 / 14.0; chest(y, 0.0, lift(y, 0.0)) }).collect();
            m.matt.tube(&zip, 0.0052, INK);
            for s in [-1.0, 1.0] {
                m.matt.append(Geo::new().tex(Tex::Plain).rounded_box(Vec3::ZERO, Vec3::new(0.030, 0.009, 0.004), 0.004, trim), Transform::from_translation(chest(1.095, s * 0.50, 0.031)).with_rotation(Quat::from_rotation_y(s * 0.5)));
            }
        }
        Piece::Backpack => {
            let y = |h: f32| h - HIP;
            m.coated(Tex::Cloth, look, |p| Vec2::new(p.x / 0.36, p.y / 0.22), |_| look.color, |g| {
                g.rounded_box(Vec3::new(0.0, y(1.025), -0.205), Vec3::new(0.128, 0.165, 0.072), 0.055, CREAM);
            });
            m.matt.tex(Tex::Cloth);
            m.matt.rounded_box(Vec3::new(0.0, y(1.155), -0.215), Vec3::new(0.112, 0.045, 0.070), 0.040, if fancy { NIGHT } else { darken(look.color, 0.18) });
            m.matt.rounded_box(Vec3::new(0.0, y(0.945), -0.268), Vec3::new(0.080, 0.050, 0.016), 0.015, if fancy { NIGHT } else { darken(look.color, 0.18) });
            for s in [-1.0f32, 1.0] {
                let mut path = vec![Vec3::new(s * 0.095, y(1.165), -0.150)];
                path.extend((0..=8).map(|i| { let a = PI - i as f32 / 8.0 * PI; Vec3::new(s * (0.100 - 0.006 * a.sin()), y(1.150) + 0.078 * a.sin(), 0.118 * a.cos()) }));
                path.extend((1..=9).map(|i| { let k = i as f32 / 9.0; chest(1.130 - 0.225 * k, s * (0.62 + 0.75 * k * k), 0.014) }));
                path.push(Vec3::new(s * 0.135, y(0.895), -0.150));
                m.matt.tube(&path, 0.0135, INK);
                m.shine.torus_oriented(chest(1.085, s * 0.62, 0.030), Quat::from_rotation_x(PI / 2.0), 0.017, 0.0045, if fancy { GOLD } else { STEEL });
            }
            let belt: Vec<Vec3> = (0..=16).map(|i| chest(1.030, (i as f32 / 16.0 * 2.0 - 1.0) * 0.74, 0.016)).collect();
            m.matt.tube(&belt, 0.0085, INK);
            m.shine.append(Geo::new().rounded_box(Vec3::ZERO, Vec3::new(0.022, 0.014, 0.008), 0.006, if fancy { GOLD } else { STEEL }), Transform::from_translation(chest(1.030, 0.0, 0.026)));
            // Anilla de apertura.
            m.shine.torus_oriented(chest(0.985, 0.95, 0.034), Quat::from_rotation_x(PI / 2.0), 0.020, 0.0055, hex(0xd8343a));
        }
        Piece::Quiver => {
            let (a, b) = (Vec3::new(0.095, 0.870 - HIP, -0.180), Vec3::new(-0.115, 1.235 - HIP, -0.205));
            let q = Quat::from_rotation_arc(Vec3::Y, (b - a).normalize());
            let long = a.distance(b);
            let mut own = Model::default();
            own.coated(Tex::Cloth, look, |p| Vec2::new(p.x / 0.14, p.y / 0.17), |_| hex(0x9a6238), |g| {
                g.surface(26, 30, true, |u, v| { let t = -u * TAU; let r = 0.041 + 0.012 * v; Vec3::new(r * t.cos(), v * long, r * t.sin() * 0.85) }, |_, _| CREAM);
                g.ellipsoid_res(Vec3::ZERO, Vec3::new(0.041, 0.024, 0.035), CREAM, 20, 8);
            });
            own.matt.tex(Tex::Plain).torus(Vec3::Y * long, 0.049, 0.0085, look.color).torus(Vec3::Y * 0.05, 0.043, 0.006, look.color);
            own.matt.lathe(Vec3::Y * (long - 0.03), &[(0.0, 0.0), (0.050, 0.0)], 20, hex(0x2a1c14));
            for i in 0..5 {
                let t = i as f32 * 2.4;
                let at = Vec3::new(0.026 * t.cos(), long - 0.05, 0.020 * t.sin());
                let up = 0.105 + 0.018 * (i % 3) as f32;
                own.matt.tex(Tex::Wood);
                wire(&mut own.matt, at, at + Vec3::Y * up, 0.0045, hex(0xe3bd80));
                own.matt.tex(Tex::Cloth);
                for k in 0..3 {
                    let vane = [Vec2::new(0.002, up - 0.055), Vec2::new(0.020, up - 0.050), Vec2::new(0.022, up - 0.006), Vec2::new(0.002, up)];
                    own.matt.prism(&vane, 0.0025, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(t + k as f32 * TAU / 3.0)), if k == 0 { trim } else { look.color });
                }
            }
            if fancy {
                own.shine.torus(Vec3::Y * (long + 0.006), 0.051, 0.004, GOLD);
            }
            let at = Transform::from_translation(a).with_rotation(q);
            m.matt.append(&own.matt, at);
            m.shine.append(&own.shine, at);
            m.coat.append(&own.coat, at);
            // La correa cruza el pecho.
            let band: Vec<Vec3> = (0..=20).map(|i| { let k = i as f32 / 20.0; chest(0.905 + 0.245 * k, 1.75 - 2.55 * k, 0.010) }).collect();
            m.matt.tex(Tex::Cloth).tube(&band, 0.0115, hex(0x6b4326));
            m.matt.tube(&bend(&[chest(1.150, -0.80, 0.010), Vec3::new(-0.105, 1.205 - HIP, 0.02), Vec3::new(-0.108, 1.185 - HIP, -0.09), Vec3::new(-0.100, 1.160 - HIP, -0.17)], 5), 0.0115, hex(0x6b4326));
        }
        Piece::BoxingGlove => {
            // La palma mira a +X, los nudillos a +Z y el pulgar arriba. La izquierda es su espejo.
            m.coated(Tex::Plain, look, |p| Vec2::new(p.x / 0.24, p.z / 0.16 + 0.3), |_| look.color, |g| {
                g.surface(34, 24, true, |u, v| {
                    let d = sphere_dir(u, v);
                    // Nudillos llenos y palma plana.
                    let r = Vec3::new(if d.x > 0.0 { 0.050 } else { 0.074 }, 0.069, if d.z > 0.0 { 0.084 } else { 0.078 });
                    Vec3::new(-0.014, -0.004, 0.018) + d * r * (1.0 + 0.10 * d.z.max(0.0) * (1.0 - d.y * d.y))
                }, |_, _| CREAM);
                g.capsule(Vec3::new(0.018, 0.050, -0.030), Vec3::new(0.034, 0.058, 0.040), 0.024, 0.027, CREAM);
            });
            let cuff = Transform::from_xyz(-0.028, -0.002, -0.045).with_rotation(Quat::from_rotation_x(-PI / 2.0));
            let mut c = Geo::new();
            c.tex(Tex::Cloth).lathe(Vec3::ZERO, &[(0.050, -0.01), (0.052, 0.02), (0.056, 0.062), (0.060, 0.088), (0.054, 0.094), (0.044, 0.088)], 26, if fancy { NIGHT } else { darken(look.color, 0.10) });
            c.tex(Tex::Plain).lathe(Vec3::ZERO, &[(0.0535, 0.030), (0.0575, 0.032), (0.0590, 0.058), (0.0560, 0.060)], 26, trim);
            m.matt.append(&c, cuff);
            if fancy {
                m.shine.append(Geo::new().torus(Vec3::Y * 0.090, 0.057, 0.0055, GOLD), cuff);
            }
        }
        Piece::Mitt => {
            let leather = match look.skin { Skin::Standard => hex(0xa8642f), Skin::Pro => NIGHT, Skin::Legend => PEARL };
            m.coated(Tex::Skin, look, |p| Vec2::new(p.y / 0.36, p.z / 0.20), |_| leather, |g| {
                // Talón y dedos en abanico, con un cuenco hacia la palma (+X).
                g.surface(30, 18, true, |u, v| { let d = sphere_dir(u, v); Vec3::new(-0.018 + d.x * if d.x > 0.0 { 0.014 } else { 0.034 } + 0.55 * (d.y * d.y + d.z * d.z) * 0.030, d.y * 0.094, 0.030 + d.z * 0.096) }, |_, _| CREAM);
                for (i, (y, tilt)) in [(-0.066, -0.30), (-0.024, -0.10), (0.018, 0.08), (0.056, 0.24f32)].into_iter().enumerate() {
                    let up = Vec3::new(0.0, tilt.sin(), tilt.cos());
                    let base = Vec3::new(-0.012, y, 0.070);
                    let long = [0.095, 0.118, 0.118, 0.100][i];
                    g.tube_tapered(&[base, base + up * long * 0.5 + Vec3::X * 0.010, base + up * long + Vec3::X * 0.036], |k| 0.0235 - 0.003 * k, CREAM);
                }
                g.tube_tapered(&[Vec3::new(-0.004, 0.070, -0.020), Vec3::new(0.014, 0.120, 0.035), Vec3::new(0.034, 0.140, 0.100)], |k| 0.026 - 0.004 * k, CREAM);
            });
            // Red entre el pulgar y el índice.
            let lace = if fancy { GOLD } else { hex(0x6d3d1a) };
            m.matt.tex(Tex::Cloth);
            for i in 0..5 {
                let k = i as f32 / 4.0;
                m.matt.tube(&[Vec3::new(0.012 + 0.022 * k, 0.128 + 0.010 * k, 0.050 + 0.055 * k), Vec3::new(0.010 + 0.022 * k, 0.082 + 0.012 * k, 0.085 + 0.080 * k)], 0.0055, lace);
            }
            m.matt.tube(&[Vec3::new(0.020, 0.112, 0.060), Vec3::new(0.034, 0.120, 0.135)], 0.0055, lace);
            // Correa de la muñeca, del color de quien lo lleva.
            let strap: Vec<Vec3> = (0..=36).map(|i| { let (s, c) = (i as f32 / 36.0 * TAU).sin_cos(); Vec3::new(-0.010 + c * 0.036, s * 0.075, -0.041) }).collect();
            for z in [-0.007, 0.0, 0.007] {
                m.matt.tube(&strap.iter().map(|p| *p + Vec3::Z * z).collect::<Vec<_>>(), 0.0075, look.color);
            }
            if fancy {
                m.shine.torus_oriented(Vec3::new(-0.050, 0.0, 0.02), Quat::from_rotation_z(PI / 2.0), 0.024, 0.005, GOLD);
            }
        }
        Piece::Wakeboard => {
            let (long, wide) = (0.70, 0.215);
            let rocker = |x: f32| 0.085 * (x / long).abs().powf(2.6);
            m.coated(Tex::Plain, look, |p| Vec2::new(p.z / 0.55, p.x / 0.36), |p| {
                let k = p.x / long;
                if p.y < rocker(p.x) - 0.018 || (0.70..0.78).contains(&k.abs()) || p.z.abs() < 0.012 { CREAM } else if k.abs() > 0.78 { darken(look.color, 0.25) } else { look.color }
            }, |g| {
                g.surface(40, 60, true, |u, v| {
                    // Un aro que recorre la tabla de cola a morro.
                    let k = v * 2.0 - 1.0;
                    let w = wide * (1.0 - k.abs().powf(3.2)).max(0.0).powf(0.5);
                    let a = -u * TAU;
                    let (s, c) = a.sin_cos();
                    let (z, y) = (c.signum() * c.abs().powf(0.7) * w, s.signum() * s.abs().powf(0.5) * 0.013 * (1.0 - k.abs().powi(8)));
                    let x = k * long;
                    Vec3::new(x, y - 0.015 + rocker(x), z + 0.045)
                }, |_, _| CREAM);
            });
            for s in [-1.0f32, 1.0] {
                let q = Quat::from_rotation_y(s * 0.25 + 0.07);
                let mut boot = Geo::new();
                boot.tex(Tex::Cloth).rounded_box(Vec3::new(0.0, 0.004, 0.045), Vec3::new(0.070, 0.008, 0.150), 0.007, INK);
                for (z, h, w) in [(-0.052, 0.112, 0.064), (0.020, 0.112, 0.070), (0.098, 0.082, 0.070)] {
                    let arc: Vec<Vec3> = (0..=12).map(|i| { let a = i as f32 / 12.0 * PI; Vec3::new(a.cos() * w, 0.004 + h * a.sin().max(0.0).powf(0.75), z + 0.012 * a.sin()) }).collect();
                    boot.tube(&arc, 0.0125, if z > 0.05 { trim } else if fancy { NIGHT } else { darken(look.color, 0.30) });
                }
                m.matt.append(&boot, Transform::from_xyz(s * 0.215, 0.0, 0.0).with_rotation(q));
                m.matt.tex(Tex::Plain).prism(&[Vec2::new(-0.045, 0.0), Vec2::new(0.045, 0.0), Vec2::new(0.02 * s, -0.060)], 0.007, Transform::from_xyz(s * 0.585, -0.012 + rocker(0.585), 0.045), RUBBER);
            }
            if fancy {
                let rail: Vec<Vec3> = (0..=80).map(|i| { let a = i as f32 / 80.0 * TAU; let k = a.cos(); let w = wide * (1.0 - k.abs().powf(3.2)).max(0.0).powf(0.5); Vec3::new(k * long, -0.015 + rocker(k * long), a.sin().signum() * w + 0.045) }).collect();
                m.shine.tube(&rail, 0.0055, GOLD);
            }
        }
        _ => {}
    }
}
