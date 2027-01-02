//! Las zonas de la isla: cada una tiene su vegetación y se reconoce sin mirar el mapa.

use bevy::prelude::*;

use super::relief::{self, VOLCANO, height, noise, promenade, soil};
use super::river;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Zone {
    /// El pueblo y su paseo: jardines.
    Town,
    /// Arena, dunas y cocoteros.
    Beach,
    /// La desembocadura del río.
    Mangrove,
    /// La selva de la cascada y del meandro.
    Jungle,
    /// Los altos del norte.
    Pines,
    /// La ladera de ceniza.
    Volcano,
    /// El golf y sus praderas de flores.
    Terraces,
    /// Las ruinas: olivos y cipreses.
    Ruins,
    /// Los prados del polideportivo.
    Park,
    /// Bosque claro: lo que queda entre unas y otras.
    Woods,
}

pub fn zone(p: Vec2) -> Zone {
    let y = height(p.x, p.y);
    // Fronteras con entrantes y salientes.
    let q = p + Vec2::new(noise(p, 46.0, 301), noise(p, 46.0, 302)) * 22.0;
    // Lo que hay hasta el agua del río y lo que se levanta sobre ella.
    let (bank, over) = if (-20.0..270.0).contains(&p.x) && (-310.0..0.0).contains(&p.y) { bank(p, y) } else { (f32::MAX, 0.0) };
    if bank < 13.0 && over < 3.4 && p.y > -196.0 { return Zone::Mangrove }
    let crater = q.distance(VOLCANO);
    if crater < 185.0 && y > 62.0 { return Zone::Volcano }
    if promenade(p).is_some_and(|d| d < 112.0) { return Zone::Town }
    if bank > 46.0 && (soil(p.x, p.y).sand > 0.3 || y < 4.6) { return Zone::Beach }
    if q.x < -322.0 && (-180.0..262.0).contains(&q.y) { return Zone::Terraces }
    if q.x < -130.0 && q.y > 255.0 { return Zone::Ruins }
    if (-130.0..285.0).contains(&q.x) && (-470.0..-128.0).contains(&q.y) { return Zone::Jungle }
    if q.x > 205.0 && (-165.0..335.0).contains(&q.y) { return Zone::Park }
    if q.y < -165.0 && (q.x < -60.0 || y > 40.0) { return Zone::Pines }
    Zone::Woods
}

/// Metros hasta la orilla del río, y altura `y` sobre su agua.
pub fn bank(p: Vec2, y: f32) -> (f32, f32) {
    let at = river().at(river().nearest(Vec3::new(p.x, 0.0, p.y)).0);
    (at.pos.xz().distance(p) - at.half, y - at.pos.y)
}

/// Lo que se nota el salitre: los árboles de primera línea crecen menos.
pub fn salt(p: Vec2) -> f32 {
    relief::smooth(9.0, 2.0, height(p.x, p.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_zone_exists_and_known_places_are_in_theirs() {
        let at = |x: f32, z: f32| zone(Vec2::new(x, z));
        assert_eq!(at(-120.0, -80.0), Zone::Town);
        assert_eq!(at(40.0, -235.0), Zone::Jungle);
        assert_eq!(at(-400.0, 100.0), Zone::Terraces);
        assert_eq!(at(-260.0, 400.0), Zone::Ruins);
        assert_eq!(at(430.0, 0.0), Zone::Park);
        assert_eq!(at(-340.0, -380.0), Zone::Pines);
        assert_eq!(at(-60.0, -340.0), Zone::Volcano);
        let mut area = std::collections::HashMap::new();
        for i in -75..75 {
            for j in -75..75 {
                let p = Vec2::new(i as f32, j as f32) * 10.0;
                if height(p.x, p.y) > 1.0 { *area.entry(zone(p)).or_insert(0) += 1 }
            }
        }
        println!("{area:?}");
        assert_eq!(area.len(), 10, "{area:?}");
    }
}
