//! Partidas con personas de mentira y cámara de verdad, para mirar lo que las capturas de siempre
//! no enseñan: el aro, la pantalla partida, el cambio de lado, las repeticiones… No corre sola:
//!
//! `SHOTS=/tmp/fotos PEOPLE=2 OPTION=3 TIME=1 ONLY=aro-1,cambio-1 cargo test people_on_court -- --ignored --nocapture`
//!
//! Para en cuanto tiene las tomas pedidas o a los dos minutos de reloj. `ONLY=nada` solo mide.

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::camera::RenderTarget;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use super::doubles::Duel;
use super::rally::Stage;
use super::strokes::{QUICK, Stroke};
use crate::avatar::AvatarAnim;
use crate::gear::{self, Held};
use crate::playtest::Playtest;
use crate::catalog::ActivityId;
use crate::motion::{Act, Move, Sample, Swing};
use crate::network::dummy::Dummy;
use crate::play::{Actor, Match, Phase, replay::Replay};
use crate::shots::Studio;
use crate::state::*;
use crate::ui::UiAction;
use crate::ui::scenery::MainCamera;

#[test]
#[ignore]
fn people_on_court() {
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<usize>().ok());
    // `ARM=1`: juega alguien que mueve un móvil, y cada golpe se fotografía en cuatro pasos (`paso-1`…).
    let with_arm = number("ARM").is_some();
    let people = if with_arm { 0 } else { number("PEOPLE").unwrap_or(1).clamp(1, 4) };
    let mut s = Studio::new();
    s.app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)));
    {
        let world = s.app.world_mut();
        let mut seats = world.resource_mut::<Seats>();
        (0..4).for_each(|i| seats.0[i].keyboard = i < people);
        let mut lobby = world.resource_mut::<Lobby>();
        lobby.choose(ActivityId::Tennis);
        lobby.players = 4;
        lobby.option = number("OPTION").unwrap_or(1);
        lobby.daytime = Daytime::ALL[number("TIME").unwrap_or(0) % 3];
    }
    let mut arm = with_arm.then(|| Arm::new(&mut s.app, 0.02));
    let mut steps = 0;
    s.act(UiAction::Start);
    (0..60).for_each(|_| s.run(0.05));
    s.act(UiAction::Begin);
    let mut taken: BTreeMap<String, u32> = default();
    let (mut swung, mut replaying) = ([false; 4], 0);
    let mut misses: BTreeMap<String, Vec<(Vec3, f32)>> = default();
    let (mut waited, mut last) = (0.0, None);
    let wanted: Vec<String> = std::env::var("ONLY").unwrap_or("aro-1".into()).split(',').map(String::from).collect();
    let mut done = 0;
    let clock = std::time::Instant::now();
    while done < wanted.len() && clock.elapsed().as_secs() < number("SECONDS").unwrap_or(120) as u64 {
        // Si toca un golpe, el fotograma cae justo en el impacto.
        let world = s.app.world_mut();
        let next = world.get_resource::<Duel>().and_then(|d| d.r.due.map(|due| due.when - d.r.clock)).filter(|t| (0.0..1.0 / 60.0).contains(t));
        world.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(next.map_or(1.0 / 60.0, |t| t + 0.0004))));
        if let Some(arm) = &mut arm {
            arm.live(&mut s.app, next.map_or(1.0 / 60.0, |t| f64::from(t) + 0.0004));
        }
        s.run(0.05);
        if with_arm && let Some(d) = s.app.world().get_resource::<Duel>() {
            let (r, hit) = (&d.r, d.hit.filter(|h| h.who == 0).map(|h| d.r.clock - h.when));
            let left = r.impact(0).map(|i| i.1);
            let due = match steps % 4 {
                0 => left.is_some_and(|l| (0.0..0.24).contains(&l)),
                1 => left.is_some_and(|l| l < 0.09),
                2 => hit.is_some_and(|h| (0.0..0.1).contains(&h)),
                _ => hit.is_some_and(|h| (0.12..0.4).contains(&h)),
            };
            if due {
                let (feet, end) = (r.bodies[0].at, r.end(0));
                steps += 1;
                let name = format!("paso-{steps}");
                if wanted.contains(&name) {
                    done += 1;
                    let look = Vec3::new(feet.x, 1.1, feet.y);
                    close_up(&mut s, &name, look + Vec3::new(1.5, 0.8, 3.4) * Vec3::new(end, 1.0, end), look);
                }
            }
        }
        let world = s.app.world_mut();
        if world.resource::<Match>().phase == Phase::Results {
            break;
        }
        let Some(duel) = world.get_resource::<Duel>() else { continue };
        let r = &duel.r;
        let mut moves = vec![];
        let mut name: Option<&str> = None;
        for i in 0..people {
            match r.countdown(i) {
                Some((left, _)) => {
                    if (0.30..0.34).contains(&left) {
                        name = Some(if matches!(r.stage, Stage::Toss(_)) { "lanzada" } else { "aro" });
                    }
                    let when = [-0.12, 0.0, 0.1, -0.02][(r.strokes as usize + i) % 4];
                    if left < when && !swung[i] {
                        swung[i] = true;
                        moves.push(Move { seat: i, act: Act::Swing(Swing::new(0.8).spin([-0.8, 0.1, 0.7][r.strokes as usize % 3])) });
                    }
                }
                None => swung[i] = false,
            }
        }
        if let Stage::Ready(t) = r.stage && r.clock - t > 1.0 {
            name = r.bodies[r.server].human.then_some("espera");
            moves.push(Move { seat: r.server, act: Act::Swing(Swing::new(0.5)) });
        }
        if r.stage == Stage::Live && r.strokes == 4 && r.ball.at.z.abs() < 2.0 {
            name = name.or(Some("peloteo"));
        }
        if r.stage == Stage::Change {
            waited += 1.0 / 60.0;
            if (1.6..1.63).contains(&waited) || (3.0..3.03).contains(&waited) {
                name = Some("cambio");
            }
        } else {
            waited = 0.0;
        }
        if r.stage != Stage::Over && matches!(r.stage, Stage::Dead(t) if (0.9..0.92).contains(&(t - r.clock))) {
            name = Some("punto");
        }
        if r.score.winner().is_some() && matches!(r.stage, Stage::Dead(t) if (0.5..0.52).contains(&(t - r.clock))) {
            name = Some("ganadores");
        }
        // ¿Pasa la raqueta por la bola en el impacto?
        let ball = r.ball.at;
        let struck: Vec<(usize, Vec3, String)> = world.run_system_once(move |q: Query<(&Actor, &Transform, &AvatarAnim)>| {
            q.iter().filter(|(.., a)| a.struck()).map(|(i, t, a)| (i.0, t.transform_point(a.tip(crate::gear::RIGHT, 0.47)), format!("{:?}", a.acting().map(|a| a.0)))).collect::<Vec<_>>()
        }).unwrap();
        for (_, tip, what) in struck {
            misses.entry(what).or_default().push((tip - ball, tip.y));
        }
        let world = s.app.world_mut();
        // El instante del golpe, de cerca.
        let duel = world.resource::<Duel>();
        if duel.hit != last && !world.resource::<Replay>().active() && let Some(h) = duel.hit {
            let n = taken.entry(format!("{:?}", h.stroke)).or_default();
            *n += 1;
            let name = format!("{:?}-{n}", h.stroke);
            if wanted.contains(&name) {
                done += 1;
                let feet = duel.r.bodies[h.who].at;
                let end = duel.r.end(h.who);
                let look = Vec3::new(feet.x, h.at.y * 0.4 + 0.6, feet.y);
                close_up(&mut s, &name, look + if h.at.y > 1.6 { Vec3::new(3.0, 0.5, -1.2) } else { Vec3::new(1.4, 0.5, -3.0) } * Vec3::new(end, 1.0, end), look);
            }
        }
        let world = s.app.world_mut();
        last = world.resource::<Duel>().hit;
        if world.resource::<Replay>().active() {
            replaying += 1;
            if replaying % 60 == 40 {
                name = Some("repeticion");
            }
        }
        world.write_message_batch(moves);
        if let Some(name) = name {
            let n = taken.entry(name.into()).or_default();
            *n += 1;
            let name = format!("{name}-{n}");
            if wanted.contains(&name) {
                done += 1;
                s.snap(&name);
            }
        }
    }
    for (what, v) in misses {
        // La mediana: los golpes al aire no cuentan para esto.
        let middle = |f: fn(&(Vec3, f32)) -> f32| { let mut l: Vec<f32> = v.iter().map(f).collect(); l.sort_by(f32::total_cmp); l[l.len() / 2] };
        println!("{what}: {} golpes, de la raqueta a la bola {:.2} de mediana ({:.2} a los lados, {:.2} en alto, {:.2} de fondo), altura {:.2}", v.len(), middle(|m| m.0.length()), middle(|m| m.0.x.abs()), middle(|m| m.0.y), middle(|m| m.0.z.abs()), middle(|m| m.1));
    }
}

