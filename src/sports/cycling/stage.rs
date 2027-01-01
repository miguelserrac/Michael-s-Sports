//! La etapa en pantalla: ciclistas, cámaras, marcador, mandos y llegada.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::course::Course;
use super::physics::PACE;
use super::run::{Event, Rule, Run};
use super::scene::{self, Beam, Bottle, CORAL, GOLD, TEAL};
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::{Anim, AvatarAnim, Limb, Target};
use crate::catalog::Sport;
use crate::gear::{self, Piece as Gear, Ride};
use crate::geo::*;
use crate::island::Ground;
use crate::kit::Kit;
use crate::motion::{Act, Gesture};
use crate::network::{Haptic, Pad};
use crate::play::hud::{Corner, Map, Piece, over_card, small_map};
use crate::play::race::clock;
use crate::play::replay::{Recorded, Replay};
use crate::play::rush::{self, Rush};
use crate::play::views::{Cameras, Only, lettering, slot, spare};
use crate::play::{Court, Match, Report, crowd, decimal, fx};
use crate::progress::Progress;
use crate::state::*;

/// Lo que dura el final antes de la tabla.
const FINALE: f32 = 4.4;
/// Lo que se sigue rodando después de que llegue la última persona.
const LINGER: f32 = 1.3;
/// Más lejos que esto de quien mira, no se dibuja a nadie.
const FAR: f32 = 130.0;
const CHASE: f32 = 9.0;
/// Metros hasta los que se rotula a los demás: más lejos, los nombres se amontonan en el horizonte.
const NAMED: f32 = 34.0;
/// Colores del pelotón, que no son de ningún jugador.
const JERSEYS: [Color; 4] = [hex(0xe9e2d4), hex(0x8fa7b8), hex(0xc9b48a), hex(0x9fb79a)];

/// Lo que se ve de uno.
struct Racer {
    bike: Entity,
    avatar: Entity,
    /// Metros rodados, para las ruedas.
    rolled: f32,
    up: bool,
    /// Lo que se levanta su cámara cuando alguien la tapa por detrás.
    hop: f32,
    dust: f32,
}

#[derive(Resource)]
pub struct Stage {
    run: Run,
    racers: Vec<Racer>,
    rushes: Vec<(usize, Entity)>,
    map: Map,
    split: Vec<usize>,
    end: Option<f32>,
    /// Lo último que se ha avisado a cada uno: quedan 1000 m o menos, y esprint.
    told: Vec<u8>,
    shot: (usize, f32),
    replayed: bool,
}

#[cfg(test)]
impl Stage {
    /// Segundos de carrera, y los que lleva el final.
    pub fn moment(&self) -> (f32, Option<f32>) {
        (self.run.race.clock, self.end)
    }
}

