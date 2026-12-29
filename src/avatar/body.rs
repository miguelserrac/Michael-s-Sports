//! Cuerpo y ropa. Las prendas se cortan sobre una forma continua (`Shape`) en la que hombros,
//! mangas y pantalones se funden, así que las costuras se ponen donde se quiere y no donde
//! acaba una pieza.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::build::{HIP, THIGH, UPPER_ARM};
use super::rig::*;
use super::spec::*;
use crate::geo::*;
use crate::textures::Tex;

/// Prendas de arriba de cada color de ropa.
#[derive(Clone, Copy, PartialEq)]
enum Top {
    Tee,
    /// Camiseta con franja en el pecho.
    Band,
    /// Polo a rayas.
    Stripes,
    Hoodie,
    /// Chaqueta abierta sobre camiseta clara.
    Jacket,
}

#[derive(Clone, Copy, PartialEq)]
enum Bottom {
    Long,
    Shorts,
    Skirt,
    Dress,
}

impl Bottom {
    fn key(self) -> &'static str {
        match self {
            Bottom::Long => "long",
            Bottom::Shorts => "shorts",
            Bottom::Skirt => "skirt",
            Bottom::Dress => "dress",
        }
    }
}

struct Style {
    top: Top,
    bottom: Bottom,
    main: Color,
    accent: Color,
    pants: Color,
    shoes: Color,
}

const WHITE: Color = hex(0xf8f6f1);
const INK: Color = hex(0x2a2024);

impl Style {
    fn of(s: &AvatarSpec) -> Self {
        use Bottom::*;
        let main = hex(dye(s.outfit));
        let (jeans, navy, sand, grey) = (hex(0x4a6fa5), hex(0x3a4468), hex(0xd8bd92), hex(0x6f7688));
        let cream = hex(0xfff1d6);
        if s.is_michael() {
            return Self { top: Top::Jacket, bottom: Long, main: hex(0x6a3fd0), accent: WHITE, pants: hex(0x37314f), shoes: INK };
        }
        if s.outfit >= TEE {
            // Todos con el mismo pantalón: la prenda no puede delatar a nadie.
            return Self { top: Top::Tee, bottom: Shorts, main, accent: WHITE, pants: hex(0x3c4358), shoes: WHITE };
        }
        // Parte de arriba, conjunto de chico, conjunto de chica, detalles, pantalón o falda y calzado.
        let (top, boy, girl, accent, pants, shoes) = match s.outfit {
            0 => (Top::Band, Long, Skirt, WHITE, jeans, WHITE),
            1 => (Top::Hoodie, Long, Long, cream, navy, WHITE),
            2 => (Top::Stripes, Shorts, Dress, WHITE, sand, hex(0x3b8f5a)),
            3 => (Top::Tee, Long, Dress, hex(0xff7a3c), jeans, hex(0xe8523f)),
            4 => (Top::Hoodie, Long, Skirt, hex(0xffd76a), grey, WHITE),
            5 => (Top::Band, Shorts, Shorts, WHITE, navy, WHITE),
            6 => (Top::Tee, Long, Dress, hex(0xfff3c4), hex(0x2f6690), WHITE),
            7 => (Top::Tee, Shorts, Dress, hex(0xffffff), hex(0x7a4aa8), WHITE),
            8 => (Top::Jacket, Long, Skirt, WHITE, hex(0x8b93a8), hex(0x9c6a42)),
            9 => (Top::Stripes, Long, Skirt, hex(0x4a74cc), jeans, hex(0xd9473f)),
            10 => (Top::Jacket, Long, Long, cream, jeans, hex(0x6b452b)),
            11 => (Top::Tee, Shorts, Shorts, hex(0x3f7f34), hex(0x4a5168), WHITE),
            _ => (Top::Tee, Shorts, Dress, hex(0x5f7fae), hex(0x4a5878), WHITE),
        };
        let bottom = match s.cut {
            1 => Long,
            2 => Shorts,
            3 if s.is_girl() => Skirt,
            4 if s.is_girl() => Dress,
            _ if s.is_girl() => girl,
            _ => boy,
        };
        Self { top, bottom, main, accent, pants, shoes }
    }

    fn long_sleeves(&self) -> bool {
        matches!(self.top, Top::Hoodie | Top::Jacket)
    }

    fn flared(&self) -> bool {
        matches!(self.bottom, Bottom::Skirt | Bottom::Dress)
    }
}

/// ¿Lleva falda o vestido? La animación separa los brazos y mueve el vuelo.
pub fn flared(s: &AvatarSpec) -> bool {
    Style::of(s).flared()
}

/// Prendas y colores de un color de ropa, para que el móvil dibuje lo mismo que la tele.
#[derive(Clone, Debug, serde::Serialize)]
pub struct OutfitLook {
    top: &'static str,
    /// Lo que lleva Chico con la prenda «A juego», y lo que lleva Chica.
    bottom: &'static str,
    girl: &'static str,
    accent: String,
    pants: String,
    shoes: String,
    /// Color del lazo y de la montura de las gafas con esta ropa.
    bow: String,
    frame: String,
}

pub fn css(c: Color) -> String {
    c.to_srgba().with_alpha(1.0).to_hex().to_lowercase()
}

pub fn bow(outfit: u8) -> Color {
    if outfit == 1 { hex(0xffc928) } else { hex(0xff4f6d) }
}

pub fn frame(outfit: u8) -> Color {
    if outfit == 8 { hex(0xff5f7e) } else { hex(0x33384d) }
}

pub fn outfit_looks() -> Vec<OutfitLook> {
    (0..OUTFITS.len() as u8)
        .map(|outfit| {
            let [s, girl] = [0, 1].map(|body| Style::of(&AvatarSpec { outfit, body, ..default() }));
            OutfitLook {
                top: match s.top {
                    Top::Tee => "tee",
                    Top::Band => "band",
                    Top::Stripes => "stripes",
                    Top::Hoodie => "hoodie",
                    Top::Jacket => "jacket",
                },
                bottom: s.bottom.key(),
                girl: girl.bottom.key(),
                accent: css(s.accent),
                pants: css(s.pants),
                shoes: css(s.shoes),
                bow: css(bow(outfit)),
                frame: css(frame(outfit)),
            }
        })
        .collect()
}

// ---------------------------------------------------------------- La forma continua

/// Cuerpo implícito: un tronco de secciones ovaladas y unos miembros que se funden con él.
/// `d` es negativo por dentro.
#[derive(Clone)]
struct Shape {
    /// `(altura, semiancho, semifondo)`, de abajo arriba.
    rows: Vec<[f32; 3]>,
    limbs: Vec<Vec<(Vec3, f32)>>,
    /// Radio con el que se funden.
    melt: f32,
}

/// Algo más cuadrado que una elipse: pecho y caderas con cuerpo.
const SQUARE: f32 = 2.25;

