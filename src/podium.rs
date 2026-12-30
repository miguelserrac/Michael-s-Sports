//! Podio 3D y confeti: la entrega de premios con la que acaba cada actividad, en una plataforma
//! de la bahía con el volcán detrás. Quien la monta coloca antes la isla en `island::gala`.

use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::avatar::anim::{joy, woe};
use crate::avatar::{Anim, AvatarAnim};
use crate::geo::*;
use crate::island;
use crate::kit::Kit;
use crate::decor::{balloon, bunting, column, dice, flag, string_lights, trophy, xyz};
use crate::play::{Ttl, crowd, fx};
use crate::progress::skill::PRO;
use crate::state::*;
use crate::textures::Tex;
use crate::ui::scenery::CameraRig;

#[derive(Component)]
pub struct Confetti {
    velocity: Vec3,
    spin: Vec3,
    /// Altura a la que reaparece; `None` = se queda en el suelo.
    respawn: Option<f32>,
    floor: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (fall, alive, party));
}

/// Papel de cada uno en la gala; quien no gana, tras el chasco, aplaude.
#[derive(Component)]
enum Guest {
    Winner(usize),
    Placed(usize),
    Loser(usize),
}

impl Guest {
    /// Lo que hace a los `t` segundos: cambia cada poco, y no todos a la vez.
    fn mood(&self, t: f32) -> Anim {
        let turn = |k: usize, secs: f32| ((t + k as f32 * 0.7) / secs) as usize;
        match *self {
            Guest::Winner(k) => joy(turn(k, 3.4) + k * 2 + 4),
            Guest::Placed(k) => [Anim::Clap, Anim::Wave, Anim::Cheer][(turn(k, 4.1) + k) % 3],
            Guest::Loser(k) => match turn(k, 3.8) % 4 {
                0 => woe(k),
                1 => Anim::Shrug,
                _ => Anim::Clap,
            },
        }
    }
}

/// El hilo de la fiesta: ovaciones, la ola y fuegos artificiales sobre la bahía.
#[derive(Component)]
struct Party {
    t: f32,
    beat: usize,
}

fn party(time: Res<Time>, mut kit: Kit, mut q: Query<&mut Party>, mut guests: Query<(&Guest, &mut AvatarAnim)>, mut mood: ResMut<crowd::Mood>, mut gaze: ResMut<crowd::Gaze>) {
    for mut p in &mut q {
        p.t += time.delta_secs();
        for (g, mut a) in &mut guests {
            a.play(g.mood(p.t));
        }
        if p.t < 1.6 * p.beat as f32 {
            continue;
        }
        p.beat += 1;
        gaze.0 = Some(Vec3::new(0.0, STEPS[0].1 + 1.4, 0.0));
        match p.beat % 6 {
            1 | 2 => mood.cheer(0.9),
            4 => gaze.wave(),
            _ => mood.cheer(0.35),
        }
        let r = rand::random::<f32>;
        // La tabla tapa la derecha: casi todos se abren a la izquierda, a los lados del volcán.
        let x = [-40.0, -8.0, -27.0, 14.0][p.beat % 4];
        let at = Vec3::new(x + 8.0 * r(), 14.0 + 6.0 * r(), -48.0);
        let size = 5.6 + 1.8 * r();
        fx::firework(&mut kit, at, lighten(PLAYER_COLORS[p.beat * 3 % 8], 0.2), size);
        // Y otro dentro, de otro color, que se queda más cerrado.
        fx::firework(&mut kit, at, lighten(PLAYER_COLORS[(p.beat * 3 + 3) % 8], 0.3), size * 0.5);
    }
}

/// Globo que se mece en el aire.
#[derive(Component)]
struct Bob {
    y: f32,
    phase: f32,
}

