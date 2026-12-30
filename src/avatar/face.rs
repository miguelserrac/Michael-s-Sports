//! Cara de los avatares: se pinta a alta resolución y se proyecta sobre la cabeza.

use std::collections::HashMap;

use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};

use super::anim::AvatarParts;
use super::build::HEAD;
use super::rig::Bones;
use super::spec::*;
use crate::geo::*;
use crate::kit::Kit;
use crate::surface::Surface;
use crate::textures::{Painter, arc, ellipse};

/// Medio lienzo en unidades de mundo: a lo ancho cubre 180° de cabeza.
const HALF: Vec2 = Vec2::new(HEAD.x * std::f32::consts::FRAC_PI_2, HEAD.y);
const INK: Color = hex(0x2b1d20);

/// Coordenadas de textura de un punto de la cabeza.
pub fn uv(p: Vec3) -> Vec2 {
    let turn = p.x.atan2(p.z) / std::f32::consts::FRAC_PI_2;
    Vec2::new(0.5 + 0.5 * turn.clamp(-1.0, 1.0), 0.5 - 0.5 * (p.y / HEAD.y).clamp(-1.0, 1.0))
}

/// Gesto de la cara. `Calm` es la de siempre, la que eligió el jugador.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Expr {
    #[default]
    Calm,
    /// Atento y con ganas, a la espera de la jugada.
    Ready,
    /// Concentración suave, con la punta de la lengua fuera: apuntar, preparar el golpe.
    Focus,
    /// Boca abierta y cejas arriba.
    Joy,
    /// «¡Hop!»: el instante del golpe.
    Effort,
    Sad,
    Surprise,
}

impl Expr {
    /// Los rasgos de `s` con este gesto: cejas y boca tienen unas cuantas formas de más, que no se
    /// pueden elegir, y los ojos se entornan `lid` (de 0 a 1).
    fn wear(self, s: &AvatarSpec) -> (AvatarSpec, f32) {
        let mut s = s.clone();
        // Los ojos risueños están siempre cerrados: con otro gesto, se abren.
        let mut look = |brows, mouth, lid| {
            (s.brows, s.mouth) = (brows, mouth);
            if s.eyes == 3 && self != Expr::Joy {
                s.eyes = 0;
            }
            (s.clone(), lid)
        };
        match self {
            Expr::Calm => (s, 0.0),
            Expr::Ready => look(15, 0, 0.0),
            Expr::Focus => look(10, 10, 0.10),
            Expr::Joy => look(11, 1, 0.0),
            Expr::Effort => look(12, 11, 0.14),
            Expr::Sad => look(13, 12, 0.34),
            Expr::Surprise => look(14, 4, -0.16),
        }
    }
}

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn iris(s: &AvatarSpec) -> Color {
    hex(EYE_COLORS[s.eye_color as usize])
}

