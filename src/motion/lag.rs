//! Lo que tarda la raqueta en moverse desde que el dato de un móvil llega al PC: lo apunta el deporte
//! que la dibuja, lo enseña F3 y queda en `michaels-plus.log`.

use std::time::Instant;

use bevy::prelude::*;

/// Cada cuántos fotogramas con datos se apunta en el registro.
const PAGE: usize = 1200;

#[derive(Resource, Default)]
pub struct Lag {
    /// Milisegundos de cada movimiento desde el último apunte.
    pub page: Vec<f32>,
    /// La media de los últimos, para el rótulo.
    pub recent: Option<f32>,
}

/// La media, la mitad y el 95 % de unos tiempos.
pub fn summary(ms: &[f32]) -> Option<(f32, f32, f32)> {
    let mut l = ms.to_vec();
    l.sort_by(f32::total_cmp);
    let at = |k: f32| l.get(((l.len() as f32 - 1.0) * k).round() as usize).copied();
    Some((l.iter().sum::<f32>() / l.len().max(1) as f32, at(0.5)?, at(0.95)?))
}

impl Lag {
    /// La raqueta acaba de moverse con lo que llegó en `arrived`.
    pub fn note(&mut self, arrived: Instant) {
        let ms = arrived.elapsed().as_secs_f32() * 1000.0;
        self.recent = Some(self.recent.map_or(ms, |r| r + (ms - r) * 0.05));
        self.page.push(ms);
        if self.page.len() >= PAGE && let Some((mean, half, most)) = summary(&std::mem::take(&mut self.page)) {
            info!("Raqueta: se mueve {mean:.1} ms después de llegar el dato al PC (la mitad, en {half:.1}; el 95 %, en {most:.1})");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_summed_up() {
        assert_eq!(summary(&[]), None);
        assert_eq!(summary(&[3.0, 1.0, 2.0]), Some((2.0, 2.0, 3.0)));
    }
}
