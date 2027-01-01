//! Catálogo de deportes y actividades: qué hay, cómo se llama, para cuántos es y con qué gesto
//! se juega. Cada deporte declara su ficha en `sports/<deporte>/mod.rs`; aquí solo están los
//! tipos y la forma de buscarlas.

use bevy::prelude::*;

use crate::avatar::AvatarSpec;
use crate::booth::View;
use crate::kit::Kit;
use crate::motion::Gesture;
use crate::sports;

/// Los quince deportes, en el orden del menú.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Sport {
    Bowling,
    Tennis,
    TableTennis,
    Archery,
    Fencing,
    Golf,
    Disc,
    Basketball,
    Baseball,
    Boxing,
    Canoe,
    Wakeboard,
    WaterScooter,
    Cycling,
    Air,
}

impl Sport {
    pub const ALL: [Sport; 15] = [
        Sport::Bowling, Sport::Tennis, Sport::TableTennis, Sport::Archery, Sport::Fencing,
        Sport::Golf, Sport::Disc, Sport::Basketball, Sport::Baseball, Sport::Boxing,
        Sport::Canoe, Sport::Wakeboard, Sport::WaterScooter, Sport::Cycling, Sport::Air,
    ];

    pub fn def(self) -> &'static SportDef {
        sports::ALL[self as usize]
    }

    /// Dónde puede medirse con el campeón el jugador `who`, con `people` personas en la sala: en la
    /// actividad `from` si queda sitio para él y, si no, en la primera del deporte que lo tenga.
    pub fn arena(self, from: ActivityId, who: usize, people: usize) -> Option<ActivityId> {
        let fits = |s: &Spec| s.ready && who < s.humans && s.champion_fits(people);
        std::iter::once(from.spec()).chain(self.def().activities).find(|s| s.id.sport() == self && fits(s)).map(|s| s.id)
    }
}

/// Las 24 actividades.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum ActivityId {
    /// Bolos: diez entradas.
    #[default]
    TenFrames,
    HundredPins,
    TrickLanes,
    Tennis,
    PingPong,
    Returns,
    Archery,
    Duel,
    Cuts,
    Onslaught,
    Golf,
    DiscDog,
    DiscGolf,
    ThreePoint,
    Streetball,
    Baseball,
    Boxing,
    Canoe,
    Wakeboard,
    WaterScooter,
    Cycling,
    Skydive,
    FreeFlight,
    BalloonFight,
}

impl ActivityId {
    pub const ALL: [ActivityId; 24] = [
        ActivityId::TenFrames, ActivityId::HundredPins, ActivityId::TrickLanes, ActivityId::Tennis,
        ActivityId::PingPong, ActivityId::Returns, ActivityId::Archery, ActivityId::Duel,
        ActivityId::Cuts, ActivityId::Onslaught, ActivityId::Golf, ActivityId::DiscDog,
        ActivityId::DiscGolf, ActivityId::ThreePoint, ActivityId::Streetball, ActivityId::Baseball,
        ActivityId::Boxing, ActivityId::Canoe, ActivityId::Wakeboard, ActivityId::WaterScooter,
        ActivityId::Cycling, ActivityId::Skydive, ActivityId::FreeFlight, ActivityId::BalloonFight,
    ];

    pub fn sport(self) -> Sport {
        use ActivityId::*;
        match self {
            TenFrames | HundredPins | TrickLanes => Sport::Bowling,
            Tennis => Sport::Tennis,
            PingPong | Returns => Sport::TableTennis,
            Archery => Sport::Archery,
            Duel | Cuts | Onslaught => Sport::Fencing,
            Golf => Sport::Golf,
            DiscDog | DiscGolf => Sport::Disc,
            ThreePoint | Streetball => Sport::Basketball,
            Baseball => Sport::Baseball,
            Boxing => Sport::Boxing,
            Canoe => Sport::Canoe,
            Wakeboard => Sport::Wakeboard,
            WaterScooter => Sport::WaterScooter,
            Cycling => Sport::Cycling,
            Skydive | FreeFlight | BalloonFight => Sport::Air,
        }
    }

    pub fn spec(self) -> &'static Spec {
        self.sport().def().activities.iter().find(|a| a.id == self).expect("cada deporte declara sus actividades")
    }
}

/// Un deporte entero.
pub struct SportDef {
    #[cfg_attr(not(test), allow(dead_code))]
    pub sport: Sport,
    /// Nombre corto para los archivos guardados: no se cambia nunca.
    pub slug: &'static str,
    pub title: &'static str,
    /// Una frase para la tarjeta del menú.
    pub text: &'static str,
    pub color: Color,
    pub activities: &'static [Spec],
    pub champion: Champion,
    /// Registra los sistemas de sus actividades con `play::install`.
    pub plugin: fn(&mut App),
    /// Instalaciones fijas en la isla, en coordenadas de su sede (`island::venue`). Lo que
    /// devuelve en `kids` cuelga de la isla y está ahí siempre, también al sobrevolarla.
    pub venue: fn(&mut Kit, &mut Vec<Entity>),
    /// Maqueta para la foto de la tarjeta.
    pub poster: fn(&mut Kit, ActivityId, &mut Vec<Entity>) -> View,
}

/// Rival con nombre propio que aparece a partir de 1500 puntos de habilidad.
pub struct Champion {
    pub name: &'static str,
    /// Lo que dice al presentarse.
    pub line: &'static str,
    pub look: fn() -> AvatarSpec,
}

/// Cómo juegan varios a la vez.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// De uno en uno; los demás miran.
    Turns,
    /// Todos a la vez.
    Together,
}

