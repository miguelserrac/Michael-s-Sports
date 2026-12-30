//! Pantalla dividida: hasta cuatro vistas, cada una con su cámara y su dueño.
//!
//! Un deporte pide `Cameras` y no tiene que saber cuántas hay: con una sola, `rig(i)` es la cámara
//! de siempre; al dividir, cada persona tiene la suya.
//!
//! ```ignore
//! fn setup(mut cams: Cameras, …) { cams.split(&court.people()); }      // una vista por persona
//! fn play(mut cams: Cameras, …) {
//!     for i in cams.owners() { cams.rig(i).aim(ojo, mira, 0.9); }        // persigue a cada una
//!     let r = cams.rect(i);                                              // su trozo del lienzo, para el marcador
//!     cams.join();                                                       // una sola, para el final
//! }
//! ```
//!
//! Con tres personas, el cuarto hueco es la cámara de siempre: la de la tele (`cams.main`), que
//! conviene mover siguiendo la carrera desde fuera. Con más de cuatro, solo se ven las primeras.

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{CameraOutputMode, Viewport};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::BlendState;

use crate::geo::*;
use crate::state::*;
use crate::ui::canvas;
use crate::ui::scenery::{CameraRig, MainCamera, lens, pose};
use crate::ui::widgets::*;

/// Las vistas de cada persona. Vacío: una sola cámara para todos.
#[derive(Resource, Default)]
pub struct Views {
    rigs: Vec<(usize, CameraRig)>,
    /// Apartadas un momento, para una repetición a pantalla completa.
    aside: bool,
}

impl Views {
    /// ¿Está partida la pantalla?
    pub fn on(&self) -> bool {
        self.rigs.len() > 1 && !self.aside
    }

    /// Aparta las vistas, o las devuelve, sin tocar sus cámaras.
    pub fn aside(&mut self, on: bool) {
        if self.aside != on {
            self.aside = on;
        }
    }

    pub fn count(&self) -> usize {
        self.rigs.len()
    }

    /// ¿Tiene este jugador su propia vista?
    pub fn owns(&self, player: usize) -> bool {
        self.rigs.iter().take(4).any(|r| r.0 == player)
    }

    /// Trozo del lienzo (1280×720) de una persona.
    pub fn rect(&self, player: usize) -> Rect {
        let k = self.rigs.iter().position(|r| r.0 == player);
        match k {
            Some(k) if self.on() => panes(self.rigs.len())[k],
            _ => Rect::from_corners(Vec2::ZERO, CANVAS),
        }
    }
}

/// Reparto del lienzo entre `n` vistas. Con tres sale un cuarto hueco: el de la cámara de la tele.
pub fn panes(n: usize) -> Vec<Rect> {
    let half = CANVAS / 2.0;
    let quad = |k: usize| Rect::from_corners(half * vec2((k % 2) as f32, (k / 2) as f32), half * vec2((k % 2) as f32 + 1.0, (k / 2) as f32 + 1.0));
    match n {
        0 | 1 => vec![Rect::from_corners(Vec2::ZERO, CANVAS)],
        2 => vec![Rect::new(0.0, 0.0, half.x, CANVAS.y), Rect::new(half.x, 0.0, CANVAS.x, CANVAS.y)],
        _ => (0..4).map(quad).collect(),
    }
}

/// Las cámaras de una actividad.
#[derive(SystemParam)]
pub struct Cameras<'w> {
    pub main: ResMut<'w, CameraRig>,
    views: ResMut<'w, Views>,
}

impl Cameras<'_> {
    /// Una vista para cada jugador de la lista. Con uno o ninguno, no se parte nada.
    pub fn split(&mut self, players: &[usize]) {
        self.views.rigs = players.iter().take(4).map(|i| (*i, CameraRig::default())).collect();
    }

    /// Vuelve a una sola vista.
    pub fn join(&mut self) {
        if !self.views.rigs.is_empty() {
            self.views.rigs.clear();
        }
    }

    pub fn on(&self) -> bool {
        self.views.on()
    }

    /// Pantalla entera por un momento (con la cámara `main`), sin perder las vistas.
    pub fn aside(&mut self, on: bool) {
        // Sin tocar el recurso si ya está así: cada cambio redibuja el marcador.
        if self.views.aside != on {
            self.views.aside(on);
        }
    }

    /// Quién tiene vista propia. Si no se ha partido, quien se pidió.
    pub fn owners(&self) -> Vec<usize> {
        self.views.rigs.iter().map(|r| r.0).collect()
    }

    /// La cámara de un jugador; la de todos si no tiene una suya.
    pub fn rig(&mut self, player: usize) -> &mut CameraRig {
        if self.views.on() && self.views.rigs.iter().any(|r| r.0 == player) {
            return self.views.rigs.iter_mut().find(|r| r.0 == player).map(|r| &mut r.1).expect("acaba de estar");
        }
        &mut self.main
    }

    /// Trozo del lienzo de un jugador.
    pub fn rect(&self, player: usize) -> Rect {
        self.views.rect(player)
    }

    /// Todas las cámaras, para sacudirlas o cambiarles la rapidez a la vez.
    pub fn each(&mut self) -> impl Iterator<Item = &mut CameraRig> {
        std::iter::once(&mut *self.main).chain(self.views.rigs.iter_mut().map(|r| &mut r.1))
    }
}

