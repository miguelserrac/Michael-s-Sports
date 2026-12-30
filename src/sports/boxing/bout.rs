//! El combate, sin pantalla: puñetazos, guardia, esquivas, contragolpes, aguante, cuentas y decisión
//! a los puntos. `Bout::advance` deja en `events` lo que ha pasado.

use bevy::prelude::*;

use crate::motion::{Side, Source, Swing};
use crate::sports::tennis::ai::{Luck, mix};

pub const STEP: f32 = 1.0 / 120.0;
pub const ROUNDS: u8 = 3;
/// Segundos de cada asalto y del descanso.
pub const ROUND: f32 = 50.0;
pub const REST: f32 = 5.0;
/// Lo que tarda en contar cada número.
pub const COUNT: f32 = 0.85;
/// Lo buena que es la CPU y lo que se perdona, en fácil, medio y difícil.
pub const SKILLS: [f32; 3] = [0.30, 0.55, 0.80];
pub const LEVELS: [f32; 3] = [0.0, 0.40, 0.75];
pub const CHAMPION: f32 = 1.0;

// Solo mientras se ajusta: el buscador de las pruebas cambia estos números.
#[cfg(test)]
thread_local!(pub static KNOBS: std::cell::Cell<[f32; 12]> = const { std::cell::Cell::new([f32::NAN; 12]) });
fn knob(_k: usize, d: f32) -> f32 {
    #[cfg(test)]
    { let v = KNOBS.get()[_k]; if !v.is_nan() { return v } }
    d
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Jab,
    Hook,
    Upper,
    /// Al cuerpo: pasa por debajo de la guardia y quita aire.
    Body,
}

impl Kind {
    /// Del gesto al impacto.
    pub fn lead(self) -> f32 {
        match self {
            Kind::Jab => 0.15,
            Kind::Body => 0.19,
            Kind::Hook => 0.22,
            Kind::Upper => 0.24,
        }
    }

    fn harm(self) -> f32 {
        match self {
            Kind::Jab => 4.5,
            Kind::Body => 3.4,
            Kind::Hook => 7.0,
            Kind::Upper => 8.5,
        }
    }

