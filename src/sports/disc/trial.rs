//! Partidas con Kiko con personas de mentira, para mirar momentos con nombre. No corre sola:
//!
//! `SHOTS=/tmp/fotos PEOPLE=1 PLAYERS=4 TIME=1 ONLY=k-apunta-1,k-coge-1 cargo test dog_days -- --ignored --nocapture`

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use super::kiko::{Round, Step};
use super::rules::Grab;
use crate::catalog::ActivityId;
use crate::motion::{Act, Controls, Move, Swing};
use crate::play::{Match, Phase};
use crate::shots::Studio;
use crate::state::*;
use crate::ui::UiAction;

#[test]
#[ignore]
fn dog_days() {
    let var = |name: &str| std::env::var(name).ok();
    let number = |name: &str| var(name).and_then(|v| v.parse::<usize>().ok());
    let people = number("PEOPLE").unwrap_or(1);
    let wild = number("WILD").unwrap_or(0) as f32 / 100.0;
    // `HIGH=1`: siempre alto, a ver si sale el supersalto.
    let high = number("HIGH").unwrap_or(0) as f32;
    let fps = number("FPS").unwrap_or(60) as f32;
    let mut s = Studio::new();
    s.app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / fps)));
    {
        let world = s.app.world_mut();
        let mut seats = world.resource_mut::<Seats>();
        (0..8).for_each(|i| seats.0[i].keyboard = i < people);
        let mut lobby = world.resource_mut::<Lobby>();
        lobby.choose(ActivityId::DiscDog);
        lobby.players = number("PLAYERS").unwrap_or(1).max(people);
        lobby.daytime = Daytime::ALL[number("TIME").unwrap_or(0) % 3];
        lobby.difficulty = Difficulty::ALL[number("LEVEL").unwrap_or(0) % 3];
    }
    s.act(UiAction::Start);
    (0..60).for_each(|_| s.run(0.05));
    s.act(UiAction::Begin);
    let wanted: Vec<String> = var("ONLY").unwrap_or("k-apunta-1".into()).split(',').map(String::from).collect();
    let mut taken: BTreeMap<String, u32> = default();
    let (mut done, mut last, mut mark, mut played) = (0, None, 0.0f32, 0.0f32);
    let clock = std::time::Instant::now();
    while done < wanted.len() && clock.elapsed().as_secs() < 150 {
        s.run(0.05); // un fotograma
        let world = s.app.world_mut();
        if world.resource::<Match>().phase == Phase::Results {
            println!("acabada en {:.1} min de juego", played / 60.0);
            break;
        }
        if world.resource::<Match>().phase != Phase::Play {
            continue;
        }
        played += 1.0 / fps;
        let me = world.resource::<Match>().turn.filter(|i| *i < people);
        let Some(r) = world.get_resource::<Round>() else { continue };
        let (step, t, need, when, how) = (r.step, r.t, r.need, r.chase.when, r.chase.how);
        let kind = std::mem::discriminant(&step);
        if last != Some(kind) {
            (last, mark) = (Some(kind), 0.0);
        }
        let before = mark;
        mark = t;
        let at = |x: f32| before < x && t >= x;
        let name: Option<&str> = match step {
            Step::Arrive if at(0.6) => Some("k-kiko"),
            Step::Arrive if at(2.2) => Some("k-prado"),
            Step::Walk if at(0.25) => Some("k-vuelve"),
            Step::Aim if me.is_some() && at(1.5) => Some("k-apunta"),
            Step::Fly if at(0.10) => Some("k-suelta"),
            Step::Fly if at(when * 0.5) => Some("k-vuelo"),
            Step::Fly if at(when - 0.12) => Some(if how == Grab::Super { "k-super" } else { "k-salta" }),
            Step::Show(_) if at(0.18) => Some(if how == Grab::Super { "k-voltereta" } else { "k-coge" }),
            Step::Show(_) if at(0.9) => Some("k-trae"),
            Step::Finale if at(1.8) => Some("k-final"),
            _ => None,
        };
        let mut moves = vec![];
        if let (Some(i), Step::Aim) = (me, step) {
            let draw = need * ((t - 0.8) / 0.7).clamp(0.0, 1.0);
            world.resource_mut::<Controls>().0[i].draw = draw;
            if t > 1.6 {
                world.resource_mut::<Controls>().0[i].draw = 0.0;
                let luck = |k: f32| ((played * k).sin() * 43758.5).fract();
                moves.push(Move { seat: i, act: Act::Throw(Swing::new(need * (1.0 + 0.1 * high + wild * luck(3.1))).spin(wild * 2.0 * luck(5.7)).lift(high)) });
            }
        }
        world.write_message_batch(moves);
        if let Some(name) = name {
            let n = taken.entry(name.into()).or_default();
            *n += 1;
            let name = format!("{name}-{n}");
            if wanted.contains(&name) {
                done += 1;
                s.snap(&name);
            }
        }
    }
    println!("tomas: {taken:?}");
    if let Some(r) = s.app.world().get_resource::<Round>() {
        println!("puntos: {:?}", r.cards);
    }
}