/// Una foto con el tiempo parado y una cámara aparte.
fn close_up(s: &mut Studio, name: &str, eye: Vec3, look: Vec3) {
    let world = s.app.world_mut();
    world.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    let cam = world.run_system_once(move |mut commands: Commands, main: Single<&RenderTarget, With<MainCamera>>| {
        let lens = Projection::Perspective(PerspectiveProjection { fov: 0.75, ..default() });
        commands.spawn((Camera3d::default(), Camera { order: 5, ..default() }, main.clone(), lens, Tonemapping::AcesFitted, Transform::from_translation(eye).looking_at(look, Vec3::Y))).id()
    }).unwrap();
    s.snap(name);
    s.app.world_mut().despawn(cam);
}

/// El centro del cordaje pasa por la bola en el instante del golpe, en un partido entero con gente
/// y CPU de todas las tallas. Se mide con las transformaciones ya propagadas.
#[test]
fn rackets_meet_the_ball() {
    let mut g = Playtest::new().coarse(60.0);
    let mut all: BTreeMap<String, Vec<(f32, Vec3, f32, bool)>> = default();
    for people in [2, 4] {
        g.play(ActivityId::Tennis, 1, people, 4);
        let (mut was, mut last, mut swung): (Option<(f32, [Vec3; 4])>, _, _) = (None, None, [false; 4]);
        for _ in 0..60 * 150 {
            g.step();
            if g.phase() == Phase::Results {
                break;
            }
            let world = g.app.world_mut();
            if world.resource::<Replay>().active() || world.get_resource::<Duel>().is_none() {
                was = None;
                continue;
            }
            let heads: Vec<(usize, Vec3)> = world.run_system_once(|q: Query<(&Held, &GlobalTransform)>, who: Query<&Actor>| {
                q.iter().filter(|(h, _)| h.hand == Some(gear::RIGHT)).filter_map(|(h, t)| Some((who.get(h.by).ok()?.0, t.transform_point(Vec3::Y * 0.47)))).collect::<Vec<_>>()
            }).unwrap();
            let mut now = [Vec3::ZERO; 4];
            heads.into_iter().for_each(|(i, p)| now[i] = p);
            let r = &world.resource::<Duel>().r;
            let clock = r.clock;
            let hit = world.resource::<Duel>().hit;
            if hit != last && let (Some(h), Some((t, old))) = (hit, was) {
                let k = ((h.when - t) / (clock - t)).clamp(0.0, 1.0);
                let miss = old[h.who].lerp(now[h.who], k) - h.at;
                let b = &r.bodies[h.who];
                all.entry(format!("{:?}", h.stroke)).or_default().push((miss.length(), miss, h.at.distance(h.stroke.contact(b.at, r.end(h.who), b.tall)), b.human));
            }
            (last, was) = (hit, Some((clock, now)));
            let moves = drive(r, people, &mut swung);
            world.write_message_batch(moves);
        }
        g.act(UiAction::ExitToMenu);
    }
    for (what, v) in &all {
        let mean = v.iter().map(|m| m.0).sum::<f32>() / v.len() as f32;
        let worst = v.iter().max_by(|a, b| a.0.total_cmp(&b.0)).expect("hay golpes");
        println!("{what}: {} golpes, a {mean:.3} de media; el peor a {:.3} ({:.2}), con la bola a {:.2} de su sitio, persona: {}", v.len(), worst.0, worst.1, worst.2, worst.3);
        for m in v.iter().filter(|m| m.0 > 0.2) { println!("     {:.2} {:.2} {:.2} {}", m.0, m.1, m.2, m.3); }
    }
    for (what, v) in &all {
        let mean = v.iter().map(|m| m.0).sum::<f32>() / v.len() as f32;
        assert!(mean < 0.12 && v.iter().all(|m| m.0 < 0.25), "{what}: la raqueta no pasa por la bola");
    }
    // Una volea por la izquierda no sale en todos los partidos.
    assert!(all.len() >= 5, "faltan golpes por ver: {:?}", all.keys());
}

