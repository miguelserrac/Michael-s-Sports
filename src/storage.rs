//! Persistencia en JSON junto al ejecutable: `avatars.json`, `progress.json`, `records.json` y,
//! si se toca algún ajuste, `settings.json`.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use bevy::prelude::*;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::avatar::AvatarLibrary;
use crate::music::Settings;
use crate::progress::{Progress, Records};

/// La carpeta del ejecutable.
pub fn beside() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf))
}

/// Carpeta de datos: la del ejecutable o, si no se puede escribir en ella (un sitio protegido, un
/// disco de solo lectura), la del usuario. La actual, si tampoco.
pub fn data_dir() -> PathBuf {
    let own = || crate::network::private_dir().filter(|d| std::fs::create_dir_all(d).is_ok() && writable(d));
    beside().filter(|d| writable(d)).or_else(own).unwrap_or_else(|| PathBuf::from("."))
}

fn writable(dir: &Path) -> bool {
    let probe = dir.join(".michaels-plus-prueba");
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(probe);
    ok
}

type Shift = fn(&Path, &Path) -> std::io::Result<()>;

/// La carpeta de datos y lo que está pendiente en ella.
#[derive(Resource)]
struct Disk {
    dir: PathBuf,
    /// Archivos con algo dentro que no se ha podido leer ni apartar: no se escribe encima sin
    /// haberlos apartado antes.
    owed: Vec<&'static str>,
    /// Lo que no se ha podido guardar y se vuelve a intentar, y cuándo.
    late: Vec<&'static str>,
    again: f32,
    /// Cómo se renombra: las pruebas lo hacen fallar.
    shift: Shift,
}

impl Disk {
    fn new(dir: PathBuf) -> Self {
        Self { dir, owed: vec![], late: vec![], again: 0.0, shift: |a, b| std::fs::rename(a, b) }
    }

    /// Lee un JSON. Si está dañado, guarda una copia como `.bak` y rescata lo que se entienda.
    fn load<T: DeserializeOwned + Default>(&mut self, name: &'static str) -> T {
        self.load_with(name, |s| serde_json::from_str(s))
    }

    fn load_with<T: Default>(&mut self, name: &'static str, parse: impl Fn(&str) -> serde_json::Result<T>) -> T {
        let path = self.dir.join(name);
        let bytes = match insist(|| std::fs::read(&path)) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return T::default(),
            // Está, pero no se deja leer: se aparta, o el primer guardado lo borraría.
            Err(e) => {
                warn!("No se puede leer {}: {e}; se aparta y se empieza de cero", path.display());
                self.set_aside(name);
                return T::default();
            }
        };
        // Con algún carácter ilegible, lo demás sigue valiendo.
        let text = String::from_utf8_lossy(&bytes);
        let text = text.trim_start_matches('\u{feff}');
        parse(text).unwrap_or_else(|e| {
            let good = |v: &Value| parse(&v.to_string()).is_ok();
            let rest = serde_json::from_str::<Value>(text).ok().and_then(|v| parse(&rescue(v, &good).to_string()).ok());
            warn!("{} está dañado ({e}); se guarda copia y {}", path.display(), if rest.is_some() { "se aprovecha lo que se entiende" } else { "se empieza de cero" });
            self.set_aside(name);
            // Lo rescatado se guarda enseguida, aunque nadie toque nada.
            self.late.push(name);
            rest.unwrap_or_default()
        })
    }

    /// Aparta un archivo sin pisar las copias que ya hubiera. Si no se deja, queda pendiente.
    fn set_aside(&mut self, name: &'static str) -> bool {
        let path = self.dir.join(name);
        let done = match insist(|| (self.shift)(&path, &spare(&path))) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                warn!("No se puede apartar {}: {e}; no se escribe encima", path.display());
                false
            }
            _ => true,
        };
        self.owed.retain(|o| *o != name);
        if !done {
            self.owed.push(name);
        }
        done
    }

    /// Guarda lo que ha cambiado, y lo que quedó pendiente cuando toca reintentar.
    fn put<T: Serialize>(&mut self, name: &'static str, changed: bool, retry: bool, value: &T) {
        if !changed && !(retry && self.late.contains(&name)) {
            return;
        }
        let done = (!self.owed.contains(&name) || self.set_aside(name)) && save(&self.dir.join(name), value);
        self.late.retain(|l| *l != name);
        if !done {
            self.late.push(name);
        }
    }
}

