//! Marcador: datos sueltos que rellenan las actividades (`Hud`) y piezas de cristal que los
//! pintan siempre igual. Lo que no quepa aquí (la hoja de los bolos, un minimapa…) lo dibuja
//! cada deporte con `ui::canvas`.

use bevy::prelude::*;

use super::{Match, Phase};
use crate::booth::Photos;
use crate::geo::*;
use crate::state::*;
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
    /// Y lo pequeño de debajo.
    pub notes: [String; MAX_PLAYERS],
    /// Centro de arriba: reloj, marcador, asalto…
    pub clock: String,
    /// Debajo del reloj.
    pub subtitle: String,
    /// Fichas de datos a la izquierda: «Viento», «3 m/s →».
    pub facts: Vec<(&'static str, String)>,
    pub gauges: Vec<Gauge>,
    /// Consejo de una línea, abajo.
    pub hint: String,
    /// De quién es el turno: su tarjeta se enciende.
    pub turn: Option<usize>,
    /// Las tarjetas las pinta el deporte.
    pub own_cards: bool,
}

#[derive(Component)]
struct HudRoot;

pub fn plugin(app: &mut App) {
    app.init_resource::<Hud>().add_systems(Update, draw.after(super::MatchSet::Play).run_if(in_state(Screen::Match)));
}

fn draw(mut commands: Commands, hud: Res<Hud>, game: Res<Match>, session: Res<Session>, seats: Res<Seats>, mut photos: Photos, old: Query<Entity, With<HudRoot>>, mut last: Local<Option<Hud>>) {
    let on = matches!(game.phase, Phase::Play | Phase::Countdown);
    if !on {
        *last = None;
        old.iter().for_each(|e| commands.entity(e).despawn());
        return;
    }
    if last.as_ref() == Some(&*hud) && !seats.is_changed() {
        return;
    }
    let same = last.is_some();
    *last = Some(hud.clone());
    let n = session.len();
    let e = canvas(&mut commands, 8, |p| {
        if !hud.own_cards {
            let w = if n > 6 { 142.0 } else { 172.0 };
            let left = (1280.0 - n as f32 * (w + 8.0)) / 2.0;
            for i in 0..n {
                let c = PLAYER_COLORS[i];
                let lit = hud.turn == Some(i);
                let face = photos.portrait(&session.players[i].spec);
                p.spawn((
                    Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(18.0)), align_items: AlignItems::Center, column_gap: px(8.0), padding: UiRect::horizontal(px(8.0)), ..at(left + i as f32 * (w + 8.0), 640.0 - if lit { 8.0 } else { 0.0 }, w, 66.0) },
                    if lit { vertical(hex(0xfff6d2), hex(0xffdf8a)) } else { vertical(Color::WHITE, hex(0xdde7f2)) },
                    BorderColor::all(Color::WHITE),
                    bevel(lit),
                    raised(c, if lit { 1.0 } else { 0.5 }),
                ))
                .with_children(|p| {
                    portrait(p, 46.0, c, face);
                    p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::FlexStart, ..default() }).with_children(|p| {
                        let score = &hud.scores[i];
                        label(p, if score.is_empty() { session.name(i).to_string() } else { score.clone() }, if score.chars().count() > 7 { 20.0 } else { 26.0 }, darken(c, 0.2));
                        let note = if hud.notes[i].is_empty() && !score.is_empty() { session.name(i) } else { &hud.notes[i] };
                        label(p, note, 15.0, INK);
                    });
                });
            }
        }
        if !hud.clock.is_empty() {
            p.spawn((
                Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(22.0)), flex_direction: FlexDirection::Column, ..centered(at(500.0, 12.0, 280.0, if hud.subtitle.is_empty() { 62.0 } else { 88.0 })) },
                vertical(Color::WHITE, hex(0xdde7f2)),
                BorderColor::all(Color::WHITE),
                bevel(false),
                raised(SKY, 0.7),
            ))
            .with_children(|p| {
                label(p, hud.clock.clone(), 36.0, INK);
                if !hud.subtitle.is_empty() {
                    label(p, hud.subtitle.clone(), 20.0, hex(0x4a5878));
                }
            });
        }
        for (k, (name, value)) in hud.facts.iter().enumerate() {
            p.spawn((
                Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(18.0)), flex_direction: FlexDirection::Column, ..centered(at(16.0, 16.0 + k as f32 * 76.0, 168.0, 68.0)) },
                vertical(Color::WHITE, hex(0xdde7f2)),
                BorderColor::all(Color::WHITE),
                bevel(false),
                raised(MINT, 0.5),
            ))
            .with_children(|p| {
                label(p, *name, 16.0, hex(0x4a5878));
                label(p, value.clone(), 24.0, INK);
            });
        }
        for (k, g) in hud.gauges.iter().enumerate() {
            let y = 590.0 - k as f32 * 46.0 - if hud.hint.is_empty() { 0.0 } else { 40.0 };
            p.spawn(Node { align_items: AlignItems::Center, justify_content: JustifyContent::End, ..at(330.0, y, 170.0, 34.0) }).with_children(|p| stroked(p, &g.label, Stroke::light(22.0, INK)));
            meter(p, [512.0, y + 3.0, 300.0, 28.0], g.value, g.color);
            if let Some((a, b)) = g.sweet {
                p.spawn((Node { border: UiRect::all(px(3.0)), border_radius: BorderRadius::all(px(8.0)), ..at(512.0 + 300.0 * a, y, 300.0 * (b - a), 34.0) }, BorderColor::all(GOLD)));
            }
        }
        if !hud.hint.is_empty() {
            p.spawn(centered(at(140.0, 594.0, 1000.0, 36.0))).with_children(|p| stroked(p, &hud.hint, Stroke::light(26.0, INK)));
        }
    });
    commands.entity(e).insert((HudRoot, SceneRoot, DespawnOnExit(Screen::Match)));
    swap(&mut commands, old.iter(), e, same);
}
