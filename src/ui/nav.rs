//! Foco compartido por ratón, teclado y móvil, y muelles elásticos de los botones.

use bevy::prelude::*;

use super::{Activate, UiAction};
use crate::input::Nav;

/// Elemento que se puede enfocar y pulsar.
#[derive(Component, Clone, Debug)]
pub struct Focusable {
    pub action: UiAction,
    /// Las ventanas usan una capa superior: solo se navega por la más alta.
    pub layer: u8,
    /// Solo se pulsa con el ratón: no entra en el foco.
    pub mouse: bool,
}

impl Focusable {
    pub fn new(action: UiAction) -> Self {
        Self { action, layer: 0, mouse: false }
    }

    pub fn mouse(action: UiAction) -> Self {
        Self { mouse: true, ..Self::new(action) }
    }
}

/// Marca la raíz de una ventana; sus botones pasan a la capa 1.
#[derive(Component)]
pub struct ModalRoot;

/// El foco se recuerda por acción para que sobreviva a un redibujado.
#[derive(Resource, Default)]
pub struct Focus {
    pub entity: Option<Entity>,
    pub action: Option<UiAction>,
    /// Pide enfocar el primer botón: se ha aceptado sin haber elegido nada.
    pub first: bool,
}

/// Primer botón en orden de lectura.
fn first(rects: &[(Entity, Rect)]) -> Option<Entity> {
    let order = |r: &Rect| r.min.y * 2.0 + r.min.x;
    rects.iter().min_by(|a, b| order(&a.1).total_cmp(&order(&b.1))).map(|r| r.0)
}

/// Capa de una pieza por la que cruza el destello.
#[derive(Component)]
pub struct Glint;

/// Escala con rebote.
#[derive(Component)]
pub struct Spring {
    scale: f32,
    velocity: f32,
    pub target: f32,
    delay: f32,
    /// De dónde viene al aparecer, mientras crece.
    from: Vec2,
    /// Segundos desde que recibió el foco, mientras dura el destello.
    flash: Option<f32>,
}

impl Default for Spring {
    fn default() -> Self {
        Self { scale: 1.0, velocity: 0.0, target: 1.0, delay: 0.0, from: Vec2::ZERO, flash: None }
    }
}

impl Spring {
    /// Aparece creciendo tras `delay` segundos.
    pub fn pop(delay: f32) -> Self {
        Self::enter(delay, Vec2::ZERO)
    }

    /// Lo mismo, llegando además desde `from`, en puntos. Mientras espera no se ve.
    pub fn enter(delay: f32, from: Vec2) -> Self {
        Self { scale: SMALL, delay, from, ..default() }
    }

    pub fn from(scale: f32) -> Self {
        Self { scale, ..default() }
    }

    /// Se hunde un instante al pulsarlo y vuelve de un salto.
    fn press(&mut self) {
        self.velocity -= 2.2;
    }
}

/// Pieza que late cuando cambia lo que enseña: un marcador, un combo… Necesita su `Spring`.
#[derive(Component, Clone, PartialEq)]
pub struct Beat(pub String);

pub fn beats(mut q: Query<(Ref<Beat>, &mut Spring), Changed<Beat>>) {
    for (b, mut s) in &mut q {
        if !b.is_added() {
            s.velocity += 4.5;
        }
    }
}

/// Tan pequeño que no se ve. Cero no: la transformación tiene que poder invertirse.
const SMALL: f32 = 0.001;

/// Lo que tarda el destello en cruzar una pieza.
const FLASH: f32 = 0.55;

