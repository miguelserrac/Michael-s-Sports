//! El plano del hoyo, visto desde arriba: calle, arena, agua, árboles, bandera y dónde está cada
//! bola. La salida queda abajo.

use bevy::prelude::*;

use super::course::Field;
use super::physics::{Lie, Turf};
use super::scene::smooth;
use crate::geo::*;
use crate::play::replay::Replay;
use crate::state::*;
use crate::textures::Painter;
use crate::ui::canvas;
use crate::ui::scenery::SceneRoot;
use crate::ui::widgets::*;

/// Sitio en el lienzo y tamaño del plano.
const FRAME: [f32; 4] = [1112.0, 92.0, 152.0, 236.0];
const RIM: f32 = 5.0;

/// Paso de la isla al dibujo: de −1 a 1 a lo ancho y a lo alto.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    mid: Vec2,
    ahead: Vec2,
    /// Metros de medio plano a lo alto.
    half: f32,
}

impl Plan {
    pub fn new(f: &Field) -> Self {
        let (a, b) = (f.tee.xz(), f.cup.xz());
        Self { mid: (a + b) / 2.0, ahead: (b - a).normalize(), half: a.distance(b) / 2.0 + 17.0 }
    }

    fn right(&self) -> Vec2 {
        Vec2::new(-self.ahead.y, self.ahead.x)
    }

    /// Ancho del plano respecto a su alto.
    fn slim() -> f32 {
        (FRAME[2] - RIM * 2.0) / (FRAME[3] - RIM * 2.0)
    }

    /// De 0 a 1 desde la esquina de arriba a la izquierda.
    pub fn spot(&self, p: Vec3) -> Vec2 {
        let d = (p.xz() - self.mid) / self.half;
        let q = Vec2::new(d.dot(self.right()) / Self::slim(), d.dot(self.ahead)).clamp(Vec2::splat(-0.94), Vec2::splat(0.94));
        Vec2::new(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5)
    }

    fn ground(&self, q: Vec2) -> Vec2 {
        self.mid + (self.right() * q.x * Self::slim() + self.ahead * q.y) * self.half
    }
}

/// Dibuja el plano de un hoyo.
pub fn picture(f: &Field) -> Image {
    let plan = Plan::new(f);
    let mut p = Painter::sized(192, Vec2::ONE, Color::WHITE);
    p.tint(|q| {
        let at = plan.ground(q);
        let c = match f.lie(at) {
            Lie::Water => hex(0x35b6d6),
            Lie::Sand => hex(0xf7e3ae),
            Lie::Green => hex(0xa9ec7c),
            Lie::Tee => hex(0xb6e88a),
            Lie::Fairway => hex(0x86cc56),
            Lie::Path => hex(0xcdb48a),
            Lie::Rough => hex(0x4f9d43),
        };
        // La luz viene de arriba a la izquierda, para que se lean los bancales.
        let n = f.normal(at);
        let lit = 1.0 + 1.6 * (n.xz().dot(plan.ahead) * 0.7 - n.xz().dot(plan.right()) * 0.7);
        (c.to_srgba().to_vec3() * lit.clamp(0.6, 1.25)).min(Vec3::ONE)
    });
    for t in f.trees() {
        let d = (t.foot.xz() - plan.mid) / plan.half;
        let q = Vec2::new(d.dot(plan.right()) / Plan::slim(), d.dot(plan.ahead));
        let r = t.radius * 0.8 / plan.half;
        p.ellipse(q - Vec2::new(0.01, 0.012), Vec2::new(r / Plan::slim(), r) * 1.08, hex(0x24602f)).ellipse(q, Vec2::new(r / Plan::slim(), r), hex(0x357f3b));
    }
    p.image()
}

/// Lo que enseña el plano ahora mismo.
#[derive(Resource, Default)]
pub struct Chart {
    pub plan: Option<Plan>,
    pub image: Handle<Image>,
    pub cup: Vec3,
    /// Bolas, en la isla. `None`, no se ve.
    pub balls: [Option<Vec3>; MAX_PLAYERS],
    pub turn: Option<usize>,
    /// De la bola a donde pararía.
    pub line: Option<(Vec3, Vec3)>,
    pub shown: bool,
}

#[derive(Component, Clone, Copy)]
pub enum Part {
    Root,
    Picture,
    Cup,
    Dot(usize),
    Line,
}

