//! La mira: un aro que se cierra al tensar y deja ver la diana, y la señal de adónde lleva el
//! viento en el nivel fácil.

use bevy::prelude::*;

use crate::geo::*;
use crate::state::Screen;
use crate::ui::scenery::SceneRoot;
use crate::ui::widgets::*;
use crate::ui::world::WorldLabel;

const BOX: f32 = 190.0;

/// Lo que enseña la mira en este instante.
#[derive(Clone, Copy, Debug, Default)]
pub struct Show {
    /// Punto del mundo al que apunta; sin nada, no se ve.
    pub at: Option<Vec3>,
    /// Adónde la lleva el viento.
    pub drift: Option<Vec3>,
    pub draw: f32,
    /// Pulso firme: es el momento de soltar.
    pub calm: bool,
    pub color: Color,
}

#[derive(Component)]
pub struct Reticle;

#[derive(Component)]
pub struct Drift;

/// Pieza de la mira: el aro y sus cuatro marcas.
#[derive(Component, Clone, Copy)]
pub enum Part {
    Ring(bool),
    Tick(usize),
    Dot,
}

fn hidden() -> WorldLabel {
    WorldLabel::point(Vec3::Y * -900.0)
}

pub fn spawn(commands: &mut Commands) {
    let root = (Node { width: px(BOX), height: px(BOX), position_type: PositionType::Absolute, ..default() }, GlobalZIndex(6), Visibility::Hidden, SceneRoot, DespawnOnExit(Screen::Match));
    commands.spawn((root, hidden(), Reticle)).with_children(|p| {
        // Cada trazo claro lleva debajo otro oscuro, para que se vea sobre cualquier fondo.
        for dark in [true, false] {
            p.spawn((Node { border: UiRect::all(px(if dark { 7.0 } else { 3.0 })), border_radius: BorderRadius::MAX, ..at(0.0, 0.0, BOX, BOX) }, BorderColor::all(if dark { alpha(NIGHT, 0.5) } else { Color::WHITE }), Part::Ring(dark)));
        }
        for k in 0..4 {
            p.spawn((at(0.0, 0.0, 4.0, 4.0), BackgroundColor(Color::WHITE), Part::Tick(k)));
        }
        p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, ..at(BOX / 2.0 - 5.0, BOX / 2.0 - 5.0, 10.0, 10.0) }, BackgroundColor(Color::WHITE), BorderColor::all(alpha(NIGHT, 0.7)), Part::Dot));
    });
    let small = Node { width: px(22.0), height: px(22.0), border: UiRect::all(px(4.0)), border_radius: BorderRadius::MAX, position_type: PositionType::Absolute, ..default() };
    commands.spawn((small, BorderColor::all(hex(0x19d3c5)), BackgroundColor(alpha(NIGHT, 0.35)), GlobalZIndex(5), Visibility::Hidden, SceneRoot, DespawnOnExit(Screen::Match), hidden(), Drift));
}

type Labels<'w, 's, A, B> = Query<'w, 's, &'static mut WorldLabel, (With<A>, Without<B>)>;

/// Coloca y dibuja la mira. Va aparte del juego para que también se guarde al acabar el turno.
pub fn draw(show: Option<Res<Sight>>, mut main: Labels<Reticle, Drift>, mut drift: Labels<Drift, Reticle>, mut parts: Query<(&Part, &mut Node, Option<&mut BackgroundColor>, Option<&mut BorderColor>)>, time: Res<Time>, mut size: Local<f32>) {
    let Some(show) = show.map(|s| s.0) else { return };
    let far = Vec3::Y * -900.0;
    main.iter_mut().for_each(|mut l| l.at = show.at.unwrap_or(far));
    drift.iter_mut().for_each(|mut l| l.at = show.drift.filter(|_| show.at.is_some()).unwrap_or(far));
    if show.at.is_none() {
        return;
    }
    // De 82 a 26 píxeles de radio al tensar; firme, late despacio.
    let beat = if show.calm { 1.5 * (time.elapsed_secs() * 7.0).sin() } else { 0.0 };
    let want = 82.0 - 56.0 * show.draw + beat;
    *size += (want - *size) * (1.0 - (-22.0 * time.delta_secs()).exp());
    let (r, mid) = (size.clamp(20.0, 90.0), BOX / 2.0);
    let c = if show.calm { hex(0x5dff8f) } else { show.color };
    for (part, mut n, fill, edge) in &mut parts {
        match *part {
            Part::Ring(dark) => {
                let r = if dark { r + 2.0 } else { r };
                (n.left, n.top, n.width, n.height) = (px(mid - r), px(mid - r), px(r * 2.0), px(r * 2.0));
                if let (false, Some(mut e)) = (dark, edge) {
                    *e = BorderColor::all(c);
                }
            }
            Part::Tick(k) => {
                let d = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y][k];
                let (at, half) = (Vec2::splat(mid) + d * (r + 8.0), Vec2::splat(2.0) + d.abs() * 5.0);
                (n.left, n.top, n.width, n.height) = (px(at.x - half.x), px(at.y - half.y), px(half.x * 2.0), px(half.y * 2.0));
                if let Some(mut f) = fill {
                    f.0 = c;
                }
            }
            Part::Dot => {
                if let Some(mut f) = fill {
                    f.0 = c;
                }
            }
        }
    }
}

/// Lo que hay que enseñar ahora.
#[derive(Resource, Default)]
pub struct Sight(pub Show);
