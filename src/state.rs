//! Estado global: pantallas, ventanas superpuestas, asientos, sala y partida en curso.

use bevy::prelude::*;

use crate::avatar::{AvatarLibrary, AvatarSpec};
use crate::catalog::{ActivityId, Sport};
use crate::geo::hex;
use crate::music::Settings;
use crate::training::Drill;

pub const MAX_PLAYERS: usize = 8;

pub const PLAYER_COLORS: [Color; MAX_PLAYERS] = [
    hex(0x2f9bff), hex(0xf5464f), hex(0x2fbf62), hex(0xffb800),
    hex(0x9b5cf0), hex(0xff7a1f), hex(0x14bdb5), hex(0xff5fae),
];
pub const PLAYER_HEX: [&str; MAX_PLAYERS] = [
    "#2f9bff", "#f5464f", "#2fbf62", "#ffb800", "#9b5cf0", "#ff7a1f", "#14bdb5", "#ff5fae",
];

#[derive(States, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Screen {
    #[default]
    Title,
    /// Sala: el QR y quién se ha conectado.
    Room,
    /// Cada uno confirma su avatar.
    Avatars,
    /// Menú de deportes, con entrenamiento, récords y opciones.
    Sports,
    /// Actividades del deporte elegido.
    Activities,
    /// Jugadores, nivel de la CPU y opciones de la actividad.
    Setup,
    /// «Tarde en la isla»: el programa del torneo.
    Tour,
    Training,
    /// Test de forma del día.
    Fitness,
    /// Habilidad, insignias y evolución de cada perfil.
    Profile,
    Records,
    Options,
    /// «Prueba de mando»: qué llega de cada móvil.
    PadTest,
    Studio,
    /// La actividad, de principio a fin (`play::Match`).
    Match,
}

