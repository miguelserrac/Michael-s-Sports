//! Efecto y obstáculos: diez pistas distintas, dos bolas en cada una.

use bevy::prelude::*;

use super::alley::{self, Fixture, LIFT};
use super::courses::Course;
use super::lane::LANE;
use super::physics::{Launch, World};
use super::stage::{Event, Feel, Hall, Outcome, Rig, Setup, Stage};
use super::{ten, throw};
use crate::audio::{Sfx, sfx};
use crate::geo::*;
use crate::kit::Kit;
use crate::play::{Report, fx, gauss, leaders, rank, untie};
use crate::state::*;
use crate::ui::scenery::CameraRig;

/// Segundos del plano que presenta cada pista.
const SHOW: f32 = 3.4;

/// Puntos de una pista: 20 si caen todos a la primera, 15 si caen entre las dos y, si no, los
/// bolos que hayan caído.
pub fn points(balls: &[usize]) -> u32 {
    match balls {
        [10, ..] => 20,
        [a, b, ..] if a + b >= 10 => 15,
        _ => balls.iter().sum::<usize>() as u32,
    }
}

#[derive(Resource)]
pub struct Tricks {
    at: usize,
    /// Puntos de cada uno en cada pista.
    marks: Vec<Vec<u32>>,
    /// Bolas de quien tiene el turno.
    balls: Vec<usize>,
    /// ¿Ha rozado algo en esta pista?
    bumped: bool,
    /// Lo que hay montado en la pista.
    scenery: Vec<Entity>,
    show: Option<f32>,
    tried: Vec<(Launch, usize)>,
    since: usize,
    again: bool,
    end: Option<f32>,
}

impl Tricks {
    fn sum(&self, i: usize) -> u32 {
        self.marks[i].iter().sum()
    }

    /// Con los mismos puntos, gana quien ha hecho más plenos.
    fn reports(&self) -> Vec<Report> {
        let n = self.marks.len();
        let full = |i: usize| self.marks[i].iter().filter(|m| **m == 20).count();
        let marks: Vec<_> = (0..n).map(|i| Some(self.sum(i) as f32)).collect();
        let mut v = rank(&marks, false, |i| ten::brief(n, format!("{} puntos, {}", self.sum(i), ten::fulls(full(i)))));
        untie(&mut v, full, |i| format!("desempata con {}", ten::fulls(full(i))));
        v
    }

    fn course(&self) -> Course {
        Course::ALL[self.at.min(9)]
    }
}

pub fn setup(mut kit: Kit, session: Res<Session>, mut rig: ResMut<CameraRig>, mut fixed: Query<(&Fixture, &mut Visibility)>) {
    alley::clear(&mut fixed, Some(Fixture::Lanes));
    let c = Course::ALL[0];
    let stage = Stage::new(&mut kit, &session, Setup { lanes: vec![Rig { x: 0.0, world: c.world(), light: false }], feel: Feel::TRICKS, table: true, half: super::courses::HALF });
    let scenery = build(&mut kit, &stage, c);
    let back = alley::backdrop(&mut kit);
    kit.adopt(stage.root(), &[back]);
    alley::overview(&mut rig);
    kit.commands.insert_resource(stage);
    let n = session.len();
    kit.commands.insert_resource(Tricks { at: 0, marks: vec![vec![]; n], balls: vec![], bumped: false, scenery, show: None, tried: vec![], since: 99, again: false, end: None });
}

/// Monta la parte fija de una pista.
fn build(kit: &mut Kit, stage: &Stage, c: Course) -> Vec<Entity> {
    let mesh = kit.cached_kind("pista de obstáculos", c as usize, || alley::course(c));
    let toy = kit.mats.toy.clone();
    let mut out = vec![kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), Transform::from_xyz(0.0, LIFT, 0.0))).id()];
    if let Some((half, z)) = alley::wet(c) {
        let e = alley::pond(kit, half);
        kit.commands.entity(e).insert(Transform::from_xyz(0.0, LIFT - 0.14, z));
        out.push(e);
    }
    kit.adopt(stage.root(), &out);
    out
}

/// El camino largo de la última pista, por debajo del piso de arriba.
fn tunnel(at: Vec3) -> bool {
    Course::Floors.by_the_back(at)
}

/// Vuelo de presentación: de los bolos a la línea de tiro.
fn present(h: &mut Hall, c: Course, at: usize) {
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, LIFT + y, z);
    let path = vec![
        (v(1.7, 1.5, -LANE + 3.2), v(0.0, 0.3, -LANE - 0.4), 0.72),
        (v(2.5, 2.5, -11.5), v(0.0, 0.4, -9.0), 0.80),
        (v(1.9, 3.1, -1.5), v(0.0, 0.2, -9.5), 0.78),
        (v(0.62, 2.15, 4.95), v(0.0, -0.35, -8.0), 0.70),
    ];
    h.rig.fly(path, SHOW);
    fx::shout(&mut h.kit.commands, c.title(), hex(0xff7a66), 0.9);
    sfx(&mut h.kit.commands, if at == 9 { Sfx::Challenge } else { Sfx::Whoosh });
}

