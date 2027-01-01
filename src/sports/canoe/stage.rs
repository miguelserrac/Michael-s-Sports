//! La partida en pantalla: piraguas, paladas que salpican, río, cámaras, marcador, mandos y final.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::course::Course;
use super::physics::{dir, off, right};
use super::run::{Event, FINE, Rule, Run};
use super::scene::{self, Duck, Guide, Poles, facing};
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::anim::joy;
use crate::avatar::{Action, Anim, AvatarAnim, Target};
use crate::catalog::Sport;
use crate::gear::{self, Piece as Gear, Ride};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Side};
use crate::network::{Haptic, Pad, PadKey};
use crate::play::hud::{Corner, Gauge, Map, Piece, over_card};
use crate::play::race::{PHOTO, Pass, clock};
use crate::play::replay::{Recorded, Replay};
use crate::play::views::{Cameras, lettering, slot, spare};
use crate::play::wake::{self, Shape, Spray, Wake};
use crate::play::{Actor, Court, Match, crowd, fx};
use crate::progress::Progress;
use crate::state::*;

/// Lo que dura el final antes de la tabla.
const FINALE: f32 = 4.2;
const TEAL: Color = hex(0x18b6b0);
const GOLD: Color = hex(0xffc93c);
/// Lo que tarda la pala en entrar en el agua desde el gesto.
const DIP: f32 = 0.13;

/// Lo que se ve de uno.
struct Craft {
    boat: Entity,
    avatar: Entity,
    wake: Entity,
    /// Rumbo suavizado de su cámara.
    heading: Vec3,
    /// Lo que sube su cámara cuando la siguen de cerca, de 0 a 1.
    hop: f32,
    /// Balanceo del casco: ángulo y velocidad.
    roll: Vec2,
    /// Salpicadura pendiente: lado, segundos que faltan y fuerza.
    dip: Option<(Side, f32, f32)>,
    drip: f32,
    /// Familias de patos que ha hecho volar.
    quacks: u32,
}

#[derive(Resource)]
pub struct Stage {
    run: Run,
    crafts: Vec<Craft>,
    map: Map,
    /// Personas entre las que está repartida la pantalla.
    split: Vec<usize>,
    end: Option<f32>,
    /// Ya se ha repetido la llegada.
    replayed: bool,
    /// Plano de la tele y lo que le queda.
    chase: (usize, f32),
    /// A quién sigue la tele cuando no juega ninguna persona.
    star: usize,
}

pub fn setup(mut kit: Kit, session: Res<Session>, seats: Res<Seats>, lobby: Res<Lobby>, game: Res<Match>, progress: Res<Progress>, mut cams: Cameras) {
    let root = fx::scene_root(&mut kit);
    let n = session.len();
    let run = Run::new(game.option, n, rand::random());
    let people = session.people(&seats);
    let mut kids = scene::build(&mut kit, &run.course, &people);
    cams.split(&people);
    let views = if people.len() > 1 { people.len() } else { 0 };
    let mut crafts = vec![];
    for i in 0..n {
        let points = if game.champion == Some(i) { crate::progress::skill::CHAMPION } else { progress.skill(&session.players[i].spec.id, Sport::Canoe) };
        let look = gear::Look::of(PLAYER_COLORS[i], points);
        let at = &run.riders[i].boat;
        let boat = gear::spawn(&mut kit, Gear::Canoe, look, Transform::from_translation(at.pos).with_rotation(Quat::from_rotation_y(at.yaw)));
        let avatar = fx::player(&mut kit, &session, i, Transform::IDENTITY, Anim::Canoe);
        gear::suit_up(&mut kit, avatar, Sport::Canoe, look);
        gear::hold(&mut kit, avatar, gear::RIGHT, Gear::Oar, look);
        kit.adopt(boat, &[avatar]);
        if lobby.daytime == Daytime::Night {
            gear::night_lights(&mut kit, boat, Gear::Canoe, PLAYER_COLORS[i]);
        }
        kit.commands.entity(boat).insert(Recorded);
        fx::name_for_others(&mut kit, boat, i, &session, 1.75, &people, 32.0);
        let wake = wake::spawn(&mut kit, Shape { wide: 0.26, spread: 0.50, life: 3.4, core: 0.45, arms: 0.7, gap: 0.7 });
        kids.push(boat);
        crafts.push(Craft { boat, avatar, wake, heading: at.dir(), hop: 0.0, roll: Vec2::ZERO, dip: None, drip: 0.0, quacks: 0 });
    }
    wake::pool(&mut kit, match views { 0 => 200, 1..=4 => 280, _ => 400 });
    kit.adopt(root, &kids);
    let map = run.race.track.map();
    // La salida, río arriba: en el descenso, con la cascada detrás.
    let s = run.course.track.at(0.0);
    let c = (0..n).map(|i| run.riders[i].boat.pos).sum::<Vec3>() / n as f32;
    cams.main.cut_to(c + s.dir * 7.5 + s.right() * 2.2 + Vec3::Y * 1.3, c + Vec3::Y * 1.5 - s.dir * 2.0, 0.85);
    for i in people.iter().filter(|_| views > 0) {
        let b = &run.riders[*i].boat;
        let (eye, look, fov) = behind(b.pos, b.dir(), 0.0);
        cams.rig(*i).cut_to(eye, look, fov);
    }
    kit.commands.insert_resource(Stage { run, crafts, map, split: people, end: None, replayed: false, chase: (0, 0.0), star: 0 });
}

