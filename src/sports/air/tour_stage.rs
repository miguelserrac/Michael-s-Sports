//! El sobrevuelo en pantalla: avionetas, globos con interrogante, cuaderno de rincones y cámaras.

use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::craft::{self, CHASE, Craft};
use super::flight::{MAP, Sky, held};
use super::scene::posts;
use super::tour::{Event, TIME, Tour};
use crate::audio::{Loops, Sfx, sfx, sfx_with};
use crate::avatar::{AvatarAnim, Limb, Target};
use crate::gear::Ride;
use crate::geo::*;
use crate::island::{Ground, sights::SIGHTS};
use crate::kit::Kit;
use crate::motion::{Act, Gesture};
use crate::network::{Haptic, Pad, PadKey};
use crate::play::hud::{Corner, Map, Piece};
use crate::play::rush::Rush;
use crate::play::views::{Cameras, Only, slot};
use crate::play::{Court, Match, crowd, fx, rank, untie};
use crate::progress::Progress;
use crate::state::*;
use crate::textures::Tex;

const FINALE: f32 = 5.0;
const CORAL: Color = hex(0xff7a5c);
const TEAL: Color = hex(0x18b6b0);
const GOLD: Color = hex(0xffc93c);
/// Segundos que frena cada toque del botón.
const BRAKE: f32 = 1.6;
/// Rincones que salen a la vez en el mapa.
const MARKS: usize = 6;
/// Metros entre dos del mapa para que no se monten.
const APART: f32 = 120.0;

/// Globo que señala un rincón sin descubrir.
#[derive(Component)]
pub struct Mark(usize);

/// Flecha de una persona hacia el rincón más cercano.
#[derive(Component)]
pub struct Pointer(usize);

#[derive(Resource)]
pub struct Stage {
    tour: Tour,
    crafts: Vec<Craft>,
    map: Map,
    split: Vec<usize>,
    brake: Vec<f32>,
    /// Lo último que ha encontrado cada uno, su frase y hasta cuándo se enseña.
    told: Vec<(String, String, f32)>,
    /// El más cercano sin ver, que se mira de vez en cuando.
    near: Vec<Option<(usize, f32)>>,
    look: f32,
    end: Option<f32>,
}

#[cfg(test)]
impl Stage {
    /// Inclinación y botón de una persona de mentira: va a por el rincón más cercano.
    pub fn ghost(&self, i: usize) -> Option<(Vec2, bool)> {
        let p = &self.tour.flyers.get(i)?.plane;
        let (k, far) = self.tour.nearest(i)?;
        let to = crate::island::sights::SIGHTS[k].at();
        let s = super::flight::fly_to(p, to + Vec3::Y * 4.0, 1.4);
        Some((Vec2::new(s.turn, s.climb), far > 150.0))
    }

    pub fn moment(&self) -> (f32, Option<f32>) {
        (self.tour.clock, self.end)
    }
}

/// Costa vista desde arriba, para el mapa.
pub fn shoreline() -> Vec<Vec2> {
    const N: usize = 96;
    (0..=N)
        .map(|k| {
            let d = Vec2::from_angle(k as f32 / N as f32 * std::f32::consts::TAU);
            // De fuera adentro, hasta tocar tierra.
            let r = (0..200).map(|j| 780.0 - j as f32 * 4.0).find(|r| { let p = d * *r; crate::island::height(p.x, p.y) > 0.5 }).unwrap_or(60.0);
            d * r
        })
        .collect()
}

fn marker() -> Geo {
    let mut g = Geo::new();
    g.append(&crate::decor::balloon(CORAL), Transform::from_scale(Vec3::splat(2.3)));
    // Interrogante gordo, por las dos caras.
    for s in [1.0f32, -1.0] {
        let hook: Vec<Vec3> = (0..=14).map(|k| { let a = 2.9 - k as f32 / 14.0 * 4.2; Vec3::new(0.62 * a.cos() * s, 3.55 + 0.62 * a.sin(), 2.32 * s) }).chain([Vec3::new(0.0, 2.72, 2.42 * s), Vec3::new(0.0, 2.35, 2.42 * s)]).collect();
        g.tex(Tex::Lamp).tube(&hook, 0.20, Color::WHITE).ball(Vec3::new(0.0, 1.72, 2.30 * s), 0.27, Color::WHITE);
    }
    g
}

