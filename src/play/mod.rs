//! Marco común de todas las actividades.
//!
//! Fases: tutorial → centrar mando → cuenta atrás → juego → resultados. El tutorial es lo único
//! que espera a alguien; en lo demás, un tope de tiempo impide que nadie deje parada la partida.
//!
//! Cada deporte registra sus actividades con `install`: `setup` monta la escena al entrar en
//! `Screen::Match` y `play` la mueve mientras `Match::phase == Play` y no hay repetición. Hablan
//! con el marco por `Court`: gestos, mandos, turnos, marcador, datos y final.

pub mod ball;
pub mod call;
pub mod cheers;
pub mod court;
pub mod crowd;
pub mod cue;
pub mod fx;
pub mod hail;
pub mod hud;
pub mod intro;
pub mod movers;
pub mod race;
pub mod replay;
pub mod results;
#[cfg(test)]
pub mod trial;
pub mod rush;
pub mod tutorial;
pub mod views;
pub mod wake;

pub use court::Court;
pub use fx::{Ttl, shout};
pub use views::Cameras;

use std::collections::BTreeMap;

use bevy::ecs::system::ScheduleSystem;
use bevy::prelude::*;

use crate::audio::{Sfx, sfx};
use crate::catalog::{ActivityId, Pace, Spec, Step};
use crate::geo::*;
use crate::island;
use crate::motion::{Controls, Gesture, Listening, Trackers};
use crate::network::{Pad, PhoneView, PhoneViews, host};
use crate::progress::Progress;
use crate::sky::{Look, Mood};
use crate::state::*;
use crate::training::Drill;
use crate::ui::scenery::{CameraRig, SceneRoot};

/// Cada número de la cuenta atrás.
const BEAT: f32 = 0.8;
/// Lo que se espera a que alguien centre su mando.
pub const CENTER_LIMIT: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Phase {
    /// Cómo se juega, el tiempo que haga falta.
    #[default]
    Tutorial,
    /// Cada uno apunta a la tele y toca «Centrar».
    Center,
    Countdown,
    Play,
    Results,
}

/// Lo que ha hecho un jugador.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Report {
    /// Puesto desde 1; los empates lo comparten.
    pub place: usize,
    /// Marca de la actividad (`Spec::mark`). `None`: no la ha completado.
    pub mark: Option<f32>,
    /// Lo que se lee en la tabla: «182 puntos», «6-4»…
    pub detail: String,
    /// Datos para insignias y totales.
    pub stats: BTreeMap<&'static str, f32>,
}

/// La partida en curso.
#[derive(Resource, Default)]
pub struct Match {
    pub id: ActivityId,
    /// Índice en `Spec::options`.
    pub option: usize,
    pub phase: Phase,
    /// Segundos en la fase actual.
    pub t: f32,
    pub reports: Vec<Report>,
    /// Datos que se van juntando durante la partida.
    pub stats: [BTreeMap<&'static str, f32>; MAX_PLAYERS],
    /// A quién le toca, en las actividades por turnos.
    pub turn: Option<usize>,
    /// Quién ha centrado ya su mando para lo que viene.
    pub centered: [bool; MAX_PLAYERS],
    /// Segundos esperando a que centre quien tiene el turno.
    pub waiting: f32,
    /// Equipo de cada jugador, si la actividad los tiene: con un compañero no se compite.
    pub teams: Option<Vec<usize>>,
    /// Asiento que ocupa el campeón o la campeona del deporte.
    pub champion: Option<usize>,
    /// Reto de entrenamiento en marcha, y a quién le toca hacerlo.
    pub drill: Option<Drill>,
    pub relay: crate::training::Relay,
    /// En el test de forma, el rótulo del botón que sigue.
    pub then: Option<&'static str>,
    /// Cómo va el torneo, si esta partida es una de sus pruebas.
    pub tour: Option<crate::tour::Stage>,
    /// Lo ganado: habilidad, insignias y récords. Lo rellena `progress` al acabar.
    pub gains: Vec<crate::progress::Gain>,
    /// Resultado ya anotado.
    pub settled: bool,
    /// Quién gana, en grande.
    pub hail: hail::Hail,
    /// Falta la presentación (`intro`).
    pub intro: bool,
    /// Partida más corta que la entera (bolos a tres entradas): qué parte es, de 0 a 1. No cuenta para
    /// récords ni para las insignias de marca, y la habilidad se mide a proporción.
    pub part: Option<f32>,
    /// Es una revancha: no se repite la presentación.
    pub again: bool,
    /// Alguien ha pedido ver el tutorial, aunque ya lo conozca.
    pub lesson: bool,
}

impl Match {
    pub fn new(id: ActivityId, option: usize) -> Self {
        Self { id, option: id.spec().option(option), ..default() }
    }

