//! Las tres etapas: qué trozo de la carretera de la costa se corre y dónde están los botellines.

use bevy::prelude::*;

use crate::island::{Curve, Spot, road};
use crate::play::race::{Line, Track};

/// Lo que se deja libre hasta el bordillo.
pub const MARGIN: f32 = 0.55;

/// Metros de la carretera en los que sale y llega cada etapa: el 0 es la mitad del puente. La
/// segunda acaba en alto, en el mirador del molino.
const STAGES: [(f32, f32); 3] = [(-470.0, 800.0), (300.0, 2060.0), (0.0, 2950.0)];

/// Un botellín flotando sobre la calzada: metros desde la salida y metros a la derecha del eje.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bottle {
    pub done: f32,
    pub side: f32,
}

pub struct Course {
    pub track: Track,
    pub bottles: Vec<Bottle>,
    /// La buena trazada.
    line: Line,
    /// Giro (1/radio, positivo a la derecha) y cuesta, cada `GAP` metros desde la salida.
    shape: Vec<(f32, f32)>,
}

const GAP: f32 = 4.0;
/// Lo que se mide por delante de la meta, para rodar después.
const AFTER: f32 = 160.0;

/// La carretera, en las coordenadas que se le digan.
fn lane(place: &dyn Fn(Vec3) -> Vec3) -> Curve {
    let r = road();
    let points: Vec<(Vec3, f32)> = r.points.iter().zip(&r.half).map(|(p, h)| (place(*p), *h)).collect();
    Curve::new(&points, true, 2.0)
}

impl Course {
    pub fn new(option: usize, place: &dyn Fn(Vec3) -> Vec3) -> Self {
        let curve = lane(place);
        let (from, to) = STAGES[option.min(STAGES.len() - 1)];
        // La vuelta entera mide lo que mida la carretera.
        let to = if to - from > 2900.0 { from + curve.length() } else { to };
        let line = Line::new(&curve, 1.0, 9.0, 30.0, 6.0);
        let track = Track::stretch(curve, from, to);
        let bend = |s: f32| {
            let (a, b) = (track.at(s - 7.0), track.at(s + 7.0));
            (a.dir.xz().angle_to(b.dir.xz()) / 14.0, track.at(s).dir.y)
        };
        let shape = (0..((track.length + AFTER) / GAP) as usize + 2).map(|k| bend(k as f32 * GAP)).collect();
        // Uno cada 230 m, más o menos, de lado a lado; en las cuestas arriba es cuando más se agradecen.
        let n = (track.length / 230.0).round().max(3.0) as usize;
        let bottles = (0..n)
            .map(|k| Bottle { done: track.length * (k as f32 + 0.72) / (n as f32 + 0.6), side: [2.3, -2.6, 0.4, -1.2, 2.8][k % 5] })
            .collect();
        Self { track, bottles, line, shape }
    }

    /// El mismo recorrido, para quien lleva la cuenta de la carrera.
    pub fn copy(&self) -> Track {
        let c = &self.track.curve;
        let points: Vec<(Vec3, f32)> = c.points.iter().copied().zip(c.half.iter().copied()).collect();
        Track::stretch(Curve::new(&points, true, 2.0), self.track.from, self.track.from + self.track.length)
    }

    /// Giro y cuesta a `done` metros de la salida.
    pub fn shape(&self, done: f32) -> (f32, f32) {
        let x = (done / GAP).clamp(0.0, self.shape.len() as f32 - 1.001);
        let (i, t) = (x as usize, x.fract());
        let (a, b) = (self.shape[i], self.shape[i + 1]);
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    }

    /// Metros a la derecha del eje por los que conviene ir.
    pub fn good_side(&self, done: f32) -> f32 {
        self.line.at(self.track.from + done).0
    }

    /// Hasta dónde se puede ir a cada lado.
    pub fn room(&self, done: f32) -> f32 {
        self.track.at(done).half - MARGIN
    }

    /// Sitio en la calzada, con la altura del asfalto, que está algo bombeado.
    pub fn spot(&self, done: f32, side: f32) -> (Vec3, Spot) {
        let s = self.track.at(done);
        (s.beside(side) + Vec3::Y * 0.05 * (1.0 - (side / s.half).powi(2)).max(0.0), s)
    }

    /// Tope de la etapa: a ritmo de paseo da tiempo de sobra.
    pub fn limit(&self) -> f32 {
        self.track.length / 4.0
    }
}

#[cfg(test)]
pub fn plain(option: usize) -> Course {
    Course::new(option, &|p| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_grow_and_follow_the_road() {
        let c: Vec<Course> = (0..3).map(plain).collect();
        assert!(c.windows(2).all(|w| w[0].track.length < w[1].track.length - 300.0));
        assert!((c[2].track.length - road().length()).abs() < 3.0, "{}", c[2].track.length);
        // El puente se cruza en la primera; la segunda acaba en alto.
        assert!((0..1270).any(|s| c[0].track.at(s as f32).pos.xz().distance(Vec2::new(0.0, 474.0)) < 3.0));
        let ups = |c: &Course| (0..c.track.length as usize / 10).map(|k| c.shape(k as f32 * 10.0).1).fold(0.0, f32::max);
        assert!(c.iter().all(|c| (0.04..0.09).contains(&ups(c))));
        assert!(c[1].track.at(c[1].track.length).pos.y > 23.0);
        for c in &c {
            for s in 0..c.track.length as usize {
                let (bend, _) = c.shape(s as f32);
                assert!(bend.abs() < 0.03, "curva cerrada en {s}: {bend}");
                assert!(c.good_side(s as f32).abs() <= c.room(s as f32) + 0.01);
            }
            assert!(c.bottles.iter().all(|b| b.side.abs() < c.room(b.done) && b.done < c.track.length - 100.0 && b.done > 60.0), "{:?}", c.bottles);
        }
    }
}
