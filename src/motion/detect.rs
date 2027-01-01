//! Detectores de gestos: funciones puras de una serie de muestras a `Act` y `Control`.
//!
//! Todo se mide en los ejes de la escena, con el giro horizontal que tenía el móvil al centrarlo
//! como cero: da igual cómo se agarre o hacia dónde quede la pantalla. Los umbrales son
//! velocidades, ángulos y segundos, nunca «tantas muestras»: valen igual a 30 Hz que a 120.
//!
//! - Golpes (`strike`): un máximo de velocidad. Uno flojo espera un instante por si era solo el
//!   brazo cogiendo impulso; y la vuelta del brazo tras golpear no cuenta.
//! - Golf (`golf`): el ángulo desde la bola, atrás y de vuelta.
//! - Lanzamientos (`release`): lo más rápido de los últimos instantes antes de soltar el botón.
//! - Empujones (puñetazo, tirón, tiro a canasta): la velocidad de la mano, sumando aceleración.
//! - Paladas y pedaladas: la inclinación del móvil hacia un lado y hacia el otro.

use std::collections::VecDeque;
use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use super::{Act, Control, Gesture, Pose, Sample, Side, Signal, Source, Swing};

/// Segundos de movimiento que se recuerdan.
const MEMORY: f32 = 1.2;
/// Un hueco así de largo entre muestras corta el gesto que hubiera a medias.
const GAP: f32 = 0.25;
/// Fracción del gesto pleno a partir de la que empieza a ser un golpe.
const START: f32 = 0.3;
/// Un puñetazo corto apenas mueve la mano: se cuenta desde menos.
const JAB: f32 = 0.22;
/// Con esta fuerza ya no puede ser el brazo cogiendo impulso.
const FIRM: f32 = 0.6;
/// Lo que espera un golpe flojo, parada ya la mano, por si detrás viene el bueno. Si empieza a
/// volver con ganas se espera más, hasta `LONGEST` desde el golpe.
const HOLD: f32 = 0.16;
const LONGEST: f32 = 0.55;
/// Lo que hay que haber echado atrás la mano justo antes, en radianes y en metros, para saber que
/// un golpe flojo es el golpe y no el impulso: entonces se da sin esperar.
const WOUND: (f32, f32) = (0.2, 0.06);
/// Nadie golpea dos veces en menos tiempo.
const REST: f32 = 0.25;
/// Durante este rato, lo que vaya en sentido contrario es el brazo que vuelve, salvo que sea
/// casi tan fuerte como el golpe.
const REBOUND: f32 = 1.1;
/// Lo que tarda en olvidarse la velocidad de la mano, que se suma de la aceleración.
const FADE: f32 = 0.35;
/// Golf: segundos quieto lejos de la bola para dar por hecho que se empieza desde otro sitio. Con el
/// palo claramente más bajo que antes, pronto: aquello no era la bola. Si no, hay que dejar dudar a
/// quien se ha parado con el palo arriba.
const MOVED: f32 = 1.6;
const DOUBT: f32 = 6.0;
/// Deriva del giroscopio en las pausas: hasta dónde se corrige y cuánto por segundo, en radianes.
/// Más allá no es deriva: es que la persona mira a otro lado.
const DRIFT: (f32, f32) = (0.35, 0.1);
/// Fuerza de la bola más floja que aún sale de la mano.
const LIMP: f32 = 0.12;
/// Lo más que se adelanta la raqueta a la última muestra, en segundos.
const AHEAD: f32 = 0.06;
/// Tenis. Adónde apunta el móvil, en radianes hacia el lado de la raqueta, en mitad de un golpe que va
/// recto; y lo que hay que adelantar o atrasar ese barrido para mandar la bola a una esquina.
const SQUARE: f32 = 0.35;
const CORNER: f32 = 0.55;
/// Si se suelta el botón con el brazo aún acelerando, se espera esto a ver hasta dónde llega.
const LATE: f32 = 0.1;

/// Velocidad angular de un gesto pleno, en rad/s, con sensibilidad 1. Un balanceo de bolos es un
/// péndulo lento; un swing de bate, casi el doble de rápido.
fn full(g: Gesture) -> f32 {
    match g {
        Gesture::Bowl => 8.5,
        Gesture::Hoop => 8.0,
        Gesture::Paddle => 9.0,
        Gesture::Golf | Gesture::Disc | Gesture::Blade => 11.0,
        Gesture::Racket | Gesture::Pitch => 13.0,
        _ => 14.0,
    }
}

/// Una muestra con lo que se deduce de ella.
#[derive(Clone, Copy)]
struct Frame {
    t: f32,
    /// Orientación desde el centro.
    blade: Quat,
    /// Velocidad angular en los ejes del móvil y en los de la escena.
    spin: Vec3,
    turn: Vec3,
    /// Velocidad de la mano, en m/s. Es una estimación: se va olvidando.
    vel: Vec3,
    aim: Vec2,
}

/// Lo más alto de un golpe.
#[derive(Clone, Copy)]
struct Peak {
    top: f32,
    at: f32,
    dir: Vec3,
    /// Ha sido un empujón recto, no un giro.
    thrust: bool,
}

impl Peak {
    fn against(&self, o: &Peak) -> bool {
        self.thrust == o.thrust && self.dir.dot(o.dir) < -0.2
    }

    /// Podría ser el brazo que vuelve de `o`. De un tajo a una estocada no se sabe, así que sí.
    fn returns(&self, o: &Peak) -> bool {
        self.thrust != o.thrust || self.against(o)
    }
}

