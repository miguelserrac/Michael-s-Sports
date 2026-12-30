//! Estela de lo que corre por el agua, y rociones: la espuma de la moto, la tabla, la lancha y la
//! piragua. Una malla por estela, que se estira cada fotograma, y un puñado fijo de gotas gordas
//! que se reutilizan: en plena carrera no se crea ni se borra nada.
//!
//! ```ignore
//! let e = wake::spawn(kit, Shape { wide: 0.5, spread: 1.1, life: 5.0, ..default() });
//! // En cada fotograma, dónde está la popa, hacia dónde va y cuánta espuma (0 si está en el aire):
//! wake.mark(popa, rumbo, fuerza, now);
//! spray.puff(at, velocidad, 0.12, 0.6);
//! ```

use std::collections::VecDeque;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

use super::fx::{loose, ring};
use crate::audio::{Sfx, sfx_with};
use crate::island::Ground;
use crate::kit::Kit;
use crate::sky::Mood;
use crate::textures;

/// Marcas a lo largo y puntos a lo ancho.
const LONG: usize = 56;
const WIDE: usize = 9;

/// Cómo es una estela.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    /// Media anchura al salir, y cuánto se abre cada segundo.
    pub wide: f32,
    pub spread: f32,
    /// Segundos que tarda en deshacerse.
    pub life: f32,
    /// Espuma del centro y de los dos brazos, de 0 a 1.
    pub core: f32,
    pub arms: f32,
    /// Metros entre marcas.
    pub gap: f32,
}

impl Default for Shape {
    fn default() -> Self {
        Self { wide: 0.45, spread: 0.95, life: 5.0, core: 0.9, arms: 0.8, gap: 1.3 }
    }
}

struct Mark {
    at: Vec3,
    /// A la derecha de la marcha.
    side: Vec3,
    foam: f32,
    born: f32,
    /// Metros recorridos, para que la espuma no resbale.
    s: f32,
}

#[derive(Component)]
pub struct Wake {
    pub shape: Shape,
    marks: VecDeque<Mark>,
}

impl Wake {
    /// Apunta por dónde va la popa. La primera marca la acompaña; las demás se quedan en el agua.
    pub fn mark(&mut self, at: Vec3, dir: Vec3, foam: f32, now: f32) {
        let side = Vec3::new(-dir.z, 0.0, dir.x).normalize_or(Vec3::X);
        // Un salto de sitio empieza otra estela.
        if self.marks.front().is_some_and(|m| m.at.xz().distance(at.xz()) > 9.0 || now < m.born) {
            self.marks.clear();
        }
        let step = self.marks.get(1).map_or(f32::MAX, |m| m.at.xz().distance(at.xz()));
        let s = self.marks.front().map_or(0.0, |m| m.s + m.at.xz().distance(at.xz()));
        let mark = Mark { at, side, foam, born: now, s };
        if step > self.shape.gap || self.marks.is_empty() {
            self.marks.push_front(mark);
            self.marks.truncate(LONG);
        } else {
            self.marks[0] = mark;
        }
    }
}

/// Mancha de espuma que se repite: burbujas de varios tamaños.
fn foam(p: Vec2) -> Vec4 {
    // La distancia al punto más cercano de una rejilla movida, sin costura.
    let cells = |n: i32, seed: i32| {
        let q = p * n as f32;
        let base = q.floor();
        let mut best = f32::MAX;
        for y in -1..=1 {
            for x in -1..=1 {
                let c = base + Vec2::new(x as f32, y as f32);
                let k = (c.x as i32).rem_euclid(n) * 71 + (c.y as i32).rem_euclid(n) * 977 + seed;
                let off = Vec2::new(crate::decor::dice(k as usize), crate::decor::dice(k as usize + 5003));
                best = best.min((c + off - q).length());
            }
        }
        best
    };
    let lace = (cells(7, 1) * 0.62 + cells(15, 9) * 0.38).clamp(0.0, 1.0);
    let k = ((lace - 0.22) / 0.42).clamp(0.0, 1.0);
    Vec4::new(1.0, 1.0, 1.0, 0.25 + 0.75 * k * k * (3.0 - 2.0 * k))
}

/// Crea una estela. Es de la escena: se va con ella.
pub fn spawn(kit: &mut Kit, shape: Shape) -> Entity {
    let mut idx = vec![];
    for j in 0..LONG as u32 - 1 {
        for i in 0..WIDE as u32 - 1 {
            let w = WIDE as u32;
            let [a, b, c, d] = [j * w + i, j * w + i + 1, (j + 1) * w + i + 1, (j + 1) * w + i];
            idx.extend([a, c, b, a, d, c]);
        }
    }
    let n = LONG * WIDE;
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32, -50.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32, 1.0, 1.0, 0.0]; n])
        .with_inserted_indices(Indices::U32(idx));
    let mesh = kit.meshes.add(mesh);
    let e = kit.commands.spawn((Mesh3d(mesh), Transform::IDENTITY, Visibility::default(), Wake { shape, marks: default() }, NoFrustumCulling, NotShadowCaster)).id();
    loose(kit, e)
}

