//! Partidas con personas de mentira y cámara de verdad, para mirar lo que las capturas de siempre
//! no enseñan: el gesto, el balón en la mano, la racha… No corre sola:
//!
//! `SHOTS=/tmp/fotos PEOPLE=1 TIME=1 ONLY=tiro-1,racha-1 cargo test people_shoot_threes -- --ignored --nocapture`
//!
//! Para en cuanto tiene las tomas pedidas o a los dos minutos de reloj.

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use super::three_point::{Contest, Glance};
use crate::catalog::ActivityId;
use crate::motion::{Act, Move, Swing};
use crate::play::{Match, Phase, gauss};
use crate::shots::Studio;
use crate::state::*;
use crate::ui::UiAction;

/// Tomas pedidas y hechas.
struct Album {
    wanted: Vec<String>,
    taken: BTreeMap<String, u32>,
    clock: std::time::Instant,
    done: usize,
}

impl Album {
    fn new() -> Self {
        Self { wanted: std::env::var("ONLY").unwrap_or_default().split(',').map(String::from).collect(), taken: default(), clock: std::time::Instant::now(), done: 0 }
    }

    fn open(&self) -> bool {
        self.done < self.wanted.len() && self.clock.elapsed().as_secs() < 130
    }

    /// Hace la foto si es de las pedidas: la primera vez que pasa es `nombre-1`.
    fn offer(&mut self, s: &mut Studio, name: &str) {
        let n = self.taken.entry(name.into()).or_default();
        *n += 1;
        let name = format!("{name}-{n}");
        if self.wanted.contains(&name) {
            self.done += 1;
            s.snap(&name);
        }
    }
}

fn number(name: &str) -> Option<usize> {
    std::env::var(name).ok().and_then(|v| v.parse().ok())
}

/// Una partida con las primeras `people` sillas ocupadas.
fn open(id: ActivityId, players: usize, people: usize) -> Studio {
    let mut s = Studio::new();
    s.app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)));
    {
        let world = s.app.world_mut();
        let mut seats = world.resource_mut::<Seats>();
        (0..8).for_each(|i| seats.0[i].keyboard = i < people);
        let mut lobby = world.resource_mut::<Lobby>();
        lobby.choose(id);
        lobby.players = players;
        lobby.option = number("OPTION").unwrap_or(0);
        lobby.daytime = Daytime::ALL[number("TIME").unwrap_or(0) % 3];
    }
    s.act(UiAction::Start);
    (0..60).for_each(|_| s.run(0.05));
    s.act(UiAction::Begin);
    s
}

#[test]
#[ignore]
fn people_shoot_threes() {
    let people = number("PEOPLE").unwrap_or(1).clamp(1, 8);
    let mut s = open(ActivityId::ThreePoint, number("PLAYERS").unwrap_or(people).max(people), people);
    let mut album = Album::new();
    let mut last = Glance::Other;
    while album.open() {
        s.run(0.05);
        let world = s.app.world_mut();
        if world.resource::<Match>().phase == Phase::Results {
            break;
        }
        let turn = world.resource::<Match>().turn;
        let Some(contest) = world.get_resource::<Contest>() else { continue };
        let now = contest.glance();
        let changed = now != last;
        last = now;
        if let Some(i) = turn.filter(|i| *i < people) {
            let act = match now {
                Glance::Free if changed => Some(Act::Grab),
                Glance::Aimed if changed => Some(Act::Throw(Swing { power: 0.75 + gauss(0.0, 0.10), side: gauss(0.0, 0.10), lift: 0.7, spin: 0.0, ago: 0.0 })),
                _ => None,
            };
            if let Some(act) = act {
                world.write_message(Move { seat: i, act });
            }
        }
        if changed && now != Glance::Other {
            album.offer(&mut s, now.name());
        }
    }
}
