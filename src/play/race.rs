//! Carreras: lo que comparten la moto de agua, la piragua y el ciclismo. Todo son cuentas puras,
//! sin Bevy de por medio salvo los vectores: el deporte mueve a los suyos como quiera y aquí se
//! lleva por dónde va cada uno, las vueltas, los puestos, la llegada, la trazada y el mapa.
//!
//! ```ignore
//! let mut race = Race::new(Track::new(curva, 3), n);          // circuito, tres vueltas
//! let (pos, dir) = race.track.grid(k, 2, 5.0, 4.0);           // hueco k de la parrilla
//! // En cada paso de física, tras mover a cada uno:
//! race.tick(dt);
//! match race.follow(i, pos, dt) { Pass::Lap(_) => …, Pass::Finish(puesto) => …, _ => {} }
//! // La CPU:
//! let line = Line::new(&race.track.curve, margen, agarre, punta, frenada);
//! let (side, speed) = line.at(s);                             // trazada y velocidad buenas
//! let k = race.leash(i, &personas);                           // goma elástica: × velocidad punta
//! // El marcador, todo de una vez:
//! race.board(&mut court.hud, &map, posiciones);
//! // Y al final:
//! if race.done(20.0) { court.finish(race.reports(…)) }
//! ```

use bevy::prelude::*;

use super::hud::{Corner, Hud, Map, Piece, small_map};
use super::replay::Shot;
use super::{Report, decimal};
use crate::island::{Curve, Spot};

/// Lo que sigue la carrera tras la última llegada, para que su repetición no se corte en la raya.
const BREATH: f32 = 0.6;
/// La repetición de la llegada: segundos de cinta y a qué velocidad.
pub const PHOTO: (f32, f32) = (1.8, 0.68);

/// Recorrido: un circuito a tantas vueltas, o un tramo de ida.
pub struct Track {
    pub curve: Curve,
    /// Vueltas; 1 en un tramo de ida.
    pub laps: usize,
    /// Metro de la curva en el que están la salida y, en un circuito, la meta.
    pub from: f32,
    /// Metros de carrera.
    pub length: f32,
}

impl Track {
    /// Circuito cerrado, con la meta en el metro 0; o toda la curva, si es abierta.
    pub fn new(curve: Curve, laps: usize) -> Self {
        let laps = if curve.closed { laps.max(1) } else { 1 };
        Self { length: curve.length() * laps as f32, curve, laps, from: 0.0 }
    }

    /// Un tramo de una curva abierta.
    pub fn stretch(curve: Curve, from: f32, to: f32) -> Self {
        Self { curve, laps: 1, from, length: to - from }
    }

    /// Lugar del recorrido a `done` metros de la salida.
    pub fn at(&self, done: f32) -> Spot {
        self.curve.at(self.from + done)
    }

    pub fn lap_length(&self) -> f32 {
        self.length / self.laps as f32
    }

    /// Hueco `k` de la parrilla, en filas de `cols` a `wide` metros uno de otro y `deep` entre
    /// filas, al tresbolillo. Devuelve dónde y hacia dónde mira. El primero, justo antes de la raya.
    #[cfg(test)]
    pub fn grid(&self, k: usize, cols: usize, wide: f32, deep: f32) -> (Vec3, Vec3) {
        let (col, row) = (k % cols, k / cols);
        let back = 2.0 + row as f32 * deep + col as f32 * deep / cols as f32;
        let s = self.at(-back);
        // En una curva abierta no hay nada antes del principio: se sigue recto hacia atrás.
        let short = if self.curve.closed { 0.0 } else { (back - self.from).max(0.0) };
        (s.beside((col as f32 - (cols as f32 - 1.0) / 2.0) * wide) - s.dir * short, s.dir)
    }

