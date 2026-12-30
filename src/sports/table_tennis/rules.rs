//! Marcador de un juego de tenis de mesa: a 6, 11 o 21, con dos de diferencia, y dos saques cada
//! uno; a partir de iguales al final, uno y uno.

/// Puntos a los que se juega con cada opción.
pub const TARGETS: [u8; 3] = [6, 11, 21];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Score {
    pub points: [u8; 2],
    pub to: u8,
    /// Quien saca primero.
    pub first: usize,
}

impl Score {
    pub fn new(to: u8, first: usize) -> Self {
        Self { points: [0; 2], to, first }
    }

    /// Se decide por dos puntos de diferencia: ya se ha llegado a iguales al final.
    pub fn deuce(&self) -> bool {
        self.points.iter().all(|p| *p + 1 >= self.to)
    }

    pub fn server(&self) -> usize {
        let played = (self.points[0] + self.points[1]) as usize;
        (self.first + if self.deuce() { played } else { played / 2 }) % 2
    }

    pub fn winner(&self) -> Option<usize> {
        (0..2).find(|i| self.points[*i] >= self.to && self.points[*i] >= self.points[1 - i] + 2)
    }

    pub fn match_point(&self, i: usize) -> bool {
        self.winner().is_none() && {
            let mut next = self.clone();
            next.points[i] += 1;
            next.winner() == Some(i)
        }
    }

    pub fn point(&mut self, i: usize) {
        if self.winner().is_none() {
            self.points[i] += 1;
        }
    }

    /// Diferencia a favor de `i`.
    #[cfg(test)]
    pub fn lead(&self, i: usize) -> i32 {
        self.points[i] as i32 - self.points[1 - i] as i32
    }

    /// Lo que se canta antes de sacar, desde quien saca.
    pub fn call(&self) -> String {
        let s = self.server();
        let (a, b) = (self.points[s], self.points[1 - s]);
        match (a, b) {
            (0, 0) => String::new(),
            _ if a == b && self.deuce() => "Iguales".into(),
            _ if self.deuce() => "Ventaja".into(),
            _ if a == b => format!("{a} iguales"),
            _ => format!("{a} a {b}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(to: u8, who: &[usize]) -> Score {
        let mut s = Score::new(to, 0);
        who.iter().for_each(|i| s.point(*i));
        s
    }

    #[test]
    fn two_serves_each_and_then_one_and_one() {
        let mut s = Score::new(11, 1);
        let mut servers = vec![];
        for k in 0..24 {
            servers.push(s.server());
            s.point(k % 2);
        }
        assert_eq!(&servers[..8], &[1, 1, 0, 0, 1, 1, 0, 0]);
        // Desde el diez iguales, de uno en uno.
        assert_eq!(&servers[20..], &[1, 0, 1, 0]);
    }

    #[test]
    fn it_takes_two_points_of_difference() {
        for to in TARGETS {
            let level: Vec<usize> = (0..(to as usize - 1) * 2).map(|k| k % 2).collect();
            let mut s = run(to, &level);
            assert!(s.deuce() && s.winner().is_none() && !s.match_point(0));
            s.point(0);
            assert!(s.winner().is_none() && s.match_point(0) && !s.match_point(1));
            assert_eq!(s.points[0], to);
            s.point(1);
            assert_eq!((s.winner(), s.call().as_str()), (None, "Iguales"));
            s.point(1);
            s.point(1);
            assert_eq!((s.winner(), s.lead(1)), (Some(1), 2));
            // Lo que venga después no cuenta.
            let end = s.clone();
            s.point(0);
            assert_eq!(s, end);
        }
    }

    #[test]
    fn a_whitewash_ends_at_the_target() {
        let s = run(6, &[0; 9]);
        assert_eq!((s.points, s.winner(), s.lead(0)), ([6, 0], Some(0), 6));
        assert!(run(6, &[0; 5]).match_point(0));
        assert_eq!(run(11, &[1, 1, 0]).call(), "2 a 1");
    }
}
