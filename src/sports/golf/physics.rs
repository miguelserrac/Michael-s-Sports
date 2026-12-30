//! La bola: vuelo con sustentación, efecto y viento; botes, rodadura según lo que se pise, y el
//! hoyo con su bandera. Todo a paso fijo y sin pantalla: un golpe se calcula entero al darlo.
//!
//! Se trabaja en metros y en coordenadas de la isla (y hacia arriba). El suelo lo pone quien
//! implemente `Turf`: el campo de verdad es `course::Field` y las pruebas usan uno llano.

use std::sync::LazyLock;

use bevy::prelude::*;

pub const DT: f32 = 1.0 / 120.0;
/// Un punto del recorrido guardado cada dos pasos.
pub const KEEP: usize = 2;
const G: f32 = 9.8;
/// Lo que se frena en el aire, lo que levanta el efecto y lo que se tuerce.
const DRAG: f32 = 0.0050;
const LIFT: f32 = 0.0062;
const CURL: f32 = 0.0068;
/// Radio del hoyo (el que se ve) y rapidez con la que aún entra por el centro.
pub const CUP: f32 = 0.14;
const SINKS: f32 = 2.5;
/// Alto y grueso de la bandera.
const POLE: (f32, f32) = (3.2, 0.10);
/// Ningún golpe dura más.
const LONGEST: f32 = 15.0;

/// Lo que hay bajo la bola.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lie {
    Tee,
    #[default]
    Fairway,
    Green,
    Rough,
    Sand,
    Path,
    Water,
}

impl Lie {
    pub fn name(self) -> &'static str {
        match self {
            Lie::Tee => "Salida",
            Lie::Fairway => "Calle",
            Lie::Green => "Green",
            Lie::Rough => "Hierba alta",
            Lie::Sand => "Arena",
            Lie::Path => "Camino",
            Lie::Water => "Agua",
        }
    }

    /// Bote (cuánto sube y cuánto sigue) y frenada al rodar, en m/s².
    fn feel(self) -> (f32, f32, f32) {
        match self {
            Lie::Tee => (0.38, 0.70, 1.8),
            Lie::Fairway => (0.38, 0.70, 2.6),
            Lie::Green => (0.30, 0.62, 1.15),
            Lie::Rough => (0.22, 0.45, 6.0),
            Lie::Sand => (0.03, 0.14, 14.0),
            Lie::Path => (0.50, 0.80, 2.2),
            Lie::Water => (0.0, 0.0, 30.0),
        }
    }
}

/// Un árbol: pie, grueso del tronco, centro de la copa y su radio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tree {
    pub foot: Vec3,
    pub trunk: f32,
    pub crown: Vec3,
    pub radius: f32,
}

/// El suelo por el que se juega.
pub trait Turf {
    fn height(&self, p: Vec2) -> f32;
    fn normal(&self, p: Vec2) -> Vec3;
    fn lie(&self, p: Vec2) -> Lie;
    /// El hoyo, a ras de suelo.
    fn cup(&self) -> Option<Vec3>;
    fn trees(&self) -> &[Tree];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Club {
    #[default]
    Wood,
    Iron,
    Wedge,
    Putter,
}

impl Club {
    pub const ALL: [Club; 4] = [Club::Wood, Club::Iron, Club::Wedge, Club::Putter];

    pub fn name(self) -> &'static str {
        ["Madera", "Hierro", "Cuña", "Putter"][self as usize]
    }

    /// Metros con toda la fuerza en llano, botes incluidos.
    pub fn reach(self) -> f32 {
        [104.0, 76.0, 44.0, 22.0][self as usize]
    }

    /// Los golpes cortos necesitan más recorrido de barra: exponente de fuerza a distancia.
    fn grade(self) -> f32 {
        [1.0, 1.0, 1.3, 1.7][self as usize]
    }

    /// Ángulo de salida y efecto hacia atrás.
    fn loft(self) -> (f32, f32) {
        [(0.34, 0.75), (0.50, 0.85), (0.80, 1.0), (0.0, 0.0)][self as usize]
    }

