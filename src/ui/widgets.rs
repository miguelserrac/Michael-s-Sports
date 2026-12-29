//! Piezas de interfaz: botones de cristal pulido con bisel de plata, tarjetas y paneles.
//! Todo se diseña sobre un lienzo de 1280×720 que `UiScale` adapta a la ventana.
//!
//! El acabado se decide aquí una sola vez. Los botones, las cabeceras y las tarjetas llevan su
//! reflejo en forma de pastilla (`reflect`); todo lo que lleva `soft_shadow` o `dark_glass`
//! —placas, fichas, marcadores— recibe el brillo y el bisel al nacer (`Sheen`).

use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;

use crate::geo::{darken, hex, lighten, mix};
use crate::kit::BOLD;
use crate::state::PLAYER_COLORS;
use crate::booth::Photos;
use crate::ui::anim::Surf;
use crate::ui::icons::Icon;
use crate::ui::nav::{Focusable, Spring};
use crate::ui::UiAction;

pub const CANVAS: Vec2 = Vec2::new(1280.0, 720.0);

pub const PINK: Color = hex(0xef3e7f);
/// Violeta casi negro: cristal oscuro y textos sobre fondos claros de color.
pub const PLUM: Color = hex(0x32285c);
pub const INK: Color = hex(0x242a45);
pub const CORAL: Color = hex(0xfa6a63);
pub const AMBER: Color = hex(0xf5962a);
pub const MINT: Color = hex(0x27b183);
pub const TEAL: Color = hex(0x14b5ac);
pub const SKY: Color = hex(0x2c84f2);
pub const VIOLET: Color = hex(0x7857ea);
pub const GOLD: Color = hex(0xf6b21b);
pub const GREY: Color = hex(0x8d95ac);
/// Cristal oscuro del marcador en partida.
pub const NIGHT: Color = hex(0x151a33);
/// Filo de luz de los paneles.
pub const RIM: f32 = 2.0;
/// Bisel de plata de botones, tarjetas y ventanas. Es siempre el mismo, elegido o no: si
/// cambiara, bailaría lo de dentro.
pub const BEVEL: f32 = 3.0;

pub type Ui<'a> = ChildSpawnerCommands<'a>;

pub fn alpha(c: Color, a: f32) -> Color {
    c.with_alpha(a)
}

pub fn vertical(top: Color, bottom: Color) -> BackgroundGradient {
    BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::auto(top), ColorStop::auto(bottom)]))
}

// ---------------------------------------------------------------- Cristal y bisel

/// Sombra suave de una pieza que flota, con el brillo y el bisel de la casa.
pub fn soft_shadow(a: f32) -> (BoxShadow, Sheen) {
    let shade = |a: f32, y: f32, spread: f32, blur: f32| ShadowStyle { color: Color::srgba(0.09, 0.1, 0.27, a), x_offset: px(0.0), y_offset: px(y), spread_radius: px(spread), blur_radius: px(blur) };
    (BoxShadow(vec![shade(a * 0.75, 7.0, -1.0, 18.0), shade(a * 0.7, 1.0, 0.5, 3.0)]), Sheen)
}

/// Fondo y borde de un panel de cristal oscuro, para lo que va sobre la partida.
pub fn dark_glass(a: f32) -> impl Bundle {
    (BackgroundColor(alpha(NIGHT, a)), BorderColor::all(alpha(hex(0x8e9ccf), 0.55)), soft_shadow(0.4))
}

/// Pinta encima del fondo un reflejo que se corta a media altura, como en un cristal pulido, y
/// encima del borde un bisel con la luz arriba y la sombra abajo. Deja los colores que haya.
#[derive(Component, Clone, Copy, Default)]
#[component(on_add = polish)]
pub struct Sheen;

fn polish(mut world: DeferredWorld, at: HookContext) {
    let e = world.entity(at.entity);
    // En lo bajo el reflejo llega a la mitad; en lo alto se queda en una franja de arriba.
    let cut = match e.get::<Node>().map(|n| n.height) {
        Some(Val::Px(h)) => (h * 0.48).min(30.0),
        _ => 16.0,
    };
    let base = e.get::<BackgroundColor>().map_or(Color::WHITE, |b| b.0);
    // Sobre blanco un reflejo blanco no se ve: ahí el volumen lo da la sombra de abajo.
    let pale = base.to_linear().luminance() > 0.7;
    let (top, low, foot) = if pale { (0.9, 0.5, 0.1) } else { (0.36, 0.1, 0.16) };
    let mut layers = e.get::<BackgroundGradient>().cloned().unwrap_or_default();
    let white = |a: f32| alpha(Color::WHITE, a);
    layers.0.push(LinearGradient::to_bottom(vec![ColorStop::percent(alpha(hex(0x1a2050), 0.0), 45.0), ColorStop::percent(alpha(hex(0x1a2050), foot), 100.0)]).into());
    layers.0.push(LinearGradient::to_bottom(vec![ColorStop::px(white(top), 0.0), ColorStop::px(white(low), cut), ColorStop::px(white(0.0), cut + 1.0)]).into());
    let bordered = e.get::<BorderGradient>().is_none();
    let mut commands = world.commands();
    let mut e = commands.entity(at.entity);
    e.insert(layers);
    if bordered {
        e.insert(BorderGradient::from(LinearGradient::to_bottom(vec![
            ColorStop::percent(white(0.75), 0.0), ColorStop::percent(white(0.15), 45.0), ColorStop::percent(alpha(hex(0x1a2050), 0.28), 100.0),
        ])));
    }
}

