//! El campo de verdad: cada hoyo de `island::links` con lo que hay en su suelo, sus árboles y su
//! agua, listo para que ruede una bola por él. En coordenadas de la isla.

use bevy::prelude::*;

use super::physics::{Lie, Tree, Turf};
use crate::island::links::{self, Hole};
use crate::island::{self, trunks};

/// Metros a los lados de la calle desde los que se está fuera de límites.
pub const EDGE: f32 = 42.0;

/// Cómo se llama cada hoyo.
pub const NAMES: [&str; 18] = [
    "El Saludo", "La Pasarela", "El Balcón", "La Siesta", "El Codo", "Los Bancales", "La Espuela", "El Pañuelo", "La Bajada",
    "El Peldaño", "El Tobogán", "La Escalera", "El Espejo", "El Vigía", "La Cuesta Alegre", "La Curva del Agua", "El Remanso", "El Último Baño",
];

/// Un hoyo listo para jugar.
pub struct Field {
    /// Número de hoyo, desde 0.
    #[cfg_attr(not(test), allow(dead_code))]
    pub k: usize,
    pub hole: &'static Hole,
    /// De dónde se sale: en el golf con disco, más cerca.
    pub tee: Vec3,
    /// A ras de suelo: el hoyo o el pie de la cesta.
    pub cup: Vec3,
    pub par: u8,
    trees: Vec<Tree>,
}

impl Field {
    pub fn new(k: usize) -> Self {
        let hole = &links::holes()[k];
        let near = |p: Vec3| hole.fairway.nearest(p).1.abs() < EDGE + 25.0 && p.distance(hole.tee) < hole.length() + 90.0;
        let trees = trunks().iter().filter(|t| near(t.foot)).map(|t| Tree { foot: t.foot, trunk: t.thick, crown: t.crown, radius: t.radius }).collect();
        Self { k, hole, tee: hole.tee, cup: hole.pin, par: hole.par, trees }
    }

    /// El mismo hoyo para jugarlo con disco: salida adelantada y una cesta junto al green.
    pub fn basket(k: usize) -> Self {
        let f = Self::new(k);
        let (axis, (c, r)) = (&f.hole.fairway, f.hole.green);
        let end = axis.length();
        // Entre 45 y 105 metros: con un disco no se llega más allá en dos tiros.
        let long = (end * 0.66).clamp(45.0, 105.0);
        let free = |p: Vec3, gap: f32| f.trees.iter().all(|t| t.foot.xz().distance(p.xz()) > t.radius + gap) && !matches!(f.lie(p.xz()), Lie::Water | Lie::Sand);
        let ahead = (c - axis.at(end - 10.0).pos).with_y(0.0).normalize_or(Vec3::X);
        let side = Vec3::new(-ahead.z, 0.0, ahead.x);
        let flip = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        let cup = [(1.0, 3.2), (-1.0, 3.2), (1.0, 5.0), (-1.0, 5.0), (0.5, 4.0), (-0.5, 4.0)]
            .into_iter()
            .map(|(s, out): (f32, f32)| f.ground(c + side * (s * flip * (r + out)) + ahead * 2.0))
            .find(|p| free(*p, 1.6) && f.normal(p.xz()).y > 0.93 && [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|d| f.lie(p.xz() + *d * 1.6) != Lie::Water))
            .unwrap_or(f.ground(c - ahead * 3.0));
        let tee = (0..14).flat_map(|i| [0.0, 4.0, -4.0].map(|b| (i, b))).map(|(i, b)| f.ground(axis.at(end - long + 2.0 * i as f32).beside(b))).find(|p| free(*p, 1.0)).unwrap_or(f.hole.tee);
        let par = if tee.xz().distance(cup.xz()) > 84.0 { 4 } else { 3 };
        Self { tee, cup, par, ..f }
    }

    pub fn length(&self) -> f32 {
        self.tee.xz().distance(self.cup.xz())
    }

    pub fn ground(&self, p: Vec3) -> Vec3 {
        p.with_y(self.height(p.xz()))
    }

    /// Metros en planta hasta el hoyo.
    pub fn left(&self, p: Vec3) -> f32 {
        p.xz().distance(self.cup.xz())
    }

    pub fn out(&self, p: Vec3) -> bool {
        let axis = &self.hole.fairway;
        let s = axis.nearest(p).0;
        axis.at(s).pos.xz().distance(p.xz()) > EDGE
    }

    /// Se está en el green, o tan pegado que ya se puede patear.
    pub fn putting(&self, p: Vec3) -> bool {
        let d = p.xz().distance(self.hole.green.0.xz()) - self.hole.green.1;
        d < 0.6 || d < 3.0 && matches!(self.lie(p.xz()), Lie::Fairway | Lie::Green)
    }

    /// Dónde se vuelve a poner la bola tras caer al agua o salirse: el último sitio bueno del
    /// camino, un poco más cerca de la calle.
    pub fn drop(&self, path: &[Vec3]) -> Vec3 {
        let axis = &self.hole.fairway;
        let fine = |p: Vec3| self.lie(p.xz()) != Lie::Water && !self.out(p) && self.trees.iter().all(|t| t.foot.xz().distance(p.xz()) > t.trunk + 1.2);
        for p in path.iter().rev().filter(|p| fine(**p)) {
            // Un par de metros hacia la calle, y ya en ella si estaba cerca.
            let mid = axis.at(axis.nearest(*p).0).pos;
            for step in [3.0, 5.0, 8.0, 12.0, 0.0] {
                let q = *p + (mid - *p).with_y(0.0).clamp_length_max(step);
                if fine(q) && !matches!(self.lie(q.xz()), Lie::Sand) && [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|d| self.lie(q.xz() + *d * 1.2) != Lie::Water) {
                    return self.ground(q);
                }
            }
        }
        self.tee
    }

