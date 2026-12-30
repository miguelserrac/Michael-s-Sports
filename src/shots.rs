//! Capturas de cada pantalla con el motor gráfico real y sin ventana, para revisar el
//! aspecto a ojo. No se ejecuta con el resto de pruebas:
//!
//! `SHOTS=/tmp/capturas cargo test shots -- --ignored --nocapture [filtro]`

use std::path::PathBuf;
use std::time::Duration;

use bevy::camera::RenderTarget;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;

use crate::avatar::{AvatarSpec, spec};
use crate::catalog::ActivityId;
use crate::geo::Geo;
use crate::island::quality::Quality;
use crate::kit::Kit;
use crate::play::{Match, Phase};
use crate::state::*;
use crate::training::Drill;
use crate::textures::Tex;
use crate::ui::scenery::MainCamera;
use crate::ui::{Activate, UiAction};

/// Cámara que debe seguir apagada.
#[derive(Component)]
struct Off;

pub struct Studio {
    pub app: App,
    target: Handle<Image>,
    folder: PathBuf,
    only: Option<String>,
}

impl Studio {
    pub fn new() -> Self {
        let mut app = App::new();
        app.add_plugins(
            DefaultPlugins
                .build()
                .disable::<bevy::winit::WinitPlugin>()
                .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() }),
        )
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 20.0)));
        crate::build(&mut app, None);
        // Para `isla-coste`: los triángulos de cada malla solo los sabe el lado que dibuja.
        app.sub_app_mut(bevy::render::RenderApp).add_systems(bevy::render::Render, |meshes: Res<bevy::render::render_asset::RenderAssets<bevy::render::mesh::RenderMesh>>| {
            let count = |m: &bevy::render::mesh::RenderMesh| match m.buffer_info {
                bevy::render::mesh::RenderMeshBufferInfo::Indexed { count, .. } => count / 3,
                _ => m.vertex_count / 3,
            };
            *TRIANGLES.lock().unwrap() = meshes.iter().map(|(id, m)| (id, count(m))).collect();
        });
        app.finish();
        app.cleanup();
        let image = Image::new_target_texture(1280, 720, TextureFormat::Rgba8UnormSrgb, None);
        let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        app.update();
        let world = app.world_mut();
        let cam = world.query_filtered::<Entity, With<MainCamera>>().single(world).unwrap();
        world.entity_mut(cam).insert(RenderTarget::Image(target.clone().into()));
        let folder = PathBuf::from(std::env::var("SHOTS").unwrap_or("target/shots".into()));
        std::fs::create_dir_all(&folder).unwrap();
        let only = std::env::var("ONLY").ok();
        // Las fotos de las tarjetas tardan casi un minuto: solo se hacen si se van a ver.
        let cards = ["sports", "activities", "setup"];
        if only.as_ref().is_some_and(|o| !o.split(',').any(|o| cards.iter().any(|c| o.contains(c) || c.contains(o)))) {
            crate::booth::skip_cards(app.world_mut());
        }
        Self { app, target, folder, only }
    }

    pub fn wants(&self, name: &str) -> bool {
        self.only.as_ref().is_none_or(|o| o.split(',').any(|o| name.contains(o)))
    }

    pub fn run(&mut self, seconds: f32) {
        // Dibujar por software es lento: las cámaras solo se encienden al hacer la foto.
        // Las del fotomatón, que van por debajo de cero, siguen a lo suyo.
        self.frames((seconds * 20.0) as usize, false);
    }

    fn frames(&mut self, n: usize, on: bool) {
        for _ in 0..n {
            self.app.world_mut().run_system_once(move |mut q: Query<(&mut Camera, Has<MainCamera>), Without<Off>>, views: Res<crate::play::views::Views>| {
                // Con la pantalla dividida, la principal solo trabaja si le toca un hueco.
                let rests = views.on() && views.count() != 3;
                q.iter_mut().filter(|(c, _)| c.order >= 0).for_each(|(mut c, main)| c.is_active = on && !(main && rests))
            }).unwrap();
            self.app.update();
        }
    }

    pub fn act(&mut self, a: UiAction) {
        self.app.world_mut().write_message(Activate(a));
        self.run(0.2);
    }

    pub fn snap(&mut self, name: &str) {
        let path = self.folder.join(format!("{name}.png"));
        std::fs::remove_file(&path).ok();
        self.frames(3, true);
        self.app.world_mut().spawn(Screenshot::image(self.target.clone())).observe(save_to_disk(path.clone()));
        for _ in 0..200 {
            self.app.update();
            if path.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("sin captura de {name}");
    }
}

