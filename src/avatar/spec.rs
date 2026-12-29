//! Datos de un avatar: índices a paletas y estilos. Es lo que viaja por la red y se
//! guarda en `avatars.json`.

use bevy::prelude::*;
use rand::Rng;
use serde::{Deserialize, Serialize};

pub const NAME_MAX: usize = 12;
/// Tope de avatares guardados, para que un móvil no pueda llenar el disco.
pub const LIBRARY_MAX: usize = 60;

pub const SKINS: [u32; 6] = [0xffe3cc, 0xfbcfa4, 0xe9b07f, 0xc98a58, 0x99603a, 0x6b4129];
pub const HAIR_COLORS: [u32; 8] = [
    0x2b2320, 0x5a3a26, 0x8f5a2f, 0xd9a24a, 0xf3d98b, 0xc7502e, 0xb9bcc4, 0xf28ac0,
];
pub const OUTFITS: [u32; 13] = [
    0x2f9bff, 0xf5464f, 0x35c065, 0xffc928, 0x9b5cf0, 0xff8a2a, 0x1fc8c0, 0xff6fb5, 0x3d4a66,
    0xf7f7fa, 0x8a5a3c, 0xa6e04a, 0xaec3d6,
];

/// Camisetas con dibujo de Emparejados: sus seis colores y la negra con «?». Es ropa interna,
/// numerada desde `TEE`: ni sale en el probador, ni se guarda, ni se cuenta a los móviles.
pub const TEE: u8 = 200;
pub const TEES: [u32; 7] = [0x2f9bff, 0xf5464f, 0x35c065, 0xffc928, 0x9b5cf0, 0xc3dcf2, 0x20212a];

/// Color principal de una ropa, sea del probador o interna.
pub fn dye(outfit: u8) -> u32 {
    if outfit >= TEE { TEES[(outfit - TEE) as usize % TEES.len()] } else { OUTFITS[outfit as usize] }
}

/// Iris: marrón, azul, verde, avellana, gris, ámbar, negro y violeta.
pub const EYE_COLORS: [u32; 8] = [0x7b4a2a, 0x2f7fd0, 0x3d9a5a, 0x8a7a3a, 0x7d8b9c, 0xd08a24, 0x2e2630, 0x7a4fd0];

/// Los nuevos van al final: el número es lo que se guarda en `avatars.json`.
pub const HAIR_NAMES: [&str; 17] = [
    "Calvo", "Corto clásico", "Flequillo moderno", "Despeinado", "Rizos", "Largo liso", "Coletas dobles", "Moño", "Cresta",
    "Tupé", "Media melena", "Coleta alta", "Afro", "Melena ondulada", "Pañuelo", "Gorro de lana", "Rapado",
];
pub const EYE_NAMES: [&str; 6] = ["Redondos", "Ovalados", "Grandes", "Risueños", "Con sueño", "Brillantes"];
pub const BROW_NAMES: [&str; 5] = ["Suaves", "Rectas", "Decididas", "Preocupadas", "Pobladas"];
pub const NOSE_NAMES: [&str; 4] = ["Botón", "Redonda", "Larga", "Chata"];
pub const MOUTH_NAMES: [&str; 6] = ["Sonrisa", "Risa", "Pícara", "Serena", "Sorpresa", "Dientes"];
pub const HAT_NAMES: [&str; 10] = ["Nada", "Chistera", "Gorra", "Corona", "Gafas", "Lazo", "Auriculares", "Gafas de sol", "Sombrero de paja", "Diadema"];
pub const DETAIL_NAMES: [&str; 8] = ["Ninguno", "Pecas", "Colorete", "Bigote", "Barba corta", "Perilla", "Lunar", "Pecas y colorete"];
/// Decide el cuerpo, las pestañas y el bono «Chicos/Chicas» de Trío de colores.
pub const BODY_NAMES: [&str; 2] = ["Chico", "Chica"];
/// Qué se lleva de cintura para abajo. «A juego» lo decide el color de ropa. Las dos últimas,
/// solo para Chica: por eso van al final.
pub const CUT_NAMES: [&str; 5] = ["A juego", "Pantalón largo", "Pantalón corto", "Falda", "Vestido"];
/// Las prendas que puede llevar un Chico: las primeras de `CUT_NAMES`.
pub const BOY_CUTS: usize = 3;
pub const HEIGHT_NAMES: [&str; 5] = ["Muy bajito", "Bajito", "Normal", "Alto", "Altísimo"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AvatarSpec {
    pub id: String,
    pub name: String,
    pub skin: u8,
    pub hair: u8,
    pub hair_color: u8,
    pub eyes: u8,
    pub brows: u8,
    pub nose: u8,
    pub mouth: u8,
    pub hat: u8,
    pub outfit: u8,
    pub height: u8,
    pub eye_color: u8,
    pub detail: u8,
    pub body: u8,
    pub cut: u8,
}

impl Default for AvatarSpec {
    fn default() -> Self {
        Self::preset("", "Jugador", [1, 1, 1, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0])
    }
}

/// Rasgos editables, en el orden en que los muestra el Estudio.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Body,
    Skin,
    Hair,
    HairColor,
    Eyes,
    EyeColor,
    Brows,
    Nose,
    Mouth,
    Detail,
    Hat,
    Outfit,
    Cut,
    Height,
}

