//! La partida en pantalla: turnos, lancha, tabla, trucos con su nombre, cámara, marcador y mandos.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::ai::Pilot;
use super::ride::{Ask, Event, Landing, Rider, STEP, SWIM, Trick, multiplier};
use super::scene::{self, Ridges, TOWER};
use super::tow::{SPEED, Tow};
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::anim::joy;
use crate::avatar::{Action, Anim, AvatarAnim, AvatarParts, Limb, Target};
use crate::catalog::Sport;
use crate::gear;
use crate::geo::*;
use crate::island::Ground;
use crate::kit::Kit;
use crate::motion::{Act, Gesture};
use crate::network::{Haptic, Pad, PadKey};
use crate::play::hud::{Corner, Gauge, Piece};
use crate::play::replay::{APART, Recorded, Replay, Shot};
use crate::play::views::Cameras;
use crate::play::wake::{self, Shape, Spray, Wake};
use crate::play::{Actor, Court, Match, Report, crowd, fx, intro::Skip, leaders, rank, untie};
use crate::progress::Progress;
use crate::state::*;

const GOLD: Color = hex(0xffc93c);
const TEAL: Color = hex(0x18b6b0);
const PINK: Color = hex(0xff5f9e);
/// Subir a la tabla, y saludar al acabar.
const RISE: f32 = 2.3;
const BOW: f32 = 2.6;
/// Sin tocar el mando tanto rato, se le recuerda qué hacer.
const NUDGE: f32 = 7.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Rise,
    Ride,
    Bow,
    /// Quien ha ganado, con sus fuegos.
    Finale,
}

#[derive(Resource)]
pub struct Stage {
    tow: Tow,
    boat: Entity,
    /// Foco de noche.
    lamp: Option<Entity>,
    avatars: Vec<Entity>,
    cords: Vec<Entity>,
    foam: Entity,
    trail: Entity,
    riders: Vec<Rider>,
    pilot: Pilot,
    turn: usize,
    part: Part,
    t: f32,
    /// Resto de tiempo que no llega a un paso.
    rest: f32,
    /// Lo que dura una pasada.
    span: f32,
    /// Tirón y truco pedidos desde el último paso.
    hop: Option<f32>,
    trick: Option<Trick>,
    /// Quién ha saludado ya desde el aire, y si es ahora mismo.
    waved: Vec<bool>,
    hello: bool,
    idle: f32,
    /// Metro por el que iba la tabla, para saber si pisa una rampa.
    before: f32,
    roll: f32,
    heading: Vec3,
    drip: f32,
    win: usize,
    /// Desde dónde se saltó por última vez, y el mejor salto de la pasada: se repite al acabarla.
    off: Vec3,
    best: Option<Leap>,
    last_replay: f32,
    prepared: bool,
}

/// Un salto para repetir.
struct Leap {
    points: u32,
    /// Segundos de vuelo, y lo que falta para apartarlo con su caída entera.
    air: f32,
    wait: f32,
    shot: Shot,
}
/// Lo que se ve antes y después del vuelo.
const ROUND: f32 = 0.35;

