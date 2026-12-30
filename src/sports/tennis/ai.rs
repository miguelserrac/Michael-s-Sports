//! Lo que decide el juego por los tenistas: quién va a por la bola y dónde la espera (para todos) y
//! adónde tira la CPU. Una CPU falla como una persona: apunta bien y le sale algo peor, más cuanto
//! más corre, más largo es el peloteo y menos nivel tiene.

use bevy::prelude::*;

use super::physics::*;
use super::strokes::*;

/// Azar con semilla: la misma partida sale igual dos veces.
#[derive(Clone, Debug)]
pub struct Luck(u64);

impl Luck {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    /// De 0 a 1.
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32 / (1u64 << 24) as f32
    }

    /// De −1 a 1.
    pub fn both(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    pub fn pair(&mut self) -> Vec2 {
        Vec2::new(self.both(), self.both())
    }

    /// Normal, de desviación 1.
    pub fn gauss(&mut self) -> f32 {
        (0..6).map(|_| self.unit()).sum::<f32>() * std::f32::consts::SQRT_2 - 3.0 * std::f32::consts::SQRT_2
    }
}

pub fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// Aceleración de las piernas, en m/s².
pub const LEGS: f32 = 18.0;

/// Lo que se tarda en llegar a un sitio desde parado.
pub fn need(meters: f32, run: f32) -> f32 {
    if meters < 0.05 { 0.0 } else { meters / run + run / (2.0 * LEGS) + 0.08 }
}

/// Quién sale a por la bola.
#[derive(Clone, Copy, Debug)]
pub struct Runner {
    pub at: Vec2,
    pub run: f32,
    /// Lo que tarda en reaccionar.
    pub react: f32,
    pub human: bool,
    /// Su talla: 1 es la de `Stroke::reach`.
    pub tall: f32,
}

/// Un golpe por venir.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub who: usize,
    pub stroke: Stroke,
    /// Segundos desde que salió la bola hasta el golpe.
    pub t: f32,
    /// Punto de impacto y sitio de los pies.
    pub at: Vec3,
    pub stand: Vec2,
    /// Segundos que le sobran (o le faltan) para llegar.
    pub spare: f32,
}

/// El mejor golpe para una pareja contra una bola que ya vuela, `gone` segundos después de salir.
/// `serve`: hay que dejarla botar. `None` si nadie puede darle (red, fuera, doble bote).
pub fn plan(track: &Track, pair: &[(usize, Runner)], end: f32, gone: f32, serve: bool) -> Option<Plan> {
    let (bounce, spot) = *track.bounces.first()?;
    let good = spot.z * end > 0.0 && spot.z.abs() < LONG + 0.25 && spot.x.abs() < HALF + 0.25;
    if track.netted || spot.z * end <= 0.0 {
        return None;
    }
    let last = if good { track.seconds() } else { bounce };
    let mut best: Option<(f32, Plan)> = None;
    for (who, r) in pair {
        let mut t = gone + 0.2;
        while t < last {
            let p = track.at(t);
            let before = t < bounce;
            let near = p.z * end;
            // Antes del bote solo se volea cerca de la red; tras un saque, nunca.
            if near > 0.6 && !(before && (serve || near > 8.2 || !good)) && !(!before && t < bounce + 0.10) {
                for stroke in Stroke::RALLY {
                    let (low, high) = stroke.heights(r.tall);
                    if p.y < low || p.y > high || stroke.volley() && !before || !before && stroke == Stroke::Smash && near > 9.0 || before && !stroke.volley() && stroke != Stroke::Smash {
                        continue;
                    }
                    let stand = stroke.stand(p, end, r.tall);
                    let far = stand.distance(r.at);
                    let spare = t - gone - r.react - need(far, r.run);
                    let tall = (p.y - stroke.reach().y).abs();
                    let mut cost = tall * 0.8 + far * 0.10 + (-spare).max(0.0) * 7.0 + (0.12 - spare).clamp(0.0, 0.12) * 3.0 + t * 0.12;
                    cost += match stroke {
                        Stroke::Backhand | Stroke::VolleyLeft => 0.12,
                        Stroke::Smash => -0.45,
                        _ => 0.0,
                    };
                    if before {
                        // Desde atrás, mejor dejarla botar. Y nadie reacciona a una volea a bocajarro.
                        cost += (near - 5.0).max(0.0) * 0.5 + (0.5 - (t - gone)).max(0.0) * if r.human { 5.0 } else { 2.0 };
                    } else {
                        cost += (bounce + 0.28 - t).max(0.0) * 2.0;
                    }
                    if r.human {
                        cost -= 0.3;
                    }
                    if best.is_none_or(|b| cost < b.0) {
                        best = Some((cost, Plan { who: *who, stroke, t, at: p, stand, spare }));
                    }
                }
            }
            t += Track::TICK;
        }
    }
    best.map(|b| b.1)
}

