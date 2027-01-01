//! Lo que se ve en la bahía: boyas con su cuerda de farolillos, rampas, olas, burbujas, el arco de
//! salida y las plataformas del público.

use std::f32::consts::PI;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::course::{Buoy, Course, STANDS};
use super::physics::*;
use crate::booth::View;
use crate::decor::*;
use crate::gear;
use crate::geo::*;
use crate::island::Ground;
use crate::kit::Kit;
use crate::play::crowd;
use crate::play::views::Only;
use crate::props;
use crate::state::PLAYER_COLORS;
use crate::textures::Tex;

pub const RED: Color = hex(0xf0453f);
pub const YELLOW: Color = hex(0xffc61a);
const TEAL: Color = hex(0x16a7a5);
const CORAL: Color = hex(0xff7a5c);
const NAVY: Color = hex(0x1f4e79);

/// Flota: sube, baja y se inclina con las olas. `at` es donde está con el agua en calma.
#[derive(Component)]
pub struct Buoyed {
    pub at: Transform,
    /// Cuánto se inclina: lo grande, poco.
    pub tip: f32,
}

/// Una ola viajera, por su número.
#[derive(Component)]
pub struct Crest(pub usize);

/// Una burbuja de turbo, por su número.
#[derive(Component)]
pub struct Bubble(pub usize);

/// La boya número tal: se encoge y salta cuando la pasan.
#[derive(Component, Default)]
pub struct Bob {
    pub k: usize,
    pub kick: f32,
}

/// Flecha que señala por dónde pasa la próxima boya de una persona, y su lugar en la pila.
#[derive(Component)]
pub struct Guide(pub usize, pub usize);

pub fn sway(time: Res<Time>, ground: Res<Ground>, mut q: Query<(&Buoyed, &mut Transform)>) {
    let t = time.elapsed_secs_wrapped();
    for (b, mut at) in &mut q {
        let p = b.at.translation;
        let h = |x: f32, z: f32| ground.swell(p.x + x, p.z + z, t);
        let (sx, sz) = ((h(1.2, 0.0) - h(-1.2, 0.0)) / 2.4, (h(0.0, 1.2) - h(0.0, -1.2)) / 2.4);
        let rock = 0.05 * (t * 1.3 + p.x).sin();
        at.translation = p + Vec3::Y * h(0.0, 0.0);
        at.rotation = Quat::from_rotation_z((sx + rock) * b.tip) * Quat::from_rotation_x((-sz + rock * 0.6) * b.tip) * b.at.rotation;
    }
}

/// Boya hinchable con su faro, y la cuerda de bolas hacia el lado bueno (+X).
fn buoy(red: bool) -> Geo {
    let c = if red { RED } else { YELLOW };
    let mut g = Geo::new();
    g.tex(Tex::Plain).lathe(Vec3::Y * -0.35, &[(0.0, 0.0), (0.72, 0.02), (0.92, 0.28), (0.88, 0.58), (0.62, 0.86), (0.44, 1.7), (0.30, 2.35), (0.0, 2.45)], 28, c);
    g.crisp(move |p| if (0.75..1.20).contains(&p.y) || p.y < 0.16 { Color::WHITE } else { c });
    g.tex(Tex::Plain).torus(Vec3::Y * 0.02, 0.92, 0.13, darken(c, 0.12));
    g.tex(Tex::Lamp).ball(Vec3::Y * 2.28, 0.24, lighten(c, 0.25));
    // El lado por el que se pasa: bolas cada vez más separadas y un cono al final.
    for k in 0..6 {
        let x = 1.5 + k as f32 * 1.05;
        g.tex(if k % 2 == 0 { Tex::Lamp } else { Tex::Plain }).ball(Vec3::new(x, 0.05, 0.0), 0.17, if k % 2 == 0 { lighten(c, 0.15) } else { Color::WHITE });
    }
    g
}

