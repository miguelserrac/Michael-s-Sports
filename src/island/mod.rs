//! Isla Brisa: un solo mundo para todos los deportes.
//!
//! La isla se monta una vez al arrancar y ya no se borra. Cada deporte tiene en ella su sede
//! (`venue`), con un origen y una orientación. Al empezar una actividad, `settle` mueve la isla
//! entera para que esa sede quede en el origen del mundo, a ras de suelo y mirando hacia −Z: los
//! deportes trabajan siempre en coordenadas pequeñas y sencillas, y el decorado de alrededor es
//! el de verdad.
//!
//! Un metro del juego es un metro. El norte de la isla es −Z y el nivel del mar, y = 0.

use bevy::prelude::*;

use crate::catalog::Sport;
use crate::geo::*;
use crate::kit::Kit;
use crate::sky;
use crate::textures::Tex;

/// Sede de un deporte, en coordenadas de la isla.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Venue {
    /// Dónde queda el origen del deporte.
    pub at: Vec3,
    /// Giro de su eje −Z respecto al norte.
    pub yaw: f32,
    /// Mitad del terreno llano que necesita alrededor: ancho y fondo.
    pub flat: Vec2,
}

impl Venue {
    /// De coordenadas de la sede a coordenadas de la isla.
    pub fn transform(&self) -> Transform {
        Transform::from_translation(self.at).with_rotation(Quat::from_rotation_y(self.yaw))
    }
}

pub fn venue(s: Sport) -> Venue {
    let v = |x: f32, y: f32, z: f32, yaw: f32, w: f32, d: f32| Venue { at: Vec3::new(x, y, z), yaw, flat: Vec2::new(w, d) };
    match s {
        // Paseo marítimo, en el fondo de la bahía.
        Sport::Bowling => v(-46.0, 3.0, -58.0, 0.0, 18.0, 26.0),
        Sport::TableTennis => v(24.0, 3.0, -46.0, 0.0, 14.0, 14.0),
        // Polideportivo.
        Sport::Tennis => v(176.0, 6.0, -96.0, 0.0, 26.0, 30.0),
        Sport::Basketball => v(240.0, 6.0, -90.0, 0.0, 22.0, 24.0),
        Sport::Boxing => v(172.0, 6.0, -160.0, 0.0, 18.0, 18.0),
        Sport::Baseball => v(262.0, 6.0, -180.0, 0.0, 70.0, 80.0),
        // Ruinas.
        Sport::Archery => v(-236.0, 14.0, 78.0, 0.0, 30.0, 90.0),
        Sport::Fencing => v(-176.0, 9.0, 104.0, 0.0, 16.0, 16.0),
        // Terrazas.
        Sport::Golf | Sport::Disc => v(-250.0, 30.0, -90.0, 0.0, 90.0, 120.0),
        // Río y bahía.
        Sport::Canoe => v(60.0, 0.0, -150.0, 0.0, 14.0, 60.0),
        Sport::Wakeboard | Sport::WaterScooter => v(0.0, 0.0, 90.0, 0.0, 90.0, 90.0),
        // Puente y carretera.
        Sport::Cycling => v(-120.0, 12.0, 250.0, 0.0, 8.0, 40.0),
        // Sobre el volcán.
        Sport::Air => v(0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    }
}

/// Raíz de la isla. Su transformación cambia con `settle`.
#[derive(Component)]
pub struct Isle;

/// Sede que está ahora en el origen.
#[derive(Resource, Default)]
pub struct Ground {
    pub sport: Option<Sport>,
}

impl Ground {
    fn frame(&self) -> Transform {
        self.sport.map_or(Transform::IDENTITY, |s| venue(s).transform())
    }

    /// De coordenadas del mundo (las de la sede activa) a coordenadas de la isla.
    pub fn to_island(&self, p: Vec3) -> Vec3 {
        self.frame().transform_point(p)
    }

    /// Y al revés.
    pub fn to_world(&self, p: Vec3) -> Vec3 {
        self.frame().compute_affine().inverse().transform_point3(p)
    }

    /// Altura del terreno en un punto del mundo.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let p = self.to_island(Vec3::new(x, 0.0, z));
        height(p.x, p.z) - self.frame().translation.y
    }
}