/// El primer nombre libre para una copia: `.json.bak`, `.json.bak2`, `.json.bak3`…
fn spare(path: &Path) -> PathBuf {
    let mut to = path.with_extension("json.bak");
    let mut k = 2;
    while to.exists() {
        to = path.with_extension(format!("json.bak{k}"));
        k += 1;
    }
    to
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

/// Un antivirus o una copia de seguridad pueden tener el archivo cogido un momento: se insiste.
fn insist<T>(mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    for _ in 0..4 {
        match f() {
            Err(e) if e.kind() != ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(15)),
            done => return done,
        }
    }
    f()
}

/// Escribe en un temporal, espera a que esté en el disco y renombra: ni un apagón a medias deja un
/// archivo vacío.
fn save<T: Serialize>(path: &Path, value: &T) -> bool {
    let tmp = path.with_extension("json.tmp");
    let write = |s: String| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(s.as_bytes())?;
        f.sync_all()
    };
    let result = serde_json::to_string_pretty(value).map_err(std::io::Error::other).and_then(write).and_then(|_| insist(|| std::fs::rename(&tmp, path)));
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        error!("No se pudo guardar {}: {e}", path.display());
        return false;
    }
    true
}

/// Segundos entre un intento y otro de guardar lo pendiente.
const RETRY: f32 = 5.0;

/// Los ajustes guardados, sin tocar nada: hay que saber alguno antes de abrir la ventana.
pub fn peek_settings(dir: &Path) -> Settings {
    std::fs::read_to_string(dir.join("settings.json")).ok().and_then(|s| Settings::parse(s.trim_start_matches('\u{feff}')).ok()).unwrap_or_default()
}

/// Carga y guarda en la carpeta indicada; con `None` (pruebas) todo queda en memoria.
pub struct StoragePlugin(pub Option<PathBuf>);

impl Plugin for StoragePlugin {
    fn build(&self, app: &mut App) {
        let Some(dir) = &self.0 else {
            // En las pruebas no se pregunta por la música.
            app.init_resource::<AvatarLibrary>().init_resource::<Records>().init_resource::<Progress>().insert_resource(Settings { music_prompt_shown: true, ..default() });
            return;
        };
        let mut disk = Disk::new(dir.clone());
        let mut library: AvatarLibrary = disk.load("avatars.json");
        library.sanitize();
        let mut progress: Progress = disk.load("progress.json");
        progress.sanitize();
        let mut records: Records = disk.load("records.json");
        records.sanitize();
        app.insert_resource(library)
            .insert_resource(records)
            .insert_resource(progress)
            .insert_resource(disk.load_with("settings.json", Settings::parse))
            .insert_resource(disk)
            .add_systems(Last, persist);
    }
}