/// Cuerpo de un botón o de una cabecera: claro arriba, intenso abajo y un hilo de luz al pie.
pub fn jelly(c: Color) -> BackgroundGradient {
    let stop = |c: Color, at: f32| ColorStop::percent(c, at);
    BackgroundGradient::from(LinearGradient::to_bottom(vec![
        stop(lighten(c, 0.3), 0.0), stop(lighten(c, 0.06), 44.0), stop(darken(c, 0.05), 56.0), stop(darken(c, 0.15), 90.0), stop(lighten(c, 0.1), 100.0),
    ]))
}

/// Bisel de plata: luz, metal, sombra y otra vez luz. Con `gold`, el de lo elegido.
pub fn bevel(gold: bool) -> BorderGradient {
    let c = if gold { [0xfffbe0, 0xffd95a, 0xe39a12, 0xfff0ae] } else { [0xffffff, 0xe6ebf7, 0x9fabc9, 0xf4f7ff] };
    BorderGradient::from(LinearGradient::to_bottom(c.into_iter().zip([0.0, 38.0, 82.0, 100.0]).map(|(c, at)| ColorStop::percent(hex(c), at)).collect()))
}

/// Sombra de una pieza en relieve: un filo oscuro pegado, el tono de la pieza y, debajo, aire.
pub fn raised(c: Color, a: f32) -> BoxShadow {
    let shade = |color: Color, y: f32, spread: f32, blur: f32| ShadowStyle { color, x_offset: px(0.0), y_offset: px(y), spread_radius: px(spread), blur_radius: px(blur) };
    let deep = darken(c, 0.5);
    BoxShadow(vec![shade(alpha(deep, 0.42 * a), 9.0, -2.0, 20.0), shade(alpha(deep, 0.5 * a), 3.0, 0.0, 5.0), shade(alpha(deep, 0.55 * a), 0.5, 1.0, 1.5)])
}

/// Hueco hundido: la sombra cae dentro, desde el borde de arriba.
pub fn well(c: Color) -> impl Bundle {
    let shade = |a: f32| alpha(hex(0x1a2050), a);
    (
        BackgroundColor(c),
        BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::px(shade(0.2), 0.0), ColorStop::px(shade(0.05), 6.0), ColorStop::px(shade(0.0), 14.0)])),
        BorderColor::all(alpha(Color::WHITE, 0.8)),
        BorderGradient::from(LinearGradient::to_bottom(vec![ColorStop::percent(shade(0.34), 0.0), ColorStop::percent(alpha(Color::WHITE, 0.95), 100.0)])),
    )
}

/// Reflejo en pastilla sobre la mitad de arriba. Va antes que el texto: lo que se añada
/// después queda por encima.
pub fn reflect(p: &mut Ui, radius: BorderRadius, height: Val, a: f32) {
    let white = |a: f32| alpha(Color::WHITE, a);
    p.spawn((
        Node { position_type: PositionType::Absolute, left: px(3.0), right: px(3.0), top: px(1.5), height, border_radius: radius, ..default() },
        BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::auto(white(0.72 * a)), ColorStop::auto(white(0.12 * a))])),
    ));
}

/// Destello que cruza la pieza cuando recibe el foco. `nav::glints` lo mueve.
pub fn glint(p: &mut Ui, radius: f32) {
    p.spawn((
        super::nav::Glint,
        Node { position_type: PositionType::Absolute, left: px(0.0), right: px(0.0), top: px(0.0), bottom: px(0.0), border_radius: BorderRadius::all(px(radius)), ..default() },
        BackgroundGradient::default(),
    ));
}

/// Lo que comparte todo lo que se enfoca y se pulsa.
pub fn springy(action: UiAction) -> impl Bundle {
    (Spring::default(), Outline::new(px(4.0), px(2.0), Color::NONE), Focusable::new(action), Interaction::None)
}

/// Texto que se lee sobre un color: blanco, o tinta si el fondo es muy claro.
pub fn on(c: Color) -> Color {
    if c.to_linear().luminance() > 0.62 { INK } else { Color::WHITE }
}

/// Nodo absoluto en coordenadas del lienzo.
pub fn at(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(x),
        top: px(y),
        width: px(w),
        height: px(h),
        ..default()
    }
}

pub fn centered(mut n: Node) -> Node {
    n.align_items = AlignItems::Center;
    n.justify_content = JustifyContent::Center;
    n
}

pub fn font(size: f32) -> TextFont {
    TextFont { weight: FontWeight(500), ..TextFont::from_font_size(size) }
}

/// Los dos pesos son de la misma familia, y el motor de texto escoge entre ellos por el peso
/// que se le pide, no por el archivo: hay que decírselo.
pub fn bold(size: f32) -> TextFont {
    TextFont { font: BOLD, weight: FontWeight(800), ..TextFont::from_font_size(size) }
}

pub fn label(p: &mut Ui, text: impl Into<String>, size: f32, color: Color) {
    p.spawn((
        Text::new(text),
        bold(size),
        TextColor(color),
        TextLayout::new_with_justify(Justify::Center),
    ));
}

