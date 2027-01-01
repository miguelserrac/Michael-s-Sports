//! Golpes: del gesto de una persona, o de la cabeza de una CPU, a la bola que sale de la pala. El
//! **momento** y el barrido deciden la dirección; la fuerza, la velocidad; y la muñeca, el efecto:
//! barriendo hacia arriba lifta, hacia abajo corta y de lado la tuerce. Funciones puras.
//!
//! `end` es +1 para quien juega del lado de `z` positivo y −1 para el otro. La derecha de quien
//! juega en ese fondo, mirando a la red, es `x · end`.

use bevy::prelude::*;

use super::physics::*;
use crate::motion::{Source, Swing};
use crate::sports::tennis::ai::{Luck, mix};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stroke {
    Forehand,
    Backhand,
    Serve,
}

impl Stroke {
    pub const RALLY: [Stroke; 2] = [Stroke::Forehand, Stroke::Backhand];

    /// Dónde golpea la pala respecto a los pies: a su derecha, arriba y hacia la red. Son las
    /// medidas del avatar en el impacto.
    pub fn reach(self) -> Vec3 {
        match self {
            Stroke::Forehand => Vec3::new(0.40, 1.06, 0.48),
            Stroke::Backhand => Vec3::new(-0.10, 1.09, 0.54),
            Stroke::Serve => Vec3::new(0.25, 0.96, 0.55),
        }
    }

    /// Los pies, para darle a una bola que va a estar en `ball`. Nunca dentro de la mesa.
    pub fn stand(self, ball: Vec3, end: f32) -> Vec2 {
        let r = self.reach();
        Vec2::new(ball.x - r.x * end, end * (ball.z * end + r.z).max(LONG + 0.36))
    }

    pub fn contact(self, feet: Vec2, end: f32) -> Vec3 {
        let r = self.reach();
        Vec3::new(feet.x + r.x * end, r.y, feet.y - r.z * end)
    }

    /// Pronto, la bola cruza hacia el lado contrario al de la pala.
    fn hand(self) -> f32 {
        if self == Stroke::Backhand { -1.0 } else { 1.0 }
    }
}

/// Lo que se quiere hacer con la bola, antes de calcular su vuelo.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Shot {
    /// Dónde bota en el campo contrario.
    pub to: Vec3,
    pub time: f32,
    /// De −1 (cortada) a 1 (liftada).
    pub top: f32,
    /// Lateral: positivo, a la derecha de quien golpea.
    pub side: f32,
    pub margin: f32,
    /// Se queda en la red.
    pub net: bool,
    /// De 0 a 1.
    pub power: f32,
    pub serve: bool,
}

impl Shot {
    pub fn launch(&self, from: Vec3) -> Ball {
        if self.serve {
            return serve(from, self.to, self.power, self.top, self.side);
        }
        let (ball, _) = over(from, self.to, self.time, self.top, self.side, self.margin);
        if self.net { into_net(ball) } else { ball }
    }

    /// ¿Lleva efecto de verdad?
    pub fn spun(&self) -> bool {
        self.top.abs() > 0.5 || self.side.abs() > 0.4
    }

    pub fn trick(&self) -> &'static str {
        match self {
            s if s.side.abs() > 0.4 && s.side.abs() > s.top.abs() => "Lateral",
            s if s.top > 0.5 => "Liftada",
            s if s.top < -0.5 => "Cortada",
            _ => "",
        }
    }
}

/// Efecto que trae la bola que se va a devolver: liftada o cortada, y hacia qué `x` tuerce.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Incoming {
    pub top: f32,
    pub drift: f32,
}

/// Cuánto se le perdona a una persona.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touchiness {
    /// Segundos que puede adelantarse y retrasarse.
    pub early: f32,
    pub late: f32,
    /// Lo que más se abre una bola. Más de `HALF`, se sale.
    pub wide: f32,
    /// Metros de más en la bola más larga.
    pub long: f32,
    /// Segundos sin poder repetir tras un golpe al aire.
    pub rest: f32,
    /// De 0 a 1: lo que cuesta un golpe a destiempo o no contestar bien a un efecto.
    pub strict: f32,
}

impl Touchiness {
    /// Según el nivel de la partida, de 0 a 1; por debajo de 0, con ayuda.
    pub fn level(k: f32) -> Self {
        Self { early: mix(0.30, 0.19, k), late: mix(0.26, 0.16, k), wide: mix(0.60, 0.92, k), long: mix(-0.16, 0.10, k), rest: mix(0.22, 0.42, k), strict: k.max(0.0) }
    }
}

