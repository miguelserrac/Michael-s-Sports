//! Puente entre el servidor y el juego: aplica lo que llega de los móviles y les
//! envía la vista que toca cuando cambia.

use std::collections::HashMap;
use std::net::IpAddr;

use bevy::prelude::*;

use super::limits::{Fitting, Held, cedes};
use super::outbox::{End, Outbox};
use super::protocol::*;
use super::server::NetEvent;
use super::{Inbox, Link, NetInfo};
use super::protocol::Button;
use super::menu::{Menu, screen_name};
use crate::avatar::{AvatarLibrary, AvatarSpec};
use crate::input::Nav;
use crate::motion::{Act, Control, Controls, Gesture, Listening, Move, Sample, Side, Signal, Source, Trackers, touch};
use crate::music::{Music, Settings};
use crate::play::court::Centered;
use crate::play::{Match, Phase};
use crate::progress::Progress;
use crate::state::*;
use crate::training::checkup::Checkup;
use crate::ui::{Activate, UiAction, UiPrefs};

/// Segundos entre dos reacciones de la misma persona.
const EMOTE_PAUSE: f32 = 2.0;

/// Margen para volver tras un corte antes de que la CPU coja el mando, en partida y fuera.
const GRACE_PLAYING: f32 = 10.0;
const GRACE_MENU: f32 = 4.0;
/// Lo que se espera el saludo de una conexión. Callada, solo ocupa el sitio de otra.
const HELLO_WAIT: f32 = 10.0;
/// Separación mínima entre dos envíos de lo que cambia sin parar: los textos y
/// el depósito de un mando. Unos 12 por segundo; lo demás sale en el acto.
const FLOW_GAP: f32 = 0.08;

struct Conn {
    out: Outbox,
    link: Link,
    os: Os,
    page: u32,
    born: f32,
    from: Option<IpAddr>,
    /// Cuándo mandó lo último que no fuera un latido.
    used: f32,
    /// Lo último que se le ha mandado, para no repetir.
    view: Option<(PhoneView, Vec<Button>)>,
    view_at: f32,
    /// Asiento que se le ha dicho que tiene. Al juntar la mesa puede cambiar.
    seat: Option<usize>,
}

impl Conn {
    fn send(&self, m: ServerMsg) {
        self.out.send(&m);
    }
}

/// Cuando se mandan las vistas: quien las escriba, que lo haga antes.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct SendViews;

#[derive(Resource, Default)]
struct Conns(HashMap<u64, Conn>);

/// Vista de cada asiento durante la partida. La rellenan los deportes y su marco;
/// en los menús se calcula aquí.
#[derive(Resource, Default)]
pub struct PhoneViews(pub [Option<PhoneView>; MAX_PLAYERS]);

/// Lo que había en los móviles bajo una ventana de la partida: la pausa se pone encima y, al
/// cerrarla, cada uno vuelve a lo suyo, aunque su deporte solo se lo dijera al empezar el turno.
#[derive(Resource, Default)]
struct Covered(Option<[Option<PhoneView>; MAX_PLAYERS]>);

/// Hace vibrar el móvil de un asiento.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Buzz(pub usize, pub Haptic);

/// Un jugador ha mandado una reacción: índice de `EMOTES`.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Emote(pub usize, pub usize);

/// Quién juega con el dedo: personas con el móvil conectado del que no llegan datos de sensores. En
/// la tele llevan una mano.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq)]
pub struct ByTouch(pub [bool; MAX_PLAYERS]);

/// Segundos callado antes de darlo por táctil: quien acaba de entrar o vuelve de un microcorte aún
/// no ha mandado nada.
const TOUCH_AFTER: f32 = 1.5;

/// Un asiento ha estrenado avatar: el pedestal lo celebra con un saltito.
#[derive(Message, Clone, Copy, Debug)]
pub struct AvatarChanged(pub usize);

pub fn plugin(app: &mut App) {
    app.init_resource::<Conns>()
        .init_resource::<PhoneViews>()
        .init_resource::<Covered>()
        .init_resource::<ByTouch>()
        .add_message::<AvatarChanged>()
        .add_message::<Buzz>()
        .add_message::<Emote>()
        .add_message::<Centered>()
        .add_systems(PreUpdate, (uncover, receive, fit_lobby, crate::tour::fit_tour, welcome, by_touch).chain().before(crate::input::keyboard))
        .add_systems(PostUpdate, (menu_views, send_views, send_buzz, send_library).chain().in_set(SendViews));
}

/// El móvil que manda en los menús: el del jugador 1 o, si falta, el primero conectado.
pub fn host(seats: &Seats) -> Option<usize> {
    seats.0.iter().position(Seat::online)
}

fn new_token() -> String {
    format!("{:032x}", rand::random::<u128>())
}

/// Identificador del avatar propio de un móvil. No revela el token completo.
fn own_avatar_id(token: &str) -> String {
    format!("m-{}", &token[..token.len().min(10)])
}

/// Hace lo que un móvil ha pedido con su avatar, si ya le toca.
fn dress(token: &str, f: &mut Fitting, now: f32, seats: &mut ResMut<Seats>, library: &mut ResMut<AvatarLibrary>, changed: &mut MessageWriter<AvatarChanged>) {
    let Some((made, pick)) = f.take(now) else { return };
    let chosen = match pick {
        Some(id) => made.iter().chain(&library.avatars).find(|a| a.id == id).cloned(),
        None => made.clone(),
    };
    if let (Some(a), Some(i)) = (chosen, seats.0.iter().position(|s| s.phone.as_ref().is_some_and(|p| p.token == token))) {
        changed.write_batch(seats.wear(i, a).into_iter().map(AvatarChanged));
    }
    if let Some(a) = made {
        library.upsert(a);
    }
}

/// Con la sala llena, el asiento que alguien que acapara le deja a quien llega desde `from`.
fn spare_seat(seats: &Seats, conns: &Conns, from: Option<IpAddr>, now: f32) -> Option<usize> {
    let boss = host(seats);
    let held: [Option<Held>; MAX_PLAYERS] = std::array::from_fn(|i| {
        let c = conns.0.get(&seats.0[i].phone.as_ref()?.conn?)?;
        Some(Held { ip: c.from, idle: now - c.used, host: boss == Some(i) })
    });
    cedes(&held, from?)
}