/// Swing de golf: desde dónde se empezó, cuánto se ha echado atrás y lo rápido que baja.
#[derive(Default)]
struct Golf {
    /// El palo quieto junto a la bola.
    address: Option<Quat>,
    still: f32,
    axis: Vec3,
    /// Lo más atrás que ha llegado, en radianes.
    back: f32,
    /// Velocidad máxima y cuándo, al echarlo atrás y al bajar.
    rise: (f32, f32),
    fall: Option<(f32, f32)>,
}

/// Qué cantos del móvil quedan a la derecha y al frente. Así la inclinación sale igual con el
/// móvil plano, de pie o apaisado.
#[derive(Clone, Copy)]
struct Axes {
    side: Vec3,
    front: Vec3,
    /// Altura del canto de delante que cuenta como «recto»: la postura cómoda de cada uno.
    level: f32,
    /// Segundos que lleva otro canto mejor puesto.
    doubt: f32,
}

const EDGES: [Vec3; 6] = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];

impl Axes {
    fn new(blade: Quat) -> Self {
        let most = |way: Vec3, but: Vec3| EDGES.into_iter().filter(|e| e.dot(but).abs() < 0.5).max_by(|a, b| (blade * *a).dot(way).total_cmp(&(blade * *b).dot(way))).unwrap_or(Vec3::X);
        let side = most(Vec3::X, Vec3::ZERO);
        let front = most(Vec3::NEG_Z, side);
        Self { side, front, level: height(blade * front), doubt: 0.0 }
    }

    /// Cambia de cantos solo con otra postura clara y sostenida, no a mitad de una inclinación.
    fn follow(&mut self, blade: Quat, speed: f32, dt: f32) {
        let new = Self::new(blade);
        let better = |a: Vec3, b: Vec3, way: Vec3| (blade * b).dot(way) - (blade * a).dot(way) > 0.25;
        let moved = better(self.side, new.side, Vec3::X) && height(blade * new.side).abs() < 0.45 || better(self.front, new.front, Vec3::NEG_Z);
        self.doubt = if moved && speed < 2.0 { self.doubt + dt } else { 0.0 };
        if self.doubt > 0.3 {
            let lean = self.level - height(blade * self.front);
            *self = Self { level: (new.level + lean).clamp(-1.0, 1.0), ..new };
        }
    }

    /// Inclinación a la derecha y hacia delante, en radianes.
    fn tilt(&self, blade: Quat) -> Vec2 {
        Vec2::new(-height(blade * self.side), self.level - height(blade * self.front))
    }
}

/// Ángulo de una dirección sobre el horizonte.
fn height(v: Vec3) -> f32 {
    v.y.clamp(-1.0, 1.0).asin()
}

/// Sigue el móvil de un jugador.
#[derive(Default)]
pub struct Tracker {
    frames: VecDeque<Frame>,
    last: Option<Sample>,
    /// Giro que lleva la dirección del móvil al centrarlo hacia la tele.
    zero: Option<Quat>,
    /// Canto que señala y a qué altura estaba al centrar.
    pointer: Option<(Vec3, f32)>,
    axes: Option<Axes>,
    vel: Vec3,
    /// Gesto que se buscaba en la muestra anterior.
    gesture: Option<Gesture>,

    peak: Option<Peak>,
    /// Golpe flojo a la espera, y hasta cuándo.
    weak: Option<(Peak, f32)>,
    /// Último golpe dado.
    done: Option<Peak>,
    /// La mano ha parado desde el último golpe.
    armed: bool,
    golf: Golf,
    /// Hasta cuándo no se admite otro empujón.
    rest: f32,
    /// Paladas y pedaladas: último lado, inclinación media y extremo desde el que se cuenta.
    side: Option<Side>,
    mean: f32,
    extreme: f32,

    /// Cuándo se ha cogido y cuándo se ha soltado el botón, si aún no se sabe con qué fuerza.
    grabbed: f32,
    loose: Option<(Gesture, f32)>,
    /// Segundos quieto en una pausa de la partida.
    calm: f32,
    /// Segundos que manda el dedo sobre lo que diga la inclinación.
    finger: f32,

    /// Cero del reloj del móvil, para no perder precisión tras horas de partida.
    epoch: Option<f64>,
    /// Lo que va el reloj del PC por delante, viendo solo las muestras que menos han tardado.
    offset: Option<f64>,
    arrivals: (u32, f32),
    /// Cuándo llegó al PC lo último que aún no se ha visto moverse en la tele.
    pub arrived: Option<std::time::Instant>,
    pub signal: Signal,
}

impl Tracker {
    /// Guarda la orientación actual como cero: el móvil apunta a la tele.
    pub fn center(&mut self) {
        let Some(s) = self.last else { return };
        // El propio toque mueve un poco el móvil: vale cómo estaba justo antes.
        let old = self.zero.unwrap_or(Quat::IDENTITY);
        let blade = self.frames.iter().rev().find(|f| s.t - f.t >= 0.1).or(self.frames.front()).map(|f| f.blade);
        self.set_zero(blade.map_or(s.q, |b| old.inverse() * b));
        self.signal.centered = true;
    }

    fn set_zero(&mut self, q: Quat) {
        let zero = yaw_of(q).inverse();
        let blade = zero * q;
        let edge = pointer(blade);
        (self.zero, self.pointer, self.axes) = (Some(zero), Some((edge, height(blade * edge))), Some(Axes::new(blade)));
        self.halt();
    }

    /// Olvida el gesto a medias.
    fn halt(&mut self) {
        self.frames.clear();
        self.vel = Vec3::ZERO;
        (self.peak, self.weak, self.done, self.armed, self.side) = (None, None, None, false, None);
        (self.golf, self.rest, self.mean, self.extreme, self.loose) = (default(), f32::MIN, 0.0, 0.0, None);
    }

