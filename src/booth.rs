//! Fotomatón 3D: renderiza a textura retratos de avatares y miniaturas de cada actividad,
//! para usarlos como imágenes en la interfaz sin incluir ningún archivo gráfico.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::camera::RenderTarget;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::{PipelineCache, TextureFormat};
use bevy::render::{Render, RenderApp};

use crate::avatar::{Anim, AvatarSpec, spec};
use crate::catalog::ActivityId;
use crate::geo::*;
use crate::kit::Kit;
use crate::props;
use crate::ui::icons::{self, Icon};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    Portrait(crate::avatar::spec::Look, bool),
    Activity(ActivityId),
}

struct Job {
    key: Key,
    spec: Option<AvatarSpec>,
    image: Handle<Image>,
}

#[derive(Resource, Default)]
pub struct Shots {
    ready: HashMap<Key, Handle<Image>>,
    icons: HashMap<Icon, Handle<Image>>,
    tracks: HashMap<u64, Handle<Image>>,
    queue: VecDeque<Job>,
    /// Fotogramas que faltan y entidades de cada foto en marcha.
    active: Vec<(u32, Vec<Entity>)>,
    lot: u32,
    taken: usize,
}

/// Tamaño de las fotos de las tarjetas: 8:5, con margen para una tele grande.
pub const CARD: UVec2 = UVec2::new(480, 300);

/// Acceso a las imágenes del fotomatón. Pedir una que no existe la encarga.
#[derive(SystemParam)]
pub struct Photos<'w> {
    shots: ResMut<'w, Shots>,
    // El servidor admite imágenes sin acceso exclusivo: así convive con `Kit`.
    assets: Res<'w, AssetServer>,
}

impl Photos<'_> {
    pub fn portrait(&mut self, spec: &AvatarSpec) -> Handle<Image> {
        self.get(Key::Portrait(spec.look_key(), spec.is_michael()), Some(spec), UVec2::splat(192))
    }

    pub fn activity(&mut self, id: ActivityId) -> Handle<Image> {
        self.get(Key::Activity(id), None, CARD)
    }

    /// Icono blanco: el color lo pone quien lo usa (`widgets::glyph`).
    pub fn icon(&mut self, icon: Icon) -> Handle<Image> {
        self.shots.icons.entry(icon).or_insert_with(|| self.assets.add(icons::image(icon))).clone()
    }

    /// Trazado de un minimapa, dibujado una sola vez.
    pub fn track(&mut self, id: u64, pts: &[(f32, f32)]) -> Handle<Image> {
        self.shots.tracks.entry(id).or_insert_with(|| self.assets.add(icons::track(pts))).clone()
    }

    /// Triángulo de forma con tres notas de 0 a 100.
    pub fn radar(&mut self, v: [f32; 3]) -> Handle<Image> {
        let v = v.map(|x| x.clamp(0.0, 100.0).round());
        // Fuera de los números de los minimapas, que son enormes.
        let id = v.iter().fold(7, |k, x| k * 101 + *x as u64);
        self.shots.tracks.entry(id).or_insert_with(|| self.assets.add(icons::radar(v.map(|x| x / 100.0)))).clone()
    }

    fn get(&mut self, key: Key, spec: Option<&AvatarSpec>, size: UVec2) -> Handle<Image> {
        if let Some(h) = self.shots.ready.get(&key) {
            return h.clone();
        }
        let image = self.assets.add(target(size));
        self.shots.ready.insert(key.clone(), image.clone());
        let job = Job { key, spec: spec.cloned(), image: image.clone() };
        // Los retratos se ven en cuanto se piden: pasan delante de las miniaturas.
        if job.spec.is_some() { self.shots.queue.push_front(job) } else { self.shots.queue.push_back(job) }
        image
    }
}

fn target(size: UVec2) -> Image {
    Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None)
}

pub struct BoothPlugin;

impl Plugin for BoothPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shots>()
            .init_resource::<Compiling>()
            .add_systems(Startup, |mut photos: Photos| {
                // Se encargan todas al arrancar, mientras se ve la portada.
                for id in ActivityId::ALL {
                    photos.activity(id);
                }
            })
            .add_systems(Update, process);
        let compiling = app.world().resource::<Compiling>().clone();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(compiling).add_systems(Render, |cache: Res<PipelineCache>, c: Res<Compiling>| {
                c.0.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
            });
        }
    }
}

/// Deja solo los retratos: las capturas que no enseñan tarjetas no las esperan.
#[cfg(test)]
pub fn skip_cards(world: &mut World) {
    world.resource_mut::<Shots>().queue.retain(|j| matches!(j.key, Key::Portrait(..)));
}

/// Fotogramas que se deja encendida cada cámara: margen para subir mallas a la GPU.
const EXPOSURE: u32 = 5;
const PARALLEL: usize = 3;