/// Lo que ve una CPU al ir a golpear.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    pub from: Vec3,
    pub end: f32,
    pub stroke: Stroke,
    /// Dónde están los de enfrente y si son personas.
    pub rivals: [(Vec2, bool); 2],
    /// Lo bien que juega, de 0 a 1.
    pub skill: f32,
    /// Golpes que lleva el peloteo.
    pub strokes: u32,
    /// Lo apurado que llega, de 0 a 1.
    pub stretch: f32,
}

/// El golpe de una CPU.
pub fn think(s: &Scene, luck: &mut Luck) -> Shot {
    let net = s.from.z.abs();
    let far = |side: f32, z: f32| Vec2::new(side, -s.end * z);
    let up = s.rivals.map(|r| r.0.y.abs() < 6.5);
    let close = net < 6.5;
    let mut best = (f32::MIN, Style::Drive, Vec2::ZERO);
    let depths: &[f32] = if close { &[9.6, 7.4, 5.2] } else { &[10.4, 9.0, 7.4] };
    for x in [-4.7, -3.2, -1.6, 0.0, 1.6, 3.2, 4.7f32] {
        for z in depths {
            let to = far(x, *z);
            // Hueco que dejan los de enfrente; de lado cuesta más llegar que de fondo.
            let gap = s.rivals.iter().map(|(p, _)| ((p.x - to.x) * Vec2::X + (p.y - to.y) * 0.55 * Vec2::Y).length()).fold(9.0, f32::min).min(4.5);
            // Y quien está en la red corta lo que le pasa cerca.
            let cut = s.rivals.iter().zip(up).filter(|(_, up)| *up).map(|((p, _), _)| {
                let k = ((s.from.z - p.y) / (s.from.z - to.y)).clamp(0.0, 1.0);
                (1.5 - (s.from.x + (to.x - s.from.x) * k - p.x).abs()).max(0.0)
            }).sum::<f32>();
            let edge = (x.abs() - 3.6).max(0.0) + (z - 9.8).max(0.0) * 0.6;
            // Con poco nivel se busca a la gente, no el hueco: así se pelotea.
            let nice = s.rivals.iter().filter(|r| r.1).map(|(p, _)| (p.x - to.x).abs()).fold(6.0, f32::min);
            let value = gap * mix(0.15, 1.0, s.skill) - cut * mix(0.6, 1.8, s.skill) - edge * mix(0.9, 0.45, s.skill) - nice * mix(0.35, 0.0, (s.skill * 1.6).min(1.0)) + luck.gauss() * mix(1.3, 0.55, s.skill);
            if value > best.0 {
                best = (value, Style::Drive, to);
            }
        }
    }
    if s.stroke != Stroke::Smash {
        // Los dos en la red: globo. Los dos atrás y yo cerca: dejada.
        let lob = if up[0] && up[1] { 0.45 } else if up[0] || up[1] { 0.10 } else { 0.02 } + s.stretch * 0.25;
        let drop = if close && !up[0] && !up[1] { 0.22 * s.skill } else { 0.02 };
        let k = luck.unit();
        if net > 7.0 && k < lob {
            best = (0.0, Style::Lob, far(best.2.x * 0.7, 10.2));
        } else if k > 1.0 - drop {
            best = (0.0, Style::Drop, far(best.2.x, 3.0));
        }
    } else {
        best.1 = Style::Smash;
    }
    let (_, style, mut to) = best;
    // Los nervios: un peloteo largo pesa.
    let tired = 1.0 + 0.14 * (s.strokes.saturating_sub(3)) as f32;
    let sd = (mix(0.85, 0.34, s.skill) + 0.7 * s.stretch) * tired.min(2.2);
    to.x += luck.gauss() * sd * 0.62;
    to.y += luck.gauss() * sd * 0.62;
    let blunder = (mix(0.15, 0.028, s.skill) * tired.min(3.5) + 0.26 * s.stretch) * if style == Style::Smash { 0.7 } else { 1.0 };
    let bad = luck.unit() < blunder;
    let mut net_ball = false;
    if bad {
        match (luck.unit() * 3.0) as u32 {
            0 => net_ball = true,
            1 => to.y = -s.end * (LONG + 0.3 + luck.unit() * 1.3),
            _ => to.x = (HALF + 0.2 + luck.unit() * 0.9) * if to.x < 0.0 { -1.0 } else { 1.0 },
        }
    } else {
        // Lo que no es un error, dentro, aunque sea por poco.
        let (wide, long) = (HALF - 0.12, LONG - 0.15);
        to = Vec2::new(to.x.clamp(-wide, wide), -s.end * (to.y * -s.end).clamp(1.8, long));
    }
    let len = (net + to.y.abs()) / 22.0;
    let pace = mix(1.66, 1.00, s.skill) + luck.gauss() * 0.07 + 0.22 * s.stretch;
    let (time, top, margin) = match style {
        Style::Lob => (mix(2.4, 2.15, s.skill), 0.15, 1.9),
        Style::Drop => (0.8 + 0.05 * net, -0.7, 0.2),
        Style::Smash => (len * mix(1.15, 0.85, s.skill), 0.1, 0.12),
        _ => ((len * pace).max(0.45), if s.stretch > 0.5 { -0.3 } else { mix(0.15, 0.55, luck.unit()) }, mix(0.5, 0.22, s.skill)),
    };
    Shot { to: Vec3::new(to.x, 0.0, to.y), time, top, side: 0.0, margin, style, net: net_ball }
}

