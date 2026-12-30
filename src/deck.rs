//! El tocadiscos: reproduce una canción empezando y repitiéndose donde haga falta, y entra y
//! sale con un fundido corto en el que se le van apagando los agudos. Así el cambio de una a
//! otra casi no se nota y nunca hay un chasquido.

use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use bevy::audio::{Decodable, Source};
use bevy::prelude::*;
use crossbeam_channel::{Receiver, bounded};

/// Segundos que dura cada fundido, de entrada o de salida.
pub const FADE: f32 = 0.35;
/// Corte del filtro paso-bajo: abierto del todo y al final de una salida.
const OPEN: f32 = 18_000.0;
const SHUT: f32 = 450.0;

type Bytes = Arc<[u8]>;
type Decoder = rodio::Decoder<Cursor<Bytes>>;

/// Mandos de una canción que ya está sonando en el hilo de audio.
#[derive(Default, Debug)]
pub struct Remote {
    leave: AtomicBool,
    jump: AtomicBool,
    millis: AtomicU32,
}

impl Remote {
    /// Se va apagando hasta terminar.
    pub fn leave(&self) {
        self.leave.store(true, Ordering::Relaxed);
    }

    /// Salta al punto de repetición, con su fundido.
    #[cfg(test)]
    pub fn jump(&self) {
        self.jump.store(true, Ordering::Relaxed);
    }

    /// Por dónde va, en segundos.
    #[cfg(test)]
    pub fn position(&self) -> f32 {
        self.millis.load(Ordering::Relaxed) as f32 / 1000.0
    }
}

/// Canción lista para sonar.
#[derive(Asset, TypePath, Clone)]
pub struct Track {
    bytes: Bytes,
    /// Segundo en el que empieza.
    pub start: f32,
    /// Segundo al que vuelve al acabar. Sin él, suena una sola vez.
    pub repeat: Option<f32>,
    pub remote: Arc<Remote>,
}

impl Track {
    pub fn new(bytes: Bytes, start: f32, repeat: Option<f32>) -> Self {
        Self { bytes, start, repeat, remote: default() }
    }
}

/// Canción abierta y colocada en un segundo. Se avanza leyendo, que es exacto con cualquier
/// formato; si acaba antes, empieza desde el principio.
fn open(bytes: &Bytes, at: f32) -> Option<Decoder> {
    let fresh = || Decoder::new(Cursor::new(bytes.clone())).ok();
    let mut d = fresh()?;
    if at > 0.0 {
        // Con WAV y FLAC se salta sin leer; lo demás se descodifica hasta allí.
        if d.try_seek(Duration::from_secs_f32(at)).is_err() {
            d = fresh()?;
            let skip = (at * d.sample_rate() as f32) as usize * d.channels().max(1) as usize;
            if skip > 0 && d.nth(skip - 1).is_none() {
                return fresh();
            }
        }
    }
    Some(d)
}

/// Deja preparada en otro hilo la vuelta siguiente: descodificar diez segundos dentro del hilo
/// de audio se oiría como un corte.
fn prepare(bytes: Bytes, at: f32) -> Receiver<Decoder> {
    let (tx, rx) = bounded(1);
    std::thread::spawn(move || {
        if let Some(d) = open(&bytes, at) {
            let _ = tx.send(d);
        }
    });
    rx
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    In,
    Out,
    /// Baja para saltar a otro punto.
    Jump,
}

pub struct Deck {
    bytes: Bytes,
    now: Option<Decoder>,
    next: Option<Receiver<Decoder>>,
    repeat: Option<f32>,
    remote: Arc<Remote>,
    channels: u16,
    rate: u32,
    /// Canal de la muestra que toca.
    lane: u16,
    frames: u64,
    offset: f32,
    way: Way,
    /// De 0, callada, a 1.
    level: f32,
    gain: f32,
    blend: f32,
    low: [f32; 8],
    /// Muestras seguidas que ha dado la vuelta actual, para no repetir sin fin un archivo vacío.
    given: u64,
}

