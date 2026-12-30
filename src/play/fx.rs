//! Impactos, partículas y rótulos que cualquiera puede lanzar en plena partida. Todo usa mallas y
//! materiales compartidos, y se borra solo.
//!
//! ```ignore
//! fx::sparks(kit, at, dir, color, 0.6);         // impacto: rayitas de luz hacia `dir`
//! fx::ring(kit, at, Vec3::Y, color, 0.5);       // onda: un bote, una gota
//! fx::perfect(kit, at, dir, color);             // golpe redondo: chispas, onda y cámara lenta
//! fx::dust(kit, feet, hex(0xe8d6b0), 1.0);      // polvo de una pisada, un bote, un derrape
//! fx::drops(kit, at, dir, 0.3);                 // salpicadura de una pala; `splash`, zambullida
//! fx::petals(kit, at, 24);                      // para celebrar; `hooray` añade confeti y sonido
//! fx::firework(kit, sky, color, 1.0);
//! fx::slow_mo(kit, 0.3, 0.6);                   // 0,6 s de reloj al 30 %, y vuelve con suavidad
//! ```
//!
//! La estela de una bola o un golpe es `gear::trail`; el temblor del móvil, `jolt`.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::Actor;
use super::movers::{Flake, Flicker};
use crate::audio::{Sfx, sfx};
use crate::avatar::Anim;
use crate::decor::dice;
use crate::geo::*;
use crate::kit::Kit;
use crate::network::{Buzz, Haptic};
use crate::podium;
use crate::props;
use crate::state::*;
use crate::textures::Tex;
use crate::ui::canvas;
use crate::ui::nav::Spring;
use crate::ui::scenery::SceneRoot;
use crate::ui::widgets::*;
use crate::ui::world::{WorldLabel, tag};

/// Desaparece pasados unos segundos.
#[derive(Component)]
pub struct Ttl(pub f32);

pub fn plugin(app: &mut App) {
    app.init_resource::<SlowMo>()
        .add_systems(First, slow.before(bevy::time::TimeSystems))
        .add_systems(OnExit(Screen::Match), |mut c: ResMut<Time<Virtual>>, mut s: ResMut<SlowMo>| {
            if s.left > 0.0 {
                s.left = 0.0;
                c.set_relative_speed(s.base);
            }
        })
        .add_systems(Update, (expire, bits));
    #[cfg(test)]
    app.add_systems(Update, rehearse);
}

/// Raíz para la escena de una actividad: se borra al salir.
pub fn scene_root(kit: &mut Kit) -> Entity {
    let e = kit.root(Transform::IDENTITY);
    loose(kit, e)
}

/// Algo suelto creado en plena partida: se va con la escena.
pub fn loose(kit: &mut Kit, e: Entity) -> Entity {
    kit.commands.entity(e).insert((SceneRoot, DespawnOnExit(Screen::Match)));
    e
}

/// El avatar de un jugador, dentro de la escena.
pub fn player(kit: &mut Kit, session: &Session, i: usize, at: Transform, anim: Anim) -> Entity {
    let e = kit.avatar_playing(&session.players[i].spec, at, anim, i as f32 * 1.3);
    kit.commands.entity(e).insert(Actor(i));
    e
}

/// Bombilla de verdad, que ilumina lo que tiene alrededor.
pub fn lamp(kit: &mut Kit, at: Vec3, color: Color, power: f32, range: f32) -> Entity {
    kit.commands.spawn((PointLight { color, intensity: power, range, shadows_enabled: false, ..default() }, Transform::from_translation(at))).id()
}

/// Posiciones en fila, centradas y separadas `gap`.
pub fn row(n: usize, gap: f32) -> Vec<f32> {
    (0..n).map(|i| (i as f32 - (n as f32 - 1.0) / 2.0) * gap).collect()
}

/// Nombre sobre la cabeza de un avatar.
pub fn name_over(kit: &mut Kit, e: Entity, i: usize, session: &Session, height: f32) {
    name_in(kit, e, i, session, height, None);
}

/// Lo mismo con la pantalla dividida: un rótulo por vista, para que se lea en todas.
pub fn name_in_views(kit: &mut Kit, e: Entity, i: usize, session: &Session, height: f32, views: usize) {
    (0..views).for_each(|k| name_in(kit, e, i, session, height, Some(k)));
}

