//! Botones de la esquina superior derecha: sonido siempre y, en partida, la pausa. Son solo para el ratón: ni las flechas ni Intro pasan por ellos.

use bevy::prelude::*;

use super::nav::{Focusable, Spring};
use super::widgets::*;
use super::{UiAction, canvas, swap};
use crate::audio::Volume;
use crate::geo::*;
use crate::music::Settings;
use crate::state::*;

#[derive(Component)]
pub struct Corner;

/// Lado de los botones redondos.
const SIDE: f32 = 46.0;

fn round_button(p: &mut Ui, x: f32, w: f32, color: Color, action: UiAction, body: impl FnOnce(&mut Ui)) {
    p.spawn((
        Node { border: UiRect::all(px(RIM)), border_radius: BorderRadius::all(px(15.0)), column_gap: px(5.0), ..centered(at(x, 14.0, w, SIDE)) },
        BackgroundColor(color),
        BorderColor::all(alpha(Color::WHITE, 0.7)),
        soft_shadow(0.45),
        Spring::default(),
        Outline::new(px(4.0), px(1.0), Color::NONE),
        Focusable::mouse(action),
        Interaction::None,
    ))
    .with_children(body);
}

fn bar(p: &mut Ui, h: f32, color: Color) {
    p.spawn((Node { width: px(6.0), height: px(h), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(color)));
}

pub fn draw(mut commands: Commands, screen: Res<State<Screen>>, settings: Res<Settings>, old: Query<Entity, With<Corner>>, mut last: Local<Option<(Screen, Volume)>>) {
    let now = (*screen.get(), settings.sound);
    if *last == Some(now) {
        return;
    }
    let same = last.is_some_and(|l| l.0 == now.0);
    *last = Some(now);
    let (screen, volume) = now;
    let e = canvas(&mut commands, 14, |p| {
        let mut x = 1264.0 - SIDE;
        if screen.in_game() {
            round_button(p, x, SIDE, alpha(NIGHT, 0.78), UiAction::Open(Overlay::Pause), |p| (0..2).for_each(|_| bar(p, 18.0, Color::WHITE)));
            x -= SIDE + 8.0;
        }
        // Barras de volumen: tres, dos o ninguna.
        let on = match volume {
            Volume::High => 3,
            Volume::Medium => 2,
            Volume::Mute => 0,
        };
        round_button(p, x, SIDE, if on > 0 { alpha(NIGHT, 0.78) } else { GREY }, UiAction::CycleVolume, |p| {
            for k in 0..3 {
                bar(p, 9.0 + 6.0 * k as f32, if k < on { Color::WHITE } else { alpha(Color::WHITE, 0.35) });
            }
            if on == 0 {
                p.spawn((Node { border_radius: BorderRadius::MAX, ..at(5.0, 17.0, 30.0, 5.0) }, BackgroundColor(hex(0xe0383f)), UiTransform::from_rotation(Rot2::radians(-0.8))));
            }
        });
    });
    commands.entity(e).insert(Corner);
    swap(&mut commands, old.iter(), e, same);
}
