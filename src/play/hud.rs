//! Marcador. Lo de todos los deportes son datos sueltos (`court.hud.scores[i]`, `clock`, `facts`…)
//! y, para lo demás, hay piezas ya dibujadas que se colocan solas:
//!
//! ```ignore
//! // En un rincón de la pantalla, o de la vista de un jugador si está partida. Se apilan solas.
//! court.hud.pin("viento", 0, None, Corner::TopLeft, Piece::Wind { angle, speed });
//! court.hud.pin("mapa", i, Some(i), Corner::TopRight, Piece::Map(mapa.dots(puntos)));
//! // En un sitio exacto del lienzo: la pieza se ajusta a ese rectángulo.
//! court.hud.put("hoja", 0, Rect::new(200.0, 12.0, 1080.0, 90.0), Piece::Sheet(filas));
//! court.hud.drop("hoja");
//! ```
//!
//! Se piden cuando se quiera, también en cada fotograma: solo se vuelve a dibujar lo que cambia.
//! El nombre y el número identifican la pieza, y pedirla otra vez la actualiza. Las que son de un
//! jugador sin vista propia no salen mientras la pantalla esté partida.
//!
//! Con la pantalla partida, la tarjeta de cada persona pasa a su trozo y las CPU, a una tira.

use std::collections::HashMap;
use std::sync::Arc;

use bevy::prelude::*;

use super::replay::Replay;
use super::views::{Views, grid, panes, spare};
use super::{Match, Phase, decimal};
use crate::booth::Photos;
use crate::geo::*;
use crate::network::ByTouch;
use crate::state::*;
use crate::ui::icons::Icon;
use crate::ui::nav::{Beat, Spring};
use crate::ui::people::METALS;
use crate::ui::scenery::SceneRoot;
use crate::ui::widgets::*;
use crate::ui::{canvas, swap};

/// Barra con su rótulo: fuerza, aguante, tensión…
#[derive(Clone, Debug, PartialEq)]
pub struct Gauge {
    pub label: String,
    /// De 0 a 1.
    pub value: f32,
    pub color: Color,
    /// Tramo bueno de la barra, si lo hay.
    pub sweet: Option<(f32, f32)>,
}

/// Lo que se lee en pantalla durante el juego. Vacío, no ocupa.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Hud {
    /// Tarjeta de cada jugador: lo grande.
    pub scores: [String; MAX_PLAYERS],
    /// Y un dato corto a su lado.
    pub notes: [String; MAX_PLAYERS],
    /// Centro de arriba: reloj, marcador, asalto…
    pub clock: String,
    /// Debajo del reloj.
    pub subtitle: String,
    /// Fichas de datos a la izquierda: «Distancia», «132 m».
    pub facts: Vec<(&'static str, String)>,
    /// Barras de todos, abajo en el centro.
    pub gauges: Vec<Gauge>,
    /// Consejo de una línea, abajo.
    pub hint: String,
    /// Aviso del marco cuando se espera a alguien que se ha ido: tapa el consejo.
    pub away: String,
    /// De quién es el turno: su tarjeta se enciende.
    pub turn: Option<usize>,
    /// Las tarjetas las pinta el deporte.
    pub own_cards: bool,
    items: Vec<Item>,
}

/// Rincón en el que se apila una pieza.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    Top,
    TopRight,
    BottomLeft,
    Bottom,
    BottomRight,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    At(Rect),
    Pin(Option<usize>, Corner),
}

#[derive(Clone, Debug, PartialEq)]
struct Item {
    key: Key,
    spot: Spot,
    piece: Piece,
}

type Key = (&'static str, usize);

/// Las piezas. Los jugadores van por su índice: el color, el nombre y la cara los pone el marco.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    /// Retos de entrenamiento: las cuatro medallas, las que ya han caído y lo que falta.
    Medals { mark: f32, goals: [f32; 4], unit: &'static str },
    /// Tarjeta de un jugador con sus puntos (las normales salen solas de `Hud::scores`).
    Card { player: usize, score: String, note: String, lit: bool },
    /// Tarjetita de una línea: cara y puntos.
    Tag { player: usize, score: String },
    /// Reloj o marcador grande con una línea debajo (sale solo de `Hud::clock`).
    Clock(String, String),
    /// Rótulo pequeño y su valor: «Distancia», «132 m».
    Fact(String, String),
    /// Hallazgo: un nombre en grande y, debajo, su frase.
    Banner(String, String),
    /// Frase de una línea sobre cristal oscuro.
    Hint(String),
    /// De quién es el turno: cara, nombre y qué toca hacer.
    Turn { player: usize, text: String },
    /// Viento: `angle` en radianes, 0 hacia el fondo y positivo a la derecha; `speed` en m/s.
    Wind { angle: f32, speed: f32 },
    /// Barra tumbada con su rótulo y su tramo bueno.
    Bar(Gauge),
    /// Barra de pie, para la fuerza de un golpe: sube hasta el tramo bueno.
    Power(Gauge),
    /// Aguante: barra con rayo que pasa de verde a rojo.
    Stamina(f32),
    /// Minimapa redondo con el trazado, los puntos de cada uno y los pasos marcados.
    Map(Map),
    /// Vuelta en marcha y tiempo: «2/3».
    Laps { lap: usize, of: usize, time: String },
    /// Puesto en carrera: «2.º de 8».
    Place { place: usize, of: usize },
    /// Racha que late cada vez que sube.
    Combo { n: u32, text: String },
    /// Duelo: dos lados con vida, aguante y asaltos ganados (boxeo) o tocados (esgrima). El texto
    /// del centro puede llevar una segunda línea, más pequeña.
    Versus { sides: [Fighter; 2], text: String },
    /// Carros de balones del concurso de triples, uno por fila: cada balón, sin tirar, dentro o fuera. El último
    /// de cada carro es el dorado.
    Racks { shots: Vec<bool>, carts: usize, each: usize },
    /// Hoja de bolos: una fila por jugador, con las entradas que traiga `totals`.
    Sheet(Vec<Frames>),
    /// Béisbol: carreras, entrada, bases ocupadas y bolas, strikes y eliminados.
    Baseball(Diamond),
    /// Dos equipos con nombre, color, caras y puntos; `ball`, el que tiene el balón.
    Teams { rows: [(String, u32, Color); 2], players: [Vec<usize>; 2], ball: Option<usize> },
    /// Tenis, tenis de mesa o vóley: una fila por lado con sets o juegos y los puntos.
    Rally(Vec<Side>),
    /// Tarjeta de golf completa: par de cada hoyo y golpes de cada jugador.
    Golf { pars: Vec<u8>, rows: Vec<(usize, Vec<Option<u8>>)>, hole: usize },
    /// Golf, en pequeño: hoyo, par, golpe que toca («Golpe» o «Tiro») y metros a la bandera.
    Hole { hole: usize, par: u8, stroke: u8, meters: f32, word: &'static str },
}

/// Un lado de `Piece::Versus`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Fighter {
    pub player: usize,
    /// De 0 a 1. `None`: sin barra.
    pub health: Option<f32>,
    pub stamina: Option<f32>,
    /// Asaltos o tocados ganados, y los que hacen falta.
    pub wins: (u8, u8),
}

/// Fila de la hoja de bolos.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Frames {
    pub player: usize,
    /// Lo que se lee en cada entrada: «7 /», «X», «9 –».
    pub rolls: Vec<String>,
    /// Suma hasta cada entrada, si ya se sabe.
    pub totals: Vec<Option<u32>>,
    /// Entrada en juego.
    pub now: Option<usize>,
}

/// Marcador de béisbol.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Diamond {
    pub balls: u8,
    pub strikes: u8,
    pub outs: u8,
    /// Primera, segunda y tercera.
    pub bases: [bool; 3],
    /// «Entrada 3».
    pub inning: String,
    /// Nombre, carreras y color de cada equipo.
    pub runs: Vec<(String, u32, Color)>,
}

/// Fila de `Piece::Rally`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Side {
    /// Uno, o dos en dobles.
    pub players: Vec<usize>,
    /// Sets o juegos ya jugados y en marcha.
    pub games: Vec<u8>,
    /// «40», «V», «11»…
    pub points: String,
    pub serving: bool,
}

/// Minimapa. Se crea una vez con el recorrido y en cada fotograma se le ponen los puntos.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Map {
    track: Arc<Track>,
    /// Jugador y sitio, de 0 a 1.
    dots: Vec<(usize, Vec2)>,
    marks: Vec<(Vec2, bool)>,
}

#[derive(Debug, PartialEq, Default)]
struct Track {
    id: u64,
    pts: Vec<(f32, f32)>,
    center: Vec2,
    size: f32,
}

impl Map {
    /// A partir del recorrido en metros, visto desde arriba (`x`, `z`). Con `closed`, es circuito.
    pub fn new(path: &[Vec2], closed: bool) -> Self {
        let (min, max) = path.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        if path.is_empty() {
            return default();
        }
        let mut track = Track { center: (min + max) / 2.0, size: (max - min).length().max(1.0) * 1.12, ..default() };
        let step = path.len().div_ceil(72).max(1);
        track.pts = path.iter().step_by(step).chain(path.last()).chain(path.first().filter(|_| closed)).map(|p| track.spot(*p).into()).collect();
        track.id = track.pts.iter().flat_map(|p| [p.0.to_bits(), p.1.to_bits()]).fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
        Self { track: Arc::new(track), ..default() }
    }

