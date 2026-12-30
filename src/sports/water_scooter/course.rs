//! Los tres recorridos de la bahía: por dónde van, sus boyas, rampas, olas y burbujas de turbo.
//! En coordenadas de la sede: el origen es la salida y se empieza hacia −Z.

use bevy::prelude::*;

use super::physics::{Ramp, Roller, right};
use crate::island::{Curve, sights::SIGHTS};
use crate::play::race::Track;

/// Boya que hay que pasar por su lado: la roja, por la derecha; la amarilla, por la izquierda.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Buoy {
    /// Metros desde la salida, dentro de una vuelta, y metros a la derecha del eje.
    pub s: f32,
    pub side: f32,
    pub red: bool,
    pub at: Vec3,
}

impl Buoy {
    /// 1 si se pasa por su derecha; -1 si por la izquierda.
    pub fn way(&self) -> f32 {
        if self.red { 1.0 } else { -1.0 }
    }
}

pub struct Course {
    pub track: Track,
    pub buoys: Vec<Buoy>,
    pub ramps: Vec<Ramp>,
    pub rollers: Vec<Roller>,
    /// Burbujas que cargan el turbo.
    pub bubbles: Vec<Vec3>,
    /// Lo que está plantado en la bahía, con su radio: se bordea.
    pub rocks: Vec<(Vec3, f32)>,
    /// Todos contra todos, a vueltas.
    pub race: bool,
    /// La punta de la CPU en fácil, medio, difícil y campeona. Sale de `skis_balance`.
    pub pace: [f32; 4],
}

/// De la isla a la sede.
pub fn from_island(p: Vec3) -> Vec3 {
    Vec3::new(-p.x, p.y, 80.0 - p.z)
}

/// Centro y radio del agua en la que se puede correr.
pub fn bay() -> (Vec3, f32) {
    let (c, r) = crate::island::bay();
    (from_island(c), r)
}

/// Media anchura del canal que se dibuja en el mapa y del que no sale la CPU.
const HALF: f32 = 12.0;

type Path = &'static [(f32, f32)];

const JETTY: Path = &[
    (0.0, 0.0), (8.0, -55.0), (25.0, -105.0), (70.0, -130.0), (112.0, -165.0), (95.0, -220.0), (32.0, -230.0), (-28.0, -205.0), (-78.0, -228.0),
    (-122.0, -185.0), (-112.0, -130.0), (-88.0, -88.0), (-112.0, -42.0), (-92.0, 14.0), (-48.0, 24.0), (-24.0, 42.0), (-3.0, 28.0),
];
const BRIDGE: Path = &[
    (0.0, 0.0), (-6.0, -50.0), (10.0, -100.0), (-6.0, -150.0), (-20.0, -195.0), (-70.0, -205.0), (-110.0, -207.0), (-98.0, -243.0), (-48.0, -245.0),
    (0.0, -225.0), (60.0, -215.0), (118.0, -205.0), (140.0, -150.0), (112.0, -110.0), (128.0, -60.0), (95.0, -8.0), (52.0, 18.0), (24.0, 38.0), (3.0, 26.0),
];
const LOOP: Path = &[(0.0, 0.0), (-2.0, -45.0), (8.0, -95.0), (46.0, -120.0), (82.0, -98.0), (64.0, -58.0), (52.0, -22.0), (56.0, 16.0), (26.0, 36.0), (3.0, 24.0)];

