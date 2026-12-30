//! La pista central: suelo, líneas, red, gradas, silla de la jueza, bancos y marcadores.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::crowd;
use super::physics::*;
use crate::avatar::{Anim, AvatarSpec};
use crate::booth::View;
use crate::decor::*;
use crate::gear;
use crate::geo::*;
use crate::kit::Kit;
use crate::play::fx;
use crate::props;
use crate::state::Daytime;
use crate::textures::Tex;

const CLAY: Color = hex(0xcf6a4e);
const TEAL: Color = hex(0x2f9384);
const DEEP: Color = hex(0x1f5f62);
const LINE: Color = hex(0xfdfaf2);
const CREAM: Color = hex(0xf4ead8);
pub const BALL: Color = hex(0xd9ef3a);

/// Filas de las gradas y sitio de cada una.
const ROWS: usize = 4;
const STAND: f32 = 12.2;
const SPAN: f32 = 13.6;

fn row_at(r: usize) -> (f32, f32) {
    (STAND + r as f32 * 0.82, 0.62 + r as f32 * 0.50)
}

/// Silla de la jueza, y bancos del mismo lado.
pub const CHAIR: Vec3 = Vec3::new(-9.1, 0.0, 0.0);

/// Suelo de la pista con sus líneas. Lo usan también los retos de entrenamiento.
pub fn floor() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Court).block(Vec3::new(0.0, -0.035, 0.0), Vec3::new(WALL.x + 0.5, 0.03, WALL.y + 0.3), TEAL);
    g.block(Vec3::new(0.0, -0.03, 0.0), Vec3::new(HALF, 0.03, LONG), CLAY);
    g.tex(Tex::Plain);
    let mut line = |x: f32, z: f32, hx: f32, hz: f32| {
        g.block(Vec3::new(x, -0.024, z), Vec3::new(hx, 0.03, hz), LINE);
    };
    for s in [-1.0, 1.0] {
        line(s * (HALF - 0.025), 0.0, 0.025, LONG);
        line(s * (SINGLES - 0.025), 0.0, 0.025, LONG);
        line(0.0, s * (LONG - 0.05), HALF, 0.05);
        line(0.0, s * (SERVICE - 0.025), SINGLES, 0.025);
        line(0.0, s * (LONG - 0.15), 0.025, 0.05);
    }
    line(0.0, 0.0, 0.025, SERVICE);
    g
}

const WALL: Vec2 = super::rally::WALL;