pub fn paragraph(p: &mut Ui, text: impl Into<String>, size: f32, color: Color, width: f32) {
    p.spawn((
        Text::new(text),
        font(size),
        TextColor(color),
        Node { width: px(width), ..default() },
    ));
}

/// Texto destacado. Los títulos van limpios; el contorno se guarda para lo que flota sobre el
/// 3D y tiene que leerse encima de cualquier cosa.
#[derive(Clone, Copy)]
pub struct Stroke {
    pub size: f32,
    pub fill: Color,
    pub outline: Color,
    pub width: f32,
    pub shadow: Option<Color>,
}

impl Stroke {
    /// Título sobre un panel claro.
    pub fn title(size: f32, fill: Color) -> Self {
        Self { size, fill, outline: Color::WHITE, width: 0.0, shadow: None }
    }

    /// Texto blanco sobre un botón o una cabecera de color.
    pub fn light(size: f32, shade: Color) -> Self {
        Self { size, fill: Color::WHITE, outline: shade, width: 0.0, shadow: Some(alpha(shade, 0.35)) }
    }

    /// Rótulo enorme sobre la partida: blanco, con filo del color y sombra.
    pub fn hero(size: f32, color: Color) -> Self {
        Self { size, fill: Color::WHITE, outline: darken(color, 0.12), width: size * 0.055, shadow: Some(alpha(NIGHT, 0.55)) }
    }
}

pub fn stroked(p: &mut Ui, text: &str, s: Stroke) {
    stroked_in(p, text, s, None);
}

/// `max_width` permite que el texto salte de línea dentro de una tarjeta.
pub fn stroked_in(p: &mut Ui, text: &str, s: Stroke, max_width: Option<f32>) {
    let piece = |x: f32, y: f32, color: Color, flow: bool| {
        (
            Text::new(text),
            bold(s.size),
            TextColor(color),
            TextLayout::new_with_justify(Justify::Center),
            Node {
                position_type: if flow { PositionType::Relative } else { PositionType::Absolute },
                left: px(x),
                top: px(y),
                max_width: max_width.map_or(Val::Auto, px),
                ..default()
            },
        )
    };
    let drop = Vec2::new(0.0, (s.size * 0.045).max(1.0) + s.width);
    p.spawn(Node { flex_shrink: 0.0, justify_content: JustifyContent::Center, ..default() }).with_children(|p| {
        if s.width > 0.0 {
            for i in 0..8 {
                let d = Vec2::from_angle(i as f32 / 8.0 * std::f32::consts::TAU) * s.width;
                let mut e = p.spawn(piece(d.x, d.y, s.outline, false));
                if i == 2 && let Some(color) = s.shadow {
                    e.insert(TextShadow { offset: drop, color });
                }
            }
        }
        let mut e = p.spawn(piece(0.0, 0.0, s.fill, true));
        if s.width == 0.0 && let Some(color) = s.shadow {
            e.insert(TextShadow { offset: drop, color });
        }
    });
}

/// Icono del fotomatón (`Photos::icon`) teñido de un color.
pub fn glyph(p: &mut Ui, s: f32, image: Handle<Image>, color: Color) {
    p.spawn((Node { width: px(s), height: px(s), flex_shrink: 0.0, ..default() }, ImageNode { color, ..ImageNode::new(image) }));
}

/// Texto de una línea dentro de su hueco: encoge o se acorta para no salirse.
pub fn line(p: &mut Ui, r: [f32; 4], text: &str, size: f32, color: Color, justify: JustifyContent) {
    let (t, size) = fit(text, r[2], size);
    p.spawn(Node { align_items: AlignItems::Center, justify_content: justify, ..at(r[0], r[1], r[2], r[3]) }).with_children(|p| label(p, t, size, color));
}

/// Medallón redondo de un color con su icono en blanco.
pub fn medallion(p: &mut Ui, x: f32, y: f32, s: f32, image: Handle<Image>, color: Color) {
    p.spawn((
        Node { border: UiRect::all(px((s * 0.06).max(2.0))), border_radius: BorderRadius::MAX, ..centered(at(x, y, s, s)) },
        jelly(color),
        BorderColor::all(Color::WHITE),
        BoxShadow::new(alpha(darken(color, 0.55), 0.45), px(0.0), px(s * 0.05), px(0.0), px(s * 0.12)),
    ))
    .with_children(|p| glyph(p, s * 0.64, image, Color::WHITE));
}

/// Frase suelta sobre su cristal: se lee pase lo que pase detrás.
pub fn note(p: &mut Ui, r: [f32; 4], text: &str, size: f32) {
    p.spawn((
        Node { border: UiRect::all(px(RIM)), border_radius: BorderRadius::all(px(r[3].min(48.0) / 2.0)), ..centered(at(r[0], r[1], r[2], r[3])) },
        BackgroundColor(alpha(Color::WHITE, 0.92)),
        BorderColor::all(Color::WHITE),
        soft_shadow(0.25),
    ))
    .with_children(|p| {
        if r[3] > 56.0 {
            p.spawn((Text::new(text), bold(size), TextColor(INK), TextLayout::new_with_justify(Justify::Center), Node { max_width: px(r[2] - 44.0), ..default() }));
        } else {
            let (t, size) = fit(text, r[2] - 40.0, size);
            label(p, t, size, INK);
        }
    });
}

