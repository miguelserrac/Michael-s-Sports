//! La tabla detrás de la lancha: cruzar, saltar en la cresta, trucos, caídas y puntos. Cuentas
//! puras, a paso fijo. Todo se mide desde la lancha: `x`, metros a la derecha de su rumbo; `y`,
//! metros sobre el agua en calma.

/// Paso fijo.
pub const STEP: f32 = 1.0 / 120.0;
/// Sitio, altura y grosor de las dos crestas de la estela.
pub const CREST: f32 = 3.2;
pub const TALL: f32 = 0.62;
const THICK: f32 = 0.85;
/// Lo más que deja irse el cabo.
pub const REACH: f32 = 10.0;
/// Velocidad máxima al cruzar, en m/s.
const CROSS: f32 = 9.0;
const GRAVITY: f32 = 10.0;
/// Lo que se adelanta como mucho el tirón a la cresta, y lo que se perdona después.
const EARLY: f32 = 0.45;
const LATE: f32 = 0.20;
/// Segundos en el agua tras una caída.
pub const SWIM: f32 = 2.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trick {
    Grab,
    Spin,
    Flip,
    Screw,
}

impl Trick {
    pub const ALL: [Trick; 4] = [Trick::Grab, Trick::Spin, Trick::Flip, Trick::Screw];

    pub fn name(self) -> &'static str {
        match self {
            Trick::Grab => "Agarre",
            Trick::Spin => "Giro",
            Trick::Flip => "Mortal",
            Trick::Screw => "Tornillo",
        }
    }

    /// Segundos que se tarda en hacerlo.
    pub fn time(self) -> f32 {
        match self {
            Trick::Grab => 0.45,
            Trick::Spin => 0.62,
            Trick::Flip => 0.80,
            Trick::Screw => 1.00,
        }
    }

    pub fn points(self) -> f32 {
        match self {
            Trick::Grab => 25.0,
            Trick::Spin => 50.0,
            Trick::Flip => 80.0,
            Trick::Screw => 120.0,
        }
    }
}

/// Lo que pide quien va en la tabla.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ask {
    /// Inclinación: a la derecha y hacia delante, positivas.
    pub lean: [f32; 2],
    /// Tirón hacia arriba, con su fuerza.
    pub hop: Option<f32>,
    pub trick: Option<Trick>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Landing {
    /// Redonda, normal y de milagro.
    Perfect,
    Good,
    Shaky,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Despega: lo bien cogida que estaba la cresta (0–1), nivel del salto y si era una rampa.
    Jump { timing: f32, level: u8, ramp: bool },
    Trick(Trick),
    Land { how: Landing, tricks: Vec<Trick>, points: u32, air: f32 },
    Fall,
    /// Otra vez en pie.
    Up,
}

#[derive(Clone, Debug, Default)]
pub struct Rider {
    pub x: f32,
    pub vx: f32,
    pub y: f32,
    pub vy: f32,
    /// Segundos en el aire del salto en marcha; 0, en el agua.
    pub air: f32,
    /// Lo que va a durar el salto.
    pub flight: f32,
    pub lean: f32,
    /// Truco en marcha y segundos que lleva.
    pub doing: Option<(Trick, f32)>,
    /// Los ya hechos en este salto.
    pub tricks: Vec<Trick>,
    /// Segundos desde que se cayó.
    pub down: Option<f32>,
    pub level: u8,
    pub score: u32,
    /// Buenas caídas seguidas, y la mejor racha.
    pub combo: u32,
    pub best_combo: u32,
    pub best_level: u8,
    /// Segundos en el aire en total.
    pub airtime: f32,
    /// Conteo de cada truco: repetirse vale menos.
    pub made: [u32; 4],
    last: Vec<Trick>,
    /// Tirón dado antes de llegar a la cresta: lo que falta y su calidad.
    armed: Option<(f32, f32, f32)>,
    /// Segundos desde que pasó la última cresta.
    crossed: f32,
    /// Lado hacia el que iba al despegar.
    way: f32,
    /// Ya se ha soltado la inclinación desde que despegó o desde el último truco.
    free: [bool; 2],
}

