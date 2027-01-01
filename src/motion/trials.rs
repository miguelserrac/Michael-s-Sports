//! Pruebas de los detectores con movimientos completos: un brazo simulado (hombro, muñeca y
//! mano, con temblor y ruido de sensor) y las trazas de `tests/traces`, grabadas o sintéticas.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::path::PathBuf;

use super::super::touch;
use super::*;

// ---------------------------------------------------------------- trazas

/// Traza como la descarga la grabadora del móvil (pulsación larga en el estado de la conexión).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Trace {
    /// `michaels-plus/traza`.
    formato: String,
    version: u32,
    gesture: Gesture,
    /// Veces que se ha hecho el gesto.
    times: usize,
    /// Movimiento que no debe contar como gesto.
    #[serde(default)]
    none: bool,
    /// Calculada, no grabada con un móvil.
    #[serde(default)]
    synthetic: bool,
    #[serde(default)]
    device: String,
    hz: f64,
    /// Con qué fuerza y hacia dónde se ha hecho, si se dijo al grabarla (desde la versión 2).
    #[serde(default)]
    power: Option<Effort>,
    #[serde(default)]
    way: Option<Way>,
    /// En el tenis, `way` es adónde se quería mandar la bola, y esto el golpe: `forehand`, `backhand` u `overhead`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stroke: Option<String>,
    /// `[segundos, "center" | "grip" | "cue", 0 | 1]`. `cue`: el «¡Ya!» que marca cuándo golpear.
    events: Vec<(f64, String, u8)>,
    /// Lo mismo que lleva el mensaje `motion`.
    samples: Vec<[f64; 11]>,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Effort {
    Soft,
    Normal,
    Hard,
}

impl Effort {
    /// Entre qué fuerzas tiene que salir. Se pisan a propósito: cada uno entiende a su manera «fuerte».
    fn range(self) -> std::ops::RangeInclusive<f32> {
        match self {
            Effort::Soft => 0.05..=0.6,
            Effort::Normal => 0.35..=1.2,
            Effort::Hard => 0.75..=1.3,
        }
    }
}

/// Hacia dónde, visto por quien lo hace. En las paladas y los volantes, por qué lado se empieza.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Way {
    Left,
    Right,
    Up,
    Down,
    Straight,
}

impl Way {
    /// `least`: lo que tiene que desviarse para no ser «recto».
    fn fits(self, side: f32, lift: f32, least: f32) -> bool {
        match self {
            Way::Left => side < -least,
            Way::Right => side > least,
            Way::Up => lift > least,
            Way::Down => lift < -least,
            Way::Straight => side.abs() < 0.35,
        }
    }
}

/// Lo que ha salido de una traza.
struct Played {
    acts: Vec<(f32, Act)>,
    /// El mando después de cada muestra.
    controls: Vec<(f32, Control)>,
}

impl Played {
    fn swings(&self) -> Vec<Swing> {
        self.acts.iter().filter_map(|(_, a)| if let Act::Swing(s) = a { Some(*s) } else { None }).collect()
    }

    fn throws(&self) -> Vec<Swing> {
        self.acts.iter().filter_map(|(_, a)| if let Act::Throw(s) = a { Some(*s) } else { None }).collect()
    }

    fn sides(&self) -> String {
        self.acts.iter().filter_map(|(_, a)| if let Act::Stroke(s, _) = a { Some(if *s == Side::Left { 'I' } else { 'D' }) } else { None }).collect()
    }

    fn hops(&self) -> usize {
        self.acts.iter().filter(|(_, a)| matches!(a, Act::Hop(_))).count()
    }

    fn at(&self, t: f32) -> Control {
        self.controls.iter().rfind(|c| c.0 <= t).map(|c| c.1).unwrap_or_default()
    }
}

/// Pasa una traza por el detector como lo hace la partida.
fn play(trace: &Trace, sensitivity: f32) -> Played {
    let (mut t, mut c, mut out) = (Tracker::default(), Control::default(), vec![]);
    let mut p = Played { acts: vec![], controls: vec![] };
    let mut events = trace.events.iter().peekable();
    let g = trace.gesture;
    let start = trace.samples.first().map_or(0.0, |s| s[0]);
    for m in &trace.samples {
        while let Some((_, what, on)) = events.next_if(|e| e.0 <= m[0]) {
            match (what.as_str(), *on == 1) {
                ("center", _) => t.center(),
                ("grip", true) => {
                    t.grab();
                    (c.grip, c.held) = (true, 0.0);
                    out.push(Act::Grab);
                }
                ("grip", false) => {
                    c.grip = false;
                    if g.releases() {
                        out.extend(t.release(g, &c, sensitivity));
                    }
                }
                ("cue", _) => {}
                _ => panic!("evento desconocido: {what}"),
            }
        }
        let Some(s) = Sample::from_phone(m, |s| t.clock(s)) else { continue };
        if c.grip {
            c.held += t.last.map_or(0.0, |l| s.t - l.t);
        }
        t.feed(s, Some(g), sensitivity, &mut c, &mut out);
        let now = (m[0] - start) as f32;
        p.acts.extend(out.drain(..).map(|a| (now, a)));
        p.controls.push((now, c));
    }
    // Quien suelta y deja de mandar datos también lanza.
    t.tick(1.0);
    p.acts.extend(t.overdue(sensitivity).map(|a| (f32::MAX, a)));
    p
}

// ---------------------------------------------------------------- un brazo simulado

/// De pie, boca arriba apuntando a la tele, colgando del brazo y apaisado.
fn stand() -> Quat {
    Quat::from_rotation_x(FRAC_PI_2)
}
const FLAT: Quat = Quat::IDENTITY;
fn hang() -> Quat {
    Quat::from_rotation_x(-FRAC_PI_2)
}
fn across() -> Quat {
    stand() * Quat::from_rotation_y(FRAC_PI_2)
}

/// Un movimiento por posturas clave, unidas como las une un brazo: arrancando y frenando.
#[derive(Clone)]
struct Take {
    gesture: Gesture,
    /// Cómo se sujeta el móvil y dónde queda la mano desde la articulación que gira.
    hold: Quat,
    arm: Vec3,
    /// Giro del brazo (vector de rotación en la escena), de la muñeca y desplazamiento de la mano.
    turn: Vec<(f32, Vec3)>,
    wrist: Vec<(f32, f32)>,
    hand: Vec<(f32, Vec3)>,
    grip: Vec<(f32, bool)>,
    /// Hacia dónde mira la brújula, y lo que se gira la persona tras centrar.
    compass: f32,
    drift: f32,
    /// Temblor de la mano, en radianes, y ruido de los sensores (1 = el de un móvil normal).
    tremor: f32,
    noise: f32,
}

/// Posición mínima en sacudidas entre dos claves.
fn along<T: Copy + std::ops::Add<Output = T> + std::ops::Sub<Output = T> + std::ops::Mul<f32, Output = T>>(keys: &[(f32, T)], t: f32, zero: T) -> T {
    let mut last = (0.0, zero);
    for k in keys {
        if t < k.0 {
            let x = ((t - last.0) / (k.0 - last.0)).clamp(0.0, 1.0);
            return last.1 + (k.1 - last.1) * (x * x * x * (10.0 - 15.0 * x + 6.0 * x * x));
        }
        last = *k;
    }
    last.1
}

impl Take {
    fn new(gesture: Gesture, hold: Quat) -> Self {
        let arm = hold * Vec3::NEG_Z * 0.6;
        Self { gesture, hold, arm, turn: vec![], wrist: vec![], hand: vec![], grip: vec![], compass: 2.1, drift: 0.0, tremor: 0.006, noise: 1.0 }
    }

