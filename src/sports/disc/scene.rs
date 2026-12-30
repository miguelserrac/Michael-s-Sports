//! Lo que se ve: el prado de Kiko con su caseta y su charco, las dieciocho cestas del golf con
//! disco, la diana que se mueve y las maquetas de las tarjetas.

use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::flight::CHAINS;
use super::rules::{BALLOON, ZONES};
use crate::avatar::{Action, Anim, AvatarAnim, AvatarSpec, dog};
use crate::booth::View;
use crate::catalog::{ActivityId, Sport};
use crate::decor;
use crate::gear;
use crate::geo::*;
use crate::island;
use crate::kit::Kit;
use crate::props;
use crate::sports::golf::course::Field;
use crate::sports::golf::physics::{Lie, Tree, Turf};
use crate::sports::golf::poster::meadow;
use crate::sports::golf::scene::{CLOTH, Frame, Only};
use crate::textures::{Painter, Tex};

/// Charco en el que a Kiko le encanta meterse: centro y radio.
pub const PUDDLE: (Vec3, f32) = (Vec3::new(-8.5, 0.0, -13.0), 2.0);

/// El prado, en coordenadas de su sede.
pub struct Meadow(pub Frame);

impl Turf for Meadow {
    fn height(&self, p: Vec2) -> f32 {
        let q = self.0.island(Vec3::new(p.x, 0.0, p.y));
        self.0.world(q.with_y(island::height(q.x, q.z))).y
    }

    fn normal(&self, p: Vec2) -> Vec3 {
        let q = self.0.island(Vec3::new(p.x, 0.0, p.y));
        self.0.way(island::normal(q.x, q.z))
    }

    fn lie(&self, _p: Vec2) -> Lie {
        Lie::Fairway
    }

    fn cup(&self) -> Option<Vec3> {
        None
    }

    fn trees(&self) -> &[Tree] {
        &[]
    }
}

/// Una cesta: poste, bandeja, cadenas y aro de arriba con su banderola. Pie en el origen.
fn basket(c: Color) -> (Geo, Geo) {
    let steel = hex(0xdfe6ea);
    let (mut g, mut m) = (Geo::new(), Geo::new());
    let (lo, hi, r) = CHAINS;
    g.tex(Tex::Concrete).cylinder(Vec3::Y * 0.03, 0.30, 0.10, 0.02, hex(0xe6ddcb));
    m.cylinder(Vec3::ZERO, 0.032, 2.0, 0.01, steel);
    // Bandeja de varillas.
    for y in [lo - 0.18, lo - 0.02] {
        m.torus(Vec3::Y * y, r + 0.02, 0.016, steel);
    }
    for k in 0..18 {
        let d = Vec3::new((k as f32 / 18.0 * TAU).cos(), 0.0, (k as f32 / 18.0 * TAU).sin());
        m.capsule(d * (r + 0.02) + Vec3::Y * (lo - 0.18), d * (r + 0.02) + Vec3::Y * (lo - 0.02), 0.006, 0.006, steel);
        m.capsule(d * 0.03 + Vec3::Y * (lo - 0.18), d * (r + 0.02) + Vec3::Y * (lo - 0.18), 0.006, 0.006, steel);
    }
    // Banda de arriba, del color del tramo.
    g.tex(Tex::Plain).lathe(Vec3::Y * hi, &[(r - 0.02, 0.0), (r + 0.03, 0.01), (r + 0.03, 0.15), (r - 0.02, 0.16), (0.0, 0.17)], 30, c);
    // Dos coronas de cadenas, que caen hacia el poste.
    for (n, out) in [(12, r - 0.04), (6, r * 0.55)] {
        for k in 0..n {
            let a = k as f32 / n as f32 * TAU + out;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            for j in 0..13 {
                let t = j as f32 / 12.0;
                let p = d * (out + (0.07 - out) * t * t) + Vec3::Y * (hi - (hi - lo - 0.10) * t);
                m.ellipsoid_res(p, Vec3::new(0.014, 0.032, 0.014), hex(0xf4f7f9), 6, 5);
            }
        }
    }
    // Banderola.
    g.tex(Tex::Plain).capsule(Vec3::Y * 2.0, Vec3::Y * 3.0, 0.014, 0.012, hex(0xffffff)).ball(Vec3::Y * 3.02, 0.035, hex(0xf2b632));
    for s in [1.0f32, -1.0] {
        g.surface(8, 1, false, |u, v| {
            let u = if s > 0.0 { u } else { 1.0 - u };
            Vec3::new(0.02 + 0.62 * u, 2.96 - 0.10 * u - 0.38 * v * (1.0 - 0.85 * u), 0.05 * (u * 6.0).sin() * u)
        }, |_, _| c);
    }
    (g, m)
}

