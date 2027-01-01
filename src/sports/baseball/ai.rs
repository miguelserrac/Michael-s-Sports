//! La CPU: qué lanza, a qué le batea y con qué puntería. También simula partidos enteros en las
//! pruebas, para saber que cada nivel gana lo que tiene que ganar.

use bevy::prelude::*;

use super::flight::{HALF, Kind, Pitch, ZONE, inside};
use super::rules::Game;
use crate::motion::Swing;

/// Lo que hace una CPU con un lanzamiento: el gesto y su retraso respecto al momento justo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub swing: Swing,
    pub late: f32,
}

/// Margen con el que se juzga el golpe de una CPU.
pub const MARGIN: f32 = 0.112;

fn chance(p: f32) -> bool {
    rand::random::<f32>() < p
}

/// Decide si batea. `form` de 0 a 1; `last` es el lanzamiento anterior, que engaña al siguiente.
pub fn bat(form: f32, p: &Pitch, g: &Game, last: Option<Kind>, noise: &mut dyn FnMut(f32) -> f32) -> Option<Cut> {
    // Ve por dónde viene, con algún error.
    let seen = p.target + Vec2::new(noise(0.15 * (1.0 - form) + 0.02), noise(0.15 * (1.0 - form) + 0.02));
    let far = ((seen - ZONE).abs() - HALF).max(Vec2::ZERO).length();
    let must = g.strikes == 2;
    let want = if inside(seen) { if must { 0.96 } else { 0.70 + 0.14 * form } } else { ((if must { 0.62 } else { 0.42 }) - 0.26 * form) * (1.0 - far / 0.45).max(0.0) };
    if !chance(want) {
        return None;
    }
    // Un cambio de ritmo descoloca más a quien juega peor.
    let fooled = last.filter(|k| *k != p.kind).map_or(0.0, |k| {
        let pace = |k: Kind| match k { Kind::Fast => 1.0, Kind::Slider => 1.12, Kind::Curve => 1.30, Kind::Slow => 1.55 };
        (pace(k) - pace(p.kind)) * 0.10 * (1.15 - form)
    });
    let late = fooled + noise(0.092 - 0.032 * form);
    // Con dos strikes, más corto y seguro.
    let power = (0.64 + 0.22 * form + noise(0.14) - if must { 0.08 } else { 0.0 }).clamp(0.3, 1.15);
    let lift = 0.04 + 0.08 * form + noise(0.34 - 0.08 * form);
    Some(Cut { swing: Swing { power, side: 0.0, lift: lift.clamp(-0.9, 0.9), spin: 0.0, ago: 0.0 }, late })
}

/// Elige tipo y sitio, y lo tira con la puntería que tenga.
pub fn pitch(form: f32, g: &Game, last: Option<Kind>, haste: f32, noise: &mut dyn FnMut(f32) -> f32) -> Pitch {
    let r = rand::random::<f32>();
    let mix = 0.30 + 0.35 * form;
    let mut kind = if r > mix { Kind::Fast } else if r > mix * 0.62 { Kind::Curve } else if r > mix * 0.30 { Kind::Slider } else { Kind::Slow };
    if last == Some(kind) && kind != Kind::Fast {
        kind = Kind::Fast;
    }
    // Con ventaja busca las esquinas; con tres bolas, el centro.
    let edge = if g.balls == 3 { 0.55 } else if g.strikes == 2 { 1.20 } else { 0.95 } * (0.70 + 0.30 * form);
    let corner = Vec2::new(if chance(0.5) { 1.0 } else { -1.0 }, if chance(0.6) { -1.0 } else { 1.0 });
    let sd = 0.22 - 0.115 * form;
    let target = ZONE + corner * HALF * edge + Vec2::new(noise(sd), noise(sd));
    Pitch::new(kind, target.clamp(Vec2::new(-0.95, 0.14), Vec2::new(0.95, 1.95)), 0.72 + 0.28 * form, haste)
}

/// Cuánto se le arrima a la zona lo que lanza una persona, en cada nivel.
pub const AIM_HELP: [f32; 3] = [0.75, 0.45, 0.20];

/// Lo buenas que son las piernas y los guantes de un equipo.
pub fn legs(form: f32) -> f32 {
    0.88 + 0.14 * form
}

