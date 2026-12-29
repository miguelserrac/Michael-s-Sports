//! Resultados: podio, tabla, lo ganado y qué hacer después.

use bevy::prelude::*;

use super::{Match, Phase, ranking};
use crate::audio::{Sfx, sfx};
use crate::booth::Photos;
use crate::kit::Kit;
use crate::network::{Button, PhoneView};
use crate::podium;
use crate::progress::{Progress, Records, settle};
use crate::state::*;
use crate::ui::scenery::{CameraRig, SceneRoot};
use crate::ui::widgets::*;
use crate::ui::{UiAction, canvas};

/// Lo que se deja ver el final de la jugada antes de la tabla.
const HOLD: f32 = 1.2;

#[derive(Component)]
pub struct Board;

pub fn plugin(_app: &mut App) {}

pub fn flow(
    mut kit: Kit,
    mut game: ResMut<Match>,
    session: Res<Session>,
    lobby: Res<Lobby>,
    mut progress: ResMut<Progress>,
    mut records: ResMut<Records>,
    mut rig: ResMut<CameraRig>,
    mut photos: Photos,
    scene: Query<Entity, With<SceneRoot>>,
    old: Query<Entity, With<Board>>,
) {
    if game.phase != Phase::Results {
        return;
    }
    if !game.settled {
        game.settled = true;
        game.gains = settle(&game, &session, &lobby, &mut progress, &mut records);
        sfx(&mut kit.commands, Sfx::Fanfare);
    }
    if game.t >= HOLD && old.is_empty() {
        let order = ranking(&game.reports);
        scene.iter().for_each(|e| kit.commands.entity(e).despawn());
        let root = super::fx::scene_root(&mut kit);
        // La gala es una escena cerrada: la isla se aparta y vuelve en la próxima.
        kit.commands.queue(crate::island::hide);
        let winners = game.reports.iter().filter(|r| r.place == 1).count();
        podium::spawn(&mut kit, root, &session, &order, winners, &mut rig);
        let rows: Vec<podium::Row> = order
            .iter()
            .map(|&i| podium::Row {
                player: i,
                place: game.reports[i].place,
                detail: game.reports[i].detail.clone(),
                extra: game.gains.iter().filter(|g| g.player == i).map(|g| g.short()).collect::<Vec<_>>().join(" · "),
            })
            .collect();
        let e = canvas(&mut kit.commands, 12, |p| {
            podium::table(p, game.spec().title, &rows, &session, &mut photos);
            btn("Revancha", CORAL, UiAction::Again, at(724.0, 628.0, 250.0, 70.0)).size(29.0).round().spawn(p);
            btn("Otro deporte", SKY, UiAction::ExitToMenu, at(990.0, 628.0, 250.0, 70.0)).size(29.0).round().spawn(p);
        });
        kit.commands.entity(e).insert((Board, DespawnOnExit(Screen::Match)));
    }
}

/// Qué ve cada móvil en los resultados.
pub fn phone(game: &Match, i: usize, host: bool) -> PhoneView {
    let r = game.reports.get(i).cloned().unwrap_or_default();
    let gains = game.gains.iter().filter(|g| g.player == i).flat_map(|g| g.long()).collect();
    PhoneView::Result {
        title: if r.place == 1 { "¡Victoria!".into() } else { format!("{}º puesto", r.place) },
        place: r.place,
        text: r.detail,
        gains,
        buttons: if host { vec![Button::new("again", "Revancha", UiAction::Again).style("grande"), Button::new("exit", "Otro deporte", UiAction::ExitToMenu).style("azul")] } else { vec![] },
    }
}