impl Studio {
    /// Monta algo lejos de la escena y lo fotografía con su propia cámara.
    pub fn stage(&mut self, name: &str, eye: Vec3, look: Vec3, fov: f32, build: impl Fn(&mut Kit) -> Vec<Entity> + Send + Sync + 'static) {
        let sky = Color::srgb(0.75, 0.86, 0.95);
        self.diorama(name, move |kit| (build(kit), (eye, look, fov, sky)));
    }

    /// Lo mismo, pero el decorado trae puesta su propia cámara, como las miniaturas.
    pub fn diorama(&mut self, name: &str, build: impl Fn(&mut Kit) -> (Vec<Entity>, crate::booth::View) + Send + Sync + 'static) {
        if !self.wants(name) {
            return;
        }
        // Donde las monta `booth.rs`: ahí el sombreador sabe que es una miniatura.
        let far = Vec3::new(1000.0, -900.0, 900.0);
        let target = self.target.clone();
        let world = self.app.world_mut();
        let ids = world
            .run_system_once(move |mut kit: Kit, mut main: Single<(Entity, &mut Camera), With<MainCamera>>| {
                main.1.is_active = false;
                kit.commands.entity(main.0).insert(Off);
                let (kids, (eye, look, fov, sky)) = build(&mut kit);
                let root = kit.root(Transform::from_translation(far));
                kit.adopt(root, &kids);
                let cam = kit.commands.spawn((
                    Camera3d::default(),
                    Camera { clear_color: ClearColorConfig::Custom(sky), ..default() },
                    RenderTarget::Image(target.clone().into()),
                    Projection::Perspective(PerspectiveProjection { fov, ..default() }),
                    Tonemapping::AcesFitted,
                    Transform::from_translation(far + eye).looking_at(far + look, Vec3::Y),
                )).id();
                [root, cam]
            })
            .unwrap();
        self.run(1.0);
        self.snap(name);
        let world = self.app.world_mut();
        ids.into_iter().for_each(|e| { world.despawn(e); });
        world.run_system_once(|mut c: Commands, main: Single<Entity, With<MainCamera>>| { c.entity(*main).remove::<Off>(); }).unwrap();
    }
}

fn floor(kit: &mut Kit, t: Tex) -> Entity {
    let mut g = Geo::new();
    g.tex(t).cylinder(Vec3::NEG_Y * 0.2, 12.0, 0.2, 0.01, Color::WHITE);
    kit.toy(g, Transform::IDENTITY)
}

fn avatars(s: &mut Studio) {
    let eye = Vec3::new(0.0, 1.3, 7.2);
    s.stage("cast", eye, Vec3::Y * 0.95, 0.42, |kit| {
        let mut v = vec![floor(kit, Tex::Grass)];
        for (i, p) in spec::presets().iter().enumerate() {
            v.push(kit.avatar(p, Transform::from_xyz(((i % 8) as f32 - 3.5) * 0.66, 0.0, if i < 8 { 0.6 } else { -1.6 })));
        }
        v
    });
    // La segunda mitad del reparto, delante; y las prendas de cada ropa, en Chico y en Chica.
    s.stage("cast-b", eye, Vec3::Y * 0.95, 0.42, |kit| {
        let mut v = vec![floor(kit, Tex::Grass)];
        for (i, p) in spec::presets()[8..].iter().enumerate() {
            v.push(kit.avatar(p, Transform::from_xyz((i as f32 - 3.5) * 0.66, 0.0, 0.6)));
        }
        v
    });
    s.stage("cast-wear", Vec3::new(0.0, 1.25, 7.0), Vec3::new(0.0, 0.92, 0.0), 0.40, |kit| {
        let mut v = vec![floor(kit, Tex::Sand)];
        for i in 0..8u8 {
            let girl = i >= 4;
            let p = AvatarSpec { skin: i % 6, hair: if girl { [7, 10, 11, 5][i as usize - 4] } else { [1, 9, 2, 16][i as usize] }, hair_color: i, body: girl.into(), outfit: [0, 1, 2, 10, 3, 9, 8, 4][i as usize], cut: [0, 0, 2, 1, 4, 3, 3, 1][i as usize], height: 3, ..default() };
            v.push(kit.avatar(&p, Transform::from_xyz((i as f32 - 3.5) * 0.66, 0.0, 0.6).with_rotation(Quat::from_rotation_y([0.0, 0.6, -0.5, 2.7][i as usize % 4]))));
        }
        v
    });
    s.stage("faces", Vec3::new(0.0, 1.55, 3.0), Vec3::Y * 1.5, 0.42, |kit| {
        [AvatarSpec::michael()].iter().chain(&[1, 3, 9, 10].map(|i| spec::presets()[i].clone())).enumerate()
            .map(|(i, p)| kit.avatar(&AvatarSpec { height: 2, ..p.clone() }, Transform::from_xyz((i as f32 - 2.0) * 0.5, 0.0, 0.0).with_rotation(Quat::from_rotation_y((i as f32 - 2.0) * 0.25))))
            .collect()
    });
    crate::avatar::sheet::sheets(s);
    crate::gear::sheets(s);
    crate::play::crowd::sheets(s);
    crate::play::fx::sheets(s);
    crate::play::tutorial::demo::sheets(s);
    crate::avatar::dog::sheets(s);
}

