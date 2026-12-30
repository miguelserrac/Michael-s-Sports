//! Los tres retos de los bolos, con la física, la bolera y los turnos de siempre:
//!
//! - **Cazasemiplenos**: una bola para lo que quede en pie, cada vez más difícil. Tres seguidos
//!   regalan otra bola.
//! - **Fuerza bruta**: la pista gigante, y en cada tanda más bolos, de diez a cien.
//! - **Bola con curva**: una barrera que sale del suelo, crece y acaba moviéndose.

use bevy::prelude::*;

use super::alley::{self, Fixture, LIFT};
use super::courses::{self, Course};
use super::physics::{BIG, Kind, Launch, Motion, Shape, Solid, World};
use super::stage::{Event, Feel, Hall, Outcome, Rig, Setup, Stage};
use super::throw::{self, Planner};
use super::{hundred, lane, ten};
use crate::audio::{Sfx, sfx};
use crate::geo::*;
use crate::kit::Kit;
use crate::play::{fx, gauss};
use crate::state::*;
use crate::training::Drill;
use crate::ui::scenery::CameraRig;

/// Lo que queda en pie en cada jugada de semiplenos, de fácil a difícil. Los bolos se numeran como
/// siempre: el 1 delante y del 7 al 10 en la última fila.
const LEAVES: [&[usize]; 12] = [
    &[1, 2, 3, 5], &[1, 2, 4], &[3, 5, 6], &[5, 8, 9], &[2, 4, 5, 8], &[2, 4, 7], &[3, 6, 10], &[5, 9], &[7], &[10], &[4, 5], &[2, 7],
];
/// Bolas seguras, y las que se pueden ganar encadenando tres.
const SHOTS: usize = 9;
const GIFTS: usize = LEAVES.len() - SHOTS;

/// Bolos de cada tanda de fuerza bruta: son las primeras filas de los cien.
const RACKS: [usize; 6] = [10, 21, 36, 55, 78, 100];

/// Barrera de una jugada: cuántas piezas, dónde está el centro y cuánto se mueve; y lo mismo para
/// la segunda, más cerca de los bolos.
struct Wall {
    size: usize,
    x: f32,
    sway: f32,
    back: usize,
    back_x: f32,
}

const fn wall(size: usize, x: f32, sway: f32, back: usize, back_x: f32) -> Wall {
    Wall { size, x, sway, back, back_x }
}

const WALLS: [Wall; 8] = [
    wall(1, 0.36, 0.0, 0, 0.0), wall(1, 0.0, 0.0, 0, 0.0), wall(2, 0.35, 0.0, 0, 0.0), wall(3, -0.12, 0.0, 0, 0.0),
    wall(2, 0.0, 0.42, 0, 0.0), wall(2, -0.40, 0.0, 1, 0.45), wall(3, 0.0, 0.30, 0, 0.0), wall(4, 0.0, 0.0, 0, 0.0),
];
/// Media anchura y altura de cada pieza, y dónde se levantan las dos barreras.
const BRICK: Vec3 = Vec3::new(0.14, 0.20, 0.13);
const ROWS: [(usize, f32); 2] = [(4, -8.8), (2, -13.2)];
const HIDDEN: f32 = -0.62;

/// Bolas de cada reto.
fn shots(d: Drill, gifts: usize) -> usize {
    match d {
        Drill::Spares => SHOTS + gifts,
        Drill::PowerBowl => RACKS.len(),
        _ => WALLS.len(),
    }
}

/// Sitios de los bolos que toca plantar.
fn layout(d: Drill, ball: usize, flip: bool, spots: &[Vec2]) -> Vec<Option<Vec2>> {
    let up = |k: usize| match d {
        Drill::Spares => LEAVES[ball.min(LEAVES.len() - 1)].contains(&(k + 1)),
        Drill::PowerBowl => k < RACKS[ball.min(RACKS.len() - 1)],
        _ => true,
    };
    // En espejo cada dos por tres: que no valga siempre el mismo tiro.
    spots.iter().enumerate().map(|(k, p)| up(k).then(|| if flip && d == Drill::Spares { Vec2::new(-p.x, p.y) } else { *p })).collect()
}

/// Pista de la bola con curva: lisa y con las piezas de las barreras escondidas debajo.
fn curved() -> World {
    let mut s = lane::solids(courses::HALF, Kind::Dry, -1.0..lane::LANE);
    for (n, z) in ROWS {
        s.extend((0..n).map(|_| Solid::new(Kind::Bumper, Shape::Box(BRICK), Vec3::new(0.0, HIDDEN, z)).moving(Motion::Swing { way: Vec3::ZERO, rate: 1.0, phase: 0.0 })));
    }
    let mut w = World::new(s);
    (w.twist, w.tilt) = (courses::TWIST, 0.35);
    w.rack(&lane::ten());
    w
}

