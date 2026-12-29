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
use crate::kit::Kit;
use crate::play::{Match, Phase};
use crate::state::*;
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
            self.app.world_mut().run_system_once(move |mut q: Query<&mut Camera, Without<Off>>| q.iter_mut().filter(|c| c.order >= 0).for_each(|mut c| c.is_active = on)).unwrap();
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
    // Los gestos más forzados, con pantalón y con falda.
    s.stage("poses", eye + Vec3::Y * 0.6, Vec3::Y * 1.3, 0.62, |kit| {
        use crate::avatar::Anim::*;
        let mut v = vec![floor(kit, Tex::Sand)];
        for (i, a) in [Run, Run, Jump, Sit, Wave, Cheer, Climb, Sit, Think, Carry, Slam, Run].into_iter().enumerate() {
            let q = Quat::from_rotation_y(if [0, 1, 2, 3, 6, 7, 10].contains(&i) { 1.0 } else { 0.0 });
            let at = Transform::from_xyz((i % 6) as f32 * 1.15 - 2.9, 0.0, if i < 6 { 0.0 } else { -2.5 }).with_rotation(q);
            v.push(kit.avatar_playing(&spec::presets()[[0, 3, 5, 1, 2, 7, 11, 6, 9, 4, 13, 15][i]], at, a, 0.33));
        }
        v
    });
}

#[test]
#[ignore = "necesita una tarjeta gráfica o un controlador por software"]
fn shots() {
    let mut s = Studio::new();
    s.run(0.5);
    island(&mut s);
    sights(&mut s);
    avatars(&mut s);
    posters(&mut s);
    menus(&mut s);
    activities(&mut s);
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
    let actors: Vec<Entity> = world.query_filtered::<Entity, With<crate::ui::scenery::SceneRoot>>().iter(world).collect();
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
    join(s, 3);
    for (name, screen) in screens {
        let name = format!("menu-{name}");
        if s.wants(&name) {
            s.act(UiAction::Goto(screen));
            // Las miniaturas del menú se fotografían de una en una.
            s.run(if screen == Screen::Sports { 8.0 } else { 3.0 });
            s.snap(&name);
        }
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

/// Cada actividad que ya se puede jugar: `play-<slug>-tutorial`, `play-<slug>-<segundo>` y
/// `play-<slug>-final`. `AT=3,8,15` elige los segundos, `PLAYERS` cuántos juegan y `OPTION` y
/// `TIME` (0 día, 1 atardecer, 2 noche) lo demás. Los juega todos la CPU, para que haya acción.
fn activities(s: &mut Studio) {
    let var = |name: &str| std::env::var(name).ok();
    let number = |name: &str| var(name).and_then(|v| v.parse::<usize>().ok());
    let times: Vec<f32> = var("AT").unwrap_or("3,9".into()).split(',').filter_map(|t| t.parse().ok()).collect();
    for id in ActivityId::ALL {
        let spec = id.spec();
        let name = format!("play-{}", spec.slug);
        if !spec.ready || !s.only.as_ref().is_none_or(|o| o.split(',').any(|o| name.contains(o) || o.starts_with(&name))) {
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
        s.act(UiAction::Start);
        s.run(1.0);
        s.snap(&format!("{name}-tutorial"));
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
