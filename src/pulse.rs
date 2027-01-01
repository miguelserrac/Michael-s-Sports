//! El pulso del juego: mide lo que tarda cada fotograma y, en «Automática», ajusta la calidad y la
//! resolución del 3D para que vaya fluido. También lo cuenta en `michaels-plus.log` y con F3.
//!
//! `Picture` es la imagen que toca ahora mismo; la leen el cielo, el público, las cámaras y
//! `island::quality`. La interfaz se dibuja siempre a la resolución de la ventana.

use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::window::{Monitor, PrimaryMonitor};

use crate::island::quality::{Choice, Quality};
use crate::music::Settings;
use crate::play::views::Views;
use crate::play::{Match, Phase};
use crate::state::*;
use crate::ui::widgets::*;

/// Cómo se dibuja ahora mismo.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    pub quality: Quality,
    /// Lado del 3D respecto al de la ventana, antes del tope de cada calidad.
    pub scale: f32,
    /// Vistas a la vez en la pantalla dividida.
    pub views: usize,
}

impl Default for Picture {
    fn default() -> Self {
        Self { quality: Quality::Medium, scale: 1.0, views: 1 }
    }
}

impl Picture {
    /// Tamaño del 3D en una ventana de `size`: en una tele 4K nunca se dibujan todos sus puntos.
    pub fn inner(&self, size: UVec2) -> UVec2 {
        let cap = (self.quality.pixels() / size.as_vec2().element_product().max(1.0)).sqrt().min(1.0);
        let k = cap * self.scale;
        if k > 0.985 { return size }
        (size.as_vec2() * k / 2.0).round().as_uvec2().max(UVec2::ONE) * 2
    }
}

// ---------------------------------------------------------------- Decidir

/// Escalones de «Automática», del más ligero al más cargado.
pub const LADDER: [(Quality, f32); 8] = [
    (Quality::Low, 0.5),
    (Quality::Low, 0.62),
    (Quality::Low, 0.78),
    (Quality::Low, 1.0),
    (Quality::Medium, 0.75),
    (Quality::Medium, 0.87),
    (Quality::Medium, 1.0),
    (Quality::High, 1.0),
];
const MEDIUM: usize = 6;
const TOP: usize = LADDER.len() - 1;

/// Tramo que se juzga de una vez.
const SPAN: f32 = 2.0;
/// Lo que tarda en asentarse la imagen tras un cambio.
const SETTLE: f32 = 1.2;
/// Segundos buenos que hacen falta para probar un escalón más, y tope de esa espera.
const PATIENCE: (f32, f32) = (14.0, 3600.0);
/// Mientras dura la prueba, un tramo malo basta para volver.
const TRIAL: f32 = 25.0;

/// Cómo ha ido un tramo.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Verdict {
    /// Ni la mitad de lo que hace falta.
    Awful,
    Slow,
    Good,
    /// Va sobrado: tarda bastante menos de lo que tiene.
    Roomy,
}

/// Sube y baja escalones según lo que tardan los fotogramas. No sabe nada de Bevy.
///
/// - Baja con dos tramos seguidos malos: un tirón suelto no cuenta. Si solo cambia la resolución,
///   en el acto; si cambia la calidad, que se nota más, espera a un corte (`cut`: otra pantalla,
///   otra fase) y, si no llega, unos segundos.
/// - Sube solo en un corte y tras un buen rato bueno. Con sincronía vertical no se sabe si sobra
///   tarjeta gráfica, así que lo prueba; si sale mal, vuelve, y cada vez tarda más en repetirlo.
/// - Los menús cuestan menos que un deporte: que vayan bien no da permiso para subir.
#[derive(Clone, Debug)]
pub struct Governor {
    pub rung: usize,
    /// En una partida, no en los menús.
    pub playing: bool,
    /// Hasta dónde se prueba sin saber si sobra.
    pub blind: usize,
    span: Vec<f32>,
    /// Segundos que faltan para volver a medir.
    settle: f32,
    /// Tramos malos seguidos, y segundos buenos en este escalón.
    bad: u32,
    good: f32,
    roomy: bool,
    /// Lo que queda de prueba tras subir.
    trial: f32,
    /// Veces que cada escalón ha salido mal.
    failed: [u32; LADDER.len()],
    /// Bajada pendiente de un corte.
    owed: usize,
}

