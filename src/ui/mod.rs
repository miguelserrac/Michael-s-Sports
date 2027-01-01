//! Interfaz: acciones, flujo entre pantallas y redibujado.
//!
//! Cada pantalla es una función pura `datos -> nodos` (`screens.rs`, `overlays.rs`).
//! Cuando cambia algo que se muestra se vuelve a dibujar, y `morph.rs` lleva las diferencias a lo
//! que ya había: ni un panel se borra por un cambio de datos.

pub mod anim;
mod corner;
pub mod icons;
mod morph;
pub mod nav;
mod overlays;
pub mod padtest;
pub mod people;
pub mod scenery;
pub mod screens;
pub mod studio;
pub mod widgets;
pub mod world;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::avatar::{AvatarLibrary, AvatarSpec, Field};
use crate::booth::Photos;
use crate::catalog::{ActivityId, Sport};
use crate::motion::Trackers;
use crate::music::{Choice, Music, Settings};
use crate::network::NetInfo;
use crate::play::Match;
use crate::progress::{Progress, Records, skill};
use crate::state::*;
use crate::tour::{self, Tour};
use crate::training::checkup::{self, Checkup};
use crate::training::{Drill, Relay};
use studio::Studio;
use screens::people_here;
use widgets::{CANVAS, Ui};

#[derive(Clone, Debug, PartialEq)]
pub enum UiAction {
    /// "Aceptar" sin ningún botón enfocado: lo natural de cada pantalla.
    Default,
    Back,
    Goto(Screen),
    Open(Overlay),
    CloseOverlay,
    /// Elegir un deporte: enseña sus actividades o, si solo tiene una, la prepara.
    PickSport(Sport),
    PickActivity(ActivityId),
    /// Índice en `Spec::options`.
    SetOption(usize),
    SetPlayers(usize),
    SeatAvatar(usize, String),
    EditFor(usize),
    SetDifficulty(Difficulty),
    SetDaytime(Daytime),
    /// Jugar o no contra el campeón o la campeona del deporte.
    SetChampion(bool),
    /// Torneo: cuántas pruebas, cuántos participantes, qué prueba se cambia y por qué deporte.
    TourLength(usize),
    TourPlayers(usize),
    TourSlot(usize),
    TourSport(Sport),
    TourShuffle,
    /// Empezar el torneo, pasar a la prueba siguiente o a la ceremonia.
    TourGo,
    PickDrill(Drill),
    /// Quién entrena: cada persona o todas por turnos.
    NextTrainee,
    /// Test de forma: empezarlo, o pasar al siguiente reto y al resultado.
    Checkup,
    Start,
    NextNetwork,
    /// Conexión de los móviles: normal o cifrada, que es la que da acceso a sus sensores.
    SetSecure(bool),
    /// Página siguiente o anterior de récords o perfiles; da la vuelta.
    Page(i8),
    /// Pestaña de los perfiles: habilidad, insignias o forma.
    Tab(u8),
    /// Deporte que se mira en los perfiles.
    ShowSport(Sport),
    /// Actividad de ese deporte cuyas insignias se miran.
    ShowActivity(usize),
    SetQuality(Choice),
    /// Gesto que se prueba en la prueba de mando.
    TryGesture(u8),
    /// Aceptar el reto del campeón, desde los resultados.
    Challenge,
    /// Sensibilidad de los gestos de un asiento, un punto más o menos.
    Sensitivity(usize, i8),
    /// Ayuda de un asiento, sí o no.
    Help(usize),
    StudioPick(String),
    StudioStep(Field, i32),
    StudioSet(Field, u8),
    StudioRandom,
    StudioNew,
    StudioSave,
    StudioDelete,
    StudioName,
    /// Revancha: la misma actividad, desde el principio y sin tutorial.
    Again,
    /// ¡A jugar!: cierra el tutorial.
    Begin,
    /// Volver a ver el tutorial, desde la pausa. La partida empieza de nuevo.
    Lesson,
    /// Dejar la partida y volver a elegir.
    ExitToMenu,
    SetFullscreen(bool),
    /// Cerrar el juego, ya preguntado.
    Quit,
    /// Volumen de todo: alto, medio o silencio.
    CycleVolume,
    /// Elegir la carpeta de música con el selector de Windows.
    PickMusicFolder,
    /// Escribir su ruta a mano; otra vez, aceptarla.
    TypeMusicFolder,
    RescanMusic,
    ForgetMusic,
    /// Bajar o subir un punto la música o los efectos.
    MusicVolume(i8),
    SfxVolume(i8),
}

#[derive(Message, Clone, Debug)]
pub struct Activate(pub UiAction);