pub fn setup(mut kit: Kit, session: Res<Session>, seats: Res<Seats>, game: Res<Match>, progress: Res<Progress>, lobby: Res<Lobby>, mut cams: Cameras) {
    let root = fx::scene_root(&mut kit);
    let n = session.len();
    let people = session.people(&seats);
    let known: Vec<Vec<u16>> = session.players.iter().map(|p| if p.cpu { vec![] } else { progress.profiles.get(&p.spec.id).map(|p| p.sights.clone()).unwrap_or_default() }).collect();
    let tour = Tour::new(&known, lobby.daytime);
    cams.split(&people);
    let views = if people.len() > 1 { people.len() } else { 0 };
    let mut kids = vec![];
    let mut crafts = vec![];
    for i in 0..n {
        let c = craft::spawn(&mut kit, &session, &game, &progress, i, &tour.flyers[i].plane, &people);
        kids.extend(c.parts());
        crafts.push(c);
    }
    let toy = kit.mats.toy.clone();
    for (k, s) in SIGHTS.iter().enumerate().filter(|(k, _)| tour.open(*k)) {
        let mesh = kit.cached("globo de rincón", marker);
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_translation(s.at() + Vec3::Y * 10.0), Mark(k), NotShadowCaster)).id());
    }
    for i in people.iter().copied() {
        let mesh = craft::arrow(&mut kit, GOLD, 8);
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_scale(Vec3::splat(1e-3)), Pointer(i), Only(i), NotShadowCaster)).id());
    }
    kit.adopt(root, &kids);
    // Las avionetas de frente, con la bahía detrás.
    let c = tour.flyers.iter().map(|f| f.plane.pos).sum::<Vec3>() / n as f32;
    cams.main.cut_to(c + Vec3::new(9.0, 1.2, -13.0), c + Vec3::Y * 0.8, 0.8);
    for i in people.iter().filter(|_| views > 0) {
        let p = &tour.flyers[*i].plane;
        cams.rig(*i).cut_to(p.pos - p.dir() * 9.0 + Vec3::Y * 3.0, p.pos + p.dir() * 14.0, 0.95);
    }
    let map = Map::new(&shoreline(), true);
    kit.commands.insert_resource(Stage { tour, crafts, map, split: people, brake: vec![0.0; n], told: vec![default(); n], near: vec![None; n], look: 0.0, end: None });
}

#[derive(SystemParam)]
pub struct Around<'w> {
    ground: Res<'w, Ground>,
    crowd: ResMut<'w, crowd::Mood>,
    loops: ResMut<'w, Loops>,
    progress: ResMut<'w, Progress>,
    time: Res<'w, Time>,
}

