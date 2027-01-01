//! «Tarde en la isla»: un torneo de 3, 5 o 7 pruebas seguidas, elegidas o al azar. Cada prueba da
//! puntos según el puesto, se van sumando y al final hay una ceremonia. Empieza de día, sigue al
//! atardecer y acaba de noche.

use bevy::prelude::*;

use crate::catalog::{ActivityId, Sport};
use crate::play::{Report, places};
use crate::state::*;

/// Pruebas que puede tener.
pub const LENGTHS: [usize; 3] = [3, 5, 7];
/// Puntos de cada puesto. Quien queda el último también suma: nadie se va de vacío.
pub const POINTS: [u32; MAX_PLAYERS] = [10, 7, 5, 4, 3, 2, 1, 1];

#[derive(Resource, Clone, Debug)]
pub struct Tour {
    /// Se está jugando.
    pub on: bool,
    /// Las pruebas, por orden: siempre están todas puestas, aunque nadie elija.
    pub stops: Vec<ActivityId>,
    /// Prueba que se cambia al tocar un deporte.
    pub cursor: usize,
    /// Por cuál se va.
    pub at: usize,
    /// Cuántos compiten, CPU incluidas.
    pub players: usize,
    /// Puesto de cada uno en cada prueba hecha; 0, si no la ha jugado.
    pub places: Vec<[usize; MAX_PLAYERS]>,
    /// Momento del día que había elegido, para devolverlo al acabar.
    sky: Option<Daytime>,
}

impl Default for Tour {
    fn default() -> Self {
        Self { on: false, stops: vec![], cursor: 0, at: 0, players: 0, places: vec![], sky: None }
    }
}

/// Uno de la clasificación.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub who: usize,
    pub place: usize,
    pub points: u32,
    /// Lo que ha sumado en la última prueba.
    pub earned: u32,
    pub wins: usize,
}

/// Cómo va el torneo, para los resultados de la partida y los móviles.
#[derive(Clone, Debug, Default)]
pub struct Stage {
    pub rows: Vec<Row>,
    /// Prueba recién acabada, desde 1, y cuántas son.
    pub step: (usize, usize),
    /// La siguiente; sin ella, toca la ceremonia.
    pub next: Option<ActivityId>,
    /// Estamos en la ceremonia.
    pub gala: bool,
}

impl Stage {
    /// Lo que pone en el botón de seguir.
    pub fn button(&self) -> String {
        match self.next {
            _ if self.gala => "Otra tarde".into(),
            Some(id) => format!("Siguiente: {}", id.sport().def().title),
            None => "¡A la ceremonia!".into(),
        }
    }

    /// Quiénes van en cabeza.
    pub fn leaders(&self) -> Vec<usize> {
        self.rows.iter().filter(|r| r.place == 1).map(|r| r.who).collect()
    }
}

/// ¿Vale para el torneo? Tiene que poder jugarla toda la gente, y caber todos los que compiten.
pub fn open(id: ActivityId, people: usize, players: usize) -> bool {
    let s = id.spec();
    s.ready && s.humans >= people && s.players.1 >= players
}

/// La versión corta de cada una: son varias seguidas.
pub fn option(id: ActivityId) -> usize {
    match id {
        // La carrera: el descenso va de uno en uno contra el reloj.
        ActivityId::Canoe => id.spec().options.default,
        _ => 0,
    }
}

fn shuffled<T>(mut v: Vec<T>) -> Vec<T> {
    for i in (1..v.len()).rev() {
        v.swap(i, rand::random_range(0..=i));
    }
    v
}

impl Tour {
    /// Menor y mayor número de participantes: al menos dos, y toda la gente que hay.
    pub fn range(people: usize) -> (usize, usize) {
        (people.max(2), MAX_PLAYERS)
    }

    /// Pruebas que se pueden elegir ahora.
    pub fn pool(&self, people: usize) -> Vec<ActivityId> {
        ActivityId::ALL.into_iter().filter(|a| open(*a, people, self.players)).collect()
    }

    /// Actividades de un deporte que valen.
    pub fn offers(&self, s: Sport, people: usize) -> Vec<ActivityId> {
        s.def().activities.iter().map(|a| a.id).filter(|a| open(*a, people, self.players)).collect()
    }

    /// `n` pruebas al azar, sin repetir deporte mientras queden otros.
    pub fn shuffle(&mut self, n: usize, people: usize) {
        self.stops.clear();
        self.fill(n, people);
        self.cursor = 0;
    }

    /// Completa hasta `n` pruebas al azar.
    fn fill(&mut self, n: usize, people: usize) {
        let pool = shuffled(self.pool(people));
        self.stops.truncate(n);
        while self.stops.len() < n {
            let fresh = |a: &&ActivityId| !self.stops.contains(a);
            let other = |a: &&ActivityId| self.stops.iter().all(|b| b.sport() != a.sport());
            let Some(id) = pool.iter().filter(fresh).find(other).or_else(|| pool.iter().find(fresh)).or(pool.first()) else { return };
            self.stops.push(*id);
        }
    }

