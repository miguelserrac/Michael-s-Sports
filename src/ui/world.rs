//! Etiquetas de interfaz ancladas a puntos del mundo 3D.

use std::cmp::Reverse;

use bevy::{ecs::entity::EntityHashMap, prelude::*};

use super::scenery::MainCamera;
use super::widgets::*;
use crate::geo::{darken, lighten};
use crate::play::views::{ViewCamera, Views, panes};

/// Coloca el nodo centrado sobre un punto del mundo (o sobre una entidad).
#[derive(Component, Clone, PartialEq)]
pub struct WorldLabel {
    pub at: Vec3,
    /// Si se indica, `at` es un desplazamiento respecto a esa entidad.
    pub follow: Option<Entity>,
    /// Con la pantalla dividida, vista en la que sale. Sin decirlo, en la de la cámara más cercana.
    pub view: Option<usize>,
    /// Metros a partir de los que ya no sale: de lejos, los nombres solo se amontonan.
    pub reach: f32,
    /// Sale entero aunque su punto caiga en el borde de la vista, o un poco fuera.
    pub hold: bool,
}

impl WorldLabel {
    pub fn point(at: Vec3) -> Self {
        Self { at, follow: None, view: None, reach: f32::MAX, hold: false }
    }

    pub fn over(e: Entity, height: f32) -> Self {
        Self { at: Vec3::Y * height, follow: Some(e), view: None, reach: f32::MAX, hold: false }
    }
}

/// Alto a partir del cual un rótulo es un cartel, y no un nombre que deba hacer sitio.
const NAME_HEIGHT: f32 = 46.0;
/// Donde empiezan, a la derecha, los botones de la esquina, y hasta dónde bajan.
const CORNER: Vec2 = Vec2::new(1160.0, 74.0);
/// Lo más que se levanta un nombre: más arriba ya no se sabría de quién es.
const MAX_LIFT: f32 = 84.0;

/// Con más de cuatro vistas, nombres que salen en cada una: ocho seguidos taparían la carrera.
const NEAREST: usize = 2;
/// Y hasta qué parte del alto de la vista: más abajo está quien juega.
const AHEAD: f32 = 0.46;

/// De los nombres de varias vistas, con la distancia a su cámara, los que sobran: los de más lejos y
/// los que no deben salir (distancia infinita). Los de distancia cero salen siempre.
fn crowd_out(names: &[(usize, f32)]) -> Vec<bool> {
    names.iter().enumerate().map(|(i, (view, far))| *far > 0.0 && (far.is_infinite() || names.iter().enumerate().filter(|(j, (v, d))| v == view && (*d, *j) < (*far, i)).count() >= NEAREST)).collect()
}

/// Cuánto hay que levantar cada nombre para que no pise a los demás. Los de más abajo se
/// quedan en su sitio; quien ya estaba levantado (`lifted`) lo sigue estando, para que dos
/// que van a la par no se turnen.
pub fn stack(names: &[(Rect, bool)]) -> Vec<f32> {
    let mut order: Vec<usize> = (0..names.len()).collect();
    order.sort_by_key(|&i| (Reverse((names[i].0.max.y - if names[i].1 { 14.0 } else { 0.0 }) as i32), i));
    let mut lifts = vec![0.0; names.len()];
    let mut placed: Vec<Rect> = Vec::with_capacity(names.len());
    for i in order {
        let mut r = names[i].0;
        // Cada vuelta lo pone justo encima de uno de los que pisa: como mucho, uno por colocado.
        for _ in 0..placed.len() {
            let Some(hit) = placed.iter().find(|p| {
                p.min.x < r.max.x && r.min.x < p.max.x && p.min.y < r.max.y - 0.5 && r.min.y < p.max.y - 0.5
            }) else {
                break;
            };
            let up = r.max.y - hit.min.y;
            r.min.y -= up;
            r.max.y -= up;
        }
        let lift = (names[i].0.max.y - r.max.y).min(MAX_LIFT);
        lifts[i] = lift;
        placed.push(Rect { min: names[i].0.min - Vec2::Y * lift, max: names[i].0.max - Vec2::Y * lift });
    }
    lifts
}

