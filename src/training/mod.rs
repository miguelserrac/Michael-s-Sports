//! Entrenamiento: quince retos cortos con medallas de bronce a platino.
//!
//! Cada reto vive en el `drills.rs` de su deporte y usa su física y su escena:
//!
//! ```ignore
//! play::install_drill(app, Drill::Spares, setup, play);      // en el `plugin` del deporte
//!
//! let me = court.runner();                                    // quién lo hace; los demás miran
//! court.tally(&mut kit, puntos);                              // en cada fotograma: marca y medallas
//! court.complete(puntos, format!("{puntos} semiplenos"));     // se acabó
//! ```
//!
//! Con varias personas van de una en una: al acabar la primera, el marco vuelve a montar la escena
//! para la siguiente (`Relay`). El tutorial, la cuenta atrás, los resultados y la revancha son los de
//! siempre. `checkup` es el test de forma, que se hace con tres de estos retos.

pub mod checkup;

use bevy::prelude::*;

use self::checkup::Axis;
use crate::audio::{Sfx, sfx, sfx_with};
use crate::catalog::{ActivityId, Step};
use crate::geo::*;
use crate::kit::Kit;
use crate::motion::Gesture;
use crate::network::Haptic;
use crate::play::hud::{Corner, Piece};
use crate::play::{Court, Match, MatchSet, Phase, Report, fx, places};
use crate::state::*;

/// Un reto de entrenamiento.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Drill {
    TennisReturn,
    TennisTiming,
    TennisTargets,
    HomeRuns,
    PitchControl,
    BatContact,
    Spares,
    PowerBowl,
    CurveBowl,
    Putting,
    Approach,
    TargetGolf,
    HeavyBag,
    Dodging,
    Mitts,
}

pub struct DrillInfo {
    /// Nombre corto para los archivos guardados: no se cambia nunca.
    pub slug: &'static str,
    pub title: &'static str,
    pub text: &'static str,
    pub activity: ActivityId,
    pub gesture: Gesture,
    /// Los dos primeros pasos del tutorial, que son del gesto, y el tercero, que es del reto.
    pub how: &'static [Step; 2],
    pub tip: Step,
    /// Lo que mide en el test de forma.
    pub axis: Axis,
    pub unit: &'static str,
    /// Marcas de bronce, plata, oro y platino.
    pub medals: [f32; 4],
    pub ready: bool,
}

/// Un paso que se cuenta igual para todos los mandos.
const fn same(text: &'static str) -> Step {
    Step { sensors: text, touch: text, keys: text }
}

const BOWL: [Step; 2] = [
    Step { sensors: "Mantén el botón: tienes la bola. Inclina el móvil para colocarte.", touch: "Colócate con los botones y pon el dedo en la bola.", keys: "Colócate con izquierda y derecha." },
    Step { sensors: "Brazo atrás y adelante, y suelta el botón (¡no el móvil!).", touch: "Desliza hacia arriba: rápido es fuerte y curvo, con efecto.", keys: "Arrastra hacia arriba con el ratón, o mantén y suelta tu tecla." },
];
const RACKET: [Step; 2] = [
    Step { sensors: "Agarra el móvil como una raqueta. Tu tenista corre solo.", touch: "Tu tenista corre solo: tú golpeas.", keys: "Tu tenista corre solo: tú golpeas." },
    Step { sensors: "Da un golpe con el brazo cuando el aro se cierre sobre la bola.", touch: "Desliza el dedo cuando el aro se cierre sobre la bola.", keys: "Pulsa tu tecla cuando el aro se cierre sobre la bola." },
];
const BAT: [Step; 2] = [
    Step { sensors: "Agarra el móvil como un bate, junto al hombro.", touch: "Mira a la lanzadora y espera la bola.", keys: "Mira a la lanzadora y espera la bola." },
    Step { sensors: "Batea cuando la bola llegue al plato.", touch: "Desliza cuando la bola llegue al plato.", keys: "Pulsa tu tecla cuando la bola llegue al plato." },
];
const PITCH: [Step; 2] = [
    Step { sensors: "Mantén el botón: tienes la bola en la mano.", touch: "Pon el dedo sobre la bola.", keys: "Pulsa sobre la bola, o mantén tu tecla." },
    Step { sensors: "Lanza con el brazo hacia la ventana y suelta el botón.", touch: "Desliza hacia la ventana que quieras.", keys: "Arrastra hacia la ventana, o apunta con las flechas y suelta." },
];
const CLUB: [Step; 2] = [
    Step { sensors: "Baja el móvil como un palo. Con los botones o inclinándolo, apuntas.", touch: "Apunta con los botones y pon el dedo en la bola.", keys: "Las flechas mueven la línea de tiro." },
    Step { sensors: "Llévalo atrás hasta la marca dorada y golpea hacia delante.", touch: "Arrastra hacia atrás hasta la marca dorada y suelta.", keys: "Mantén tu tecla hasta la marca dorada y suelta." },
];
const BAG: [Step; 2] = [
    Step { sensors: "Puñetazos al frente con el móvil: los puños se turnan solos.", touch: "Toca los guantes, primero uno y luego otro.", keys: "Tu tecla golpea; con las flechas eliges el puño." },
    same("Si no paras, cada golpe hace más daño."),
];
const DODGE: [Step; 2] = [
    Step { sensors: "Inclínate a un lado con el móvil en las manos.", touch: "Desliza a un lado para apartarte.", keys: "Flechas a los lados para apartarte." },
    same("Mira la flecha: dice hacia dónde. Luego vuelve al centro."),
];
const MITTS: [Step; 2] = [
    Step { sensors: "Puñetazo al frente en cuanto se encienda una manopla.", touch: "Toca un guante en cuanto se encienda una manopla.", keys: "Pulsa tu tecla en cuanto se encienda una manopla." },
    same("Da igual con qué mano: el juego pone la buena."),
];

