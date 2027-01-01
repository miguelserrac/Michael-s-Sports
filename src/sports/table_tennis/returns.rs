//! El reto en pantalla: una mesa y una máquina por persona, una al lado de la otra.

use bevy::prelude::*;

use super::drill::*;
use super::rally::{CHAMPION, SKILLS};
use super::duel::{GOLD, Stuff, action, advice, behind, bounce, facing, impact, seat, whiff};
use super::scene::{self, Central, Lamp, Launcher, MARKS, Part, Prop, Sight};
use super::strokes::*;
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::{Anim, AvatarAnim, Target, anim};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture};
use crate::network::{Haptic, Pad};
use crate::play::crowd::{Gaze, Mood};
use crate::play::hud::{Corner, Piece};
use crate::play::movers::Debris;
use crate::play::{Cameras, Court, fx, rank, untie};
use crate::progress::Progress;
use crate::state::*;

/// Separación entre las dos mesas.
const GAP: f32 = 3.9;
/// La lata, sobre la mesa.
const CAN_Y: f32 = super::physics::TABLE;

struct Side {
    lane: Lane,
    x: f32,
    focus: Vec3,
    marks: [(Vec3, f32); MARKS],
    next_mark: usize,
    kind: usize,
    /// Cuándo lanzó la máquina por última vez, y hacia dónde.
    shot_at: f32,
    aim: Vec3,
    joy: Option<(bool, f32)>,
}

#[derive(Resource)]
pub struct Drill {
    sides: Vec<Side>,
    prepared: bool,
    /// Todos han acabado: hasta cuándo se les ve.
    closing: Option<f32>,
}

#[cfg(test)]
impl Drill {
    /// Cada mesa y su sitio.
    pub fn lanes(&self) -> impl Iterator<Item = (&Lane, f32)> {
        self.sides.iter().map(|s| (&s.lane, s.x))
    }
}

fn columns(n: usize) -> Vec<f32> {
    fx::row(n, GAP)
}

#[allow(clippy::too_many_arguments)]
pub fn setup(mut kit: Kit, session: Res<Session>, seats: Res<Seats>, lobby: Res<Lobby>, progress: Res<Progress>, game: Res<crate::play::Match>, mut cams: Cameras, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>, mut central: Query<&mut Visibility, With<Central>>) {
    let n = session.len().clamp(1, 2);
    let human: Vec<bool> = (0..n).map(|i| session.person(&seats, i)).collect();
    let level = lobby.difficulty;
    // La mesa del paseo se retira para poner dos a la par.
    central.iter_mut().for_each(|mut v| *v = if n > 1 { Visibility::Hidden } else { Visibility::Inherited });
    let root = fx::scene_root(&mut kit);
    let mut kids = vec![];
    scene::people(&mut kit, &session, &mut kids);
    let xs = columns(n);
    scene::lights(&mut kit, lobby.daytime, &xs, &mut kids);
    let owners: Vec<usize> = if human.iter().filter(|h| **h).count() > 1 { vec![0, 1] } else { vec![] };
    let seed = rand::random();
    let mut sides = vec![];
    for (i, x) in xs.iter().copied().enumerate() {
        if n > 1 {
            let t = scene::table(&mut kit);
            kit.commands.entity(t).insert(Transform::from_xyz(x, 0.0, 0.0));
            kids.push(t);
        }
        scene::pieces(&mut kit, i, x, &mut kids);
        scene::prizes(&mut kit, i, &mut kids);
        scene::machine(&mut kit, x, i, &mut kids);
        let skill = if game.champion == Some(i) { CHAMPION } else { level.pick(SKILLS[0], SKILLS[1], SKILLS[2]) };
        let lane = Lane::new(human[i], skill, session.ease(level, i, 0.0, 0.5, 1.0), seed, rand::random());
        let at = Transform::from_xyz(x + lane.body.at.x, 0.0, lane.body.at.y).with_rotation(facing(Vec2::NEG_Y));
        kids.push(seat(&mut kit, &session, &progress, i, human[i], at));
        sides.push(Side { lane, x, focus: Vec3::new(x, 1.0, 0.0), marks: [(Vec3::ZERO, -99.0); MARKS], next_mark: 0, kind: 0, shot_at: -9.0, aim: Vec3::Z, joy: None });
    }
    kit.adopt(root, &kids);
    cams.split(&owners);
    let end = frame(n, &sides, 0);
    cams.main.fly(vec![(Vec3::new(xs[0] + 1.3, 1.6, 0.6), Vec3::new(xs[0], 1.2, MOUTH.z), 0.62), (Vec3::new(2.9, 2.0, 3.2), Vec3::new(0.0, 1.0, -0.6), 0.72), end], 7.0);
    gaze.0 = Some(Vec3::Y);
    mood.0 = 0.0;
    kit.commands.insert_resource(Drill { sides, prepared: false, closing: None });
}

