//! Cámara principal, luces y el escenario 3D vivo que hay detrás de todos los menús.

use std::f32::consts::PI;

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;

use super::studio::Studio;
use crate::avatar::{Anim, AvatarAnim, AvatarSpec, spec};
use crate::catalog::Sport;
use crate::geo::*;
use crate::island::{self, views};
use crate::kit::Kit;
use crate::network::AvatarChanged;
use crate::props;
use crate::sky::Mood;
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
pub struct Cast;

/// Avatar de un pedestal de la sala; `drop` es su altura de caída.
#[derive(Component)]
struct OnPedestal {
    slot: usize,
    floor: f32,
    drop: f32,
    velocity: f32,
}

pub struct SceneryPlugin;

impl Plugin for SceneryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraRig>()
            .init_resource::<Scenery>()
            .init_resource::<Backdrop>()
            .insert_resource(ClearColor(hex(0xbfe3f7)))
            .add_systems(Startup, setup)
            .add_systems(Update, (menu_backdrop, menu_cast, landing).chain().run_if(|b: Res<Backdrop>| !b.off))
            .add_systems(PostUpdate, (camera, escort).chain().before(TransformSystems::Propagate));
    }
}

fn setup(mut commands: Commands) {
    commands.spawn((
        MainCamera,
        // La 8 es la de lo que solo ve una persona (`views::Only`).
        bevy::camera::visibility::RenderLayers::from_layers(&[0, 8]),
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

/// Encuadre de cada pantalla sobre la isla, en las coordenadas de la plaza de los menús.
fn shot(screen: Screen, sport: Sport, crowd: usize, t: f32) -> Framing {
    // Las que enseñan avatares, en la plaza misma.
    match screen {
        Screen::Avatars if crowd > 5 => return (Vec3::new(0.0, 4.6, 16.6), Vec3::new(0.0, 1.45, 0.0), 0.5),
        Screen::Avatars => return (Vec3::new(0.0, 2.1, 10.4), Vec3::new(0.0, 1.12, 0.0), 0.5),
        Screen::Studio => return (Vec3::new(0.0, 1.5, 8.6), Vec3::new(0.0, 0.88, 0.0), 0.44),
        _ => {}
    }
    let (eye, look, fov) = match screen {
        // Portada: vuelo lento de lado a lado por delante de la bahía, siempre con el volcán al fondo.
        Screen::Title => {
            let a = 1.05 * (t * 0.045).sin();
            let r = 560.0 + 90.0 * (t * 0.031).cos();
            (Vec3::new(a.sin() * r, 98.0 + 26.0 * (t * 0.057).sin(), 150.0 + a.cos() * r), Vec3::new(-10.0, 66.0, 0.0), 0.74)
        }
        Screen::Activities | Screen::Setup => {
            let v = views::court(sport);
            let at = island::venue(sport).transform();
            (at.transform_point(v.0), at.transform_point(v.1), v.2)
        }
        _ => views::named(match screen {
            Screen::Room => "embarcadero",
            Screen::Sports => "bahia",
            Screen::Training => "polideportivo",
            Screen::Fitness | Screen::Tour => "playa",
            Screen::Profile => "faro",
            Screen::Records => "ruinas",
            Screen::Options => "puente",
            _ => "paseo",
        }),
    };
    let home = island::plaza().at;
    (eye - home, look - home, fov)
}

/// Vuelo entre dos encuadres: levanta el morro, gira por el camino corto y no roza el monte.
fn journey(from: Framing, to: Framing) -> (Vec<Framing>, f32) {
    const LEGS: usize = 8;
    let home = island::plaza().at;
    let far = from.0.distance(to.0);
    let turn = |f: Framing| Transform::from_translation(f.0).looking_at(f.1, Vec3::Y).rotation;
    let (qa, qb) = (turn(from), turn(to));
    let path = (0..=LEGS).map(|k| {
        if k == 0 { return from }
        if k == LEGS { return to }
        let t = k as f32 / LEGS as f32;
        let mut eye = from.0.lerp(to.0, t) + Vec3::Y * 0.18 * far.min(500.0) * (t * PI).sin();
        eye.y = eye.y.max(island::height(eye.x + home.x, eye.z + home.z) - home.y + 9.0);
        let reach = from.0.distance(from.1) * (1.0 - t) + to.0.distance(to.1) * t;
        (eye, eye + qa.slerp(qb, t) * Vec3::NEG_Z * reach, from.2 + (to.2 - from.2) * t)
    });
    (path.collect(), 1.1 + 1.3 * (far / 500.0).min(1.0))
}

/// La isla detrás de los menús: la coloca al salir de un partido y lleva la cámara de un encuadre
/// a otro según la pantalla. La luz es la del momento del día elegido.
fn menu_backdrop(
    mut commands: Commands,
    time: Res<Time<Real>>,
    screen: Res<State<Screen>>,
    lobby: Res<Lobby>,
    seats: Res<Seats>,
    mut scenery: ResMut<Scenery>,
    old: Query<Entity, With<SceneRoot>>,
    mut rig: ResMut<CameraRig>,
    mut mood: ResMut<Mood>,
    mut clock: Local<f32>,
    mut shown: Local<Option<(Screen, Option<Sport>, bool)>>,
) {
    let want = if screen.get().in_game() { Scenery::None } else { Scenery::Menu };
    let entering = *scenery != want;
    *scenery = want;
    if want == Scenery::None {
        *shown = None;
        return;
    }
    let screen = *screen.get();
    if entering {
        old.iter().for_each(|e| commands.entity(e).despawn());
        commands.queue(|world: &mut World| island::settle_at(world, island::plaza()));
        mood.cut(lobby.daytime.look());
    }
    let look = lobby.daytime.look();
    if mood.want != look {
        mood.want = look;
    }
    // El vuelo de la portada espera a que la cámara llegue.
    if screen == Screen::Title && rig.flight.is_none() {
        *clock += time.delta_secs().min(0.1);
    }
    let crowd = seats.span();
    let to = shot(screen, lobby.sport, crowd, *clock);
    let place = (screen, matches!(screen, Screen::Activities | Screen::Setup).then_some(lobby.sport), crowd > 5 && screen == Screen::Avatars);
    // De las actividades a la preparación no se mueve nada: es la misma sede.
    let same = shown.is_some_and(|s| s == place || (s.1.is_some() && s.1 == place.1));
    rig.speed = 3.0;
    if entering {
        rig.cut_to(to.0, to.1, to.2);
    } else if !same {
        let (path, seconds) = journey(rig.now, to);
        rig.fly(path, seconds);
    } else {
        rig.aim(to.0, to.1, to.2);
    }
    *shown = Some(place);
    if screen != Screen::Title && (entering || !same) {
        // Nunca del todo quieta: un vaivén que apenas se nota.
        rig.drift(0.03, 0.0);
    }
}

/// Va con la cámara: sitio en su propio marco (derecha, arriba y adelante) y fase del vaivén.
#[derive(Component)]
struct Escort(Vec3, f32);

fn escort(time: Res<Time<Real>>, cam: Single<&Transform, With<MainCamera>>, mut q: Query<(&Escort, &mut Transform), Without<MainCamera>>) {
    let t = time.elapsed_secs();
    for (e, mut at) in &mut q {
        let side = Vec3::new((t * 0.31 + e.1).sin() * 0.7, (t * 0.47 + e.1).sin() * 0.55, (t * 0.23 + e.1).cos() * 0.8);
        let flat = Quat::from_rotation_y(cam.rotation.to_euler(EulerRot::YXZ).0);
        let p = e.0 + side;
        // Sin copiar el cabeceo de la cámara: un globo cuelga siempre recto.
        at.translation = cam.translation + cam.rotation * Vec3::new(p.x, p.y, -p.z);
        at.rotation = flat * Quat::from_rotation_z(0.03 * (t * 0.6 + e.1).sin());
    }
}

/// Lugar de cada pedestal: una fila hasta 5 jugadores y dos al tresbolillo con más.
pub fn pedestal_spots(n: usize) -> Vec<Vec3> {
    let row = |count: usize, gap: f32, y: f32, z: f32, shift: f32| {
        (0..count).map(move |i| Vec3::new((i as f32 - (count as f32 - 1.0) / 2.0) * gap + shift, y, z))
    };
    if n <= 5 {
        let gap = if n == 5 { 1.8 } else { 2.5 };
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
    if *have == want {
        return;
    }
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
    kit.commands.entity(e).insert((Cast, OnPedestal { slot, floor, drop, velocity: 0.0 }));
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
        t.translation.y = p.floor + p.drop;
    }
}

/// Los avatares de la portada: en la cesta de dos globos que vuelan con la cámara.
fn title_cast(kit: &mut Kit) {
    let cast = spec::presets();
    let rides: [(Vec3, [Color; 2], &[(usize, Anim)]); 2] = [
        (Vec3::new(-14.0, -4.6, 26.0), [hex(0xff6f61), hex(0xffd23f)], &[(1, Anim::Wave), (0, Anim::Cheer)]),
        (Vec3::new(14.2, -5.2, 26.0), [hex(0x2fb8ac), Color::WHITE], &[(5, Anim::Cheer), (7, Anim::Wave)]),
    ];
    for (i, (at, colors, who)) in rides.into_iter().enumerate() {
        let root = kit.root(Transform::from_translation(Vec3::NEG_Y * 500.0));
        kit.commands.entity(root).insert((Cast, Escort(at, i as f32 * 2.1)));
        let mut kids = vec![kit.toy(island::hot_air_balloon(colors), Transform::IDENTITY)];
        for (k, (n, anim)) in who.iter().enumerate() {
            let x = k as f32 * 1.1 - 0.55;
            let at = Transform::from_xyz(x, 0.32, 0.1).with_rotation(Quat::from_rotation_y(-0.3 * x - at.x * 0.016)).with_scale(Vec3::splat(1.15));
            kids.push(kit.avatar_playing(&cast[*n], at, *anim, (i * 2 + k) as f32 * 0.9));
        }
        kit.adopt(root, &kids);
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

    /// Ningún encuadre de los menús, ni el vuelo de uno a otro, se mete en el monte.
    #[test]
    fn menus_never_fly_through_the_ground() {
        const SCREENS: [Screen; 14] = [Screen::Tour, Screen::Title, Screen::Room, Screen::Avatars, Screen::Sports, Screen::Activities, Screen::Training, Screen::Fitness, Screen::Profile, Screen::Records, Screen::Options, Screen::PadTest, Screen::Studio, Screen::Setup];
        let home = island::plaza().at;
        let clear = |p: Vec3| p.y + home.y - island::height(p.x + home.x, p.z + home.z).max(0.0);
        for a in SCREENS {
            for b in SCREENS {
                let (from, to) = (shot(a, Sport::Tennis, 4, 0.0), shot(b, Sport::Disc, 4, 60.0));
                let (path, _) = journey(from, to);
                for k in 0..=80 {
                    let p = along(&path, k as f32 / 80.0);
                    assert!(p.0.is_finite() && p.1.is_finite() && clear(p.0) > 1.2, "de {a:?} a {b:?}, en {k}: a {} m del suelo", clear(p.0));
                }
            }
        }
        for s in Sport::ALL {
            assert!(clear(shot(Screen::Setup, s, 1, 0.0).0) > 1.2, "{s:?}");
        }
        for k in 0..400 {
            assert!(clear(shot(Screen::Title, Sport::Air, 1, k as f32).0) > 40.0);
        }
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
