//! Público de las gradas: crece con el rango de quien juega y vive el partido.
//!
//! ```ignore
//! // En `setup` o en `venue`: grada de 12 m y cuatro filas, de cara al +Z de `at`.
//! kids.push(crowd::stand(kit, at, 12.0, 4));
//! // Solo gente, donde ya hay asientos: cada sitio es el suelo que pisan, mirando hacia +Z.
//! kids.push(crowd::people(kit, Transform::IDENTITY, &spots));
//!
//! // En `play`, con `mut mood: ResMut<crowd::Mood>` y `mut gaze: ResMut<crowd::Gaze>`:
//! mood.cheer(0.3);            // aplauden; cerca de 1 se ponen en pie y saltan
//! mood.sigh();                // «¡uuuy!»: manos a la cabeza
//! gaze.0 = Some(ball);        // siguen la bola con la mirada
//! gaze.wave();                // la ola, de punta a punta
//! ```
//!
//! La gente que viene depende de la habilidad de la mejor persona: cuatro amigos al empezar, lleno
//! con PRO (y banderines) y pancartas con Leyenda. No hay que hacer nada: se llena solo.
//!
//! Cada espectador son seis mallas compartidas por todos los que se le parecen, así que la tarjeta
//! gráfica los dibuja por tandas.

use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::Match;
use crate::avatar::spec::{HAIR_COLORS, SKINS};
use crate::decor::dice;
use crate::geo::*;
use crate::island::quality::Quality;
use crate::kit::Kit;
use crate::progress::Progress;
use crate::pulse::Picture;
use crate::progress::skill::{LEGEND, PRO};
use crate::state::*;
use crate::textures::{Painter, Tex};

/// Lo que siente el público: de 0 (tranquilo) a 1 (en pie); por debajo de 0, el chasco. Se calma
/// solo.
#[derive(Resource, Default)]
pub struct Mood(pub f32);

impl Mood {
    /// Una buena jugada levanta a la gente.
    pub fn cheer(&mut self, how: f32) {
        self.0 = (self.0.max(0.0) + how).clamp(0.0, 1.0);
    }

    /// Se ha escapado por poco.
    pub fn sigh(&mut self) {
        self.0 = -1.0;
    }
}

/// Adónde mira la gente, en el mundo; sin nada, al frente.
#[derive(Resource)]
pub struct Gaze(pub Option<Vec3>, f32);

impl Default for Gaze {
    fn default() -> Self {
        Self(None, WAVE)
    }
}

/// Segundos que tarda la ola en recorrer una grada.
const WAVE: f32 = 2.6;

impl Gaze {
    pub fn wave(&mut self) {
        self.1 = 0.0;
    }
}

/// Parte de los asientos que se ocupa según la habilidad de la mejor persona.
pub fn turnout(points: f32) -> f32 {
    0.07 + 0.93 * (points / PRO).clamp(0.0, 1.0).powf(0.8)
}

/// Grada: su aforo no cambia si lleva puntos fijos.
#[derive(Component)]
struct Stand(Option<f32>);

/// Alguien del público de un deporte que dibuja el suyo: solo viene cuando le toca, igual que los
/// demás. El número es su orden de llegada, de 0 a 1.
#[derive(Component)]
pub struct Guest(pub f32);

/// Lo que lleva alguien en las manos.
#[derive(Clone, Copy, PartialEq)]
enum Prop {
    None,
    /// Banderín: solo con PRO.
    Flag,
    /// Pancarta: solo con Leyenda.
    Banner,
}

#[derive(Component)]
struct Fan {
    stand: Entity,
    /// Orden de llegada, de 0 a 1: el primero está aunque no haya casi nadie.
    order: f32,
    /// Lo que le cuesta levantarse, de 0 a 1.
    calm: f32,
    phase: f32,
    /// Sitio a lo ancho de la grada, de 0 a 1.
    along: f32,
    prop: Prop,
    held: Entity,
    thighs: Entity,
    torso: Entity,
    arms: [Entity; 2],
    /// Altura (0 sentado, 1 en pie) y su velocidad.
    up: Vec2,
    /// Giro hacia la jugada y postura de los brazos: subir y juntar.
    turn: f32,
    pose: Vec2,
}

