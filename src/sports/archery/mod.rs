//! Tiro con arco.

mod ai;
mod course;
mod physics;
mod rules;

use bevy::prelude::*;

use crate::avatar::AvatarSpec;
use crate::booth::View;
use crate::catalog::*;
use crate::geo::hex;
use crate::kit::Kit;
use crate::motion::Gesture;

pub static SPORT: SportDef = SportDef {
    sport: Sport::Archery,
    slug: "arco",
    title: "Tiro con arco",
    text: "Dianas entre ruinas, viento del mar y buen pulso.",
    color: hex(0x9a6bff),
    activities: &[
        Spec {
            id: ActivityId::Archery,
            slug: "arco",
            title: "Recorrido de dianas",
            text: "Cuatro puestos y tres flechas en cada uno. Las dianas se alejan, se mueven y el viento cambia.",
            minutes: "5-10",
            players: (1, 8),
            humans: 8,
            pace: Pace::Turns,
            options: Options { title: "Distancia", list: &["Corta", "Media", "Larga"], default: 0 },
            gesture: Gesture::Bow,
            lesson: [
                Step {
                    sensors: "Apunta con el móvil: el punto de mira sigue tu mano.",
                    touch: "Arrastra para apuntar.",
                    keys: "Apunta con el ratón, o con las flechas.",
                },
                Step {
                    sensors: "Mantén pulsado para tensar la cuerda. Con calma tiembla menos.",
                    touch: "Sigue arrastrando para tensar.",
                    keys: "Mantén pulsado para tensar.",
                },
                Step {
                    sensors: "Mira el viento, compensa… y suelta.",
                    touch: "Mira el viento, compensa… y levanta el dedo.",
                    keys: "Mira el viento, compensa… y suelta.",
                },
            ],
            mark: Mark { name: "Puntuación", unit: "puntos", digits: 0, lower: false },
            solo: [60.0, 85.0, 112.0],
            badges: [
                Badge { title: "Pulso de piedra", text: "Suma 100 puntos en un recorrido.", test: Test::Mark(100.0) },
                Badge { title: "Doce de doce", text: "Clava las doce flechas en el centro.", test: Test::Stat("bulls", 12.0) },
                Badge { title: "Tres en raya", text: "Tres dieces seguidos.", test: Test::Stat("tens_row", 3.0) },
                Badge { title: "Carcaj sin fondo", text: "Lanza 300 flechas en total.", test: Test::Total("arrows", 300.0) },
                Badge { title: "Fruta madura", text: "No todo lo redondo es una diana.", test: Test::Secret("fruit", 1.0) },
            ],
            ready: false,
        },
    ],
    champion: Champion {
        name: "Nadia Flecha",
        line: "«El viento no es una excusa: es una pista.»",
        look: || AvatarSpec::guest("arco", "Nadia Flecha", 9),
    },
    plugin,
    venue,
    poster,
};

/// Cuánto se corrige la flecha de una persona hacia la perfecta.
fn aid(level: crate::state::Difficulty) -> f32 {
    level.pick(0.38, 0.16, 0.0)
}

fn plugin(_app: &mut App) {}

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
fn venue(_kit: &mut Kit, _kids: &mut Vec<Entity>) {}

/// Maqueta para la foto de la tarjeta.
fn poster(kit: &mut Kit, _id: ActivityId, kids: &mut Vec<Entity>) -> View {
    crate::booth::plain_poster(kit, SPORT.color, kids)
}