/// Lo fijo del disco: el prado de Kiko y las cestas del campo.
pub fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let f = Frame::of(Sport::Disc);
    let floor = Meadow(f);
    let on = |x: f32, z: f32| Vec3::new(x, floor.height(Vec2::new(x, z)), z);
    let mut g = Geo::new();
    // Alfombrilla de lanzar.
    g.tex(Tex::Cloth).rounded_box(on(0.0, 0.1) + Vec3::Y * 0.015, Vec3::new(1.0, 0.02, 0.8), 0.02, hex(0x2f9aa8));
    g.tex(Tex::Plain).rounded_box(on(0.0, -0.62) + Vec3::Y * 0.03, Vec3::new(1.0, 0.012, 0.05), 0.01, hex(0xffffff));
    // Vallas bajas a los lados, con banderines.
    for s in [-1.0f32, 1.0] {
        for k in 0..7 {
            let (a, b) = (on(s * 15.5, 2.0 - 6.0 * k as f32), on(s * 15.5, 2.0 - 6.0 * (k + 1) as f32));
            decor::fence(&mut g, a, b, 0.85, hex(0xfff3dc));
            if k % 2 == 0 {
                g.append(&decor::flag([hex(0xff7d5a), hex(0xffc42e), hex(0x2bb8c4)][(k / 2) % 3], 3.2), Transform::from_translation(a));
            }
        }
        for k in 0..12 {
            let c = [hex(0xff7da6), hex(0xffd23f), hex(0xffffff), hex(0xc79bff)][k % 4];
            g.append(&props::flowers(c, k as f32 * 1.3), Transform::from_translation(on(s * (14.4 + 0.5 * (k % 3) as f32), 1.0 - 3.4 * k as f32)).with_scale(Vec3::splat(1.8)));
        }
    }
    // Caseta de Kiko, con su cuenco.
    let home = Transform::from_translation(on(5.4, -1.2)).with_rotation(Quat::from_rotation_y(-0.75));
    let mut h = Geo::new();
    h.tex(Tex::Wood).rounded_box(Vec3::Y * 0.55, Vec3::new(0.70, 0.55, 0.85), 0.04, hex(0xffe2b0));
    for s in [-1.0f32, 1.0] {
        h.tex(Tex::Wood).rounded_box_q(Vec3::new(s * 0.42, 1.32, 0.0), Quat::from_rotation_z(-s * 0.72), Vec3::new(0.64, 0.05, 1.02), 0.03, hex(0xff7d5a));
    }
    h.tex(Tex::Wood).prism(&[Vec2::new(-0.70, 1.08), Vec2::new(0.70, 1.08), Vec2::new(0.0, 1.66)], 1.66, Transform::IDENTITY, hex(0xffe2b0));
    // Puerta oscura en arco.
    let arch: Vec<Vec3> = (0..=16).map(|k| { let a = k as f32 / 16.0 * PI; Vec3::new(0.34 * a.cos(), 0.52 + 0.34 * a.sin(), 0.858) }).chain([Vec3::new(-0.34, 0.04, 0.858), Vec3::new(0.34, 0.04, 0.858), Vec3::new(0.34, 0.52, 0.858)]).collect();
    h.tex(Tex::Plain).fan(Vec3::new(0.0, 0.45, 0.858), &arch, |_| Vec3::Z, hex(0x4a3226));
    h.tex(Tex::Plain).lathe(Vec3::new(1.15, 0.0, 0.75), &[(0.22, 0.0), (0.19, 0.12), (0.15, 0.12), (0.13, 0.05), (0.0, 0.05)], 22, hex(0x2bb8c4));
    g.append(&h, home);
    let sign = kit.surface("cartel de kiko", 0, || {
        let mut p = Painter::sized(256, Vec2::new(1.0, 1.0), hex(0x2bb8c4));
        p.rect(Vec2::ZERO, Vec2::splat(0.90), 0.2, hex(0xfff6df)).text("KIKO", Vec2::ZERO, 0.0, 0.62, hex(0xe0653f));
        p.image()
    });
    let mut q = Geo::new();
    q.tex(Tex::Own).fan(Vec3::ZERO, &[Vec3::new(0.36, -0.16, 0.0), Vec3::new(0.36, 0.16, 0.0), Vec3::new(-0.36, 0.16, 0.0), Vec3::new(-0.36, -0.16, 0.0), Vec3::new(0.36, -0.16, 0.0)], |_| Vec3::Z, Color::WHITE);
    q.map_uv(|p| Vec2::new(p.x / 0.72 + 0.5, 0.5 - p.y / 0.32));
    kids.push(kit.geo(q, &sign, home * Transform::from_xyz(0.0, 1.10, 0.90)));
    // El charco.
    let (c, r) = PUDDLE;
    let c = on(c.x, c.z);
    let mut w = Geo::new();
    w.tex(Tex::Plain).surface(40, 8, true, |u, v| {
        let a = -u * TAU;
        let r = r * (1.0 + 0.10 * (a * 3.0).sin() + 0.06 * (a * 5.0 + 1.0).cos()) * (1.0 - v).max(1e-3);
        Vec3::new(a.cos() * r, 0.0, a.sin() * r)
    }, |p, _| mix(hex(0x49a9c9), hex(0x9fdcec), (p.length() / r).powi(3).min(1.0)));
    let shine = kit.material("agua del estanque", Color::WHITE, |c| StandardMaterial { base_color: c, perceptual_roughness: 0.16, reflectance: 0.45, ..default() });
    let e = kit.geo(w, &shine, Transform::from_translation(c + Vec3::Y * 0.035).with_rotation(Quat::from_rotation_arc(Vec3::Y, floor.normal(c.xz()))));
    kit.commands.entity(e).insert(NotShadowCaster);
    kids.push(e);
    for k in 0..13 {
        let a = k as f32 / 13.0 * TAU;
        let p = c + Vec3::new(a.cos(), 0.0, a.sin()) * r * 1.06;
        g.append(&props::rock(hex(0xcfc6b5), k as f32), Transform::from_translation(on(p.x, p.z) - Vec3::Y * 0.05).with_scale(Vec3::splat(0.22 + 0.16 * decor::dice(k + 5))));
    }
    // Las cestas y las salidas del golf con disco.
    for k in 0..18 {
        let field = Field::basket(k);
        let place = |p: Vec3| f.place(Transform::from_translation(p).with_rotation(Quat::from_rotation_y(k as f32)));
        let paint = kit.mats.satin.clone();
        let (toy, metal) = (kit.cached_kind("cesta", k / 3, || basket(CLOTH[k / 3]).0), kit.cached_kind("cesta de acero", k / 3, || basket(CLOTH[k / 3]).1));
        let t = place(field.cup);
        kids.push(kit.commands.spawn((Mesh3d(toy), MeshMaterial3d(kit.mats.toy.clone()), t, Only(ActivityId::DiscGolf))).id());
        kids.push(kit.commands.spawn((Mesh3d(metal), MeshMaterial3d(paint), t, Only(ActivityId::DiscGolf))).id());
        // Baldosa de salida, apuntando a la cesta.
        let d = (field.cup - field.tee).with_y(0.0);
        let lie = Quat::from_rotation_arc(Vec3::Y, field.normal(field.tee.xz())) * Quat::from_rotation_y(d.x.atan2(d.z));
        g.tex(Tex::Concrete).append(Geo::new().tex(Tex::Concrete).rounded_box(Vec3::new(0.0, 0.005, -0.1), Vec3::new(0.75, 0.04, 1.3), 0.03, hex(0xe9dfca)).tex(Tex::Plain).rounded_box(Vec3::new(0.0, 0.03, 1.1), Vec3::new(0.75, 0.02, 0.05), 0.01, CLOTH[k / 3]), f.place(Transform::from_translation(field.tee).with_rotation(lie)));
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
}

