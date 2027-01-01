//! Partidas de esgrima con personas de mentira y cámara de verdad, para mirar lo que las capturas de
//! siempre no enseñan y medir si la hoja llega a donde pega:
//!
//! `SHOTS=/tmp/fotos PEOPLE=2 GAME=0 TIME=1 LEVEL=0 ONLY=aviso-1,golpe-2 cargo test people_with_swords -- --ignored --nocapture`
//!
//! `GAME`: 0 duelo, 1 cortes, 2, 3 y 4 los tres recorridos del asalto. Tomas: aviso, golpe, guardia,
//! agua, gana (duelo); flecha, tajo, mitades, campana, tarta, pelo (cortes); tramo, aviso, golpe, coco,
//! jefa, final (asalto).

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use super::arena::Arena;
use super::assault::Assault;
use super::rules::{mirror, nearest, way};
use super::slicing::Stall;
use super::{bout, cuts, onslaught};
use crate::avatar::AvatarAnim;
use crate::catalog::ActivityId;
use crate::motion::{Act, Move, Swing};
use crate::play::{Actor, Match, Phase};
use crate::shots::Studio;
use crate::state::*;
use crate::ui::UiAction;

#[test]
#[ignore]
fn people_with_swords() {
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<usize>().ok());
    let game = number("GAME").unwrap_or(0);
    let people = if game > 1 { 1 } else { number("PEOPLE").unwrap_or(1).clamp(0, 2) };
    let mut s = Studio::new();
    s.app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)));
    {
        let world = s.app.world_mut();
        let mut seats = world.resource_mut::<Seats>();
        (0..2).for_each(|i| seats.0[i].keyboard = i < people);
        let mut lobby = world.resource_mut::<Lobby>();
        lobby.choose([ActivityId::Duel, ActivityId::Cuts, ActivityId::Onslaught][game.min(2)]);
        lobby.players = if game > 1 { 1 } else { 2 };
        lobby.option = game.saturating_sub(2);
        lobby.difficulty = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard][number("LEVEL").unwrap_or(0) % 3];
        lobby.daytime = Daytime::ALL[number("TIME").unwrap_or(0) % 3];
    }
    s.act(UiAction::Start);
    (0..60).for_each(|_| s.run(0.05));
    s.act(UiAction::Begin);
    let wanted: Vec<String> = std::env::var("ONLY").unwrap_or("aviso-1".into()).split(',').map(String::from).collect();
    let mut taken: BTreeMap<String, u32> = default();
    let mut gaps: Vec<f32> = vec![];
    let (mut done, mut next, mut was) = (0, [0.0f32; 2], (0u32, 0u32, 0u32));
    let mut pelo = 0;
    let clock = std::time::Instant::now();
    while done < wanted.len() && clock.elapsed().as_secs() < number("SECS").unwrap_or(150) as u64 {
        s.run(0.05);
        let world = s.app.world_mut();
        if world.resource::<Match>().phase == Phase::Results {
            break;
        }
        let mut name: Option<String> = None;
        // Para ver a la jefa hay que llegar a ella.
        if wanted.iter().any(|w| w.starts_with("jefa")) && let Some(mut a) = world.get_resource_mut::<Assault>() && a.r.hearts > 0 { a.r.hearts = onslaught::HEARTS }
        let mut moves = vec![];
        let mut goal = [Vec3::ZERO; 2];
        let mut cut = |i: usize, now: f32, dir: u8, wait: f32| {
            if now > next[i] {
                next[i] = now + wait;
                let w = way(dir);
                moves.push(Move { seat: i, act: Act::Swing(Swing::new(0.8).side(w.x).lift(w.y)) });
            }
        };
        if let Some(a) = world.get_resource::<Arena>() {
            let (b, now) = (&a.b, a.b.clock);
            for i in 0..2 {
                let foe = &b.men[1 - i];
                goal[i] = Vec3::new(0.0, super::scene::DAIS + 1.12, foe.at);
                if i < people && b.stage == bout::Stage::Fight { cut(i, now, foe.guard.map_or((now * 7.0) as u8 % 8, |g| nearest(mirror(g))), 0.75 + 0.32 * i as f32) }
                if let bout::Move::Wind { at, .. } = b.men[i].doing && (0.24..0.27).contains(&(at - now)) { name = Some("aviso".into()) }
                if b.men[i].guard.is_some() && name.is_none() && (now * 2.0).fract() < 0.03 { name = Some("guardia".into()) }
            }
            let hits = (b.men[0].hits + b.men[1].hits, b.men[0].best_blocks + b.men[1].best_blocks, 0);
            if hits.0 > was.0 { name = Some("golpe".into()) }
            if let bout::Stage::Down(at) = b.stage {
                let left = at - now;
                let last = b.men.iter().any(|m| m.wins >= bout::WINS);
                if (if last { 0.50..0.517 } else { 1.30..1.317 }).contains(&left) { name = Some(if last { "gana".into() } else { "agua".into() }) }
                if ((if last { 2.75 } else { 1.95 })..(if last { 2.767 } else { 1.967 })).contains(&left) { name = Some("vuelo".into()) }
            }
            was = hits;
        } else if let Some(st) = world.get_resource::<Stall>() {
            let (t, now) = (&st.t, st.t.clock);
            goal = [Vec3::new(0.0, super::scene::DAIS + 0.85, 0.12); 2];
            if let cuts::Stage::Shown(since) = t.stage {
                let bell = t.thing == cuts::Thing::Bell;
                for i in 0..people {
                    if !bell && now - since > 0.45 + 0.1 * i as f32 { cut(i, now, t.dir, 0.5) }
                }
                if (0.18..0.20).contains(&(now - since)) { name = Some(if bell { "campana" } else if t.thing == cuts::Thing::Cake { "tarta" } else { "flecha" }.into()) }
            }
            let all = (t.men[0].cuts + t.men[1].cuts, 0, was.2);
            if all.0 > was.0 { was.2 = 1 } else if was.2 > 0 { was.2 += 1 }
            if was.2 == 2 { name = Some("tajo".into()) }
            if was.2 == 14 { name = Some("mitades".into()) }
            was.0 = all.0;
        } else if let Some(a) = world.get_resource::<Assault>() {
            let (r, now) = (&a.r, a.r.clock);
            use onslaught::{Doing, Kind, Stage};
            let near = r.foes.iter().filter(|f| !f.out()).min_by(|x, y| x.far.total_cmp(&y.far));
            if let Some(f) = near && f.far < 2.0 && r.stage == Stage::Fight { cut(0, now, f.guard.map_or(4, |g| nearest(mirror(g))), 0.40) }
            if r.boss().is_some_and(|b| b.far < 3.0) && now.fract() < 0.017 { name = Some("jefa".into()) }
            for f in &r.foes {
                match f.doing {
                    Doing::Wind { at, .. } if (0.2..0.217).contains(&(at - now)) => name = Some("aviso".into()),
                    Doing::Cut { at, .. } if f.kind == Kind::Thrower && (0.30..0.317).contains(&(at - now)) => name = Some("coco".into()),
                    Doing::Out(t) if (0.45..0.467).contains(&(now - t)) => name = Some("cae".into()),
                    _ => {}
                }
            }
            if r.level > was.1 { name = Some("tramo".into()) }
            if r.stage == Stage::Over && was.2 == 0 { was.2 = 1 } else if was.2 > 0 { was.2 += 1 }
            if was.2 == 90 { name = Some("final".into()) }
            was.1 = r.level;
        }
        let struck: Vec<(usize, f32)> = world.run_system_once(move |q: Query<(&Actor, &Transform, &AvatarAnim)>| {
            // De la hoja, el tercio de arriba: lo más cerca que pasa del blanco.
            q.iter().filter(|(.., a)| a.struck() && matches!(a.acting(), Some((crate::avatar::Action::Cut(_), _)))).map(|(i, t, a)| (i.0, (3..9).map(|k| t.transform_point(a.tip(crate::gear::RIGHT, k as f32 * 0.1)).distance(goal[i.0])).fold(9.0f32, f32::min))).collect::<Vec<_>>()
        }).unwrap();
        // En la repetición nadie se mueve por su cuenta y lo último se repetiría.
        if !s.app.world().resource::<crate::play::replay::Replay>().active() { gaps.extend(struck.iter().map(|s| s.1)) }
        s.app.world_mut().write_message_batch(moves);
        // El rótulo de quien llega tarde por poco, ya abierto.
        let late = s.app.world_mut().run_system_once(|q: Query<&Text>| q.iter().any(|t| t.0 == "¡Por un pelo!")).unwrap();
        pelo = if late { pelo + 1 } else { 0 };
        if pelo == 8 { name = Some("pelo".into()) }
        if let Some(name) = name {
            let k = taken.entry(name.clone()).or_default();
            *k += 1;
            let name = format!("{name}-{k}");
            if wanted.contains(&name) {
                done += 1;
                s.snap(&name);
            }
        }
    }
    gaps.sort_by(f32::total_cmp);
    if !gaps.is_empty() {
        println!("{} golpes, de la hoja al blanco {:.3} de mediana, {:.3} el 90 %", gaps.len(), gaps[gaps.len() / 2], gaps[gaps.len() * 9 / 10]);
    }
    println!("tomas vistas de la lista: {taken:?}");
}