    /// El mismo mapa con la posición (`x`, `z`) de cada jugador. El último queda encima.
    pub fn dots(&self, at: impl IntoIterator<Item = (usize, Vec2)>) -> Self {
        Self { dots: at.into_iter().map(|(i, p)| (i, self.track.spot(p))).collect(), ..self.clone() }
    }

    /// Y con puertas, boyas o metas: `true`, la que toca.
    pub fn marks(&self, at: impl IntoIterator<Item = (Vec2, bool)>) -> Self {
        Self { marks: at.into_iter().map(|(p, on)| (self.track.spot(p), on)).collect(), ..self.clone() }
    }
}

impl Track {
    /// Sitio en el dibujo, de 0 a 1 y siempre dentro del círculo. A saltitos: lo que se mueve
    /// menos de medio píxel no obliga a volver a dibujar.
    fn spot(&self, p: Vec2) -> Vec2 {
        let d = ((p - self.center) / self.size.max(1.0)).clamp_length_max(0.47);
        ((d + 0.5) * 340.0).round() / 340.0
    }
}

impl Hud {
    /// Pieza en un rectángulo del lienzo de 1280×720. Se encoge o crece hasta ajustarse.
    pub fn put(&mut self, name: &'static str, k: usize, at: Rect, piece: Piece) {
        self.set(Item { key: (name, k), spot: Spot::At(at), piece });
    }

    /// Pieza en un rincón, apilada con las que ya haya. `view`: en la vista de ese jugador.
    pub fn pin(&mut self, name: &'static str, k: usize, view: Option<usize>, corner: Corner, piece: Piece) {
        self.set(Item { key: (name, k), spot: Spot::Pin(view, corner), piece });
    }

    /// Quita todas las piezas con ese nombre.
    pub fn drop(&mut self, name: &'static str) {
        self.items.retain(|i| i.key.0 != name);
    }

    /// Quita solo la de ese número: con la pantalla dividida, la de una vista.
    pub fn drop_one(&mut self, name: &'static str, k: usize) {
        self.items.retain(|i| i.key != (name, k));
    }

    /// De esas piezas, solo se quedan las de `who`: al cambiar a quién se sigue, las del anterior
    /// se amontonarían con las del nuevo.
    pub fn follow(&mut self, names: &[&str], who: &[usize]) {
        self.items.retain(|i| !names.contains(&i.key.0) || who.contains(&i.key.1));
    }

    fn set(&mut self, item: Item) {
        match self.items.iter_mut().find(|i| i.key == item.key) {
            Some(i) => *i = item,
            None => self.items.push(item),
        }
    }
}

// ---------------------------------------------------------------- Colocación

/// Botones de sonido y pausa.
pub const BUTTONS: Rect = Rect { min: Vec2::new(1156.0, 0.0), max: Vec2::new(1280.0, 78.0) };
const GAP: f32 = 10.0;
const EDGE: f32 = 16.0;

/// Cuántos juegan y quién tiene vista propia, para repartir las tarjetas.
struct Table<'a> {
    n: usize,
    views: &'a dyn Fn(usize) -> Option<Rect>,
    /// Vistas en las que está partida la pantalla: 0, sin partir.
    split: usize,
}

/// Dónde va cada cosa. Lo que no cabe en su rincón se aparta de lo que ya hay.
fn layout(hud: &Hud, t: &Table) -> Vec<(Key, Rect, Piece)> {
    let mut out: Vec<(Key, Rect, Piece)> = vec![];
    let full = Rect::from_corners(Vec2::ZERO, CANVAS);
    let split = t.split > 1;
    let narrow = grid(t.split).x > 2;
    for i in &hud.items {
        if let Spot::At(r) = i.spot {
            out.push((i.key, r, i.piece.clone()));
        }
    }
    let score = |i: usize| hud.scores[i].clone();
    if split {
        for i in 0..t.n {
            let Some(r) = (t.views)(i) else { continue };
            // Hacia fuera: el centro de abajo es de las CPU. Con más de cuatro, siempre a la izquierda.
            let x = if r.min.x < 1.0 || narrow { r.min.x + EDGE } else { r.max.x - EDGE - 232.0 };
            let card = Piece::Card { player: i, score: if hud.own_cards { default() } else { score(i) }, note: hud.notes[i].clone(), lit: hud.turn == Some(i) };
            let y = r.max.y - if narrow { 78.0 } else { 84.0 };
            out.push((("tarjeta", i), Rect::new(x, y, x + 232.0, y + 72.0), card));
        }
        let rest: Vec<usize> = (0..t.n).filter(|i| (t.views)(*i).is_none()).collect();
        if !hud.own_cards && !rest.is_empty() {
            // Si sobra un hueco, en él; si no, en el centro o, con más de cuatro vistas, en lo que deja
            // libre la tarjeta de la última.
            let gap = spare(t.split);
            let free = match panes(t.split).last() {
                Some(r) if gap => *r,
                Some(r) if narrow => Rect { min: vec2(r.min.x + EDGE + 232.0, r.min.y), max: r.max },
                _ => full,
            };
            // Sin puntos va el nombre, que necesita sitio para leerse entero.
            let wide = rest.iter().any(|i| hud.own_cards || score(*i).is_empty());
            let (cols, w) = match (gap, wide) { (true, true) => (3, 200.0), (true, false) => (4, 122.0), (_, true) => (4, 194.0), _ => (6, 122.0) };
            let (cols, w) = if narrow { (((free.width() / w) as usize).max(1), w.min(free.width() - 8.0)) } else { (cols, w) };
            for (k, i) in rest.iter().enumerate() {
                let row = &rest[k / cols * cols..(k / cols * cols + cols).min(rest.len())];
                let x = free.center().x - row.len() as f32 * w / 2.0 + (k % cols) as f32 * w;
                let y = free.max.y - 12.0 - 46.0 * (rest.len().div_ceil(cols) - k / cols) as f32;
                out.push((("tarjeta", *i), Rect::new(x + 3.0, y, x + w - 3.0, y + 42.0), Piece::Tag { player: *i, score: score(*i) }));
            }
        }
    } else if !hud.own_cards {
        let w = ((CANVAS.x - 16.0) / t.n.max(1) as f32 - 8.0).min(236.0);
        let left = (CANVAS.x - t.n as f32 * (w + 8.0)) / 2.0 + 4.0;
        for i in 0..t.n {
            // En el centro de abajo, de espaldas, está quien juega: con una o dos tarjetas, a los lados.
            let x = match t.n {
                1 => CANVAS.x - EDGE - w,
                2 if i == 0 => EDGE,
                2 => CANVAS.x - EDGE - w,
                _ => left + i as f32 * (w + 8.0),
            };
            let lit = hud.turn == Some(i);
            let y = if lit { 626.0 } else { 634.0 };
            out.push((("tarjeta", i), Rect::new(x, y, x + w, y + 74.0), Piece::Card { player: i, score: score(i), note: hud.notes[i].clone(), lit }));
        }
    }
    let mut taken: Vec<Rect> = out.iter().map(|o| o.1).collect();
    taken.push(BUTTONS);
    let mut pin = |key: Key, area: Rect, corner: Corner, piece: Piece| {
        let r = settle(area, corner, piece.size(), &taken);
        taken.push(r);
        out.push((key, r, piece));
    };
    if !hud.clock.is_empty() {
        pin(("reloj", 0), full, Corner::Top, Piece::Clock(hud.clock.clone(), hud.subtitle.clone()));
    }
    let hint = if hud.away.is_empty() { &hud.hint } else { &hud.away };
    if !hint.is_empty() {
        pin(("consejo", 0), full, Corner::Bottom, Piece::Hint(hint.clone()));
    }
    for (k, g) in hud.gauges.iter().enumerate() {
        pin(("barra", k), full, Corner::Bottom, Piece::Bar(g.clone()));
    }
    for (k, (name, value)) in hud.facts.iter().enumerate() {
        pin(("dato", k), full, Corner::TopLeft, Piece::Fact(name.to_string(), value.clone()));
    }
    for i in &hud.items {
        if let Spot::Pin(view, corner) = i.spot {
            let area = match view {
                Some(v) if split => (t.views)(v),
                _ => Some(full),
            };
            if let Some(area) = area {
                pin(i.key, area, corner, i.piece.clone());
            }
        }
    }
    out
}

/// Con `n` vistas, hueco de la número `k` justo encima de su tarjeta: hacia fuera, lejos de quien
/// corre por el centro. Con más de cuatro eso ya es el centro: va arriba, al lado del mapa.
pub fn over_card(n: usize, k: usize, size: Vec2) -> Rect {
    let r = panes(n)[k];
    if grid(n).x > 2 {
        let (x, y) = (r.min.x + 12.0, r.min.y + 10.0);
        return Rect::new(x, y, x + size.x.min(172.0), y + size.y);
    }
    let x = if r.min.x < 1.0 { r.min.x + EDGE } else { r.max.x - EDGE - size.x };
    let y = r.max.y - 84.0 - 8.0 - size.y;
    Rect::new(x, y, x + size.x, y + size.y)
}

