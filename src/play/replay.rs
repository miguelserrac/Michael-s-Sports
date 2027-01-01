//! Repeticiones: se graba el movimiento de lo marcado con `Recorded` y se vuelve a pasar a
//! cámara lenta. Mientras dura, la actividad se queda quieta (`play::install` no la llama).

use std::collections::VecDeque;

use bevy::ecs::entity::EntityHashMap;
use bevy::prelude::*;

use super::intro::Skip;
use super::views::Views;
use super::{Match, Phase};
use crate::audio::{Sfx, sfx};
use crate::geo::*;
use crate::state::Screen;
use crate::ui::anim::{Leaving, dismiss};
use crate::ui::nav::Spring;
use crate::ui::scenery::{CameraRig, SceneRoot};
use crate::ui::widgets::*;
use crate::ui::canvas;

/// Segundos que se guardan.
const MEMORY: f32 = 6.0;
/// Segundos de juego entre dos repeticiones de lo mismo: con dos o tres cada una, no llegan a un 5 %.
pub const APART: f32 = 60.0;
/// Lo que se ve seguro antes de poder saltarla.
const GRACE: f32 = 0.4;

/// Se graba para las repeticiones: jugadores, bolas, bolos…
#[derive(Component)]
pub struct Recorded;

/// Encuadre de una repetición: ojo, punto de mira y ángulo.
pub type Shot = (Vec3, Vec3, f32);

/// Dónde estaba cada cosa y si se veía: un bate que se suelta tiene que volver a la mano.
type Still = EntityHashMap<(Transform, Option<Visibility>)>;

#[derive(Clone, Default)]
struct Frame {
    t: f32,
    at: Still,
}

#[derive(Resource, Default)]
pub struct Replay {
    tape: VecDeque<Frame>,
    clock: f32,
    /// Una jugada apartada para más tarde.
    kept: VecDeque<Frame>,
    playing: Option<Playing>,
}

struct Playing {
    /// Instante de la cinta por el que va y en el que acaba.
    t: f32,
    end: f32,
    speed: f32,
    /// Segundos de reloj que lleva.
    seen: f32,
    /// Dónde estaba todo, para dejarlo igual al terminar. Se apunta en el primer fotograma: la
    /// jugada pudo mover algo después de la última grabación.
    before: Option<Still>,
    /// La cámara, tal y como estaba, con su vuelo y su rapidez.
    camera: CameraRig,
}

impl Replay {
    pub fn active(&self) -> bool {
        self.playing.is_some()
    }

    /// Vuelve a pasar los últimos `seconds`, a la velocidad `speed` (0,5 es la mitad), vistos
    /// desde `shot`. Al acabar, la cámara vuelve a donde estaba.
    pub fn start(&mut self, seconds: f32, speed: f32, shot: Shot, rig: &mut CameraRig) {
        self.clip(seconds, seconds, speed, shot, rig);
    }

    /// Lo mismo, pero solo los primeros `long` segundos de esos `ago` últimos.
    pub fn clip(&mut self, ago: f32, long: f32, speed: f32, shot: Shot, rig: &mut CameraRig) {
        let Some(last) = self.tape.back().map(|f| f.t) else { return };
        let from = (last - ago).max(self.tape[0].t);
        let end = last.min(last - ago + long);
        if self.active() || end - from < 0.3 {
            return;
        }
        self.playing = Some(Playing { t: from, end, speed, seen: 0.0, before: None, camera: std::mem::take(rig) });
        rig.cut_to(shot.0, shot.1, shot.2);
        rig.drift(0.05, 0.12);
    }

    /// Aparta los últimos `seconds` para repetirlos más tarde con `start_kept`. Solo cabe una jugada.
    pub fn keep(&mut self, seconds: f32) {
        let from = self.tape.back().map_or(0.0, |f| f.t - seconds);
        self.kept = self.tape.iter().filter(|f| f.t >= from).cloned().collect();
    }

    /// Pasa la jugada apartada, si la hay.
    pub fn start_kept(&mut self, speed: f32, shot: Shot, rig: &mut CameraRig) {
        if !self.active() && !self.kept.is_empty() {
            self.tape = std::mem::take(&mut self.kept);
            self.start(MEMORY, speed, shot, rig);
        }
    }
}

#[derive(Component)]
pub(super) struct Tag;

pub fn plugin(app: &mut App) {
    app.init_resource::<Replay>()
        .add_systems(OnEnter(Screen::Match), |mut r: ResMut<Replay>| *r = default())
        .add_systems(OnExit(Screen::Match), |mut r: ResMut<Replay>| *r = default())
        .add_systems(PostUpdate, (record, play).chain().after(crate::avatar::Animated).before(TransformSystems::Propagate).run_if(in_state(Screen::Match)));
}

