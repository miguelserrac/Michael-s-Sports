//! Vegetación y rocas: se siembran con reglas (zona, altura, pendiente, tipo de suelo) y se dibujan
//! repetidas. Cada árbol es una copia de una de las formas de su especie (`trees`), girada,
//! estirada, inclinada y teñida a su manera; de lejos, los de cada parcela son una sola malla. La
//! hierba y lo menudo no están aquí: los reparte `meadow` alrededor de quien mira.

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::LazyLock;

use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::prelude::*;

use super::quality::Extra;
use super::relief::{self, HALF, height, noise, normal, soil};
use super::shrubs::{self, Shrub};
use super::town;
use super::trees::{self, Tree};
use super::zones::{Zone, salt, zone};
use super::{river, road};
use crate::geo::*;
use crate::kit::Kit;
use crate::props;

/// Lado de las parcelas de árboles lejanos, y hasta dónde se ve cada árbol suelto.
const PLOT: f32 = 60.0;
const NEAR: f32 = 84.0;
/// Desde aquí, las parcelas van con la mitad de caras.
const AWAY: f32 = 330.0;
/// Hasta dónde da sombra un árbol: uno alto, lo que llegan las del sol (`Look::reach`); uno bajo, menos.
const DARK: (f32, f32) = (200.0, 95.0);
/// Hasta dónde se ven los arbustos.
const SHRUBS: f32 = 108.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Tree(Tree),
    Shrub(Shrub),
    Rock,
}

struct Plant {
    what: What,
    /// Cuál de las formas de su especie.
    form: usize,
    at: Transform,
    roll: f32,
    /// Más cálido o más frío, y más claro o más oscuro: de −1 a 1.
    tone: Vec2,
}

/// Azar fijo por punto de la isla.
pub(super) fn dice(p: Vec2, seed: u32) -> f32 {
    let q = p.as_ivec2();
    let mut h = (q.x as u32).wrapping_mul(0x9E37_79B1) ^ (q.y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
}

/// Sitio libre para algo de radio `r`: ni camino, ni calle de golf, ni pista, ni agua.
pub(super) fn free(p: Vec2, r: f32) -> bool {
    let clean = [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y].iter().all(|d| {
        let s = soil(p.x + d.x * r, p.y + d.y * r);
        s.mown < 0.12 && s.trod < 0.12
    });
    clean && super::links::basins().iter().all(|(c, half)| ((p - c) / (half + r + 0.5)).length() > 1.0) && relief::pads().iter().all(|k| k.outside(p) > r + 0.5) && super::sights::clear(p, r)
}

/// Distancia al borde de la carretera y del río.
pub(super) fn verge(p: Vec2) -> f32 {
    let v = Vec3::new(p.x, 0.0, p.y);
    let (road, river) = (road(), river());
    let gap = |c: &super::Curve| { let s = c.nearest(v).0; let k = c.at(s); k.pos.xz().distance(p) - k.half };
    gap(road).min(gap(river) - 0.5)
}

/// Un árbol de los que paran una bola o un disco.
#[derive(Clone, Copy, Debug)]
pub struct Trunk {
    pub foot: Vec3,
    /// Grueso del tronco, centro de la copa y radio de esta.
    pub thick: f32,
    pub crown: Vec3,
    pub radius: f32,
}

/// Los árboles de toda la isla, en sus coordenadas.
pub fn trunks() -> &'static [Trunk] {
    static TRUNKS: LazyLock<Vec<Trunk>> = LazyLock::new(|| {
        sow().iter().filter_map(|p| {
            let What::Tree(t) = p.what else { return None };
            let (thick, high, wide) = t.body();
            let (foot, size) = (p.at.translation, p.at.scale);
            Some(Trunk { foot, thick: thick * size.x, crown: foot + p.at.rotation * (Vec3::Y * high * size.y), radius: wide * size.x })
        }).collect()
    });
    &TRUNKS
}

