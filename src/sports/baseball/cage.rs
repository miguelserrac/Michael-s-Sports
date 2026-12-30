//! Los tres retos de béisbol sin pantalla: jonrones, nueve ventanas y batear al hueco.
//! Aquí se decide qué bola toca y lo que vale; el vuelo es el de siempre, el de `flight`.

use bevy::prelude::*;

use super::flight::{Hit, Kind, Path, Pitch, ZONE, bearing, contact, deliver, fly};
use crate::motion::Swing;
use crate::sports::tennis::ai::{Luck, mix};
use crate::training::Drill;

/// Bolas de cada reto.
const HOMERS: usize = 10;
const THROWS: usize = 12;
const HITS: usize = 12;
/// Lo que se le perdona a quien batea, igual para todo el mundo.
const MARGIN: f32 = 0.150;
/// Lo que se arrima a la ventana lo que se lanza.
const HELP: f32 = 0.30;
/// Media ventana, y de una a otra.
pub const PANE: Vec2 = Vec2::new(0.150, 0.158);
pub const GAP: Vec2 = Vec2::new(0.325, 0.340);
/// Hacia dónde queda cada hueco del campo, en radianes.
pub const LANES: [f32; 3] = [-0.44, 0.0, 0.44];

/// Lo que ha dado de sí una bola.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Result {
    pub points: u32,
    /// Fuera del campo.
    pub homer: bool,
    /// La ventana que rompe, y si era la encendida.
    pub pane: Option<usize>,
    pub lit: bool,
    pub fair: bool,
    /// Metros que vuela.
    pub carry: f32,
    /// Ha caído todo el panel: viene otro entero.
    pub cleared: bool,
}

pub struct Cage {
    pub drill: Drill,
    pub ball: usize,
    pub mark: u32,
    pub row: u32,
    pub pitch: Pitch,
    /// Hueco encendido.
    pub lane: usize,
    /// Ventanas que quedan, y la encendida.
    pub panes: [bool; 9],
    pub lit: usize,
    luck: Luck,
}

/// Lo que sube la bola en los jonrones: un golpe plano, el que le sale a casi todo el mundo,
/// también puede irse del campo. A quien ya golpea hacia arriba no le cambia nada.
fn loft(lift: f32) -> f32 {
    lift + 0.30 * (1.0 - lift / 0.45).clamp(0.0, 1.0)
}

/// Centro de una ventana, de izquierda a derecha y de arriba abajo.
pub fn pane(k: usize) -> Vec2 {
    ZONE + Vec2::new((k % 3) as f32 - 1.0, 1.0 - (k / 3) as f32) * GAP
}

impl Cage {
    pub fn new(drill: Drill, seed: u64) -> Self {
        let mut c = Self { drill, ball: 0, mark: 0, row: 0, pitch: Pitch::new(Kind::Fast, ZONE, 0.5, 1.0), lane: 1, panes: [true; 9], lit: 4, luck: Luck::new(seed) };
        c.tee();
        c
    }

    pub fn total(&self) -> usize {
        match self.drill {
            Drill::HomeRuns => HOMERS,
            Drill::PitchControl => THROWS,
            _ => HITS,
        }
    }

    pub fn over(&self) -> bool {
        self.ball >= self.total()
    }

    /// La última de los jonrones es de oro y vale doble.
    pub fn golden(&self) -> bool {
        self.drill == Drill::HomeRuns && self.ball + 1 == HOMERS
    }

    /// Media anchura del hueco: se va cerrando.
    pub fn half(&self) -> f32 {
        [0.23, 0.19, 0.155][(self.ball * 3 / HITS).min(2)]
    }

    /// Prepara la bola que toca: cada vez más rápida y con más variedad.
    fn tee(&mut self) {
        let hard = self.ball as f32 / (self.total() - 1).max(1) as f32;
        let r = self.luck.unit();
        let kind = if self.ball < 3 || r < 0.50 { Kind::Fast } else if r < 0.75 { Kind::Slow } else { Kind::Curve };
        let stray = Vec2::new(self.luck.both(), self.luck.both()) * mix(0.05, 0.17, hard);
        self.pitch = Pitch::new(kind, ZONE + stray, mix(0.45, 1.0, hard), mix(1.0, 0.86, hard));
        if self.drill == Drill::BatContact {
            // Nunca el mismo hueco dos veces; el primero, el de en medio.
            self.lane = if self.ball == 0 { 1 } else { (self.lane + 1 + usize::from(self.luck.unit() < 0.5)) % 3 };
        }
        if !self.panes[self.lit] || self.ball > 0 {
            let left: Vec<usize> = (0..9).filter(|k| self.panes[*k]).collect();
            self.lit = left[(self.luck.unit() * left.len() as f32) as usize % left.len()];
        }
    }