/// Mapa pequeño arriba a la derecha de la vista `k`, para cuando hay más de dos.
pub fn small_map(n: usize, k: usize) -> Rect {
    const SIDE: f32 = 112.0;
    let r = panes(n)[k];
    if grid(n).x > 2 {
        // A la izquierda va la barra: el de la esquina, debajo de los botones.
        let (x, y) = (r.max.x - 10.0, if r.max.x > BUTTONS.min.x && r.min.y < 1.0 { BUTTONS.max.y + 4.0 } else { r.min.y + 10.0 });
        return Rect::new(x - SIDE, y, x, y + SIDE);
    }
    let x = if r.max.x > BUTTONS.min.x && r.min.y < 1.0 { BUTTONS.min.x - 6.0 } else { r.max.x - 12.0 };
    Rect::new(x - SIDE, r.min.y + 10.0, x, r.min.y + 10.0 + SIDE)
}

/// Sitio libre más cercano a un rincón, hacia dentro de la pantalla. Llena la columna, sigue en
/// la de al lado.
fn settle(area: Rect, corner: Corner, size: Vec2, taken: &[Rect]) -> Rect {
    use Corner::*;
    let (x, side) = match corner {
        TopLeft | BottomLeft => (area.min.x + EDGE, 1.0),
        Top | Bottom => (area.center().x - size.x / 2.0, 0.0),
        TopRight | BottomRight => (area.max.x - EDGE - size.x, -1.0),
    };
    let down = matches!(corner, TopLeft | Top | TopRight);
    let first = if down { area.min.y + 12.0 } else { area.max.y - 12.0 - size.y };
    for col in 0..12 {
        let x = x + side * 40.0 * col as f32;
        let mut y = first;
        while y >= area.min.y && y + size.y <= area.max.y {
            let r = Rect::new(x, y, x + size.x, y + size.y);
            let Some(hit) = taken.iter().find(|t| !t.inflate(GAP / 2.0).intersect(r).is_empty()) else { return r };
            y = if down { hit.max.y + GAP } else { hit.min.y - GAP - size.y };
        }
    }
    Rect::new(x, first, x + size.x, first + size.y)
}

// ---------------------------------------------------------------- Dibujo

#[derive(Component)]
struct HudPiece;

/// Lo que tapa el marcador ahora mismo, en puntos del lienzo: ahí no se ponen nombres.
#[derive(Resource, Default)]
pub struct Taken(pub Vec<Rect>);

/// Lo que hay dibujado de cada pieza.
type Shown = HashMap<Key, (Entity, Rect, Piece)>;

pub fn plugin(app: &mut App) {
    app.init_resource::<Hud>().init_resource::<Taken>().add_systems(Update, draw.after(super::MatchSet::Play).run_if(in_state(Screen::Match)));
}

fn draw(
    mut commands: Commands,
    hud: Res<Hud>,
    game: Res<Match>,
    session: Res<Session>,
    seats: Res<Seats>,
    views: Res<Views>,
    replay: Res<Replay>,
    (mut photos, touch): (Photos, Res<ByTouch>),
    alive: Query<(), With<HudPiece>>,
    mut shown: Local<Shown>,
    mut taken: ResMut<Taken>,
    mut was: Local<bool>,
) {
    let on = matches!(game.phase, Phase::Play | Phase::Countdown) && !replay.active();
    if on && *was && !(hud.is_changed() || views.is_changed() || seats.is_changed() || touch.is_changed()) {
        return;
    }
    *was = on;
    // Al empezar otra partida, el marco borra todo lo que hubiera.
    shown.retain(|_, s| alive.contains(s.0));
    let want = if on {
        let own = |i: usize| (views.on() && views.owns(i)).then(|| views.rect(i));
        layout(&hud, &Table { n: session.len(), views: &own, split: if views.on() { views.count() } else { 0 } })
    } else {
        vec![]
    };
    taken.0 = want.iter().map(|w| w.1).collect();
    shown.retain(|k, s| {
        let keep = want.iter().any(|w| w.0 == *k);
        if !keep {
            commands.entity(s.0).despawn();
        }
        keep
    });
    let mut cast = Cast { session: &session, photos: &mut photos, touch: &touch };
    for (key, r, piece) in want {
        let old = shown.get(&key);
        if old.is_some_and(|o| o.1 == r && o.2 == piece) && !touch.is_changed() {
            continue;
        }
        let new = canvas(&mut commands, 8, |p| piece.draw(p, r, &mut cast));
        commands.entity(new).insert((HudPiece, SceneRoot, DespawnOnExit(Screen::Match)));
        // Al retocar, sobrevive la entidad de siempre.
        let same = old.filter(|o| std::mem::discriminant(&o.2) == std::mem::discriminant(&piece)).map(|o| o.0);
        swap(&mut commands, old.map(|o| o.0).into_iter(), new, same.is_some());
        shown.insert(key, (same.unwrap_or(new), r, piece));
    }
}

/// Nombres y caras de quienes juegan.
pub struct Cast<'a, 'w> {
    pub session: &'a Session,
    pub photos: &'a mut Photos<'w>,
    pub touch: &'a ByTouch,
}

impl Cast<'_, '_> {
    fn name(&self, i: usize) -> &str {
        if i < self.session.len() { self.session.name(i) } else { "" }
    }

    fn face(&mut self, p: &mut Ui, i: usize, s: f32) {
        if let Some(q) = self.session.players.get(i) {
            let face = self.photos.portrait(&q.spec);
            // Una mano en la esquina de la cara: juega sin sensores.
            let (hand, b) = ((!q.cpu && self.touch.0[i]).then(|| self.photos.icon(Icon::Hand)), (s * 0.44).max(18.0));
            p.spawn(Node { width: px(s), height: px(s), flex_shrink: 0.0, ..default() }).with_children(|p| {
                portrait(p, s, PLAYER_COLORS[i], face);
                if q.aid { help_mark(p, s) }
                if let Some(hand) = hand { touch_badge(p, s - b * 0.8, s - b * 0.8, b, hand) }
            });
        }
    }
}

/// Fondo claro con bisel de todas las piezas.
fn plate(p: &mut Ui, r: [f32; 4], round: f32, c: Color, lit: bool, body: impl FnOnce(&mut Ui)) {
    p.spawn((
        Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(round)), ..at(r[0], r[1], r[2], r[3]) },
        if lit { vertical(hex(0xfff8dc), hex(0xffe08a)) } else { vertical(Color::WHITE, hex(0xe1e9f5)) },
        BorderColor::all(Color::WHITE),
        bevel(lit),
        raised(c, if lit { 1.0 } else { 0.6 }),
    ))
    .with_children(body);
}

fn row(r: [f32; 4], gap: f32) -> Node {
    Node { align_items: AlignItems::Center, column_gap: px(gap), ..at(r[0], r[1], r[2], r[3]) }
}

/// Texto que da un salto cuando cambia.
fn pulse(p: &mut Ui, text: &str, size: f32, color: Color) {
    p.spawn((Node { flex_shrink: 0.0, ..default() }, Beat(text.into()), Spring::default())).with_children(|p| label(p, text, size, color));
}

/// Barra con su tramo bueno marcado en oro.
fn tube(p: &mut Ui, r: [f32; 4], g: &Gauge) {
    meter(p, r, g.value, g.color);
    if let Some((a, b)) = g.sweet {
        p.spawn((Node { border: UiRect::all(px(3.0)), border_radius: BorderRadius::all(px(8.0)), ..at(r[0] + r[2] * a, r[1] - 3.0, r[2] * (b - a), r[3] + 6.0) }, BorderColor::all(GOLD), BoxShadow::new(alpha(GOLD, 0.6), px(0.0), px(0.0), px(1.0), px(6.0))));
    }
}

/// Una frase larga, en dos renglones parecidos.
fn folded(text: &str) -> Vec<String> {
    let half = text.len() / 2;
    match text.match_indices(' ').map(|m| m.0).min_by_key(|i| i.abs_diff(half)) {
        Some(i) if breadth(text, 22.0) > 440.0 => vec![text[..i].into(), text[i + 1..].into()],
        _ => vec![text.into()],
    }
}

fn stamina_color(v: f32) -> Color {
    if v > 0.5 { MINT } else if v > 0.25 { AMBER } else { CORAL }
}

const DIM: Color = hex(0x4a5878);

