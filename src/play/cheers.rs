//! Reacciones de quien mira: cada una sale en un globo por el lado de la pantalla que le toca a esa
//! persona, con su cara y su sonido. El globo busca sitio fuera del marcador y nunca va al centro,
//! que es donde se juega.

use bevy::prelude::*;

use super::hud::Taken;
use super::replay::Replay;
use super::views::Views;
use super::{Match, Phase};
use crate::audio::{Sfx, sfx};
use crate::booth::Photos;
use crate::geo::*;
use crate::network::Emote;
use crate::state::*;
use crate::ui::anim::{Bob, Leaving, dismiss};
use crate::ui::canvas;
use crate::ui::icons::Icon;
use crate::ui::nav::Spring;
use crate::ui::scenery::SceneRoot;
use crate::ui::widgets::*;

/// Lo que se queda cada globo, en segundos. Algo más que la pausa entre dos de la misma persona:
/// quien no para de mandar tiene siempre uno, y solo uno.
const STAY: f32 = 2.3;
/// Lo que mide, con lo que asoma el dibujo por arriba.
const SIZE: Vec2 = vec2(196.0, 122.0);
const EDGE: f32 = 14.0;
/// Entre las bandas de una repetición y por encima de las tarjetas.
const ROOM: (f32, f32) = (84.0, 618.0);

/// Globo de una persona.
#[derive(Component)]
pub struct Balloon {
    pub seat: usize,
    #[cfg(test)]
    pub kind: usize,
    at: Rect,
    left: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, show.after(super::MatchSet::Play).run_if(in_state(Screen::Match)));
}

/// Hueco libre en un lado, de abajo arriba. Si la columna está llena, sigue en la de al lado.
fn spot(right: bool, taken: &[Rect]) -> Rect {
    let column = |k: usize| {
        let x = EDGE + k as f32 * (SIZE.x + 8.0);
        if right { CANVAS.x - x - SIZE.x } else { x }
    };
    for k in 0..2 {
        let x = column(k);
        let mut y = ROOM.1 - SIZE.y;
        while y >= ROOM.0 {
            let r = Rect::new(x, y, x + SIZE.x, y + SIZE.y);
            let Some(hit) = taken.iter().find(|t| !t.intersect(r).is_empty()) else { return r };
            y = hit.min.y - SIZE.y - 6.0;
        }
    }
    let x = column(0);
    Rect::new(x, ROOM.1 - SIZE.y, x + SIZE.x, ROOM.1)
}