/// Rampa de tablas sobre flotadores, con flechas pintadas. Sube hacia +Z y su base está centrada.
fn ramp() -> Geo {
    let mut g = Geo::new();
    let (w, l) = (RAMP.x / 2.0, RAMP.z / 2.0);
    let y = |z: f32| ramp_curve(((z + l) / RAMP.z).clamp(0.0, 1.0)) - 0.03;
    const N: usize = 14;
    for k in 0..N {
        let (a, b) = (-l + k as f32 * RAMP.z / N as f32, -l + (k + 1) as f32 * RAMP.z / N as f32);
        let (p, q) = (Vec3::new(0.0, y(a), a), Vec3::new(0.0, y(b), b));
        let tilt = Quat::from_rotation_x(-(q.y - p.y).atan2(q.z - p.z));
        let c = if k % 4 < 2 { hex(0xf7f3ea) } else { TEAL };
        g.tex(Tex::Wood).block_q((p + q) / 2.0 - Vec3::Y * 0.06, tilt, Vec3::new(w, 0.06, p.distance(q) / 2.0 - 0.012), c);
        for s in [-1.0, 1.0] {
            let low = (y(a) + y(b)) / 2.0;
            if low > 0.1 {
                g.tex(Tex::Cloth).block(Vec3::new(s * (w - 0.05), low / 2.0 - 0.2, (a + b) / 2.0), Vec3::new(0.05, low / 2.0 + 0.10, (b - a) / 2.0 + 0.01), CORAL);
            }
        }
    }
    // Labio encendido, para verla de noche, y trasera cerrada.
    g.tex(Tex::Lamp).block(Vec3::new(0.0, y(l) - 0.02, l), Vec3::new(w, 0.07, 0.07), hex(0xffe08a));
    g.tex(Tex::Cloth).block(Vec3::new(0.0, RAMP.y / 2.0 - 0.2, l - 0.05), Vec3::new(w, RAMP.y / 2.0 + 0.1, 0.05), darken(CORAL, 0.1));
    for s in [-1.0, 1.0] {
        g.tex(Tex::Plain).capsule(Vec3::new(s * (w + 0.12), 0.02, -l + 0.6), Vec3::new(s * (w + 0.12), 0.02, l), 0.30, 0.30, hex(0xfff6e4));
        g.tex(Tex::Metal).capsule(Vec3::new(s * (w + 0.12), 0.0, l), Vec3::new(s * (w + 0.12), RAMP.y + 1.5, l), 0.045, 0.035, CREAM);
        g.tex(Tex::Cloth).prism(&[Vec2::new(0.0, 0.0), Vec2::new(0.0, -0.55), Vec2::new(0.85, -0.27)], 0.03, Transform::from_xyz(s * (w + 0.12), RAMP.y + 1.45, l), if s > 0.0 { CORAL } else { TEAL });
    }
    g
}

/// Ola de la altura y el grosor de la física: turquesa por abajo, espuma en la cresta. Va hacia +Z.
fn crest() -> Geo {
    let mut g = Geo::new();
    let at = |u: f32, v: f32| {
        let (x, z) = ((u * 2.0 - 1.0) * WAVE_HALF, (v * 2.0 - 1.0) * WAVE_THICK * 1.9);
        let k = (-(z / WAVE_THICK).powi(2)).exp() * (1.0 - (x / WAVE_HALF).powi(4));
        Vec3::new(x, WAVE_TALL * k - 0.10 + 0.04 * (x * 1.7).sin() * k, z)
    };
    g.tex(Tex::Plain).surface(110, 44, false, |u, v| at(u, 1.0 - v), |p, _| {
        let k = ((p.y + 0.05) / WAVE_TALL).clamp(0.0, 1.0);
        // La espuma corona la cresta y chorrea a jirones por la espalda.
        let ragged = 0.10 * (p.x * 2.3).sin() + 0.07 * (p.x * 5.1 + 1.0 + p.z).sin() + 0.05 * (p.x * 9.7 - p.z * 2.0).sin();
        let drip = if p.z < 0.0 { 0.16 * (p.x * 3.7).sin().max(0.0) } else { 0.0 };
        let foam = ((k + ragged + drip - 0.84) / 0.10).clamp(0.0, 1.0);
        mix(mix(hex(0x33699c), hex(0x48b2c6), k), hex(0xf4fdff), foam)
    });
    g
}

