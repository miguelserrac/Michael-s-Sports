//! Lo que se mueve en la interfaz además de los muelles: entradas y salidas de pantalla, olas,
//! gráficas que se dibujan solas, cuentas que suben y sonidos a su tiempo.

use bevy::prelude::*;

use super::nav::{Focusable, ModalRoot, Spring};
use super::widgets::CANVAS;
use super::{ScreenRoot, UiAction};
use crate::audio::{Sfx, sfx};

/// Pantalla o ventana que se va. Ya no atiende a nadie.
#[derive(Component)]
pub struct Leaving {
    t: f32,
    /// Hacia dónde: −1 a la izquierda, 1 a la derecha y 0 encogiéndose en el sitio.
    side: f32,
}

const EXIT: f32 = 0.2;

/// Despide un árbol: sale deslizándose y desaparece.
pub fn dismiss(commands: &mut Commands, root: Entity, side: f32) {
    commands.queue(move |world: &mut World| {
        if world.get_entity(root).is_err() {
            return;
        }
        strip(world, root);
        world.entity_mut(root).remove::<(ScreenRoot, ModalRoot)>().insert(Leaving { t: 0.0, side });
        if let Some(mut z) = world.get_mut::<GlobalZIndex>(root) {
            z.0 -= 1;
        }
    });
}

fn strip(world: &mut World, e: Entity) {
    world.entity_mut(e).remove::<(Focusable, Interaction, Outline)>();
    let kids: Vec<Entity> = world.get::<Children>(e).map(|c| c.to_vec()).unwrap_or_default();
    kids.into_iter().for_each(|c| strip(world, c));
}

pub fn leave(mut commands: Commands, time: Res<Time<Real>>, mut q: Query<(Entity, &mut Leaving, &mut UiTransform)>) {
    for (e, mut l, mut t) in &mut q {
        l.t += time.delta_secs().min(1.0 / 30.0);
        let k = (l.t / EXIT).min(1.0);
        if k >= 1.0 {
            commands.entity(e).despawn();
        } else if l.side == 0.0 {
            t.scale = Vec2::splat(1.0 - 0.25 * k * k);
            t.translation = Val2::px(0.0, 900.0 * k * k * k);
        } else {
            t.translation = Val2::px(l.side * CANVAS.x * 1.2 * k * k, 0.0);
        }
    }
}

/// Las piezas con muelle de un árbol recién creado entran una tras otra, de arriba a la izquierda
/// hacia abajo a la derecha, viniendo desde `side`.
pub fn entrance(commands: &mut Commands, root: Entity, side: f32) {
    commands.queue(move |world: &mut World| arrive(world, root, Vec2::ZERO, side));
}

fn arrive(world: &mut World, e: Entity, from: Vec2, side: f32) {
    let px = |v: Val| if let Val::Px(v) = v { v } else { 0.0 };
    let at = from + world.get::<Node>(e).map_or(Vec2::ZERO, |n| vec2(px(n.left), px(n.top)));
    if world.get::<Spring>(e).is_some() {
        // Los rótulos que siguen al mundo no viajan: los coloca la cámara.
        let far = if world.get::<super::world::WorldLabel>(e).is_some() { Vec2::ZERO } else { vec2(side * 90.0, 26.0) };
        let k = (at / CANVAS).clamp(Vec2::ZERO, Vec2::ONE);
        let across = if side < 0.0 { 1.0 - k.x } else { k.x };
        world.entity_mut(e).insert(Spring::enter(0.05 + 0.13 * across + 0.16 * k.y, far));
        return;
    }
    let kids: Vec<Entity> = world.get::<Children>(e).map(|c| c.to_vec()).unwrap_or_default();
    kids.into_iter().for_each(|c| arrive(world, c, at, side));
}

/// Capa de olas de una cabecera: avanza sin fin, una ola cada `lap` puntos.
#[derive(Component, Clone, Copy)]
pub struct Surf {
    pub lap: f32,
    pub speed: f32,
}

/// Se mece arriba y abajo.
#[derive(Component, Clone, Copy)]
pub struct Bob {
    pub height: f32,
    pub phase: f32,
}

pub fn float(time: Res<Time<Real>>, mut surf: Query<(&Surf, &mut UiTransform), Without<Bob>>, mut bob: Query<(&Bob, &mut UiTransform), Without<Surf>>) {
    let t = time.elapsed_secs_wrapped();
    for (s, mut at) in &mut surf {
        at.translation = Val2::px((t * s.speed).rem_euclid(s.lap) - s.lap, 0.0);
    }
    for (b, mut at) in &mut bob {
        at.translation = Val2::px(0.0, (t * 1.7 + b.phase).sin() * b.height);
    }
}