/// Preferencias volátiles de la interfaz.
#[derive(Resource, Default)]
pub struct UiPrefs {
    pub page: usize,
    /// Quiere medirse con el campeón del deporte.
    pub champion: bool,
    /// Pestaña, deporte y actividad que se miran en los perfiles.
    pub tab: u8,
    pub sport: Option<Sport>,
    pub activity: usize,
    /// Gesto que se busca en la prueba de mando.
    pub gesture: u8,
    /// Al test de forma se ha entrado desde un perfil.
    pub from_profile: bool,
}

/// Todo lo que atiende a los botones y redibuja la interfaz.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct UiFlow;

/// Raíz de la pantalla de menú que se está viendo.
#[derive(Component)]
pub struct ScreenRoot;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Activate>()
            .init_resource::<UiPrefs>()
            .init_resource::<nav::Focus>()
            .init_resource::<Studio>()
            .add_plugins((scenery::SceneryPlugin, padtest::plugin))
            .add_systems(
                Update,
                (
                    fit_canvas,
                    nav::assign_layers,
                    nav::navigate,
                    studio::typing,
                    flow,
                    pause_clock,
                    draw_screen,
                    draw_overlay,
                    corner::draw,
                    nav::glints,
                    nav::beats,
                    nav::springs,
                    (anim::tick, anim::leave, anim::float, anim::play, anim::moves).chain(),
                )
                    .chain()
                    .in_set(UiFlow),
            )
            .add_systems(PostUpdate, world::place_labels.after(scenery::camera).before(bevy::ui::UiSystems::Layout));
    }
}

fn fit_canvas(window: Single<&Window>, mut scale: ResMut<UiScale>) {
    let s = (window.width() / CANVAS.x).min(window.height() / CANVAS.y).max(0.1);
    if (scale.0 - s).abs() > 1e-4 {
        scale.0 = s;
    }
}

fn pause_clock(modal: Res<Modal>, screen: Res<State<Screen>>, mut time: ResMut<Time<Virtual>>) {
    let stop = screen.get().in_game() && modal.is_some();
    if stop != time.is_paused() {
        if stop { time.pause() } else { time.unpause() }
    }
}

/// Todo lo que las pantallas pueden mostrar.
#[derive(SystemParam)]
pub struct Data<'w> {
    pub lobby: Res<'w, Lobby>,
    pub seats: Res<'w, Seats>,
    pub library: Res<'w, AvatarLibrary>,
    pub records: Res<'w, Records>,
    pub progress: Res<'w, Progress>,
    pub trackers: Res<'w, Trackers>,
    pub touch: Res<'w, crate::network::ByTouch>,
    pub net: Res<'w, NetInfo>,
    pub prefs: Res<'w, UiPrefs>,
    pub studio: Res<'w, Studio>,
    pub settings: Res<'w, Settings>,
    pub music: Res<'w, Music>,
    pub bench: Res<'w, padtest::Bench>,
    pub checkup: Res<'w, Checkup>,
    pub tour: Res<'w, Tour>,
    pub photos: Photos<'w>,
    /// La última vez el juego se cayó.
    pub crashed: Option<Res<'w, crate::desktop::Crashed>>,
}

impl Data<'_> {
    /// ¿Puede alguien de la sala retar al campeón del deporte elegido?
    pub fn champion_open(&self) -> bool {
        champion_open(&self.lobby, &self.seats, &self.progress)
    }

    pub fn champion_on(&self) -> bool {
        champion_on(&self.lobby, &self.seats, &self.progress, &self.prefs)
    }

    /// El código QR de ahora. Solo se vuelve a dibujar si cambia la dirección.
    fn qr(&mut self, last: &mut Option<(String, Handle<Image>)>) -> Option<Handle<Image>> {
        let url = self.net.url()?;
        if last.as_ref().is_none_or(|(u, _)| *u != url) {
            *last = Some((url.clone(), self.photos.add_image(overlays::qr_image(&url))));
        }
        last.as_ref().map(|l| l.1.clone())
    }

    fn changed(&self) -> bool {
        self.lobby.is_changed()
            || self.seats.is_changed()
            || self.library.is_changed()
            || self.records.is_changed()
            || self.progress.is_changed()
            || self.net.is_changed()
            || self.prefs.is_changed()
            || self.studio.is_changed()
            || self.settings.is_changed()
            || self.checkup.is_changed()
            || self.tour.is_changed()
            || self.touch.is_changed()
    }
}

/// Lienzo 1280×720 centrado en la ventana.
pub fn canvas(commands: &mut Commands, z: i32, body: impl FnOnce(&mut Ui)) -> Entity {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            GlobalZIndex(z),
        ))
        .with_children(|p| {
            p.spawn(Node { width: px(CANVAS.x), height: px(CANVAS.y), flex_shrink: 0.0, ..default() })
                .with_children(body);
        })
        .id()
}

/// Cambia un dibujo por otro. Si enseñan lo mismo, el antiguo se retoca en su sitio; si no, se va
/// y el nuevo entra con su animación.
pub fn swap(commands: &mut Commands, old: impl Iterator<Item = Entity>, new: Entity, same: bool) {
    let mut keep = same;
    for e in old {
        if keep {
            morph::morph(commands, e, new);
            keep = false;
        } else {
            commands.entity(e).despawn();
        }
    }
}