fn receive(
    inbox: Res<Inbox>,
    mut conns: ResMut<Conns>,
    mut seats: ResMut<Seats>,
    mut library: ResMut<AvatarLibrary>,
    (mut controls, mut trackers, listening, settings): (ResMut<Controls>, ResMut<Trackers>, Res<Listening>, Res<Settings>),
    screen: Res<State<Screen>>,
    modal: Res<Modal>,
    time: Res<Time<Real>>,
    (mut quiet, mut fitting): (Local<[f32; MAX_PLAYERS]>, Local<HashMap<String, Fitting>>),
    mut nav: MessageWriter<Nav>,
    (mut moves, mut centered): (MessageWriter<Move>, MessageWriter<Centered>),
    mut actions: MessageWriter<Activate>,
    (mut emotes, mut changed): (MessageWriter<Emote>, MessageWriter<AvatarChanged>),
) {
    let now = time.elapsed_secs();
    while let Ok(event) = inbox.0.try_recv() {
        let (conn, msg, at) = match event {
            NetEvent::Open { conn, out, link, from } => {
                conns.0.insert(conn, Conn { out, link, os: Os::Other, page: 0, born: now, from, used: now, view: None, view_at: 0.0, seat: None });
                continue;
            }
            NetEvent::Echo { conn, rtt } => {
                if let Some(i) = seats.by_conn(conn) {
                    trackers.0[i].signal.rtt = Some(rtt);
                }
                continue;
            }
            NetEvent::Closed { conn } => {
                conns.0.remove(&conn);
                // Solo cuenta si era la conexión activa de alguien: una vieja que muere tarde
                // no echa a la que la sustituyó.
                if let Some(i) = seats.bypass_change_detection().hold(conn, now) {
                    info!("Jugador {}: se ha cortado su conexión (conn_id={conn}); se le guarda el sitio", i + 1);
                    // Sin móvil no queda nada pulsado ni inclinado.
                    controls.0[i] = Control::default();
                    trackers.0[i].resume();
                }
                continue;
            }
            NetEvent::Msg { conn, msg, at } => (conn, msg, at),
        };
        if let Some(c) = conns.bypass_change_detection().0.get_mut(&conn) {
            c.used = now;
        }
        if let ClientMsg::Hello { token, hidden, os, page } = msg {
            // Se saluda una vez por conexión, y las ya sustituidas no tienen nada que decir.
            if !conns.0.contains_key(&conn) || seats.by_conn(conn).is_some() {
                continue;
            }
            if let Some(c) = conns.0.get_mut(&conn) {
                (c.os, c.page) = (os, page);
            }
            let valid = token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit());
            let token = if valid { token } else { new_token() };
            let previous = seats.conn_of(&token);
            // Los `conn_id` solo crecen: un saludo rezagado de una conexión anterior no le
            // quita el sitio a la buena. Tampoco una pestaña olvidada a la que está en la mano.
            if let Some(active) = previous.filter(|p| *p > conn || hidden) {
                info!("conn_id={conn} llega {}: sigue activa conn_id={active}", if hidden { "de una pestaña que no se ve" } else { "con retraso" });
                drop_conn(&mut conns, conn, End::Replaced);
                continue;
            }
            let back = seats.0.iter().any(|s| s.phone.as_ref().is_some_and(|p| p.token == token));
            let mut place = seats.join(conn, &token);
            // En partida no se levanta a nadie: quien llega tampoco podría jugar aún.
            if place.is_none()
                && !screen.get().in_game()
                && let Some(i) = spare_seat(&seats, &conns, conns.0.get(&conn).and_then(|c| c.from), now)
                && let Some(p) = seats.0[i].phone.take()
            {
                info!("Jugador {}: no usa el sitio y su IP tiene varios; se le da a conn_id={conn}", i + 1);
                seats.0[i].ready = false;
                controls.0[i] = Control::default();
                if let Some(old) = p.conn {
                    if let Some(c) = conns.0.get(&old) {
                        c.send(ServerMsg::Full);
                    }
                    drop_conn(&mut conns, old, End::Full);
                }
                place = seats.join(conn, &token);
            }
            let Some(i) = place else {
                if let Some(c) = conns.0.get(&conn) {
                    c.send(ServerMsg::Full);
                }
                info!("Sin asientos para conn_id={conn}");
                drop_conn(&mut conns, conn, End::Full);
                continue;
            };
            if let Some(old) = previous {
                info!("Jugador {}: conn_id={old} sustituida por conn_id={conn} con el mismo player_token", i + 1);
                drop_conn(&mut conns, old, End::Replaced);
            }
            // Quien vuelve conserva lo que llevaba puesto; quien estrena sitio recupera el
            // avatar que se hizo otro día.
            if !back && let Some(a) = library.avatars.iter().find(|a| a.id == own_avatar_id(&token)) {
                seats.wear(i, a.clone());
            }
            info!("Jugador {} {} (conn_id={conn})", i + 1, if back { "ha vuelto con su player_token" } else { "conectado" });
            changed.write(AvatarChanged(i));
            continue;
        }
        let Some(i) = seats.by_conn(conn) else { continue };
        match msg {
            ClientMsg::Hello { .. } => unreachable!(),
            ClientMsg::Avatar { mut avatar } => {
                let token = seats.0[i].phone.as_ref().map(|p| p.token.clone()).unwrap_or_default();
                avatar.id = own_avatar_id(&token);
                avatar.sanitize();
                // El que ya lleva no se guarda ni se reenvía a nadie otra vez.
                if seats.0[i].spec == avatar && library.avatars.contains(&avatar) {
                    fitting.entry(token).and_modify(Fitting::keep);
                    continue;
                }
                let f = fitting.entry(token.clone()).or_default();
                f.make(avatar);
                dress(&token, f, now, &mut seats, &mut library, &mut changed);
            }
            ClientMsg::Choose { id } => {
                let token = seats.0[i].phone.as_ref().map(|p| p.token.clone()).unwrap_or_default();
                let waiting = fitting.get(&token).is_some_and(Fitting::waiting);
                if library.avatars.iter().any(|a| a.id == id && (waiting || *a != seats.0[i].spec)) {
                    let f = fitting.entry(token.clone()).or_default();
                    f.pick(id);
                    dress(&token, f, now, &mut seats, &mut library, &mut changed);
                }
            }
            ClientMsg::Nav { dir } => {
                if host(&seats) == Some(i) {
                    nav.write(match dir {
                        NavDir::Up => Nav::Up,
                        NavDir::Down => Nav::Down,
                        NavDir::Left => Nav::Left,
                        NavDir::Right => Nav::Right,
                        NavDir::Ok => Nav::Ok,
                        NavDir::Back => Nav::Back,
                    });
                }
            }
            ClientMsg::Action { id } => {
                // Solo valen los botones que ese móvil tiene ahora mismo en pantalla.
                let offered = conns.0.get(&conn).and_then(|c| c.view.as_ref()).and_then(|(view, tools)| {
                    view.buttons().into_iter().chain(tools).find(|b| b.id == id && !b.soon).and_then(|b| b.action.clone())
                });
                if let Some(a) = offered.filter(|_| host(&seats) == Some(i)) {
                    actions.write(Activate(a));
                }
            }
            ClientMsg::Emote { id } => {
                let watching = conns.0.get(&conn).and_then(|c| c.view.as_ref()).is_some_and(|v| v.0.cheers());
                let playing = screen.get().in_game() && watching && modal.is_none();
                if playing && (id as usize) < EMOTES.len() && now >= quiet[i] {
                    quiet[i] = now + EMOTE_PAUSE;
                    emotes.write(Emote(i, id as usize));
                }
            }
            ClientMsg::Ready { ready } => seats.0[i].ready = ready,
            ClientMsg::Center => {
                centered.write(Centered(i));
            }
            ClientMsg::Motion { s } => {
                let sensitivity = settings.sensitivity(&seats.0[i].spec.id);
                let gesture = listening.0[i].filter(|_| modal.is_none());
                let t = &mut trackers.0[i];
                if let Some(last) = s.iter().take(MAX_BATCH).map(|m| m[0]).rfind(|t| t.is_finite()) {
                    let clock = time.elapsed_secs_f64();
                    t.arrive(last, clock - at.elapsed().as_secs_f64(), clock);
                    t.arrived = Some(at);
                }
                let mut did = vec![];
                for m in s.iter().take(MAX_BATCH) {
                    if let Some(m) = Sample::from_phone(m, |s| t.clock(s)) {
                        t.feed(m, gesture, sensitivity, &mut controls.0[i], &mut did);
                    }
                }
                moves.write_batch(did.into_iter().map(|act| Move { seat: i, act }));
            }
            // Soltar vale siempre: nadie se queda con el botón pulsado.
            ClientMsg::Grip { on: false, touch } => {
                let c = &mut controls.0[i];
                let was = std::mem::take(&mut c.grip);
                if was && !touch && let Some(g) = listening.0[i].filter(|g| g.releases()) {
                    let act = trackers.0[i].release(g, c, settings.sensitivity(&seats.0[i].spec.id));
                    moves.write_batch(act.map(|act| Move { seat: i, act }));
                }
                // Con el dedo, lo tensado lo cuenta el trazo que viene detrás.
                if !touch {
                    controls.0[i].draw = 0.0;
                }
            }
            other => {
                let Some(g) = listening.0[i].filter(|_| modal.is_none()) else { continue };
                let (c, t) = (&mut controls.0[i], &mut trackers.0[i]);
                let act = match other {
                    ClientMsg::Grip { touch, .. } => {
                        t.grab();
                        c.grip = true;
                        c.held = 0.0;
                        if touch {
                            c.source = Source::Touch;
                        }
                        Some(Act::Grab)
                    }
                    ClientMsg::Swipe { x, y, v, c: curve } => {
                        c.source = Source::Touch;
                        t.finger(true);
                        let act = if g == Gesture::Bow { t.release(g, c, 1.0) } else { touch::swipe(g, touch::Swipe { way: Vec2::new(x, y), speed: v, curve }) };
                        c.draw = 0.0;
                        act
                    }
                    ClientMsg::Drag { x, y } => {
                        t.finger(true);
                        touch::drag(g, Vec2::new(x, y), c);
                        None
                    }
                    ClientMsg::Stick { x, y } => {
                        // Al soltar la palanca, la web la manda al centro.
                        t.finger(x != 0.0 || y != 0.0);
                        touch::stick(Vec2::new(x, y), c);
                        None
                    }
                    ClientMsg::Stroke { right } => {
                        let side = if right { Side::Right } else { Side::Left };
                        Some(if g == Gesture::Punch { Act::Swing(crate::motion::Swing::new(0.75).side(side.sign())) } else { Act::Stroke(side, 0.75) })
                    }
                    ClientMsg::Hop => Some(Act::Hop(0.8)),
                    // Solo cuentan las teclas del mando que tiene ahora en la mano.
                    ClientMsg::Key { id } => conns.0.get(&conn).and_then(|c| c.view.as_ref()).is_some_and(|v| v.0.accepts(id)).then_some(Act::Key(id)),
                    _ => None,
                };
                if let Some(act) = act {
                    moves.write(Move { seat: i, act });
                }
            }
        }
    }
    // Los avatares que llegaron demasiado pronto.
    fitting.retain(|token, f| {
        dress(token, f, now, &mut seats, &mut library, &mut changed);
        !f.done(now)
    });
    let silent: Vec<u64> = conns.bypass_change_detection().0.iter().filter(|(id, c)| c.seat.is_none() && now - c.born > HELLO_WAIT && seats.by_conn(**id).is_none()).map(|(id, _)| *id).collect();
    for conn in silent {
        info!("conn_id={conn} no ha saludado en {HELLO_WAIT} s: fuera");
        drop_conn(&mut conns, conn, End::Released);
    }
    // Quien soltó con el brazo aún acelerando y dejó de mandar datos.
    for (i, t) in trackers.0.iter_mut().enumerate() {
        if let Some(act) = t.overdue(settings.sensitivity(&seats.0[i].spec.id)) {
            moves.write(Move { seat: i, act });
        }
    }
    let grace = if screen.get().in_game() { GRACE_PLAYING } else { GRACE_MENU };
    for i in seats.bypass_change_detection().release(now, grace) {
        info!("Jugador {} desconectado: no ha vuelto en {grace} s", i + 1);
        seats.set_changed();
    }
}

