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
    match gesture {
        // Hay que lanzar hacia delante, no hacia uno mismo.
        Gesture::Bowl | Gesture::Disc | Gesture::Hoop | Gesture::Pitch => Some(if dir.y > 0.2 { Act::Throw(swing) } else { Act::Drop }),
        Gesture::Bow => None,
        // Se tira hacia atrás y se suelta, como un tirachinas.
        Gesture::Golf => (dir.y < -0.2).then_some(Act::Swing(Swing { power: (len / 0.7).clamp(0.05, 1.1), side: -dir.x, lift: 0.0, ..swing })),
        g if g.strikes() => Some(Act::Swing(swing)),
        Gesture::Canoe | Gesture::Pedal => Some(Act::Stroke(if s.way.x < 0.0 { Side::Left } else { Side::Right }, 0.7)),
        Gesture::Board => (dir.y > 0.5).then_some(Act::Hop((s.speed / 3.0).clamp(0.3, 1.0))),
        _ => None,
    }
}

/// El dedo, mientras arrastra: puntería, tensión y golpe a medio hacer.
pub fn drag(gesture: Gesture, at: Vec2, control: &mut Control) {
    if !at.is_finite() {
        return;
    }
    control.source = Source::Touch;
    match gesture {
        Gesture::Bow => {
            control.aim = (at * 1.8).clamp(-Vec2::ONE, Vec2::ONE);
            control.draw = 1.0;
        }
        Gesture::Golf => control.draw = (-at.y / 0.7).clamp(0.0, 1.0),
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