impl Piece {
    /// Lo que mide cada pieza sin encoger, en puntos del lienzo.
    pub fn size(&self) -> Vec2 {
        match self {
            Piece::Card { .. } => vec2(232.0, 72.0),
            Piece::Tag { .. } => vec2(116.0, 42.0),
            Piece::Clock(t, s) => vec2((breadth(t, 38.0) + 56.0).max(breadth(s, 20.0) + 44.0).clamp(170.0, 460.0), if s.is_empty() { 60.0 } else { 86.0 }),
            Piece::Fact(a, b) => vec2((breadth(a, 20.0) + 34.0).max(breadth(b, 27.0) + 34.0).clamp(140.0, 300.0), 72.0),
            Piece::Banner(a, b) => {
                let rows = folded(b);
                let wide = rows.iter().map(|l| breadth(l, 22.0)).fold(0.0, f32::max);
                vec2((breadth(a, 42.0) + 60.0).max(wide + 52.0).clamp(280.0, 606.0), 74.0 + 28.0 * rows.len() as f32)
            }
            Piece::Hint(t) => vec2((breadth(t, 24.0) + 48.0).min(1100.0), 44.0),
            Piece::Turn { player: _, text } => vec2((breadth(text, 20.0) + 100.0).clamp(250.0, 420.0), 72.0),
            Piece::Wind { .. } => vec2(168.0, 72.0),
            Piece::Bar(_) => vec2(300.0, 62.0),
            Piece::Power(_) => vec2(92.0, 290.0),
            Piece::Stamina(_) => vec2(232.0, 40.0),
            Piece::Map(_) => vec2(184.0, 184.0),
            Piece::Laps { .. } => vec2(176.0, 76.0),
            Piece::Place { .. } => vec2(140.0, 76.0),
            Piece::Combo { .. } => vec2(200.0, 86.0),
            Piece::Versus { sides, .. } => vec2(900.0, if sides.iter().any(|s| s.stamina.is_some()) { 100.0 } else { 84.0 }),
            Piece::Racks { carts, each, .. } => vec2(22.0 + *each as f32 * 27.0, 22.0 + *carts as f32 * 27.0),
            Piece::Sheet(rows) => vec2(295.0 + 65.0 * (rows.first().map_or(10, |f| f.totals.len()).max(3) as f32 - 1.0), 8.0 + 64.0 * rows.len() as f32),
            Piece::Baseball(_) => vec2(348.0, 150.0),
            Piece::Teams { players, .. } => vec2(216.0 + 32.0 * players.iter().map(Vec::len).max().unwrap_or(0) as f32, 110.0),
            Piece::Rally(rows) => vec2(256.0 + 40.0 * rows.iter().map(|r| r.games.len()).max().unwrap_or(0) as f32, 14.0 + 48.0 * rows.len() as f32),
            Piece::Golf { pars, rows, .. } => vec2(312.0 + 46.0 * pars.len() as f32, 86.0 + 44.0 * rows.len() as f32),
            Piece::Hole { .. } => vec2(230.0, 108.0),
            Piece::Medals { .. } => vec2(296.0, 116.0),
        }
    }

    /// Dibuja la pieza ajustada a un rectángulo. Sirve también fuera del marcador, dentro de
    /// cualquier `ui::canvas`.
    pub fn draw(&self, p: &mut Ui, r: Rect, cast: &mut Cast) {
        // Las tarjetas y las barras se maquetan a su sitio; lo demás se dibuja a su tamaño y se escala entero.
        let size = if matches!(self, Piece::Card { .. } | Piece::Tag { .. } | Piece::Bar(_)) { r.size() } else { self.size() };
        let k = (r.size() / size).min_element().max(0.05);
        let corner = r.center() - size / 2.0;
        p.spawn((at(corner.x, corner.y, size.x, size.y), UiTransform::from_scale(Vec2::splat(k)))).with_children(|p| self.body(p, size, cast));
    }