/// Mueve los destellos y hace latir el borde de lo enfocado.
pub fn glints(time: Res<Time<Real>>, focus: Res<Focus>, mut springs: Query<&mut Spring>, mut outlines: Query<&mut Outline>, mut q: Query<(&ChildOf, &mut BackgroundGradient), With<Glint>>) {
    let dt = time.delta_secs().min(1.0 / 30.0);
    for (parent, mut paint) in &mut q {
        let Ok(mut s) = springs.get_mut(parent.0) else { continue };
        let Some(t) = s.flash else {
            if !paint.0.is_empty() {
                paint.0.clear();
            }
            continue;
        };
        s.flash = (t + dt < FLASH).then_some(t + dt);
        let k = t / FLASH;
        // Una banda de luz en diagonal, de lado a lado, sobre un brillo general que se apaga.
        let at = -25.0 + 150.0 * k;
        let base = 0.22 * (1.0 - k);
        let light = |a: f32, p: f32| ColorStop::percent(Color::WHITE.with_alpha(a), p);
        paint.0 = vec![LinearGradient::degrees(110.0, vec![light(base, at - 24.0), light(base + 0.5, at - 5.0), light(base + 0.5, at + 3.0), light(base, at + 14.0)]).into()];
    }
    if let Some(mut o) = focus.entity.and_then(|e| outlines.get_mut(e).ok()) {
        let beat = 0.5 + 0.5 * (time.elapsed_secs() * 4.2).sin();
        o.color = crate::geo::mix(crate::geo::hex(0x1e9bff), crate::geo::hex(0x7fd4ff), beat);
    }
}

pub fn springs(time: Res<Time<Real>>, mut q: Query<(&mut Spring, &mut UiTransform)>) {
    let dt = time.delta_secs().min(1.0 / 30.0);
    for (mut s, mut t) in &mut q {
        if s.delay > 0.0 {
            s.delay -= dt;
            if s.delay <= 0.0 && s.scale <= SMALL {
                s.scale = 0.72;
            }
        } else {
            if s.scale <= SMALL {
                s.scale = 0.72;
            }
            let force = (s.target - s.scale) * 420.0 - s.velocity * 22.0;
            s.velocity += force * dt;
            s.scale += s.velocity * dt;
        }
        if t.scale.x != s.scale {
            t.scale = Vec2::splat(s.scale);
        }
        if s.from != Vec2::ZERO {
            let k = ((1.0 - s.scale) / 0.28).clamp(-0.2, 1.0);
            t.translation = Val2::px(s.from.x * k, s.from.y * k);
            if (s.scale - 1.0).abs() < 0.004 && s.velocity.abs() < 0.02 {
                (s.from, t.translation) = (Vec2::ZERO, Val2::ZERO);
            }
        }
    }
}

type Buttons<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Focusable, &'static ComputedNode, &'static UiGlobalTransform, &'static mut Spring, &'static mut Outline),
>;

pub fn assign_layers(
    roots: Query<Entity, Added<ModalRoot>>,
    children: Query<&Children>,
    mut buttons: Query<&mut Focusable>,
) {
    for root in &roots {
        for e in children.iter_descendants(root) {
            if let Ok(mut f) = buttons.get_mut(e) {
                f.layer = 1;
            }
        }
    }
}