/// Dónde va cada pieza de las barreras en una jugada: sitio y vaivén. Las que sobran, bajo la pista.
fn bricks(ball: usize, flip: bool) -> Vec<(Vec3, Vec3)> {
    let w = &WALLS[ball.min(WALLS.len() - 1)];
    let side = if flip { -1.0 } else { 1.0 };
    let row = |(max, z): (usize, f32), n: usize, x: f32, sway: f32| {
        (0..max).map(move |k| {
            let at = side * x + (k as f32 - (n as f32 - 1.0) / 2.0) * 2.0 * BRICK.x;
            if k < n { (Vec3::new(at, BRICK.y, z), Vec3::X * sway) } else { (Vec3::new(0.0, HIDDEN, z), Vec3::ZERO) }
        })
    };
    row(ROWS[0], w.size, w.x, w.sway).chain(row(ROWS[1], w.back, w.back_x, 0.0)).collect()
}

/// Mueve las piezas hacia su sitio. Primero bajan, y debajo de la pista cambian de lugar.
fn raise(w: &mut World, ball: usize, flip: bool, step: f32) {
    let to = bricks(ball, flip);
    let t = w.t;
    for (s, (at, sway)) in w.solids.iter_mut().filter(|s| s.motion != Motion::Still).zip(to) {
        let there = s.at.x == at.x && s.motion == Motion::Swing { way: sway, rate: 1.15, phase: 0.0 } || t == 0.0;
        if there || s.at.y <= HIDDEN {
            (s.at.x, s.motion) = (at.x, Motion::Swing { way: sway, rate: 1.15, phase: 0.0 });
            s.at.y += (at.y - s.at.y).clamp(-step, step);
        } else {
            s.at.y = (s.at.y - step).max(HIDDEN);
        }
    }
}

#[derive(Resource)]
pub struct Round {
    drill: Drill,
    ball: usize,
    flip: bool,
    mark: f32,
    /// Semiplenos seguidos y bolas ganadas con ellos.
    row: usize,
    gifts: usize,
    planner: Planner,
    tried: Vec<(Launch, usize)>,
    again: bool,
    end: Option<f32>,
}

pub fn setup(mut kit: Kit, session: Res<Session>, game: Res<crate::play::Match>, mut rig: ResMut<CameraRig>, mut fixed: Query<(&Fixture, &mut Visibility)>) {
    let Some(d) = game.drill else { return };
    let flip = rand::random();
    alley::clear(&mut fixed, Some(if d == Drill::Spares { Fixture::Pins } else { Fixture::Lanes }));
    let (mut world, feel, half) = match d {
        Drill::Spares => {
            let mut w = World::new(throw::classic());
            w.rack(&lane::ten());
            (w, Feel::CLASSIC, lane::HALF)
        }
        Drill::PowerBowl => (hundred::world(), Feel::GIANT, lane::WIDE),
        _ => (curved(), Feel { counter: 0.0, ..Feel::TRICKS }, courses::HALF),
    };
    let spots: Vec<Vec2> = world.pins.iter().map(|p| p.spot).collect();
    world.replant(&layout(d, 0, flip, &spots));
    if d == Drill::CurveBowl {
        raise(&mut world, 0, flip, 9.0);
    }
    // Los semiplenos se tiran en una de las dos pistas de siempre.
    let x = if d == Drill::Spares { alley::LANES[0] } else { 0.0 };
    let stage = Stage::new(&mut kit, &session, Setup { lanes: vec![Rig { x, world, light: d == Drill::PowerBowl }], feel, table: d != Drill::PowerBowl, half });
    if d != Drill::Spares {
        let mesh = if d == Drill::PowerBowl { kit.cached("pista de los cien", alley::giant) } else { kit.cached("pista del efecto", || alley::course(Course::Gates)) };
        let toy = kit.mats.toy.clone();
        let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), Transform::from_xyz(0.0, LIFT, 0.0))).id();
        let back = alley::backdrop(&mut kit);
        kit.adopt(stage.root(), &[e, back]);
    }
    alley::overview(&mut rig);
    kit.commands.insert_resource(stage);
    kit.commands.insert_resource(Round { drill: d, ball: 0, flip, mark: 0.0, row: 0, gifts: 0, planner: default(), tried: vec![], again: false, end: None });
}

