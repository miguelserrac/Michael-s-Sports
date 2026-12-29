//! Impactos, partículas y rótulos que cualquiera puede lanzar en plena partida.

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
    app.add_systems(Update, (expire, bits));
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

fn name_in(kit: &mut Kit, e: Entity, i: usize, session: &Session, height: f32, view: Option<usize>) {
    // Con mucha gente, los nombres largos encogen para no pisarse.
    let size = if session.len() > 5 { (150.0 / session.name(i).chars().count().max(1) as f32).clamp(14.0, 20.0) } else { 20.0 };
    let label = WorldLabel { view, ..WorldLabel::over(e, height) };
    let t = tag(&mut kit.commands, label, session.name(i), size, lighten(PLAYER_COLORS[i], 0.1), Color::WHITE);
    kit.commands.entity(t).insert(DespawnOnExit(Screen::Match));
}

/// Celebra a quien acaba de lograrlo.
pub fn hooray(kit: &mut Kit, at: Vec3) {
    for e in podium::confetti(kit, at, 60, false) {
        loose(kit, e);
        kit.commands.entity(e).insert(Ttl(4.0));
    }
    sfx(&mut kit.commands, Sfx::Good);
}

/// Rótulo que salta en un punto y se va solo.
pub fn pop_text(kit: &mut Kit, at: Vec3, text: &str, size: f32, color: Color, seconds: f32) {
    let t = tag(&mut kit.commands, WorldLabel::point(at), text, size, color, Color::WHITE);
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

/// Trocitos que saltan y se deshacen: polvo, chispas, astillas…
#[derive(Component)]
struct Bit {
    velocity: Vec3,
    size: f32,
    t: f32,
    life: f32,
}

/// Explosión de bolitas de un color.
pub fn burst(kit: &mut Kit, at: Vec3, color: Color, n: usize, size: f32, power: f32) {
    let (mesh, m) = (kit.ball(), kit.paint(color, false));
    for i in 0..n {
        let r = rand::random::<f32>;
        let a = (i as f32 + r()) / n as f32 * std::f32::consts::TAU;
        kit.commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(m.clone()),
            Transform::from_translation(at).with_scale(Vec3::splat(1e-3)),
            Bit { velocity: Vec3::new(a.cos() * power * (0.5 + r()), power * (0.5 + r()), a.sin() * power * (0.5 + r())), size: size * (0.6 + 0.8 * r()), t: 0.0, life: 0.6 + 0.5 * r() },
            NotShadowCaster,
            SceneRoot,
            DespawnOnExit(Screen::Match),
        ));
    }
}

fn bits(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Bit, &mut Transform)>) {
    let dt = time.delta_secs();
    for (e, mut b, mut t) in &mut q {
        b.t += dt;
        if b.t >= b.life {
            commands.entity(e).despawn();
            continue;
        }
        b.velocity.y -= 9.0 * dt;
        t.translation += b.velocity * dt;
        t.scale = Vec3::splat(b.size * (b.t * 14.0).min(1.0) * (1.0 - (b.t / b.life).powi(2)).max(1e-3));
    }
}

/// El móvil de un jugador nota un impacto.
pub fn jolt(kit: &mut Kit, i: usize) {
    kit.commands.write_message(Buzz(i, Haptic::Hit));
}

/// Zambullida: surtidor y espuma.
pub fn splash(kit: &mut Kit, at: Vec3) {
    burst(kit, at, hex(0xeaf9ff), 22, 0.16, 5.0);
    burst(kit, at, hex(0x7fd0f2), 12, 0.22, 3.4);
    sfx(&mut kit.commands, Sfx::Splash);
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
