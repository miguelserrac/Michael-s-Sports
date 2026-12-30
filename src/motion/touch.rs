//! Los mismos gestos, dibujados con el dedo en la pantalla del móvil.

use bevy::prelude::*;

use super::{Act, Control, Gesture, Side, Source, Swing};

/// Un dedo que se desliza y se levanta. Distancias en anchos de pantalla, con arriba positivo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swipe {
    pub way: Vec2,
    /// Anchos de pantalla por segundo en el último tramo.
    pub speed: f32,
    /// Cuánto se ha curvado el trazo, de −1 (a la izquierda) a 1.
    pub curve: f32,
}

/// Un deslizamiento, convertido en golpe o lanzamiento.
pub fn swipe(gesture: Gesture, s: Swipe) -> Option<Act> {
    let len = s.way.length();
    if !len.is_finite() || !s.speed.is_finite() || !s.curve.is_finite() || len < 0.06 {
        return gesture.releases().then_some(Act::Drop);
    }
    let dir = s.way / len;
    let swing = Swing {
        power: (s.speed / 3.2).clamp(0.12, 1.3),
        side: dir.x.clamp(-1.0, 1.0),
        lift: dir.y.clamp(-1.0, 1.0),
        spin: s.curve.clamp(-1.0, 1.0),
        ago: 0.0,
    };
    // Un trazo largo tira más alto que uno corto.
    let high = ((len - 0.5) / 0.4).clamp(-0.6, 1.0);
    let throw = |lift| Some(if dir.y > 0.2 { Act::Throw(Swing { lift, ..swing }) } else { Act::Drop });
    match gesture {
        // Hay que lanzar hacia delante, no hacia uno mismo.
        Gesture::Bowl => throw(0.0),
        Gesture::Disc | Gesture::Pitch => throw(high),
        // A los lados se pasa o se regatea, y hacia abajo se roba: eso no suelta un tiro.
        Gesture::Hoop if dir.y < 0.5 => Some(Act::Swing(swing)),
        Gesture::Hoop => throw(swing.lift),
        Gesture::Bow => None,
        // Se tira hacia atrás y se suelta, como un tirachinas.
        Gesture::Golf => (dir.y < -0.2).then_some(Act::Swing(Swing { power: (len / 0.7).clamp(0.05, 1.1), side: -dir.x, lift: 0.0, ..swing })),
        g if g.strikes() => Some(Act::Swing(swing)),
        Gesture::Canoe | Gesture::Pedal => Some(Act::Stroke(if s.way.x < 0.0 { Side::Left } else { Side::Right }, 0.7)),
        Gesture::Board => (dir.y > 0.5).then_some(Act::Hop((s.speed / 3.0).clamp(0.3, 1.0))),
        _ => None,
    }
}

/// Lo que hay que arrastrar para tensar el arco del todo, y para llevar la mira a un borde.
const DRAW: f32 = 0.42;
const REACH: f32 = 0.34;

/// El dedo, mientras arrastra: puntería, tensión y golpe a medio hacer.
pub fn drag(gesture: Gesture, at: Vec2, control: &mut Control) {
    if !at.is_finite() {
        return;
    }
    control.source = Source::Touch;
    match gesture {
        // La cuerda se tira hacia abajo y la flecha sale hacia el otro lado: recto y a tope, al
        // centro.
        Gesture::Bow => {
            control.aim = ((-at - Vec2::Y * DRAW) / REACH).clamp(-Vec2::ONE, Vec2::ONE);
            control.draw = (at.length() / DRAW).clamp(0.0, 1.0);
        }
        // Como un tirachinas: también se ve hacia dónde saldrá.
        Gesture::Golf => {
            control.draw = (-at.y / 0.7).clamp(0.0, 1.0);
            control.aim.x = -at.x / at.length().max(0.05);
        }
        Gesture::Blade => {
            // La hoja señala hacia donde está el dedo.
            let v = (at * 1.6).clamp_length_max(1.0);
            control.blade = Quat::from_rotation_arc(Vec3::NEG_Z, Vec3::new(v.x, v.y, -0.5).normalize());
        }
        _ => control.draw = (at.length() / 0.5).clamp(0.0, 1.0),
    }
}

/// Palanca o volante táctil.
pub fn stick(at: Vec2, control: &mut Control) {
    if !at.is_finite() {
        return;
    }
    let v = at.clamp(-Vec2::ONE, Vec2::ONE);
    control.source = Source::Touch;
    (control.lean, control.wheel) = (v, v.x);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(g: Gesture, x: f32, y: f32, speed: f32) -> Option<Act> {
        swipe(g, Swipe { way: Vec2::new(x, y), speed, curve: 0.3 })
    }

    /// Cada gesto se puede hacer con el dedo, con lo que dibuja su mando en el móvil.
    #[test]
    fn every_gesture_can_be_played_with_a_finger() {
        for g in Gesture::ALL {
            let mut c = Control::default();
            drag(g, Vec2::new(0.1, -0.4), &mut c);
            stick(Vec2::new(0.6, 0.2), &mut c);
            assert_eq!(c.source, Source::Touch);
            assert!(c.wheel > 0.5 && c.lean.y > 0.1);
            let act = match g {
                Gesture::Golf => go(g, 0.0, -0.5, 1.0),
                Gesture::Board => go(g, 0.0, 0.5, 2.0),
                _ => go(g, 0.1, 0.6, 3.0),
            };
            match g {
                _ if g.releases() && g != Gesture::Bow => assert!(matches!(act, Some(Act::Throw(s)) if s.power > 0.8 && s.spin == 0.3), "{g:?}: {act:?}"),
                _ if g.strikes() => assert!(matches!(act, Some(Act::Swing(s)) if s.power > 0.6), "{g:?}: {act:?}"),
                _ if g.alternates() => assert!(matches!(act, Some(Act::Stroke(Side::Right, _))), "{g:?}"),
                Gesture::Board => assert!(matches!(act, Some(Act::Hop(_)))),
                _ => assert_eq!(act, None, "{g:?}"),
            }
        }
    }

    #[test]
    fn the_bow_is_pulled_down_and_shoots_the_other_way() {
        let at = |x: f32, y: f32| {
            let mut c = Control::default();
            drag(Gesture::Bow, Vec2::new(x, y), &mut c);
            (c.draw, c.aim)
        };
        assert_eq!(at(0.0, -DRAW), (1.0, Vec2::ZERO));
        assert!(at(0.0, -0.1).0 < 0.3);
        assert!(at(-0.2, -DRAW).1.x > 0.5 && at(0.0, -0.7).1.y > 0.7);
    }

    #[test]
    fn rubbish_and_short_touches_do_nothing() {
        for v in [f32::NAN, f32::INFINITY, 0.0] {
            assert_eq!(go(Gesture::Racket, v, v, v), None);
            assert_eq!(go(Gesture::Bowl, v, v, v), Some(Act::Drop));
            let mut c = Control::default();
            drag(Gesture::Blade, Vec2::splat(v), &mut c);
            stick(Vec2::splat(v), &mut c);
            assert!(c.lean.is_finite() && c.blade.is_finite());
        }
        assert_eq!(go(Gesture::Bowl, 0.0, -0.6, 3.0), Some(Act::Drop), "hacia uno mismo no se lanza");
    }
}
