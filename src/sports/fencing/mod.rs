//! Esgrima.

pub mod arena;
pub mod assault;
pub mod bout;
pub mod course;
pub mod cuts;
pub mod onslaught;
pub mod rules;
pub mod scene;
pub mod slicing;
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
    sport: Sport::Fencing,
    slug: "esgrima",
    title: "Esgrima",
    text: "Espadas de espuma en una plataforma sobre el agua.",
    color: hex(0x18b8b0),
    activities: &[
        Spec {
            id: ActivityId::Duel,
            slug: "esgrima-duelo",
            title: "Duelo",
            text: "Al mejor de tres asaltos sobre una plataforma. Empuja a tu rival al agua sin quedarte sin aguante.",
            minutes: "3-6",
            players: (2, 2),
            humans: 2,
            pace: Pace::Together,
            options: Options::NONE,
            gesture: Gesture::Blade,
            lesson: [
                Step {
                    sensors: "La espada copia el móvil: muévelo como si fuera ella.",
                    touch: "Desliza para dar un tajo en esa dirección.",
                    keys: "Desliza el ratón, o flecha y tu tecla.",
                },
                Step {
                    sensors: "Mantén el botón para bloquear: pon la hoja cruzada al golpe.",
                    touch: "Mantén con dos dedos para bloquear y gira la guardia.",
                    keys: "Mantén tu tecla para bloquear.",
                },
                Step {
                    sensors: "Si te bloquean, pierdes el equilibrio un instante.",
                    touch: "Si te bloquean, pierdes el equilibrio un instante.",
                    keys: "Si te bloquean, pierdes el equilibrio un instante.",
                },
            ],
            mark: Mark { name: "Asaltos", unit: "asaltos", digits: 0, lower: false },
            solo: [0.0, 1.0, 2.0],
            badges: [
                Badge { title: "Al agua, patos", text: "Gana un asalto en menos de diez segundos.", test: Test::Stat("quick", 1.0) },
                Badge { title: "Ni un rasguño", text: "Gana un asalto sin que te toquen.", test: Test::Stat("untouched", 1.0) },
                Badge { title: "Muralla", text: "Bloquea tres golpes seguidos.", test: Test::Stat("block_row", 3.0) },
                Badge { title: "Remojón general", text: "Tira al agua a 50 rivales.", test: Test::Total("splashes", 50.0) },
                Badge { title: "Punto y aparte", text: "Gana a Íñigo Estoque.", test: Test::Champion },
            ],
            ready: true,
        },
        Spec {
            id: ActivityId::Cuts,
            slug: "esgrima-cortes",
            title: "Cortes",
            text: "Aparecen frutas, troncos y pasteles con una flecha: córtalos en la dirección que marca, antes que tu rival.",
            minutes: "3-5",
            players: (2, 2),
            humans: 2,
            pace: Pace::Together,
            options: Options::NONE,
            gesture: Gesture::Blade,
            lesson: [
                Step {
                    sensors: "Fíjate en la línea que marca cada objeto.",
                    touch: "Fíjate en la línea que marca cada objeto.",
                    keys: "Fíjate en la línea que marca cada objeto.",
                },
                Step {
                    sensors: "Da un tajo con el móvil en esa dirección.",
                    touch: "Desliza el dedo en esa dirección.",
                    keys: "Desliza el ratón, o pulsa esa flecha.",
                },
                Step {
                    sensors: "Rápido, pero sin equivocarte: un corte malo te para.",
                    touch: "Rápido, pero sin equivocarte: un corte malo te para.",
                    keys: "Rápido, pero sin equivocarte: un corte malo te para.",
                },
            ],
            mark: Mark { name: "Puntuación", unit: "cortes", digits: 0, lower: false },
            solo: [8.0, 14.0, 20.0],
            badges: [
                Badge { title: "Macedonia", text: "Haz 18 cortes buenos en una partida.", test: Test::Mark(18.0) },
                Badge { title: "Corte limpio", text: "Acaba una partida sin un solo fallo.", test: Test::Stat("no_miss", 1.0) },
                Badge { title: "Rayo", text: "Corta en menos de medio segundo.", test: Test::Stat("lightning", 1.0) },
                Badge { title: "Mil rebanadas", text: "Corta 1000 cosas en total.", test: Test::Total("cuts", 1000.0) },
                Badge { title: "Tarta para todos", text: "Algo muy dulce y muy difícil de cortar.", test: Test::Secret("cake", 1.0) },
            ],
            ready: true,
        },
        Spec {
            id: ActivityId::Onslaught,
            slug: "esgrima-asalto",
            title: "Asalto",
            text: "Tú contra la tripulación de la Capitana Marejada. Tres corazones, diez tramos y jefa al final.",
            minutes: "4-8",
            players: (1, 1),
            humans: 1,
            pace: Pace::Together,
            options: Options { title: "Recorrido", list: &["Puente", "Torre", "Templo"], default: 0 },
            gesture: Gesture::Blade,
            lesson: [
                Step {
                    sensors: "Avanzas solo: encárgate de los que se acercan.",
                    touch: "Avanzas solo: encárgate de los que se acercan.",
                    keys: "Avanzas solo: encárgate de los que se acercan.",
                },
                Step {
                    sensors: "Corta por donde no tengan la guardia.",
                    touch: "Desliza por donde no tengan la guardia.",
                    keys: "Desliza el ratón por donde no tengan la guardia.",
                },
                Step {
                    sensors: "Mantén el botón para bloquear los golpes.",
                    touch: "Mantén con dos dedos para bloquear.",
                    keys: "Mantén tu tecla para bloquear.",
                },
            ],
            mark: Mark { name: "Puntuación", unit: "rivales", digits: 0, lower: false },
            solo: [20.0, 40.0, 60.0],
            badges: [
                Badge { title: "Sesenta de una vez", text: "Tumba a 60 rivales en un asalto.", test: Test::Mark(60.0) },
                Badge { title: "Tres corazones", text: "Acaba un recorrido con los tres corazones.", test: Test::Stat("full_hearts", 1.0) },
                Badge { title: "En racha", text: "Tumba a 15 sin que te toquen.", test: Test::Stat("streak", 15.0) },
                Badge { title: "Quinientos", text: "Tumba a 500 rivales en total.", test: Test::Total("foes", 500.0) },
                Badge { title: "Pacifista", text: "Hay quien llega lejos sin atacar.", test: Test::Secret("peaceful", 1.0) },
            ],
            ready: true,
        },
    ],
    champion: Champion {
        name: "Íñigo Estoque",
        line: "«El agua está fría. Te lo digo por experiencia… ajena.»",
        look: || AvatarSpec::guest("esgrima", "Íñigo Estoque", 4),
    },
    plugin,
    venue,
    poster,
};

