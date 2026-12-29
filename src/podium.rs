//! Podio 3D, confeti y tabla de resultados: la gala con la que acaba cada actividad.

use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::avatar::Anim;
use crate::booth::Photos;
use crate::geo::*;
use crate::kit::Kit;
use crate::decor::{balloon, beam, column, curtain, light_material, spotlight, stand, star, string_lights, trophy, xyz};
use crate::play::Ttl;
use crate::sky;
use crate::state::*;
use crate::textures::Tex;
use crate::ui::nav::Spring;
use crate::ui::scenery::CameraRig;
use crate::ui::widgets::*;

#[derive(Component)]
pub struct Confetti {
    velocity: Vec3,
    spin: Vec3,
    /// Altura a la que reaparece; `None` = se queda en el suelo.
    respawn: Option<f32>,
    floor: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (fall, alive));
}

/// Lo que da vida al escenario de gala.
#[derive(Component)]
enum Alive {
    /// Gira despacio sobre su eje Z, en radianes por segundo.
    Turn(f32),
    /// Foco que barre a los lados.
    Sweep { base: Quat, phase: f32 },
    /// Globo que se mece en el aire.
    Bob { y: f32, phase: f32 },
}

fn alive(time: Res<Time>, mut q: Query<(&Alive, &mut Transform)>) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (a, mut at) in &mut q {
        match a {
            Alive::Turn(w) => at.rotate_local_z(w * dt),
            Alive::Sweep { base, phase } => at.rotation = *base * Quat::from_euler(EulerRot::ZXY, 0.3 * (t * 0.8 + phase).sin(), 0.14 * (t * 0.57 + phase * 1.7).cos(), 0.0),
            Alive::Bob { y, phase } => {
                at.translation.y = y + 0.16 * (t * 1.1 + phase).sin();
                at.rotation = Quat::from_rotation_z(0.09 * (t * 0.8 + phase).cos());
            }
        }
    }
}

fn fall(time: Res<Time>, mut q: Query<(&mut Confetti, &mut Transform)>) {
    let dt = time.delta_secs();
    let now = time.elapsed_secs();
    for (mut c, mut t) in &mut q {
        if t.translation.y <= c.floor {
            match c.respawn {
                Some(y) => {
                    t.translation.y = y;
                    c.velocity = Vec3::NEG_Y;
                }
                None => continue,
            }
        }
        // Frena hasta una velocidad de papel cayendo, con balanceo lateral.
        let sway = Vec3::new((now * 2.0 + c.spin.x * 3.0).sin(), 0.0, (now * 1.7 + c.spin.y * 3.0).cos()) * 0.7;
        let target = Vec3::NEG_Y * 1.7 + sway;
        c.velocity = c.velocity.lerp(target, 1.0 - (-1.8 * dt).exp());
        t.translation += c.velocity * dt;
        t.rotate_local(Quat::from_scaled_axis(c.spin * dt * 5.0));
    }
}

/// Lluvia continua (`rain`) o explosión de confeti desde un punto.
pub fn confetti(kit: &mut Kit, center: Vec3, count: usize, rain: bool) -> Vec<Entity> {
    let glow = kit.mats.glow.clone();
    let meshes: Vec<Handle<Mesh>> = PLAYER_COLORS
        .iter()
        .enumerate()
        .map(|(i, c)| {
            kit.cached_kind("confeti", i, || {
                let mut g = Geo::new();
                g.rounded_box(Vec3::ZERO, Vec3::new(0.075, 0.008, 0.045), 0.006, lighten(*c, 0.15));
                g
            })
        })
        .collect();
    let r = || rand::random::<f32>() * 2.0 - 1.0;
    (0..count)
        .map(|i| {
            let (pos, velocity) = if rain {
                (center + Vec3::new(r() * 7.0, 4.0 + r() * 4.0, r() * 3.0), Vec3::NEG_Y)
            } else {
                let a = rand::random::<f32>() * TAU;
                (center, Vec3::new(a.cos() * 4.0, 5.0 + 4.0 * rand::random::<f32>(), a.sin() * 4.0))
            };
            let e = kit.commands.spawn((
                Mesh3d(meshes[i % meshes.len()].clone()),
                MeshMaterial3d(glow.clone()),
                Transform::from_translation(pos),
                NotShadowCaster,
                Confetti { velocity, spin: Vec3::new(r(), r(), r()), respawn: rain.then_some(center.y + 8.0), floor: 0.02 },
            )).id();
            if !rain {
                kit.commands.entity(e).insert(Ttl(4.0));
            }
            e
        })
        .collect()
}

