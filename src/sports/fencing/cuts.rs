//! Cortes, sin pantalla: aparece algo con una dirección marcada y se lo lleva quien antes lo corta
//! bien. A ocho cortes, la ronda; al mejor de tres.

use std::f32::consts::FRAC_PI_4;

use bevy::prelude::*;

use super::rules::*;
use crate::motion::Swing;
use crate::sports::tennis::ai::{Luck, mix};

/// Lo bien que corta la CPU en cada nivel, y el campeón.
pub const SKILLS: [f32; 3] = [0.45, 0.62, 0.80];
pub const CHAMPION: f32 = 0.85;
pub const GOAL: u8 = 8;
pub const WINS: u8 = 2;
/// Lo que deja parado un fallo.
pub const PENALTY: f32 = 1.3;
/// Con ayuda: el fallo deja parado menos rato, vale casi cualquier dirección parecida y la hoja de
/// enfrente, si va sin ayuda, llega más tarde.
const SOFTER: f32 = 0.55;
const WIDER: f32 = 1.25;
pub const LAG: f32 = 0.20;
/// Del gesto a la hoja en la pieza.
pub const REACH: f32 = 0.13;
/// Lo que aguanta algo en el tocón sin que nadie lo corte.
const PATIENCE: f32 = 3.5;
/// Cosas seguidas que nadie intenta cortar antes de dar la ronda por acabada.
const IGNORED: u8 = 5;
/// Y lo que hay que respetar la campana.
const HUSH: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    Melon,
    Pineapple,
    Orange,
    Bread,
    Cheese,
    Bamboo,
    Log,
    Candle,
    /// Tres pisos: tres cortes seguidos del mismo, cada uno en su dirección.
    Cake,
    /// No se corta: quien la toca se queda temblando.
    Bell,
}

impl Thing {
    pub const PLAIN: [Thing; 8] = [Thing::Melon, Thing::Pineapple, Thing::Orange, Thing::Bread, Thing::Cheese, Thing::Bamboo, Thing::Log, Thing::Candle];
    #[cfg(test)]
    pub const ALL: [Thing; 10] = [Thing::Melon, Thing::Pineapple, Thing::Orange, Thing::Bread, Thing::Cheese, Thing::Bamboo, Thing::Log, Thing::Candle, Thing::Cake, Thing::Bell];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Round(u8),
    Go,
    /// Algo sube al tocón; la dirección aún no se ve.
    Rise(Thing),
    /// Ya se ve por dónde: hacia `dir`. La campana no lleva.
    Show { thing: Thing, dir: u8 },
    Swing { who: usize, dir: u8, wait: f32 },
    /// Cortado. `react`: segundos desde que se vio.
    Cut { who: usize, dir: u8, thing: Thing, react: f32, points: u8 },
    /// Un piso de la tarta; quedan estos.
    Slice { who: usize, dir: u8, left: u8 },
    /// Mal: por otro lado, antes de tiempo o la campana.
    Wrong { who: usize, dir: u8, why: Why },
    /// La hoja del otro llegó un pelo antes: sin castigo.
    Late(usize),
    /// Nadie la ha cortado, o la campana se va en paz.
    Leave(Thing),
    RoundTo(usize),
    Over(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Side,
    Early,
    Bell,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Presentación de la ronda, hasta este momento.
    Greet(f32),
    /// Nada en el tocón; lo siguiente sube entonces.
    Empty(f32),
    /// Subiendo o esperando: se enseña la dirección entonces.
    Risen(f32),
    /// A la vista desde este momento.
    Shown(f32),
    Won(f32),
    Over,
}

#[derive(Clone, Debug, Default)]
pub struct Cutter {
    pub human: bool,
    /// Juega con ayuda.
    pub aid: bool,
    pub skill: f32,
    pub points: u8,
    pub wins: u8,
    /// Parado por un fallo hasta entonces.
    pub stuck: f32,
    ready: f32,
    flying: Option<(u8, Vec2, f32)>,
    /// Corte decidido por la CPU: cuándo y hacia dónde.
    plan: Option<(f32, u8)>,
    pub cuts: u32,
    pub errors: u32,
    pub cakes: u32,
    pub fastest: f32,
    /// Pisos de tarta seguidos.
    layers: u8,
}

pub struct Table {
    pub clock: f32,
    left: f32,
    pub stage: Stage,
    pub round: u8,
    pub thing: Thing,
    pub dir: u8,
    pub men: [Cutter; 2],
    /// Desvío que se le perdona a una persona, en radianes.
    slack: f32,
    level: f32,
    luck: Luck,
    served: u32,
    /// Las que se han ido, seguidas, sin que nadie lo intentara.
    ignored: u8,
    pub events: Vec<News>,
}

const STEP: f32 = 1.0 / 120.0;

impl Table {
    pub fn new(human: [bool; 2], skill: [f32; 2], level: f32, seed: u64) -> Self {
        let men = std::array::from_fn(|i| Cutter { human: human[i], skill: skill[i], fastest: 99.0, ..default() });
        let mut t = Self {
            clock: 0.0, left: 0.0, stage: Stage::Greet(0.0), round: 0, thing: Thing::Melon, dir: 4, men, slack: mix(1.05, 0.62, level), level, luck: Luck::new(seed), served: 0, ignored: 0, events: vec![],
        };
        t.greet();
        t
    }

