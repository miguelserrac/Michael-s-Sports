//! De lejos, menos: lo que lleva muchos polígonos, jugadores incluidos, se cambia con la distancia por
//! versiones cada vez más sencillas, que además cuestan menos en las sombras. Se hace solo, con lo que cada deporte
//! pone en su `SportDef::venue` (al arrancar) y con lo que aparece en cada partida. Quien quiera
//! otra cosa le pone su `VisibilityRange`.

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoAutoAabb, VisibilityRange};
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::Isle;
use super::quality::crowded;
use crate::kit::Mats;
use crate::play::views::Views;
use crate::surface::Surface;

/// Con menos triángulos no compensa.
const HEAVY: usize = 1200;
/// Con más, y a lo ancho, se parte en manzanas de estos metros.
const HUGE: usize = 12_000;
const BLOCK: f32 = 10.0;
/// Versiones de lejos: a cuántos metros de su borde entran y lo gruesas que son.
const STEPS: [(f32, f32); 4] = [(14.0, 0.05), (38.0, 0.11), (95.0, 0.24), (300.0, 0.75)];
/// Las de los jugadores y lo que llevan encima, que a ellos se los mira más.
const PLAYER: [(f32, f32); 3] = [(10.0, 0.03), (24.0, 0.07), (50.0, 0.14)];
/// Con tres o cuatro vistas cada una es la mitad de alta: todo entra antes. Con más, son además
/// estrechas y el ángulo se abre: todo se ve un tercio más pequeño.
const SPLIT: f32 = 0.6;
const MOSAIC: f32 = 0.35;
/// Y quien juega, entero solo a un par de metros: ocho personas en ocho vistas son sesenta y cuatro.
const CROWD: f32 = 0.2;
/// Grosor de la malla que da la sombra de cerca: menos que lo que mide un punto de sombra.
const GLOOM: f32 = 0.04;
/// Radios de distancia a los que algo suelto ya no pasa de unos pocos puntos.
const SPECK: f32 = 550.0;
/// Metros a los que ya no hay nada: lo que aparece en una partida se ve siempre.
const FOREVER: f32 = 1e5;

/// Datos de una malla de `Geo`.
struct Raw<'a> {
    pos: &'a [[f32; 3]],
    nor: &'a [[f32; 3]],
    uv: &'a [[f32; 2]],
    grain: &'a [[f32; 2]],
    col: &'a [[f32; 4]],
    idx: &'a [u32],
    /// Huesos y pesos, si los lleva.
    pull: Option<(&'a [[u16; 4]], &'a [[f32; 4]])>,
}

impl Raw<'_> {
    fn faces(&self) -> &[[u32; 3]] {
        self.idx.as_chunks().0
    }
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
    let pull = match (m.attribute(Mesh::ATTRIBUTE_JOINT_INDEX), m.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)) {
        (Some(Uint16x4(bones)), Some(Float32x4(weights))) => Some((&bones[..], &weights[..])),
        _ => None,
    };
    Some(Raw { pos, nor, uv, grain, col, idx, pull })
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
    for t in m.faces() {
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
    /// El primero que cayó en ella: de él son los huesos.
    first: usize,
}

/// En qué se fija quien mira: en una sombra, solo en el bulto; en alguien, también en los colores,
/// para que las franjas de la ropa no se emborronen.
#[derive(Clone, Copy, PartialEq)]
enum Eye {
    Shadow,
    Thing,
    Player,
}