fn draw_screen(
    mut commands: Commands,
    screen: Res<State<Screen>>,
    mut data: Data,
    old: Query<Entity, With<ScreenRoot>>,
    time: Res<Time<Real>>,
    (mut shown, mut beat, mut images): (Local<Option<Screen>>, Local<f32>, Local<Option<(String, Handle<Image>)>>),
) {
    let s = *screen.get();
    let same = *shown == Some(s);
    // La prueba de mando enseña datos que no paran, y la sala, si llegan los sensores de cada uno.
    let every = match s {
        Screen::PadTest => 0.1,
        Screen::Room => 0.5,
        _ => f32::MAX,
    };
    let live = time.elapsed_secs() - *beat > every;
    if live {
        *beat = time.elapsed_secs();
    }
    if same && (s.in_game() || !(live || data.changed())) {
        return;
    }
    // Lo que se va sale por un lado y lo nuevo llega por el otro.
    let side = shown.map_or(0.0, |from| if anim::depth(s) >= anim::depth(from) { 1.0 } else { -1.0 });
    *shown = Some(s);
    if !same {
        old.iter().for_each(|e| anim::dismiss(&mut commands, e, -side));
        if !old.is_empty() {
            crate::audio::sfx(&mut commands, crate::audio::Sfx::Slide);
        }
    }
    if s.in_game() {
        return;
    }
    let qr = if s == Screen::Room { data.qr(&mut images) } else { None };
    let root = canvas(&mut commands, 0, |p| screens::draw(p, s, qr, &mut data));
    commands.entity(root).insert(ScreenRoot);
    if same {
        swap(&mut commands, old.iter(), root, true);
    } else {
        anim::entrance(&mut commands, root, side);
    }
}

fn draw_overlay(
    mut commands: Commands,
    modal: Res<Modal>,
    screen: Res<State<Screen>>,
    mut data: Data,
    mut images: Local<Option<(String, Handle<Image>)>>,
    old: Query<Entity, With<nav::ModalRoot>>,
    mut extra: ResMut<nav::Focus>,
    mut shown: Local<Option<std::mem::Discriminant<Overlay>>>,
) {
    // El estado de la carpeta cambia solo mientras se busca en ella.
    let music = matches!(modal.0, Some(Overlay::Music)) && data.music.is_changed();
    if !modal.is_changed() && !data.changed() && !music {
        return;
    }
    let kind = modal.0.as_ref().map(std::mem::discriminant);
    let same = *shown == kind;
    if !same {
        extra.action = None;
    }
    *shown = kind;
    let Some(o) = modal.0 else {
        old.iter().for_each(|e| anim::dismiss(&mut commands, e, 0.0));
        return;
    };
    let qr = data.qr(&mut images);
    let root = overlays::draw(&mut commands, o, screen.get().in_game(), qr, &mut data);
    swap(&mut commands, old.iter(), root, same);
}

#[derive(SystemParam)]
struct Flow<'w> {
    screen: Res<'w, State<Screen>>,
    next: ResMut<'w, NextState<Screen>>,
    modal: ResMut<'w, Modal>,
    lobby: ResMut<'w, Lobby>,
    seats: ResMut<'w, Seats>,
    session: ResMut<'w, Session>,
    library: ResMut<'w, AvatarLibrary>,
    net: ResMut<'w, NetInfo>,
    prefs: ResMut<'w, UiPrefs>,
    studio: ResMut<'w, Studio>,
    focus: ResMut<'w, nav::Focus>,
    game: ResMut<'w, Match>,
    settings: ResMut<'w, Settings>,
    progress: Res<'w, Progress>,
    checkup: ResMut<'w, Checkup>,
    tour: ResMut<'w, Tour>,
    exit: MessageWriter<'w, AppExit>,
}

