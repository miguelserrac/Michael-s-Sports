//! Recursos compartidos (materiales, fuentes, imágenes) y `Kit`, el parámetro de
//! sistema con el que cualquier módulo crea objetos 3D.

use std::collections::HashMap;

use bevy::asset::{AssetId, RenderAssetUsages, uuid_handle};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::avatar::{self, AvatarSpec};
use crate::geo::Geo;
use crate::surface::{Kind, Maker, Surface};
use crate::textures;

/// Peso de títulos y números. El de los textos, `Medium`, es la fuente por defecto de la app.
pub const BOLD: Handle<Font> = uuid_handle!("5d2f8f0a-7c1e-4b57-9a55-3c1f8e1a7b01");

/// Outfit, geométrica y limpia. El PC y los móviles usan exactamente estos dos archivos.
pub const FONT_MEDIUM_BYTES: &[u8] = include_bytes!("../assets/fonts/Outfit-Medium.ttf");
pub const FONT_BOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/Outfit-ExtraBold.ttf");

#[derive(Resource)]
pub struct Mats {
    /// Superficie mate con textura y color por vértice: el material de casi todo.
    pub toy: Handle<Surface>,
    /// Igual que `toy`, para reflejos (geometría volteada en Y).
    pub mirror: Handle<Surface>,
    pub terrain: Handle<Surface>,
    pub sea: Handle<Surface>,
    /// Agua que corre: el río y la cascada.
    pub river: Handle<Surface>,
    pub lava: Handle<Surface>,
    pub sky: Handle<Surface>,
    /// Redes de portería, tenis o canasta: `Tex::Net`, por las dos caras y con los huecos abiertos.
    pub net: Handle<Surface>,
    /// Esmalte satinado para bolas, peanas y relojes.
    pub satin: Handle<StandardMaterial>,
    /// Sin iluminación, para fondos, brillos y confeti.
    pub glow: Handle<StandardMaterial>,
    pub glass: Handle<StandardMaterial>,
    /// Suelo blanco pulido, algo transparente para dejar ver los reflejos.
    pub floor: Handle<StandardMaterial>,
    pub gold: Handle<StandardMaterial>,
    maker: Maker,
}

impl Mats {
    /// Superficie mate con un dibujo propio, para mallas con `Geo::map_uv`.
    pub fn painted(&self, image: Handle<Image>, mirrored: bool) -> Surface {
        self.maker.prop(mirrored, Some(image))
    }

    /// Lo mismo, barnizado: `roughness` de 0,3 (pulido) a 1 (mate).
    pub fn varnished(&self, image: Handle<Image>, roughness: f32) -> Surface {
        let mut s = self.maker.prop(false, Some(image));
        s.base.perceptual_roughness = roughness;
        s
    }

    /// Los materiales que cambian con la hora y con la sede.
    pub fn outdoors(&self) -> [&Handle<Surface>; 8] {
        [&self.toy, &self.mirror, &self.terrain, &self.sea, &self.river, &self.lava, &self.sky, &self.net]
    }
}

#[derive(SystemParam)]
pub struct Kit<'w, 's> {
    pub commands: Commands<'w, 's>,
    pub meshes: ResMut<'w, Assets<Mesh>>,
    pub materials: ResMut<'w, Assets<StandardMaterial>>,
    pub surfaces: ResMut<'w, Assets<Surface>>,
    pub images: ResMut<'w, Assets<Image>>,
    pub mats: Res<'w, Mats>,
    pub faces: ResMut<'w, avatar::face::FaceCache>,
    cache: ResMut<'w, MeshCache>,
}

/// Mallas grandes que se reutilizan al volver a una escena.
#[derive(Resource, Default)]
struct MeshCache {
    meshes: HashMap<(&'static str, usize), Handle<Mesh>>,
    /// Materiales con nombre: translúcidos, haces de luz…
    materials: HashMap<(&'static str, [u8; 4]), Handle<StandardMaterial>>,
    /// Superficies con dibujo propio, por nombre y variante.
    surfaces: HashMap<(&'static str, usize), Handle<Surface>>,
    /// Materiales lisos de partículas, uno por color.
    paints: HashMap<([u8; 4], bool), Handle<StandardMaterial>>,
}

impl Kit<'_, '_> {
    pub fn geo<M: Material>(&mut self, g: Geo, mat: &Handle<M>, at: Transform) -> Entity {
        let mesh = self.meshes.add(g.build());
        self.commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat.clone()), at)).id()
    }