impl Screen {
    pub fn in_game(self) -> bool {
        self == Screen::Match
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Overlay {
    Qr,
    /// Elegir avatar para un asiento.
    PickAvatar(usize),
    Pause,
    /// Actividad que aún no se puede jugar.
    Soon,
    /// Carpeta de música y volúmenes.
    Music,
    /// La primera vez: ¿quieres añadir música?
    MusicPrompt,
    /// ¿Salir del juego?
    Quit,
}

/// Ventana superpuesta activa, si la hay.
#[derive(Resource, Default, Deref, DerefMut)]
pub struct Modal(pub Option<Overlay>);

#[derive(Clone, Debug)]
pub struct Phone {
    /// Secreto que guarda el navegador para recuperar su asiento al reconectar.
    pub token: String,
    /// `conn_id` de su conexión activa; `None` mientras está desconectado.
    pub conn: Option<u64>,
    /// Cuándo se cortó, mientras dura el margen para volver. Hasta que se agota sigue contando
    /// como conectado: un microcorte no le quita el sitio ni mete a la CPU.
    pub lost_at: Option<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct Seat {
    pub spec: AvatarSpec,
    pub phone: Option<Phone>,
    pub ready: bool,
    /// Alguien ha pulsado la tecla de este jugador en el PC.
    pub keyboard: bool,
}

impl Seat {
    pub fn online(&self) -> bool {
        self.phone.as_ref().is_some_and(|p| p.conn.is_some() || p.lost_at.is_some())
    }
}

/// Los ocho asientos. El asiento `i` es siempre el jugador `i`.
#[derive(Resource)]
pub struct Seats(pub [Seat; MAX_PLAYERS]);

impl Seats {
    pub fn new(library: &AvatarLibrary) -> Self {
        let mut used = Vec::new();
        Self(std::array::from_fn(|_| {
            let spec = library.first_free(&used);
            used.push(spec.id.clone());
            Seat { spec, ..default() }
        }))
    }

    /// Le pone un avatar a un asiento. Dos no pueden llevar el mismo, porque sus partidas irían
    /// al mismo perfil: si alguien lo tenía puesto, se los cambian. Devuelve quién ha cambiado.
    pub fn wear(&mut self, i: usize, spec: AvatarSpec) -> Vec<usize> {
        let mut changed = vec![i];
        let old = std::mem::replace(&mut self.0[i].spec, spec);
        if let Some(j) = (0..MAX_PLAYERS).find(|j| *j != i && self.0[*j].spec.id == self.0[i].spec.id) {
            self.0[j].spec = old;
            changed.push(j);
        }
        changed
    }

    pub fn online(&self) -> usize {
        self.0.iter().filter(|s| s.online()).count()
    }

    /// ¿Se sienta aquí una persona? Cuenta quien tiene el móvil conectado, quien ha pulsado
    /// su tecla y, si nadie ha cogido el sitio 1 con un móvil, quien está ante el PC.
    pub fn human(&self, i: usize) -> bool {
        let claimed = |s: &Seat| s.online() || s.keyboard;
        claimed(&self.0[i]) || (i == 0 && (self.0[0].phone.is_none() || !self.0.iter().any(claimed)))
    }

    /// Personas que van a jugar: siempre hay al menos una.
    pub fn humans(&self) -> usize {
        (0..MAX_PLAYERS).filter(|i| self.human(*i)).count()
    }

    /// Asientos necesarios para que quepan todas las personas donde están sentadas.
    pub fn span(&self) -> usize {
        (0..MAX_PLAYERS).rfind(|i| self.human(*i)).map_or(1, |i| i + 1)
    }

    /// Junta a las personas en los primeros asientos, sin cambiar su orden.
    pub fn compact(&mut self) {
        let human: Vec<bool> = (0..MAX_PLAYERS).map(|i| self.human(i)).collect();
        let mut order: Vec<usize> = (0..MAX_PLAYERS).collect();
        order.sort_by_key(|i| !human[*i]);
        self.0 = std::array::from_fn(|k| self.0[order[k]].clone());
    }

    /// Resumen de la mesa: «2 móviles + 1 CPU = 3 jugadores».
    pub fn summary(&self, total: usize) -> String {
        let phones = self.online();
        let keys = self.humans() - phones;
        let mut parts = Vec::new();
        if phones > 0 {
            parts.push(format!("{phones} {}", if phones == 1 { "móvil" } else { "móviles" }));
        }
        if keys > 0 {
            parts.push(format!("{keys} en el PC"));
        }
        let cpu = total.saturating_sub(phones + keys);
        if cpu > 0 {
            parts.push(format!("{cpu} CPU"));
        }
        format!("{} = {total} {}", parts.join(" + "), if total == 1 { "jugador" } else { "jugadores" })
    }

    /// Número de cada CPU entre las de su partida, empezando por 1. `None` si es una persona.
    pub fn cpu_number(&self, i: usize) -> Option<usize> {
        (!self.human(i)).then(|| (0..=i).filter(|k| !self.human(*k)).count())
    }

    /// Cómo se llama a un asiento: «J1» o «CPU 2».
    pub fn label(&self, i: usize) -> String {
        self.cpu_number(i).map_or(format!("J{}", i + 1), |n| format!("CPU {n}"))
    }

    pub fn by_conn(&self, conn: u64) -> Option<usize> {
        self.0
            .iter()
            .position(|s| s.phone.as_ref().is_some_and(|p| p.conn == Some(conn)))
    }

    /// Sienta a un móvil: su sitio de antes, el primero sin estrenar o, si no queda
    /// ninguno, el de alguien que se desconectó.
    pub fn join(&mut self, conn: u64, token: &str) -> Option<usize> {
        let s = &mut self.0;
        let i = s
            .iter()
            .position(|x| x.phone.as_ref().is_some_and(|p| p.token == token))
            .or_else(|| s.iter().position(|x| x.phone.is_none()))
            .or_else(|| s.iter().position(|x| !x.online()))?;
        // Quien vuelve de un microcorte sigue tan listo como estaba.
        let blip = s[i].online() && s[i].phone.as_ref().is_some_and(|p| p.token == token);
        s[i].phone = Some(Phone { token: token.into(), conn: Some(conn), lost_at: None });
        s[i].ready &= blip;
        Some(i)
    }

    /// `conn_id` de la conexión activa de ese `player_token`, si la tiene.
    pub fn conn_of(&self, token: &str) -> Option<u64> {
        self.0.iter().filter_map(|s| s.phone.as_ref()).find(|p| p.token == token)?.conn
    }

    /// Se ha cortado una conexión: su asiento queda guardado hasta `release`. Si esa conexión
    /// ya no es la activa de ningún asiento, no toca nada.
    pub fn hold(&mut self, conn: u64, now: f32) -> Option<usize> {
        let i = self.by_conn(conn)?;
        if let Some(p) = &mut self.0[i].phone {
            (p.conn, p.lost_at) = (None, Some(now));
        }
        Some(i)
    }

    /// Da por desconectados a quienes llevan más de `grace` segundos sin volver.
    pub fn release(&mut self, now: f32, grace: f32) -> Vec<usize> {
        let mut gone = Vec::new();
        for (i, seat) in self.0.iter_mut().enumerate() {
            if let Some(p) = &mut seat.phone
                && p.lost_at.is_some_and(|t| now - t > grace)
            {
                p.lost_at = None;
                seat.ready = false;
                gone.push(i);
            }
        }
        gone
    }

    /// Desconecta en el acto, sin margen.
    #[cfg(test)]
    pub fn leave(&mut self, conn: u64) -> Option<usize> {
        let i = self.by_conn(conn)?;
        let seat = &mut self.0[i];
        seat.ready = false;
        if let Some(p) = &mut seat.phone {
            p.conn = None;
        }
        Some(i)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];

    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "Principiante",
            Difficulty::Medium => "Intermedio",
            Difficulty::Hard => "Avanzado",
        }
    }

    /// Elige un valor según el nivel.
    pub fn pick<T>(self, easy: T, medium: T, hard: T) -> T {
        match self {
            Difficulty::Easy => easy,
            Difficulty::Medium => medium,
            Difficulty::Hard => hard,
        }
    }
}

/// Momento del día en la isla.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Daytime {
    #[default]
    Day,
    Sunset,
    Night,
}

