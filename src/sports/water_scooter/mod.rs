//! Moto de agua.

mod ai;
mod course;
mod physics;
mod run;
mod scene;
mod stage;

use bevy::prelude::*;

use crate::avatar::AvatarSpec;
use crate::booth::View;
use crate::catalog::*;
use crate::geo::hex;
use crate::kit::Kit;
use crate::motion::Gesture;
use crate::play;

pub static SPORT: SportDef = SportDef {
    sport: Sport::WaterScooter,
    slug: "moto-agua",
    title: "Moto de agua",
    text: "Gas a fondo entre las boyas de la bahía.",
    color: hex(0x14bdb5),
    activities: &[
        Spec {
            id: ActivityId::WaterScooter,
            slug: "moto-agua",
            title: "Moto de agua",
            text: "Eslalon entre boyas o carrera hasta cuatro. Salta las rampas y guarda el turbo para la recta.",
            minutes: "3-6",
            players: (1, 4),
            humans: 4,
            pace: Pace::Together,
            options: Options { title: "Modo", list: &["Eslalon del muelle", "Eslalon del puente", "Carrera"], default: 0 },
            gesture: Gesture::Handlebar,
            lesson: [
                Step {
                    sensors: "Pon el móvil en horizontal, como un manillar.",
                    touch: "Usa el volante de la pantalla.",
                    keys: "Izquierda y derecha para girar.",
                },
                Step {
                    sensors: "Mantén el botón para dar gas.",
                    touch: "Mantén el botón de gas.",
                    keys: "Mantén tu tecla para dar gas.",
                },
                Step {
                    sensors: "La boya roja, por la derecha; la amarilla, por la izquierda. Sigue la flecha.",
                    touch: "Boya roja, por la derecha; amarilla, por la izquierda.",
                    keys: "Boya roja, por la derecha; amarilla, por la izquierda.",
                },
            ],
            mark: Mark { name: "Tiempo", unit: "s", digits: 1, lower: true },
            solo: [105.0, 85.0, 68.0],
            badges: [
                Badge { title: "A toda mecha", text: "Baja de 75 segundos.", test: Test::Mark(75.0) },
                Badge { title: "Ni una boya", text: "Termina sin saltarte ninguna boya.", test: Test::Stat("clean", 1.0) },
                Badge { title: "Olas amigas", text: "Da diez saltos en una carrera.", test: Test::Stat("jumps", 10.0) },
                Badge { title: "Mar de fondo", text: "Recorre 20 kilómetros en total.", test: Test::Total("metres", 20000.0) },
                Badge { title: "Sal en la cara", text: "Gana a Vera Salitre.", test: Test::Champion },
            ],
            ready: true,
        },
    ],
    champion: Champion {
        name: "Vera Salitre",
        line: "«Conozco estas boyas por su nombre.»",
        look: || AvatarSpec::guest("moto-agua", "Vera Salitre", 7),
    },
    plugin,
    venue,
    poster,
};

fn plugin(app: &mut App) {
    play::install(app, ActivityId::WaterScooter, stage::setup, stage::play);
    app.add_systems(Update, scene::sway);
}

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    scene::venue(kit, kids);
}

/// Maqueta para la foto de la tarjeta.
fn poster(kit: &mut Kit, _id: ActivityId, kids: &mut Vec<Entity>) -> View {
    scene::poster(kit, kids)
}
