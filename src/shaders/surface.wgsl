// Superficies del juego: extiende el material PBR de Bevy con las texturas por capas,
// relieve, el suelo de la isla, agua, cielo, bruma y luz ambiente hemisférica.
//
// Cada tipo de superficie (`Kind`) compila solo su parte: `PROP`, `NETTING`, `FOLIAGE`, `TERRAIN`, `WET` (mar
// y río), `RIVER`, `MOLTEN` o `SKY`. Lo que más cuesta es leer texturas, así que lo que no se va a
// notar no se lee: el detalle fino de lo lejano, las proyecciones que no pesan, el fondo del mar
// donde ya no se ve.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types,
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    mesh_functions,
    skinning,
    mesh_view_bindings as view_bindings,
    mesh_view_bindings::{globals, view, lights},
    view_transformations::position_world_to_clip,
}

#ifdef VISIBILITY_RANGE_DITHER
#import bevy_pbr::pbr_functions::visibility_range_dither;
#endif

struct Air {
    // Origen de la isla visto desde la sede: x, z, coseno y seno.
    frame: vec4<f32>,
    // Altura de la sede, noche, nubes, y dónde se pierde el oleaje.
    place: vec4<f32>,
    // En el alfa, el detalle: 0 en calidad baja y 1 en las demás.
    zenith: vec4<f32>,
    haze: vec4<f32>,
    glow: vec4<f32>,
    cloud: vec4<f32>,
}

struct Surface {
    air: Air,
    // Por capa: rugosidad, reflectancia, relieve, luz propia.
    finish: array<vec4<f32>, 48>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> surface: Surface;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var atlas: texture_2d_array<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var atlas_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var relief_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var relief_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var soil_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var soil_sampler: sampler;

const GRASS: i32 = 1;
const ROCK: i32 = 2;
const SAND: i32 = 3;
const LEAF: i32 = 6;
const CLOTH: i32 = 8;
const HAIR: i32 = 9;
const BASALT: i32 = 10;
const LAVA: i32 = 11;
const WATER: i32 = 13;
// Lo mismo que `RIPPLE` en `textures.rs`.
const RIPPLE: f32 = 24.0;
const COBBLE: i32 = 20;
const LAMP: i32 = 25;
const BUNKER: i32 = 32;
const PAVING: i32 = 34;
const NET: i32 = 37;
const WINDOW: i32 = 41;
const DUSK: i32 = 42;
// Desde esta, las capas van recortadas: lo que no es hoja no se pinta.
const SPRIG: i32 = 43;
// `MeshTag` de una planta (`island/flora.rs`): esta señal, si se esconde del todo al alejarse, lo que
// se dobla con el viento y su tono.
const PLANT: u32 = 0x80000000u;
const HIDES: u32 = 0x40000000u;
// Y la de los árboles de lejos: de cerca se meten dentro de los de verdad.
const PLOT: u32 = 0x20000000u;

// Semilado de la isla, metros entre alturas y alturas por lado (`island/relief.rs`).
const HALF: f32 = 800.0;
const STEP: f32 = 2.0;
const CELLS: f32 = 801.0;
// Altura media del entorno a partir de la que puede haber una orilla a un metro.
const SHORE: f32 = -7.0;
#ifdef PROP
const NIGHT_GRAY: f32 = 0.38;
#else
const NIGHT_GRAY: f32 = 0.55;
#endif

// ---------------------------------------------------------------- Sitio en la isla

// Del mundo (la sede activa) a coordenadas de la isla. Las miniaturas del menú se montan 900
// unidades más abajo (`booth.rs`) y no están en ella.
fn island(p: vec3<f32>) -> vec3<f32> {
    let f = surface.air.frame;
    return vec3(f.x + p.x * f.z + p.z * f.w, p.y + surface.air.place.x, f.y - p.x * f.w + p.z * f.z);
}

fn from_island(d: vec3<f32>) -> vec3<f32> {
    let f = surface.air.frame;
    return vec3(d.x * f.z - d.z * f.w, d.y, d.x * f.w + d.z * f.z);
}

fn relief_uv(q: vec2<f32>) -> vec2<f32> {
    return ((q + HALF) / STEP + 0.5) / CELLS;
}

// Oleaje: altura y pendiente. La misma cuenta que `island::swell`.
fn swell(q: vec2<f32>, t: f32) -> vec3<f32> {
    let a = q.x * 0.129 + q.y * 0.346 + t * 1.90;
    let b = q.x * -0.457 + q.y * 0.343 + t * 2.37;
    let c = q.x * 0.872 + q.y * 0.417 + t * 3.08;
    return vec3(
        0.085 * sin(a) + 0.050 * sin(b) + 0.026 * sin(c),
        0.085 * 0.129 * cos(a) - 0.050 * 0.457 * cos(b) + 0.026 * 0.872 * cos(c),
        0.085 * 0.346 * cos(a) + 0.050 * 0.343 * cos(b) + 0.026 * 0.417 * cos(c),
    );
}

// Cuánto se levanta el agua: nada en la orilla ni fuera de la bahía.
fn chop(q: vec2<f32>, depth: f32) -> f32 {
    return smoothstep(0.3, 2.4, depth) * smoothstep(272.0, 236.0, length(q - vec2(0.0, 190.0)));
}

// ---------------------------------------------------------------- Vértices

// ¿Es hoja? Tiembla con la brisa y lleva el tono de su planta.
fn is_leaf(layer: i32) -> bool {
#ifdef FOLIAGE
    if layer == CLOTH { return true; }
#endif
    return layer == LEAF || layer >= SPRIG;
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
#ifdef SHADE
    // Fuera de la imagen. Las sombras se dibujan con otro sombreador, el de Bevy.
    out.position = vec4(2.0, 2.0, 2.0, 1.0);
#else
    let mesh_world = mesh_functions::get_world_from_local(v.instance_index);
    var local = v.position;
#ifdef SKINNED
    var world_from_local = skinning::skin_model(v.joint_indices, v.joint_weights, v.instance_index);
#else
    var world_from_local = mesh_world;
#endif

#ifdef VERTEX_NORMALS
#ifdef SKINNED
    out.world_normal = skinning::skin_normals(world_from_local, v.normal);
#else
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, v.instance_index);
#endif
#endif

#ifdef VISIBILITY_RANGE_DITHER
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(v.instance_index, mesh_world[3]);
#endif
#ifdef PROP
    let tag = mesh_functions::get_tag(v.instance_index);
    let plant = (tag & PLANT) != 0u;
#ifdef VISIBILITY_RANGE_DITHER
    // Las plantas no se van a puntitos: encogen. Los árboles, lo justo para caber en su versión de
    // lejos; lo menudo, hasta meterse en el suelo.
    if plant {
        let gone = f32(abs(out.visibility_range_dither)) / 16.0;
        local *= 1.0 - gone * select(0.10, 1.0, (tag & HIDES) != 0u);
        out.visibility_range_dither = 0;
    }
#endif
#endif

    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(local, 1.0));
