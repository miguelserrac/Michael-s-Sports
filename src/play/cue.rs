//! Pistas de juego: lo que hay que hacer ahora mismo, o lo que acaba de pasar. Van siempre por delante
//! de los personajes, con contorno, a `LEAST` de alto como poco y enteras dentro de su vista, también
//! con la pantalla partida. Las que saltan y se van son `fx::pop_text`, `fx::pop_on` y
//! `fx::pop_beside`, que cumplen lo mismo; el cartel que se queda mientras haga falta es `sign`.
//!
//! ```ignore
//! let e = cue::sign(&mut kit, &mut photos, i, "Esquiva", TEAL, slot);   // al montar la escena
//! cue.at = Some((punto, true));                                       // en cada fotograma: hacia la derecha
//! cue.at = None;                                                      // ya no hace falta
//! ```

use bevy::prelude::*;

use super::fx;
use crate::booth::Photos;
use crate::geo::*;
use crate::kit::Kit;
use crate::ui::icons::Icon;
use crate::ui::widgets::{NIGHT, Ui, glyph, label};
use crate::ui::world::{WorldLabel, place_labels};

/// Lo menos que mide la letra de una pista en el lienzo de 1280×720: a 3 metros se lee de un vistazo.
pub const LEAST: f32 = 28.0;
/// Por delante del marcador, y por detrás de los resultados y de los rótulos del centro.
pub const FRONT: i32 = 10;

/// Contorno de una pista de ese color: blanco o noche, el que más se despegue de la letra.
pub fn edge(fill: Color) -> Color {
    if contrast(fill, Color::WHITE) >= 3.0 { Color::WHITE } else { NIGHT }
}

fn contrast(a: Color, b: Color) -> f32 {
    let (a, b) = (a.to_linear().luminance(), b.to_linear().luminance());
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Cartel con una palabra y una flecha.
#[derive(Component, Default)]
pub struct Cue {
    /// De quién es.
    pub who: usize,
    /// Punto del mundo en el que sale, y si señala a la derecha.
    pub at: Option<(Vec3, bool)>,
}

/// La flecha de un lado.
#[derive(Component)]
struct Way(bool);

/// Crea un cartel, escondido, para `who`. `view`: en qué vista sale (`views::slot`).
pub fn sign(kit: &mut Kit, photos: &mut Photos, who: usize, text: &str, color: Color, view: Option<usize>) -> Entity {
    let arrow = photos.icon(Icon::Arrow);
    let node = Node { position_type: PositionType::Absolute, display: Display::None, align_items: AlignItems::Center, column_gap: px(8.0), border: UiRect::all(px(3.0)), border_radius: BorderRadius::MAX, padding: UiRect::axes(px(16.0), px(3.0)), ..default() };
    let look = (BackgroundColor(darken(color, 0.30)), BorderColor::all(Color::WHITE), BoxShadow::new(NIGHT.with_alpha(0.45), px(0.0), px(4.0), px(0.0), px(8.0)));
    let place = WorldLabel { view, hold: true, ..WorldLabel::point(Vec3::ZERO) };
    let e = kit.commands.spawn((node, look, place, Visibility::Hidden, GlobalZIndex(FRONT), Cue { who, at: None })).id();
    fx::loose(kit, e);
    kit.commands.entity(e).with_children(|p| {
        let side = |p: &mut Ui, right: bool| {
            let turn = UiTransform::from_rotation(Rot2::radians(if right { 1.0 } else { -1.0 } * std::f32::consts::FRAC_PI_2));
            p.spawn((Node::default(), turn, Way(right))).with_children(|p| glyph(p, 40.0, arrow.clone(), Color::WHITE));
        };
        side(p, false);
        label(p, text, 32.0, Color::WHITE);
        side(p, true);
    });
    e
}

/// Enseña o esconde cada cartel, y lo hace latir para que llame la atención.
fn show(time: Res<Time>, mut cues: Query<(&Cue, &mut Node, &mut WorldLabel, &mut UiTransform, &Children), Without<Way>>, mut ways: Query<(&Way, &mut Node)>) {
    let beat = 1.0 + 0.06 * (time.elapsed_secs_wrapped() * 20.0).sin();
    for (cue, mut node, mut place, mut form, kids) in &mut cues {
        let display = if cue.at.is_some() { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        let Some((at, right)) = cue.at else { continue };
        if place.at != at {
            place.at = at;
        }
        form.scale = Vec2::splat(beat);
        for k in kids {
            if let Ok((way, mut node)) = ways.get_mut(*k) {
                let display = if way.0 == right { Display::Flex } else { Display::None };
                if node.display != display {
                    node.display = display;
                }
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, show.before(place_labels).run_if(in_state(crate::state::Screen::Match)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::PLAYER_COLORS;

    /// La letra se despega de su contorno, sea del color que sea.
    #[test]
    fn every_hint_has_an_outline_that_shows() {
        let used = [0xffb800, 0xe0704a, 0x24506e, 0x15938c, 0x14a396, 0x5c6a72, 0xffffff];
        for c in PLAYER_COLORS.into_iter().chain(used.map(hex)) {
            assert!(contrast(c, edge(c)) >= 3.0, "{c:?}: {}", contrast(c, edge(c)));
        }
        assert!(contrast(darken(hex(0x14a396), 0.30), Color::WHITE) > 4.5);
    }
}
