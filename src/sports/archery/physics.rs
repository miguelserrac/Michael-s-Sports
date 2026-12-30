//! Vuelo de la flecha y con qué da. Funciones puras, en metros y segundos: la posición sale de la
//! fórmula exacta, así que da igual a cuántos fotogramas vaya el juego.

use bevy::prelude::*;

/// Velocidad con la cuerda tensada del todo.
pub const FAST: f32 = 40.0;
/// Por debajo de esta tensión no sale la flecha.
pub const LEAST: f32 = 0.25;
const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);
/// Lo que empuja cada m/s de viento, y lo que frena el aire.
const PUSH: f32 = 0.34;
const DRAG: f32 = 0.06;
/// Paso con el que se buscan los choques: a toda velocidad, 16 cm.
const STEP: f32 = 1.0 / 240.0;

/// Velocidad de salida con la cuerda tensada `draw`, de 0 a 1.
pub fn speed(draw: f32) -> f32 {
    FAST * (0.45 + 0.55 * draw.clamp(0.0, 1.0))
}

/// Una flecha en el aire: de dónde salió, con qué velocidad y con qué viento.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub from: Vec3,
    pub v: Vec3,
    pub wind: Vec3,
}

impl Flight {
    /// Velocidad a la que acabaría cayendo.
    fn limit(&self) -> Vec3 {
        (GRAVITY + self.wind * PUSH) / DRAG
    }

    pub fn at(&self, t: f32) -> Vec3 {
        let end = self.limit();
        self.from + end * t + (self.v - end) * (1.0 - (-DRAG * t).exp()) / DRAG
    }

    pub fn velocity(&self, t: f32) -> Vec3 {
        let end = self.limit();
        end + (self.v - end) * (-DRAG * t).exp()
    }

    /// La que sale a `speed` y pasa por `to`, con la trayectoria más tendida. Devuelve también lo
    /// que tarda. Si no llega, la que más se acerca.
    pub fn through(from: Vec3, to: Vec3, wind: Vec3, speed: f32) -> (Self, f32) {
        let mut f = Self { from, v: Vec3::ZERO, wind };
        let end = f.limit();
        let start = |t: f32| end + (to - from - end * t) * DRAG / (1.0 - (-DRAG * t).exp());
        let mut t = to.distance(from) / speed;
        for _ in 0..24 {
            t = (t * start(t).length() / speed).clamp(1e-3, 6.0);
        }
        f.v = start(t).normalize_or(Vec3::NEG_Z) * speed;
        (f, t)
    }
}

/// Cuerpo en el que se puede clavar una flecha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Diana de radio `r`, de cara a su +Z.
    Board(f32),
    /// Globo o fruta.
    Ball(f32),
}

/// Lo que no se mueve ni puntúa: columnas y muros.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Solid {
    /// Pie, radio y altura.
    Post(Vec3, f32, f32),
    /// Centro y semilados, sin girar.
    Block(Vec3, Vec3),
}

/// Dónde da en una diana una flecha que va de `a` a `b` mientras la diana pasa de `was` a `now`:
/// fracción del tramo y punto en los ejes de la diana.
pub fn strike(shape: Shape, was: &Transform, now: &Transform, a: Vec3, b: Vec3) -> Option<(f32, Vec3)> {
    let local = |t: &Transform, p: Vec3| t.rotation.inverse() * (p - t.translation);
    let (a, b) = (local(was, a), local(now, b));
    match shape {
        Shape::Board(r) => {
            // Solo por delante: por detrás es madera, y de canto pasa de largo.
            if a.z < 0.0 || b.z >= 0.0 {
                return None;
            }
            let k = a.z / (a.z - b.z);
            let p = a.lerp(b, k);
            (p.xy().length() <= r).then_some((k, p.xy().extend(0.0)))
        }
        Shape::Ball(r) => {
            let d = b - a;
            let (q, h) = (d.length_squared().max(1e-9), a.dot(d));
            let gap = h * h - q * (a.length_squared() - r * r);
            let k = (-h - gap.max(0.0).sqrt()) / q;
            (gap >= 0.0 && (0.0..=1.0).contains(&k)).then(|| (k, a + d * k))
        }
    }
}