pub fn play(mut h: Hall, mut stage: ResMut<Stage>, mut b: ResMut<Round>) {
    let (d, me) = (b.drill, h.court.runner());
    let mark = b.mark;
    h.court.tally(&mut h.kit, mark);
    if let Some(t) = b.end {
        b.end = Some(t - h.court.dt());
        stage.run(&mut h, "");
        if t <= 0.0 {
            h.court.complete(mark, detail(d, mark as u32));
        }
        return;
    }
    if h.court.game.turn.is_none() {
        stage.invite(&mut h.court, me, 0);
    }
    if stage.aiming() && stage.plan.is_none() && h.court.bot(me) && !stage.lane().sweeping() {
        stage.plan = plan(&mut b, &mut stage, h.court.prowess(me), me);
    }
    if d == Drill::CurveBowl && !stage.lane().sweeping() {
        let step = 1.6 * h.court.dt();
        raise(&mut stage.lane().world, b.ball, b.flip, step);
    }
    let tip = match d {
        Drill::Spares => "Tíralos todos de una bola",
        Drill::PowerBowl => "¡Con todas tus fuerzas!",
        _ => "Rodea la barrera con efecto",
    };
    match stage.run(&mut h, tip) {
        Some(Event::Thrown(l)) => ten::facts(&mut h, l.speed, l.spin),
        Some(Event::Done(r)) => score(&mut h, &mut b, &r),
        None => {}
    }
    show(&mut h, &b, &stage);
    if !stage.resting() {
        return;
    }
    if std::mem::take(&mut b.again) {
        stage.again(&mut h, 2.4);
        return;
    }
    b.ball += 1;
    (b.planner, b.flip) = (default(), rand::random());
    b.tried.clear();
    if b.ball >= shots(d, b.gifts) {
        b.end = Some(1.8);
        stage.farewell(&mut h, me);
        return;
    }
    let spots: Vec<Vec2> = stage.lane().world.pins.iter().map(|p| p.spot).collect();
    stage.plant(0, layout(d, b.ball, b.flip, &spots));
    stage.invite(&mut h.court, me, 0);
}

fn detail(d: Drill, mark: u32) -> String {
    let (one, many) = if d == Drill::Spares { ("semipleno", "semiplenos") } else { ("bolo", "bolos") };
    format!("{mark} {}", if mark == 1 { one } else { many })
}

/// Si el móvil se va, tira la CPU: aquí piensa lo mismo que en cada partida.
fn plan(b: &mut Round, stage: &mut Stage, prowess: f32, seat: usize) -> Option<Launch> {
    let r = std::array::from_fn(|_| gauss(0.0, 1.0));
    let l = match b.drill {
        Drill::Spares => b.planner.think(stage.lane(), seat)?,
        Drill::PowerBowl => return Some(hundred::aim(prowess, r)),
        _ => {
            if !stage.ripe() {
                return None;
            }
            let mut now = stage.lane().world.clone();
            now.t += super::stage::SWING;
            let l = guess(b.tried.len(), std::array::from_fn(|_| rand::random()));
            let down = throw::preview(&now, l);
            b.tried.push((l, down));
            let moving = WALLS[b.ball.min(WALLS.len() - 1)].sway > 0.0;
            match down {
                8.. => l,
                _ if b.tried.len() < 40 => return None,
                // Con la barrera en marcha, lo ensayado hace un rato ya no vale.
                _ if moving => l,
                _ => b.tried.iter().max_by_key(|t| t.1).map(|t| t.0)?,
            }
        }
    };
    Some(throw::slip(l, prowess, r))
}

/// Tiros con efecto para rodear una barrera: los conocidos y, después, cualquiera que tenga sentido.
fn guess(k: usize, r: [f32; 4]) -> Launch {
    if let Some(l) = Course::Barrier.book().get(k) {
        return *l;
    }
    let side = if r[0] < 0.5 { -1.0 } else { 1.0 };
    Launch { x: throw::SHIFT * (2.0 * r[1] - 1.0), angle: side * (0.03 + 0.12 * r[2]), speed: 5.6 + 2.6 * r[3], spin: -side * (0.55 + 0.45 * (r[0] * 7.0).fract()) }
}

