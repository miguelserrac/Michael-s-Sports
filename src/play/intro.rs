//! Presentación: qué se juega, en qué rincón de la isla y quién. Sale tras el tutorial, mientras
//! se centran los mandos, y se salta con cualquier botón.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::{Match, Phase};
use crate::audio::{Sfx, sfx};
use crate::booth::Photos;
use crate::catalog::Sport;
use crate::geo::*;
use crate::motion::{Act, Move};
use crate::state::*;
use crate::ui::anim::{Leaving, dismiss};
use crate::ui::icons::Icon;
use crate::ui::nav::{Focusable, Spring};
use crate::ui::widgets::*;
use crate::ui::{Activate, UiAction, canvas};

/// Lo que dura si nadie la salta.
pub const LONG: f32 = 3.2;

#[derive(Component)]
struct Billing;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, show.run_if(in_state(Screen::Match)));
}

/// «Pulsa cualquier botón»: una tecla, el ratón, el botón grande o una tecla de un móvil, o
/// «Saltar» en el del jugador 1. Los golpes no cuentan: el brazo aún puede ir de camino.
#[derive(SystemParam)]
pub struct Skip<'w, 's> {
    keys: Option<Res<'w, ButtonInput<KeyCode>>>,
    mouse: Option<Res<'w, ButtonInput<MouseButton>>>,
    moves: MessageReader<'w, 's, Move>,
    acts: MessageReader<'w, 's, Activate>,
    buttons: Query<'w, 's, &'static Interaction, With<Focusable>>,
    modal: Res<'w, Modal>,
}

impl Skip<'_, '_> {
    /// Hay que llamarlo cada fotograma: lo que no se mira se pierde.
    pub fn pressed(&mut self) -> bool {
        let moved = self.moves.read().filter(|m| matches!(m.act, Act::Grab | Act::Key(_))).count() > 0;
        let asked = self.acts.read().filter(|a| a.0 == UiAction::Begin).count() > 0;
        // Escape abre la pausa.
        let key = self.keys.as_ref().is_some_and(|k| k.get_just_pressed().any(|k| !matches!(k, KeyCode::Escape | KeyCode::Backspace | KeyCode::F3 | KeyCode::F11 | KeyCode::AltLeft | KeyCode::SuperLeft)));
        let click = self.mouse.as_ref().is_some_and(|m| m.just_pressed(MouseButton::Left)) && self.buttons.iter().all(|i| *i == Interaction::None);
        self.modal.0.is_none() && (moved || asked || key || click)
    }
}

/// El rincón de la isla donde se juega cada deporte.
pub fn place(s: Sport) -> &'static str {
    match s {
        Sport::Bowling | Sport::TableTennis => "En el paseo marítimo",
        Sport::Tennis | Sport::Basketball | Sport::Boxing | Sport::Baseball => "En el polideportivo",
        Sport::Archery => "En las ruinas",
        Sport::Fencing => "En la plataforma de las ruinas",
        Sport::Golf | Sport::Disc => "En las terrazas",
        Sport::Canoe => "En el río, desde la cascada",
        Sport::Wakeboard | Sport::WaterScooter => "En la bahía",
        Sport::Cycling => "Por la carretera de la costa",
        Sport::Air => "En el cielo de la isla",
    }
}

fn show(mut commands: Commands, mut game: ResMut<Match>, session: Res<Session>, mut photos: Photos, mut skip: Skip, old: Query<Entity, (With<Billing>, Without<Leaving>)>) {
    let skipped = skip.pressed();
    let on = game.phase == Phase::Center && game.intro;
    if !on {
        old.iter().for_each(|e| dismiss(&mut commands, e, -1.0));
        return;
    }
    // El toque que cerró el tutorial no vale también para esto.
    if skipped && game.t > 0.25 {
        game.t = LONG;
        return;
    }
    if !old.is_empty() || game.t >= LONG {
        return;
    }
    sfx(&mut commands, if game.champion.is_some() { Sfx::Challenge } else { Sfx::Whoosh });
    let e = canvas(&mut commands, 14, |p| draw(p, &game, &session, &mut photos));
    commands.entity(e).insert((Billing, crate::ui::scenery::SceneRoot, DespawnOnExit(Screen::Match)));
}

