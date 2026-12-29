//! Cámara principal, luces y el escenario 3D vivo que hay detrás de todos los menús.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::studio::Studio;
use crate::avatar::{Anim, AvatarAnim, AvatarSpec, spec};
use crate::geo::*;
use crate::kit::Kit;
use crate::network::AvatarChanged;
use crate::props;
use crate::sky::{Look, Mood};
use crate::state::*;

#[derive(Component)]
pub struct MainCamera;

/// Encuadre deseado. La cámara lo persigue con suavidad salvo si se pide un corte.
#[derive(Resource)]
pub struct CameraRig {
    pub eye: Vec3,
    pub look: Vec3,
    pub fov: f32,
    /// Rapidez de seguimiento.
    pub speed: f32,
    pub cut: bool,
    /// Sacudida que se amortigua sola.
    pub shake: f32,
    now: Framing,
    /// Velocidad de cada cosa: la cámara arranca y frena con suavidad.
    velocity: Framing,
    /// Vuelo en marcha: sus puntos, cuánto dura y por dónde va.
    flight: Option<(Vec<Framing>, f32, f32)>,
    /// Movimiento lento alrededor de un encuadre quieto.
    drift: Option<Drift>,
    /// Cuánto pesa ahora ese movimiento, de 0 a 1.
    drifting: f32,
}

/// Ojo, punto de mira y ángulo.
type Framing = (Vec3, Vec3, f32);

/// Vida para un plano que, si no, estaría congelado.
#[derive(Clone, Copy)]
struct Drift {
    /// Encuadre para el que se pidió: si alguien apunta a otro sitio, se apaga solo.
    home: Framing,
    /// Radianes a cada lado, en un vaivén de lado a lado.
    sway: f32,
    /// Parte de la distancia que se acerca, muy despacio.
    push: f32,
    t: f32,
}

impl Default for CameraRig {
    fn default() -> Self {
        let (eye, look, fov) = (Vec3::new(0.0, 2.3, 13.0), Vec3::new(0.0, 2.7, 0.0), 0.62);
        Self { eye, look, fov, speed: 3.0, cut: true, shake: 0.0, now: (eye, look, fov), velocity: (Vec3::ZERO, Vec3::ZERO, 0.0), flight: None, drift: None, drifting: 0.0 }
    }
}

impl CameraRig {
    pub fn aim(&mut self, eye: Vec3, look: Vec3, fov: f32) {
        (self.eye, self.look, self.fov) = (eye, look, fov);
    }

    pub fn cut_to(&mut self, eye: Vec3, look: Vec3, fov: f32) {
        self.aim(eye, look, fov);
        self.cut = true;
        (self.flight, self.drift, self.drifting) = (None, None, 0.0);
    }

    /// Mece la cámara `sway` radianes a cada lado del encuadre actual y la acerca una parte
    /// `push` de la distancia, muy despacio. Se apaga sola en cuanto se apunta a otro sitio.
    pub fn drift(&mut self, sway: f32, push: f32) {
        // Si ya se mecía, sigue por donde iba: así no hay salto.
        let t = self.drift.map_or(0.0, |d| d.t);
        self.drift = Some(Drift { home: (self.eye, self.look, self.fov), sway, push, t });
    }

    /// Plano secuencia: pasa por todos los encuadres en una sola curva, sale y llega con suavidad
    /// y se queda en el último. Empieza con un corte al primero. Apuntar a otro sitio lo
    /// interrumpe sin tirones.
    pub fn fly(&mut self, path: Vec<Framing>, seconds: f32) {
        let (Some(first), Some(last)) = (path.first().copied(), path.last().copied()) else { return };
        self.cut_to(first.0, first.1, first.2);
        self.aim(last.0, last.1, last.2);
        self.flight = Some((path, seconds, 0.0));
    }

