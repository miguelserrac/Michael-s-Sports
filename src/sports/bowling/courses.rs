//! Las diez pistas de «Efecto y obstáculos». Cada una es una lista de piezas: con ellas se juega
//! y con ellas se dibuja, así que lo que se ve es lo que hay.

use std::f32::consts::PI;
use std::ops::Range;

use bevy::math::{Quat, Vec2, Vec3};

use super::lane::{self, GUTTER, LANE};
use super::physics::{Kind, Motion, Shape, Solid, World};

/// Media anchura de estas pistas.
pub const HALF: f32 = 1.0;
/// Radianes de un brazo del todo cruzado, y cuánto muerde aquí el efecto.
pub const AIM: f32 = 0.17;
pub const TWIST: f32 = 2.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Course {
    Barrier,
    Bridge,
    Ramp,
    Mill,
    Bank,
    Islands,
    Gates,
    Pinball,
    Slalom,
    Floors,
}

impl Course {
    pub const ALL: [Course; 10] = {
        use Course::*;
        [Barrier, Ramp, Bridge, Mill, Islands, Pinball, Gates, Bank, Slalom, Floors]
    };

    pub fn title(self) -> &'static str {
        match self {
            Course::Barrier => "La barrera",
            Course::Bridge => "El puente",
            Course::Ramp => "El salto",
            Course::Mill => "El molino",
            Course::Bank => "Por la banda",
            Course::Islands => "El lago",
            Course::Gates => "Las compuertas",
            Course::Pinball => "El billar loco",
            Course::Slalom => "El eslalon",
            Course::Floors => "Dos pisos",
        }
    }

    /// Qué hay que hacer, en pocas palabras.
    pub fn hint(self) -> &'static str {
        match self {
            Course::Barrier => "Rodéala con efecto",
            Course::Bridge => "Recta y sin temblar",
            Course::Ramp => "¡Dale fuerte!",
            Course::Mill => "Espera a que pase el aspa",
            Course::Bank => "Rebota en la pared",
            Course::Islands => "Bordea el agua con efecto",
            Course::Gates => "Busca el hueco",
            Course::Pinball => "Con fuerza y a rebotar",
            Course::Slalom => "Una curva grande",
            Course::Floors => "Sube y cae por el hueco",
        }
    }

    /// Altura a la que están los bolos.
    pub fn deck(self) -> f32 {
        if self == Course::Ramp { 0.30 } else { 0.0 }
    }

    pub fn solids(self) -> Vec<Solid> {
        let mut s = vec![];
        match self {
            Course::Barrier => {
                s.extend(lane::solids(HALF, Kind::Dry, -1.0..LANE));
                s.push(block(-0.22..0.22, 8.6..8.9, 0.0..0.42));
            }
            Course::Bridge => {
                s.extend(lane_part(HALF, -1.0..4.0, true));
                s.push(boards(-0.34..0.34, 4.0..14.0, 0.0));
                s.extend(lane_part(HALF, 14.0..LANE + lane::DECK, true));
                s.extend(lane::finish(HALF, LANE));
            }
            Course::Ramp => {
                s.extend(lane_part(HALF, -1.0..8.0, true));
                s.extend(slope(HALF, 8.0..10.6, 0.0, 0.56));
                s.push(boards(-HALF..HALF, 12.0..LANE + lane::DECK, 0.30));
                s.extend(rails(HALF, 7.6..LANE - 0.7, 0.95));
                s.extend(lane::finish(HALF, LANE));
            }
            Course::Mill => {
                s.extend(lane::solids(HALF, Kind::Dry, -1.0..LANE));
                s.extend(blades(Vec3::new(0.0, 1.75, -9.5), 1.62, 1.15));
            }
            Course::Bank => {
                s.push(boards(-1.2..1.2, -1.0..LANE + lane::DECK, 0.0));
                s.extend(rails(1.2, -1.0..LANE - 0.7, 0.34));
                s.extend(lane::finish(1.2 - GUTTER, LANE));
                // Una pared tapa el camino recto: hay que entrar por la banda.
                s.push(block(-0.55..0.55, 9.6..9.9, 0.0..0.42));
            }
            Course::Islands => {
                s.extend(lane_part(1.3, -1.0..5.0, false));
                for k in [-1.0f32, 1.0] {
                    s.push(boards(if k < 0.0 { -1.3..-0.32 } else { 0.32..1.3 }, 5.0..12.0, 0.0));
                }
                s.extend(lane_part(1.3, 12.0..LANE + lane::DECK, false));
                s.extend(rails(1.3, -1.0..LANE - 0.7, 0.20));
                s.extend(lane::finish(1.3 - GUTTER, LANE));
            }
            Course::Gates => {
                s.extend(lane::solids(HALF, Kind::Dry, -1.0..LANE));
                for (k, d) in [(1.0, 7.0), (-1.0, 12.0)] {
                    for side in [-1.0f32, 1.0] {
                        let at = Vec3::new(side * 0.98, 0.24, -d);
                        s.push(Solid::new(Kind::Bumper, Shape::Box(Vec3::new(0.50, 0.22, 0.07)), at).moving(Motion::Swing { way: Vec3::X * 0.52 * k, rate: 1.5, phase: 0.0 }));
                    }
                }
            }
            Course::Pinball => {
                s.push(boards(-1.3..1.3, -1.0..LANE + lane::DECK, 0.0));
                s.extend(rails(1.3, -1.0..LANE - 0.7, 0.34));
                s.extend(lane::finish(1.3 - GUTTER, LANE));
                for (x, d) in [(-0.48, 6.0), (0.48, 6.0), (-0.9, 8.4), (0.9, 8.4), (0.13, 10.4)] {
                    s.push(Solid::new(Kind::Bumper, Shape::Post(0.12, 0.22), Vec3::new(x, 0.22, -d)));
                }
                // Un embudo la devuelve al centro.
                for k in [-1.0f32, 1.0] {
                    let (a, b) = (Vec2::new(1.34, 11.6), Vec2::new(0.42, 16.6));
                    let (mid, d) = ((a + b) / 2.0, b - a);
                    s.push(Solid::new(Kind::Bumper, Shape::Box(Vec3::new(0.05, 0.17, d.length() / 2.0)), Vec3::new(k * mid.x, 0.17, -mid.y)).turned(Quat::from_rotation_y(-k * d.x.atan2(d.y))));
                }
            }
            Course::Slalom => {
                s.extend(lane::solids(1.2, Kind::Dry, -1.0..LANE));
                s.push(block(-1.2..-0.30, 4.2..4.4, 0.0..0.36));
                s.push(block(0.80..1.2, 4.2..4.4, 0.0..0.36));
                s.push(block(-1.2..0.08, 9.0..9.2, 0.0..0.36));
                s.push(block(0.60..1.2, 14.6..14.8, 0.0..0.36));
            }
            Course::Floors => {
                s.extend(lane::solids(1.2, Kind::Dry, -1.0..LANE));
                // Rampa hasta el piso de arriba, que tiene un hueco; pasado el hueco, un tope.
                s.extend(slope(0.72, 4.4..7.4, 0.0, 0.78));
                s.push(boards_thin(-0.72..0.72, 7.4..10.4, 0.78));
                s.extend(rails_at(0.72, 4.4..13.4, 0.78..1.06));
                s.push(block(-0.82..0.82, 13.2..13.4, 0.62..1.75));
            }
        }
        s
    }

    pub fn pins(self) -> Vec<Vec2> {
        lane::ten()
    }

    pub fn world(self) -> World {
        let mut w = World::new(self.solids());
        (w.deck, w.twist, w.tilt) = (self.deck(), TWIST, if self == Course::Pinball { 2.4 } else { 0.35 });
        w.rack(&self.pins());
        w
    }

    /// ¿Ha pasado la bola por el camino secreto? Solo cuenta en la última pista.
    pub fn by_the_back(self, at: Vec3) -> bool {
        self == Course::Floors && at.y < 0.3 && (7.6..13.0).contains(&-at.z) && at.x.abs() > 0.8
    }
}

