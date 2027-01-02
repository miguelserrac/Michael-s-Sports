//! Isla Brisa: un solo mundo para todos los deportes.
//!
//! La isla se monta una vez al arrancar y ya no se borra. Cada deporte tiene en ella su sede
//! (`venue`), con un origen y una orientación. Al empezar una actividad, `settle` mueve la isla
//! entera para que esa sede quede en el origen del mundo, a ras de suelo y mirando hacia −Z: los
//! deportes trabajan siempre en coordenadas pequeñas y sencillas, y el decorado de alrededor es
//! el de verdad.
//!
//! Un metro del juego es un metro. El norte de la isla es −Z y el nivel del mar, y = 0.
//!
//! # Para los deportes
//!
//! - **Dónde estoy**: `Ground` (recurso) pasa de coordenadas del mundo (las de la sede) a las de
//!   la isla y al revés: `to_island`, `to_world`, y `place` para un `Transform` entero.
//! - **Suelo**: `Ground::height(x, z)` y `Ground::normal(x, z)` en coordenadas del mundo;
//!   `island::height`, `normal` y `soil` (arena, siega, camino y sombra) en las de la isla. La
//!   altura es exactamente la de la malla que se ve de cerca.
//! - **Sedes**: `venue(deporte)` da origen, giro y explanada (`flat`, semilados alrededor de
//!   `center()`). La explanada queda 5 cm por debajo del origen y sin nada encima: la pista y las
//!   gradas las pone cada deporte en su `SportDef::venue`. La de esgrima es una plataforma de
//!   piedra sobre el agua, ya construida, con la cara de arriba en y = 0.
//! - **Río**: `river()`, una `Curve` de la poza de la cascada a la bahía. `at(s)` da posición (con
//!   la altura del agua), dirección y media anchura; `nearest` y `follow` dicen por dónde va
//!   alguien y cuánto se ha ido a un lado.
//! - **Carretera**: `road()`, cerrada en circuito y con la altura del asfalto, puente incluido. El
//!   metro 0 está en mitad del puente y se recorre hacia el este.
//! - **Bahía**: `bay()` da el centro y el radio de agua sin ningún obstáculo.
//! - **Oleaje**: `swell(x, z, t)` en coordenadas de la isla es la altura del agua que se dibuja,
//!   para que lo que flota suba y baje con ella (`Ground::swell` en las del mundo).
//! - **Golf y disco**: `links::holes()`, dieciocho hoyos con tee, calle, green, búnkeres y par, ya
//!   modelados y segados en el terreno. `trunks()` son los árboles, para chocar con ellos.
//! - **Puntos de interés**: `sights::SIGHTS`, ochenta, con nombre, frase, sitio y horario.
//! - **Menús**: `plaza()` es el marco de los menús; los encuadres de cada pantalla están en
//!   `views` y la cámara los recorre en `ui::scenery`.
//! - **Calidad**: `quality::Quality` (Baja, Media, Alta); la elige `pulse` o quien juega.
//! - **De lejos**: `far` simplifica solo lo que cada deporte pone en su sede.

mod build;
mod curve;
mod far;
mod flora;
mod life;
mod meadow;
mod pieces;
pub mod links;
pub mod quality;
mod relief;
mod scene;
mod shrubs;
pub mod sights;
mod town;
mod trees;
pub mod views;
pub mod zones;

use std::sync::LazyLock;

use bevy::prelude::*;

#[cfg(test)]
pub use flora::row;
pub use flora::trunks;
pub use life::{Shown, sailboats};
pub use pieces::hot_air_balloon;
pub use sights::When;
pub use curve::{Curve, Spot};
pub use relief::{height, normal, soil};

use crate::catalog::Sport;
use crate::kit::Kit;
use crate::sky;
use crate::textures::{data_map, float_map};

/// Sobre qué está una sede.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Footing {
    /// Explanada en tierra.
    Land,
    /// Plataforma construida sobre el agua.
    Deck,
    /// El propio río, la bahía, la carretera o el aire: no hay explanada.
    Open,
}

