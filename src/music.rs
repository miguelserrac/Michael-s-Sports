//! Banda sonora de una carpeta de cada cual. El juego no trae ninguna canción: busca en esa
//! carpeta archivos que empiecen por un número de tres cifras («005 - Lo que sea.mp3») y, según
//! la pantalla, pone el que toca. Sin carpeta, sin alguna pista o sin tarjeta de sonido no pasa
//! nada: hay silencio y los efectos de `audio.rs` siguen igual.
//!
//! Los archivos se leen aquí con `std::fs`, en un hilo aparte: el `AssetServer` de Bevy solo sabe
//! mirar en su propia carpeta.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::audio::{AddAudioSource, Volume as Gain};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use crossbeam_channel::{Receiver, Sender, unbounded};
use serde::{Deserialize, Serialize};

use crate::audio::Volume;
use crate::deck::{FADE, Remote, Track};
use crate::input::Typing;
use crate::catalog::Sport;
use crate::play::{Match, Phase};
use crate::state::*;
use crate::ui::{Activate, UiAction};

/// Límites del escaneo, por si alguien elige el disco entero.
const DEPTH: usize = 6;
const MAX_FILES: usize = 20_000;
const FORMATS: [&str; 4] = ["mp3", "ogg", "wav", "flac"];

/// Menor y mayor sensibilidad de los gestos.
pub const SENSITIVITY: (f32, f32) = (0.4, 2.5);

pub use crate::island::quality::Choice;

/// Ajustes, en `settings.json`.
#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Carpeta elegida. Vacía: no se quiere música, aunque haya una carpeta `music` a mano.
    pub music_folder: Option<String>,
    /// Ya se ha preguntado la primera vez.
    pub music_prompt_shown: bool,
    pub music_volume: f32,
    pub sfx_volume: f32,
    /// El botón de la esquina, que vale para todo.
    pub sound: Volume,
    /// Sensibilidad de los gestos de cada avatar: 1 es lo normal.
    pub sensitivity: BTreeMap<String, f32>,
    /// Avatares que juegan con ayuda.
    pub help: BTreeSet<String>,
    /// Calidad de los gráficos.
    pub quality: Choice,
    /// En «Automática», el escalón al que se llegó la última vez: a pantalla entera y dividida.
    pub rungs: Option<[u8; 2]>,
    /// A pantalla completa.
    pub fullscreen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { music_folder: None, music_prompt_shown: false, music_volume: 0.65, sfx_volume: 0.85, sound: Volume::High, sensitivity: BTreeMap::new(), help: BTreeSet::new(), quality: default(), rungs: None, fullscreen: false }
    }
}

impl Settings {
    /// Lee `settings.json`, también el de versiones anteriores, que solo guardaba el volumen.
    pub fn parse(text: &str) -> Result<Self, serde_json::Error> {
        let mut s = match serde_json::from_str::<Volume>(text) {
            Ok(sound) => Settings { sound, ..default() },
            Err(_) => serde_json::from_str::<Settings>(text)?,
        };
        let d = Settings::default();
        let clean = |v: f32, or: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { or };
        (s.music_volume, s.sfx_volume) = (clean(s.music_volume, d.music_volume), clean(s.sfx_volume, d.sfx_volume));
        s.sensitivity.values_mut().for_each(|v| *v = if v.is_finite() { v.clamp(SENSITIVITY.0, SENSITIVITY.1) } else { 1.0 });
        Ok(s)
    }

    /// Sensibilidad de los gestos de quien lleva este avatar.
    pub fn sensitivity(&self, id: &str) -> f32 {
        self.sensitivity.get(id).copied().unwrap_or(1.0)
    }

    /// Un paso más o menos sensible.
    pub fn tune(&mut self, id: &str, by: i8) {
        let v = ((self.sensitivity(id) * 10.0).round() + by as f32) / 10.0;
        self.sensitivity.insert(id.into(), v.clamp(SENSITIVITY.0, SENSITIVITY.1));
    }