impl Solid {
    /// Fracción del tramo de `a` a `b` en la que choca.
    pub fn hit(&self, a: Vec3, b: Vec3) -> Option<f32> {
        match *self {
            Solid::Post(foot, r, h) => {
                let (p, d) = (a.xz() - foot.xz(), (b - a).xz());
                let (q, s) = (d.length_squared().max(1e-9), p.dot(d));
                let gap = s * s - q * (p.length_squared() - r * r);
                let k = (-s - gap.max(0.0).sqrt()) / q;
                let y = a.y + (b.y - a.y) * k - foot.y;
                (gap >= 0.0 && (0.0..=1.0).contains(&k) && (0.0..h).contains(&y)).then_some(k)
            }
            Solid::Block(c, half) => {
                let (mut enter, mut leave) = (0.0f32, 1.0f32);
                for i in 0..3 {
                    let (p, d) = (a[i] - c[i], b[i] - a[i]);
                    if d.abs() < 1e-9 {
                        if p.abs() > half[i] {
                            return None;
                        }
                        continue;
                    }
                    let (x, y) = ((-half[i] - p) / d, (half[i] - p) / d);
                    (enter, leave) = (enter.max(x.min(y)), leave.min(x.max(y)));
                }
                (enter <= leave && enter > 0.0).then_some(enter)
            }
        }
    }
}

/// Con qué ha dado una flecha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    /// La diana `k`, en este punto de sus ejes.
    Mark(usize, Vec3),
    Solid,
    Ground,
}

/// Lo que hay delante de una flecha: dianas que se mueven, estorbos y suelo.
pub struct Range<'a> {
    pub shapes: &'a [Shape],
    /// Dónde está la diana `k` en el instante `t` del vuelo; `None`, ya no está.
    pub pose: &'a dyn Fn(usize, f32) -> Option<Transform>,
    pub solids: &'a [Solid],
    pub ground: &'a dyn Fn(Vec3) -> f32,
}

impl Range<'_> {
    /// Primer choque entre los instantes `t0` y `t1` del vuelo: cuándo, dónde y con qué.
    pub fn sweep(&self, f: &Flight, t0: f32, t1: f32) -> Option<(f32, Vec3, Hit)> {
        let n = ((t1 - t0) / STEP).ceil().max(1.0) as usize;
        let when = |i: usize| t0 + (t1 - t0) * i as f32 / n as f32;
        (0..n).find_map(|i| {
            let (s, e) = (when(i), when(i + 1));
            let (a, b) = (f.at(s), f.at(e));
            let marks = self.shapes.iter().enumerate().filter_map(|(k, shape)| {
                let (was, now) = ((self.pose)(k, s)?, (self.pose)(k, e)?);
                strike(*shape, &was, &now, a, b).map(|(x, p)| (x, Hit::Mark(k, p)))
            });
            let solids = self.solids.iter().filter_map(|o| o.hit(a, b)).map(|x| (x, Hit::Solid));
            let floor = (b.y < (self.ground)(b)).then_some((1.0, Hit::Ground));
            let (x, hit) = marks.chain(solids).chain(floor).min_by(|p, q| p.0.total_cmp(&q.0))?;
            Some((s + (e - s) * x, a.lerp(b, x), hit))
        })
    }
}

/// Puntos de una flecha a `far` del centro de una diana de radio `r`: 10 en el oro y dos menos en
/// cada anillo.
pub fn ring(far: f32, r: f32) -> u32 {
    match far / r {
        d if d <= 0.2 => 10,
        d if d <= 0.4 => 8,
        d if d <= 0.6 => 6,
        d if d <= 0.8 => 4,
        d if d <= 1.0 => 2,
        _ => 0,
    }
}

/// Mira en la mano: quita el temblor cuando se apunta despacio y no se nota cuando se mueve deprisa.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Steady {
    at: Option<Vec2>,
    pace: f32,
}

impl Steady {
    pub fn follow(&mut self, want: Vec2, dt: f32) -> Vec2 {
        let Some(at) = self.at.filter(|_| want.is_finite()) else {
            self.at = want.is_finite().then_some(want);
            return self.at.unwrap_or_default();
        };
        if dt <= 0.0 {
            return at;
        }
        // Lo deprisa que va de verdad, sin contar el temblor.
        let raw = (want - at).length() / dt.max(1.0 / 120.0);
        self.pace += (raw - self.pace) * (1.0 - (-12.0 * dt).exp());
        let next = at.lerp(want, 1.0 - (-(6.0 + 26.0 * self.pace.min(3.0)) * dt).exp());
        self.at = Some(next);
        next
    }
}

/// Segundos con la cuerda a tope en los que el pulso está firme.
pub const CALM: (f32, f32) = (0.5, 2.8);

/// Amplitud del vaivén, en partes de media pantalla: baja al asentarse y crece si se tarda mucho.
pub fn tremble(draw: f32, full: f32) -> f32 {
    let settle = 1.0 - (full / CALM.0).clamp(0.0, 1.0);
    let tired = ((full - CALM.1) / 4.0).clamp(0.0, 1.0);
    draw.clamp(0.0, 1.0) * (0.007 + 0.016 * settle + 0.030 * tired * tired)
}

