//! Capturas de cada pantalla con el motor gráfico real y sin ventana, para revisar el
//! aspecto a ojo. No se ejecuta con el resto de pruebas:
//!
//! `SHOTS=/tmp/capturas cargo test shots -- --ignored --nocapture [filtro]`

use std::path::PathBuf;
use std::time::Duration;

use bevy::camera::RenderTarget;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::ecs::system::RunSystemOnce;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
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
    /// Lo mismo, con su ampliación: así lo busca quien hace la foto.
    screen: RenderTarget,
    folder: PathBuf,
    only: Option<String>,
    size: UVec2,
}

impl Studio {
    pub fn new() -> Self {
        let start = std::time::Instant::now();
        let mut app = App::new();
        app.add_plugins(
            DefaultPlugins
                .build()
                .disable::<bevy::winit::WinitPlugin>()
                .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() }),
        )
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 20.0)));
        crate::build(&mut app, None);
        if std::env::var("ONLY").is_ok_and(|o| o.contains("isla-coste")) {
            app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin);
        }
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
        // `ESCALA`: la ampliación de Windows (1,5 en muchas teles). La interfaz se ajusta a la ventana.
        let zoom: f32 = std::env::var("ESCALA").ok().and_then(|z| z.parse().ok()).unwrap_or(1.0);
        let size = std::env::var("TAMANO").ok().and_then(|t| { let (w, h) = t.split_once('x')?; Some(UVec2::new(w.parse().ok()?, h.parse().ok()?)) }).unwrap_or(UVec2::new(1280, 720));
        let image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
        let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        app.update();
        let world = app.world_mut();
        let cam = world.query_filtered::<Entity, With<MainCamera>>().single(world).unwrap();
        let mut window = world.query::<&mut Window>().single_mut(world).unwrap();
        window.resolution = bevy::window::WindowResolution::new(size.x, size.y).with_scale_factor_override(zoom);
        let screen = RenderTarget::Image(bevy::camera::ImageRenderTarget { handle: target.clone(), scale_factor: zoom });
        world.entity_mut(cam).insert(screen.clone());
        world.insert_resource(crate::play::views::Outlet(screen.clone()));
        let folder = PathBuf::from(std::env::var("SHOTS").unwrap_or("target/shots".into()));
        std::fs::create_dir_all(&folder).unwrap();
        let only = std::env::var("ONLY").ok();
        // Las fotos de las tarjetas tardan casi un minuto: solo se hacen si se van a ver.
        let cards = ["sports", "activities", "setup"];
        if part().is_some() || only.as_ref().is_some_and(|o| !o.split(',').any(|o| cards.iter().any(|c| o.contains(c) || c.contains(o)))) {
            crate::booth::skip_cards(app.world_mut());
        }
        println!("arranque: {:.1} s, {} MB", start.elapsed().as_secs_f32(), memory());
        Self { app, target, screen, folder, only, size }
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
                let rests = views.on() && !crate::play::views::spare(views.count());
                q.iter_mut().filter(|(c, _)| c.order >= 0).for_each(|(mut c, main)| c.is_active = on && !(main && rests))
            }).unwrap();
            self.app.update();
        }
    }

    pub fn act(&mut self, a: UiAction) {
        // Aquí el tutorial sale siempre: se fotografía en cada actividad.
        self.app.world_mut().resource_mut::<crate::progress::Progress>().profiles.values_mut().for_each(|p| p.lessons.clear());
        self.app.world_mut().write_message(Activate(a));
        self.run(0.2);
    }

    pub fn snap(&mut self, name: &str) {
        let path = self.folder.join(format!("{name}.png"));
        std::fs::remove_file(&path).ok();
        for _ in 0..200 {
            if !crate::booth::developing(self.app.world()) { break }
            self.frames(1, false);
        }
        self.frames(3, true);
        self.app.world_mut().spawn(Screenshot(self.screen.clone())).observe(save_to_disk(path.clone()));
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
    if part().is_some() {
        return activities(&mut s);
    }
    let all = std::env::var("PART").is_err();
    let part = |name: &str| all || std::env::var("PART").is_ok_and(|p| p == name);
    assert!(all || GROUPS.iter().any(|g| part(g)), "PART no es ninguna parte: {GROUPS:?} o k/n");
    if part(GROUPS[0]) {
        avatars(&mut s);
    }
    if part(GROUPS[1]) {
        posters(&mut s);
        menus(&mut s);
    }
    if part(GROUPS[2]) {
        // Después de los menús, porque estas apagan su fondo.
        island(&mut s);
        still(&mut s);
        garden(&mut s);
        peep(&mut s);
        sights(&mut s);
        cost(&mut s);
        views(&mut s);
        pieces(&mut s);
        finales(&mut s);
        afternoon(&mut s);
        signs(&mut s);
        hails(&mut s);
        lessons(&mut s);
    }
    if all {
        activities(&mut s);
    }
}

/// Lo que no son actividades, en tres partes que tardan parecido.
const GROUPS: [&str; 3] = ["avatares", "menus", "partida"];

