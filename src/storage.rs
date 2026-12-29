//! Persistencia en JSON junto al ejecutable: `avatars.json`, `progress.json`, `records.json` y,
//! si se toca algún ajuste, `settings.json`.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::avatar::AvatarLibrary;
use crate::music::Settings;
use crate::progress::{Progress, Records};

/// Carpeta de datos: la del ejecutable, o la actual si no se puede escribir en ella.
pub fn data_dir() -> PathBuf {
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    match exe {
        Some(dir) if writable(&dir) => dir,
        _ => PathBuf::from("."),
    }
}

fn writable(dir: &Path) -> bool {
    let probe = dir.join(".michaels-plus-prueba");
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(probe);
    ok
}

/// Lee un JSON. Si está dañado, guarda una copia como `.bak` y rescata lo que se entienda.
fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    load_with(path, |s| serde_json::from_str(s))
}

fn load_with<T: Default>(path: &Path, parse: impl Fn(&str) -> serde_json::Result<T>) -> T {
    let Ok(text) = std::fs::read_to_string(path) else {
        return T::default();
    };
    parse(&text).unwrap_or_else(|e| {
        let _ = std::fs::write(path.with_extension("json.bak"), &text);
        let good = |v: &Value| parse(&v.to_string()).is_ok();
        let rest = serde_json::from_str::<Value>(&text).ok().and_then(|v| parse(&rescue(v, &good).to_string()).ok());
        warn!("{} está dañado ({e}); se guarda copia y {}", path.display(), if rest.is_some() { "se aprovecha lo que se entiende" } else { "se empieza de cero" });
        rest.unwrap_or_else(|| {
            let _ = std::fs::remove_file(path);
            T::default()
        })
    })
}

/// Lo que se puede leer de un JSON: quita solo los datos que no encajan, por dentro, y deja el
/// resto. Un campo estropeado no se lleva por delante el progreso de toda la casa.
fn rescue(v: Value, good: &dyn Fn(&Value) -> bool) -> Value {
    if good(&v) {
        return v;
    }
    match v {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, child) in map {
                let alone = |c: &Value| good(&Value::Object([(k.clone(), c.clone())].into_iter().collect()));
                let child = rescue(child, &alone);
                if alone(&child) {
                    out.insert(k, child);
                }
            }
            Value::Object(out)
        }
        Value::Array(list) => {
            let alone = |c: &Value| good(&Value::Array(vec![c.clone()]));
            Value::Array(list.into_iter().map(|c| rescue(c, &alone)).filter(|c| alone(c)).collect())
        }
        other => other,
    }
}

/// Escribe en un temporal y renombra, para no dejar archivos a medias.
fn save<T: Serialize>(path: &Path, value: &T) {
    let tmp = path.with_extension("json.tmp");
    let result = serde_json::to_string_pretty(value)
        .map_err(std::io::Error::other)
        .and_then(|s| std::fs::write(&tmp, s))
        .and_then(|_| std::fs::rename(&tmp, path));
    if let Err(e) = result {
        error!("No se pudo guardar {}: {e}", path.display());
    }
}

#[derive(Resource)]
struct DataDir(PathBuf);

/// Carga y guarda en la carpeta indicada; con `None` (pruebas) todo queda en memoria.
pub struct StoragePlugin(pub Option<PathBuf>);

impl Plugin for StoragePlugin {
    fn build(&self, app: &mut App) {
        let Some(dir) = &self.0 else {
            // En las pruebas no se pregunta por la música.
            app.init_resource::<AvatarLibrary>().init_resource::<Records>().init_resource::<Progress>().insert_resource(Settings { music_prompt_shown: true, ..default() });
            return;
        };
        let mut library: AvatarLibrary = load(&dir.join("avatars.json"));
        library.sanitize();
        let mut progress: Progress = load(&dir.join("progress.json"));
        progress.sanitize();
        app.insert_resource(library)
            .insert_resource(load::<Records>(&dir.join("records.json")))
            .insert_resource(progress)
            .insert_resource(load_with(&dir.join("settings.json"), Settings::parse))
            .insert_resource(DataDir(dir.clone()))
            .add_systems(Last, persist);
    }
}