/// Lo que ocupa a lo ancho, más o menos, un texto en la letra gruesa.
pub fn breadth(text: &str, size: f32) -> f32 {
    text.chars().map(|c| match c {
        'i' | 'l' | 'j' | '.' | ',' | ':' | ' ' | '\'' | '!' | '1' | 'í' => 0.32,
        'm' | 'w' | 'M' | 'W' => 0.86,
        c if c.is_uppercase() => 0.68,
        _ => 0.56,
    }).sum::<f32>() * size
}

/// Hace que un texto quepa en `w`: primero encoge la letra hasta 20 y, si no basta, lo acorta.
pub fn fit(text: &str, w: f32, size: f32) -> (String, f32) {
    let size = (size * (w / breadth(text, size)).min(1.0)).max(size.min(20.0));
    if breadth(text, size) <= w + 1.0 {
        return (text.into(), size);
    }
    let mut t: String = text.into();
    while t.chars().count() > 1 && breadth(&t, size) + size * 0.7 > w {
        t.pop();
    }
    (t.trim_end().to_string() + "…", size)
}

/// Ficha pequeña con un dato: jugadores, minutos, ronda…
pub fn chip(p: &mut Ui, text: impl Into<String>, size: f32, back: Color, ink: Color) {
    p.spawn((
        Node { padding: UiRect::axes(px(size * 0.62), px(size * 0.2)), border: UiRect::all(px(1.5)), border_radius: BorderRadius::MAX, flex_shrink: 0.0, ..centered(Node::default()) },
        BackgroundColor(back),
        BorderColor::all(alpha(Color::WHITE, 0.5)),
        Sheen,
    ))
    .with_children(|p| label(p, text, size, ink));
}

#[derive(Clone)]
pub struct Btn {
    pub text: String,
    pub size: f32,
    pub color: Color,
    pub radius: f32,
    pub action: UiAction,
    pub node: Node,
    /// Resaltado permanente de opción elegida.
    pub selected: bool,
    pub enabled: bool,
    /// Apagado con candado: hay que ganárselo.
    pub locked: bool,
    pub icon: Option<Handle<Image>>,
}

pub fn btn(text: impl Into<String>, color: Color, action: UiAction, node: Node) -> Btn {
    Btn { text: text.into(), size: 26.0, color, radius: 16.0, action, node, selected: false, enabled: true, locked: false, icon: None }
}

impl Btn {
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    pub fn round(mut self) -> Self {
        self.radius = 20.0;
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }
    pub fn selected(mut self, s: bool) -> Self {
        self.selected = s;
        self
    }
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }
    /// Con un icono delante del texto.
    pub fn icon(mut self, image: Handle<Image>) -> Self {
        self.icon = Some(image);
        self
    }
    pub fn locked(mut self, l: bool) -> Self {
        (self.locked, self.enabled) = (l, self.enabled && !l);
        self
    }

    pub fn spawn(self, p: &mut Ui) {
        let color = if self.enabled { self.color } else { mix(GREY, Color::WHITE, 0.35) };
        let node = Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(self.radius)), column_gap: px(10.0), ..centered(self.node.clone()) };
        let mut shadow = raised(color, if self.enabled { 1.0 } else { 0.35 });
        if self.selected {
            // Lo elegido lleva el bisel de oro y un halo de luz.
            shadow.0.insert(0, ShadowStyle { color: hex(0xffd44a), x_offset: px(0.0), y_offset: px(0.0), spread_radius: px(3.0), blur_radius: px(9.0) });
        }
        let mut e = p.spawn((node, jelly(color), BorderColor::all(Color::WHITE), bevel(self.selected), shadow, Spring::default(), Outline::new(px(4.0), px(2.0), Color::NONE)));
        if self.enabled {
            e.insert((Focusable::new(self.action), Interaction::None));
        }
        let inner = (self.radius - BEVEL).max(4.0);
        e.with_children(|p| {
            reflect(p, BorderRadius::all(px(inner - 1.0)), percent(47.0), if self.enabled { 0.72 } else { 0.5 });
            if self.locked {
                padlock(p, self.size * 0.9, Color::WHITE);
            }
            if let Some(image) = self.icon {
                glyph(p, self.size * 1.35, image, on(color));
            }
            if !self.text.is_empty() {
                let s = Stroke::light(self.size, darken(color, 0.5));
                stroked(p, &self.text, if on(color) == INK { Stroke { fill: INK, shadow: None, ..s } } else { s });
            }
            glint(p, inner);
        });
    }
}

/// Candado: asa y cuerpo con su ojo.
pub fn padlock(p: &mut Ui, s: f32, color: Color) {
    p.spawn(Node { width: px(s * 0.9), height: px(s * 1.1), flex_shrink: 0.0, ..default() }).with_children(|p| {
        p.spawn((Node { border: UiRect::all(px(s * 0.14)), border_radius: BorderRadius::MAX, ..at(s * 0.17, 0.0, s * 0.56, s * 0.8) }, BorderColor::all(color)));
        p.spawn((Node { border_radius: BorderRadius::all(px(s * 0.14)), ..at(0.0, s * 0.44, s * 0.9, s * 0.64) }, BackgroundColor(color)));
        p.spawn((Node { border_radius: BorderRadius::MAX, ..at(s * 0.37, s * 0.62, s * 0.16, s * 0.28) }, BackgroundColor(hex(0x6d7492))));
    });
}

