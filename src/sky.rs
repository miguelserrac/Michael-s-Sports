//! Cielo, sol y atmósfera. Cada escena elige un ambiente (`Look`) y la luz pasa a él con
//! suavidad. El cielo lo pinta el sombreador (`Kind::Sky`): degradado, sol o luna, nubes y
//! estrellas, y de sus mismos colores sale la bruma.

use std::f32::consts::TAU;

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, NotShadowCaster, NotShadowReceiver};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;

use crate::geo::*;
use crate::island::Ground;
use crate::kit::{Kit, Mats};
use crate::props;
use crate::surface::{Air, Surface};
use crate::ui::scenery::MainCamera;

/// Ambiente de una escena.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub sun: Color,
    pub lux: f32,
    /// Hacia dónde está el sol (o la luna), visto desde la sede: se juega mirando a −Z.
    pub toward: Vec3,
    pub ambient: Color,
    pub brightness: f32,
    /// Color del horizonte, al que se funde lo lejano.
    pub haze: Color,
    /// Lo alto del cielo.
    pub zenith: Color,
    /// Resplandor junto al sol; el alfa es cuánto enciende el horizonte.
    pub glow: Color,
    pub cloud: Color,
    /// Cuánto cielo tapan las nubes, de 0 a 1.
    pub cover: f32,
    /// 0 de día, 1 de noche cerrada: enciende ventanas, farolas y estrellas.
    pub night: f32,
    /// Dónde empieza la bruma y dónde lo tapa todo.
    pub fog: (f32, f32),
    /// Hasta dónde llegan las sombras; más lejos, más borrosas de cerca.
    pub reach: f32,
    /// Revelado cinematográfico; los estudios planos no lo llevan.
    pub graded: bool,
}

impl Look {
    /// Estudio blanco, sin isla.
    pub const MENU: Look = Look {
        sun: hex(0xfffaf2),
        lux: 4_300.0,
        toward: Vec3::new(5.5, 11.0, 8.0),
        ambient: hex(0xfff4f8),
        brightness: 500.0,
        haze: Color::WHITE,
        zenith: Color::WHITE,
        glow: Color::WHITE,
        cloud: Color::WHITE,
        cover: 0.0,
        night: 0.0,
        fog: (900.0, 1000.0),
        reach: 95.0,
        graded: false,
    };
    /// Mañana luminosa: sol alto a la espalda, mar turquesa y cúmulos.
    pub const ISLE: Look = Look {
        sun: hex(0xffeccb),
        lux: 11_600.0,
        toward: Vec3::new(5.5, 10.0, 7.0),
        ambient: hex(0xdcebff),
        brightness: 820.0,
        haze: Color::linear_rgb(0.36, 0.95, 1.70),
        zenith: Color::linear_rgb(0.050, 0.34, 1.25),
        glow: Color::linear_rgba(1.6, 1.45, 1.15, 0.12),
        cloud: Color::linear_rgb(1.75, 1.75, 1.75),
        cover: 0.42,
        night: 0.0,
        fog: (260.0, 3400.0),
        reach: 190.0,
        graded: true,
    };
    /// Sol bajo por la izquierda, sombras largas y el horizonte encendido.
    pub const SUNSET: Look = Look {
        sun: hex(0xffab66),
        lux: 11_500.0,
        toward: Vec3::new(-0.86, 0.27, -0.42),
        ambient: hex(0xffcfc4),
        brightness: 760.0,
        haze: Color::linear_rgb(1.02, 0.50, 0.36),
        zenith: Color::linear_rgb(0.13, 0.17, 0.46),
        glow: Color::linear_rgba(2.5, 1.05, 0.32, 1.0),
        cloud: Color::linear_rgb(1.55, 0.72, 0.58),
        cover: 0.62,
        night: 0.22,
        fog: (200.0, 3000.0),
        reach: 190.0,
        graded: true,
    };
    /// Luna llena: azul hondo, y las luces del pueblo encendidas.
    pub const NIGHT: Look = Look {
        sun: hex(0xb4c8ff),
        lux: 3_300.0,
        toward: Vec3::new(0.42, 0.52, -0.78),
        ambient: hex(0x8ea6ff),
        brightness: 620.0,
        haze: Color::linear_rgb(0.040, 0.082, 0.190),
        zenith: Color::linear_rgb(0.006, 0.014, 0.060),
        glow: Color::linear_rgba(0.80, 0.92, 1.15, 0.05),
        cloud: Color::linear_rgb(0.085, 0.115, 0.205),
        cover: 0.36,
        night: 1.0,
        fog: (200.0, 3200.0),
        reach: 190.0,
        graded: true,
    };
    /// Plató con focos.
    pub const STAGE: Look = Look {
        sun: hex(0xfff1e2),
        lux: 6_800.0,
        ambient: hex(0xcfc4ff),
        brightness: 760.0,
        haze: hex(0x34206b),
        fog: (45.0, 150.0),
        graded: true,
        ..Look::MENU
    };

