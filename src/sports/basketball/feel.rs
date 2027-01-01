//! Del gesto al tiro: qué fuerza pide el aro, cuánto se perdona y cómo tira la CPU.

use bevy::prelude::*;

use super::physics::{self, HOOP};
use crate::motion::Swing;
use crate::state::{Difficulty, Session};

/// La fuerza justa, la misma desde todas partes: lo lejos que está el aro ya lo pone el avatar.
pub const RIGHT: f32 = 0.75;
/// Lo que se va de largo por cada punto de fuerza de más, y a un lado por cada punto de desvío.
const LONG: f32 = 0.11;
const WIDE: f32 = 0.07;

/// Lo que se le perdona a cada uno.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aid {
    /// Fuerza de más o de menos que no cuenta, y desvío que no cuenta.
    pub slack: f32,
    pub lane: f32,
    /// Cuánto se acostumbra el juego a la fuerza de cada cual, de un tiro al siguiente.
    pub learn: f32,
    /// Temblor que queda aun así.
    pub shake: f32,
}

pub fn aid(level: Difficulty) -> Aid {
    level.pick(
        Aid { slack: 0.20, lane: 0.30, learn: 0.40, shake: 0.003 },
        Aid { slack: 0.13, lane: 0.20, learn: 0.22, shake: 0.0045 },
        Aid { slack: 0.08, lane: 0.13, learn: 0.0, shake: 0.006 },
    )
}

/// Lo de una persona: lo de su nivel o, si juega con ayuda, más que en fácil.
pub fn aid_of(session: &Session, level: Difficulty, i: usize) -> Aid {
    if session.aided(i) { Aid { slack: 0.27, lane: 0.42, learn: 0.50, shake: 0.002 } } else { aid(level) }
}

/// Lo que le ha pasado a un tiro, para decírselo a quien tira.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Perfect,
    Good,
    Short,
    Long,
    Left,
    Right,
}

impl Verdict {
    pub fn text(self) -> &'static str {
        match self {
            Verdict::Perfect => "¡Perfecto!",
            Verdict::Good => "¡Bien!",
            Verdict::Short => "Corto: más fuerza",
            Verdict::Long => "Largo: más suave",
            Verdict::Left => "A la izquierda",
            Verdict::Right => "A la derecha",
        }
    }
}

/// Un tiro ya decidido: lo que se pasa de largo, lo que se va a un lado, y si sale bombeado.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub long: f32,
    pub side: f32,
    pub lift: f32,
    pub verdict: Verdict,
}

impl Shot {
    /// Velocidad con la que sale de la mano.
    pub fn launch(&self, from: Vec3) -> Vec3 {
        // De cerca hasta un tiro torcido entra; de lejos, no.
        let far = (from.xz().distance(HOOP.xz()) / 6.9).clamp(0.4, 1.2);
        physics::shoot(from, self.lift, self.long * far, self.side)
    }
}

/// Lo que sobra tras perdonar `slack`.
fn beyond(v: f32, slack: f32) -> f32 {
    v.signum() * (v.abs() - slack).max(0.0)
}

/// El tiro que sale de un gesto. `usual` es la fuerza a la que está hecha esta persona, y `hard`
/// lo que lo complica un defensor encima (0 nada, 1 mucho).
pub fn read(g: &Swing, usual: f32, hard: f32, a: Aid, noise: &mut dyn FnMut(f32) -> f32) -> Shot {
    let (d, side) = (g.power - usual, beyond(g.side, a.lane * (1.0 - 0.5 * hard)));
    let over = beyond(d, a.slack * (1.0 - 0.5 * hard));
    let sweet = d.abs() < a.slack * 0.45 && side == 0.0 && hard < 0.35;
    let shake = if sweet { 0.0 } else { a.shake + 0.008 * hard };
    let verdict = match (sweet, over, side) {
        (true, ..) => Verdict::Perfect,
        (_, o, s) if o.abs() * LONG >= s.abs() * WIDE && o != 0.0 => if o < 0.0 { Verdict::Short } else { Verdict::Long },
        (_, _, s) if s != 0.0 => if s < 0.0 { Verdict::Left } else { Verdict::Right },
        _ => Verdict::Good,
    };
    Shot { long: over * LONG + noise(shake), side: side * WIDE + noise(shake * 0.8), lift: ((g.lift - 0.7) * 0.12).clamp(-0.06, 0.05), verdict }
}

/// La fuerza a la que se acostumbra el juego tras un tiro. Nunca se va lejos de la de todos.
pub fn settle(usual: f32, power: f32, a: Aid) -> f32 {
    (usual + (power - usual) * a.learn).clamp(RIGHT - 0.18, RIGHT + 0.25)
}

/// El tiro de una CPU con esa forma (0–1). `hard`, como en `read`.
pub fn robot(form: f32, hard: f32, noise: &mut dyn FnMut(f32) -> f32) -> Shot {
    let sd = 0.0048 + 0.0142 * (1.0 - form.clamp(0.0, 1.0)) + 0.010 * hard;
    let (long, side) = (noise(sd), noise(sd * 0.8));
    Shot { long, side, lift: noise(0.02).clamp(-0.05, 0.05), verdict: Verdict::Good }
}

