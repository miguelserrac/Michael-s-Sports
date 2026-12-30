//! Deportes de aire.

mod craft;
mod duel;
mod duel_stage;
mod flight;
mod jump;
mod jump_stage;
mod scene;
mod tour;
mod tour_stage;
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
    sport: Sport::Air,
    slug: "aire",
    title: "Deportes de aire",
    text: "Isla Brisa, desde arriba.",
    color: hex(0x5a8bff),
    activities: &[
        Spec {
            id: ActivityId::Skydive,
            slug: "aire-paracaidas",
            title: "Paracaidismo",
            text: "Salta sobre el volcán, haz fotos de grupo en plena caída y aterriza en la diana de la playa.",
            minutes: "2-3",
            players: (1, 4),
            humans: 4,
            pace: Pace::Together,
            options: Options::NONE,
            gesture: Gesture::FlyBody,
            lesson: [
                Step {
                    sensors: "Pon el móvil plano: tu cuerpo hace lo mismo.",
                    touch: "Usa la palanca para inclinarte.",
                    keys: "Las flechas inclinan tu cuerpo.",
                },
                Step {
                    sensors: "Inclina para moverte y agárrate a los demás para la foto.",
                    touch: "Acércate a los demás para la foto.",
                    keys: "Acércate a los demás para la foto.",
                },
                Step {
                    sensors: "Pulsa para abrir el paracaídas y planea hasta la diana.",
                    touch: "Toca para abrir el paracaídas.",
                    keys: "Tu tecla abre el paracaídas.",
                },
            ],
            mark: Mark { name: "Puntuación", unit: "puntos", digits: 0, lower: false },
            solo: [70.0, 110.0, 150.0],
            badges: [
                Badge { title: "Postal desde el cielo", text: "Suma 170 puntos en un salto.", test: Test::Mark(170.0) },
                Badge { title: "En el centro", text: "Aterriza en el mismo centro de la diana.", test: Test::Stat("bullseye", 1.0) },
                Badge { title: "Corro completo", text: "Haz una foto con cinco paracaidistas.", test: Test::Stat("group", 5.0) },
                Badge { title: "Cien kilómetros de caída", text: "Cae 100 kilómetros, sumando todos tus saltos.", test: Test::Total("metres", 100000.0) },
                Badge { title: "Hola, gaviota", text: "Alguien más vuela por aquí.", test: Test::Secret("gull", 1.0) },
            ],
            ready: false,
        },
        Spec {
            id: ActivityId::FreeFlight,
            slug: "aire-sobrevuelo",
            title: "Sobrevuelo libre",
            text: "Cinco minutos en avioneta para descubrir los 80 rincones de la isla. Algunos solo salen al atardecer o de noche.",
            minutes: "5",
            players: (1, 2),
            humans: 2,
            pace: Pace::Together,
            options: Options::NONE,
            gesture: Gesture::FlyPlane,
            lesson: [
                Step {
                    sensors: "El móvil es el avión: inclínalo y volará igual.",
                    touch: "La palanca es el timón.",
                    keys: "Las flechas son el timón.",
                },
                Step {
                    sensors: "Mantén el botón para acelerar.",
                    touch: "Mantén el botón para acelerar.",
                    keys: "Mantén tu tecla para acelerar.",
                },
                Step {
                    sensors: "Sigue la flecha y pasa cerca de los globos con interrogante.",
                    touch: "Sigue la flecha y pasa cerca de los globos con interrogante.",
                    keys: "Sigue la flecha y pasa cerca de los globos con interrogante.",
                },
            ],
            mark: Mark { name: "Rincones", unit: "rincones", digits: 0, lower: false },
            solo: [6.0, 14.0, 28.0],
            badges: [
                Badge { title: "Guía local", text: "Pasa por 25 rincones en un vuelo.", test: Test::Mark(25.0) },
                Badge { title: "Los ochenta", text: "Descubre toda Isla Brisa, a todas horas.", test: Test::Stat("all_sights", 80.0) },
                Badge { title: "Por el ojo de la aguja", text: "Pasa por debajo del gran puente.", test: Test::Stat("under_bridge", 1.0) },
                Badge { title: "Horas de vuelo", text: "Vuela durante una hora en total.", test: Test::Total("seconds", 3600.0) },
                Badge { title: "Dentro del volcán", text: "Está dormido… ¿verdad?", test: Test::Secret("crater", 1.0) },
            ],
            ready: false,
        },
        Spec {
            id: ActivityId::BalloonFight,
            slug: "aire-globos",
            title: "Combate de globos",
            text: "Dos a cuatro avionetas con globos atados a la cola. Pincha los de los demás y protege los tuyos.",
            minutes: "3-4",
            players: (2, 4),
            humans: 4,
            pace: Pace::Together,
            options: Options::NONE,
            gesture: Gesture::FlyPlane,
            lesson: [
                Step {
                    sensors: "El móvil es el avión: inclínalo para volar.",
                    touch: "La palanca es el timón.",
                    keys: "Las flechas son el timón.",
                },
                Step {
                    sensors: "Ponte detrás de otro avión y mantén Disparar.",
                    touch: "Ponte detrás de otro y mantén Disparar.",
                    keys: "Ponte detrás de otro y mantén tu tecla.",
                },
                Step {
                    sensors: "Cada globo pinchado es un punto. El dorado vale dos y te devuelve uno.",
                    touch: "Cada globo pinchado es un punto. El dorado vale dos y te devuelve uno.",
                    keys: "Cada globo pinchado es un punto. El dorado vale dos y te devuelve uno.",
                },
            ],
            mark: Mark { name: "Puntuación", unit: "puntos", digits: 0, lower: false },
            solo: [8.0, 18.0, 32.0],
            badges: [
                Badge { title: "Alfiler", text: "Pincha 20 globos en un combate.", test: Test::Stat("pops", 20.0) },
                Badge { title: "Cola intacta", text: "Acaba con todos tus globos.", test: Test::Stat("intact", 1.0) },
                Badge { title: "Tres de golpe", text: "Pincha tres globos en un segundo.", test: Test::Stat("triple", 1.0) },
                Badge { title: "Quinientos globos", text: "Pincha 500 globos en total.", test: Test::Total("pops", 500.0) },
                Badge { title: "As de la bahía", text: "Gana a Ícaro Nube.", test: Test::Champion },
            ],
            ready: false,
        },
    ],
    champion: Champion {
        name: "Ícaro Nube",
        line: "«Desde aquí arriba todo parece fácil.»",
        look: || AvatarSpec::guest("aire", "Ícaro Nube", 0),
    },
    plugin,
    venue,
    poster,
};

fn plugin(app: &mut App) {
    crate::play::install(app, ActivityId::Skydive, jump_stage::setup, jump_stage::play);
    crate::play::install(app, ActivityId::FreeFlight, tour_stage::setup, tour_stage::play);
    crate::play::install(app, ActivityId::BalloonFight, duel_stage::setup, duel_stage::play);
}

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    scene::venue(kit, kids);
}

/// Maqueta para la foto de la tarjeta.
fn poster(kit: &mut Kit, id: ActivityId, kids: &mut Vec<Entity>) -> View {
    match id {
        ActivityId::Skydive => scene::jump_poster(kit, kids),
        ActivityId::BalloonFight => scene::duel_poster(kit, kids),
        _ => scene::tour_poster(kit, kids),
    }
}
