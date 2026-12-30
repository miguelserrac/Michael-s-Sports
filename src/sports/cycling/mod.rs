//! Ciclismo.

mod ai;
mod course;
mod physics;
mod run;
mod scene;
mod stage;
#[cfg(test)]
mod trial;

use bevy::prelude::*;

use crate::avatar::AvatarSpec;
use crate::booth::View;
use crate::catalog::*;
use crate::geo::hex;
use crate::kit::Kit;
use crate::motion::Gesture;

pub static SPORT: SportDef = SportDef {
    sport: Sport::Cycling,
    slug: "ciclismo",
    title: "Ciclismo",
    text: "La vuelta a la isla por la carretera de la costa.",
    color: hex(0xf2b705),
    activities: &[
        Spec {
            id: ActivityId::Cycling,
            slug: "ciclismo",
            title: "Ciclismo",
            text: "Una persona contra el pelotón, o versus de dos a cuatro. Pedalea con ritmo, chupa rueda y guarda aguante para el esprint.",
            minutes: "2-5",
            players: (1, 4),
            humans: 4,
            pace: Pace::Together,
            options: Options { title: "Etapa", list: &["Puente", "Costa", "Vuelta a la isla"], default: 0 },
            gesture: Gesture::Pedal,
            lesson: [
                Step {
                    sensors: "Sujeta el móvil con las dos manos y balancéalo a los lados.",
                    touch: "Toca izquierda y derecha, alternando.",
                    keys: "Alterna izquierda y derecha.",
                },
                Step {
                    sensors: "A buen ritmo corres más. Demasiado deprisa, te cansas.",
                    touch: "A buen ritmo corres más. Demasiado deprisa, te cansas.",
                    keys: "A buen ritmo corres más. Demasiado deprisa, te cansas.",
                },
                Step {
                    sensors: "Inclina para girar. Detrás de otro y con los botellines, descansas.",
                    touch: "Gira con la barra de abajo. Detrás de otro y con los botellines, descansas.",
                    keys: "Mantén una flecha para girar. Detrás de otro y con los botellines, descansas.",
                },
            ],
            mark: Mark { name: "Velocidad media", unit: "km/h", digits: 1, lower: false },
            solo: [37.0, 41.0, 45.0],
            badges: [
                Badge { title: "Maillot de la isla", text: "Baja de 1:47 en la etapa del Puente.", test: Test::Stat("bridge_fast", 1.0) },
                Badge { title: "Pelotón entero", text: "Adelanta a doce ciclistas en una etapa.", test: Test::Stat("overtakes", 12.0) },
                Badge { title: "Con lo justo", text: "Llega a meta sin vaciarte ni una vez.", test: Test::Stat("never_empty", 1.0) },
                Badge { title: "Cien kilómetros", text: "Pedalea 100 kilómetros en total.", test: Test::Total("metres", 100000.0) },
                Badge { title: "Puerto coronado", text: "Gana a Paz Puerto.", test: Test::Champion },
            ],
            ready: true,
        },
    ],
    champion: Champion {
        name: "Paz Puerto",
        line: "«En la última curva, siempre queda un poco más.»",
        look: || AvatarSpec::guest("ciclismo", "Paz Puerto", 9),
    },
    plugin,
    venue,
    poster,
};

/// Segundos por debajo de los que la etapa del Puente da insignia.
pub const FAST: f32 = 107.0;

fn plugin(app: &mut App) {
    crate::play::install(app, ActivityId::Cycling, stage::setup, stage::play);
}

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    scene::venue(kit, kids);
}

/// Maqueta para la foto de la tarjeta.
fn poster(kit: &mut Kit, _id: ActivityId, kids: &mut Vec<Entity>) -> View {
    scene::poster(kit, kids)
}