pub fn play(mut h: Hall, mut stage: ResMut<Stage>, mut b: ResMut<Tricks>) {
    let n = h.court.n();
    let dt = h.court.dt();
    if let Some(t) = b.end {
        b.end = Some(t - dt);
        stage.run(&mut h, "");
        if t <= 0.0 {
            h.court.finish(b.reports());
        }
        return;
    }
    let c = b.course();
    if h.court.game.turn.is_none() && b.show.is_none() {
        present(&mut h, c, b.at);
        b.show = Some(SHOW);
    }
    if let Some(t) = b.show {
        stage.run(&mut h, "");
        b.show = Some(t - dt).filter(|t| *t > 0.0 && !(stage.pressed && *t < SHOW - 0.4));
        show(&mut h, &b, n, true);
        for i in 0..n {
            h.court.watch(i, c.title(), c.hint());
        }
        if b.show.is_none() {
            stage.invite(&mut h.court, 0, 0);
        }
        return;
    }
    let me = h.court.game.turn.unwrap_or(0);
    if stage.aiming() && stage.plan.is_none() && h.court.bot(me) && !stage.lane().sweeping() {
        let p = h.court.prowess(me);
        let ripe = stage.ripe();
        stage.plan = think(c, &stage.lane().world, &mut b.tried, ripe).map(|l| fumble(l, p, std::array::from_fn(|_| gauss(0.0, 1.0))));
    }
    match stage.run(&mut h, c.hint()) {
        Some(Event::Thrown(l)) => {
            ten::facts(&mut h, l.speed, l.spin);
            if l.spin.abs() > 0.5 {
                h.court.stat(me, "curves", 1.0);
            }
        }
        Some(Event::Done(r)) => score(&mut h, &mut b, me, c, r),
        None => {}
    }
    show(&mut h, &b, n, stage.aiming());
    if !stage.resting() {
        return;
    }
    if std::mem::take(&mut b.again) {
        stage.again(&mut h, 2.6);
        return;
    }
    b.tried.clear();
    if b.balls.len() == 1 && b.balls[0] < 10 {
        stage.collect(0, true);
        stage.invite(&mut h.court, me, 0);
        return;
    }
    // Fin del turno: se apuntan los puntos y pasa el siguiente, o se monta otra pista.
    let balls = std::mem::take(&mut b.balls);
    b.marks[me].push(points(&balls));
    if !std::mem::take(&mut b.bumped) && balls.iter().sum::<usize>() >= 5 {
        h.court.stat(me, "clean", 1.0);
    }
    stage.calm(&mut h);
    if me + 1 < n {
        stage.collect(0, false);
        stage.invite(&mut h.court, me + 1, 0);
        return;
    }
    b.at += 1;
    if b.at == Course::ALL.len() {
        b.end = Some(2.6);
        let won = leaders(&b.reports());
        stage.farewell(&mut h, won[0]);
        h.court.hail(won);
        return;
    }
    for e in std::mem::take(&mut b.scenery) {
        h.kit.commands.entity(e).despawn();
    }
    let c = b.course();
    stage.relay(&mut h.kit, c.world());
    stage.spy = (c == Course::Floors).then_some(tunnel as fn(Vec3) -> bool);
    b.scenery = build(&mut h.kit, &stage, c);
    h.court.game.turn = None;
    h.court.hud.turn = None;
}

/// La CPU ensaya los tiros que se sabe de cada pista, uno por fotograma. En las que se mueven solo
/// vale el que entra ahora mismo; en las demás, el mejor de todos.
fn think(c: Course, w: &World, tried: &mut Vec<(Launch, usize)>, ripe: bool) -> Option<Launch> {
    let books = c.book();
    if c.moves() && !ripe {
        return None;
    }
    let k = tried.len();
    // Cada vuelta por el repertorio, con un pequeño cambio.
    let l = books[k % books.len()];
    let j = (k / books.len()) as f32;
    let l = Launch { angle: l.angle + 0.003 * (j * 2.4).sin(), x: (l.x + 0.03 * (j * 1.7).sin()).clamp(-throw::SHIFT, throw::SHIFT), ..l };
    let mut now = w.clone();
    now.t += super::stage::SWING;
    let down = throw::preview(&now, l);
    tried.push((l, down));
    let up = w.standing();
    if down == up || c.moves() && (down * 10 >= up * 7 || k > 45) {
        return Some(l);
    }
    if k + 1 < books.len() * 4 || c.moves() {
        return None;
    }
    tried.iter().max_by_key(|t| t.1).map(|t| t.0)
}