/// Sede de un deporte, en coordenadas de la isla.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Venue {
    /// Dónde queda el origen del deporte.
    pub at: Vec3,
    /// Giro de su eje −Z respecto al norte.
    pub yaw: f32,
    /// Mitad del terreno llano: ancho y fondo.
    pub flat: Vec2,
    /// Metros que está el centro de la explanada por delante (−Z) del origen.
    pub ahead: f32,
    pub footing: Footing,
}

impl Venue {
    /// De coordenadas de la sede a coordenadas de la isla.
    pub fn transform(&self) -> Transform {
        Transform::from_translation(self.at).with_rotation(Quat::from_rotation_y(self.yaw))
    }

    /// Centro de la explanada.
    pub fn center(&self) -> Vec3 {
        self.at + self.forward() * self.ahead
    }

    /// Hacia dónde mira.
    pub fn forward(&self) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z
    }
}

/// Giro para mirar de un punto a otro.
fn facing(from: Vec3, to: Vec3) -> f32 {
    let d = to - from;
    (-d.x).atan2(-d.z)
}

/// Lo que se ve al fondo de cada sede.
const CRATER: Vec3 = Vec3::new(relief::VOLCANO.x, 180.0, relief::VOLCANO.y);
const BRIDGE: Vec3 = Vec3::new(0.0, 21.0, 474.0);

pub fn venue(s: Sport) -> Venue {
    // Origen, qué tiene delante, semilados de la explanada y cuánto se adelanta su centro.
    let land = |at: [f32; 3], to: Vec3, half: [f32; 2], ahead: f32| {
        let at = Vec3::from(at);
        Venue { at, yaw: facing(at, to), flat: half.into(), ahead, footing: Footing::Land }
    };
    let open = |at: Vec3, yaw: f32| Venue { at, yaw, flat: Vec2::ZERO, ahead: 0.0, footing: Footing::Open };
    match s {
        // Paseo marítimo: los bolos, con el volcán detrás; el tenis de mesa, con el puente.
        Sport::Bowling => land([-70.0, 3.05, -55.0], Vec3::new(-70.0, 0.0, -400.0), [8.0, 16.0], 9.0),
        Sport::TableTennis => land([103.0, 3.05, -50.0], BRIDGE, [10.0, 10.0], 0.0),
        // Polideportivo.
        Sport::Tennis => land([330.0, 8.0, -50.0], BRIDGE, [15.0, 22.0], 0.0),
        Sport::Basketball => land([400.0, 8.0, 220.0], town::LIGHTHOUSE, [11.0, 16.0], 0.0),
        Sport::Boxing => land([322.0, 5.0, 172.0], BRIDGE, [12.0, 12.0], 0.0),
        Sport::Baseball => land([506.0, 8.0, 92.0], CRATER, [52.0, 54.0], 47.0),
        // Ruinas.
        Sport::Archery => land([-300.0, 16.0, 440.0], CRATER, [15.0, 50.0], 40.0),
        Sport::Fencing => {
            let at = Vec3::new(-158.0, 1.3, 330.0);
            Venue { at, yaw: facing(at, BRIDGE), flat: Vec2::splat(10.0), ahead: 0.0, footing: Footing::Deck }
        }
        // Terrazas.
        Sport::Golf => {
            let t = links::holes()[0].transform();
            Venue { at: t.translation, yaw: t.rotation.to_euler(EulerRot::YXZ).0, flat: Vec2::splat(3.0), ahead: 0.0, footing: Footing::Land }
        }
        Sport::Disc => land([-560.0, 45.0, -205.0], Vec3::new(-478.0, 45.0, -242.0), [18.0, 52.0], 42.0),
        // Río y bahía.
        Sport::Canoe => {
            let s = river().at(24.0);
            open(s.pos, facing(Vec3::ZERO, s.dir))
        }
        Sport::Wakeboard => open(Vec3::new(0.0, 0.0, 300.0), 0.0),
        Sport::WaterScooter => open(Vec3::new(0.0, 0.0, 80.0), std::f32::consts::PI),
        // Mitad del puente.
        Sport::Cycling => {
            let s = road().at(0.0);
            open(s.pos, facing(Vec3::ZERO, s.dir))
        }
        // Las coordenadas de la isla, tal cual.
        Sport::Air => open(Vec3::ZERO, 0.0),
    }
}