fn persist(mut disk: ResMut<Disk>, time: Res<Time<Real>>, library: Res<AvatarLibrary>, records: Res<Records>, progress: Res<Progress>, settings: Res<Settings>) {
    let retry = time.elapsed_secs() > disk.again;
    if retry {
        disk.again = time.elapsed_secs() + RETRY;
    }
    disk.put("settings.json", settings.is_changed() && !settings.is_added(), retry, &*settings);
    disk.put("avatars.json", library.is_changed(), retry, &*library);
    disk.put("records.json", records.is_changed(), retry, &*records);
    disk.put("progress.json", progress.is_changed(), retry, &*progress);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mplus-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        Disk::new(path.parent().unwrap().into()).load(name.leak())
    }

    /// Con el archivo cogido por otro programa no se escribe encima: en cuanto lo suelta, primero
    /// se aparta y luego se guarda. Y una copia nueva no pisa la anterior.
    #[test]
    fn a_locked_file_is_never_overwritten() {
        let d = temp("locked");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let (p, name) = (d.join("progress.json"), "progress.json");
        std::fs::write(&p, "{ lo de antes").unwrap();
        std::fs::write(d.join("progress.json.bak"), "la primera").unwrap();
        let mut disk = Disk::new(d.clone());
        disk.shift = |_, _| Err(ErrorKind::PermissionDenied.into());
        assert_eq!(disk.load::<Progress>(name), Progress::default());
        disk.put(name, true, false, &Progress::default());
        assert_eq!((std::fs::read_to_string(&p).unwrap().as_str(), disk.late.len()), ("{ lo de antes", 1));
        // Lo sueltan: no hace falta que cambie nada, vale con que toque reintentar.
        disk.shift = |a, b| std::fs::rename(a, b);
        disk.put(name, false, false, &Progress::default());
        assert_eq!(disk.late.len(), 1);
        disk.put(name, false, true, &Progress::default());
        let read = |n: &str| std::fs::read_to_string(d.join(n)).unwrap();
        assert_eq!((read("progress.json.bak").as_str(), read("progress.json.bak2").as_str()), ("la primera", "{ lo de antes"));
        assert!(serde_json::from_str::<Progress>(&read(name)).is_ok() && disk.late.is_empty() && disk.owed.is_empty());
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

    /// Unos ajustes con un dato roto conservan los demás, también la próxima vez que se abra el juego.
    #[test]
    fn rescued_settings_are_written_back() {
        let d = temp("ajustes");
        std::fs::write(d.join("settings.json"), r#"{"music_folder":"D:\\Canciones","sfx_volume":"alto"}"#).unwrap();
        let mut disk = Disk::new(d.clone());
        let s = disk.load_with("settings.json", Settings::parse);
        assert_eq!(s.music_folder.as_deref(), Some("D:\\Canciones"));
        disk.put("settings.json", false, true, &s);
        assert_eq!(Disk::new(d).load_with("settings.json", Settings::parse), s);
    }

    /// Un carácter ilegible o la marca que pone el Bloc de notas no borran el progreso.
    #[test]
    fn a_strange_character_does_not_wipe_the_file() {
        let p = temp("bytes").join("progress.json");
        std::fs::write(&p, b"\xef\xbb\xbf{\"profiles\":{\"a1\":{\"name\":\"I\xf1aki\",\"played\":9}}}").unwrap();
        assert_eq!(load::<Progress>(&p).of("a1").unwrap().played, 9);
    }

    /// Lo que está pero no se puede leer se aparta: no se pisa con uno vacío.
    #[test]
    fn what_cannot_be_read_is_set_aside() {
        let p = temp("unreadable").join("progress.json");
        std::fs::create_dir_all(p.join("dentro")).unwrap();
        assert_eq!(load::<Progress>(&p), Progress::default());
        assert!(p.with_extension("json.bak").join("dentro").exists());
        save(&p, &Progress::default());
        assert!(p.is_file() && !p.with_extension("json.tmp").exists());
    }

    /// Un número imposible en los récords no se queda ahí para siempre.
    #[test]
    fn impossible_records_are_dropped() {
        use crate::catalog::ActivityId;
        let p = temp("inf").join("records.json");
        std::fs::write(&p, r#"{"marks":{"bolos-10":{"name":"Ana","value":1e300},"golf":{"name":"Leo","value":3.0}}}"#).unwrap();
        let mut r: Records = load(&p);
        r.sanitize();
        assert!(r.best(ActivityId::TenFrames).is_none() && r.best(ActivityId::Golf).is_some());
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