/// Aquí se falla más que en una pista lisa, sobre todo los que empiezan.
fn fumble(l: Launch, prowess: f32, r: [f32; 4]) -> Launch {
    throw::slip(l, prowess - 0.55 * (1.0 - prowess), r)
}

fn score(h: &mut Hall, b: &mut Tricks, me: usize, c: Course, r: Outcome) {
    b.balls.push(r.down);
    b.bumped |= r.bumped;
    b.since += 1;
    h.court.stat(me, "pins", r.down as f32);
    let (strike, spare) = (r.before == 10 && r.left == 0, r.before < 10 && r.left == 0);
    if strike {
        fx::shout(&mut h.kit.commands, "¡Pleno! 20 puntos", hex(0xffb800), 0.8);
        if c == Course::Floors {
            h.court.best(me, "last_strike", 1.0);
        }
    } else if spare {
        fx::shout(&mut h.kit.commands, "¡Limpia! 15 puntos", hex(0x2fb5b0), 0.8);
    }
    if r.spied && r.down >= 5 {
        h.court.best(me, "back_door", 1.0);
        fx::shout(&mut h.kit.commands, "¡Por el túnel!", hex(0x8b5cf6), 1.4);
    }
    if (strike || r.spied && r.down >= 5) && b.since > 3 + 2 * h.court.n() {
        (b.since, b.again) = (0, true);
    }
}

fn show(h: &mut Hall, b: &Tricks, n: usize, still: bool) {
    for i in 0..n {
        h.court.hud.scores[i] = b.sum(i).to_string();
        h.court.hud.notes[i] = b.marks[i].last().map_or(String::new(), |v| format!("+{v}"));
    }
    h.court.hud.clock = b.course().title().into();
    h.court.hud.subtitle = format!("Pista {} de 10", b.at + 1);
    // Mientras rueda la bola, nada que la tape.
    h.court.hud.hint = if still { b.course().hint().into() } else { String::new() };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sports::bowling::throw::tests::Dice;

    #[test]
    fn strikes_pay_double() {
        assert_eq!([points(&[10]), points(&[6, 4]), points(&[6, 3]), points(&[0, 0]), points(&[])], [20, 15, 9, 0, 0]);
    }

    /// Lo que juega la CPU en una pista: cuántos puntos saca de media.
    fn level(p: f32, d: &mut Dice) -> f32 {
        Course::ALL.iter().map(|&c| {
            let (mut w, mut balls) = (c.world(), vec![]);
            w.t = 5.0 * d.unit();
            while balls.len() < 2 && w.standing() > 0 {
                let mut tried = vec![];
                let l = loop {
                    if let Some(l) = think(c, &w, &mut tried, true) { break l }
                    w.t += 0.05;
                };
                let up = w.standing();
                w.t += crate::sports::bowling::stage::SWING;
                w.launch(fumble(l, p, d.four()));
                for _ in 0..480 * 8 {
                    w.step();
                }
                balls.push(up - w.standing());
                let deck = w.deck;
                let left: Vec<Option<Vec2>> = w.pins.iter().map(|p| p.standing(deck).then(|| Vec2::new(p.foot().x, p.foot().z))).collect();
                w.replant(&left);
            }
            points(&balls) as f32
        }).sum()
    }

    #[test]
    fn every_lane_can_be_beaten_and_levels_show() {
        let mut d = Dice(7_777);
        for c in Course::ALL {
            let mut w = c.world();
            let best = (0..60).map(|k| { w.t = k as f32 * 0.21; c.book().iter().map(|l| throw::preview(&w, *l)).max().unwrap() }).take(if c.moves() { 60 } else { 1 }).max().unwrap();
            assert!(best >= 8, "{c:?}: {best}");
        }
        let [easy, hard, champion] = [0.35, 0.86, 1.0].map(|p| (0..3).map(|_| level(p, &mut d)).sum::<f32>() / 3.0);
        assert!((35.0..105.0).contains(&easy), "{easy}");
        assert!(hard > easy + 30.0 && champion >= hard - 12.0, "{easy} {hard} {champion}");
    }

    /// Las insignias secretas y la última pista están al alcance de una bola posible.
    #[test]
    fn the_tunnel_leads_to_the_pins() {
        let c = Course::Floors;
        let found = [(-0.29272795, -0.1556403, 5.825314, 0.8931899), (0.36338463, 0.049286112, 8.585634, 0.45042086), (-0.08928117, -0.08544961, 6.921243, -0.6922693)].iter().any(|&(x, angle, speed, spin)| {
            let mut w = c.world();
            w.launch(Launch { x, angle, speed, spin });
            let mut through = false;
            for _ in 0..480 * 8 {
                w.step();
                through |= c.by_the_back(w.ball.unwrap().pos);
            }
            through && w.standing() <= 5
        });
        assert!(found);
    }
}