/// Cristal claro de ventanas y placas grandes.
pub fn pearl(a: f32) -> BackgroundGradient {
    BackgroundGradient::from(LinearGradient::to_bottom(vec![
        ColorStop::px(alpha(Color::WHITE, a), 0.0), ColorStop::px(alpha(hex(0xf3f6ff), a), 58.0), ColorStop::px(alpha(hex(0xe9eefc), a), 59.0), ColorStop::percent(alpha(hex(0xfafbff), a), 100.0),
    ]))
}

/// Pastilla de cristal con flecha para volver. `x` e `y` son la esquina de su hueco de 108.
pub fn back_button(p: &mut Ui, x: f32, y: f32, action: UiAction) {
    let node = Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::MAX, ..at(x - 14.0, y + 32.0, 142.0, 58.0) };
    let body = LinearGradient::to_bottom(vec![ColorStop::percent(Color::WHITE, 0.0), ColorStop::percent(hex(0xeff3ff), 48.0), ColorStop::percent(hex(0xd6def4), 52.0), ColorStop::percent(hex(0xf3f6ff), 100.0)]);
    p.spawn((node, BackgroundGradient::from(body), BorderColor::all(Color::WHITE), bevel(false), raised(VIOLET, 0.7), springy(action))).with_children(|p| {
        // Punta hecha con dos barras giradas.
        for (y, a) in [(-4.6f32, -0.78f32), (4.6, 0.78)] {
            p.spawn((
                Node { border_radius: BorderRadius::MAX, ..at(19.0, 23.5 + y, 17.0, 5.0) },
                BackgroundColor(PLUM),
                UiTransform::from_rotation(Rot2::radians(a)),
            ));
        }
        p.spawn(Node { align_items: AlignItems::Center, ..at(47.0, 0.0, 90.0, 52.0) }).with_children(|p| label(p, "Volver", 23.0, PLUM));
        glint(p, 26.0);
    });
}

/// Ventana: cristal claro casi opaco, con doble bisel.
pub fn window(p: &mut Ui, x: f32, y: f32, w: f32, h: f32, body: impl FnOnce(&mut Ui)) {
    p.spawn((
        Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(26.0)), ..at(x, y, w, h) },
        pearl(0.975),
        BorderColor::all(Color::WHITE),
        bevel(false),
        BoxShadow(vec![
            ShadowStyle { color: Color::srgba(0.07, 0.08, 0.24, 0.42), x_offset: px(0.0), y_offset: px(16.0), spread_radius: px(-4.0), blur_radius: px(40.0) },
            ShadowStyle { color: Color::srgba(0.1, 0.11, 0.32, 0.5), x_offset: px(0.0), y_offset: px(1.0), spread_radius: px(1.0), blur_radius: px(3.0) },
        ]),
        Spring::pop(0.0),
    ))
    .with_children(|p| {
        // Segundo filo, por dentro: da grosor al cristal.
        p.spawn((
            Node { position_type: PositionType::Absolute, left: px(3.0), right: px(3.0), top: px(3.0), bottom: px(3.0), border: UiRect::all(px(1.5)), border_radius: BorderRadius::all(px(20.0)), ..default() },
            BorderColor::all(alpha(hex(0xb9c4e2), 0.55)),
        ));
        body(p);
    });
}

/// Panel de cristal con cabecera de color (los del menú principal).
pub fn block(p: &mut Ui, r: [f32; 4], color: Color, header: f32, delay: f32, body: impl FnOnce(&mut Ui)) {
    frame(p, r, color, header, Spring::pop(delay), body);
}

/// El mismo panel, que además se pulsa entero.
pub fn block_button(p: &mut Ui, r: [f32; 4], color: Color, header: f32, delay: f32, action: UiAction, body: impl FnOnce(&mut Ui)) {
    let more = (Spring::pop(delay), Outline::new(px(4.0), px(2.0), Color::NONE), Focusable::new(action), Interaction::None);
    frame(p, r, color, header, more, |p| {
        body(p);
        glint(p, 19.0);
    });
}

fn frame(p: &mut Ui, r: [f32; 4], color: Color, header: f32, more: impl Bundle, body: impl FnOnce(&mut Ui)) {
    let [x, y, w, h] = r;
    p.spawn((
        Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(22.0)), ..at(x, y, w, h) },
        vertical(alpha(mix(color, Color::WHITE, 0.62), 0.9), alpha(mix(color, Color::WHITE, 0.88), 0.86)),
        BorderColor::all(Color::WHITE),
        bevel(false),
        raised(mix(color, VIOLET, 0.4), 0.75),
        more,
    ))
    .with_children(|p| {
        let inner = w - 2.0 * BEVEL;
        p.spawn((
            Node { border: UiRect::bottom(px(2.0)), border_radius: BorderRadius::px(19.0, 19.0, 0.0, 0.0), ..at(0.0, 0.0, inner, header) },
            jelly(color),
            BorderColor::all(darken(color, 0.22)),
            // Sombra de la cabecera sobre el panel.
            BoxShadow::new(alpha(darken(color, 0.55), 0.4), px(0.0), px(3.0), px(-3.0), px(7.0)),
        ))
        .with_children(|p| reflect(p, BorderRadius::px(17.0, 17.0, 10.0, 10.0), percent(46.0), 0.6));
        body(p);
    });
}