    fn cost(self) -> f32 {
        match self {
            Kind::Jab => 0.075,
            Kind::Body => 0.095,
            Kind::Hook => 0.12,
            Kind::Upper => 0.15,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Kind::Jab => "Directo",
            Kind::Hook => "Gancho",
            Kind::Upper => "Gancho arriba",
            Kind::Body => "Al cuerpo",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub kind: Kind,
    pub hand: Side,
    /// 0,7 flojo, 1,2 con todo.
    pub force: f32,
}

pub fn other(s: Side) -> Side {
    if s == Side::Left { Side::Right } else { Side::Left }
}

/// El golpe de un gesto. Los puños se alternan solos; con el dedo o las teclas, cada lado es su
/// puño y repetir lado da un gancho. Inclinado se va al cuerpo, menos con las teclas, donde las
/// flechas ya eligen el golpe.
pub fn blow_of(s: &Swing, source: Source, last: Option<(Side, f32)>, lean: f32) -> Blow {
    let force = mix(0.75, 1.2, (s.power / 1.1).clamp(0.0, 1.0));
    let turn = last.map_or(Side::Left, |l| other(l.0));
    if source != Source::Sensors {
        let hand = if s.side > 0.2 { Side::Right } else if s.side < -0.2 { Side::Left } else { turn };
        let again = last.is_some_and(|l| l.0 == hand && l.1 < 0.9);
        let kind = if source == Source::Touch && lean.abs() > 0.4 || s.lift < -0.4 { Kind::Body } else if s.lift > 0.4 { Kind::Upper } else if again { Kind::Hook } else { Kind::Jab };
        return Blow { kind, hand, force };
    }
    let kind = if lean.abs() > 0.45 || s.lift < -0.45 {
        Kind::Body
    } else if s.lift > 0.55 {
        Kind::Upper
    } else if s.side.abs() > 0.55 {
        Kind::Hook
    } else {
        Kind::Jab
    };
    Blow { kind, hand: turn, force }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Free,
    /// Armando un golpe que saldrá en `at`: se ve venir.
    Wind { blow: Blow, at: f32 },
    Punch { blow: Blow, at: f32 },
    Back(f32),
    /// Al descubierto tras fallar, o aturdido: hasta entonces.
    Open(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Round(u8),
    Go,
    Wind { who: usize, blow: Blow, secs: f32 },
    /// Amago: baja el puño y arma otro golpe.
    Feint { who: usize, blow: Blow, secs: f32 },
    Punch { who: usize, blow: Blow, wait: f32 },
    Hit { who: usize, blow: Blow, harm: f32, counter: bool },
    /// Contra los guantes.
    Covered { who: usize, blow: Blow },
    /// El otro se ha inclinado a tiempo.
    Dodged { who: usize, blow: Blow },
    Tired(usize),
    Down(usize),
    /// Va por este número.
    Count(u8),
    Up(usize),
    Bell { round: u8, to: Option<usize> },
    Over { winner: usize, how: How },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// No se levanta a tiempo.
    Count,
    /// Tres veces en la lona en el mismo asalto.
    Three,
    Points,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Greet(f32),
    Fight,
    /// Uno en la lona, desde este momento.
    Floor { who: usize, since: f32 },
    /// Ya en pie; el árbitro da paso entonces.
    Rise(f32),
    Rest(f32),
    Over,
}

#[derive(Clone, Debug)]
pub struct Boxer {
    pub human: bool,
    pub skill: f32,
    /// De 0 a 1.
    pub health: f32,
    pub stamina: f32,
    pub doing: Move,
    pub cover: bool,
    /// Inclinado: −1 a su izquierda, 1 a su derecha.
    pub lean: f32,
    /// Desde cuándo está inclinado, y hasta cuándo no puede volver a hacerlo.
    leaned: f32,
    stiff: f32,
    last: Option<(Side, f32)>,
    /// Derribos en todo el combate y en el asalto.
    pub downs: u32,
    round_downs: u8,
    /// Ganas de levantarse, de 0 a 1.
    pub effort: f32,
    /// Golpes limpios y daño del asalto, y de todo el combate.
    pub clean: u32,
    harm: f32,
    pub total: f32,
    pub counters: u32,
    pub points: u32,
    pub rounds: u8,
    /// Cabeza de la CPU.
    think: f32,
    feint: bool,
    duck: Option<(f32, f32)>,
    combo: u8,
    /// Guantes arriba hasta entonces, por haber encajado.
    shy: f32,
    habit: (Kind, u32),
}

impl Boxer {
    fn new(human: bool, skill: f32) -> Self {
        Self {
            human, skill, health: 1.0, stamina: 1.0, doing: Move::Free, cover: false, lean: 0.0, leaned: 0.0, stiff: 0.0, last: None, downs: 0, round_downs: 0, effort: 0.0, clean: 0, harm: 0.0, total: 0.0, counters: 0, points: 0, rounds: 0, think: 0.0,
            feint: false, duck: None, combo: 0, shy: 0.0, habit: (Kind::Jab, 0),
        }
    }

    /// Cuántas veces seguidas ha repetido este golpe.
    pub fn habit_of(&self, kind: Kind) -> u32 {
        if self.habit.0 == kind { self.habit.1 } else { 0 }
    }

    pub fn open(&self) -> bool {
        matches!(self.doing, Move::Open(_))
    }
}

pub struct Bout {
    pub clock: f32,
    left: f32,
    pub stage: Stage,
    pub round: u8,
    /// Segundos de asalto que quedan.
    pub time: f32,
    pub men: [Boxer; 2],
    level: f32,
    counted: u8,
    pub result: Option<(usize, How)>,
    luck: Luck,
    pub events: Vec<News>,
}

impl Bout {
    pub fn new(human: [bool; 2], skill: [f32; 2], level: f32, seed: u64) -> Self {
        let mut b = Self { clock: 0.0, left: 0.0, stage: Stage::Greet(0.0), round: 0, time: ROUND, men: std::array::from_fn(|i| Boxer::new(human[i], skill[i])), level, counted: 0, result: None, luck: Luck::new(seed), events: vec![] };
        b.greet();
        b
    }

    fn greet(&mut self) {
        self.round += 1;
        self.time = ROUND;
        let first = self.round == 1;
        for m in &mut self.men {
            (m.doing, m.cover, m.lean, m.round_downs, m.harm, m.stamina, m.duck) = (Move::Free, false, 0.0, 0, 0.0, 1.0, None);
            if !first { m.health = (m.health + 0.30).min(1.0) }
        }
        self.stage = Stage::Greet(self.clock + if first { 1.8 } else { 1.5 });
        self.events.push(News::Round(self.round));
    }

    /// Lo que se ve venir un golpe de la CPU.
    fn warn(&self, i: usize, kind: Kind) -> f32 {
        mix(0.92, knob(11, 0.46), self.level) * mix(1.12, 0.86, self.men[i].skill) * if kind == Kind::Jab { 0.85 } else { 1.1 }
    }

    /// Puñetazo de una persona. En la lona, ayuda a levantarse.
    pub fn swing(&mut self, i: usize, s: &Swing, source: Source) {
        if !self.men[i].human {
            return;
        }
        if matches!(self.stage, Stage::Floor { who, .. } if who == i) {
            self.push(i);
            return;
        }
        let now = self.clock;
        if self.stage != Stage::Fight || !matches!(self.men[i].doing, Move::Free) {
            return;
        }
        let last = self.men[i].last.map(|l| (l.0, now - l.1));
        let blow = blow_of(s, source, last, self.men[i].lean);
        self.throw(i, blow, (blow.kind.lead() - s.ago.clamp(0.0, 0.08)).max(0.07));
    }

    /// Un empujón para levantarse: cada derribo cuesta más.
    fn push(&mut self, i: usize) {
        let need = [7.0, 11.0, 16.0][(self.men[i].downs.max(1) as usize - 1).min(2)];
        self.men[i].effort = (self.men[i].effort + 1.0 / need).min(1.0);
    }

    /// Guardia y cintura de una persona.
    pub fn stance(&mut self, i: usize, cover: bool, lean: f32) {
        if self.men[i].human {
            self.pose(i, cover, lean);
        }
    }

    fn pose(&mut self, i: usize, cover: bool, lean: f32) {
        let now = self.clock;
        let m = &mut self.men[i];
        let free = matches!(m.doing, Move::Free | Move::Back(_));
        m.cover = cover && free;
        let want = if lean.abs() > 0.35 && !cover && !m.open() { lean.signum() } else { 0.0 };
        if want == 0.0 {
            // Al enderezarse, un respiro antes de volver a esquivar.
            if m.lean != 0.0 { m.stiff = now + 0.18 }
            m.lean = 0.0;
        } else if m.lean == want {
            // Nadie se queda a vivir inclinado.
            if now - m.leaned > 0.85 { (m.lean, m.stiff) = (0.0, now + 0.55) }
        } else if now > m.stiff {
            (m.lean, m.leaned) = (want, now);
        }
    }

    fn throw(&mut self, i: usize, blow: Blow, wait: f32) {
        let now = self.clock;
        let m = &mut self.men[i];
        let weak = m.stamina < 0.12;
        m.stamina = (m.stamina - blow.kind.cost() * knob(5, 1.0)).max(0.0);
        m.last = Some((blow.hand, now));
        m.cover = false;
        m.habit = if m.habit.0 == blow.kind { (blow.kind, m.habit.1 + 1) } else { (blow.kind, 1) };
        let blow = Blow { force: if weak { blow.force * 0.4 } else { blow.force }, ..blow };
        m.doing = Move::Punch { blow, at: now + wait };
        self.events.push(News::Punch { who: i, blow, wait });
        if weak {
            self.events.push(News::Tired(i));
        }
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
            Stage::Greet(at) | Stage::Rise(at) if now >= at => {
                let first = matches!(self.stage, Stage::Greet(_));
                self.stage = Stage::Fight;
                self.men.iter_mut().for_each(|m| (m.doing, m.think) = (Move::Free, now + mix(1.0, 0.45, m.skill)));
                if first { self.events.push(News::Go) }
            }
            Stage::Fight => self.fight(),
            Stage::Floor { who, since } => self.floor(who, since),
            Stage::Rest(at) if now >= at => self.greet(),
            _ => {}
        }
    }

    fn fight(&mut self) {
        let now = self.clock;
        self.time -= STEP;
        for m in &mut self.men {
            if let Move::Back(until) | Move::Open(until) = m.doing && now >= until {
                m.doing = Move::Free;
                // Una CPU con oficio vuelve siempre con los guantes arriba.
                if !m.human { m.cover = m.stamina > 0.1 && self.luck.unit() < mix(0.10, knob(6, 0.8), m.skill) }
            }
            // Pegar cansa; con la guardia arriba se recupera despacio.
            let rate = match m.doing {
                Move::Free if m.lean != 0.0 => 0.02,
                Move::Free if m.cover => 0.10,
                Move::Free => 0.20,
                _ => 0.05,
            };
            m.stamina = (m.stamina + rate * STEP).min(1.0);
        }
        for i in 0..2 {
            if !self.men[i].human { self.mind(i) }
        }
        for i in 0..2 {
            if let Move::Punch { blow, at } = self.men[i].doing && now >= at {
                self.men[i].doing = Move::Back(now + 0.17);
                self.land(i, blow);
                if self.stage != Stage::Fight { return }
            }
        }
        if self.time <= 0.0 {
            self.bell();
        }
    }

    /// ¿Le vale la cintura? Un gancho alcanza a quien se inclina hacia él.
    fn slips(lean: f32, blow: Blow) -> bool {
        // El puño derecho le llega al otro por su izquierda.
        let from = if blow.hand == Side::Right { -1.0 } else { 1.0 };
        lean != 0.0 && match blow.kind {
            Kind::Jab | Kind::Upper => true,
            Kind::Hook => lean != from,
            Kind::Body => false,
        }
    }

    fn land(&mut self, i: usize, blow: Blow) {
        let (now, foe) = (self.clock, 1 - i);
        let d = &self.men[foe];
        if Self::slips(d.lean, blow) {
            self.men[i].doing = Move::Open(now + mix(0.75, 0.42, self.level * f32::from(!self.men[i].human)));
            self.men[foe].think = now + mix(0.35, 0.10, self.men[foe].skill);
            self.events.push(News::Dodged { who: i, blow });
            return;
        }
        if d.cover && blow.kind != Kind::Body {
            let d = &mut self.men[foe];
            d.stamina = (d.stamina - 0.035 * blow.force).max(0.0);
            d.health = (d.health - blow.kind.harm() * blow.force * 0.0012).max(0.02);
            self.men[i].doing = Move::Back(now + 0.26);
            self.events.push(News::Covered { who: i, blow });
            // Y quien para, contesta.
            if !self.men[foe].human { self.men[foe].think = self.men[foe].think.min(now + mix(0.45, 0.08, self.men[foe].skill)) }
            // Sin aire, los guantes bajan.
            if self.men[foe].stamina <= 0.0 {
                self.men[foe].doing = Move::Open(now + 0.7);
                self.men[foe].cover = false;
                self.events.push(News::Tired(foe));
            }
            return;
        }
        // Pillarle justo cuando va a soltar el puño, o al descubierto.
        let counter = match d.doing { Move::Open(_) => true, Move::Wind { at, .. } => at - now < knob(0, 0.30), _ => false };
        let was_open = d.open();
        // Antes de tiempo no corta lo que está armando: hay intercambio.
        let tough = !counter && matches!(d.doing, Move::Wind { .. });
        // En fácil, la CPU pega con cariño.
        let might = if self.men[i].human { knob(1, 0.5) * mix(1.35, 1.0, self.level) } else { mix(0.55, knob(4, 0.95), self.level) * mix(0.9, 1.08, self.men[i].skill) };
        let harm = blow.kind.harm() * blow.force * might * if counter { 1.6 } else { 1.0 } / 100.0;
        let d = &mut self.men[foe];
        d.health -= harm;
        d.stamina = (d.stamina - if blow.kind == Kind::Body { 0.13 } else { 0.02 }).max(0.0);
        d.cover = false;
        d.combo = 0;
        // Un contragolpe corta lo que estuviera armando; uno normal, no le deja pegado a la lona.
        d.doing = if tough { d.doing } else if counter && !was_open { Move::Open(now + 0.45) } else if matches!(d.doing, Move::Punch { .. }) { d.doing } else { Move::Back(now + 0.16) };
        d.think = d.think.max(now + mix(0.55, knob(7, 0.20), d.skill));
        // Tras encajar uno, la CPU sube los guantes: no se la aporrea sin fin.
        if !d.human && !tough { d.shy = now + if self.luck.unit() < mix(0.40, 0.90, d.skill) { mix(0.75, 1.0, d.skill) } else { 0.0 } }
        let m = &mut self.men[i];
        m.clean += 1;
        m.harm += harm;
        m.total += harm;
        m.counters += u32::from(counter);
        self.events.push(News::Hit { who: i, blow, harm, counter });
        if self.men[foe].health <= 0.0 {
            self.drop(foe);
        }
    }

    fn drop(&mut self, i: usize) {
        self.men.iter_mut().for_each(|m| (m.doing, m.cover, m.lean) = (Move::Free, false, 0.0));
        let m = &mut self.men[i];
        (m.health, m.effort, m.downs, m.round_downs) = (0.0, 0.0, m.downs + 1, m.round_downs + 1);
        self.counted = 0;
        self.events.push(News::Down(i));
        if self.men[i].round_downs >= 3 {
            self.end(1 - i, How::Three);
            return;
        }
        self.stage = Stage::Floor { who: i, since: self.clock };
    }

    fn floor(&mut self, i: usize, since: f32) {
        let s = self.clock - since - 0.9;
        let n = (s / COUNT).floor().clamp(0.0, 10.0) as u8;
        if n > self.counted {
            self.counted = n;
            if n < 10 { self.events.push(News::Count(n)) }
        }
        let m = &mut self.men[i];
        // Del primer derribo se levanta cualquiera, aunque no toque nada; del resto, con ganas.
        let own = if m.human { [0.125, 0.05, 0.02][(m.downs as usize - 1).min(2)] } else { mix(0.10, 0.19, m.skill) - 0.035 * (m.downs as f32 - 1.0) };
        if s > 0.0 { m.effort = (m.effort + own * STEP).min(1.0) }
        if m.effort >= 1.0 && s > 2.2 * COUNT {
            m.health = [0.55, 0.42, 0.32][(m.downs as usize - 1).min(2)];
            m.stamina = 0.8;
            self.stage = Stage::Rise(self.clock + 2.0);
            self.events.push(News::Up(i));
        } else if n >= 10 {
            self.end(1 - i, How::Count);
        }
    }

    /// Fin del asalto: diez puntos a quien más limpio ha pegado, y uno menos por derribo.
    fn bell(&mut self) {
        let k = [0, 1].map(|i| self.men[i].harm + 0.25 * f32::from(self.men[1 - i].round_downs));
        let to = if (k[0] - k[1]).abs() < 0.01 { None } else { Some(usize::from(k[1] > k[0])) };
        for i in 0..2 {
            let loses = to == Some(1 - i);
            self.men[i].points += 10 - u32::from(loses) - u32::from(self.men[i].round_downs);
            self.men[i].rounds += u8::from(to == Some(i));
            (self.men[i].doing, self.men[i].cover, self.men[i].lean) = (Move::Free, false, 0.0);
        }
        self.events.push(News::Bell { round: self.round, to });
        if self.round < ROUNDS {
            self.stage = Stage::Rest(self.clock + REST);
            return;
        }
        let key = |m: &Boxer| (m.points as f32) * 100.0 + m.total;
        let w = usize::from(key(&self.men[1]) > key(&self.men[0]));
        self.end(w, How::Points);
    }

    fn end(&mut self, w: usize, how: How) {
        // Ganar antes de tiempo vale por los asaltos que faltaban.
        if how != How::Points {
            self.men[w].rounds += ROUNDS + 1 - self.round;
        }
        self.stage = Stage::Over;
        self.result = Some((w, how));
        self.events.push(News::Over { winner: w, how });
    }

    // ------------------------------------------------------------ La CPU

    fn mind(&mut self, i: usize) {
        let now = self.clock;
        let foe = 1 - i;
        let k = self.men[i].skill;
        // Un golpe a punto de llegar: puede que lo vea.
        if let Move::Punch { blow, at } = self.men[foe].doing
            && at - now <= STEP * 1.5 && at - now > STEP * 0.5 && matches!(self.men[i].doing, Move::Free)
        {
            let seen = self.men[foe].habit.1.saturating_sub(1).min(4) as f32;
            if self.luck.unit() < mix(0.03, knob(2, 0.26), k) + seen * mix(0.03, 0.10, k) {
                if blow.kind != Kind::Body && self.luck.unit() < 0.5 {
                    self.men[i].cover = true;
                    self.men[i].think = now + 0.35;
                } else if blow.kind != Kind::Body {
                    let away = if blow.hand == Side::Right { 1.0 } else { -1.0 };
                    self.men[i].cover = false;
                    self.men[i].duck = Some((now + 0.40, away));
                }
            }
        }
        if now < self.men[i].shy && now < self.men[i].think && matches!(self.men[i].doing, Move::Free) { self.men[i].cover = true }
        // Mantiene la esquiva lo justo.
        let lean = self.men[i].duck.filter(|d| now < d.0).map_or(0.0, |d| d.1);
        if lean == 0.0 { self.men[i].duck = None }
        let cover = self.men[i].cover;
        self.pose(i, cover, lean);
        match self.men[i].doing {
            Move::Wind { blow, at } => {
                if self.men[i].feint && at - now < 0.28 {
                    self.men[i].feint = false;
                    let kind = [Kind::Jab, Kind::Hook, Kind::Body, Kind::Upper][(self.luck.unit() * 4.0) as usize % 4];
                    let blow = Blow { kind, hand: other(blow.hand), ..blow };
                    let secs = self.warn(i, kind) * 0.75;
                    self.men[i].doing = Move::Wind { blow, at: now + secs };
                    self.events.push(News::Feint { who: i, blow, secs: secs + kind.lead() });
                } else if now >= at {
                    self.throw(i, blow, blow.kind.lead());
                }
            }
            Move::Free if now >= self.men[i].think => self.decide(i),
            _ => {}
        }
    }

    fn decide(&mut self, i: usize) {
        let (now, foe, k) = (self.clock, 1 - i, self.men[i].skill);
        let u = self.luck.unit();
        let tired = self.men[i].stamina < 0.28;
        self.men[i].cover = false;
        if self.men[foe].open() || self.men[i].combo > 0 || !tired && u < mix(0.58, 0.80, k) {
            let prey = self.men[foe].cover;
            // Contra quien se cubre, los buenos van al cuerpo.
            let kind = if prey && self.luck.unit() < mix(0.15, 0.75, k) { Kind::Body } else { [Kind::Jab, Kind::Jab, Kind::Hook, Kind::Upper, Kind::Body][(self.luck.unit() * 5.0) as usize % 5] };
            let hand = self.men[i].last.map_or(Side::Left, |l| other(l.0));
            let blow = Blow { kind, hand, force: 1.0 };
            let chain = self.men[i].combo > 0 || self.men[foe].open();
            let secs = self.warn(i, kind) * if chain { 0.62 } else { 1.0 };
            self.men[i].combo = if self.men[i].combo > 0 { self.men[i].combo - 1 } else if self.luck.unit() < mix(0.10, 0.50, k) { 1 + u8::from(self.luck.unit() < k * 0.5) } else { 0 };
            self.men[i].feint = !chain && self.luck.unit() < mix(-0.2, 0.25, k);
            self.men[i].doing = Move::Wind { blow, at: now + secs };
            self.men[i].think = now + secs + blow.kind.lead() + if self.men[i].combo > 0 { 0.2 } else { mix(0.95, knob(3, 0.35), k) * (0.7 + 0.6 * self.luck.unit()) };
            self.events.push(News::Wind { who: i, blow, secs: secs + blow.kind.lead() });
        } else if u < 0.92 {
            self.men[i].cover = true;
            self.men[i].think = now + mix(1.3, 0.8, k) * (0.8 + 0.5 * self.luck.unit());
        } else {
            self.men[i].cover = self.luck.unit() < k;
            self.men[i].think = now + mix(0.8, 0.3, k);
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Una persona de mentira.
    #[derive(Clone, Copy)]
    pub struct Hand {
        pub react: f32,
        /// Parte de los golpes que ve venir y evita, y de las veces que busca el hueco.
        pub dodge: f32,
        pub read: f32,
        pub pause: f32,
    }

    pub const CHILD: Hand = Hand { react: 0.60, dodge: 0.25, read: 0.25, pause: 0.62 };
    pub const GOOD: Hand = Hand { react: 0.34, dodge: 0.65, read: 0.70, pause: 0.46 };

    pub fn play(human: [bool; 2], skill: [f32; 2], level: f32, hand: Hand, seed: u64) -> (Bout, Vec<News>) {
        let mut b = Bout::new(human, skill, level, seed);
        let mut luck = Luck::new(seed + 77);
        let mut all = vec![];
        let mut next = [0.0f32; 2];
        let mut slip: [Option<(f32, f32, f32)>; 2] = [None; 2];
        while b.stage != Stage::Over {
            b.advance(1.0 / 60.0);
            assert!(b.clock < 600.0);
            for i in (0..2).filter(|i| human[*i]) {
                for e in &b.events {
                    if let News::Wind { who, blow, secs } = *e && who != i && luck.unit() < hand.dodge {
                        let away = if blow.hand == Side::Right { 1.0 } else { -1.0 };
                        slip[i] = Some(((b.clock + hand.react).max(b.clock + secs - 0.35), b.clock + secs + 0.08, away));
                    }
                }
                let now = slip[i].filter(|s| b.clock > s.0 && b.clock < s.1);
                b.stance(i, false, now.map_or(0.0, |s| s.2));
                if slip[i].is_some_and(|s| b.clock < s.1 && b.clock > s.0 - 0.2) { continue }
                let floor = matches!(b.stage, Stage::Floor { who, .. } if who == i);
                if b.clock > next[i] && (floor || b.men[i].stamina > 0.25) {
                    let foe = &b.men[1 - i];
                    let low = foe.cover && luck.unit() < hand.read || luck.unit() < 0.2;
                    let s = if low { Swing::new(0.8).lift(-0.8) } else if luck.unit() < 0.3 { Swing::new(0.9).side(0.8) } else { Swing::new(0.8) };
                    let eager = foe.open() || floor;
                    b.swing(i, &s, Source::Sensors);
                    next[i] = b.clock + if eager { 0.30 } else { hand.pause * (0.7 + 0.6 * luck.unit()) };
                }
            }
            all.append(&mut b.events);
        }
        (b, all)
    }

    fn ready(human: [bool; 2]) -> Bout {
        let mut b = Bout::new(human, [0.5; 2], 0.4, 3);
        while b.stage != Stage::Fight {
            b.advance(STEP);
        }
        b.events.clear();
        b
    }

    #[test]
    fn gestures_become_punches() {
        let s = |side: f32, lift: f32| Swing::new(0.8).side(side).lift(lift);
        let left = Some((Side::Left, 0.4));
        let k = |a: Blow| (a.kind, a.hand);
        assert_eq!(k(blow_of(&s(0.1, 0.0), Source::Sensors, None, 0.0)), (Kind::Jab, Side::Left));
        assert_eq!(k(blow_of(&s(0.8, 0.1), Source::Sensors, left, 0.0)), (Kind::Hook, Side::Right));
        assert_eq!(k(blow_of(&s(0.0, -0.7), Source::Sensors, left, 0.0)).0, Kind::Body);
        assert_eq!(k(blow_of(&s(0.0, 0.8), Source::Sensors, left, 0.0)).0, Kind::Upper);
        // Con el dedo: cada lado, su puño; repetir, gancho; inclinado, al cuerpo.
        assert_eq!(k(blow_of(&s(1.0, 0.0), Source::Touch, left, 0.0)), (Kind::Jab, Side::Right));
        assert_eq!(k(blow_of(&s(-1.0, 0.0), Source::Touch, left, 0.0)), (Kind::Hook, Side::Left));
        assert_eq!(k(blow_of(&s(-1.0, 0.0), Source::Touch, None, 0.8)).0, Kind::Body);
    }

    #[test]
    fn covering_dodging_and_the_body() {
        let hit = |swing: Swing, cover: bool, lean: f32| {
            let mut b = ready([true; 2]);
            b.stance(1, cover, lean);
            b.swing(0, &swing, Source::Sensors);
            for _ in 0..40 {
                b.stance(1, cover, lean);
                b.advance(STEP);
            }
            (b.men[0].clean == 1, b.men[0].open())
        };
        assert_eq!(hit(Swing::new(0.8), false, 0.0), (true, false));
        assert_eq!(hit(Swing::new(0.8), true, 0.0), (false, false));
        assert_eq!(hit(Swing::new(0.8), false, 1.0), (false, true), "una esquiva deja al otro vendido");
        assert_eq!(hit(Swing::new(0.8).lift(-0.8), true, 0.0), (true, false), "al cuerpo no hay guardia");
        // El primer puño es el izquierdo: llega por la derecha del otro.
        assert!(hit(Swing::new(0.8).side(0.9), false, 1.0).0 && !hit(Swing::new(0.8).side(0.9), false, -1.0).0);
    }

    #[test]
    fn a_counter_hurts_more() {
        let harm = |late: bool| {
            let mut b = ready([true; 2]);
            if late { b.men[1].doing = Move::Open(b.clock + 1.0) }
            b.swing(0, &Swing::new(0.8), Source::Sensors);
            (0..30).for_each(|_| b.advance(STEP));
            1.0 - b.men[1].health
        };
        assert!(harm(true) > harm(false) * 1.5);
    }

    #[test]
    fn mashing_runs_out_of_breath() {
        let mut b = ready([true; 2]);
        for _ in 0..60 * 9 {
            b.swing(0, &Swing::new(0.9), Source::Sensors);
            b.men[1].health = 1.0;
            b.advance(1.0 / 60.0);
        }
        assert!(b.events.contains(&News::Tired(0)));
    }

    /// Sin tocar el móvil se pierde, pero nada se queda parado, y del primer derribo se levanta.
    #[test]
    fn nobody_can_stop_a_bout() {
        for seed in 0..6 {
            let mut b = Bout::new([true, false], [0.5, 0.8], 0.4, seed);
            while b.stage != Stage::Over {
                b.advance(0.1);
                assert!(b.clock < 300.0);
            }
            assert!(b.events.contains(&News::Up(0)) || b.men[0].downs == 0);
            assert_eq!(b.result.map(|r| r.0), Some(1));
        }
        let mut b = Bout::new([true; 2], [0.5; 2], 0.0, 1);
        while b.stage != Stage::Over {
            b.advance(0.1);
        }
        assert!(b.clock > ROUND * 3.0 && b.clock < 200.0);
    }

    fn games(skill: f32, level: f32, hand: Hand) -> Vec<Bout> {
        (0..40).map(|s| play([true, false], [0.5, skill], level, hand, s * 13 + 3).0).collect()
    }

    fn table(skill: f32, level: f32, hand: Hand) -> (f32, f32) {
        let g = games(skill, level, hand);
        let part = |f: &dyn Fn(&Bout) -> f32| g.iter().map(f).sum::<f32>() / g.len() as f32;
        (part(&|b| f32::from(b.result.is_some_and(|r| r.0 == 0))), part(&|b| b.clock))
    }

    fn report(skill: f32, level: f32, hand: Hand) -> String {
        let g = games(skill, level, hand);
        let part = |f: &dyn Fn(&Bout) -> f32| g.iter().map(f).sum::<f32>() / g.len() as f32;
        let (won, time) = table(skill, level, hand);
        format!("cpu {skill:.2}, nivel {level:.2}: gana {won:.2}, {time:.0} s, derribos {:.1} y {:.1}, limpios {:.0} y {:.0}, contras {:.1}, a los puntos {:.2}, en el primero {:.2}, sin caer {:.2}", part(&|b| b.men[1].downs as f32), part(&|b| b.men[0].downs as f32), part(&|b| b.men[0].clean as f32), part(&|b| b.men[1].clean as f32), part(&|b| b.men[0].counters as f32), part(&|b| f32::from(b.result.is_some_and(|r| r.1 == How::Points))), part(&|b| f32::from(b.round == 1)), part(&|b| f32::from(b.men[0].downs == 0)))
    }

    /// Para elegir `SKILLS` y `LEVELS`.
    #[test]
    #[ignore]
    fn sweep() {
        let mut luck = Luck::new(std::process::id() as u64);
        let mut best: Vec<(f32, [f32; 12])> = vec![];
        let from = std::time::Instant::now();
        while from.elapsed().as_secs() < 100 {
            let mut r = |a: f32, b: f32| a + (b - a) * luck.unit();
            let mut k = [r(0.10, 0.26), r(0.25, 0.6), r(0.3, 0.8), r(0.0, 0.3), r(1.2, 4.0), r(1.0, 1.7), r(0.4, 1.0), r(0.0, 0.25), r(0.75, 1.0), r(0.45, 1.0), r(0.3, 0.8), r(0.26, 0.46)];
            // La mitad de las veces, cerca de lo mejor.
            if best.len() > 8 && r(0.0, 1.0) < 0.5 { let b = best[(r(0.0, 7.9)) as usize].1; for n in 0..12 { k[n] = b[n] + (k[n] - b[n]) * 0.2 } }
            KNOBS.set(k);
            let t = [table(SKILLS[0], LEVELS[0], CHILD), table(SKILLS[1], k[9] * k[10], GOOD), table(SKILLS[2], k[9], GOOD), table(k[8], k[9], GOOD)];
            let cost = t.iter().zip([0.85, 0.70, 0.42, 0.18]).map(|(t, w)| (t.0 - w).powi(2) * 10.0 + ((t.1 - 165.0).max(0.0) / 60.0).powi(2) + ((85.0 - t.1).max(0.0) / 60.0).powi(2) * 1.5).sum::<f32>();
            best.push((cost, k));
            best.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        for (c, k) in &best[..4] {
            println!("== {c:.3} {k:.3?} de {}", best.len());
            KNOBS.set(*k);
            for (s, l, h) in [(SKILLS[0], LEVELS[0], CHILD), (SKILLS[1], k[9] * k[10], GOOD), (SKILLS[2], k[9], GOOD), (k[8], k[9], GOOD)] { println!("{}", report(s, l, h)) }
        }
    }

    #[test]
    fn a_child_wins_on_easy_and_the_champion_is_hard() {
        let (easy, medium, hard, champion) = (table(SKILLS[0], LEVELS[0], CHILD), table(SKILLS[1], LEVELS[1], GOOD), table(SKILLS[2], LEVELS[2], GOOD), table(CHAMPION, LEVELS[2], GOOD));
        for (s, l, h) in [(SKILLS[0], LEVELS[0], CHILD), (SKILLS[1], LEVELS[1], GOOD), (SKILLS[2], LEVELS[2], GOOD), (CHAMPION, LEVELS[2], GOOD)] { println!("{}", report(s, l, h)) }
        assert!(easy.0 > 0.65 && (0.45..0.97).contains(&medium.0));
        assert!(hard.0 <= medium.0 + 0.05 && champion.0 <= hard.0 + 0.08 && (0.05..0.60).contains(&champion.0));
        assert!([easy, medium, hard, champion].iter().all(|t| (45.0..215.0).contains(&t.1)));
    }
}
