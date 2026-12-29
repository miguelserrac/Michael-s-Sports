//! Efectos de sonido; la música es cosa de `music.rs`. Se sintetizan al arrancar en forma de WAV en memoria:
//! no hay ningún archivo externo. Sin dispositivo de audio, todo sigue igual en silencio.
//!
//! Para que suene algo basta con `sfx(&mut commands, Sfx::Pop)`.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use bevy::audio::Volume as Gain;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::music::Settings;
use crate::ui::{Activate, UiAction};

/// Muestras por segundo; de sobra para efectos cortos y rápido de sintetizar.
const RATE: u32 = 32_000;
/// Dos sonidos iguales más juntos que esto se oyen como uno.
const GAP: f32 = 0.045;
/// Sonidos a la vez como mucho.
const VOICES: usize = 20;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sfx {
    /// Botones y emotes.
    Pop,
    /// Dado rodando.
    Dice,
    /// El dado se para.
    Land,
    /// Salto de casilla.
    Hop,
    /// Casilla o resultado bueno.
    Good,
    /// Casilla o resultado malo.
    Bad,
    Volcano,
    Ufo,
    /// 3, 2, 1…
    Tick,
    /// ¡YA!
    Go,
    /// Barril en la cabeza.
    Bonk,
    /// Onda sísmica.
    Quake,
    /// Algo sale volando.
    Whoosh,
    /// Muralla que se derrumba.
    Crumble,
    Splash,
    Fanfare,
    /// Cuchillo contra la tabla.
    Chop,
    /// Latido.
    Heart,
    /// Obturador de cámara.
    Shutter,
    /// Bombazo de aire.
    Puff,
    /// Globo que revienta.
    Burst,
    /// Corchazo en una tablilla.
    Shot,
    /// Las cuatro notas de Simón.
    Note(u8),
    /// Tren que cruza la estación.
    Train,
    Rocket,
    /// Calambrazo.
    Zap,
    /// Timbre de bicicleta.
    Bell,
    Wind,
    /// Frenazo sobre el hielo.
    Skid,
}

impl Sfx {
    pub const ALL: [Sfx; 32] = [
        Sfx::Pop, Sfx::Dice, Sfx::Land, Sfx::Hop, Sfx::Good, Sfx::Bad, Sfx::Volcano, Sfx::Ufo, Sfx::Tick, Sfx::Go, Sfx::Bonk, Sfx::Quake,
        Sfx::Whoosh, Sfx::Crumble, Sfx::Splash, Sfx::Fanfare, Sfx::Chop, Sfx::Heart, Sfx::Shutter, Sfx::Puff, Sfx::Burst, Sfx::Shot,
        Sfx::Note(0), Sfx::Note(1), Sfx::Note(2), Sfx::Note(3), Sfx::Train, Sfx::Rocket, Sfx::Zap, Sfx::Bell, Sfx::Wind, Sfx::Skid,
    ];

    /// Volumen propio: lo que se repite mucho suena más flojo.
    fn level(self) -> f32 {
        match self {
            Sfx::Hop | Sfx::Puff => 0.32,
            Sfx::Chop | Sfx::Heart | Sfx::Wind | Sfx::Bell => 0.42,
            Sfx::Pop | Sfx::Dice | Sfx::Land => 0.45,
            Sfx::Quake | Sfx::Tick | Sfx::Whoosh | Sfx::Bad => 0.55,
            _ => 0.7,
        }
    }