    /// Metros en llano con esa fuerza. Pasarse casi no da más metros.
    pub fn meters(self, power: f32) -> f32 {
        let p = if power > 1.0 { 1.0 + (power - 1.0) * 0.4 } else { power.max(0.0) };
        self.reach() * p.powf(self.grade())
    }

    /// Fuerza para esos metros en llano.
    pub fn power(self, meters: f32) -> f32 {
        (meters.max(0.0) / self.reach()).powf(1.0 / self.grade())
    }

    /// Rapidez de salida para esos metros en llano.
    fn speed(self, meters: f32) -> f32 {
        if self == Club::Putter {
            return (2.0 * Lie::Green.feel().2 * meters).sqrt();
        }
        static TABLE: LazyLock<[Vec<(f32, f32)>; 3]> = LazyLock::new(|| {
            [Club::Wood, Club::Iron, Club::Wedge].map(|c| {
                (0..=40).map(|k| {
                    let v = 3.0 + 45.0 * k as f32 / 40.0;
                    (carry(&Plain, Vec3::ZERO, c.launch(Vec2::NEG_Y, v), c.loft().1, 0.0, Vec3::ZERO, false).end.length(), v)
                }).collect()
            })
        });
        let t = &TABLE[self as usize];
        let k = t.partition_point(|p| p.0 < meters).clamp(1, t.len() - 1);
        let (a, b) = (t[k - 1], t[k]);
        (a.1 + (b.1 - a.1) * (meters - a.0) / (b.0 - a.0).max(1e-3)).max(0.5)
    }

    fn launch(self, dir: Vec2, speed: f32) -> Vec3 {
        let (s, c) = self.loft().0.sin_cos();
        Vec3::new(dir.x * c, s, dir.y * c) * speed
    }

    /// Cuánto se nota desde dónde se da.
    pub fn from(self, lie: Lie) -> f32 {
        match (self, lie) {
            (Club::Putter, Lie::Rough) => 0.35,
            (Club::Putter, Lie::Sand) => 0.15,
            (Club::Putter, Lie::Fairway | Lie::Path) => 0.7,
            (Club::Wedge, Lie::Sand) => 0.88,
            (_, Lie::Sand) => 0.55,
            (Club::Wedge, Lie::Rough) => 0.95,
            (_, Lie::Rough) => 0.86,
            _ => 1.0,
        }
    }
}

/// Un golpe ya decidido.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub club: Club,
    /// Hacia dónde sale, en planta (`x`, `z`) y con largo 1.
    pub dir: Vec2,
    /// De 0 a 1,3.
    pub power: f32,
    /// Efecto, de −1 (gancho, a la izquierda) a 1 (abierto, a la derecha).
    pub curve: f32,
}

impl Stroke {
    pub fn turned(self, angle: f32) -> Self {
        Self { dir: turn(self.dir, angle), ..self }
    }
}

/// Gira una dirección en planta: positivo, a la derecha de quien mira hacia ella.
pub fn turn(d: Vec2, angle: f32) -> Vec2 {
    Vec2::from_angle(angle).rotate(d)
}

/// Lo que pasa por el camino.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Bote: dónde y con qué rapidez.
    Bounce(Lie, f32),
    /// Empieza a rodar.
    Roll,
    Leaves,
    Trunk,
    Pole,
    /// Ha dado una vuelta en el borde sin entrar.
    Lip,
    Splash,
    Cup,
}

/// Un golpe entero.
#[derive(Clone, Debug, Default)]
pub struct Trace {
    /// Centro bajo de la bola cada `DT * KEEP` segundos.
    pub path: Vec<Vec3>,
    /// Hacia dónde mira la cara de arriba en cada punto: solo los discos.
    pub up: Vec<Vec3>,
    pub events: Vec<(f32, Event)>,
    pub end: Vec3,
    pub lie: Lie,
    pub holed: bool,
    /// Segundos hasta el primer bote (en el putt, cero).
    pub air: f32,
}

impl Trace {
    pub fn time(&self) -> f32 {
        self.path.len().saturating_sub(1) as f32 * DT * KEEP as f32
    }

