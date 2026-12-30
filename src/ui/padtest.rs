//! Prueba de mando: qué llega de cada móvil, un móvil 3D que lo copia y los gestos que se le
//! reconocen al vuelo.
//!
//! Los móviles 3D están en una mesa lejos de la isla, en rejilla, y una sola cámara los pinta en
//! una imagen; cada tarjeta enseña su trozo.

use bevy::camera::RenderTarget;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

use super::icons::Icon;
use super::nav::Beat;
use super::widgets::*;
use super::{Data, UiAction, UiPrefs};
use crate::audio::{Sfx, sfx_with};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Controls, Gesture, Listening, Move, Side, Signal, Trackers};
use crate::state::*;

/// Gestos que se pueden probar sin tocar ningún botón del móvil.
pub const TRIES: [(&str, Gesture, Icon); 3] = [("Golpear", Gesture::Racket, Icon::Bolt), ("Remar", Gesture::Canoe, Icon::Waves), ("Saltar", Gesture::Board, Icon::Arrow)];

/// Último gesto reconocido a alguien.
#[derive(Clone, Debug, PartialEq)]
pub struct Catch {
    pub what: String,
    pub power: f32,
    /// Cuántos lleva desde que se abrió la prueba.
    pub count: u32,
    at: f32,
}

#[derive(Resource, Default)]
pub struct Bench {
    image: Option<Handle<Image>>,
    pub caught: [Option<Catch>; MAX_PLAYERS],
}

/// Móvil 3D de un asiento.
#[derive(Component)]
struct Twin(usize);

/// Lado de cada trozo de la imagen, en píxeles, y de su hueco en la mesa.
const CELL: f32 = 320.0;
const GAP: f32 = 2.0;
/// Donde se montan las miniaturas: ahí el sombreador sabe que lo son.
const TABLE: Vec3 = Vec3::new(1000.0, -900.0, -900.0);
const FOV: f32 = 0.24;

pub fn plugin(app: &mut App) {
    app.init_resource::<Bench>()
        .add_systems(OnEnter(Screen::PadTest), lay)
        .add_systems(OnExit(Screen::PadTest), |mut listening: ResMut<Listening>| *listening = Listening::default())
        .add_systems(Update, (catch, copy).chain().run_if(in_state(Screen::PadTest)))
        // Al final del todo: el marco de las partidas también decide qué se escucha.
        .add_systems(Last, listen.run_if(in_state(Screen::PadTest)));
}

/// La cámara mira la mesa como quien sostiene el móvil: desde detrás y algo por encima.
fn view() -> Quat {
    Quat::from_rotation_x(-0.75)
}

fn spot(i: usize) -> Vec3 {
    TABLE + view() * vec3(((i % 4) as f32 - 1.5) * GAP, (0.5 - (i / 4) as f32) * GAP, 0.0)
}

fn lay(mut kit: Kit, mut bench: ResMut<Bench>) {
    bench.caught = default();
    let image = bench.image.get_or_insert_with(|| kit.images.add(Image::new_target_texture(4 * CELL as u32, 2 * CELL as u32, TextureFormat::Rgba8UnormSrgb, None))).clone();
    let far = GAP / (FOV / 2.0).tan();
    kit.commands.spawn((
        Camera3d::default(),
        Camera { order: -5, clear_color: ClearColorConfig::Custom(Color::srgba(1.0, 1.0, 1.0, 0.0)), ..default() },
        RenderTarget::Image(image.into()),
        Projection::Perspective(PerspectiveProjection { fov: FOV, far: far * 2.0, ..default() }),
        Tonemapping::None,
        Transform::from_translation(TABLE + view() * Vec3::Z * far).with_rotation(view()),
        DespawnOnExit(Screen::PadTest),
    ));
    let toy = kit.mats.toy.clone();
    for i in 0..MAX_PLAYERS {
        let mesh = kit.cached_kind("movil-de-prueba", i, || phone(PLAYER_COLORS[i]));
        kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_translation(spot(i)), Visibility::Hidden, Twin(i), DespawnOnExit(Screen::PadTest)));
    }
}