/// Curso navegable del río, de la poza de la cascada a la bahía.
pub fn river() -> &'static Curve {
    static RIVER: LazyLock<Curve> = LazyLock::new(relief::river);
    &RIVER
}

/// Circuito de la carretera costera, con el puente.
pub fn road() -> &'static Curve {
    static ROAD: LazyLock<Curve> = LazyLock::new(relief::road);
    &ROAD
}

/// Centro y radio de la parte de la bahía sin orillas, muelles ni rocas.
pub fn bay() -> (Vec3, f32) {
    (Vec3::new(0.0, 0.0, 195.0), 175.0)
}

/// Altura del mar en un punto de la isla: la misma cuenta que hace el sombreador. En la orilla y
/// fuera de la bahía está quieto. `t` es `Time::elapsed_secs_wrapped`.
pub fn swell(x: f32, z: f32, t: f32) -> f32 {
    let q = Vec2::new(x, z);
    let wave = |dir: Vec2, amp: f32, speed: f32| amp * (q.dot(dir) + t * speed).sin();
    let all = wave(Vec2::new(0.129, 0.346), 0.085, 1.90) + wave(Vec2::new(-0.457, 0.343), 0.050, 2.37) + wave(Vec2::new(0.872, 0.417), 0.026, 3.08);
    all * relief::smooth(0.3, 2.4, -height(x, z)) * relief::smooth(272.0, 236.0, q.distance(relief::BAY))
}

/// Marco de los menús: la plaza del paseo en el origen, con el volcán y la cascada detrás.
pub fn plaza() -> Venue {
    Venue { at: town::PLAZA, yaw: 0.0, flat: Vec2::splat(7.0), ahead: 0.0, footing: Footing::Land }
}

/// Marco de la entrega de premios: sobre el agua, en medio de la bahía y por dentro de la ronda de
/// los veleros, con el volcán detrás y a la izquierda. El origen es la tarima.
pub fn gala() -> Venue {
    Venue { at: Vec3::new(20.0, 2.3, 255.0), yaw: -0.077, flat: Vec2::splat(17.0), ahead: 0.0, footing: Footing::Deck }
}

/// Raíz de la isla. Su transformación cambia con `settle`.
#[derive(Component)]
pub struct Isle;

/// Sede que está ahora en el origen.
#[derive(Resource, Default)]
pub struct Ground {
    pub sport: Option<Sport>,
    /// Marco de una vista que no es la sede de ningún deporte: los menús.
    pub view: Option<Venue>,
}

impl Ground {
    fn frame(&self) -> Transform {
        self.view.or(self.sport.map(venue)).map_or(Transform::IDENTITY, |v| v.transform())
    }

    /// Origen y giro de la sede activa en la isla.
    pub fn origin(&self) -> (Vec3, f32) {
        self.view.or(self.sport.map(venue)).map_or((Vec3::ZERO, 0.0), |v| (v.at, v.yaw))
    }

    /// De coordenadas del mundo (las de la sede activa) a coordenadas de la isla.
    pub fn to_island(&self, p: Vec3) -> Vec3 {
        self.frame().transform_point(p)
    }

    /// Y al revés.
    pub fn to_world(&self, p: Vec3) -> Vec3 {
        self.frame().compute_affine().inverse().transform_point3(p)
    }

