//! Redibujado sin parpadeos: en vez de borrar lo que había y volver a crearlo, se comparan los
//! dos árboles y se retoca el antiguo en su sitio.
//!
//! Las pantallas siguen siendo funciones puras `datos -> nodos`, pero un cambio de datos ya no
//! destruye nada: los paneles y los botones son siempre las mismas entidades, así que conservan
//! el foco, el muelle y el tamaño. Solo se crea o se borra lo que de verdad aparece o se va.

use bevy::ecs::component::Mutable;
use bevy::prelude::*;
use bevy::text::LineHeight;

use super::nav::{Beat, Focusable, Glint, ModalRoot, Spring};
use super::world::WorldLabel;

/// Sustituye el árbol `old` por `new`, recién creado, tocando lo menos posible. `new` desaparece.
pub fn morph(commands: &mut Commands, old: Entity, new: Entity) {
    commands.queue(move |world: &mut World| {
        merge(world, old, new);
        world.despawn(new);
        if world.get::<ModalRoot>(old).is_some() {
            raise(world, old);
        }
    });
}

/// Los botones de una ventana van en la capa de arriba, también los recién llegados.
fn raise(world: &mut World, e: Entity) {
    if let Some(mut f) = world.get_mut::<Focusable>(e)
        && f.layer != 1
    {
        f.layer = 1;
    }
    for c in children(world, e) {
        raise(world, c);
    }
}

fn children(world: &World, e: Entity) -> Vec<Entity> {
    world.get::<Children>(e).map(|c| c.to_vec()).unwrap_or_default()
}

/// Qué clase de pieza es. Un texto no se puede convertir en una foto: ahí sí hay que cambiarla.
fn kind(world: &World, e: Entity) -> [bool; 5] {
    let e = world.entity(e);
    [e.contains::<Text>(), e.contains::<ImageNode>(), e.contains::<Glint>(), e.contains::<WorldLabel>(), e.contains::<Spring>()]
}

fn merge(world: &mut World, old: Entity, new: Entity) {
    retouch(world, old, new);
    let (before, after) = (children(world, old), children(world, new));
    for (i, &b) in after.iter().enumerate() {
        match before.get(i) {
            Some(&a) if kind(world, a) == kind(world, b) => merge(world, a, b),
            Some(&a) => {
                world.despawn(a);
                world.entity_mut(old).insert_children(i, &[b]);
            }
            None => {
                world.entity_mut(old).add_child(b);
            }
        }
    }
    for &a in before.iter().skip(after.len()) {
        world.despawn(a);
    }
}

/// Copia un componente solo si ha cambiado: así no se vuelve a maquetar lo que sigue igual.
fn copy<C: Component<Mutability = Mutable> + Clone>(world: &mut World, old: Entity, new: Entity, same: impl Fn(&C, &C) -> bool) {
    match (world.get::<C>(new).cloned(), world.get_mut::<C>(old)) {
        (Some(n), Some(mut o)) => {
            if !same(&o, &n) {
                *o = n;
            }
        }
        (Some(n), None) => {
            world.entity_mut(old).insert(n);
        }
        (None, Some(_)) => {
            world.entity_mut(old).remove::<C>();
        }
        (None, None) => {}
    }
}

/// Todo lo que las piezas de `widgets.rs` pueden llevar puesto.
fn retouch(world: &mut World, old: Entity, new: Entity) {
    macro_rules! equal {
        ($($c:ty),+) => { $( copy::<$c>(world, old, new, |a, b| a == b); )+ };
    }
    if world.get::<WorldLabel>(new).is_some() {
        // El sitio de un rótulo lo decide la cámara, no la maqueta.
        let at = world.get::<Node>(old).map(|n| (n.left, n.top));
        if let (Some((left, top)), Some(mut n)) = (at, world.get_mut::<Node>(new)) {
            (n.left, n.top) = (left, top);
        }
    }
    equal!(Node, BackgroundColor, BorderColor, BorderGradient, BoxShadow, TextColor, TextFont, TextShadow, LineHeight, ZIndex, WorldLabel, Beat);
    copy::<TextLayout>(world, old, new, |a, b| a.justify == b.justify && a.linebreak == b.linebreak);
    copy::<Text>(world, old, new, |a, b| a.0 == b.0);
    copy::<ImageNode>(world, old, new, |a, b| a.image == b.image && a.rect == b.rect && a.color == b.color);
    copy::<Focusable>(world, old, new, |a, b| a.action == b.action && a.mouse == b.mouse);
    if world.get::<Glint>(new).is_none() {
        // El destello pinta su propio fondo.
        equal!(BackgroundGradient);
    }
    // Un botón que se enciende o se apaga.
    match (world.get::<Interaction>(old).is_some(), world.get::<Interaction>(new).is_some()) {
        (false, true) => {
            world.entity_mut(old).insert(Interaction::None);
        }
        (true, false) => {
            world.entity_mut(old).remove::<Interaction>();
        }
        _ => {}
    }
    // De la postura, la escala es cosa del muelle, y también el camino de lo que está llegando.
    if world.get::<Spring>(old).is_none()
        && let Some(n) = world.get::<UiTransform>(new).copied()
        && let Some(mut o) = world.get_mut::<UiTransform>(old)
        && (o.rotation, o.translation) != (n.rotation, n.translation)
    {
        (o.rotation, o.translation) = (n.rotation, n.translation);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Overlay;
    use crate::ui::UiAction;
    use crate::ui::widgets::*;

    fn tree(world: &mut World, body: impl Fn(&mut Ui)) -> Entity {
        let mut q = bevy::ecs::world::CommandQueue::default();
        let e = Commands::new(&mut q, world).spawn(Node::default()).with_children(|p| body(p)).id();
        q.apply(world);
        e
    }

    fn all(world: &World, e: Entity) -> Vec<Entity> {
        children(world, e).into_iter().flat_map(|c| [vec![c], all(world, c)].concat()).collect()
    }

    #[test]
    fn only_what_changes_is_touched() {
        let mut world = World::new();
        let make = |text: &'static str, on: bool, extra: usize| {
            move |p: &mut Ui| {
                btn(text, PINK, UiAction::Open(Overlay::Pause), at(0.0, 0.0, 100.0, 50.0)).enabled(on).spawn(p);
                (0..extra).for_each(|i| label(p, i.to_string(), 20.0, INK));
            }
        };
        let old = tree(&mut world, make("Uno", true, 2));
        let before = all(&world, old);
        let new = tree(&mut world, make("Dos", false, 3));
        let mut q = bevy::ecs::world::CommandQueue::default();
        morph(&mut Commands::new(&mut q, &world), old, new);
        q.apply(&mut world);
        let now = all(&world, old);
        assert_eq!(now[..before.len()], before[..], "las piezas siguen siendo las mismas");
        assert_eq!(now.len(), before.len() + 1);
        assert!(world.get_entity(new).is_err());
        let texts: Vec<&str> = now.iter().filter_map(|e| world.get::<Text>(*e)).map(|t| t.0.as_str()).collect();
        assert_eq!(texts, ["Dos", "0", "1", "2"]);
        assert!(world.get::<Focusable>(now[0]).is_none() && world.get::<Interaction>(now[0]).is_none());
    }
}
