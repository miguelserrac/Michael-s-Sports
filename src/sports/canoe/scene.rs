//! Lo que hay en el río: puertas, rocas, patos, pancartas de salida y meta, gente en las orillas y
//! la foto de la tarjeta.


use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::course::{Course, GATE, course};
use crate::avatar::{Action, Anim, AvatarAnim};
use crate::booth::View;
use crate::catalog::Sport;
use crate::decor::*;
use crate::gear;
use crate::geo::*;
use crate::island::{Ground, Spot};
use crate::kit::Kit;
use crate::motion::Side;
use crate::play::views::Only;
use crate::play::{crowd, wake};
use crate::props;
use crate::state::PLAYER_COLORS;
use crate::textures::Tex;

pub const BLUE: Color = hex(0x1e9bd8);
const CORAL: Color = hex(0xff7a5c);
const LEMON: Color = hex(0xffd23f);

/// La puerta número tal: sus palos se balancean al pasar.
#[derive(Component)]
pub struct Poles {
    pub k: usize,
    pub kick: f32,
    /// Colocación en reposo.
    pub rest: Transform,
}

/// Pato `n` (0, la madre) de la familia `k`.
#[derive(Component)]
pub struct Duck {
    pub k: usize,
    pub n: usize,
    /// Segundos volando desde el susto.
    pub fly: f32,
}

/// Flecha que señala la próxima puerta de una persona, y su lugar en la pila.
#[derive(Component)]
pub struct Guide(pub usize, pub usize);

/// Con el +Z hacia `dir`.
pub fn facing(dir: Vec3) -> Quat {
    Quat::from_rotation_y(dir.x.atan2(dir.z))
}

/// Dos palos a rayas sobre flotadores, con un travesaño de banderines. Se cruza por +Z.
fn gate(k: usize) -> Geo {
    let mut g = Geo::new();
    let c = [CORAL, BLUE][k % 2];
    for s in [-1.0f32, 1.0] {
        let x = s * (GATE + 0.10);
        g.tex(Tex::Plain).torus(Vec3::new(x, 0.05, 0.0), 0.30, 0.13, Color::WHITE);
        g.torus(Vec3::new(x, 0.13, 0.0), 0.24, 0.10, c);
        for j in 0..7 {
            let y = 0.05 + j as f32 * 0.38;
            g.cylinder(Vec3::new(x, y, 0.0), 0.075, 0.38, 0.01, if j % 2 == 0 { Color::WHITE } else { c });
        }
        g.tex(Tex::Lamp).ball(Vec3::new(x, 2.80, 0.0), 0.13, LEMON);
    }
    g.tex(Tex::Plain).capsule(Vec3::new(-GATE - 0.1, 2.62, 0.0), Vec3::new(GATE + 0.1, 2.62, 0.0), 0.035, 0.035, Color::WHITE);
    bunting(&mut g, Vec3::new(-GATE, 2.60, 0.0), Vec3::new(GATE, 2.60, 0.0), 0.16);
    g
}

/// Roca de río, mojada por abajo y con algo de musgo. La espuma de alrededor va aparte: `collar`.
fn rock(k: usize) -> Geo {
    let mut g = Geo::new();
    let lump = |p: Vec3| 1.0 + 0.16 * (p.x * 3.1 + k as f32).sin() * (p.z * 2.7).cos() + 0.10 * (p.y * 5.0 + p.x * 4.0 + 2.0 * k as f32).sin();
    g.tex(Tex::Rock).surface(28, 18, true, |u, v| {
        let d = sphere_dir(u, v);
        d * lump(d) * Vec3::new(1.0, 0.82, 1.08)
    }, |p, n| {
        let wet = ((0.22 - p.y) / 0.16).clamp(0.0, 1.0);
        let moss = ((n.y - 0.72) / 0.2).clamp(0.0, 1.0) * ((p.y - 0.45) / 0.2).clamp(0.0, 1.0);
        mix(mix(hex(0xa39a90), hex(0x7fae5a), moss * 0.8), hex(0x5c5a5c), wet * 0.8)
    });
    g
}

/// Encaje de espuma alrededor de una roca de radio 1: ancho por donde le da la corriente (−Z) y en cola río abajo.
fn collar(kit: &mut Kit, k: usize) -> Handle<Mesh> {
    wake::collar(kit, 0.86, move |a| {
        let z = a.cos();
        let ragged = 0.10 * (a * 5.0 + k as f32).sin() + 0.07 * (a * 11.0 + 2.0 * k as f32).sin();
        0.52 + ragged + 0.25 * (0.5 - 0.5 * z).powi(2) + 1.5 * z.max(0.0).powi(8)
    })
}