impl Drill {
    pub const ALL: [Drill; 15] = [
        Drill::TennisReturn, Drill::TennisTiming, Drill::TennisTargets, Drill::HomeRuns, Drill::PitchControl,
        Drill::BatContact, Drill::Spares, Drill::PowerBowl, Drill::CurveBowl, Drill::Putting,
        Drill::Approach, Drill::TargetGolf, Drill::HeavyBag, Drill::Dodging, Drill::Mitts,
    ];

    pub fn info(self) -> &'static DrillInfo {
        use ActivityId::*;
        use Axis::*;
        macro_rules! d {
            ($slug:literal, $title:literal, $text:literal, $activity:expr, $gesture:ident $how:ident, $tip:literal, $axis:expr, $unit:literal, $medals:expr, $ready:literal) => {{
                const D: DrillInfo = DrillInfo { slug: $slug, title: $title, text: $text, activity: $activity, gesture: Gesture::$gesture, how: &$how, tip: same($tip), axis: $axis, unit: $unit, medals: $medals, ready: $ready };
                &D
            }};
        }
        match self {
            Drill::TennisReturn => d!("tenis-devolver", "Muro humano", "Devuelve todas las bolas que puedas sin fallar.", Tennis, Racket RACKET, "Tienes tres vidas. Cada vez vienen más deprisa.", Stamina, "bolas", [8.0, 18.0, 32.0, 45.0], true),
            Drill::TennisTiming => d!("tenis-sincronizar", "Justo a tiempo", "Golpea la bola en su instante perfecto.", Tennis, Racket RACKET, "Cuanto más clavado, más puntos. Si encadenas perfectos, se multiplican.", Speed, "puntos", [300.0, 650.0, 1100.0, 1700.0], true),
            Drill::TennisTargets => d!("tenis-punteria", "Diana en la pista", "Manda la bola a las zonas que se encienden.", Tennis, Racket RACKET, "Pronto va a un lado y tarde al otro: así se apunta.", Balance, "dianas", [4.0, 9.0, 15.0, 20.0], true),
            Drill::HomeRuns => d!("beisbol-jonrones", "Lluvia de jonrones", "Diez lanzamientos: saca del campo los que puedas.", Baseball, Bat BAT, "Son diez bolas. Con fuerza y en su momento, ¡fuera del campo!", Speed, "jonrones", [1.0, 4.0, 7.0, 10.0], false),
            Drill::PitchControl => d!("beisbol-control", "Nueve ventanas", "Lanza a la ventana que se ilumina.", Baseball, Pitch PITCH, "La ventana encendida vale doble.", Balance, "puntos", [9.0, 16.0, 20.0, 23.0], false),
            Drill::BatContact => d!("beisbol-bateo", "Batear al hueco", "Lleva la bola a la zona marcada del campo.", Baseball, Bat BAT, "Pronto va a un lado y tarde al otro: busca la zona encendida.", Balance, "puntos", [200.0, 500.0, 900.0, 1400.0], false),
            Drill::Spares => d!("bolos-semiplenos", "Cazasemiplenos", "Derriba los bolos que quedan de un solo tiro.", TenFrames, Bowl BOWL, "Una bola por jugada, y cada una más difícil que la anterior.", Balance, "semiplenos", [2.0, 4.0, 6.0, 8.0], true),
            Drill::PowerBowl => d!("bolos-potencia", "Fuerza bruta", "Cada tanda trae más bolos: ¡a toda velocidad!", TenFrames, Bowl BOWL, "Lanza fuerte y por el centro: cada tanda planta más bolos.", Speed, "bolos", [170.0, 255.0, 275.0, 290.0], true),
            Drill::CurveBowl => d!("bolos-efecto", "Bola con curva", "Rodea la barrera con efecto y derriba lo de detrás.", TenFrames, Bowl BOWL, "Gira la muñeca o curva el trazo para rodear la barrera.", Balance, "bolos", [15.0, 42.0, 58.0, 72.0], true),
            Drill::Putting => d!("golf-putt", "Pulso firme", "Emboca putts cada vez más largos.", Golf, Golf CLUB, "Mira la cuesta: la bola se va hacia abajo.", Balance, "hoyos", [2.0, 5.0, 8.0, 10.0], true),
            Drill::Approach => d!("golf-green", "Al green", "Deja la bola lo más cerca posible de la bandera.", Golf, Golf CLUB, "Cuanto más cerca de la bandera, más puntos.", Balance, "puntos", [250.0, 520.0, 750.0, 950.0], true),
            Drill::TargetGolf => d!("golf-punteria", "Islas flotantes", "Acierta en las dianas que flotan en la bahía.", Golf, Golf CLUB, "Las islas lejanas y pequeñas valen más.", Balance, "puntos", [70.0, 180.0, 300.0, 430.0], true),
            Drill::HeavyBag => d!("boxeo-saco", "Saco de arena", "Rompe todos los sacos que puedas en un minuto.", Boxing, Punch BAG, "Rómpelo y cae otro: cada saco es más duro que el anterior.", Stamina, "sacos", [6.0, 13.0, 18.0, 21.0], false),
            Drill::Dodging => d!("boxeo-esquivar", "Cintura de mimbre", "Esquiva las pelotas inclinándote.", Boxing, Punch DODGE, "Aquí no se pega: apártate de cada pelota.", Stamina, "pelotas", [15.0, 38.0, 62.0, 85.0], false),
            Drill::Mitts => d!("boxeo-golpear", "Manoplas", "Golpea la manopla que se enciende y no la otra.", Boxing, Punch MITTS, "Rápido, pero sin tocar la manopla roja.", Speed, "puntos", [18.0, 42.0, 64.0, 92.0], false),
        }
    }

    /// Medalla de una marca: 0 ninguna, 1 bronce, 2 plata, 3 oro y 4 platino.
    pub fn medal(self, mark: f32) -> u8 {
        self.info().medals.iter().filter(|m| mark >= **m).count() as u8
    }

    /// Los tres pasos de su tutorial.
    pub fn steps(self) -> [&'static Step; 3] {
        let i = self.info();
        [&i.how[0], &i.how[1], &i.tip]
    }
}