fn score(h: &mut Hall, b: &mut Round, r: &Outcome) {
    let all = r.left == 0 && r.down > 0;
    let gold = hex(0xffb800);
    let (text, c) = match b.drill {
        Drill::Spares if all => {
            (b.mark, b.row) = (b.mark + 1.0, b.row + 1);
            if b.row.is_multiple_of(3) && b.gifts < GIFTS {
                b.gifts += 1;
                sfx(&mut h.kit.commands, Sfx::Record);
                ("¡Tres seguidos: bola extra!".to_string(), gold)
            } else {
                b.again = b.ball + 2 >= shots(b.drill, b.gifts);
                (if b.row > 1 { format!("¡{} seguidos!", b.row) } else { "¡Semipleno!".into() }, hex(0x2fb5b0))
            }
        }
        Drill::Spares => {
            b.row = 0;
            (if r.down == 0 { "¡Uy, por poco!".into() } else { format!("Quedan {}", r.left) }, hex(0x8794a8))
        }
        _ => {
            b.mark += r.down as f32;
            b.again = all && b.ball + 1 == shots(b.drill, 0);
            match (all, r.down) {
                (true, _) => ("¡No queda ni uno!".into(), gold),
                (_, 0) => ("Ninguno esta vez".into(), hex(0x8794a8)),
                (_, n) => (if n == 1 { "1 bolo".into() } else { format!("{n} bolos") }, hex(0x2fb5b0)),
            }
        }
    };
    fx::shout(&mut h.kit.commands, &text, c, 1.0);
}