/// Señales y tono de una planta para el sombreador (`surface.wgsl`): si se esconde del todo al
/// alejarse, y lo que la dobla el viento, de 0 a 1.
pub(super) fn tag(hides: bool, flex: f32, tone: Vec2) -> MeshTag {
    let byte = |v: f32| ((v * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u32;
    MeshTag(1 << 31 | u32::from(hides) << 30 | ((flex.clamp(0.0, 1.0) * 255.0) as u32) << 16 | byte(tone.y) << 8 | byte(tone.x))
}

/// El tono de una planta, en su color: la misma cuenta que el sombreador, para las mallas de lejos.
fn toned(tone: Vec2) -> Vec3 {
    Vec3::new(1.0 + 0.24 * tone.x, 1.0 + 0.03 * tone.x, 1.0 - 0.20 * tone.x) * (1.0 + 0.26 * tone.y)
}

/// Elige según unos pesos.
fn pick<T: Copy>(list: &[(T, f32)], roll: f32) -> T {
    let mut left = roll * list.iter().map(|l| l.1).sum::<f32>();
    for (t, w) in list {
        left -= w;
        if left <= 0.0 { return *t }
    }
    list[list.len() - 1].0
}

/// Qué árboles crecen en cada zona.
fn species(z: Zone, p: Vec2, y: f32) -> &'static [(Tree, f32)] {
    use Tree::*;
    match z {
        Zone::Jungle if y < 46.0 => &[(Laurel, 4.0), (Fern, 2.2), (Banana, 1.5), (Bamboo, 1.1), (Jacaranda, 0.25)],
        Zone::Jungle => &[(Laurel, 3.0), (HighPine, 2.0), (Fern, 1.0)],
        Zone::Pines => &[(HighPine, 5.0), (StonePine, 2.6), (Laurel, 0.5), (Snag, 0.12)],
        Zone::Volcano => &[(Drago, 1.6), (HighPine, 1.6), (Snag, 1.0), (FanPalm, 0.3)],
        Zone::Ruins => &[(Olive, 3.2), (Cypress, 2.4), (StonePine, 1.1)],
        Zone::Terraces => &[(Laurel, 2.2), (StonePine, 1.3), (Jacaranda, 0.8), (Olive, 1.2), (Cypress, 0.5), (Flame, 0.3)],
        Zone::Town => &[(Orange, 2.0), (Jacaranda, 1.4), (Flame, 0.8), (Cypress, 0.7), (Banana, 0.6), (FanPalm, 0.5)],
        Zone::Park if noise(p, 120.0, 311) > 0.0 => &[(Flame, 2.0), (Laurel, 1.6), (Jacaranda, 1.0), (StonePine, 0.6)],
        Zone::Park => &[(StonePine, 2.2), (Laurel, 1.6), (Jacaranda, 1.2), (Flame, 0.5)],
        Zone::Beach | Zone::Mangrove => &[(Coconut, 3.0), (FanPalm, 1.5)],
        Zone::Woods if p.y > 250.0 => &[(StonePine, 2.6), (Olive, 1.4), (Laurel, 1.2), (Cypress, 0.4)],
        Zone::Woods => &[(Laurel, 3.4), (Flame, 0.5), (Jacaranda, 0.6), (StonePine, 1.0), (HighPine, 0.5)],
    }
}

/// Qué arbustos.
fn thicket(z: Zone) -> &'static [(Shrub, f32)] {
    use Shrub::*;
    match z {
        Zone::Jungle => &[(Fern, 3.0), (Broad, 2.6), (Round, 1.0), (Log, 0.6), (Bloom, 0.4)],
        Zone::Pines => &[(Round, 1.4), (Fern, 1.4), (Scrub, 1.2), (Log, 0.7)],
        Zone::Volcano => &[(Prickly, 1.6), (Scrub, 2.4), (Agave, 1.4)],
        Zone::Ruins => &[(Lavender, 2.4), (Scrub, 1.3), (Agave, 0.7), (Bloom, 0.6), (Round, 0.5)],
        Zone::Terraces => &[(Round, 1.6), (Lavender, 1.5), (Bloom, 1.2)],
        Zone::Town => &[(Bloom, 3.0), (Lavender, 1.2), (Agave, 0.5), (Round, 1.0)],
        Zone::Park => &[(Round, 1.8), (Bloom, 1.3), (Lavender, 0.4)],
        Zone::Beach => &[(Agave, 1.0), (Prickly, 0.7), (Scrub, 1.6), (Bloom, 0.3)],
        Zone::Mangrove => &[(Reeds, 3.0), (Fern, 0.6)],
        Zone::Woods => &[(Round, 2.0), (Fern, 1.0), (Bloom, 0.6), (Log, 0.3)],
    }
}