/// Pato, mirando a +Z y flotando en y = 0.
fn duck(mother: bool) -> Geo {
    let mut g = Geo::new();
    let (s, c) = if mother { (0.42, hex(0xfaf6ee)) } else { (0.22, hex(0xffd447)) };
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z) * s;
    g.tex(Tex::Plain).ellipsoid(v(0.0, 0.34, 0.0), v(0.62, 0.50, 0.90), c);
    g.ellipsoid_res(v(0.0, 0.66, -0.80), v(0.24, 0.20, 0.32), c, 18, 12);
    g.capsule(v(0.0, 0.6, 0.45), v(0.0, 1.05, 0.52), 0.22 * s, 0.20 * s, c);
    g.ball(v(0.0, 1.22, 0.56), 0.38 * s, c);
    g.ellipsoid(v(0.0, 1.14, 0.98), v(0.20, 0.08, 0.24), hex(0xff9a2e));
    for x in [-1.0, 1.0] {
        g.ellipsoid(v(x * 0.56, 0.46, -0.10), v(0.13, 0.28, 0.52), darken(c, 0.07));
        g.ball(v(x * 0.22, 1.32, 0.84), 0.075 * s, hex(0x24242e));
    }
    g
}

/// Pancarta de orilla a orilla: dos mástiles y una lona a cuadros.
fn banner(half: f32, finish: bool) -> Geo {
    let mut g = Geo::new();
    let w = half + 0.6;
    for s in [-1.0, 1.0] {
        g.tex(Tex::Wood).capsule(Vec3::new(s * w, -1.5, 0.0), Vec3::new(s * w, 5.6, 0.0), 0.16, 0.13, hex(0xb98a5a));
        g.tex(Tex::Dusk).ball(Vec3::new(s * w, 5.8, 0.0), 0.24, hex(0xffd98a));
        g.tex(Tex::Cloth).prism(&[Vec2::ZERO, Vec2::new(0.0, -0.8), Vec2::new(1.2, -0.4)], 0.03, Transform::from_xyz(s * w, 5.5, 0.05), if s > 0.0 { CORAL } else { BLUE });
    }
    let n = (w * 2.0 / 0.62) as usize;
    for i in 0..n {
        for j in 0..if finish { 3 } else { 2 } {
            let x = -w + (i as f32 + 0.5) * w * 2.0 / n as f32;
            // Cuelga un poco en el centro.
            let y = 4.9 - 0.5 * (1.0 - (x / w).powi(2)) - j as f32 * 0.56;
            let c = if (i + j) % 2 == 0 { Color::WHITE } else if finish { hex(0x26303c) } else { BLUE };
            g.tex(Tex::Cloth).block(Vec3::new(x, y, 0.0), Vec3::new(w / n as f32, 0.28, 0.03), c);
        }
    }
    g
}

/// Flecha gorda que apunta hacia abajo, con la punta en el origen.
fn pointer(c: Color) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Lamp).prism(&[Vec2::ZERO, Vec2::new(0.62, 0.62), Vec2::new(0.27, 0.62), Vec2::new(0.27, 1.25), Vec2::new(-0.27, 1.25), Vec2::new(-0.27, 0.62), Vec2::new(-0.62, 0.62)], 0.24, Transform::from_xyz(0.0, 0.0, -0.12), lighten(c, 0.12));
    g
}

/// Gente de pie en las dos orillas de un sitio del río, mirando al agua.
fn fans(kit: &mut Kit, kids: &mut Vec<Entity>, ground: &Ground, s: &Spot, n: usize, seed: usize) {
    for side in [-1.0f32, 1.0] {
        let mut spots = vec![];
        for k in 0..n {
            let out = s.half + 2.6 + 1.5 * (k % 2) as f32 + 0.5 * dice(seed + k);
            let p = s.beside(side * out) + s.dir * ((k as f32 - n as f32 / 2.0) * 1.05);
            let y = ground.height(p.x, p.z);
            // Solo donde hay orilla llana: ni en el agua ni en un cortado.
            if y > s.pos.y + 0.05 && y < s.pos.y + 3.2 && ground.normal(p.x, p.z).y > 0.86 {
                spots.push(Transform::from_xyz(p.x, y, p.z).with_rotation(facing(-s.right() * side)));
            }
        }
        if !spots.is_empty() {
            kids.push(crowd::people(kit, Transform::IDENTITY, &spots));
        }
    }
}

/// Lo que se queda siempre en el río: gente en las salidas y las metas de los dos modos.
pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let ground = Ground { sport: Some(Sport::Canoe), view: None };
    for option in 0..2 {
        let c = course(option);
        for (k, done) in [8.0, c.track.length * 0.5, c.track.length - 6.0].into_iter().enumerate() {
            fans(kit, kids, &ground, &c.track.at(done), 12, option * 40 + k * 13);
        }
    }
}