/// Junta los vértices que caen en la misma casilla de `cell` metros y miran hacia el mismo lado, y
/// tira los triángulos que se quedan en nada. Lo largo y fino (cables, barandillas) desaparecería,
/// así que se queda como estaba. En una sombra da igual hacia dónde miren.
fn coarse(m: &Raw, cell: f32, eye: Eye) -> Mesh {
    let place = |i: u32| (Vec3::from(m.pos[i as usize]) / cell).floor().as_ivec3();
    let mut ids: HashMap<(IVec3, IVec3, i32, IVec3), u32> = default();
    let mut sums: Vec<Blend> = vec![];
    let add = |sums: &mut Vec<Blend>, k: Option<u32>, i: u32| {
        let k = k.unwrap_or_else(|| { sums.push(Blend { first: i as usize, ..default() }); sums.len() as u32 - 1 });
        let (s, i) = (&mut sums[k as usize], i as usize);
        *s = Blend { pos: s.pos + Vec3::from(m.pos[i]), nor: s.nor + Vec3::from(m.nor[i]), uv: s.uv + Vec2::from(m.uv[i]), grain: s.grain + Vec2::from(m.grain[i]), col: s.col + Vec4::from(m.col[i]), n: s.n + 1.0, first: s.first };
        k
    };
    let of: Vec<u32> = (0..m.pos.len() as u32)
        .map(|i| {
            let facing = || (Vec3::from(m.nor[i as usize]) * 1.4).round().as_ivec3();
            let hue = || (Vec4::from(m.col[i as usize]).truncate().max(Vec3::ZERO).powf(0.5) * 4.0).round().as_ivec3();
            let key = match eye {
                Eye::Shadow => (place(i), IVec3::ZERO, 0, IVec3::ZERO),
                Eye::Thing => (place(i), facing(), m.grain[i as usize][1].round() as i32, IVec3::ZERO),
                Eye::Player => (place(i), facing(), m.grain[i as usize][1].round() as i32, hue()),
            };
            let k = add(&mut sums, ids.get(&key).copied(), i);
            ids.insert(key, k);
            k
        })
        .collect();
    // Superficie de cada pieza antes y después, y lo que ocupa.
    let piece = pieces(m);
    let mut kept: HashMap<u32, (f32, f32, Vec3, Vec3)> = default();
    let area = |t: [Vec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]).length();
    for t in m.faces() {
        let now = t.map(|i| Vec3::from(m.pos[i as usize]));
        let then = t.map(|i| { let s = &sums[of[i as usize] as usize]; s.pos / s.n });
        let e = kept.entry(piece[t[0] as usize]).or_insert((0.0, 0.0, Vec3::MAX, Vec3::MIN));
        *e = (e.0 + area(now), e.1 + area(then), now.iter().fold(e.2, |a, p| a.min(*p)), now.iter().fold(e.3, |a, p| a.max(*p)));
    }
    let thin = |i: u32| kept.get(&piece[i as usize]).is_some_and(|(now, then, lo, hi)| *then < now * 0.55 && (hi - lo).max_element() > cell * 3.0);
    let mut own: HashMap<u32, u32> = default();
    let mut seen = HashSet::new();
    let mut idx = vec![];
    for t in m.faces() {
        if thin(t[0]) {
            idx.extend(t.map(|i| *own.entry(i).or_insert_with(|| add(&mut sums, None, i))));
            continue;
        }
        let mut k = t.map(|i| of[i as usize]);
        if k[0] == k[1] || k[1] == k[2] || k[0] == k[2] || place(t[0]) == place(t[1]) && place(t[1]) == place(t[2]) { continue }
        // El mismo triángulo, empiece por donde empiece.
        let first = (0..3).min_by_key(|i| k[*i]).unwrap_or(0);
        k.rotate_left(first);
        if seen.insert(k) { idx.extend(k) }
    }
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, sums.iter().map(|s| s.pos / s.n).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, sums.iter().map(|s| s.nor.normalize_or(Vec3::Y)).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, sums.iter().map(|s| (s.uv / s.n).to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, sums.iter().map(|s| [s.grain.x / s.n, (s.grain.y / s.n).round()]).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, sums.iter().map(|s| (s.col / s.n).to_array()).collect::<Vec<_>>())
        .with_inserted_indices(Indices::U32(idx));
    let Some((bones, weights)) = m.pull else { return mesh };
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(sums.iter().map(|s| bones[s.first]).collect()))
        .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, sums.iter().map(|s| weights[s.first]).collect::<Vec<_>>())
}