/// Lo que se está plantando, con una rejilla para no poner dos formas iguales juntas.
#[derive(Default)]
struct Garden {
    all: Vec<Plant>,
    near: HashMap<IVec2, Vec<usize>>,
}

const PATCH: f32 = 16.0;

impl Garden {
    fn neighbours(&self, p: Vec2) -> impl Iterator<Item = &Plant> {
        let c = (p / PATCH).floor().as_ivec2();
        (-1..=1).flat_map(move |x| (-1..=1).map(move |y| c + IVec2::new(x, y))).filter_map(|k| self.near.get(&k)).flatten().map(|i| &self.all[*i])
    }

    /// ¿Hay un árbol a menos de `d` metros?
    fn crowded(&self, p: Vec2, d: f32) -> bool {
        self.neighbours(p).any(|o| matches!(o.what, What::Tree(_)) && o.at.translation.xz().distance(p) < if o.what == What::Tree(Tree::Ceiba) { d + 3.2 } else { d })
    }

    fn put(&mut self, what: What, p: Vec2, size: f32, sink: f32) {
        let forms = match what { What::Tree(t) => t.forms(), What::Shrub(s) => s.forms(), What::Rock => 5 };
        // La forma que menos se repita por aquí cerca.
        let first = (dice(p, 91) * forms as f32) as usize % forms;
        let form = (0..forms).map(|k| (first + k) % forms).min_by_key(|f| self.neighbours(p).filter(|o| o.what == what && o.form == *f).map(|o| (900.0 / (o.at.translation.xz().distance(p) + 1.0)) as u32).sum::<u32>()).unwrap_or(0);
        let yaw = Quat::from_rotation_y(dice(p, 90) * TAU);
        let n = normal(p.x, p.y);
        let (turn, scale) = match what {
            // Cada uno, con su inclinación y algo más alto o más ancho que otro de su forma.
            What::Tree(t) => {
                let tilt = if matches!(t, Tree::Cypress | Tree::Ceiba) { 0.015 } else { 0.07 };
                let lean = Quat::from_rotation_x((dice(p, 93) - 0.5) * 2.0 * tilt) * Quat::from_rotation_z((dice(p, 94) - 0.5) * 2.0 * tilt);
                let tall = 0.90 + 0.22 * dice(p, 95);
                (lean * yaw, Vec3::new(size, size * tall, size * (0.94 + 0.12 * dice(p, 96))))
            }
            // Lo bajo sigue la cuesta.
            What::Shrub(_) => (Quat::from_rotation_arc(Vec3::Y, Vec3::Y.lerp(n, 0.8).normalize()) * yaw, Vec3::new(size, size * (0.85 + 0.3 * dice(p, 95)), size)),
            What::Rock => (Quat::from_rotation_arc(Vec3::Y, Vec3::Y.lerp(n, 0.5).normalize()) * yaw, Vec3::new(size, size * (0.7 + 0.6 * dice(p, 95)), size * (0.8 + 0.4 * dice(p, 96)))),
        };
        let at = Transform { translation: Vec3::new(p.x, height(p.x, p.y) - sink * size, p.y), rotation: turn, scale };
        // Manchas de bosque más claras y más oscuras, y además cada uno a lo suyo.
        let tone = Vec2::new(noise(p, 70.0, 321) * 1.1 + (dice(p, 97) - 0.5) * 1.3, noise(p, 48.0, 322) * 0.8 + (dice(p, 98) - 0.5) * 1.2).clamp(Vec2::NEG_ONE, Vec2::ONE);
        self.near.entry((p / PATCH).floor().as_ivec2()).or_default().push(self.all.len());
        self.all.push(Plant { what, form, at, roll: dice(p, 92), tone });
    }
}

/// Recorre la isla en casillas de `cell` metros, con un punto al azar en cada una.
fn grid(cell: f32, seed: u32, mut f: impl FnMut(Vec2)) {
    let n = (HALF * 2.0 / cell) as i32;
    for j in 0..n {
        for i in 0..n {
            let c = Vec2::new(i as f32, j as f32) * cell - HALF;
            f(c + Vec2::new(dice(c, seed), dice(c, seed + 1)) * cell);
        }
    }
}

