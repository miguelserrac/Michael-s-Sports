//! Material común del juego: PBR mate con las texturas por capas de `textures`.

use bevy::asset::uuid_handle;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::core_pipeline::core_3d::Opaque3d;
use bevy::platform::collections::HashMap;
use bevy::render::batching::sort_binned_render_phase;
use bevy::render::render_phase::ViewBinnedRenderPhases;
use bevy::render::render_resource::{AsBindGroup, CachedRenderPipelineId, Face, PipelineCache, PipelineDescriptor, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::shader::{ShaderDefVal, ShaderRef};

use crate::textures::Tex;

const SHADER: Handle<Shader> = uuid_handle!("8f0c2f61-52b7-4a0e-9d0e-6b1f6a7c2d11");

pub type Surface = ExtendedMaterial<StandardMaterial, SurfaceExt>;

/// Capas que caben en el sombreador: el mismo número que en `surface.wgsl`.
const SLOTS: usize = 48;
const _: () = assert!(Tex::LAYERS.len() <= SLOTS);

/// Qué dibuja el sombreador.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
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
    /// Hojas: como los objetos, con las capas recortadas (`Tex::Sprig` y las que la siguen), la luz
    /// que las atraviesa y las dos caras con la misma normal.
    Leaf,
    /// Solo da sombra: en la imagen no pinta nada. Para que algo con mucho detalle, y
    /// `NotShadowCaster`, proyecte la de una malla sencilla.
    Shade,
}

impl Kind {
    /// Trozos del sombreador que compila: cada tipo, solo lo suyo.
    fn parts(self) -> &'static [&'static str] {
        match self {
            Kind::Prop => &["PROP"],
            Kind::Terrain => &["TERRAIN"],
            Kind::Water => &["WET", "SEA"],
            Kind::River => &["WET", "RIVER"],
            Kind::Lava => &["MOLTEN"],
            Kind::Sky => &["SKY"],
            Kind::Net => &["PROP", "NETTING"],
            Kind::Leaf => &["PROP", "FOLIAGE"],
            Kind::Shade => &["SHADE"],
        }
    }
}

impl From<&SurfaceExt> for Kind {
    fn from(s: &SurfaceExt) -> Self {
        s.kind
    }
}

/// Lo que cambia con la hora del día y con el sitio donde está puesta la isla.
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub struct Air {
    /// Origen de la isla visto desde la sede: x, z, coseno y seno del giro.
    pub frame: Vec4,
    /// Altura de la sede, noche de 0 a 1, nubes de 0 a 1 y distancia a la que se pierde el oleaje.
    pub place: Vec4,
    /// Colores del cielo (lineales): lo alto, el horizonte, el resplandor junto al sol y las nubes.
    /// En el alfa de lo alto, el detalle: 0 en calidad baja, 1 en las demás.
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
            zenith: Vec4::new(0.12, 0.42, 1.0, 1.0),
            haze: Vec4::new(0.65, 0.95, 1.2, 0.0),
            glow: Vec4::ONE,
            cloud: Vec4::ONE,
        }
    }
}

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct Params {
    air: Air,
    finish: [Vec4; SLOTS],
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(Kind)]
pub struct SurfaceExt {
    kind: Kind,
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

    fn specialize(_: &MaterialExtensionPipeline, pipeline: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        let parts = || key.bind_group_data.parts().iter().map(|p| (*p).into());
        pipeline.vertex.shader_defs.extend(parts());
        if let Some(f) = &mut pipeline.fragment {
            f.shader_defs.extend(parts());
        }
        Ok(())
    }
}

/// Pinta primero los objetos y después el suelo, el mar y el cielo, que son lo más caro por píxel:
/// así no se calcula lo que luego queda tapado. Bevy agrupa lo opaco sin mirar qué hay delante.
fn in_order(cache: Res<PipelineCache>, mut phases: ResMut<ViewBinnedRenderPhases<Opaque3d>>, mut known: Local<HashMap<CachedRenderPipelineId, usize>>) {
    let mut rank = |id: CachedRenderPipelineId| {
        if let Some(r) = known.get(&id) { return *r }
        // Una recién pedida aún no está en la lista: ya se sabrá en el fotograma siguiente.
        let Some(PipelineDescriptor::RenderPipelineDescriptor(d)) = cache.pipelines().nth(id.id()).map(|p| &p.descriptor) else { return 0 };
        let last = ["TERRAIN", "RIVER", "SEA", "SKY"].map(ShaderDefVal::from);
        let r = d.fragment.as_ref().and_then(|f| last.iter().rposition(|p| f.shader_defs.contains(p))).map_or(0, |k| k + 1);
        known.insert(id, r);
        r
    };
    #[cfg(test)]
    if crate::island::quality::PROBE.load(std::sync::atomic::Ordering::Relaxed) & 4 != 0 { return }
    for phase in phases.values_mut() {
        phase.multidrawable_meshes.sort_by_cached_key(|k, _| rank(k.pipeline));
        phase.batchable_meshes.sort_by_cached_key(|k, _| rank(k.0.pipeline));
        phase.unbatchable_meshes.sort_by_cached_key(|k, _| rank(k.0.pipeline));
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
        let params = Params { air: Air::default(), finish };
        Surface { base, extension: SurfaceExt { kind, params, atlas: self.atlas.clone(), relief: self.relief.clone(), soil: self.soil.clone() } }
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
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        // Bevy ordena por número de receta para agrupar; esto va después y no deshace los grupos.
        render.add_systems(Render, in_order.in_set(RenderSystems::PhaseSort).after(sort_binned_render_phase::<Opaque3d>));
    }
    let shader = Shader::from_wgsl(include_str!("shaders/surface.wgsl"), "surface.wgsl");
    // Para afinarlo sin volver a compilar: `SOMBREADOR=/ruta/surface.wgsl`.
    #[cfg(test)]
    let shader = std::env::var("SOMBREADOR").ok().and_then(|p| std::fs::read_to_string(p).ok()).map_or(shader, |s| Shader::from_wgsl(s, "surface.wgsl"));
    app.world_mut()
        .resource_mut::<Assets<Shader>>()
        .insert(&SHADER, shader)
        .expect("identificador de sombreador fijo");
}
