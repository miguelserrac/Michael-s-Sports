//! Conexión cifrada para los móviles. Safari y Chrome solo dejan leer el acelerómetro y el
//! giroscopio en páginas HTTPS, así que el juego se hace su propio certificado.
//!
//! Se guarda con su clave en la carpeta de datos del usuario, nunca junto al ejecutable: así el
//! móvil que lo aceptó una vez no vuelve a avisar. Solo se cambia si el PC estrena dirección o
//! si está a punto de caducar.

use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use rcgen::{CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, KeyPair, KeyUsagePurpose, PKCS_ECDSA_P256_SHA256, SanType};
use serde::{Deserialize, Serialize};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, mpsc};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio_rustls::server::TlsStream;

use super::Lan;

/// Lo que puede tardar un móvil en saludar antes de que se le cuelgue.
const HANDSHAKE: Duration = Duration::from_secs(6);
/// Saludos a la vez como mucho.
const PENDING: usize = 24;

const FILE: &str = "certificado.json";
/// Días que vale: los iPhone rechazan los de más de 825.
const LIFE: i64 = 730;
/// Con menos días por delante se hace otro.
const MARGIN: i64 = 30;
/// Direcciones que caben. Las de antes se conservan: encender y apagar una VPN o volver a la
/// otra Wi-Fi no obliga a aceptar otro certificado.
const ADDRESSES: usize = 16;

type Error = Box<dyn std::error::Error + Send + Sync>;

/// Certificado y clave, en un solo archivo para que nunca se desparejen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Identity {
    ips: Vec<IpAddr>,
    /// Desde cuándo y hasta cuándo vale, en segundos de Unix.
    from: i64,
    until: i64,
    /// En DER y hexadecimal.
    cert: String,
    key: String,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<u8>> = text.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect();
    digits.filter(|d| d.len() % 2 == 0).map(|d| d.chunks(2).map(|p| p[0] << 4 | p[1]).collect())
}

impl Identity {
    /// Certificado autofirmado para las direcciones de la red local.
    fn new(ips: Vec<IpAddr>, now: i64) -> Result<Self, Error> {
        let at = |s: i64| time::OffsetDateTime::from_unix_timestamp(s);
        // Los relojes de casa no van todos a la par.
        let (from, until) = (now - 2 * 86_400, now + (LIFE - 2) * 86_400);
        let mut params = CertificateParams::new(vec!["localhost".to_string()])?;
        params.subject_alt_names.extend(ips.iter().map(|ip| SanType::IpAddress(*ip)));
        params.distinguished_name = DistinguishedName::new();
        params.distinguished_name.push(DnType::CommonName, "Michael's Plus (red local)");
        // Lo que exige iOS 13 en adelante: para servidor, con SHA-256 y menos de 825 días.
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        (params.not_before, params.not_after) = (at(from)?, at(until)?);
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256)?;
        let cert = params.self_signed(&key)?;
        Ok(Self { ips, from, until, cert: hex(cert.der()), key: hex(&key.serialize_der()) })
    }

    /// ¿Sigue valiendo para estas direcciones?
    fn fits(&self, ips: &[IpAddr], now: i64) -> bool {
        (self.from..self.until - MARGIN * 86_400).contains(&now) && ips.iter().all(|ip| self.ips.contains(ip))
    }

    fn config(&self) -> Result<ServerConfig, Error> {
        let (cert, key) = (unhex(&self.cert).ok_or("certificado ilegible")?, unhex(&self.key).ok_or("clave ilegible")?);
        // `ring` se compila sin herramientas aparte y va dentro del `.exe`. No trae cifrado
        // poscuántico, y por eso avisa; para una partida en la red de casa sobra.
        #[allow(deprecated)]
        let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
        // Falla si la clave no es la de este certificado.
        let mut config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(vec![CertificateDer::from(cert)], PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)))?;
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(config)
    }

    /// Escribe en un temporal y renombra: un apagón a medias no lo estropea.
    fn save(&self, dir: &Path) -> std::io::Result<()> {
        use std::io::Write;
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{FILE}.{}.tmp", std::process::id()));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        // La clave, solo para su dueño. En Windows ya lo es la carpeta.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&tmp)?;
        file.write_all(&serde_json::to_vec(self)?)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, dir.join(FILE)).inspect_err(|_| drop(std::fs::remove_file(&tmp)))
    }
}

/// Carpeta de datos del usuario, fuera de la del juego: `%LOCALAPPDATA%\MichaelsPlus`.
pub fn home() -> Option<PathBuf> {
    let dir = |name| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let base = if cfg!(windows) { dir("LOCALAPPDATA") } else { dir("XDG_DATA_HOME").or_else(|| dir("HOME").map(|h| h.join(".local/share"))) };
    base.map(|b| b.join("MichaelsPlus"))
}

/// El certificado en uso. Se puede cambiar con la puerta abierta: quien ya está dentro sigue con
/// el suyo y los siguientes ven el nuevo.
#[derive(Clone)]
pub struct Lock(Arc<RwLock<Arc<ServerConfig>>>);