/// `PART=1/5`: solo la segunda de cinco partes de las actividades y los retos; con una palabra de
/// `GROUPS` (`PART=menus`), esa parte de lo demás. Así Actions lo reparte entre varias máquinas.
fn part() -> Option<(usize, usize)> {
    let v = std::env::var("PART").ok()?;
    let (k, n) = v.split_once('/')?;
    Some((k.parse().ok()?, n.parse().ok().filter(|n| *n > 0)?))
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
        split(s, n);
        s.snap(&name);
        s.act(UiAction::ExitToMenu);
        s.run(0.3);
    }
}

fn split(s: &mut Studio, n: usize) {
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
}

/// Lo que pone el marco encima del juego: `sign-cheers`, `-split` y `-replay`, las reacciones de los móviles.
fn signs(s: &mut Studio) {
    use crate::network::Emote;
    let cheer = |s: &mut Studio, who: &[usize]| {
        who.iter().for_each(|i| { s.app.world_mut().write_message(Emote(*i, *i % 4)); });
        s.run(0.6);
    };
    if s.wants("sign-cheers") {
        for (name, players) in [("sign-cheers", 8), ("sign-cheers-two", 2), ("sign-cheers-replay", 4)] {
            if !s.wants(name) {
                continue;
            }
            s.app.world_mut().resource_mut::<Lobby>().choose(ActivityId::TenFrames);
            s.app.world_mut().resource_mut::<Lobby>().players = players;
            s.act(UiAction::Start);
            s.act(UiAction::Begin);
            s.run(10.0);
            if name.ends_with("replay") {
                s.app.world_mut().run_system_once(|mut r: ResMut<crate::play::replay::Replay>, mut rig: ResMut<crate::ui::scenery::CameraRig>| r.start(2.0, 0.3, (vec3(4.0, 3.0, 4.0), vec3(0.0, 1.0, -4.0), 0.8), &mut rig)).unwrap();
            }
            cheer(s, &(0..players).collect::<Vec<_>>());
            s.snap(name);
            s.act(UiAction::ExitToMenu);
            s.run(0.3);
        }
        for n in [2, 4].into_iter().filter(|n| s.wants(&format!("sign-cheers-split-{n}"))).collect::<Vec<_>>() {
            split(s, n);
            cheer(s, &[0, 1, 2, 3]);
            s.snap(&format!("sign-cheers-split-{n}"));
            s.act(UiAction::ExitToMenu);
            s.run(0.3);
        }
    }
    // El rótulo de turno, en cada deporte que los tiene: el juego empieza y le toca a una persona.
    for (k, slug) in ["bolos-10", "golf", "arco", "basket-triples", "disco-perro", "wakeboard"].into_iter().enumerate() {
        let name = format!("sign-turn-{slug}");
        if !s.wants(&name) {
            continue;
        }
        s.app.world_mut().resource_mut::<Lobby>().choose(ActivityId::ALL.into_iter().find(|a| a.spec().slug == slug).unwrap_or_else(|| panic!("{slug}")));
        s.app.world_mut().resource_mut::<Lobby>().players = 4;
        let long = ["Ana", "Maximiliano"][k % 2];
        let mut seats = s.app.world_mut().resource_mut::<Seats>();
        (seats.0[0].keyboard, seats.0[0].spec.name) = (true, long.into());
        s.act(UiAction::Start);
        s.act(UiAction::Begin);
        for _ in 0..400 {
            if s.app.world_mut().query::<&crate::play::call::Call>().iter(s.app.world()).next().is_some() { break }
            s.run(0.05);
        }
        s.run(0.7);
        s.snap(&name);
        s.act(UiAction::ExitToMenu);
        s.app.world_mut().resource_mut::<Seats>().0[0].keyboard = false;
        s.run(0.3);
    }
}

/// El rótulo de quien gana, sobre la escena en la que sale.
fn hails(s: &mut Studio) {
    use crate::play::Report;
    for (name, n, teams, places) in [
        ("sign-win", 4, None, vec![2, 1, 3, 4]),
        ("sign-win-pair", 4, Some(vec![0, 1, 0, 1]), vec![1, 3, 1, 3]),
        ("sign-win-team", 8, Some(vec![0, 1, 0, 1, 0, 1, 0, 1]), vec![1, 5, 1, 5, 1, 5, 1, 5]),
        ("sign-win-tie", 8, None, vec![1, 1, 1, 1, 1, 1, 1, 1]),
    ] {
        if !s.wants(name) {
            continue;
        }
        s.app.world_mut().resource_mut::<Lobby>().choose(ActivityId::HundredPins);
        s.app.world_mut().resource_mut::<Lobby>().players = n;
        s.act(UiAction::Start);
        s.act(UiAction::Begin);
        s.run(9.0);
        let mut game = s.app.world_mut().resource_mut::<Match>();
        game.teams = teams;
        game.finish(places.into_iter().map(|place| Report { place, ..default() }).collect());
        s.run(1.6);
        s.snap(name);
        s.act(UiAction::ExitToMenu);
        s.run(0.3);
    }
}