    pub fn at(&self, t: f32) -> Vec3 {
        let Some(last) = self.path.last() else { return self.end };
        let k = (t / (DT * KEEP as f32)).max(0.0);
        match (self.path.get(k as usize), self.path.get(k as usize + 1)) {
            (Some(a), Some(b)) => a.lerp(*b, k.fract()),
            _ => *last,
        }
    }

    /// Cara de arriba del disco en ese instante.
    pub fn up_at(&self, t: f32) -> Vec3 {
        let k = (t / (DT * KEEP as f32)).max(0.0) as usize;
        self.up.get(k).or(self.up.last()).copied().unwrap_or(Vec3::Y)
    }

    pub fn velocity(&self, t: f32) -> Vec3 {
        (self.at(t + 0.02) - self.at(t - 0.02)) / 0.04
    }

    /// Dónde toca el suelo por primera vez.
    pub fn landing(&self) -> Vec3 {
        self.at(self.air)
    }

    /// Lo más cerca del hoyo que ha pasado.
    pub fn nearest(&self, cup: Vec3) -> f32 {
        self.path.iter().map(|p| p.distance(cup)).fold(f32::MAX, f32::min)
    }
}

/// Un golpe desde `from`. `wind`, en m/s y en planta de la isla. Con `cup`, puede entrar.
pub fn strike(turf: &impl Turf, from: Vec3, s: &Stroke, wind: Vec3, cup: bool) -> Trace {
    let meters = s.club.meters(s.power) * s.club.from(turf.lie(from.xz()));
    // Pasarse de fuerza agranda el efecto.
    let curve = (s.curve * (1.0 + 5.0 * (s.power - 1.0).max(0.0))).clamp(-2.2, 2.2);
    if s.club == Club::Putter {
        let v = s.club.speed(meters);
        return carry(turf, from, Vec3::new(s.dir.x, 0.0, s.dir.y) * v, 0.0, 0.0, Vec3::ZERO, cup);
    }
    let v = s.club.launch(s.dir, s.club.speed(meters));
    carry(turf, from, v, s.club.loft().1, curve, wind, cup)
}

