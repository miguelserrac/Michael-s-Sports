//! Entrada del PC: los menús se manejan con el teclado y, durante la partida, el jugador 1 usa
//! el ratón y los demás su tecla. Todo acaba en `motion::{Move, Controls}`, igual que lo que
//! llega de los móviles.

use bevy::prelude::*;

use crate::motion::{Act, Control, Controls, Gesture, Move, Side, Source, Swing, touch};
use crate::network::{PhoneView, PhoneViews};
use crate::play::{Match, Phase};
use crate::state::*;
use crate::ui::nav::Focusable;

/// Navegación por menús (la dan el teclado y el móvil del jugador 1).
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
}

/// Tecla de acción de cada jugador en el PC, para jugar sin móvil.
pub const KEYS: [(KeyCode, &str); MAX_PLAYERS] = [
    (KeyCode::Space, "Espacio"),
    (KeyCode::KeyL, "L"),
    (KeyCode::KeyA, "A"),
    (KeyCode::KeyP, "P"),
    (KeyCode::KeyQ, "Q"),
    (KeyCode::KeyM, "M"),
    (KeyCode::KeyZ, "Z"),
    (KeyCode::KeyT, "T"),
];

/// Segundos con la tecla pulsada para un golpe pleno.
const FULL_HOLD: f32 = 0.8;

/// `true` mientras se escribe un nombre: las teclas no deben navegar.
#[derive(Resource, Default)]
pub struct Typing(pub bool);

/// Trazo del ratón del jugador 1.
#[derive(Default)]
pub struct Drag {
    from: Option<Vec2>,
    trail: Vec<(f32, Vec2)>,
}

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Nav>().init_resource::<Typing>().add_systems(PreUpdate, (keyboard, play).chain().after(bevy::input::InputSystems));
    }
}

/// Teclas 1 a 9, en la fila de arriba o en el teclado numérico.
pub const DIGITS: [[KeyCode; 2]; 9] = [
    [KeyCode::Digit1, KeyCode::Numpad1],
    [KeyCode::Digit2, KeyCode::Numpad2],
    [KeyCode::Digit3, KeyCode::Numpad3],
    [KeyCode::Digit4, KeyCode::Numpad4],
    [KeyCode::Digit5, KeyCode::Numpad5],
    [KeyCode::Digit6, KeyCode::Numpad6],
    [KeyCode::Digit7, KeyCode::Numpad7],
    [KeyCode::Digit8, KeyCode::Numpad8],
    [KeyCode::Digit9, KeyCode::Numpad9],
];

/// Izquierda, derecha, arriba y abajo: el 1 usa las flechas o WASD (salvo la A si es de otro) y
/// el 2, IJKL.
fn arrows(i: usize, spare_a: bool) -> [Vec<KeyCode>; 4] {
    use KeyCode::*;
    match i {
        0 => [if spare_a { vec![ArrowLeft, KeyA] } else { vec![ArrowLeft] }, vec![ArrowRight, KeyD], vec![ArrowUp, KeyW], vec![ArrowDown, KeyS]],
        1 => [vec![KeyJ], vec![KeyL], vec![KeyI], vec![KeyK]],
        _ => Default::default(),
    }
}

/// Menús: flechas, Intro y Escape.
pub fn keyboard(keys: Res<ButtonInput<KeyCode>>, screen: Res<State<Screen>>, mut seats: ResMut<Seats>, modal: Res<Modal>, typing: Res<Typing>, game: Res<Match>, mut nav: MessageWriter<Nav>) {
    if typing.0 {
        return;
    }
    let playing = screen.get().in_game() && modal.is_none() && !game.in_menu();
    for (key, n) in [
        (KeyCode::ArrowUp, Nav::Up),
        (KeyCode::ArrowDown, Nav::Down),
        (KeyCode::ArrowLeft, Nav::Left),
        (KeyCode::ArrowRight, Nav::Right),
        (KeyCode::Enter, Nav::Ok),
        (KeyCode::NumpadEnter, Nav::Ok),
        (KeyCode::Escape, Nav::Back),
        (KeyCode::Backspace, Nav::Back),
    ] {
        if keys.just_pressed(key) {
            nav.write(n);
        }
    }
    if playing {
        return;
    }
    // En el tutorial el espacio sirve para practicar.
    if keys.just_pressed(KeyCode::Space) && !(screen.get().in_game() && game.phase == Phase::Tutorial && modal.is_none()) {
        nav.write(Nav::Ok);
    }
    // Al preparar la partida, pulsar tu tecla te reserva el sitio; otra vez, lo suelta.
    if matches!(screen.get(), Screen::Room | Screen::Avatars | Screen::Setup) && modal.is_none() {
        for i in 1..MAX_PLAYERS {
            if keys.just_pressed(KEYS[i].0) && !seats.0[i].online() {
                seats.0[i].keyboard ^= true;
            }
        }
    }
}

