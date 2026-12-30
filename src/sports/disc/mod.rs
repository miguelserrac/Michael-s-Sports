//! Disco.

pub mod flight;
pub mod kiko;
pub mod links;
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
use crate::progress::Progress;
use crate::state::Session;
use crate::ui::scenery::CameraRig;

pub static SPORT: SportDef = SportDef {
    sport: Sport::Disc,
    slug: "disco",
    title: "Disco",
    text: "Discos al viento, y un perro con muchas ganas.",
    color: hex(0xffa62b),
    activities: &[
        Spec {
            id: ActivityId::DiscDog,
            slug: "disco-perro",
            title: "Con Kiko",
            text: "Lanza el disco hacia el globo de colores y Kiko correrá a cogerlo. Más centrado, más puntos.",
            minutes: "3-8",
            players: (1, 8),
            humans: 8,
            pace: Pace::Turns,
            options: Options::NONE,
            gesture: Gesture::Disc,
            lesson: [
                Step {
                    sensors: "Mantén el botón: tienes el disco en la mano.",
                    touch: "Pon el dedo en el disco.",
                    keys: "Pulsa sobre el disco o mantén tu tecla.",
                },
                Step {
                    sensors: "Gesto plano con el antebrazo, hacia la tele.",
                    touch: "Desliza hacia arriba.",
                    keys: "Arrastra hacia arriba, o suelta tu tecla.",
                },
                Step {
                    sensors: "Suelta el botón al final. Inclinar el móvil curva el vuelo.",
                    touch: "Curva el trazo para que el disco gire.",
                    keys: "Curva el trazo, o usa izquierda y derecha.",
                },
            ],
            mark: Mark { name: "Puntuación", unit: "puntos", digits: 0, lower: false },
            solo: [400.0, 700.0, 1000.0],
            badges: [
                Badge { title: "Buen chico", text: "Suma 800 puntos en una partida.", test: Test::Mark(800.0) },
                Badge { title: "Diez de diez", text: "Kiko coge los diez discos.", test: Test::Stat("catches", 10.0) },
                Badge { title: "En todo el centro", text: "Tres centros seguidos.", test: Test::Stat("centers_row", 3.0) },
                Badge { title: "Mejor amigo", text: "Haz que Kiko coja 200 discos.", test: Test::Total("catches", 200.0) },
                Badge { title: "Alto vuelo", text: "A Kiko le gusta saltar. Mucho.", test: Test::Secret("super_jump", 1.0) },
            ],
            ready: true,
        },
        Spec {
            id: ActivityId::DiscGolf,
            slug: "disco-golf",
            title: "Golf con disco",
            text: "El campo de golf, a disco: de la salida a la cesta en los menos lanzamientos posibles.",
            minutes: "8-30",
            players: (1, 8),
            humans: 8,
            pace: Pace::Turns,
            options: Options { title: "Hoyos", list: &["3 hoyos", "9 hoyos", "18 hoyos"], default: 0 },
            gesture: Gesture::Disc,
            lesson: [
                Step {
                    sensors: "Elige disco: rápido para lejos, lento para afinar.",
                    touch: "Elige disco: rápido para lejos, lento para afinar.",
                    keys: "Elige disco con 1, 2 y 3.",
                },
                Step {
                    sensors: "Mantén, gesto plano y suelta.",
                    touch: "Desliza hacia arriba.",
                    keys: "Arrastra hacia arriba, o suelta tu tecla.",
                },
                Step {
                    sensors: "Inclina el móvil para que se curve. ¡Ojo al viento!",
                    touch: "Curva el trazo para rodear los árboles.",
                    keys: "Curva el trazo para rodear los árboles.",
                },
            ],
            mark: Mark { name: "Tiros sobre el par", unit: "tiros", digits: 0, lower: true },
            solo: [4.0, 0.0, -4.0],
            badges: [
                Badge { title: "Suma y sigue bajando", text: "Acaba dos por debajo del par.", test: Test::Mark(-2.0) },
                Badge { title: "A la primera", text: "Encesta desde la salida.", test: Test::Stat("ace", 1.0) },
                Badge { title: "De lejos", text: "Encesta desde más de 30 metros.", test: Test::Stat("long_putt", 30.0) },
                Badge { title: "Trotamundos", text: "Vuela 20 kilómetros de disco en total.", test: Test::Total("metres", 20000.0) },
                Badge { title: "Doma del viento", text: "Gana a Teo Boomerang.", test: Test::Champion },
            ],
            ready: true,
        },
    ],
    champion: Champion {
        name: "Teo Boomerang",
        line: "«Kiko nunca falla. Yo, casi nunca.»",
        look: || AvatarSpec::guest("disco", "Teo Boomerang", 2),
    },
    plugin,
    venue,
    poster,
};

fn plugin(app: &mut App) {
    play::install(app, ActivityId::DiscDog, kiko::setup, kiko::play);
    app.add_systems(Update, kiko::names.run_if(in_state(crate::state::Screen::Match)));
    play::install(app, ActivityId::DiscGolf, setup_links, crate::sports::golf::round::play);
}

fn setup_links(mut kit: Kit, session: Res<Session>, game: Res<play::Match>, progress: Res<Progress>, mut rig: ResMut<CameraRig>) {
    crate::sports::golf::round::start(&mut kit, &session, &game, &progress, &mut rig, &links::DiscGolf, crate::sports::golf::first());
}

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    scene::venue(kit, kids);
}

/// Maqueta para la foto de la tarjeta.
fn poster(kit: &mut Kit, id: ActivityId, kids: &mut Vec<Entity>) -> View {
    if id == ActivityId::DiscGolf { scene::poster_golf(kit, kids) } else { scene::poster_kiko(kit, kids) }
}
