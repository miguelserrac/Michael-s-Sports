//! Michael's Plus: deportes 3D en una isla para 1 a 8 jugadores, con el móvil como mando de
//! movimiento.
//! La arquitectura está descrita en `CLAUDE.md`.

// Las versiones finales de Windows no abren consola: el registro va a un archivo.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Los sistemas de Bevy piden cada recurso como parámetro y filtran consultas con tipos
// largos; y aquí el índice de jugador recorre varias listas a la vez.
#![allow(clippy::too_many_arguments, clippy::type_complexity, clippy::needless_range_loop)]

mod audio;
mod avatar;
mod booth;
mod catalog;
mod deck;
mod decor;
mod desktop;
mod gear;
mod geo;
mod input;
mod island;
mod kit;
mod motion;
mod music;
mod network;
mod play;
#[cfg(test)]
mod playtest;
mod podium;
mod progress;
mod props;
mod pulse;
#[cfg(test)]
mod shots;
mod sky;
mod sports;
mod state;
mod storage;
mod surface;
mod textures;
mod tour;
mod training;
mod ui;

use std::path::PathBuf;

use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::window::{PresentMode, WindowResolution};

use avatar::AvatarLibrary;
use state::*;

fn main() -> AppExit {
    // Hasta que se cierre el juego, ninguna otra copia.
    let Some(_only) = desktop::claim() else { return AppExit::Success };
    desktop::run(game)
}

fn game() -> AppExit {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(LogPlugin { custom_layer: desktop::file_log, ..default() })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Michael's Plus".into(),
                    name: Some("michaels-plus".into()),
                    resolution: WindowResolution::new(1280, 720),
                    present_mode: PresentMode::AutoVsync,
                    // Como se dejó la última vez, sin verla antes en pequeño.
                    mode: desktop::mode(storage::peek_settings(&storage::data_dir()).fullscreen),
                    ..default()
                }),
                ..default()
            })
            // Las fotos de las tarjetas se hacen una sola vez: no pueden salir a medias
            // porque aún se esté compilando un shader.
            .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() }),
    );
    log_panics();
    build(&mut app, Some(storage::data_dir()));
    app.run()
}

/// Monta el juego sobre los plugins de Bevy. Sin carpeta de datos no guarda nada.
fn build(app: &mut App, data: Option<PathBuf>) {
    app.add_plugins(surface::plugin);
    kit::install_assets(app);
    app.add_plugins(storage::StoragePlugin(data.clone()));
    let seats = Seats::new(app.world().resource::<AvatarLibrary>());
    app.insert_resource(seats)
        .init_resource::<Lobby>()
        .init_resource::<tour::Tour>()
        .init_resource::<Session>()
        .init_resource::<Modal>()
        .init_state::<Screen>()
        .add_plugins((
            input::InputPlugin,
            avatar::AvatarPlugin,
            gear::plugin,
            network::NetworkPlugin(data.as_ref().and_then(|_| network::private_dir())),
            booth::BoothPlugin,
            ui::UiPlugin,
            motion::plugin,
            (training::plugin, play::plugin, desktop::plugin),
            sports::plugin,
            island::plugin,
            podium::plugin,
            pulse::plugin,
            sky::plugin,
            audio::plugin,
            music::MusicPlugin(data.and_then(|_| storage::beside())),
        ));
}

/// Sin consola, un fallo solo se puede diagnosticar si queda en el archivo.
fn log_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        error!("Error fatal: {info}");
        previous(info);
    }));
}