    pub fn spec(&self) -> &'static Spec {
        self.id.spec()
    }

    /// Lo que se explica en el tutorial: lo del reto, si es un reto.
    pub fn title(&self) -> &'static str {
        self.drill.map_or(self.spec().title, |d| d.info().title)
    }

    pub fn gesture(&self) -> Gesture {
        self.drill.map_or(self.spec().gesture, |d| d.info().gesture)
    }

    /// Nombre corto de lo que se explica, para apuntar quién lo ha visto.
    pub fn lesson_slug(&self) -> &'static str {
        self.drill.map_or(self.spec().slug, |d| d.info().slug)
    }

    pub fn steps(&self) -> [&'static Step; 3] {
        let [a, b, c] = &self.spec().lesson;
        self.drill.map_or([a, b, c], |d| d.steps())
    }

    pub fn enter(&mut self, p: Phase) {
        self.phase = p;
        self.t = 0.0;
    }

    /// ¿Se manejan botones en pantalla en vez de jugar?
    pub fn in_menu(&self) -> bool {
        matches!(self.phase, Phase::Tutorial | Phase::Results)
    }

    /// ¿Juegan estos dos en el mismo equipo?
    pub fn allies(&self, a: usize, b: usize) -> bool {
        self.teams.as_ref().is_some_and(|t| t.get(a).is_some() && t.get(a) == t.get(b))
    }

    /// Fin de la partida. Los datos juntados con `Court::stat` se añaden solos.
    pub fn finish(&mut self, mut reports: Vec<Report>) {
        for (r, s) in reports.iter_mut().zip(&mut self.stats) {
            for (k, v) in std::mem::take(s) {
                r.stats.entry(k).or_insert(v);
            }
        }
        self.reports = reports;
        self.enter(Phase::Results);
    }
}

/// Puestos (desde 1) a partir de una puntuación en la que menos es mejor. Los empates
/// comparten puesto y el siguiente salta: 1, 1, 3…
pub fn places<T: PartialOrd>(scores: &[T]) -> Vec<usize> {
    scores.iter().map(|s| 1 + scores.iter().filter(|o| *o < s).count()).collect()
}

/// Informes a partir de las marcas de cada uno. `lower`: menos es mejor. Quien no tiene marca
/// queda detrás de todos.
pub fn rank(marks: &[Option<f32>], lower: bool, detail: impl Fn(usize) -> String) -> Vec<Report> {
    let key: Vec<f32> = marks.iter().map(|m| m.map_or(f32::MAX, |v| if lower { v } else { -v })).collect();
    places(&key)
        .into_iter()
        .enumerate()
        .map(|(i, place)| Report { place, mark: marks[i], detail: detail(i), stats: default() })
        .collect()
}

/// Deshace los empates con otro criterio, mejor cuanto más alto: quien lo gana conserva el puesto y
/// el resto baja. `why` lo explica en el detalle de quienes empataban, para que nadie pregunte.
pub fn untie<T: PartialOrd>(reports: &mut [Report], key: impl Fn(usize) -> T, why: impl Fn(usize) -> String) {
    let old: Vec<usize> = reports.iter().map(|r| r.place).collect();
    let ahead = |i: usize| (0..old.len()).filter(|k| old[*k] == old[i] && key(*k) > key(i)).count();
    let split = |i: usize| (0..old.len()).any(|k| old[k] == old[i] && key(k) != key(i));
    for i in 0..old.len() {
        reports[i].place += ahead(i);
        if split(i) {
            reports[i].detail = format!("{} · {}", reports[i].detail, why(i));
        }
    }
}

