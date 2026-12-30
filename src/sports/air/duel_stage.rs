//! El combate de globos en pantalla: ristras, dardos, premios, flechas hacia los rivales y cámaras.

use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::craft::{self, CHASE, Craft};
use super::duel::{BIG, Duel, Event, Hand, PRIZES, RUSH, Rule, SMALL, STRING, TIME, ZONE};
use super::flight::{Sky, Stick, held};
use super::scene::posts;
use crate::audio::{Loops, Sfx, sfx, sfx_with};
use crate::avatar::{AvatarAnim, Limb, Target};
use crate::decor::{self, CREAM};
use crate::gear::{self, Ride};
use crate::geo::*;
use crate::island::Ground;
use crate::kit::Kit;
use crate::motion::{Act, Gesture};
use crate::network::{Haptic, Pad, PadKey};
use crate::play::hud::{Corner, Gauge, Map, Piece, over_card, small_map};
use crate::play::rush::Rush;
use crate::play::views::{Cameras, Only, slot};
use crate::play::{Court, Match, crowd, fx, rank};
use crate::progress::Progress;
use crate::state::*;
use crate::textures::Tex;

const FINALE: f32 = 4.6;
const GOLD: Color = hex(0xffc93c);
const CORAL: Color = hex(0xff7a5c);
/// Dardos que se pueden ver a la vez.
const DARTS: usize = 28;

/// Globo `k` de la ristra de uno. Cada persona tiene además el suyo de cristal, que lo releva cuando
/// le tapa la vista.
#[derive(Component)]
pub struct Tied(usize, usize, bool);

/// Su cordel, que se esconde con él.
#[derive(Component)]
pub struct Line(usize, usize);

/// Dardo, por su número en la lista.
#[derive(Component)]
pub struct Bolt(usize);

#[derive(Component)]
pub struct Prize(usize);

/// Flecha de una persona hacia un rival, y mira por delante del morro.
#[derive(Component)]
pub enum Sign {
    Foe(usize, usize),
    Sight(usize),
}

#[derive(Resource)]
pub struct Stage {
    duel: Duel,
    crafts: Vec<Craft>,
    map: Map,
    split: Vec<usize>,
    burst: Vec<bool>,
    end: Option<f32>,
    rushed: bool,
    /// Globos que ahora son de cristal.
    glass: Vec<[bool; STRING]>,
}

#[cfg(test)]
impl Stage {
    /// Inclinación y botón de una persona de mentira: persigue al que tenga más a mano.
    pub fn ghost(&self, i: usize) -> Option<(Vec2, bool)> {
        let me = &self.duel.who.get(i)?.plane;
        let f = self.duel.who.iter().enumerate().filter(|(j, f)| *j != i && f.left() > 0).map(|x| x.1).min_by(|a, b| a.plane.pos.distance(me.pos).total_cmp(&b.plane.pos.distance(me.pos)))?;
        let to = f.tail() + f.plane.dir() * f.plane.speed * f.tail().distance(me.pos) / 90.0;
        let s = super::flight::fly_to(me, to, 1.8);
        Some((Vec2::new(s.turn, s.climb), (to - me.pos).angle_between(me.dir()) < 0.2))
    }

    pub fn moment(&self) -> (f32, Option<f32>) {
        (self.duel.clock, self.end)
    }
}

fn dart(c: Color) -> Geo {
    let mut g = Geo::new();
    // Ventosa blanda, palo y plumas, con la punta hacia +Z.
    g.tex(Tex::Lamp).capsule(Vec3::Z * -0.55, Vec3::Z * 0.45, 0.075, 0.075, lighten(c, 0.2));
    g.tex(Tex::Plain).ellipsoid(Vec3::Z * 0.58, Vec3::new(0.19, 0.19, 0.12), CORAL);
    for k in 0..3 {
        let q = Quat::from_rotation_z(k as f32 * 2.094);
        g.tex(Tex::Cloth).block_q(q * Vec3::Y * 0.15 - Vec3::Z * 0.48, q, Vec3::new(0.02, 0.14, 0.16), Color::WHITE);
    }
    g
}