pub fn setup(mut kit: Kit, session: Res<Session>, lobby: Res<Lobby>, game: Res<Match>, progress: Res<Progress>, mut cams: Cameras) {
    let root = fx::scene_root(&mut kit);
    let n = session.len();
    let mut tow = Tow::new();
    tow.s = 60.0;
    let spot = tow.boat();
    let boat = scene::crew(&mut kit, Transform::from_translation(spot.pos).with_rotation(facing(spot.dir)));
    kit.commands.entity(boat).insert(Recorded);
    let mut kids = vec![boat, scene::ridges(&mut kit)];
    for r in &tow.ramps {
        kids.push(scene::ramp(&mut kit, r));
    }
    // De noche, un foco sigue por la espalda a quien va en el agua: es a quien hay que ver.
    let night = lobby.daytime == Daytime::Night;
    let lamp = night.then(|| fx::lamp(&mut kit, spot.pos, hex(0xffe6bd), 240_000.0, 11.0));
    kids.extend(lamp);
    let (mut avatars, mut cords) = (vec![], vec![]);
    for i in 0..n {
        let points = if game.champion == Some(i) { crate::progress::skill::CHAMPION } else { progress.skill(&session.players[i].spec.id, Sport::Wakeboard) };
        let e = fx::player(&mut kit, &session, i, Transform::from_xyz(0.0, -60.0, 0.0), Anim::Board);
        let handle = scene::equip(&mut kit, e, gear::Look::of(PLAYER_COLORS[i], points), night);
        fx::name_over(&mut kit, e, i, &session, 2.35);
        let cord = gear::cord(&mut kit, (boat, TOWER), (handle, Vec3::ZERO), 0.15, hex(0xfff3dc));
        kit.commands.entity(cord).insert(Visibility::Hidden);
        avatars.push(e);
        cords.push(cord);
    }
    let foam = wake::spawn(&mut kit, Shape { wide: 1.0, spread: 2.1, life: 7.0, core: 0.9, arms: 0.5, gap: 1.6 });
    let trail = wake::spawn(&mut kit, Shape { wide: 0.18, spread: 0.45, life: 2.6, core: 0.95, arms: 0.6, gap: 0.8 });
    wake::pool(&mut kit, 260);
    kids.extend(avatars.iter().chain(&cords).copied());
    kit.adopt(root, &kids);
    // Con muchos jugadores, pasadas más cortas.
    let span = match n { 0..=2 => 50.0, 3..=4 => 42.0, 5..=6 => 34.0, _ => 30.0 };
    let dir = tow.board(0.0).1;
    cams.main.cut_to(spot.pos + right(dir) * 6.0 + dir * 9.0 + Vec3::Y * 2.0, spot.pos + Vec3::Y * 1.0, 0.8);
    kit.commands.insert_resource(Stage {
        tow, boat, lamp, avatars, cords, foam, trail, riders: vec![Rider::default(); n], pilot: Pilot::new(0.5, 1), turn: 0, part: Part::Rise, t: -1.0, rest: 0.0, span,
        hop: None, trick: None, waved: vec![false; n], hello: false, idle: 0.0, before: 0.0, roll: 0.0, heading: dir, drip: 0.0, win: 0,
        off: Vec3::ZERO, best: None, last_replay: -APART, prepared: false,
    });
}

fn right(dir: Vec3) -> Vec3 {
    Vec3::new(-dir.z, 0.0, dir.x)
}

/// Con el +Z hacia `dir`.
fn facing(dir: Vec3) -> Quat {
    Quat::from_rotation_y(dir.x.atan2(dir.z))
}

