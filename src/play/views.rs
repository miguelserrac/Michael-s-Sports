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
//!
//! Cada vista se dibuja en su propia imagen, con los puntos que diga `pulse::Picture`, y una cámara
//! que solo pinta la interfaz las coloca detrás de ella, ya a la resolución de la ventana. A
//! pantalla entera y sin reducir nada, la cámara de siempre pinta directamente en la ventana.

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

use crate::geo::*;
use crate::pulse::Picture;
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

    /// Esquina de la vista `k`, en partes de la ventana.
    pub fn corner(&self, k: usize) -> Vec2 {
        panes(self.rigs.len()).get(k).map_or(Vec2::ZERO, |r| r.min / CANVAS)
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

/// Adónde va la imagen terminada: la ventana o, en las capturas, una imagen.
#[derive(Resource, Default)]
pub struct Outlet(pub RenderTarget);

impl Outlet {
    /// Sus puntos y cuántos van en cada punto lógico.
    fn size(&self, window: &Window, images: &Assets<Image>) -> (UVec2, f32) {
        match &self.0 {
            RenderTarget::Image(i) => (images.get(&i.handle).map_or(UVec2::ZERO, |m| m.size()), i.scale_factor),
            _ => (window.physical_size(), window.scale_factor()),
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

/// Fondo de la interfaz con las imágenes de las vistas.
#[derive(Component)]
pub struct Panes;

pub fn plugin(app: &mut App) {
    app.init_resource::<Views>()
        .init_resource::<Outlet>()
        .add_systems(OnExit(Screen::Match), |mut v: ResMut<Views>| v.rigs.clear())
        .add_systems(PostUpdate, (keep_private, arrange, film).chain().after(crate::ui::scenery::camera).before(TransformSystems::Propagate));
}

/// Lo que hay montado: dueños de las vistas, puntos de la ventana, puntos por punto lógico y
/// tamaño de la imagen de cada vista (ninguno, si se pinta directamente).
type Layout = (Vec<usize>, UVec2, f32, Vec<UVec2>);

/// Pone y quita cámaras cuando cambia el reparto o los puntos con que se dibuja.
fn arrange(
    mut commands: Commands,
    views: Res<Views>,
    picture: Res<Picture>,
    outlet: Res<Outlet>,
    window: Single<&Window>,
    mut images: ResMut<Assets<Image>>,
    main: Single<(Entity, &mut Camera), With<MainCamera>>,
    old: Query<Entity, Or<(With<ViewCamera>, With<Glass>, With<Frames>, With<Panes>)>>,
    mut shown: Local<Option<Layout>>,
) {
    let owners: Vec<usize> = if views.on() { views.rigs.iter().map(|r| r.0).take(4).collect() } else { vec![] };
    let (size, factor) = outlet.size(&window, &images);
    // Minimizada no hay nada que dibujar.
    if size.min_element() == 0 {
        return;
    }
    let rects = panes(owners.len());
    let whole = picture.inner(size);
    let sizes: Vec<UVec2> = if owners.is_empty() && whole == size { vec![] } else { rects.iter().map(|r| (whole.as_vec2() * r.size() / CANVAS).round().as_uvec2().max(UVec2::ONE)).collect() };
    let want = Some((owners.clone(), size, factor, sizes.clone()));
    if *shown == want && !outlet.is_changed() {
        return;
    }
    *shown = want;
    old.iter().for_each(|e| commands.entity(e).despawn());
    let (main, mut camera) = main.into_inner();
    // A pantalla entera ve también lo que es solo de alguien.
    commands.entity(main).insert(if owners.is_empty() { RenderLayers::from_layers(&[0, layer(0)]) } else { RenderLayers::layer(0) });
    if sizes.is_empty() {
        camera.is_active = true;
        commands.entity(main).insert((IsDefaultUiCamera, outlet.0.clone()));
        return;
    }
    commands.entity(main).remove::<IsDefaultUiCamera>();
    let shots: Vec<Handle<Image>> = sizes.iter().map(|s| images.add(Image::new_target_texture(s.x, s.y, TextureFormat::Rgba8UnormSrgb, None))).collect();
    // Con otra escala, cada vista mide lo mismo que su hueco: los rótulos anclados al mundo caen en
    // su sitio sin saber nada de esto.
    let target = |k: usize| RenderTarget::Image(ImageRenderTarget { handle: shots[k].clone(), scale_factor: sizes[k].x as f32 * factor / (size.x as f32 * rects[k].width() / CANVAS.x) });
    // Con tres, la de siempre ocupa el hueco que sobra; con dos o cuatro, descansa.
    camera.is_active = owners.is_empty() || owners.len() == 3;
    commands.entity(main).insert(if camera.is_active { target(owners.len()) } else { outlet.0.clone() });
    for k in 0..owners.len() {
        let mut e = commands.entity(main);
        let mut copy = e.clone_and_spawn_with_opt_out(|b| {
            b.deny::<(MainCamera, IsDefaultUiCamera)>();
        });
        copy.insert((ViewCamera(k), target(k), RenderLayers::from_layers(&[0, layer(k)]), Camera { order: 1 + k as isize, ..default() }));
    }
    // Sin capas y mirando a un punto fuera de la isla: así no busca qué objetos vería ni, para el
    // sol, cuáles le darían sombra. La interfaz no usa ni su proyección ni su sitio.
    let nowhere = (Transform::from_xyz(0.0, -9000.0, 0.0), Projection::Orthographic(OrthographicProjection { scale: 1e-4, ..OrthographicProjection::default_2d() }));
    commands.spawn((Glass, IsDefaultUiCamera, RenderLayers::none(), nowhere, Camera2d, Camera { order: 20, clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() }, Msaa::Off, outlet.0.clone()));
    commands
        .spawn((Panes, Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, GlobalZIndex(i32::MIN)))
        .with_children(|p| {
            for (r, image) in rects.iter().zip(shots) {
                let part = |v: f32, of: f32| Val::Percent(100.0 * v / of);
                p.spawn((
                    ImageNode { image, image_mode: NodeImageMode::Stretch, ..default() },
                    Node { position_type: PositionType::Absolute, left: part(r.min.x, CANVAS.x), top: part(r.min.y, CANVAS.y), width: part(r.width(), CANVAS.x), height: part(r.height(), CANVAS.y), ..default() },
                ));
            }
        });
    if owners.is_empty() {
        return;
    }
    // El nombre de cada uno va en su tarjeta (`hud`).
    let frames = canvas(&mut commands, 1, |p| {
        let bar = |p: &mut Ui, x: f32, y: f32, w: f32, h: f32| {
            p.spawn((Node { border_radius: BorderRadius::MAX, ..at(x, y, w, h) }, BackgroundColor(Color::WHITE), BoxShadow::new(alpha(NIGHT, 0.35), px(0.0), px(0.0), px(1.0), px(8.0))));
        };
        bar(p, CANVAS.x / 2.0 - 3.0, -20.0, 6.0, CANVAS.y + 40.0);
        if owners.len() > 2 {
            bar(p, -20.0, CANVAS.y / 2.0 - 3.0, CANVAS.x + 40.0, 6.0);
        }
    });
    commands.entity(frames).insert(Frames);
}

/// Mueve la cámara de cada vista y la ajusta a la forma de su hueco.
fn film(
    time: Res<Time>,
    mut views: ResMut<Views>,
    outlet: Res<Outlet>,
    window: Single<&Window>,
    images: Res<Assets<Image>>,
    mut cams: Query<(&ViewCamera, &mut Transform, &mut Projection), Without<MainCamera>>,
    looks: Query<(Ref<bevy::core_pipeline::tonemapping::Tonemapping>, Option<Ref<DistanceFog>>), With<MainCamera>>,
    mut commands: Commands,
    entities: Query<Entity, With<ViewCamera>>,
) {
    if !views.on() {
        return;
    }
    let split = panes(views.rigs.len());
    let size = outlet.size(&window, &images).0.as_vec2();
    for (v, mut t, mut lensed) in &mut cams {
        let Some((_, rig)) = views.bypass_change_detection().rigs.get_mut(v.0) else { continue };
        let (at, fov) = pose(rig, &time);
        *t = at;
        let r = split[v.0].size() / CANVAS * size;
        lens(&mut lensed, fov, r.x / r.y.max(1.0));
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