/// Tumbado, con la pantalla hacia arriba y el borde de arriba hacia −Z.
fn phone(c: Color) -> Geo {
    let mut g = Geo::new();
    g.rounded_box(Vec3::ZERO, vec3(0.36, 0.045, 0.72), 0.04, darken(c, 0.25));
    g.rounded_box(vec3(0.0, 0.02, 0.0), vec3(0.325, 0.036, 0.685), 0.03, hex(0x18243c));
    g.rounded_box(vec3(0.0, 0.034, 0.03), vec3(0.29, 0.03, 0.59), 0.02, lighten(c, 0.35));
    // La flecha dice cuál es el borde de arriba, y las cámaras, cuál es la espalda.
    for (k, half) in [0.035, 0.085, 0.135, 0.185].into_iter().enumerate() {
        g.rounded_box(vec3(0.0, 0.05, -0.36 + 0.06 * k as f32), vec3(half, 0.026, 0.034), 0.015, Color::WHITE);
    }
    g.rounded_box(vec3(0.0, 0.05, 0.02), vec3(0.06, 0.026, 0.2), 0.015, Color::WHITE);
    g.rounded_box(vec3(0.0, 0.048, 0.5), vec3(0.13, 0.024, 0.045), 0.02, Color::WHITE);
    for z in [-0.56, -0.38] {
        g.ellipsoid(vec3(-0.2, -0.045, z), vec3(0.075, 0.03, 0.075), hex(0x18243c));
    }
    g
}

fn listen(prefs: Res<UiPrefs>, mut listening: ResMut<Listening>) {
    listening.0 = [Some(TRIES[prefs.gesture as usize % TRIES.len()].1); MAX_PLAYERS];
}

/// Nombre y fuerza de lo que se ha reconocido; `None` si no es un gesto.
fn describe(act: &Act) -> Option<(String, f32)> {
    let side = |x: f32| if x < -0.33 { " a la izquierda" } else if x > 0.33 { " a la derecha" } else { "" };
    Some(match act {
        Act::Swing(s) => (format!("Golpe{}", side(s.side)), s.power),
        Act::Throw(s) => (format!("Lanzamiento{}", side(s.side)), s.power),
        Act::Stroke(s, k) => (if *s == Side::Left { "Palada izquierda" } else { "Palada derecha" }.into(), *k),
        Act::Hop(k) => ("Salto".into(), *k),
        _ => return None,
    })
}

fn catch(mut commands: Commands, mut moves: MessageReader<Move>, mut bench: ResMut<Bench>, time: Res<Time<Real>>) {
    for m in moves.read() {
        let Some((what, power)) = describe(&m.act) else { continue };
        let Some(slot) = bench.caught.get_mut(m.seat) else { continue };
        let count = slot.as_ref().map_or(0, |c| c.count) + 1;
        *slot = Some(Catch { what, power, count, at: time.elapsed_secs() });
        sfx_with(&mut commands, Sfx::Tick, 0.5 + 0.5 * power.min(1.0), 0.8 + 0.5 * power.min(1.0));
    }
}

fn copy(time: Res<Time<Real>>, trackers: Res<Trackers>, controls: Res<Controls>, bench: Res<Bench>, seats: Res<Seats>, mut twins: Query<(&Twin, &mut Transform, &mut Visibility)>) {
    let now = time.elapsed_secs();
    for (Twin(i), mut t, mut v) in &mut twins {
        v.set_if_neq(if seats.0[*i].online() { Visibility::Inherited } else { Visibility::Hidden });
        let to = if trackers.live(*i) { controls.0[*i].blade } else { Quat::IDENTITY };
        t.rotation = t.rotation.slerp(to, 1.0 - (-24.0 * time.delta_secs()).exp());
        // Un latido con cada gesto.
        let since = bench.caught[*i].as_ref().map_or(9.0, |c| now - c.at);
        t.scale = Vec3::splat(1.0 + 0.16 * (-7.0 * since).exp());
    }
}

