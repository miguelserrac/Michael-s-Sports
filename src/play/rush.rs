//! Rayas de velocidad alrededor de quien corre o vuela: un solo objeto por persona. El deporte
//! escribe dónde está, hacia dónde va, a cuánto y lo que se nota (`k`), y aquí se mueve lo demás.
//!
//! ```ignore
//! let e = rush::spawn(&mut kit, 3.0);                 // radio libre alrededor del centro
//! rush.set(pos, dir, metros_por_segundo, 0.6);        // en cada fotograma; k = 0 las apaga
//! ```

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::decor::dice;
use crate::geo::*;
use crate::kit::Kit;
use crate::textures::Tex;

/// Cada cuántos metros se repite el dibujo.
const PERIOD: f32 = 18.0;
const LEVELS: usize = 8;

#[derive(Component)]
pub struct Rush {
    at: Vec3,
    dir: Vec3,
    speed: f32,
    k: f32,
    gone: f32,
    level: usize,
    paints: Vec<Handle<StandardMaterial>>,
}

impl Rush {
    pub fn set(&mut self, at: Vec3, dir: Vec3, speed: f32, k: f32) {
        (self.at, self.dir, self.speed, self.k) = (at, dir.normalize_or(Vec3::NEG_Z), speed, k.clamp(0.0, 1.0));
    }
}

fn streaks() -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Plain);
    for k in 0..34 {
        let a = (k as f32 + dice(k)) / 34.0 * std::f32::consts::TAU * 5.0;
        let r = 1.0 + 1.3 * dice(k + 40);
        let long = 0.5 + 0.9 * dice(k + 80);
        for turn in [-1.0, 0.0] {
            let z = (turn + dice(k + 120)) * PERIOD;
            g.ellipsoid_res(Vec3::new(a.cos() * r, a.sin() * r, z / 3.0), Vec3::new(0.0035, 0.0035, long / 3.0), Color::WHITE, 4, 6);
        }
    }
    g
}

/// `clear`: metros que quedan libres alrededor del centro.
pub fn spawn(kit: &mut Kit, clear: f32) -> Entity {
    let mesh = kit.cached("rayas de velocidad", streaks);
    let paints: Vec<_> = (0..LEVELS)
        .map(|k| kit.material("raya de velocidad", Color::srgba(1.0, 1.0, 1.0, 0.055 * k as f32), |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, ..default() }))
        .collect();
    let first = paints[0].clone();
    let rush = Rush { at: Vec3::ZERO, dir: Vec3::NEG_Z, speed: 0.0, k: 0.0, gone: 0.0, level: 0, paints };
    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(first), Transform::from_scale(Vec3::new(clear, clear, 3.0)), Visibility::Hidden, NotShadowCaster, rush)).id()
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, blow);
}

fn blow(time: Res<Time>, mut q: Query<(&mut Rush, &mut Transform, &mut MeshMaterial3d<StandardMaterial>, &mut Visibility)>) {
    for (mut r, mut at, mut paint, mut seen) in &mut q {
        r.gone = (r.gone + r.speed * time.delta_secs()).rem_euclid(PERIOD);
        let level = (r.k * (LEVELS - 1) as f32).round() as usize;
        if level != r.level {
            r.level = level;
            paint.0 = r.paints[level].clone();
        }
        seen.set_if_neq(if level == 0 { Visibility::Hidden } else { Visibility::Inherited });
        if level > 0 {
            // Se quedan atrás: el dibujo retrocede y vuelve a empezar sin que se note.
            at.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, r.dir);
            at.translation = r.at + r.dir * (PERIOD / 2.0 - r.gone);
        }
    }
}
