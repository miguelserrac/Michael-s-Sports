//! Boxeo.

pub mod bout;
mod drills;
pub mod gym;
pub mod ring;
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
use crate::training::Drill;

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
            minutes: "3-5",
            players: (2, 2),
            humans: 2,
            pace: Pace::Together,
            options: Options::NONE,
            gesture: Gesture::Punch,
            lesson: [
                Step {
                    sensors: "Puñetazo al frente con el móvil: cada gesto usa un puño.",
                    touch: "Toca un guante u otro; dos veces el mismo, gancho.",
                    keys: "Tu tecla golpea. Con flecha eliges puño; abajo, al cuerpo.",
                },
                Step {
                    sensors: "Inclínate para esquivar. Si se cubre, golpea abajo.",
                    touch: "Desliza a un lado para esquivar y golpear al cuerpo.",
                    keys: "Flechas a los lados para esquivar.",
                },
                Step {
                    sensors: "Mantén el botón para cubrirte. Aporrear cansa.",
                    touch: "Mantén el centro para cubrirte. Aporrear cansa.",
                    keys: "Mantén tu tecla para cubrirte. Aporrear cansa.",
                },
            ],
            mark: Mark { name: "Asaltos ganados", unit: "asaltos", digits: 0, lower: false },
            solo: [0.0, 2.0, 3.0],
            badges: [
                Badge { title: "Por la vía rápida", text: "Gana en el primer asalto.", test: Test::Stat("first_round", 1.0) },
                Badge { title: "Intocable", text: "Gana sin besar la lona.", test: Test::Stat("no_down", 1.0) },
                Badge { title: "Contragolpe", text: "Conecta diez contragolpes en un combate.", test: Test::Stat("counters", 10.0) },
                Badge { title: "Mil guantazos", text: "Conecta 1000 golpes en total.", test: Test::Total("punches", 1000.0) },
                Badge { title: "Campana final", text: "Gana a Tina Gancho.", test: Test::Champion },
            ],
            ready: true,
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

fn plugin(app: &mut App) {
    crate::play::install(app, ActivityId::Boxing, ring::setup, ring::play);
    for d in [Drill::HeavyBag, Drill::Dodging, Drill::Mitts] {
        crate::play::install_drill(app, d, drills::setup, drills::play);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sports::boxing::bout::tests::{GOOD, Hand, play};
    use crate::sports::boxing::bout::{How, SKILLS};

    /// Los datos que apunta el combate son los que miran las insignias, y todas se pueden ganar.
    #[test]
    fn badges_use_real_numbers_and_are_within_reach() {
        let kept = ["first_round", "no_down", "counters", "punches"];
        for b in &SPORT.activities[0].badges {
            if let Test::Stat(name, _) | Test::Total(name, _) | Test::Secret(name, _) = b.test {
                assert!(kept.contains(&name), "{}: {name}", b.title);
            }
        }
        let sharp = Hand { react: 0.28, dodge: 0.9, read: 0.95, pause: 0.34 };
        let games: Vec<bout::Bout> = (0..40).map(|s| play([true, false], [0.5, SKILLS[0]], 0.0, if s % 2 == 0 { sharp } else { GOOD }, s * 3 + 5).0).collect();
        let won = |b: &&bout::Bout| b.result.is_some_and(|r| r.0 == 0);
        assert!(games.iter().filter(won).any(|b| b.round == 1 && b.result.is_some_and(|r| r.1 != How::Points)), "nadie gana en el primero");
        assert!(games.iter().filter(won).any(|b| b.men[0].downs == 0));
        assert!(games.iter().any(|b| b.men[0].counters >= 10), "{:?}", games.iter().map(|b| b.men[0].counters).max());
    }
}