/// Lo que rodea a la partida.
#[derive(SystemParam)]
pub struct Around<'w, 's> {
    ground: Res<'w, Ground>,
    crowd: ResMut<'w, crowd::Mood>,
    gaze: ResMut<'w, crowd::Gaze>,
    loops: ResMut<'w, Loops>,
    spray: ResMut<'w, Spray>,
    time: Res<'w, Time>,
    skip: Skip<'w, 's>,
    ridges: Query<'w, 's, (&'static Ridges, &'static Mesh3d)>,
    wakes: Query<'w, 's, &'static mut Wake>,
    shown: Query<'w, 's, &'static mut Visibility>,
    parts: Query<'w, 's, (Entity, &'static AvatarParts), With<Actor>>,
    replay: ResMut<'w, Replay>,
}

pub fn play(mut kit: Kit, mut court: Court, mut stage: ResMut<Stage>, mut cams: Cameras, mut w: Around, mut actors: Query<(&mut Transform, &mut AvatarAnim), With<Actor>>, mut others: Query<&mut Transform, Without<Actor>>) {
    let st = &mut *stage;
    let (dt, i) = (court.dt(), st.turn);
    let now = w.time.elapsed_secs_wrapped();
    if !std::mem::replace(&mut st.prepared, true) {
        for (e, parts) in &w.parts {
            kit.commands.entity(e).insert(Recorded);
            parts.joints.iter().for_each(|j| { kit.commands.entity(*j).insert(Recorded); });
        }
    }
    if let Some(b) = &mut st.best && b.wait > 0.0 {
        b.wait -= dt;
        if b.wait <= 0.0 { w.replay.keep(b.air + 2.0 * ROUND) }
    }
    // El primer turno se da en el primer fotograma.
    if st.t < 0.0 {
        begin(&mut court, st, 0, &mut cams, &mut w, &mut actors);
    }
    let ready = st.part != Part::Rise || court.ready();
    st.t += dt;
    st.tow.run(dt);
    let mut events = vec![];
    match st.part {
        Part::Rise => {
            if let Ok((_, mut a)) = actors.get_mut(st.avatars[i]) && st.t > 0.9 && a.acting().is_none() && st.t < 1.2 {
                a.act(Action::GetUp);
            }
            if st.t > RISE && ready {
                (st.part, st.t) = (Part::Ride, 0.0);
                if let Ok((_, mut a)) = actors.get_mut(st.avatars[i]) { a.play(Anim::Board) }
                sfx(&mut kit.commands, Sfx::Whistle);
            }
        }
        Part::Ride => ride(&mut court, st, dt, &mut events),
        Part::Bow => {
            let quick = court.people().is_empty() || court.bot(i) && w.skip.pressed();
            let watched = court.people().contains(&i) && court.t() > st.last_replay + APART;
            if st.t > BOW && watched && let Some(b) = st.best.take() {
                st.last_replay = court.t();
                w.replay.start_kept(0.8, b.shot, &mut cams.main);
                // Nadie más mueve la cámara hasta que acabe.
                return;
            } else if st.t > BOW || quick && st.t > 1.2 {
                if i + 1 < court.n() {
                    begin(&mut court, st, i + 1, &mut cams, &mut w, &mut actors);
                } else {
                    finale(&mut kit, &mut court, st, &mut cams, &mut w, &mut actors);
                }
            }
        }
        Part::Finale => {
            if st.t > 3.6 {
                court.finish(reports(&st.riders));
            }
        }
    }
    for e in events {
        react(&mut kit, &mut court, st, &mut cams, &mut w, &mut actors, e);
    }
    if std::mem::take(&mut st.hello) && let Ok((at, mut a)) = actors.get_mut(st.avatars[st.turn]) {
        a.reach(Limb::LeftHand, Target::On(st.avatars[st.turn], Vec3::new(0.55, 2.15, 0.15)));
        fx::pop_text(&mut kit, at.translation + Vec3::Y * 2.5, "¡Hola a todos!", 32.0, PINK, 1.4);
        w.crowd.cheer(1.0);
        w.gaze.wave();
    }
    if st.part == Part::Ride && st.t > st.span && st.riders[st.turn].air == 0.0 {
        bow(&mut kit, &mut court, st, &mut w, &mut actors);
    }
    draw(st, dt, now, &mut kit, &mut w, &mut actors, &mut others);
    camera(st, &mut cams);
    board(&mut court, st);
    pads(&mut court, st);
}

/// Le toca a otro: al agua, con la lancha tirando ya.
fn begin(court: &mut Court, st: &mut Stage, i: usize, cams: &mut Cameras, w: &mut Around, actors: &mut Query<(&mut Transform, &mut AvatarAnim), With<Actor>>) {
    court.begin_turn(i);
    for (k, e) in st.avatars.iter().enumerate() {
        if let Ok((mut at, mut a)) = actors.get_mut(*e) {
            a.look = None;
            a.release(Limb::LeftHand);
            if k == i { a.play(Anim::Float) } else { at.translation.y = -60.0 }
        }
        if let Ok(mut v) = w.shown.get_mut(st.cords[k]) {
            *v = if k == i { Visibility::Inherited } else { Visibility::Hidden };
        }
    }
    (st.turn, st.part, st.t, st.rest, st.idle, st.roll) = (i, Part::Rise, 0.0, 0.0, 0.0, 0.0);
    (st.hop, st.trick, st.best) = (None, None, None);
    st.pilot = Pilot::new(court.prowess(i), rand::random());
    let (at, dir) = st.tow.board(0.0);
    st.before = st.tow.trail(0.0);
    st.heading = dir;
    // De lado y a ras de agua; al levantarse, la cámara se va detrás.
    cams.main.cut_to(at + right(dir) * 3.6 + dir * 3.4 + Vec3::Y * 1.0, at + Vec3::Y * 0.9, 0.78);
}

/// La pasada: gestos, CPU y física a paso fijo.
fn ride(court: &mut Court, st: &mut Stage, dt: f32, out: &mut Vec<Event>) {
    let i = st.turn;
    for (k, act) in court.moves() {
        if k != i {
            continue;
        }
        st.idle = 0.0;
        match act {
            Act::Hop(p) => st.hop = Some(p),
            Act::Key(3) => {
                if st.riders[i].air > 0.0 && !st.waved[i] {
                    (st.waved[i], st.hello) = (true, true);
                    court.stat(i, "wave", 1.0);
                }
            }
            // En el agua, un botón de truco salta y lo deja pedido.
            Act::Key(k) if (k as usize) < 3 => {
                st.trick = Some(Trick::ALL[k as usize]);
                if st.riders[i].air == 0.0 { st.hop = Some(0.8) }
            }
            _ => {}
        }
    }
    let c = court.control(i);
    if c.lean.length() > 0.25 { st.idle = 0.0 } else { st.idle += dt }
    let bot = court.bot(i);
    let help = if bot { 0.0 } else { court.ease(i, 1.0, 0.45, 0.0) };
    st.rest += dt;
    while st.rest >= STEP {
        st.rest -= STEP;
        let r = &mut st.riders[i];
        let ask = if bot {
            st.pilot.ask(r)
        } else {
            // El truco pedido espera a que se despegue.
            let trick = if r.air > 0.06 && r.doing.is_none() { st.trick.take() } else { None };
            Ask { lean: c.lean.to_array(), hop: st.hop.take(), trick }
        };
        r.step(ask, help, out);
        let s = st.tow.trail(r.x);
        if r.air == 0.0 && st.tow.kicked(st.before, s, r.x).is_some() {
            r.ramp(out);
        }
        st.before = s;
    }
    if st.riders[i].air == 0.0 && st.riders[i].to_crest().is_none() {
        st.trick = None;
    }
}

/// Lo que se ve y se oye de cada cosa que pasa.
fn react(kit: &mut Kit, court: &mut Court, st: &mut Stage, cams: &mut Cameras, w: &mut Around, actors: &mut Query<(&mut Transform, &mut AvatarAnim), With<Actor>>, e: Event) {
    let i = st.turn;
    let (at, dir) = st.tow.board(st.riders[i].x);
    let pos = at + Vec3::Y * st.riders[i].y;
    let Ok((_, mut a)) = actors.get_mut(st.avatars[i]) else { return };
    match e {
        Event::Jump { timing, level, ramp } => {
            st.off = pos;
            w.spray.fan(6 + 3 * level as usize, pos, dir * SPEED * 0.55 + Vec3::Y * (2.0 + 0.6 * level as f32), 1.6, 0.11, 0.7);
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.5 + 0.1 * level as f32, 1.35 - 0.1 * level as f32);
            court.buzz(i, Haptic::Good);
            a.act(Action::BoardJump);
            if level >= 3 {
                w.crowd.cheer(0.12 * level as f32);
            }
            let text = if ramp { "¡Rampa!".into() } else if timing > 0.9 && level >= 3 { "¡En la cresta!".to_string() } else { String::new() };
            if !text.is_empty() {
                fx::pop_text(kit, pos + Vec3::Y * 2.4, &text, 30.0, GOLD, 0.9);
            }
            court.best(i, "level", level as f32);
        }
        Event::Trick(t) => {
            // El movimiento dura lo que el truco.
            a.strike(Action::Trick(t as u8), t.time() * 0.58);
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.6, 1.5 - 0.15 * t as u8 as f32);
        }
        Event::Land { how, tricks, points, air } => {
            a.release(Limb::LeftHand);
            let hit = (air * 0.8).min(1.0);
            w.spray.fan((6.0 + 16.0 * hit) as usize, pos, dir * SPEED * 0.6 + Vec3::Y * (2.0 + 2.6 * hit), 1.6 + 1.6 * hit, 0.12, 0.8);
            w.spray.plunge(kit, pos, if air > 0.8 { 0.9 } else { 0.35 });
            cams.main.shake += 0.16 * hit;
            court.buzz(i, Haptic::Hit);
            court.stat(i, "air", air);
            court.best(i, "combo", st.riders[i].best_combo as f32);
            if points <= 5 {
                return;
            }
            // Agrupa los repetidos: «Doble mortal».
            let name = title(&tricks);
            let (word, color) = match how { Landing::Perfect => ("¡Caída perfecta!", GOLD), Landing::Good => ("¡Buena!", TEAL), Landing::Shaky => ("Por los pelos", hex(0x8795a6)) };
            let big = if name.is_empty() { word.to_string() } else { name };
            fx::shout(&mut kit.commands, &format!("{big}  +{points}"), if tricks.is_empty() { color } else { PINK }, 1.2);
            sfx_with(&mut kit.commands, if how == Landing::Shaky { Sfx::Bonk } else { Sfx::Good }, 0.9, 1.0 + 0.04 * st.riders[i].combo.min(10) as f32);
            if !tricks.is_empty() && st.best.as_ref().is_none_or(|b| points > b.points) {
                // De lado y a ras de agua, desde la otra banda: así la rampa, si la hay, queda detrás.
                let mid = st.off.lerp(pos, 0.5).with_y(at.y);
                let side = right(dir) * if st.riders[i].x < 0.0 { 1.0 } else { -1.0 };
                st.best = Some(Leap { points, air, wait: ROUND, shot: (mid + side * 9.5 + dir * 2.0 + Vec3::Y * 1.6, mid + Vec3::Y * 2.3, 0.90) });
            }
            if how == Landing::Perfect {
                fx::sparks(kit, pos + Vec3::Y * 0.5, Vec3::Y, GOLD, 0.9);
            }
            if !tricks.is_empty() {
                w.crowd.cheer(0.3 + 0.2 * tricks.len() as f32);
                if points >= 150 { sfx(&mut kit.commands, Sfx::Cheer) }
            }
        }
        Event::Fall => {
            a.release(Limb::LeftHand);
            a.act(Action::Wipeout);
            w.spray.plunge(kit, at, 1.0);
            w.spray.fan(20, at, dir * SPEED * 0.4 + Vec3::Y * 4.0, 3.2, 0.16, 1.0);
            fx::shout(&mut kit.commands, "¡Al agua!", hex(0x2f9ee0), 1.1);
            sfx(&mut kit.commands, Sfx::Aww);
            court.buzz(i, Haptic::Hit);
            cams.main.shake += 0.3;
            w.crowd.sigh();
        }
        Event::Up => {
            a.play(Anim::Board);
        }
    }
}