/// Miniatura del fotomatón que llena justo `w`×`h`: se recorta la propia foto, y no un nodo más
/// grande que asoma, porque el recorte de Bevy es siempre un rectángulo y dejaría picos.
pub fn cover(image: Handle<Image>, w: f32, h: f32) -> ImageNode {
    let full = crate::booth::CARD.as_vec2();
    let k = (full.x / w).min(full.y / h);
    ImageNode { rect: Some(Rect::from_center_size(full / 2.0, Vec2::new(w, h) * k)), image_mode: NodeImageMode::Stretch, ..ImageNode::new(image) }
}

/// Tarjeta con la miniatura 3D a sangre, el título debajo y, si hay, un dato en la esquina.
pub fn card(p: &mut Ui, r: [f32; 4], title: &str, color: Color, image: Handle<Image>, icon: Option<Handle<Image>>, footer: Option<&str>, soon: bool, action: UiAction) {
    let [x, y, w, h] = r;
    let bar = if h > 180.0 { 48.0 } else { 38.0 };
    const ROUND: f32 = 18.0;
    p.spawn((
        Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(ROUND)), ..at(x, y, w, h) },
        BackgroundGradient::from(LinearGradient::to_top(vec![ColorStop::px(hex(0xdfe5f6), 0.0), ColorStop::px(hex(0xf4f6fd), bar * 0.48), ColorStop::px(Color::WHITE, bar * 0.52), ColorStop::px(Color::WHITE, bar)])),
        BorderColor::all(Color::WHITE),
        bevel(false),
        raised(mix(color, VIOLET, 0.35), 0.85),
        springy(action),
    ))
    .with_children(|p| {
        let (iw, ih) = (w - 2.0 * BEVEL, h - 2.0 * BEVEL - bar);
        // Medio punto menos que el hueco interior del bisel: no asoma ni un pico.
        let round = BorderRadius::px(ROUND - BEVEL, ROUND - BEVEL, 0.0, 0.0);
        p.spawn((Node { border_radius: round, ..at(0.0, 0.0, iw, ih) }, BackgroundColor(lighten(color, 0.5)), cover(image, iw, ih)));
        // Cristal sobre la foto: un reflejo arriba que se apaga pronto.
        p.spawn((
            Node { border_radius: BorderRadius::px(ROUND - BEVEL - 2.0, ROUND - BEVEL - 2.0, 12.0, 12.0), ..at(2.0, 1.5, iw - 4.0, ih * 0.34) },
            vertical(alpha(Color::WHITE, 0.4), alpha(Color::WHITE, 0.03)),
        ));
        p.spawn((at(0.0, ih - 1.0, iw, 4.0), vertical(lighten(color, 0.25), darken(color, 0.12))));
        p.spawn(centered(at(0.0, ih + 3.0, iw, bar - 3.0))).with_children(|p| {
            // La letra depende del ancho de la tarjeta, no del título: todas las de una fila van
            // igual, y el título que no cabe ocupa dos líneas.
            let size = (iw * 0.096).clamp(20.0, 25.0);
            p.spawn((
                Text::new(title),
                bold(size),
                TextColor(INK),
                TextLayout::new_with_justify(Justify::Center),
                bevy::text::LineHeight::RelativeToFont(0.96),
                Node { max_width: px(w - 14.0), ..default() },
            ));
        });
        if soon {
            // Aún en obras: la foto se apaga y lleva su cinta.
            p.spawn((Node { border_radius: round, ..at(0.0, 0.0, iw, ih - 1.0) }, BackgroundColor(alpha(hex(0xdfe9f2), 0.42))));
            p.spawn(Node { justify_content: JustifyContent::End, ..at(6.0, ih - 38.0, iw - 12.0, 32.0) }).with_children(|p| chip(p, "Próximamente", 20.0, alpha(NIGHT, 0.8), Color::WHITE));
        }
        if let Some(f) = footer {
            p.spawn(Node { justify_content: JustifyContent::End, ..at(6.0, 6.0, iw - 12.0, 32.0) }).with_children(|p| chip(p, f, 20.0, alpha(Color::WHITE, 0.95), INK));
        }
        if let Some(image) = icon {
            medallion(p, 6.0, 6.0, 46.0, image, color);
        }
        glint(p, ROUND - BEVEL);
    });
}

/// Barra de nivel: un tubo hundido con su líquido. Mide lo mismo valga lo que valga.
pub fn meter(p: &mut Ui, r: [f32; 4], value: f32, color: Color) {
    let [x, y, w, h] = r;
    p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, ..at(x, y, w, h) }, well(hex(0xd9dff0)))).with_children(|p| {
        let (w, h) = (w - 4.0, h - 4.0);
        // Con muy poco, una gota redonda; a cero, nada.
        let fill = if value > 0.0 { value.min(1.0).max(h / w) } else { 0.0 };
        p.spawn((Node { width: percent(fill * 100.0), border_radius: BorderRadius::MAX, ..at(0.0, 0.0, 0.0, h) }, jelly(color)))
            .with_children(|p| reflect(p, BorderRadius::MAX, percent(42.0), 0.8));
    });
}

