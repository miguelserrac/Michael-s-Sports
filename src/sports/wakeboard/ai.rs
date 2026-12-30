//! La CPU en la tabla: abre, cruza la estela, salta en la cresta y pide un truco que (casi
//! siempre) le da tiempo a acabar.

use super::ride::{Ask, CREST, Rider, STEP, Trick};

/// Azar propio, para que las pruebas se repitan.
#[derive(Clone, Copy, Debug)]
pub struct Rand(pub u64);

impl Rand {
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f32) / (1u64 << 31) as f32
    }

    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
}

#[derive(Clone, Debug)]
pub struct Pilot {
    pub skill: f32,
    pub rand: Rand,
    /// Hacia dónde cruza, hasta dónde abre y con cuánta inclinación.
    way: f32,
    wide: f32,
    lean: f32,
    /// Segundos antes de la cresta a los que tirará en este cruce.
    early: f32,
    jumped: bool,
    /// Truco pensado y cuándo pedirlo.
    trick: Option<(Trick, f32)>,
    planned: bool,
}

impl Pilot {
    pub fn new(skill: f32, seed: u64) -> Self {
        let mut p = Pilot { skill, rand: Rand(seed.wrapping_mul(977).wrapping_add(11)), way: -1.0, wide: 6.0, lean: 1.0, early: 0.1, jumped: false, trick: None, planned: false };
        p.plan();
        p
    }

    fn plan(&mut self) {
        let miss = 1.0 - self.skill;
        self.wide = self.rand.range(5.0, 5.6 + 1.8 * self.skill);
        self.lean = self.rand.range(0.62 + 0.33 * self.skill, 1.0);
        self.early = 0.04 + self.rand.unit().powi(2) * 0.42 * miss;
        self.jumped = false;
    }

    /// Elige con lo que dura el vuelo: quien sabe más aprovecha más y se pasa menos.
    fn choose(&mut self, r: &Rider) {
        self.planned = true;
        self.trick = None;
        if self.rand.unit() > 0.20 + 0.80 * self.skill {
            return;
        }
        let greedy = self.rand.unit() < 0.04 + 0.50 * (1.0 - self.skill);
        let wait = self.rand.range(0.08, 0.10 + 0.25 * (1.0 - self.skill));
        if greedy {
            // Se ha venido arriba: pide uno que no le va a dar tiempo a cerrar.
            let time = r.left() - wait;
            if let Some(t) = Trick::ALL.into_iter().find(|t| (0.52..0.70).contains(&(time / t.time()))) {
                self.trick = Some((t, r.air + wait));
                return;
            }
        }
        let room = r.left() - wait - 0.06;
        let fits: Vec<Trick> = Trick::ALL.into_iter().filter(|t| t.time() < room).collect();
        // Los mejores, los que menos repite.
        let bold = self.rand.unit() < 0.25 + 0.6 * self.skill;
        let pick = if bold { fits.iter().rev().take(2).min_by_key(|t| r.made[**t as usize]) } else { fits.get((self.rand.unit() * fits.len() as f32) as usize) };
        self.trick = pick.map(|t| (*t, r.air + wait));
    }

    pub fn ask(&mut self, r: &Rider) -> Ask {
        if r.down.is_some() {
            self.plan();
            return Ask::default();
        }
        if r.air > 0.0 {
            if !self.planned {
                self.choose(r);
            }
            let trick = self.trick.filter(|t| r.air >= t.1).map(|t| t.0);
            if trick.is_some() {
                self.trick = None;
                // Si queda sitio, otro detrás.
                self.planned = self.rand.unit() > 0.75 * self.skill;
            } else if self.planned && self.trick.is_none() && r.doing.is_none() && !r.tricks.is_empty() && r.left() > 0.7 && self.skill > 0.6 {
                self.planned = false;
            }
            return Ask { trick, ..Default::default() };
        }
        self.planned = false;
        if r.x * self.way > self.wide {
            self.way = -self.way;
            self.plan();
        }
        let inward = r.x * self.way < 0.0;
        let hop = !self.jumped && inward && r.x.abs() > CREST - 0.4 && r.to_crest().is_some_and(|t| t <= self.early);
        self.jumped |= hop;
        Ask { lean: [self.way * self.lean, 0.0], hop: hop.then_some(1.0), trick: None }
    }
}

/// Una pasada entera sin pantalla, para el reparto de resultados y para acortar la espera.
pub fn pass(skill: f32, help: f32, seconds: f32, seed: u64) -> Rider {
    let (mut r, mut p, mut out) = (Rider::new(5.0), Pilot::new(skill, seed), vec![]);
    let mut t = 0.0;
    while t < seconds || r.air > 0.0 {
        let ask = p.ask(&r);
        r.step(ask, help, &mut out);
        out.clear();
        t += STEP;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mean(skill: f32, f: impl Fn(&Rider) -> f32) -> f32 {
        (1..=60).map(|k| f(&pass(skill, 0.0, 45.0, k))).sum::<f32>() / 60.0
    }

    #[test]
    fn the_better_the_cpu_the_more_points() {
        let all: Vec<[f32; 4]> = [0.35, 0.62, 0.86, 1.0].iter().map(|s| [mean(*s, |r| r.score as f32), mean(*s, |r| r.best_combo as f32), mean(*s, |r| r.best_level as f32), mean(*s, |r| r.airtime)]).collect();
        println!("puntos, racha, nivel y segundos en el aire: {all:?}");
        assert!(all.windows(2).all(|w| w[1][0] > w[0][0] * 1.12), "{all:?}");
    }

    #[test]
    fn every_badge_is_within_reach() {
        // Lo que hace falta para cada insignia sale en pasadas normales de quien juega bien.
        let best: Vec<Rider> = (1..=40).map(|k| pass(0.9, 0.0, 45.0, k)).collect();
        assert!(best.iter().any(|r| r.best_combo >= 10) && best.iter().any(|r| r.best_level == 5));
        assert!(best.iter().all(|r| r.airtime > 6.0));
    }
}
