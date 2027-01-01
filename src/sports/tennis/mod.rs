//! Tenis: dobles en la pista central.
//!
//! - `physics`: vuelo, bote y red; `over` calcula la bola que cae donde se quiere.
//! - `strokes`: del gesto a la bola: momento, fuerza, efecto, globos y dejadas.
//! - `rules`: marcador, saques y equipos.
//! - `ai`: quién va a por la bola, dónde la espera y adónde tira la CPU.
//! - `rally`: el partido entero sin pantalla; `doubles` lo lleva a la pista.
//! - `machine`: los tres retos de entrenamiento sin pantalla; `drills`, en ella.
//! - `scene`: pista, gradas y piezas; `crowd`, el público que sigue la bola.
//!
//! Para un reto suelto (o para otro deporte de raqueta) basta con `physics` y `strokes`:
//!
//! ```ignore
//! let (mut ball, t) = physics::over(maquina, blanco, 1.1, 0.2, 0.0, 0.4); // la que llega, pasando la red
//! let track = physics::Track::of(ball, &Surface::HARD, 4.0); // dónde estará: `track.at(t)`, `track.bounces`
//! let u = strokes::timing(tarde, &ayuda);                  // de -1 (pronto) a 1 (tarde); `None`, al aire
//! let shot = strokes::hit(&swing, fuente, u, Stroke::Forehand, contacto, 1.0, &ayuda, azar);
//! let (ball, _) = shot.launch(contacto);                    // y luego `ball.step(&Surface::HARD)` a paso fijo
//! ```
//!
//! `scene::ball` pone bola, sombra, botes, estelas y aro; `doubles::props` enseña cómo se mueven.

pub mod ai;
pub mod crowd;
mod doubles;
pub mod drills;
mod machine;
pub mod physics;
pub mod rally;
pub mod rules;
pub mod scene;
pub mod strokes;
#[cfg(test)]
mod trial;

use bevy::prelude::*;

use crate::avatar::{AvatarAnim, AvatarSpec};
use crate::booth::View;
use crate::catalog::*;
use crate::geo::hex;
use crate::kit::Kit;
use crate::motion::{Gesture, Trackers, lag::Lag};
use crate::play::Actor;
use crate::state::Screen;
use crate::training::Drill;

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
            text: "El juego mueve a tu tenista: tú pones el golpe y el momento. Si sois dos, «cara a cara» os pone a cada lado de la red.",
            minutes: "2-7",
            players: (4, 4),
            humans: 4,
            pace: Pace::Together,
            options: Options { title: "Partido", list: &["1 juego", "3 juegos", "5 juegos", "3, cara a cara"], default: 1 },
            gesture: Gesture::Racket,
            lesson: [
                Step {
                    sensors: "El móvil es tu raqueta: la de la tele copia lo que haces. Tu tenista corre solo.",
                    touch: "Tu tenista corre solo: tú golpeas.",
                    keys: "Tu tenista corre solo: tú golpeas.",
                },
                Step {
                    sensors: "Golpea cuando el aro se cierre. Al sacar, el primer golpe la lanza.",
                    touch: "Desliza cuando el aro se cierre. Al sacar, el primer toque la lanza.",
                    keys: "Pulsa tu tecla al cerrarse el aro. Al sacar, la primera vez la lanza.",
                },
                Step {
                    sensors: "La bola va hacia donde lleves el golpe. Arriba y suave, globo; abajo, dejada.",
                    touch: "Pronto o tarde cambia el lado. Lento y arriba, globo; abajo, dejada.",
                    keys: "Pronto va a un lado y tarde al otro.",
                },
            ],
            mark: Mark { unit: "juegos", digits: 0, lower: false },
            solo: [0.0, 1.0, 3.0],
            badges: [
                Badge { title: "Juego en blanco", text: "Gana un juego sin que puntúen.", test: Test::Stat("love_games", 1.0) },
                Badge { title: "Partido redondo", text: "Gana el partido sin perder ni un juego.", test: Test::Stat("clean_sheet", 1.0) },
                Badge { title: "Saque directo", text: "Haz tres saques directos en un partido.", test: Test::Stat("aces", 3.0) },
                Badge { title: "Peloteo eterno", text: "Golpea 500 bolas entre todos tus partidos.", test: Test::Total("hits", 500.0) },
                Badge { title: "Contra las cuerdas", text: "Gana a Bruno Revés.", test: Test::Champion },
            ],
            ready: true,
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

fn plugin(app: &mut App) {
    crate::play::install(app, ActivityId::Tennis, doubles::setup, doubles::play);
    for d in [Drill::TennisReturn, Drill::TennisTiming, Drill::TennisTargets] {
        crate::play::install_drill(app, d, drills::setup, drills::play);
    }
    app.init_resource::<crowd::Gaze>()
        .add_systems(Update, crowd::follow.run_if(in_state(Screen::Match)).run_if(|m: Res<crate::play::Match>| m.id == ActivityId::Tennis))
        .add_systems(Last, clocked.run_if(in_state(Screen::Match)))
        .add_systems(Update, doubles::digits.after(crowd::follow).run_if(in_state(Screen::Match)).run_if(crate::play::is(ActivityId::Tennis)).run_if(resource_exists::<doubles::Duel>));
}

/// Apunta lo que ha tardado la raqueta de cada uno en moverse con el último dato de su móvil.
fn clocked(people: Query<(&Actor, &AvatarAnim)>, mut trackers: ResMut<Trackers>, mut lag: ResMut<Lag>) {
    for (i, t) in trackers.bypass_change_detection().0.iter_mut().enumerate() {
        if let Some(at) = t.arrived.take() && people.iter().any(|(a, anim)| a.0 == i && anim.racket.is_some()) {
            lag.note(at);
        }
    }
}

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    scene::venue(kit, kids);
}

/// Maqueta para la foto de la tarjeta.
fn poster(kit: &mut Kit, _id: ActivityId, kids: &mut Vec<Entity>) -> View {
    scene::poster(kit, kids)
}