/// Cámara de todos: detrás de quien juega; con dos mesas y una sola persona, se abre.
fn frame(n: usize, sides: &[Side], who: usize) -> (Vec3, Vec3, f32) {
    if n == 1 {
        return behind(1.0, 0.0, sides[0].focus, false);
    }
    let x = sides[who].x;
    (Vec3::new(x * 0.35, 4.2, 5.5), Vec3::new(x * 0.22, 0.75, -0.1), 0.68)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn play(mut kit: Kit, mut court: Court, mut drill: ResMut<Drill>, mut cams: Cameras, mut stuff: Stuff, mut heads: Query<(&Launcher, &mut Transform), (Without<Prop>, Without<AvatarAnim>)>, mut lamps: Query<(&Lamp, &mut Transform), (Without<Prop>, Without<AvatarAnim>, Without<Launcher>)>, mut gaze: ResMut<Gaze>, mut mood: ResMut<Mood>, mut loops: ResMut<Loops>) {
    let drill = &mut *drill;
    let dt = court.dt();
    if !drill.prepared {
        drill.prepared = true;
        stuff.record(&mut kit);
    }
    for (i, act) in court.moves() {
        if let (Act::Swing(s), Some(side)) = (act, drill.sides.get_mut(i)) {
            let source = court.control(i).source;
            side.lane.swing(&s, source);
        }
    }
    let guide = court.level() != Difficulty::Hard;
    let n = drill.sides.len();
    for (i, side) in drill.sides.iter_mut().enumerate() {
        side.lane.seat(!court.bot(i));
        side.lane.advance(dt);
        for e in std::mem::take(&mut side.lane.events) {
            tell(e, i, side, &mut kit, &mut court, &mut cams, &mut stuff, &mut mood);
        }
        pad(i, side, &mut court);
        actor(i, side, &mut stuff, dt);
        let goal = Vec3::new(side.x + side.lane.ball.at.x, side.lane.ball.at.y.clamp(0.7, 1.4), side.lane.ball.at.z);
        side.focus += (goal - side.focus) * (1.0 - (-6.0 * dt).exp());
        let eye = if cams.on() { behind(1.0, side.x, side.focus, true).0 } else { frame(n, std::slice::from_ref(side), 0).0 };
        props(i, side, &mut stuff, eye, guide);
    }
    machines(drill, &mut heads, &mut lamps);
    board(drill, &mut court);
    film(drill, &mut court, &mut cams);
    gaze.0 = Some(drill.sides[0].focus.with_x(drill.sides.iter().map(|s| s.focus.x).sum::<f32>() / n as f32));
    let heat = drill.sides.iter().map(|s| ramp(s.lane.fed)).fold(0.0, f32::max);
    loops.hum(Loop::Murmur, 0, 0.25 + 0.3 * heat + mood.0 * 0.4, 1.0 + mood.0 * 0.12);
    let clock = court.t();
    if drill.sides.iter().all(|s| s.lane.phase == Phase::Over) {
        let until = *drill.closing.get_or_insert(clock + 2.4);
        if clock > until {
            finish(drill, &mut court);
        }
    }
}

fn head(side: &Side) -> Vec3 {
    Vec3::new(side.x + side.lane.body.at.x, 2.55, side.lane.body.at.y)
}

#[allow(clippy::too_many_arguments)]
fn tell(e: News, i: usize, side: &mut Side, kit: &mut Kit, court: &mut Court, cams: &mut Cameras, stuff: &mut Stuff, mood: &mut Mood) {
    let shift = Vec3::X * side.x;
    let feet = side.lane.body.at + Vec2::X * side.x;
    let clock = side.lane.clock;
    match e {
        News::Feed(shot) => {
            side.kind = scene::kind(&shot);
            (side.shot_at, side.aim, side.joy) = (clock, shot.to - MOUTH, None);
            sfx_with(&mut kit.commands, Sfx::Gate, 0.30, 1.6 + 0.5 * ramp(side.lane.fed));
            fx::burst(kit, MOUTH + shift, Color::WHITE, 4, 0.022, 0.9);
        }
        News::Strike { stroke, wait, at } => {
            stuff.act(i, |a| { a.strike(action(stroke), wait).meet(at + shift); });
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.22, 1.5);
        }
        News::Hit { shot, u } => {
            side.kind = scene::kind(&shot);
            impact(kit, court, i, side.lane.ball.at + shift, feet, &shot, u);
        }
        News::Air { late } => {
            let stroke = side.lane.waiting_for().map_or(Stroke::Forehand, |w| w.0);
            stuff.act(i, |a| { a.act(action(stroke)); });
            whiff(kit, court, i, feet, late);
        }
        News::Bounce { at, hard, table } => {
            bounce(kit, at + shift, hard, table);
            if table && hard > 1.2 {
                side.marks[side.next_mark] = (at, clock);
                side.next_mark = (side.next_mark + 1) % MARKS;
            }
        }
        News::Net(_) => sfx_with(&mut kit.commands, Sfx::NetHit, 0.7, 1.4),
        News::Good { at, points } => {
            court.stat(i, "returned", 1.0);
            mood.cheer(0.08);
            fx::pop_text(kit, at + shift + Vec3::Y * 0.35, &format!("+{points}"), 26.0, hex(0x2c9c62), 0.7);
        }
        News::Target { at, points } => {
            prize(kit, court, i, at + shift, "¡Diana!", points, mood);
        }
        News::Can { at, points } => {
            prize(kit, court, i, at + shift, "¡La lata!", points, mood);
            court.stat(i, "can", 1.0);
            sfx_with(&mut kit.commands, Sfx::Bonk, 0.8, 1.7);
            // La lata sale dando vueltas.
            let mesh = kit.cached("lata", scene::can);
            let toy = kit.mats.toy.clone();
            let e = kit.commands.spawn((
                Mesh3d(mesh), MeshMaterial3d(toy), Transform::from_translation(at.with_y(CAN_Y) + shift).with_scale(Vec3::splat(1.5)),
                Debris { velocity: Vec3::new(0.6 * at.x.signum(), 2.6, -1.6), spin: Vec3::new(9.0, 3.0, 6.0), floor: Some(0.06) }, fx::Ttl(2.5),
            )).id();
            fx::loose(kit, e);
        }
        News::Raise(k) => {
            fx::pop_text(kit, head(side) + Vec3::Y * 0.25, &format!("¡Cada bola vale {k}!"), 30.0, GOLD, 1.4);
            sfx(&mut kit.commands, Sfx::Good);
            mood.cheer(0.5);
        }
        News::Miss { left } => {
            side.joy = Some((false, clock));
            sfx_with(&mut kit.commands, Sfx::Bad, 0.6, 1.0);
            mood.sigh();
            cams.rig(i).shake = 0.10;
            let text = match left {
                0 => "¡Se acabó!",
                1 => "Último fallo",
                _ => "Fallo",
            };
            fx::pop_text(kit, head(side) + Vec3::Y * 0.2, text, 30.0, hex(0xc0453c), 1.2);
            if !court.bot(i) {
                court.buzz(i, Haptic::Hit);
            }
        }
        News::Over(dry) => {
            side.joy = Some((dry || side.lane.back >= 20, clock));
            if dry {
                fx::shout(&mut kit.commands, "¡Máquina vacía!", GOLD, 2.0);
                fx::hooray(kit, head(side));
            }
            sfx_with(&mut kit.commands, if side.lane.back >= 20 { Sfx::Cheer } else { Sfx::Clap }, 0.8, 1.0);
            mood.cheer(0.8);
        }
    }
}

