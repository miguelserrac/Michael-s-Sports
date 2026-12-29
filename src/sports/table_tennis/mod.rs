//! Tenis de mesa.

use bevy::prelude::*;

use crate::avatar::AvatarSpec;
use crate::booth::View;
use crate::catalog::*;
use crate::geo::hex;
use crate::kit::Kit;
use crate::motion::Gesture;

pub static SPORT: SportDef = SportDef {
    sport: Sport::TableTennis,
    slug: "tenis-mesa",
    title: "Tenis de mesa",
    text: "Mesa junto al paseo marítimo y reflejos de gato.",
    color: hex(0x2f8fe8),
    activities: &[
        Spec {
            id: ActivityId::PingPong,
            slug: "mesa-partido",
            title: "Partido",
            text: "Duelo a 6, 11 o 21 puntos. Golpes cortos, efecto con la muñeca y mucha colocación.",
            minutes: "4-10",
            players: (2, 2),
            humans: 2,
            pace: Pace::Together,
            options: Options { title: "Puntos", list: &["A 6", "A 11", "A 21"], default: 1 },
            gesture: Gesture::Paddle,
            lesson: [
                Step {
                    sensors: "Mueve el móvil como una pala, con golpes cortos.",
                    touch: "Toca hacia donde quieras mandar la bola.",
                    keys: "Mueve el ratón y pulsa, o usa tu tecla.",
                },
                Step {
                    sensors: "Golpea justo cuando la bola suba de la mesa.",
                    touch: "Desliza justo cuando la bola suba.",
                    keys: "Golpea justo cuando la bola suba.",
                },
                Step {
                    sensors: "Gira la muñeca al golpear para dar efecto.",
                    touch: "Curva el trazo para dar efecto.",
                    keys: "Curva el trazo para dar efecto.",
                },
            ],
            mark: Mark { name: "Diferencia", unit: "puntos", digits: 0, lower: false },
            solo: [0.0, 5.0, 9.0],
            badges: [
                Badge { title: "Paliza", text: "Gana por nueve puntos o más.", test: Test::Mark(9.0) },
                Badge { title: "En blanco", text: "Gana sin que te hagan ni un punto.", test: Test::Stat("shutout", 1.0) },
                Badge { title: "Peloteo de vértigo", text: "Aguanta un peloteo de 25 golpes.", test: Test::Stat("rally", 25.0) },
                Badge { title: "Efecto mariposa", text: "Da 200 golpes con efecto.", test: Test::Total("spins", 200.0) },
                Badge { title: "Más rápido que Mei", text: "Gana a Mei Topspín.", test: Test::Champion },
            ],
            ready: false,
        },
        Spec {
            id: ActivityId::Returns,
            slug: "mesa-reto",
            title: "Reto de devoluciones",
            text: "Una máquina lanza bolas cada vez más rápido. Devuélvelas todas y no rompas la racha.",
            minutes: "2-4",
            players: (1, 2),
            humans: 2,
            pace: Pace::Together,
            options: Options::NONE,
            gesture: Gesture::Paddle,
            lesson: [
                Step {
                    sensors: "La máquina lanza: tú devuelves con golpes cortos.",
                    touch: "La máquina lanza: tú devuelves con un toque.",
                    keys: "La máquina lanza: tú devuelves con tu tecla.",
                },
                Step {
                    sensors: "Espera a que bote en tu lado y golpea.",
                    touch: "Espera a que bote en tu lado y desliza.",
                    keys: "Espera a que bote en tu lado y pulsa.",
                },
                Step {
                    sensors: "Cada diez seguidas, los puntos valen más.",
                    touch: "Cada diez seguidas, los puntos valen más.",
                    keys: "Cada diez seguidas, los puntos valen más.",
                },
            ],
            mark: Mark { name: "Puntuación", unit: "bolas", digits: 0, lower: false },
            solo: [20.0, 45.0, 99.0],
            badges: [
                Badge { title: "Cincuenta", text: "Devuelve 50 bolas en un reto.", test: Test::Mark(50.0) },
                Badge { title: "Noventa y nueve", text: "Devuelve 99 bolas en un reto.", test: Test::Mark(99.0) },
                Badge { title: "Racha de hierro", text: "Encadena 30 devoluciones.", test: Test::Stat("streak", 30.0) },
                Badge { title: "Máquina contra máquina", text: "Devuelve 1000 bolas en total.", test: Test::Total("returned", 1000.0) },
                Badge { title: "Lata de refresco", text: "Hay blancos que no salen en las instrucciones.", test: Test::Secret("can", 1.0) },
            ],
            ready: false,
        },
    ],
    champion: Champion {
        name: "Mei Topspín",
        line: "«Parpadea y te lo pierdes.»",
        look: || AvatarSpec::guest("tenis-mesa", "Mei Topspín", 5),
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
