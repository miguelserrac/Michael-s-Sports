//! Tenis.

use bevy::prelude::*;

use crate::avatar::AvatarSpec;
use crate::booth::View;
use crate::catalog::*;
use crate::geo::hex;
use crate::kit::Kit;
use crate::motion::Gesture;

pub static SPORT: SportDef = SportDef {
    sport: Sport::Tennis,
    slug: "tenis",
    title: "Tenis",
    text: "Dobles en la pista central, frente al mar.",
    color: hex(0x35c46a),
    activities: &[
        Spec {
            id: ActivityId::Tennis,
            slug: "tenis",
            title: "Tenis de dobles",
            text: "Partido de dobles a uno, tres o cinco juegos. El juego mueve a tu tenista: tú pones el golpe y el momento.",
            minutes: "5-20",
            players: (4, 4),
            humans: 4,
            pace: Pace::Together,
            options: Options { title: "Duración", list: &["1 juego", "3 juegos", "5 juegos"], default: 1 },
            gesture: Gesture::Racket,
            lesson: [
                Step {
                    sensors: "Agarra el móvil como una raqueta. Tu tenista corre solo.",
                    touch: "Tu tenista corre solo: tú golpeas.",
                    keys: "Tu tenista corre solo: tú golpeas.",
                },
                Step {
                    sensors: "Da un golpe con el brazo cuando la bola llegue a ti.",
                    touch: "Desliza el dedo cuando la bola llegue a ti.",
                    keys: "Pulsa tu tecla (o desliza el ratón) cuando llegue la bola.",
                },
                Step {
                    sensors: "Si golpeas pronto va cruzada a un lado; si golpeas tarde, al otro.",
                    touch: "Pronto va a un lado y tarde al otro.",
                    keys: "Pronto va a un lado y tarde al otro.",
                },
            ],
            mark: Mark { name: "Diferencia", unit: "juegos", digits: 0, lower: false },
            solo: [0.0, 1.0, 3.0],
            badges: [
                Badge { title: "Juego en blanco", text: "Gana un juego sin que puntúen.", test: Test::Stat("love_games", 1.0) },
                Badge { title: "Partido redondo", text: "Gana el partido sin perder ni un juego.", test: Test::Stat("clean_sheet", 1.0) },
                Badge { title: "Saque directo", text: "Haz tres saques directos en un partido.", test: Test::Stat("aces", 3.0) },
                Badge { title: "Peloteo eterno", text: "Golpea 500 bolas entre todos tus partidos.", test: Test::Total("hits", 500.0) },
                Badge { title: "Contra las cuerdas", text: "Gana a Bruno Revés.", test: Test::Champion },
            ],
            ready: false,
        },
    ],
    champion: Champion {
        name: "Bruno Revés",
        line: "«He devuelto olas más difíciles que tu saque.»",
        look: || AvatarSpec::guest("tenis", "Bruno Revés", 12),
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
