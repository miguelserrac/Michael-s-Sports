//! Material deportivo: modelos por código, mates y compartidos, listos para la mano o el cuerpo.
//!
//! Todas las piezas tienen el origen **donde se agarran** y su eje largo hacia `+Y` (el lado del
//! pulgar). Las bolas, en el centro; los bolos, banderas y vehículos, en el suelo o en el agua,
//! mirando hacia `+Z` como los avatares. Miden siempre lo mismo, sea quien sea quien las lleve,
//! salvo las que usan las dos manos a la vez (palos, arco, pala), que crecen con el avatar.
//!
//! ```ignore
//! // El aspecto sale del jugador: su color y, con 1000 y 2000 puntos, el acabado PRO y Leyenda.
//! let look = Look::of(PLAYER_COLORS[i], court.skill(i));
//!
//! // En la mano. Devuelve la pieza, por si luego hay que esconderla o soltarla.
//! let racket = gear::hold(kit, avatar, RIGHT, Piece::Racket, look);
//! let ball = gear::hold(kit, avatar, RIGHT, Piece::BowlingBall, look);
//! gear::free(&mut kit.commands, ball);          // se queda donde está, ya sin mano: a volar
//! gear::drop_all(&mut kit.commands, avatar);    // manos vacías
//!
//! // Puesto: casco, chaleco, guantes, mochila, tabla bajo los pies. Cada pieza sabe su sitio.
//! gear::wear(kit, avatar, Piece::LifeVest, look);
//! // O el conjunto entero de un deporte (lo que se lleva puesto, no lo de la mano).
//! gear::suit_up(kit, avatar, Sport::Boxing, look);
//!
//! // Suelto en la escena.
//! let flag = gear::spawn(kit, Piece::Flag, look, Transform::from_translation(hole));
//!
//! // Vehículos: el avatar va de hijo, sin moverlo, con su postura (`Anim::Bike`, `Canoe`…).
//! let bike = gear::spawn(kit, Piece::Bike, look, at);
//! kit.adopt(bike, &[avatar]);
//! gear::fit_bike(kit, bike, avatar);            // sillín a su altura
//! ride.roll += metres / gear::WHEEL;            // `Ride`: ruedas, bielas, manillar, hélice…
//! ride.crank = anim.crank_now();
//!
//! // Arco: la cuerda sigue sola a la mano que tensa. `Bow::loaded` pone o quita la flecha.
//! // Cuerda de remolque o cualquier cabo entre dos puntos: `gear::cord(kit, from, to, slack, …)`.
//! // Estela de un golpe o una bola (discreta; con Leyenda, dorada): `gear::trail(kit, e, tip, look)`.
//! ```

mod hand;
mod rides;
#[cfg(test)]
mod sheet;
mod strand;
mod worn;

use bevy::ecs::system::SystemState;
use bevy::prelude::*;

use crate::avatar::{AvatarAnim, AvatarParts, build};
use crate::catalog::Sport;
use crate::geo::*;
use crate::kit::Kit;
use crate::progress::skill::{LEGEND, PRO};
use crate::surface::Surface;
use crate::textures::{self, Tex};

pub use hand::{ARROW, Bow, DISC_R, radius};
pub use rides::{Ride, WHEEL, fit_bike};
#[cfg(test)]
pub use sheet::{dressed, sheets};
pub use strand::{Trail, cord, trail, trail_like};

pub const LEFT: usize = 0;
pub const RIGHT: usize = 1;

/// Acabado de una pieza según lo bueno que sea quien la lleva.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Skin {
    #[default]
    Standard,
    /// Azul noche, franjas de su color y remates dorados.
    Pro,
    /// Nácar con olas de oro y de su color, y una estela discreta.
    Legend,
}

#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub color: Color,
    pub skin: Skin,
}

impl Look {
    pub fn plain(color: Color) -> Self {
        Self { color, skin: Skin::Standard }
    }

    /// Color del jugador y sus puntos de habilidad en el deporte.
    pub fn of(color: Color, points: f32) -> Self {
        let skin = if points >= LEGEND { Skin::Legend } else if points >= PRO { Skin::Pro } else { Skin::Standard };
        Self { color, skin }
    }

