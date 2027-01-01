//! Mete en el `.exe` el icono y la ficha de versión que enseña Windows («Propiedades», «Detalles»).
//! El icono se dibuja aquí y el archivo de recursos (`.res`) se escribe a mano, sin herramientas de
//! Windows ni dependencias; el enlazador de Visual Studio lo acepta tal cual.

use std::path::PathBuf;

/// Lados del icono, del más grande al de la barra de tareas.
const SIZES: [u32; 6] = [256, 64, 48, 32, 24, 16];
/// Español de España, y textos en Unicode.
const LANGUAGE: u16 = 0x0C0A;
const UNICODE: u16 = 0x04B0;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    if var("CARGO_CFG_TARGET_OS") != "windows" || var("CARGO_CFG_TARGET_ENV") != "msvc" {
        return;
    }
    let path = PathBuf::from(var("OUT_DIR")).join("michaels-plus.res");
    std::fs::write(&path, resources(&var("CARGO_PKG_VERSION"))).expect("no se ha podido escribir el archivo de recursos");
    println!("cargo:rustc-link-arg-bins={}", path.display());
}

// ---------------------------------------------------------------- El archivo de recursos

fn resources(version: &str) -> Vec<u8> {
    // La primera entrada, vacía, dice que el formato es el de 32 bits.
    let mut out = entry(0, 0, 0, &[]);
    let mut group = [0u16, 1, SIZES.len() as u16].map(u16::to_le_bytes).concat();
    for (k, size) in SIZES.into_iter().enumerate() {
        let (id, image) = (k as u16 + 1, bitmap(size));
        // Un lado de 256 se escribe 0.
        group.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        group.extend((image.len() as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
        out.extend(entry(3, id, LANGUAGE, &image));
    }
    out.extend(entry(14, 1, LANGUAGE, &group));
    out.extend(entry(16, 1, LANGUAGE, &version_info(version)));
    out
}

fn entry(kind: u16, id: u16, language: u16, data: &[u8]) -> Vec<u8> {
    let mut v = vec![];
    v.extend((data.len() as u32).to_le_bytes());
    v.extend(32u32.to_le_bytes());
    v.extend([0xFFFF, kind, 0xFFFF, id].map(u16::to_le_bytes).concat());
    v.extend(0u32.to_le_bytes());
    v.extend([if kind == 0 { 0 } else { 0x1030 }, language].map(u16::to_le_bytes).concat());
    v.extend([0; 8]);
    v.extend(data);
    align(&mut v);
    v
}

fn align(v: &mut Vec<u8>) {
    v.resize(v.len().next_multiple_of(4), 0);
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// Un nodo de la ficha: su clave, su valor y los que lleva dentro. `text`: el valor es texto, y su
/// tamaño se cuenta en letras.
fn node(key: &str, value: &[u8], text: bool, inside: &[Vec<u8>]) -> Vec<u8> {
    let size = if text { value.len() / 2 } else { value.len() } as u16;
    let mut v = [0, size, u16::from(text)].map(u16::to_le_bytes).concat();
    v.extend(wide(key));
    align(&mut v);
    v.extend(value);
    for n in inside {
        align(&mut v);
        v.extend(n);
    }
    let all = v.len() as u16;
    v[..2].copy_from_slice(&all.to_le_bytes());
    v
}

fn version_info(version: &str) -> Vec<u8> {
    let mut n = version.split(['.', '-']).map(|p| p.parse::<u32>().unwrap_or(0));
    let [a, b, c] = std::array::from_fn(|_| n.next().unwrap_or(0));
    let (high, low) = (a << 16 | b, c << 16);
    // VS_FIXEDFILEINFO: la versión del archivo y la del producto, programa de Windows de 32/64 bits.
    let fixed = [0xFEEF_04BD, 0x0001_0000, high, low, high, low, 0x3F, 0, 0x0004_0004, 1, 0, 0, 0].map(u32::to_le_bytes).concat();
    let texts = [
        ("CompanyName", "Michael's Plus"),
        ("FileDescription", "Michael's Plus"),
        ("FileVersion", version),
        ("InternalName", "michaels-plus"),
        ("LegalCopyright", "Licencia MIT"),
        ("OriginalFilename", "MichaelsPlus.exe"),
        ("ProductName", "Michael's Plus"),
        ("ProductVersion", version),
    ]
    .map(|(k, v)| node(k, &wide(v), true, &[]));
    let table = node(&format!("{LANGUAGE:04X}{UNICODE:04X}"), &[], true, &texts);
    let translation = node("Translation", &[LANGUAGE, UNICODE].map(u16::to_le_bytes).concat(), false, &[]);
    node("VS_VERSION_INFO", &fixed, false, &[node("StringFileInfo", &[], true, &[table]), node("VarFileInfo", &[], true, &[translation])])
}

// ---------------------------------------------------------------- El dibujo

/// Imagen de un icono: cabecera, colores de abajo arriba y la máscara antigua, vacía.
fn bitmap(size: u32) -> Vec<u8> {
    let mut v = [40, size, size * 2].map(u32::to_le_bytes).concat();
    v.extend([1u16, 32].map(u16::to_le_bytes).concat());
    v.extend([0u8; 24]);
    for y in (0..size).rev() {
        for x in 0..size {
            let [r, g, b, a] = pixel(x, y, size);
            v.extend([b, g, r, a]);
        }
    }
    v.resize(v.len() + (size.div_ceil(32) * 4 * size) as usize, 0);
    v
}

/// Media de varias muestras, para que los bordes salgan suaves.
fn pixel(x: u32, y: u32, size: u32) -> [u8; 4] {
    const N: u32 = 6;
    let mut sum = [0.0f32; 4];
    for k in 0..N * N {
        let at = |p: u32, s: u32| (p as f32 + (s as f32 + 0.5) / N as f32) / size as f32;
        let (c, a) = paint(at(x, k % N), at(y, k / N));
        (0..3).for_each(|i| sum[i] += c[i] * a);
        sum[3] += a;
    }
    let a = sum[3].max(1e-6);
    [sum[0] / a, sum[1] / a, sum[2] / a, sum[3] / (N * N) as f32 * 255.0].map(|v| v.round().clamp(0.0, 255.0) as u8)
}

/// Un mar turquesa con su ola, un «más» blanco y una pelota coral, en un cuadrado de lado 1.
fn paint(x: f32, y: f32) -> ([f32; 3], f32) {
    let mix = |a: [f32; 3], b: [f32; 3], k: f32| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k.clamp(0.0, 1.0));
    // Lo que falta hasta el borde de un rectángulo de esquinas redondas; dentro, negativo.
    let tile = |cx: f32, cy: f32, w: f32, h: f32, r: f32| {
        let (dx, dy) = ((x - cx).abs() - w + r, (y - cy).abs() - h + r);
        dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
    };
    if tile(0.5, 0.5, 0.485, 0.485, 0.22) > 0.0 {
        return ([0.0; 3], 0.0);
    }
    let mut c = mix([72.0, 214.0, 205.0], [10.0, 138.0, 146.0], y);
    let wave = 0.80 + 0.035 * (x * 11.0 + 0.6).sin();
    if y > wave {
        c = if y < wave + 0.035 { [214.0, 250.0, 246.0] } else { [8.0, 112.0, 126.0] };
    }
    // El «más», con una sombra que lo despega del agua.
    let plus = |dy: f32| {
        let (cx, cy, long, thick) = (0.44, 0.43 + dy, 0.30, 0.105);
        tile(cx, cy, long, thick, 0.05).min(tile(cx, cy, thick, long, 0.05))
    };
    if plus(0.03) < 0.0 { c = mix(c, [4.0, 78.0, 92.0], 0.45) }
    if plus(0.0) < 0.0 { c = mix([255.0; 3], [226.0, 244.0, 246.0], y * 1.2) }
    let ball = |r: f32| (x - 0.715).hypot(y - 0.715) - r;
    if ball(0.215) < 0.0 { c = [255.0; 3] }
    if ball(0.180) < 0.0 {
        c = mix([255.0, 138.0, 108.0], [232.0, 74.0, 62.0], (y - 0.55) / 0.33);
        // Las dos costuras.
        if [0.46, 0.97].iter().any(|cx| ((x - cx).hypot(y - 0.715) - 0.185).abs() < 0.014) { c = [255.0, 240.0, 232.0] }
    }
    (c, 1.0)
}
