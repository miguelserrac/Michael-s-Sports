//! Botones que ve el anfitrión en su móvil: los mismos de la pantalla de la tele, sin
//! tener que buscarlos con flechas. Cada uno lleva la acción que ejecuta en el PC.

use super::protocol::{Button, Group, PhoneView};
use crate::avatar::AvatarLibrary;
use crate::catalog::Sport;
use crate::music::{Choice, Settings};
use crate::progress::Progress;
use crate::state::*;
use crate::tour::{LENGTHS, Tour};
use crate::training::Drill;
use crate::training::checkup::Checkup;
use crate::ui::padtest::TRIES;
use crate::ui::people::{TABS, record_pages, strongest};
use crate::ui::{UiAction, UiPrefs, champion_on, champion_open};

/// Lo que hace falta para saber qué botones hay.
pub struct Menu<'a> {
    pub screen: Screen,
    pub overlay: Option<Overlay>,
    pub lobby: &'a Lobby,
    pub seats: &'a Seats,
    pub library: &'a AvatarLibrary,
    pub prefs: &'a UiPrefs,
    pub settings: &'a Settings,
    pub progress: Option<&'a Progress>,
    pub checkup: Option<&'a Checkup>,
    pub tour: Option<&'a Tour>,
    /// Qué hay en la carpeta de música.
    pub music: String,
    /// El QR de la tele es el de los sensores.
    pub secure: bool,
}

fn group(title: impl Into<String>, buttons: Vec<Button>) -> Group {
    Group { title: title.into(), buttons }
}

fn back() -> Button {
    Button::new("back", "Volver", UiAction::Back).style("gris")
}

fn close(label: &str) -> Button {
    Button::new("close", label, UiAction::CloseOverlay).style("gris")
}

fn go(s: Screen, id: &str, label: &str) -> Button {
    Button::new(id, label, UiAction::Goto(s))
}

/// Los botones de la prueba de mando: qué gesto se busca, y volver.
pub fn tries(prefs: &UiPrefs) -> Vec<Button> {
    let list = TRIES.iter().enumerate().map(|(k, t)| Button::new(format!("try:{k}"), t.0, UiAction::TryGesture(k as u8)).style("azul").on(prefs.gesture as usize == k));
    list.chain([back()]).collect()
}

/// Nombre de cada pantalla, para quien solo mira.
pub fn screen_name(s: Screen) -> &'static str {
    match s {
        Screen::Title => "la portada",
        Screen::Room | Screen::Avatars | Screen::Setup => "la sala",
        Screen::Sports | Screen::Activities => "el menú de deportes",
        Screen::Tour => "el programa de la tarde",
        Screen::Training => "el entrenamiento",
        Screen::Fitness => "el test de forma",
        Screen::Profile => "los perfiles",
        Screen::Records => "los récords",
        Screen::Options | Screen::PadTest => "las opciones",
        Screen::Studio => "el Estudio de avatares",
        Screen::Match => "la partida",
    }
}