#[test]
#[ignore = "necesita una tarjeta gráfica o un controlador por software"]
fn shots() {
    let mut s = Studio::new();
    s.run(0.5);
    avatars(&mut s);
    posters(&mut s);
    menus(&mut s);
    // Después de los menús, porque estas apagan su fondo.
    island(&mut s);
    sights(&mut s);
    cost(&mut s);
    views(&mut s);
    pieces(&mut s);
    finales(&mut s);
    activities(&mut s);
}

/// `hud-0` a `hud-2`: las piezas del marcador; `hud-split-2` a `-4`, con la pantalla partida.
fn pieces(s: &mut Studio) {
    let sets = [("hud-0", 8, 0), ("hud-1", 4, 0), ("hud-2", 5, 0), ("hud-split-2", 4, 2), ("hud-split-3", 8, 3), ("hud-split-4", 8, 4)];
    for (k, (name, players, split)) in sets.into_iter().enumerate() {
        if !s.wants(name) {
            continue;
        }
        s.app.world_mut().resource_mut::<Lobby>().choose(ActivityId::TenFrames);
        s.app.world_mut().resource_mut::<Lobby>().players = players;
        s.act(UiAction::Start);
        s.act(UiAction::Begin);
        s.run(4.5);
        s.app
            .world_mut()
            .run_system_once(move |mut cams: crate::play::Cameras, mut hud: ResMut<crate::play::hud::Hud>| {
                let people: Vec<usize> = (0..split).collect();
                if split > 1 {
                    cams.split(&people);
                    for i in cams.owners() {
                        cams.rig(i).cut_to(Vec3::new(i as f32 - 1.5, 2.2, 5.0), Vec3::new(0.0, 1.0, 0.0), 0.8);
                    }
                }
                crate::play::hud::samples(&mut hud, k.min(3), &people);
            })
            .unwrap();
        s.run(0.8);
        s.snap(name);
        s.act(UiAction::ExitToMenu);
        s.run(0.3);
    }
}

/// `views-2`, `views-3` y `views-4`: la pantalla dividida, con la escena de la primera actividad.
fn views(s: &mut Studio) {
    for n in 2..=4usize {
        let name = format!("views-{n}");
        if !s.wants(&name) {
            continue;
        }
        s.app.world_mut().resource_mut::<Lobby>().choose(ActivityId::TenFrames);
        s.app.world_mut().resource_mut::<Lobby>().players = 4;
        s.act(UiAction::Start);
        s.act(UiAction::Begin);
        s.run(4.0);
        s.app
            .world_mut()
            .run_system_once(move |mut cams: crate::play::Cameras| {
                cams.split(&(0..n).collect::<Vec<_>>());
                for i in cams.owners() {
                    let a = i as f32 * 1.3;
                    cams.rig(i).cut_to(Vec3::new(a.sin() * 5.0, 2.2, 1.0 + a.cos() * 5.0), Vec3::new(0.0, 1.0, 0.0), 0.8);
                }
            })
            .unwrap();
        s.run(0.5);
        s.snap(&name);
        s.act(UiAction::ExitToMenu);
        s.run(0.3);
    }
}

/// Vistas de la isla, sin interfaz: `isla-<nombre>`, y con `TIME=1` o `TIME=2`, al atardecer o de
/// noche (`isla-<nombre>-1`…).
fn island(s: &mut Studio) {
    use crate::island::{self, views::VIEWS};
    let time = std::env::var("TIME").ok().and_then(|t| t.parse::<usize>().ok()).unwrap_or(0) % 3;
    if !VIEWS.iter().any(|v| s.wants(&format!("isla-{}", v.name))) || s.only.is_none() {
        return;
    }
    bare(s);
    for v in VIEWS {
        let name = format!("isla-{}", v.name);
        if !s.wants(&name) {
            continue;
        }
        let world = s.app.world_mut();
        world.resource_mut::<crate::sky::Mood>().cut(Daytime::ALL[time].look());
        match v.at {
            Some(sport) => island::settle(world, Some(sport)),
            None => island::settle(world, None),
        }
        world.resource_mut::<crate::ui::scenery::CameraRig>().cut_to(v.eye.into(), v.look.into(), v.fov);
        s.run(0.3);
        s.snap(&if time == 0 { name } else { format!("{name}-{time}") });
    }
}

