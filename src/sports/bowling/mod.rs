//! Bolos.

mod alley;
mod courses;
mod drills;
mod hundred;
mod lane;
mod physics;
mod poster;
mod rules;
mod stage;
mod ten;
mod throw;
mod tricks;

use bevy::prelude::*;

use crate::avatar::AvatarSpec;
use crate::catalog::*;
use crate::geo::hex;
use crate::motion::Gesture;
use crate::state::Screen;
use crate::training::Drill;

pub static SPORT: SportDef = SportDef {
    sport: Sport::Bowling,
    slug: "bolos",
    title: "Bolos",
    text: "Pista encerada, bola en mano y diez bolos al fondo.",
    color: hex(0xff6b5e),
    activities: &[
        Spec {
            id: ActivityId::TenFrames,
            slug: "bolos-10",
            title: "La partida de siempre",
            text: "Diez entradas, dos tiros en cada una y hasta 300 puntos. Los plenos y semiplenos suman lo que venga después. Con mucha gente se juegan menos.",
            minutes: "3-6",
            players: (1, 8),
            humans: 8,
            pace: Pace::Turns,
            options: Options { title: "Entradas", list: &["Según la gente", "3", "5", "10"], default: 0 },
            gesture: Gesture::Bowl,
            lesson: [
                Step {
                    sensors: "Mantén pulsado el botón: tienes la bola agarrada.",
                    touch: "Pon el dedo sobre la bola.",
                    keys: "Pulsa sobre la bola con el ratón o mantén tu tecla.",
                },
                Step {
                    sensors: "Inclina el móvil para colocarte. Luego, el brazo atrás y adelante.",
                    touch: "Colócate con los botones y desliza hacia arriba: rápido es fuerte.",
                    keys: "Muévete con izquierda y derecha. Arrastra hacia arriba, o suelta tu tecla.",
                },
                Step {
                    sensors: "Suelta el botón (¡no el móvil!) y gira la muñeca para dar efecto.",
                    touch: "Curva el trazo para que la bola gire.",
                    keys: "Curva el trazo, o aguanta izquierda o derecha al soltar.",
                },
            ],
            mark: Mark { unit: "puntos", digits: 0, lower: false },
            solo: [90.0, 140.0, 190.0],
            badges: [
                Badge { title: "Los primeros doscientos", text: "Llega a 200 puntos en una partida.", test: Test::Mark(200.0) },
                Badge { title: "Trescientos", text: "Firma la partida perfecta.", test: Test::Mark(300.0) },
                Badge { title: "Pavo servido", text: "Encadena tres plenos seguidos.", test: Test::Stat("strikes_row", 3.0) },
                Badge { title: "Mil bolos al suelo", text: "Derriba 1000 bolos entre todas tus partidas.", test: Test::Total("pins", 1000.0) },
                Badge { title: "La reina de la pista", text: "Gana a Carmela Pleno.", test: Test::Champion },
            ],
            ready: true,
        },
        Spec {
            id: ActivityId::HundredPins,
            slug: "bolos-100",
            title: "Cien bolos",
            text: "Una pista gigante, una bola enorme y cien bolos en cada tirada. Diez bolas por cabeza y mucho estruendo.",
            minutes: "2-11",
            players: (1, 8),
            humans: 8,
            pace: Pace::Turns,
            options: Options::NONE,
            gesture: Gesture::Bowl,
            lesson: [
                Step {
                    sensors: "Mantén pulsado el botón para agarrar la bola.",
                    touch: "Pon el dedo sobre la bola.",
                    keys: "Pulsa sobre la bola o mantén tu tecla.",
                },
                Step {
                    sensors: "Balancea y suelta con ganas: aquí manda la fuerza.",
                    touch: "Desliza hacia arriba bien rápido.",
                    keys: "Arrastra hacia arriba, o suelta tu tecla cargada.",
                },
                Step {
                    sensors: "Apunta un poco al lado del centro para que caigan en cascada.",
                    touch: "Apunta un poco al lado del centro.",
                    keys: "Apunta un poco al lado del centro.",
                },
            ],
            mark: Mark { unit: "bolos", digits: 0, lower: false },
            solo: [450.0, 650.0, 820.0],
            badges: [
                Badge { title: "Avalancha", text: "Derriba 90 bolos de una sola bola.", test: Test::Stat("best_ball", 90.0) },
                Badge { title: "Ni uno en pie", text: "Derriba los cien de una sola bola.", test: Test::Stat("best_ball", 100.0) },
                Badge { title: "Ochocientos", text: "Suma 800 bolos en una partida.", test: Test::Mark(800.0) },
                Badge { title: "Demolición", text: "Derriba 5000 bolos entre todas tus partidas.", test: Test::Total("pins", 5000.0) },
                Badge { title: "El hilo del que tirar", text: "Una bola lenta también puede con todo.", test: Test::Secret("slow_eighty", 1.0) },
            ],
            ready: true,
        },
        Spec {
            id: ActivityId::TrickLanes,
            slug: "bolos-obstaculos",
            title: "Efecto y obstáculos",
            text: "Diez pistas con barreras, saltos, un molino y hasta dos pisos. Dos bolas en cada una: el pleno vale 20 y rematar, 15.",
            minutes: "3-13",
            players: (1, 8),
            humans: 8,
            pace: Pace::Turns,
            options: Options::NONE,
            gesture: Gesture::Bowl,
            lesson: [
                Step {
                    sensors: "Mira la pista: busca por dónde cabe la bola.",
                    touch: "Mira la pista: busca por dónde cabe la bola.",
                    keys: "Mira la pista: busca por dónde cabe la bola.",
                },
                Step {
                    sensors: "Lanza girando la muñeca hacia donde quieras que tuerza.",
                    touch: "Dibuja la curva que quieres con el dedo.",
                    keys: "Dibuja la curva con el ratón, o aguanta izquierda o derecha al soltar.",
                },
                Step {
                    sensors: "Más despacio, más efecto. Más deprisa, más recto.",
                    touch: "Más despacio, más efecto. Más deprisa, más recto.",
                    keys: "Más despacio, más efecto. Más deprisa, más recto.",
                },
            ],
            mark: Mark { unit: "puntos", digits: 0, lower: false },
            solo: [70.0, 110.0, 170.0],
            badges: [
                Badge { title: "Ingeniería", text: "Suma 150 puntos en una partida.", test: Test::Mark(150.0) },
                Badge { title: "Pista imposible", text: "Consigue un pleno en la última pista.", test: Test::Stat("last_strike", 1.0) },
                Badge { title: "Sin tocar nada", text: "Supera cinco pistas sin rozar un obstáculo.", test: Test::Stat("clean", 5.0) },
                Badge { title: "Muñeca de goma", text: "Da 100 lanzamientos con mucho efecto.", test: Test::Total("curves", 100.0) },
                Badge { title: "Por la puerta de atrás", text: "A veces el camino largo es el bueno.", test: Test::Secret("back_door", 1.0) },
            ],
            ready: true,
        },
    ],
    champion: Champion {
        name: "Carmela Pleno",
        line: "«En mi bolera, la última bola siempre la tiro yo.»",
        look: || AvatarSpec::guest("bolos", "Carmela Pleno", 3),
    },
    plugin,
    venue: alley::venue,
    poster: poster::poster,
};

fn plugin(app: &mut App) {
    crate::play::install(app, ActivityId::TenFrames, ten::setup, ten::play);
    crate::play::install(app, ActivityId::HundredPins, hundred::setup, hundred::play);
    crate::play::install(app, ActivityId::TrickLanes, tricks::setup, tricks::play);
    for d in [Drill::Spares, Drill::PowerBowl, Drill::CurveBowl] {
        crate::play::install_drill(app, d, drills::setup, drills::play);
    }
    // Al irse vuelve lo fijo que se había escondido.
    app.add_systems(OnExit(Screen::Match), |mut fixed: Query<(&alley::Fixture, &mut Visibility)>| alley::clear(&mut fixed, None));
}
