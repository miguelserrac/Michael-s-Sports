//! Monta un avatar a partir de su `AvatarSpec`: cabeza y complementos aquí, cuerpo y ropa en
//! `body`, peinados en `hair` y huesos en `rig`.
//!
//! Un avatar mide ~1,8 unidades (casi cuatro cabezas), apoya los pies en `y = 0` y mira
//! hacia `+Z`. La cara se pinta aparte, en `face`.

use std::f32::consts::{PI, TAU};

use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::NoAutoAabb;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;

use super::anim::{AvatarAnim, AvatarParts, Face, GRIP};
pub use super::body::{OutfitLook, outfit_looks};
use super::body::{bow, flared, frame, sew};
use super::face::{self, Expr};
use super::hair::{hair, shell};
use super::rig::*;
use super::spec::*;
use crate::geo::*;
use crate::kit::Kit;
use crate::textures::Tex;

/// Semiejes de la cabeza.
pub const HEAD: Vec3 = Vec3::new(0.205, 0.24, 0.215);
/// Peinados y complementos se modelan sobre esta cabeza y se ajustan a la real.
pub const BASE: Vec3 = Vec3::new(0.345, 0.36, 0.33);
pub const HIP: f32 = 0.76;
/// Del cuello al centro de la cabeza.
const HEAD_UP: f32 = 0.276;
/// Cabeza algo mayor que en la vida real: cara y gestos se leen desde el sofá.
const HEAD_SIZE: f32 = 1.05;
pub const NECK: f32 = 0.47;
pub const UPPER_ARM: f32 = 0.225;
pub const THIGH: f32 = 0.35;
/// Altura aproximada de la coronilla con escala 1.
#[cfg(test)]
pub const TOP: f32 = 1.80;

/// Forma de la cabeza: óvalo con mofletes que se afina hacia la barbilla.
fn skull(d: Vec3) -> Vec3 {
    let low = smooth(0.0, 0.9, -d.y);
    let n = 2.0 + 0.75 * low;
    let a = d.abs();
    let full = (a.x.powf(n) + a.y.powf(n) + a.z.powf(n)).powf(-1.0 / n);
    Vec3::new(d.x * (1.0 - 0.17 * low), d.y * (1.0 - 0.03 * low), d.z * (1.0 - 0.06 * low)) * full * HEAD
}

/// Punto de la cara de `BASE` a partir de su proyección frontal.
fn on_head(x: f32, y: f32, lift: f32) -> Vec3 {
    let k = (1.0 - (x / BASE.x).powi(2) - (y / BASE.y).powi(2)).max(0.0).sqrt();
    Vec3::new(x, y, k * BASE.z) * (1.0 + lift)
}