    /// Malla con nombre que solo se construye la primera vez.
    pub fn cached(&mut self, name: &'static str, make: impl FnOnce() -> Geo) -> Handle<Mesh> {
        self.cached_kind(name, 0, make)
    }

    /// Lo mismo, para una malla con unas cuantas variantes.
    pub fn cached_kind(&mut self, name: &'static str, kind: usize, make: impl FnOnce() -> Geo) -> Handle<Mesh> {
        let meshes = &mut self.meshes;
        self.cache.meshes.entry((name, kind)).or_insert_with(|| meshes.add(make().build())).clone()
    }

    /// Material con nombre y color que solo se crea la primera vez.
    pub fn material(&mut self, name: &'static str, c: Color, make: impl FnOnce(Color) -> StandardMaterial) -> Handle<StandardMaterial> {
        let materials = &mut self.materials;
        self.cache.materials.entry((name, c.to_srgba().to_u8_array())).or_insert_with(|| materials.add(make(c))).clone()
    }

    /// Superficie mate con un dibujo propio que solo se pinta la primera vez.
    pub fn surface(&mut self, name: &'static str, kind: usize, make: impl FnOnce() -> Image) -> Handle<Surface> {
        let (surfaces, images, mats) = (&mut self.surfaces, &mut self.images, &self.mats);
        self.cache.surfaces.entry((name, kind)).or_insert_with(|| surfaces.add(mats.painted(images.add(make()), false))).clone()
    }

    /// Material liso y mate de un color, compartido por todo el que lo pida.
    pub fn paint(&mut self, c: Color, unlit: bool) -> Handle<StandardMaterial> {
        let materials = &mut self.materials;
        let make = || materials.add(StandardMaterial { base_color: c, unlit, perceptual_roughness: 1.0, reflectance: 0.05, ..default() });
        self.cache.paints.entry((c.to_srgba().to_u8_array(), unlit)).or_insert_with(make).clone()
    }

    /// Bola de radio 1 para humo, polvo, chispas y salpicaduras.
    pub fn ball(&mut self) -> Handle<Mesh> {
        self.cached("bola", || {
            let mut g = Geo::new();
            g.ellipsoid_res(Vec3::ZERO, Vec3::ONE, Color::WHITE, 14, 9);
            g
        })
    }

    pub fn toy(&mut self, g: Geo, at: Transform) -> Entity {
        let m = self.mats.toy.clone();
        self.geo(g, &m, at)
    }

    pub fn avatar(&mut self, spec: &AvatarSpec, at: Transform) -> Entity {
        avatar::build::spawn(self, spec, at, false)
    }

    pub fn avatar_playing(&mut self, spec: &AvatarSpec, at: Transform, anim: avatar::Anim, phase: f32) -> Entity {
        let e = self.avatar(spec, at);
        self.commands.entity(e).insert(avatar::AvatarAnim::new(anim, phase));
        e
    }

    /// Entidad vacía de la que cuelga una escena.
    pub fn root(&mut self, at: Transform) -> Entity {
        self.commands.spawn((at, Visibility::default())).id()
    }

    pub fn adopt(&mut self, parent: Entity, children: &[Entity]) {
        self.commands.entity(parent).add_children(children);
    }

    /// Plano vertical con degradado (de abajo a arriba), sin iluminación.
    /// Telón con degradado; `gain` mayor que 1 compensa el revelado de las escenas de día.
    pub fn gradient_backdrop(&mut self, size: Vec2, stops: &[(f32, Color)], gain: f32, at: Transform) -> Entity {
        let image = self.images.add(gradient_image(stops));
        let material = self.materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::rgb(gain, gain, gain)),
            base_color_texture: Some(image),
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            ..default()
        });
        let mesh = self.meshes.add(Rectangle::from_size(size));
        self.commands
            .spawn((Mesh3d(mesh), MeshMaterial3d(material), at, bevy::light::NotShadowCaster))
            .id()
    }
}

