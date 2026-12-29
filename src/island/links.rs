//! El campo de golf de las terrazas: dieciocho hoyos cortos, que también sirven para el disco.
//!
//! El relieve ya lleva hechas las calles, los greens y los búnkeres (`relief`), y el suelo está
//! segado a su medida: a cada deporte le basta con poner la bandera y medir.

use std::sync::LazyLock;

use bevy::prelude::*;

use super::curve::Curve;
use super::relief;

/// Un hoyo, en coordenadas de la isla y con la altura del terreno ya puesta.
pub struct Hole {
    pub tee: Vec3,
    /// El hoyo, dentro del green.
    pub pin: Vec3,
    /// Centro y radio del green.
    pub green: (Vec3, f32),
    /// Centro y radio de cada búnker.
    pub bunkers: Vec<(Vec3, f32)>,
    pub par: u8,
    /// Eje de la calle, del tee al centro del green.
    pub fairway: Curve,
}

impl Hole {
    /// Metros del tee al hoyo en línea recta.
    pub fn length(&self) -> f32 {
        self.tee.xz().distance(self.pin.xz())
    }

    /// Colocado en el tee, mirando (−Z) a donde hay que tirar primero.
    pub fn transform(&self) -> Transform {
        let to = self.fairway.at(self.fairway.length() * if self.par > 3 { 0.6 } else { 1.0 }).pos;
        Transform::from_translation(self.tee).looking_at(to.with_y(self.tee.y), Vec3::Y)
    }
}

/// Media anchura de la calle segada y del pasillo sin árboles.
pub const MOWN: f32 = 8.5;
pub const CLEAR: f32 = 15.0;

/// Tee, codo de la calle, green, radio del green y búnkeres (metros hacia delante y a la derecha
/// del centro del green, y radio).
type Plan = ([f32; 2], Option<[f32; 2]>, [f32; 2], f32, &'static [[f32; 3]]);

const PLANS: [Plan; 18] = [
    ([-362.0, 200.0], None, [-440.0, 214.0], 8.5, &[[-2.0, 12.5, 3.6]]),
    ([-466.0, 214.0], None, [-552.0, 176.0], 8.0, &[[-9.0, -9.0, 3.4], [3.0, 12.0, 3.2]]),
    ([-576.0, 146.0], None, [-586.0, 52.0], 7.5, &[[-10.0, 7.0, 3.4]]),
    ([-556.0, 58.0], None, [-540.0, 126.0], 7.0, &[[-9.5, 5.0, 3.0], [-6.0, -9.5, 3.0]]),
    ([-514.0, 156.0], Some([-462.0, 158.0]), [-406.0, 176.0], 8.0, &[[-2.0, 12.0, 3.6]]),
    ([-382.0, 146.0], None, [-474.0, 122.0], 8.0, &[[-11.0, 0.0, 3.6]]),
    ([-508.0, 112.0], None, [-522.0, 20.0], 7.5, &[[-5.0, -11.0, 3.4], [4.0, 11.0, 3.0]]),
    ([-486.0, 22.0], None, [-474.0, 84.0], 7.0, &[[-9.5, -4.0, 3.2]]),
    ([-440.0, 106.0], None, [-364.0, 104.0], 7.5, &[[-8.0, 8.0, 3.4]]),
    ([-352.0, 66.0], Some([-400.0, 72.0]), [-444.0, 58.0], 8.0, &[[-4.0, -11.5, 3.6], [-4.0, 11.5, 3.0]]),
    ([-446.0, 22.0], None, [-356.0, 26.0], 8.0, &[[-10.5, -4.0, 3.4]]),
    ([-356.0, -14.0], Some([-416.0, -8.0]), [-470.0, -22.0], 8.5, &[[-2.0, 12.5, 3.6], [-10.0, -8.0, 3.2]]),
    ([-506.0, -30.0], None, [-590.0, -6.0], 7.5, &[[-10.0, 5.0, 3.4]]),
    ([-606.0, -44.0], None, [-596.0, -138.0], 7.5, &[[-9.0, 7.5, 3.4], [2.0, 11.0, 3.0]]),
    ([-560.0, -152.0], None, [-556.0, -66.0], 7.5, &[[-10.0, -5.0, 3.4]]),
    ([-526.0, -70.0], Some([-470.0, -62.0]), [-412.0, -56.0], 8.5, &[[-3.0, 12.5, 3.6]]),
    ([-370.0, -66.0], None, [-394.0, -140.0], 7.5, &[[-9.0, 7.0, 3.4]]),
    ([-424.0, -146.0], Some([-470.0, -118.0]), [-522.0, -118.0], 9.0, &[[-11.0, -6.0, 3.4], [-1.0, 13.0, 3.6]]),
];

/// Ejes de las calles en planta, con todo lo que hace falta para dar forma al terreno.
pub(super) struct Lie {
    pub axis: Vec<Vec2>,
    pub green: (Vec2, f32),
    pub bunkers: Vec<(Vec2, f32)>,
}

pub(super) fn lies() -> [Lie; 18] {
    PLANS.map(|(tee, bend, green, r, sand)| {
        let v = |p: [f32; 2]| Vec2::new(p[0], p[1]);
        let axis: Vec<Vec2> = [Some(v(tee)), bend.map(v), Some(v(green))].into_iter().flatten().collect();
        let ahead = (axis[axis.len() - 1] - axis[axis.len() - 2]).normalize();
        let right = Vec2::new(-ahead.y, ahead.x);
        Lie { bunkers: sand.iter().map(|[f, s, r]| (v(green) + ahead * *f + right * *s, *r)).collect(), axis, green: (v(green), r) }
    })
}

/// Los dieciocho hoyos, en orden de juego.
pub fn holes() -> &'static [Hole; 18] {
    static HOLES: LazyLock<[Hole; 18]> = LazyLock::new(|| {
        let up = |p: Vec2| Vec3::new(p.x, relief::height(p.x, p.y), p.y);
        let mut k = 0;
        lies().map(|l| {
            k += 1;
            let ahead = (l.axis[l.axis.len() - 1] - l.axis[l.axis.len() - 2]).normalize();
            // El hoyo no está en el centro: cada uno tiene su maldad.
            let off = Vec2::from_angle(k as f32 * 2.4).rotate(ahead) * l.green.1 * 0.42;
            let control: Vec<_> = l.axis.iter().map(|p| (up(*p), MOWN)).collect();
            let mut fairway = Curve::new(&control, false, 2.0);
            fairway.points.iter_mut().for_each(|p| p.y = relief::height(p.x, p.z));
            Hole {
                tee: up(l.axis[0]),
                pin: up(l.green.0 + off),
                green: (up(l.green.0), l.green.1),
                bunkers: l.bunkers.iter().map(|b| (up(b.0), b.1)).collect(),
                par: if l.axis.len() > 2 { 4 } else { 3 },
                fairway,
            }
        })
    });
    &HOLES
}