pub fn navigate(
    mut nav: MessageReader<Nav>,
    mut focus: ResMut<Focus>,
    mut buttons: Buttons,
    hovers: Query<(Entity, &Interaction), Changed<Interaction>>,
    mut moves: MessageReader<CursorMoved>,
    mut out: MessageWriter<Activate>,
) {
    let top = buttons.iter().map(|b| b.1.layer).max().unwrap_or(0);
    let mut chosen = focus.entity.filter(|e| buttons.get(*e).is_ok_and(|b| b.1.layer == top));
    if chosen.is_none() {
        let same = buttons.iter().find(|b| b.1.layer == top && !b.1.mouse && Some(&b.1.action) == focus.action.as_ref());
        chosen = same.map(|b| b.0);
    }
    // Un ratón quieto no roba el foco cuando un botón aparece justo debajo.
    let mouse_moved = moves.read().count() > 0;
    let mut pushed = None;
    for (e, i) in &hovers {
        let Ok(b) = buttons.get(e) else { continue };
        if b.1.layer != top {
            continue;
        }
        match i {
            Interaction::Pressed if b.1.mouse => {
                pushed = Some(e);
                out.write(Activate(b.1.action.clone()));
            }
            Interaction::Hovered if b.1.mouse => {}
            Interaction::Hovered if mouse_moved => chosen = Some(e),
            Interaction::Pressed => {
                chosen = Some(e);
                pushed = Some(e);
                out.write(Activate(b.1.action.clone()));
            }
            Interaction::Hovered | Interaction::None => {}
        }
    }
    let rects: Vec<(Entity, Rect)> = buttons
        .iter()
        .filter(|b| b.1.layer == top && !b.1.mouse && b.2.size().x > 0.0)
        .map(|b| (b.0, Rect::from_center_size(b.3.translation, b.2.size())))
        .collect();
    if focus.first {
        focus.first = false;
        chosen = chosen.or(first(&rects));
    }
    for n in nav.read() {
        match n {
            Nav::Back => {
                out.write(Activate(UiAction::Back));
            }
            Nav::Ok => {
                match chosen.and_then(|e| buttons.get(e).ok()) {
                    Some(b) => {
                        pushed = Some(b.0);
                        out.write(Activate(b.1.action.clone()));
                    }
                    None => {
                        out.write(Activate(UiAction::Default));
                    }
                };
            }
            dir => {
                let from = chosen.and_then(|e| rects.iter().find(|r| r.0 == e)).map(|r| r.1);
                chosen = match from {
                    Some(r) => closest(r, *dir, &rects).or(chosen),
                    // Sin foco aún: se empieza por el primero de arriba a la izquierda.
                    None => first(&rects),
                };
            }
        }
    }
    let action = chosen.and_then(|e| buttons.get(e).ok()).map(|b| b.1.action.clone());
    if focus.entity != chosen {
        focus.entity = chosen;
    }
    if action.is_some() && focus.action != action {
        focus.action = action;
    }
    for (e, _, _, _, mut spring, mut outline) in &mut buttons {
        let on = Some(e) == chosen;
        let (target, color) = if on { (1.045, crate::geo::hex(0x1e9bff)) } else { (1.0, Color::NONE) };
        if spring.target != target {
            spring.target = target;
            spring.flash = on.then_some(0.0);
            outline.color = color;
        }
        if pushed == Some(e) {
            spring.press();
        }
    }
}

/// Vecino más natural en una dirección: cerca en el eje pedido y alineado en el otro.
fn closest(from: Rect, dir: Nav, rects: &[(Entity, Rect)]) -> Option<Entity> {
    let axis = match dir {
        Nav::Left => Vec2::NEG_X,
        Nav::Right => Vec2::X,
        Nav::Up => Vec2::NEG_Y,
        _ => Vec2::Y,
    };
    let side = axis.perp().abs();
    rects
        .iter()
        .filter_map(|(e, r)| {
            let d = r.center() - from.center();
            let ahead = d.dot(axis);
            // Distancia entre bordes: evita que un bloque ancho parezca lejano.
            let gap = ahead - (r.half_size() + from.half_size()).dot(axis.abs());
            if ahead < 4.0 || gap < -0.5 * from.half_size().dot(axis.abs()) {
                return None;
            }
            let off = (d.dot(side).abs() - (r.half_size() + from.half_size()).dot(side)).max(0.0);
            Some((*e, gap.max(0.0) + off * 3.0 + d.dot(side).abs() * 0.25))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|x| x.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spatial_navigation_picks_neighbours() {
        let e = |i| Entity::from_raw_u32(i).unwrap();
        let r = |x, y| Rect::from_center_size(Vec2::new(x, y), Vec2::new(80.0, 40.0));
        // Rejilla 3×2 más un botón ancho debajo.
        let mut g = vec![
            (e(1), r(0.0, 0.0)), (e(2), r(100.0, 0.0)), (e(3), r(200.0, 0.0)),
            (e(4), r(0.0, 60.0)), (e(5), r(100.0, 60.0)), (e(6), r(200.0, 60.0)),
        ];
        g.push((e(7), Rect::from_center_size(Vec2::new(100.0, 140.0), Vec2::new(280.0, 40.0))));
        assert_eq!(closest(g[0].1, Nav::Right, &g), Some(e(2)));
        assert_eq!(closest(g[1].1, Nav::Down, &g), Some(e(5)));
        assert_eq!(closest(g[5].1, Nav::Down, &g), Some(e(7)));
        assert_eq!(closest(g[6].1, Nav::Up, &g), Some(e(5)));
        assert_eq!(closest(g[2].1, Nav::Right, &g), None);
        assert_eq!(closest(g[0].1, Nav::Up, &g), None);
        assert_eq!(first(&g), Some(e(1)));
        assert_eq!(first(&[]), None);
    }
}
