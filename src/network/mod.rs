//! Móviles como mandos: servidor web local, protocolo y sincronización con el juego.

#[cfg(test)]
pub mod dummy;
mod limits;
mod menu;
mod outbox;
pub mod protocol;
mod server;
mod tls;
mod sync;

use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use bevy::prelude::*;
use crossbeam_channel::Receiver;

pub use server::NetEvent;
pub use tls::home as private_dir;
pub use protocol::{Button, Haptic, Os, Pad, PadKey, PhoneView};
#[cfg(test)]
pub use protocol::EMOTES;
pub use sync::{AvatarChanged, Buzz, ByTouch, Emote, PhoneViews, SendViews, host};

pub const DEFAULT_PORT: u16 = 7878;
/// Puerto cifrado: los navegadores solo dan los sensores del móvil a páginas HTTPS.
pub const SECURE_PORT: u16 = 7443;

/// Por dónde habla un móvil con el PC.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Link {
    /// Con `POST` y `EventSource` en vez de WebSocket.
    pub stream: bool,
    /// Cifrado: solo así hay sensores.
    pub secure: bool,
}

impl std::fmt::Display for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let by = if self.stream { "POST + SSE" } else { "WebSocket" };
        write!(f, "{by} ({})", if self.secure { "HTTPS" } else { "HTTP" })
    }
}

/// Direcciones del PC en la red local: primero las de los adaptadores de verdad, que son `real`, y
/// detrás las de los virtuales. Vacío: no hay red.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lan {
    pub ips: Vec<IpAddr>,
    pub real: usize,
}

/// Direcciones por las que se puede entrar desde la red local.
#[derive(Resource, Clone, Debug, Default)]
pub struct NetInfo {
    pub ips: Vec<IpAddr>,
    pub selected: usize,
    /// `None` si el servidor no pudo arrancar.
    pub port: Option<u16>,
    /// `None` si no hay conexión cifrada: entonces solo se ofrece la normal.
    pub secure_port: Option<u16>,
    /// Modo Sensores elegido en la ventana del QR.
    pub secure: bool,
}

impl NetInfo {
    pub fn url(&self) -> Option<String> {
        let ip = self.ips.get(self.selected % self.ips.len().max(1))?;
        match self.secure_port.filter(|_| self.secure) {
            Some(port) => Some(format!("https://{ip}:{port}")),
            None => Some(format!("http://{ip}:{}", self.port?)),
        }
    }

    /// El PC ha cambiado de red. La elegida a mano se conserva mientras exista.
    fn moved(&mut self, ips: Vec<IpAddr>) {
        let chosen = self.ips.get(self.selected).filter(|_| self.selected > 0);
        self.selected = chosen.and_then(|ip| ips.iter().position(|o| o == ip)).unwrap_or(0);
        self.ips = ips;
    }

    /// ¿El QR que se ve es el de los sensores?
    pub fn secure(&self) -> bool {
        self.secure && self.secure_port.is_some()
    }
}

#[derive(Resource)]
pub struct Inbox(pub Receiver<NetEvent>);

/// Con la carpeta en la que guardar el certificado; sin ella (pruebas), dura lo que la partida.
pub struct NetworkPlugin(pub Option<PathBuf>);

impl Plugin for NetworkPlugin {
    fn build(&self, app: &mut App) {
        let (tx, rx) = crossbeam_channel::unbounded();
        let lan = lan();
        let ports = (DEFAULT_PORT, SECURE_PORT);
        // `PORT=27878`: para reabrir el juego en el mismo sitio aunque el de siempre esté ocupado.
        #[cfg(test)]
        let ports = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).map_or(ports, |p: u16| (p, p + 1));
        let (port, secure_port, lock) = match server::start(ports.0, ports.1, &lan, self.0.as_deref(), tx) {
            Ok(p) => {
                info!("Servidor de mandos en los puertos {} (HTTP) y {:?} (HTTPS)", p.http, p.https);
                (Some(p.http), p.https, p.lock)
            }
            Err(e) => {
                error!("No se pudo iniciar el servidor de mandos: {e}");
                (None, None, None)
            }
        };
        let info = NetInfo { ips: lan.ips.clone(), selected: 0, port, secure_port, secure: true };
        info!("Conexión para móviles: {:?} (todas: {:?})", info.url(), info.ips);
        app.insert_resource(info).insert_resource(Inbox(rx));
        if port.is_some() {
            app.insert_resource(watch(lan, lock, self.0.clone())).add_systems(PreUpdate, follow);
        }
        sync::plugin(app);
    }
}

/// Cada cuánto se mira si el PC ha cambiado de red.
const LOOK: Duration = Duration::from_secs(3);

