//! Reglas del tenis de dobles: puntos, juegos, turno de saque y lado desde el que se saca.

/// Lo que pasa al acabar un punto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Won {
    Point,
    Game,
    Match,
}

/// Marcador de un partido entre dos equipos, el 0 y el 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Score {
    pub points: [u8; 2],
    pub games: [u8; 2],
    /// Juegos que hay que ganar.
    target: u8,
    /// Con cuántos «iguales» se juega el punto de oro.
    golden: u8,
    deuces: u8,
}

impl Score {
    /// Al mejor de `best_of` juegos. A un solo juego, el primer «iguales» ya es punto de oro; si no,
    /// hay ventajas hasta el tercero, para que nadie se quede a cenar.
    pub fn new(best_of: u8) -> Self {
        Self { points: [0; 2], games: [0; 2], target: best_of / 2 + 1, golden: if best_of > 1 { 3 } else { 1 }, deuces: 0 }
    }

    /// Un equipo gana el punto.
    pub fn point(&mut self, team: usize) -> Won {
        let gold = self.golden();
        self.points[team] += 1;
        let [mine, theirs] = [self.points[team], self.points[1 - team]];
        if mine > 3 && (mine >= theirs + 2 || gold) {
            self.points = [0; 2];
            self.deuces = 0;
            self.games[team] += 1;
            return if self.games[team] >= self.target { Won::Match } else { Won::Game };
        }
        if mine >= 3 && mine == theirs {
            // De ventaja a iguales: el marcador no crece sin fin.
            self.points = [3; 2];
            self.deuces += 1;
        }
        Won::Point
    }

    pub fn deuce(&self) -> bool {
        self.points == [3, 3]
    }

    /// ¿El próximo punto decide el juego, lo gane quien lo gane?
    pub fn golden(&self) -> bool {
        self.deuce() && self.deuces >= self.golden
    }

    /// Lo que se lee en el marcador.
    pub fn label(&self, team: usize) -> &'static str {
        match (self.points[team], self.points[1 - team]) {
            (4, _) => "V",
            (n, _) => ["0", "15", "30", "40"][n.min(3) as usize],
        }
    }

    /// ¿Gana el juego si gana este punto?
    pub fn game_point(&self, team: usize) -> bool {
        self.golden() || self.points[team] >= 3 && self.points[team] > self.points[1 - team]
    }

    /// ¿Y el partido?
    pub fn match_point(&self, team: usize) -> bool {
        self.game_point(team) && self.games[team] + 1 == self.target
    }

    /// Juegos acabados.
    pub fn played(&self) -> u8 {
        self.games[0] + self.games[1]
    }

    /// Lado desde el que se saca, visto por quien saca: `true`, la derecha.
    pub fn right_court(&self) -> bool {
        (self.points[0] + self.points[1]).is_multiple_of(2)
    }

    pub fn winner(&self) -> Option<usize> {
        self.games.iter().position(|g| *g >= self.target)
    }

    /// Lo que canta la jueza de silla antes de sacar; `server` es el equipo que saca.
    pub fn call(&self, server: usize) -> String {
        let (a, b) = (self.points[server], self.points[1 - server]);
        let word = |n: u8| ["Nada", "Quince", "Treinta", "Cuarenta"][n.min(3) as usize];
        if self.golden() {
            "Punto de oro".into()
        } else if self.deuce() {
            "Iguales".into()
        } else if a > 3 {
            "Ventaja al saque".into()
        } else if b > 3 {
            "Ventaja al resto".into()
        } else if a == 0 && b == 0 {
            "Cero iguales".into()
        } else if a == b {
            format!("{} iguales", word(a))
        } else {
            format!("{} – {}", word(a), word(b).to_lowercase())
        }
    }
}

/// Quién saca cada juego: los cuatro por turnos, alternando equipos. Empieza `first`.
pub fn server(teams: &[usize; 4], first: usize, game: u8) -> usize {
    let ours: Vec<usize> = (0..4).filter(|i| teams[*i] == teams[first]).collect();
    let theirs: Vec<usize> = (0..4).filter(|i| teams[*i] != teams[first]).collect();
    let mate = if ours[0] == first { ours[1] } else { ours[0] };
    [first, theirs[0], mate, theirs[1]][game as usize % 4]
}

/// ¿Quién resta? Cada uno de la pareja, siempre en su lado.
pub fn receiver(teams: &[usize; 4], server: usize, right_court: bool) -> usize {
    let mut pair = (0..4).filter(|i| teams[*i] != teams[server]);
    let first = pair.next().expect("hay dos por equipo");
    if right_court { first } else { pair.next().expect("hay dos por equipo") }
}