/// Nombre para los demás: en la vista de cada persona salen los de quienes tiene a menos de `reach`
/// metros, y nunca el suyo, que solo taparía. `people` son las que tienen vista.
pub fn name_for_others(kit: &mut Kit, e: Entity, i: usize, session: &Session, height: f32, people: &[usize], reach: f32) -> Vec<Entity> {
    let views: Vec<Option<usize>> = match people {
        [] => vec![None],
        [me] => if *me == i { vec![] } else { vec![None] },
        _ => people.iter().take(4).enumerate().filter(|(_, p)| **p != i).map(|(k, _)| Some(k)).collect(),
    };
    if session.len() < 2 { return vec![] }
    views.into_iter().map(|view| name_tag(kit, WorldLabel { view, reach, ..WorldLabel::over(e, height) }, i, session)).collect()
}

/// Al volver a una sola pantalla para el final: el nombre de quien gana, si la suya era la primera
/// vista y por eso no lo tenía.
pub fn crown(kit: &mut Kit, e: Entity, i: usize, session: &Session, height: f32, people: &[usize]) {
    if session.len() > 1 && people.first() == Some(&i) {
        name_over(kit, e, i, session, height);
    }
}

fn name_in(kit: &mut Kit, e: Entity, i: usize, session: &Session, height: f32, view: Option<usize>) {
    name_tag(kit, WorldLabel { view, ..WorldLabel::over(e, height) }, i, session);
}

fn name_tag(kit: &mut Kit, label: WorldLabel, i: usize, session: &Session) -> Entity {
    // Con mucha gente, los nombres largos encogen para no pisarse.
    let size = if session.len() > 5 { (150.0 / session.name(i).chars().count().max(1) as f32).clamp(14.0, 20.0) } else { 20.0 };
    let t = tag(&mut kit.commands, label, session.name(i), size, lighten(PLAYER_COLORS[i], 0.1), Color::WHITE);
    kit.commands.entity(t).insert(DespawnOnExit(Screen::Match));
    t
}

/// Celebra a quien acaba de lograrlo.
pub fn hooray(kit: &mut Kit, at: Vec3) {
    for e in podium::confetti(kit, at, 60, false) {
        loose(kit, e);
        kit.commands.entity(e).insert(Ttl(4.0));
    }
    petals(kit, at + Vec3::Y * 0.4, 16);
    sfx(&mut kit.commands, Sfx::Good);
}

/// Rótulo que salta en un punto y se va solo.
pub fn pop_text(kit: &mut Kit, at: Vec3, text: &str, size: f32, color: Color, seconds: f32) {
    let t = tag(&mut kit.commands, WorldLabel::point(at), text, size, color, Color::WHITE);
    kit.commands.entity(t).insert((Ttl(seconds), SceneRoot, DespawnOnExit(Screen::Match)));
}

/// Lo mismo pegado a algo que se mueve deprisa: le acompaña en vez de quedarse atrás. `e` tiene que
/// ir suelto en la escena, no dentro de otro.
pub fn pop_on(kit: &mut Kit, e: Entity, height: f32, text: &str, size: f32, color: Color, seconds: f32) {
    pop_beside(kit, e, Vec3::Y * height, text, size, color, seconds);
}

/// Con el sitio exacto, para cuando se mira desde arriba.
pub fn pop_beside(kit: &mut Kit, e: Entity, at: Vec3, text: &str, size: f32, color: Color, seconds: f32) {
    let t = tag(&mut kit.commands, WorldLabel { at, ..WorldLabel::over(e, 0.0) }, text, size, color, Color::WHITE);
    kit.commands.entity(t).insert((Ttl(seconds), SceneRoot, DespawnOnExit(Screen::Match)));
}

/// Aro de color en el suelo, a los pies de cada uno.
pub fn halo(g: &mut Geo, at: Vec3, r: f32, i: usize) {
    g.tex(Tex::Lamp).lathe(at + Vec3::Y * 0.02, &[(r, 0.0), (r * 0.8, 0.0)], 32, PLAYER_COLORS[i]);
}