#[cfg(test)]
pub mod tests {
    use super::super::field::{self, Kind as Outcome};
    use super::super::flight::{contact, deliver, fly};
    use super::super::rules::{Call, Next, Verdict};
    use super::*;
    use crate::play::gauss;
    use crate::state::Difficulty;

    fn at([easy, medium, hard]: [f32; 3], l: Difficulty) -> f32 {
        l.pick(easy, medium, hard)
    }

    fn noise(sd: f32) -> f32 {
        gauss(0.0, sd)
    }

    /// Una persona de mentira: retraso habitual, temblor, y si ve las bolas malas.
    #[derive(Clone, Copy)]
    pub struct Person {
        pub jitter: f32,
        pub eye: f32,
    }

    pub const FIRST_TIME: Person = Person { jitter: 0.095, eye: 0.25 };
    pub const REGULAR: Person = Person { jitter: 0.060, eye: 0.6 };
    pub const EXPERT: Person = Person { jitter: 0.034, eye: 0.88 };

    #[derive(Clone, Copy)]
    pub enum Side {
        Robot(f32),
        Human(Person, Difficulty),
    }

    #[derive(Default, Debug)]
    pub struct Tally {
        pub pitches: u32,
        pub batters: u32,
        pub hits: u32,
        pub homers: u32,
        pub walks: u32,
        pub fans: u32,
        pub fouls: u32,
        pub seconds: f32,
        /// Partidos ganados por seis, ganados sin encajar y jonrones de tres carreras o más.
        pub feats: [u32; 3],
    }

    /// Un partido entero, sin escena. Los segundos cuentan lo que tardará en verse.
    pub fn game(sides: [Side; 2], haste: f32, tally: &mut Tally) -> Game {
        let mut g = Game::default();
        let mut last = None;
        loop {
            let (bat, arm) = (sides[g.bats()], sides[1 - g.bats()]);
            let p = match arm {
                Side::Robot(f) => pitch(f, &g, last, haste, &mut noise),
                Side::Human(h, l) => {
                    let kind = Kind::ALL[rand::random::<u32>() as usize % 4];
                    let sd = 0.75 - 0.35 * h.eye;
                    let g = Swing { power: 0.8 + noise(0.12), side: noise(sd), lift: noise(sd), spin: 0.0, ago: 0.0 };
                    deliver(&g, kind, haste, at(AIM_HELP, l), &mut noise)
                }
            };
            tally.pitches += 1;
            tally.seconds += 3.1 + p.time;
            let cut = match bat {
                Side::Robot(f) => super::bat(f, &p, &g, last, &mut noise).map(|c| (c, MARGIN)),
                Side::Human(h, l) => {
                    let swings = if p.strike() { chance(0.80 + 0.1 * h.eye) } else { chance(0.75 - 0.6 * h.eye) };
                    swings.then(|| (Cut { swing: Swing { power: 0.85 + noise(0.18), side: 0.0, lift: 0.12 + noise(0.30), spin: 0.0, ago: 0.0 }, late: noise(h.jitter) }, at(super::super::flight::MARGIN, l)))
                }
            };
            last = Some(p.kind);
            let hit = cut.and_then(|(c, m)| contact(&p, &c.swing, c.late, m, &mut noise));
            let mut moves = None;
            match hit {
                None => match g.call(if cut.is_some() || p.strike() { Call::Strike } else { Call::Ball }) {
                    Verdict::Stay => {}
                    Verdict::Out => {
                        tally.fans += 1;
                        moves = Some([Some(None), g.bases[0].then_some(Some(1)), g.bases[1].then_some(Some(2)), g.bases[2].then_some(Some(3))]);
                    }
                    Verdict::Walk => {
                        tally.walks += 1;
                        moves = Some(g.walk());
                    }
                },
                Some(h) => {
                    let form = match arm { Side::Robot(f) => f, Side::Human(_, l) => l.pick(0.75, 0.6, 0.5) };
                    let play = field::resolve(fly(&h), g.bases, g.outs, legs(form), &mut noise);
                    tally.seconds += play.end + 0.8;
                    match play.kind {
                        Outcome::Foul => {
                            tally.fouls += 1;
                            g.call(Call::Foul);
                        }
                        k => {
                            tally.hits += u32::from(matches!(k, Outcome::Hit(_) | Outcome::Homer));
                            tally.homers += u32::from(k == Outcome::Homer);
                            tally.feats[2] += u32::from(k == Outcome::Homer && g.bases.iter().filter(|b| **b).count() >= 2);
                            moves = Some(play.moves());
                        }
                    }
                }
            }
            let Some(m) = moves else { continue };
            tally.batters += 1;
            tally.seconds += 1.6;
            match g.settle(&m).1 {
                Next::Over => return g,
                Next::Switch => {
                    tally.seconds += 4.0;
                    g.switch();
                }
                _ => {}
            }
        }
    }

