//! La bola de los deportes de raqueta y de bate, para verla desde el sofá: nunca se pinta más
//! pequeña que `LEAST`, lleva un filo oscuro que la separa de cualquier fondo, y debajo, siempre, su
//! sombra. El deporte solo mueve la entidad que devuelve `spawn`; ni su física ni sus reglas saben
//! nada de esto.
//!
//! Cada vista de la pantalla partida tiene su copia, a la medida de su cámara: la bola que para una
//! persona está lejos, para la otra está encima. Todo se crea al montar la escena y se reutiliza.
//!
//! ```ignore
//! let ball = ball::spawn(kit, gear::Piece::TennisBall, gear::Look::plain(BALL), RADIUS, |_| 0.0, &mut kids);
//! // En cada fotograma, su sitio, su giro y, si se quiere, su escala. Bajo tierra, no se ve.
//! ```

use bevy::camera::visibility::{RenderLayers, VisibilityRange};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::replay::Recorded;
use super::views::{ViewCamera, Views, layer, panes};
use crate::gear;
use crate::geo::*;
use crate::kit::Kit;
use crate::ui::scenery::MainCamera;
use crate::ui::widgets::CANVAS;

/// Lo menos que mide de lado a lado, con su filo, en puntos de una tele de 1080. A tres metros de
/// una de 50 pulgadas son 13 minutos de arco: unas trece veces lo más fino que distingue la vista.
pub const LEAST: f32 = 20.0;
/// Grosor del filo en esos mismos puntos, y en partes del radio cuando la bola es grande.
const EDGE: f32 = 2.6;
const RIM: f32 = 0.16;
/// Tinta del filo. Con ella y un relleno claro, uno de los dos contrasta con cualquier fondo.
const INK: Color = hex(0x0b1a26);
/// Vistas con copia propia: en los deportes de bola nunca hay más de dos.
const COPIES: usize = 2;

/// La bola que mueve el deporte: no se pinta; se pintan sus copias.
#[derive(Component)]
pub struct Ball {
    /// Radio a escala uno.
    radius: f32,
    /// Altura de lo que tiene debajo, para la sombra.
    floor: Box<dyn Fn(Vec3) -> f32 + Send + Sync>,
}

/// Lo que se ve de una bola en una vista.
#[derive(Component)]
struct Twin {
    ball: Entity,
    view: usize,
    what: What,
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    /// La pieza, y el radio que tiene su modelo.
    Skin(f32),
    Edge,
    Shadow,
}

/// Crea una bola de radio `radius`, escondida, con todo lo suyo.
pub fn spawn(kit: &mut Kit, piece: gear::Piece, look: gear::Look, radius: f32, floor: impl Fn(Vec3) -> f32 + Send + Sync + 'static, kids: &mut Vec<Entity>) -> Entity {
    let hidden = Transform::from_xyz(0.0, -50.0, 0.0);
    let ball = kit.root(hidden);
    kit.commands.entity(ball).insert((Ball { radius, floor: Box::new(floor) }, Recorded));
    kids.push(ball);
    let disc = kit.cached("disco de bola", || {
        let mut g = Geo::new();
        g.disc(Vec3::ZERO, 1.0, Color::WHITE);
        g
    });
    let ink = kit.material("filo de bola", INK, |c| StandardMaterial { base_color: c, unlit: true, fog_enabled: false, ..default() });
    let dark = kit.material("sombra de bola", Color::srgba(0.03, 0.05, 0.10, 0.58), |c| StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, depth_bias: 60.0, ..default() });
    let model = match piece {
        gear::Piece::TennisBall => gear::radius::TENNIS,
        gear::Piece::TableBall => gear::radius::TABLE,
        _ => gear::radius::BASEBALL,
    };
    for view in 0..COPIES {
        let skin = gear::spawn(kit, piece, look, hidden);
        let edge = kit.commands.spawn((Mesh3d(disc.clone()), MeshMaterial3d(ink.clone()), hidden)).id();
        let shadow = kit.commands.spawn((Mesh3d(disc.clone()), MeshMaterial3d(dark.clone()), hidden)).id();
        for (e, what) in [(skin, What::Skin(model)), (edge, What::Edge), (shadow, What::Shadow)] {
            // Ni sombra del sol ni versión de lejos: ya lleva la suya y siempre se mira.
            kit.commands.entity(e).insert((Twin { ball, view, what }, RenderLayers::layer(layer(view)), NotShadowCaster, VisibilityRange::abrupt(0.0, 1e5)));
            kids.push(e);
        }
    }
    ball
}