impl Daytime {
    pub const ALL: [Daytime; 3] = [Daytime::Day, Daytime::Sunset, Daytime::Night];

    pub fn label(self) -> &'static str {
        match self {
            Daytime::Day => "Día",
            Daytime::Sunset => "Atardecer",
            Daytime::Night => "Noche",
        }
    }
}

/// Lo que se decide antes de jugar.
#[derive(Resource, Clone, Debug)]
pub struct Lobby {
    pub sport: Sport,
    pub activity: ActivityId,
    /// Índice en `Spec::options`.
    pub option: usize,
    /// Participantes en total. Los que no sean personas son CPU, ni una más ni una menos.
    pub players: usize,
    pub difficulty: Difficulty,
    pub daytime: Daytime,
    /// Reto de entrenamiento elegido, en vez de una partida normal.
    pub drill: Option<Drill>,
    /// En el entrenamiento, el asiento de quien lo hace; sin nadie, todos por turnos.
    pub solo: Option<usize>,
}

impl Default for Lobby {
    fn default() -> Self {
        Self {
            sport: Sport::Bowling,
            activity: ActivityId::TenFrames,
            option: 0,
            players: 2,
            difficulty: Difficulty::Medium,
            daytime: Daytime::Day,
            drill: None,
            solo: None,
        }
    }
}

impl Lobby {
    /// Cuántas personas de las que hay pueden jugar a lo elegido. El resto mira.
    pub fn people(&self, seats: &Seats) -> usize {
        // Un reto se hace de uno en uno, pero por turnos caben todos.
        seats.humans().min(if self.drill.is_some() { MAX_PLAYERS } else { self.activity.spec().humans })
    }

    /// Menor y mayor total que se puede elegir: caben todas las personas y la actividad.
    pub fn range(&self, seats: &Seats) -> (usize, usize) {
        if self.drill.is_some() {
            let n = seats.humans();
            return (n, n);
        }
        let (least, most) = self.activity.spec().players;
        (self.people(seats).max(least), most)
    }

    /// Quiénes entrenan, por orden: uno solo, o todas las personas que hay.
    pub fn trainees(&self, seats: &Seats) -> Vec<usize> {
        match self.solo.filter(|i| seats.human(*i)) {
            Some(i) => vec![i],
            None => (0..MAX_PLAYERS).filter(|i| seats.human(*i)).collect(),
        }
    }

    /// El siguiente en la rueda de «quién entrena»: cada persona y, al final, todas.
    pub fn next_trainee(&mut self, seats: &Seats) {
        let who: Vec<usize> = (0..MAX_PLAYERS).filter(|i| seats.human(*i)).collect();
        self.solo = match self.solo {
            _ if who.len() < 2 => None,
            None => who.first().copied(),
            Some(i) => who.iter().copied().find(|k| *k > i),
        };
    }

    /// Elige actividad, con su opción de siempre.
    pub fn choose(&mut self, id: ActivityId) {
        if self.activity != id || self.drill.is_some() {
            self.option = id.spec().options.default;
        }
        (self.sport, self.activity, self.drill) = (id.sport(), id, None);
    }

