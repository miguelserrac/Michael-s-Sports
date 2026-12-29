//! Servidor HTTP + WebSocket en un hilo propio. Solo habla con Bevy por canales.
//!
//! Cada conexión lleva un número que no se repite, su `conn_id` (`conn` en el código), con el
//! que el juego distingue la activa de cada móvil de las que ya sustituyó. El latido vive
//! entero aquí: que la partida esté cargando o la ventana parada no corta a nadie.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::serve::ListenerExt;
use crossbeam_channel::Sender;
use futures_util::{SinkExt, StreamExt};
use socket2::{SockRef, TcpKeepalive};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::time::{MissedTickBehavior, interval_at, sleep, timeout};

use super::outbox::{End, Outbox, outbox};
use super::protocol::{ClientMsg, pong};
use super::tls;

const PAGE: &str = include_str!("web/index.html");
/// Tope de conexiones simultáneas y de tamaño de mensaje: es una red doméstica, pero
/// cualquiera en ella puede llamar a la puerta.
const MAX_CONNECTIONS: usize = 32;
const MAX_MESSAGE: usize = 8 * 1024;
/// Lo que se espera a que un móvil conteste a la despedida.
const FAREWELL: Duration = Duration::from_secs(1);

/// Ritmo del latido.
#[derive(Clone, Copy)]
struct Pace {
    /// Cada cuánto se le hace `Ping` a un móvil. Lo contesta el propio navegador, aunque la
    /// página esté dormida.
    ping: Duration,
    /// Sin recibir absolutamente nada en este tiempo, la conexión está muerta.
    silence: Duration,
}

const PACE: Pace = Pace { ping: Duration::from_secs(5), silence: Duration::from_secs(15) };

#[derive(Debug)]
pub enum NetEvent {
    Open { conn: u64, out: Outbox },
    Msg { conn: u64, msg: ClientMsg },
    Closed { conn: u64 },
}

struct Shared {
    tx: Sender<NetEvent>,
    next_id: AtomicU64,
    active: AtomicUsize,
    pace: Pace,
}

/// Una de las dos puertas, con y sin cifrar. Lo demás es común.
#[derive(Clone)]
struct Door {
    shared: Arc<Shared>,
    scheme: &'static str,
}

/// Plaza ocupada por una conexión. Se libera al soltarla, acabe como acabe.
struct Slot(Arc<Shared>);

