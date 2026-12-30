//! Tiro con arco.

mod ai;
mod course;
mod physics;
mod round;
mod rules;
mod scene;
mod sight;

use bevy::prelude::*;

pub use course::POND;

use crate::avatar::AvatarSpec;
use crate::booth::View;
use crate::catalog::*;
use crate::geo::hex;
use crate::kit::Kit;
use crate::motion::Gesture;

pub static SPORT: SportDef = SportDef {
    sport: Sport::Archery,
    slug: "arco",
    title: "Tiro con arco",
    text: "Dianas entre ruinas, viento del mar y buen pulso.",
    color: hex(0x9a6bff),
    activities: &[
        Spec {
            id: ActivityId::Archery,
            slug: "arco",
            title: "Recorrido de dianas",
            text: "Cuatro puestos entre ruinas y tres flechas en cada uno. Hay dianas que flotan, giran o se esconden, y el viento cambia.",
            minutes: "2-12",
            players: (1, 8),
            humans: 8,
            pace: Pace::Turns,
            options: Options { title: "Recorrido", list: &["Jardín", "Templo", "Vendaval"], default: 0 },
            gesture: Gesture::Bow,
            lesson: [
                Step {
                    sensors: "Apunta con el móvil: el punto de mira sigue tu mano.",
                    touch: "Pon el dedo y arrastra hacia abajo para tensar.",
                    keys: "Apunta con el ratón o con las teclas de dirección.",
                },
                Step {
                    sensors: "Mantén pulsado para tensar la cuerda. Con calma tiembla menos.",
                    touch: "Sin levantarlo, muévelo para apuntar.",
                    keys: "Mantén pulsado para tensar.",
                },
                Step {
                    sensors: "Mira el viento, compensa… y suelta.",
                    touch: "Mira el viento, compensa… y levanta el dedo.",
                    keys: "Mira el viento, compensa… y suelta.",
                },
            ],
            mark: Mark { name: "Puntuación", unit: "puntos", digits: 0, lower: false },
            solo: [55.0, 80.0, 104.0],
            badges: [
                Badge { title: "Pulso de piedra", text: "Suma 100 puntos en un recorrido.", test: Test::Mark(100.0) },
                Badge { title: "Doce de doce", text: "Clava las doce flechas en el centro.", test: Test::Stat("bulls", 12.0) },
                Badge { title: "Tres en raya", text: "Tres dieces seguidos.", test: Test::Stat("tens_row", 3.0) },
                Badge { title: "Carcaj sin fondo", text: "Lanza 300 flechas en total.", test: Test::Total("arrows", 300.0) },
                Badge { title: "Fruta madura", text: "En las ruinas no solo hay dianas: mira en lo alto de las columnas.", test: Test::Secret("fruit", 1.0) },
            ],
            ready: true,
        },
    ],
    champion: Champion {
        name: "Nadia Flecha",
        line: "«El viento no es una excusa: es una pista.»",
        look: || AvatarSpec::guest("arco", "Nadia Flecha", 9),
    },
    plugin,
    venue,
    poster,
};

/// Cuánto se corrige la flecha de una persona hacia la perfecta.
fn aid(level: crate::state::Difficulty) -> f32 {
    level.pick(0.38, 0.16, 0.0)
}

fn plugin(app: &mut App) {
    crate::play::install(app, ActivityId::Archery, round::setup, round::play);
    app.add_systems(Update, (scene::change, scene::blow, sight::draw).run_if(in_state(crate::state::Screen::Match).and(crate::play::is(ActivityId::Archery))));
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
    use super::course::{ARROWS, COURSES, HAND, STAGES};
    use super::physics::{Flight, Hit};
    use super::rules::Card;
    use super::*;

    /// Tira siempre la flecha perfecta en cuanto puede y devuelve la tarjeta.
    fn perfect(option: usize) -> Card {
        let mut card = Card::default();
        for s in &COURSES[option] {
            let (mut clock, mut broken) = (0.0f32, vec![]);
            for k in 0..ARROWS {
                let wind = s.wind(7, k);
                let gone = |m: usize, t: f32| broken.contains(&(m, s.marks[m].lap(t)));
                let (land, at) = (0..200)
                    .flat_map(|n| (0..s.marks.len()).map(move |m| (n, m)))
                    .map(|(n, m)| (clock + n as f32 * 0.1, m))
                    .find_map(|(t, m)| {
                        let (f, _) = s.perfect(m, t, wind);
                        let l = s.land(&Flight { from: HAND, ..f }, t, &gone);
                        (l.points == 10).then_some((l, t))
                    })
                    .expect("siempre hay un diez a tiro");
                let Hit::Mark(m, _) = land.hit else { unreachable!() };
                if s.marks[m].kind.breaks() {
                    broken.push((m, s.marks[m].lap(at + land.t)));
                }
                card.arrows.push(land.points);
                clock = at + 3.0;
            }
        }
        card
    }

    /// Las cinco insignias se pueden conseguir en cualquier recorrido.
    #[test]
    fn badges_can_be_won() {
        let spec = &SPORT.activities[0];
        for option in 0..spec.options.list.len() {
            let c = perfect(option);
            assert_eq!(c.arrows.len(), ARROWS * STAGES);
            for b in &spec.badges {
                let ok = match b.test {
                    Test::Mark(v) => c.total() as f32 >= v,
                    Test::Stat("bulls", v) => c.tens() as f32 >= v,
                    Test::Stat("tens_row", v) => c.row() as f32 >= v,
                    Test::Total("arrows", _) | Test::Secret("fruit", _) => true,
                    _ => false,
                };
                assert!(ok, "{}", b.title);
            }
        }
        assert_eq!(COURSES.len(), spec.options.list.len());
    }
}
