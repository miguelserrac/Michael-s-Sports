//! Puntuación de los bolos. La partida entera son diez entradas; las cortas se juegan igual, con la
//! última haciendo de décima.

/// Entradas de una partida entera.
pub const WHOLE: usize = 10;

/// Entradas que se juegan: las elegidas en `Spec::options` o, si se deja «Según la gente», las que
/// caben en unos cinco minutos.
pub fn frames(option: usize, players: usize) -> usize {
    match option {
        1 => 3,
        2 => 5,
        3 => WHOLE,
        _ if players <= 3 => WHOLE,
        _ if players <= 6 => 5,
        _ => 3,
    }
}

/// Bolos derribados en cada bola de un jugador, seguidas, y las entradas que se juegan.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    balls: Vec<u8>,
    of: usize,
}

impl Sheet {
    pub fn new(of: usize) -> Self {
        Self { balls: vec![], of }
    }

    /// Entradas de la partida.
    pub fn of(&self) -> usize {
        self.of
    }

    /// Primera bola de cada entrada empezada.
    fn starts(&self) -> Vec<usize> {
        let (mut v, mut k) = (vec![], 0);
        while k < self.balls.len() && v.len() < self.of {
            v.push(k);
            k += if self.balls[k] == 10 { 1 } else { 2 };
        }
        v
    }

    /// Puntos de cada entrada ya cerrada, acumulados. Un pleno o un semipleno esperan a las
    /// bolas que les suman.
    pub fn totals(&self) -> Vec<u16> {
        let b = |k: usize| self.balls.get(k).map(|v| *v as u16);
        let mut sum = 0;
        let mut out = vec![];
        for k in self.starts() {
            let first = self.balls[k] == 10;
            let need = match (first, b(k), b(k + 1)) {
                (true, _, _) => 3,
                (_, Some(x), Some(y)) if x + y == 10 => 3,
                _ => 2,
            };
            let balls: Option<u16> = (k..k + need).map(b).sum();
            let Some(points) = balls else { break };
            sum += points;
            out.push(sum);
        }
        out
    }

    pub fn score(&self) -> u16 {
        self.totals().last().copied().unwrap_or(0)
    }

    /// Lo mismo, contando ya los bolos de las entradas a medias: lo que se enseña mientras se juega.
    pub fn so_far(&self) -> u16 {
        let closed = self.totals().len();
        self.score() + self.starts().get(closed).map_or(0, |&k| self.balls[k..].iter().map(|v| *v as u16).sum())
    }

    /// ¿Ha tirado ya todas sus bolas?
    pub fn done(&self) -> bool {
        self.totals().len() == self.of
    }

    /// Entrada en la que está, desde 0, y cuántos bolos quedan en pie para su próxima bola.
    pub fn next(&self) -> (usize, u8) {
        let s = self.starts();
        let Some(&k) = s.last() else { return (0, 10) };
        let here = &self.balls[k..];
        if s.len() == self.of {
            // La última da bolas de más: tras un pleno o un semipleno, bolos nuevos.
            let up = match here {
                [10] | [10, 10] => 10,
                [10, a] => 10 - a,
                [a] => 10 - a,
                _ => 10,
            };
            return (self.of - 1, up);
        }
        match here {
            [10] | [_, _] => (s.len(), 10),
            [a] => (s.len() - 1, 10 - a),
            _ => (s.len(), 10),
        }
    }

    /// Lo que se escribe en cada entrada: «X», «7 /», «9 –».
    pub fn cells(&self) -> Vec<String> {
        let mark = |v: u8| if v == 0 { "–".to_string() } else { v.to_string() };
        let starts = self.starts();
        starts.iter().enumerate().map(|(i, &k)| {
            let here = &self.balls[k..starts.get(i + 1).copied().unwrap_or(self.balls.len())];
            // En la última puede haber tres bolas, y tras un pleno se cuenta de nuevo.
            let mut up = 10;
            here.iter().map(|&v| {
                let text = if v == up && up == 10 { "X".into() } else if v == up { "/".into() } else { mark(v) };
                up = if v == up || up < 10 { 10 } else { up - v };
                text
            }).collect::<Vec<_>>().join(" ")
        }).collect()
    }

    /// Plenos y semiplenos de toda la hoja.
    pub fn marks(&self) -> (usize, usize) {
        let cells = self.cells();
        let count = |c: char| cells.iter().flat_map(|s| s.chars()).filter(|x| *x == c).count();
        (count('X'), count('/'))
    }