/// Cámara de persecución, por encima de quien venga pegado detrás.
fn behind(pos: Vec3, dir: Vec3, speed: f32) -> (Vec3, Vec3, f32) {
    let v = (speed / 8.0).min(1.3);
    (pos - dir * (4.4 + 0.7 * v) + Vec3::Y * (3.25 + 0.2 * v), pos + dir * (3.4 + 1.2 * v), 0.90 + 0.12 * v)
}

/// Lo que rodea a la partida.
#[derive(SystemParam)]
pub struct Around<'w> {
    crowd: ResMut<'w, crowd::Mood>,
    gaze: ResMut<'w, crowd::Gaze>,
    loops: ResMut<'w, Loops>,
    spray: ResMut<'w, Spray>,
    replay: ResMut<'w, Replay>,
    time: Res<'w, Time>,
}

/// Lo que se mueve en el río, sin las piraguas ni quien las lleva.
#[derive(SystemParam)]
pub struct Props<'w, 's> {
    poles: Query<'w, 's, (&'static mut Poles, &'static mut Transform), (Without<Actor>, Without<Ride>)>,
    ducks: Query<'w, 's, (&'static mut Duck, &'static mut Transform), (Without<Actor>, Without<Ride>, Without<Poles>)>,
    guides: Query<'w, 's, (&'static Guide, &'static mut Transform), (Without<Actor>, Without<Ride>, Without<Poles>, Without<Duck>)>,
}

/// Las piraguas, quien las lleva y sus estelas.
#[derive(SystemParam)]
pub struct Riders<'w, 's> {
    rides: Query<'w, 's, &'static mut Transform, (With<Ride>, Without<Actor>)>,
    actors: Query<'w, 's, (&'static mut Transform, &'static mut AvatarAnim), With<Actor>>,
    wakes: Query<'w, 's, &'static mut Wake>,
}