    /// Ajusta el total a la gente que hay y, si no caben donde están, los junta. Sin
    /// cambios no toca nada, para no redibujar.
    pub fn fit(lobby: &mut Mut<Lobby>, seats: &mut Mut<Seats>) {
        let (least, most) = lobby.range(seats);
        let n = lobby.players.clamp(least, most);
        if n != lobby.players {
            lobby.players = n;
        }
        // Puede haber más gente que sitios: esos miran.
        if seats.span() > n.max(seats.humans()) {
            seats.compact();
        }
    }
}

/// La sala siempre cuadra: si se conecta otro móvil, hay sitio para él.
pub fn fit_lobby(screen: Res<State<Screen>>, mut lobby: ResMut<Lobby>, mut seats: ResMut<Seats>) {
    // En los menús de paseo se conserva lo que se eligió; solo cuadra donde se prepara la partida.
    if matches!(screen.get(), Screen::Setup | Screen::Training | Screen::Fitness) {
        Lobby::fit(&mut lobby.reborrow(), &mut seats.reborrow());
    }
}

#[derive(Clone, Debug)]
pub struct Player {
    pub spec: AvatarSpec,
    pub cpu: bool,
    /// Juega con ayuda (`Settings::helped`): se le perdona más que en fácil, y todos lo ven.
    pub aid: bool,
}

/// Partida en curso. El índice de jugador coincide con el de su asiento.
#[derive(Resource, Clone, Debug, Default)]
pub struct Session {
    pub players: Vec<Player>,
}

impl Session {
    pub fn start(lobby: &Lobby, seats: &Seats) -> Self {
        let people = if lobby.drill.is_some() { MAX_PLAYERS } else { lobby.activity.spec().humans };
        Self {
            players: (0..lobby.players)
                .map(|i| Player { spec: seats.0[i].spec.clone(), cpu: !seats.human(i) || i >= people, aid: false })
                .collect(),
        }
    }

    /// La misma mesa para otra partida: quien ha llegado mientras tanto entra en lugar de una CPU, y
    /// a quien se ha quedado sin móvil se le guarda el sitio por si vuelve.
    pub fn again(&self, lobby: &Lobby, seats: &Seats) -> Self {
        let mut new = Self::start(lobby, seats);
        for (p, old) in new.players.iter_mut().zip(&self.players) {
            p.cpu &= old.cpu || p.spec.id != old.spec.id;
        }
        new
    }

    /// Apunta quién juega con ayuda.
    pub fn help(&mut self, settings: &Settings) {
        self.players.iter_mut().for_each(|p| p.aid = !p.cpu && settings.helped(&p.spec.id));
    }

    pub fn aided(&self, i: usize) -> bool {
        self.players.get(i).is_some_and(|p| p.aid)
    }

    /// Lo que se le perdona a una persona: lo de su nivel o, con ayuda, más que en fácil.
    pub fn ease(&self, level: Difficulty, i: usize, easy: f32, medium: f32, hard: f32) -> f32 {
        if self.aided(i) { easy + (easy - medium) * 0.6 } else { level.pick(easy, medium, hard) }
    }

    /// Sienta al campeón o la campeona del deporte en el primer sitio de CPU.
    pub fn crown(&mut self, sport: Sport) -> Option<usize> {
        let i = self.players.iter().position(|p| p.cpu)?;
        self.players[i].spec = (sport.def().champion.look)();
        Some(i)
    }

    pub fn len(&self) -> usize {
        self.players.len()
    }

    pub fn name(&self, i: usize) -> &str {
        &self.players[i].spec.name
    }

    /// La CPU juega por sí misma y también por quien no está: sitios sin móvil conectado
    /// en los que nadie ha pulsado su tecla. Al jugador 1 se le supone ante el PC.
    pub fn automatic(&self, seats: &Seats, i: usize) -> bool {
        let s = &seats.0[i];
        let at_pc = s.keyboard || (i == 0 && s.phone.is_none());
        self.players[i].cpu || !(s.online() || at_pc)
    }

    /// Lo contrario: hay alguien de carne y hueso en ese sitio, y puede tener su vista.
    pub fn person(&self, seats: &Seats, i: usize) -> bool {
        #[cfg(test)]
        if i < GHOSTS.load(std::sync::atomic::Ordering::Relaxed) {
            return true;
        }
        !self.automatic(seats, i)
    }

