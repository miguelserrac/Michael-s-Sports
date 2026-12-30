//! Estudio de avatares en el PC: estado del editor y escritura del nombre.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;

use crate::avatar::AvatarSpec;
use crate::avatar::spec::{NAME_MAX, clean_name};
use crate::input::Typing;
use crate::state::Screen;

#[derive(Resource, Clone, Debug, Default)]
pub struct Studio {
    pub draft: AvatarSpec,
    /// Asiento para el que se está creando, si se vino desde la sala.
    pub seat: Option<usize>,
    /// Se ha abierto desde Opciones: ahí se vuelve.
    pub from_options: bool,
    /// Se está escribiendo el nombre.
    pub naming: bool,
    pub message: &'static str,
}

pub fn typing(
    mut events: MessageReader<KeyboardInput>,
    screen: Res<State<Screen>>,
    mut studio: ResMut<Studio>,
    mut typing: ResMut<Typing>,
) {
    let active = studio.naming && *screen.get() == Screen::Studio;
    // `typing` se apaga un fotograma después: la tecla que confirma no debe navegar.
    if typing.0 != active {
        typing.0 = active;
    }
    if !active {
        events.clear();
        return;
    }
    for e in events.read().filter(|e| e.state == ButtonState::Pressed) {
        match &e.logical_key {
            Key::Enter | Key::Escape => studio.naming = false,
            Key::Backspace => {
                studio.draft.name.pop();
            }
            _ => {
                let Some(text) = &e.text else { continue };
                // Se conserva el espacio final mientras se escribe.
                let mut name = studio.draft.name.clone();
                if text.as_str() == " " {
                    name.push(' ');
                } else {
                    name.push_str(&clean_name(text));
                }
                if name.chars().count() <= NAME_MAX {
                    studio.draft.name = name;
                }
            }
        }
    }
}
