//! Combates con personas de mentira y cámara de verdad:
//!
//! `SHOTS=/tmp/fotos PEOPLE=2 TIME=1 LEVEL=0 ONLY=aviso-1,golpe-2 cargo test people_in_the_ring -- --ignored --nocapture`
//!
//! Tomas: aviso, golpe, guardia, esquiva, lona, cuenta, descanso, final, repeticion.

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use super::bout::{self, Stage};
use super::ring::Fight;
use crate::avatar::{Action, AvatarAnim};
use crate::catalog::ActivityId;
use crate::motion::{Act, Move, Swing};
use crate::play::{Actor, Match, Phase, replay::Replay};
use crate::shots::Studio;
use crate::state::*;
use crate::ui::UiAction;

#[test]
#[ignore]
fn people_in_the_ring() {
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<usize>().ok());
    let people = number("PEOPLE").unwrap_or(1).clamp(0, 2);
    let mut s = Studio::new();
    s.app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)));
    {
        let world = s.app.world_mut();
        let mut seats = world.resource_mut::<Seats>();
        (0..2).for_each(|i| seats.0[i].keyboard = i < people);
        let mut lobby = world.resource_mut::<Lobby>();
        lobby.choose(ActivityId::Boxing);
        lobby.players = 2;
        lobby.difficulty = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard][number("LEVEL").unwrap_or(0) % 3];
        lobby.daytime = Daytime::ALL[number("TIME").unwrap_or(0) % 3];
    }
    s.act(UiAction::Start);
    (0..60).for_each(|_| s.run(0.05));
    s.act(UiAction::Begin);
    let wanted: Vec<String> = std::env::var("ONLY").unwrap_or("aviso-1".into()).split(',').map(String::from).collect();
    let mut taken: BTreeMap<String, u32> = default();
    let mut gaps: BTreeMap<String, Vec<f32>> = default();
    let (mut done, mut next, mut was, mut over, mut again) = (0, [0.0f32; 2], 0, 0, 0);
    let clock = std::time::Instant::now();
    while done < wanted.len() && clock.elapsed().as_secs() < number("SECS").unwrap_or(150) as u64 {
        s.run(0.05);
        let world = s.app.world_mut();
        if world.resource::<Match>().phase == Phase::Results {
            break;
        }
        let mut name: Option<&str> = None;
        let mut moves = vec![];
        let mut goal = [(Vec3::ZERO, String::new()), (Vec3::ZERO, String::new())];
        if let Some(f) = world.get_resource::<Fight>() {
            let (b, now) = (&f.b, f.b.clock);
            for i in 0..2 {
                let m = &b.men[i];
                if let bout::Move::Punch { blow, .. } | bout::Move::Wind { blow, .. } = m.doing { goal[i] = (f.target(1 - i, blow.kind), blow.kind.title().into()) } else if let Some(k) = f.last[i] { goal[i] = (f.target(1 - i, k), k.title().into()) }
                let floor = matches!(b.stage, Stage::Floor { who, .. } if who == i);
                if i < people && now > next[i] && (m.stamina > 0.3 || floor) {
                    next[i] = now + if floor { 0.30 } else { 0.55 };
                    let k = (now * 5.0) as usize + i;
                    let swing = if b.men[1 - i].cover { Swing::new(0.8).lift(-0.8) } else { Swing::new(0.8).side([-1.0, 1.0, 1.0][k % 3]).lift([0.0, 0.0, 0.9, 0.0][k % 4]) };
                    moves.push(Move { seat: i, act: Act::Swing(swing) });
                }
                if m.lean != 0.0 && name.is_none() { name = Some("esquiva") }
                if m.cover && (now * 2.0).fract() < 0.03 { name = Some("guardia") }
                if let bout::Move::Wind { at, .. } = m.doing && (0.24..0.257).contains(&(at - now)) { name = Some("aviso") }
            }
            let hits = b.men[0].clean + b.men[1].clean;
            if hits > was { name = Some("golpe") }
            was = hits;
            match b.stage {
                Stage::Floor { since, .. } if (0.55..0.567).contains(&(now - since)) => name = Some("lona"),
                Stage::Floor { since, .. } if (3.0..3.017).contains(&(now - since)) => name = Some("cuenta"),
                Stage::Rest(at) if (2.0..2.017).contains(&(at - now)) => name = Some("descanso"),
                Stage::Over => {
                    over += 1;
                    if over == 100 { name = Some("final") }
                }
                _ => {}
            }
        }
        let aims: Vec<Vec3> = goal.iter().map(|g| g.0).collect();
        let struck: Vec<(usize, f32)> = world.run_system_once(move |q: Query<(&Actor, &Transform, &AvatarAnim)>| {
            q.iter().filter(|(.., a)| a.struck() && matches!(a.acting(), Some((Action::Jab(_) | Action::Hook(_) | Action::Uppercut(_), _)))).map(|(i, t, a)| (i.0, (0..2).map(|h| t.transform_point(a.fist(h).translation).distance(aims[i.0])).fold(9.0f32, f32::min))).collect::<Vec<_>>()
        }).unwrap();
        for (i, d) in struck {
            gaps.entry(goal[i].1.clone()).or_default().push(d);
        }
        let world = s.app.world_mut();
        if world.resource::<Replay>().active() {
            again += 1;
            if again % 60 == 30 { name = Some("repeticion") }
        }
        world.write_message_batch(moves);
        if let Some(name) = name {
            let k = taken.entry(name.into()).or_default();
            *k += 1;
            let name = format!("{name}-{k}");
            if wanted.contains(&name) {
                done += 1;
                s.snap(&name);
            }
        }
    }
    for (what, mut v) in gaps {
        v.sort_by(f32::total_cmp);
        println!("{what}: {} golpes, del guante al blanco {:.3} de mediana, {:.3} el 90 %", v.len(), v[v.len() / 2], v[v.len() * 9 / 10]);
    }
    println!("tomas vistas de la lista: {taken:?}");
}
