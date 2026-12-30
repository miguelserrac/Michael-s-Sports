//! `Court`: lo que una actividad necesita del marco, en un solo parámetro de sistema.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::hud::Hud;
use super::{CENTER_LIMIT, Match, Phase, Report, must_center};
use crate::motion::{Act, Control, Controls, Listening, Move, Trackers};
use crate::network::{Buzz, Haptic, Pad, PhoneView, PhoneViews};
use crate::state::*;

/// Lo que recuerda el marco del turno en marcha.
#[derive(Resource, Default)]
pub struct Turns {
    /// Segundos desde que empezó el turno.
    pub t: f32,
}

#[derive(SystemParam)]
pub struct Court<'w, 's> {
    pub game: ResMut<'w, Match>,
    pub session: Res<'w, Session>,
    pub controls: ResMut<'w, Controls>,
    pub hud: ResMut<'w, Hud>,
    seats: Res<'w, Seats>,
    lobby: Res<'w, Lobby>,
    listening: Res<'w, Listening>,
    trackers: Res<'w, Trackers>,
    turns: ResMut<'w, Turns>,
    views: ResMut<'w, PhoneViews>,
    time: Res<'w, Time>,
    events: MessageReader<'w, 's, Move>,
    buzz: MessageWriter<'w, Buzz>,
}

/// Solo en las capturas: cuántas CPU tienen vista propia, como si fueran personas, para ver la
/// pantalla partida con acción.
#[cfg(test)]
pub static GHOSTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

impl Court<'_, '_> {
    /// Participantes, CPU incluidas.
    pub fn n(&self) -> usize {
        self.session.len()
    }

    /// Segundos del fotograma, con un tope para que un tirón no rompa la física.
    pub fn dt(&self) -> f32 {
        self.time.delta_secs().min(0.1)
    }

    /// Segundos de juego.
    pub fn t(&self) -> f32 {
        self.game.t
    }

    /// ¿Lo lleva la CPU ahora mismo?
    pub fn bot(&self, i: usize) -> bool {
        self.session.automatic(&self.seats, i)
    }

    /// Quién juega de verdad ahora mismo: para repartir las vistas de la pantalla.
    pub fn people(&self) -> Vec<usize> {
        #[cfg(test)]
        if let n @ 1.. = GHOSTS.load(std::sync::atomic::Ordering::Relaxed) {
            return (0..self.n().min(n)).collect();
        }
        (0..self.n()).filter(|i| !self.bot(*i)).collect()
    }

    pub fn level(&self) -> Difficulty {
        self.lobby.difficulty
    }

    /// Lo bien que juega una CPU, de 0 a 1.
    pub fn prowess(&self, i: usize) -> f32 {
        if self.game.champion == Some(i) { 1.0 } else { self.level().pick(0.35, 0.62, 0.86) }
    }

    /// Opción elegida, como índice de `Spec::options`.
    pub fn option(&self) -> usize {
        self.game.option
    }

    /// Lo que han hecho las personas desde el fotograma anterior. Solo llega lo de quien tiene
    /// el mando encendido.
    pub fn moves(&mut self) -> Vec<(usize, Act)> {
        let n = self.session.len();
        self.events.read().filter(|m| m.seat < n && self.listening.0[m.seat].is_some()).map(|m| (m.seat, m.act)).collect()
    }

    pub fn control(&self, i: usize) -> &Control {
        &self.controls.0[i]
    }

    // ------------------------------------------------------------ Turnos

    /// Da el turno a un jugador. A partir de aquí hay que llamar a `ready` hasta que diga que sí.
    pub fn begin_turn(&mut self, i: usize) {
        self.game.turn = Some(i);
        self.game.centered[i] = false;
        self.game.waiting = 0.0;
        self.turns.t = 0.0;
        self.controls.0[i] = Control { source: self.controls.0[i].source, ..default() };
        self.hud.turn = Some(i);
        if !self.bot(i) {
            self.buzz.write(Buzz(i, Haptic::Turn));
        }
        let name = self.session.name(i).to_string();
        for k in (0..self.n()).filter(|k| *k != i) {
            self.watch(k, format!("Turno de {name}"), "Mira la tele y anima.");
        }
    }

    /// ¿Puede jugar ya quien tiene el turno? Le pide que centre el mando si usa sensores, con un
    /// tope: si no lo hace, se juega con el último centro.
    pub fn ready(&mut self) -> bool {
        let Some(i) = self.game.turn else { return true };
        if self.game.centered[i] {
            return true;
        }
        self.game.waiting += self.time.delta_secs();
        if must_center(i, &self.game, &self.session, &self.seats, &self.trackers) && self.game.waiting < CENTER_LIMIT {
            self.views.0[i] = Some(PhoneView::Center { title: "¡Te toca!".into(), text: "Apunta a la tele y toca el botón.".into() });
            return false;
        }
        self.game.centered[i] = true;
        true
    }

    /// Segundos desde que empezó el turno, sin contar lo que se tardó en centrar.
    pub fn turn_time(&mut self) -> f32 {
        self.turns.t += self.dt();
        self.turns.t
    }

    // ------------------------------------------------------------ Móviles

    /// Mando de un jugador. `enabled`: lo que haga cuenta ahora mismo.
    pub fn pad(&mut self, i: usize, title: impl Into<String>, text: impl Into<String>, enabled: bool, pad: Pad) {
        self.views.0[i] = Some(PhoneView::Pad { title: title.into(), text: text.into(), enabled, pad });
    }

    /// Lo que hay que hacer, dicho para quien mueve el móvil o para quien solo toca la pantalla.
    pub fn say(&self, i: usize, arm: &'static str, finger: &'static str) -> &'static str {
        if self.trackers.live(i) { arm } else { finger }
    }

    /// A este no le toca: que mire y anime.
    pub fn watch(&mut self, i: usize, title: impl Into<String>, text: impl Into<String>) {
        self.views.0[i] = Some(PhoneView::Watch { title: title.into(), text: text.into() });
    }

    pub fn buzz(&mut self, i: usize, kind: Haptic) {
        self.buzz.write(Buzz(i, kind));
    }

    // ------------------------------------------------------------ Datos y final

    /// Suma a un dato de la partida.
    pub fn stat(&mut self, i: usize, name: &'static str, add: f32) {
        *self.game.stats[i].entry(name).or_insert(0.0) += add;
    }

    /// Se queda con el mejor valor de un dato: rachas, distancias…
    pub fn best(&mut self, i: usize, name: &'static str, value: f32) {
        let v = self.game.stats[i].entry(name).or_insert(value);
        *v = v.max(value);
    }

    pub fn finish(&mut self, reports: Vec<Report>) {
        self.game.finish(reports);
    }
}

/// Atiende al toque de «Centrar» en las fases en las que se pide.
pub fn centering(mut game: ResMut<Match>, mut trackers: ResMut<Trackers>, mut events: MessageReader<Centered>) {
    for Centered(i) in events.read() {
        trackers.0[*i].center();
        if matches!(game.phase, Phase::Center | Phase::Play | Phase::Tutorial) {
            game.centered[*i] = true;
        }
    }
}

/// Un jugador ha tocado «Centrar mando».
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Centered(pub usize);