fn eye(p: &mut Painter, s: &AvatarSpec, side: f32, open: bool, lid: f32) {
    let skin = hex(SKINS[s.skin as usize]);
    let shade = mix(skin, hex(0xa8452f), 0.3);
    // Centro, blanco del ojo e iris.
    let (r, look) = match s.eyes {
        1 => (v(0.035, 0.051), 0.033),
        2 => (v(0.047, 0.054), 0.043),
        4 => (v(0.042, 0.044), 0.034),
        5 => (v(0.045, 0.053), 0.042),
        _ => (v(0.041, 0.046), 0.0365),
    };
    let c = v(side * 0.083, 0.004);
    // Muy abiertos: el blanco crece y el iris, no.
    let r = r * (1.0 - lid.min(0.0));
    if !open || s.eyes == 3 {
        // Ojos cerrados al parpadear; los risueños, siempre, en arco hacia arriba.
        let happy = s.eyes == 3;
        let (y, h): (f32, f32) = if happy { (-0.012, 0.03) } else { (0.004, -0.022) };
        p.line(&arc(c + v(0.0, y), v(r.x * 1.05, h.abs()), 0.02, if h > 0.0 { 0.48 } else { -0.52 }), 0.0065, INK);
        return;
    }
    p.ellipse(c, r + Vec2::splat(0.004), shade);
    p.ellipse(c, r, hex(0xfffdf8));
    let i = c + v(-side * 0.005, -0.003);
    let color = iris(s);
    let inside = move |q: Vec2| ellipse(q - c, r);
    let clip = |p: &mut Painter, at: Vec2, rad: f32, col: Color| {
        p.fill_in(at, Vec2::splat(rad + 0.01), col, |q| ((q - at).length() - rad).max(inside(q)));
    };
    clip(p, i, look, darken(color, 0.45));
    clip(p, i, look * 0.88, color);
    // Estrías claras desde la pupila y un reflejo por abajo, como un iris de verdad.
    let rays = lighten(color, 0.3);
    p.fill_in(i, Vec2::splat(look), rays.with_alpha(0.55), move |q| {
        let d = q - i;
        let petal = (d.y.atan2(d.x) * 9.0).sin() * 0.16 + 0.68;
        (d.length() - look * petal).max(inside(q))
    });
    clip(p, i - v(0.0, look * 0.36), look * 0.46, lighten(color, 0.42).with_alpha(0.8));
    clip(p, i, look * 0.52, hex(0x140c12));
    // Sombra del párpado sobre el globo ocular.
    p.fill_in(c, r, hex(0x5a3a52).with_alpha(0.22), |q| inside(q).max(c.y + r.y * 0.62 - q.y));
    if s.eyes == 4 {
        p.fill_in(c, r * 1.2, mix(skin, hex(0xc8553d), 0.12), |q| (ellipse(q - c, r + Vec2::splat(0.005))).max(c.y + 0.006 - q.y));
        p.line(&[c + v(-r.x * 1.08, 0.006), c + v(r.x * 1.08, 0.006)], 0.006, INK);
    } else {
        // Línea de pestañas, más gruesa por arriba.
        p.line(&arc(c, r + Vec2::splat(0.002), 0.05, 0.45), 0.0055, INK);
        let out = c + v(side * r.x * 0.93, r.y * 0.42);
        p.line(&[out, out + v(side * 0.013, 0.009)], 0.004, INK);
        // Pestañas largas.
        if s.eyes == 5 || s.is_girl() {
            // Pestañas finas que se curvan hacia fuera y se afilan.
            for (turn, len) in [(0.32f32, 0.019), (0.62, 0.0175), (0.92, 0.014)] {
                let from = c + v(side * turn.cos() * r.x, turn.sin() * r.y);
                let lean = turn * 0.62 + 0.12;
                for k in 0..7 {
                    let t = k as f32 / 6.0;
                    let q = from + v(side * lean.cos(), lean.sin() + 0.55 * t) * len * t;
                    p.circle(q, 0.0026 * (1.0 - 0.72 * t), INK);
                }
            }
        }
        p.line(&arc(c + v(0.0, 0.012), r + v(0.004, 0.007), 0.09, 0.41), 0.0018, shade);
    }
    if lid > 0.0 {
        // Párpado a medio cerrar, con su propia línea de pestañas.
        let y = c.y + r.y * (1.0 - 2.0 * lid);
        p.fill_in(c, r * 1.35, mix(skin, hex(0xc8553d), 0.10), |q| (ellipse(q - c, r + Vec2::splat(0.0075))).max(y - 0.10 * (q.x - c.x) * side - q.y));
        let half = r.x * (1.0 - (1.0 - 2.0 * lid).powi(2)).max(0.1).sqrt() * 1.06;
        p.line(&[c + v(-half, y - c.y + 0.10 * half * side), c + v(half, y - c.y - 0.10 * half * side)], 0.0055, INK);
        p.circle(i + v(0.010, 0.013 - 0.030 * lid), look * 0.26, Color::WHITE);
        return;
    }
    p.circle(i + v(0.010, 0.013), look * 0.3, Color::WHITE);
    p.circle(i + v(-0.009, -0.012), look * 0.15, Color::WHITE.with_alpha(0.85));
    if s.eyes == 5 {
        p.circle(i + v(-0.012, 0.012), look * 0.14, Color::WHITE);
    }
}