const STEPS: [(f32, f32, Color); 3] = [(0.0, 2.25, hex(0xffc93a)), (-1.75, 1.8, hex(0xb4c1de)), (1.75, 1.5, hex(0xe08f4e))];
const GOLD_TRIM: Color = hex(0xf2bd45);

/// Todo lo que no se mueve, en una sola malla: tarima redonda, escalones, alfombra, podio,
/// columnas con trofeos y gradas con público.
fn gala() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Tiles).cylinder(Vec3::NEG_Y * 1.3, 34.0, 0.3, 0.01, hex(0x41307f));
    // Tarima de tres pisos, con su cinta de oro y sus bombillas.
    for (r, y, c) in [(8.6f32, -1.0f32, hex(0x5a3fb0)), (7.3, -0.67, hex(0x6e4fcb)), (6.0, -0.34, hex(0x8462e0))] {
        g.tex(Tex::Velvet).cylinder(Vec3::Y * y, r, 0.33, 0.04, c);
        g.tex(Tex::Metal).torus(Vec3::Y * (y + 0.3), r, 0.05, GOLD_TRIM);
        let n = (r * 6.0) as usize;
        for k in 0..n {
            let a = (k as f32 + 0.5) / n as f32 * TAU;
            if a.sin() > -0.35 {
                g.tex(Tex::Lamp).ellipsoid_res(Vec3::new(a.cos() * (r + 0.03), y + 0.14, a.sin() * (r + 0.03)), Vec3::splat(0.065), hex(0xffe9a8), 8, 6);
            }
        }
    }
    // Suelo de la tarima: rayos de dos tonos que salen del podio.
    for k in 0..32 {
        let (a, b) = (k as f32 / 32.0 * TAU, (k + 1) as f32 / 32.0 * TAU);
        let rim: Vec<Vec3> = (0..=3).map(|j| b + (a - b) * j as f32 / 3.0).map(|t| Vec3::new(t.cos() * 5.7, 0.0, t.sin() * 5.7)).collect();
        g.tex(Tex::Cloth).fan(Vec3::Y * 0.006, &rim.iter().map(|p| *p + Vec3::Y * 0.006).collect::<Vec<_>>(), |_| Vec3::Y, if k % 2 == 0 { hex(0xab8ff6) } else { hex(0x7756d6) });
    }
    // Alfombra roja que baja de la tarima.
    for (z, y, half) in [(3.9f32, 0.02f32, 2.0f32), (6.7, -0.32, 0.72), (8.0, -0.65, 0.68), (11.6, -0.98, 3.1)] {
        g.tex(Tex::Metal).block(Vec3::new(0.0, y - 0.012, z), Vec3::new(1.52, 0.012, half), GOLD_TRIM);
        g.tex(Tex::Velvet).block(Vec3::new(0.0, y, z), Vec3::new(1.38, 0.016, half), hex(0xd8264d));
    }
    // Podio: zócalo, cuerpo, cinta de oro y tapa clara.
    for (k, (x, h, c)) in STEPS.into_iter().enumerate() {
        let at = Vec3::new(x, 0.0, 0.0);
        g.tex(Tex::Plain).rounded_box(at + Vec3::Y * 0.1, Vec3::new(0.87, 0.1, 0.84), 0.04, darken(c, 0.35));
        g.rounded_box(at + Vec3::Y * h / 2.0, Vec3::new(0.84, h / 2.0, 0.75), 0.07, c);
        g.rounded_box(at + Vec3::new(0.0, h * 0.42, 0.72), Vec3::new(0.62, h * 0.28, 0.06), 0.05, lighten(c, 0.28));
        g.tex(Tex::Metal).rounded_box(at + Vec3::Y * (h - 0.13), Vec3::new(0.87, 0.045, 0.78), 0.03, darken(c, 0.12));
        g.tex(Tex::Plain).rounded_box(at + Vec3::Y * (h - 0.035), Vec3::new(0.86, 0.05, 0.77), 0.035, lighten(c, 0.6));
        // Tres, dos o una estrella en el frente, según el puesto.
        let stars = 3 - k;
        for s in 0..stars {
            let sx = (s as f32 - (stars as f32 - 1.0) / 2.0) * 0.4;
            let lift = if stars == 3 && s == 1 { 0.13 } else { 0.0 };
            g.tex(Tex::Lamp).prism(&star_outline(5, 0.2, 0.095), 0.06, Transform::from_translation(at + Vec3::new(sx, h * 0.42 + lift, 0.8)), Color::WHITE);
        }
    }
    // Columnas con trofeos a los lados y, detrás, el telón con sus bombillas.
    for (x, z, h) in [(-4.6f32, -1.4f32, 2.7f32), (4.6, -1.4, 2.7), (-6.4, -3.4, 4.0), (6.4, -3.4, 4.0)] {
        g.append(&column(h, 0.36, hex(0xf6efff)), xyz(x, -0.02, z));
        g.append(&trophy(), xyz(x, h, z).with_scale(Vec3::splat(0.9)));
    }
    for (x, yaw, c) in [(0.0f32, 0.0f32, hex(0x7d1f6b)), (-14.0, 0.62, hex(0xa8265f)), (14.0, -0.62, hex(0xa8265f))] {
        g.append(&curtain(if x == 0.0 { 17.0 } else { 15.0 }, 15.5, c), xyz(x, -1.0, if x == 0.0 { -9.5 } else { -6.6 }).with_rotation(Quat::from_rotation_y(yaw)));
    }
    for k in 0..4 {
        let x = k as f32 * 6.0 - 12.0;
        string_lights(&mut g, Vec3::new(x, 10.6, -7.6), Vec3::new(x + 6.0, 10.6, -7.6), 1.5);
        string_lights(&mut g, Vec3::new(x + 3.0, 9.0, -8.2), Vec3::new(x + 9.0, 9.0, -8.2), 1.2);
    }
    for (x, yaw) in [(-12.4f32, 1.05f32), (12.4, -1.05)] {
        g.append(&stand(9.0, 4, if x < 0.0 { 12 } else { 640 }), xyz(x, -1.0, 1.6).with_rotation(Quat::from_rotation_y(yaw)));
    }
    // Aro de estrellas dorado detrás de quien gana.
    g.tex(Tex::Metal).torus_oriented(Vec3::new(0.0, 4.4, -4.6), Quat::from_rotation_x(PI / 2.0), 3.5, 0.2, GOLD_TRIM);
    g.torus_oriented(Vec3::new(0.0, 4.4, -4.6), Quat::from_rotation_x(PI / 2.0), 3.0, 0.07, hex(0xfff0c0));
    for k in 0..28 {
        let a = k as f32 / 28.0 * TAU;
        g.tex(Tex::Lamp).ellipsoid_res(Vec3::new(a.cos() * 3.5, 4.4 + a.sin() * 3.5, -4.37), Vec3::splat(0.12), if k % 2 == 0 { hex(0xfff6cf) } else { hex(0xff9ec6) }, 10, 8);
    }
    g.append(&star(0.95, hex(0xffd84d)), xyz(0.0, 8.2, -4.5));
    for (s, r) in [(-1.0f32, 0.55f32), (1.0, 0.55)] {
        g.append(&star(r, hex(0xfff0b0)), xyz(s * 1.75, 7.75, -4.5).with_rotation(Quat::from_rotation_z(-s * 0.3)));
    }
    g
}