impl Flow<'_> {
    fn go(&mut self, s: Screen) {
        // Salir a otra pantalla deja a medias el test de forma.
        if self.checkup.active() && s != Screen::Match {
            self.checkup.quit();
        }
        // Y el torneo.
        if self.tour.on && s != Screen::Match {
            self.lobby.daytime = self.tour.stop().unwrap_or(self.lobby.daytime);
        }
        self.modal.0 = None;
        self.focus.action = None;
        self.next.set(s);
    }

    /// Cierra la ventana. En partida, el QR y la música vuelven a la pausa desde la que se
    /// abrieron.
    fn close(&mut self) {
        if self.modal.0 == Some(Overlay::MusicPrompt) {
            self.settings.music_prompt_shown = true;
        }
        let paused = self.screen.get().in_game() && matches!(self.modal.0, Some(Overlay::Qr | Overlay::Music));
        self.modal.0 = paused.then_some(Overlay::Pause);
    }

    fn fit(&mut self) {
        Lobby::fit(&mut self.lobby.reborrow(), &mut self.seats.reborrow());
    }

    /// Un sitio para el campeón, si se le ha elegido y no lo hay.
    fn seat_champion(&mut self) {
        if self.prefs.champion && champion_open(&self.lobby, &self.seats, &self.progress) {
            let (_, most) = self.lobby.range(&self.seats);
            let n = self.lobby.players.max(self.lobby.people(&self.seats) + 1).min(most);
            if n != self.lobby.players {
                self.lobby.players = n;
            }
        }
    }

    /// De dónde se viene al preparar una partida.
    fn origin(&self) -> Screen {
        match self.lobby.drill {
            Some(_) => Screen::Training,
            None if self.lobby.sport.def().activities.len() == 1 => Screen::Sports,
            None => Screen::Activities,
        }
    }

    fn back(&mut self) {
        let s = *self.screen.get();
        if self.modal.is_some() {
            self.close();
            return;
        }
        match s {
            Screen::Title => self.modal.0 = Some(Overlay::Quit),
            Screen::Room => self.go(Screen::Title),
            Screen::Avatars => self.go(Screen::Room),
            Screen::Sports => self.go(Screen::Avatars),
            Screen::Fitness if self.prefs.from_profile => self.go(Screen::Profile),
            Screen::Fitness => self.go(Screen::Training),
            Screen::Activities | Screen::Tour | Screen::Training | Screen::Profile | Screen::Records | Screen::Options => self.go(Screen::Sports),
            Screen::Setup => {
                let to = self.origin();
                self.go(to);
            }
            Screen::PadTest => self.go(Screen::Options),
            Screen::Studio if self.studio.from_options => self.go(Screen::Options),
            Screen::Studio => self.go(Screen::Avatars),
            Screen::Match => self.modal.0 = Some(Overlay::Pause),
        }
    }
}

/// ¿Hay alguien con nivel para retar al campeón del deporte elegido, y sitio para él en la actividad?
pub fn champion_open(lobby: &Lobby, seats: &Seats, progress: &Progress) -> bool {
    let fits = lobby.drill.is_none() && lobby.activity.spec().champion_fits(lobby.people(seats));
    fits && (0..MAX_PLAYERS).any(|i| seats.human(i) && progress.skill(&seats.0[i].spec.id, lobby.sport) >= skill::RIVAL)
}

/// Se va a jugar contra el campeón: se ha elegido, se puede y tiene un asiento de CPU.
pub fn champion_on(lobby: &Lobby, seats: &Seats, progress: &Progress, prefs: &UiPrefs) -> bool {
    prefs.champion && lobby.players > lobby.people(seats) && champion_open(lobby, seats, progress)
}

