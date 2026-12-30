//! Puntuación y turnos.

use super::course::ARROWS;
#[cfg(test)]
use super::course::STAGES;

/// Tarjeta de un jugador: los puntos de cada flecha, en orden.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub arrows: Vec<u32>,
    /// Extra de la piña dorada: solo cuenta la primera vez.
    pub fruit: bool,
}

impl Card {
    pub fn total(&self) -> u32 {
        self.arrows.iter().sum()
    }

    pub fn tens(&self) -> usize {
        self.arrows.iter().filter(|p| **p == 10).count()
    }

    /// Puntos en un puesto.
    #[cfg(test)]
    pub fn stage(&self, k: usize) -> u32 {
        self.arrows.iter().skip(k * ARROWS).take(ARROWS).sum()
    }

    /// Dieces seguidos con los que acaba.
    pub fn row(&self) -> usize {
        self.arrows.iter().rev().take_while(|p| **p == 10).count()
    }

    pub fn done(&self, stage: usize) -> bool {
        self.arrows.len() >= (stage + 1) * ARROWS
    }

    /// Lo que decide el puesto: puntos y, si empatan, dieces.
    pub fn key(&self) -> (u32, usize) {
        (self.total(), self.tens())
    }
}

/// En qué orden tiran en un puesto: el primero, según se sientan; después, quien va primero tira
/// el último, para que el final se decida al final.
pub fn order(cards: &[Card], stage: usize) -> Vec<usize> {
    let mut v: Vec<usize> = (0..cards.len()).collect();
    if stage > 0 {
        v.sort_by_key(|i| cards[*i].key());
    }
    v
}

/// Puestos finales desde 1; con los mismos puntos y los mismos dieces, empatan.
pub fn places(cards: &[Card]) -> Vec<usize> {
    cards.iter().map(|c| 1 + cards.iter().filter(|o| o.key() > c.key()).count()).collect()
}

/// Lo que necesita `me` con las `left` flechas que le quedan para ponerse por delante de todos los
/// demás: `None` si ya no llega o ya va delante.
pub fn needs(cards: &[Card], me: usize, left: usize) -> Option<u32> {
    let best = cards.iter().enumerate().filter(|(i, _)| *i != me).map(|(_, c)| c.total()).max()?;
    let gap = (best + 1).checked_sub(cards[me].total()).filter(|g| *g > 0)?;
    (gap <= left as u32 * 10).then_some(gap)
}

#[cfg(test)]
pub fn over(cards: &[Card]) -> bool {
    cards.iter().all(|c| c.done(STAGES - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(a: &[u32]) -> Card {
        Card { arrows: a.to_vec(), fruit: false }
    }

    #[test]
    fn a_card_adds_up() {
        let c = card(&[10, 8, 0, 10, 10, 10]);
        assert_eq!((c.total(), c.tens(), c.stage(0), c.stage(1), c.row()), (48, 4, 18, 30, 3));
        assert!(c.done(1) && !c.done(2) && !over(&[c]));
        assert!(over(&[card(&[2; ARROWS * STAGES])]));
        assert_eq!(card(&[10; ARROWS * STAGES]).total(), 120);
    }

    #[test]
    fn the_leader_shoots_last() {
        let cards = [card(&[10, 10, 8]), card(&[2, 2, 2]), card(&[8, 8, 8])];
        assert_eq!(order(&cards, 0), [0, 1, 2]);
        assert_eq!(order(&cards, 1), [1, 2, 0]);
    }

    #[test]
    fn ties_are_broken_by_tens() {
        let cards = [card(&[8, 8, 8]), card(&[10, 10, 4]), card(&[4, 10, 10]), card(&[10, 10, 10])];
        assert_eq!(places(&cards), [4, 2, 2, 1]);
    }

    #[test]
    fn it_knows_what_the_last_arrow_needs() {
        let cards = [card(&[10, 10, 8]), card(&[10, 10])];
        assert_eq!(needs(&cards, 1, 1), Some(9));
        assert_eq!(needs(&cards, 0, 1), None, "va delante");
        assert_eq!(needs(&[card(&[10, 10]), card(&[2])], 1, 1), None, "no llega");
        assert_eq!(needs(&[card(&[2])], 0, 1), None);
    }
}