fn hat(g: &mut Geo, s: &AvatarSpec) {
    let accent = hex(dye(s.outfit));
    let mut h = Geo::new();
    h.tex(if matches!(s.hat, 1 | 2 | 5 | 9) { Tex::Cloth } else { Tex::Plain });
    match s.hat {
        1 => {
            let k = hex(0x2b2a3a);
            h.lathe(
                Vec3::ZERO,
                &[
                    (0.0, 0.0), (0.43, 0.0), (0.46, 0.015), (0.46, 0.035), (0.43, 0.045), (0.28, 0.05),
                    (0.265, 0.09), (0.27, 0.28), (0.3, 0.43), (0.29, 0.455), (0.0, 0.46),
                ],
                40,
                k,
            );
            let band = if s.is_michael() { hex(0xff2f92) } else { accent };
            h.lathe(Vec3::ZERO, &[(0.262, 0.05), (0.276, 0.06), (0.277, 0.13), (0.262, 0.14)], 40, band);
            g.append(
                &h,
                Transform::from_xyz(0.03, 0.2, -0.03)
                    .with_rotation(Quat::from_euler(EulerRot::XYZ, -0.12, 0.0, -0.1)),
            );
        }
        2 => {
            g.tex(Tex::Cloth);
            shell(g, accent, |_| 0.13, |d| d.y - 0.32);
            h.ellipsoid(Vec3::new(0.0, 0.0, 0.17), Vec3::new(0.25, 0.022, 0.24), darken(accent, 0.12));
            g.append(&h, Transform::from_xyz(0.0, 0.15, 0.2).with_rotation(Quat::from_rotation_x(0.12)));
            g.ball(Vec3::new(0.0, 0.41, 0.0), 0.03, Color::WHITE);
        }
        3 => {
            let gold = hex(0xffc93a);
            h.lathe(Vec3::ZERO, &[(0.23, 0.0), (0.27, 0.0), (0.275, 0.05), (0.27, 0.1), (0.24, 0.1), (0.23, 0.0)], 40, gold);
            for i in 0..7 {
                let a = i as f32 / 7.0 * TAU + PI / 2.0;
                let d = Vec3::new(a.cos(), 0.0, a.sin()) * 0.258;
                h.capsule(d + Vec3::Y * 0.07, d * 1.1 + Vec3::Y * 0.2, 0.05, 0.012, gold);
                h.ball(d * 1.12 + Vec3::Y * 0.225, 0.028, hex(0xff5f7e));
                h.ball(d * 1.07 + Vec3::Y * 0.05, 0.02, hex(0x49b8ff));
            }
            g.append(&h, Transform::from_xyz(0.0, 0.23, -0.01).with_rotation(Quat::from_rotation_x(-0.06)));
        }
        4 => {
            let frame = frame(s.outfit);
            for sx in [-1.0, 1.0] {
                let ring: Vec<Vec3> = (0..=28)
                    .map(|i| {
                        let p = Vec2::new(sx * 0.13, -0.005) + Vec2::from_angle(i as f32 / 28.0 * TAU) * 0.098;
                        on_head(p.x, p.y, 0.0) * Vec3::new(1.0, 1.0, 0.0) + Vec3::Z * (BASE.z + 0.012 - p.x.abs() * 0.28)
                    })
                    .collect();
                h.tube(&ring, 0.014, frame);
                h.tube(&[Vec3::new(sx * 0.225, 0.02, 0.28), Vec3::new(sx * 0.35, 0.03, 0.12), Vec3::new(sx * 0.36, 0.02, -0.02)], 0.012, frame);
            }
            h.tube(&[Vec3::new(-0.04, 0.02, 0.335), Vec3::new(0.0, 0.035, 0.345), Vec3::new(0.04, 0.02, 0.335)], 0.012, frame);
            g.append(&h, Transform::IDENTITY);
        }
        5 => {
            let c = bow(s.outfit);
            for sx in [-1.0, 1.0] {
                h.append(
                    Geo::new().ellipsoid(Vec3::ZERO, Vec3::new(0.12, 0.085, 0.05), c),
                    Transform::from_xyz(sx * 0.11, 0.02, 0.0).with_rotation(Quat::from_rotation_z(sx * 0.35)),
                );
            }
            h.sphere(Vec3::ZERO, 0.05, darken(c, 0.12));
            g.append(&h, Transform::from_xyz(0.13, 0.37, 0.12).with_rotation(Quat::from_rotation_z(-0.3)));
        }
        6 => {
            let c = hex(0x3a3f58);
            let band: Vec<Vec3> = (0..=16)
                .map(|i| {
                    let a = i as f32 / 16.0 * PI;
                    Vec3::new(a.cos() * 0.4, 0.02 + a.sin() * 0.44, 0.0)
                })
                .collect();
            h.tube(&band, 0.026, c);
            for sx in [-1.0, 1.0] {
                h.ellipsoid(Vec3::new(sx * 0.385, -0.01, 0.0), Vec3::new(0.06, 0.12, 0.115), c);
                h.ellipsoid(Vec3::new(sx * 0.415, -0.01, 0.0), Vec3::new(0.045, 0.085, 0.08), accent);
            }
            g.append(&h, Transform::IDENTITY);
        }
        7 => {
            // Gafas de sol: lentes oscuras y montura de color.
            let c = frame(s.outfit);
            for sx in [-1.0f32, 1.0] {
                let lens: Vec<Vec3> = (0..=24)
                    .map(|i| {
                        let p = Vec2::new(sx * 0.13, -0.008) + Vec2::from_angle(i as f32 / 24.0 * TAU) * Vec2::new(0.104, 0.082);
                        Vec3::new(p.x, p.y, BASE.z + 0.012 - p.x.abs() * 0.28)
                    })
                    .collect();
                h.tube(&lens, 0.015, c);
                h.append(
                    Geo::new().ellipsoid(Vec3::ZERO, Vec3::new(0.1, 0.078, 0.014), hex(0x1c2136)),
                    Transform::from_xyz(sx * 0.13, -0.008, BASE.z - 0.022).with_rotation(Quat::from_rotation_y(sx * 0.27)),
                );
                h.tube(&[Vec3::new(sx * 0.225, 0.02, 0.28), Vec3::new(sx * 0.35, 0.03, 0.12), Vec3::new(sx * 0.36, 0.02, -0.02)], 0.014, c);
            }
            h.tube(&[Vec3::new(-0.04, 0.02, 0.335), Vec3::new(0.0, 0.035, 0.345), Vec3::new(0.04, 0.02, 0.335)], 0.014, c);
            g.append(&h, Transform::IDENTITY);
        }
        8 => {
            // Sombrero de paja con cinta.
            let straw = hex(0xe8c57a);
            h.tex(Tex::Cloth);
            h.lathe(
                Vec3::ZERO,
                &[(0.0, 0.0), (0.56, -0.05), (0.62, -0.03), (0.615, -0.01), (0.55, -0.022), (0.36, 0.03), (0.335, 0.08), (0.31, 0.24), (0.24, 0.3), (0.0, 0.31)],
                44,
                straw,
            );
            h.tex(Tex::Cloth).lathe(Vec3::ZERO, &[(0.33, 0.04), (0.352, 0.045), (0.340, 0.12), (0.32, 0.125)], 40, accent);
            g.append(&h, Transform::from_xyz(0.0, 0.17, -0.02).with_rotation(Quat::from_rotation_x(-0.1)));
        }
        9 => {
            let band: Vec<Vec3> = (0..=20)
                .map(|i| {
                    let a = i as f32 / 20.0 * PI;
                    Vec3::new(a.cos() * 0.385, 0.03 + a.sin() * 0.41, 0.06 + 0.05 * a.sin()) * if s.hair == 12 { 1.22 } else if s.hair == 4 { 1.16 } else { 1.05 }
                })
                .collect();
            h.tube(&band, 0.034, accent);
            g.append(&h, Transform::IDENTITY);
        }
        _ => {}
    }
}