    /// ¿Juega con ayuda quien lleva este avatar?
    pub fn helped(&self, id: &str) -> bool {
        self.help.contains(id)
    }

    /// Pone o quita la ayuda.
    pub fn help(&mut self, id: &str) {
        if !self.help.remove(id) {
            self.help.insert(id.into());
        }
    }

    pub fn music_gain(&self) -> f32 {
        self.sound.gain() * self.music_volume
    }

    pub fn sfx_gain(&self) -> f32 {
        self.sound.gain() * self.sfx_volume
    }

    /// Carpeta que se usa: la elegida o, si no se ha tocado nada, la que haya junto al ejecutable.
    fn folder(&self, home: Option<&Path>) -> Option<PathBuf> {
        match &self.music_folder {
            Some(f) if f.trim().is_empty() => None,
            Some(f) => Some(PathBuf::from(f)),
            None => home.map(|h| h.join("music")).filter(|p| p.is_dir()),
        }
    }
}

/// Un paso de los botones «−» y «+».
pub fn step(volume: f32, by: i8) -> f32 {
    ((volume * 20.0).round() + 2.0 * by as f32).clamp(0.0, 20.0) / 20.0
}

// ---------------------------------------------------------------- Qué suena en cada momento

/// Momentos del juego con música propia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Title,
    /// Sala y avatares.
    Room,
    Menu,
    Training,
    Records,
    Tutorial,
    Sport(Sport),
    Won,
    /// No ha ganado ninguna persona.
    Lost,
}

impl Cue {
    /// Números que valen, de mejor a peor: suena el primero que esté en la carpeta.
    pub fn songs(self) -> Vec<u16> {
        match self {
            Cue::Title => vec![1],
            Cue::Room => vec![2, 3, 1],
            Cue::Menu => vec![3, 2, 1],
            Cue::Training => vec![4, 3],
            Cue::Records => vec![5, 3],
            Cue::Tutorial => vec![6, 3],
            Cue::Won => vec![7],
            Cue::Lost => vec![8, 7],
            // 011 bolos, 012 tenis… hasta 025; la 010 vale para cualquier deporte.
            Cue::Sport(s) => vec![11 + s as u16, 10],
        }
    }

    /// Los temas de fondo se repiten; las fanfarrias suenan una vez.
    pub fn looped(number: u16) -> bool {
        !matches!(number, 7 | 8)
    }
}

/// Qué toca ahora mismo.
fn cue(screen: Screen, game: &Match, session: &Session) -> Cue {
    match screen {
        Screen::Title => Cue::Title,
        Screen::Room | Screen::Avatars | Screen::Studio => Cue::Room,
        Screen::Sports | Screen::Tour | Screen::Activities | Screen::Setup | Screen::Options | Screen::PadTest => Cue::Menu,
        Screen::Training | Screen::Fitness => Cue::Training,
        Screen::Records | Screen::Profile => Cue::Records,
        Screen::Match => match game.phase {
            Phase::Tutorial => Cue::Tutorial,
            Phase::Center | Phase::Countdown | Phase::Play => Cue::Sport(game.id.sport()),
            Phase::Results => {
                let won = game.reports.iter().zip(&session.players).any(|(r, p)| r.place == 1 && !p.cpu);
                if won { Cue::Won } else { Cue::Lost }
            }
        },
    }
}

// ---------------------------------------------------------------- Escaneo

/// Canciones de una carpeta, por número.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Index {
    songs: BTreeMap<u16, Vec<PathBuf>>,
}

/// Número de tres cifras con el que empieza un nombre, si lo hay.
fn prefix(name: &str) -> Option<u16> {
    let name = name.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    let digits: String = name.chars().take_while(char::is_ascii_digit).collect();
    if digits.len() == 3 { digits.parse().ok().filter(|n| (1..=999).contains(n)) } else { None }
}