/// Un número por rasgo, en el orden de `Field::ALL`.
pub type Look = [u8; Field::ALL.len()];

impl Field {
    pub const ALL: [Field; 14] = [
        Field::Body, Field::Skin, Field::Hair, Field::HairColor, Field::Eyes, Field::EyeColor, Field::Brows,
        Field::Nose, Field::Mouth, Field::Detail, Field::Hat, Field::Outfit, Field::Cut, Field::Height,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Field::Body => "Sexo",
            Field::Skin => "Piel",
            Field::Hair => "Peinado",
            Field::HairColor => "Color de pelo",
            Field::Eyes => "Ojos",
            Field::EyeColor => "Color de ojos",
            Field::Brows => "Cejas",
            Field::Nose => "Nariz",
            Field::Mouth => "Boca",
            Field::Detail => "Detalles",
            Field::Hat => "Complemento",
            Field::Outfit => "Ropa",
            Field::Cut => "Prenda",
            Field::Height => "Altura",
        }
    }

    pub fn count(self) -> usize {
        match self {
            Field::Body => BODY_NAMES.len(),
            Field::Detail => DETAIL_NAMES.len(),
            Field::EyeColor => EYE_COLORS.len(),
            Field::Skin => SKINS.len(),
            Field::Hair => HAIR_NAMES.len(),
            Field::HairColor => HAIR_COLORS.len(),
            Field::Eyes => EYE_NAMES.len(),
            Field::Brows => BROW_NAMES.len(),
            Field::Nose => NOSE_NAMES.len(),
            Field::Mouth => MOUTH_NAMES.len(),
            Field::Hat => HAT_NAMES.len(),
            Field::Outfit => OUTFITS.len(),
            Field::Cut => CUT_NAMES.len(),
            Field::Height => HEIGHT_NAMES.len(),
        }
    }

    pub fn names(self) -> Option<&'static [&'static str]> {
        Some(match self {
            Field::Body => &BODY_NAMES,
            Field::Detail => &DETAIL_NAMES,
            Field::Hair => &HAIR_NAMES,
            Field::Eyes => &EYE_NAMES,
            Field::Brows => &BROW_NAMES,
            Field::Nose => &NOSE_NAMES,
            Field::Mouth => &MOUTH_NAMES,
            Field::Hat => &HAT_NAMES,
            Field::Cut => &CUT_NAMES,
            Field::Height => &HEIGHT_NAMES,
            Field::Skin | Field::HairColor | Field::EyeColor | Field::Outfit => return None,
        })
    }

    pub fn palette(self) -> Option<&'static [u32]> {
        Some(match self {
            Field::Skin => &SKINS,
            Field::HairColor => &HAIR_COLORS,
            Field::EyeColor => &EYE_COLORS,
            Field::Outfit => &OUTFITS,
            _ => return None,
        })
    }
}