    /// Empieza de nuevo con otra actividad, sin olvidar el centro.
    pub fn reset(&mut self) {
        self.halt();
        self.gesture = None;
    }

    /// El móvil se ha ido: no queda ni centro ni señal.
    pub fn forget(&mut self) {
        *self = default();
    }

    /// Un corte de red: el gesto a medias se pierde, pero el móvil sigue apuntando adonde apuntaba.
    pub fn resume(&mut self) {
        *self = Self { zero: self.zero, pointer: self.pointer, axes: self.axes, signal: Signal { centered: self.signal.centered, ..default() }, ..default() };
    }

    /// El dedo está en una palanca de la pantalla: manda él. Al soltarla, vuelven los sensores.
    pub fn finger(&mut self, down: bool) {
        self.finger = if down { 0.5 } else { 0.0 };
    }

    pub fn tick(&mut self, dt: f32) {
        self.finger = (self.finger - dt).max(0.0);
        let (n, t) = &mut self.arrivals;
        *t += dt;
        if *t >= 1.0 {
            self.signal.arrivals = *n as f32 / *t;
            (*n, *t) = (0, 0.0);
        }
        if let Some(q) = &mut self.signal.quiet {
            *q += dt;
            if *q > 1.0 {
                self.signal.rate = 0.0;
            }
        }
    }

    /// Ha llegado un lote cuya última muestra es de `t` (reloj del móvil). `arrived` y `now`, en
    /// el del PC: cuándo llegó y cuándo se lee.
    pub fn arrive(&mut self, t: f64, arrived: f64, now: f64) {
        let gap = arrived - t;
        // Los relojes se separan muy poco a poco: el mínimo se deja ir con ellos.
        let base = self.offset.filter(|o| (gap - o).abs() < 5.0).map_or(gap, |o| (o + 0.00002).min(gap));
        self.offset = Some(base);
        let half = self.signal.rtt.unwrap_or(0.03) as f64 / 2.0;
        self.signal.delay = (half + (gap - base) + (now - arrived).max(0.0)).clamp(0.0, 1.0) as f32;
    }

    /// Hora del móvil como la guardan las muestras.
    pub fn clock(&mut self, t: f64) -> f32 {
        let epoch = *self.epoch.get_or_insert(t);
        if (t - epoch).abs() < 600.0 {
            return (t - epoch) as f32;
        }
        // Se corre el cero, y con él todo lo apuntado.
        let shift = self.last.map_or(0.0, |l| l.t);
        let moved = epoch + shift as f64;
        let near = (t - moved).abs() < 600.0;
        self.epoch = Some(if near { moved } else { t });
        if near {
            self.frames.iter_mut().for_each(|f| f.t -= shift);
            self.last.iter_mut().for_each(|l| l.t -= shift);
            [&mut self.peak, &mut self.done].into_iter().flatten().for_each(|p| p.at -= shift);
            self.weak.iter_mut().for_each(|(p, until)| (p.at, *until) = (p.at - shift, *until - shift));
            self.golf.rise.1 -= shift;
            self.golf.fall.iter_mut().for_each(|f| f.1 -= shift);
            self.loose.iter_mut().for_each(|l| l.1 -= shift);
            (self.rest, self.grabbed) = (self.rest - shift, self.grabbed - shift);
        } else {
            self.last = None;
            self.halt();
        }
        (t - self.epoch.unwrap_or(t)) as f32
    }

    /// Orientación respecto al centro.
    #[allow(dead_code)]
    pub fn blade(&self) -> Quat {
        self.frames.back().map_or(Quat::IDENTITY, |f| f.blade)
    }

    /// Cómo está el móvil en este mismo instante, y a cuántos rad/s gira: la última muestra, llevada
    /// hacia delante lo que ha tardado en llegar. `None` si ya no llegan.
    pub fn now(&self) -> Option<(Quat, f32)> {
        let (f, quiet) = (self.frames.back()?, self.signal.quiet?);
        (quiet < GAP).then(|| ((f.blade * Quat::from_scaled_axis(f.spin * (self.signal.delay + quiet).min(AHEAD))).normalize(), f.spin.length()))
    }