/// Recorrido de cada opción: los dos eslálones y la carrera a tres vueltas.
pub fn course(option: usize) -> Course {
    let (path, laps) = [(JETTY, 1), (BRIDGE, 1), (LOOP, 3)][option.min(2)];
    let control: Vec<(Vec3, f32)> = path.iter().map(|(x, z)| (Vec3::new(*x, 0.0, *z), HALF)).collect();
    let track = Track::new(Curve::new(&control, true, 2.0), laps);
    let race = option == 2;
    let spot = |s: f32, side: f32| track.at(s).beside(side);
    let len = track.lap_length();
    // Metro y lado de cada rampa; metro de cada ola.
    let (ramps, rollers): (&[(f32, f32)], &[f32]) = match option {
        0 => (&[(0.185, 0.0), (0.545, 0.0), (0.80, 0.0)], &[0.10, 0.30, 0.40, 0.47, 0.67, 0.735]),
        1 => (&[(0.165, 0.0), (0.44, 0.0), (0.545, 0.0), (0.83, 0.0)], &[0.08, 0.24, 0.40, 0.50, 0.66, 0.72]),
        _ => (&[(0.17, -3.2), (0.665, 3.2)], &[0.085, 0.55, 0.60]),
    };
    let ramps: Vec<(f32, f32)> = ramps.iter().map(|(k, side)| (k * len, *side)).collect();
    let mut buoys = vec![];
    if race {
        // Una por dentro de cada curva: no se puede atajar.
        let n = (len / 40.0).round() as usize;
        for k in 1..n {
            let s = k as f32 * len / n as f32;
            let bend = track.at(s - 16.0).dir.xz().angle_to(track.at(s + 16.0).dir.xz());
            if bend.abs() > 0.16 && ramps.iter().all(|r| !(-13.0..42.0).contains(&(s - r.0))) {
                let side = bend.signum() * 5.0;
                buoys.push(Buoy { s, side, red: side < 0.0, at: spot(s, side) });
            }
        }
    } else {
        // En zigzag, cada vez más abierto.
        let (gap, wide) = if option == 0 { (46.0, 3.0) } else { (44.0, 4.2) };
        let (mut s, mut red) = (48.0, true);
        while s < len - 34.0 {
            if let Some(r) = ramps.iter().find(|r| (-24.0..45.0).contains(&(s - r.0))) {
                // La rampa ocupa el sitio de una boya, y se cae al agua con tiempo para la otra.
                s = r.0 + 46.0;
                continue;
            }
            // En las curvas cerradas el zigzag se estrecha: ya hay bastante con la curva.
            let bend = track.at(s - 18.0).dir.xz().angle_to(track.at(s + 18.0).dir.xz()).abs();
            let side = (0.6 + wide * (s / len).powf(0.7) * (1.0 - bend).max(0.2)) * if red { 1.0 } else { -1.0 };
            buoys.push(Buoy { s, side, red, at: spot(s, side) });
            red = !red;
            s += gap;
        }
    }
    let rollers = rollers.iter().enumerate().flat_map(|(k, u)| {
        let p = track.at(u * len);
        [0.0, 0.5].map(|half| Roller { at: p.pos, dir: -p.dir, phase: k as f32 * 0.37 + half })
    }).collect();
    // Tras cada rampa hay una burbuja en el aire; las demás, de tres en tres, a los lados.
    let mut bubbles: Vec<Vec3> = ramps.iter().map(|(s, side)| spot(s + 10.0, *side) + Vec3::Y * 2.3).collect();
    let rows: &[f32] = if race { &[0.30, 0.47, 0.88] } else { &[0.14, 0.36, 0.62, 0.92] };
    for (k, u) in rows.iter().enumerate() {
        for j in 0..3 {
            let side = if race { (j as f32 - 1.0) * 4.0 } else { (k % 2) as f32 * 4.0 - 2.0 };
            bubbles.push(spot(u * len + if race { 0.0 } else { j as f32 * 5.0 }, side) + Vec3::Y * 0.9);
        }
    }
    let ramps = ramps.iter().map(|(s, side)| { let p = track.at(*s); Ramp { at: p.beside(*side).with_y(0.0), dir: p.dir } }).collect();
    Course { track, buoys, ramps, rollers, bubbles, rocks: rocks(), race, pace: [[0.525, 0.62, 0.73, 0.92], [0.50, 0.69, 0.86, 0.92], [0.61, 0.785, 0.88, 0.96]][option.min(2)] }
}