    pub fn next(&mut self) {
        self.ball += 1;
        if !self.over() {
            self.tee();
        }
    }

    /// El bate contra la bola; `late`, en segundos respecto al momento justo.
    pub fn bat(&mut self, g: &Swing, late: f32) -> Option<Hit> {
        let g = &Swing { lift: if self.drill == Drill::HomeRuns { loft(g.lift) } else { g.lift }, ..*g };
        let luck = &mut self.luck;
        contact(&self.pitch, g, late, MARGIN, &mut |sd| sd * luck.gauss())
    }

    /// Apunta lo que ha hecho una bola bateada; `None`, al aire o sin batear.
    pub fn judge(&mut self, path: Option<&Path>) -> Result {
        let mut r = Result::default();
        if let Some(p) = path {
            (r.fair, r.carry, r.homer) = (p.fair(), p.carry(), p.homer());
            if self.drill == Drill::HomeRuns {
                r.points = if !r.homer { 0 } else if self.golden() { 2 } else { 1 };
            } else if r.fair {
                let off = (bearing(p.landing()) - LANES[self.lane]).abs() - self.half();
                r.lit = off <= 0.0;
                // De lleno, cien y lo que lleve la racha; por poco, algo.
                r.points = if r.lit { 100 + 10 * self.row.min(5) } else if off < 0.12 { 25 } else { 0 };
            }
        }
        self.tally(r, if self.drill == Drill::HomeRuns { r.homer } else { r.lit })
    }

    /// Lanza hacia las ventanas.
    pub fn throw(&mut self, g: &Swing) -> Pitch {
        let luck = &mut self.luck;
        self.pitch = deliver(g, Kind::Fast, 0.92, HELP, &mut |sd| sd * luck.gauss());
        self.pitch
    }

    /// La bola llega al panel.
    pub fn smash(&mut self) -> Result {
        let at = self.pitch.target;
        let hit = (0..9).find(|k| self.panes[*k] && (at - pane(*k)).abs().cmple(PANE + Vec2::splat(0.03)).all());
        let mut r = Result { pane: hit, ..default() };
        if let Some(k) = hit {
            self.panes[k] = false;
            r.lit = k == self.lit;
            r.points = if r.lit { 2 } else { 1 };
            if self.panes == [false; 9] {
                self.panes = [true; 9];
                r.cleared = true;
            }
        }
        self.tally(r, r.points > 0)
    }

    fn tally(&mut self, r: Result, good: bool) -> Result {
        self.mark += r.points;
        self.row = if good { self.row + 1 } else { 0 };
        r
    }

    /// Gesto y retraso de alguien que apunta bien y falla `sway` (en desviaciones) y `slip` segundos.
    pub fn intent(&mut self, power: f32, slip: f32, sway: f32) -> (Swing, f32) {
        let mut n = |sd: f32| sd * self.luck.gauss();
        match self.drill {
            Drill::PitchControl => {
                let want = (pane(self.lit) - ZONE) / (super::flight::HALF * 1.30 * (1.0 - 0.42 * HELP));
                (Swing { power: 0.8, side: (n(sway) - want.x).clamp(-1.4, 1.4), lift: (want.y + n(sway)).clamp(-1.0, 1.0), spin: 0.0, ago: 0.0 }, 0.0)
            }
            Drill::HomeRuns => (Swing { power: (power + n(sway * 0.4)).clamp(0.2, 1.25), side: 0.0, lift: 0.45 + n(sway), spin: 0.0, ago: 0.0 }, n(slip)),
            _ => {
                let late = LANES[self.lane] / 1.12 * MARGIN;
                (Swing { power, side: 0.0, lift: 0.1 + n(sway), spin: 0.0, ago: 0.0 }, late + n(slip))
            }
        }
    }

    /// Lo que hace la CPU. `k`, de 0 a 1, lo bien que juega.
    pub fn robot(&mut self, k: f32) -> (Swing, f32) {
        self.intent(mix(0.75, 1.1, k), mix(0.075, 0.022, k), mix(0.40, 0.10, k))
    }
}