impl Governor {
    pub fn new(rung: usize, blind: usize) -> Self {
        Self { rung: rung.min(TOP), playing: true, blind: blind.min(TOP), span: vec![], settle: 3.0, bad: 0, good: 0.0, roomy: false, trial: 0.0, failed: [0; LADDER.len()], owed: 0 }
    }

    /// Olvida el tramo a medias: ha cambiado lo que se ve.
    pub fn rest(&mut self) {
        self.span.clear();
        self.settle = self.settle.max(SETTLE);
    }

    /// Un fotograma de `dt` segundos; `budget` es lo que debería tardar. Dice si ha cambiado.
    pub fn frame(&mut self, dt: f32, budget: f32) -> bool {
        // Cargas, ventanas que se arrastran y ordenadores que despiertan no dicen nada.
        if dt > 0.4 {
            self.rest();
            return false;
        }
        if self.settle > 0.0 {
            self.settle -= dt;
            return false;
        }
        self.span.push(dt);
        let took: f32 = self.span.iter().sum();
        if took < SPAN || self.span.len() < 12 {
            return false;
        }
        let v = verdict(&mut self.span, budget);
        self.span.clear();
        let trying = self.trial > 0.0;
        if self.playing { self.trial = (self.trial - took).max(0.0) }
        if matches!(v, Verdict::Good | Verdict::Roomy) {
            (self.bad, self.owed) = (0, 0);
            if self.playing {
                self.good += took;
                self.roomy = v == Verdict::Roomy;
            }
            return false;
        }
        (self.good, self.roomy) = (0.0, false);
        self.bad += 1;
        if self.rung == 0 || (self.bad < 2 && !trying) {
            return false;
        }
        let down = if v == Verdict::Awful && !trying { 2 } else { 1 }.min(self.rung);
        // Una prueba fallida se deshace ya; y si va muy mal, tampoco se espera al corte.
        let hurry = trying || self.bad >= if v == Verdict::Awful { 2 } else { 4 };
        if hurry || LADDER[self.rung - down].0 == LADDER[self.rung].0 {
            return self.fall(down);
        }
        self.owed = down;
        false
    }

    fn fall(&mut self, down: usize) -> bool {
        self.failed[self.rung] += 1;
        self.step(self.rung - down);
        true
    }

    fn step(&mut self, to: usize) {
        self.rung = to;
        (self.bad, self.good, self.trial, self.owed, self.roomy) = (0, 0.0, 0.0, 0, false);
        self.rest();
    }

    /// Un buen momento para cambiar: nadie está mirando una jugada. Dice si ha cambiado.
    pub fn cut(&mut self) -> bool {
        self.rest();
        if self.owed > 0 {
            return self.fall(self.owed);
        }
        let next = self.rung + 1;
        if !self.playing || next > TOP || (next > self.blind && !self.roomy) {
            return false;
        }
        let wait = (PATIENCE.0 * 4f32.powi(self.failed[next] as i32)).min(PATIENCE.1) * if self.roomy { 0.5 } else { 1.0 };
        if self.good < wait {
            return false;
        }
        self.step(next);
        self.trial = TRIAL;
        true
    }
}

/// Juzga un tramo por su media, sin contar los peores fotogramas: un tirón no es ir lento.
fn verdict(span: &mut [f32], budget: f32) -> Verdict {
    span.sort_by(f32::total_cmp);
    let keep = &span[..span.len() - span.len().div_ceil(20)];
    let mean = keep.iter().sum::<f32>() / keep.len() as f32 / budget;
    match mean {
        m if m > 1.9 => Verdict::Awful,
        m if m > 1.1 => Verdict::Slow,
        m if m > 0.6 => Verdict::Good,
        _ => Verdict::Roomy,
    }
}

