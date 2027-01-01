//! La partida de siempre, de diez entradas o más corta si hay mucha gente, en dos pistas para que
//! nadie espere a la máquina.

use bevy::prelude::*;

use super::alley::{self, Fixture, LANES};
use super::lane;
use super::physics::World;
use super::rules::{Sheet, WHOLE, frames};
use super::stage::{Event, Feel, Hall, Outcome, Rig, Setup, Stage};
use super::throw::{self, Planner};
use crate::audio::{Sfx, sfx};
use crate::geo::*;
use crate::kit::Kit;
use crate::play::hud::{Frames, Piece};
use crate::play::{Match, Report, fx, gauss, leaders, rank, untie};
use crate::state::*;
use crate::ui::scenery::CameraRig;

#[derive(Resource)]
pub struct Ten {
    sheets: Vec<Sheet>,
    /// Plenos seguidos de cada uno.
    row: Vec<u32>,
    planner: Planner,
    /// Bolas desde la última repetición.
    since: usize,
    /// Repetición pedida, para cuando se paren los bolos.
    again: bool,
    /// Entrada de la última bola.
    frame: usize,
    /// Segundos de despedida, con quien va a ganar.
    end: Option<f32>,
}

pub fn setup(mut kit: Kit, session: Res<Session>, mut game: ResMut<Match>, mut rig: ResMut<CameraRig>, mut fixed: Query<(&Fixture, &mut Visibility)>) {
    alley::clear(&mut fixed, Some(Fixture::Pins));
    let lanes = LANES.map(|x| {
        let mut world = World::new(throw::classic());
        world.rack(&lane::ten());
        Rig { x, world, light: false }
    }).into();
    let stage = Stage::new(&mut kit, &session, Setup { lanes, feel: Feel::CLASSIC, table: true, half: lane::HALF });
    alley::overview(&mut rig);
    kit.commands.insert_resource(stage);
    let n = session.len();
    let of = frames(game.option, n);
    // Con menos entradas no se compite por la marca de la partida entera.
    game.part = (of < WHOLE).then_some(of as f32 / WHOLE as f32);
    kit.commands.insert_resource(Ten { sheets: vec![Sheet::new(of); n], row: vec![0; n], planner: default(), since: 99, again: false, frame: 0, end: None });
}

pub fn play(mut h: Hall, mut stage: ResMut<Stage>, mut b: ResMut<Ten>) {
    let n = h.court.n();
    if let Some(t) = b.end {
        b.end = Some(t - h.court.dt());
        stage.run(&mut h, "");
        if t <= 0.0 {
            h.court.finish(reports(&b.sheets));
        }
        return;
    }
    if h.court.game.turn.is_none() {
        stage.invite(&mut h.court, 0, 0);
    }
    let me = h.court.game.turn.unwrap_or(0);
    if stage.aiming() && stage.plan.is_none() && h.court.bot(me) {
        let p = h.court.prowess(me);
        if let Some(l) = b.planner.think(stage.lane(), me) {
            stage.plan = Some(throw::slip(l, p, std::array::from_fn(|_| gauss(0.0, 1.0))));
        }
    }
    let (frame, up) = b.sheets[me].next();
    let tip = if up == 10 { h.court.say(me, "Balancea y suelta", "Desliza hacia arriba") } else { "Tira los que quedan" };
    match stage.run(&mut h, tip) {
        Some(Event::Thrown(l)) => facts(&mut h, l.speed, l.spin),
        Some(Event::Done(r)) => {
            b.frame = frame;
            score(&mut h, &mut stage, &mut b, me, r);
        }
        None => {}
    }
    show(&mut h, &b, me);
    h.court.hud.hint = stage.nudge(&h.court);
    if !stage.resting() {
        return;
    }
    if std::mem::take(&mut b.again) {
        stage.again(&mut h, 2.4);
        return;
    }
    // Sigue el mismo o pasa al siguiente, que tira en la otra pista mientras esta se recoge.
    let (now, left) = b.sheets[me].next();
    let on = stage.on;
    b.planner = default();
    if now == b.frame && !b.sheets[me].done() {
        stage.collect(on, left < 10);
        stage.invite(&mut h.court, me, on);
        return;
    }
    stage.collect(on, false);
    match (1..=n).map(|k| (me + k) % n).find(|i| !b.sheets[*i].done()) {
        Some(next) => {
            stage.calm(&mut h);
            stage.invite(&mut h.court, next, 1 - on);
        }
        None => {
            b.end = Some(2.6);
            let won = leaders(&reports(&b.sheets));
            stage.farewell(&mut h, won[0]);
            h.court.hail(won);
        }
    }
}