pub fn play(mut kit: Kit, mut court: Court, mut stage: ResMut<Stage>, mut cams: Cameras, mut w: Around, mut riders: Riders, mut props: Props) {
    let st = &mut *stage;
    let (dt, n) = (court.dt(), court.n());
    let people = court.people();
    // Alguien se ha ido o ha vuelto: se reparte otra vez la pantalla.
    if people != st.split && st.end.is_none() {
        cams.split(&people);
        st.split = people.clone();
    }
    let mut events = vec![];
    for (i, act) in court.moves() {
        match act {
            Act::Stroke(side, power) if st.end.is_none() => events.extend(st.run.paddle(i, side, power).map(|e| (i, e))),
            Act::Key(0) if st.run.race.runners[i].end.is_none() && st.end.is_none() => {
                st.run.rescue(i);
                events.push((i, Event::Back));
            }
            _ => {}
        }
    }
    let [easy, medium, hard] = super::run::HELP;
    let rules: Vec<Rule> = (0..n).map(|i| Rule { bot: court.bot(i), skill: court.prowess(i), help: court.ease(i, easy, medium, hard).min(1.0) }).collect();
    events.extend(st.run.advance(dt, &rules));
    let over = st.end.is_none() && st.run.over(&people) && !st.run.race.crossing(&people);
    if over && let Some(shot) = st.run.race.photo(&people, 1.0, 5.0).filter(|_| !st.replayed) {
        // La llegada otra vez; al volver, la fiesta.
        st.replayed = true;
        w.replay.start(PHOTO.0, PHOTO.1, shot, &mut cams.main);
        return;
    }
    if over {
        st.run.hurry(&rules);
        st.end = Some(0.0);
        cams.join();
        cams.main.cut = true;
        let win = st.run.race.order()[0];
        celebrate(&mut kit, st, &mut riders, win);
        fx::crown(&mut kit, st.crafts[win].boat, win, &court.session, 1.75, &people);
        ["seguido", "mapa", "vuelta", "puesto", "ritmo"].iter().for_each(|k| court.hud.drop(k));
        w.crowd.cheer(1.0);
        w.gaze.wave();
    } else if st.end.is_none() {
        for (i, e) in events {
            react(&mut kit, &mut court, st, &mut cams, &mut w, &mut riders, &mut props, i, e);
        }
    }
    float(st, &court, &mut props, dt);
    for i in 0..n {
        draw(st, i, dt, &mut w, &mut riders, people.contains(&i));
    }
    w.gaze.0 = Some(st.run.riders[st.run.race.order()[0]].boat.pos);
    cameras(st, &mut cams, &people, dt);
    board(&mut court, st, &people);
    pads(&mut court, st);
    if let Some(s) = &mut st.end {
        *s += dt;
        if *s > FINALE {
            finish(&mut court, st);
        }
    }
}

/// Puertas, patos y flechas.
fn float(st: &Stage, court: &Court, props: &mut Props, dt: f32) {
    let (c, t) = (&st.run.course, st.run.now());
    for (mut p, mut at) in &mut props.poles {
        p.kick = (p.kick - dt * 0.9).max(0.0);
        let k = p.kick * (p.kick * 17.0).sin();
        let q = Quat::from_rotation_x(0.22 * k + 0.02 * (t * 1.4 + p.k as f32).sin()) * Quat::from_rotation_z(0.02 * (t * 1.1 + p.k as f32 * 2.0).sin());
        at.rotation = p.rest.rotation * q;
        at.translation.y = p.rest.translation.y + 0.04 * (t * 1.8 + p.k as f32).sin();
    }
    for (mut d, mut at) in &mut props.ducks {
        let s = c.track.at(c.ducks[d.k].s);
        let (side, way) = c.duck(d.k, t - 0.75 * d.n as f32);
        let swim = s.beside(side) + Vec3::Y * 0.02 * (t * 3.0 + d.n as f32).sin();
        let left = st.run.scared[d.k];
        // Asustados, levantan el vuelo en abanico y vuelven a posarse.
        let up = if left > 0.0 { (left / 6.0 * std::f32::consts::PI).sin() } else { 0.0 };
        d.fly = up;
        let out = (d.n as f32 - 2.0) * 1.3 * up;
        at.translation = swim + s.dir * (out + 3.0 * up) + Vec3::Y * (4.5 + 0.7 * d.n as f32) * up;
        let flap = if up > 0.05 { 0.35 * (t * 26.0 + d.n as f32).sin() } else { 0.08 * (t * 2.6 + d.n as f32).sin() };
        at.rotation = facing(s.right() * way) * Quat::from_rotation_z(flap) * Quat::from_rotation_x(-0.4 * up);
    }
    for (g, mut at) in &mut props.guides {
        let Some(k) = st.run.target(g.0).filter(|_| !court.bot(g.0) && st.end.is_none()) else {
            at.scale = Vec3::splat(1e-3);
            continue;
        };
        let to = c.gates[k].at + Vec3::Y * (3.1 + 1.4 * g.1 as f32 + 0.25 * (t * 4.5).sin().abs());
        let fresh = at.scale.x < 0.1;
        at.translation = if fresh { to } else { at.translation.lerp(to, 1.0 - (-7.0 * dt).exp()) };
        let d = st.run.riders[g.0].boat.pos - to;
        at.rotation = facing(d);
        at.scale = Vec3::splat(1.0 + (d.length() / 50.0).min(0.8));
    }
}