    fn turn(mut self, axis: Vec3, keys: &[(f32, f32)]) -> Self {
        self.turn = keys.iter().map(|(t, a)| (*t, axis * *a)).collect();
        self
    }

    fn wrist(mut self, keys: &[(f32, f32)]) -> Self {
        self.wrist = keys.to_vec();
        self
    }

    fn hand(mut self, way: Vec3, keys: &[(f32, f32)]) -> Self {
        self.hand = keys.iter().map(|(t, a)| (*t, way * *a)).collect();
        self
    }

    fn grip(mut self, on: f32, off: f32) -> Self {
        self.grip.extend([(on, true), (off, false)]);
        self
    }

    fn pose(&self, t: f32) -> (Quat, Vec3) {
        let body = Quat::from_rotation_y(self.compass + along(&[(0.5, 0.0), (0.9, self.drift)], t, 0.0));
        let shake = Quat::from_scaled_axis(Vec3::new((t * TAU * 8.3).sin(), (t * TAU * 9.7).sin(), (t * TAU * 7.1).cos()) * self.tremor);
        let turn = body * Quat::from_scaled_axis(along(&self.turn, t, Vec3::ZERO)) * shake;
        (turn * self.hold * Quat::from_rotation_z(-along(&self.wrist, t, 0.0)), turn * self.arm + body * along(&self.hand, t, Vec3::ZERO))
    }

    fn end(&self) -> f32 {
        let last = [self.turn.last().map(|k| k.0), self.hand.last().map(|k| k.0), self.wrist.last().map(|k| k.0), self.grip.last().map(|k| k.0)];
        last.into_iter().flatten().fold(0.0, f32::max) + 0.8
    }

    /// Las muestras que daría un móvil, con el reloj y el ritmo que se pidan.
    fn record(&self, hz: f32) -> Trace {
        const H: f32 = 0.004;
        let mut seed = 1u32;
        let mut noise = |size: f32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((seed >> 8) as f32 / (1 << 23) as f32 - 1.0) * size
        };
        let clock = 5000.0;
        let samples = (0..(self.end() * hz) as usize).map(|k| {
            let t = k as f32 / hz;
            let ((q0, p0), (q, p), (q1, p1)) = (self.pose(t - H), self.pose(t), self.pose(t + H));
            let d = q0.inverse() * q1;
            let spin = (if d.w < 0.0 { -d } else { d }).to_scaled_axis() / (2.0 * H);
            let accel = q.inverse() * ((p0 + p1 - p * 2.0) / (H * H));
            let mut m = Sample { t, q, spin, accel }.to_phone();
            m[0] += clock;
            for v in &mut m[5..8] {
                *v += noise(0.05 * self.noise) as f64;
            }
            for v in &mut m[8..11] {
                *v += noise(0.4 * self.noise) as f64;
            }
            m.map(|v| (v * 1e4).round() / 1e4)
        });
        let samples = samples.collect();
        let mut events = vec![(clock + 0.4, "center".to_string(), 1)];
        events.extend(self.grip.iter().map(|(t, on)| (clock + *t as f64, "grip".to_string(), *on as u8)));
        let device = "brazo simulado".into();
        Trace { formato: FORMAT.into(), version: 2, gesture: self.gesture, times: 1, none: false, synthetic: true, device, hz: hz as f64, power: None, way: None, stroke: None, events, samples }
    }

    fn play(&self, hz: f32) -> Played {
        play(&self.record(hz), 1.0)
    }
}

const FORMAT: &str = "michaels-plus/traza";
const RATES: [f32; 4] = [30.0, 60.0, 100.0, 120.0];

/// Los gestos bien hechos, uno de cada.
fn good(g: Gesture) -> Take {
    let take = |hold| Take::new(g, hold);
    match g {
        // Colgando: atrás, adelante, y se suelta al pasar por la pierna.
        Gesture::Bowl => take(hang()).turn(Vec3::X, &[(0.6, 0.0), (1.2, -0.9), (1.65, 1.3), (2.5, 0.2)]).grip(0.5, 1.46),
        // Derecha: preparación a un lado, golpe y el brazo que vuelve.
        Gesture::Racket => take(FLAT).turn(Vec3::Y, &[(0.6, 0.0), (1.1, -1.2), (1.4, 1.0), (1.6, 1.0), (2.4, 0.0)]),
        Gesture::Paddle => take(FLAT).turn(Vec3::Y, &[(0.6, 0.0), (0.9, -0.4), (1.13, 0.7), (1.7, 0.0)]),
        Gesture::Bow => take(FLAT).turn(Vec3::new(0.4, -0.9, 0.0), &[(0.6, 0.0), (1.3, 0.25), (2.2, 0.25)]).grip(0.6, 2.0),
        Gesture::Blade => take(stand()).turn(Vec3::new(-0.6, 0.8, 0.0), &[(0.6, 0.0), (0.95, -0.7), (1.2, 0.9), (1.9, 0.0)]),
        Gesture::Golf => take(hang()).turn(Vec3::X, &[(1.4, 0.0), (2.2, -1.7), (2.3, -1.7), (2.75, 1.4), (3.2, 1.4), (4.2, 0.0)]),
        // Revés: recogido junto al pecho y látigo hacia fuera.
        Gesture::Disc => take(FLAT).turn(Vec3::Y, &[(0.6, 0.0), (1.1, 1.3), (1.42, -0.5), (2.2, 0.0)]).grip(0.5, 1.33),
        Gesture::Hoop => take(FLAT).turn(Vec3::X, &[(0.6, 0.0), (1.0, -0.5), (1.35, 1.1), (2.2, 0.0)]).hand(Vec3::Y, &[(1.0, 0.0), (1.35, 0.3), (2.2, 0.0)]).grip(0.5, 1.28),
        Gesture::Bat => take(stand()).turn(Vec3::Y, &[(0.6, 0.0), (1.2, -1.3), (1.6, 1.8), (1.9, 1.8), (2.9, 0.0)]),
        // Por encima del hombro.
        Gesture::Pitch => take(stand()).turn(Vec3::X, &[(0.6, 0.0), (1.1, 1.2), (1.45, -1.2), (2.4, 0.0)]).grip(0.5, 1.33),
        Gesture::Punch => take(FLAT).hand(Vec3::new(0.1, 0.0, -1.0), &[(0.6, 0.0), (0.85, 0.48), (0.9, 0.48), (1.3, 0.0)]),
        Gesture::Canoe => take(FLAT).turn(Vec3::Z, &[(0.6, 0.0), (1.0, 0.6), (1.6, -0.6), (2.2, 0.6), (2.8, -0.6), (3.2, 0.0)]),
        Gesture::Board => take(FLAT).hand(Vec3::Y, &[(0.7, 0.0), (0.95, -0.08), (1.15, 0.25), (1.6, 0.0)]),
        Gesture::Handlebar => take(across()).turn(Vec3::Z, &[(0.7, 0.0), (1.0, -0.5), (1.6, -0.5), (2.1, 0.5), (2.7, 0.5)]).grip(0.6, 2.8),
        Gesture::Pedal => take(FLAT).turn(Vec3::Z, &[(0.6, 0.0), (0.85, 0.3), (1.15, -0.3), (1.45, 0.3), (1.75, -0.3), (2.05, 0.3), (2.35, -0.3), (2.6, 0.0)]),
        Gesture::FlyBody | Gesture::FlyPlane => take(FLAT).turn(Vec3::Z, &[(0.7, 0.0), (1.0, -0.5), (1.6, -0.5), (2.1, 0.5), (2.7, 0.5)]),
    }
}