/// Los rincones de la bahía que asoman del agua, y las plataformas del público.
fn rocks() -> Vec<(Vec3, f32)> {
    let (c, r) = bay();
    let mut v: Vec<(Vec3, f32)> = SIGHTS.iter()
        .filter(|s| ["Pato Hinchable", "Sirena de la Boya", "Periscopio Curioso", "Boya Campanera", "Serpiente de la Bahía"].contains(&s.name))
        .map(|s| (from_island(s.at()).with_y(0.0), match s.name { "Pato Hinchable" => 5.0, "Serpiente de la Bahía" => 8.0, _ => 2.4 }))
        .collect();
    v.push((from_island(crate::island::venue(crate::catalog::Sport::Fencing).at).with_y(0.0), 15.0));
    v.extend(STANDS.map(|(x, z)| (Vec3::new(x, 0.0, z), 8.0)));
    // Los catamaranes con el público del wakeboard, en metros de la isla.
    v.extend([(-20.0, 250.0), (22.0, 192.0), (-82.0, 122.0)].map(|(x, z)| (from_island(Vec3::new(x, 0.0, z)), 5.0)));
    debug_assert!(v.iter().filter(|p| p.0.distance(c) < r).count() > 4);
    v
}

/// Plataformas flotantes con gente, a los lados de la salida.
pub const STANDS: [(f32, f32); 2] = [(-27.0, -8.0), (26.0, -12.0)];

impl Course {
    /// Dónde poner la línea de luz que enseña por qué lado se pasa una boya: del centro de la
    /// boya hacia fuera.
    pub fn door(&self, b: &Buoy) -> Vec3 {
        right(self.track.at(b.s).dir) * b.way()
    }

    /// Sitio ideal (metros a la derecha) en el metro `s` de una vuelta, dejando `room` a cada
    /// boya. `next` es la boya que toca.
    pub fn ideal(&self, s: f32, next: usize, room: f32) -> f32 {
        let n = self.buoys.len();
        let len = self.track.lap_length();
        let want = |b: &Buoy| if self.race { b.side + b.way() * (room + 1.0) } else { b.side + b.way() * room };
        // La carrera va suelta por el centro si no hay boya cerca.
        let (b, a) = (&self.buoys[next % n], &self.buoys[(next + n - 1) % n]);
        let gap = (b.s - a.s).rem_euclid(len).max(1.0);
        let k = ((s - a.s).rem_euclid(len) / gap).clamp(0.0, 1.0);
        let k = if (s - a.s).rem_euclid(len) > gap + 20.0 { 0.0 } else { k };
        // Una rampa entre las dos se toma por el centro.
        let (wa, wb) = (want(a), want(b));
        let base = wa + (wb - wa) * k * k * (3.0 - 2.0 * k);
        self.ramps.iter().fold(base, |v, r| {
            let (rs, side) = self.track.curve.nearest(r.at);
            let d = (s - rs + len / 2.0).rem_euclid(len) - len / 2.0;
            let near = 1.0 - ((d.abs() - 9.0) / 12.0).clamp(0.0, 1.0);
            v + (side - v) * near
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn courses_stay_in_the_bay_and_clear_of_everything() {
        let (c, r) = bay();
        for option in 0..3 {
            let k = course(option);
            let len = k.track.lap_length();
            println!("{option}: {len:.0} m, {} boyas, {} olas", k.buoys.len(), k.rollers.len());
            assert!((330.0..1000.0).contains(&len));
            assert!(k.track.at(0.0).dir.z < -0.95, "se sale hacia −Z");
            for s in 0..len as usize {
                let p = k.track.at(s as f32);
                assert!(p.pos.distance(c) < r - 6.0, "{option} {s}: {}", p.pos.distance(c));
                for (at, q) in &k.rocks {
                    assert!(p.pos.distance(*at) > q + 9.0, "{option}: {s} m a {} de {at}", p.pos.distance(*at));
                }
            }
            for b in &k.buoys {
                assert!(k.ramps.iter().all(|r| r.at.distance(b.at) > 9.0), "{option} {b:?}");
                // La boya está donde dice, y no la confunde otro tramo.
                let (s, side) = k.track.curve.nearest(b.at);
                assert!((s - b.s).abs() < 1.5 && (side - b.side).abs() < 0.3, "{option} {b:?} {s} {side}");
            }
            assert!(k.buoys.windows(2).all(|w| w[1].s - w[0].s > 25.0));
        }
        assert!(course(0).buoys.len() >= 12 && course(1).buoys.len() >= 13 && course(2).buoys.len() >= 4);
    }
}