/// Texto enorme en el centro que rebota y desaparece.
pub fn shout(commands: &mut Commands, text: &str, color: Color, seconds: f32) {
    let e = canvas(commands, 20, |p| {
        p.spawn((centered(at(0.0, 190.0, 1280.0, 200.0)), Spring::from(0.35)))
            .with_children(|p| stroked(p, text, Stroke::hero(if text.chars().count() > 12 { 76.0 } else { 128.0 }, color)));
    });
    commands.entity(e).insert((Ttl(seconds), SceneRoot));
}

fn expire(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Ttl)>) {
    for (e, mut t) in &mut q {
        t.0 -= time.delta_secs();
        if t.0 <= 0.0 {
            commands.entity(e).despawn();
        }
    }
}

/// Trocitos que saltan y se deshacen: polvo, chispas, astillas, pétalos…
#[derive(Component, Clone)]
struct Bit {
    velocity: Vec3,
    size: Vec3,
    t: f32,
    life: f32,
    gravity: f32,
    /// Freno del aire: 0, ninguno.
    drag: f32,
    spin: Vec3,
    /// Tamaño al final, respecto al del principio.
    grow: f32,
    /// Se orienta y se alarga según hacia dónde vuela.
    streak: bool,
}

impl Default for Bit {
    fn default() -> Self {
        Self { velocity: Vec3::ZERO, size: Vec3::splat(0.1), t: 0.0, life: 0.8, gravity: 9.0, drag: 0.0, spin: Vec3::ZERO, grow: 1.0, streak: false }
    }
}

impl Bit {
    /// Tamaño según lo que ha vivido, de 0 a 1: sale de golpe y se encoge al final.
    fn scale(&self, k: f32) -> f32 {
        (k * self.life * 14.0).min(1.0) * (1.0 + (self.grow - 1.0) * k) * (1.0 - k.powi(3))
    }
}

fn throw<M: Material>(kit: &mut Kit, mesh: Handle<Mesh>, m: Handle<M>, at: Vec3, bit: Bit) {
    let facing = if bit.streak { Quat::from_rotation_arc(Vec3::Y, bit.velocity.normalize_or(Vec3::Y)) } else { Quat::from_scaled_axis(bit.spin) };
    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation(at).with_rotation(facing).with_scale(Vec3::splat(1e-3)), bit, NotShadowCaster, SceneRoot, DespawnOnExit(Screen::Match)));
}

/// Una dirección al azar dentro de un cono de media anchura `wide` (en radianes) alrededor de `dir`.
fn cone(dir: Vec3, wide: f32) -> Vec3 {
    let r = rand::random::<f32>;
    let (a, b) = (r() * std::f32::consts::TAU, wide * r().sqrt());
    Quat::from_rotation_arc(Vec3::Y, dir.normalize_or(Vec3::Y)) * Vec3::new(b.sin() * a.cos(), b.cos(), b.sin() * a.sin())
}

/// Explosión de bolitas de un color.
pub fn burst(kit: &mut Kit, at: Vec3, color: Color, n: usize, size: f32, power: f32) {
    let (mesh, m) = (kit.ball(), kit.paint(color, false));
    for i in 0..n {
        let r = rand::random::<f32>;
        let a = (i as f32 + r()) / n as f32 * std::f32::consts::TAU;
        let velocity = Vec3::new(a.cos() * power * (0.5 + r()), power * (0.5 + r()), a.sin() * power * (0.5 + r()));
        throw(kit, mesh.clone(), m.clone(), at, Bit { velocity, size: Vec3::splat(size * (0.6 + 0.8 * r())), life: 0.6 + 0.5 * r(), ..default() });
    }
}

/// Chispas de un impacto: rayitas de luz que salen hacia `dir` y caen. `power`, de 0 a 1.
pub fn sparks(kit: &mut Kit, at: Vec3, dir: Vec3, color: Color, power: f32) {
    let mesh = kit.ball();
    let paints = [kit.paint(lighten(color, 0.55), true), kit.paint(color, true)];
    for i in 0..(7.0 + 15.0 * power) as usize {
        let r = rand::random::<f32>;
        let velocity = cone(dir, 1.15) * (2.6 + 5.4 * power) * (0.45 + 0.75 * r());
        let size = Vec3::new(0.013, 0.075 + 0.05 * power, 0.013) * (0.7 + 0.6 * r());
        throw(kit, mesh.clone(), paints[i % 2].clone(), at, Bit { velocity, size, life: 0.22 + 0.26 * r(), gravity: 7.0, drag: 2.2, streak: true, ..default() });
    }
}