    fn lerp(&self, o: &Look, k: f32) -> Look {
        let f = |a: f32, b: f32| a + (b - a) * k;
        Look {
            sun: mix(self.sun, o.sun, k),
            lux: f(self.lux, o.lux),
            ambient: mix(self.ambient, o.ambient, k),
            brightness: f(self.brightness, o.brightness),
            toward: self.toward.normalize().slerp(o.toward.normalize(), k),
            haze: blend(self.haze, o.haze, k),
            zenith: blend(self.zenith, o.zenith, k),
            glow: blend(self.glow, o.glow, k),
            cloud: blend(self.cloud, o.cloud, k),
            cover: f(self.cover, o.cover),
            night: f(self.night, o.night),
            fog: (f(self.fog.0, o.fog.0), f(self.fog.1, o.fog.1)),
            reach: o.reach,
            graded: o.graded,
        }
    }
}

/// Mezcla de luces: en lineal, que aquí hay colores más claros que el blanco.
fn blend(a: Color, b: Color, k: f32) -> Color {
    Color::LinearRgba(LinearRgba::from_vec4(a.to_linear().to_vec4().lerp(b.to_linear().to_vec4(), k)))
}

#[derive(Resource)]
pub struct Mood {
    pub want: Look,
    /// La luz de este instante.
    pub now: Look,
}

impl Mood {
    /// Cambio inmediato, para empezar una escena.
    pub fn cut(&mut self, l: Look) {
        (self.want, self.now) = (l, l);
    }
}

#[derive(Component)]
struct Sun;

/// Capa de lo que solo da sombra: el sol la ve y las cámaras no. Sirve para que algo con mucho
/// detalle, y `NotShadowCaster`, proyecte la sombra de una malla sencilla.
pub const SHADE: usize = 30;

/// Nube que cruza el cielo despacio y reaparece por el otro lado.
#[derive(Component)]
pub struct Drift {
    pub speed: f32,
    pub limit: f32,
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Mood { want: Look::MENU, now: Look::MENU })
        .insert_resource(GlobalAmbientLight::default())
        .add_systems(Startup, setup)
        .add_systems(Update, (weather, drift));
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Sun,
        RenderLayers::from_layers(&[0, SHADE]),
        DirectionalLight { shadows_enabled: true, shadow_depth_bias: 0.03, shadow_normal_bias: 1.4, ..default() },
        shadows(Look::MENU.reach, 3),
        Transform::from_translation(Look::MENU.toward).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn shadows(reach: f32, cascades: usize) -> CascadeShadowConfig {
    CascadeShadowConfigBuilder { num_cascades: cascades, first_cascade_far_bound: 14.0 * (reach / 95.0).sqrt(), maximum_distance: reach, ..default() }.build()
}