/// Lo que se cuenta de la señal, en el orden en que importa. `wide`: cabe una frase por línea.
fn facts(s: &Signal, live: bool, wide: bool) -> Vec<(&'static str, String)> {
    let ms = |t: f32| format!("{} ms", (t * 1000.0).round());
    let centered = if s.centered { "centrado" } else { "sin centrar" };
    vec![
        ("Datos", match live {
            false => "Ninguno".into(),
            // Los que llegan y los que toma el móvil: si no casan, se pierden por el camino.
            true if wide => format!("{} de {} por segundo", s.arrivals.round(), s.rate.round()),
            true => format!("{} de {} /s", s.arrivals.round(), s.rate.round()),
        }),
        ("Vía", if wide { s.link.to_string() } else if s.link.stream { "POST + SSE".into() } else { "WebSocket".into() }),
        ("Retraso", match (live, s.rtt) {
            (true, Some(r)) if wide => format!("{} (ida y vuelta, {})", ms(s.delay), ms(r)),
            (true, _) => ms(s.delay),
            // Sin sensores solo se conoce el eco.
            (false, Some(r)) => format!("Eco: {}", ms(r)),
            (false, None) => "Sin medir".into(),
        }),
        ("Móvil", s.os.label().into()),
        ("Postura", if live { format!("{}, {centered}", s.pose.label()) } else { centered.into() }),
    ]
}

/// Verde si llega casi todo lo que toma el móvil, ámbar si se pierde mucho y rojo si no llega nada.
fn health(s: &Signal, live: bool) -> Color {
    match live {
        false => hex(0xc0303a),
        true if s.arrivals < 0.7 * s.rate || s.rate < 25.0 => hex(0xa35a00),
        true => hex(0x0b7a56),
    }
}