/// `good`, con lo que una persona diría de él: fuerza, dirección y, en lo que se hace de golpe, cuándo.
fn labelled(g: Gesture, hz: f32) -> Trace {
    let (way, cue) = match g {
        Gesture::Bowl => (Some(Way::Straight), Some(1.425)),
        Gesture::Racket => (Some(Way::Left), Some(1.25)),
        Gesture::Paddle => (Some(Way::Left), Some(1.015)),
        Gesture::Bow => (Some(Way::Right), Some(2.0)),
        Gesture::Blade => (Some(Way::Left), Some(1.075)),
        Gesture::Golf => (Some(Way::Straight), Some(2.525)),
        Gesture::Disc => (None, Some(1.26)),
        Gesture::Hoop => (Some(Way::Up), Some(1.175)),
        Gesture::Bat => (Some(Way::Left), Some(1.4)),
        Gesture::Pitch => (Some(Way::Straight), Some(1.275)),
        Gesture::Punch => (Some(Way::Straight), Some(0.725)),
        Gesture::Board => (None, Some(1.05)),
        Gesture::Canoe | Gesture::Pedal => (Some(Way::Left), None),
        Gesture::Handlebar | Gesture::FlyBody | Gesture::FlyPlane => (Some(Way::Right), None),
    };
    // En el tenis, «hacia» es adónde se quiere mandar la bola.
    let take = if g == Gesture::Racket { shot(true, -1.0) } else { good(g) };
    let mut t = Trace { times: times(g), way, power: cue.map(|_| if g == Gesture::Hoop { Effort::Hard } else { Effort::Normal }), ..take.record(hz) };
    t.events.extend(cue.map(|c| (5000.0 + c, "cue".to_string(), 1)));
    t.events.sort_by(|a, b| a.0.total_cmp(&b.0));
    t
}

/// Con una etiqueta de fuerza, de dirección o con señales de «¡Ya!», ¿sale también eso?
fn check_labels(trace: &Trace, p: &Played) -> Result<(), String> {
    let g = trace.gesture;
    // (segundo, fuerza, lado, altura) de cada vez.
    let did: Vec<(f32, f32, f32, f32)> = p
        .acts
        .iter()
        .filter_map(|&(t, a)| match a {
            Act::Throw(s) if g.releases() => Some((t.min(p.controls.last()?.0) - s.ago, s.power, s.side, s.lift)),
            Act::Swing(s) if g.strikes() => Some((t - s.ago, s.power, s.side, s.lift)),
            Act::Hop(k) => Some((t, k, 0.0, 1.0)),
            _ => None,
        })
        .collect();
    if let Some(want) = trace.power
        && let Some(d) = did.iter().find(|d| !want.range().contains(&d.1))
    {
        return Err(format!("{g:?}: fuerza {:.2} y se hizo {want:?}", d.1));
    }
    if let Some(want) = trace.way {
        // Al lanzar por delante del cuerpo, un poco ya es «a un lado».
        let least = if g.releases() || g == Gesture::Golf { 0.1 } else { 0.3 };
        let first = p.sides().chars().next().map(|c| if c == 'I' { -1.0 } else { 1.0 });
        let steered = || p.controls.iter().map(|(_, c)| if g == Gesture::Handlebar { c.wheel } else { c.lean.x }).find(|v| v.abs() > 0.4);
        let bad = match first.or_else(|| did.is_empty().then(steered).flatten()) {
            Some(side) => !want.fits(side, 0.0, least),
            None => did.iter().any(|d| !want.fits(d.2, d.3, least)),
        };
        if bad {
            return Err(format!("{g:?}: se hizo hacia {want:?}: {did:.2?}"));
        }
    }
    // Una persona se adelanta o se retrasa a la señal; el brazo simulado, no.
    let slack = if trace.synthetic { 0.12 } else { 0.4 };
    let start = trace.samples.first().map_or(0.0, |s| s[0]);
    for (at, _, _) in trace.events.iter().filter(|e| e.1 == "cue") {
        let at = (at - start) as f32;
        if !did.is_empty() && did.iter().filter(|d| (d.0 - at).abs() < slack).count() != 1 {
            return Err(format!("{g:?}: la señal fue en {at:.2} y salió {did:.2?}"));
        }
    }
    Ok(())
}

/// ¿Ha salido de aquí el gesto que dice la etiqueta, y las veces que dice?
fn check(trace: &Trace, p: &Played) -> Result<(), String> {
    let g = trace.gesture;
    let count = if g.releases() {
        p.throws().len()
    } else if g.strikes() {
        p.swings().len()
    } else if g.alternates() {
        p.sides().len()
    } else if g == Gesture::Board {
        p.hops()
    } else {
        // Se conduce: una vez es ir claramente a un lado o al otro.
        let mut last = 0.0;
        let mut n = 0;
        for (_, c) in &p.controls {
            let v = if g == Gesture::Handlebar { c.wheel } else { c.lean.x };
            if v.abs() > 0.4 && v.signum() != last {
                (last, n) = (v.signum(), n + 1);
            }
        }
        n
    };
    let want = if trace.none { 0 } else { trace.times };
    if count != want {
        return Err(format!("{g:?}: {count} en vez de {want}: {:?}", p.acts));
    }
    if trace.none { Ok(()) } else { check_labels(trace, p) }
}

/// Veces que cuenta el movimiento de `good`.
fn times(g: Gesture) -> usize {
    match g {
        Gesture::Canoe => 4,
        Gesture::Pedal => 7,
        Gesture::Handlebar | Gesture::FlyBody | Gesture::FlyPlane => 2,
        _ => 1,
    }
}

// ---------------------------------------------------------------- pruebas

