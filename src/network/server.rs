//! Servidor de los mandos en un hilo propio. Solo habla con Bevy por canales.
//!
//! Un móvil puede hablar de dos formas, por la misma puerta y con los mismos mensajes: por
//! WebSocket o, si su navegador no lo deja abrir (Safari no se fía del `wss` de un certificado
//! autofirmado aunque haya aceptado la página), con `EventSource` para oír y `POST` para hablar.
//!
//! Cada conexión lleva un número que no se repite, su `conn_id` (`conn` en el código), con el
//! que el juego distingue la activa de cada móvil de las que ya sustituyó. El latido vive
//! entero aquí: que la partida esté cargando o la ventana parada no corta a nadie.

use std::collections::HashMap;
use std::convert::Infallible;
use std::hash::{Hash, Hasher};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, Bytes, to_bytes};
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::ConnectInfo;
use axum::extract::{Path as Segments, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::serve::ListenerExt;
use crossbeam_channel::Sender;
use futures_util::{SinkExt, StreamExt, stream};
use socket2::{SockRef, TcpKeepalive};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::{Interval, MissedTickBehavior, interval_at, sleep, timeout};

use super::{Lan, Link};
use super::limits::{Doorman, guest};
use super::outbox::{End, Mail, Outbox, outbox};
use super::protocol::{ClientMsg, Ping};
use super::tls;

/// La web entera en un solo documento: con la Wi-Fi justa, o llega toda o no llega.
pub static PAGE: LazyLock<String> = LazyLock::new(|| {
    include_str!("web/index.html")
        .replace("/*estilo*/", include_str!("web/estilo.css"))
        .replace("/*avatar*/", include_str!("web/avatar.js"))
        .replace("/*mandos*/", include_str!("web/mandos.js"))
        .replace("/*app*/", include_str!("web/app.js"))
        .replace("/*version*/", &VERSION)
});
/// Huella de la web. Un móvil que se quedó con la de un juego anterior abierta la compara con la
/// que le dan al entrar y se recarga: si no, seguiría jugando con un mando viejo.
pub static VERSION: LazyLock<String> = LazyLock::new(|| {
    let mut h = std::hash::DefaultHasher::new();
    [include_str!("web/index.html"), include_str!("web/estilo.css"), include_str!("web/avatar.js"), include_str!("web/mandos.js"), include_str!("web/app.js")].hash(&mut h);
    format!("{:016x}", h.finish())
});
/// Tope de conexiones simultáneas y de tamaño de mensaje: es una red doméstica, pero
/// cualquiera en ella puede llamar a la puerta.
const MAX_CONNECTIONS: usize = 32;
const MAX_MESSAGE: usize = 8 * 1024;
/// Un `POST` lleva varios mensajes, uno por línea.
const MAX_POST: usize = 32 * 1024;
/// Mensajes por segundo que se le atienden a un móvil, y de golpe. Un mando muy vivo manda unos
/// 80; lo que pase de aquí se tira.
const MAX_RATE: f32 = 240.0;
const MAX_BURST: f32 = 480.0;
/// Lo que se espera a que un móvil conteste a la despedida, y a que acabe de mandar un `POST`.
const FAREWELL: Duration = Duration::from_secs(1);
const UPLOAD: Duration = Duration::from_secs(6);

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
    /// `from`: desde qué dirección; `None` si es este mismo PC.
    Open { conn: u64, out: Outbox, link: Link, from: Option<IpAddr> },
    /// `at`: cuándo ha llegado al PC, que no es cuando el juego lo lee.
    Msg { conn: u64, msg: ClientMsg, at: Instant },
    /// El móvil ha medido lo que tarda en ir y volver un latido, en segundos.
    Echo { conn: u64, rtt: f32 },
    Closed { conn: u64 },
}

struct Shared {
    tx: Sender<NetEvent>,
    next_id: AtomicU64,
    active: AtomicUsize,
    /// Y las de cada IP.
    doorman: Mutex<Doorman>,
    pace: Pace,
    /// Quienes hablan por `POST`, por su clave secreta.
    posting: Mutex<HashMap<String, Arc<Line>>>,
}