/// La diana del suelo, con su globo alto para verla de lejos. `gold`, la que vale doble.
pub fn target(kit: &mut Kit, gold: bool) -> Entity {
    let kind = gold as usize;
    let mesh = kit.cached_kind("diana de kiko", kind, || {
        let mut g = Geo::new();
        let paint = if gold { [hex(0xffffff), hex(0xffd23f), hex(0xffffff), hex(0xffb300)] } else { [hex(0xffffff), hex(0x35b8d6), hex(0xffffff), hex(0xff5f4a)] };
        let edge = [ZONES[3].0, ZONES[2].0, ZONES[1].0, ZONES[0].0];
        g.tex(Tex::Plain);
        for k in 0..4 {
            let inner = edge.get(k + 1).copied().unwrap_or(0.0);
            // Anillos rayados: se ven mejor de canto que un disco liso.
            let n = 40;
            for i in 0..n {
                if k < 3 && i % 2 == 1 && k != 1 { continue }
                let (a, b) = (i as f32 / n as f32 * TAU, (i + 1) as f32 / n as f32 * TAU);
                let p = |a: f32, r: f32| Vec3::new(a.cos() * r, 0.05 + 0.006 * k as f32, a.sin() * r);
                g.fan(p((a + b) / 2.0, (inner + edge[k]) / 2.0), &[p(b, inner), p(b, edge[k]), p(a, edge[k]), p(a, inner), p(b, inner)], |_| Vec3::Y, paint[k]);
            }
        }
        g
    });
    let paint = kit.material("diana del prado", Color::WHITE.with_alpha(0.86), |c| StandardMaterial { base_color: c, alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.95, cull_mode: None, ..default() });
    let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(paint), Transform::IDENTITY, NotShadowCaster)).id();
    let mut g = Geo::new();
    let c = if gold { hex(0xffc42e) } else { hex(0xff5f4a) };
    g.append(&decor::balloon(c), Transform::from_xyz(0.0, 5.2, 0.0).with_scale(Vec3::splat(0.62)));
    g.tex(Tex::Plain).capsule(Vec3::Y * 0.05, Vec3::Y * 5.2, 0.010, 0.010, hex(0xffffff));
    let b = kit.toy(g, Transform::IDENTITY);
    kit.commands.entity(e).add_child(b);
    e
}

