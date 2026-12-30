//! Avatares propios del juego: datos (`spec`), montaje (`build`), cuerpo y ropa (`body`),
//! peinados (`hair`), huesos (`rig`) y cara pintada (`face`).
//!
//! La animación tiene cinco capas: posturas y su cinemática (`pose`), posturas de base (`stances`),
//! golpes (`moves`), zancadas (`gait`) y lo que lo junta todo y usa el resto del juego (`anim`).

pub mod anim;
mod body;
pub mod dog;
pub mod build;
pub mod face;
mod gait;
mod hair;
mod moves;
pub mod pose;
pub mod rig;
#[cfg(test)]
pub mod sheet;
pub mod spec;
pub mod stances;

pub use anim::{Action, Anim, AvatarAnim, AvatarParts, Limb, Target};
pub use face::Expr;
pub use rig::TORSO;
pub use spec::{AvatarLibrary, AvatarSpec, Field};

use bevy::prelude::*;

pub struct AvatarPlugin;

/// Los avatares ya están en su postura de este fotograma.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Animated;

impl Plugin for AvatarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, ((anim::animate_avatars, face::wear).chain(), dog::animate).in_set(Animated).before(TransformSystems::Propagate));
        #[cfg(test)]
        app.add_systems(PostUpdate, dog::hold_still.after(dog::animate).before(TransformSystems::Propagate));
    }
}
