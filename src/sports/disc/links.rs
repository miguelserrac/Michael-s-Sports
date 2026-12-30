//! Golf con disco: la partida es la del golf (`golf::round`) y aquí está lo que cambia al jugarla
//! con discos: los tres modelos, cómo se apunta, la cesta con sus cadenas y cómo tira la CPU.

use bevy::prelude::*;

use super::flight::{self, CHAINS, GOLF, Toss};
use crate::audio::{Sfx, sfx, sfx_with};
use crate::avatar::{Action, Anim};
use crate::catalog::Sport;
use crate::gear::Piece;
use crate::kit::Kit;
use crate::motion::{Control, Gesture, Source, Swing};
use crate::network::Haptic;
use crate::play::{Court, fx};
use crate::sports::golf::ai::Dice;
use crate::sports::golf::course::Field;
use crate::sports::golf::craft::{Craft, Shot, Words};
use crate::sports::golf::physics::{Lie, Trace, Turf, turn};
use crate::sports::golf::round::Round;

pub struct DiscGolf;

/// Metros cómodos con cada disco, de rápido a lento.
pub const REACH: [f32; 3] = [66.0, 44.0, 24.0];
/// Desde aquí ya se tira a las cadenas.
const PUTT: f32 = 24.0;
/// Se ve más grande de lo que es.
pub const SHOWN: f32 = 1.5;
/// Media altura de las cadenas.
const HEART: f32 = 1.08;

fn toss(f: &Field, p: Vec3, s: &Shot) -> Toss {
    // La subida la pone el terreno: se tira hacia lo que se ve en esa dirección.
    let far = f.left(p).min(REACH[s.tool]);
    let to = p.xz() + s.dir * far;
    let loft = flight::slope(p, Vec3::new(to.x, f.height(to), to.y));
    Toss { mold: GOLF[s.tool], dir: s.dir, power: s.power, bank: s.curve, loft: loft + s.loft * 0.12 }
}

/// Lo que cuesta tirar desde un mal sitio.
fn from(f: &Field, p: Vec3) -> f32 {
    match f.lie(p.xz()) {
        Lie::Sand => 0.90,
        _ => 1.0,
    }
}

fn shot(tool: usize, t: Toss) -> Shot {
    Shot { tool, dir: t.dir, power: t.power, curve: t.bank, loft: 0.0 }
}

impl DiscGolf {
    /// Por dónde ha de pasar bajando: por las cadenas si se llega, o a ras de suelo.
    fn high(&self, f: &Field, to: Vec3) -> f32 {
        if to.xz().distance(f.cup.xz()) < 0.1 { HEART } else { 0.3 }
    }
}

impl Craft for DiscGolf {
    fn sport(&self) -> Sport {
        Sport::Disc
    }

    fn gesture(&self) -> Gesture {
        Gesture::Disc
    }

    fn field(&self, k: usize) -> Field {
        Field::basket(k)
    }

    fn leaves_hand(&self) -> bool {
        true
    }