/// Flecha gorda que apunta hacia abajo, con la punta en el origen.
fn pointer(c: Color) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Lamp).prism(&[Vec2::new(0.0, 0.0), Vec2::new(0.95, 0.95), Vec2::new(0.42, 0.95), Vec2::new(0.42, 1.9), Vec2::new(-0.42, 1.9), Vec2::new(-0.42, 0.95), Vec2::new(-0.95, 0.95)], 0.34, Transform::from_xyz(0.0, 0.0, -0.17), lighten(c, 0.12));
    g
}

/// Arco hinchable de la salida, con su lona a cuadros. Se cruza por debajo, hacia −Z.
const ARCH: f32 = 13.0;

fn arch() -> Geo {
    let mut g = Geo::new();
    const N: usize = 40;
    let p = |k: usize| {
        let a = k as f32 / N as f32 * PI;
        // Arco de punto redondo: casi recto a los lados.
        Vec3::new(a.cos().signum() * a.cos().abs().powf(0.6) * ARCH, a.sin().max(0.0).powf(0.6) * 8.4 - 0.2, 0.0)
    };
    for k in 0..N {
        let c = [CORAL, Color::WHITE, TEAL, Color::WHITE][k / 2 % 4];
        g.tex(Tex::Plain).capsule(p(k), p(k + 1), 0.82, 0.82, c);
    }
    // Lona a cuadros colgada, por las dos caras.
    for i in 0..18 {
        for j in 0..3 {
            let c = if (i + j) % 2 == 0 { Color::WHITE } else { hex(0x26303c) };
            g.tex(Tex::Cloth).block(Vec3::new((i as f32 - 8.5) * 0.86, 7.0 - j as f32 * 0.6, 0.0), Vec3::new(0.43, 0.30, 0.05), c);
        }
    }
    for s in [-1.0, 1.0] {
        g.tex(Tex::Plain).rounded_box(Vec3::new(s * ARCH, 0.05, 0.0), Vec3::new(2.0, 0.42, 1.9), 0.3, NAVY);
        g.tex(Tex::Dusk).ball(Vec3::new(s * ARCH, 0.95, 1.3), 0.34, hex(0xffd98a));
        g.tex(Tex::Dusk).ball(Vec3::new(s * ARCH, 0.95, -1.3), 0.34, hex(0xffd98a));
    }
    g
}

/// Plataforma flotante con grada, toldo y banderines.
fn deck() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::WetWood);
    for k in 0..12 {
        g.slat(Vec3::new((k as f32 - 5.5) * 1.1, 0.42, -0.6), Vec3::new(0.52, 0.07, 3.4), if k % 2 == 0 { hex(0xc79a6a) } else { hex(0xb98a5a) });
    }
    for x in [-5.4, 0.0, 5.4] {
        g.tex(Tex::Plain).capsule(Vec3::new(x, 0.02, -3.6), Vec3::new(x, 0.02, 2.4), 0.36, 0.36, hex(0xf6efe2));
    }
    for s in [-1.0f32, 1.0] {
        g.tex(Tex::Metal).capsule(Vec3::new(s * 6.2, 0.4, 2.4), Vec3::new(s * 6.2, 3.9, 2.4), 0.06, 0.05, CREAM);
        g.capsule(Vec3::new(s * 6.2, 0.4, -3.6), Vec3::new(s * 6.2, 4.7, -3.6), 0.06, 0.05, CREAM);
        g.tex(Tex::Dusk).ball(Vec3::new(s * 6.2, 4.05, 2.4), 0.16, hex(0xffd98a));
    }
    g.tex(Tex::Stripes).surface(24, 6, false, |u, v| Vec3::new((u - 0.5) * 12.6, 4.75 - 0.95 * v - 0.25 * (v * PI).sin(), -3.7 + v * 6.2), |_, _| Color::WHITE);
    g.surface(24, 6, false, |u, v| Vec3::new((0.5 - u) * 12.6, 4.71 - 0.95 * v - 0.25 * (v * PI).sin(), -3.7 + v * 6.2), |_, _| hex(0xd8d2c8));
    bunting(&mut g, Vec3::new(-6.2, 3.8, 2.45), Vec3::new(6.2, 3.8, 2.45), 0.5);
    g
}