/// Lo que se ve y se oye de cada cosa que pasa.
#[allow(clippy::too_many_arguments)]
fn react(kit: &mut Kit, court: &mut Court, st: &mut Stage, cams: &mut Cameras, w: &mut Around, riders: &mut Riders, props: &mut Props, i: usize, e: Event) {
    let human = !court.bot(i);
    let pos = st.run.riders[i].boat.pos;
    let boat = st.crafts[i].boat;
    // Lo de las CPU se oye bajito.
    let loud = if human { 1.0 } else { 0.2 };
    match e {
        Event::Stroke(s) => {
            if let Ok((_, mut a)) = riders.actors.get_mut(st.crafts[i].avatar) {
                a.strike(Action::Paddle(s.side), DIP);
            }
            st.crafts[i].dip = Some((s.side, DIP, s.push));
            // El casco se tumba hacia la pala y va cogiendo ritmo.
            st.crafts[i].roll.y += if s.side == Side::Left { 0.55 } else { -0.55 } * (0.5 + s.push);
            if human {
                let flow = st.run.riders[i].boat.flow;
                court.buzz(i, if s.perfect { Haptic::Good } else { Haptic::Hit });
                sfx_with(&mut kit.commands, Sfx::Oar, 0.45 + 0.35 * s.push, 0.9 + 0.25 * flow);
                if s.perfect && flow >= 1.0 && st.run.riders[i].perfect.is_multiple_of(10) {
                    fx::pop_on(kit, boat, slot(&st.split, i), 1.9, "¡Qué ritmo!", lettering(&st.split, 30.0), GOLD, 0.9);
                }
            }
        }
        Event::Gate { k, streak } => {
            props.poles.iter_mut().filter(|p| p.0.k == k).for_each(|mut p| p.0.kick = 0.6);
            if human {
                sfx_with(&mut kit.commands, Sfx::Gate, 0.8, 1.0 + 0.05 * streak.min(10) as f32);
                court.buzz(i, Haptic::Good);
                fx::pop_on(kit, boat, slot(&st.split, i), 1.9, &if streak > 1 { format!("{streak} seguidas") } else { "¡Bien!".into() }, lettering(&st.split, 30.0), TEAL, 0.9);
                w.crowd.cheer(0.15 + 0.03 * streak as f32);
            }
        }
        Event::Missed { .. } if human => {
            sfx(&mut kit.commands, Sfx::Bad);
            fx::pop_on(kit, boat, slot(&st.split, i), 1.9, &format!("+{} s", FINE as u32), lettering(&st.split, 34.0), hex(0xf0453f), 1.1);
            court.buzz(i, Haptic::Hit);
        }
        Event::Rock { at, hit } => {
            let k = (hit / 5.0).min(1.0);
            w.spray.fan(5 + (9.0 * k) as usize, at, Vec3::Y * 2.6, 1.8, 0.10, 0.6);
            sfx_with(&mut kit.commands, Sfx::Bonk, (0.4 + 0.5 * k) * loud, 0.8);
            st.crafts[i].roll.y += 1.6 * k;
            if human {
                cams.rig(i).shake += 0.14 + 0.2 * k;
                court.buzz(i, Haptic::Hit);
                fx::pop_on(kit, boat, slot(&st.split, i), 1.9, "¡Roca!", lettering(&st.split, 28.0), hex(0xe0662f), 0.8);
            }
        }
        Event::Bank { hit } if human => {
            sfx_with(&mut kit.commands, Sfx::Bonk, (0.15 + 0.08 * hit).min(0.5), 0.6);
            cams.rig(i).shake += 0.06;
        }
        Event::Bump { at, hit, with } => {
            w.spray.fan(5, at, Vec3::Y * 2.0, 1.4, 0.09, 0.5);
            for j in [i, with] {
                if !court.bot(j) {
                    sfx_with(&mut kit.commands, Sfx::Bonk, (0.2 + 0.1 * hit).min(0.7), 1.0);
                    cams.rig(j).shake += 0.10;
                    court.buzz(j, Haptic::Hit);
                }
            }
        }
        Event::Quack { k } => {
            st.crafts[i].quacks += 1;
            let c = &st.run.course;
            let at = c.track.at(c.ducks[k].s).beside(c.duck(k, st.run.now()).0);
            w.spray.plunge(kit, at, 0.4);
            if human {
                fx::pop_text(kit, at + Vec3::Y * 1.6, "¡Cuac!", 34.0, GOLD, 1.2);
                sfx_with(&mut kit.commands, Sfx::Whistle, 0.35, 0.45);
            }
        }
        Event::Back => {
            let b = st.run.riders[i].boat;
            st.crafts[i].heading = b.dir();
            if human {
                fx::pop_text(kit, b.pos + Vec3::Y * 1.9, "¡De vuelta!", 30.0, TEAL, 1.0);
                let (eye, look, fov) = behind(b.pos, b.dir(), 0.0);
                cams.rig(i).cut_to(eye, look, fov);
            }
        }
        Event::Pass(Pass::Finish(_)) if human => {
            fx::hooray(kit, pos + Vec3::Y * 1.5);
            sfx(&mut kit.commands, Sfx::Cheer);
            w.crowd.cheer(1.0);
            court.buzz(i, Haptic::Good);
        }
        _ => {}
    }
}