fn reach(m: &Raw) -> f32 {
    let (lo, hi) = m.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(Vec3::from(*p)), b.max(Vec3::from(*p))));
    ((hi - lo) / 2.0).length()
}

fn range(from: f32, to: f32) -> VisibilityRange {
    VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(from, to) }
}

/// Versiones de lejos de una malla estirada `scale` veces, con los metros de su borde desde los que
/// valen. Solo las que ahorran de verdad.
fn versions(m: &Raw, scale: f32, eye: Eye) -> Vec<(f32, Mesh)> {
    let steps: &[_] = if eye == Eye::Player { &PLAYER } else { &STEPS };
    let (mut faces, r) = (m.idx.len() / 3, reach(m) * scale);
    let mut out = vec![];
    if faces < HEAVY { return out }
    for (from, cell) in steps.iter().copied().filter(|s| (r * 0.004..r * 0.5).contains(&s.1)) {
        let far = coarse(m, cell / scale, eye);
        let n = far.indices().map_or(0, |i| i.len() / 3);
        if n * 3 < faces * 2 {
            faces = n;
            out.push((from, far));
        }
    }
    out
}

/// La malla de su sombra de cerca, si ahorra al menos la mitad.
fn shadow(m: &Raw, scale: f32) -> Option<Mesh> {
    if m.idx.len() / 3 < HEAVY { return None }
    Some(coarse(m, GLOOM / scale, Eye::Shadow)).filter(|g| g.indices().is_some_and(|i| i.len() * 2 < m.idx.len()))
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
    for t in m.faces() {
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

/// Lo que se aligera: dónde está, si ya de por sí no daba sombra, hasta dónde se ve, cuánto se
/// acercan sus versiones y, si es de carne y hueso, su esqueleto.
struct Wearer<'a> {
    e: Entity,
    at: GlobalTransform,
    bare: bool,
    end: f32,
    near: f32,
    skin: Option<(&'a SkinnedMesh, &'a Aabb)>,
}

/// Le cuelga sus versiones de lejos y la malla de su sombra, y dice cuáles son.
fn dress(commands: &mut Commands, mats: &Mats, w: &Wearer, light: &Light) -> Vec<Entity> {
    let far = &light.far;
    let from = |k: usize| light.r + far[k].0 * w.near;
    let to = |k: usize| if k < far.len() { from(k) } else { w.end.max(far.len().checked_sub(1).map_or(0.0, |k| from(k) + 1.0)) };
    let bones = |mut c: EntityCommands| {
        if let Some((bones, size)) = w.skin { c.insert((bones.clone(), *size, NoAutoAabb)); }
        c.id()
    };
    let mut kids = vec![];
    if !far.is_empty() || w.end < FOREVER { commands.entity(w.e).insert(range(0.0, to(0))); }
    for (k, (_, mesh)) in far.iter().enumerate() {
        let mut c = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mats.toy.clone()), Transform::IDENTITY, w.at, range(from(k), to(k + 1)), ChildOf(w.e)));
        // Más allá no llegan las sombras.
        if w.bare || from(k) > 200.0 { c.insert(NotShadowCaster); }
        kids.push(bones(c));
    }
    if let Some(m) = light.gloom.as_ref().filter(|_| !w.bare) {
        let mut c = commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(mats.shade.clone()), Transform::IDENTITY, w.at, ChildOf(w.e)));
        if !far.is_empty() || w.end < FOREVER { c.insert(range(0.0, to(0))); }
        kids.push(bones(c));
        commands.entity(w.e).insert(NotShadowCaster);
    }
    kids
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
        (reach(&m) * users[0].1 > BLOCK * 0.7).then(|| blocks(&m, BLOCK / users[0].1))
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
        meshes.get(*id).and_then(raw).filter(|_| !users.is_empty()).map(|m| (reach(&m), versions(&m, big, Eye::Thing), shadow(&m, big)))
    });
    for ((_, users), made) in list.iter().zip(made) {
        let Some((r, far, gloom)) = made else { continue };
        let big = users.iter().map(|u| u.1).fold(1e-3, f32::max);
        let light = Light::new(&mut meshes, r * big, gloom, far);
        for (e, scale, bare) in users {
            dress(&mut commands, &mats, &Wearer { e: *e, at: GlobalTransform::IDENTITY, bare: *bare, end: (SPECK * r * scale).max(140.0), near: 1.0, skin: None }, &light);
        }
    }
}