/// Lo que cuenta el hilo que vigila la red. Al soltarlo, el hilo acaba.
#[derive(Resource)]
struct Roaming(Receiver<Vec<IpAddr>>, #[allow(dead_code)] Arc<()>);

/// El juego puede arrancar antes que la Wi-Fi, y el PC cambiar de red a media tarde: el QR y el
/// certificado van detrás.
fn watch(mut last: Lan, lock: Option<tls::Lock>, keep: Option<PathBuf>) -> Roaming {
    let (tx, rx) = crossbeam_channel::unbounded();
    let alive = Arc::new(());
    let weak = Arc::downgrade(&alive);
    let look = move || {
        while weak.strong_count() > 0 {
            std::thread::sleep(LOOK);
            let now = lan();
            // Sin red un momento no se borra nada: lo normal es que vuelva la misma.
            if now.ips.is_empty() || now == last {
                continue;
            }
            if let Some(l) = &lock {
                l.renew(&now, keep.as_deref());
            }
            let _ = tx.send(now.ips.clone());
            last = now;
        }
    };
    if let Err(e) = std::thread::Builder::new().name("red".into()).spawn(look) {
        warn!("No se vigilan los cambios de red: {e}");
    }
    Roaming(rx, alive)
}

fn follow(news: Res<Roaming>, mut net: ResMut<NetInfo>) {
    if let Some(ips) = news.0.try_iter().last() {
        net.moved(ips);
        info!("El PC ha cambiado de red. Conexión para móviles: {:?} (todas: {:?})", net.url(), net.ips);
    }
}

/// IPv4 de la red local, primero la de la ruta por defecto y al final las de
/// adaptadores virtuales (VirtualBox, WSL, VPN…), que rara vez sirven.
fn lan() -> Lan {
    let main = local_ip_address::local_ip().ok();
    let mut ips: Vec<(u8, IpAddr)> = local_ip_address::list_afinet_netifas()
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, ip)| match ip {
            IpAddr::V4(v) => !v.is_loopback() && !v.is_link_local() && !v.is_unspecified(),
            IpAddr::V6(_) => false,
        })
        .map(|(name, ip)| (rank_interface(&name, Some(ip) == main), ip))
        .collect();
    if ips.is_empty() {
        ips.extend(main.filter(|ip| !ip.is_loopback()).map(|ip| (0, ip)));
    }
    ips.sort();
    ips.dedup_by_key(|(_, ip)| *ip);
    // Si solo las hay virtuales, son las que valen.
    let real = ips.iter().filter(|(r, _)| *r < 2).count();
    Lan { real: if real > 0 { real } else { ips.len() }, ips: ips.into_iter().map(|(_, ip)| ip).collect() }
}

fn rank_interface(name: &str, is_default: bool) -> u8 {
    let n = name.to_lowercase();
    let virtual_ = ["virtual", "vethernet", "vmware", "docker", "wsl", "tap", "tun", "vpn", "hamachi", "tailscale", "br-"]
        .iter()
        .any(|k| n.contains(k));
    match (is_default, virtual_) {
        (true, false) => 0,
        (false, false) => 1,
        (true, true) => 2,
        (false, true) => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_uses_selected_address() {
        let mut n = NetInfo {
            ips: vec![[192, 168, 1, 20].into(), [10, 0, 0, 5].into()],
            selected: 0,
            port: Some(7878),
            secure_port: Some(7443),
            secure: false,
        };
        assert_eq!(n.url().unwrap(), "http://192.168.1.20:7878");
        // El modo Sensores cambia la dirección, y con ella el QR.
        n.secure = true;
        assert_eq!(n.url().unwrap(), "https://192.168.1.20:7443");
        n.secure_port = None;
        assert_eq!((n.url().unwrap().as_str(), n.secure()), ("http://192.168.1.20:7878", false));
        n.selected = 3;
        assert_eq!(n.url().unwrap(), "http://10.0.0.5:7878");
        n.port = None;
        assert_eq!(n.url(), None);
        assert_eq!(NetInfo::default().url(), None);
    }

    #[test]
    fn real_adapters_go_before_virtual_ones() {
        assert!(rank_interface("Wi-Fi", false) < rank_interface("vEthernet (WSL)", true));
        let l = lan();
        assert!(l.real <= l.ips.len() && l.ips.iter().all(|ip| !ip.is_loopback()));
    }

    #[test]
    fn the_address_follows_the_network() {
        let ip = |n: u8| IpAddr::from([192, 168, 1, n]);
        let mut n = NetInfo { port: Some(7878), ..default() };
        assert_eq!(n.url(), None, "arrancó antes que la Wi-Fi");
        n.moved(vec![ip(20)]);
        assert_eq!(n.url().unwrap(), "http://192.168.1.20:7878");
        n.moved(vec![ip(9), ip(20), ip(30)]);
        assert_eq!(n.selected, 0, "sin elegir, la mejor");
        n.selected = 2;
        n.moved(vec![ip(30), ip(9)]);
        assert_eq!(n.url().unwrap(), "http://192.168.1.30:7878", "la elegida se conserva");
        n.selected = 1;
        n.moved(vec![ip(30)]);
        assert_eq!(n.selected, 0);
    }
}
