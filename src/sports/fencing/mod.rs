//! Esgrima.

pub mod bout;
pub mod cuts;
pub mod rules;

use bevy::prelude::*;

use crate::avatar::AvatarSpec;
use crate::booth::View;
use crate::catalog::*;
use crate::geo::hex;
use crate::kit::Kit;
use crate::motion::Gesture;

pub static SPORT: SportDef = SportDef {
    sport: Sport::Fencing,
    slug: "esgrima",
    title: "Esgrima",
    text: "Espadas de espuma en una plataforma sobre el agua.",
    color: hex(0x18b8b0),
    activities: &[
        Spec {
            id: ActivityId::Duel,
            slug: "esgrima-duelo",
            title: "Duelo",
            text: "Al mejor de tres asaltos sobre una plataforma. Empuja a tu rival al agua sin quedarte sin aguante.",
            minutes: "3-6",
            players: (2, 2),
            humans: 2,
            pace: Pace::Together,
            options: Options::NONE,
            gesture: Gesture::Blade,
            lesson: [
                Step {
                    sensors: "La espada copia el móvil: muévelo como si fuera ella.",
                    touch: "Desliza para dar un tajo en esa dirección.",
                    keys: "Desliza el ratón, o flecha y tu tecla.",
                },
                Step {
                    sensors: "Mantén el botón para bloquear: pon la hoja cruzada al golpe.",
                    touch: "Mantén con dos dedos para bloquear y gira la guardia.",
                    keys: "Mantén tu tecla para bloquear.",
                },
                Step {
                    sensors: "Si te bloquean, pierdes el equilibrio un instante.",
                    touch: "Si te bloquean, pierdes el equilibrio un instante.",
                    keys: "Si te bloquean, pierdes el equilibrio un instante.",
                },
            ],
            mark: Mark { name: "Asaltos", unit: "asaltos", digits: 0, lower: false },
            solo: [0.0, 1.0, 2.0],
            badges: [
                Badge { title: "Al agua, patos", text: "Gana un asalto en menos de diez segundos.", test: Test::Stat("quick", 1.0) },
                Badge { title: "Ni un rasguño", text: "Gana el duelo sin recibir un solo golpe.", test: Test::Stat("untouched", 1.0) },
                Badge { title: "Muralla", text: "Bloquea ocho golpes seguidos.", test: Test::Stat("block_row", 8.0) },
                Badge { title: "Remojón general", text: "Tira al agua a 50 rivales.", test: Test::Total("splashes", 50.0) },
                Badge { title: "Punto y aparte", text: "Gana a Íñigo Estoque.", test: Test::Champion },
            ],
            ready: false,
        },
        Spec {
            id: ActivityId::Cuts,
            slug: "esgrima-cortes",
            title: "Cortes",
            text: "Aparecen frutas, troncos y pasteles con una flecha: córtalos en la dirección que marca, antes que tu rival.",
            minutes: "3-5",
            players: (2, 2),
            humans: 2,
            pace: Pace::Together,
            options: Options::NONE,
            gesture: Gesture::Blade,
            lesson: [
                Step {
                    sensors: "Fíjate en la línea que marca cada objeto.",
                    touch: "Fíjate en la línea que marca cada objeto.",
                    keys: "Fíjate en la línea que marca cada objeto.",
                },
                Step {
                    sensors: "Da un tajo con el móvil en esa dirección.",
                    touch: "Desliza el dedo en esa dirección.",
                    keys: "Desliza el ratón, o pulsa esa flecha.",
                },
                Step {
                    sensors: "Rápido, pero sin equivocarte: un corte malo te para.",
                    touch: "Rápido, pero sin equivocarte: un corte malo te para.",
                    keys: "Rápido, pero sin equivocarte: un corte malo te para.",
                },
            ],
            mark: Mark { name: "Puntuación", unit: "cortes", digits: 0, lower: false },
            solo: [8.0, 14.0, 20.0],
            badges: [
                Badge { title: "Macedonia", text: "Haz 18 cortes buenos en una partida.", test: Test::Mark(18.0) },
                Badge { title: "Corte limpio", text: "Acaba una partida sin un solo fallo.", test: Test::Stat("no_miss", 1.0) },
                Badge { title: "Rayo", text: "Corta en menos de tres décimas.", test: Test::Stat("lightning", 1.0) },
                Badge { title: "Mil rebanadas", text: "Corta 1000 cosas en total.", test: Test::Total("cuts", 1000.0) },
                Badge { title: "Tarta para todos", text: "Algo muy dulce y muy difícil de cortar.", test: Test::Secret("cake", 1.0) },
            ],
            ready: false,
        },
        Spec {
            id: ActivityId::Onslaught,
            slug: "esgrima-asalto",
            title: "Asalto",
            text: "Tú contra oleadas de rivales por el puente de las ruinas. Tres corazones y diez niveles.",
            minutes: "4-8",
            players: (1, 1),
            humans: 1,
            pace: Pace::Together,
            options: Options { title: "Recorrido", list: &["Puente", "Torre", "Templo"], default: 0 },
            gesture: Gesture::Blade,
            lesson: [
                Step {
                    sensors: "Avanzas solo: encárgate de los que se acercan.",
                    touch: "Avanzas solo: encárgate de los que se acercan.",
                    keys: "Avanzas solo: encárgate de los que se acercan.",
                },
                Step {
                    sensors: "Corta por donde no tengan la guardia.",
                    touch: "Desliza por donde no tengan la guardia.",
                    keys: "Desliza el ratón por donde no tengan la guardia.",
                },
                Step {
                    sensors: "Mantén el botón para bloquear los golpes.",
                    touch: "Mantén con dos dedos para bloquear.",
                    keys: "Mantén tu tecla para bloquear.",
                },
            ],
            mark: Mark { name: "Puntuación", unit: "rivales", digits: 0, lower: false },
            solo: [20.0, 45.0, 80.0],
            badges: [
                Badge { title: "Sesenta de una vez", text: "Tumba a 60 rivales en un asalto.", test: Test::Mark(60.0) },
                Badge { title: "Tres corazones", text: "Termina un recorrido sin perder vida.", test: Test::Stat("full_hearts", 1.0) },
                Badge { title: "En racha", text: "Tumba a 15 sin que te toquen.", test: Test::Stat("streak", 15.0) },
                Badge { title: "Quinientos", text: "Tumba a 500 rivales en total.", test: Test::Total("foes", 500.0) },
                Badge { title: "Pacifista", text: "Hay quien llega lejos sin atacar.", test: Test::Secret("peaceful", 1.0) },
            ],
            ready: false,
        },
    ],
    champion: Champion {
        name: "Íñigo Estoque",
        line: "«El agua está fría. Te lo digo por experiencia… ajena.»",
        look: || AvatarSpec::guest("esgrima", "Íñigo Estoque", 4),
    },
    plugin,
    venue,
    poster,
};

fn plugin(_app: &mut App) {}

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
fn venue(_kit: &mut Kit, _kids: &mut Vec<Entity>) {}

/// Maqueta para la foto de la tarjeta.
fn poster(kit: &mut Kit, _id: ActivityId, kids: &mut Vec<Entity>) -> View {
    crate::booth::plain_poster(kit, SPORT.color, kids)
}