impl Index {
    fn add(&mut self, path: PathBuf) {
        let format = path.extension().map(|e| e.to_string_lossy().to_lowercase());
        if !format.is_some_and(|f| FORMATS.contains(&f.as_str())) {
            return;
        }
        let name = path.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        if let Some(n) = prefix(&name) {
            self.songs.entry(n).or_default().push(path);
        }
    }

    pub fn len(&self) -> usize {
        self.songs.values().map(Vec::len).sum()
    }

    /// Las pistas disponibles para un momento, la mejor primero.
    fn find(&self, songs: &[u16]) -> impl Iterator<Item = (u16, &Path)> {
        songs.iter().filter_map(|n| self.songs.get(n)?.first().map(|p| (*n, p.as_path())))
    }
}

/// Recorre la carpeta y sus subcarpetas. Lo que no se pueda leer se salta.
fn scan(folder: &Path) -> Index {
    let mut index = Index::default();
    let mut pending = vec![(folder.to_path_buf(), 0)];
    let mut seen = 0;
    while let Some((dir, depth)) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            seen += 1;
            if seen > MAX_FILES {
                return index;
            }
            match e.file_type() {
                Ok(t) if t.is_dir() && depth < DEPTH => pending.push((e.path(), depth + 1)),
                Ok(t) if !t.is_dir() => index.add(e.path()),
                _ => {}
            }
        }
    }
    // Siempre en el mismo orden, venga como venga del disco.
    index.songs.values_mut().for_each(|v| v.sort());
    index
}

/// Lee una canción y comprueba que se entiende. Una dañada no puede tirar el juego.
fn read(path: &Path) -> Option<Arc<[u8]>> {
    let bytes: Arc<[u8]> = std::fs::read(path).inspect_err(|e| warn!("No se puede leer {}: {e}", path.display())).ok()?.into();
    match rodio::Decoder::new(Cursor::new(bytes.clone())) {
        Ok(_) => Some(bytes),
        Err(e) => {
            warn!("{} no se puede reproducir: {e}", path.display());
            None
        }
    }
}

// ---------------------------------------------------------------- En marcha

/// Lo que devuelven los hilos que miran el disco.
enum News {
    Scanned(PathBuf, Index),
    Loaded(PathBuf, Option<Track>),
    #[cfg_attr(not(windows), allow(dead_code))]
    Picked(Option<PathBuf>),
}

/// Estado de la banda sonora, para la ventana de ajustes.
#[derive(Resource)]
pub struct Music {
    /// Junto a qué carpeta se busca `music`. `None` en las pruebas.
    home: Option<PathBuf>,
    folder: Option<PathBuf>,
    index: Index,
    scanning: bool,
    /// Ruta que se está escribiendo.
    pub typing: Option<String>,
    /// Canciones que han fallado: no se vuelven a intentar.
    broken: Vec<PathBuf>,
    /// Lo que suena o está a punto.
    wanted: Option<(u16, PathBuf)>,
    ready: Option<Track>,
    tx: Sender<News>,
    rx: Receiver<News>,
}

impl Music {
    fn new(home: Option<PathBuf>) -> Self {
        let (tx, rx) = unbounded();
        Self { home, folder: None, index: default(), scanning: false, typing: None, broken: vec![], wanted: None, ready: None, tx, rx }
    }

    /// Qué hay cargado, en una frase.
    pub fn status(&self) -> String {
        match (&self.folder, self.index.len()) {
            (None, _) => "Sin carpeta de música".into(),
            _ if self.scanning => "Buscando canciones…".into(),
            (_, 0) => "No hay canciones numeradas en esa carpeta".into(),
            (_, 1) => "1 canción cargada".into(),
            (_, n) => format!("{n} canciones cargadas"),
        }
    }

    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    fn rescan(&mut self) {
        self.index = Index::default();
        self.broken.clear();
        self.scanning = self.folder.is_some();
        if let Some(dir) = self.folder.clone() {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let index = scan(&dir);
                let _ = tx.send(News::Scanned(dir, index));
            });
        }
    }
}