/// Espuma quieta con la pintura de las estelas: el collar de una roca.
#[derive(Component)]
#[require(NotShadowCaster)]
pub struct Lace;

/// Anillo de espuma sobre el agua, desde el radio `inner` hacia fuera lo que diga `wide` en cada ángulo.
/// Se deshace hacia el borde. Se crea junto a un `Lace`.
pub fn collar(kit: &mut Kit, inner: f32, wide: impl Fn(f32) -> f32) -> Handle<Mesh> {
    const AROUND: usize = 72;
    const OUT: usize = 5;
    let (mut pos, mut uvs, mut colors, mut idx) = (vec![], vec![], vec![], vec![]);
    for j in 0..OUT {
        let v = j as f32 / (OUT - 1) as f32;
        for i in 0..=AROUND {
            let a = i as f32 / AROUND as f32 * std::f32::consts::TAU;
            let r = inner + wide(a) * v;
            let p = Vec3::new(a.sin() * r, 0.05 + 0.05 * (1.0 - v), a.cos() * r);
            pos.push(p.to_array());
            uvs.push([p.x * 0.42, p.z * 0.42]);
            colors.push([0.95, 1.0, 1.0, (1.0 - v).powf(0.8)]);
            if i < AROUND && j + 1 < OUT {
                let k = (j * (AROUND + 1) + i) as u32;
                let up = k + AROUND as u32 + 1;
                idx.extend([k, up, k + 1, k + 1, up, up + 1]);
            }
        }
    }
    let n = pos.len();
    kit.meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(idx)))
}

/// Una sola textura y un solo material para todas las estelas.
#[derive(Resource)]
struct Paint(Handle<StandardMaterial>);

fn mix_paint(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let image = images.add(textures::shaded(256, true, foam));
    commands.insert_resource(Paint(materials.add(StandardMaterial {
        base_color_texture: Some(image), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.0,
        cull_mode: None, depth_bias: 60.0, ..default()
    })));
}

fn dress(mut commands: Commands, paint: Res<Paint>, fresh: Query<Entity, Or<(Added<Wake>, Added<Lace>)>>) {
    for e in &fresh {
        commands.entity(e).insert(MeshMaterial3d(paint.0.clone()));
    }
}

/// Espuma de un punto de la estela: `u` va de −1 a 1 a lo ancho y `age` de 0 a 1.
fn density(shape: &Shape, u: f32, age: f32) -> f32 {
    let fade = (1.0 - age).powf(1.4);
    let core = shape.core * (1.0 - (u / 0.55).powi(2)).max(0.0) * (1.0 - age * 1.3).max(0.0);
    let arm = shape.arms * (1.0 - ((u.abs() - 0.80) / 0.22).powi(2)).max(0.0);
    core.max(arm) * fade
}

fn draw(time: Res<Time>, ground: Res<Ground>, wakes: Query<(&Wake, &Mesh3d)>, mut meshes: ResMut<Assets<Mesh>>) {
    let now = time.elapsed_secs();
    let t = time.elapsed_secs_wrapped();
    for (w, mesh) in &wakes {
        let Some(m) = meshes.get_mut(&mesh.0) else { continue };
        let n = w.marks.len();
        let (mut pos, mut uvs, mut colors) = (Vec::with_capacity(LONG * WIDE), Vec::with_capacity(LONG * WIDE), Vec::with_capacity(LONG * WIDE));
        for j in 0..LONG {
            let Some(k) = w.marks.get(j.min(n.saturating_sub(1))) else {
                for _ in 0..WIDE {
                    pos.push([0.0, -50.0, 0.0]);
                    uvs.push([0.0; 2]);
                    colors.push([1.0, 1.0, 1.0, 0.0]);
                }
                continue;
            };
            let age = ((now - k.born) / w.shape.life).clamp(0.0, 1.0);
            let half = w.shape.wide + w.shape.spread * (now - k.born).max(0.0).powf(0.75);
            for i in 0..WIDE {
                let u = i as f32 / (WIDE - 1) as f32 * 2.0 - 1.0;
                let p = k.at + k.side * u * half;
                // Los brazos levantan un poco el agua.
                let lift = 0.05 + 0.07 * k.foam * density(&w.shape, u, age);
                pos.push([p.x, ground.swell(p.x, p.z, t) + lift, p.z]);
                uvs.push([u * half * 0.42, k.s * 0.30]);
                // El último anillo se apaga del todo: la malla acaba sin corte.
                let a = if j + 1 >= n { 0.0 } else { k.foam * density(&w.shape, u, age) };
                colors.push([0.95, 1.0, 1.0, a.clamp(0.0, 1.0)]);
            }
        }
        if let Some(VertexAttributeValues::Float32x3(old)) = m.attribute_mut(Mesh::ATTRIBUTE_POSITION) { *old = pos }
        if let Some(VertexAttributeValues::Float32x2(old)) = m.attribute_mut(Mesh::ATTRIBUTE_UV_0) { *old = uvs }
        if let Some(VertexAttributeValues::Float32x4(old)) = m.attribute_mut(Mesh::ATTRIBUTE_COLOR) { *old = colors }
    }
}