#ifdef PROP
#ifdef VERTEX_UVS_B
    if plant {
        // El viento llega por rachas que cruzan la isla: dobla la planta entera, más cuanto más
        // arriba, y además cada ramillete tiembla por su cuenta.
        let root = mesh_world[3].xyz;
        let leafy = is_leaf(i32(round(v.uv_b.y)));
        let flex = f32((tag >> 16u) & 255u) / 255.0;
        let t = globals.time;
        let high = max(out.world_position.y - root.y, 0.0);
        let front = root.x * 0.031 + root.z * 0.019;
        let gust = 0.55 + 0.45 * sin(t * 0.55 - front) * sin(t * 0.23 - front * 0.6 + 1.0);
        let lean = flex * gust * pow(high * 0.1, 1.5);
        let rock = sin(t * 1.25 - front * 3.0 + root.x * 0.9);
        var push = vec3(0.86, 0.0, 0.50) * lean * (0.65 + 0.35 * rock);
        if leafy {
            let w = out.world_position.xyz;
            let flap = sin(t * 2.7 + w.x * 1.9 + w.y * 1.3) + 0.6 * sin(t * 4.3 + w.z * 2.6 + w.x * 0.7);
            push += vec3(0.5, 0.35, 0.6) * flap * (0.012 + 0.030 * gust * flex) * min(high, 1.0);
        }
        out.world_position = vec4(out.world_position.xyz + push, out.world_position.w);
    } else if (tag & PLOT) != 0u {
        let d = distance(out.world_position.xyz, view.world_position);
        out.world_position = vec4(out.world_position.xyz - out.world_normal * 0.55 * smoothstep(74.0, 56.0, d), out.world_position.w);
    } else
    // La brisa mueve las hojas, más cuanto más altas.
    if i32(round(v.uv_b.y)) == LEAF {
        let root = mesh_world[3].xyz;
        let lift = clamp(local.y, 0.0, 9.0);
        let t = globals.time;
        let gust = 0.6 + 0.4 * sin(t * 0.4 + root.x * 0.02 + root.z * 0.03);
        let sway = vec2(sin(t * 1.3 + root.x * 0.7 + local.z * 0.5), sin(t * 1.1 + root.z * 0.8 + local.x * 0.6));
        out.world_position = vec4(out.world_position.xyz + vec3(sway.x, 0.25 * sway.y, sway.y) * lift * 0.018 * gust, out.world_position.w);
    }
#endif
#endif
#ifdef SEA
    if view.world_position.y > -450.0 {
        let q = island(out.world_position.xyz).xz;
        let depth = -textureSampleLevel(relief_map, relief_sampler, relief_uv(q), 0.0).x;
        out.world_position.y += swell(q, globals.time).x * chop(q, depth);
    }
#endif
    out.position = position_world_to_clip(out.world_position.xyz);
#ifdef SKY
    // Siempre alrededor de cada cámara y detrás de todo. En las miniaturas no hay cielo.
    out.world_position = vec4(view.world_position + local * 500.0, 1.0);
    out.position = position_world_to_clip(out.world_position.xyz);
    out.position.z = 0.0;
    if view.world_position.y < -450.0 {
        out.position = vec4(2.0, 2.0, 2.0, 1.0);
    }
#endif

#ifdef VERTEX_UVS_A
    out.uv = v.uv;
#endif
#ifdef VERTEX_UVS_B
    out.uv_b = v.uv_b;
#endif
#ifdef VERTEX_COLORS
    out.color = v.color;
#ifdef PROP
#ifdef VERTEX_UVS_B
    // Cada planta tiene su tono, aunque comparta malla con otras: la misma cuenta que `flora::tone`.
    if plant && is_leaf(i32(round(v.uv_b.y))) {
        let warm = f32(tag & 255u) / 127.5 - 1.0;
        let light = f32((tag >> 8u) & 255u) / 127.5 - 1.0;
        out.color = vec4(out.color.rgb * (1.0 + 0.26 * light) * vec3(1.0 + 0.24 * warm, 1.0 + 0.03 * warm, 1.0 - 0.20 * warm), out.color.a);
    }
#endif
#endif
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance_index;
#endif
#endif
    return out;
}

// ---------------------------------------------------------------- Ayudas

fn tap(layer: i32, uv: vec2<f32>) -> vec4<f32> {
    return textureSample(atlas, atlas_sampler, uv, layer);
}

// Con las derivadas a mano se puede muestrear dentro de un `if`: `d` son las de la posición y `k`
// la escala que la lleva a la textura.
fn pick(layer: i32, uv: vec2<f32>, d: vec4<f32>, k: vec2<f32>) -> vec4<f32> {
    return textureSampleGrad(atlas, atlas_sampler, uv, layer, d.xy * k, d.zw * k);
}