impl AvatarSpec {
    /// `look`: piel, pelo, color de pelo, ojos, cejas, nariz, boca, complemento, ropa, altura,
    /// color de ojos, detalles, sexo y prenda.
    pub fn preset(id: &str, name: &str, look: Look) -> Self {
        let [skin, hair, hair_color, eyes, brows, nose, mouth, hat, outfit, height, eye_color, detail, body, cut] = look;
        Self {
            id: id.into(),
            name: name.into(),
            skin, hair, hair_color, eyes, brows, nose, mouth, hat, outfit, height, eye_color, detail, body, cut,
        }
    }

    pub fn is_girl(&self) -> bool {
        self.body == 1
    }

    pub fn random(rng: &mut impl Rng) -> Self {
        let body = rng.random_range(0..BODY_NAMES.len()) as u8;
        Self::random_as(rng, body)
    }

    /// Al azar, pero Chico o Chica según se pida y con rasgos que casen entre sí.
    pub fn random_as(rng: &mut impl Rng, body: u8) -> Self {
        let mut a = Self { body, ..Self::default() };
        for f in Field::ALL.into_iter().filter(|f| *f != Field::Body) {
            *a.field_mut(f) = rng.random_range(0..a.choices(f)) as u8;
        }
        // Sin barba en ellas, y la mitad de las veces sin nada en la cabeza.
        if a.is_girl() && matches!(a.detail, 3..=5) {
            a.detail -= 3;
        }
        if rng.random_bool(0.4) {
            a.hat = 0;
        }
        a
    }

    /// Opciones de un rasgo para este avatar: las prendas dependen del sexo.
    pub fn choices(&self, f: Field) -> usize {
        if f == Field::Cut && !self.is_girl() { BOY_CUTS } else { f.count() }
    }

    pub fn field(&self, f: Field) -> u8 {
        match f {
            Field::Body => self.body,
            Field::Detail => self.detail,
            Field::EyeColor => self.eye_color,
            Field::Skin => self.skin,
            Field::Hair => self.hair,
            Field::HairColor => self.hair_color,
            Field::Eyes => self.eyes,
            Field::Brows => self.brows,
            Field::Nose => self.nose,
            Field::Mouth => self.mouth,
            Field::Hat => self.hat,
            Field::Outfit => self.outfit,
            Field::Cut => self.cut,
            Field::Height => self.height,
        }
    }

    pub fn field_mut(&mut self, f: Field) -> &mut u8 {
        match f {
            Field::Body => &mut self.body,
            Field::Detail => &mut self.detail,
            Field::EyeColor => &mut self.eye_color,
            Field::Skin => &mut self.skin,
            Field::Hair => &mut self.hair,
            Field::HairColor => &mut self.hair_color,
            Field::Eyes => &mut self.eyes,
            Field::Brows => &mut self.brows,
            Field::Nose => &mut self.nose,
            Field::Mouth => &mut self.mouth,
            Field::Hat => &mut self.hat,
            Field::Outfit => &mut self.outfit,
            Field::Cut => &mut self.cut,
            Field::Height => &mut self.height,
        }
    }

    /// Avanza o retrocede un rasgo dando la vuelta al llegar al final.
    pub fn step(&mut self, f: Field, delta: i32) {
        let n = self.choices(f) as i32;
        self.set(f, (self.field(f) as i32 + delta).rem_euclid(n) as u8);
    }

    /// Elige una opción concreta. Al cambiar de sexo, una prenda que no toca vuelve a «A juego».
    pub fn set(&mut self, f: Field, v: u8) {
        *self.field_mut(f) = v;
        if self.cut as usize >= self.choices(Field::Cut) {
            self.cut = 0;
        }
    }

    /// Deja el avatar en un estado siempre dibujable, venga de donde venga.
    pub fn sanitize(&mut self) {
        for f in Field::ALL {
            let max = f.count() as u8 - 1;
            let v = self.field_mut(f);
            *v = (*v).min(max);
        }
        self.set(Field::Body, self.body);
        self.name = clean_name(&self.name);
        if self.name.is_empty() {
            self.name = "Jugador".into();
        }
        self.id.retain(|c| c.is_ascii_alphanumeric() || c == '-');
        self.id.truncate(40);
    }

    /// Clave de aspecto: dos avatares con la misma clave se ven igual.
    pub fn look_key(&self) -> Look {
        Field::ALL.map(|f| self.field(f))
    }

    pub fn scale(&self) -> f32 {
        0.84 + 0.08 * self.height as f32
    }