    fn greet(&mut self) {
        self.round += 1;
        self.men.iter_mut().for_each(|m| (m.points, m.stuck, m.plan, m.flying) = (0, 0.0, None, None));
        self.stage = Stage::Greet(self.clock + 1.8);
        self.events.push(News::Round(self.round));
    }

    /// Pisos de tarta que quedan.
    pub fn layers(&self) -> u8 {
        3 - self.men[0].layers.max(self.men[1].layers).min(2)
    }

    /// Gesto de una persona.
    pub fn swing(&mut self, i: usize, s: &Swing) {
        if self.men[i].human {
            let (dir, line) = cut_of(s);
            self.go(i, dir, line, (REACH - s.ago.clamp(0.0, 0.07)).max(0.06));
        }
    }

    fn go(&mut self, i: usize, dir: u8, line: Vec2, wait: f32) {
        let playing = matches!(self.stage, Stage::Empty(_) | Stage::Risen(_) | Stage::Shown(_));
        let wait = wait + if self.men[1 - i].aid && !self.men[i].aid { LAG } else { 0.0 };
        let m = &mut self.men[i];
        if !playing || self.clock < m.stuck || self.clock < m.ready || m.flying.is_some() {
            return;
        }
        m.flying = Some((dir, line, self.clock + wait));
        m.ready = self.clock + 0.38;
        self.ignored = 0;
        self.events.push(News::Swing { who: i, dir, wait });
    }

    pub fn advance(&mut self, dt: f32) {
        self.left += dt;
        while self.left >= STEP && self.stage != Stage::Over {
            self.left -= STEP;
            self.tick();
        }
    }

    fn tick(&mut self) {
        self.clock += STEP;
        let now = self.clock;
        match self.stage {
            Stage::Greet(at) if now >= at => {
                self.stage = Stage::Empty(now + 0.6);
                self.events.push(News::Go);
            }
            Stage::Empty(at) if now >= at => self.serve(),
            Stage::Risen(at) if now >= at => self.show(),
            Stage::Shown(at) if now - at > if self.thing == Thing::Bell { HUSH } else { PATIENCE } => {
                self.events.push(News::Leave(self.thing));
                self.ignored += u8::from(self.thing != Thing::Bell);
                self.clear(0.5);
                if self.ignored >= IGNORED {
                    self.forfeit();
                }
            }
            Stage::Won(at) if now >= at => match (0..2).find(|i| self.men[*i].wins >= WINS) {
                Some(w) => {
                    self.stage = Stage::Over;
                    self.events.push(News::Over(w));
                }
                None => self.greet(),
            },
            _ => {}
        }
        // Quien llegue antes con la hoja; a la vez, a suertes.
        let first = usize::from(self.luck.unit() < 0.5);
        for i in [first, 1 - first] {
            self.mind(i);
            if let Some((dir, line, at)) = self.men[i].flying && now >= at {
                self.men[i].flying = None;
                self.land(i, dir, line);
            }
        }
    }