/// Altura del agua de la estela a `x` metros del centro.
pub fn wave(x: f32) -> f32 {
    let bump = |c: f32| (-((x.abs() - c) / THICK).powi(2)).exp();
    TALL * bump(CREST) - 0.10 * (1.0 - (x / 2.2).powi(2)).max(0.0)
}

/// Lo que se multiplica por la racha.
pub fn multiplier(combo: u32) -> f32 {
    1.0 + 0.15 * combo.min(10) as f32
}

/// Nivel de un salto por lo alto que llega, de 1 a 5.
pub fn level(height: f32) -> u8 {
    [0.9, 1.7, 2.5, 3.2].iter().filter(|h| height >= **h).count() as u8 + 1
}

impl Rider {
    #[cfg(test)]
    pub fn new(x: f32) -> Self {
        Self { x, ..Self::default() }
    }

    /// Cuánto queda de vuelo.
    pub fn left(&self) -> f32 {
        if self.air > 0.0 { (self.flight - self.air).max(0.0) } else { 0.0 }
    }

    /// Segundos que faltan para la próxima cresta, si va hacia alguna.
    pub fn to_crest(&self) -> Option<f32> {
        if self.air > 0.0 || self.vx.abs() < 1.5 {
            return None;
        }
        [-CREST, CREST].iter().map(|c| (c - self.x) / self.vx).filter(|t| *t >= 0.0).reduce(f32::min)
    }

    fn take_off(&mut self, up: f32, timing: f32, ramp: bool, out: &mut Vec<Event>) {
        self.vy = up;
        self.air = STEP;
        self.flight = (up + (up * up + 2.0 * GRAVITY * self.y.max(0.0)).sqrt()) / GRAVITY;
        self.way = if self.vx.abs() > 0.8 { self.vx.signum() } else { 0.0 };
        self.vx *= 0.58;
        (self.armed, self.doing, self.free) = (None, None, [false; 2]);
        self.tricks.clear();
        self.level = level(self.y.max(0.0) + up * up / (2.0 * GRAVITY));
        self.best_level = self.best_level.max(self.level);
        out.push(Event::Jump { timing, level: self.level, ramp });
    }

    /// Salto de una cresta: cuanto más se corre al cruzar y más en su punto, más alto.
    fn launch(&mut self, power: f32, timing: f32, out: &mut Vec<Event>) {
        let up = (3.0 + 0.62 * self.vx.abs().min(CROSS)) * (0.70 + 0.30 * timing) * (0.90 + 0.10 * power.min(1.0));
        self.take_off(up, timing, false, out);
    }

    /// Una rampa flotante lanza siempre, haya tirón o no.
    pub fn ramp(&mut self, out: &mut Vec<Event>) {
        if self.air == 0.0 && self.down.is_none() {
            self.y = self.y.max(1.1);
            self.take_off(7.6, 1.0, true, out);
        }
    }

    pub fn fall(&mut self, out: &mut Vec<Event>) {
        (self.down, self.combo, self.doing, self.armed) = (Some(0.0), 0, None, None);
        (self.vx, self.vy, self.y, self.air) = (self.vx * 0.3, 0.0, 0.0, 0.0);
        self.tricks.clear();
        self.last.clear();
        out.push(Event::Fall);
    }

    /// Empieza un truco. Con `safe` no deja empezar lo que no da tiempo a acabar.
    fn start(&mut self, t: Trick, safe: bool, out: &mut Vec<Event>) {
        if self.doing.is_some() || self.air < 0.06 || safe && self.left() < t.time() {
            return;
        }
        // Ni sin la ayuda: por debajo de la mitad del tiempo no es ni un intento.
        if self.left() < t.time() * 0.5 {
            return;
        }
        self.doing = Some((t, 0.0));
        out.push(Event::Trick(t));
    }

