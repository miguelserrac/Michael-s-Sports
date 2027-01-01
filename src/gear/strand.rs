//! Cuerdas y estelas: tubos finos cuya malla se estira cada fotograma sin crear nada nuevo.

use std::collections::VecDeque;
use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

use super::*;
use crate::kit::Kit;

const SIDES: usize = 6;

/// Puntos por los que pasa, con su grosor.
#[derive(Component)]
pub struct Strand {
    pub points: Vec<(Vec3, f32)>,
}

fn tube_mesh(n: usize) -> Mesh {
    let mut idx = vec![];
    for j in 0..n as u32 - 1 {
        for i in 0..SIDES as u32 {
            let k = (i + 1) % SIDES as u32;
            let s = SIDES as u32;
            let [a, b, c, d] = [j * s + i, j * s + k, (j + 1) * s + k, (j + 1) * s + i];
            idx.extend([a, b, c, a, c, d]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; n * SIDES])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n * SIDES])
        .with_inserted_indices(Indices::U32(idx))
}

/// Tubo flexible de `n` puntos, en el espacio de quien lo lleve de hijo.
pub(super) fn strand(kit: &mut Kit, n: usize, c: Color) -> Entity {
    let mesh = kit.meshes.add(tube_mesh(n));
    let paint = kit.paint(c, false);
    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(paint), Transform::IDENTITY, Strand { points: vec![(Vec3::ZERO, 0.0); n] }, NoFrustumCulling, NotShadowCaster)).id()
}

pub(super) fn weave(strands: Query<(&Strand, &Mesh3d), Changed<Strand>>, mut meshes: ResMut<Assets<Mesh>>) {
    for (s, mesh) in &strands {
        let Some(m) = meshes.get_mut(&mesh.0) else { continue };
        let [pos, nor] = rings(&s.points);
        for (attr, new) in [(Mesh::ATTRIBUTE_POSITION, pos), (Mesh::ATTRIBUTE_NORMAL, nor)] {
            if let Some(VertexAttributeValues::Float32x3(old)) = m.attribute_mut(attr) {
                old.clear();
                old.extend(new);
            }
        }
    }
}

/// Posiciones y normales de los anillos de un tubo.
fn rings(points: &[(Vec3, f32)]) -> [Vec<[f32; 3]>; 2] {
    let n = points.len();
    let mut out = [Vec::with_capacity(n * SIDES), Vec::with_capacity(n * SIDES)];
    let mut side = Vec3::X;
    for i in 0..n {
        let dir = (points[(i + 1).min(n - 1)].0 - points[i.saturating_sub(1)].0).normalize_or(Vec3::Y);
        side = (side - dir * side.dot(dir)).normalize_or(dir.any_orthonormal_vector());
        let up = dir.cross(side);
        for k in 0..SIDES {
            let a = k as f32 / SIDES as f32 * TAU;
            let d = side * a.cos() + up * a.sin();
            out[0].push((points[i].0 + d * points[i].1).to_array());
            out[1].push(d.to_array());
        }
    }
    out
}

/// Cabo tendido entre dos entidades (y un punto de cada una). Con holgura, cuelga.
#[derive(Component)]
pub struct Cord {
    pub from: (Entity, Vec3),
    pub to: (Entity, Vec3),
    /// Metros que cae en el centro.
    pub slack: f32,
    pub thick: f32,
}

/// Cuerda de remolque, de escalada… Es de la escena, no de quien la sujeta.
pub fn cord(kit: &mut Kit, from: (Entity, Vec3), to: (Entity, Vec3), slack: f32, c: Color) -> Entity {
    let e = strand(kit, 16, c);
    kit.commands.entity(e).insert(Cord { from, to, slack, thick: 0.009 });
    e
}

pub(super) fn follow_cords(time: Res<Time>, places: TransformHelper, mut cords: Query<(&Cord, &mut Strand)>) {
    for (c, mut s) in &mut cords {
        let find = |(e, p): (Entity, Vec3)| places.compute_global_transform(e).ok().map(|g| g.transform_point(p));
        let (Some(a), Some(b)) = (find(c.from), find(c.to)) else { continue };
        let n = s.points.len();
        s.points = (0..n)
            .map(|i| {
                let k = i as f32 / (n - 1) as f32;
                // Tiembla un poco con el tirón.
                let hum = 0.012 * (time.elapsed_secs() * 21.0 + k * 9.0).sin() * (1.0 - c.slack).max(0.0);
                (a.lerp(b, k) - Vec3::Y * (c.slack * 4.0 * k * (1.0 - k) + hum * (k * (1.0 - k)) * 4.0), c.thick)
            })
            .collect();
    }
}