fn golden() -> Geo {
    let mut g = Geo::new();
    g.append(&decor::balloon(GOLD), Transform::from_xyz(0.0, -BIG, 0.0).with_scale(Vec3::splat(BIG)));
    for s in [1.0f32, -1.0] {
        let at = Transform::from_xyz(0.0, 0.25, 1.52 * s).with_rotation(Quat::from_rotation_y(if s > 0.0 { 0.0 } else { std::f32::consts::PI }));
        g.append(&decor::star(0.75, hex(0xfff3c4)), at);
    }
    g
}

fn sight(c: Color) -> Geo {
    let mut g = Geo::new();
    let q = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    g.tex(Tex::Lamp).torus_oriented(Vec3::ZERO, q, 1.5, 0.07, lighten(c, 0.25));
    for k in 0..4 {
        let d = Quat::from_rotation_z(k as f32 * std::f32::consts::FRAC_PI_2) * Vec3::X;
        g.capsule(d * 1.25, d * 1.95, 0.07, 0.07, lighten(c, 0.25));
    }
    g
}

pub fn setup(mut kit: Kit, session: Res<Session>, seats: Res<Seats>, game: Res<Match>, progress: Res<Progress>, mut cams: Cameras) {
    let root = fx::scene_root(&mut kit);
    let n = session.len();
    let people: Vec<usize> = (0..n).filter(|i| !session.automatic(&seats, *i)).collect();
    let duel = Duel::new(n, rand::random());
    cams.split(&people);
    let views = if people.len() > 1 { people.len() } else { 0 };
    let toy = kit.mats.toy.clone();
    let mut kids = vec![];
    let mut crafts = vec![];
    for i in 0..n {
        let c = craft::spawn(&mut kit, &session, &game, &progress, i, &duel.who[i].plane, &people);
        kids.extend(c.parts());
        for k in 0..STRING {
            let mesh = kit.cached_kind("globo de la ristra", i, || { let mut g = Geo::new(); g.append(&decor::balloon(lighten(PLAYER_COLORS[i], 0.12)), Transform::from_xyz(0.0, -SMALL, 0.0).with_scale(Vec3::splat(SMALL))); g });
            let at = Transform::from_translation(duel.who[i].balls[k].pos);
            if people.contains(&i) {
                let glass = kit.material("globo de cristal", Color::srgba(1.0, 1.0, 1.0, 0.22), |c| StandardMaterial { base_color: c, perceptual_roughness: 1.0, reflectance: 0.05, alpha_mode: AlphaMode::Blend, ..default() });
                kids.push(kit.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(glass), at, Visibility::Hidden, Tied(i, k, true), NotShadowCaster)).id());
            }
            let e = kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), at, Tied(i, k, false))).id();
            // El cordel cuelga de la cola.
            let cord = gear::cord(&mut kit, (c.plane, Vec3::new(0.0, 0.75, -2.5)), (e, Vec3::Y * -SMALL), 0.12, CREAM);
            kit.commands.entity(cord).insert(Line(i, k));
            kids.extend([e, cord]);
        }
        crafts.push(c);
    }
    for k in 0..DARTS {
        let mesh = kit.cached("dardo blando", || dart(hex(0xfff2d0)));
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::default(), Visibility::Hidden, Bolt(k), NotShadowCaster)).id());
    }
    for k in 0..PRIZES {
        let mesh = kit.cached("globo dorado", golden);
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_scale(Vec3::splat(1e-3)), Prize(k))).id());
    }
    for i in people.iter().copied() {
        for j in (0..n).filter(|j| *j != i) {
            let mesh = craft::arrow(&mut kit, PLAYER_COLORS[j], j);
            kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_scale(Vec3::splat(1e-3)), Sign::Foe(i, j), Only(i), NotShadowCaster)).id());
        }
        let mesh = kit.cached_kind("mira de avioneta", i, || sight(PLAYER_COLORS[i]));
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::default(), Sign::Sight(i), Only(i), NotShadowCaster)).id());
    }
    // Boyas de aire que marcan la zona de vuelo.
    for k in 0..14 {
        let a = k as f32 / 14.0 * std::f32::consts::TAU;
        let mesh = kit.cached_kind("globo de zona", k % 2, || { let mut g = Geo::new(); g.append(&decor::balloon(if k % 2 == 0 { CORAL } else { Color::WHITE }), Transform::from_scale(Vec3::splat(2.6))); g.tex(Tex::Plain).capsule(Vec3::ZERO, Vec3::Y * -26.0, 0.05, 0.05, CREAM); g });
        let p = Vec3::new(ZONE.0.x + a.cos() * (ZONE.1 + 24.0), 34.0 + 5.0 * (k as f32 * 2.1).sin(), ZONE.0.y + a.sin() * (ZONE.1 + 24.0));
        kids.push(kit.commands.spawn((Mesh3d(mesh), MeshMaterial3d(toy.clone()), Transform::from_translation(p), NotShadowCaster)).id());
    }
    kit.adopt(root, &kids);
    let me = people.first().copied().unwrap_or(0);
    let p = duel.who[me].plane;
    cams.main.cut_to(p.pos + p.dir() * 11.0 + Vec3::new(4.0, 2.2, 0.0), p.pos + Vec3::Y * 0.8, 0.85);
    for i in people.iter().filter(|_| views > 0) {
        let p = &duel.who[*i].plane;
        cams.rig(*i).cut_to(p.pos - p.dir() * 9.0 + Vec3::Y * 3.0, p.pos + p.dir() * 14.0, 0.95);
    }
    // El mapa, solo de la zona: el corro de boyas.
    let ring: Vec<Vec2> = (0..=48).map(|k| ZONE.0 + Vec2::from_angle(k as f32 / 48.0 * std::f32::consts::TAU) * (ZONE.1 + 24.0)).collect();
    kit.commands.insert_resource(Stage { duel, crafts, map: Map::new(&ring, true), split: people, burst: vec![false; n], end: None, rushed: false, glass: vec![[false; STRING]; n] });
}