/// Escena de podio con todos los jugadores; `order` va del primero al último y los
/// `winners` primeros comparten la victoria, aunque no quepan en los escalones.
pub fn spawn(kit: &mut Kit, root: Entity, session: &Session, order: &[usize], winners: usize, rig: &mut CameraRig) {
    sky::spawn_around(kit, root, hex(0x4a2f9a), hex(0x1b1450), 1.0);
    let mesh = kit.cached("gala", gala);
    let toy = kit.mats.toy.clone();
    let mut kids = vec![kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::IDENTITY)).id()];

    // Rayos de luz que giran tras el aro y focos que barren el escenario.
    let light = light_material(kit);
    let rays = kit.cached("rayos de gala", || {
        let mut g = Geo::new();
        for i in 0..16 {
            let (a, b) = (i as f32 / 16.0 * TAU, (i as f32 + 0.5) / 16.0 * TAU);
            let (a, b) = (Vec2::from_angle(a), Vec2::from_angle(b));
            g.surface(1, 8, false, |u, v| (a.lerp(b, u) * v * 11.0).extend(0.0), |p, _| hex(0xffcf7a).with_alpha(0.34 * (1.0 - p.truncate().length() / 11.0).max(0.0)));
        }
        g
    });
    kids.push(kit.commands.spawn((Mesh3d(rays), MeshMaterial3d(light.clone()), Transform::from_xyz(0.0, 4.4, -5.4), Alive::Turn(0.12), NotShadowCaster)).id());
    for (k, x) in [-8.0f32, -4.6, 4.6, 8.0].into_iter().enumerate() {
        let c = [hex(0x8ad0ff), hex(0xff8ac0), hex(0xffd98a), hex(0xb8a0ff)][k];
        let (can, cone) = (kit.cached_kind("foco de gala", k, || spotlight(c)), kit.cached_kind("haz de gala", k, || beam(c, 13.0, 1.7)));
        let at = Transform::from_xyz(x, 11.4, -3.2);
        kids.push(kit.commands.spawn((Mesh3d(can), MeshMaterial3d(toy.clone()), at)).id());
        let base = Quat::from_rotation_z(x * 0.045) * Quat::from_rotation_x(-0.2);
        kids.push(kit.commands.spawn((Mesh3d(cone), MeshMaterial3d(light.clone()), at.with_rotation(base), Alive::Sweep { base, phase: k as f32 * 1.9 }, NotShadowCaster)).id());
    }
    // El foco de quien gana no se mueve.
    let cone = kit.cached("haz de quien gana", || beam(hex(0xfff0c4), 11.0, 1.5));
    kids.push(kit.commands.spawn((Mesh3d(cone), MeshMaterial3d(light), Transform::from_xyz(0.0, 13.1, 0.0), NotShadowCaster)).id());
    for k in 0..10usize {
        let (side, j) = (if k % 2 == 0 { -1.0 } else { 1.0 }, (k / 2) as f32);
        let (x, y) = (side * (3.3 + 0.55 * (j * 1.7).sin().abs() + 0.42 * j), 3.6 + 0.75 * ((j * 2.3).cos() + 1.0));
        let mesh = kit.cached_kind("globo de gala", k % 8, || balloon(PLAYER_COLORS[k % 8]));
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_xyz(x, y, -2.6 - 0.35 * j), Alive::Bob { y, phase: j * 1.3 + side }, NotShadowCaster)).id());
    }
    for (k, &i) in order.iter().enumerate() {
        // Dos que ganan juntos comparten lo más alto; una pareja que no lo logra se queda abajo.
        let side = if k == 0 { -1.0 } else { 1.0 };
        let (at, anim) = match k {
            _ if order.len() == 2 && winners == 2 => (Vec3::new(side * 0.44, STEPS[0].1 + 0.015, 0.0), [Anim::Party, Anim::Cheer][k]),
            _ if winners == 0 => (Vec3::new((k as f32 - (order.len() as f32 - 1.0) / 2.0) * 1.1, 0.0, 1.6), Anim::Sad),
            0..=2 => (Vec3::new(STEPS[k].0, STEPS[k].1 + 0.015, 0.0), [Anim::Party, Anim::Cheer, Anim::Wave][k]),
            _ => {
                // Delante del podio: primero a los lados y luego en los huecos, para no tapar a nadie.
                let x = [-2.6, 2.6, -0.88, 0.88, 0.0][(k - 3) % 5];
                (Vec3::new(x, 0.0, 1.5), if k < winners { Anim::Cheer } else { Anim::Sad })
            }
        };
        let turn = Quat::from_rotation_y(-at.x * 0.06);
        kids.push(kit.avatar_playing(&session.players[i].spec, Transform::from_translation(at).with_rotation(turn), anim, k as f32 * 0.6));
    }
    kids.extend(confetti(kit, Vec3::new(0.0, 1.0, -0.5), 130, true));
    // Dos cañones de confeti a los lados.
    for x in [-3.4, 3.4] {
        kids.extend(confetti(kit, Vec3::new(x, 0.3, 0.6), 34, false));
    }
    kit.adopt(root, &kids);
    // La cámara llega volando, se posa en quien gana y se abre para que quepan todos. El podio
    // queda siempre a la izquierda: la tabla ocupa la derecha.
    rig.speed = 2.0;
    rig.fly(
        vec![
            (Vec3::new(-8.5, 9.5, 13.0), Vec3::new(1.0, 5.4, -3.0), 0.78),
            (Vec3::new(-3.4, 4.6, 7.0), Vec3::new(1.0, 3.5, 0.0), 0.6),
            (Vec3::new(1.2, 3.5, 5.8), Vec3::new(1.2, 3.25, 0.0), 0.5),
            (Vec3::new(1.9, 3.3, 7.6), Vec3::new(1.65, 2.9, 0.0), 0.52),
            (Vec3::new(2.7, 3.3, 12.4), Vec3::new(2.45, 2.15, 0.0), 0.56),
        ],
        3.6,
    );
    rig.drift(0.05, 0.06);
}