fn show(h: &mut Hall, b: &Round, stage: &Stage) {
    let all = shots(b.drill, b.gifts);
    let hud = &mut h.court.hud;
    match stage.falling().filter(|_| b.drill == Drill::PowerBowl) {
        Some(k) => (hud.clock, hud.subtitle) = (k.to_string(), if k == 1 { "bolo".into() } else { "bolos".into() }),
        None => (hud.clock, hud.subtitle) = (format!("Bola {}", (b.ball + 1).min(all)), format!("de {all}")),
    }
    hud.hint = match b.drill {
        _ if !stage.aiming() => String::new(),
        Drill::PowerBowl => format!("{} bolos en pie: ¡a por ellos!", RACKS[b.ball.min(RACKS.len() - 1)]),
        Drill::Spares if b.row % 3 == 2 && b.gifts < GIFTS => "Uno más y ganas una bola extra".into(),
        _ => String::new(),
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::Swing;
    use crate::sports::bowling::throw::tests::Dice;

    fn fall(w: &World, l: Launch) -> usize {
        let mut w = w.clone();
        let up = w.standing();
        w.launch(l);
        for k in 0..480 * 9 {
            w.step();
            if k % 24 == 0 && w.ball.is_some_and(|b| b.pos.y < -0.2 || b.pos.z < -lane::LANE - lane::DEEP - 0.8) && w.settled() {
                break;
            }
        }
        up - w.standing()
    }

    /// Alguien que juega. `aim` es lo que falla con el brazo; el niño, además, no apunta con efecto.
    #[derive(Clone, Copy)]
    struct Arm {
        aim: f32,
        power: f32,
        /// Lo bien que elige y repite el tiro bueno; nada si solo tira hacia delante.
        skill: Option<f32>,
    }

    const KID: Arm = Arm { aim: 0.32, power: 0.55, skill: None };
    const ADULT: Arm = Arm { aim: 0.17, power: 0.8, skill: Some(0.62) };
    const EXPERT: Arm = Arm { aim: 0.05, power: 1.1, skill: Some(1.0) };

    fn world_of(d: Drill, ball: usize, flip: bool, t: f32) -> World {
        let mut w = match d {
            Drill::Spares => { let mut w = World::new(throw::classic()); w.rack(&lane::ten()); w }
            Drill::PowerBowl => hundred::world(),
            _ => curved(),
        };
        let spots: Vec<Vec2> = w.pins.iter().map(|p| p.spot).collect();
        w.replant(&layout(d, ball, flip, &spots));
        if d == Drill::CurveBowl {
            raise(&mut w, ball, flip, 9.0);
            w.t = t;
        }
        w
    }

    fn throw_of(d: Drill, w: &World, a: Arm, dice: &mut Dice) -> Launch {
        let up: Vec<Vec2> = w.pins.iter().filter(|p| p.standing(0.0)).map(|p| p.spot).collect();
        match (d, a.skill) {
            (Drill::PowerBowl, _) => throw::launch(&Swing::new(a.power + 0.12 * dice.bell()).side(a.aim * dice.bell()).spin(0.2 * dice.bell()), 0.0, Feel::GIANT.aim),
            (Drill::Spares, Some(p)) => {
                let l = throw::choose(&throw::candidates(&up).into_iter().map(|l| (l, throw::preview(w, l))).collect::<Vec<_>>()).unwrap();
                throw::slip(l, p, dice.four())
            }
            (_, Some(p)) => {
                let tries = if p > 0.9 { 24 } else { 7 };
                let l = (0..tries).map(|k| guess(k, std::array::from_fn(|_| dice.unit()))).max_by_key(|l| throw::preview(w, *l)).unwrap();
                throw::slip(l, p, dice.four())
            }
            // El niño también ve el hueco, pero elige a ojo y el brazo le falla.
            (Drill::CurveBowl, None) => {
                let l = (0..2).map(|k| guess(k, std::array::from_fn(|_| dice.unit()))).max_by_key(|l| throw::preview(w, *l)).unwrap();
                throw::slip(l, 0.35, dice.four())
            }
            // El niño mira al primer bolo y le sale lo que le sale.
            _ => {
                let to = up.iter().max_by(|a, b| a.y.total_cmp(&b.y)).map_or(0.0, |p| p.x);
                let l = throw::launch(&Swing::new(a.power + 0.15 * dice.bell()).side(a.aim * dice.bell()).spin((0.35 * dice.bell()).clamp(-1.0, 1.0)), 0.0, throw::AIM);
                Launch { angle: l.angle + to / lane::LANE, ..l }
            }
        }
    }

    fn whole(d: Drill, a: Arm, dice: &mut Dice) -> f32 {
        let (mut mark, mut row, mut gifts, mut ball) = (0, 0, 0, 0);
        while ball < shots(d, gifts) {
            let w = world_of(d, ball, dice.unit() < 0.5, 7.0 * dice.unit());
            let up = w.standing();
            let l = throw_of(d, &w, a, dice);
            let down = fall(&w, l);
            if d == Drill::Spares {
                row = if down == up { row + 1 } else { 0 };
                mark += usize::from(down == up);
                gifts += usize::from(row > 0 && row % 3 == 0 && gifts < GIFTS);
            } else {
                mark += down;
            }
            ball += 1;
        }
        mark as f32
    }

    /// Un niño saca el bronce, quien se maneja llega a la plata o al oro y el platino existe.
    #[test]
    #[ignore = "simula muchas partidas: es para calibrar las medallas"]
    fn medals_match_the_arms() {
        let mut dice = Dice(77_003);
        for d in [Drill::Spares, Drill::PowerBowl, Drill::CurveBowl] {
            for (name, a) in [("niño", KID), ("adulto", ADULT), ("experto", EXPERT)] {
                let mut v: Vec<f32> = (0..12).map(|_| whole(d, a, &mut dice)).collect();
                v.sort_by(f32::total_cmp);
                println!("{d:?} {name}: {v:?}");
            }
            for ball in 0..shots(d, GIFTS) {
                let mut ok = |a: Arm| (0..12).map(|_| { let w = world_of(d, ball, false, 7.0 * dice.unit()); let l = throw_of(d, &w, a, &mut dice); let up = w.standing(); (fall(&w, l) * 100 / up) as u32 }).collect::<Vec<_>>();
                let (k, x) = (ok(KID), ok(EXPERT));
                println!("  {ball}: niño {k:?} experto {x:?}");
            }
        }
    }

    #[test]
    fn leaves_and_racks_are_what_they_say() {
        let ten = lane::ten();
        for (k, l) in LEAVES.iter().enumerate() {
            let spots = layout(Drill::Spares, k, false, &ten);
            assert_eq!(spots.iter().flatten().count(), l.len());
            let twin = layout(Drill::Spares, k, true, &ten);
            assert!(spots.iter().flatten().zip(twin.iter().flatten()).all(|(a, b)| a.x == -b.x && a.y == b.y));
        }
        let big = lane::hundred();
        assert!((0..RACKS.len()).all(|k| layout(Drill::PowerBowl, k, false, &big).iter().flatten().count() == RACKS[k]));
    }

    /// Las barreras salen del suelo donde toca, y entre una y otra pasan por debajo de la pista.
    #[test]
    fn walls_change_out_of_sight() {
        let mut w = world_of(Drill::CurveBowl, 0, false, 1.0);
        let shown = |w: &World| w.solids.iter().filter(|s| s.motion != Motion::Still && s.at.y > 0.0).count();
        assert_eq!(shown(&w), 1);
        for ball in 1..WALLS.len() {
            let mut last: Vec<Vec3> = w.solids.iter().map(|s| s.at).collect();
            for _ in 0..200 {
                raise(&mut w, ball, ball % 2 == 0, 0.03);
                let now: Vec<Vec3> = w.solids.iter().map(|s| s.at).collect();
                assert!(now.iter().zip(&last).all(|(a, b)| a.x == b.x || b.y <= HIDDEN), "salta a la vista");
                last = now;
            }
            assert_eq!(shown(&w), WALLS[ball].size + WALLS[ball].back);
        }
    }
}
