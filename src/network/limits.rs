//! Cuánto puede pedir un solo aparato de la red de casa, para que ninguno deje fuera a los demás.
//!
//! Se cuenta por dirección IP, y ahí está la trampa: toda una familia detrás de un repetidor sale con
//! la misma. Por eso los topes son holgados para ocho móviles reconectando a la vez, y ocho asientos
//! de una sola IP valen mientras no haya otra esperando. El propio PC no tiene límites suyos.

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::Instant;

use crate::avatar::AvatarSpec;

/// Conexiones abiertas a la vez. Ocho móviles que vuelven de un corte tienen la vieja y la nueva.
pub const MAX_OPEN: usize = 20;
/// Conexiones nuevas: las que se admiten de golpe y las que se van ganando por segundo.
const NEW_BURST: f32 = 60.0;
const NEW_RATE: f32 = 1.0;
/// Segundos sin mandar nada, ni un toque ni una muestra, para que un asiento se pueda ceder.
pub const IDLE: f32 = 60.0;
/// Segundos entre dos cambios de avatar del mismo móvil.
pub const AVATAR_GAP: f32 = 1.0;

/// La dirección a la que se le llevan las cuentas; `None` si es este mismo PC.
pub fn guest(ip: IpAddr) -> Option<IpAddr> {
    Some(ip.to_canonical()).filter(|ip| !ip.is_loopback())
}

struct Tab {
    open: usize,
    left: f32,
    at: Instant,
    told: bool,
}

impl Tab {
    fn credit(&self, now: Instant) -> f32 {
        (self.left + now.saturating_duration_since(self.at).as_secs_f32() * NEW_RATE).min(NEW_BURST)
    }
}

/// Quien cuenta las conexiones de cada IP.
#[derive(Default)]
pub struct Doorman(HashMap<IpAddr, Tab>);

impl Doorman {
    /// `Err`: no pasa, y si es la primera vez que se le dice, para apuntarlo una sola vez.
    pub fn enter(&mut self, ip: IpAddr, now: Instant) -> Result<(), bool> {
        // Solo se recuerda a quien sigue dentro o ha entrado mucho hace poco.
        if self.0.len() > 64 {
            self.0.retain(|_, t| t.open > 0 || t.credit(now) < NEW_BURST);
        }
        let t = self.0.entry(ip).or_insert(Tab { open: 0, left: NEW_BURST, at: now, told: false });
        (t.left, t.at) = (t.credit(now), now);
        // Lo que se rechaza no gasta: quien insiste acaba entrando.
        if t.open >= MAX_OPEN || t.left < 1.0 {
            return Err(!std::mem::replace(&mut t.told, true));
        }
        t.open += 1;
        t.left -= 1.0;
        t.told = false;
        Ok(())
    }

    pub fn leave(&mut self, ip: IpAddr) {
        if let Some(t) = self.0.get_mut(&ip) {
            t.open = t.open.saturating_sub(1);
        }
    }
}

/// Un asiento ocupado, visto desde la puerta.
#[derive(Clone, Copy)]
pub struct Held {
    /// `None`: no se le quita a nadie que esté en este PC.
    pub ip: Option<IpAddr>,
    /// Segundos sin mandar nada.
    pub idle: f32,
    /// Lleva los menús.
    pub host: bool,
}

/// Con la sala llena llega alguien desde `from`: el asiento que se le cede, si hay alguno. Sale de la
/// IP que más tiene, y solo si aun así le quedan tantos como al que llega o más, entre los que nadie
/// está usando. Así un solo aparato no se queda con todos los sitios, y a quien juega no se le echa.
pub fn cedes(seats: &[Option<Held>], from: IpAddr) -> Option<usize> {
    let count = |ip: IpAddr| seats.iter().flatten().filter(|h| h.ip == Some(ip)).count();
    let mine = count(from);
    let spare = |h: &Held| h.ip.map(count).filter(|n| !h.host && h.idle > IDLE && *n > mine + 1);
    let free = seats.iter().enumerate().filter_map(|(i, h)| h.and_then(|h| Some((i, spare(&h)?, h.idle))));
    free.max_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2))).map(|f| f.0)
}

/// Los cambios de avatar de un móvil: el primero vale en el acto y, de los que lleguen demasiado
/// pronto, el último, en cuanto pase el plazo.
#[derive(Default)]
pub struct Fitting {
    next: f32,
    made: Option<AvatarSpec>,
    pick: Option<String>,
}

impl Fitting {
    /// Se ha hecho uno.
    pub fn make(&mut self, a: AvatarSpec) {
        (self.made, self.pick) = (Some(a), None);
    }

    /// Ha elegido uno de la biblioteca. El que se acabara de hacer se guarda igual.
    pub fn pick(&mut self, id: String) {
        self.pick = Some(id);
    }

    /// Se queda con el que lleva.
    pub fn keep(&mut self) {
        (self.made, self.pick) = (None, None);
    }

    pub fn waiting(&self) -> bool {
        self.made.is_some() || self.pick.is_some()
    }

    /// Lo que toca hacer ya: guardar uno, ponerse otro o las dos cosas.
    pub fn take(&mut self, now: f32) -> Option<(Option<AvatarSpec>, Option<String>)> {
        if !self.waiting() || now < self.next {
            return None;
        }
        self.next = now + AVATAR_GAP;
        Some((self.made.take(), self.pick.take()))
    }