const KNEE: Vec3 = Vec3::new(0.0, 0.44, 0.20);
const THIGH: f32 = 0.40;
const SHOULDER: Vec3 = Vec3::new(0.165, 0.455, 0.0);
/// Gente distinta: cada uno con su ropa y su pelo.
const FOLK: usize = 14;
const PITCH: f32 = 0.92;
const RISE: f32 = 0.44;
const SEAT: f32 = 0.62;

const TROUSERS: [Color; 4] = [hex(0x3b5578), hex(0x6b5b4b), hex(0x2f3a4a), hex(0xd9cbb0)];

/// Espectador `k`: lo que lleva.
struct Folk {
    skin: Color,
    shirt: Color,
    hair: Color,
    trousers: Color,
    long: bool,
    hat: bool,
}

fn folk(k: usize) -> Folk {
    let pick = |salt: usize, n: usize| (dice(k * 7 + salt) * n as f32) as usize % n;
    Folk {
        skin: hex(SKINS[pick(1, SKINS.len())]),
        shirt: lighten(PLAYER_COLORS[k % 8], if k >= 8 { 0.35 } else { 0.08 }),
        hair: hex(HAIR_COLORS[pick(2, HAIR_COLORS.len().min(6))]),
        trousers: TROUSERS[pick(3, 4)],
        long: k % 3 == 1,
        hat: k % 5 == 2,
    }
}

/// Cápsula de pocas caras: de lejos basta, y son muchas.
fn rod(g: &mut Geo, a: Vec3, b: Vec3, ra: f32, rb: f32, c: Color) {
    let (long, q) = (a.distance(b), Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y)));
    const RIM: [(f32, f32); 4] = [(0.0, 1.0), (0.62, 0.78), (0.95, 0.30), (1.0, 0.0)];
    g.surface(10, 7, true, |u, v| {
        let (k, s) = ((v * 7.0).round() as usize, -(u * TAU));
        let (r, y) = if k < 4 { (RIM[k].0 * ra, -RIM[k].1 * ra) } else { (RIM[7 - k].0 * rb, long + RIM[7 - k].1 * rb) };
        a + q * Vec3::new(r * s.cos(), y, r * s.sin())
    }, |_, _| c);
}

/// Pantorrillas y zapatillas: lo que no se mueve.
fn shins(f: &Folk) -> Geo {
    let mut g = Geo::new();
    for s in [-1.0f32, 1.0] {
        rod(g.tex(Tex::Cloth), KNEE + Vec3::X * s * 0.085, Vec3::new(s * 0.09, 0.09, 0.19), 0.062, 0.050, f.trousers);
        g.tex(Tex::Plain).ellipsoid_res(Vec3::new(s * 0.09, 0.045, 0.235), Vec3::new(0.050, 0.045, 0.100), CREAM, 10, 6);
    }
    g
}

const CREAM: Color = hex(0xf6efe2);

/// Muslos con el origen en las rodillas, hacia atrás.
fn thighs(f: &Folk) -> Geo {
    let mut g = Geo::new();
    for s in [-1.0f32, 1.0] {
        rod(g.tex(Tex::Cloth), Vec3::X * s * 0.085, Vec3::new(s * 0.080, 0.0, -THIGH), 0.064, 0.082, f.trousers);
    }
    g
}