    /// Un paso. `help`, de 0 a 1: perdona al caer y no deja empezar trucos imposibles.
    pub fn step(&mut self, ask: Ask, help: f32, out: &mut Vec<Event>) {
        let dt = STEP;
        if let Some(s) = &mut self.down {
            *s += dt;
            self.x += (0.0 - self.x) * 0.8 * dt;
            self.vx = 0.0;
            if *s >= SWIM {
                self.down = None;
                out.push(Event::Up);
            }
            return;
        }
        let [lean, tip] = ask.lean.map(|v| v.clamp(-1.0, 1.0));
        self.lean += (lean - self.lean) * (1.0 - (-9.0 * dt).exp());
        if self.air > 0.0 { self.fly(ask, lean, tip, help, out) } else { self.glide(ask, out) }
    }

    fn glide(&mut self, ask: Ask, out: &mut Vec<Event>) {
        let dt = STEP;
        // El cabo tira hacia el centro cuanto más lejos, y sin inclinarse se vuelve despacio.
        let edge = ((self.x.abs() - 6.5) / (REACH - 6.5)).clamp(0.0, 1.0);
        let out_there = self.lean * self.x > 0.0;
        let want = self.lean * CROSS * if out_there { 1.0 - edge } else { 1.0 } - self.x * 0.12;
        self.vx += (want - self.vx) * (1.0 - (-3.0 * dt).exp());
        let before = self.x;
        self.x = (self.x + self.vx * dt).clamp(-REACH, REACH);
        self.y = wave(self.x);
        let over = [-CREST, CREST].iter().any(|c| (before - c) * (self.x - c) <= 0.0 && before != self.x);
        self.crossed = if over { 0.0 } else { self.crossed + dt };
        if let Some((left, timing, power)) = &mut self.armed {
            *left -= dt;
            let (timing, power, spent) = (*timing, *power, *left < -0.25);
            if over {
                return self.launch(power, timing, out);
            }
            if spent {
                self.armed = None;
            }
        }
        let Some(power) = ask.hop.filter(|_| self.armed.is_none()) else { return };
        match self.to_crest() {
            Some(t) if t < EARLY => self.armed = Some((t, 1.0 - t / EARLY * 0.8, power)),
            _ if self.crossed < LATE => self.launch(power, 1.0 - self.crossed / LATE * 0.6, out),
            // Fuera de la cresta, un saltito.
            _ => self.take_off(2.9 + 0.5 * power.min(1.0), 0.0, false, out),
        }
    }

    fn fly(&mut self, ask: Ask, lean: f32, tip: f32, help: f32, out: &mut Vec<Event>) {
        let dt = STEP;
        self.air += dt;
        self.airtime += dt;
        self.vy -= GRAVITY * dt;
        self.y += self.vy * dt;
        self.x = (self.x + self.vx * dt).clamp(-REACH, REACH);
        // Hay que soltar la inclinación con la que se despegó antes de pedir un truco con ella.
        self.free[0] |= lean.abs() < 0.35 || lean * self.way < 0.0;
        self.free[1] |= tip.abs() < 0.35;
        let safe = help > 0.0;
        let by_lean = if self.free[1] && tip > 0.65 {
            Some(Trick::Flip)
        } else if self.free[1] && tip < -0.65 {
            Some(Trick::Grab)
        } else if self.free[0] && lean * self.way < -0.55 {
            Some(Trick::Spin)
        } else {
            None
        };
        // Otro tirón en el aire: lo mejor que dé tiempo a hacer.
        let by_hop = ask.hop.and_then(|_| Trick::ALL.into_iter().rev().find(|t| t.time() + 0.12 < self.left() && !self.tricks.contains(t)));
        if let Some(t) = ask.trick.or(by_hop).or(by_lean) {
            if self.doing.is_none() && by_lean.is_some() {
                self.free = [false; 2];
            }
            self.start(t, safe, out);
        }
        // Con toda la ayuda, un salto con sitio lleva al menos un agarre.
        if help >= 1.0 && self.level >= 2 && self.doing.is_none() && self.tricks.is_empty() && self.air > self.flight * 0.35 {
            self.start(Trick::Grab, true, out);
        }
        if let Some((t, s)) = &mut self.doing {
            *s += dt;
            if *s >= t.time() {
                self.tricks.push(*t);
                self.doing = None;
            }
        }
        if self.vy < 0.0 && self.y <= wave(self.x) {
            self.land(lean, tip, help, out);
        }
    }