/// Lo que se queda en la bahía: el arco y las gradas flotantes.
pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    for (x, z) in STANDS {
        let look = Vec3::new(0.0, 0.0, -26.0) - Vec3::new(x, 0.0, z);
        let at = Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(look.x.atan2(look.z)));
        kids.push(kit.toy(deck(), at));
        kids.push(crowd::stand(kit, at * Transform::from_xyz(0.0, 0.5, 0.9), 10.5, 3));
    }
}

/// Todo lo de un recorrido. Las boyas, olas y burbujas las mueve `stage`.
pub fn build(kit: &mut Kit, c: &Course, people: &[usize]) -> Vec<Entity> {
    let toy = kit.mats.toy.clone();
    let mut kids = vec![];
    let flip = |d: Vec3| Quat::from_rotation_y(d.x.atan2(d.z));
    let mesh = kit.cached("arco de las motos", arch);
    let start = c.track.at(0.0);
    kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Buoyed { at: Transform::from_translation(start.pos).with_rotation(flip(start.dir)), tip: 0.12 }, Transform::default())).id());
    for (k, b) in c.buoys.iter().enumerate() {
        let mesh = kit.cached_kind("boya de eslalon", b.red as usize, || buoy(b.red));
        let door = c.door(b);
        // El +X de la boya mira al lado bueno.
        let turn = Quat::from_rotation_y((-door.z).atan2(door.x));
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Buoyed { at: Transform::from_translation(b.at.with_y(0.0)).with_rotation(turn), tip: 1.2 }, Bob { k, kick: 0.0 }, Transform::default())).id());
    }
    for r in &c.ramps {
        let mesh = kit.cached("rampa flotante", ramp);
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_translation(r.at).with_rotation(flip(r.dir)))).id());
    }
    for k in 0..c.rollers.len() {
        let mesh = kit.cached("ola viajera", crest);
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Crest(k), Transform::from_scale(Vec3::splat(1e-3)), NotShadowCaster)).id());
    }
    let skin = kit.material("burbuja de turbo", Color::srgba(0.55, 0.97, 1.0, 0.34), |c| StandardMaterial { base_color: c, alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.1, reflectance: 0.9, ..default() });
    for (k, at) in c.bubbles.iter().enumerate() {
        let heart = kit.cached("rayo de turbo", || {
            let mut g = Geo::new();
            // Un rayo gordo: turbo.
            g.tex(Tex::Lamp).prism(&[Vec2::new(0.10, 0.52), Vec2::new(-0.30, -0.06), Vec2::new(-0.04, -0.06), Vec2::new(-0.12, -0.52), Vec2::new(0.30, 0.10), Vec2::new(0.04, 0.10)], 0.16, Transform::from_xyz(0.0, 0.0, -0.08), hex(0xffd23f));
            g
        });
        let ball = kit.cached("pompa", || { let mut g = Geo::new(); g.ellipsoid_res(Vec3::ZERO, Vec3::splat(0.82), Color::WHITE, 28, 18); g });
        let e = kit.root(Transform::from_translation(*at));
        kit.commands.entity(e).insert(Bubble(k));
        let own = [
            kit.commands.spawn((Mesh3d(heart), MeshMaterial3d(toy.clone()), Transform::default())).id(),
            kit.commands.spawn((Mesh3d(ball), MeshMaterial3d(skin.clone()), Transform::default(), NotShadowCaster)).id(),
        ];
        kit.adopt(e, &own);
        kids.push(e);
    }
    for i in people {
        // Apiladas, se ven todas; con más de cuatro no cabrían, y cada quien ve solo la suya.
        let alone = people.len() > 4;
        let mesh = kit.cached_kind("flecha de boya", *i, || pointer(PLAYER_COLORS[*i]));
        let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_scale(Vec3::splat(1e-3)), Guide(*i, if alone { 0 } else { *i }), NotShadowCaster)).id();
        if alone { kit.commands.entity(e).insert(Only(*i)); }
        kids.push(e);
    }
    kids
}