    /// Ya no hay nada que recordar.
    pub fn done(&self, now: f32) -> bool {
        !self.waiting() && now >= self.next
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn ip(n: u8) -> IpAddr {
        IpAddr::from([192, 168, 1, n])
    }

    /// Ocho móviles con la misma IP: entran, se cortan todos a la vez y prueban los dos caminos.
    #[test]
    fn a_family_behind_one_address_fits() {
        let (mut d, t) = (Doorman::default(), Instant::now());
        for _ in 0..8 {
            assert_eq!(d.enter(ip(2), t), Ok(()));
        }
        for cut in 0..3 {
            let t = t + Duration::from_secs(10 * cut);
            // Las viejas aún no se han dado por muertas.
            for _ in 0..8 {
                assert_eq!(d.enter(ip(2), t), Ok(()), "corte {cut}");
            }
            (0..8).for_each(|_| d.leave(ip(2)));
        }
    }

    #[test]
    fn one_device_cannot_take_every_connection() {
        let (mut d, t) = (Doorman::default(), Instant::now());
        let got = (0..200).filter(|_| d.enter(ip(66), t).is_ok()).count();
        assert_eq!(got, MAX_OPEN);
        assert_eq!(d.enter(ip(2), t), Ok(()), "los demás entran igual");
        d.leave(ip(66));
        assert_eq!(d.enter(ip(66), t), Ok(()), "al soltar una, cabe otra");
    }

    /// Abrir y cerrar sin parar tampoco: se acaba el crédito, se dice una vez y vuelve con el tiempo.
    #[test]
    fn hammering_the_door_runs_out_of_credit() {
        let (mut d, t) = (Doorman::default(), Instant::now());
        let hit = |d: &mut Doorman, t| d.enter(ip(66), t).inspect(|_| d.leave(ip(66)));
        let got: Vec<_> = (0..200).map(|_| hit(&mut d, t)).collect();
        assert_eq!(got.iter().filter(|g| g.is_ok()).count(), NEW_BURST as usize);
        assert_eq!(got.iter().filter(|g| **g == Err(true)).count(), 1);
        let later = t + Duration::from_secs(10);
        assert_eq!((0..200).filter(|_| hit(&mut d, later).is_ok()).count(), (10.0 * NEW_RATE) as usize);
    }

    #[test]
    fn forgotten_addresses_do_not_pile_up() {
        let (mut d, t) = (Doorman::default(), Instant::now());
        for n in 0..1000u32 {
            let who = IpAddr::from((0x0a00_0000 + n).to_be_bytes());
            let _ = d.enter(who, t + Duration::from_secs(2 * n as u64));
            d.leave(who);
        }
        assert!(d.0.len() <= 66, "{}", d.0.len());
    }

    #[test]
    fn this_pc_has_no_limits() {
        for own in ["127.0.0.1", "::1", "::ffff:127.0.0.1"] {
            assert_eq!(guest(own.parse().unwrap()), None, "{own}");
        }
        assert_eq!(guest("::ffff:192.168.1.7".parse().unwrap()), Some(ip(7)));
    }

    fn held(n: u8, idle: f32) -> Option<Held> {
        Some(Held { ip: Some(ip(n)), idle, host: false })
    }

    #[test]
    fn a_hoarder_makes_room_for_the_others() {
        // Ocho asientos de una sola IP que nadie usa.
        let mut seats = [held(66, 300.0); 8];
        seats[0].as_mut().unwrap().host = true;
        seats[5].as_mut().unwrap().idle = 900.0;
        // Va llegando gente, cada uno con su móvil: entran hasta que a cada uno le toca lo mismo.
        for n in 0..7 {
            let i = cedes(&seats, ip(10 + n)).expect("le queda de sobra");
            assert!(n > 0 || i == 5, "el que lleva más tiempo parado");
            seats[i] = held(10 + n, 0.0);
        }
        assert_eq!(cedes(&seats, ip(20)), None, "a quien lleva los menús no se le echa, ni a quien solo tiene uno");
    }

    #[test]
    fn nobody_in_use_loses_the_seat() {
        // La familia entera tras un repetidor, jugando: el noveno espera.
        assert_eq!(cedes(&[held(2, 5.0); 8], ip(3)), None);
        // Ocho móviles, cada uno con su IP: tampoco, por quietos que estén.
        let each: Vec<_> = (0..8).map(|n| held(n, 900.0)).collect();
        assert_eq!(cedes(&each, ip(30)), None);
        // Y quien acapara no le quita el sitio a nadie.
        let mut seats = [held(66, 900.0); 8];
        (seats[6], seats[7]) = (held(3, 900.0), held(4, 900.0));
        assert_eq!(cedes(&seats, ip(66)), None);
        // Los de este PC no cuentan.
        assert_eq!(cedes(&[Some(Held { ip: None, idle: 900.0, host: false }); 8], ip(3)), None);
    }

    #[test]
    fn only_the_last_hasty_avatar_counts() {
        let a = |name: &str| AvatarSpec { name: name.into(), ..Default::default() };
        let mut f = Fitting::default();
        f.make(a("Uno"));
        assert_eq!(f.take(5.0), Some((Some(a("Uno")), None)), "el primero, en el acto");
        for n in ["Dos", "Tres", "Cuatro"] {
            f.make(a(n));
            assert_eq!(f.take(5.2), None);
        }
        assert_eq!(f.take(5.0 + AVATAR_GAP), Some((Some(a("Cuatro")), None)), "el último no se pierde");
        assert!(!f.done(6.5) && f.done(7.5));
        // Elegir otro después guarda el que se acababa de hacer.
        f.make(a("Cinco"));
        f.pick("pre-3".into());
        assert_eq!(f.take(9.0), Some((Some(a("Cinco")), Some("pre-3".into()))));
        f.pick("pre-4".into());
        f.keep();
        assert_eq!(f.take(20.0), None);
    }
}