/// Red con cinta, faja central y postes.
pub fn net(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let mut g = Geo::new();
    g.tex(Tex::Net).surface(32, 6, false, |u, v| {
        let x = (u * 2.0 - 1.0) * POST;
        Vec3::new(x, 0.02 + v * (net_height(x) - 0.05), 0.0)
    }, |_, _| hex(0x24343c));
    let m = kit.mats.net.clone();
    kids.push(kit.geo(g, &m, Transform::IDENTITY));
    let mut g = Geo::new();
    g.tex(Tex::Cloth);
    for k in 0..24 {
        let x = |k: usize| (k as f32 / 12.0 - 1.0) * POST;
        let (a, b) = (Vec3::new(x(k), net_height(x(k)) - 0.03, 0.0), Vec3::new(x(k + 1), net_height(x(k + 1)) - 0.03, 0.0));
        let d = b - a;
        g.block_q((a + b) / 2.0, Quat::from_rotation_z(d.y.atan2(d.x)), Vec3::new(d.length() / 2.0 + 0.002, 0.032, 0.014), LINE);
    }
    g.block(Vec3::new(0.0, NET_TOP / 2.0 - 0.02, 0.0), Vec3::new(0.026, NET_TOP / 2.0 - 0.01, 0.012), LINE);
    g.tex(Tex::Metal);
    for s in [-1.0, 1.0] {
        g.cylinder(Vec3::new(s * POST, 0.0, 0.0), 0.045, POST_TOP, 0.01, DEEP).ball(Vec3::new(s * POST, POST_TOP + 0.02, 0.0), 0.06, CREAM);
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
}

/// Lo que se queda en la isla: se ve también desde el aire.
pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    kids.push(kit.toy(floor(), Transform::IDENTITY));
    net(kit, kids);

    // Vallas bajas de los fondos, para no tapar ni el mar ni el puente.
    let mut g = Geo::new();
    for s in [-1.0f32, 1.0] {
        let z = s * (WALL.y + 0.25);
        g.tex(Tex::Cloth).block(Vec3::new(0.0, 0.46, z), Vec3::new(WALL.x + 0.45, 0.46, 0.06), DEEP);
        g.tex(Tex::Wood).block(Vec3::new(0.0, 0.95, z), Vec3::new(WALL.x + 0.5, 0.035, 0.11), CREAM);
        for k in 0..9 {
            let x = (k as f32 / 8.0 - 0.5) * 2.0 * (WALL.x + 0.4);
            g.tex(Tex::Metal).block(Vec3::new(x, 0.48, z), Vec3::new(0.04, 0.48, 0.09), CREAM);
        }
        // Olas pintadas en la lona, de lado a lado.
        let wave: Vec<Vec3> = (0..=80).map(|k| { let x = (k as f32 / 40.0 - 1.0) * (WALL.x + 0.3); Vec3::new(x, 0.42 + 0.11 * (x * 1.5).sin(), z - s * 0.065) }).collect();
        g.tex(Tex::Plain).tube(&wave, 0.028, hex(0x7fd6c8));
    }
    kids.push(kit.toy(g, Transform::IDENTITY));

    // Gradas a los lados, con sus asientos.
    for s in [-1.0f32, 1.0] {
        let mut g = Geo::new();
        for r in 0..ROWS {
            let (x, y) = row_at(r);
            g.tex(Tex::Concrete).block(Vec3::new(x + 0.05, (y - 0.42) / 2.0, 0.0), Vec3::new(0.42, (y - 0.38) / 2.0, SPAN), if r % 2 == 0 { hex(0xe9dcc6) } else { hex(0xdccbb0) });
            g.tex(Tex::Wood).block(Vec3::new(x + 0.12, y - 0.05, 0.0), Vec3::new(0.19, 0.035, SPAN - 0.1), [hex(0x3aa79b), hex(0xf0916f)][r % 2]);
            for k in 0..14 {
                g.tex(Tex::Metal).block(Vec3::new(x + 0.14, y - 0.22, (k as f32 / 6.5 - 1.0) * (SPAN - 0.4)), Vec3::new(0.03, 0.17, 0.03), DEEP);
            }
        }
        // Murete delante, barandilla detrás.
        g.tex(Tex::Masonry).block(Vec3::new(WALL.x + 0.45, 0.42, 0.0), Vec3::new(0.10, 0.42, SPAN + 0.1), CREAM);
        g.tex(Tex::Wood).block(Vec3::new(WALL.x + 0.45, 0.87, 0.0), Vec3::new(0.14, 0.03, SPAN + 0.12), hex(0xb98350));
        let (x, y) = row_at(ROWS - 1);
        g.tex(Tex::Metal);
        for k in 0..12 {
            let z = (k as f32 / 5.5 - 1.0) * SPAN;
            g.block(Vec3::new(x + 0.5, y / 2.0 + 0.4, z), Vec3::new(0.03, y / 2.0 + 0.4, 0.03), CREAM);
        }
        for h in [0.35, 0.8] {
            g.block(Vec3::new(x + 0.5, y + h, 0.0), Vec3::new(0.025, 0.025, SPAN), CREAM);
        }
        kids.push(kit.toy(g, Transform::from_rotation(Quat::from_rotation_y(if s > 0.0 { 0.0 } else { PI }))));
    }

    // Focos en las esquinas, palmeras, setos y banderas.
    for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let at = Vec3::new(sx * 13.9, 0.0, sz * 15.4);
        let mut g = Geo::new();
        g.tex(Tex::Metal).capsule(Vec3::ZERO, Vec3::Y * 8.2, 0.12, 0.08, CREAM);
        let face = Quat::from_rotation_y((-at.x).atan2(-at.z)) * Quat::from_rotation_x(0.5);
        g.block_q(Vec3::Y * 8.4, face, Vec3::new(0.85, 0.32, 0.08), DEEP);
        g.tex(Tex::Lamp);
        for k in 0..6 {
            g.block_q(Vec3::Y * 8.4 + face * Vec3::new((k % 3) as f32 * 0.52 - 0.52, (k / 3) as f32 * 0.28 - 0.14, 0.09), face, Vec3::new(0.21, 0.10, 0.015), hex(0xfff3cf));
        }
        kids.push(kit.toy(g, Transform::from_translation(at)));
        let palm = kit.toy(props::palm(sx * 0.25), put(sx * 12.6, -0.05, sz * 19.6, sx * sz, 1.15));
        kids.push(palm);
        for k in 0..3 {
            let x = sx * (4.0 + 2.6 * k as f32);
            kids.push(kit.toy(props::bush(hex(0x4f9e4a), k as f32 + sx), put(x, -0.05, sz * 19.3, k as f32, 0.62)));
            kids.push(kit.toy(props::flowers([hex(0xf2796b), hex(0xffd15c), hex(0xf6f1ff)][k], k as f32), put(x + 1.2, -0.05, sz * 19.1, k as f32 * 2.0, 0.7)));
        }
    }

    // Lado de la jueza: silla alta, bancos con sombrilla, neveras y bolsas.
    let mut g = Geo::new();
    g.tex(Tex::Wood);
    for (x, z) in [(-0.38f32, -0.36f32), (0.38, -0.36), (-0.38, 0.36), (0.38, 0.36)] {
        g.capsule(Vec3::new(x * 1.25, 0.0, z * 1.25), Vec3::new(x, 1.62, z), 0.045, 0.04, CREAM);
    }
    for k in 0..4 {
        g.block(Vec3::new(0.44 - 0.03 * k as f32, 0.35 + 0.36 * k as f32, 0.0), Vec3::new(0.03, 0.025, 0.40), hex(0xb98350));
    }
    g.block(Vec3::new(0.0, 1.64, 0.0), Vec3::new(0.46, 0.04, 0.44), CREAM).block(Vec3::new(-0.40, 2.05, 0.0), Vec3::new(0.035, 0.40, 0.40), hex(0x3aa79b));
    for s in [-1.0, 1.0] {
        g.block(Vec3::new(-0.05, 1.94, s * 0.42), Vec3::new(0.34, 0.03, 0.035), hex(0xb98350));
    }
    kids.push(kit.toy(g, Transform::from_translation(CHAIR)));
    for s in [-1.0f32, 1.0] {
        let at = Vec3::new(CHAIR.x - 0.9, 0.0, s * 3.6);
        kids.push(kit.toy(bench(), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(FRAC_PI_2)).with_scale(Vec3::splat(1.1))));
        let mut g = Geo::new();
        let cone = if s > 0.0 { hex(0xe8745a) } else { hex(0x3aa79b) };
        g.tex(Tex::Metal).capsule(Vec3::ZERO, Vec3::Y * 2.5, 0.03, 0.03, CREAM);
        g.tex(Tex::Cloth);
        for k in 0..12 {
            // Gajos de dos colores.
            let c = if k % 2 == 0 { cone } else { LINE };
            let a = |k: usize| k as f32 / 12.0 * std::f32::consts::TAU;
            let rim = |k: usize| Vec3::new(a(k).cos() * 1.45, 2.12, a(k).sin() * 1.45);
            for flip in [false, true] {
                let (p, q) = if flip { (rim(k), rim(k + 1)) } else { (rim(k + 1), rim(k)) };
                let n = if flip { Vec3::NEG_Y } else { Vec3::Y };
                g.fan(Vec3::Y * 2.62, &[p, q], move |_| n, c);
            }
        }
        g.tex(Tex::Leather).rounded_box(Vec3::new(0.35, 0.18, 1.25), Vec3::new(0.20, 0.18, 0.42), 0.08, cone);
        g.tex(Tex::Plain).rounded_box(Vec3::new(0.35, 0.22, -1.3), Vec3::new(0.22, 0.22, 0.30), 0.05, hex(0xe9f4f6)).rounded_box(Vec3::new(0.35, 0.45, -1.3), Vec3::new(0.23, 0.04, 0.31), 0.03, hex(0x3a86c8));
        kids.push(kit.toy(g, Transform::from_translation(at - Vec3::X * 0.75)));
    }
    kids.push(board_frame(kit, -1.0));
    kids.push(board_frame(kit, 1.0));
}