impl Shared {
    fn posting(&self) -> MutexGuard<'_, HashMap<String, Arc<Line>>> {
        self.posting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn doorman(&self) -> MutexGuard<'_, Doorman> {
        self.doorman.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Una de las dos puertas, con y sin cifrar. Lo demás es común.
#[derive(Clone)]
struct Door {
    shared: Arc<Shared>,
    secure: bool,
}

/// Lo que llega de un móvil, hable como hable.
struct Line {
    conn: u64,
    tx: Sender<NetEvent>,
    start: Instant,
    /// Milisegundos desde `start` del último mensaje del móvil, sea el que sea.
    heard: AtomicU64,
    /// Respuestas a sus latidos.
    echo: mpsc::Sender<String>,
    /// Mensajes que le quedan por gastar y cuándo se contaron.
    budget: Mutex<(f32, Instant)>,
    /// Número del último `POST` atendido: si el móvil lo repite por no haber oído la respuesta,
    /// no cuenta dos veces.
    last: Mutex<u64>,
    /// Ya se ha avisado al juego de que se ha ido.
    gone: AtomicBool,
}

impl Line {
    fn new(shared: &Shared, link: Link, from: Option<IpAddr>) -> Result<(Self, Mail, mpsc::Receiver<String>), Exit> {
        let conn = shared.next_id.fetch_add(1, Ordering::Relaxed);
        let (out, mail) = outbox();
        let (echo, echoes) = mpsc::channel(8);
        bevy::log::info!("conn_id={conn} abierto por {link}");
        shared.tx.send(NetEvent::Open { conn, out, link, from }).map_err(|_| Exit::Quit)?;
        let now = Instant::now();
        let line = Self { conn, tx: shared.tx.clone(), start: now, heard: AtomicU64::new(0), echo, budget: Mutex::new((MAX_BURST, now)), last: Mutex::new(0), gone: AtomicBool::new(false) };
        Ok((line, mail, echoes))
    }

    /// Da señales de vida.
    fn alive(&self) {
        self.heard.store(self.start.elapsed().as_millis() as u64, Ordering::Relaxed);
    }

    /// Atiende un mensaje. `false`: el juego se está cerrando.
    fn hear(&self, text: &str) -> bool {
        let at = Instant::now();
        if let Some(p) = Ping::parse(text) {
            // Con ocho en cola ya se sabe que el PC vive: sobra el noveno.
            let _ = self.echo.try_send(p.reply);
            return match p.rtt.filter(|_| self.afford(at)) {
                Some(rtt) => self.tx.send(NetEvent::Echo { conn: self.conn, rtt }).is_ok(),
                None => true,
            };
        }
        if !self.afford(at) {
            return true;
        }
        match serde_json::from_str(text) {
            Ok(msg) => self.tx.send(NetEvent::Msg { conn: self.conn, msg, at }).is_ok(),
            Err(e) => {
                bevy::log::debug!("Mensaje ignorado de conn_id={}: {e}", self.conn);
                true
            }
        }
    }

    /// ¿Le queda ritmo para otro mensaje?
    fn afford(&self, at: Instant) -> bool {
        let mut b = self.budget.lock().unwrap_or_else(PoisonError::into_inner);
        *b = ((b.0 + (at - b.1).as_secs_f32() * MAX_RATE).min(MAX_BURST), at);
        let ok = b.0 >= 1.0;
        if ok {
            b.0 -= 1.0;
        }
        ok
    }

    /// Acaba cuando lleva demasiado callado.
    async fn silence(&self, limit: Duration) -> Exit {
        loop {
            let quiet = self.start.elapsed().saturating_sub(Duration::from_millis(self.heard.load(Ordering::Relaxed)));
            match limit.checked_sub(quiet) {
                Some(left) if !left.is_zero() => sleep(left).await,
                _ => return Exit::Silent(quiet),
            }
        }
    }