fn brows(p: &mut Painter, s: &AvatarSpec) {
    let c = darken(hex(HAIR_COLORS[s.hair_color as usize]), 0.32);
    // Altura interior y exterior, arqueo y grosor.
    let (yi, yo, sag, w) = match s.brows {
        0 => (0.079, 0.074, 0.013, 0.0065),
        1 => (0.080, 0.080, 0.002, 0.0075),
        2 => (0.068, 0.093, 0.007, 0.009),
        3 => (0.095, 0.070, 0.006, 0.007),
        // Concentrado, alegre, en pleno golpe, triste, sorprendido y atento.
        10 => (0.071, 0.080, 0.010, 0.0070),
        11 => (0.092, 0.084, 0.016, 0.007),
        12 => (0.076, 0.094, 0.010, 0.0078),
        13 => (0.096, 0.064, 0.004, 0.0075),
        14 => (0.102, 0.094, 0.015, 0.0065),
        15 => (0.087, 0.082, 0.015, 0.0068),
        _ => (0.082, 0.076, 0.011, 0.0125),
    };
    let w = if s.is_girl() { w * 0.8 } else { w };
    for side in [-1.0f32, 1.0] {
        for i in 0..14 {
            let at = |t: f32| v(side * (0.045 + 0.078 * t), yi + (yo - yi) * t + sag * 4.0 * t * (1.0 - t));
            let (a, b) = (i as f32 / 14.0, (i + 1) as f32 / 14.0);
            p.line(&[at(a), at(b)], w * (1.0 - 0.62 * a), c);
        }
    }
}

fn mouth(p: &mut Painter, s: &AvatarSpec) {
    let lip = mix(hex(SKINS[s.skin as usize]), hex(0x9b2438), if s.is_girl() { 0.76 } else { 0.62 });
    let dark = hex(0x7a1f2e);
    // Boca abierta: semielipse inferior con las comisuras redondeadas.
    let bowl = |p: &mut Painter, c: Vec2, r: Vec2, col: Color| {
        p.fill_in(c, r + Vec2::splat(0.01), col, move |q| ellipse(q - c, r).max(q.y - c.y - 0.10 * (q.x - c.x).abs()) - 0.003);
    };
    match s.mouth {
        0 => {
            p.line(&arc(v(0.0, -0.088), v(0.058, 0.030), -0.03, -0.47), 0.0058, lip);
            p.line(&arc(v(0.0, -0.132), v(0.020, 0.006), -0.05, -0.45), 0.0025, lip.with_alpha(0.45));
        }
        1 => {
            let c = v(0.0, -0.090);
            bowl(p, c, v(0.066, 0.062), INK);
            bowl(p, c, v(0.060, 0.055), dark);
            p.fill_in(v(0.0, -0.142), v(0.05, 0.03), hex(0xf2747f), move |q| ellipse(q - v(0.0, -0.143), v(0.036, 0.020)).max(ellipse(q - c, v(0.058, 0.053))));
            p.fill_in(c, v(0.07, 0.03), hex(0xfffdf6), move |q| ellipse(q - c, v(0.055, 0.052)).max(q.y - c.y + 0.001).max(c.y - 0.015 - q.y));
        }
        2 => {
            p.line(&arc(v(0.012, -0.090), v(0.052, 0.026), 0.0, -0.36), 0.0058, lip);
            p.line(&arc(v(0.066, -0.084), v(0.010, 0.012), -0.2, 0.2), 0.0035, lip);
        }
        3 => { p.line(&arc(v(0.0, -0.100), v(0.036, 0.008), -0.02, -0.48), 0.0055, lip); }
        4 => {
            p.ellipse(v(0.0, -0.112), v(0.024, 0.031), lip);
            p.ellipse(v(0.0, -0.113), v(0.018, 0.025), hex(0x5c1523));
            p.ellipse(v(0.0, -0.126), v(0.012, 0.009), hex(0xf2747f));
        }
        10 => {
            // Media sonrisa cerrada, con la punta de la lengua asomando por un lado.
            p.line(&arc(v(0.0, -0.092), v(0.040, 0.016), -0.03, -0.47), 0.0056, lip);
            let c = v(0.021, -0.112);
            p.fill_in(c, v(0.03, 0.03), darken(hex(0xf2747f), 0.25), move |q| ellipse(q - c, v(0.0135, 0.0145)).max(q.y - c.y - 0.005));
            p.fill_in(c, v(0.03, 0.03), hex(0xf2747f), move |q| ellipse(q - c, v(0.0110, 0.0120)).max(q.y - c.y - 0.004));
        }
        11 => {
            // Boca redonda y abierta, como quien dice «¡hop!».
            let c = v(0.0, -0.110);
            p.ellipse(c, v(0.043, 0.036), lip);
            p.ellipse(c, v(0.037, 0.030), hex(0x5c1523));
            p.fill_in(c, v(0.05, 0.04), hex(0xf2747f), move |q| ellipse(q - v(0.0, -0.133), v(0.024, 0.014)).max(ellipse(q - c, v(0.036, 0.029))));
            p.fill_in(c, v(0.05, 0.04), hex(0xfffdf6), move |q| ellipse(q - c, v(0.036, 0.029)).max(c.y + 0.017 - q.y));
        }
        12 => {
            p.line(&arc(v(0.0, -0.128), v(0.044, 0.026), 0.06, 0.44), 0.0060, lip);
            p.line(&arc(v(0.0, -0.140), v(0.018, 0.006), 0.05, 0.45), 0.0025, lip.with_alpha(0.45));
        }
        _ => {
            let c = v(0.0, -0.090);
            bowl(p, c, v(0.066, 0.042), INK);
            bowl(p, c, v(0.060, 0.036), hex(0xfffdf6));
            p.line(&arc(v(0.0, -0.088), v(0.058, 0.018), -0.02, -0.48), 0.0015, hex(0xc9c1c4));
        }
    }
}

