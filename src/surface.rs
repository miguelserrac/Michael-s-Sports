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
const SLOTS: usize = 48;
const _: () = assert!(Tex::LAYERS.len() <= SLOTS);

/// Qué dibuja el sombreador.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// Objetos: cada vértice dice su textura.
    Prop,
    /// El suelo de Isla Brisa: hierba, arena, roca, siega y caminos salen de sus dos mapas.
    Terrain,
    /// Mar con olas, espuma y el reflejo del cielo. La profundidad sale del mapa de alturas; en
    /// las maquetas de las tarjetas, del rojo del vértice.
    Water,
    /// Agua que corre: `uv` son metros a lo ancho y a lo largo; rojo, lo que cae; verde, lo cerca
    /// del borde; azul, lo que ya es mar.
    River,
    /// Lava en movimiento.
    Lava,
    /// La cúpula del cielo, con nubes, sol y estrellas.
    Sky,
    /// Como los objetos, pero recorta los huecos de `Tex::Net`.
    Net,
}

/// Lo que cambia con la hora del día y con el sitio donde está puesta la isla.
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub struct Air {
    /// Origen de la isla visto desde la sede: x, z, coseno y seno del giro.
    pub frame: Vec4,
    /// Altura de la sede, noche de 0 a 1, nubes de 0 a 1 y distancia a la que se pierde el oleaje.
    pub place: Vec4,
    /// Colores del cielo (lineales): lo alto, el horizonte, el resplandor junto al sol y las nubes.
    pub zenith: Vec4,
    pub haze: Vec4,
    pub glow: Vec4,
    pub cloud: Vec4,
}

impl Default for Air {
    fn default() -> Self {
        Self {
            frame: Vec4::new(0.0, 0.0, 1.0, 0.0),
            place: Vec4::new(0.0, 0.0, 0.4, 260.0),
            zenith: Vec4::new(0.12, 0.42, 1.0, 0.0),
            haze: Vec4::new(0.65, 0.95, 1.2, 0.0),
            glow: Vec4::ONE,
            cloud: Vec4::ONE,
        }
    }
}

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct Params {
    kind: Vec4,
    air: Air,
    finish: [Vec4; SLOTS],
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct SurfaceExt {
    #[uniform(100)]
    params: Params,
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    atlas: Handle<Image>,
    /// Isla: altura, normal (x, z) y ceniza; y arena, siega, camino y sombra.
    #[texture(103, visibility(vertex, fragment))]
    #[sampler(104, visibility(vertex, fragment))]
    relief: Handle<Image>,
    #[texture(105)]
    #[sampler(106)]
    soil: Handle<Image>,
}

impl SurfaceExt {
    pub fn air(&self) -> &Air {
        &self.params.air
    }

    pub fn set_air(&mut self, air: Air) {
        self.params.air = air;
    }
}

impl MaterialExtension for SurfaceExt {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// Crea superficies que comparten la misma textura por capas y los mismos mapas de la isla.
pub struct Maker {
    pub atlas: Handle<Image>,
    pub relief: Handle<Image>,
    pub soil: Handle<Image>,
}

impl Maker {
    pub fn surface(&self, kind: Kind, base: StandardMaterial) -> Surface {
        let mut finish = [Vec4::ZERO; SLOTS];
        for (slot, t) in finish.iter_mut().zip(Tex::LAYERS) {
            let f = t.finish();
            *slot = Vec4::new(f.roughness, f.reflectance, f.bump, f.glow);
        }
        let params = Params { kind: Vec4::new(kind as u8 as f32, 0.0, 0.0, 0.0), air: Air::default(), finish };
        Surface { base, extension: SurfaceExt { params, atlas: self.atlas.clone(), relief: self.relief.clone(), soil: self.soil.clone() } }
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