fn persist(dir: Res<DataDir>, library: Res<AvatarLibrary>, records: Res<Records>, progress: Res<Progress>, settings: Res<Settings>) {
    if settings.is_changed() && !settings.is_added() {
        save(&dir.0.join("settings.json"), &*settings);
    }
    if library.is_changed() {
        save(&dir.0.join("avatars.json"), &*library);
    }
    if records.is_changed() {
        save(&dir.0.join("records.json"), &*records);
    }
    if progress.is_changed() {
        save(&dir.0.join("progress.json"), &*progress);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mplus-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn records_roundtrip() {
        use crate::catalog::ActivityId;
        let p = temp("records").join("records.json");
        let mut r = Records::default();
        assert!(r.mark(ActivityId::TenFrames, "Ana", 120.0));
        assert!(!r.mark(ActivityId::TenFrames, "Leo", 90.0));
        save(&p, &r);
        assert_eq!(load::<Records>(&p), r);
        // Campos que faltan o que sobran no estropean nada.
        std::fs::write(&p, r#"{"de_otra_version":3}"#).unwrap();
        assert_eq!(load::<Records>(&p), Records::default());
    }

    /// Los archivos de versiones anteriores, sin los campos nuevos, se leen igual.
    #[test]
    fn older_files_still_work() {
        use crate::catalog::ActivityId;
        let d = temp("older");
        std::fs::write(d.join("records.json"), r#"{"marks":{"bolos-10":{"name":"Ana","value":187.0}}}"#).unwrap();
        let r: Records = load(&d.join("records.json"));
        let b = r.best(ActivityId::TenFrames).unwrap();
        assert_eq!((b.name.as_str(), b.value, b.when), ("Ana", 187.0, 0));
        std::fs::write(d.join("progress.json"), r#"{"profiles":{"a1":{"name":"Ana","played":4,"won":2,"skill":{"bolos":[100.0,180.5]},"badges":["bolos-10/0"],"totals":{},"medals":{},"sights":[]}}}"#).unwrap();
        let p: Progress = load(&d.join("progress.json"));
        let me = p.of("a1").unwrap();
        assert_eq!((me.played, me.skill["bolos"][1], me.bests.len(), me.fitness.len()), (4, 180.5, 0, 0));
        assert!(!d.join("progress.json.bak").exists());
    }

    /// Un dato roto se lleva ese dato, no el progreso de todos.
    #[test]
    fn a_broken_field_does_not_take_the_rest_with_it() {
        let p = temp("rescue").join("progress.json");
        std::fs::write(&p, r#"{"profiles":{"a1":{"name":"Ana","played":"muchas","won":2,"skill":{"bolos":[100.0,null,300.0],"tenis":7}},"b2":{"name":"Leo","played":3},"c3":12}}"#).unwrap();
        let got: Progress = load(&p);
        let ana = got.of("a1").unwrap();
        assert_eq!((ana.name.as_str(), ana.played, ana.won, ana.skill["bolos"].as_slice()), ("Ana", 0, 2, &[100.0, 300.0][..]));
        assert!(!ana.skill.contains_key("tenis") && !got.profiles.contains_key("c3"));
        assert_eq!(got.of("b2").unwrap().played, 3);
        assert!(p.with_extension("json.bak").exists());
    }

    #[test]
    fn corrupt_file_is_kept_as_backup() {
        let p = temp("corrupt").join("avatars.json");
        std::fs::write(&p, "{ esto no es json").unwrap();
        let lib: AvatarLibrary = load(&p);
        assert_eq!(lib.avatars.len(), 16);
        assert!(p.with_extension("json.bak").exists());
    }
}