    /// Avanza un paso. No depende de los fotogramas por segundo: la solución es exacta.
    fn step(&mut self, dt: f32) -> Framing {
        let want = (self.eye, self.look, self.fov);
        if std::mem::take(&mut self.cut) {
            self.now = self.flight.as_ref().map_or(want, |f| f.0[0]);
            self.velocity = default();
        } else if let Some((path, seconds, t)) = self.flight.as_mut().filter(|f| f.0.last() == Some(&want)) {
            *t += dt;
            let k = (*t / *seconds).min(1.0);
            let next = along(path, k * k * k * (k * (k * 6.0 - 15.0) + 10.0));
            // Se guarda la velocidad por si alguien interrumpe el vuelo.
            if dt > 0.0 {
                self.velocity = ((next.0 - self.now.0) / dt, (next.1 - self.now.1) / dt, (next.2 - self.now.2) / dt);
            }
            self.now = next;
            if k >= 1.0 {
                (self.flight, self.velocity) = (None, default());
            }
        } else {
            self.flight = None;
            // Muelle con amortiguación crítica: ni tirones al cambiar de objetivo ni rebotes. La
            // mirada llega un poco antes que el cuerpo, como al girar la cabeza.
            let w = self.speed * 1.75;
            damp(&mut self.now.0, &mut self.velocity.0, want.0, w, dt);
            damp(&mut self.now.1, &mut self.velocity.1, want.1, w * 1.15, dt);
            damp(&mut self.now.2, &mut self.velocity.2, want.2, w, dt);
        }
        let on = self.drift.is_some_and(|d| d.home == want) && self.flight.is_none();
        self.drifting += ((on as u8) as f32 - self.drifting) * (1.0 - (-1.3 * dt).exp());
        if self.flight.is_some() {
            return self.now;
        }
        let Some(d) = self.drift.as_mut().filter(|_| on || self.drifting > 1e-3) else {
            self.drift = None;
            return self.now;
        };
        d.t += dt;
        let (eye, look, fov) = self.now;
        let turn = Quat::from_rotation_y(d.sway * (d.t * 0.32).sin() * self.drifting);
        let close = 1.0 - d.push * (1.0 - (-0.12 * d.t).exp()) * self.drifting;
        let hover = Vec3::Y * (d.t * 0.47).sin() * d.sway * 0.8 * self.drifting;
        (look + turn * (eye - look) * close + hover, look, fov)
    }
}

/// Lleva `x` a `to` con un muelle de amortiguación crítica.
fn damp<V>(x: &mut V, v: &mut V, to: V, w: f32, dt: f32)
where
    V: Copy + std::ops::Add<Output = V> + std::ops::Sub<Output = V> + std::ops::Mul<f32, Output = V>,
{
    let d = *x - to;
    let k = (*v + d * w) * dt;
    let decay = (-w * dt).exp();
    *v = (*v - k * w) * decay;
    *x = to + (d + k) * decay;
}

/// Punto de una curva que pasa por todos los encuadres (Catmull-Rom).
fn along(path: &[Framing], k: f32) -> Framing {
    let last = path.len() - 1;
    let x = k.clamp(0.0, 1.0) * last as f32;
    let i = (x as usize).min(last.saturating_sub(1));
    let t = x - i as f32;
    let at = |j: isize| path[(i as isize + j).clamp(0, last as isize) as usize];
    let (a, b, c, d) = (at(-1), at(0), at(1), at(2));
    let curve = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| 0.5 * (b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t * t + (b * 3.0 - a - c * 3.0 + d) * t * t * t);
    (curve(a.0, b.0, c.0, d.0), curve(a.1, b.1, c.1, d.1), b.2 + (c.2 - b.2) * t)
}

/// Raíz de la escena 3D actual; al cambiar de escena se borra entera.
#[derive(Component)]
pub struct SceneRoot;

/// Fondo de los menús. Las capturas de la isla lo apagan para mover ellas la cámara.
#[derive(Resource, Default)]
pub struct Backdrop {
    pub off: bool,
}

#[derive(Resource, Default, PartialEq, Clone, Copy)]
enum Scenery {
    #[default]
    None,
    Menu,
}