// ---------------------------------------------------------------- Al ritmo de un reloj propio

/// Segundos que faltan para que empiece y lo que dura.
#[derive(Component, Clone, Copy)]
pub struct Clock {
    t: f32,
    long: f32,
}

impl Clock {
    pub fn new(delay: f32, long: f32) -> Self {
        Self { t: -delay, long: long.max(0.01) }
    }

    /// Avance de 0 a 1, con frenada al final.
    fn eased(&self) -> f32 {
        let k = (self.t / self.long).clamp(0.0, 1.0);
        1.0 - (1.0 - k).powi(3)
    }
}

pub fn tick(time: Res<Time<Real>>, mut q: Query<&mut Clock>) {
    let dt = time.delta_secs().min(0.1);
    q.iter_mut().for_each(|mut c| c.t += dt);
}

/// Trazo recto que se dibuja de `a` a `b`.
#[derive(Component, Clone, Copy)]
pub struct Trace {
    pub a: Vec2,
    pub b: Vec2,
    pub width: f32,
}

/// Sitio y giro de un trazo recto.
pub fn stretch(a: Vec2, b: Vec2, width: f32) -> (Node, UiTransform) {
    let (d, mid) = (b - a, (a + b) / 2.0);
    let long = d.length() + width;
    let node = Node { border_radius: BorderRadius::MAX, ..super::widgets::at(mid.x - long / 2.0, mid.y - width / 2.0, long, width) };
    (node, UiTransform::from_rotation(Rot2::radians(d.y.atan2(d.x))))
}

/// Punto que recorre un camino.
#[derive(Component, Clone)]
pub struct Rider {
    pub a: Vec2,
    pub b: Vec2,
    pub half: f32,
}

/// Número que sube o baja hasta su valor.
#[derive(Component, Clone, Copy)]
pub struct Count {
    pub from: f32,
    pub to: f32,
}

/// Suena una vez, cuando su reloj llega a cero.
#[derive(Component, Clone, Copy)]
pub struct Chime(pub Sfx);

pub fn play(
    mut commands: Commands,
    mut traces: Query<(&Clock, &Trace, &mut Node, &mut UiTransform), Without<Rider>>,
    mut riders: Query<(&Clock, &Rider, &mut Node), Without<Trace>>,
    mut counts: Query<(&Clock, &Count, &mut Text)>,
    chimes: Query<(Entity, &Clock, &Chime)>,
) {
    for (c, l, mut node, mut at) in &mut traces {
        let (n, t) = stretch(l.a, l.a.lerp(l.b, c.eased()), l.width);
        if (node.left, node.width) != (n.left, n.width) || node.top != n.top {
            (node.left, node.top, node.width) = (n.left, n.top, n.width);
        }
        at.set_if_neq(t);
    }
    for (c, r, mut node) in &mut riders {
        let p = r.a.lerp(r.b, c.eased()) - r.half;
        if (node.left, node.top) != (px(p.x), px(p.y)) {
            (node.left, node.top) = (px(p.x), px(p.y));
        }
    }
    for (c, n, mut text) in &mut counts {
        let now = (n.from + (n.to - n.from) * c.eased()).round().to_string();
        if text.0 != now {
            text.0 = now;
        }
    }
    for (e, c, s) in &chimes {
        if c.t >= 0.0 {
            sfx(&mut commands, s.0);
            commands.entity(e).remove::<Chime>();
        }
    }
}

/// Lo hondo que está cada pantalla: al entrar más, lo nuevo viene por la derecha.
pub fn depth(s: crate::state::Screen) -> u8 {
    use crate::state::Screen::*;
    match s {
        Title => 0,
        Room => 1,
        Avatars => 2,
        Studio | Sports => 3,
        Activities | Tour | Training | Fitness | Profile | Records | Options => 4,
        Setup | PadTest => 5,
        Match => 6,
    }
}

/// Sonido de un botón: elegir no suena como moverse.
pub fn moves(focus: Res<super::nav::Focus>, mut last: Local<Option<UiAction>>, mut out: MessageWriter<crate::audio::Play>) {
    if focus.action != *last {
        // Al llegar a una pantalla el foco aparece solo: eso no suena.
        if last.is_some() && focus.action.is_some() && focus.entity.is_some() {
            out.write(crate::audio::Play { sound: Sfx::Move, volume: 1.0, pitch: 1.0 });
        }
        *last = focus.action.clone();
    }
}