// ---------------------------------------------------------------- Rociones

#[derive(Clone, Copy)]
struct Puff {
    at: Vec3,
    velocity: Vec3,
    size: f32,
    life: f32,
}

/// Gotas gordas de sobra para toda la partida: se piden y se reutilizan las más viejas.
#[derive(Resource, Default)]
pub struct Spray {
    pool: Vec<Entity>,
    paint: Handle<StandardMaterial>,
    next: usize,
    ask: Vec<Puff>,
}

#[derive(Component)]
struct Blob {
    velocity: Vec3,
    size: f32,
    t: f32,
    life: f32,
}

impl Spray {
    /// Una gota gorda desde `at`, con su velocidad, su radio y lo que dura.
    pub fn puff(&mut self, at: Vec3, velocity: Vec3, size: f32, life: f32) {
        if self.ask.len() < self.pool.len() {
            self.ask.push(Puff { at, velocity, size, life });
        }
    }

    /// Zambullida: columna de agua, ondas y su sonido. `power` 1 es una persona entera.
    pub fn plunge(&mut self, kit: &mut Kit, at: Vec3, power: f32) {
        self.fan((26.0 * power) as usize, at, Vec3::Y * (2.6 + 1.6 * power), 1.0 + 0.9 * power, 0.13, 0.9);
        [0.9, 1.7].into_iter().for_each(|r| ring(kit, at, Vec3::Y, crate::geo::hex(0xeaf9ff), r * power));
        sfx_with(&mut kit.commands, Sfx::Splash, power, 1.3 - 0.3 * power);
    }

    /// Abanico de `n` gotas hacia `dir`, con lo disperso que sea `wide`.
    pub fn fan(&mut self, n: usize, at: Vec3, dir: Vec3, wide: f32, size: f32, life: f32) {
        // Muchas y menudas.
        for _ in 0..n * 2 {
            let r = || rand::random::<f32>() * 2.0 - 1.0;
            let v = dir * (0.75 + 0.3 * r()) + Vec3::new(r(), 0.5 * r(), r()) * wide;
            self.puff(at + Vec3::new(r(), 0.0, r()) * 0.15, v, size * (0.8 + 0.4 * r()), life * (0.85 + 0.3 * r()));
        }
    }
}

/// Lo que tapa una gota.
const CLEAR: f32 = 0.55;

/// Gota de radio 1. Con las normales casi hacia arriba no tiene lado oscuro: es espuma, no una canica.
fn bead() -> Mesh {
    let mut ball = Sphere::new(1.0).mesh().ico(2).unwrap();
    if let Some(VertexAttributeValues::Float32x3(normals)) = ball.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
        normals.iter_mut().for_each(|n| *n = (Vec3::from(*n) * 0.3 + Vec3::Y).normalize().into());
    }
    ball
}

/// Blanco con la luz de pleno día encima: sin luces, el blanco liso sale gris.
const WHITE: Color = Color::linear_rgba(2.5, 2.8, 2.9, CLEAR);

/// Sin luces ni sombras: una gota a contraluz sigue siendo clara. `tint` la apaga con la hora.
fn dew(kit: &mut Kit, name: &'static str) -> Handle<StandardMaterial> {
    kit.material(name, Color::WHITE, |_| StandardMaterial { base_color: WHITE, unlit: true, alpha_mode: AlphaMode::Blend, ..default() })
}

/// Las gotas toman algo del color de la bruma, y de noche no brillan solas.
fn tint(mood: Res<Mood>, spray: Res<Spray>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let now = &mood.now;
    let day = WHITE.mix(&Color::from(now.haze.to_linear() * 1.6), 0.25);
    let c = day.mix(&Color::linear_rgb(0.34, 0.52, 0.86), now.night).with_alpha(CLEAR);
    if materials.get(&spray.paint).is_some_and(|m| m.base_color != c) {
        materials.get_mut(&spray.paint).unwrap().base_color = c;
    }
}

