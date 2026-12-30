//! Lo que se ve en la carretera: arcos, vallas, público en las cunetas, balas de paja en las curvas
//! y los botellines.

use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::course::Course;
use crate::avatar::Anim;
use crate::booth::View;
use crate::catalog::Sport;
use crate::decor::*;
use crate::gear;
use crate::geo::*;
use crate::island::{Ground, Spot, road};
use crate::kit::Kit;
use crate::play::crowd;
use crate::props;
use crate::textures::Tex;

pub const TEAL: Color = hex(0x18b6b0);
pub const CORAL: Color = hex(0xff7a5c);
pub const GOLD: Color = hex(0xffc93c);
const NAVY: Color = hex(0x1f4e79);

/// El botellín número tal.
#[derive(Component)]
pub struct Bottle(pub usize);

/// Luz que echa en el suelo el faro de uno.
#[derive(Component)]
pub struct Beam(pub usize);

/// Farolas de noche a los dos lados, con el corro de luz pintado en el asfalto.
pub fn lamps(kit: &mut Kit, c: &Course, ground: &Ground, kids: &mut Vec<Entity>) {
    let (toy, glow) = (kit.mats.toy.clone(), light_material(kit));
    let post = kit.cached("farola de etapa", || { let mut g = Geo::new(); g.append(&lamp_post(), Transform::from_scale(Vec3::splat(1.3))); g });
    let pool = kit.cached("corro de farola", || {
        let mut g = Geo::new();
        g.surface(28, 8, true, |u, v| { let a = -u * std::f32::consts::TAU; Vec3::new(a.cos(), 0.0, a.sin()) * 8.0 * (1.0 - v) + Vec3::Y * 0.07 }, |p, _| Color::linear_rgba(1.0, 0.62, 0.28, 0.62 * (1.0 - p.xz().length() / 8.0).max(0.0).powf(1.6)));
        g
    });
    let n = (c.track.length / 27.0) as usize;
    for k in 0..=n {
        let s = c.track.at(k as f32 * 27.0 + 6.0);
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let p = s.beside(side * (s.half + 0.55));
        let turn = along(&s).rotation;
        // El charco se tumba con la cuesta, para no hundirse en ella.
        let slope = Quat::from_rotation_arc(s.dir.with_y(0.0).normalize_or(Vec3::NEG_Z), s.dir);
        let near = VisibilityRange { start_margin: 0.0..0.0, end_margin: 230.0..250.0, use_aabb: false };
        // El puente ya tiene las suyas.
        if !aloft(ground, &s) {
            kids.push(kit.commands.spawn((Mesh3d(post.clone()), MeshMaterial3d(toy.clone()), Transform::from_translation(p).with_rotation(turn), near.clone())).id());
        }
        kids.push(kit.commands.spawn((Mesh3d(pool.clone()), MeshMaterial3d(glow.clone()), Transform::from_translation(s.beside(side * s.half * 0.35)).with_rotation(slope), near, NotShadowCaster)).id());
    }
}