    /// Dibujo de los acabados buenos en una baldosa que se repite: franjas en diagonal para PRO y
    /// olas para Leyenda. `soft` es lo que ocupa un punto, para suavizar los bordes.
    fn coat(&self, at: Vec2, soft: f32) -> Color {
        // 1 dentro de la franja que va de `a` a `b`.
        let band = |w: f32, a: f32, b: f32| {
            let d = ((w - (a + b) * 0.5 + 0.5).rem_euclid(1.0) - 0.5).abs() - (b - a) * 0.5;
            (0.5 - d / soft).clamp(0.0, 1.0)
        };
        if self.skin == Skin::Legend {
            let w = at.y + 0.13 * (at.x * std::f32::consts::TAU).sin();
            mix(mix(PEARL, self.color, band(w, 0.14, 0.36)), GOLD, band(w, 0.0, 0.14))
        } else {
            let w = at.y + at.x;
            let base = mix(NIGHT, self.color, 0.08);
            mix(mix(base, self.color, band(w, 0.0, 0.26)), lighten(self.color, 0.25), band(w, 0.31, 0.35))
        }
    }

    /// Superficie con ese dibujo, compartida por todas las piezas del mismo color y acabado.
    fn livery(&self, kit: &mut Kit) -> Handle<Surface> {
        let look = *self;
        kit.surface("dibujo", self.key(), move || {
            const SIDE: usize = 512;
            textures::shaded(SIDE, true, |p| (look.coat(p, 1.5 / SIDE as f32).to_srgba().to_vec3() * textures::grain(p * 2.0)).extend(1.0))
        })
    }

    /// Remates: blancos, y dorados en las piezas buenas.
    fn trim(&self) -> Color {
        if self.skin == Skin::Standard { CREAM } else { GOLD }
    }

    /// Empuñaduras y gomas.
    fn grip(&self) -> Color {
        match self.skin {
            Skin::Standard => INK,
            Skin::Pro => hex(0x14181f),
            Skin::Legend => hex(0x6b3f24),
        }
    }

    fn key(&self) -> usize {
        let [r, g, b, _] = self.color.to_srgba().to_u8_array().map(usize::from);
        (self.skin as usize) << 24 | r << 16 | g << 8 | b
    }
}

const CREAM: Color = hex(0xf6f1e6);
const INK: Color = hex(0x2b3040);
const NIGHT: Color = hex(0x1d2a44);
const PEARL: Color = hex(0xf8f3e8);
const GOLD: Color = hex(0xe8b23c);
const STEEL: Color = hex(0xb9c2cd);
const RUBBER: Color = hex(0x33363f);

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Piece {
    BowlingBall,
    Pin,
    Racket,
    TennisBall,
    Paddle,
    TableBall,
    Bow,
    Arrow,
    Quiver,
    Sword,
    Driver,
    Iron,
    Wedge,
    Putter,
    GolfBall,
    Flag,
    Disc,
    Basketball,
    Bat,
    Mitt,
    Baseball,
    BattingHelmet,
    BoxingGlove,
    Headguard,
    Oar,
    Canoe,
    Wakeboard,
    LifeVest,
    TowHandle,
    Scooter,
    Bike,
    BikeHelmet,
    WaterHelmet,
    JumpHelmet,
    Backpack,
    Canopy,
    Plane,
    Balloon,
    Phone,
}

impl Piece {
    pub const ALL: [Piece; 39] = {
        use Piece::*;
        [
            BowlingBall, Pin, Racket, TennisBall, Paddle, TableBall, Bow, Arrow, Quiver, Sword, Driver, Iron, Wedge, Putter, GolfBall, Flag, Disc, Basketball, Bat, Mitt, Baseball, BattingHelmet,
            BoxingGlove, Headguard, Oar, Canoe, Wakeboard, LifeVest, TowHandle, Scooter, Bike, BikeHelmet, WaterHelmet, JumpHelmet, Backpack, Canopy, Plane, Balloon, Phone,
        ]
    };