fn flow(mut events: MessageReader<Activate>, mut f: Flow) {
    for Activate(action) in events.read() {
        let screen = *f.screen.get();
        match action.clone() {
            UiAction::Default => match (screen, f.modal.0) {
                (_, Some(_)) => f.close(),
                (Screen::Title, _) => f.go(Screen::Room),
                (Screen::Room, _) => f.go(Screen::Avatars),
                (Screen::Avatars, _) => f.go(Screen::Sports),
                (Screen::Setup, _) => start(&mut f),
                (Screen::Tour, _) => tour_go(&mut f),
                (s, _) if !s.in_game() => f.focus.first = true,
                _ => {}
            },
            UiAction::Back => f.back(),
            UiAction::Goto(Screen::Studio) => {
                let first = f.library.avatars[0].clone();
                *f.studio = Studio { draft: first, from_options: screen == Screen::Options, ..default() };
                f.go(Screen::Studio);
            }
            UiAction::Goto(s) => {
                if s == Screen::Fitness {
                    // El último resultado solo se ve al acabar.
                    f.checkup.quit();
                    f.prefs.from_profile = screen == Screen::Profile;
                    // Desde un perfil, el test es de quien se está mirando.
                    if f.prefs.from_profile {
                        let who = people_here(&f.seats);
                        f.checkup.seat = who[f.prefs.page % who.len()];
                    } else {
                        f.checkup.seat = f.lobby.solo.filter(|i| f.seats.human(*i)).unwrap_or(0);
                    }
                }
                f.prefs.page = 0;
                f.go(s);
            }
            UiAction::Open(o) => f.modal.0 = Some(o),
            UiAction::CloseOverlay => f.close(),
            UiAction::PickSport(s) => {
                f.lobby.sport = s;
                match s.def().activities {
                    [only] => pick(&mut f, only.id),
                    _ => f.go(Screen::Activities),
                }
            }
            UiAction::PickActivity(id) => pick(&mut f, id),
            UiAction::PickDrill(d) => {
                if d.info().ready {
                    f.checkup.quit();
                    let who = f.lobby.trainees(&f.seats);
                    train(&mut f, d, who);
                } else {
                    f.modal.0 = Some(Overlay::Soon);
                }
            }
            UiAction::TourLength(n) => {
                let people = f.seats.humans();
                f.tour.resize(n, people);
            }
            UiAction::TourPlayers(n) => {
                let people = f.seats.humans();
                f.tour.players = n;
                f.tour.fit(people);
            }
            UiAction::TourSlot(k) => f.tour.cursor = k.min(f.tour.stops.len().max(1) - 1),
            UiAction::TourSport(s) => {
                let people = f.seats.humans();
                f.tour.put(s, people);
            }
            UiAction::TourShuffle => {
                let (n, people) = (f.tour.stops.len(), f.seats.humans());
                f.tour.shuffle(n, people);
            }
            UiAction::TourGo => tour_go(&mut f),
            UiAction::NextTrainee if screen == Screen::Fitness => {
                let who = people_here(&f.seats);
                let k = who.iter().position(|i| *i == f.checkup.seat).map_or(0, |k| (k + 1) % who.len());
                f.checkup.quit();
                f.checkup.seat = who[k];
            }
            UiAction::NextTrainee => f.lobby.next_trainee(&f.seats),
            UiAction::Checkup => {
                if screen == Screen::Fitness {
                    let seat = f.checkup.seat;
                    let list = todays(&f.checkup, &f.seats);
                    f.checkup.begin(seat, list);
                }
                match f.checkup.next() {
                    Some(d) => {
                        let seat = f.checkup.seat;
                        train(&mut f, d, vec![seat]);
                    }
                    None => f.go(Screen::Fitness),
                }
            }
            UiAction::SetOption(k) => f.lobby.option = f.lobby.activity.spec().option(k),
            UiAction::SetPlayers(n) => {
                // Nunca menos que la gente que hay: `fit` sube el total si hace falta.
                f.lobby.players = n;
                f.fit();
            }
            UiAction::SeatAvatar(i, id) => {
                if let Some(a) = f.library.avatars.iter().find(|a| a.id == id).cloned() {
                    f.seats.wear(i, a);
                }
                f.modal.0 = None;
            }
            UiAction::EditFor(i) => {
                *f.studio = Studio { draft: fresh(&f.seats.0[i].spec), seat: Some(i), ..default() };
                f.go(Screen::Studio);
            }
            UiAction::SetDifficulty(d) => {
                f.lobby.difficulty = d;
                f.prefs.champion = false;
            }
            UiAction::SetDaytime(d) => f.lobby.daytime = d,
            UiAction::SetChampion(on) => {
                f.prefs.champion = on;
                f.seat_champion();
            }
            UiAction::Start => start(&mut f),
            UiAction::NextNetwork => {
                f.net.selected = (f.net.selected + 1) % f.net.ips.len().max(1);
            }
            UiAction::SetSecure(on) => f.net.secure = on,
            UiAction::Page(d) => {
                let n = if screen.in_game() { crate::play::results::pages(&f.game) } else { screens::pages(screen, &f.seats) } as i32;
                f.prefs.page = (f.prefs.page as i32 + d as i32).rem_euclid(n) as usize;
            }
            UiAction::Tab(k) => f.prefs.tab = k.min(people::TABS.len() as u8 - 1),
            UiAction::ShowSport(s) => (f.prefs.sport, f.prefs.activity) = (Some(s), 0),
            UiAction::ShowActivity(k) => f.prefs.activity = k,
            UiAction::Challenge if screen.in_game() => {
                let Some(arena) = f.game.gains.iter().find_map(|g| g.dare) else { continue };
                f.lobby.choose(arena);
                f.prefs.champion = true;
                f.seat_champion();
                start(&mut f);
            }
            UiAction::Challenge => {}
            UiAction::TryGesture(k) => f.prefs.gesture = k,
            UiAction::SetQuality(q) => f.settings.quality = q,
            UiAction::Sensitivity(i, by) => {
                let id = f.seats.0[i].spec.id.clone();
                f.settings.tune(&id, by);
            }
            UiAction::Help(i) => {
                let id = f.seats.0[i].spec.id.clone();
                f.settings.help(&id);
            }
            UiAction::StudioPick(id) => {
                if let Some(a) = f.library.avatars.iter().find(|a| a.id == id).cloned() {
                    f.studio.draft = a;
                    f.studio.naming = false;
                }
            }
            UiAction::StudioStep(field, d) => f.studio.draft.step(field, d),
            UiAction::StudioSet(field, v) => f.studio.draft.set(field, v),
            UiAction::StudioRandom => {
                let (id, name) = (f.studio.draft.id.clone(), f.studio.draft.name.clone());
                f.studio.draft = AvatarSpec { id, name, ..AvatarSpec::random(&mut rand::rng()) };
            }
            UiAction::StudioNew => {
                f.studio.draft = fresh(&AvatarSpec { name: "Nuevo".into(), ..AvatarSpec::random(&mut rand::rng()) });
                f.studio.naming = true;
            }
            UiAction::StudioName => f.studio.naming = !f.studio.naming,
            UiAction::StudioSave => {
                f.studio.naming = false;
                f.studio.draft.sanitize();
                let a = f.studio.draft.clone();
                if f.library.upsert(a.clone()) {
                    // Quien ya lo llevaba puesto estrena los cambios.
                    f.seats.0.iter_mut().filter(|s| s.spec.id == a.id).for_each(|s| s.spec = a.clone());
                    f.studio.message = "¡Guardado!";
                    if let Some(i) = f.studio.seat {
                        f.seats.wear(i, a);
                        f.go(Screen::Avatars);
                    }
                } else {
                    f.studio.message = "No caben más avatares: borra alguno";
                }
            }
            UiAction::StudioDelete => {
                let id = f.studio.draft.id.clone();
                if f.library.avatars.len() > 1 && !id.starts_with("pre-") {
                    f.library.avatars.retain(|a| a.id != id);
                    f.studio.draft = f.library.avatars[0].clone();
                    f.studio.message = "Avatar borrado";
                }
            }
            UiAction::SetFullscreen(on) => f.settings.fullscreen = on,
            UiAction::Quit => {
                info!("Se cierra el juego desde su botón");
                f.exit.write(AppExit::Success);
            }
            UiAction::CycleVolume => f.settings.sound = f.settings.sound.next(),
            UiAction::ExitToMenu => {
                let to = if f.checkup.active() || f.checkup.result.is_some() { Screen::Fitness } else if f.lobby.drill.is_some() { Screen::Training } else { Screen::Sports };
                f.go(to);
            }
            a @ (UiAction::Again | UiAction::Lesson) if screen.in_game() => {
                f.game.again = a == UiAction::Again;
                f.game.lesson = a == UiAction::Lesson;
                f.game.relay.restart();
                f.go(Screen::Match);
            }
            UiAction::Again | UiAction::Lesson => {}
            // Los atienden la música y el tutorial.
            UiAction::PickMusicFolder | UiAction::TypeMusicFolder | UiAction::RescanMusic | UiAction::ForgetMusic | UiAction::MusicVolume(_) | UiAction::SfxVolume(_) => {}
            UiAction::Begin => {}
        }
    }
}