/// Turnos de un reto: quién lo hace, y cómo les ha ido a los que ya han pasado.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Relay {
    pub queue: Vec<usize>,
    pub done: Vec<Report>,
    /// Medalla que lleva quien lo está haciendo, para celebrarla en cuanto cae.
    medal: u8,
    /// Ha terminado y le toca al siguiente: segundos que quedan de despedida.
    handover: Option<f32>,
}

impl Relay {
    pub fn new(queue: Vec<usize>) -> Self {
        Self { queue, ..default() }
    }

    /// Quién lo hace ahora.
    pub fn now(&self) -> usize {
        self.queue.get(self.done.len()).or(self.queue.last()).copied().unwrap_or(0)
    }

    /// La misma cola, desde el principio.
    pub fn restart(&mut self) {
        *self = Self::new(std::mem::take(&mut self.queue));
    }

    /// Apunta una marca. Con el último, devuelve los informes de toda la mesa: los de quienes solo
    /// miraban van sin marca.
    fn note(&mut self, mark: f32, detail: String, people: usize) -> Option<Vec<Report>> {
        self.done.push(Report { mark: Some(mark), detail, ..default() });
        self.medal = 0;
        if self.done.len() < self.queue.len() {
            return None;
        }
        let mut all = vec![Report::default(); people];
        for (i, r) in self.queue.iter().zip(&self.done) {
            if let Some(slot) = all.get_mut(*i) {
                *slot = r.clone();
            }
        }
        let place = places(&all.iter().map(|r| r.mark.map_or(f32::MAX, |m| -m)).collect::<Vec<_>>());
        all.iter_mut().zip(place).for_each(|(r, p)| r.place = p);
        Some(all)
    }
}

impl Court<'_, '_> {
    /// Quién hace el reto. Los demás de la mesa esperan su turno o miran.
    pub fn runner(&self) -> usize {
        self.game.relay.now()
    }