    /// Entre quiénes se reparte la pantalla.
    pub fn people(&self, seats: &Seats) -> Vec<usize> {
        (0..self.len()).filter(|i| self.person(seats, *i)).collect()
    }
}

/// Solo en las capturas: cuántas CPU cuentan como personas al repartir la pantalla, para verla partida
/// y con acción.
#[cfg(test)]
pub static GHOSTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(test)]
mod tests {
    use super::*;

    fn seats() -> Seats {
        Seats::new(&AvatarLibrary::default())
    }

    #[test]
    fn seats_start_with_distinct_avatars() {
        let s = seats();
        let ids: std::collections::HashSet<_> = s.0.iter().map(|x| &x.spec.id).collect();
        assert_eq!(ids.len(), 8);
    }

    #[test]
    fn nobody_shares_an_avatar() {
        let mut s = seats();
        let [a, b] = [0, 3].map(|i| s.0[i].spec.clone());
        assert_eq!(s.wear(0, b.clone()), [0, 3], "se los cambian");
        assert_eq!((&s.0[0].spec.id, &s.0[3].spec.id), (&b.id, &a.id));
        // Retocar el que ya se lleva no mueve a nadie.
        assert_eq!(s.wear(0, AvatarSpec { name: "Otro".into(), ..b }), [0]);
        assert_eq!(s.wear(1, AvatarSpec { id: "nuevo".into(), ..a }), [1]);
        let ids: std::collections::HashSet<_> = s.0.iter().map(|x| &x.spec.id).collect();
        assert_eq!(ids.len(), 8);
    }

    #[test]
    fn phones_take_and_recover_their_seat() {
        let mut s = seats();
        assert_eq!(s.join(1, "a"), Some(0));
        assert_eq!(s.join(2, "b"), Some(1));
        assert_eq!(s.leave(1), Some(0));
        assert_eq!((s.online(), s.span()), (1, 2));
        // Un móvil nuevo no le quita el sitio mientras queden libres.
        assert_eq!(s.join(3, "c"), Some(2));
        assert_eq!(s.join(4, "a"), Some(0));
        assert_eq!(s.by_conn(4), Some(0));
        assert_eq!(s.by_conn(1), None);
    }

    #[test]
    fn full_house_rejects_ninth_but_reuses_abandoned() {
        let mut s = seats();
        for i in 0..8 {
            assert_eq!(s.join(i, &format!("t{i}")), Some(i as usize));
        }
        assert_eq!(s.join(9, "extra"), None);
        s.leave(5);
        assert_eq!(s.join(10, "extra"), Some(5));
    }

    #[test]
    fn stale_disconnect_does_not_drop_a_reconnected_phone() {
        let mut s = seats();
        s.join(1, "a");
        s.join(2, "a"); // reconecta antes de que llegue la baja de la conexión vieja
        assert_eq!(s.leave(1), None);
        assert!(s.0[0].online());
    }

    #[test]
    fn a_short_cut_keeps_the_seat_until_the_grace_runs_out() {
        let mut s = seats();
        s.join(1, "a");
        s.join(2, "b");
        s.0[1].ready = true;
        assert_eq!(s.hold(2, 10.0), Some(1));
        assert_eq!((s.0[1].online(), s.by_conn(2), s.conn_of("b")), (true, None, None));
        assert!(s.release(14.0, 5.0).is_empty());
        // Vuelve a tiempo: mismo sitio, y seguía listo.
        assert_eq!(s.join(3, "b"), Some(1));
        assert!(s.0[1].ready && s.release(99.0, 5.0).is_empty());
        // Y si no vuelve, su sitio queda libre para otro.
        s.hold(3, 100.0);
        assert_eq!(s.release(105.1, 5.0), [1]);
        assert!(!s.0[1].online() && !s.0[1].ready);
        assert_eq!(s.join(4, "b"), Some(1));
    }

    /// Una actividad para hasta ocho.
    fn eight(players: usize) -> Lobby {
        Lobby { players, ..default() }
    }