impl Slot {
    fn take(shared: &Arc<Shared>) -> Option<Self> {
        let slot = Self(shared.clone());
        (shared.active.fetch_add(1, Ordering::Relaxed) < MAX_CONNECTIONS).then_some(slot)
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Sin esperas de Nagle, que en Wi-Fi se notan, y con aviso del sistema si el otro lado
/// desaparece sin despedirse.
pub fn tune(stream: &TcpStream) {
    let _ = stream.set_nodelay(true);
    let keepalive = TcpKeepalive::new().with_time(Duration::from_secs(10)).with_interval(Duration::from_secs(5));
    let _ = SockRef::from(stream).set_tcp_keepalive(&keepalive);
}

/// Puertos en los que se atiende a los móviles.
#[derive(Clone, Copy, Debug)]
pub struct Ports {
    pub http: u16,
    /// `None` si no se pudo montar la conexión cifrada; el juego sigue con la normal.
    pub https: Option<u16>,
}

/// Abre un puerto: el pedido o, si está ocupado, otro libre.
fn bind(port: u16) -> std::io::Result<std::net::TcpListener> {
    let any = Ipv4Addr::UNSPECIFIED;
    let listener = std::net::TcpListener::bind((any, port)).or_else(|_| std::net::TcpListener::bind((any, 0)))?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

/// Arranca el servidor, con y sin cifrar, y devuelve los puertos reales. Los dos comparten
/// asientos: da igual por cuál entre cada móvil.
pub fn start(port: u16, secure: u16, ips: &[IpAddr], tx: Sender<NetEvent>) -> std::io::Result<Ports> {
    start_with(port, secure, ips, tx, PACE)
}

fn start_with(port: u16, secure: u16, ips: &[IpAddr], tx: Sender<NetEvent>, pace: Pace) -> std::io::Result<Ports> {
    let plain = bind(port)?;
    let http = plain.local_addr()?.port();
    let locked = tls::config(ips)
        .and_then(|c| Ok((bind(secure)?, c)))
        .inspect_err(|e| bevy::log::warn!("Sin conexión cifrada para los sensores: {e}"))
        .ok();
    let https = locked.as_ref().and_then(|(l, _)| l.local_addr().ok()).map(|a| a.port());
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    std::thread::Builder::new().name("mandos".into()).spawn(move || {
        runtime.block_on(async move {
            let shared = Arc::new(Shared { tx, next_id: AtomicU64::new(1), active: AtomicUsize::new(0), pace });
            if let Some((l, config)) = locked {
                match TcpListener::from_std(l).and_then(|l| tls::Listener::new(l, config)) {
                    Ok(l) => {
                        let app = router(Door { shared: shared.clone(), scheme: "HTTPS" });
                        tokio::spawn(async move { axum::serve(l, app).await });
                    }
                    Err(e) => bevy::log::error!("Servidor de sensores: {e}"),
                }
            }
            let listener = match TcpListener::from_std(plain) {
                Ok(l) => l.tap_io(|s| tune(s)),
                Err(e) => return bevy::log::error!("Servidor de mandos: {e}"),
            };
            if let Err(e) = axum::serve(listener, router(Door { shared, scheme: "HTTP" })).await {
                bevy::log::error!("El servidor de mandos se ha detenido: {e}");
            }
        });
    })?;
    Ok(Ports { http, https })
}

fn router(door: Door) -> Router {
    // La misma letra que la tele: así los móviles la tienen aunque no haya Internet.
    let font = |bytes: &'static [u8]| {
        get(move || async move { ([(header::CONTENT_TYPE, "font/ttf"), (header::CACHE_CONTROL, "max-age=86400")], bytes) })
    };
    Router::new()
        .route("/", get(|| async { ([(header::CACHE_CONTROL, "no-store")], Html(PAGE)) }))
        .route("/assets/font-regular.ttf", font(crate::kit::FONT_MEDIUM_BYTES))
        .route("/assets/font-bold.ttf", font(crate::kit::FONT_BOLD_BYTES))
        .route("/ws", get(upgrade))
        .with_state(door)
}

async fn upgrade(State(Door { shared, scheme }): State<Door>, ws: WebSocketUpgrade) -> Response {
    let Some(slot) = Slot::take(&shared) else {
        bevy::log::warn!("Conexión {scheme} rechazada: ya hay {MAX_CONNECTIONS} abiertas");
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    ws.max_message_size(MAX_MESSAGE)
        .on_failed_upgrade(move |e| bevy::log::warn!("Conexión {scheme} fallida antes de abrirse: {e}"))
        .on_upgrade(move |socket| async move {
            let _slot = slot;
            let conn = shared.next_id.fetch_add(1, Ordering::Relaxed);
            bevy::log::info!("WebSocket conn_id={conn} abierto por {scheme}");
            let born = Instant::now();
            let why = serve_phone(socket, conn, &shared).await;
            bevy::log::info!("WebSocket conn_id={conn} ({scheme}) cerrado a los {:.1} s: {why}", born.elapsed().as_secs_f32());
            let _ = shared.tx.send(NetEvent::Closed { conn });
        })
}

/// Cómo ha acabado una conexión, para el registro.
enum Exit {
    /// La cierra el juego.
    Ours(End),
    /// Se despide el móvil: pestaña cerrada o recargada, o la web, que reconecta.
    Goodbye(Option<CloseFrame>),
    /// Se ha cortado sin despedida.
    Lost,
    Read(axum::Error),
    Write(axum::Error),
    Silent(Duration),
    /// El juego se está cerrando.
    Quit,
}

impl std::fmt::Display for Exit {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Exit::Ours(end) => write!(f, "{}", end.reason()),
            Exit::Goodbye(Some(c)) => write!(f, "cierre limpio del móvil (código {} {:?})", c.code, c.reason.as_str()),
            Exit::Goodbye(None) => write!(f, "cierre limpio del móvil"),
            Exit::Lost => write!(f, "cortado sin despedida"),
            Exit::Read(e) => write!(f, "error de lectura: {e}"),
            Exit::Write(e) => write!(f, "error de escritura: {e}"),
            Exit::Silent(t) => write!(f, "tiempo agotado, {:.0} s sin noticias del móvil", t.as_secs_f32()),
            Exit::Quit => write!(f, "el juego se está cerrando"),
        }
    }
}

async fn serve_phone(socket: WebSocket, conn: u64, Shared { tx, pace, .. }: &Shared) -> Exit {
    let (mut sink, mut stream) = socket.split();
    let (out, mail) = outbox();
    if tx.send(NetEvent::Open { conn, out }).is_err() {
        return Exit::Quit;
    }
    let (echo, mut echoes) = mpsc::channel::<String>(8);
    let start = Instant::now();
    // Milisegundos desde `start` del último mensaje del móvil, sea el que sea.
    let heard = AtomicU64::new(0);

    // Leer, escribir y vigilar van por separado: un envío atascado no impide ni oír al móvil
    // ni darse cuenta de que ya no está.
    let read = async {
        loop {
            let m = match stream.next().await {
                Some(Ok(m)) => m,
                Some(Err(e)) => return Exit::Read(e),
                None => return Exit::Lost,
            };
            heard.store(start.elapsed().as_millis() as u64, Ordering::Relaxed);
            match m {
                Message::Text(text) => {
                    if let Some(p) = pong(&text) {
                        // Con ocho en cola ya se sabe que el PC vive: sobra el noveno.
                        let _ = echo.try_send(p);
                        continue;
                    }
                    match serde_json::from_str(&text) {
                        Ok(msg) => {
                            if tx.send(NetEvent::Msg { conn, msg }).is_err() {
                                return Exit::Quit;
                            }
                        }
                        Err(e) => bevy::log::debug!("Mensaje ignorado de conn_id={conn}: {e}"),
                    }
                }
                Message::Close(frame) => return Exit::Goodbye(frame),
                // Los `Ping` los contesta solo el WebSocket, y un `Pong` ya ha contado arriba.
                Message::Ping(_) | Message::Pong(_) | Message::Binary(_) => {}
            }
        }
    };
    let write = async {
        let mut beat = interval_at(tokio::time::Instant::now() + pace.ping, pace.ping);
        beat.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            let m = tokio::select! {
                biased;
                Some(p) = echoes.recv() => Message::Text(p.into()),
                _ = beat.tick() => Message::Ping(Bytes::new()),
                next = mail.next() => match next {
                    Ok(text) => Message::Text(text.into()),
                    Err(end) => return Exit::Ours(end),
                },
            };
            if let Err(e) = sink.send(m).await {
                return Exit::Write(e);
            }
        }
    };
    let watch = async {
        loop {
            let quiet = start.elapsed().saturating_sub(Duration::from_millis(heard.load(Ordering::Relaxed)));
            match pace.silence.checked_sub(quiet) {
                Some(left) if !left.is_zero() => sleep(left).await,
                _ => return Exit::Silent(quiet),
            }
        }
    };
    let exit = tokio::select! { e = read => e, e = write => e, e = watch => e };