/// Luces de una bici: faro, piloto rojo y la mancha del suelo, que se devuelve suelta. Quien juega
/// lleva además un foco de verdad, que ilumina a los de delante.
pub fn beam(kit: &mut Kit, bike: Entity, i: usize, real: bool) -> Entity {
    let (toy, glow) = (kit.mats.toy.clone(), light_material(kit));
    let bulbs = kit.cached("luces de bici", || {
        let mut g = Geo::new();
        g.tex(Tex::Lamp).ball(Vec3::new(0.0, 0.845, 0.49), 0.055, hex(0xfff6d8));
        g.tex(Tex::Lamp).ball(Vec3::new(0.0, 0.80, -0.44), 0.05, hex(0xff3b30));
        g
    });
    let halo = kit.cached("halo de piloto", || {
        let mut g = Geo::new();
        for (z, r, c) in [(-0.47f32, 0.34f32, (1.0, 0.10, 0.06)), (0.52, 0.42, (1.0, 0.86, 0.55))] {
            let y = if z < 0.0 { 0.80 } else { 0.845 };
            g.surface(18, 4, true, |u, v| { let a = u * std::f32::consts::TAU; Vec3::new(a.cos() * r * (1.0 - v), y + a.sin() * r * (1.0 - v), z) }, move |p, _| Color::linear_rgba(c.0, c.1, c.2, 0.75 * (1.0 - Vec2::new(p.x, p.y - y).length() / r).max(0.0).powi(2)));
        }
        g
    });
    let mut own = vec![
        kit.commands.spawn((Mesh3d(bulbs), MeshMaterial3d(toy), Transform::IDENTITY, NotShadowCaster)).id(),
        kit.commands.spawn((Mesh3d(halo), MeshMaterial3d(glow.clone()), Transform::IDENTITY, NotShadowCaster)).id(),
    ];
    if real {
        let light = SpotLight { color: hex(0xffe9c0), intensity: 900_000.0, range: 34.0, outer_angle: 0.55, inner_angle: 0.25, shadows_enabled: false, ..default() };
        own.push(kit.commands.spawn((light, Transform::from_xyz(0.0, 1.1, 0.45).looking_at(Vec3::new(0.0, 0.3, 9.0), Vec3::Y))).id());
    }
    kit.adopt(bike, &own);
    let cone = kit.cached("luz de faro", || {
        let mut g = Geo::new();
        g.surface(12, 16, false, |u, v| { let z = 0.9 + 8.6 * v; Vec3::new((0.5 - u) * (0.7 + 0.42 * z), 0.075, z) }, |p, _| {
            let (z, x) = ((p.z - 0.9) / 8.6, p.x / (0.35 + 0.21 * p.z));
            Color::linear_rgba(1.0, 0.86, 0.55, 0.55 * (1.0 - x * x).max(0.0) * (1.0 - z).powf(1.3) * (z * 9.0).min(1.0))
        });
        g
    });
    kit.commands.spawn((Mesh3d(cone), MeshMaterial3d(glow), Transform::IDENTITY, Beam(i), NotShadowCaster)).id()
}

/// Mirando a −Z del sitio, como la carretera.
fn along(s: &Spot) -> Transform {
    let flat = s.dir.with_y(0.0).normalize_or(Vec3::NEG_Z);
    Transform::from_translation(s.pos).with_rotation(Quat::from_rotation_y((-flat.x).atan2(-flat.z)))
}

/// Pórtico de tubo hinchable con su lona a cuadros. Se cruza hacia −Z; `w`, ancho libre.
fn arch(w: f32, c: Color) -> Geo {
    let mut g = Geo::new();
    let (x, h) = (w / 2.0 + 0.55, 5.6);
    for s in [-1.0f32, 1.0] {
        for k in 0..7 {
            let (a, b) = (k as f32 * h / 7.0, (k + 1) as f32 * h / 7.0);
            g.tex(Tex::Cloth).capsule(Vec3::new(s * x, a + 0.2, 0.0), Vec3::new(s * x, b, 0.0), 0.52, 0.52, if k % 2 == 0 { c } else { Color::WHITE });
        }
        g.tex(Tex::Plain).rounded_box(Vec3::new(s * x, 0.12, 0.0), Vec3::new(0.72, 0.18, 1.1), 0.1, NAVY);
        g.tex(Tex::Dusk).ball(Vec3::new(s * (x - 0.3), h - 0.5, 0.72), 0.17, hex(0xffe2a0)).ball(Vec3::new(s * (x - 0.3), h - 0.5, -0.72), 0.17, hex(0xffe2a0));
    }
    let n = 11;
    for k in 0..n {
        let (a, b) = (-x + 2.0 * x * k as f32 / n as f32, -x + 2.0 * x * (k + 1) as f32 / n as f32);
        g.tex(Tex::Cloth).capsule(Vec3::new(a, h, 0.0), Vec3::new(b, h, 0.0), 0.52, 0.52, if k % 2 == 0 { c } else { Color::WHITE });
    }
    // La lona a cuadros, colgada del travesaño por las dos caras.
    let m = (w / 0.42) as i32;
    for i in 0..m {
        for j in 0..2 {
            let c = if (i + j) % 2 == 0 { Color::WHITE } else { COAL };
            g.tex(Tex::Cloth).block(Vec3::new((i as f32 + 0.5 - m as f32 / 2.0) * 0.42, h - 0.72 - j as f32 * 0.42, 0.0), Vec3::new(0.21, 0.21, 0.04), c);
        }
    }
    g
}