pub fn spawn(commands: &mut Commands) {
    let e = canvas(commands, 6, |p| {
        let [x, y, w, h] = FRAME;
        p.spawn((Node { border: UiRect::all(px(RIM)), border_radius: BorderRadius::all(px(26.0)), overflow: Overflow::clip(), ..at(x, y, w, h) }, BorderColor::all(Color::WHITE), BackgroundColor(hex(0x4f9d43)), raised(hex(0x2f8f5a), 0.8), Part::Root, Visibility::Hidden)).with_children(|p| {
            let (w, h) = (w - RIM * 2.0, h - RIM * 2.0);
            p.spawn((Node { border_radius: BorderRadius::all(px(21.0)), ..at(0.0, 0.0, w, h) }, ImageNode::default(), Part::Picture));
            p.spawn((Node { border_radius: BorderRadius::MAX, ..at(0.0, 0.0, 4.0, 4.0) }, BackgroundColor(alpha(Color::WHITE, 0.9)), UiTransform::IDENTITY, Part::Line));
            // Banderín: mástil y tela.
            p.spawn((at(0.0, 0.0, 16.0, 20.0), Part::Cup)).with_children(|p| {
                p.spawn((at(1.0, 0.0, 3.0, 20.0), BackgroundColor(Color::WHITE)));
                p.spawn((Node { border_radius: BorderRadius::right(px(4.0)), ..at(4.0, 0.0, 12.0, 9.0) }, BackgroundColor(hex(0xff4f45))));
            });
            for i in 0..MAX_PLAYERS {
                p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, ..at(0.0, 0.0, 13.0, 13.0) }, BorderColor::all(Color::WHITE), BackgroundColor(PLAYER_COLORS[i]), Visibility::Hidden, Part::Dot(i)));
            }
        });
    });
    commands.entity(e).insert((SceneRoot, DespawnOnExit(Screen::Match)));
}

type Bits<'a> = (&'a Part, &'a mut Node, &'a mut Visibility, Option<&'a mut ImageNode>, Option<&'a mut UiTransform>);

pub fn draw(chart: Option<Res<Chart>>, replay: Res<Replay>, time: Res<Time>, mut parts: Query<Bits>) {
    let Some(c) = chart else { return };
    let (w, h) = (FRAME[2] - RIM * 2.0, FRAME[3] - RIM * 2.0);
    let Some(plan) = c.plan else { return };
    let put = |n: &mut Node, p: Vec2, half: Vec2| {
        let (l, t) = (px(p.x * w - half.x), px(p.y * h - half.y));
        if n.left != l || n.top != t {
            (n.left, n.top) = (l, t);
        }
    };
    for (part, mut n, mut vis, image, turn) in &mut parts {
        let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
        match *part {
            Part::Root => { vis.set_if_neq(show(c.shown && !replay.active())); }
            Part::Picture => {
                if let Some(mut i) = image.filter(|i| i.image != c.image) {
                    i.image = c.image.clone();
                }
            }
            Part::Cup => put(&mut n, plan.spot(c.cup), vec2(2.0, 19.0)),
            Part::Dot(i) => {
                let on = c.balls[i].is_some();
                vis.set_if_neq(show(on));
                if let Some(p) = c.balls[i] {
                    // La del turno late.
                    let r = if c.turn == Some(i) { 8.0 + 1.6 * smooth(-1.0, 1.0, (time.elapsed_secs() * 5.0).sin()) } else { 6.0 };
                    let side = px((r * 2.0f32).round());
                    if n.width != side {
                        (n.width, n.height) = (side, side);
                    }
                    put(&mut n, plan.spot(p), Vec2::splat(r));
                }
            }
            Part::Line => {
                vis.set_if_neq(show(c.line.is_some()));
                if let (Some((a, b)), Some(mut t)) = (c.line, turn) {
                    let (a, b) = (plan.spot(a) * vec2(w, h), plan.spot(b) * vec2(w, h));
                    let (mid, d) = ((a + b) / 2.0, b - a);
                    let long = d.length().max(1.0);
                    (n.left, n.top, n.width, n.height) = (px(mid.x - long / 2.0), px(mid.y - 1.5), px(long), px(3.0));
                    t.rotation = Rot2::radians(d.y.atan2(d.x));
                }
            }
        }
    }
}
