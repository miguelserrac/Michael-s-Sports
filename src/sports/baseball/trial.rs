//! Partidos con personas de mentira y cámara de verdad, para mirar el momento del golpe, cada
//! jugada y la pantalla partida. No corre sola:
//!
//! `SHOTS=/tmp/fotos PEOPLE=2 PLAYERS=2 TIME=2 ONLY=golpe-1,jugada-2 cargo test people_play_ball -- --ignored --nocapture`

use bevy::prelude::*;

use super::game::{Ballpark, Who};
use crate::avatar::{Action, AvatarAnim};
use crate::catalog::ActivityId;
use crate::motion::{Act, Move, Swing};
use crate::play::{Match, Phase, gauss, replay::Replay};
use crate::sports::trial::{Album, number, open};

#[test]
#[ignore]
fn people_play_ball() {
    let people = number("PEOPLE").unwrap_or(1).clamp(1, 4);
    let mut s = open(ActivityId::Baseball, number("PLAYERS").unwrap_or(2).max(people), people);
    let mut album = Album::new();
    let mut last = "";
    let mut again = 0;
    // Lo cerca que pasa el bate de la bola en cada golpe.
    let (mut tip, mut miss, mut swung): (Option<Vec3>, f32, String) = (None, 9.0, String::new());
    let mut last_ball = Vec3::ZERO;
    // La foto deja correr el juego sin mirar el bate.
    let (mut misses, mut posed): (Vec<f32>, bool) = (vec![], false);
    while album.open() {
        s.run(0.05);
        let world = s.app.world_mut();
        if world.resource::<Match>().phase == Phase::Results {
            break;
        }
        if world.resource::<Replay>().active() {
            again += 1;
            if [15, 70, 120].contains(&again) { album.offer(&mut s, "repeticion"); }
            continue;
        }
        again = 0;
        let Some(park) = world.get_resource::<Ballpark>() else { continue };
        let (now, swing) = park.glance();
        let (batter, pitcher, contact) = (park.batter, park.pitcher, park.contact());
        if now == "listos" && last != now && pitcher < people {
            world.write_message(Move { seat: pitcher, act: Act::Key(rand::random::<u8>() % 4) });
        }
        if now == "listo-ya" && last != now && pitcher < people {
            world.write_message(Move { seat: pitcher, act: Act::Throw(Swing { side: gauss(0.0, 0.5), lift: gauss(0.0, 0.5), ..Swing::new(0.8) }) });
        }
        if let Some((who, ball)) = contact {
            last_ball = ball;
            let mut q = world.query::<(&Who, &Transform, &AvatarAnim)>();
            let now = q.iter(world).find(|x| *x.0 == who).map(|(_, t, a)| t.transform_point(a.tip(Action::BatSwing.hand(), Action::BatSwing.reach())));
            if let (Some(a), Some(b)) = (tip, now) {
                let k = ((ball - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
                miss = miss.min(a.lerp(b, k).distance(ball));
            }
            if tip.is_none() { swung.clear() }
            swung += &format!(" {:?}/{:?}", q.iter(world).find(|x| *x.0 == who).and_then(|(.., a)| a.acting().map(|x| (x.0, (x.1 * 100.0) as i32))), now.map(|p| (p * 100.0).as_ivec3().to_array()));
            tip = now;
        } else if tip.take().is_some() {
            println!("el bate pasa a {miss:.2} m de la bola{}", if posed { " (con una foto en medio: no cuenta)" } else { "" });
            if !posed { misses.push(miss) }
            posed = false;
            if miss > 0.2 { println!("  batea {batter}, bola en {last_ball}:{swung}") }
            miss = 9.0;
        }
        if swing && batter < people {
            world.write_message(Move { seat: batter, act: Act::Swing(Swing { lift: gauss(0.15, 0.25), ..Swing::new(0.95) }) });
        }
        if now != last && !now.is_empty() {
            posed |= album.offer(&mut s, now) && matches!(now, "golpe" | "llega");
        }
        last = now;
    }
    assert!(misses.iter().all(|m| *m < 0.15), "el bate no toca la bola: {misses:?}");
}