/// Polvareda a ras de suelo: pisadas, botes, derrapes. `size` 1 es la de un salto.
pub fn dust(kit: &mut Kit, at: Vec3, color: Color, size: f32) {
    let (mesh, m) = (kit.ball(), kit.paint(color, false));
    let n = (6.0 + 5.0 * size).min(16.0) as usize;
    for i in 0..n {
        let r = rand::random::<f32>;
        let a = (i as f32 + r()) / n as f32 * std::f32::consts::TAU;
        let out = Vec3::new(a.cos(), 0.35 + 0.35 * r(), a.sin());
        let s = 0.07 * size * (0.7 + 0.7 * r());
        throw(kit, mesh.clone(), m.clone(), at + Vec3::Y * s * 0.6, Bit { velocity: out * 1.5 * size.sqrt() * (0.6 + 0.6 * r()), size: Vec3::new(s, s * 0.8, s), life: 0.45 + 0.35 * r(), gravity: 0.4, drag: 4.2, grow: 2.1, ..default() });
    }
}

/// Pétalos que se abren en el aire y bajan girando.
pub fn petals(kit: &mut Kit, at: Vec3, n: usize) {
    let mesh = kit.cached("pétalo", || {
        let mut g = Geo::new();
        g.ellipsoid_res(Vec3::ZERO, Vec3::new(1.0, 0.10, 0.62), Color::WHITE, 12, 6).nudge(|p| p + Vec3::Y * p.x * p.x * 0.28);
        g
    });
    for i in 0..n {
        let r = rand::random::<f32>;
        let m = kit.paint([hex(0xff9ec2), hex(0xffd5e4), hex(0xffc85c), hex(0xffffff)][i % 4], false);
        let spin = Vec3::new(r() - 0.5, r() - 0.5, r() - 0.5) * 9.0;
        throw(kit, mesh.clone(), m, at, Bit { velocity: cone(Vec3::Y, 1.2) * (2.2 + 2.4 * r()), size: Vec3::splat(0.045 + 0.03 * r()), life: 1.8 + 1.0 * r(), gravity: 1.5, drag: 1.7, spin, ..default() });
    }
}

/// Fuego artificial: una bola de chispas que se abre y cae.
pub fn firework(kit: &mut Kit, at: Vec3, color: Color, size: f32) {
    let mesh = kit.ball();
    let paints = [kit.paint(color, true), kit.paint(lighten(color, 0.6), true)];
    const N: usize = 44;
    for i in 0..N {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / N as f32;
        let (s, c) = (i as f32 * 2.399_963).sin_cos();
        let flat = (1.0 - y * y).sqrt();
        let velocity = Vec3::new(flat * c, y, flat * s) * size * (3.6 + 0.8 * rand::random::<f32>());
        throw(kit, mesh.clone(), paints[i % 2].clone(), at, Bit { velocity, size: Vec3::new(0.032, 0.15, 0.032) * size, life: 1.1 + 0.4 * rand::random::<f32>(), gravity: 1.7, drag: 1.9, streak: true, ..default() });
    }
}

/// Onda que se abre y se desvanece: el bote de una bola, un golpe perfecto, una gota en el agua.
#[derive(Component)]
struct Wave {
    t: f32,
    life: f32,
    r: f32,
    fade: [Handle<StandardMaterial>; 5],
}

/// Aro que crece hasta `r` sobre el plano de esa normal.
pub fn ring(kit: &mut Kit, at: Vec3, normal: Vec3, color: Color, r: f32) {
    let mesh = kit.cached("onda", || {
        let mut g = Geo::new();
        for s in [1.0f32, -1.0] {
            g.surface(48, 1, true, |u, v| { let a = -u * std::f32::consts::TAU * s; Vec3::new(a.cos(), 0.0, a.sin()) * (0.80 + 0.20 * v) }, |_, _| Color::WHITE);
        }
        g
    });
    let fade = [0.75, 0.60, 0.42, 0.25, 0.10].map(|a| kit.material("onda", color.with_alpha(a), |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, ..default() }));
    let q = Quat::from_rotation_arc(Vec3::Y, normal.normalize_or(Vec3::Y));
    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(fade[0].clone()), Transform::from_translation(at + normal * 0.015).with_rotation(q).with_scale(Vec3::splat(1e-3)), Wave { t: 0.0, life: 0.25 + 0.16 * r.sqrt(), r, fade }, NotShadowCaster, SceneRoot, DespawnOnExit(Screen::Match)));
}

