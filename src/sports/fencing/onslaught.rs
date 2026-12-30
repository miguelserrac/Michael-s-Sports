//! El asalto, sin pantalla: un recorrido de diez tramos con rivales de estilos distintos, corazones,
//! puntos de control y jefe. Quien juega avanza solo; de los rivales se encarga con la espada.

use bevy::prelude::*;

use super::rules::*;
use crate::motion::Swing;
use crate::sports::tennis::ai::{Luck, mix};

pub const LEVELS: u32 = 10;
pub const HEARTS: u8 = 3;
/// Metros entre tramo y tramo.
pub const SPAN: f32 = 9.0;
/// Distancia a la que se pelea.
pub const CLOSE: f32 = 1.55;
/// Hasta dónde llega la hoja.
const REACH: f32 = 2.15;
/// Del gesto al impacto.
pub const LEAD: f32 = 0.15;
/// Desde dónde tiran los cocoteros.
pub const RANGE: f32 = 6.0;
/// Lo que tarda un coco en llegar.
pub const FLIGHT: f32 = 0.75;
const PACE: f32 = 3.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Sin guardia y sin prisa.
    Rookie,
    /// Enseña la guardia: se corta por donde va su hoja.
    Guard,
    /// Grandullón: tres golpes, y avisa mucho.
    Brute,
    /// Avisa poco.
    Swift,
    /// Tira cocos de lejos: se cortan en el aire y se los come.
    Thrower,
    Boss,
}

impl Kind {
    pub fn hp(self) -> u8 {
        match self {
            Kind::Brute => 3,
            Kind::Boss => 9,
            _ => 1,
        }
    }

    /// Lo que se ve venir su golpe, frente a lo normal.
    fn warn(self) -> f32 {
        match self {
            Kind::Swift => 0.72,
            Kind::Brute => 1.35,
            Kind::Boss => 0.95,
            Kind::Thrower => 1.3,
            _ => 1.12,
        }
    }

