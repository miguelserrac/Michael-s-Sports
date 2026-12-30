//! Baloncesto.

mod feel;
mod physics;
mod rules;
mod scene;
mod street;
mod streetball;
mod three_point;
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

pub static SPORT: SportDef = SportDef {
    sport: Sport::Basketball,
    slug: "baloncesto",
    title: "Baloncesto",
    text: "Del triple desde la esquina al tres contra tres.",
    color: hex(0xff7a1f),
    activities: &[
        Spec {
            id: ActivityId::ThreePoint,
            slug: "basket-triples",
            title: "Concurso de triples",
            text: "Cinco carros, veinticinco balones y sesenta segundos. El último de cada carro vale doble.",
            minutes: "2-9",
            players: (1, 8),
            humans: 8,
            pace: Pace::Turns,
            options: Options::NONE,
            gesture: Gesture::Hoop,
            lesson: [
                Step {
                    sensors: "Pulsa para coger un balón del carro.",
                    touch: "Toca un balón del carro.",
                    keys: "Pulsa sobre el balón o tu tecla.",
                },
                Step {
                    sensors: "Levanta el móvil hacia arriba, como al tirar.",
                    touch: "Desliza hacia arriba.",
                    keys: "Arrastra hacia arriba, o mantén tu tecla.",
                },
                Step {
                    sensors: "Suelta el botón en lo más alto del gesto.",
                    touch: "Suelta con la fuerza justa.",
                    keys: "Suelta con la fuerza justa.",
                },
            ],
            mark: Mark { name: "Puntuación", unit: "puntos", digits: 0, lower: false },
            solo: [10.0, 17.0, 26.0],
            badges: [
                Badge { title: "Mano caliente", text: "Suma 22 puntos en un concurso.", test: Test::Mark(22.0) },
                Badge { title: "Treinta", text: "No falles ni uno.", test: Test::Mark(30.0) },
                Badge { title: "Racha de cinco", text: "Encesta cinco seguidos.", test: Test::Stat("streak", 5.0) },
                Badge { title: "Quinientos triples", text: "Mete 500 triples en total.", test: Test::Total("threes", 500.0) },
                Badge { title: "Tablero, aro y dentro", text: "Los rebotes raros también cuentan.", test: Test::Secret("lucky", 1.0) },
            ],
            ready: true,
        },
        Spec {
            id: ActivityId::Streetball,
            slug: "basket-3x3",
            title: "Tres contra tres",
            text: "Tres minutos de tres contra tres. Bota, pasa, roba y tira en cuanto te dejen solo.",
            minutes: "4-6",
            players: (6, 6),
            humans: 4,
            pace: Pace::Together,
            options: Options { title: "Personas", list: &["Enfrentadas", "En el mismo equipo"], default: 0 },
            gesture: Gesture::Hoop,
            lesson: [
                Step {
                    sensors: "Tu jugador se mueve solo. A un lado, pasas; hacia abajo, regateas.",
                    touch: "Tu jugador se mueve solo. Desliza a un lado para pasar y abajo para regatear.",
                    keys: "Tu jugador se mueve solo. Arrastra a un lado para pasar y abajo para regatear.",
                },
                Step {
                    sensors: "Con el balón: pulsa y levanta el móvil para tirar.",
                    touch: "Desliza hacia arriba para tirar.",
                    keys: "Mantén tu tecla y suelta para tirar.",
                },
                Step {
                    sensors: "Sin balón: levanta el móvil para taponar; a un lado, robas.",
                    touch: "Sin balón: desliza hacia arriba para taponar y a un lado para robar.",
                    keys: "Sin balón: pulsa tu tecla para saltar, o arrastra a un lado para robar.",
                },
            ],
            mark: Mark { name: "Diferencia", unit: "puntos", digits: 0, lower: false },
            solo: [0.0, 6.0, 15.0],
            badges: [
                Badge { title: "Paliza de barrio", text: "Gana por 15 puntos.", test: Test::Mark(15.0) },
                Badge { title: "Candado", text: "Gana dejando al rival en doce o menos.", test: Test::Stat("lockdown", 1.0) },
                Badge { title: "Tapón con saludo", text: "Pon tres tapones en un partido.", test: Test::Stat("blocks", 3.0) },
                Badge { title: "Quinientos puntos", text: "Anota 500 puntos en total.", test: Test::Total("points", 500.0) },
                Badge { title: "Reina de la pista", text: "Gana al equipo de Aldara Triple.", test: Test::Champion },
            ],
            ready: false,
        },
    ],
    champion: Champion {
        name: "Aldara Triple",
        line: "«La red ni se entera.»",
        look: || AvatarSpec::guest("baloncesto", "Aldara Triple", 11),
    },
    plugin,
    venue,
    poster,
};

fn plugin(app: &mut App) {
    play::install(app, ActivityId::ThreePoint, three_point::setup, three_point::play);
    play::install(app, ActivityId::Streetball, streetball::setup, streetball::play);
}

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    scene::venue(kit, kids);
}

/// Maqueta para la foto de la tarjeta.
fn poster(kit: &mut Kit, id: ActivityId, kids: &mut Vec<Entity>) -> View {
    if id == ActivityId::ThreePoint { scene::poster_threes(kit, kids) } else { scene::poster_street(kit, kids) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::rules::Card;

    #[test]
    fn contest_badges_can_be_won() {
        let card = |miss: usize| Card { shots: (0..rules::BALLS).map(|k| k % 25 >= miss).collect() };
        let [hot, thirty, streak, total, lucky] = &SPORT.activities[0].badges;
        assert_eq!((hot.test, thirty.test), (Test::Mark(22.0), Test::Mark(30.0)));
        // Con un carro entero fallado aún hay sitio para veintidós puntos; sin fallos, treinta.
        assert!(card(5).points() >= 22 && card(0).points() == 30);
        assert!(matches!(streak.test, Test::Stat("streak", n) if card(20).streak().1 as f32 >= n));
        assert!(matches!(total.test, Test::Total("threes", _)) && matches!(lucky.test, Test::Secret("lucky", _)));
    }
}
