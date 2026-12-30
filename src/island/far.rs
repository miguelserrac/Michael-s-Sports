//! De lejos, menos: las mallas grandes de las sedes y del pueblo se dibujan desde media isla con un
//! puñado de polígonos, y lo menudo ni se dibuja. Se hace solo, al arrancar, con todo lo que haya
//! puesto cada deporte en su `SportDef::venue`; quien quiera otra cosa le pone su `VisibilityRange`.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;

use super::Isle;
use crate::kit::Mats;
use crate::surface::Surface;

/// Con menos triángulos no compensa.
const HEAVY: usize = 3000;
/// Versiones de lejos: a cuántos metros de su borde entran y lo gruesas que son.
const STEPS: [(f32, f32); 2] = [(95.0, 0.24), (300.0, 0.9)];
/// Radios de distancia a los que algo suelto ya no pasa de unos pocos puntos.
const SPECK: f32 = 550.0;

/// Datos de una malla de `Geo`.
struct Raw<'a> {
    pos: &'a [[f32; 3]],
    nor: &'a [[f32; 3]],
    uv: &'a [[f32; 2]],
    grain: &'a [[f32; 2]],
    col: &'a [[f32; 4]],
    idx: &'a [u32],
}

fn raw(m: &Mesh) -> Option<Raw<'_>> {
    use VertexAttributeValues::*;
    let Some(Float32x3(pos)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { return None };
    let Some(Float32x3(nor)) = m.attribute(Mesh::ATTRIBUTE_NORMAL) else { return None };
    let Some(Float32x2(uv)) = m.attribute(Mesh::ATTRIBUTE_UV_0) else { return None };
    let Some(Float32x2(grain)) = m.attribute(Mesh::ATTRIBUTE_UV_1) else { return None };
    let Some(Float32x4(col)) = m.attribute(Mesh::ATTRIBUTE_COLOR) else { return None };
    let Some(Indices::U32(idx)) = m.indices() else { return None };
    Some(Raw { pos, nor, uv, grain, col, idx })
}

/// Junta los vértices que caen en la misma casilla de `cell` metros y miran hacia el mismo lado, y
/// tira los triángulos que se quedan en nada.
fn coarse(m: &Raw, cell: f32) -> Mesh {
    let place = |i: usize| (Vec3::from(m.pos[i]) / cell).floor().as_ivec3();
    let mut ids: HashMap<(IVec3, IVec3, i32), u32> = default();
    let mut sums: Vec<(Vec3, Vec3, Vec2, Vec2, Vec4, f32)> = vec![];
    let of: Vec<u32> = (0..m.pos.len())
        .map(|i| {
            let n = Vec3::from(m.nor[i]);
            let k = *ids.entry((place(i), (n * 1.4).round().as_ivec3(), m.grain[i][1].round() as i32)).or_insert_with(|| { sums.push(default()); sums.len() as u32 - 1 });
            let s = &mut sums[k as usize];
            *s = (s.0 + Vec3::from(m.pos[i]), s.1 + n, s.2 + Vec2::from(m.uv[i]), s.3 + Vec2::from(m.grain[i]), s.4 + Vec4::from(m.col[i]), s.5 + 1.0);
            k
        })
        .collect();
    let mut seen = HashSet::new();
    let mut idx = vec![];
    for t in m.idx.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| place(i as usize));
        if a == b || b == c || a == c { continue }
        let mut k = [t[0], t[1], t[2]].map(|i| of[i as usize]);
        // El mismo triángulo, empiece por donde empiece.
        let first = (0..3).min_by_key(|i| k[*i]).unwrap_or(0);
        k.rotate_left(first);
        if seen.insert(k) { idx.extend(k) }
    }
    let each = |f: fn(&(Vec3, Vec3, Vec2, Vec2, Vec4, f32)) -> Vec3| sums.iter().map(f).collect::<Vec<_>>();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, each(|s| s.0 / s.5))
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, each(|s| s.1.normalize_or(Vec3::Y)))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, sums.iter().map(|s| (s.2 / s.5).to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, sums.iter().map(|s| [s.3.x / s.5, (s.3.y / s.5).round()]).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, sums.iter().map(|s| (s.4 / s.5).to_array()).collect::<Vec<_>>())
        .with_inserted_indices(Indices::U32(idx))
}