/// Triángulos de cada malla.
static TRIANGLES: std::sync::Mutex<Vec<(AssetId<Mesh>, u32)>> = std::sync::Mutex::new(Vec::new());

/// `isla-coste`: lo que cuesta cada vista cargada, en triángulos, lotes (malla y material
/// distintos: las copias van juntas) y milisegundos de esta máquina, que dibuja por software.
fn cost(s: &mut Studio) {
    use crate::island::{self, views::VIEWS};
    use bevy::camera::visibility::CascadesVisibleEntities;
    if s.only.is_none() || !s.wants("isla-coste") {
        return;
    }
    let clock = |s: &mut Studio, on: bool| { let t = std::time::Instant::now(); s.frames(8, on); t.elapsed().as_secs_f32() / 8.0 * 1000.0 };
    for screen in [Screen::Title, Screen::Avatars] {
        s.act(UiAction::Goto(screen));
        s.run(3.0);
        s.frames(4, true);
        println!("coste {screen:?}: {:.0} ms", clock(s, true));
    }
    bare(s);
    let which = std::env::var("VISTAS").unwrap_or("sur,bahia,pueblo,rio".into());
    let quality = [Quality::Low, Quality::Medium, Quality::High][var_number("CALIDAD").unwrap_or(1) % 3];
    s.app.world_mut().resource_mut::<crate::music::Settings>().quality = quality;
    let views: Vec<_> = VIEWS.iter().filter(|v| which.split(',').any(|w| w == v.name)).collect();
    println!("calidad {}", quality.label());
    for (v, hidden) in views.iter().map(|v| (*v, false)).chain(views.first().map(|v| (*v, true))) {
        let world = s.app.world_mut();
        world.resource_mut::<crate::sky::Mood>().cut(crate::sky::Look::ISLE);
        island::settle(world, v.at);
        if hidden { island::hide(world) }
        world.resource_mut::<crate::ui::scenery::CameraRig>().cut_to(v.eye.into(), v.look.into(), v.fov);
        s.frames(4, true);
        let drawn = clock(s, true);
        // La imagen que queda en camino no cuenta para la siguiente medida.
        s.frames(3, false);
        let idle = clock(s, false);
        s.frames(3, true);
        let sizes: std::collections::HashMap<_, _> = TRIANGLES.lock().unwrap().iter().copied().collect();
        let world = s.app.world_mut();
        let main: Vec<Entity> = world.query_filtered::<&bevy::camera::visibility::VisibleEntities, With<MainCamera>>().single(world).unwrap().entities.values().flatten().copied().collect();
        let shade: Vec<Entity> = world.query::<&CascadesVisibleEntities>().iter(world).flat_map(|c| c.entities.values().flatten().flat_map(|v| v.entities.iter().copied())).collect();
        let tally = |world: &mut World, list: &[Entity]| {
            let mut lots: std::collections::HashMap<AssetId<Mesh>, (u32, u32, Vec3)> = default();
            for e in list {
                let Some(m) = world.get::<Mesh3d>(*e) else { continue };
                let at = v.at.map_or(Transform::IDENTITY, |s| island::venue(s).transform()) * world.get::<GlobalTransform>(*e).unwrap().compute_transform();
                let k = lots.entry(m.id()).or_default();
                *k = (k.0 + 1, k.1 + sizes.get(&m.id()).copied().unwrap_or(0), at.translation);
            }
            let total: u32 = lots.values().map(|l| l.1).sum();
            let mut top: Vec<(u32, u32, Vec3)> = lots.values().copied().collect();
            top.sort_by_key(|l| std::cmp::Reverse(l.1));
            (list.len(), lots.len(), total / 1000, top.into_iter().take(12).map(|(n, t, p)| format!("{n}x{} en {:.0},{:.0}", t / n, p.x, p.z)).collect::<Vec<_>>().join(" "))
        };
        println!("coste {}{}: imagen {:?} | sombras {:?} | {drawn:.0} ms dibujando, {idle:.1} ms sin dibujar", v.name, if hidden { " sin isla" } else { "" }, tally(world, &main), tally(world, &shade));
    }
}