    /// Michael, el anfitrión. No aparece en la biblioteca.
    pub fn michael() -> Self {
        Self::preset("michael", "Michael", [1, 2, 1, 1, 0, 1, 1, 1, 4, 3, 0, 0, 0, 0])
    }

    /// Personaje fijo del juego: los campeones de cada deporte. `k`: aspecto de partida.
    pub fn guest(slug: &str, name: &str, k: usize) -> Self {
        let all = presets();
        Self { id: format!("guest-{slug}"), name: name.into(), height: 3, ..all[k % all.len()].clone() }
    }

    pub fn is_michael(&self) -> bool {
        self.id == "michael"
    }
}

/// Solo caracteres que la fuente incluida sabe dibujar.
pub fn clean_name(raw: &str) -> String {
    let ok = |c: &char| {
        c.is_ascii_alphanumeric() || " .-_'!áéíóúüñçàèòïÁÉÍÓÚÜÑÇÀÈÒ".contains(*c)
    };
    let s: String = raw.chars().filter(ok).collect();
    s.trim_start().chars().take(NAME_MAX).collect::<String>().trim_end().to_string()
}

#[derive(Resource, Clone, Debug, Serialize, Deserialize)]
pub struct AvatarLibrary {
    pub avatars: Vec<AvatarSpec>,
    /// Con qué reparto de fábrica se guardó. Los archivos de antes no lo llevan.
    #[serde(default)]
    pub cast: u32,
}

/// Versión de `presets`: al subirla, las bibliotecas guardadas reciben los personajes nuevos.
const CAST: u32 = 3;

/// Los de fábrica del reparto 2, para saber cuáles ha retocado su dueño: esos se respetan.
const CAST_2: [[u8; 13]; 16] = [
    [1, 3, 1, 0, 2, 1, 1, 0, 0, 2, 2, 1, 0], [2, 7, 6, 1, 0, 1, 0, 4, 4, 0, 0, 2, 1],
    [4, 8, 5, 2, 2, 0, 5, 0, 5, 3, 5, 0, 0], [0, 13, 7, 5, 0, 0, 1, 5, 6, 2, 7, 7, 1],
    [3, 1, 0, 1, 4, 2, 2, 2, 1, 4, 0, 4, 0], [5, 12, 0, 2, 0, 3, 5, 9, 3, 1, 0, 0, 1],
    [1, 9, 3, 1, 4, 1, 3, 3, 2, 1, 1, 3, 0], [2, 6, 2, 0, 1, 0, 1, 6, 7, 3, 3, 1, 1],
    [2, 9, 1, 0, 2, 2, 2, 7, 11, 3, 3, 5, 0], [3, 11, 0, 5, 0, 0, 5, 0, 8, 3, 5, 0, 1],
    [0, 0, 6, 4, 4, 2, 3, 4, 10, 4, 4, 3, 0], [1, 10, 2, 2, 0, 0, 0, 0, 9, 2, 2, 1, 1],
    [4, 16, 0, 1, 1, 3, 0, 0, 2, 3, 6, 4, 0], [0, 5, 4, 0, 2, 0, 1, 8, 0, 1, 1, 0, 1],
    [5, 15, 0, 0, 0, 1, 5, 0, 5, 2, 0, 0, 0], [2, 14, 1, 5, 2, 0, 2, 0, 1, 2, 0, 6, 1],
];

impl Default for AvatarLibrary {
    fn default() -> Self {
        Self { avatars: presets(), cast: CAST }
    }
}

impl AvatarLibrary {
    /// Inserta o actualiza por `id`. Devuelve `false` si la biblioteca está llena.
    pub fn upsert(&mut self, spec: AvatarSpec) -> bool {
        if let Some(a) = self.avatars.iter_mut().find(|a| a.id == spec.id) {
            *a = spec;
        } else if self.avatars.len() < LIBRARY_MAX {
            self.avatars.push(spec);
        } else {
            return false;
        }
        true
    }

