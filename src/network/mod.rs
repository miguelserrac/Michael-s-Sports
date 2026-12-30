//! Móviles como mandos: servidor web local, protocolo y sincronización con el juego.

#[cfg(test)]
pub mod dummy;
mod menu;
mod outbox;
pub mod protocol;
mod server;
mod tls;
mod sync;

use std::net::IpAddr;
use std::path::PathBuf;

use bevy::prelude::*;
use crossbeam_channel::Receiver;

pub use server::NetEvent;
pub use tls::home as private_dir;
pub use protocol::{Button, Haptic, Os, Pad, PadKey, PhoneView};
pub use sync::{AvatarChanged, Buzz, Emote, PhoneViews, SendViews, host};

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
        let ips = lan_ips();
        let (port, secure_port) = match server::start(DEFAULT_PORT, SECURE_PORT, &ips, self.0.as_deref(), tx) {
            Ok(p) => {
                info!("Servidor de mandos en los puertos {} (HTTP) y {:?} (HTTPS)", p.http, p.https);
                (Some(p.http), p.https)
            }
            Err(e) => {
                error!("No se pudo iniciar el servidor de mandos: {e}");
                (None, None)
            }
        };
        let info = NetInfo { ips, selected: 0, port, secure_port, secure: true };
        info!("Conexión para móviles: {:?} (todas: {:?})", info.url(), info.ips);
        app.insert_resource(info).insert_resource(Inbox(rx));
        sync::plugin(app);
    }
}

/// IPv4 de la red local, primero la de la ruta por defecto y al final las de
/// adaptadores virtuales (VirtualBox, WSL, VPN…), que rara vez sirven.
fn lan_ips() -> Vec<IpAddr> {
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
    ips.sort_by_key(|(r, _)| *r);
    let mut ips: Vec<IpAddr> = ips.into_iter().map(|(_, ip)| ip).collect();
    ips.dedup();
    if ips.is_empty() {
        ips.push(main.unwrap_or(IpAddr::from([127, 0, 0, 1])));
    }
    ips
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
        assert!(!lan_ips().is_empty());
    }
}
