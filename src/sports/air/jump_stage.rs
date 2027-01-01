//! El salto en pantalla: avión, corro, aros, ropa al viento, paracaídas, diana y cámaras.

use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::flight::{MAP, turned};
use super::jump::{BANDS, Event, HOOP, HOOP_POINTS, Hand, Jump, Mode, OPEN, PAD, Rule, TOP, nerve};
use super::scene::target;
use super::tour_stage::shoreline;
use crate::audio::{Loop, Loops, Sfx, sfx, sfx_with};
use crate::avatar::anim::{joy, woe};
use crate::avatar::rig::{ELBOW, FOOT, KNEE, WRIST, smooth};
use crate::avatar::{Action, Anim, AvatarAnim, AvatarParts, Limb, Target};
use crate::catalog::Sport;
use crate::decor::*;
use crate::gear::{self, Piece as Gear, Ride};
use crate::geo::*;
use crate::island::Ground;
use crate::kit::Kit;
use crate::motion::{Act, Gesture};
use crate::network::{Haptic, Pad};
use crate::play::hud::{Corner, Map, Piece, small_map};
use crate::play::replay::{Recorded, Replay};
use crate::play::rush::{self, Rush};
use crate::play::views::{Cameras, Only, slot};
use crate::play::{Court, Match, crowd, decimal, fx, rank, untie};
use crate::progress::Progress;
use crate::props;
use crate::state::*;
use crate::sky::Mood;
use crate::textures::Tex;
use crate::ui::world::WorldLabel;

const FINALE: f32 = 4.6;
/// Lo que se espera a las CPU cuando la gente ya ha aterrizado.
const LINGER: f32 = 5.0;
/// Lo que se espera tras tocar tierra para repetirlo.
const TOUCH: f32 = 0.7;
/// Lo que dura el plano de la foto.
const POSE: f32 = 1.5;
/// Dibujos de la onda de la ropa.
const WAVE: usize = 8;
const PIECES: [&str; 5] = ["mapa", "altura", "viento", "aviso", "diana"];
const GOLD: Color = hex(0xffc93c);
const CORAL: Color = hex(0xff7a5c);
const TEAL: Color = hex(0x18b6b0);

/// Lo que se ve de uno.
struct Body {
    avatar: Entity,
    rush: Option<Entity>,
    open: f32,
    yaw: f32,
    /// Cabeceo y balanceo del cuerpo bajo la vela.
    swing: Vec2,
    names: Vec<Entity>,
}

/// Manga o pernera que ondea al viento: de quién es, su compás y los dibujos de la onda.
#[derive(Component)]
pub struct Flutter(usize, f32, Vec<Handle<Mesh>>);

/// Punto de donde sale una estela de aire: de quién.
#[derive(Component)]
pub struct Wisp(usize);

/// Flecha de una persona hacia lo que toca: el aro, el corro o la diana.
#[derive(Component)]
pub struct Guide(usize);

/// La vela de uno y su tamaño cuando está abierta.
#[derive(Component)]
pub struct Sail(usize, Option<f32>);

#[derive(Component)]
pub struct Hoop(usize);

#[derive(Component)]
pub struct Aircraft;

#[derive(Component)]
pub struct Bird;

#[derive(Resource)]
pub struct Stage {
    jump: Jump,
    bodies: Vec<Body>,
    map: Map,
    split: Vec<usize>,
    /// Segundos que le quedan al plano de la foto.
    pose: f32,
    home: f32,
    /// Ya se ha repetido el aterrizaje, y ya se graba a cada uno entero.
    replayed: bool,
    prepared: bool,
    end: Option<f32>,
    pull: Vec<bool>,
    /// La bruma de abajo.
    haze: f32,
}

#[cfg(test)]
impl Stage {
    /// Inclinación y botón de una persona de mentira.
    pub fn ghost(&self, i: usize) -> Option<(Vec2, bool)> {
        self.jump.who.get(i)?;
        let h = self.jump.pilot(i, 0.9);
        Some((h.lean, h.pull))
    }

    pub fn moment(&self) -> (f32, Option<f32>) {
        (self.jump.clock, self.end)
    }
}


/// Manga o pernera del mono, holgada, en el dibujo `k` de los que hacen la onda. Cuelga hacia −Y.
fn baggy(c: Color, long: f32, from: f32, to: f32, k: usize) -> Geo {
    let mut g = Geo::new();
    let turn = k as f32 / WAVE as f32 * std::f32::consts::TAU;
    let at = move |u: f32, v: f32| {
        let a = -u * std::f32::consts::TAU;
        // Pliegues que corren de la articulación al borde, cada vez más sueltos.
        let r = from + (to - from) * v.sqrt() + 0.19 * to * v * ((v * 8.0 - turn).sin() + 0.8 * (a * 3.0 + turn).sin());
        Vec3::new(a.cos() * r, -v * long, a.sin() * r)
    };
    let paint = move |v: f32| if v > 0.86 { Color::WHITE } else { c };
    g.tex(Tex::Cloth).surface(16, 9, true, at, move |p, _| paint(-p.y / long));
    g.surface(16, 9, true, move |u, v| at(1.0 - u, v) * Vec3::new(0.97, 1.0, 0.97), move |p, _| darken(paint(-p.y / long), 0.35));
    g
}

/// Cuelga algo de un hueso, en cuanto el cuerpo esté montado.
fn hang(kit: &mut Kit, e: Entity, avatar: Entity, bone: usize) {
    kit.commands.queue(move |world: &mut World| {
        let Some(j) = world.get::<AvatarParts>(avatar).map(|p| p.joints[bone]) else { return };
        if let Ok(mut e) = world.get_entity_mut(e) {
            e.insert(ChildOf(j));
        }
    });
}