fn record(time: Res<Time>, game: Res<Match>, mut replay: ResMut<Replay>, q: Query<(Entity, &Transform, Option<&Visibility>), With<Recorded>>) {
    if replay.active() || game.phase != Phase::Play || time.delta_secs() <= 0.0 {
        return;
    }
    replay.clock += time.delta_secs();
    let t = replay.clock;
    replay.tape.push_back(Frame { t, at: q.iter().map(|(e, t, v)| (e, (*t, v.copied()))).collect() });
    while replay.tape.front().is_some_and(|f| t - f.t > MEMORY) {
        replay.tape.pop_front();
    }
}

/// Bandas de cine arriba y abajo, con el letrero.
fn letterbox(p: &mut Ui) {
    for (y, edge) in [(-400.0, 468.0), (652.0, 652.0)] {
        p.spawn((at(-800.0, y, 2880.0, 468.0), BackgroundColor(hex(0x062b33)), Spring::enter(0.0, vec2(0.0, if y < 0.0 { -90.0 } else { 90.0 })))).with_children(|p| {
            p.spawn((at(0.0, if y < 0.0 { edge - 5.0 } else { 0.0 }, 2880.0, 5.0), BackgroundColor(CORAL)));
        });
    }
    p.spawn((at(48.0, 6.0, 420.0, 58.0), Spring::enter(0.08, vec2(-300.0, 0.0)))).with_children(|p| {
        // Punto rojo y, detrás, el rótulo.
        p.spawn((Node { border: UiRect::all(px(4.0)), border_radius: BorderRadius::MAX, ..at(0.0, 14.0, 28.0, 28.0) }, BackgroundColor(CORAL), BorderColor::all(Color::WHITE)));
        line(p, [44.0, 0.0, 370.0, 56.0], "Repetición", 34.0, Color::WHITE, JustifyContent::Start);
    });
    p.spawn((at(740.0, 662.0, 492.0, 46.0), Spring::enter(0.5, Vec2::ZERO))).with_children(|p| line(p, [0.0, 0.0, 492.0, 46.0], "Pulsa cualquier botón para seguir", 22.0, Color::WHITE, JustifyContent::End));
}