    /// Lo que se agarra con las dos manos crece con quien lo lleva.
    fn grows(self) -> bool {
        use Piece::*;
        matches!(self, Bow | Driver | Iron | Wedge | Putter | Oar | BoxingGlove | Mitt | Quiver | LifeVest | Backpack | TowHandle)
    }

    /// Cuánto se cierran los dedos.
    fn clench(self) -> f32 {
        use Piece::*;
        match self {
            BowlingBall => 0.30,
            Basketball => 0.10,
            Baseball | TennisBall => 0.62,
            TableBall | GolfBall => 0.70,
            Disc => 0.62,
            Phone => 0.72,
            Mitt => 0.2,
            _ => 1.0,
        }
    }

    /// Sitio en la mano: las bolas, apoyadas en la palma.
    pub fn rest(self, hand: usize) -> Transform {
        // La palma mira hacia +X en la derecha y hacia −X en la izquierda; los dedos, hacia +Z.
        let palm = if hand == RIGHT { 1.0 } else { -1.0 };
        let at = |x: f32, y: f32, z: f32| Transform::from_xyz(x * palm, y, z);
        use Piece::*;
        match self {
            BowlingBall => at(0.098, 0.0, 0.020),
            Basketball => at(0.118, 0.0, 0.045),
            Baseball | TennisBall => at(0.022, 0.012, 0.022),
            TableBall | GolfBall => at(0.012, 0.018, 0.018),
            Disc => at(0.030, 0.0, 0.118),
            Phone => at(0.012, 0.022, 0.008),
            _ => Transform::IDENTITY,
        }
    }

    /// ¿Hay una pieza distinta para la mano izquierda?
    fn sided(self) -> bool {
        matches!(self, Piece::BoxingGlove | Piece::Mitt | Piece::Phone)
    }

    /// ¿Tiene metal pulido? Va en otra malla, con su material.
    fn shines(self, skin: Skin) -> bool {
        use Piece::*;
        match self {
            TennisBall | TableBall | Basketball | Baseball | Balloon | Phone | GolfBall => false,
            Driver | Iron | Wedge | Putter | Bow | Arrow | Bike | Scooter | Plane | Backpack | Flag | Oar | TowHandle | LifeVest | JumpHelmet => true,
            _ => skin != Skin::Standard,
        }
    }
}

/// Una pieza a medio hacer: lo mate, lo que brilla y lo que lleva el dibujo de su acabado.
#[derive(Default)]
struct Model {
    matt: Geo,
    shine: Geo,
    coat: Geo,
}

impl Model {
    /// Añade algo que en las piezas corrientes se pinta con `plain` y en las buenas lleva el dibujo
    /// de su acabado, colocado con `uv` (que ha de ser lineal para que no se deforme).
    fn coated(&mut self, tex: Tex, look: &Look, uv: impl Fn(Vec3) -> Vec2, plain: impl Fn(Vec3) -> Color, make: impl FnOnce(&mut Geo)) -> &mut Self {
        if look.skin == Skin::Standard {
            return self.clad_by(tex, plain, make);
        }
        let mut g = Geo::new();
        make(&mut g);
        g.paint(|_, _| Color::WHITE).map_uv(uv);
        self.coat.append(&g, Transform::IDENTITY);
        self
    }

    fn clad_by(&mut self, tex: Tex, color: impl Fn(Vec3) -> Color, make: impl FnOnce(&mut Geo)) -> &mut Self {
        let mut g = Geo::new();
        g.tex(tex);
        make(&mut g);
        g.crisp(color);
        self.matt.append(&g, Transform::IDENTITY);
        self
    }
}

/// Parte de una pieza con partes móviles: 0 es el cuerpo.
type Part = u8;

fn model(piece: Piece, part: Part, look: &Look) -> Model {
    let mut m = Model::default();
    hand::model(piece, look, &mut m);
    worn::model(piece, look, &mut m);
    rides::model(piece, part, look, &mut m);
    m
}

/// ¿Tiene algo donde lucir el dibujo de los acabados buenos?
fn has_coat(piece: Piece, part: Part) -> bool {
    use Piece::*;
    match piece {
        BowlingBall | Pin | TennisBall | Paddle | TableBall | GolfBall | Disc | Basketball | Baseball | TowHandle | Phone | Canopy => false,
        Bike => matches!(part, 0 | 5),
        Scooter => part == 0,
        Plane => matches!(part, 0 | 3),
        _ => true,
    }
}