    fn walk(self) -> f32 {
        match self {
            Kind::Swift => 4.2,
            Kind::Brute => 2.2,
            _ => 3.0,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Kind::Rookie => "Novato",
            Kind::Guard => "Guardia",
            Kind::Brute => "Grandullón",
            Kind::Swift => "Rayo",
            Kind::Thrower => "Cocotero",
            Kind::Boss => "Capitana Marejada",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Doing {
    /// Acercándose a su sitio.
    Come,
    Wait,
    Wind { dir: u8, at: f32 },
    /// Golpe en camino (o coco en el aire).
    Cut { dir: u8, at: f32 },
    Daze(f32),
    /// Fuera de combate desde este momento.
    Out(f32),
}

#[derive(Clone, Debug)]
pub struct Foe {
    pub id: u32,
    pub kind: Kind,
    pub hp: u8,
    /// Sitio alrededor de quien juega: −1 izquierda, 0 centro, 1 derecha.
    pub slot: i8,
    /// Metros por delante de quien juega.
    pub far: f32,
    pub doing: Doing,
    pub guard: Option<Vec2>,
    think: f32,
    /// Veces que se ha estrellado contra una guardia: a la segunda se sienta.
    pub dizzy: u8,
    /// Cocos que le quedan.
    ammo: u8,
    born: f32,
}

impl Foe {
    pub fn out(&self) -> bool {
        matches!(self.doing, Doing::Out(_))
    }

    fn near(&self) -> bool {
        !self.out() && self.far < REACH
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Level(u32),
    Checkpoint(u32),
    Boss,
    Born(u32),
    Wind { foe: u32, dir: u8, secs: f32 },
    Strike { foe: u32, dir: u8, wait: f32 },
    /// Coco lanzado, que llega en `wait`.
    Throw { foe: u32, wait: f32 },
    Swing { dir: u8, wait: f32 },
    /// Golpe a un rival. `down`: era el último que aguantaba.
    Hit { foe: u32, dir: u8, down: bool },
    /// Su guardia estaba bien puesta.
    Parried { foe: u32, dir: u8 },
    /// Guardia buena de quien juega.
    Blocked { foe: u32 },
    /// Se sienta, mareado de tanto chocar.
    Dizzy(u32),
    /// Coco cortado, de vuelta a quien lo tiró.
    Return(u32),
    Hurt { foe: u32, left: u8 },
    /// Sin corazones: se vuelve al punto de control.
    Retry { level: u32, lives: u8 },
    Heart,
    Over(bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Caminando hacia el siguiente tramo.
    Walk,
    Fight,
    /// Caído, hasta este momento.
    Down(f32),
    Over,
}

pub struct Run {
    pub clock: f32,
    left: f32,
    pub stage: Stage,
    /// Tramo, de 1 a 10.
    pub level: u32,
    /// Metros recorridos.
    pub at: f32,
    pub hearts: u8,
    /// En fácil vienen menos (esta parte de cada oleada) y no más de tantos a la vez.
    trim: f32,
    crowd: usize,
    pub lives: u8,
    pub foes: Vec<Foe>,
    /// Los que faltan por salir en este tramo.
    pub queue: Vec<Kind>,
    pub score: u32,
    pub streak: u32,
    pub best: u32,
    pub hurt: u32,
    pub blocks: u32,
    pub swings: u32,
    pub guard: Option<Vec2>,
    pub stamina: f32,
    pub human: bool,
    pub skill: f32,
    course: usize,
    tuning: Tuning,
    k: f32,
    checkpoint: u32,
    flying: Option<(u8, Vec2, f32)>,
    ready: f32,
    pub daze: f32,
    /// Intocable tras un golpe, hasta entonces.
    pub safe: f32,
    last_out: f32,
    next_id: u32,
    plan: Option<(f32, u8)>,
    raise: Option<(f32, f32, Vec2)>,
    luck: Luck,
    pub events: Vec<News>,
}

const STEP: f32 = 1.0 / 120.0;

/// Quiénes salen en cada tramo de cada recorrido.
pub fn wave(course: usize, level: u32) -> Vec<Kind> {
    use Kind::*;
    const COUNT: [u32; 10] = [4, 5, 6, 6, 7, 7, 8, 8, 9, 5];
    // Los que se van sumando, por orden de aparición en cada recorrido.
    let cast: [Kind; 5] = match course {
        0 => [Rookie, Guard, Thrower, Swift, Brute],
        1 => [Rookie, Guard, Brute, Thrower, Swift],
        _ => [Guard, Swift, Rookie, Brute, Thrower],
    };
    let known = [1, 2, 3, 3, 4, 4, 5, 5, 5, 3][level.clamp(1, LEVELS) as usize - 1];
    let mut v: Vec<Kind> = (0..COUNT[level.clamp(1, LEVELS) as usize - 1]).map(|k| cast[((k * 7 + level * 3 + k * k) % known) as usize]).collect();
    if level == LEVELS {
        v[2] = Boss;
        v.truncate(5);
    }
    v
}

pub fn checkpoint(level: u32) -> bool {
    level == 4 || level == 7 || level == LEVELS
}

impl Run {
    pub fn new(course: usize, human: bool, skill: f32, level: f32, seed: u64) -> Self {
        let mut r = Self {
            clock: 0.0, left: 0.0, stage: Stage::Walk, level: 1, at: 0.0, hearts: HEARTS, lives: if level < 0.25 { 5 } else { 3 }, trim: if level < 0.25 { 0.6 } else { 1.0 }, crowd: if level < 0.25 { 1 } else { 9 }, foes: vec![], queue: vec![], score: 0, streak: 0, best: 0, hurt: 0, blocks: 0, swings: 0, guard: None,
            stamina: 1.0, human, skill, course, tuning: Tuning::level(level), k: level, checkpoint: 1, flying: None, ready: 0.0, daze: 0.0, safe: 0.0, last_out: 0.0, next_id: 0, plan: None, raise: None, luck: Luck::new(seed), events: vec![],
        };
        r.queue = wave(course, 1);
        r.events.push(News::Level(1));
        r
    }

    /// Los de este tramo. El último, que es quien manda, no falta nunca.
    fn fill(&self) -> Vec<Kind> {
        let v = wave(self.course, self.level);
        let keep = ((v.len() as f32 * self.trim).ceil() as usize).clamp(1, v.len());
        v[v.len() - keep..].to_vec()
    }

    /// Dónde se planta para pelear en este tramo.
    fn post(&self) -> f32 {
        (self.level - 1) as f32 * SPAN + 4.0
    }

    pub fn boss(&self) -> Option<&Foe> {
        self.foes.iter().find(|f| f.kind == Kind::Boss && !f.out())
    }

    pub fn block(&mut self, line: Option<Vec2>) {
        if self.human {
            self.guard = line.filter(|_| self.flying.is_none() && self.clock > self.daze && self.stamina > 0.0);
        }
    }

    pub fn swing(&mut self, s: &Swing) {
        if self.human {
            let (dir, line) = cut_of(s);
            self.go(dir, line, (LEAD - s.ago.clamp(0.0, 0.08)).max(0.07));
        }
    }

    fn go(&mut self, dir: u8, line: Vec2, wait: f32) {
        if matches!(self.stage, Stage::Down(_) | Stage::Over) || self.flying.is_some() || self.clock < self.ready || self.clock < self.daze {
            return;
        }
        (self.flying, self.guard) = (Some((dir, line, self.clock + wait)), None);
        self.ready = self.clock + 0.32;
        self.swings += 1;
        self.events.push(News::Swing { dir, wait });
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
        self.stamina = (self.stamina + if self.guard.is_some() { -0.12 } else { 0.30 } * STEP).clamp(0.0, 1.0);
        if self.stamina <= 0.0 {
            self.guard = None;
            self.daze = now + 0.5;
        }
        match self.stage {
            Stage::Walk => {
                let goal = self.post();
                self.at = (self.at + PACE * STEP).min(goal);
                if self.at >= goal {
                    self.stage = Stage::Fight;
                    self.last_out = now;
                }
            }
            Stage::Fight => self.fight(),
            Stage::Down(until) => {
                if now > until {
                    self.retry();
                }
                return;
            }
            Stage::Over => return,
        }
        if !self.human {
            self.mind();
        }
        if let Some((dir, line, at)) = self.flying && now >= at {
            self.flying = None;
            self.land(dir, line);
        }
        self.foes.retain(|f| !matches!(f.doing, Doing::Out(t) if now - t > 2.2));
    }

    fn retry(&mut self) {
        self.lives -= 1;
        if self.lives == 0 {
            self.stage = Stage::Over;
            self.events.push(News::Over(false));
            return;
        }
        (self.level, self.hearts, self.stamina) = (self.checkpoint, HEARTS, 1.0);
        self.at = ((self.level - 1) as f32 * SPAN).max(0.0);
        self.foes.clear();
        self.queue = self.fill();
        (self.stage, self.safe, self.guard, self.flying, self.plan, self.raise) = (Stage::Walk, self.clock + 1.5, None, None, None, None);
        self.events.push(News::Retry { level: self.level, lives: self.lives });
        self.events.push(News::Level(self.level));
    }

    fn fight(&mut self) {
        let now = self.clock;
        // Salen de a pocos: tantos a la vez como apriete el tramo.
        let crowd = (1 + (self.level as usize + 1) / 7 + usize::from(self.k > 0.7)).min(self.crowd);
        let alive = self.foes.iter().filter(|f| !f.out()).count();
        if !self.queue.is_empty() && alive < crowd.min(4) && (alive == 0 && now - self.last_out > 0.25 || self.foes.last().is_none_or(|f| now - f.born > mix(1.7, 0.9, self.level as f32 / 10.0) * 1.27)) {
            let kind = self.queue.remove(0);
            self.spawn(kind);
        }
        if self.queue.is_empty() && alive == 0 {
            if now - self.last_out > 0.9 {
                self.next();
            }
            return;
        }
        for k in 0..self.foes.len() {
            self.foe(k);
            if self.stage != Stage::Fight {
                return;
            }
        }
    }

    fn next(&mut self) {
        if self.level == LEVELS {
            self.stage = Stage::Over;
            self.events.push(News::Over(true));
            return;
        }
        self.level += 1;
        self.queue = self.fill();
        self.stage = Stage::Walk;
        self.events.push(News::Level(self.level));
        if checkpoint(self.level) {
            self.checkpoint = self.level;
            self.events.push(News::Checkpoint(self.level));
            if self.hearts < HEARTS {
                self.hearts = HEARTS;
                self.events.push(News::Heart);
            }
        }
        if self.level == LEVELS {
            self.events.push(News::Boss);
        }
    }

    fn spawn(&mut self, kind: Kind) {
        let taken = |s: i8| self.foes.iter().any(|f| !f.out() && f.slot == s);
        let slot = if kind == Kind::Boss { 0 } else { [0, 1, -1].into_iter().find(|s| !taken(*s)).unwrap_or(if self.luck.unit() < 0.5 { 1 } else { -1 }) };
        self.next_id += 1;
        let (id, now) = (self.next_id, self.clock);
        let far = if kind == Kind::Thrower { RANGE + 2.5 } else { 7.5 };
        self.foes.push(Foe { id, kind, hp: kind.hp(), slot, far, doing: Doing::Come, guard: None, think: now, dizzy: 0, ammo: 3, born: now });
        self.events.push(News::Born(id));
    }

    fn foe(&mut self, k: usize) {
        let now = self.clock;
        let f = &self.foes[k];
        let (id, kind) = (f.id, f.kind);
        let post = if kind == Kind::Thrower && f.ammo > 0 { RANGE } else { CLOSE };
        // Con sitio libre delante, se acerca; empujado, vuelve.
        if matches!(f.doing, Doing::Come | Doing::Wait) && (f.far - post).abs() > 0.02 {
            let step = (post - f.far).clamp(-kind.walk() * STEP, 1.5 * STEP);
            self.foes[k].far += step;
        }
        let f = &self.foes[k];
        match f.doing {
            Doing::Come if (f.far - post).abs() < 0.1 => {
                let pause = if kind == Kind::Thrower && f.ammo == 0 { 2.2 } else { mix(0.7, 0.25, self.k) * (0.6 + 0.8 * self.luck.unit()) };
                let line = matches!(kind, Kind::Guard | Kind::Boss).then(|| way((self.luck.unit() * 4.0) as u8));
                let f = &mut self.foes[k];
                (f.doing, f.think, f.guard) = (Doing::Wait, now + pause, line);
            }
            // Sin cocos, se acerca a ver qué pasa y luego vuelve a por más.
            Doing::Wait if now >= f.think && kind == Kind::Thrower && f.ammo == 0 => (self.foes[k].ammo, self.foes[k].doing) = (3, Doing::Come),
            Doing::Wait if now >= f.think => {
                // Atacan de uno en uno: nadie recibe dos golpes a la vez.
                let busy = self.foes.iter().any(|o| o.id != id && matches!(o.doing, Doing::Wind { .. } | Doing::Cut { .. }));
                if busy || now < self.safe - 0.6 {
                    self.foes[k].think = now + 0.15;
                    return;
                }
                let dir = (self.luck.unit() * 8.0) as u8 % 8;
                let secs = 1.19 * self.tuning.warn * kind.warn() * mix(1.1, 0.9, self.level as f32 / 10.0);
                let f = &mut self.foes[k];
                (f.doing, f.guard) = (Doing::Wind { dir, at: now + secs }, None);
                let lead = if kind == Kind::Thrower { FLIGHT } else { 0.17 };
                self.events.push(News::Wind { foe: id, dir, secs: secs + lead });
            }
            Doing::Wind { dir, at } if now >= at => {
                let wait = if kind == Kind::Thrower { FLIGHT } else { 0.17 };
                self.foes[k].doing = Doing::Cut { dir, at: now + wait };
                if kind == Kind::Thrower {
                    self.foes[k].ammo -= 1;
                    self.events.push(News::Throw { foe: id, wait });
                } else {
                    self.events.push(News::Strike { foe: id, dir, wait });
                }
            }
            Doing::Cut { dir, at } if now >= at => self.arrive(k, dir),
            Doing::Daze(until) if now >= until => (self.foes[k].doing, self.foes[k].think) = (Doing::Come, now),
            // La guardia cambia de vez en cuando.
            _ => {}
        }
    }

    fn rest(&mut self, k: usize) {
        let pause = mix(3.0, 1.55, self.k) * (0.7 + 0.6 * self.luck.unit()) * if self.foes[k].kind == Kind::Boss { 0.7 } else { 1.0 };
        let line = matches!(self.foes[k].kind, Kind::Guard | Kind::Boss).then(|| way((self.luck.unit() * 4.0) as u8));
        let now = self.clock;
        let f = &mut self.foes[k];
        (f.doing, f.think, f.guard) = (Doing::Wait, now + pause, line);
    }

    /// El golpe (o el coco) de un rival llega.
    fn arrive(&mut self, k: usize, dir: u8) {
        let now = self.clock;
        let (id, kind) = (self.foes[k].id, self.foes[k].kind);
        // Un coco se para con la guardia, esté como esté.
        let stopped = self.guard.is_some_and(|g| kind == Kind::Thrower || crossing(g, mirror(way(dir))) > self.tuning.cross);
        if stopped {
            self.blocks += 1;
            self.stamina = (self.stamina + 0.12).min(1.0);
            self.events.push(News::Blocked { foe: id });
            if kind == Kind::Thrower {
                if self.foes[k].ammo == 0 { self.sit(k) } else { self.rest(k) }
                return;
            }
            let f = &mut self.foes[k];
            f.dizzy += 1;
            f.far += 0.35;
            f.doing = Doing::Daze(now + mix(1.5, 1.05, self.k));
            if f.dizzy >= if kind == Kind::Boss { 5 } else { 2 } {
                self.sit(k);
            }
            return;
        }
        self.rest(k);
        if now < self.safe {
            return;
        }
        self.hearts -= 1;
        self.hurt += 1;
        self.streak = 0;
        self.safe = now + 1.7;
        self.events.push(News::Hurt { foe: id, left: self.hearts });
        self.foes.iter_mut().filter(|f| f.near()).for_each(|f| f.far += 0.8);
        if self.hearts == 0 {
            self.stage = Stage::Down(now + 2.4);
            (self.guard, self.flying) = (None, None);
        }
    }

    fn sit(&mut self, k: usize) {
        self.events.push(News::Dizzy(self.foes[k].id));
        self.drop(k);
    }

    fn drop(&mut self, k: usize) {
        let now = self.clock;
        (self.foes[k].doing, self.foes[k].guard) = (Doing::Out(now), None);
        self.last_out = now;
        self.score += 1;
        self.streak += 1;
        self.best = self.best.max(self.streak);
        // Una buena racha devuelve un corazón.
        if self.streak.is_multiple_of(5) && self.hearts < HEARTS && self.hearts > 0 {
            self.hearts += 1;
            self.events.push(News::Heart);
        }
    }

    /// El corte de quien juega llega a lo que tenga delante.
    fn land(&mut self, dir: u8, line: Vec2) {
        let now = self.clock;
        // Un coco a punto de llegar es lo primero.
        if let Some(k) = self.foes.iter().position(|f| f.kind == Kind::Thrower && matches!(f.doing, Doing::Cut { at, .. } if at - now < 0.34)) {
            let id = self.foes[k].id;
            self.events.push(News::Return(id));
            self.drop(k);
            return;
        }
        // De frente, al más cercano; de lado, el barrido alcanza también a los de ese lado.
        let mut order: Vec<usize> = (0..self.foes.len()).filter(|k| self.foes[*k].near()).collect();
        let side = if line.x.abs() > 0.85 { line.x.signum() } else { 0.0 };
        order.sort_by(|a, b| {
            let far = |k: usize| self.foes[k].far + 0.25 * f32::from(self.foes[k].slot.abs()) - if side != 0.0 && f32::from(self.foes[k].slot) == side { 0.5 } else { 0.0 } - if matches!(self.foes[k].doing, Doing::Wind { .. }) { 0.3 } else { 0.0 };
            far(*a).total_cmp(&far(*b))
        });
        order.truncate(if side != 0.0 { 2 } else { 1 });
        for (n, k) in order.into_iter().enumerate() {
            let f = &self.foes[k];
            let id = f.id;
            if f.guard.is_some_and(|g| crossing(g, mirror(line)) > 0.60) {
                // Solo aturde la guardia del primero.
                if n == 0 {
                    self.daze = now + mix(0.35, 0.65, self.k);
                    self.events.push(News::Parried { foe: id, dir });
                    self.foes[k].think = self.foes[k].think.min(now + 0.35);
                }
                return;
            }
            let f = &mut self.foes[k];
            f.hp -= 1;
            let down = f.hp == 0;
            self.events.push(News::Hit { foe: id, dir, down });
            if down {
                self.drop(k);
            } else {
                // Un golpe le corta lo que estuviera armando.
                self.foes[k].far += 0.35;
                self.rest(k);
                let boss = self.foes[k].kind == Kind::Boss;
                self.foes[k].think = now + if boss { 0.55 } else { 0.9 };
            }
        }
    }

    /// Cabeza de quien juega sin mando: ve venir los golpes y busca el hueco.
    fn mind(&mut self) {
        let (now, k) = (self.clock, self.skill);
        for e in &self.events {
            if let News::Wind { foe, dir, secs } = *e && self.raise.is_none_or(|r| r.1 < now) && (dir as f32 * 0.13 + foe as f32 * 0.37).fract() < mix(0.45, 0.97, k) {
                self.raise = Some((now + (secs - mix(0.20, 0.45, k)).max(mix(0.5, 0.2, k)), now + secs + 0.10, mirror(way(dir)).perp()));
            }
        }
        let line = self.raise.filter(|r| now >= r.0 && now < r.1 && self.flying.is_none() && now > self.daze).map(|r| r.2);
        self.guard = line;
        // Con un golpe encima no se lanza a cortar: no le daría tiempo a cubrirse.
        if line.is_some() || self.raise.is_some_and(|r| now < r.1 && now > r.0 - 0.30) {
            return;
        }
        match self.plan {
            Some((at, dir)) if now >= at => {
                self.plan = None;
                self.go(dir, way(dir), LEAD);
            }
            None => {
                let Some(f) = self.foes.iter().filter(|f| f.near()).min_by(|a, b| a.far.total_cmp(&b.far)) else { return };
                let (guard, slot) = (f.guard, f.slot);
                let mut dir = match slot {
                    -1 => 6,
                    1 => 2,
                    _ => (self.luck.unit() * 8.0) as u8 % 8,
                };
                if let Some(g) = guard && self.luck.unit() < mix(0.35, 0.97, k) { dir = nearest(mirror(g)) }
                self.plan = Some((now + mix(0.75, 0.22, k) * (0.7 + 0.6 * self.luck.unit()), dir));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(course: usize, skill: f32, level: f32, seed: u64) -> Run {
        let mut r = Run::new(course, false, skill, level, seed);
        while r.stage != Stage::Over {
            r.advance(1.0 / 60.0);
            r.events.clear();
            assert!(r.clock < 900.0, "atascado en el tramo {} con {} rivales y {:?}", r.level, r.foes.len(), r.stage);
        }
        r
    }

    #[test]
    fn every_course_has_everybody_and_a_boss() {
        for c in 0..3 {
            let all: Vec<Kind> = (1..=LEVELS).flat_map(|l| wave(c, l)).collect();
            let seen: std::collections::HashSet<Kind> = all.iter().copied().collect();
            assert!(seen.len() == 6 && all.len() >= 63, "{c}: {seen:?}, {}", all.len());
            assert_eq!(all.iter().filter(|k| **k == Kind::Boss).count(), 1);
        }
    }

    #[test]
    fn an_absent_player_does_not_last() {
        let mut r = Run::new(0, true, 0.5, 0.0, 2);
        while r.stage != Stage::Over {
            r.advance(0.05);
            assert!(r.clock < 200.0);
        }
        assert!(r.score == 0 && r.lives == 0);
    }

    /// Solo con la guardia se llega al primer punto de control: el secreto.
    #[test]
    fn a_pacifist_reaches_the_checkpoint() {
        let mut best = 0;
        for seed in 0..8 {
            let mut r = Run::new(0, true, 0.5, 0.0, seed);
            let mut raise: Option<(f32, f32, Vec2)> = None;
            while r.stage != Stage::Over && r.level < 4 {
                r.advance(1.0 / 60.0);
                for e in r.events.drain(..) {
                    if let News::Wind { dir, secs, .. } = e { raise = Some((r.clock + secs - 0.4, r.clock + secs + 0.1, mirror(way(dir)).perp())) }
                }
                let now = r.clock;
                r.block(raise.filter(|g| now > g.0 && now < g.1).map(|g| g.2));
            }
            assert_eq!(r.swings, 0);
            best = best.max(r.level);
        }
        assert!(best >= 4, "{best}");
    }

    #[test]
    fn coconuts_go_back_to_the_thrower() {
        let mut r = Run::new(0, true, 0.5, 0.5, 1);
        r.queue = vec![Kind::Thrower];
        while !r.events.iter().any(|e| matches!(e, News::Throw { .. })) {
            r.advance(STEP);
        }
        (0..60).for_each(|_| r.advance(STEP));
        r.swing(&Swing::new(0.8).lift(-1.0));
        (0..30).for_each(|_| r.advance(STEP));
        assert!(r.score == 1 && r.hurt == 0 && r.events.iter().any(|e| matches!(e, News::Return(_))));
    }

    /// En fácil lo acaba más de la mitad de las veces quien tiene poca maña; en los demás hace falta más.
    #[test]
    fn it_gets_harder_and_skill_pays() {
        let run = |skill: f32, level: f32| {
            let g: Vec<Run> = (0..24).map(|s| play(s as usize % 3, skill, level, s * 7 + 1)).collect();
            let mean = |f: fn(&Run) -> f32| g.iter().map(f).sum::<f32>() / g.len() as f32;
            let done = g.iter().filter(|r| r.level == LEVELS && r.lives > 0).count();
            println!("maña {skill}, nivel {level}: {:.0} rivales, tramo {:.1}, {:.0} s, racha {:.0}, acaban {done}, sin daño {}", mean(|r| r.score as f32), mean(|r| r.level as f32), mean(|r| r.clock), mean(|r| r.best as f32), g.iter().filter(|r| r.hurt == 0 && r.lives > 0).count());
            (mean(|r| r.score as f32), mean(|r| r.level as f32), done, mean(|r| r.clock))
        };
        let (child, normal, good, best) = (run(0.35, 0.0), run(0.62, 0.5), run(0.86, 0.5), run(1.0, 0.0));
        assert!(child.2 >= 12 && child.3 > 60.0, "{child:?}");
        assert!(normal.2 < good.2 && best.2 > 14 && good.2 > 8 && best.3 < 420.0, "{normal:?} {good:?} {best:?}");
    }

    /// Persona de mentira: para lo que ve venir a veces y corta por el hueco a veces.
    fn person(course: usize, level: f32, react: f32, block: f32, read: f32, pause: f32, seed: u64) -> Run {
        let mut r = Run::new(course, true, 0.5, level, seed);
        let mut luck = Luck::new(seed + 41);
        let mut raise: Option<(f32, f32, Vec2)> = None;
        let mut next = 0.0;
        // Lo que tarda en ver que hay alguien a tiro, o que ha cambiado la guardia.
        let mut seen: (Option<(u32, Option<Vec2>)>, f32) = (None, 0.0);
        while r.stage != Stage::Over && r.clock < 900.0 {
            r.advance(1.0 / 60.0);
            for e in std::mem::take(&mut r.events) {
                if let News::Wind { dir, secs, .. } = e && luck.unit() < block { raise = Some((r.clock + react.max(secs - 0.4), r.clock + secs + 0.2, mirror(way(dir)).perp())) }
            }
            let now = r.clock;
            r.block(raise.filter(|g| now > g.0 && now < g.1).map(|g| g.2));
            if raise.is_some_and(|g| now < g.1 && now > g.0) { continue }
            let coco = r.foes.iter().find_map(|f| if let (Kind::Thrower, Doing::Cut { at, .. }) = (f.kind, f.doing) { Some(at) } else { None });
            let near = r.foes.iter().filter(|f| f.near()).min_by(|a, b| a.far.total_cmp(&b.far)).map(|f| (f.id, f.guard));
            if near != seen.0 { seen = (near, now + react + 0.12 + 0.15 * luck.unit()) }
            let near = near.filter(|_| now >= seen.1).map(|f| f.1);
            let want = near.is_some() || coco.is_some_and(|at| at - now < 0.35);
            if want && now > next && r.stamina > 0.2 {
                let mut dir = (luck.unit() * 8.0) as u8 % 8;
                if let Some(Some(g)) = near && luck.unit() < read { dir = nearest(mirror(g)) }
                let w = way(dir);
                r.swing(&Swing::new(0.8).side(w.x).lift(w.y));
                next = now + pause * (0.7 + 0.6 * luck.unit());
            }
        }
        r
    }

    /// Con personas: en fácil llega al final cualquiera; en difícil, quien se maneja, y a quien
    /// empieza le cuesta.
    #[test]
    fn hard_is_for_who_knows() {
        let ends = |level: f32, (react, block, read, pause): (f32, f32, f32, f32)| (0..15).filter(|s| { let r = person(*s as usize % 3, level, react, block, read, pause, s * 7 + 1); r.level == LEVELS && r.lives > 0 }).count();
        let (child, normal, good) = ((0.60, 0.25, 0.25, 0.75), (0.45, 0.55, 0.50, 0.65), (0.33, 0.80, 0.75, 0.55));
        let got = [ends(0.0, child), ends(0.5, child), ends(0.5, normal), ends(1.0, normal), ends(1.0, good)];
        assert!(got[0] >= 12 && got[1] <= 5 && got[2] >= 8 && got[3] <= 7 && got[4] >= 8, "de 15: {got:?}");
    }
}
