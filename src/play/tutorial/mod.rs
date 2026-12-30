//! Tutorial: un avatar repite el gesto en bucle con un móvil enorme al lado, los tres pasos de la
//! ficha van al compás y cada uno puede practicar. Se salta y se repite desde la pausa.
//!
//! La demostración está en `demo.rs` y sale sola del `Gesture` de la ficha: un deporte no tiene que
//! hacer nada. Enseña por turnos las formas de jugar que haya en la sala: movimiento, dedo y teclado.

pub mod demo;

use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

use self::demo::{Demo, How};
use super::{Match, Phase, fx};
use crate::audio::{Sfx, sfx, sfx_with};
use crate::booth::Photos;
use crate::catalog::{Spec, Step};
use crate::geo::*;
use crate::input::KEYS;
use crate::kit::Kit;
use crate::motion::{Act, Controls, Gesture, Move, Source};
use crate::network::{Button, PhoneView};
use crate::state::*;
use crate::ui::icons::Icon;
use crate::ui::scenery::SceneRoot;
use crate::ui::widgets::*;
use crate::ui::{Activate, UiAction, canvas, swap};

/// Los intentos de práctica de cada uno: la fuerza del último y cuántos lleva.
#[derive(Resource, Default, Clone, PartialEq)]
struct Practice([(f32, u32); MAX_PLAYERS]);

/// La clase que se está dando.
#[derive(Resource, Default)]
struct Class {
    image: Handle<Image>,
    root: Option<Entity>,
    way: Source,
    lap: usize,
}

#[derive(Component)]
struct Lesson;

pub fn plugin(app: &mut App) {
    app.init_resource::<Practice>()
        .init_resource::<Class>()
        .add_systems(Update, ((teach, practice, draw).chain().run_if(in_state(Screen::Match)), demo::perform.after(teach)))
        .add_systems(OnExit(Screen::Match), |mut c: ResMut<Class>| *c = default());
}

/// Dónde se monta la clase, lejos de todo: allí el sombreador sabe que es una miniatura.
const ROOM: Vec3 = Vec3::new(1300.0, -900.0, -900.0);
/// Hueco de la demostración en la pantalla; la imagen, al doble.
const STAGE: [f32; 4] = [20.0, 74.0, 660.0, 464.0];

/// Formas de jugar que hay que enseñar: las de quienes juegan o, si no hay nadie, las del móvil.
fn ways(session: &Session, seats: &Seats, controls: &Controls) -> Vec<Source> {
    let people = || (0..session.len()).filter(|&i| !session.automatic(seats, i));
    let uses = |w: Source| people().any(|i| (if seats.0[i].online() { controls.0[i].source.max_touch() } else { Source::Keys }) == w);
    let all: Vec<_> = [Source::Sensors, Source::Touch, Source::Keys].into_iter().filter(|w| uses(*w)).collect();
    if all.is_empty() { vec![Source::Sensors, Source::Touch] } else { all }
}

/// Monta la demostración y, a cada vuelta, pasa a la siguiente forma de jugar.
fn teach(mut kit: Kit, game: Res<Match>, session: Res<Session>, seats: Res<Seats>, controls: Res<Controls>, mut class: ResMut<Class>, demos: Query<&Demo>) {
    if game.phase != Phase::Tutorial {
        if let Some(e) = class.root.take() {
            kit.commands.entity(e).try_despawn();
            *class = default();
        }
        return;
    }
    let ways = ways(&session, &seats, &controls);
    let laps = class.root.and_then(|e| demos.get(e).ok()).map_or(0, |d| d.laps);
    let turn = laps != class.lap;
    if class.root.is_some() && !turn && ways.contains(&class.way) {
        return;
    }
    let next = ways.iter().position(|w| *w == class.way).filter(|_| class.root.is_some()).map_or(0, |k| (k + 1) % ways.len());
    class.lap = laps;
    if class.root.is_some() && ways[next] == class.way {
        return;
    }
    if let Some(e) = class.root.take() {
        kit.commands.entity(e).try_despawn();
    }
    if class.image == Handle::default() {
        class.image = kit.images.add(Image::new_target_texture(STAGE[2] as u32 * 2, STAGE[3] as u32 * 2, TextureFormat::Rgba8UnormSrgb, None));
    }
    (class.way, class.lap) = (ways[next], 0);
    let who = (0..session.len()).find(|&i| !session.automatic(&seats, i)).unwrap_or(0);
    let how = if class.way == Source::Sensors { How::Sensors } else { How::Touch };
    let root = demo::stage(&mut kit, game.spec().gesture, how, &session.players[who].spec, PLAYER_COLORS[who], Transform::from_translation(ROOM));
    demo::camera(&mut kit, root, class.image.clone());
    kit.commands.entity(root).insert((SceneRoot, DespawnOnExit(Screen::Match)));
    class.root = Some(root);
}

