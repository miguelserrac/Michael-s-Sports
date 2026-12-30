//! De lejos, menos: lo que lleva muchos polígonos se cambia con la distancia por versiones cada vez
//! más sencillas, que además cuestan menos en las sombras. Se hace solo, con lo que cada deporte
//! pone en su `SportDef::venue` (al arrancar) y con lo que aparece en cada partida. Quien quiera
//! otra cosa le pone su `VisibilityRange`.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::Isle;
use crate::kit::Mats;
use crate::surface::Surface;

/// Con menos triángulos no compensa.
const HEAVY: usize = 1200;
/// Con más, y a lo ancho, se parte en manzanas de estos metros.
const HUGE: usize = 12_000;
const BLOCK: f32 = 16.0;
/// Versiones de lejos: a cuántos metros de su borde entran y lo gruesas que son.
const STEPS: [(f32, f32); 4] = [(16.0, 0.04), (42.0, 0.10), (95.0, 0.24), (300.0, 0.75)];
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
    // Si ya ha salido hacia la tarjeta, no hay nada que leer.
    m.try_indices().ok()?;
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

/// Versiones de lejos de una malla estirada `scale` veces, con los metros desde los que valen. Solo
/// las que ahorran de verdad.
fn versions(m: &Raw, scale: f32) -> Vec<(f32, Mesh)> {
    let (mut faces, r) = (m.idx.len() / 3, reach(m) * scale);
    let mut out = vec![];
    if faces < HEAVY { return out }
    for (from, cell) in STEPS.into_iter().filter(|s| (r * 0.004..r * 0.5).contains(&s.1)) {
        let far = coarse(m, cell / scale);
        let n = far.indices().map_or(0, |i| i.len() / 3);
        if n * 3 < faces * 2 {
            faces = n;
            out.push((from + r, far));
        }
    }
    out
}

/// Parte una malla ancha en manzanas de `size` metros, sin romper ninguna pieza: así se descarta lo
/// que cae fuera de la imagen y de cada tramo de sombras.
fn blocks(m: &Raw, size: f32) -> Vec<Mesh> {
    let piece = pieces(m);
    let mut boxes: HashMap<u32, (Vec3, Vec3)> = default();
    for (p, at) in piece.iter().zip(m.pos) {
        let b = boxes.entry(*p).or_insert((Vec3::MAX, Vec3::MIN));
        *b = (b.0.min(Vec3::from(*at)), b.1.max(Vec3::from(*at)));
    }
    let mut lots: std::collections::BTreeMap<(i32, i32), Vec<u32>> = default();
    for t in m.idx.chunks_exact(3) {
        let (lo, hi) = boxes[&piece[t[0] as usize]];
        let c = ((lo + hi) / 2.0 / size).floor();
        lots.entry((c.x as i32, c.z as i32)).or_default().extend(t);
    }
    lots.into_values()
        .map(|idx| {
            let mut own: HashMap<u32, u32> = default();
            let mut from: Vec<usize> = vec![];
            let idx = idx.into_iter().map(|i| *own.entry(i).or_insert_with(|| { from.push(i as usize); from.len() as u32 - 1 })).collect();
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, from.iter().map(|i| m.pos[*i]).collect::<Vec<_>>())
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, from.iter().map(|i| m.nor[*i]).collect::<Vec<_>>())
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, from.iter().map(|i| m.uv[*i]).collect::<Vec<_>>())
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, from.iter().map(|i| m.grain[*i]).collect::<Vec<_>>())
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, from.iter().map(|i| m.col[*i]).collect::<Vec<_>>())
                .with_inserted_indices(Indices::U32(idx))
        })
        .collect()
}

/// Reparte `n` trabajos entre los núcleos. El resultado sale en orden.
fn share<T: Send>(n: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |t| t.get()).min(n);
    let mut out: Vec<(usize, T)> = std::thread::scope(|s| {
        let work: Vec<_> = (0..threads).map(|_| s.spawn(|| std::iter::from_fn(|| Some(next.fetch_add(1, Ordering::Relaxed)).filter(|k| *k < n)).map(|k| (k, job(k))).collect::<Vec<_>>())).collect();
        work.into_iter().flat_map(|w| w.join().expect("simplificar no falla")).collect()
    });
    out.sort_by_key(|o| o.0);
    out.into_iter().map(|o| o.1).collect()
}