fn melt(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

impl Shape {
    /// Sección a una altura, con curvas suaves entre filas.
    fn section(&self, y: f32) -> Vec2 {
        let n = self.rows.len() - 1;
        let y = y.clamp(self.rows[0][0], self.rows[n][0]);
        let i = self.rows[1..n].iter().take_while(|r| r[0] <= y).count();
        let get = |k: isize| self.rows[(i as isize + k).clamp(0, n as isize) as usize];
        let (p0, p1, p2, p3) = (get(-1), get(0), get(1), get(2));
        let t = (y - p1[0]) / (p2[0] - p1[0]);
        let ax = |k: usize| {
            // Pendientes con la distancia real entre filas (Hermite).
            let w = p2[0] - p1[0];
            let m1 = (p2[k] - p0[k]) / (p2[0] - p0[0]).max(1e-4) * w;
            let m2 = (p3[k] - p1[k]) / (p3[0] - p1[0]).max(1e-4) * w;
            let (t2, t3) = (t * t, t * t * t);
            (2.0 * t3 - 3.0 * t2 + 1.0) * p1[k] + (t3 - 2.0 * t2 + t) * m1 + (3.0 * t2 - 2.0 * t3) * p2[k] + (t3 - t2) * m2
        };
        Vec2::new(ax(1), ax(2))
    }

    fn trunk(&self, p: Vec3) -> f32 {
        let r = self.section(p.y);
        let q = (Vec2::new(p.x, p.z) / r).abs();
        let k = (q.x.powf(SQUARE) + q.y.powf(SQUARE)).powf(1.0 / SQUARE);
        let over = (self.rows[0][0] - p.y).max(p.y - self.rows[self.rows.len() - 1][0]);
        ((k - 1.0) * r.min_element()).max(over)
    }

    fn d(&self, p: Vec3) -> f32 {
        let mut d = self.trunk(p);
        for limb in &self.limbs {
            let own = limb.windows(2).fold(f32::MAX, |best, w| {
                let ((a, ra), (b, rb)) = (w[0], w[1]);
                let h = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                best.min((p - a - (b - a) * h).length() - (ra + (rb - ra) * h))
            });
            d = melt(d, own, self.melt);
        }
        d
    }

    fn normal(&self, p: Vec3) -> Vec3 {
        let e = 0.004;
        let g = |a: Vec3| self.d(p + a * e) - self.d(p - a * e);
        Vec3::new(g(Vec3::X), g(Vec3::Y), g(Vec3::Z)).normalize_or(Vec3::Y)
    }

    /// Dónde sale de la forma quien parte de su interior en una dirección, sin pasar de `max`.
    fn cast(&self, from: Vec3, dir: Vec3, max: f32) -> Vec3 {
        let mut t = 0.0;
        for _ in 0..28 {
            let d = self.d(from + dir * t);
            if d > -2e-4 || t >= max {
                break;
            }
            t += (-d * 0.9).max(0.0012);
        }
        from + dir * t.min(max)
    }

    fn trunk_only(&self) -> Shape {
        Shape { limbs: vec![], ..self.clone() }
    }
}

/// Dirección horizontal: 0 mira al frente y crece hacia `+X`.
fn ring(a: f32) -> Vec3 {
    Vec3::new(a.sin(), 0.0, a.cos())
}

/// Desde aquí hacia arriba, los hombros se recorren en cúpula y no por alturas.
const DOME: f32 = 1.07;
const NECKLINE: f32 = 1.21;

struct Tailor {
    girl: bool,
    style: Style,
    skin: Color,
    rig: Rig,
    shirt: Shape,
    /// Solo el tronco de la camiseta, sin mangas.
    chest: Shape,
    pants: Shape,
    /// Largo de la manga y radio del brazo vestido.
    sleeve: (f32, f32),
    leg: Vec<(f32, f32)>,
    hem: f32,
    /// Bajo de la camiseta.
    low: f32,
}

impl Tailor {
    fn new(s: &AvatarSpec) -> Self {
        let girl = s.is_girl();
        let style = Style::of(s);
        let rig = Rig::new(Bones::new(girl));
        let b = &rig.bones;
        let thick = if style.top == Top::Hoodie { 0.008 } else if style.top == Top::Jacket { 0.004 } else { 0.0 };
        // Chico: hombros anchos y torso recto. Chica: hombros finos y cintura entallada.
        let mut rows = if girl {
            vec![[0.775, 0.160, 0.122], [0.83, 0.143, 0.109], [0.895, 0.121, 0.096], [0.97, 0.131, 0.105], [1.045, 0.147, 0.113], [1.105, 0.145, 0.103], [1.155, 0.112, 0.084], [1.205, 0.062, 0.064]]
        } else {
            vec![[0.775, 0.168, 0.126], [0.84, 0.163, 0.121], [0.92, 0.163, 0.119], [1.00, 0.175, 0.126], [1.07, 0.187, 0.129], [1.13, 0.172, 0.116], [1.175, 0.126, 0.095], [1.21, 0.074, 0.074]]
        };
        rows.iter_mut().for_each(|r| { r[1] += thick; r[2] += thick; });
        let (r0, r1, r2, r3) = if girl { (0.047, 0.045, 0.039, 0.034) } else { (0.057, 0.056, 0.050, 0.043) };
        let arm = |i: usize| {
            let at = |t: f32| b.at[ARM + i].transform_point(Vec3::NEG_Y * t);
            vec![(at(0.0), r0 + thick), (at(0.12), r1 + thick), (at(UPPER_ARM), r2 + thick), (at(0.40), r3 + thick)]
        };
        let shirt = Shape { rows, limbs: vec![arm(0), arm(1)], melt: 0.05 };
        let long = style.long_sleeves();
        let sleeve = if long { (0.385, r3) } else if girl { (0.095, r1) } else { (0.125, r1) };

        let floor = HIP;
        let (leg, hem) = match (style.bottom, girl) {
            (Bottom::Long, false) => (vec![(0.0, 0.078), (0.20, 0.079), (THIGH, 0.071), (0.52, 0.066), (0.70, 0.064)], floor - 0.070),
            (Bottom::Long, true) => (vec![(0.0, 0.075), (0.18, 0.071), (THIGH, 0.056), (0.48, 0.053), (0.70, 0.060)], floor - 0.105),
            (Bottom::Shorts, false) => (vec![(0.0, 0.079), (0.15, 0.085), (0.30, 0.089)], 0.285),
            (Bottom::Shorts, true) => (vec![(0.0, 0.075), (0.12, 0.081), (0.22, 0.084)], 0.185),
            _ => (vec![(0.0, 0.074), (0.16, 0.071)], 0.150),
        };
        let limb = |i: usize| leg.iter().map(|(t, r)| (b.at[LEG + i].transform_point(Vec3::NEG_Y * *t), *r)).collect();
        let rows = if girl {
            vec![[0.695, 0.105, 0.085], [0.735, 0.150, 0.112], [0.775, 0.156, 0.117], [0.83, 0.141, 0.107], [0.895, 0.120, 0.095], [0.93, 0.118, 0.094]]
        } else {
            vec![[0.690, 0.110, 0.088], [0.735, 0.156, 0.114], [0.775, 0.154, 0.112], [0.81, 0.147, 0.106], [0.86, 0.142, 0.101], [0.90, 0.138, 0.098]]
        };
        let pants = Shape { rows, limbs: vec![limb(0), limb(1)], melt: 0.035 };
        // Ellas llevan la camiseta por dentro; las sudaderas, por fuera del pantalón.
        let low = if !girl { 0.785 } else if style.top == Top::Hoodie && !style.flared() { 0.80 } else { 0.885 };
        Self { girl, skin: hex(SKINS[s.skin as usize]), chest: shirt.trunk_only(), rig, shirt, pants, sleeve, leg, hem, low, style }
    }

    /// Sombra suave en los rincones: axilas, entrepierna y lo que tapa otra prenda.
    fn shade(&self, p: Vec3, n: Vec3, c: Color) -> Color {
        let far = |s: &Shape| s.d(p + n * 0.05);
        let open = (far(&self.shirt).min(far(&self.pants)) / 0.05).clamp(0.0, 1.0);
        darken(c, 0.17 * (1.0 - open) + 0.035 * (0.5 - 0.5 * n.y))
    }

    /// Punto de la camiseta a la altura `h` y el ángulo `a`, despegado `lift`.
    fn on_shirt(&self, h: f32, a: f32, lift: f32) -> Vec3 {
        let (from, dir) = if h <= DOME {
            (Vec3::Y * h, ring(a))
        } else {
            let e = (h - DOME) / (NECKLINE - DOME) * if self.girl { 1.10 } else { 1.05 };
            (Vec3::Y * DOME, ring(a) * e.cos() + Vec3::Y * e.sin())
        };
        // Lo que tapa la manga se queda dentro de ella.
        let own = self.chest.cast(from, dir, 0.4).distance(from);
        let p = self.shirt.cast(from, dir, own + 0.014);
        if lift == 0.0 { p } else { p + self.shirt.normal(p) * lift }
    }

    /// Punto de la manga a `t` del hombro; con `t` negativo sube por la cúpula del hombro.
    fn on_sleeve(&self, i: usize, t: f32, a: f32, lift: f32) -> Vec3 {
        let b = self.rig.bones.at[ARM + i];
        let (from, dir) = if t >= 0.0 { (Vec3::NEG_Y * t, ring(a)) } else {
            let e = -t * PI / 2.0;
            (Vec3::ZERO, ring(a) * e.cos() + Vec3::Y * e.sin())
        };
        let r = self.shirt.limbs[i][0].1;
        let p = self.shirt.cast(b.transform_point(from), b.rotation * dir, r * 1.28);
        if lift == 0.0 { p } else { p + self.shirt.normal(p) * lift }
    }

    fn on_pants(&self, h: f32, a: f32, lift: f32) -> Vec3 {
        let p = self.pants.cast(Vec3::Y * h, ring(a), self.pants.trunk_only().cast(Vec3::Y * h, ring(a), 0.4).distance(Vec3::Y * h) + 0.01);
        if lift == 0.0 { p } else { p + self.pants.normal(p) * lift }
    }

    fn on_leg(&self, i: usize, t: f32, a: f32, lift: f32) -> Vec3 {
        let b = self.rig.bones.at[LEG + i];
        let (from, dir) = if t >= 0.0 { (Vec3::NEG_Y * t, ring(a)) } else {
            let e = -t * PI / 2.0;
            (Vec3::ZERO, ring(a) * e.cos() + Vec3::Y * e.sin())
        };
        let p = self.pants.cast(b.transform_point(from), b.rotation * dir, self.leg[0].1 * 1.22);
        if lift == 0.0 { p } else { p + self.pants.normal(p) * lift }
    }

    /// Tela lisa sobre una forma: rejilla `at(u, v)` con las normales de la propia forma.
    fn cloth(&mut self, part: Part, pants: bool, [nu, nv]: [usize; 2], wrap: bool, c: Color, at: impl Fn(&Self, f32, f32) -> Vec3) {
        let shape = if pants { &self.pants } else { &self.shirt };
        let mut g = Geo::new();
        g.tex(Tex::Cloth).surface(nu, nv, wrap, |u, v| at(self, u, v), |_, _| c);
        g.relight(|p, _| shape.normal(p));
        g.paint(|p, n| self.shade(p, n, c));
        self.rig.sew(part, &g, Transform::IDENTITY);
    }

    /// Pieza con su propio relieve (bolsillos, cuellos): las normales salen de sus caras.
    fn patch(&mut self, part: Part, [nu, nv]: [usize; 2], c: Color, at: impl Fn(&Self, f32, f32) -> Vec3) {
        let mut g = Geo::new();
        g.tex(Tex::Cloth).surface(nu, nv, false, |u, v| at(self, u, v), |_, _| c);
        self.rig.sew(part, &g, Transform::IDENTITY);
    }

    /// Costura, ribete o dobladillo: un cordón fino que sigue unos puntos.
    fn cord(&mut self, part: Part, r: f32, c: Color, pts: &[Vec3]) {
        let mut g = Geo::new();
        cord(g.tex(Tex::Cloth), pts, |_| r, c);
        self.rig.sew(part, &g, Transform::IDENTITY);
    }

    // ------------------------------------------------------------ Camiseta

    /// Altura del escote en cada ángulo: baja por delante.
    fn neckline(&self, a: f32) -> f32 {
        let dip = if self.girl && !self.style.long_sleeves() { 0.042 } else { 0.022 };
        NECKLINE - 0.012 - dip * smooth(0.1, 1.0, a.cos())
    }

    /// Franjas de la camiseta, de abajo arriba.
    fn shirt_bands(&self) -> Vec<(f32, f32, Color)> {
        let Style { main, accent, .. } = self.style;
        let low = self.low;
        match self.style.top {
            Top::Band => vec![(low, 1.0, main), (1.0, 1.068, accent), (1.068, 9.0, main)],
            Top::Stripes => {
                let mut v = vec![];
                let mut y = low;
                for k in 0.. {
                    let next = if y + 0.036 > 1.16 { 9.0 } else { y + 0.036 };
                    v.push((y, next, if k % 2 == 0 { main } else { accent }));
                    y = next;
                    if y > 2.0 {
                        break;
                    }
                }
                v
            }
            Top::Jacket => vec![(low, 9.0, accent)],
            _ => vec![(low, 9.0, main)],
        }
    }

    fn shirt(&mut self, s: &AvatarSpec) {
        let Style { top, main, accent, .. } = self.style;
        let seam = darken(main, 0.16);
        let jacket = top == Top::Jacket;
        // Piel del escote, por debajo de la tela.
        let skin = self.skin;
        let mut g = Geo::new();
        g.tex(Tex::Skin).surface(24, 4, true, |u, v| self.on_shirt(1.12 + 0.10 * v, u * TAU, -0.007), |_, _| skin);
        self.rig.sew(Part::Trunk, &g, Transform::IDENTITY);

        for (from, to, c) in self.shirt_bands() {
            // Filas más juntas en los hombros, que es donde más se curva.
            let rows = (((to.min(NECKLINE) - from) / 0.034).ceil() as usize).max(1);
            let inset = if jacket { -0.011 } else { 0.0 };
            // Bajo una chaqueta solo se ve la pechera.
            let (turn, start, cols) = if jacket { (1.7, -0.85, 14) } else { (TAU, 0.0, 36) };
            self.cloth(Part::Trunk, false, [cols, rows], !jacket, c, |t, u, v| {
                let a = start + u * turn;
                t.on_shirt(from + (to.min(t.neckline(a)) - from) * v, a, inset)
            });
        }
        // Mangas, del puño al hombro, con su cúpula.
        let (end, r) = self.sleeve;
        for i in 0..2 {
            let rows = if self.style.long_sleeves() { 14 } else { 7 };
            self.cloth(Part::Arm(i), false, [18, rows], true, main, |t, u, v| {
                let k = v * 1.30;
                t.on_sleeve(i, if k < 1.0 { end * (1.0 - k) } else { -(k - 1.0) / 0.30 * 0.96 }, u * TAU, 0.0)
            });
            self.cuff(i, end, r, if matches!(top, Top::Band | Top::Stripes) { accent } else { seam });
        }
        // Bajo de la camiseta.
        let low = self.low;
        if !jacket && low < 0.87 {
            if top == Top::Hoodie {
                self.rib(low, darken(main, 0.10));
            } else {
                let c = if top == Top::Stripes { main } else { darken(main, 0.07) };
                self.cord(Part::Trunk, 0.0055, c, &loop_of(36, |a| self.on_shirt(low, a, 0.001)));
                self.cord(Part::Trunk, 0.0018, seam, &loop_of(36, |a| self.on_shirt(low + 0.020, a, 0.0)));
            }
        }
        match top {
            Top::Tee | Top::Band => {
                self.collar_rib(if top == Top::Band || self.style.bottom == Bottom::Dress { accent } else { darken(main, 0.10) });
                if self.style.bottom == Bottom::Dress {
                    self.peter_pan(accent);
                } else if s.outfit >= TEE {
                    self.emblem((s.outfit - TEE) as usize % TEES.len());
                } else if top == Top::Tee {
                    self.pocket(Part::Trunk, [0.24, 0.72], [1.005, 1.075], accent, false);
                }
            }
            Top::Stripes => {
                self.polo_collar(accent);
                self.placket(accent, darken(main, 0.1));
            }
            Top::Hoodie => self.hoodie(),
            Top::Jacket => self.jacket(s),
        }
    }

    /// Remate de la manga: ribete, pespunte y el interior a oscuras.
    fn cuff(&mut self, i: usize, end: f32, r: f32, c: Color) {
        let main = self.style.main;
        if self.style.long_sleeves() {
            // Puño elástico que recoge la manga.
            let c = if self.style.top == Top::Hoodie { darken(main, 0.10) } else { darken(main, 0.14) };
            let mut g = Geo::new();
            g.tex(Tex::Cloth).lathe(Vec3::NEG_Y * (end + 0.036), &[(r * 0.72, 0.004), (r * 0.94, 0.0), (r + 0.004, 0.006), (r + 0.006, 0.030), (r + 0.002, 0.040), (r - 0.006, 0.042)], 18, c);
            self.rig.sew(Part::Arm(i), &g, self.rig.bones.at[ARM + i]);
            return;
        }
        self.cord(Part::Arm(i), 0.0048, c, &loop_of(20, |a| self.on_sleeve(i, end, a, 0.001)));
        if self.style.top == Top::Tee {
            self.cord(Part::Arm(i), 0.0016, darken(main, 0.16), &loop_of(20, |a| self.on_sleeve(i, end - 0.018, a, 0.0)));
        }
        self.lining(Part::Arm(i), self.rig.bones.at[ARM + i], end - 0.002, r + 0.002, darken(main, 0.4));
    }

    /// Tapa por debajo el hueco entre la tela y la piel.
    fn lining(&mut self, part: Part, at: Transform, t: f32, r: f32, c: Color) {
        let mut g = Geo::new();
        g.tex(Tex::Cloth).surface(18, 1, true, |u, v| ring(u * TAU) * r * (0.45 + 0.55 * v) - Vec3::Y * t, |_, _| c);
        self.rig.sew(part, &g, at);
    }

    /// Cinturilla elástica de una sudadera o una cazadora.
    fn rib(&mut self, low: f32, c: Color) {
        self.cloth(Part::Trunk, false, [36, 2], true, c, |t, u, v| t.on_shirt(low - 0.010 + 0.036 * v, u * TAU, 0.0035 + 0.004 * (v * PI).sin()));
        for h in [low - 0.010, low + 0.026] {
            self.cord(Part::Trunk, 0.0042, c, &loop_of(36, |a| self.on_shirt(h, a, 0.002)));
        }
    }

    fn collar_rib(&mut self, c: Color) {
        self.cord(Part::Trunk, 0.0085, c, &loop_of(32, |a| self.on_shirt(self.neckline(a), a, 0.002)));
    }

    /// Bolsillo de parche con su pespunte y, si toca, su solapa.
    fn pocket(&mut self, part: Part, [a0, a1]: [f32; 2], [h0, h1]: [f32; 2], c: Color, flap: bool) {
        let puff = |u: f32, v: f32| 0.0055 * (1.0 - (2.0 * u - 1.0).abs().powi(8)) * (1.0 - (2.0 * v - 1.0).abs().powi(8)) - 0.001;
        // Las esquinas de abajo, redondeadas.
        let at = move |t: &Self, u: f32, v: f32, lift: f32| {
            let round = 0.18 * smooth(0.35, 0.0, v).powi(2);
            let a = a0 + (a1 - a0) * (0.5 + (u - 0.5) * (1.0 - round));
            t.on_shirt(h0 + (h1 - h0) * v, a, lift)
        };
        self.patch(part, [9, 8], c, |t, u, v| at(t, u, v, puff(u, v)));
        let line = darken(c, 0.20);
        let edge: Vec<Vec3> = (0..=18)
            .map(|k| {
                let k = k as f32 / 18.0 * 3.0;
                let (u, v) = if k < 1.0 { (0.07, 0.93 - 0.85 * k) } else if k < 2.0 { (0.07 + 0.86 * (k - 1.0), 0.08) } else { (0.93, 0.08 + 0.85 * (k - 2.0)) };
                at(self, u, v, 0.0045)
            })
            .collect();
        self.cord(part, 0.0013, line, &edge);
        if flap {
            let c = darken(c, 0.07);
            self.patch(part, [9, 4], c, |t, u, v| {
                let point = 0.014 * (1.0 - (2.0 * u - 1.0).abs()) * (1.0 - v);
                t.on_shirt(h1 - 0.020 - point + (0.028 + point) * v, a0 - 0.02 + (a1 - a0 + 0.04) * u, 0.0085 * (1.0 - (2.0 * u - 1.0).abs().powi(10)) * (1.0 - (2.0 * v - 1.0).abs().powi(6)) - 0.001)
            });
            let mut g = Geo::new();
            g.ellipsoid_res(self.on_shirt(h1 - 0.022, (a0 + a1) / 2.0, 0.009), Vec3::splat(0.0055), hex(0xe8c25a), 8, 5);
            self.rig.sew(part, &g, Transform::IDENTITY);
        } else {
            self.cord(part, 0.0032, darken(c, 0.08), &(0..=8).map(|k| at(self, k as f32 / 8.0, 0.97, 0.003)).collect::<Vec<_>>());
        }
    }

    /// Dibujo de las camisetas internas: corazón, estrella en la de platino y, en la negra, una
    /// interrogación por delante y por detrás. Sigue la forma del pecho.
    fn emblem(&mut self, tee: usize) {
        const PLATINUM: usize = 5;
        // `x` crece hacia la derecha de quien mira.
        let on = |t: &Self, x: f32, h: f32, back: bool, lift: f32| {
            let s = if back { -1.0 } else { 1.0 };
            let p = t.shirt.cast(Vec3::new(x * s, h, 0.0), Vec3::Z * s, 0.4);
            p + t.shirt.normal(p) * lift
        };
        if tee > PLATINUM {
            for back in [false, true] {
                let mut line: Vec<Vec3> = (0..=14).map(|k| {
                    let a = 2.95 - k as f32 * 0.31;
                    on(self, a.cos() * 0.050, 1.070 + a.sin() * 0.047, back, 0.0)
                }).collect();
                line.extend([1.008, 0.984].map(|h| on(self, 0.0, h, back, 0.0)));
                self.cord(Part::Trunk, 0.0165, WHITE, &line);
                let mut g = Geo::new();
                g.tex(Tex::Cloth).ellipsoid_res(on(self, 0.0, 0.936, back, 0.0), Vec3::new(0.021, 0.021, 0.014), WHITE, 14, 9);
                self.rig.sew(Part::Trunk, &g, Transform::IDENTITY);
            }
            return;
        }
        self.patch(Part::Trunk, [40, 6], WHITE, |t, u, v| {
            let a = u * TAU;
            let edge = if tee == PLATINUM {
                let k = (u * 10.0).fract();
                let r = if ((u * 10.0) as usize).is_multiple_of(2) { 0.082 + (0.038 - 0.082) * k } else { 0.038 + (0.082 - 0.038) * k };
                Vec2::new(a.sin(), a.cos()) * r
            } else {
                Vec2::new(16.0 * a.sin().powi(3), 13.0 * a.cos() - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos()) * 0.0042
            };
            on(t, edge.x * v, 1.045 + edge.y * v, false, 0.006 * (1.0 - v.powi(6)) + 0.0005)
        });
    }

    /// Dos mitades de cuello redondo, de vestido.
    fn peter_pan(&mut self, c: Color) {
        let c = if c == self.style.main { WHITE } else { c };
        for side in [1.0f32, -1.0] {
            let at = move |t: &Self, u: f32, v: f32, lift: f32| {
                let u = if side > 0.0 { u } else { 1.0 - u };
                let a = side * (0.05 + (PI - 0.12) * u);
                let deep = 0.040 * (1.0 - (2.0 * u - 1.0).abs().powi(6)).max(0.0).powf(0.5);
                t.on_shirt(t.neckline(a) - deep * (1.0 - v), a, lift)
            };
            self.patch(Part::Trunk, [18, 4], c, |t, u, v| at(t, u, v, 0.008));
            let edge: Vec<Vec3> = (0..=18).map(|k| at(self, k as f32 / 18.0, 0.0, 0.0045)).collect();
            self.cord(Part::Trunk, 0.0042, darken(c, 0.05), &edge);
        }
    }

    fn polo_collar(&mut self, c: Color) {
        for side in [1.0f32, -1.0] {
            let at = move |t: &Self, u: f32, v: f32, lift: f32| {
                let u = if side > 0.0 { u } else { 1.0 - u };
                let a = side * (0.07 + (PI - 0.07) * u);
                // Pico por delante.
                let deep = 0.030 + 0.026 * smooth(0.30, 0.0, u);
                t.on_shirt(t.neckline(a) + 0.006 - deep * (1.0 - v), a + side * 0.20 * (1.0 - v) * smooth(0.3, 0.0, u), lift)
            };
            self.patch(Part::Trunk, [16, 4], c, |t, u, v| at(t, u, v, 0.009 + 0.005 * v));
            let edge: Vec<Vec3> = (0..=16).map(|k| at(self, k as f32 / 16.0, 0.0, 0.006)).collect();
            self.cord(Part::Trunk, 0.0042, darken(c, 0.06), &edge);
        }
        self.cord(Part::Trunk, 0.0080, c, &loop_of(28, |a| self.on_shirt(self.neckline(a) + 0.006, a, 0.008)));
    }

    /// Tapeta con botones.
    fn placket(&mut self, c: Color, button: Color) {
        self.patch(Part::Trunk, [3, 8], c, |t, u, v| {
            let a = (u - 0.5) * 0.20;
            t.on_shirt(1.075 + (t.neckline(a) - 1.075) * v, a, 0.004)
        });
        let mut g = Geo::new();
        for h in [1.095, 1.128] {
            g.ellipsoid_res(self.on_shirt(h, 0.0, 0.006), Vec3::splat(0.0065), button, 8, 5);
        }
        self.rig.sew(Part::Trunk, &g, Transform::IDENTITY);
    }

    /// Cremallera con su tirador, del bajo al punto `top`.
    fn zipper(&mut self, a: f32, top: f32, inset: f32) {
        let low = self.low;
        let line = |lift: f32, n: usize| (0..=n).map(|k| self.on_shirt(low + (top - low) * k as f32 / n as f32, a, lift)).collect::<Vec<_>>();
        let (tape, teeth) = (line(0.0005 + inset, 14), line(0.0035 + inset, 14));
        self.cord(Part::Trunk, 0.0085, darken(self.style.main, 0.22), &tape);
        self.cord(Part::Trunk, 0.0040, hex(0xd9dce4), &teeth);
        let p = self.on_shirt(top - 0.012, a, 0.010 + inset);
        let mut g = Geo::new();
        g.rounded_box(p, Vec3::new(0.0055, 0.012, 0.003), 0.0025, hex(0xe9ebf0));
        self.rig.sew(Part::Trunk, &g, Transform::IDENTITY);
    }

    fn hoodie(&mut self) {
        let Style { main, accent, .. } = self.style;
        let (low, neck) = (self.low, self.neckline(0.0));
        self.zipper(0.0, neck - 0.01, 0.0);
        // Bolsillo canguro partido por la cremallera, con la boca en diagonal.
        for side in [1.0f32, -1.0] {
            let (h0, h1) = (low + 0.030, low + if low > 0.85 { 0.095 } else { 0.130 });
            let at = move |t: &Self, u: f32, v: f32, lift: f32| {
                let u = if side > 0.0 { u } else { 1.0 - u };
                let wide = 0.80 - 0.34 * smooth(0.25, 1.0, v);
                t.on_shirt(h0 + (h1 - h0) * v, side * (0.085 + (wide - 0.085) * u), lift)
            };
            let c = darken(main, 0.05);
            self.patch(Part::Trunk, [10, 8], c, |t, u, v| at(t, u, v, 0.0065 * (1.0 - (2.0 * u - 1.0).abs().powi(8)) * (1.0 - (2.0 * v - 1.0).abs().powi(10)) - 0.001));
            let outer = if side > 0.0 { 0.96 } else { 0.04 };
            self.cord(Part::Trunk, 0.0042, darken(main, 0.15), &(0..=9).map(|k| at(self, outer, k as f32 / 9.0, 0.004)).collect::<Vec<_>>());
            self.cord(Part::Trunk, 0.0016, darken(main, 0.18), &(0..=9).map(|k| at(self, k as f32 / 9.0, 0.96, 0.002)).collect::<Vec<_>>());
            // Cordón de la capucha.
            let mut g = Geo::new();
            let drop: Vec<Vec3> = [(-0.004, 0.012), (-0.030, 0.014), (-0.060, 0.012), (-0.088, 0.009)].map(|(dy, l)| self.on_shirt(neck + dy, side * (0.23 - dy * 0.5), l)).to_vec();
            cord(g.tex(Tex::Cloth), &drop, |_| 0.0048, accent);
            g.ellipsoid_res(drop[3], Vec3::new(0.0065, 0.011, 0.0065), accent, 8, 6);
            self.rig.sew(Part::Trunk, &g, Transform::IDENTITY);
        }
        // Capucha: arranca fina bajo la barbilla y se amontona en la espalda.
        let c = darken(main, 0.03);
        let mut g = Geo::new();
        g.tex(Tex::Cloth);
        let pts: Vec<Vec3> = (0..=24)
            .map(|k| {
                let a = 0.10 + (TAU - 0.20) * k as f32 / 24.0;
                let back = 0.5 - 0.5 * a.cos();
                self.on_shirt(self.neckline(a) - 0.010 * back, a, 0.012 + 0.012 * back)
            })
            .collect();
        cord(&mut g, &pts, |t| 0.017 + 0.021 * (t * PI).sin().max(0.0).powi(2), c);
        let k = if self.girl { 0.86 } else { 1.0 };
        g.surface(20, 12, true, |u, v| {
            let d = sphere_dir(u, v);
            Vec3::new(d.x * 0.112 * (1.0 - 0.25 * d.y), d.y * 0.078 - 0.022 * d.x.abs(), d.z * 0.050) * k + Vec3::new(0.0, 1.128, -0.118 * k)
        }, |p, _| mix(darken(c, 0.10), c, smooth(1.05, 1.15, p.y)));
        self.rig.sew(Part::Trunk, &g, Transform::IDENTITY);
    }

    /// Chaqueta abierta: la abertura se ensancha hacia arriba.
    fn jacket(&mut self, s: &AvatarSpec) {
        let main = self.style.main;
        // La de ella es corta y deja ver la cinturilla.
        let low = if self.girl { 0.922 } else { self.low };
        let open = move |h: f32| 0.13 + 0.42 * smooth(low, 1.15, h);
        let rows = ((NECKLINE - low) / 0.034).ceil() as usize;
        self.cloth(Part::Trunk, false, [32, rows], false, main, |t, u, v| {
            // Una vuelta para que el escote y la abertura se encuentren sin escalones.
            let h = low + (NECKLINE - 0.012 - low) * v;
            t.on_shirt(h, open(h) + (TAU - 2.0 * open(h)) * u, 0.0)
        });
        let line = |t: &Self, side: f32, from: f32, to: f32, shift: f32, lift: f32| -> Vec<Vec3> {
            (0..=14).map(|k| { let h = from + (to - from) * k as f32 / 14.0; t.on_shirt(h, side * (open(h) + shift), lift) }).collect()
        };
        let trim = darken(main, 0.13);
        for side in [1.0f32, -1.0] {
            let pts = line(self, side, low, NECKLINE - 0.012, 0.0, -0.001);
            self.cord(Part::Trunk, 0.0060, trim, &pts);
        }
        if s.is_michael() {
            // Esmoquin: solapas de raso, pajarita, botones y pañuelo.
            let pink = hex(0xff2f92);
            for side in [1.0f32, -1.0] {
                self.patch(Part::Trunk, [5, 12], hex(0x4a2a9e), |t, u, v| {
                    let u = if side > 0.0 { u } else { 1.0 - u };
                    let h = 0.88 + (NECKLINE - 0.02 - 0.88) * v;
                    let wide = 0.42 * (v * PI * 0.80).sin().powf(0.7);
                    t.on_shirt(h, side * (open(h) - 0.02 + wide * u), 0.0075)
                });
            }
            let mut g = Geo::new();
            g.tex(Tex::Cloth);
            let at = self.on_shirt(1.176, 0.0, 0.012);
            for sx in [-1.0f32, 1.0] {
                // Cada ala, más ancha por fuera.
                g.surface(14, 8, true, |u, v| {
                    let d = sphere_dir(u, v);
                    let out = (d.x * sx * 0.5 + 0.5).clamp(0.0, 1.0);
                    at + Vec3::new(sx * 0.036 + d.x * 0.036, d.y * (0.014 + 0.024 * out), d.z * 0.015)
                }, |_, _| pink);
            }
            g.ellipsoid_res(at + Vec3::Z * 0.008, Vec3::new(0.013, 0.016, 0.012), hex(0xd61f77), 10, 7);
            for h in [0.88, 0.94, 1.0] {
                g.ellipsoid_res(self.on_shirt(h, 0.0, -0.007), Vec3::splat(0.0075), INK, 8, 6);
            }
            self.rig.sew(Part::Trunk, &g, Transform::IDENTITY);
            self.patch(Part::Trunk, [6, 4], pink, |t, u, v| t.on_shirt(1.045 + (0.034 - 0.036 * (u - 0.45).abs()) * v, 0.80 + 0.24 * u, 0.0075));
            self.cord(Part::Trunk, 0.0050, trim, &loop_of(36, |a| self.on_shirt(low, if a < PI { a.max(open(low)) } else { a.min(TAU - open(low)) }, 0.0)));
            return;
        }
        // Cuello alto vuelto, cinturilla, bolsillos con solapa y cremallera a un lado.
        let ends = open(NECKLINE);
        let collar: Vec<Vec3> = (0..=22).map(|k| { let a = ends + (TAU - 2.0 * ends) * k as f32 / 22.0; self.on_shirt(NECKLINE - 0.014, a, 0.006) + Vec3::Y * 0.004 }).collect();
        self.cord(Part::Trunk, 0.0165, darken(main, 0.07), &collar);
        for side in [1.0f32, -1.0] {
            self.patch(Part::Trunk, [5, 6], darken(main, 0.05), |t, u, v| {
                // Solapa pequeña que cae desde el cuello.
                let u = if side > 0.0 { u } else { 1.0 - u };
                let h = NECKLINE - 0.016 - 0.075 * (1.0 - v) * (1.0 - 0.45 * u);
                t.on_shirt(h, side * (open(h) - 0.015 + 0.34 * u), 0.009)
            });
            let zip = line(self, side, low + 0.02, 1.13, 0.045, 0.002);
            self.cord(Part::Trunk, 0.0026, hex(0xd9dce4), &zip);
            let a = if side > 0.0 { [0.42, 0.88] } else { [-0.88, -0.42] };
            let h = if self.girl { [1.0, 1.062] } else { [1.0, 1.072] };
            self.pocket(Part::Trunk, a, h, darken(main, 0.03), true);
        }
        let c = darken(main, 0.13);
        let from = open(low);
        self.cloth(Part::Trunk, false, [32, 2], false, c, |t, u, v| t.on_shirt(low - 0.008 + 0.034 * v, from + (TAU - 2.0 * from) * u, 0.0045 + 0.004 * (v * PI).sin()));
        for h in [low - 0.008, low + 0.026] {
            let edge: Vec<Vec3> = (0..=32).map(|k| self.on_shirt(h, from + (TAU - 2.0 * from) * k as f32 / 32.0, 0.003)).collect();
            self.cord(Part::Trunk, 0.0045, c, &edge);
        }
    }

    // ------------------------------------------------------------ Pantalón y falda

    fn pants(&mut self) {
        let c = self.style.pants;
        let (seam, light) = (darken(c, 0.18), lighten(c, 0.14));
        let top = if self.girl { 0.905 } else { 0.86 };
        self.cloth(Part::Pelvis, true, [32, 6], true, c, |t, u, v| t.on_pants(0.705 + (top - 0.705) * v, u * TAU, 0.0));
        let hem = self.hem;
        let (long, flared) = (self.style.bottom == Bottom::Long, self.style.flared());
        for i in 0..2 {
            let rows = if long { 16 } else { 8 };
            self.cloth(Part::Leg(i), true, [20, rows], true, c, |t, u, v| {
                let k = v * 1.22;
                t.on_leg(i, if k < 1.0 { hem * (1.0 - k) } else { -(k - 1.0) / 0.22 * 0.30 }, u * TAU, 0.0)
            });
            let r = self.leg.iter().rev().find(|l| l.0 <= hem).unwrap().1;
            self.lining(Part::Leg(i), self.rig.bones.at[LEG + i], hem - 0.003, r + 0.003, darken(c, 0.42));
            if flared {
                continue;
            }
            let out = if i == 0 { PI / 2.0 } else { -PI / 2.0 };
            if long && !self.girl {
                // Bajo vuelto, más claro.
                self.cloth(Part::Leg(i), true, [20, 2], true, light, |t, u, v| t.on_leg(i, hem - 0.040 * v, u * TAU, 0.0065));
                for t in [hem, hem - 0.040] {
                    self.cord(Part::Leg(i), 0.0052, light, &loop_of(22, |a| self.on_leg(i, t, a, 0.0030)));
                }
            } else {
                self.cord(Part::Leg(i), 0.0052, darken(c, 0.07), &loop_of(22, |a| self.on_leg(i, hem, a, 0.001)));
                self.cord(Part::Leg(i), 0.0017, seam, &loop_of(22, |a| self.on_leg(i, hem - 0.022, a, 0.0)));
            }
            let end = if long && !self.girl { hem - 0.046 } else { hem };
            let side: Vec<Vec3> = (0..=10).map(|k| self.on_leg(i, 0.03 + (end - 0.03) * k as f32 / 10.0, out, 0.0)).collect();
            self.cord(Part::Leg(i), 0.0020, seam, &side);
        }
        if flared {
            return;
        }
        // Bolsillos: la boca en curva a cada lado y dos parches detrás.
        for side in [1.0f32, -1.0] {
            let h1 = if self.girl { 0.872f32 } else { 0.835 }.min(self.low - 0.012);
            let h0 = h1 - 0.055;
            let mouth: Vec<Vec3> = (0..=8).map(|k| { let t = k as f32 / 8.0; self.on_pants(h1 - (h1 - h0) * t.powf(1.6), side * (0.62 + 0.62 * t.powf(0.7)), 0.001) }).collect();
            self.cord(Part::Pelvis, 0.0026, seam, &mouth);
            self.patch(Part::Pelvis, [6, 5], darken(c, 0.04), |t, u, v| {
                let a = PI + side * 0.50 + (u - 0.5) * 0.56;
                t.on_pants(0.745 + 0.062 * v, a, 0.0055 * (1.0 - (2.0 * u - 1.0).abs().powi(8)) * (1.0 - (2.0 * v - 1.0).abs().powi(8)) - 0.001)
            });
        }
        if self.girl && self.low > 0.85 {
            // Talle alto: cinturilla con su botón y dos pespuntes al frente.
            self.waistband(darken(c, 0.10), hex(0xf2cf6b));
            let fly: Vec<Vec3> = (0..=6).map(|k| self.on_pants(0.868 - 0.10 * k as f32 / 6.0, 0.10 * (1.0 - (k as f32 / 6.0).powi(4)), 0.0005)).collect();
            self.cord(Part::Pelvis, 0.0018, seam, &fly);
        } else if !self.girl {
            let fly: Vec<Vec3> = (0..=6).map(|k| self.on_pants(0.772 - 0.055 * k as f32 / 6.0, 0.10 * (1.0 - (k as f32 / 6.0).powi(4)), 0.0005)).collect();
            self.cord(Part::Pelvis, 0.0020, seam, &fly);
        }
    }

    /// Cinturilla o fajín a la altura del talle, ceñida a la camiseta.
    fn waistband(&mut self, c: Color, button: Color) {
        self.cloth(Part::Trunk, false, [32, 2], true, c, |t, u, v| t.on_shirt(0.872 + 0.032 * v, u * TAU, 0.006 + 0.0025 * (v * PI).sin()));
        for h in [0.872, 0.904] {
            self.cord(Part::Trunk, 0.0040, c, &loop_of(32, |a| self.on_shirt(h, a, 0.004)));
        }
        let mut g = Geo::new();
        g.ellipsoid_res(self.on_shirt(0.888, 0.0, 0.010), Vec3::new(0.0095, 0.0095, 0.005), button, 10, 6);
        self.rig.sew(Part::Trunk, &g, Transform::IDENTITY);
    }

    /// Falda con vuelo: pliegues suaves que se abren hacia el bajo.
    fn skirt(&mut self) {
        let dress = self.style.bottom == Bottom::Dress;
        let Style { top, main, accent, pants, .. } = self.style;
        let under = top == Top::Jacket;
        let c = if !dress { pants } else if under { accent } else { main };
        let (hem, wide, folds, deep) = if dress { (0.455, 0.285, 9.0, 0.050) } else { (0.505, 0.250, 14.0, 0.034) };
        let from = 0.888;
        let waist = self.shirt.section(from);
        let point = move |u: f32, v: f32, lift: f32| {
            let a = u * TAU;
            // Cae de la cintura como una campana: redonda en la cadera y casi recta al final.
            let t = v;
            let bell = 0.42 * (1.0 - (1.0 - t).powi(3)) + 0.58 * t.powf(1.15);
            let fold = 1.0 + deep * smooth(0.05, 1.0, t) * (a * folds).cos();
            let r = Vec2::new(waist.x + 0.004 + (wide - waist.x) * bell, waist.y + 0.004 + (wide * 0.90 - waist.y) * bell) * fold + Vec2::splat(lift);
            // El bajo ondea un poco.
            Vec3::new(a.sin() * r.x, from - (from - hem) * t + 0.008 * t * (a * folds).cos(), a.cos() * r.y)
        };
        // Bandas de color, de la cintura al bajo.
        let trim = if dress { if under { darken(accent, 0.12) } else { accent } } else { lighten(c, 0.22) };
        let bands: Vec<(f32, f32, Color)> = match (top, dress) {
            (Top::Stripes, true) => vec![(0.0, 0.62, c), (0.62, 0.70, accent), (0.70, 0.80, c), (0.80, 0.88, accent), (0.88, 1.0, c)],
            (Top::Band, true) => vec![(0.0, 0.74, c), (0.74, 0.90, accent), (0.90, 1.0, c)],
            (_, true) => vec![(0.0, 0.90, c), (0.90, 1.0, trim)],
            _ => vec![(0.0, 0.88, c), (0.88, 0.93, trim), (0.93, 1.0, c)],
        };
        let mut g = Geo::new();
        g.tex(Tex::Cloth);
        for (v0, v1, c) in bands {
            let rows = ((v1 - v0) * 9.0).ceil() as usize;
            g.surface(72, rows, true, |u, v| point(u, v1 + (v0 - v1) * v, 0.0), move |p, _| {
                // El fondo de cada pliegue, algo más oscuro.
                let a = p.x.atan2(p.z);
                let t = (from - p.y) / (from - hem);
                darken(c, 0.15 * smooth(0.05, 0.8, t) * (0.5 - 0.5 * (a * folds).cos()) + 0.05 * (1.0 - t))
            });
        }
        // El forro se ve al correr y al saltar.
        g.surface(36, 4, true, |u, v| point(1.0 - u, 1.0 - 0.8 * v, -0.006), |_, _| darken(c, 0.34));
        cord(&mut g, &loop_of(72, |a| point(a / TAU, 1.0, 0.0)), |_| 0.0042, if dress && !matches!(top, Top::Stripes | Top::Band) { trim } else { darken(c, 0.06) });
        self.rig.sew(Part::Skirt, &g, Transform::IDENTITY);
        if !dress {
            self.waistband(darken(c, 0.10), hex(0xf2cf6b));
            return;
        }
        // Fajín con su lazo a la espalda.
        let sash = if under { main } else if css(accent) == css(WHITE) || accent == Color::WHITE { darken(main, 0.22) } else { accent };
        self.waistband(sash, sash);
        let mut g = Geo::new();
        g.tex(Tex::Cloth);
        let knot = self.on_shirt(0.89, PI, 0.012);
        for sx in [-1.0f32, 1.0] {
            g.surface(12, 8, true, |u, v| {
                let d = sphere_dir(u, v);
                let out = d.x * sx * 0.5 + 0.5;
                knot + Vec3::new(sx * 0.042 + d.x * 0.042, 0.010 + d.y * (0.012 + 0.024 * out), d.z * 0.014 - 0.012 * out)
            }, |_, _| sash);
            g.surface(4, 5, false, |u, v| knot + Vec3::new(sx * (0.004 + 0.052 * (1.0 - v)) + (0.5 - u) * 0.026, -0.12 * (1.0 - v), -0.012 - 0.048 * (1.0 - v)), |_, _| darken(sash, 0.08));
        }
        g.ellipsoid_res(knot, Vec3::new(0.014, 0.017, 0.013), darken(sash, 0.10), 10, 6);
        self.rig.sew(Part::Trunk, &g, Transform::IDENTITY);
    }

    // ------------------------------------------------------------ Piel y calzado

    fn neck(&mut self) {
        let r = if self.girl { 0.050 } else { 0.063 };
        let mut g = Geo::new();
        let skin = self.skin;
        g.tex(Tex::Skin).surface(20, 6, true, |u, v| {
            let y = 1.15 + 0.17 * v;
            let r = r * (1.0 + 0.45 * smooth(1.215, 1.15, y));
            ring(u * TAU) * r * Vec3::new(1.0, 1.0, 0.96) + Vec3::new(0.0, y, -0.006 + 0.012 * v)
        }, |p, _| darken(skin, 0.10 * smooth(1.20, 1.27, p.y)));
        self.rig.sew(Part::Neck, &g, Transform::IDENTITY);
    }

    fn arms(&mut self, s: &AvatarSpec) {
        let k = if self.girl { 0.80 } else { 1.0 };
        let hand = if s.is_michael() { WHITE } else { self.skin };
        // Distancia al hombro, semigrosor, semiancho y desplazamiento hacia el cuerpo.
        let rows = [
            (0.03, 0.046, 0.048), (0.10, 0.047, 0.050), (0.165, 0.042, 0.045), (UPPER_ARM, 0.039, 0.040), (0.275, 0.040, 0.043), (0.34, 0.035, 0.037),
            (0.40, 0.0275, 0.030), (0.425, 0.0265, 0.0315), (0.450, 0.0255, 0.039), (0.478, 0.0245, 0.0425), (0.503, 0.0215, 0.0415), (0.518, 0.012, 0.030), (0.521, 0.0, 0.0),
        ];
        for i in 0..2 {
            let side = if i == 0 { 1.0f32 } else { -1.0 };
            let at = self.rig.bones.at[ARM + i];
            // Lo que tapa la manga larga no hace falta.
            let first = if self.style.long_sleeves() { 5 } else { 0 };
            let big = if self.girl { 0.90 } else { 1.0 };
            let size = |t: f32| if t > 0.44 { big } else { k + (big - k) * smooth(0.40, 0.44, t) };
            let list: Vec<(f32, Vec2)> = rows[first..].iter().map(|r| (r.0, Vec2::new(r.1, r.2) * size(r.0))).collect();
            let mut g = Geo::new();
            g.tex(if s.is_michael() { Tex::Cloth } else { Tex::Skin });
            loft(&mut g, 14, 2, &list, |_| 0.0, hand);
            let (mut fingers, mut thumb) = (Geo::new(), Geo::new());
            fingers.tex(if s.is_michael() { Tex::Cloth } else { Tex::Skin });
            thumb.tex(if s.is_michael() { Tex::Cloth } else { Tex::Skin });
            for f in 0..4 {
                let z = (f as f32 - 1.5) * 0.0205 * big;
                let len = 0.046 - 0.0055 * (f as f32 - 1.6).abs();
                let base = Vec3::new(0.0, -0.500, z);
                let bend = Vec3::new(-side, 0.0, 0.0);
                finger(&mut fingers, &[base, base + Vec3::new(0.0, -len * 0.62, z * 0.05) + bend * 0.004, base + Vec3::new(0.0, -len * 1.05, z * 0.09) + bend * 0.014], 0.0128 * big, hand);
            }
            let root = Vec3::new(-side * 0.004, -0.440, 0.022 * big);
            finger(&mut thumb, &[root, root + Vec3::new(-side * 0.004, -0.024, 0.026 * big), root + Vec3::new(-side * 0.010, -0.052, 0.034 * big)], 0.0152 * big, hand);
            if s.is_michael() {
                g.lathe(Vec3::NEG_Y * 0.432, &[(0.030, 0.0), (0.036, 0.004), (0.036, 0.012), (0.030, 0.016)], 16, WHITE);
            }
            self.rig.sew(Part::Arm(i), &g, at);
            self.rig.sew(Part::Finger(i), &fingers, at);
            self.rig.sew(Part::Thumb(i), &thumb, at);
        }
    }

    fn legs(&mut self) {
        let k = if self.girl { 0.90 } else { 1.0 };
        let shoe_top = HIP - 0.10;
        // Radio y retraso de la pantorrilla.
        let rows = [
            (0.06, 0.068), (0.18, 0.067), (0.28, 0.058), (THIGH, 0.0525), (0.39, 0.050), (0.45, 0.0525), (0.52, 0.049), (0.59, 0.040), (shoe_top - 0.02, 0.0345), (shoe_top + 0.03, 0.0345),
        ];
        let calf = |t: f32| -0.010 * (1.0 - ((t - 0.47) / 0.13).powi(2)).max(0.0);
        let sock = WHITE;
        for i in 0..2 {
            let at = self.rig.bones.at[LEG + i];
            let mut g = Geo::new();
            let bare = self.hem;
            if self.style.bottom != Bottom::Long || self.girl {
                let first = rows.iter().rposition(|r| r.0 < bare - 0.03).unwrap_or(0);
                let list: Vec<(f32, Vec2)> = rows[first..].iter().map(|r| (r.0, Vec2::splat(r.1 * k))).collect();
                loft(g.tex(Tex::Skin), 16, 2, &list, calf, self.skin);
                // Calcetín con su vuelta.
                let up = if self.style.flared() { 0.055 } else { 0.080 };
                let r = 0.0395 * k;
                g.tex(Tex::Cloth).lathe(Vec3::NEG_Y * (shoe_top + 0.045), &[(r, 0.0), (r + 0.001, 0.045), (r + 0.003, up + 0.012), (r + 0.007, up + 0.016), (r + 0.007, up + 0.032), (r - 0.004, up + 0.037)], 18, sock);
            }
            self.shoe(&mut g);
            self.rig.sew(Part::Leg(i), &g, at);
        }
    }

    /// Zapatilla de suela gruesa, o merceditas con la falda y el vestido.
    fn shoe(&self, g: &mut Geo) {
        let floor = -HIP;
        let k = if self.girl { 0.99 } else { 1.08 };
        let mary = self.style.flared();
        let c = if mary && css(self.style.shoes) == css(WHITE) { let m = if self.style.bottom == Bottom::Dress { self.style.main } else { self.style.pants }; darken(m, 0.18) } else { self.style.shoes };
        let pale = css(c) == css(WHITE);
        let sole = if pale { hex(0xdfe3ea) } else { WHITE };
        // Planta: estrecha en el talón y ancha por delante.
        let plan = move |a: f32, s: f32| {
            let (x, z) = (a.sin(), a.cos());
            Vec2::new(x.signum() * x.abs().powf(0.9) * (0.050 + 0.011 * z) * s, 0.040 + (z.signum() * z.abs().powf(0.92)) * (0.102 + (s - 1.0) * 0.05) * if s < 1.0 { s } else { 1.0 }) * k
        };
        let thick = if mary { 0.018 } else { 0.030 };
        g.tex(Tex::Plain);
        let rim = [(0.80, 0.0), (1.03, 0.0), (1.07, 0.006), (1.07, thick - 0.006), (1.02, thick), (0.80, thick)];
        for w in rim.windows(2) {
            // Tramos sueltos para que los cantos queden marcados.
            g.surface(26, 1, true, |u, v| { let (s, y) = (w[0].0 + (w[1].0 - w[0].0) * v, w[0].1 + (w[1].1 - w[0].1) * v); let p = plan(u * TAU, s); Vec3::new(p.x, floor + y, p.y) }, |_, _| sole);
        }
        g.tex(Tex::Cloth);
        // Altura del empeine: baja del tobillo a la puntera.
        let crown = move |z: f32| if mary { 0.050 - 0.010 * smooth(0.0, 0.10, z) } else { 0.086 - 0.046 * smooth(0.015, 0.115, z) };
        let upper = move |a: f32, v: f32, lift: f32| {
            let e = v * PI / 2.0;
            let p = plan(a, e.cos().powf(0.55).max(0.001) * (1.0 + lift));
            Vec3::new(p.x, floor + thick - 0.004 + e.sin().powf(0.9) * (crown(p.y / k) + lift * 0.05), p.y)
        };
        g.surface(26, 8, true, |u, v| upper(u * TAU, v, 0.0), |_, _| c);
        if mary {
            // Trabilla con su botón.
            let strap: Vec<Vec3> = (0..=8).map(|j| { let t = j as f32 / 8.0 * PI; Vec3::new(-t.cos() * 0.047 * k, floor + 0.045 + 0.037 * t.sin(), 0.030 + 0.016 * t.sin()) }).collect();
            cord(g, &strap, |_| 0.0082, c);
            g.ellipsoid_res(Vec3::new(0.043 * k, floor + 0.062, 0.040), Vec3::splat(0.008), hex(0xf2cf6b), 8, 6);
            return;
        }
        // Puntera, talonera, collar del tobillo, lengüeta y cordones.
        let toe = if pale { hex(0xeef0f4) } else { WHITE };
        g.surface(12, 5, false, |u, v| upper((u - 0.5) * 1.7, v * 0.50, 0.045), |_, _| toe);
        g.surface(10, 5, false, |u, v| upper(PI + (u - 0.5) * 1.3, v * 0.52, 0.045), |_, _| darken(c, 0.14));
        let ankle = |a: f32| Vec3::new(a.sin() * 0.045, floor + 0.108 + 0.010 * a.cos(), 0.002 + a.cos() * 0.049) * Vec3::new(k, 1.0, k);
        g.surface(20, 3, true, |u, v| { let p = ankle(u * TAU); Vec3::new(p.x * (1.12 - 0.12 * v), p.y - 0.045 * (1.0 - v), p.z * (1.12 - 0.12 * v)) }, |_, _| c);
        cord(g, &loop_of(20, ankle), |_| 0.0105, darken(c, 0.10));
        finger(g, &[Vec3::new(0.0, floor + 0.086, 0.066), Vec3::new(0.0, floor + 0.106, 0.056), Vec3::new(0.0, floor + 0.116, 0.053)].map(|p| p * Vec3::new(1.0, 1.0, k)), 0.017, darken(c, 0.06));
        let lace = if pale { hex(0xc9d0dc) } else { WHITE };
        for i in 0..3 {
            let z = (0.060 + i as f32 * 0.020) * k;
            let y = floor + thick + crown(z / k) + 0.003;
            let w = 0.026 - 0.002 * i as f32;
            cord(g, &[Vec3::new(-w, y - 0.012, z - 0.004), Vec3::new(-w * 0.5, y - 0.001, z), Vec3::new(w * 0.5, y - 0.001, z), Vec3::new(w, y - 0.012, z - 0.004)], |_| 0.0046, lace);
        }
    }
}

/// Curva cerrada de `n` tramos.
fn loop_of(n: usize, at: impl Fn(f32) -> Vec3) -> Vec<Vec3> {
    (0..=n).map(|k| at((k % n) as f32 / n as f32 * TAU)).collect()
}

/// Tubo fino de seis caras con las puntas cerradas; si acaba donde empieza, queda soldado.
pub fn cord(g: &mut Geo, pts: &[Vec3], r: impl Fn(f32) -> f32, c: Color) {
    let n = pts.len() - 1;
    let closed = pts[0].distance_squared(pts[n]) < 1e-10;
    let dir = |i: usize| {
        let (a, b) = if closed && (i == 0 || i == n) { (n - 1, 1) } else { (i.saturating_sub(1), (i + 1).min(n)) };
        (pts[b] - pts[a]).normalize_or(Vec3::Y)
    };
    let mut frames = Vec::with_capacity(n + 1);
    let mut side = dir(0).any_orthonormal_vector();
    for i in 0..=n {
        let d = dir(i);
        side = (side - d * side.dot(d)).normalize_or(d.any_orthonormal_vector());
        frames.push((side, d.cross(side)));
    }
    if closed {
        frames[n] = frames[0];
    }
    // Una fila de más en cada punta, sin radio, la cierra.
    let extra = if closed { 0 } else { 1 };
    let rows = n + extra * 2;
    g.surface(6, rows, true, |u, v| {
        let row = (v * rows as f32).round() as usize;
        let i = row.saturating_sub(extra).min(n);
        let r = if !closed && (row == 0 || row == rows) { 0.0 } else { r(i as f32 / n as f32) };
        let (s, t) = frames[i];
        let tip = if closed { Vec3::ZERO } else if row == 0 { -dir(0) * 0.001 } else if row == rows { dir(n) * 0.001 } else { Vec3::ZERO };
        pts[i] + (s * (u * TAU).cos() + t * (u * TAU).sin()) * r + tip
    }, |_, _| c);
}

/// Dedo de punta redonda por tres puntos.
fn finger(g: &mut Geo, p: &[Vec3; 3], r: f32, c: Color) {
    let at = |t: f32| p[0] * (1.0 - t) * (1.0 - t) + p[1] * 2.0 * t * (1.0 - t) + p[2] * t * t;
    let q = Quat::from_rotation_arc(Vec3::Y, (p[2] - p[0]).normalize());
    // Filas de caña, para que se doble, y tres de yema.
    let rows = [(0.0, 1.0), (0.2, 1.0), (0.4, 1.0), (0.55, 0.97), (0.7, 0.95), (0.85, 0.9), (1.0, 0.86), (1.0, 0.62), (1.0, 0.0)];
    let rise = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.58, 0.86];
    g.surface(8, rows.len() - 1, true, |u, v| {
        let k = (v * (rows.len() - 1) as f32).round() as usize;
        let a = -u * TAU;
        at(rows[k].0) + q * (Vec3::new(a.cos(), 0.0, a.sin()) * r * rows[k].1 + Vec3::Y * r * rise[k])
    }, |_, _| c);
}