    fn body(&self, p: &mut Ui, s: Vec2, cast: &mut Cast) {
        let all = [0.0, 0.0, s.x, s.y];
        match self {
            Piece::Card { player, score, note, lit } => card(p, s, *player, score, note, *lit, cast),
            Piece::Tag { player, score } => plate(p, all, 14.0, PLAYER_COLORS[*player], false, |p| {
                p.spawn(row([4.0, 0.0, s.x - 14.0, s.y - 6.0], 7.0)).with_children(|p| {
                    cast.face(p, *player, 30.0);
                    let text = if score.is_empty() { cast.name(*player) } else { score };
                    let (t, size) = fit(text, s.x - 54.0, 22.0);
                    label(p, t, size, darken(PLAYER_COLORS[*player], 0.25));
                });
            }),
            Piece::Clock(time, note) => plate(p, all, 22.0, TEAL, false, |p| {
                p.spawn(centered(at(0.0, 0.0, s.x - 6.0, 54.0))).with_children(|p| {
                    let (t, size) = fit(time, s.x - 30.0, 38.0);
                    label(p, t, size, INK);
                });
                if !note.is_empty() {
                    p.spawn(centered(at(0.0, 48.0, s.x - 6.0, 28.0))).with_children(|p| {
                        let (t, size) = fit(note, s.x - 26.0, 20.0);
                        label(p, t, size, DIM);
                    });
                }
            }),
            Piece::Fact(name, value) => plate(p, all, 18.0, TEAL, false, |p| {
                for (text, y, h, size, c) in [(name, 4.0, 26.0, 20.0, DIM), (value, 28.0, 34.0, 27.0, INK)] {
                    p.spawn(centered(at(0.0, y, s.x - 6.0, h))).with_children(|p| {
                        let (t, size) = fit(text, s.x - 24.0, size);
                        label(p, t, size, c);
                    });
                }
            }),
            Piece::Banner(name, line) => plate(p, all, 26.0, GOLD, true, |p| {
                let rows = folded(line).into_iter().enumerate().map(|(k, l)| (l, 58.0 + 28.0 * k as f32, 28.0, 22.0, DIM));
                for (text, y, h, size, c) in std::iter::once((name.clone(), 6.0, 54.0, 42.0, INK)).chain(rows) {
                    p.spawn(centered(at(0.0, y, s.x - 6.0, h))).with_children(|p| {
                        let (t, size) = fit(&text, s.x - 40.0, size);
                        label(p, t, size, c);
                    });
                }
            }),
            Piece::Hint(text) => {
                p.spawn((Node { border: UiRect::all(px(1.5)), border_radius: BorderRadius::MAX, ..centered(at(0.0, 0.0, s.x, s.y)) }, dark_glass(0.72))).with_children(|p| {
                    let (t, size) = fit(text, s.x - 36.0, 24.0);
                    label(p, t, size, Color::WHITE);
                });
            }
            Piece::Turn { player, text } => plate(p, all, 22.0, PLAYER_COLORS[*player], true, |p| {
                p.spawn(row([8.0, 0.0, s.x - 20.0, s.y - 6.0], 12.0)).with_children(|p| {
                    cast.face(p, *player, 52.0);
                    p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::FlexStart, ..default() }).with_children(|p| {
                        let (t, size) = fit(cast.name(*player), s.x - 100.0, 26.0);
                        label(p, t, size, darken(PLAYER_COLORS[*player], 0.3));
                        let (t, size) = fit(text, s.x - 96.0, 20.0);
                        label(p, t, size, DIM);
                    });
                });
            }),
            Piece::Wind { angle, speed } => plate(p, all, 18.0, SKY, false, |p| {
                // Cuanto más sopla, más caliente el color.
                let c = if *speed < 4.0 { TEAL } else if *speed < 8.0 { AMBER } else { CORAL };
                p.spawn((Node { border_radius: BorderRadius::MAX, ..centered(at(8.0, 5.0, 56.0, 56.0)) }, well(hex(0xd9e4f2)))).with_children(|p| {
                    p.spawn((Node { width: px(42.0), height: px(42.0), flex_shrink: 0.0, ..default() }, ImageNode { color: c, ..ImageNode::new(cast.photos.icon(Icon::Arrow)) }, UiTransform::from_rotation(Rot2::radians(*angle))));
                });
                p.spawn(Node { flex_direction: FlexDirection::Column, ..centered(at(68.0, 0.0, 90.0, 66.0)) }).with_children(|p| {
                    label(p, decimal(*speed, 1), 28.0, INK);
                    label(p, "m/s", 20.0, DIM);
                });
            }),
            Piece::Bar(g) => plate(p, all, 18.0, g.color, false, |p| {
                // En un cuarto de pantalla es más baja, pero la letra no encoge.
                let (y, down, tall) = if s.y < 56.0 { (-1.0, 24.0, 13.0) } else { (2.0, 30.0, 19.0) };
                p.spawn(centered(at(0.0, y, s.x - 6.0, 26.0))).with_children(|p| {
                    let (t, size) = fit(&g.label, s.x - 24.0, 20.0);
                    label(p, t, size, INK);
                });
                tube(p, [16.0, down, s.x - 38.0, tall], g);
            }),
            Piece::Power(g) => plate(p, all, 24.0, g.color, false, |p| {
                let (h, w) = (s.y - 62.0, 38.0);
                let x = (s.x - 6.0 - w) / 2.0;
                p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, ..at(x, 12.0, w, h) }, well(hex(0xd9dff0)))).with_children(|p| {
                    let fill = g.value.clamp(0.0, 1.0) * (h - 4.0 - (w - 4.0)) + if g.value > 0.0 { w - 4.0 } else { 0.0 };
                    p.spawn((Node { border_radius: BorderRadius::MAX, ..at(0.0, h - 4.0 - fill, w - 4.0, fill) }, jelly(g.color)));
                });
                if let Some((a, b)) = g.sweet {
                    p.spawn((Node { border: UiRect::all(px(4.0)), border_radius: BorderRadius::all(px(10.0)), ..at(x - 7.0, 12.0 + h * (1.0 - b), w + 14.0, h * (b - a)) }, BorderColor::all(GOLD), BoxShadow::new(alpha(GOLD, 0.7), px(0.0), px(0.0), px(1.0), px(8.0))));
                }
                p.spawn(centered(at(0.0, s.y - 46.0, s.x - 6.0, 36.0))).with_children(|p| {
                    let (t, size) = fit(&g.label, s.x - 14.0, 20.0);
                    label(p, t, size, INK);
                });
            }),
            Piece::Stamina(v) => plate(p, all, 20.0, stamina_color(*v), false, |p| {
                p.spawn(at(8.0, 3.0, 28.0, 28.0)).with_children(|p| glyph(p, 28.0, cast.photos.icon(Icon::Bolt), stamina_color(*v)));
                meter(p, [40.0, 7.0, s.x - 60.0, 20.0], *v, stamina_color(*v));
            }),
            Piece::Map(m) => {
                p.spawn((Node { border: UiRect::all(px(4.0)), border_radius: BorderRadius::MAX, ..at(0.0, 0.0, s.x, s.y) }, vertical(alpha(hex(0x2a9fb8), 0.86), alpha(hex(0x14657f), 0.9)), BorderColor::all(Color::WHITE), bevel(false), raised(TEAL, 0.8))).with_children(|p| {
                    let w = s.x - 8.0;
                    let image = cast.photos.track(m.track.id, &m.track.pts);
                    p.spawn((at(0.0, 0.0, w, w), ImageNode::new(image)));
                    for (q, on) in &m.marks {
                        let d = if *on { 15.0 } else { 10.0 };
                        p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, ..at(q.x * w - d / 2.0, q.y * w - d / 2.0, d, d) }, BackgroundColor(if *on { GOLD } else { hex(0x8fb9c6) }), BorderColor::all(Color::WHITE)));
                    }
                    for (i, q) in &m.dots {
                        p.spawn((Node { border: UiRect::all(px(3.0)), border_radius: BorderRadius::MAX, ..at(q.x * w - 10.0, q.y * w - 10.0, 20.0, 20.0) }, BackgroundColor(PLAYER_COLORS[i % MAX_PLAYERS]), BorderColor::all(Color::WHITE), BoxShadow::new(alpha(NIGHT, 0.5), px(0.0), px(1.0), px(0.0), px(3.0))));
                    }
                });
            }
            Piece::Laps { lap, of, time } => plate(p, all, 18.0, TEAL, false, |p| {
                p.spawn(at(9.0, 6.0, 30.0, 30.0)).with_children(|p| glyph(p, 30.0, cast.photos.icon(Icon::Flag), TEAL));
                p.spawn(centered(at(38.0, 0.0, s.x - 56.0, 42.0))).with_children(|p| pulse(p, &format!("{lap}/{of}"), 32.0, INK));
                p.spawn(centered(at(0.0, 40.0, s.x - 6.0, 28.0))).with_children(|p| label(p, time.clone(), 22.0, DIM));
            }),
            Piece::Place { place, of } => plate(p, all, 18.0, medal(*place), *place == 1, |p| {
                p.spawn(centered(at(0.0, 1.0, s.x - 6.0, 44.0))).with_children(|p| pulse(p, &format!("{place}.º"), 38.0, darken(medal(*place), 0.35)));
                p.spawn(centered(at(0.0, 42.0, s.x - 6.0, 26.0))).with_children(|p| label(p, format!("de {of}"), 20.0, DIM));
            }),
            Piece::Combo { n, text } => {
                let c = [SKY, MINT, AMBER, CORAL, PINK][(*n as usize / 3).min(4)];
                p.spawn(Node { flex_direction: FlexDirection::Column, ..centered(at(0.0, 0.0, s.x, s.y)) }).with_children(|p| {
                    p.spawn((Node::default(), Beat(n.to_string()), Spring::from(0.5))).with_children(|p| stroked(p, &format!("x{n}"), Stroke::hero(48.0 + (*n as f32).min(12.0), c)));
                    p.spawn((Node { border_radius: BorderRadius::MAX, padding: UiRect::axes(px(12.0), px(1.0)), ..default() }, BackgroundColor(darken(c, 0.3)))).with_children(|p| label(p, text.clone(), 20.0, Color::WHITE));
                });
            }
            Piece::Versus { sides, text } => versus(p, s, sides, text, cast),
            Piece::Sheet(rows) => sheet(p, s, rows, cast),
            Piece::Racks { shots, carts, each } => plate(p, all, 18.0, AMBER, false, |p| {
                for k in 0..carts * each {
                    let (x, y) = (10.0 + (k % each) as f32 * 27.0, 9.0 + (k / each) as f32 * 27.0);
                    let gold = k % each == each - 1;
                    let (d, fill, edge) = match shots.get(k) {
                        Some(true) => (22.0, if gold { GOLD } else { hex(0xff7a1f) }, Color::WHITE),
                        Some(false) => (14.0, hex(0xb4bfd3), hex(0xe1e9f5)),
                        None => (if k == shots.len() { 22.0 } else { 18.0 }, Color::WHITE, if gold { GOLD } else { hex(0xf0a56b) }),
                    };
                    let node = Node { border: UiRect::all(px(3.0)), border_radius: BorderRadius::MAX, ..at(x + (22.0 - d) / 2.0, y + (22.0 - d) / 2.0, d, d) };
                    p.spawn((node, BackgroundColor(fill), BorderColor::all(edge)));
                }
            }),
            Piece::Baseball(d) => baseball(p, s, d),
            Piece::Teams { rows, players, ball } => plate(p, all, 22.0, TEAL, false, |p| {
                for (k, (name, points, c)) in rows.iter().enumerate() {
                    let y = 8.0 + 46.0 * k as f32;
                    p.spawn((Node { border_radius: BorderRadius::all(px(11.0)), justify_content: JustifyContent::SpaceBetween, padding: UiRect::horizontal(px(9.0)), ..row([8.0, y, 164.0, 41.0], 4.0) }, jelly(*c))).with_children(|p| {
                        let (t, size) = fit(name, 98.0, 22.0);
                        stroked(p, &t, Stroke::light(size, darken(*c, 0.5)));
                        p.spawn((Node::default(), Beat(points.to_string()), Spring::default())).with_children(|p| stroked(p, &points.to_string(), Stroke::light(28.0, darken(*c, 0.5))));
                    });
                    if *ball == Some(k) {
                        p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, ..at(176.0, y + 12.0, 18.0, 18.0) }, BackgroundColor(hex(0xff8a2a)), BorderColor::all(hex(0x8f3f0c))));
                    }
                    for (q, i) in players[k].iter().enumerate() {
                        p.spawn(at(198.0 + 32.0 * q as f32 - 2.0, y + 3.0, 36.0, 36.0)).with_children(|p| cast.face(p, *i, 36.0));
                    }
                }
            }),
            Piece::Rally(rows) => rally(p, s, rows, cast),
            Piece::Medals { mark, goals, unit } => medals(p, s, *mark, goals, unit, cast),
            Piece::Golf { pars, rows, hole } => golf(p, s, pars, rows, *hole, cast),
            Piece::Hole { hole, par, stroke, meters, word } => plate(p, all, 20.0, MINT, false, |p| {
                p.spawn((Node { border_radius: BorderRadius::all(px(15.0)), ..centered(at(6.0, 6.0, 74.0, 90.0)) }, jelly(MINT))).with_children(|p| {
                    p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|p| {
                        label(p, "Hoyo", 20.0, Color::WHITE);
                        label(p, hole.to_string(), 38.0, Color::WHITE);
                    });
                });
                let meters = if *meters < 10.0 { format!("{} m", decimal(*meters, 1)) } else { format!("{meters:.0} m") };
                for (k, (t, size, c)) in [(format!("Par {par}"), 22.0, DIM), (format!("{word} {stroke}"), 22.0, INK), (meters, 26.0, darken(MINT, 0.25))].into_iter().enumerate() {
                    p.spawn(centered(at(84.0, 4.0 + 31.0 * k as f32, 136.0, 32.0))).with_children(|p| label(p, t, size, c));
                }
            }),
        }
    }
}

/// Color del puesto: oro, plata, bronce y el resto.
fn medal(place: usize) -> Color {
    [GOLD, hex(0x9aa6bd), hex(0xc98352), SKY][(place.max(1) - 1).min(3)]
}

