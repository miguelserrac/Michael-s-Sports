//! Curvas suaves en el terreno: el río, la carretera, el paseo.

use bevy::prelude::*;

/// Curva suave de puntos muy seguidos, con anchura. Las distancias `s` van en metros de recorrido.
pub struct Curve {
    pub points: Vec<Vec3>,
    /// Media anchura en cada punto.
    pub half: Vec<f32>,
    /// Metros recorridos hasta cada punto; en una curva cerrada, uno más con la vuelta entera.
    along: Vec<f32>,
    pub closed: bool,
}

/// Un lugar de la curva.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub pos: Vec3,
    /// Hacia dónde sigue, unitario y con su cuesta.
    pub dir: Vec3,
    /// Media anchura.
    pub half: f32,
}

impl Spot {
    /// Horizontal, a la derecha de la marcha.
    pub fn right(&self) -> Vec3 {
        Vec3::new(-self.dir.z, 0.0, self.dir.x).normalize_or(Vec3::X)
    }

    /// Punto a `side` metros a la derecha del eje.
    pub fn beside(&self, side: f32) -> Vec3 {
        self.pos + self.right() * side
    }

    /// Colocado en el eje, mirando (−Z) hacia delante.
    pub fn transform(&self) -> Transform {
        Transform::from_translation(self.pos).looking_to(self.dir, Vec3::Y)
    }
}

impl Curve {
    /// Pasa por todos los puntos de control `(posición, media anchura)`, con uno cada `gap` metros.
    pub fn new(control: &[(Vec3, f32)], closed: bool, gap: f32) -> Self {
        let n = control.len();
        let at = |i: isize| if closed { control[i.rem_euclid(n as isize) as usize] } else { control[i.clamp(0, n as isize - 1) as usize] };
        // Primero muy fina; después se reparte a distancias iguales.
        let mut fine = vec![];
        for i in 0..if closed { n } else { n - 1 } as isize {
            let [a, b, c, d] = [-1, 0, 1, 2].map(|k| at(i + k));
            for k in 0..40 {
                let t = k as f32 / 40.0;
                let p = 0.5 * (b.0 * 2.0 + (c.0 - a.0) * t + (a.0 * 2.0 - b.0 * 5.0 + c.0 * 4.0 - d.0) * t * t + (b.0 * 3.0 - a.0 - c.0 * 3.0 + d.0) * t * t * t);
                fine.push((p, b.1 + (c.1 - b.1) * t * t * (3.0 - 2.0 * t)));
            }
        }
        fine.push(at(if closed { 0 } else { n as isize - 1 }));
        let mut total = vec![0.0f32];
        for w in fine.windows(2) {
            total.push(total[total.len() - 1] + w[0].0.distance(w[1].0));
        }
        let length = total[total.len() - 1];
        let m = (length / gap).round().max(2.0) as usize;
        let (mut points, mut half, mut j) = (vec![], vec![], 0);
        for k in 0..if closed { m } else { m + 1 } {
            let s = length * k as f32 / m as f32;
            while j + 2 < total.len() && total[j + 1] < s { j += 1 }
            let t = ((s - total[j]) / (total[j + 1] - total[j]).max(1e-6)).clamp(0.0, 1.0);
            points.push(fine[j].0.lerp(fine[j + 1].0, t));
            half.push(fine[j].1 + (fine[j + 1].1 - fine[j].1) * t);
        }
        Self { points, half, along: vec![], closed }.measured()
    }

    fn measured(mut self) -> Self {
        let n = self.points.len();
        self.along = vec![0.0];
        for i in 1..if self.closed { n + 1 } else { n } {
            self.along.push(self.along[i - 1] + self.points[i - 1].distance(self.points[i % n]));
        }
        self
    }

    /// Suaviza la altura, `times` pasadas: las cuestas no tienen escalones.
    pub fn eased(mut self, times: usize) -> Self {
        let n = self.points.len();
        for _ in 0..times {
            let y: Vec<f32> = self.points.iter().map(|p| p.y).collect();
            for i in 0..n {
                let (a, b) = if self.closed { ((i + n - 1) % n, (i + 1) % n) } else { (i.saturating_sub(1), (i + 1).min(n - 1)) };
                self.points[i].y = (y[a] + y[i] * 2.0 + y[b]) / 4.0;
            }
        }
        self.measured()
    }

    /// Nunca sube: para el agua.
    pub fn falling(mut self) -> Self {
        for i in 1..self.points.len() {
            self.points[i].y = self.points[i].y.min(self.points[i - 1].y);
        }
        self.measured()
    }

    pub fn length(&self) -> f32 {
        self.along[self.along.len() - 1]
    }