pub fn setup(mut kit: Kit, session: Res<Session>, seats: Res<Seats>, game: Res<Match>, progress: Res<Progress>, lobby: Res<Lobby>, ground: Res<Ground>, mut cams: Cameras) {
    let root = fx::scene_root(&mut kit);
    let n = session.len();
    let people = session.people(&seats);
    let course = Course::new(game.option, &|p| ground.to_world(p));
    let level = lobby.difficulty.pick(0.35, 0.62, 0.86);
    let run = Run::new(course, &vec![level; n], level, rand::random());
    let mut kids = scene::build(&mut kit, &run.course, &ground, game.option);
    let night = lobby.daytime == Daytime::Night;
    if night {
        scene::lamps(&mut kit, &run.course, &ground, &mut kids);
    }
    cams.split(&people);
    let views = if people.len() > 1 { people.len() } else { 0 };
    let mut racers = vec![];
    for i in 0..run.riders.len() {
        let (done, side) = run.at(i);
        let (pos, spot) = run.course.spot(done, side);
        let at = Transform::from_translation(pos).with_rotation(facing(spot.dir, 0.0, 0.0));
        let (bike, avatar) = if i < n {
            let points = if game.champion == Some(i) { crate::progress::skill::CHAMPION } else { progress.skill(&session.players[i].spec.id, Sport::Cycling) };
            let look = gear::Look::of(PLAYER_COLORS[i], points);
            let bike = gear::spawn(&mut kit, Gear::Bike, look, at);
            let avatar = fx::player(&mut kit, &session, i, Transform::IDENTITY, Anim::Bike);
            gear::suit_up(&mut kit, avatar, Sport::Cycling, look);
            fx::name_for_others(&mut kit, bike, i, &session, 2.05, &people, NAMED);
            (bike, avatar)
        } else {
            let look = gear::Look::plain(JERSEYS[i % JERSEYS.len()]);
            let bike = gear::spawn(&mut kit, Gear::Bike, look, at);
            let avatar = kit.avatar_playing(&crate::booth::cast(i * 5 + 2), Transform::IDENTITY, Anim::Bike, i as f32 * 0.7);
            gear::suit_up(&mut kit, avatar, Sport::Cycling, look);
            (bike, avatar)
        };
        gear::fit_bike(&mut kit, bike, avatar);
        kit.adopt(bike, &[avatar]);
        kit.commands.entity(bike).insert(Recorded);
        kids.push(bike);
        if night {
            kids.push(scene::beam(&mut kit, bike, i, people.contains(&i)));
        }
        racers.push(Racer { bike, avatar, rolled: 0.0, up: false, hop: 0.0, dust: 0.0 });
    }
    let rushes: Vec<(usize, Entity)> = people.iter().map(|i| (*i, rush::spawn(&mut kit, 2.6))).collect();
    rushes.iter().for_each(|(i, e)| { kit.commands.entity(*e).insert(Only(*i)); });
    kids.extend(rushes.iter().map(|r| r.1));
    kit.adopt(root, &kids);
    let long = run.course.track.length;
    let pts: Vec<Vec2> = (0..=90).map(|k| run.course.track.at(long * k as f32 / 90.0).pos.xz()).collect();
    let map = Map::new(&pts, game.option == 2);
    // La parrilla, desde un lado y a la altura de las ruedas.
    let s = run.course.track.at(-3.0);
    cams.main.cut_to(run.course.track.at(5.5).beside(-3.2) + Vec3::Y * 1.0, s.pos + Vec3::Y * 1.0, 0.8);
    for i in people.iter().filter(|_| views > 0) {
        let (eye, look, fov) = behind(&run, *i, 0.0);
        cams.rig(*i).cut_to(eye, look, fov);
    }
    let told = vec![0; n];
    kit.commands.insert_resource(Stage { run, racers, rushes, map, split: people, end: None, told, shot: (0, 0.0), replayed: false });
}

/// De cara a `dir`, cabeceando con la cuesta y tumbado `bank` a la derecha.
fn facing(dir: Vec3, bank: f32, yaw: f32) -> Quat {
    Quat::from_rotation_y(dir.x.atan2(dir.z) - yaw) * Quat::from_rotation_x(-dir.y.clamp(-0.5, 0.5).asin()) * Quat::from_rotation_z(bank)
}

/// Cámara de persecución: va por la carretera, así que nunca se mete en el monte.
fn behind(run: &Run, i: usize, lead: f32) -> (Vec3, Vec3, f32) {
    let (done, side) = run.at(i);
    let v = run.riders[i].legs.speed;
    let done = done + lead;
    let k = (v / 16.0).min(1.3);
    let back = 4.3 + 0.9 * k;
    let (eye, _) = run.course.spot(done - back, side * 0.92);
    let (look, _) = run.course.spot(done + 5.5, side * 0.75);
    (eye + Vec3::Y * (2.15 - 0.15 * k), look + Vec3::Y * (0.95 + 0.1 * k), 0.86 + 0.20 * k * k)
}