/// Tronco y cabeza, con el origen en la cadera.
fn torso(f: &Folk) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Cloth).lathe(Vec3::ZERO, &[(0.0, -0.10), (0.10, -0.085), (0.150, -0.03), (0.152, 0.10), (0.158, 0.30), (0.150, 0.42), (0.105, 0.50), (0.050, 0.525)], 16, f.shirt);
    g.nudge(|p| Vec3::new(p.x * 1.12, p.y, p.z * 0.74));
    rod(g.tex(Tex::Skin), Vec3::Y * 0.48, Vec3::Y * 0.58, 0.050, 0.050, f.skin);
    let c = Vec3::new(0.0, 0.745, 0.015);
    g.ellipsoid_res(c, Vec3::new(0.158, 0.185, 0.165), f.skin, 18, 12);
    g.ellipsoid_res(c + Vec3::new(0.0, -0.015, 0.165), Vec3::new(0.022, 0.020, 0.022), f.skin, 8, 6);
    for s in [-1.0f32, 1.0] {
        g.tex(Tex::Skin).ellipsoid_res(c + Vec3::new(s * 0.158, 0.0, -0.01), Vec3::new(0.022, 0.038, 0.028), f.skin, 8, 6);
        g.tex(Tex::Plain).ellipsoid_res(c + Vec3::new(s * 0.058, 0.020, 0.149), Vec3::new(0.0165, 0.025, 0.012), hex(0x2b1d20), 8, 6);
        rod(&mut g, c + Vec3::new(s * 0.036, 0.066, 0.153), c + Vec3::new(s * 0.080, 0.066, 0.139), 0.0065, 0.005, darken(f.hair, 0.3));
    }
    let smile: Vec<Vec3> = (0..=8).map(|i| { let a = (i as f32 / 8.0 - 0.5) * 1.5; c + Vec3::new(a * 0.062, -0.082 + 0.030 * a * a, 0.150 - 0.022 * a * a) }).collect();
    g.tube(&smile, 0.0075, hex(0x8a2f3a));
    // Melena o pelo corto: un casco que deja la cara libre.
    g.tex(Tex::Hair).surface(20, 12, true, |u, v| {
        let d = sphere_dir(u, v);
        let low = if f.long { -0.75 } else { -0.10 };
        let edge = if d.z > 0.15 { 0.42 } else { low };
        let y = d.y.max(edge);
        let k = ((1.0 - y * y).max(0.0) / (1.0 - d.y * d.y).max(1e-4)).sqrt().min(1.0);
        c + Vec3::new(d.x * k * 0.178, y * 0.205 + 0.004, d.z * k * 0.182 - 0.012)
    }, |_, _| f.hair);
    if f.hat {
        g.tex(Tex::Cloth).surface(20, 8, true, |u, v| { let d = sphere_dir(u, 0.62 + 0.38 * v); c + Vec3::new(d.x * 0.196, d.y * 0.224, d.z * 0.200 - 0.01) }, |_, _| f.shirt);
        g.ellipsoid_res(c + Vec3::new(0.0, 0.078, 0.200), Vec3::new(0.120, 0.012, 0.085), darken(f.shirt, 0.15), 14, 6);
    }
    g
}

/// Lo que da sombra por el tronco y la cabeza: son cientos, y con todo su detalle pesaban más que
/// el resto de la escena.
fn shade() -> Geo {
    let mut g = Geo::new();
    g.lathe(Vec3::ZERO, &[(0.0, -0.09), (0.145, -0.03), (0.150, 0.40), (0.05, 0.53)], 8, CREAM);
    g.nudge(|p| Vec3::new(p.x * 1.10, p.y, p.z * 0.74));
    g.ellipsoid_res(Vec3::new(0.0, 0.75, 0.0), Vec3::new(0.165, 0.190, 0.165), CREAM, 8, 6);
    g
}

/// Cuelga de alguien sentado, que ya no da la suya, esa sombra sencilla.
pub fn cast_simply(kit: &mut Kit, body: Entity, at: Transform) {
    let mesh = kit.cached("espectador: sombra", shade);
    let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(kit.mats.shade.clone()), at)).id();
    kit.commands.entity(body).insert(NotShadowCaster).add_child(e);
}

/// Un brazo con el origen en el hombro y las manos hacia delante, como apoyadas en las rodillas.
fn arm(f: &Folk, s: f32) -> Geo {
    let mut g = Geo::new();
    let elbow = Vec3::new(s * 0.055, -0.215, 0.060);
    rod(g.tex(Tex::Cloth), Vec3::ZERO, elbow * 0.55, 0.054, 0.050, f.shirt);
    rod(g.tex(Tex::Skin), elbow * 0.45, elbow, 0.040, 0.036, f.skin);
    rod(&mut g, elbow, HAND * Vec3::new(s, 1.0, 1.0), 0.036, 0.030, f.skin);
    g.ellipsoid_res(HAND * Vec3::new(s, 1.0, 1.0) + Vec3::new(0.0, -0.012, 0.030), Vec3::new(0.026, 0.044, 0.050), f.skin, 10, 7);
    g
}