/// Todo lo de un recorrido. Las puertas, los patos y las flechas los mueve `stage`.
pub fn build(kit: &mut Kit, c: &Course, people: &[usize]) -> Vec<Entity> {
    let toy = kit.mats.toy.clone();
    let mut kids = vec![];
    for (done, finish) in [(1.0, false), (c.track.length, true)] {
        let s = c.track.at(done);
        kids.push(kit.toy(banner(s.half, finish), Transform::from_translation(s.pos).with_rotation(facing(s.dir))));
    }
    for (k, g) in c.gates.iter().enumerate() {
        let mesh = kit.cached_kind("puerta de río", k % 2, || gate(k));
        let rest = Transform::from_translation(g.at).with_rotation(facing(g.dir));
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), rest, Poles { k, kick: 0.0, rest })).id());
    }
    let collars: Vec<_> = (0..4).map(|k| collar(kit, k)).collect();
    for (k, r) in c.rocks.iter().enumerate() {
        let mesh = kit.cached_kind("roca de río", k % 4, || rock(k % 4));
        let dir = c.track.at(r.s).dir;
        let spot = Transform::from_translation(r.at).with_rotation(facing(dir)).with_scale(Vec3::splat(r.r));
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), spot)).id());
        kids.push(kit.commands.spawn((Mesh3d(collars[k % 4].clone()), spot, wake::Lace)).id());
    }
    for k in 0..c.ducks.len() {
        for n in 0..5 {
            let mesh = kit.cached_kind("pato de río", (n == 0) as usize, || duck(n == 0));
            kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::default(), Duck { k, n, fly: 0.0 })).id());
        }
    }
    if !c.gates.is_empty() {
        for i in people {
            // Apiladas, se ven todas; con más de cuatro no cabrían, y cada quien ve solo la suya.
            let alone = people.len() > 4;
            let mesh = kit.cached_kind("flecha de puerta", *i, || pointer(PLAYER_COLORS[*i]));
            let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_scale(Vec3::splat(1e-3)), Guide(*i, if alone { 0 } else { *i }), NotShadowCaster)).id();
            if alone { kit.commands.entity(e).insert(Only(*i)); }
            kids.push(e);
        }
    }
    kids
}

pub fn poster(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    kids.push(water(kit, 0.0, Vec2::new(60.0, 60.0), 0.9));
    let look = gear::Look::plain(BLUE);
    let at = Transform::from_xyz(0.0, 0.10, 0.0).with_rotation(Quat::from_rotation_y(0.55) * Quat::from_rotation_x(-0.10) * Quat::from_rotation_z(-0.07));
    let boat = gear::spawn(kit, gear::Piece::Canoe, look, at);
    let e = kit.avatar_playing(&crate::booth::cast(1), Transform::IDENTITY, Anim::Canoe, 0.4);
    gear::suit_up(kit, e, Sport::Canoe, look);
    gear::hold(kit, e, gear::RIGHT, gear::Piece::Oar, look);
    kit.commands.queue(move |world: &mut World| {
        if let Some(mut a) = world.get_mut::<AvatarAnim>(e) { a.scrub(Action::Paddle(Side::Left), 0.40) }
    });
    kit.adopt(boat, &[e]);
    kids.push(boat);
    kids.push(kit.toy(gate(0), Transform::from_xyz(-1.9, 0.0, -4.4).with_rotation(Quat::from_rotation_y(0.4))));
    for (x, z, r, k) in [(2.9, -2.6, 0.85, 0), (-3.6, -1.2, 0.60, 1), (5.4, -7.0, 1.25, 2)] {
        kids.push(kit.toy(rock(k), put(x, 0.0, z, 0.6, r)));
        let foam = collar(kit, k);
        kids.push(kit.commands.spawn((Mesh3d(foam), put(x, 0.0, z, 0.6, r), wake::Lace)).id());
    }
    for (n, (x, z)) in [(1.55f32, 0.75f32), (2.0, 0.95), (2.3, 0.65), (2.62, 0.90)].into_iter().enumerate() {
        kids.push(kit.toy(duck(n == 0), put(x, 0.0, z, -1.2, 0.62)));
    }
    let mut g = Geo::new();
    let mut spray = vec![];
    for k in 0..300 {
        // Salpicadura de la pala y bigotes de proa.
        let t = dice(k);
        let (o, d) = match k % 4 {
            0 | 1 => (Vec3::new(0.62, 0.0, 0.42), Vec3::new(0.7, 1.0, -0.3)),
            2 => (Vec3::new(0.10, 0.0, 1.5), Vec3::new(1.0, 0.45, -0.2)),
            _ => (Vec3::new(-0.10, 0.0, 1.5), Vec3::new(-1.0, 0.45, -0.2)),
        };
        let p = at * (o + d * t * 0.9) - Vec3::Y * 0.5 * t * t + (Vec3::new(dice(k + 291), dice(k + 582), dice(k + 873)) - 0.5) * 0.55 * t;
        if p.y > 0.02 {
            spray.push((p, 0.008 + 0.028 * dice(k + 324).powi(2) * (1.0 - 0.6 * t)));
        }
    }
    kids.push(wake::still(kit, &spray));
    hills(&mut g, Tex::Grass, -0.3, -24.0, hex(0x63b86a));
    hills(&mut g, Tex::Grass, 1.5, -40.0, hex(0x86c98a));
    kids.push(kit.toy(g, Transform::IDENTITY));
    for (k, (x, y)) in [(-9.0f32, 8.6f32), (4.0, 10.4), (14.0, 8.0)].into_iter().enumerate() {
        kids.push(kit.toy(props::cloud(k), put(x, y, -36.0, 0.0, 1.8)));
    }
    (Vec3::new(0.75, 1.30, 4.1), Vec3::new(0.10, 0.78, 0.0), 0.66, hex(0x86d6f2))
}