/// Algo de la escena que solo ve la persona de ese número: su flecha, su mira, sus rayas de velocidad.
/// Sin partir la pantalla se ve siempre.
#[derive(Component)]
pub struct Only(pub usize);

/// Capa de la vista `k`. La 0 es la de todo lo demás.
fn layer(k: usize) -> usize {
    8 + k
}

/// Lugar de una persona entre las vistas, para sus rótulos; nada, si la pantalla está entera.
pub fn slot(people: &[usize], i: usize) -> Option<usize> {
    (people.len() > 1).then(|| people.iter().position(|p| *p == i)).flatten()
}

fn keep_private(mut commands: Commands, views: Res<Views>, only: Query<(Entity, &Only, Option<&RenderLayers>)>) {
    for (e, o, now) in &only {
        let k = views.rigs.iter().position(|r| r.0 == o.0);
        // Quien se ha ido se queda sin vista, y lo suyo, sin capa que lo pinte.
        let want = RenderLayers::layer(match k { Some(k) => layer(k), None if views.rigs.is_empty() => layer(0), None => 31 });
        if now != Some(&want) {
            commands.entity(e).insert(want);
        }
    }
}

/// Cámara de una vista: su lugar en `Views::rigs`.
#[derive(Component)]
pub struct ViewCamera(pub usize);

/// Cámara que solo pinta la interfaz, por encima de todas las vistas.
#[derive(Component)]
struct Glass;

/// Marcos entre las vistas.
#[derive(Component)]
struct Frames;

pub fn plugin(app: &mut App) {
    app.init_resource::<Views>()
        .add_systems(OnExit(Screen::Match), |mut v: ResMut<Views>| v.rigs.clear())
        .add_systems(PostUpdate, (keep_private, arrange, film, wipe).chain().after(crate::ui::scenery::camera).before(TransformSystems::Propagate));
}

/// Pone y quita cámaras cuando cambia el reparto.
fn arrange(
    mut commands: Commands,
    views: Res<Views>,
    main: Single<(Entity, &RenderTargetOf, &mut Camera), With<MainCamera>>,
    old: Query<Entity, Or<(With<ViewCamera>, With<Glass>, With<Frames>)>>,
    mut shown: Local<Vec<usize>>,
) {
    let want: Vec<usize> = if views.on() { views.rigs.iter().map(|r| r.0).collect() } else { vec![] };
    if *shown == want {
        return;
    }
    old.iter().for_each(|e| commands.entity(e).despawn());
    let (main, target, mut camera) = main.into_inner();
    if want.is_empty() {
        camera.viewport = None;
        camera.is_active = true;
        commands.entity(main).insert((IsDefaultUiCamera, RenderLayers::from_layers(&[0, layer(0)])));
        *shown = want;
        return;
    }
    // Con tres, la de siempre ocupa el hueco que sobra; con dos o cuatro, descansa.
    camera.is_active = want.len() == 3;
    commands.entity(main).remove::<IsDefaultUiCamera>().insert(RenderLayers::layer(0));
    for k in 0..want.len() {
        let mut e = commands.entity(main);
        let mut copy = e.clone_and_spawn_with_opt_out(|b| {
            b.deny::<(MainCamera, IsDefaultUiCamera)>();
        });
        // Limpia la ventana la primera que pinta.
        let clear_color = if k == 0 && want.len() != 3 { ClearColorConfig::Default } else { ClearColorConfig::None };
        copy.insert((ViewCamera(k), RenderLayers::from_layers(&[0, layer(k)]), Camera { order: 1 + k as isize, clear_color, ..default() }));
    }
    // Pinta sobre transparente y se suma a lo que ya hay.
    let output_mode = CameraOutputMode::Write { blend_state: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), clear_color: ClearColorConfig::None };
    commands.spawn((Glass, IsDefaultUiCamera, Camera2d, Camera { order: 20, clear_color: ClearColorConfig::None, output_mode, ..default() }, Msaa::Off, target.clone()));
    // El nombre de cada uno va en su tarjeta (`hud`).
    let frames = canvas(&mut commands, 1, |p| {
        let bar = |p: &mut Ui, x: f32, y: f32, w: f32, h: f32| {
            p.spawn((Node { border_radius: BorderRadius::MAX, ..at(x, y, w, h) }, BackgroundColor(Color::WHITE), BoxShadow::new(alpha(NIGHT, 0.35), px(0.0), px(0.0), px(1.0), px(8.0))));
        };
        bar(p, CANVAS.x / 2.0 - 3.0, -20.0, 6.0, CANVAS.y + 40.0);
        if want.len() > 2 {
            bar(p, -20.0, CANVAS.y / 2.0 - 3.0, CANVAS.x + 40.0, 6.0);
        }
    });
    commands.entity(frames).insert(Frames);
    *shown = want;
}