/// Ficha de una actividad.
pub struct Spec {
    pub id: ActivityId,
    /// Nombre corto para los archivos guardados: no se cambia nunca.
    pub slug: &'static str,
    pub title: &'static str,
    pub text: &'static str,
    /// Duración aproximada, como «5-10».
    pub minutes: &'static str,
    /// Participantes en total, CPU incluidas. Un partido de dobles es siempre (4, 4).
    pub players: (usize, usize),
    /// Cuántos de ellos pueden ser personas.
    pub humans: usize,
    pub pace: Pace,
    /// Lo que se elige antes de jugar: juegos, hoyos, contrarreloj o carrera…
    pub options: Options,
    pub gesture: Gesture,
    /// Los tres pasos del tutorial.
    pub lesson: [Step; 3],
    pub mark: Mark,
    /// Umbrales de la marca para la habilidad en solitario: correcto, bueno y magistral.
    pub solo: [f32; 3],
    pub badges: [Badge; 5],
    /// Ya se puede jugar. Si no, el menú la enseña como «Próximamente».
    pub ready: bool,
}

impl Spec {
    /// «De 1 a 4 jugadores».
    pub fn people(&self) -> String {
        match (if self.players.0 == self.players.1 { 1 } else { self.players.0 }, self.humans) {
            (_, 1) => "Para 1 jugador".into(),
            (a, b) if a == b => format!("Para {a} jugadores"),
            (a, b) => format!("De {a} a {b} jugadores"),
        }
    }

    /// ¿Queda un sitio para el campeón con esa gente? Donde solo juega uno no lo hay nunca.
    pub fn champion_fits(&self, people: usize) -> bool {
        people.min(self.humans) < self.players.1
    }

    /// Opción que toca, aunque venga de otra actividad.
    pub fn option(&self, k: usize) -> usize {
        if k < self.options.list.len() { k } else { self.options.default }
    }
}

pub struct Options {
    pub title: &'static str,
    pub list: &'static [&'static str],
    pub default: usize,
}

impl Options {
    pub const NONE: Options = Options { title: "", list: &[], default: 0 };
}

/// Un paso del tutorial, contado para cada forma de jugar.
pub struct Step {
    pub sensors: &'static str,
    pub touch: &'static str,
    /// En el PC, con teclado y ratón.
    pub keys: &'static str,
}

/// Cómo se mide la mejor marca.
pub struct Mark {
    pub unit: &'static str,
    pub digits: usize,
    /// Menos es mejor.
    pub lower: bool,
}

/// Insignia: una meta con nombre propio.
pub struct Badge {
    pub title: &'static str,
    pub text: &'static str,
    pub test: Test,
}

/// Cuándo se gana una insignia. Los nombres son los de `Court::stat`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Test {
    /// La marca de la partida llega a este valor (o baja hasta él, si menos es mejor).
    Mark(f32),
    /// Un dato de una sola partida llega a este valor: racha, gesto, partida perfecta…
    Stat(&'static str, f32),
    /// El mismo dato, sumado entre todas las partidas del perfil.
    Total(&'static str, f32),
    /// Ganar al campeón o la campeona del deporte.
    Champion,
    /// Como `Stat`, pero la condición no se cuenta hasta conseguirla.
    Secret(&'static str, f32),
}

impl Badge {
    pub fn secret(&self) -> bool {
        matches!(self.test, Test::Secret(..))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Los quince campeones tienen dónde jugar, también los de arco y wakeboard, que no llevan insignia.
    #[test]
    fn every_champion_has_somewhere_to_play() {
        for s in Sport::ALL {
            assert!(s.arena(s.def().activities[0].id, 0, 1).is_some(), "{}", s.def().slug);
        }
        let arena = |from: ActivityId, who, people| from.sport().arena(from, who, people);
        assert_eq!(arena(ActivityId::Archery, 0, 7), Some(ActivityId::Archery));
        assert_eq!(arena(ActivityId::Archery, 0, 8), None, "con ocho personas no cabe");
        assert_eq!(arena(ActivityId::Boxing, 0, 2), None);
        // El asalto es para uno solo: se le reta en el duelo.
        assert_eq!(arena(ActivityId::Onslaught, 0, 1), Some(ActivityId::Duel));
        assert_eq!(arena(ActivityId::ThreePoint, 1, 8), Some(ActivityId::Streetball));
        assert_eq!(arena(ActivityId::ThreePoint, 5, 8), None, "a ese no le tocaría jugar");
    }

    #[test]
    fn the_catalog_is_whole() {
        let mut slugs = HashSet::new();
        let mut names = HashSet::new();
        let mut badges = 0;
        for (k, s) in Sport::ALL.into_iter().enumerate() {
            let d = s.def();
            assert_eq!((d.sport, s as usize), (s, k));
            assert!(slugs.insert(d.slug) && names.insert(d.champion.name), "{}", d.slug);
            assert!(!d.activities.is_empty());
        }
        let mut titles = HashSet::new();
        for id in ActivityId::ALL {
            let a = id.spec();
            assert!(slugs.insert(a.slug) || a.slug == id.sport().def().slug, "{}", a.slug);
            assert!((1..=8).contains(&a.players.0) && a.players.0 <= a.players.1 && a.players.1 <= 8 && a.humans <= a.players.1, "{}", a.slug);
            assert!(a.options.list.is_empty() || a.options.default < a.options.list.len());
            assert!(a.text.chars().count() <= 170, "{}: texto largo", a.slug);
            let sorted = if a.mark.lower { a.solo[0] >= a.solo[1] && a.solo[1] >= a.solo[2] } else { a.solo[0] <= a.solo[1] && a.solo[1] <= a.solo[2] };
            assert!(sorted, "{}: umbrales desordenados", a.slug);
            for b in &a.badges {
                assert!(titles.insert(b.title), "insignia repetida: {}", b.title);
                badges += 1;
            }
        }
        assert_eq!(badges, 120);
    }
}
