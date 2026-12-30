//! El reglamento: bolas, strikes, eliminados, bases, carreras y entradas. No sabe nada de física:
//! se le dice qué ha pasado con cada lanzamiento y con cada jugada.

/// Entradas de un partido, y como mucho una más si hay empate.
pub const INNINGS: u32 = 3;
pub const EXTRA: u32 = 1;
/// Carreras con las que se acaba el turno de un equipo aunque queden eliminados: que nadie se
/// pase media tarde en el campo.
pub const MERCY: u32 = 6;

/// Lo que da de sí un lanzamiento si no hay bola en juego.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Ball,
    /// Mirando o fallando el swing.
    Strike,
    Foul,
}

/// Cómo acaba el bateador, si acaba.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Sigue bateando.
    Stay,
    /// Eliminado por strikes.
    Out,
    /// Cuatro bolas: a primera andando.
    Walk,
}

/// Adónde va cada corredor en una jugada: 0 es el bateador; 1, 2 y 3, los de las bases. Una base
/// 4 es carrera, y `None`, eliminado.
pub type Moves = [Option<Option<u8>>; 4];

/// Qué pasa después de una jugada o de un lanzamiento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Sigue el mismo bateador.
    Same,
    /// Entra otro.
    Batter,
    /// Cambian los papeles.
    Switch,
    Over,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    /// Entrada, desde 1, y si batea el segundo equipo.
    pub inning: u32,
    pub bottom: bool,
    pub balls: u8,
    pub strikes: u8,
    pub outs: u8,
    /// Primera, segunda y tercera.
    pub bases: [bool; 3],
    /// Carreras de cada equipo en cada entrada. El equipo 0 batea primero.
    pub line: [Vec<u32>; 2],
    /// Bateadores que han pasado por cada equipo: decide a quién le toca.
    pub order: [usize; 2],
    pub over: bool,
}

impl Default for Game {
    fn default() -> Self {
        Self { inning: 1, bottom: false, balls: 0, strikes: 0, outs: 0, bases: [false; 3], line: [vec![0], vec![]], order: [0; 2], over: false }
    }
}

impl Game {
    /// Equipo que batea.
    pub fn bats(&self) -> usize {
        usize::from(self.bottom)
    }

    pub fn runs(&self, team: usize) -> u32 {
        self.line[team].iter().sum()
    }

    /// Carreras de esta media entrada.
    pub fn frame(&self) -> u32 {
        self.line[self.bats()].last().copied().unwrap_or(0)
    }

    /// Ganador; con el partido acabado y nadie por delante, empate.
    pub fn winner(&self) -> Option<usize> {
        let (a, b) = (self.runs(0), self.runs(1));
        (self.over && a != b).then_some(usize::from(b > a))
    }

    /// «Entrada 2», o la extra.
    pub fn title(&self) -> String {
        if self.inning > INNINGS { "Entrada extra".into() } else { format!("Entrada {}", self.inning) }
    }

    /// Un lanzamiento sin bola en juego.
    pub fn call(&mut self, c: Call) -> Verdict {
        match c {
            Call::Ball => self.balls += 1,
            Call::Strike => self.strikes += 1,
            // Una falta no elimina a nadie.
            Call::Foul => self.strikes = (self.strikes + 1).min(2),
        }
        if self.strikes >= 3 { Verdict::Out } else if self.balls >= 4 { Verdict::Walk } else { Verdict::Stay }
    }

    /// Base por bolas: empujan solo los que tienen a alguien detrás.
    pub fn walk(&self) -> Moves {
        let mut m: Moves = [Some(Some(1)), None, None, None];
        let mut push = true;
        for b in 1..=3u8 {
            push &= self.bases[b as usize - 1];
            if self.bases[b as usize - 1] {
                m[b as usize] = Some(Some(if push { b + 1 } else { b }));
            }
        }
        m
    }

    /// Apunta una jugada con el bateador acabado: quién ha llegado adónde. Devuelve cuántas
    /// carreras valen y qué viene ahora.
    pub fn settle(&mut self, m: &Moves) -> (u32, Next) {
        let outs = m.iter().filter(|r| **r == Some(None)).count() as u8;
        let mut runs = m.iter().filter(|r| **r == Some(Some(4))).count() as u32;
        let third = self.outs + outs >= 3;
        // Con el tercer eliminado no valen las carreras de una jugada forzada.
        if third && m[0] == Some(None) {
            runs = 0;
        }
        self.outs = (self.outs + outs).min(3);
        self.bases = [1, 2, 3].map(|b| m.contains(&Some(Some(b))));
        let t = self.bats();
        // En la última, con la carrera que gana se acaba: no se apuntan de más, salvo en un jonrón.
        let homer = m[0] == Some(Some(4));
        if self.bottom && self.inning >= INNINGS && !homer {
            runs = runs.min((self.runs(0) + 1).saturating_sub(self.runs(1)));
        }
        *self.line[t].last_mut().expect("cada media entrada tiene su casilla") += runs;
        (self.balls, self.strikes) = (0, 0);
        self.order[t] += 1;
        (runs, self.next())
    }

    fn next(&mut self) -> Next {
        let ahead = self.runs(1) > self.runs(0);
        if self.bottom && self.inning >= INNINGS && ahead {
            self.over = true;
            return Next::Over;
        }
        if self.outs < 3 && self.frame() < MERCY {
            return Next::Batter;
        }
        // Cambio. Si el segundo ya gana antes de batear por última vez, no hace falta.
        if self.bottom && self.inning >= INNINGS && (self.runs(0) != self.runs(1) || self.inning >= INNINGS + EXTRA) || !self.bottom && self.inning >= INNINGS && ahead {
            self.over = true;
            return Next::Over;
        }
        Next::Switch
    }

