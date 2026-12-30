//! Golf.
//!
//! Para montar otra cosa con sus piezas (un reto, por ejemplo): `course::Field` es un hoyo con su
//! terreno, `ai::solve` da el golpe justo hasta un punto, `physics::strike` lo echa a volar y
//! `Trace::at` dice dónde va la bola. `strike` acepta cualquier `Turf`, así que sirve un green o una
//! diana inventados. `scene::Frame` pasa de la isla a la sede; `scene::grid` y `scene::props` ponen la
//! rejilla, las bolas y la línea; `craft::Golf` traduce los gestos.

pub mod ai;
pub mod chart;
pub mod course;
pub mod craft;
mod drills;
pub mod physics;
pub mod poster;
pub mod round;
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
use crate::state::{Screen, Session};
use crate::training::Drill;
use crate::ui::scenery::CameraRig;

pub static SPORT: SportDef = SportDef {
    sport: Sport::Golf,
    slug: "golf",
    title: "Golf",
    text: "Dieciocho hoyos en las terrazas, con vistas al volcán.",
    color: hex(0x5fbf2f),
    activities: &[
        Spec {
            id: ActivityId::Golf,
            slug: "golf",
            title: "Golf",
            text: "Tres, nueve o dieciocho hoyos entre terrazas, arena y acantilados. Elige palo, mira el viento y dale con cabeza.",
            minutes: "8-45",
            players: (1, 8),
            humans: 8,
            pace: Pace::Turns,
            options: Options { title: "Hoyos", list: &["3 hoyos", "9 hoyos", "18 hoyos"], default: 0 },
            gesture: Gesture::Golf,
            lesson: [
                Step {
                    sensors: "Mantén «Dar a la bola» y baja el móvil como un palo.",
                    touch: "Pon el dedo en la bola.",
                    keys: "Pulsa sobre la bola, o mantén tu tecla.",
                },
                Step {
                    sensors: "Llévalo atrás hasta la marca dorada de la barra.",
                    touch: "Arrastra hacia atrás hasta la marca de la barra.",
                    keys: "Las flechas mueven la línea. Carga hasta la marca.",
                },
                Step {
                    sensors: "Golpea hacia delante. Si giras la muñeca, la bola se curva.",
                    touch: "Suelta para golpear.",
                    keys: "Suelta para golpear.",
                },
            ],
            mark: Mark { unit: "golpes", digits: 0, lower: true },
            solo: [4.0, 0.0, -3.0],
            badges: [
                Badge { title: "Bajo par", text: "Acaba un recorrido por debajo del par.", test: Test::Mark(-1.0) },
                Badge { title: "Hoyo en uno", text: "Emboca desde la salida.", test: Test::Stat("ace", 1.0) },
                Badge { title: "Pajarería", text: "Haz tres hoyos seguidos bajo par.", test: Test::Stat("birdies_row", 3.0) },
                Badge { title: "Caminante", text: "Juega 100 hoyos en total.", test: Test::Total("holes", 100.0) },
                Badge { title: "Más alto que Elsa", text: "Gana a Elsa Eagle.", test: Test::Champion },
            ],
            ready: true,
        },
    ],
    champion: Champion {
        name: "Elsa Eagle",
        line: "«Dale suave. No, más suave.»",
        look: || AvatarSpec::guest("golf", "Elsa Eagle", 13),
    },
    plugin,
    venue,
    poster,
};

fn plugin(app: &mut App) {
    play::install(app, ActivityId::Golf, setup, round::play);
    for d in [Drill::Putting, Drill::Approach, Drill::TargetGolf] {
        play::install_drill(app, d, drills::setup, drills::play);
    }
    app.add_systems(Update, scene::dim);
    app.add_systems(Update, scene::make_room.run_if(state_changed::<Screen>));
    app.add_systems(Update, (scene::tend, scene::flow, chart::draw, round::names).run_if(in_state(Screen::Match)));
}

/// Tramo del campo por el que se empieza: al azar, salvo en las pruebas.
pub fn first() -> usize {
    if cfg!(test) { std::env::var("HOLE").ok().and_then(|h| h.parse().ok()).unwrap_or(0) } else { rand::random::<u16>() as usize }
}

fn setup(mut kit: Kit, session: Res<Session>, game: Res<play::Match>, progress: Res<Progress>, mut rig: ResMut<CameraRig>) {
    round::start(&mut kit, &session, &game, &progress, &mut rig, &craft::Golf, first());
}

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    scene::venue(kit, kids);
}

/// Maqueta para la foto de la tarjeta.
fn poster(kit: &mut Kit, _id: ActivityId, kids: &mut Vec<Entity>) -> View {
    poster::golf(kit, kids)
}