/// Vaivén de la mira en el instante `t`: una curva suave, sin saltos.
pub fn sway(t: f32, amp: f32) -> Vec2 {
    let v = Vec2::new((t * 1.7).sin() + 0.6 * (t * 2.9 + 1.0).sin(), (t * 2.1 + 0.5).sin() + 0.5 * (t * 3.7).sin());
    v * amp * 0.62 * Vec2::new(0.6, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: Vec3 = Vec3::new(0.0, 1.5, 0.0);

    fn shot(to: Vec3, wind: Vec3) -> (Flight, f32) {
        Flight::through(FROM, to, wind, FAST)
    }

    #[test]
    fn the_formula_is_the_same_as_adding_small_steps() {
        let f = Flight { from: FROM, v: Vec3::new(3.0, 6.0, -38.0), wind: Vec3::new(7.0, 0.0, 2.0) };
        let (mut p, mut v, dt) = (f.from, f.v, 1e-4);
        for _ in 0..12_000 {
            v += (GRAVITY + f.wind * PUSH - v * DRAG) * dt;
            p += v * dt;
        }
        assert!(p.distance(f.at(1.2)) < 0.01, "{p} {}", f.at(1.2));
        assert!(v.distance(f.velocity(1.2)) < 0.01);
    }

    #[test]
    fn it_goes_where_it_is_aimed() {
        for z in [-12.0, -25.0, -40.0, -55.0] {
            for wind in [Vec3::ZERO, Vec3::X * 9.0] {
                let to = Vec3::new(2.0, 2.5, z);
                let (f, t) = shot(to, wind);
                assert!(f.at(t).distance(to) < 0.02, "a {z}: {}", f.at(t));
                assert!((f.v.length() - FAST).abs() < 0.01 && t < 2.0);
            }
        }
    }

    /// Viento y tensión se notan lo justo: se aprende a compensar.
    #[test]
    fn wind_and_draw_matter_more_the_further_it_goes() {
        let miss = |z: f32, wind: f32, draw: f32| {
            let to = Vec3::new(0.0, 1.5, z);
            let (f, _) = shot(to, Vec3::ZERO);
            let f = Flight { v: f.v.normalize() * speed(draw), wind: Vec3::X * wind, ..f };
            let t = (1..4000).map(|k| k as f32 / 1000.0).find(|t| f.at(*t).z < z).unwrap();
            f.at(t) - to
        };
        let near = miss(-16.0, 4.0, 1.0);
        assert!((0.08..0.20).contains(&near.x) && near.y.abs() < 0.03, "{near}");
        let far = miss(-46.0, 8.0, 1.0);
        assert!((1.2..2.4).contains(&far.x), "{far}");
        assert!((-0.8..-0.2).contains(&miss(-16.0, 0.0, 0.7).y), "{}", miss(-16.0, 0.0, 0.7));
        assert!(miss(-16.0, 0.0, 0.3).y < -1.0);
    }

    #[test]
    fn rings_go_down_in_twos() {
        let far = [0.0, 0.15, 0.17, 0.33, 0.5, 0.7, 0.79, 0.81];
        assert_eq!(far.map(|d| ring(d, 0.8)), [10, 10, 8, 6, 4, 2, 2, 0]);
    }

    fn range<'a>(shapes: &'a [Shape], pose: &'a dyn Fn(usize, f32) -> Option<Transform>, solids: &'a [Solid]) -> Range<'a> {
        Range { shapes, pose, solids, ground: &|_| 0.0 }
    }

    /// Recorre el vuelo a trozos de `dt`, como el juego.
    fn land(r: &Range, f: &Flight, dt: f32) -> Option<(f32, Vec3, Hit)> {
        (0..(5.0 / dt) as usize).find_map(|k| r.sweep(f, k as f32 * dt, (k + 1) as f32 * dt))
    }

    #[test]
    fn arrows_stick_where_they_really_hit_at_any_frame_rate() {
        // Diana que cruza a 2 m/s.
        let pose = |_: usize, t: f32| Some(Transform::from_xyz(-1.0 + 2.0 * t, 1.6, -20.0));
        let shapes = [Shape::Board(0.8)];
        let r = range(&shapes, &pose, &[]);
        let (f, t) = shot(Vec3::new(-1.0 + 2.0 * 0.51 + 0.3, 1.9, -20.0), Vec3::ZERO);
        let mut seen = vec![];
        for dt in [1.0 / 20.0, 1.0 / 60.0, 1.0 / 144.0] {
            let (at, p, hit) = land(&r, &f, dt).unwrap();
            let Hit::Mark(0, local) = hit else { panic!("{hit:?}") };
            assert!((at - t).abs() < 0.01);
            // El punto en la diana es el mismo que el del mundo.
            assert!(p.distance(pose(0, at).unwrap().transform_point(local)) < 0.02);
            seen.push(local);
        }
        assert!(seen.iter().all(|p| p.distance(seen[0]) < 0.02), "{seen:?}");
        assert!((seen[0].y - 0.3).abs() < 0.03 && (seen[0].x - 0.3).abs() < 0.05, "{}", seen[0]);
    }

    #[test]
    fn posts_and_walls_stop_the_arrow_first() {
        let pose = |_: usize, _: f32| Some(Transform::from_xyz(0.0, 1.5, -20.0));
        let shapes = [Shape::Board(0.8)];
        let (f, _) = shot(Vec3::new(0.0, 1.5, -20.0), Vec3::ZERO);
        let hit = |s: &[Solid]| land(&range(&shapes, &pose, s), &f, 1.0 / 60.0).unwrap();
        assert!(matches!(hit(&[]).2, Hit::Mark(0, _)));
        let (_, p, h) = hit(&[Solid::Post(Vec3::new(0.2, 0.0, -10.0), 0.4, 5.0)]);
        assert!(h == Hit::Solid && (-9.7..-9.5).contains(&p.z), "{p}");
        // Baja, pasa por encima; a un lado, de largo.
        assert!(matches!(hit(&[Solid::Post(Vec3::new(0.2, 0.0, -10.0), 0.4, 1.0), Solid::Post(Vec3::new(1.2, 0.0, -10.0), 0.4, 5.0)]).2, Hit::Mark(..)));
        assert_eq!(hit(&[Solid::Block(Vec3::new(0.0, 1.0, -12.0), Vec3::new(3.0, 1.0, 0.3))]).2, Hit::Solid);
        assert!(matches!(hit(&[Solid::Block(Vec3::new(0.0, 0.5, -12.0), Vec3::new(3.0, 0.5, 0.3))]).2, Hit::Mark(..)));
    }

    #[test]
    fn balls_boards_from_behind_and_edges() {
        let (a, b) = (Vec3::new(0.0, 0.1, 1.0), Vec3::new(0.0, 0.1, -1.0));
        let t = Transform::IDENTITY;
        let (k, p) = strike(Shape::Ball(0.5), &t, &t, a, b).unwrap();
        assert!((p.length() - 0.5).abs() < 1e-3 && p.z > 0.0 && (0.2..0.3).contains(&k));
        assert!(strike(Shape::Ball(0.05), &t, &t, a, b).is_none());
        assert!(strike(Shape::Board(0.5), &t, &t, a, b).is_some());
        assert!(strike(Shape::Board(0.5), &t, &t, b, a).is_none(), "por detrás no cuenta");
        let edge = Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        assert!(strike(Shape::Board(0.5), &edge, &edge, a, b).is_none());
        // Lo que ya no está no para nada, y sin nada delante acaba en el suelo.
        let none = |_: usize, _: f32| None;
        let shapes = [Shape::Board(5.0)];
        let (f, _) = shot(Vec3::new(0.0, 1.5, -20.0), Vec3::ZERO);
        let (_, p, h) = land(&range(&shapes, &none, &[]), &f, 0.05).unwrap();
        assert!(h == Hit::Ground && p.y.abs() < 0.2);
    }

    /// La mira no tiembla con la mano quieta y no se queda atrás al moverla.
    #[test]
    fn the_sight_is_steady_but_not_late() {
        let dt = 1.0 / 60.0;
        let mut s = Steady::default();
        let shake = |k: usize| Vec2::new(0.012 * (k as f32 * 2.4).sin(), 0.012 * (k as f32 * 3.1).cos());
        let (mut least, mut most) = (Vec2::MAX, Vec2::MIN);
        for k in 0..240 {
            let p = s.follow(shake(k), dt);
            if k > 60 { (least, most) = (least.min(p), most.max(p)) }
        }
        assert!((most - least).max_element() < 0.012, "tiembla {}", most - least);
        // Barrido de media pantalla por segundo.
        let (mut s, mut late) = (Steady::default(), 0.0);
        for k in 0..60 {
            let want = Vec2::X * 0.5 * k as f32 * dt;
            late = want.x - s.follow(want, dt).x;
        }
        assert!(late / 0.5 < 0.06, "va {late} por detrás");
        assert!(s.follow(Vec2::NAN, dt).is_finite());
    }

    #[test]
    fn the_pulse_settles_and_then_tires() {
        let at = |t: f32| tremble(1.0, t);
        assert!(at(1.5) < at(0.0) * 0.5 && at(1.5) == at(2.5) && at(7.0) > at(1.5) * 3.0);
        assert_eq!(tremble(0.0, 0.0), 0.0);
        let far = (0..600).map(|k| sway(k as f32 * 0.05, 1.0).length()).fold(0.0f32, f32::max);
        assert!((0.6..1.2).contains(&far), "{far}");
    }
}
