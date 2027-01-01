//! «¡Te toca, Ana!»: al empezar el turno de una persona, su cara y su nombre en grande. Lo pide
//! `Court::begin_turn`, así que ningún deporte tiene que hacer nada.
//!
//! No se pisa con nada: espera a que acabe la repetición o el rótulo que haya, deja paso al que
//! llegue y se quita en cuanto la persona coge la bola.

use bevy::prelude::*;

use super::court::Turns;
use super::fx::Shout;
use super::replay::Replay;
use super::{Match, Phase};
use crate::audio::{Sfx, sfx_with};
use crate::booth::Photos;
use crate::geo::*;
use crate::motion::{Controls, Source};
use crate::state::*;
use crate::ui::anim::{Leaving, dismiss};
use crate::ui::canvas;
use crate::ui::nav::Spring;
use crate::ui::scenery::SceneRoot;
use crate::ui::widgets::*;

/// Lo que se lee, en segundos.
const STAY: f32 = 1.7;
/// Lo que se espera a que haya sitio. Más tarde ya no hace falta decirlo.
const PATIENCE: f32 = 2.6;

#[derive(Component)]
pub struct Call {
    pub who: usize,
    t: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, announce.after(super::MatchSet::Play).run_if(in_state(Screen::Match)));
}

fn announce(
    mut commands: Commands,
    time: Res<Time>,
    (game, session, controls, replay): (Res<Match>, Res<Session>, Res<Controls>, Res<Replay>),
    mut turns: ResMut<Turns>,
    mut photos: Photos,
    shouts: Query<(), With<Shout>>,
    mut old: Query<(Entity, &mut Call), Without<Leaving>>,
    mut waited: Local<f32>,
) {
    let busy = replay.active() || !shouts.is_empty() || game.phase != Phase::Play;
    // Apuntar o tensar ya es jugar: el rótulo taparía lo que se mira.
    let started = |i: usize| {
        let c = &controls.0[i];
        c.grip || c.source != Source::Sensors && c.draw > 0.1
    };
    for (e, mut c) in &mut old {
        c.t += time.delta_secs();
        if c.t > STAY || busy || game.turn != Some(c.who) || started(c.who) {
            dismiss(&mut commands, e, -1.0);
        }
    }
    let Some(i) = turns.call else {
        *waited = 0.0;
        return;
    };
    *waited += time.delta_secs();
    if game.turn != Some(i) || started(i) || *waited > PATIENCE {
        turns.call = None;
        return;
    }
    if busy || !old.is_empty() {
        return;
    }
    turns.call = None;
    let face = photos.portrait(&session.players[i].spec);
    let e = canvas(&mut commands, 20, |p| draw(p, session.name(i), PLAYER_COLORS[i], face));
    commands.entity(e).insert((Call { who: i, t: 0.0 }, SceneRoot, DespawnOnExit(Screen::Match)));
    sfx_with(&mut commands, Sfx::Gate, 1.2, 1.0);
}

fn draw(p: &mut Ui, name: &str, c: Color, face: Handle<Image>) {
    const TALL: f32 = 124.0;
    // Sin llegar a las esquinas, donde están el viento, el mapa y el palo.
    let (text, size) = fit(&format!("¡Te toca, {name}!"), 660.0, 84.0);
    let wide = breadth(&text, size) + TALL + 96.0;
    p.spawn((at((CANVAS.x - wide) / 2.0, 124.0, wide, TALL), Spring::enter(0.0, vec2(620.0, 0.0)))).with_children(|p| {
        p.spawn((
            Node { border: UiRect::all(px(6.0)), border_radius: BorderRadius::MAX, ..at(0.0, 8.0, wide, TALL - 16.0) },
            vertical(lighten(c, 0.1), darken(c, 0.24)),
            BorderColor::all(Color::WHITE),
            raised(c, 1.6),
        ))
        .with_children(|p| reflect(p, BorderRadius::MAX, percent(46.0), 0.34));
        p.spawn((at(-6.0, -6.0, TALL + 12.0, TALL + 12.0), Spring::pop(0.08))).with_children(|p| portrait(p, TALL + 12.0, c, face));
        p.spawn(centered(at(TALL + 14.0, 0.0, wide - TALL - 44.0, TALL - 6.0))).with_children(|p| stroked(p, &text, Stroke { width: 3.0, outline: darken(c, 0.55), ..Stroke::light(size, darken(c, 0.6)) }));
    });
}