    /// Puntos vistos desde arriba, para el minimapa.
    pub fn map(&self) -> Map {
        let n = 90;
        let lap = self.lap_length();
        let pts: Vec<Vec2> = (0..=n).map(|k| self.at(lap * k as f32 / n as f32).pos.xz()).collect();
        Map::new(&pts, self.curve.closed)
    }
}

/// Uno de los que corren.
#[derive(Clone, Debug, Default)]
pub struct Runner {
    /// Metros recorridos desde la salida, sin contar los que se pierden yendo hacia atrás.
    pub done: f32,
    /// Lo más lejos que ha llegado.
    pub best: f32,
    /// Metros a la derecha del eje.
    pub side: f32,
    /// Tiempo de cada vuelta completa.
    pub laps: Vec<f32>,
    /// Segundo en que ha cruzado la meta.
    pub end: Option<f32>,
    /// Segundos que lleva en sentido contrario, y sin avanzar.
    pub wrong: f32,
    pub stuck: f32,
    /// Segundos añadidos por faltas.
    pub penalty: f32,
    /// Metro de la curva del último fotograma.
    s: f32,
    /// Con un sitio de partida ya apuntado.
    on: bool,
}

/// Lo que acaba de pasar al avanzar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pass {
    On,
    /// Ha empezado la vuelta número tal (desde 2).
    Lap(usize),
    /// Ha llegado, en este puesto.
    Finish(usize),
}

pub struct Race {
    pub track: Track,
    pub runners: Vec<Runner>,
    /// Segundos de carrera.
    pub clock: f32,
    /// Puesto de cada uno, desde 1, sin baile cuando van a la par.
    place: Vec<usize>,
}

impl Race {
    pub fn new(track: Track, n: usize) -> Self {
        Self { track, runners: vec![Runner::default(); n], clock: 0.0, place: (1..=n).collect() }
    }

    /// Un paso de reloj. Hay que llamarlo una vez por paso, antes de `follow`.
    pub fn tick(&mut self, dt: f32) {
        self.clock += dt;
        // Para adelantar hay que sacar medio metro: así dos que van a la par no parpadean.
        let mut order = self.order();
        let ahead = |a: usize, b: usize| {
            let (a, b) = (&self.runners[a], &self.runners[b]);
            match (a.end, b.end) {
                (Some(x), Some(y)) => x + a.penalty < y + b.penalty,
                (Some(_), None) => true,
                (None, Some(_)) => false,
                _ => a.done > b.done + 0.5,
            }
        };
        for i in 1..order.len() {
            let mut k = i;
            while k > 0 && ahead(order[k], order[k - 1]) {
                order.swap(k, k - 1);
                k -= 1;
            }
        }
        for (p, i) in order.into_iter().enumerate() {
            self.place[i] = p + 1;
        }
    }

    /// Apunta dónde está uno tras moverse.
    pub fn follow(&mut self, i: usize, pos: Vec3, dt: f32) -> Pass {
        let clock = self.clock;
        let (length, lap, laps) = (self.track.length, self.track.lap_length(), self.track.laps);
        let curve = &self.track.curve;
        let r = &mut self.runners[i];
        let old = r.s;
        (r.s, r.side) = if r.on { curve.follow(pos, r.s) } else { curve.nearest(pos) };
        let mut step = r.s - if r.on { old } else { self.track.from };
        if curve.closed {
            let whole = curve.length();
            step -= (step / whole).round() * whole;
        }
        r.on = true;
        r.done += step;
        if r.end.is_some() {
            return Pass::On;
        }
        r.wrong = if step < -0.4 * dt { r.wrong + dt } else { (r.wrong - 3.0 * dt).max(0.0) };
        r.stuck = if step < 0.8 * dt { r.stuck + dt } else { 0.0 };
        let before = r.best;
        r.best = r.best.max(r.done);
        let n = (r.best / lap) as usize;
        if r.best >= lap && n > (before.max(0.0) / lap) as usize {
            // El instante justo de la raya, no el del fotograma.
            let late = ((r.best - n as f32 * lap) / step.max(1e-4)).clamp(0.0, 1.0) * dt;
            let at = clock - late;
            r.laps.push(at - r.laps.iter().sum::<f32>());
            if r.best < length {
                return Pass::Lap(n + 1);
            }
        }
        if r.best >= length - 1e-3 {
            if r.laps.len() < laps {
                r.laps.push(clock - r.laps.iter().sum::<f32>());
            }
            r.end = Some(r.laps.iter().sum());
            return Pass::Finish(self.runners.iter().filter(|r| r.end.is_some()).count());
        }
        Pass::On
    }