/// Los 80 rincones de cerca: `isla-rincon-00` a `isla-rincon-79`, los que salgan a esa hora.
fn sights(s: &mut Studio) {
    use crate::island::{self, sights::SIGHTS};
    let time = Daytime::ALL[std::env::var("TIME").ok().and_then(|t| t.parse::<usize>().ok()).unwrap_or(0) % 3];
    for (i, sight) in SIGHTS.iter().enumerate() {
        let name = format!("isla-rincon-{i:02}");
        if !s.wants(&name) || s.only.is_none() || !sight.when.at(time) {
            continue;
        }
        bare(s);
        let world = s.app.world_mut();
        world.resource_mut::<crate::sky::Mood>().cut(time.look());
        island::settle(world, None);
        let p = sight.at();
        // Desde el lado de la bahía, y siempre por encima del suelo.
        let out = (Vec2::new(0.0, 190.0) - p.xz()).normalize_or(Vec2::Y);
        let out = Vec2::from_angle(0.5).rotate(out) * sight.radius * 0.85;
        let eye = Vec3::new(p.x + out.x, 0.0, p.z + out.y);
        let eye = eye.with_y((p.y + 4.5).max(island::height(eye.x, eye.z) + 3.0));
        world.resource_mut::<crate::ui::scenery::CameraRig>().cut_to(eye, p, 0.75);
        s.run(0.3);
        s.snap(&name);
    }
}

/// Deja la isla sola: sin interfaz, sin avatares y con la cámara quieta.
fn bare(s: &mut Studio) {
    let world = s.app.world_mut();
    if world.resource::<crate::ui::scenery::Backdrop>().off {
        return;
    }
    s.act(UiAction::Goto(Screen::Title));
    s.run(0.2);
    let world = s.app.world_mut();
    let ui: Vec<Entity> = world.query_filtered::<Entity, (With<Node>, Without<ChildOf>)>().iter(world).collect();
    let actors: Vec<Entity> = world.query_filtered::<Entity, Or<(With<crate::ui::scenery::SceneRoot>, With<crate::ui::scenery::Cast>)>>().iter(world).collect();
    ui.into_iter().chain(actors).for_each(|e| { world.despawn(e); });
    world.resource_mut::<crate::ui::scenery::Backdrop>().off = true;
}

/// Las fotos de las tarjetas, en grande: `card-<slug>`.
fn posters(s: &mut Studio) {
    for id in ActivityId::ALL {
        s.diorama(&format!("card-{}", id.spec().slug), move |kit| {
            let mut kids = vec![];
            let view = (id.sport().def().poster)(kit, id, &mut kids);
            (kids, view)
        });
    }
}

fn var_number(name: &str) -> Option<usize> {
    std::env::var(name).ok()?.parse().ok()
}

/// Unos meses de partidas inventadas, para ver llenos los perfiles y los récords.
fn history(world: &mut World) {
    use crate::catalog::Sport;
    use crate::progress::{Best, Fit, Progress, Records};
    let who: Vec<AvatarSpec> = world.resource::<Seats>().0.iter().take(3).map(|s| s.spec.clone()).collect();
    let day = 86_400;
    let start = 1_790_000_000;
    let mut progress = world.resource_mut::<Progress>();
    for (k, spec) in who.iter().enumerate() {
        let me = progress.profiles.entry(spec.id.clone()).or_default();
        (me.played, me.won) = (64 - 20 * k as u32, 31 - 9 * k as u32);
        for (j, s) in Sport::ALL.into_iter().enumerate().filter(|(j, _)| (j + k) % 4 != 3) {
            let top = 260.0 + ((j * 397 + k * 211) % 1700) as f32;
            let line = (1..=14).map(|n| top * (n as f32 / 14.0).powf(0.6) + if n % 4 == 0 { -60.0 } else { 0.0 }).collect();
            me.skill.insert(s.def().slug.into(), line);
            for a in s.def().activities {
                me.bests.insert(a.slug.into(), (7.0 + j as f32 * 3.0, start + j as u64 * day));
                (0..5).filter(|b| (b + j + k) % 3 == 0).for_each(|b| { me.badges.push(format!("{}/{b}", a.slug)); });
            }
        }
        for (j, d) in Drill::ALL.into_iter().enumerate() {
            me.medals.insert(d.info().slug.into(), (j % 5) as u8);
        }
        me.fitness = (0..6).map(|n| Fit { when: start + n * 9 * day, day: 0, balance: 40.0 + 7.0 * n as f32, speed: 62.0 + 3.0 * n as f32, stamina: 55.0 + if n % 2 == 0 { 9.0 } else { 0.0 } }).collect();
    }
    let mut records = world.resource_mut::<Records>();
    for (j, id) in ActivityId::ALL.into_iter().enumerate().filter(|(j, _)| j % 4 != 2) {
        let a = &who[j % who.len()];
        records.marks.insert(id.spec().slug.into(), Best { name: a.name.clone(), value: 12.0 + 17.0 * j as f32, when: start + j as u64 * day, avatar: a.id.clone() });
    }
}

