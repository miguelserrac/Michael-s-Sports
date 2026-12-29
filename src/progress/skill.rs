//! Fórmulas de la habilidad, de 0 a 2000.

/// A partir de aquí se es PRO.
pub const PRO: f32 = 1000.0;
/// Y aquí, Leyenda: lo más alto.
pub const LEGEND: f32 = 2000.0;
/// A partir de aquí aparece el campeón o la campeona del deporte.
pub const RIVAL: f32 = 1500.0;
/// Lo que vale ese campeón como rival.
pub const CHAMPION: f32 = 1850.0;
/// Lo más que se mueve la habilidad en una partida, salvo al empezar, que se sube algo más deprisa.
pub const STEP: f32 = 120.0;
/// Lo que al menos se sube con una marca mejor que la habilidad: sin esto, el último escalón no se
/// alcanzaría nunca.
const CREEP: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    Novice,
    Amateur,
    Pro,
    Champion,
    Legend,
}

impl Rank {
    pub const ALL: [Rank; 5] = [Rank::Novice, Rank::Amateur, Rank::Pro, Rank::Champion, Rank::Legend];

    /// Habilidad con la que se llega.
    pub fn from(self) -> f32 {
        [0.0, 500.0, PRO, RIVAL, LEGEND][self as usize]
    }

    /// El siguiente, si lo hay.
    pub fn next(self) -> Option<Rank> {
        Self::ALL.get(self as usize + 1).copied()
    }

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
    Rank::ALL.into_iter().rev().find(|r| skill >= r.from()).unwrap_or(Rank::Novice)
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
    let gap = worth(m, steps, lower) - mine;
    let d = if gap > 0.0 { (gap * 0.18).max(CREEP).min(gap) } else { gap * 0.18 };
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

    /// Partidas que tarda en llegar a `goal` alguien que de verdad vale `level`, y si alguna
    /// movió la habilidad de forma absurda. Azar repetible.
    fn climb(level: f32, goal: f32, rivals: impl Fn(f32) -> Vec<f32>, seed: u32) -> (usize, f32) {
        let (mut s, mut x) = (0.0f32, seed);
        for n in 1..=3000 {
            let list: Vec<(f32, f32)> = rivals(s).into_iter().map(|theirs| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (theirs, f32::from((x >> 8) as f32 / (1 << 24) as f32 <= expected(level, theirs)))
            }).collect();
            let next = versus(s, &list);
            assert!((next - s).abs() <= STEP * 1.35, "{s} -> {next}");
            s = next;
            if s >= goal {
                return (n, s);
            }
        }
        (usize::MAX, s)
    }

    /// Partidas de más y de menos: la mitad de las veces se tarda menos que esto.
    fn typical(level: f32, goal: f32, rivals: impl Fn(f32) -> Vec<f32>) -> usize {
        let mut v: Vec<usize> = (1..=41).map(|k| climb(level, goal, &rivals, k * 7_919).0).collect();
        v.sort();
        v[20]
    }

    #[test]
    fn pro_takes_some_good_games_and_legend_a_long_way() {
        let medium = |_: f32| vec![800.0];
        let hard = |s: f32| vec![if s >= RIVAL { CHAMPION } else { 1300.0 }];
        // Quien juega como un PRO llega en una o dos tardes; quien gana siempre, en una.
        let pro = typical(1150.0, PRO, medium);
        assert!((9..=30).contains(&pro), "PRO en {pro}");
        let best = climb(9_000.0, PRO, medium, 1).0;
        assert!((7..=14).contains(&best), "ganando siempre, en {best}");
        // Ganar al nivel medio no basta para Leyenda: hay que medirse con los mejores.
        assert!(climb(9_000.0, LEGEND, medium, 1).0 > 150);
        let legend = typical(2150.0, LEGEND, hard);
        assert!((25..=120).contains(&legend), "Leyenda en {legend}");
        // Un jugador flojo no llega a PRO por insistir.
        assert_eq!(climb(450.0, LEGEND, medium, 3).0, usize::MAX);
    }

    /// Con mesa llena se sube al mismo ritmo que de uno en uno, y quedar en medio no cambia nada.
    #[test]
    fn a_full_table_is_as_fair_as_a_duel() {
        let duel = typical(1150.0, PRO, |_| vec![800.0]);
        let full = typical(1150.0, PRO, |_| vec![800.0; 7]);
        assert!(full >= duel / 3 && full <= duel * 3, "{duel} y {full}");
        let middle: Vec<(f32, f32)> = (0..6).map(|k| (900.0, f32::from(k < 3))).collect();
        assert!((versus(900.0, &middle) - 900.0).abs() < 1.0);
        // Una CPU fácil al lado no regala puntos a quien ya sabe.
        assert!(versus(1600.0, &[(300.0, 1.0)]) - 1600.0 < 2.0);
        // Dos que empiezan juntos: gana más quien gana y nadie baja de cero.
        assert!(versus(0.0, &[(0.0, 1.0)]) > 60.0 && versus(0.0, &[(0.0, 0.0)]) == 0.0);
    }

    #[test]
    fn solo_skill_arrives_where_the_mark_says() {
        let steps = [100.0, 150.0, 250.0];
        let games = |mark: f32, goal: f32| {
            let (mut s, mut n) = (0.0, 0);
            while s < goal && n < 500 {
                s = solo(s, Some(mark), steps, false);
                n += 1;
            }
            n
        };
        assert!((8..=30).contains(&games(150.0, PRO)), "{}", games(150.0, PRO));
        assert!((20..=60).contains(&games(250.0, LEGEND)), "{}", games(250.0, LEGEND));
        assert_eq!(games(140.0, PRO), 500, "una marca de aficionado no hace a un PRO");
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