// ---------------------------------------------------------------- Marcador de la pista

/// Sitio del marcador de cada fondo, de cara a la pista.
fn board_at(end: f32) -> Transform {
    let at = Vec3::new(end * 8.4, 2.05, end * (WALL.y + 0.9));
    Transform::from_translation(at).looking_to(Vec3::new(end * 0.25, 0.0, end), Vec3::Y)
}

fn board_frame(kit: &mut Kit, end: f32) -> Entity {
    let mut g = Geo::new();
    g.tex(Tex::Wood).rounded_box(Vec3::ZERO, Vec3::new(2.0, 0.95, 0.10), 0.06, hex(0xb98350));
    g.tex(Tex::Plain).block(Vec3::Z * 0.10, Vec3::new(1.86, 0.80, 0.012), hex(0x17343c));
    g.tex(Tex::Metal);
    for s in [-1.4, 1.4] {
        g.capsule(Vec3::new(s, -2.1, 0.0), Vec3::new(s, -0.9, 0.0), 0.06, 0.06, CREAM);
    }
    kit.toy(g, board_at(end))
}

/// Cifra de un marcador: 0 los juegos; 1 y 2, los puntos.
#[derive(Component)]
pub struct Digit {
    pub team: usize,
    pub place: usize,
}

/// Cifra de siete barras, de 0,5 de alto y de cara a +Z.
pub fn digit(kit: &mut Kit, c: char) -> Handle<Mesh> {
    kit.cached_kind("cifra", c as usize, || {
        let on: &[usize] = match c {
            '0' => &[0, 1, 2, 4, 5, 6],
            '1' => &[2, 5],
            '2' => &[0, 2, 3, 4, 6],
            '3' => &[0, 2, 3, 5, 6],
            '4' => &[1, 2, 3, 5],
            '5' => &[0, 1, 3, 5, 6],
            'V' => &[1, 2, 7, 8],
            _ => &[],
        };
        let mut g = Geo::new();
        // Una malla vacía no se puede dibujar: queda un punto que no se ve.
        g.block(Vec3::NEG_Z * 0.05, Vec3::splat(0.001), hex(0x17343c));
        for k in on {
            let (x, y, w, h, tilt) = [
                (0.0, 0.25, 0.11, 0.028, 0.0f32), (-0.13, 0.13, 0.028, 0.10, 0.0), (0.13, 0.13, 0.028, 0.10, 0.0), (0.0, 0.0, 0.11, 0.028, 0.0), (-0.13, -0.13, 0.028, 0.10, 0.0), (0.13, -0.13, 0.028, 0.10, 0.0),
                (0.0, -0.25, 0.11, 0.028, 0.0), (-0.065, -0.13, 0.028, 0.14, 0.45), (0.065, -0.13, 0.028, 0.14, -0.45),
            ][*k];
            g.block_q(Vec3::new(x, y, 0.0), Quat::from_rotation_z(tilt), Vec3::new(w, h, 0.012), hex(0xffd66b));
        }
        g
    })
}

