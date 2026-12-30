//! Lo que se mueve en la isla: barcos que cabecean, gaviotas, el haz del faro, lo que solo sale
//! a ciertas horas.

use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::relief::BAY;
use super::sights::When;
use super::{build, swell};
use crate::decor::{self, dice};
use crate::geo::*;
use crate::kit::Kit;
use crate::sky::Mood;
use crate::state::Daytime;
use crate::textures::Tex;

/// Flota en la bahía: sube, baja y se inclina con las olas. `base` son coordenadas de la isla.
#[derive(Component)]
pub(super) struct Afloat {
    pub base: Transform,
    pub phase: f32,
}

/// Da vueltas alrededor de un punto, mirando hacia donde va.
#[derive(Component)]
pub(super) struct Circles {
    pub center: Vec3,
    pub r: f32,
    /// Radianes por segundo.
    pub speed: f32,
    pub phase: f32,
    /// Cuánto sube y baja, y cuánto se inclina al virar.
    pub bob: f32,
    pub bank: f32,
}

/// Haz del faro: solo gira y se enciende de noche.
#[derive(Component)]
struct Beam;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (float, circle, sweep, drizzle, leap, hours));
}

/// Solo sale a su hora.
#[derive(Component)]
pub struct Shown(pub When);

fn hours(mood: Res<Mood>, mut q: Query<(&Shown, &mut Visibility)>) {
    let t = match mood.now.night {
        n if n > 0.6 => Daytime::Night,
        n if n > 0.12 => Daytime::Sunset,
        _ => Daytime::Day,
    };
    for (s, mut v) in &mut q {
        v.set_if_neq(if s.0.at(t) { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Salta fuera del agua en arco, se zambulle y vuelve a empezar.
#[derive(Component)]
pub(super) struct Leap {
    pub from: Vec3,
    /// Lo que avanza en cada vuelta: a la mitad está fuera del agua.
    pub run: Vec3,
    pub height: f32,
    pub seconds: f32,
    pub phase: f32,
}

fn leap(time: Res<Time>, mut q: Query<(&Leap, &mut Transform)>) {
    for (l, mut at) in &mut q {
        let k = (time.elapsed_secs_wrapped() / l.seconds + l.phase).fract();
        let arc = |k: f32| l.from + l.run * k + Vec3::Y * (l.height * (1.0 - (k * 4.0 - 2.0).powi(2)) - 0.4).max(-3.5);
        at.translation = arc(k);
        at.look_to(arc(k + 0.01) - arc(k), Vec3::Y);
    }
}

fn float(time: Res<Time>, mut q: Query<(&Afloat, &mut Transform, &InheritedVisibility)>) {
    let t = time.elapsed_secs_wrapped();
    for (a, mut at, seen) in &mut q {
        if !seen.get() { continue }
        let p = a.base.translation;
        let (d, k) = (1.6, t * 0.9 + a.phase * 1.9);
        let h = |x: f32, z: f32| swell(p.x + x, p.z + z, t);
        let (sx, sz) = ((h(d, 0.0) - h(-d, 0.0)) / (2.0 * d), (h(0.0, d) - h(0.0, -d)) / (2.0 * d));
        at.translation = p + Vec3::Y * (h(0.0, 0.0) + 0.03 * k.sin());
        at.rotation = Quat::from_rotation_z(sx * 0.8 + 0.025 * k.sin()) * Quat::from_rotation_x(-sz * 0.8 + 0.015 * (k * 0.8).cos()) * a.base.rotation;
    }
}

fn circle(time: Res<Time>, mut q: Query<(&Circles, &mut Transform)>) {
    let t = time.elapsed_secs_wrapped();
    for (c, mut at) in &mut q {
        let a = c.phase + t * c.speed;
        at.translation = c.center + Vec3::new(a.cos() * c.r, c.bob * (t * 0.7 + c.phase * 3.0).sin(), a.sin() * c.r);
        // El morro va hacia +X.
        at.rotation = Quat::from_rotation_y(-a - PI / 2.0 * c.speed.signum()) * Quat::from_rotation_x(c.bank * c.speed.signum());
    }
}

fn sweep(time: Res<Time>, mood: Res<Mood>, mut q: Query<(&mut Transform, &mut Visibility), With<Beam>>) {
    for (mut at, mut v) in &mut q {
        v.set_if_neq(if mood.now.night > 0.5 { Visibility::Inherited } else { Visibility::Hidden });
        at.rotation = Quat::from_rotation_y(time.elapsed_secs_wrapped() * 0.55);
    }
}

/// Nubecilla de agua pulverizada que crece, sube y se deshace una y otra vez.
#[derive(Component)]
pub(super) struct Puff {
    pub from: Vec3,
    pub to: Vec3,
    pub size: f32,
    pub seconds: f32,
    pub phase: f32,
}

fn drizzle(time: Res<Time>, mut q: Query<(&Puff, &mut Transform)>) {
    for (p, mut at) in &mut q {
        let k = (time.elapsed_secs_wrapped() / p.seconds + p.phase).fract();
        at.translation = p.from.lerp(p.to, k);
        at.scale = Vec3::splat(p.size * (k * PI).sin().max(0.01) * (0.6 + 0.8 * k));
    }
}

/// Columna de vapor, humo o espuma: `n` nubecillas de `size` que van de `from` a `to`.
pub(super) fn plume(kit: &mut Kit, n: usize, from: Vec3, to: Vec3, wide: f32, size: f32, seconds: f32, c: Color) -> Vec<Entity> {
    let mesh = kit.cached("vapor", || {
        let mut g = Geo::new();
        g.surface(14, 9, true, |u, v| sphere_dir(u, v) * (1.0 + 0.12 * (u * TAU * 3.0).sin() * (v * PI).sin()), |_, _| Color::WHITE);
        g
    });
    let m = kit.material("vapor", c, |c| StandardMaterial { base_color: c, alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.0, diffuse_transmission: 0.6, ..default() });
    (0..n).map(|k| {
        let off = |s: usize| Vec3::new(dice(k * 3 + s) - 0.5, 0.3 * (dice(k * 3 + s + 1) - 0.5), dice(k * 3 + s + 2) - 0.5) * 2.0 * wide;
        let p = Puff { from: from + off(5), to: to + off(90) * 1.4, size: size * (0.7 + 0.6 * dice(k + 7)), seconds: seconds * (0.8 + 0.4 * dice(k + 17)), phase: k as f32 / n as f32 };
        kit.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(m.clone()), Transform::from_scale(Vec3::splat(0.01)), NotShadowCaster, p)).id()
    }).collect()
}

/// Los dos haces del faro, con la linterna en `at`.
pub(super) fn beam(kit: &mut Kit, kids: &mut Vec<Entity>, at: Vec3) {
    let light = decor::light_material(kit);
    let mut g = Geo::new();
    for s in [0.0, PI] {
        let mut b = Geo::new();
        b.surface(18, 8, true, |u, v| {
            let a = -u * TAU;
            let r = 0.9 + 13.0 * v;
            Vec3::new(a.cos() * r, a.sin() * r * 0.8, 1.6 + v * 170.0)
        }, |p, _| Color::linear_rgba(1.0, 0.86, 0.55, 0.16 * (1.0 - p.z / 172.0).max(0.0).powf(1.6)));
        g.append(&b, Transform::from_rotation(Quat::from_rotation_y(s)));
    }
    g.ball(Vec3::ZERO, 1.2, Color::linear_rgba(1.0, 0.9, 0.6, 1.0));
    let e = kit.geo(g, &light, Transform::from_translation(at));
    kit.commands.entity(e).insert((Beam, NotShadowCaster, Visibility::Hidden));
    kids.push(e);
}

/// Dónde están los tres veleros de la bahía, en la isla: la misma cuenta que hace `circle`.
pub fn sailboats(t: f32) -> [Vec3; 3] {
    [0, 1, 2].map(|k| {
        let r = 90.0 + 30.0 * k as f32;
        let a = k as f32 * 2.2 + 0.7 + t * 1.9 / r * if k % 2 == 0 { 1.0 } else { -1.0 };
        Vec3::new(BAY.x + a.cos() * r, 0.0, BAY.y + 10.0 + a.sin() * r)
    })
}

pub(super) fn spawn(kit: &mut Kit, kids: &mut Vec<Entity>) {
    // Agua pulverizada donde rompe la cascada.
    let foot = super::scene::fall_foot();
    kids.extend(plume(kit, 14, foot, foot + Vec3::Y * 9.0, 5.5, 3.6, 5.0, Color::srgba(0.95, 0.99, 1.0, 0.20)));
    // Gaviotas en tres bandadas: la bahía, el faro y el embarcadero.
    let toy = kit.mats.toy.clone();
    let gull = kit.cached("gaviota de la isla", gull);
    for k in 0..18 {
        let (c, r) = [(Vec3::new(20.0, 26.0, 120.0), 70.0), (Vec3::new(690.0, 44.0, 220.0), 34.0), (Vec3::new(-120.0, 20.0, 10.0), 40.0)][k % 3];
        let speed = (0.10 + 0.08 * dice(k)) * if k % 2 == 0 { 1.0 } else { -1.0 };
        let c = c + Vec3::new(0.0, 14.0 * dice(k + 40), 0.0);
        kids.push(kit.commands.spawn((Mesh3d(gull.clone()), MeshMaterial3d(toy.clone()), Transform::default(), NotShadowCaster, Circles { center: c, r: r * (0.5 + dice(k + 9)), speed, phase: k as f32 * 1.7, bob: 3.0, bank: 0.35 })).id());
    }
    // Veleros de paseo por la bahía y mar adentro.
    for k in 0..5 {
        let (c, r) = if k < 3 { (Vec3::new(BAY.x, 0.0, BAY.y + 10.0), 90.0 + 30.0 * k as f32) } else { (Vec3::new(0.0, 0.0, 60.0), 900.0 + 60.0 * k as f32) };
        let speed = 1.9 / r * if k % 2 == 0 { 1.0 } else { -1.0 };
        let holder = kit.root(Transform::default());
        kit.commands.entity(holder).insert(Circles { center: c, r, speed, phase: k as f32 * 2.2 + 0.7, bob: 0.08, bank: 0.0 });
        let mut own = vec![];
        // El casco tiene la proa a −Z y quien da vueltas mira a +X.
        build::boat(kit, &mut own, k % 3, Transform::from_rotation(Quat::from_rotation_z(0.10) * Quat::from_rotation_y(-PI / 2.0)).with_scale(Vec3::splat(if k < 3 { 1.0 } else { 1.8 })), k as f32);
        own.iter().for_each(|e| { kit.commands.entity(*e).remove::<Afloat>(); });
        kit.adopt(holder, &own);
        kids.push(holder);
    }
}

/// Gaviota planeando hacia +X, de metro y medio de punta a punta.
fn gull() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Plain).ellipsoid_res(Vec3::ZERO, Vec3::new(0.42, 0.12, 0.12), Color::WHITE, 9, 6).ellipsoid_res(Vec3::new(0.38, 0.07, 0.0), Vec3::splat(0.1), Color::WHITE, 7, 5);
    g.cone(Vec3::new(0.46, 0.05, 0.0), 0.04, 0.07, hex(0xff9a2e));
    for s in [-1.0f32, 1.0] {
        for f in [0.0, 1.0] {
            g.surface(4, 1, false, |u, v| {
                let u = if (f > 0.0) == (s > 0.0) { u } else { 1.0 - u };
                let chord = 0.30 * (1.0 - u * 0.75);
                Vec3::new(0.12 - 0.34 * u * u + chord * (v - 0.5), 0.06 + 0.30 * (u * 2.2).sin() - 0.12 * u, s * (0.06 + u * 1.05))
            }, |p, _| if p.z.abs() > 0.88 { hex(0x4a4f5a) } else { hex(0xe6edf4) });
        }
    }
    g
}