/// Hace que un disco luzca de noche: un aro y una cara de luz, colgados de él.
pub fn shine(kit: &mut Kit, disc: Entity, color: Color) {
    let glow = kit.mats.glow.clone();
    let c = lighten(color, 0.35);
    let kind = u32::from_le_bytes(c.to_srgba().to_u8_array()) as usize;
    let mesh = kit.cached_kind("disco de luz", kind, || {
        let r = DISC;
        let mut g = Geo::new();
        g.tex(Tex::Plain).torus(Vec3::Y * 0.004, r, 0.017, Color::WHITE);
        g.lathe(Vec3::Y * 0.004, &[(r * 0.98, 0.0), (r * 0.80, 0.022), (0.0, 0.028)], 36, c);
        g.lathe(Vec3::Y * -0.004, &[(0.0, -0.012), (r * 0.98, -0.008)], 36, c);
        g
    });
    let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(glow), Transform::IDENTITY, NotShadowCaster, island::Shown(island::When::Night))).id();
    kit.commands.entity(disc).add_child(e);
}

/// Radio del disco de `gear`.
const DISC: f32 = 0.137;

/// Guirnalda de bombillas de colores que cuelga entre `posts`. Solo sale de noche.
pub fn garland(kit: &mut Kit, posts: &[Vec3]) -> Entity {
    let mut g = Geo::new();
    g.tex(Tex::Plain);
    for (k, w) in posts.windows(2).enumerate() {
        let at = |t: f32| w[0].lerp(w[1], t) - Vec3::Y * 1.1 * 4.0 * t * (1.0 - t);
        g.tube(&(0..=16).map(|i| at(i as f32 / 16.0)).collect::<Vec<_>>(), 0.012, hex(0x4a5a78));
        for i in 1..12 {
            let c = [hex(0xffe39a), hex(0xff9d86), hex(0x9fe8ff), hex(0xffd0ec)][(i + k) % 4];
            g.ball(at(i as f32 / 12.0) - Vec3::Y * 0.10, 0.10, c);
        }
    }
    let glow = kit.mats.glow.clone();
    let e = kit.geo(g, &glow, Transform::IDENTITY);
    kit.commands.entity(e).insert((NotShadowCaster, island::Shown(island::When::Night)));
    e
}