/// Cuelga de `e`, que está en `at`, sus versiones de lejos. `end`: hasta dónde se ve.
fn dress(commands: &mut Commands, mats: &Mats, e: Entity, at: GlobalTransform, far: &[(f32, Handle<Mesh>)], end: f32, bare: bool) {
    let to = |k: usize| far.get(k).map_or(end.max(far.last().map_or(0.0, |f| f.0 + 1.0)), |f| f.0);
    commands.entity(e).insert(range(0.0, to(0)));
    for (k, (from, mesh)) in far.iter().enumerate() {
        let mut c = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mats.toy.clone()), Transform::IDENTITY, at, range(*from, to(k + 1)), ChildOf(e)));
        // Más allá no llegan las sombras.
        if bare || *from > 200.0 { c.insert(NotShadowCaster); }
    }
}

/// Lo que se dibuja con el material de siempre.
type Things<'w, 's, F> = Query<'w, 's, (Entity, &'static Mesh3d, &'static MeshMaterial3d<Surface>, &'static GlobalTransform, Has<NotShadowCaster>), F>;

/// Con la isla recién montada y las mallas aún sin salir hacia la tarjeta: parte las grandes, las
/// aligera de lejos y pone límite a lo menudo.
pub(super) fn thin_out(mut commands: Commands, mats: Res<Mats>, mut meshes: ResMut<Assets<Mesh>>, isle: Query<Entity, With<Isle>>, kids: Query<&Children>, things: Things<Without<VisibilityRange>>) {
    let mut uses: HashMap<AssetId<Mesh>, Vec<(Entity, f32, bool)>> = default();
    for e in isle.iter().flat_map(|e| kids.iter_descendants(e)) {
        let Ok((_, mesh, mat, at, bare)) = things.get(e) else { continue };
        // El radio de la malla se mide en sus unidades: hay que contar con lo que se haya estirado.
        if mat.0 == mats.toy { uses.entry(mesh.id()).or_default().push((e, at.scale().max_element(), bare)) }
    }
    let mut list: Vec<_> = uses.into_iter().collect();
    let parts = share(list.len(), |k| {
        let (id, users) = &list[k];
        let m = meshes.get(*id).and_then(raw).filter(|m| users.len() == 1 && m.idx.len() / 3 > HUGE)?;
        (reach(&m) * users[0].1 > BLOCK * 1.5).then(|| blocks(&m, BLOCK / users[0].1))
    });
    for (k, parts) in parts.into_iter().enumerate() {
        let Some(parts) = parts else { continue };
        let (e, scale, bare) = list[k].1[0];
        commands.entity(e).remove::<Mesh3d>();
        list[k].1.clear();
        for m in parts {
            let mesh = meshes.add(m);
            let mut c = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mats.toy.clone()), Transform::IDENTITY, ChildOf(e)));
            if bare { c.insert(NotShadowCaster); }
            list.push((mesh.id(), vec![(c.id(), scale, bare)]));
        }
    }
    let made = share(list.len(), |k| {
        let (id, users) = &list[k];
        let big = users.iter().map(|u| u.1).fold(1e-3, f32::max);
        meshes.get(*id).and_then(raw).filter(|_| !users.is_empty()).map(|m| (reach(&m), versions(&m, big)))
    });
    for ((_, users), made) in list.iter().zip(made) {
        let Some((r, far)) = made else { continue };
        let far: Vec<_> = far.into_iter().map(|(from, m)| (from, meshes.add(m))).collect();
        for (e, scale, bare) in users {
            dress(&mut commands, &mats, *e, GlobalTransform::IDENTITY, &far, (SPECK * r * scale).max(140.0), *bare);
        }
    }
}

