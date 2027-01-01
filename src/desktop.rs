//! Lo que el juego necesita del PC de la tele: una sola copia abierta, pantalla completa recordada,
//! que Windows no apague la pantalla con móviles conectados y, si algo falla, decir dónde está el
//! registro.

use std::fs::{File, TryLockError};
use std::io::{Read, Seek, SeekFrom};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use bevy::ecs::system::NonSendMarker;
use bevy::log::tracing_subscriber::{self, Layer};
use bevy::log::BoxedLayer;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, WindowMode};

use crate::music::Settings;
use crate::state::Seats;
use crate::storage;

const LOG: &str = "michaels-plus.log";
const OLD_LOG: &str = "michaels-plus.anterior.log";
/// Última línea del registro de una partida que acabó bien.
const GOODBYE: &str = "Hasta la próxima.";
/// Lo que se espera a que acabe de cerrarse la copia de antes: abrir el juego justo después de
/// cerrarlo no es tenerlo dos veces.
const PATIENCE: Duration = Duration::from_millis(2500);

/// Mientras vive, no se abre otra copia. El sistema suelta el candado aunque el juego se caiga.
pub struct Only(#[allow(dead_code)] Option<File>);

/// Coge el candado de la carpeta del usuario, que es la misma para todas las copias del juego.
/// `None`: ya hay otra abierta. Si no se puede saber, se juega igual.
fn only(path: &Path, patience: Duration) -> Option<Only> {
    let file = path.parent().and_then(|d| std::fs::create_dir_all(d).ok()).and_then(|_| File::options().create(true).truncate(false).write(true).open(path).ok());
    let Some(file) = file else { return Some(Only(None)) };
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Some(Only(Some(file))),
            Err(TryLockError::Error(_)) => return Some(Only(None)),
            Err(TryLockError::WouldBlock) if start.elapsed() >= patience => return None,
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}

/// Antes de nada, incluido el registro: la segunda copia no puede pisar el de la primera.
pub fn claim() -> Option<Only> {
    let dir = crate::network::private_dir().unwrap_or_else(storage::data_dir);
    let mine = only(&dir.join("abierto.lock"), PATIENCE);
    if mine.is_none() {
        tell("Michael's Plus ya está abierto", "El juego ya está abierto en este PC. Búscalo en la barra de tareas o ciérralo antes de abrirlo otra vez.");
    }
    mine
}

/// Un aviso en una ventana del sistema, para cuando no hay juego que lo enseñe.
fn tell(title: &str, text: &str) {
    eprintln!("{title}: {text}");
    #[cfg(windows)]
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Warning).set_title(title).set_description(text).show();
}

/// Aparta el registro de la vez anterior. Devuelve dónde ha quedado si aquella no acabó bien.
fn rotate(dir: &Path) -> Option<PathBuf> {
    let (now, old) = (dir.join(LOG), dir.join(OLD_LOG));
    std::fs::rename(&now, &old).ok()?;
    (!ended_well(&old)).then_some(old)
}

/// Basta con mirar el final: un registro largo no se lee entero.
fn ended_well(path: &Path) -> bool {
    let tail = || {
        let mut f = File::open(path)?;
        let size = f.metadata()?.len();
        f.seek(SeekFrom::Start(size.saturating_sub(400)))?;
        let mut bytes = vec![];
        f.read_to_end(&mut bytes)?;
        std::io::Result::Ok(String::from_utf8_lossy(&bytes).into_owned())
    };
    tail().map_or(true, |t| t.contains(GOODBYE))
}

/// Registro de la última vez, si el juego no se cerró bien: la portada dice dónde está.
#[derive(Resource)]
pub struct Crashed(pub String);

/// Copia del registro en `michaels-plus.log`, junto al ejecutable. El anterior se guarda.
pub fn file_log(app: &mut App) -> Option<BoxedLayer> {
    let dir = storage::data_dir();
    if let Some(old) = rotate(&dir) {
        app.insert_resource(Crashed(format!("{OLD_LOG}, en {}", old.parent().unwrap_or(&dir).display())));
    }
    let file = File::create(dir.join(LOG)).ok()?;
    Some(tracing_subscriber::fmt::layer().with_ansi(false).with_writer(Mutex::new(file)).boxed())
}

/// Juega hasta que se cierre. Si se cierra por un error, lo dice y cuenta dónde está el registro.
/// Dentro va también el montaje: sin una tarjeta gráfica que sirva, falla antes de empezar.
pub fn run(game: impl FnOnce() -> AppExit) -> AppExit {
    let end = catch_unwind(AssertUnwindSafe(game));
    if matches!(end, Ok(AppExit::Success)) {
        info!("{GOODBYE}");
        return AppExit::Success;
    }
    error!("El juego se ha cerrado por un error");
    let log = storage::data_dir().join(LOG);
    tell("Michael's Plus se ha cerrado", &format!("El juego se ha cerrado por un error. Lo que ha pasado está apuntado en:\n{}\n\nVuelve a abrirlo para seguir jugando.", log.display()));
    AppExit::error()
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (fullscreen, awake));
    #[cfg(windows)]
    app.add_systems(Update, icon);
}