/// «¡A jugar!» cierra el tutorial.
pub fn flow(mut events: MessageReader<Activate>, mut game: ResMut<Match>) {
    for Activate(a) in events.read() {
        if *a == UiAction::Begin && game.phase == Phase::Tutorial {
            game.enter(Phase::Center);
        }
    }
}

/// Reconoce el gesto de cada uno y lo celebra. La CPU también prueba, sin hacer ruido.
fn practice(mut kit: Kit, game: Res<Match>, session: Res<Session>, seats: Res<Seats>, controls: Res<Controls>, mut events: MessageReader<Move>, mut practice: ResMut<Practice>, mut armed: Local<[bool; MAX_PLAYERS]>) {
    if game.phase != Phase::Tutorial {
        events.clear();
        if *practice != Practice::default() {
            *practice = default();
        }
        return;
    }
    let mut tries: Vec<(usize, f32)> = events.read().filter_map(|m| {
        let power = match m.act {
            Act::Swing(s) | Act::Throw(s) => s.power,
            Act::Stroke(_, p) | Act::Hop(p) => p,
            Act::Key(_) | Act::Grab | Act::Drop => return None,
        };
        Some((m.seat, power))
    }).collect();
    let steers = matches!(game.spec().gesture, Gesture::Handlebar | Gesture::FlyBody | Gesture::FlyPlane | Gesture::Board);
    for i in 0..session.len() {
        if session.automatic(&seats, i) {
            let turn = ((game.t - 3.2 - 1.1 * i as f32) / 7.0).floor() + 1.0;
            if turn >= 1.0 && practice.0[i].1 < turn as u32 {
                practice.0[i] = (0.45 + 0.45 * rand::random::<f32>(), turn as u32);
            }
        } else if steers {
            // Lo que se conduce cuenta al inclinar de verdad, y otra vez al volver y repetir.
            let c = &controls.0[i];
            let lean = c.wheel.abs().max(c.lean.abs().max_element());
            if lean > 0.55 && !armed[i] {
                tries.push((i, lean));
            }
            armed[i] = lean > if armed[i] { 0.2 } else { 0.55 };
        }
    }
    for (i, power) in tries.into_iter().filter(|t| t.0 < session.len()) {
        practice.0[i] = (power, practice.0[i].1 + 1);
        sfx_with(&mut kit.commands, Sfx::Good, 0.9, 0.92 + 0.2 * power.min(1.2));
        if practice.0[i].1 == 1 {
            sfx(&mut kit.commands, Sfx::Cheer);
        }
        fx::petals(&mut kit, ROOM + Vec3::new(0.3, 2.2, 0.8), 18);
        fx::sparks(&mut kit, ROOM + demo::BIG + Vec3::Z * 0.2, Vec3::Y, PLAYER_COLORS[i], 0.6);
    }
}

#[cfg(test)]
pub fn tries(world: &World) -> [u32; MAX_PLAYERS] {
    world.resource::<Practice>().0.map(|t| t.1)
}

/// Lo que se le dice a quien prueba.
fn verdict(power: f32) -> &'static str {
    match power {
        p if p < 0.3 => "Con más ganas",
        p if p < 0.85 => "¡Muy bien!",
        _ => "¡Qué fuerza!",
    }
}