fn plugin(app: &mut App) {
    play::install(app, ActivityId::Duel, arena::setup, arena::play);
    play::install(app, ActivityId::Cuts, slicing::setup, slicing::play);
    play::install(app, ActivityId::Onslaught, assault::setup, assault::play);
}

/// Instalaciones fijas en la isla, en las coordenadas de su sede.
fn venue(kit: &mut Kit, kids: &mut Vec<Entity>) {
    scene::venue(kit, kids);
}

/// Maqueta para la foto de la tarjeta.
fn poster(kit: &mut Kit, id: ActivityId, kids: &mut Vec<Entity>) -> View {
    match id {
        ActivityId::Duel => scene::poster_duel(kit, kids),
        ActivityId::Cuts => scene::poster_cuts(kit, kids),
        _ => scene::poster_onslaught(kit, kids),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sports::fencing::{bout, cuts, onslaught};

    /// Los datos que apuntan las tres actividades son los que miran las insignias.
    #[test]
    fn badges_use_numbers_the_game_keeps() {
        let kept = ["quick", "untouched", "block_row", "splashes", "no_miss", "lightning", "cuts", "cake", "full_hearts", "streak", "foes", "peaceful"];
        for s in SPORT.activities {
            for b in &s.badges {
                if let Test::Stat(name, _) | Test::Total(name, _) | Test::Secret(name, _) = b.test {
                    assert!(kept.contains(&name), "{}: {name}", b.title);
                }
            }
        }
        assert_eq!(ActivityId::Onslaught.spec().options.list.len(), course::NAMES.len());
    }

    /// Todas se pueden ganar: jugando bien salen en unas cuantas partidas.
    #[test]
    fn badges_are_within_reach() {
        use bout::tests::{GOOD, Hand, play};
        let sharp = Hand { react: 0.28, block: 0.97, read: 0.95, pause: 0.45 };
        let duels: Vec<bout::Bout> = (0..60).map(|s| play([true, false], [0.5, bout::SKILLS[s as usize % 2]], 0.0, if s % 2 == 0 { sharp } else { GOOD }, s * 5 + 3).0).collect();
        assert!(duels.iter().any(|b| b.quick[0] > 0), "ningún asalto rápido");
        assert!(duels.iter().any(|b| b.men[0].clean > 0), "siempre le tocan");
        assert!(duels.iter().map(|b| b.men[0].best_blocks).max() >= Some(3), "{:?}", duels.iter().map(|b| b.men[0].best_blocks).max());
        let hand = cuts::tests::Hand { react: 0.34, sd: 0.08, slip: 0.01 };
        let games: Vec<cuts::Table> = (0..60).map(|s| cuts::tests::play(0.86, 1.0, hand, s + 1).0).collect();
        assert!(games.iter().any(|g| g.men[0].fastest < slicing::LIGHTNING) && games.iter().any(|g| g.men[0].errors == 0) && games.iter().any(|g| g.men[0].cakes > 0));
        assert!(games.iter().any(|g| g.men[0].cuts >= 14), "{:?}", games.iter().map(|g| g.men[0].cuts).max());
        let mut best = (0, 0, false);
        for seed in 0..30 {
            let mut r = onslaught::Run::new(seed as usize % 3, false, 1.0, if seed % 2 == 0 { 0.0 } else { 0.5 }, seed);
            while r.stage != onslaught::Stage::Over {
                r.advance(1.0 / 60.0);
                r.events.clear();
            }
            best = (best.0.max(r.score), best.1.max(r.best), best.2 || r.lives > 0 && r.hearts == onslaught::HEARTS);
        }
        assert!(best.0 >= 60 && best.1 >= 15 && best.2, "{best:?}");
    }
}