    /// Nadie juega: la ronda es de quien vaya por delante, y si van iguales, a suertes.
    fn forfeit(&mut self) {
        self.ignored = 0;
        let [a, b] = [0, 1].map(|i| self.men[i].points);
        let heads = self.luck.unit() < 0.5;
        self.win(usize::from(if a == b { heads } else { b > a }));
    }

    fn win(&mut self, i: usize) {
        self.men[i].wins += 1;
        self.stage = Stage::Won(self.clock + 2.6);
        self.events.push(News::RoundTo(i));
    }

    fn serve(&mut self) {
        self.served += 1;
        let u = self.luck.unit();
        // La primera ronda es de lo más limpia; luego llegan la tarta y la campana.
        let extras = self.round > 1 || self.served > 6;
        self.thing = if extras && u < 0.10 && self.men.iter().all(|m| m.points < GOAL - 1) {
            Thing::Cake
        } else if extras && u < mix(0.16, 0.24, self.level) {
            Thing::Bell
        } else {
            let was = self.thing;
            loop {
                let t = Thing::PLAIN[(self.luck.unit() * 8.0) as usize % 8];
                if t != was { break t }
            }
        };
        self.men.iter_mut().for_each(|m| m.layers = 0);
        self.stage = Stage::Risen(self.clock + 0.45 + 1.15 * self.luck.unit());
        self.events.push(News::Rise(self.thing));
    }

    fn show(&mut self) {
        // Primero en cruz; con la ronda avanzada, también en diagonal.
        let eight = self.round > 1 || self.served > 5;
        let old = self.dir;
        while self.dir == old {
            self.dir = if eight { (self.luck.unit() * 8.0) as u8 % 8 } else { (self.luck.unit() * 4.0) as u8 % 4 * 2 };
        }
        self.stage = Stage::Shown(self.clock);
        self.events.push(News::Show { thing: self.thing, dir: self.dir });
        for i in 0..2 {
            let k = self.men[i].skill;
            let bell = self.thing == Thing::Bell;
            let (react, slip) = (0.52 + 0.85 * (1.0 - k).powf(1.6) + 0.5 * (0.5 - self.level).max(0.0) + self.luck.gauss() * mix(0.24, 0.13, k), self.luck.unit() < mix(0.16, 0.03, k));
            // Con la campana solo pica quien se equivoca.
            self.men[i].plan = (!bell || slip).then(|| (self.clock + react.max(0.28), if slip && !bell { (self.dir + 2 + 2 * (self.luck.unit() * 3.0) as u8) % 8 } else { self.dir }));
        }
    }

    fn mind(&mut self, i: usize) {
        if self.men[i].human {
            return;
        }
        if let Some((at, dir)) = self.men[i].plan && self.clock >= at && self.clock >= self.men[i].stuck {
            self.men[i].plan = None;
            self.go(i, dir, way(dir), REACH);
        }
    }

    fn clear(&mut self, gap: f32) {
        self.stage = Stage::Empty(self.clock + gap);
        self.men.iter_mut().for_each(|m| m.plan = None);
    }