    /// Coloca a uno en otro sitio sin que cuente como avance: al reaparecer.
    pub fn put(&mut self, i: usize, done: f32) -> Spot {
        let s = self.track.at(done);
        let r = &mut self.runners[i];
        (r.done, r.on, r.wrong, r.stuck) = (done, true, 0.0, 0.0);
        r.s = if self.track.curve.closed { (self.track.from + done).rem_euclid(self.track.curve.length()) } else { self.track.from + done };
        s
    }

    /// Segundos de un jugador, con sus faltas: los de meta o los que lleva.
    pub fn time(&self, i: usize) -> f32 {
        let r = &self.runners[i];
        r.end.unwrap_or(self.clock) + r.penalty
    }

    /// Vuelta en marcha, desde 1.
    pub fn lap(&self, i: usize) -> usize {
        ((self.runners[i].best.max(0.0) / self.track.lap_length()) as usize + 1).min(self.track.laps)
    }

    /// Puesto, desde 1.
    pub fn place(&self, i: usize) -> usize {
        self.place[i]
    }

    /// Índices del primero al último.
    pub fn order(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.runners.len()).collect();
        v.sort_by_key(|i| self.place[*i]);
        v
    }

    /// Metros que le faltan.
    pub fn left(&self, i: usize) -> f32 {
        (self.track.length - self.runners[i].best).max(0.0)
    }

    /// ¿Ha terminado? Cuando han llegado todos, o a los `grace` segundos de llegar el primero.
    pub fn done(&self, grace: f32) -> bool {
        let first = self.runners.iter().filter_map(|r| r.end).fold(f32::MAX, f32::min);
        self.runners.iter().all(|r| r.end.is_some()) || self.clock > first + grace
    }

    /// ¿Ha llegado toda la gente de la lista? Las CPU que faltan no hacen esperar a nadie.
    pub fn home(&self, who: &[usize]) -> bool {
        who.iter().all(|i| self.runners[*i].end.is_some())
    }

    /// ¿Acaba de cruzar la meta alguien de la lista? Se le deja pasar del todo antes de cortar.
    pub fn crossing(&self, who: &[usize]) -> bool {
        self.last_home(who).is_some_and(|(_, ago)| ago < BREATH)
    }

    /// La persona que acaba de llegar, vista desde la raya y a ras de suelo, para repetirlo. `None`
    /// si no ha llegado nadie ahora mismo. `size`: 1 para una piragua; más para lo que sea mayor.
    /// `ahead`: metros más allá de la raya, los que recorra en lo que se graba tras cruzarla.
    pub fn photo(&self, who: &[usize], size: f32, ahead: f32) -> Option<Shot> {
        let (i, _) = self.last_home(who).filter(|l| l.1 < BREATH + 0.3)?;
        let (side, end) = (self.runners[i].side, self.track.length);
        // Desde el lado con más sitio.
        let way = if side > 0.0 { -1.0 } else { 1.0 };
        let eye = self.track.at(end + ahead).beside(side + way * 3.0 * size) + Vec3::Y * 0.9 * size;
        Some((eye, self.track.at(end - 3.0 * size).beside(side) + Vec3::Y * 1.0, 0.85))
    }

    /// La última de la lista en llegar, y cuántos segundos hace.
    fn last_home(&self, who: &[usize]) -> Option<(usize, f32)> {
        who.iter().filter_map(|i| Some((*i, self.clock - self.runners[*i].end?))).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Goma elástica para una CPU: por cuánto multiplicar su punta. Se nota poco: como mucho un 7 %
    /// menos si se escapa de la persona que va mejor y un 5 % más si se queda atrás.
    pub fn leash(&self, i: usize, people: &[usize]) -> f32 {
        let Some(best) = people.iter().map(|p| self.runners[*p].done).reduce(f32::max) else { return 1.0 };
        let ahead = self.runners[i].done - best;
        // Los primeros metros de ventaja no cuentan, y en la última recta no hay favores.
        let late = (self.left(i) / 60.0).clamp(0.0, 1.0);
        let k = if ahead > 0.0 { -0.07 * ((ahead - 6.0) / 50.0).clamp(0.0, 1.0) } else { 0.05 * ((-ahead - 10.0) / 60.0).clamp(0.0, 1.0) };
        1.0 + k * late
    }

    /// Mapa, puesto y vueltas: en la vista de cada persona, o una vez si no se ha partido la
    /// pantalla. `views` es quien tiene vista propia (`cams.owners()`) y `map`, `track.map()`.
    pub fn board(&self, hud: &mut Hud, views: &[usize], map: &Map, at: &[Vec3], marks: &dyn Fn(usize) -> Vec<(Vec2, bool)>) {
        let n = self.runners.len();
        for (k, i) in views.iter().copied().enumerate() {
            let own = (views.len() > 1).then_some(i);
            if own.is_none() && k > 0 {
                break;
            }
            // El suyo, el último: queda por encima.
            let dots = (0..n).filter(|j| *j != i).chain([i]).map(|j| (j, at[j].xz()));
            let map = Piece::Map(map.dots(dots).marks(marks(i)));
            if views.len() > 2 {
                // En un cuarto de pantalla, solo el mapa, pequeño: el puesto ya va en la tarjeta.
                hud.put("mapa", i, small_map(views.len(), k), map);
                hud.drop_one("puesto", i);
                // Con más de cuatro, la vuelta también va en la tarjeta.
                if self.track.laps == 1 || views.len() > 4 {
                    hud.drop_one("vuelta", i);
                    continue;
                }
            } else {
                hud.pin("mapa", i, own, Corner::TopRight, map);
            }
            if n > 1 && views.len() < 3 {
                hud.pin("puesto", i, own, Corner::TopLeft, Piece::Place { place: self.place(i), of: n });
            }
            let time = clock(self.time(i));
            hud.pin("vuelta", i, own, Corner::TopLeft, if self.track.laps > 1 { Piece::Laps { lap: self.lap(i), of: self.track.laps, time } } else { Piece::Fact("Tiempo".into(), time) });
        }
    }

    /// Informes finales, por puesto. A quien no ha llegado se le ordena por lo lejos que iba y se
    /// queda sin marca.
    pub fn reports(&self, detail: impl Fn(usize) -> String) -> Vec<Report> {
        let key = |i: usize| match self.runners[i].end {
            Some(_) => self.time(i),
            None => 1e6 + self.left(i),
        };
        (0..self.runners.len())
            .map(|i| Report {
                place: 1 + (0..self.runners.len()).filter(|j| key(*j) < key(i)).count(),
                mark: self.runners[i].end.map(|_| self.time(i)),
                detail: detail(i),
                ..default()
            })
            .collect()
    }
}