/// Lo ya hecho para las mallas que aparecen durante el juego; aparte, las que llevan los jugadores.
#[derive(Resource, Default)]
pub(super) struct Lighter(HashMap<(AssetId<Mesh>, bool), Light>);

/// Una malla sencilla para la sombra de cerca, y versiones de lejos, a tantos metros de su borde.
#[derive(Default)]
struct Light {
    r: f32,
    gloom: Option<Handle<Mesh>>,
    far: Vec<(f32, Handle<Mesh>)>,
}

impl Light {
    fn new(meshes: &mut Assets<Mesh>, r: f32, gloom: Option<Mesh>, far: Vec<(f32, Mesh)>) -> Self {
        Self { r, gloom: gloom.map(|m| meshes.add(m)), far: far.into_iter().map(|(from, m)| (from, meshes.add(m))).collect() }
    }
}

/// Lo que cuelga de algo aligerado, y si ya de por sí no daba sombra.
#[derive(Component)]
pub(super) struct Lightened {
    kids: Vec<Entity>,
    bare: bool,
}

/// Lo que se acaba de poner en escena o ha cambiado de malla (un marcador, alguien que se levanta).
type Fresh<'w, 's> = Query<'w, 's, (Entity, &'static Mesh3d, &'static MeshMaterial3d<Surface>, &'static GlobalTransform, Has<NotShadowCaster>, Option<&'static Lightened>, Option<(&'static SkinnedMesh, &'static Aabb)>), (Changed<Mesh3d>, Or<(Without<VisibilityRange>, With<Lightened>)>)>;

/// Al partir la pantalla en tres o más, o al dejar de estarlo, todo se vuelve a colgar.
pub(super) fn regroup(views: Res<Views>, mut last: Local<Option<f32>>, mut q: Query<&mut Mesh3d, With<Lightened>>) {
    let near = nearness(&views);
    if last.replace(near).unwrap_or(1.0) != near {
        q.iter_mut().for_each(|mut m| m.set_changed());
    }
}

/// Cuánto se acercan las versiones de lejos según las vistas que haya.
fn nearness(v: &Views) -> f32 {
    match v.count() {
        n if !v.on() || n < 3 => 1.0,
        n if crowded(n) => MOSAIC,
        _ => SPLIT,
    }
}

