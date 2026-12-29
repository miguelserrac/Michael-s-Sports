//! Buzón de salida de cada móvil. El juego deja mensajes sin esperar nunca y el servidor los
//! va enviando; si un móvil va lento, lo que se le quedó viejo se tira en vez de acumularse.

use std::collections::VecDeque;
use std::mem::{Discriminant, discriminant};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::Notify;

use super::protocol::ServerMsg;

/// Por qué cierra el juego una conexión.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// El mismo `player_token` ha entrado por otra conexión más nueva.
    Replaced,
    /// No quedan asientos.
    Full,
    /// El juego la ha soltado sin más.
    Released,
}

impl End {
    /// Código de cierre, por WebSocket o en el `bye` del flujo. La web distingue el 4000 para no pelearse consigo misma.
    pub fn code(self) -> u16 {
        match self {
            End::Replaced => 4000,
            End::Full => 4001,
            End::Released => 1000,
        }
    }

    pub fn reason(self) -> &'static str {
        match self {
            End::Replaced => "sustituida por otra conexion del mismo movil",
            End::Full => "no quedan asientos",
            End::Released => "el juego la ha soltado",
        }
    }
}

#[derive(Debug, Default)]
struct Queue {
    waiting: VecDeque<(Discriminant<ServerMsg>, String)>,
    end: Option<End>,
}

#[derive(Debug, Default)]
struct Shared {
    queue: Mutex<Queue>,
    bell: Notify,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Lado del juego. Al soltarlo se cierra la conexión.
#[derive(Debug)]
pub struct Outbox(Arc<Shared>);

/// Lado del servidor.
pub struct Mail(Arc<Shared>);

pub fn outbox() -> (Outbox, Mail) {
    let shared = Arc::<Shared>::default();
    (Outbox(shared.clone()), Mail(shared))
}

impl Outbox {
    /// Deja un mensaje. Sustituye al del mismo tipo que aún no haya salido: así nunca hay más
    /// pendientes que tipos de mensaje, por muchas ráfagas que lleguen.
    pub fn send(&self, m: &ServerMsg) {
        let kind = discriminant(m);
        let text = m.json();
        let mut q = self.0.lock();
        // En su mismo puesto, para no cambiar el orden: los avatares, antes que la vista.
        match q.waiting.iter_mut().find(|(k, _)| *k == kind) {
            Some(old) => old.1 = text,
            None => q.waiting.push_back((kind, text)),
        }
        drop(q);
        self.0.bell.notify_one();
    }

    pub fn close(self, end: End) {
        self.0.lock().end = Some(end);
    }
}

impl Drop for Outbox {
    fn drop(&mut self) {
        self.0.lock().end.get_or_insert(End::Released);
        self.0.bell.notify_one();
    }
}

impl Mail {
    /// El siguiente mensaje o, cuando ya no quedan, el motivo del cierre. Se puede cancelar a
    /// medias sin perder nada.
    pub async fn next(&self) -> Result<String, End> {
        loop {
            if let Some(x) = self.try_next() {
                return x;
            }
            self.0.bell.notified().await;
        }
    }

    pub fn try_next(&self) -> Option<Result<String, End>> {
        let mut q = self.0.lock();
        match q.waiting.pop_front() {
            Some((_, text)) => Some(Ok(text)),
            None => q.end.map(Err),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::protocol::Haptic;

    fn buzz() -> ServerMsg {
        ServerMsg::Buzz { kind: Haptic::Good, pattern: &[1] }
    }

    fn full() -> ServerMsg {
        ServerMsg::Full
    }

    #[test]
    fn a_slow_phone_only_keeps_the_latest_of_each_kind() {
        let (out, mail) = outbox();
        for _ in 0..10_000 {
            out.send(&buzz());
            out.send(&full());
        }
        out.send(&ServerMsg::Buzz { kind: Haptic::Good, pattern: &[7] });
        assert_eq!(out.0.lock().waiting.len(), 2);
        assert_eq!(mail.try_next(), Some(Ok(r#"{"t":"buzz","kind":"good","pattern":[7]}"#.into())), "lo último, en su puesto");
        assert_eq!(mail.try_next(), Some(Ok(full().json())));
        assert_eq!(mail.try_next(), None, "sigue abierto, solo que sin nada que decir");
    }

    #[test]
    fn what_was_pending_goes_out_before_closing() {
        let (out, mail) = outbox();
        out.send(&full());
        out.close(End::Full);
        assert_eq!(mail.try_next(), Some(Ok(full().json())));
        assert_eq!(mail.try_next(), Some(Err(End::Full)));
        let (out, mail) = outbox();
        drop(out);
        assert_eq!(mail.try_next(), Some(Err(End::Released)));
    }
}
