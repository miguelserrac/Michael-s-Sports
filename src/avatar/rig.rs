//! Esqueleto de los avatares: qué huesos hay, dónde están en reposo y cuánto tira cada uno de
//! cada punto del cuerpo. Con esto, piel y ropa son una sola malla que se dobla sin cortes.

use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;

use super::build::{HIP, NECK, THIGH, UPPER_ARM};
use crate::geo::Geo;

pub const BONES: usize = 33;
pub const BODY: usize = 0;
pub const TORSO: usize = 1;
pub const NECK_BONE: usize = 2;
/// Los huesos por parejas van primero el de la derecha de la pantalla (`+X`). Los «medios»
/// giran la mitad que su articulación: gracias a ellos un codo o una axila no se aplastan.
pub const ARM: usize = 3;
pub const HALF_ARM: usize = 5;
pub const ELBOW: usize = 7;
pub const HALF_ELBOW: usize = 9;
pub const LEG: usize = 11;
pub const HALF_LEG: usize = 13;
pub const KNEE: usize = 15;
pub const HALF_KNEE: usize = 17;
/// Vuelo de la falda: dos paños delante y dos detrás.
pub const SKIRT: usize = 19;
/// Muñeca, nudillos, falanges, pulgar y tobillo.
pub const WRIST: usize = 23;
pub const KNUCKLE: usize = 25;
pub const TIP: usize = 27;
pub const THUMB: usize = 29;
pub const FOOT: usize = 31;

/// De qué hueso cuelga cada uno; siempre de uno anterior.
pub const PARENT: [usize; BONES] = [0, 0, 1, 1, 1, 1, 1, 3, 4, 3, 4, 0, 0, 0, 0, 11, 12, 11, 12, 0, 0, 0, 0, 7, 8, 23, 24, 25, 26, 23, 24, 15, 16];

/// Apertura de brazos y piernas en el patrón con el que se cose la ropa.
pub const ARM_REST: f32 = 0.80;
pub const LEG_REST: f32 = 0.10;
/// Del hombro a la muñeca y a los nudillos, y de la cadera al tobillo.
pub const WRIST_AT: f32 = 0.425;
pub const KNUCKLE_AT: f32 = 0.500;
pub const ANKLE_AT: f32 = HIP - 0.095;

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Cuánto tira cada hueso de un punto.
type Pull = [(usize, f32); 4];

/// Zona del cuerpo a la que pertenece una pieza.
#[derive(Clone, Copy)]
pub enum Part {
    Trunk,
    Pelvis,
    Arm(usize),
    Leg(usize),
    Skirt,
    Neck,
    /// Los cuatro dedos y el pulgar de una mano.
    Finger(usize),
    Thumb(usize),
}

/// Medidas del esqueleto, que dependen del sexo.
#[derive(Clone, Copy)]
pub struct Bones {
    pub shoulder: Vec3,
    pub hip: Vec3,
    /// Cada hueso en el patrón, respecto a los pies.
    pub at: [Transform; BONES],
}

impl Bones {
    pub fn new(girl: bool) -> Self {
        let shoulder = if girl { Vec3::new(0.143, 1.112, 0.0) } else { Vec3::new(0.176, 1.112, 0.0) };
        let hip = Vec3::new(if girl { 0.082 } else { 0.085 }, HIP, 0.0);
        let mut b = Self { shoulder, hip, at: [Transform::IDENTITY; BONES] };
        for i in 1..BONES {
            b.at[i] = b.at[PARENT[i]] * b.local(i);
        }
        b
    }