/// Lo que rinde una CPU con esa maña, según una tabla de cuatro niveles: fácil, medio, difícil y
/// campeona.
pub fn rung(skill: f32, table: [f32; 4]) -> f32 {
    const STEPS: [f32; 4] = [0.35, 0.62, 0.86, 1.0];
    let k = (1..3).find(|k| skill < STEPS[*k]).unwrap_or(3);
    let t = ((skill - STEPS[k - 1]) / (STEPS[k] - STEPS[k - 1])).clamp(0.0, 1.0);
    table[k - 1] + (table[k] - table[k - 1]) * t
}

/// «1:07,3» o «48,2».
pub fn clock(t: f32) -> String {
    // Se redondea antes de partirlo: nunca «0:60,0».
    let tenths = (t.max(0.0) * 10.0).round() as u32;
    let (m, s) = (tenths / 600, (tenths % 600) as f32 / 10.0);
    if m == 0 { decimal(s, 1) } else { format!("{m}:{}{}", if s < 10.0 { "0" } else { "" }, decimal(s, 1)) }
}

// ---------------------------------------------------------------- Trazada

/// La buena trazada: por dónde ir y a qué velocidad en cada metro.
pub struct Line {
    side: Vec<f32>,
    speed: Vec<f32>,
    /// Metros entre muestras.
    gap: f32,
    closed: bool,
}

