//! Conexión cifrada para los móviles. Safari y Chrome solo dejan leer el acelerómetro y el
//! giroscopio en páginas HTTPS, así que el juego se hace su propio certificado al arrancar:
//! vive en memoria, vale para las direcciones de esta red y desaparece al cerrar.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair, SanType};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, mpsc};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio_rustls::server::TlsStream;

/// Lo que puede tardar un móvil en saludar antes de que se le cuelgue.
const HANDSHAKE: Duration = Duration::from_secs(6);
/// Saludos a la vez como mucho.
const PENDING: usize = 24;

type Error = Box<dyn std::error::Error + Send + Sync>;

/// Certificado autofirmado para las direcciones de la red local.
pub fn config(ips: &[IpAddr]) -> Result<ServerConfig, Error> {
    let mut params = CertificateParams::new(vec!["localhost".to_string()])?;
    params.subject_alt_names.extend(ips.iter().map(|ip| SanType::IpAddress(*ip)));
    params.distinguished_name = DistinguishedName::new();
    params.distinguished_name.push(DnType::CommonName, "Michael's Plus (red local)");
    // Los iPhone rechazan certificados de más de 825 días.
    let now = time::OffsetDateTime::now_utc();
    params.not_before = now - time::Duration::days(2);
    params.not_after = now + time::Duration::days(300);
    let key = KeyPair::generate()?;
    let cert = params.self_signed(&key)?;
    let secret = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    // `ring` se compila sin herramientas aparte y va dentro del `.exe`. No trae cifrado
    // poscuántico, y por eso avisa; para una partida en la red de casa sobra.
    #[allow(deprecated)]
    let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(vec![cert.der().clone()], secret)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(config)
}

/// Puerta cifrada para `axum::serve`. Cada saludo va por su cuenta: un móvil que se queda
/// pensando ante el aviso del certificado no hace esperar a los demás.
pub struct Listener {
    ready: mpsc::Receiver<(TlsStream<TcpStream>, SocketAddr)>,
    local: SocketAddr,
}

impl Listener {
    pub fn new(tcp: TcpListener, config: ServerConfig) -> std::io::Result<Self> {
        let local = tcp.local_addr()?;
        let acceptor = TlsAcceptor::from(Arc::new(config));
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
                let (acceptor, tx) = (acceptor.clone(), tx.clone());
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