pub fn balloon(kit: &mut Kit, k: usize) -> Entity {
    let c = [hex(0xffc42e), hex(0x8b6cf0), hex(0x36c98a), hex(0xff7fb5)][k % 4];
    let mesh = kit.cached_kind("globo del prado", k % 4, || {
        let mut g = Geo::new();
        g.append(&decor::balloon(c), Transform::from_xyz(0.0, -BALLOON, 0.0).with_scale(Vec3::splat(BALLOON * 0.95)));
        g.tex(Tex::Plain).capsule(Vec3::Y * -4.0, Vec3::Y * -BALLOON, 0.006, 0.006, hex(0xffffff));
        g
    });
    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(kit.mats.toy.clone()), crate::sports::golf::scene::hidden())).id()
}

/// Kiko en el aire con el disco casi en la boca, y quien lo ha lanzado detrás.
pub fn poster_kiko(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    let mut g = Geo::new();
    meadow(&mut g);
    g.tex(Tex::Plain);
    for (r, c) in [(1.9, hex(0xffffff)), (1.45, hex(0x35b8d6)), (0.95, hex(0xffffff)), (0.5, hex(0xff5f4a))] {
        g.cylinder(Vec3::new(0.95, -0.04 + 0.01 * (2.0 - r), 1.0), r, 0.02, 0.005, c);
    }
    kids.push(kit.toy(g, Transform::IDENTITY));
    let look = gear::Look::plain(hex(0xff7a2e));
    let kiko = dog::spawn(kit, Transform::from_xyz(1.05, 0.62, 1.2).with_rotation(Quat::from_rotation_y(-1.05) * Quat::from_rotation_x(-0.10)).with_scale(Vec3::splat(1.35)));
    let disc = Vec3::new(0.05, 1.82, 1.85);
    kit.commands.queue(move |w: &mut World| {
        if let Some(mut d) = w.get_mut::<dog::Dog>(kiko) {
            (d.leap, d.open, d.joy, d.look) = (Some(0.48), 1.0, 1.0, None);
        }
    });
    kids.push(kiko);
    kids.push(gear::spawn(kit, gear::Piece::Disc, look, Transform::from_translation(disc).with_rotation(Quat::from_rotation_z(0.22) * Quat::from_rotation_x(0.3)).with_scale(Vec3::splat(1.7))));
    let e = kit.avatar_playing(&AvatarSpec::guest("disco", "Teo Boomerang", 2), Transform::from_xyz(-1.55, 0.0, -0.9).with_rotation(Quat::from_rotation_y(0.55)), Anim::Cheer, 0.4);
    gear::suit_up(kit, e, Sport::Disc, look);
    kids.push(e);
    (Vec3::new(0.0, 1.35, 6.0), Vec3::new(0.0, 1.12, 0.0), 0.56, hex(0xbfe9ff))
}

/// Un disco camino de las cadenas.
pub fn poster_golf(kit: &mut Kit, kids: &mut Vec<Entity>) -> View {
    let mut g = Geo::new();
    meadow(&mut g);
    let (b, m) = basket(hex(0x9a6bea));
    let at = Transform::from_xyz(1.45, -0.03, 0.9).with_scale(Vec3::splat(1.12)).with_rotation(Quat::from_rotation_y(0.3));
    g.append(&b, at);
    kids.push(kit.toy(g, Transform::IDENTITY));
    let metal = kit.mats.satin.clone();
    kids.push(kit.geo(m, &metal, at));
    let look = gear::Look::plain(hex(0xffc42e));
    let e = kit.avatar_playing(&AvatarSpec::guest("disco", "Teo Boomerang", 2), Transform::from_xyz(-1.55, 0.0, 0.2).with_rotation(Quat::from_rotation_y(1.05)), Anim::DiscReady, 0.3);
    let mut anim = AvatarAnim::new(Anim::DiscReady, 0.3);
    anim.eyes = Some(true);
    anim.wind(Action::DiscThrow, 1.0);
    kit.commands.entity(e).insert(anim);
    gear::hold(kit, e, gear::RIGHT, gear::Piece::Disc, look);
    gear::suit_up(kit, e, Sport::Disc, look);
    kids.push(e);
    let fly = Transform::from_xyz(0.42, 1.62, 1.5).with_rotation(Quat::from_rotation_z(-0.18) * Quat::from_rotation_x(0.25)).with_scale(Vec3::splat(1.6));
    kids.push(gear::spawn(kit, gear::Piece::Disc, gear::Look::plain(hex(0xff5a4d)), fly));
    (Vec3::new(0.0, 1.45, 6.0), Vec3::new(0.0, 1.25, 0.0), 0.56, hex(0xe3d4ff))
}