const HAND: Vec3 = Vec3::new(-0.030, -0.285, 0.265);

/// Banderín, con el origen en la mano.
fn flag(k: usize) -> Geo {
    let mut g = Geo::new();
    g.tex(Tex::Wood).capsule(Vec3::Y * -0.08, Vec3::Y * 0.62, 0.011, 0.009, hex(0xe6d6b8));
    g.tex(Tex::Cloth).surface(12, 2, false, |u, v| Vec3::new(0.40 * u, 0.40 + (v - 0.5) * 0.26 * (1.0 - u) + 0.13, 0.03 * (u * 6.0).sin()), |_, _| PLAYER_COLORS[k % 8]);
    g.surface(12, 2, false, |u, v| Vec3::new(0.40 * u, 0.40 + (0.5 - v) * 0.26 * (1.0 - u) + 0.13, 0.03 * (u * 6.0).sin()), |_, _| PLAYER_COLORS[k % 8]);
    g
}

const SLOGANS: [&str; 5] = ["¡LEYENDA!", "¡VAMOS!", "¡CRACK!", "¡OLÉ!", "¡BRAVO!"];
/// Medio ancho y medio alto de una pancarta.
const CLOTH: Vec2 = Vec2::new(0.62, 0.24);

fn banner_cloth() -> Geo {
    let mut g = Geo::new();
    // Por las dos caras, para que también se lea desde atrás.
    for s in [1.0f32, -1.0] {
        g.surface(14, 3, false, |u, v| Vec3::new((u - 0.5) * 2.0 * CLOTH.x * s, (v - 0.5) * 2.0 * CLOTH.y - 0.025 * (u * PI).sin(), s * (0.004 + 0.014 * (u * 9.0).sin().abs())), |_, _| Color::WHITE);
    }
    g.map_uv(|p| Vec2::new(0.5 + 0.5 * p.x / CLOTH.x * p.z.signum(), 0.5 - 0.25 * p.y / CLOTH.x));
    g
}

fn slogan(k: usize) -> Image {
    let c = PLAYER_COLORS[(k * 3) % 8];
    let mut p = Painter::new(256, lighten(c, 0.88));
    let h = 0.36 * (8.0 / SLOGANS[k].chars().count() as f32).min(1.25);
    p.rect(Vec2::ZERO, Vec2::new(0.96, 0.34), 0.04, c);
    p.rect(Vec2::ZERO, Vec2::new(0.92, 0.30), 0.03, lighten(c, 0.90));
    p.text(SLOGANS[k], Vec2::new(0.0, 0.0), 0.0, h * 0.62, darken(c, 0.25));
    p.image()
}

/// Gradería de `rows` filas y `w` metros, de cara a +Z, con gente. La primera fila pisa `y = 0`;
/// cada una sube 0,44 m y se aleja 0,92.
pub fn stand(kit: &mut Kit, at: Transform, w: f32, rows: usize) -> Entity {
    stand_for(kit, at, w, rows, None)
}

/// Lo mismo con el aforo de alguien que tiene `points` de habilidad, para maquetas y galas.
pub fn stand_for(kit: &mut Kit, at: Transform, w: f32, rows: usize, points: Option<f32>) -> Entity {
    let mesh = kit.cached_kind("gradería", (w * 20.0) as usize * 16 + rows, || bleachers(w, rows));
    let toy = kit.mats.toy.clone();
    let steps = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), Transform::IDENTITY)).id();
    let n = (w / SEAT).floor().max(1.0) as usize;
    let mut spots = vec![];
    for r in 0..rows {
        for k in 0..n {
            let id = r * 61 + k;
            let x = (k as f32 + 0.5) / n as f32 * w - w / 2.0 + 0.10 * (dice(id + 9) - 0.5);
            spots.push(Transform::from_xyz(x, r as f32 * RISE, -(r as f32) * PITCH));
        }
    }
    let e = crew(kit, at, &spots, points);
    kit.adopt(e, &[steps]);
    e
}

/// Solo la gente, donde ya hay asientos: cada sitio es el suelo que pisan, con el asiento detrás a
/// 0,38 m de alto.
pub fn people(kit: &mut Kit, at: Transform, spots: &[Transform]) -> Entity {
    crew(kit, at, spots, None)
}