    /// Aparta una bola pegada a un tronco, para que haya sitio para el golpe.
    pub fn nudge(&self, p: Vec3) -> Vec3 {
        match self.trees.iter().find(|t| t.foot.xz().distance(p.xz()) < t.trunk + 0.9) {
            Some(t) => self.ground(t.foot + (p - t.foot).with_y(0.0).normalize_or(Vec3::X) * (t.trunk + 1.0)),
            None => p,
        }
    }

    /// Desde cada sitio, adónde conviene tirar con un alcance de `reach` metros: a la bandera si
    /// se llega, y si no a la calle.
    pub fn target(&self, p: Vec3, reach: f32) -> Vec3 {
        if self.left(p) <= reach * 1.03 {
            return self.cup;
        }
        let axis = &self.hole.fairway;
        let s = axis.nearest(p).0;
        let mut best = axis.at(s + 10.0).pos;
        let mut to = s + 10.0;
        while to < axis.length() {
            let q = axis.at(to).pos;
            if q.xz().distance(p.xz()) > reach * 0.9 {
                break;
            }
            // Ni al agua ni pegado a ella.
            if [Vec2::ZERO, Vec2::X * 5.0, Vec2::NEG_X * 5.0, Vec2::Y * 5.0, Vec2::NEG_Y * 5.0].iter().all(|d| self.lie(q.xz() + *d) != Lie::Water) {
                best = q;
            }
            to += 2.0;
        }
        best
    }
}

impl Turf for Field {
    fn height(&self, p: Vec2) -> f32 {
        island::height(p.x, p.y)
    }

    fn normal(&self, p: Vec2) -> Vec3 {
        island::normal(p.x, p.y)
    }

    fn lie(&self, p: Vec2) -> Lie {
        if self.height(p) < 0.05 || links::ponds().iter().any(|w| w.over(p)) {
            return Lie::Water;
        }
        let s = island::soil(p.x, p.y);
        if s.sand > 0.5 {
            Lie::Sand
        } else if s.mown > 0.75 {
            if p.distance(self.hole.green.0.xz()) < self.hole.green.1 + 2.0 { Lie::Green } else { Lie::Tee }
        } else if s.mown > 0.27 {
            Lie::Fairway
        } else if s.trod > 0.3 {
            Lie::Path
        } else {
            Lie::Rough
        }
    }

    fn cup(&self) -> Option<Vec3> {
        Some(self.cup)
    }

    fn trees(&self) -> &[Tree] {
        &self.trees
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cuestas de los greens y huecos para un estanque: para mirar, no corre sola.
    #[test]
    #[ignore]
    fn survey() {
        let clock = std::time::Instant::now();
        let fields: Vec<Field> = (0..18).map(Field::new).collect();
        println!("campo en {:?}", clock.elapsed());
        let axis = |p: Vec2, k: usize| { let a = &links::holes()[k].fairway; a.at(a.nearest(Vec3::new(p.x, 0.0, p.y)).0).pos.xz().distance(p) };
        for f in &fields {
            let (c, r) = f.hole.green;
            let mut slopes: Vec<f32> = vec![];
            for i in 0..400 {
                let q = c.xz() + Vec2::from_angle(i as f32 * 2.4) * r * (i as f32 / 400.0).sqrt();
                let n = f.normal(q);
                slopes.push(n.xz().length() / n.y);
            }
            slopes.sort_by(f32::total_cmp);
            println!("hoyo {:>2}: {:.0} m, par {}, sube {:+.1} m, {} árboles, cuesta {:.3} media y {:.3} la peor; {:.3} junto al hoyo", f.k + 1, f.hole.length(), f.par, f.cup.y - f.hole.tee.y, f.trees.len(), slopes[200], slopes[399], { let n = f.normal(f.cup.xz()); n.xz().length() / n.y });
            // Sitios para el agua: sin tocar otras calles, árboles aparte.
            let mut spots = vec![];
            for along in (16..(f.hole.fairway.length() as i32 - 6)).step_by(4) {
                for side in [-26.0, -23.0, -20.0, 20.0f32, 23.0, 26.0] {
                    let p = f.hole.fairway.at(along as f32).beside(side).xz();
                    let r = side.abs() - links::MOWN - 1.0;
                    let r = r.min(13.0);
                    let clear = (0..18).filter(|k| *k != f.k).map(|k| axis(p, k)).fold(f32::MAX, f32::min) - r - links::MOWN;
                    let road = { let c = island::road(); let s = c.nearest(Vec3::new(p.x, 0.0, p.y)).0; c.at(s).pos.xz().distance(p) } - r;
                    let ys: Vec<f32> = (0..16).map(|i| f.height(p + Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_8) * (r + 1.0))).collect();
                    let drop = ys.iter().copied().fold(f32::MIN, f32::max) - ys.iter().copied().fold(f32::MAX, f32::min);
                    if clear > 1.5 && road > 12.0 && drop < 1.6 && r > 7.0 {
                        spots.push((along, side, r, drop, clear));
                    }
                }
            }
            spots.sort_by(|a, b| a.3.total_cmp(&b.3));
            for s in spots.iter().take(3) {
                println!("      agua a {} m, {:+.0} al lado, radio {:.1}, desnivel {:.2}, libre {:.1}", s.0, s.1, s.2, s.3, s.4);
            }
        }
    }
}