    /// Añade una muestra y deja en `out` lo que haya ocurrido con ella. `sensitivity`: 1 lo
    /// normal, más para quien hace gestos pequeños.
    pub fn feed(&mut self, s: Sample, gesture: Option<Gesture>, sensitivity: f32, control: &mut Control, out: &mut Vec<Act>) {
        let mut dt = 0.0;
        if let Some(last) = self.last {
            dt = s.t - last.t;
            if dt < -0.5 {
                // El reloj del móvil ha vuelto atrás: otra página u otra sesión.
                self.halt();
                dt = 0.0;
            } else if dt <= 0.0 {
                return;
            } else {
                let rate = 1.0 / dt.max(1e-3);
                self.signal.rate = if self.signal.rate == 0.0 { rate } else { 1.0 / (1.0 / self.signal.rate + (dt - 1.0 / self.signal.rate) * 0.08) };
                if dt > GAP {
                    self.halt();
                    dt = 0.0;
                }
            }
        }
        self.last = Some(s);
        self.arrivals.0 += 1;
        if self.zero.is_none() {
            // Aún sin centrar: se empieza a contar desde aquí.
            self.set_zero(s.q);
        }
        let blade = (self.zero.unwrap_or(Quat::IDENTITY) * s.q).normalize();
        let axes = self.axes.get_or_insert_with(|| Axes::new(blade));
        axes.follow(blade, s.spin.length(), dt);
        if gesture != self.gesture {
            // Acaba de encenderse el mando: lo que ya se movía no cuenta, y la postura de ahora
            // es la cómoda.
            axes.level = height(blade * axes.front).clamp(-1.0, 1.0);
            self.gesture = gesture;
            self.halt();
        }
        self.recentre(blade, s.spin.length(), dt);
        let tilt = self.axes.map_or(Vec2::ZERO, |a| a.tilt(blade));
        self.vel = self.vel * (-dt / FADE).exp() + blade * s.accel * dt;
        let aim = self.aim(blade, s.spin.length(), dt, sensitivity);
        let f = Frame { t: s.t, blade, spin: s.spin, turn: blade * s.spin, vel: self.vel, aim };
        self.frames.push_back(f);
        while self.frames.front().is_some_and(|o| s.t - o.t > MEMORY) {
            self.frames.pop_front();
        }
        (self.signal.quiet, self.signal.spin, self.signal.accel, self.signal.pose) = (Some(0.0), s.spin, s.accel, Pose::of(blade));

        control.source = Source::Sensors;
        if self.finger == 0.0 {
            control.blade = blade;
            // 35° es ir a tope; los dos primeros grados son temblor.
            control.lean = Vec2::from_array([tilt.x, tilt.y].map(|v| (v.abs() - 0.035).max(0.0).copysign(v) * 1.7 * sensitivity)).clamp(-Vec2::ONE, Vec2::ONE);
            control.aim = aim;
            control.wheel = if gesture == Some(Gesture::Pedal) { (self.mean * 2.3 * sensitivity).clamp(-1.0, 1.0) } else { wheel(s.q, self.axes.is_some_and(|a| a.side.z != 0.0), tilt.x) };
        }
        let Some(g) = gesture else { return };
        if self.finger > 0.0 {
            return;
        }
        let from = out.len();
        match g {
            Gesture::Golf => self.golf(&f, dt, sensitivity, control, out),
            // Con la guardia puesta no se golpea.
            Gesture::Punch | Gesture::Blade if control.grip => (self.peak, self.weak) = (None, None),
            Gesture::Punch | Gesture::Racket | Gesture::Paddle | Gesture::Bat | Gesture::Blade => self.strike(g, &f, sensitivity, out),
            Gesture::Canoe | Gesture::Pedal => self.alternate(g, &f, tilt.x, dt, sensitivity, out),
            Gesture::Board => self.shove(g, &f, blade * s.accel, sensitivity, out),
            Gesture::Hoop if !control.grip && self.loose.is_none() => self.shove(g, &f, blade * s.accel, sensitivity, out),
            _ => {}
        }
        if let Some((g, at)) = self.loose {
            let m = self.vigor(g, &f) * sensitivity;
            let before = self.frames.iter().rev().nth(1).map_or(0.0, |o| self.vigor(g, o) * sensitivity);
            if m < before || f.t - at > LATE {
                self.loose = None;
                out.push(self.throw(g, sensitivity));
            }
        }
        // El instante bueno, sin contar lo que ha tardado en llegar.
        for a in &mut out[from..] {
            if let Act::Swing(s) | Act::Throw(s) = a {
                s.ago += self.signal.delay;
            }
        }
    }

    /// En las pausas, sin gesto que buscar y con el móvil quieto apuntando casi a la tele como al
    /// centrarlo, lo que falta es deriva del giroscopio: el cero la sigue poco a poco.
    fn recentre(&mut self, blade: Quat, speed: f32, dt: f32) {
        self.calm = if self.gesture.is_none() && speed < 0.8 { self.calm + dt } else { 0.0 };
        let (Some(zero), Some((edge, level))) = (self.zero, self.pointer) else { return };
        let way = blade * edge;
        let off = f32::atan2(way.x, -way.z);
        if self.calm < 0.4 || !self.signal.centered || off.abs() > DRIFT.0 || (height(way) - level).abs() > 0.45 {
            return;
        }
        self.zero = Some((Quat::from_rotation_y(off.clamp(-DRIFT.1 * dt, DRIFT.1 * dt)) * zero).normalize());
    }

    /// Punto que se señala, con un filtro que quita temblor sin que se note el retraso.
    fn aim(&self, blade: Quat, speed: f32, dt: f32, sensitivity: f32) -> Vec2 {
        let (edge, level) = self.pointer.unwrap_or((Vec3::NEG_Z, 0.0));
        let d = blade * edge;
        let raw = Vec2::new(f32::atan2(d.x, -d.z) / 25f32.to_radians(), (height(d) - level) / 18f32.to_radians());
        let raw = (raw * sensitivity).clamp(-Vec2::ONE, Vec2::ONE);
        match self.frames.back() {
            Some(f) if dt > 0.0 => f.aim.lerp(raw, 1.0 - (-dt * (14.0 + 40.0 * speed)).exp()),
            _ => raw,
        }
    }

    /// Lo fuerte que va un gesto ahora mismo, con 1 como gesto pleno.
    fn vigor(&self, g: Gesture, f: &Frame) -> f32 {
        let turn = f.turn.length() / full(g);
        match g {
            // El giro de la muñeca es efecto, no fuerza: el brazo es un péndulo que cuelga.
            Gesture::Bowl => f.turn.xz().length() / full(g),
            // También valen los empujones sin apenas giro.
            Gesture::Paddle => turn.max(f.vel.length() / 4.5),
            Gesture::Blade => turn.max(-f.vel.z / 4.0),
            Gesture::Hoop => if f.vel.y < -0.5 { 0.0 } else { turn.max(f.vel.y / 2.2) },
            Gesture::Punch => {
                let (v, ahead) = (f.vel.length(), -f.vel.z);
                let jab = ahead > 0.35 * v;
                let hook = f.turn.length() > 6.0 && ahead > -0.3 * v;
                if jab || hook { v / 5.0 } else { 0.0 }
            }
            _ => turn,
        }
    }

