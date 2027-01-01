//! La partida en pantalla: motos, estelas, cámaras, marcador, mandos y final.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::course::bay;
use super::physics::{Drive, Jolt, SPLASHED, Sea, TANK, TOP, right};
use super::run::{Event, FINE, FULL, Rule, Run};
use super::scene::{self, Bob, Bubble, Crest, Guide};
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::anim::{joy, woe};
use crate::avatar::{Action, Anim, AvatarAnim, Target};
use crate::catalog::Sport;
use crate::gear::{self, Piece as Gear, Ride};
use crate::geo::*;
use crate::island::{Ground, sailboats};
use crate::kit::Kit;
use crate::motion::{Act, Gesture, Source};
use crate::network::{Haptic, Pad, PadKey};
use crate::play::hud::{Corner, Gauge, Map, Piece, over_card};
use crate::play::race::{PHOTO, Pass, clock};
use crate::play::replay::{Recorded, Replay};
use crate::play::views::{Cameras, lettering, slot, spare};
use crate::play::wake::{self, Shape, Spray, Wake};
use crate::play::{Actor, Court, Match, crowd, decimal, fx};
use crate::progress::Progress;
use crate::state::*;

/// Lo que dura el final antes de la tabla.
const FINALE: f32 = 4.2;
const TEAL: Color = hex(0x18b6b0);
const GOLD: Color = hex(0xffc93c);

/// Lo que se ve de uno.
struct Craft {
    ski: Entity,
    avatar: Entity,
    wake: Entity,
    /// Rumbo suavizado de su cámara, y segundos que lleva en el agua.
    heading: Vec3,
    /// Cuánto se levanta su cámara para mirar por encima de quien le sigue de cerca, de 0 a 1.
    hop: f32,
    swim: Option<f32>,
    /// Inclinación con la que se dibuja: persigue a la de la física.
    roll: f32,
    pitch: f32,
    /// El empujón de turbo ya está contado.
    tilted: bool,
    /// Gotas pendientes de soltar.
    drip: f32,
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
    turbo: Vec<bool>,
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
        let points = if game.champion == Some(i) { crate::progress::skill::CHAMPION } else { progress.skill(&session.players[i].spec.id, Sport::WaterScooter) };
        let look = gear::Look::of(PLAYER_COLORS[i], points);
        let at = &run.riders[i].ski;
        let ski = gear::spawn(&mut kit, Gear::Scooter, look, Transform::from_translation(at.pos).with_rotation(Quat::from_rotation_y(at.yaw)));
        let avatar = fx::player(&mut kit, &session, i, Transform::IDENTITY, Anim::WaterScooter);
        gear::suit_up(&mut kit, avatar, Sport::WaterScooter, look);
        kit.adopt(ski, &[avatar]);
        if lobby.daytime == Daytime::Night {
            gear::night_lights(&mut kit, ski, Gear::Scooter, PLAYER_COLORS[i]);
        }
        kit.commands.entity(ski).insert(Recorded);
        fx::name_for_others(&mut kit, ski, i, &session, 2.35, &people, 32.0);
        let wake = wake::spawn(&mut kit, Shape { wide: 0.5, spread: 1.05, life: 5.2, ..default() });
        kids.push(ski);
        crafts.push(Craft { ski, avatar, wake, heading: at.dir(), hop: 0.0, swim: None, roll: 0.0, pitch: 0.0, tilted: false, drip: 0.0 });
    }
    wake::pool(&mut kit, match views { 0 => 240, 1..=4 => 320, _ => 480 });
    kit.adopt(root, &kids);
    let map = run.race.track.map();
    // La parrilla, desde delante y a ras de agua; al empezar, cada cámara se pone detrás.
    let c = (0..n).map(|i| run.riders[i].ski.pos).sum::<Vec3>() / n as f32;
    cams.main.cut_to(c + Vec3::new(5.5, 1.7, -9.5), c + Vec3::Y, 0.75);
    for i in people.iter().filter(|_| views > 0) {
        let s = &run.riders[*i].ski;
        let (eye, look, fov) = behind(s.pos, s.dir(), 0.0, false);
        cams.rig(*i).cut_to(eye, look, fov);
    }
    kit.commands.insert_resource(Stage { run, crafts, map, split: people, end: None, replayed: false, turbo: vec![false; n], chase: (0, 0.0), star: 0 });
}

