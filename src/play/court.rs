//! `Court`: lo que una actividad necesita del marco, en un solo parámetro de sistema.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::hud::Hud;
use super::{CENTER_LIMIT, Match, Phase, Report, must_center};
use crate::motion::{Act, Control, Controls, Gesture, Listening, Move, Source, Trackers};
use crate::network::{Buzz, Emote, Haptic, Pad, PhoneView, PhoneViews};
use crate::state::*;

/// Turnos seguidos sin hacer nada a partir de los cuales se da a alguien por ido.
const GONE: u8 = 2;
/// Lo que dura en el mando el aviso de un lanzamiento que no ha salido.
const MISSED: f32 = 2.0;
/// Aviso y tope de los turnos de quien se ha ido, en segundos.
const AWAY: (f32, f32) = (1.0, 5.0);

/// Lo que recuerda el marco del turno en marcha y de quién se ha ido.
#[derive(Resource, Debug, Default)]
pub struct Turns {
    /// Segundos desde que empezó el turno.
    pub t: f32,
    /// Turnos seguidos que cada uno ha dejado pasar, y si ha tocado algo en este.
    idle: [u8; MAX_PLAYERS],
    touched: [bool; MAX_PLAYERS],
    /// El turno en marcha ya se ha contado con `lapse`.
    counted: bool,
    /// A quién hay que decirle en grande que le toca (`call`).
    pub call: Option<usize>,
    /// Segundos que queda en el mando el aviso de que un lanzamiento no ha salido.
    missed: [f32; MAX_PLAYERS],
    /// A quién se espera poco en este fotograma, porque se ha ido.
    rushed: Option<usize>,
}

impl Turns {
    /// Ha dado señales de vida: vuelve a tener todo su tiempo.
    fn touch(&mut self, i: usize) {
        (self.idle[i], self.touched[i]) = (0, true);
    }

    /// Acaba un turno suyo.
    fn close(&mut self, i: usize) {
        if !std::mem::take(&mut self.touched[i]) {
            self.idle[i] = self.idle[i].saturating_add(1);
        }
    }