fn card(p: &mut Ui, s: Vec2, i: usize, score: &str, note: &str, lit: bool, cast: &mut Cast) {
    let c = PLAYER_COLORS[i];
    let ink = darken(c, 0.3);
    plate(p, [0.0, 0.0, s.x, s.y], 18.0, c, lit, |p| {
        // Lomo de color: se sabe de quién es aunque no se llegue a leer.
        p.spawn((Node { border_radius: BorderRadius::px(14.0, 14.0, 0.0, 0.0), ..at(0.0, 0.0, s.x - 6.0, 5.0) }, BackgroundColor(c)));
        if s.x < 186.0 {
            // Muchos jugadores: cara y puntos arriba y, debajo, el nombre a todo lo ancho.
            p.spawn(Node { justify_content: JustifyContent::Center, ..row([0.0, 6.0, s.x - 6.0, 36.0], 7.0) }).with_children(|p| {
                cast.face(p, i, 34.0);
                if !score.is_empty() {
                    let (t, size) = fit(score, s.x - 62.0, 28.0);
                    pulse(p, &t, size, ink);
                }
            });
            let (t, size) = fit(if note.is_empty() { cast.name(i) } else { note }, s.x - 16.0, 20.0);
            p.spawn(centered(at(0.0, 40.0, s.x - 6.0, 26.0))).with_children(|p| label(p, t, size, INK));
            return;
        }
        p.spawn(at(8.0, 9.0, 52.0, 52.0)).with_children(|p| cast.face(p, i, 52.0));
        let w = s.x - 78.0;
        let (name, size) = fit(cast.name(i), w, if score.is_empty() && note.is_empty() { 26.0 } else { 20.0 });
        if score.is_empty() && note.is_empty() {
            p.spawn(row([68.0, 5.0, w, 60.0], 0.0)).with_children(|p| label(p, name, size, INK));
            return;
        }
        p.spawn(row([68.0, 7.0, w, 25.0], 0.0)).with_children(|p| label(p, name, size, INK));
        p.spawn(row([68.0, 31.0, w, 34.0], 9.0)).with_children(|p| {
            let mut left = w;
            if !score.is_empty() {
                let (t, size) = fit(score, w, 30.0);
                left -= breadth(&t, size) + 9.0;
                pulse(p, &t, size, ink);
            }
            if !note.is_empty() && left > 40.0 {
                let (t, size) = fit(note, left, 20.0);
                label(p, t, size, DIM);
            }
        });
    });
}

fn versus(p: &mut Ui, s: Vec2, sides: &[Fighter; 2], text: &str, cast: &mut Cast) {
    for (k, f) in sides.iter().enumerate() {
        let (c, w, left) = (PLAYER_COLORS[f.player], s.x / 2.0 - 62.0, k == 0);
        let x = if left { 0.0 } else { s.x - w };
        plate(p, [x, 0.0, w, s.y], 22.0, c, false, |p| {
            let face = if left { 8.0 } else { w - 14.0 - 62.0 };
            p.spawn(at(face, (s.y - 68.0) / 2.0, 62.0, 62.0)).with_children(|p| cast.face(p, f.player, 62.0));
            let (x, w) = (if left { 80.0 } else { 14.0 }, w - 100.0);
            let dir = |n: Node| Node { flex_direction: if left { FlexDirection::Row } else { FlexDirection::RowReverse }, justify_content: JustifyContent::SpaceBetween, ..n };
            let tall = f.health.is_some() || f.stamina.is_some();
            p.spawn(dir(row([x, if tall { 5.0 } else { 0.0 }, w, if tall { 32.0 } else { s.y - 6.0 }], 8.0))).with_children(|p| {
                let (t, size) = fit(cast.name(f.player), w - 28.0 * f.wins.1 as f32, 24.0);
                label(p, t, size, darken(c, 0.3));
                // Asaltos o tocados: bolas que se encienden.
                p.spawn(Node { column_gap: px(5.0), flex_direction: if left { FlexDirection::Row } else { FlexDirection::RowReverse }, ..default() }).with_children(|p| {
                    for q in 0..f.wins.1 {
                        let on = q < f.wins.0;
                        p.spawn((Node { width: px(21.0), height: px(21.0), border: UiRect::all(px(3.0)), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(if on { GOLD } else { hex(0xc8d1e2) }), BorderColor::all(if on { darken(GOLD, 0.2) } else { Color::WHITE }), Beat(on.to_string()), Spring::default()));
                    }
                });
            });
            // Las barras se vacían hacia fuera, cada una desde el centro.
            let mut bar = |y: f32, h: f32, v: f32, c: Color| {
                p.spawn((at(x, y, w, h), UiTransform { scale: vec2(if left { -1.0 } else { 1.0 }, 1.0), ..default() })).with_children(|p| meter(p, [0.0, 0.0, w, h], v, c));
            };
            if let Some(v) = f.health {
                bar(40.0, 24.0, v, stamina_color(v));
            }
            if let Some(v) = f.stamina {
                bar(70.0, 14.0, v, SKY);
            }
        });
    }
    plate(p, [s.x / 2.0 - 56.0, 6.0, 112.0, s.y - 12.0], 22.0, TEAL, false, |p| {
        // Con una segunda línea, la primera sube.
        let h = if text.contains('\n') { s.y - 40.0 } else { s.y - 18.0 };
        p.spawn(centered(at(0.0, 0.0, 106.0, h))).with_children(|p| {
            let (t, size) = fit(text.lines().next().unwrap_or(""), 98.0, 32.0);
            label(p, t, size, INK);
        });
        if let Some(note) = text.lines().nth(1) {
            p.spawn(centered(at(0.0, s.y - 46.0, 106.0, 26.0))).with_children(|p| {
                let (t, size) = fit(note, 96.0, 20.0);
                label(p, t, size, DIM);
            });
        }
    });
}

fn sheet(p: &mut Ui, s: Vec2, rows: &[Frames], cast: &mut Cast) {
    plate(p, [0.0, 0.0, s.x, s.y], 20.0, TEAL, false, |p| {
        for (k, f) in rows.iter().enumerate() {
            let (y, c) = (3.0 + 64.0 * k as f32, PLAYER_COLORS[f.player]);
            p.spawn(at(8.0, y + 4.0, 50.0, 50.0)).with_children(|p| cast.face(p, f.player, 50.0));
            let (name, size) = fit(cast.name(f.player), 104.0, 22.0);
            p.spawn(row([66.0, y, 108.0, 58.0], 0.0)).with_children(|p| label(p, name, size, darken(c, 0.3)));
            for e in 0..f.totals.len() {
                let w = if e + 1 == f.totals.len() { 84.0 } else { 62.0 };
                let on = f.now == Some(e);
                p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::all(px(9.0)), ..at(178.0 + 65.0 * e as f32, y + 2.0, w, 54.0) }, BackgroundColor(if on { hex(0xfff1c2) } else { Color::WHITE }), BorderColor::all(if on { GOLD } else { hex(0xc3cee0) }))).with_children(|p| {
                    p.spawn((centered(at(0.0, 0.0, w - 4.0, 24.0)), BackgroundColor(alpha(c, 0.18)))).with_children(|p| {
                        let text = f.rolls.get(e).map_or("", String::as_str);
                        label(p, text, 20.0, if text.contains(['X', '/']) { CORAL } else { INK });
                    });
                    let total = f.totals.get(e).copied().flatten().map_or(String::new(), |t| t.to_string());
                    p.spawn(centered(at(0.0, 24.0, w - 4.0, 26.0))).with_children(|p| label(p, total, 21.0, INK));
                });
            }
        }
    });
}

fn baseball(p: &mut Ui, s: Vec2, d: &Diamond) {
    plate(p, [0.0, 0.0, s.x, s.y], 22.0, MINT, false, |p| {
        // Equipos y carreras.
        for (k, (name, runs, c)) in d.runs.iter().take(2).enumerate() {
            p.spawn((Node { border_radius: BorderRadius::all(px(11.0)), justify_content: JustifyContent::SpaceBetween, padding: UiRect::horizontal(px(9.0)), ..row([8.0, 8.0 + 46.0 * k as f32, 150.0, 41.0], 4.0) }, jelly(*c))).with_children(|p| {
                let (t, size) = fit(name, 90.0, 21.0);
                stroked(p, &t, Stroke::light(size, darken(*c, 0.5)));
                p.spawn((Node::default(), Beat(runs.to_string()), Spring::default())).with_children(|p| stroked(p, &runs.to_string(), Stroke::light(28.0, darken(*c, 0.5))));
            });
        }
        let (t, size) = fit(&d.inning, 146.0, 21.0);
        p.spawn(centered(at(8.0, 102.0, 150.0, 36.0))).with_children(|p| label(p, t, size, INK));
        // Bases: primera a la derecha, segunda arriba y tercera a la izquierda.
        for ((x, y), on) in [(48.0, 25.0), (25.0, 2.0), (2.0, 25.0)].into_iter().zip(d.bases) {
            p.spawn((
                Node { border: UiRect::all(px(3.0)), border_radius: BorderRadius::all(px(5.0)), ..at(196.0 + x, 12.0 + y, 27.0, 27.0) },
                BackgroundColor(if on { GOLD } else { hex(0xcdd6e6) }),
                BorderColor::all(if on { darken(GOLD, 0.2) } else { Color::WHITE }),
                UiTransform::from_rotation(Rot2::degrees(45.0)),
            ));
        }
        for (k, (name, n, of, c)) in [("B", d.balls, 3, MINT), ("S", d.strikes, 2, AMBER), ("O", d.outs, 2, CORAL)].into_iter().enumerate() {
            let x = 166.0 + [0.0, 66.0, 116.0][k];
            p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(1.0), ..at(x, 80.0, [62.0, 46.0, 46.0][k], 56.0) }).with_children(|p| {
                label(p, name, 21.0, INK);
                p.spawn(Node { column_gap: px(3.0), ..default() }).with_children(|p| {
                    for q in 0..of {
                        p.spawn((Node { width: px(18.0), height: px(18.0), border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(if q < n { c } else { hex(0xcdd6e6) }), BorderColor::all(Color::WHITE)));
                    }
                });
            });
        }
    });
}