/// Lo mismo con las escenas de cada partida (público, jugadores, jardineras, gradas…) según aparecen.
pub(super) fn lighten(mut commands: Commands, mats: Res<Mats>, views: Res<Views>, mut meshes: ResMut<Assets<Mesh>>, mut done: ResMut<Lighter>, mut news: MessageReader<AssetEvent<Mesh>>, fresh: Fresh, parents: Query<&ChildOf>, players: Query<(), With<crate::avatar::AvatarAnim>>) {
    for e in news.read() {
        if let AssetEvent::Removed { id } = e { done.0.retain(|k, _| k.0 != *id); }
    }
    let played = |e: Entity| std::iter::once(e).chain(parents.iter_ancestors(e)).any(|e| players.contains(e));
    let list: Vec<_> = fresh.iter().filter(|t| t.2.0 == mats.toy).map(|t| ((t.1.id(), played(t.0)), t)).collect();
    let mut new: Vec<((AssetId<Mesh>, bool), f32)> = vec![];
    for (key, (_, mesh, _, at, ..)) in &list {
        // Las que se retocan a cada paso no se pueden aligerar.
        let fixed = |m: &Mesh| m.asset_usage == RenderAssetUsages::RENDER_WORLD && m.try_indices().is_ok_and(|i| i.len() / 3 >= HEAVY);
        if !done.0.contains_key(key) && !new.iter().any(|n| n.0 == *key) && meshes.get(&mesh.0).is_some_and(fixed) {
            new.push((*key, at.scale().max_element().max(0.2)));
        }
    }
    let made = share(new.len(), |k| {
        let ((id, player), scale) = new[k];
        let m = meshes.get(id).and_then(raw)?;
        Some((reach(&m) * scale, shadow(&m, scale), versions(&m, scale, if player { Eye::Player } else { Eye::Thing })))
    });
    for ((key, _), made) in new.into_iter().zip(made) {
        let (r, gloom, far) = made.unwrap_or_default();
        done.0.insert(key, Light::new(&mut meshes, r, gloom, far));
    }
    for (key, (e, _, _, at, bare, old, skin)) in list {
        let bare = old.map_or(bare, |o| o.bare);
        if let Some(o) = old {
            o.kids.iter().for_each(|k| commands.entity(*k).try_despawn());
            commands.entity(e).remove::<(Lightened, VisibilityRange)>();
            if !bare { commands.entity(e).remove::<NotShadowCaster>(); }
        }
        let Some(light) = done.0.get(&key).filter(|l| !l.far.is_empty() || l.gloom.is_some() && !bare) else { continue };
        let near = if key.1 && views.on() && crowded(views.count()) { CROWD } else { nearness(&views) };
        let kids = dress(&mut commands, &mats, &Wearer { e, at: *at, bare, end: FOREVER, near, skin }, light);
        commands.entity(e).insert(Lightened { kids, bare });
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
            let far = coarse(&full, cell, Eye::Thing);
            let far = raw(&far).unwrap();
            assert!(far.idx.len() * 2 < full.idx.len(), "{} de {}", far.idx.len(), full.idx.len());
            assert!((reach(&far) - reach(&full)).abs() < cell, "{} y {}", reach(&far), reach(&full));
            let long = far.faces().iter().filter(|t| { let [a, b, c] = t.map(|i| Vec3::from(far.pos[i as usize])); a.min(b).min(c).y > 8.5 && (a.max(b).max(c) - a.min(b).min(c)).x > 8.0 }).count();
            assert!(long >= 8, "el cable sigue ahí");
            assert!(far.idx.iter().all(|i| (*i as usize) < far.pos.len()));
        }
        // Una versión de cada, cada vez más ligera y desde más lejos.
        let all = versions(&full, 1.0, Eye::Thing);
        assert!(!all.is_empty() && all.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1.count_vertices() > w[1].1.count_vertices()));
    }

    /// La sombra de un avatar: mucho más ligera, del mismo tamaño y con sus huesos.
    #[test]
    fn the_shadow_of_a_player_is_light_and_still_bends() {
        for spec in crate::avatar::spec::presets().iter().take(4) {
            let m = crate::avatar::body::sew(spec).build();
            let full = raw(&m).unwrap();
            let gloom = coarse(&full, GLOOM, Eye::Shadow);
            let g = raw(&gloom).unwrap();
            assert!(g.idx.len() * 2 < full.idx.len(), "{} de {}", g.idx.len() / 3, full.idx.len() / 3);
            assert!((reach(&g) - reach(&full)).abs() < GLOOM);
            let bends = |g: &Raw| g.pull.is_some_and(|(b, w)| b.len() == g.pos.len() && w.iter().all(|w| (w.iter().sum::<f32>() - 1.0).abs() < 1e-2));
            assert!(bends(&g));
            // Y de lejos, también él.
            let far = versions(&full, 1.0, Eye::Player);
            assert!(far.len() > 1 && far.iter().all(|(_, m)| bends(&raw(m).unwrap())), "{}", far.len());
        }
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
