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
}
