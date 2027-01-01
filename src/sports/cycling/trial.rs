//! Etapas con personas de mentira y cámara de verdad: pantalla partida, esprint y llegada. No corre
//! sola:
//!
//! `SHOTS=/tmp/fotos PEOPLE=2 OPTION=0 TIME=1 AT=5,40,final cargo test people_on_the_road -- --ignored`
//!
//! `AT` son segundos de carrera; `final`, la celebración.

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use super::stage::Stage;
use crate::catalog::ActivityId;
use crate::motion::{Act, Move, Side};
use crate::play::{Match, Phase};
use crate::shots::Studio;
use crate::state::*;
use crate::ui::UiAction;

#[test]
#[ignore]
fn people_on_the_road() {
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<usize>().ok());
    let (people, players) = (number("PEOPLE").unwrap_or(1).clamp(1, MAX_PLAYERS), number("PLAYERS").unwrap_or(1).clamp(1, MAX_PLAYERS));
    let mut s = Studio::new();
    s.app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 20.0)));
    {
        let world = s.app.world_mut();
        let mut seats = world.resource_mut::<Seats>();
        (0..MAX_PLAYERS).for_each(|i| seats.0[i].keyboard = i < people);
        let mut lobby = world.resource_mut::<Lobby>();
        lobby.choose(ActivityId::Cycling);
        lobby.players = players.max(people);
        lobby.option = number("OPTION").unwrap_or(0);
        lobby.daytime = Daytime::ALL[number("TIME").unwrap_or(0) % 3];
    }
    s.act(UiAction::Start);
    (0..60).for_each(|_| s.run(0.05));
    s.act(UiAction::Begin);
    println!("montado");
    let mut frames = 0;
    let mut wanted: Vec<String> = std::env::var("AT").unwrap_or("5".into()).split(',').map(String::from).collect();
    let (mut beat, mut side) = ([0.0f32; MAX_PLAYERS], [Side::Left; MAX_PLAYERS]);
    let clock = std::time::Instant::now();
    while !wanted.is_empty() && clock.elapsed().as_secs() < 240 {
        // Un solo fotograma.
        frames += 1;
        if frames % 100 == 0 {
            println!("{frames} fotogramas en {:.0} s", clock.elapsed().as_secs_f32());
        }
        s.run(0.05);
        let world = s.app.world_mut();
        if world.resource::<Match>().phase == Phase::Results {
            break;
        }
        let Some((t, over)) = world.get_resource::<Stage>().map(Stage::moment) else { continue };
        let name = match over {
            Some(e) if e > 1.6 => "final".to_string(),
            _ => format!("{}", t as u32),
        };
        if let Some(k) = wanted.iter().position(|w| *w == name) {
            wanted.remove(k);
            s.snap(&format!("persona-{people}-{name}"));
        }
        let world = s.app.world_mut();
        for i in 0..people {
            beat[i] += [2.3, 2.7, 2.0, 3.3, 2.5, 2.1, 2.9, 2.4][i] / 20.0;
            if beat[i] > 1.0 {
                beat[i] -= 1.0;
                side[i] = side[i].other();
                world.write_message(Move { seat: i, act: Act::Stroke(side[i], 0.75) });
            }
        }
    }
}