/// Dónde va la flecha de una boya: sobre el paso bueno.
pub fn over(c: &Course, b: &Buoy) -> Vec3 {
    b.at.with_y(0.0) + c.door(b) * 3.2
}

pub fn poster(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    kids.push(water(kit, 0.0, Vec2::new(60.0, 60.0), 0.8));
    // Una moto que sale volando de una ola, con la bahía detrás.
    let lift = Transform::from_xyz(0.25, 0.98, 0.0).with_rotation(Quat::from_rotation_y(0.80) * Quat::from_rotation_x(-0.20) * Quat::from_rotation_z(0.14));
    let look = gear::Look::plain(CORAL);
    let ski = gear::spawn(kit, gear::Piece::Scooter, look, lift);
    let e = kit.avatar_playing(&crate::booth::cast(2), Transform::IDENTITY, crate::avatar::Anim::WaterScooter, 0.4);
    gear::suit_up(kit, e, crate::catalog::Sport::WaterScooter, look);
    kit.adopt(ski, &[e]);
    kids.push(ski);
    kids.push(kit.toy(crest(), Transform::from_xyz(-0.9, 0.0, -1.2).with_rotation(Quat::from_rotation_y(0.62)).with_scale(Vec3::new(0.7, 1.0, 0.8))));
    kids.push(kit.toy(buoy(true), put(-3.1, 0.0, -2.6, 0.5, 1.0)));
    kids.push(kit.toy(buoy(false), put(4.6, 0.0, -7.5, 2.6, 1.0)));
    let mut g = Geo::new();
    // Agua levantada detrás de la moto.
    let mut spray = vec![];
    for k in 0..320 {
        let t = dice(k);
        // Un abanico a cada lado de la popa y la cola que va dejando.
        let way = [Vec3::new(-1.0, 1.05, -0.3), Vec3::new(0.9, 0.75, -0.5), Vec3::new(-0.4, 0.5, -1.2)][k % 3];
        let from = lift * Vec3::new([-0.4, 0.4, 0.0][k % 3], -0.1, -1.0);
        let p = from + way * t * 2.1 - Vec3::Y * 1.3 * t * t + (Vec3::new(dice(k + 291), dice(k + 582), dice(k + 873)) - 0.5) * 1.3 * t;
        if p.y > 0.05 {
            spray.push((p, 0.012 + 0.045 * dice(k + 364).powi(2) * (1.0 - 0.6 * t)));
        }
    }
    kids.push(crate::play::wake::still(kit, &spray));
    hills(&mut g, Tex::Grass, -0.4, -44.0, hex(0x6fbf73));
    kids.push(kit.toy(g, Transform::IDENTITY));
    for (k, (x, y)) in [(-11.0f32, 8.4f32), (3.0, 10.2), (14.0, 7.6)].into_iter().enumerate() {
        kids.push(kit.toy(props::cloud(k), put(x, y, -36.0, 0.0, 1.9)));
    }
    (Vec3::new(1.5, 1.35, 5.7), Vec3::new(0.05, 1.55, 0.0), 0.66, hex(0x86d6f2))
}
