//! Golpes: del gesto de una persona a la bola que sale de la raqueta. Moviendo el móvil, la bola va
//! **hacia donde se lleva el golpe**; con el dedo o las teclas, la dirección la decide sobre todo el
//! momento. La fuerza da la velocidad, la muñeca el efecto y el sentido del gesto si es un globo o una
//! dejada. Funciones puras; los sitios se dan con los ejes de la pista (ver `physics`).
//!
//! Cada equipo tiene un fondo: `end` es +1 si está del lado de `z` positivo y −1 si no. La derecha
//! de quien juega en ese fondo, mirando a la red, es `x · end`.

use bevy::prelude::*;

use super::physics::*;
use crate::motion::{Source, Swing};

/// Con qué se le da a la bola.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stroke {
    Forehand,
    Backhand,
    /// Volea por la derecha y por la izquierda.
    VolleyRight,
    VolleyLeft,
    Smash,
    Serve,
}

impl Stroke {
    pub const RALLY: [Stroke; 5] = [Stroke::Forehand, Stroke::Backhand, Stroke::VolleyRight, Stroke::VolleyLeft, Stroke::Smash];

    /// Dónde golpea la raqueta respecto a los pies: a su derecha, arriba y hacia la red. Son las
    /// medidas del avatar (`Action::beat`, en el impacto).
    pub fn reach(self) -> Vec3 {
        match self {
            Stroke::Forehand => Vec3::new(0.80, 0.90, 0.45),
            Stroke::Backhand => Vec3::new(-0.59, 0.90, 0.50),
            Stroke::VolleyRight => Vec3::new(0.60, 1.40, 0.54),
            Stroke::VolleyLeft => Vec3::new(-0.48, 1.38, 0.53),
            Stroke::Smash => Vec3::new(0.16, 2.18, 0.44),
            Stroke::Serve => Vec3::new(0.16, 2.12, 0.44),
        }
    }

    /// Lo mismo para un tenista más bajo o más alto: 1 es la talla de esas medidas. La raqueta no
    /// crece con él.
    fn sized(self, tall: f32) -> Vec3 {
        self.reach() * Vec3::new(0.5 + 0.5 * tall, 0.2 + 0.8 * tall, 0.5 + 0.5 * tall)
    }

    /// Alturas a las que llega sin descomponerse.
    pub fn heights(self, tall: f32) -> (f32, f32) {
        let up = self.sized(tall).y;
        match self {
            Stroke::Forehand | Stroke::Backhand => (0.35, 1.45),
            Stroke::VolleyRight | Stroke::VolleyLeft => (0.55, 1.95),
            Stroke::Smash => (up - 0.14, up + 0.30),
            Stroke::Serve => (up - 0.22, up + 0.30),
        }
    }

    /// El mismo golpe por el otro lado del cuerpo, si quien juega tiene ahí la raqueta.
    pub fn on(self, right: bool) -> Self {
        match self {
            Stroke::Forehand | Stroke::Backhand => if right { Stroke::Forehand } else { Stroke::Backhand },
            Stroke::VolleyRight | Stroke::VolleyLeft => if right { Stroke::VolleyRight } else { Stroke::VolleyLeft },
            s => s,
        }
    }

    pub fn volley(self) -> bool {
        matches!(self, Stroke::VolleyRight | Stroke::VolleyLeft)
    }

    /// Los pies, para darle a una bola que va a estar en `ball`.
    pub fn stand(self, ball: Vec3, end: f32, tall: f32) -> Vec2 {
        let r = self.sized(tall);
        Vec2::new(ball.x - r.x * end, ball.z + r.z * end)
    }

    /// Y al revés: el punto de impacto de quien está ahí.
    pub fn contact(self, feet: Vec2, end: f32, tall: f32) -> Vec3 {
        let r = self.sized(tall);
        Vec3::new(feet.x + r.x * end, r.y, feet.y - r.z * end)
    }