/// Coloca una piragua con quien la lleva, su estela y lo que salpica.
fn draw(st: &mut Stage, i: usize, dt: f32, w: &mut Around, riders: &mut Riders, human: bool) {
    let (pos, yaw) = st.run.pose(i);
    let r = &st.run.riders[i];
    let done = st.run.race.runners[i].done;
    let rough = rapids(&st.run.course, done);
    let c = &mut st.crafts[i];
    let (f, t) = (dir(yaw), st.run.now() + i as f32 * 2.3);
    let v = r.boat.speed();
    // Balanceo de muelle, con cabeceo en lo revuelto y la pendiente del río.
    c.roll.y += (-46.0 * c.roll.x - 5.0 * c.roll.y) * dt.min(0.05);
    c.roll.x = (c.roll.x + c.roll.y * dt).clamp(-0.35, 0.35);
    let slope = st.run.course.track.at(done).dir.y * f.dot(st.run.course.track.at(done).dir);
    let pitch = -slope + rough * 0.07 * (t * 5.3).sin() - 0.015 * r.boat.flow;
    let bob = 0.015 * (t * 1.9).sin() + rough * 0.05 * (t * 4.1).sin();
    let at = Transform::from_translation(pos + Vec3::Y * (0.02 + bob)).with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(c.roll.x - r.boat.spin * 0.10));
    if let Ok(mut b) = riders.rides.get_mut(c.boat) {
        *b = at;
    }
    if let Ok((_, mut a)) = riders.actors.get_mut(c.avatar) {
        a.lean = Vec2::new((-r.boat.spin * 0.8).clamp(-1.0, 1.0), 0.0);
    }
    let shown = 1.0 - 0.5 * f32::from(!human);
    if let Some((side, left, push)) = &mut c.dip {
        *left -= dt;
        if *left <= 0.0 {
            // La hoja entra aquí, y el agua sale hacia atrás.
            let x = if *side == Side::Left { 0.62 } else { -0.62 };
            let blade = (at * Vec3::new(x, 0.0, 0.42)).with_y(pos.y + 0.05);
            w.spray.fan((4.0 + 9.0 * *push * shown) as usize, blade, -f * 1.4 + Vec3::Y * (1.3 + 1.2 * *push) + r.boat.vel * 0.5, 0.9, 0.095, 0.55);
            c.dip = None;
        }
    }
    let water = st.run.course.current(done, st.run.race.runners[i].side);
    let rel = (r.boat.vel - water).length();
    if let Ok(mut k) = riders.wakes.get_mut(c.wake) {
        k.mark(pos - f * 1.6, f, (0.12 + rel / 5.0).min(1.0), w.time.elapsed_secs());
    }
    // Bigote de proa, y rociones de los rápidos por delante de cada persona.
    c.drip += dt * (rel * 2.4 + rough * 10.0) * shown;
    while c.drip > 1.0 {
        c.drip -= 1.0;
        let way = if rand::random::<bool>() { 1.0 } else { -1.0 };
        w.spray.fan(1, pos + f * 1.55 + right(f) * way * 0.12, right(f) * way * (0.7 + rough) + Vec3::Y * (0.7 + 1.5 * rough) + r.boat.vel * 0.7, 0.3, 0.045 + 0.04 * rough, 0.45);
        if human && rough > 0.25 {
            let s = st.run.course.track.at(done + 4.0 + 12.0 * rand::random::<f32>());
            w.spray.puff(s.beside((rand::random::<f32>() * 2.0 - 1.0) * s.half * 0.8), s.dir * 1.5 + Vec3::Y * (1.0 + rand::random::<f32>()), 0.10, 0.5);
        }
    }
    if human {
        w.loops.hum(Loop::Water, i, 0.14 + 0.10 * (v / 8.0).min(1.0) + 0.24 * rough, 0.85 + 0.25 * rough);
    }
}