/// El saque de una CPU. `side`: +1 si saca desde la derecha.
pub fn think_serve(from: Vec3, end: f32, side: f32, second: bool, skill: f32, luck: &mut Luck) -> Shot {
    let aim = [0.14, 0.5, 0.86][(luck.unit() * 3.0) as usize % 3];
    let aim = mix(0.5, aim, mix(0.3, 1.0, skill) * if second { 0.5 } else { 1.0 });
    let sd = mix(0.34, 0.20, skill);
    let across = (aim * SINGLES + luck.gauss() * sd).max(0.1);
    let across = if second { across.min(SINGLES - 0.15) } else { across };
    let mut z = mix(5.2, 5.9, skill) + luck.gauss() * sd * 0.75;
    let mut net = false;
    // Fallos de saque: uno de cada cuatro o cinco primeros, y muy de vez en cuando el segundo.
    if luck.unit() < if second { mix(0.12, 0.06, skill) } else { 0.17 } {
        net = luck.unit() < 0.4;
        z = SERVICE + 0.2 + luck.unit() * 0.7;
    } else if second {
        z = z.min(SERVICE - 0.25);
    }
    let time = if second { mix(1.15, 0.90, skill) } else { mix(1.02, 0.66, skill) } + luck.gauss() * 0.03;
    let top = if second { 0.75 } else { 0.35 };
    let _ = from;
    Shot { to: Vec3::new(-side * across * end, 0.0, -end * z), time, top, side: luck.both() * 0.25, margin: if second { 0.25 } else { 0.08 }, style: Style::Serve, net }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runner(x: f32, z: f32) -> Runner {
        Runner { at: Vec2::new(x, z), run: 5.0, react: 0.15, human: false, tall: 1.0 }
    }

    fn incoming(to: Vec3, time: f32) -> Track {
        let (b, _) = over(Vec3::new(0.0, 0.9, -11.5), to, time, 0.3, 0.0, 0.3);
        Track::of(b, &Surface::HARD, 5.0)
    }

    #[test]
    fn the_nearest_one_goes_and_gets_there() {
        let t = incoming(Vec3::new(3.0, 0.0, 9.0), 1.5);
        let p = plan(&t, &[(0, runner(-2.6, 11.8)), (1, runner(2.6, 11.8))], 1.0, 0.0, false).unwrap();
        assert!(p.who == 1 && p.spare > 0.0, "{p:?}");
        assert!((0.35..1.45).contains(&p.at.y) && p.t > t.bounces[0].0);
        assert!(p.stroke.contact(p.stand, 1.0, 1.0).xz().distance(p.at.xz()) < 1e-3);
    }

    #[test]
    fn at_the_net_it_is_volleyed_and_a_serve_never_is() {
        let t = incoming(Vec3::new(2.0, 0.0, 10.0), 1.0);
        let pair = [(0, runner(0.9, 3.4)), (1, runner(-2.6, 11.8))];
        let p = plan(&t, &pair, 1.0, 0.0, false).unwrap();
        assert!(p.who == 0 && p.stroke.volley() && p.t < t.bounces[0].0, "{p:?}");
        assert!(plan(&t, &pair, 1.0, 0.0, true).unwrap().t > t.bounces[0].0);
    }

    #[test]
    fn balls_going_out_or_to_the_net_are_left_alone() {
        let pair = [(0, runner(2.6, 11.8)), (1, runner(-2.6, 11.8))];
        assert!(plan(&incoming(Vec3::new(1.0, 0.0, 13.5), 1.4), &pair, 1.0, 0.0, false).is_none());
        let (b, _) = over(Vec3::new(0.0, 0.9, -11.5), Vec3::new(0.0, 0.0, 9.0), 1.4, 0.3, 0.0, 0.3);
        assert!(plan(&Track::of(into_net(b), &Surface::HARD, 5.0), &pair, 1.0, 0.0, false).is_none());
    }

    #[test]
    fn high_lobs_are_smashed() {
        let (b, _) = over(Vec3::new(0.0, 0.9, -11.5), Vec3::new(1.0, 0.0, 6.0), 2.2, 0.0, 0.0, 1.0);
        let p = plan(&Track::of(b, &Surface::HARD, 5.0), &[(0, runner(1.0, 4.5)), (1, runner(-3.0, 11.8))], 1.0, 0.0, false).unwrap();
        assert_eq!((p.who, p.stroke), (0, Stroke::Smash));
    }

    /// Mejor nivel, menos fallos y bolas más rápidas; y nadie es infalible.
    #[test]
    fn better_players_miss_less_and_hit_harder() {
        let rate = |skill: f32| {
            let mut luck = Luck::new(7);
            let (mut out, mut time) = (0, 0.0);
            for k in 0..3000 {
                let from = Vec3::new((k % 9) as f32 - 4.0, 0.9, 11.5);
                let s = think(&Scene { from, end: 1.0, stroke: Stroke::Forehand, rivals: [(Vec2::new(2.0, -3.4), false), (Vec2::new(-2.0, -11.8), false)], skill, strokes: 3, stretch: 0.0 }, &mut luck);
                let t = Track::of(s.launch(from), &Surface::HARD, 5.0);
                let at = t.bounces[0].1;
                out += usize::from(t.netted || at.x.abs() > HALF || at.z < -LONG || at.z > 0.0);
                time += s.time;
            }
            (out as f32 / 3000.0, time / 3000.0)
        };
        let (easy, hard, champion) = (rate(0.35), rate(0.86), rate(1.0));
        assert!(easy.0 > hard.0 && hard.0 >= champion.0 && champion.0 > 0.01 && easy.0 < 0.2, "{easy:?} {hard:?} {champion:?}");
        assert!(easy.1 > hard.1 + 0.15 && hard.1 > champion.1);
    }

    #[test]
    fn serves_mostly_go_in_and_second_ones_almost_always() {
        let good = |second: bool, skill: f32| {
            let mut luck = Luck::new(3);
            let from = Vec3::new(1.6, 2.12, 11.8);
            (0..2000).filter(|_| {
                let s = think_serve(from, 1.0, 1.0, second, skill, &mut luck);
                let t = Track::of(s.launch(from), &Surface::HARD, 5.0);
                let at = t.bounces[0].1;
                !t.netted && at.z < 0.0 && at.z > -SERVICE && at.x <= 0.0 && at.x > -SINGLES
            }).count() as f32 / 2000.0
        };
        for skill in [0.35, 0.62, 0.86, 1.0] {
            let (first, second) = (good(false, skill), good(true, skill));
            assert!((0.55..0.92).contains(&first) && second > 0.9, "{skill}: {first} {second}");
        }
    }
}