fn rally(p: &mut Ui, s: Vec2, rows: &[Side], cast: &mut Cast) {
    plate(p, [0.0, 0.0, s.x, s.y], 20.0, TEAL, false, |p| {
        for (k, r) in rows.iter().enumerate() {
            let y = 4.0 + 48.0 * k as f32;
            let c = PLAYER_COLORS[r.players.first().copied().unwrap_or(0)];
            if k > 0 {
                p.spawn((at(10.0, y - 0.5, s.x - 26.0, 1.5), BackgroundColor(hex(0xc3cee0))));
            }
            for (q, i) in r.players.iter().take(2).enumerate() {
                p.spawn(at(8.0 + 24.0 * q as f32, y + 4.0, 38.0, 38.0)).with_children(|p| cast.face(p, *i, 38.0));
            }
            let pair = r.players.len() > 1;
            let (x, w) = if pair { (76.0, 80.0) } else { (53.0, 106.0) };
            let name = if pair { String::new() } else { cast.name(r.players.first().copied().unwrap_or(0)).to_string() };
            let (t, size) = fit(&name, w, 21.0);
            p.spawn(row([x, y, w, 46.0], 0.0)).with_children(|p| label(p, t, size, darken(c, 0.3)));
            if r.serving {
                p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, ..at(162.0, y + 15.0, 16.0, 16.0) }, BackgroundColor(hex(0xc6e234)), BorderColor::all(hex(0x7d9414))));
            }
            for (g, n) in r.games.iter().enumerate() {
                p.spawn(centered(at(182.0 + 40.0 * g as f32, y, 38.0, 46.0))).with_children(|p| label(p, n.to_string(), 26.0, INK));
            }
            p.spawn((Node { border_radius: BorderRadius::all(px(11.0)), ..centered(at(s.x - 72.0, y + 4.0, 58.0, 38.0)) }, jelly(c))).with_children(|p| {
                p.spawn((Node::default(), Beat(r.points.clone()), Spring::default())).with_children(|p| stroked(p, &r.points, Stroke::light(26.0, darken(c, 0.5))));
            });
        }
    });
}

fn medals(p: &mut Ui, s: Vec2, mark: f32, goals: &[f32; 4], unit: &str, cast: &mut Cast) {
    let won = goals.iter().filter(|g| mark >= **g).count();
    plate(p, [0.0, 0.0, s.x, s.y], 20.0, METALS[won], won == 4, |p| {
        for (k, goal) in goals.iter().enumerate() {
            let (x, on) = (6.0 + 70.0 * k as f32, k < won);
            p.spawn((Node { flex_direction: FlexDirection::Column, ..centered(at(x, 3.0, 70.0, 66.0)) }, Beat(on.to_string()), Spring::default())).with_children(|p| {
                glyph(p, 38.0, cast.photos.icon(Icon::Medal), if on { METALS[k + 1] } else { hex(0xc9d2e2) });
                label(p, goal.to_string(), 20.0, if on { INK } else { DIM });
            });
        }
        // Lo recorrido desde la última medalla hasta la siguiente.
        let from = if won == 0 { 0.0 } else { goals[won - 1] };
        let (part, text) = match goals.get(won) {
            Some(to) => ((mark - from) / (to - from), if to - mark < 1.5 { "¡Solo falta 1!".into() } else { format!("Faltan {:.0} {unit}", to - mark) }),
            None => (1.0, "¡Platino!".into()),
        };
        meter(p, [14.0, 73.0, s.x - 34.0, 12.0], part.clamp(0.0, 1.0), METALS[(won + 1).min(4)]);
        p.spawn(centered(at(0.0, 84.0, s.x - 6.0, 26.0))).with_children(|p| {
            let (t, size) = fit(&text, s.x - 24.0, 20.0);
            label(p, t, size, DIM);
        });
    });
}

fn golf(p: &mut Ui, s: Vec2, pars: &[u8], rows: &[(usize, Vec<Option<u8>>)], hole: usize, cast: &mut Cast) {
    let total = s.x - 116.0;
    plate(p, [0.0, 0.0, s.x, s.y], 22.0, MINT, false, |p| {
        p.spawn((Node { border_radius: BorderRadius::px(18.0, 18.0, 0.0, 0.0), ..at(0.0, 0.0, s.x - 6.0, 40.0) }, jelly(MINT)));
        if hole < pars.len() {
            p.spawn((Node { border_radius: BorderRadius::all(px(12.0)), ..at(195.0 + 46.0 * hole as f32, 42.0, 44.0, s.y - 53.0) }, BackgroundColor(alpha(GOLD, 0.32))));
            p.spawn((Node { border_radius: BorderRadius::all(px(12.0)), ..at(195.0 + 46.0 * hole as f32, 3.0, 44.0, 34.0) }, jelly(AMBER)));
        }
        let cell = |p: &mut Ui, x: f32, y: f32, w: f32, text: String, size: f32, c: Color| {
            p.spawn(centered(at(x, y, w, 36.0))).with_children(|p| label(p, text, size, c));
        };
        cell(p, 6.0, 2.0, 186.0, "Hoyo".into(), 22.0, Color::WHITE);
        cell(p, 6.0, 40.0, 186.0, "Par".into(), 21.0, DIM);
        cell(p, total, 2.0, 104.0, "Total".into(), 22.0, Color::WHITE);
        cell(p, total, 40.0, 104.0, pars.iter().map(|v| *v as u32).sum::<u32>().to_string(), 21.0, DIM);
        for (k, par) in pars.iter().enumerate() {
            let x = 194.0 + 46.0 * k as f32;
            cell(p, x, 2.0, 46.0, (k + 1).to_string(), 22.0, Color::WHITE);
            cell(p, x, 40.0, 46.0, par.to_string(), 21.0, DIM);
        }
        for (j, (i, strokes)) in rows.iter().enumerate() {
            let y = 78.0 + 44.0 * j as f32;
            p.spawn(at(8.0, y, 36.0, 36.0)).with_children(|p| cast.face(p, *i, 36.0));
            let (t, size) = fit(cast.name(*i), 142.0, 21.0);
            p.spawn(row([50.0, y, 144.0, 36.0], 0.0)).with_children(|p| label(p, t, size, darken(PLAYER_COLORS[*i], 0.3)));
            for (k, (n, par)) in strokes.iter().zip(pars).enumerate() {
                let Some(n) = n else { continue };
                // Bajo par, redondo; sobre par, cuadrado: como en las tarjetas de verdad.
                let (d, x) = (*n as i32 - *par as i32, 194.0 + 46.0 * k as f32);
                let (back, round, ink) = match d {
                    ..=-2 => (GOLD, 18.0, INK),
                    -1 => (MINT, 18.0, Color::WHITE),
                    0 => (Color::NONE, 18.0, INK),
                    1 => (hex(0xf7b9a5), 6.0, INK),
                    _ => (CORAL, 6.0, Color::WHITE),
                };
                p.spawn((Node { border_radius: BorderRadius::all(px(round)), ..centered(at(x + 6.0, y + 1.0, 34.0, 34.0)) }, BackgroundColor(back))).with_children(|p| label(p, n.to_string(), 23.0, ink));
            }
            let (sum, over) = strokes.iter().zip(pars).filter_map(|(n, p)| n.map(|n| (n as i32, n as i32 - *p as i32))).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            let text = if sum == 0 { String::new() } else { format!("{sum} ({})", relative(over)) };
            let (t, size) = fit(&text, 106.0, 22.0);
            cell(p, total, y, 104.0, t, size, INK);
        }
    });
}

/// Golpes respecto al par, como se dice en golf: «E», «+3», «−2».
pub fn relative(over: i32) -> String {
    match over {
        0 => "E".into(),
        o if o > 0 => format!("+{o}"),
        o => format!("−{}", -o),
    }
}

