//! Las cuentas del recorrido: golpes, tope, a quién le toca y cómo se llama cada resultado. Valen
//! igual para el golf y para el golf con disco.

/// Hoyos de cada opción.
pub const LENGTHS: [usize; 3] = [3, 9, 18];

/// Golpes de un jugador en cada hoyo ya acabado.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub holes: Vec<u8>,
}

/// Lo más que se apunta en un hoyo: el doble del par. Ahí se recoge la bola.
pub fn cap(par: u8) -> u8 {
    par * 2
}

/// Metros desde los que se da por metida: con mucha gente, algo más lejos.
pub fn gimme(n: usize) -> f32 {
    if n > 4 { 0.9 } else { 0.6 }
}

impl Card {
    pub fn strokes(&self) -> u32 {
        self.holes.iter().map(|h| *h as u32).sum()
    }

    /// Golpes por encima (o por debajo) del par de los hoyos acabados.
    pub fn over(&self, pars: &[u8]) -> i32 {
        self.holes.iter().zip(pars).map(|(h, p)| *h as i32 - *p as i32).sum()
    }

    /// Para desempatar: los hoyos del último al primero, mejor cuantos menos golpes.
    pub fn countback(&self) -> Vec<std::cmp::Reverse<u8>> {
        self.holes.iter().rev().map(|h| std::cmp::Reverse(*h)).collect()
    }

    /// Hoyos seguidos bajo par, acabando en el último.
    pub fn birdies(&self, pars: &[u8]) -> usize {
        self.holes.iter().zip(pars).rev().take_while(|(h, p)| h < p).count()
    }

    /// Los más seguidos bajo par de todo el recorrido.
    pub fn streak(&self, pars: &[u8]) -> usize {
        (1..=self.holes.len()).map(|k| Self { holes: self.holes[..k].to_vec() }.birdies(pars)).max().unwrap_or(0)
    }
}

/// «+2», «−1» o «Par».
pub fn signed(over: i32) -> String {
    match over {
        0 => "Par".into(),
        k if k > 0 => format!("+{k}"),
        k => format!("−{}", -k),
    }
}

/// Cómo se llama acabar un hoyo con esos golpes.
pub fn called(strokes: u8, par: u8) -> &'static str {
    match strokes as i32 - par as i32 {
        _ if strokes == 1 => "¡Hoyo en uno!",
        ..=-3 => "¡Albatros!",
        -2 => "¡Eagle!",
        -1 => "¡Birdie!",
        0 => "Par",
        1 => "Bogey",
        2 => "Doble bogey",
        _ => "A por el siguiente",
    }
}

/// Orden de salida de un hoyo: quien mejor hizo el anterior; si empatan, como salieron.
pub fn honour(cards: &[Card], before: &[usize]) -> Vec<usize> {
    let mut order = before.to_vec();
    order.sort_by_key(|i| cards[*i].holes.last().copied().unwrap_or(0));
    order
}

/// Situación de un jugador en el hoyo en juego.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Play {
    pub strokes: u8,
    /// Metros que le quedan.
    pub left: f32,
    pub done: bool,
}

/// A quién le toca: primero salen todos, en su orden; luego, el más lejano. Quien ha quedado cerca
/// del hoyo sigue hasta meterla, para no ir y venir.
pub fn next(order: &[usize], plays: &[Play], last: Option<usize>) -> Option<usize> {
    if let Some(i) = order.iter().find(|i| plays[**i].strokes == 0 && !plays[**i].done) {
        return Some(*i);
    }
    let on = |i: &usize| !plays[*i].done;
    last.filter(|i| on(i) && plays[*i].left < 9.0).or_else(|| order.iter().copied().filter(on).max_by(|a, b| plays[*a].left.total_cmp(&plays[*b].left)))
}

/// En qué hoyo se decide el empate de `me`, y cuántos golpes dio en él. `holes`: los que se juegan.
pub fn explain(cards: &[Card], holes: &[usize], over: &[i32], me: usize) -> String {
    let tied = || (0..cards.len()).filter(|k| over[*k] == over[me]);
    let hole = (0..cards[me].holes.len()).rev().find(|h| tied().any(|k| cards[k].holes.get(*h) != cards[me].holes.get(*h)));
    hole.map_or(String::new(), |h| format!("desempata el hoyo {}: {}", holes[h] + 1, cards[me].holes[h]))
}

/// Qué hoyos se juegan: tres seguidos de los seis tramos del campo, la ida o la vuelta, o todos.
pub fn course(option: usize, dice: usize) -> std::ops::Range<usize> {
    let n = LENGTHS[option.min(2)];
    let from = dice % (18 / n) * n;
    from..from + n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tie_is_settled_on_the_last_hole_that_differs() {
        let cards = [vec![3, 4, 3], vec![4, 3, 3], vec![3, 3, 4]].map(|holes| Card { holes });
        assert!(cards[1].countback() > cards[0].countback() && cards[0].countback() > cards[2].countback());
        assert_eq!(explain(&cards[..2], &[3, 4, 5], &[0, 0], 0), "desempata el hoyo 5: 4");
        assert_eq!(explain(&cards, &[3, 4, 5], &[0, 0, 0], 2), "desempata el hoyo 6: 4");
    }

    #[test]
    fn cards_add_up_against_the_par() {
        let pars = [3, 4, 3, 3];
        let c = Card { holes: vec![2, 3, 2, 5] };
        assert_eq!((c.strokes(), c.over(&pars), c.birdies(&pars), c.streak(&pars)), (12, -1, 0, 3));
        assert_eq!(Card { holes: vec![2, 3] }.over(&pars), -2);
        assert_eq!([signed(0), signed(3), signed(-2)], ["Par", "+3", "−2"]);
        assert_eq!([called(1, 3), called(2, 4), called(2, 3), called(4, 4), called(8, 4)], ["¡Hoyo en uno!", "¡Eagle!", "¡Birdie!", "Par", "A por el siguiente"]);
    }

    #[test]
    fn everyone_tees_off_and_then_the_farthest_plays() {
        let mut p = [Play { left: 80.0, ..Default::default() }; 3];
        assert_eq!(next(&[2, 0, 1], &p, None), Some(2));
        p[2] = Play { strokes: 1, left: 5.0, done: false };
        assert_eq!(next(&[2, 0, 1], &p, Some(2)), Some(0), "primero salen todos");
        p[0] = Play { strokes: 1, left: 30.0, done: false };
        p[1] = Play { strokes: 1, left: 20.0, done: false };
        assert_eq!(next(&[2, 0, 1], &p, Some(1)), Some(0));
        p[0].left = 6.0;
        assert_eq!(next(&[2, 0, 1], &p, Some(0)), Some(0), "remata quien ha quedado cerca");
        p[0].done = true;
        assert_eq!(next(&[2, 0, 1], &p, Some(0)), Some(1));
        p.iter_mut().for_each(|p| p.done = true);
        assert_eq!(next(&[2, 0, 1], &p, Some(0)), None);
        let cards = [4, 2, 3].map(|h| Card { holes: vec![h] });
        assert_eq!(honour(&cards, &[0, 1, 2]), [1, 2, 0]);
    }

    #[test]
    fn every_loop_is_a_whole_stretch_of_the_course() {
        for d in 0..40 {
            for (o, n) in LENGTHS.iter().enumerate() {
                let r = course(o, d);
                assert!(r.len() == *n && r.end <= 18 && r.start.is_multiple_of(*n));
            }
        }
    }
}
