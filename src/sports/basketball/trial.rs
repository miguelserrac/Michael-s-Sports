//! Partidas con personas de mentira y cámara de verdad, para mirar lo que las capturas de siempre
//! no enseñan: el gesto, el balón en la mano, la racha… No corre sola:
//!
//! `SHOTS=/tmp/fotos PEOPLE=1 TIME=1 ONLY=tiro-1,racha-1 cargo test people_shoot_threes -- --ignored --nocapture`
//!
//! Para en cuanto tiene las tomas pedidas o a los dos minutos de reloj.

use super::streetball::Scrap;
use super::three_point::{Contest, Glance};
use crate::catalog::ActivityId;
use crate::motion::{Act, Move, Swing};
use crate::play::{Match, Phase, gauss};
use crate::sports::trial::{Album, number, open};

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

/// Empatan en cabeza: tiran otro carro cada uno, y solo ellos, hasta que alguien gana o se acaban las
/// rondas. Acaba pronto y se explica en la tabla.
#[test]
fn a_tie_is_played_off() {
    use crate::playtest::Playtest;
    use crate::ui::UiAction;
    let mut g = Playtest::new();
    g.play(ActivityId::ThreePoint, 0, 1, 3);
    (0..400).for_each(|_| g.step());
    g.app.world_mut().resource_mut::<Contest>().level(&[14, 9, 14]);
    let mut turns = vec![];
    let mut steps = 0;
    while g.phase() != Phase::Results {
        g.step();
        steps += 1;
        assert!(steps < 30 * 150, "el desempate no acaba");
        let turn = g.app.world().resource::<Match>().turn;
        if turn.is_some() && turns.last() != Some(&turn) {
            turns.push(turn);
        }
    }
    let game = g.app.world().resource::<Match>();
    assert!(turns.iter().filter(|t| **t == Some(2)).count() >= 1 && turns.len() <= 2 * 3 + 1, "{turns:?}");
    assert!(!turns[1..].contains(&Some(1)), "{turns:?}");
    let r = &game.reports;
    assert!(r[0].detail.contains("en el desempate") && r[2].detail.contains("en el desempate") && !r[1].detail.contains("desempate"), "{r:?}");
    assert_eq!((r[0].mark, r[1].place), (Some(14.0), 3), "la marca es la del minuto");
    assert!(r[0].place == 1 || r[2].place == 1);
    g.act(UiAction::ExitToMenu);
}

/// `SHOTS=/tmp/fotos PEOPLE=2 ONLY=mate-1,pase-3,fin-1 cargo test people_play_street -- --ignored --nocapture`
#[test]
#[ignore]
fn people_play_street() {
    let people = number("PEOPLE").unwrap_or(1).clamp(1, 4);
    let mut s = open(ActivityId::Streetball, 6, people);
    let mut album = Album::new();
    let mut last = "";
    while album.open() {
        s.run(0.05);
        let world = s.app.world_mut();
        if world.resource::<Match>().phase == Phase::Results {
            break;
        }
        let Some(c) = world.get_resource::<Scrap>() else { continue };
        let now = c.glance();
        let ready: Vec<usize> = (0..people).filter(|i| c.s.may_shoot(*i) && c.s.cover(*i) < 0.4 && c.s.keep > 0.6).collect();
        for seat in ready {
            world.write_message(Move { seat, act: Act::Throw(Swing { lift: 0.7, ..Swing::new(0.75 + gauss(0.0, 0.08)) }) });
        }
        if now != last && !now.is_empty() {
            album.offer(&mut s, now);
        }
        last = now;
    }
}