    fn land(&mut self, lean: f32, tip: f32, help: f32, out: &mut Vec<Event>) {
        self.y = wave(self.x);
        let half = self.doing.map_or(1.0, |(t, s)| s / t.time());
        // Recta es con la tabla hacia donde va: ni frenando de golpe ni con el morro clavado.
        let against = (-lean * self.way).max(0.0).max((tip.abs() - 0.35).max(0.0));
        let crooked = against > 0.45 + 0.3 * help;
        if half < 0.72 - 0.25 * help || crooked && self.level >= 4 && help < 0.5 {
            return self.fall(out);
        }
        let how = if half < 1.0 || crooked { Landing::Shaky } else if against < 0.2 && self.x.abs() > CREST - 0.9 && self.level > 1 { Landing::Perfect } else { Landing::Good };
        if let Some((t, _)) = self.doing.take() {
            self.tricks.push(t);
        }
        let air = self.air;
        // Repetir la jugada del salto anterior vale la mitad.
        let same = !self.tricks.is_empty() && self.tricks == self.last;
        let tricks: f32 = self.tricks.iter().map(|t| t.points()).sum::<f32>() * if same { 0.5 } else { 1.0 } * (1.0 + 0.5 * self.tricks.len().saturating_sub(1) as f32);
        let base = 6.0 * self.level as f32 + tricks;
        let care = match how { Landing::Perfect => 1.25, Landing::Good => 1.0, Landing::Shaky => 0.5 };
        // Un saltito en llano no da ni racha ni apenas puntos.
        let real = self.level > 1 || !self.tricks.is_empty();
        let points = if real { (base * care * multiplier(self.combo) / 5.0).round() as u32 * 5 } else { 5 };
        self.score += points;
        if how == Landing::Shaky { self.combo = 0 } else if real { self.combo += 1 }
        self.best_combo = self.best_combo.max(self.combo);
        for t in &self.tricks {
            self.made[*t as usize] += 1;
        }
        let list = std::mem::take(&mut self.tricks);
        self.last.clone_from(&list);
        (self.air, self.vy, self.doing, self.crossed) = (0.0, 0.0, None, 1.0);
        self.vx *= 1.1;
        out.push(Event::Land { how, tricks: list, points, air });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lleva a uno con lo que diga `f` según el segundo y el estado.
    fn play(seconds: f32, help: f32, f: impl Fn(f32, &Rider) -> Ask) -> (Rider, Vec<Event>) {
        let mut r = Rider { x: 7.0, ..Default::default() };
        let mut out = vec![];
        for k in 0..(seconds / STEP) as usize {
            let ask = f(k as f32 * STEP, &r);
            r.step(ask, help, &mut out);
        }
        (r, out)
    }

    fn left(hop: bool) -> Ask {
        Ask { lean: [-1.0, 0.0], hop: hop.then_some(1.0), trick: None }
    }

    /// Un cruce de derecha a izquierda con el tirón `early` segundos antes de la cresta.
    fn cross(early: f32, trick: Option<Trick>, help: f32) -> (Rider, Vec<Event>) {
        play(3.0, help, |_, r| Ask { trick: trick.filter(|_| r.air > 0.1 && r.tricks.is_empty()), ..left(r.air == 0.0 && r.score == 0 && r.to_crest().is_some_and(|t| t <= early)) })
    }

    #[test]
    fn leaning_crosses_and_the_rope_holds() {
        let (r, out) = play(4.0, 0.0, |_, _| left(false));
        assert!(out.is_empty() && r.x < -7.0 && r.x > -REACH, "{}", r.x);
        // Sin inclinarse se vuelve poco a poco a la estela.
        let (r, _) = play(9.0, 0.0, |_, _| Ask::default());
        assert!(r.x.abs() < 3.5, "{}", r.x);
    }

    #[test]
    fn the_better_the_moment_the_higher_the_jump() {
        let height = |early: f32| {
            let (_, out) = cross(early, None, 0.0);
            let Some(Event::Jump { timing, level, .. }) = out.first() else { panic!("{out:?}") };
            (*timing, *level)
        };
        let (perfect, soon) = (height(0.03), height(0.40));
        assert!(perfect.0 > 0.9 && perfect.1 >= 4, "{perfect:?}");
        assert!(soon.0 < 0.5 && soon.1 < perfect.1, "{soon:?}");
    }

    #[test]
    fn a_clean_flip_scores_and_builds_the_streak() {
        let (r, out) = cross(0.03, Some(Trick::Flip), 0.0);
        let Some(Event::Land { how, tricks, points, air }) = out.iter().find(|e| matches!(e, Event::Land { .. })) else { panic!("{out:?}") };
        assert_eq!((*how, &tricks[..]), (Landing::Perfect, &[Trick::Flip][..]));
        assert!(*points >= 100 && *air > 1.2 && r.combo == 1 && r.score == *points);
    }

    #[test]
    fn an_unfinished_trick_is_a_dip_and_help_avoids_it() {
        // Lo empieza cuando ya solo queda la mitad del tiempo.
        let late = |help: f32| play(3.2, help, |_, r| Ask { trick: (r.air > 0.0 && r.left() < 0.60).then_some(Trick::Screw), ..left(r.air == 0.0 && r.score == 0 && r.to_crest().is_some_and(|t| t < 0.04)) });
        assert!(late(0.0).1.contains(&Event::Fall));
        assert!(!late(0.6).1.contains(&Event::Fall));
    }

    #[test]
    fn repeating_the_same_trick_pays_less() {
        let run = |second: Trick| {
            let mut r = Rider { x: 7.0, ..Default::default() };
            let mut out = vec![];
            let mut way = -1.0;
            for _ in 0..(9.0 / STEP) as usize {
                if r.air == 0.0 && r.x * way > 6.0 { way = -way }
                let trick = (r.air > 0.1 && r.tricks.is_empty()).then_some(if r.combo == 0 { Trick::Flip } else { second });
                r.step(Ask { lean: [way, 0.0], hop: r.to_crest().is_some_and(|t| t < 0.04 && r.x * way < 0.0).then_some(1.0), trick }, 0.0, &mut out);
                if out.iter().filter(|e| matches!(e, Event::Land { .. })).count() == 2 { break }
            }
            let Some(Event::Land { points, .. }) = out.last() else { panic!("{out:?}") };
            *points
        };
        assert!(run(Trick::Spin) > run(Trick::Flip));
    }

    #[test]
    fn leaning_back_grabs_and_the_other_way_spins() {
        for (ask, want) in [([0.0, -1.0], Trick::Grab), ([0.0, 1.0], Trick::Flip), ([1.0, 0.0], Trick::Spin)] {
            let (_, out) = play(2.6, 0.0, |_, r| if r.air > 0.0 && r.air < 0.5 && r.left() > 0.7 { Ask { lean: if r.air < 0.12 { [0.0; 2] } else { ask }, ..Default::default() } } else { left(r.air == 0.0 && r.score == 0 && r.to_crest().is_some_and(|t| t < 0.04)) });
            assert_eq!(out.iter().find_map(|e| if let Event::Trick(t) = e { Some(*t) } else { None }), Some(want), "{out:?}");
        }
    }

    #[test]
    fn after_a_dip_it_stands_up_alone_and_the_streak_is_gone() {
        let mut r = Rider { combo: 4, ..Default::default() };
        let mut out = vec![];
        r.fall(&mut out);
        for _ in 0..(3.0 / STEP) as usize {
            r.step(Ask::default(), 0.0, &mut out);
        }
        assert_eq!(out, [Event::Fall, Event::Up]);
        assert!(r.combo == 0 && r.down.is_none());
    }

    #[test]
    fn levels_go_from_one_to_five() {
        assert_eq!([0.3, 1.0, 2.0, 3.0, 4.0].map(level), [1, 2, 3, 4, 5]);
    }
}