/// La partida, desde el PC.
fn play(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    screen: Res<State<Screen>>,
    (session, game, modal, typing, views): (Res<Session>, Res<Match>, Res<Modal>, Res<Typing>, Res<PhoneViews>),
    mut seats: ResMut<Seats>,
    mut controls: ResMut<Controls>,
    buttons: Query<&Interaction, With<Focusable>>,
    mut moves: MessageWriter<Move>,
    (mut drag, mut held): (Local<Drag>, Local<[f32; MAX_PLAYERS]>),
) {
    if *screen.get() != Screen::Match || modal.is_some() || typing.0 {
        *drag = default();
        *held = default();
        return;
    }
    let (now, dt) = (time.elapsed_secs(), time.delta_secs());
    let busy = buttons.iter().any(|i| *i != Interaction::None);
    // De −1 a 1 en vertical, con el centro de la ventana en el 0.
    let cursor = windows.iter().next().and_then(|w| {
        let p = w.cursor_position()?;
        Some((p - w.size() / 2.0) / (w.height() / 2.0) * Vec2::new(1.0, -1.0))
    });
    let spare_a = !(session.players.get(2).is_some_and(|p| !p.cpu) && seats.0[2].keyboard);
    let mut claims = vec![];
    for (i, p) in session.players.iter().enumerate() {
        let lesson = game.phase == Phase::Tutorial;
        let pad = match &views.0[i] {
            Some(PhoneView::Pad { pad, enabled: true, .. }) => Some(pad),
            _ => None,
        };
        let gesture = pad.map(|p| p.gesture).or(lesson.then_some(game.gesture()));
        let Some(g) = gesture.filter(|_| !p.cpu && !seats.0[i].online()) else {
            held[i] = 0.0;
            continue;
        };
        let dirs = arrows(i, spare_a);
        let down = |k: usize| dirs[k].iter().any(|c| keys.pressed(*c)) as u8 as f32;
        let hit = |k: usize| dirs[k].iter().any(|c| keys.just_pressed(*c));
        let way = Vec2::new(down(1) - down(0), down(2) - down(3));
        let c = &mut controls.0[i];
        c.source = Source::Keys;
        let mut did = vec![];

        // Teclas del mando: 1, 2, 3…
        let keyed = pad.map_or(0, |p| p.keys.len());
        for k in 0..keyed.min(9) {
            if i == 0 && DIGITS[k].iter().any(|c| keys.just_pressed(*c)) {
                did.push(Act::Key(k as u8));
            }
        }

        // Ratón: arrastrar y soltar es deslizar el dedo por la pantalla.
        let mut dragging = false;
        if i == 0
            && let Some(at) = cursor
        {
            if mouse.just_pressed(MouseButton::Left) && !busy {
                *drag = Drag { from: Some(at), trail: vec![(now, at)] };
                c.grip = true;
                did.push(Act::Grab);
            }
            if let Some(from) = drag.from {
                dragging = true;
                drag.trail.push((now, at));
                if g == Gesture::Bow {
                    // Con el ratón se apunta mirando a la tele: el arco se tensa solo.
                    c.aim = (at / Vec2::new(16.0 / 9.0, 1.0)).clamp(-Vec2::ONE, Vec2::ONE);
                    c.draw = (c.held / 0.9).min(1.0);
                } else {
                    touch::drag(g, at - from, c);
                }
                c.source = Source::Keys;
                if !mouse.pressed(MouseButton::Left) {
                    did.extend(stroke(g, &drag.trail, c));
                    *drag = default();
                    c.grip = false;
                    c.draw = 0.0;
                }
            }
            if g == Gesture::Bow && drag.from.is_none() && way == Vec2::ZERO {
                c.aim = (at / Vec2::new(16.0 / 9.0, 1.0)).clamp(-Vec2::ONE, Vec2::ONE);
            }
            if g == Gesture::Blade && drag.from.is_none() && way == Vec2::ZERO {
                c.blade = Quat::from_rotation_arc(Vec3::NEG_Z, Vec3::new(at.x, at.y, -0.6).normalize());
            }
        }

        // Tecla: mantener carga y soltar golpea; en lo demás, cada pulsación cuenta. Donde manda
        // el momento no se espera a soltar: serían unas décimas de retraso.
        let key = KEYS[i].0;
        if !dragging {
            if g.alternates() {
                if hit(0) {
                    did.push(Act::Stroke(Side::Left, 0.75));
                } else if hit(1) {
                    did.push(Act::Stroke(Side::Right, 0.75));
                } else if keys.just_pressed(key) {
                    let side = if (now * 2.0) as i32 % 2 == 0 { Side::Left } else { Side::Right };
                    did.push(Act::Stroke(side, 0.75));
                }
            } else if g.snaps() {
                if keys.just_pressed(key) {
                    did.push(Act::Grab);
                    did.push(Act::Swing(Swing { power: 0.75, side: way.x * 0.6, lift: way.y * 0.6, spin: way.x * 0.5, ago: 0.0 }));
                }
            } else if g.releases() || g.strikes() {
                if keys.just_pressed(key) {
                    c.grip = true;
                    did.push(Act::Grab);
                }
                if keys.pressed(key) {
                    held[i] += dt;
                    c.draw = (held[i] / FULL_HOLD).min(1.0);
                }
                if keys.just_released(key) && held[i] > 0.0 {
                    let power = if g.strikes() && g != Gesture::Golf { 0.75 } else { (held[i] / FULL_HOLD).clamp(0.15, 1.1) };
                    let s = Swing { power, side: way.x * 0.6, lift: way.y * 0.6 + if g == Gesture::Hoop { 0.6 } else { 0.0 }, spin: way.x * 0.5, ago: 0.0 };
                    did.push(if g.releases() { Act::Throw(s) } else { Act::Swing(s) });
                    held[i] = 0.0;
                    (c.grip, c.draw) = (false, 0.0);
                }
            } else {
                c.grip = keys.pressed(key);
                if keys.just_pressed(key) {
                    did.push(Act::Grab);
                }
                if g == Gesture::Board && (hit(2) || keys.just_pressed(key)) {
                    did.push(Act::Hop(0.8));
                }
            }
            let k = 1.0 - (-9.0 * dt).exp();
            c.lean = c.lean.lerp(way.clamp_length_max(1.0), k);
            c.wheel += (way.x - c.wheel) * k;
            if way != Vec2::ZERO && matches!(g, Gesture::Bow) {
                c.aim = (c.aim + way * 0.9 * dt).clamp(-Vec2::ONE, Vec2::ONE);
            }
            if way != Vec2::ZERO && g == Gesture::Blade {
                c.blade = Quat::from_rotation_arc(Vec3::NEG_Z, Vec3::new(way.x, way.y, -0.4).normalize());
            }
        }
        if !did.is_empty() || way != Vec2::ZERO {
            claims.push(i);
        }
        did.into_iter().for_each(|act| {
            moves.write(Move { seat: i, act });
        });
    }
    for i in claims {
        if !seats.0[i].keyboard {
            seats.0[i].keyboard = true;
        }
    }
}