/// Una malla de `piece` como entidad suelta, con lo que brilla colgado de ella.
fn part(kit: &mut Kit, piece: Piece, part: Part, look: &Look, mirrored: bool, at: Transform) -> Entity {
    let kind = usize::from(mirrored) << 48 | (part as usize) << 40 | (piece as usize) << 32 | look.key();
    let flip = |mut g: Geo| { if mirrored { g.mirror(); } g };
    let mesh = kit.cached_kind("pieza", kind, || flip(model(piece, part, look).matt));
    let toy = kit.mats.toy.clone();
    let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), at)).id();
    if look.skin != Skin::Standard && has_coat(piece, part) {
        // El dibujo está en la textura: la malla vale para todos los colores.
        let mesh = kit.cached_kind("pieza dibujada", kind & !0xff_ffff, || flip(model(piece, part, look).coat));
        let paint = look.livery(kit);
        let c = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(paint), Transform::IDENTITY)).id();
        kit.commands.entity(e).add_child(c);
    }
    if piece.shines(look.skin) && rides::shines(piece, part, look.skin) {
        let mesh = kit.cached_kind("pieza brillante", kind, || flip(model(piece, part, look).shine));
        let gold = kit.mats.gold.clone();
        let s = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(gold), Transform::IDENTITY)).id();
        kit.commands.entity(e).add_child(s);
    }
    e
}

/// La pieza, entera y con sus partes móviles, en un sitio de la escena.
pub fn spawn(kit: &mut Kit, piece: Piece, look: Look, at: Transform) -> Entity {
    make(kit, piece, look, false, at)
}

fn make(kit: &mut Kit, piece: Piece, look: Look, mirrored: bool, at: Transform) -> Entity {
    let e = part(kit, piece, 0, &look, mirrored, at);
    kit.commands.entity(e).insert((piece, look));
    match piece {
        Piece::Bow => hand::string_bow(kit, e, look),
        Piece::Canopy => {}
        _ => rides::assemble(kit, e, piece, &look),
    }
    e
}

/// Quién lleva la pieza y en qué mano, si la lleva en una.
#[derive(Component, Clone, Copy, Debug)]
pub struct Held {
    pub by: Entity,
    pub hand: Option<usize>,
}

/// Pone una pieza en una mano (`LEFT` o `RIGHT`) y cierra los dedos sobre ella.
pub fn hold(kit: &mut Kit, avatar: Entity, hand: usize, piece: Piece, look: Look) -> Entity {
    let e = make(kit, piece, look, piece.sided() && hand == LEFT, piece.rest(hand));
    give(&mut kit.commands, avatar, hand, e, piece);
    e
}

/// Lo mismo con una pieza que ya existe: recoger la bola, pasar el balón de mano…
pub fn give(commands: &mut Commands, avatar: Entity, hand: usize, e: Entity, piece: Piece) {
    commands.queue(move |world: &mut World| {
        let Some((grip, scale)) = world.get::<AvatarParts>(avatar).map(|p| (p.grips[hand], p.scale)) else { return };
        let mut at = piece.rest(hand);
        if !piece.grows() {
            at.scale = Vec3::splat(1.0 / scale);
            at.translation /= scale;
        }
        if let Ok(mut e) = world.get_entity_mut(e) {
            e.insert((at, ChildOf(grip), Held { by: avatar, hand: Some(hand) }));
        }
        if let Some(mut a) = world.get_mut::<AvatarAnim>(avatar) {
            a.clench[hand] = piece.clench();
        }
    });
}

/// Suelta una pieza: se queda en la escena donde estaba y los dedos se abren.
pub fn free(commands: &mut Commands, e: Entity) {
    commands.queue(move |world: &mut World| {
        let Some(held) = world.get::<Held>(e).copied() else { return };
        let at = {
            let mut s = SystemState::<TransformHelper>::new(world);
            s.get(world).compute_global_transform(e).map(|g| g.compute_transform())
        };
        let Ok(at) = at else { return };
        world.entity_mut(e).remove::<(ChildOf, Held)>().insert(Transform { scale: Vec3::ONE, ..at });
        if let (Some(hand), Some(mut a)) = (held.hand, world.get_mut::<AvatarAnim>(held.by)) {
            a.clench[hand] = 0.0;
        }
    });
}