/// El texto de un paso para la forma de jugar de alguien.
pub fn say(s: &Step, source: Source) -> &'static str {
    match source {
        Source::Sensors => s.sensors,
        Source::Touch => s.touch,
        Source::Keys => s.keys,
    }
}

/// Lo que se ve: si no cambia, no se vuelve a dibujar.
#[derive(Clone, PartialEq)]
struct Look {
    tries: Practice,
    way: Source,
    step: usize,
    note: &'static str,
}

fn draw(mut commands: Commands, game: Res<Match>, practice: Res<Practice>, class: Res<Class>, session: Res<Session>, seats: Res<Seats>, demos: Query<&Demo>, mut photos: Photos, old: Query<Entity, With<Lesson>>, mut last: Local<Option<Look>>) {
    if game.phase != Phase::Tutorial {
        *last = None;
        old.iter().for_each(|e| commands.entity(e).despawn());
        return;
    }
    let (spec, way) = (game.spec(), class.way);
    let clock = class.root.and_then(|e| demos.get(e).ok()).map_or(0.0, |d| d.clock);
    let how = if way == Source::Sensors { How::Sensors } else { How::Touch };
    let note_ = if way == Source::Keys { "" } else { demo::note(spec.gesture, how, clock) };
    let now = Look { tries: practice.clone(), way, step: demo::step(clock), note: note_ };
    if last.as_ref() == Some(&now) {
        return;
    }
    let same = last.replace(now.clone()).is_some();
    let e = canvas(&mut commands, 12, |p| {
        let [x, y, w, h] = STAGE;
        p.spawn((Node { border: UiRect::all(px(3.0)), border_radius: BorderRadius::all(px(34.0)), ..at(x, y, w, h) }, vertical(alpha(hex(0xf4fdff), 0.72), alpha(hex(0xbfeef0), 0.55)), BorderColor::all(alpha(Color::WHITE, 0.9)), soft_shadow(0.3)));
        p.spawn((at(x, y, w, h), ImageNode::new(class.image.clone())));
        let hint = match way {
            Source::Sensors => "Con el movimiento del móvil".to_string(),
            Source::Touch => "Tocando la pantalla".into(),
            Source::Keys => format!("Con el teclado: {}", KEYS[0].1),
        };
        p.spawn(centered(at(x, y + 12.0, w, 42.0))).with_children(|p| chip(p, hint, 22.0, darken(LAGOON, 0.15), Color::WHITE));
        if !note_.is_empty() {
            note(p, [x + 150.0, y + h - 62.0, w - 300.0, 50.0], note_, 26.0);
        }
        steps(p, &mut photos, spec, way, now.step);
        tryouts(p, &mut photos, &session, &seats, &practice);
        btn("¡A jugar!", CORAL, UiAction::Begin, at(906.0, 578.0, 334.0, 104.0)).size(42.0).round().spawn(p);
    });
    commands.entity(e).insert((Lesson, SceneRoot, DespawnOnExit(Screen::Match)));
    swap(&mut commands, old.iter(), e, same);
}