fn sow() -> Vec<Plant> {
    let mut g = Garden::default();
    // Las gigantas de la selva, lo primero: piden sitio, y el resto crece alrededor.
    grid(30.0, 181, |p| {
        if zone(p) != Zone::Jungle || !(4.0..70.0).contains(&height(p.x, p.y)) || normal(p.x, p.y).y < 0.86 { return }
        if dice(p, 185) < 0.62 && verge(p) > 10.0 && free(p, 7.0) { g.put(What::Tree(Tree::Ceiba), p, 0.82 + 0.3 * dice(p, 186), 0.1) }
    });
    // Bosque: cada zona, con sus especies. Los sitios de las terrazas no se cambian a la ligera: son
    // los obstáculos del golf y del disco.
    grid(8.0, 1, |p| {
        let y = height(p.x, p.y);
        if !(4.0..132.0).contains(&y) { return }
        let wood = town::forest(p, y);
        let lone = if p.x < -320.0 && p.y > -170.0 && p.y < 270.0 { 0.10 } else if p.x > 230.0 && p.y > -190.0 { 0.06 } else { 0.05 };
        if dice(p, 5) > wood * 0.86 + lone || normal(p.x, p.y).y < 0.80 || soil(p.x, p.y).sand > 0.2 { return }
        if verge(p) < 4.5 || !free(p, 2.2) { return }
        let z = zone(p);
        let kind = pick(species(z, p, y), dice(p, 6));
        if g.crowded(p, 3.4) { return }
        g.put(What::Tree(kind), p, (0.80 + 0.42 * dice(p, 7)) * (1.0 - 0.2 * salt(p)), 0.02);
    });
    // Segundo piso de la selva: helechos arborescentes, plataneras y bambú a la sombra de los grandes.
    grid(6.6, 151, |p| {
        if zone(p) != Zone::Jungle || !(4.0..62.0).contains(&height(p.x, p.y)) || normal(p.x, p.y).y < 0.78 { return }
        let odds = 0.16 + 0.34 * relief::smooth(-0.15, 0.35, noise(p, 38.0, 153));
        if dice(p, 155) > odds || verge(p) < 4.0 || !free(p, 1.8) || g.crowded(p, 2.7) { return }
        let kind = pick(&[(Tree::Fern, 2.6), (Tree::Banana, 2.0), (Tree::Bamboo, 1.2), (Tree::Laurel, 1.6)], dice(p, 156));
        g.put(What::Tree(kind), p, 0.74 + 0.38 * dice(p, 157), 0.03);
    });
    // Cocoteros y palmeras bajas: detrás de la arena y en las islas.
    grid(9.0, 11, |p| {
        let y = height(p.x, p.y);
        if !(1.3..7.5).contains(&y) { return }
        let sand = soil(p.x, p.y).sand;
        let line = relief::smooth(1.3, 2.6, y) * relief::smooth(7.5, 4.6, y);
        let grove = 0.10 + 0.55 * relief::smooth(0.05, 0.4, noise(p, 48.0, 31));
        if dice(p, 15) > line * grove * if sand > 0.3 { 0.7 } else { 0.9 } || normal(p.x, p.y).y < 0.88 { return }
        if verge(p) < 3.5 || !free(p, 1.0) || g.crowded(p, 2.6) { return }
        let kind = if dice(p, 17) < 0.72 { Tree::Coconut } else { Tree::FanPalm };
        g.put(What::Tree(kind), p, 0.78 + 0.34 * dice(p, 16), 0.03);
    });
    // Manglar: en las dos orillas de la desembocadura, con las raíces en el agua y el cauce libre.
    grid(4.6, 141, |p| {
        if zone(p) != Zone::Mangrove { return }
        let (bank, over) = super::zones::bank(p, height(p.x, p.y));
        if !(-0.9..2.6).contains(&over) || !(1.6..11.0).contains(&bank) || verge(p) < if bank < 9.0 { 1.1 } else { 4.5 } || super::road().nearest(Vec3::new(p.x, 0.0, p.y)).1.abs() < 9.0 || soil(p.x, p.y).trod > 0.12 || !free(p, 1.0) || g.crowded(p, 3.0) { return }
        if dice(p, 145) < 0.62 { g.put(What::Tree(Tree::Mangrove), p, 0.72 + 0.3 * dice(p, 146), 0.0) } else { g.put(What::Shrub(Shrub::Reeds), p, 0.8 + 0.4 * dice(p, 146), 0.0) }
    });
    // Un sauce o dos en la orilla de cada estanque del golf, lejos de las calles.
    for (c, half) in super::links::basins() {
        let round = (0..16).map(|k| c + Vec2::from_angle(k as f32 * 0.393 + c.x) * (half + 3.4)).filter(|p| verge(*p) > 5.0 && free(*p, 2.6) && !super::links::view(*p) && !g.crowded(*p, 5.0));
        if let Some(p) = round.max_by(|a, b| super::links::clearance(*a).total_cmp(&super::links::clearance(*b))) {
            g.put(What::Tree(Tree::Willow), p, 0.85 + 0.25 * dice(p, 7), 0.02);
        }
    }
    // Arbustos: linderos del bosque y praderas.
    grid(6.4, 21, |p| {
        let y = height(p.x, p.y);
        if !(1.6..126.0).contains(&y) { return }
        let z = zone(p);
        let base = match z { Zone::Jungle => 0.34, Zone::Ruins | Zone::Volcano => 0.15, Zone::Beach => 0.05, Zone::Town => 0.14, _ => 0.07 };
        let odds = base + 0.28 * relief::smooth(0.0, 0.5, noise(p, 30.0, 41));
        let odds = if z == Zone::Beach && soil(p.x, p.y).sand > 0.6 { odds * 0.25 } else { odds };
        if dice(p, 25) > odds || normal(p.x, p.y).y < 0.74 || verge(p) < 2.4 || !free(p, 1.0) { return }
        if super::links::view(p) || g.crowded(p, 1.1) { return }
        let kind = pick(thicket(z), dice(p, 27));
        g.put(What::Shrub(kind), p, 0.75 + 0.6 * dice(p, 26), 0.03);
    });
    // Rocas: al pie de lo empinado, en la orilla brava y sueltas por el volcán.
    grid(11.0, 71, |p| {
        let y = height(p.x, p.y);
        if y < -2.6 { return }
        let n = normal(p.x, p.y).y;
        let steep = relief::smooth(0.93, 0.80, n) * relief::smooth(0.55, 0.70, n);
        let brave = if y < 1.2 && p.distance(relief::BAY) > 260.0 { 0.16 } else { 0.0 };
        let ash = relief::smooth(90.0, 120.0, y) * 0.35;
        if dice(p, 75) > (0.02 + 0.34 * steep + brave + ash) || verge(p) < 3.2 || !free(p, 1.6) { return }
        if super::links::view(p) { return }
        let big = dice(p, 76).powi(3);
        g.put(What::Rock, p, 1.6 + 5.4 * big, 0.12);
    });
    // Palmeras del paseo, en hilera entre las farolas.
    for i in 0..26 {
        let a = -0.90 + 1.80 * i as f32 / 26.0 + 0.02;
        let p = town::shore(a, 9.5).0;
        if height(p.x, p.y) > 2.6 && verge(p) > 3.0 && soil(p.x, p.y).trod > 0.4 && town::open_square(p) && super::sights::clear(p, 1.5) {
            g.put(What::Tree(Tree::Coconut), p, 0.84 + 0.10 * dice(p, 16), 0.0);
        }
    }
    g.all
}