/// Tablas a la altura `y`, entre dos `x` y dos distancias.
fn boards(x: Range<f32>, along: Range<f32>, y: f32) -> Solid {
    Solid::slab(Kind::Dry, Vec3::new(x.start, y - 0.3, -along.start), Vec3::new(x.end, y, -along.end))
}

fn boards_thin(x: Range<f32>, along: Range<f32>, y: f32) -> Solid {
    Solid::slab(Kind::Dry, Vec3::new(x.start, y - 0.06, -along.start), Vec3::new(x.end, y, -along.end))
}

fn block(x: Range<f32>, along: Range<f32>, y: Range<f32>) -> Solid {
    Solid::slab(Kind::Bumper, Vec3::new(x.start, y.start, -along.start), Vec3::new(x.end, y.end, -along.end))
}

/// Tramo de pista, con sus canalones si se quiere.
fn lane_part(half: f32, along: Range<f32>, gutters: bool) -> Vec<Solid> {
    let v = Vec3::new;
    let mut s = vec![boards(-half..half, along.clone(), 0.0)];
    for k in [-1.0f32, 1.0].into_iter().filter(|_| gutters) {
        s.push(Solid::slab(Kind::Gutter, v(k * half, -0.3, -along.start), v(k * (half + GUTTER), -0.09, -along.end)));
        s.push(Solid::slab(Kind::Wall, v(k * (half + GUTTER), -0.3, -along.start), v(k * (half + GUTTER + 0.06), 0.06, -along.end)));
    }
    s
}

