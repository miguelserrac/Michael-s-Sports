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
/// Lo que se ve seguro antes de poder saltarla.
const GRACE: f32 = 0.4;

/// Se graba para las repeticiones: jugadores, bolas, bolos…
#[derive(Component)]
pub struct Recorded;

/// Encuadre de una repetición: ojo, punto de mira y ángulo.
pub type Shot = (Vec3, Vec3, f32);

#[derive(Default)]
struct Frame {
    t: f32,
    at: EntityHashMap<Transform>,
}

#[derive(Resource, Default)]
pub struct Replay {
    tape: VecDeque<Frame>,
    clock: f32,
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
    before: Option<EntityHashMap<Transform>>,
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
        let Some(last) = self.tape.back() else { return };
        let from = (last.t - seconds).max(self.tape[0].t);
        if self.active() || last.t - from < 0.3 {
            return;
        }
        self.playing = Some(Playing { t: from, end: last.t, speed, seen: 0.0, before: None, camera: std::mem::take(rig) });
        rig.cut_to(shot.0, shot.1, shot.2);
        rig.drift(0.05, 0.12);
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

fn record(time: Res<Time>, game: Res<Match>, mut replay: ResMut<Replay>, q: Query<(Entity, &Transform), With<Recorded>>) {
    if replay.active() || game.phase != Phase::Play || time.delta_secs() <= 0.0 {
        return;
    }
    replay.clock += time.delta_secs();
    let t = replay.clock;
    replay.tape.push_back(Frame { t, at: q.iter().map(|(e, t)| (e, *t)).collect() });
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
    mut q: Query<(Entity, &mut Transform), With<Recorded>>,
    tag: Query<Entity, (With<Tag>, Without<Leaving>)>,
    mut skip: Skip,
) {
    let skipped = skip.pressed();
    let Replay { tape, playing, .. } = &mut *replay;
    let Some(p) = playing else { return };
    if p.before.is_none() {
        p.before = Some(q.iter().map(|(e, t)| (e, *t)).collect());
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
    for (e, a) in now {
        let Ok((_, mut t)) = q.get_mut(*e) else { continue };
        *t = match tape[next].at.get(e) {
            Some(b) if !done => Transform { translation: a.translation.lerp(b.translation, k), rotation: a.rotation.slerp(b.rotation, k), scale: a.scale.lerp(b.scale, k) },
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

    /// Bola que se graba, repetición y vuelta: todo queda como estaba, también la cámara.
    #[test]
    fn nothing_is_left_out_of_place() {
        for skips in [false, true] {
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
}
