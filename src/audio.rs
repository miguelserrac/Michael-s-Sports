//! Efectos de sonido; la música es cosa de `music.rs`. Se sintetizan al arrancar, en un hilo aparte
//! y en forma de WAV en memoria: no hay ningún archivo externo. Sin dispositivo de audio, todo
//! sigue igual en silencio.
//!
//! - Algo que pasa: `sfx(&mut commands, Sfx::Racket)`, o `sfx_with(&mut commands, Sfx::Racket,
//!   fuerza, tono)`. Los golpes varían solos un poco de tono para no cansar.
//! - Algo que dura (un motor, la bola rodando, el público): `loops.hum(Loop::Engine, 0, volumen,
//!   tono)` **en cada fotograma** mientras deba oírse, con `mut loops: ResMut<Loops>`. En cuanto se
//!   deja de pedir, se apaga con suavidad: no hay nada que parar ni que limpiar.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::{Arc, OnceLock};

use bevy::audio::{AudioSinkPlayback, Volume as Gain};
use bevy::prelude::*;
use crossbeam_channel::{Receiver, unbounded};
use serde::{Deserialize, Serialize};

use crate::music::Settings;
use crate::ui::{Activate, UiAction};

/// Muestras por segundo; de sobra para efectos cortos y rápido de sintetizar.
const RATE: u32 = 32_000;
/// Dos sonidos iguales más juntos que esto se oyen como uno.
const GAP: f32 = 0.045;
/// Sonidos a la vez como mucho.
const VOICES: usize = 24;
/// Bucles a la vez como mucho.
const HUMS: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sfx {
    // ---- Menús y marco
    /// Botones.
    Pop,
    /// El foco pasa a otro botón.
    Move,
    /// Cambio de pantalla.
    Slide,
    /// 3, 2, 1…
    Tick,
    /// ¡YA!
    Go,
    /// Algo bueno.
    Good,
    /// Algo malo.
    Bad,
    Fanfare,
    /// Insignia ganada.
    Badge,
    /// Récord de la casa.
    Record,
    /// Subida de rango.
    RankUp,
    /// «X te reta».
    Challenge,
    /// Boya, puerta o aro superado.
    Gate,
    Whistle,
    // ---- Aire, agua e impactos
    /// Algo sale volando.
    Whoosh,
    /// Salpicadura.
    Splash,
    /// Chapuzón de cuerpo entero.
    Dive,
    /// Golpe torpe contra algo.
    Bonk,
    /// Impacto que tiembla.
    Quake,
    /// Globo que revienta.
    Burst,
    /// Paracaídas que se abre.
    Canopy,
    // ---- Bolos. De menos a más: `Pins(0)` unos pocos, `Pins(1)` muchos y `Pins(2)` pleno.
    Pins(u8),
    /// La bola toca la pista.
    BallDown,
    /// Canalón.
    Gutter,
    // ---- Raquetas
    Racket,
    /// Pala de tenis de mesa.
    Paddle,
    /// Bote de pelota de tenis.
    Bounce,
    /// Bote en la mesa.
    TableBounce,
    /// La bola se queda en la red.
    NetHit,
    // ---- Arco y hojas
    /// Crujido al tensar.
    BowDraw,
    BowString,
    ArrowHit,
    /// Choque de dos hojas.
    Clash,
    /// Tajo al aire.
    Slash,
    /// Tajo que corta algo.
    Slice,
    // ---- Golf y disco
    Club,
    Putt,
    /// Bola dentro del hoyo.
    Hole,
    Sand,
    /// Coger algo al vuelo, con las manos o los dientes.
    Catch,
    /// Canasta de disco: cadenas.
    Chains,
    Bark,
    // ---- Baloncesto y béisbol
    /// Bote de balón.
    Dribble,
    /// Canasta limpia.
    Swish,
    /// Aro.
    Rim,
    /// Tablero.
    Board,
    Bat,
    /// Bola en el guante.
    Glove,
    // ---- Boxeo
    Punch,
    /// Puñetazo parado con la guardia.
    Block,
    /// Campana del asalto.
    Bell,
    // ---- Agua y ruta
    /// Palada.
    Oar,
    /// Timbre de bicicleta.
    BikeBell,
    // ---- Público
    Clap,
    /// Ovación.
    Cheer,
    /// «Ooooh…»
    Aww,
    /// «¡Uuuh!», cuando casi entra.
    Gasp,
    /// Reacción mandada desde un móvil, en el orden de `EMOTES`: risa, susto, aplauso y fuego.
    React(u8),
}

/// Sonidos que duran mientras se pidan (`Loops::hum`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Loop {
    /// Bola rodando por la madera.
    Roll,
    /// Moto de agua.
    Engine,
    /// Avioneta.
    Propeller,
    Wind,
    /// Cadena de bicicleta al pedalear.
    Chain,
    /// Piñón libre, sin pedalear.
    Ratchet,
    /// Agua que corre por el casco.
    Water,
    /// Público que charla.
    Murmur,
}

impl Loop {
    pub const ALL: [Loop; 8] = [Loop::Roll, Loop::Engine, Loop::Propeller, Loop::Wind, Loop::Chain, Loop::Ratchet, Loop::Water, Loop::Murmur];

    fn level(self) -> f32 {
        match self {
            Loop::Murmur => 0.35,
            Loop::Ratchet | Loop::Chain => 0.4,
            _ => 0.5,
        }
    }

    fn wave(self) -> Wave {
        match self {
            Loop::Roll => {
                let mut w = noise(3.3, |t| 210.0 + 60.0 * (t * TAU * 2.0).sin(), |t| 0.8 + 0.2 * (t * TAU * 7.0).sin(), 201);
                w.add(0.0, &noise(3.3, |_| 900.0, |t| 0.5 + 0.5 * (t * TAU * 7.0).sin().max(0.0), 202), 0.16);
                w
            }
            Loop::Engine => {
                // Dos cilindros algo desiguales y el agua que escupe el escape.
                let mut w = tone(2.3, |_| 74.0, |t| 0.8 + 0.2 * (t * TAU * 37.0).sin(), saw).low_pass(|t| 620.0 + 120.0 * (t * TAU * 3.0).sin());
                w.add(0.0, &tone(2.3, |_| 37.0, |_| 1.0, triangle), 0.6);
                w.add(0.0, &noise(2.3, |_| 1_500.0, |t| 0.4 + 0.6 * (t * TAU * 37.0).sin().max(0.0), 211), 0.22);
                w
            }
            Loop::Propeller => {
                let mut w = tone(2.3, |_| 96.0, |t| 0.6 + 0.4 * (t * TAU * 24.0).sin(), saw).low_pass(|_| 900.0);
                w.add(0.0, &tone(2.3, |_| 192.0, |t| 0.5 + 0.5 * (t * TAU * 24.0 + 1.0).sin(), triangle), 0.4);
                w.add(0.0, &noise(2.3, |_| 700.0, |t| 0.5 + 0.5 * (t * TAU * 24.0).sin(), 221), 0.3);
                w
            }
            Loop::Wind => hiss(4.3, |_| 1.0, 231).band(|t| 520.0 + 230.0 * (t * TAU / 4.0).sin() + 90.0 * (t * TAU).sin(), 1.4),
            Loop::Chain => {
                let mut w = noise(2.3, |_| 600.0, |_| 1.0, 241);
                w.level(0.05);
                for k in 0..46 {
                    let f = 2_300.0 + 260.0 * (k % 3) as f32;
                    w.add(k as f32 * 0.05, &modes(0.035, &[(f, 0.7, 0.004), (f * 0.42, 0.6, 0.006)]), 0.5 + 0.2 * (k % 2) as f32);
                }
                w
            }
            Loop::Ratchet => {
                let mut w = Wave::silence(1.6);
                for k in 0..48 {
                    w.add(k as f32 / 30.0, &modes(0.02, &[(3_400.0, 1.0, 0.0025), (5_100.0, 0.5, 0.0018)]), 0.8);
                }
                w
            }
            Loop::Water => {
                let mut w = hiss(4.3, |t| 0.8 + 0.2 * (t * TAU * 1.5).sin(), 251).band(|t| 900.0 + 250.0 * (t * TAU * 0.5).sin(), 0.7);
                let mut d = Dice(252);
                for _ in 0..70 {
                    let (at, f) = (d.next() * 4.1, 380.0 + 700.0 * d.next());
                    w.add(at, &tone(0.06, move |t| f * (1.0 + 6.0 * t), |t| swell(t, 0.06), sine), 0.25 * d.next());
                }
                w
            }
            Loop::Murmur => crowd(4.6, 16, 261, |t, k| 1.0 + 0.06 * (t * (2.0 + 0.3 * k)).sin(), [520.0, 1_150.0], |t, k| {
                // Cada uno habla a sílabas y descansa cuando le parece.
                let word = (t * (3.1 + 0.37 * k) + k).sin().max(0.0);
                word * ((t * 0.9 + k * 1.7).sin() * 1.4).clamp(0.0, 1.0)
            }),
        }
    }