/// Cabeza lisa sobre la que se proyecta la cara pintada.
fn skull_geo() -> Geo {
    let mut g = Geo::new();
    // Abierta por la nuca: cada borde se queda con su lado de la cara, sin costura a la vista.
    g.surface(48, 32, false, |u, v| {
        let p = skull(sphere_dir(0.25 + u, v));
        if u == 0.0 { p.with_x(-p.x.abs() - 1e-5) } else if u == 1.0 { p.with_x(p.x.abs() + 1e-5) } else { p }
    }, |_, _| Color::WHITE);
    g.relight(|p, n| if p.z < 0.0 && p.x.abs() < 2e-5 { n.with_x(0.0).normalize_or(Vec3::NEG_Z) } else { n });
    g.map_uv(face::uv);
    g
}

/// Orejas, nariz, cuello, pelo y complementos.
fn head_geo(s: &AvatarSpec) -> Geo {
    let mut g = Geo::new();
    let skin = hex(SKINS[s.skin as usize]);
    let warm = mix(skin, hex(0xc8553d), 0.14);
    g.tex(Tex::Skin);
    for sx in [-1.0, 1.0] {
        let q = Quat::from_rotation_y(sx * 0.35);
        g.append(Geo::new().tex(Tex::Skin).ellipsoid(Vec3::ZERO, Vec3::new(0.02, 0.05, 0.034), skin), Transform::from_xyz(sx * 0.203, -0.012, -0.012).with_rotation(q));
        g.append(Geo::new().tex(Tex::Skin).ellipsoid(Vec3::ZERO, Vec3::new(0.012, 0.03, 0.019), warm), Transform::from_xyz(sx * 0.217, -0.01, -0.002).with_rotation(q));
    }
    let nose = mix(skin, hex(0xc8553d), 0.1);
    match s.nose {
        0 => { g.ellipsoid(Vec3::new(0.0, -0.043, 0.212), Vec3::new(0.018, 0.015, 0.017), nose); }
        1 => { g.ellipsoid(Vec3::new(0.0, -0.045, 0.212), Vec3::new(0.030, 0.025, 0.026), nose); }
        2 => { g.capsule(Vec3::new(0.0, 0.0, 0.207), Vec3::new(0.0, -0.045, 0.222), 0.010, 0.019, nose); }
        _ => { g.ellipsoid(Vec3::new(0.0, -0.048, 0.208), Vec3::new(0.037, 0.016, 0.02), nose); }
    }
    if s.detail == 3 {
        let c = darken(hex(HAIR_COLORS[s.hair_color as usize]), 0.12);
        g.tex(Tex::Hair);
        for sx in [-1.0f32, 1.0] {
            let at = |x: f32, y: f32, out: f32| {
                let k = (1.0 - (x / HEAD.x).powi(2) - (y / HEAD.y).powi(2)).max(0.0).sqrt();
                Vec3::new(sx * x, y, k * HEAD.z + out)
            };
            g.tube_tapered(&[at(0.0, -0.070, 0.004), at(0.028, -0.073, 0.007), at(0.058, -0.084, 0.006), at(0.082, -0.076, 0.004)], |t| 0.0145 * (1.0 - t * 0.8) + 0.002, c);
        }
        g.tex(Tex::Skin);
    }
    let mut worn = Geo::new();
    worn.tex(Tex::Hair);
    hair(&mut worn, s);
    // Lo que queda dentro de un sombrero se aplasta para que no lo atraviese.
    let tuck = |p: Vec3, from: f32, r: f32| {
        let out = p.xz().length();
        let k = if p.y > from && out > r { r / out } else { 1.0 };
        Vec3::new(p.x * k, p.y.min(from + 0.26), p.z * k)
    };
    match s.hat {
        1 => {
            // El flequillo entero se queda bajo la piel: asomaría en motas por debajo del ala.
            worn.nudge(|p| {
                let k = (p / HEAD).length();
                tuck(if p.z > 0.10 && p.y > 0.09 { p * (0.95 / k).min(1.0) } else { p }, 0.175, 0.19)
            });
        }
        2 => {
            worn.nudge(|p| {
                let k = (p / BASE).length();
                if p.y / BASE.y > 0.24 * k { p * (1.06 / k).min(1.0) } else { p }
            });
        }
        8 => { worn.nudge(|p| tuck(p, 0.155, 0.295)); }
        _ => {}
    }
    worn.tex(Tex::Plain);
    hat(&mut worn, s);
    g.append(&worn, Transform::from_scale(HEAD / BASE));
    g
}