    /// Empieza la siguiente media entrada. En la extra hay ya un corredor en segunda.
    pub fn switch(&mut self) {
        if self.bottom {
            self.inning += 1;
        }
        self.bottom = !self.bottom;
        (self.balls, self.strikes, self.outs) = (0, 0, 0);
        self.bases = [false, self.inning > INNINGS, false];
        self.line[self.bats()].push(0);
    }

    #[cfg(test)]
    pub fn loaded(&self) -> bool {
        self.bases == [true; 3]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUT: Moves = [Some(None), None, None, None];

    fn strike_out(g: &mut Game) -> Next {
        assert_eq!([g.call(Call::Strike), g.call(Call::Strike), g.call(Call::Strike)], [Verdict::Stay, Verdict::Stay, Verdict::Out]);
        let stay = [1, 2, 3].map(|b: u8| g.bases[b as usize - 1].then_some(Some(b)));
        g.settle(&[Some(None), stay[0], stay[1], stay[2]]).1
    }

    #[test]
    fn counts_go_by_the_book() {
        let mut g = Game::default();
        for _ in 0..5 {
            assert_eq!(g.call(Call::Foul), Verdict::Stay, "una falta no elimina");
        }
        assert_eq!((g.strikes, g.call(Call::Strike)), (2, Verdict::Out));
        let mut g = Game::default();
        assert_eq!([(); 4].map(|_| g.call(Call::Ball)), [Verdict::Stay, Verdict::Stay, Verdict::Stay, Verdict::Walk]);
    }

    #[test]
    fn walks_only_push_who_is_forced() {
        let on = |bases: [bool; 3]| Game { bases, ..Game::default() }.walk();
        assert_eq!(on([false; 3]), [Some(Some(1)), None, None, None]);
        assert_eq!(on([false, true, false]), [Some(Some(1)), None, Some(Some(2)), None]);
        assert_eq!(on([true, false, true]), [Some(Some(1)), Some(Some(2)), None, Some(Some(3))]);
        let mut g = Game { bases: [true; 3], ..Game::default() };
        let m = g.walk();
        assert_eq!(g.settle(&m), (1, Next::Batter));
        assert!(g.loaded() && g.runs(0) == 1);
    }

    #[test]
    fn three_outs_change_sides_and_three_innings_end_it() {
        let mut g = Game::default();
        for half in 0..6 {
            assert_eq!((g.bats(), g.inning), (half % 2, half as u32 / 2 + 1));
            assert_eq!([strike_out(&mut g), strike_out(&mut g)], [Next::Batter, Next::Batter]);
            if half == 0 {
                // Una carrera para que no haya empate.
                assert_eq!(g.settle(&[Some(Some(4)), None, None, None]), (1, Next::Batter));
            }
            let next = strike_out(&mut g);
            assert_eq!(next, if half == 5 { Next::Over } else { Next::Switch }, "{half}");
            if next == Next::Switch {
                g.switch();
            }
        }
        assert_eq!((g.winner(), g.runs(0), g.runs(1)), (Some(0), 1, 0));
    }

    #[test]
    fn it_ends_as_soon_as_it_is_decided() {
        // El segundo equipo gana antes de batear por última vez.
        let mut g = Game { inning: 3, outs: 2, line: [vec![0, 0, 0], vec![1, 0]], ..Game::default() };
        assert_eq!(g.settle(&OUT).1, Next::Over);
        assert_eq!(g.winner(), Some(1));
        // Y con la carrera que gana, se acaba en el acto y solo cuenta esa.
        let mut g = Game { inning: 3, bottom: true, bases: [true; 3], line: [vec![1, 0, 0], vec![1, 0, 0]], ..Game::default() };
        assert_eq!(g.settle(&[Some(Some(2)), Some(Some(4)), Some(Some(4)), Some(Some(4))]), (1, Next::Over));
        // Un jonrón vale entero.
        let mut g = Game { inning: 3, bottom: true, bases: [true; 3], line: [vec![1, 0, 0], vec![1, 0, 0]], ..Game::default() };
        assert_eq!(g.settle(&[Some(Some(4)); 4]), (4, Next::Over));
    }

    #[test]
    fn ties_get_one_short_extra_inning() {
        let mut g = Game { inning: 3, bottom: true, outs: 2, line: [vec![0, 0, 0], vec![0, 0, 0]], ..Game::default() };
        assert_eq!(g.settle(&OUT).1, Next::Switch);
        g.switch();
        assert_eq!((g.inning, g.bases, g.title().as_str()), (4, [false, true, false], "Entrada extra"));
        g.outs = 2;
        assert_eq!(g.settle(&OUT).1, Next::Switch);
        g.switch();
        g.outs = 2;
        assert_eq!((g.settle(&OUT).1, g.winner()), (Next::Over, None));
    }

    #[test]
    fn no_run_counts_when_the_batter_is_the_last_out() {
        let mut g = Game { outs: 2, bases: [false, false, true], ..Game::default() };
        assert_eq!(g.settle(&[Some(None), None, None, Some(Some(4))]), (0, Next::Switch));
        // Con uno menos, sí: es una carrera de sacrificio.
        let mut g = Game { outs: 1, bases: [false, false, true], ..Game::default() };
        assert_eq!(g.settle(&[Some(None), None, None, Some(Some(4))]), (1, Next::Batter));
    }

    #[test]
    fn a_monster_inning_is_cut_short() {
        let mut g = Game::default();
        let mut n = 0;
        while g.settle(&[Some(Some(4)), None, None, None]).1 == Next::Batter {
            n += 1;
        }
        assert_eq!(n as u32 + 1, MERCY);
    }
}