pub fn place_labels(
    mut commands: Commands,
    camera: Single<(&Camera, &Transform), With<MainCamera>>,
    views: Query<(&Camera, &Transform, &ViewCamera)>,
    split: Res<Views>,
    targets: Query<&Transform, Without<MainCamera>>,
    scale: Res<UiScale>,
    window: Single<&Window>,
    time: Res<Time<Real>>,
    replay: Option<Res<crate::play::replay::Replay>>,
    game: Res<crate::play::Match>,
    taken: Res<crate::play::hud::Taken>,
    mut lifts: Local<EntityHashMap<f32>>,
    mut labels: Query<(Entity, &WorldLabel, &mut Node, &ComputedNode, &mut Visibility, Has<ChildOf>, Has<BackgroundColor>)>,
) {
    let (mut who, mut names, mut gaps) = (vec![], vec![], vec![]);
    let narrow = split.on() && split.count() > 4;
    let rects = panes(split.count());
    // Con la pantalla entera, una sola cámara; dividida, la de cada vista.
    let mut cams: Vec<(Option<usize>, &Camera, GlobalTransform)> = views.iter().map(|(c, t, v)| (Some(v.0), c, GlobalTransform::from(*t))).collect();
    if cams.is_empty() {
        cams.push((None, camera.0, GlobalTransform::from(*camera.1)));
    }
    // En una repetición, los nombres estarían donde quien juega ahora, no donde se le ve.
    // Y detrás del tutorial solo se verían a medias, por el cristal.
    let past = replay.is_some_and(|r| r.active()) || game.phase == crate::play::Phase::Tutorial;
    // Los rótulos hijos de un lienzo se miden desde su esquina, no desde la ventana.
    let margin = (window.size() / scale.0 - CANVAS) / 2.0;
    for (e, l, mut node, size, mut vis, nested, pill) in &mut labels {
        let base = match l.follow.map(|f| targets.get(f)) {
            Some(Ok(t)) => t.translation,
            Some(Err(_)) => {
                commands.entity(e).despawn();
                continue;
            }
            None => Vec3::ZERO,
        };
        let point = base + l.at;
        let seen = cams
            .iter()
            .filter(|_| !past || l.follow.is_none())
            // A pantalla entera valen los de la primera vista: si no, cada nombre saldría repetido.
            .filter(|(k, ..)| l.view.is_none_or(|v| v == k.unwrap_or(0)))
            .min_by(|a, b| a.2.translation().distance_squared(point).total_cmp(&b.2.translation().distance_squared(point)))
            .filter(|(_, _, t)| t.translation().distance(point) < l.reach)
            // Lo que cae fuera de su vista no puede asomar en la de al lado.
            .and_then(|(k, c, t)| {
                let near = |r: Rect| if l.hold { r.inflate(r.height() * 0.10) } else { r };
                let p = c.world_to_viewport(t, point).ok().filter(|p| c.logical_viewport_rect().is_none_or(|r| cams.len() == 1 || near(r).contains(*p)))?;
                // Cada vista cuenta desde su propia esquina.
                let corner = k.map_or(Vec2::ZERO, |k| split.corner(k) * window.size());
                let sides = c.logical_viewport_rect().filter(|r| cams.len() > 1 || l.hold && near(*r).contains(p)).map(|r| Rect::from_corners(corner, corner + r.size()));
                Some((p + corner, sides, t.translation().distance(point)))
            });
        let shown = match seen {
            // En el primer fotograma aún no hay tamaño con que centrar.
            Some((p, sides, far)) if size.size().x > 0.0 => {
                let half = size.size() * size.inverse_scale_factor() / 2.0;
                let inset = if nested { margin } else { Vec2::ZERO };
                let mut p = p / scale.0 - half - inset;
                // Ni medio nombre en la vista de al lado.
                if let Some(s) = sides {
                    let (min, max) = (s.min / scale.0 - inset + 4.0, s.max / scale.0 - inset - half * 2.0 - 4.0);
                    p.x = p.x.min(max.x).max(min.x);
                    if l.hold {
                        p.y = p.y.min(max.y).max(min.y);
                    }
                }
                let off = if nested { Vec2::ZERO } else { margin };
                // Los nombres no se meten debajo de los botones de la esquina.
                if l.follow.is_some() && p.x + half.x * 2.0 - off.x > CORNER.x && (0.0..CORNER.y).contains(&(p.y - off.y + half.y)) {
                    p.y = off.y + CORNER.y - half.y;
                }
                (node.left, node.top) = (px(p.x), px(p.y));
                if l.follow.is_some() && half.y * 2.0 < NAME_HEIGHT {
                    who.push((e, p.y, if p.x + half.x * 2.0 - off.x > CORNER.x { off.y + CORNER.y - half.y } else { f32::MIN }, off));
                    let r = Rect::from_corners(p, p + half * 2.0);
                    names.push((r, lifts.get(&e).is_some_and(|l| *l > 4.0)));
                    // Quien ya tenía nombre lo conserva mientras no haya otro claramente más cerca.
                    // El de quien viene detrás, más abajo, caería encima de quien juega.
                    let k = l.view.unwrap_or(0);
                    let behind = narrow && rects.get(k).is_some_and(|r| p.y - off.y + half.y > r.min.y + r.height() * AHEAD);
                    // Un rótulo pequeño de quien juega no es un nombre: ese sale siempre.
                    gaps.push((k, if !pill { 0.0 } else if behind { f32::INFINITY } else { far * if lifts.contains_key(&e) { 0.8 } else { 1.0 } }));
                }
                true
            }
            _ => false,
        };
        let v = if shown { Visibility::Inherited } else { Visibility::Hidden };
        vis.set_if_neq(v);
    }
    if narrow {
        let out = crowd_out(&gaps);
        for (w, _) in who.iter().zip(&out).filter(|(_, o)| **o) {
            if let Ok((.., mut vis, _, _)) = labels.get_mut(w.0) {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
        let mut keep = out.iter().map(|o| !o);
        who.retain(|_| keep.next().unwrap_or(true));
        let mut keep = out.iter().map(|o| !o);
        names.retain(|_| keep.next().unwrap_or(true));
    }
    let ease = 1.0 - (-12.0 * time.delta_secs()).exp();
    let before = std::mem::take(&mut *lifts);
    for ((&(e, top, roof, off), goal), (r, _)) in who.iter().zip(stack(&names)).zip(&names) {
        // Uno nuevo sale ya colocado; los demás se deslizan.
        let lift = before.get(&e).map_or(goal, |&l| l + (goal - l) * ease);
        lifts.insert(e, lift);
        if let Ok((_, _, mut node, _, mut vis, _, _)) = labels.get_mut(e) {
            node.top = px(top - lift);
            // Levantado hasta los botones de la esquina ya no cabe: mejor sin él.
            // Ni asomando a medias por detrás del minimapa o de una tarjeta, ni encima de otro nombre
            // cuando ya no queda sitio más arriba.
            let r = Rect { min: r.min - Vec2::Y * lift - off, max: r.max - Vec2::Y * lift - off };
            if top - lift < roof - 1.0 || goal >= MAX_LIFT || taken.0.iter().any(|t| t.contains(r.center()) || t.intersect(r).size().element_product() > r.size().element_product() * if narrow { 0.08 } else { 0.3 }) {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

/// Nombre de un jugador: pastilla de su color con letra blanca, que se lee desde el sofá sobre
/// cualquier fondo. La letra de color con filo blanco se perdía en la hierba, el agua y la arena.
pub fn name_pill(commands: &mut Commands, label: WorldLabel, name: &str, color: Color) -> Entity {
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, padding: UiRect::axes(px(9.0), px(0.0)), ..default() },
            BackgroundColor(alpha(darken(color, 0.34), 0.94)),
            BorderColor::all(lighten(color, 0.45)),
            label,
            Visibility::Hidden,
            super::nav::Spring::from(0.3),
        ))
        .with_children(|p| super::widgets::label(p, name, 20.0, Color::WHITE))
        .id()
}

/// Rótulo flotante: texto con contorno grueso y rebote de entrada.
pub fn tag(commands: &mut Commands, label: WorldLabel, text: &str, size: f32, fill: Color, outline: Color) -> Entity {
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, ..default() },
            label,
            Visibility::Hidden,
            super::nav::Spring::from(0.3),
        ))
        .with_children(|p| {
            stroked(p, text, Stroke { size, fill, outline, width: size * 0.06, shadow: Some(alpha(NIGHT, 0.45)) })
        })
        .id()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_views_name_only_who_is_near() {
        let names = [(0, 9.0), (1, 5.0), (0, 3.0), (0, 7.0), (1, 5.0), (1, 5.0)];
        assert_eq!(crowd_out(&names), [true, false, false, false, false, true]);
        assert_eq!(crowd_out(&[(0, f32::INFINITY), (0, 9.0)]), [true, false], "quien viene detrás no lleva nombre");
        assert_eq!(crowd_out(&[(0, 0.0), (0, 0.0), (0, 0.0), (0, 9.0)]), [false, false, false, true], "los rótulos salen todos");
    }

    #[test]
    fn names_never_cover_each_other() {
        let name = |x: f32, y: f32| (Rect::new(x, y, x + 80.0, y + 18.0), false);
        // Separados, nadie se mueve.
        assert_eq!(stack(&[name(0.0, 100.0), name(90.0, 100.0), name(0.0, 130.0)]), [0.0; 3]);
        // Amontonados: el de más abajo se queda y los demás suben lo justo.
        let pile = [name(0.0, 100.0), name(20.0, 104.0), name(40.0, 96.0), name(300.0, 100.0)];
        let lifts = stack(&pile);
        assert_eq!((lifts[1], lifts[3]), (0.0, 0.0));
        let moved: Vec<Rect> = pile.iter().zip(&lifts).map(|((r, _), l)| Rect { min: r.min - Vec2::Y * *l, max: r.max - Vec2::Y * *l }).collect();
        for (i, a) in moved.iter().enumerate() {
            for b in &moved[i + 1..] {
                assert!(a.intersect(*b).height() <= 0.5 || a.intersect(*b).width() <= 0.0, "{a:?} {b:?}");
            }
        }
        // Y nunca tanto como para perder a su dueño.
        assert!(stack(&[name(0.0, 100.0); 8]).iter().all(|l| *l <= MAX_LIFT));
        // Dos a la par no se turnan: quien ya estaba arriba, sigue arriba.
        let (a, b) = (name(0.0, 100.0).0, name(10.0, 98.0).0);
        assert!(stack(&[(a, true), (b, false)])[0] > 0.0 && stack(&[(a, true), (b, false)])[1] == 0.0);
    }
}