/// El tutorial con varios móviles: quién ha dicho ya que está listo.
fn lessons(s: &mut Studio) {
    for (name, n) in [("sign-ready", 4), ("sign-ready-8", 8)] {
        if !s.wants(name) {
            continue;
        }
        (0..n as u64).for_each(|k| { s.app.world_mut().resource_mut::<Seats>().join(k + 1, &format!("t{k}")); });
        s.app.world_mut().resource_mut::<Lobby>().choose(ActivityId::HundredPins);
        s.app.world_mut().resource_mut::<Lobby>().players = n;
        s.act(UiAction::Start);
        s.run(2.0);
        (0..n).filter(|i| i % 3 != 1).for_each(|i| s.app.world_mut().resource_mut::<Seats>().0[i].ready = true);
        s.run(1.5);
        s.snap(name);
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

/// Encuadres que no cambian, para comparar la isla antes y después de cada tanda: desde el aire y a
/// la altura de una persona. Ojo y punto de mira en metros de la isla; a pie, las alturas son sobre
/// el suelo que haya.
const FIXED: &[(&str, bool, [f32; 3], [f32; 3], f32)] = &[
    ("aire-sur", false, [180.0, 260.0, 980.0], [0.0, 20.0, 60.0], 0.72),
    ("aire-cenital", false, [0.0, 1500.0, 20.0], [0.0, 0.0, 0.0], 0.95),
    ("aire-norte", false, [-620.0, 230.0, -760.0], [0.0, 30.0, -60.0], 0.75),
    ("aire-pueblo", false, [-40.0, 46.0, 60.0], [-190.0, 6.0, -90.0], 0.8),
    ("aire-este", false, [250.0, 80.0, 250.0], [440.0, 5.0, 60.0], 0.85),
    ("aire-oeste", false, [-290.0, 95.0, 210.0], [-480.0, 24.0, 20.0], 0.85),
    ("pie-plaza", true, [-8.0, 1.65, -66.0], [-45.0, 2.5, -74.0], 0.9),
    ("pie-pueblo", true, [-128.0, 1.65, -78.0], [-180.0, 3.0, -70.0], 0.9),
    ("pie-playa", true, [262.0, 1.65, 214.0], [252.0, 2.0, 100.0], 0.9),
    ("pie-selva", true, [34.0, 1.65, -232.0], [-10.0, 10.0, -290.0], 0.95),
    ("pie-rio", true, [124.0, 1.65, -126.0], [104.0, 0.5, -180.0], 0.9),
    ("pie-pinar", true, [-250.0, 1.65, -330.0], [-300.0, 3.0, -380.0], 0.9),
    ("pie-volcan", true, [60.0, 1.65, -420.0], [-60.0, 20.0, -440.0], 0.9),
    ("pie-terrazas", true, [-400.0, 1.65, 120.0], [-470.0, 2.0, 40.0], 0.9),
    ("pie-ruinas", true, [-204.0, 1.65, 352.0], [-268.0, 4.0, 380.0], 0.9),
    ("pie-prado", true, [300.0, 1.65, 110.0], [420.0, 3.0, 60.0], 0.9),
    ("pie-faro", true, [640.0, 1.65, 270.0], [672.0, 12.0, 212.0], 0.9),
    ("pie-acantilado", true, [-640.0, 1.65, -90.0], [-600.0, 3.0, -190.0], 0.9),
    ("pie-bosque", true, [200.0, 1.65, -330.0], [250.0, 3.0, -400.0], 0.9),
];

/// Encuadre fijo por su nombre: los de `FIXED` y dos por deporte, `aire-<deporte>` y
/// `pie-<deporte>`, este como quien llega a la sede andando.
fn fixed(name: &str) -> Option<(Vec3, Vec3, f32)> {
    use crate::catalog::Sport;
    use crate::island::{height, venue};
    if let Some((_, walk, eye, look, fov)) = FIXED.iter().find(|f| f.0 == name) {
        let on = |p: &[f32; 3]| if *walk { Vec3::new(p[0], height(p[0], p[2]).max(0.0) + p[1], p[2]) } else { Vec3::from(*p) };
        return Some((on(eye), on(look), *fov));
    }
    let (kind, slug) = name.split_once('-')?;
    let sport = Sport::ALL.into_iter().find(|s| sport_slug(*s) == slug)?;
    let v = venue(sport);
    let half = v.flat.max(Vec2::splat(9.0));
    let at = |x: f32, y: f32, z: f32| v.transform().transform_point(Vec3::new(x, y, z));
    let back = half.y - v.ahead;
    if kind == "aire" {
        return Some((at(half.x * 1.1 + 26.0, half.y * 0.7 + 26.0, back + 34.0), at(0.0, 0.0, -v.ahead), 0.85));
    }
    // A la piragua se llega por la senda del río.
    let eye = if sport == Sport::Canoe { Vec3::new(60.0, 0.0, -228.0) } else { at(half.x * 0.6 + 7.0, 0.0, back + 17.0) };
    // Las sedes del agua y del aire se miran desde su propia altura.
    let floor = if v.footing == crate::island::Footing::Land || sport == Sport::Canoe { height(eye.x, eye.z) } else { v.at.y + 0.5 };
    Some((eye.with_y(floor + 1.65), at(0.0, 2.0, -v.ahead), 0.95))
}

fn sport_slug(s: crate::catalog::Sport) -> String {
    format!("{s:?}").to_lowercase()
}

/// `fija-<encuadre>-<0, 1 o 2>`: de día, al atardecer y de noche; `TIME` deja solo una hora.
fn still(s: &mut Studio) {
    if s.only.as_ref().is_none_or(|o| !o.contains("fija")) { return }
    bare(s);
    let only = var_number("TIME");
    let venues = crate::catalog::Sport::ALL.into_iter().flat_map(|s| ["aire", "pie"].map(|k| format!("{k}-{}", sport_slug(s))));
    for name in FIXED.iter().map(|f| f.0.to_string()).chain(venues).collect::<Vec<_>>() {
        for time in (0..3).filter(|t| only.is_none_or(|o| o == *t)) {
            let file = format!("fija-{name}-{time}");
            if !s.wants(&file) { continue }
            let (eye, look, fov) = fixed(&name).unwrap();
            let world = s.app.world_mut();
            world.resource_mut::<crate::sky::Mood>().cut(Daytime::ALL[time].look());
            crate::island::settle(world, None);
            world.resource_mut::<crate::ui::scenery::CameraRig>().cut_to(eye, look, fov);
            s.run(0.3);
            s.snap(&file);
        }
    }
}

/// `ojo-0`, `ojo-1`…: los encuadres que se pidan en `OJOS`, separados por espacios. Cada uno es
/// `x,alto,z,mx,malto,mz,campo`: dónde está la cámara, adónde mira (alturas sobre el suelo) y su campo. `TIME` da la hora y `CALIDAD`, la calidad.
fn peep(s: &mut Studio) {
    let Ok(list) = std::env::var("OJOS") else { return };
    if let Some(q) = var_number("CALIDAD") { s.app.world_mut().resource_mut::<crate::music::Settings>().quality = [crate::music::Choice::Low, crate::music::Choice::Medium, crate::music::Choice::High][q % 3]; }
    s.run(0.1);
    bare(s);
    let time = var_number("TIME").unwrap_or(0);
    for (k, one) in list.split_whitespace().enumerate() {
        let name = format!("ojo-{k:02}");
        let v: Vec<f32> = one.split(',').filter_map(|n| n.parse().ok()).collect();
        if v.len() < 7 || !s.wants(&name) { continue }
        let on = |x: f32, y: f32, z: f32| Vec3::new(x, crate::island::height(x, z).max(0.0) + y, z);
        let world = s.app.world_mut();
        world.resource_mut::<crate::sky::Mood>().cut(Daytime::ALL[time].look());
        crate::island::settle(world, None);
        world.resource_mut::<crate::ui::scenery::CameraRig>().cut_to(on(v[0], v[1], v[2]), on(v[3], v[4], v[5]), v[6]);
        s.run(0.3);
        s.snap(&name);
    }
}

/// `especie-00`…: cada planta de la isla, con todas sus formas y, detrás, sus versiones de lejos.
fn garden(s: &mut Studio) {
    if s.only.is_none() { return }
    for k in 0..64 {
        let name = format!("especie-{k:02}");
        if !s.wants(&name) { continue }
        s.diorama(&name, move |kit| {
            let Some((mut kids, _, wide)) = crate::island::row(kit, k) else { return (vec![], (Vec3::Z, Vec3::ZERO, 0.8, Color::WHITE)) };
            let mut g = Geo::new();
            g.tex(Tex::Grass).cylinder(Vec3::NEG_Y * 0.3, wide + 20.0, 0.3, 0.05, Color::srgb(0.75, 0.9, 0.6));
            kids.push(kit.toy(g, Transform::IDENTITY));
            let d = wide.max(5.0);
            (kids, (Vec3::new(d * 0.15, d * 0.28, d * 0.85), Vec3::Y * d * 0.20, 0.8, Color::srgb(0.75, 0.86, 0.95)))
        });
    }
}

/// Megas de memoria que ocupa ahora el proceso.
fn memory() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status.lines().find_map(|l| l.strip_prefix("VmRSS:")?.trim().strip_suffix(" kB")?.trim().parse::<u64>().ok()).unwrap_or(0) / 1024
}

/// Triángulos de cada malla.
static TRIANGLES: std::sync::Mutex<Vec<(AssetId<Mesh>, u32)>> = std::sync::Mutex::new(Vec::new());

/// `isla-coste`: lo que cuesta dibujar cada vista cargada, en segundos de procesador por fotograma
/// (aquí se dibuja por software, y así estorba menos lo que haga el resto de la máquina), píxeles
/// sombreados, triángulos y lotes (malla y material distintos: las copias van juntas).
///
/// `VISTAS=sur,rio` (o un encuadre fijo: `pie-plaza`, `aire-tennis`), `CALIDAD=0|1|2`, `TAMANO=640x360` y `SIN=nada/sombras/agua,cielo`: una medida
/// por cada grupo separado por barras, quitando lo que se diga (`mosaico`, lo que se ahorra por vista
/// cuando hay más de cuatro). `VISTAS=play-golf@6` mide una
/// partida en ese segundo de juego, con `PLAYERS` participantes y `PEOPLE` personas, y `vistas-4`, la pantalla dividida (lo de
/// cada pase es entonces de una sola vista; lo del procesador, de todas).
fn cost(s: &mut Studio) {
    use crate::island::{self, views::VIEWS};
    if s.only.is_none() || !s.wants("isla-coste") {
        return;
    }
    let which = std::env::var("VISTAS").unwrap_or("sur,bahia,pueblo,rio".into());
    let without = std::env::var("SIN").unwrap_or("nada".into());
    let quality = [Quality::Low, Quality::Medium, Quality::High][var_number("CALIDAD").unwrap_or(1) % 3];
    s.app.world_mut().resource_mut::<crate::music::Settings>().quality = [crate::music::Choice::Low, crate::music::Choice::Medium, crate::music::Choice::High][quality as usize];
    println!("calidad {}, {:?}", quality.label(), s.size);
    for name in which.split(',') {
        let mut place = Transform::IDENTITY;
        if let Some(play) = name.strip_prefix("play-") {
            let (slug, second) = play.split_once('@').unwrap_or((play, "4"));
            let Some(id) = ActivityId::ALL.into_iter().find(|a| a.spec().slug == slug) else { continue };
            s.app.world_mut().resource_mut::<Lobby>().choose(id);
            s.app.world_mut().resource_mut::<Lobby>().players = var_number("PLAYERS").unwrap_or(4).min(id.spec().players.1);
            // `PEOPLE=4`: personas sin móvil, para que el deporte parta la pantalla.
            (0..8).for_each(|i| s.app.world_mut().resource_mut::<Seats>().0[i].keyboard = i < var_number("PEOPLE").unwrap_or(0));
            s.act(UiAction::Start);
            s.act(UiAction::Begin);
            for _ in 0..400 {
                if s.app.world().resource::<Match>().phase == Phase::Play { break }
                s.run(0.1);
            }
            s.run(second.parse().unwrap_or(4.0));
        } else if let Some(n) = name.strip_prefix("vistas-") {
            split(s, n.parse().unwrap_or(4));
        } else if let Some((eye, look, fov)) = fixed(name) {
            bare(s);
            let world = s.app.world_mut();
            world.resource_mut::<crate::sky::Mood>().cut(crate::sky::Look::ISLE);
            island::settle(world, None);
            world.resource_mut::<crate::ui::scenery::CameraRig>().cut_to(eye, look, fov);
        } else {
            let Some(v) = VIEWS.iter().find(|v| v.name == name) else { continue };
            bare(s);
            let world = s.app.world_mut();
            world.resource_mut::<crate::sky::Mood>().cut(crate::sky::Look::ISLE);
            island::settle(world, v.at);
            place = v.at.map_or(place, |s| island::venue(s).transform());
            world.resource_mut::<crate::ui::scenery::CameraRig>().cut_to(v.eye.into(), v.look.into(), v.fov);
        }
        for group in without.split('/') {
            let undo = strip(s, group);
            s.frames(5, true);
            let base = cpu(s, 6, true);
            println!("coste {name} sin {group}: {:.0} ms de procesador | {}", base, passes(s));
            if matches!(group, "nada" | "mosaico") {
                println!("  {}", census(s, place));
            }
            undo(s);
        }
        println!("  memoria: {} MB", memory());
        s.snap(&format!("coste-{name}"));
        if name.starts_with("play-") || name.starts_with("vistas-") {
            s.act(UiAction::ExitToMenu);
            s.run(0.3);
        }
    }
}

/// Milisegundos de procesador, de todos los hilos, que gasta un fotograma: la media de `n`, que el dibujo va por su lado.
fn cpu(s: &mut Studio, n: usize, on: bool) -> f32 {
    let used = || -> f32 {
        let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
        let f: Vec<f32> = stat.rsplit(')').next().unwrap_or("").split_whitespace().skip(11).take(2).filter_map(|v| v.parse().ok()).collect();
        f.iter().sum::<f32>() * 10.0
    };
    let t = used();
    s.frames(n, on);
    (used() - t) / n as f32
}

/// Quita algo de la escena para saber lo que pesa, y dice cómo devolverlo.
fn strip(s: &mut Studio, group: &str) -> Box<dyn FnOnce(&mut Studio)> {
    use crate::kit::Mats;
    use crate::surface::Surface;
    use bevy::core_pipeline::prepass::DepthPrepass;
    let has = |k: &str| group.split(',').any(|g| g == k);
    let mut gone: Vec<Entity> = vec![];
    let world = s.app.world_mut();
    let mats = world.resource::<Mats>();
    let (mut hide, mut flat) = (vec![], vec![]);
    if has("agua") { hide.extend([mats.sea.id(), mats.river.id()]) }
    if has("cielo") { hide.push(mats.sky.id()) }
    if has("terreno") { hide.push(mats.terrain.id()) }
    if has("objetos") { hide.push(mats.toy.id()) }
    // Lo mismo, pero dibujado con el material más sencillo que hay.
    if has("suelo-liso") { flat.push(mats.terrain.id()) }
    if has("agua-lisa") { flat.extend([mats.sea.id(), mats.river.id()]) }
    if has("objetos-lisos") { flat.push(mats.toy.id()) }
    let plain = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { unlit: true, fog_enabled: false, ..default() });
    let all: Vec<(Entity, Handle<Surface>)> = world.query::<(Entity, &MeshMaterial3d<Surface>)>().iter(world).map(|(e, m)| (e, m.0.clone())).collect();
    let mut painted = vec![];
    for (e, m) in all {
        if hide.contains(&m.id()) {
            // Fuera de todas las capas de dibujo: sin tocar su visibilidad.
            world.entity_mut(e).insert(bevy::camera::visibility::RenderLayers::none());
            gone.push(e);
        } else if flat.contains(&m.id()) {
            world.entity_mut(e).remove::<MeshMaterial3d<Surface>>().insert(MeshMaterial3d(plain.clone()));
            painted.push((e, m));
        }
    }
    let shade = !has("sombras");
    world.query::<&mut DirectionalLight>().iter_mut(world).for_each(|mut l| l.shadows_enabled = shade);
    crate::island::quality::PROBE.store(u8::from(has("msaa")) + 2 * u8::from(has("suavizado")) + 4 * u8::from(has("orden")) + 8 * u8::from(has("mosaico")), std::sync::atomic::Ordering::Relaxed);
    if has("tapado") {
        let cams: Vec<Entity> = world.query_filtered::<Entity, (With<Camera3d>, With<Camera>)>().iter(world).collect();
        cams.into_iter().for_each(|c| { world.entity_mut(c).insert(DepthPrepass); });
    }
    Box::new(move |s| {
        let world = s.app.world_mut();
        gone.into_iter().for_each(|e| { world.entity_mut(e).remove::<bevy::camera::visibility::RenderLayers>(); });
        painted.into_iter().for_each(|(e, m)| { world.entity_mut(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(m)); });
        world.query::<&mut DirectionalLight>().iter_mut(world).for_each(|mut l| l.shadows_enabled = true);
        crate::island::quality::PROBE.store(0, std::sync::atomic::Ordering::Relaxed);
        let cams: Vec<Entity> = world.query_filtered::<Entity, With<DepthPrepass>>().iter(world).collect();
        cams.into_iter().for_each(|c| { world.entity_mut(c).remove::<DepthPrepass>(); });
    })
}