    /// Un golpe se anuncia en cuanto su velocidad deja de crecer.
    fn strike(&mut self, g: Gesture, f: &Frame, sensitivity: f32, out: &mut Vec<Act>) {
        let m = self.vigor(g, f) * sensitivity;
        let thrust = g == Gesture::Punch || f.turn.length() / full(g) * sensitivity < m * 0.99;
        let now = Peak { top: m, at: f.t, dir: if thrust { f.vel } else { f.turn }.normalize_or_zero(), thrust };
        let start = if g == Gesture::Punch { JAB } else { START };
        if m < start * 0.7 {
            self.armed = true;
        }
        if let Some(p) = &mut self.peak {
            // La raqueta se ve en la tele: su golpe tiene que salir en cuanto deja de acelerar.
            let past = if g == Gesture::Racket && p.top > FIRM { 0.93 } else { 0.82 };
            if p.against(&now) || m < p.top * past {
                let p = *p;
                self.peak = None;
                self.settle(g, p, f.t, sensitivity, out);
            } else if m > p.top {
                *p = now;
            }
        }
        if self.peak.is_none() && m > start && self.fresh(&now) {
            self.peak = Some(now);
        }
        if let Some((p, until)) = &mut self.weak
            && self.peak.is_none()
        {
            // Aún frenando, o arrancando hacia el otro lado: no ha dicho la última palabra.
            if m > if p.returns(&now) { 0.11 } else { 0.06 } {
                *until = f.t + HOLD;
            }
            if f.t >= *until || f.t - p.at > LONGEST {
                let p = *p;
                self.hit(p, f.t, sensitivity, out);
            }
        }
    }

    /// ¿Es otro golpe, y no el final del anterior ni el brazo que vuelve?
    fn fresh(&self, now: &Peak) -> bool {
        let last = self.weak.map(|(p, _)| p).or(self.done);
        let Some(last) = last else { return self.armed };
        let since = now.at - last.at;
        if self.weak.is_some() {
            return now.returns(&last) || self.armed;
        }
        let back = now.returns(&last) && since < REBOUND;
        since > REST && if back { now.top > last.top * FIRM } else { self.armed }
    }

    /// Ha acabado un movimiento: ¿golpe, impulso o vuelta?
    fn settle(&mut self, g: Gesture, p: Peak, t: f32, sensitivity: f32, out: &mut Vec<Act>) {
        self.armed = false;
        let before = self.weak.take().map(|(p, _)| p);
        match before {
            // Más flojo que el anterior: era el brazo volviendo.
            Some(b) if p.top < b.top * 0.7 => self.hit(b, t, sensitivity, out),
            // El puñetazo no se mide por el giro: su impulso va hacia atrás y ya no cuenta.
            _ if p.top >= FIRM || g == Gesture::Punch || self.wound(&p) => self.hit(p, t, sensitivity, out),
            _ => self.weak = Some((p, t + HOLD)),
        }
    }

    /// ¿Venía de echar la mano atrás? Si acaba de golpear, eso es el brazo que vuelve.
    fn wound(&self, p: &Peak) -> bool {
        if self.done.is_some_and(|d| p.returns(&d) && p.at - d.at < REBOUND) {
            return false;
        }
        let way = |f: &Frame| -(if p.thrust { f.vel } else { f.turn }).dot(p.dir);
        let back: f32 = self.frames.iter().zip(self.frames.iter().skip(1)).filter(|(a, b)| p.at - a.t < 0.9 && b.t <= p.at).map(|(a, b)| way(a).max(0.0) * (b.t - a.t)).sum();
        back > if p.thrust { WOUND.1 } else { WOUND.0 }
    }

    fn hit(&mut self, p: Peak, t: f32, sensitivity: f32, out: &mut Vec<Act>) {
        self.weak = None;
        self.done = Some(p);
        let way = if p.thrust {
            p.dir
        } else {
            // Hacia dónde barre el gesto visto desde el jugador: ω × «hacia la tele». Con la
            // punta del móvil no valdría: a mitad de un golpe amplio ya apunta a otro lado.
            self.turn_at(p.at).cross(Vec3::NEG_Z).normalize_or_zero()
        };
        // Con el móvil de pie, girar el cuerpo ya lo hace rodar sobre sí mismo: eso no es muñeca.
        let nose = self.frames.iter().rfind(|f| f.t <= p.at).map_or(Vec3::NEG_Z, |f| f.blade * Vec3::NEG_Z);
        let free = if p.thrust { 1.0 } else { 1.0 - p.dir.dot(nose).powi(2) };
        let spin = self.wrist(p.at - 0.25, p.at + 0.05, sensitivity * free);
        let side = if self.gesture == Some(Gesture::Racket) { self.sends(&p, t) } else { way.x };
        out.push(Act::Swing(Swing { power: p.top.clamp(0.0, 1.3), side, lift: way.y, spin, ago: t - p.at }));
    }