// Pared vista de lado: solo se muestrean los dos perfiles donde se funden.
fn flank(layer: i32, q: vec3<f32>, blend: f32, k: vec2<f32>, off: f32, dx: vec3<f32>, dy: vec3<f32>) -> vec4<f32> {
    var c = vec4(0.0);
    if blend < 0.999 {
        c += pick(layer, q.xy * k + off, vec4(dx.xy, dy.xy), k) * (1.0 - blend);
    }
    if blend > 0.001 {
        c += pick(layer, q.zy * k + off, vec4(dx.zy, dy.zy), k) * blend;
    }
    return c;
}

// Manchas suaves de la capa lisa, para dar variedad: con el nivel a mano, que una lectura estirada
// cuesta varias y en algo tan difuso no se nota. `lod` es el de una repetición por metro.
fn blotch(uv: vec2<f32>, lod: f32, scale: f32) -> f32 {
    return textureSampleLevel(atlas, atlas_sampler, uv, 0, max(lod + log2(scale), 0.0)).a;
}

// Deshace la curva con la que se leen los colores, para lo que en realidad son datos.
fn srgb(c: vec2<f32>) -> vec2<f32> {
    return 1.055 * pow(max(c, vec2(0.0031)), vec2(1.0 / 2.4)) - 0.055;
}