/// Lo revuelta que baja el agua, sin saltos.
fn rapids(c: &Course, done: f32) -> f32 {
    (c.rough(done) + c.rough(done + 4.0) + c.rough(done - 4.0)) / 3.0
}

/// El muelle de la cámara va por detrás de lo que se le pide: lo que hay que adelantarle.
fn lead(vel: Vec3, speed: f32) -> Vec3 {
    vel * (2.0 / (speed * 1.75))
}

fn cameras(st: &mut Stage, cams: &mut Cameras, people: &[usize], dt: f32) {
    const SPEED: f32 = 6.0;
    let win = st.run.race.order()[0];
    if let Some(s) = st.end {
        // Quien gana, de cerca y girando a su alrededor.
        let b = &st.run.riders[win].boat;
        let p = st.run.pose(win).0 + lead(b.vel, SPEED);
        let a = 0.6 + s * 0.30 + b.yaw;
        cams.main.speed = SPEED;
        cams.main.aim(p + Vec3::new(a.sin() * 4.6, 1.7, a.cos() * 4.6), p + Vec3::Y * 1.05, 0.74);
        return;
    }
    for i in people.iter().copied() {
        let (pos, yaw) = st.run.pose(i);
        let b = &st.run.riders[i].boat;
        // Mitad la proa y mitad el río: los bandazos de cada palada no marean.
        let river = st.run.course.track.at(st.run.race.runners[i].done + 6.0).dir.with_y(0.0).normalize_or(Vec3::Z);
        let along = (dir(yaw) * 0.45 + river * 0.55).normalize_or(river);
        // Alguien pegado a la popa taparía la piragua propia: la cámara mira por encima.
        let side = right(along);
        let tail = (0..st.crafts.len()).filter(|k| *k != i).any(|k| {
            let d = pos - st.run.pose(k).0;
            (1.2..7.5).contains(&d.dot(along)) && d.dot(side).abs() < 1.9
        });
        let c = &mut st.crafts[i];
        c.hop += (f32::from(tail) - c.hop) * (1.0 - (-3.0 * dt).exp());
        let hop = c.hop;
        c.heading = c.heading.lerp(along, 1.0 - (-2.6 * dt).exp()).normalize_or(along);
        let (eye, look, fov) = behind(pos + lead(b.vel, SPEED), c.heading, b.speed());
        let rig = cams.rig(i);
        rig.speed = SPEED;
        // Desde más arriba se mira más cerca, o la propia se iría detrás de su tarjeta. Con más de cuatro
        // vistas la imagen ya va subida, y casi siempre hay alguien a la popa: que se vea el río.
        let (up, down) = if people.len() > 4 { (2.8, 0.4) } else { (1.9, 3.4) };
        rig.aim(eye + Vec3::Y * up * hop, look - c.heading * down * hop, fov);
    }
    // La tele: persigue la cabeza de la carrera y cambia de plano cada pocos segundos.
    if spare(people.len()) {
        st.chase.1 -= dt;
        let cut = st.chase.1 <= 0.0;
        if cut {
            st.chase = (st.chase.0 + 1, 6.5);
        }
        let i = if st.chase.0.is_multiple_of(3) { st.run.race.order()[1.min(st.crafts.len() - 1)] } else { win };
        st.star = i;
        let pos = st.run.pose(i).0;
        let vel = st.run.riders[i].boat.vel;
        let river = st.run.course.track.at(st.run.race.runners[i].done + 3.0).dir.with_y(0.0).normalize_or(Vec3::Z);
        let c = &mut st.crafts[i];
        c.heading = if cut { river } else { c.heading.lerp(river, 1.0 - (-2.0 * dt).exp()).normalize_or(river) };
        let (h, r) = (c.heading, right(c.heading));
        let off = [h * 5.5 + r * 1.8 + Vec3::Y * 1.2, -h * 5.6 + r * 1.2 + Vec3::Y * 2.4, h * 6.5 - r * 2.4 + Vec3::Y * 2.8, -h * 4.4 - r * 2.2 + Vec3::Y * 1.5][st.chase.0 % 4];
        cams.main.speed = SPEED;
        if cut {
            cams.main.cut_to(pos + off, pos + Vec3::Y * 0.7, 0.86);
        } else {
            let to = pos + lead(vel, SPEED);
            cams.main.aim(to + off, to + Vec3::Y * 0.7, 0.86);
        }
    }
}

