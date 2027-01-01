//! Cien bolos: una pista enorme, una bola gorda por turno y mucho estruendo.

use bevy::prelude::*;

use super::alley::{self, Fixture};
use super::lane;
use super::physics::{BIG, Launch, World};
use super::stage::{Event, Feel, Hall, Rig, Setup, Stage};
use super::{ten, throw};
use crate::geo::*;
use crate::kit::Kit;
use crate::play::hud::{Corner, Piece};
use crate::play::{Report, fx, gauss, leaders, rank, untie};
use crate::state::*;
use crate::ui::scenery::CameraRig;

/// Bolas de cada uno.
const BALLS: usize = 10;
/// Por debajo de esto, en m/s, una bola es lenta.
const SLOW: f32 = 5.9;

#[derive(Resource)]
pub struct Hundred {
    /// Bolos de cada bola.
    balls: Vec<Vec<u32>>,
    since: usize,
    again: bool,
    end: Option<f32>,
}

impl Hundred {
    fn sum(&self, i: usize) -> u32 {
        self.balls[i].iter().sum()
    }

    /// Con los mismos bolos, gana la mejor bola.
    fn reports(&self) -> Vec<Report> {
        let n = self.balls.len();
        let best = |i: usize| self.balls[i].iter().max().copied().unwrap_or(0);
        let marks: Vec<_> = (0..n).map(|i| Some(self.sum(i) as f32)).collect();
        let mut v = rank(&marks, false, |i| ten::brief(n, format!("{} bolos, la mejor bola {}", self.sum(i), best(i))));
        untie(&mut v, best, |i| format!("desempata con una bola de {}", best(i)));
        v
    }
}

/// La pista de los cien, con sus bolos plantados.
pub fn world() -> World {
    let mut w = World::new(lane::hundred_solids());
    w.size = BIG;
    w.rack(&lane::hundred());
    w
}

/// Cómo tira la CPU: cuanto mejor es, más fuerte y más al centro.
pub fn aim(prowess: f32, r: [f32; 4]) -> Launch {
    let base = Launch { x: 0.0, angle: 0.002, speed: 4.2 + 4.4 * prowess, spin: -0.15 };
    throw::slip(Launch { angle: base.angle + 0.09 * (1.05 - prowess) * r[1], ..base }, prowess, r)
}

pub fn setup(mut kit: Kit, session: Res<Session>, mut rig: ResMut<CameraRig>, mut fixed: Query<(&Fixture, &mut Visibility)>) {
    alley::clear(&mut fixed, Some(Fixture::Lanes));
    let stage = Stage::new(&mut kit, &session, Setup { lanes: vec![Rig { x: 0.0, world: world(), light: true }], feel: Feel::GIANT, table: false, half: lane::WIDE });
    let mesh = kit.cached("pista de los cien", alley::giant);
    let toy = kit.mats.toy.clone();
    let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy), Transform::from_xyz(0.0, alley::LIFT, 0.0))).id();
    let back = alley::backdrop(&mut kit);
    kit.adopt(stage.root(), &[e, back]);
    alley::overview(&mut rig);
    kit.commands.insert_resource(stage);
    kit.commands.insert_resource(Hundred { balls: vec![vec![]; session.len()], since: 99, again: false, end: None });
}