/// Nombre de lo hecho en un salto.
fn title(tricks: &[Trick]) -> String {
    let mut names: Vec<String> = vec![];
    for t in Trick::ALL.iter().rev() {
        match tricks.iter().filter(|x| *x == t).count() {
            0 => {}
            1 => names.push(t.name().into()),
            2 => names.push(format!("Doble {}", t.name().to_lowercase())),
            _ => names.push(format!("Triple {}", t.name().to_lowercase())),
        }
    }
    names.join(" y ")
}

/// Fin de la pasada: saluda, y se dice cómo ha quedado.
fn bow(kit: &mut Kit, court: &mut Court, st: &mut Stage, w: &mut Around, actors: &mut Query<(&mut Transform, &mut AvatarAnim), With<Actor>>) {
    let i = st.turn;
    (st.part, st.t) = (Part::Bow, 0.0);
    st.riders[i].down = None;
    let score = st.riders[i].score;
    let first = (0..court.n()).filter(|k| *k < i).all(|k| st.riders[k].score < score);
    if let Ok((_, mut a)) = actors.get_mut(st.avatars[i]) {
        a.play(Anim::Board);
        a.reach(Limb::LeftHand, Target::On(st.avatars[i], Vec3::new(0.50, 2.20, 0.10)));
    }
    let text = if court.n() > 1 && first && i > 0 { format!("{score} puntos: ¡en cabeza!") } else { format!("{score} puntos") };
    fx::shout(&mut kit.commands, &text, PLAYER_COLORS[i], 2.2);
    sfx(&mut kit.commands, if score > 0 { Sfx::Cheer } else { Sfx::Aww });
    w.crowd.cheer(0.8);
    w.gaze.wave();
    court.hud.drop("racha");
    court.hud.drop("cresta");
}