    /// «168 puntos, 3 plenos y 4 semiplenos».
    pub fn summary(&self) -> String {
        let some = |n: usize, one: &str, many: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {many}") };
        let (x, s) = self.marks();
        format!("{} puntos, {} y {}", self.score(), some(x, "pleno", "plenos"), some(s, "semipleno", "semiplenos"))
    }

    pub fn roll(&mut self, pins: u8) {
        debug_assert!(!self.done());
        self.balls.push(pins.min(self.next().1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(balls: &[u8]) -> Sheet {
        let mut s = Sheet::new(WHOLE);
        balls.iter().for_each(|b| s.roll(*b));
        s
    }

    #[test]
    fn known_games_score_right() {
        assert_eq!(play(&[10; 12]).score(), 300);
        assert_eq!(play(&[5; 21]).score(), 150);
        assert_eq!(play(&[9, 0].repeat(10)).score(), 90);
        let s = play(&[10, 7, 3, 9, 0, 10, 0, 8, 8, 2, 0, 6, 10, 10, 10, 8, 1]);
        assert_eq!((s.score(), s.done()), (167, true));
        assert_eq!(s.totals(), [20, 39, 48, 66, 74, 84, 90, 120, 148, 167]);
    }

    /// Las cortas acaban como la entera: la última entrada da sus bolas de más.
    #[test]
    fn short_games_end_like_the_long_one() {
        let of = |n: usize, v: &[u8]| { let mut s = Sheet::new(n); v.iter().for_each(|p| s.roll(*p)); s };
        let s = of(3, &[10; 5]);
        assert_eq!((s.score(), s.done(), s.cells().len()), (90, true, 3));
        assert_eq!(s.cells()[2], "X X X");
        assert!(!of(3, &[10; 4]).done());
        let open = of(5, &[[3, 4]; 5].concat());
        assert_eq!((open.score(), open.done()), (35, true));
    }

    #[test]
    fn more_people_play_fewer_frames() {
        assert_eq!([1, 3, 4, 6, 7, 8].map(|n| frames(0, n)), [10, 10, 5, 5, 3, 3]);
        assert_eq!([1, 2, 3].map(|o| frames(o, 8)), [3, 5, 10]);
        // Unos diez segundos por entrada y persona: la partida por defecto no pasa de cinco o seis minutos.
        assert!((1..=8).all(|n| frames(0, n) * n * 10 <= 300));
    }

    #[test]
    fn strikes_wait_for_their_bonus() {
        assert!(play(&[10]).totals().is_empty());
        assert!(play(&[10, 3]).totals().is_empty());
        assert_eq!(play(&[10, 3, 4]).totals(), [17, 24]);
    }

    #[test]
    fn the_rack_follows_the_rules() {
        assert_eq!(play(&[]).next(), (0, 10));
        assert_eq!(play(&[4]).next(), (0, 6));
        assert_eq!(play(&[4, 3]).next(), (1, 10));
        assert_eq!(play(&[10]).next(), (1, 10));
        let mut s = play(&[10; 9]);
        assert_eq!(s.next(), (9, 10));
        s.roll(10);
        assert!(!s.done() && s.next() == (9, 10));
        s.roll(4);
        assert_eq!(s.next(), (9, 6));
        s.roll(6);
        assert!(s.done());
        let mut open = play(&[0, 0].repeat(9));
        open.roll(3);
        open.roll(4);
        assert!(open.done(), "sin pleno ni semipleno no hay tercera bola");
    }

    #[test]
    fn the_sheet_is_written_like_on_paper() {
        let of = |v: &[u8]| { let mut s = Sheet::new(WHOLE); v.iter().for_each(|p| s.roll(*p)); s };
        assert_eq!(of(&[10, 7, 3, 9, 0, 0, 0, 4]).cells(), ["X", "7 /", "9 –", "– –", "4"]);
        let mut last = [[3, 4]; 9].concat();
        last.extend([10, 10, 10]);
        assert_eq!(of(&last).cells()[9], "X X X");
        last.truncate(18);
        last.extend([6, 4, 10]);
        assert_eq!(of(&last).cells()[9], "6 / X");
        last.truncate(18);
        last.extend([10, 2, 8]);
        assert_eq!(of(&last).cells()[9], "X 2 /");
        assert_eq!(of(&[10, 4]).so_far(), 14);
        assert_eq!(of(&[3, 4, 9]).so_far(), 16);
        assert_eq!(of(&last).summary(), "83 puntos, 1 pleno y 1 semipleno");
    }
}
