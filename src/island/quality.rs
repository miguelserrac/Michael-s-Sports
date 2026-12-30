//! Calidad de los gráficos: `music::Settings::quality`, que se guarda con los demás ajustes.
//! Cambiar el ajuste basta; `apply` y `sky::weather` hacen el resto.

use bevy::light::{DirectionalLightShadowMap, ShadowFilteringMethod};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::music::Settings;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    /// Portátiles modestos: sin suavizado de bordes, sombras cercanas y media vegetación.
    Low,
    /// La de siempre: 60 imágenes por segundo a 1080p en una gráfica integrada moderna.
    #[default]
    Medium,
    /// Para una tarjeta dedicada.
    High,
}

impl Quality {
    pub const ALL: [Quality; 3] = [Quality::Low, Quality::Medium, Quality::High];

    pub fn label(self) -> &'static str {
        ["Baja", "Media", "Alta"][self as usize]
    }

    /// La siguiente, y de la última a la primera.
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % 3]
    }

    /// Lado del mapa de sombras.
    fn shadow_map(self) -> usize {
        [1024, 2048, 4096][self as usize]
    }

    pub fn cascades(self) -> usize {
        [2, 3, 4][self as usize]
    }

    /// Hasta dónde llegan las sombras.
    pub fn shade(self) -> f32 {
        [0.55, 1.0, 1.5][self as usize]
    }

    /// Hasta dónde se ve antes de que la bruma lo tape.
    pub fn sight(self) -> f32 {
        [0.62, 1.0, 1.25][self as usize]
    }

    /// Parte de la vegetación menuda que se planta.
    pub fn plants(self) -> f32 {
        [0.35, 0.75, 1.0][self as usize]
    }

    /// Parte del público que cabe en las gradas.
    pub fn crowd(self) -> f32 {
        [0.4, 0.8, 1.0][self as usize]
    }

    fn msaa(self) -> Msaa {
        #[cfg(test)]
        if PROBE.load(std::sync::atomic::Ordering::Relaxed) & 1 != 0 { return Msaa::Off }
        if self == Quality::Low { Msaa::Off } else { Msaa::Sample4 }
    }

    /// Borde de las sombras: difuminado, o de una sola lectura.
    fn soften(self) -> ShadowFilteringMethod {
        #[cfg(test)]
        if PROBE.load(std::sync::atomic::Ordering::Relaxed) & 2 != 0 { return ShadowFilteringMethod::Hardware2x2 }
        if self == Quality::Low { ShadowFilteringMethod::Hardware2x2 } else { ShadowFilteringMethod::Gaussian }
    }
}

/// Para medir lo que pesa cada cosa: 1 quita el suavizado de bordes y 2, el de las sombras.
#[cfg(test)]
pub static PROBE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Planta prescindible: se ve solo si `Quality::plants` llega a su número, de 0 a 1.
#[derive(Component)]
pub struct Extra(pub f32);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, apply);
}

/// También alcanza a las cámaras y plantas que aparezcan después.
fn apply(settings: Res<Settings>, mut last: Local<Option<Quality>>, mut map: ResMut<DirectionalLightShadowMap>, mut commands: Commands, mut cameras: Query<(Entity, &Camera, &mut Msaa, Option<&ShadowFilteringMethod>), With<Camera3d>>, mut extras: Query<(&Extra, &mut Visibility)>, fresh: Query<(), Added<Extra>>) {
    let q = settings.quality;
    for (e, _, mut m, soft) in cameras.iter_mut().filter(|c| c.1.order >= 0) {
        m.set_if_neq(q.msaa());
        if soft != Some(&q.soften()) {
            commands.entity(e).insert(q.soften());
        }
    }
    if *last == Some(q) && fresh.is_empty() {
        return;
    }
    *last = Some(q);
    if map.size != q.shadow_map() {
        map.size = q.shadow_map();
    }
    for (e, mut v) in &mut extras {
        v.set_if_neq(if e.0 <= q.plants() { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_goes_round_and_is_saved_with_the_settings() {
        assert_eq!(Quality::default().next().next().next(), Quality::default());
        let old = Settings::parse(r#"{"music_volume":0.5}"#).unwrap();
        assert_eq!(old.quality, Quality::Medium, "un archivo antiguo no trae calidad");
        let s = Settings { quality: Quality::High, ..default() };
        assert_eq!(Settings::parse(&serde_json::to_string(&s).unwrap()).unwrap().quality, Quality::High);
    }
}