    /// Colocación de un hueso respecto al que lo sostiene, en el patrón.
    pub fn local(&self, i: usize) -> Transform {
        let side = |i: usize| if i % 2 == 1 { 1.0 } else { -1.0 };
        let flip = |v: Vec3| v * Vec3::new(side(i), 1.0, 1.0);
        match i {
            BODY => Transform::IDENTITY,
            TORSO => Transform::from_xyz(0.0, HIP, 0.0),
            NECK_BONE => Transform::from_xyz(0.0, NECK, 0.0),
            ARM..ELBOW => Transform::from_translation(flip(self.shoulder - Vec3::Y * HIP)).with_rotation(Quat::from_rotation_z(side(i) * ARM_REST)),
            ELBOW..LEG => Transform::from_xyz(0.0, -UPPER_ARM, 0.0),
            LEG..KNEE => Transform::from_translation(flip(self.hip)).with_rotation(Quat::from_rotation_z(side(i) * LEG_REST)),
            KNEE..SKIRT => Transform::from_xyz(0.0, -THIGH, 0.0),
            SKIRT..WRIST => Transform::from_translation(flip(self.hip)),
            WRIST..KNUCKLE => Transform::from_xyz(0.0, UPPER_ARM - WRIST_AT, 0.0),
            KNUCKLE..TIP => Transform::from_xyz(0.0, WRIST_AT - KNUCKLE_AT, 0.0),
            TIP..THUMB => Transform::from_xyz(0.0, -0.026, 0.0),
            THUMB..FOOT => Transform::from_translation(flip(Vec3::new(-0.004, -0.015, 0.018))),
            _ => Transform::from_xyz(0.0, THIGH - ANKLE_AT, 0.0),
        }
    }

    /// Distancia recorrida a lo largo de un miembro y separación de su eje.
    fn along(&self, bone: usize, p: Vec3) -> (f32, f32) {
        let q = self.at[bone].compute_affine().inverse().transform_point3(p);
        (-q.y, q.xz().length())
    }

    pub fn pull(&self, part: Part, p: Vec3) -> Pull {
        let none = (0, 0.0);
        // De un hueso a otro pasando por el del medio.
        let chain = |a: usize, half: usize, b: usize, s: f32| -> Pull {
            if s < 0.5 { [(a, 1.0 - 2.0 * s), (half, 2.0 * s), none, none] } else { [(half, 2.0 - 2.0 * s), (b, 2.0 * s - 1.0), none, none] }
        };
        let waist = |y: f32| {
            let w = smooth(0.78, 0.92, y);
            [(BODY, 1.0 - w), (TORSO, w), none, none]
        };
        let leg = |i: usize| {
            let (t, _) = self.along(LEG + i, p);
            if t > 0.60 {
                let s = smooth(ANKLE_AT - 0.035, ANKLE_AT + 0.012, t);
                [(KNEE + i, 1.0 - s), (FOOT + i, s), none, none]
            } else if t > THIGH - 0.09 {
                chain(LEG + i, HALF_KNEE + i, KNEE + i, smooth(THIGH - 0.05, THIGH + 0.05, t))
            } else {
                let s = smooth(-0.05, 0.09, t);
                if s > 0.0 { chain(BODY, HALF_LEG + i, LEG + i, s) } else { waist(p.y) }
            }
        };
        match part {
            Part::Neck => {
                let w = smooth(1.19, 1.28, p.y);
                [(TORSO, 1.0 - w), (NECK_BONE, w), none, none]
            }
            Part::Trunk | Part::Arm(_) => {
                let i = if let Part::Arm(i) = part { i } else { usize::from(p.x < 0.0) };
                let (t, off) = self.along(ARM + i, p);
                if matches!(part, Part::Arm(_)) && t > 0.40 {
                    let s = smooth(WRIST_AT - 0.022, WRIST_AT + 0.014, t);
                    return [(ELBOW + i, 1.0 - s), (WRIST + i, s), none, none];
                }
                if matches!(part, Part::Arm(_)) && t > 0.13 {
                    return chain(ARM + i, HALF_ELBOW + i, ELBOW + i, smooth(UPPER_ARM - 0.05, UPPER_ARM + 0.05, t));
                }
                let s = smooth(-0.055, 0.075, t) * (1.0 - smooth(0.075, 0.13, off));
                if s > 0.0 { chain(TORSO, HALF_ARM + i, ARM + i, s) } else { waist(p.y) }
            }
            Part::Leg(i) => leg(i),
            Part::Finger(i) => {
                let (t, _) = self.along(ARM + i, p);
                let (a, b) = (smooth(KNUCKLE_AT - 0.008, KNUCKLE_AT + 0.010, t), smooth(KNUCKLE_AT + 0.018, KNUCKLE_AT + 0.034, t));
                [(WRIST + i, 1.0 - a), (KNUCKLE + i, a * (1.0 - b)), (TIP + i, a * b), none]
            }
            Part::Thumb(i) => {
                let (t, _) = self.along(THUMB + i, p);
                let s = smooth(-0.006, 0.020, t);
                [(WRIST + i, 1.0 - s), (THUMB + i, s), none, none]
            }
            Part::Pelvis => {
                // En la entrepierna tiran las dos piernas por igual.
                let c = smooth(-0.035, 0.035, p.x);
                if c > 0.0 && c < 1.0 {
                    let (a, b) = (leg(0), leg(1));
                    let mut all: Vec<(usize, f32)> = vec![];
                    for (j, w) in a.map(|(j, w)| (j, w * c)).into_iter().chain(b.map(|(j, w)| (j, w * (1.0 - c)))) {
                        match all.iter_mut().find(|x| x.0 == j) {
                            Some(x) => x.1 += w,
                            None => all.push((j, w)),
                        }
                    }
                    strongest(all)
                } else {
                    leg(usize::from(c == 0.0))
                }
            }
            Part::Skirt => {
                let s = 1.0 - smooth(HIP - 0.10, HIP + 0.09, p.y);
                let (right, front) = (smooth(-0.08, 0.08, p.x), smooth(-0.11, 0.11, p.z));
                let w = smooth(0.78, 0.92, p.y) * (1.0 - s);
                let mut all = vec![(BODY, 1.0 - s - w), (TORSO, w)];
                for (k, share) in [right * front, (1.0 - right) * front, right * (1.0 - front), (1.0 - right) * (1.0 - front)].into_iter().enumerate() {
                    all.push((SKIRT + k, s * share));
                }
                strongest(all)
            }
        }
    }
}