    /// Hacia dónde manda la bola un golpe de raqueta. De lado, según por dónde iba el barrido en lo más
    /// rápido: quien la quiere a la izquierda lleva el golpe más a la izquierda. Por encima o por debajo
    /// del hombro, hacia donde va la mano. Se promedia lo mismo antes que después del pico: el brazo gira tan
    /// deprisa que dos centésimas de más a un lado ya serían otra dirección.
    fn sends(&self, p: &Peak, now: f32) -> f32 {
        let edge = self.pointer.map_or(Vec3::NEG_Z, |p| p.0);
        let around = (now - p.at).clamp(0.02, 0.1);
        let fast = self.frames.iter().filter(|f| (f.t - p.at).abs() < around + 0.002 && f.turn.dot(p.dir) > 0.0);
        let (mut turn, mut way) = (Vec3::ZERO, Vec3::ZERO);
        for f in fast {
            let weight = f.turn.length_squared();
            turn += f.turn * weight;
            way += (f.blade * edge).with_y(0.0) * weight;
        }
        let turn = turn.normalize_or_zero();
        // Girar hacia la izquierda es una derecha: la raqueta viene de su lado.
        let hand = turn.y.signum();
        let sweep = if way == Vec3::ZERO { 0.0 } else { (f32::atan2(way.x, -way.z) - SQUARE * hand) / CORNER };
        let over = heading(turn) / 0.6;
        let level = ((turn.y.abs() - 0.35) / 0.35).clamp(0.0, 1.0);
        (over + (sweep - over) * level).clamp(-1.0, 1.0)
    }

    /// Velocidad angular alrededor de un instante, promediada para quitarle ruido.
    fn turn_at(&self, at: f32) -> Vec3 {
        self.frames.iter().filter(|f| (f.t - at).abs() < 0.045).map(|f| f.turn).sum()
    }

    /// Giro de la muñeca, alrededor del eje largo del móvil, entre dos instantes.
    fn wrist(&self, from: f32, to: f32, sensitivity: f32) -> f32 {
        let turned: f32 = self.frames.iter().zip(self.frames.iter().skip(1)).filter(|(a, _)| (from..=to).contains(&a.t)).map(|(a, b)| -a.spin.z * (b.t - a.t)).sum();
        (turned * 1.1 * sensitivity).clamp(-1.0, 1.0)
    }

    fn golf(&mut self, f: &Frame, dt: f32, sensitivity: f32, control: &mut Control, out: &mut Vec<Act>) {
        let speed = f.turn.length() * sensitivity;
        let g = &mut self.golf;
        g.still = if speed < 0.7 { g.still + dt } else { 0.0 };
        let turned = |from: Quat| {
            let q = f.blade * from.inverse();
            (if q.w < 0.0 { -q } else { q }).to_scaled_axis()
        };
        let angle = g.address.map_or(0.0, |a| turned(a).length());
        // Quieto junto a la bola, o quieto un buen rato donde sea: se empieza desde aquí.
        let far = g.address.map_or(0.0, |a| if (f.blade * Vec3::NEG_Z).y < (a * Vec3::NEG_Z).y - 0.1 { MOVED } else { DOUBT });
        // Un putt corto va tan despacio que parece quieto: junto a la bola se mira lo que se ha movido.
        let settled = self.frames.iter().rfind(|o| f.t - o.t >= 0.2).is_some_and(|o| f.blade.angle_between(o.blade) < 0.05);
        if g.still > 0.2 && (g.address.is_none() || angle < 0.2 && settled) || g.still > far {
            *g = Golf { address: Some(f.blade), still: g.still, ..default() };
            control.draw = 0.0;
            return;
        }
        let Some(address) = g.address else {
            control.draw = 0.0;
            return;
        };
        let r = turned(address);
        control.draw = (angle / 1.75).clamp(0.0, 1.0);
        if angle > g.back {
            (g.back, g.axis) = (angle, r / angle.max(1e-3));
            if speed > g.rise.0 {
                g.rise = (speed, f.t);
            }
        }
        let (down, left) = (f.turn.dot(g.axis) < 0.0, r.dot(g.axis));
        if down && speed > 0.45 && g.back > 0.12 && g.fall.is_none_or(|(top, _)| speed > top) {
            (g.fall, g.still) = (Some((speed, f.t)), 0.0);
        } else if !down && speed > 0.7 && left > 0.12 * g.back {
            // Lo estaba bajando con calma y lo vuelve a subir.
            g.fall = None;
        }
        let peak = match g.fall {
            // De vuelta en la bola, o pasada ya la velocidad máxima: impacto.
            Some((top, at)) if (left < 0.12 * g.back || speed < top * 0.6) && top > 1.9 * g.back.min(2.0) && top > 1.1 => Some((top, at)),
            // Un putt suave baja tan despacio como quien se arrepiente, pero pasa de la bola.
            Some((top, at)) if left < -(0.35 * g.back).max(0.06) => Some((top, at)),
            // Un golpe sin haber echado el palo atrás.
            None if g.rise.0 / full(Gesture::Golf) > FIRM && f.t - g.rise.1 > 0.35 && angle > g.back * 0.8 => Some(g.rise),
            _ => None,
        };
        let Some((top, at)) = peak else { return };
        // Cuenta lo rápido que baja y también lo atrás que ha ido, que es lo que enseña la tele.
        let power = (0.5 * top / full(Gesture::Golf) + 0.5 * (g.back / 1.75).min(1.1)).clamp(0.05, 1.3);
        *g = default();
        control.draw = 0.0;
        // De frente a la tele o de lado, como en el campo: solo de lado se sabe hacia dónde va.
        let side = heading(self.turn_at(at));
        let side = if side.abs() < 0.64 { (side.abs() - 0.14).max(0.0).copysign(side) } else { 0.0 };
        out.push(Act::Swing(Swing { power, side, lift: 0.0, spin: self.wrist(at - 0.25, f.t, sensitivity), ago: f.t - at }));
    }