    /// Onda sin normalizar.
    fn wave(self) -> Wave {
        match self {
            Sfx::Pop => tone(0.09, |t| 480.0 + 5_200.0 * t, |t| decay(t, 0.03), sine),
            Sfx::Dice => {
                // Golpecitos de madera que se van espaciando.
                let mut w = Wave::silence(0.95);
                let mut at = 0.0;
                for k in 0..14 {
                    let f = 900.0 + 260.0 * ((k * 7) % 5) as f32;
                    w.add(at, &tone(0.05, move |_| f, |t| decay(t, 0.009), triangle), 0.8);
                    w.add(at, &noise(0.03, |_| 3_500.0, |t| decay(t, 0.006), k), 0.5);
                    at += 0.045 + 0.003 * k as f32;
                }
                w
            }
            Sfx::Land => {
                let mut w = tone(0.2, |t| 230.0 - 300.0 * t, |t| decay(t, 0.05), triangle);
                w.add(0.0, &noise(0.05, |_| 2_400.0, |t| decay(t, 0.01), 3), 0.5);
                w.add(0.03, &tone(0.16, |_| 1_320.0, |t| decay(t, 0.05), sine), 0.35);
                w
            }
            Sfx::Hop => tone(0.2, |t| 300.0 + 900.0 * t + 26.0 * (t * 95.0).sin(), |t| decay(t, 0.07), sine),
            Sfx::Good => {
                let mut w = Wave::silence(0.7);
                for (at, f) in [(0.0, 1_046.5), (0.09, 1_568.0)] {
                    w.add(at, &bell(0.6, f), 0.6);
                }
                w
            }
            // Dos notas que se desinflan, con el filtro cerrándose: «uah, uah».
            Sfx::Bad => {
                let mut w = Wave::silence(0.62);
                for (at, f, long) in [(0.0, 233.0, 0.22), (0.2, 185.0, 0.4)] {
                    let note = tone(long, move |t| f * (1.0 - 0.35 * t), move |t| swell(t, long), saw);
                    w.add(at, &note.low_pass(move |t| 260.0 + 1_300.0 * (t / long * PI).sin()), 0.8);
                }
                w
            }
            Sfx::Volcano => {
                let mut w = noise(2.4, |t| 130.0 + 90.0 * (t * 7.0).sin(), |t| (t * 5.0).min(1.0) * decay((t - 0.6).max(0.0), 0.6), 11);
                w.level(1.0);
                w.add(0.0, &tone(2.2, |t| 46.0 + 7.0 * (t * 11.0).sin(), |t| (t * 6.0).min(1.0) * decay((t - 0.5).max(0.0), 0.55), sine), 0.8);
                w.add(0.05, &noise(0.7, |t| 900.0 - 900.0 * t, |t| decay(t, 0.16), 5), 1.2);
                w
            }
            Sfx::Ufo => tone(1.5, |t| 620.0 + 210.0 * (t * 19.0).sin() + 160.0 * (t * 2.4).sin(), |t| swell(t, 1.5) * (0.75 + 0.25 * (t * 38.0).sin()), sine),
            Sfx::Tick => tone(0.18, |_| 659.3, |t| decay(t, 0.05), triangle),
            Sfx::Go => {
                let mut w = Wave::silence(0.6);
                for f in [784.0, 1_046.5, 1_318.5] {
                    w.add(0.0, &tone(0.6, move |_| f, |t| decay(t, 0.16), triangle), 0.4);
                }
                w
            }
            Sfx::Bonk => {
                let mut w = tone(0.3, |t| 170.0 - 260.0 * t, |t| decay(t, 0.07), triangle);
                w.add(0.0, &noise(0.12, |_| 1_800.0, |t| decay(t, 0.02), 9), 0.9);
                // Muelle cómico.
                w.add(0.07, &tone(0.45, |t| 380.0 - 380.0 * t + 90.0 * (t * 75.0).sin(), |t| decay(t, 0.14), sine), 0.55);
                w
            }
            Sfx::Quake => {
                let mut w = tone(0.55, |t| 120.0 * (-3.0 * t).exp() + 38.0, |t| decay(t, 0.17), sine);
                w.add(0.0, &noise(0.5, |t| 420.0 - 600.0 * t, |t| decay(t, 0.12), 21), 1.1);
                w
            }
            Sfx::Whoosh => noise(0.6, |t| 500.0 + 3_200.0 * (t / 0.6 * PI).sin().max(0.0), |t| swell(t, 0.6), 31),
            Sfx::Crumble => {
                let mut w = noise(1.1, |t| 700.0 - 450.0 * t, |t| decay(t, 0.3), 41);
                for k in 0..9 {
                    let f = 95.0 + 23.0 * ((k * 5) % 7) as f32;
                    w.add(0.05 + 0.09 * k as f32, &tone(0.16, move |_| f, |t| decay(t, 0.035), triangle), 0.5);
                }
                w
            }
            Sfx::Splash => noise(0.7, |t| 5_200.0 * (-3.5 * t).exp() + 500.0, |t| (t * 60.0).min(1.0) * decay(t, 0.17), 51),
            Sfx::Fanfare => {
                let mut w = Wave::silence(1.7);
                let brass = |f: f32, long: f32| {
                    tone(long, move |t| f * (1.0 + 0.004 * (t * 34.0).sin()), move |t| (t * 45.0).min(1.0) * ((long - t) * 9.0).clamp(0.0, 1.0), saw).low_pass(|_| 2_300.0)
                };
                for (at, f, long) in [(0.0, 392.0, 0.15), (0.15, 523.3, 0.15), (0.3, 659.3, 0.15), (0.45, 784.0, 0.32), (0.77, 659.3, 0.13)] {
                    w.add(at, &brass(f, long), 0.7);
                }
                for f in [523.3, 659.3, 784.0, 1_046.5] {
                    w.add(0.9, &brass(f, 0.78), 0.36);
                }
                w
            }
            Sfx::Chop => {
                let mut w = tone(0.12, |t| 330.0 - 900.0 * t, |t| decay(t, 0.022), triangle);
                w.add(0.0, &noise(0.08, |_| 4_200.0, |t| decay(t, 0.012), 61), 0.8);
                w
            }
            Sfx::Heart => {
                let mut w = Wave::silence(0.4);
                for (at, f) in [(0.0, 62.0), (0.15, 52.0)] {
                    w.add(at, &tone(0.2, move |t| f + 60.0 * (-26.0 * t).exp(), |t| decay(t, 0.055), sine), 0.9);
                }
                w
            }
            Sfx::Shutter => {
                let mut w = Wave::silence(0.3);
                for (at, cut, k) in [(0.0, 5_200.0, 71), (0.085, 3_100.0, 72)] {
                    w.add(at, &noise(0.07, move |_| cut, |t| decay(t, 0.011), k), 0.9);
                }
                w.add(0.1, &tone(0.18, |t| 2_600.0 + 900.0 * t, |t| decay(t, 0.05), sine), 0.12);
                w
            }
            Sfx::Puff => noise(0.16, |t| 1_700.0 - 6_000.0 * t, |t| swell(t, 0.16), 81),
            Sfx::Burst => {
                let mut w = noise(0.35, |t| 7_000.0 * (-9.0 * t).exp() + 400.0, |t| decay(t, 0.05), 91);
                w.add(0.0, &tone(0.2, |t| 260.0 - 700.0 * t, |t| decay(t, 0.04), sine), 0.9);
                w
            }
            Sfx::Shot => {
                let mut w = tone(0.1, |t| 700.0 - 3_800.0 * t, |t| decay(t, 0.022), sine);
                w.add(0.03, &tone(0.2, |_| 410.0, |t| decay(t, 0.035), triangle), 0.7);
                w.add(0.03, &noise(0.06, |_| 2_600.0, |t| decay(t, 0.01), 95), 0.6);
                w
            }
            Sfx::Note(k) => {
                let f = [329.6, 440.0, 554.4, 659.3][k as usize % 4];
                let mut w = tone(0.38, move |_| f, |t| (t * 90.0).min(1.0) * decay(t, 0.16), triangle);
                w.add(0.0, &tone(0.38, move |_| f * 2.0, |t| (t * 90.0).min(1.0) * decay(t, 0.09), sine), 0.3);
                w
            }
            Sfx::Train => {
                // Silbato y traqueteo.
                let mut w = noise(2.4, |t| 380.0 + 120.0 * (t * 40.0).sin(), |t| swell(t, 2.4) * (0.55 + 0.45 * (t * 34.0).sin().max(0.0)), 101);
                for f in [523.0, 622.0, 740.0] {
                    w.add(0.05, &tone(0.75, move |t| f * (1.0 + 0.01 * (t * 30.0).sin()), |t| swell(t, 0.75), triangle), 0.3);
                }
                w
            }
            Sfx::Rocket => {
                let mut w = noise(2.4, |t| 260.0 + 700.0 * (t / 2.4), |t| (t * 4.0).min(1.0) * decay((t - 0.9).max(0.0), 0.5), 111);
                w.add(0.0, &tone(2.2, |t| 52.0 + 16.0 * t, |t| (t * 5.0).min(1.0) * decay((t - 0.8).max(0.0), 0.45), sine), 0.7);
                w
            }
            Sfx::Zap => {
                let mut w = tone(0.5, |t| 95.0 + 70.0 * ((t * 47.0).sin() * (t * 113.0).sin()), |t| swell(t, 0.5) * (0.4 + 0.6 * (t * 170.0).sin().abs()), saw).low_pass(|_| 3_200.0);
                w.add(0.0, &noise(0.5, |_| 6_000.0, |t| swell(t, 0.5) * (t * 130.0).sin().max(0.0), 121), 0.5);
                w
            }
            Sfx::Bell => {
                let mut w = Wave::silence(0.7);
                for k in 0..4 {
                    w.add(0.08 * k as f32, &bell(0.4, 2_093.0), 0.5);
                }
                w
            }
            Sfx::Wind => noise(1.9, |t| 500.0 + 900.0 * (t / 1.9 * PI).sin().max(0.0) + 160.0 * (t * 9.0).sin(), |t| swell(t, 1.9), 131),
            Sfx::Skid => noise(1.1, |t| 3_800.0 - 2_600.0 * t, |t| (t * 20.0).min(1.0) * ((1.1 - t) * 1.4).clamp(0.0, 1.0), 141),
        }
    }