/// Corazón de caramelo: dos bolas y un rombo.
pub fn heart(p: &mut Ui, x: f32, y: f32, s: f32, c: Color) {
    p.spawn(at(x, y, s, s)).with_children(|p| {
        p.spawn((Node { border_radius: BorderRadius::all(px(s * 0.08)), ..at(s * 0.22, s * 0.24, s * 0.56, s * 0.56) }, BackgroundColor(c), UiTransform::from_rotation(Rot2::radians(std::f32::consts::FRAC_PI_4))));
        for k in [0.0, 1.0] {
            p.spawn((Node { border_radius: BorderRadius::MAX, ..at(s * (0.02 + 0.4 * k), s * 0.04, s * 0.56, s * 0.56) }, BackgroundColor(c)));
        }
        p.spawn((Node { border_radius: BorderRadius::MAX, ..at(s * 0.13, s * 0.13, s * 0.2, s * 0.16) }, BackgroundColor(alpha(Color::WHITE, 0.75)), UiTransform::from_rotation(Rot2::radians(-0.6))));
    });
}

/// Iconito de persona (cabeza y cuerpo).
pub fn person(p: &mut Ui, s: f32, color: Color) {
    p.spawn(Node { width: px(s), height: px(s * 1.3), flex_shrink: 0.0, ..default() }).with_children(|p| {
        p.spawn((
            Node { border_radius: BorderRadius::MAX, ..at(s * 0.12, 0.0, s * 0.76, s * 0.76) },
            BackgroundColor(color),
            ZIndex(1),
        ));
        p.spawn((
            Node {
                border_radius: BorderRadius::px(s * 0.3, s * 0.3, s * 0.08, s * 0.08),
                ..at(s * 0.24, s * 0.66, s * 0.52, s * 0.62)
            },
            BackgroundColor(color),
        ));
    });
}

pub fn people(p: &mut Ui, n: usize, s: f32, color: Color) {
    p.spawn(Node { column_gap: px(s * 0.08), flex_shrink: 0.0, ..default() })
        .with_children(|p| (0..n).for_each(|_| person(p, s, color)));
}

/// Icono de móvil. Encendido lleva el color del jugador en la pantalla.
pub fn phone(p: &mut Ui, w: f32, player: usize, on: bool) {
    let h = w * 1.85;
    p.spawn((
        Node {
            width: px(w),
            height: px(h),
            flex_shrink: 0.0,
            border: UiRect::all(px((w * 0.08).max(2.0))),
            border_radius: BorderRadius::all(px(w * 0.24)),
            ..centered(Node::default())
        },
        BackgroundColor(if on { Color::WHITE } else { hex(0x74757f) }),
        BorderColor::all(hex(0x2e2c36)),
        soft_shadow(0.2),
    ))
    .with_children(|p| {
        let c = PLAYER_COLORS[player];
        p.spawn((
            Node {
                width: Val::Percent(82.0),
                height: Val::Percent(74.0),
                border_radius: BorderRadius::all(px(w * 0.1)),
                ..centered(Node::default())
            },
            if on { vertical(lighten(c, 0.35), c) } else { vertical(hex(0x55565f), hex(0x4a4b54)) },
        ))
        .with_children(|p| {
            label(p, format!("{}", player + 1), w * 0.52, if on { Color::WHITE } else { hex(0x8d8e99) })
        });
    });
}

/// Robotito: marca los sitios que juega la CPU. La fuente incluida no trae emojis.
pub fn robot(p: &mut Ui, s: f32, color: Color) {
    p.spawn(Node { width: px(s), height: px(s), flex_shrink: 0.0, ..default() }).with_children(|p| {
        let part = |p: &mut Ui, r: [f32; 4], round: f32, c: Color| {
            let [x, y, w, h] = r.map(|v| v * s);
            p.spawn((Node { border_radius: BorderRadius::all(px(round * s)), ..at(x, y, w, h) }, BackgroundColor(c)));
        };
        part(p, [0.46, 0.0, 0.08, 0.24], 0.04, color);
        part(p, [0.4, 0.0, 0.2, 0.18], 0.1, hex(0xff5f8a));
        part(p, [0.0, 0.46, 1.0, 0.26], 0.08, darken(color, 0.25));
        part(p, [0.09, 0.22, 0.82, 0.74], 0.2, color);
        part(p, [0.24, 0.4, 0.18, 0.22], 0.1, Color::WHITE);
        part(p, [0.58, 0.4, 0.18, 0.22], 0.1, Color::WHITE);
        part(p, [0.3, 0.74, 0.4, 0.08], 0.04, Color::WHITE);
    });
}

/// Aro con aspa o visto bueno para indicar "listo".
pub fn check(p: &mut Ui, x: f32, y: f32, s: f32) {
    p.spawn((
        Node { border: UiRect::all(px(3.0)), border_radius: BorderRadius::MAX, ..at(x, y, s, s) },
        BackgroundColor(hex(0x2fbf62)),
        BorderColor::all(Color::WHITE),
    ))
    .with_children(|p| {
        let bar = |p: &mut Ui, x: f32, y: f32, w: f32, a: f32| {
            p.spawn((
                Node { border_radius: BorderRadius::MAX, ..at(x * s, y * s, w * s, s * 0.13) },
                BackgroundColor(Color::WHITE),
                UiTransform::from_rotation(Rot2::radians(a)),
            ));
        };
        bar(p, 0.1, 0.47, 0.3, 0.78);
        bar(p, 0.24, 0.38, 0.52, -0.9);
    });
}