    /// Lugar a `s` metros del principio. En una curva cerrada da las vueltas que haga falta; en
    /// una abierta se queda en los extremos.
    pub fn at(&self, s: f32) -> Spot {
        let n = self.points.len();
        let s = if self.closed { s.rem_euclid(self.length()) } else { s.clamp(0.0, self.length()) };
        let i = self.along.partition_point(|a| *a <= s).clamp(1, self.along.len() - 1) - 1;
        let j = (i + 1) % n;
        let t = ((s - self.along[i]) / (self.along[i + 1] - self.along[i]).max(1e-6)).clamp(0.0, 1.0);
        let dir = self.heading(i).lerp(self.heading(j), t).normalize_or(Vec3::NEG_Z);
        Spot { pos: self.points[i].lerp(self.points[j], t), dir, half: self.half[i] + (self.half[j] - self.half[i]) * t }
    }

    fn heading(&self, i: usize) -> Vec3 {
        let n = self.points.len();
        let (a, b) = if self.closed { ((i + n - 1) % n, (i + 1) % n) } else { (i.saturating_sub(1), (i + 1).min(n - 1)) };
        (self.points[b] - self.points[a]).normalize_or(Vec3::NEG_Z)
    }

    /// Lo más cerca que pasa de un punto, sin mirar la altura: metros de recorrido y metros a la
    /// derecha del eje (negativos a la izquierda).
    pub fn nearest(&self, p: Vec3) -> (f32, f32) {
        self.search(p, 0..self.along.len() - 1)
    }

    /// Lo mismo, buscando solo cerca de donde estaba (`s` del fotograma anterior): más barato y
    /// sin saltar a otro tramo que pase al lado.
    pub fn follow(&self, p: Vec3, s: f32) -> (f32, f32) {
        let segments = self.along.len() - 1;
        let i = self.along.partition_point(|a| *a <= if self.closed { s.rem_euclid(self.length()) } else { s }).clamp(1, segments) - 1;
        let reach = ((30.0 * segments as f32 / self.length()) as usize).clamp(2, segments / 2);
        if self.closed {
            self.search(p, i + segments - reach..i + segments + reach)
        } else {
            self.search(p, i.saturating_sub(reach)..(i + reach + 1).min(segments))
        }
    }

    fn search(&self, p: Vec3, range: std::ops::Range<usize>) -> (f32, f32) {
        let n = self.points.len();
        let mut best = (f32::MAX, 0.0, 0.0);
        for i in range {
            let i = i % (self.along.len() - 1);
            let (a, b, q) = (self.points[i].xz(), self.points[(i + 1) % n].xz(), p.xz());
            let ab = b - a;
            let t = ((q - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
            let off = q - a - ab * t;
            let d = off.length_squared();
            if d < best.0 {
                best = (d, self.along[i] + (self.along[i + 1] - self.along[i]) * t, d.sqrt().copysign(ab.perp_dot(off)));
            }
        }
        (best.1, best.2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_curve_goes_round_and_finds_its_points() {
        let ring: Vec<_> = (0..12).map(|i| { let a = i as f32 / 12.0 * std::f32::consts::TAU; (Vec3::new(a.cos() * 100.0, 0.0, a.sin() * 100.0), 4.0) }).collect();
        let c = Curve::new(&ring, true, 2.0);
        assert!((c.length() - 628.0).abs() < 6.0, "{}", c.length());
        assert!(c.at(0.0).pos.distance(c.at(c.length()).pos) < 0.1 && c.at(-10.0).pos.distance(c.at(c.length() - 10.0).pos) < 0.1);
        for s in [3.0, 200.0, 625.0] {
            let spot = c.at(s);
            assert!((spot.dir.length() - 1.0).abs() < 1e-3);
            // Se recorre de +X a +Z: la derecha queda hacia el centro.
            for side in [-3.0, 3.0] {
                let p = spot.beside(side);
                assert!((p.length() < 100.0) == (side > 0.0));
                for (at, off) in [c.nearest(p), c.follow(p, s - 5.0)] {
                    assert!((at - s).abs() < 0.3 && (off - side).abs() < 0.1, "{s} {side}: {at} {off}");
                }
            }
        }
    }

    #[test]
    fn water_never_climbs() {
        let c = Curve::new(&[(Vec3::new(0.0, 5.0, 0.0), 3.0), (Vec3::new(30.0, 5.5, 0.0), 3.0), (Vec3::new(60.0, 1.0, 9.0), 5.0)], false, 1.0).eased(3).falling();
        assert!(c.points.windows(2).all(|w| w[1].y <= w[0].y));
        assert_eq!(c.at(1e9).half, 5.0);
    }
}