impl Deck {
    fn new(t: &Track) -> Self {
        let now = open(&t.bytes, t.start);
        let (channels, rate) = now.as_ref().map_or((2, 44_100), |d| (d.channels().max(1), d.sample_rate().max(8_000)));
        Self {
            next: t.repeat.map(|at| prepare(t.bytes.clone(), at)),
            bytes: t.bytes.clone(),
            now,
            repeat: t.repeat,
            remote: t.remote.clone(),
            channels,
            rate,
            lane: 0,
            frames: 0,
            offset: t.start,
            way: Way::In,
            level: 0.0,
            gain: 0.0,
            blend: 1.0,
            low: [0.0; 8],
            given: 0,
        }
    }

    /// Pasa a la vuelta siguiente, que ya estaba preparada.
    fn turn(&mut self) -> bool {
        let (Some(at), Some(rx)) = (self.repeat, self.next.take()) else { return false };
        self.now = rx.recv_timeout(Duration::from_secs(2)).ok();
        self.next = Some(prepare(self.bytes.clone(), at));
        (self.frames, self.offset, self.given) = (0, at, 0);
        self.now.is_some()
    }

    /// Una vez por cuadro de sonido: volumen, filtro y órdenes pendientes. `false` si ya acabó.
    fn step(&mut self) -> bool {
        if self.remote.leave.load(Ordering::Relaxed) {
            self.way = Way::Out;
        } else if self.way == Way::In && self.repeat.is_some() && self.remote.jump.swap(false, Ordering::Relaxed) {
            self.way = Way::Jump;
        }
        let by = 1.0 / (FADE * self.rate as f32);
        self.level = (self.level + if self.way == Way::In { by } else { -by }).clamp(0.0, 1.0);
        if self.level <= 0.0 {
            match self.way {
                Way::Out => return false,
                Way::Jump => {
                    self.way = Way::In;
                    if !self.turn() {
                        return false;
                    }
                }
                Way::In => {}
            }
        }
        // Curva suave en los dos extremos, sin quiebros que suenen a clic.
        self.gain = self.level * self.level * (3.0 - 2.0 * self.level);
        self.blend = if self.level >= 1.0 {
            1.0
        } else {
            let cut = (SHUT * (OPEN / SHUT).powf(self.level)).min(self.rate as f32 * 0.45);
            1.0 - (-std::f32::consts::TAU * cut / self.rate as f32).exp()
        };
        self.frames += 1;
        if self.frames.is_multiple_of(1024) {
            let at = self.offset + self.frames as f32 / self.rate as f32;
            self.remote.millis.store((at * 1000.0) as u32, Ordering::Relaxed);
        }
        true
    }
}

impl Iterator for Deck {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.lane == 0 && !self.step() {
            return None;
        }
        let raw = loop {
            match self.now.as_mut()?.next() {
                Some(s) => break s as f32 / 32_768.0,
                None => {
                    // Un archivo que no da nada no se repite.
                    if self.given == 0 {
                        // No llega al punto de entrada: se toca desde el principio.
                        if self.offset <= 0.0 {
                            return None;
                        }
                        (self.now, self.offset, self.frames) = (open(&self.bytes, 0.0), 0.0, 0);
                    } else if !self.turn() {
                        return None;
                    }
                    self.lane = 0;
                }
            }
        };
        self.given += 1;
        let low = &mut self.low[self.lane as usize % 8];
        *low += (raw - *low) * self.blend;
        let out = *low * self.gain;
        self.lane = (self.lane + 1) % self.channels;
        Some(out)
    }
}