/// Retrato redondo de un avatar con aro de color.
pub fn portrait(p: &mut Ui, s: f32, color: Color, image: Handle<Image>) {
    p.spawn((
        Node {
            width: px(s),
            height: px(s),
            flex_shrink: 0.0,
            border: UiRect::all(px((s * 0.05).max(2.0))),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        vertical(lighten(color, 0.55), color),
        BorderColor::all(Color::WHITE),
        soft_shadow(0.22),
    ))
    .with_children(|p| {
        p.spawn((
            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), border_radius: BorderRadius::MAX, ..default() },
            ImageNode::new(image),
        ));
    });
}

/// Color de las cabeceras: el agua de la bahía.
pub const LAGOON: Color = hex(0x0fa3a0);

/// Cabecera de todas las pantallas: una ola turquesa con su espuma, el título y, a la derecha, un
/// dato. Llega hasta el borde de la ventana, sea cual sea su forma. Ocupa hasta la altura 104.
pub fn header(p: &mut Ui, photos: &mut Photos, icon: Icon, title: &str, step: &str) {
    let surf = photos.icon(Icon::Surf);
    let c = LAGOON;
    for (y, color, lap, body) in [(20.0, alpha(lighten(c, 0.42), 0.75), -26.0, false), (13.0, Color::WHITE, 14.0, false), (7.0, c, 14.0, true)] {
        if body {
            p.spawn((at(-800.0, -400.0, 2880.0, 408.0), BackgroundGradient::from(LinearGradient::to_top(vec![ColorStop::px(c, 0.0), ColorStop::px(darken(c, 0.12), 60.0)]))));
        }
        p.spawn((at(-800.0, y, 3040.0, 160.0), ImageNode { color, image_mode: NodeImageMode::Tiled { tile_x: true, tile_y: false, stretch_value: 1.0 }, ..ImageNode::new(surf.clone()) }, UiTransform::default(), Surf { lap: 160.0, speed: lap }));
    }
    p.spawn((at(-800.0, 0.0, 2880.0, 46.0), vertical(alpha(Color::WHITE, 0.2), alpha(Color::WHITE, 0.0))));
    p.spawn((
        Node { border: UiRect::all(px(5.0)), border_radius: BorderRadius::MAX, ..centered(at(52.0, 10.0, 86.0, 86.0)) },
        vertical(Color::WHITE, hex(0xe3f1f1)),
        BorderColor::all(CORAL),
        BoxShadow::new(alpha(darken(c, 0.6), 0.5), px(0.0), px(4.0), px(0.0), px(10.0)),
        Spring::default(),
    ))
    .with_children(|p| glyph(p, 56.0, photos.icon(icon), CORAL));
    let room = if step.is_empty() { 1000.0 } else { 1004.0 - breadth(step, 24.0) - 40.0 };
    let (title, size) = fit(title, room, 44.0);
    p.spawn(Node { align_items: AlignItems::Center, ..at(158.0, 12.0, room, 62.0) }).with_children(|p| stroked(p, &title, Stroke::light(size, darken(c, 0.55))));
    if !step.is_empty() {
        p.spawn(Node { align_items: AlignItems::Center, justify_content: JustifyContent::End, ..at(560.0, 12.0, 630.0, 62.0) }).with_children(|p| chip(p, step, 24.0, darken(c, 0.32), Color::WHITE));
    }
}

/// Título de una ventana de ancho `w`: una franja de la misma agua, con su icono.
pub fn topbar(p: &mut Ui, photos: &mut Photos, w: f32, icon: Icon, title: &str) {
    let c = LAGOON;
    let inner = w - 2.0 * BEVEL;
    p.spawn((
        Node { border: UiRect::bottom(px(4.0)), border_radius: BorderRadius::top(px(20.0)), overflow: Overflow::clip(), ..at(0.0, 0.0, inner, 70.0) },
        BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::auto(lighten(c, 0.1)), ColorStop::auto(darken(c, 0.1))])),
        BorderColor::all(CORAL),
    ))
    .with_children(|p| {
        let surf = photos.icon(Icon::Surf);
        p.spawn((at(0.0, -20.0, inner + 160.0, 160.0), ImageNode { color: alpha(Color::WHITE, 0.13), image_mode: NodeImageMode::Tiled { tile_x: true, tile_y: false, stretch_value: 1.0 }, flip_y: true, ..ImageNode::new(surf) }, UiTransform::default(), Surf { lap: 160.0, speed: 12.0 }));
    });
    medallion(p, 16.0, 7.0, 54.0, photos.icon(icon), CORAL);
    let (title, size) = fit(title, inner - 170.0, 36.0);
    p.spawn(centered(at(80.0, 0.0, inner - 160.0, 66.0))).with_children(|p| stroked(p, &title, Stroke::light(size, darken(c, 0.55))));
}

/// Botón de volver, en el sitio de siempre.
pub fn back(p: &mut Ui) {
    back_button(p, 66.0, 608.0, UiAction::Back);
}