/// Lo que tarda una CPU en soltar el balón desde que lo tiene, en segundos.
pub fn beat(form: f32, noise: &mut dyn FnMut(f32) -> f32) -> f32 {
    (1.05 - 0.45 * form + noise(0.12)).clamp(0.40, 1.5)
}

#[cfg(test)]
mod tests {
    use super::super::physics::{Ball, fate};
    use super::super::rules::{BALLS, Card};
    use super::*;
    use crate::play::gauss;

    const HAND: Vec3 = Vec3::new(3.0, 2.2, -6.2);

    fn noise(sd: f32) -> f32 {
        gauss(0.0, sd)
    }

    fn hits(n: usize, mut f: impl FnMut() -> Shot) -> f32 {
        (0..n).filter(|_| fate(Ball::new(HAND, f().launch(HAND))).good).count() as f32 / n as f32
    }

    #[test]
    fn the_right_push_goes_in_and_help_depends_on_level() {
        let try_with = |power: f32, side: f32, l: Difficulty| hits(150, || read(&Swing { power, side, lift: 0.7, spin: 0.0, ago: 0.0 }, RIGHT, 0.0, aid(l), &mut noise));
        for l in Difficulty::ALL {
            assert_eq!(try_with(RIGHT, 0.0, l), 1.0, "{l:?}");
            assert!(try_with(0.25, 0.0, l) < 0.1 && try_with(1.3, 0.0, l) < 0.15 && try_with(RIGHT, 0.9, l) < 0.15, "{l:?}: {} {} {}", try_with(0.25, 0.0, l), try_with(1.3, 0.0, l), try_with(RIGHT, 0.9, l));
        }
        // Un gesto un poco fuerte: en fácil casi siempre entra; en difícil, muchas veces no.
        let [easy, _, hard] = Difficulty::ALL.map(|l| try_with(0.95, 0.0, l));
        assert!(easy > 0.8 && hard < 0.6, "{easy} {hard}");
    }

    #[test]
    fn the_game_gets_used_to_each_arm() {
        let a = aid(Difficulty::Easy);
        let mut usual = RIGHT;
        (0..6).for_each(|_| usual = settle(usual, 1.05, a));
        assert!((1.05 - usual).abs() < a.slack, "{usual}");
        assert_eq!(settle(RIGHT, 1.3, aid(Difficulty::Hard)), RIGHT);
        assert!((0..50).fold(RIGHT, |u, _| settle(u, 0.1, a)) > 0.5);
    }

    #[test]
    fn shooters_are_told_what_went_wrong() {
        let say = |power: f32, side: f32| read(&Swing { power, side, lift: 0.7, spin: 0.0, ago: 0.0 }, RIGHT, 0.0, aid(Difficulty::Medium), &mut noise).verdict;
        assert_eq!([say(0.75, 0.0), say(0.3, 0.0), say(1.2, 0.1), say(0.75, -0.7), say(0.75, 0.7)], [Verdict::Perfect, Verdict::Short, Verdict::Long, Verdict::Left, Verdict::Right]);
    }

    #[test]
    fn a_defender_makes_it_harder() {
        let open = hits(400, || robot(0.7, 0.0, &mut noise));
        let covered = hits(400, || robot(0.7, 1.0, &mut noise));
        assert!(open > covered + 0.2, "{open} {covered}");
    }

    /// Puntos de un concurso sin límite de tiempo.
    fn contest(form: f32) -> f32 {
        let runs = 60;
        (0..runs).map(|_| Card { shots: (0..BALLS).map(|_| fate(Ball::new(HAND, robot(form, 0.0, &mut noise).launch(HAND))).good).collect() }.points() as f32).sum::<f32>() / runs as f32
    }

    #[test]
    fn robots_score_what_their_level_says() {
        let marks = [0.35, 0.62, 0.86, 1.0].map(contest);
        println!("puntos por nivel: {marks:?}");
        for (m, (lo, hi)) in marks.into_iter().zip([(8.0, 12.5), (13.5, 18.5), (19.0, 23.5), (23.0, 27.5)]) {
            assert!((lo..hi).contains(&m), "{marks:?}");
        }
    }

    /// De qué error a cuánto acierto, para afinar: `cargo test accuracy_table -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn accuracy_table() {
        for form in [0.0, 0.2, 0.35, 0.5, 0.62, 0.75, 0.86, 1.0] {
            println!("forma {form}: {:.2} solo, {:.2} con uno encima", hits(2000, || robot(form, 0.0, &mut noise)), hits(2000, || robot(form, 1.0, &mut noise)));
        }
        for power in [0.45, 0.55, 0.65, 0.75, 0.85, 0.95, 1.05, 1.15] {
            println!("fuerza {power}: {:?}", Difficulty::ALL.map(|l| hits(500, || read(&Swing { power, side: 0.0, lift: 0.7, spin: 0.0, ago: 0.0 }, RIGHT, 0.0, aid(l), &mut noise))));
        }
    }
}
