//! Moto de agua.

mod ai;
mod course;
mod physics;
mod run;

use bevy::prelude::*;

use crate::avatar::AvatarSpec;
use crate::booth::View;
use crate::catalog::*;
use crate::geo::hex;
use crate::kit::Kit;
use crate::motion::Gesture;

pub static SPORT: SportDef = SportDef {
    sport: Sport::WaterScooter,
    slug: "moto-agua",
    title: "Moto de agua",
    text: "Gas a fondo entre las boyas de la bahía.",
    color: hex(0x14bdb5),
    activities: &[
        Spec {
            id: ActivityId::WaterScooter,
            slug: "moto-agua",
            title: "Moto de agua",
            text: "Eslalon por los aros o carrera hasta cuatro. Inclínate en las curvas y guarda el turbo para la recta.",
            minutes: "3-6",
            players: (1, 4),
            humans: 4,
            pace: Pace::Together,
            options: Options { title: "Modo", list: &["Eslalon", "Carrera"], default: 0 },
            gesture: Gesture::Handlebar,
            lesson: [
                Step {
                    sensors: "Pon el móvil en horizontal, como un manillar.",
                    touch: "Usa el volante de la pantalla.",
                    keys: "Izquierda y derecha para girar.",
                },
                Step {
                    sensors: "Mantén el botón para dar gas.",
                    touch: "Mantén el botón de gas.",
                    keys: "Mantén tu tecla para dar gas.",
                },
                Step {
                    sensors: "Pasa entre las boyas de cada color. Saltarse una cuesta tiempo.",
                    touch: "Pasa entre las boyas de cada color.",
                    keys: "Pasa entre las boyas de cada color.",
                },
            ],
            mark: Mark { name: "Tiempo", unit: "s", digits: 1, lower: true },
            solo: [105.0, 85.0, 68.0],
            badges: [
                Badge { title: "A toda mecha", text: "Baja de 75 segundos.", test: Test::Mark(75.0) },
                Badge { title: "Ni una boya", text: "Termina sin saltarte ninguna boya.", test: Test::Stat("clean", 1.0) },
                Badge { title: "Olas amigas", text: "Salta diez olas en una carrera.", test: Test::Stat("jumps", 10.0) },
                Badge { title: "Mar de fondo", text: "Recorre 50 kilómetros en total.", test: Test::Total("metres", 50000.0) },
                Badge { title: "Sal en la cara", text: "Gana a Vera Salitre.", test: Test::Champion },
            ],
            ready: false,
        },
    ],
    champion: Champion {
        name: "Vera Salitre",
        line: "«Conozco estas boyas por su nombre.»",
        look: || AvatarSpec::guest("moto-agua", "Vera Salitre", 7),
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
