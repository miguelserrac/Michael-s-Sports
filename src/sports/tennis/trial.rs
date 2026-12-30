//! Partidas con personas de mentira y cámara de verdad, para mirar lo que las capturas de siempre
//! no enseñan: el aro, la pantalla partida, el cambio de lado, las repeticiones… No corre sola:
//!
//! `SHOTS=/tmp/fotos PEOPLE=2 OPTION=3 TIME=1 ONLY=aro-1,cambio-1 cargo test people_on_court -- --ignored --nocapture`
//!
//! Para en cuanto tiene las tomas pedidas o a los dos minutos de reloj. `ONLY=nada` solo mide.

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::camera::RenderTarget;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use super::doubles::Duel;
use super::rally::Stage;
use crate::avatar::AvatarAnim;
use crate::gear::{self, Held};
use crate::playtest::Playtest;
use crate::catalog::ActivityId;
use crate::motion::{Act, Move, Swing};
use crate::play::{Actor, Match, Phase, replay::Replay};
use crate::shots::Studio;
use crate::state::*;
use crate::ui::UiAction;
use crate::ui::scenery::MainCamera;

#[test]
#[ignore]
fn people_on_court() {
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<usize>().ok());
    let people = number("PEOPLE").unwrap_or(1).clamp(1, 4);
    let mut s = Studio::new();
    s.app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)));
    {
        let world = s.app.world_mut();
        let mut seats = world.resource_mut::<Seats>();
        (0..4).for_each(|i| seats.0[i].keyboard = i < people);
        let mut lobby = world.resource_mut::<Lobby>();
        lobby.choose(ActivityId::Tennis);
        lobby.players = 4;
        lobby.option = number("OPTION").unwrap_or(1);
        lobby.daytime = Daytime::ALL[number("TIME").unwrap_or(0) % 3];
    }
    s.act(UiAction::Start);
    (0..60).for_each(|_| s.run(0.05));
    s.act(UiAction::Begin);
    let mut taken: BTreeMap<String, u32> = default();
    let (mut swung, mut replaying) = ([false; 4], 0);
    let mut misses: BTreeMap<String, Vec<(Vec3, f32)>> = default();
    let (mut waited, mut last) = (0.0, None);
    let wanted: Vec<String> = std::env::var("ONLY").unwrap_or("aro-1".into()).split(',').map(String::from).collect();
    let mut done = 0;
    let clock = std::time::Instant::now();
    while done < wanted.len() && clock.elapsed().as_secs() < 120 {
        // Si toca un golpe, el fotograma cae justo en el impacto.
        let world = s.app.world_mut();
        let next = world.get_resource::<Duel>().and_then(|d| d.r.due.map(|due| due.when - d.r.clock)).filter(|t| (0.0..1.0 / 60.0).contains(t));
        world.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(next.map_or(1.0 / 60.0, |t| t + 0.0004))));
        s.run(0.05);
        let world = s.app.world_mut();
        if world.resource::<Match>().phase == Phase::Results {
            break;
        }
        let Some(duel) = world.get_resource::<Duel>() else { continue };
        let r = &duel.r;
        let mut moves = vec![];
        let mut name: Option<&str> = None;
        for i in 0..people {
            match r.countdown(i) {
                Some((left, _)) => {
                    if (0.30..0.34).contains(&left) {
                        name = Some(if matches!(r.stage, Stage::Toss(_)) { "lanzada" } else { "aro" });
                    }
                    let when = [-0.12, 0.0, 0.1, -0.02][(r.strokes as usize + i) % 4];
                    if left < when && !swung[i] {
                        swung[i] = true;
                        moves.push(Move { seat: i, act: Act::Swing(Swing::new(0.8).spin([-0.8, 0.1, 0.7][r.strokes as usize % 3])) });
                    }
                }
                None => swung[i] = false,
            }
        }
        if let Stage::Ready(t) = r.stage && r.clock - t > 1.0 {
            name = r.bodies[r.server].human.then_some("espera");
            moves.push(Move { seat: r.server, act: Act::Swing(Swing::new(0.5)) });
        }
        if r.stage == Stage::Live && r.strokes == 4 && r.ball.at.z.abs() < 2.0 {
            name = name.or(Some("peloteo"));
        }
        if r.stage == Stage::Change {
            waited += 1.0 / 60.0;
            if (1.6..1.63).contains(&waited) || (3.0..3.03).contains(&waited) {
                name = Some("cambio");
            }
        } else {
            waited = 0.0;
        }
        if r.stage != Stage::Over && matches!(r.stage, Stage::Dead(t) if (0.9..0.92).contains(&(t - r.clock))) {
            name = Some("punto");
        }
        if r.score.winner().is_some() && matches!(r.stage, Stage::Dead(t) if (0.5..0.52).contains(&(t - r.clock))) {
            name = Some("ganadores");
        }
        // ¿Pasa la raqueta por la bola en el impacto?
        let ball = r.ball.at;
        let struck: Vec<(usize, Vec3, String)> = world.run_system_once(move |q: Query<(&Actor, &Transform, &AvatarAnim)>| {
            q.iter().filter(|(.., a)| a.struck()).map(|(i, t, a)| (i.0, t.transform_point(a.tip(crate::gear::RIGHT, 0.47)), format!("{:?}", a.acting().map(|a| a.0)))).collect::<Vec<_>>()
        }).unwrap();
        for (_, tip, what) in struck {
            misses.entry(what).or_default().push((tip - ball, tip.y));
        }
        let world = s.app.world_mut();
        // El instante del golpe, de cerca.
        let duel = world.resource::<Duel>();
        if duel.hit != last && !world.resource::<Replay>().active() && let Some(h) = duel.hit {
            let n = taken.entry(format!("{:?}", h.stroke)).or_default();
            *n += 1;
            let name = format!("{:?}-{n}", h.stroke);
            if wanted.contains(&name) {
                done += 1;
                let feet = duel.r.bodies[h.who].at;
                let end = duel.r.end(h.who);
                let look = Vec3::new(feet.x, h.at.y * 0.4 + 0.6, feet.y);
                close_up(&mut s, &name, look + if h.at.y > 1.6 { Vec3::new(3.0, 0.5, -1.2) } else { Vec3::new(1.4, 0.5, -3.0) } * Vec3::new(end, 1.0, end), look);
            }
        }
        let world = s.app.world_mut();
        last = world.resource::<Duel>().hit;
        if world.resource::<Replay>().active() {
            replaying += 1;
            if replaying % 60 == 40 {
                name = Some("repeticion");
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
    for (what, v) in misses {
        // La mediana: los golpes al aire no cuentan para esto.
        let middle = |f: fn(&(Vec3, f32)) -> f32| { let mut l: Vec<f32> = v.iter().map(f).collect(); l.sort_by(f32::total_cmp); l[l.len() / 2] };
        println!("{what}: {} golpes, de la raqueta a la bola {:.2} de mediana ({:.2} a los lados, {:.2} en alto, {:.2} de fondo), altura {:.2}", v.len(), middle(|m| m.0.length()), middle(|m| m.0.x.abs()), middle(|m| m.0.y), middle(|m| m.0.z.abs()), middle(|m| m.1));
    }
}

/// Una foto con el tiempo parado y una cámara aparte.
fn close_up(s: &mut Studio, name: &str, eye: Vec3, look: Vec3) {
    let world = s.app.world_mut();
    world.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    let cam = world.run_system_once(move |mut commands: Commands, main: Single<&RenderTarget, With<MainCamera>>| {
        let lens = Projection::Perspective(PerspectiveProjection { fov: 0.75, ..default() });
        commands.spawn((Camera3d::default(), Camera { order: 5, ..default() }, main.clone(), lens, Tonemapping::AcesFitted, Transform::from_translation(eye).looking_at(look, Vec3::Y))).id()
    }).unwrap();
    s.snap(name);
    s.app.world_mut().despawn(cam);
}

/// El centro del cordaje pasa por la bola en el instante del golpe, en un partido entero con gente
/// y CPU de todas las tallas. Se mide con las transformaciones ya propagadas.
#[test]
fn rackets_meet_the_ball() {
    let mut g = Playtest::new().coarse(60.0);
    let mut all: BTreeMap<String, Vec<(f32, Vec3, f32, bool)>> = default();
    for people in [2, 4] {
        g.play(ActivityId::Tennis, 1, people, 4);
        let (mut was, mut last, mut swung): (Option<(f32, [Vec3; 4])>, _, _) = (None, None, [false; 4]);
        for _ in 0..60 * 150 {
            g.step();
            if g.phase() == Phase::Results {
                break;
            }
            let world = g.app.world_mut();
            if world.resource::<Replay>().active() || world.get_resource::<Duel>().is_none() {
                was = None;
                continue;
            }
            let heads: Vec<(usize, Vec3)> = world.run_system_once(|q: Query<(&Held, &GlobalTransform)>, who: Query<&Actor>| {
                q.iter().filter(|(h, _)| h.hand == Some(gear::RIGHT)).filter_map(|(h, t)| Some((who.get(h.by).ok()?.0, t.transform_point(Vec3::Y * 0.47)))).collect::<Vec<_>>()
            }).unwrap();
            let mut now = [Vec3::ZERO; 4];
            heads.into_iter().for_each(|(i, p)| now[i] = p);
            let r = &world.resource::<Duel>().r;
            let clock = r.clock;
            let hit = world.resource::<Duel>().hit;
            if hit != last && let (Some(h), Some((t, old))) = (hit, was) {
                let k = ((h.when - t) / (clock - t)).clamp(0.0, 1.0);
                let miss = old[h.who].lerp(now[h.who], k) - h.at;
                let b = &r.bodies[h.who];
                all.entry(format!("{:?}", h.stroke)).or_default().push((miss.length(), miss, h.at.distance(h.stroke.contact(b.at, r.end(h.who), b.tall)), b.human));
            }
            (last, was) = (hit, Some((clock, now)));
            let moves = drive(r, people, &mut swung);
            world.write_message_batch(moves);
        }
        g.act(UiAction::ExitToMenu);
    }
    for (what, v) in &all {
        let mean = v.iter().map(|m| m.0).sum::<f32>() / v.len() as f32;
        let worst = v.iter().max_by(|a, b| a.0.total_cmp(&b.0)).expect("hay golpes");
        println!("{what}: {} golpes, a {mean:.3} de media; el peor a {:.3} ({:.2}), con la bola a {:.2} de su sitio, persona: {}", v.len(), worst.0, worst.1, worst.2, worst.3);
        for m in v.iter().filter(|m| m.0 > 0.2) { println!("     {:.2} {:.2} {:.2} {}", m.0, m.1, m.2, m.3); }
    }
    for (what, v) in &all {
        let mean = v.iter().map(|m| m.0).sum::<f32>() / v.len() as f32;
        assert!(mean < 0.12 && v.iter().all(|m| m.0 < 0.25), "{what}: la raqueta no pasa por la bola");
    }
    assert!(all.len() == 6, "faltan golpes por ver: {:?}", all.keys());
}

/// Lo que hacen las personas de mentira: sacan al segundo y golpean, unas veces pronto y otras tarde.
fn drive(r: &super::rally::Rally, people: usize, swung: &mut [bool; 4]) -> Vec<Move> {
    let mut moves = vec![];
    for i in 0..people {
        match r.countdown(i) {
            Some((left, _)) => {
                let when = [-0.12, 0.0, 0.1, -0.02][(r.strokes as usize + i) % 4];
                if left < when && !swung[i] {
                    swung[i] = true;
                    moves.push(Move { seat: i, act: Act::Swing(Swing::new(0.8).spin([-0.8, 0.1, 0.7][r.strokes as usize % 3])) });
                }
            }
            None => swung[i] = false,
        }
    }
    if let Stage::Ready(t) = r.stage && r.clock - t > 1.0 {
        moves.push(Move { seat: r.server, act: Act::Swing(Swing::new(0.5)) });
    }
    moves
}