    /// Pronto, la bola cruza hacia el lado contrario al de la raqueta.
    fn hand(self) -> f32 {
        if matches!(self, Stroke::Backhand | Stroke::VolleyLeft) { -1.0 } else { 1.0 }
    }
}

/// Qué clase de bola sale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Style {
    #[default]
    Drive,
    Lob,
    Drop,
    Smash,
    Serve,
}

/// Lo que se quiere hacer con la bola, antes de calcular su vuelo.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Shot {
    /// Dónde bota.
    pub to: Vec3,
    /// Lo que tarda; si no pasa la red, tardará más.
    pub time: f32,
    /// De −1 (cortada) a 1 (liftada).
    pub top: f32,
    pub side: f32,
    /// Sobra sobre la red.
    pub margin: f32,
    pub style: Style,
    /// Se va a la red.
    pub net: bool,
}

impl Shot {
    pub fn launch(&self, from: Vec3) -> Ball {
        let (ball, _) = over(from, self.to, self.time, self.top, self.side, self.margin);
        if self.net { into_net(ball) } else { ball }
    }
}

/// Cuánto se le perdona a una persona.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touchiness {
    /// La raqueta sigue al móvil.
    pub arm: bool,
    /// Segundos que puede adelantarse y retrasarse. Retrasarse, menos: la bola ya ha pasado.
    pub early: f32,
    pub late: f32,
    /// Lo que más se abre una bola, en metros desde el centro. Más de `HALF`, se sale.
    pub wide: f32,
    /// Metros de más en la bola más larga.
    pub long: f32,
    /// Segundos sin poder repetir tras un golpe al aire.
    pub rest: f32,
    /// De 0 a 1: lo a menudo que un golpe muy a destiempo se queda en la red.
    pub strict: f32,
}

impl Touchiness {
    /// Según el nivel de la partida, de 0 a 1; por debajo de 0, con ayuda.
    pub fn level(k: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * k;
        Self { arm: false, early: mix(0.36, 0.24), late: mix(0.30, 0.19), wide: mix(4.5, 6.9), long: mix(-0.9, 0.9), rest: mix(0.35, 0.8), strict: k.max(0.0) }
    }

    /// Para quien lleva la raqueta con el móvil: mucho antes de tiempo se ve que la bola no está ahí.
    pub fn by_hand(self, arm: bool) -> Self {
        if arm && !self.arm { Self { arm, early: self.early * 0.75, ..self } } else { self }
    }

    /// Segundos antes del impacto en los que está el momento ideal.
    pub fn lead(&self) -> f32 {
        if self.arm { QUICK } else { LEAD }
    }
}

/// El momento ideal va por delante del impacto, para que al brazo del avatar le dé tiempo a
/// bajar: es cuando se cierra el aro de la bola.
pub const LEAD: f32 = 0.18;
/// Con la raqueta siguiendo al móvil no hay brazo que bajar: la bola sale cuando pasa la raqueta. Solo
/// se adelanta lo que se tarda en saber que aquello era un golpe.
pub const QUICK: f32 = 0.07;
/// Hasta aquí, un golpe es «perfecto»: parte de la ventana.
pub const SWEET: f32 = 0.26;

/// Lo bien que se ha medido el momento: −1 lo más pronto, 0 clavado, 1 lo más tarde. `None`, fuera
/// de la ventana. `late` son los segundos de retraso respecto al instante ideal.
pub fn timing(late: f32, t: &Touchiness) -> Option<f32> {
    let u = late / if late < 0.0 { t.early } else { t.late };
    (u.abs() <= 1.0).then_some(u)
}

/// Hacia qué lado sale la bola, de −1 a 1: lo que dice el brazo o, con el dedo y las teclas, el momento.
/// `cross` es el lado al que cruza un golpe que llega tarde.
fn bearing(s: &Swing, source: Source, u: f32, cross: f32) -> f32 {
    let side = s.side.clamp(-1.0, 1.0);
    let (arm, moment) = if source == Source::Sensors { (1.0, 0.15) } else { (0.5, 1.0) };
    (u * cross * moment + side * arm).clamp(-1.0, 1.0)
}