#[derive(SystemParam)]
pub struct Around<'w> {
    crowd: ResMut<'w, crowd::Mood>,
    gaze: ResMut<'w, crowd::Gaze>,
    loops: ResMut<'w, Loops>,
    replay: ResMut<'w, Replay>,
    time: Res<'w, Time>,
}

#[derive(SystemParam)]
pub struct Riders<'w, 's> {
    rides: Query<'w, 's, (&'static mut Transform, &'static mut Ride, &'static mut Visibility), (Without<AvatarAnim>, Without<Bottle>)>,
    actors: Query<'w, 's, &'static mut AvatarAnim>,
    bottles: Query<'w, 's, (&'static Bottle, &'static mut Transform)>,
    beams: Query<'w, 's, (&'static Beam, &'static mut Transform, &'static mut Visibility), (Without<Ride>, Without<AvatarAnim>, Without<Bottle>)>,
    rushes: Query<'w, 's, &'static mut Rush>,
}

pub fn play(mut kit: Kit, mut court: Court, mut stage: ResMut<Stage>, mut cams: Cameras, mut w: Around, mut q: Riders) {
    let st = &mut *stage;
    let (dt, n) = (court.dt(), court.n());
    let people = court.people();
    if people != st.split && st.end.is_none() {
        cams.split(&people);
        PIECES.iter().for_each(|k| court.hud.drop(k));
        st.split = people.clone();
    }
    for (i, act) in court.moves() {
        if let Act::Stroke(side, force) = act {
            st.run.stroke(i, side, force);
        }
    }
    let rules: Vec<Rule> = (0..n).map(|i| Rule { wheel: (!court.bot(i)).then(|| court.control(i).wheel), help: court.ease(i, 1.0, 0.8, 0.6), extra: court.ease(i, 0.05, 0.02, 0.0) }).collect();
    for i in 0..n {
        st.run.riders[i].pilot.skill = court.prowess(i);
    }
    let events = st.run.advance(dt, &rules);
    for (i, e) in events {
        if st.end.is_none() {
            react(&mut kit, &mut court, st, &mut cams, &mut w, i, e);
        }
    }
    if st.end.is_none() {
        milestones(&mut kit, st, &people);
        if st.run.over(&people, LINGER) {
            st.end = Some(0.0);
            cams.join();
            cams.main.cut = true;
            fx::crown(&mut kit, st.racers[star(st)].bike, star(st), &court.session, 2.05, &people);
            PIECES.iter().for_each(|k| court.hud.drop(k));
            w.gaze.wave();
            replay(st, &mut cams, &mut w, &people);
        }
    }
    draw(st, &court, &cams, &mut w, &mut q, dt);
    bottles(st, &mut q, w.time.elapsed_secs_wrapped());
    w.gaze.0 = Some(st.run.course.spot(st.run.at(star(st)).0, 0.0).0);
    cameras(st, &mut cams, &people, dt);
    board(&mut court, st, &people);
    pads(&mut court, st);
    if st.end == Some(0.0) {
        sfx(&mut kit.commands, Sfx::Cheer);
        fx::hooray(&mut kit, pos(&st.run, star(st)) + Vec3::Y * 2.0);
        w.crowd.cheer(1.0);
    }
    if let Some(s) = &mut st.end {
        *s += dt;
        if *s > FINALE {
            finish(&mut court, st, &people);
        }
    }
}

fn pos(run: &Run, i: usize) -> Vec3 {
    let (done, side) = run.at(i);
    run.course.spot(done, side).0
}

/// De los que juegan, quien va mejor.
fn star(st: &Stage) -> usize {
    (0..st.run.seats).min_by_key(|i| st.run.race.place(*i)).unwrap_or(0)
}

/// La llegada otra vez, a cámara lenta y a ras de raya, si acaba de entrar una persona.
fn replay(st: &mut Stage, cams: &mut Cameras, w: &mut Around, people: &[usize]) {
    let now = st.run.race.clock;
    let fresh = people.iter().any(|i| st.run.race.runners[*i].end.is_some_and(|e| now - e < LINGER + 0.5));
    if st.replayed || !fresh {
        return;
    }
    st.replayed = true;
    let long = st.run.course.track.length;
    let eye = st.run.course.track.at(long + 9.0).beside(-3.4) + Vec3::Y * 0.75;
    // Hasta poco después de la raya: más allá, la cámara se los come.
    w.replay.clip(LINGER + 0.9, 1.4, 0.6, (eye, st.run.course.track.at(long - 3.0).pos + Vec3::Y * 1.0, 0.85), &mut cams.main);
}

/// Avisos de lo que queda.
fn milestones(kit: &mut Kit, st: &mut Stage, people: &[usize]) {
    for i in people.iter().copied() {
        let left = st.run.race.left(i);
        let stage = if left < 200.0 { 2 } else if left < 500.0 { 1 } else { 0 };
        if stage > st.told[i] && !st.run.ended(i) {
            st.told[i] = stage;
            sfx_with(&mut kit.commands, if stage == 2 { Sfx::Whistle } else { Sfx::BikeBell }, 0.6, 1.0);
            // En las vistas estrechas no cabe entero.
            let text = match (stage == 2, st.split.len() > 4) { (true, false) => "¡Últimos 200 metros!", (false, false) => "Quedan 500 metros", (true, true) => "¡Solo 200 m!", _ => "Quedan 500 m" };
            fx::pop_on(kit, st.racers[i].bike, slot(&st.split, i), 2.7, text, lettering(&st.split, 34.0), GOLD, 1.6);
        }
    }
}

fn react(kit: &mut Kit, court: &mut Court, st: &mut Stage, cams: &mut Cameras, w: &mut Around, i: usize, e: Event) {
    let human = i < court.n() && !court.bot(i);
    let at = pos(&st.run, i);
    match e {
        Event::Drink(_) if human => {
            sfx_with(&mut kit.commands, Sfx::Good, 0.8, 1.15);
            fx::pop_on(kit, st.racers[i].bike, slot(&st.split, i), 2.5, "¡Aguante!", lettering(&st.split, 32.0), hex(0x35c4ee), 1.0);
            fx::drops(kit, at + Vec3::Y * 1.2, Vec3::Y, 0.3);
            court.buzz(i, Haptic::Good);
        }
        Event::Blown if human => {
            sfx_with(&mut kit.commands, Sfx::Aww, 0.7, 1.0);
            fx::pop_on(kit, st.racers[i].bike, slot(&st.split, i), 2.5, "¡Sin fuerzas!", lettering(&st.split, 34.0), CORAL, 1.4);
            court.buzz(i, Haptic::Hit);
        }
        Event::Rub(j) => {
            for k in [i, j] {
                if k < court.n() && !court.bot(k) {
                    sfx_with(&mut kit.commands, Sfx::Bonk, 0.35, 1.3);
                    cams.rig(k).shake += 0.07;
                    court.buzz(k, Haptic::Hit);
                }
            }
        }
        Event::Edge if human => {
            fx::dust(kit, at, hex(0xd8c49a), 0.6);
            cams.rig(i).shake += 0.05;
        }
        Event::Overtake(j) if human => {
            // Solo se cuenta en voz alta a quien juega o a quien va en cabeza.
            if j < court.n() || st.run.race.place(i) <= 3 {
                sfx_with(&mut kit.commands, Sfx::Whoosh, 0.35, 1.3);
                let text = if j < court.n() { format!("¡Adelantas a {}!", court.session.name(j)) } else { format!("¡Vas {}.º!", st.run.race.place(i)) };
                fx::pop_on(kit, st.racers[i].bike, slot(&st.split, i), 2.5, &text, lettering(&st.split, 28.0), TEAL, 1.0);
            }
        }
        Event::Finish(place) => {
            if human {
                sfx(&mut kit.commands, if place <= 3 { Sfx::Fanfare } else { Sfx::Cheer });
                fx::hooray(kit, at + Vec3::Y * 1.8);
                fx::pop_on(kit, st.racers[i].bike, slot(&st.split, i), 2.5, &format!("¡{place}.º!"), lettering(&st.split, 54.0), GOLD, 1.8);
                court.buzz(i, Haptic::Good);
                w.crowd.cheer(1.0);
            } else {
                w.crowd.cheer(if place == 1 { 0.7 } else { 0.25 });
            }
        }
        _ => {}
    }
}

/// Coloca a cada uno con su bici.
fn draw(st: &mut Stage, court: &Court, cams: &Cameras, w: &mut Around, q: &mut Riders, dt: f32) {
    let split = cams.owners();
    let watch: Vec<Vec3> = if cams.on() { split.iter().map(|i| pos(&st.run, *i)).chain(spare(split.len()).then_some(cams.main.eye)).collect() } else { vec![cams.main.eye] };
    let win = star(st);
    for (i, r) in st.racers.iter_mut().enumerate() {
        let (done, side) = st.run.at(i);
        let (at, spot) = st.run.course.spot(done, side);
        let o = &st.run.riders[i];
        let v = o.legs.speed;
        r.rolled = (r.rolled + v * dt) % (gear::WHEEL * std::f32::consts::TAU * 50.0);
        let up = o.legs.push > 1.35 && !st.run.ended(i) || v < 3.0 && o.legs.push > 0.5 && done < 6.0;
        if let Ok((mut t, mut ride, mut seen)) = q.rides.get_mut(r.bike) {
            t.translation = at;
            // De pie sobre los pedales, la bici se balancea debajo.
            let sway = if r.up { 0.09 * o.crank.sin() } else { 0.0 };
            t.rotation = facing(spot.dir, o.bank + sway, o.yaw);
            (ride.roll, ride.crank) = (r.rolled / gear::WHEEL, o.crank);
            ride.steer += ((o.wheel * 0.5 + o.bank * 0.4).clamp(-1.0, 1.0) - ride.steer) * (1.0 - (-10.0 * dt).exp());
            seen.set_if_neq(if watch.iter().any(|p| p.distance_squared(at) < FAR * FAR) { Visibility::Inherited } else { Visibility::Hidden });
        }
        if let Ok(mut a) = q.actors.get_mut(r.avatar) {
            if up != r.up {
                r.up = up;
            }
            a.play(if up { Anim::BikeStand } else { Anim::Bike });
            a.crank = Some(o.crank);
            a.lean = Vec2::new((o.wheel * 0.4 + o.bank * 1.2).clamp(-1.0, 1.0), if o.legs.blown { -0.4 } else { 0.0 });
            // Los tres primeros, y quien gana de los que juegan, levantan los brazos en la meta.
            let proud = st.run.ended(i) && (st.run.race.place(i) <= 3 || i == win && i < st.run.seats);
            for (limb, x) in [(Limb::LeftHand, 0.52), (Limb::RightHand, -0.52)] {
                if proud {
                    let beat = 0.06 * (w.time.elapsed_secs() * 7.0 + x).sin();
                    a.reach(limb, Target::Local(Vec3::new(x, 2.02 + beat, 0.15)));
                } else {
                    a.release(limb);
                }
            }
        }
        if i < court.n() && !court.bot(i) {
            let rolling = (v / 16.0).min(1.4);
            w.loops.hum(Loop::Wind, i, 0.42 * rolling * rolling, 0.75 + 0.4 * rolling);
            if o.legs.push > 0.12 && !st.run.ended(i) {
                w.loops.hum(Loop::Chain, i, 0.28, 0.6 + 0.22 * o.cadence.rate);
            } else if v > 1.0 {
                w.loops.hum(Loop::Ratchet, i, 0.25, 0.6 + 0.06 * v);
            }
        }
        r.dust = (r.dust - dt).max(0.0);
    }
    // La luz del faro va por el suelo, sin tumbarse con la bici.
    for (b, mut t, mut seen) in &mut q.beams {
        let (done, side) = st.run.at(b.0);
        let (at, spot) = st.run.course.spot(done, side);
        *t = Transform::from_translation(at).with_rotation(facing(spot.dir, 0.0, 0.0));
        seen.set_if_neq(if watch.iter().any(|p| p.distance_squared(at) < FAR * FAR) { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (i, e) in &st.rushes {
        if let Ok(mut r) = q.rushes.get_mut(*e) {
            let v = st.run.riders[*i].legs.speed;
            let (_, spot) = st.run.course.spot(st.run.at(*i).0, 0.0);
            let k = if st.end.is_some() || court.bot(*i) { 0.0 } else { (v - 9.5) / 7.0 };
            r.set(pos(&st.run, *i) + Vec3::Y * 1.2, spot.dir, v * 1.5, k);
        }
    }
}

fn bottles(st: &Stage, q: &mut Riders, now: f32) {
    for (b, mut t) in &mut q.bottles {
        let left = st.run.bottles[b.0];
        let k = if left > 0.0 { ((0.5 - left) * 2.0).clamp(0.0, 1.0) } else { 1.0 };
        t.translation.y = 1.0 + 0.10 * (now * 2.2 + b.0 as f32).sin();
        t.rotation = Quat::from_rotation_y(now * 1.7 + b.0 as f32) * Quat::from_rotation_z(0.22);
        t.scale = Vec3::splat(k.max(1e-3));
    }
}

fn cameras(st: &mut Stage, cams: &mut Cameras, people: &[usize], dt: f32) {
    let lead = |v: f32| v * 2.0 / (CHASE * 1.75);
    if let Some(s) = st.end {
        // Quien gana, de frente y desde abajo, mientras rueda con los brazos en alto.
        let i = star(st);
        let (done, side) = st.run.at(i);
        let ahead = lead(st.run.riders[i].legs.speed);
        let (p, spot) = st.run.course.spot(done + ahead, side);
        let a = 0.35 + 0.22 * s;
        let eye = p + spot.dir * (3.9 * a.cos()) + spot.right() * (-3.9 * a.sin()) + Vec3::Y * (1.15 + 0.12 * s);
        cams.main.speed = CHASE;
        cams.main.aim(eye, p + Vec3::Y * 1.35, 0.72);
        return;
    }
    for i in people.iter().copied() {
        let (eye, look, fov) = behind(&st.run, i, lead(st.run.riders[i].legs.speed));
        let (done, side) = st.run.at(i);
        let tail = (0..st.run.riders.len()).filter(|k| *k != i).any(|k| { let (d, s) = st.run.at(k); (0.6..6.4).contains(&(done - d)) && (s - side).abs() < 1.5 });
        let hop = &mut st.racers[i].hop;
        *hop += (f32::from(tail) - *hop) * (1.0 - (-3.0 * dt).exp());
        // Por encima y algo de lado: a quien va muy pegado no lo salva solo la altura.
        let out = (look - eye).with_y(0.0).normalize_or(Vec3::Z).cross(Vec3::Y);
        // Con más de cuatro vistas la imagen ya va subida, y detrás suele haber más de uno.
        let (up, down) = if people.len() > 4 { (3.6, 0.3) } else { (2.6, 1.7) };
        let eye = eye + (Vec3::Y * up + out * 1.3) * *hop;
        let look = look - Vec3::Y * down * *hop;
        let rig = cams.rig(i);
        rig.speed = CHASE;
        rig.aim(eye, look, fov);
    }
    // La tele: la cabeza de la carrera, con un plano nuevo cada pocos segundos.
    if spare(people.len()) {
        st.shot.1 -= dt;
        let cut = st.shot.1 <= 0.0;
        if cut {
            st.shot = (st.shot.0 + 1, 6.0);
        }
        let i = if st.shot.0.is_multiple_of(2) { star(st) } else { st.run.race.order().into_iter().find(|i| !st.run.ended(*i)).unwrap_or(0) };
        let (done, side) = st.run.at(i);
        let go = if cut { 0.0 } else { lead(st.run.riders[i].legs.speed) };
        let (p, _) = st.run.course.spot(done + go, side);
        let (along, out, up) = [(7.0, 1.6, 1.3), (1.5, -3.6, 1.2), (-6.5, 1.0, 2.6), (6.0, -2.4, 3.4)][st.shot.0 % 4];
        let (eye, s) = st.run.course.spot(done + go + along, side * 0.5);
        let eye = eye + s.right() * out + Vec3::Y * up;
        cams.main.speed = CHASE;
        if cut { cams.main.cut_to(eye, p + Vec3::Y * 1.0, 0.8) } else { cams.main.aim(eye, p + Vec3::Y * 1.0, 0.8) }
    }
}

const PIECES: [&str; 5] = ["mapa", "puesto", "tiempo", "aguante", "ritmo"];

/// Lo que queda de etapa.
fn rest(left: f32) -> String {
    if left > 995.0 { format!("{} km", decimal(left / 1000.0, 1)) } else { format!("{} m", (left / 10.0).ceil() as u32 * 10) }
}

fn board(court: &mut Court, st: &Stage, people: &[usize]) {
    let run = &st.run;
    let total = run.riders.len();
    for i in 0..court.n() {
        court.hud.scores[i] = if run.ended(i) { clock(run.race.time(i)) } else { format!("{}.º", run.race.place(i)) };
        court.hud.notes[i] = if run.riders[i].legs.blown {
            // Más largo no cabe al lado del puesto.
            if people.len() > 4 { "Sin aire" } else { "Sin fuerzas" }.into()
        } else if run.riders[i].draft > 0.5 && !run.ended(i) {
            "A rueda".into()
        } else if people.len() > 2 && people.contains(&i) && !run.ended(i) {
            rest(run.race.left(i))
        } else {
            String::new()
        };
    }
    court.hud.hint.clear();
    if st.end.is_some() {
        return;
    }
    let lead = [star(st)];
    let views = if people.is_empty() { &lead[..] } else { people };
    if people.is_empty() {
        PIECES.iter().for_each(|k| court.hud.drop(k));
    }
    let at: Vec<Vec2> = (0..total).map(|i| pos(run, i).xz()).collect();
    let many = views.len();
    for (k, i) in views.iter().copied().enumerate() {
        let own = (many > 1).then_some(i);
        let seats = court.n();
        let dots = (0..seats).filter(|j| *j != i).chain([i]).map(|j| (j, at[j]));
        let map = Piece::Map(st.map.dots(dots).marks((seats..total).map(|j| (at[j], false))));
        let r = &run.riders[i];
        let stamina = Piece::Stamina((r.legs.stamina * 40.0).round() / 40.0);
        if many > 2 {
            // Con más de dos vistas, lo justo y hacia fuera: el puesto y lo que queda van en la tarjeta.
            court.hud.put("mapa", i, small_map(many, k), map);
            court.hud.put("aguante", i, over_card(many, k, Vec2::new(174.0, 30.0)), stamina);
            continue;
        }
        court.hud.pin("mapa", i, own, Corner::TopRight, map);
        court.hud.pin("tiempo", i, own, Corner::TopLeft, Piece::Fact("Tiempo".into(), clock(run.race.time(i))));
        let pace = Piece::Fact(format!("{} km/h", (r.legs.speed * 3.6).round() as u32), rest(run.race.left(i)));
        if many == 2 {
            // Cada cosa a su lado, para que en el centro solo esté quien pedalea.
            court.hud.put("aguante", i, over_card(2, k, Vec2::new(232.0, 40.0)), stamina);
            court.hud.pin("ritmo", i, own, Corner::TopLeft, pace);
        } else {
            court.hud.pin("puesto", i, own, Corner::TopLeft, Piece::Place { place: run.race.place(i), of: total });
            court.hud.pin("aguante", i, own, Corner::Bottom, stamina);
            court.hud.pin("ritmo", i, own, Corner::BottomRight, pace);
        }
    }
    if let [i] = people {
        let r = &run.riders[*i];
        court.hud.hint = if run.ended(*i) {
            String::new()
        } else if run.race.clock < 6.0 {
            "Alterna izquierda y derecha para pedalear.".into()
        } else if r.legs.blown {
            "Sin fuerzas: afloja y recupera.".into()
        } else if r.legs.stamina < 0.3 && r.legs.push > 1.15 {
            "Te estás vaciando: baja el ritmo o ponte a rueda.".into()
        } else {
            String::new()
        };
    }
}

fn pads(court: &mut Court, st: &Stage) {
    for i in 0..court.n() {
        if court.bot(i) {
            continue;
        }
        let r = &st.run.riders[i];
        if st.run.ended(i) || st.end.is_some() {
            let place = st.run.race.place(i);
            let text = if st.run.ended(i) { format!("{place}.º en {}", clock(st.run.race.time(i))) } else { "Se acabó el tiempo.".into() };
            court.watch(i, if st.run.ended(i) { "¡Has llegado!" } else { "Fin de la etapa" }, text);
            continue;
        }
        let (rate, left) = (r.cadence.rate, st.run.race.left(i));
        let (title, text) = if r.legs.blown {
            ("¡Sin fuerzas!", "Pedalea suave para recuperar.")
        } else if left < 200.0 {
            ("¡Esprinta!", "Dalo todo hasta la raya.")
        } else if rate < 0.6 * PACE {
            ("¡Pedalea!", "Alterna izquierda y derecha.")
        } else if r.legs.push > 1.2 {
            ("A tope", "Así te cansas: no dura mucho.")
        } else if r.draft > 0.45 {
            ("A rueda", "Detrás de otro descansas.")
        } else if r.legs.stamina > 0.9 {
            ("Vas sobrado", "Puedes apretar un poco.")
        } else {
            ("Buen ritmo", "Coge los botellines.")
        };
        court.pad(i, title, text, true, Pad::new(Gesture::Pedal).gauge((r.legs.stamina * 20.0).round() / 20.0));
    }
}

fn finish(court: &mut Court, st: &Stage, people: &[usize]) {
    let run = &st.run;
    let n = court.n();
    let times: Vec<Option<f32>> = (0..n).map(|i| run.time(i, people.contains(&i))).collect();
    let bridge = court.option() == 0;
    for i in 0..n {
        let home = run.race.runners[i].end;
        court.stat(i, "bridge_fast", f32::from(bridge && home.is_some_and(|t| t < super::FAST)));
        court.stat(i, "overtakes", run.riders[i].overtakes() as f32);
        court.stat(i, "never_empty", f32::from(home.is_some() && run.riders[i].blows == 0));
        court.stat(i, "podium", f32::from(home.is_some() && run.race.place(i) == 1));
        court.stat(i, "metres", run.race.runners[i].best.clamp(0.0, run.course.track.length));
    }
    // Quien no llega se ordena por lo lejos que iba.
    let key = |i: usize| times[i].unwrap_or(1e6 + run.race.left(i));
    let reports = (0..n)
        .map(|i| Report {
            place: 1 + (0..n).filter(|j| key(*j) < key(i)).count(),
            mark: times[i].map(|t| run.mean(t)),
            // Con más de seis, las filas de la tabla son estrechas.
            detail: match times[i] {
                Some(t) if n > 6 => clock(t),
                None if n > 6 => format!("Faltan {} m", run.race.left(i).round()),
                Some(t) => format!("{}.º de {} en {}", run.race.place(i), run.riders.len(), clock(t)),
                None => format!("Le faltaban {} m", run.race.left(i).round()),
            },
            ..default()
        })
        .collect();
    court.finish(reports);
}