    /// Cuadra el programa con la gente que hay. Lo ya jugado no se toca.
    pub fn fit(&mut self, people: usize) {
        let (least, most) = Self::range(people);
        // La primera vez, con dos o más, solo la gente; quien está solo se mide con tres CPU.
        let n = if self.players == 0 { if people > 1 { people } else { 4 } } else { self.players };
        self.players = n.clamp(least, most);
        let (players, done) = (self.players, if self.on { self.at + 1 } else { 0 });
        let size = if LENGTHS.contains(&self.stops.len()) { self.stops.len() } else { LENGTHS[0] };
        let bad: Vec<usize> = (done..self.stops.len()).filter(|k| !open(self.stops[*k], people, players)).collect();
        let pool = shuffled(self.pool(people));
        for k in bad {
            let free = |a: &&ActivityId| !self.stops.contains(a);
            if let Some(id) = pool.iter().filter(free).find(|a| self.stops.iter().all(|b| b.sport() != a.sport())).or_else(|| pool.iter().find(free)) {
                self.stops[k] = *id;
            }
        }
        self.fill(size, people);
        self.cursor = self.cursor.min(size - 1);
    }

    /// Cambia cuántas pruebas son, sin perder las que ya están.
    pub fn resize(&mut self, n: usize, people: usize) {
        self.fill(n, people);
        self.cursor = self.cursor.min(n - 1);
    }

    /// Pone un deporte en la prueba señalada y pasa a la siguiente. Si ya es el suyo, cambia de
    /// actividad y se queda.
    pub fn put(&mut self, s: Sport, people: usize) {
        let offers = self.offers(s, people);
        let Some(old) = self.stops.get(self.cursor).copied() else { return };
        let same = offers.iter().position(|a| *a == old);
        let Some(new) = same.map(|k| offers[(k + 1) % offers.len()]).or_else(|| offers.iter().find(|a| !self.stops.contains(a)).or(offers.first()).copied()) else { return };
        // Si ya estaba en otra prueba, se cambian el sitio.
        if let Some(k) = self.stops.iter().position(|a| *a == new) {
            self.stops[k] = old;
        }
        self.stops[self.cursor] = new;
        if same.is_none() {
            self.cursor = (self.cursor + 1) % self.stops.len();
        }
    }

    pub fn begin(&mut self, sky: Daytime) {
        (self.on, self.at, self.sky) = (true, 0, Some(sky));
        self.places.clear();
    }

    /// Se acaba, o se deja. Devuelve el momento del día de antes.
    pub fn stop(&mut self) -> Option<Daytime> {
        self.on = false;
        self.sky.take()
    }

    /// De día, al atardecer y, las últimas, de noche.
    pub fn daytime(&self) -> Daytime {
        Daytime::ALL[(self.at * 3 / self.stops.len().max(1)).min(2)]
    }

    /// Apunta los puestos de la prueba que se acaba de jugar; si se repite, valen los nuevos.
    pub fn note(&mut self, reports: &[Report]) {
        // Quien solo hace bulto, porque la prueba pide más gente, ni suma ni quita puesto.
        let mine: Vec<usize> = reports.iter().take(self.players).map(|r| r.place).collect();
        let mut row = [0; MAX_PLAYERS];
        row.iter_mut().zip(places(&mine)).for_each(|(a, b)| *a = b);
        self.places.truncate(self.at);
        self.places.push(row);
    }

    /// Clasificación: por puntos y, si empatan, por pruebas ganadas.
    pub fn rows(&self) -> Vec<Row> {
        let pay = |p: usize| if p == 0 { 0 } else { POINTS[p.min(MAX_PLAYERS) - 1] };
        let sum = |i: usize| (self.places.iter().map(|r| pay(r[i])).sum::<u32>(), self.places.iter().filter(|r| r[i] == 1).count());
        let all: Vec<(u32, usize)> = (0..self.players).map(sum).collect();
        let mut rows: Vec<Row> = all.iter().enumerate()
            .map(|(who, s)| Row { who, place: 1 + all.iter().filter(|o| *o > s).count(), points: s.0, earned: self.places.last().map_or(0, |r| pay(r[who])), wins: s.1 })
            .collect();
        rows.sort_by_key(|r| (r.place, r.who));
        rows
    }

    pub fn stage(&self) -> Stage {
        Stage { rows: self.rows(), step: (self.at + 1, self.stops.len()), next: self.stops.get(self.at + 1).copied(), gala: false }
    }

    /// Minutos que puede llevar, de menos a más: la versión corta de cada una.
    pub fn minutes(&self) -> u32 {
        let least = |id: &ActivityId| id.spec().minutes.split('-').next().and_then(|m| m.parse::<u32>().ok()).unwrap_or(4);
        let most = |id: &ActivityId| id.spec().minutes.split('-').next_back().and_then(|m| m.parse::<u32>().ok()).unwrap_or(4);
        // A más gente, más cerca del máximo; las partidas largas quedan fuera porque se elige la corta.
        let k = (self.players as u32).saturating_sub(1);
        self.stops.iter().map(|a| least(a) + (most(a).min(12).max(least(a)) - least(a)) * k / 7 + 1).sum()
    }
}