    fn bye(&self, why: &Exit) {
        if self.gone.swap(true, Ordering::Relaxed) {
            return;
        }
        bevy::log::info!("conn_id={} cerrado a los {:.1} s: {why}", self.conn, self.start.elapsed().as_secs_f32());
        let _ = self.tx.send(NetEvent::Closed { conn: self.conn });
    }
}

fn heartbeat(pace: Pace) -> Interval {
    let mut beat = interval_at(tokio::time::Instant::now() + pace.ping, pace.ping);
    beat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    beat
}

/// Plaza ocupada por una conexión. Se libera al soltarla, acabe como acabe.
struct Slot {
    shared: Arc<Shared>,
    /// La IP a la que se le ha apuntado.
    from: Option<IpAddr>,
}

impl Slot {
    fn take(shared: &Arc<Shared>, from: Option<IpAddr>) -> Option<Self> {
        let mut slot = Self { shared: shared.clone(), from: None };
        if shared.active.fetch_add(1, Ordering::Relaxed) >= MAX_CONNECTIONS {
            bevy::log::warn!("Conexión rechazada: ya hay {MAX_CONNECTIONS} abiertas");
            return None;
        }
        if let Some(ip) = from {
            if let Err(first) = shared.doorman().enter(ip, Instant::now()) {
                if first {
                    bevy::log::warn!("Conexión rechazada: {ip} abre demasiadas");
                }
                return None;
            }
            slot.from = from;
        }
        Some(slot)
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.shared.active.fetch_sub(1, Ordering::Relaxed);
        if let Some(ip) = self.from {
            self.shared.doorman().leave(ip);
        }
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
#[derive(Clone)]
pub struct Ports {
    pub http: u16,
    /// `None` si no se pudo montar la conexión cifrada; el juego sigue con la normal.
    pub https: Option<u16>,
    /// Para cambiar el certificado sin cerrar la puerta.
    pub lock: Option<tls::Lock>,
}

/// Abre un puerto: el pedido o, si está ocupado, otro libre.
fn bind(port: u16) -> std::io::Result<std::net::TcpListener> {
    let any = Ipv4Addr::UNSPECIFIED;
    let listener = std::net::TcpListener::bind((any, port)).or_else(|_| std::net::TcpListener::bind((any, 0)))?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

/// Arranca el servidor, con y sin cifrar, y devuelve los puertos reales. Los dos comparten
/// asientos: da igual por cuál entre cada móvil. `keep`: carpeta en la que guardar el certificado.
pub fn start(port: u16, secure: u16, lan: &Lan, keep: Option<&Path>, tx: Sender<NetEvent>) -> std::io::Result<Ports> {
    start_with(port, secure, lan, keep, tx, PACE)
}

fn start_with(port: u16, secure: u16, lan: &Lan, keep: Option<&Path>, tx: Sender<NetEvent>, pace: Pace) -> std::io::Result<Ports> {
    let plain = bind(port)?;
    let http = plain.local_addr()?.port();
    let locked = tls::Lock::new(lan, keep)
        .and_then(|c| Ok((bind(secure)?, c)))
        .inspect_err(|e| bevy::log::warn!("Sin conexión cifrada para los sensores: {e}"))
        .ok();
    let https = locked.as_ref().and_then(|(l, _)| l.local_addr().ok()).map(|a| a.port());
    let lock = locked.as_ref().map(|(_, c)| c.clone());
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    std::thread::Builder::new().name("mandos".into()).spawn(move || {
        runtime.block_on(async move {
            let shared = Arc::new(Shared { tx, next_id: AtomicU64::new(1), active: AtomicUsize::new(0), doorman: Mutex::default(), pace, posting: Mutex::default() });
            if let Some((l, lock)) = locked {
                match TcpListener::from_std(l).and_then(|l| tls::Listener::new(l, lock)) {
                    Ok(l) => {
                        let app = router(Door { shared: shared.clone(), secure: true }).into_make_service_with_connect_info::<SocketAddr>();
                        // `axum` solo dice desde dónde llaman si se le da así.
                        tokio::spawn(async move { axum::serve(l.tap_io(|_| {}), app).await });
                    }
                    Err(e) => bevy::log::error!("Servidor de sensores: {e}"),
                }
            }
            let listener = match TcpListener::from_std(plain) {
                Ok(l) => l.tap_io(|s| tune(s)),
                Err(e) => return bevy::log::error!("Servidor de mandos: {e}"),
            };
            if let Err(e) = axum::serve(listener, router(Door { shared, secure: false }).into_make_service_with_connect_info::<SocketAddr>()).await {
                bevy::log::error!("El servidor de mandos se ha detenido: {e}");
            }
        });
    })?;
    Ok(Ports { http, https, lock })
}

fn router(door: Door) -> Router {
    // La misma letra que la tele: así los móviles la tienen aunque no haya Internet.
    let font = |bytes: &'static [u8]| {
        get(move || async move { ([(header::CONTENT_TYPE, "font/ttf"), (header::CACHE_CONTROL, "max-age=86400")], bytes) })
    };
    Router::new()
        .route("/", get(page))
        .route("/assets/font-regular.ttf", font(crate::kit::FONT_MEDIUM_BYTES))
        .route("/assets/font-bold.ttf", font(crate::kit::FONT_BOLD_BYTES))
        .route("/ws", get(upgrade))
        .route("/sse", get(listen))
        .route("/post/{key}/{n}", post(receive))
        .with_state(door)
}

/// La web, siempre la de este juego. Ninguna otra puede meterla en un marco.
async fn page() -> Response {
    let head = [(header::CACHE_CONTROL, "no-store"), (header::X_FRAME_OPTIONS, "DENY"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::REFERRER_POLICY, "no-referrer")];
    #[cfg(test)]
    if let Some(text) = fresh_page() {
        return (head, Html(text)).into_response();
    }
    (head, Html(PAGE.as_str())).into_response()
}

/// `WEB=src/network/web cargo test serve_phones…`: la web se lee del disco cada vez, para
/// retocarla sin compilar.
#[cfg(test)]
fn fresh_page() -> Option<String> {
    let dir = std::path::PathBuf::from(std::env::var_os("WEB")?);
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    Some([("/*estilo*/", "estilo.css"), ("/*avatar*/", "avatar.js"), ("/*mandos*/", "mandos.js"), ("/*app*/", "app.js")].iter().fold(read("index.html"), |page, (mark, file)| page.replace(mark, &read(file))).replace("/*version*/", &VERSION))
}

/// Un nombre de Internet que alguien haya hecho apuntar a este PC no es este PC: se entra por su
/// dirección o por su nombre en la red de casa.
fn at_home(host: &str) -> bool {
    let name = host.rsplit_once(':').filter(|(_, port)| port.bytes().all(|b| b.is_ascii_digit())).map_or(host, |(name, _)| name);
    let name = name.trim_start_matches('[').trim_end_matches(']').trim_end_matches('.').to_ascii_lowercase();
    name.parse::<IpAddr>().is_ok() || !name.contains('.') || [".local", ".lan", ".home", ".home.arpa", ".internal", ".localdomain", ".localhost"].iter().any(|end| name.ends_with(end))
}

/// Otra web abierta en el móvil no puede colarse en la partida: el navegador siempre dice de
/// qué página sale cada petición.
fn ours(headers: &HeaderMap) -> bool {
    let text = |name| headers.get(name).map(|v| v.to_str().unwrap_or_default());
    if !text(header::HOST).is_none_or(at_home) {
        return false;
    }
    match (text(header::ORIGIN), text(header::HOST)) {
        (Some(origin), Some(host)) => origin.split_once("://").is_some_and(|(_, o)| o.eq_ignore_ascii_case(host)),
        (Some(_), None) => false,
        (None, _) => true,
    }
}

/// Plaza para una conexión nueva, o por qué no.
fn admit(shared: &Arc<Shared>, from: SocketAddr, headers: &HeaderMap) -> Result<Slot, Response> {
    if !ours(headers) {
        return Err(StatusCode::FORBIDDEN.into_response());
    }
    Slot::take(shared, guest(from.ip())).ok_or_else(|| StatusCode::SERVICE_UNAVAILABLE.into_response())
}

async fn upgrade(State(Door { shared, secure }): State<Door>, ConnectInfo(from): ConnectInfo<SocketAddr>, headers: HeaderMap, ws: WebSocketUpgrade) -> Response {
    let slot = match admit(&shared, from, &headers) {
        Ok(s) => s,
        Err(e) => return e,
    };
    ws.max_message_size(MAX_MESSAGE)
        .on_failed_upgrade(|e| bevy::log::warn!("WebSocket fallido antes de abrirse: {e}"))
        .on_upgrade(move |socket| async move {
            // La plaza entera: dura lo que la conexión.
            let slot = slot;
            let Ok((line, mail, echoes)) = Line::new(&shared, Link { stream: false, secure }, slot.from) else { return };
            let why = serve_phone(socket, &line, mail, echoes, shared.pace).await;
            line.bye(&why);
        })
}

/// La mitad que oye de quien habla por `POST`. Al soltarla, el móvil se ha ido.
struct Feed {
    line: Arc<Line>,
    key: String,
    shared: Arc<Shared>,
    mail: Mail,
    echoes: mpsc::Receiver<String>,
    beat: Interval,
    /// Lo primero que se dice: la clave con la que tiene que hablar.
    first: Option<String>,
    exit: Option<Exit>,
    /// Vigila aparte: si la red se atasca, a este flujo nadie le pide más.
    watch: JoinHandle<()>,
    _slot: Slot,
}

impl Feed {
    async fn next(mut self) -> Option<(Result<String, Infallible>, Feed)> {
        if self.exit.is_some() {
            return None;
        }
        let event = |text: String| format!("data: {text}\n\n");
        let text = if let Some(first) = self.first.take() {
            event(first)
        } else {
            tokio::select! {
                biased;
                Some(p) = self.echoes.recv() => event(p),
                // Un comentario, que la web no ve: si el móvil ya no está, la escritura falla.
                _ = self.beat.tick() => ":\n\n".into(),
                next = self.mail.next() => match next {
                    Ok(text) => event(text),
                    Err(end) => {
                        self.exit = Some(Exit::Ours(end));
                        event(format!(r#"{{"type":"bye","code":{}}}"#, end.code()))
                    }
                },
                silent = self.line.silence(self.shared.pace.silence) => {
                    self.exit = Some(silent);
                    event(r#"{"type":"bye","code":1001}"#.into())
                }
            }
        };
        Some((Ok(text), self))
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.watch.abort();
        self.shared.posting().remove(&self.key);
        self.line.bye(self.exit.as_ref().unwrap_or(&Exit::Lost));
    }
}

async fn listen(State(Door { shared, secure }): State<Door>, ConnectInfo(from): ConnectInfo<SocketAddr>, headers: HeaderMap) -> Response {
    let slot = match admit(&shared, from, &headers) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let Ok((line, mail, echoes)) = Line::new(&shared, Link { stream: true, secure }, slot.from) else { return StatusCode::SERVICE_UNAVAILABLE.into_response() };
    let (line, key) = (Arc::new(line), format!("{:032x}", rand::random::<u128>()));
    shared.posting().insert(key.clone(), line.clone());
    let beat = heartbeat(shared.pace);
    let first = Some(format!(r#"{{"type":"open","key":"{key}"}}"#));
    let watch = tokio::spawn({
        let (line, shared, key) = (line.clone(), shared.clone(), key.clone());
        async move {
            let why = line.silence(shared.pace.silence + FAREWELL).await;
            shared.posting().remove(&key);
            line.bye(&why);
        }
    });
    let feed = Feed { line, key, shared, mail, echoes, beat, first, exit: None, watch, _slot: slot };
    ([(header::CONTENT_TYPE, "text/event-stream"), (header::CACHE_CONTROL, "no-store")], Body::from_stream(stream::unfold(feed, Feed::next))).into_response()
}

/// La mitad que habla: un mensaje por línea. `n` crece de uno en uno en cada `POST` nuevo.
async fn receive(State(Door { shared, .. }): State<Door>, Segments((key, n)): Segments<(String, u64)>, headers: HeaderMap, body: Body) -> StatusCode {
    if !ours(&headers) {
        return StatusCode::FORBIDDEN;
    }
    // Con esto la web sabe que ya no la esperan y vuelve a empezar.
    let Some(line) = shared.posting().get(&key).cloned() else { return StatusCode::GONE };
    let bytes = match timeout(UPLOAD, to_bytes(body, MAX_POST)).await {
        Ok(Ok(b)) => b,
        Ok(Err(_)) => return StatusCode::PAYLOAD_TOO_LARGE,
        Err(_) => return StatusCode::REQUEST_TIMEOUT,
    };
    line.alive();
    let mut last = line.last.lock().unwrap_or_else(PoisonError::into_inner);
    if n <= *last {
        return StatusCode::NO_CONTENT;
    }
    *last = n;
    let open = String::from_utf8_lossy(&bytes).lines().filter(|l| l.len() <= MAX_MESSAGE).all(|l| line.hear(l));
    if open { StatusCode::NO_CONTENT } else { StatusCode::GONE }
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

async fn serve_phone(socket: WebSocket, line: &Line, mail: Mail, mut echoes: mpsc::Receiver<String>, pace: Pace) -> Exit {
    let (mut sink, mut stream) = socket.split();
    // Leer, escribir y vigilar van por separado: un envío atascado no impide ni oír al móvil
    // ni darse cuenta de que ya no está.
    let read = async {
        loop {
            let m = match stream.next().await {
                Some(Ok(m)) => m,
                Some(Err(e)) => return Exit::Read(e),
                None => return Exit::Lost,
            };
            line.alive();
            match m {
                Message::Text(text) => {
                    if !line.hear(&text) {
                        return Exit::Quit;
                    }
                }
                Message::Close(frame) => return Exit::Goodbye(frame),
                // Los `Ping` los contesta solo el WebSocket, y un `Pong` ya ha contado arriba.
                Message::Ping(_) | Message::Pong(_) | Message::Binary(_) => {}
            }
        }
    };
    let write = async {
        let mut beat = heartbeat(pace);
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
    let exit = tokio::select! { e = read => e, e = write => e, e = line.silence(pace.silence) => e };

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

    static HOME: LazyLock<Lan> = LazyLock::new(|| Lan { ips: vec![Ipv4Addr::LOCALHOST.into()], real: 1 });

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
        let a = start(0, 0, &HOME, None, tx.clone()).unwrap();
        let second = start(a.http, a.https.unwrap(), &HOME, None, tx).unwrap();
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
        let mut s = websocket(start(0, 0, &HOME, None, tx).unwrap().http);
        let wait = Duration::from_secs(5);
        let NetEvent::Open { conn, out, link, from: None } = rx.recv_timeout(wait).unwrap() else { panic!() };
        assert_eq!(link, Link { stream: false, secure: false });
        s.write_all(&frame("esto no es json")).unwrap();
        s.write_all(&frame(r#"{"t":"hop"}"#)).unwrap();
        let NetEvent::Msg { conn: c, msg, .. } = rx.recv_timeout(wait).unwrap() else { panic!() };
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
        let mut s = websocket(start(0, 0, &HOME, None, tx).unwrap().http);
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
        let mut s = websocket(start_with(0, 0, &HOME, None, tx, pace(100, 600)).unwrap().http);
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
        let mut s = websocket(start(0, 0, &HOME, None, tx).unwrap().http);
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
        let port = start(0, 0, &HOME, None, tx).unwrap().http;
        let wait = Duration::from_secs(5);
        let mut old = websocket(port);
        let NetEvent::Open { conn: a, out, .. } = rx.recv_timeout(wait).unwrap() else { panic!() };
        let mut new = websocket(port);
        let NetEvent::Open { conn: b, out: _keep, .. } = rx.recv_timeout(wait).unwrap() else { panic!() };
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
        let ports = start(0, 0, &HOME, None, tx).unwrap();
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
        let NetEvent::Open { conn, out: _keep, .. } = rx.recv_timeout(wait).unwrap() else { panic!() };
        let NetEvent::Msg { conn: c, msg, .. } = rx.recv_timeout(wait).unwrap() else { panic!() };
        assert_eq!((c, msg), (conn, ClientMsg::Stick { x: 0.5, y: -1.0 }));
    }

    // ------------------------------------------------------------ POST y EventSource

    trait Wire: Read + Write {}
    impl<T: Read + Write> Wire for T {}

    /// Un móvil que habla por `POST` y oye por `EventSource`, con o sin cifrar.
    struct Poster {
        port: u16,
        tls: bool,
        ear: Box<dyn Wire>,
        key: String,
        n: u64,
    }

    fn wire(port: u16, tls: bool) -> Box<dyn Wire> {
        if tls { Box::new(secure(port)) } else { Box::new(connect(port)) }
    }

    fn line(s: &mut impl Read) -> String {
        let mut v = Vec::new();
        while !v.ends_with(b"\r\n") {
            let mut b = [0];
            s.read_exact(&mut b).unwrap();
            v.push(b[0]);
        }
        String::from_utf8(v).unwrap().trim_end().into()
    }

    /// El siguiente mensaje del flujo, saltándose los comentarios. `None`: se ha acabado.
    fn heard(s: &mut impl Read) -> Option<serde_json::Value> {
        loop {
            // Va por trozos: largo en hexadecimal, contenido y salto de línea.
            let len = usize::from_str_radix(&line(s), 16).unwrap();
            let mut v = vec![0; len + 2];
            s.read_exact(&mut v).unwrap();
            if len == 0 {
                return None;
            }
            if let Some(json) = std::str::from_utf8(&v).unwrap().trim_end().strip_prefix("data: ") {
                return Some(serde_json::from_str(json).unwrap());
            }
        }
    }

    impl Poster {
        fn new(port: u16, tls: bool) -> Self {
            let mut ear = wire(port, tls);
            ear.write_all(b"GET /sse HTTP/1.1\r\nHost: x\r\nAccept: text/event-stream\r\n\r\n").unwrap();
            assert!(line(&mut ear).starts_with("HTTP/1.1 200"));
            while !line(&mut ear).is_empty() {}
            let open = heard(&mut ear).unwrap();
            assert_eq!(open["type"], "open");
            Self { port, tls, ear, key: open["key"].as_str().unwrap().into(), n: 0 }
        }

        fn raw(&self, n: u64, extra: &str, body: &[u8]) -> u16 {
            let mut s = wire(self.port, self.tls);
            s.write_all(format!("POST /post/{}/{n} HTTP/1.1\r\nHost: x\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n", self.key, body.len()).as_bytes()).unwrap();
            let _ = s.write_all(body);
            line(&mut s)[9..12].parse().unwrap()
        }

        fn post(&mut self, lines: &[&str]) -> u16 {
            self.n += 1;
            self.raw(self.n, "", lines.join("\n").as_bytes())
        }
    }

    const WAIT: Duration = Duration::from_secs(5);

    /// Lo mismo que por WebSocket: mensajes en orden, latidos sin pasar por el juego y buzón.
    #[test]
    fn posting_works_like_the_websocket() {
        for tls in [false, true] {
            let (tx, rx) = crossbeam_channel::unbounded();
            let ports = start(0, 0, &HOME, None, tx).unwrap();
            let mut p = Poster::new(if tls { ports.https.unwrap() } else { ports.http }, tls);
            let NetEvent::Open { conn, out, link, from: None } = rx.recv_timeout(WAIT).unwrap() else { panic!() };
            assert_eq!(link, Link { stream: true, secure: tls });
            assert_eq!(p.post(&[r#"{"t":"grip","on":true}"#, "esto no es json", r#"{"type":"ping","t":7,"rtt":30}"#, r#"{"t":"hop"}"#]), 204);
            let got: Vec<_> = (0..3).map(|_| rx.recv_timeout(WAIT).unwrap()).collect();
            assert!(matches!(&got[..], [NetEvent::Msg { msg: ClientMsg::Grip { on: true, .. }, conn: a, .. }, NetEvent::Echo { rtt, .. }, NetEvent::Msg { msg: ClientMsg::Hop, .. }] if *a == conn && *rtt == 0.03), "{got:?}");
            assert_eq!(heard(&mut p.ear).unwrap(), serde_json::json!({ "type": "pong", "t": 7 }));
            out.send(&ServerMsg::Full);
            assert_eq!(heard(&mut p.ear).unwrap()["t"], "full");
            drop(p);
            assert!(matches!(rx.recv_timeout(WAIT).unwrap(), NetEvent::Closed { conn: c } if c == conn));
        }
    }

    /// Repetir un envío cuya respuesta se perdió no repite el gesto.
    #[test]
    fn a_repeated_post_counts_once() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let p = Poster::new(start(0, 0, &HOME, None, tx).unwrap().http, false);
        let NetEvent::Open { out: _keep, .. } = rx.recv_timeout(WAIT).unwrap() else { panic!() };
        for n in [1, 1, 2, 1, 2] {
            assert_eq!(p.raw(n, "", br#"{"t":"hop"}"#), 204);
        }
        assert_eq!(rx.try_iter().count(), 2);
    }

    /// Sustitución: la vieja se entera del motivo, deja de valer y la nueva sigue.
    #[test]
    fn a_replaced_poster_is_told_why_and_its_key_dies() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let port = start(0, 0, &HOME, None, tx).unwrap().http;
        let mut old = Poster::new(port, false);
        let NetEvent::Open { conn: a, out, .. } = rx.recv_timeout(WAIT).unwrap() else { panic!() };
        let mut new = Poster::new(port, false);
        let NetEvent::Open { conn: b, out: _keep, .. } = rx.recv_timeout(WAIT).unwrap() else { panic!() };
        assert!(b > a);
        out.close(End::Replaced);
        assert_eq!(heard(&mut old.ear).unwrap(), serde_json::json!({ "type": "bye", "code": 4000 }));
        assert_eq!(heard(&mut old.ear), None);
        assert!(matches!(rx.recv_timeout(WAIT).unwrap(), NetEvent::Closed { conn } if conn == a));
        assert_eq!(old.post(&[r#"{"t":"hop"}"#]), 410);
        assert_eq!(new.post(&[r#"{"t":"hop"}"#]), 204);
        assert!(matches!(rx.recv_timeout(WAIT).unwrap(), NetEvent::Msg { conn, .. } if conn == b));
    }

    /// Mientras lata sigue dentro; en cuanto calla, fuera.
    #[test]
    fn a_silent_poster_is_closed() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut p = Poster::new(start_with(0, 0, &HOME, None, tx, pace(100, 700)).unwrap().http, false);
        let NetEvent::Open { out: _keep, .. } = rx.recv_timeout(WAIT).unwrap() else { panic!() };
        for _ in 0..8 {
            std::thread::sleep(Duration::from_millis(200));
            assert_eq!(p.post(&[r#"{"type":"ping","t":1}"#]), 204);
            assert_eq!(heard(&mut p.ear).unwrap()["type"], "pong");
        }
        assert!(rx.is_empty(), "sigue dentro");
        assert_eq!(heard(&mut p.ear).unwrap()["code"], 1001);
        assert!(matches!(rx.recv_timeout(WAIT).unwrap(), NetEvent::Closed { .. }));
        assert!(rx.recv_timeout(Duration::from_millis(1500)).is_err(), "se avisa una sola vez");
    }

    #[test]
    fn rubbish_floods_and_strangers_do_no_harm() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let port = start(0, 0, &HOME, None, tx).unwrap().http;
        let mut p = Poster::new(port, false);
        let NetEvent::Open { out, .. } = rx.recv_timeout(WAIT).unwrap() else { panic!() };
        // Otra página web, una clave inventada, un número absurdo, algo enorme y basura.
        assert_eq!(p.raw(1, "Origin: https://malo.example\r\n", br#"{"t":"hop"}"#), 403);
        assert_eq!(p.raw(1, "Origin: http://x\r\n", br#"{"t":"hop"}"#), 204);
        assert!(matches!(rx.recv_timeout(WAIT).unwrap(), NetEvent::Msg { msg: ClientMsg::Hop, .. }));
        assert_eq!(Poster { port, tls: false, ear: wire(port, false), key: "0".repeat(32), n: 0 }.post(&["{}"]), 410);
        assert_eq!(p.raw(2, "", &vec![b'x'; MAX_POST + 1]), 413);
        let junk: Vec<u8> = (0..20_000).map(|k| (k * 7 % 256) as u8).collect();
        assert_eq!(p.raw(3, "", &junk), 204);
        assert_eq!(p.raw(4, "", format!(r#"{{"t":"action","id":"{}"}}"#, "x".repeat(MAX_MESSAGE)).as_bytes()), 204, "se ignora");
        let deep = "[".repeat(5000);
        assert_eq!(p.raw(5, "", deep.as_bytes()), 204);
        assert!(rx.is_empty());
        // Una riada: se atiende lo que cabe y sigue dentro.
        p.n = 5;
        for _ in 0..4 {
            assert_eq!(p.post(&[r#"{"t":"hop"}"#; 400]), 204);
        }
        let got = rx.try_iter().count();
        assert!((200..1000).contains(&got), "{got}");
        out.send(&ServerMsg::Full);
        assert_eq!(heard(&mut p.ear).unwrap()["t"], "full");
        // Un nombre de Internet que apunte a este PC tampoco vale, aunque la página diga ser suya.
        let mut s = connect(port);
        s.write_all(b"GET /sse HTTP/1.1\r\nHost: malo.example:7878\r\nOrigin: http://malo.example:7878\r\n\r\n").unwrap();
        assert!(line(&mut s).starts_with("HTTP/1.1 403"));
        // Y el WebSocket tampoco se abre desde otra página.
        let mut s = connect(port);
        s.write_all(b"GET /ws HTTP/1.1\r\nHost: x\r\nOrigin: https://malo.example\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n").unwrap();
        assert!(line(&mut s).starts_with("HTTP/1.1 403"));
    }

    #[test]
    fn only_home_names_are_this_pc() {
        for host in ["192.168.1.20", "192.168.1.20:7443", "localhost:7878", "salon", "SALON.local:7443", "pc.home.arpa", "[::1]:7878", "[fe80::1]", "x"] {
            assert!(at_home(host), "{host}");
        }
        for host in ["malo.example", "malo.example:7878", "192.168.1.20.malo.example:7443", "192.168.1.20.nip.io", "local.malo.com"] {
            assert!(!at_home(host), "{host}");
        }
    }

    /// Una riada de latidos no llena la cola del juego.
    #[test]
    fn a_flood_of_heartbeats_does_not_reach_the_game() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let born = Instant::now();
        let mut p = Poster::new(start(0, 0, &HOME, None, tx).unwrap().http, false);
        for _ in 0..8 {
            assert_eq!(p.post(&[r#"{"type":"ping","t":1,"rtt":9}"#; 400]), 204);
        }
        // Lo que cabe de golpe más lo que se gana en lo que tarda la prueba.
        let most = MAX_BURST + MAX_RATE * born.elapsed().as_secs_f32() + 2.0;
        assert!((rx.try_iter().count() as f32) < most);
    }

    #[test]
    fn there_is_a_limit_of_open_connections_and_it_recovers() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let port = start(0, 0, &HOME, None, tx).unwrap().http;
        let mut all: Vec<_> = (0..MAX_CONNECTIONS).map(|_| Poster::new(port, false)).collect();
        assert!(http_get(port, "/sse").starts_with("HTTP/1.1 503"));
        all.clear();
        let end = Instant::now() + WAIT;
        while rx.try_iter().filter(|e| matches!(e, NetEvent::Closed { .. })).count() == 0 {
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(20));
        }
        Poster::new(port, false);
    }
}