    /// ¿Lleva dos turnos o más sin hacer nada?
    pub fn away(&self, i: usize) -> bool {
        self.idle[i] >= GONE
    }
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
        self.session.people(&self.seats)
    }

    pub fn level(&self) -> Difficulty {
        self.lobby.difficulty
    }

    /// Lo que se le perdona a esta persona, según el nivel y su ayuda.
    pub fn ease(&self, i: usize, easy: f32, medium: f32, hard: f32) -> f32 {
        self.session.ease(self.lobby.difficulty, i, easy, medium, hard)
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
        let (n, dt) = (self.session.len(), self.time.delta_secs());
        self.turns.missed.iter_mut().for_each(|t| *t = (*t - dt).max(0.0));
        let acts: Vec<_> = self.events.read().filter(|m| m.seat < n && self.listening.0[m.seat].is_some()).map(|m| (m.seat, m.act)).collect();
        // Nada desaparece en silencio: quien suelta sin gesto sabe que aún lo tiene en la mano.
        for &(i, act) in &acts {
            match act {
                Act::Drop => {
                    self.turns.missed[i] = MISSED;
                    self.buzz.write(Buzz(i, Haptic::Bad));
                }
                Act::Throw(_) | Act::Grab => self.turns.missed[i] = 0.0,
                _ => {}
            }
        }
        acts
    }

    pub fn control(&self, i: usize) -> &Control {
        &self.controls.0[i]
    }

    /// Cómo está ahora mismo el móvil de quien juega moviéndolo, y a cuántos rad/s gira. `None`: juega con
    /// el dedo o las teclas, lo lleva la CPU o no llegan datos.
    pub fn hand(&self, i: usize) -> Option<(Quat, f32)> {
        if self.bot(i) || self.controls.0[i].source != Source::Sensors { None } else { self.trackers.0[i].now() }
    }

    // ------------------------------------------------------------ Turnos

    /// Da el turno a un jugador. A partir de aquí hay que llamar a `ready` hasta que diga que sí.
    pub fn begin_turn(&mut self, i: usize) {
        if let Some(last) = self.game.turn.filter(|_| !self.turns.counted) {
            self.lapse(last);
        }
        self.turns.counted = false;
        self.turns.touched[i] = false;
        // Jugando sin nadie más, o con otra bola del mismo turno, ya se sabe a quién le toca.
        if self.game.turn != Some(i) {
            self.turns.call = Some(i).filter(|i| self.n() > 1 && !self.bot(*i));
        }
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
        let limit = if self.turns.away(i) { 0.0 } else { CENTER_LIMIT };
        if must_center(i, &self.game, &self.session, &self.seats, &self.trackers) && self.game.waiting < limit {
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

    /// Ha acabado un turno de `i`. Lo cuenta solo `begin_turn`; hace falta donde no se usa, o
    /// cuando se tira varias veces por turno.
    pub fn lapse(&mut self, i: usize) {
        self.turns.counted = true;
        if !self.bot(i) {
            self.turns.close(i);
        }
    }

    /// Aviso y tope del turno de una persona, en segundos: los del deporte o, si lleva dos turnos
    /// sin hacer nada, unos muy cortos hasta que toque algo. Se pide en cada fotograma que se la
    /// espera, y el marco avisa en la tele y en su móvil.
    pub fn limits(&mut self, i: usize, warn: f32, limit: f32) -> (f32, f32) {
        if !self.turns.away(i) {
            return (warn, limit);
        }
        self.turns.rushed = Some(i);
        (warn.min(AWAY.0), limit.min(AWAY.1))
    }

    // ------------------------------------------------------------ Móviles

    /// Mando de un jugador. `enabled`: lo que haga cuenta ahora mismo.
    pub fn pad(&mut self, i: usize, title: impl Into<String>, text: impl Into<String>, enabled: bool, pad: Pad) {
        let (mut title, mut text) = (title.into(), text.into());
        if enabled && self.turns.missed[i] > 0.0 && pad.gesture.releases() {
            let arm = if pad.gesture == Gesture::Bow { "Mantén un poco más antes de soltar." } else { "Mueve el brazo y suelta a la vez." };
            (title, text) = ("¡No ha salido!".into(), self.say(i, arm, if pad.gesture == Gesture::Bow { "Tira más de la cuerda." } else { "Desliza más, hacia arriba." }).into());
        }
        self.views.0[i] = Some(PhoneView::Pad { title, text, enabled, pad });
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

    /// Anuncia ya quién gana, a lo grande. Solo hace falta si la actividad celebra el final antes de
    /// `finish`; si no, sale solo.
    pub fn hail(&mut self, winners: Vec<usize>) {
        if self.n() > 1 && self.game.drill.is_none() {
            self.game.hail.who = Some(winners);
        }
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

/// Apunta quién da señales de vida: un gesto, una tecla, el botón o una reacción. Mover el móvil
/// sin más no cuenta: puede ir en un bolsillo.
pub fn notice(mut turns: ResMut<Turns>, controls: Res<Controls>, mut moves: MessageReader<Move>, mut centered: MessageReader<Centered>, mut emotes: MessageReader<Emote>) {
    let seats = moves.read().map(|m| m.seat).chain(centered.read().map(|c| c.0)).chain(emotes.read().map(|e| e.0));
    let held = controls.0.iter().enumerate().filter(|(_, c)| c.grip || c.source != Source::Sensors && (c.draw > 0.1 || c.lean != Vec2::ZERO)).map(|(i, _)| i);
    for i in seats.chain(held).filter(|i| *i < MAX_PLAYERS) {
        turns.touch(i);
    }
}

/// Avisa en la tele y en su móvil de que a alguien se le espera poco.
pub fn warn_away(mut turns: ResMut<Turns>, session: Res<Session>, mut hud: ResMut<Hud>, mut views: ResMut<PhoneViews>) {
    let who = turns.rushed.take();
    let text = who.map_or(String::new(), |i| format!("¿{} sigue ahí? Sus turnos irán deprisa hasta que haga un gesto", session.name(i)));
    if hud.away != text {
        hud.away = text;
    }
    if let Some(PhoneView::Pad { pad, enabled: true, .. }) = who.and_then(|i| views.0[i].as_mut()) {
        pad.hint = "¿Sigues ahí? Se tirará solo.".into();
    }
}

/// Un jugador ha tocado «Centrar mando».
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Centered(pub usize);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_idle_turns_make_someone_away_and_a_touch_brings_them_back() {
        let mut t = Turns::default();
        t.close(0);
        assert!(!t.away(0), "un despiste lo tiene cualquiera");
        t.close(0);
        assert!(t.away(0) && !t.away(1));
        t.touch(0);
        assert!(!t.away(0), "en cuanto toca algo, sin esperar a otro turno");
        // El turno en el que ha tocado algo no cuenta; los siguientes, sí.
        t.close(0);
        t.close(0);
        assert!(!t.away(0));
        t.close(0);
        assert!(t.away(0));
    }
}