/// Rastro que deja un punto de una entidad al moverse deprisa.
#[derive(Component)]
pub struct Trail {
    from: (Entity, Vec3),
    past: VecDeque<(Vec3, f32)>,
    /// Segundos que tarda en borrarse, y grosor de salida.
    pub life: f32,
    pub thick: f32,
    /// Grosor del que no baja, diga lo que diga `thick`: lo pone `play::ball` para que se vea de lejos.
    pub least: f32,
    /// Por debajo de esta velocidad (m/s) no deja nada.
    pub from_speed: f32,
    pub on: bool,
}

impl Trail {
    /// Quién la deja.
    pub fn owner(&self) -> Entity {
        self.from.0
    }
}

const TRAIL: usize = 22;

/// Estela del punto `at` de la entidad `e` (la punta del palo, el centro de la bola). Es discreta:
/// fina y translúcida, de su color, o dorada con el acabado Leyenda. Se va con quien la deja.
pub fn trail(kit: &mut Kit, e: Entity, at: Vec3, look: Look) -> Entity {
    let (c, thick, life) = match look.skin {
        Skin::Standard => (mix(look.color, Color::WHITE, 0.55).with_alpha(0.22), 0.020, 0.16),
        Skin::Pro => (mix(look.color, Color::WHITE, 0.30).with_alpha(0.36), 0.026, 0.22),
        Skin::Legend => (hex(0xffd873).with_alpha(0.50), 0.032, 0.30),
    };
    trail_like(kit, e, at, c, thick, life)
}

/// Lo mismo eligiendo color (con su transparencia), grosor en metros y segundos que dura.
pub fn trail_like(kit: &mut Kit, e: Entity, at: Vec3, c: Color, thick: f32, life: f32) -> Entity {
    let mesh = kit.meshes.add(tube_mesh(TRAIL));
    let paint = kit.material("estela", c, |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
    kit.commands
        .spawn((
            Mesh3d(mesh), MeshMaterial3d(paint), Transform::IDENTITY, NoFrustumCulling, NotShadowCaster,
            Strand { points: vec![(Vec3::ZERO, 0.0); TRAIL] },
            Trail { from: (e, at), past: default(), life, thick, least: 0.0, from_speed: 2.5, on: true },
        ))
        .id()
}

pub(super) fn follow_trails(mut commands: Commands, time: Res<Time>, places: TransformHelper, mut trails: Query<(Entity, &mut Trail, &mut Strand)>) {
    let (now, dt) = (time.elapsed_secs(), time.delta_secs());
    for (e, mut t, mut s) in &mut trails {
        let Ok(g) = places.compute_global_transform(t.from.0) else {
            commands.entity(e).despawn();
            continue;
        };
        if dt <= 0.0 {
            continue;
        }
        let p = g.transform_point(t.from.1);
        let fast = t.past.front().is_some_and(|(q, at)| p.distance(*q) > t.from_speed * (now - at).max(1e-4));
        // Un salto de escena no es un golpe.
        if t.past.front().is_some_and(|(q, _)| p.distance(*q) > 6.0) {
            t.past.clear();
        }
        if !fast || !t.on {
            // Parado: lo que quede se recoge hacia el punto.
            let life = t.life;
            t.past.retain(|(_, at)| now - at < life);
        }
        t.past.push_front((p, now));
        let life = t.life;
        while t.past.len() > 2 && t.past.back().is_some_and(|(_, at)| now - at > life) {
            t.past.pop_back();
        }
        let (n, most) = (s.points.len(), t.past.len());
        let show = t.on && most > 2 && t.past[0].0.distance(t.past[most - 1].0) > t.from_speed * life * 0.3;
        // La punta siempre mide cero: hay que mirar el resto, o el último rastro se queda colgado.
        if !show && s.points.iter().all(|p| p.1 == 0.0) {
            continue;
        }
        let next: Vec<(Vec3, f32)> = (0..n)
            .map(|i| {
                let k = i as f32 / (n - 1) as f32;
                let x = k * (most - 1) as f32;
                let j = (x as usize).min(most.saturating_sub(2));
                let q = if most > 1 { t.past[j].0.lerp(t.past[j + 1].0, x - j as f32) } else { p };
                (q, if show { t.thick.max(t.least) * (1.0 - k).powf(0.8) * (k * 8.0).min(1.0) } else { 0.0 })
            })
            .collect();
        s.points = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tubes_keep_their_thickness() {
        let pts = [(Vec3::ZERO, 0.1), (Vec3::Y, 0.1), (Vec3::new(1.0, 2.0, 0.0), 0.05)];
        let [pos, nor] = rings(&pts);
        assert_eq!((pos.len(), nor.len()), (3 * SIDES, 3 * SIDES));
        for (i, p) in pos.iter().enumerate() {
            let (c, r) = pts[i / SIDES];
            assert!((Vec3::from(*p).distance(c) - r).abs() < 1e-5);
        }
        // Un punto repetido no rompe nada.
        assert!(rings(&[(Vec3::ONE, 0.1); 4]).iter().flatten().flatten().all(|x| x.is_finite()));
    }
}