/// Quita (y borra) lo que lleve en las manos.
pub fn drop_all(commands: &mut Commands, avatar: Entity) {
    commands.queue(move |world: &mut World| {
        let mut q = world.query::<(Entity, &Held)>();
        let all: Vec<Entity> = q.iter(world).filter(|(_, h)| h.by == avatar && h.hand.is_some()).map(|(e, _)| e).collect();
        for e in all {
            world.entity_mut(e).despawn();
        }
        if let Some(mut a) = world.get_mut::<AvatarAnim>(avatar) {
            a.clench = [0.0; 2];
        }
    });
}

/// Se pone una pieza: cada una va a su sitio. Los guantes de boxeo, en las dos manos.
pub fn wear(kit: &mut Kit, avatar: Entity, piece: Piece, look: Look) -> Entity {
    use Piece::*;
    if piece == BoxingGlove {
        hold(kit, avatar, LEFT, piece, look);
        return hold(kit, avatar, RIGHT, piece, look);
    }
    let e = make(kit, piece, look, false, Transform::IDENTITY);
    kit.commands.queue(move |world: &mut World| {
        let Some(p) = world.get::<AvatarParts>(avatar) else { return };
        let (head, deck, torso, girl, scale) = (p.head, p.deck, p.joints[crate::avatar::TORSO], p.face.spec.is_girl(), p.scale);
        let helmet = matches!(piece, BattingHelmet | Headguard | BikeHelmet | WaterHelmet | JumpHelmet);
        let (to, at) = match piece {
            _ if helmet => (head, Transform::IDENTITY),
            Wakeboard => (deck, Transform::IDENTITY),
            Canopy => (avatar, Transform::from_scale(Vec3::splat(scale))),
            // El patrón es de chico: a ellas se les ciñe un poco.
            LifeVest | Backpack | Quiver if girl => (torso, Transform::from_scale(Vec3::new(0.86, 1.0, 0.92))),
            _ => (torso, Transform::IDENTITY),
        };
        if let Ok(mut e) = world.get_entity_mut(e) {
            e.insert((at, ChildOf(to), Held { by: avatar, hand: None }));
        }
        if helmet {
            let mut s = SystemState::<(Kit, Query<&AvatarParts>)>::new(world);
            let (mut kit, parts) = s.get_mut(world);
            if let Ok(p) = parts.get(avatar) {
                let mesh = build::under_helmet(&mut kit, &p.face.spec, worn::rim(piece));
                kit.commands.entity(head).insert(Mesh3d(mesh));
            }
            s.apply(world);
        }
    });
    e
}