#[derive(SystemParam)]
pub struct Around<'w> {
    ground: Res<'w, Ground>,
    crowd: ResMut<'w, crowd::Mood>,
    loops: ResMut<'w, Loops>,
    time: Res<'w, Time>,
}

type Free = (Without<Ride>, Without<AvatarAnim>);
type NoGlobe = (Without<Tied>, Without<Bolt>);

#[derive(SystemParam)]
pub struct Bits<'w, 's> {
    rides: Query<'w, 's, (&'static mut Transform, &'static mut Ride), Without<AvatarAnim>>,
    actors: Query<'w, 's, &'static mut AvatarAnim>,
    rushes: Query<'w, 's, &'static mut Rush>,
    tied: Query<'w, 's, (&'static Tied, &'static mut Transform, &'static mut Visibility), Free>,
    lines: Query<'w, 's, (&'static Line, &'static mut Visibility), NoGlobe>,
    bolts: Query<'w, 's, (&'static Bolt, &'static mut Transform, &'static mut Visibility), (Free, Without<Tied>)>,
    prizes: Query<'w, 's, (&'static Prize, &'static mut Transform), (Free, Without<Tied>, Without<Bolt>)>,
    signs: Query<'w, 's, (&'static Sign, &'static mut Transform), (Free, Without<Tied>, Without<Bolt>, Without<Prize>)>,
}

pub fn play(mut kit: Kit, mut court: Court, mut stage: ResMut<Stage>, mut cams: Cameras, mut w: Around, mut q: Bits) {
    let st = &mut *stage;
    let (dt, n) = (court.dt(), court.n());
    let people = court.people();
    if people != st.split && st.end.is_none() {
        cams.split(&people);
        ["mapa", "turbo"].iter().for_each(|k| court.hud.drop(k));
        st.split = people.clone();
    }
    let mut fire = vec![false; n];
    for (i, act) in court.moves() {
        match act {
            Act::Key(0) => st.burst[i] = true,
            Act::Grab => fire[i] = true,
            _ => {}
        }
    }
    let over = st.end.is_some();
    let help = court.level().pick(1.0, 0.65, 0.35);
    let rules: Vec<Rule> = (0..n)
        .map(|i| {
            let hand = if over {
                Some(Hand { stick: Stick { climb: 0.2, ..default() }, ..default() })
            } else {
                (!court.bot(i)).then(|| {
                    let s = held(court.control(i));
                    Hand { stick: Stick { boost: false, ..s }, fire: fire[i] || s.boost, burst: st.burst[i] }
                })
            };
            Rule { hand, skill: court.prowess(i), help }
        })
        .collect();
    st.burst.fill(false);
    let events = {
        let ground = &*w.ground;
        let sky = Sky { height: &|x, z| ground.height(x, z), posts: posts(), bridge: true, zone: ZONE };
        st.duel.advance(dt, &rules, &sky)
    };
    if !over {
        for (i, e) in events {
            react(&mut kit, &mut court, st, &mut cams, &mut w, i, e);
        }
        if !st.rushed && st.duel.clock > TIME - RUSH {
            st.rushed = true;
            sfx(&mut kit.commands, Sfx::Whistle);
            fx::shout(&mut kit.commands, "¡Todo vale doble!", GOLD, 1.8);
        }
        if st.duel.clock > TIME {
            // Los globos que se conservan también cuentan.
            for f in &mut st.duel.who {
                f.score += f.left() as u32;
            }
            st.end = Some(0.0);
            cams.join();
            cams.main.cut = true;
            fx::crown(&mut kit, st.crafts[star(st)].plane, star(st), &court.session, 2.6, &people);
            ["mapa", "tiempo", "globos", "turbo"].iter().for_each(|k| court.hud.drop(k));
            sfx(&mut kit.commands, Sfx::Cheer);
            w.crowd.cheer(1.0);
            let p = st.duel.who[star(st)].plane;
            for k in 0..3 {
                fx::firework(&mut kit, p.pos + p.dir() * 90.0 + Vec3::new(-14.0 + 14.0 * k as f32, 12.0 + 4.0 * k as f32, 0.0), PLAYER_COLORS[(star(st) + k) % 8], 2.6);
            }
        }
    }
    let k = st.duel.between();
    let now = w.time.elapsed_secs_wrapped();
    let at: Vec<Transform> = st.duel.who.iter().map(|f| f.plane.pose(k)).collect();
    for i in 0..n {
        let f = &st.duel.who[i];
        st.crafts[i].draw(i, &f.plane, at[i], f.boost > 0.0, people.contains(&i), &mut q.rides, &mut q.actors, &mut q.rushes, &mut w.loops, dt);
    }
    see_through(st, &mut cams, &people, &at);
    draw(st, &people, &at, &mut q, now, dt);
    cameras(st, &mut cams, &people, &at, dt);
    board(&mut court, st, &people);
    pads(&mut court, st);
    if let Some(s) = st.end {
        if let Ok(mut a) = q.actors.get_mut(st.crafts[star(st)].avatar) {
            a.reach(Limb::LeftHand, Target::Local(Vec3::new(0.40 + 0.12 * (s * 9.0).sin(), 1.75, 0.10)));
        }
        st.end = Some(s + dt);
        if s > FINALE {
            finish(&mut court, st);
        }
    }
}

fn star(st: &Stage) -> usize {
    (0..st.crafts.len()).max_by_key(|i| (st.duel.who[*i].score, usize::MAX - *i)).unwrap_or(0)
}

fn react(kit: &mut Kit, court: &mut Court, st: &mut Stage, cams: &mut Cameras, w: &mut Around, i: usize, e: Event) {
    let human = !court.bot(i);
    let pos = st.duel.who[i].plane.pos;
    match e {
        Event::Shot => sfx_with(&mut kit.commands, Sfx::Whoosh, if human { 0.4 } else { 0.08 }, 1.8),
        Event::Pop { of, at, worth } => {
            let loud = if human || !court.bot(of) { 1.0 } else { 0.25 };
            sfx_with(&mut kit.commands, Sfx::Burst, loud, 1.0);
            fx::burst(kit, at, PLAYER_COLORS[of], if cams.on() { 8 } else { 14 }, 0.28, 6.0);
            fx::ring(kit, at, Vec3::Y, Color::WHITE, 1.3);
            if human {
                fx::pop_on(kit, st.crafts[i].plane, slot(&st.split, i), 3.6, &format!("+{worth}"), 44.0, GOLD, 1.0);
                court.buzz(i, Haptic::Good);
                w.crowd.cheer(0.3);
            }
            if !court.bot(of) {
                court.buzz(of, Haptic::Hit);
                cams.rig(of).shake += 0.12;
                fx::pop_on(kit, st.crafts[of].plane, slot(&st.split, of), 3.4, "¡Te han pinchado uno!", 26.0, CORAL, 0.9);
            }
        }
        Event::Gold { at, worth } => {
            fx::burst(kit, at, GOLD, 16, 0.4, 8.0);
            sfx_with(&mut kit.commands, Sfx::Burst, if human { 1.0 } else { 0.2 }, 0.7);
            if human {
                sfx(&mut kit.commands, Sfx::Good);
                fx::pop_on(kit, st.crafts[i].plane, slot(&st.split, i), 3.6, &format!("+{worth}"), 52.0, GOLD, 1.2);
                court.buzz(i, Haptic::Good);
            }
        }
        Event::Bare if human => {
            sfx_with(&mut kit.commands, Sfx::Aww, 0.8, 1.0);
            fx::pop_on(kit, st.crafts[i].plane, slot(&st.split, i), 3.4, "¡Sin globos!", 34.0, CORAL, 1.4);
        }
        Event::Fresh if human => {
            sfx_with(&mut kit.commands, Sfx::Good, 0.6, 0.9);
            fx::pop_on(kit, st.crafts[i].plane, slot(&st.split, i), 3.4, "¡Globos nuevos!", 30.0, hex(0x18b6b0), 1.2);
        }
        Event::Boost if human => sfx_with(&mut kit.commands, Sfx::Whoosh, 0.9, 0.7),
        Event::Bounce if human => {
            sfx_with(&mut kit.commands, Sfx::Bonk, 0.6, 0.9);
            cams.rig(i).shake += 0.3;
            court.buzz(i, Haptic::Hit);
            if pos.y < 6.0 { fx::splash(kit, pos.with_y(0.3)) } else { fx::dust(kit, pos - Vec3::Y * 1.5, hex(0xe6d9bd), 2.0) }
        }
        Event::Clash(j) => {
            fx::sparks(kit, (pos + st.duel.who[j].plane.pos) / 2.0 + Vec3::Y, Vec3::Y, GOLD, 0.8);
            for k in [i, j] {
                if !court.bot(k) {
                    sfx_with(&mut kit.commands, Sfx::Bonk, 0.8, 0.8);
                    cams.rig(k).shake += 0.4;
                    court.buzz(k, Haptic::Hit);
                }
            }
        }
        _ => {}
    }
}

/// Los globos de uno que se le ponen delante del avión o de la cámara se vuelven de cristal.
fn see_through(st: &mut Stage, cams: &mut Cameras, people: &[usize], at: &[Transform]) {
    for i in 0..st.glass.len() {
        let own = people.contains(&i) && st.end.is_none();
        let eye = if own { cams.rig(i).eye } else { Vec3::ZERO };
        let me = at[i].translation + Vec3::Y * 0.8;
        for k in 0..STRING {
            let to = st.duel.who[i].balls[k].pos - eye;
            // Con algo de margen para volver, y que no parpadee.
            let slack = if st.glass[i][k] { 1.25 } else { 1.0 };
            let big = SMALL / to.length().max(0.1);
            let ahead = to.length() < me.distance(eye) + SMALL && to.angle_between(me - eye) < big + 0.10 * slack;
            st.glass[i][k] = own && (ahead || to.length() < 8.0 * slack);
        }
    }
}

fn draw(st: &Stage, people: &[usize], at: &[Transform], q: &mut Bits, now: f32, dt: f32) {
    let d = &st.duel;
    for (t, mut to, mut seen) in &mut q.tied {
        let b = &d.who[t.0].balls[t.1];
        seen.set_if_neq(if b.up && st.glass[t.0][t.1] == t.2 { Visibility::Inherited } else { Visibility::Hidden });
        // La cuerda sale del nudo: el globo se tumba con el viento.
        let from = d.who[t.0].tail();
        let pull = (b.pos - from).normalize_or(Vec3::Y);
        to.translation = b.pos - d.who[t.0].plane.dir() * d.who[t.0].plane.speed * super::flight::STEP * (1.0 - d.between());
        to.rotation = Quat::from_rotation_arc(Vec3::Y, (pull + Vec3::Y * 0.8).normalize()) * Quat::from_rotation_y(now + t.1 as f32);
        let wobble = 0.05 * (now * 9.0 + t.1 as f32 * 1.7).sin();
        to.scale = Vec3::new(1.0 - wobble, 1.0 + wobble, 1.0 - wobble);
    }
    for (l, mut seen) in &mut q.lines {
        seen.set_if_neq(if d.who[l.0].balls[l.1].up { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (b, mut t, mut seen) in &mut q.bolts {
        match d.darts.get(b.0) {
            Some(x) => {
                seen.set_if_neq(Visibility::Inherited);
                t.translation = x.pos;
                t.rotation = Quat::from_rotation_arc(Vec3::Z, x.vel.normalize_or(Vec3::Z)) * Quat::from_rotation_z(now * 12.0);
                t.scale = Vec3::new(1.4, 1.4, 1.8);
            }
            None => { seen.set_if_neq(Visibility::Hidden); }
        }
    }
    for (p, mut t) in &mut q.prizes {
        let g = &d.golds[p.0];
        let k = if g.wait > 0.0 { 0.0 } else { 1.0 };
        t.translation = g.pos + Vec3::Y * 0.6 * (now * 1.5 + p.0 as f32).sin();
        t.rotation = Quat::from_rotation_y(now * 1.4);
        t.scale = Vec3::splat((t.scale.x + (k - t.scale.x) * (1.0 - (-if k > 0.0 { 5.0 } else { 40.0 } * dt).exp())).max(1e-3));
    }
    for (s, mut t) in &mut q.signs {
        let i = match s { Sign::Foe(i, _) | Sign::Sight(i) => *i };
        if st.end.is_some() || !people.contains(&i) {
            t.scale = Vec3::splat(1e-3);
            continue;
        }
        let me = &d.who[i].plane;
        match s {
            Sign::Foe(_, j) => {
                let from = at[i].translation + Vec3::Y * 1.0;
                let to = d.who[*j].plane.pos - from;
                let way = to.normalize_or(Vec3::NEG_Z);
                // En corona alrededor del avión; más grande cuanto más cerca está.
                // La que mira hacia atrás baja un poco, para no tapar la avioneta.
                t.translation = from + way * 4.3 - Vec3::Y * 3.2 * (-way.dot(me.dir())).max(0.0);
                // Tumbada hacia quien mira, para que se vea entera y no de canto.
                t.rotation = Quat::from_axis_angle(Quat::from_rotation_y(me.yaw) * Vec3::NEG_X, 0.7) * Quat::from_rotation_arc(Vec3::NEG_Z, way);
                t.scale = Vec3::splat(0.55 + 0.75 * (1.0 - to.length() / 180.0).clamp(0.0, 1.0));
            }
            Sign::Sight(_) => {
                t.translation = at[i].translation + Vec3::Y * 0.7 + me.dir() * 42.0;
                t.rotation = at[i].rotation;
                t.scale = Vec3::splat(1.0);
            }
        }
    }
}

fn cameras(st: &mut Stage, cams: &mut Cameras, people: &[usize], at: &[Transform], dt: f32) {
    let i = star(st);
    if let Some(s) = st.end {
        let p = &st.duel.who[i].plane;
        let lead = p.dir() * p.speed * 2.0 / (CHASE * 1.75);
        let a = p.yaw + 0.5 + s * 0.3;
        cams.main.speed = CHASE;
        cams.main.aim(at[i].translation + lead + Vec3::new(a.sin() * 9.5, 1.8 + 0.5 * s, a.cos() * 9.5), at[i].translation + lead + Vec3::Y * 0.9, 0.85);
        return;
    }
    let mut who: Vec<(usize, bool)> = people.iter().map(|i| (*i, false)).collect();
    if people.is_empty() || people.len() == 3 {
        who.push((i, true));
    }
    for (i, tv) in who {
        let (eye, look, fov) = st.crafts[i].behind(&st.duel.who[i].plane, at[i].translation, dt);
        // Un poco más atrás que en el sobrevuelo, para ver la ristra entera.
        let eye = eye - st.duel.who[i].plane.dir() * 4.5 + Vec3::Y * 1.0;
        let eye = eye.with_y(eye.y.max(crate::island::height(eye.x, eye.z).max(0.0) + 2.0));
        let rig = if tv { &mut *cams.main } else { cams.rig(i) };
        rig.speed = CHASE;
        rig.aim(eye, look, fov);
    }
}

fn board(court: &mut Court, st: &Stage, people: &[usize]) {
    let d = &st.duel;
    let n = court.n();
    for i in 0..n {
        let f = &d.who[i];
        court.hud.scores[i] = f.score.to_string();
        court.hud.notes[i] = match f.left() { 0 => "Sin globos".into(), 1 => "1 globo".into(), k => format!("{k} globos") };
    }
    court.hud.hint.clear();
    if st.end.is_some() {
        court.hud.clock.clear();
        court.hud.subtitle.clear();
        return;
    }
    let left = (TIME - d.clock).max(0.0).ceil() as u32;
    court.hud.clock = format!("{}:{:02}", left / 60, left % 60);
    court.hud.subtitle = if st.rushed { "Todo vale doble".into() } else { String::new() };
    let lead = [star(st)];
    let views = if people.is_empty() { &lead[..] } else { people };
    if people.is_empty() {
        ["mapa", "turbo"].iter().for_each(|k| court.hud.drop(k));
    }
    for (k, i) in views.iter().copied().enumerate() {
        let own = (views.len() > 1).then_some(i);
        let f = &d.who[i];
        let dots = (0..n).filter(|j| *j != i).chain([i]).map(|j| (j, d.who[j].plane.pos.xz()));
        let marks = d.golds.iter().filter(|g| g.wait <= 0.0).map(|g| (g.pos.xz(), true));
        let map = Piece::Map(st.map.dots(dots).marks(marks));
        if views.len() > 2 {
            // En la primera, algo más adentro: el rincón es del reloj.
            let r = small_map(views.len(), k);
            let dx = Vec2::X * if k == 0 { 86.0 } else { 0.0 };
            court.hud.put("mapa", i, Rect { min: r.min - dx, max: r.max - dx }, map);
        } else {
            court.hud.pin("mapa", i, own, Corner::TopRight, map);
        }
        let full = f.tank >= 1.0;
        let label = if f.boost > 0.0 { "¡Acelerón!" } else if full { "Acelerón listo" } else { "Acelerón" };
        let bar = Piece::Bar(Gauge { label: label.into(), value: if f.boost > 0.0 { 1.0 } else { (f.tank * 20.0).round() / 20.0 }, color: if full { GOLD } else { hex(0x18b6b0) }, sweet: None });
        // Con la pantalla partida, encima de su tarjeta: en el centro va el avión.
        if own.is_some() { court.hud.put("turbo", i, over_card(views.len(), k, Vec2::new(232.0, 48.0)), bar) } else { court.hud.pin("turbo", i, None, Corner::Bottom, bar) }
    }
    if let [i] = people {
        court.hud.hint = if d.clock < 7.0 {
            "Las flechas de colores señalan a tus rivales.".into()
        } else if d.hunter(*i).is_some() {
            "¡Te siguen! Gira para esquivar.".into()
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
        let f = &st.duel.who[i];
        if st.end.is_some() {
            court.watch(i, "¡Se acabó!", format!("Tienes {} puntos.", f.score));
            continue;
        }
        let (title, text) = if st.duel.hunter(i).is_some() {
            ("¡Te siguen!", "Gira deprisa para esquivar.")
        } else if f.left() == 0 {
            ("Sin globos", "En nada tienes otros. ¡Sigue!")
        } else if st.rushed {
            ("¡Todo doble!", "A por los globos.")
        } else {
            ("A por sus globos", "Mantén Disparar y apunta con el morro.")
        };
        let keys = vec![PadKey::new("Acelerón").color("amarillo").on(f.boost > 0.0).off(f.tank < 1.0)];
        court.pad(i, title, text, true, Pad::new(Gesture::FlyPlane).grip("Disparar").keys(keys));
    }
}

fn finish(court: &mut Court, st: &Stage) {
    let d = &st.duel;
    for i in 0..court.n() {
        let f = &d.who[i];
        court.stat(i, "pops", f.pops as f32);
        court.stat(i, "intact", f32::from(f.left() == STRING));
        court.stat(i, "triple", f32::from(f.triple));
    }
    let marks: Vec<Option<f32>> = d.who.iter().map(|f| Some(f.score as f32)).collect();
    let reports = rank(&marks, false, |i| {
        let f = &d.who[i];
        format!("{} y {}", if f.pops == 1 { "1 pinchado".into() } else { format!("{} pinchados", f.pops) }, match f.left() { 0 => "ninguno propio".into(), 1 => "1 propio a salvo".into(), k => format!("{k} propios a salvo") })
    });
    court.finish(reports);
}
