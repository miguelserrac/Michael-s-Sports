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
const STEPS: [(f32, f32); 2] = [(95.0, 0.24), (300.0, 0.75)];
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

/// Une cada vértice con su pieza: los que comparten triángulos.
fn pieces(m: &Raw) -> Vec<u32> {
    fn top(up: &mut [u32], mut i: u32) -> u32 {
        while up[i as usize] != i {
            up[i as usize] = up[up[i as usize] as usize];
            i = up[i as usize];
        }
        i
    }
    let mut up: Vec<u32> = (0..m.pos.len() as u32).collect();
    for t in m.idx.chunks_exact(3) {
        for k in [t[1], t[2]] {
            let (a, b) = (top(&mut up, t[0]), top(&mut up, k));
            up[a.max(b) as usize] = a.min(b);
        }
    }
    (0..m.pos.len() as u32).map(|i| top(&mut up, i)).collect()
}

/// Suma de los vértices de una casilla.
#[derive(Default)]
struct Blend {
    pos: Vec3,
    nor: Vec3,
    uv: Vec2,
    grain: Vec2,
    col: Vec4,
    n: f32,
}

/// Junta los vértices que caen en la misma casilla de `cell` metros y miran hacia el mismo lado, y
/// tira los triángulos que se quedan en nada. Lo largo y fino (cables, barandillas) desaparecería,
/// así que se queda como estaba.
fn coarse(m: &Raw, cell: f32) -> Mesh {
    let place = |i: u32| (Vec3::from(m.pos[i as usize]) / cell).floor().as_ivec3();
    let mut ids: HashMap<(IVec3, IVec3, i32), u32> = default();
    let mut sums: Vec<Blend> = vec![];
    let add = |sums: &mut Vec<Blend>, k: Option<u32>, i: u32| {
        let k = k.unwrap_or_else(|| { sums.push(default()); sums.len() as u32 - 1 });
        let (s, i) = (&mut sums[k as usize], i as usize);
        *s = Blend { pos: s.pos + Vec3::from(m.pos[i]), nor: s.nor + Vec3::from(m.nor[i]), uv: s.uv + Vec2::from(m.uv[i]), grain: s.grain + Vec2::from(m.grain[i]), col: s.col + Vec4::from(m.col[i]), n: s.n + 1.0 };
        k
    };
    let of: Vec<u32> = (0..m.pos.len() as u32)
        .map(|i| {
            let key = (place(i), (Vec3::from(m.nor[i as usize]) * 1.4).round().as_ivec3(), m.grain[i as usize][1].round() as i32);
            let k = add(&mut sums, ids.get(&key).copied(), i);
            ids.insert(key, k);
            k
        })
        .collect();
    // Superficie de cada pieza antes y después, y lo que ocupa.
    let piece = pieces(m);
    let mut kept: HashMap<u32, (f32, f32, Vec3, Vec3)> = default();
    let area = |t: [Vec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]).length();
    for t in m.idx.chunks_exact(3) {
        let now = [t[0], t[1], t[2]].map(|i| Vec3::from(m.pos[i as usize]));
        let then = [t[0], t[1], t[2]].map(|i| { let s = &sums[of[i as usize] as usize]; s.pos / s.n });
        let e = kept.entry(piece[t[0] as usize]).or_insert((0.0, 0.0, Vec3::MAX, Vec3::MIN));
        *e = (e.0 + area(now), e.1 + area(then), now.iter().fold(e.2, |a, p| a.min(*p)), now.iter().fold(e.3, |a, p| a.max(*p)));
    }
    let thin = |i: u32| kept.get(&piece[i as usize]).is_some_and(|(now, then, lo, hi)| *then < now * 0.55 && (hi - lo).max_element() > cell * 3.0);
    let mut own: HashMap<u32, u32> = default();
    let mut seen = HashSet::new();
    let mut idx = vec![];
    for t in m.idx.chunks_exact(3) {
        if thin(t[0]) {
            idx.extend([t[0], t[1], t[2]].map(|i| *own.entry(i).or_insert_with(|| add(&mut sums, None, i))));
            continue;
        }
        let mut k = [t[0], t[1], t[2]].map(|i| of[i as usize]);
        if k[0] == k[1] || k[1] == k[2] || k[0] == k[2] || place(t[0]) == place(t[1]) && place(t[1]) == place(t[2]) { continue }
        // El mismo triángulo, empiece por donde empiece.
        let first = (0..3).min_by_key(|i| k[*i]).unwrap_or(0);
        k.rotate_left(first);
        if seen.insert(k) { idx.extend(k) }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, sums.iter().map(|s| s.pos / s.n).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, sums.iter().map(|s| s.nor.normalize_or(Vec3::Y)).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, sums.iter().map(|s| (s.uv / s.n).to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, sums.iter().map(|s| [s.grain.x / s.n, (s.grain.y / s.n).round()]).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, sums.iter().map(|s| (s.col / s.n).to_array()).collect::<Vec<_>>())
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
        // Un cable: fino y largo.
        g.tube(&[Vec3::new(0.0, 9.0, 0.0), Vec3::new(9.0, 9.0, 0.0)], 0.05, Color::WHITE);
        let m = g.build();
        let full = raw(&m).unwrap();
        for (_, cell) in STEPS {
            let far = coarse(&full, cell);
            let far = raw(&far).unwrap();
            assert!(far.idx.len() * 2 < full.idx.len(), "{} de {}", far.idx.len(), full.idx.len());
            assert!((reach(&far) - reach(&full)).abs() < cell, "{} y {}", reach(&far), reach(&full));
            let top = |m: &Raw| m.idx.iter().filter(|i| m.pos[**i as usize][1] > 8.5).count();
            assert_eq!(top(&far), top(&full), "el cable sigue ahí");
            assert!(far.idx.iter().all(|i| (*i as usize) < far.pos.len()));
        }
    }
}