/// Los móviles de la sala se mueven y dan un golpe.
fn waving(s: &mut Studio) {
    use crate::motion::{Act, Move, Sample, Swing, Trackers};
    let n = s.app.world().resource::<Seats>().online();
    for step in 0..12 {
        s.app.world_mut().run_system_once(move |mut trackers: ResMut<Trackers>, mut controls: ResMut<crate::motion::Controls>| {
            for i in 0..n.saturating_sub(1).max(1) {
                let q = Quat::from_euler(EulerRot::YXZ, 0.5 * i as f32 - 0.4, 0.15 * i as f32 + 0.02 * step as f32, 0.7 - 0.5 * i as f32);
                let m = Sample { t: step as f32 / 60.0, q, spin: vec3(3.0, 1.5, i as f32), accel: vec3(2.0, 5.0, 1.0) };
                if step == 2 { trackers.0[i].center() }
                trackers.0[i].feed(m, None, 1.0, &mut controls.0[i], &mut vec![]);
            }
        }).unwrap();
        s.run(0.05);
    }
    // Las fotos tardan: que no parezca que se han callado.
    s.app.world_mut().resource_mut::<Trackers>().0.iter_mut().take(n.saturating_sub(1).max(1)).enumerate().for_each(|(i, t)| {
        let link = crate::network::Link { secure: true, stream: i % 2 == 1 };
        let os = if i % 2 == 0 { crate::network::Os::Ios } else { crate::network::Os::Android };
        t.signal = crate::motion::Signal { quiet: Some(-60.0), arrivals: 59.0 - 7.0 * i as f32, delay: 0.024, rtt: Some(0.011), link, os, ..t.signal };
    });
    s.app.world_mut().write_message(Move { seat: 0, act: Act::Swing(Swing::new(0.92).side(-0.8)) });
    s.run(0.3);
}

/// `menu-<pantalla>` y `win-<ventana>`.
fn menus(s: &mut Studio) {
    let join = |s: &mut Studio, n: u64| {
        let mut seats = s.app.world_mut().resource_mut::<Seats>();
        (1..=n).for_each(|k| { seats.join(k, &format!("t{k}")); });
    };
    let screens = [
        ("title", Screen::Title), ("room", Screen::Room), ("avatars", Screen::Avatars), ("sports", Screen::Sports), ("activities", Screen::Activities), ("setup", Screen::Setup),
        ("training", Screen::Training), ("fitness", Screen::Fitness), ("profile", Screen::Profile), ("records", Screen::Records), ("options", Screen::Options), ("padtest", Screen::PadTest), ("studio", Screen::Studio),
    ];
    join(s, var_number("PHONES").unwrap_or(3) as u64);
    history(s.app.world_mut());
    for (name, screen) in screens {
        let name = format!("menu-{name}");
        if s.wants(&name) {
            s.act(UiAction::Goto(screen));
            // Las miniaturas del menú se fotografían de una en una.
            s.run(if screen == Screen::Sports { 8.0 } else { 3.0 });
            if screen == Screen::PadTest || screen == Screen::Room {
                waving(s);
            }
            s.snap(&name);
        }
    }
    // Una pantalla que sale y otra que entra, en tres instantes.
    for k in 0..3 {
        let name = format!("menu-change{k}");
        if s.wants(&name) {
            s.act(UiAction::Goto(Screen::Room));
            s.run(1.5);
            s.app.world_mut().write_message(Activate(UiAction::Goto(Screen::Sports)));
            s.run(0.1 + 0.1 * k as f32);
            s.snap(&name);
        }
    }
    // Cada pestaña de los perfiles y las segundas páginas.
    for (name, screen, act) in [("showcase", Screen::Profile, UiAction::Tab(1)), ("shape", Screen::Profile, UiAction::Tab(2)), ("records2", Screen::Records, UiAction::Page(1))] {
        let name = format!("menu-{name}");
        if s.wants(&name) {
            s.act(UiAction::Goto(Screen::Sports));
            s.act(UiAction::Goto(screen));
            s.act(act);
            s.run(2.0);
            s.snap(&name);
        }
    }
    // El test de forma recién acabado: `menu-fitness2`.
    if s.wants("menu-fitness2") {
        s.act(UiAction::Goto(Screen::Sports));
        s.act(UiAction::Goto(Screen::Fitness));
        let world = s.app.world_mut();
        let id = world.resource::<Seats>().0[0].spec.id.clone();
        let fit = crate::progress::Fit { when: 1_795_000_000, day: 0, balance: 81.0, speed: 72.0, stamina: 64.0 };
        world.resource_mut::<crate::progress::Progress>().profiles.entry(id.clone()).or_default().fitness.push(fit);
        world.resource_mut::<crate::training::checkup::Checkup>().result = Some((id, fit, true));
        s.run(3.0);
        s.snap("menu-fitness2");
    }
    for (name, overlay) in [("qr", Overlay::Qr), ("music", Overlay::Music), ("ask", Overlay::MusicPrompt), ("soon", Overlay::Soon), ("avatar", Overlay::PickAvatar(0)), ("pause", Overlay::Pause)] {
        let name = format!("win-{name}");
        if s.wants(&name) {
            s.act(UiAction::Goto(Screen::Sports));
            s.act(UiAction::Open(overlay));
            s.run(1.2);
            s.snap(&name);
            s.act(UiAction::CloseOverlay);
        }
    }
    let mut seats = s.app.world_mut().resource_mut::<Seats>();
    seats.0.iter_mut().for_each(|s| s.phone = None);
}