impl Menu<'_> {
    fn volume(&self) -> Button {
        Button::new("volume", format!("Sonido: {}", self.settings.sound.label()), UiAction::CycleVolume).style("azul")
    }

    fn music(&self) -> Button {
        Button::new("music", "Música y sonido", UiAction::Open(Overlay::Music)).style("morado")
    }

    fn qr(&self) -> Button {
        Button::new("qr", "Mostrar QR", UiAction::Open(Overlay::Qr)).style("azul")
    }

    fn leave(&self) -> Button {
        Button::new("leave", "Salir del juego", UiAction::Open(Overlay::Quit)).style("gris")
    }

    pub fn view(&self) -> PhoneView {
        let (title, text, groups) = match self.overlay {
            Some(o) => self.overlay(o),
            None => self.screen(),
        };
        let nav = self.overlay.is_none() && self.screen == Screen::Studio;
        PhoneView::Menu { title, text, groups, nav }
    }

    fn overlay(&self, o: Overlay) -> (String, String, Vec<Group>) {
        match o {
            Overlay::Qr => ("Conectar mandos".into(), "El código QR está en la tele. Con sensores hay que aceptar un aviso de certificado; a cambio se juega moviendo el móvil.".into(), vec![self.modes(), group("", vec![close("Ocultar QR")])]),
            Overlay::PickAvatar(seat) => {
                let current = &self.seats.0[seat].spec.id;
                let tabs = (0..self.seats.span().max(1)).map(|i| Button::new(format!("seat:{i}"), self.seats.label(i), UiAction::Open(Overlay::PickAvatar(i))).style("azul").on(i == seat)).collect();
                let faces = self.library.avatars.iter().map(|a| Button::new(format!("face:{}", a.id), a.name.clone(), UiAction::SeatAvatar(seat, a.id.clone())).on(a.id == *current)).collect();
                ("Elige avatar".into(), String::new(), vec![group("Para quién", tabs), group("Avatares", faces), group("", vec![close("Hecho")])])
            }
            Overlay::Pause => (
                "Pausa".into(),
                "La partida os espera.".into(),
                vec![group(
                    "",
                    vec![
                        Button::new("resume", "Seguir jugando", UiAction::CloseOverlay).style("grande"),
                        Button::new("qr", "Mandos / QR", UiAction::Open(Overlay::Qr)).style("azul"),
                        self.music(),
                        Button::new("lesson", "Ver el tutorial", UiAction::Lesson).style("verde"),
                        Button::new("again", "Empezar de nuevo", UiAction::Again).style("verde"),
                        self.volume(),
                        Button::new("quit", "Dejar la partida", UiAction::ExitToMenu).style("gris"),
                    ],
                )],
            ),
            Overlay::Music => {
                let level = |id: &str, v: f32, action: fn(i8) -> UiAction| {
                    [(-1, "−"), (1, "+")].map(|(by, t)| Button::new(format!("{id}:{by}"), t, action(by)).style("azul").off(if by < 0 { v <= 0.0 } else { v >= 1.0 })).into()
                };
                let s = self.settings;
                (
                    "Música y sonido".into(),
                    self.music.clone(),
                    vec![
                        group("Carpeta (se elige en el PC)", vec![Button::new("folder", "Seleccionar carpeta…", UiAction::PickMusicFolder), Button::new("rescan", "Volver a buscar", UiAction::RescanMusic).style("verde"), Button::new("forget", "Quitar carpeta", UiAction::ForgetMusic).style("gris")]),
                        group(format!("Volumen Música: {} %", (s.music_volume * 100.0).round()), level("music", s.music_volume, UiAction::MusicVolume)),
                        group(format!("Volumen Efectos: {} %", (s.sfx_volume * 100.0).round()), level("sfx", s.sfx_volume, UiAction::SfxVolume)),
                        group("", vec![self.volume(), close("Hecho")]),
                    ],
                )
            }
            Overlay::MusicPrompt => (
                "¿Añadimos música?".into(),
                "Puedes elegir una carpeta con tus canciones en el PC, ahora o más tarde.".into(),
                vec![group("", vec![Button::new("folder", "Seleccionar carpeta…", UiAction::PickMusicFolder).style("grande"), close("Jugar sin música")])],
            ),
            Overlay::Quit => ("¿Salir del juego?".into(), "Todo lo conseguido está guardado.".into(), vec![group("", vec![Button::new("resume", "Seguir jugando", UiAction::CloseOverlay).style("grande"), Button::new("exit", "Salir del juego", UiAction::Quit).style("gris")])]),
            Overlay::Soon => ("Próximamente".into(), "Aún estamos preparando la pista.".into(), vec![group("", vec![close("¡Vale!")])]),
        }
    }

    fn modes(&self) -> Group {
        let list = [(true, "Con sensores (HTTPS)"), (false, "Solo táctil (HTTP)")];
        group("Conexión del QR", list.map(|(on, t)| Button::new(format!("secure:{on}"), t, UiAction::SetSecure(on)).style("azul").on(self.secure == on)).into())
    }

    fn screen(&self) -> (String, String, Vec<Group>) {
        match self.screen {
            Screen::Title => (
                "¡Hola! Esto es Isla Brisa".into(),
                "Llevas el mando de los menús.".into(),
                vec![group("", vec![go(Screen::Room, "enter", "Empezar").style("grande"), Button::avatar("Mi avatar"), self.qr(), self.leave()])],
            ),
            Screen::Room => (
                "¿Quién juega hoy?".into(),
                self.seats.summary(self.seats.humans()),
                vec![group("", vec![go(Screen::Avatars, "next", "Continuar").style("grande"), Button::avatar("Mi avatar"), back()]), self.modes()],
            ),
            Screen::Avatars => (
                "Vuestros deportistas".into(),
                "Cada uno puede cambiar el suyo en su móvil.".into(),
                vec![group("", vec![go(Screen::Sports, "next", "¡A la isla!").style("grande"), Button::avatar("Mi avatar"), Button::new("faces", "Cambiar otros avatares", UiAction::Open(Overlay::PickAvatar(0))).style("morado"), go(Screen::Studio, "studio", "Estudio en la tele").style("morado"), back()])],
            ),
            Screen::Sports => {
                let list = Sport::ALL.map(|s| Button::new(format!("sport:{}", s.def().slug), s.def().title, UiAction::PickSport(s)).style("coral").soon(!s.def().activities.iter().any(|a| a.ready)));
                (
                    "¿A qué jugamos?".into(),
                    self.seats.summary(self.seats.humans()),
                    vec![
                        group("", vec![go(Screen::Tour, "tour", "Tarde en la isla").style("grande")]),
                        group("Deportes", list.into()),
                        group(
                            "Y además",
                            vec![
                                go(Screen::Training, "training", "Entrenamiento").style("verde"),
                                go(Screen::Profile, "profile", "Perfiles").style("morado"),
                                go(Screen::Records, "records", "Récords").style("oro"),
                                go(Screen::Options, "options", "Opciones").style("azul"),
                                self.qr(),
                                self.volume(),
                                back(),
                            ],
                        ),
                    ],
                )
            }
            Screen::Activities => {
                let def = self.lobby.sport.def();
                let list = def.activities.iter().map(|a| Button::new(format!("activity:{}", a.slug), a.title, UiAction::PickActivity(a.id)).style("coral").soon(!a.ready)).collect();
                (def.title.into(), def.text.into(), vec![group("Actividades", list), group("", vec![back()])])
            }
            Screen::Setup => self.setup(),
            Screen::Tour => self.tour(),
            Screen::Training => {
                let mut groups: Vec<Group> = Drill::ALL
                    .chunks(3)
                    .map(|c| group(c[0].info().activity.sport().def().title, c.iter().map(|d| Button::new(format!("drill:{}", d.info().slug), d.info().title, UiAction::PickDrill(*d)).style("verde").soon(!d.info().ready)).collect()))
                    .collect();
                let mut last = vec![go(Screen::Fitness, "fitness", "Test de forma").style("coral")];
                if self.seats.humans() > 1 {
                    let who = self.lobby.solo.filter(|i| self.seats.human(*i)).map_or("todos, por turnos".into(), |i| self.seats.0[i].spec.name.clone());
                    last.push(Button::new("trainee", format!("Entrena: {who}"), UiAction::NextTrainee).style("morado"));
                }
                last.push(back());
                groups.push(group("", last));
                ("Entrenamiento".into(), "Retos cortos, con medallas.".into(), groups)
            }
            Screen::Fitness => {
                let (done, seat) = self.checkup.map_or((false, 0), |c| (c.result.is_some(), c.seat));
                let mut list = vec![Button::new("checkup", if done { "Repetir" } else { "¡Empezar!" }, UiAction::Checkup).style("grande")];
                if self.seats.humans() > 1 {
                    list.push(Button::new("trainee", "Otra persona", UiAction::NextTrainee).style("morado"));
                }
                if done {
                    list.push(go(Screen::Profile, "profile", "Mi perfil").style("azul"));
                }
                list.push(back());
                ("Test de forma".into(), format!("Lo hace {}. Es un juego: tres retos cortos.", self.seats.0[seat].spec.name), vec![group("", list)])
            }
            Screen::Records => {
                let text = format!("Página {} de {}, en la tele.", self.prefs.page + 1, record_pages());
                ("Récords".into(), text, vec![group("", self.pages("Anterior", "Siguiente")), group("", vec![back()])])
            }
            Screen::Profile => self.profile(),
            Screen::Options => {
                let mut groups = vec![group("", vec![self.music(), self.qr(), go(Screen::PadTest, "padtest", "Prueba de mando").style("verde"), self.volume()])];
                for i in (0..MAX_PLAYERS).filter(|i| self.seats.human(*i)) {
                    let s = &self.seats.0[i].spec;
                    let v = self.settings.sensitivity(&s.id);
                    let (lo, hi) = crate::music::SENSITIVITY;
                    let b = [(-1, "−"), (1, "+")].map(|(by, t)| Button::new(format!("sense:{i}:{by}"), t, UiAction::Sensitivity(i, by)).style("azul").off(if by < 0 { v <= lo } else { v >= hi }));
                    groups.push(group(format!("Sensibilidad de {}: {} %", s.name, (v * 100.0).round()), b.into_iter().chain([self.help(i, "Con ayuda".into())]).collect()));
                }
                groups.push(group("Calidad de la imagen", Choice::ALL.map(|q| Button::new(format!("quality:{q:?}"), q.label(), UiAction::SetQuality(q)).style("azul").on(self.settings.quality == q)).into()));
                groups.push(group("Pantalla completa", [(true, "Sí"), (false, "No")].map(|(on, t)| Button::new(format!("full:{on}"), t, UiAction::SetFullscreen(on)).style("azul").on(self.settings.fullscreen == on)).into()));
                groups.push(group("", vec![go(Screen::Studio, "studio", "Estudio en la tele").style("morado"), self.leave(), back()]));
                ("Opciones".into(), "Si no nota tus golpes, sube la sensibilidad.".into(), groups)
            }
            Screen::PadTest => ("Prueba de mando".into(), "Mira la tele.".into(), vec![group("Qué gesto", tries(self.prefs))]),
            Screen::Studio => (
                "Estudio de avatares".into(),
                "Muévete con la cruceta o edita el tuyo aquí mismo.".into(),
                vec![group("", vec![Button::new("save", "Guardar", UiAction::StudioSave).style("verde"), Button::new("random", "Al azar", UiAction::StudioRandom).style("oro"), Button::avatar("Mi avatar"), back()])],
            ),
            // En partida las vistas las escriben los deportes.
            Screen::Match => ("¡A jugar!".into(), "Mira la pantalla".into(), vec![]),
        }
    }

    fn pages(&self, prev: &str, next: &str) -> Vec<Button> {
        vec![Button::new("page:prev", prev, UiAction::Page(-1)).style("azul"), Button::new("page:next", next, UiAction::Page(1)).style("azul")]
    }

    /// Los perfiles se ven en la tele; desde aquí se elige de quién, qué pestaña y qué deporte.
    fn profile(&self) -> (String, String, Vec<Group>) {
        let people: Vec<usize> = (0..MAX_PLAYERS).filter(|i| self.seats.human(*i)).collect();
        let who = &self.seats.0[people[self.prefs.page % people.len()]].spec;
        let sport = self.prefs.sport.unwrap_or_else(|| self.progress.and_then(|p| p.of(&who.id)).map_or(Sport::Bowling, strongest));
        let mut groups = vec![group("", TABS.iter().enumerate().map(|(k, t)| Button::new(format!("tab:{k}"), t.0, UiAction::Tab(k as u8)).style("azul").on(self.prefs.tab as usize == k)).collect())];
        if people.len() > 1 {
            groups.push(group("De quién", self.pages("El anterior", "El siguiente")));
        }
        if self.prefs.tab == 1 {
            let list = sport.def().activities.iter().enumerate().map(|(k, a)| Button::new(format!("show:{}", a.slug), a.title, UiAction::ShowActivity(k)).style("azul").on(self.prefs.activity == k));
            groups.push(group(format!("Insignias de {}", sport.def().title), list.collect()));
        }
        if self.prefs.tab < 2 {
            groups.push(group("Deporte", Sport::ALL.map(|s| Button::new(format!("sport:{}", s.def().slug), s.def().title, UiAction::ShowSport(s)).style("coral").on(sport == s)).into()));
        } else {
            groups.push(group("", vec![go(Screen::Fitness, "fitness", "Hacer el test").style("grande")]));
        }
        groups.push(group("", vec![back()]));
        (format!("Perfil de {}", who.name), "Mira la tele.".into(), groups)
    }

    fn help(&self, i: usize, text: String) -> Button {
        Button::new(format!("help:{i}"), text, UiAction::Help(i)).style("verde").on(self.settings.helped(&self.seats.0[i].spec.id))
    }

    /// El torneo: se toca una prueba y luego el deporte que va en ella.
    fn tour(&self) -> (String, String, Vec<Group>) {
        let fresh = Tour::default();
        let (t, people) = (self.tour.unwrap_or(&fresh), self.seats.humans());
        let (least, most) = Tour::range(people);
        let name = |k: usize| { let s = t.stops[k].spec(); let d = t.stops[k].sport().def(); if d.activities.len() > 1 { format!("{}. {}: {}", k + 1, d.title, s.title) } else { format!("{}. {}", k + 1, d.title) } };
        let mut groups = vec![
            group("", vec![Button::new("start", "¡Empezamos!", UiAction::TourGo).style("grande"), Button::new("shuffle", "Al azar", UiAction::TourShuffle).style("oro")]),
            group("Pruebas", LENGTHS.map(|n| Button::new(format!("length:{n}"), n.to_string(), UiAction::TourLength(n)).style("azul").on(t.stops.len() == n)).into()),
            group("El programa: toca una para cambiarla", (0..t.stops.len()).map(|k| Button::new(format!("slot:{k}"), name(k), UiAction::TourSlot(k)).style("verde").on(k == t.cursor)).collect()),
            group(format!("Deporte de la prueba {}", t.cursor + 1), Sport::ALL.map(|s| Button::new(format!("sport:{}", s.def().slug), s.def().title, UiAction::TourSport(s)).style("coral").on(t.stops.get(t.cursor).is_some_and(|a| a.sport() == s)).off(t.offers(s, people).is_empty())).into()),
            group("Participantes", (2..=most).map(|n| Button::new(format!("players:{n}"), n.to_string(), UiAction::TourPlayers(n)).style("azul").on(n == t.players).off(n < least)).collect()),
        ];
        if t.players > people {
            groups.push(group("Nivel de la CPU", Difficulty::ALL.map(|d| Button::new(format!("level:{d:?}"), d.label(), UiAction::SetDifficulty(d)).style("azul").on(d == self.lobby.difficulty)).into()));
        }
        groups.push(group("", vec![self.qr(), back()]));
        ("Tarde en la isla".into(), format!("{}. Unos {} minutos.", self.seats.summary(t.players.max(people)), t.minutes()), groups)
    }

    fn setup(&self) -> (String, String, Vec<Group>) {
        let l = self.lobby;
        let spec = l.activity.spec();
        let (least, most) = l.range(self.seats);
        let mut groups = vec![group("", vec![Button::new("start", "¡A jugar!", UiAction::Start).style("grande")])];
        if least < most {
            groups.push(group("Participantes", (1..=most).map(|n| Button::new(format!("players:{n}"), n.to_string(), UiAction::SetPlayers(n)).style("azul").on(n == l.players).off(n < least)).collect()));
        }
        if !spec.options.list.is_empty() {
            groups.push(group(spec.options.title, spec.options.list.iter().enumerate().map(|(k, t)| Button::new(format!("option:{k}"), *t, UiAction::SetOption(k)).style("azul").on(k == l.option)).collect()));
        }
        let open = self.progress.is_some_and(|p| champion_open(l, self.seats, p));
        let cpu = l.players > l.people(self.seats);
        if cpu || open {
            let on = self.progress.is_some_and(|p| champion_on(l, self.seats, p, self.prefs));
            let mut levels: Vec<_> = Difficulty::ALL.map(|d| Button::new(format!("level:{d:?}"), d.label(), UiAction::SetDifficulty(d)).style("azul").on(cpu && d == l.difficulty && !on).off(!cpu)).into();
            if open {
                levels.push(Button::new("champion", l.sport.def().champion.name, UiAction::SetChampion(!on)).style("oro").on(on));
            }
            groups.push(group("Nivel de la CPU", levels));
        }
        // Más margen y mejor puntería para los pequeños: se pone y se quita antes de cada partida.
        groups.push(group("Juegan con ayuda", (0..l.players).filter(|i| self.seats.human(*i)).map(|i| self.help(i, self.seats.0[i].spec.name.clone())).collect()));
        groups.push(group("Momento del día", Daytime::ALL.map(|t| Button::new(format!("time:{t:?}"), t.label(), UiAction::SetDaytime(t)).style("azul").on(t == l.daytime)).into()));
        groups.push(group("", vec![Button::avatar("Cambiar avatar"), self.qr(), back()]));
        let ready = self.seats.0.iter().filter(|s| s.online() && s.ready).count();
        let mut text = self.seats.summary(l.players);
        if self.seats.online() > 1 {
            text += &format!(" · {ready} {}", if ready == 1 { "listo" } else { "listos" });
        }
        (spec.title.into(), text, groups)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::ActivityId;

    fn view(screen: Screen, overlay: Option<Overlay>, lobby: &Lobby, seats: &Seats) -> PhoneView {
        let library = AvatarLibrary::default();
        Menu { screen, overlay, lobby, seats, library: &library, prefs: &UiPrefs::default(), settings: &Settings::default(), progress: None, checkup: None, tour: Some(&{ let mut t = Tour::default(); t.fit(seats.humans()); t }), music: String::new(), secure: false }.view()
    }

    fn ids(screen: Screen, overlay: Option<Overlay>, lobby: &Lobby) -> Vec<String> {
        let seats = Seats::new(&AvatarLibrary::default());
        let v = view(screen, overlay, lobby, &seats);
        let list: Vec<_> = v.buttons().iter().map(|b| b.id.clone()).collect();
        let mut unique = list.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), list.len(), "identificadores repetidos en {screen:?} {overlay:?}");
        list
    }

    fn has(list: &[String], wanted: &[&str]) {
        for w in wanted {
            assert!(list.iter().any(|b| b == w), "falta {w} en {list:?}");
        }
    }

    #[test]
    fn every_screen_offers_its_own_buttons() {
        let l = Lobby { players: 2, ..Default::default() };
        has(&ids(Screen::Title, None, &l), &["enter", "avatar", "qr"]);
        has(&ids(Screen::Room, None, &l), &["next", "back", "secure:true", "secure:false"]);
        has(&ids(Screen::Avatars, None, &l), &["next", "avatar", "faces", "studio", "back"]);
        let menu = ids(Screen::Sports, None, &l);
        assert_eq!(menu.iter().filter(|b| b.starts_with("sport:")).count(), 15);
        let tour = ids(Screen::Tour, None, &l);
        has(&tour, &["start", "shuffle", "length:7", "slot:2", "sport:golf", "players:8", "level:Hard", "back"]);
        has(&menu, &["tour", "training", "profile", "records", "options", "qr", "back"]);
        has(&ids(Screen::Activities, None, &l), &["activity:bolos-10", "activity:bolos-100", "activity:bolos-obstaculos", "back"]);
        has(&ids(Screen::Setup, None, &l), &["start", "players:1", "players:8", "level:Easy", "time:Night", "avatar", "back"]);
        let tennis = Lobby { sport: Sport::Tennis, activity: ActivityId::Tennis, players: 4, ..Default::default() };
        let t = ids(Screen::Setup, None, &tennis);
        has(&t, &["option:0", "option:2", "level:Hard"]);
        assert!(!t.iter().any(|b| b.starts_with("players:")), "en dobles son siempre cuatro");
        assert_eq!(ids(Screen::Training, None, &l).len(), 17);
        has(&ids(Screen::Fitness, None, &l), &["checkup", "back"]);
        has(&ids(Screen::Options, None, &l), &["music", "padtest", "sense:0:1", "sense:0:-1", "quality:Auto", "quality:High", "full:true", "leave", "studio", "back"]);
        has(&ids(Screen::Profile, None, &l), &["tab:0", "tab:2", "sport:golf", "back"]);
        has(&ids(Screen::Records, None, &l), &["page:prev", "page:next"]);
        has(&ids(Screen::PadTest, None, &l), &["try:0", "try:2", "back"]);
        for s in [Screen::Records, Screen::Profile, Screen::Studio] {
            has(&ids(s, None, &l), &["back"]);
        }
        has(&ids(Screen::Match, Some(Overlay::Pause), &l), &["resume", "qr", "music", "lesson", "again", "volume", "quit"]);
        has(&ids(Screen::Options, Some(Overlay::Music), &l), &["folder", "rescan", "forget", "music:1", "music:-1", "sfx:1", "sfx:-1", "close"]);
        has(&ids(Screen::Title, Some(Overlay::Quit), &l), &["resume", "exit"]);
        has(&ids(Screen::Title, Some(Overlay::MusicPrompt), &l), &["folder", "close"]);
        ids(Screen::Avatars, Some(Overlay::PickAvatar(0)), &l);
        has(&ids(Screen::Room, Some(Overlay::Qr), &l), &["secure:false", "secure:true", "close"]);
    }

    /// Con tres móviles no se puede elegir una partida de dos, y el resumen lo cuenta.
    #[test]
    fn totals_below_the_phones_are_switched_off() {
        let mut seats = Seats::new(&AvatarLibrary::default());
        (0..3).for_each(|i| { seats.join(i, &format!("t{i}")); });
        let lobby = Lobby { players: 5, ..Default::default() };
        let v = view(Screen::Setup, None, &lobby, &seats);
        let off = |n: usize| v.buttons().iter().find(|b| b.id == format!("players:{n}")).unwrap().off;
        assert_eq!([1, 2, 3, 8].map(off), [true, true, false, false]);
        let PhoneView::Menu { text, .. } = v else { panic!() };
        assert!(text.starts_with("3 móviles + 2 CPU = 5 jugadores"), "{text}");
    }
}