/// Vuelo de una bola bateada, desde donde la coge el bate.
pub fn flight(mut h: Hit, from: Vec3) -> Path {
    h.from = from;
    fly(&h)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Alguien que juega: fuerza, segundos que falla y lo que se le va el gesto.
    #[derive(Clone, Copy)]
    struct Hand(f32, f32, f32);

    const KID: Hand = Hand(0.80, 0.078, 0.46);
    const ADULT: Hand = Hand(0.95, 0.045, 0.27);
    const EXPERT: Hand = Hand(1.12, 0.016, 0.09);

    fn run(d: Drill, h: Hand, seed: u64) -> f32 {
        let mut c = Cage::new(d, seed);
        while !c.over() {
            let (g, late) = c.intent(h.0, h.1, h.2);
            if d == Drill::PitchControl {
                c.throw(&g);
                c.smash();
            } else {
                let path = c.bat(&g, late).map(|h| flight(h, h.from));
                c.judge(path.as_ref());
            }
            c.next();
        }
        c.mark as f32
    }

    /// El niño saca bronce a la primera, quien se maneja plata u oro, y el platino existe.
    #[test]
    fn medals_match_the_bats() {
        let mut wrong = vec![];
        for d in [Drill::HomeRuns, Drill::PitchControl, Drill::BatContact] {
            let all = [KID, ADULT, EXPERT].map(|h| {
                let mut v: Vec<f32> = (1..60).map(|s| run(d, h, s * 17)).collect();
                v.sort_by(f32::total_cmp);
                v
            });
            println!("{d:?}: {:?}", all.iter().map(|v| [v[0], v[14], v[29], v[44], v[58]]).collect::<Vec<_>>());
            if d.medal(all[0][29]) != 1 { wrong.push(format!("{d:?}: niño {}", all[0][29])) }
            if !((2..=3).contains(&d.medal(all[1][29]))) { wrong.push(format!("{d:?}: {}", all[1][29])) }
            if !(d.medal(all[2][29]) >= 3 && d.medal(all[2][58]) == 4) { wrong.push(format!("{d:?}: {} {}", all[2][29], all[2][58])) }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn windows_break_once_and_the_lit_one_pays_double() {
        let mut c = Cage::new(Drill::PitchControl, 5);
        c.lit = 0;
        c.pitch.target = pane(0);
        assert_eq!(c.smash().points, 2);
        assert_eq!(c.smash().points, 0, "ya estaba rota");
        c.pitch.target = pane(8);
        assert_eq!((c.smash().points, c.mark), (1, 3));
        c.panes = std::array::from_fn(|k| k == 4);
        c.pitch.target = pane(4);
        assert!(c.smash().cleared && c.panes == [true; 9]);
    }

    #[test]
    fn a_perfect_swing_reaches_every_gap() {
        for lane in 0..3 {
            let mut c = Cage::new(Drill::BatContact, 11);
            let good = (0..20).filter(|_| {
                c.lane = lane;
                let (g, late) = c.intent(0.95, 0.0, 0.0);
                let p = c.bat(&g, late).map(|h| flight(h, h.from));
                c.judge(p.as_ref()).lit
            }).count();
            assert!(good >= 14, "hueco {lane}: {good} de 20");
        }
    }

    /// Con fuerza pero sin levantar el bate, algún jonrón cae; hacia arriba, más.
    #[test]
    fn a_flat_swing_can_leave_the_park() {
        let homers = |lift: f32| {
            let mut v: Vec<u32> = (0..41).map(|s| {
                let mut c = Cage::new(Drill::HomeRuns, s * 17 + 1);
                while !c.over() {
                    let path = c.bat(&Swing::new(0.88).lift(lift), if c.ball.is_multiple_of(2) { 0.03 } else { -0.03 }).map(|h| flight(h, h.from));
                    c.judge(path.as_ref());
                    c.next();
                }
                c.mark
            }).collect();
            v.sort();
            v[20]
        };
        let (flat, up) = (homers(0.0), homers(0.6));
        assert!((1..=4).contains(&flat) && up > flat, "{flat} {up}");
    }

    #[test]
    fn missing_is_worth_nothing() {
        let mut c = Cage::new(Drill::HomeRuns, 2);
        c.row = 3;
        assert_eq!((c.judge(None).points, c.row), (0, 0));
    }
}