/// Las versiones ya hechas de lo que aparece durante el juego.
#[derive(Resource, Default)]
pub(super) struct Lighter(HashMap<AssetId<Mesh>, Vec<(f32, Handle<Mesh>)>>);

/// Lo mismo con las escenas de cada partida (público, jardineras, gradas…) según aparecen. Los
/// jugadores se quedan enteros: a ellos se los mira.
pub(super) fn lighten(mut commands: Commands, mats: Res<Mats>, mut meshes: ResMut<Assets<Mesh>>, mut done: ResMut<Lighter>, mut news: MessageReader<AssetEvent<Mesh>>, fresh: Things<(Added<Mesh3d>, Without<VisibilityRange>)>, parents: Query<&ChildOf>, players: Query<(), With<crate::avatar::AvatarAnim>>) {
    for e in news.read() {
        if let AssetEvent::Removed { id } = e { done.0.remove(id); }
    }
    let list: Vec<_> = fresh.iter().filter(|t| t.2.0 == mats.toy && !std::iter::once(t.0).chain(parents.iter_ancestors(t.0)).any(|e| players.contains(e))).collect();
    let mut new: Vec<(AssetId<Mesh>, f32)> = vec![];
    for (_, mesh, _, at, _) in &list {
        // Las que cambian de forma a cada paso no se pueden aligerar.
        let fixed = |m: &Mesh| m.asset_usage == RenderAssetUsages::RENDER_WORLD && m.try_indices().is_ok_and(|i| i.len() / 3 >= HEAVY);
        if !done.0.contains_key(&mesh.id()) && !new.iter().any(|n| n.0 == mesh.id()) && meshes.get(&mesh.0).is_some_and(fixed) {
            new.push((mesh.id(), at.scale().max_element().max(0.2)));
        }
    }
    let made = share(new.len(), |k| meshes.get(new[k].0).and_then(raw).map_or(vec![], |m| versions(&m, new[k].1)));
    for ((id, _), far) in new.into_iter().zip(made) {
        let far = far.into_iter().map(|(from, m)| (from, meshes.add(m))).collect();
        done.0.insert(id, far);
    }
    for (e, mesh, _, at, bare) in list {
        if let Some(far) = done.0.get(&mesh.id()).filter(|f| !f.is_empty()) {
            dress(&mut commands, &mats, e, *at, far, 1e5, bare);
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
        for (_, cell) in STEPS.into_iter().skip(2) {
            let far = coarse(&full, cell);
            let far = raw(&far).unwrap();
            assert!(far.idx.len() * 2 < full.idx.len(), "{} de {}", far.idx.len(), full.idx.len());
            assert!((reach(&far) - reach(&full)).abs() < cell, "{} y {}", reach(&far), reach(&full));
            let long = far.idx.chunks_exact(3).filter(|t| { let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(far.pos[i as usize])); a.min(b).min(c).y > 8.5 && (a.max(b).max(c) - a.min(b).min(c)).x > 8.0 }).count();
            assert_eq!(long, 20, "el cable sigue ahí");
            assert!(far.idx.iter().all(|i| (*i as usize) < far.pos.len()));
        }
        // Una versión de cada, cada vez más ligera y desde más lejos.
        let all = versions(&full, 1.0);
        assert!(!all.is_empty() && all.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1.count_vertices() > w[1].1.count_vertices()));
    }

    #[test]
    fn a_wide_mesh_is_cut_in_blocks_without_losing_a_face() {
        let mut g = Geo::new();
        for x in -5..5 {
            g.ball(Vec3::new(x as f32 * 9.0, 1.0, 0.0), 1.0, Color::WHITE);
        }
        let m = g.build();
        let full = raw(&m).unwrap();
        let parts = blocks(&full, BLOCK);
        assert!(parts.len() > 4);
        assert_eq!(parts.iter().map(|p| raw(p).unwrap().idx.len()).sum::<usize>(), full.idx.len());
        assert!(parts.iter().all(|p| reach(&raw(p).unwrap()) < BLOCK));
    }
}