/// Las cifras de los dos marcadores, con el color de cada equipo al lado.
pub fn boards(kit: &mut Kit, colors: [[Color; 2]; 2], kids: &mut Vec<Entity>) {
    let glow = kit.mats.glow.clone();
    let blank = digit(kit, '0');
    for end in [-1.0, 1.0] {
        let at = board_at(end);
        for (team, pair) in colors.iter().enumerate() {
            let y = 0.38 - 0.76 * team as f32;
            let mut g = Geo::new();
            for (k, c) in pair.iter().enumerate() {
                g.tex(Tex::Plain).cylinder_z(Vec3::new(-1.45 + 0.42 * k as f32, y, 0.13), 0.16, 0.012, *c);
            }
            kids.push(kit.toy(g, at));
            for (place, x) in [-0.35f32, 0.72, 1.22].into_iter().enumerate() {
                let e = kit.commands.spawn((Mesh3d(blank.clone()), MeshMaterial3d(glow.clone()), at * Transform::from_xyz(x, y, 0.125).with_scale(Vec3::splat(1.15)), Digit { team, place }, NotShadowCaster)).id();
                kids.push(e);
            }
        }
    }
}

// ---------------------------------------------------------------- Lo que se mueve

/// Piezas que el juego coloca en cada fotograma.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prop {
    Ball,
    /// Sombra redonda bajo la bola, siempre a la vista.
    Shadow,
    /// Huella de los últimos botes.
    Mark(usize),
    /// Aro que se cierra sobre la bola en el momento ideal, y el de llegada.
    Ring,
    Goal,
}