fn finale(kit: &mut Kit, court: &mut Court, st: &mut Stage, cams: &mut Cameras, w: &mut Around, actors: &mut Query<(&mut Transform, &mut AvatarAnim), With<Actor>>) {
    let won = leaders(&reports(&st.riders));
    let win = won.first().copied().unwrap_or(0);
    court.hail(won);
    (st.part, st.t, st.win) = (Part::Finale, 0.0, win);
    for (k, e) in st.avatars.iter().enumerate() {
        if let Ok((mut at, mut a)) = actors.get_mut(*e) {
            a.release(Limb::LeftHand);
            if k == win { a.play(joy(win)) } else { at.translation.y = -60.0 }
        }
        if let Ok(mut v) = w.shown.get_mut(st.cords[k]) { *v = Visibility::Hidden }
    }
    let p = st.tow.boat().pos;
    let dir = st.tow.boat().dir;
    cams.main.cut_to(p - dir * 7.0 + right(dir) * 2.0 + Vec3::Y * 2.4, p + Vec3::Y * 1.6, 0.72);
    for (k, x) in [-8.0f32, 0.0, 8.0].into_iter().enumerate() {
        fx::firework(kit, p + dir * 34.0 + right(dir) * x + Vec3::Y * (10.0 + 2.0 * k as f32), PLAYER_COLORS[(win + k) % 8], 1.6);
    }
    if court.n() == 1 {
        fx::shout(&mut kit.commands, "¡Menuda pasada!", PLAYER_COLORS[win], 2.8);
    }
    sfx(&mut kit.commands, Sfx::Cheer);
    w.crowd.cheer(1.0);
}

