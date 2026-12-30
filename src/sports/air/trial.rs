//! Vuelos con personas de mentira y cámara de verdad. No corre sola:
//!
//! `SHOTS=/tmp/fotos FLY=globos PEOPLE=2 PLAYERS=4 TIME=1 AT=5,40,final cargo test people_in_the_air -- --ignored`
//!
//! `FLY` es `sobrevuelo`, `globos` o `salto`; `AT`, segundos de juego; `final`, la celebración.

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use super::{duel_stage, jump_stage, tour_stage};
use crate::catalog::ActivityId;
use crate::motion::{Act, Controls, Move};
use crate::play::{Match, Phase};
use crate::shots::Studio;
use crate::state::*;
use crate::ui::UiAction;

#[test]
#[ignore]
fn people_in_the_air() {
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<usize>().ok());
    let fly = std::env::var("FLY").unwrap_or("sobrevuelo".into());
    let (id, most) = match fly.as_str() { "globos" => (ActivityId::BalloonFight, 4), "salto" => (ActivityId::Skydive, 4), _ => (ActivityId::FreeFlight, 2) };
    let people = number("PEOPLE").unwrap_or(1).clamp(1, most);
    let players = number("PLAYERS").unwrap_or(1).clamp(people, most);
    let mut s = Studio::new();
    s.app.add_systems(StateTransition, ghost);
    s.app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 20.0)));
    {
        let world = s.app.world_mut();
        let mut seats = world.resource_mut::<Seats>();
        (0..4).for_each(|i| seats.0[i].keyboard = i < people);
        let mut lobby = world.resource_mut::<Lobby>();
        lobby.choose(id);
        lobby.players = players;
        lobby.daytime = Daytime::ALL[number("TIME").unwrap_or(0) % 3];
    }
    s.act(UiAction::Start);
    (0..60).for_each(|_| s.run(0.05));
    s.act(UiAction::Begin);
    println!("montado");
    let mut frames = 0;
    let mut wanted: Vec<String> = std::env::var("AT").unwrap_or("5".into()).split(',').map(String::from).collect();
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
        let moment = world.get_resource::<tour_stage::Stage>().map(|x| x.moment()).or(world.get_resource::<duel_stage::Stage>().map(|x| x.moment())).or(world.get_resource::<jump_stage::Stage>().map(|x| x.moment()));
        let Some((t, over)) = moment else { continue };
        let name = match over {
            Some(e) if e > 1.6 => "final".to_string(),
            _ => format!("{}", t as u32),
        };
        if let Some(k) = wanted.iter().position(|w| *w == name) {
            wanted.remove(k);
            s.snap(&format!("{fly}-{people}-{name}"));
        }
    }
}

/// Lo que haría una persona apañada: se escribe encima de lo que diga el teclado.
fn ghost(mut controls: ResMut<Controls>, seats: Res<Seats>, tour: Option<Res<tour_stage::Stage>>, duel: Option<Res<duel_stage::Stage>>, jump: Option<Res<jump_stage::Stage>>, mut moves: MessageWriter<Move>) {
    for i in (0..4).filter(|i| seats.0[*i].keyboard) {
        let Some((lean, grip)) = tour.as_ref().and_then(|s| s.ghost(i)).or(duel.as_ref().and_then(|s| s.ghost(i))).or(jump.as_ref().and_then(|s| s.ghost(i))) else { continue };
        let c = &mut controls.0[i];
        if grip && !c.grip {
            moves.write(Move { seat: i, act: Act::Grab });
        }
        (c.lean, c.grip) = (lean, grip);
    }
}