fn weather(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut mood: ResMut<Mood>,
    picture: Res<crate::pulse::Picture>,
    ground: Res<Ground>,
    mut sun: Single<(&mut DirectionalLight, &mut CascadeShadowConfig, &mut Transform), With<Sun>>,
    mut reach: Local<(f32, usize)>,
    mut ambient: ResMut<GlobalAmbientLight>,
    cameras: Query<(Entity, &Tonemapping, &Camera, &GlobalTransform, Option<&mut DistanceFog>, Has<MainCamera>), With<Camera3d>>,
    mats: Res<Mats>,
    mut surfaces: ResMut<Assets<Surface>>,
) {
    let k = 1.0 - (-1.6 * time.delta_secs()).exp();
    let now = if mood.now == mood.want { mood.want } else { mood.now.lerp(&mood.want, k) };
    mood.bypass_change_detection().now = now;
    let quality = picture.quality;
    (sun.0.color, sun.0.illuminance) = (now.sun, now.lux);
    *sun.2 = Transform::IDENTITY.looking_to(-now.toward, Vec3::Y);
    (ambient.color, ambient.brightness) = (now.ambient, now.brightness);
    let end = now.fog.1 * quality.sight();
    let falloff = FogFalloff::Linear { start: now.fog.0.min(end * 0.5), end };
    let mut lift = 0.0;
    for (e, tone, camera, at, fog, main) in cameras {
        // Las del fotomatón van a lo suyo.
        if camera.order < 0 { continue }
        if main { lift = at.translation().y.max(0.0) }
        match fog {
            Some(mut f) => (f.color, f.falloff) = (now.haze, falloff.clone()),
            None => { commands.entity(e).insert(DistanceFog { color: now.haze, falloff: falloff.clone(), ..default() }); }
        }
        let want = if now.graded { Tonemapping::AcesFitted } else { Tonemapping::None };
        if *tone != want {
            commands.entity(e).insert(want);
        }
    }
    // Desde el aire las sombras tienen que llegar más lejos; a escalones, para no temblar.
    let far = (0.75 * (lift / 50.0).max(1.0).log2().round()).exp2().min(4.0);
    let want = (now.reach * quality.shade(picture.views) * far, quality.cascades(picture.views));
    if *reach != want {
        *reach = want;
        *sun.1 = shadows(want.0, want.1);
    }
    let v = |c: Color| c.to_linear().to_vec4();
    let (origin, turn) = ground.origin();
    let air = Air {
        frame: Vec4::new(origin.x, origin.z, turn.cos(), turn.sin()),
        place: Vec4::new(origin.y, now.night, now.cover, 260.0 * quality.sight()),
        zenith: v(now.zenith).with_w(quality.detail()),
        haze: v(now.haze),
        glow: v(now.glow),
        cloud: v(now.cloud),
    };
    if surfaces.get(&mats.sky).is_some_and(|s| *s.extension.air() != air) {
        for h in mats.outdoors() {
            if let Some(s) = surfaces.get_mut(h) { s.extension.set_air(air) }
        }
    }
}

fn drift(time: Res<Time>, mut q: Query<(&Drift, &mut Transform)>) {
    for (d, mut t) in &mut q {
        t.translation.x += d.speed * time.delta_secs();
        if t.translation.x.abs() > d.limit {
            t.translation.x = -d.limit * d.speed.signum();
        }
    }
}

/// Telón liso de dos colores tras una escena cerrada, como la gala.
pub fn spawn_around(kit: &mut Kit, root: Entity, low: Color, high: Color, gain: f32) {
    let e = kit.gradient_backdrop(Vec2::new(150.0, 70.0), &[(0.0, low), (0.42, low), (0.8, high), (1.0, high)], gain, Transform::from_xyz(0.0, 9.0, -45.0));
    kit.adopt(root, &[e]);
}

/// El cielo de la isla y las nubes con cuerpo, que cruzan despacio por encima del volcán.
pub fn spawn(kit: &mut Kit) -> Vec<Entity> {
    let mut g = Geo::new();
    g.surface(32, 24, true, |u, v| sphere_dir(-u, v), |_, _| Color::WHITE);
    let sky = kit.mats.sky.clone();
    let dome = kit.geo(g, &sky, Transform::IDENTITY);
    kit.commands.entity(dome).insert((NotShadowCaster, NotShadowReceiver, NoFrustumCulling));
    let mut all = vec![dome];
    let toy = kit.mats.toy.clone();
    let shapes = [0, 1, 2].map(|i| kit.cached_kind("nube", i, || props::cloud(i)));
    for i in 0..16 {
        let f = i as f32;
        let a = f / 16.0 * TAU + (f * 3.1).sin() * 0.3;
        let r = 420.0 + 260.0 * (f * 2.3).sin();
        let size = 34.0 + 16.0 * (f * 1.7).sin();
        let at = Vec3::new(a.cos() * r, 262.0 + 70.0 * (f * 1.3).cos().abs(), a.sin() * r);
        let e = kit.commands.spawn((
            Mesh3d(shapes[i % 3].clone()),
            MeshMaterial3d(toy.clone()),
            Transform::from_translation(at).with_scale(Vec3::new(size, size * 0.6, size)).with_rotation(Quat::from_rotation_y(f)),
            NotShadowCaster,
            NotShadowReceiver,
            Drift { speed: 2.2 + 0.8 * (f * 2.9).sin(), limit: 900.0 },
        ));
        all.push(e.id());
    }
    all
}