/// Raya a cuadros sobre el asfalto, de lado a lado.
fn line(half: f32) -> Geo {
    let mut g = Geo::new();
    checkers(&mut g, Vec3::Y * 0.055, (half * 2.0 / 0.45) as usize, 3, 0.45);
    g
}

/// Botellín de premio: grande, con su tapón y una gota pintada.
fn bottle() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Plain).lathe(Vec3::Y * -0.42, &[(0.0, 0.0), (0.20, 0.0), (0.235, 0.03), (0.235, 0.30), (0.195, 0.36), (0.235, 0.42), (0.235, 0.60), (0.13, 0.70), (0.10, 0.72), (0.10, 0.80), (0.0, 0.82)], 28, hex(0x35c4ee));
    g.tex(Tex::Plain).lathe(Vec3::Y * -0.42, &[(0.115, 0.66), (0.19, 0.665), (0.19, 0.72), (0.09, 0.76), (0.07, 0.86), (0.0, 0.88)], 24, CORAL);
    g.tex(Tex::Lamp).lathe(Vec3::Y * -0.42, &[(0.238, 0.08), (0.243, 0.09), (0.243, 0.25), (0.238, 0.26)], 28, hex(0xfff6d8));
    g
}

/// Vallas de tela a los dos lados entre dos metros de la etapa, en ejes de `base`.
fn fences(c: &Course, ground: &Ground, base: Transform, from: f32, to: f32, side: f32, out: f32) -> Geo {
    let mut g = Geo::new();
    let back = base.compute_affine().inverse();
    let n = ((to - from) / 2.4).round().max(1.0) as usize;
    for k in 0..n {
        let done = from + (k as f32 + 0.5) * (to - from) / n as f32;
        let s = c.track.at(done);
        let p = s.beside(side * (s.half + out));
        let y = ground.height(p.x, p.z).max(s.pos.y - 1.2);
        let p = back.transform_point3(p.with_y(y));
        let q = base.rotation.inverse() * along(&s).rotation;
        let paint = [TEAL, Color::WHITE, CORAL, Color::WHITE][k % 4];
        g.tex(Tex::Cloth).slat_q(p + Vec3::Y * 0.56, q, Vec3::new(0.025, 0.36, 1.16), paint);
        for (y, r) in [(0.98, 0.030), (0.14, 0.026)] {
            g.tex(Tex::Metal).slat_q(p + Vec3::Y * y, q, Vec3::new(r, r, 1.20), hex(0xcfd6dc));
        }
        for z in [-1.17, 1.17] {
            g.slat_q(p + q * Vec3::new(0.0, 0.0, z) + Vec3::Y * 0.48, q, Vec3::new(0.03, 0.52, 0.03), hex(0xcfd6dc));
        }
    }
    g
}

/// ¿Va por el tablero del puente? Ahí no caben ni gradas ni vallas.
fn aloft(ground: &Ground, s: &Spot) -> bool {
    [-1.0, 1.0].iter().any(|k| { let p = s.beside(k * (s.half + 3.0)); ground.height(p.x, p.z) < s.pos.y - 1.6 })
}

/// Una grada pequeña junto a la carretera, si el terreno la aguanta.
fn cheer(kit: &mut Kit, c: &Course, ground: &Ground, done: f32, side: f32, w: f32, rows: usize, kids: &mut Vec<Entity>) -> bool {
    let s = c.track.at(done);
    let at = |x: f32, out: f32| { let p = c.track.at(done + x); p.beside(side * (p.half + out)) };
    let feet: Vec<f32> = [-w / 2.0, 0.0, w / 2.0].iter().flat_map(|x| [2.2, 3.4].map(|o| at(*x, o))).map(|p| ground.height(p.x, p.z)).collect();
    let (lo, hi) = feet.iter().fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(*y), b.max(*y)));
    if hi - lo > 0.9 || (hi - s.pos.y).abs() > 1.2 {
        return false;
    }
    let p = s.beside(side * (s.half + 2.0)).with_y(hi - 0.06);
    let to = (s.pos - p).with_y(0.0);
    kids.push(crowd::stand(kit, Transform::from_translation(p).with_rotation(Quat::from_rotation_y(to.x.atan2(to.z))), w, rows));
    true
}