    fn land(&mut self, i: usize, dir: u8, line: Vec2) {
        let now = self.clock;
        let wrong = |t: &mut Self, why: Why| {
            let m = &mut t.men[i];
            (m.stuck, m.errors, m.layers) = (now + PENALTY * if m.aid { SOFTER } else { 1.0 }, m.errors + 1, 0);
            t.events.push(News::Wrong { who: i, dir, why });
            // La CPU lo vuelve a intentar al despertar.
            if !t.men[i].human && matches!(t.stage, Stage::Shown(_)) && t.thing != Thing::Bell {
                t.men[i].plan = Some((now + PENALTY + mix(0.6, 0.2, t.men[i].skill), t.dir));
            }
        };
        let Stage::Shown(since) = self.stage else {
            // Un corte que llega cuando el otro ya se la llevó no es un fallo.
            if matches!(self.stage, Stage::Risen(_)) { wrong(self, Why::Early) } else { self.events.push(News::Late(i)) }
            return;
        };
        if self.thing == Thing::Bell {
            wrong(self, Why::Bell);
            self.events.push(News::Leave(Thing::Bell));
            self.clear(0.9);
            return;
        }
        let slack = if self.men[i].human { if self.men[i].aid { WIDER } else { self.slack } } else { FRAC_PI_4 * 0.6 };
        if between(line, way(self.dir)) > slack {
            wrong(self, Why::Side);
            return;
        }
        if self.thing == Thing::Cake {
            self.men[i].layers += 1;
            self.men[1 - i].layers = 0;
            let left = 3 - self.men[i].layers;
            if left > 0 {
                self.events.push(News::Slice { who: i, dir, left });
                let old = self.dir;
                self.show();
                debug_assert!(old != self.dir);
                return;
            }
            self.men[i].cakes += 1;
        }
        let points = if self.thing == Thing::Cake { 2 } else { 1 };
        let react = now - since;
        let m = &mut self.men[i];
        (m.cuts, m.points, m.fastest) = (m.cuts + u32::from(points), (m.points + points).min(GOAL), m.fastest.min(react));
        self.events.push(News::Cut { who: i, dir, thing: self.thing, react, points });
        if self.men[i].points >= GOAL {
            self.win(i);
        } else {
            // Se coge ritmo según avanza la ronda.
            self.clear(mix(0.75, 0.40, f32::from(self.men[0].points + self.men[1].points) / 14.0));
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Una persona de mentira: segundos en reaccionar, su desvío y lo que se equivoca.
    #[derive(Clone, Copy)]
    pub struct Hand {
        pub react: f32,
        pub sd: f32,
        pub slip: f32,
    }

    pub fn play(skill: f32, level: f32, hand: Hand, seed: u64) -> (Table, Vec<News>) {
        match_of(skill, level, hand, false, seed)
    }

    fn match_of(skill: f32, level: f32, hand: Hand, aid: bool, seed: u64) -> (Table, Vec<News>) {
        let mut t = Table::new([true, false], [0.5, skill], level, seed);
        t.men[0].aid = aid;
        let mut luck = Luck::new(seed + 5);
        let mut all = vec![];
        let mut go: Option<(f32, u8)> = None;
        while t.stage != Stage::Over && t.clock < 900.0 {
            t.advance(1.0 / 60.0);
            for e in t.events.drain(..) {
                if let News::Show { thing, dir } = e {
                    let slip = luck.unit() < hand.slip;
                    go = (thing != Thing::Bell || slip).then(|| (t.clock + hand.react + luck.gauss() * hand.sd, if slip { (dir + 3) % 8 } else { dir }));
                }
                all.push(e);
            }
            if let Some((at, dir)) = go && t.clock >= at && t.clock > t.men[0].stuck {
                go = None;
                let w = way(dir);
                t.swing(0, &Swing::new(0.8).side(w.x * 0.9).lift(w.y * 0.9));
            }
        }
        (t, all)
    }

    #[test]
    fn the_first_good_cut_takes_it_and_a_bad_one_hurts() {
        let mut t = Table::new([true; 2], [0.5; 2], 0.5, 4);
        while !matches!(t.stage, Stage::Shown(_)) {
            t.advance(STEP);
        }
        let w = way(t.dir);
        t.swing(0, &Swing::new(0.8).side(w.y).lift(-w.x));
        (0..30).for_each(|_| t.advance(STEP));
        assert!(t.men[0].errors == 1 && t.men[0].stuck > t.clock + 0.9);
        t.swing(0, &Swing::new(0.8).side(w.x).lift(w.y));
        t.swing(1, &Swing::new(0.8).side(w.x).lift(w.y));
        (0..30).for_each(|_| t.advance(STEP));
        assert_eq!((t.men[0].points, t.men[1].points, t.men[1].cuts), (0, 1, 1), "parado no se corta");
    }

    #[test]
    fn cutting_before_it_shows_is_a_mistake() {
        let mut t = Table::new([true; 2], [0.5; 2], 0.0, 4);
        while !matches!(t.stage, Stage::Risen(_)) {
            t.advance(STEP);
        }
        t.swing(0, &Swing::new(0.8).lift(-1.0));
        while t.men[0].flying.is_some() {
            t.advance(STEP);
        }
        assert!(t.events.iter().any(|e| matches!(e, News::Wrong { who: 0, why: Why::Early, .. })));
    }

    #[test]
    fn nobody_can_stop_a_game() {
        let mut t = Table::new([true, false], [0.5, 0.35], 0.0, 9);
        while t.stage != Stage::Over {
            t.advance(0.1);
            assert!(t.clock < 400.0);
        }
        // Y si nadie corta nada, los objetos se van y la partida también se acaba.
        for seed in 0..10 {
            let mut t = Table::new([true; 2], [0.5; 2], 0.0, seed);
            while t.stage != Stage::Over {
                t.advance(0.1);
                assert!(t.clock < 200.0);
            }
            assert!(t.events.iter().filter(|e| matches!(e, News::Leave(_))).count() >= 10 && t.men.iter().all(|m| m.cuts == 0));
        }
    }

    #[test]
    fn everything_turns_up() {
        let mut seen = std::collections::HashSet::new();
        for s in 0..12 {
            seen.extend(play(0.62, 0.5, Hand { react: 0.7, sd: 0.15, slip: 0.05 }, s).1.iter().filter_map(|e| if let News::Rise(t) = e { Some(*t) } else { None }));
        }
        assert_eq!(seen.len(), Thing::ALL.len());
    }

    /// El niño que en medio casi no gana, con ayuda gana entre un tercio y algo más de la mitad.
    #[test]
    fn a_child_with_help_has_a_match_on_medium() {
        let child = Hand { react: 0.88, sd: 0.22, slip: 0.12 };
        let wins = |aid: bool| (0..200).filter(|s| match_of(SKILLS[1], 0.5, child, aid, s * 3 + 1).0.men[0].wins == WINS).count() as f32 / 200.0;
        let (alone, helped) = (wins(false), wins(true));
        println!("niño en medio: {alone:.2}, con ayuda {helped:.2}");
        assert!(alone < 0.25 && (0.30..=0.60).contains(&helped), "{alone} {helped}");
    }

    #[test]
    fn a_child_wins_on_easy_and_the_champion_is_hard() {
        let run = |skill, level, hand| {
            let g: Vec<Table> = (0..40).map(|s| play(skill, level, hand, s * 3 + 1).0).collect();
            let won = g.iter().filter(|t| t.men[0].wins == WINS).count() as f32 / 40.0;
            let mean = |f: fn(&Table) -> f32| g.iter().map(f).sum::<f32>() / 40.0;
            println!("cpu {skill}: gana {won:.2}, {:.0} s, {:.1} cortes, {:.1} fallos, {} tartas", mean(|t| t.clock), mean(|t| t.men[0].cuts as f32), mean(|t| t.men[0].errors as f32), g.iter().map(|t| t.men[0].cakes).sum::<u32>());
            assert!((45.0..220.0).contains(&mean(|t| t.clock)));
            won
        };
        let (child, good) = (Hand { react: 0.88, sd: 0.22, slip: 0.12 }, Hand { react: 0.58, sd: 0.11, slip: 0.04 });
        let (easy, medium, hard, champion) = (run(SKILLS[0], 0.0, child), run(SKILLS[1], 0.5, good), run(SKILLS[2], 1.0, good), run(CHAMPION, 1.0, good));
        assert!(easy > 0.60 && (0.45..0.98).contains(&medium), "{easy} {medium}");
        assert!(hard <= medium && champion <= hard + 0.05 && (0.15..0.50).contains(&champion), "{hard} {champion}");
    }
}