/// El brazo de alguien que juega con el móvil en la mano: ve venir la bola, prepara a su lado y pasa la
/// raqueta cuando le llega, llevándola hacia donde la quiere mandar.
pub struct Arm {
    phone: Dummy,
    /// Reloj del móvil, lo que tarda la red y la última muestra enviada.
    clock: f64,
    net: f64,
    sent: u64,
    /// Posturas: cuándo y cuánto ha girado (vector de rotación).
    keys: Vec<(f64, Vec3)>,
    /// El golpe que ya está preparado.
    plan: Option<u32>,
    pub aim: f32,
    shots: u32,
}

impl Arm {
    pub fn new(app: &mut App, net: f64) -> Self {
        Self { phone: Dummy::connect(app, true), clock: 100.0, net, sent: 6000, keys: vec![(100.0, Vec3::ZERO)], plan: None, aim: 0.0, shots: 0 }
    }

    /// Cómo está el móvil en ese segundo.
    fn turn(&self, t: f64) -> Quat {
        let k = self.keys.iter().rposition(|k| k.0 <= t).unwrap_or(0);
        let (a, b) = (self.keys[k], *self.keys.get(k + 1).unwrap_or(&self.keys[k]));
        let x = if b.0 > a.0 { ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) as f32 } else { 0.0 };
        Quat::from_scaled_axis(a.1.lerp(b.1, x * x * x * (10.0 - 15.0 * x + 6.0 * x * x)))
    }

    /// Lo que gira el móvil, en grados, entre su postura y la que se le dé.
    pub fn off(&self, hold: Quat) -> f32 {
        (self.turn(self.clock) * Vec3::NEG_Z).angle_between(hold * Vec3::NEG_Z).to_degrees()
    }

    fn then(&mut self, keys: &[(f64, Vec3)]) {
        let now = self.turn(self.clock).to_scaled_axis();
        self.keys.truncate(0);
        self.keys.push((self.clock, now));
        self.keys.extend(keys.iter().map(|k| (self.clock + k.0, k.1)));
    }

    /// Pasa un fotograma: decide, mueve el brazo y manda lo que ya habría llegado por la red.
    pub fn live(&mut self, app: &mut App, dt: f64) {
        self.clock += dt;
        if let Some(duel) = app.world().get_resource::<Duel>() {
            let r = &duel.r;
            let coming = r.impact(0);
            if let Stage::Ready(t) = r.stage && r.server == 0 && r.clock - t > 0.8 && self.keys.last().is_none_or(|k| k.0 < self.clock) {
                self.then(&[(0.3, Vec3::X * -0.5), (0.5, Vec3::X * 0.6), (1.2, Vec3::ZERO)]);
            }
            if coming.is_none() { self.plan = None }
            match coming {
                Some((stroke, left)) if self.plan != Some(r.strokes) && (0.2..if stroke == Stroke::Serve { 1.2 } else { 0.62 }).contains(&left) => {
                    self.plan = Some(r.strokes);
                    self.shots += 1;
                    self.aim = [-1.0, 1.0, 0.0][self.shots as usize % 3];
                    // Unas veces sigue el aro, con más o menos tino, y otras espera a tener la bola encima.
                    let left = (left - QUICK + [0.0, 0.03, -0.03, QUICK][self.shots as usize % 4]) as f64;
                    let keys = if matches!(stroke, Stroke::Serve | Stroke::Smash) {
                        let side = Vec3::Y * -0.45 * self.aim;
                        [(left - 0.15, Vec3::X * 1.9 - side), (left + 0.13, Vec3::X * 0.1 + side), (left + 0.3, Vec3::X * 0.1 + side), (left + 0.9, Vec3::ZERO)]
                    } else {
                        let hand = if matches!(stroke, Stroke::Forehand | Stroke::VolleyRight) { 1.0 } else { -1.0 };
                        let (axis, middle) = (Vec3::new(0.12, hand, 0.0).normalize(), -0.35 - 0.6 * self.aim * hand);
                        [(left - 0.15, axis * (middle - 1.05)), (left + 0.15, axis * (middle + 1.05)), (left + 0.3, axis * (middle + 1.05)), (left + 0.9, Vec3::ZERO)]
                    };
                    self.then(&keys);
                }
                _ => {}
            }
        }
        const H: f64 = 0.004;
        let mut batch = vec![];
        while (self.sent + 1) as f64 / 60.0 + self.net <= self.clock {
            self.sent += 1;
            let t = self.sent as f64 / 60.0;
            let (a, q, b) = (self.turn(t - H), self.turn(t), self.turn(t + H));
            let spin = (a.inverse() * b).to_scaled_axis() / (2.0 * H as f32);
            let mut m = Sample { t: 0.0, q, spin, accel: Vec3::ZERO }.to_phone();
            m[0] = t;
            batch.push(m);
        }
        if !batch.is_empty() {
            self.phone.motion(batch);
        }
    }

    pub fn center(&self) {
        self.phone.center();
    }
}