/// Hasta dónde baja un casco, en el espacio de la cabeza: por la frente, por los lados, por la nuca y
/// lo que baja de más la orejera de su izquierda.
pub type Rim = [f32; 4];

fn rim_at([front, side, back, ear]: Rim, p: Vec3) -> f32 {
    let end = if p.z > 0.0 { front } else { back };
    side + (end - side) * smooth(0.03, 0.16, p.z.abs()) - ear * smooth(0.13, 0.19, p.x) * smooth(0.16, 0.07, p.z.abs())
}

/// Cabeza con casco: por encima de su borde, el pelo se queda dentro y los complementos se quitan.
pub fn helmeted(s: &AvatarSpec, rim: Rim) -> Geo {
    let bare = AvatarSpec { hat: if matches!(s.hat, 4 | 7) { s.hat } else { 0 }, ..s.clone() };
    let mut g = head_geo(&bare);
    g.nudge(|p| {
        let k = (p / HEAD).length();
        let inside = p * (1.03 / k).min(1.0);
        let low = rim_at(rim, p);
        p.lerp(inside, smooth(low - 0.045, low - 0.005, p.y))
    });
    // Lo que queda bien dentro no se ve, salvo en el casco de boxeo, que va abierto por arriba, y en
    // el de batear, que se quita y se pone en mitad del partido.
    if rim[2] > -0.12 && rim[3] == 0.0 {
        g.hollow(|p| p.y > rim_at(rim, p) + 0.045 && (p / HEAD).length() < 1.035);
    }
    g
}

pub fn under_helmet(kit: &mut Kit, s: &AvatarSpec, rim: Rim) -> Handle<Mesh> {
    let hat = if matches!(s.hat, 4 | 7) { s.hat } else { 0 };
    let shape = rim.iter().fold(0u8, |k, v| k.wrapping_mul(31).wrapping_add((v * 1000.0) as i32 as u8)) << 1;
    let key = [s.skin, s.hair, s.hair_color, s.nose, hat, s.outfit, u8::from(s.detail == 3)].iter().fold(usize::from(shape | u8::from(s.is_michael())), |k, x| k << 8 | *x as usize);
    kit.cached_kind("cabeza con casco", key, || helmeted(s, rim))
}

