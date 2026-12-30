//! Lo que cambia entre jugar con palos y con discos. La partida (`round`) es la misma: solo le
//! pregunta a `Craft` con qué se tira, adónde llega y cómo se coloca quien juega.

use bevy::prelude::*;

use super::ai::{self, Dice};
use super::course::Field;
use super::physics::{Club, Stroke, Trace, Turf, strike, turn};
use super::round::Round;
use crate::audio::{Sfx, sfx, sfx_with};
use crate::avatar::stances::golf_ball;
#[cfg(test)]
use crate::avatar::stances::golf_hands;
use crate::avatar::{Action, Anim};
use crate::catalog::Sport;
use crate::gear::Piece;
use crate::kit::Kit;
use crate::motion::{Control, Gesture, Source, Swing};
use crate::play::Court;

/// Un tiro ya decidido.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    /// Palo o disco, por su número.
    pub tool: usize,
    /// Dirección en planta de la isla.
    pub dir: Vec2,
    /// Fuerza: 1 es la barra llena.
    pub power: f32,
    /// Efecto o inclinación, de −1 a 1.
    pub curve: f32,
    /// Más alto o más raso de lo normal, de −1 a 1.
    pub loft: f32,
}

/// Rótulos del mando para quien tiene el turno.
pub struct Words {
    pub text: &'static str,
    pub grip: &'static str,
    pub hint: &'static str,
}

pub trait Craft: Send + Sync {
    fn sport(&self) -> Sport;
    fn gesture(&self) -> Gesture;
    /// El hoyo `k`, como se juega aquí.
    fn field(&self, k: usize) -> Field;
    /// ¿Se queda la mano vacía al tirar?
    fn leaves_hand(&self) -> bool {
        false
    }
    /// Nombres cortos, para las teclas del mando.
    fn tools(&self) -> &'static [&'static str];
    /// Lo que se lleva en la mano.
    fn piece(&self, tool: usize) -> Piece;
    /// Con cuál conviene tirar desde ahí.
    fn choose(&self, f: &Field, p: Vec3) -> usize;
    fn target(&self, f: &Field, p: Vec3, tool: usize) -> Vec3;
    /// El tiro que deja la bola en un sitio.
    fn solve(&self, f: &Field, p: Vec3, tool: usize, to: Vec3, wind: Vec3) -> Shot;
    /// La fuerza que hace falta en una dirección ya elegida.
    fn need(&self, f: &Field, p: Vec3, tool: usize, dir: Vec2, far: f32, wind: Vec3) -> f32;
    fn run(&self, f: &Field, p: Vec3, s: &Shot, wind: Vec3, cup: bool) -> Trace;
    /// Lo que hace una CPU.
    fn plan(&self, f: &Field, p: Vec3, wind: Vec3, skill: f32, dice: Dice) -> Shot;
    /// Del gesto de una persona al tiro; `aid`, de 0 a 1, lo que se le ayuda.
    fn shoot(&self, tool: usize, dir: Vec2, g: Swing, source: Source, need: f32, aid: f32) -> Shot;
    /// Lo que se desvía la línea de tiro mientras se prepara, en radianes.
    fn live(&self, tool: usize, c: &Control) -> f32;
    /// ¿Es el toque corto y raso del final?
    fn putts(&self, tool: usize) -> bool;
    fn poses(&self, tool: usize) -> (Anim, Action);
    /// Colocación en la isla de un avatar de esa escala que tira desde `p` hacia `dir`.
    fn stance(&self, tool: usize, p: Vec3, dir: Vec2, scale: f32) -> Transform;
    fn words(&self, tool: usize) -> Words;
    /// Segundos que tarda el gesto desde que se decide hasta que sale.
    fn delay(&self, tool: usize) -> f32;
    /// Del puño a la punta de lo que se lleva: ahí ha de estar la bola en el impacto.
    #[cfg(test)]
    fn reach_of(&self, tool: usize) -> f32;
    /// La bola o el disco.
    fn ball(&self) -> Piece;
    /// Cómo se llama lo que se elige: «Palo», «Disco».
    fn label(&self) -> &'static str;
    /// «golpe» o «tiro».
    fn stroke(&self) -> &'static str;
    /// Consejo del primer tiro, en la tele.
    fn advice(&self) -> &'static str;
    fn sound(&self, kit: &mut Kit, tool: usize, power: f32);
    /// Da en la bandera, o en las cadenas.
    fn pole(&self, kit: &mut Kit, at: Vec3);
    /// Entra.
    fn sink(&self, kit: &mut Kit, at: Vec3);
    /// Metros desde los que se da por metida, a partir de los de siempre.
    fn gimme(&self, usual: f32) -> f32 {
        usual
    }
    /// Datos propios al acabar un hoyo: desde cuántos metros ha sido el último tiro y si entró.
    fn stats(&self, _court: &mut Court, _i: usize, _far: f32, _holed: bool) {}
    /// Suena al entrar, en el mismo instante.
    fn chime(&self, _kit: &mut Kit) {}
    /// Un tiro de esos metros.
    fn thrown(&self, _court: &mut Court, _i: usize, _metres: f32) {}
    /// Colocación en el mundo de lo que se tira.
    fn pose(&self, r: &Round, p: Vec3, flying: bool, held: bool) -> Transform;
}