/// Canción sonando, con su mando a distancia.
#[derive(Component)]
struct Playing {
    remote: Arc<Remote>,
    /// Segundos que lleva yéndose, si se va.
    leaving: Option<f32>,
}

pub struct MusicPlugin(pub Option<PathBuf>);

impl Plugin for MusicPlugin {
    fn build(&self, app: &mut App) {
        // En las pruebas no hay sonido, pero las canciones siguen existiendo.
        if app.is_plugin_added::<bevy::audio::AudioPlugin>() {
            app.add_audio_source::<Track>();
        } else {
            app.init_asset::<Track>();
        }
        app.insert_resource(Music::new(self.0.clone()))
            .init_resource::<Settings>()
            .add_systems(Startup, greet)
            .add_systems(Update, (write_path, dropped, commands, news, follow_folder, conduct, mix).chain().after(crate::ui::UiFlow));
    }
}

/// La primera vez, pregunta si se quiere añadir música.
fn greet(settings: Res<Settings>, music: Res<Music>, mut modal: ResMut<Modal>) {
    if !settings.music_prompt_shown && settings.folder(music.home.as_deref()).is_none() {
        modal.0 = Some(Overlay::MusicPrompt);
    }
}

/// Cambia de carpeta en cuanto cambian los ajustes.
fn follow_folder(settings: Res<Settings>, mut music: ResMut<Music>) {
    if settings.is_changed() {
        let folder = settings.folder(music.home.as_deref());
        if folder != music.folder {
            music.folder = folder;
            music.rescan();
        }
    }
}

fn choose(settings: &mut Settings, folder: &str) {
    settings.music_folder = Some(folder.trim().trim_matches('"').to_string());
    settings.music_prompt_shown = true;
}

/// Botones de la ventana de música.
fn commands(mut actions: MessageReader<Activate>, mut settings: ResMut<Settings>, mut music: ResMut<Music>, mut modal: ResMut<Modal>) {
    for a in actions.read() {
        match &a.0 {
            UiAction::PickMusicFolder => {
                settings.music_prompt_shown = true;
                modal.0 = Some(Overlay::Music);
                if !pick_folder(music.tx.clone()) {
                    music.typing = Some(String::new());
                }
            }
            UiAction::TypeMusicFolder => match music.typing.take() {
                Some(path) if !path.trim().is_empty() => choose(&mut settings, &path),
                Some(_) => {}
                None => music.typing = Some(String::new()),
            },
            UiAction::RescanMusic => music.rescan(),
            UiAction::ForgetMusic => choose(&mut settings, ""),
            UiAction::MusicVolume(by) => settings.music_volume = step(settings.music_volume, *by),
            UiAction::SfxVolume(by) => settings.sfx_volume = step(settings.sfx_volume, *by),
            _ => {}
        }
    }
    if modal.0 != Some(Overlay::Music) && music.typing.is_some() {
        music.typing = None;
    }
}

/// Selector de carpetas de Windows, sin parar el juego. En lo demás no hay: se escribe la ruta.
#[cfg(windows)]
fn pick_folder(tx: Sender<News>) -> bool {
    std::thread::spawn(move || {
        let dir = rfd::FileDialog::new().set_title("Elige tu carpeta de música").pick_folder();
        let _ = tx.send(News::Picked(dir));
    });
    true
}

#[cfg(not(windows))]
fn pick_folder(_: Sender<News>) -> bool {
    false
}

#[cfg(windows)]
fn clipboard() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

#[cfg(not(windows))]
fn clipboard() -> Option<String> {
    None
}

