//! Lo que se ve: banderas, salidas y estanques, que están siempre en la isla; y la bola, la línea de
//! tiro y la rejilla del green, que solo salen en la partida.

use std::f32::consts::TAU;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::course::Field;
use super::physics::{CUP, Turf};
use crate::catalog::{ActivityId, Sport};
use crate::decor::{self, dice};
use crate::gear::{self, Look, Piece, radius};
use crate::geo::*;
use crate::island::links::{Hole, holes, ponds};
use crate::island::{self, venue as site};
use crate::kit::Kit;
use crate::props;
use crate::sky::Mood;
use crate::state::{Lobby, Screen};
use crate::textures::{Painter, Tex};
use crate::ui::scenery::CameraRig;
use crate::ui::world::WorldLabel;

/// La bola y la bandera se ven más grandes de lo que son, para que se sigan desde el sofá.
pub const BIG: f32 = 2.1;
pub const TALL: f32 = 1.5;
/// Radio de la bola que se ve.
pub const BALL: f32 = radius::GOLF * BIG;

/// Paso de coordenadas de la isla, en las que se juega, a las del mundo, en las que se dibuja.
#[derive(Clone, Copy)]
pub struct Frame {
    home: Transform,
}

impl Frame {
    pub fn of(s: Sport) -> Self {
        Self { home: site(s).transform() }
    }

    pub fn world(&self, p: Vec3) -> Vec3 {
        self.home.rotation.inverse() * (p - self.home.translation)
    }

    pub fn island(&self, p: Vec3) -> Vec3 {
        self.home.rotation * p + self.home.translation
    }

    /// Una dirección de la isla, en el mundo.
    pub fn way(&self, d: Vec3) -> Vec3 {
        self.home.rotation.inverse() * d
    }

    pub fn place(&self, t: Transform) -> Transform {
        Transform { translation: self.world(t.translation), rotation: self.home.rotation.inverse() * t.rotation, scale: t.scale }
    }
}

fn ground(p: Vec3) -> Vec3 {
    p.with_y(island::height(p.x, p.z))
}

/// Giro de lo que se apoya en el terreno.
fn lean(p: Vec3) -> Quat {
    Quat::from_rotation_arc(Vec3::Y, island::normal(p.x, p.z))
}

/// Colores de las banderas, por tramos de tres hoyos.
pub const CLOTH: [Color; 6] = [hex(0xff5a4d), hex(0xffc42e), hex(0x2f9be8), hex(0xff8a2a), hex(0x9a6bea), hex(0x18b8a6)];

/// La bandera de cada hoyo: se quita de en medio al patear.
#[derive(Component)]
pub struct Banner(pub usize);

/// Lo que solo pinta algo en una de las dos formas de jugar el campo: las banderas y las cestas se
/// ven siempre, menos cuando se juega a la otra, que estorban.
#[derive(Component)]
pub struct Only(pub ActivityId);

