//! Boxeo.

use bevy::prelude::*;

use crate::avatar::AvatarSpec;
use crate::booth::View;
use crate::catalog::*;
use crate::geo::hex;
use crate::kit::Kit;
use crate::motion::Gesture;

pub static SPORT: SportDef = SportDef {
    sport: Sport::Boxing,
    slug: "boxeo",
    title: "Boxeo",
    text: "Guantes acolchados, tres asaltos y mucha cintura.",
    color: hex(0xd8365a),
    activities: &[
        Spec {
            id: ActivityId::Boxing,
            slug: "boxeo",
            title: "Boxeo",
            text: "Tres asaltos de guantes blandos. Golpea por donde no se cubra, esquiva y guarda aguante para el final.",
            minutes: "4-8",
            players: (2, 2),
            humans: 2,
            pace: Pace::Together,
            options: Options::NONE,
            gesture: Gesture::Punch,
            lesson: [
                Step {
                    sensors: "Puñetazo al frente con el móvil: cada gesto usa un puño.",
                    touch: "Botones de izquierda y derecha para golpear.",
                    keys: "Flechas izquierda y derecha, o tu tecla.",
                },
                Step {
                    sensors: "Inclínate para esquivar.",
                    touch: "Desliza a un lado para esquivar.",
                    keys: "Con abajo te cubres; con A y D esquivas.",
                },
                Step {
                    sensors: "Mantén el botón para cubrirte.",
                    touch: "Mantén la zona central para cubrirte.",
                    keys: "Sin aguante pegas flojo: descansa.",
                },
            ],
            mark: Mark { name: "Asaltos ganados", unit: "asaltos", digits: 0, lower: false },
            solo: [0.0, 2.0, 3.0],
            badges: [
                Badge { title: "Por la vía rápida", text: "Gana en el primer asalto.", test: Test::Stat("first_round", 1.0) },
                Badge { title: "Intocable", text: "Gana sin besar la lona.", test: Test::Stat("no_down", 1.0) },
                Badge { title: "Contragolpe", text: "Conecta cinco contragolpes.", test: Test::Stat("counters", 5.0) },
                Badge { title: "Mil guantazos", text: "Conecta 1000 golpes en total.", test: Test::Total("punches", 1000.0) },
                Badge { title: "Campana final", text: "Gana a Tina Gancho.", test: Test::Champion },
            ],
            ready: false,
        },
    ],
    champion: Champion {
        name: "Tina Gancho",
        line: "«Tranquila, solo duele el orgullo.»",
        look: || AvatarSpec::guest("boxeo", "Tina Gancho", 15),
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
