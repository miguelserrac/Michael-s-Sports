//! Béisbol.
//!
//! Para los retos del entrenamiento basta con: `ai::pitch` o `flight::deliver` (la bola que viene o
//! la que se lanza, con su `target` en la zona), `flight::contact` y `flight::fly` (el golpe y su
//! vuelo: `landing()` y `gone` si sale del campo), `scene::pieces` con sus `Prop` (bola, zona y
//! aros), y las cámaras `game::at_bat` y `game::on_mound`.

pub mod ai;
pub mod cage;
mod drills;
pub mod field;
pub mod flight;
pub mod game;
pub mod rules;
pub mod scene;
#[cfg(test)]
mod trial;

use bevy::prelude::*;

use crate::avatar::AvatarSpec;
use crate::booth::View;
use crate::catalog::*;
use crate::geo::hex;
use crate::kit::Kit;
use crate::motion::Gesture;
use crate::play;
use crate::training::Drill;

pub static SPORT: SportDef = SportDef {
    sport: Sport::Baseball,
    slug: "beisbol",
    title: "Béisbol",
    text: "Tres entradas bajo el sol, con la grada llena.",
    color: hex(0xe8485f),
    activities: &[
        Spec {
            id: ActivityId::Baseball,
            slug: "beisbol",
            title: "Béisbol",
            text: "Tres entradas por equipos: batea a tiempo y engaña a quien te batee. Tu equipo corre y defiende solo.",
            minutes: "6-9",
            players: (2, 4),
            humans: 4,
            pace: Pace::Together,
            options: Options::NONE,
            gesture: Gesture::Bat,
            lesson: [
                Step {
                    sensors: "Al bate: agarra el móvil con las dos manos, junto al hombro.",
                    touch: "Al bate: espera la bola.",
                    keys: "Al bate: espera la bola.",
                },
                Step {
                    sensors: "Batea cuando la bola llegue al plato. Pronto y tarde van a los lados.",
                    touch: "Desliza cuando la bola llegue al plato.",
                    keys: "Pulsa tu tecla cuando la bola llegue al plato.",
                },
                Step {
                    sensors: "Al lanzar: elige la bola con los botones y haz el gesto.",
                    touch: "Al lanzar: elige la bola y desliza.",
                    keys: "Al lanzar: elige con 1 a 4 y pulsa tu tecla.",
                },
            ],
            mark: Mark { name: "Diferencia", unit: "carreras", digits: 0, lower: false },
            solo: [0.0, 2.0, 6.0],
            badges: [
                Badge { title: "Goleada en el diamante", text: "Gana por seis carreras.", test: Test::Mark(6.0) },
                Badge { title: "Portería cerrada", text: "Gana sin que anoten.", test: Test::Stat("shutout", 1.0) },
                Badge { title: "Tres de un golpe", text: "Haz un jonrón de tres carreras o más.", test: Test::Stat("big_homer", 1.0) },
                Badge { title: "Cien batazos", text: "Conecta 100 batazos en total.", test: Test::Total("hits", 100.0) },
                Badge { title: "Adiós, Roque", text: "Gana al equipo de Roque Jonrón.", test: Test::Champion },
            ],
            ready: true,
        },
    ],
    champion: Champion {
        name: "Roque Jonrón",
        line: "«Dile adiós a la bola.»",
        look: || AvatarSpec::guest("beisbol", "Roque Jonrón", 8),
    },
    plugin,
    venue,
    poster,
};

fn plugin(app: &mut App) {
    play::install(app, ActivityId::Baseball, game::setup, game::play);
    for d in [Drill::HomeRuns, Drill::PitchControl, Drill::BatContact] {
        play::install_drill(app, d, drills::setup, drills::play);
    }
}

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    scene::venue(kit, kids);
}

/// Maqueta para la foto de la tarjeta.
fn poster(kit: &mut Kit, _id: ActivityId, kids: &mut Vec<Entity>) -> View {
    scene::poster(kit, kids)
}