pub struct Golf;

/// Lo que desvía un golpe del todo a un lado.
const SPREAD: f32 = 0.30;

/// Quita el pulso: lo que se tuerce sin querer no cuenta.
pub fn firm(side: f32) -> f32 {
    ((side.abs() - 0.07).max(0.0) / 0.93).copysign(side)
}

impl Golf {
    fn stroke(s: &Shot) -> Stroke {
        Stroke { club: Club::ALL[s.tool.min(3)], dir: s.dir, power: s.power, curve: s.curve }
    }

    fn shot(s: Stroke) -> Shot {
        Shot { tool: s.club as usize, dir: s.dir, power: s.power, curve: s.curve, loft: 0.0 }
    }
}

impl Craft for Golf {
    fn sport(&self) -> Sport {
        Sport::Golf
    }

    fn gesture(&self) -> Gesture {
        Gesture::Golf
    }

    fn field(&self, k: usize) -> Field {
        Field::new(k)
    }

    fn tools(&self) -> &'static [&'static str] {
        &["Madera", "Hierro", "Cuña", "Putter"]
    }

    fn piece(&self, tool: usize) -> Piece {
        [Piece::Driver, Piece::Iron, Piece::Wedge, Piece::Putter][tool.min(3)]
    }

    fn choose(&self, f: &Field, p: Vec3) -> usize {
        ai::club(f, p) as usize
    }

    fn target(&self, f: &Field, p: Vec3, tool: usize) -> Vec3 {
        ai::target(f, p, Club::ALL[tool])
    }

    fn solve(&self, f: &Field, p: Vec3, tool: usize, to: Vec3, wind: Vec3) -> Shot {
        Self::shot(ai::solve(f, p, Club::ALL[tool], to, wind))
    }

    fn need(&self, f: &Field, p: Vec3, tool: usize, dir: Vec2, far: f32, wind: Vec3) -> f32 {
        ai::power(f, p, Club::ALL[tool], dir, far, wind)
    }

    fn run(&self, f: &Field, p: Vec3, s: &Shot, wind: Vec3, cup: bool) -> Trace {
        strike(f, p, &Self::stroke(s), wind, cup)
    }

    fn plan(&self, f: &Field, p: Vec3, wind: Vec3, skill: f32, dice: Dice) -> Shot {
        Self::shot(ai::plan(f, p, wind, skill, dice))
    }

    fn shoot(&self, tool: usize, dir: Vec2, g: Swing, source: Source, need: f32, aid: f32) -> Shot {
        let putt = self.putts(tool);
        // Con las teclas, las flechas ya han movido la línea: solo dan efecto. De lado a la tele,
        // el móvil sabe hacia dónde va el palo, pero con menos pulso.
        let side = match source {
            Source::Keys => 0.0,
            Source::Touch => firm(g.side) * SPREAD * if putt { 0.7 } else { 1.0 },
            Source::Sensors => g.side * 0.22 * (1.0 - 0.6 * aid),
        };
        // Un putt no se curva: si se gira la muñeca, sale un pelo torcido.
        let (side, curve) = if putt { (side + g.spin * 0.03 * (1.0 - aid), 0.0) } else { (side, g.spin) };
        let s = Stroke { club: Club::ALL[tool], dir: turn(dir, side), power: g.power.clamp(0.04, 1.3), curve };
        Self::shot(ai::help(s, need, aid))
    }

    fn live(&self, tool: usize, c: &Control) -> f32 {
        if c.draw > 0.05 && c.aim.x != 0.0 { firm(c.aim.x) * SPREAD * if self.putts(tool) { 0.7 } else { 1.0 } } else { 0.0 }
    }

    fn putts(&self, tool: usize) -> bool {
        tool == Club::Putter as usize
    }

    fn poses(&self, tool: usize) -> (Anim, Action) {
        if self.putts(tool) { (Anim::PuttReady, Action::Putt) } else { (Anim::GolfReady, Action::GolfSwing) }
    }

    fn stance(&self, tool: usize, p: Vec3, dir: Vec2, scale: f32) -> Transform {
        // El hoyo queda a su izquierda (+X) y la bola, delante (+Z).
        let q = Quat::from_rotation_y((-dir.y).atan2(dir.x));
        let feet = p - q * (golf_ball(self.putts(tool)) * scale).with_y(0.0);
        Transform::from_translation(feet).with_rotation(q)
    }

    fn words(&self, tool: usize) -> Words {
        if self.putts(tool) {
            Words { text: "Toca la bola con suavidad", grip: "Dar a la bola", hint: "Sin pulsar, practicas" }
        } else {
            Words { text: "Calcula la fuerza y golpea", grip: "Dar a la bola", hint: "Sin pulsar, practicas" }
        }
    }

    fn delay(&self, tool: usize) -> f32 {
        if self.putts(tool) { 0.16 } else { 0.20 }
    }

    #[cfg(test)]
    fn reach_of(&self, tool: usize) -> f32 {
        golf_ball(self.putts(tool)).distance(golf_hands(self.putts(tool)))
    }

    fn ball(&self) -> Piece {
        Piece::GolfBall
    }

    fn label(&self) -> &'static str {
        "Palo"
    }

    fn stroke(&self) -> &'static str {
        "golpe"
    }

    fn advice(&self) -> &'static str {
        "Llena la barra hasta la marca dorada"
    }

    fn sound(&self, kit: &mut Kit, tool: usize, power: f32) {
        if self.putts(tool) {
            sfx_with(&mut kit.commands, Sfx::Putt, 0.6 + 0.4 * power, 1.0);
        } else {
            sfx_with(&mut kit.commands, Sfx::Club, 0.6 + 0.4 * power, [0.92, 1.0, 1.12][tool.min(2)]);
            sfx_with(&mut kit.commands, Sfx::Whoosh, 0.35 * power, 1.2);
        }
    }

    fn pole(&self, kit: &mut Kit, _at: Vec3) {
        sfx_with(&mut kit.commands, Sfx::Bonk, 0.8, 1.7);
    }

    fn sink(&self, kit: &mut Kit, _at: Vec3) {
        sfx(&mut kit.commands, Sfx::Hole);
    }

    fn pose(&self, r: &Round, p: Vec3, flying: bool, _held: bool) -> Transform {
        super::round::ball(r, p, flying)
    }
}

/// ¿Cabe la cámara ahí? Ni bajo tierra, ni dentro de una copa, ni con un tronco o una loma delante.
pub fn clear(f: &Field, eye: Vec3, look: Vec3) -> bool {
    (0..12).all(|k| {
        let p = eye.lerp(look, k as f32 / 12.0);
        let free = |r: f32| f.trees().iter().all(|t| p.distance(t.crown) > t.radius + r && (p.xz().distance(t.foot.xz()) > t.trunk + r || p.y > t.crown.y));
        p.y > f.height(p.xz()) + if k == 0 { 0.7 } else { 0.15 } && free(if k == 0 { 0.8 } else { 0.1 })
    })
}