/// Quien mueve el móvil ve moverse su raqueta: le da a la bola con ella, y la bola va hacia donde lleva
/// el golpe. Todo el camino, de los mensajes del móvil a los huesos del tenista.
#[test]
fn the_phone_is_the_racket() {
    let mut g = Playtest::new().coarse(60.0);
    let mut arm = Arm::new(&mut g.app, 0.02);
    g.play(ActivityId::Tennis, 1, 1, 4);
    let (mut was, mut last): (Option<(f32, Vec3)>, _) = (None, None);
    let mut shots: BTreeMap<String, Vec<(f32, Vec3, f32, f32)>> = default();
    let (mut off, mut jump, mut airs) = (vec![], (0.0f32, String::new()), 0);
    let mut heard = g.app.world().resource::<Messages<Move>>().get_cursor_current();
    let mut sent = 0.0;
    for k in 0..60 * 300 {
        if k == 30 { arm.center() }
        arm.live(&mut g.app, 1.0 / 60.0);
        g.step();
        if g.phase() == Phase::Results {
            break;
        }
        let world = g.app.world_mut();
        for m in heard.read(world.resource::<Messages<Move>>()) {
            if let (0, Act::Swing(s)) = (m.seat, m.act) { sent = s.side; airs += 1 }
        }
        if world.resource::<Replay>().active() || world.get_resource::<Duel>().is_none() {
            was = None;
            continue;
        }
        // El centro del cordaje, desde los pies del tenista, y hacia dónde apunta la raqueta.
        let (head, feet, dir) = world.run_system_once(|q: Query<(&Held, &GlobalTransform)>, who: Query<(&Actor, &GlobalTransform)>| {
            q.iter().filter(|(h, _)| h.hand == Some(gear::RIGHT)).find_map(|(h, t)| {
                let (a, feet) = who.get(h.by).ok()?;
                (a.0 == 0).then(|| (t.transform_point(Vec3::Y * 0.47), feet.translation(), feet.rotation().inverse() * t.rotation() * Vec3::Y))
            })
        }).unwrap().expect("tiene raqueta");
        let duel = world.resource::<Duel>();
        let hit = duel.hit.filter(|h| h.who == 0);
        if let Some((_, old)) = was {
            let far = (head - feet).distance(old);
            if far > jump.0 && duel.r.stage == Stage::Live && duel.r.coming(0).is_some() { jump = (far, format!("{:?}", duel.r.coming(0))) }
        }
        if duel.hands[0].now.is_some() && duel.r.stage == Stage::Live {
            let hold = Quat::from_rotation_y(std::f32::consts::PI) * duel.hands[0].now.unwrap().0;
            off.push((hold * Vec3::NEG_Z).angle_between(dir).to_degrees());
        }
        if hit != last && let (Some(h), Some((t, old))) = (hit, was) {
            let r = &duel.r;
            let end = r.end(0);
            let at = h.at - feet;
            let k = ((h.when - t) / (r.clock - t)).clamp(0.0, 1.0);
            let miss = old.lerp(head - feet, k) - at;
            // Hacia dónde sale, como en `hit`: lo que se aparta de ir al centro.
            let side = r.ball.v.x / r.ball.v.z.abs() * 18.0 * end + h.at.x * end * 0.55;
            // Un saque va a su cuadro, que está a un lado: cuenta hacia dónde lo lleva el brazo.
            let side = if h.stroke == Stroke::Serve { sent * 4.5 } else { side };
            shots.entry(format!("{:?}", h.stroke)).or_default().push((miss.length(), miss, arm.aim, side / 4.5));
            println!("{:?}: a {:.2} m, quería {} (el golpe dijo {sent:.2}) y sale {:.2}", h.stroke, miss.length(), arm.aim, side / 4.5);
        }
        (last, was) = (hit, Some((duel.r.clock, head - feet)));
    }
    off.sort_by(f32::total_cmp);
    let all: Vec<_> = shots.values().flatten().collect();
    let good = all.iter().filter(|s| if s.2 == 0.0 { s.3.abs() < 0.45 } else { s.3 * s.2 > 0.25 }).count();
    let mean = all.iter().map(|s| s.0).sum::<f32>() / all.len().max(1) as f32;
    println!("{} golpes de {airs} gestos; la raqueta pasa a {mean:.2} m de la bola y apunta a {:.0} grados del móvil (95 %: {:.0}); {good} van adonde se quería; lo más que salta en un fotograma, {:.2} m ({})", all.len(), off[off.len() / 2], off[off.len() * 95 / 100], jump.0, jump.1);
    assert!(all.len() >= 12, "casi no le da: {}", all.len());
    assert!(mean < 0.15 && good * 10 >= all.len() * 8, "{shots:.2?}");
    // Ni se retrasa ni da tirones: en plena pasada, el cordaje hace casi medio metro por fotograma.
    assert!(off[off.len() / 2] < 5.0 && jump.0 < 0.9);
}

