//! Del gesto a la bola: qué tiro sale de un balanceo, cómo apunta la CPU y cuánto falla. Sin
//! azar propio: quien llama pone los números.

use bevy::math::{Vec2, Vec3};

use super::lane::{self, LANE};
use super::physics::{Kind, Launch, Solid, World};
use super::stage::Run;
use crate::motion::Swing;

/// Radianes de un brazo del todo cruzado, en una pista normal.
pub const AIM: f32 = 0.085;

/// Lo que se puede mover quien tira a cada lado antes de lanzar.
pub const SHIFT: f32 = 0.40;

/// Sube despacio cerca de cero: un temblor de la muñeca no cuenta, un gesto claro sí.
fn eased(v: f32, k: f32) -> f32 {
    v * (k + (1.0 - k) * v.abs())
}

/// La bola que sale de un gesto hecho desde `x`. La fuerza da la velocidad; la dirección del
/// brazo, el rumbo (hasta `aim` radianes); y la muñeca, el efecto.
pub fn launch(s: &Swing, x: f32, aim: f32) -> Launch {
    Launch { x, angle: aim * eased(s.side, 0.45), speed: 4.8 + 4.2 * s.power.clamp(0.1, 1.25), spin: eased(s.spin, 0.25) }
}

/// Con ayuda: menos efecto sin querer, y el rumbo, más de la mitad corregido hacia los bolos que quedan.
pub fn steer(w: &World, l: Launch) -> Launch {
    let up: Vec<Vec3> = w.pins.iter().filter(|p| p.standing(w.deck)).map(|p| p.pos).collect();
    let spin = l.spin * 0.6;
    // Lo que tuerce la bola por el camino, a ojo.
    let drift = 0.57 * spin;
    let Some(front) = up.iter().copied().max_by(|a, b| a.z.total_cmp(&b.z)) else { return l };
    let to = |p: Vec3| l.x + l.angle.tan() * -p.z + drift;
    let (x, far) = if up.len() >= 10 {
        // Con todos en pie, al lado del primero: por ahí caen más.
        (up.iter().map(|p| p.x).sum::<f32>() / up.len() as f32 + 0.05f32.copysign(to(front)), -front.z)
    } else {
        let p = up.iter().copied().min_by(|a, b| (to(*a) - a.x).abs().total_cmp(&(to(*b) - b.x).abs())).unwrap_or(front);
        (p.x, -p.z)
    };
    let best = ((x - l.x - drift) / far.max(1.0)).atan();
    Launch { angle: l.angle + (best - l.angle) * 0.6, spin, ..l }
}

pub fn kmh(speed: f32) -> f32 {
    speed * 3.6
}

/// Lo que falla una CPU según lo bien que juega: cuatro números al azar de media 0 y desviación 1
/// se convierten en un pequeño error de sitio, rumbo, fuerza y efecto.
pub fn slip(l: Launch, prowess: f32, r: [f32; 4]) -> Launch {
    let k = 2.1 * (1.06 - prowess).max(0.0).powf(1.6);
    Launch { x: l.x + 0.012 * k * r[0], angle: l.angle + (0.0010 + 0.0125 * k) * r[1], speed: l.speed * (1.0 + 0.07 * k * r[2]), spin: (l.spin + (0.01 + 0.16 * k) * r[3]).clamp(-1.0, 1.0) }
}

/// Tiro de libro para un pleno: entra por el bolsillo con algo de efecto. `left`, en espejo.
pub fn pocket(left: bool) -> Launch {
    let k = if left { -1.0 } else { 1.0 };
    Launch { x: 0.20 * k, angle: 0.0046 * k, speed: 7.6, spin: -0.42 * k }
}

/// Lo que cae con un tiro, jugándolo entero en una copia de la pista.
pub fn preview(w: &World, l: Launch) -> usize {
    let mut w = w.clone();
    let up = w.standing();
    w.launch(l);
    for k in 0..480 * 6 {
        w.step();
        if k % 24 == 0 && w.ball.is_some_and(|b| b.pos.y < -0.2 || b.pos.z < -LANE - 1.2) && w.settled() {
            break;
        }
    }
    up - w.standing()
}