/// Nombre de otro: más allá de su cabeza, visto desde donde mira la cámara en cada momento.
fn name_at(mode: Mode, ahead: Vec3) -> Vec3 {
    match mode {
        Mode::Fall => ahead * 1.35 + Vec3::Y * 0.4,
        Mode::Canopy => Vec3::Y * 6.3,
        _ => Vec3::Y * 2.05,
    }
}

fn hoop() -> Geo {
    let mut g = Geo::new();
    for k in 0..24 {
        let a = |j: usize| (k as f32 + j as f32 / 4.0) / 24.0 * std::f32::consts::TAU;
        let pts: Vec<Vec3> = (0..=4).map(|j| Vec3::new(a(j).cos() * HOOP, 0.0, a(j).sin() * HOOP)).collect();
        g.tex(Tex::Lamp).tube(&pts, 0.34, if k % 2 == 0 { GOLD } else { hex(0xfff5d8) });
    }
    g
}

pub fn setup(mut kit: Kit, session: Res<Session>, seats: Res<Seats>, game: Res<Match>, progress: Res<Progress>, ground: Res<Ground>, mood: Res<Mood>, mut cams: Cameras) {
    let root = fx::scene_root(&mut kit);
    let n = session.len();
    let people = session.people(&seats);
    let jump = Jump::new(n, Vec2::new(-60.0, -440.0), target(), rand::random());
    cams.split(&people);
    let views = if people.len() > 1 { people.len() } else { 0 };
    let toy = kit.mats.toy.clone();
    let mut kids = vec![];
    let mut bodies = vec![];
    for i in 0..jump.who.len() {
        let mut names = vec![];
        let (look, avatar) = if i < n {
            let points = if game.champion == Some(i) { crate::progress::skill::CHAMPION } else { progress.skill(&session.players[i].spec.id, Sport::Air) };
            let e = fx::player(&mut kit, &session, i, Transform::IDENTITY, Anim::Freefall);
            names = fx::name_for_others(&mut kit, e, i, &session, 2.05, &people, 90.0);
            (gear::Look::of(PLAYER_COLORS[i], points), e)
        } else {
            (gear::Look::plain([hex(0xf4efe4), hex(0xc9d6de)][i % 2]), kit.avatar_playing(&crate::booth::cast(i * 5 + 3), Transform::IDENTITY, Anim::Freefall, i as f32 * 0.9))
        };
        gear::wear(&mut kit, avatar, Gear::Backpack, look);
        gear::wear(&mut kit, avatar, Gear::JumpHelmet, look);
        let canopy = gear::wear(&mut kit, avatar, Gear::Canopy, look);
        kit.commands.entity(canopy).insert((Sail(i, None), Recorded));
        for (k, (bone, long, from, to)) in [(ELBOW, 0.21, 0.060, 0.092), (ELBOW + 1, 0.21, 0.060, 0.092), (KNEE, 0.29, 0.094, 0.128), (KNEE + 1, 0.29, 0.094, 0.128)].into_iter().enumerate() {
            let book: Vec<_> = (0..WAVE).map(|w| kit.cached_kind("mono al viento", (i * 2 + k / 2) * WAVE + w, || baggy(look.color, long, from, to, w))).collect();
            let e = kit.commands.spawn((Mesh3d(book[0].clone()), MeshMaterial3d(toy.clone()), Transform::from_xyz(0.0, -0.02, 0.0), Flutter(i, k as f32 * 2.3, book), NotShadowCaster)).id();
            hang(&mut kit, e, avatar, bone);
        }
        // Manos y pies rasgan el aire.
        for bone in [WRIST, WRIST + 1, FOOT, FOOT + 1].into_iter().filter(|_| i < n) {
            let tip = kit.commands.spawn((Transform::from_xyz(0.0, -0.08, 0.0), Visibility::default())).id();
            hang(&mut kit, tip, avatar, bone);
            let wisp = gear::trail(&mut kit, tip, Vec3::ZERO, gear::Look::plain(Color::WHITE));
            kit.commands.entity(wisp).insert(Wisp(i));
            kids.push(wisp);
        }
        let rush = people.contains(&i).then(|| rush::spawn(&mut kit, 3.0));
        if let Some(r) = rush { kit.commands.entity(r).insert(Only(i)); }
        kids.push(avatar);
        kids.extend(rush);
        bodies.push(Body { avatar, rush, open: 0.0, yaw: 0.0, swing: Vec2::ZERO, names });
    }
    for i in people.iter().copied() {
        let mesh = super::craft::arrow(&mut kit, PLAYER_COLORS[i], i);
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_scale(Vec3::splat(1e-3)), Guide(i), Only(i), NotShadowCaster)).id());
    }
    // El avión del club, con las puertas abiertas.
    let look = gear::Look::plain(CORAL);
    let plane = gear::spawn(&mut kit, Gear::Plane, look, Transform::default());
    let pilot = kit.avatar_playing(&crate::booth::cast(11), Transform::IDENTITY, Anim::Pilot, 0.0);
    gear::wear(&mut kit, pilot, Gear::JumpHelmet, look);
    kit.adopt(plane, &[pilot]);
    kit.commands.entity(plane).insert(Aircraft);
    kids.push(plane);
    for (k, p) in jump.hoops.iter().enumerate() {
        let mesh = kit.cached("aro del cielo", hoop);
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_translation(*p), Hoop(k), NotShadowCaster)).id());
    }
    // Nubes a los lados de la bajada: dan la medida de lo que se cae.
    for k in 0..16 {
        let h = 1720.0 - k as f32 * 78.0;
        let c = jump.center(h);
        let side = (if k % 2 == 0 { 1.0 } else { -1.0 }) * (34.0 + 60.0 * dice(k + 7));
        let p = c + jump.right() * side + jump.ahead * (50.0 * dice(k + 31) - 15.0);
        kids.push(kit.toy(props::cloud(k), Transform::from_xyz(p.x, h, p.y).with_scale(Vec3::splat(4.5 + 4.0 * dice(k + 60)))));
    }
    // Público a los lados de la diana.
    for s in [1.0f32, -1.0] {
        let p = jump.target + jump.right().extend(0.0).xzy() * s * (PAD + 7.0);
        let to = jump.target - p;
        let p = p.with_y(ground.height(p.x, p.z).max(0.3));
        kids.push(crowd::stand(&mut kit, Transform::from_translation(p).with_rotation(Quat::from_rotation_y(to.x.atan2(to.z))), 11.0, 3));
    }
    let mut g = Geo::new();
    g.append(&gull(), Transform::from_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)).with_scale(Vec3::splat(2.2)));
    // Va de incógnito: gafas de aviador y pañuelo.
    g.tex(Tex::Cloth).torus_oriented(Vec3::new(0.0, 0.12, 0.62), Quat::from_rotation_x(1.2), 0.17, 0.06, CORAL);
    kids.push(kit.commands.spawn((Mesh3d(kit.meshes.add(g.build())), MeshMaterial3d(toy.clone()), Transform::from_translation(jump.gull), Bird)).id());
    kit.adopt(root, &kids);
    let map = Map::new(&shoreline(), true);
    // El avión, de lado, con la isla allá abajo.
    let d = jump.door();
    let (a, r) = (jump.ahead.extend(0.0).xzy(), jump.right().extend(0.0).xzy());
    cams.main.cut_to(d + r * 9.0 + a * 7.0 + Vec3::Y * 3.5, d - Vec3::Y * 0.6, 0.85);
    for i in people.iter().filter(|_| views > 0) {
        cams.rig(*i).cut_to(d - a * 9.0 + Vec3::Y * 5.0, d - Vec3::Y * 2.0, 0.95);
    }
    kit.commands.insert_resource(Stage { jump, bodies, map, split: people, pose: 0.0, home: 0.0, replayed: false, prepared: false, end: None, pull: vec![false; n], haze: mood.want.fog.1 });
}