/// Escribir la ruta a mano, o pegarla con Ctrl+V.
fn write_path(mut events: MessageReader<KeyboardInput>, keys: Res<ButtonInput<KeyCode>>, mut music: ResMut<Music>, mut settings: ResMut<Settings>, mut typing: ResMut<Typing>, mut was: Local<bool>) {
    let active = music.typing.is_some();
    if *was != active {
        *was = active;
        typing.0 = active;
    }
    if !active {
        events.clear();
        return;
    }
    typing.0 = true;
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    for e in events.read().filter(|e| e.state == ButtonState::Pressed) {
        let Some(mut path) = music.typing.clone() else { break };
        match &e.logical_key {
            Key::Enter => {
                music.typing = None;
                if !path.trim().is_empty() {
                    choose(&mut settings, &path);
                }
                continue;
            }
            Key::Escape => {
                music.typing = None;
                continue;
            }
            Key::Backspace => {
                path.pop();
            }
            _ if ctrl && e.key_code == KeyCode::KeyV => path.extend(clipboard().unwrap_or_default().chars().filter(|c| !c.is_control())),
            _ if ctrl => {}
            _ => path.extend(e.text.iter().flat_map(|t| t.chars()).filter(|c| !c.is_control())),
        }
        path = path.chars().take(400).collect();
        music.typing = Some(path);
    }
}

/// Soltar una carpeta encima de la ventana también vale.
fn dropped(mut files: MessageReader<FileDragAndDrop>, mut settings: ResMut<Settings>) {
    for f in files.read() {
        if let FileDragAndDrop::DroppedFile { path_buf, .. } = f
            && path_buf.is_dir()
        {
            choose(&mut settings, &path_buf.to_string_lossy());
        }
    }
}

fn news(mut music: ResMut<Music>, mut settings: ResMut<Settings>) {
    while let Ok(n) = music.rx.try_recv() {
        match n {
            News::Scanned(dir, index) => {
                if music.folder.as_ref() == Some(&dir) {
                    info!("Carpeta de música: {} canciones en {}", index.len(), dir.display());
                    (music.index, music.scanning) = (index, false);
                }
            }
            News::Loaded(path, bytes) => {
                let current = music.wanted.as_ref().is_some_and(|w| w.1 == path);
                match bytes {
                    Some(track) if current => music.ready = Some(track),
                    Some(_) => {}
                    None => music.broken.push(path),
                }
            }
            News::Picked(Some(dir)) => choose(&mut settings, &dir.to_string_lossy()),
            News::Picked(None) => {}
        }
    }
}

/// Decide qué toca. La anterior no se calla hasta que la nueva está lista, y entonces una sale
/// mientras entra la otra.
fn conduct(
    mut commands: Commands,
    screen: Res<State<Screen>>,
    game: Res<Match>,
    session: Res<Session>,
    settings: Res<Settings>,
    mut music: ResMut<Music>,
    mut tracks: ResMut<Assets<Track>>,
    mut playing: Query<&mut Playing>,
) {
    if music.folder.is_none() && music.wanted.is_none() {
        return;
    }
    let silent = settings.music_gain() <= 0.0;
    let songs = cue(*screen.get(), &game, &session).songs();
    let next = if silent { None } else { music.index.find(&songs).find(|(_, p)| !music.broken.iter().any(|b| b == p)).map(|(n, p)| (n, p.to_path_buf())) };
    let hush = |playing: &mut Query<&mut Playing>| {
        for mut p in playing.iter_mut().filter(|p| p.leaving.is_none()) {
            p.remote.leave();
            p.leaving = Some(0.0);
        }
    };
    if next != music.wanted {
        match next.clone() {
            Some((number, path)) => {
                let tx = music.tx.clone();
                let repeat = Cue::looped(number).then_some(0.0);
                std::thread::spawn(move || {
                    let track = read(&path).map(|bytes| Track::new(bytes, 0.0, repeat));
                    let _ = tx.send(News::Loaded(path, track));
                });
            }
            None => hush(&mut playing),
        }
        (music.wanted, music.ready) = (next, None);
    }
    if music.ready.is_some()
        && let Some(track) = music.ready.take()
    {
        hush(&mut playing);
        let remote = track.remote.clone();
        commands.spawn((
            AudioPlayer(tracks.add(track)),
            PlaybackSettings::ONCE.with_volume(Gain::Linear(settings.music_gain())),
            Playing { remote, leaving: None },
        ));
    }
}