#[derive(SystemParam)]
pub struct Bits<'w, 's> {
    rides: Query<'w, 's, (&'static mut Transform, &'static mut Ride), Without<AvatarAnim>>,
    actors: Query<'w, 's, &'static mut AvatarAnim>,
    rushes: Query<'w, 's, &'static mut Rush>,
    marks: Query<'w, 's, (&'static Mark, &'static mut Transform, &'static mut Visibility), (Without<Ride>, Without<AvatarAnim>)>,
    pointers: Query<'w, 's, (&'static Pointer, &'static mut Transform), (Without<Ride>, Without<AvatarAnim>, Without<Mark>)>,
}

pub fn play(mut kit: Kit, mut court: Court, mut stage: ResMut<Stage>, mut cams: Cameras, mut w: Around, mut q: Bits) {
    let st = &mut *stage;
    let (dt, n) = (court.dt(), court.n());
    let people = court.people();
    if people != st.split && st.end.is_none() {
        cams.split(&people);
        st.split = people.clone();
    }
    st.brake.iter_mut().for_each(|b| *b = (*b - dt).max(0.0));
    for (i, act) in court.moves() {
        if act == Act::Key(0) {
            st.brake[i] = BRAKE;
        }
    }
    let over = st.end.is_some();
    let sticks: Vec<_> = (0..n)
        .map(|i| (!court.bot(i)).then(|| super::flight::Stick { brake: st.brake[i] > 0.0, ..held(court.control(i)) }))
        // Al acabar, cada avión sigue recto y sube un poco.
        .map(|s| if over { Some(super::flight::Stick { climb: 0.25, ..default() }) } else { s })
        .collect();
    let skill: Vec<f32> = (0..n).map(|i| court.prowess(i)).collect();
    let events = {
        let ground = &*w.ground;
        let sky = Sky { height: &|x, z| ground.height(x, z), posts: posts(), bridge: true, zone: MAP };
        st.tour.advance(dt, &sticks, &skill, &sky)
    };
    for (i, e) in events {
        react(&mut kit, &mut court, st, &mut cams, &mut w, i, e);
    }
    if st.tour.clock > TIME && st.end.is_none() {
        st.end = Some(0.0);
        cams.join();
        cams.main.cut = true;
        fx::crown(&mut kit, st.crafts[star(st)].plane, star(st), &court.session, 2.6, &people);
        ["mapa", "tiempo", "cuaderno", "cerca", "hallazgo"].iter().for_each(|k| court.hud.drop(k));
        sfx(&mut kit.commands, Sfx::Cheer);
        w.crowd.cheer(1.0);
        let i = star(st);
        let p = st.tour.flyers[i].plane;
        for (k, x) in [-14.0f32, 0.0, 14.0].into_iter().enumerate() {
            let side = p.dir().cross(Vec3::Y).normalize_or(Vec3::X);
            fx::firework(&mut kit, p.pos + p.dir() * 95.0 + side * x + Vec3::Y * (14.0 + 4.0 * k as f32), PLAYER_COLORS[(i + k) % 8], 2.6);
        }
    }
    let k = st.tour.between();
    let mut at = vec![Transform::IDENTITY; n];
    for i in 0..n {
        let f = &st.tour.flyers[i];
        at[i] = f.plane.pose(k);
        st.crafts[i].draw(i, &f.plane, at[i], f.gas, people.contains(&i), &mut q.rides, &mut q.actors, &mut q.rushes, &mut w.loops, dt);
    }
    st.look -= dt;
    if st.look <= 0.0 {
        st.look = 0.4;
        (0..n).for_each(|i| st.near[i] = st.tour.nearest(i));
    }
    signs(st, &people, &at, &mut q, w.time.elapsed_secs_wrapped(), dt);
    cameras(st, &mut cams, &people, &at, dt);
    board(&mut court, st, &people);
    if let Some(s) = st.end {
        let i = star(st);
        if let Ok(mut a) = q.actors.get_mut(st.crafts[i].avatar) {
            // Un saludo desde la cabina.
            a.reach(Limb::LeftHand, Target::Local(Vec3::new(0.42 + 0.12 * (s * 9.0).sin(), 1.75, 0.10)));
        }
        st.end = Some(s + dt);
        if s > FINALE {
            finish(&mut court, st);
        }
    }
}

/// Quien más ha visto.
fn star(st: &Stage) -> usize {
    (0..st.crafts.len()).max_by_key(|i| (st.tour.flyers[*i].count(), usize::MAX - *i)).unwrap_or(0)
}

fn react(kit: &mut Kit, court: &mut Court, st: &mut Stage, cams: &mut Cameras, w: &mut Around, i: usize, e: Event) {
    let human = !court.bot(i);
    let pos = st.tour.flyers[i].plane.pos;
    let clock = st.tour.clock;
    match e {
        Event::Found { sight, new } => {
            let s = &SIGHTS[sight];
            fx::burst(kit, s.at() + Vec3::Y * 14.0, CORAL, 14, 0.5, 9.0);
            if !human || st.end.is_some() {
                return;
            }
            if new {
                sfx(&mut kit.commands, Sfx::Badge);
                let who = &court.session.players[i].spec;
                let me = w.progress.profiles.entry(who.id.clone()).or_default();
                me.name = who.name.clone();
                if !me.sights.contains(&(sight as u16)) {
                    me.sights.push(sight as u16);
                }
            } else {
                sfx_with(&mut kit.commands, Sfx::Good, 0.7, 1.0);
            }
            fx::pop_on(kit, st.crafts[i].plane, slot(&st.split, i), 3.7, if new { "¡Nuevo!" } else { "¡Otra vez aquí!" }, 34.0, if new { GOLD } else { TEAL }, 1.6);
            st.told[i] = (s.name.into(), if new { s.line.into() } else { "Ya lo tenías en el cuaderno.".into() }, clock + 5.5);
            st.look = 0.0;
            court.buzz(i, Haptic::Good);
        }
        Event::Bridge if human => {
            sfx(&mut kit.commands, Sfx::Fanfare);
            fx::pop_on(kit, st.crafts[i].plane, slot(&st.split, i), 5.0, "¡Por el ojo de la aguja!", 40.0, GOLD, 2.2);
            court.best(i, "under_bridge", 1.0);
            w.crowd.cheer(1.0);
        }
        Event::Crater if human => {
            sfx(&mut kit.commands, Sfx::Quake);
            cams.rig(i).shake += 0.5;
            fx::boom(kit, SIGHTS[0].at() + Vec3::Y * 2.0, 5.0);
            st.told[i] = ("¡El volcán!".into(), "Lo has despertado. Solo un poquito.".into(), clock + 6.0);
            court.best(i, "crater", 1.0);
            court.buzz(i, Haptic::Hit);
        }
        Event::Bounce if human => {
            sfx_with(&mut kit.commands, Sfx::Bonk, 0.7, 0.9);
            cams.rig(i).shake += 0.35;
            court.buzz(i, Haptic::Hit);
            if pos.y < 6.0 { fx::splash(kit, pos.with_y(0.3)) } else { fx::dust(kit, pos - Vec3::Y * 1.5, hex(0xe6d9bd), 2.0) }
        }
        _ => {}
    }
}

/// Globos de los rincones y flechas hacia el más cercano.
fn signs(st: &Stage, people: &[usize], at: &[Transform], q: &mut Bits, now: f32, dt: f32) {
    for (m, mut t, mut seen) in &mut q.marks {
        // Está mientras a alguien le falte; si ya los tiene en el cuaderno, mientras no lo visite hoy.
        let wanted = |i: usize| { let f = &st.tour.flyers[i]; !f.seen[m.0] };
        let on = if people.is_empty() { (0..at.len()).any(wanted) } else { people.iter().any(|i| wanted(*i)) };
        let near = at.iter().map(|a| a.translation.distance_squared(t.translation)).fold(f32::MAX, f32::min);
        seen.set_if_neq(if on && near < 620.0f32.powi(2) { Visibility::Inherited } else { Visibility::Hidden });
        if on {
            let p = SIGHTS[m.0].at();
            t.translation = p + Vec3::Y * (10.0 + 0.7 * (now * 1.3 + m.0 as f32).sin());
            t.rotation = Quat::from_rotation_y(now * 0.8 + m.0 as f32);
            // De lejos se agranda, para verlo desde el aire.
            t.scale = Vec3::splat(1.0 + (near.sqrt() / 260.0).min(1.6));
        }
    }
    for (g, mut t) in &mut q.pointers {
        let goal = st.near[g.0].filter(|n| n.1 > 45.0 && st.end.is_none() && people.contains(&g.0));
        let Some((k, _)) = goal else {
            t.scale = Vec3::splat((t.scale.x - 4.0 * dt).max(1e-3));
            continue;
        };
        let from = at[g.0].translation + Vec3::Y * 3.1;
        let d = (SIGHTS[k].at() - from).normalize_or(Vec3::NEG_Z);
        let to = Quat::from_rotation_arc(Vec3::NEG_Z, d);
        // Tumbada hacia quien mira, para que se vea entera y no de canto.
        let right = Quat::from_rotation_y(st.tour.flyers[g.0].plane.yaw) * Vec3::NEG_X;
        let to = Quat::from_axis_angle(right, 0.9) * to;
        t.translation = from + d * 0.3;
        t.rotation = if t.scale.x < 0.1 { to } else { t.rotation.slerp(to, 1.0 - (-8.0 * dt).exp()) };
        t.scale = Vec3::splat(t.scale.x + (0.95 - t.scale.x) * (1.0 - (-6.0 * dt).exp()));
    }
}

fn cameras(st: &mut Stage, cams: &mut Cameras, people: &[usize], at: &[Transform], dt: f32) {
    if let Some(s) = st.end {
        let i = star(st);
        let p = &st.tour.flyers[i].plane;
        let lead = p.dir() * p.speed * 2.0 / (CHASE * 1.75);
        let a = p.yaw + 0.55 + s * 0.28;
        cams.main.speed = CHASE;
        cams.main.aim(at[i].translation + lead + Vec3::new(a.sin() * 9.5, 1.6 + 0.5 * s, a.cos() * 9.5), at[i].translation + lead + Vec3::Y * 0.9, 0.8);
        return;
    }
    let who: Vec<usize> = if people.is_empty() { vec![star(st)] } else { people.to_vec() };
    for i in who {
        let (eye, look, fov) = st.crafts[i].behind(&st.tour.flyers[i].plane, at[i].translation, dt);
        // Que el monte no tape la vista: la cámara nunca baja del suelo.
        let eye = eye.with_y(eye.y.max(crate::island::height(eye.x, eye.z).max(0.0) + 2.5));
        let rig = cams.rig(i);
        rig.speed = CHASE;
        rig.aim(eye, look, fov);
    }
}

fn board(court: &mut Court, st: &Stage, people: &[usize]) {
    let t = &st.tour;
    let n = court.n();
    let left = (TIME - t.clock).max(0.0).ceil() as u32;
    for i in 0..n {
        court.hud.scores[i] = t.flyers[i].count().to_string();
        court.hud.notes[i] = if t.flyers[i].count() == 1 { "rincón".into() } else { "rincones".into() };
    }
    court.hud.hint.clear();
    let watch = |court: &mut Court, i: usize| {
        let f = &t.flyers[i];
        let title = if st.end.is_some() { "¡A casa!".to_string() } else { f.last.filter(|l| t.clock - l.1 < 5.0).map_or("Explora la isla".into(), |l| SIGHTS[l.0].name.to_string()) };
        let text = st.told[i].1.clone();
        let text = if t.clock < st.told[i].2 { text } else { format!("Llevas {} de {}.", f.total(), SIGHTS.len()) };
        if st.end.is_some() {
            court.watch(i, title, text);
        } else {
            court.pad(i, title, text, true, Pad::new(Gesture::FlyPlane).grip("Acelerar").keys(vec![PadKey::new("Frenar").on(st.brake[i] > 0.0)]));
        }
    };
    for i in people.iter().copied() {
        watch(court, i);
    }
    if st.end.is_some() {
        // Lo que falta, y cuándo buscarlo.
        if let [i] = people {
            let (now, later) = t.missing(*i);
            court.hud.hint = match (now, later) {
                (0, 0) => "¡Tienes los 80 rincones de Isla Brisa!".into(),
                (0, b) => format!("Te faltan {b}, y todos salen a otra hora del día."),
                (a, 0) => format!("Te faltan {a} rincones."),
                (a, b) => format!("Te faltan {a}, y otros {b} que solo salen a otra hora."),
            };
        }
        return;
    }
    let lead = [star(st)];
    let views = if people.is_empty() { &lead[..] } else { people };
    court.hud.follow(&["mapa", "tiempo", "cuaderno", "cerca", "hallazgo"], views);
    for i in views.iter().copied() {
        let own = (views.len() > 1).then_some(i);
        let f = &t.flyers[i];
        let near = st.near[i];
        let dots = (0..n).filter(|j| *j != i).chain([i]).map(|j| (j, t.flyers[j].plane.pos.xz()));
        // Solo los que faltan y están cerca: con los ochenta, el mapa no se entiende.
        let mut lost: Vec<usize> = (0..SIGHTS.len()).filter(|k| t.open(*k) && !f.seen[*k]).collect();
        lost.sort_by(|a, b| SIGHTS[*a].at().distance(f.plane.pos).total_cmp(&SIGHTS[*b].at().distance(f.plane.pos)));
        // Dos que se pisarían en el dibujo cuentan como uno: queda el más cercano.
        let mut shown: Vec<usize> = vec![];
        for k in lost {
            if shown.len() < MARKS && shown.iter().all(|o| SIGHTS[*o].at().xz().distance(SIGHTS[k].at().xz()) > APART) {
                shown.push(k);
            }
        }
        shown.sort_by_key(|k| (near.is_some_and(|n| n.0 == *k), *k));
        let marks = shown.into_iter().map(|k| (SIGHTS[k].at().xz(), near.is_some_and(|n| n.0 == k)));
        court.hud.pin("mapa", i, own, Corner::TopRight, Piece::Map(st.map.dots(dots).marks(marks)));
        court.hud.pin("cuaderno", i, own, Corner::TopLeft, Piece::Fact("Cuaderno".into(), format!("{} de {}", f.total(), SIGHTS.len())));
        court.hud.pin("tiempo", i, own, Corner::TopLeft, Piece::Fact("Tiempo".into(), format!("{}:{:02}", left / 60, left % 60)));
        let (name, story, until) = &st.told[i];
        if t.clock < *until {
            // En media pantalla, arriba taparía hacia dónde se vuela.
            court.hud.pin("hallazgo", i, own, if own.is_some() { Corner::Bottom } else { Corner::Top }, Piece::Banner(name.clone(), story.clone()));
            court.hud.drop_one("cerca", i);
            continue;
        }
        court.hud.drop_one("hallazgo", i);
        let line = if t.clock < 9.0 {
            if own.is_some() { "Sigue la flecha".into() } else { "Sigue la flecha y pasa cerca de los globos con interrogante.".into() }
        } else {
            match near {
                Some((k, _)) => format!("{} a {} m", if f.lacks(k) { "Rincón sin descubrir" } else { SIGHTS[k].name }, (SIGHTS[k].at().distance(f.plane.pos) / 20.0).round() as u32 * 20),
                None => "¡Los has visto todos! Date un paseo.".into(),
            }
        };
        court.hud.pin("cerca", i, own, Corner::Bottom, Piece::Hint(line));
    }
}

fn finish(court: &mut Court, st: &Stage) {
    let t = &st.tour;
    let marks: Vec<Option<f32>> = t.flyers.iter().map(|f| Some(f.count() as f32)).collect();
    for i in 0..court.n() {
        court.best(i, "all_sights", t.flyers[i].total() as f32);
        court.stat(i, "seconds", TIME);
    }
    let cpu: Vec<bool> = (0..court.n()).map(|i| court.bot(i)).collect();
    let mut reports = rank(&marks, false, |i| {
        let f = &t.flyers[i];
        let rest = if cpu[i] { String::new() } else { format!(", {} de 80 en el cuaderno", f.total()) };
        format!("{}{rest}", if f.count() == 1 { "1 rincón".into() } else { format!("{} rincones", f.count()) })
    });
    // Con los mismos rincones, gana quien llegó antes al último.
    let at = |i: usize| t.flyers[i].last.map_or(TIME, |l| l.1);
    untie(&mut reports, |i| -at(i), |i| format!("el último, a los {} s", at(i).round()));
    court.finish(reports);
}