/// Muestras de cada pieza, para las capturas `hud-…`.
#[cfg(test)]
pub fn samples(hud: &mut Hud, set: usize, people: &[usize]) {
    let gauge = |label: &str, value: f32, color: Color| Gauge { label: label.into(), value, color, sweet: Some((0.62, 0.82)) };
    let ring: Vec<Vec2> = (0..90).map(|k| k as f32 / 90.0 * std::f32::consts::TAU).map(|a| vec2(a.cos() * (90.0 + 30.0 * (3.0 * a).sin()), a.sin() * 60.0)).collect();
    let map = Map::new(&ring, true).marks([(ring[10], true), (ring[40], false), (ring[70], false)]);
    match set {
        0 => {
            hud.clock = "1:24".into();
            hud.subtitle = "Segundo tiempo".into();
            hud.facts = vec![("Distancia", "132 m".into())];
            hud.hint = "Mantén el botón y tira cuando la barra esté en el oro".into();
            hud.gauges = vec![gauge("Tensión", 0.7, AMBER)];
            hud.turn = Some(1);
            hud.notes[1] = "Strike".into();
            hud.pin("viento", 0, None, Corner::TopLeft, Piece::Wind { angle: 0.9, speed: 6.4 });
            hud.pin("mapa", 0, None, Corner::TopRight, Piece::Map(map.dots((0..5).map(|i| (i, ring[i * 9])))));
            hud.pin("vueltas", 0, None, Corner::TopRight, Piece::Laps { lap: 2, of: 3, time: "1:02,4".into() });
            hud.pin("puesto", 0, None, Corner::TopRight, Piece::Place { place: 2, of: 8 });
            hud.pin("fuerza", 0, None, Corner::BottomRight, Piece::Power(gauge("Fuerza", 0.55, CORAL)));
            hud.pin("racha", 0, None, Corner::Top, Piece::Combo { n: 7, text: "¡Seguidas!".into() });
            hud.pin("aguante", 0, None, Corner::BottomLeft, Piece::Stamina(0.35));
            hud.pin("turno", 0, None, Corner::TopLeft, Piece::Turn { player: 1, text: "Segundo lanzamiento".into() });
        }
        1 => {
            hud.own_cards = true;
            let side = |player: usize, health: f32, wins: u8| Fighter { player, health: Some(health), stamina: Some(0.6), wins: (wins, 3) };
            hud.pin("duelo", 0, None, Corner::Top, Piece::Versus { sides: [side(0, 0.8, 2), side(1, 0.25, 1)], text: "0:47".into() });
            let frames = |player: usize| Frames { player, rolls: ["X", "7 /", "9 –", "X", "X", "8 1"].map(String::from).to_vec(), totals: [20, 39, 48, 76, 95, 104, 0, 0, 0, 0].map(|t| (t > 0).then_some(t)).to_vec(), now: Some(6) };
            hud.pin("hoja", 0, None, Corner::Bottom, Piece::Sheet(vec![frames(0), frames(1)]));
            let row = |players: Vec<usize>, points: &str, serving: bool| Side { players, games: vec![6, 3, 2], points: points.into(), serving };
            hud.pin("tenis", 0, None, Corner::TopLeft, Piece::Rally(vec![row(vec![0], "40", true), row(vec![1], "V", false)]));
            hud.pin("dobles", 0, None, Corner::TopLeft, Piece::Rally(vec![row(vec![0, 2], "11", false), row(vec![1, 3], "9", true)]));
            hud.pin("beis", 0, None, Corner::TopRight, Piece::Baseball(Diamond { balls: 2, strikes: 1, outs: 2, bases: [true, false, true], inning: "Entrada 3".into(), runs: vec![("Azules".into(), 4, SKY), ("Rojos".into(), 12, CORAL)] }));
        }
        2 => {
            hud.pin("golf", 0, None, Corner::Top, Piece::Golf { pars: vec![4, 3, 5, 4, 4, 3, 4, 5, 4], rows: (0..4).map(|i| (i, vec![Some(3), Some(3), Some(3 + i as u8), Some(6), Some(5), None, None, None, None])).collect(), hole: 5 });
            hud.pin("hoyo", 0, None, Corner::TopLeft, Piece::Hole { hole: 6, par: 3, stroke: 2, meters: 8.4, word: "Golpe" });
        }
        _ => {
            hud.clock = "0:42".into();
            hud.subtitle = "Vuelta final".into();
            for (k, i) in people.iter().enumerate() {
                hud.notes[*i] = "+2".into();
                hud.pin("mapa", *i, Some(*i), if k % 2 == 0 { Corner::TopLeft } else { Corner::TopRight }, Piece::Laps { lap: 1 + k, of: 3, time: "0:42,7".into() });
                hud.pin("puesto", *i, Some(*i), if k % 2 == 0 { Corner::TopRight } else { Corner::TopLeft }, Piece::Place { place: k + 1, of: 8 });
                hud.pin("aguante", *i, Some(*i), if k % 2 == 0 { Corner::BottomLeft } else { Corner::BottomRight }, Piece::Stamina(0.9 - 0.25 * k as f32));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxes(hud: &Hud, n: usize, split: usize) -> Vec<(Key, Rect, Piece)> {
        let p = panes(split.max(1));
        let views = move |i: usize| (split > 1 && i < split).then(|| p[i]);
        layout(hud, &Table { n, views: &views, split })
    }

    #[test]
    fn a_new_star_takes_the_place_of_the_old_one() {
        let mut hud = Hud::default();
        let fact = |hud: &mut Hud, name, i| hud.pin(name, i, None, Corner::TopLeft, Piece::Fact("Altura".into(), "3 m".into()));
        for i in [0, 2] {
            fact(&mut hud, "altura", i);
        }
        fact(&mut hud, "reloj", 0);
        hud.follow(&["altura"], &[2]);
        assert_eq!(hud.items.iter().map(|i| i.key).collect::<Vec<_>>(), [("altura", 2), ("reloj", 0)]);
    }

    /// Con cualquier número de jugadores y de vistas, nada se pisa ni se sale.
    #[test]
    fn nothing_overlaps_or_leaves_the_screen() {
        let full = Rect::from_corners(Vec2::ZERO, CANVAS);
        for n in 1..=MAX_PLAYERS {
            for split in [0, 2, 3, 4, 5, 6, 7, 8].into_iter().filter(|s| *s <= n) {
                for set in 0..4 {
                    let mut hud = Hud { scores: std::array::from_fn(|i| format!("{}", 100 * i)), ..default() };
                    samples(&mut hud, set, &(0..split.max(1)).collect::<Vec<_>>());
                    // Con media pantalla no caben las piezas grandes de todos: se prueban las suyas.
                    if split > 4 || split > 0 && set < 3 {
                        continue;
                    }
                    let all = boxes(&hud, n, split);
                    for (i, a) in all.iter().enumerate() {
                        assert_eq!(full.intersect(a.1), a.1, "{n} jugadores, {split} vistas: {:?} se sale {:?}", a.0, a.1);
                        for b in &all[i + 1..] {
                            assert!(a.1.intersect(b.1).is_empty(), "{n} jugadores, {split} vistas: {:?} pisa {:?}", a.0, b.0);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn split_cards_stay_in_their_pane() {
        for split in 2..=MAX_PLAYERS {
            let hud = Hud { scores: std::array::from_fn(|i| i.to_string()), ..default() };
            let all = boxes(&hud, 8, split);
            for i in 0..split {
                let card = all.iter().find(|b| b.0 == ("tarjeta", i)).unwrap();
                assert_eq!(panes(split)[i].intersect(card.1), card.1);
            }
            assert_eq!(all.iter().filter(|b| matches!(b.2, Piece::Tag { .. })).count(), 8 - split);
        }
    }

    /// Lo de las carreras con más de dos vistas: la barra, el mapa, las tarjetas y las CPU.
    #[test]
    fn small_views_have_room_for_everything() {
        for n in 3..=MAX_PLAYERS {
            for split in 3..=n {
                let mut hud = Hud { scores: std::array::from_fn(|i| format!("{}.º", i + 1)), ..default() };
                for k in 0..split {
                    hud.put("mapa", k, small_map(split, k), Piece::Stamina(0.5));
                    hud.put("turbo", k, over_card(split, k, vec2(232.0, 48.0)), Piece::Stamina(0.5));
                }
                let all = boxes(&hud, n, split);
                for (i, a) in all.iter().enumerate() {
                    if !matches!(a.2, Piece::Tag { .. }) {
                        let pane = panes(split)[a.0.1];
                        assert_eq!(pane.intersect(a.1), a.1, "{split}: {:?} se sale de su vista", a.0);
                    }
                    assert!(a.1.intersect(BUTTONS).is_empty() || split < 5, "{split}: {:?} bajo los botones", a.0);
                    for b in &all[i + 1..] {
                        assert!(a.1.intersect(b.1).is_empty(), "{n} jugadores, {split} vistas: {:?} pisa {:?}", a.0, b.0);
                    }
                }
            }
        }
    }

    #[test]
    fn asking_again_updates_the_same_piece() {
        let mut hud = Hud::default();
        for v in [0.2, 0.4] {
            hud.pin("aguante", 3, None, Corner::BottomLeft, Piece::Stamina(v));
        }
        assert_eq!(hud.items.len(), 1);
        assert_eq!(hud.items[0].piece, Piece::Stamina(0.4));
        hud.drop("aguante");
        assert!(hud.items.is_empty());
    }

    #[test]
    fn maps_fit_in_their_circle() {
        let m = Map::new(&[vec2(-500.0, 20.0), vec2(300.0, -90.0), vec2(0.0, 800.0)], true).dots([(0, vec2(9_000.0, 0.0)), (1, vec2(0.0, 0.0))]);
        assert!(m.track.pts.iter().map(|p| Vec2::from(*p)).chain(m.dots.iter().map(|d| d.1)).all(|p| p.distance(Vec2::splat(0.5)) <= 0.475));
        assert_eq!(Map::new(&[], false).track.pts.len(), 0);
    }

    #[test]
    fn long_texts_shrink_or_are_cut() {
        assert_eq!(fit("Ana", 100.0, 26.0), ("Ana".to_string(), 26.0));
        let (t, size) = fit("Maximiliano", 100.0, 26.0);
        assert!(size >= 20.0 && breadth(&t, size) <= 104.0 && t.ends_with('…'), "{t} {size}");
        assert_eq!([0, 3, -2].map(relative), ["E", "+3", "−2"]);
    }
}