/// Quiénes quedan en cabeza.
pub fn leaders(reports: &[Report]) -> Vec<usize> {
    (0..reports.len()).filter(|i| reports[*i].place == 1).collect()
}

/// Índices de jugador ordenados por puesto.
pub fn ranking(reports: &[Report]) -> Vec<usize> {
    let mut v: Vec<usize> = (0..reports.len()).collect();
    v.sort_by_key(|i| reports[*i].place);
    v
}

/// Reparte `n` jugadores en dos equipos: las personas, enfrentadas; todas en el mismo si van
/// `together` o si enfrente está el campeón.
pub fn sides(n: usize, people: &[usize], champion: Option<usize>, together: bool) -> Vec<usize> {
    let room = [n.div_ceil(2), n / 2];
    let (mut out, mut count) = (vec![usize::MAX; n], [0; 2]);
    let mut put = |i: usize, want: usize, out: &mut Vec<usize>| {
        let t = if count[want] < room[want] { want } else { 1 - want };
        count[t] += 1;
        out[i] = t;
    };
    if let Some(c) = champion {
        put(c, 1, &mut out);
    }
    for (k, i) in people.iter().filter(|i| Some(**i) != champion).enumerate() {
        put(*i, if champion.is_some() || together { 0 } else { k % 2 }, &mut out);
    }
    for i in 0..n {
        if out[i] == usize::MAX {
            put(i, 1, &mut out);
        }
    }
    out
}

/// Número aleatorio con distribución normal aproximada.
pub fn gauss(mean: f32, sd: f32) -> f32 {
    let s: f32 = (0..6).map(|_| rand::random::<f32>()).sum::<f32>() - 3.0;
    mean + s * sd * std::f32::consts::SQRT_2
}

pub fn decimal(v: f32, digits: usize) -> String {
    format!("{v:.digits$}").replace('.', ",")
}

/// Avatar de un jugador dentro de la escena.
#[derive(Component, Clone, Copy)]
pub struct Actor(pub usize);

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum MatchSet {
    /// Al entrar: la actividad monta su escena.
    Setup,
    /// Cada fotograma: la actividad juega.
    Play,
}

/// ¿Se juega esta actividad? Los retos de entrenamiento van aparte (`drilling`).
pub fn is(id: ActivityId) -> impl Fn(Res<Match>) -> bool + Clone {
    move |m| m.id == id && m.drill.is_none()
}

/// ¿Se hace este reto?
pub fn drilling(d: Drill) -> impl Fn(Res<Match>) -> bool + Clone {
    move |m| m.drill == Some(d)
}

fn playing(id: ActivityId, drill: Option<Drill>) -> impl Fn(Res<Match>, Res<State<Screen>>, Res<replay::Replay>) -> bool + Clone {
    move |m, s, r| m.id == id && m.drill == drill && m.phase == Phase::Play && *s.get() == Screen::Match && !r.active()
}

/// Registra una actividad. `setup` corre al entrar, con la isla ya colocada en su sede; `play`,
/// en cada fotograma de juego.
pub fn install<A, B>(app: &mut App, id: ActivityId, setup: impl IntoScheduleConfigs<ScheduleSystem, A>, play: impl IntoScheduleConfigs<ScheduleSystem, B>) {
    app.add_systems(OnEnter(Screen::Match), setup.in_set(MatchSet::Setup).run_if(is(id)))
        .add_systems(Update, play.in_set(MatchSet::Play).run_if(playing(id, None)));
}