    /// Archivo WAV completo (PCM de 16 bits, mono).
    pub fn wav(self) -> Vec<u8> {
        let mut w = self.wave();
        w.level(self.level());
        w.wav()
    }
}

fn decay(t: f32, half: f32) -> f32 {
    (-t / half).exp()
}

/// Sube y baja a lo largo de `long` segundos.
fn swell(t: f32, long: f32) -> f32 {
    (t / long * PI).sin().max(0.0)
}

fn sine(p: f32) -> f32 {
    (p * TAU).sin()
}

fn triangle(p: f32) -> f32 {
    1.0 - 4.0 * ((p + 0.25).fract() - 0.5).abs()
}

fn saw(p: f32) -> f32 {
    2.0 * (p + 0.5).fract() - 1.0
}

struct Wave(Vec<f32>);

fn samples(seconds: f32) -> usize {
    (seconds * RATE as f32) as usize
}

fn tone(seconds: f32, freq: impl Fn(f32) -> f32, amp: impl Fn(f32) -> f32, shape: fn(f32) -> f32) -> Wave {
    let mut phase = 0.0;
    Wave(
        (0..samples(seconds))
            .map(|i| {
                let t = i as f32 / RATE as f32;
                phase = (phase + freq(t).max(1.0) / RATE as f32).fract();
                shape(phase) * amp(t)
            })
            .collect(),
    )
}