/// El reparto de equipos: el 0 es el de la primera persona. Con dos personas, `rivals` las pone a
/// cada lado de la red; con tres, la tercera se va con la CPU. El campeón nunca es compañero.
pub fn teams(people: &[usize], champion: Option<usize>, rivals: bool) -> [usize; 4] {
    let first = people.first().copied().unwrap_or(0);
    let cpus = || (0..4).filter(|i| !people.contains(i));
    let mate = match people {
        [_, second, ..] if !rivals => *second,
        [_, _, third, _] => *third,
        _ => cpus().find(|i| Some(*i) != champion && *i != first).unwrap_or((first + 1) % 4),
    };
    std::array::from_fn(|i| usize::from(i != first && i != mate))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(best: u8, s: &str) -> (Score, Won) {
        let mut score = Score::new(best);
        let mut last = Won::Point;
        s.chars().for_each(|c| last = score.point(usize::from(c == 'b')));
        (score, last)
    }

    #[test]
    fn a_game_goes_fifteen_thirty_forty() {
        let labels = |s: &str| { let g = play(3, s).0; [g.label(0), g.label(1)] };
        assert_eq!(labels(""), ["0", "0"]);
        assert_eq!(labels("aab"), ["30", "15"]);
        assert_eq!(labels("aabbab"), ["40", "40"]);
        assert_eq!(labels("aabbaba"), ["V", "40"]);
        assert_eq!(labels("aabbabab"), ["40", "40"]);
        assert_eq!(play(3, "aaaa").1, Won::Game);
        assert_eq!(play(3, "aaabbbaa").1, Won::Game);
        assert_eq!(play(3, "aaabbba").1, Won::Point);
    }

    #[test]
    fn golden_point_comes_at_once_in_one_game_and_at_the_third_deuce_in_the_rest() {
        assert!(play(1, "aaabbb").0.golden());
        assert_eq!(play(1, "aaabbbb").1, Won::Match);
        assert!(!play(3, "aaabbb").0.golden() && !play(3, "aaabbbab").0.golden());
        let (s, _) = play(3, "aaabbbabba");
        assert!(s.golden() && s.game_point(0) && s.game_point(1) && !s.match_point(0));
        assert_eq!(play(3, "aaabbbabbab").1, Won::Game);
    }

    #[test]
    fn matches_end_at_most_of_the_games() {
        assert_eq!(play(3, "aaaabbbb").1, Won::Game);
        let (s, w) = play(3, "aaaabbbbaaaa");
        assert_eq!((w, s.winner(), s.games), (Won::Match, Some(0), [2, 1]));
        assert_eq!(play(5, "aaaaaaaaaaaa").1, Won::Match);
        assert!(play(5, "aaaaaaaaaaa").0.match_point(0));
        // Por mucho que se alargue un juego, se acaba.
        let mut s = Score::new(3);
        let n = (0..).position(|k| s.point([0, 1, 1, 0][k % 4]) != Won::Point).unwrap();
        assert!(n < 14, "{n}");
    }

    #[test]
    fn everyone_serves_in_turn_and_sides_alternate() {
        let t = [0, 1, 1, 0];
        assert_eq!([0, 1, 2, 3, 4].map(|g| server(&t, 0, g)), [0, 1, 3, 2, 0]);
        assert_eq!([0, 1, 2, 3].map(|g| server(&t, 2, g)), [2, 0, 1, 3]);
        assert!(play(3, "").0.right_court() && !play(3, "a").0.right_court() && play(3, "aaabbb").0.right_court() && !play(3, "aaabbba").0.right_court());
        assert_eq!([true, false].map(|r| receiver(&t, 0, r)), [1, 2]);
    }

    #[test]
    fn people_are_shared_out() {
        assert_eq!(teams(&[0], None, false), [0, 0, 1, 1]);
        assert_eq!(teams(&[0], Some(1), false), [0, 1, 0, 1], "el campeón, siempre enfrente");
        assert_eq!(teams(&[0, 1], Some(2), false), [0, 0, 1, 1]);
        assert_eq!(teams(&[0, 1], None, true), [0, 1, 0, 1]);
        assert_eq!(teams(&[0, 2], Some(1), true), [0, 1, 1, 0]);
        assert_eq!(teams(&[0, 1, 2], None, false), [0, 0, 1, 1]);
        assert_eq!(teams(&[0, 1, 2, 3], None, true), [0, 1, 0, 1]);
        assert_eq!(teams(&[], None, false).iter().sum::<usize>(), 2);
    }

    #[test]
    fn the_umpire_speaks_from_the_servers_side() {
        assert_eq!(play(3, "ab").0.call(0), "Quince iguales");
        assert_eq!(play(3, "aab").0.call(1), "Quince – treinta");
        assert_eq!(play(3, "aaabbbb").0.call(0), "Ventaja al resto");
        assert_eq!(play(1, "aaabbb").0.call(0), "Punto de oro");
    }
}