/// Coloca la lancha, su estela y a quien va en la tabla.
#[allow(clippy::too_many_arguments)]
fn draw(st: &mut Stage, dt: f32, now: f32, kit: &mut Kit, w: &mut Around, actors: &mut Query<(&mut Transform, &mut AvatarAnim), With<Actor>>, others: &mut Query<&mut Transform, Without<Actor>>) {
    let clock = w.time.elapsed_secs();
    let ease = |k: f32| 1.0 - (-k * dt).exp();
    let boat = st.tow.boat();
    let h = w.ground.swell(boat.pos.x, boat.pos.z, now);
    // Se inclina hacia dentro de la curva y va con el morro alto.
    let ahead = st.tow.curve.at((st.tow.s + 8.0).rem_euclid(st.tow.curve.length())).dir;
    let bend = boat.dir.xz().angle_to(ahead.xz());
    let ship = Transform::from_translation(boat.pos.with_y(h + 0.10 + 0.03 * (now * 5.0).sin()))
        .with_rotation(facing(boat.dir) * Quat::from_rotation_x(-0.055 - 0.012 * (now * 4.1).sin()) * Quat::from_rotation_z(bend * 0.9));
    if let Ok(mut at) = others.get_mut(st.boat) {
        *at = ship;
    }
    scene::flow(&w.ridges, &mut kit.meshes, &st.tow, &w.ground, now);
    let stern = boat.pos - boat.dir * 3.0;
    if let Ok(mut k) = w.wakes.get_mut(st.foam) {
        k.mark(stern, boat.dir, 0.85, clock);
    }
    st.drip += dt * 26.0;
    let drips = st.drip as usize;
    st.drip -= drips as f32;
    for _ in 0..drips {
        w.spray.fan(1, stern + Vec3::Y * 0.1, boat.dir * SPEED * 0.45 + Vec3::Y * 2.6, 1.5, 0.12, 0.6);
    }
    w.loops.hum(Loop::Engine, 0, 0.24, 0.72 + 0.02 * (now * 1.7).sin());
    let mut shine = |to: Vec3| if let Some(mut t) = st.lamp.and_then(|e| others.get_mut(e).ok()) { t.translation = to };
    if st.part == Part::Finale {
        shine(ship * Vec3::new(0.6, 3.3, -3.4));
        // En la bañera de la lancha, con todos los honores.
        if let Ok((mut at, _)) = actors.get_mut(st.avatars[st.win]) {
            *at = ship * Transform::from_xyz(0.35, 0.45, -1.35).with_rotation(Quat::from_rotation_y(std::f32::consts::PI));
        }
        return;
    }
    let i = st.turn;
    let r = &st.riders[i];
    let (at, dir) = st.tow.board(r.x);
    let sea = w.ground.swell(at.x, at.z, now);
    let deck = st.tow.deck(st.tow.trail(r.x), r.x).unwrap_or(0.0);
    let swim = st.part == Part::Rise && st.t < 1.3 || r.down.is_some();
    let y = if swim { 0.0 } else { r.y.max(deck) + 0.03 };
    let pos = at.with_y(sea + y);
    // El canto que clava, y el morro hacia donde cruza.
    let lean = if swim { 0.0 } else { r.lean };
    st.roll += (lean * if r.air > 0.0 { 0.15 } else { 0.42 } - st.roll) * ease(9.0);
    let way = (dir * SPEED + right(dir) * r.vx * 0.8).normalize_or(dir);
    st.heading = st.heading.lerp(way, ease(10.0)).normalize_or(way);
    shine(pos - dir * 1.9 + right(dir) * 0.7 + Vec3::Y * 2.1);
    if let Ok((mut t, mut a)) = actors.get_mut(st.avatars[i]) {
        t.translation = pos;
        // El +X del avatar va hacia delante; se tumba hacia el lado al que cruza.
        let yaw = (-st.heading.z).atan2(st.heading.x);
        let slope = if deck > 0.05 && r.air == 0.0 { 0.35 } else if r.air > 0.0 { (r.vy / 14.0).clamp(-0.3, 0.4) } else { 0.0 };
        t.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(slope) * Quat::from_rotation_x(st.roll);
        a.lean = Vec2::new(lean, if r.air > 0.0 { 0.4 } else { 0.0 });
        if let Some(s) = r.down && s > SWIM - 1.1 && s < SWIM - 0.8 && a.acting().is_none() {
            a.act(Action::GetUp);
        }
    }
    let wet = r.air == 0.0 && !swim;
    if let Ok(mut k) = w.wakes.get_mut(st.trail) {
        k.mark(at, st.heading, if wet { 0.55 + 0.45 * r.lean.abs() } else { 0.0 }, clock);
    }
    if wet && deck == 0.0 {
        // Cortina de agua del canto.
        let much = (r.lean.abs() * 0.6 + r.vx.abs() / 9.0 * 0.5).min(1.0);
        let k = (dt * (14.0 + 60.0 * much) + rand::random::<f32>()) as usize;
        let side = -right(dir) * r.lean.signum();
        w.spray.fan(k, pos + side * 0.15, side * (1.2 + 3.4 * much) + Vec3::Y * (1.2 + 2.2 * much) + dir * SPEED * 0.6, 0.6, 0.06 + 0.06 * much, 0.55);
        w.loops.hum(Loop::Water, 0, 0.18 + 0.30 * much, 0.9 + 0.3 * much);
    } else if r.air > 0.3 {
        w.loops.hum(Loop::Wind, 0, 0.30, 1.1);
    }
}