pub fn draw(p: &mut Ui, d: &mut Data) {
    let here: Vec<usize> = (0..MAX_PLAYERS).filter(|i| d.seats.0[*i].online()).collect();
    let step = match here.len() {
        0 => String::new(),
        1 => "1 móvil".into(),
        n => format!("{n} móviles"),
    };
    header(p, &mut d.photos, Icon::Waves, "Prueba de mando", &step);
    back(p);
    if here.is_empty() {
        let icon = d.photos.icon(Icon::Phone);
        window(p, 270.0, 210.0, 740.0, 290.0, |p| {
            medallion(p, 36.0, 62.0, 150.0, icon, LAGOON);
            line(p, [216.0, 28.0, 490.0, 48.0], "No hay ningún móvil", 34.0, INK, JustifyContent::Start);
            p.spawn(at(216.0, 82.0, 490.0, 90.0)).with_children(|p| paragraph(p, "Escanea el QR y elige el modo con sensores: aquí verás moverse una copia de tu móvil.", 23.0, INK, 490.0));
            btn("Mostrar el QR", CORAL, UiAction::Open(Overlay::Qr), at(216.0, 192.0, 280.0, 66.0)).size(27.0).round().spawn(p);
        });
        return;
    }
    // Hasta dos, tarjetas de toda la altura; hasta cuatro, anchas; con más, la mitad de anchas.
    let (tall, wide) = (here.len() <= 2, here.len() <= 4);
    let (cols, w) = if wide { (2, 582.0) } else { (4, 287.0) };
    let face = if tall { 240.0 } else if wide { 196.0 } else { 124.0 };
    let left = if here.len() == 1 { 349.0 } else { 52.0 };
    for (k, &i) in here.iter().enumerate() {
        let (x, y) = (left + (k % cols) as f32 * if wide { 594.0 } else { 296.3 }, 113.0 + (k / cols) as f32 * 253.0);
        let c = PLAYER_COLORS[i];
        let live = d.trackers.live(i);
        let list = facts(&d.trackers.0[i].signal, live, wide);
        let caught = d.bench.caught[i].clone();
        window(p, x, y, w, if tall { 497.0 } else { 244.0 }, |p| {
            line(p, [14.0, 5.0, if tall { 550.0 } else if wide { face } else { 190.0 }, 32.0], &d.seats.0[i].spec.name, 23.0, darken(c, 0.3), if wide { JustifyContent::Center } else { JustifyContent::Start });
            p.spawn((
                Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::all(px(18.0)), overflow: Overflow::clip(), ..centered(at(12.0, 38.0, if tall { 554.0 } else { face }, if tall { 224.0 } else if wide { face - 4.0 } else { face })) },
                well(mix(c, Color::WHITE, 0.8)),
            ))
            .with_children(|p| {
                if let Some(image) = d.bench.image.clone() {
                    let from = vec2((i % 4) as f32, (i / 4) as f32) * CELL;
                    let tint = if live { Color::WHITE } else { alpha(Color::WHITE, 0.35) };
                    p.spawn((Node { width: px(face), height: px(face), flex_shrink: 0.0, ..default() }, ImageNode { rect: Some(Rect::from_corners(from, from + CELL)), color: tint, ..ImageNode::new(image) }));
                }
            });
            // Al lado o debajo, la señal; las tarjetas estrechas se quedan con lo principal.
            let (fx, fy, fw, rows) = if tall { (16.0, 268.0, 546.0, 5) } else if wide { (222.0, 6.0, 338.0, 5) } else { (142.0, 38.0, 134.0, 4) };
            for (r, (name, value)) in list.into_iter().take(rows).enumerate() {
                let y = fy + if wide { 28.0 } else { 31.0 } * r as f32;
                let ink = if r == 0 { health(&d.trackers.0[i].signal, live) } else { INK };
                if wide {
                    line(p, [fx, y, 90.0, 28.0], name, 20.0, hex(0x4a5878), JustifyContent::Start);
                    line(p, [fx + 86.0, y, fw - 86.0, 28.0], &value, 21.0, ink, JustifyContent::End);
                } else {
                    line(p, [fx, y, fw, 31.0], &value, if r == 0 { 22.0 } else { 20.0 }, ink, JustifyContent::Start);
                }
            }
            // Y debajo, el último gesto con su fuerza.
            let (gx, gy, gw) = if wide { (fx, fy + 145.0, fw) } else { (12.0, 168.0, 262.0) };
            let (text, power, count) = match &caught {
                Some(c) => (c.what.clone(), c.power, c.count),
                None if live => ("Haz el gesto…".into(), 0.0, 0),
                None => (if wide { "No llegan sus sensores" } else { "Sin datos" }.into(), 0.0, 0),
            };
            p.spawn((at(gx, gy, gw, 34.0), super::nav::Spring::default(), Beat(count.to_string()))).with_children(|p| {
                line(p, [0.0, 0.0, gw - 56.0, 34.0], &text, 23.0, if count > 0 { darken(c, 0.35) } else { hex(0x5a6684) }, JustifyContent::Start);
                if count > 0 {
                    line(p, [gw - 56.0, 0.0, 56.0, 34.0], &count.to_string(), 24.0, hex(0x4a5878), JustifyContent::End);
                }
            });
            meter(p, [gx, gy + if wide { 42.0 } else { 36.0 }, gw, if wide { 34.0 } else { 26.0 }], (power / 1.3).min(1.0), c);
        });
    }
    for (k, (text, _, icon)) in TRIES.into_iter().enumerate() {
        let on = d.prefs.gesture as usize == k;
        let icon = d.photos.icon(icon);
        btn(text, if on { CORAL } else { TEAL }, UiAction::TryGesture(k as u8), at(236.0 + 212.0 * k as f32, 638.0, 202.0, 62.0)).size(25.0).round().selected(on).icon(icon).spawn(p);
    }
    note(p, [880.0, 638.0, 348.0, 62.0], "Elige gesto y pruébalo.", 23.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::Swing;

    #[test]
    fn gestures_are_told_with_their_side_and_strength() {
        assert_eq!(describe(&Act::Swing(Swing::new(0.8).side(-0.9))), Some(("Golpe a la izquierda".into(), 0.8)));
        assert_eq!(describe(&Act::Stroke(Side::Right, 0.4)), Some(("Palada derecha".into(), 0.4)));
        assert_eq!(describe(&Act::Key(3)), None);
    }

    #[test]
    fn silence_is_never_shown_as_data() {
        let s = Signal { rate: 60.0, arrivals: 57.8, delay: 0.034, rtt: Some(0.021), ..default() };
        let say = |live, wide| facts(&s, live, wide).into_iter().map(|f| f.1).collect::<Vec<_>>();
        assert_eq!(say(true, false)[0], "58 de 60 /s");
        assert_eq!(say(true, true)[2], "34 ms (ida y vuelta, 21 ms)");
        assert_eq!((say(false, true)[0].as_str(), say(false, true)[2].as_str()), ("Ninguno", "Eco: 21 ms"));
        assert_ne!(health(&s, true), health(&Signal { arrivals: 20.0, ..s }, true));
    }
}