    /// WAV que se repite sin costura: el final se funde con el principio.
    pub fn wav(self) -> Vec<u8> {
        let mut w = self.wave();
        let lap = samples(0.3);
        let n = w.0.len() - lap;
        for i in 0..lap {
            // Potencia constante: en la costura no baja el volumen.
            let k = i as f32 / lap as f32 * PI / 2.0;
            w.0[i] = w.0[i] * k.sin() + w.0[n + i] * k.cos();
        }
        w.0.truncate(n);
        w.center();
        w.level(self.level());
        w.bytes()
    }
}

impl Sfx {
    pub const ALL: [Sfx; 64] = [
        Sfx::Pop, Sfx::Move, Sfx::Slide, Sfx::Tick, Sfx::Go, Sfx::Good, Sfx::Bad, Sfx::Fanfare, Sfx::Badge, Sfx::Record, Sfx::RankUp, Sfx::Challenge,
        Sfx::Gate, Sfx::Whistle, Sfx::Whoosh, Sfx::Splash, Sfx::Dive, Sfx::Bonk, Sfx::Quake, Sfx::Burst, Sfx::Canopy, Sfx::Pins(0), Sfx::Pins(1),
        Sfx::Pins(2), Sfx::BallDown, Sfx::Gutter, Sfx::Racket, Sfx::Paddle, Sfx::Bounce, Sfx::TableBounce, Sfx::NetHit, Sfx::BowDraw, Sfx::BowString,
        Sfx::ArrowHit, Sfx::Clash, Sfx::Slash, Sfx::Slice, Sfx::Club, Sfx::Putt, Sfx::Hole, Sfx::Sand, Sfx::Catch, Sfx::Chains, Sfx::Bark, Sfx::Dribble,
        Sfx::Swish, Sfx::Rim, Sfx::Board, Sfx::Bat, Sfx::Glove, Sfx::Punch, Sfx::Block, Sfx::Bell, Sfx::Oar, Sfx::BikeBell, Sfx::Clap, Sfx::Cheer,
        Sfx::Aww, Sfx::Gasp, Sfx::Pins(3), Sfx::React(0), Sfx::React(1), Sfx::React(2), Sfx::React(3),
    ];

    /// Volumen propio: lo que se repite mucho suena más flojo.
    fn level(self) -> f32 {
        match self {
            Sfx::Move => 0.14,
            Sfx::Slide => 0.22,
            Sfx::Pop | Sfx::Gate | Sfx::BikeBell | Sfx::Slash | Sfx::Putt | Sfx::BowDraw => 0.42,
            Sfx::Bounce | Sfx::TableBounce | Sfx::Dribble | Sfx::Oar | Sfx::Whistle | Sfx::Clap | Sfx::Paddle => 0.48,
            Sfx::Quake | Sfx::Tick | Sfx::Whoosh | Sfx::Bad | Sfx::Cheer | Sfx::Aww | Sfx::Gasp | Sfx::Bark | Sfx::Clash | Sfx::React(_) => 0.56,
            _ => 0.68,
        }
    }

    /// Cuánto puede variar su tono cada vez, arriba o abajo. Lo musical no varía.
    fn drift(self) -> f32 {
        use Sfx::*;
        match self {
            Move | Tick | Go | Good | Bad | Fanfare | Badge | Record | RankUp | Challenge | Gate | Whistle | Bell | BikeBell => 0.0,
            Pop | Slide | Clap | Cheer | Aww | Gasp | React(_) => 0.03,
            Clash | Slash | Slice | Punch | Block | Bark | Splash | Oar | Whoosh => 0.11,
            _ => 0.06,
        }
    }