/// Rociada quieta para una maqueta: el sitio y el radio de cada gota. Translúcida y sin sombra.
pub fn still(kit: &mut Kit, drops: &[(Vec3, f32)]) -> Entity {
    let one = bead();
    let mut beads = drops.iter().map(|(at, r)| one.clone().transformed_by(Transform::from_translation(*at).with_scale(Vec3::splat(*r))));
    let mut all = beads.next().unwrap_or(bead());
    beads.for_each(|b| { all.merge(&b).ok(); });
    let (mesh, paint) = (kit.meshes.add(all), dew(kit, "gotas de maqueta"));
    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(paint), Transform::IDENTITY, NotShadowCaster)).id()
}

/// Prepara `n` gotas para la escena.
pub fn pool(kit: &mut Kit, n: usize) {
    let (mesh, paint) = (kit.meshes.add(bead()), dew(kit, "gotas"));
    let pool = (0..n)
        .map(|_| {
            let e = kit.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), Transform::from_scale(Vec3::ZERO), Visibility::Hidden, NotShadowCaster, Blob { velocity: Vec3::ZERO, size: 0.0, t: 1.0, life: 0.0 })).id();
            loose(kit, e)
        })
        .collect();
    kit.commands.insert_resource(Spray { pool, paint, ..default() });
}

fn fly(time: Res<Time>, mut spray: ResMut<Spray>, eyes: Query<(&Camera, &GlobalTransform), With<Camera3d>>, mut blobs: Query<(&mut Blob, &mut Transform, &mut Visibility)>) {
    let dt = time.delta_secs();
    let eyes: Vec<Vec3> = eyes.iter().filter(|e| e.0.is_active).map(|e| e.1.translation()).collect();
    let s = &mut *spray;
    for p in s.ask.drain(..) {
        s.next = (s.next + 1) % s.pool.len().max(1);
        let Some((mut b, mut at, _)) = s.pool.get(s.next).and_then(|e| blobs.get_mut(*e).ok()) else { continue };
        *b = Blob { velocity: p.velocity, size: p.size, t: 0.0, life: p.life };
        at.translation = p.at;
    }
    for (mut b, mut at, mut seen) in &mut blobs {
        if b.t >= b.life {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        }
        b.t += dt;
        b.velocity = (b.velocity - Vec3::Y * 9.0 * dt) * (-0.9 * dt).exp();
        at.translation += b.velocity * dt;
        let k = (b.t / b.life).min(1.0);
        // Sale pequeña, se abre en bruma y se deshace.
        // Pegada a una cámara sería un disco enorme: ahí mengua.
        let near = eyes.iter().map(|e| e.distance(at.translation)).fold(f32::MAX, f32::min);
        let r = b.size * 0.27 * (0.5 + 0.9 * k) * (1.0 - k * k) * (near / 5.0).min(1.0);
        // Alargada hacia donde va: se lee como agua y no como una bolita.
        at.rotation = Quat::from_rotation_arc(Vec3::Y, b.velocity.normalize_or(Vec3::Y));
        at.scale = Vec3::new(r, r * (1.2 + 0.32 * b.velocity.length()).min(3.6), r).max(Vec3::splat(1e-3));
        seen.set_if_neq(Visibility::Inherited);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Spray>().add_systems(Startup, mix_paint).add_systems(Update, (dress, (draw, fly, tint).after(super::MatchSet::Play)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_stay_in_the_water_and_a_jump_starts_over() {
        let mut w = Wake { shape: default(), marks: default() };
        for k in 0..600 {
            w.mark(Vec3::NEG_Z * k as f32 * 0.25, Vec3::NEG_Z, 1.0, k as f32 / 60.0);
        }
        assert_eq!(w.marks.len(), LONG);
        // La primera va con la popa y las demás guardan su distancia.
        assert!((w.marks[0].at.z + 149.75).abs() < 1e-3);
        assert!((1..LONG - 1).all(|i| (1.2..2.0).contains(&w.marks[i].at.distance(w.marks[i + 1].at))));
        assert!(w.marks[0].side.x > 0.99);
        w.mark(Vec3::X * 90.0, Vec3::X, 1.0, 11.0);
        assert_eq!(w.marks.len(), 1);
    }

    #[test]
    fn foam_is_in_the_middle_and_the_arms_and_fades() {
        let s = Shape::default();
        assert!(density(&s, 0.0, 0.0) > 0.8 && density(&s, 0.8, 0.0) > 0.7 && density(&s, 1.0, 0.0) < 0.2);
        assert_eq!(density(&s, 0.0, 1.0), 0.0);
        assert!(density(&s, 0.8, 0.5) > density(&s, 0.0, 0.5) * 0.9);
    }
}