/// `F11` y el botón de Opciones cambian lo mismo, y se recuerda.
fn fullscreen(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<Settings>, mut window: Single<&mut Window>) {
    if keys.just_pressed(KeyCode::F11) {
        settings.fullscreen = !settings.fullscreen;
    }
    if settings.fullscreen != (window.mode != WindowMode::Windowed) {
        window.mode = mode(settings.fullscreen);
    }
}

pub fn mode(full: bool) -> WindowMode {
    if full { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed }
}

/// Con los móviles de mando nadie toca el ratón, y Windows apagaría la pantalla a media partida.
fn awake(seats: Res<Seats>, mut on: Local<bool>, _main: NonSendMarker) {
    let want = seats.online() > 0;
    if *on != want {
        *on = want;
        keep_awake(want);
    }
}

/// La ventana y la barra de tareas llevan el icono que `build.rs` mete en el `.exe`: Windows no se lo
/// pone solo. Las ventanas son del hilo principal.
#[cfg(windows)]
fn icon(_main: NonSendMarker, window: Single<Entity, With<bevy::window::PrimaryWindow>>, mut done: Local<bool>) {
    use winit::platform::windows::{IconExtWindows, WindowExtWindows};
    use winit::window::Icon;
    if *done {
        return;
    }
    bevy::winit::WINIT_WINDOWS.with_borrow(|all| {
        let Some(w) = all.get_window(*window) else { return };
        *done = true;
        match (Icon::from_resource(1, Some((32u32, 32u32).into())), Icon::from_resource(1, Some((64u32, 64u32).into()))) {
            (Ok(small), Ok(big)) => {
                w.set_window_icon(Some(small));
                w.set_taskbar_icon(Some(big));
            }
            (Err(e), _) | (_, Err(e)) => warn!("La ventana se queda sin icono: {e}"),
        }
    });
}

/// La petición es del hilo que la hace, por eso `awake` corre siempre en el principal. Al cerrarse el
/// juego se olvida sola.
#[cfg(windows)]
fn keep_awake(on: bool) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }
    const CONTINUOUS: u32 = 0x8000_0000;
    const SYSTEM: u32 = 0x0000_0001;
    const DISPLAY: u32 = 0x0000_0002;
    // SAFETY: no recibe punteros ni guarda nada nuestro.
    let before = unsafe { SetThreadExecutionState(if on { CONTINUOUS | SYSTEM | DISPLAY } else { CONTINUOUS }) };
    if before == 0 {
        warn!("Windows no deja mantener la pantalla encendida");
    } else {
        info!("Pantalla {}", if on { "siempre encendida: hay móviles conectados" } else { "según los ajustes de Windows" });
    }
}

#[cfg(not(windows))]
fn keep_awake(_: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mplus-pc-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn only_one_copy_at_a_time() {
        let path = temp("solo").join("dentro").join("abierto.lock");
        let first = only(&path, Duration::ZERO);
        assert!(first.as_ref().is_some_and(|o| o.0.is_some()));
        assert!(only(&path, Duration::from_millis(150)).is_none(), "la segunda no se abre");
        // Se cierra la primera mientras la segunda aún espera.
        let second = std::thread::spawn({
            let path = path.clone();
            move || only(&path, Duration::from_secs(5)).is_some()
        });
        std::thread::sleep(Duration::from_millis(200));
        drop(first);
        assert!(second.join().unwrap());
    }

    #[test]
    fn the_last_log_is_kept_and_tells_how_it_ended() {
        let d = temp("registro");
        assert_eq!(rotate(&d), None, "la primera vez no hay nada");
        std::fs::write(d.join(LOG), format!("{}INFO {GOODBYE}\n", "x\n".repeat(900))).unwrap();
        assert_eq!(rotate(&d), None, "acabó bien");
        assert!(d.join(OLD_LOG).exists() && !d.join(LOG).exists());
        std::fs::write(d.join(LOG), "ERROR Error fatal: ñ").unwrap();
        assert_eq!(rotate(&d), Some(d.join(OLD_LOG)), "se cayó, y el registro es el suyo");
        assert!(std::fs::read_to_string(d.join(OLD_LOG)).unwrap().contains("fatal"));
    }

    #[test]
    fn full_screen_is_remembered() {
        let mut app = App::new();
        app.init_resource::<Settings>().init_resource::<ButtonInput<KeyCode>>().add_systems(Update, fullscreen);
        let w = app.world_mut().spawn(Window::default()).id();
        let look = |app: &App| (app.world().get::<Window>(w).unwrap().mode != WindowMode::Windowed, app.world().resource::<Settings>().fullscreen);
        app.update();
        assert_eq!(look(&app), (false, false));
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::F11);
        app.update();
        assert_eq!(look(&app), (true, true));
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
        app.world_mut().resource_mut::<Settings>().fullscreen = false;
        app.update();
        assert_eq!(look(&app), (false, false), "también desde Opciones");
    }
}