/// Lo que cuenta la tarjeta gráfica de cada pase: miles de píxeles sombreados y de triángulos.
fn passes(s: &mut Studio) -> String {
    let store = s.app.world().resource::<bevy::diagnostic::DiagnosticsStore>();
    let mut sums: std::collections::BTreeMap<String, [f64; 4]> = default();
    for d in store.iter() {
        let path = d.path().as_str();
        let Some((pass, field)) = path.strip_prefix("render/").and_then(|p| p.rsplit_once('/')) else { continue };
        let k = match field { "fragment_shader_invocations" => 0, "clipper_primitives_out" => 1, "clipper_invocations" => 2, "elapsed_gpu" => 3, _ => continue };
        // Los de fotogramas pasados, con otra cámara, no cuentan.
        let Some(m) = d.measurement().filter(|m| m.time.elapsed().as_secs() < 6) else { continue };
        let pass = if pass.contains("shadow") { "sombras".into() } else { pass.trim_start_matches("main_").replace("_pass_3d", "") };
        sums.entry(pass).or_default()[k] += m.value;
    }
    let screen = (s.size.x * s.size.y) as f64;
    sums.into_iter().filter(|(_, v)| v[0] + v[2] > 0.0).map(|(k, v)| format!("{k}: {:.2} pant. {:.0}k/{:.0}k tri. {:.0} ms", v[0] / screen, v[1] / 1000.0, v[2] / 1000.0, v[3])).collect::<Vec<_>>().join(" · ")
}