/// Puntos de una tele de 1080 que ocupa un metro a `depth` metros de la cámara, en una vista que
/// llena esa parte del alto de la pantalla.
pub fn points(fov: f32, tall: f32, depth: f32) -> f32 {
    1080.0 * tall / (2.0 * (fov / 2.0).tan() * depth.max(0.1))
}

/// Radio y filo con que se pinta, en metros, donde cada metro son `points` puntos.
pub fn drawn(radius: f32, points: f32) -> (f32, f32) {
    let r = radius.max((LEAST / 2.0 - EDGE) / points);
    (r, (EDGE / points).max(r * RIM))
}

/// Lo que hay que acercarla al ojo para que, pintada mayor, no se hunda en lo que tiene debajo:
/// metros por el rayo de la mirada. Con ese tamaño y a esa distancia se ve en el mismo sitio.
fn pull(eye: Vec3, at: Vec3, above: f32, half: f32) -> f32 {
    let d = at - eye;
    let far = d.length();
    let slope = (-d.y / far).clamp(0.0, 1.0);
    let need = half * (1.0 - slope * slope).sqrt() - above;
    (need / slope.max(0.05)).clamp(0.0, far * 0.25)
}

/// Pone cada copia en su sitio cuando las cámaras ya están en el suyo.
fn place(
    views: Res<Views>,
    balls: Query<(Entity, &Ball, &Transform), Without<Twin>>,
    main: Single<(&Transform, &Projection), (With<MainCamera>, Without<Twin>)>,
    others: Query<(&ViewCamera, &Transform, &Projection), Without<Twin>>,
    mut copies: Query<(&Twin, &mut Transform)>,
    mut trails: Query<&mut gear::Trail>,
) {
    let split = panes(views.count());
    // De dónde se mira cada copia, y a cuántos puntos sale un metro a uno de distancia.
    let eyes: [Option<(Transform, f32)>; COPIES] = std::array::from_fn(|k| {
        let (t, lens, tall) = if views.on() {
            let v = others.iter().find(|v| v.0.0 == k)?;
            (v.1, v.2, split[k].height() / CANVAS.y)
        } else {
            (k == 0).then_some((main.0, main.1, 1.0))?
        };
        let Projection::Perspective(p) = lens else { return None };
        Some((*t, points(p.fov, tall, 1.0)))
    });
    let scale = |eye: &(Transform, f32), at: Vec3| eye.1 / (at - eye.0.translation).dot(*eye.0.forward()).max(0.3);
    for (c, mut t) in &mut copies {
        let shown = balls.get(c.ball).ok().filter(|b| b.2.translation.y > -5.0).zip(eyes[c.view]);
        let Some(((_, ball, at), eye)) = shown else {
            if t.translation.y > -50.0 {
                t.translation.y = -50.0;
            }
            continue;
        };
        let (p, from) = (at.translation, eye.0.translation);
        let floor = (ball.floor)(p);
        let (r, edge) = drawn(ball.radius * at.scale.x, scale(&eye, p));
        *t = if c.what == What::Shadow {
            let under = p.with_y(floor + 0.006);
            // Crece con la altura: dice por dónde va sin confundirse con ella.
            let (r, _) = drawn(ball.radius * at.scale.x, scale(&eye, under));
            Transform::from_translation(under).with_scale(Vec3::splat(r * (1.05 + 0.10 * (p.y - floor).clamp(0.0, 9.0))))
        } else {
            let near = 1.0 - pull(from, p, p.y - floor, r + edge) / p.distance(from).max(0.1);
            let spot = Transform::from_translation(from.lerp(p, near));
            match c.what {
                What::Skin(model) => spot.with_rotation(at.rotation).with_scale(Vec3::splat(r * near / model)),
                _ => spot.with_rotation(Quat::from_rotation_arc(Vec3::Y, (from - p).normalize_or(Vec3::Y))).with_scale(Vec3::splat((r + edge) * near)),
            }
        };
    }
    for mut trail in &mut trails {
        let Ok((_, ball, at)) = balls.get(trail.owner()) else { continue };
        // Una sola para todas las vistas: la medida de quien la tiene más cerca.
        let r = eyes.iter().flatten().map(|e| drawn(ball.radius * at.scale.x, scale(e, at.translation)).0).fold(f32::MAX, f32::min);
        if r < f32::MAX {
            trail.least = r * 0.62;
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, place.after(super::views::film).after(super::replay::play).before(TransformSystems::Propagate).run_if(in_state(crate::state::Screen::Match)));
}

/// Para las pruebas de cada deporte: con ese encuadre y en una parte `pane` del lienzo, la bola cae
/// dentro del plano en cada momento y mide, con su filo, lo que tiene que medir en una tele de 1080.
#[cfg(test)]
pub fn check((eye, look, fov): (Vec3, Vec3, f32), pane: Vec2, radius: f32, moments: &[(&str, Vec3)]) {
    let mut lens = Projection::Perspective(PerspectiveProjection::default());
    let size = CANVAS * pane;
    crate::ui::scenery::lens(&mut lens, fov, size.x / size.y);
    let Projection::Perspective(p) = lens else { unreachable!() };
    let view = Transform::from_translation(eye).looking_at(look, Vec3::Y).to_matrix().inverse();
    let tan = (p.fov / 2.0).tan();
    for (name, at) in moments {
        let q = view.transform_point3(*at);
        let (x, y) = (q.x / (-q.z * tan * size.x / size.y), q.y / (-q.z * tan));
        let k = points(p.fov, pane.y, -q.z);
        let (r, edge) = drawn(radius, k);
        let wide = 2.0 * (r + edge) * k;
        println!("{name}: {wide:.1} puntos a {:.1} m, en ({x:.2}, {y:.2})", -q.z);
        assert!(q.z < 0.0 && x.abs() < 0.97 && y.abs() < 0.97, "{name}: fuera de plano, en ({x:.2}, {y:.2})");
        assert!(wide >= LEAST - 1e-2, "{name}: {wide}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_never_smaller_than_it_should() {
        for fov in [0.33, 0.6, 0.9] {
            for depth in [0.5, 4.0, 12.0, 35.0, 120.0] {
                for tall in [0.5, 1.0] {
                    let k = points(fov, tall, depth);
                    for radius in [0.026, 0.06, 0.105] {
                        let (r, edge) = drawn(radius, k);
                        assert!(2.0 * (r + edge) * k >= LEAST - 1e-2 && r >= radius && edge * k >= EDGE - 1e-3);
                        // Y solo se agranda lo que hace falta.
                        assert!(r == radius || 2.0 * (r + edge) * k < LEAST + 1e-2);
                    }
                }
            }
        }
    }

    /// Sea como sea el fondo, de negro a blanco, o el relleno o el filo se despegan de él.
    #[test]
    fn it_stands_out_over_anything() {
        let light = |c: Color| c.to_linear().luminance();
        let contrast = |a: f32, b: f32| (a.max(b) + 0.05) / (a.min(b) + 0.05);
        for ball in [crate::sports::tennis::scene::BALL, crate::sports::table_tennis::scene::BALL, hex(0xfaf6ea)] {
            for k in 0..=100 {
                let back = k as f32 / 100.0;
                let best = contrast(light(ball), back).max(contrast(light(INK), back));
                assert!(best > 2.5, "sobre un fondo de {back}: {best}");
            }
        }
    }

    #[test]
    fn a_bigger_ball_does_not_sink() {
        let eye = Vec3::new(1.0, 6.0, 22.0);
        for z in [11.0, 0.0, -12.0] {
            let (at, half) = (Vec3::new(0.0, 0.06, z), 0.22);
            let m = pull(eye, at, at.y, half);
            let near = at + (eye - at).normalize() * m;
            let slope = (eye.y - at.y) / eye.distance(at);
            assert!(near.y - half * (1.0 - slope * slope).sqrt() > -1e-3, "a {z}: {near}");
        }
        // En el aire no hace falta acercarla.
        assert_eq!(pull(eye, Vec3::Y * 3.0, 3.0, 0.22), 0.0);
    }
}
