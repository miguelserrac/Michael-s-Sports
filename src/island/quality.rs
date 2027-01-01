//! Calidad de los gráficos: `music::Settings::quality` es lo que se ha elegido, y
//! `pulse::Picture`, lo que toca ahora mismo. Cambiar el ajuste basta; `pulse`, `apply` y
//! `sky::weather` hacen el resto.

use bevy::light::{DirectionalLightShadowMap, ShadowFilteringMethod};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::pulse::Picture;

/// Lo que se elige en Opciones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    /// La que mueva con soltura esta máquina: la busca `pulse`.
    #[default]
    Auto,
    Low,
    Medium,
    High,
}

impl Choice {
    pub const ALL: [Choice; 4] = [Choice::Auto, Choice::Low, Choice::Medium, Choice::High];

    pub fn label(self) -> &'static str {
        ["Automática", "Baja", "Media", "Alta"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    /// Portátiles modestos: sin suavizado de bordes, sombras cercanas y media vegetación.
    Low,
    /// La pensada para una gráfica integrada moderna a 1080p.
    #[default]
    Medium,
    /// Para una tarjeta dedicada.
    High,
}

impl Quality {
    #[cfg(test)]
    pub const ALL: [Quality; 3] = [Quality::Low, Quality::Medium, Quality::High];

    pub fn label(self) -> &'static str {
        ["Baja", "Media", "Alta"][self as usize]
    }

    /// Puntos del 3D que se dibujan como mucho, por grande que sea la tele.
    pub fn pixels(self) -> f32 {
        [1600.0 * 900.0, 1920.0 * 1080.0, 2560.0 * 1440.0][self as usize]
    }

    /// Lado del mapa de sombras. Cada vista de la pantalla dividida tiene los suyos y ocupa menos
    /// puntos: con la mitad de lado se ven igual.
    fn shadow_map(self, views: usize) -> usize {
        if crowded(views) {
            return [512, 1024, 1024][self as usize];
        }
        [1024, 2048, 4096][self as usize] / if views > 1 && self != Quality::Low { 2 } else { 1 }
    }

    /// Tramos de sombra de cada vista: en cada uno se vuelve a dibujar todo lo que la da.
    pub fn cascades(self, views: usize) -> usize {
        if crowded(views) {
            return [1, 1, 2][self as usize];
        }
        [2, 3, 4][self as usize] - usize::from(views > 1)
    }

    /// Hasta dónde llegan las sombras.
    pub fn shade(self, views: usize) -> f32 {
        [0.55, 1.0, 1.5][self as usize] * if crowded(views) { 0.45 } else if views > 1 { 0.7 } else { 1.0 }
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

    /// Hasta dónde llega el detalle fino de las texturas, para el sombreador: 0 acorta.
    pub fn detail(self) -> f32 {
        if self == Quality::Low { 0.0 } else { 1.0 }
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

/// ¿Son tantas las vistas que hay que dibujar cada una con menos? Con más de cuatro, todo lo que se
/// repite por vista (sombras, mallas, hierba) se dobla, y cada una mide muy poco.
pub fn crowded(views: usize) -> bool {
    #[cfg(test)]
    if PROBE.load(std::sync::atomic::Ordering::Relaxed) & 8 != 0 { return false }
    views > 4
}

/// Para medir lo que pesa cada cosa: 1 quita el suavizado de bordes, 2, el de las sombras, 4 deja
/// el orden de pintado de Bevy y 8 dibuja cada vista como si fueran cuatro.
#[cfg(test)]
pub static PROBE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Planta prescindible: se ve solo si `Quality::plants` llega a su número, de 0 a 1.
#[derive(Component)]
pub struct Extra(pub f32);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, apply);
}

/// También alcanza a las cámaras y plantas que aparezcan después.
fn apply(picture: Res<Picture>, mut last: Local<Option<(Quality, bool)>>, mut map: ResMut<DirectionalLightShadowMap>, mut commands: Commands, mut cameras: Query<(Entity, &Camera, &mut Msaa, Option<&ShadowFilteringMethod>), With<Camera3d>>, mut extras: Query<(&Extra, &mut Visibility)>, fresh: Query<(), Added<Extra>>) {
    let q = picture.quality;
    for (e, _, mut m, soft) in cameras.iter_mut().filter(|c| c.1.order >= 0) {
        m.set_if_neq(q.msaa());
        if soft != Some(&q.soften()) {
            commands.entity(e).insert(q.soften());
        }
    }
    let side = q.shadow_map(picture.views);
    if map.size != side {
        map.size = side;
    }
    let few = crowded(picture.views);
    if *last == Some((q, few)) && fresh.is_empty() {
        return;
    }
    *last = Some((q, few));
    let plants = q.plants() * if few { 0.4 } else { 1.0 };
    for (e, mut v) in &mut extras {
        v.set_if_neq(if e.0 <= plants { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_is_saved_and_old_files_still_work() {
        use crate::music::Settings;
        assert_eq!(Settings::parse(r#"{"music_volume":0.5}"#).unwrap().quality, Choice::Auto, "un archivo antiguo no trae calidad");
        for (text, want) in [("Low", Choice::Low), ("Medium", Choice::Medium), ("High", Choice::High)] {
            let old = Settings::parse(&format!(r#"{{"quality":"{text}"}}"#)).unwrap();
            assert_eq!((old.quality, old.rungs), (want, None), "lo elegido antes se respeta");
        }
        let s = Settings { quality: Choice::High, rungs: Some([5, 3]), ..default() };
        assert_eq!(Settings::parse(&serde_json::to_string(&s).unwrap()).unwrap(), s);
    }

    /// Con cuatro vistas, las sombras cuestan menos que con una, no cuatro veces más.
    #[test]
    fn split_views_do_not_multiply_the_shadows() {
        for q in Quality::ALL {
            let texels = |n: usize| n * q.cascades(n) * q.shadow_map(n).pow(2);
            assert!(texels(4) <= texels(1) * 2 && q.cascades(4) > 0, "{q:?}: {} y {}", texels(1), texels(4));
            assert!(texels(8) <= texels(4) && q.cascades(8) > 0, "{q:?}: {} y {}", texels(4), texels(8));
        }
    }
}