fn alive(time: Res<Time>, mut q: Query<(&Bob, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (b, mut at) in &mut q {
        at.translation.y = b.y + 0.16 * (t * 1.1 + b.phase).sin();
        at.rotation = Quat::from_rotation_z(0.09 * (t * 0.8 + b.phase).cos());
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
const PEARL: Color = hex(0xfdfaf3);
const SEA: Color = hex(0x1fb5b0);
const REEF: Color = hex(0xff7468);
/// Radio de la cubierta de tablas y su altura: un metro por debajo de la tarima.
const DECK: f32 = 17.0;
const FLOOR: f32 = -1.0;

/// Corona plana entre dos radios.
fn ring(g: &mut Geo, t: Tex, y: f32, inner: f32, outer: f32, c: Color) {
    g.tex(t).lathe(Vec3::Y * y, &[(outer, 0.0), (inner, 0.0)], 64, c);
}

/// La cubierta: tablas, canto blanco y turquesa, pilotes y una barandilla baja por detrás.
fn deck(g: &mut Geo) {
    g.tex(Tex::Wood).cylinder(Vec3::Y * (FLOOR - 0.35), DECK, 0.35, 0.05, hex(0xe3bf92));
    for (y, r, c) in [(FLOOR - 0.36, DECK + 0.12, PEARL), (FLOOR - 0.66, DECK - 0.1, SEA)] {
        g.tex(Tex::Plain).lathe(Vec3::Y * y, &[(r - 0.6, 0.0), (r, 0.0), (r, 0.26), (r - 0.2, 0.32)], 64, c);
    }
    ring(g, Tex::Plain, FLOOR + 0.008, DECK - 1.0, DECK - 0.55, SEA);
    ring(g, Tex::Plain, FLOOR + 0.008, 9.3, 9.6, REEF);
    for k in 0..20 {
        let a = k as f32 / 20.0 * TAU;
        g.tex(Tex::WetWood).lathe(Vec3::new(a.cos() * (DECK - 0.8), -8.0, a.sin() * (DECK - 0.8)), &[(0.26, 0.0), (0.24, 6.8)], 9, hex(0xa07a55));
    }
    // Solo por detrás: por delante baja la alfombra.
    const N: usize = 26;
    let post = |k: usize| { let a = -PI * (0.04 + 0.92 * k as f32 / N as f32); Vec3::new(a.cos(), 0.0, a.sin()) * (DECK - 0.3) + Vec3::Y * FLOOR };
    for k in 0..=N {
        g.tex(Tex::Plain).lathe(post(k), &[(0.09, 0.0), (0.07, 0.85), (0.11, 0.9), (0.0, 1.02)], 8, PEARL);
        if k < N {
            let (a, b) = (post(k), post(k + 1));
            let q = Quat::from_rotation_arc(Vec3::X, (b - a).normalize());
            for (y, c) in [(0.8, REEF), (0.45, PEARL)] { g.slat_q((a + b) / 2.0 + Vec3::Y * y, q, Vec3::new(a.distance(b) / 2.0, 0.035, 0.035), c); }
        }
    }
}

/// Podio de tres alturas: zócalo turquesa, cuerpo blanco con bisel, y placa y canto del metal.
fn steps(g: &mut Geo) {
    for (k, (x, h, c)) in STEPS.into_iter().enumerate() {
        let at = Vec3::new(x, 0.0, 0.0);
        g.tex(Tex::Plain).rounded_box(at + Vec3::Y * 0.1, Vec3::new(0.87, 0.1, 0.84), 0.04, SEA);
        g.rounded_box(at + Vec3::Y * h / 2.0, Vec3::new(0.84, h / 2.0, 0.75), 0.09, PEARL);
        g.rounded_box(at + Vec3::new(0.0, h * 0.42, 0.72), Vec3::new(0.62, h * 0.28, 0.06), 0.05, c);
        g.tex(Tex::Metal).rounded_box(at + Vec3::Y * (h - 0.13), Vec3::new(0.87, 0.045, 0.78), 0.03, c);
        g.tex(Tex::Plain).rounded_box(at + Vec3::Y * (h - 0.035), Vec3::new(0.86, 0.05, 0.77), 0.035, PEARL);
        // Tres, dos o una estrella en el frente, según el puesto.
        let stars = 3 - k;
        for s in 0..stars {
            let sx = (s as f32 - (stars as f32 - 1.0) / 2.0) * 0.4;
            let lift = if stars == 3 && s == 1 { 0.13 } else { 0.0 };
            g.tex(Tex::Lamp).prism(&star_outline(5, 0.2, 0.095), 0.06, Transform::from_translation(at + Vec3::new(sx, h * 0.42 + lift, 0.8)), Color::WHITE);
        }
    }
}

/// Jardinera redonda llena de flores.
fn planter(g: &mut Geo, at: Vec3) {
    g.tex(Tex::Plain).lathe(at, &[(0.62, 0.0), (0.8, 0.5), (0.86, 0.5), (0.86, 0.62), (0.74, 0.62), (0.7, 0.5), (0.0, 0.5)], 20, PEARL);
    g.tex(Tex::Leaf).ellipsoid_res(at + Vec3::Y * 0.55, Vec3::new(0.72, 0.32, 0.72), hex(0x5fb548), 14, 7);
    for k in 0..16 {
        let (a, r) = (k as f32 * 2.4, 0.17 * (k as f32 + 0.3).sqrt());
        g.tex(Tex::Plain).ellipsoid_res(at + Vec3::new(a.cos() * r, 0.88 - 0.42 * r * r, a.sin() * r), Vec3::splat(0.1 + 0.03 * dice(k)), [REEF, hex(0xffd35c), PEARL, hex(0xff9fc0)][k % 4], 7, 5);
    }
}

/// Todo lo que no se mueve, en una sola malla.
fn gala() -> Geo {
    let mut g = Geo::new();
    deck(&mut g);
    // Tarima de tres pisos, con su cinta y sus bombillas.
    for (r, y, c, trim) in [(8.6f32, -1.0f32, PEARL, SEA), (7.3, -0.67, SEA, PEARL), (6.0, -0.34, PEARL, REEF)] {
        g.tex(Tex::Plain).cylinder(Vec3::Y * y, r, 0.33, 0.05, c);
        g.lathe(Vec3::Y * (y + 0.2), &[(r + 0.01, 0.0), (r + 0.045, 0.03), (r + 0.045, 0.08), (r + 0.01, 0.11)], 64, trim);
        let n = (r * 5.0) as usize;
        for k in 0..n {
            let a = (k as f32 + 0.5) / n as f32 * TAU;
            if a.sin() > -0.35 {
                g.tex(Tex::Lamp).ellipsoid_res(Vec3::new(a.cos() * (r + 0.03), y + 0.1, a.sin() * (r + 0.03)), Vec3::splat(0.06), hex(0xffe9a8), 7, 5);
            }
        }
    }
    // Suelo de la tarima: rayos de sol que salen del podio.
    for k in 0..32 {
        let (a, b) = (k as f32 / 32.0 * TAU, (k + 1) as f32 / 32.0 * TAU);
        let rim: Vec<Vec3> = (0..=3).map(|j| b + (a - b) * j as f32 / 3.0).map(|t| Vec3::new(t.cos() * 5.7, 0.006, t.sin() * 5.7)).collect();
        g.tex(Tex::Tiles).fan(Vec3::Y * 0.006, &rim, |_| Vec3::Y, if k % 2 == 0 { hex(0xfff1d8) } else { hex(0xa9e3dc) });
    }
    // Alfombra coral que baja de la tarima.
    for (z, y, half) in [(3.9f32, 0.02f32, 2.0f32), (6.7, -0.32, 0.72), (8.0, -0.65, 0.68), (11.9, -0.98, 3.3)] {
        g.tex(Tex::Plain).slat(Vec3::new(0.0, y - 0.012, z), Vec3::new(1.52, 0.012, half), PEARL);
        g.tex(Tex::Velvet).slat(Vec3::new(0.0, y, z), Vec3::new(1.38, 0.016, half), REEF);
    }
    steps(&mut g);
    for s in [-1.0f32, 1.0] {
        g.append(&column(2.7, 0.36, PEARL), xyz(s * 4.6, -0.02, -1.4));
        g.append(&trophy(), xyz(s * 4.6, 2.7, -1.4).with_scale(Vec3::splat(0.9)));
        g.tex(Tex::Plain).lathe(Vec3::new(s * 6.3, FLOOR, -3.0), &[(0.4, 0.0), (0.4, 0.2), (0.07, 0.3), (0.05, 3.6), (0.0, 3.6)], 12, PEARL);
        for (x, z) in [(3.4, 8.9), (7.6, 7.0), (6.6, -6.6)] { planter(&mut g, Vec3::new(s * x, FLOOR, z)); }
    }
    // Mástiles con banderas; de uno a otro, banderines y bombillas.
    let masts = [(-14.6f32, 6.6f32, 6.2f32), (-8.6, -4.6, 7.6), (8.6, -4.6, 7.6), (14.6, 6.6, 6.2)].map(|(x, z, h)| Vec3::new(x, h, z));
    for (k, top) in masts.into_iter().enumerate() {
        g.tex(Tex::Plain).lathe(Vec3::new(top.x, FLOOR, top.z), &[(0.3, 0.0), (0.3, 0.25), (0.13, 0.4), (0.09, top.y - FLOOR), (0.0, top.y - FLOOR)], 12, PEARL);
        g.append(&flag([SEA, REEF][k % 2], 1.7), Transform::from_translation(top));
    }
    for w in masts.windows(2) {
        bunting(&mut g, w[0] - Vec3::Y * 0.15, w[1] - Vec3::Y * 0.15, 1.1);
        string_lights(&mut g, w[0] - Vec3::Y * 0.9, w[1] - Vec3::Y * 0.9, 1.3);
    }
    g
}

/// Escena de podio con todos los jugadores; `order` va del primero al último y los
/// `winners` primeros comparten la victoria, aunque no quepan en los escalones.
pub fn spawn(kit: &mut Kit, root: Entity, session: &Session, order: &[usize], winners: usize, rig: &mut CameraRig) {
    let mesh = kit.cached("gala", gala);
    let toy = kit.mats.toy.clone();
    let mut kids = vec![kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::IDENTITY)).id()];
    // Dos focos cálidos dan de frente a quien sube: de noche, y al atardecer, que el sol queda detrás.
    for (x, when, power) in [(-5.0, island::When::Night, 3_800_000.0), (5.0, island::When::Night, 3_800_000.0), (-5.0, island::When::Dusk, 5_000_000.0), (5.0, island::When::Dusk, 5_000_000.0)] {
        let e = fx::lamp(kit, Vec3::new(x, 5.5, 7.5), hex(0xffdcb0), power, 30.0);
        kit.commands.entity(e).insert(island::Shown(when));
        kids.push(e);
    }
    // Racimos de globos a los lados.
    for k in 0..12usize {
        let (side, j) = (if k % 2 == 0 { -1.0 } else { 1.0 }, (k / 2) as f32);
        let (x, y) = (side * (6.3 + 0.36 * (j * 2.4).cos()), 1.5 + 0.3 * j);
        let mesh = kit.cached_kind("globo de gala", k % 4, || balloon([REEF, PEARL, SEA, hex(0xffd35c)][k % 4]));
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_xyz(x, y, -3.0 + 0.36 * (j * 2.4).sin()).with_scale(Vec3::splat(0.46)), Bob { y, phase: j * 1.3 + side })).id());
    }
    // A la gala viene todo el mundo.
    for (x, z, yaw, w, rows) in [(-11.6f32, 1.4f32, 1.25f32, 7.4f32, 5usize), (11.6, 1.4, -1.25, 7.4, 5), (-6.6, -9.4, 0.32, 8.0, 3), (6.6, -9.4, -0.32, 8.0, 3)] {
        kids.push(crowd::stand_for(kit, xyz(x, FLOOR, z).with_rotation(Quat::from_rotation_y(yaw)), w, rows, Some(PRO)));
    }
    let host = kit.root(Transform::IDENTITY);
    kit.commands.entity(host).insert(Party { t: 0.0, beat: 0 });
    kids.push(host);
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
        let e = kit.avatar_playing(&session.players[i].spec, Transform::from_translation(at).with_rotation(turn), anim, k as f32 * 0.6);
        kit.commands.entity(e).insert(if k < winners { Guest::Winner(k) } else if winners > 0 && k < 3 { Guest::Placed(k) } else { Guest::Loser(k) });
        kids.push(e);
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
    // Sin nadie delante del podio, un poco más arriba: deja sitio al cartel de los ascensos.
    let lift = if order.len() > 3 { 0.0 } else { 0.4 };
    rig.fly(
        vec![
            (Vec3::new(-11.0, 10.5, 19.0), Vec3::new(0.0, 4.4, -6.0), 0.78),
            (Vec3::new(-3.4, 4.6, 7.0), Vec3::new(1.0, 3.5, 0.0), 0.6),
            (Vec3::new(1.2, 3.5, 5.8), Vec3::new(1.2, 3.25, 0.0), 0.5),
            (Vec3::new(1.9, 3.3, 7.6), Vec3::new(1.65, 2.9, 0.0), 0.52),
            (Vec3::new(2.7, 2.6, 12.6), Vec3::new(2.45, 2.3 + lift, 0.0), 0.56),
        ],
        3.6,
    );
    rig.drift(0.05, 0.06);
}
