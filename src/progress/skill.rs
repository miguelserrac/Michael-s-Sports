//! Fórmulas de la habilidad, de 0 a 2000.

/// A partir de aquí se es PRO.
pub const PRO: f32 = 1000.0;
/// Y aquí, Leyenda: lo más alto.
pub const LEGEND: f32 = 2000.0;
/// A partir de aquí aparece el campeón o la campeona del deporte.
pub const RIVAL: f32 = 1500.0;
/// Lo que vale ese campeón como rival.
pub const CHAMPION: f32 = 1850.0;
/// Lo más que se mueve la habilidad en una partida.
const STEP: f32 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    Novice,
    Amateur,
    Pro,
    Champion,
    Legend,
}

impl Rank {
    pub fn label(self) -> &'static str {
        match self {
            Rank::Novice => "principiante",
            Rank::Amateur => "aficionado",
            Rank::Pro => "PRO",
            Rank::Champion => "aspirante",
            Rank::Legend => "Leyenda",
        }
    }
}

pub fn rank(skill: f32) -> Rank {
    match skill {
        s if s >= LEGEND => Rank::Legend,
        s if s >= RIVAL => Rank::Champion,
        s if s >= PRO => Rank::Pro,
        s if s >= 500.0 => Rank::Amateur,
        _ => Rank::Novice,
    }
}

/// Probabilidad de ganar a alguien, de 0 a 1.
fn expected(mine: f32, theirs: f32) -> f32 {
    1.0 / (1.0 + 10f32.powf((theirs - mine) / 600.0))
}

/// Nueva habilidad tras jugar contra otros. `rivals`: su habilidad y el resultado contra cada
/// uno (1 victoria, 0,5 empate, 0 derrota). Perder contra alguien mejor apenas cuesta.
pub fn versus(mine: f32, rivals: &[(f32, f32)]) -> f32 {
    if rivals.is_empty() {
        return mine;
    }
    let sum: f32 = rivals.iter().map(|(theirs, score)| score - expected(mine, *theirs)).sum::<f32>() / rivals.len() as f32;
    // Al empezar se sube deprisa.
    let pace = if mine < 500.0 { 1.35 } else { 1.0 };
    let d = if sum > 0.0 { sum * STEP * pace } else { sum * STEP * 0.6 };
    (mine + d).clamp(0.0, LEGEND)
}

/// Nueva habilidad tras jugar en solitario, según los umbrales de la actividad: el primero vale
/// 500 puntos, el segundo 1000 y el tercero 2000. La habilidad se acerca a lo que vale la marca.
pub fn solo(mine: f32, mark: Option<f32>, steps: [f32; 3], lower: bool) -> f32 {
    let Some(m) = mark.filter(|m| m.is_finite()) else { return (mine - 10.0).max(0.0) };
    let worth = worth(m, steps, lower);
    let d = (worth - mine) * 0.18;
    (mine + d.clamp(-25.0, STEP)).clamp(0.0, LEGEND)
}

/// Habilidad que demuestra una marca.
pub fn worth(mark: f32, steps: [f32; 3], lower: bool) -> f32 {
    let sign = if lower { -1.0 } else { 1.0 };
    let (m, [a, b, c]) = (mark * sign, steps.map(|s| s * sign));
    let part = |from: f32, to: f32| ((m - from) / (to - from).max(1e-6)).clamp(0.0, 1.0);
    // Por debajo del primer umbral, a proporción de lo que falta.
    let low = a - (b - a).max(1e-3) * 1.5;
    500.0 * part(low, a) + 500.0 * part(a, b) + 1000.0 * part(b, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beating_stronger_rivals_is_worth_more() {
        let up = |theirs| versus(800.0, &[(theirs, 1.0)]) - 800.0;
        assert!(up(1300.0) > up(800.0) && up(800.0) > up(300.0) && up(300.0) > 0.0);
        assert!(versus(800.0, &[(1300.0, 0.0)]) > versus(800.0, &[(300.0, 0.0)]));
    }

    #[test]
    fn skill_stays_between_zero_and_two_thousand() {
        let mut s = 0.0;
        assert_eq!(versus(s, &[(300.0, 0.0)]), 0.0);
        for _ in 0..2000 {
            s = versus(s, &[(CHAMPION, 1.0)]);
        }
        assert_eq!((s, rank(s)), (LEGEND, Rank::Legend));
    }

    #[test]
    fn solo_marks_follow_their_thresholds() {
        let steps = [100.0, 150.0, 250.0];
        assert_eq!([100.0, 150.0, 250.0, 300.0].map(|m| worth(m, steps, false)), [500.0, 1000.0, 2000.0, 2000.0]);
        assert_eq!(worth(0.0, steps, false), 0.0);
        // Con tiempos, al revés.
        assert_eq!([60.0, 45.0, 30.0].map(|m| worth(m, [60.0, 45.0, 30.0], true)), [500.0, 1000.0, 2000.0]);
        assert!(solo(1500.0, Some(90.0), steps, false) >= 1475.0, "una mala tarde cuesta poco");
        assert!(solo(200.0, Some(250.0), steps, false) > 300.0);
        assert!(solo(200.0, None, steps, false) < 200.0);
    }
}