    /// Una colocación entera, de la isla al mundo: la de un hoyo o un punto del río.
    #[cfg(test)]
    pub fn place(&self, t: Transform) -> Transform {
        let turn = self.frame().rotation.inverse();
        Transform { translation: self.to_world(t.translation), rotation: turn * t.rotation, scale: t.scale }
    }

    /// Altura del terreno en un punto del mundo.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let p = self.to_island(Vec3::new(x, 0.0, z));
        height(p.x, p.z) - self.frame().translation.y
    }

    /// Altura del agua de la bahía en un punto del mundo, con sus olas. `t` es
    /// `Time::elapsed_secs_wrapped`.
    pub fn swell(&self, x: f32, z: f32, t: f32) -> f32 {
        let p = self.to_island(Vec3::new(x, 0.0, z));
        swell(p.x, p.z, t) - self.frame().translation.y
    }

    /// Normal del terreno en un punto del mundo.
    pub fn normal(&self, x: f32, z: f32) -> Vec3 {
        let p = self.to_island(Vec3::new(x, 0.0, z));
        self.frame().rotation.inverse() * normal(p.x, p.z)
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Ground>().add_systems(Startup, spawn).init_resource::<far::Lighter>();
    // Sin tarjeta gráfica no hay nada que aligerar.
    let drawn = resource_exists::<bevy::render::renderer::RenderDevice>;
    app.add_systems(PostStartup, far::thin_out.after(TransformSystems::Propagate).run_if(drawn))
        .add_systems(PostUpdate, (far::regroup, far::lighten).chain().after(TransformSystems::Propagate).before(bevy::camera::visibility::VisibilitySystems::CalculateBounds).run_if(drawn));
    quality::plugin(app);
    life::plugin(app);
    meadow::plugin(app);
}

fn spawn(mut kit: Kit, renderer: Option<Res<bevy::render::renderer::RenderDevice>>) {
    let root = kit.root(Transform::IDENTITY);
    kit.commands.entity(root).insert((Isle, Visibility::Hidden));
    let mut kids = vec![];
    // Sin tarjeta gráfica (las partidas de prueba) no hay nada que ver.
    if renderer.is_some() {
        scene::spawn(&mut kit, &mut kids);
        build::spawn(&mut kit, &mut kids);
        flora::spawn(&mut kit, &mut kids);
        sights::spawn(&mut kit, &mut kids);
        life::spawn(&mut kit, &mut kids);
        kids.extend(sky::spawn(&mut kit));
    }
    for s in Sport::ALL {
        let mut own = vec![];
        (s.def().venue)(&mut kit, &mut own);
        let at = kit.root(venue(s).transform());
        kit.adopt(at, &own);
        kids.push(at);
    }
    kit.adopt(root, &kids);
}

/// Mapas para el sombreador: alturas con su normal y ceniza (y, bajo el agua, la espuma que
/// levanta lo que hay plantado en ella), y tipos de suelo.
pub fn maps() -> (Image, Image) {
    static DATA: LazyLock<(Vec<Vec4>, Vec<u8>)> = LazyLock::new(relief::maps);
    (float_map(DATA.0.clone(), relief::N), data_map(DATA.1.clone(), relief::SOIL))
}

/// Coloca la isla para un deporte, o la deja en su sitio con `None`, y la enseña.
pub fn settle(world: &mut World, sport: Option<Sport>) {
    place(world, Ground { sport, view: None });
}

/// Lo mismo, con el origen en un sitio cualquiera.
pub fn settle_at(world: &mut World, view: Venue) {
    place(world, Ground { sport: None, view: Some(view) });
}