/// El golpe de una persona. `u` es su momento (`timing`), `noise` dos números al azar de −1 a 1.
pub fn hit(s: &Swing, source: Source, u: f32, stroke: Stroke, from: Vec3, end: f32, t: &Touchiness, noise: Vec2) -> Shot {
    let power = s.power.clamp(0.0, 1.3) / 1.3;
    let right = bearing(s, source, u, stroke.hand());
    let gone = |x: f32| x.clamp(-t.wide, t.wide);
    let x = gone((from.x * end * 0.45 + right * 5.4 + noise.x * (0.2 + 0.4 * u.abs())) * (1.0 - 0.25 * (1.0 - right.abs()))) * end;
    // Rodar la muñeca hacia dentro lifta; hacia fuera, corta.
    let top = (0.28 - s.spin * stroke.hand() * 0.85).clamp(-0.9, 0.95);
    let clean = 1.0 - u.abs();
    // Hacia arriba y con calma, un globo; hacia abajo y sin fuerza, una dejada.
    let calm = match source {
        Source::Sensors => s.power < 0.75 && s.lift > 0.72,
        Source::Touch => s.power < 0.42 && s.lift > 0.6,
        Source::Keys => s.power < 0.8 && s.lift > 0.5,
    };
    let net = from.z.abs();
    if stroke == Stroke::Smash {
        let z = 7.2 + 3.2 * power + noise.y * 0.4;
        return Shot { to: Vec3::new(x * 0.95, 0.0, -end * z), time: 0.035 * (net + z) * (1.15 - 0.35 * power), top: 0.1, side: 0.0, margin: 0.10, style: Style::Smash, net: false };
    }
    if calm && net > 5.0 {
        let z = 10.3 + noise.y * 0.5 + t.long * 0.5;
        return Shot { to: Vec3::new(x * 0.8, 0.0, -end * z), time: 2.1 + 0.02 * net, top: 0.2, side: 0.0, margin: 1.8, style: Style::Lob, net: false };
    }
    if s.lift < -0.62 && s.power < 0.9 {
        let z = 2.6 + 1.2 * power + noise.y * 0.5;
        return Shot { to: Vec3::new(x * 0.7, 0.0, -end * z), time: 0.75 + 0.05 * net, top: -0.75, side: 0.0, margin: 0.18, style: Style::Drop, net: false };
    }
    // Golpe normal: con más fuerza, más hondo y más rápido; a destiempo, sale mordida.
    let z = 7.0 + 4.6 * power.powf(0.8) + noise.y * (0.25 + 0.6 * (1.0 - clean)) - 1.2 * (0.35 - clean).max(0.0);
    let z = z.min(LONG + t.long);
    let far = (net + z) / 22.0;
    let quick = 1.72 - 0.78 * power;
    let sweet = if u.abs() < SWEET { 0.86 } else { 1.0 + 0.16 * (u.abs() - SWEET) };
    Shot { to: Vec3::new(x, 0.0, -end * z), time: (quick * sweet * far).max(0.42), top, side: 0.0, margin: 0.16 + 0.12 * (1.0 - power), style: Style::Drive, net: noise.y * 0.5 + 0.5 < (u.abs() - 0.5).max(0.0) * 1.7 * t.strict }
}

/// Segundos que la bola del saque pasa en el aire antes del golpe ideal.
pub const TOSS: f32 = 0.95;