/// Empieza el torneo o, desde los resultados, pasa a lo siguiente: otra prueba o la ceremonia.
fn tour_go(f: &mut Flow) {
    let people = f.seats.humans();
    if !f.screen.get().in_game() {
        f.seats.compact();
        f.tour.fit(people);
        let sky = f.lobby.daytime;
        f.tour.begin(sky);
        return tour_stop(f);
    }
    let Some(stage) = f.game.tour.clone().filter(|_| f.tour.on && f.game.phase == crate::play::Phase::Results) else { return };
    if stage.gala {
        f.go(Screen::Tour);
    } else if stage.next.is_some() {
        // Puede haber llegado alguien a media tarde.
        f.tour.at += 1;
        f.tour.fit(people);
        tour_stop(f);
    } else {
        let order = stage.leaders();
        f.game.tour = Some(tour::Stage { gala: true, ..stage });
        f.game.hail = crate::play::hail::Hail::of(order);
        f.prefs.page = 0;
    }
}

/// La prueba que toca.
fn tour_stop(f: &mut Flow) {
    let id = f.tour.stops[f.tour.at];
    f.lobby.choose(id);
    f.lobby.option = tour::option(id);
    f.lobby.daytime = f.tour.daytime();
    f.lobby.players = f.tour.players;
    f.prefs.champion = false;
    start(f);
}

/// Copia de un avatar con identidad nueva.
fn fresh(base: &AvatarSpec) -> AvatarSpec {
    AvatarSpec { id: format!("pc-{:08x}", rand::random::<u32>()), ..base.clone() }
}

fn pick(f: &mut Flow, id: ActivityId) {
    if !id.spec().ready {
        f.modal.0 = Some(Overlay::Soon);
        return;
    }
    f.lobby.choose(id);
    f.fit();
    f.go(Screen::Setup);
}

/// Los tres retos que le tocan hoy a quien hace el test.
pub fn todays(c: &Checkup, seats: &Seats) -> Vec<Drill> {
    let ready: Vec<Drill> = Drill::ALL.into_iter().filter(|d| d.info().ready).collect();
    checkup::trials(&seats.0[c.seat].spec.id, checkup::today(), c.round, &ready)
}