/// El momento ideal va un pelín por delante del impacto: a la pala le da tiempo a llegar.
pub const LEAD: f32 = 0.10;
/// Hasta aquí, un golpe es «perfecto»: parte de la ventana.
pub const SWEET: f32 = 0.27;

/// De −1, lo más pronto, a 1, lo más tarde. `None`, fuera de la ventana.
pub fn timing(late: f32, t: &Touchiness) -> Option<f32> {
    let u = late / if late < 0.0 { t.early } else { t.late };
    (u.abs() <= 1.0).then_some(u)
}

/// Efecto de un gesto: la muñeca dice cuánto y el barrido, de qué clase.
pub fn effect(s: &Swing) -> (f32, f32) {
    let turn = ((s.spin.abs() - 0.22) / 0.45).clamp(0.0, 1.0);
    let way = Vec2::new(s.side, s.lift).normalize_or(Vec2::Y);
    // Un tajo claro hacia abajo corta aunque la muñeca no gire.
    let chop = if s.lift < -0.45 { -0.40 } else { 0.15 };
    ((chop + turn * way.y * 0.85).clamp(-0.95, 0.95), turn * if way.x.abs() > 0.5 { way.x * 0.95 } else { 0.0 })
}

/// El golpe de una persona. `u` es su momento (`timing`) y `noise`, dos números al azar de −1 a 1.
#[allow(clippy::too_many_arguments)]
pub fn hit(s: &Swing, source: Source, u: f32, stroke: Stroke, from: Vec3, end: f32, coming: Incoming, t: &Touchiness, noise: Vec2) -> Shot {
    let power = s.power.clamp(0.0, 1.3) / 1.3;
    let (top, side) = effect(s);
    // Con el dedo se señala; con el brazo, el barrido también lleva la bola, pero menos.
    let point = s.side.clamp(-1.0, 1.0) * if source == Source::Sensors { 0.35 } else { 0.75 };
    let right = (u * stroke.hand() * 0.75 + point).clamp(-1.0, 1.0);
    let off = u.abs();
    let mut x = from.x * end * 0.15 + right * 0.68 + noise.x * (0.03 + 0.09 * off);
    let mut z = 0.78 + 0.42 * power.powf(0.8) + noise.y * (0.05 + 0.14 * off);
    // Una liftada se va larga si no se tapa con otra; una lateral la desvía.
    z += coming.top.max(0.0) * 0.26 * t.strict * (1.0 - top.max(0.0) * 0.8);
    x += coming.drift * end * 0.24 * t.strict;
    let far = (from.z.abs() + z) / 2.7;
    let clean = if off < SWEET { 0.88 } else { 1.0 + 0.15 * (off - SWEET) };
    // Y una cortada se queda en la red si no se levanta.
    let heavy = (-coming.top - 0.25).max(0.0) * (0.6 - top - s.lift.max(0.0) * 0.5).clamp(0.0, 1.0);
    let risk = ((off - 0.45).max(0.0) * 1.0 + heavy * 2.0) * t.strict;
    Shot {
        to: Vec3::new(x.clamp(-t.wide, t.wide) * end, 0.0, -end * z.min(LONG + t.long)),
        time: (mix(0.58, 0.31, power) * clean * far).max(0.24),
        top,
        side,
        margin: 0.05 + 0.04 * (1.0 - power),
        net: noise.y * 0.5 + 0.5 < risk,
        power,
        serve: false,
    }
}

/// El saque de una persona: siempre entra; el gesto dice adónde, a qué velocidad y con qué efecto.
pub fn first(s: &Swing, source: Source, end: f32, noise: Vec2) -> Shot {
    let power = s.power.clamp(0.0, 1.3) / 1.3;
    let (top, side) = effect(s);
    let point = s.side.clamp(-1.0, 1.0) * if source == Source::Sensors { 0.5 } else { 0.9 };
    let x = (point * 0.55 + noise.x * 0.14).clamp(-0.62, 0.62);
    Shot { to: Vec3::new(x * end, 0.0, -end * (0.72 + 0.42 * power + noise.y * 0.06)), top: top * 0.8, side, power, serve: true, ..default() }
}

/// Lo que ve una CPU antes de golpear.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    pub from: Vec3,
    pub end: f32,
    pub rival: Vec2,
    pub skill: f32,
    /// Golpes que lleva el punto.
    pub strokes: u32,
    /// De 0 a 1: lo apurada que llega.
    pub stretch: f32,
    pub coming: Incoming,
    /// Fuerza del golpe que devuelve.
    pub pace: f32,
}