/// Ruido filtrado, siempre el mismo para cada semilla.
fn noise(seconds: f32, cutoff: impl Fn(f32) -> f32, amp: impl Fn(f32) -> f32, seed: u32) -> Wave {
    let mut x = seed.wrapping_mul(2_654_435_761) | 1;
    let raw = Wave(
        (0..samples(seconds))
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                x as f32 / u32::MAX as f32 * 2.0 - 1.0
            })
            .collect(),
    );
    let mut w = raw.low_pass(cutoff);
    w.level(1.0);
    w.0.iter_mut().enumerate().for_each(|(i, v)| *v *= amp(i as f32 / RATE as f32));
    w
}

fn bell(seconds: f32, f: f32) -> Wave {
    let mut w = Wave::silence(seconds);
    for (ratio, gain, half) in [(1.0, 1.0, 0.16), (2.0, 0.35, 0.09), (3.01, 0.18, 0.05)] {
        w.add(0.0, &tone(seconds, move |_| f * ratio, move |t| decay(t, half), sine), gain);
    }
    w
}

impl Wave {
    fn silence(seconds: f32) -> Self {
        Self(vec![0.0; samples(seconds)])
    }

    /// Suma otra onda a partir del segundo `at`.
    fn add(&mut self, at: f32, other: &Wave, gain: f32) {
        for (a, b) in self.0.iter_mut().skip(samples(at)).zip(&other.0) {
            *a += b * gain;
        }
    }