pub fn make_room(lobby: Res<Lobby>, screen: Res<State<Screen>>, mut q: Query<(&Only, &mut Visibility)>) {
    let links = [ActivityId::Golf, ActivityId::DiscGolf];
    let busy = *screen.get() == Screen::Match && links.contains(&lobby.activity);
    for (o, mut v) in &mut q {
        v.set_if_neq(if busy && o.0 != lobby.activity { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// Durante un turno solo sale el nombre de quien juega: los de quienes esperan, juntos, se amontonan.
/// Con `who` a nada, los de todos; a solas, ninguno.
pub fn name_only(labels: &mut Query<&mut WorldLabel>, avatars: &[Entity], who: Option<usize>) {
    for mut l in labels {
        let Some(k) = l.follow.and_then(|e| avatars.iter().position(|a| *a == e)) else { continue };
        let reach = if avatars.len() > 1 && who.is_none_or(|w| w == k) { f32::MAX } else { 0.0 };
        if l.reach != reach {
            l.reach = reach;
        }
    }
}

/// A dónde va la bandera del hoyo en juego.
#[derive(Resource, Default)]
pub struct Tended {
    pub hole: usize,
    pub out: bool,
}

pub fn tend(tended: Option<Res<Tended>>, time: Res<Time>, mut q: Query<(&Banner, &mut Transform)>) {
    for (b, mut t) in &mut q {
        let out = tended.as_ref().is_some_and(|x| x.out && x.hole == b.0);
        let want = if out { 0.0 } else { TALL };
        if (t.scale.y - want).abs() > 1e-3 {
            let s = t.scale.y + (want - t.scale.y) * (1.0 - (-9.0 * time.delta_secs()).exp());
            t.scale = Vec3::new(TALL * (s / TALL).max(0.3), s.max(1e-3), TALL * (s / TALL).max(0.3));
        }
    }
}

/// Sitio de una bandera u otra cosa vertical en un hoyo, mirando a la calle.
fn upright(h: &Hole, p: Vec3) -> Transform {
    let d = h.tee - h.pin;
    Transform::from_translation(p).with_rotation(Quat::from_rotation_y(d.x.atan2(d.z) + 1.2))
}

/// Cartel de la salida: número de hoyo, par y metros.
fn board(k: usize, h: &Hole) -> Image {
    let mut p = Painter::sized(256, Vec2::new(1.0, 1.0), hex(0x1f7a4d));
    p.rect(Vec2::ZERO, Vec2::splat(0.93), 0.12, hex(0xfff6df)).rect(Vec2::new(0.0, 0.42), Vec2::new(0.86, 0.45), 0.10, CLOTH[k / 3]);
    p.text(&format!("{}", k + 1), Vec2::new(0.0, 0.42), 0.0, 0.62, Color::WHITE);
    p.text(&format!("PAR {}", h.par), Vec2::new(0.0, -0.28), 0.0, 0.28, hex(0x1f5a3c));
    p.text(&format!("{:.0} m", h.length()), Vec2::new(0.0, -0.68), 0.0, 0.24, hex(0x1f5a3c));
    p.image()
}

/// Todo lo fijo del campo: se ve también desde el aire.
pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let f = Frame::of(Sport::Golf);
    let mut g = Geo::new();
    for (k, h) in holes().iter().enumerate() {
        let at = f.place(upright(h, h.pin)).with_scale(Vec3::splat(TALL));
        let e = gear::spawn(kit, Piece::Flag, Look::plain(CLOTH[k / 3]), at);
        kit.commands.entity(e).insert((Banner(k), Only(ActivityId::Golf)));
        kids.push(e);
        // El hoyo: borde blanco y fondo oscuro.
        let cup = f.place(Transform::from_translation(h.pin).with_rotation(lean(h.pin)));
        let mut c = Geo::new();
        c.tex(Tex::Plain).lathe(Vec3::ZERO, &[(CUP * 1.16, 0.006), (CUP * 0.98, 0.012)], 28, hex(0xf6f6ee)).lathe(Vec3::ZERO, &[(CUP * 0.98, 0.011), (0.0, 0.011)], 28, hex(0x17251c));
        g.append(&c, cup);
        // La salida: dos bolas de color, cartel, banco y flores.
        let t = h.transform();
        let side = |x: f32, z: f32| ground(t.transform_point(Vec3::new(x, 0.0, z)));
        for x in [-2.3, 2.3] {
            g.tex(Tex::Plain).ball(f.world(side(x, 0.1)) + Vec3::Y * 0.10, 0.13, CLOTH[k / 3]);
        }
        let post = side(-3.4, -2.4);
        let look = f.place(Transform::from_translation(post).with_rotation(t.rotation * Quat::from_rotation_y(0.45)));
        let mut s = Geo::new();
        s.tex(Tex::Wood);
        for x in [-0.36, 0.36] {
            s.rounded_box(Vec3::new(x, 0.62, -0.045), Vec3::new(0.045, 0.70, 0.035), 0.015, hex(0xb98a5c));
        }
        s.rounded_box(Vec3::new(0.0, 0.98, -0.02), Vec3::new(0.52, 0.52, 0.025), 0.02, hex(0xa67a4e));
        g.append(&s, look);
        let paint = kit.surface("cartel de golf", k, || board(k, h));
        let mesh = kit.cached("tabla de golf", || {
            let mut q = Geo::new();
            let r = 0.48;
            q.tex(Tex::Own).fan(Vec3::ZERO, &[Vec3::new(r, -r, 0.0), Vec3::new(r, r, 0.0), Vec3::new(-r, r, 0.0), Vec3::new(-r, -r, 0.0), Vec3::new(r, -r, 0.0)], |_| Vec3::Z, Color::WHITE);
            q.map_uv(|p| Vec2::new(p.x / (2.0 * r) + 0.5, 0.5 - p.y / (2.0 * r)));
            q
        });
        let at = look * Transform::from_xyz(0.0, 0.98, 0.012);
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(paint), at)).id());
        let seat = side(-5.6, 1.8);
        g.tex(Tex::Wood).append(&decor::bench(), f.place(Transform::from_translation(seat).with_rotation(t.rotation * Quat::from_rotation_y(1.0))));
        for (i, (x, z)) in [(-4.6f32, -0.2f32), (-3.0, -1.0), (-6.6, 0.8), (4.8, 1.6)].into_iter().enumerate() {
            let c = [hex(0xff7da6), hex(0xffd23f), hex(0xffffff), hex(0xc79bff)][(i + k) % 4];
            g.append(&props::flowers(c, (i + k * 3) as f32), f.place(Transform::from_translation(side(x, z))).with_scale(Vec3::splat(1.7)));
        }
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
    for (k, _) in ponds().iter().enumerate() {
        pond(kit, &f, k, kids);
    }
}

/// Agua de estanque.
#[derive(Component)]
pub struct Pool;

/// De noche el agua de los estanques se apaga, como la del mar: si no, parecen piscinas encendidas.
pub fn dim(mood: Res<Mood>, pool: Query<&MeshMaterial3d<StandardMaterial>, With<Pool>>, mut paints: ResMut<Assets<StandardMaterial>>, mut was: Local<f32>) {
    let k = 1.0 - 0.72 * mood.now.night;
    if (k - *was).abs() < 0.01 { return }
    let Some(paint) = pool.iter().next().and_then(|m| paints.get_mut(&m.0)) else { return };
    paint.base_color = Color::srgb(k, k, k);
    *was = k;
}

/// Un estanque: lámina de agua con ondas dibujadas, orilla de piedras y juncos.
fn pond(kit: &mut Kit, f: &Frame, k: usize, kids: &mut Vec<Entity>) {
    let w = ponds()[k];
    let wave = |p: Vec2| (p.y * 1.9 + (p.x * 1.2).sin() * 0.9 + k as f32).sin() * 0.6 + (p.x * 1.5 - p.y * 0.8).sin() * 0.4;
    let mut g = Geo::new();
    g.tex(Tex::Plain).surface(72, 34, true, |u, v| {
        let (a, r) = (-u * TAU, (1.0 - v).max(1e-3) * 1.12);
        let p = w.half * Vec2::new(a.cos(), a.sin()) * r;
        Vec3::new(p.x, wave(p) * 0.015, p.y)
    }, |p, _| {
        let (q, d) = (p.xz(), (p.xz() / w.half).length());
        let base = mix(hex(0x0c7fa6), hex(0x4fd3d6), smooth(0.35, 1.0, d));
        if wave(q) > 0.84 { mix(base, hex(0xe9fbfa), 0.75) } else { mix(base, hex(0x37b4cc), 0.25 * (wave(q) * 0.5 + 0.5)) }
    });
    let at = f.place(Transform::from_translation(w.at));
    let shine = kit.material("agua del estanque", Color::WHITE, |c| StandardMaterial { base_color: c, perceptual_roughness: 0.16, reflectance: 0.45, ..default() });
    let e = kit.geo(g, &shine, at);
    kit.commands.entity(e).insert((NotShadowCaster, Pool));
    kids.push(e);
    let mut g = Geo::new();
    let n = 34;
    for i in 0..n {
        let id = i + k * 57;
        let a = (i as f32 + 0.7 * dice(id)) / n as f32 * TAU;
        let p = w.at + (w.half * Vec2::from_angle(a) * (1.0 + 0.07 * dice(id + 9))).extend(0.0).xzy();
        let on = f.world(ground(p));
        let spin = Quat::from_rotation_y(dice(id + 3) * TAU);
        if i % 4 == 0 {
            for j in 0..7 {
                let q = on + Vec3::new(dice(id + j) - 0.5, 0.0, dice(id + j + 40) - 0.5) * 0.9;
                let top = q + Vec3::new(0.2 * (dice(id + j + 7) - 0.5), 0.9 + 0.7 * dice(id + j + 3), 0.1);
                g.tex(Tex::Leaf).tube_tapered(&[q - Vec3::Y * 0.1, q.lerp(top, 0.5), top], |t| 0.028 * (1.0 - 0.7 * t), mix(hex(0x6fa83c), hex(0xa7c95a), dice(id + j)));
                if j % 3 == 0 {
                    g.tex(Tex::Velvet).capsule(top - Vec3::Y * 0.22, top, 0.05, 0.045, hex(0x8a5a34));
                }
            }
        } else {
            let s = 0.45 + 0.75 * dice(id + 21);
            g.append(&props::rock(mix(hex(0xd9d0c0), hex(0xb7ad9c), dice(id + 5)), i as f32), Transform::from_translation(on - Vec3::Y * 0.12 * s).with_rotation(spin).with_scale(Vec3::splat(s)));
        }
    }
    // Nenúfares.
    for i in 0..9 {
        let id = i + 300 + k * 31;
        let p = at.translation + at.rotation * (w.half * Vec2::from_angle(i as f32 * 2.4) * (0.35 + 0.5 * dice(id))).extend(0.0).xzy() + Vec3::Y * 0.02;
        let r = 0.22 + 0.2 * dice(id + 1);
        g.tex(Tex::Leaf).lathe(p, &[(r, 0.0), (r * 0.5, 0.012), (0.0, 0.004)], 14, mix(hex(0x3f9a4c), hex(0x7fc257), dice(id + 2)));
        if i % 3 == 0 {
            for j in 0..7 {
                let a = j as f32 / 7.0 * TAU;
                g.tex(Tex::Plain).ellipsoid_res(p + Vec3::new(a.cos() * 0.07, 0.05, a.sin() * 0.07), Vec3::new(0.05, 0.04, 0.05), hex(0xffc7dd), 6, 5);
            }
        }
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---------------------------------------------------------------- Solo en la partida

/// Bolitas de la línea de tiro.
pub const DOTS: usize = 26;

/// Cosas sueltas de la partida, para moverlas.
pub struct Set {
    pub balls: Vec<Entity>,
    /// Marcas de color de las bolas que esperan en el green.
    pub coins: Vec<Entity>,
    pub dots: Vec<Entity>,
    /// Aro donde pararía la bola.
    pub ring: Entity,
    /// Rejilla del green y sus cuentas, que ruedan cuesta abajo.
    pub grid: Vec<Entity>,
    /// Faroles del hoyo, que solo salen de noche.
    pub lamps: Vec<Entity>,
    /// Luz que acompaña de noche a lo que se mira.
    pub beam: Entity,
    /// Flecha que señala la bandera desde lejos.
    pub pin: Entity,
}

/// Altura de la bandera con su mástil.
pub const MAST: f32 = 3.4;

/// Farol de pie en `at`, que solo sale y alumbra de noche.
pub fn lantern(kit: &mut Kit, at: Vec3, power: f32) -> Entity {
    let post = kit.cached("farol del campo", || {
        let mut g = Geo::new();
        g.tex(Tex::Wood).cylinder(Vec3::Y * -0.4, 0.075, 4.0, 0.02, hex(0x7a5236));
        g.tex(Tex::Plain).cylinder(Vec3::Y * 3.6, 0.17, 0.07, 0.02, hex(0x3d5a66));
        g.cylinder(Vec3::Y * 4.12, 0.21, 0.09, 0.03, hex(0x3d5a66));
        g
    });
    let (toy, ball) = (kit.mats.toy.clone(), kit.ball());
    let warm = kit.material("luz de farol", hex(0xffe3ae), |c| StandardMaterial { base_color: c, unlit: true, ..default() });
    let bulb = kit.commands.spawn((Mesh3d(ball), MeshMaterial3d(warm), Transform::from_xyz(0.0, 3.9, 0.0).with_scale(Vec3::splat(0.25)), NotShadowCaster)).id();
    let light = crate::play::fx::lamp(kit, Vec3::Y * 3.9, hex(0xffe2b4), power, 24.0);
    kit.commands.spawn((Mesh3d(post), MeshMaterial3d(toy), Transform::from_translation(at), Visibility::default(), island::Shown(island::When::Night))).add_children(&[bulb, light]).id()
}

/// Dónde va esa luz: entre la cámara y lo que mira, y por encima.
pub fn follow(rig: &CameraRig) -> Transform {
    Transform::from_translation(rig.eye + (rig.look - rig.eye).clamp_length_max(4.5) * 0.9 + Vec3::Y * 3.2)
}

/// La luz que acompaña a quien juega de noche.
pub fn beam(kit: &mut Kit) -> Entity {
    let e = crate::play::fx::lamp(kit, Vec3::Y * 6.0, hex(0xfff0d6), 1_500_000.0, 22.0);
    kit.commands.entity(e).insert(island::Shown(island::When::Night));
    e
}

/// Dos gradas pequeñas tras el green, con su gente.
pub fn stands(kit: &mut Kit, h: &Hole, f: &Frame) -> Vec<Entity> {
    let (c, r) = h.green;
    let ahead = (c - h.fairway.at(h.fairway.length() - 12.0).pos).with_y(0.0).normalize_or(Vec3::NEG_Z);
    [-0.85f32, 0.85]
        .into_iter()
        .map(|a| {
            let d = Quat::from_rotation_y(a) * ahead;
            let p = c + d * (r + 5.4);
            // En el punto más alto de su suelo, para que no se entierre.
            let side = Vec3::new(-d.z, 0.0, d.x) * 2.4;
            let y = [p, p + side, p - side, p + d * 1.5].iter().map(|q| ground(*q).y).fold(f32::MIN, f32::max);
            let at = f.place(Transform::from_translation(p.with_y(y)).with_rotation(Quat::from_rotation_y((-d.x).atan2(-d.z))));
            crate::play::crowd::stand(kit, at, 4.8, 2)
        })
        .collect()
}

pub fn hidden() -> Transform {
    Transform::from_xyz(0.0, -900.0, 0.0).with_scale(Vec3::splat(1e-3))
}

pub fn props(kit: &mut Kit, looks: &[Look], piece: Piece) -> Set {
    let balls = looks.iter().map(|l| gear::spawn(kit, piece, *l, hidden())).collect();
    let disc = kit.cached("moneda de golf", || {
        let mut g = Geo::new();
        g.tex(Tex::Plain).lathe(Vec3::ZERO, &[(0.13, 0.0), (0.125, 0.022), (0.0, 0.026)], 24, Color::WHITE);
        g
    });
    let coins = looks.iter().map(|l| { let m = kit.paint(l.color, false); kit.commands.spawn((Mesh3d(disc.clone()), MeshMaterial3d(m), hidden())).id() }).collect();
    let (ball, white) = (kit.ball(), kit.paint(hex(0xffffff), true));
    let dots = (0..DOTS).map(|_| kit.commands.spawn((Mesh3d(ball.clone()), MeshMaterial3d(white.clone()), hidden(), NotShadowCaster)).id()).collect();
    let ring = crate::play::fx::target_ring(kit, hex(0xffe04a));
    kit.commands.entity(ring).insert(hidden());
    let beam = beam(kit);
    let arrow = kit.cached("flecha a la bandera", || {
        let mut g = Geo::new();
        g.tex(Tex::Plain).lathe(Vec3::ZERO, &[(0.0, 0.0), (0.62, 1.0), (0.24, 1.0), (0.24, 1.9), (0.0, 1.9)], 28, Color::WHITE);
        g
    });
    let coral = kit.material("coral de la flecha", hex(0xff6a4d), |c| StandardMaterial { base_color: c, unlit: true, fog_enabled: false, ..default() });
    let pin = kit.commands.spawn((Mesh3d(arrow), MeshMaterial3d(coral), hidden(), NotShadowCaster)).id();
    Set { balls, coins, dots, ring, grid: vec![], lamps: vec![], beam, pin }
}

/// Cuenta que rueda por la rejilla: de dónde sale, cuánto se mueve y su compás.
#[derive(Component)]
pub struct Bead {
    at: Vec3,
    flow: Vec3,
    pace: f32,
    phase: f32,
}

/// Se ve la rejilla: con quien patea.
#[derive(Resource, Default)]
pub struct Reading(pub bool);

/// Rejilla sobre el green: líneas a ras de suelo y cuentas que ruedan hacia abajo.
pub fn grid(kit: &mut Kit, field: &Field, f: &Frame) -> Vec<Entity> {
    let (c, r) = field.hole.green;
    let (up, r) = ((c - field.tee).with_y(0.0).normalize_or(Vec3::NEG_Z), r + 1.4);
    let side = Vec3::new(-up.z, 0.0, up.x);
    let at = |a: f32, b: f32| { let p = c + side * a + up * b; field.ground(p) };
    let mut g = Geo::new();
    g.tex(Tex::Plain);
    let n = r.floor() as i32;
    for k in -n..=n {
        let w = k as f32;
        let half = (r * r - w * w).max(0.0).sqrt();
        for turned in [false, true] {
            let p = |t: f32| if turned { at(t, w) } else { at(w, t) };
            let across = if turned { up } else { side } * 0.017;
            let m = (half * 2.0).ceil().max(1.0) as usize;
            for i in 0..m {
                let (a, b) = (p(-half + 2.0 * half * i as f32 / m as f32), p(-half + 2.0 * half * (i + 1) as f32 / m as f32));
                let up = Vec3::Y * 0.022;
                let [a, b, d] = [f.world(a + up), f.world(b + up), f.way(across)];
                let quad = [a - d, a + d, b + d, b - d];
                let order = if (quad[1] - quad[0]).cross(quad[2] - quad[0]).y > 0.0 { [0, 1, 2, 3, 0] } else { [0, 3, 2, 1, 0] };
                g.fan((a + b) / 2.0, &order.map(|k| quad[k]), |_| Vec3::Y, Color::WHITE);
            }
        }
    }
    let line = kit.material("rejilla del green", Color::WHITE, |c| StandardMaterial { base_color: c.with_alpha(0.28), unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
    let e = kit.geo(g, &line, Transform::IDENTITY);
    kit.commands.entity(e).insert((NotShadowCaster, Visibility::Hidden));
    let mut all = vec![e];
    let ball = kit.ball();
    for j in -n..n {
        for i in -n..n {
            let q = Vec2::new(i as f32 + 0.5, j as f32 + 0.5);
            if q.length() > r - 0.4 {
                continue;
            }
            let p = at(q.x, q.y);
            let n = field.normal(p.xz());
            let slope = n.xz().length() / n.y;
            if slope < 0.004 {
                continue;
            }
            let steep = smooth(0.012, 0.055, slope);
            let c = mix(hex(0x9ff6ff), hex(0xff5a3c), steep);
            let m = kit.paint(Color::srgb_from_array(c.to_srgba().to_f32_array_no_alpha().map(|v| (v * 6.0).round() / 6.0)), true);
            let d = n.xz().normalize();
            let to = field.ground(p + Vec3::new(d.x, 0.0, d.y) * 0.5);
            let flow = f.way(to - p);
            let bead = Bead { at: f.world(p) + Vec3::Y * 0.035, flow, pace: 0.35 + 1.5 * steep, phase: dice((i * 31 + j * 17 + 900) as usize) };
            let e = kit.commands.spawn((Mesh3d(ball.clone()), MeshMaterial3d(m), Transform::from_translation(bead.at).with_scale(Vec3::splat(1e-3)), NotShadowCaster, Visibility::Hidden, bead)).id();
            all.push(e);
        }
    }
    all
}

pub fn flow(reading: Option<Res<Reading>>, time: Res<Time>, mut clock: Local<f32>, mut q: Query<(&Bead, &mut Transform)>) {
    if !reading.is_some_and(|r| r.0) {
        return;
    }
    *clock += time.delta_secs();
    for (b, mut t) in &mut q {
        let k = (*clock * b.pace + b.phase).fract();
        t.translation = b.at + b.flow * (k * 2.0 - 1.0);
        t.scale = Vec3::splat(0.045 * (k * std::f32::consts::PI).sin().max(0.05));
    }
}