/// Lo mismo para un reto de entrenamiento, que se juega en la sede de su deporte.
pub fn install_drill<A, B>(app: &mut App, d: Drill, setup: impl IntoScheduleConfigs<ScheduleSystem, A>, play: impl IntoScheduleConfigs<ScheduleSystem, B>) {
    app.add_systems(OnEnter(Screen::Match), setup.in_set(MatchSet::Setup).run_if(drilling(d)))
        .add_systems(Update, play.in_set(MatchSet::Play).run_if(playing(d.info().activity, Some(d))));
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Match>()
        .init_resource::<court::Turns>()
        .configure_sets(OnEnter(Screen::Match), MatchSet::Setup.after(enter))
        .configure_sets(Update, MatchSet::Play.after(advance).run_if(in_state(Screen::Match)))
        .add_systems(OnEnter(Screen::Match), enter)
        .add_systems(OnExit(Screen::Match), leave)
        .add_systems(
            Update,
            (
                (tutorial::flow, advance, rest_pads, court::notice).chain().before(MatchSet::Play),
                (court::warn_away, court::centering, results::flow, phones).chain().after(MatchSet::Play),
            )
                .run_if(in_state(Screen::Match)),
        )
        .add_systems(PostUpdate, listen.after(crate::network::SendViews));
    fx::plugin(app);
    ball::plugin(app);
    cue::plugin(app);
    movers::plugin(app);
    hud::plugin(app);
    cheers::plugin(app);
    call::plugin(app);
    hail::plugin(app);
    replay::plugin(app);
    intro::plugin(app);
    results::plugin(app);
    tutorial::plugin(app);
    crowd::plugin(app);
    views::plugin(app);
    wake::plugin(app);
    rush::plugin(app);
}

fn enter(
    mut commands: Commands,
    mut game: ResMut<Match>,
    mut hud: ResMut<hud::Hud>,
    mut controls: ResMut<Controls>,
    mut trackers: ResMut<Trackers>,
    mut views: ResMut<PhoneViews>,
    mut rig: ResMut<CameraRig>,
    mut mood: ResMut<Mood>,
    (mut lobby, mut seats, mut session, settings): (ResMut<Lobby>, ResMut<Seats>, ResMut<Session>, Res<crate::music::Settings>),
    (mut split, progress): (ResMut<views::Views>, Res<Progress>),
    old: Query<Entity, With<SceneRoot>>,
) {
    *split = default();
    old.iter().for_each(|e| commands.entity(e).despawn());
    // Quien ha entrado en la sala durante la partida juega la siguiente. En un reto la mesa no cambia.
    if game.drill.is_none() {
        Lobby::fit(&mut lobby.reborrow(), &mut seats.reborrow());
        *session = session.again(&lobby, &seats);
        session.help(&settings);
        game.champion = game.champion.and_then(|_| session.crown(game.id.sport()));
    }
    // Una revancha empieza de cero, sin repetir el tutorial.
    // El tutorial solo sale si hay alguien que no lo conoce, o si se pide. En un relevo, nunca: ya salió.
    let known = tutorial::known(&game, &session, &seats, &progress);
    let phase = if !game.lesson && (known || !game.relay.done.is_empty()) { Phase::Center } else { Phase::Tutorial };
    // «¡Listo!» empieza de cero: el de la sala no vale para el tutorial.
    seats.0.iter_mut().filter(|s| s.ready).for_each(|s| s.ready = false);
    *game = Match { phase, intro: !game.again, champion: game.champion, drill: game.drill, relay: std::mem::take(&mut game.relay), ..Match::new(game.id, game.option) };
    *hud = default();
    commands.insert_resource(court::Turns::default());
    *controls = default();
    trackers.0.iter_mut().for_each(|t| t.reset());
    views.0 = default();
    rig.speed = 3.0;
    mood.cut(lobby.daytime.look());
    commands.queue(move |world: &mut World| {
        let id = world.resource::<Match>().id;
        island::settle(world, Some(id.sport()));
    });
}

fn leave(mut listening: ResMut<Listening>, mut hud: ResMut<hud::Hud>) {
    *listening = default();
    *hud = default();
}