    /// Marca que se lleva, en cada fotograma: tarjetas, barra de medallas y fiesta al caer una.
    pub fn tally(&mut self, kit: &mut Kit, mark: f32) {
        let Some(d) = self.game.drill else { return };
        let me = self.runner();
        self.hud.turn = Some(me);
        self.hud.scores[me] = format!("{mark:.0}");
        for k in 0..self.game.relay.done.len() {
            let (i, m) = (self.game.relay.queue[k], self.game.relay.done[k].mark.unwrap_or(0.0));
            self.hud.scores[i] = format!("{m:.0}");
        }
        self.hud.pin("medallas", 0, None, Corner::TopLeft, Piece::Medals { mark, goals: d.info().medals, unit: d.info().unit });
        let medal = d.medal(mark);
        if medal > self.game.relay.medal {
            self.game.relay.medal = medal;
            sfx(&mut kit.commands, Sfx::Badge);
            self.buzz(me, Haptic::Good);
        }
        let name = self.session.name(me).to_string();
        for i in (0..self.n()).filter(|i| *i != me) {
            self.watch(i, format!("Turno de {name}"), "Mira la tele y anima.");
        }
    }

    /// Fin del reto para quien lo hace. Si queda gente en la cola, le toca al siguiente.
    pub fn complete(&mut self, mark: f32, detail: impl Into<String>) {
        let n = self.n();
        if self.game.relay.handover.is_some() {
            return;
        }
        match self.game.relay.note(mark, detail.into(), n) {
            Some(all) => self.game.finish(all),
            None => self.game.relay.handover = Some(PASS),
        }
    }
}

/// Lo que se ve el resultado de uno antes de que entre el siguiente.
const PASS: f32 = 1.6;

pub fn plugin(app: &mut App) {
    app.init_resource::<checkup::Checkup>()
        .add_systems(OnEnter(Screen::Match), herald.after(MatchSet::Setup))
        .add_systems(Update, hand_over.after(MatchSet::Play).run_if(in_state(Screen::Match)));
}

/// Cambio de manos: se vuelve a montar la escena para el siguiente, sin repetir el tutorial.
fn hand_over(mut commands: Commands, time: Res<Time>, mut game: ResMut<Match>, session: Res<Session>, mut next: ResMut<NextState<Screen>>) {
    let Some(t) = game.relay.handover else { return };
    if game.phase != Phase::Play {
        return;
    }
    if t == PASS {
        let who = game.relay.queue[game.relay.done.len() - 1].min(session.len() - 1);
        let detail = game.relay.done.last().map_or(String::new(), |r| r.detail.clone());
        fx::shout(&mut commands, &format!("{}: {detail}", session.name(who)), PLAYER_COLORS[who], PASS);
        sfx(&mut commands, Sfx::Fanfare);
    }
    game.relay.handover = Some(t - time.delta_secs());
    if t <= 0.0 {
        game.relay.handover = None;
        game.again = true;
        next.set(Screen::Match);
    }
}

/// «¡Le toca a Ana!», al entrar cada uno menos el primero.
fn herald(mut commands: Commands, game: Res<Match>, session: Res<Session>) {
    if game.drill.is_some() && !game.relay.done.is_empty() {
        let who = game.relay.now();
        fx::shout(&mut commands, &format!("¡Le toca a {}!", session.name(who)), lighten(PLAYER_COLORS[who], 0.1), 1.2);
        sfx_with(&mut commands, Sfx::Whoosh, 0.8, 1.1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn fifteen_drills_three_for_each_of_five_sports() {
        let sports: HashSet<_> = Drill::ALL.map(|d| d.info().activity.sport()).into();
        assert_eq!(sports.len(), 5);
        assert!(sports.iter().all(|s| Drill::ALL.iter().filter(|d| d.info().activity.sport() == *s).count() == 3));
        assert_eq!(Drill::ALL.map(|d| d.info().slug).into_iter().collect::<HashSet<_>>().len(), 15);
        assert!(Drill::ALL.iter().all(|d| d.info().medals.is_sorted()));
        let goals = Drill::TennisReturn.info().medals;
        assert_eq!([goals[0] - 1.0, goals[0], goals[1], goals[3] + 50.0].map(|m| Drill::TennisReturn.medal(m)), [0, 1, 2, 4]);
    }

    /// Cada uno en su turno; quien solo mira se queda sin marca y detrás de todos.
    #[test]
    fn people_take_turns_and_onlookers_get_nothing() {
        let mut r = Relay::new(vec![0, 2]);
        assert_eq!(r.now(), 0);
        assert!(r.note(5.0, "5".into(), 3).is_none());
        assert_eq!(r.now(), 2);
        let all = r.note(9.0, "9".into(), 3).unwrap();
        assert_eq!(all.iter().map(|r| (r.place, r.mark)).collect::<Vec<_>>(), [(2, Some(5.0)), (3, None), (1, Some(9.0))]);
        r.restart();
        assert_eq!(r, Relay::new(vec![0, 2]));
    }
}