/// Cámara de persecución: baja, y más lejos cuanto más corre.
fn behind(pos: Vec3, dir: Vec3, speed: f32, boosted: bool) -> (Vec3, Vec3, f32) {
    let v = speed / TOP;
    let eye = pos.with_y(pos.y * 0.45) - dir * (5.2 + 0.7 * v) + Vec3::Y * (2.5 + 0.2 * v);
    (eye, pos.with_y(pos.y * 0.75) + dir * (6.0 + 3.0 * v) + Vec3::Y * 0.9, 0.92 + 0.10 * v + if boosted { 0.14 } else { 0.0 })
}

/// Lo que rodea a la partida.
#[derive(SystemParam)]
pub struct Around<'w> {
    ground: Res<'w, Ground>,
    crowd: ResMut<'w, crowd::Mood>,
    gaze: ResMut<'w, crowd::Gaze>,
    loops: ResMut<'w, Loops>,
    spray: ResMut<'w, Spray>,
    replay: ResMut<'w, Replay>,
    time: Res<'w, Time>,
}

/// Lo que se mueve en el agua, sin las motos ni quien las lleva.
#[derive(SystemParam)]
pub struct Props<'w, 's> {
    bobs: Query<'w, 's, (&'static mut Bob, &'static mut Transform), (Without<Actor>, Without<Ride>)>,
    crests: Query<'w, 's, (&'static Crest, &'static mut Transform), (Without<Actor>, Without<Ride>, Without<Bob>)>,
    bubbles: Query<'w, 's, (&'static Bubble, &'static mut Transform), (Without<Actor>, Without<Ride>, Without<Bob>, Without<Crest>)>,
    guides: Query<'w, 's, (&'static Guide, &'static mut Transform), (Without<Actor>, Without<Ride>, Without<Bob>, Without<Crest>, Without<Bubble>)>,
}

/// Las motos, quien las lleva y sus estelas.
#[derive(SystemParam)]
pub struct Riders<'w, 's> {
    rides: Query<'w, 's, (&'static mut Transform, &'static mut Ride), Without<Actor>>,
    actors: Query<'w, 's, (&'static mut Transform, &'static mut AvatarAnim), With<Actor>>,
    wakes: Query<'w, 's, &'static mut Wake>,
}