/// Volumen de los ajustes y retirada de las que ya se han ido.
fn mix(mut commands: Commands, time: Res<Time<Real>>, settings: Res<Settings>, mut playing: Query<(Entity, &mut Playing, Option<&mut AudioSink>)>) {
    for (e, mut p, sink) in &mut playing {
        if let Some(t) = &mut p.leaving {
            *t += time.delta_secs();
            // Algo más que el fundido: lo que el sistema tenga ya en su propia memoria.
            if *t > FADE + 0.25 {
                commands.entity(e).despawn();
                continue;
            }
        }
        if let Some(mut s) = sink {
            s.set_volume(Gain::Linear(settings.music_gain()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mplus-music-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Más/Aún más")).unwrap();
        d
    }

    fn found(index: &Index, cue: Cue) -> Option<String> {
        index.find(&cue.songs()).next().map(|(_, p)| p.file_name().unwrap().to_string_lossy().into_owned())
    }

    #[test]
    fn numbers_come_from_the_first_three_digits() {
        for (name, want) in [
            ("001 - Tema⧸Portada", Some(1)),
            ("006_volcan", Some(6)),
            ("  037-reglas", Some(37)),
            ("117", Some(117)),
            ("121 · última", Some(121)),
            ("48 - corto", None),
            ("2024 - un año", None),
            ("000 - nada", None),
            ("Tema 005", None),
        ] {
            assert_eq!(prefix(name), want, "{name}");
        }
    }

    #[test]
    fn a_folder_is_indexed_with_its_subfolders() {
        let dir = temp("scan");
        let files = ["001 - Portada.mp3", "010 - Deporte.OGG", "Más/011_Bolos.wav", "Más/Aún más/006 - Tutorial.flac", "048- Otra.mp3", "007 - portada.jpg", "sin número.mp3"];
        files.iter().for_each(|f| std::fs::write(dir.join(f), b"x").unwrap());
        let index = scan(&dir);
        assert_eq!(index.len(), 5);
        assert_eq!(found(&index, Cue::Title).unwrap(), files[0]);
        assert_eq!(found(&index, Cue::Sport(Sport::Bowling)).unwrap(), "011_Bolos.wav");
        assert_eq!(found(&index, Cue::Tutorial).unwrap(), "006 - Tutorial.flac");
        // Si falta la suya, la siguiente que valga; y si no hay ninguna, silencio.
        assert_eq!(found(&index, Cue::Sport(Sport::Air)).unwrap(), files[1]);
        assert_eq!(found(&index, Cue::Menu).unwrap(), files[0]);
        assert_eq!(found(&index, Cue::Won), None);
        assert_eq!(scan(&dir.join("no existe")).len(), 0);
    }

    #[test]
    fn each_sport_has_its_own_number() {
        assert_eq!(Sport::ALL.map(|s| Cue::Sport(s).songs()[0]), std::array::from_fn(|k| 11 + k as u16));
        assert!(!Cue::looped(7) && !Cue::looped(8) && Cue::looped(11));
    }

    #[test]
    fn sensitivity_moves_in_steps_and_stays_in_range() {
        let mut s = Settings::default();
        assert_eq!(s.sensitivity("ana"), 1.0);
        s.tune("ana", 1);
        assert!((s.sensitivity("ana") - 1.1).abs() < 1e-5 && s.sensitivity("leo") == 1.0);
        (0..99).for_each(|_| s.tune("ana", 1));
        assert_eq!(s.sensitivity("ana"), SENSITIVITY.1);
        assert_eq!(Settings::parse(r#"{"sensitivity":{"ana":99}}"#).unwrap().sensitivity("ana"), SENSITIVITY.1);
    }

    #[test]
    fn settings_survive_old_files_and_nonsense() {
        assert_eq!(Settings::parse("\"mute\"").unwrap(), Settings { sound: Volume::Mute, ..default() });
        assert_eq!(Settings::parse("{}").unwrap(), Settings::default());
        let s = Settings::parse(r#"{"music_folder":"D:\\Música","music_prompt_shown":true,"music_volume":7,"sfx_volume":0.5}"#).unwrap();
        assert_eq!((s.music_folder.as_deref(), s.music_volume, s.sfx_volume), (Some("D:\\Música"), 1.0, 0.5));
        assert!(Settings::parse("{").is_err());
        let d = Settings::default();
        assert_eq!((d.music_volume, d.sfx_volume), (0.65, 0.85));
        assert_eq!((step(0.65, 1), step(0.95, 1), step(0.05, -1)), (0.75, 1.0, 0.0));
    }

    /// Una carpeta `music` junto al ejecutable se usa sola, salvo que se quite o se elija otra.
    #[test]
    fn the_folder_next_to_the_game_is_found_alone() {
        let home = temp("home");
        let mut s = Settings::default();
        assert_eq!(s.folder(Some(&home)), None);
        std::fs::create_dir(home.join("music")).unwrap();
        assert_eq!(s.folder(Some(&home)), Some(home.join("music")));
        choose(&mut s, " \"C:\\Mis canciones\" ");
        assert_eq!(s.folder(Some(&home)), Some("C:\\Mis canciones".into()));
        choose(&mut s, "");
        assert_eq!(s.folder(Some(&home)), None);
    }

    fn app(settings: Settings) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::state::app::StatesPlugin))
            .init_state::<Screen>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Typing>()
            .init_resource::<Modal>()
            .init_resource::<Match>()
            .init_resource::<Session>()
            .add_message::<KeyboardInput>()
            .add_message::<FileDragAndDrop>()
            .add_message::<Activate>()
            .insert_resource(settings)
            .add_plugins(MusicPlugin(None));
        app
    }

    fn songs(app: &mut App) -> usize {
        app.world_mut().query::<&Playing>().iter(app.world()).count()
    }

    #[test]
    fn without_a_folder_everything_is_quiet() {
        let mut app = app(Settings::default());
        app.update();
        assert_eq!(app.world().resource::<Modal>().0, Some(Overlay::MusicPrompt), "la primera vez se pregunta");
        for s in [Screen::Sports, Screen::Records, Screen::Match] {
            app.world_mut().resource_mut::<NextState<Screen>>().set(s);
            (0..3).for_each(|_| app.update());
        }
        assert_eq!(songs(&mut app), 0);
        assert_eq!(app.world().resource::<Music>().status(), "Sin carpeta de música");
    }

    /// Con carpeta suena la que toca, cambia con la pantalla y una dañada se salta.
    #[test]
    fn songs_follow_the_screen() {
        let dir = temp("play");
        let wav = crate::audio::Sfx::Pop.wav();
        std::fs::write(dir.join("001 - a.wav"), &wav).unwrap();
        std::fs::write(dir.join("005 - rota.mp3"), b"esto no es una cancion").unwrap();
        std::fs::write(dir.join("003 - b.wav"), &wav).unwrap();
        let mut app = app(Settings { music_folder: Some(dir.to_string_lossy().into()), ..default() });
        let until = |app: &mut App, number: u16| {
            for _ in 0..400 {
                app.update();
                std::thread::sleep(std::time::Duration::from_millis(5));
                let m = app.world().resource::<Music>();
                if m.wanted.as_ref().map(|w| w.0) == Some(number) && !m.scanning && songs(app) == 1 {
                    return;
                }
            }
            panic!("no llega la {number}");
        };
        until(&mut app, 1);
        assert_eq!(app.world().resource::<Modal>().0, None, "con carpeta no se pregunta nada");
        assert_eq!(app.world().resource::<Music>().status(), "3 canciones cargadas");
        app.world_mut().resource_mut::<NextState<Screen>>().set(Screen::Records);
        until(&mut app, 3);
        // Al quitar la carpeta, silencio.
        choose(&mut app.world_mut().resource_mut::<Settings>(), "");
        for _ in 0..200 {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(songs(&mut app), 0);
    }
}
