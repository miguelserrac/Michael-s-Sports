//! Entrenamiento: quince retos cortos con medallas de bronce a platino.
//!
//! Cada reto se juega dentro de su actividad: el módulo del deporte mira `Match::drill` y monta la
//! variante. Al acabar llama a `Court::finish` con la marca del reto.

use crate::catalog::ActivityId;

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
    pub unit: &'static str,
    /// Marcas de bronce, plata, oro y platino.
    pub medals: [f32; 4],
    pub ready: bool,
}

impl Drill {
    pub const ALL: [Drill; 15] = [
        Drill::TennisReturn, Drill::TennisTiming, Drill::TennisTargets, Drill::HomeRuns, Drill::PitchControl,
        Drill::BatContact, Drill::Spares, Drill::PowerBowl, Drill::CurveBowl, Drill::Putting,
        Drill::Approach, Drill::TargetGolf, Drill::HeavyBag, Drill::Dodging, Drill::Mitts,
    ];

    pub fn info(self) -> &'static DrillInfo {
        use ActivityId::*;
        macro_rules! d {
            ($slug:literal, $title:literal, $text:literal, $activity:expr, $unit:literal, $medals:expr) => {{
                const D: DrillInfo = DrillInfo { slug: $slug, title: $title, text: $text, activity: $activity, unit: $unit, medals: $medals, ready: false };
                &D
            }};
        }
        match self {
            Drill::TennisReturn => d!("tenis-devolver", "Muro humano", "Devuelve todas las bolas que puedas sin fallar.", Tennis, "bolas", [8.0, 15.0, 25.0, 40.0]),
            Drill::TennisTiming => d!("tenis-sincronizar", "Justo a tiempo", "Golpea la bola en su instante perfecto.", Tennis, "puntos", [300.0, 600.0, 900.0, 1200.0]),
            Drill::TennisTargets => d!("tenis-punteria", "Diana en la pista", "Manda la bola a las zonas que se encienden.", Tennis, "dianas", [4.0, 8.0, 12.0, 16.0]),
            Drill::HomeRuns => d!("beisbol-jonrones", "Lluvia de jonrones", "Diez lanzamientos: saca del campo los que puedas.", Baseball, "jonrones", [2.0, 4.0, 6.0, 9.0]),
            Drill::PitchControl => d!("beisbol-control", "Nueve ventanas", "Lanza a la ventana que se ilumina.", Baseball, "ventanas", [3.0, 5.0, 7.0, 9.0]),
            Drill::BatContact => d!("beisbol-bateo", "Batear al hueco", "Lleva la bola a la zona marcada del campo.", Baseball, "puntos", [300.0, 600.0, 900.0, 1300.0]),
            Drill::Spares => d!("bolos-semiplenos", "Cazasemiplenos", "Derriba los bolos que quedan de un solo tiro.", TenFrames, "semiplenos", [3.0, 5.0, 7.0, 10.0]),
            Drill::PowerBowl => d!("bolos-potencia", "Fuerza bruta", "Cada tanda trae más bolos: ¡a toda velocidad!", TenFrames, "bolos", [60.0, 110.0, 160.0, 210.0]),
            Drill::CurveBowl => d!("bolos-efecto", "Bola con curva", "Rodea la barrera con efecto y derriba lo de detrás.", TenFrames, "bolos", [15.0, 30.0, 45.0, 60.0]),
            Drill::Putting => d!("golf-putt", "Pulso firme", "Emboca putts cada vez más largos.", Golf, "hoyos", [3.0, 5.0, 7.0, 9.0]),
            Drill::Approach => d!("golf-green", "Al green", "Deja la bola lo más cerca posible de la bandera.", Golf, "puntos", [250.0, 450.0, 650.0, 850.0]),
            Drill::TargetGolf => d!("golf-punteria", "Islas flotantes", "Acierta en las dianas que flotan en la bahía.", Golf, "puntos", [200.0, 400.0, 600.0, 800.0]),
            Drill::HeavyBag => d!("boxeo-saco", "Saco de arena", "Rompe todos los sacos que puedas en un minuto.", Boxing, "sacos", [4.0, 8.0, 12.0, 16.0]),
            Drill::Dodging => d!("boxeo-esquivar", "Cintura de mimbre", "Esquiva las pelotas inclinándote.", Boxing, "pelotas", [15.0, 30.0, 45.0, 60.0]),
            Drill::Mitts => d!("boxeo-golpear", "Manoplas", "Golpea la manopla que se enciende y no la otra.", Boxing, "golpes", [15.0, 30.0, 45.0, 60.0]),
        }
    }

    /// Medalla de una marca: 0 ninguna, 1 bronce, 2 plata, 3 oro y 4 platino.
    pub fn medal(self, mark: f32) -> u8 {
        self.info().medals.iter().filter(|m| mark >= **m).count() as u8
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
        assert_eq!([7.0, 8.0, 15.0, 99.0].map(|m| Drill::TennisReturn.medal(m)), [0, 1, 2, 4]);
    }
}