/// Lo que debería tardar un fotograma: 60 por segundo, o los que dé la pantalla si son menos (50 en
/// algunas teles, 30 por un cable viejo a 4K).
pub fn budget(hertz: Option<f32>) -> f32 {
    1.0 / hertz.filter(|h| *h > 20.0).unwrap_or(60.0).min(60.0)
}

/// Por dónde empezar según la tarjeta gráfica, y hasta dónde probar a ciegas.
fn first(card: Card, name: &str) -> (usize, usize) {
    let old = ["UHD Graphics", "HD Graphics", "Vega 3", "Vega 6"].iter().any(|n| name.contains(n)) && !name.contains("Iris");
    match card {
        Card::Own => (MEDIUM, TOP),
        Card::Shared if old => (3, MEDIUM),
        Card::Shared => (5, MEDIUM),
        Card::None => (0, 3),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Card {
    /// Dedicada.
    Own,
    /// Integrada, virtual o desconocida.
    Shared,
    /// Dibuja el procesador.
    None,
}

impl Card {
    fn of(info: &RenderAdapterInfo) -> Self {
        // El tipo de `wgpu` no está al alcance; su nombre, sí.
        match format!("{:?}", info.device_type).as_str() {
            "DiscreteGpu" => Card::Own,
            "Cpu" => Card::None,
            _ => Card::Shared,
        }
    }
}

/// Fotogramas por segundo de la pantalla donde está la ventana.
fn hertz(window: &Window, monitors: &Query<(&Monitor, Has<PrimaryMonitor>)>) -> Option<f32> {
    let here = |m: &Monitor| matches!(window.position, WindowPosition::At(p) if IRect::from_corners(m.physical_position, m.physical_position + m.physical_size().as_ivec2()).contains(p + 40));
    let m = monitors.iter().max_by_key(|(m, main)| (here(m), *main))?.0;
    Some(m.refresh_rate_millihertz? as f32 / 1000.0)
}

// ---------------------------------------------------------------- En el juego

/// Lo que lleva la cuenta: un escalón a pantalla entera y otro con la pantalla dividida.
#[derive(Resource)]
pub struct Pulse {
    governors: Option<[Governor; 2]>,
    card: String,
    /// Fotogramas del último segundo, para el rótulo, y desde el último apunte, para el registro.
    recent: Vec<f32>,
    noted: Vec<f32>,
    fps: f32,
    since: f32,
    sign: bool,
    /// Pantalla, fase y vistas: si cambian, es un corte.
    place: (Option<Screen>, Phase, usize),
}

impl Default for Pulse {
    fn default() -> Self {
        Self { governors: None, card: "sin tarjeta gráfica".into(), recent: vec![], noted: vec![], fps: 0.0, since: 0.0, sign: false, place: (None, Phase::Tutorial, 1) }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Picture>().init_resource::<Pulse>().add_systems(PreUpdate, (beat, note.run_if(on_screen), sign.run_if(resource_exists::<RenderAdapterInfo>)).chain());
}

/// En las pruebas, que van sin ventana ni tarjeta o con una de mentira, el tiempo no dice nada.
fn on_screen(card: Option<Res<RenderAdapterInfo>>) -> bool {
    card.is_some() && !cfg!(test)
}

fn beat(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    screen: Res<State<Screen>>,
    game: Res<Match>,
    views: Res<Views>,
    card: Option<Res<RenderAdapterInfo>>,
    booth: Res<crate::booth::Shots>,
    window: Option<Single<&Window>>,
    monitors: Query<(&Monitor, Has<PrimaryMonitor>)>,
    mut pulse: ResMut<Pulse>,
    mut picture: ResMut<Picture>,
    mut commands: Commands,
) {
    let n = if views.on() { views.count() } else { 1 };
    let mut want = Picture { quality: Quality::Medium, scale: 1.0, views: n };
    let place = (Some(*screen.get()), if screen.get().in_game() { game.phase } else { Phase::Tutorial }, n);
    let moved = pulse.place != place;
    pulse.place = place;
    match settings.quality {
        Choice::Low => want.quality = Quality::Low,
        Choice::Medium => {}
        Choice::High => want.quality = Quality::High,
        // En las capturas, `ESCALA=0.62` enseña cómo se ve con el 3D reducido.
        Choice::Auto if cfg!(test) => want.scale = std::env::var("ESCALA").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0),
        Choice::Auto => {
            let pulse = &mut *pulse;
            let both = pulse.governors.get_or_insert_with(|| {
                let (start, blind) = card.as_ref().map_or((MEDIUM, TOP), |c| first(Card::of(c), &c.name));
                // El de la última vez, si lo hubo.
                let start = settings.rungs.map_or([start, start.saturating_sub(1)], |r| r.map(|r| (r as usize).min(TOP)));
                start.map(|s| Governor::new(s, blind))
            });
            let g = &mut both[usize::from(n > 1)];
            g.playing = screen.get().in_game();
            let mut changed = moved && g.cut();
            // Sin el foco, Windows no da fotogramas a su ritmo; y al arrancar se hacen las fotos.
            match window.filter(|w| w.focused && !booth.busy()) {
                Some(w) => changed |= g.frame(time.delta_secs(), budget(hertz(&w, &monitors))),
                None => g.rest(),
            }
            (want.quality, want.scale) = LADDER[g.rung];
            if changed {
                info!("Calidad automática: {} al {:.0} %, {} vista(s)", want.quality.label(), want.scale * 100.0, n);
            }
            // Se guarda en los cortes, para no escribir en mitad de una jugada.
            let rungs = Some([both[0].rung as u8, both[1].rung as u8]);
            if moved && settings.rungs != rungs {
                commands.queue(move |w: &mut World| w.resource_mut::<Settings>().rungs = rungs);
            }
        }
    }
    if *picture != want {
        *picture = want;
    }
}

/// Media, uno de cada cien y el peor, en milisegundos.
fn tally(frames: &mut [f32]) -> (f32, f32, f32) {
    if frames.is_empty() { return default() }
    frames.sort_by(f32::total_cmp);
    let at = |k: f32| frames[((frames.len() - 1) as f32 * k) as usize] * 1000.0;
    (frames.iter().sum::<f32>() / frames.len() as f32 * 1000.0, at(0.99), at(1.0))
}

/// Apunta en el registro cómo va: cada medio minuto jugando, cada dos en los menús y al salir de
/// una partida.
fn note(time: Res<Time<Real>>, picture: Res<Picture>, settings: Res<Settings>, screen: Res<State<Screen>>, game: Res<Match>, window: Single<&Window>, card: Res<RenderAdapterInfo>, mut pulse: ResMut<Pulse>, mut was: Local<Option<bool>>) {
    let dt = time.delta_secs();
    let pulse = pulse.bypass_change_detection();
    if was.is_none() {
        pulse.card = card.name.clone();
        info!("Tarjeta gráfica: {} ({:?}, {:?}, {} {})", card.name, card.device_type, card.backend, card.driver, card.driver_info);
    }
    if window.focused {
        pulse.noted.push(dt);
    }
    pulse.recent.push(dt);
    pulse.since += dt;
    if pulse.recent.iter().sum::<f32>() > 0.5 {
        pulse.fps = pulse.recent.len() as f32 / pulse.recent.iter().sum::<f32>();
        pulse.recent.clear();
    }
    let playing = screen.get().in_game();
    let left = *was == Some(true) && !playing;
    *was = Some(playing);
    if !left && pulse.since < if playing { 30.0 } else { 120.0 } {
        return;
    }
    let (mean, rare, worst) = tally(&mut pulse.noted);
    if mean > 0.0 {
        let size = window.physical_size();
        let inner = picture.inner(size);
        let what = if playing || left { game.spec().slug } else { "menús" };
        info!(
            "Rendimiento en {what}: {:.0} FPS de media, 1 de cada 100 fotogramas en {rare:.0} ms, el peor en {worst:.0} ms · {}{} · 3D a {}x{} en {}x{} · {} vista(s) · {}",
            1000.0 / mean, picture.quality.label(), if settings.quality == Choice::Auto { " (automática)" } else { "" }, inner.x, inner.y, size.x, size.y, picture.views, pulse.card,
        );
    }
    pulse.noted.clear();
    pulse.since = 0.0;
}

#[derive(Component)]
struct Sign;

/// Su letra: va dentro, para que respete los márgenes.
#[derive(Component)]
struct Reading;

/// F3: un rótulo pequeño con los fotogramas por segundo, la calidad y la resolución.
fn sign(keys: Res<ButtonInput<KeyCode>>, picture: Res<Picture>, settings: Res<Settings>, lag: Res<crate::motion::lag::Lag>, window: Single<&Window>, screen: Res<State<Screen>>, mut pulse: ResMut<Pulse>, mut plate: Query<(Entity, &mut Node), With<Sign>>, mut text: Query<&mut Text, With<Reading>>, mut commands: Commands) {
    let pulse = pulse.bypass_change_detection();
    if keys.just_pressed(KeyCode::F3) {
        pulse.sign = !pulse.sign;
        for (e, _) in &plate {
            commands.entity(e).despawn();
        }
        if pulse.sign {
            commands.spawn((
                Sign,
                Node { position_type: PositionType::Absolute, left: px(8.0), padding: UiRect::axes(px(10.0), px(1.0)), border_radius: BorderRadius::MAX, ..default() },
                BackgroundColor(alpha(NIGHT, 0.72)),
                GlobalZIndex(1000),
                children![(Reading, Text::default(), font(17.0), TextColor(Color::WHITE))],
            ));
        }
        return;
    }
    // Entre el panel y «Volver» en los menús, y por encima de las tarjetas de la partida.
    let bottom = px(if *screen.get() == Screen::Match { 98.0 } else { 83.0 });
    for (_, mut node) in &mut plate {
        if node.bottom != bottom { node.bottom = bottom; }
    }
    for mut t in &mut text {
        let inner = picture.inner(window.physical_size());
        let line = format!("{:.0} FPS · {}{} · {}×{}", pulse.fps, picture.quality.label(), if settings.quality == Choice::Auto { " automática" } else { "" }, inner.x, inner.y);
        let line = line + &lag.recent.map_or(String::new(), |ms| format!(" · raqueta {ms:.0} ms"));
        if t.0 != line {
            t.0 = line;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PC de mentira: lo que tarda en dibujar cada escalón, con sincronía vertical a `hertz` o sin
    /// ella (0).
    struct Pc {
        /// Milisegundos en Media entera.
        cost: f32,
        hertz: f32,
    }

    impl Pc {
        fn frame(&self, rung: usize) -> f32 {
            let (q, k) = LADDER[rung];
            let raw = self.cost * [0.42, 1.0, 1.7][q as usize] * (0.25 + 0.75 * k * k) / 1000.0;
            if self.hertz == 0.0 { raw } else { (raw * self.hertz).ceil().max(1.0) / self.hertz }
        }

        /// Juega `minutes`, con un corte cada 40 segundos. Devuelve los escalones por los que pasa
        /// y cuándo.
        fn play(&self, g: &mut Governor, minutes: f32) -> Vec<(f32, usize)> {
            let (mut t, mut cut) = (0.0, 40.0);
            let mut path = vec![(0.0, g.rung)];
            while t < minutes * 60.0 {
                let dt = self.frame(g.rung);
                t += dt;
                let mut changed = g.frame(dt, budget(Some(self.hertz)));
                if t > cut {
                    cut += 40.0;
                    changed |= g.cut();
                }
                if changed { path.push((t, g.rung)) }
            }
            path
        }
    }

    #[test]
    fn a_fast_pc_climbs_to_the_top_and_stays() {
        for hertz in [60.0, 144.0, 0.0] {
            let path = Pc { cost: 5.0, hertz }.play(&mut Governor::new(MEDIUM, TOP), 20.0);
            assert_eq!(path.iter().map(|p| p.1).collect::<Vec<_>>(), [MEDIUM, TOP], "{hertz} Hz");
        }
    }

    /// Una integrada que va justa en Media no se pone a probar la Alta.
    #[test]
    fn an_integrated_card_that_just_makes_it_does_not_move() {
        let path = Pc { cost: 15.0, hertz: 60.0 }.play(&mut Governor::new(MEDIUM, MEDIUM), 30.0);
        assert_eq!(path.len(), 1, "{path:?}");
    }

    /// Una dedicada que no llega a la Alta lo prueba pocas veces, vuelve enseguida y cada vez
    /// espera más.
    #[test]
    fn a_failed_climb_is_undone_at_once_and_seldom_repeated() {
        let mut g = Governor::new(MEDIUM, TOP);
        let path = Pc { cost: 13.0, hertz: 60.0 }.play(&mut g, 60.0);
        assert_eq!(g.rung, MEDIUM);
        let tries: Vec<_> = path.windows(2).filter(|w| w[0].1 == TOP).map(|w| w[1].0 - w[0].0).collect();
        assert!((1..=4).contains(&tries.len()), "{path:?}");
        assert!(tries.iter().all(|t| *t < 5.0), "{tries:?}");
    }

    #[test]
    fn a_slow_pc_ends_up_smooth_and_settles() {
        for (cost, hertz) in [(45.0, 60.0), (30.0, 60.0), (45.0, 144.0), (24.0, 0.0), (22.0, 50.0)] {
            let pc = Pc { cost, hertz };
            let mut g = Governor::new(MEDIUM, MEDIUM);
            let path = pc.play(&mut g, 60.0);
            let calm = path.iter().find(|p| pc.frame(p.1) <= budget(Some(hertz)) * 1.1).expect("llega").0;
            assert!(calm < 45.0, "{cost} ms a {hertz} Hz: tarda {calm} s en ir fluido");
            // En la última media hora apenas se mueve.
            assert!(path.iter().filter(|p| p.0 > 1800.0).count() <= 4, "{cost} ms a {hertz} Hz: {path:?}");
        }
    }

    /// Menús ligeros y deportes que pesan distinto, uno tras otro durante una hora.
    #[test]
    fn going_through_the_menus_does_not_make_it_swing() {
        for (light, heavy) in [(8.0, 21.0), (15.0, 26.0), (4.0, 40.0)] {
            for hertz in [60.0, 0.0] {
                let mut g = Governor::new(MEDIUM, TOP);
                let (mut t, mut moves, mut ups) = (0.0, 0, 0);
                for round in 0..30 {
                    // Menú, partida ligera, menú y partida pesada, con tutorial, juego y resultados.
                    for (cost, playing, seconds) in [(6.0, false, 40.0), (light, true, 8.0), (light, true, 60.0), (6.0, false, 20.0), (heavy, true, 8.0), (heavy, true, 80.0)] {
                        let before = g.rung;
                        g.playing = playing;
                        let mut changed = g.cut();
                        assert!(playing || g.rung <= before, "en un menú no se sube");
                        let end = t + seconds;
                        while t < end {
                            let dt = Pc { cost, hertz }.frame(g.rung);
                            t += dt;
                            let was = g.rung;
                            changed |= g.frame(dt, budget(Some(hertz)));
                            assert!(g.rung <= was, "a mitad de jugada solo se baja");
                        }
                        ups += u32::from(g.rung > before);
                        moves += u32::from(changed && round >= 15);
                    }
                }
                assert!(moves <= 6 && ups <= 8, "{light}/{heavy} ms a {hertz} Hz: {moves} cambios en la segunda media hora, {ups} subidas");
            }
        }
    }

    #[test]
    fn a_hopeless_pc_goes_to_the_bottom_and_does_not_complain() {
        let mut g = Governor::new(MEDIUM, MEDIUM);
        Pc { cost: 300.0, hertz: 60.0 }.play(&mut g, 5.0);
        assert_eq!(g.rung, 0);
    }

    #[test]
    fn a_lone_hitch_changes_nothing() {
        let mut g = Governor::new(MEDIUM, MEDIUM);
        for k in 0..60 * 120 {
            // Un tirón de 120 ms cada cinco segundos, y una carga de dos de vez en cuando.
            let dt = if k % 300 == 299 { 0.12 } else if k % 1700 == 1699 { 2.0 } else { 1.0 / 60.0 };
            assert!(!g.frame(dt, 1.0 / 60.0));
        }
        assert_eq!(g.rung, MEDIUM);
    }

    /// La resolución baja sola; la calidad espera al corte, pero no para siempre.
    #[test]
    fn quality_waits_for_a_cut_and_resolution_does_not() {
        let run = |g: &mut Governor, ms: f32, seconds: f32| { let mut t = 0.0; while t < seconds { t += ms / 1000.0; if g.frame(ms / 1000.0, 1.0 / 60.0) { return Some(t) } } None };
        let mut g = Governor::new(MEDIUM, MEDIUM);
        assert!(run(&mut g, 22.0, 8.0).is_some() && LADDER[g.rung].0 == Quality::Medium);
        let mut g = Governor::new(4, MEDIUM);
        assert!(run(&mut g, 22.0, 8.0).is_none(), "de Media a Baja, no en mitad de la jugada");
        assert!(g.cut() && g.rung == 3);
        let mut g = Governor::new(4, MEDIUM);
        assert!(run(&mut g, 22.0, 13.0).is_some(), "pero si no hay corte, tampoco se queda así");
    }

    #[test]
    fn the_television_sets_the_pace() {
        assert_eq!(budget(None), 1.0 / 60.0);
        assert_eq!(budget(Some(144.0)), 1.0 / 60.0);
        assert_eq!(budget(Some(50.0)), 1.0 / 50.0);
        assert_eq!(budget(Some(0.0)), 1.0 / 60.0);
    }

    #[test]
    fn a_4k_television_is_not_drawn_dot_by_dot() {
        let size = UVec2::new(3840, 2160);
        for q in Quality::ALL {
            let p = Picture { quality: q, ..default() };
            let inner = p.inner(size);
            assert!(inner.as_vec2().element_product() <= q.pixels() * 1.01, "{q:?}: {inner}");
            assert!((inner.x as f32 / inner.y as f32 - 16.0 / 9.0).abs() < 0.01);
        }
        let hd = UVec2::new(1920, 1080);
        assert_eq!(Picture::default().inner(hd), hd, "a 1080p, la Media dibuja todos los puntos");
        assert!(Picture { scale: 0.5, ..default() }.inner(hd) == hd / 2);
    }

    #[test]
    fn each_step_costs_more_than_the_one_below() {
        let cost = |r: usize| Pc { cost: 10.0, hertz: 0.0 }.frame(r);
        assert!((1..LADDER.len()).all(|r| cost(r) > cost(r - 1)));
    }

    #[test]
    fn the_card_says_where_to_start() {
        assert!(first(Card::Shared, "Intel(R) UHD Graphics 620").0 < first(Card::Shared, "Intel(R) Iris(R) Xe Graphics").0);
        assert_eq!(first(Card::Own, "NVIDIA GeForce RTX 3060").1, TOP);
        assert_eq!(first(Card::None, "llvmpipe").0, 0);
    }
}