/// Bandas a los lados, de altura `h`, en las que rebota la bola.
fn rails(half: f32, along: Range<f32>, h: f32) -> Vec<Solid> {
    rails_at(half, along, 0.0..h)
}

fn rails_at(half: f32, along: Range<f32>, y: Range<f32>) -> Vec<Solid> {
    [-1.0f32, 1.0].map(|k| Solid::slab(Kind::Bumper, Vec3::new(k * half, y.start - 0.3, -along.start), Vec3::new(k * (half + 0.10), y.end, -along.end))).to_vec()
}

/// Cuesta que sube de `low` a `high`. El arranque se suaviza con un tramo a media pendiente.
fn slope(half: f32, along: Range<f32>, low: f32, high: f32) -> Vec<Solid> {
    let (len, rise) = (along.end - along.start, high - low);
    let (a, b, c) = (Vec2::new(along.start, low), Vec2::new(along.start + len * 0.32, low + rise * 0.16), Vec2::new(along.end, high));
    [(a, b), (b, c)].map(|(p, q)| {
        let (mid, d) = ((p + q) / 2.0, q - p);
        let rot = Quat::from_rotation_x(d.y.atan2(d.x));
        let half = Vec3::new(half, 0.05, d.length() / 2.0 + 0.01);
        Solid::new(Kind::Dry, Shape::Box(half), Vec3::new(0.0, mid.y, -mid.x) - rot * Vec3::Y * 0.05).turned(rot)
    }).to_vec()
}

/// Aspas de molino que giran cruzando la pista.
fn blades(hub: Vec3, long: f32, rate: f32) -> Vec<Solid> {
    let turn = Motion::Turn { pivot: hub, axis: Vec3::Z, rate };
    (0..4).map(|k| {
        let q = Quat::from_rotation_z(k as f32 * PI / 2.0);
        Solid::new(Kind::Bumper, Shape::Box(Vec3::new(0.17, long / 2.0 - 0.15, 0.04)), hub + q * Vec3::Y * (long / 2.0 + 0.15)).turned(q).moving(turn)
    }).collect()
}