/// Golpe redondo: chispas, onda y un pelín de cámara lenta. Para lo mejor de lo mejor.
pub fn perfect(kit: &mut Kit, at: Vec3, dir: Vec3, color: Color) {
    sparks(kit, at, dir, color, 1.0);
    ring(kit, at, dir, lighten(color, 0.4), 0.9);
    slow_mo(kit, 0.35, 0.35);
}

/// Cámara lenta: el tiempo de juego va a `speed` durante `seconds` de reloj, con salida suave.
#[derive(Resource, Default)]
struct SlowMo {
    left: f32,
    seconds: f32,
    speed: f32,
    /// La velocidad que había antes, a la que se vuelve.
    base: f32,
}

pub fn slow_mo(kit: &mut Kit, speed: f32, seconds: f32) {
    kit.commands.queue(move |world: &mut World| {
        // Si ya iba lento, la de antes es la que estaba apuntada.
        let last = world.resource::<SlowMo>();
        let base = if last.left > 0.0 { last.base } else { world.resource::<Time<Virtual>>().relative_speed() };
        world.insert_resource(SlowMo { left: seconds, seconds, speed: speed.clamp(0.05, 1.0), base });
    });
}

/// Velocidad del tiempo cuando queda esta parte de la cámara lenta.
fn slowness(speed: f32, left: f32) -> f32 {
    speed + (1.0 - speed) * (1.0 - left.clamp(0.0, 0.5) * 2.0).powi(2)
}

fn slow(real: Res<Time<Real>>, mut clock: ResMut<Time<Virtual>>, mut slow: ResMut<SlowMo>) {
    // Con el juego en pausa, la cámara lenta también espera.
    if slow.left <= 0.0 || clock.is_paused() {
        return;
    }
    slow.left -= real.delta_secs();
    let speed = if slow.left <= 0.0 { 1.0 } else { slowness(slow.speed, slow.left / slow.seconds) };
    clock.set_relative_speed(speed * slow.base);
}

fn bits(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Bit, &mut Transform)>, mut waves: Query<(Entity, &mut Wave, &mut Transform, &mut MeshMaterial3d<StandardMaterial>), Without<Bit>>) {
    let dt = time.delta_secs();
    for (e, mut b, mut t) in &mut q {
        b.t += dt;
        if b.t >= b.life {
            commands.entity(e).despawn();
            continue;
        }
        let (fall, brake) = (b.gravity * dt, (-b.drag * dt).exp());
        b.velocity = (b.velocity - Vec3::Y * fall) * brake;
        t.translation += b.velocity * dt;
        if b.streak {
            t.rotation = Quat::from_rotation_arc(Vec3::Y, b.velocity.normalize_or(Vec3::Y));
        } else if b.spin != Vec3::ZERO {
            t.rotate_local(Quat::from_scaled_axis(b.spin * dt));
        }
        t.scale = b.size * b.scale(b.t / b.life).max(1e-3);
    }
    for (e, mut w, mut t, mut m) in &mut waves {
        w.t += dt;
        let k = w.t / w.life;
        if k >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        t.scale = Vec3::splat((w.r * (1.0 - (1.0 - k).powi(3))).max(1e-3));
        m.set_if_neq(MeshMaterial3d(w.fade[(k * 5.0) as usize].clone()));
    }
}

/// El móvil de un jugador nota un impacto.
pub fn jolt(kit: &mut Kit, i: usize) {
    kit.commands.write_message(Buzz(i, Haptic::Hit));
}

/// Zambullida: corona de gotas, espuma y ondas. `at`, en la superficie.
pub fn splash(kit: &mut Kit, at: Vec3) {
    drops(kit, at, Vec3::Y, 1.0);
    burst(kit, at, hex(0xeaf9ff), 14, 0.055, 2.6);
    ring(kit, at, Vec3::Y, hex(0xeaf9ff), 1.7);
    ring(kit, at, Vec3::Y, hex(0xeaf9ff), 0.9);
    sfx(&mut kit.commands, Sfx::Splash);
}