    /// Repara un archivo editado a mano: valores fuera de rango, ids repetidos o lista vacía.
    pub fn sanitize(&mut self) {
        let mut seen = std::collections::HashSet::new();
        for a in &mut self.avatars {
            a.sanitize();
        }
        self.avatars.retain(|a| !a.id.is_empty() && seen.insert(a.id.clone()));
        self.avatars.truncate(LIBRARY_MAX);
        if self.avatars.is_empty() {
            *self = Self::default();
        }
        if self.cast < CAST {
            self.update_cast();
        }
    }

    /// Una biblioteca de la versión anterior: los de fábrica que nadie ha tocado estrenan
    /// aspecto y se suman los nuevos. Los avatares de cada cual no cambian.
    fn update_cast(&mut self) {
        let from = std::mem::replace(&mut self.cast, CAST);
        for (new, look) in presets().into_iter().zip(CAST_2) {
            let room = self.avatars.len() < LIBRARY_MAX;
            // Del reparto 2 se sabe cómo era cada uno; de los de antes, solo su nombre.
            let [skin, hair, hair_color, eyes, brows, nose, mouth, hat, outfit, height, eye_color, detail, body] = look;
            let was = AvatarSpec::preset(&new.id, &new.name, [skin, hair, hair_color, eyes, brows, nose, mouth, hat, outfit, height, eye_color, detail, body, 0]);
            match self.avatars.iter_mut().find(|a| a.id == new.id) {
                Some(old) if old.name == new.name && (from < 2 || *old == was) => *old = new,
                Some(_) => {}
                // Quien borró uno del reparto 2 no lo quiere de vuelta.
                None if room && from < 2 => self.avatars.push(new),
                None => {}
            }
        }
    }

    /// Primer avatar que no esté ya en uso.
    pub fn first_free(&self, used: &[String]) -> AvatarSpec {
        self.avatars
            .iter()
            .find(|a| !used.contains(&a.id))
            .cloned()
            // Con la biblioteca agotada se tira de los de fábrica: nadie va repetido.
            .or_else(|| presets().into_iter().find(|a| !used.contains(&a.id)))
            .or(self.avatars.first().cloned())
            .unwrap_or_default()
    }
}