fn stone(form: usize) -> Geo {
    let f = form as f32;
    let mut g = props::rock([hex(0xe8dcc8), hex(0xcfc4b4), hex(0xb9a99a), hex(0xdccbb0), hex(0xc4b8a0)][form % 5], 1.0 + f * 1.7);
    g.finer(3.0);
    g
}

/// Lo que se dobla cada cual con el viento.
fn flex(what: What) -> f32 {
    use Tree::*;
    match what {
        What::Tree(Coconut | Bamboo | Willow) => 0.95,
        What::Tree(Banana | Fern | Jacaranda) => 0.65,
        What::Tree(Ceiba | Snag | Drago) => 0.12,
        What::Tree(Cypress) => 0.35,
        What::Tree(_) => 0.40,
        What::Shrub(Shrub::Reeds) => 1.0,
        What::Shrub(Shrub::Agave | Shrub::Prickly | Shrub::Log) | What::Rock => 0.0,
        What::Shrub(_) => 0.6,
    }
}

/// Las mallas de una forma: la maciza, la de las hojas y, en los árboles, la que da la sombra. En lo
/// bajo la da la maciza.
type Meshes = [Option<Handle<Mesh>>; 3];

pub(super) fn spawn(kit: &mut Kit, kids: &mut Vec<Entity>) {
    let mats = [kit.mats.toy.clone(), kit.mats.leaf.clone(), kit.mats.shade.clone()];
    let mut plots: HashMap<IVec2, [Geo; 2]> = HashMap::new();
    let mut made: HashMap<(u8, u8, usize), (Meshes, [Geo; 2])> = HashMap::new();
    let center = |k: IVec2| { let p = (k.as_vec2() + 0.5) * PLOT; Vec3::new(p.x, height(p.x, p.y).max(0.0), p.y) };
    for p in sow() {
        let Plant { what, form, at, roll, tone } = p;
        let key = match what { What::Tree(t) => (0, t as u8, form), What::Shrub(s) => (1, s as u8, form), What::Rock => (2, 0, form) };
        let (meshes, away) = made.entry(key).or_insert_with(|| {
            let m = match what {
                What::Tree(t) => trees::model(t, form),
                What::Shrub(s) => shrubs::shrub(s, form),
                What::Rock => trees::Model { wood: stone(form), ..default() },
            };
            let mut add = |g: Geo| (!g.points().is_empty()).then(|| kit.meshes.add(g.build()));
            ([add(m.wood), add(m.leaf), add(m.shade)], [m.far, m.dot])
        });
        let reach = match what { What::Tree(_) => NEAR, What::Shrub(_) => SHRUBS, What::Rock => 110.0 + 130.0 * at.scale.x };
        let range = VisibilityRange { start_margin: 0.0..0.0, end_margin: reach * 0.86..reach, use_aabb: false };
        let sign = tag(!matches!(what, What::Tree(_)), flex(what), if what == What::Rock { Vec2::ZERO } else { tone });
        let dark = if matches!(what, What::Tree(t) if t.body().1 * at.scale.y > 4.5) { DARK.0 } else { DARK.1 };
        for (k, mesh) in meshes.iter().enumerate() {
            let Some(mesh) = mesh else { continue };
            let mut e = kit.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mats[k].clone()), at));
            if k == 2 {
                e.insert(VisibilityRange { start_margin: 0.0..0.0, end_margin: dark..dark, use_aabb: false });
            } else {
                e.insert((range.clone(), sign.clone()));
                // Las hojas recortadas darían una sombra de cartón.
                if k == 1 || meshes[2].is_some() { e.insert(NotShadowCaster); }
            }
            if let What::Shrub(_) = what { e.insert(Extra(roll * 0.9)); }
            kids.push(e.id());
        }
        if let What::Tree(_) = what {
            let cell = (at.translation.xz() / PLOT).floor().as_ivec2();
            let plot = plots.entry(cell).or_default();
            for (g, one) in plot.iter_mut().zip(away) { g.append_tinted(one, at.with_translation(at.translation - center(cell)), toned(tone)); }
        }
    }
    // Entra, escondida dentro de ellos, antes de que encoja el primer árbol suelto de la parcela.
    let enter = NEAR * 0.86 - PLOT * 0.71;
    for (cell, pair) in plots {
        for (g, from, to) in pair.into_iter().zip([(enter, AWAY), (AWAY, 1e5)]).map(|(g, r)| (g, r.0, r.1)) {
            let e = kit.toy(g, Transform::from_translation(center(cell)));
            kit.commands.entity(e).insert((NotShadowCaster, MeshTag(1 << 29), VisibilityRange { start_margin: from..from, end_margin: to..to, use_aabb: false }));
            kids.push(e);
        }
    }
}