fn show(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (game, session, seats): (Res<Match>, Res<Session>, Res<Seats>),
    (views, replay, taken): (Res<Views>, Res<Replay>, Res<Taken>),
    mut photos: Photos,
    mut events: MessageReader<Emote>,
    mut old: Query<(Entity, &mut Balloon), Without<Leaving>>,
) {
    for (e, mut b) in &mut old {
        b.left -= time.delta_secs().min(0.1);
        if b.left <= 0.0 {
            dismiss(&mut commands, e, if b.at.min.x > CANVAS.x / 2.0 { 1.0 } else { -1.0 });
        }
    }
    let mut busy: Vec<(usize, Rect)> = old.iter().filter(|(_, b)| b.left > 0.0).map(|(_, b)| (b.seat, b.at)).collect();
    for &Emote(seat, kind) in events.read() {
        let Some(s) = seats.0.get(seat) else { continue };
        sfx(&mut commands, Sfx::React(kind as u8));
        old.iter().filter(|(_, b)| b.seat == seat).for_each(|(e, _)| commands.entity(e).despawn());
        let at = busy.iter().find(|b| b.0 == seat).map(|b| b.1).unwrap_or_else(|| {
            // Cerca de su tarjeta: la primera mitad, a la izquierda. En los resultados y en el
            // tutorial, lo que hay que leer está a la derecha.
            let right = match game.phase {
                Phase::Tutorial | Phase::Results => false,
                _ if views.on() && views.owns(seat) => views.rect(seat).center().x > CANVAS.x / 2.0,
                _ => seat * 2 >= session.len().max(2),
            };
            let marker = if replay.active() { &[][..] } else { &taken.0 };
            spot(right, &marker.iter().copied().chain(busy.iter().map(|b| b.1)).collect::<Vec<_>>())
        });
        busy.retain(|b| b.0 != seat);
        busy.push((seat, at));
        let spec = session.players.get(seat).filter(|p| !p.cpu).map_or(&s.spec, |p| &p.spec);
        let face = photos.portrait(spec);
        let icon = photos.icon(drawing(kind).0);
        let e = canvas(&mut commands, 19, |p| draw(p, at, seat, kind, &spec.name, face, icon));
        commands.entity(e).insert((Balloon { seat, #[cfg(test)] kind, at, left: STAY }, SceneRoot, DespawnOnExit(Screen::Match)));
    }
}

/// Dibujo y color de cada reacción, en el orden de `EMOTES`.
fn drawing(kind: usize) -> (Icon, Color) {
    match kind {
        0 => (Icon::Laugh, hex(0xffc21f)),
        1 => (Icon::Scare, hex(0x62c3ff)),
        2 => (Icon::Clap, hex(0xff9d5c)),
        _ => (Icon::Flame, hex(0xff5a2b)),
    }
}

fn draw(p: &mut Ui, r: Rect, seat: usize, kind: usize, name: &str, face: Handle<Image>, icon: Handle<Image>) {
    let c = PLAYER_COLORS[seat];
    let side = if r.center().x > CANVAS.x / 2.0 { 1.0 } else { -1.0 };
    p.spawn((at(r.min.x, r.min.y, SIZE.x, SIZE.y), Spring::enter(0.0, vec2(side * 220.0, 30.0)))).with_children(|p| {
        p.spawn((Node { border: UiRect::all(px(5.0)), border_radius: BorderRadius::all(px(30.0)), ..at(0.0, 18.0, SIZE.x, SIZE.y - 18.0) }, pearl(0.97), BorderColor::all(c), raised(c, 1.0))).with_children(|p| {
            p.spawn(at(8.0, 3.0, 60.0, 60.0)).with_children(|p| portrait(p, 60.0, c, face));
            line(p, [8.0, 63.0, SIZE.x - 26.0, 28.0], name, 22.0, darken(c, 0.35), JustifyContent::Start);
        });
        // El dibujo asoma por arriba y late.
        p.spawn((at(86.0, -2.0, 92.0, 92.0), Spring::enter(0.06, vec2(0.0, 40.0)))).with_children(|p| {
            p.spawn((at(0.0, 0.0, 92.0, 92.0), Bob { height: 5.0, phase: seat as f32 * 1.3 })).with_children(|p| {
                let (back, [x, y, w, h]) = if kind == 3 { (hex(0xffd23d), [28.0, 40.0, 36.0, 44.0]) } else { (INK, [14.0, 12.0, 64.0, 64.0]) };
                if kind != 2 {
                    p.spawn((Node { border_radius: BorderRadius::MAX, ..at(x, y, w, h) }, BackgroundColor(back)));
                }
                p.spawn(at(0.0, 0.0, 92.0, 92.0)).with_children(|p| glyph(p, 92.0, icon, drawing(kind).1));
                if kind == 0 {
                    // Lágrimas de risa.
                    for x in [3.0, 73.0] {
                        p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::px(3.0, 8.0, 8.0, 8.0), ..at(x, 42.0, 16.0, 20.0) }, BackgroundColor(hex(0x3aa8ff)), BorderColor::all(Color::WHITE)));
                    }
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::hud::BUTTONS;

    /// Los ocho a la vez: ni se tapan, ni tapan las tarjetas ni los botones, ni van al centro.
    #[test]
    fn eight_balloons_fit_around_the_game() {
        let marker = [Rect::new(16.0, 12.0, 184.0, 84.0), Rect::new(16.0, 94.0, 200.0, 166.0), Rect::new(1080.0, 12.0, 1264.0, 196.0), Rect::new(8.0, 634.0, 1272.0, 708.0), BUTTONS];
        for replay in [false, true] {
            let mut taken = if replay { vec![] } else { marker.to_vec() };
            for k in 0..8 {
                let r = spot(k >= 4, &taken);
                assert!(taken.iter().all(|t| t.intersect(r).is_empty()), "{k}: {r:?}");
                assert!(r.min.x >= 0.0 && r.max.x <= CANVAS.x && r.min.y >= ROOM.0 && r.max.y <= ROOM.1);
                assert!(r.max.x < 440.0 || r.min.x > 840.0, "{k} tapa lo que se juega: {r:?}");
                taken.push(r);
            }
        }
        // Sin sitio, sale igual: más vale tapar algo un momento que no salir.
        assert!(spot(true, &[Rect::from_corners(Vec2::ZERO, CANVAS)]).min.x > 840.0);
    }

    #[test]
    fn every_reaction_has_its_own_drawing_and_sound() {
        let n = crate::network::EMOTES.len();
        let all: std::collections::HashSet<Icon> = (0..n).map(|k| drawing(k).0).collect();
        assert_eq!(all.len(), n);
        assert!((0..n).all(|k| Sfx::ALL.contains(&Sfx::React(k as u8))));
    }
}