fn hash(p: vec3<f32>) -> f32 {
    let q = fract(p * vec3(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

// Inclina la normal según el relieve `h` (en unidades de mundo).
fn bumped(n: vec3<f32>, p: vec3<f32>, h: f32) -> vec3<f32> {
    let dpx = dpdx(p);
    let dpy = dpdy(p);
    let r1 = cross(dpy, n);
    let r2 = cross(n, dpx);
    let det = dot(dpx, r1);
    let g = sign(det) * (dpdx(h) * r1 + dpdy(h) * r2);
    return normalize(abs(det) * n - clamp(g, vec3(-abs(det)), vec3(abs(det))));
}

fn sun() -> vec3<f32> {
    return lights.directional_lights[0].direction_to_light;
}

// Cielo sin nubes ni disco: el degradado y el resplandor. Es también el color de la bruma.
fn sky_base(dir: vec3<f32>) -> vec3<f32> {
    let air = surface.air;
    let up = max(dir.y, 0.0);
    var c = mix(air.haze.rgb, air.zenith.rgb, 1.0 - pow(1.0 - up, 3.2));
    let s = max(dot(dir, sun()), 0.0);
    // La franja encendida del horizonte, hacia el sol.
    c = mix(c, air.glow.rgb, air.glow.a * exp(-up * 5.5) * pow(s * 0.5 + 0.5, 3.0) * 0.85);
    c += air.glow.rgb * (0.10 * pow(s, 8.0) + 0.30 * pow(s, 90.0));
    return c;
}

fn sky_color(dir: vec3<f32>) -> vec3<f32> {
    let air = surface.air;
    let t = globals.time;
    var c = sky_base(dir);
    let s = dot(dir, sun());
    let night = air.place.y;
    if night > 0.01 {
        // Estrellas, cada una con su brillo y su parpadeo, y una luna con manchas.
        let q = dir * 95.0;
        let cell = floor(q);
        let id = hash(cell);
        if id > 0.93 {
            let off = q - cell - 0.5 - 0.6 * (vec3(hash(cell + 7.0), hash(cell + 13.0), hash(cell + 29.0)) - 0.5);
            let twinkle = 0.7 + 0.3 * sin(t * (1.0 + 3.0 * id) + id * 90.0);
            c += vec3(0.85, 0.92, 1.0) * smoothstep(0.17, 0.02, length(off)) * smoothstep(0.02, 0.25, dir.y) * night * twinkle * (0.5 + 9.0 * (id - 0.93));
        }
    }
    let edge = mix(0.99972, 0.9990, night);
    if s > edge {
        let disc = smoothstep(edge, edge + mix(0.00012, 0.00014, night), s);
        let marks = mix(1.0, 0.72 + 0.5 * textureSampleLevel(atlas, atlas_sampler, dir.xy * 9.0, 0, 2.0).a, night);
        c = mix(c, air.glow.rgb * mix(3.2, 1.25, night) * marks, disc);
    }
    // Nubes sobre un techo lejano, con el lado del sol más claro.
    if dir.y > 0.02 {
        let q = dir.xz / (dir.y + 0.16) * 0.115 + vec2(t * 0.0011, t * 0.0005);
        let a = textureSampleLevel(atlas, atlas_sampler, q, 0, 0.0).a * 0.58 + textureSampleLevel(atlas, atlas_sampler, q * 2.7 + 0.3, 0, 1.0).a * 0.28 + textureSampleLevel(atlas, atlas_sampler, q * 7.3, 0, 1.0).a * 0.14;
        let low = 0.60 - air.place.z * 0.22;
        if a > low {
            let lit = q + normalize(sun().xz + 1e-4) * 0.012;
            let b = textureSampleLevel(atlas, atlas_sampler, lit, 0, 0.0).a * 0.66 + textureSampleLevel(atlas, atlas_sampler, lit * 2.7 + 0.3, 0, 2.0).a * 0.34;
            c = clouded(c, dir, s, a, low, clamp(0.62 + (a - b) * 5.0, 0.0, 1.0));
        }
    }
    return c;
}

fn clouded(c: vec3<f32>, dir: vec3<f32>, s: f32, a: f32, low: f32, shade: f32) -> vec3<f32> {
    let air = surface.air;
    let cover = smoothstep(low, 0.78 - air.place.z * 0.16, a) * smoothstep(0.02, 0.22, dir.y);
    let tone = mix(mix(air.haze.rgb, air.zenith.rgb, 0.35) * 0.95, air.cloud.rgb, shade) + air.glow.rgb * 0.35 * pow(max(s, 0.0), 14.0);
    return mix(c, tone, cover * 0.88);
}

// El cielo que refleja el agua: sin disco ni estrellas, y las nubes, borrosas, con dos lecturas.
fn sky_mirror(dir: vec3<f32>) -> vec3<f32> {
    let c = sky_base(dir);
    if dir.y <= 0.02 { return c; }
    let q = dir.xz / (dir.y + 0.16) * 0.115 + vec2(globals.time * 0.0011, globals.time * 0.0005);
    let lit = q + normalize(sun().xz + 1e-4) * 0.012;
    let a = textureSampleLevel(atlas, atlas_sampler, q, 0, 3.2).a * 0.58 + textureSampleLevel(atlas, atlas_sampler, q * 2.7 + 0.3, 0, 4.2).a * 0.28 + 0.07;
    let b = textureSampleLevel(atlas, atlas_sampler, lit, 0, 3.2).a;
    return clouded(c, dir, dot(dir, sun()), a, 0.60 - surface.air.place.z * 0.22, clamp(0.62 + (a - b) * 5.0, 0.0, 1.0));
}

// Color del agua según su hondura en metros, con el fondo que se adivina debajo.
fn water_tint(depth: f32, q: vec2<f32>, sway: vec2<f32>, lod: f32) -> vec3<f32> {
    let body = mix(vec3(0.010, 0.40, 0.48), vec3(0.004, 0.135, 0.34), smoothstep(1.5, 11.0, depth));
    // Del fondo, aquí ya no llega nada.
    if depth > 12.0 { return body; }
    var bed = vec3(0.86, 0.76, 0.54);
    if depth > 1.2 {
        // Arena clara, y sobre ella manchas de alga y coral en cuanto cubre un poco.
        let clump = blotch(q * 0.031 + sway * 0.05, lod, 0.031);
        if clump > 0.52 {
            let bits = textureSampleLevel(atlas, atlas_sampler, q * 0.11 + sway * 0.08, BASALT, max(lod - 3.2, 0.0)).a;
            let weed = mix(vec3(0.05, 0.25, 0.20), vec3(0.32, 0.36, 0.20), smoothstep(0.35, 0.8, bits));
            bed = mix(bed, weed, smoothstep(0.52, 0.72, clump) * smoothstep(1.2, 2.6, depth) * 0.75);
        }
    }
    let clear = exp(-max(depth, 0.0) * vec3(1.25, 0.36, 0.33));
    return bed * clear * 0.95 + body * (1.0 - clear);
}

// Tierra o pared a menos de un metro y pico: donde rompe la espuma.
fn near_shore(q: vec2<f32>) -> f32 {
    let r = 1.3;
    let a = textureSampleLevel(relief_map, relief_sampler, relief_uv(q + vec2(r, 0.0)), 0.0).x;
    let b = textureSampleLevel(relief_map, relief_sampler, relief_uv(q - vec2(r, 0.0)), 0.0).x;
    let c = textureSampleLevel(relief_map, relief_sampler, relief_uv(q + vec2(0.0, r)), 0.0).x;
    let d = textureSampleLevel(relief_map, relief_sampler, relief_uv(q - vec2(0.0, r)), 0.0).x;
    return smoothstep(-0.5, 0.15, max(max(a, b), max(c, d)));
}

// ---------------------------------------------------------------- Píxeles

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
#ifdef VISIBILITY_RANGE_DITHER
    visibility_range_dither(in.position, in.visibility_range_dither);
#endif
    var out: FragmentOutput;
#ifdef SHADE
    return out;
#else
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    let t = globals.time;
    let booth = p.y < -450.0;
    let isle = island(p);
    let night = surface.air.place.y;
    let ray = p - view.world_position;
    let far = length(ray);

#ifdef SKY
    pbr.material.flags &= ~pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    out.color = main_pass_post_lighting_processing(pbr, vec4(sky_color(ray / far), 1.0));
    return out;
#else

    var albedo = pbr.material.base_color;
    var glow = vec3(0.0);
    var height = 0.0;
    var finish = vec4(pbr.material.perceptual_roughness, 0.18, 0.0, 0.0);
    // Calidad baja: el detalle fino se acaba antes.
    let reach = mix(0.45, 1.0, surface.air.zenith.w);

#ifdef PROP
#ifdef VERTEX_UVS_B
    // La capa y la posición de la textura viajan en las coordenadas; se proyecta por
    // los tres ejes para que ninguna forma necesite costuras.
    let layer = i32(round(in.uv_b.y));
    let q = vec3(in.uv, in.uv_b.x);
    let facet = abs(cross(dpdx(q), dpdy(q)));
    var w = pow(facet / (facet.x + facet.y + facet.z + 1e-12), vec3(3.0));
    w /= w.x + w.y + w.z + 1e-6;
    // Una cara plana casi siempre se ve por un solo eje, y sus pesos no cambian de un píxel a
    // otro: se lee solo lo que pesa. De lejos, todavía menos. Donde un
    // píxel lee un eje y su vecino no, el nivel sale mal, pero ahí ese eje pesa casi cero.
    w = max(w - mix(0.05, 0.28, smoothstep(30.0 * reach, 110.0 * reach, far)), vec3(0.0));
    w /= w.x + w.y + w.z + 1e-6;
    let id = max(layer, 0);
    var c = vec4(0.0);
#ifdef FOLIAGE
    if layer >= SPRIG {
        c = tap(id, in.uv);
        albedo.a = clamp((c.a - 0.5) / max(fwidth(c.a), 0.08) + 0.5, 0.0, 1.0);
        // Más de media lámina está vacía: ahí no se calcula nada más.
        if albedo.a < 0.02 { discard; }
        c.a = 0.5;
    } else
#endif
    if layer >= 0 {
        if w.x > 0.0 { c += tap(id, q.zy) * w.x; }
        if w.y > 0.0 { c += tap(id, q.xz) * w.y; }
        if w.z > 0.0 { c += tap(id, q.xy) * w.z; }
    }
#ifdef NETTING
    if c.a < 0.5 {
        discard;
    }
#endif
    if layer >= 0 {
        finish = surface.finish[layer];
        // En el agua, lo verde y lo azul es inclinación.
        if layer == WATER { c = c.rrra; }
        // Las luces brillan con el color de su vértice; la lava, con el de su textura.
        glow = select(c.rgb * c.rgb, albedo.rgb, layer == LAMP) * finish.w;
        if layer == WINDOW || layer == DUSK {
            glow = albedo.rgb * finish.w * smoothstep(0.15, 0.75, night);
            albedo = vec4(select(albedo.rgb * 0.92, vec3(0.16, 0.30, 0.42), layer == WINDOW) * mix(1.0, 0.35, night), 1.0);
        }
        albedo = vec4(albedo.rgb * c.rgb, albedo.a);
        height = c.a * 0.035 * finish.z;
    }
#endif
#endif
#ifdef TERRAIN
    let q = isle.xz;
    let map = textureSample(relief_map, relief_sampler, relief_uv(q));
    let ground = textureSample(soil_map, soil_sampler, (q + HALF) / (HALF * 2.0));
    let n = normalize(vec3(map.y, sqrt(max(1.0 - map.y * map.y - map.z * map.z, 0.0)), map.z));
    pbr.N = from_island(n);
    let shade = ground.a;
    let near = smoothstep(260.0 * reach, 40.0 * reach, far);
    let gx = dpdx(isle);
    let gy = dpdy(isle);
    let gq = vec4(gx.xz, gy.xz);
    // Nivel de una textura que se repite cada metro, por el área que cubre el píxel.
    let lod = 9.0 + 0.5 * log2(abs(gq.x * gq.w - gq.y * gq.z) + 1e-12);
    let big = blotch(q * 0.0047, lod, 0.0047);
    let mid = blotch(q.yx * 0.021 + 0.2, lod, 0.021);
    let fine = blotch(q * 0.09, lod, 0.09);
    let g1 = tap(GRASS, q * 0.40);
    let g2 = tap(GRASS, q.yx * 0.071 + 0.37);

    // Hacia las ruinas todo está más seco; en la selva, más hondo.
    let dry = smoothstep(225.0, 290.0, q.y + 60.0 * (mid - 0.5)) * smoothstep(-95.0, -165.0, q.x + 60.0 * (big - 0.5));
    // Pradera soleada con manchas de otro verde, calvas secas y suelo hondo bajo los árboles.
    let lush = clamp(big * 0.9 + mid * 0.5 - 0.25 - 0.5 * shade, 0.0, 1.0);
    var tone = mix(vec3(0.46, 0.66, 0.44), vec3(0.92, 0.88, 0.62), lush);
    tone = mix(tone, vec3(1.30, 1.00, 0.64), smoothstep(0.60, 0.80, fine * 0.5 + mid * 0.5) * 0.40 * (1.0 - shade));
    var grass = vec4(mix(g1.rgb, g2.rgb, mix(0.75, 0.4, near)) * tone, g1.a);
    grass = vec4(mix(grass.rgb, grass.rgb * vec3(0.52, 0.62, 0.55) + vec3(0.020, 0.012, 0.0), shade * 0.75), grass.a);
    grass = vec4(mix(grass.rgb, vec3(0.40, 0.31, 0.12) * (0.45 + 1.1 * g1.a), dry * (0.30 + 0.45 * smoothstep(0.35, 0.65, mid))), grass.a);
    // Bajo los árboles, tierra y hojas caídas; y en lo abierto, algún claro donde asoma el suelo.
    let crumb = 0.55 + 0.9 * g1.a + 0.35 * (fine - 0.5);
    let bare = smoothstep(0.30, 0.62, shade + (fine - 0.5) * 1.1 + (g1.a - 0.5) * 0.5 * near) * 0.78;
    let bald = smoothstep(0.60, 0.72, mid * 0.62 + fine * 0.38 + (g1.a - 0.5) * 0.16 * near) * 0.62 * (1.0 - bare);
    grass = vec4(mix(grass.rgb, mix(vec3(0.115, 0.085, 0.040), vec3(0.205, 0.120, 0.050), fine) * crumb, bare), grass.a);
    grass = vec4(mix(grass.rgb, vec3(0.300, 0.215, 0.110) * crumb, bald), grass.a);

    // Siega: calles a franjas y greens en damero fino. El borde lo mordisquea la hierba.
    let cut = ground.g + (g1.a - 0.5) * 0.10 * near;
    let fairway = smoothstep(0.20, 0.32, cut);
    let green = smoothstep(0.70, 0.82, cut);
    let s1 = smoothstep(-0.15, 0.15, sin(dot(q, vec2(0.86, 0.51)) * 0.98));
    let s2 = smoothstep(-0.15, 0.15, sin(dot(q, vec2(-0.51, 0.86)) * 0.98));
    let mowed = mix(vec3(0.080, 0.270, 0.035), vec3(0.145, 0.365, 0.055), s1) * (0.80 + 0.4 * g1.g);
    let putting = mix(vec3(0.075, 0.340, 0.045), vec3(0.110, 0.415, 0.065), 0.5 * s1 + 0.5 * s2) * (0.93 + 0.14 * fine);
    grass = vec4(mix(mix(grass.rgb, mowed, fairway), putting, green), mix(grass.a, grass.a * 0.25, fairway));

    // Arena: ondas en la playa, rastrillada en los búnkeres, mojada junto al agua.
    // Cada suelo se muestrea solo donde se ve: casi todo píxel es hierba y poco más.
    let inland = smoothstep(4.5, 6.0, isle.y);
    var dune = vec4(0.5);
    if ground.r > 0.04 || ground.b > 0.02 {
        dune = pick(SAND, q * 0.31, gq, vec2(0.31));
    }
    var grains = dune;
    if inland > 0.0 && ground.r > 0.04 {
        grains = mix(dune, pick(BUNKER, q * 0.5, gq, vec2(0.5)), inland);
    }
    let swash = 0.34 + 0.10 * sin(t * 0.55 + q.x * 0.16 + q.y * 0.11) + 0.12 * (mid - 0.5);
    let wet = smoothstep(swash + 0.14, swash - 0.08, isle.y);
    let shore = vec4(grains.rgb * mix(vec3(1.03, 0.98, 0.90), vec3(0.58, 0.51, 0.43), wet), grains.a);
    let beach = smoothstep(0.30, 0.62, ground.r + (grains.a - 0.5) * 0.26 * near + (fine - 0.5) * 0.25);

    // Las paredes se texturizan de lado, para que las vetas queden horizontales.
    let sx = abs(n.x) / (abs(n.x) + abs(n.z) + 0.001);
    let blend = smoothstep(0.35, 0.65, sx);
    let steep = smoothstep(0.82, 0.66, n.y + (g1.a - 0.5) * 0.12 * near + (mid - 0.5) * 0.16);
    let ash = smoothstep(0.30, 0.70, map.a + (fine - 0.5) * 0.5);
    // El volcán: ceniza oscura con vetas de óxido.
    let rust = mix(vec3(0.98, 0.92, 0.94), vec3(1.45, 0.98, 0.80), smoothstep(0.42, 0.70, mid * 0.5 + big * 0.5 + 0.12 * sin(isle.y * 0.35 + mid * 7.0)));
    let tall = vec2(0.11, 0.13);
    var rock = vec4(0.5);
    var dark = vec4(0.5);
    if steep > 0.0 {
        let broad = flank(ROCK, isle, blend, tall * 0.23, 0.4, gx, gy);
        // Las grietas, hasta donde se distinguen.
        let crisp = smoothstep(620.0 * reach, 220.0 * reach, far);
        var stone = broad;
        if crisp > 0.0 {
            stone = mix(broad, flank(ROCK, isle, blend, tall, 0.0, gx, gy), crisp);
        }
        // Estratos anchos: vetas claras y rojizas que recorren todo el acantilado.
        let layers = 0.5 + 0.5 * sin(isle.y * 1.1 + 2.6 * mid + 0.7 * sin(isle.y * 2.7 + big * 6.0));
        rock = vec4(mix(stone.rgb, broad.rgb, mix(0.65, 0.35, near)) * mix(vec3(0.92, 0.86, 0.80), vec3(1.40, 1.27, 1.08), layers), stone.a);
        if ash > 0.0 {
            dark = broad * vec4(0.40, 0.34, 0.36, 1.0);
            if near > 0.0 {
                dark = mix(dark, flank(BASALT, isle, blend, tall, 0.0, gx, gy), 0.48 * near);
            }
        }
    }
    var cinder = vec4(0.5);
    var gravel = vec4(0.5);
    if ash > 0.0 {
        cinder = pick(ROCK, q.yx * 0.031 + 0.3, gq.yxwz, vec2(0.031)) * vec4(0.42, 0.36, 0.38, 1.0);
        gravel = pick(ROCK, q * 0.013, gq, vec2(0.013));
        if near > 0.0 {
            cinder = mix(cinder, pick(BASALT, q * 0.13, gq, vec2(0.13)), 0.53 * near);
            gravel = mix(gravel, pick(ROCK, q * 0.19, gq, vec2(0.19)), 0.75 * near);
        }
    }

    var top = mix(grass, vec4(mix(cinder.rgb * rust * 1.35, gravel.rgb * vec3(0.50, 0.44, 0.45) * rust, 0.5), cinder.a), ash);
    top = mix(top, shore, beach);
    // Tierra pisada, con el borde comido por la hierba, y adoquín en paseos y plazas.
    let trod = ground.b + (g1.a - 0.5) * 0.22 * near + (fine - 0.5) * 0.16;
    let path = smoothstep(0.20, 0.36, trod);
    top = mix(top, vec4(dune.rgb * mix(vec3(0.74, 0.58, 0.40), vec3(0.88, 0.72, 0.52), fine), dune.a), path * 0.92);
    let paved = smoothstep(0.72, 0.80, ground.b);
    if paved > 0.0 {
        top = mix(top, pick(PAVING, q * 0.16, gq, vec2(0.16)) * vec4(vec3(0.86, 0.80, 0.72) * (0.86 + 0.28 * mid), 1.0), paved);
    }
    // Musgo en las cornisas, y arena solo donde se sostiene.
    var wall = mix(rock, vec4(dark.rgb * rust * 1.25, dark.a), ash);
    wall = mix(wall, vec4(grass.rgb * 0.75, grass.a), smoothstep(0.42, 0.66, n.y + (fine - 0.5) * 0.5) * 0.6 * (1.0 - ash));
    wall = mix(wall, shore, beach * smoothstep(0.55, 0.75, n.y));
    // Al pie del acantilado, la roca queda oscura y húmeda.
    wall = vec4(wall.rgb * mix(1.0, 0.55, smoothstep(1.6, 0.3, isle.y + fine)), wall.a);
    let c = mix(top, wall, steep);
    // Cumbres más claras y hondonadas más oscuras: da volumen de lejos.
    albedo = vec4(c.rgb * mix(1.0, 0.82, shade * 0.5) * (0.88 + 0.24 * mid), 1.0);
    albedo = vec4(mix(albedo.rgb, vec3(0.08, 0.36, 0.42), smoothstep(0.0, -1.6, isle.y)), 1.0);
    finish = mix(surface.finish[GRASS], surface.finish[ROCK], steep);
    finish.x = mix(finish.x, 0.72, wet * beach);
    height = c.a * mix(mix(0.025, 0.015, max(fairway, paved)), 0.30, steep) * near;
#endif
#ifdef WET
    // El río lleva sus coordenadas a lo largo de la corriente; el mar, las de la isla.
    var q = isle.xz;
    var drift1 = vec2(t * 0.012, t * 0.009);
    var drift2 = vec2(-t * 0.014, t * 0.011);
    var flow = 0.0;
    var drop = 0.0;
    var brink = 0.0;
#ifdef RIVER
    flow = 1.0 - in.color.b;
    drop = in.color.r;
    brink = in.color.g;
    q = mix(isle.xz, vec2(in.uv.x, in.uv.y), step(0.5, flow));
    drift1 = mix(drift1, vec2(0.0, -t * 0.085), flow);
    drift2 = mix(drift2, vec2(0.02 * sin(t * 0.3), -t * 0.130), flow);
#endif
    let map = textureSample(relief_map, relief_sampler, relief_uv(isle.xz));
    let gq = vec4(dpdx(isle.xz), dpdy(isle.xz));
    let lod = 9.0 + 0.5 * log2(abs(gq.x * gq.w - gq.y * gq.z) + 1e-12);
    var depth = max(isle.y - map.x, 0.0);
    var surf = 0.0;
    // Con el nivel que promedia una docena de metros se sabe si hay tierra cerca.
    if isle.y < 0.4 && textureSampleLevel(relief_map, relief_sampler, relief_uv(isle.xz), 2.0).x > SHORE {
        surf = near_shore(isle.xz);
    }
    // Espuma pintada alrededor de lo que está plantado en el agua.
    var stirred = map.a * step(map.x, 0.0);
#ifdef SEA
#ifdef VERTEX_COLORS
    if booth {
        depth = in.color.r * 9.0;
        surf = in.color.b;
        stirred = 0.0;
    }
#endif
#endif
    let a = tap(WATER, q * 0.075 + drift1);
    let b = tap(WATER, q.yx * 0.117 + drift2.yx);
    let lace = (a.a + b.a) * 0.5;
    let sway = vec2(a.a - 0.5, b.a - 0.5);
    var c = water_tint(depth, isle.xz, sway, lod);
    // Luz que baila en el fondo.
    let web = a.r * b.r;
    c += vec3(0.40, 0.58, 0.50) * web * (1.0 - night * 0.7) * exp(-depth * 0.45) * 0.38 * smoothstep(160.0, 30.0, far);

    // Espuma: la línea de la orilla y olas que llegan hasta ella siguiendo la hondura.
    let roll = fract(depth * 0.85 + t * 0.13 + lace * 0.35 + 0.2 * sin(isle.x * 0.05 + isle.z * 0.04));
    let wave = smoothstep(0.72, 0.90, roll) * smoothstep(1.0, 0.92, roll) * smoothstep(1.9, 0.35, depth) * smoothstep(0.30, 0.55, lace) * (1.0 - flow);
    let edge = smoothstep(0.30 + 0.10 * sin(t * 1.1 + isle.x * 0.35 + isle.z * 0.2), 0.05, depth - (lace - 0.4) * 0.30);
    let beat = 0.5 + 0.5 * sin(t * 1.0 + isle.x * 0.35 + isle.z * 0.27 + lace * 5.0);
    let crash = smoothstep(0.55, 0.95, max(surf, stirred) + (lace - 0.5) * 0.9 + 0.14 * beat) * (1.0 - 0.6 * flow);
    var foam = clamp(max(max(edge * mix(1.0, smoothstep(0.36, 0.62, lace), flow), wave * 0.85), crash), 0.0, 1.0);
    // Borreguillos sueltos mar adentro.
    let open = smoothstep(500.0, 760.0, length(isle.xz));
    if open > 0.0 && far < 1100.0 {
        let crest = blotch(isle.xz * 0.013 + vec2(t * 0.004, 0.0), lod, 0.013);
        foam = max(foam, open * smoothstep(0.62, 0.8, crest * 0.75 + b.a * 0.4 + 0.02) * smoothstep(0.55, 0.8, a.a) * 0.6 * smoothstep(1100.0, 300.0, far));
    }
#ifdef RIVER
    if flow > 0.0 {
        // Rápidos: hebras blancas que corren, y la cascada entera.
        let s1 = tap(HAIR, vec2(in.uv.x * 0.24, in.uv.y * 0.030 - t * mix(0.16, 0.62, drop)));
        let s2 = tap(HAIR, vec2(in.uv.x * 0.13 + 0.3, in.uv.y * 0.018 - t * mix(0.22, 0.85, drop)));
        let strands = smoothstep(mix(0.42, 0.30, drop), mix(0.86, 0.62, drop), s1.a * 0.55 + s2.a * 0.45);
        let rapid = flow * clamp(drop * 1.4 + 0.10, 0.0, 1.0);
        foam = max(foam, strands * rapid * mix(0.55, 1.0, drop));
        foam = max(foam, smoothstep(0.80, 0.97, brink + (lace - 0.5) * 0.25) * smoothstep(0.32, 0.6, lace) * 0.8);
        c = mix(c, mix(vec3(0.60, 0.86, 0.93), vec3(0.94, 0.98, 1.0), s2.a), drop);
    }
#endif
    c = mix(c, vec3(0.90, 0.96, 0.98), foam);
    albedo = vec4(c, 1.0);
    // La cortina de agua deja pasar la luz: no se apaga a la sombra del risco.
    glow = c.rgb * drop * mix(0.55, 0.0, night);
    // De lejos, los rizos que ya no caben en un píxel pasan a ser aspereza.
    // El brillo del sol se pinta abajo a mano: el del material, tan rasante, sale quemado.
    finish = mix(vec4(mix(0.30, 0.46, smoothstep(60.0, 700.0, far)), 0.11, 0.0, 0.0), vec4(0.95, 0.1, 0.0, 0.0), max(foam, drop));

    // Las olas grandes inclinan la normal; las pequeñas la rizan. De lejos se calman.
    let calm = smoothstep(surface.air.place.w, surface.air.place.w * 0.12, far);
    let slope = swell(isle.xz, t).yz * mix(1.0, 1.6, open) * (1.0 - flow) * smoothstep(0.2, 2.4, depth) * mix(0.15, 1.0, smoothstep(420.0, 60.0, far));
    if drop < 0.3 {
        pbr.N = normalize(from_island(vec3(-slope.x, 1.0, -slope.y)));
    }
    let ripple = mix(0.05, 0.15, calm) * smoothstep(600.0, 60.0, far) * mix(1.0, 0.6, flow) * RIPPLE;
    let tilt = (srgb(a.gb) - 0.5) * 0.075 + (srgb(b.bg) - 0.5) * 0.117;
    pbr.N = normalize(pbr.N - from_island(vec3(tilt.x, 0.0, tilt.y)) * ripple);
    let mirror = (1.0 - foam) * (1.0 - drop) * select(1.0, 0.0, booth);
#endif
#ifdef MOLTEN
    let q = isle.xz;
    let a = tap(LAVA, q * 0.16 + vec2(t * 0.010, t * 0.022));
    let b = tap(LAVA, q.yx * 0.09 + vec2(-t * 0.008, t * 0.012));
    let heat = 0.85 + 0.2 * sin(t * 1.4 + q.x * 0.6 + q.y * 0.4);
    albedo = vec4(a.rgb * 0.5, 1.0);
    glow = max(a.rgb, b.rgb * 0.8) * max(a.rgb, b.rgb * 0.8) * 1.5 * heat;
    finish = surface.finish[LAVA];
    height = a.a * 0.08;
#endif

    // A la luz de la luna los colores se apagan y azulean.
    if night > 0.0 && !booth {
        let gray = dot(albedo.rgb, vec3(0.30, 0.52, 0.18));
        albedo = vec4(mix(albedo.rgb, gray * vec3(0.62, 0.84, 1.18), NIGHT_GRAY * smoothstep(0.3, 1.0, night)), albedo.a);
    }

#ifdef PROP
    pbr.material.base_color = alpha_discard(pbr.material, albedo);
#else
    pbr.material.base_color = vec4(albedo.rgb, 1.0);
#endif
    pbr.material.perceptual_roughness = finish.x;
    pbr.material.reflectance = vec3(finish.y);
    pbr.N = bumped(normalize(pbr.N), p, height);

    // Cielo celeste por arriba y rebote cálido por abajo.
    let up = pbr.N.y * 0.5 + 0.5;
    let hemisphere = mix(vec3(0.95, 0.74, 0.52), vec3(0.62, 0.84, 1.12), up);
    var bounce = albedo.rgb * hemisphere * lights.ambient_color.rgb * view.exposure * 0.6;
#ifdef WET
    if mirror > 0.0 {
        let v = ray / far;
        // Rasante, casi todo es cielo; de pie, se ve el fondo.
        let n = normalize(mix(pbr.N, vec3(0.0, 1.0, 0.0), 0.25));
        let fresnel = 0.03 + 0.72 * pow(1.0 - clamp(dot(-v, n), 0.0, 1.0), 4.0);
        var r = reflect(v, n);
        r.y = abs(r.y) + 0.02;
        let k = fresnel * mirror;
        bounce = mix(bounce, sky_mirror(normalize(r)), k);
        pbr.material.base_color = vec4(albedo.rgb * (1.0 - k), 1.0);
        // Camino de luz: destellos del sol en cada rizo.
        let h = pow(max(dot(reflect(v, pbr.N), sun()), 0.0), mix(200.0, 70.0, smoothstep(40.0, 600.0, far)));
        // Y en el río, sueltos: seguidos serían una mancha blanca.
        let loose = mix(1.0, smoothstep(0.54, 0.70, a.a * 0.5 + b.a * 0.5) * 0.75, flow);
        // Al acumularse no pasa de su color: quemado sería otra mancha.
        let spark = surface.air.glow.rgb * h * loose * mirror * mix(1.1, 0.4, night);
        bounce += spark / (1.0 + 0.8 * max(spark.r, max(spark.g, spark.b)));
    }
#endif
#ifdef FOLIAGE
    // A contraluz, las hojas se encienden.
    bounce += albedo.rgb * surface.air.glow.rgb * vec3(0.85, 1.0, 0.45) * pow(max(dot(ray / far, sun()), 0.0), 4.0) * 0.30 * (1.0 - 0.8 * night);
#endif
    pbr.material.emissive = vec4(pbr.material.emissive.rgb + glow + bounce, 0.0);

    out.color = apply_pbr_lighting(pbr);
    if booth && lights.directional_lights[0].direction_to_light.y < 0.6 {
        // El fotomatón comparte sol con la isla: al atardecer y de noche se ilumina por su cuenta,
        // para que los retratos no salgan a oscuras.
        // Se sabe por lo bajo que está el sol: las caras no llevan la hora en su material.
        let key = max(dot(pbr.N, normalize(vec3(5.5, 10.0, 7.0))), 0.0);
        out.color = vec4(albedo.rgb * (vec3(1.0, 0.86, 0.64) * 2.6 * key + hemisphere * 1.1) + glow, out.color.a);
    }
#ifdef DISTANCE_FOG
    // Bruma propia: se funde con el cielo que hay justo detrás.
    if !booth && (pbr.material.flags & pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT) != 0u {
        let d = ray / far;
        let k = clamp((far - view_bindings::fog.be.x) / max(view_bindings::fog.be.y - view_bindings::fog.be.x, 1.0), 0.0, 1.0);
        let veil = pow(k, 1.12);
        out.color = vec4(mix(out.color.rgb, sky_base(normalize(vec3(d.x, max(d.y, 0.0) * 0.5, d.z))), veil), out.color.a);
        pbr.material.flags &= ~pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    }
#endif
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
#endif
#endif
}
