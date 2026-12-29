//! Repeticiones: se graba el movimiento de lo marcado con `Recorded` y se vuelve a pasar a
//! cámara lenta. Mientras dura, la actividad se queda quieta (`play::install` no la llama).

use std::collections::VecDeque;

use bevy::ecs::entity::EntityHashMap;
use bevy::prelude::*;

use super::{Match, Phase};
use crate::state::Screen;
use crate::ui::scenery::CameraRig;
use crate::ui::widgets::*;
use crate::ui::{canvas, nav::Spring};

/// Segundos que se guardan.
const MEMORY: f32 = 6.0;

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
    /// Dónde estaba todo, para dejarlo igual al terminar.
    before: EntityHashMap<Transform>,
    camera: Shot,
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
        self.playing = Some(Playing { t: from, end: last.t, speed, before: last.at.clone(), camera: (rig.eye, rig.look, rig.fov) });
        rig.cut_to(shot.0, shot.1, shot.2);
        rig.drift(0.05, 0.12);
    }
}

#[derive(Component)]
struct Tag;

pub fn plugin(app: &mut App) {
    app.init_resource::<Replay>()
        .add_systems(OnEnter(Screen::Match), |mut r: ResMut<Replay>| *r = default())
        .add_systems(PostUpdate, (record, play).chain().before(TransformSystems::Propagate).run_if(in_state(Screen::Match)));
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

fn play(mut commands: Commands, time: Res<Time>, mut replay: ResMut<Replay>, mut rig: ResMut<CameraRig>, mut q: Query<&mut Transform, With<Recorded>>, tag: Query<Entity, With<Tag>>) {
    let Replay { tape, playing, .. } = &mut *replay;
    let Some(p) = playing else { return };
    if tag.is_empty() {
        let e = canvas(&mut commands, 18, |ui| {
            ui.spawn((centered(at(40.0, 40.0, 260.0, 60.0)), Spring::from(0.4))).with_children(|p| stroked(p, "Repetición", Stroke::title(38.0, CORAL)));
        });
        commands.entity(e).insert((Tag, DespawnOnExit(Screen::Match)));
    }
    p.t += time.delta_secs() * p.speed;
    let done = p.t >= p.end;
    let frame = tape.iter().rposition(|f| f.t <= p.t).unwrap_or(0);
    let next = (frame + 1).min(tape.len() - 1);
    let k = ((p.t - tape[frame].t) / (tape[next].t - tape[frame].t).max(1e-4)).clamp(0.0, 1.0);
    let now = if done { &p.before } else { &tape[frame].at };
    for (e, a) in now {
        let Ok(mut t) = q.get_mut(*e) else { continue };
        *t = match tape[next].at.get(e) {
            Some(b) if !done => Transform { translation: a.translation.lerp(b.translation, k), rotation: a.rotation.slerp(b.rotation, k), scale: a.scale.lerp(b.scale, k) },
            _ => *a,
        };
    }
    if done {
        rig.cut_to(p.camera.0, p.camera.1, p.camera.2);
        *playing = None;
        tape.clear();
        tag.iter().for_each(|e| commands.entity(e).despawn());
    }
}