/// Muestras que se admiten en un mensaje.
const MAX_BATCH: usize = 32;

fn drop_conn(conns: &mut Conns, conn: u64, end: End) {
    if let Some(c) = conns.0.remove(&conn) {
        c.out.close(end);
    }
}

/// Da a cada móvil su asiento al llegar y cada vez que cambia de sitio.
fn welcome(net: Res<NetInfo>, seats: Res<Seats>, library: Res<AvatarLibrary>, mut trackers: ResMut<Trackers>, mut conns: ResMut<Conns>, mut pages: Local<[(String, u32); MAX_PLAYERS]>) {
    for (i, seat) in seats.0.iter().enumerate() {
        let Some(phone) = &seat.phone else { continue };
        let Some(c) = phone.conn.and_then(|id| conns.bypass_change_detection().0.get_mut(&id)) else { continue };
        if c.seat != Some(i) {
            c.seat = Some(i);
            // Vuelve la misma página al mismo sitio: no hay que centrar otra vez.
            let page = (phone.token.clone(), c.page);
            if c.page != 0 && pages[i] == page { trackers.0[i].resume() } else { trackers.0[i].forget() }
            pages[i] = page;
            let t = &mut trackers.0[i].signal;
            *t = Signal { link: c.link, os: c.os, centered: t.centered, ..default() };
            // Con otro número cambian el color y puede que el papel: se le manda todo.
            c.view = None;
            c.send(ServerMsg::Welcome { seat: i, color: PLAYER_HEX[i], token: phone.token.clone(), fields: field_infos(), look: look_info(), secure: net.secure_port, version: &super::server::VERSION });
            c.send(avatars_msg(&seat.spec, &library));
        }
    }
}

fn by_touch(time: Res<Time<Real>>, seats: Res<Seats>, trackers: Res<Trackers>, mut silent: Local<[f32; MAX_PLAYERS]>, mut touch: ResMut<ByTouch>) {
    let mut now = touch.0;
    for (i, seat) in seats.0.iter().enumerate() {
        let (here, live) = (seat.phone.as_ref().is_some_and(|p| p.conn.is_some()), trackers.live(i));
        silent[i] = if here && !live { silent[i] + time.delta_secs() } else { 0.0 };
        // Mientras dura un corte, lo que fuera.
        now[i] = seat.online() && !live && (now[i] || silent[i] > TOUCH_AFTER);
    }
    touch.set_if_neq(ByTouch(now));
}

fn avatars_msg(mine: &AvatarSpec, library: &AvatarLibrary) -> ServerMsg {
    ServerMsg::Avatars { mine: mine.clone(), library: library.avatars.clone() }
}

fn uncover(mut covered: ResMut<Covered>, mut views: ResMut<PhoneViews>) {
    if covered.0.is_some()
        && let Some(v) = covered.0.take()
    {
        views.0 = v;
    }
}