fn bleachers(w: f32, rows: usize) -> Geo {
    let mut g = Geo::new();
    for r in 0..rows {
        let (y, z) = (r as f32 * RISE, -(r as f32) * PITCH);
        g.tex(Tex::Concrete).block(Vec3::new(0.0, y / 2.0 - 0.10, z - 0.06), Vec3::new(w / 2.0 + 0.1, y / 2.0 + 0.10, PITCH / 2.0), if r % 2 == 0 { hex(0xf1e4d2) } else { hex(0xe6d7c3) });
        // Banco de tablas sobre patas.
        for k in 0..3 {
            g.tex(Tex::Wood).rounded_box(Vec3::new(0.0, y + 0.345, z - 0.10 - 0.125 * k as f32), Vec3::new(w / 2.0, 0.022, 0.054), 0.012, if k == 1 { hex(0xd9a469) } else { hex(0xcf975a) });
        }
        let legs = (w / 1.6).ceil() as usize;
        for k in 0..=legs {
            let x = (k as f32 / legs as f32 - 0.5) * (w - 0.3);
            g.tex(Tex::Metal).tube(&[Vec3::new(x, y, z - 0.08), Vec3::new(x, y + 0.31, z - 0.10), Vec3::new(x, y + 0.31, z - 0.36), Vec3::new(x, y, z - 0.38)], 0.020, hex(0x51606c));
        }
    }
    // Barandillas a los lados y detrás.
    let (top, back) = (rows as f32 * RISE, -(rows as f32 - 0.5) * PITCH - 0.06);
    let rail = hex(0x2f8f8a);
    for h in [0.55f32, 1.0] {
        for s in [-1.0f32, 1.0] {
            let x = s * (w / 2.0 + 0.06);
            g.tex(Tex::Metal).tube(&[Vec3::new(x, h, 0.30), Vec3::new(x, top - RISE + h, back)], 0.026, rail);
        }
        g.tube(&[Vec3::new(-w / 2.0 - 0.06, top - RISE + h, back), Vec3::new(w / 2.0 + 0.06, top - RISE + h, back)], 0.026, rail);
    }
    for r in 0..rows {
        for s in [-1.0f32, 1.0] {
            let (x, y, z) = (s * (w / 2.0 + 0.06), r as f32 * RISE, -(r as f32) * PITCH + 0.28);
            g.capsule(Vec3::new(x, y, z), Vec3::new(x, y + 1.0, z), 0.024, 0.024, rail);
        }
    }
    g
}