/// Materiales que la tarjeta gráfica aún está compilando. Una foto hecha antes de tiempo
/// saldría vacía, así que las cámaras esperan.
#[derive(Resource, Clone, Default)]
struct Compiling(Arc<AtomicUsize>);

fn process(mut shots: ResMut<Shots>, compiling: Res<Compiling>, mut waited: Local<u32>, mut kit: Kit) {
    let busy = compiling.0.load(Ordering::Relaxed) > 0;
    *waited = if busy { *waited + 1 } else { 0 };
    // Con un tope, por si algún material no llegase a compilar nunca.
    if !busy || *waited > 900 {
        shots.active.iter_mut().for_each(|a| a.0 = a.0.saturating_sub(1));
    }
    let commands = &mut kit.commands;
    shots.active.retain(|(frames, entities)| {
        let keep = *frames > 0;
        if !keep {
            entities.iter().for_each(|e| commands.entity(*e).despawn());
        }
        keep
    });
    while shots.active.len() < PARALLEL {
        // Una imagen recién encargada tarda un fotograma en existir.
        let Some(next) = shots.queue.iter().position(|j| kit.images.contains(&j.image)) else { break };
        let Some(job) = shots.queue.remove(next) else { break };
        // Cada foto se monta lejos de todo lo demás, en una parcela distinta.
        shots.lot = (shots.lot + 1) % 16;
        let origin = Vec3::new(1000.0 + 400.0 * shots.lot as f32, -900.0, 0.0);
        let entities = stage(&mut kit, origin, &job);
        // Las primeras coinciden con la carga del juego y necesitan más margen.
        let frames = if shots.taken < PARALLEL { 30 } else { EXPOSURE };
        shots.taken += 1;
        shots.active.push((frames, entities));
    }
}

fn camera(kit: &mut Kit, origin: Vec3, eye: Vec3, look: Vec3, fov: f32, image: Handle<Image>, clear: Color, far: f32) -> Entity {
    kit.commands
        .spawn((
            Camera3d::default(),
            Camera { order: -10, clear_color: ClearColorConfig::Custom(clear), ..default() },
            RenderTarget::Image(image.into()),
            Projection::Perspective(PerspectiveProjection { fov, far, ..default() }),
            Tonemapping::None,
            Transform::from_translation(origin + eye).looking_at(origin + look, Vec3::Y),
        ))
        .id()
}

fn stage(kit: &mut Kit, origin: Vec3, job: &Job) -> Vec<Entity> {
    let root = kit.root(Transform::from_translation(origin));
    let mut kids = Vec::new();
    let (eye, look, fov, clear) = match &job.key {
        Key::Portrait(..) => {
            let spec = job.spec.clone().unwrap_or_default();
            kids.push(kit.avatar(&spec, Transform::IDENTITY));
            let y = 1.2 * spec.scale();
            (Vec3::new(0.35, y + 0.12, 3.4), Vec3::new(0.0, y + 0.06, 0.0), 0.36, Color::srgba(1.0, 1.0, 1.0, 0.0))
        }
        Key::Activity(id) => (id.sport().def().poster)(kit, *id, &mut kids),
    };
    kit.adopt(root, &kids);
    let cam = camera(kit, origin, eye, look, fov, job.image.clone(), clear, 180.0);
    vec![root, cam]
}

/// Encuadre de una maqueta: ojo, punto de mira, ángulo y color de fondo.
pub type View = (Vec3, Vec3, f32, Color);

pub fn cast(i: usize) -> AvatarSpec {
    let mut p = spec::presets();
    let n = p.len();
    p.swap_remove(i % n)
}

fn ground(kit: &mut Kit, kids: &mut Vec<Entity>, c: Color) {
    let mut g = Geo::new();
    g.cylinder(Vec3::NEG_Y * 0.2, 60.0, 0.2, 0.01, c);
    let m = kit.mats.toy.clone();
    kids.push(kit.geo(g, &m, Transform::IDENTITY));
}

/// Foto de recurso para una actividad que aún no tiene la suya.
pub fn plain_poster(kit: &mut Kit, c: Color, kids: &mut Vec<Entity>) -> View {
    ground(kit, kids, lighten(c, 0.2));
    kids.push(kit.toy(props::pedestal(1.5, 0.2, c), Transform::IDENTITY));
    kids.push(kit.avatar_playing(&cast(2), Transform::from_xyz(0.0, 0.2, 0.0), Anim::Cheer, 0.4));
    (Vec3::new(0.0, 1.8, 7.2), Vec3::new(0.0, 1.05, 0.0), 0.5, lighten(c, 0.55))
}

impl Shots {
    /// Hay fotos en marcha: el juego va cargado de más.
    pub fn busy(&self) -> bool {
        !self.active.is_empty()
    }
}

impl Photos<'_> {
    pub fn add_image(&mut self, image: Image) -> Handle<Image> {
        self.assets.add(image)
    }
}