    /// Filtro suave de un polo cuyo corte cambia con el tiempo.
    fn low_pass(self, cutoff: impl Fn(f32) -> f32) -> Self {
        let mut y = 0.0;
        Self(
            self.0
                .into_iter()
                .enumerate()
                .map(|(i, x)| {
                    let k = 1.0 - (-TAU * cutoff(i as f32 / RATE as f32).max(20.0) / RATE as f32).exp();
                    y += (x - y) * k;
                    y
                })
                .collect(),
        )
    }

    /// Ajusta el pico a `peak`.
    fn level(&mut self, peak: f32) {
        let max = self.0.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        if max > 0.0 {
            self.0.iter_mut().for_each(|v| *v *= peak / max);
        }
    }

    fn wav(&self) -> Vec<u8> {
        let n = self.0.len();
        let bytes = (n * 2) as u32;
        let mut v = Vec::with_capacity(44 + n * 2);
        v.extend(b"RIFF");
        v.extend((36 + bytes).to_le_bytes());
        v.extend(b"WAVEfmt ");
        v.extend(16u32.to_le_bytes());
        v.extend(1u16.to_le_bytes()); // PCM
        v.extend(1u16.to_le_bytes()); // un canal
        v.extend(RATE.to_le_bytes());
        v.extend((RATE * 2).to_le_bytes());
        v.extend(2u16.to_le_bytes());
        v.extend(16u16.to_le_bytes());
        v.extend(b"data");
        v.extend(bytes.to_le_bytes());
        // Entrada y salida de unos milisegundos: sin chasquidos.
        let edge = samples(0.003) as f32;
        for (i, x) in self.0.iter().enumerate() {
            let fade = (i as f32 / edge).min((n - 1 - i) as f32 / edge).min(1.0);
            v.extend((((x * fade).clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes());
        }
        v
    }
}

/// Volumen de todo, el del botón de la esquina. Música y efectos llevan además el suyo.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Volume {
    #[default]
    High,
    Medium,
    Mute,
}

impl Volume {
    pub fn next(self) -> Self {
        match self {
            Volume::High => Volume::Medium,
            Volume::Medium => Volume::Mute,
            Volume::Mute => Volume::High,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Volume::High => "Alto",
            Volume::Medium => "Medio",
            Volume::Mute => "Silencio",
        }
    }