pub const MARKS: usize = 4;

/// Pelota que alguien lleva en la mano izquierda.
#[derive(Component)]
pub struct InHand(pub usize);

/// Estela de la bola: 0 plana, 1 liftada, 2 cortada.
#[derive(Component)]
pub struct Streak(pub usize);

/// Recogepelotas.
#[derive(Component)]
pub struct Kid {
    pub home: Vec2,
}

fn unlit(kit: &mut Kit, name: &'static str, c: Color) -> Handle<StandardMaterial> {
    kit.material(name, c, |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, depth_bias: 60.0, ..default() })
}

pub fn ball(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let model = kit.root(Transform::from_xyz(0.0, -50.0, 0.0));
    let skin = gear::spawn(kit, gear::Piece::TennisBall, gear::Look::plain(BALL), Transform::from_scale(Vec3::splat(RADIUS / 0.033)));
    kit.adopt(model, &[skin]);
    kit.commands.entity(model).insert((Prop::Ball, crate::play::replay::Recorded));
    kids.push(model);
    for (k, c) in [hex(0xffffff), hex(0xffa23a), hex(0x4fd6ff)].into_iter().enumerate() {
        let e = gear::trail(kit, model, Vec3::ZERO, gear::Look::plain(c));
        let m = unlit(kit, "estela de tenis", c.with_alpha(0.55));
        kit.commands.entity(e).insert((Streak(k), MeshMaterial3d(m)));
        kids.push(e);
    }
    let dark = unlit(kit, "sombra de bola", Color::srgba(0.05, 0.08, 0.12, 0.45));
    let disc = kit.cached("disco de sombra", || {
        let mut g = Geo::new();
        g.disc(Vec3::ZERO, 1.0, Color::WHITE);
        g
    });
    let mark = unlit(kit, "huella de bola", Color::srgba(1.0, 0.98, 0.86, 0.85));
    let print = kit.cached("huella", || {
        let mut g = Geo::new();
        g.lathe(Vec3::ZERO, &[(1.0, 0.0), (0.62, 0.0)], 28, Color::WHITE);
        g
    });
    let hoop = kit.cached("aro de golpe", || {
        let mut g = Geo::new();
        g.surface(48, 1, true, |u, v| { let a = u * std::f32::consts::TAU; Vec3::new(a.cos(), a.sin(), 0.0) * (0.86 + 0.14 * v) }, |_, _| Color::WHITE);
        g.surface(48, 1, true, |u, v| { let a = -u * std::f32::consts::TAU; Vec3::new(a.cos(), a.sin(), 0.0) * (0.86 + 0.14 * v) }, |_, _| Color::WHITE);
        g
    });
    let goal = kit.cached("diana de golpe", || {
        let mut g = Geo::new();
        for s in [1.0f32, -1.0] {
            g.surface(40, 1, true, move |u, v| { let a = s * u * std::f32::consts::TAU; Vec3::new(a.cos(), a.sin(), 0.0) * (0.68 + 0.32 * v) }, |_, _| Color::WHITE);
        }
        g
    });
    let (soft, gold) = (unlit(kit, "aro", Color::srgba(1.0, 1.0, 1.0, 0.92)), unlit(kit, "aro", Color::srgba(1.0, 0.86, 0.10, 1.0)));
    let hidden = Transform::from_scale(Vec3::splat(1e-3));
    let mut add = |mesh: &Handle<Mesh>, m: &Handle<StandardMaterial>, p: Prop| kids.push(kit.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(m.clone()), hidden, p, NotShadowCaster)).id());
    add(&disc, &dark, Prop::Shadow);
    (0..MARKS).for_each(|k| add(&print, &mark, Prop::Mark(k)));
    add(&hoop, &soft, Prop::Ring);
    add(&goal, &gold, Prop::Goal);
}

