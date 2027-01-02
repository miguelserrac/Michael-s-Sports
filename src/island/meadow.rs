//! El suelo vivo: hierba, flores, helechos, hojarasca, setas y piedras. No se plantan en toda la isla,
//! que serían decenas de miles: se reparten en casillas alrededor de cada cámara y siempre salen las
//! mismas en el mismo sitio. Crecen desde el suelo al acercarse, así que nada aparece de golpe.

use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;

use super::flora::{dice, free, tag, verge};
use super::quality::{Quality, crowded};
use super::relief::{height, noise, normal, soil};
use super::shrubs::{self, Patch};
use super::zones::{Zone, zone};
use super::{Ground, Isle};
use crate::kit::Kit;
use crate::pulse::Picture;
use crate::surface::Surface;

/// Lado de una casilla: cada una lleva una mata como mucho.
const CELL: f32 = 3.1;

/// Hasta dónde llega, según la calidad y las vistas que haya.
fn reach(q: Quality, views: usize) -> f32 {
    [19.0, 33.0, 46.0][q as usize] * if crowded(views) { 0.4 } else if views > 1 { 0.65 } else { 1.0 }
}

/// Parte de las casillas que se llenan.
fn cover(q: Quality) -> f32 {
    [0.55, 0.90, 1.0][q as usize]
}

#[derive(Resource)]
struct Carpet {
    meshes: HashMap<(Patch, usize), Handle<Mesh>>,
    leaf: Handle<Surface>,
    /// Lo que hay en cada casilla cercana; vacía también cuenta, para no volver a pensarla.
    cells: HashMap<IVec2, Option<Entity>>,
    /// Con qué se repartió: las casillas de las cámaras, el alcance y lo lleno.
    last: (Vec<IVec2>, f32, f32),
}

/// Qué mata toca en una casilla, dónde y con qué tono.
fn sprout(cell: IVec2) -> Option<(Patch, usize, Transform, Vec2)> {
    let c = cell.as_vec2() * CELL;
    let p = c + Vec2::new(dice(c * 7.0, 701), dice(c * 7.0, 702)) * CELL * 0.7;
    let roll = |seed: u32| dice(p * 5.0, seed);
    let y = height(p.x, p.y);
    if !(1.0..168.0).contains(&y) { return None }
    let n = normal(p.x, p.y);
    if n.y < 0.74 { return None }
    let s = soil(p.x, p.y);
    if s.mown > 0.1 || s.trod > 0.1 { return None }
    let z = zone(p);
    let (shady, r) = (s.shade > 0.38, roll(703));
    let patch = |list: &[(Patch, f32)]| {
        let mut left = r;
        list.iter().find(|(_, w)| { left -= w; left <= 0.0 }).map(|l| l.0)
    };
    use Patch::*;
    let kind = if s.sand > 0.35 {
        if y < 1.9 || noise(p, 24.0, 711) < 0.02 { return None }
        patch(&[(Dune, 0.42)])
    } else {
        match z {
            Zone::Jungle => patch(&[(Jungle, 0.38), (Ferns, 0.28), (Litter, 0.16), (Grass, 0.18)]),
            Zone::Pines if shady => patch(&[(Cones, 0.52), (Ferns, 0.18), (Grass, 0.16)]),
            Zone::Pines => patch(&[(Grass, 0.48), (Meadow, 0.22), (Cones, 0.18), (Dry, 0.12)]),
            Zone::Volcano => patch(&[(Cinder, 0.50), (Dry, 0.20)]),
            Zone::Ruins => patch(&[(Dry, 0.46), (Meadow, 0.24), (Grass, 0.18)]),
            Zone::Terraces => patch(&[(Meadow, 0.52), (Grass, 0.44)]),
            Zone::Town => patch(&[(Meadow, 0.42), (Grass, 0.46)]),
            Zone::Beach => patch(&[(Grass, 0.42), (Dune, 0.30), (Dry, 0.1)]),
            Zone::Mangrove => patch(&[(Grass, 0.40), (Ferns, 0.25)]),
            _ if shady => patch(&[(Litter, 0.38), (Ferns, 0.28), (Grass, 0.22)]),
            _ => patch(&[(Grass, 0.58), (Meadow, 0.38)]),
        }
    }?;
    if verge(p) < 1.9 || !free(p, 1.5) { return None }
    // Delante de las salidas del golf, a ras; en el resto de las terrazas, baja: ahí se busca la bola.
    let low = if z == Zone::Terraces { if super::links::view(p) { 0.35 } else { 0.62 } } else { 1.0 };
    let form = match kind {
        // Las flores van por corros de un color.
        Meadow => ((noise(p, 75.0, 712) * 1.2 + 0.5) * 5.0 + roll(704) * 0.9).clamp(0.0, 4.9) as usize,
        _ => (roll(704) * kind.forms() as f32) as usize % kind.forms(),
    };
    let size = 0.85 + 0.4 * roll(705);
    let at = Transform {
        translation: Vec3::new(p.x, y - 0.02, p.y),
        rotation: Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(roll(706) * std::f32::consts::TAU),
        scale: Vec3::new(size, size * low * (0.8 + 0.5 * roll(707)), size),
    };
    let tone = Vec2::new(noise(p, 30.0, 713) * 1.2 + (roll(708) - 0.5) * 0.6, noise(p, 40.0, 714) * 0.9 + (roll(709) - 0.5) * 0.5 - 0.25 * s.shade);
    Some((kind, form, at, tone))
}