pub fn think(s: &Scene, luck: &mut Luck) -> Shot {
    let k = s.skill;
    // Al hueco, más cuanto mejor es; con poco nivel, al cuerpo: así se pelotea.
    let gap = if s.rival.x * s.end > 0.0 { -1.0 } else { 1.0 };
    let mut x = if luck.unit() < mix(0.35, 0.78, k) { gap * mix(0.12, 0.60, k * luck.unit().sqrt()) } else { luck.both() * 0.45 };
    let mut z = mix(0.85, 1.12, k * luck.unit().sqrt());
    let calm = 1.0 - s.stretch;
    let power = (mix(0.16, 0.74, k.powf(0.8)) + luck.gauss() * 0.10 - 0.30 * s.stretch + if s.from.y > 1.2 { 0.2 } else { 0.0 }).clamp(0.05, 1.0);
    let (mut top, mut side) = (0.15 + 0.3 * k * luck.unit(), 0.0);
    // Efectos, cada vez más a menudo con el nivel.
    if luck.unit() < mix(0.08, 0.55, k) * calm {
        match (luck.unit() * 3.0) as u32 {
            0 => top = mix(0.55, 0.95, luck.unit()),
            1 => top = -mix(0.55, 0.90, luck.unit()),
            _ => side = mix(0.5, 0.9, luck.unit()) * luck.both().signum(),
        }
    }
    let tired = 1.0 + 0.10 * s.strokes.saturating_sub(4) as f32;
    let tricky = s.coming.top.abs().max(s.coming.drift.abs());
    let miss = mix(0.14, 0.022, k.powf(0.55)) * tired.min(3.0) + 0.24 * s.stretch + (tricky - 0.4).max(0.0) * mix(0.20, 0.07, k) + s.pace * mix(0.10, 0.03, k);
    let mut net = false;
    let sd = mix(0.10, 0.05, k) + 0.08 * s.stretch;
    x += luck.gauss() * sd;
    z += luck.gauss() * sd;
    if luck.unit() < miss {
        // Se nota de qué ha fallado: la cortada se queda y la liftada se va.
        let kind = luck.unit() - s.coming.top * 0.5;
        if kind > 0.5 {
            net = true;
        } else if kind > 0.2 && s.coming.drift.abs() < 0.4 {
            z = LONG + 0.10 + luck.unit() * 0.45;
        } else {
            let way = if s.coming.drift.abs() > 0.4 { s.coming.drift * s.end } else { x };
            x = (HALF + 0.08 + luck.unit() * 0.25) * if way < 0.0 { -1.0 } else { 1.0 };
        }
    } else {
        (x, z) = (x.clamp(-0.68, 0.68), z.clamp(0.45, LONG - 0.08));
    }
    let far = (s.from.z.abs() + z) / 2.7;
    Shot { to: Vec3::new(x * s.end, 0.0, -s.end * z), time: (mix(0.60, 0.33, power) * far).max(0.27), top, side, margin: mix(0.10, 0.045, k), net, power, serve: false }
}