/// El saque de una persona. `side`: +1 si saca desde la derecha. El segundo se asegura solo.
pub fn serve(s: &Swing, source: Source, u: f32, from: Vec3, end: f32, side: f32, second: bool, t: &Touchiness, noise: Vec2) -> Shot {
    let power = (s.power.clamp(0.0, 1.3) / 1.3).min(if second { 0.62 } else { 1.0 });
    let right = bearing(s, source, u, 1.0);
    // El cuadro de enfrente va del centro (0) a la línea de fuera (`SINGLES`), hacia la izquierda si
    // se saca desde la derecha. Con mucha exigencia, lo muy pasado se sale.
    let loose = if second { 0.0 } else { (t.wide - 5.0).max(0.0) * 0.9 };
    let across = (0.5 - right * side * (0.42 + 0.14 * loose)) * SINGLES + noise.x * 0.18;
    let z = 5.05 + 0.75 * power + noise.y * 0.25 + if u.abs() > 0.8 { loose * 0.8 } else { 0.0 };
    let clean = (1.0 - u.abs()).max(0.0);
    let time = 1.12 - 0.42 * power - 0.10 * clean;
    let top = if second { 0.7 } else { 0.35 };
    Shot { to: Vec3::new(-side * across * end, 0.0, -end * z), time, top, side: s.spin * 0.35, margin: if second { 0.25 } else { 0.10 }, style: Style::Serve, net: false }.held_in(from)
}