    /// Onda sin normalizar.
    fn wave(self) -> Wave {
        match self {
            // -------------------------------------------------- Menús y marco
            Sfx::Pop => {
                let mut w = tone(0.12, |t| 480.0 + 5_200.0 * t, |t| decay(t, 0.026), sine);
                w.add(0.0, &modes(0.1, &[(1_420.0, 0.3, 0.018)]), 1.0);
                w
            }
            Sfx::Move => modes(0.06, &[(1_180.0, 1.0, 0.012), (2_360.0, 0.3, 0.007)]),
            Sfx::Slide => hiss(0.3, |t| swell(t, 0.3), 5).band(|t| 500.0 + 3_600.0 * t, 1.1),
            Sfx::Tick => tone(0.18, |_| 659.3, |t| decay(t, 0.05), triangle),
            Sfx::Go => {
                let mut w = Wave::silence(0.6);
                for f in [784.0, 1_046.5, 1_318.5] {
                    w.add(0.0, &tone(0.6, move |_| f, |t| decay(t, 0.16), triangle), 0.4);
                }
                w
            }
            Sfx::Good => {
                let mut w = Wave::silence(0.7);
                for (at, f) in [(0.0, 1_046.5), (0.09, 1_568.0)] {
                    w.add(at, &bell(0.6, f), 0.6);
                }
                w
            }
            // Dos notas que se desinflan, con el filtro cerrándose.
            Sfx::Bad => {
                let mut w = Wave::silence(0.62);
                for (at, f, long) in [(0.0, 233.0, 0.22), (0.2, 185.0, 0.4)] {
                    let note = tone(long, move |t| f * (1.0 - 0.35 * t), move |t| swell(t, long), saw);
                    w.add(at, &note.low_pass(move |t| 260.0 + 1_300.0 * (t / long * PI).sin()), 0.8);
                }
                w
            }
            Sfx::Fanfare => {
                let mut w = Wave::silence(1.7);
                for (at, f, long) in [(0.0, 392.0, 0.15), (0.15, 523.3, 0.15), (0.3, 659.3, 0.15), (0.45, 784.0, 0.32), (0.77, 659.3, 0.13)] {
                    w.add(at, &brass(f, long), 0.7);
                }
                for f in [523.3, 659.3, 784.0, 1_046.5] {
                    w.add(0.9, &brass(f, 0.78), 0.36);
                }
                w
            }
            Sfx::Badge => {
                // Moneda que cae y brilla.
                let mut w = modes(1.2, &[(2_640.0, 0.5, 0.09), (3_960.0, 0.3, 0.05)]);
                for (k, f) in [1_046.5, 1_318.5, 1_568.0, 2_093.0].into_iter().enumerate() {
                    w.add(0.07 + 0.075 * k as f32, &bell(0.8, f), 0.5);
                }
                w
            }
            Sfx::Record => {
                let mut w = Wave::silence(1.5);
                for (at, f, long) in [(0.0, 587.3, 0.12), (0.12, 587.3, 0.12), (0.24, 880.0, 0.7)] {
                    w.add(at, &brass(f, long), 0.7);
                    w.add(at, &brass(f * 1.26, long), 0.4);
                }
                for k in 0..5 {
                    w.add(0.45 + 0.09 * k as f32, &bell(0.6, [1_760.0, 2_217.5, 2_637.0][k % 3]), 0.22);
                }
                w
            }
            Sfx::RankUp => {
                // Redoble, subida y acorde ancho con platillo.
                let mut w = Wave::silence(2.5);
                for k in 0..14 {
                    w.add(0.045 * k as f32, &noise(0.06, |_| 2_200.0, |t| decay(t, 0.016), 300 + k), 0.15 + 0.03 * k as f32);
                }
                for (k, f) in [392.0, 523.3, 659.3, 784.0].into_iter().enumerate() {
                    w.add(0.16 * k as f32, &brass(f, 0.17), 0.6);
                }
                for f in [261.6, 523.3, 659.3, 784.0, 1_046.5, 1_318.5] {
                    w.add(0.66, &brass(f, 1.7), 0.3);
                }
                w.add(0.66, &hiss(1.6, |t| decay(t, 0.4), 320).high_pass(4_000.0), 0.35);
                for k in 0..8 {
                    w.add(0.8 + 0.1 * k as f32, &bell(0.7, [1_046.5, 1_318.5, 1_568.0, 2_093.0][k % 4]), 0.16);
                }
                w
            }
            Sfx::Challenge => {
                let mut w = Wave::silence(1.7);
                for at in [0.0, 0.22, 0.44] {
                    w.add(at, &tone(0.4, |t| 58.0 + 90.0 * (-24.0 * t).exp(), |t| decay(t, 0.12), sine), 1.0);
                }
                for (f, g) in [(220.0, 0.6), (261.6, 0.45), (329.6, 0.45), (440.0, 0.4)] {
                    w.add(0.62, &brass(f, 1.0), g);
                }
                w
            }
            Sfx::Gate => {
                let mut w = Wave::silence(0.45);
                for (at, f) in [(0.0, 1_318.5), (0.06, 1_760.0)] {
                    w.add(at, &tone(0.35, move |_| f, |t| decay(t, 0.07), triangle), 0.6);
                }
                w
            }
            Sfx::Whistle => {
                // Silbato de garbanzo: trino y soplido.
                let mut w = tone(0.62, |t| 2_380.0 + 130.0 * (t * TAU * 31.0).sin(), |t| hold(t, 0.62, 0.02, 0.05) * (0.7 + 0.3 * (t * TAU * 31.0).sin()), sine);
                w.add(0.0, &tone(0.62, |t| 2_860.0 + 130.0 * (t * TAU * 31.0).sin(), |t| hold(t, 0.62, 0.02, 0.05), sine), 0.35);
                w.add(0.0, &hiss(0.62, |t| hold(t, 0.62, 0.02, 0.05), 12).band(|_| 3_000.0, 1.5), 0.12);
                w
            }
            // -------------------------------------------------- Aire, agua e impactos
            Sfx::Whoosh => hiss(0.5, |t| swell(t, 0.5).powf(1.6), 31).band(|t| 500.0 + 2_300.0 * (t / 0.5 * PI).sin().max(0.0), 1.2),
            Sfx::Splash => {
                let mut w = noise(0.7, |t| 5_200.0 * (-3.5 * t).exp() + 500.0, |t| (t * 60.0).min(1.0) * decay(t, 0.15), 51);
                w.add(0.05, &bubbles(0.55, 12, 52), 0.35);
                w
            }
            Sfx::Dive => {
                let mut w = noise(1.4, |t| 4_600.0 * (-2.4 * t).exp() + 320.0, |t| (t * 40.0).min(1.0) * decay(t, 0.3), 55);
                w.add(0.0, &tone(0.4, |t| 120.0 - 130.0 * t, |t| decay(t, 0.09), sine), 0.9);
                w.add(0.2, &bubbles(1.1, 30, 56), 0.5);
                w
            }
            Sfx::Bonk => {
                let mut w = tone(0.3, |t| 170.0 - 260.0 * t, |t| decay(t, 0.07), triangle);
                w.add(0.0, &noise(0.12, |_| 1_800.0, |t| decay(t, 0.02), 9), 0.9);
                w.add(0.0, &modes(0.2, &[(610.0, 0.6, 0.035)]), 0.7);
                w
            }
            Sfx::Quake => {
                let mut w = tone(0.55, |t| 120.0 * (-3.0 * t).exp() + 38.0, |t| decay(t, 0.17), sine);
                w.add(0.0, &noise(0.5, |t| 420.0 - 600.0 * t, |t| decay(t, 0.12), 21), 1.1);
                w
            }
            Sfx::Burst => {
                let mut w = noise(0.35, |t| 7_000.0 * (-9.0 * t).exp() + 400.0, |t| decay(t, 0.05), 91);
                w.add(0.0, &tone(0.2, |t| 260.0 - 700.0 * t, |t| decay(t, 0.04), sine), 0.9);
                w
            }
            Sfx::Canopy => {
                let mut w = noise(0.9, |t| 900.0 - 500.0 * t, |t| (t * 9.0).min(1.0) * decay((t - 0.11).max(0.0), 0.16) * (0.7 + 0.3 * (t * TAU * 17.0).sin()), 95);
                w.add(0.1, &tone(0.4, |t| 90.0 - 70.0 * t, |t| decay(t, 0.09), sine), 1.0);
                w
            }
            // -------------------------------------------------- Bolos
            Sfx::Pins(k) => pins([5, 14, 26, 20][k as usize % 4], [0.35, 0.6, 0.85, 0.7][k as usize % 4], 400 + k as u32 * 17),
            Sfx::BallDown => {
                let mut w = tone(0.4, |t| 95.0 + 60.0 * (-40.0 * t).exp(), |t| decay(t, 0.07), sine);
                w.add(0.0, &modes(0.3, &[(240.0, 0.6, 0.04), (520.0, 0.3, 0.02)]), 1.0);
                w.add(0.0, &noise(0.08, |_| 1_500.0, |t| decay(t, 0.012), 33), 0.4);
                w
            }
            Sfx::Gutter => {
                let mut w = hiss(1.1, |t| hold(t, 1.1, 0.03, 0.4), 35).band(|t| 260.0 - 60.0 * t, 3.0);
                w.level(0.7);
                w.add(0.0, &modes(0.4, &[(140.0, 1.0, 0.09), (330.0, 0.5, 0.05)]), 1.0);
                w
            }
            // -------------------------------------------------- Raquetas
            Sfx::Racket => {
                let mut w = modes(0.22, &[(495.0, 1.0, 0.032), (1_160.0, 0.5, 0.018), (2_350.0, 0.22, 0.009), (180.0, 0.7, 0.03)]);
                w.add(0.0, &noise(0.05, |_| 4_200.0, |t| decay(t, 0.006), 61), 0.6);
                w
            }
            Sfx::Paddle => {
                let mut w = modes(0.12, &[(1_150.0, 1.0, 0.013), (2_080.0, 0.5, 0.008), (640.0, 0.5, 0.018)]);
                w.add(0.0, &noise(0.03, |_| 5_000.0, |t| decay(t, 0.003), 62), 0.4);
                w
            }
            Sfx::Bounce => {
                let mut w = tone(0.18, |t| 120.0 + 110.0 * (-45.0 * t).exp(), |t| decay(t, 0.03), sine);
                w.add(0.0, &noise(0.07, |_| 1_100.0, |t| decay(t, 0.013), 63), 0.8);
                w
            }
            Sfx::TableBounce => {
                let mut w = modes(0.1, &[(1_720.0, 0.8, 0.008), (880.0, 0.7, 0.012), (420.0, 0.4, 0.016)]);
                w.add(0.0, &noise(0.03, |_| 3_800.0, |t| decay(t, 0.003), 64), 0.4);
                w
            }
            Sfx::NetHit => {
                let mut w = hiss(0.4, |t| decay(t, 0.07) * (0.6 + 0.4 * (t * TAU * 34.0).sin()), 65).band(|t| 1_500.0 - 1_400.0 * t, 0.9);
                w.add(0.0, &tone(0.2, |_| 105.0, |t| decay(t, 0.04), sine), 0.5);
                w
            }
            // -------------------------------------------------- Arco y hojas
            Sfx::BowDraw => {
                let mut w = Wave::silence(0.75);
                let mut d = Dice(71);
                let mut at = 0.0;
                while at < 0.66 {
                    let f = 500.0 + 900.0 * at + 160.0 * d.next();
                    w.add(at, &modes(0.05, &[(f, 0.5, 0.006), (f * 2.6, 0.25, 0.004)]), 0.4 + 0.6 * d.next());
                    at += 0.016 + 0.03 * d.next();
                }
                w
            }
            Sfx::BowString => {
                let mut w = tone(0.35, |t| 168.0 - 60.0 * t, |t| decay(t, 0.07), saw).low_pass(|t| 2_400.0 * (-14.0 * t).exp() + 260.0);
                w.add(0.0, &hiss(0.25, |t| decay(t, 0.05), 72).band(|t| 3_600.0 - 6_000.0 * t, 1.5), 0.5);
                w.add(0.0, &modes(0.1, &[(730.0, 0.5, 0.012)]), 0.8);
                w
            }
            Sfx::ArrowHit => {
                let mut w = tone(0.45, |t| 130.0 + 130.0 * (-50.0 * t).exp(), |t| decay(t, 0.035), triangle);
                w.add(0.0, &noise(0.08, |_| 2_400.0, |t| decay(t, 0.01), 73), 0.8);
                // El astil se queda vibrando.
                w.add(0.02, &tone(0.4, |_| 96.0, |t| decay(t, 0.09) * (t * TAU * 21.0).sin().abs(), triangle), 0.5);
                w
            }
            Sfx::Clash => {
                let mut w = modes(0.7, &[(2_130.0, 0.8, 0.13), (3_340.0, 0.7, 0.1), (4_870.0, 0.5, 0.07), (6_120.0, 0.35, 0.05), (1_270.0, 0.4, 0.07)]);
                w.add(0.0, &noise(0.06, |_| 7_000.0, |t| decay(t, 0.008), 74), 0.7);
                w
            }
            Sfx::Slash => hiss(0.3, |t| swell(t, 0.3).powi(2), 75).band(|t| 900.0 + 4_200.0 * swell(t, 0.3), 2.2),
            Sfx::Slice => {
                let mut w = hiss(0.35, |t| swell(t, 0.2).powi(2), 76).band(|t| 1_200.0 + 9_000.0 * t, 2.0);
                w.level(0.6);
                w.add(0.07, &modes(0.2, &[(980.0, 0.8, 0.016), (1_730.0, 0.5, 0.01), (420.0, 0.6, 0.03)]), 0.8);
                w.add(0.07, &noise(0.12, |_| 3_600.0, |t| decay(t, 0.02), 77), 0.6);
                w
            }
            // -------------------------------------------------- Golf y disco
            Sfx::Club => {
                let mut w = modes(0.3, &[(3_650.0, 0.6, 0.03), (5_150.0, 0.35, 0.018), (1_480.0, 0.7, 0.014), (330.0, 0.6, 0.02)]);
                w.add(0.0, &noise(0.05, |_| 6_000.0, |t| decay(t, 0.005), 81), 0.8);
                w.add(0.02, &hiss(0.26, |t| decay(t, 0.07), 82).band(|t| 2_600.0 - 5_000.0 * t, 1.3), 0.25);
                w
            }
            Sfx::Putt => modes(0.12, &[(1_850.0, 0.6, 0.011), (790.0, 0.8, 0.018), (3_100.0, 0.2, 0.006)]),
            Sfx::Hole => {
                let mut w = Wave::silence(0.6);
                let mut at = 0.0;
                for k in 0..7 {
                    let f = 560.0 + 70.0 * ((k * 3) % 4) as f32;
                    w.add(at, &modes(0.1, &[(f, 0.8, 0.018), (f * 2.7, 0.3, 0.008)]), 0.9f32.powi(k) * 0.8);
                    at += 0.085 * 0.8f32.powi(k);
                }
                w.add(0.02, &tone(0.25, |t| 210.0 - 260.0 * t, |t| decay(t, 0.05), sine), 0.7);
                w
            }
            Sfx::Sand => noise(0.42, |t| 3_400.0 * (-6.0 * t).exp() + 700.0, |t| (t * 90.0).min(1.0) * decay(t, 0.075), 85),
            Sfx::Catch => {
                let mut w = tone(0.16, |t| 210.0 - 500.0 * t, |t| decay(t, 0.026), sine);
                w.add(0.0, &noise(0.08, |_| 1_900.0, |t| decay(t, 0.014), 86), 0.9);
                w
            }
            Sfx::Chains => {
                let mut w = Wave::silence(0.95);
                let mut d = Dice(87);
                for _ in 0..54 {
                    let (at, f) = (0.6 * d.next() * d.next(), 2_300.0 + 3_400.0 * d.next());
                    w.add(at, &modes(0.2, &[(f, 0.6, 0.03), (f * 1.52, 0.4, 0.018)]), 0.25 + 0.5 * d.next());
                }
                w.add(0.0, &modes(0.5, &[(340.0, 0.8, 0.08), (910.0, 0.4, 0.06)]), 0.9);
                w
            }
            Sfx::Bark => {
                let mut w = Wave::silence(0.55);
                for (at, up) in [(0.0, 1.0), (0.25, 1.08)] {
                    let f = move |t: f32| up * (330.0 + 330.0 * swell(t, 0.17));
                    let mut a = tone(0.17, f, |t| swell(t, 0.17).sqrt(), saw);
                    a.add(0.0, &hiss(0.17, |t| swell(t, 0.17), 88), 0.35);
                    let raw = a.0.clone();
                    let mut b = a.band(|_| 820.0, 2.6);
                    b.add(0.0, &Wave(raw).band(|_| 1_750.0, 3.0), 0.6);
                    w.add(at, &b, 1.0);
                }
                w
            }
            // -------------------------------------------------- Baloncesto y béisbol
            Sfx::Dribble => {
                let mut w = tone(0.26, |t| 78.0 + 90.0 * (-38.0 * t).exp(), |t| decay(t, 0.045), sine);
                w.add(0.0, &modes(0.12, &[(310.0, 0.5, 0.02), (720.0, 0.25, 0.012)]), 1.0);
                w.add(0.0, &noise(0.04, |_| 1_600.0, |t| decay(t, 0.008), 101), 0.5);
                w
            }
            Sfx::Swish => {
                let mut w = hiss(0.42, |t| swell(t, 0.42) * (0.65 + 0.35 * (t * TAU * 42.0).sin()), 102).band(|t| 4_800.0 - 5_000.0 * t, 1.1);
                w.add(0.16, &noise(0.16, |_| 1_200.0, |t| decay(t, 0.03), 103), 0.3);
                w
            }
            Sfx::Rim => {
                let mut w = modes(0.7, &[(410.0, 1.0, 0.13), (1_015.0, 0.5, 0.1), (1_530.0, 0.35, 0.07), (2_660.0, 0.2, 0.04)]);
                w.add(0.0, &noise(0.05, |_| 2_000.0, |t| decay(t, 0.01), 104), 0.5);
                w
            }
            Sfx::Board => {
                let mut w = modes(0.32, &[(215.0, 1.0, 0.045), (505.0, 0.6, 0.03), (1_240.0, 0.25, 0.015)]);
                w.add(0.0, &noise(0.06, |_| 1_400.0, |t| decay(t, 0.012), 105), 0.6);
                w
            }
            Sfx::Bat => {
                let crack = |g: f32| modes(0.3, &[(1_240.0, g, 0.017), (2_350.0, 0.6 * g, 0.011), (770.0, 0.7 * g, 0.028), (3_900.0, 0.4 * g, 0.006), (190.0, 0.5 * g, 0.03)]);
                let mut w = Wave::silence(0.6);
                w.add(0.0, &crack(1.0), 1.0);
                w.add(0.0, &noise(0.05, |_| 6_500.0, |t| decay(t, 0.005), 106), 0.8);
                // El eco que devuelve la grada.
                w.add(0.13, &crack(0.4).low_pass(|_| 1_400.0), 0.5);
                w.add(0.24, &crack(0.3).low_pass(|_| 900.0), 0.4);
                w
            }
            Sfx::Glove => {
                let mut w = tone(0.2, |t| 175.0 - 200.0 * t, |t| decay(t, 0.032), sine);
                w.add(0.0, &noise(0.09, |t| 3_200.0 * (-30.0 * t).exp() + 500.0, |t| decay(t, 0.015), 107), 1.2);
                w
            }
            // -------------------------------------------------- Boxeo
            Sfx::Punch => {
                let mut w = tone(0.3, |t| 62.0 + 110.0 * (-30.0 * t).exp(), |t| decay(t, 0.055), sine);
                w.add(0.0, &noise(0.12, |t| 2_000.0 * (-20.0 * t).exp() + 350.0, |t| decay(t, 0.022), 111), 1.2);
                w
            }
            Sfx::Block => {
                let mut w = tone(0.2, |t| 150.0 - 180.0 * t, |t| decay(t, 0.03), triangle);
                w.add(0.0, &noise(0.12, |_| 850.0, |t| decay(t, 0.024), 112), 1.1);
                w
            }
            Sfx::Bell => {
                let mut w = Wave::silence(2.2);
                for at in [0.0, 0.24, 0.48] {
                    w.add(at, &modes(1.7, &[(1_180.0, 1.0, 0.42), (1_930.0, 0.5, 0.3), (2_870.0, 0.35, 0.2), (3_890.0, 0.2, 0.12), (590.0, 0.3, 0.4)]), 0.6);
                    w.add(at, &noise(0.03, |_| 6_000.0, |t| decay(t, 0.004), 113), 0.3);
                }
                w
            }
            // -------------------------------------------------- Agua y ruta
            Sfx::Oar => {
                let mut w = hiss(0.5, |t| swell(t, 0.5).powf(1.4), 121).band(|t| 700.0 + 1_300.0 * swell(t, 0.5), 0.8);
                w.level(0.8);
                w.add(0.12, &bubbles(0.36, 10, 122), 0.4);
                w
            }
            Sfx::BikeBell => {
                let mut w = Wave::silence(0.7);
                for k in 0..4 {
                    w.add(0.08 * k as f32, &bell(0.4, 2_093.0), 0.5);
                }
                w
            }
            // -------------------------------------------------- Público
            Sfx::Clap => claps(2.4, 320, 131, |t| hold(t, 2.4, 0.18, 1.1)),
            Sfx::Cheer => {
                let mut w = crowd(2.5, 18, 141, |t, k| 1.45 + 0.35 * (t * 3.0).min(1.0) + 0.05 * (t * 9.0 + k).sin(), [760.0, 1_500.0], |t, k| ((t - 0.02 * k) * 9.0).clamp(0.0, 1.0) * hold(t, 2.5, 0.05, 1.2));
                w.level(0.75);
                w.add(0.15, &claps(2.3, 260, 142, |t| hold(t, 2.3, 0.3, 1.2)), 0.45);
                w.add(0.0, &hiss(2.5, |t| hold(t, 2.5, 0.15, 1.3), 143).band(|_| 1_900.0, 0.7), 0.12);
                w
            }
            Sfx::Aww => crowd(1.6, 14, 151, |t, k| 1.35 - 0.36 * t + 0.02 * k.sin(), [430.0, 820.0], |t, k| ((t - 0.015 * k) * 8.0).clamp(0.0, 1.0) * hold(t, 1.6, 0.06, 0.9)),
            Sfx::Gasp => crowd(1.0, 14, 161, |t, k| 1.2 + 0.5 * swell(t, 1.0) + 0.02 * k.sin(), [360.0, 780.0], |t, k| ((t - 0.01 * k) * 12.0).clamp(0.0, 1.0) * hold(t, 1.0, 0.04, 0.55)),
            // -------------------------------------------------- Reacciones de los móviles: una sola voz
            // y corta, para que no se confundan con el público.
            Sfx::React(0) => {
                // «Ja, ja, ja, ja», cada vez más abajo.
                let mut w = Wave::silence(0.82);
                for k in 0..4 {
                    let f = 430.0 - 42.0 * k as f32;
                    let mut ha = tone(0.13, move |t| f * (1.0 + 0.25 * swell(t, 0.13)), |t| swell(t, 0.13), saw);
                    ha.add(0.0, &hiss(0.07, |t| decay(t, 0.02), 171 + k), 0.7);
                    let raw = Wave(ha.0.clone());
                    let mut ja = ha.band(|_| 880.0, 2.6);
                    ja.add(0.0, &raw.band(|_| 1_650.0, 3.2), 0.7);
                    w.add(0.01 + 0.19 * k as f32, &ja, 1.0 - 0.13 * k as f32);
                }
                w
            }
            Sfx::React(1) => {
                // «¡Aaah!» que salta hacia arriba y tiembla.
                let f = |t: f32| 420.0 + 520.0 * (t * 7.0).min(1.0) * (1.0 + 0.05 * (t * TAU * 8.0).sin());
                let voice = tone(0.8, f, |t| hold(t, 0.8, 0.02, 0.4), saw);
                let raw = Wave(voice.0.clone());
                let mut w = voice.band(|_| 980.0, 2.4);
                w.add(0.0, &raw.band(|_| 2_100.0, 3.0), 0.5);
                w
            }
            Sfx::React(2) => claps(1.0, 34, 175, |t| hold(t, 1.0, 0.04, 0.35)),
            Sfx::React(_) => {
                // Una llamarada que prende y chisporrotea.
                let mut w = hiss(0.9, |t| (t * 9.0).min(1.0) * decay(t, 0.3), 176).band(|t| 320.0 + 1_500.0 * swell(t.min(0.4), 0.4), 0.8);
                w.level(0.8);
                w.add(0.0, &tone(0.5, |t| 70.0 + 120.0 * t, |t| swell(t, 0.5), triangle), 0.4);
                let mut d = Dice(177);
                for _ in 0..16 {
                    let (at, cut) = (0.12 + 0.68 * d.next(), 2_500.0 + 3_500.0 * d.next());
                    w.add(at, &noise(0.03, move |_| cut, |t| decay(t, 0.005), 178), 0.3 + 0.5 * d.next());
                }
                w
            }
        }
    }