/// Pasa de fase cuando toca.
fn advance(mut commands: Commands, time: Res<Time>, mut game: ResMut<Match>, session: Res<Session>, seats: Res<Seats>, trackers: Res<Trackers>, replay: Res<replay::Replay>, mut beat: Local<i32>) {
    // El reloj de la partida espera a que acabe la repetición.
    if replay.active() {
        return;
    }
    game.t += time.delta_secs();
    match game.phase {
        // La presentación; mientras tanto ya se puede ir centrando.
        Phase::Center if game.intro => {
            if game.t >= intro::LONG {
                (game.intro, game.t) = (false, 0.0);
            }
        }
        Phase::Center => {
            // Por turnos, cada uno centra justo antes del suyo.
            let turns = game.spec().pace == Pace::Turns;
            let pending = (0..session.len()).any(|i| must_center(i, &game, &session, &seats, &trackers));
            if turns || !pending || game.t > CENTER_LIMIT {
                *beat = 0;
                game.enter(Phase::Countdown);
            }
        }
        Phase::Countdown => {
            let k = (game.t / BEAT) as i32 + 1;
            if k != *beat {
                *beat = k;
                let (text, color) = match k {
                    1 => ("3", hex(0xff4f6d)),
                    2 => ("2", hex(0xffa62b)),
                    3 => ("1", hex(0x17c3b2)),
                    _ => ("¡YA!", hex(0x2fbf62)),
                };
                shout(&mut commands, text, color, BEAT);
                sfx(&mut commands, if k < 4 { Sfx::Tick } else { Sfx::Go });
            }
            if k >= 4 {
                game.enter(Phase::Play);
            }
        }
        _ => {}
    }
}

/// ¿Tiene que centrar su mando y aún no lo ha hecho?
pub fn must_center(i: usize, game: &Match, session: &Session, seats: &Seats, trackers: &Trackers) -> bool {
    // En un reto, solo quien lo hace.
    !game.centered[i] && (game.drill.is_none() || game.relay.now() == i) && !session.automatic(seats, i) && trackers.live(i)
}

/// El deporte pone el mando en cada fotograma: el que deje de poner se apaga solo, sin que tenga que
/// acordarse de quitarlo mientras rueda la bola o durante una repetición.
fn rest_pads(game: Res<Match>, mut views: ResMut<PhoneViews>) {
    if game.phase != Phase::Play {
        return;
    }
    for v in views.0.iter_mut().flatten() {
        if let PhoneView::Pad { enabled, .. } = v {
            *enabled = false;
        }
    }
}

/// Vistas de los móviles fuera del juego en sí: tutorial, centrar y resultados.
fn phones(game: Res<Match>, session: Res<Session>, seats: Res<Seats>, trackers: Res<Trackers>, mut views: ResMut<PhoneViews>) {
    let host = host(&seats);
    for i in 0..session.len() {
        if !seats.0[i].online() {
            continue;
        }
        match game.phase {
            Phase::Tutorial => views.0[i] = Some(tutorial::phone(&game, &seats.0[i], tutorial::waited(&session, &seats).len() > 1, host == Some(i))),
            Phase::Center => {
                views.0[i] = Some(if must_center(i, &game, &session, &seats, &trackers) {
                    PhoneView::Center { title: "Centra tu mando".into(), text: "Apunta a la tele y toca el botón.".into() }
                } else {
                    PhoneView::Wait { title: "¡Listo!".into(), text: "Esperando a los demás…".into(), edit: false, cheer: false }
                });
            }
            Phase::Countdown => views.0[i] = Some(PhoneView::Wait { title: "¡Preparados!".into(), text: "Mira la tele".into(), edit: false, cheer: false }),
            Phase::Results => views.0[i] = Some(results::phone(&game, i, host == Some(i))),
            Phase::Play => {}
        }
    }
}

/// Le dice al detector qué gesto buscar en cada asiento, según el mando que tiene delante.
fn listen(game: Res<Match>, screen: Res<State<Screen>>, views: Res<PhoneViews>, mut listening: ResMut<Listening>) {
    for (g, v) in listening.0.iter_mut().zip(&views.0) {
        *g = match v {
            Some(PhoneView::Pad { pad: Pad { gesture, .. }, enabled: true, .. }) => Some(*gesture),
            // En el tutorial se puede practicar.
            Some(PhoneView::Lesson { .. }) if *screen.get() == Screen::Match && game.phase == Phase::Tutorial => Some(game.gesture()),
            _ => None,
        };
    }
}