/// Público, jueza y recogepelotas.
pub fn people(kit: &mut Kit, kids: &mut Vec<Entity>) {
    for s in [-1.0f32, 1.0] {
        for r in 0..ROWS {
            let (x, y) = row_at(r);
            let n = 21;
            for k in 0..n {
                let id = (r * n + k) * 2 + usize::from(s > 0.0);
                if dice(id + 900) > 0.88 {
                    continue;
                }
                let z = (k as f32 / (n - 1) as f32 * 2.0 - 1.0) * (SPAN - 0.7) + (dice(id) - 0.5) * 0.4;
                let e = crowd::sit(kit, Vec3::new(s * (x + 0.10), y, z), -s * FRAC_PI_2, id);
                kit.commands.entity(e).insert(crate::play::crowd::Guest(dice(id + 1700)));
                kids.push(e);
            }
        }
    }
    kids.push(crowd::sit(kit, CHAIR + Vec3::new(-0.05, 1.70, 0.0), FRAC_PI_2, 4));
    for (k, (x, z)) in [(9.3f32, 0.7f32), (8.6, 16.6), (-8.6, -16.6)].into_iter().enumerate() {
        let look = AvatarSpec { height: 1, ..AvatarSpec::guest("recogepelotas", "Recogepelotas", 3 + k * 4) };
        let to = Vec3::new(-x, 0.0, -z).normalize();
        let e = kit.avatar_playing(&look, Transform::from_xyz(x, 0.0, z).looking_to(-to, Vec3::Y), Anim::FieldReady, k as f32);
        kit.commands.entity(e).insert(Kid { home: Vec2::new(x, z) });
        kids.push(e);
    }
}

/// De noche, los focos alumbran de verdad.
pub fn lights(kit: &mut Kit, day: Daytime, kids: &mut Vec<Entity>) {
    if day == Daytime::Night {
        for (x, z) in [(-9.0, -9.0), (9.0, 9.0), (9.0, -9.0), (-9.0, 9.0)] {
            kids.push(fx::lamp(kit, Vec3::new(x, 8.6, z), hex(0xfff0d0), 1_700_000.0, 26.0));
        }
    }
}

/// Aro de color a los pies de un jugador, colgado de él.
pub fn halo(kit: &mut Kit, avatar: Entity, i: usize) {
    let c = crate::state::PLAYER_COLORS[i];
    let m = unlit(kit, "aro de jugador", c.with_alpha(0.75));
    let mesh = kit.cached("aro de jugador", || {
        let mut g = Geo::new();
        g.lathe(Vec3::ZERO, &[(1.0, 0.0), (0.80, 0.0)], 36, Color::WHITE);
        g
    });
    let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_xyz(0.0, 0.012, 0.0).with_scale(Vec3::new(0.55, 1.0, 0.55)), NotShadowCaster)).id();
    kit.commands.entity(avatar).add_child(e);
}

