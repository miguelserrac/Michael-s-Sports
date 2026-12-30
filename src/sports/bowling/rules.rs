//! Puntuación de los bolos de diez entradas.

/// Bolos derribados en cada bola de un jugador, seguidas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet(pub Vec<u8>);

impl Sheet {
    /// Primera bola de cada entrada empezada.
    fn starts(&self) -> Vec<usize> {
        let (mut v, mut k) = (vec![], 0);
        while k < self.0.len() && v.len() < 10 {
            v.push(k);
            k += if self.0[k] == 10 { 1 } else { 2 };
        }
        v
    }

    /// Puntos de cada entrada ya cerrada, acumulados. Un pleno o un semipleno esperan a las
    /// bolas que les suman.
    pub fn totals(&self) -> Vec<u16> {
        let b = |k: usize| self.0.get(k).map(|v| *v as u16);
        let mut sum = 0;
        let mut out = vec![];
        for k in self.starts() {
            let first = self.0[k] == 10;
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
        self.score() + self.starts().get(closed).map_or(0, |&k| self.0[k..].iter().map(|v| *v as u16).sum())
    }

    /// ¿Ha tirado ya todas sus bolas?
    pub fn done(&self) -> bool {
        self.totals().len() == 10
    }

    /// Entrada en la que está, de 0 a 9, y cuántos bolos quedan en pie para su próxima bola.
    pub fn next(&self) -> (usize, u8) {
        let s = self.starts();
        let Some(&k) = s.last() else { return (0, 10) };
        let here = &self.0[k..];
        if s.len() == 10 {
            // La décima da bolas de más: tras un pleno o un semipleno, bolos nuevos.
            let up = match here {
                [10] | [10, 10] => 10,
                [10, a] => 10 - a,
                [a] => 10 - a,
                _ => 10,
            };
            return (9, up);
        }
        match here {
            [10] | [_, _] => (s.len(), 10),
            [a] => (s.len() - 1, 10 - a),
            _ => (s.len(), 10),
        }
    }

    /// ¿Ha empezado ya la décima entrada?
    pub fn starts_tenth(&self) -> bool {
        self.starts().len() == 10
    }

    /// Lo que se escribe en cada entrada: «X», «7 /», «9 –».
    pub fn cells(&self) -> Vec<String> {
        let mark = |v: u8| if v == 0 { "–".to_string() } else { v.to_string() };
        let starts = self.starts();
        starts.iter().enumerate().map(|(i, &k)| {
            let here = &self.0[k..starts.get(i + 1).copied().unwrap_or(self.0.len())];
            // En la décima puede haber tres bolas, y tras un pleno se cuenta de nuevo.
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
        self.0.push(pins.min(self.next().1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(balls: &[u8]) -> Sheet {
        let mut s = Sheet::default();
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
        let of = |v: &[u8]| { let mut s = Sheet::default(); v.iter().for_each(|p| s.roll(*p)); s };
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