impl Shot {
    /// Un saque lento desde muy arriba no pasa por encima de la red por mucho: que no se quede.
    fn held_in(mut self, from: Vec3) -> Self {
        self.margin = self.margin.min((from.y - 1.0).max(0.08));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EASY: Touchiness = Touchiness { arm: false, early: 0.36, late: 0.30, wide: 4.5, long: -0.9, rest: 0.35, strict: 0.0 };

    fn go(s: Swing, source: Source, u: f32, stroke: Stroke) -> Shot {
        let from = if stroke.volley() { Vec3::new(1.0, 1.3, 3.0) } else { Vec3::new(1.0, 0.9, 11.5) };
        hit(&s, source, u, stroke, from, 1.0, &EASY, Vec2::ZERO)
    }

    fn lands(s: &Shot, from: Vec3) -> Vec3 {
        Track::of(s.launch(from), &Surface::HARD, 5.0).bounces[0].1
    }

    #[test]
    fn the_moment_decides_the_side_for_a_finger() {
        let x = |u, stroke| go(Swing::new(0.8), Source::Touch, u, stroke).to.x;
        // Derecha: pronto cruza a la izquierda, tarde se va a la derecha. El revés, al contrario.
        assert!(x(-0.8, Stroke::Forehand) < -3.0 && x(0.8, Stroke::Forehand) > 3.0);
        assert!(x(-0.8, Stroke::Backhand) > 3.0 && x(0.8, Stroke::Backhand) < -3.0);
        assert!(x(0.0, Stroke::Forehand).abs() < 1.0);
        // En el otro fondo, todo se ve al revés.
        let far = hit(&Swing::new(0.8), Source::Touch, -0.8, Stroke::Forehand, Vec3::new(-1.0, 0.9, -11.5), -1.0, &EASY, Vec2::ZERO);
        assert!(far.to.x > 3.0 && far.to.z > 0.0);
    }

    /// Moviendo el móvil, la bola va adonde se lleva el golpe, aunque llegue pronto o tarde.
    #[test]
    fn the_arm_decides_the_side() {
        for stroke in Stroke::RALLY {
            for u in [-0.9, 0.0, 0.9] {
                let x = |side| go(Swing::new(0.8).side(side), Source::Sensors, u, stroke).to.x - 0.45;
                assert!(x(-0.7) < -2.0 && x(0.7) > 2.0 && x(0.0).abs() < 1.2, "{stroke:?} {u}: {} {} {}", x(-0.7), x(0.0), x(0.7));
            }
        }
    }

    #[test]
    fn each_part_of_the_gesture_shows() {
        let soft = go(Swing::new(0.3), Source::Sensors, 0.0, Stroke::Forehand);
        let hard = go(Swing::new(1.2), Source::Sensors, 0.0, Stroke::Forehand);
        assert!(hard.time < soft.time - 0.3 && hard.to.z.abs() > soft.to.z.abs() + 1.0);
        let spun = |spin| go(Swing { spin, ..Swing::new(0.8) }, Source::Sensors, 0.0, Stroke::Forehand).top;
        assert!(spun(-0.7) > 0.6 && spun(0.7) < -0.2);
        let lob = go(Swing { lift: 0.9, ..Swing::new(0.5) }, Source::Sensors, 0.0, Stroke::Backhand);
        let drop = go(Swing { lift: -0.8, ..Swing::new(0.5) }, Source::Sensors, 0.0, Stroke::Backhand);
        assert_eq!((lob.style, drop.style), (Style::Lob, Style::Drop));
        // Con el dedo, deslizar deprisa hacia arriba es el golpe normal, y se puede señalar.
        let touch = |power, side| go(Swing { power, side, lift: 0.9, spin: 0.0, ago: 0.0 }, Source::Touch, 0.0, Stroke::Forehand);
        assert_eq!((touch(0.9, 0.0).style, touch(0.3, 0.0).style), (Style::Drive, Style::Lob));
        assert!(touch(0.9, 0.8).to.x > touch(0.9, -0.8).to.x + 2.0);
    }

    /// En fácil, todo lo que entra en la ventana pasa la red y cae dentro.
    #[test]
    fn on_easy_whatever_is_hit_goes_in() {
        for stroke in Stroke::RALLY {
            for u in [-1.0, -0.5, 0.0, 0.4, 1.0] {
                for power in [0.1, 0.6, 1.0, 1.3] {
                    for (lift, spin) in [(0.0, 0.0), (0.9, -1.0), (-0.9, 1.0), (0.3, 0.6)] {
                        for (x, z) in [(-5.5, 13.0), (0.0, 9.0), (4.5, 3.0)] {
                            let from = Vec3::new(x, stroke.reach().y, z);
                            let s = hit(&Swing { power, side: 0.0, lift, spin, ago: 0.0 }, Source::Sensors, u, stroke, from, 1.0, &EASY, Vec2::new(1.0, 1.0));
                            let at = lands(&s, from);
                            assert!(at.z < 0.0 && at.z > -LONG && at.x.abs() < HALF, "{stroke:?} {u} {power} {lift} desde {from}: {at}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn serves_land_in_the_box_across() {
        for end in [1.0, -1.0] {
            for side in [1.0, -1.0] {
                for second in [false, true] {
                    for u in [-1.0, -0.4, 0.0, 0.6, 1.0] {
                        for power in [0.1, 0.7, 1.3] {
                            let from = Vec3::new(side * end * 1.6, 2.12, end * 11.8);
                            let s = serve(&Swing::new(power), Source::Sensors, u, from, end, side, second, &EASY, Vec2::new(0.6, 0.6));
                            let at = lands(&s, from);
                            assert!(at.z * -end > 0.0 && at.z.abs() < SERVICE && (0.0..SINGLES).contains(&(at.x * -side * end)), "{end} {side} {u} {power}: {at}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn stance_and_contact_are_the_same_place() {
        for end in [1.0, -1.0] {
            for s in Stroke::RALLY {
                let ball = Vec3::new(1.5, s.reach().y, end * 9.0);
                assert!(s.contact(s.stand(ball, end, 1.0), end, 1.0).distance(ball) < 1e-4);
                let small = s.contact(s.stand(ball, end, 0.84), end, 0.84);
                assert!(small.xz().distance(ball.xz()) < 1e-4 && small.y < ball.y);
            }
        }
        // Una derecha se le da a la bola que queda a la derecha.
        assert!(Stroke::Forehand.stand(Vec3::new(0.0, 0.9, 9.0), 1.0, 1.0).x < 0.0 && Stroke::Forehand.stand(Vec3::new(0.0, 0.9, -9.0), -1.0, 1.0).x > 0.0);
    }

    #[test]
    fn the_window_is_wider_on_easy() {
        let (easy, hard) = (Touchiness::level(0.0), Touchiness::level(1.0));
        assert!(timing(0.29, &easy).is_some() && timing(0.29, &hard).is_none() && timing(-0.5, &easy).is_none());
        assert!(timing(-0.1, &hard).unwrap() < 0.0);
    }
}