/// Miembro de sección ovalada que baja desde la articulación: `(distancia, semiejes)`.
fn loft(g: &mut Geo, nu: usize, sub: usize, rows: &[(f32, Vec2)], shift: impl Fn(f32) -> f32, c: Color) {
    let n = rows.len() - 1;
    let get = |i: isize| rows[i.clamp(0, n as isize) as usize];
    g.surface(nu, n * sub, true, |u, v| {
        let x = (1.0 - v) * n as f32;
        let i = (x as usize).min(n - 1) as isize;
        let t = x - i as f32;
        let (p0, p1, p2, p3) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        let spline = |a: f32, b: f32, c: f32, d: f32| b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
        let y = p1.0 + (p2.0 - p1.0) * t;
        let r = Vec2::new(spline(p0.1.x, p1.1.x, p2.1.x, p3.1.x), spline(p0.1.y, p1.1.y, p2.1.y, p3.1.y)).max(Vec2::ZERO);
        let d = ring(u * TAU);
        Vec3::new(d.x * r.x, -y, d.z * r.y + shift(y))
    }, |_, _| c);
}

/// Cuerpo completo, de los zapatos al cuello, listo para sus huesos.
pub fn sew(s: &AvatarSpec) -> Rig {
    let mut t = Tailor::new(s);
    t.neck();
    t.arms(s);
    t.legs();
    t.pants();
    if t.style.flared() {
        t.skirt();
    }
    t.shirt(s);
    t.rig
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada prenda, en Chico y en Chica: vértices con sentido, huesos que suman uno y peso ligero.
    #[test]
    fn every_garment_is_sewn() {
        for body in 0..2 {
            for outfit in 0..OUTFITS.len() as u8 {
                for cut in 0..if body == 1 { CUT_NAMES.len() } else { BOY_CUTS } as u8 {
                    let rig = sew(&AvatarSpec { body, outfit, cut, ..default() });
                    rig.checked();
                    let n = rig.vertex_count();
                    assert!((4_000..14_000).contains(&n), "{body} {outfit} {cut}: {n} vértices");
                }
            }
        }
        sew(&AvatarSpec::michael()).checked();
    }

    /// Las camisetas de Emparejados se cosen igual y nadie lleva falda con ellas, pero no salen
    /// ni en el probador ni en la lista de los móviles.
    #[test]
    fn inner_tees_are_the_same_for_everyone_and_stay_inside() {
        for tee in 0..TEES.len() as u8 {
            for body in 0..2 {
                for cut in 0..CUT_NAMES.len() as u8 {
                    let mut s = AvatarSpec { body, cut, outfit: TEE + tee, ..default() };
                    assert!(!flared(&s) && Style::of(&s).bottom == Bottom::Shorts);
                    if cut == 0 {
                        sew(&s).checked();
                    }
                    s.sanitize();
                    assert!((s.outfit as usize) < OUTFITS.len(), "se cuela en la biblioteca");
                }
            }
        }
        assert!(Field::Outfit.count() < TEE as usize && outfit_looks().len() == OUTFITS.len());
    }

    /// El sexo cambia el cuerpo de verdad: hombros, cintura y prenda.
    #[test]
    fn boys_and_girls_have_their_own_shape() {
        let [boy, girl] = [0, 1].map(|body| Tailor::new(&AvatarSpec { body, outfit: 3, ..default() }));
        assert!(boy.rig.bones.shoulder.x > girl.rig.bones.shoulder.x + 0.03);
        let ratio = |t: &Tailor| t.shirt.section(0.90).x / t.shirt.section(1.06).x;
        assert!(ratio(&boy) > 0.84 && ratio(&girl) < 0.84, "{} {}", ratio(&boy), ratio(&girl));
        assert!(!boy.style.flared() && girl.style.flared());
        for outfit in 0..OUTFITS.len() as u8 {
            for cut in 0..CUT_NAMES.len() as u8 {
                assert!(!flared(&AvatarSpec { body: 0, outfit, cut, ..default() }), "un Chico siempre lleva pantalón");
            }
            assert!(flared(&AvatarSpec { body: 1, outfit, cut: 4, ..default() }) && !flared(&AvatarSpec { body: 1, outfit, cut: 1, ..default() }));
        }
    }

    /// La camiseta tapa el pantalón por arriba y las mangas salen del hombro sin escalón.
    #[test]
    fn layers_do_not_cross() {
        for body in 0..2 {
            let t = Tailor::new(&AvatarSpec { body, outfit: 11, cut: 1, ..default() });
            for k in 0..24 {
                let a = k as f32 / 24.0 * TAU;
                let h = t.low + 0.01;
                assert!(t.shirt.d(t.on_pants(h, a, 0.0)) < 0.004, "{body}: el pantalón asoma en {a}");
                let p = t.on_sleeve(0, 0.06, a, 0.0);
                assert!(t.shirt.d(p) < 0.002, "{body}: la manga flota en {a}");
            }
        }
    }
}