/// `results-table`, `results-climb`, `results-solo`, `results-drill`, `replay` e `intro`: con datos
/// inventados, sin jugar la partida.
fn finales(s: &mut Studio) {
    use crate::play::Report;
    use crate::progress::Gain;
    if !s.wants("results-table") && !s.wants("results-table3") && !s.wants("results-table8") && !s.wants("results-climb") && !s.wants("results-solo") && !s.wants("results-drill") && !s.wants("intro") && !s.wants("intro-champion") && !s.wants("replay") {
        return;
    }
    (1..=3).for_each(|k| { s.app.world_mut().resource_mut::<Seats>().join(k, &format!("t{k}")); });
    history(s.app.world_mut());
    let id = ActivityId::TenFrames;
    let gain = |player: usize, before: f32, after: f32| Gain { player, sport: id.sport(), before, after, badges: vec![], activity: id, record: false, personal: false, drill: None };
    let results = |s: &mut Studio, n: usize, gains: Vec<Gain>, drill: Option<Drill>| {
        {
            let world = s.app.world_mut();
            let ids: Vec<String> = world.resource::<Seats>().0.iter().map(|s| s.spec.id.clone()).collect();
            let mut progress = world.resource_mut::<crate::progress::Progress>();
            for g in &gains {
                let line = [0.35, 0.5, 0.62, 0.8, 0.78, 0.9].map(|k| g.before * k).into_iter().chain([g.before, g.after]).collect();
                progress.profiles.entry(ids[g.player].clone()).or_default().skill.insert(id.sport().def().slug.into(), line);
            }
            let mut lobby = world.resource_mut::<Lobby>();
            lobby.choose(id);
            lobby.players = n;
            lobby.daytime = Daytime::ALL[var_number("TIME").unwrap_or(0) % 3];
        }
        s.act(UiAction::Start);
        let mut game = s.app.world_mut().resource_mut::<Match>();
        game.drill = drill;
        let details = ["182 puntos", "157 puntos", "121 puntos", "98 puntos", "96 puntos", "80 puntos", "71 puntos", "64 puntos"];
        game.finish((0..n).map(|i| Report { place: i + 1, mark: Some(if drill.is_some() { 21.0 } else { 180.0 - 20.0 * i as f32 }), detail: if drill.is_some() { "21 bolas" } else { details[i] }.into(), ..default() }).collect());
        (game.settled, game.gains) = (true, gains);
        s.app.world_mut().resource_mut::<crate::ui::UiPrefs>().page = 0;
    };
    if s.wants("intro") || s.wants("intro-champion") {
        for (name, champion) in [("intro", None), ("intro-champion", Some(3))] {
            s.app.world_mut().resource_mut::<Lobby>().choose(id);
            s.app.world_mut().resource_mut::<Lobby>().players = 4;
            s.act(UiAction::Start);
            s.app.world_mut().resource_mut::<Match>().champion = champion;
            s.act(UiAction::Begin);
            s.run(1.6);
            s.snap(name);
        }
    }
    if s.wants("replay") {
        s.act(UiAction::Start);
        s.act(UiAction::Begin);
        s.run(9.0);
        s.app.world_mut().run_system_once(|mut r: ResMut<crate::play::replay::Replay>, mut rig: ResMut<crate::ui::scenery::CameraRig>| r.start(2.0, 0.3, (vec3(4.0, 3.0, 4.0), vec3(0.0, 1.0, -4.0), 0.8), &mut rig)).unwrap();
        s.run(0.9);
        s.snap("replay");
    }
    let wins = vec![
        Gain { badges: vec![0, 2], record: true, ..gain(0, 1462.0, 1531.0) },
        Gain { personal: true, badges: vec![1], ..gain(1, 941.0, 1012.0) },
        gain(2, 760.0, 722.0),
    ];
    for (name, n) in [("results-table", 4), ("results-table3", 3), ("results-table8", 8)] {
        if s.wants(name) {
            results(s, n, wins.clone(), None);
            s.run(5.0);
            s.snap(name);
        }
    }
    if s.wants("results-climb") {
        results(s, 4, wins.clone(), None);
        s.run(2.0);
        s.act(UiAction::Page(1));
        s.run(1.2);
        s.snap("results-climb1");
        s.run(3.8);
        s.snap("results-climb2");
        s.act(UiAction::Page(1));
        s.run(3.5);
        s.snap("results-climb3");
    }
    if s.wants("results-solo") {
        results(s, 1, vec![Gain { badges: vec![0, 1, 2, 3], personal: true, ..gain(0, 1930.0, 2000.0) }], None);
        s.run(2.0);
        s.act(UiAction::Page(1));
        s.run(4.0);
        s.snap("results-solo");
    }
    if s.wants("results-drill") {
        let d = Drill::ALL[0];
        results(s, 1, vec![Gain { personal: true, drill: Some((d, 2, true)), ..gain(0, 700.0, 700.0) }], Some(d));
        s.run(4.0);
        s.snap("results-drill");
    }
    s.act(UiAction::ExitToMenu);
    s.app.world_mut().resource_mut::<Seats>().0.iter_mut().for_each(|s| s.phone = None);
}