/// Luz de cada momento del día.
impl Daytime {
    pub fn look(self) -> Look {
        match self {
            Daytime::Day => Look::ISLE,
            Daytime::Sunset => Look::SUNSET,
            Daytime::Night => Look::NIGHT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ties_share_the_place() {
        assert_eq!(places(&[2.0, 1.0, 1.0, 5.0]), [3, 1, 1, 4]);
        let r = rank(&[Some(10.0), None, Some(30.0)], false, |_| String::new());
        assert_eq!(r.iter().map(|r| r.place).collect::<Vec<_>>(), [2, 3, 1]);
        let r = rank(&[Some(10.0), None, Some(30.0)], true, |_| String::new());
        assert_eq!(r.iter().map(|r| r.place).collect::<Vec<_>>(), [1, 3, 2]);
        assert_eq!(ranking(&r), [0, 2, 1]);
    }

    #[test]
    fn a_second_rule_splits_ties_and_says_so() {
        let mut r = rank(&[Some(5.0), Some(7.0), Some(7.0), Some(7.0), Some(5.0)], false, |_| "x".into());
        let second = [1, 4, 9, 4, 1];
        untie(&mut r, |i| second[i], |i| format!("{} plenos", second[i]));
        assert_eq!(r.iter().map(|r| r.place).collect::<Vec<_>>(), [4, 2, 1, 2, 4]);
        assert_eq!(leaders(&r), [2]);
        assert_eq!(r[1].detail, "x · 4 plenos");
        assert_eq!(r[0].detail, "x", "siguen empatados: no hay nada que explicar");
    }

    #[test]
    fn finishing_keeps_what_was_counted() {
        let mut m = Match::new(ActivityId::TenFrames, 99);
        m.stats[1].insert("strikes", 3.0);
        m.finish(vec![Report::default(), Report { stats: [("strikes", 9.0)].into(), ..default() }]);
        assert!(m.reports[0].stats.is_empty());
        assert_eq!(m.reports[1].stats["strikes"], 9.0, "lo que dice la actividad manda");
        assert_eq!(m.phase, Phase::Results);
    }

    #[test]
    fn a_pad_nobody_renews_goes_to_sleep() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = World::new();
        let pad = || Some(PhoneView::Pad { title: "¡Te toca!".into(), text: String::new(), enabled: true, pad: Pad::new(crate::motion::Gesture::Bowl) });
        let awake = |w: &World| matches!(w.resource::<PhoneViews>().0[0], Some(PhoneView::Pad { enabled: true, .. }));
        for (phase, on) in [(Phase::Countdown, true), (Phase::Play, false)] {
            w.insert_resource(Match { phase, ..Match::new(ActivityId::TenFrames, 0) });
            w.init_resource::<PhoneViews>();
            w.resource_mut::<PhoneViews>().0[0] = pad();
            w.run_system_once(rest_pads).unwrap();
            assert_eq!(awake(&w), on, "{phase:?}");
        }
    }

    #[test]
    fn people_face_each_other_or_the_champion() {
        assert_eq!(sides(2, &[0, 1], None, false), [0, 1]);
        assert_eq!(sides(2, &[1], None, false), [1, 0]);
        assert_eq!(sides(4, &[0, 1], None, false), [0, 1, 1, 0]);
        assert_eq!(sides(4, &[0, 1, 2, 3], None, false), [0, 1, 0, 1]);
        assert_eq!(sides(4, &[0, 1], Some(3), false), [0, 0, 1, 1]);
        let t = sides(4, &[0, 1, 2], Some(3), false);
        assert_eq!((t[0], t[1], t[2], t[3]), (0, 0, 1, 1));
        // Juntas, da igual en qué sitios: las personas en el mismo equipo mientras quepan, y tres por equipo.
        for people in [&[0, 1][..], &[1, 4], &[0, 2, 5], &[0, 1, 2, 3]] {
            let t = sides(6, people, None, true);
            assert_eq!(t.iter().filter(|x| **x == 0).count(), 3, "{people:?}: {t:?}");
            assert_eq!(people.iter().filter(|i| t[**i] == 0).count(), people.len().min(3), "{people:?}: {t:?}");
        }
        for n in 2..=6 {
            for h in 0..=n {
                let t = sides(n, &(0..h).collect::<Vec<_>>(), None, false);
                assert_eq!(t.iter().filter(|x| **x == 0).count(), n.div_ceil(2));
            }
        }
    }
}