fn menu_views(
    screen: Res<State<Screen>>,
    lobby: Res<Lobby>,
    seats: Res<Seats>,
    library: Res<AvatarLibrary>,
    prefs: Res<UiPrefs>,
    settings: Res<Settings>,
    (music, progress, (checkup, tour), trackers): (Option<Res<Music>>, Option<Res<Progress>>, (Option<Res<Checkup>>, Option<Res<crate::tour::Tour>>), Res<Trackers>),
    net: Res<NetInfo>,
    session: Res<Session>,
    (modal, game): (Res<Modal>, Res<Match>),
    (mut views, mut covered): (ResMut<PhoneViews>, ResMut<Covered>),
) {
    let host = host(&seats);
    if screen.get().in_game() && modal.is_some() {
        covered.0 = Some(views.0.clone());
    }
    let boss = host.map_or(String::new(), |h| seats.0[h].spec.name.clone());
    let menu = || Menu { screen: *screen.get(), overlay: modal.0, lobby: &lobby, seats: &seats, library: &library, prefs: &prefs, settings: &settings, progress: progress.as_deref(), checkup: checkup.as_deref(), tour: tour.as_deref(), music: music.as_ref().map_or(String::new(), |m| m.status()), secure: net.secure() }.view();
    let wait = |title: &str, text: String, edit: bool| PhoneView::Wait { title: title.into(), text, edit, cheer: false };
    for i in 0..MAX_PLAYERS {
        if !seats.0[i].online() {
            continue;
        }
        let is_host = host == Some(i);
        if screen.get().in_game() {
            // Lo demás lo escriben los deportes y su marco.
            if modal.is_some() {
                views.0[i] = Some(if is_host { menu() } else { wait("Pausa", format!("{boss} ha parado la partida un momento."), false) });
            } else if i >= session.len() || session.players[i].cpu && !(is_host && game.in_menu()) {
                views.0[i] = Some(PhoneView::Wait { title: "¡Partida en marcha!".into(), text: "Entrarás en la próxima. Mientras tanto, ¡anima!".into(), edit: true, cheer: true });
            }
            continue;
        }
        views.0[i] = Some(match screen.get() {
            Screen::PadTest if modal.is_none() => PhoneView::Test {
                title: "Prueba de mando".into(),
                text: if trackers.live(i) { "La tele copia tu móvil. Muévelo y mira.".into() } else { "No llegan datos de los sensores.".into() },
                buttons: if is_host { super::menu::tries(&prefs) } else { vec![] },
            },
            _ if is_host => menu(),
            Screen::Room | Screen::Avatars | Screen::Setup => PhoneView::Lobby {
                title: "¡Estás dentro!".into(),
                text: format!("{boss} está preparando la partida. {}", seats.summary(lobby.players)),
                ready: seats.0[i].ready,
            },
            s => wait("¡Estás dentro!", format!("{boss} está en {}.", screen_name(*s)), true),
        });
    }
}

/// Atajos del anfitrión durante la partida.
fn tools(game: &Match, replay: bool) -> Vec<Button> {
    let mut v = vec![Button::new("pause", "Pausa", UiAction::Open(Overlay::Pause)).style("gris")];
    if replay || game.intro && game.phase == Phase::Center {
        v.insert(0, Button::new("skip", "Saltar", UiAction::Begin).style("verde"));
    }
    if !matches!(game.phase, Phase::Tutorial | Phase::Results) {
        v.push(Button::new("again", "Repetir", UiAction::Again).style("azul"));
    }
    if game.phase != Phase::Results {
        v.push(Button::new("menu", "Menú", UiAction::ExitToMenu).style("gris"));
    }
    v
}

fn send_views(screen: Res<State<Screen>>, game: Res<Match>, replay: Option<Res<crate::play::replay::Replay>>, modal: Res<Modal>, seats: Res<Seats>, views: Res<PhoneViews>, time: Res<Time<Real>>, mut conns: ResMut<Conns>) {
    let clock = time.elapsed_secs();
    let host = host(&seats);
    for (i, (seat, view)) in seats.0.iter().zip(&views.0).enumerate() {
        let conn = seat.phone.as_ref().and_then(|p| p.conn).and_then(|id| conns.0.get_mut(&id));
        let (Some(c), Some(v)) = (conn, view) else { continue };
        let tools = if host == Some(i) && modal.is_none() && screen.get().in_game() { tools(&game, replay.as_ref().is_some_and(|r| r.active())) } else { vec![] };
        let now = (v.clone(), tools);
        if c.view.as_ref() == Some(&now) {
            continue;
        }
        // Lo que se queda esperando no se pierde: en cuanto toca, sale lo último que haya.
        let flow = c.view.as_ref().is_some_and(|(v, tools)| now.0.only_text_changed(v) && *tools == now.1);
        if flow && clock - c.view_at < FLOW_GAP {
            continue;
        }
        c.send(ServerMsg::View { view: now.0.clone(), tools: now.1.clone() });
        (c.view, c.view_at) = (Some(now), clock);
    }
}

fn send_buzz(mut events: MessageReader<Buzz>, seats: Res<Seats>, conns: Res<Conns>) {
    for Buzz(i, kind) in events.read() {
        if let Some(c) = seats.0.get(*i).and_then(|s| s.phone.as_ref()).and_then(|p| p.conn).and_then(|id| conns.0.get(&id)) {
            c.send(kind.message());
        }
    }
}