    fn tools(&self) -> &'static [&'static str] {
        &["Rápido", "Medio", "Lento"]
    }

    fn piece(&self, _tool: usize) -> Piece {
        Piece::Disc
    }

    fn choose(&self, f: &Field, p: Vec3) -> usize {
        let far = f.left(p) + (f.cup.y - p.y).max(0.0) * 1.5;
        (0..3).rev().find(|k| far <= REACH[*k] * 0.95).unwrap_or(0)
    }

    fn target(&self, f: &Field, p: Vec3, tool: usize) -> Vec3 {
        f.target(p, REACH[tool])
    }

    fn solve(&self, f: &Field, p: Vec3, tool: usize, to: Vec3, wind: Vec3) -> Shot {
        let want = (to - p).xz();
        let mut s = Shot { tool, dir: want.normalize_or(Vec2::NEG_Y), power: 0.5, curve: 0.0, loft: 0.0 };
        for _ in 0..4 {
            s.power = self.need(f, p, tool, s.dir, want.length(), wind);
            let t = self.run(f, p, &s, wind, false);
            // Lo que se ha ido de lado al pasar a la altura del objetivo.
            let got = t.path.iter().map(|q| (*q - p).xz()).find(|q| q.dot(want) >= want.length_squared() * 0.985).unwrap_or((t.end - p).xz());
            let off = want.perp_dot(got).atan2(want.dot(got));
            if off.abs() * want.length() < 0.08 {
                break;
            }
            s.dir = turn(s.dir, -off * 0.95);
        }
        s
    }

    fn need(&self, f: &Field, p: Vec3, tool: usize, dir: Vec2, far: f32, wind: Vec3) -> f32 {
        let at = p.xz() + dir * far;
        let mut to = Vec3::new(at.x, f.height(at), at.y);
        if at.distance(f.cup.xz()) < 3.0 {
            to.y = f.cup.y;
        }
        let high = if (far - f.left(p)).abs() < 0.6 { self.high(f, f.cup) } else { 0.3 };
        flight::power(f, p, &toss(f, p, &Shot { tool, dir, power: 0.5, curve: 0.0, loft: 0.0 }), to, high, wind) / from(f, p)
    }

    fn run(&self, f: &Field, p: Vec3, s: &Shot, wind: Vec3, cup: bool) -> Trace {
        let t = toss(f, p, s);
        flight::toss(f, p, &Toss { power: t.power * from(f, p), ..t }, wind, cup)
    }

    fn plan(&self, f: &Field, p: Vec3, wind: Vec3, skill: f32, dice: Dice) -> Shot {
        let tool = self.choose(f, p);
        let to = self.target(f, p, tool);
        let best = self.solve(f, p, tool, to, wind);
        let straight = (to - p).xz().normalize_or(Vec2::NEG_Y);
        let k = 1.0 - skill;
        let (off, force) = if f.left(p) < PUTT { (0.35 + 7.5 * k, 0.016 + 0.26 * k) } else { (1.2 + 12.5 * k, 0.03 + 0.24 * k) };
        let read = straight.lerp(best.dir, (0.4 + 0.7 * skill).min(1.0)).normalize_or(straight);
        Shot { dir: turn(read, dice(off.to_radians())), power: (best.power * (1.0 + dice(force))).clamp(0.02, 1.1), curve: dice(0.5 * k).clamp(-1.0, 1.0), ..best }
    }

    fn shoot(&self, tool: usize, dir: Vec2, g: Swing, source: Source, need: f32, aid: f32) -> Shot {
        let side = match source {
            Source::Keys => 0.0,
            Source::Touch => crate::sports::golf::craft::firm(g.side) * 0.45,
            Source::Sensors => g.side * 0.30,
        } * (1.0 - 0.55 * aid);
        let off = (g.power - need) / need.max(0.2);
        let near = (1.0 - (off.abs() / 0.45).powi(2)).max(0.0);
        let power = (g.power + (need - g.power) * near * aid).clamp(0.02, 1.15);
        Shot { tool, dir: turn(dir, side), power, curve: g.spin * (1.0 - 0.55 * aid), loft: g.lift.clamp(-1.0, 1.0) * (1.0 - aid) * 0.5 }
    }

    fn live(&self, _tool: usize, _c: &Control) -> f32 {
        0.0
    }

    fn putts(&self, _tool: usize) -> bool {
        false
    }

    fn poses(&self, _tool: usize) -> (Anim, Action) {
        (Anim::DiscReady, Action::DiscThrow)
    }

    fn stance(&self, _tool: usize, p: Vec3, dir: Vec2, _scale: f32) -> Transform {
        Transform::from_translation(p).with_rotation(Quat::from_rotation_y(dir.x.atan2(dir.y)))
    }

    fn words(&self, _tool: usize) -> Words {
        Words { text: "Gesto plano y suelta", grip: "Coger el disco", hint: "Inclina para curvarlo" }
    }

    fn delay(&self, _tool: usize) -> f32 {
        0.15
    }

    fn reach_of(&self, _tool: usize) -> f32 {
        0.0
    }

    fn ball(&self) -> Piece {
        Piece::Disc
    }

    fn label(&self) -> &'static str {
        "Disco"
    }

    fn stroke(&self) -> &'static str {
        "tiro"
    }

    fn advice(&self) -> &'static str {
        "Más rápido el gesto, más lejos. A las cadenas."
    }

    fn sound(&self, kit: &mut Kit, _tool: usize, power: f32) {
        sfx_with(&mut kit.commands, Sfx::Whoosh, 0.5 + 0.5 * power.min(1.0), 1.1);
    }

    fn pole(&self, kit: &mut Kit, _at: Vec3) {
        sfx_with(&mut kit.commands, Sfx::Bonk, 0.8, 1.4);
        sfx_with(&mut kit.commands, Sfx::Chains, 0.4, 1.25);
    }

    fn sink(&self, kit: &mut Kit, at: Vec3) {
        fx::sparks(kit, at + Vec3::Y * HEART, Vec3::Y, Color::WHITE, 0.5);
        sfx(&mut kit.commands, Sfx::Good);
    }

    fn chime(&self, kit: &mut Kit) {
        sfx(&mut kit.commands, Sfx::Chains);
    }

    fn gimme(&self, _usual: f32) -> f32 {
        // Junto a la cesta se deja caer dentro.
        1.3
    }

    fn stats(&self, court: &mut Court, i: usize, far: f32, holed: bool) {
        if holed {
            court.best(i, "long_putt", far);
            if far > 30.0 {
                court.buzz(i, Haptic::Good);
            }
        }
    }

    fn thrown(&self, court: &mut Court, i: usize, metres: f32) {
        court.stat(i, "metres", metres.round());
    }

    fn pose(&self, r: &Round, p: Vec3, flying: bool, held: bool) -> Transform {
        if held {
            return crate::sports::golf::scene::hidden();
        }
        let up = if flying { r.trace.up_at(r.t) } else { r.field.normal(p.xz()) };
        let spin = Quat::from_rotation_y(if flying { -r.t * 30.0 } else { 0.4 });
        let q = Quat::from_rotation_arc(Vec3::Y, r.frame.way(up).normalize_or(Vec3::Y)) * spin;
        let far = r.eye.distance(r.frame.world(p));
        let shown = (far * 0.085).clamp(SHOWN, 4.5);
        // En la mano sale de donde está la mano, y a su tamaño.
        let grow = if flying { 1.0 + (shown - 1.0) * (r.t / 0.25).min(1.0) } else { shown };
        Transform::from_translation(r.frame.world(p) + Vec3::Y * if flying { 0.0 } else { 0.03 }).with_rotation(q).with_scale(Vec3::splat(grow))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sports::golf::ai::tests::{breeze, rng};
    use crate::sports::golf::rules::{Card, cap, course};

    /// Un hoyo entero sin pantalla: tiros.
    fn alone(f: &Field, wind: Vec3, skill: f32, dice: Dice) -> u8 {
        let g = DiscGolf;
        let (mut p, mut n) = (f.tee, 0u8);
        while n < cap(f.par) {
            if n > 0 && f.left(p) < g.gimme(0.0) {
                return n + 1;
            }
            let t = g.run(f, p, &g.plan(f, p, wind, skill, dice), wind, true);
            n += 1;
            if t.holed {
                return n;
            }
            if t.lie == Lie::Water || f.out(t.end) {
                n += 1;
                p = f.drop(&t.path);
            } else {
                p = f.nudge(f.ground(t.end));
            }
        }
        cap(f.par)
    }

    #[test]
    fn the_eighteen_baskets_stand_in_the_open() {
        for k in 0..18 {
            let f = Field::basket(k);
            println!("cesta {:>2}: {:.0} m, par {}, sube {:+.1}", k + 1, f.length(), f.par, f.cup.y - f.tee.y);
            assert!((34.0..118.0).contains(&f.length()), "{} m", f.length());
            for p in [f.cup, f.tee] {
                assert!(!matches!(f.lie(p.xz()), Lie::Water | Lie::Sand), "cesta {}", k + 1);
                assert!(f.trees().iter().all(|t| t.foot.xz().distance(p.xz()) > t.trunk + 1.2));
                assert!((f.height(p.xz()) - p.y).abs() < 0.02);
            }
            assert!(f.cup.distance(f.hole.pin) > 3.0, "la bandera no estorba");
        }
    }

    #[test]
    fn a_putt_worked_out_rattles_the_chains() {
        let g = DiscGolf;
        let mut in_ = 0;
        for k in 0..18 {
            let f = Field::basket(k);
            let d = (f.tee - f.cup).xz().normalize();
            for far in [4.0, 9.0, 16.0] {
                let q = f.cup.xz() + d * far;
                let p = Vec3::new(q.x, f.height(q), q.y);
                let tool = g.choose(&f, p);
                in_ += g.run(&f, p, &g.solve(&f, p, tool, f.cup, breeze(k)), breeze(k), true).holed as u32;
            }
        }
        assert!(in_ >= 50, "{in_} de 54");
    }

    /// «De lejos» y «A la primera» están al alcance de quien acierta con la fuerza y la línea.
    #[test]
    fn long_throws_and_aces_can_go_in() {
        let g = DiscGolf;
        let (mut long, mut aces) = (0, 0);
        for k in 0..18 {
            let f = Field::basket(k);
            let d = (f.tee - f.cup).xz().normalize();
            let q = f.cup.xz() + d * 31.0;
            for (p, n) in [(Vec3::new(q.x, f.height(q), q.y), &mut long), (f.tee, &mut aces)] {
                let tool = g.choose(&f, p);
                *n += g.run(&f, p, &g.solve(&f, p, tool, f.cup, breeze(k)), breeze(k), true).holed as u32;
            }
        }
        println!("de 18: {long} desde 31 m y {aces} a la primera");
        assert!(long >= 9 && aces >= 3, "{long} y {aces}");
    }

    #[test]
    fn each_level_plays_better_than_the_one_below() {
        let fields: Vec<Field> = (0..18).map(Field::basket).collect();
        let means: Vec<f32> = [0.35, 0.62, 0.86, 1.0].map(|skill| {
            let mut dice = rng(5 + (skill * 100.0) as u64);
            let (mut over, mut aces) = (vec![], 0);
            for r in 0..24 {
                let mut c = Card::default();
                let hs: Vec<usize> = course(0, r).collect();
                for k in &hs {
                    let n = alone(&fields[*k], breeze(r + k), skill, &mut dice);
                    aces += (n == 1) as u32;
                    c.holes.push(n);
                }
                over.push(c.over(&hs.iter().map(|k| fields[*k].par).collect::<Vec<_>>()));
            }
            over.sort();
            let mean = over.iter().sum::<i32>() as f32 / 24.0;
            println!("CPU {skill}: {mean:+.2} en 3 cestas (de {} a {}), {aces} a la primera de 72", over[2], over[21]);
            mean
        }).to_vec();
        assert!(means.windows(2).all(|w| w[0] > w[1] + 0.35), "{means:?}");
        assert!((2.0..7.0).contains(&means[0]) && (-4.5..-0.8).contains(&means[3]), "{means:?}");
    }
}