pub struct Row {
    pub player: usize,
    pub place: usize,
    pub detail: String,
    /// Lo ganado.
    pub extra: String,
}

pub fn table(p: &mut Ui, title: &str, rows: &[Row], session: &Session, photos: &mut Photos) {
    let h = if rows.len() > 5 { 57.0 } else { 78.0 };
    let total = 92.0 + rows.len() as f32 * (h + 6.0);
    window(p, 716.0, ((600.0 - total) / 2.0).max(14.0), 532.0, total, |p| {
        p.spawn(centered(at(0.0, 8.0, 526.0, 68.0))).with_children(|p| stroked(p, title, Stroke::title(38.0, INK)));
        for (k, r) in rows.iter().enumerate() {
            let c = PLAYER_COLORS[r.player];
            let y = 80.0 + k as f32 * (h + 6.0);
            let face = photos.portrait(&session.players[r.player].spec);
            p.spawn((
                Node { align_items: AlignItems::Center, column_gap: px(12.0), padding: UiRect::horizontal(px(12.0)), border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(18.0)), ..at(14.0, y, 498.0, h) },
                if r.place == 1 { vertical(hex(0xfff6d2), hex(0xffd873)) } else { vertical(Color::WHITE, hex(0xdde3f5)) },
                BorderColor::all(Color::WHITE),
                bevel(r.place == 1),
                raised(if r.place == 1 { GOLD } else { VIOLET }, 0.55),
                Spring::pop(0.12 * k as f32),
            ))
            .with_children(|p| {
                reflect(p, BorderRadius::all(px(14.0)), percent(44.0), 0.8);
                p.spawn(Node { width: px(54.0), justify_content: JustifyContent::Center, ..default() })
                    .with_children(|p| stroked(p, &format!("{}º", r.place), Stroke { size: h * 0.48, fill: if r.place == 1 { hex(0xc47a00) } else { hex(0x77809c) }, outline: Color::WHITE, width: 0.0, shadow: None }));
                portrait(p, h - 14.0, c, face);
                p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::FlexStart, flex_grow: 1.0, ..default() }).with_children(|p| {
                    label(p, session.name(r.player), 24.0, darken(c, 0.12));
                    label(p, r.detail.clone(), 18.0, INK);
                });
                if !r.extra.is_empty() {
                    chip(p, r.extra.clone(), 16.0, GOLD, hex(0x6b4300));
                }
            });
        }
    });
}