/// Todas las formas de una especie en fila, para mirarlas: árboles, arbustos y matas.
#[cfg(test)]
pub fn row(kit: &mut Kit, k: usize) -> Option<(Vec<Entity>, String, f32)> {
    let (n, trees, bushes) = (k, Tree::ALL.len(), Shrub::ALL.len());
    let (name, forms, gap) = if n < trees {
        let t = Tree::ALL[n];
        (format!("{t:?}"), t.forms(), t.body().2 * 2.0 + 2.2)
    } else if n < trees + bushes {
        let s = Shrub::ALL[n - trees];
        (format!("{s:?}"), s.forms(), 2.8)
    } else {
        let p = *shrubs::Patch::ALL.get(n - trees - bushes)?;
        (format!("mata-{p:?}"), p.forms(), 4.0)
    };
    let mats = [kit.mats.toy.clone(), kit.mats.leaf.clone(), kit.mats.shade.clone()];
    let mut kids = vec![];
    for f in 0..forms {
        let (m, flex) = if n < trees { (trees::model(Tree::ALL[n], f), 0.4) } else if n < trees + bushes { (shrubs::shrub(Shrub::ALL[n - trees], f), 0.5) } else { (trees::Model { leaf: shrubs::patch(shrubs::Patch::ALL[n - trees - bushes], f), ..default() }, 0.5) };
        let x = (f as f32 - (forms - 1) as f32 / 2.0) * gap;
        for (g, mat, z) in [(m.wood, 0, 0.0), (m.leaf, 1, 0.0), (m.far, 0, -gap * 1.4), (m.dot, 0, -gap * 2.8), (m.shade, 2, 0.0)] {
            if g.points().is_empty() { continue }
            let mesh = kit.meshes.add(g.build());
            let mut e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(mats[mat].clone()), Transform::from_xyz(x, 0.0, z), tag(false, flex, Vec2::ZERO)));
            if mat == 1 || mat == 0 && n < trees { e.insert(NotShadowCaster); }
            kids.push(e.id());
        }
    }
    Some((kids, name, gap * forms as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_grows_on_roads_courts_or_water() {
        let all = sow();
        let mut count: HashMap<String, usize> = HashMap::new();
        for p in &all { *count.entry(format!("{:?}", p.what)).or_default() += 1 }
        println!("{} plantas: {count:?}", all.len());
        for t in Tree::ALL {
            let least = match t { Tree::Willow => 3, Tree::Ceiba => 8, _ => 12 };
            assert!(count.get(&format!("{:?}", What::Tree(t))).is_some_and(|n| *n >= least), "{t:?}: {count:?}");
        }
        assert!(all.len() < 12_000, "{}", all.len());
        for p in all.iter().filter(|p| p.what != What::Rock) {
            let q = p.at.translation;
            let wet = matches!(p.what, What::Tree(Tree::Mangrove) | What::Shrub(Shrub::Reeds));
            assert!(q.y > if wet { -1.2 } else { 0.6 }, "{:?} en el agua: {q}", p.what);
            assert!(verge(q.xz()) > 1.0, "{:?} en la calzada: {q}", p.what);
        }
    }

    /// Dos árboles vecinos nunca son copias: o son de otra forma, o van girados, o miden distinto.
    #[test]
    fn neighbours_are_never_copies() {
        let all: Vec<Plant> = sow().into_iter().filter(|p| matches!(p.what, What::Tree(_))).collect();
        for (i, a) in all.iter().enumerate() {
            for b in &all[..i] {
                let d = a.at.translation.xz().distance(b.at.translation.xz());
                if d > 12.0 || a.what != b.what || a.form != b.form { continue }
                let same = a.at.rotation.angle_between(b.at.rotation) < 0.30 && (a.at.scale - b.at.scale).abs().max_element() < 0.05 && a.tone.distance(b.tone) < 0.25;
                assert!(!same, "{:?} {} y su copia a {d} m, en {}", a.what, a.form, a.at.translation);
            }
        }
    }

    /// Cada zona se reconoce por lo que crece en ella.
    #[test]
    fn every_zone_has_its_own_trees() {
        let all = sow();
        let share = |z: Zone, t: &[Tree]| {
            let here: Vec<Tree> = all.iter().filter_map(|p| match p.what { What::Tree(k) if zone(p.at.translation.xz()) == z => Some(k), _ => None }).collect();
            assert!(here.len() > 15, "{z:?}: {} árboles", here.len());
            here.iter().filter(|k| t.contains(k)).count() as f32 / here.len() as f32
        };
        use Tree::*;
        for (z, t, least) in [
            (Zone::Jungle, &[Laurel, Fern, Banana, Bamboo, Ceiba][..], 0.8),
            (Zone::Pines, &[HighPine, StonePine], 0.8),
            (Zone::Ruins, &[Olive, Cypress], 0.6),
            (Zone::Beach, &[Coconut, FanPalm], 0.8),
            (Zone::Mangrove, &[Mangrove], 0.6),
            (Zone::Volcano, &[Drago, HighPine, Snag], 0.8),
            (Zone::Town, &[Orange, Jacaranda, Flame, Cypress, Banana, FanPalm, Coconut], 0.9),
        ] {
            let s = share(z, t);
            assert!(s > least, "{z:?}: {s}");
        }
    }
}