/// Lo que ha dibujado el ratón al soltarlo.
fn stroke(g: Gesture, trail: &[(f32, Vec2)], c: &Control) -> Option<Act> {
    let (&(t1, end), &(_, start)) = (trail.last()?, trail.first()?);
    if g == Gesture::Bow {
        return Some(if c.draw < 0.25 { Act::Drop } else { Act::Throw(Swing::new(c.draw).side(c.aim.x).lift(c.aim.y)) });
    }
    // La velocidad del último tramo, no la de todo el arrastre.
    let &(t0, near) = trail.iter().find(|(t, _)| t1 - t <= 0.12).unwrap_or(&trail[0]);
    let speed = (end - near).length() / (t1 - t0).max(0.016);
    touch::swipe(g, touch::Swipe { way: end - start, speed, curve: bend(trail) })
}

/// Cuánto se aparta un trazo de la línea recta, con signo: a la derecha es positivo.
pub fn bend(trail: &[(f32, Vec2)]) -> f32 {
    let (Some(&(_, a)), Some(&(_, b))) = (trail.first(), trail.last()) else { return 0.0 };
    let dir = (b - a).normalize_or_zero();
    let len = (b - a).length().max(1e-3);
    let far = trail.iter().map(|(_, p)| dir.perp_dot(*p - a)).fold(0.0f32, |m, v| if v.abs() > m.abs() { v } else { m });
    // Si el trazo se abre a la izquierda, acaba cayendo hacia la derecha.
    (far / len * 4.0).clamp(-1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::ActivityId;
    use crate::avatar::AvatarLibrary;

    /// Lo que sale al pulsar y al soltar el espacio en el tutorial de una actividad.
    fn tap(id: ActivityId) -> [Vec<Act>; 2] {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin)).insert_state(Screen::Match);
        app.init_resource::<ButtonInput<KeyCode>>().init_resource::<ButtonInput<MouseButton>>().init_resource::<Modal>().init_resource::<Typing>();
        app.init_resource::<PhoneViews>().insert_resource(Seats::new(&AvatarLibrary::default())).init_resource::<Controls>().add_message::<Move>().add_systems(Update, play);
        app.insert_resource(Session { players: vec![Player { spec: default(), cpu: false, aid: false }] }).insert_resource(Match::new(id, 0));
        app.world_mut().resource_mut::<Match>().phase = Phase::Tutorial;
        let mut step = |f: fn(&mut ButtonInput<KeyCode>)| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.clear();
            f(&mut keys);
            std::thread::sleep(std::time::Duration::from_millis(3));
            app.update();
            app.world_mut().resource_mut::<Messages<Move>>().drain().map(|m| m.act).collect::<Vec<_>>()
        };
        step(|_| ());
        [step(|k| k.press(KeyCode::Space)), step(|k| k.release(KeyCode::Space))]
    }

    /// Con un aro que se cierra o una bola que llega, la tecla golpea al pulsarla; lo que se carga
    /// o se cubre manteniéndola sigue saliendo al soltar.
    #[test]
    fn a_timed_hit_comes_out_when_the_key_goes_down() {
        let hits = |v: &[Act]| v.iter().filter(|a| matches!(a, Act::Swing(_) | Act::Throw(_))).count();
        for id in [ActivityId::Tennis, ActivityId::PingPong, ActivityId::Baseball] {
            let [down, up] = tap(id);
            assert_eq!((hits(&down), hits(&up)), (1, 0), "{id:?}");
        }
        for id in [ActivityId::Boxing, ActivityId::TenFrames, ActivityId::Golf] {
            let [down, up] = tap(id);
            assert_eq!((hits(&down), hits(&up)), (0, 1), "{id:?}");
        }
    }

    #[test]
    fn player_one_leaves_the_a_key_to_its_owner() {
        assert!(arrows(0, true)[0].contains(&KeyCode::KeyA));
        assert!(!arrows(0, false)[0].contains(&KeyCode::KeyA));
        assert!(arrows(4, true).iter().all(Vec::is_empty));
    }

    #[test]
    fn a_curved_stroke_has_spin_and_a_straight_one_does_not() {
        let line = |c: f32| (0..=20).map(|k| k as f32 / 20.0).map(|u| (u * 0.3, Vec2::new(c * (u * std::f32::consts::PI).sin(), u))).collect::<Vec<_>>();
        assert!(bend(&line(0.0)).abs() < 1e-3);
        assert!(bend(&line(-0.15)) > 0.4, "abierto a la izquierda cae a la derecha");
        assert!(bend(&line(0.15)) < -0.4);
    }

    #[test]
    fn a_fast_stroke_forward_throws_and_a_backward_one_does_not() {
        let up: Vec<_> = (0..10).map(|k| (k as f32 * 0.016, Vec2::Y * k as f32 * 0.06)).collect();
        let Some(Act::Throw(s)) = stroke(Gesture::Bowl, &up, &Control::default()) else { panic!() };
        assert!(s.power > 0.8 && s.side.abs() < 0.1, "{s:?}");
        let down: Vec<_> = up.iter().map(|(t, p)| (*t, -*p)).collect();
        assert_eq!(stroke(Gesture::Bowl, &down, &Control::default()), Some(Act::Drop));
    }
}