/// Actores del menú (avatares de la portada, pedestales, Michael…).
#[derive(Component)]
struct Cast;

#[derive(Component)]
struct Float {
    base: Vec3,
    amp: f32,
    speed: f32,
    phase: f32,
}

/// Avatar de un pedestal de la sala; `drop` es su altura de caída.
#[derive(Component)]
struct OnPedestal {
    slot: usize,
    floor: f32,
    drop: f32,
    velocity: f32,
    mirrored: bool,
}

pub struct SceneryPlugin;

impl Plugin for SceneryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraRig>()
            .init_resource::<Scenery>()
            .init_resource::<Backdrop>()
            .insert_resource(ClearColor(hex(0xe6eaff)))
            .add_systems(Startup, setup)
            .add_systems(Update, (menu_backdrop, menu_cast, floating, landing).chain().run_if(|b: Res<Backdrop>| !b.off))
            .add_systems(PostUpdate, camera.before(TransformSystems::Propagate));
    }
}

fn setup(mut commands: Commands) {
    commands.spawn((
        MainCamera,
        IsDefaultUiCamera,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: 0.62, far: 9000.0, ..default() }),
        Tonemapping::None,
        Msaa::Sample4,
        Transform::default(),
    ));
}

pub fn camera(
    time: Res<Time>,
    mut rig: ResMut<CameraRig>,
    mut cam: Single<(&mut Transform, &mut Projection), With<MainCamera>>,
    window: Single<&Window>,
) {
    let (at, fov) = pose(&mut rig, &time);
    *cam.0 = at;
    lens(&mut cam.1, fov, window.width() / window.height().max(1.0));
}

/// Avanza un encuadre: dónde está la cámara, con su sacudida, y su ángulo.
pub fn pose(rig: &mut CameraRig, time: &Time) -> (Transform, f32) {
    let dt = time.delta_secs();
    let (eye, look, fov) = rig.step(dt);
    rig.shake *= (-5.0 * dt).exp();
    let t = time.elapsed_secs();
    let jolt = Vec3::new((t * 61.0).sin(), (t * 73.0).cos(), 0.0) * rig.shake;
    (Transform::from_translation(eye + jolt).looking_at(look + jolt * 0.5, Vec3::Y), fov)
}

/// Ajusta el ángulo. En ventanas estrechas se abre para que lo que cabía en 16:9 siga cabiendo; en
/// media pantalla, a medias: si no, todo se vería diminuto.
pub fn lens(projection: &mut Projection, fov: f32, aspect: f32) {
    if let Projection::Perspective(p) = projection {
        let fit = (16.0 / 9.0 / aspect.max(0.2)).max(1.0);
        let fit = if fit > 1.6 { fit.sqrt() * 1.05 } else { fit };
        p.fov = 2.0 * ((fov / 2.0).tan() * fit).atan();
    }
}