impl Line {
    /// La de un recorrido. `margin`: lo que se deja al borde; `grip`: aceleración lateral que se
    /// aguanta (m/s²); `top`: velocidad punta; `brake`: cuánto se puede frenar (m/s²).
    pub fn new(curve: &Curve, margin: f32, grip: f32, top: f32, brake: f32) -> Self {
        let len = curve.length();
        let n = (len / 4.0).round().max(4.0) as usize;
        let gap = len / n as f32;
        let m = if curve.closed { n } else { n + 1 };
        let spots: Vec<Spot> = (0..m).map(|k| curve.at(k as f32 * gap)).collect();
        let near = |k: isize| if curve.closed { k.rem_euclid(m as isize) as usize } else { k.clamp(0, m as isize - 1) as usize };
        let mut side = vec![0.0f32; m];
        // Una cuerda tensa que no puede salirse: cada punto va a la mitad de sus vecinos.
        for _ in 0..240 {
            for k in 0..m as isize {
                let (a, b) = (near(k - 1), near(k + 1));
                let mid = (spots[a].beside(side[a]) + spots[b].beside(side[b])) / 2.0;
                let k = k as usize;
                let room = (spots[k].half - margin).max(0.0);
                side[k] = (mid - spots[k].pos).dot(spots[k].right()).clamp(-room, room);
            }
        }
        let p = |k: isize| spots[near(k)].beside(side[near(k)]).xz();
        let mut speed: Vec<f32> = (0..m as isize)
            .map(|k| {
                let (a, b) = (p(k) - p(k - 2), p(k + 2) - p(k));
                let bend = a.angle_to(b).abs() / ((a.length() + b.length()) / 2.0).max(0.1);
                (grip / bend.max(1e-4)).sqrt().min(top)
            })
            .collect();
        speed.iter_mut().filter(|v| !v.is_finite()).for_each(|v| *v = top);
        // Antes de cada curva hay que haber frenado. Dos pasadas, por la vuelta.
        for k in (0..m as isize * 2).rev() {
            let next = speed[near(k % m as isize + 1)];
            let k = near(k % m as isize);
            speed[k] = speed[k].min((next * next + 2.0 * brake * gap).sqrt());
        }
        Self { side, speed, gap, closed: curve.closed }
    }

    /// Metros a la derecha del eje y velocidad buena en el metro `s` de la curva.
    pub fn at(&self, s: f32) -> (f32, f32) {
        let n = self.side.len();
        let k = if self.closed { (s / self.gap).rem_euclid(n as f32) } else { (s / self.gap).clamp(0.0, n as f32 - 1.0) };
        let (i, t) = (k as usize % n, k.fract());
        let j = if self.closed { (i + 1) % n } else { (i + 1).min(n - 1) };
        let mix = |v: &[f32]| v[i] + (v[j] - v[i]) * t;
        (mix(&self.side), mix(&self.speed))
    }
}

