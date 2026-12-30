//! Encuadres de la isla: los usan los fondos de los menús y las capturas `isla-<nombre>`.

use bevy::prelude::*;

use crate::catalog::Sport;

pub struct View {
    pub name: &'static str,
    /// Sede en cuyas coordenadas están el ojo y el punto de mira; sin ella, las de la isla.
    pub at: Option<Sport>,
    pub eye: [f32; 3],
    pub look: [f32; 3],
    pub fov: f32,
}

/// Ojo, punto de mira y ángulo de una vista de la isla.
pub fn named(name: &str) -> (Vec3, Vec3, f32) {
    let v = VIEWS.iter().find(|v| v.name == name).unwrap_or(&VIEWS[0]);
    (v.eye.into(), v.look.into(), v.fov)
}

/// Lo mismo, en la sede de un deporte y en sus coordenadas.
pub fn court(s: Sport) -> (Vec3, Vec3, f32) {
    let v = VIEWS.iter().find(|v| v.at == Some(s));
    v.map_or((Vec3::new(0.0, 230.0, 640.0), Vec3::new(0.0, 60.0, 0.0), 0.8), |v| (v.eye.into(), v.look.into(), v.fov))
}

const fn isle(name: &'static str, eye: [f32; 3], look: [f32; 3], fov: f32) -> View {
    View { name, at: None, eye, look, fov }
}

const fn site(name: &'static str, s: Sport, eye: [f32; 3], look: [f32; 3], fov: f32) -> View {
    View { name, at: Some(s), eye, look, fov }
}

pub const VIEWS: &[View] = &[
    isle("sur", [180.0, 260.0, 980.0], [0.0, 20.0, 60.0], 0.72),
    isle("cenital", [0.0, 1500.0, 20.0], [0.0, 0.0, 0.0], 0.95),
    isle("norte", [-620.0, 230.0, -760.0], [0.0, 30.0, -60.0], 0.75),
    isle("bahia", [-60.0, 46.0, 380.0], [10.0, 40.0, -120.0], 0.8),
    isle("cascada", [62.0, 26.0, -196.0], [-10.0, 36.0, -290.0], 0.85),
    isle("rio", [150.0, 40.0, -110.0], [120.0, 4.0, -230.0], 0.9),
    isle("contraluz", [133.0, 30.0, -171.0], [158.0, 4.0, -118.0], 0.9),
    isle("volcan", [170.0, 190.0, -240.0], [-60.0, 130.0, -440.0], 0.8),
    isle("terrazas", [-290.0, 95.0, 210.0], [-480.0, 24.0, 20.0], 0.85),
    isle("pueblo", [-40.0, 26.0, 40.0], [-190.0, 6.0, -70.0], 0.8),
    isle("embarcadero", [-96.0, 9.0, -6.0], [-168.0, 5.0, -44.0], 0.8),
    isle("plaza", [-30.0, 5.1, -58.6], [-30.0, 4.3, -69.0], 0.6),
    isle("paseo", [40.0, 12.0, 10.0], [-60.0, 6.0, -70.0], 0.85),
    isle("polideportivo", [250.0, 80.0, 250.0], [440.0, 5.0, 60.0], 0.85),
    isle("ruinas", [-120.0, 30.0, 420.0], [-250.0, 12.0, 350.0], 0.85),
    isle("puente", [-250.0, 40.0, 560.0], [60.0, 20.0, 450.0], 0.8),
    isle("faro", [760.0, 46.0, 330.0], [640.0, 26.0, 190.0], 0.8),
    isle("playa", [214.0, 5.0, 262.0], [260.0, 3.0, 150.0], 0.9),
    isle("acantilado", [-740.0, 24.0, -40.0], [-600.0, 22.0, -160.0], 0.85),
    site("bolos", Sport::Bowling, [0.0, 2.2, 5.0], [0.0, 2.2, -12.0], 0.8),
    site("ping-pong", Sport::TableTennis, [0.0, 2.6, 6.0], [0.0, 1.4, -4.0], 0.8),
    site("tenis", Sport::Tennis, [0.0, 7.0, 22.0], [0.0, 2.0, -8.0], 0.75),
    site("baloncesto", Sport::Basketball, [0.0, 3.0, 12.0], [0.0, 2.6, -8.0], 0.8),
    site("boxeo", Sport::Boxing, [0.0, 3.0, 10.0], [0.0, 2.0, -6.0], 0.8),
    site("beisbol", Sport::Baseball, [0.0, 3.4, 9.0], [0.0, 4.0, -30.0], 0.8),
    site("arco", Sport::Archery, [0.0, 2.2, 5.0], [0.0, 2.6, -30.0], 0.8),
    site("esgrima", Sport::Fencing, [0.0, 3.2, 9.0], [0.0, 2.0, -6.0], 0.8),
    site("golf", Sport::Golf, [0.0, 3.0, 6.0], [0.0, 1.0, -40.0], 0.8),
    site("disco", Sport::Disc, [0.0, 2.6, 6.0], [0.0, 3.0, -30.0], 0.8),
    site("piragua", Sport::Canoe, [0.0, 3.0, 7.0], [0.0, 1.0, -14.0], 0.8),
    site("wakeboard", Sport::Wakeboard, [0.0, 3.0, 9.0], [0.0, 3.0, -30.0], 0.8),
    site("moto", Sport::WaterScooter, [0.0, 3.0, 9.0], [0.0, 3.0, -30.0], 0.8),
    site("ciclismo", Sport::Cycling, [0.0, 3.0, 8.0], [0.0, 2.0, -14.0], 0.8),
];