    /// Paladas y pedaladas, por la inclinación a cada lado.
    fn alternate(&mut self, g: Gesture, f: &Frame, tilt: f32, dt: f32, sensitivity: f32, out: &mut Vec<Act>) {
        let pedal = g == Gesture::Pedal;
        // Al pedalear, la media de la inclinación es hacia dónde se gira. Al remar solo corrige a
        // quien lleva el móvil un poco torcido.
        self.mean += (tilt - self.mean) * (1.0 - (-dt / if pedal { 1.0 } else { 5.0 }).exp());
        let v = if pedal { tilt - self.mean } else { tilt - self.mean.clamp(-0.12, 0.12) };
        let side = if pedal {
            // Cada cambio de sentido que recorre bastante.
            let reach = 0.17 / sensitivity;
            match self.side {
                Some(last) => {
                    let far = if last == Side::Right { v > self.extreme } else { v < self.extreme };
                    if far {
                        self.extreme = v;
                    }
                    ((self.extreme - v) * last.sign() > reach).then_some(last.other())
                }
                None => [Side::Left, Side::Right].into_iter().find(|s| v * s.sign() > reach),
            }
        } else {
            // Hundir la pala por un lado; para repetir ese lado hay que levantarla antes.
            let deep = 0.19 / sensitivity;
            if self.side.is_some_and(|s| v * s.sign() < 0.07) {
                self.side = None;
            }
            if self.side.is_none() { [Side::Left, Side::Right].into_iter().find(|s| v * s.sign() > deep) } else { None }
        };
        if let Some(s) = side.filter(|_| f.t > self.rest) {
            (self.side, self.extreme, self.rest) = (Some(s), v, f.t + 0.14);
            let fast = self.frames.iter().filter(|o| f.t - o.t < 0.3).map(|o| o.turn.length()).fold(0.0, f32::max);
            out.push(Act::Stroke(s, (fast * sensitivity / 5.5).clamp(0.2, 1.0)));
        }
    }

    /// Tirones hacia arriba (y, sin balón, también hacia abajo), por la velocidad de la mano.
    fn shove(&mut self, g: Gesture, f: &Frame, accel: Vec3, sensitivity: f32, out: &mut Vec<Act>) {
        let up = f.vel.y * sensitivity;
        // Frenar una sacudida hacia abajo también empuja hacia arriba.
        if g == Gesture::Board && up < -0.8 {
            self.rest = f.t + 0.4;
        }
        let way = if up > 0.8 { 1.0 } else if up < -0.8 && g == Gesture::Hoop { -1.0 } else { return };
        if f.t < self.rest || accel.y * way > 1.0 {
            return;
        }
        // Ha dejado de acelerar: lo que lleva es lo que vale.
        self.rest = f.t + 0.55;
        let power = (up.abs() / 2.2).clamp(0.2, 1.0);
        out.push(if g == Gesture::Board { Act::Hop(power) } else { Act::Swing(Swing::new(power).lift(way)) });
    }

    /// Se ha pulsado el botón de agarrar.
    pub fn grab(&mut self) {
        self.grabbed = self.last.map_or(f32::MIN, |s| s.t);
        self.loose = None;
    }

    /// Se ha soltado. `None`: el brazo aún acelera; el lanzamiento saldrá de `feed` o de
    /// `overdue` en un instante.
    pub fn release(&mut self, g: Gesture, control: &Control, sensitivity: f32) -> Option<Act> {
        if g == Gesture::Bow {
            return Some(self.shoot(control));
        }
        let Some(f) = self.frames.back() else { return Some(Act::Drop) };
        // El final del tiro no es otro salto.
        self.rest = f.t + 0.6;
        let m = self.vigor(g, f) * sensitivity;
        let before = self.frames.iter().rev().nth(1).map_or(0.0, |o| self.vigor(g, o) * sensitivity);
        if m > before && m > START {
            self.loose = Some((g, f.t));
            return None;
        }
        Some(self.late(self.throw(g, sensitivity)))
    }

    fn late(&self, mut a: Act) -> Act {
        if let Act::Throw(s) = &mut a {
            s.ago += self.signal.delay;
        }
        a
    }

    /// El lanzamiento que esperaba más muestras, si no han llegado.
    pub fn overdue(&mut self, sensitivity: f32) -> Option<Act> {
        let (g, _) = self.loose.filter(|_| self.signal.quiet.is_none_or(|q| q > LATE))?;
        self.loose = None;
        Some(self.late(self.throw(g, sensitivity)))
    }

