//! Cielo, sol y atmósfera. Cada escena elige un `Mood` y la luz cambia con suavidad: así
//! el tablero puede teñirse de rojo durante una erupción.

use std::f32::consts::TAU;

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, NotShadowCaster};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;

use crate::geo::*;
use crate::kit::Kit;
use crate::props;
use crate::ui::scenery::MainCamera;

/// Ambiente de una escena.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub sun: Color,
    pub lux: f32,
    pub ambient: Color,
    pub brightness: f32,
    /// Color del horizonte, al que se funde lo lejano.
    pub haze: Color,
    pub fog: (f32, f32),
    /// Tinte de la cúpula del cielo; pasa de 1 para compensar el revelado.
    pub tint: Color,
    /// Hasta dónde llegan las sombras; más lejos, más borrosas de cerca.
    pub reach: f32,
    /// Revelado cinematográfico; los menús son planos y no lo llevan.
    pub graded: bool,
}

impl Look {
    pub const MENU: Look = Look {
        sun: hex(0xfffaf2),
        lux: 4_300.0,
        ambient: hex(0xfff4f8),
        brightness: 500.0,
        haze: Color::WHITE,
        fog: (900.0, 1000.0),
        tint: Color::WHITE,
        reach: 95.0,
        graded: false,
    };
    pub const DAY: Look = Look {
        sun: hex(0xfff0d2),
        lux: 11_500.0,
        ambient: hex(0xe2efff),
        brightness: 850.0,
        haze: Color::srgb(0.74, 1.08, 1.3),
        fog: (70.0, 260.0),
        tint: Color::srgb(1.1, 1.22, 1.4),
        reach: 95.0,
        graded: true,
    };
    /// Isla Aventura: sol de media tarde, sombras largas y cálidas y bruma sobre el mar.
    pub const ISLE: Look = Look {
        sun: hex(0xffe9c0),
        lux: 12_600.0,
        ambient: hex(0xdcebff),
        brightness: 780.0,
        haze: Color::srgb(0.80, 1.06, 1.24),
        fog: (150.0, 520.0),
        tint: Color::srgb(1.1, 1.22, 1.4),
        reach: 190.0,
        graded: true,
    };
    /// Interior acogedor, con luz de lámpara.
    pub const INDOOR: Look = Look {
        sun: hex(0xffe3ba),
        lux: 8_200.0,
        ambient: hex(0xfff0dc),
        brightness: 1_050.0,
        haze: hex(0xffe9cf),
        fog: (60.0, 160.0),
        tint: Color::WHITE,
        reach: 95.0,
        graded: true,
    };
    /// Habitación a oscuras: mandan la luna y las lamparitas.
    pub const NIGHT: Look = Look {
        sun: hex(0xb9c8ff),
        lux: 5_600.0,
        ambient: hex(0xb7b6f2),
        brightness: 1_150.0,
        haze: hex(0x3a4388),
        fog: (40.0, 160.0),
        tint: hex(0x8f9cff),
        reach: 95.0,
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
        tint: hex(0x9a86ff),
        reach: 95.0,
        graded: true,
    };
    /// Invierno polar bajo la aurora.
    pub const ARCTIC: Look = Look {
        sun: hex(0xffe9d8),
        lux: 7_600.0,
        ambient: hex(0xc4dcff),
        brightness: 820.0,
        haze: hex(0x9cc6ea),
        fog: (45.0, 190.0),
        tint: Color::WHITE,
        reach: 95.0,
        graded: true,
    };
    pub const SUNSET: Look = Look {
        sun: hex(0xffc58a),
        lux: 10_500.0,
        ambient: hex(0xffd9c8),
        brightness: 800.0,
        haze: hex(0xffb98a),
        fog: (45.0, 190.0),
        tint: Color::WHITE,
        reach: 95.0,
        graded: true,
    };
    /// Selva: aire verdoso y húmedo.
    pub const JUNGLE: Look = Look {
        sun: hex(0xfff2c0),
        lux: 11_000.0,
        ambient: hex(0xd8ffd8),
        brightness: 800.0,
        haze: hex(0xbfe8c0),
        fog: (22.0, 110.0),
        tint: Color::srgb(1.1, 1.22, 1.3),
        reach: 95.0,
        graded: true,
    };
    /// Borde del espacio.
    pub const SPACE: Look = Look {
        sun: hex(0xfff6ea),
        lux: 9_500.0,
        ambient: hex(0x9fb4ff),
        brightness: 520.0,
        haze: hex(0x10163f),
        fog: (150.0, 420.0),
        tint: hex(0x2a3580),
        reach: 95.0,
        graded: true,
    };
    pub const ERUPTION: Look = Look {
        sun: hex(0xff9a5c),
        lux: 7_200.0,
        ambient: hex(0xffa58c),
        brightness: 620.0,
        haze: hex(0xd9583a),
        fog: (45.0, 260.0),
        tint: hex(0xff6a48),
        reach: 190.0,
        graded: true,
    };

    fn lerp(&self, o: &Look, k: f32) -> Look {
        let f = |a: f32, b: f32| a + (b - a) * k;
        Look {
            sun: mix(self.sun, o.sun, k),
            lux: f(self.lux, o.lux),
            ambient: mix(self.ambient, o.ambient, k),
            brightness: f(self.brightness, o.brightness),
            haze: mix(self.haze, o.haze, k),
            fog: (f(self.fog.0, o.fog.0), f(self.fog.1, o.fog.1)),
            tint: mix(self.tint, o.tint, k),
            reach: o.reach,
            graded: o.graded,
        }
    }
}

#[derive(Resource)]
pub struct Mood {
    pub want: Look,
    now: Look,
}