/// Crea la jerarquía de entidades del avatar. `mirrored` lo prepara para dibujarse
/// boca abajo como reflejo en el suelo brillante.
pub fn spawn(kit: &mut Kit, spec: &AvatarSpec, at: Transform, mirrored: bool) -> Entity {
    let mat = if mirrored { kit.mats.mirror.clone() } else { kit.mats.toy.clone() };
    let blink = face::materials(kit, spec, mirrored);
    let [body_m, head_m, skull_m] = face::meshes(kit, spec, || sew(spec).build(), || head_geo(spec).build(), || skull_geo().build());
    let bones = Bones::new(spec.is_girl());
    let inverse_bindposes = kit.faces.binds[usize::from(spec.is_girl())].clone();
    let c = &mut kit.commands;
    let mut joints = [Entity::PLACEHOLDER; BONES];
    for (i, joint) in joints.iter_mut().enumerate() {
        *joint = c.spawn((bones.local(i), Visibility::default())).id();
    }
    for (i, joint) in joints.iter().enumerate().skip(1) {
        c.entity(joints[PARENT[i]]).add_child(*joint);
    }
    let skull = c.spawn((Mesh3d(skull_m), MeshMaterial3d(blink[0].clone()), Transform::IDENTITY)).id();
    let head = c.spawn((Mesh3d(head_m), MeshMaterial3d(mat.clone()), Transform::from_xyz(0.0, HEAD_UP, 0.0).with_scale(Vec3::splat(HEAD_SIZE)))).add_child(skull).id();
    c.entity(joints[NECK_BONE]).add_child(head);
    // Sitios donde se pone el material: un puño por mano, y los pies.
    let grips = [0, 1].map(|i| c.spawn((Transform::from_translation(GRIP * Vec3::new(if i == 0 { 1.0 } else { -1.0 }, 1.0, 1.0)).with_rotation(Quat::from_rotation_x(PI / 2.0)), Visibility::default())).id());
    for (i, g) in grips.iter().enumerate() {
        c.entity(joints[WRIST + i]).add_child(*g);
    }
    let deck = c.spawn((Transform::IDENTITY, Visibility::default())).id();
    // Una caja holgada: los brazos en alto y las volteretas se salen de la del patrón.
    let skin = c
        .spawn((
            Mesh3d(body_m),
            MeshMaterial3d(mat),
            SkinnedMesh { inverse_bindposes, joints: joints.to_vec() },
            Transform::IDENTITY,
            Aabb::from_min_max(Vec3::new(-1.1, -0.6, -1.1), Vec3::new(1.1, 2.6, 1.1)),
            NoAutoAabb,
        ))
        .id();
    c.spawn((
        at,
        Visibility::default(),
        AvatarParts { joints, skirt: flared(spec), bones, face: Face { skull, blink, spec: spec.clone(), mirrored, wanted: (Expr::Calm, true), shown: (Expr::Calm, true) }, scale: spec.scale(), head, grips, deck },
        AvatarAnim::default(),
    ))
    .add_children(&[joints[BODY], skin, deck])
    .id()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Todas las combinaciones de un rasgo deben producir geometría finita y ligera: hay
    /// escenas con 24 avatares.
    #[test]
    fn every_look_builds() {
        for f in [Field::Hair, Field::Hat, Field::Nose, Field::Detail] {
            for v in 0..f.count() {
                for hat in if f == Field::Hair { 0..HAT_NAMES.len() } else { 0..1 } {
                    let mut s = AvatarSpec { hat: hat as u8, ..default() };
                    *s.field_mut(f) = v as u8;
                    let g = head_geo(&s);
                    assert!((400..16_000).contains(&g.vertex_count()), "{f:?}={v}: {} vértices", g.vertex_count());
                    assert!(g.points().iter().all(|p| p.is_finite()));
                }
            }
        }
        head_geo(&AvatarSpec::michael());
    }

    /// Proporciones de persona: casi cuatro cabezas de alto y piernas largas.
    #[test]
    fn proportions_are_human() {
        let head = 2.0 * HEAD.y * HEAD_SIZE;
        let crown = HIP + NECK + HEAD_UP + HEAD.y * HEAD_SIZE;
        assert!((1.7..1.82).contains(&crown) && (crown - TOP).abs() < 0.08);
        assert!((3.4..4.2).contains(&(crown / head)));
        assert!(HIP / crown > 0.4);
        // El cuello se ve entre la barbilla y los hombros.
        let chin = HIP + NECK + HEAD_UP - HEAD.y * HEAD_SIZE;
        for girl in [false, true] {
            assert!(chin > Bones::new(girl).shoulder.y + 0.08, "{chin}");
        }
    }
}
