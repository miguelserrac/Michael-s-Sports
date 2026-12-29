//! Deportes de aire.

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
            text: "Salta sobre el volcán, forma figuras con los demás paracaidistas y aterriza en la diana de la playa.",
            minutes: "4-6",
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
                    sensors: "Abre el paracaídas a tiempo y planea hasta la diana.",
                    touch: "Toca para abrir el paracaídas.",
                    keys: "Tu tecla abre el paracaídas.",
                },
            ],
            mark: Mark { name: "Puntuación", unit: "puntos", digits: 0, lower: false },
            solo: [70.0, 120.0, 200.0],
            badges: [
                Badge { title: "Postal desde el cielo", text: "Suma 180 puntos en un salto.", test: Test::Mark(180.0) },
                Badge { title: "En el centro", text: "Aterriza en el mismo centro de la diana.", test: Test::Stat("bullseye", 1.0) },
                Badge { title: "Corro completo", text: "Haz una foto con cinco paracaidistas.", test: Test::Stat("group", 5.0) },
                Badge { title: "Mil metros, mil veces", text: "Cae 100 kilómetros en total.", test: Test::Total("metres", 100000.0) },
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
                    sensors: "Pasa cerca de los globos con letra para descubrir sitios.",
                    touch: "Pasa cerca de los globos con letra.",
                    keys: "Pasa cerca de los globos con letra.",
                },
            ],
            mark: Mark { name: "Descubiertos", unit: "sitios", digits: 0, lower: false },
            solo: [6.0, 14.0, 28.0],
            badges: [
                Badge { title: "Guía local", text: "Descubre 25 sitios en un vuelo.", test: Test::Mark(25.0) },
                Badge { title: "Los ochenta", text: "Descubre toda Isla Brisa.", test: Test::Stat("all_sights", 80.0) },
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
            minutes: "3-5",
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
                    sensors: "Ponte detrás de otro avión y pulsa para disparar.",
                    touch: "Ponte detrás de otro y toca Disparar.",
                    keys: "Ponte detrás de otro y pulsa tu tecla.",
                },
                Step {
                    sensors: "Cada globo que pinches es un punto. Coge estrellas para rearmarte.",
                    touch: "Cada globo que pinches es un punto.",
                    keys: "Cada globo que pinches es un punto.",
                },
            ],
            mark: Mark { name: "Puntuación", unit: "globos", digits: 0, lower: false },
            solo: [6.0, 14.0, 24.0],
            badges: [
                Badge { title: "Alfiler", text: "Pincha 20 globos en un combate.", test: Test::Mark(20.0) },
                Badge { title: "Cola intacta", text: "Acaba con todos tus globos.", test: Test::Stat("intact", 1.0) },
                Badge { title: "Tres de golpe", text: "Pincha tres globos en dos segundos.", test: Test::Stat("triple", 1.0) },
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

fn plugin(_app: &mut App) {}

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
fn venue(_kit: &mut Kit, _kids: &mut Vec<Entity>) {}

/// Maqueta para la foto de la tarjeta.
fn poster(kit: &mut Kit, _id: ActivityId, kids: &mut Vec<Entity>) -> View {
    crate::booth::plain_poster(kit, SPORT.color, kids)
}