impl Mood {
    /// Cambio inmediato, para empezar una escena.
    pub fn cut(&mut self, l: Look) {
        (self.want, self.now) = (l, l);
    }
}

#[derive(Component)]
struct Sun;

/// Cúpula del cielo; su material se tiñe con el ambiente.
#[derive(Component)]
struct Dome;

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
        DirectionalLight { shadows_enabled: true, shadow_depth_bias: 0.03, shadow_normal_bias: 1.4, ..default() },
        shadows(Look::MENU.reach),
        Transform::from_xyz(5.5, 11.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn shadows(reach: f32) -> CascadeShadowConfig {
    CascadeShadowConfigBuilder { num_cascades: 3, first_cascade_far_bound: 14.0 * (reach / 95.0).sqrt(), maximum_distance: reach, ..default() }.build()
}

fn weather(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut mood: ResMut<Mood>,
    mut sun: Single<(&mut DirectionalLight, &mut CascadeShadowConfig), With<Sun>>,
    mut reach: Local<f32>,
    mut ambient: ResMut<GlobalAmbientLight>,
    camera: Single<(Entity, &Tonemapping, Option<&mut DistanceFog>), With<MainCamera>>,
    domes: Query<&MeshMaterial3d<StandardMaterial>, With<Dome>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let k = 1.0 - (-1.6 * time.delta_secs()).exp();
    let now = if mood.now == mood.want { mood.want } else { mood.now.lerp(&mood.want, k) };
    mood.bypass_change_detection().now = now;
    (sun.0.color, sun.0.illuminance) = (now.sun, now.lux);
    if *reach != now.reach {
        *reach = now.reach;
        *sun.1 = shadows(now.reach);
    }
    (ambient.color, ambient.brightness) = (now.ambient, now.brightness);
    for d in &domes {
        if materials.get(&d.0).is_some_and(|m| m.base_color != now.tint) && let Some(m) = materials.get_mut(&d.0) {
            m.base_color = now.tint;
        }
    }
    let (e, tone, fog) = camera.into_inner();
    let falloff = FogFalloff::Linear { start: now.fog.0, end: now.fog.1 };
    match fog {
        Some(mut f) => (f.color, f.falloff) = (now.haze, falloff),
        None => { commands.entity(e).insert(DistanceFog { color: now.haze, falloff, ..default() }); }
    }
    let want = if now.graded { Tonemapping::AcesFitted } else { Tonemapping::None };
    if *tone != want {
        commands.entity(e).insert(want);
    }
}

/// Mueve las nubes. Vistas desde muy arriba solo taparían el suelo, así que se esconden.
fn drift(time: Res<Time>, cam: Query<&GlobalTransform, With<MainCamera>>, mut q: Query<(&Drift, &mut Transform, &mut Visibility)>) {
    let height = cam.single().map_or(0.0, |c| c.translation().y);
    for (d, mut t, mut seen) in &mut q {
        seen.set_if_neq(if height > t.translation.y + 12.0 { Visibility::Hidden } else { Visibility::Inherited });
        t.translation.x += d.speed * time.delta_secs();
        if t.translation.x.abs() > d.limit {
            t.translation.x = -d.limit * d.speed.signum();
        }
    }
}

/// Cúpula con degradado del horizonte (`low`) al cenit (`high`).
pub fn dome(kit: &mut Kit, low: Color, high: Color) -> Entity {
    const R: f32 = 230.0;
    let mut g = Geo::new();
    g.surface(
        48,
        32,
        true,
        |u, v| sphere_dir(-u, v) * R,
        |p, _| {
            let t = (p.y / R).clamp(0.0, 1.0);
            mix(low, high, 1.0 - (1.0 - t).powf(2.6))
        },
    );
    let m = kit.materials.add(StandardMaterial { unlit: true, fog_enabled: false, ..default() });
    let dome = kit.geo(g, &m, Transform::IDENTITY);
    kit.commands.entity(dome).insert((NotShadowCaster, Dome));
    dome
}

/// Telón liso de dos colores tras una escena cerrada, como la gala.
pub fn spawn_around(kit: &mut Kit, root: Entity, low: Color, high: Color, gain: f32) {
    let e = kit.gradient_backdrop(Vec2::new(150.0, 70.0), &[(0.0, low), (0.42, low), (0.8, high), (1.0, high)], gain, Transform::from_xyz(0.0, 9.0, -45.0));
    kit.adopt(root, &[e]);
}

/// La cúpula, con nubes en movimiento.
pub fn spawn(kit: &mut Kit, low: Color, high: Color) -> Vec<Entity> {
    let mut all = vec![dome(kit, low, high)];
    let soft = kit.materials.add(StandardMaterial {
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        fog_enabled: false,
        emissive: LinearRgba::rgb(0.32, 0.36, 0.42),
        ..default()
    });
    let shapes = [0, 1, 2].map(|i| kit.meshes.add(props::cloud(i).build()));
    for i in 0..18 {
        let f = i as f32;
        let a = f / 18.0 * TAU + (f * 3.1).sin() * 0.3;
        let r = 95.0 + 38.0 * (f * 2.3).sin();
        let size = 7.5 + 4.0 * (f * 1.7).sin();
        let at = Vec3::new(a.cos() * r, 20.0 + 17.0 * (f * 1.3).cos().abs(), a.sin() * r);
        let e = kit.commands.spawn((
            Mesh3d(shapes[i % 3].clone()),
            MeshMaterial3d(soft.clone()),
            Transform::from_translation(at).with_scale(Vec3::new(size, size * 0.72, size)).with_rotation(Quat::from_rotation_y(f)),
            NotShadowCaster,
            Drift { speed: 0.7 + 0.25 * (f * 2.9).sin(), limit: 150.0 },
        ));
        all.push(e.id());
    }
    all
}