/// Sin suavizado de bordes, la interfaz comparte lienzo con las vistas y no debe borrarlo; con él,
/// tiene el suyo, y sin limpiarlo cada rótulo que se mueve dejaría un rastro.
fn wipe(main: Single<&Msaa, With<MainCamera>>, mut glass: Query<&mut Camera, With<Glass>>) {
    let own = **main != Msaa::Off;
    for mut c in &mut glass {
        if matches!(c.clear_color, ClearColorConfig::None) == own {
            c.clear_color = if own { ClearColorConfig::Custom(Color::NONE) } else { ClearColorConfig::None };
        }
    }
}

/// Alias para leer el destino de la cámara principal: en las capturas es una imagen.
type RenderTargetOf = bevy::camera::RenderTarget;

/// Mueve la cámara de cada vista y la ajusta a su trozo de ventana.
fn film(
    time: Res<Time>,
    mut views: ResMut<Views>,
    mut cams: Query<(&ViewCamera, &mut Camera, &mut Transform, &mut Projection), Without<MainCamera>>,
    mut main: Single<(&mut Camera, &mut Projection), With<MainCamera>>,
    looks: Query<(Ref<bevy::core_pipeline::tonemapping::Tonemapping>, Option<Ref<DistanceFog>>), With<MainCamera>>,
    mut commands: Commands,
    entities: Query<Entity, With<ViewCamera>>,
) {
    if !views.on() {
        return;
    }
    let n = views.rigs.len();
    let split = panes(n);
    let Some(size) = main.0.physical_target_size() else { return };
    let port = |r: Rect| {
        let (a, b) = ((r.min / CANVAS * size.as_vec2()).round().as_uvec2(), (r.max / CANVAS * size.as_vec2()).round().as_uvec2());
        Viewport { physical_position: a, physical_size: (b - a).max(UVec2::ONE), ..default() }
    };
    let aspect = |r: Rect| (r.width() / CANVAS.x * size.x as f32) / (r.height() / CANVAS.y * size.y as f32).max(1.0);
    for (v, mut cam, mut t, mut lensed) in &mut cams {
        let Some((_, rig)) = views.bypass_change_detection().rigs.get_mut(v.0) else { continue };
        cam.viewport = Some(port(split[v.0]));
        let (at, fov) = pose(rig, &time);
        *t = at;
        lens(&mut lensed, fov, aspect(split[v.0]));
    }
    if n == 3 {
        main.0.viewport = Some(port(split[3]));
    }
    // La luz del día es la misma en todas.
    if let Ok((tone, fog)) = looks.single() {
        for e in &entities {
            commands.entity(e).insert(*tone);
            if let Some(f) = &fog {
                commands.entity(e).insert((**f).clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panes_cover_the_screen_without_overlap() {
        for n in 1..=4 {
            let p = panes(n);
            let area: f32 = p.iter().map(|r| r.width() * r.height()).sum();
            assert!((area - CANVAS.x * CANVAS.y).abs() < 1.0 && p.len() >= n);
            for (i, a) in p.iter().enumerate() {
                assert!(p[i + 1..].iter().all(|b| a.intersect(*b).is_empty()));
            }
        }
    }
}