fn stock(mut kit: Kit) {
    let meshes = Patch::ALL.into_iter().flat_map(|k| (0..k.forms()).map(move |f| (k, f))).map(|(k, f)| ((k, f), kit.meshes.add(shrubs::patch(k, f).build()))).collect();
    let leaf = kit.mats.leaf.clone();
    kit.commands.insert_resource(Carpet { meshes, leaf, cells: default(), last: default() });
}

/// Todas las cámaras que miran la isla, en sus casillas. Desde lo alto no se ve una brizna.
fn grow(mut commands: Commands, mut carpet: ResMut<Carpet>, ground: Res<Ground>, picture: Res<Picture>, isle: Single<(Entity, &Visibility), With<Isle>>, cameras: Query<(&Camera, &Transform), (With<Camera3d>, Without<ChildOf>)>) {
    if *isle.1 == Visibility::Hidden { return }
    let (far, full) = (reach(picture.quality, picture.views), cover(picture.quality));
    let mut eyes: Vec<IVec2> = cameras.iter().filter(|(c, t)| c.is_active && c.order >= 0 && t.translation.y > -450.0).filter_map(|(_, t)| {
        let p = ground.to_island(t.translation);
        (p.y - height(p.x, p.z) < 11.0).then(|| (p.xz() / CELL).floor().as_ivec2())
    }).collect();
    eyes.sort_by_key(|c| (c.x, c.y));
    eyes.dedup();
    let now = (eyes, far, full);
    if now == carpet.last { return }
    if (now.1, now.2) != (carpet.last.1, carpet.last.2) {
        for (_, e) in carpet.cells.drain() { if let Some(e) = e { commands.entity(e).try_despawn(); } }
    }
    let n = (far / CELL).ceil() as i32;
    let wanted: HashSet<IVec2> = now.0.iter().flat_map(|c| (-n..=n).flat_map(move |x| (-n..=n).map(move |y| IVec2::new(x, y))).filter(move |d| d.length_squared() <= n * n).map(move |d| *c + d)).collect();
    let Carpet { meshes, leaf, cells, .. } = &mut *carpet;
    cells.retain(|c, e| {
        let keep = wanted.contains(c);
        if let Some(e) = e.filter(|_| !keep) { commands.entity(e).try_despawn(); }
        keep
    });
    let range = VisibilityRange { start_margin: 0.0..0.0, end_margin: far * 0.62..far * 0.97, use_aabb: false };
    for c in wanted {
        cells.entry(c).or_insert_with(|| {
            if dice(c.as_vec2() * 3.0, 700) > full { return None }
            let (kind, form, at, tone) = sprout(c)?;
            let flex = if matches!(kind, Patch::Litter | Patch::Cones | Patch::Cinder) { 0.1 } else { 0.8 };
            Some(commands.spawn((Mesh3d(meshes[&(kind, form)].clone()), MeshMaterial3d(leaf.clone()), at, range.clone(), tag(true, flex, tone), NotShadowCaster, ChildOf(isle.0))).id())
        });
    }
    carpet.last = now;
}

pub fn plugin(app: &mut App) {
    let drawn = resource_exists::<bevy::render::renderer::RenderDevice>;
    app.add_systems(PostStartup, stock.run_if(drawn))
        .add_systems(PostUpdate, grow.before(TransformSystems::Propagate).run_if(resource_exists::<Carpet>));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ni en las calles, ni en las pistas, ni en la calzada, ni en el agua; y siempre igual.
    #[test]
    fn the_carpet_stays_off_paths_and_courts() {
        let mut kinds: HashMap<Patch, usize> = default();
        for x in -60..60 {
            for z in -60..60 {
                let c = IVec2::new(x, z) * 4;
                let Some((kind, form, at, tone)) = sprout(c) else { continue };
                assert_eq!(sprout(c), Some((kind, form, at, tone)));
                *kinds.entry(kind).or_default() += 1;
                let p = at.translation;
                assert!(form < kind.forms() && p.y > 0.9, "{kind:?} en {p}");
                assert!(verge(p.xz()) > 1.5 && soil(p.x, p.z).trod < 0.13 && soil(p.x, p.z).mown < 0.13, "{kind:?} en {p}");
            }
        }
        println!("{kinds:?}");
        assert!(Patch::ALL.iter().all(|k| kinds.contains_key(k)), "{kinds:?}");
    }
}