/// Cuánto hay que girar para ir a un punto: de -1 (todo a la izquierda) a 1. `sharp`, radianes de
/// desvío con los que se gira a tope.
pub fn steer(pos: Vec3, dir: Vec3, to: Vec3, sharp: f32) -> f32 {
    let (d, f) = ((to - pos).xz(), dir.xz());
    if d.length_squared() < 1e-6 { 0.0 } else { (f.angle_to(d) / sharp).clamp(-1.0, 1.0) }
}

/// Rebufo: de 0 a 1 según lo metido que se va detrás de otro, hasta `reach` metros.
pub fn draft(pos: Vec3, dir: Vec3, others: impl IntoIterator<Item = Vec3>, reach: f32) -> f32 {
    let f = dir.xz().normalize_or_zero();
    others
        .into_iter()
        .map(|o| {
            let d = (o - pos).xz();
            let (ahead, off) = (d.dot(f), d.perp_dot(f).abs());
            if ahead < 0.8 || ahead > reach { 0.0 } else { (1.0 - off / (0.8 + 0.12 * ahead)).max(0.0) * (1.0 - ahead / reach).sqrt() }
        })
        .fold(0.0, f32::max)
}

/// Choque blando entre dos que se tocan a menos de `gap` metros: los separa y reparte el empujón
/// sin que ninguno se pare. Devuelve la fuerza del golpe en m/s, si lo ha habido.
pub fn bump(a: (&mut Vec3, &mut Vec3), b: (&mut Vec3, &mut Vec3), gap: f32) -> Option<f32> {
    let d = (*b.0 - *a.0).with_y(0.0);
    let far = d.length();
    if far >= gap || (b.0.y - a.0.y).abs() > gap {
        return None;
    }
    let n = if far > 1e-3 { d / far } else { Vec3::X };
    let push = n * (gap - far) / 2.0;
    *a.0 -= push;
    *b.0 += push;
    let hit = (*a.1 - *b.1).dot(n);
    if hit > 0.0 {
        *a.1 -= n * hit * 0.7;
        *b.1 += n * hit * 0.7;
    }
    Some(hit.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level_has_its_own_rung() {
        let t = [0.5, 0.6, 0.65, 0.9];
        for (skill, v) in [(0.35, 0.5), (0.62, 0.6), (0.86, 0.65), (1.0, 0.9), (0.0, 0.5), (0.485, 0.55)] {
            assert!((rung(skill, t) - v).abs() < 1e-4, "{skill}: {}", rung(skill, t));
        }
    }

    fn ring(r: f32) -> Curve {
        let v: Vec<_> = (0..12).map(|i| { let a = i as f32 / 12.0 * std::f32::consts::TAU; (Vec3::new(a.cos() * r, 0.0, a.sin() * r), 8.0) }).collect();
        Curve::new(&v, true, 2.0)
    }

    /// Lleva a uno por el eje a `v` m/s hasta que acabe o pasen `limit` segundos.
    fn drive(race: &mut Race, speeds: &[f32], limit: f32) -> Vec<(usize, Pass)> {
        let dt = 1.0 / 60.0;
        let mut seen = vec![];
        let mut at: Vec<f32> = speeds.iter().map(|_| -3.0).collect();
        while race.clock < limit && !race.done(1e9) {
            race.tick(dt);
            for i in 0..speeds.len() {
                at[i] += speeds[i] * dt;
                match race.follow(i, race.track.at(at[i]).pos, dt) {
                    Pass::On => {}
                    p => seen.push((i, p)),
                }
            }
        }
        seen
    }

    #[test]
    fn laps_places_and_the_finish_are_counted() {
        let mut race = Race::new(Track::new(ring(50.0), 2), 2);
        let len = race.track.length;
        let seen = drive(&mut race, &[10.0, 12.0], 200.0);
        assert_eq!(seen, [(1, Pass::Lap(2)), (0, Pass::Lap(2)), (1, Pass::Finish(1)), (0, Pass::Finish(2))]);
        assert_eq!((race.place(0), race.place(1)), (2, 1));
        let want = (len + 3.0) / 12.0;
        assert!((race.time(1) - want).abs() < 0.05, "{} {want}", race.time(1));
        assert!((race.runners[1].laps.iter().sum::<f32>() - race.time(1)).abs() < 1e-3);
        let r = race.reports(|i| clock(race.time(i)));
        assert_eq!((r[1].place, r[0].place), (1, 2));
    }

    /// La llegada se repite solo cuando acaba de pasar, con la persona y la raya en el plano.
    #[test]
    fn the_finish_is_seen_again_from_the_line() {
        let mut race = Race::new(Track::new(ring(50.0), 1), 2);
        assert!(!race.crossing(&[0, 1]) && race.photo(&[0, 1], 1.0, 5.0).is_none());
        drive(&mut race, &[10.0, 12.0], 200.0);
        // La persona es la 0, que llega la última: acaba de cruzar.
        assert!(race.crossing(&[0]) && !race.crossing(&[1]));
        race.clock += BREATH;
        assert!(!race.crossing(&[0]));
        let (eye, look, fov) = race.photo(&[0], 1.0, 5.0).unwrap();
        let line = race.track.at(race.track.length).pos;
        let sight = (look - eye).normalize();
        assert!(eye.distance(line) < 8.0 && eye.y > 0.5);
        assert!(((line - eye).normalize().dot(sight)).acos() < fov, "la raya se queda fuera");
        race.clock += 1.0;
        assert!(race.photo(&[0], 1.0, 5.0).is_none());
        assert!(PHOTO.0 / PHOTO.1 < 3.0 && PHOTO.0 < 6.0);
    }

    #[test]
    fn starting_behind_the_line_or_going_back_never_gives_a_lap() {
        let mut race = Race::new(Track::new(ring(50.0), 2), 1);
        let dt = 1.0 / 60.0;
        for k in 0..600 {
            race.tick(dt);
            // De detrás de la raya, hacia atrás y otra vez hacia delante.
            let s = if k < 300 { -3.0 - k as f32 * 0.1 } else { -33.0 + (k - 300) as f32 * 0.15 };
            assert_eq!(race.follow(0, race.track.at(s).pos, dt), Pass::On);
            if k == 290 {
                assert!(race.runners[0].wrong > 2.0);
            }
        }
        assert!(race.runners[0].wrong == 0.0 && (race.runners[0].done - 11.85).abs() < 0.3, "{:?}", race.runners[0]);
    }

    #[test]
    fn who_does_not_arrive_goes_last_and_has_no_mark() {
        let mut race = Race::new(Track::new(ring(30.0), 1), 3);
        drive(&mut race, &[2.0, 12.0, 3.0], 30.0);
        assert!(!race.done(100.0) && race.done(5.0) && race.home(&[1]) && !race.home(&[0, 1]));
        let r = race.reports(|_| "x".into());
        assert_eq!(r.iter().map(|r| r.place).collect::<Vec<_>>(), [3, 1, 2]);
        assert!(r[0].mark.is_none() && r[1].mark.is_some());
    }

    #[test]
    fn an_open_stretch_and_its_grid() {
        let c = Curve::new(&[(Vec3::ZERO, 6.0), (Vec3::new(0.0, 0.0, -200.0), 6.0)], false, 2.0);
        let mut race = Race::new(Track::stretch(c, 0.0, 150.0), 1);
        let spots: Vec<Vec3> = (0..4).map(|k| race.track.grid(k, 2, 4.0, 5.0).0).collect();
        assert!(spots.iter().all(|p| p.z > 1.9), "{spots:?}");
        assert!((0..4).all(|a| (0..a).all(|b| spots[a].distance(spots[b]) > 3.9)));
        let seen = drive(&mut race, &[10.0], 60.0);
        assert_eq!(seen, [(0, Pass::Finish(1))]);
        assert!((race.time(0) - 15.0).abs() < 0.4, "{}", race.time(0));
    }

    #[test]
    fn coming_back_does_not_count_as_progress() {
        let mut race = Race::new(Track::new(ring(50.0), 1), 1);
        drive(&mut race, &[10.0], 10.0);
        let best = race.runners[0].best;
        let s = race.put(0, best - 5.0);
        assert_eq!(race.follow(0, s.pos, 0.016), Pass::On);
        assert!((race.runners[0].done - best + 5.0).abs() < 0.1 && race.runners[0].best == best);
    }

    #[test]
    fn the_leash_is_soft_and_goes_both_ways() {
        let mut race = Race::new(Track::new(ring(80.0), 3), 3);
        for (r, d) in race.runners.iter_mut().zip([300.0, 500.0, 100.0]) {
            r.done = d;
        }
        assert!((0.93..0.95).contains(&race.leash(1, &[0])) && (1.04..=1.051).contains(&race.leash(2, &[0])));
        assert_eq!(race.leash(1, &[]), 1.0);
    }

    #[test]
    fn the_good_line_cuts_the_corners_and_slows_for_them() {
        // Un óvalo: dos rectas de 120 y dos curvas de 20 de radio.
        let mut v = vec![];
        for k in 0..=6 {
            let a = k as f32 / 6.0 * std::f32::consts::PI;
            v.push((Vec3::new(60.0 + a.sin() * 20.0, 0.0, -a.cos() * 20.0), 6.0));
        }
        for k in 0..=6 {
            let a = k as f32 / 6.0 * std::f32::consts::PI;
            v.push((Vec3::new(-60.0 - a.sin() * 20.0, 0.0, a.cos() * 20.0), 6.0));
        }
        let c = Curve::new(&v, true, 2.0);
        let line = Line::new(&c, 1.0, 8.0, 20.0, 6.0);
        let all: Vec<(f32, f32)> = (0..c.length() as usize).map(|s| line.at(s as f32)).collect();
        assert!(all.iter().all(|(side, v)| side.abs() <= 5.01 && (5.0..=20.0).contains(v)), "{all:?}");
        let slow = all.iter().map(|a| a.1).fold(f32::MAX, f32::min);
        let fast = all.iter().map(|a| a.1).fold(0.0, f32::max);
        assert!(slow < 15.0 && fast > 19.0, "{slow} {fast}");
        // En mitad de la curva se va por dentro (a la derecha, que es hacia donde gira).
        assert!(line.at(20.0 * std::f32::consts::FRAC_PI_2).0 > 3.0);
    }

    #[test]
    fn steering_drafting_and_bumping() {
        let f = Vec3::NEG_Z;
        assert!(steer(Vec3::ZERO, f, Vec3::new(3.0, 0.0, -3.0), 1.0) > 0.7 && steer(Vec3::ZERO, f, Vec3::new(-3.0, 0.0, -30.0), 1.0) < 0.0);
        assert!(draft(Vec3::ZERO, f, [Vec3::new(0.0, 0.0, -3.0)], 10.0) > 0.7);
        assert_eq!(draft(Vec3::ZERO, f, [Vec3::new(0.0, 0.0, 3.0), Vec3::new(4.0, 0.0, -3.0)], 10.0), 0.0);
        let (mut p, mut v) = ([Vec3::ZERO, Vec3::X], [Vec3::X * 4.0, Vec3::ZERO]);
        let ([pa, pb], [va, vb]) = (&mut p, &mut v);
        assert!(bump((pa, va), (pb, vb), 1.5).unwrap() > 3.9);
        assert!((p[0].distance(p[1]) - 1.5).abs() < 1e-4 && v[1].x > v[0].x);
    }

    #[test]
    fn times_read_well() {
        assert_eq!((clock(48.23).as_str(), clock(59.97).as_str(), clock(67.3).as_str()), ("48,2", "1:00,0", "1:07,3"));
    }
}