/// Reenvía la biblioteca cuando cambia, para que todos vean los avatares nuevos.
/// Y a cada uno el suyo cuando se lo cambian desde la tele.
fn send_library(library: Res<AvatarLibrary>, seats: Res<Seats>, conns: Res<Conns>, mut worn: Local<[AvatarSpec; MAX_PLAYERS]>) {
    for (seat, worn) in seats.0.iter().zip(worn.iter_mut()) {
        if !library.is_changed() && *worn == seat.spec {
            continue;
        }
        *worn = seat.spec.clone();
        if let Some(c) = seat.phone.as_ref().and_then(|p| p.conn).and_then(|id| conns.0.get(&id)) {
            c.send(avatars_msg(&seat.spec, &library));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossbeam_channel::Sender;
    use crate::network::outbox::{Mail, outbox};
    use bevy::time::TimeUpdateStrategy;
    use std::time::{Duration, Instant};

    fn app() -> (App, Sender<NetEvent>) {
        let (tx, rx) = crossbeam_channel::unbounded();
        let library = AvatarLibrary::default();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .init_state::<Screen>()
            .insert_resource(Seats::new(&library))
            .insert_resource(library)
            .init_resource::<Lobby>()
            .init_resource::<Session>()
            .init_resource::<Modal>()
            .init_resource::<UiPrefs>()
            .init_resource::<Settings>()
            .add_message::<Activate>()
            .add_message::<Nav>()
            .init_resource::<Match>()
            .init_resource::<Progress>()
            .init_resource::<crate::tour::Tour>()
            .init_resource::<NetInfo>()
            .insert_resource(Inbox(rx));
        crate::motion::plugin(&mut app);
        plugin(&mut app);
        (app, tx)
    }

    fn connect(tx: &Sender<NetEvent>, conn: u64, token: &str) -> Mail {
        let (out, rx) = outbox();
        tx.send(NetEvent::Open { conn, out, link: Link::default(), from: None }).unwrap();
        msg(tx, conn, ClientMsg::Hello { token: token.into(), hidden: false, os: Os::Android, page: 7 });
        rx
    }

    /// Un microcorte no descentra el mando; una página nueva, sí.
    #[test]
    fn the_same_page_comes_back_centred() {
        let (mut app, tx) = app();
        let token = "0123456789abcdef0123456789abcdef";
        let hello = |conn, page| {
            let (out, rx) = outbox();
            tx.send(NetEvent::Open { conn, out, link: Link::default(), from: None }).unwrap();
            msg(&tx, conn, ClientMsg::Hello { token: token.into(), hidden: false, os: Os::Android, page });
            rx
        };
        // Girado en el suelo hacia la izquierda, como quien tiene la tele a ese lado.
        let sample = |t: f64, turn: f64| [t, 0.0, 0.0, (turn / 2.0).sin(), (turn / 2.0).cos(), 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let looks = |app: &App| app.world().resource::<Trackers>().0[0].blade().to_euler(EulerRot::YXZ).0;
        let _a = hello(1, 5);
        app.update();
        msg(&tx, 1, ClientMsg::Motion { s: vec![sample(1.0, 1.0), sample(1.2, 1.0)] });
        msg(&tx, 1, ClientMsg::Center);
        app.update();
        tx.send(NetEvent::Closed { conn: 1 }).unwrap();
        app.update();
        let _b = hello(2, 5);
        app.update();
        msg(&tx, 2, ClientMsg::Motion { s: vec![sample(2.0, 1.5)] });
        app.update();
        assert!((looks(&app) - 0.5).abs() < 0.01, "{}", looks(&app));
        let _c = hello(3, 6);
        app.update();
        msg(&tx, 3, ClientMsg::Motion { s: vec![sample(1.0, 1.5)] });
        app.update();
        assert!(looks(&app).abs() < 0.01);
    }

    /// Quien entra y no saluda no ocupa sitio para siempre; quien está jugando, sí.
    #[test]
    fn a_silent_connection_is_shown_the_door() {
        let (mut app, tx) = app();
        let _a = connect(&tx, 1, "");
        let (out, _rx) = outbox();
        tx.send(NetEvent::Open { conn: 2, out, link: Link::default(), from: None }).unwrap();
        app.update();
        wait(&mut app, HELLO_WAIT + 1.0);
        let conns = &app.world().resource::<Conns>().0;
        assert!(conns.contains_key(&1) && !conns.contains_key(&2));
    }

    fn drain(rx: &mut Mail) -> Vec<serde_json::Value> {
        std::iter::from_fn(|| rx.try_next().and_then(Result::ok))
            .map(|s| serde_json::from_str(&s).unwrap())
            .collect()
    }

    /// Deja pasar el tiempo real de golpe.
    fn wait(app: &mut App, seconds: f32) {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(seconds)));
        app.update();
        app.insert_resource(TimeUpdateStrategy::Automatic);
    }

    #[test]
    fn hello_seats_the_phone_and_sends_its_view() {
        let (mut app, tx) = app();
        let mut a = connect(&tx, 1, "");
        let mut b = connect(&tx, 2, "");
        app.update();
        let (a, b) = (drain(&mut a), drain(&mut b));
        assert_eq!(a[0]["t"], "welcome");
        assert_eq!((a[0]["seat"].as_u64(), b[0]["seat"].as_u64()), (Some(0), Some(1)));
        assert_eq!(a[0]["token"].as_str().unwrap().len(), 32);
        assert_eq!(a[1]["library"].as_array().unwrap().len(), 16);
        let view = |v: &[serde_json::Value]| v.iter().rev().find(|m| m["t"] == "view").unwrap()["view"]["screen"].clone();
        assert_eq!((view(&a), view(&b)), ("menu".into(), "wait".into()));
    }

    #[test]
    fn views_are_sent_only_when_they_change() {
        let (mut app, tx) = app();
        let mut a = connect(&tx, 1, "");
        app.update();
        app.update();
        drain(&mut a);
        app.update();
        app.update();
        assert!(drain(&mut a).is_empty());
    }

    #[test]
    fn saved_avatar_is_kept_for_that_phone() {
        let (mut app, tx) = app();
        let token = "0123456789abcdef0123456789abcdef";
        let _a = connect(&tx, 1, token);
        let avatar = AvatarSpec { name: "Begoña".into(), hair: 77, id: "pre-1".into(), ..default() };
        msg(&tx, 1, ClientMsg::Avatar { avatar });
        app.update();
        let lib = app.world().resource::<AvatarLibrary>();
        assert_eq!(lib.avatars.len(), 17, "no pisa los predefinidos");
        assert_eq!(lib.avatars[0].name, "Paquito");
        let spec = &app.world().resource::<Seats>().0[0].spec;
        assert_eq!(spec.name, "Begoña");
        assert!((spec.hair as usize) < crate::avatar::spec::HAIR_NAMES.len());

        // Al reconectar recupera asiento y avatar aunque la baja llegue tarde.
        let _b = connect(&tx, 2, token);
        tx.send(NetEvent::Closed { conn: 1 }).unwrap();
        app.update();
        let seats = app.world().resource::<Seats>();
        assert!(seats.0[0].online() && !seats.0[1].online());
        assert_eq!(seats.0[0].spec.name, "Begoña");
    }

    fn token(n: u64) -> String {
        format!("{n:032x}")
    }

    fn connect_from(tx: &Sender<NetEvent>, conn: u64, ip: u8) -> Mail {
        let (out, rx) = outbox();
        tx.send(NetEvent::Open { conn, out, link: Link::default(), from: Some([192, 168, 1, ip].into()) }).unwrap();
        msg(tx, conn, ClientMsg::Hello { token: token(conn), hidden: false, os: Os::Android, page: 7 });
        rx
    }

    /// Un aparato que coge todos los sitios y no los usa no deja fuera a los demás; una familia que
    /// juega tras un repetidor los conserva.
    #[test]
    fn one_device_cannot_keep_everybody_out() {
        for using in [true, false] {
            let (mut app, tx) = app();
            let mut mails: Vec<_> = (1..=8).map(|n| connect_from(&tx, n, 66)).collect();
            app.update();
            assert_eq!(app.world().resource::<Seats>().online(), 8, "ocho móviles con la misma IP caben");
            wait(&mut app, 70.0);
            if using {
                (1..=8).for_each(|n| msg(&tx, n, ClientMsg::Ready { ready: n % 2 == 0 }));
                app.update();
            }
            let _new = connect_from(&tx, 20, 7);
            app.update();
            let seats = app.world().resource::<Seats>();
            assert_eq!(seats.by_conn(20).is_some(), !using);
            assert!(seats.by_conn(1).is_some(), "a quien lleva los menús no se le echa");
            assert_eq!(seats.online(), 8);
            let told = mails.iter_mut().map(|m| drain(m).iter().filter(|m| m["t"] == "full").count()).sum::<usize>();
            assert_eq!(told, usize::from(!using), "a quien pierde el sitio se le dice");
        }
    }

    /// Durante la partida no se le quita el sitio a nadie, por quieto que esté.
    #[test]
    fn nobody_loses_the_seat_in_a_match() {
        let (mut app, tx) = app();
        let _mails: Vec<_> = (1..=8).map(|n| connect_from(&tx, n, 66)).collect();
        app.update();
        enter(&mut app, Screen::Match, 8);
        wait(&mut app, 70.0);
        let _new = connect_from(&tx, 20, 7);
        app.update();
        assert!(app.world().resource::<Seats>().by_conn(20).is_none());
    }

    /// El mismo avatar otra vez no llega ni al disco ni a los demás; y de muchos seguidos, el primero y el último.
    #[test]
    fn repeated_and_hasty_avatars_cost_nothing() {
        let (mut app, tx) = app();
        let mut mails = [connect_from(&tx, 1, 2), connect_from(&tx, 2, 3)];
        app.update();
        app.update();
        // Con su propio reloj: en una máquina cargada, cien fotogramas pueden ser más de un segundo.
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(1)));
        let named = |n: &str| ClientMsg::Avatar { avatar: AvatarSpec { name: n.into(), ..default() } };
        let sent = |mails: &mut [Mail; 2]| mails.iter_mut().map(|m| drain(m).iter().filter(|m| m["t"] == "avatars").count()).sum::<usize>();
        sent(&mut mails);
        msg(&tx, 1, named("Ana"));
        app.update();
        assert_eq!(sent(&mut mails), 2, "el nuevo lo ven los dos");
        for _ in 0..50 {
            msg(&tx, 1, named("Ana"));
            app.update();
        }
        assert_eq!(sent(&mut mails), 0);
        let name = |app: &App| app.world().resource::<Seats>().0[0].spec.name.clone();
        for n in 0..50 {
            msg(&tx, 1, named(&format!("Ana {n}")));
            app.update();
        }
        assert_eq!(name(&app), "Ana", "demasiado pronto");
        assert_eq!(sent(&mut mails), 0);
        wait(&mut app, 1.1);
        assert_eq!(name(&app), "Ana 49", "pero el último no se pierde");
        assert_eq!(app.world().resource::<AvatarLibrary>().avatars.last().unwrap().name, "Ana 49");
        app.update();
        assert_eq!(sent(&mut mails), 2);
    }

    fn msg(tx: &Sender<NetEvent>, conn: u64, msg: ClientMsg) {
        tx.send(NetEvent::Msg { conn, msg, at: Instant::now() }).unwrap();
    }

    fn last_view(v: &[serde_json::Value]) -> serde_json::Value {
        v.iter().rev().find(|m| m["t"] == "view").expect("sin vista").clone()
    }

    fn enter(app: &mut App, s: Screen, players: usize) {
        let mut lobby = app.world_mut().resource_mut::<Lobby>();
        lobby.players = players;
        let session = Session::start(app.world().resource::<Lobby>(), app.world().resource::<Seats>());
        app.insert_resource(session);
        app.world_mut().resource_mut::<NextState<Screen>>().set(s);
        app.update();
    }

    /// Recargar la página o perder la señal a mitad de partida no cambia nada: el mismo
    /// `player_token` devuelve el mismo sitio, el mismo avatar y la vista que tocaba.
    #[test]
    fn player_token_brings_back_the_same_seat_and_avatar_mid_game() {
        let (mut app, tx) = app();
        let mut phones: Vec<_> = (0..3).map(|i| connect(&tx, i, "")).collect();
        app.update();
        let token = drain(&mut phones[1])[0]["token"].as_str().unwrap().to_string();
        // Lleva un avatar elegido de la biblioteca, no el suyo.
        msg(&tx, 1, ClientMsg::Avatar { avatar: AvatarSpec { name: "Mío".into(), ..default() } });
        msg(&tx, 1, ClientMsg::Choose { id: "pre-7".into() });
        app.update();
        enter(&mut app, Screen::Match, 3);
        app.world_mut().resource_mut::<PhoneViews>().0[1] = Some(PhoneView::Watch { title: "Turno de Ana".into(), text: "".into() });
        app.update();

        tx.send(NetEvent::Closed { conn: 1 }).unwrap();
        app.update();
        let playing = |app: &App| {
            let (seats, session) = (app.world().resource::<Seats>(), app.world().resource::<Session>());
            seats.0[1].online() && !session.automatic(seats, 1)
        };
        wait(&mut app, GRACE_PLAYING - 1.0);
        assert!(playing(&app), "un microcorte no mete a la CPU");
        wait(&mut app, 1.5);
        assert!(!playing(&app), "pero nadie se queda parado esperando");
        assert_eq!(app.world().resource::<Session>().len(), 3, "nadie sale de la partida");

        let mut again = connect(&tx, 9, &token);
        app.update();
        let got = drain(&mut again);
        assert_eq!((got[0]["t"].as_str(), got[0]["seat"].as_u64(), got[0]["token"].as_str()), (Some("welcome"), Some(1), Some(token.as_str())));
        assert_eq!(got[1]["mine"]["id"], "pre-7");
        assert_eq!(last_view(&got)["view"]["screen"], "watch", "vuelve justo a donde estaba");
        let seats = app.world().resource::<Seats>();
        assert_eq!((seats.0[1].spec.id.as_str(), seats.by_conn(9)), ("pre-7", Some(1)));
    }

    #[test]
    fn menu_buttons_act_only_when_offered_and_only_for_the_host() {
        let (mut app, tx) = app();
        let (mut a, _b) = (connect(&tx, 1, ""), connect(&tx, 2, ""));
        app.update();
        let v = last_view(&drain(&mut a));
        assert_eq!((v["view"]["screen"].as_str(), v["view"]["groups"][0]["buttons"][0]["id"].as_str()), (Some("menu"), Some("enter")));
        for (conn, id) in [(1, "enter"), (2, "enter"), (1, "begin"), (1, "rm -rf"), (1, "avatar")] {
            msg(&tx, conn, ClientMsg::Action { id: id.into() });
        }
        app.update();
        let acts: Vec<_> = app.world_mut().resource_mut::<Messages<Activate>>().drain().map(|a| a.0).collect();
        assert_eq!(acts, [UiAction::Goto(Screen::Room)]);
    }

    #[test]
    fn begin_button_starts_the_match_from_the_host_phone() {
        let (mut app, tx) = app();
        let (_a, mut b) = (connect(&tx, 1, ""), connect(&tx, 2, ""));
        app.update();
        enter(&mut app, Screen::Match, 2);
        for i in 0..2 {
            let buttons = if i == 0 { vec![Button::new("begin", "¡Comenzar!", UiAction::Begin).style("grande")] } else { vec![] };
            app.world_mut().resource_mut::<PhoneViews>().0[i] = Some(PhoneView::Lesson { title: "Bolos".into(), steps: vec![], gesture: Gesture::Bowl, strap: true, ready: Some(false), buttons });
        }
        app.update();
        let v = last_view(&drain(&mut b));
        assert_eq!((v["view"]["screen"].as_str(), v["view"]["buttons"].as_array().map(Vec::len)), (Some("lesson"), Some(0)));
        for conn in [2, 1] {
            msg(&tx, conn, ClientMsg::Action { id: "begin".into() });
        }
        app.update();
        let acts: Vec<_> = app.world_mut().resource_mut::<Messages<Activate>>().drain().map(|a| a.0).collect();
        assert_eq!(acts, [UiAction::Begin], "solo cuenta el del anfitrión");
        // Pero cada uno dice cuándo está listo, y puede desdecirse.
        assert_eq!(v["view"]["ready"].as_bool(), Some(false));
        for ready in [true, false] {
            msg(&tx, 2, ClientMsg::Ready { ready });
            app.update();
            assert_eq!([0, 1].map(|i| app.world().resource::<Seats>().0[i].ready), [false, ready]);
        }
    }

    #[test]
    fn only_those_watching_can_cheer_and_not_all_the_time() {
        let (mut app, tx) = app();
        let (_a, _b) = (connect(&tx, 1, ""), connect(&tx, 2, ""));
        app.update();
        let send = |conn, id| msg(&tx, conn, ClientMsg::Emote { id });
        send(1, 0);
        app.update();
        assert!(app.world().resource::<Messages<Emote>>().is_empty(), "en los menús no hay a quién ponérselo");
        enter(&mut app, Screen::Match, 2);
        app.world_mut().resource_mut::<PhoneViews>().0[0] = Some(PhoneView::Watch { title: "".into(), text: "".into() });
        pad(&mut app, 1, true, Pad::new(Gesture::Bowl));
        for (conn, id) in [(1, 1), (1, 2), (2, 3), (1, 9)] {
            send(conn, id);
        }
        app.update();
        let got: Vec<_> = app.world_mut().resource_mut::<Messages<Emote>>().drain().collect();
        assert_eq!(got, [Emote(0, 1)]);
        // Quien ha llegado con la partida empezada la está viendo: también anima.
        let _late = connect(&tx, 3, "");
        app.update();
        send(3, 2);
        app.update();
        let got: Vec<_> = app.world_mut().resource_mut::<Messages<Emote>>().drain().collect();
        assert_eq!(got, [Emote(2, 2)]);
    }

    /// Reconectar deprisa con el mismo `player_token`: la conexión nueva manda, la vieja se
    /// cierra, y nada de lo que la vieja diga o haga después toca al jugador.
    #[test]
    fn a_new_conn_id_replaces_the_old_one_for_good() {
        let (mut app, tx) = app();
        let token = "0123456789abcdef0123456789abcdef";
        let old = connect(&tx, 1, token);
        app.update();
        enter(&mut app, Screen::Match, 2);
        let new = connect(&tx, 2, token);
        app.update();
        let last = std::iter::from_fn(|| old.try_next()).find(Result::is_err);
        assert_eq!(last, Some(Err(End::Replaced)), "la vieja se cierra con su motivo");

        // Un saludo rezagado, una pulsación y, por fin, su muerte.
        msg(&tx, 1, ClientMsg::Hello { token: token.into(), hidden: false, os: Os::Other, page: 0 });
        msg(&tx, 1, ClientMsg::Center);
        tx.send(NetEvent::Closed { conn: 1 }).unwrap();
        app.update();
        wait(&mut app, GRACE_PLAYING * 3.0);
        let seats = app.world().resource::<Seats>();
        assert_eq!((seats.online(), seats.by_conn(2)), (1, Some(0)));
        assert!(app.world().resource::<Messages<Centered>>().is_empty());
        assert!(std::iter::from_fn(|| new.try_next()).all(|m| m.is_ok()), "la nueva sigue abierta");
        // Y sigue mandando.
        msg(&tx, 2, ClientMsg::Center);
        app.update();
        assert_eq!(app.world().resource::<Messages<Centered>>().len(), 1);
    }

    /// Los saludos pueden llegar cambiados de orden si el de la conexión vieja iba de camino.
    #[test]
    fn a_late_hello_from_an_older_connection_is_turned_away() {
        let (mut app, tx) = app();
        let token = "0123456789abcdef0123456789abcdef";
        let new = connect(&tx, 8, token);
        let old = connect(&tx, 7, token);
        app.update();
        assert_eq!(app.world().resource::<Seats>().by_conn(8), Some(0));
        assert_eq!(old.try_next(), Some(Err(End::Replaced)));
        assert!(matches!(new.try_next(), Some(Ok(_))));
    }

    /// Una pestaña olvidada que reconecta sola no le quita el mando a la que se está usando,
    /// pero sí recupera su sitio si no lo tiene nadie.
    #[test]
    fn a_hidden_tab_does_not_steal_the_seat() {
        let (mut app, tx) = app();
        let token = "0123456789abcdef0123456789abcdef";
        let _in_hand = connect(&tx, 1, token);
        let hidden = |conn| {
            let (out, mail) = outbox();
            tx.send(NetEvent::Open { conn, out, link: Link::default(), from: None }).unwrap();
            msg(&tx, conn, ClientMsg::Hello { token: token.into(), hidden: true, os: Os::Other, page: 0 });
            mail
        };
        let forgotten = hidden(2);
        app.update();
        assert_eq!(app.world().resource::<Seats>().by_conn(1), Some(0));
        assert_eq!(forgotten.try_next(), Some(Err(End::Replaced)));
        tx.send(NetEvent::Closed { conn: 1 }).unwrap();
        let _back = hidden(3);
        app.update();
        assert_eq!(app.world().resource::<Seats>().by_conn(3), Some(0));
    }

    /// Un marcador que cambia en cada fotograma no sale 60 veces por segundo; encender o
    /// apagar el mando, sí al momento.
    #[test]
    fn running_texts_are_throttled_but_controls_are_not() {
        let (mut app, tx) = app();
        let mut a = connect(&tx, 1, "");
        app.update();
        enter(&mut app, Screen::Match, 1);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let mut show = |text: String, enabled| {
            app.world_mut().resource_mut::<PhoneViews>().0[0] = Some(PhoneView::Pad { title: "".into(), text, enabled, pad: Pad::new(Gesture::Bowl) });
            app.update();
            drain(&mut a)
        };
        show("".into(), true);
        let sent: usize = (0..60).map(|k| show(format!("{k} km"), true).len()).sum();
        assert!((8..=15).contains(&sent), "{sent} en un segundo");
        assert_eq!(show("59 km".into(), false).len(), 1);
        // El último valor siempre acaba llegando.
        show("fin".into(), false);
        let rest: Vec<_> = (0..6).flat_map(|_| show("fin".into(), false)).collect();
        assert_eq!(last_view(&rest)["view"]["text"], "fin");
    }

    #[test]
    fn buzz_reaches_only_its_phone() {
        let (mut app, tx) = app();
        let (mut a, mut b) = (connect(&tx, 1, ""), connect(&tx, 2, ""));
        app.update();
        drain(&mut a);
        drain(&mut b);
        app.world_mut().write_message(Buzz(1, Haptic::Turn));
        app.world_mut().write_message(Buzz(6, Haptic::Turn));
        app.update();
        assert!(drain(&mut a).is_empty());
        assert_eq!(drain(&mut b)[0]["t"], "buzz");
    }

    #[test]
    fn avatars_reach_every_phone_wherever_they_change() {
        let (mut app, tx) = app();
        let (mut a, mut b) = (connect(&tx, 1, ""), connect(&tx, 2, ""));
        app.update();
        drain(&mut a);
        drain(&mut b);
        // Desde un móvil.
        msg(&tx, 1, ClientMsg::Avatar { avatar: AvatarSpec { name: "Nuevo".into(), hat: 3, ..default() } });
        app.update();
        for rx in [&mut a, &mut b] {
            let got = drain(rx);
            let m = got.iter().find(|m| m["t"] == "avatars").expect("sin avatares");
            assert!(m["library"].as_array().unwrap().iter().any(|x| x["name"] == "Nuevo" && x["hat"] == 3));
        }
        // Desde la tele, a quien se lo han cambiado.
        app.world_mut().resource_mut::<Seats>().0[1].spec.name = "Tele".into();
        app.update();
        assert!(drain(&mut a).iter().all(|m| m["t"] != "avatars"));
        assert_eq!(drain(&mut b)[0]["mine"]["name"], "Tele");
    }

    #[test]
    fn only_the_host_navigates_and_strangers_are_ignored() {
        let (mut app, tx) = app();
        let _a = connect(&tx, 1, "");
        let _b = connect(&tx, 2, "");
        let nav = |conn| NetEvent::Msg { conn, msg: ClientMsg::Nav { dir: NavDir::Ok }, at: Instant::now() };
        for conn in [1, 2, 99] {
            tx.send(nav(conn)).unwrap();
        }
        app.update();
        assert_eq!(app.world().resource::<Messages<Nav>>().len(), 1);
    }

    #[test]
    fn ninth_phone_is_told_it_is_full() {
        let (mut app, tx) = app();
        let _keep: Vec<_> = (0..8).map(|i| connect(&tx, i, "")).collect();
        let mut extra = connect(&tx, 8, "");
        app.update();
        assert_eq!(drain(&mut extra)[0]["t"], "full");
    }

    /// El total sube solo si no cabe la gente, y nunca hay más CPU de la cuenta.
    #[test]
    fn a_new_phone_always_fits_in_the_lobby() {
        let (mut app, tx) = app();
        app.world_mut().resource_mut::<NextState<Screen>>().set(Screen::Setup);
        app.world_mut().resource_mut::<Lobby>().players = 2;
        let _keep: Vec<_> = (0..3).map(|i| connect(&tx, i, "")).collect();
        app.update();
        assert_eq!(app.world().resource::<Lobby>().players, 3);
        let session = Session::start(app.world().resource::<Lobby>(), app.world().resource::<Seats>());
        assert!(session.players.iter().all(|p| !p.cpu));
    }

    /// Al irse alguien y encoger la mesa, quien cambia de sitio recibe su número nuevo.
    #[test]
    fn moving_seats_tells_the_phone() {
        let (mut app, tx) = app();
        app.world_mut().resource_mut::<NextState<Screen>>().set(Screen::Setup);
        let mut phones: Vec<_> = (0..3).map(|i| connect(&tx, i, "")).collect();
        app.update();
        drain(&mut phones[2]);
        tx.send(NetEvent::Closed { conn: 0 }).unwrap();
        app.world_mut().resource_mut::<Lobby>().players = 2;
        app.update();
        assert!(drain(&mut phones[2]).iter().all(|m| m["t"] != "welcome"), "aún puede volver");
        wait(&mut app, GRACE_MENU + 0.5);
        app.world_mut().resource_mut::<Lobby>().players = 2;
        app.update();
        let got = drain(&mut phones[2]);
        let hello = got.iter().find(|m| m["t"] == "welcome").expect("sin aviso");
        assert_eq!((hello["seat"].as_u64(), hello["color"].as_str()), (Some(1), Some(PLAYER_HEX[1])));
    }

    fn pad(app: &mut App, i: usize, enabled: bool, pad: Pad) {
        app.world_mut().resource_mut::<PhoneViews>().0[i] = Some(PhoneView::Pad { title: "".into(), text: "".into(), enabled, pad });
        app.update();
    }

    fn moves(app: &mut App) -> Vec<(usize, Act)> {
        app.world_mut().resource_mut::<Messages<Move>>().drain().map(|m| (m.seat, m.act)).collect()
    }

    /// Sensores y mando táctil acaban en lo mismo, y solo cuentan con el mando encendido.
    #[test]
    fn sensors_and_touch_reach_the_game_the_same_way() {
        let (mut app, tx) = app();
        let _keep = [connect(&tx, 1, ""), connect(&tx, 2, "")];
        app.update();
        enter(&mut app, Screen::Match, 2);
        msg(&tx, 2, ClientMsg::Swipe { x: 0.1, y: 0.6, v: 3.0, c: 0.0 });
        app.update();
        assert!(moves(&mut app).is_empty(), "sin mando no hay gestos");
        for i in 0..2 {
            pad(&mut app, i, true, Pad::new(Gesture::Racket));
            app.world_mut().resource_mut::<Listening>().0[i] = Some(Gesture::Racket);
        }
        // Un golpe hacia la izquierda: el móvil gira sobre su vertical (z del W3C).
        let s: Vec<[f64; 11]> = (0..36).map(|k| {
            let t = k as f64 / 60.0;
            [t, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 14.0 * (-((t - 0.25) / 0.08).powi(2)).exp(), 0.0, 0.0, 0.0]
        }).collect();
        msg(&tx, 1, ClientMsg::Motion { s });
        msg(&tx, 1, ClientMsg::Motion { s: vec![[f64::NAN; 11], [9.0; 11]] });
        msg(&tx, 2, ClientMsg::Swipe { x: -0.5, y: 0.1, v: 3.0, c: 0.0 });
        app.update();
        let got = moves(&mut app);
        assert_eq!(got.len(), 2, "{got:?}");
        for (i, act) in got {
            let Act::Swing(s) = act else { panic!("{act:?}") };
            assert!(s.side < -0.5 && s.power > 0.7, "{i}: {s:?}");
        }
        let c = app.world().resource::<Controls>();
        assert_eq!((c.0[0].source, c.0[1].source), (Source::Sensors, Source::Touch));
        assert!(app.world().resource::<Trackers>().live(0) && !app.world().resource::<Trackers>().live(1));
    }

    #[test]
    fn the_grip_is_released_when_the_phone_goes_away() {
        let (mut app, tx) = app();
        let _a = connect(&tx, 1, "");
        app.update();
        enter(&mut app, Screen::Match, 1);
        pad(&mut app, 0, true, Pad::new(Gesture::Bowl).grip("Coger"));
        app.world_mut().resource_mut::<Listening>().0[0] = Some(Gesture::Bowl);
        msg(&tx, 1, ClientMsg::Grip { on: true, touch: false });
        app.update();
        assert!(app.world().resource::<Controls>().0[0].grip);
        assert_eq!(moves(&mut app), [(0, Act::Grab)]);
        // Soltar sin gesto anula el lanzamiento.
        msg(&tx, 1, ClientMsg::Grip { on: false, touch: false });
        msg(&tx, 1, ClientMsg::Grip { on: true, touch: false });
        app.update();
        assert_eq!(moves(&mut app), [(0, Act::Drop), (0, Act::Grab)]);
        tx.send(NetEvent::Closed { conn: 1 }).unwrap();
        app.update();
        assert!(!app.world().resource::<Controls>().0[0].grip);
    }

    /// La mano de la tele: solo con el móvil dentro, callado un rato y sin sensores.
    #[test]
    fn the_hand_is_for_phones_without_sensors() {
        let (mut app, tx) = app();
        let _mails = [connect(&tx, 1, ""), connect(&tx, 2, "")];
        app.update();
        let hands = |app: &App| app.world().resource::<ByTouch>().0;
        assert!(!hands(&app).contains(&true), "recién llegados, no se sabe");
        for _ in 0..3 {
            msg(&tx, 1, ClientMsg::Motion { s: vec![[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]] });
            wait(&mut app, 0.8);
        }
        assert_eq!(hands(&app)[..3], [false, true, false], "uno con sensores, otro tocando y un sitio de la CPU");
        tx.send(NetEvent::Closed { conn: 2 }).unwrap();
        app.update();
        assert!(hands(&app)[1], "un microcorte no la quita");
        wait(&mut app, GRACE_MENU + 1.0);
        app.update();
        assert!(!hands(&app)[1], "sin móvil lo lleva la CPU");
    }

    #[test]
    fn keys_only_count_on_the_pad_in_hand() {
        let (mut app, tx) = app();
        let _a = connect(&tx, 1, "");
        app.update();
        enter(&mut app, Screen::Match, 1);
        app.world_mut().resource_mut::<Listening>().0[0] = Some(Gesture::Golf);
        let key = |app: &mut App, id| {
            msg(&tx, 1, ClientMsg::Key { id });
            app.update();
            moves(app)
        };
        assert!(key(&mut app, 0).is_empty(), "sin mando no hay teclas");
        let clubs = || Pad::new(Gesture::Golf).keys(vec![PadKey::new("Madera"), PadKey::new("Putt").off(true)]);
        pad(&mut app, 0, false, clubs());
        assert!(key(&mut app, 0).is_empty(), "apagado no cuenta");
        pad(&mut app, 0, true, clubs());
        assert_eq!(key(&mut app, 0), [(0, Act::Key(0))]);
        assert!(key(&mut app, 1).is_empty() && key(&mut app, 2).is_empty());
    }
}