impl Source for Deck {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        self.channels
    }
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Decodable for Track {
    type DecoderItem = f32;
    type Decoder = Deck;

    fn decoder(&self) -> Deck {
        Deck::new(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: usize = 8_000;

    /// WAV de `seconds` en el que cada segundo vale distinto: así se sabe por dónde va.
    fn ladder(seconds: usize) -> Bytes {
        let data: Vec<u8> = (0..seconds * RATE).flat_map(|i| ((i / RATE + 1) as i16 * 1000).to_le_bytes()).collect();
        let mut w = Vec::new();
        w.extend(b"RIFF");
        w.extend((36 + data.len() as u32).to_le_bytes());
        w.extend(b"WAVEfmt ");
        w.extend(16u32.to_le_bytes());
        w.extend(1u16.to_le_bytes());
        w.extend(1u16.to_le_bytes());
        w.extend((RATE as u32).to_le_bytes());
        w.extend((RATE as u32 * 2).to_le_bytes());
        w.extend(2u16.to_le_bytes());
        w.extend(16u16.to_le_bytes());
        w.extend(b"data");
        w.extend((data.len() as u32).to_le_bytes());
        w.extend(data);
        w.into()
    }

    /// En qué segundo de la canción está cada muestra.
    fn second(v: f32) -> usize {
        ((v * 32_768.0 / 1000.0).round() as usize).saturating_sub(1)
    }

    #[test]
    fn starts_and_repeats_where_told() {
        // Desde el principio y, al acabar, vuelta al segundo 10.
        let t = Track::new(ladder(12), 0.0, Some(10.0));
        let s: Vec<f32> = t.decoder().take(RATE * 16).collect();
        let at = |sec: f32| second(s[(sec * RATE as f32) as usize]);
        assert_eq!([0.6, 5.5, 11.5, 12.5, 13.5, 14.5, 15.5].map(at), [0, 5, 11, 10, 11, 10, 11]);
        // Al volver de un minijuego entra directamente por el 10.
        let t = Track::new(ladder(12), 10.0, Some(10.0));
        let s: Vec<f32> = t.decoder().take(RATE * 3).collect();
        assert_eq!([0.6, 1.5, 2.5].map(|x: f32| second(s[(x * RATE as f32) as usize])), [10, 11, 10]);
        // Las que suenan una vez, se acaban.
        assert_eq!(Track::new(ladder(2), 0.0, None).decoder().count(), RATE * 2);
    }

    #[test]
    fn fades_have_no_clicks() {
        let t = Track::new(ladder(6), 3.0, Some(3.0));
        let mut d = t.decoder();
        let mut s: Vec<f32> = d.by_ref().take(RATE / 2).collect();
        assert!(s[0].abs() < 1e-3 && s[RATE / 20].abs() < s[RATE / 2 - 1].abs());
        t.remote.leave();
        let tail: Vec<f32> = d.collect();
        let long = tail.len() as f32 / RATE as f32;
        assert!((0.30..=0.40).contains(&long), "{long}");
        assert!(tail.last().unwrap().abs() < 1e-3);
        s.extend(tail);
        assert!(s.windows(2).all(|w| (w[1] - w[0]).abs() < 0.01), "hay un salto brusco");
    }

    /// Al saltarse la presentación, la música salta también.
    #[test]
    fn skipping_jumps_to_the_repeat_point() {
        let t = Track::new(ladder(12), 0.0, Some(10.0));
        let mut d = t.decoder();
        d.by_ref().take(RATE * 2).for_each(drop);
        assert!((1.8..2.1).contains(&t.remote.position()));
        t.remote.jump();
        let s: Vec<f32> = d.take(RATE).collect();
        assert_eq!(second(s[RATE - 1]), 10);
    }

    #[test]
    fn nonsense_is_silence() {
        for bytes in [Vec::new(), b"nada de esto es musica".to_vec()] {
            assert_eq!(Track::new(bytes.into(), 10.0, Some(10.0)).decoder().count(), 0);
        }
        // Más corta que su punto de entrada: suena desde el principio.
        assert!(Track::new(ladder(2), 10.0, Some(10.0)).decoder().take(RATE * 3).count() == RATE * 3);
    }
}