    // Despedida: si aún escucha, que sepa por qué.
    let (code, reason) = match &exit {
        Exit::Ours(end) => (end.code(), end.reason()),
        Exit::Silent(_) => (1001, "sin noticias"),
        // Se le devuelve el saludo, que ya está en cola.
        Exit::Goodbye(_) => {
            let _ = timeout(FAREWELL, sink.flush()).await;
            return exit;
        }
        _ => return exit,
    };
    let _ = timeout(FAREWELL, async {
        if sink.send(Message::Close(Some(CloseFrame { code, reason: reason.into() }))).await.is_ok() {
            while let Some(Ok(_)) = stream.next().await {}
        }
    })
    .await;
    exit
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    use tokio_rustls::rustls;

    use super::*;
    use crate::network::protocol::{PhoneView, ServerMsg};

    const HOME: [IpAddr; 1] = [IpAddr::V4(Ipv4Addr::LOCALHOST)];

    fn connect(port: u16) -> TcpStream {
        let s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s
    }

    fn http_get(port: u16, path: &str) -> String {
        let mut s = connect(port);
        write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
        let mut v = Vec::new();
        s.read_to_end(&mut v).unwrap();
        String::from_utf8_lossy(&v).into_owned()
    }

    /// Abre un WebSocket sin cifrar.
    fn websocket(port: u16) -> TcpStream {
        let mut s = connect(port);
        s.write_all(
            b"GET /ws HTTP/1.1\r\nHost: x\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\
              Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n",
        )
        .unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            let mut b = [0];
            s.read_exact(&mut b).unwrap();
            head.push(b[0]);
        }
        assert!(head.starts_with(b"HTTP/1.1 101"));
        s
    }

    /// La siguiente trama del servidor: primer byte y contenido.
    fn read_frame(s: &mut impl Read) -> (u8, Vec<u8>) {
        let mut head = [0u8; 2];
        s.read_exact(&mut head).unwrap();
        let len = match head[1] {
            126 => {
                let mut b = [0u8; 2];
                s.read_exact(&mut b).unwrap();
                u16::from_be_bytes(b) as usize
            }
            127 => {
                let mut b = [0u8; 8];
                s.read_exact(&mut b).unwrap();
                u64::from_be_bytes(b) as usize
            }
            n => n as usize,
        };
        let mut v = vec![0; len];
        s.read_exact(&mut v).unwrap();
        (head[0], v)
    }

    const PING: u8 = 0x89;
    const PONG: u8 = 0x8a;
    const CLOSE: u8 = 0x88;

    fn pace(ping: u64, silence: u64) -> Pace {
        Pace { ping: Duration::from_millis(ping), silence: Duration::from_millis(silence) }
    }

    /// Trama de texto de cliente (con máscara nula, válida según el RFC 6455).
    fn frame(text: &str) -> Vec<u8> {
        assert!(text.len() < 126);
        let mut f = vec![0x81, 0x80 | text.len() as u8, 0, 0, 0, 0];
        f.extend(text.as_bytes());
        f
    }

    #[test]
    fn serves_page_and_falls_back_when_port_is_taken() {
        let (tx, _rx) = crossbeam_channel::unbounded();
        let a = start(0, 0, &HOME, tx.clone()).unwrap();
        let second = start(a.http, a.https.unwrap(), &HOME, tx).unwrap();
        assert_ne!(a.https, second.https);
        let (a, b) = (a.http, second.http);
        assert_ne!(a, b);
        let page = http_get(b, "/");
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("Michael's Plus"));
        // La letra de la tele, en los dos pesos que pide la página.
        for (path, bytes) in [("/assets/font-regular.ttf", crate::kit::FONT_MEDIUM_BYTES), ("/assets/font-bold.ttf", crate::kit::FONT_BOLD_BYTES)] {
            assert!(PAGE.contains(path), "{path}");
            let answer = http_get(b, path);
            assert!(answer.starts_with("HTTP/1.1 200") && answer.contains("font/ttf") && answer.contains(&format!("content-length: {}", bytes.len())), "{path}");
        }
        assert!(http_get(b, "/nada").starts_with("HTTP/1.1 404"));
    }

    #[test]
    fn websocket_roundtrip() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut s = websocket(start(0, 0, &HOME, tx).unwrap().http);
        let wait = Duration::from_secs(5);
        let NetEvent::Open { conn, out } = rx.recv_timeout(wait).unwrap() else { panic!() };
        s.write_all(&frame("esto no es json")).unwrap();
        s.write_all(&frame(r#"{"t":"hop"}"#)).unwrap();
        let NetEvent::Msg { conn: c, msg } = rx.recv_timeout(wait).unwrap() else { panic!() };
        assert_eq!((c, msg), (conn, ClientMsg::Hop));

        out.send(&ServerMsg::Full);
        assert_eq!(read_frame(&mut s), (0x81, br#"{"t":"full"}"#.to_vec()));

        drop(s);
        assert!(matches!(rx.recv_timeout(wait).unwrap(), NetEvent::Closed { conn: c } if c == conn));
    }

    /// Los latidos se contestan aunque el juego no esté atendiendo: aquí nadie vacía `rx`.
    #[test]
    fn pings_are_answered_without_the_game() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut s = websocket(start(0, 0, &HOME, tx).unwrap().http);
        s.write_all(&frame(r#"{"type":"ping","t":1766900000123}"#)).unwrap();
        assert_eq!(read_frame(&mut s), (0x81, br#"{"t":1766900000123,"type":"pong"}"#.to_vec()));
        // Y el `Ping` del propio WebSocket, con su mismo contenido.
        s.write_all(&[PING, 0x82, 0, 0, 0, 0, b'h', b'i']).unwrap();
        assert_eq!(read_frame(&mut s), (PONG, b"hi".to_vec()));
        assert_eq!(rx.try_iter().count(), 1, "solo la apertura: los latidos no llegan al juego");
    }

    /// Una página dormida no manda nada, pero el navegador contesta a los `Ping`: sigue dentro.
    /// En cuanto calla de verdad, se cierra con su motivo.
    #[test]
    fn only_total_silence_closes_a_connection() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut s = websocket(start_with(0, 0, &HOME, tx, pace(100, 600)).unwrap().http);
        let born = Instant::now();
        while born.elapsed() < Duration::from_millis(1500) {
            assert_eq!(read_frame(&mut s).0, PING);
            s.write_all(&[PONG, 0x80, 0, 0, 0, 0]).unwrap();
        }
        let so_far: Vec<_> = rx.try_iter().collect();
        assert!(matches!(so_far[..], [NetEvent::Open { .. }]));
        let quiet = Instant::now();
        let bye = loop {
            let f = read_frame(&mut s);
            if f.0 != PING {
                break f;
            }
        };
        assert_eq!((bye.0, &bye.1[..2]), (CLOSE, &1001u16.to_be_bytes()[..]));
        assert!(quiet.elapsed() >= Duration::from_millis(500));
        assert!(matches!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), NetEvent::Closed { .. }));
    }

    /// Un móvil que deja de leer durante una ráfaga enorme no se desconecta, no acumula
    /// mensajes y, cuando vuelve a leer, recibe lo último.
    #[test]
    fn bursts_never_disconnect_a_slow_phone() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut s = websocket(start(0, 0, &HOME, tx).unwrap().http);
        let NetEvent::Open { out, .. } = rx.recv_timeout(Duration::from_secs(5)).unwrap() else { panic!() };
        // 20 000 estados de 4 KB: ni por asomo caben en los búferes de la red.
        let state = |n: u32| ServerMsg::View { view: PhoneView::Watch { title: n.to_string(), text: "x".repeat(4000) }, tools: vec![] };
        for n in 1..=20_000 {
            out.send(&state(n));
        }
        std::thread::sleep(Duration::from_millis(300));
        assert!(rx.is_empty(), "sigue conectado");
        let (mut last, mut got) = (0, 0);
        while last < 20_000 {
            let (kind, text) = read_frame(&mut s);
            // Si la máquina va cargada, entre medias puede colarse un latido del servidor.
            if kind == 0x89 {
                continue;
            }
            assert_eq!(kind, 0x81);
            let n = serde_json::from_slice::<serde_json::Value>(&text).unwrap()["view"]["title"].as_str().unwrap().parse::<u64>().unwrap();
            assert!(n > last, "en orden");
            (last, got) = (n, got + 1);
        }
        assert!(got < 20_000, "lo obsoleto no se manda");
        // La conexión sigue viva en los dos sentidos.
        s.write_all(&frame(r#"{"t":"hop"}"#)).unwrap();
        assert!(matches!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), NetEvent::Msg { msg: ClientMsg::Hop, .. }));
    }

    /// La conexión sustituida se entera del motivo, y su cierre solo lleva su propio `conn_id`.
    #[test]
    fn a_replaced_connection_is_told_why() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let port = start(0, 0, &HOME, tx).unwrap().http;
        let wait = Duration::from_secs(5);
        let mut old = websocket(port);
        let NetEvent::Open { conn: a, out } = rx.recv_timeout(wait).unwrap() else { panic!() };
        let mut new = websocket(port);
        let NetEvent::Open { conn: b, out: _keep } = rx.recv_timeout(wait).unwrap() else { panic!() };
        assert!(b > a, "los conn_id solo crecen");
        out.close(End::Replaced);
        let (kind, why) = read_frame(&mut old);
        assert_eq!((kind, &why[..2]), (CLOSE, &4000u16.to_be_bytes()[..]));
        drop(old);
        assert!(matches!(rx.recv_timeout(wait).unwrap(), NetEvent::Closed { conn } if conn == a));
        new.write_all(&frame(r#"{"type":"ping","t":1}"#)).unwrap();
        assert_eq!(read_frame(&mut new).0, 0x81);
    }

    /// Un cliente que, como quien acepta el aviso del móvil, se fía solo de este certificado.
    #[derive(Debug)]
    struct Trusting(Arc<rustls::crypto::CryptoProvider>);

    impl rustls::client::danger::ServerCertVerifier for Trusting {
        fn verify_server_cert(
            &self,
            cert: &rustls::pki_types::CertificateDer<'_>,
            _: &[rustls::pki_types::CertificateDer<'_>],
            _: &rustls::pki_types::ServerName<'_>,
            _: &[u8],
            _: rustls::pki_types::UnixTime,
        ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
            // El nombre va dentro del certificado, sin cifrar.
            let name = b"Michael's Plus (red local)";
            assert!(cert.windows(name.len()).any(|w| w == name), "no es nuestro certificado");
            Ok(rustls::client::danger::ServerCertVerified::assertion())
        }

        fn verify_tls12_signature(&self, m: &[u8], c: &rustls::pki_types::CertificateDer<'_>, d: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
            rustls::crypto::verify_tls12_signature(m, c, d, &self.0.signature_verification_algorithms)
        }

        fn verify_tls13_signature(&self, m: &[u8], c: &rustls::pki_types::CertificateDer<'_>, d: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
            rustls::crypto::verify_tls13_signature(m, c, d, &self.0.signature_verification_algorithms)
        }

        fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
            self.0.signature_verification_algorithms.supported_schemes()
        }
    }

    fn secure(port: u16) -> rustls::StreamOwned<rustls::ClientConnection, TcpStream> {
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ClientConfig::builder_with_provider(provider.clone())
            .with_safe_default_protocol_versions()
            .unwrap()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Trusting(provider)))
            .with_no_client_auth();
        let name = rustls::pki_types::ServerName::IpAddress(Ipv4Addr::LOCALHOST.into());
        rustls::StreamOwned::new(rustls::ClientConnection::new(Arc::new(config), name).unwrap(), connect(port))
    }

    /// La puerta cifrada sirve la misma web y sus móviles entran en la misma partida.
    #[test]
    fn https_serves_the_same_page_and_sensors() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let ports = start(0, 0, &HOME, tx).unwrap();
        // Alguien que se queda colgado a medio saludo no estorba a los demás.
        let _stuck = connect(ports.https.unwrap());
        let mut s = secure(ports.https.unwrap());
        write!(s, "GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
        let mut v = Vec::new();
        let _ = s.read_to_end(&mut v);
        let page = String::from_utf8_lossy(&v);
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("Activar sensores"));

        let mut s = secure(ports.https.unwrap());
        s.write_all(
            b"GET /ws HTTP/1.1\r\nHost: x\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\
              Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n",
        )
        .unwrap();
        let mut buf = [0u8; 1024];
        let n = s.read(&mut buf).unwrap();
        assert!(String::from_utf8_lossy(&buf[..n]).starts_with("HTTP/1.1 101"));
        s.write_all(&frame(r#"{"t":"stick","x":0.5,"y":-1}"#)).unwrap();
        let wait = Duration::from_secs(5);
        let NetEvent::Open { conn, out: _keep } = rx.recv_timeout(wait).unwrap() else { panic!() };
        let NetEvent::Msg { conn: c, msg } = rx.recv_timeout(wait).unwrap() else { panic!() };
        assert_eq!((c, msg), (conn, ClientMsg::Stick { x: 0.5, y: -1.0 }));
    }
}