/// Tiros que prueba la CPU cuando quedan bolos sueltos: rectos, de lado a lado de la pista.
pub fn candidates(up: &[Vec2]) -> Vec<Launch> {
    let mut v = vec![];
    for p in up {
        for off in [-0.11, -0.055, 0.0, 0.055, 0.11] {
            let to = p.x + off;
            if to.abs() > lane::HALF - 0.04 || v.iter().any(|l: &Launch| (l.x + l.angle * -p.y - to).abs() < 0.02) {
                continue;
            }
            // Cruzando la pista hay más madera que pisar.
            let x = (-0.7 * to).clamp(-SHIFT, SHIFT);
            v.push(Launch { x, angle: ((to - x) / -p.y).atan(), speed: 7.2, spin: 0.0 });
        }
    }
    v
}

/// De los tiros probados, el que más tira; y entre iguales, el que tiene mejores vecinos: el que
/// perdona un fallo.
pub fn choose(tried: &[(Launch, usize)]) -> Option<Launch> {
    let near = |l: &Launch| tried.iter().filter(|(o, _)| (o.angle - l.angle).abs() < 0.0045).map(|(_, n)| *n as f32).sum::<f32>() / tried.iter().filter(|(o, _)| (o.angle - l.angle).abs() < 0.0045).count().max(1) as f32;
    tried.iter().max_by(|a, b| (a.1 as f32 + 0.8 * near(&a.0)).total_cmp(&(b.1 as f32 + 0.8 * near(&b.0)))).map(|t| t.0)
}

/// La CPU piensa su tiro a ratos: unos pocos ensayos por fotograma, y nunca un tirón.
#[derive(Default)]
pub struct Planner {
    left: Option<Vec<Launch>>,
    tried: Vec<(Launch, usize)>,
}

impl Planner {
    /// Lo que piensa quien ocupa ese asiento. Devuelve el tiro cuando lo tiene claro.
    pub fn think(&mut self, run: &Run, seat: usize) -> Option<Launch> {
        if run.sweeping() {
            return None;
        }
        let up: Vec<Vec2> = run.world.pins.iter().filter(|p| p.standing(run.world.deck)).map(|p| Vec2::new(p.pos.x, p.pos.z)).collect();
        if up.len() == 10 || up.is_empty() {
            return Some(pocket(seat % 2 == 1));
        }
        let left = self.left.get_or_insert_with(|| candidates(&up));
        for l in left.drain(left.len().saturating_sub(2)..) {
            self.tried.push((l, preview(&run.world, l)));
        }
        left.is_empty().then(|| choose(&self.tried)).flatten()
    }
}