/// Salpicadura sin sonido, hacia `dir`: una pala, una quilla, un pie. `power` 1 es una zambullida.
pub fn drops(kit: &mut Kit, at: Vec3, dir: Vec3, power: f32) {
    let mesh = kit.ball();
    let paints = [kit.paint(hex(0xf4fdff), true), kit.paint(hex(0xaee6f7), true)];
    for i in 0..(8.0 + 30.0 * power) as usize {
        let r = rand::random::<f32>;
        let s = (0.014 + 0.014 * power) * (0.5 + 0.9 * r());
        let velocity = cone(dir, 0.75) * (1.6 + 3.6 * power) * (0.5 + 0.7 * r());
        throw(kit, mesh.clone(), paints[i % 2].clone(), at, Bit { velocity, size: Vec3::new(s, s * 2.4, s), life: 0.45 + 0.4 * r(), drag: 0.4, streak: true, ..default() });
    }
}

/// Humareda blandita.
pub fn smoke(kit: &mut Kit, at: Vec3, c: Color, size: f32) {
    burst(kit, at, c, 12, 0.34 * size, 2.0 * size);
    burst(kit, at + Vec3::Y * 0.3 * size, lighten(c, 0.35), 8, 0.26 * size, 1.5 * size);
}

/// Explosión de dibujos animados: fogonazo, chispas y humo.
pub fn boom(kit: &mut Kit, at: Vec3, size: f32) {
    burst(kit, at, hex(0xffd23f), 16, 0.3 * size, 5.0 * size);
    burst(kit, at, hex(0xff6a1f), 14, 0.36 * size, 3.8 * size);
    smoke(kit, at + Vec3::Y * 0.4, hex(0x6a6470), size * 1.1);
    sfx(&mut kit.commands, Sfx::Burst);
    sfx(&mut kit.commands, Sfx::Quake);
}

/// Copos (o chispas, si suben) por todo el escenario.
pub fn flurry(kit: &mut Kit, n: usize, c: Color, half: Vec3, fall: f32, size: f32) -> Vec<Entity> {
    let [r, green, b, _] = c.to_srgba().to_u8_array().map(usize::from);
    let mesh = kit.cached_kind("copo", r << 16 | green << 8 | b, || {
        let mut g = Geo::new();
        g.ellipsoid_res(Vec3::ZERO, Vec3::ONE, c, 8, 6);
        g
    });
    let m = kit.mats.glow.clone();
    (0..n)
        .map(|k| {
            let at = Vec3::new((dice(k) * 2.0 - 1.0) * half.x, dice(k + 400) * half.y, (dice(k + 800) * 2.0 - 1.0) * half.z);
            let s = size * (0.6 + 0.8 * dice(k + 77));
            kit.commands
                .spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(m.clone()),
                    Transform::from_translation(at).with_scale(Vec3::splat(s)),
                    Flake { velocity: Vec3::new(0.2 * dice(k + 5), -fall * (0.7 + 0.6 * dice(k + 9)), 0.0), low: -0.2, high: half.y },
                    NotShadowCaster,
                ))
                .id()
        })
        .collect()
}

/// Llama viva; con `power`, también alumbra.
pub fn flame(kit: &mut Kit, at: Vec3, size: f32, power: f32, kids: &mut Vec<Entity>) {
    let glow = kit.mats.glow.clone();
    let s = Vec3::splat(size);
    let e = kit.geo(props::flame(), &glow, Transform::from_translation(at).with_scale(s));
    kit.commands.entity(e).insert((Flicker(s, at.x * 3.0 + at.z), NotShadowCaster));
    kids.push(e);
    if power > 0.0 {
        kids.push(lamp(kit, at + Vec3::Y * 0.5 * size, hex(0xffa648), power, 12.0));
    }
}