/// Lo que se desvía uno del buen camino: positivo si hay que girar a la izquierda.
fn drift(run: &Run, i: usize) -> f32 {
    let (b, done) = (&run.riders[i].boat, run.race.runners[i].done);
    off(b.yaw, run.course.track.at(done + 12.0).beside(run.course.lane(done + 12.0)) - b.pos)
}

/// Qué hacer ahora, en tres o cuatro palabras.
fn advice(run: &Run, i: usize) -> &'static str {
    let turn = drift(run, i);
    let b = &run.riders[i].boat;
    if turn > 0.45 {
        "Rema por la derecha"
    } else if turn < -0.45 {
        "Rema por la izquierda"
    } else if b.flow > 0.8 {
        "¡Qué ritmo!"
    } else {
        match b.last {
            Some(Side::Left) => "Ahora, derecha",
            Some(Side::Right) => "Ahora, izquierda",
            None => "¡A remar!",
        }
    }
}

fn board(court: &mut Court, st: &Stage, people: &[usize]) {
    let run = &st.run;
    for i in 0..court.n() {
        let (r, q) = (&run.riders[i], &run.race.runners[i]);
        court.hud.scores[i] = if q.end.is_some() { clock(run.race.time(i)) } else if court.n() > 1 { format!("{}.º", run.race.place(i)) } else { format!("{} m", (run.race.left(i) / 10.0).round() as u32 * 10) };
        court.hud.notes[i] = if q.penalty > 0.0 { format!("+{} s", q.penalty as u32) } else if r.streak > 1 { format!("{} puertas", r.streak) } else { String::new() };
    }
    if st.end.is_some() {
        court.hud.hint.clear();
        return;
    }
    let at: Vec<Vec3> = run.riders.iter().map(|r| r.boat.pos).collect();
    let owner = [st.star];
    let views = if people.is_empty() { &owner[..] } else { people };
    if people.is_empty() {
        // Sin personas se enseña a quien sigue la cámara, con su nombre: va cambiando.
        ["seguido", "mapa", "vuelta", "puesto", "ritmo"].iter().for_each(|k| court.hud.drop(k));
        court.hud.pin("seguido", 0, None, Corner::TopLeft, Piece::Turn { player: st.star, text: "En cámara".into() });
    }
    let marks = |i: usize| run.course.gates.iter().enumerate().map(|(k, g)| (g.at.xz(), run.target(i) == Some(k))).collect();
    run.race.board(&mut court.hud, views, &st.map, &at, &marks);
    for (k, i) in views.iter().copied().enumerate() {
        let own = (views.len() > 1).then_some(i);
        let flow = run.riders[i].boat.flow;
        // Redondeado: solo se vuelve a dibujar cuando se nota.
        let bar = Piece::Bar(Gauge { label: if flow > 0.8 { "¡Buen ritmo!" } else { "Ritmo" }.into(), value: (flow * 24.0).round() / 24.0, color: if flow > 0.8 { GOLD } else { TEAL }, sweet: None });
        // Con más de dos vistas, apartada: en medio va quien corre.
        if views.len() > 2 { court.hud.put("ritmo", i, over_card(views.len(), k, Vec2::new(232.0, 48.0)), bar) } else { court.hud.pin("ritmo", i, own, Corner::TopLeft, bar) }
    }
    court.hud.hint = match people {
        [i] if run.race.runners[*i].done < 25.0 && run.race.clock < 9.0 => "Un lado y luego el otro, sin prisa.".into(),
        [i] if drift(run, *i) > 0.8 => "Dos paladas por la derecha para girar a la izquierda.".into(),
        [i] if drift(run, *i) < -0.8 => "Dos paladas por la izquierda para girar a la derecha.".into(),
        _ => String::new(),
    };
}

