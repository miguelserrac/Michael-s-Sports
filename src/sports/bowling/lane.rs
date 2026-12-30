//! Medidas y piezas de una pista: tablas, canalones, paredes y foso.

use std::ops::Range;

use bevy::math::{Vec2, Vec3};

use super::physics::{Kind, Solid};

/// Media anchura de una pista normal, y de cada canalón.
pub const HALF: f32 = 0.53;
pub const GUTTER: f32 = 0.24;
/// Metros de la línea de falta al primer bolo.
pub const LANE: f32 = 18.3;
/// Lo que siguen las tablas detrás del primer bolo, y el fondo del foso.
pub const DECK: f32 = 1.05;
pub const PIT: f32 = 2.2;
/// Separación de los bolos en una fila, y de una fila a otra.
pub const GAP: f32 = 0.305;
pub const ROW: f32 = 0.264;

/// Triángulo de bolos con `rows` filas, el primero en `front`.
pub fn triangle(rows: usize, front: Vec2) -> Vec<Vec2> {
    (0..rows).flat_map(|r| (0..=r).map(move |i| front + Vec2::new((i as f32 - r as f32 / 2.0) * GAP, -(r as f32) * ROW))).collect()
}

/// Los diez de siempre.
pub fn ten() -> Vec<Vec2> {
    triangle(4, Vec2::new(0.0, -LANE))
}

/// Tablas de `half` a cada lado, por el tramo `along` (metros desde la falta), con sus canalones,
/// las paredes de los bolos y el foso detrás.
pub fn solids(half: f32, boards: Kind, along: Range<f32>) -> Vec<Solid> {
    let v = Vec3::new;
    let end = -along.end - DECK;
    let mut s = vec![Solid::slab(boards, v(-half, -0.3, -along.start), v(half, 0.0, end))];
    s.extend(finish(half, along.end));
    for k in [-1.0f32, 1.0] {
        s.push(Solid::slab(Kind::Gutter, v(k * half, -0.3, -along.start), v(k * (half + GUTTER), -0.09, end)));
        s.push(Solid::slab(Kind::Wall, v(k * (half + GUTTER), -0.3, -along.start), v(k * (half + GUTTER + 0.06), 0.06, -along.end + 0.7)));
    }
    s
}

/// Paredes junto a los bolos y foso, para el final de cualquier pista.
pub fn finish(half: f32, front: f32) -> Vec<Solid> {
    let v = Vec3::new;
    let (side, end, back) = (half + GUTTER, -front - DECK, -front - PIT);
    let mut s = vec![
        Solid::slab(Kind::Pit, v(-side - 0.1, -0.6, end), v(side + 0.1, -0.30, back - 0.5)),
        Solid::slab(Kind::Pit, v(-side - 0.1, -0.6, back), v(side + 0.1, 1.6, back - 0.5)),
    ];
    for k in [-1.0f32, 1.0] {
        s.push(Solid::slab(Kind::Wall, v(k * side, -0.6, -front + 0.7), v(k * (side + 0.10), 1.1, back - 0.5)));
    }
    s
}

/// Media anchura de la pista de los cien bolos.
pub const WIDE: f32 = 1.85;

/// Cien bolos, más juntos que los de siempre para que caigan en cascada: trece filas en
/// triángulo y una última de nueve.
pub fn hundred() -> Vec<Vec2> {
    let row = |r: usize, n: usize| (0..n).map(move |i| Vec2::new((i as f32 - (n - 1) as f32 / 2.0) * TIGHT.0, -LANE - r as f32 * TIGHT.1));
    (0..13).flat_map(|r| row(r, r + 1)).chain(row(13, 9)).collect()
}

const TIGHT: (f32, f32) = (0.255, 0.221);

/// Metros del primer bolo al fondo de los cien.
pub const DEEP: f32 = 13.0 * TIGHT.1;

/// La pista de los cien, entera.
pub fn hundred_solids() -> Vec<Solid> {
    solids(WIDE, Kind::Lane, -1.0..LANE + DEEP)
}
