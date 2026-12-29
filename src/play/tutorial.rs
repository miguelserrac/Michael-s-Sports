//! Tutorial: cómo se juega, con un intento de práctica. Se salta y se repite desde la pausa.

use bevy::prelude::*;

use super::{Match, Phase};
use crate::audio::{Sfx, sfx};
use crate::booth::Photos;
use crate::catalog::{Spec, Step};
use crate::geo::*;
use crate::input::KEYS;
use crate::motion::{Act, Controls, Move, Source};
use crate::network::{Button, PhoneView};
use crate::state::*;
use crate::ui::icons::Icon;
use crate::ui::scenery::SceneRoot;
use crate::ui::widgets::*;
use crate::ui::{Activate, UiAction, canvas, swap};

/// Último intento de práctica de cada uno.
#[derive(Resource, Default, Clone, PartialEq)]
struct Practice([Option<f32>; MAX_PLAYERS]);

#[derive(Component)]
struct Lesson;

pub fn plugin(app: &mut App) {
    app.init_resource::<Practice>().add_systems(Update, (practice, draw).chain().run_if(in_state(Screen::Match)));
}

/// «¡A jugar!» cierra el tutorial.
pub fn flow(mut events: MessageReader<Activate>, mut game: ResMut<Match>) {
    for Activate(a) in events.read() {
        if *a == UiAction::Begin && game.phase == Phase::Tutorial {
            game.enter(Phase::Center);
        }
    }
}

fn practice(mut commands: Commands, game: Res<Match>, mut events: MessageReader<Move>, mut practice: ResMut<Practice>) {
    if game.phase != Phase::Tutorial {
        events.clear();
        if practice.0.iter().any(Option::is_some) {
            *practice = default();
        }
        return;
    }
    for m in events.read() {
        let power = match m.act {
            Act::Swing(s) | Act::Throw(s) => s.power,
            Act::Stroke(_, p) | Act::Hop(p) => p,
            Act::Key(_) | Act::Grab | Act::Drop => continue,
        };
        practice.0[m.seat] = Some(power);
        sfx(&mut commands, Sfx::Good);
    }
}

/// El texto de un paso para la forma de jugar de alguien.
pub fn say(s: &Step, source: Source) -> &'static str {
    match source {
        Source::Sensors => s.sensors,
        Source::Touch => s.touch,
        Source::Keys => s.keys,
    }
}

fn draw(mut commands: Commands, game: Res<Match>, practice: Res<Practice>, session: Res<Session>, seats: Res<Seats>, controls: Res<Controls>, mut photos: Photos, old: Query<Entity, With<Lesson>>, mut last: Local<Option<(Practice, usize)>>) {
    if game.phase != Phase::Tutorial {
        *last = None;
        old.iter().for_each(|e| commands.entity(e).despawn());
        return;
    }
    let now = (practice.clone(), seats.online());
    if last.as_ref() == Some(&now) {
        return;
    }
    let same = last.replace(now).is_some();
    let spec = game.spec();
    let source = if seats.0[0].online() { controls.0[0].source.max_touch() } else { Source::Keys };
    let e = canvas(&mut commands, 12, |p| {
        window(p, 300.0, 70.0, 680.0, 560.0, |p| {
            topbar(p, &mut photos, 680.0, Icon::Sport(game.id.sport()), spec.title);
            for (k, s) in spec.lesson.iter().enumerate() {
                let y = 92.0 + 92.0 * k as f32;
                p.spawn((Node { border_radius: BorderRadius::MAX, ..centered(at(36.0, y + 8.0, 58.0, 58.0)) }, jelly(CORAL))).with_children(|p| stroked(p, &(k + 1).to_string(), Stroke::light(32.0, darken(CORAL, 0.4))));
                p.spawn(Node { align_items: AlignItems::Center, ..at(112.0, y, 530.0, 78.0) }).with_children(|p| paragraph(p, say(s, source), 24.0, INK, 530.0));
            }
            let tries: Vec<_> = (0..session.len()).filter_map(|i| practice.0[i].map(|v| (i, v))).collect();
            if tries.is_empty() {
                p.spawn(centered(at(30.0, 380.0, 614.0, 60.0))).with_children(|p| label(p, "Prueba el gesto ahora, sin prisa.", 24.0, hex(0x1b8f84)));
            }
            for (k, (i, v)) in tries.into_iter().take(4).enumerate() {
                let x = 36.0 + 156.0 * k as f32;
                p.spawn(at(x, 376.0, 146.0, 26.0)).with_children(|p| label(p, session.name(i), 20.0, darken(PLAYER_COLORS[i], 0.2)));
                meter(p, [x, 404.0, 140.0, 26.0], v.min(1.0), PLAYER_COLORS[i]);
            }
            btn("¡A jugar!", CORAL, UiAction::Begin, at(196.0, 452.0, 282.0, 78.0)).size(34.0).round().spawn(p);
        });
    });
    commands.entity(e).insert((Lesson, SceneRoot, DespawnOnExit(Screen::Match)));
    swap(&mut commands, old.iter(), e, same);
}

impl Source {
    /// Quien tiene un móvil juega, como poco, tocando la pantalla.
    fn max_touch(self) -> Source {
        if self == Source::Keys { Source::Touch } else { self }
    }
}

/// Qué ve cada móvil durante el tutorial.
pub fn phone(game: &Match, _i: usize, host: bool) -> PhoneView {
    let spec: &Spec = game.spec();
    PhoneView::Lesson {
        title: spec.title.into(),
        steps: spec.lesson.iter().map(|s| [s.sensors, s.touch]).collect(),
        gesture: spec.gesture,
        strap: spec.gesture.needs_strap(),
        buttons: if host { vec![Button::new("begin", "¡A jugar!", UiAction::Begin).style("grande")] } else { vec![] },
    }
}

/// Tecla de cada uno en el PC, para los textos.
pub fn key_name(i: usize) -> &'static str {
    KEYS[i].1
}
