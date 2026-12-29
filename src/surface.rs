//! Material común del juego: PBR mate con las texturas por capas de `textures`.

use bevy::asset::uuid_handle;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Face, ShaderType};
use bevy::shader::ShaderRef;

use crate::textures::Tex;

const SHADER: Handle<Shader> = uuid_handle!("8f0c2f61-52b7-4a0e-9d0e-6b1f6a7c2d11");

pub type Surface = ExtendedMaterial<StandardMaterial, SurfaceExt>;

/// Capas que caben en el sombreador: el mismo número que en `surface.wgsl`.
const SLOTS: usize = 32;
const _: () = assert!(Tex::LAYERS.len() <= SLOTS);

/// Qué dibuja el sombreador.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// Objetos: cada vértice dice su textura.
    Prop,
    /// Terreno: mezcla hierba, arena y roca según pesos e inclinación.
    Terrain,
    /// Mar con olas y espuma. El rojo del vértice es la profundidad.
    Water,
    Waterfall,
    /// Río de lava en movimiento.
    Lava,
}

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct Params {
    kind: Vec4,
    finish: [Vec4; SLOTS],
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct SurfaceExt {
    #[uniform(100)]
    params: Params,
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    atlas: Handle<Image>,
}

impl MaterialExtension for SurfaceExt {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// Crea superficies que comparten la misma textura por capas.
pub struct Maker(pub Handle<Image>);

impl Maker {
    pub fn surface(&self, kind: Kind, base: StandardMaterial) -> Surface {
        let mut finish = [Vec4::ZERO; SLOTS];
        for (slot, t) in finish.iter_mut().zip(Tex::LAYERS) {
            let f = t.finish();
            *slot = Vec4::new(f.roughness, f.reflectance, f.bump, f.glow);
        }
        let params = Params { kind: Vec4::new(kind as u8 as f32, 0.0, 0.0, 0.0), finish };
        Surface { base, extension: SurfaceExt { params, atlas: self.0.clone() } }
    }

    /// Superficie mate corriente; `mirrored` es para geometría volteada en Y.
    pub fn prop(&self, mirrored: bool, texture: Option<Handle<Image>>) -> Surface {
        self.surface(Kind::Prop, StandardMaterial {
            perceptual_roughness: 0.86,
            cull_mode: Some(if mirrored { Face::Front } else { Face::Back }),
            base_color_texture: texture,
            ..default()
        })
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Surface>::default());
    let shader = Shader::from_wgsl(include_str!("shaders/surface.wgsl"), "surface.wgsl");
    app.world_mut()
        .resource_mut::<Assets<Shader>>()
        .insert(&SHADER, shader)
        .expect("identificador de sombreador fijo");
}