/// Lo que se lleva puesto en cada deporte. Lo de la mano va aparte, con `hold`.
pub fn suit_up(kit: &mut Kit, avatar: Entity, sport: Sport, look: Look) {
    use Piece::*;
    let pieces: &[Piece] = match sport {
        Sport::Boxing => &[BoxingGlove, Headguard],
        Sport::Archery => &[Quiver],
        Sport::Canoe => &[LifeVest, WaterHelmet],
        Sport::Wakeboard | Sport::WaterScooter => &[LifeVest],
        Sport::Cycling => &[BikeHelmet],
        _ => &[],
    };
    for p in pieces {
        wear(kit, avatar, *p, look);
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, (hand::bowstrings, rides::turn_parts, strand::follow_cords, strand::follow_trails, strand::weave).chain().after(crate::avatar::Animated).before(TransformSystems::Propagate));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada pieza existe en los tres acabados, mira hacia fuera y no pesa demasiado.
    #[test]
    fn every_piece_is_built() {
        for piece in Piece::ALL {
            let mut faces = vec![];
            for skin in [Skin::Standard, Skin::Pro, Skin::Legend] {
                let look = Look { color: hex(0xe8523f), skin };
                let m = model(piece, 0, &look);
                let n = m.matt.vertex_count() + m.coat.vertex_count();
                // De los vehículos hay como mucho uno por jugador: pueden pesar más.
                let most = if matches!(piece, Piece::Bike | Piece::Scooter | Piece::Canoe | Piece::Plane | Piece::Canopy) { 28_000 } else { 14_000 };
                assert!((60..most).contains(&n), "{piece:?} {skin:?}: {n} vértices");
                assert_eq!(m.shine.vertex_count() > 0, piece.shines(skin) && rides::shines(piece, 0, skin), "{piece:?} {skin:?}");
                assert_eq!(m.coat.vertex_count() > 0, skin != Skin::Standard && has_coat(piece, 0), "{piece:?} {skin:?}");
                for g in [&m.matt, &m.shine, &m.coat] {
                    assert!(g.sound(), "{piece:?} {skin:?}: puntos o normales sin sentido");
                }
                faces.push(m.matt.color_sum());
            }
            // Las bolas reglamentarias son iguales para todos.
            let same = matches!(piece, Piece::TennisBall | Piece::TableBall | Piece::Baseball | Piece::GolfBall | Piece::Phone) || has_coat(piece, 0);
            assert!(same || (faces[0] != faces[1] && faces[1] != faces[2]), "{piece:?}: los acabados no se distinguen");
        }
    }

    #[test]
    fn skill_decides_the_finish() {
        let of = |p| Look::of(Color::WHITE, p).skin;
        assert_eq!([of(0.0), of(999.0), of(1000.0), of(1999.0), of(2000.0)], [Skin::Standard, Skin::Standard, Skin::Pro, Skin::Pro, Skin::Legend]);
    }

    /// El palo llega justo a la bola.
    #[test]
    fn clubs_reach_the_ball() {
        for (piece, putt) in [(Piece::Driver, false), (Piece::Iron, false), (Piece::Wedge, false), (Piece::Putter, true)] {
            let far = crate::avatar::stances::golf_ball(putt).distance(crate::avatar::stances::golf_hands(putt));
            let m = model(piece, 0, &Look::of(Color::WHITE, PRO));
            let low = m.matt.points().iter().chain(m.shine.points()).map(|p| p.y).fold(0.0f32, f32::max);
            assert!((low - far).abs() < 0.075, "{piece:?}: {low} y la bola a {far}");
        }
    }

    /// Ningún peinado atraviesa ningún casco: donde hay casco, el pelo va por dentro.
    #[test]
    fn no_hair_goes_through_a_helmet() {
        use crate::avatar::spec::HAIR_NAMES;
        for piece in [Piece::BattingHelmet, Piece::BikeHelmet, Piece::WaterHelmet, Piece::Headguard] {
            let m = model(piece, 0, &Look::of(Color::WHITE, PRO));
            // La chapa, en casillas de dirección: el punto más hundido de cada una y su borde
            // (lo que sale por debajo no atraviesa nada). Más abajo de la mandíbula son las tiras.
            let cell = |p: Vec3| { let d = p.normalize(); ((d.x.atan2(d.z) * 12.0).round() as i32, (d.y.asin() * 12.0).round() as i32) };
            let mut shell: std::collections::HashMap<(i32, i32), (f32, f32)> = default();
            for p in m.coat.points().iter().filter(|p| p.y > -0.12) {
                let r = shell.entry(cell(*p)).or_insert((9.0, 9.0));
                *r = (r.0.min(p.length()), r.1.min(p.y));
            }
            assert!(shell.len() > 100, "{piece:?}: {}", shell.len());
            for hair in 0..HAIR_NAMES.len() {
                let s = crate::avatar::AvatarSpec { hair: hair as u8, ..default() };
                let g = build::helmeted(&s, worn::rim(piece));
                let out = g.points().iter().filter(|p| p.y > -0.12 && shell.get(&cell(**p)).is_some_and(|r| p.length() > r.0 + 0.022 && p.y > r.1)).count();
                assert!(out * 200 < g.points().len(), "{piece:?}, {}: asoman {out} de {}", HAIR_NAMES[hair], g.points().len());
            }
        }
    }
}