/// Lo básico: cada gesto sale una vez, a cualquier ritmo de muestras, mire a donde mire la
/// brújula, y aunque la persona se gire un poco después de centrar.
#[test]
fn every_gesture_is_recognised_at_any_rate_and_heading() {
    let mut bad = vec![];
    for g in Gesture::ALL {
        for hz in RATES {
            for (compass, drift) in [(0.0, 0.0), (2.1, 0.3), (-1.4, -0.35)] {
                let trace = Trace { times: times(g), ..Take { compass, drift, ..good(g) }.record(hz) };
                if let Err(e) = check(&trace, &play(&trace, 1.0)) {
                    bad.push(format!("{hz} Hz, {compass}, {drift}: {e}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Las etiquetas sirven de algo: el mismo movimiento con otra fuerza, otro lado u otro momento no pasa.
#[test]
fn labels_catch_what_counting_does_not() {
    for hz in RATES {
        for g in Gesture::ALL {
            let t = labelled(g, hz);
            let p = play(&t, 1.0);
            assert_eq!(check(&t, &p), Ok(()), "{hz}");
            let fails = |t: Trace| assert!(check(&t, &p).is_err(), "{g:?} {hz}: {:?} {:?} {:?}", t.power, t.way, t.events);
            if g.strikes() || g.releases() {
                fails(Trace { power: Some(Effort::Soft), ..t.clone() });
                let late = t.events.iter().cloned().map(|e| if e.1 == "cue" { (e.0 + 0.3, e.1, e.2) } else { e }).collect();
                fails(Trace { events: late, ..t.clone() });
            }
            let other = match t.way {
                Some(Way::Left | Way::Up | Way::Straight) => Way::Right,
                Some(_) => Way::Left,
                None => continue,
            };
            fails(Trace { way: Some(other), ..t.clone() });
        }
    }
}

/// Una mano que tiembla, que gesticula despacio o que baja el brazo no hace nada.
#[test]
fn idle_hands_do_nothing() {
    let mut bad = vec![];
    for g in Gesture::ALL.into_iter().filter(|g| g.strikes() || *g == Gesture::Board || *g == Gesture::Canoe) {
        for hold in [FLAT, stand(), hang()] {
            let quiet = Take { tremor: 0.015, ..Take::new(g, hold) }.turn(Vec3::X, &[(4.0, 0.0)]);
            let slow = Take::new(g, hold).turn(Vec3::X, &[(0.8, 0.0), (2.2, 0.5), (3.8, 0.0)]);
            for (name, take) in [("quieta", quiet), ("despacio", slow)] {
                for hz in RATES {
                    let trace = Trace { none: true, ..take.record(hz) };
                    if let Err(e) = check(&trace, &play(&trace, 1.0)) {
                        bad.push(format!("{name} a {hz}: {e}"));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Dirección, fuerza y momento de los golpes, con el móvil plano o de pie.
#[test]
fn hits_say_where_how_hard_and_when() {
    for hz in RATES {
        for hold in [FLAT, stand()] {
            // Preparación, golpe (con su punto medio en 1.25) y vuelta. `k`: cuánto recorre.
            let hit = |axis: Vec3, k: f32| {
                let mut take = Take { hold, ..good(Gesture::Racket) };
                take.arm = Vec3::NEG_Z * 0.6;
                let p = take.turn(axis, &[(0.6, 0.0), (1.1, -1.2 * k), (1.4, 1.0 * k), (1.6, 1.0 * k), (2.4, 0.0)]).play(hz);
                let [s] = p.swings()[..] else { panic!("{hz} {axis} {k}: {:?}", p.acts) };
                let t = p.acts[0].0 - s.ago;
                assert!((t - 1.25).abs() < 0.05, "{hz}: a los {t}");
                s
            };
            let (left, right, up, down) = (hit(Vec3::Y, 1.0), hit(Vec3::NEG_Y, 1.0), hit(Vec3::X, 1.0), hit(Vec3::NEG_X, 1.0));
            assert!(left.side < 0.0 && right.side > 0.0 && up.side.abs() < 0.2 && up.lift > 0.8 && down.lift < -0.8, "{left:?} {right:?} {up:?} {down:?}");
            assert!((0.85..1.25).contains(&left.power), "{left:?}");
            let soft = hit(Vec3::Y, 0.5);
            assert!((0.35..0.7).contains(&soft.power) && soft.side < 0.0, "{soft:?}");
        }
    }
}

/// Un golpe flojo de niño, a media amplitud y sin prisa, se anuncia casi tan pronto como uno
/// fuerte: si no, la bola ya habría pasado.
#[test]
fn a_soft_hit_after_winding_up_does_not_wait() {
    for hz in RATES {
        for (g, k, slow) in [(Gesture::Racket, 0.55, 1.2), (Gesture::Racket, 0.7, 1.4), (Gesture::Paddle, 0.55, 1.2), (Gesture::Bat, 0.4, 1.2), (Gesture::Blade, 0.55, 1.4)] {
            let mut take = good(g);
            take.turn.iter_mut().for_each(|(t, v)| (*t, *v) = (0.6 + (*t - 0.6) * slow, *v * k));
            let p = take.play(hz);
            assert!(matches!(p.swings()[..], [s] if s.power < 0.75 && s.ago < 0.15), "{g:?} {k} {hz}: {:?}", p.acts);
        }
        let jab = Take::new(Gesture::Punch, FLAT).hand(Vec3::NEG_Z, &[(0.6, 0.0), (0.88, 0.25), (0.95, 0.25), (1.3, 0.0)]).play(hz);
        assert_eq!(jab.swings().len(), 1, "un puñetazo de un palmo largo, {hz}: {:?}", jab.acts);
    }
}

/// Dos golpes seguidos son dos; el brazo que vuelve, ninguno, aunque vuelva deprisa.
#[test]
fn quick_second_hits_count_and_the_arm_coming_back_does_not() {
    for hz in RATES {
        for g in [Gesture::Racket, Gesture::Bat, Gesture::Blade] {
            // Derecha y revés: igual de fuertes en sentidos contrarios.
            let both = Take::new(g, FLAT).turn(Vec3::Y, &[(0.6, 0.0), (1.1, -1.2), (1.4, 1.2), (1.8, 1.2), (2.1, -1.2), (2.9, 0.0)]).play(hz);
            let sides: Vec<_> = both.swings().iter().map(|s| s.side.signum()).collect();
            assert_eq!(sides, [-1.0, 1.0], "{g:?} {hz}: {:?}", both.acts);
            // Dos veces el mismo golpe, volviendo entre medias.
            let twice = Take::new(g, FLAT).turn(Vec3::Y, &[(0.6, 0.0), (1.1, -1.2), (1.4, 1.2), (2.2, -1.2), (2.5, 1.2), (3.3, 0.0)]).play(hz);
            assert_eq!(twice.swings().len(), 2, "{g:?} {hz}: {:?}", twice.acts);
            // Un rebote del brazo a la mitad de velocidad.
            let back = Take::new(g, FLAT).turn(Vec3::Y, &[(0.6, 0.0), (1.1, -1.2), (1.4, 1.2), (1.9, -0.6), (2.6, 0.0)]).play(hz);
            assert_eq!(back.swings().len(), 1, "{g:?} {hz}: {:?}", back.acts);
        }
    }
}

/// Un swing corto y otro que da la vuelta casi entera son el mismo gesto.
#[test]
fn swings_from_ninety_to_a_hundred_and_eighty_degrees() {
    for hz in RATES {
        for g in [Gesture::Racket, Gesture::Bat] {
            for (back, on, time) in [(-0.4, 1.2, 0.24), (-1.2, 1.2, 0.32), (-1.5, 1.7, 0.4)] {
                let p = Take::new(g, FLAT).turn(Vec3::Y, &[(0.6, 0.0), (1.2, back), (1.2 + time, on), (3.0, 0.0)]).play(hz);
                assert!(matches!(p.swings()[..], [s] if (g == Gesture::Racket || s.side < -0.7) && s.power > 0.7), "{g:?} {hz} {on}: {:?}", p.acts);
            }
        }
    }
}

#[test]
fn the_wrist_gives_spin_to_its_side() {
    let spin = |roll: f32| {
        let p = good(Gesture::Racket).wrist(&[(1.1, 0.0), (1.4, roll)]).play(60.0);
        let [s] = p.swings()[..] else { panic!("{roll}: {:?}", p.acts) };
        s.spin
    };
    assert!(spin(0.8) > 0.35 && spin(-0.8) < -0.35 && spin(0.0).abs() < 0.12, "{} {} {}", spin(0.8), spin(-0.8), spin(0.0));
}

/// Bolos: se suelta pronto, a tiempo o tarde; hacia atrás no se lanza nada.
#[test]
fn bowling_forgives_the_moment_but_not_the_direction() {
    let bowl = |off: f32, hz: f32| Take { grip: vec![(0.5, true), (off, false)], ..good(Gesture::Bowl) }.play(hz);
    for hz in RATES {
        for off in [1.36, 1.42, 1.5, 1.6, 1.75] {
            let p = bowl(off, hz);
            let [s] = p.throws()[..] else { panic!("{off} {hz}: {:?}", p.acts) };
            assert!((0.7..1.3).contains(&s.power) && s.side.abs() < 0.12 && s.spin.abs() < 0.15 && s.lift == 0.0, "{off} {hz}: {s:?}");
        }
        for off in [0.55, 1.0] {
            let p = bowl(off, hz);
            assert!(p.throws().is_empty() && p.acts.iter().any(|a| a.1 == Act::Drop), "{off} {hz}: {:?}", p.acts);
        }
        // Brazo cruzado hacia la derecha o hacia la izquierda, y muñeca que gira.
        let way = |x: f32| {
            let p = Take { grip: vec![(0.5, true), (1.46, false)], ..good(Gesture::Bowl) }.turn(Vec3::new(1.0, 0.0, x), &[(0.6, 0.0), (1.2, -0.8), (1.65, 1.2), (2.5, 0.2)]).play(hz);
            p.throws()[0].side
        };
        assert!(way(0.3) > 0.15 && way(-0.3) < -0.15, "{} {}", way(0.3), way(-0.3));
        let hook = good(Gesture::Bowl).wrist(&[(1.2, 0.0), (1.6, -0.9)]).play(hz).throws()[0];
        assert!(hook.spin < -0.25 && (0.6..1.3).contains(&hook.power), "{hook:?}");
    }
}

/// Más brazo, más fuerza; con la sensibilidad alta basta con menos.
#[test]
fn power_grows_with_the_arm_and_with_the_sensitivity() {
    let bowl = |k: f32, sensitivity: f32| {
        let trace = good(Gesture::Bowl).turn(Vec3::X, &[(0.6, 0.0), (1.2, -0.9 * k), (1.65, 1.3 * k), (2.5, 0.2)]).record(60.0);
        play(&trace, sensitivity).throws().first().map_or(0.0, |s| s.power)
    };
    let p = [0.35, 0.6, 0.8, 1.0].map(|k| bowl(k, 1.0));
    assert!(p.windows(2).all(|w| w[0] < w[1]) && p[0] > 0.2, "{p:?}");
    assert!(bowl(0.6, 1.5) > p[1] * 1.3);
}

#[test]
fn the_other_throws_have_height_and_side() {
    for hz in RATES {
        let one = |t: Take| {
            let p = t.play(hz);
            let [s] = p.throws()[..] else { panic!("{hz}: {:?}", p.acts) };
            s
        };
        let shot = one(good(Gesture::Hoop));
        assert!(shot.power > 0.6 && shot.lift > 0.5 && shot.side.abs() < 0.2, "{shot:?}");
        let pitch = one(good(Gesture::Pitch));
        assert!(pitch.power > 0.7 && pitch.side.abs() < 0.2, "{pitch:?}");
        let disc = one(good(Gesture::Disc));
        assert!(disc.power > 0.7 && disc.side.abs() < 0.6 && disc.spin.abs() < 0.2, "{disc:?}");
        // El disco inclinado a un lado se curva hacia ese lado.
        let tilted = |r: f32| one(good(Gesture::Disc).wrist(&[(0.9, r), (3.0, r)])).spin;
        assert!(tilted(0.4) * tilted(-0.4) < 0.0 && tilted(0.4).abs() > 0.4, "{} {}", tilted(0.4), tilted(-0.4));
    }
}

/// Sin balón en las manos: arriba es saltar y abajo, robar o botar.
#[test]
fn without_the_ball_a_shake_up_or_down_is_a_swing() {
    for hz in RATES {
        for way in [1.0, -1.0] {
            let p = Take::new(Gesture::Hoop, FLAT).hand(Vec3::Y * way, &[(0.7, 0.0), (0.95, 0.3), (1.05, 0.3), (1.6, 0.0)]).play(hz);
            assert!(matches!(p.swings()[..], [s] if s.lift == way), "{way} {hz}: {:?}", p.acts);
        }
    }
}

#[test]
fn the_bow_aims_where_the_phone_points_and_forgives_the_thumb() {
    let p = good(Gesture::Bow).play(60.0);
    let c = p.at(1.9);
    assert!(c.aim.x > 0.4 && c.aim.y > 0.2, "{:?}", c.aim);
    let [s] = p.throws()[..] else { panic!("{:?}", p.acts) };
    assert!(s.power == 1.0 && (s.side - c.aim.x).abs() < 0.08 && (s.lift - c.aim.y).abs() < 0.08, "{s:?} {:?}", c.aim);
    // Soltar enseguida no dispara.
    let quick = Take { grip: vec![(0.6, true), (0.75, false)], ..good(Gesture::Bow) }.play(60.0);
    assert!(quick.throws().is_empty() && quick.acts.iter().any(|a| a.1 == Act::Drop));
}

#[test]
fn the_blade_cuts_thrusts_and_blocks() {
    for hz in RATES {
        let cut = good(Gesture::Blade).play(hz);
        assert!(matches!(cut.swings()[..], [s] if s.side < -0.3 && s.lift < -0.3), "{hz}: {:?}", cut.acts);
        let thrust = Take::new(Gesture::Blade, FLAT).hand(Vec3::NEG_Z, &[(0.6, 0.0), (0.85, 0.45), (1.4, 0.0)]).play(hz);
        assert!(matches!(thrust.swings()[..], [s] if s.side.abs() < 0.35 && s.lift.abs() < 0.35 && s.power > 0.45), "{hz}: {:?}", thrust.acts);
        let block = good(Gesture::Blade).grip(0.5, 2.5).play(hz);
        assert!(block.swings().is_empty(), "{hz}: {:?}", block.acts);
    }
    // La hoja copia el móvil: de pie, hacia arriba.
    let up = Take::new(Gesture::Blade, stand()).turn(Vec3::X, &[(1.0, 0.0)]).play(60.0).at(1.0).blade * Vec3::NEG_Z;
    assert!(up.y > 0.98, "{up}");
}

/// Un golpe largo, un putt y arrepentirse a medias; de cara a la tele o de lado.
#[test]
fn golf_counts_the_backswing_and_the_way_down() {
    for hz in RATES {
        for axis in [Vec3::X, Vec3::Z, Vec3::NEG_Z] {
            let swing = |keys: &[(f32, f32)]| Take::new(Gesture::Golf, hang()).turn(axis, keys).play(hz);
            let full = swing(&[(0.8, 0.0), (1.6, -1.7), (1.7, -1.7), (2.15, 1.4), (2.6, 1.4), (3.6, 0.0)]);
            let [s] = full.swings()[..] else { panic!("{axis} {hz}: {:?}", full.acts) };
            assert!(s.power > 0.85 && s.side.abs() < 0.2, "{axis} {hz}: {s:?}");
            assert!(full.at(1.65).draw > 0.9 && full.at(0.7).draw < 0.1);
            let putt = swing(&[(0.8, 0.0), (1.3, -0.35), (1.4, -0.35), (1.8, 0.35), (2.6, 0.0)]);
            let [p] = putt.swings()[..] else { panic!("putt {axis} {hz}: {:?}", putt.acts) };
            assert!((0.05..0.45).contains(&p.power), "{axis} {hz}: {p:?}");
            let nothing = swing(&[(0.8, 0.0), (1.5, -1.0), (1.8, -1.0), (3.8, 0.0)]);
            assert!(nothing.swings().is_empty(), "{axis} {hz}: {:?}", nothing.acts);
        }
    }
}

/// Quien duda con el palo arriba golpea igual cuando se decide; un putt muy suave cuenta porque pasa
/// de la bola, y dejar el palo en la bola, al ritmo que sea, no.
#[test]
fn golf_waits_for_those_who_doubt_and_hears_the_softest_putt() {
    for hz in RATES {
        for axis in [Vec3::X, Vec3::Z, Vec3::NEG_Z] {
            // La postura de cada uno junto a la bola: colgando, o con el palo algo por delante.
            for hold in [hang(), hang() * Quat::from_rotation_x(0.35)] {
                let swing = |keys: &[(f32, f32)]| Take::new(Gesture::Golf, hold).turn(axis, keys).play(hz);
                for doubt in [0.5, 1.8, 3.0, 5.0] {
                    let p = swing(&[(0.8, 0.0), (1.7, -1.5), (1.7 + doubt, -1.5), (2.15 + doubt, 1.2), (3.6 + doubt, 0.0)]);
                    let [s] = p.swings()[..] else { panic!("duda {doubt} {axis} {hz}: {:?}", p.acts) };
                    assert!(s.power > 0.6, "duda {doubt} {axis} {hz}: {s:?}");
                }
                for (back, time) in [(0.5, 1.4), (0.35, 1.0), (0.28, 0.9)] {
                    let p = swing(&[(0.8, 0.0), (1.5, -back), (1.7, -back), (1.7 + time, back), (3.6 + time, 0.0)]);
                    let [s] = p.swings()[..] else { panic!("putt de {back} {axis} {hz}: {:?}", p.acts) };
                    assert!((0.05..0.25).contains(&s.power), "putt de {back} {axis} {hz}: {s:?}");
                }
                for time in [1.2, 1.8, 2.8] {
                    let p = swing(&[(0.8, 0.0), (1.5, -0.4), (1.8, -0.4), (1.8 + time, 0.0), (5.0, 0.0)]);
                    assert!(p.swings().is_empty(), "dejarlo en {time} {axis} {hz}: {:?}", p.acts);
                }
            }
        }
    }
}

/// Ni un mando descentrado ni un brazo flojo se tragan la bola; sin balanceo, sigue en la mano.
#[test]
fn a_bowl_never_vanishes() {
    for hz in RATES {
        for drift in [0.6, 1.2, 1.57, -1.57, 2.4, PI] {
            let p = Take { drift, ..good(Gesture::Bowl) }.play(hz);
            assert!(matches!(p.throws()[..], [s] if s.power > 0.6), "girado {drift} {hz}: {:?}", p.acts);
        }
        for k in [0.15, 0.2, 0.3] {
            let p = good(Gesture::Bowl).turn(Vec3::X, &[(0.6, 0.0), (1.2, -0.9 * k), (1.65, 1.3 * k), (2.5, 0.2 * k)]).play(hz);
            assert!(matches!(p.throws()[..], [s] if (LIMP..0.45).contains(&s.power) && s.side.abs() < 0.4), "flojo {k} {hz}: {:?}", p.acts);
        }
        for drift in [0.0, 1.57] {
            for off in [0.55, 1.0] {
                let p = Take { drift, grip: vec![(0.5, true), (off, false)], ..good(Gesture::Bowl) }.play(hz);
                assert!(p.throws().is_empty() && p.acts.iter().any(|a| a.1 == Act::Drop), "{drift} {off} {hz}: {:?}", p.acts);
            }
        }
    }
}

/// La deriva del giroscopio se corrige sola en las pausas, poco a poco; jugando, o con el móvil
/// mirando a otro lado, el centro no se toca.
#[test]
fn pauses_take_the_drift_away() {
    let aim = |drift: f32, gesture: Option<Gesture>, seconds: f32| {
        let trace = Take { drift, ..Take::new(Gesture::Racket, FLAT) }.turn(Vec3::X, &[(seconds, 0.0)]).record(60.0);
        let (mut t, mut c, mut out) = (Tracker::default(), Control::default(), vec![]);
        for (k, m) in trace.samples.iter().enumerate() {
            if k == 24 {
                t.center();
            }
            let s = Sample::from_phone(m, |s| t.clock(s)).unwrap();
            t.feed(s, gesture, 1.0, &mut c, &mut out);
        }
        let way = t.blade() * Vec3::NEG_Z;
        f32::atan2(-way.x, -way.z)
    };
    for drift in [0.15, -0.15, 0.3] {
        assert!(aim(drift, None, 5.0).abs() < 0.03, "{drift}: {}", aim(drift, None, 5.0));
        assert!((aim(drift, None, 2.0) - drift).abs() < 0.2, "de golpe no");
        assert!((aim(drift, Some(Gesture::Racket), 5.0) - drift).abs() < 0.02, "jugando no");
    }
    assert!((aim(0.8, None, 5.0) - 0.8).abs() < 0.02);
}

#[test]
fn punches_need_no_turn_and_go_where_the_fist_goes() {
    for hz in RATES {
        let jab = good(Gesture::Punch).play(hz);
        assert!(matches!(jab.swings()[..], [s] if s.side.abs() < 0.35 && s.power > 0.45), "{hz}: {:?}", jab.acts);
        // Uno-dos rápido con el mismo brazo.
        let two = Take::new(Gesture::Punch, stand()).hand(Vec3::NEG_Z, &[(0.6, 0.0), (0.85, 0.48), (1.2, 0.0), (1.3, 0.0), (1.55, 0.48), (1.95, 0.0)]).play(hz);
        assert_eq!(two.swings().len(), 2, "{hz}: {:?}", two.acts);
        let hook = |way: f32| {
            let p = Take::new(Gesture::Punch, FLAT).turn(Vec3::Y, &[(0.6, 0.0), (0.95, -0.7 * way), (1.2, 0.9 * way), (1.9, 0.0)]).play(hz);
            let [s] = p.swings()[..] else { panic!("{way} {hz}: {:?}", p.acts) };
            s.side
        };
        assert!(hook(1.0) < -0.5 && hook(-1.0) > 0.5, "{hz}: {} {}", hook(1.0), hook(-1.0));
        let guard = good(Gesture::Punch).grip(0.5, 1.6).play(hz);
        assert!(guard.swings().is_empty(), "{hz}: {:?}", guard.acts);
    }
}

/// Remar: alternas o dos seguidas por el mismo lado.
#[test]
fn paddling_works_on_either_side() {
    for hz in RATES {
        for hold in [FLAT, stand()] {
            let row = |keys: &[(f32, f32)]| Take::new(Gesture::Canoe, hold).turn(Vec3::NEG_Z, keys).play(hz).sides();
            assert_eq!(row(&[(0.6, 0.0), (1.0, 0.5), (1.5, -0.5), (2.0, 0.5), (2.5, -0.5), (2.9, 0.0)]), "DIDI", "{hz}");
            assert_eq!(row(&[(0.6, 0.0), (0.9, 0.5), (1.2, 0.0), (1.5, 0.5), (1.8, 0.0), (2.1, -0.5), (2.5, 0.0)]), "DDI", "{hz}");
        }
    }
}

/// Pedalear mientras se gira: las pedaladas siguen y el manillar se nota.
#[test]
fn pedalling_goes_on_while_steering() {
    for hz in RATES {
        let mut keys = vec![(0.6, 0.0)];
        keys.extend((0..14).map(|k| (0.85 + 0.27 * k as f32, 0.35 + if k % 2 == 0 { 0.28 } else { -0.28 })));
        let p = Take::new(Gesture::Pedal, FLAT).turn(Vec3::NEG_Z, &keys).play(hz);
        let sides = p.sides();
        assert!(sides.len() >= 12 && !sides.contains("DD") && !sides.contains("II"), "{hz}: {sides}");
        assert!(p.at(4.2).wheel > 0.4, "{hz}: {}", p.at(4.2).wheel);
        assert!(good(Gesture::Pedal).play(hz).at(2.3).wheel.abs() < 0.3);
    }
}

#[test]
fn leaning_works_flat_upright_and_sideways() {
    for hold in [FLAT, stand(), Quat::from_rotation_x(0.7), across(), stand() * Quat::from_rotation_y(-FRAC_PI_2)] {
        for g in [Gesture::Board, Gesture::FlyBody, Gesture::FlyPlane] {
            let lean = |axis: Vec3| Take::new(g, hold).turn(axis, &[(0.7, 0.0), (1.2, 0.45), (2.0, 0.45)]).play(60.0).at(1.8).lean;
            let (right, left, ahead, back) = (lean(Vec3::NEG_Z), lean(Vec3::Z), lean(Vec3::NEG_X), lean(Vec3::X));
            assert!(right.x > 0.5 && left.x < -0.5 && right.y.abs() < 0.3, "{hold} {g:?}: {right} {left}");
            assert!(ahead.y > 0.5 && back.y < -0.5 && ahead.x.abs() < 0.2, "{hold} {g:?}: {ahead} {back}");
        }
    }
}

#[test]
fn the_wheel_turns_with_either_side_up() {
    for side in [-1.0, 1.0] {
        let still = stand() * Quat::from_rotation_y(side * FRAC_PI_2);
        assert!(wheel(still, true, 0.0).abs() < 0.02);
        let right = Quat::from_rotation_z(-25f32.to_radians()) * still;
        assert!((wheel(right, true, 0.0) - 0.5).abs() < 0.05, "{}", wheel(right, true, 0.0));
        let p = Take::new(Gesture::Handlebar, still).turn(Vec3::NEG_Z, &[(0.7, 0.0), (1.1, 0.5), (2.0, 0.5)]).play(60.0);
        assert!(p.at(1.8).wheel > 0.4 && p.at(0.6).wheel.abs() < 0.05, "{side}: {}", p.at(1.8).wheel);
    }
    let flat = Take::new(Gesture::Handlebar, FLAT).turn(Vec3::NEG_Z, &[(0.7, 0.0), (1.1, 0.5), (2.0, 0.5)]).play(60.0);
    assert!(flat.at(1.8).wheel > 0.4);
}

#[test]
fn centring_removes_the_compass_heading() {
    let p = Take { compass: 1.3, ..Take::new(Gesture::Bow, FLAT) }.turn(Vec3::NEG_Y, &[(0.7, 0.0), (1.0, 0.2), (1.6, 0.2)]).play(60.0);
    let aim = p.at(1.5).aim;
    assert!(aim.x > 0.3 && aim.y.abs() < 0.1 && p.at(0.6).aim.length() < 0.08, "{aim} {}", p.at(0.6).aim);
}

/// Mientras el dedo está en una palanca, los sensores no la pisan; al soltarla, vuelven.
#[test]
fn the_finger_wins_while_it_is_down() {
    let trace = good(Gesture::FlyPlane).record(60.0);
    let (mut t, mut c, mut out) = (Tracker::default(), Control::default(), vec![]);
    for (k, m) in trace.samples.iter().enumerate() {
        if k == 80 {
            t.finger(true);
            touch::stick(Vec2::new(0.0, 1.0), &mut c);
        }
        let s = Sample::from_phone(m, |s| t.clock(s)).unwrap();
        t.feed(s, Some(Gesture::FlyPlane), 1.0, &mut c, &mut out);
        if k == 85 {
            assert_eq!(c.lean, Vec2::Y);
            t.finger(false);
        }
    }
    assert!(c.lean.x < -0.4);
}

/// Un lote perdido, un reloj que retrocede, basura o muestras repetidas no rompen nada.
#[test]
fn gaps_rubbish_and_odd_clocks_are_survived() {
    let good = good(Gesture::Racket).record(60.0);
    let count = |samples: Vec<[f64; 11]>| play(&Trace { samples, events: vec![], ..good.clone() }, 1.0).swings().len();
    let shift = |by: f64| good.samples.iter().map(move |m| { let mut m = *m; m[0] += by; m });
    assert_eq!(count(good.samples.iter().flat_map(|m| [*m, *m]).collect()), 1, "repetidas");
    assert_eq!(count(shift(0.0).chain(shift(-3000.0)).collect()), 2, "otro reloj");
    assert_eq!(count(shift(0.0).chain(shift(700.0)).chain(shift(5000.0)).chain(shift(1.8e9)).collect()), 4, "horas después");
    let holes = good.samples.iter().enumerate().filter(|(k, _)| !(20..45).contains(k)).map(|(_, m)| *m);
    assert_eq!(count(holes.collect()), 1, "hueco antes del golpe");
    let odd = [[f64::NAN; 11], [f64::INFINITY; 11], [0.0; 11], [1e300; 11], [-1.0; 11]];
    let mixed: Vec<_> = good.samples.iter().enumerate().flat_map(|(k, m)| [*m, odd[k % 5]]).collect();
    let p = play(&Trace { samples: mixed, ..good.clone() }, 1.0);
    assert!(p.controls.iter().all(|(_, c)| c.blade.is_finite() && c.aim.is_finite() && c.lean.is_finite() && c.wheel.is_finite()));
}

/// Frecuencia por el reloj del móvil y retraso por encima del envío más rápido.
#[test]
fn the_signal_is_measured() {
    for hz in RATES {
        let (mut t, mut c, mut out) = (Tracker::default(), Control::default(), vec![]);
        for m in good(Gesture::Racket).record(hz).samples {
            let s = Sample::from_phone(&m, |s| t.clock(s)).unwrap();
            t.feed(s, None, 1.0, &mut c, &mut out);
            t.tick(1.0 / hz);
        }
        assert!((t.signal.rate / hz - 1.0).abs() < 0.03 && (t.signal.arrivals / hz - 1.0).abs() < 0.06, "{hz}: {:?}", t.signal);
        t.tick(1.5);
        assert_eq!(t.signal.rate, 0.0);
    }
    let mut t = Tracker { signal: Signal { rtt: Some(0.02), ..default() }, ..default() };
    for k in 0..100 {
        let (at, late) = (k as f64 / 20.0, if k == 99 { 0.08 } else { 0.0 });
        t.arrive(900.0 + at, at + late, at + late);
    }
    assert!((t.signal.delay - 0.09).abs() < 0.004, "{}", t.signal.delay);
}

/// De los ejes del navegador a los de la escena, ida y vuelta.
#[test]
fn phone_axes_become_scene_axes() {
    // Plano, el borde superior a la tele: x derecha, y hacia la tele, z arriba.
    let m = [1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    let s = Sample::from_phone(&m, |t| t as f32).unwrap();
    assert_eq!((s.q, s.spin, s.accel), (Quat::IDENTITY, Vec3::new(1.0, 3.0, -2.0), Vec3::new(4.0, 6.0, -5.0)));
    assert_eq!(s.to_phone(), m);
    // `beta` = 90° (giro en su x) lo pone de pie; `alpha` (en su z) lo gira hacia la izquierda.
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let turned = |x, y, z| Sample::from_phone(&[1.0, x, y, z, h, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], |_| 0.0).unwrap().q * Vec3::NEG_Z;
    assert!(turned(h, 0.0, 0.0).distance(Vec3::Y) < 1e-3);
    assert!(turned(0.0, 0.0, h).distance(Vec3::NEG_X) < 1e-3);
}

// ---------------------------------------------------------------- la raqueta

/// Un golpe de manual, cuyo punto más rápido cae en el segundo 1.25.
fn shot(forehand: bool, aim: f32) -> Take {
    Tennis { forehand, aim, wide: 2.1, time: 0.3, climb: 0.1, off: 0.0, hold: FLAT, roll: 0.1 }.take()
}

/// Golpes de tenis de gente distinta: por qué lado, cuánto abre el brazo, lo rápido que va, si sube o
/// baja, cómo tiene puesto el móvil y cuánto se pasa de donde quería.
struct Tennis {
    forehand: bool,
    /// Adónde quiere mandar la bola, de −1 a 1.
    aim: f32,
    wide: f32,
    time: f32,
    climb: f32,
    off: f32,
    hold: Quat,
    roll: f32,
}

impl Tennis {
    /// Un golpe recto pasa por lo más rápido con la raqueta aún algo abierta hacia su lado.
    fn take(&self) -> Take {
        let hand = if self.forehand { 1.0 } else { -1.0 };
        let middle = -0.35 * hand - 0.6 * self.aim + self.off;
        let axis = Vec3::new(self.climb, hand, 0.0).normalize();
        let (from, to) = (middle * hand - self.wide * 0.5, middle * hand + self.wide * 0.5);
        let (start, end) = (1.1, 1.1 + self.time);
        Take::new(Gesture::Racket, self.hold).turn(axis, &[(0.5, 0.0), (start, from), (end, to), (end + 0.15, to), (end + 0.9, 0.0)]).wrist(&[(start, 0.0), (end, self.roll), (end + 0.9, 0.0)])
    }
}

fn crowd(seed: u32, n: usize) -> Vec<Tennis> {
    let mut seed = seed;
    let mut luck = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 23) as f32 - 1.0
    };
    (0..n).map(|k| Tennis {
        forehand: k % 2 == 0,
        aim: [-1.0, 0.0, 1.0][k / 2 % 3],
        wide: 1.9 + 0.5 * luck(),
        time: 0.30 + 0.07 * luck(),
        climb: 0.3 * luck(),
        off: 0.15 * luck(),
        hold: FLAT * Quat::from_rotation_z(0.7 * luck()) * Quat::from_rotation_x(0.25 * luck()),
        roll: 0.4 * luck(),
    }).collect()
}

/// La bola va al lado al que se lleva el golpe, sea quien sea y vaya el móvil como vaya.
#[test]
fn a_tennis_shot_goes_where_the_arm_sends_it() {
    let mut table = [[0; 3]; 3];
    let (mut lost, mut slow) = (0, vec![]);
    for (hz, seed) in [(60.0, 5), (60.0, 77), (100.0, 9), (30.0, 21)] {
        for t in crowd(seed, 120) {
            let p = t.take().play(hz);
            let [s] = p.swings()[..] else { lost += 1; continue };
            let went = if s.side < -0.3 { 0 } else if s.side > 0.3 { 2 } else { 1 };
            table[(t.aim + 1.0) as usize][went] += 1;
            slow.push(s.ago * 1000.0);
        }
    }
    slow.sort_by(f32::total_cmp);
    let right: i32 = (0..3).map(|i| table[i][i]).sum();
    let all: i32 = table.iter().flatten().sum();
    let crossed = table[0][2] + table[2][0];
    println!("aciertos {right} de {all}; filas izquierda, recto y derecha: {table:?}; {lost} sin un único golpe; se sabe {:.0} ms después del pico (95 %: {:.0})", slow[slow.len() / 2], slow[slow.len() * 95 / 100]);
    assert!(right as f32 > 0.85 * all as f32 && crossed == 0 && lost <= 480 / 50, "{table:?} {lost}");
}

/// La raqueta de la tele va con la mano y no detrás: lo que se adelanta compensa lo que tarda la red.
#[test]
fn the_racket_keeps_up_with_the_hand() {
    for net in [0.008f32, 0.02, 0.04] {
        let (mut with, mut without) = (vec![], vec![]);
        for t in crowd(3, 24) {
            let take = t.take();
            let trace = take.record(60.0);
            let (mut k, mut c, mut out) = (Tracker::default(), Control::default(), vec![]);
            let mut next = 0;
            // La tele, a 60; los datos llegan tras `net`, con su desorden.
            for frame in 0..(take.end() * 60.0) as usize {
                let now = (frame as f32 + 0.37) / 60.0;
                k.tick(1.0 / 60.0);
                while next < trace.samples.len() && next as f32 / 60.0 + net + 0.004 * (next % 3) as f32 <= now {
                    let m = &trace.samples[next];
                    k.arrive(m[0], m[0] + (net + 0.004 * (next % 3) as f32) as f64, 5000.0 + now as f64);
                    k.signal.rtt = Some(2.0 * net);
                    if let Some(s) = Sample::from_phone(m, |s| k.clock(s)) { k.feed(s, Some(Gesture::Racket), 1.0, &mut c, &mut out) }
                    if next == 24 { k.center() }
                    next += 1;
                }
                if now < 1.1 || now > 1.1 + t.time { continue }
                let real = take.pose(now).0;
                let zero = k.zero.unwrap();
                let (Some((q, _)), Some(f)) = (k.now(), k.frames.back()) else { continue };
                with.push((zero * real * Vec3::NEG_Z).angle_between(q * Vec3::NEG_Z).to_degrees());
                without.push((zero * real * Vec3::NEG_Z).angle_between(f.blade * Vec3::NEG_Z).to_degrees());
            }
        }
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        println!("red {:.0} ms: en pleno golpe, la raqueta va a {:.1} grados de la mano; sin adelantarla, a {:.1}", net * 1000.0, mean(&with), mean(&without));
        assert!(mean(&with) < 0.4 * mean(&without), "{net}");
    }
}

// ---------------------------------------------------------------- trazas en archivo

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/traces")
}

/// Cada traza de `tests/traces` da el gesto de su etiqueta. Basta con dejar ahí el archivo.
#[test]
fn recorded_traces_give_their_gesture() {
    let mut seen = 0;
    let mut bad = vec![];
    for path in std::fs::read_dir(folder()).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "json")) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let trace: Trace = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(trace.formato == FORMAT && (1..=2).contains(&trace.version), "{name}");
        assert!(trace.samples.len() > 10, "{name}: vacía");
        let played = play(&trace, 1.0);
        if let Err(e) = check(&trace, &played) {
            bad.push(format!("{name}: {e}"));
        }
        if trace.gesture == Gesture::Racket && let Some(way) = trace.way {
            let all = played.swings();
            println!("{name} ({}): {} de {} hacia {way:?} {:.2?}", trace.stroke.as_deref().unwrap_or("sin decir"), all.iter().filter(|s| way.fits(s.side, s.lift, 0.3)).count(), all.len(), all.iter().map(|s| s.side).collect::<Vec<_>>());
        }
        seen += 1;
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(seen >= Gesture::ALL.len());
}

/// Vuelve a escribir las trazas de ejemplo: `cargo test write_synthetic_traces -- --ignored`.
#[test]
#[ignore = "escribe en tests/traces"]
fn write_synthetic_traces() {
    std::fs::create_dir_all(folder()).unwrap();
    let write = |name: String, trace: Trace| std::fs::write(folder().join(name), serde_json::to_string(&trace).unwrap() + "\n").unwrap();
    for g in Gesture::ALL {
        let label = serde_json::to_value(g).unwrap().as_str().unwrap().to_string();
        write(format!("sintetica-{label}.json"), labelled(g, 60.0));
    }
    for (stroke, forehand) in [("derecha", true), ("reves", false)] {
        for (side, aim, way) in [("izquierda", -1.0, Way::Left), ("recto", 0.0, Way::Straight), ("derecha", 1.0, Way::Right)] {
            write(format!("sintetica-racket-{stroke}-{side}.json"), Trace { way: Some(way), stroke: Some(if forehand { "forehand" } else { "backhand" }.into()), ..shot(forehand, aim).record(60.0) });
        }
    }
    let idle = Take { tremor: 0.015, ..Take::new(Gesture::Racket, FLAT) }.turn(Vec3::X, &[(0.8, 0.0), (2.2, 0.5), (3.8, 0.0)]);
    write("sintetica-nada-racket.json".into(), Trace { none: true, ..idle.record(60.0) });
}