fn pads(court: &mut Court, st: &Stage) {
    for i in 0..court.n() {
        if court.bot(i) {
            continue;
        }
        if st.run.race.runners[i].end.is_some() || st.end.is_some() {
            court.watch(i, "¡Has llegado!", format!("Tu tiempo: {}", clock(st.run.race.time(i))));
            continue;
        }
        let flow = st.run.riders[i].boat.flow;
        court.pad(i, advice(&st.run, i), "Alterna los lados, con ritmo.", true, Pad::new(Gesture::Canoe).keys(vec![PadKey::new("Volver")]).gauge((flow * 16.0).round() / 16.0));
    }
}

/// Quien gana lo celebra de pie en su piragua; los demás lo miran.
fn celebrate(kit: &mut Kit, st: &mut Stage, riders: &mut Riders, win: usize) {
    let p = st.run.riders[win].boat.pos;
    for (i, c) in st.crafts.iter().enumerate() {
        if let Ok((mut at, mut a)) = riders.actors.get_mut(c.avatar) {
            if i == win {
                *at = Transform::from_xyz(0.0, 0.08, -0.05);
                a.play(joy(i));
            } else {
                a.look = Some(Target::World(p + Vec3::Y * 1.3));
            }
        }
    }
    let f = st.run.riders[win].boat.dir();
    for (k, x) in [-6.0f32, 0.0, 6.0].into_iter().enumerate() {
        fx::firework(kit, p - f * 14.0 + right(f) * x + Vec3::Y * (10.0 + 2.0 * k as f32), PLAYER_COLORS[(win + k) % 8], 1.4);
    }
    fx::hooray(kit, p + Vec3::Y * 2.0);
    sfx(&mut kit.commands, Sfx::Cheer);
}

fn finish(court: &mut Court, st: &Stage) {
    let run = &st.run;
    for i in 0..court.n() {
        let r = &run.riders[i];
        court.stat(i, "no_hits", f32::from(run.race.runners[i].end.is_some() && r.hits == 0));
        court.stat(i, "perfect", r.perfect as f32);
        court.stat(i, "ducks", f32::from(st.crafts[i].quacks >= 2));
    }
    // Con más de seis, las filas de la tabla son estrechas.
    let slim = court.n() > 6;
    let reports = run.race.reports(|i| {
        if run.race.runners[i].end.is_none() {
            return format!("{} {} m", if slim { "Faltan" } else { "Le faltaban" }, run.race.left(i).round());
        }
        let time = clock(run.race.time(i));
        if slim {
            return time;
        }
        match (run.course.race, run.riders[i].missed) {
            (true, _) => format!("{time}, {} paladas perfectas", run.riders[i].perfect),
            (_, 0) => format!("{time}, todas las puertas"),
            (_, 1) => format!("{time}, 1 puerta fallada"),
            (_, k) => format!("{time}, {k} puertas falladas"),
        }
    });
    court.finish(reports);
}

#[cfg(test)]
mod tests {
    use super::super::ai::{Pilot, Rand};
    use super::*;
    use crate::motion::Move;

    #[test]
    #[ignore = "fotos de pantalla dividida"]
    fn canoes_in_split() {
        let (mut pilots, mut rand) = ([Pilot::default(); MAX_PLAYERS], Rand(5));
        crate::play::trial::film(crate::catalog::ActivityId::Canoe, |world, people| {
            let Some(st) = world.get_resource::<Stage>() else { return vec![] };
            let run = &st.run;
            (0..people)
                .filter_map(|i| pilots[i].stroke(&run.course, &run.riders[i].boat, run.race.runners[i].done, 0.9 - 0.06 * i as f32, 0.05, &mut rand).map(|side| Move { seat: i, act: Act::Stroke(side, 0.8) }))
                .collect()
        });
    }
}