/// Los cuatro huesos que más tiran, repartiéndose el total.
fn strongest(mut all: Vec<(usize, f32)>) -> Pull {
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all.resize(4, (0, 0.0));
    let sum: f32 = all.iter().map(|w| w.1).sum();
    [0, 1, 2, 3].map(|i| (all[i].0, all[i].1 / sum))
}

/// Malla que se va cosiendo a los huesos pieza a pieza.
pub struct Rig {
    pub bones: Bones,
    geo: Geo,
    pulls: Vec<Pull>,
}

impl Rig {
    pub fn new(bones: Bones) -> Self {
        Self { bones, geo: Geo::new(), pulls: vec![] }
    }

    pub fn sew(&mut self, part: Part, g: &Geo, at: Transform) {
        self.geo.append(g, at);
        let from = self.pulls.len();
        for p in &self.geo.points()[from..] {
            self.pulls.push(self.bones.pull(part, *p));
        }
    }

    #[cfg(test)]
    pub fn vertex_count(&self) -> usize {
        self.pulls.len()
    }

    #[cfg(test)]
    pub fn checked(&self) {
        for (p, pull) in self.geo.points().iter().zip(&self.pulls) {
            assert!(p.is_finite());
            let sum: f32 = pull.iter().map(|w| w.1).sum();
            assert!((sum - 1.0).abs() < 1e-3 && pull.iter().all(|w| w.1 >= -1e-5 && w.0 < BONES), "{p}: {pull:?}");
        }
    }

    pub fn build(self) -> Mesh {
        let bones = self.pulls.iter().map(|p| p.map(|(b, _)| b as u16)).collect();
        let weights: Vec<[f32; 4]> = self.pulls.iter().map(|p| p.map(|(_, w)| w.max(0.0))).collect();
        self.geo
            .build()
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(bones))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights)
    }
}