/// Con los mismos puntos, gana quien ha hecho más plenos.
fn reports(sheets: &[Sheet]) -> Vec<Report> {
    let marks: Vec<_> = sheets.iter().map(|s| Some(s.score() as f32)).collect();
    let mut v = rank(&marks, false, |i| brief(sheets.len(), sheets[i].summary()));
    untie(&mut v, |i| sheets[i].marks().0, |i| format!("desempata con {}", fulls(sheets[i].marks().0)));
    v
}

pub fn fulls(n: usize) -> String {
    if n == 1 { "1 pleno".into() } else { format!("{n} plenos") }
}

/// Con muchos en la tabla final solo cabe la cifra.
pub fn brief(n: usize, detail: String) -> String {
    if n > 4 { detail.split(',').next().unwrap_or_default().into() } else { detail }
}

/// Velocidad y efecto, para que se vea que cada cosa cuenta.
pub fn facts(h: &mut Hall, speed: f32, spin: f32) {
    let spin = match (spin * 100.0).round() as i32 {
        -4..=4 => "Recta".to_string(),
        s if s < 0 => format!("{} % a la izquierda", -s),
        s => format!("{s} % a la derecha"),
    };
    h.court.hud.facts = vec![("Velocidad", format!("{:.0} km/h", throw::kmh(speed))), ("Efecto", spin)];
}

fn score(h: &mut Hall, stage: &mut Stage, b: &mut Ten, me: usize, r: Outcome) {
    let (_, up) = b.sheets[me].next();
    let down = r.down.min(up as usize) as u8;
    let wide = up < 10 && split(stage.lane().world.pins.iter().filter(|p| !p.gone()).map(|p| p.spot));
    b.sheets[me].roll(down);
    b.since += 1;
    h.court.stat(me, "pins", down as f32);
    let (strike, spare) = (up == 10 && down == 10, up < 10 && down == up);
    let quiet = b.since > 3 + 2 * h.court.n();
    if strike {
        b.row[me] += 1;
        h.court.stat(me, "strikes", 1.0);
        h.court.best(me, "strikes_row", b.row[me] as f32);
        let text = match b.row[me] { 1 => "¡Pleno!".into(), 2 => "¡Doblete!".into(), 3 => "¡Triplete!".into(), k => format!("¡{k} seguidos!") };
        fx::shout(&mut h.kit.commands, &text, hex(0xffb800), 1.3);
        if b.row[me] > 1 { sfx(&mut h.kit.commands, Sfx::Fanfare) }
    } else {
        // En la segunda bola de una entrada no hay pleno que cortar.
        if up == 10 { b.row[me] = 0 }
        if spare {
            h.court.stat(me, "spares", 1.0);
            fx::shout(&mut h.kit.commands, if wide { "¡Vaya semipleno!" } else { "¡Semipleno!" }, hex(0x2fb5b0), 1.1);
        } else if r.gutter {
            fx::shout(&mut h.kit.commands, "Canalón", hex(0x8794a8), 0.8);
        }
    }
    if (strike || spare && wide) && quiet {
        (b.since, b.again) = (0, true);
    }
}

/// Bolos separados, con hueco en medio: un semipleno de los difíciles.
fn split(left: impl Iterator<Item = Vec2>) -> bool {
    let mut x: Vec<f32> = left.map(|p| p.x).collect();
    x.sort_by(f32::total_cmp);
    x.windows(2).any(|w| w[1] - w[0] > lane::GAP * 1.2)
}

/// Marcador: la hoja de quien tira arriba (o la de todos, si caben) y los puntos en las tarjetas.
fn show(h: &mut Hall, b: &Ten, me: usize) {
    let n = h.court.n();
    for i in 0..n {
        h.court.hud.scores[i] = b.sheets[i].so_far().to_string();
        h.court.hud.notes[i] = if b.row[i] > 1 { format!("{} plenos", b.row[i]) } else { String::new() };
    }
    let who: Vec<usize> = if n < 3 { (0..n).collect() } else { vec![me] };
    let rows: Vec<Frames> = who.iter().map(|&i| {
        let s = &b.sheets[i];
        let totals = s.totals();
        Frames { player: i, rolls: s.cells(), totals: (0..s.of()).map(|k| totals.get(k).map(|v| *v as u32)).collect(), now: (i == me && !s.done()).then(|| s.next().0) }
    }).collect();
    let high = 8.0 + 64.0 * rows.len() as f32;
    let wide = 295.0 + 65.0 * (b.sheets[me].of() as f32 - 1.0);
    h.court.hud.put("hoja", 0, Rect::new(256.0, 10.0, 256.0 + wide, 10.0 + high), Piece::Sheet(rows));
}
