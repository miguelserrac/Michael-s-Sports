//! Para las pruebas con personas de mentira de cada deporte: una partida de verdad, con cámara, y
//! fotos de momentos con nombre. Se eligen con `ONLY=momento-1,otro-3`.

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use crate::catalog::ActivityId;
use crate::shots::Studio;
use crate::state::*;
use crate::ui::UiAction;

/// Tomas pedidas y hechas.
pub struct Album {
    wanted: Vec<String>,
    taken: BTreeMap<String, u32>,
    clock: std::time::Instant,
    done: usize,
}

impl Album {
    pub fn new() -> Self {
        Self { wanted: std::env::var("ONLY").unwrap_or_default().split(',').map(String::from).collect(), taken: default(), clock: std::time::Instant::now(), done: 0 }
    }

    pub fn open(&self) -> bool {
        self.done < self.wanted.len() && self.clock.elapsed().as_secs() < 130
    }

    /// Hace la foto si es de las pedidas: la primera vez que pasa es `nombre-1`. Dice
    /// si la ha hecho, porque mientras tanto el juego sigue.
    pub fn offer(&mut self, s: &mut Studio, name: &str) -> bool {
        let n = self.taken.entry(name.into()).or_default();
        *n += 1;
        let name = format!("{name}-{n}");
        let wanted = self.wanted.contains(&name);
        if wanted {
            self.done += 1;
            s.snap(&name);
        }
        wanted
    }
}

pub fn number(name: &str) -> Option<usize> {
    std::env::var(name).ok().and_then(|v| v.parse().ok())
}

/// Una partida con las primeras `people` sillas ocupadas.
pub fn open(id: ActivityId, players: usize, people: usize) -> Studio {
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