/// Lo que se queda siempre: el pórtico de la mitad del puente, donde empieza y acaba la vuelta.
pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let half = road().at(0.0).half;
    let mesh = kit.cached("pórtico del puente", || arch(half * 2.0 + 1.4, TEAL));
    let toy = kit.mats.toy.clone();
    kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), Transform::IDENTITY)).id());
    kids.push(kit.toy(line(half), Transform::IDENTITY));
}

/// Todo lo de una etapa.
pub fn build(kit: &mut Kit, c: &Course, ground: &Ground, option: usize) -> Vec<Entity> {
    let toy = kit.mats.toy.clone();
    let mut kids = vec![];
    let long = c.track.length;
    // La vuelta entera sale y llega en el pórtico fijo del puente.
    if option < 2 {
        for (k, done) in [0.0, long].into_iter().enumerate() {
            let s = c.track.at(done);
            let mesh = kit.cached_kind("pórtico de etapa", k, || arch(s.half * 2.0 + 0.7, if k == 0 { TEAL } else { CORAL }));
            kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), along(&s))).id());
            kids.push(kit.toy(line(s.half), along(&s)));
        }
    }
    // Vallas y gente en la salida y en la meta.
    for (from, to) in [(-16.0, 26.0), (long - 76.0, long - 6.0), (long + 4.0, long + 34.0)] {
        let mid = c.track.at((from + to) / 2.0);
        if !aloft(ground, &mid) {
            for side in [-1.0, 1.0] {
                kids.push(kit.toy(fences(c, ground, along(&mid), from, to, side, 0.75), along(&mid)));
            }
        }
    }
    for (done, side) in [(8.0, 1.0), (8.0, -1.0), (long - 14.0, 1.0), (long - 14.0, -1.0), (long - 34.0, 1.0), (long + 12.0, -1.0)] {
        cheer(kit, c, ground, done, side, 8.0, 3, &mut kids);
    }
    // Por el camino, corrillos donde quepan, y paja en las curvas que se cierran.
    let (mut next, mut side) = (150.0, 1.0);
    while next < long - 160.0 {
        if cheer(kit, c, ground, next, side, 5.0, 2, &mut kids) {
            side = -side;
            next += 230.0;
        } else {
            next += 14.0;
        }
    }
    let mut last = -99.0;
    for k in 0..(long / 6.0) as usize {
        let done = k as f32 * 6.0;
        let (bend, _) = c.shape(done);
        let s = c.track.at(done);
        if bend.abs() < 0.0058 || done - last < 5.0 || aloft(ground, &s) {
            continue;
        }
        last = done;
        // Por fuera de la curva.
        let p = s.beside(-bend.signum() * (s.half + 0.75));
        let mesh = kit.cached("bala de paja", hay);
        let turn = along(&s).rotation * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 + 0.16 * (dice(k) - 0.5));
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_translation(p.with_y(ground.height(p.x, p.z).max(s.pos.y - 0.5))).with_rotation(turn))).id());
    }
    // Banderines de lado a lado, a trechos.
    for k in 1..6 {
        let s = c.track.at(long * (k as f32 + 0.25) / 6.0);
        if aloft(ground, &s) { continue }
        let mut g = Geo::new();
        let x = s.half + 1.0;
        for i in [-1.0f32, 1.0] {
            g.tex(Tex::Wood).capsule(Vec3::new(i * x, -1.0, 0.0), Vec3::new(i * x, 5.5, 0.0), 0.07, 0.055, CREAM);
            g.tex(Tex::Plain).ball(Vec3::new(i * x, 5.58, 0.0), 0.12, CORAL);
        }
        bunting(&mut g, Vec3::new(-x, 5.4, 0.0), Vec3::new(x, 5.4, 0.0), 0.55);
        kids.push(kit.toy(g, along(&s)));
    }
    let glow = light_material(kit);
    for (k, b) in c.bottles.iter().enumerate() {
        let (p, _) = c.spot(b.done, b.side);
        let e = kit.root(Transform::from_translation(p));
        let mesh = kit.cached("botellín de premio", bottle);
        let ring = kit.cached("cerco de botellín", || { let mut g = Geo::new(); g.tex(Tex::Plain).torus(Vec3::ZERO, 0.62, 0.035, hex(0x3aa6c8)).torus(Vec3::ZERO, 0.42, 0.02, hex(0x2a7f9c)); g });
        let own = [
            kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_xyz(0.0, 1.0, 0.0), Bottle(k))).id(),
            kit.commands.spawn((Mesh3d(ring), MeshMaterial3d(glow.clone()), Transform::from_xyz(0.0, 0.09, 0.0), NotShadowCaster)).id(),
        ];
        kit.adopt(e, &own);
        kids.push(e);
    }
    kids
}