/// Reparto de fábrica: ocho chicos y ocho chicas, con todos los peinados y todas las prendas.
pub fn presets() -> Vec<AvatarSpec> {
    [
        ("Paquito", [1, 3, 1, 0, 2, 1, 1, 0, 0, 2, 2, 1, 0, 0]),
        ("Croqueta", [2, 7, 6, 1, 0, 1, 0, 4, 4, 0, 0, 2, 1, 3]),
        ("Turbo", [4, 8, 5, 2, 2, 0, 5, 0, 5, 3, 5, 0, 0, 0]),
        ("Lola Mento", [0, 13, 7, 5, 0, 0, 1, 5, 6, 2, 7, 7, 1, 4]),
        ("Capi Churro", [3, 1, 0, 1, 4, 2, 2, 2, 1, 4, 0, 4, 0, 1]),
        ("Rizos", [5, 12, 0, 2, 0, 3, 5, 9, 3, 1, 0, 0, 1, 4]),
        ("Rey Gazpacho", [1, 9, 3, 1, 4, 1, 3, 3, 2, 1, 1, 3, 0, 0]),
        ("DJ Tortilla", [2, 6, 2, 0, 1, 0, 1, 6, 7, 3, 3, 1, 1, 3]),
        ("Don Picante", [2, 9, 1, 0, 2, 2, 2, 7, 11, 3, 3, 5, 0, 0]),
        ("Vega", [3, 11, 0, 5, 0, 0, 5, 0, 8, 3, 5, 0, 1, 1]),
        ("Tío Fideo", [0, 0, 6, 4, 4, 2, 3, 4, 10, 4, 4, 3, 0, 0]),
        ("Martina", [1, 10, 2, 2, 0, 0, 0, 0, 9, 2, 2, 1, 1, 3]),
        ("Bruno", [4, 16, 0, 1, 1, 3, 0, 0, 2, 3, 6, 4, 0, 1]),
        ("Greta", [0, 5, 4, 0, 2, 0, 1, 8, 12, 1, 1, 0, 1, 4]),
        ("Leo Polar", [5, 15, 0, 0, 0, 1, 5, 0, 5, 2, 0, 0, 0, 2]),
        ("Carmina", [2, 14, 1, 5, 2, 0, 2, 0, 1, 2, 0, 6, 1, 4]),
    ]
    .iter()
    .enumerate()
    .map(|(i, (name, look))| AvatarSpec::preset(&format!("pre-{}", i + 1), name, *look))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_sixteen_valid_and_balanced() {
        let p = presets();
        assert_eq!(p.len(), 16);
        assert_eq!(p.iter().filter(|a| a.is_girl()).count(), 8);
        let looks: std::collections::HashSet<_> = p.iter().map(AvatarSpec::look_key).collect();
        assert_eq!(looks.len(), 16);
        for a in &p {
            let mut b = a.clone();
            b.sanitize();
            assert_eq!(&b, a, "el predefinido {} no es válido", a.name);
        }
        let mut lib = AvatarLibrary::default();
        lib.sanitize();
        assert_eq!(lib.avatars.len(), 16);
    }

    #[test]
    fn sanitize_fixes_hostile_values() {
        let mut a = AvatarSpec {
            id: "../../etc/passwd".into(),
            name: "  <script>alert(1)</script>ñandú".into(),
            skin: 200, hair: 255, hat: 99,
            ..default()
        };
        a.sanitize();
        assert!(!a.name.contains('<') && a.name.chars().count() <= NAME_MAX);
        assert!(!a.id.contains('/') && !a.id.contains('.'));
        assert!((a.skin as usize) < SKINS.len() && (a.hair as usize) < HAIR_NAMES.len());
        a.name = "😀😀".into();
        a.sanitize();
        assert_eq!(a.name, "Jugador");
        assert_eq!(clean_name(" Íñigo Ñu "), "Íñigo Ñu");
        assert_eq!(clean_name("Begoña"), "Begoña");
    }

    #[test]
    fn step_wraps_around() {
        let mut a = AvatarSpec::default();
        for f in Field::ALL {
            let start = a.field(f);
            (0..a.choices(f)).for_each(|_| a.step(f, 1));
            assert_eq!(a.field(f), start);
            a.step(f, -1);
            a.step(f, 1);
            assert_eq!(a.field(f), start);
        }
    }

    #[test]
    fn json_roundtrip_and_missing_fields() {
        let a = presets().remove(3);
        let s = serde_json::to_string(&a).unwrap();
        assert_eq!(serde_json::from_str::<AvatarSpec>(&s).unwrap(), a);
        let partial: AvatarSpec = serde_json::from_str(r#"{"id":"x","name":"Ana"}"#).unwrap();
        assert_eq!(partial.name, "Ana");
        // Un avatar guardado antes de que hubiera color de ojos, detalles y estilo base.
        let old: AvatarSpec = serde_json::from_str(r#"{"id":"m-1","name":"Eva","skin":2,"hair":8,"hat":6,"height":4}"#).unwrap();
        assert_eq!((old.hair, old.hat, old.eye_color, old.detail, old.body), (8, 6, 0, 0, 0));
    }

    #[test]
    fn old_libraries_get_the_new_cast_once() {
        let old = r#"{"avatars":[{"id":"pre-1","name":"Paquito","hair":1},{"id":"pre-2","name":"Mi yaya"},{"id":"m-1","name":"Eva","hair":4}]}"#;
        let mut lib: AvatarLibrary = serde_json::from_str(old).unwrap();
        lib.sanitize();
        assert_eq!(lib.avatars.len(), 17);
        assert_eq!(lib.avatars[0], presets()[0]);
        assert_eq!((lib.avatars[1].name.as_str(), lib.avatars[2].hair), ("Mi yaya", 4), "lo de cada cual no se toca");
        lib.avatars.retain(|a| a.id != "pre-9");
        lib.sanitize();
        assert_eq!(lib.avatars.len(), 16, "lo borrado después no vuelve");
    }

    /// Un `avatars.json` de la 2.0 tal cual, sin prenda, y otro de la 2.1 con ella.
    #[test]
    fn files_from_every_version_load() {
        let v20 = r#"{
  "avatars": [
    {"id":"pre-4","name":"Lola Mento","skin":0,"hair":13,"hair_color":7,"eyes":5,"brows":0,"nose":0,"mouth":1,"hat":5,"outfit":6,"height":2,"eye_color":7,"detail":7,"body":1},
    {"id":"pre-1","name":"Paquito","skin":4,"hair":3,"hair_color":1,"eyes":0,"brows":2,"nose":1,"mouth":1,"hat":0,"outfit":0,"height":2,"eye_color":2,"detail":1,"body":0},
    {"id":"m-7","name":"Mi prima","skin":2,"hair":5,"hair_color":4,"eyes":2,"brows":0,"nose":0,"mouth":0,"hat":0,"outfit":7,"height":1,"eye_color":1,"detail":0,"body":1},
    {"id":"m-8","name":"Primo","skin":2,"hair":99,"hair_color":4,"eyes":2,"brows":0,"nose":0,"mouth":0,"hat":0,"outfit":200,"height":1}
  ],
  "cast": 2
}"#;
        let mut lib: AvatarLibrary = serde_json::from_str(v20).unwrap();
        lib.sanitize();
        assert_eq!((lib.cast, lib.avatars.len()), (CAST, 4), "lo borrado no vuelve");
        assert_eq!(lib.avatars[0], presets()[3], "nadie lo tocó: estrena aspecto");
        assert_eq!((lib.avatars[1].skin, lib.avatars[1].cut), (4, 0), "un retoque de su dueño se respeta");
        assert_eq!((lib.avatars[2].body, lib.avatars[2].outfit, lib.avatars[2].cut), (1, 7, 0));
        assert_eq!((lib.avatars[3].hair as usize, lib.avatars[3].outfit as usize, lib.avatars[3].body), (HAIR_NAMES.len() - 1, OUTFITS.len() - 1, 0));

        let v21 = r#"{"avatars":[
    {"id":"m-1","name":"Eva","skin":2,"hair":5,"outfit":6,"body":1,"cut":3},
    {"id":"m-2","name":"Iván","skin":2,"hair":1,"outfit":6,"body":0,"cut":4},
    {"id":"m-3","name":"Raro","body":9,"cut":77,"futuro":true}
  ],"cast":3}"#;
        let mut lib: AvatarLibrary = serde_json::from_str(v21).unwrap();
        lib.sanitize();
        let looks: Vec<_> = lib.avatars.iter().map(|a| (a.body, a.cut)).collect();
        assert_eq!(looks, [(1, 3), (0, 0), (1, 4)]);
        let again: AvatarLibrary = serde_json::from_str(&serde_json::to_string(&lib).unwrap()).unwrap();
        assert_eq!(again.avatars, lib.avatars);
    }

    #[test]
    fn garments_follow_the_sex() {
        let mut a = AvatarSpec { body: 1, cut: 4, ..default() };
        a.step(Field::Body, 1);
        assert_eq!((a.body, a.cut), (0, 0), "un Chico no hereda el vestido");
        let seen: std::collections::HashSet<u8> = (0..9).map(|_| { a.step(Field::Cut, 1); a.cut }).collect();
        assert_eq!(seen.len(), BOY_CUTS);
        let mut rng = rand::rng();
        for _ in 0..300 {
            let r = AvatarSpec::random(&mut rng);
            let mut s = r.clone();
            s.sanitize();
            assert_eq!(r.look_key(), s.look_key());
            assert!(!(r.is_girl() && matches!(r.detail, 3..=5)));
        }
        assert_eq!(Field::ALL[0].label(), "Sexo");
    }

    #[test]
    fn creator_has_the_promised_choices() {
        assert!(HAIR_NAMES.len() >= 15 && EYE_COLORS.len() == 8 && BODY_NAMES == ["Chico", "Chica"]);
    }

    #[test]
    fn library_upsert_and_free() {
        let mut lib = AvatarLibrary::default();
        let mut a = lib.avatars[0].clone();
        a.name = "Nuevo".into();
        assert!(lib.upsert(a));
        assert_eq!(lib.avatars.len(), 16);
        assert_eq!(lib.avatars[0].name, "Nuevo");
        let used = vec![lib.avatars[0].id.clone()];
        assert_eq!(lib.first_free(&used).id, "pre-2");
        for i in 0..200 {
            lib.upsert(AvatarSpec { id: format!("m-{i}"), ..default() });
        }
        assert_eq!(lib.avatars.len(), LIBRARY_MAX);
    }
}