fn camera(st: &Stage, cams: &mut Cameras) {
    const SPEED_K: f32 = 6.0;
    let rig = &mut cams.main;
    rig.speed = SPEED_K;
    let boat = st.tow.boat();
    // El muelle va por detrás: se le pide el sitio al que llegará.
    let lead = 2.0 / (SPEED_K * 1.75);
    match st.part {
        Part::Finale => {
            let p = boat.pos + boat.dir * SPEED * lead;
            let a = 0.5 + st.t * 0.12;
            rig.aim(p - boat.dir * 6.8 * a.cos() + right(boat.dir) * 6.8 * a.sin() + Vec3::Y * 2.3, p + Vec3::Y * 1.75, 0.66);
        }
        Part::Rise if st.t < 1.2 => {
            let (at, dir) = st.tow.board(0.0);
            let p = at + dir * SPEED * lead;
            rig.aim(p + right(dir) * 3.6 + dir * (3.2 - st.t) + Vec3::Y * 1.0, p + Vec3::Y * 0.9, 0.78);
        }
        part => {
            let r = &st.riders[st.turn];
            let (at, dir) = st.tow.board(r.x);
            let p = at + (dir * SPEED + right(dir) * r.vx * 0.7) * lead;
            // Baja y pegada tras la tabla; en el aire se queda abajo, mirando hacia arriba.
            let back = if part == Part::Bow { 5.2 - 9.4 * (st.t / 1.2).min(1.0) } else { 5.9 };
            let side = if part == Part::Bow { 2.6 } else { -r.x * 0.16 };
            let eye = p - dir * back + right(dir) * side + Vec3::Y * (1.65 + 0.25 * r.y);
            let look = if part == Part::Bow { p + Vec3::Y * 1.1 } else { p + dir * 5.0 - right(dir) * r.x * 0.22 + Vec3::Y * (0.45 + 0.72 * r.y) };
            rig.aim(eye, look, if part == Part::Bow { 0.72 } else { 0.98 + 0.04 * r.y });
        }
    }
    rig.shake = rig.shake.min(0.6);
}

fn board(court: &mut Court, st: &Stage) {
    for k in 0..court.n() {
        court.hud.scores[k] = st.riders[k].score.to_string();
        court.hud.notes[k] = if k == st.turn && st.part == Part::Ride { format!("Racha {}", st.riders[k].combo) } else { String::new() };
    }
    let i = st.turn;
    let r = &st.riders[i];
    court.hud.hint.clear();
    if st.part != Part::Ride {
        court.hud.clock.clear();
        court.hud.subtitle.clear();
        return;
    }
    let left = (st.span - st.t).max(0.0).ceil() as u32;
    court.hud.clock = if left == 1 { "Queda 1 s".into() } else { format!("Quedan {left} s") };
    // A quién hay que ganar.
    let top = (0..i).max_by_key(|k| st.riders[*k].score);
    court.hud.subtitle = match top {
        Some(k) if st.riders[k].score >= r.score => format!("A batir: {} de {}", st.riders[k].score, court.session.name(k)),
        Some(_) => "¡En cabeza!".into(),
        None => String::new(),
    };
    if r.combo > 1 {
        court.hud.pin("racha", 0, None, Corner::TopRight, Piece::Combo { n: r.combo, text: format!("puntos por {}", crate::play::decimal(multiplier(r.combo), 1)) });
    } else {
        court.hud.drop("racha");
    }
    // Lo cerca que está la cresta: se llena justo cuando hay que saltar.
    let near = r.to_crest().map_or(0.0, |t| (1.0 - t / 0.9).clamp(0.0, 1.0));
    let label = if r.air > 0.0 { "¡En el aire!" } else if near > 0.62 { "¡Salta!" } else { "Cresta" };
    court.hud.pin("cresta", 0, None, Corner::Bottom, Piece::Bar(Gauge { label: label.into(), value: if r.air > 0.0 { 1.0 - r.air / r.flight.max(0.1) } else { (near * 24.0).round() / 24.0 }, color: if near > 0.62 { GOLD } else { TEAL }, sweet: Some((0.82, 1.0)) }));
    if !court.bot(i) && st.idle > NUDGE {
        court.hud.hint = court.say(i, "Inclina el móvil para cruzar la estela.", "Desliza la palanca para cruzar la estela.").into();
    }
}