    /// Archivo WAV completo (PCM de 16 bits, mono).
    pub fn wav(self) -> Vec<u8> {
        let mut w = self.wave();
        w.center();
        w.level(self.level());
        w.fade();
        w.bytes()
    }
}

fn decay(t: f32, half: f32) -> f32 {
    (-t / half).exp()
}

/// Sube y baja a lo largo de `long` segundos.
fn swell(t: f32, long: f32) -> f32 {
    (t / long * PI).sin().max(0.0)
}

/// Sube en `up` segundos, se mantiene y se apaga en los últimos `down`.
fn hold(t: f32, long: f32, up: f32, down: f32) -> f32 {
    (t / up).min((long - t) / down).clamp(0.0, 1.0)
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

/// Azar repetible: cada sonido sale siempre igual.
struct Dice(u32);

impl Dice {
    /// De 0 a 1.
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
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

/// Ruido blanco.
fn hiss(seconds: f32, amp: impl Fn(f32) -> f32, seed: u32) -> Wave {
    let mut x = seed.wrapping_mul(2_654_435_761) | 1;
    Wave(
        (0..samples(seconds))
            .map(|i| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                (x as f32 / u32::MAX as f32 * 2.0 - 1.0) * amp(i as f32 / RATE as f32)
            })
            .collect(),
    )
}

/// Ruido filtrado, siempre el mismo para cada semilla.
fn noise(seconds: f32, cutoff: impl Fn(f32) -> f32, amp: impl Fn(f32) -> f32, seed: u32) -> Wave {
    let mut w = hiss(seconds, |_| 1.0, seed).low_pass(cutoff);
    w.level(1.0);
    w.0.iter_mut().enumerate().for_each(|(i, v)| *v *= amp(i as f32 / RATE as f32));
    w
}

/// Cuerpo golpeado: cada modo es (frecuencia, fuerza, lo que tarda en apagarse).
fn modes(seconds: f32, list: &[(f32, f32, f32)]) -> Wave {
    let mut w = Wave::silence(seconds);
    for &(f, gain, half) in list {
        // Un modo se deja de calcular cuando ya no se oye.
        let long = (half * 7.0).min(seconds);
        w.add(0.0, &tone(long, move |_| f, move |t| decay(t, half), sine), gain);
    }
    w
}

fn bell(seconds: f32, f: f32) -> Wave {
    modes(seconds, &[(f, 1.0, 0.16), (f * 2.0, 0.35, 0.09), (f * 3.01, 0.18, 0.05)])
}

fn brass(f: f32, long: f32) -> Wave {
    tone(long, move |t| f * (1.0 + 0.004 * (t * 34.0).sin()), move |t| (t * 45.0).min(1.0) * ((long - t) * 9.0).clamp(0.0, 1.0), saw).low_pass(|_| 2_300.0)
}

/// Burbujas que suben.
fn bubbles(seconds: f32, n: usize, seed: u32) -> Wave {
    let (mut w, mut d) = (Wave::silence(seconds), Dice(seed));
    for _ in 0..n {
        let (at, f, long) = (d.next() * (seconds - 0.1), 350.0 + 900.0 * d.next(), 0.03 + 0.05 * d.next());
        w.add(at, &tone(long, move |t| f * (1.0 + 7.0 * t), move |t| swell(t, long), sine), 0.4 + 0.6 * d.next());
    }
    w
}

/// Bolos que chocan entre sí y contra el fondo: `n` golpes de madera repartidos en `spread` s.
fn pins(n: usize, spread: f32, seed: u32) -> Wave {
    let (mut w, mut d) = (Wave::silence(spread + 0.5), Dice(seed));
    for k in 0..n {
        // Muchos al principio y los últimos, sueltos.
        let at = if k == 0 { 0.0 } else { spread * d.next().powf(1.7) };
        let f = 820.0 + 620.0 * d.next();
        let hit = modes(0.14, &[(f, 0.8, 0.018), (f * 2.42, 0.4, 0.009), (f * 0.46, 0.5, 0.026)]);
        w.add(at, &hit, 0.35 + 0.65 * d.next());
    }
    w.add(0.0, &noise(0.12, |_| 3_500.0, |t| decay(t, 0.014), seed), 0.9);
    // El trueno del foso.
    w.add(0.02, &noise(spread + 0.4, |_| 260.0, |t| decay(t, spread * 0.4), seed + 1), 0.25 + 0.02 * n as f32);
    w
}

/// Aplauso: muchas palmadas sueltas, cada una de su mano.
fn claps(seconds: f32, n: usize, seed: u32, amp: impl Fn(f32) -> f32) -> Wave {
    let (mut w, mut d) = (Wave::silence(seconds), Dice(seed));
    let hands: Vec<Wave> = (0..8).map(|k| {
        let mut h = hiss(0.03, |t| decay(t, 0.005), seed + 10 + k).band(move |_| 1_000.0 + 210.0 * k as f32, 1.6);
        h.level(1.0);
        h
    }).collect();
    for _ in 0..n {
        let at = d.next() * (seconds - 0.04);
        let hand = &hands[(d.next() * 7.99) as usize];
        w.add(at, hand, amp(at) * (0.25 + 0.75 * d.next()));
    }
    w
}

/// Muchas gargantas a la vez. `pitch`: por cuánto se multiplica el tono de cada voz `k`;
/// `mouth`: las dos resonancias de la vocal.
fn crowd(seconds: f32, n: usize, seed: u32, pitch: impl Fn(f32, f32) -> f32, mouth: [f32; 2], amp: impl Fn(f32, f32) -> f32) -> Wave {
    let (mut w, mut d) = (Wave::silence(seconds), Dice(seed));
    for k in 0..n {
        let (k, f, open) = (k as f32, 105.0 + 130.0 * d.next(), 0.88 + 0.24 * d.next());
        let mut voice = tone(seconds, |t| f * pitch(t, k), |t| amp(t, k), saw);
        voice.add(0.0, &hiss(seconds, |t| amp(t, k), seed + 40 + k as u32), 0.16);
        let raw = voice.0.clone();
        w.add(0.0, &voice.band(|_| mouth[0] * open, 3.2), 0.6);
        w.add(0.0, &Wave(raw).band(|_| mouth[1] * open, 4.0), 0.4);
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

    fn high_pass(self, cut: f32) -> Self {
        let raw = self.0.clone();
        let low = self.low_pass(|_| cut);
        Self(raw.into_iter().zip(low.0).map(|(a, b)| a - b).collect())
    }

    /// Resonancia alrededor de una frecuencia que puede moverse; `q` alto, más afinada.
    fn band(self, freq: impl Fn(f32) -> f32, q: f32) -> Self {
        let (mut a, mut b) = (0.0f32, 0.0f32);
        Self(
            self.0
                .into_iter()
                .enumerate()
                .map(|(i, x)| {
                    let g = (PI * freq(i as f32 / RATE as f32).clamp(30.0, 12_000.0) / RATE as f32).tan();
                    let h = 1.0 / (1.0 + g * (g + 1.0 / q));
                    let mid = h * (a + g * (x - b));
                    let low = b + g * mid;
                    (a, b) = (2.0 * mid - a, 2.0 * low - b);
                    mid
                })
                .collect(),
        )
    }

    /// Quita el desplazamiento: el altavoz descansa en el cero.
    fn center(&mut self) {
        let mean = self.0.iter().sum::<f32>() / self.0.len().max(1) as f32;
        self.0.iter_mut().for_each(|v| *v -= mean);
    }

    /// Ajusta el pico a `peak`.
    fn level(&mut self, peak: f32) {
        let max = self.0.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        if max > 0.0 {
            self.0.iter_mut().for_each(|v| *v *= peak / max);
        }
    }

    /// Entrada y salida de unos milisegundos: sin chasquidos.
    fn fade(&mut self) {
        let n = self.0.len();
        let (up, down) = (samples(0.0015) as f32, samples(0.012) as f32);
        for (i, v) in self.0.iter_mut().enumerate() {
            *v *= (i as f32 / up).min((n - 1 - i) as f32 / down).min(1.0);
        }
    }

    fn bytes(&self) -> Vec<u8> {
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
        self.0.iter().for_each(|x| v.extend(((x.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes()));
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
pub struct Play {
    pub sound: Sfx,
    /// 1 es su volumen normal.
    pub volume: f32,
    /// 1 es su tono normal.
    pub pitch: f32,
}

pub fn sfx(commands: &mut Commands, s: Sfx) {
    sfx_with(commands, s, 1.0, 1.0);
}

/// Lo mismo, más flojo o fuerte y más grave o agudo: un golpe suave no suena como uno pleno.
pub fn sfx_with(commands: &mut Commands, sound: Sfx, volume: f32, pitch: f32) {
    commands.write_message(Play { sound, volume, pitch });
}

/// Los sonidos que duran. Se piden en cada fotograma y se apagan solos (ver arriba).
#[derive(Resource, Default)]
pub struct Loops {
    want: HashMap<(Loop, usize), (f32, f32)>,
}

impl Loops {
    /// Mantiene sonando un bucle. `k` distingue varios iguales (una moto por jugador); `volume`,
    /// de 0 a 1; `pitch` 1 es el tono normal y 2, una octava más arriba.
    pub fn hum(&mut self, sound: Loop, k: usize, volume: f32, pitch: f32) {
        if volume > 0.0 && volume.is_finite() && pitch.is_finite() {
            self.want.insert((sound, k), (volume.min(1.5), pitch.clamp(0.25, 4.0)));
        }
    }
}

/// Un bucle en marcha: lo que se oye persigue a lo que se pide.
#[derive(Component)]
struct Hum {
    key: (Loop, usize),
    volume: f32,
    pitch: f32,
}

/// Efectos y bucles ya listos para sonar, con su duración.
#[derive(Resource, Default)]
struct Bank {
    sounds: HashMap<Sfx, (Handle<AudioSource>, f32)>,
    loops: HashMap<Loop, Handle<AudioSource>>,
}

/// Un sonido en marcha y lo que le queda. Se borra por tiempo, no al acabar de sonar:
/// así tampoco se acumulan si no hay altavoces.
#[derive(Component)]
struct Voice(Sfx, f32);

enum Made {
    Sound(Sfx),
    Loop(Loop),
}

#[derive(Resource)]
struct Workshop(Receiver<(Made, Arc<[u8]>)>);

pub fn plugin(app: &mut App) {
    app.add_message::<Play>()
        .init_resource::<Bank>()
        .init_resource::<Loops>()
        .add_systems(Startup, synthesize)
        .add_systems(PostUpdate, (collect, clicks, play, hum).chain());
}

/// Sintetiza todo en su propio hilo: el juego arranca sin esperar, y lo primero que está listo es
/// lo de los menús. Se guarda para todo el proceso, por las pruebas.
fn synthesize(mut commands: Commands) {
    const N: usize = Sfx::ALL.len() + Loop::ALL.len();
    static DONE: [OnceLock<Arc<[u8]>>; N] = [const { OnceLock::new() }; N];
    let (tx, rx) = unbounded();
    commands.insert_resource(Workshop(rx));
    let work = move || {
        for (k, slot) in DONE.iter().enumerate() {
            let sound = Sfx::ALL.get(k).copied();
            let bytes = slot.get_or_init(|| sound.map_or_else(|| Loop::ALL[k - Sfx::ALL.len()].wav(), Sfx::wav).into()).clone();
            let made = sound.map_or_else(|| Made::Loop(Loop::ALL[k - Sfx::ALL.len()]), Made::Sound);
            if tx.send((made, bytes)).is_err() {
                return;
            }
        }
    };
    if let Err(e) = std::thread::Builder::new().name("efectos".into()).spawn(work) {
        warn!("Sin efectos de sonido: {e}");
    }
}

fn collect(shop: Option<Res<Workshop>>, mut bank: ResMut<Bank>, mut sources: ResMut<Assets<AudioSource>>) {
    let Some(shop) = shop else { return };
    while let Ok((made, bytes)) = shop.0.try_recv() {
        let seconds = (bytes.len() - 44) as f32 / 2.0 / RATE as f32;
        let source = sources.add(AudioSource { bytes });
        match made {
            Made::Sound(s) => {
                bank.sounds.insert(s, (source, seconds));
            }
            Made::Loop(l) => {
                bank.loops.insert(l, source);
            }
        }
    }
}

/// Todo botón, venga del ratón, del teclado o de un móvil, suena al pulsarse.
fn clicks(mut actions: MessageReader<Activate>, mut out: MessageWriter<Play>) {
    if actions.read().any(|a| a.0 != UiAction::Default) {
        out.write(Play { sound: Sfx::Pop, volume: 1.0, pitch: 1.0 });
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
    for Play { sound: s, volume, pitch } in requests.read() {
        let Some((source, seconds)) = bank.sounds.get(s) else { continue };
        let speed = (pitch * (1.0 + s.drift() * (rand::random::<f32>() * 2.0 - 1.0))).clamp(0.4, 2.5);
        let life = seconds / speed + 0.25;
        if gain <= 0.0 || *volume <= 0.0 || live.len() >= VOICES || live.iter().any(|(o, left)| o == s && life - left < GAP) {
            continue;
        }
        live.push((*s, life));
        commands.spawn((AudioPlayer(source.clone()), PlaybackSettings::ONCE.with_volume(Gain::Linear(gain * volume.min(1.4))).with_speed(speed), Voice(*s, life)));
    }
}

/// Lleva cada bucle hacia lo que se pide y despide a los que ya nadie pide.
fn hum(mut commands: Commands, time: Res<Time<Real>>, clock: Res<Time<Virtual>>, bank: Res<Bank>, settings: Res<Settings>, mut loops: ResMut<Loops>, mut q: Query<(Entity, &mut Hum, Option<&mut AudioSink>)>) {
    // En pausa callan todos, pero siguen ahí para cuando se vuelva.
    let gain = if clock.is_paused() { 0.0 } else { settings.sfx_gain() };
    let mut want = std::mem::take(&mut loops.bypass_change_detection().want);
    let ease = 1.0 - (-14.0 * time.delta_secs()).exp();
    let mut n = 0;
    for (e, mut h, sink) in &mut q {
        let goal = want.remove(&h.key);
        let (volume, pitch) = goal.unwrap_or((0.0, h.pitch));
        h.volume += (volume - h.volume) * ease;
        h.pitch += (pitch - h.pitch) * ease;
        if goal.is_none() && h.volume < 0.01 && !clock.is_paused() {
            commands.entity(e).despawn();
            continue;
        }
        n += 1;
        if let Some(mut s) = sink {
            s.set_volume(Gain::Linear(gain * h.volume));
            s.set_speed(h.pitch);
        }
    }
    for (key, (_, pitch)) in want {
        let Some(source) = bank.loops.get(&key.0) else { continue };
        if n >= HUMS {
            break;
        }
        n += 1;
        commands.spawn((AudioPlayer(source.clone()), PlaybackSettings::LOOP.with_volume(Gain::Linear(0.0)).with_speed(pitch), Hum { key, volume: 0.0, pitch }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::audio::Decodable;

    fn pcm(w: &[u8]) -> Vec<i16> {
        w[44..].as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect()
    }

    /// Cabecera buena, sin saturar y sin desplazamiento.
    fn check(name: &str, w: &[u8], peak: std::ops::RangeInclusive<u16>) -> Vec<i16> {
        let u32_at = |i: usize| u32::from_le_bytes(w[i..i + 4].try_into().unwrap());
        assert_eq!((&w[..4], &w[8..16], &w[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]), "{name}");
        assert_eq!((u32_at(4) as usize, u32_at(24), u32_at(40) as usize), (w.len() - 8, RATE, w.len() - 44), "{name}");
        let pcm = pcm(w);
        let top = pcm.iter().map(|v| v.unsigned_abs()).max().unwrap();
        assert!(peak.contains(&top), "{name}: pico {top}");
        let mean = pcm.iter().map(|v| *v as f64).sum::<f64>() / pcm.len() as f64;
        assert!(mean.abs() < 400.0, "{name}: desplazado {mean}");
        pcm
    }

    #[test]
    fn every_effect_is_a_valid_clean_wav() {
        for s in Sfx::ALL {
            let pcm = check(&format!("{s:?}"), &s.wav(), 4_000..=24_000);
            let seconds = pcm.len() as f32 / RATE as f32;
            assert!((0.05..2.6).contains(&seconds), "{s:?} dura {seconds}");
            assert!(pcm[0].abs() < 50 && pcm[pcm.len() - 1].abs() < 50, "{s:?} chasquea");
            // Se oye algo más que un pico suelto.
            let loud = pcm.iter().filter(|v| v.unsigned_abs() > 800).count();
            assert!(loud > 200, "{s:?} casi no se oye: {loud}");
        }
    }

    /// Al repetirse, el salto de la última muestra a la primera no es mayor que los de dentro.
    #[test]
    fn loops_have_no_seam() {
        for l in Loop::ALL {
            let pcm = check(&format!("{l:?}"), &l.wav(), 8_000..=18_000);
            assert!(pcm.len() > RATE as usize, "{l:?}: demasiado corto");
            let jump = |a: i16, b: i16| (a as i32 - b as i32).abs();
            let within = pcm.windows(2).map(|p| jump(p[0], p[1])).max().unwrap();
            assert!(jump(pcm[pcm.len() - 1], pcm[0]) <= within, "{l:?} chasquea al repetirse");
        }
    }

    #[test]
    fn the_whole_bank_is_light() {
        let bytes: usize = Sfx::ALL.iter().map(|s| s.wav().len()).chain(Loop::ALL.iter().map(|l| l.wav().len())).sum();
        assert!(bytes < 6_000_000, "{bytes} bytes");
    }

    #[test]
    fn effects_decode_like_the_game_does() {
        for bytes in Sfx::ALL.map(Sfx::wav).into_iter().chain(Loop::ALL.map(Loop::wav)) {
            let n = (bytes.len() - 44) / 2;
            assert_eq!(AudioSource { bytes: bytes.into() }.decoder().count(), n);
        }
    }

    /// Un bucle vive mientras se le pide y se va solo.
    #[test]
    fn loops_fade_away_when_nobody_asks() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<AudioSource>()
            .init_resource::<Bank>()
            .init_resource::<Loops>()
            .init_resource::<Settings>()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(33)))
            .add_systems(PostUpdate, hum);
        let source = app.world_mut().resource_mut::<Assets<AudioSource>>().add(AudioSource { bytes: Loop::Engine.wav().into() });
        app.world_mut().resource_mut::<Bank>().loops.insert(Loop::Engine, source);
        let count = |app: &mut App| app.world_mut().query::<&Hum>().iter(app.world()).count();
        for _ in 0..30 {
            let mut l = app.world_mut().resource_mut::<Loops>();
            l.hum(Loop::Engine, 0, 0.8, 1.2);
            l.hum(Loop::Engine, 1, 0.5, 0.9);
            l.hum(Loop::Engine, 2, 0.0, 0.9);
            app.update();
        }
        assert_eq!(count(&mut app), 2);
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(count(&mut app), 0);
    }

    #[test]
    fn volume_cycles_through_its_three_levels() {
        let v = Volume::default();
        assert_eq!([v, v.next(), v.next().next()].map(Volume::label), ["Alto", "Medio", "Silencio"]);
        assert_eq!(v.next().next().next(), v);
        assert_eq!(Volume::Mute.gain(), 0.0);
    }

    /// Todos seguidos, para escucharlos: `WAVS=/carpeta cargo test write_wavs -- --ignored`.
    #[test]
    #[ignore = "deja archivos para escucharlos"]
    fn write_wavs() {
        let dir = std::path::PathBuf::from(std::env::var("WAVS").unwrap());
        std::fs::create_dir_all(&dir).unwrap();
        for s in Sfx::ALL {
            std::fs::write(dir.join(format!("{s:?}.wav")), s.wav()).unwrap();
        }
        for l in Loop::ALL {
            std::fs::write(dir.join(format!("bucle-{l:?}.wav")), l.wav()).unwrap();
        }
    }
}