/// Altura del terreno en coordenadas de la isla. Bajo el agua es negativa.
pub fn height(x: f32, z: f32) -> f32 {
    let p = Vec2::new(x, z);
    let shore = 1.0 - (p.length() / 400.0).powi(4);
    // La bahía, abierta al sur.
    let bay = ((p - Vec2::new(0.0, 90.0)).length() / 130.0).min(((x.abs() / 90.0).powi(2) + ((z - 300.0) / 220.0).powi(2)).sqrt());
    let land = shore.min(((bay - 1.0) * 1.6).clamp(-1.0, 1.0));
    let volcano = 150.0 * (-((p - Vec2::new(-20.0, -270.0)).length() / 95.0).powi(2)).exp();
    let base = (land * 14.0).clamp(-8.0, 6.0) + volcano * land.clamp(0.0, 1.0);
    // Cada sede, allanada.
    Sport::ALL.into_iter().filter(|s| *s != Sport::Air).fold(base, |h, s| {
        let v = venue(s);
        let d = (p - v.at.xz()).abs() - v.flat;
        let k = 1.0 - (d.max_element() / 18.0).clamp(0.0, 1.0);
        h + (v.at.y - 0.05 - if v.at.y == 0.0 { 5.0 } else { 0.0 } - h) * k * k * (3.0 - 2.0 * k)
    })
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Ground>().add_systems(Startup, spawn);
}

fn spawn(mut kit: Kit) {
    let root = kit.root(Transform::IDENTITY);
    kit.commands.entity(root).insert((Isle, Visibility::Hidden));
    let mut kids = vec![];
    let mut g = Geo::new();
    const R: f32 = 470.0;
    g.tex(Tex::Plain).surface(220, 220, false, |u, v| {
        let (x, z) = ((u * 2.0 - 1.0) * R, (1.0 - v * 2.0) * R);
        Vec3::new(x, height(x, z), z)
    }, |p, n| {
        let sand = 1.0 - ((p.y - 1.2) / 2.2).clamp(0.0, 1.0);
        let rock = ((0.86 - n.y) * 6.0).clamp(0.0, 1.0);
        mix(mix(hex(0x6fbf4a), hex(0xf0d9a0), sand), hex(0x8a7a6c), rock)
    });
    kids.push(kit.toy(g, Transform::IDENTITY));
    kids.push(crate::decor::water(&mut kit, 0.0, Vec2::splat(1500.0), 420.0));
    for s in Sport::ALL {
        let mut own = vec![];
        (s.def().venue)(&mut kit, &mut own);
        let at = kit.root(venue(s).transform());
        kit.adopt(at, &own);
        kids.push(at);
    }
    kit.adopt(root, &kids);
    sky::spawn(&mut kit, hex(0xd9f1ff), hex(0x3f9ff0)).into_iter().for_each(|e| {
        kit.commands.entity(root).add_child(e);
    });
}

/// Coloca la isla para un deporte, o la deja en su sitio con `None`, y la enseña.
pub fn settle(world: &mut World, sport: Option<Sport>) {
    world.resource_mut::<Ground>().sport = sport;
    let frame = world.resource::<Ground>().frame().compute_affine().inverse();
    let mut q = world.query_filtered::<(&mut Transform, &mut Visibility), With<Isle>>();
    for (mut t, mut v) in q.iter_mut(world) {
        *t = Transform::from_matrix(frame.into());
        *v = Visibility::Inherited;
    }
}

/// Esconde la isla: escenas cerradas, como la gala o los menús de estudio.
pub fn hide(world: &mut World) {
    let mut q = world.query_filtered::<&mut Visibility, With<Isle>>();
    q.iter_mut(world).for_each(|mut v| *v = Visibility::Hidden);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn venues_are_flat_and_at_their_height() {
        for s in Sport::ALL.into_iter().filter(|s| *s != Sport::Air) {
            let g = Ground { sport: Some(s) };
            assert!(g.to_island(g.to_world(Vec3::new(3.0, 2.0, 1.0))).distance(Vec3::new(3.0, 2.0, 1.0)) < 1e-3);
            let h = g.height(0.0, 0.0);
            assert!(if venue(s).at.y == 0.0 { h < -1.0 } else { h.abs() < 0.2 }, "{s:?}: {h}");
        }
    }
}
