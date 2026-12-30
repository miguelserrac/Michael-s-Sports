//! Wakeboard.

mod ai;
mod ride;
mod scene;
mod stage;
mod tow;

use bevy::prelude::*;

use crate::avatar::AvatarSpec;
use crate::booth::View;
use crate::catalog::*;
use crate::geo::hex;
use crate::kit::Kit;
use crate::motion::Gesture;
use crate::play;

pub static SPORT: SportDef = SportDef {
    sport: Sport::Wakeboard,
    slug: "wakeboard",
    title: "Wakeboard",
    text: "Cable, estela y piruetas en mitad de la bahía.",
    color: hex(0xff5f9e),
    activities: &[
        Spec {
            id: ActivityId::Wakeboard,
            slug: "wakeboard",
            title: "Saltos y trucos",
            text: "La lancha tira y tú cruzas la estela. Salta en la cresta, gira y cae recto para encadenar trucos.",
            minutes: "4-10",
            players: (1, 8),
            humans: 8,
            pace: Pace::Turns,
            options: Options::NONE,
            gesture: Gesture::Board,
            lesson: [
                Step {
                    sensors: "Inclina el móvil para cruzar la estela.",
                    touch: "Mueve el deslizador para cruzar la estela.",
                    keys: "Izquierda y derecha para cruzar la estela.",
                },
                Step {
                    sensors: "Tirón hacia arriba al llegar a la cresta: ¡a volar!",
                    touch: "Toca Saltar al llegar a la cresta.",
                    keys: "Arriba o tu tecla al llegar a la cresta.",
                },
                Step {
                    sensors: "Cae con la tabla recta para que valga el truco.",
                    touch: "Cae con la tabla recta para que valga el truco.",
                    keys: "Cae con la tabla recta para que valga el truco.",
                },
            ],
            mark: Mark { name: "Puntuación", unit: "puntos", digits: 0, lower: false },
            solo: [900.0, 2200.0, 4200.0],
            badges: [
                Badge { title: "Tres mil puntos", text: "Suma 3000 puntos en una pasada.", test: Test::Mark(3000.0) },
                Badge { title: "Nivel máximo", text: "Alcanza el nivel cinco de salto.", test: Test::Stat("level", 5.0) },
                Badge { title: "Diez aterrizajes", text: "Encadena diez caídas perfectas.", test: Test::Stat("combo", 10.0) },
                Badge { title: "Lunático", text: "Pasa 300 segundos en el aire en total.", test: Test::Total("air", 300.0) },
                Badge { title: "Espuma para todos", text: "Hay quien saluda al público desde el aire.", test: Test::Secret("wave", 1.0) },
            ],
            ready: true,
        },
    ],
    champion: Champion {
        name: "Leo Espuma",
        line: "«Si no salpicas, no cuenta.»",
        look: || AvatarSpec::guest("wakeboard", "Leo Espuma", 14),
    },
    plugin,
    venue,
    poster,
};

fn plugin(app: &mut App) {
    play::install(app, ActivityId::Wakeboard, stage::setup, stage::play);
}

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    scene::venue(kit, kids);
}

/// Maqueta para la foto de la tarjeta.
fn poster(kit: &mut Kit, _id: ActivityId, kids: &mut Vec<Entity>) -> View {
    scene::poster(kit, kids)
}