fn prize(kit: &mut Kit, court: &mut Court, i: usize, at: Vec3, text: &str, points: u32, mood: &mut Mood) {
    fx::ring(kit, at + Vec3::Y * 0.02, Vec3::Y, GOLD, 0.6);
    fx::burst(kit, at, GOLD, 12, 0.035, 2.2);
    fx::pop_text(kit, at + Vec3::Y * 0.7, &format!("{text} +{points}"), 30.0, hex(0xd98a00), 1.2);
    sfx(&mut kit.commands, Sfx::Good);
    court.buzz(i, Haptic::Good);
    mood.cheer(0.5);
}

fn pad(i: usize, side: &Side, court: &mut Court) {
    if court.bot(i) {
        return;
    }
    let l = &side.lane;
    let pad = || Pad::new(Gesture::Paddle);
    match l.phase {
        Phase::Over => court.watch(i, "¡Hecho!", format!("{} puntos. Mira cómo acaba.", l.points)),
        Phase::Coming if l.countdown().is_some() => court.pad(i, "¡Tu bola!", "Golpea al cerrarse el aro.", true, pad().hint(advice(court, i, &l.shot))),
        _ => court.pad(i, "Atento", "Ya viene otra bola.", true, pad().hint("Pronto cruza; tarde, al otro lado.")),
    }
}