pub(super) fn play(
    mut commands: Commands,
    time: Res<Time>,
    mut replay: ResMut<Replay>,
    mut rig: ResMut<CameraRig>,
    mut views: ResMut<Views>,
    mut q: Query<(Entity, &mut Transform, Option<&mut Visibility>), With<Recorded>>,
    tag: Query<Entity, (With<Tag>, Without<Leaving>)>,
    mut skip: Skip,
) {
    let skipped = skip.pressed();
    let Replay { tape, playing, .. } = &mut *replay;
    let Some(p) = playing else { return };
    if p.before.is_none() {
        p.before = Some(q.iter().map(|(e, t, v)| (e, (*t, v.copied()))).collect());
        // Con la pantalla partida, la repetición se ve entera.
        views.aside(true);
        sfx(&mut commands, Sfx::Whoosh);
        let e = canvas(&mut commands, 18, letterbox);
        commands.entity(e).insert((Tag, SceneRoot, DespawnOnExit(Screen::Match)));
    }
    p.seen += time.delta_secs();
    p.t += time.delta_secs() * p.speed;
    let done = p.t >= p.end || skipped && p.seen > GRACE;
    let frame = tape.iter().rposition(|f| f.t <= p.t).unwrap_or(0);
    let next = (frame + 1).min(tape.len() - 1);
    let k = ((p.t - tape[frame].t) / (tape[next].t - tape[frame].t).max(1e-4)).clamp(0.0, 1.0);
    let now = p.before.as_ref().filter(|_| done).unwrap_or(&tape[frame].at);
    for (e, (a, seen)) in now {
        let Ok((_, mut t, v)) = q.get_mut(*e) else { continue };
        if let (Some(mut v), Some(seen)) = (v, seen) {
            v.set_if_neq(*seen);
        }
        *t = match tape[next].at.get(e) {
            Some((b, _)) if !done => Transform { translation: a.translation.lerp(b.translation, k), rotation: a.rotation.slerp(b.rotation, k), scale: a.scale.lerp(b.scale, k) },
            _ => *a,
        };
    }
    if done {
        *rig = std::mem::take(&mut p.camera);
        views.aside(false);
        *playing = None;
        tape.clear();
        tag.iter().for_each(|e| dismiss(&mut commands, e, 0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    fn cinema() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin, bevy::asset::AssetPlugin::default()))
            .insert_state(Screen::Match)
            .init_resource::<CameraRig>()
            .init_resource::<Views>()
            .init_resource::<crate::state::Modal>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<crate::motion::Move>()
            .add_message::<crate::ui::Activate>()
            .add_message::<crate::audio::Play>()
            .insert_resource(Match { phase: Phase::Play, ..default() })
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(50)));
        plugin(&mut app);
        app.update();
        app
    }

    /// Bola que se graba, repetición y vuelta: todo queda como estaba, también la cámara.
    #[test]
    fn nothing_is_left_out_of_place() {
        for skips in [false, true] {
            let mut app = cinema();
            let ball = app.world_mut().spawn((Recorded, Transform::default())).id();
            for k in 0..40 {
                app.world_mut().get_mut::<Transform>(ball).unwrap().translation.x = k as f32;
                app.update();
            }
            // La jugada la mueve una última vez antes de pedir la repetición.
            let end = Transform::from_xyz(99.0, 1.0, 0.0);
            *app.world_mut().get_mut::<Transform>(ball).unwrap() = end;
            app.world_mut().resource_mut::<CameraRig>().aim(Vec3::ONE, Vec3::ZERO, 0.7);
            app.world_mut().run_system_once(|mut r: ResMut<Replay>, mut rig: ResMut<CameraRig>| r.start(1.5, 0.5, (Vec3::Y, Vec3::ZERO, 0.4), &mut rig)).unwrap();
            let mut n = 0;
            let mut moved = false;
            while app.world().resource::<Replay>().active() {
                app.update();
                n += 1;
                moved |= app.world().get::<Transform>(ball).unwrap().translation.x < 39.0;
                if skips && n == 12 {
                    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Space);
                }
                assert!(n < 100, "no acaba nunca");
            }
            assert!(moved);
            assert_eq!(n < 20, skips, "{n}");
            assert_eq!(*app.world().get::<Transform>(ball).unwrap(), end);
            let rig = app.world().resource::<CameraRig>();
            assert_eq!((rig.eye, rig.look, rig.fov), (Vec3::ONE, Vec3::ZERO, 0.7));
        }
    }

    /// Una jugada apartada sigue siendo la misma más tarde, y de un trozo solo se ve ese trozo.
    #[test]
    fn a_kept_play_waits_for_its_moment() {
        let mut app = cinema();
        let ball = app.world_mut().spawn((Recorded, Transform::default(), Visibility::Hidden)).id();
        let show = |app: &mut App, from: usize, to: usize| for k in from..to {
            app.world_mut().get_mut::<Transform>(ball).unwrap().translation.x = k as f32;
            app.update();
        };
        show(&mut app, 0, 40);
        app.world_mut().resource_mut::<Replay>().keep(1.0);
        *app.world_mut().get_mut::<Visibility>(ball).unwrap() = Visibility::Inherited;
        show(&mut app, 1000, 1200);
        let look = |app: &mut App| {
            let mut seen = vec![];
            while app.world().resource::<Replay>().active() {
                app.update();
                if app.world().resource::<Replay>().active() {
                    seen.push((app.world().get::<Transform>(ball).unwrap().translation.x, *app.world().get::<Visibility>(ball).unwrap()));
                }
                assert!(seen.len() < 200, "no acaba nunca");
            }
            seen
        };
        let shot = (Vec3::Y, Vec3::ZERO, 0.4);
        // De 2 segundos atrás a 1 atrás: ni el final ni lo de antes.
        app.world_mut().run_system_once(move |mut r: ResMut<Replay>, mut rig: ResMut<CameraRig>| r.clip(2.0, 1.0, 1.0, shot, &mut rig)).unwrap();
        let seen = look(&mut app);
        assert!(seen.len() > 15 && seen.iter().all(|s| (1158.0..1181.0).contains(&s.0)), "{seen:?}");
        app.world_mut().run_system_once(move |mut r: ResMut<Replay>, mut rig: ResMut<CameraRig>| r.start_kept(1.0, shot, &mut rig)).unwrap();
        let seen = look(&mut app);
        assert!(seen.len() > 15 && seen.iter().all(|s| (18.0..40.0).contains(&s.0) && s.1 == Visibility::Hidden), "{seen:?}");
        assert_eq!((app.world().get::<Transform>(ball).unwrap().translation.x, *app.world().get::<Visibility>(ball).unwrap()), (1199.0, Visibility::Inherited));
    }
}