/// Fondo de los menús: un cielo suave de lavanda a melocotón con grandes manchas de luz.
fn backdrop_image() -> Image {
    const W: u32 = 512;
    const H: u32 = 256;
    let spots = [
        (Vec2::new(0.26, 0.72), 0.20, hex(0x9db4ff)), (Vec2::new(0.78, 0.8), 0.22, hex(0xc7a8ff)), (Vec2::new(0.6, 0.5), 0.17, hex(0xffc1cf)),
        (Vec2::new(0.12, 0.42), 0.15, hex(0xa6e6e2)), (Vec2::new(0.92, 0.45), 0.16, hex(0xffd7a8)), (Vec2::new(0.45, 0.95), 0.2, hex(0xa9d4ff)),
    ];
    let mut data = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        let v = 1.0 - y as f32 / (H - 1) as f32;
        for x in 0..W {
            let stops = [(0.0, hex(0xf7f8ff)), (0.3, hex(0xf0f1ff)), (0.55, hex(0xdadfff)), (1.0, hex(0xc3cdff))];
            let i = stops.iter().rposition(|s| s.0 <= v).unwrap_or(0).min(stops.len() - 2);
            let mut c = mix(stops[i].1, stops[i + 1].1, (v - stops[i].0) / (stops[i + 1].0 - stops[i].0));
            for (at, r, tint) in spots {
                let d = (Vec2::new(x as f32 / W as f32, v) - at) * Vec2::new(1.0, 0.55);
                c = mix(c, tint, 0.75 * (-d.length_squared() / (r * r)).exp());
            }
            data.extend(c.to_srgba().to_u8_array());
        }
    }
    Image::new(
        Extent3d { width: W, height: H, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn unlit(kit: &mut Kit, c: Color) -> Handle<StandardMaterial> {
    let alpha_mode = if c.alpha() < 1.0 { AlphaMode::Blend } else { AlphaMode::Opaque };
    kit.materials.add(StandardMaterial { base_color: c, unlit: true, alpha_mode, ..default() })
}

fn menu_backdrop(
    mut kit: Kit,
    screen: Res<State<Screen>>,
    mut scenery: ResMut<Scenery>,
    old: Query<Entity, With<SceneRoot>>,
    mut rig: ResMut<CameraRig>,
    mut clear: ResMut<ClearColor>,
    mut mood: ResMut<Mood>,
) {
    let want = if screen.get().in_game() { Scenery::None } else { Scenery::Menu };
    if *scenery == want {
        return;
    }
    *scenery = want;
    if want == Scenery::None {
        return;
    }
    old.iter().for_each(|e| kit.commands.entity(e).despawn());
    clear.0 = hex(0xe6eaff);
    mood.cut(Look::MENU);
    rig.cut = true;
    let root = kit.root(Transform::IDENTITY);
    kit.commands.entity(root).insert(SceneRoot);
    let mut kids = Vec::new();

    let image = kit.images.add(backdrop_image());
    let sky = kit.materials.add(StandardMaterial { base_color_texture: Some(image), unlit: true, ..default() });
    let quad = kit.meshes.add(Rectangle::new(96.0, 34.0));
    kids.push(
        kit.commands
            .spawn((Mesh3d(quad), MeshMaterial3d(sky), Transform::from_xyz(0.0, 11.0, -26.0), NotShadowCaster))
            .id(),
    );

    // Columnas en semicírculo, más altas hacia los lados.
    let mut columns = Geo::new();
    for i in 0..27 {
        let t = i as f32 / 26.0 * 2.0 - 1.0;
        let a = t * 1.25;
        let r = 17.0 + 3.0 * (i as f32 * 2.7).sin();
        let h = 1.7 + 6.2 * t.abs().powf(1.3) + 1.7 * (i as f32 * 1.9).sin().abs();
        let w = 0.5 + 0.42 * (i as f32 * 3.3).cos().abs();
        // Torres redondas de caramelo, cada una de su color y con una bola encima.
        let tint = [hex(0xb9a6ff), hex(0xffb3d1), hex(0xa4c8ff), hex(0xffd3a1), hex(0xa5e6d3)][i * 2 % 5];
        let at = Vec3::new(a.sin() * r, -1.0, 3.0 - a.cos() * r);
        let mut tower = Geo::new();
        tower.cylinder(at, w * 1.15, h + 1.0, 0.22, Color::WHITE);
        tower.torus(at + Vec3::Y * (h * 0.8 + 1.0), w * 1.15, 0.1, Color::WHITE);
        if i % 3 != 1 {
            tower.sphere(at + Vec3::Y * (h + 1.0 + w * 0.62), w * 0.7, Color::WHITE);
        }
        // Se funden con el suelo blanco por abajo.
        tower.paint(|p, _| mix(hex(0xf6f7ff), tint, ((p.y - 0.1) / 4.2).clamp(0.0, 0.85)));
        columns.append(&tower, Transform::IDENTITY);
    }
    let matte = kit.mats.toy.clone();
    let c = kit.geo(columns, &matte, Transform::IDENTITY);
    kit.commands.entity(c).insert(NotShadowCaster);
    kids.push(c);

    // Suelo: una base opaca muy abajo y la lámina pulida que tapa a medias los reflejos.
    let mut base = Geo::new();
    base.cylinder(Vec3::NEG_Y * 6.0, 70.0, 0.1, 0.01, Color::WHITE);
    let glow = kit.mats.glow.clone();
    kids.push(kit.geo(base, &glow, Transform::IDENTITY));
    let mut floor = Geo::new();
    floor.lathe(Vec3::ZERO, &[(26.0, 0.0), (0.0, 0.0)], 64, hex(0xf3f5fd));
    let fm = kit.mats.floor.clone();
    kids.push(kit.geo(floor, &fm, Transform::IDENTITY));
    let mut lines = Geo::new();
    for r in [9.2f32, 9.7, 13.4] {
        lines.lathe(Vec3::Y * 0.012, &[(r + 0.07, 0.0), (r, 0.0)], 96, hex(0xd3d9ff));
    }
    kids.push(kit.geo(lines, &glow, Transform::from_xyz(0.0, 0.0, 1.0)));

    // Aros de luz flotando al fondo.
    let halo = unlit(&mut kit, Color::srgba(1.0, 1.0, 1.0, 0.62));
    for i in 0..7 {
        let f = i as f32;
        let r = 0.7 + 0.55 * (f * 1.7).sin().abs();
        let mut g = Geo::new();
        g.torus_oriented(Vec3::ZERO, Quat::from_rotation_x(PI / 2.0), r, 0.06, Color::WHITE);
        let base = Vec3::new(-11.0 + f * 3.7, 6.3 + 1.6 * (f * 2.3).cos(), -12.0 - (f * 1.3).sin() * 2.0);
        let e = kit.geo(g, &halo, Transform::from_translation(base));
        kit.commands.entity(e).insert((NotShadowCaster, Float { base, amp: 0.5, speed: 0.25 + 0.05 * f, phase: f }));
        kids.push(e);
    }
    // Y globos entre las torres.
    for i in 0..9usize {
        let f = i as f32;
        let mesh = kit.cached_kind("globo de menú", i % 8, || crate::decor::balloon(lighten(PLAYER_COLORS[i % 8], 0.18)));
        let base = Vec3::new(-10.4 + f * 2.6, 4.2 + 2.0 * (f * 1.9).sin(), -9.5 - 2.0 * (f * 2.7).cos());
        let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(matte.clone()), Transform::from_translation(base).with_scale(Vec3::splat(1.25)), NotShadowCaster, Float { base, amp: 0.6, speed: 0.16 + 0.02 * f, phase: f * 1.3 }));
        kids.push(e.id());
    }
    kit.adopt(root, &kids);
}