fn actor(i: usize, side: &Side, stuff: &mut Stuff, dt: f32) {
    let l = &side.lane;
    let ball = l.ball.at + Vec3::X * side.x;
    for (_, _, mut t, mut a) in stuff.people.iter_mut().filter(|p| p.1.0 == i) {
        let at = l.body.at + Vec2::X * side.x;
        t.translation = Vec3::new(at.x, 0.0, at.y);
        let turn = Vec2::new((ball.x - at.x).clamp(-1.2, 1.2) * 0.35, -2.2);
        t.rotation = t.rotation.slerp(facing(turn), 1.0 - (-10.0 * dt).exp());
        let base = match (side.joy, l.phase) {
            (Some((true, _)), Phase::Over) => anim::joy(i),
            (Some((false, when)), Phase::Over | Phase::Gone(_)) if l.clock - when > 0.25 || l.phase == Phase::Over => anim::woe(l.lives as usize + i),
            _ => Anim::PaddleReady,
        };
        if !a.busy() || l.phase == Phase::Over {
            a.play(base);
        }
        a.look = Some(Target::World(if l.phase == Phase::Over { ball.with_y(1.4) } else { ball }));
        match l.waiting_for() {
            Some((stroke, left)) if left < 0.50 && l.phase == Phase::Coming => a.wind(action(stroke), 1.0 - ((left - 0.16) / 0.30).clamp(0.0, 1.0)),
            _ => a.unwind(),
        }
    }
}

fn props(i: usize, side: &Side, stuff: &mut Stuff, eye: Vec3, guide: bool) {
    let l = &side.lane;
    let shown = l.fed > 0 && l.phase != Phase::Over;
    let cue = l.countdown().filter(|_| l.body.human && guide).zip(l.due).map(|((left, early), d)| (if d.when > l.clock { d.plan.at } else { l.ball.at }, left, early));
    let sight = Sight { lane: i, x: side.x, at: shown.then_some(l.ball.at), spin: l.ball.spin, kind: side.kind, speed: l.ball.v.length(), eye, cue, marks: &side.marks, clock: l.clock };
    scene::show(&sight, &mut stuff.props, &mut stuff.streaks);
    for (p, mut t) in stuff.props.iter_mut().filter(|p| p.0.0 == i) {
        let (spot, s) = match p.1 {
            Part::Target => (l.ring, RING * (0.94 + 0.06 * (l.clock * 5.0).sin())),
            Part::Can => (l.can, 1.5),
            _ => continue,
        };
        match spot {
            Some((at, _)) => {
                t.translation = Vec3::new(at.x + side.x, CAN_Y, at.y);
                // Aparece creciendo.
                t.scale = t.scale.lerp(Vec3::splat(s), 0.25);
            }
            None => (t.translation.y, t.scale) = (-50.0, Vec3::splat(0.01)),
        }
    }
}