fn reach(m: &Raw) -> f32 {
    let (lo, hi) = m.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(Vec3::from(*p)), b.max(Vec3::from(*p))));
    ((hi - lo) / 2.0).length()
}

fn range(from: f32, to: f32) -> VisibilityRange {
    VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(from, to) }
}

/// Corre una vez, cuando la isla ya está montada y las mallas aún no han salido hacia la tarjeta.
pub(super) fn thin_out(
    mut commands: Commands,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    isle: Query<Entity, With<Isle>>,
    kids: Query<&Children>,
    things: Query<(&Mesh3d, &MeshMaterial3d<Surface>, &GlobalTransform, Has<NotShadowCaster>), Without<VisibilityRange>>,
) {
    let mut uses: HashMap<AssetId<Mesh>, Vec<(Entity, f32, bool)>> = default();
    for e in isle.iter().flat_map(|e| kids.iter_descendants(e)) {
        let Ok((mesh, mat, at, bare)) = things.get(e) else { continue };
        // El radio de la malla se mide en sus unidades: hay que contar con lo que se haya estirado.
        if mat.0 == mats.toy { uses.entry(mesh.id()).or_default().push((e, at.scale().max_element(), bare)) }
    }
    let list: Vec<_> = uses.into_iter().collect();
    // Los más pesados primero, para repartir bien.
    let made: Vec<(usize, f32, Vec<Mesh>)> = {
        let meshes = &*meshes;
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            let work: Vec<_> = (0..threads).map(|_| s.spawn(|| {
                let mut out = vec![];
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some((id, users)) = list.get(k) else { return out };
                    let Some(m) = meshes.get(*id).and_then(raw) else { continue };
                    let heavy = m.idx.len() / 3 > HEAVY;
                    out.push((k, reach(&m), if heavy { { let big = users.iter().map(|u| u.1).fold(1e-3, f32::max); STEPS.map(|s| coarse(&m, s.1 / big)).into() } } else { vec![] }));
                }
            })).collect();
            work.into_iter().flat_map(|w| w.join().expect("simplificar no falla")).collect()
        })
    };
    for (k, r, far) in made {
        let far: Vec<Handle<Mesh>> = far.into_iter().map(|m| meshes.add(m)).collect();
        for (e, scale, bare) in &list[k].1 {
            let r = r * scale;
            let end = (SPECK * r).max(140.0);
            if far.is_empty() {
                commands.entity(*e).insert(range(0.0, end));
                continue;
            }
            commands.entity(*e).insert(range(0.0, STEPS[0].0 + r));
            for (i, m) in far.iter().enumerate() {
                let to = STEPS.get(i + 1).map_or(end.max(STEPS[i].0 + r + 1.0), |s| s.0 + r);
                let mut c = commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(mats.toy.clone()), Transform::IDENTITY, range(STEPS[i].0 + r, to), ChildOf(*e)));
                if *bare || i > 0 { c.insert(NotShadowCaster); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::Geo;

    #[test]
    fn from_afar_a_shape_keeps_its_size_with_a_fraction_of_the_faces() {
        let mut g = Geo::new();
        g.ellipsoid_res(Vec3::Y * 3.0, Vec3::splat(3.0), Color::WHITE, 80, 60);
        g.block(Vec3::new(8.0, 1.0, 0.0), Vec3::new(2.0, 1.0, 2.0), Color::WHITE);
        let m = g.build();
        let full = raw(&m).unwrap();
        for (_, cell) in STEPS {
            let far = coarse(&full, cell);
            let far = raw(&far).unwrap();
            assert!(far.idx.len() * 2 < full.idx.len(), "{} de {}", far.idx.len(), full.idx.len());
            assert!((reach(&far) - reach(&full)).abs() < cell, "{} y {}", reach(&far), reach(&full));
            assert!(far.idx.iter().all(|i| (*i as usize) < far.pos.len()));
        }
    }
}