/// Lo que hay en la imagen y en las sombras, y las mallas que más triángulos ponen.
fn census(s: &mut Studio, place: Transform) -> String {
    use bevy::camera::visibility::{CascadesVisibleEntities, VisibleEntities};
    let sizes: std::collections::HashMap<_, _> = TRIANGLES.lock().unwrap().iter().copied().collect();
    let world = s.app.world_mut();
    let main: Vec<Entity> = world.query::<(&VisibleEntities, &Camera)>().iter(world).filter(|(_, c)| c.is_active && c.order >= 0).flat_map(|(v, _)| v.entities.values().flatten().copied()).collect();
    let shade: Vec<Entity> = world.query::<&CascadesVisibleEntities>().iter(world).flat_map(|c| c.entities.values().flatten().flat_map(|v| v.entities.iter().copied())).collect();
    let tally = |world: &World, list: &[Entity]| {
        let mut lots: std::collections::HashMap<AssetId<Mesh>, (u32, u32, Vec3)> = default();
        for e in list {
            let Some(m) = world.get::<Mesh3d>(*e) else { continue };
            let at = place * world.get::<GlobalTransform>(*e).unwrap().compute_transform();
            let k = lots.entry(m.id()).or_default();
            *k = (k.0 + 1, k.1 + sizes.get(&m.id()).copied().unwrap_or(0), at.translation);
        }
        let total: u32 = lots.values().map(|l| l.1).sum();
        let mut top: Vec<(u32, u32, Vec3)> = lots.values().copied().collect();
        top.sort_by_key(|l| std::cmp::Reverse(l.1));
        format!("{} objetos, {} mallas, {}k triángulos ({})", list.len(), lots.len(), total / 1000, top.into_iter().take(20).map(|(n, t, p)| format!("{n}x{} en {:.0},{:.0}", t / n, p.x, p.z)).collect::<Vec<_>>().join(" "))
    };
    let cams: Vec<isize> = world.query_filtered::<&Camera, With<Camera3d>>().iter(world).filter(|c| c.is_active).map(|c| c.order).collect();
    format!("cámaras {cams:?} imagen: {} | sombras: {}", tally(world, &main), tally(world, &shade))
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
    let ui: Vec<Entity> = world.query_filtered::<Entity, (With<Node>, Without<ChildOf>, Without<crate::play::views::Panes>)>().iter(world).collect();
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

/// `tour-next`, la clasificación a media tarde, y `tour-hail` y `tour-gala`, la ceremonia.
fn afternoon(s: &mut Studio) {
    use crate::play::Report;
    use crate::tour::Tour;
    if !["tour-next", "tour-hail", "tour-gala"].iter().any(|n| s.wants(n)) {
        return;
    }
    let n = var_number("PLAYERS").unwrap_or(5).clamp(2, MAX_PLAYERS);
    (1..=3).for_each(|k| { s.app.world_mut().resource_mut::<Seats>().join(k, &format!("t{k}")); });
    s.act(UiAction::Goto(Screen::Tour));
    s.run(0.3);
    s.act(UiAction::TourPlayers(n));
    for k in 0..3 {
        s.act(UiAction::TourGo);
        let reports = (0..n).map(|i| Report { place: 1 + (i + k * 2) % n, mark: Some(10.0), detail: format!("{} puntos", 60 - 7 * ((i + k * 2) % n)), ..default() }).collect();
        s.app.world_mut().resource_mut::<Match>().finish(reports);
        s.run(5.0);
        if k == 1 && s.wants("tour-next") {
            s.app.world_mut().resource_mut::<crate::ui::UiPrefs>().page = 1;
            s.run(3.0);
            s.snap("tour-next");
        }
    }
    s.act(UiAction::TourGo);
    s.run(1.4);
    s.snap("tour-hail");
    s.run(4.5);
    s.snap("tour-gala");
    assert!(s.app.world().resource::<Tour>().on);
    s.act(UiAction::ExitToMenu);
}

/// `menu-<pantalla>` y `win-<ventana>`.
fn menus(s: &mut Studio) {
    let join = |s: &mut Studio, n: u64| {
        let mut seats = s.app.world_mut().resource_mut::<Seats>();
        (1..=n).for_each(|k| { seats.join(k, &format!("t{k}")); });
    };
    let screens = [
        ("title", Screen::Title), ("room", Screen::Room), ("avatars", Screen::Avatars), ("sports", Screen::Sports), ("activities", Screen::Activities), ("setup", Screen::Setup), ("tour", Screen::Tour),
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
            if matches!(screen, Screen::PadTest | Screen::Room | Screen::Avatars | Screen::Setup) {
                waving(s);
            }
            s.snap(&name);
        }
    }
    // El rótulo de F3.
    if s.wants("menu-f3") {
        s.act(UiAction::Goto(Screen::Setup));
        // Como lo manda la ventana: lo pulsado a mano se borra al empezar el fotograma.
        let window = s.app.world_mut().query_filtered::<Entity, With<Window>>().single(s.app.world()).unwrap();
        let press = |s: &mut Studio| { s.app.world_mut().write_message(KeyboardInput { key_code: KeyCode::F3, logical_key: Key::F3, state: ButtonState::Pressed, text: None, repeat: false, window }); };
        press(s);
        s.run(2.0);
        s.snap("menu-f3");
        // Y se quita, que tapa el marcador de las siguientes.
        s.app.world_mut().write_message(KeyboardInput { key_code: KeyCode::F3, logical_key: Key::F3, state: ButtonState::Released, text: None, repeat: false, window });
        s.run(0.1);
        press(s);
        s.run(0.1);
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
    for (name, overlay) in [("qr", Overlay::Qr), ("music", Overlay::Music), ("ask", Overlay::MusicPrompt), ("soon", Overlay::Soon), ("quit", Overlay::Quit), ("avatar", Overlay::PickAvatar(0)), ("pause", Overlay::Pause)] {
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
    let gain = |player: usize, before: f32, after: f32| Gain { player, sport: id.sport(), before, after, badges: vec![], activity: id, record: false, personal: false, drill: None, dare: (before < 1500.0 && after >= 1500.0).then_some(id) };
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
        s.run(4.0);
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
/// `play-<slug>-final`, y lo mismo con `drill-<slug>` para los retos. `AT=3,8,15` elige los segundos, `PLAYERS` cuántos juegan, `PEOPLE` entre cuántas
/// vistas se parte la pantalla y `OPTION`,
/// `REPLAYS=2` juega hasta el final y saca las primeras repeticiones (`play-<slug>-repeticion-1-0.3`),
/// `LESSON=5,9` añade instantes del tutorial y `TIME` (0 día, 1 atardecer, 2 noche) lo demás. Los juega todos la CPU, para que haya acción.
fn activities(s: &mut Studio) {
    let var = |name: &str| std::env::var(name).ok();
    let number = |name: &str| var(name).and_then(|v| v.parse::<usize>().ok());
    let times: Vec<f32> = var("AT").unwrap_or("3,9".into()).split(',').filter_map(|t| t.parse().ok()).collect();
    // Los retos se graban igual, con el nombre `drill-<slug>`: los hace también la CPU.
    let drills = Drill::ALL.into_iter().filter(|d| d.info().ready).map(|d| (d.info().activity, Some(d), format!("drill-{}", d.info().slug)));
    let games = ActivityId::ALL.into_iter().filter(|a| a.spec().ready).map(|a| (a, None, format!("play-{}", a.spec().slug)));
    for (_, (id, drill, name)) in games.chain(drills).enumerate().filter(|(i, _)| part().is_none_or(|(k, n)| i % n == k)) {
        let spec = id.spec();
        if !s.only.as_ref().is_none_or(|o| o.split(',').any(|o| name.contains(o) || o.starts_with(&name))) {
            continue;
        }
        let (least, most) = spec.players;
        {
            let world = s.app.world_mut();
            // Un móvil que se fue: también a ese sitio lo lleva la CPU.
            let mut seats = world.resource_mut::<Seats>();
            // `PHONES=3`: con móviles, uno con sensores y el siguiente tocando.
            let phones = number("PHONES").unwrap_or(0);
            if phones == 0 {
                seats.join(1, "a");
                seats.leave(1);
            }
            (1..=phones).for_each(|k| { seats.join(10 + k as u64, &format!("t{k}")); });
            for (k, t) in world.resource_mut::<crate::motion::Trackers>().0.iter_mut().take(phones).enumerate() {
                t.signal.quiet = (k % 2 == 0).then_some(-6000.0);
            }
            let mut lobby = world.resource_mut::<Lobby>();
            lobby.choose(id);
            lobby.players = number("PLAYERS").unwrap_or(4).clamp(least, most);
            if let Some(k) = number("OPTION") {
                lobby.option = spec.option(k);
            }
            lobby.daytime = Daytime::ALL[number("TIME").unwrap_or(0) % 3];
        }
        crate::state::GHOSTS.store(number("PEOPLE").unwrap_or(0), std::sync::atomic::Ordering::Relaxed);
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
        if let Some(most) = number("REPLAYS") {
            replays(s, &name, most);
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

/// Juega hasta el final, fotografía las primeras repeticiones en tres momentos y dice cuánto duran.
fn replays(s: &mut Studio, name: &str, most: usize) {
    let (mut seen, mut all) = (vec![], 0);
    let mut on = false;
    while s.app.world().resource::<Match>().phase != Phase::Results && all < 40_000 {
        s.frames(1, false);
        all += 1;
        let now = s.app.world().resource::<crate::play::replay::Replay>().active();
        if now && !on { seen.push(0) }
        on = now;
        let n = seen.len();
        let Some(k) = seen.last_mut().filter(|_| now) else { continue };
        *k += 1;
        // Fotogramas de 0,05 s: la foto se lleva unos cuantos, y por eso van separadas.
        if n <= most && [4, 18, 32, 46].contains(k) {
            let at = *k as f32 * 0.05;
            s.snap(&format!("{name}-repeticion-{n}-{at:.1}"));
        }
    }
    let long: Vec<f32> = seen.iter().map(|k| *k as f32 * 0.05).collect();
    println!("{name}: {} s de partida; repeticiones de {long:.1?} s (sin contar las fotos)", all / 20);
}