/// Lo que tarda de verdad la raqueta en moverse desde que el dato llega al PC, con el reloj de la pared:
/// la tele a 60 fotogramas y cada muestra cuando le da la gana. Sin dibujar: eso va aparte.
/// `cargo test how_long_the_racket_takes -- --ignored --nocapture`.
#[test]
#[ignore = "mide tiempos: sola y con el equipo en calma"]
fn how_long_the_racket_takes() {
    use crate::motion::lag::{Lag, summary};
    let mut g = Playtest::new().coarse(60.0);
    let mut arm = Arm::new(&mut g.app, 0.0);
    g.play(ActivityId::Tennis, 1, 1, 4);
    let frame = Duration::from_secs_f64(1.0 / 60.0);
    let (mut all, mut work) = (vec![], vec![]);
    for k in 0..60 * 60 {
        let start = std::time::Instant::now();
        let real = g.phase() == Phase::Play && all.len() < 1100;
        if real {
            std::thread::sleep(frame.mul_f32((k * 37 % 100) as f32 / 100.0));
        }
        arm.live(&mut g.app, 1.0 / 60.0);
        if k == 30 { arm.center() }
        if real {
            std::thread::sleep(frame.saturating_sub(start.elapsed()));
        }
        let begun = std::time::Instant::now();
        g.step();
        work.push(begun.elapsed().as_secs_f32() * 1000.0);
        let fresh = std::mem::take(&mut g.app.world_mut().resource_mut::<Lag>().page);
        if real { all.extend(fresh) }
        if all.len() >= 1100 { break }
    }
    let ((mean, half, most), cpu) = (summary(&all).expect("se ha movido"), summary(&work).unwrap());
    println!("{} movimientos: {mean:.1} ms de media, la mitad en {half:.1} y el 95 % en {most:.1}; de eso, {:.1} ms son de calcular el fotograma", all.len(), cpu.1);
    assert!(all.len() > 500 && most < 40.0);
}

/// Lo que hacen las personas de mentira: sacan al segundo y golpean, unas veces pronto y otras tarde.
fn drive(r: &super::rally::Rally, people: usize, swung: &mut [bool; 4]) -> Vec<Move> {
    let mut moves = vec![];
    for i in 0..people {
        match r.countdown(i) {
            Some((left, _)) => {
                let when = [-0.12, 0.0, 0.1, -0.02][(r.strokes as usize + i) % 4];
                if left < when && !swung[i] {
                    swung[i] = true;
                    moves.push(Move { seat: i, act: Act::Swing(Swing::new(0.8).spin([-0.8, 0.1, 0.7][r.strokes as usize % 3])) });
                }
            }
            None => swung[i] = false,
        }
    }
    if let Stage::Ready(t) = r.stage && r.clock - t > 1.0 {
        moves.push(Move { seat: r.server, act: Act::Swing(Swing::new(0.5)) });
    }
    moves
}