/// Vello facial, pecas, colorete o lunar.
fn detail(p: &mut Painter, s: &AvatarSpec) {
    let skin = hex(SKINS[s.skin as usize]);
    let hair = mix(darken(hex(HAIR_COLORS[s.hair_color as usize]), 0.2), skin, 0.12);
    if matches!(s.detail, 1 | 7) {
        let dot = mix(skin, hex(0x8a3f22), 0.5);
        for side in [-1.0f32, 1.0] {
            for (x, y, r) in [(0.062f32, -0.040f32, 0.0042), (0.080, -0.053, 0.0050), (0.098, -0.038, 0.0044), (0.112, -0.055, 0.0040), (0.090, -0.070, 0.0036), (0.066, -0.063, 0.0034), (0.125, -0.040, 0.0032)] {
                p.circle(v(side * x + 0.003 * (y * 900.0).sin(), y), r, dot.with_alpha(0.75));
            }
        }
    }
    if matches!(s.detail, 2 | 7) {
        for (k, a) in [(1.0, 0.16), (0.78, 0.18), (0.52, 0.2)] {
            for side in [-1.0, 1.0] {
                p.ellipse(v(side * 0.118, -0.055), v(0.044, 0.032) * k, hex(0xff4f74).with_alpha(a));
            }
        }
    }
    // Hueco para la boca, más grande si está abierta.
    let (up, down) = match s.mouth { 1 => (0.012, 0.074), 5 => (0.012, 0.054), 11 => (0.018, 0.062), 12 => (0.012, 0.056), 4 => (0.036, 0.040), _ => (0.012, 0.030) };
    let lips = move |q: Vec2| {
        let c = v(0.0, if s.mouth == 4 { -0.112 } else { -0.090 });
        ellipse(q - c, v(if s.mouth == 4 { 0.034 } else { 0.072 }, if q.y > c.y { up } else { down }))
    };
    match s.detail {
        4 => {
            // Barba corta: de patilla a patilla, con el bigote unido.
            for (grow, a) in [(0.008, 0.35), (0.0, 0.9)] {
                p.fill_in(v(0.0, -0.13), v(0.32, 0.14), hair.with_alpha(a), move |q| {
                    let x = q.x.abs();
                    let top = -0.118 + 0.155 * ((x - 0.085) / 0.15).clamp(0.0, 1.0).powf(1.5);
                    let jaw = q.y - top;
                    let lip = (ellipse(q - v(0.0, -0.078), v(0.088, 0.018))).min(rect(q - v(0.082, -0.105), v(0.014, 0.036))).min(rect(q - v(-0.082, -0.105), v(0.014, 0.036)));
                    jaw.min(lip).max(-lips(q)).max(x - 0.262) - grow
                });
            }
        }
        5 => {
            p.fill_in(v(0.0, -0.17), v(0.06, 0.06), hair.with_alpha(0.92), move |q| ellipse(q - v(0.0, -0.172), v(0.036, 0.036)).max(-lips(q)));
        }
        6 => {
            p.circle(v(0.088, -0.078), 0.0062, hex(0x3a2018));
        }
        _ => {}
    }
}

fn rect(p: Vec2, half: Vec2) -> f32 {
    let d = p.abs() - half;
    d.max(Vec2::ZERO).length() + d.max_element().min(0.0) - 0.004
}

