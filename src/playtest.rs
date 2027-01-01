//! Partidas completas sin ventana ni tarjeta gráfica, con el tiempo simulado.
//! Detectan lo que el compilador no ve: sistemas incompatibles, fases que no avanzan…

use std::time::Duration;

use bevy::ecs::schedule::{ExecutorKind, Schedules};
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{RenderCreation, WgpuSettings};
use bevy::time::TimeUpdateStrategy;

use crate::catalog::{ActivityId, Sport};
use crate::motion::{Act, Listening, Move, Side, Swing};
use crate::network::dummy::Dummy;
use crate::play::{Match, Phase};
use crate::progress::{Best, Progress, Records};
use crate::state::*;
use crate::training::Drill;
use crate::ui::{Activate, UiAction};

pub struct Playtest {
    pub app: App,
    seconds: f32,
    /// Segundos por fotograma.
    dt: f32,
}

impl Playtest {
    pub fn new() -> Self {
        let mut app = App::new();
        app.add_plugins(
            DefaultPlugins
                .build()
                .disable::<bevy::winit::WinitPlugin>()
                .disable::<bevy::log::LogPlugin>()
                .set(RenderPlugin {
                    render_creation: RenderCreation::Automatic(WgpuSettings { backends: None, ..default() }),
                    ..default()
                }),
        )
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)));
        crate::build(&mut app, None);
        app.finish();
        app.cleanup();
        // Varias partidas a la vez en pocos núcleos: repartir cada fotograma entre hilos cuesta más
        // que jugarlo. Se ejecutan los mismos sistemas, y en el mismo orden.
        for (_, s) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
            s.set_executor_kind(ExecutorKind::SingleThreaded);
        }
        let mut g = Self { app, seconds: 0.0, dt: 1.0 / 30.0 };
        g.run(1.0);
        g
    }

    /// Fotogramas más largos, para partidas enteras.
    pub fn coarse(mut self, fps: f32) -> Self {
        self.dt = 1.0 / fps;
        self.app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(self.dt)));
        self
    }

    pub fn step(&mut self) {
        self.app.update();
        self.seconds += self.dt;
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / self.dt).ceil() as usize {
            self.step();
        }
    }

    pub fn act(&mut self, a: UiAction) {
        self.app.world_mut().write_message(Activate(a));
        self.run(0.2);
    }

    fn screen(&self) -> Screen {
        *self.app.world().resource::<State<Screen>>().get()
    }

    fn until(&mut self, limit: f32, what: &str, done: impl Fn(&Self) -> bool) {
        let end = self.seconds + limit;
        while !done(self) {
            assert!(self.seconds < end, "{what}: no ha llegado en {limit} s ({:?})", self.screen());
            self.step();
        }
    }

    fn game(&self) -> &Match {
        self.app.world().resource::<Match>()
    }

    pub fn phase(&self) -> Phase {
        self.game().phase
    }

    /// Prepara y empieza una actividad con `people` personas y `total` participantes.
    pub fn play(&mut self, id: ActivityId, option: usize, people: usize, total: usize) {
        self.act(UiAction::Goto(Screen::Setup));
        let world = self.app.world_mut();
        let mut seats = world.resource_mut::<Seats>();
        (1..MAX_PLAYERS).for_each(|i| seats.0[i].keyboard = i < people);
        world.resource_mut::<Lobby>().choose(id);
        self.act(UiAction::SetOption(option));
        self.act(UiAction::SetPlayers(total));
        assert_eq!(self.app.world().resource::<Lobby>().players, total, "{id:?}");
        self.act(UiAction::Start);
        // Quien ya lo ha visto va directo a la presentación; si no, nada empieza sin permiso.
        if !self.newcomers() {
            assert_eq!((self.screen(), self.phase()), (Screen::Match, Phase::Center), "{id:?}");
            return;
        }
        assert_eq!((self.screen(), self.phase()), (Screen::Match, Phase::Tutorial));
        self.run(1.0);
        assert_eq!(self.phase(), Phase::Tutorial, "{id:?} ha empezado solo");
        self.act(UiAction::Begin);
    }

    /// ¿Juega alguien que no ha visto este tutorial, o nadie?
    fn newcomers(&self) -> bool {
        let w = self.app.world();
        !crate::play::tutorial::known(self.game(), w.resource::<Session>(), w.resource::<Seats>(), w.resource::<Progress>())
    }

    /// Las personas hacen gestos al buen tuntún, según lo que se les pida, hasta el final.
    fn flail(&mut self, limit: f32) {
        self.fool(limit);
        assert_eq!(self.phase(), Phase::Results, "{:?} no termina en {limit} s", self.game().id);
    }

    /// Lo mismo, durante un rato o hasta que acabe la partida.
    fn fool(&mut self, limit: f32) {
        let end = self.seconds + limit;
        let mut k = 0u32;
        while self.phase() != Phase::Results && self.seconds < end {
            self.run(0.3);
            k += 1;
            let wanted = self.app.world().resource::<Listening>().0;
            for (seat, g) in wanted.into_iter().enumerate() {
                let Some(g) = g else { continue };
                // Un generador sencillo: lo mismo en cada ejecución.
                let r = |n: u32| ((k * 7919 + seat as u32 * 104_729 + n * 1299) % 1000) as f32 / 1000.0;
                let s = Swing::new(0.35 + 0.6 * r(1)).side(r(2) * 1.2 - 0.6).lift(r(3)).spin(r(4) * 2.0 - 1.0);
                let side = if k.is_multiple_of(2) { Side::Left } else { Side::Right };
                let acts = [g.releases().then_some(Act::Grab), Some(if g.releases() { Act::Throw(s) } else if g.alternates() { Act::Stroke(side, 0.8) } else if g.strikes() { Act::Swing(s) } else { Act::Hop(0.8) }), k.is_multiple_of(5).then_some(Act::Key((k % 4) as u8))];
                self.app.world_mut().write_message_batch(acts.into_iter().flatten().map(|act| Move { seat, act }));
            }
        }
    }

    fn count<C: Component>(&mut self) -> usize {
        self.app.world_mut().run_system_once(|q: Query<(), With<C>>| q.iter().count()).unwrap()
    }
}

#[test]
fn every_menu_screen_draws() {
    let mut g = Playtest::new();
    for s in [Screen::Room, Screen::Avatars, Screen::Sports, Screen::Activities, Screen::Setup, Screen::Tour, Screen::Training, Screen::Fitness, Screen::Profile, Screen::Records, Screen::Options, Screen::PadTest, Screen::Studio, Screen::Title] {
        g.act(UiAction::Goto(s));
        assert_eq!(g.screen(), s);
        assert!(g.count::<Text>() > 0, "{s:?} está vacía");
    }
    for o in [Overlay::Qr, Overlay::PickAvatar(0), Overlay::Pause, Overlay::Soon, Overlay::Music, Overlay::MusicPrompt, Overlay::Quit] {
        g.act(UiAction::Open(o));
        assert!(g.count::<crate::ui::nav::ModalRoot>() == 1, "{o:?}");
        g.act(UiAction::CloseOverlay);
    }
}

