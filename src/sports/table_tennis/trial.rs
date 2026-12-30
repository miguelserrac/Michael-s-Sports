//! Partidas con personas de mentira y cámara de verdad, para mirar lo que las capturas de siempre no
//! enseñan (el aro, la pantalla partida, las repeticiones…) y medir si la pala pasa por la bola:
//!
//! `SHOTS=/tmp/fotos PEOPLE=2 GAME=1 TIME=1 ONLY=aro-1,peloteo-1 cargo test people_at_the_table -- --ignored --nocapture`
//!
//! `GAME=1` es el reto. Para en cuanto tiene las tomas o a los dos minutos; `ONLY=nada` solo mide.

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use super::duel::Duel;
use super::rally::Stage;
use super::returns::Drill;
use crate::avatar::AvatarAnim;
use crate::catalog::ActivityId;
use crate::motion::{Act, Move, Swing};
use crate::play::{Actor, Match, Phase, replay::Replay};
use crate::shots::Studio;
use crate::state::*;
use crate::ui::UiAction;

#[test]
#[ignore]
fn people_at_the_table() {
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<usize>().ok());
    let people = number("PEOPLE").unwrap_or(1).clamp(1, 2);
    let drill = number("GAME") == Some(1);
    let mut s = Studio::new();
    s.app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)));
    {
        let world = s.app.world_mut();
        let mut seats = world.resource_mut::<Seats>();
        (0..2).for_each(|i| seats.0[i].keyboard = i < people);
        let mut lobby = world.resource_mut::<Lobby>();
        lobby.choose(if drill { ActivityId::Returns } else { ActivityId::PingPong });
        lobby.players = if drill { people } else { 2 };
        lobby.option = 0;
        lobby.daytime = Daytime::ALL[number("TIME").unwrap_or(0) % 3];
    }
    s.act(UiAction::Start);
    (0..60).for_each(|_| s.run(0.05));
    s.act(UiAction::Begin);
    let mut taken: BTreeMap<String, u32> = default();
    let (mut swung, mut replaying, mut n) = ([false; 2], 0, 0usize);
    let mut misses: BTreeMap<String, Vec<f32>> = default();
    let wanted: Vec<String> = std::env::var("ONLY").unwrap_or("aro-1".into()).split(',').map(String::from).collect();
    let mut done = 0;
    let mut meets = [Vec3::ZERO; 2];
    let clock = std::time::Instant::now();
    while done < wanted.len() && clock.elapsed().as_secs() < 120 {
        s.run(0.05);
        let world = s.app.world_mut();
        if world.resource::<Match>().phase == Phase::Results {
            break;
        }
        let mut name: Option<&str> = None;
        let mut moves = vec![];
        // Cuánto falta, dónde está cada bola y si alguien espera para sacar.
        let mut left: [Option<f32>; 2] = [None; 2];
        let mut balls = [Vec3::ZERO; 2];
        if let Some(duel) = world.get_resource::<Duel>() {
            let r = &duel.r;
            left = std::array::from_fn(|i| r.countdown(i).map(|c| c.0));
            // En el instante del golpe la bola ya sale: se mide contra donde estaba.
            if let Some(d) = r.due { meets[d.who] = d.plan.at }
            balls = meets;
            match r.stage {
                Stage::Ready(t) if r.clock - t > 1.0 => {
                    if r.bodies[r.server()].human { name = Some("espera") }
                    moves.push(Move { seat: r.server(), act: Act::Swing(Swing::new(0.6)) });
                }
                Stage::Toss(t) if (0.40..0.42).contains(&(r.clock - t)) => name = Some("saque"),
                Stage::Live if r.strokes % 6 == 4 && (0.10..0.13).contains(&(r.ball.at.z.abs())) => name = Some("peloteo"),
                Stage::Dead(t) if (0.6..0.62).contains(&(t - r.clock)) => name = Some(if r.score.winner().is_some() { "ganador" } else { "punto" }),
                _ => {}
            }
        } else if let Some(d) = world.get_resource::<Drill>() {
            for (i, l) in d.lanes().enumerate() {
                left[i] = l.0.countdown().map(|c| c.0);
                if let Some(d) = l.0.due { meets[i] = d.plan.at + Vec3::X * l.1 }
                balls[i] = meets[i];
                if l.0.fed % 6 == 5 && l.0.ball.at.z.abs() < 0.05 { name = Some("bola") }
            }
        }
        for i in 0..people {
            match left[i] {
                Some(left) => {
                    if (0.20..0.23).contains(&left) { name = Some("aro") }
                    if left < [-0.06, 0.0, 0.05, 0.02][(n + i) % 4] && !swung[i] {
                        (swung[i], n) = (true, n + 1);
                        moves.push(Move { seat: i, act: Act::Swing(Swing::new(0.5 + 0.1 * (n % 7) as f32).lift([0.9, -0.9, 0.2][n % 3]).side([0.0, 0.2, 0.9][n % 3]).spin([-0.8, 0.8, 0.7, 0.0][n % 4])) });
                    }
                }
                None => swung[i] = false,
            }
        }
        let struck: Vec<(usize, Vec3, String)> = world.run_system_once(|q: Query<(&Actor, &Transform, &AvatarAnim)>| {
            q.iter().filter(|(.., a)| a.struck()).map(|(i, t, a)| (i.0, t.transform_point(a.tip(crate::gear::RIGHT, 0.15)), format!("{:?}", a.acting().map(|a| a.0)))).collect::<Vec<_>>()
        }).unwrap();
        for (i, tip, what) in struck {
            misses.entry(what).or_default().push(tip.distance(balls[i]));
        }
        let world = s.app.world_mut();
        if world.resource::<Replay>().active() {
            replaying += 1;
            if replaying % 60 == 30 { name = Some("repeticion") }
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
    for (what, mut v) in misses {
        v.sort_by(f32::total_cmp);
        println!("{what}: {} golpes, de la pala a la bola {:.3} de mediana, {:.3} el 90 %", v.len(), v[v.len() / 2], v[v.len() * 9 / 10]);
    }
}