/// Pinta la cara con los ojos abiertos y cerrados.
fn paint(s: &AvatarSpec, expr: Expr, side: usize) -> [Painter; 2] {
    let (s, lid) = &expr.wear(s);
    let mut base = Painter::sized(side, HALF, hex(SKINS[s.skin as usize]));
    // Rubor en las mejillas y nariz, y una sombra suave bajo los ojos y la barbilla.
    base.tint(|q| {
        let soft = |c: Vec2, r: f32| (-(q - c).length_squared() / (r * r)).exp();
        let blush = soft(v(0.125, -0.052), 0.042) + soft(v(-0.125, -0.052), 0.042) + 0.45 * soft(v(0.0, -0.045), 0.03);
        let shade = 0.5 * soft(v(0.0, -0.165), 0.05) + 0.35 * (soft(v(0.083, 0.03), 0.06) + soft(v(-0.083, 0.03), 0.06));
        Vec3::ONE - Vec3::new(0.01, 0.14, 0.12) * blush.min(1.0) - Vec3::new(0.05, 0.08, 0.09) * shade
    });
    detail(&mut base, s);
    brows(&mut base, s);
    mouth(&mut base, s);
    [true, false].map(|open| {
        let mut p = base.clone();
        for sx in [-1.0, 1.0] {
            eye(&mut p, s, sx, open, *lid);
        }
        p
    })
}

/// Materiales de una cara: ojos abiertos y cerrados.
pub type Blink = [Handle<Surface>; 2];

type Key = ([u8; 8], bool, Expr);

/// Caras ya pintadas y mallas ya cosidas: los mismos rasgos comparten material y malla.
#[derive(Resource)]
pub struct FaceCache {
    paint: HashMap<Key, Blink>,
    /// Gestos que se están pintando en segundo plano.
    jobs: Vec<(Key, Task<[Image; 2]>)>,
    /// Un cuerpo depende del sexo, la piel y la ropa; una cabeza, de lo demás.
    bodies: HashMap<([u8; 4], bool), Handle<Mesh>>,
    heads: HashMap<([u8; 7], bool), Handle<Mesh>>,
    skull: Option<Handle<Mesh>>,
    /// Postura de los huesos en el patrón, para Chico y para Chica.
    pub(super) binds: [Handle<SkinnedMeshInverseBindposes>; 2],
}

impl FromWorld for FaceCache {
    fn from_world(world: &mut World) -> Self {
        let mut poses = world.resource_mut::<Assets<SkinnedMeshInverseBindposes>>();
        let binds = [false, true].map(|girl| poses.add(Bones::new(girl).at.map(|t| t.to_matrix().inverse()).to_vec()));
        Self { paint: default(), jobs: default(), bodies: default(), heads: default(), skull: None, binds }
    }
}

/// Mallas de un avatar (cuerpo, cabeza y cráneo): solo se construyen si nadie las lleva ya.
pub(super) fn meshes(kit: &mut Kit, s: &AvatarSpec, body: impl FnOnce() -> Mesh, head: impl FnOnce() -> Mesh, skull: impl FnOnce() -> Mesh) -> [Handle<Mesh>; 3] {
    let (faces, meshes) = (&mut *kit.faces, &mut *kit.meshes);
    if faces.bodies.len() >= KEEP {
        faces.bodies.clear();
    }
    if faces.heads.len() >= KEEP {
        faces.heads.clear();
    }
    let him = s.is_michael();
    [
        faces.bodies.entry(([s.body, s.skin, s.outfit, s.cut], him)).or_insert_with(|| meshes.add(body())).clone(),
        // El color de ropa tiñe gomas, gorras y diademas.
        faces.heads.entry(([s.skin, s.hair, s.hair_color, s.nose, s.hat, s.outfit, u8::from(s.detail == 3)], him)).or_insert_with(|| meshes.add(head())).clone(),
        faces.skull.get_or_insert_with(|| meshes.add(skull())).clone(),
    ]
}

/// Tope de caras y cuerpos en memoria; quien ya use uno lo conserva aunque se olvide aquí.
const KEEP: usize = 200;

fn key(s: &AvatarSpec, mirrored: bool, expr: Expr) -> Key {
    ([s.skin, s.hair_color, s.eyes, s.brows, s.mouth, s.eye_color, s.detail, s.body], mirrored, expr)
}

