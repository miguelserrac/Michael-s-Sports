//! Partidas con personas de mentira y cámara de verdad, para mirar lo que las capturas de siempre
//! no enseñan: la pantalla dividida, el marcador de cada persona y sus ayudas. No corren solas:
//!
//! `SHOTS=/tmp/fotos PEOPLE=2 PLAYERS=4 OPTION=1 TIME=1 AT=5,20 cargo test skis_in_split -- --ignored`

use bevy::prelude::*;

use super::{Match, Phase};
use crate::catalog::ActivityId;
use crate::motion::Move;
use crate::shots::Studio;
use crate::state::*;
use crate::ui::UiAction;

/// Juega y fotografía en los segundos de `AT`, y al acabar. `drive` hace de las personas: en cada
/// fotograma escribe en `Controls` y devuelve sus gestos.
pub fn film(id: ActivityId, mut drive: impl FnMut(&mut World, usize) -> Vec<Move>) {
    let number = |name: &str, or: usize| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let people = number("PEOPLE", 2);
    let option = number("OPTION", 0);
    let mut s = Studio::new();
    {
        let world = s.app.world_mut();
        let mut seats = world.resource_mut::<Seats>();
        for i in 0..people {
            // Con un móvil que nunca dice nada: el teclado no pisa lo que escriba `drive`.
            seats.0[i].phone = Some(Phone { token: format!("prueba-{i}"), conn: Some(900 + i as u64), lost_at: None });
        }
        let mut lobby = world.resource_mut::<Lobby>();
        lobby.choose(id);
        lobby.players = number("PLAYERS", people);
        lobby.option = option;
        lobby.daytime = Daytime::ALL[number("TIME", 0) % 3];
    }
    s.act(UiAction::Start);
    s.run(3.0);
    s.act(UiAction::Begin);
    let mut wanted: Vec<f32> = std::env::var("AT").unwrap_or("5".into()).split(',').filter_map(|v| v.parse().ok()).collect();
    wanted.reverse();
    let name = |what: &str| format!("personas-{}-{option}-{people}-{what}", id.spec().slug);
    let clock = std::time::Instant::now();
    let mut asked = 0.0;
    while clock.elapsed().as_secs() < 150 {
        let world = s.app.world_mut();
        let (phase, t) = (world.resource::<Match>().phase, world.resource::<Match>().t);
        if phase == Phase::Results {
            s.run(2.0);
            s.snap(&name("final"));
            break;
        }
        if phase == Phase::Play {
            let moves = drive(world, people);
            world.write_message_batch(moves);
            if wanted.last().is_some_and(|at| t >= *at) {
                s.snap(&name(&format!("{:02}", wanted.pop().unwrap_or(0.0))));
                if wanted.is_empty() && std::env::var("FINAL").is_err() {
                    break;
                }
            }
        } else {
            asked += 0.05;
            if asked > 2.0 {
                asked = 0.0;
                s.act(UiAction::Begin);
            }
        }
        s.run(0.05);
    }
}