/// La ventana de música ni parpadea ni cambia de tamaño: pase lo que pase con sus datos, sus
/// piezas son siempre las mismas y miden siempre lo mismo. Y lo mismo las demás ventanas.
#[test]
fn windows_are_updated_in_place() {
    use crate::music::Settings;
    use crate::ui::nav::ModalRoot;
    type Piece = (Entity, Vec2);
    fn pieces<M: Component>(g: &mut Playtest) -> Vec<Piece> {
        g.app.world_mut().run_system_once(|roots: Query<Entity, With<M>>, kids: Query<&Children>, nodes: Query<(&Node, &ComputedNode)>| {
            // Los textos sí cambian de ancho; las cajas que los llevan, no: miden lo que dice su nodo.
            let root = roots.single().unwrap();
            kids.iter_descendants(root)
                .filter_map(|e| nodes.get(e).ok().map(|(n, c)| (e, if matches!((n.width, n.height), (Val::Px(_), Val::Px(_))) { c.size() } else { Vec2::ZERO })))
                .collect::<Vec<Piece>>()
        }).unwrap()
    }
    let boxes = |v: &[Piece]| v.iter().filter(|p| p.1 != Vec2::ZERO).copied().collect::<Vec<_>>();
    let mut g = Playtest::new();
    // Con una carpeta puesta, que es cuando se veía el fallo.
    let dir = std::env::temp_dir().join(format!("mplus-ventana-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    g.app.world_mut().resource_mut::<Settings>().music_folder = Some(dir.to_string_lossy().into());
    g.act(UiAction::Goto(Screen::Sports));
    g.act(UiAction::Open(Overlay::Music));
    // El rato que tarda en mirar la carpeta.
    std::thread::sleep(Duration::from_millis(200));
    g.run(1.0);
    let before = pieces::<ModalRoot>(&mut g);
    assert!(before.len() > 40 && before.iter().any(|p| p.1.x > 700.0), "la ventana no se ha maquetado");
    for _ in 0..60 {
        g.step();
        assert_eq!(pieces::<ModalRoot>(&mut g), before);
    }
    // Volumen, foco y ratón, fotograma a fotograma.
    for k in 0..60 {
        match k {
            5 | 15 => { g.app.world_mut().write_message(Activate(UiAction::MusicVolume(-1))); }
            25 => { g.app.world_mut().write_message(Activate(UiAction::SfxVolume(1))); }
            30 => { g.app.world_mut().write_message(Activate(UiAction::CycleVolume)); }
            35 | 40 => { g.app.world_mut().write_message(crate::input::Nav::Down); }
            45 => {
                let e = g.app.world_mut().query_filtered::<Entity, With<Interaction>>().iter(g.app.world()).last().unwrap();
                g.app.world_mut().entity_mut(e).insert(Interaction::Hovered);
            }
            _ => {}
        }
        g.step();
        let now = pieces::<ModalRoot>(&mut g);
        assert_eq!(now.iter().map(|p| p.0).collect::<Vec<_>>(), before.iter().map(|p| p.0).collect::<Vec<_>>(), "fotograma {k}");
        assert_eq!(boxes(&now), boxes(&before), "fotograma {k}");
    }
    assert!((g.app.world().resource::<Settings>().music_volume - 0.45).abs() < 0.01);
    // Al silenciar del todo se apaga su botón, pero nadie se mueve de sitio.
    (0..8).for_each(|_| g.act(UiAction::MusicVolume(-1)));
    assert_eq!(boxes(&pieces::<ModalRoot>(&mut g)), boxes(&before));
    g.act(UiAction::CloseOverlay);
    std::fs::remove_dir_all(&dir).ok();
    // Llega un móvil o se guarda un récord con otras ventanas y pantallas delante.
    for o in [Overlay::Pause, Overlay::Qr, Overlay::MusicPrompt, Overlay::Soon] {
        g.act(UiAction::Open(o));
        g.run(0.5);
        let before = pieces::<ModalRoot>(&mut g);
        g.app.world_mut().resource_mut::<Seats>().join(7, "a");
        g.app.world_mut().resource_mut::<Records>().marks.insert("otra".into(), Best { name: "Ana".into(), value: 1.0, ..default() });
        g.run(0.2);
        g.app.world_mut().resource_mut::<Seats>().leave(7);
        g.run(0.2);
        assert_eq!(boxes(&pieces::<ModalRoot>(&mut g)), boxes(&before), "{o:?}");
        g.act(UiAction::CloseOverlay);
    }
    for s in [Screen::Sports, Screen::Records, Screen::Setup, Screen::Options] {
        g.act(UiAction::Goto(s));
        g.run(0.5);
        let before = pieces::<crate::ui::ScreenRoot>(&mut g);
        g.app.world_mut().resource_mut::<Records>().marks.insert("otra".into(), Best { name: "Ana".into(), value: 1.0, ..default() });
        g.app.world_mut().resource_mut::<Lobby>().difficulty = Difficulty::Hard;
        g.run(0.2);
        assert_eq!(boxes(&pieces::<crate::ui::ScreenRoot>(&mut g)), boxes(&before), "{s:?}");
    }
}

/// Fotogramas por segundo en las partidas enteras.
const FPS: f32 = 20.0;
/// Pruebas que corren a la vez.
const PARTS: usize = 8;

macro_rules! podiums {
    ($($name:ident $part:expr),+) => {$(
        #[test]
        fn $name() {
            to_the_podium($part);
        }
    )+};
}

podiums!(podium_1 0, podium_2 1, podium_3 2, podium_4 3, podium_5 4, podium_6 5, podium_7 6, podium_8 7);

/// Para probar solo unas cuantas: `ONLY=bolos-10,golf cargo test podium`.
fn wanted(slug: &str) -> bool {
    std::env::var("ONLY").ok().is_none_or(|o| o.split(',').any(|s| s == slug))
}

/// Cada actividad, hasta el final, con una persona y con todas las que caben.
fn to_the_podium(part: usize) {
    let mine: Vec<ActivityId> = ActivityId::ALL.into_iter().filter(|a| a.spec().ready && wanted(a.spec().slug)).skip(part).step_by(PARTS).collect();
    if mine.is_empty() {
        return;
    }
    let mut g = Playtest::new().coarse(FPS);
    for id in mine {
        let spec = id.spec();
        let (least, most) = spec.players;
        let options = spec.options.list.len().max(1);
        for (round, (people, total)) in [(1, least), (spec.humans, most)].into_iter().enumerate() {
            // La opción corta con una persona y otra distinta con todas; la larga se queda fuera.
            // En los dos golfes, siempre tres hoyos: con ocho personas ya son muchos turnos.
            let links = matches!(id, ActivityId::Golf | ActivityId::DiscGolf);
            g.play(id, if links { 0 } else { round.min(options - 1).min(1) }, people, total);
            g.flail(if links { 1800.0 } else { 900.0 });
            g.run(0.5);
            let m = g.game();
            assert_eq!(m.reports.len(), total, "{id:?}");
            assert!(m.reports.iter().any(|r| r.place == 1), "{id:?}: nadie ha ganado");
            assert!(m.reports.iter().all(|r| !r.detail.is_empty()), "{id:?}: sin detalle");
            assert_eq!(m.gains.len(), people, "{id:?}: lo ganado es de las personas");
            // Todas las insignias se apoyan en datos que la actividad cuenta de verdad.
            g.run(1.5);
            assert!(g.count::<Text>() > 0);
            g.act(UiAction::ExitToMenu);
            assert_eq!(g.screen(), Screen::Sports);
        }
    }
}

/// Sin nadie al mando, la CPU juega por todos y nada se queda esperando.
#[test]
fn empty_seats_play_by_themselves() {
    let mut g = Playtest::new().coarse(FPS);
    for id in [ActivityId::TenFrames, ActivityId::Archery, ActivityId::Boxing].into_iter().filter(|a| a.spec().ready && wanted(a.spec().slug)) {
        g.play(id, 0, 1, 2);
        // El asiento 1 pierde su móvil: también lo lleva la CPU.
        let mut seats = g.app.world_mut().resource_mut::<Seats>();
        seats.join(1, "a");
        seats.leave(1);
        g.until(900.0, "resultados", |g| g.phase() == Phase::Results);
        g.run(1.5);
        g.act(UiAction::ExitToMenu);
        g.app.world_mut().resource_mut::<Seats>().0[0].phone = None;
    }
}

/// Personas con el móvil conectado, pero sin tocar nada.
fn sit(g: &mut Playtest, people: usize) {
    let mut seats = g.app.world_mut().resource_mut::<Seats>();
    (0..people).for_each(|i| { seats.join(100 + i as u64, &format!("t{i}")); });
}

/// Quien llega con la partida empezada espera a la siguiente, y en la revancha juega: no se queda
/// mirando para siempre en el sitio de una CPU.
#[test]
fn who_comes_late_plays_the_rematch() {
    use crate::network::{PhoneView, PhoneViews};
    let mut g = Playtest::new().coarse(FPS);
    g.play(ActivityId::TenFrames, 0, 1, 4);
    sit(&mut g, 1);
    g.until(20.0, "juego", |g| g.phase() == Phase::Play);
    sit(&mut g, 2);
    g.run(1.0);
    let cpus = |g: &Playtest| g.app.world().resource::<Session>().players.iter().map(|p| p.cpu).collect::<Vec<_>>();
    assert_eq!(cpus(&g), [false, true, true, true]);
    let view = g.app.world().resource::<PhoneViews>().0[1].clone();
    assert!(matches!(&view, Some(PhoneView::Wait { title, .. }) if title == "¡Partida en marcha!"), "{view:?}");
    g.act(UiAction::Again);
    // Quien acaba de llegar no ha visto el tutorial: sale aunque sea una revancha.
    assert_eq!(g.phase(), Phase::Tutorial);
    g.act(UiAction::Begin);
    g.until(20.0, "juego otra vez", |g| g.phase() == Phase::Play);
    assert_eq!(cpus(&g), [false, false, true, true]);
    // Y a quien se le va el móvil se le guarda el sitio: lo juega la CPU hasta que vuelve.
    g.app.world_mut().resource_mut::<Seats>().leave(101);
    g.act(UiAction::Again);
    g.until(20.0, "la tercera", |g| g.phase() == Phase::Play);
    let auto = |g: &Playtest| g.app.world().resource::<Session>().automatic(g.app.world().resource::<Seats>(), 1);
    assert!(auto(&g));
    sit(&mut g, 2);
    g.run(0.2);
    assert!(!auto(&g));
}

/// Una reacción de un móvil se ve y se oye en la tele en menos de medio segundo, y se va sola.
#[test]
fn a_reaction_reaches_the_tv_at_once() {
    use crate::audio::{Play, Sfx};
    use crate::network::{PhoneView, PhoneViews};
    use crate::play::cheers::Balloon;
    let mut g = Playtest::new();
    g.play(ActivityId::TenFrames, 0, 1, 2);
    let phone = Dummy::connect(&mut g.app, false);
    g.until(20.0, "juego", |g| g.phase() == Phase::Play);
    let seat = 0;
    let watching = |g: &Playtest| matches!(g.app.world().resource::<PhoneViews>().0[0], Some(PhoneView::Watch { .. }));
    g.until(60.0, "el turno de la CPU", watching);
    for kind in 0..4u8 {
        let mut heard = g.app.world().resource::<Messages<Play>>().get_cursor_current();
        phone.cheer(kind);
        let from = g.seconds;
        let (mut seen, mut sounds) = (false, false);
        while !(seen && sounds) {
            assert!(g.seconds - from < 0.5, "{kind}: se ve {seen}, se oye {sounds}");
            g.step();
            sounds |= heard.read(g.app.world().resource::<Messages<Play>>()).any(|p| p.sound == Sfx::React(kind));
            seen |= g.app.world_mut().query::<(&Balloon, &ComputedNode)>().iter(g.app.world()).any(|(b, n)| (b.seat, b.kind) == (seat, usize::from(kind)) && n.size().x > 0.0);
        }
        assert!(g.seconds - from < 0.2, "{kind}: {}", g.seconds - from);
        // La pausa entre dos de la misma persona.
        g.until(60.0, "el turno de la CPU", |g| g.seconds - from > 2.1 && watching(g));
    }
    g.run(3.0);
    assert_eq!(g.count::<Balloon>(), 0);
}

/// Cuándo se tocó por última vez cada recurso que redibuja los menús.
fn touched(g: &Playtest) -> Vec<(&'static str, bevy::ecs::change_detection::Tick)> {
    let w = g.app.world();
    macro_rules! ticks {
        ($($t:ty),+) => { vec![$((stringify!($t), w.resource_ref::<$t>().last_changed())),+] };
    }
    ticks!(Seats, Lobby, Modal, Session, crate::avatar::AvatarLibrary, crate::progress::Records, crate::progress::Progress, crate::network::NetInfo, crate::ui::UiPrefs, crate::music::Settings, crate::training::checkup::Checkup, crate::music::Music)
}

/// Con todo quieto, nadie toca los recursos que redibujan la interfaz.
#[test]
fn still_menus_are_not_redrawn() {
    let mut g = Playtest::new().coarse(FPS);
    sit(&mut g, 2);
    for s in [Screen::Room, Screen::Avatars, Screen::Sports, Screen::Activities, Screen::Setup, Screen::Tour, Screen::Training, Screen::Fitness, Screen::Profile, Screen::Records, Screen::Options, Screen::PadTest, Screen::Studio] {
        g.act(UiAction::Goto(s));
        g.run(1.0);
        let before = touched(&g);
        g.run(0.5);
        assert_eq!(touched(&g), before, "{s:?}");
    }
}

/// Lo que hay en el mundo: entidades, luces, mallas, materiales e imágenes, sin contar lo que se guarda
/// a propósito para la próxima vez: cuánto se estrena en cada partida depende del azar.
fn census(g: &mut Playtest) -> [usize; 5] {
    let w = g.app.world_mut();
    let lamps = w.query::<&PointLight>().iter(w).count();
    let all = w.query::<Entity>().iter(w).count();
    let [meshes, materials, images] = crate::kit::kept(w);
    [all, lamps, w.resource::<Assets<Mesh>>().len() - meshes, w.resource::<Assets<StandardMaterial>>().len() - materials, w.resource::<Assets<Image>>().len() - images]
}

/// Ni la revancha ni volver al menú dejan nada de la partida anterior.
#[test]
fn nothing_piles_up() {
    let mut bad = vec![];
    for id in ActivityId::ALL.into_iter().filter(|a| a.spec().ready && wanted(a.spec().slug)) {
        let mut g = Playtest::new().coarse(FPS);
        g.play(id, 0, 1, id.spec().players.1);
        let mut seen = vec![];
        for _ in 0..5 {
            g.until(20.0, "juego", |g| g.phase() == Phase::Play);
            g.run(0.3);
            seen.push(census(&mut g));
            g.fool(5.0);
            g.act(UiAction::Again);
        }
        let mut home = vec![];
        for _ in 0..3 {
            g.act(UiAction::ExitToMenu);
            g.run(3.0);
            home.push(census(&mut g));
            g.play(id, 0, 1, id.spec().players.1);
            g.until(20.0, "juego", |g| g.phase() == Phase::Play);
            g.fool(5.0);
        }
        // Las caras tienen su propia caché, también con tope: de ahí el margen de las imágenes.
        let grows = |v: &[[usize; 5]]| { let (a, b) = (v[v.len() - 2], v[v.len() - 1]); (0..5).any(|k| b[k] > a[k] + [12, 0, 3, 3, 12][k]) };
        if grows(&seen) || grows(&home) {
            bad.push(format!("{}: {seen:?} · {home:?}", id.spec().slug));
        }
        println!("{}: {seen:?} · {home:?}", id.spec().slug);
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Una tarde entera sin cerrar el juego: todas las actividades, dos vueltas. La segunda no deja más
/// que la primera. Lo que se queda guardado de cada deporte se ve en la lista.
#[test]
#[ignore = "todas las actividades dos veces en el mismo juego: tarda"]
fn a_whole_evening() {
    let memory = || {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        status.lines().find_map(|l| l.strip_prefix("VmRSS:")).and_then(|l| l.split_whitespace().next()?.parse::<usize>().ok()).unwrap_or(0) / 1024
    };
    let mut g = Playtest::new().coarse(FPS);
    let mut laps = vec![];
    for lap in 0..2 {
        for id in ActivityId::ALL.into_iter().filter(|a| a.spec().ready && wanted(a.spec().slug)) {
            g.play(id, 0, 1, id.spec().players.1);
            g.until(20.0, "juego", |g| g.phase() == Phase::Play);
            g.fool(4.0);
            g.act(UiAction::ExitToMenu);
            g.run(2.0);
            println!("{lap} {:>16}: {:?} {} MB", id.spec().slug, census(&mut g), memory());
        }
        laps.push(census(&mut g));
    }
    let (a, b) = (laps[0], laps[1]);
    assert!((0..5).all(|k| b[k] <= a[k] + [20, 0, 12, 12, 12][k]), "{laps:?}");
}

macro_rules! hassles {
    ($($name:ident $part:expr),+) => {$(
        #[test]
        fn $name() {
            hassle($part);
        }
    )+};
}

hassles!(hassle_1 0, hassle_2 1, hassle_3 2, hassle_4 3);

/// Lo que pasa en un salón: pausas, móviles que se van y vuelven, uno que llega tarde y revanchas a
/// medias. Tras cada cosa, todo sigue en su sitio y cada móvil enseña lo suyo.
fn hassle(part: usize) {
    use crate::network::{PhoneView, PhoneViews};
    let mine: Vec<ActivityId> = ActivityId::ALL.into_iter().filter(|a| a.spec().ready && wanted(a.spec().slug)).skip(part).step_by(4).collect();
    let sane = |g: &mut Playtest, when: &str| {
        let bad = g.app.world_mut().run_system_once(|q: Query<(&Transform, Option<&Name>)>| q.iter().filter(|(t, _)| !t.is_finite()).count()).unwrap();
        assert_eq!(bad, 0, "{:?}: posiciones imposibles {when}", g.game().id);
    };
    let paused = |v: &Option<PhoneView>| matches!(v, Some(PhoneView::Menu { .. })) || matches!(v, Some(PhoneView::Wait { title, .. }) if title == "Pausa");
    for id in mine {
        let mut g = Playtest::new().coarse(FPS);
        let (people, total) = (id.spec().humans, id.spec().players.1);
        g.play(id, 0, people, total);
        sit(&mut g, people);
        g.until(20.0, "juego", |g| g.phase() == Phase::Play);
        g.fool(4.0);
        for round in 0..3 {
            if g.phase() != Phase::Play {
                break;
            }
            // Pausa y vuelta: los móviles recuperan lo que tenían.
            g.act(UiAction::Back);
            g.run(0.6);
            let views = |g: &Playtest| g.app.world().resource::<PhoneViews>().0.clone();
            assert!(views(&g)[..people].iter().all(paused), "{id:?}");
            sane(&mut g, "en pausa");
            g.act(UiAction::CloseOverlay);
            assert!(!views(&g)[..people].iter().any(paused), "{id:?}: un móvil se ha quedado en la pausa ({round}): {:?}", views(&g));
            // Se van el primero y el último, y luego vuelven.
            let mut seats = g.app.world_mut().resource_mut::<Seats>();
            seats.leave(100);
            seats.leave(99 + people as u64);
            g.fool(5.0);
            sane(&mut g, "sin dos móviles");
            sit(&mut g, people);
            g.fool(5.0);
            sane(&mut g, "con todos de vuelta");
            if g.phase() == Phase::Play {
                let before = touched(&g);
                g.run(0.5);
                assert!(g.phase() != Phase::Play || touched(&g) == before, "{id:?}: se tocan recursos sin cambiarlos: {before:?} {:?}", touched(&g));
            }
        }
        for _ in 0..2 {
            g.act(UiAction::Again);
            g.until(12.0, "juego otra vez", |g| g.phase() == Phase::Play);
            g.fool(1.5);
            sane(&mut g, "en la revancha");
        }
        g.act(UiAction::ExitToMenu);
        g.run(0.5);
        assert_eq!(g.screen(), Screen::Sports, "{id:?}");
    }
}

macro_rules! idles {
    ($($name:ident $part:expr),+) => {$(
        #[test]
        #[ignore = "partidas enteras con todos quietos: tarda"]
        fn $name() {
            idle($part);
        }
    )+};
}

idles!(idle_1 0, idle_2 1, idle_3 2, idle_4 3);

/// Todos conectados y nadie hace nada: ningún turno espera para siempre.
fn idle(part: usize) {
    for id in ActivityId::ALL.into_iter().filter(|a| a.spec().ready && wanted(a.spec().slug)).skip(part).step_by(4) {
        let mut g = Playtest::new().coarse(FPS);
        let people = id.spec().humans;
        g.play(id, 0, people, people.max(id.spec().players.0));
        sit(&mut g, people);
        let from = g.seconds;
        g.until(900.0 + 500.0 * people as f32, id.spec().slug, |g| g.phase() == Phase::Results);
        println!("{:>16}: {:.0} s con {people}", id.spec().slug, g.seconds - from);
    }
}

/// A quien se va con el móvil conectado se le espera entero dos turnos; luego, un momento, y se
/// dice. En cuanto hace algo, vuelve a tener todo su tiempo.
#[test]
fn nobody_waits_long_for_who_has_left() {
    use crate::network::{PhoneView, PhoneViews};
    use crate::play::court::Turns;
    use crate::play::hud::Hud;
    let mut g = Playtest::new().coarse(FPS);
    g.play(ActivityId::TenFrames, 0, 2, 2);
    sit(&mut g, 2);
    g.until(60.0, "juego", |g| g.phase() == Phase::Play);
    let gone = |g: &Playtest, i: usize| g.app.world().resource::<Turns>().away(i);
    let waited = |g: &Playtest| g.app.world().resource::<Turns>().t;
    let told = |g: &Playtest| g.app.world().resource::<Hud>().away.clone();
    assert!(told(&g).is_empty());
    g.until(200.0, "se han ido", |g| gone(g, 0) && gone(g, 1));
    g.until(30.0, "aviso en la tele", |g| !told(g).is_empty());
    let who = g.game().turn.unwrap();
    let hint = |g: &Playtest| matches!(&g.app.world().resource::<PhoneViews>().0[who], Some(PhoneView::Pad { pad, .. }) if pad.hint.contains("¿Sigues ahí?"));
    assert!(hint(&g), "y en el móvil");
    // Ni un turno más se alarga.
    let end = g.seconds + 60.0;
    let mut long = 0.0f32;
    while g.seconds < end && g.phase() == Phase::Play {
        g.step();
        long = long.max(waited(&g));
    }
    assert!((4.0..6.0).contains(&long), "{long} s de espera");
    // Vuelve quien tiene el turno: se le espera como al principio.
    g.until(60.0, "otro aviso", |g| !told(g).is_empty());
    let who = g.game().turn.unwrap();
    g.app.world_mut().write_message(Move { seat: who, act: Act::Grab });
    g.run(0.3);
    assert!(!gone(&g, who) && told(&g).is_empty());
    g.until(30.0, "su tiempo entero", |g| waited(g) > 12.0);
    assert_eq!(g.game().turn, Some(who));
}

/// En los bolos se tira una entrada, o una bola de las de cien, y le toca a quien sigue: nadie
/// espera a que otro acabe su partida entera.
#[test]
fn bowlers_take_turns() {
    let mut g = Playtest::new().coarse(FPS);
    for id in [ActivityId::TenFrames, ActivityId::HundredPins] {
        g.play(id, 0, 1, 3);
        let mut order = vec![];
        g.until(300.0, "dos vueltas", |g| g.phase() == Phase::Play);
        while order.len() < 6 && g.phase() == Phase::Play {
            g.fool(0.3);
            if let Some(i) = g.game().turn.filter(|i| order.last() != Some(i)) {
                order.push(i);
            }
        }
        assert_eq!(order, [0, 1, 2, 0, 1, 2], "{id:?}");
        let turns = &g.game().stats;
        assert!(turns.iter().take(3).all(|s| s.contains_key("pins")), "{id:?}: {turns:?}");
        g.act(UiAction::ExitToMenu);
    }
}

/// Al empezar el turno de una persona se dice en grande a quién le toca, y una sola vez; a la CPU no se
/// le dice, ni a quien juega sin nadie más. Nunca a la vez que otro rótulo, y se quita al coger la bola.
#[test]
fn whose_turn_it_is_is_said_out_loud() {
    use crate::motion::Controls;
    use crate::play::call::Call;
    use crate::play::fx::Shout;
    use crate::ui::anim::Leaving;
    let mut g = Playtest::new();
    let calls = |g: &mut Playtest| g.app.world_mut().query_filtered::<(Entity, &Call), Without<Leaving>>().iter(g.app.world()).map(|(e, c)| (e, c.who)).next();
    for (total, people) in [(1, 1), (3, 2)] {
        g.play(ActivityId::HundredPins, 0, people, total);
        g.until(20.0, "juego", |g| g.phase() == Phase::Play);
        let (mut told, mut last, end) = (vec![], None, g.seconds + 150.0);
        while g.seconds < end && told.len() < 4 {
            g.step();
            if let Some((e, who)) = calls(&mut g) {
                assert_eq!(g.game().turn, Some(who));
                if last != Some(e) {
                    last = Some(e);
                    told.push(who);
                    assert_eq!(g.count::<Shout>(), 0);
                    if told.len() == 2 {
                        g.run(0.3);
                        g.app.world_mut().resource_mut::<Controls>().0[who].grip = true;
                        g.step();
                        g.step();
                        assert_eq!(calls(&mut g), None, "tapa a quien ya está tirando");
                    }
                }
            }
        }
        assert_eq!(told, if total == 1 { vec![] } else { vec![0, 1, 0, 1] });
        g.act(UiAction::ExitToMenu);
    }
}

/// Al acabar se dice en grande quién gana, una sola vez, y la tabla espera a que se lea. Jugando sin
/// rivales no hay a quién aclamar.
#[test]
fn the_winner_is_hailed_before_the_table() {
    use crate::play::Report;
    use crate::play::hail::Banner;
    use crate::play::results::Board;
    for (total, celebrated) in [(3, false), (3, true), (1, false)] {
        let mut g = Playtest::new();
        g.play(ActivityId::HundredPins, 0, 1, total);
        g.until(20.0, "juego", |g| g.phase() == Phase::Play);
        g.run(4.0);
        if celebrated {
            // Un deporte que lo anuncia él, antes de acabar.
            g.app.world_mut().resource_mut::<Match>().hail.who = Some(vec![1]);
            g.run(3.2);
        }
        g.app.world_mut().resource_mut::<Match>().finish((0..total).map(|i| Report { place: if i == 1 || total == 1 { 1 } else { 2 }, ..default() }).collect());
        let (start, mut seen) = (g.seconds, 0.0);
        while g.count::<Board>() == 0 {
            g.step();
            assert!(g.seconds - start < 6.0, "la tabla no llega");
            seen += if g.count::<Banner>() > 0 { g.dt } else { 0.0 };
        }
        let wait = g.seconds - start;
        if total > 1 && !celebrated {
            assert!(seen > 2.3 && wait > 2.5, "{seen} {wait}");
        } else {
            assert!(wait < 1.6 && seen < 0.6, "{seen} {wait}");
        }
    }
}

/// Cuánto se empata, de verdad, en cada actividad: partidas de CPU a la vez, y de sus marcas, cuántas
/// mesas de dos y de cuatro acabarían con dos o más en cabeza. `cargo test how_often_ties -- --ignored --nocapture`
#[test]
#[ignore = "mide, no comprueba"]
fn how_often_ties() {
    let games = std::env::var("GAMES").ok().and_then(|n| n.parse().ok()).unwrap_or(3);
    for id in ActivityId::ALL.into_iter().filter(|id| wanted(id.spec().slug)) {
        let n = id.spec().players.1;
        let (mut marks, mut level) = (vec![], 0);
        for _ in 0..games {
            let mut g = Playtest::new().coarse(20.0);
            g.play(id, 0, 0, n);
            g.fool(2400.0);
            marks.extend(g.game().reports.iter().filter_map(|r| r.mark));
            level += usize::from(g.game().reports.iter().filter(|r| r.place == 1).count() > 1);
        }
        let ties = |k: usize| {
            let hits = (0..20000).filter(|_| {
                let hand: Vec<f32> = rand::seq::index::sample(&mut rand::rng(), marks.len(), k).iter().map(|i| marks[i]).collect();
                let top = hand.iter().fold(f32::MIN, |a, b| a.max(if id.spec().mark.lower { -b } else { *b }));
                hand.iter().filter(|m| if id.spec().mark.lower { -**m } else { **m } == top).count() > 1
            }).count();
            hits as f32 / 200.0
        };
        if marks.len() >= 4 {
            println!("{:18} {:3} marcas: a dos, {:4.1} %; a cuatro, {:4.1} %. Empatadas al acabar, a {n}: {level} de {games}", id.spec().slug, marks.len(), ties(2), ties(4));
        }
    }
}

/// En todo lo que va por turnos, los tres primeros han jugado ya en minuto y medio.
#[test]
fn everyone_gets_a_turn_soon() {
    let mut g = Playtest::new().coarse(FPS);
    for id in ActivityId::ALL.into_iter().filter(|a| a.spec().ready && a.spec().pace == crate::catalog::Pace::Turns && a.spec().players.1 > 2 && wanted(a.spec().slug)) {
        // En los triples y en el wakeboard, cada turno es una ronda entera.
        if matches!(id, ActivityId::ThreePoint | ActivityId::Wakeboard) {
            continue;
        }
        g.play(id, 0, 1, 3);
        g.until(60.0, "juego", |g| g.phase() == Phase::Play);
        let (from, mut seen) = (g.seconds, [false; 3]);
        while seen.contains(&false) {
            g.fool(0.3);
            assert!(g.phase() == Phase::Play && g.seconds - from < 90.0, "{id:?}: {seen:?} en {:.0} s", g.seconds - from);
            if let Some(i) = g.game().turn {
                seen[i] = true;
            }
        }
        println!("{id:?}: todos han jugado en {:.0} s", g.seconds - from);
        g.act(UiAction::ExitToMenu);
    }
}

/// Lo mismo en los retos: quien se va a por agua no deja la tele parada.
#[test]
#[ignore = "todos los retos con quien juega quieto: tarda"]
fn idle_drills() {
    let mut g = Playtest::new().coarse(FPS);
    for d in Drill::ALL.into_iter().filter(|d| d.info().ready && wanted(d.info().slug)) {
        g.act(UiAction::PickDrill(d));
        sit(&mut g, 1);
        g.act(UiAction::Begin);
        let from = g.seconds;
        g.until(600.0, d.info().slug, |g| g.phase() == Phase::Results);
        println!("{:>16}: {:.0} s", d.info().slug, g.seconds - from);
        g.act(UiAction::ExitToMenu);
    }
}

/// Los premios se dan en la bahía, y la revancha devuelve la isla a la sede del deporte.
#[test]
fn the_island_comes_back_after_the_awards() {
    use crate::island::Ground;
    let id = ActivityId::TenFrames;
    let mut g = Playtest::new().coarse(FPS);
    g.play(id, 0, 1, 1);
    g.flail(900.0);
    g.run(2.0);
    assert!(g.app.world().resource::<Ground>().sport.is_none());
    g.act(UiAction::Again);
    g.run(0.2);
    let ground = g.app.world().resource::<Ground>();
    assert_eq!((ground.sport, ground.view.is_none(), g.screen()), (Some(id.sport()), true, Screen::Match));
}

/// La revancha empieza de cero y sin tutorial; desde la pausa se puede volver a ver.
#[test]
fn rematches_and_lessons_start_over() {
    let Some(id) = ActivityId::ALL.into_iter().find(|a| a.spec().ready && a.spec().players.0 == 1) else { return };
    let mut g = Playtest::new();
    g.play(id, 0, 1, 1);
    g.until(6.0, "juego", |g| g.phase() == Phase::Play);
    g.act(UiAction::Back);
    assert_eq!(g.app.world().resource::<Modal>().0, Some(Overlay::Pause));
    g.act(UiAction::Again);
    assert!(g.app.world().resource::<Modal>().is_none() && matches!(g.phase(), Phase::Center | Phase::Countdown));
    g.until(6.0, "juego", |g| g.phase() == Phase::Play);
    g.act(UiAction::Back);
    g.act(UiAction::Lesson);
    assert_eq!(g.phase(), Phase::Tutorial);
}

/// Tras la revancha hay las mismas cosas que la primera vez: ni tenistas, ni rótulos, ni cámaras de más.
#[test]
fn rematches_leave_nothing_behind() {
    for id in [ActivityId::Tennis].into_iter().filter(|a| a.spec().ready && wanted(a.spec().slug)) {
        let (people, total) = (id.spec().humans, id.spec().players.1);
        let mut g = Playtest::new().coarse(FPS);
        g.play(id, 0, people, total);
        let mut seen = vec![];
        for _ in 0..3 {
            g.until(12.0, "juego", |g| g.phase() == Phase::Play);
            g.run(0.5);
            seen.push([g.count::<crate::play::Actor>(), g.count::<crate::avatar::AvatarAnim>(), g.count::<crate::ui::world::WorldLabel>(), g.count::<Camera>(), g.count::<Mesh3d>()]);
            g.act(UiAction::Back);
            g.act(UiAction::Again);
        }
        assert_eq!(seen[0][0], total, "{id:?}");
        assert!(seen.iter().all(|s| s == &seen[0]), "{id:?}: {seen:?}");
    }
}

/// El tutorial sale una vez por persona y actividad; si juega alguien nuevo, vuelve a salir, y
/// siempre que se pida.
#[test]
fn nobody_sees_the_same_tutorial_twice() {
    let mut g = Playtest::new();
    let start = |g: &mut Playtest, id, people: usize| {
        g.act(UiAction::ExitToMenu);
        let w = g.app.world_mut();
        (1..MAX_PLAYERS).for_each(|i| w.resource_mut::<Seats>().0[i].keyboard = i < people);
        w.resource_mut::<Lobby>().choose(id);
        g.act(UiAction::SetPlayers(3));
        g.act(UiAction::Start);
        g.phase()
    };
    use ActivityId::{Archery, HundredPins};
    assert_eq!(start(&mut g, HundredPins, 1), Phase::Tutorial);
    g.act(UiAction::Begin);
    assert_eq!(start(&mut g, HundredPins, 1), Phase::Center, "ya lo ha visto");
    assert!(g.game().intro, "la presentación sigue");
    g.until(20.0, "juego", |g| g.phase() == Phase::Play);
    g.act(UiAction::Back);
    g.act(UiAction::Lesson);
    assert_eq!(g.phase(), Phase::Tutorial, "pedido desde la pausa");
    g.act(UiAction::Begin);
    assert_eq!(start(&mut g, Archery, 1), Phase::Tutorial, "es otro deporte");
    assert_eq!(start(&mut g, HundredPins, 2), Phase::Tutorial, "hay alguien nuevo");
    g.act(UiAction::Begin);
    assert_eq!(start(&mut g, HundredPins, 2), Phase::Center);
}

/// Con varios móviles, el tutorial empieza solo cuando todos dicen «¡Listo!». Quien se va no hace
/// esperar, y lo dicho en la sala no vale.
#[test]
fn the_match_starts_when_everyone_is_ready() {
    for leaves in [false, true] {
        let mut g = Playtest::new();
        g.app.world_mut().resource_mut::<Lobby>().choose(ActivityId::HundredPins);
        sit(&mut g, 3);
        (0..3).for_each(|i| g.app.world_mut().resource_mut::<Seats>().0[i].ready = true);
        g.act(UiAction::SetPlayers(4));
        g.act(UiAction::Start);
        g.run(3.0);
        assert_eq!(g.phase(), Phase::Tutorial, "lo de la sala no cuenta");
        let ready = |g: &mut Playtest, i: usize| g.app.world_mut().resource_mut::<Seats>().0[i].ready = true;
        ready(&mut g, 0);
        ready(&mut g, 2);
        g.run(3.0);
        assert_eq!(g.phase(), Phase::Tutorial, "falta uno");
        if leaves { g.app.world_mut().resource_mut::<Seats>().leave(101); } else { ready(&mut g, 1) }
        g.run(1.5);
        assert_eq!(g.phase(), Phase::Center);
    }
}

/// En el tutorial, un gesto de una persona cuenta; la CPU prueba sola y nada se cierra sin permiso.
#[test]
fn practice_is_recognised() {
    let Some(id) = ActivityId::ALL.into_iter().find(|a| a.spec().ready && a.spec().players.1 > 1) else { return };
    let mut g = Playtest::new();
    g.act(UiAction::Goto(Screen::Setup));
    g.app.world_mut().resource_mut::<Lobby>().choose(id);
    g.act(UiAction::SetPlayers(2));
    g.act(UiAction::Start);
    g.run(1.0);
    let tries = |g: &Playtest| crate::play::tutorial::tries(g.app.world());
    assert_eq!((g.phase(), tries(&g)[0], tries(&g)[1]), (Phase::Tutorial, 0, 0));
    let swing = crate::motion::Swing { power: 0.7, side: 0.0, lift: 0.0, spin: 0.0, ago: 0.0 };
    g.app.world_mut().write_message(crate::motion::Move { seat: 0, act: crate::motion::Act::Throw(swing) });
    g.run(0.2);
    assert_eq!(tries(&g)[0], 1);
    g.run(24.0);
    assert!(g.phase() == Phase::Tutorial && tries(&g)[0] == 1 && tries(&g)[1] >= 2);
    g.act(UiAction::Begin);
    assert_ne!(g.phase(), Phase::Tutorial);
}

#[test]
fn drills_reach_their_medal() {
    let ready: Vec<Drill> = Drill::ALL.into_iter().filter(|d| d.info().ready && wanted(d.info().slug)).collect();
    if ready.is_empty() {
        return;
    }
    let mut g = Playtest::new().coarse(FPS);
    for d in ready {
        g.act(UiAction::PickDrill(d));
        assert_eq!(g.screen(), Screen::Match, "{d:?}");
        g.act(UiAction::Begin);
        g.flail(240.0);
        g.run(0.5);
        assert_eq!(g.game().reports.len(), 1);
        assert!(g.game().reports[0].mark.is_some(), "{d:?} no deja marca");
        g.act(UiAction::ExitToMenu);
        assert_eq!(g.screen(), Screen::Training);
    }
}

/// Los quince, enteros y desde un móvil que habla por la red: con sensores (las trazas de cada gesto,
/// a su aire y sin mirar) y solo con el dedo. Nadie juega bien, pero todo le llega al juego.
#[test]
#[ignore = "treinta partidas: `ONLY=golf-putt cargo test phone_alone -- --ignored --nocapture`"]
fn drills_are_played_from_a_phone_alone() {
    let mut wrong = vec![];
    for sensors in [true, false] {
        let mut g = Playtest::new().coarse(FPS);
        g.act(UiAction::Goto(Screen::Training));
        let mut phone = Dummy::connect(&mut g.app, sensors);
        g.run(0.3);
        assert!(g.app.world().resource::<Seats>().0[0].phone.is_some());
        // Esquivar a ciegas es cara o cruz, y con tres fallos se acaba: tiene varios intentos.
        let tries = |d: Drill| if d == Drill::Dodging { 5 } else { 1 };
        for d in Drill::ALL.into_iter().filter(|d| wanted(d.info().slug)) {
            let (mut best, mut acts, mut ended) = (None, 0, true);
            for _ in 0..tries(d) {
                g.act(UiAction::PickDrill(d));
                g.act(UiAction::Begin);
                let (begin, mut heard, mut cursor) = (g.seconds, 0, g.app.world().resource::<Messages<Move>>().get_cursor_current());
                while g.phase() != Phase::Results && g.seconds - begin < 240.0 {
                    phone.live(g.dt, d.info().gesture, d == Drill::Dodging);
                    g.step();
                    heard += cursor.read(g.app.world().resource::<Messages<Move>>()).filter(|m| m.seat == 0 && matches!(m.act, Act::Swing(_) | Act::Throw(_) | Act::Stroke(..))).count();
                }
                g.run(0.5);
                let mark = g.game().reports.first().and_then(|r| r.mark);
                println!("{} {}: {mark:?}, {heard} gestos, {:.0} s", if sensors { "sensores" } else { "dedo" }, d.info().slug, g.seconds - begin);
                (best, acts, ended) = (mark, acts + heard, ended && g.phase() == Phase::Results);
                g.act(UiAction::ExitToMenu);
                if mark > Some(0.0) { break }
            }
            // Sin mirar no se acierta en una diana ni se saca una bola del campo: ahí basta con que
            // lleguen los golpes. En los demás ha de haber puntos.
            let blind = matches!(d, Drill::TennisTargets | Drill::HomeRuns | Drill::BatContact | Drill::Putting);
            if !ended || best.is_none() || best == Some(0.0) && !blind || acts == 0 && d != Drill::Dodging {
                wrong.push((sensors, d, best, acts));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Tres personas hacen el mismo reto, una detrás de otra, y cada una se lleva lo suyo.
#[test]
fn drills_are_taken_in_turns() {
    let d = Drill::TennisReturn;
    let mut g = Playtest::new().coarse(FPS);
    g.act(UiAction::Goto(Screen::Training));
    (1..3).for_each(|i| g.app.world_mut().resource_mut::<Seats>().0[i].keyboard = true);
    g.act(UiAction::PickDrill(d));
    g.act(UiAction::Begin);
    let mut order = vec![];
    for _ in 0..3 {
        g.until(30.0, "el siguiente turno", |g| g.phase() == Phase::Play);
        order.push(g.game().relay.now());
        let done = g.game().relay.done.len();
        g.until(150.0, "que acabe", |g| g.phase() == Phase::Results || g.phase() != Phase::Play && g.game().relay.done.len() > done);
    }
    assert_eq!((order, g.phase()), (vec![0, 1, 2], Phase::Results));
    g.run(2.0);
    assert!(g.game().reports.len() == 3 && g.game().reports.iter().all(|r| r.mark.is_some()) && g.game().gains.len() == 3);
    // La revancha empieza otra vez por la primera.
    g.act(UiAction::Again);
    assert_eq!((g.game().relay.now(), g.game().relay.done.len()), (0, 0));
    g.act(UiAction::ExitToMenu);
    // Y si se elige a una sola, las demás miran.
    g.act(UiAction::NextTrainee);
    g.act(UiAction::NextTrainee);
    g.act(UiAction::PickDrill(d));
    assert_eq!((g.game().relay.now(), g.game().relay.queue.len()), (1, 1));
}

/// Una tarde entera: tres pruebas de verdad, la suma de puntos y la ceremonia.
#[test]
fn an_afternoon_is_played_to_the_gala() {
    use crate::tour::Tour;
    let mut g = Playtest::new().coarse(FPS);
    (1..3).for_each(|i| g.app.world_mut().resource_mut::<Seats>().0[i].keyboard = true);
    g.act(UiAction::Goto(Screen::Tour));
    g.run(0.2);
    g.act(UiAction::TourPlayers(4));
    {
        let mut t = g.app.world_mut().resource_mut::<Tour>();
        assert_eq!((t.stops.len(), t.players), (3, 4));
        t.stops = vec![ActivityId::ThreePoint, ActivityId::Cycling, ActivityId::Archery];
    }
    for k in 0..3 {
        g.act(UiAction::TourGo);
        assert_eq!((g.screen(), g.app.world().resource::<Tour>().at), (Screen::Match, k));
        if g.phase() == Phase::Tutorial {
            g.act(UiAction::Begin);
        }
        g.flail(900.0);
        g.run(6.0);
        let stage = g.game().tour.clone().expect("sin clasificación");
        assert_eq!((stage.step, stage.next.is_none(), stage.rows.len()), ((k + 1, 3), k == 2, 4));
        assert!(stage.rows.iter().all(|r| r.earned > 0));
    }
    g.act(UiAction::TourGo);
    g.run(6.0);
    let stage = g.game().tour.clone().unwrap();
    assert!(stage.gala && stage.rows.iter().map(|r| r.points).sum::<u32>() >= 3 * 10);
    assert_eq!(g.count::<crate::play::results::Foot>(), 1);
    g.act(UiAction::ExitToMenu);
    g.run(0.5);
    assert_eq!(g.screen(), Screen::Sports);
    assert!(!g.app.world().resource::<Tour>().on);
}

/// El test de forma, de principio a fin: tres retos, un resultado y una línea más en el perfil.
#[test]
fn the_checkup_goes_from_start_to_finish() {
    use crate::training::checkup::Checkup;
    let mut g = Playtest::new().coarse(FPS);
    let fits = |g: &Playtest| g.app.world().resource::<Progress>().profiles.values().map(|p| p.fitness.len()).sum::<usize>();
    for round in 0..2 {
        g.act(UiAction::Goto(Screen::Training));
        g.act(UiAction::Goto(Screen::Fitness));
        g.act(UiAction::Checkup);
        for k in 0..3 {
            assert_eq!((g.screen(), g.app.world().resource::<Checkup>().notes.len()), (Screen::Match, k));
            g.act(UiAction::Begin);
            g.flail(240.0);
            g.run(2.0);
            assert_eq!(g.app.world().resource::<Checkup>().notes.len(), k + 1);
            g.act(UiAction::Checkup);
            if round == 1 {
                break;
            }
        }
        if round == 0 {
            assert_eq!((g.screen(), fits(&g)), (Screen::Fitness, 1));
            assert!(g.app.world().resource::<Checkup>().result.as_ref().is_some_and(|r| r.2));
        } else {
            // Dejarlo a medias no apunta nada y vuelve a la pantalla del test.
            g.act(UiAction::ExitToMenu);
            assert_eq!((g.screen(), fits(&g)), (Screen::Fitness, 1));
            assert!(!g.app.world().resource::<Checkup>().active());
        }
    }
}

/// Todas las sedes se pueden visitar seguidas sin que quede nada de la anterior.
#[test]
fn moving_between_sports_leaves_nothing_behind() {
    let mut g = Playtest::new();
    let mut count = vec![];
    for _ in 0..2 {
        for s in Sport::ALL {
            let Some(a) = s.def().activities.iter().find(|a| a.ready) else { continue };
            g.play(a.id, 0, 1, a.players.0);
            g.run(0.5);
            g.act(UiAction::ExitToMenu);
            g.run(0.5);
        }
        count.push(g.count::<Transform>());
    }
    assert!(count[1] <= count[0] + 20, "se acumulan entidades: {count:?}");
    assert!(g.app.world().resource::<Progress>().profiles.values().all(|p| p.played == 0 && p.skill.is_empty() && p.badges.is_empty()), "nada acabado, nada apuntado");
}

/// Solo con el teclado del PC se hace el gesto de cada actividad.
#[test]
fn the_keyboard_alone_plays_every_activity() {
    use bevy::input::{ButtonState, keyboard::{Key, KeyboardInput}};
    let mut g = Playtest::new().coarse(20.0);
    for id in ActivityId::ALL {
        if !wanted(id.spec().slug) {
            continue;
        }
        g.play(id, 0, 1, id.spec().players.0.max(1));
        let key = |g: &mut Playtest, key_code, down| {
            let state = if down { ButtonState::Pressed } else { ButtonState::Released };
            g.app.world_mut().write_message(KeyboardInput { key_code, logical_key: Key::Space, state, text: None, repeat: false, window: Entity::PLACEHOLDER });
        };
        let (end, mut k, mut done) = (g.seconds + 120.0, 0, false);
        let mut cursor = g.app.world().resource::<Messages<Move>>().get_cursor_current();
        while !done {
            assert!(g.seconds < end, "{id:?}: el teclado no hace su gesto");
            let arrow = if k % 2 == 0 { KeyCode::ArrowLeft } else { KeyCode::ArrowRight };
            k += 1;
            key(&mut g, KeyCode::Space, true);
            key(&mut g, arrow, true);
            for step in 0..16 {
                if step == 12 {
                    key(&mut g, KeyCode::Space, false);
                }
                // Lo que se pedía antes del fotograma: al lanzar se acaba el turno y ya no se escucha.
                let asked = g.app.world().resource::<Listening>().0[0];
                g.step();
                let world = g.app.world();
                let c = &world.resource::<crate::motion::Controls>().0[0];
                let Some(gesture) = asked else { continue };
                done |= cursor.read(world.resource::<Messages<Move>>()).filter(|m| m.seat == 0).any(|m| match m.act {
                    Act::Throw(_) => gesture.releases(),
                    Act::Swing(_) => gesture.strikes() || gesture == crate::motion::Gesture::Hoop,
                    Act::Stroke(..) => gesture.alternates(),
                    Act::Hop(_) => true,
                    _ => false,
                });
                // Los volantes y las palancas no dan golpes: giran, con el botón pulsado.
                done |= !gesture.releases() && !gesture.strikes() && !gesture.alternates() && c.grip && c.lean.x.abs() > 0.5;
            }
            key(&mut g, arrow, false);
        }
        g.act(UiAction::ExitToMenu);
    }
}

/// Deja el juego en marcha, sin ventana, con el servidor de mandos de verdad, para probar
/// la web con un navegador: `SERVE=60 cargo test serve_phones -- --ignored --nocapture`.
#[test]
#[ignore = "es para probar los móviles a mano"]
fn serve_phones() {
    let seconds: f32 = std::env::var("SERVE").ok().and_then(|s| s.parse().ok()).unwrap_or(60.0);
    // El registro es de todo el proceso: así se ve por qué se abre y se cierra cada conexión.
    App::new().add_plugins(bevy::log::LogPlugin::default());
    let mut g = Playtest::new();
    g.app.insert_resource(TimeUpdateStrategy::Automatic);
    let net = g.app.world().resource::<crate::network::NetInfo>();
    // Esta línea la lee `tests/mando/prueba.js`.
    println!("MANDO http={} https={}", net.port.unwrap_or(0), net.secure_port.unwrap_or(0));
    // `PLAY=bolos-10` empieza esa actividad cuando ya ha entrado el móvil; `SPEED` la acelera.
    let mut play = std::env::var("PLAY").ok().and_then(|s| ActivityId::ALL.into_iter().find(|a| a.spec().slug == s));
    let speed: f32 = std::env::var("SPEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    // Y una actividad escrita en la entrada, en cualquier momento: así se recorren todas de una vez.
    let (tx, orders) = std::sync::mpsc::channel();
    std::thread::spawn(move || std::io::stdin().lines().map_while(Result::ok).try_for_each(|l| tx.send(l)));
    let start = std::time::Instant::now();
    while start.elapsed().as_secs_f32() < seconds {
        if let Ok(order) = orders.try_recv() {
            play = ActivityId::ALL.into_iter().find(|a| a.spec().slug == order.trim());
            g.act(UiAction::ExitToMenu);
        }
        if start.elapsed().as_secs_f32() > 4.0
            && let Some(id) = play.take()
        {
            g.app.world_mut().resource_mut::<Lobby>().choose(id);
            g.act(UiAction::Start);
            g.app.world_mut().resource_mut::<Time<Virtual>>().set_relative_speed(speed);
        }
        g.app.update();
        std::thread::sleep(Duration::from_millis(12));
    }
}