pub fn play(mut h: Hall, mut stage: ResMut<Stage>, mut b: ResMut<Hundred>) {
    let n = h.court.n();
    if let Some(t) = b.end {
        b.end = Some(t - h.court.dt());
        stage.run(&mut h, "");
        if t <= 0.0 {
            h.court.finish(b.reports());
        }
        return;
    }
    if h.court.game.turn.is_none() {
        stage.invite(&mut h.court, 0, 0);
    }
    let me = h.court.game.turn.unwrap_or(0);
    if stage.aiming() && stage.plan.is_none() && h.court.bot(me) {
        stage.plan = Some(aim(h.court.prowess(me), std::array::from_fn(|_| gauss(0.0, 1.0))));
    }
    match stage.run(&mut h, "¡Con todas tus fuerzas!") {
        Some(Event::Thrown(l)) => ten::facts(&mut h, l.speed, l.spin),
        Some(Event::Done(r)) => {
            let down = r.down as u32;
            b.balls[me].push(down);
            b.since += 1;
            h.court.stat(me, "pins", down as f32);
            h.court.best(me, "best_ball", down as f32);
            if r.launch.speed < SLOW && down >= 80 {
                h.court.best(me, "slow_eighty", 1.0);
            }
            let (text, c) = match down {
                100 => ("¡Los cien!".into(), hex(0xffb800)),
                90.. => (format!("¡{down}! ¡Avalancha!"), hex(0xffb800)),
                75.. => (format!("¡{down} bolos!"), CORAL),
                1.. => (format!("{down} bolos"), hex(0x2fb5b0)),
                0 => ("Canalón".to_string(), hex(0x8794a8)),
            };
            fx::shout(&mut h.kit.commands, &text, c, 1.4);
            if down >= 90 && b.since > 2 + n || down == 100 {
                (b.since, b.again) = (0, true);
            }
        }
        None => {}
    }
    show(&mut h, &b, &mut stage, me);
    h.court.hud.hint = stage.nudge(&h.court);
    if !stage.resting() {
        return;
    }
    if std::mem::take(&mut b.again) {
        stage.again(&mut h, 3.4);
        return;
    }
    stage.collect(0, false);
    if b.balls.iter().all(|v| v.len() >= BALLS) {
        b.end = Some(2.6);
        let won = leaders(&b.reports());
        stage.farewell(&mut h, won[0]);
        h.court.hail(won);
        return;
    }
    let next = (me + 1) % n;
    stage.calm(&mut h);
    stage.invite(&mut h.court, next, 0);
}

const CORAL: Color = alley::CORAL;

/// Marcador: la cuenta en directo mientras caen, que es lo emocionante.
fn show(h: &mut Hall, b: &Hundred, stage: &mut Stage, me: usize) {
    let n = h.court.n();
    for i in 0..n {
        h.court.hud.scores[i] = b.sum(i).to_string();
        h.court.hud.notes[i] = b.balls[i].last().map_or(String::new(), |v| format!("+{v}"));
    }
    let turn = b.balls[me].len();
    match stage.falling() {
        Some(k) => {
            h.court.hud.clock = k.to_string();
            h.court.hud.subtitle = if k == 1 { "bolo".into() } else { "bolos".into() };
        }
        None => {
            h.court.hud.clock = format!("Bola {}", (turn + 1).min(BALLS));
            h.court.hud.subtitle = format!("de {BALLS}");
        }
    }
    let best = b.balls.iter().flatten().max().copied().unwrap_or(0);
    if best > 0 {
        h.court.hud.pin("mejor", 0, None, Corner::TopLeft, Piece::Fact("Mejor bola".into(), format!("{best} bolos")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sports::bowling::throw::tests::Dice;

    pub fn fall(l: Launch) -> usize {
        let mut w = world();
        w.launch(l);
        for k in 0..480 * 10 {
            w.step();
            if k % 24 == 0 && w.ball.unwrap().pos.z < -lane::LANE - lane::DEEP - 0.8 && w.settled() {
                break;
            }
        }
        100 - w.standing()
    }

    /// Más nivel, más bolos; y las insignias están al alcance.
    #[test]
    fn a_better_arm_knocks_down_more() {
        let mut d = Dice(5_489);
        let mut mean = |p: f32| (0..8).map(|_| fall(aim(p, d.four()))).sum::<usize>() as f32 / 8.0;
        let [easy, hard, champion] = [0.35, 0.86, 1.0].map(&mut mean);
        assert!((28.0..62.0).contains(&easy), "{easy}");
        assert!(hard > easy + 15.0 && champion < 98.0 && champion > 80.0, "{easy} {hard} {champion}");
    }

    #[test]
    fn the_badges_can_be_won() {
        let all = Launch { x: 0.081_035_19, angle: -0.005_483_418_7, speed: 9.288_361, spin: 0.102_650_46 };
        assert!(fall(all) >= 98, "{}", fall(all));
        let slow = Launch { x: 0.073_043_68, angle: -0.017_465_62, speed: 5.785_8, spin: 0.107_481_48 };
        assert!(slow.speed < SLOW && fall(slow) >= 80, "{}", fall(slow));
    }
}
