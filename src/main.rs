//! Michael's Plus: deportes 3D en una isla para 1 a 8 jugadores, con el móvil como mando de
//! movimiento.
//! La arquitectura está descrita en `CLAUDE.md`.

// Las versiones finales de Windows no abren consola: el registro va a un archivo.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Los sistemas de Bevy piden cada recurso como parámetro y filtran consultas con tipos
// largos; y aquí el índice de jugador recorre varias listas a la vez.
#![allow(clippy::too_many_arguments, clippy::type_complexity, clippy::needless_range_loop)]

// Mientras se construyen los deportes hay piezas del marco que aún no usa nadie.
#![allow(dead_code, unused_imports)]

mod audio;
mod avatar;
mod booth;
mod catalog;
mod deck;
mod decor;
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
mod training;
mod ui;

use std::fs::File;
use std::path::PathBuf;
use std::sync::Mutex;

use bevy::log::tracing_subscriber::{self, Layer};
use bevy::log::{BoxedLayer, LogPlugin};
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::window::{MonitorSelection, PresentMode, WindowMode, WindowResolution};

use avatar::AvatarLibrary;
use state::*;

const LOG_FILE: &str = "michaels-plus.log";

/// Copia del registro en `michaels-plus.log`, junto al ejecutable.
fn file_log(_: &mut App) -> Option<BoxedLayer> {
    let file = File::create(storage::data_dir().join(LOG_FILE)).ok()?;
    Some(tracing_subscriber::fmt::layer().with_ansi(false).with_writer(Mutex::new(file)).boxed())
}

fn main() {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(LogPlugin { custom_layer: file_log, ..default() })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Michael's Plus".into(),
                    name: Some("michaels-plus".into()),
                    resolution: WindowResolution::new(1280, 720),
                    present_mode: PresentMode::AutoVsync,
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
    app.run();
}

/// Monta el juego sobre los plugins de Bevy. Sin carpeta de datos no guarda nada.
fn build(app: &mut App, data: Option<PathBuf>) {
    app.add_plugins(surface::plugin);
    kit::install_assets(app);
    app.add_plugins(storage::StoragePlugin(data.clone()));
    let seats = Seats::new(app.world().resource::<AvatarLibrary>());
    app.insert_resource(seats)
        .init_resource::<Lobby>()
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
            (training::plugin, play::plugin),
            sports::plugin,
            island::plugin,
            podium::plugin,
            pulse::plugin,
            sky::plugin,
            audio::plugin,
            music::MusicPlugin(data.and_then(|_| storage::beside())),
        ))
        .add_systems(Update, fullscreen);
}

/// Sin consola, un fallo solo se puede diagnosticar si queda en el archivo.
fn log_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        error!("Error fatal: {info}");
        previous(info);
    }));
}

fn fullscreen(keys: Res<ButtonInput<KeyCode>>, mut window: Single<&mut Window>) {
    if keys.just_pressed(KeyCode::F11) {
        window.mode = match window.mode {
            WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            _ => WindowMode::Windowed,
        };
    }
}