    pub fn gain(self) -> f32 {
        match self {
            Volume::High => 1.0,
            Volume::Medium => 0.4,
            Volume::Mute => 0.0,
        }
    }
}

/// Pide que suene un efecto.
#[derive(Message, Clone, Copy, Debug)]
pub struct Play(pub Sfx);

pub fn sfx(commands: &mut Commands, s: Sfx) {
    commands.write_message(Play(s));
}

#[derive(Resource, Default)]
struct Bank(HashMap<Sfx, (Handle<AudioSource>, f32)>);

/// Un sonido en marcha y lo que le queda. Se borra por tiempo, no al acabar de sonar:
/// así tampoco se acumulan si no hay altavoces.
#[derive(Component)]
struct Voice(Sfx, f32);

pub fn plugin(app: &mut App) {
    app.add_message::<Play>().init_resource::<Bank>().add_systems(Startup, synthesize).add_systems(PostUpdate, (clicks, play).chain());
}

fn synthesize(mut bank: ResMut<Bank>, mut sources: ResMut<Assets<AudioSource>>) {
    for s in Sfx::ALL {
        let bytes = s.wav();
        let seconds = (bytes.len() - 44) as f32 / 2.0 / RATE as f32;
        bank.0.insert(s, (sources.add(AudioSource { bytes: bytes.into() }), seconds));
    }
}

/// Todo botón, venga del ratón, del teclado o de un móvil, suena al pulsarse.
fn clicks(mut actions: MessageReader<Activate>, mut out: MessageWriter<Play>) {
    if actions.read().any(|a| a.0 != UiAction::Default) {
        out.write(Play(Sfx::Pop));
    }
}

fn play(mut commands: Commands, time: Res<Time<Real>>, bank: Res<Bank>, settings: Res<Settings>, mut requests: MessageReader<Play>, mut voices: Query<(Entity, &mut Voice)>) {
    let gain = settings.sfx_gain();
    let mut live = Vec::new();
    for (e, mut v) in &mut voices {
        v.1 -= time.delta_secs();
        if v.1 <= 0.0 || gain <= 0.0 {
            commands.entity(e).despawn();
        } else {
            live.push((v.0, v.1));
        }
    }
    for Play(s) in requests.read() {
        let Some((source, seconds)) = bank.0.get(s) else { continue };
        let life = seconds + 0.25;
        if gain <= 0.0 || live.len() >= VOICES || live.iter().any(|(o, left)| o == s && life - left < GAP) {
            continue;
        }
        live.push((*s, life));
        commands.spawn((AudioPlayer(source.clone()), PlaybackSettings::ONCE.with_volume(Gain::Linear(gain)), Voice(*s, life)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::audio::Decodable;

    #[test]
    fn every_effect_is_a_valid_clean_wav() {
        for s in Sfx::ALL {
            let w = s.wav();
            let u32_at = |i: usize| u32::from_le_bytes(w[i..i + 4].try_into().unwrap());
            assert_eq!((&w[..4], &w[8..16], &w[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]), "{s:?}");
            assert_eq!((u32_at(4) as usize, u32_at(24), u32_at(40) as usize), (w.len() - 8, RATE, w.len() - 44), "{s:?}");
            let pcm: Vec<i16> = w[44..].as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
            let seconds = pcm.len() as f32 / RATE as f32;
            assert!((0.05..2.6).contains(&seconds), "{s:?} dura {seconds}");
            let peak = pcm.iter().map(|v| v.unsigned_abs()).max().unwrap();
            assert!((8_000..=24_000).contains(&peak), "{s:?}: pico {peak}");
            assert!(pcm[0].abs() < 50 && pcm[pcm.len() - 1].abs() < 50, "{s:?} chasquea");
            let mean = pcm.iter().map(|v| *v as f64).sum::<f64>() / pcm.len() as f64;
            assert!(mean.abs() < 900.0, "{s:?}: desplazado {mean}");
        }
    }

    #[test]
    fn effects_decode_like_the_game_does() {
        for s in Sfx::ALL {
            let bytes = s.wav();
            let n = (bytes.len() - 44) / 2;
            assert_eq!(AudioSource { bytes: bytes.into() }.decoder().count(), n, "{s:?}");
        }
    }

    #[test]
    fn volume_cycles_through_its_three_levels() {
        let v = Volume::default();
        assert_eq!([v, v.next(), v.next().next()].map(Volume::label), ["Alto", "Medio", "Silencio"]);
        assert_eq!(v.next().next().next(), v);
        assert_eq!(Volume::Mute.gain(), 0.0);
    }
}