/// La cabeza de la máquina apunta a donde va a lanzar, recula y parpadea.
#[allow(clippy::type_complexity)]
fn machines(drill: &Drill, heads: &mut Query<(&Launcher, &mut Transform), (Without<Prop>, Without<AvatarAnim>)>, lamps: &mut Query<(&Lamp, &mut Transform), (Without<Prop>, Without<AvatarAnim>, Without<Launcher>)>) {
    for (h, mut t) in heads {
        let Some(side) = drill.sides.get(h.0) else { continue };
        let age = side.lane.clock - side.shot_at;
        let kick = (-age * 9.0).exp() * (1.0 - (-age * 60.0).exp());
        let yaw = side.aim.x.atan2(side.aim.z) * 0.9;
        let shiver = if side.lane.phase == Phase::Over { 0.0 } else { 0.012 * ramp(side.lane.fed) * (side.lane.clock * 47.0).sin() };
        let want = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(0.10 - 0.30 * kick);
        t.rotation = t.rotation.slerp(want, 0.35);
        t.translation = Vec3::new(side.x + shiver, MOUTH.y + 0.02 * kick, MOUTH.z - 0.42 - 0.07 * kick);
    }
    for (l, mut t) in lamps {
        let Some(side) = drill.sides.get(l.0) else { continue };
        // Parpadeo, y ojos de sueño al quedarse vacía.
        let blink = (side.lane.clock * 0.37 + l.0 as f32 * 0.4).fract() > 0.97;
        let open = if side.lane.phase == Phase::Over { 0.25 } else if blink { 0.1 } else { 1.0 };
        t.scale = Vec3::new(1.0, open, 1.0);
        t.translation.y = 0.075 * (1.0 - open);
    }
}

fn board(drill: &Drill, court: &mut Court) {
    court.hud.own_cards = false;
    for (i, s) in drill.sides.iter().enumerate() {
        let l = &s.lane;
        let score = l.points.to_string();
        if court.hud.scores[i] != score {
            court.hud.scores[i] = score;
        }
        let note = match (l.phase, l.lives) {
            (Phase::Over, _) => format!("{} devueltas", l.back),
            (_, 1) => "1 vida".into(),
            (_, k) => format!("{k} vidas"),
        };
        if court.hud.notes[i] != note {
            court.hud.notes[i] = note;
        }
        let name = ["racha-0", "racha-1"][i.min(1)];
        if l.streak >= 5 && l.phase != Phase::Over && !court.bot(i) {
            let text = if worth(l.streak) > 1 { format!("seguidas · valen {}", worth(l.streak)) } else { "seguidas".into() };
            let view = (drill.sides.len() > 1 && court.people().len() > 1).then_some(i);
            court.hud.pin(name, 0, view, Corner::TopRight, Piece::Combo { n: l.streak, text });
        } else {
            court.hud.drop(name);
        }
    }
    let me = drill.sides.iter().enumerate().find(|(i, s)| !court.bot(*i) && s.lane.phase != Phase::Over).map(|s| &s.1.lane);
    let clock = me.map_or(String::new(), |l| match l.fed {
        0..=12 => "Calentando".into(),
        13..=40 => "La máquina coge ritmo".into(),
        41..=90 => "¡A toda máquina!".into(),
        n => format!("Quedan {} bolas", LOAD.saturating_sub(n)),
    });
    if court.hud.clock != clock {
        court.hud.clock = clock;
    }
}