/// Sombra redonda de aviso para lo que va a caer.
pub fn target_ring(kit: &mut Kit, c: Color) -> Entity {
    let m = kit.material("aviso", c, |c| StandardMaterial { base_color: c.with_alpha(0.5), unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
    let mut g = Geo::new();
    g.disc(Vec3::Y * 0.01, 0.92, Color::WHITE).lathe(Vec3::Y * 0.03, &[(1.0, 0.0), (0.86, 0.0)], 36, Color::WHITE);
    let e = kit.geo(g, &m, Transform::from_scale(Vec3::splat(1e-3)));
    kit.commands.entity(e).insert(NotShadowCaster);
    e
}

/// Los efectos, congelados a mitad de vuelo.
#[cfg(test)]
pub fn sheets(s: &mut crate::shots::Studio) {
    s.stage("fx-hits", Vec3::new(0.0, 2.4, 11.0), Vec3::new(0.0, 1.5, 0.0), 0.5, |kit| {
        let floor = kit.toy(crate::props::pedestal(5.4, 0.1, hex(0x8fd0a8)), Transform::from_xyz(0.0, -0.1, 0.0));
        // Se lanzan cada poco para pillarlos en distintos momentos.
        let e = kit.root(Transform::IDENTITY);
        kit.commands.entity(e).insert(Rehearsal(0.0));
        vec![floor, e]
    });
}

#[cfg(test)]
#[derive(Component)]
struct Rehearsal(f32);

#[cfg(test)]
fn rehearse(time: Res<Time>, mut kit: Kit, mut q: Query<(&mut Rehearsal, &GlobalTransform)>) {
    for (mut r, at) in &mut q {
        let o = at.translation();
        r.0 -= time.delta_secs();
        if r.0 <= 0.0 {
            r.0 = 0.16;
            sparks(&mut kit, o + Vec3::new(-4.0, 2.6, 0.0), Vec3::new(1.0, 0.6, 0.0), hex(0xffb020), 1.0);
            ring(&mut kit, o + Vec3::new(-1.6, 2.6, 0.0), Vec3::new(0.3, 0.2, 1.0).normalize(), hex(0xffffff), 0.8);
            dust(&mut kit, o + Vec3::new(-3.2, 0.05, 1.0), hex(0xe8d6b0), 1.4);
            drops(&mut kit, o + Vec3::new(-0.4, 0.1, 1.0), Vec3::Y, 1.0);
            petals(&mut kit, o + Vec3::new(2.0, 1.2, 0.0), 8);
            firework(&mut kit, o + Vec3::new(4.0, 2.6, -1.0), hex(0xff5fa2), 0.5);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_motion_comes_back_smoothly() {
        assert_eq!(slowness(0.3, 1.0), 0.3);
        assert_eq!(slowness(0.3, 0.0), 1.0);
        let mut last = 0.3;
        for k in 0..=100 {
            let v = slowness(0.3, 1.0 - k as f32 / 100.0);
            assert!(v >= last - 1e-6 && v - last < 0.06, "salto de {last} a {v}");
            last = v;
        }
    }

    #[test]
    fn slow_motion_gives_back_the_speed_there_was() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = World::new();
        let mut clock = Time::<Virtual>::default();
        clock.set_relative_speed(4.0);
        w.insert_resource(clock);
        w.insert_resource(SlowMo { left: 0.1, seconds: 0.4, speed: 0.3, base: 4.0 });
        let mut real = Time::<Real>::default();
        real.advance_by(std::time::Duration::from_millis(50));
        w.insert_resource(real);
        w.run_system_once(slow).unwrap();
        assert!(w.resource::<Time<Virtual>>().relative_speed() < 4.0);
        w.run_system_once(slow).unwrap();
        w.run_system_once(slow).unwrap();
        assert_eq!(w.resource::<Time<Virtual>>().relative_speed(), 4.0);
    }

    #[test]
    fn bits_pop_and_fade() {
        for grow in [1.0, 2.1] {
            let b = Bit { grow, ..default() };
            assert!(b.scale(0.0) < 0.01 && b.scale(1.0).abs() < 1e-6 && b.scale(0.5) > 0.8);
        }
        for _ in 0..200 {
            let v = cone(Vec3::new(1.0, 0.5, 0.0), 1.0);
            assert!((v.length() - 1.0).abs() < 1e-4 && v.dot(Vec3::new(1.0, 0.5, 0.0).normalize()) > 0.53);
        }
    }
}
