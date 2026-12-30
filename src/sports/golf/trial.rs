//! Partidas con personas de mentira y cámara de verdad, para mirar lo que las capturas de siempre no
//! enseñan: la línea de tiro, la rejilla, la tarjeta, las repeticiones… No corre sola:
//!
//! `SHOTS=/tmp/fotos HOLE=0 PEOPLE=1 PLAYERS=4 TIME=1 ONLY=apunta-1,putt-1 cargo test golfers -- --ignored --nocapture`
//!
//! Para en cuanto tiene las tomas pedidas o a los tres minutos de reloj. `ONLY=nada` solo mide.

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use super::round::{Round, Step};
use super::scene::BALL;
use crate::avatar::AvatarAnim;
use crate::catalog::ActivityId;
use crate::motion::{Act, Controls, Move, Swing};
use crate::play::{Actor, Match, Phase, replay::Replay};
use crate::shots::Studio;
use crate::state::*;
use crate::ui::UiAction;

#[test]
#[ignore]
fn golfers() {
    let var = |name: &str| std::env::var(name).ok();
    let number = |name: &str| var(name).and_then(|v| v.parse::<usize>().ok());
    let people = number("PEOPLE").unwrap_or(1);
    let wild = number("WILD").unwrap_or(0) as f32 / 100.0;
    let id = if var("DISC").is_some() { ActivityId::DiscGolf } else { ActivityId::Golf };
    let fps = number("FPS").unwrap_or(60) as f32;
    let mut s = Studio::new();
    s.app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / fps)));
    {
        let world = s.app.world_mut();
        let mut seats = world.resource_mut::<Seats>();
        (0..8).for_each(|i| seats.0[i].keyboard = i < people);
        let mut lobby = world.resource_mut::<Lobby>();
        lobby.choose(id);
        lobby.players = number("PLAYERS").unwrap_or(1).max(people);
        lobby.option = number("OPTION").unwrap_or(0);
        lobby.daytime = Daytime::ALL[number("TIME").unwrap_or(0) % 3];
        lobby.difficulty = Difficulty::ALL[number("LEVEL").unwrap_or(0) % 3];
    }
    s.act(UiAction::Start);
    (0..60).for_each(|_| s.run(0.05));
    s.act(UiAction::Begin);
    let mut taken: BTreeMap<String, u32> = default();
    let mut misses: Vec<(String, f32)> = vec![];
    let mut tip = Vec3::ZERO;
    let wanted: Vec<String> = var("ONLY").unwrap_or("apunta-1".into()).split(',').map(String::from).collect();
    let (mut done, mut last, mut mark, mut replaying) = (0, None, 0.0f32, 0);
    let clock = std::time::Instant::now();
    let mut played = 0.0f32;
    while done < wanted.len() && clock.elapsed().as_secs() < 180 {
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
        let turn = world.resource::<Match>().turn;
        let Some(r) = world.get_resource::<Round>() else { continue };
        let (step, t, need, putt) = (r.step, r.t, r.need, r.craft.putts(r.tool));
        let me = turn.filter(|i| *i < people);
        let hit = r.frame.world(r.balls.get(turn.unwrap_or(0)).copied().unwrap_or_default()) + Vec3::Y * BALL;
        let mid = (r.trace.time() * 0.5, r.trace.time() * 0.85);
        let head = r.craft.reach_of(r.tool);
        let tool = r.craft.tools()[r.tool];
        // Una toma por momento: al pasar por su instante.
        let kind = std::mem::discriminant(&step);
        if last != Some(kind) {
            (last, mark) = (Some(kind), 0.0);
        }
        let before = mark;
        mark = t;
        let at = |x: f32| before < x && t >= x;
        let mut name: Option<&str> = match step {
            Step::Present if at(1.3) => Some("hoyo"),
            Step::Aim if me.is_some() && at(1.5) => Some(if putt { "putt" } else { "apunta" }),
            Step::Aim if me.is_none() && at(0.8) => Some("cpu"),
            Step::Fly if at(0.12) => Some("golpe"),
            Step::Fly if at(mid.0) => Some(if putt { "rueda" } else { "vuelo" }),
            Step::Fly if at(mid.1) => Some(if putt { "llega" } else { "cae" }),
            Step::Look(_) if at(0.4) => Some("queda"),
            Step::Tally if at(1.2) => Some("tarjeta"),
            Step::Finale if at(1.8) => Some("final"),
            _ => None,
        };
        let mut moves = vec![];
        if let (Some(i), Step::Aim) = (me, step) {
            let draw = need * ((t - 0.8) / 0.7).clamp(0.0, 1.0);
            world.resource_mut::<Controls>().0[i].draw = draw;
            if t > 1.6 {
                world.resource_mut::<Controls>().0[i].draw = 0.0;
                let luck = |k: f32| ((played * k).sin() * 43758.5).fract();
                moves.push(Move { seat: i, act: Act::Swing(Swing::new(need * (1.0 + wild * luck(3.1))).spin(wild * 2.0 * luck(5.7))) });
            }
        }
        // ¿Pasa la cabeza del palo por la bola en el impacto?
        let now: Option<(Vec3, bool)> = world.run_system_once(move |q: Query<(&Actor, &Transform, &AvatarAnim)>| {
            q.iter().find(|(a, ..)| Some(a.0) == turn).map(|(_, t, m)| (t.transform_point(m.tip(crate::gear::RIGHT, head)), m.struck()))
        }).unwrap();
        if let Some((at, struck)) = now {
            if struck {
                // Entre un fotograma y otro la cabeza recorre un buen trecho: vale el camino.
                let k = ((hit - tip).dot(at - tip) / (at - tip).length_squared().max(1e-6)).clamp(0.0, 1.0);
                misses.push((tool.to_string(), hit.distance(tip.lerp(at, k))));
            }
            tip = at;
        }
        let world = s.app.world_mut();
        if world.resource::<Replay>().active() {
            replaying += 1;
            if replaying % 90 == 60 {
                name = Some("repeticion");
            }
        }
        world.write_message_batch(moves);
        if let Some(name) = name {
            let n = taken.entry(name.into()).or_default();
            *n += 1;
            let name = format!("{}{name}-{n}", if id == ActivityId::DiscGolf { "d-" } else { "" });
            if wanted.contains(&name) {
                done += 1;
                s.snap(&name);
            }
        }
    }
    println!("tomas: {taken:?}");
    for tool in misses.iter().map(|m| m.0.clone()).collect::<std::collections::BTreeSet<_>>() {
        let mut l: Vec<f32> = misses.iter().filter(|m| m.0 == tool).map(|m| m.1).collect();
        l.sort_by(f32::total_cmp);
        println!("{tool}: {} golpes, de la cabeza del palo a la bola {:.2} de mediana y {:.2} el peor", l.len(), l[l.len() / 2], l[l.len() - 1]);
    }
}