pub fn poster(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    let mut g = Geo::new();
    // La carretera de la costa en curva, con el mar al fondo.
    let bend = |z: f32| -0.030 * (z - 3.0) * (z - 3.0) * 0.35;
    let strip = |g: &mut Geo, t: Tex, a: f32, b: f32, y: f32, c: Color| {
        g.tex(t).surface(48, 2, false, |u, v| { let z = 9.0 - 46.0 * u; Vec3::new(bend(z) + b + (a - b) * v, y, z) }, |_, _| c);
    };
    strip(&mut g, Tex::Asphalt, -2.6, 2.6, 0.0, hex(0xf2efe9));
    strip(&mut g, Tex::Plain, -2.42, -2.28, 0.006, Color::WHITE);
    strip(&mut g, Tex::Plain, 2.28, 2.42, 0.006, Color::WHITE);
    strip(&mut g, Tex::Grass, 2.6, 26.0, -0.03, hex(0x86c96a));
    strip(&mut g, Tex::Grass, -4.6, -2.6, -0.03, hex(0x86c96a));
    for k in 0..16 {
        let z = 6.0 - k as f32 * 2.4;
        g.tex(Tex::Concrete).rounded_box(Vec3::new(bend(z) - 3.4, 0.28, z), Vec3::new(0.16, 0.34, 0.34), 0.05, if k % 2 == 0 { Color::WHITE } else { CORAL });
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
    kids.push(water(kit, -1.6, Vec2::new(150.0, 120.0), 0.9));
    for (k, (x, z, color, up)) in [(0.35f32, 1.2f32, CORAL, true), (-0.95, -1.5, TEAL, false), (0.75, -3.6, GOLD, false)].into_iter().enumerate() {
        let look = gear::Look::plain(color);
        let at = Transform::from_xyz(bend(z) + x, 0.0, z).with_rotation(Quat::from_rotation_y(0.10) * Quat::from_rotation_z(-0.17));
        let bike = gear::spawn(kit, gear::Piece::Bike, look, at);
        let e = kit.avatar_playing(&crate::booth::cast(k * 3 + 1), Transform::IDENTITY, if up { Anim::BikeStand } else { Anim::Bike }, 0.3 + k as f32 * 0.21);
        gear::suit_up(kit, e, Sport::Cycling, look);
        gear::fit_bike(kit, bike, e);
        kit.adopt(bike, &[e]);
        kids.push(bike);
    }
    let mut far = Geo::new();
    hills(&mut far, Tex::Grass, -2.0, -58.0, hex(0x6fbf73));
    kids.push(kit.toy(far, Transform::IDENTITY));
    for (k, (x, y)) in [(-15.0f32, 10.5f32), (2.0, 13.5), (17.0, 9.5)].into_iter().enumerate() {
        kids.push(kit.toy(props::cloud(k), put(x, y, -46.0, 0.0, 2.2)));
    }
    (Vec3::new(-1.7, 0.95, 5.2), Vec3::new(0.05, 1.05, 0.0), 0.72, hex(0x86d6f2))
}