fn floating(time: Res<Time<Real>>, mut q: Query<(&Float, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (f, mut at) in &mut q {
        let a = t * f.speed * TAU * 0.5 + f.phase;
        at.translation = f.base + Vec3::new((a * 0.7).cos() * 0.35, a.sin(), 0.0) * f.amp;
    }
}

/// Lugar de cada pedestal: una fila hasta 5 jugadores y dos al tresbolillo con más.
pub fn pedestal_spots(n: usize) -> Vec<Vec3> {
    let row = |count: usize, gap: f32, y: f32, z: f32, shift: f32| {
        (0..count).map(move |i| Vec3::new((i as f32 - (count as f32 - 1.0) / 2.0) * gap + shift, y, z))
    };
    if n <= 5 {
        let gap = if n == 5 { 2.05 } else { 2.5 };
        return row(n, gap, 0.0, 0.0, 0.0).collect();
    }
    let front = n.div_ceil(2);
    let back = n - front;
    let shift = if front == back { 0.55 } else { 0.0 };
    row(front, 2.1, 0.0, 1.0, -shift).chain(row(back, 2.4, 1.05, -1.7, shift)).collect()
}

/// Qué actores hacen falta; si cambia, se rehace el reparto.
#[derive(PartialEq, Clone, Default)]
enum Want {
    #[default]
    Nothing,
    Title,
    /// Reparto y si se aparta a los lados, para que el panel de ajustes no lo tape.
    Podiums(Vec<(AvatarSpec, bool)>, bool),
    Studio(Box<AvatarSpec>),
}

fn menu_cast(
    mut kit: Kit,
    screen: Res<State<Screen>>,
    seats: Res<Seats>,
    studio: Res<Studio>,
    old: Query<Entity, With<Cast>>,
    mut jumps: MessageReader<AvatarChanged>,
    mut have: Local<Want>,
    mut rig: ResMut<CameraRig>,
) {
    let want = match screen.get() {
        Screen::Title => Want::Title,
        // Antes de elegir deporte solo están las personas.
        Screen::Avatars => Want::Podiums((0..seats.span()).map(|i| (seats.0[i].spec.clone(), seats.human(i))).collect(), false),
        Screen::Studio => Want::Studio(Box::new(studio.draft.clone())),
        _ => Want::Nothing,
    };
    let jumping: Vec<usize> = jumps.read().map(|j| j.0).collect();
    if screen.get().in_game() {
        // La escena de juego ya ha borrado (o borrará) estos actores.
        if *have != Want::Nothing {
            old.iter().for_each(|e| kit.commands.entity(e).despawn());
            *have = Want::Nothing;
        }
        return;
    }
    rig.speed = 3.0;
    match &want {
        Want::Podiums(p, _) if p.len() > 5 => rig.aim(Vec3::new(0.0, 4.6, 16.6), Vec3::new(0.0, 1.45, 0.0), 0.5),
        Want::Podiums(..) => rig.aim(Vec3::new(0.0, 2.1, 10.4), Vec3::new(0.0, 1.12, 0.0), 0.5),
        Want::Studio(_) => rig.aim(Vec3::new(0.0, 1.5, 8.6), Vec3::new(0.0, 0.88, 0.0), 0.44),
        _ => rig.aim(Vec3::new(0.0, 2.3, 13.0), Vec3::new(0.0, 2.7, 0.0), 0.62),
    }
    if *have == want {
        return;
    }
    // Nunca del todo quieta: un vaivén que apenas se nota.
    rig.drift(0.03, 0.0);
    let before = std::mem::replace(&mut *have, want.clone());
    old.iter().for_each(|e| kit.commands.entity(e).despawn());
    match want {
        Want::Nothing => {}
        Want::Title => title_cast(&mut kit),
        Want::Podiums(specs, aside) => {
            let mut spots = pedestal_spots(specs.len());
            if aside {
                spots.iter_mut().zip([-3.85, 3.85]).for_each(|(at, x)| at.x = x);
            }
            let prev = if let Want::Podiums(p, was) = before && was == aside { p } else { Vec::new() };
            for (i, (spec, human)) in specs.iter().enumerate() {
                // Solo cae quien estrena aspecto; al entrar, caen todos escalonados.
                let drop = if prev.is_empty() {
                    2.5 + i as f32 * 0.55
                } else if prev.get(i).map(|p| &p.0) != Some(spec) || jumping.contains(&i) {
                    2.6
                } else {
                    0.0
                };
                let color = if *human { PLAYER_COLORS[i] } else { hex(0xc3c5ce) };
                pedestal_actor(&mut kit, spots[i], i, spec, color, drop);
            }
        }
        Want::Studio(spec) => {
            let drop = if matches!(before, Want::Studio(_)) { 0.0 } else { 2.6 };
            pedestal_actor(&mut kit, Vec3::new(0.0, 0.0, 1.0), 0, &spec, PLAYER_COLORS[7], drop);
        }
    }
}

fn pedestal_actor(kit: &mut Kit, at: Vec3, slot: usize, spec: &AvatarSpec, color: Color, drop: f32) {
    const H: f32 = 0.14;
    let gloss = kit.mats.satin.clone();
    let base = kit.geo(props::pedestal(0.78, H, color), &gloss, Transform::from_translation(at));
    kit.commands.entity(base).insert(Cast);
    if at.y > 0.1 {
        // La fila de atrás se apoya en una columna.
        let mut g = Geo::new();
        g.cylinder(Vec3::ZERO, 0.62, at.y, 0.03, hex(0xf0f2ff));
        let e = kit.toy(g, Transform::from_xyz(at.x, 0.0, at.z));
        kit.commands.entity(e).insert(Cast);
    }
    let floor = at.y + H;
    let tilt = Quat::from_rotation_y(-at.x * 0.045);
    let e = kit.avatar_playing(spec, Transform::from_xyz(at.x, floor + drop, at.z).with_rotation(tilt), Anim::Idle, slot as f32 * 1.3);
    kit.commands.entity(e).insert((Cast, OnPedestal { slot, floor, drop, velocity: 0.0, mirrored: false }));
    if at.y < 0.1 {
        let m = Transform::from_xyz(at.x, -floor - drop, at.z).with_rotation(tilt).with_scale(Vec3::new(1.0, -1.0, 1.0));
        let e = crate::avatar::build::spawn(kit, spec, m, true);
        kit.commands.entity(e).insert((
            Cast,
            AvatarAnim::new(Anim::Idle, slot as f32 * 1.3),
            OnPedestal { slot, floor, drop, velocity: 0.0, mirrored: true },
        ));
    }
}

/// Los avatares recién llegados caen en su pedestal y lo celebran.
fn landing(
    time: Res<Time<Real>>,
    seats: Res<Seats>,
    mut q: Query<(&mut OnPedestal, &mut Transform, &mut AvatarAnim)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (mut p, mut t, mut a) in &mut q {
        if p.drop > 0.0 {
            p.velocity += 16.0 * dt;
            p.drop = (p.drop - p.velocity * dt).max(0.0);
            a.play(Anim::Jump);
            if p.drop == 0.0 {
                p.velocity = 1.4; // segundos de celebración
                a.play(Anim::Cheer);
            }
        } else if p.velocity > 0.0 {
            p.velocity -= dt;
        } else {
            a.play(if seats.0[p.slot].ready { Anim::Wave } else { Anim::Idle });
        }
        let y = p.floor + p.drop;
        t.translation.y = if p.mirrored { -y } else { y };
    }
}

fn title_cast(kit: &mut Kit) {
    let cast = spec::presets();
    // x, y, z, radio, color del aro, gesto
    let stars: [(f32, f32, f32, f32, u32, Anim); 8] = [
        (-6.6, 5.6, -2.0, 1.35, 0xbdf5c8, Anim::Jump),
        (-5.0, 1.75, 1.5, 1.5, 0xff9be0, Anim::Party),
        (-2.35, 1.5, 0.5, 0.78, 0xffb3e4, Anim::Cheer),
        (3.4, 6.7, -2.5, 0.95, 0xbfe6ff, Anim::Wave),
        (0.95, 1.5, 0.5, 0.78, 0xffd99a, Anim::Wave),
        (5.4, 2.0, 1.2, 1.4, 0xc9c2ff, Anim::Jump),
        (6.6, 5.5, -2.0, 1.4, 0xbdf5c8, Anim::HoldHands),
        (-4.45, 6.75, -3.0, 0.85, 0xffdca6, Anim::Party),
    ];
    for (i, (x, y, z, r, c, anim)) in stars.into_iter().enumerate() {
        let base = Vec3::new(x, y, z);
        let root = kit.root(Transform::from_translation(base));
        kit.commands.entity(root).insert((
            Cast,
            Float { base, amp: 0.2, speed: 0.22 + 0.03 * i as f32, phase: i as f32 * 1.9 },
        ));
        let mut g = Geo::new();
        // Aro plano, como una pegatina de luz.
        g.lathe(Vec3::ZERO, &[(r, 0.0), (r * 0.8, 0.0)], 64, Color::WHITE);
        let m = unlit(kit, hex(c).with_alpha(0.72));
        let ring = kit.geo(g, &m, Transform::from_xyz(0.0, 0.0, -0.55).with_rotation(Quat::from_rotation_x(PI / 2.0)));
        kit.commands.entity(ring).insert(NotShadowCaster);
        let a = kit.avatar_playing(
            &cast[i],
            Transform::from_xyz(0.0, -0.8 * r / 1.2, 0.0)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, -x * 0.07, 0.0, (i as f32 * 2.1).sin() * 0.22))
                .with_scale(Vec3::splat(r / 1.18)),
            anim,
            i as f32 * 0.7,
        );
        kit.adopt(root, &[ring, a]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un segundo de cámara a otra velocidad de refresco acaba en el mismo sitio.
    #[test]
    fn camera_does_not_depend_on_the_frame_rate() {
        let run = |fps: usize, fly: bool| {
            let mut rig = CameraRig { cut: false, ..default() };
            if fly {
                rig.fly(vec![(Vec3::ZERO, Vec3::X, 0.5), (Vec3::Y * 9.0, Vec3::X, 0.7), (Vec3::Z * 5.0, Vec3::ZERO, 0.6)], 1.6);
                rig.step(0.0);
            } else {
                rig.aim(Vec3::new(5.0, 1.0, 2.0), Vec3::ZERO, 0.4);
            }
            (0..fps).for_each(|_| { rig.step(1.0 / fps as f32); });
            rig.now
        };
        for fly in [false, true] {
            let (slow, fast) = (run(24, fly), run(240, fly));
            assert!(slow.0.distance(fast.0) < 0.01 && slow.1.distance(fast.1) < 0.01 && (slow.2 - fast.2).abs() < 0.01, "{slow:?} {fast:?}");
        }
    }

    #[test]
    fn a_flight_lands_on_its_last_shot_and_can_be_interrupted() {
        let end = (Vec3::new(0.0, 2.0, 9.0), Vec3::Y, 0.5);
        let mut rig = CameraRig::default();
        rig.fly(vec![(Vec3::new(-9.0, 9.0, 9.0), Vec3::ZERO, 0.8), (Vec3::new(3.0, 3.0, 5.0), Vec3::Y, 0.6), end], 2.0);
        rig.drift(0.1, 0.1);
        let mut before = rig.step(0.0);
        assert_eq!(before.0, Vec3::new(-9.0, 9.0, 9.0));
        for k in 0..240 {
            if k == 180 {
                assert_eq!((rig.now, rig.flight.is_none()), (end, true));
                assert!(rig.drift.is_some() && before.0 != end.0, "al posarse, la cámara se mece");
                rig.aim(Vec3::X * 4.0, Vec3::ZERO, 0.5);
            }
            let now = rig.step(1.0 / 60.0);
            assert!(now.0.distance(before.0) < 0.8, "tirón en {k}");
            before = now;
        }
        // Y a medio vuelo: sin saltos.
        rig.fly(vec![(Vec3::ZERO, Vec3::X, 0.5), end], 2.0);
        (0..60).for_each(|_| { rig.step(1.0 / 60.0); });
        let mid = rig.now.0;
        rig.aim(Vec3::ZERO, Vec3::X, 0.5);
        assert!(rig.step(1.0 / 60.0).0.distance(mid) < 0.5 && rig.flight.is_none());
    }

    #[test]
    fn pedestals_never_overlap() {
        for n in 1..=MAX_PLAYERS {
            let s = pedestal_spots(n);
            assert_eq!(s.len(), n);
            for (i, a) in s.iter().enumerate() {
                assert!(a.x.abs() < 5.2);
                assert!(s[..i].iter().all(|b| a.distance(*b) > 1.7), "{n} jugadores");
            }
        }
    }
}