/// Los tres pasos, con el que se está viendo resaltado, y el aviso de seguridad.
fn steps(p: &mut Ui, photos: &mut Photos, spec: &Spec, way: Source, now: usize) {
    let warn = spec.gesture.releases() || spec.gesture.strikes();
    window(p, 706.0, 74.0, 534.0, if warn { 464.0 } else { 374.0 }, |p| {
        topbar(p, photos, 534.0, Icon::Sport(spec.id.sport()), spec.title);
        for (k, s) in spec.lesson.iter().enumerate() {
            let (y, lit) = (78.0 + 92.0 * k as f32, k == now);
            let back = if lit { hex(0xffe3d8) } else { alpha(Color::WHITE, 0.0) };
            p.spawn((Node { border: UiRect::all(px(3.0)), border_radius: BorderRadius::all(px(20.0)), ..at(12.0, y, 504.0, 86.0) }, BackgroundColor(back), BorderColor::all(if lit { CORAL } else { back })));
            let c = if lit { CORAL } else { hex(0x8fa3c4) };
            p.spawn((Node { border_radius: BorderRadius::MAX, ..centered(at(26.0, y + 15.0, 56.0, 56.0)) }, jelly(c))).with_children(|p| stroked(p, &(k + 1).to_string(), Stroke::light(32.0, darken(c, 0.4))));
            p.spawn(Node { align_items: AlignItems::Center, ..at(96.0, y, 410.0, 86.0) }).with_children(|p| paragraph(p, say(s, way), 24.0, INK, 406.0));
        }
        if warn {
            p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::all(px(20.0)), ..at(12.0, 358.0, 504.0, 88.0) }, BackgroundColor(hex(0xfff0c2)), BorderColor::all(hex(0xf2b632))));
            medallion(p, 26.0, 374.0, 56.0, photos.icon(Icon::Shield), hex(0xe39a1c));
            let strap = if spec.gesture.needs_strap() { "Correa o funda puesta y sitio libre alrededor. " } else { "" };
            p.spawn(Node { align_items: AlignItems::Center, ..at(96.0, 358.0, 410.0, 88.0) }).with_children(|p| paragraph(p, format!("{strap}Suelta el botón, nunca el móvil."), 22.0, INK, 406.0));
        }
    });
}

/// Cada jugador, con la fuerza de su último intento.
fn tryouts(p: &mut Ui, photos: &mut Photos, session: &Session, seats: &Seats, practice: &Practice) {
    p.spawn((Node { border: UiRect::all(px(3.0)), border_radius: BorderRadius::all(px(26.0)), ..at(20.0, 552.0, 862.0, 152.0) }, pearl(0.95), BorderColor::all(Color::WHITE), soft_shadow(0.3)));
    let people = (0..session.len()).any(|i| !session.automatic(seats, i));
    let last = (0..session.len()).filter(|&i| !session.automatic(seats, i) && practice.0[i].1 > 0).max_by_key(|&i| practice.0[i].1);
    let text = match last {
        Some(i) => format!("{} {}", verdict(practice.0[i].0), if practice.0[i].1 > 2 { "Ya lo tienes." } else { "La tele te ha visto." }),
        None if people => "Pruébalo ahora, sin prisa: la tele te reconoce.".into(),
        None => "La CPU calienta. ¡Únete cuando quieras!".into(),
    };
    line(p, [44.0, 558.0, 814.0, 34.0], &text, 24.0, hex(0x14756c), JustifyContent::Center);
    let slot = (820.0 / session.len() as f32).min(210.0);
    let from = 451.0 - slot * session.len() as f32 / 2.0;
    for i in 0..session.len() {
        let (x, c, (power, n)) = (from + slot * i as f32, PLAYER_COLORS[i], practice.0[i]);
        let mid = x + slot / 2.0;
        let image = photos.portrait(&session.players[i].spec);
        p.spawn(at(mid - 30.0, 594.0, 60.0, 60.0)).with_children(|p| portrait(p, 60.0, c, image));
        if n > 0 {
            check(p, mid + 14.0, 628.0, 26.0);
        }
        meter(p, [mid - slot.min(130.0) / 2.0 + 8.0, 664.0, slot.min(130.0) - 16.0, 24.0], if n > 0 { power.min(1.0) } else { 0.0 }, c);
    }
}

impl Source {
    /// Quien tiene un móvil juega, como poco, tocando la pantalla.
    fn max_touch(self) -> Source {
        if self == Source::Keys { Source::Touch } else { self }
    }
}

/// Qué ve cada móvil durante el tutorial.
pub fn phone(game: &Match, _i: usize, host: bool) -> PhoneView {
    let spec: &Spec = game.spec();
    PhoneView::Lesson {
        title: spec.title.into(),
        steps: spec.lesson.iter().map(|s| [s.sensors, s.touch]).collect(),
        gesture: spec.gesture,
        strap: spec.gesture.needs_strap(),
        buttons: if host { vec![Button::new("begin", "¡A jugar!", UiAction::Begin).style("grande")] } else { vec![] },
    }
}

/// Tecla de cada uno en el PC, para los textos.
pub fn key_name(i: usize) -> &'static str {
    KEYS[i].1
}