/// Foto de la tarjeta: un remate con la bola saliendo hacia quien mira.
pub fn poster(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    kids.push(kit.toy(floor(), Transform::IDENTITY));
    net(kit, kids);
    let who = crate::booth::cast(0);
    // Una derecha recién pegada: la raqueta a un lado, la cara a la vista y la bola que se viene encima.
    let e = kit.avatar_playing(&who, Transform::from_xyz(0.62, 0.0, 3.6).with_rotation(Quat::from_rotation_y(-0.10)), Anim::TennisReady, 0.3);
    gear::hold(kit, e, gear::RIGHT, gear::Piece::Racket, gear::Look::plain(hex(0xe8745a)));
    kit.commands.queue(move |world: &mut World| {
        if let Some(mut a) = world.get_mut::<crate::avatar::AvatarAnim>(e) {
            a.scrub(crate::avatar::Action::Forehand, 0.52);
        }
    });
    kids.push(e);
    let (hit, to) = (Vec3::new(-0.28, 1.0, 4.2), Vec3::new(-0.95, 1.62, 5.9));
    // Estela como la del juego, que se ensancha hacia quien mira.
    let path: Vec<Vec3> = (0..=16).map(|k| { let t = k as f32 / 16.0; hit.lerp(to, t) + Vec3::Y * 0.5 * t * (1.0 - t) }).collect();
    let mut g = Geo::new();
    g.tex(Tex::Plain).tube_tapered(&path, |t| 0.01 + 0.13 * t, Color::WHITE);
    let streak = unlit(kit, "estela", Color::srgba(1.0, 1.0, 1.0, 0.45));
    kids.push(kit.geo(g, &streak, Transform::IDENTITY));
    let glow = kit.mats.glow.clone();
    kids.push(gear::spawn(kit, gear::Piece::TennisBall, gear::Look::plain(BALL), Transform::from_translation(to).with_scale(Vec3::splat(3.6)).with_rotation(Quat::from_rotation_z(0.7))));
    let mut g = Geo::new();
    g.tex(Tex::Plain).block(Vec3::new(0.0, 0.9, -30.0), Vec3::new(60.0, 1.6, 0.2), hex(0x3fb6cf));
    kids.push(kit.geo(g, &glow, Transform::IDENTITY));
    // Playa, valla del fondo y palmeras.
    let mut g = Geo::new();
    g.tex(Tex::Sand).block(Vec3::new(0.0, -0.06, -24.0), Vec3::new(40.0, 0.05, 8.0), hex(0xf6e2b4));
    g.tex(Tex::Cloth).block(Vec3::new(0.0, 0.55, -15.5), Vec3::new(16.0, 0.55, 0.06), DEEP);
    g.tex(Tex::Wood).block(Vec3::new(0.0, 1.12, -15.5), Vec3::new(16.0, 0.06, 0.12), CREAM);
    kids.push(kit.toy(g, Transform::IDENTITY));
    for (k, x) in [-8.6f32, -5.0, 5.4, 9.2].into_iter().enumerate() {
        kids.push(kit.toy(props::palm(x.signum() * 0.35), put(x, 0.0, -17.5 - (k % 2) as f32 * 2.0, k as f32, 1.35)));
    }
    for (k, (x, y)) in [(-7.5f32, 7.2f32), (2.5, 8.4), (10.0, 6.6)].into_iter().enumerate() {
        kids.push(kit.toy(props::cloud(k), put(x * 1.5, y, -28.0, 0.0, 1.6)));
    }
    (Vec3::new(-0.45, 1.40, 8.5), Vec3::new(-0.05, 1.18, 0.0), 0.60, hex(0x9adcf0))
}