fn film(drill: &Drill, court: &mut Court, cams: &mut Cameras) {
    let n = drill.sides.len();
    if drill.closing.is_some() {
        // Con quien más ha hecho.
        cams.aside(true);
        let best = drill.sides.iter().max_by_key(|s| s.lane.points).expect("alguien juega");
        let at = best.lane.body.at + Vec2::X * best.x;
        cams.main.aim(Vec3::new(at.x + 1.2, 1.8, at.y - 3.0), Vec3::new(at.x, 1.15, at.y), 0.72);
        cams.main.speed = 2.2;
        return;
    }
    if cams.on() {
        for i in cams.owners() {
            let s = &drill.sides[i];
            let shot = behind(1.0, s.x, s.focus, true);
            let c = cams.rig(i);
            if c.eye.distance(shot.0) > 3.0 { c.cut_to(shot.0, shot.1, shot.2) } else { c.aim(shot.0, shot.1, shot.2) }
            c.speed = 3.0;
        }
        return;
    }
    let who = court.people().first().copied().unwrap_or(0).min(n - 1);
    let shot = frame(n, &drill.sides, who);
    cams.main.aim(shot.0, shot.1, shot.2);
    cams.main.speed = 3.0;
}

fn finish(drill: &Drill, court: &mut Court) {
    for (i, s) in drill.sides.iter().enumerate() {
        court.best(i, "streak", s.lane.best as f32);
    }
    let marks: Vec<Option<f32>> = drill.sides.iter().map(|s| Some(s.lane.points as f32)).collect();
    let detail = |i: usize| {
        let l = &drill.sides[i].lane;
        let extra = if l.targets > 0 { format!("{} dianas", l.targets) } else { format!("{} perfectas", l.perfect) };
        format!("{} devueltas, racha de {} · {extra}", l.back, l.best)
    };
    let mut reports = rank(&marks, false, detail);
    untie(&mut reports, |i| drill.sides[i].lane.best, |_| "desempata la racha".into());
    court.finish(reports);
}

#[cfg(test)]
mod tests {
    use crate::catalog::{ActivityId, Test};
    use crate::sports::table_tennis::drill::{Lane, LOAD, Phase};
    use crate::sports::table_tennis::rally::Rally;

    /// Los datos que apuntan el partido y el reto son los que miran las insignias.
    #[test]
    fn badges_use_numbers_the_game_keeps() {
        let kept = ["shutout", "rally", "spins", "returned", "streak", "can"];
        for id in [ActivityId::PingPong, ActivityId::Returns] {
            for b in &id.spec().badges {
                if let Test::Stat(name, _) | Test::Total(name, _) | Test::Secret(name, _) = b.test {
                    assert!(kept.contains(&name), "{}: {name}", b.title);
                }
            }
        }
        assert_eq!(ActivityId::PingPong.spec().options.list.len(), crate::sports::table_tennis::rules::TARGETS.len());
    }

    /// Todas se pueden ganar: jugando bien salen en unas cuantas partidas.
    #[test]
    fn badges_are_within_reach() {
        use crate::motion::{Source, Swing};
        use crate::sports::table_tennis::rally::tests::{Hand, play};
        let games: Vec<Rally> = (0..24).map(|s| play(6, [true, false], [0.5, 0.35], 0.0, Hand { sd: 0.06, lapse: 0.0 }, s * 3 + 1).r).collect();
        assert!(games.iter().any(|g| g.score.points[1] == 0 && g.score.winner() == Some(0)), "ninguno en blanco");
        assert!(games.iter().map(|g| g.longest).max() >= Some(25), "{:?}", games.iter().map(|g| g.longest).max());
        assert!(games.iter().map(|g| g.tally[0].spins).sum::<u32>() > 100);
        // El reto, con buenas manos: racha, 99 bolas y alguna lata.
        let mut cans = 0;
        for seed in 0..6 {
            let mut l = Lane::new(true, 0.5, 0.0, seed, seed + 1);
            while l.phase != Phase::Over {
                l.advance(1.0 / 60.0);
                if l.countdown().is_some_and(|c| c.0 <= 0.0) {
                    // Hacia la lata, si la hay.
                    let side = l.can.map_or(0.0, |c| c.0.x.signum());
                    l.swing(&Swing::new(1.0).side(side), Source::Touch);
                }
            }
            assert!(l.best >= 99 && l.back <= LOAD);
            cans += l.cans;
        }
        assert!(cans > 0);
    }
}