fn place(world: &mut World, ground: Ground) {
    let frame = ground.frame().compute_affine().inverse();
    world.insert_resource(ground);
    let mut q = world.query_filtered::<(&mut Transform, &mut Visibility), With<Isle>>();
    for (mut t, mut v) in q.iter_mut(world) {
        *t = Transform::from_matrix(frame.into());
        *v = Visibility::Inherited;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_land() -> impl Iterator<Item = (Sport, Venue)> {
        Sport::ALL.into_iter().map(|s| (s, venue(s))).filter(|v| v.1.footing == Footing::Land)
    }

    /// Lo que se aparta de la altura prometida el suelo de una explanada.
    #[test]
    fn courts_are_flat_and_at_their_height() {
        for (s, v) in on_land() {
            let g = Ground { sport: Some(s), view: None };
            for i in -8..=8 {
                for j in -8..=8 {
                    let p = Vec2::new(i as f32, j as f32) / 8.0 * v.flat;
                    // El tiro con arco tiene un estanque en medio.
                    let (c, r) = crate::sports::archery::POND;
                    if s == Sport::Archery && ((Vec2::new(p.x, p.y - v.ahead) - c) / (r + 2.0)).length() < 1.0 {
                        continue;
                    }
                    let h = g.height(p.x, p.y - v.ahead);
                    assert!((-0.3..if s == Sport::Golf { 0.3 } else { 0.02 }).contains(&h), "{s:?} en {p}: {h}");
                }
            }
        }
        // Bajo la plataforma de esgrima, la bahía y el río hay agua de sobra.
        let deep = |p: Vec3, y: f32| y - height(p.x, p.z);
        assert!(deep(venue(Sport::Fencing).at, 0.0) > 1.0);
        let (c, r) = bay();
        for k in 0..720 {
            let a = k as f32 * 2.4;
            let p = c + Vec3::new(a.cos(), 0.0, a.sin()) * r * (k as f32 / 720.0).sqrt();
            assert!(deep(p, 0.0) > 1.2, "{p}: {}", height(p.x, p.z));
        }
        for s in [Sport::Wakeboard, Sport::WaterScooter] {
            assert!(venue(s).at.distance(c) < r);
        }
    }

    #[test]
    fn courts_do_not_overlap_nor_step_on_the_road_or_the_river() {
        // Puntos de cada explanada, con metro y medio de margen, en coordenadas de la isla.
        let grid = |v: &Venue| {
            let (t, half, ahead) = (v.transform(), v.flat, v.ahead);
            (-12..=12).flat_map(move |i| (-12..=12).map(move |j| t.transform_point(Vec3::new(i as f32 / 12.0 * half.x, 0.0, j as f32 / 12.0 * half.y - ahead)))).collect::<Vec<_>>()
        };
        for (s, v) in on_land() {
            for (o, w) in on_land().filter(|o| o.0 != s) {
                let to = w.transform().compute_affine().inverse();
                for p in grid(&v) {
                    let q = to.transform_point3(p) + Vec3::Z * w.ahead;
                    assert!(q.x.abs() > w.flat.x + 6.0 || q.z.abs() > w.flat.y + 6.0, "{s:?} pisa {o:?}");
                }
            }
            for p in grid(&v) {
                for (name, c, room) in [("río", river(), 6.0), ("carretera", road(), 5.0)] {
                    let near = c.at(c.nearest(p).0);
                    assert!(near.pos.xz().distance(p.xz()) > near.half + room, "{s:?} pisa el {name}");
                }
                if s != Sport::Golf {
                    let h = links::holes().iter().map(|h| { let n = h.fairway.nearest(p).0; h.fairway.at(n).pos.xz().distance(p.xz()) }).fold(f32::MAX, f32::min);
                    assert!(h > links::CLEAR, "{s:?} pisa el golf");
                }
            }
        }
    }

    #[test]
    fn the_river_falls_and_carries_water() {
        let r = river();
        assert!((500.0..900.0).contains(&r.length()), "{}", r.length());
        assert!(r.points.windows(2).all(|w| w[1].y <= w[0].y) && r.points[r.points.len() - 1].y.abs() < 0.01);
        for k in 0..(r.length() / 3.0) as usize {
            let s = r.at(k as f32 * 3.0);
            assert!(s.half >= 7.5);
            for side in [-0.7, 0.0, 0.7] {
                let p = s.beside(side * s.half);
                assert!(s.pos.y - height(p.x, p.z) > 0.5, "seco a {} m: {}", k * 3, height(p.x, p.z) - s.pos.y);
            }
            // Y las orillas lo contienen hasta que llega al mar.
            for side in [-1.0f32, 1.0] {
                let p = s.beside(side * (s.half + 6.5));
                assert!(k < 8 || s.pos.y < 0.6 || height(p.x, p.z) > s.pos.y + 0.1, "se sale a {} m", k * 3);
            }
        }
    }

    #[test]
    fn the_road_closes_and_stays_above_ground_and_water() {
        let r = road();
        assert!((2000.0..3600.0).contains(&r.length()), "{}", r.length());
        assert!(r.points[0].distance(r.points[r.points.len() - 1]) < 3.0);
        let mut over = 0;
        for k in 0..r.points.len() {
            let s = r.at(k as f32 * r.length() / r.points.len() as f32);
            assert!(s.pos.y > 4.0 && s.dir.y.abs() < 0.13, "cuesta de {} en {}", s.dir.y, s.pos);
            for side in [-1.0, 0.0, 1.0] {
                let p = s.beside(side * s.half);
                let h = height(p.x, p.z);
                assert!(h < s.pos.y - 0.02, "tapada en {p}: {h}");
                // En el aire, solo sobre los dos puentes.
                if h < s.pos.y - 1.0 {
                    over += 1;
                    assert!(p.z > 440.0 || river().at(river().nearest(p).0).pos.xz().distance(p.xz()) < 26.0, "vuela en {p}: {h}");
                }
            }
        }
        assert!(over > 300);
    }

    #[test]
    fn golf_holes_are_playable() {
        let holes = links::holes();
        assert_eq!(holes.iter().filter(|h| h.par == 3).count(), 13);
        for (k, h) in holes.iter().enumerate() {
            assert!((55.0..130.0).contains(&h.length()), "hoyo {}: {} m", k + 1, h.length());
            let (c, r) = h.green;
            assert!(h.pin.distance(c) < r - 2.0);
            // Greens y tees suaves, segados y fuera de la arena.
            for i in 0..60 {
                let a = i as f32 * 2.4;
                let p = c.xz() + Vec2::from_angle(a) * (r - 1.0) * (i as f32 / 60.0).sqrt();
                assert!(normal(p.x, p.y).y > 0.985, "hoyo {}: green empinado en {p}", k + 1);
                assert!(soil(p.x, p.y).mown > 0.8, "hoyo {}: {p} {:?}", k + 1, soil(p.x, p.y));
            }
            assert!(normal(h.tee.x, h.tee.z).y > 0.985, "tee {}", k + 1);
            assert!(h.fairway.points.iter().all(|p| normal(p.x, p.z).y > 0.88), "hoyo {}: cortado", k + 1);
            assert!(h.bunkers.iter().all(|(b, r)| soil(b.x, b.z).sand > 0.8 && b.distance(c) > h.green.1 + r * 0.5));
            for o in &holes[..k] {
                let gap = h.fairway.points.iter().flat_map(|p| o.fairway.points.iter().map(|q| p.xz().distance(q.xz()))).fold(f32::MAX, f32::min);
                assert!(gap > 17.0, "hoyo {}: calles a {gap} m", k + 1);
            }
        }
    }

    #[test]
    fn world_and_island_are_the_same_place() {
        for s in Sport::ALL {
            let g = Ground { sport: Some(s), view: None };
            let p = Vec3::new(3.0, 2.0, 1.0);
            assert!(g.to_island(g.to_world(p)).distance(p) < 2e-3);
            let q = g.to_island(Vec3::new(5.0, 0.0, -9.0));
            assert!((g.height(5.0, -9.0) - (height(q.x, q.z) - venue(s).at.y)).abs() < 1e-2);
            assert!(g.place(venue(s).transform()).translation.length() < 1e-2);
        }
    }

    /// Plano de la isla vista desde arriba: `MAPA=/tmp/mapa.ppm cargo test island_map -- --ignored`.
    #[test]
    #[ignore = "dibuja un archivo"]
    fn island_map() {
        let side = 1600usize;
        let mut out = format!("P6 {side} {side} 255\n").into_bytes();
        for j in 0..side {
            for i in 0..side {
                let (x, z) = ((i as f32 + 0.5) / side as f32 * 1600.0 - 800.0, (j as f32 + 0.5) / side as f32 * 1600.0 - 800.0);
                let (y, s, n) = (height(x, z), soil(x, z), normal(x, z));
                let mut c = Vec3::new(0.42, 0.66, 0.30).lerp(Vec3::new(0.16, 0.36, 0.15), s.shade);
                c = c.lerp(Vec3::new(0.62, 0.84, 0.36), (s.mown * 2.0).min(1.0)).lerp(Vec3::new(0.75, 1.0, 0.55), (s.mown * 2.0 - 1.0).max(0.0));
                c = c.lerp(Vec3::new(0.75, 0.62, 0.42), (s.trod * 2.0).min(1.0)).lerp(Vec3::new(0.85, 0.8, 0.75), (s.trod * 2.0 - 1.0).max(0.0));
                c = c.lerp(Vec3::new(0.95, 0.87, 0.65), s.sand);
                c = c.lerp(Vec3::new(0.5, 0.45, 0.4), relief::smooth(0.86, 0.7, n.y));
                c *= 0.35 + 0.8 * n.dot(Vec3::new(-0.5, 0.7, -0.5).normalize()).max(0.0);
                // Curvas de nivel cada 5 m.
                if (y / 5.0).floor() != (height(x + 1.0, z) / 5.0).floor() || (y / 5.0).floor() != (height(x, z + 1.0) / 5.0).floor() { c *= 0.75 }
                if y < 0.0 { c = Vec3::new(0.2, 0.75, 0.8).lerp(Vec3::new(0.05, 0.25, 0.5), (-y / 9.0).min(1.0)) }
                let p = Vec3::new(x, 0.0, z);
                let (s, side) = river().nearest(p);
                if side.abs() < river().at(s).half && river().at(s).pos.xz().distance(p.xz()) < 16.0 { c = Vec3::new(0.2, 0.55, 0.9) }
                let (s, side) = road().nearest(p);
                if side.abs() < road().at(s).half { c = Vec3::splat(0.25) }
                for s in Sport::ALL {
                    let v = venue(s);
                    let q = v.transform().compute_affine().inverse().transform_point3(p.with_y(v.at.y)) + Vec3::Z * v.ahead;
                    if q.x.abs() < v.flat.x && q.z.abs() < v.flat.y && (q.x.abs() > v.flat.x - 1.5 || q.z.abs() > v.flat.y - 1.5) { c = Vec3::X }
                    if p.xz().distance(v.at.xz()) < 3.0 { c = Vec3::new(1.0, 0.0, 1.0) }
                }
                out.extend(c.to_array().map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
            }
        }
        std::fs::write(std::env::var("MAPA").unwrap_or("target/mapa.ppm".into()), out).unwrap();
    }

    /// La plataforma de los premios flota: agua de sobra debajo, y ningún rincón encima.
    #[test]
    fn the_awards_deck_stands_in_open_water() {
        let v = gala();
        for k in 0..24 {
            let p = v.at + Quat::from_rotation_y(k as f32 / 24.0 * std::f32::consts::TAU) * Vec3::X * v.flat.x;
            assert!(height(p.x, p.z) < -2.0, "{p}");
        }
        let near = sights::SIGHTS.iter().find(|s| s.at().xz().distance(v.at.xz()) < 30.0);
        assert!(near.is_none(), "{:?}", near.map(|s| s.name));
    }
}