/// Pista de siempre, con sus canalones y su foso, y sin bolos.
pub fn classic() -> Vec<Solid> {
    lane::solids(lane::HALF, Kind::Lane, -1.0..LANE)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::sports::bowling::rules::Sheet;

    /// Azar que se repite.
    pub struct Dice(pub u64);

    impl Dice {
        pub fn unit(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            ((self.0 >> 20) & 0xff_ffff) as f32 / 16_777_216.0
        }

        pub fn bell(&mut self) -> f32 {
            ((0..6).map(|_| self.unit()).sum::<f32>() - 3.0) * 1.414
        }

        pub fn four(&mut self) -> [f32; 4] {
            [self.bell(), self.bell(), self.bell(), self.bell()]
        }
    }

    fn game(mut throw: impl FnMut(&World) -> Launch) -> u16 {
        let mut sheet = Sheet::new(crate::sports::bowling::rules::WHOLE);
        let mut w = World::new(classic());
        while !sheet.done() {
            let up = sheet.next().1 as usize;
            let left: Vec<Vec2> = if up == 10 { lane::ten() } else { w.pins.iter().filter(|p| p.standing(0.0)).map(|p| Vec2::new(p.foot().x, p.foot().z)).collect() };
            w.rack(&left);
            w.launch(throw(&w));
            for k in 0..480 * 8 {
                w.step();
                if k % 24 == 0 && w.ball.unwrap().pos.z < -LANE - 1.2 && w.settled() {
                    break;
                }
            }
            sheet.roll((up - w.standing()) as u8);
        }
        sheet.score()
    }

    fn mean(games: usize, mut throw: impl FnMut(&World) -> Launch) -> f32 {
        (0..games).map(|_| game(&mut throw) as f32).sum::<f32>() / games as f32
    }

    /// Los niveles se notan y ninguno es de piedra: el fácil lo gana cualquiera y la campeona ronda
    /// los doscientos.
    #[test]
    fn each_level_plays_as_it_should() {
        let mut d = Dice(88_172_645_463_325_252);
        let mut cpu = |prowess: f32| mean(14, |w| {
            let up: Vec<Vec2> = w.pins.iter().map(|p| p.spot).collect();
            let l = if up.len() == 10 { pocket(false) } else { choose(&candidates(&up).into_iter().map(|l| (l, preview(w, l))).collect::<Vec<_>>()).unwrap() };
            slip(l, prowess, d.four())
        });
        let [easy, normal, hard, champion] = [0.35, 0.62, 0.86, 1.0].map(&mut cpu);
        assert!((75.0..130.0).contains(&easy), "fácil: {easy}");
        assert!((125.0..175.0).contains(&normal), "normal: {normal}");
        assert!(hard > normal + 12.0, "difícil: {hard}");
        assert!((190.0..260.0).contains(&champion), "campeona: {champion}");
    }

    /// Una persona que apunta a ojo, y un niño que solo lanza hacia delante.
    #[test]
    fn people_enjoy_it_from_the_first_ball() {
        let mut d = Dice(4_101_842_887_655_102_017);
        let kid = mean(14, |_| launch(&Swing::new(0.6 + 0.15 * d.bell()).side(0.32 * d.bell()).spin((0.35 * d.bell()).clamp(-1.0, 1.0)), 0.0, AIM));
        assert!((70.0..130.0).contains(&kid), "{kid}");
        // Con ayuda, ese mismo niño tira bastantes más, pero no todos.
        let mut d = Dice(4_101_842_887_655_102_017);
        let helped = mean(14, |w| steer(w, launch(&Swing::new(0.6 + 0.15 * d.bell()).side(0.32 * d.bell()).spin((0.35 * d.bell()).clamp(-1.0, 1.0)), 0.0, AIM)));
        println!("niño: {kid}, con ayuda: {helped}");
        assert!(helped > kid + 15.0 && helped < 190.0, "{kid} {helped}");
        let mut d = Dice(99_991);
        let steady = mean(14, |w| {
            // Se coloca y apunta al primer bolo que queda, con un pulso normalito.
            let to = w.pins.iter().max_by(|a, b| a.pos.z.total_cmp(&b.pos.z)).map_or(0.0, |p| if w.pins.len() == 10 { 0.05 } else { p.pos.x });
            let side = (0..200).map(|k| k as f32 / 100.0 - 1.0).min_by(|a, b| { let e = |s: f32| (AIM * eased(s, 0.45) - to / LANE).abs(); e(*a).total_cmp(&e(*b)) }).unwrap();
            launch(&Swing::new(0.75 + 0.15 * d.bell()).side(side + 0.17 * d.bell()).spin((0.22 * d.bell()).clamp(-1.0, 1.0)), 0.0, AIM)
        });
        assert!((110.0..175.0).contains(&steady), "{steady}");
    }

    #[test]
    fn every_part_of_the_gesture_counts() {
        let of = |s: Swing| launch(&s, 0.1, AIM);
        assert!(of(Swing::new(1.0)).speed > of(Swing::new(0.4)).speed + 2.0);
        assert!(of(Swing::new(0.6).side(0.8)).angle > 0.03 && of(Swing::new(0.6).side(-0.8)).angle < -0.03);
        assert!(of(Swing::new(0.6).spin(0.9)).spin > 0.7);
        // El temblor de la mano, en cambio, casi no.
        assert!(of(Swing::new(0.6).spin(0.1)).spin < 0.04);
        assert_eq!(of(Swing::new(0.6)).x, 0.1);
    }

    /// Hay una bola que siempre es pleno: tres seguidos, los 200 y hasta los 300 se pueden hacer.
    #[test]
    fn a_perfect_game_is_possible() {
        let mut w = World::new(classic());
        w.rack(&lane::ten());
        let l = (0..40).map(|k| Launch { angle: 0.0036 + 0.00005 * k as f32, ..pocket(false) }).find(|l| preview(&w, *l) == 10).expect("ninguna bola al bolsillo hace pleno");
        assert_eq!(game(|_| l), 300);
    }
}