impl Lock {
    pub fn new(lan: &Lan, dir: Option<&Path>) -> Result<Self, Error> {
        Ok(Self(Arc::new(RwLock::new(Arc::new(config(lan, dir)?)))))
    }

    /// El PC ha cambiado de red.
    pub fn renew(&self, lan: &Lan, dir: Option<&Path>) {
        match config(lan, dir) {
            Ok(c) => *self.0.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(c),
            Err(e) => bevy::log::warn!("Se sigue con el certificado de antes: {e}"),
        }
    }

    fn current(&self) -> Arc<ServerConfig> {
        self.0.read().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// La conexión cifrada para estas direcciones, con el certificado guardado en `dir` si aún vale.
/// Sin carpeta, o si no se puede escribir en ella, el certificado dura lo que la partida.
fn config(lan: &Lan, dir: Option<&Path>) -> Result<ServerConfig, Error> {
    config_at(&lan.ips, lan.real, dir, time::OffsetDateTime::now_utc().unix_timestamp())
}

/// `real`: cuántas de las direcciones, desde la primera, son de adaptadores de verdad. Las
/// virtuales (Hyper-V, WSL…) cambian en cada arranque de Windows: van en el certificado si toca
/// hacerlo, pero que falten no obliga a hacer otro, que el móvil tendría que volver a aceptar.
fn config_at(ips: &[IpAddr], real: usize, dir: Option<&Path>, now: i64) -> Result<ServerConfig, Error> {
    let old: Option<Identity> = dir.and_then(|d| std::fs::read(d.join(FILE)).ok()).and_then(|b| serde_json::from_slice(&b).inspect_err(|e| bevy::log::warn!("El certificado guardado está dañado ({e}); se hace otro")).ok());
    if let Some(old) = old.as_ref().filter(|o| o.fits(&ips[..real.min(ips.len())], now)) {
        match old.config() {
            Ok(c) => return Ok(c),
            Err(e) => bevy::log::warn!("El certificado guardado no sirve ({e}); se hace otro"),
        }
    }
    let mut all = ips.to_vec();
    all.extend(old.into_iter().flat_map(|o| o.ips));
    let mut seen = std::collections::HashSet::new();
    all.retain(|ip| seen.insert(*ip));
    all.truncate(ADDRESSES.max(ips.len()));
    let fresh = Identity::new(all, now)?;
    if let Some(d) = dir {
        match fresh.save(d) {
            Ok(()) => bevy::log::info!("Certificado nuevo en {}: los móviles avisarán una vez", d.display()),
            Err(e) => bevy::log::warn!("No se puede guardar el certificado en {}: {e}. Los móviles avisarán en cada partida", d.display()),
        }
    }
    fresh.config()
}

/// Puerta cifrada para `axum::serve`. Cada saludo va por su cuenta: un móvil que se queda
/// pensando ante el aviso del certificado no hace esperar a los demás.
pub struct Listener {
    ready: mpsc::Receiver<(TlsStream<TcpStream>, SocketAddr)>,
    local: SocketAddr,
}

impl Listener {
    pub fn new(tcp: TcpListener, lock: Lock) -> std::io::Result<Self> {
        let local = tcp.local_addr()?;
        let (tx, ready) = mpsc::channel(8);
        let slots = Arc::new(Semaphore::new(PENDING));
        tokio::spawn(async move {
            loop {
                let Ok(slot) = slots.clone().acquire_owned().await else { return };
                let (stream, from) = match tcp.accept().await {
                    Ok(x) => x,
                    Err(_) => {
                        // Sin descriptores libres, por ejemplo: se espera un poco.
                        tokio::time::sleep(Duration::from_millis(200)).await;
                        continue;
                    }
                };
                let (acceptor, tx) = (TlsAcceptor::from(lock.current()), tx.clone());
                tokio::spawn(async move {
                    let _slot = slot;
                    super::server::tune(&stream);
                    match tokio::time::timeout(HANDSHAKE, acceptor.accept(stream)).await {
                        Ok(Ok(tls)) => drop(tx.send((tls, from)).await),
                        // Lo normal si el móvil aún no ha aceptado el certificado de esta
                        // partida; si se repite, es que el navegador lo está bloqueando.
                        Ok(Err(e)) => bevy::log::info!("HTTPS: el móvil no ha completado el saludo cifrado: {e}"),
                        Err(_) => bevy::log::info!("HTTPS: saludo cifrado sin terminar en {} s", HANDSHAKE.as_secs()),
                    }
                });
            }
        });
        Ok(Self { ready, local })
    }
}

impl axum::serve::Listener for Listener {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.ready.recv().await {
            Some(x) => x,
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> std::io::Result<SocketAddr> {
        Ok(self.local)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;
    const DAY: i64 = 86_400;

    /// Carpeta temporal que se borra sola.
    struct Temp(PathBuf);

    impl Temp {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("michaels-plus-{:x}", rand::random::<u64>())))
        }

        fn stored(&self) -> Identity {
            serde_json::from_slice(&std::fs::read(self.0.join(FILE)).unwrap()).unwrap()
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn ip(last: u8) -> IpAddr {
        [192, 168, 1, last].into()
    }

    #[test]
    fn the_certificate_survives_restarts_and_changes_only_when_needed() {
        let t = Temp::new();
        let open = |ips: &[IpAddr], now| {
            config_at(ips, ips.len(), Some(&t.0), now).unwrap();
            t.stored()
        };
        let first = open(&[ip(20)], NOW);
        assert!((first.until - first.from) < 825 * DAY);
        assert_eq!(open(&[ip(20)], NOW + 100 * DAY), first, "el móvil no vuelve a avisar");
        let moved = open(&[ip(31)], NOW + 100 * DAY);
        assert_ne!(moved.cert, first.cert);
        assert_eq!(moved.ips, [ip(31), ip(20)]);
        assert_eq!(open(&[ip(20)], NOW + 101 * DAY), moved, "de vuelta a la red de antes");
        assert_ne!(open(&[ip(20)], moved.until - 5 * DAY).cert, moved.cert, "a punto de caducar");
        let now = open(&[ip(20)], NOW + 5000 * DAY);
        assert_ne!(open(&[ip(20)], NOW).cert, now.cert, "con el reloj atrasado aún no vale");
        assert_eq!(std::fs::read_dir(&t.0).unwrap().count(), 1, "sin temporales olvidados");
    }

    /// Los adaptadores virtuales estrenan dirección cada vez que arranca Windows, y sin red no hay
    /// ninguna: el móvil no tiene por qué enterarse.
    #[test]
    fn virtual_adapters_and_no_network_do_not_change_the_certificate() {
        let t = Temp::new();
        let open = |ips: &[IpAddr], real| {
            config_at(ips, real, Some(&t.0), NOW).unwrap();
            t.stored()
        };
        let first = open(&[ip(20), [172, 28, 16, 1].into()], 1);
        assert_eq!(first.ips.len(), 2);
        assert_eq!(open(&[ip(20), [172, 19, 80, 1].into()], 1), first);
        assert_eq!(open(&[], 0), first);
        assert_ne!(open(&[ip(20), ip(21)], 2), first, "un cable además de la Wi-Fi sí cuenta");
    }

    #[test]
    fn broken_files_are_replaced() {
        let t = Temp::new();
        config_at(&[ip(20)], 1, Some(&t.0), NOW).unwrap();
        let good = t.stored();
        let whole = serde_json::to_string(&good).unwrap();
        let other = Identity::new(vec![ip(20)], NOW).unwrap();
        for bad in [
            String::new(),
            "{}".into(),
            "\0\u{1}basura".into(),
            whole[..whole.len() / 2].into(),
            serde_json::to_string(&Identity { cert: "zz".into(), ..good.clone() }).unwrap(),
            serde_json::to_string(&Identity { cert: "ñandú".into(), ..good.clone() }).unwrap(),
            serde_json::to_string(&Identity { cert: good.cert[..200].into(), ..good.clone() }).unwrap(),
            serde_json::to_string(&Identity { key: other.key.clone(), ..good.clone() }).unwrap(),
            serde_json::to_string(&Identity { key: String::new(), ..good.clone() }).unwrap(),
        ] {
            std::fs::write(t.0.join(FILE), &bad).unwrap();
            config_at(&[ip(20)], 1, Some(&t.0), NOW).unwrap();
            assert!(t.stored().config().is_ok() && t.stored() != good, "{bad:.60}");
        }
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_not_fatal() {
        let t = Temp::new();
        std::fs::write(&t.0, b"no soy una carpeta").unwrap();
        assert!(config_at(&[ip(20)], 1, Some(&t.0), NOW).is_ok());
        let _ = std::fs::remove_file(&t.0);
        assert!(config_at(&[ip(20)], 1, None, NOW).is_ok());
    }

    /// Lo que mira iOS, buscado en el propio DER.
    #[test]
    fn the_certificate_has_what_ios_asks_for() {
        let id = Identity::new(vec![ip(20)], NOW).unwrap();
        let der = unhex(&id.cert).unwrap();
        let has = |b: &[u8]| der.windows(b.len()).any(|w| w == b);
        assert!(has(&[0x55, 0x1d, 0x25]) && has(&[0x2b, 6, 1, 5, 5, 7, 3, 1]), "uso: servidor");
        assert!(has(&[0x87, 4, 192, 168, 1, 20]) && has(b"localhost"), "SAN");
        assert!(has(&[0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 3, 2]), "ECDSA con SHA-256");
        assert!(has(&[0x2a, 0x86, 0x48, 0xce, 0x3d, 3, 1, 7]), "P-256");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let t = Temp::new();
            id.save(&t.0).unwrap();
            assert_eq!(std::fs::metadata(t.0.join(FILE)).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn the_folder_is_the_users_own() {
        assert!(home().is_none_or(|h| h.is_absolute() && h.ends_with("MichaelsPlus")));
    }
}
