//! Partidos con personas de mentira y cámara de verdad, para mirar el momento del golpe, cada
//! jugada y la pantalla partida. No corre sola:
//!
//! `SHOTS=/tmp/fotos PEOPLE=2 PLAYERS=2 TIME=2 ONLY=golpe-1,jugada-2 cargo test people_play_ball -- --ignored --nocapture`

use super::game::Ballpark;
use crate::catalog::ActivityId;
use crate::motion::{Act, Move, Swing};
use crate::play::{Match, Phase, gauss};
use crate::sports::trial::{Album, number, open};

#[test]
#[ignore]
fn people_play_ball() {
    let people = number("PEOPLE").unwrap_or(1).clamp(1, 4);
    let mut s = open(ActivityId::Baseball, number("PLAYERS").unwrap_or(2).max(people), people);
    let mut album = Album::new();
    let mut last = "";
    while album.open() {
        s.run(0.05);
        let world = s.app.world_mut();
        if world.resource::<Match>().phase == Phase::Results {
            break;
        }
        let Some(park) = world.get_resource::<Ballpark>() else { continue };
        let (now, swing) = park.glance();
        let (batter, pitcher) = (park.batter, park.pitcher);
        if now == "listos" && last != now && pitcher < people {
            world.write_message(Move { seat: pitcher, act: Act::Key(rand::random::<u8>() % 4) });
        }
        if now == "listo-ya" && last != now && pitcher < people {
            world.write_message(Move { seat: pitcher, act: Act::Throw(Swing { side: gauss(0.0, 0.5), lift: gauss(0.0, 0.5), ..Swing::new(0.8) }) });
        }
        if swing && batter < people {
            world.write_message(Move { seat: batter, act: Act::Swing(Swing { lift: gauss(0.15, 0.25), ..Swing::new(0.95) }) });
        }
        if now != last && !now.is_empty() {
            album.offer(&mut s, now);
        }
        last = now;
    }
}