/// Cada actividad que ya se puede jugar: `play-<slug>-tutorial`, `play-<slug>-<segundo>` y
/// `play-<slug>-final`, y lo mismo con `drill-<slug>` para los retos. `AT=3,8,15` elige los segundos, `PLAYERS` cuántos juegan y `OPTION` y
/// `LESSON=5,9` añade instantes del tutorial y `TIME` (0 día, 1 atardecer, 2 noche) lo demás. Los juega todos la CPU, para que haya acción.
fn activities(s: &mut Studio) {
    let var = |name: &str| std::env::var(name).ok();
    let number = |name: &str| var(name).and_then(|v| v.parse::<usize>().ok());
    let times: Vec<f32> = var("AT").unwrap_or("3,9".into()).split(',').filter_map(|t| t.parse().ok()).collect();
    // Los retos se graban igual, con el nombre `drill-<slug>`: los hace también la CPU.
    let drills = Drill::ALL.into_iter().filter(|d| d.info().ready).map(|d| (d.info().activity, Some(d), format!("drill-{}", d.info().slug)));
    let games = ActivityId::ALL.into_iter().filter(|a| a.spec().ready).map(|a| (a, None, format!("play-{}", a.spec().slug)));
    for (id, drill, name) in games.chain(drills) {
        let spec = id.spec();
        if !s.only.as_ref().is_none_or(|o| o.split(',').any(|o| name.contains(o) || o.starts_with(&name))) {
            continue;
        }
        let (least, most) = spec.players;
        {
            let world = s.app.world_mut();
            // Un móvil que se fue: también a ese sitio lo lleva la CPU.
            let mut seats = world.resource_mut::<Seats>();
            seats.join(1, "a");
            seats.leave(1);
            let mut lobby = world.resource_mut::<Lobby>();
            lobby.choose(id);
            lobby.players = number("PLAYERS").unwrap_or(4).clamp(least, most);
            if let Some(k) = number("OPTION") {
                lobby.option = spec.option(k);
            }
            lobby.daytime = Daytime::ALL[number("TIME").unwrap_or(0) % 3];
        }
        s.act(drill.map_or(UiAction::Start, UiAction::PickDrill));
        s.run(1.0);
        s.snap(&format!("{name}-tutorial"));
        // `LESSON=5,9`: más instantes del tutorial.
        let mut t = 1.0;
        for at in var("LESSON").iter().flat_map(|v| v.split(',')).filter_map(|v| v.parse::<f32>().ok()) {
            s.run(at - t);
            t = at;
            s.snap(&format!("{name}-tutorial-{at}"));
        }
        s.act(UiAction::Begin);
        let phase = |s: &Studio| s.app.world().resource::<Match>().phase;
        for _ in 0..400 {
            if phase(s) == Phase::Play { break }
            s.run(0.1);
        }
        for t in &times {
            while phase(s) == Phase::Play && s.app.world().resource::<Match>().t < *t {
                s.run(0.05);
            }
            if phase(s) == Phase::Play {
                s.snap(&format!("{name}-{t}"));
            }
        }
        if s.wants(&format!("{name}-final")) {
            for _ in 0..9000 {
                if phase(s) == Phase::Results { break }
                s.run(0.2);
            }
            s.run(3.5);
            s.snap(&format!("{name}-final"));
        }
        s.app.world_mut().resource_mut::<Seats>().0[0].phone = None;
        s.act(UiAction::ExitToMenu);
        s.run(0.5);
    }
}