fn carry(turf: &impl Turf, from: Vec3, v: Vec3, back: f32, curve: f32, wind: Vec3, cup: bool) -> Trace {
    let mut out = Trace { path: Vec::with_capacity(700), ..default() };
    let hole = turf.cup().filter(|_| cup);
    let (mut p, mut v, mut back, mut curve) = (from, v, back, curve);
    let mut flying = v.y > 0.0;
    let (mut poled, mut lipped, mut leafy) = (false, false, false);
    let mut lie = turf.lie(p.xz());
    let steps = (LONGEST / DT) as usize;
    for k in 0..steps {
        let t = k as f32 * DT;
        if k % KEEP == 0 {
            out.path.push(p);
        }
        if flying {
            let air = v - wind;
            let speed = air.length();
            let flat = Vec3::new(air.x, 0.0, air.z).normalize_or_zero();
            let right = Vec3::new(-flat.z, 0.0, flat.x);
            let up = right.cross(air).normalize_or_zero();
            let mut a = Vec3::NEG_Y * G - air * speed * DRAG + up * speed * speed * LIFT * back + right * speed * speed * CURL * curve * 0.62;
            for tree in turf.trees() {
                let q = p - tree.crown;
                if q.length_squared() < tree.radius * tree.radius {
                    a -= v * 2.6;
                    if !leafy {
                        out.events.push((t, Event::Leaves));
                    }
                    leafy = true;
                }
                trunk(tree, p, &mut v, t, &mut out.events);
            }
            v += a * DT;
            p += v * DT;
            let fade = (-0.22 * DT).exp();
            (back, curve) = (back * fade, curve * fade);
            if let Some(c) = hole {
                let d = p.xz() - c.xz();
                if !poled && d.length() < POLE.1 && p.y > c.y && p.y < c.y + POLE.0 {
                    poled = true;
                    out.events.push((t, Event::Pole));
                    v = Vec3::new(-v.x * 0.10, v.y * 0.35, -v.z * 0.10);
                }
            }
            let floor = turf.height(p.xz());
            if p.y <= floor {
                p.y = floor;
                if out.air == 0.0 {
                    out.air = t;
                }
                lie = turf.lie(p.xz());
                if lie == Lie::Water {
                    out.events.push((t, Event::Splash));
                    break;
                }
                if hole.is_some_and(|c| p.xz().distance(c.xz()) < CUP && v.xz().length() < 5.0) {
                    sink(&mut out, t, &mut p, hole);
                    break;
                }
                let n = turf.normal(p.xz());
                let (up, on, _) = lie.feel();
                let vn = v.dot(n);
                let slide = v - n * vn;
                out.events.push((t, Event::Bounce(lie, -vn)));
                // Cuanto más fuerte cae, menos bota; y el efecto hacia atrás la sujeta.
                let up = up * (1.0 + vn.min(0.0) / 45.0).max(0.45);
                let bite = if matches!(lie, Lie::Green | Lie::Fairway | Lie::Tee) { back * 0.16 } else { 0.0 };
                v = slide * (on - bite).max(0.0) - n * vn * up;
                back *= 0.4;
                curve *= 0.3;
                if v.dot(n) < 0.55 {
                    flying = false;
                    v -= n * v.dot(n);
                    out.events.push((t, Event::Roll));
                }
            }
            continue;
        }
        // Rodando.
        lie = turf.lie(p.xz());
        if lie == Lie::Water {
            out.events.push((t, Event::Splash));
            break;
        }
        let n = turf.normal(p.xz());
        let pull = Vec2::new(n.x, n.z) * n.y * G * 5.0 / 7.0;
        let stop = lie.feel().2;
        let mut u = v.xz();
        let speed = u.length();
        if speed < 0.05 && pull.length() < stop || speed <= stop * DT && pull.length() < stop * 1.02 {
            break;
        }
        u += pull * DT;
        u -= u.normalize_or_zero() * (stop * DT).min(u.length());
        for tree in turf.trees() {
            let mut w = Vec3::new(u.x, 0.0, u.y);
            trunk(tree, p, &mut w, t, &mut out.events);
            u = w.xz();
        }
        let q = p.xz() + u * DT;
        let floor = turf.height(q);
        // En un escalón a buena velocidad, despega.
        if p.y + v.y * DT - G * DT * DT > floor + 0.012 && u.length() > 3.0 {
            flying = true;
            p = Vec3::new(q.x, p.y + v.y * DT, q.y);
            v = Vec3::new(u.x, v.y, u.y);
            continue;
        }
        v = Vec3::new(u.x, ((floor - p.y) / DT).clamp(-12.0, 12.0), u.y);
        p = Vec3::new(q.x, floor, q.y);
        if let Some(c) = hole {
            let d = q - c.xz();
            if d.length() < CUP {
                // Cuanto más al borde, más despacio hay que llegar.
                let off = (u.normalize_or_zero().perp_dot(d) / CUP).abs();
                if u.length() < SINKS * (1.0 - 0.62 * off * off) {
                    sink(&mut out, t, &mut p, hole);
                    break;
                }
                if !lipped {
                    lipped = true;
                    let side = u.perp_dot(d).signum();
                    let u = Vec2::from_angle(side * (0.25 + 0.65 * off)).rotate(u) * (0.78 - 0.25 * off);
                    v = Vec3::new(u.x, 0.0, u.y);
                    out.events.push((t, Event::Lip));
                }
            } else if d.length() > CUP * 2.5 {
                lipped = false;
            }
        }
    }
    if out.path.last() != Some(&p) {
        out.path.push(p);
    }
    (out.end, out.lie) = (p, if out.holed { Lie::Green } else { lie });
    out
}

/// Cae dentro: los últimos fotogramas bajan al fondo.
fn sink(out: &mut Trace, t: f32, p: &mut Vec3, hole: Option<Vec3>) {
    let Some(c) = hole else { return };
    out.events.push((t, Event::Cup));
    out.holed = true;
    let from = *p;
    for k in 1..=8 {
        let s = k as f32 / 8.0;
        out.path.push(from.lerp(c.with_y(from.y), (s * 2.0).min(1.0)) - Vec3::Y * 0.16 * s * s);
    }
    *p = c - Vec3::Y * 0.16;
}