    /// Reparto de una partida de `total` con esos móviles: (personas, CPU).
    fn table(phones: u64, total: usize) -> (usize, usize) {
        let mut world = World::new();
        let mut s = seats();
        for i in 0..phones {
            s.join(i, &format!("t{i}"));
        }
        world.insert_resource(s);
        world.insert_resource(eight(total));
        world.resource_scope(|w, mut l: Mut<Lobby>| Lobby::fit(&mut l, &mut w.resource_mut::<Seats>()));
        let ses = Session::start(world.resource::<Lobby>(), world.resource::<Seats>());
        let cpu = ses.players.iter().filter(|p| p.cpu).count();
        // Todas las personas juegan de verdad, y las CPU llevan nombre y aspecto propios.
        let s = world.resource::<Seats>();
        assert!((0..ses.len()).all(|i| ses.automatic(s, i) == ses.players[i].cpu));
        let names: std::collections::HashSet<_> = ses.players.iter().map(|p| &p.spec.name).collect();
        assert_eq!(names.len(), ses.len());
        (ses.len() - cpu, cpu)
    }

    #[test]
    fn cpu_fills_exactly_what_is_missing() {
        assert_eq!(table(2, 3), (2, 1));
        assert_eq!(table(2, 2), (2, 0), "sin CPU de más");
        assert_eq!(table(1, 4), (1, 3));
        assert_eq!(table(0, 4), (1, 3), "solo el PC");
        assert_eq!(table(3, 6), (3, 3));
        assert_eq!(table(8, 8), (8, 0));
        // Con más móviles que sitios, el total sube hasta que caben todos.
        assert_eq!(table(5, 2), (5, 0));
        for phones in 0..=8 {
            for n in 2..=8 {
                let people = (phones as usize).max(1);
                assert_eq!(table(phones, n), (people, n.max(people) - people), "{phones} móviles y {n} jugadores");
            }
        }
    }

    #[test]
    fn the_summary_says_who_plays() {
        let mut s = seats();
        assert_eq!(s.summary(4), "1 en el PC + 3 CPU = 4 jugadores");
        s.join(1, "a");
        s.join(2, "b");
        assert_eq!(s.summary(3), "2 móviles + 1 CPU = 3 jugadores");
        assert_eq!(s.summary(2), "2 móviles = 2 jugadores");
        assert_eq!([0, 1, 2, 3].map(|i| s.label(i)), ["J1", "J2", "CPU 1", "CPU 2"]);
        s.0[2].keyboard = true;
        assert_eq!(s.summary(4), "2 móviles + 1 en el PC + 1 CPU = 4 jugadores");
    }

    /// Si se va alguien de en medio, los demás se corren solo cuando no queda otra.
    #[test]
    fn people_move_up_when_the_table_shrinks() {
        let mut world = World::new();
        let mut s = seats();
        for (c, t) in [(1, "a"), (2, "b"), (3, "c")] {
            s.join(c, t);
        }
        s.leave(1);
        world.insert_resource(s);
        world.insert_resource(eight(3));
        let mut fit = |n: usize| {
            world.resource_mut::<Lobby>().players = n;
            world.resource_scope(|w, mut l: Mut<Lobby>| Lobby::fit(&mut l, &mut w.resource_mut::<Seats>()));
            let s = world.resource::<Seats>();
            (s.by_conn(2), s.by_conn(3), world.resource::<Lobby>().players)
        };
        assert_eq!(fit(3), (Some(1), Some(2), 3));
        assert_eq!(fit(2), (Some(0), Some(1), 2));
    }

    /// En una actividad para uno, los demás móviles miran; y un partido de dobles es de cuatro.
    #[test]
    fn the_activity_sets_the_table() {
        let mut s = seats();
        for i in 0..3 {
            s.join(i, &format!("t{i}"));
        }
        let mut l = Lobby::default();
        l.choose(ActivityId::Onslaught);
        assert_eq!((l.people(&s), l.range(&s)), (1, (1, 1)));
        l.choose(ActivityId::Tennis);
        assert_eq!((l.people(&s), l.range(&s)), (3, (4, 4)));
        l.players = 4;
        let ses = Session::start(&l, &s);
        assert_eq!(ses.players.iter().filter(|p| p.cpu).count(), 1);
    }

    /// Quien pierde el móvil a media partida no deja a nadie esperando.
    #[test]
    fn the_cpu_covers_for_lost_phones() {
        let mut s = seats();
        s.join(7, "a");
        s.join(8, "b");
        let ses = Session::start(&eight(3), &s);
        assert_eq!([0, 1, 2].map(|i| ses.automatic(&s, i)), [false, false, true]);
        s.leave(8);
        assert!(ses.automatic(&s, 1));
        // El jugador 1 pierde el móvil: juega la CPU hasta que pulse Espacio.
        s.leave(7);
        assert!(ses.automatic(&s, 0));
        s.0[0].keyboard = true;
        assert!(!ses.automatic(&s, 0));
    }
}