fn crew(kit: &mut Kit, at: Transform, spots: &[Transform], points: Option<f32>) -> Entity {
    let stand = kit.root(at);
    kit.commands.entity(stand).insert(Stand(points));
    let toy = kit.mats.toy.clone();
    // Lo ancho que es, para la ola.
    let (lo, hi) = spots.iter().fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(t.translation.x), b.max(t.translation.x)));
    let fans: Vec<Entity> = spots
        .iter()
        .enumerate()
        .map(|(i, spot)| {
            let id = i * 13 + (at.translation.x * 7.0 + at.translation.z * 3.0).abs() as usize;
            let k = (dice(id + 1) * FOLK as f32) as usize % FOLK;
            let who = folk(k);
            let part = |kit: &mut Kit, name: &'static str, kind: usize, make: &dyn Fn() -> Geo, at: Transform| {
                let mesh = kit.cached_kind(name, kind, make);
                kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), at)).id()
            };
            // Nadie mide lo mismo, y los niños abundan.
            let size = if dice(id + 4) < 0.22 { 0.80 } else { 0.95 + 0.12 * dice(id + 5) };
            let order = dice(id + 2);
            let prop = if order < 0.9 && i % 9 == 4 { Prop::Banner } else if dice(id + 3) < 0.20 { Prop::Flag } else { Prop::None };
            let e = part(kit, "espectador: pies", k, &|| shins(&who), Transform { scale: Vec3::splat(size), ..*spot });
            let legs = part(kit, "espectador: muslos", k, &|| thighs(&who), Transform::from_translation(KNEE));
            let body = part(kit, "espectador: cuerpo", k, &|| torso(&who), Transform::from_translation(KNEE - Vec3::Z * THIGH));
            let arms = [1.0f32, -1.0].map(|s| part(kit, "espectador: brazo", k * 2 + usize::from(s < 0.0), &|| arm(&who, s), Transform::from_translation(SHOULDER * Vec3::new(s, 1.0, 1.0))));
            let held = match prop {
                Prop::None => kit.root(Transform::IDENTITY),
                Prop::Flag => part(kit, "banderín del público", k % 8, &|| flag(k), Transform::from_translation(HAND * Vec3::new(-1.0, 1.0, 1.0) + Vec3::Z * 0.03)),
                Prop::Banner => {
                    let j = i / 9 % SLOGANS.len();
                    let (mesh, paint) = (kit.cached("pancarta", banner_cloth), kit.surface("pancarta", j, || slogan(j)));
                    kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(paint), Transform::from_xyz(0.0, 1.20, 0.16))).id()
                }
            };
            kit.adopt(e, &[legs, body]);
            kit.adopt(body, &arms);
            cast_simply(kit, body, Transform::IDENTITY);
            // El banderín va en la mano derecha; la pancarta, por encima de la cabeza.
            kit.adopt(if prop == Prop::Flag { arms[1] } else { body }, &[held]);
            for x in arms.into_iter().chain([held, body]) {
                kit.commands.entity(x).insert(NotShadowCaster);
            }
            let along = (spot.translation.x - lo) / (hi - lo).max(0.1);
            kit.commands.entity(e).insert((
                Fan { stand, order, calm: dice(id + 6), phase: dice(id + 7) * TAU, along, prop, held, thighs: legs, torso: body, arms, up: Vec2::ZERO, turn: 0.0, pose: Vec2::ZERO },
                Visibility::Hidden,
            ));
            e
        })
        .collect();
    kit.adopt(stand, &fans);
    stand
}

/// Lo que hace alguien ahora mismo: en pie (de 0 a 1), brazos arriba (en radianes), palmas juntas
/// (de 0 a 1) y salto.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Doing {
    up: f32,
    raise: f32,
    shut: f32,
    hop: f32,
}

fn doing(mood: f32, calm: f32, phase: f32, t: f32, wave: f32, prop: Prop) -> Doing {
    let up = f32::from(mood > 0.42 + 0.5 * calm || wave > 0.3);
    let wild = mood > 0.62 + 0.35 * calm;
    let beat = t * (13.0 + 3.0 * (phase * 3.0).sin()) + phase;
    let clapping = mood > 0.05 + 0.18 * calm;
    if mood < -0.12 - 0.3 * calm {
        // Manos a la cabeza.
        return Doing { up: 0.0, raise: 2.05, shut: 0.55, hop: 0.0 };
    }
    if wave > 0.05 || wild || prop == Prop::Banner {
        let swing = 0.18 * (t * 5.0 + phase).sin();
        return Doing { up, raise: if prop == Prop::Banner { 2.75 } else { 2.55 + swing }, shut: 0.0, hop: if wild { (t * 8.0 + phase).sin().max(0.0) * 0.09 } else { 0.0 } };
    }
    if clapping {
        return Doing { up, raise: 1.05 + 0.25 * calm, shut: 0.62 + 0.38 * beat.sin(), hop: 0.0 };
    }
    if prop == Prop::Flag {
        return Doing { up, raise: 1.15 + 0.25 * (t * 2.2 + phase).sin(), shut: 0.0, hop: 0.0 };
    }
    // En calma, alguno se rasca o se acomoda de vez en cuando.
    Doing { up, raise: 0.10 + 0.08 * (t * 0.7 + phase).sin(), shut: 0.25, hop: 0.0 }
}