    pub fn wins(a: Side, b: Side, n: usize, haste: f32) -> (f32, f32, Tally) {
        let mut t = Tally::default();
        let (mut won, mut diff) = (0.0, 0.0);
        for k in 0..n {
            // Cada mitad de las veces batea primero uno.
            let flip = k % 2 == 1;
            let g = game(if flip { [b, a] } else { [a, b] }, haste, &mut t);
            let me = usize::from(flip);
            won += match g.winner() { None => 0.5, Some(w) => f32::from(w == me) };
            let (mine, theirs) = (g.runs(me), g.runs(1 - me));
            diff += mine as f32 - theirs as f32;
            t.feats[0] += u32::from(mine >= theirs + 6);
            t.feats[1] += u32::from(mine > theirs && theirs == 0);
        }
        (won / n as f32, diff / n as f32, t)
    }

    #[test]
    fn better_robots_win_more() {
        let (w, ..) = wins(Side::Robot(0.86), Side::Robot(0.35), 160, 0.84);
        assert!(w > 0.72, "difícil contra fácil: {w}");
        let (w, ..) = wins(Side::Robot(1.0), Side::Robot(0.62), 160, 0.84);
        assert!(w > 0.62, "campeón contra intermedio: {w}");
    }

    #[test]
    fn a_first_timer_can_win_and_the_champion_is_hard() {
        let level = |who: Person, l: Difficulty, form: f32| wins(Side::Human(who, l), Side::Robot(form), 160, at(super::super::flight::HASTE, l)).0;
        let easy = level(FIRST_TIME, Difficulty::Easy, 0.35);
        assert!((0.45..0.92).contains(&easy), "la primera vez, en fácil: {easy}");
        let champion = level(REGULAR, Difficulty::Hard, 1.0);
        assert!(champion < 0.45, "contra el campeón: {champion}");
        let expert = level(EXPERT, Difficulty::Hard, 1.0);
        assert!((0.13..0.75).contains(&expert), "alguien muy bueno contra el campeón: {expert}");
    }

    #[test]
    fn badges_can_be_won() {
        let (.., t) = wins(Side::Human(EXPERT, Difficulty::Easy), Side::Robot(0.35), 400, super::super::flight::HASTE[0]);
        assert!(t.feats.iter().all(|n| (3..240).contains(n)), "por seis, sin encajar y de tres carreras, de 400: {:?}", t.feats);
    }

    #[test]
    fn a_match_lasts_what_it_says() {
        let (.., t) = wins(Side::Human(REGULAR, Difficulty::Medium), Side::Robot(0.62), 100, 0.84);
        let minutes = t.seconds / 60.0 / 100.0;
        assert!((5.0..12.0).contains(&minutes), "{minutes} minutos");
    }

    /// `cargo test season -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn season() {
        for (name, who) in [("novato", FIRST_TIME), ("normal", REGULAR), ("experto", EXPERT)] {
            for (l, form) in [(Difficulty::Easy, 0.35), (Difficulty::Medium, 0.62), (Difficulty::Hard, 0.86), (Difficulty::Hard, 1.0)] {
                let n = 300;
                let (w, d, t) = wins(Side::Human(who, l), Side::Robot(form), n, at(super::super::flight::HASTE, l));
                let per = |v: u32| v as f32 / n as f32;
                println!("{name} contra {form}: gana {w:.2}, diferencia {d:+.1}; {:.1} min, {:.0} lanzamientos, {:.0} bateadores, {:.1} buenos, {:.1} jonrones, {:.1} bases por bolas, {:.1} ponches, {:.1} faltas", t.seconds / 60.0 / n as f32, per(t.pitches), per(t.batters), per(t.hits), per(t.homers), per(t.walks), per(t.fans), per(t.fouls));
            }
        }
        for f in [0.35, 0.62, 0.86, 1.0] {
            let (_, _, t) = wins(Side::Robot(f), Side::Robot(f), 200, 0.84);
            println!("CPU {f}: {:.1} min {:?}", t.seconds / 60.0 / 200.0, t);
        }
    }
}