pub fn materials(kit: &mut Kit, s: &AvatarSpec, mirrored: bool) -> Blink {
    let key = key(s, mirrored, Expr::Calm);
    if let Some(m) = kit.faces.paint.get(&key) {
        return m.clone();
    }
    if kit.faces.paint.len() >= KEEP {
        kit.faces.paint.clear();
    }
    let made = paint(s, Expr::Calm, if mirrored { 128 } else { 512 }).map(|p| {
        let image = kit.images.add(p.image());
        kit.surfaces.add(kit.mats.painted(image, mirrored))
    });
    kit.faces.paint.insert(key, made.clone());
    made
}

/// Pone a cada uno la cara que toca. Los gestos se pintan fuera del hilo del juego la primera vez
/// que alguien los necesita; mientras tanto, se queda con la que tenía.
pub fn wear(mut kit: Kit, mut avatars: Query<&mut AvatarParts>, mut skulls: Query<&mut MeshMaterial3d<Surface>>) {
    let mut done = vec![];
    kit.faces.jobs.retain_mut(|(key, task)| match block_on(poll_once(task)) {
        Some(images) => {
            done.push((*key, images));
            false
        }
        None => true,
    });
    for (key, images) in done {
        let made = images.map(|i| {
            let image = kit.images.add(i);
            kit.surfaces.add(kit.mats.painted(image, false))
        });
        kit.faces.paint.insert(key, made);
    }
    for mut parts in &mut avatars {
        let face = &parts.face;
        if face.wanted == face.shown {
            continue;
        }
        let (expr, open) = face.wanted;
        let blink = if expr == Expr::Calm || face.mirrored {
            face.blink.clone()
        } else {
            let key = key(&face.spec, false, expr);
            let Some(b) = kit.faces.paint.get(&key) else {
                if !kit.faces.jobs.iter().any(|j| j.0 == key) {
                    let spec = face.spec.clone();
                    kit.faces.jobs.push((key, AsyncComputeTaskPool::get().spawn(async move { paint(&spec, expr, 384).map(|p| p.image()) })));
                }
                // Mientras, al menos, parpadea.
                if face.shown.0 == Expr::Calm
                    && let Ok(mut m) = skulls.get_mut(face.skull)
                {
                    m.set_if_neq(MeshMaterial3d(face.blink[usize::from(!open)].clone()));
                }
                continue;
            };
            b.clone()
        };
        if let Ok(mut m) = skulls.get_mut(face.skull) {
            m.0 = blink[usize::from(!open)].clone();
        }
        let wanted = face.wanted;
        parts.face.shown = wanted;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_face_has_features_and_blinks() {
        for f in [Field::Eyes, Field::Brows, Field::Mouth, Field::Skin, Field::Detail, Field::EyeColor, Field::Body] {
            for i in 0..f.count() {
                let mut s = AvatarSpec::default();
                *s.field_mut(f) = i as u8;
                let [open, closed] = paint(&s, Expr::Calm, 96);
                let differs = |a: &Painter, b: &Painter| a.pixels().iter().zip(b.pixels()).filter(|(x, y)| x.distance(**y) > 0.1).count();
                assert!(differs(&open, &Painter::new(96, hex(SKINS[s.skin as usize]))) > 150, "{f:?}={i} sin rasgos");
                // Los ojos risueños ya están cerrados.
                assert_eq!(differs(&open, &closed) > 40, s.eyes != 3, "{f:?}={i} no parpadea");
            }
        }
    }

    /// Cada gesto se distingue de los demás, sea cual sea la cara.
    #[test]
    fn expressions_read_apart() {
        let all = [Expr::Calm, Expr::Ready, Expr::Focus, Expr::Joy, Expr::Effort, Expr::Sad, Expr::Surprise];
        for eyes in [0, 3, 4] {
            let s = AvatarSpec { eyes, mouth: 0, ..default() };
            let faces = all.map(|e| paint(&s, e, 96));
            for i in 0..all.len() {
                for j in 0..i {
                    let n = faces[i][0].pixels().iter().zip(faces[j][0].pixels()).filter(|(x, y)| x.distance(**y) > 0.1).count();
                    assert!(n > 60, "{:?} y {:?} se confunden: {n}", all[i], all[j]);
                }
            }
        }
    }

    #[test]
    fn face_maps_to_the_front() {
        assert!(uv(Vec3::Z).distance(Vec2::splat(0.5)) < 1e-5);
        assert_eq!(uv(Vec3::new(1.0, 0.0, -1.0)).x, 1.0);
        assert!(uv(Vec3::new(0.1, 0.1, 1.0)).y < 0.5);
    }
}
