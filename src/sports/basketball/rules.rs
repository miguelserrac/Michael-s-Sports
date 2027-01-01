//! El concurso de triples: carros, puntos, rachas y quién va ganando.

/// Carros, balones en cada uno y segundos.
pub const CARTS: usize = 5;
pub const EACH: usize = 5;
pub const BALLS: usize = CARTS * EACH;
pub const SECONDS: f32 = 60.0;

/// Puntos que vale un balón: el último de cada carro, doble.
pub fn worth(ball: usize) -> u32 {
    if is_money(ball) { 2 } else { 1 }
}

pub fn is_money(ball: usize) -> bool {
    ball % EACH == EACH - 1
}

/// Lo que ha hecho alguien: cada balón, dentro o fuera. Los que faltan no se han tirado.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub shots: Vec<bool>,
}

impl Card {
    pub fn points(&self) -> u32 {
        self.shots.iter().enumerate().filter(|(_, good)| **good).map(|(k, _)| worth(k)).sum()
    }

    pub fn made(&self) -> usize {
        self.shots.iter().filter(|s| **s).count()
    }

    /// La racha más larga: el primer balón y cuántos.
    pub fn streak(&self) -> (usize, usize) {
        let (mut best, mut n) = ((0, 0), 0);
        for (k, good) in self.shots.iter().enumerate() {
            n = if *good { n + 1 } else { 0 };
            if n > best.1 {
                best = (k + 1 - n, n);
            }
        }
        best
    }

    /// Aciertos seguidos hasta ahora mismo.
    pub fn hot(&self) -> usize {
        self.shots.iter().rev().take_while(|s| **s).count()
    }

    /// Lo más que puede sumar todavía.
    pub fn most(&self) -> u32 {
        self.points() + (self.shots.len()..BALLS).map(worth).sum::<u32>()
    }
}

/// Rondas de desempate como mucho: si ni así, comparten el puesto.
pub const EXTRAS: usize = 3;
/// En el desempate se tira un solo carro, el de enfrente del aro, contra un reloj corto.
pub const EXTRA_CART: usize = 2;
pub const EXTRA_SECONDS: f32 = 16.0;

/// Las marcas de alguien: los puntos del minuto y los de cada desempate que ha jugado.
pub type Marks = Vec<u32>;

/// Quiénes siguen empatados en cabeza y tienen que tirar otra ronda. Vacío si ya hay ganador o se
/// han jugado todas.
pub fn playoff(marks: &[Marks]) -> Vec<usize> {
    let Some(top) = marks.iter().max() else { return vec![] };
    let tied: Vec<usize> = (0..marks.len()).filter(|i| marks[*i] == *top).collect();
    if tied.len() < 2 || top.len() > EXTRAS { vec![] } else { tied }
}

/// Puestos: mandan los puntos del minuto y, entre iguales, cada desempate por orden.
pub fn standings(marks: &[Marks]) -> Vec<usize> {
    marks.iter().map(|m| 1 + marks.iter().filter(|o| *o > m).count()).collect()
}

/// Puntos que le faltan a `i` para ponerse solo en cabeza.
pub fn needs(cards: &[Card], i: usize) -> Option<u32> {
    let best = cards.iter().enumerate().filter(|(k, c)| *k != i && !c.shots.is_empty()).map(|(_, c)| c.points()).max()?;
    let mine = cards[i].points();
    (mine <= best).then(|| best + 1 - mine)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_perfect_round_is_thirty() {
        let c = Card { shots: vec![true; BALLS] };
        assert_eq!((c.points(), c.made(), c.streak()), (30, 25, (0, 25)));
        assert_eq!((Card::default().points(), Card::default().most()), (0, 30));
        assert_eq!((0..BALLS).filter(|k| is_money(*k)).collect::<Vec<_>>(), [4, 9, 14, 19, 24]);
    }

    #[test]
    fn a_tie_at_the_top_is_played_off_with_an_end() {
        let mut m = vec![vec![14], vec![9], vec![14], vec![9]];
        assert_eq!(playoff(&m), [0, 2], "solo quienes van en cabeza");
        (m[0], m[2]) = (vec![14, 3], vec![14, 3]);
        assert_eq!((playoff(&m), standings(&m)), (vec![0, 2], vec![1, 3, 1, 3]));
        m[2] = vec![14, 3, 4];
        m[0] = vec![14, 3, 1];
        assert_eq!((playoff(&m), standings(&m)), (vec![], vec![2, 3, 1, 3]));
        // Clavados hasta el final: se acaba igual y comparten el puesto.
        let m = vec![[vec![5], vec![2; EXTRAS]].concat(); 2];
        assert_eq!((playoff(&m), standings(&m)), (vec![], vec![1, 1]));
        assert!(playoff(&[vec![12]]).is_empty());
    }

    #[test]
    fn streaks_and_what_is_left() {
        let c = Card { shots: vec![true, false, true, true, true, false, true] };
        assert_eq!((c.points(), c.streak(), c.hot()), (6, (2, 3), 1));
        assert_eq!(c.most(), 6 + 30 - 8);
        let cards = [Card { shots: vec![true, true] }, c, Card::default()];
        assert_eq!((needs(&cards, 0), needs(&cards, 1), needs(&cards, 2)), (Some(5), None, Some(7)));
    }
}
