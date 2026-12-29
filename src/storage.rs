//! Persistencia en JSON junto al ejecutable: `avatars.json`, `progress.json`, `records.json` y,
//! si se toca algún ajuste, `settings.json`.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use serde::{Serialize, de::DeserializeOwned};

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

/// Lee un JSON. Si está dañado lo aparta como `.bak` para no perder datos del usuario.
fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    load_with(path, |s| serde_json::from_str(s))
}

fn load_with<T: Default>(path: &Path, parse: impl Fn(&str) -> serde_json::Result<T>) -> T {
    let Ok(text) = std::fs::read_to_string(path) else {
        return T::default();
    };
    parse(&text).unwrap_or_else(|e| {
        warn!("{} está dañado ({e}); se guarda copia y se empieza de cero", path.display());
        let _ = std::fs::rename(path, path.with_extension("json.bak"));
        T::default()
    })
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
        app.insert_resource(library)
            .insert_resource(load::<Records>(&dir.join("records.json")))
            .insert_resource(load::<Progress>(&dir.join("progress.json")))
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

    #[test]
    fn corrupt_file_is_kept_as_backup() {
        let p = temp("corrupt").join("avatars.json");
        std::fs::write(&p, "{ esto no es json").unwrap();
        let lib: AvatarLibrary = load(&p);
        assert_eq!(lib.avatars.len(), 16);
        assert!(p.with_extension("json.bak").exists());
    }
}