#[derive(SystemParam)]
pub struct Around<'w> {
    ground: Res<'w, Ground>,
    crowd: ResMut<'w, crowd::Mood>,
    gaze: ResMut<'w, crowd::Gaze>,
    loops: ResMut<'w, Loops>,
    mood: ResMut<'w, Mood>,
    time: Res<'w, Time>,
    replay: ResMut<'w, Replay>,
}

type Free = (Without<AvatarAnim>, Without<Ride>, Without<Sail>);

#[derive(SystemParam)]
pub struct Bits<'w, 's> {
    actors: Query<'w, 's, (&'static mut Transform, &'static mut AvatarAnim, &'static mut Visibility)>,
    sails: Query<'w, 's, (&'static mut Sail, &'static mut Transform, &'static mut Visibility), (Without<AvatarAnim>, Without<Ride>)>,
    aircraft: Query<'w, 's, (&'static mut Transform, &'static mut Ride), (With<Aircraft>, Without<AvatarAnim>)>,
    cloth: Query<'w, 's, (&'static Flutter, &'static mut Mesh3d)>,
    wisps: Query<'w, 's, (&'static Wisp, &'static mut gear::Trail)>,
    labels: Query<'w, 's, &'static mut WorldLabel>,
    guides: Query<'w, 's, (&'static Guide, &'static mut Transform), (Free, Without<Hoop>, Without<Bird>)>,
    hoops: Query<'w, 's, (&'static Hoop, &'static mut Transform), Free>,
    bird: Query<'w, 's, &'static mut Transform, (With<Bird>, Free, Without<Hoop>)>,
    rushes: Query<'w, 's, &'static mut Rush>,
    parts: Query<'w, 's, &'static AvatarParts>,
}

pub fn play(mut kit: Kit, mut court: Court, mut stage: ResMut<Stage>, mut cams: Cameras, mut w: Around, mut q: Bits) {
    let st = &mut *stage;
    let (dt, n) = (court.dt(), court.n());
    let people = court.people();
    if !std::mem::replace(&mut st.prepared, true) {
        for (e, parts) in st.bodies[..n].iter().filter_map(|b| Some((b.avatar, q.parts.get(b.avatar).ok()?))) {
            kit.commands.entity(e).insert(Recorded);
            parts.joints.iter().for_each(|j| { kit.commands.entity(*j).insert(Recorded); });
        }
    }
    if people != st.split && st.end.is_none() {
        cams.split(&people);
        PIECES.iter().for_each(|k| court.hud.drop(k));
        st.split = people.clone();
    }
    for (i, act) in court.moves() {
        if matches!(act, Act::Grab | Act::Key(0)) {
            st.pull[i] = true;
        }
    }
    let rules: Vec<Rule> = (0..n)
        .map(|i| {
            let hand = (!court.bot(i)).then(|| {
                let c = court.control(i);
                Hand { lean: c.lean, pull: st.pull[i] }
            });
            Rule { hand, skill: court.prowess(i), help: court.ease(i, 1.0, 0.6, 0.25) }
        })
        .collect();
    st.pull.fill(false);
    let ground = &*w.ground;
    let height = |x: f32, z: f32| ground.height(x, z);
    let mut events = st.jump.advance(dt, &rules, &height);
    let down = |j: &Jump, i: usize| matches!(j.who[i].mode, Mode::Down { .. });
    if !people.is_empty() && people.iter().all(|i| down(&st.jump, *i)) {
        st.home += dt;
        // La gente ya está abajo: a las CPU no se las espera más.
        if st.home > LINGER {
            while !st.jump.over() {
                events.extend(st.jump.advance(0.1, &rules, &height));
            }
        }
    }
    for (i, e) in events {
        if i < n && st.end.is_none() {
            react(&mut kit, &mut court, st, &mut cams, &mut w, &mut q, i, e);
        }
    }
    st.pose = (st.pose - dt).max(0.0);
    if st.jump.over() && st.end.is_none() && (0..n).all(|i| st.jump.who[i].t > 1.2) {
        st.end = Some(0.0);
        cams.join();
        cams.main.cut = true;
        PIECES.iter().for_each(|k| court.hud.drop(k));
        let win = star(st);
        fx::crown(&mut kit, st.bodies[win].avatar, win, &court.session, 2.05, &people);
        for i in 0..n {
            // Todos a la diana, con quien gana en el centro.
            let (x, z) = if i == win { (0.0, 0.0) } else { ((i as f32 - 1.5) * 1.7, -1.9) };
            let p = st.jump.target + st.jump.right().extend(0.0).xzy() * x + st.jump.ahead.extend(0.0).xzy() * z * -1.0;
            st.jump.who[i].pos = p;
            if let Ok((mut t, mut a, _)) = q.actors.get_mut(st.bodies[i].avatar) {
                *t = Transform::from_translation(p).with_rotation(Quat::from_rotation_y(heading_back(&st.jump)));
                a.play(if i == win { joy(i) } else { woe(i) });
            }
        }
        fx::hooray(&mut kit, st.jump.target + Vec3::Y * 2.0);
        for k in 0..3 {
            fx::firework(&mut kit, st.jump.target + st.jump.ahead.extend(0.0).xzy() * 26.0 + Vec3::new(-9.0 + 9.0 * k as f32, 15.0 + 2.0 * k as f32, 0.0), PLAYER_COLORS[(win + k) % 8], 1.8);
        }
        sfx(&mut kit.commands, Sfx::Cheer);
        w.crowd.cheer(1.0);
        w.gaze.wave();
    }
    draw(st, &court, &mut w, &mut q, dt);
    // Desde tan arriba, el aire tiene que estar más limpio para que se vea la isla.
    let clear = st.haze + (st.jump.level.max(0.0) * 0.08).round() * 60.0;
    if w.mood.want.fog.1 != clear {
        w.mood.want.fog.1 = clear;
    }
    w.gaze.0 = Some(st.jump.at(people.first().copied().unwrap_or(0)).0);
    cameras(st, &mut cams, &people);
    board(&mut court, st, &people);
    pads(&mut court, st);
    // La última persona ya ha tocado tierra: su llegada bajo la vela, otra vez y a pantalla entera.
    if st.end.is_none() && !st.replayed && st.home > TOUCH {
        st.replayed = true;
        let last = people.iter().copied().min_by(|a, b| st.jump.who[*a].t.total_cmp(&st.jump.who[*b].t));
        if let Some(i) = last.filter(|i| st.jump.who[*i].t < TOUCH + 0.3) {
            let (p, yaw) = st.jump.at(i);
            let ahead = Quat::from_rotation_y(yaw) * Vec3::Z;
            let eye = p + ahead * 7.5 + Quat::from_rotation_y(yaw) * Vec3::X * 4.0 + Vec3::Y * 1.3;
            w.replay.start(TOUCH + 1.9, 0.95, (eye, p - ahead * 3.0 + Vec3::Y * 3.2, 0.95), &mut cams.main);
        }
    }
    if let Some(s) = &mut st.end {
        *s += dt;
        if *s > FINALE {
            finish(&mut court, st);
        }
    }
}

/// Adónde le toca ir a uno: el aro siguiente, el corro de la foto o la diana.
fn goal(j: &Jump, i: usize) -> Option<Vec3> {
    let d = &j.who[i];
    match d.mode {
        Mode::Fall if j.notice().is_some() => (!d.joined).then(|| j.slot(i)),
        Mode::Fall => j.hoops.iter().copied().filter(|h| h.y < d.pos.y - 6.0).max_by(|a, b| a.y.total_cmp(&b.y)),
        Mode::Canopy => Some(j.target),
        _ => None,
    }
}

fn star(st: &Stage) -> usize {
    (0..st.jump.seats).max_by_key(|i| (st.jump.who[*i].score, usize::MAX - *i)).unwrap_or(0)
}

/// De cara a quien mira desde el lado del que se llega.
fn heading_back(j: &Jump) -> f32 {
    (-j.ahead.x).atan2(-j.ahead.y)
}

/// Aviso junto a uno: en caída libre, por delante de la cabeza; colgado, por encima.
fn say(kit: &mut Kit, st: &Stage, i: usize, text: &str, size: f32, c: Color, seconds: f32) {
    let at = if st.jump.who[i].mode == Mode::Fall { st.jump.ahead.extend(0.0).xzy() * 2.3 + Vec3::Y * 0.4 } else { Vec3::Y * 3.1 };
    fx::pop_beside(kit, st.bodies[i].avatar, slot(&st.split, i), at, text, size, c, seconds);
}

#[allow(clippy::too_many_arguments)]
fn react(kit: &mut Kit, court: &mut Court, st: &mut Stage, cams: &mut Cameras, w: &mut Around, q: &mut Bits, i: usize, e: Event) {
    let human = !court.bot(i);
    let pos = st.jump.at(i).0;
    match e {
        Event::Leap if human => {
            sfx_with(&mut kit.commands, Sfx::Whoosh, 1.0, 0.7);
            say(kit, st, i, "¡Salta!", 44.0, GOLD, 1.0);
        }
        Event::Hoop(k) => {
            fx::burst(kit, st.jump.hoops[k], GOLD, if cams.on() { 8 } else { 16 }, 0.4, 14.0);
            if human {
                sfx(&mut kit.commands, Sfx::Gate);
                say(kit, st, i, &format!("¡Aro! +{HOOP_POINTS}"), 38.0, GOLD, 1.0);
                court.buzz(i, Haptic::Good);
            }
        }
        Event::Photo { group, points, .. } => {
            if i == 0 || human && st.pose == 0.0 {
                sfx(&mut kit.commands, Sfx::Tick);
                let c = st.jump.center(st.jump.level);
                fx::ring(kit, Vec3::new(c.x, st.jump.level, c.y), Vec3::Y, Color::WHITE, 5.0);
            }
            if !human {
                return;
            }
            if group > 0 {
                st.pose = POSE;
                sfx_with(&mut kit.commands, Sfx::Good, 0.9, 1.0);
                say(kit, st, i, &format!("¡Foto de {group}! +{points}"), 40.0, GOLD, POSE);
                court.buzz(i, Haptic::Good);
            } else {
                sfx_with(&mut kit.commands, Sfx::Bad, 0.5, 1.0);
                say(kit, st, i, "Fuera de la foto", 28.0, CORAL, 1.2);
            }
        }
        Event::Open { points } => {
            let k = if human { 1.0 } else { 0.15 };
            sfx_with(&mut kit.commands, Sfx::Canopy, k, 1.0);
            if let Ok((_, mut a, _)) = q.actors.get_mut(st.bodies[i].avatar) {
                a.play(Anim::Canopy);
            }
            if human {
                cams.rig(i).shake += 0.35;
                court.buzz(i, Haptic::Hit);
                let text = if points > 0 { format!("¡Abierto! +{points}") } else { "¡Se abre solo!".into() };
                say(kit, st, i, &text, 38.0, TEAL, 1.4);
            }
        }
        Event::Flare => {
            if let Ok((_, mut a, _)) = q.actors.get_mut(st.bodies[i].avatar) {
                a.act(Action::Flare);
            }
        }
        Event::Land { far, points, soft, wet } => {
            if wet { fx::splash(kit, pos) } else { fx::dust(kit, pos, hex(0xf1dfb4), 1.2) }
            if let Ok((_, mut a, _)) = q.actors.get_mut(st.bodies[i].avatar) {
                a.play(if wet { Anim::Float } else if soft || far < 6.0 { joy(i) } else { Anim::Kneel });
            }
            if human {
                sfx(&mut kit.commands, if wet { Sfx::Splash } else if points >= 30 { Sfx::Fanfare } else { Sfx::Bonk });
                court.buzz(i, Haptic::Hit);
                let text = if wet { "¡Al agua!".to_string() } else if far <= BANDS[0].0 { format!("¡En el centro! +{points}") } else if points > 0 { format!("A {} m: +{points}", decimal(far, 1)) } else { format!("A {} m de la diana", far.round() as u32) };
                say(kit, st, i, &text, 42.0, if points > 0 { GOLD } else { CORAL }, 2.4);
                if points >= 45 {
                    fx::hooray(kit, pos + Vec3::Y);
                }
            }
            w.crowd.cheer(if points >= 30 { 0.9 } else { 0.25 });
        }
        Event::Gull if human => {
            sfx(&mut kit.commands, Sfx::Badge);
            court.best(i, "gull", 1.0);
            fx::petals(kit, st.jump.gull, 18);
            fx::pop_text(kit, st.jump.gull + Vec3::Y * 2.0, "¡Hola, gaviota!", 40.0, GOLD, 2.4);
            court.buzz(i, Haptic::Good);
        }
        _ => {}
    }
}

fn draw(st: &mut Stage, court: &Court, w: &mut Around, q: &mut Bits, dt: f32) {
    let ease = |k: f32| 1.0 - (-k * dt).exp();
    let now = w.time.elapsed_secs_wrapped();
    let j = &st.jump;
    let finale = st.end.is_some();
    let joined: Vec<(usize, Vec3)> = (0..j.who.len()).filter(|i| j.who[*i].joined).map(|i| (i, j.at(i).0)).collect();
    for i in 0..j.who.len() {
        let d = &j.who[i];
        let b = &mut st.bodies[i];
        let (pos, yaw) = j.at(i);
        let human = i < court.n() && !court.bot(i);
        let v = d.vel.length();
        let want = if d.mode == Mode::Canopy { (d.t / 1.3).min(1.0) } else { 0.0 };
        b.open += (want - b.open) * ease(if want > b.open { 9.0 } else { 3.0 });
        if let Ok((mut t, mut a, mut seen)) = q.actors.get_mut(b.avatar) {
            seen.set_if_neq(if d.mode == Mode::Aboard { Visibility::Hidden } else { Visibility::Inherited });
            if !finale || i >= j.seats {
                b.yaw = yaw;
                let tilt = match d.mode {
                    // Se tumba hacia donde se desliza, con el temblor del aire.
                    Mode::Fall => Vec2::new(d.lean.x, d.lean.y) * 0.30 + Vec2::new((now * 23.0 + i as f32).sin(), (now * 19.0 + i as f32 * 2.0).sin()) * 0.012,
                    // Bajo la vela, el cuerpo sale despedido hacia fuera en los giros.
                    Mode::Canopy => Vec2::new(d.lean.x * 0.55, -d.lean.y * 0.18) * b.open,
                    _ => Vec2::ZERO,
                };
                b.swing += (tilt - b.swing) * ease(5.0);
                t.translation = pos - if matches!(d.mode, Mode::Down { wet: true, .. }) { Vec3::Y * 0.9 } else { Vec3::ZERO };
                t.rotation = turned(yaw, -b.swing.y, b.swing.x);
            }
            a.lean = if d.mode == Mode::Canopy { d.lean } else { d.lean * 0.8 + Vec2::new(0.05 * (now * 17.0 + i as f32).sin(), 0.05 * (now * 13.0).sin()) };
            // Cogidos de la mano: cada mano, a medio camino de la del vecino.
            let near = |s: f32| {
                let right = Quat::from_rotation_y(yaw) * Vec3::X * s;
                joined.iter().filter(|(k, _)| *k != i).map(|(_, p)| *p - pos).filter(|o| o.dot(right) > 0.2 && o.length() < 3.0).min_by(|a, b| a.length().total_cmp(&b.length()))
            };
            for (limb, s) in [(Limb::LeftHand, 1.0), (Limb::RightHand, -1.0)] {
                match d.joined.then(|| near(s)).flatten() {
                    Some(o) => a.reach(limb, Target::World(pos + o * 0.5 + (Quat::from_rotation_y(yaw) * Vec3::Z) * 0.28 + Vec3::Y * 0.12)),
                    None => a.release(limb),
                }
            }
        }
        if let Some(mut r) = b.rush.and_then(|e| q.rushes.get_mut(e).ok()) {
            let k = match d.mode { Mode::Fall => v / 34.0, Mode::Canopy => 0.25 * (v - 10.0) / 8.0, _ => 0.0 };
            r.set(pos, d.vel, v * 1.4, if human { k } else { 0.0 });
        }
        if human {
            let vol = match d.mode { Mode::Fall => 0.75 * (v / 36.0).min(1.2), Mode::Canopy => 0.18 + 0.012 * v, _ => 0.0 };
            w.loops.hum(Loop::Wind, i, vol, 0.6 + 0.018 * v);
        }
    }
    for (mut sail, mut t, mut seen) in &mut q.sails {
        let k = st.bodies[sail.0].open;
        // La talla de quien la lleva puesta llega un poco después de crearla.
        let size = *sail.1.get_or_insert(t.scale.x);
        seen.set_if_neq(if k > 0.02 { Visibility::Inherited } else { Visibility::Hidden });
        // Primero sube estirada; luego se llena de aire de golpe.
        let wide = smooth(0.35, 1.0, k).max(0.05) * (1.0 + 0.10 * (k * 9.4).sin() * (1.0 - k));
        t.scale = Vec3::new(wide, smooth(0.0, 0.5, k).max(0.03), wide.max(0.12)) * size;
        t.translation.y = 1.2 * (1.0 - smooth(0.0, 0.5, k));
    }
    for (f, mut mesh) in &mut q.cloth {
        let beat = match j.who[f.0].mode { Mode::Fall => 34.0, Mode::Canopy => 13.0, _ => 1.5 };
        let next = &f.2[(now * beat + f.1) as usize % WAVE];
        if mesh.0 != *next {
            mesh.0 = next.clone();
        }
    }
    for (w, mut trail) in &mut q.wisps {
        // Cortas y anchas: aire, y no cuerdas.
        (trail.on, trail.life, trail.thick) = (j.who[w.0].mode == Mode::Fall, 0.045, 0.034);
    }
    for (i, b) in st.bodies.iter().enumerate() {
        let at = if finale { Vec3::Y * 2.05 } else { name_at(j.who[i].mode, j.ahead.extend(0.0).xzy()) };
        for e in &b.names {
            if let Ok(mut l) = q.labels.get_mut(*e) && l.at != at { l.at = at }
        }
    }
    for (g, mut t) in &mut q.guides {
        let (pos, yaw) = j.at(g.0);
        let goal = goal(j, g.0).filter(|_| !finale).map(|to| (to - pos).with_y(0.0));
        let falling = j.who[g.0].mode == Mode::Fall;
        // Encima de lo que toca, o ya encarado, no hace falta.
        let face = Quat::from_rotation_y(yaw) * Vec3::Z;
        let goal = goal.filter(|to| if falling { to.length() > 2.2 } else { to.length() > 25.0 && to.angle_between(face) > 0.25 });
        let size = if goal.is_some() { 1.5 } else { 1e-3 };
        t.scale = Vec3::splat((t.scale.x + (size - t.scale.x) * ease(8.0)).max(1e-3));
        let Some(to) = goal else { t.translation = pos; continue };
        let way = to.normalize_or(face);
        t.translation = pos + way * 2.3 + Vec3::Y * if falling { 0.7 } else { -0.2 };
        t.rotation = Quat::from_rotation_y((-way.x).atan2(-way.z));
    }
    for (mut t, mut ride) in &mut q.aircraft {
        let p = j.door();
        *t = Transform::from_translation(p + Vec3::Y * (0.4 + 1.5 * (j.clock - 3.5).clamp(0.0, 40.0))).with_rotation(turned(j.ahead.x.atan2(j.ahead.y), 0.0, 0.05 * (now * 0.9).sin())).with_scale(Vec3::splat(2.0));
        ride.power = 12.0;
    }
    for (h, mut t) in &mut q.hoops {
        // Se quedan arriba, y laten.
        t.rotation = Quat::from_rotation_y(now * 0.6 + h.0 as f32);
        t.scale = Vec3::splat(1.0 + 0.03 * (now * 4.0 + h.0 as f32).sin());
    }
    for mut t in &mut q.bird {
        let to = j.gull;
        let d = to - t.translation;
        if d.length() > 0.01 {
            t.rotation = Quat::from_rotation_y(d.x.atan2(d.z)) * Quat::from_rotation_z(0.3 + 0.08 * (now * 3.0).sin());
        }
        t.translation = to;
    }
}

fn cameras(st: &Stage, cams: &mut Cameras, people: &[usize]) {
    let j = &st.jump;
    let (ahead, right) = (j.ahead.extend(0.0).xzy(), j.right().extend(0.0).xzy());
    if let Some(s) = st.end {
        let a = -0.35 + 0.16 * s;
        cams.main.speed = 4.0;
        cams.main.aim(j.target - ahead * (6.2 * a.cos()) + right * (6.2 * a.sin()) + Vec3::Y * (1.9 + 0.2 * s), j.target + Vec3::Y * 1.05, 0.72);
        return;
    }
    let mut who: Vec<(usize, bool)> = people.iter().map(|i| (*i, false)).collect();
    if people.is_empty() || people.len() == 3 {
        who.push((star(st), true));
    }
    for (i, tv) in who {
        let d = &j.who[i];
        let (pos, yaw) = j.at(i);
        const SPEED: f32 = 8.0;
        let lead = d.vel * 2.0 / (SPEED * 1.75);
        let p = pos + lead;
        let dir = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        let (eye, look, fov) = match d.mode {
            Mode::Aboard => (pos - ahead * 10.0 + right * 5.0 + Vec3::Y * 3.5, pos - Vec3::Y * 1.0, 0.9),
            // La foto: el corro entero y la isla debajo.
            Mode::Fall if st.pose > 0.0 && d.group > 0 => {
                let c = j.center(j.level);
                let c = Vec3::new(c.x, j.level, c.y) + Vec3::NEG_Y * 34.0 * 2.0 / (SPEED * 1.75);
                (c - ahead * 2.6 + right * 0.8 + Vec3::Y * 9.8, c + ahead * 0.3, 0.86)
            }
            // Casi a plomo: lo que hay debajo se ve debajo, y la flecha y el aro coinciden.
            Mode::Fall => (p - ahead * 1.7 + Vec3::Y * 8.2, p + ahead * 0.35, 1.0),
            Mode::Canopy => {
                let near = ((40.0 - (pos.y - j.target.y)) / 40.0).clamp(0.0, 1.0);
                // Con la diana delante, se mira más hacia abajo para no perderla de vista.
                let to = j.target - pos;
                let steep = (-to.y).atan2(to.xz().length()).clamp(0.35, 0.72) * (0.6 + 0.4 * to.xz().normalize_or_zero().dot(dir.xz()).clamp(0.0, 1.0));
                let down = dir * steep.cos() - Vec3::Y * steep.sin();
                (p - down * (8.6 - 1.6 * near) + Vec3::Y * (2.6 - 0.6 * near), p + down * 5.0 + Vec3::Y * (0.4 + 0.8 * near), 1.0)
            }
            Mode::Down { .. } => {
                let a = yaw + 0.6 + d.t * 0.2;
                (pos + Vec3::new(a.sin() * 5.2, 2.2, a.cos() * 5.2), pos + Vec3::Y * 1.0, 0.75)
            }
        };
        let rig = if tv { &mut *cams.main } else { cams.rig(i) };
        rig.speed = if matches!(d.mode, Mode::Down { .. }) { 3.0 } else { SPEED };
        rig.aim(eye, look, fov);
    }
}

fn board(court: &mut Court, st: &Stage, people: &[usize]) {
    let j = &st.jump;
    let n = court.n();
    for i in 0..n {
        let d = &j.who[i];
        court.hud.scores[i] = d.score.to_string();
        court.hud.notes[i] = match d.mode {
            Mode::Aboard => String::new(),
            Mode::Down { far, wet } => if wet { "Al agua".into() } else { format!("A {} m", decimal(far, 1)) },
            _ => format!("{} m", (d.pos.y / 10.0).round() as u32 * 10),
        };
    }
    court.hud.hint.clear();
    if st.end.is_some() {
        return;
    }
    let lead = [star(st)];
    let views = if people.is_empty() { &lead[..] } else { people };
    court.hud.follow(&PIECES, views);
    let many = views.len();
    // Si la cámara cambia de paracaidista, lo del anterior se va con él.
    if people.is_empty() {
        PIECES.iter().for_each(|k| court.hud.drop(k));
    }
    for (k, i) in views.iter().copied().enumerate() {
        let own = (views.len() > 1).then_some(i);
        let d = &j.who[i];
        let dots = (0..n).filter(|k| *k != i).chain([i]).map(|k| (k, j.who[k].pos.xz().clamp_length_max(MAP.1)));
        let map = Piece::Map(st.map.dots(dots).marks([(j.target.xz(), true)]));
        if many > 2 { court.hud.put("mapa", i, small_map(many, k), map) } else { court.hud.pin("mapa", i, own, Corner::TopRight, map) }
        let up = (d.pos.y - j.target.y).max(0.0);
        // Con tres o cuatro vistas, la altura va solo en la tarjeta.
        if many < 3 {
            court.hud.pin("altura", i, own, Corner::TopLeft, Piece::Fact("Altura".into(), format!("{} m", if up > 60.0 { (up / 10.0).round() as u32 * 10 } else { up.round() as u32 })));
        }
        let line = match d.mode {
            Mode::Aboard => "¡Preparados para saltar!".to_string(),
            Mode::Fall => match j.notice() {
                Some(t) if d.joined => format!("Foto en {}… ¡sonríe!", t.ceil().max(1.0) as u32),
                Some(t) => format!("Foto en {}: ¡únete al corro!", t.ceil().max(1.0) as u32),
                None if d.pos.y < OPEN => format!("Abre cuando quieras: +{} puntos", nerve(d.pos.y)),
                None if j.clock < 12.0 => "Inclínate: sigue la flecha hasta los aros.".into(),
                None => String::new(),
            },
            Mode::Canopy => {
                let far = d.pos.xz().distance(j.target.xz());
                court.hud.pin("diana", i, own, Corner::TopLeft, Piece::Fact("Diana".into(), format!("{} m", far.round() as u32)));
                if up < 14.0 { "¡Frena ahora para posarte!".into() } else if d.t < 5.0 { "Gira hacia la diana. Frena para caer recto.".into() } else { String::new() }
            }
            Mode::Down { .. } => String::new(),
        };
        let silent = line.is_empty();
        court.hud.pin("aviso", i, own, Corner::Bottom, Piece::Hint(line));
        if silent {
            court.hud.drop_one("aviso", i);
        }
        // Los aros dejan su sitio a la distancia a la diana.
        if d.mode == Mode::Fall {
            court.hud.pin("diana", i, own, Corner::TopLeft, Piece::Fact("Aros".into(), format!("{} de {}", d.hoops.len(), j.hoops.len())));
        }
        if d.mode == Mode::Canopy {
            let speed = j.wind.length();
            // Respecto a hacia dónde mira la cámara.
            let ahead = Vec2::new(d.yaw.sin(), d.yaw.cos());
            let angle = Vec2::new(j.wind.dot(ahead), j.wind.dot(Vec2::new(-ahead.y, ahead.x)));
            court.hud.pin("viento", i, own, Corner::TopLeft, Piece::Wind { angle: (angle.y.atan2(angle.x) * 10.0).round() / 10.0, speed: (speed * 10.0).round() / 10.0 });
        }
    }
}

fn pads(court: &mut Court, st: &Stage) {
    let j = &st.jump;
    for i in 0..court.n() {
        if court.bot(i) {
            continue;
        }
        let d = &j.who[i];
        let pad = Pad::new(Gesture::FlyBody);
        match d.mode {
            _ if st.end.is_some() => court.watch(i, "¡En tierra!", format!("Tienes {} puntos.", d.score)),
            Mode::Down { far, .. } => court.watch(i, "¡En tierra!", format!("A {} m del centro. Espera a los demás.", decimal(far, 1))),
            Mode::Aboard => court.pad(i, "Prepárate", court.say(i, "Pon el móvil plano: es tu cuerpo.", "La palanca mueve tu cuerpo."), true, pad),
            Mode::Fall if d.pos.y < OPEN => court.pad(i, "¡Abre!", "Cuanto más aguantes, más puntos.", true, pad.grip("Abrir")),
            Mode::Fall if j.notice().is_some() => court.pad(i, if d.joined { "¡Sonríe!" } else { "¡Al corro!" }, "Júntate a los demás para la foto.", true, pad),
            Mode::Fall => court.pad(i, "En caída libre", court.say(i, "Inclina hacia los aros dorados.", "Lleva la palanca hacia los aros dorados."), true, pad),
            Mode::Canopy => court.pad(i, "Hacia la diana", if d.pos.y - j.target.y < 14.0 { "¡Frena ahora!" } else { "Gira a los lados. Frena justo al tocar." }, true, pad.grip("Frenar")),
        }
    }
}

fn finish(court: &mut Court, st: &Stage) {
    let j = &st.jump;
    for i in 0..court.n() {
        let d = &j.who[i];
        let far = if let Mode::Down { far, .. } = d.mode { far } else { 999.0 };
        court.stat(i, "bullseye", f32::from(far <= BANDS[0].0));
        court.best(i, "group", d.group as f32);
        court.stat(i, "metres", TOP);
    }
    let marks: Vec<Option<f32>> = j.who[..j.seats].iter().map(|d| Some(d.score as f32)).collect();
    let mut reports = rank(&marks, false, |i| {
        let d = &j.who[i];
        let hoops = match d.hoops.len() { 1 => "1 aro".to_string(), k => format!("{k} aros") };
        match d.mode {
            Mode::Down { wet: true, .. } => format!("{hoops} y un chapuzón"),
            Mode::Down { far, .. } => format!("{hoops}, a {} m del centro", decimal(far, 1)),
            _ => hoops,
        }
    });
    // Con los mismos puntos, gana quien cayó más cerca del centro.
    let far = |i: usize| if let Mode::Down { far, wet: false, .. } = j.who[i].mode { far } else { 999.0 };
    untie(&mut reports, |i| -far(i), |_| "desempata el aterrizaje".into());
    court.finish(reports);
}