pub fn think_serve(end: f32, skill: f32, luck: &mut Luck) -> Shot {
    let power = (mix(0.10, 0.75, skill) + luck.gauss() * 0.12).clamp(0.0, 1.0);
    let fancy = luck.unit() < mix(0.05, 0.6, skill);
    let (top, side) = match (luck.unit() * 3.0) as u32 {
        0 if fancy => (0.8, 0.0),
        1 if fancy => (-0.8, 0.0),
        _ if fancy => (0.0, 0.8 * luck.both().signum()),
        _ => (0.1, 0.0),
    };
    Shot { to: Vec3::new(luck.both() * mix(0.25, 0.60, skill) * end, 0.0, -end * mix(0.75, 1.12, luck.unit())), top, side, power, serve: true, ..default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: Vec3 = Vec3::new(0.0, 1.06, 1.8);

    fn go(s: Swing, source: Source, u: f32, stroke: Stroke, coming: Incoming, strict: f32) -> Shot {
        hit(&s, source, u, stroke, FROM, 1.0, coming, &Touchiness::level(strict), Vec2::ZERO)
    }

    fn plain(s: Swing, u: f32) -> Shot {
        go(s, Source::Sensors, u, Stroke::Forehand, default(), 0.0)
    }

    #[test]
    fn the_moment_and_the_sweep_decide_the_side() {
        let x = |u, stroke, side| go(Swing::new(0.8).side(side), Source::Sensors, u, stroke, default(), 0.5).to.x;
        assert!(x(-0.8, Stroke::Forehand, 0.0) < -0.3 && x(0.8, Stroke::Forehand, 0.0) > 0.3);
        assert!(x(-0.8, Stroke::Backhand, 0.0) > 0.3 && x(0.8, Stroke::Backhand, 0.0) < -0.3);
        assert!(x(0.0, Stroke::Forehand, -1.0) < -0.15 && x(0.0, Stroke::Backhand, 1.0) > 0.15);
        // Con el dedo o las teclas se señala del todo.
        assert!(go(Swing::new(0.6).side(0.9), Source::Touch, 0.0, Stroke::Forehand, default(), 0.0).to.x > 0.4);
    }

    #[test]
    fn a_harder_swing_is_a_faster_ball() {
        let t = |p| plain(Swing::new(p), 0.0).time;
        assert!(t(1.2) < t(0.7) && t(0.7) < t(0.3) && t(1.3) >= 0.24);
        assert!(plain(Swing::new(0.8), 0.9).time > plain(Swing::new(0.8), 0.0).time, "a destiempo sale floja");
    }

    #[test]
    fn the_wrist_adds_the_spin_the_sweep_says() {
        let e = |side: f32, lift: f32, spin: f32| plain(Swing::new(0.7).side(side).lift(lift).spin(spin), 0.0);
        assert_eq!(e(0.0, 0.9, 0.8).trick(), "Liftada");
        assert_eq!(e(0.0, -0.9, 0.8).trick(), "Cortada");
        assert_eq!(e(0.9, 0.0, -0.8).trick(), "Lateral");
        assert!(e(0.9, 0.0, 0.8).side > 0.5 && e(-0.9, 0.0, 0.8).side < -0.5);
        assert_eq!(e(0.0, 0.9, 0.0).trick(), "");
        assert!(e(0.0, -0.9, 0.0).top < -0.2);
    }

    #[test]
    fn the_rivals_spin_shows_in_the_return() {
        let (lift, cut) = (Incoming { top: 0.9, drift: 0.0 }, Incoming { top: -0.9, drift: 0.0 });
        let flat = Swing::new(0.7);
        let long = |c| go(flat, Source::Sensors, 0.0, Stroke::Forehand, c, 1.0).to.z;
        assert!(long(lift) < long(default()) - 0.15, "la liftada se va larga");
        assert!(go(flat, Source::Sensors, 0.0, Stroke::Forehand, cut, 1.0).net, "la cortada se queda en la red");
        assert!(!go(flat.lift(0.9).spin(0.7), Source::Sensors, 0.0, Stroke::Forehand, cut, 1.0).net, "levantándola, pasa");
        let drift = Incoming { top: 0.0, drift: 0.9 };
        assert!(go(flat, Source::Sensors, 0.0, Stroke::Forehand, drift, 1.0).to.x > 0.15);
        // En fácil no hay que saber de efectos.
        assert_eq!(go(flat, Source::Sensors, 0.0, Stroke::Forehand, cut, 0.0).to, go(flat, Source::Sensors, 0.0, Stroke::Forehand, default(), 0.0).to);
        assert!(!go(flat, Source::Sensors, 0.0, Stroke::Forehand, cut, 0.0).net);
    }

    /// En fácil, todo lo que toca una persona entra, haga lo que haga.
    #[test]
    fn on_easy_whatever_you_hit_goes_in() {
        let mut luck = Luck::new(4);
        let easy = Touchiness::level(0.0);
        for k in 0..300 {
            let s = Swing { power: luck.unit() * 1.3, side: luck.both(), lift: luck.both(), spin: luck.both(), ago: 0.0 };
            let source = [Source::Sensors, Source::Touch, Source::Keys][k % 3];
            let end = if k % 2 == 0 { 1.0 } else { -1.0 };
            let from = Vec3::new(luck.both() * 0.8, 0.85 + 0.4 * luck.unit(), end * (1.3 + 0.9 * luck.unit()));
            let coming = Incoming { top: luck.both(), drift: luck.both() };
            let shot = hit(&s, source, luck.both(), Stroke::RALLY[k % 2], from, end, coming, &easy, luck.pair());
            let t = Track::of(shot.launch(from), 2);
            assert!(!t.netted && t.bounces.first().is_some_and(|b| b.1.z * end < 0.0), "{s:?} desde {from}: {shot:?} {:?}", t.bounces);
            let serve = first(&s, source, end, luck.pair());
            let t = Track::of(serve.launch(Vec3::new(0.2, 0.96, 1.5 * end)), 2);
            assert!(t.bounces.len() == 2 && t.bounces[0].1.z * end > 0.0 && t.bounces[1].1.z * end < 0.0, "{serve:?}");
        }
    }
}