fn gradient_image(stops: &[(f32, Color)]) -> Image {
    const H: u32 = 256;
    let mut data = Vec::with_capacity(H as usize * 4);
    for y in 0..H {
        let v = 1.0 - y as f32 / (H - 1) as f32;
        let i = stops.iter().rposition(|s| s.0 <= v).unwrap_or(0).min(stops.len() - 2);
        let (a, b) = (stops[i], stops[i + 1]);
        let c = crate::geo::mix(a.1, b.1, ((v - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)).to_srgba();
        data.extend(c.to_u8_array());
    }
    Image::new(
        Extent3d { width: 1, height: H, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Se ejecuta al construir la app, antes de cualquier `Startup`.
pub fn install_assets(app: &mut App) {
    let world = app.world_mut();
    let mut fonts = world.resource_mut::<Assets<Font>>();
    for (id, bytes) in [
        (AssetId::default(), FONT_MEDIUM_BYTES),
        (BOLD.id(), FONT_BOLD_BYTES),
    ] {
        let font = Font::try_from_bytes(bytes.to_vec()).expect("la fuente incluida es válida");
        fonts.insert(id, font).expect("identificador de fuente fijo");
    }

    let (relief, soil) = crate::island::maps();
    let mut images = world.resource_mut::<Assets<Image>>();
    let maker = Maker { atlas: images.add(textures::atlas()), relief: images.add(relief), soil: images.add(soil) };
    let mut f = world.resource_mut::<Assets<Surface>>();
    // Con `Mask` se dibuja después de lo opaco: así no se pinta el suelo, el mar ni el cielo que
    // luego queda tapado por lo de delante.
    let last = AlphaMode::Mask(0.0);
    let mut of = |k, alpha_mode| f.add(maker.surface(k, StandardMaterial { alpha_mode, ..default() }));
    let (toy, lava) = (of(Kind::Prop, AlphaMode::Opaque), of(Kind::Lava, AlphaMode::Opaque));
    let (terrain, sea) = (of(Kind::Terrain, last), of(Kind::Water, last));
    let river = f.add(maker.surface(Kind::River, StandardMaterial { cull_mode: None, ..default() }));
    let sky = f.add(maker.surface(Kind::Sky, StandardMaterial { unlit: true, fog_enabled: false, cull_mode: None, alpha_mode: last, ..default() }));
    let net = f.add(maker.surface(Kind::Net, StandardMaterial { cull_mode: None, double_sided: true, ..default() }));
    let mirror = f.add(maker.prop(true, None));
    let mut m = world.resource_mut::<Assets<StandardMaterial>>();
    let mats = Mats {
        toy, mirror, terrain, sea, river, lava, sky, net,
        satin: m.add(StandardMaterial { perceptual_roughness: 0.6, reflectance: 0.25, ..default() }),
        glow: m.add(StandardMaterial { unlit: true, fog_enabled: false, ..default() }),
        glass: m.add(StandardMaterial {
            base_color: Color::srgba(1.0, 1.0, 1.0, 0.32),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.2,
            reflectance: 0.6,
            ..default()
        }),
        floor: m.add(StandardMaterial {
            base_color: Color::srgba(1.0, 1.0, 1.0, 0.84),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.5,
            ..default()
        }),
        gold: m.add(StandardMaterial { perceptual_roughness: 0.42, metallic: 0.45, reflectance: 0.6, ..default() }),
        maker,
    };
    world.insert_resource(mats);
    world.init_resource::<avatar::face::FaceCache>();
    world.init_resource::<MeshCache>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_fonts_load() {
        for bytes in [FONT_MEDIUM_BYTES, FONT_BOLD_BYTES] {
            assert!(Font::try_from_bytes(bytes.to_vec()).is_ok());
        }
    }

    /// Los dos pesos son de la misma familia: cada estilo pide el que de verdad trae su archivo,
    /// y los dos llevan todas las letras del español.
    #[test]
    fn each_style_asks_for_the_weight_it_ships() {
        use crate::ui::widgets::{bold, font};
        for (bytes, style, weight) in [(FONT_MEDIUM_BYTES, font(20.0), 500), (FONT_BOLD_BYTES, bold(20.0), 800)] {
            let face = ttf_parser::Face::parse(bytes, 0).unwrap();
            assert_eq!((face.weight().to_number(), style.weight.0), (weight, weight));
            assert!("áéíóúüñÁÉÍÓÚÜÑ¿¡ºª«»→←↑↓½×".chars().all(|c| face.glyph_index(c).is_some()));
        }
    }
}