/// En la pantalla del torneo, el programa siempre cuadra con la gente de la sala.
pub fn fit_tour(screen: Res<State<Screen>>, seats: Res<Seats>, mut tour: ResMut<Tour>) {
    if *screen.get() != Screen::Tour {
        return;
    }
    let people = seats.humans();
    let good = LENGTHS.contains(&tour.stops.len()) && tour.players >= Tour::range(people).0 && tour.stops.iter().all(|a| open(*a, people, tour.players));
    if !good {
        tour.fit(people);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tour(people: usize, n: usize) -> Tour {
        let mut t = Tour::default();
        t.fit(people);
        t.shuffle(n, people);
        t
    }

    fn report(places: &[usize]) -> Vec<Report> {
        places.iter().map(|p| Report { place: *p, ..default() }).collect()
    }

    #[test]
    fn everybody_can_play_every_stop() {
        for people in 1..=8 {
            for n in LENGTHS {
                let t = tour(people, n);
                assert_eq!(t.stops.len(), n, "{people} personas");
                assert!(t.stops.iter().all(|a| open(*a, people, t.players)), "{people}: {:?}", t.stops);
                let mut once = t.stops.clone();
                once.sort_by_key(|a| a.spec().slug);
                once.dedup();
                assert_eq!(once.len(), n, "sin repetir: {:?}", t.stops);
                let sports: std::collections::HashSet<_> = t.stops.iter().map(|a| a.sport()).collect();
                let most = Sport::ALL.into_iter().filter(|s| !t.offers(*s, people).is_empty()).count();
                assert_eq!(sports.len(), n.min(most), "deportes distintos mientras los haya");
            }
        }
    }

    #[test]
    fn a_sport_goes_where_it_is_told() {
        let mut t = tour(2, 3);
        t.stops = vec![ActivityId::Golf, ActivityId::Archery, ActivityId::Boxing];
        t.put(Sport::Bowling, 2);
        assert_eq!((t.stops[0], t.cursor), (ActivityId::TenFrames, 1));
        // Otra vez el mismo, en su sitio: la siguiente actividad.
        t.cursor = 0;
        t.put(Sport::Bowling, 2);
        assert_eq!((t.stops[0], t.cursor), (ActivityId::HundredPins, 0));
        // Uno que ya estaba: se cambian.
        t.put(Sport::Boxing, 2);
        assert_eq!(t.stops, [ActivityId::Boxing, ActivityId::Archery, ActivityId::HundredPins]);
        t.resize(5, 2);
        assert_eq!((t.stops.len(), t.stops[0]), (5, ActivityId::Boxing), "alargarlo conserva lo elegido");
    }

    #[test]
    fn points_add_up_and_wins_break_ties() {
        let mut t = tour(3, 3);
        t.begin(Daytime::Day);
        t.note(&report(&[1, 2, 3]));
        t.at = 1;
        t.note(&report(&[3, 3, 1]));
        // Se repite la prueba: cuenta la última.
        t.note(&report(&[3, 1, 2]));
        let rows = t.rows();
        assert_eq!(rows.iter().map(|r| (r.who, r.place, r.points)).collect::<Vec<_>>(), [(1, 1, 17), (0, 2, 15), (2, 3, 12)]);
        assert_eq!((rows[0].earned, rows[0].wins), (10, 1));
        // En un partido de dobles con tres, la CPU de relleno no cuenta.
        t.at = 2;
        t.note(&report(&[1, 3, 3, 1]));
        assert_eq!(t.places[2][..4], [1, 2, 2, 0]);
        assert!(t.stage().next.is_none());
    }

    #[test]
    fn someone_who_arrives_late_fits_in_what_is_left() {
        let mut t = tour(2, 5);
        t.stops = vec![ActivityId::Boxing, ActivityId::PingPong, ActivityId::Golf, ActivityId::Duel, ActivityId::Archery];
        t.begin(Daytime::Sunset);
        t.fit(5);
        assert_eq!((t.players, t.stops[0], t.stops[2]), (5, ActivityId::Boxing, ActivityId::Golf));
        assert!(t.stops[1..].iter().all(|a| open(*a, 5, 5)), "{:?}", t.stops);
        assert_eq!(t.stop(), Some(Daytime::Sunset));
    }

    #[test]
    fn the_afternoon_ends_at_night() {
        for n in LENGTHS {
            let mut t = tour(2, n);
            let sky: Vec<_> = (0..n).map(|k| { t.at = k; t.daytime() }).collect();
            assert_eq!((sky[0], sky[n - 1]), (Daytime::Day, Daytime::Night), "{sky:?}");
        }
    }
}