fn pads(court: &mut Court, st: &Stage) {
    let i = st.turn;
    if court.bot(i) || !matches!(st.part, Part::Ride | Part::Rise) || !court.ready() {
        return;
    }
    let r = &st.riders[i];
    let near = r.to_crest().is_some_and(|t| t < 0.35);
    let up = r.air > 0.0;
    let (title, text) = if st.part == Part::Rise {
        ("¡Prepárate!", "La lancha ya tira.")
    } else if r.down.is_some() {
        ("¡Al agua!", "Enseguida te levantas.")
    } else if up {
        ("¡Haz un truco!", court.say(i, "Inclina o toca un botón.", "Toca un botón."))
    } else if near {
        (court.say(i, "¡Tirón arriba!", "¡Salta!"), "Es la cresta.")
    } else if r.x.abs() < 4.2 && r.vx.abs() < 2.0 {
        (court.say(i, "Inclina a un lado", "Desliza a un lado"), "Ábrete para coger carrera.")
    } else {
        ("Cruza la estela", court.say(i, "Tirón arriba en la cresta.", "Salta en la cresta."))
    };
    let keys = vec![PadKey::new("Agarre").color("turquesa"), PadKey::new("Giro").color("morado"), PadKey::new("Mortal").color("coral"), PadKey::new("Saludar").off(!up || st.waved[i])];
    let near = r.to_crest().map_or(0.0, |t| (1.0 - t / 0.9).clamp(0.0, 1.0));
    court.pad(i, title, text, st.part == Part::Ride, Pad::new(Gesture::Board).keys(keys).gauge((near * 12.0).round() / 12.0));
}

/// Con los mismos puntos, gana la racha más larga.
fn reports(riders: &[Rider]) -> Vec<Report> {
    let marks: Vec<Option<f32>> = riders.iter().map(|r| Some(r.score as f32)).collect();
    let mut v = rank(&marks, false, |i| {
        let r = &riders[i];
        let tricks: u32 = r.made.iter().sum();
        format!("{} puntos, {tricks} {} y racha de {}", r.score, if tricks == 1 { "truco" } else { "trucos" }, r.best_combo)
    });
    untie(&mut v, |i| riders[i].best_combo, |_| "desempata la racha".into());
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tricks_have_a_readable_name() {
        assert_eq!(title(&[]), "");
        assert_eq!(title(&[Trick::Flip]), "Mortal");
        assert_eq!(title(&[Trick::Grab, Trick::Flip]), "Mortal y Agarre");
        assert_eq!(title(&[Trick::Spin, Trick::Spin]), "Doble giro");
    }

    #[test]
    #[ignore = "fotos con una persona"]
    fn boards_with_people() {
        let mut pilot = Pilot::new(0.9, 5);
        crate::play::trial::film(crate::catalog::ActivityId::Wakeboard, |world, people| {
            let Some(st) = world.get_resource::<Stage>() else { return vec![] };
            let i = st.turn;
            if st.part != Part::Ride || i >= people {
                return vec![];
            }
            // Se mira a mitad de cada fotograma: con su error, como una persona.
            let ask = pilot.ask(&st.riders[i]);
            world.resource_mut::<crate::motion::Controls>().0[i].lean = Vec2::from(ask.lean);
            let act = ask.hop.map(Act::Hop).or(ask.trick.map(|t| Act::Key((t as u8).min(2))));
            act.map(|act| crate::motion::Move { seat: i, act }).into_iter().collect()
        });
    }
}