#[expect(clippy::too_many_arguments)]
fn attend(
    game: Res<Match>,
    session: Res<Session>,
    progress: Res<Progress>,
    picture: Res<Picture>,
    stands: Query<&Stand>,
    fresh: Query<(), Or<(Added<Fan>, Added<Guest>)>>,
    mut fans: Query<(&Fan, &mut Visibility)>,
    mut guests: Query<(&Guest, &mut Visibility), Without<Fan>>,
    mut held: Query<&mut Visibility, (Without<Fan>, Without<Guest>)>,
    mut last: Local<Option<(f32, Quality)>>,
) {
    let sport = game.id.sport();
    let best = session.players.iter().filter(|p| !p.cpu).map(|p| progress.skill(&p.spec.id, sport)).fold(0.0, f32::max);
    let now = (best, picture.quality);
    if *last == Some(now) && fresh.is_empty() {
        return;
    }
    *last = Some(now);
    for (g, mut v) in &mut guests {
        v.set_if_neq(if g.0 < turnout(best) * picture.quality.crowd() { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (f, mut v) in &mut fans {
        let points = stands.get(f.stand).ok().and_then(|s| s.0).unwrap_or(best);
        let here = f.order < turnout(points) * picture.quality.crowd();
        v.set_if_neq(if here { Visibility::Inherited } else { Visibility::Hidden });
        let carries = match f.prop { Prop::None => false, Prop::Flag => points >= PRO, Prop::Banner => points >= LEGEND };
        if let Ok(mut v) = held.get_mut(f.held) {
            v.set_if_neq(if carries { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

fn live(time: Res<Time>, mood: Res<Mood>, gaze: Res<Gaze>, stands: Query<&GlobalTransform, With<Stand>>, held: Query<&Visibility, Without<Fan>>, mut fans: Query<(&mut Fan, &Transform, &Visibility)>, mut parts: Query<&mut Transform, Without<Fan>>) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs().min(0.05));
    for (mut f, spot, seen) in &mut fans {
        if *seen == Visibility::Hidden {
            continue;
        }
        let prop = if held.get(f.held).is_ok_and(|v| *v != Visibility::Hidden) { f.prop } else { Prop::None };
        // La ola pasa de un lado a otro.
        let front = gaze.1 / WAVE * 1.3 - 0.15;
        let wave = (1.0 - ((f.along - front) / 0.15).abs()).max(0.0);
        let d = doing(mood.0, f.calm, f.phase, t, if gaze.1 < WAVE { wave } else { 0.0 }, prop);
        // Se levanta con un muelle, para que tenga peso.
        let pull = (d.up - f.up.x) * 60.0 - f.up.y * 11.0;
        f.up.y += pull * dt;
        f.up.x = (f.up.x + f.up.y * dt).clamp(-0.05, 1.08);
        let ease = 1.0 - (-11.0 * dt).exp();
        f.pose.x += (d.raise - f.pose.x) * ease;
        f.pose.y += (d.shut - f.pose.y) * (1.0 - (-40.0 * dt).exp());
        // La mirada, en el marco de su asiento.
        let want = gaze.0.zip(stands.get(f.stand).ok()).map_or(0.10 * (t * 0.4 + f.phase).sin(), |(g, s)| {
            let q = spot.compute_affine().inverse().transform_point3(s.affine().inverse().transform_point3(g));
            q.x.atan2(q.z).clamp(-0.95, 0.95)
        });
        f.turn += (want - f.turn) * (1.0 - (-(3.0 + 2.0 * f.calm) * dt).exp());
        let lean = 1.0 - f.up.x;
        let angle = f.up.x * PI / 2.0;
        // Al girar los muslos sobre las rodillas, la cadera sube y avanza.
        let hip = KNEE + Vec3::new(0.0, angle.sin() * THIGH + d.hop * f.up.x, -angle.cos() * THIGH);
        let breath = (t * 1.6 + f.phase).sin();
        if let Ok(mut m) = parts.get_mut(f.thighs) {
            m.rotation = Quat::from_rotation_x(angle);
            m.translation.y = KNEE.y + d.hop * f.up.x;
        }
        if let Ok(mut m) = parts.get_mut(f.torso) {
            m.translation = hip + Vec3::Y * 0.004 * breath;
            m.rotation = Quat::from_rotation_y(f.turn) * Quat::from_euler(EulerRot::XZY, 0.10 * lean + 0.02 * breath, 0.05 * (t * 0.9 + f.phase * 2.0).sin(), 0.0);
        }
        for (k, s) in [1.0f32, -1.0].into_iter().enumerate() {
            if let Ok(mut m) = parts.get_mut(f.arms[k]) {
                let apart = (f.pose.x - 1.6).max(0.0) * 0.32;
                m.rotation = Quat::from_rotation_z(-s * apart) * Quat::from_rotation_x(-f.pose.x) * Quat::from_rotation_y(-s * 0.42 * f.pose.y);
            }
        }
    }
}

fn calm(time: Res<Time>, mut mood: ResMut<Mood>, mut gaze: ResMut<Gaze>) {
    let dt = time.delta_secs();
    if mood.0 != 0.0 {
        mood.0 = if mood.0 > 0.0 { (mood.0 - dt * 0.25).max(0.0) } else { (mood.0 + dt * 0.7).min(0.0) };
    }
    if gaze.1 < WAVE {
        gaze.1 += dt;
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Mood>()
        .init_resource::<Gaze>()
        .add_systems(Update, (calm, attend, live).chain())
        .add_systems(OnExit(Screen::Match), |mut m: ResMut<Mood>, mut g: ResMut<Gaze>| (*m, *g) = default());
}

#[cfg(test)]
pub fn sheets(s: &mut crate::shots::Studio) {
    for (name, points, mood, wave) in [("few", 0.0, 0.0, false), ("half", 450.0, 0.35, false), ("pro", 1000.0, 1.0, false), ("legend", 2000.0, 0.3, false), ("wave", 1200.0, 0.0, true), ("sigh", 1000.0, -1.0, false)] {
        s.stage(&format!("crowd-{name}"), Vec3::new(3.0, 3.0, 9.5), Vec3::new(0.0, 1.35, -1.6), 0.62, move |kit| {
            kit.commands.queue(move |w: &mut World| {
                w.resource_mut::<Mood>().0 = mood;
                w.resource_mut::<Gaze>().1 = if wave { 0.5 } else { WAVE };
            });
            vec![stand_for(kit, Transform::IDENTITY, 9.0, 5, Some(points))]
        });
    }
    // De cerca: sentados, aplaudiendo y en pie.
    s.stage("crowd-close", Vec3::new(1.6, 1.7, 5.2), Vec3::new(0.0, 0.95, 0.0), 0.42, |kit| {
        kit.commands.queue(|w: &mut World| w.resource_mut::<Mood>().0 = 0.75);
        vec![stand_for(kit, Transform::IDENTITY, 4.4, 2, Some(2000.0))]
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stands_fill_up_with_the_rank() {
        assert!(turnout(0.0) < 0.1, "al principio, casi nadie");
        assert!((turnout(PRO) - 1.0).abs() < 1e-6 && turnout(LEGEND) == turnout(PRO));
        for k in 0..20 {
            assert!(turnout(k as f32 * 50.0) < turnout((k + 1) as f32 * 50.0));
        }
    }

    #[test]
    fn the_crowd_reacts_by_degrees() {
        let at = |mood| (0..60).map(|k| doing(mood, dice(k), k as f32, 1.0, 0.0, Prop::None)).collect::<Vec<_>>();
        let standing = |v: &[Doing]| v.iter().filter(|d| d.up > 0.5).count();
        assert_eq!(standing(&at(0.0)), 0);
        assert!(at(0.3).iter().all(|d| d.up == 0.0 && d.raise > 0.9), "aplauden sentados");
        let some = standing(&at(0.65));
        assert!(some > 10 && some < 50, "se levantan unos cuantos: {some}");
        assert_eq!(standing(&at(1.0)), 60);
        assert!(at(-1.0).iter().all(|d| d.raise > 2.0 && d.up == 0.0), "manos a la cabeza");
    }

    /// Sentados, la cadera cae sobre el banco; en pie, sobre los pies.
    #[test]
    fn the_folk_are_light() {
        for k in 0..FOLK {
            let f = folk(k);
            let n = shins(&f).vertex_count() + thighs(&f).vertex_count() + torso(&f).vertex_count() + 2 * arm(&f, 1.0).vertex_count();
            assert!(n < 3000, "espectador {k}: {n} vértices");
        }
        assert!(banner_cloth().sound());
        assert!(shade().sound() && shade().vertex_count() < 120, "{} vértices", shade().vertex_count());
    }
}