pub fn play(mut kit: Kit, mut court: Court, mut stage: ResMut<Stage>, mut cams: Cameras, mut w: Around, mut riders: Riders, mut props: Props) {
    let st = &mut *stage;
    let (dt, n) = (court.dt(), court.n());
    let now = w.time.elapsed_secs_wrapped();
    let people = court.people();
    // Alguien se ha ido o ha vuelto: se reparte otra vez la pantalla.
    if people != st.split && st.end.is_none() {
        cams.split(&people);
        st.split = people.clone();
    }
    for (i, act) in court.moves() {
        match act {
            Act::Key(0) => st.turbo[i] = true,
            Act::Key(1) if st.run.race.runners[i].end.is_none() && st.end.is_none() => {
                st.run.rescue(i);
                react(&mut kit, &mut court, st, &mut cams, &mut w, &mut riders, &mut props, i, Event::Back);
            }
            _ => {}
        }
    }
    let rules = rules(&court, st);
    let ground = &*w.ground;
    let swell = |x: f32, z: f32, t: f32| ground.swell(x, z, t);
    let events = st.run.advance(dt, now, &rules, &swell, &|t| sailboats(t).map(|p| ground.to_world(p)));
    let over = st.end.is_none() && st.run.over(&people) && !st.run.race.crossing(&people);
    if over && let Some(shot) = st.run.race.photo(&people, 1.5, 13.5).filter(|_| !st.replayed) {
        // La llegada otra vez; al volver, la fiesta.
        st.replayed = true;
        w.replay.start(PHOTO.0, PHOTO.1, shot, &mut cams.main);
        return;
    }
    if over {
        st.run.hurry(&rules, &swell);
        st.end = Some(0.0);
        cams.join();
        cams.main.cut = true;
        let win = st.run.race.order()[0];
        celebrate(&mut kit, st, &mut riders, win);
        fx::crown(&mut kit, st.crafts[win].ski, win, &court.session, 2.35, &people);
        ["seguido", "mapa", "vuelta", "puesto", "turbo", "racha"].iter().for_each(|k| court.hud.drop(k));
        w.crowd.cheer(1.0);
        w.gaze.wave();
    } else if st.end.is_none() {
        for (i, e) in events {
            react(&mut kit, &mut court, st, &mut cams, &mut w, &mut riders, &mut props, i, e);
        }
    }
    float(st, &court, &w.ground, &mut props, dt, now);
    let t = w.time.elapsed_secs();
    for i in 0..n {
        draw(st, i, dt, now, t, &mut w, &mut riders, people.contains(&i));
    }
    w.gaze.0 = Some(st.run.riders[st.run.race.order()[0]].ski.pos);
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

/// Quién lleva cada moto y con qué ayuda.
fn rules(court: &Court, st: &mut Stage) -> Vec<Rule> {
    let rules = (0..court.n())
        .map(|i| {
            let c = court.control(i);
            // El turbo sale también con un empujón del móvil hacia delante o la flecha de arriba.
            let push = c.lean.y > 0.85;
            // En el teclado, una mano: girar también da gas.
            let turbo = st.turbo[i] || push && !st.crafts[i].tilted;
            st.crafts[i].tilted = push || st.crafts[i].tilted && c.lean.y > 0.5;
            let drive = (!court.bot(i)).then_some(Drive { wheel: c.wheel, gas: c.grip || c.source == Source::Keys && c.wheel.abs() > 0.1, turbo });
            Rule { drive, skill: court.prowess(i), help: court.ease(i, 0.35, 0.18, 0.0) }
        })
        .collect();
    st.turbo.fill(false);
    rules
}

/// Boyas, olas, burbujas y flechas.
fn float(st: &Stage, court: &Court, ground: &Ground, props: &mut Props, dt: f32, now: f32) {
    let c = &st.run.course;
    for (mut b, mut at) in &mut props.bobs {
        if b.kick > 0.0 {
            b.kick = (b.kick - dt * 1.6).max(0.0);
            let k = b.kick * (b.kick * 19.0).sin();
            at.scale = Vec3::new(1.0 + 0.25 * k, 1.0 - 0.3 * k, 1.0 + 0.25 * k);
        }
    }
    for (r, mut at) in &mut props.crests {
        let r = &c.rollers[r.0];
        let (p, k) = r.now(now);
        *at = Transform::from_translation(p.with_y(ground.swell(p.x, p.z, now))).with_rotation(Quat::from_rotation_y(r.dir.x.atan2(r.dir.z))).with_scale(Vec3::new(1.0, k.max(0.01), 1.0));
    }
    for (b, mut at) in &mut props.bubbles {
        let left = st.run.bubbles[b.0];
        let k = if left > 0.0 { ((0.5 - left) * 2.0).clamp(0.0, 1.0) } else { 1.0 };
        at.translation = c.bubbles[b.0] + Vec3::Y * 0.12 * (now * 2.0 + b.0 as f32).sin();
        at.rotation = Quat::from_rotation_y(now * 1.6 + b.0 as f32);
        at.scale = Vec3::splat(k.max(1e-3));
    }
    for (g, mut at) in &mut props.guides {
        let Some(k) = st.run.target(g.0).filter(|_| !court.bot(g.0) && st.end.is_none()) else {
            at.scale = Vec3::splat(1e-3);
            continue;
        };
        let to = scene::over(c, &c.buoys[k]) + Vec3::Y * (2.6 + 1.9 * g.1 as f32 + 0.35 * (now * 4.5).sin().abs());
        let fresh = to.distance(at.translation) > 90.0 || at.scale.x < 0.1;
        at.translation = if fresh { to } else { at.translation.lerp(to, 1.0 - (-9.0 * dt).exp()) };
        // De cara a quien la sigue, y más grande de lejos.
        let d = st.run.riders[g.0].ski.pos - to;
        at.rotation = Quat::from_rotation_y(d.x.atan2(d.z));
        at.scale = Vec3::splat(1.0 + (d.length() / 70.0).min(0.8));
    }
}

/// Lo que se ve y se oye de cada cosa que pasa.
#[allow(clippy::too_many_arguments)]
fn react(kit: &mut Kit, court: &mut Court, st: &mut Stage, cams: &mut Cameras, w: &mut Around, riders: &mut Riders, props: &mut Props, i: usize, e: Event) {
    let human = !court.bot(i);
    let pos = st.run.riders[i].ski.pos;
    let ski = st.crafts[i].ski;
    // Lo de las CPU se oye bajito.
    let loud = if human { 1.0 } else { 0.25 };
    match e {
        Event::Buoy { k, combo, close } => {
            props.bobs.iter_mut().filter(|b| b.0.k == k).for_each(|mut b| b.0.kick = 1.0);
            court.best(i, "combo", combo as f32);
            if human {
                sfx_with(&mut kit.commands, Sfx::Good, 0.7, 1.0 + 0.05 * combo.min(FULL) as f32);
                let text = if close { "¡Rozando!".into() } else if combo > 1 { format!("Racha {combo}") } else { "¡Bien!".to_string() };
                fx::pop_on(kit, ski, slot(&st.split, i), 2.4, &text, lettering(&st.split, 30.0), if close { GOLD } else { TEAL }, 0.8);
                court.buzz(i, Haptic::Good);
                if combo.is_multiple_of(5) {
                    w.crowd.cheer(0.4);
                    fx::sparks(kit, pos + Vec3::Y, Vec3::Y, GOLD, 0.8);
                }
            }
        }
        Event::Missed { .. } if human => {
            sfx(&mut kit.commands, Sfx::Bad);
            court.buzz(i, Haptic::Hit);
            let text = if st.run.course.race { "¡Boya fallada!".to_string() } else { format!("+{} s", FINE as u32) };
            fx::pop_on(kit, ski, slot(&st.split, i), 2.4, &text, lettering(&st.split, 34.0), hex(0xf0453f), 1.1);
        }
        Event::Bubble { k } => {
            let at = st.run.course.bubbles[k];
            sfx_with(&mut kit.commands, Sfx::Burst, 0.6 * loud, 1.4);
            fx::sparks(kit, at, Vec3::Y, GOLD, if cams.on() { 0.2 } else { 0.6 });
            w.spray.fan(5, at, Vec3::Y * 2.0, 1.2, 0.10, 0.5);
        }
        Event::Jolt(Jolt::Turbo) => {
            sfx_with(&mut kit.commands, Sfx::Whoosh, loud, 0.8);
            fx::ring(kit, pos + Vec3::Y * 0.5, st.run.riders[i].ski.dir(), PLAYER_COLORS[i], 1.6);
            if human {
                court.buzz(i, Haptic::Good);
                cams.rig(i).shake += 0.12;
            }
        }
        Event::Jolt(Jolt::Leap { ramp }) => {
            let d = st.run.riders[i].ski.dir();
            w.spray.fan(if ramp { 10 } else { 5 }, pos - d, -d * 3.0 + Vec3::Y * 3.0, 1.4, 0.13, 0.6);
            if ramp {
                sfx_with(&mut kit.commands, Sfx::Whoosh, 0.6 * loud, 1.2);
                if human { w.crowd.cheer(0.15) }
            }
        }
        Event::Jolt(Jolt::Land { air, hit, clean }) if air > 0.22 => {
            let v = st.run.riders[i].ski.vel;
            let k = (hit / 7.0).min(1.0);
            w.spray.fan((5.0 + 14.0 * k) as usize, pos, Vec3::Y * (2.5 + 3.0 * k) + v * 0.35, 1.6 + 2.2 * k, 0.13 + 0.06 * k, 0.75);
            if k > 0.45 {
                w.spray.plunge(kit, pos, if human { 0.9 } else { 0.35 });
            }
            if human {
                cams.rig(i).shake += 0.22 * k;
                court.buzz(i, Haptic::Hit);
                if clean && air > 0.75 {
                    fx::pop_on(kit, ski, slot(&st.split, i), 2.4, &format!("¡Vuelo de {} s!", decimal(air, 1)), lettering(&st.split, 28.0), GOLD, 1.0);
                    w.crowd.cheer(0.3);
                }
            }
        }
        Event::Jolt(Jolt::Spill) => {
            w.spray.plunge(kit, pos, 1.0);
            st.crafts[i].swim = Some(0.0);
            if let Ok((_, mut a)) = riders.actors.get_mut(st.crafts[i].avatar) {
                a.act(Action::Wipeout);
            }
            if human {
                sfx(&mut kit.commands, Sfx::Aww);
                fx::pop_on(kit, ski, slot(&st.split, i), 2.4, "¡Al agua!", lettering(&st.split, 36.0), hex(0x2f9ee0), 1.2);
                court.buzz(i, Haptic::Hit);
                w.crowd.sigh();
            }
        }
        Event::Jolt(Jolt::Up) => mount(st, riders, i),
        Event::Crash { at, hit, with } => {
            let k = (hit / 10.0).min(1.0);
            w.spray.fan(4 + (8.0 * k) as usize, at, Vec3::Y * 2.5, 2.0, 0.12, 0.6);
            sfx_with(&mut kit.commands, Sfx::Bonk, (0.3 + 0.6 * k) * loud, 1.0);
            for j in [Some(i), with].into_iter().flatten() {
                if !court.bot(j) {
                    cams.rig(j).shake += 0.12 + 0.2 * k;
                    court.buzz(j, Haptic::Hit);
                }
            }
        }
        Event::Back => {
            mount(st, riders, i);
            let s = &st.run.riders[i].ski;
            st.crafts[i].heading = s.dir();
            if human {
                fx::pop_text(kit, s.pos + Vec3::Y * 2.4, "¡De vuelta!", 30.0, TEAL, 1.0);
                let (eye, look, fov) = behind(s.pos, s.dir(), 0.0, false);
                cams.rig(i).cut_to(eye, look, fov);
            }
        }
        Event::Pass(Pass::Lap(lap)) if human => {
            sfx(&mut kit.commands, Sfx::Gate);
            let text = if lap == st.run.race.track.laps { "¡Última vuelta!".to_string() } else { format!("Vuelta {lap}") };
            fx::pop_on(kit, ski, slot(&st.split, i), 2.4, &text, lettering(&st.split, 38.0), GOLD, 1.4);
            w.crowd.cheer(0.5);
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

/// Otra vez sentado en la moto.
fn mount(st: &mut Stage, riders: &mut Riders, i: usize) {
    st.crafts[i].swim = None;
    if let Ok((mut at, mut a)) = riders.actors.get_mut(st.crafts[i].avatar) {
        *at = Transform::IDENTITY;
        a.play(Anim::WaterScooter);
    }
}

/// Coloca una moto con quien la lleva, su estela y sus rociones.
#[allow(clippy::too_many_arguments)]
fn draw(st: &mut Stage, i: usize, dt: f32, now: f32, clock: f32, w: &mut Around, riders: &mut Riders, human: bool) {
    let (pos, yaw) = st.run.pose(i);
    let ski = &st.run.riders[i].ski;
    let c = &mut st.crafts[i];
    let f = Vec3::new(yaw.sin(), 0.0, yaw.cos());
    let v = ski.speed();
    let ease = |k: f32| 1.0 - (-k * dt).exp();
    let ground = &*w.ground;
    let swell = |x: f32, z: f32, t: f32| ground.swell(x, z, t);
    let sea = Sea { swell: &swell, ramps: &st.run.course.ramps, rollers: &st.run.course.rollers };
    // En el agua se amolda a ella y levanta el morro al acelerar; en el aire sigue su vuelo.
    let wet = ski.air == 0.0;
    let nose = if wet { -sea.normal(pos, f, now).dot(f).asin() + 0.10 * ski.throttle * (1.0 - v / 26.0) + if ski.boost > 0.0 { 0.11 } else { 0.03 } } else { (ski.vel.y / v.max(6.0)).atan() * 0.8 };
    let lean = (-ski.turn * v / 20.0).clamp(-0.6, 0.6);
    c.pitch += (nose - c.pitch) * ease(if wet { 12.0 } else { 5.0 });
    c.roll += (lean - c.roll) * ease(8.0);
    let steer = (-ski.turn / 1.4).clamp(-1.0, 1.0);
    if let Ok((mut at, mut ride)) = riders.rides.get_mut(c.ski) {
        at.translation = pos + Vec3::Y * (ski.dip * 0.5 + 0.04 * (v / TOP).min(1.0));
        at.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-c.pitch) * Quat::from_rotation_z(c.roll);
        ride.steer += (steer - ride.steer) * ease(12.0);
    }
    if let Ok((mut at, mut a)) = riders.actors.get_mut(c.avatar) {
        a.lean = Vec2::new(steer, if ski.boost > 0.0 { 0.9 } else { (ski.vel.y * 0.12).clamp(-0.6, 0.6) });
        if let Some(s) = &mut c.swim {
            // Vuela por encima del manillar, nada un poco y vuelve a subir.
            *s += dt;
            let k = (*s / SPLASHED).min(1.0);
            let out = (k * 3.2).min(1.0) * (1.0 - ((k - 0.78) / 0.22).clamp(0.0, 1.0));
            at.translation = Vec3::new(1.7 * out, if k < 0.35 { 1.1 * (k * 9.0).sin().max(0.0) } else { 0.0 } - 0.25 * out, out);
        }
    }
    let afloat = wet && ski.down.is_none();
    if let Ok(mut k) = riders.wakes.get_mut(c.wake) {
        k.mark(pos - f * 1.25, if v > 1.0 { ski.vel } else { f }, if afloat { ((v - 1.5) / 9.0).clamp(0.0, 1.0) } else { 0.0 }, clock);
    }
    // Chorro de la turbina y cortina del derrape.
    c.drip += dt * (v / TOP).min(1.4) * if human { 34.0 } else { 14.0 };
    let drips = c.drip as usize;
    c.drip -= drips as f32;
    let r = right(f);
    for _ in 0..if afloat && v > 4.0 { drips } else { 0 } {
        let jet = -f * (2.0 + 2.0 * ski.throttle) + Vec3::Y * (1.8 + 1.4 * ski.throttle + if ski.boost > 0.0 { 1.6 } else { 0.0 }) + ski.vel * 0.45;
        w.spray.fan(1, pos - f * 1.3 + Vec3::Y * 0.1, jet, 0.7, 0.10, 0.55);
        // El agua sale hacia donde resbala la moto, y a los dos lados en recta.
        let way = if ski.slide.abs() > 1.6 { ski.slide.signum() } else if rand::random::<bool>() { 1.0 } else { -1.0 };
        let much = (ski.slide.abs() / 4.0).min(1.0);
        w.spray.fan(1 + (2.0 * much) as usize, pos + r * way * 0.45 + f * 0.3 + Vec3::Y * 0.08, r * way * (2.0 + 3.0 * much) + Vec3::Y * (1.3 + 1.6 * much) + ski.vel * 0.6, 0.6, 0.075 + 0.05 * much, 0.5);
    }
    let share = if human { 0.34 } else { 0.08 };
    w.loops.hum(Loop::Engine, i, share * (0.45 + 0.55 * ski.throttle), 0.75 + 0.75 * v / TOP + if wet { 0.0 } else { 0.35 });
    if human && afloat {
        w.loops.hum(Loop::Water, i, 0.30 * (v / TOP).min(1.2), 1.0);
    }
}

/// El muelle de la cámara va por detrás de lo que se le pide: lo que hay que adelantarle.
fn lead(vel: Vec3, speed: f32) -> Vec3 {
    vel.with_y(0.0) * (2.0 / (speed * 1.75))
}

fn cameras(st: &mut Stage, cams: &mut Cameras, people: &[usize], dt: f32) {
    const SPEED: f32 = 7.0;
    let win = st.run.race.order()[0];
    if let Some(s) = st.end {
        // Quien gana, de cerca y girando a su alrededor.
        let p = st.run.pose(win).0;
        let a = 0.7 + s * 0.35 + st.run.riders[win].ski.yaw;
        let ahead = lead(st.run.riders[win].ski.vel, SPEED);
        cams.main.speed = SPEED;
        cams.main.aim(p + ahead + Vec3::new(a.sin() * 5.2, 1.9, a.cos() * 5.2), p + ahead + Vec3::Y * 1.15, 0.72);
        return;
    }
    for i in people.iter().copied() {
        let (pos, yaw) = st.run.pose(i);
        let ski = &st.run.riders[i].ski;
        let f = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        let along = if ski.speed() > 4.0 { (f * 0.6 + ski.vel.with_y(0.0).normalize_or(f) * 0.4).normalize_or(f) } else { f };
        // Alguien pegado a la popa taparía la moto propia: la cámara mira por encima.
        let tail = (0..st.crafts.len()).filter(|k| *k != i).any(|k| {
            let d = pos - st.run.pose(k).0;
            (1.2..8.0).contains(&d.dot(along)) && d.dot(right(along)).abs() < 2.2
        });
        let c = &mut st.crafts[i];
        c.hop += (f32::from(tail) - c.hop) * (1.0 - (-3.0 * dt).exp());
        let hop = c.hop;
        c.heading = c.heading.lerp(along, 1.0 - (-3.8 * dt).exp()).normalize_or(along);
        let (eye, look, fov) = behind(pos + lead(ski.vel, SPEED), c.heading, ski.speed(), ski.boost > 0.0);
        let rig = cams.rig(i);
        rig.speed = SPEED;
        // Desde más arriba se mira más cerca, o la moto propia se iría detrás de su tarjeta.
        let down = if people.len() > 4 { 1.0 } else { 4.8 };
        rig.aim(eye + Vec3::Y * 2.1 * hop, look - c.heading * down * hop, fov);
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
        let (pos, ski) = (st.run.pose(i).0, &st.run.riders[i].ski);
        let f = ski.vel.with_y(0.0).normalize_or(ski.dir());
        let c = &mut st.crafts[i];
        c.heading = if cut { f } else { c.heading.lerp(f, 1.0 - (-2.5 * dt).exp()).normalize_or(f) };
        let (h, r) = (c.heading, right(c.heading));
        let off = [h * 7.0 + r * 3.0 + Vec3::Y * 1.5, r * 8.0 + h + Vec3::Y * 2.4, -h * 8.0 + r * 2.0 + Vec3::Y * 3.2, h * 5.5 - r * 6.0 + Vec3::Y * 4.0][st.chase.0 % 4];
        cams.main.speed = SPEED;
        if cut {
            cams.main.cut_to(pos + off, pos + Vec3::Y * 0.9, 0.78);
        } else {
            let to = pos + lead(ski.vel, SPEED);
            cams.main.aim(to + off, to + Vec3::Y * 0.9, 0.78);
        }
    }
}

fn board(court: &mut Court, st: &Stage, people: &[usize]) {
    let run = &st.run;
    for i in 0..court.n() {
        let (r, q) = (&run.riders[i], &run.race.runners[i]);
        court.hud.scores[i] = if q.end.is_some() { clock(run.race.time(i)) } else if court.n() > 1 { format!("{}.º", run.race.place(i)) } else { format!("{} m", (run.race.left(i) / 10.0).round() as u32 * 10) };
        // Con más de cuatro vistas no cabe la ficha de las vueltas.
        let lap = people.len() > 4 && run.race.track.laps > 1 && q.end.is_none();
        court.hud.notes[i] = if q.penalty > 0.0 { format!("+{} s", q.penalty as u32) } else if lap { format!("Vuelta {}", run.race.lap(i)) } else if r.combo > 1 { format!("Racha {}", r.combo) } else { String::new() };
    }
    if st.end.is_some() {
        court.hud.hint.clear();
        return;
    }
    let at: Vec<Vec3> = run.riders.iter().map(|r| r.ski.pos).collect();
    let owner = [st.star];
    let views = if people.is_empty() { &owner[..] } else { people };
    if people.is_empty() {
        // Sin personas se enseña a quien sigue la cámara, con su nombre: va cambiando.
        ["seguido", "mapa", "vuelta", "puesto", "turbo"].iter().for_each(|k| court.hud.drop(k));
        court.hud.pin("seguido", 0, None, Corner::TopLeft, Piece::Turn { player: st.star, text: "En cámara".into() });
    }
    let marks = |i: usize| run.course.buoys.iter().enumerate().map(|(k, b)| (b.at.xz(), run.target(i) == Some(k))).collect();
    run.race.board(&mut court.hud, views, &st.map, &at, &marks);
    for (k, i) in views.iter().copied().enumerate() {
        let own = (views.len() > 1).then_some(i);
        let ski = &run.riders[i].ski;
        let full = ski.tank >= 1.0;
        let label = if views.len() > 4 && (full || ski.boost > 0.0) { if ski.boost > 0.0 { "¡Turbo!".into() } else { format!("Turbos: {}", ski.tank as u32) } } else if ski.boost > 0.0 { "¡Turbo en marcha!".into() } else if full { format!("Turbos listos: {}", ski.tank as u32) } else { "Turbo".to_string() };
        // Redondeado: solo se vuelve a dibujar cuando se nota.
        let value = (ski.tank / TANK * 30.0).round() / 30.0;
        let bar = Piece::Bar(Gauge { label, value, color: if full { GOLD } else { TEAL }, sweet: None });
        // Con más de dos vistas, apartada: en medio va quien corre.
        if views.len() > 2 { court.hud.put("turbo", i, over_card(views.len(), k, Vec2::new(232.0, 48.0)), bar) } else { court.hud.pin("turbo", i, own, Corner::TopLeft, bar) }
    }
    match views {
        [i] if run.riders[*i].combo > 1 => court.hud.pin("racha", 0, None, Corner::Top, Piece::Combo { n: run.riders[*i].combo, text: "boyas".into() }),
        _ => court.hud.drop("racha"),
    }
    court.hud.hint = match people {
        [i] if run.race.runners[*i].wrong > 1.2 => "Vas al revés: da la vuelta.".into(),
        [i] if run.race.clock < 7.0 && run.race.runners[*i].done < 40.0 => "Gas a fondo y sigue la flecha.".into(),
        _ => String::new(),
    };
}

fn pads(court: &mut Court, st: &Stage) {
    for i in 0..court.n() {
        if court.bot(i) {
            continue;
        }
        let r = &st.run.riders[i];
        if st.run.race.runners[i].end.is_some() || st.end.is_some() {
            court.watch(i, "¡Has llegado!", format!("Tu tiempo: {}", clock(st.run.race.time(i))));
            continue;
        }
        let title = if r.ski.down.is_some() {
            "¡Al agua!"
        } else if st.run.race.runners[i].wrong > 1.2 {
            "¡Da la vuelta!"
        } else {
            match st.run.target(i).map(|k| st.run.course.buoys[k].red) {
                Some(true) => "Roja: por la derecha",
                Some(false) => "Amarilla: por la izquierda",
                None => "¡A la meta!",
            }
        };
        let keys = vec![PadKey::new("Turbo").color("coral").on(r.ski.boost > 0.0).off(r.ski.tank < 1.0), PadKey::new("Volver")];
        let text = if court.control(i).grip { "Sigue la flecha de tu color." } else { "Mantén el gas." };
        court.pad(i, title, text, true, Pad::new(Gesture::Handlebar).grip("Gas").keys(keys).gauge((r.ski.tank / TANK * 20.0).round() / 20.0));
    }
}

/// Quien gana lo celebra de pie en su moto; los demás lo miran.
fn celebrate(kit: &mut Kit, st: &mut Stage, riders: &mut Riders, win: usize) {
    let p = st.run.riders[win].ski.pos;
    for i in 0..st.crafts.len() {
        st.crafts[i].swim = None;
        if let Ok((mut at, mut a)) = riders.actors.get_mut(st.crafts[i].avatar) {
            // En la plataforma, detrás del asiento.
            *at = Transform::from_xyz(0.0, 0.42, -0.62);
            a.play(if i == win { joy(i) } else { woe(i) });
            a.look = (i != win).then_some(Target::World(p + Vec3::Y * 1.5));
        }
    }
    let to = (bay().0 - p).with_y(0.0).normalize_or(Vec3::NEG_Z);
    for (k, x) in [-9.0f32, 0.0, 9.0].into_iter().enumerate() {
        fx::firework(kit, p + to * 16.0 + right(to) * x + Vec3::Y * (9.0 + 2.0 * k as f32), PLAYER_COLORS[(win + k) % 8], 1.6);
    }
    fx::hooray(kit, p + Vec3::Y * 2.0);
    sfx(&mut kit.commands, Sfx::Cheer);
}

fn finish(court: &mut Court, st: &Stage) {
    let run = &st.run;
    for i in 0..court.n() {
        let r = &run.riders[i];
        court.stat(i, "clean", f32::from(run.race.runners[i].end.is_some() && r.missed == 0));
        court.stat(i, "jumps", r.jumps as f32);
        court.stat(i, "metres", r.metres);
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
        match run.riders[i].missed {
            0 => format!("{time}, ni una boya fallada"),
            1 => format!("{time}, 1 boya fallada"),
            k => format!("{time}, {k} boyas falladas"),
        }
    });
    court.finish(reports);
}

#[cfg(test)]
mod tests {
    use super::super::ai::Pilot;
    use super::*;
    use crate::motion::{Controls, Move};

    #[test]
    #[ignore = "fotos de pantalla dividida"]
    fn skis_in_split() {
        let mut pilots: [Pilot; MAX_PLAYERS] = default();
        crate::play::trial::film(crate::catalog::ActivityId::WaterScooter, |world, people| {
            let Some(st) = world.get_resource::<Stage>() else { return vec![] };
            let run = &st.run;
            let drives: Vec<Drive> = (0..people).map(|i| pilots[i].drive(&run.course, &run.riders[i].ski, run.race.runners[i].done, run.riders[i].next, &[], 0.9 - 0.06 * i as f32)).collect();
            let mut moves = vec![];
            for (i, d) in drives.into_iter().enumerate() {
                let c = &mut world.resource_mut::<Controls>().0[i];
                (c.wheel, c.grip) = (d.wheel, true);
                if d.turbo { moves.push(Move { seat: i, act: Act::Key(0) }) }
            }
            moves
        });
    }
}