fn draw(p: &mut Ui, game: &Match, session: &Session, photos: &mut Photos) {
    let (spec, sport) = (game.spec(), game.id.sport());
    let def = sport.def();
    // Quién juega, en fila; el campeón va aparte.
    let who: Vec<usize> = (0..session.len()).filter(|i| game.champion != Some(*i)).collect();
    let step = (1120.0 / who.len().max(1) as f32).min(190.0);
    let side = (step - 26.0).min(118.0);
    let left = 640.0 - step * who.len() as f32 / 2.0;
    for (k, &i) in who.iter().enumerate() {
        let c = PLAYER_COLORS[i];
        let (face, aid) = (photos.portrait(&session.players[i].spec), session.aided(i));
        p.spawn((at(left + step * k as f32, 76.0, step, side + 50.0), Spring::enter(0.12 + 0.07 * k as f32, vec2(0.0, -120.0)))).with_children(|p| {
            p.spawn(at((step - side) / 2.0, 0.0, side, side)).with_children(|p| {
                portrait(p, side, c, face);
                if aid { help_mark(p, side) }
            });
            let (name, size) = fit(session.name(i), step - 26.0, 24.0);
            p.spawn(centered(at(0.0, side + 6.0, step, 40.0))).with_children(|p| chip(p, name, size, c, on(c)));
        });
    }
    // Una ola que cruza la pantalla con el cartel.
    p.spawn((at(-800.0, 0.0, 2880.0, 720.0), Spring::enter(0.0, vec2(-500.0, 0.0)))).with_children(|p| {
        let surf = photos.icon(Icon::Surf);
        for (y, color, speed) in [(338.0, alpha(lighten(LAGOON, 0.42), 0.75), -40.0), (347.0, Color::WHITE, 26.0), (354.0, LAGOON, 26.0)] {
            p.spawn((at(-160.0, y, 3200.0, 160.0), ImageNode { color, flip_y: true, image_mode: NodeImageMode::Tiled { tile_x: true, tile_y: false, stretch_value: 1.0 }, ..ImageNode::new(surf.clone()) }, UiTransform::default(), crate::ui::anim::Surf { lap: 160.0, speed }));
        }
        p.spawn((at(0.0, 512.0, 2880.0, 500.0), vertical(LAGOON, darken(LAGOON, 0.35))));
    });
    let image = photos.icon(Icon::Sport(sport));
    p.spawn((at(64.0, 440.0, 176.0, 176.0), Spring::enter(0.2, vec2(-260.0, 0.0)))).with_children(|p| medallion(p, 0.0, 0.0, 176.0, image, def.color));
    let room = if game.champion.is_some() { 440.0 } else { 940.0 };
    let (title, text) = match game.drill {
        Some(d) => (d.info().title, d.info().text.to_string()),
        None => (spec.title, spec.options.list.get(game.option).map_or(String::new(), |o| o.to_string())),
    };
    p.spawn((at(268.0, 462.0, room, 140.0), Spring::enter(0.28, vec2(260.0, 0.0)))).with_children(|p| {
        let (title, size) = fit(title, room, 64.0);
        p.spawn(Node { align_items: AlignItems::Center, ..at(0.0, 0.0, room, 78.0) }).with_children(|p| stroked(p, &title, Stroke::light(size, darken(LAGOON, 0.6))));
        let line_ = if text.is_empty() { place(sport).into() } else { format!("{} · {text}", place(sport)) };
        line(p, [0.0, 80.0, room, 36.0], &line_, 27.0, Color::WHITE, JustifyContent::Start);
    });
    if game.champion.is_some() {
        let who = &def.champion;
        let face = photos.portrait(&(who.look)());
        p.spawn((at(730.0, 404.0, 500.0, 200.0), Spring::enter(0.55, vec2(420.0, 0.0)))).with_children(|p| {
            window(p, 0.0, 0.0, 500.0, 200.0, |p| {
                p.spawn(at(16.0, 22.0, 148.0, 148.0)).with_children(|p| portrait(p, 148.0, GOLD, face));
                line(p, [182.0, 14.0, 298.0, 40.0], who.name, 30.0, INK, JustifyContent::Start);
                p.spawn(at(182.0, 58.0, 296.0, 120.0)).with_children(|p| paragraph(p, who.line, 23.0, hex(0x3d4a68), 296.0));
            });
        });
    }
    p.spawn((at(860.0, 640.0, 372.0, 40.0), Spring::enter(0.7, Vec2::ZERO))).with_children(|p| line(p, [0.0, 0.0, 372.0, 40.0], "Pulsa cualquier botón para seguir", 21.0, Color::WHITE, JustifyContent::End));
}