    /// Fuerza, dirección y efecto de lo último que ha hecho el brazo con el botón pulsado.
    fn throw(&self, g: Gesture, sensitivity: f32) -> Act {
        let Some(now) = self.frames.back().map(|f| f.t) else { return Act::Drop };
        // Hay quien suelta tarde, con el brazo ya arriba.
        let window = match g {
            Gesture::Bowl => 0.55,
            Gesture::Hoop => 0.5,
            _ => 0.42,
        };
        let ahead = |f: &&Frame| match g {
            // Hacia atrás se coge impulso, no se lanza.
            Gesture::Bowl => f.turn.x > 0.35 * f.turn.xz().length(),
            _ => true,
        };
        let recent = || self.frames.iter().filter(|f| now - f.t <= window && f.t >= self.grabbed - 0.05);
        let best = recent().filter(ahead).max_by(|a, b| self.vigor(g, a).total_cmp(&self.vigor(g, b)));
        let best = best.map(|f| (f, self.vigor(g, f) * sensitivity)).filter(|b| b.1 >= START * 0.8);
        let limp = if g == Gesture::Bowl { self.limp(now, recent(), sensitivity) } else { Act::Drop };
        let (f, power) = match (best, limp) {
            (None, _) => return limp,
            // Con el centro del revés, lo que parecía ir hacia delante era el impulso.
            (Some(b), Act::Throw(s)) if s.power > b.1 * 1.5 => return limp,
            (Some(b), _) => b,
        };
        let turn = self.turn_at(f.t);
        let nose = f.blade * Vec3::NEG_Z;
        let wrist = self.wrist(f.t - 0.2, now, sensitivity);
        let (side, lift, spin) = match g {
            Gesture::Bowl => (heading(turn), 0.0, wrist),
            Gesture::Disc => {
                // Vuela hacia donde apunta el brazo, y se ladea como esté el móvil.
                let face = f.blade * Vec3::Y;
                (nose.x * 0.8, height(nose), face.x * face.y.signum() / 0.6)
            }
            Gesture::Hoop => (turn.cross(Vec3::NEG_Z).normalize_or_zero().x * 0.35, (f.vel.y / 2.0).clamp(0.3, 1.0), wrist),
            _ => (heading(turn), nose.y * 0.6, wrist),
        };
        let clamp = |v: f32| v.clamp(-1.0, 1.0);
        Act::Throw(Swing { power: power.min(1.3), side: clamp(side), lift: clamp(lift), spin: clamp(spin), ago: now - f.t })
    }

    /// Una bola floja, o con el mando mirando a otro lado. «Hacia delante» se sabe entonces porque
    /// antes el brazo ha ido hacia atrás. Sin eso no hay lanzamiento: sigue en la mano.
    fn limp<'a>(&self, now: f32, recent: impl Iterator<Item = &'a Frame>, sensitivity: f32) -> Act {
        let flat = |f: &Frame| Vec3::new(f.turn.x, 0.0, f.turn.z);
        let Some(f) = recent.max_by(|a, b| flat(a).length().total_cmp(&flat(b).length())) else { return Act::Drop };
        let (way, power) = (flat(f).normalize_or_zero(), self.vigor(Gesture::Bowl, f) * sensitivity);
        let back: f32 = self.frames.iter().zip(self.frames.iter().skip(1)).filter(|(a, b)| a.t >= self.grabbed - 0.3 && b.t <= f.t).map(|(a, b)| (-a.turn.dot(way)).max(0.0) * (b.t - a.t)).sum();
        if power < LIMP || back < 0.15 {
            return Act::Drop;
        }
        // De lado a la tele no se sabe hacia dónde iba: recta.
        let side = if way.x > 0.35 { heading(self.turn_at(f.t)) } else { 0.0 };
        Act::Throw(Swing { power: power.min(1.3), side: side.clamp(-1.0, 1.0), lift: 0.0, spin: self.wrist(f.t - 0.2, now, sensitivity), ago: now - f.t })
    }

    /// Soltar la cuerda del arco: cuenta cuánto se ha tensado. El dedo, al levantarse, mueve el
    /// móvil: vale a dónde apuntaba justo antes.
    fn shoot(&self, c: &Control) -> Act {
        let draw = c.draw.max((c.held / 0.9).min(1.0));
        let now = self.frames.back().map_or(0.0, |f| f.t);
        let steady = self.frames.iter().rev().find(|f| now - f.t >= 0.09).filter(|_| c.source == Source::Sensors && self.finger == 0.0);
        let aim = steady.map_or(c.aim, |f| f.aim);
        if draw < 0.25 { Act::Drop } else { Act::Throw(Swing::new(draw).side(aim.x).lift(aim.y)) }
    }
}

/// Hacia dónde va una mano que gira alrededor del hombro, por debajo o por encima: 0 es recto a
/// la tele y 1, del todo a la derecha.
fn heading(turn: Vec3) -> f32 {
    let flat = turn.xz().length();
    if flat < turn.length() * 0.4 { 0.0 } else { turn.z * turn.x.signum() / flat.max(1e-3) }
}

/// Canto del móvil que señala a la tele: el de arriba o, si se sujeta de pie o apaisado como para
/// hacer una foto, su espalda.
fn pointer(q: Quat) -> Vec3 {
    let (nose, side) = (q * Vec3::NEG_Z, q * Vec3::X);
    if nose.y.abs() > 0.8 {
        Vec3::NEG_Y * nose.y.signum()
    } else if side.y.abs() > 0.8 {
        Vec3::NEG_Y
    } else {
        Vec3::NEG_Z
    }
}

/// Parte horizontal de la orientación: hacia dónde señala el móvil.
fn yaw_of(q: Quat) -> Quat {
    let way = q * pointer(q);
    Quat::from_rotation_y(f32::atan2(-way.x, -way.z))
}

/// Móvil apaisado y sujeto por los bordes, como un manillar: cuánto se ha girado, de −1 a 1. Vale
/// con cualquiera de los dos lados arriba. Tumbado o sin apaisar, cuenta hacia dónde se inclina.
fn wheel(q: Quat, across: bool, tilt: f32) -> f32 {
    // Dónde está el cielo visto desde el móvil. Su borde superior es −Z y su derecha, +X.
    let up = q.inverse() * Vec3::Y;
    let face = Vec2::new(up.x, -up.z);
    let full = 50f32.to_radians();
    if !across || face.length() < 0.3 {
        return (tilt / full).clamp(-1.0, 1.0);
    }
    let turn = f32::atan2(face.x, face.y);
    let off = turn - FRAC_PI_2 * turn.signum();
    (-off / full).clamp(-1.0, 1.0)
}

#[cfg(test)]
#[path = "trials.rs"]
mod trials;