/// Rebote contra un tronco.
pub fn trunk(tree: &Tree, p: Vec3, v: &mut Vec3, t: f32, events: &mut Vec<(f32, Event)>) {
    let d = p.xz() - tree.foot.xz();
    if d.length() < tree.trunk && p.y < tree.crown.y && p.y > tree.foot.y - 0.5 {
        let n = d.normalize_or(Vec2::X);
        let vn = v.xz().dot(n);
        if vn < 0.0 {
            let u = (v.xz() - n * vn * 1.45) * 0.7;
            *v = Vec3::new(u.x, v.y * 0.7, u.y);
            events.push((t, Event::Trunk));
        }
    }
}

/// Un prado llano sin nada: para calibrar los palos.
pub struct Plain;

impl Turf for Plain {
    fn height(&self, _: Vec2) -> f32 {
        0.0
    }
    fn normal(&self, _: Vec2) -> Vec3 {
        Vec3::Y
    }
    fn lie(&self, _: Vec2) -> Lie {
        Lie::Fairway
    }
    fn cup(&self) -> Option<Vec3> {
        None
    }
    fn trees(&self) -> &[Tree] {
        &[]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Green llano o en cuesta, con el hoyo delante.
    struct Lab {
        tilt: Vec2,
        lie: Lie,
        cup: Option<Vec3>,
        trees: Vec<Tree>,
    }

    impl Default for Lab {
        fn default() -> Self {
            Self { tilt: Vec2::ZERO, lie: Lie::Green, cup: None, trees: vec![] }
        }
    }

    impl Turf for Lab {
        fn height(&self, p: Vec2) -> f32 {
            self.tilt.dot(p)
        }
        fn normal(&self, _: Vec2) -> Vec3 {
            Vec3::new(-self.tilt.x, 1.0, -self.tilt.y).normalize()
        }
        fn lie(&self, _: Vec2) -> Lie {
            self.lie
        }
        fn cup(&self) -> Option<Vec3> {
            self.cup
        }
        fn trees(&self) -> &[Tree] {
            &self.trees
        }
    }

    fn hit(club: Club, power: f32, curve: f32) -> Stroke {
        Stroke { club, dir: Vec2::NEG_Y, power, curve }
    }

    #[test]
    fn each_club_sends_the_ball_as_far_as_its_bar_says() {
        for c in Club::ALL {
            for p in [0.3, 0.5, 0.75, 1.0] {
                let turf = Lab { lie: if c == Club::Putter { Lie::Green } else { Lie::Fairway }, ..default() };
                let t = strike(&turf, Vec3::ZERO, &hit(c, p, 0.0), Vec3::ZERO, true);
                let want = c.meters(p);
                assert!((t.end.length() - want).abs() < want * 0.07 + 0.2, "{c:?} {p}: {} y no {want}", t.end.length());
                assert!((c.power(want) - p).abs() < 0.01);
                assert!(t.end.x.abs() < 0.01);
            }
            let t = strike(&Plain, Vec3::ZERO, &hit(c, 1.0, 0.0), Vec3::ZERO, true);
            let top = t.path.iter().map(|p| p.y).fold(0.0, f32::max);
            println!("{c:?}: {:.0} m, {:.1} m de alto, {:.1} s en el aire y {:.1} s en total; bota a {:.0} m", t.end.length(), top, t.air, t.time(), t.landing().length());
        }
    }

    #[test]
    fn spin_bends_the_flight_and_too_much_power_bends_it_more() {
        let side = |p: f32, c: f32| strike(&Plain, Vec3::ZERO, &hit(Club::Iron, p, c), Vec3::ZERO, true).end.x;
        assert!(side(1.0, 1.0) > 6.0 && side(1.0, 1.0) < 26.0, "{}", side(1.0, 1.0));
        assert!((side(1.0, 1.0) + side(1.0, -1.0)).abs() < 0.1);
        assert!(side(1.25, 0.5) > side(1.0, 0.5) * 1.6);
        assert!(Club::Iron.meters(1.3) < Club::Iron.reach() * 1.15);
    }

    #[test]
    fn wind_helps_hinders_and_pushes() {
        let end = |w: Vec3| strike(&Plain, Vec3::ZERO, &hit(Club::Iron, 1.0, 0.0), w, true).end;
        let calm = end(Vec3::ZERO);
        assert!(end(Vec3::Z * 5.0).z > calm.z + 4.0, "en contra, más corta");
        assert!(end(Vec3::NEG_Z * 5.0).z < calm.z - 3.0);
        assert!(end(Vec3::X * 5.0).x > 4.0);
    }

    #[test]
    fn the_ground_decides_how_it_ends() {
        let roll = |lie| { let t = strike(&Lab { lie, ..default() }, Vec3::ZERO, &hit(Club::Iron, 0.8, 0.0), Vec3::ZERO, true); t.end.length() - t.landing().length() };
        assert!(roll(Lie::Sand) < 1.0, "{}", roll(Lie::Sand));
        assert!(roll(Lie::Rough) < roll(Lie::Fairway));
        let water = strike(&Lab { lie: Lie::Water, ..default() }, Vec3::ZERO, &hit(Club::Iron, 0.8, 0.0), Vec3::ZERO, true);
        assert!(water.events.iter().any(|e| e.1 == Event::Splash) && water.lie == Lie::Water);
        // En cuesta, el putt se va hacia abajo y luego se para.
        let hill = strike(&Lab { tilt: Vec2::new(0.05, 0.0), ..default() }, Vec3::ZERO, &hit(Club::Putter, 0.6, 0.0), Vec3::ZERO, true);
        assert!(hill.end.x < -0.8 && hill.time() < 9.0, "{} {}", hill.end, hill.time());
        assert!(!hill.path.iter().any(|p| !p.is_finite()));
    }

    #[test]
    fn putts_drop_at_a_sensible_pace() {
        let cup = Some(Vec3::new(0.0, 0.0, -5.0));
        let go = |meters: f32, x: f32| strike(&Lab { cup, ..default() }, Vec3::new(x, 0.0, 0.0), &hit(Club::Putter, Club::Putter.power(meters), 0.0), Vec3::ZERO, true);
        assert!(go(5.4, 0.0).holed && go(6.5, 0.05).holed);
        assert!(!go(4.5, 0.0).holed, "se queda corta");
        assert!(!go(20.0, 0.0).holed, "demasiado fuerte");
        assert!(go(20.0, 0.0).events.iter().any(|e| e.1 == Event::Lip));
        assert!(!go(5.4, 0.3).holed);
        let t = go(5.4, 0.0);
        assert!(t.end.y < -0.1 && t.events.last().unwrap().1 == Event::Cup);
    }

    #[test]
    fn trees_and_the_pole_stop_the_ball() {
        let tree = Tree { foot: Vec3::new(0.0, 0.0, -40.0), trunk: 0.4, crown: Vec3::new(0.0, 8.0, -40.0), radius: 4.0 };
        let lab = Lab { lie: Lie::Fairway, trees: vec![tree], ..default() };
        let t = strike(&lab, Vec3::ZERO, &hit(Club::Iron, 0.8, 0.0), Vec3::ZERO, true);
        assert!(t.events.iter().any(|e| e.1 == Event::Leaves) && t.end.length() < 58.0, "{:?} {}", t.events, t.end);
        // Con el hoyo donde bota, la bandera la para en seco.
        let free = strike(&Lab::default(), Vec3::ZERO, &hit(Club::Wedge, 0.8, 0.0), Vec3::ZERO, true);
        let near = free.at(free.air - 0.05);
        let lab = Lab { cup: Some(near.with_y(0.0)), ..default() };
        let t = strike(&lab, Vec3::ZERO, &hit(Club::Wedge, 0.8, 0.0), Vec3::ZERO, true);
        assert!(t.events.iter().any(|e| e.1 == Event::Pole) || t.holed, "{:?}", t.events);
        assert!(t.end.distance(near) < 3.0);
    }
}