/// Empieza un reto. `who` son los asientos de quienes lo hacen; el resto de la gente mira.
fn train(f: &mut Flow, d: Drill, who: Vec<usize>) {
    // Al ajustar la mesa la gente se junta en los primeros sitios: cada uno se busca por su orden.
    let order: Vec<usize> = (0..MAX_PLAYERS).filter(|i| f.seats.human(*i)).collect();
    let place = |i: usize| order.iter().position(|k| *k == i);
    let queue: Vec<usize> = who.into_iter().filter_map(place).collect();
    if let Some(i) = f.lobby.solo {
        f.lobby.solo = place(i);
    }
    f.checkup.seat = place(f.checkup.seat).unwrap_or(0);
    f.lobby.choose(d.info().activity);
    f.lobby.drill = Some(d);
    start(f);
    f.game.relay = Relay::new(if queue.is_empty() { vec![0] } else { queue });
}

fn start(f: &mut Flow) {
    f.fit();
    *f.session = Session::start(&f.lobby, &f.seats);
    // En los retos de entrenamiento se mide a todos igual.
    if f.lobby.drill.is_none() { f.session.help(&f.settings) }
    let mut game = Match::new(f.lobby.activity, f.lobby.option);
    game.drill = f.lobby.drill;
    if champion_on(&f.lobby, &f.seats, &f.progress, &f.prefs) {
        game.champion = f.session.crown(f.lobby.sport);
    }
    *f.game = game;
    f.go(Screen::Match);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        let library = AvatarLibrary::default();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .init_state::<Screen>()
            .insert_resource(Seats::new(&library))
            .insert_resource(library)
            .init_resource::<Lobby>()
            .init_resource::<Session>()
            .init_resource::<Modal>()
            .init_resource::<NetInfo>()
            .init_resource::<UiPrefs>()
            .init_resource::<Studio>()
            .init_resource::<nav::Focus>()
            .init_resource::<Match>()
            .init_resource::<Settings>()
            .init_resource::<Progress>()
            .init_resource::<Checkup>()
            .init_resource::<Tour>()
            .add_message::<Activate>()
            .add_systems(Update, flow);
        app
    }

    fn go(app: &mut App, a: UiAction, expected: Screen) {
        app.world_mut().write_message(Activate(a.clone()));
        app.update();
        app.update();
        assert_eq!(*app.world().resource::<State<Screen>>().get(), expected, "{a:?}");
    }

    /// Recorre el flujo completo portada → sala → menú → partida, y vuelta.
    #[test]
    fn menu_flow_reaches_the_game() {
        let mut app = app();
        let app = &mut app;
        go(app, UiAction::Default, Screen::Room);
        go(app, UiAction::Default, Screen::Avatars);
        go(app, UiAction::Goto(Screen::Options), Screen::Options);
        go(app, UiAction::Goto(Screen::Studio), Screen::Studio);
        go(app, UiAction::Back, Screen::Options);
        go(app, UiAction::EditFor(0), Screen::Studio);
        go(app, UiAction::StudioSave, Screen::Avatars);
        go(app, UiAction::Default, Screen::Sports);
        go(app, UiAction::Default, Screen::Sports); // solo enfoca
        go(app, UiAction::PickSport(Sport::Bowling), Screen::Activities);
        go(app, UiAction::PickActivity(ActivityId::TenFrames), Screen::Setup);
        go(app, UiAction::SetPlayers(3), Screen::Setup);
        go(app, UiAction::Back, Screen::Activities);
        go(app, UiAction::PickActivity(ActivityId::TenFrames), Screen::Setup);
        go(app, UiAction::Default, Screen::Match);
        go(app, UiAction::Back, Screen::Match); // pausa
        go(app, UiAction::Open(Overlay::Qr), Screen::Match);
        go(app, UiAction::CloseOverlay, Screen::Match);
        assert_eq!(app.world().resource::<Modal>().0, Some(Overlay::Pause), "vuelve a la pausa");
        go(app, UiAction::Again, Screen::Match);
        assert!(app.world().resource::<Match>().again && app.world().resource::<Modal>().is_none());
        go(app, UiAction::Lesson, Screen::Match);
        assert!(!app.world().resource::<Match>().again);
        go(app, UiAction::ExitToMenu, Screen::Sports);
        assert_eq!(app.world().resource::<Session>().len(), 3);
        assert_eq!(app.world().resource::<AvatarLibrary>().avatars.len(), 17);
        for s in [Screen::Records, Screen::Profile, Screen::Training, Screen::Tour, Screen::Options] {
            go(app, UiAction::Goto(s), s);
            go(app, UiAction::Back, Screen::Sports);
        }
        go(app, UiAction::Goto(Screen::PadTest), Screen::PadTest);
        go(app, UiAction::Back, Screen::Options);
    }

    /// El torneo, de la pantalla al final: cada prueba suma y la última lleva a la ceremonia.
    #[test]
    fn the_tour_goes_from_stop_to_stop_until_the_gala() {
        let mut app = app();
        let app = &mut app;
        app.world_mut().resource_mut::<Lobby>().daytime = Daytime::Sunset;
        go(app, UiAction::Goto(Screen::Tour), Screen::Tour);
        app.world_mut().resource_mut::<Tour>().fit(1);
        go(app, UiAction::TourLength(3), Screen::Tour);
        for k in 0..3 {
            go(app, UiAction::TourGo, Screen::Match);
            let w = app.world_mut();
            let t = w.resource::<Tour>().clone();
            assert_eq!((t.at, t.on, w.resource::<Match>().id), (k, true, t.stops[k]));
            assert!(w.resource::<Session>().len() >= t.players);
            // A media partida no se salta nada.
            go(app, UiAction::TourGo, Screen::Match);
            assert_eq!(app.world().resource::<Tour>().at, k);
            let w = app.world_mut();
            let reports: Vec<_> = (0..w.resource::<Session>().len()).map(|i| crate::play::Report { place: i + 1, ..default() }).collect();
            w.resource_mut::<Tour>().note(&reports);
            let stage = w.resource::<Tour>().stage();
            assert_eq!(stage.next.is_none(), k == 2);
            let mut game = w.resource_mut::<Match>();
            game.finish(reports);
            game.tour = Some(stage);
        }
        go(app, UiAction::TourGo, Screen::Match);
        let stage = app.world().resource::<Match>().tour.clone().unwrap();
        assert!(stage.gala && stage.rows[0].points == 30 && stage.leaders() == [0]);
        go(app, UiAction::TourGo, Screen::Tour);
        assert!(!app.world().resource::<Tour>().on);
        assert_eq!(app.world().resource::<Lobby>().daytime, Daytime::Sunset, "la luz vuelve a la que había");
    }

    #[test]
    fn the_champion_only_plays_with_people_good_enough() {
        let mut app = app();
        app.world_mut().resource_mut::<UiPrefs>().champion = true;
        app.world_mut().resource_mut::<Lobby>().choose(ActivityId::TenFrames);
        go(&mut app, UiAction::Start, Screen::Match);
        assert_eq!(app.world().resource::<Match>().champion, None);
        let id = app.world().resource::<Seats>().0[0].spec.id.clone();
        let line = [(Sport::Bowling.def().slug.to_string(), vec![skill::RIVAL])].into();
        app.world_mut().resource_mut::<Progress>().profiles.insert(id, crate::progress::Profile { skill: line, ..default() });
        go(&mut app, UiAction::Start, Screen::Match);
        assert_eq!(app.world().resource::<Match>().champion, Some(1));
        assert_eq!(app.world().resource::<Session>().name(1), Sport::Bowling.def().champion.name);
    }

    /// Todo reto que se anuncia al acabar se puede aceptar, con una persona y con la sala llena.
    #[test]
    fn every_dare_that_is_announced_can_be_taken() {
        for from in ActivityId::ALL {
            for people in 1..=MAX_PLAYERS {
                let mut app = app();
                let w = app.world_mut();
                (1..people).for_each(|i| w.resource_mut::<Seats>().0[i].keyboard = true);
                let ids: Vec<String> = w.resource::<Seats>().0.iter().take(people).map(|s| s.spec.id.clone()).collect();
                w.resource_mut::<Lobby>().choose(from);
                go(&mut app, UiAction::Start, Screen::Match);
                // Todos con 1499 puntos: quien gana cruza el listón.
                let w = app.world_mut();
                let mut profile = crate::progress::Profile::default();
                profile.skill.insert(from.sport().def().slug.into(), vec![1499.0]);
                w.resource_mut::<Progress>().profiles.extend(ids.into_iter().map(|id| (id, profile.clone())));
                let (session, mut lobby) = (w.resource::<Session>().clone(), w.resource::<Lobby>().clone());
                lobby.difficulty = Difficulty::Hard;
                let mark = if from.spec().mark.lower { 1.0 } else { 9999.0 };
                let reports = (0..session.len()).map(|i| crate::play::Report { place: if i == 0 { 1 } else { 2 }, mark: Some(mark), ..default() }).collect();
                w.resource_mut::<Match>().finish(reports);
                let gains = w.resource_scope(|w, mut p: Mut<Progress>| crate::progress::settle(w.resource::<Match>(), &session, &lobby, people, &mut p, &mut Records::default()));
                assert!(gains[0].after >= skill::RIVAL, "{from:?}");
                let dare = gains[0].dare;
                assert_eq!(dare.is_some(), from.sport().arena(from, 0, people).is_some());
                w.resource_mut::<Match>().gains = gains;
                go(&mut app, UiAction::Challenge, Screen::Match);
                let game = app.world().resource::<Match>();
                assert_eq!(game.champion.is_some(), dare.is_some(), "{from:?} con {people}");
                if let (Some(c), Some(id)) = (game.champion, dare) {
                    let s = app.world().resource::<Session>();
                    assert!(game.id == id && s.players[c].cpu && !s.players[0].cpu && s.name(c) == id.sport().def().champion.name, "{from:?} con {people}");
                }
            }
        }
    }
}
