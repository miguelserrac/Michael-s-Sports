//! Piragüismo.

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
    sport: Sport::Canoe,
    slug: "piragua",
    title: "Piragüismo",
    text: "Río abajo, entre cañas, rápidos y patos.",
    color: hex(0x1e9bd8),
    activities: &[
        Spec {
            id: ActivityId::Canoe,
            slug: "piragua",
            title: "Piragüismo",
            text: "Baja entre puertas o echa una carrera hasta cuatro. Paladas alternas, buen ritmo y ojo a las rocas.",
            minutes: "3-6",
            players: (1, 4),
            humans: 4,
            pace: Pace::Together,
            options: Options { title: "Modo", list: &["Descenso con puertas", "Carrera"], default: 1 },
            gesture: Gesture::Canoe,
            lesson: [
                Step {
                    sensors: "Agarra el móvil como una pala, con las dos manos.",
                    touch: "Un botón a cada lado: son tus paladas.",
                    keys: "Izquierda y derecha son tus paladas.",
                },
                Step {
                    sensors: "Rema a un lado y al otro, hundiendo la pala.",
                    touch: "Alterna izquierda y derecha con ritmo.",
                    keys: "Alterna izquierda y derecha con ritmo.",
                },
                Step {
                    sensors: "Dos paladas seguidas del mismo lado te hacen girar.",
                    touch: "Dos seguidas del mismo lado te hacen girar.",
                    keys: "Dos seguidas del mismo lado te hacen girar.",
                },
            ],
            mark: Mark { name: "Tiempo", unit: "s", digits: 1, lower: true },
            solo: [115.0, 92.0, 79.0],
            badges: [
                Badge { title: "Como el agua", text: "Baja de 80 segundos.", test: Test::Mark(80.0) },
                Badge { title: "Sin un rasguño", text: "Termina sin tocar una sola roca.", test: Test::Stat("no_hits", 1.0) },
                Badge { title: "Metrónomo", text: "Da 40 paladas perfectas en una bajada.", test: Test::Stat("perfect", 40.0) },
                Badge { title: "Diez mil metros", text: "Rema diez kilómetros en total.", test: Test::Total("metres", 10000.0) },
                Badge { title: "Río revuelto", text: "Gana a Olalla Rápidos.", test: Test::Champion },
            ],
            ready: true,
        },
    ],
    champion: Champion {
        name: "Olalla Rápidos",
        line: "«El río no espera a nadie.»",
        look: || AvatarSpec::guest("piragua", "Olalla Rápidos", 1),
    },
    plugin,
    venue,
    poster,
};

fn plugin(app: &mut App) {
    play::install(app, ActivityId::Canoe, stage::setup, stage::play);
}

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    scene::venue(kit, kids);
}

/// Maqueta para la foto de la tarjeta.
fn poster(kit: &mut Kit, _id: ActivityId, kids: &mut Vec<Entity>) -> View {
    scene::poster(kit, kids)
}
