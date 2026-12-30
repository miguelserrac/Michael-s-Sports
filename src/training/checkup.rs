//! Test de forma: tres retos al azar, uno de equilibrio, uno de velocidad y uno de resistencia, que
//! dan un índice de 0 a 100. Cuenta una vez al día por perfil; repetirlo solo sirve para practicar.
//!
//! Es un juego: compara tus marcas en los retos con las de los días anteriores y nada más. No sabe
//! ni pregunta nada de quien juega.

use bevy::prelude::*;

use super::Drill;
use crate::progress::{Fit, Profile};

/// Lo que mide cada reto, en el orden del triángulo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    /// Pulso y puntería.
    Balance,
    /// Reflejos y potencia.
    Speed,
    /// Aguantar sin fallar.
    Stamina,
}

impl Axis {
    pub const ALL: [Axis; 3] = [Axis::Balance, Axis::Speed, Axis::Stamina];

    pub fn label(self) -> &'static str {
        ["Equilibrio", "Velocidad", "Resistencia"][self as usize]
    }
}

/// Nota de cada medalla, de bronce a platino.
const NOTES: [f32; 4] = [35.0, 60.0, 80.0, 100.0];
/// Tests que se guardan de cada perfil: más de un año a diario.
pub const KEEP: usize = 400;

/// Nota de 0 a 100 de una marca: a medias entre dos medallas, a medias entre sus notas.
pub fn grade(d: Drill, mark: f32) -> f32 {
    let mut from = (0.0, 0.0);
    for to in d.info().medals.into_iter().zip(NOTES) {
        if mark < to.0 {
            return (from.1 + (to.1 - from.1) * (mark - from.0) / (to.0 - from.0)).max(0.0);
        }
        from = to;
    }
    100.0
}

/// El índice: la media de las tres notas, con un pellizco para la más floja. Quien va parejo saca lo
/// mismo que su media; quien descuida una, algo menos.
pub fn index(notes: [f32; 3]) -> f32 {
    let mean = notes.iter().sum::<f32>() / 3.0;
    let low = notes.into_iter().fold(f32::MAX, f32::min);
    (0.8 * mean + 0.2 * low).clamp(0.0, 100.0)
}

/// Lo que se le dice a un índice, siempre en tono de juego.
pub fn verdict(index: f32) -> &'static str {
    match index {
        v if v < 20.0 => "¡Calentando motores!",
        v if v < 40.0 => "¡Buen comienzo!",
        v if v < 60.0 => "¡Vas cogiendo ritmo!",
        v if v < 80.0 => "¡En plena forma!",
        v if v < 95.0 => "¡Imparable!",
        _ => "¡Leyenda de la isla!",
    }
}

/// Mezcla de bits: la misma semilla da siempre lo mismo.
fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Los tres retos del día de un perfil, uno por eje. `round` cambia al repetir. De entre los que se
/// pueden jugar, y de deportes distintos si es posible.
pub fn trials(id: &str, day: i64, round: u32, ready: &[Drill]) -> Vec<Drill> {
    let mut seed = id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)) ^ mix(day as u64) ^ mix(round as u64 + 0x9e37);
    let mut out: [Option<Drill>; 3] = [None; 3];
    // Empieza por el eje con menos donde elegir.
    let mut order = Axis::ALL;
    order.sort_by_key(|a| ready.iter().filter(|d| d.info().axis == *a).count());
    for a in order {
        let used = |d: &Drill| out.iter().flatten().any(|o| o.info().activity.sport() == d.info().activity.sport());
        let all: Vec<Drill> = ready.iter().copied().filter(|d| d.info().axis == a).collect();
        let fresh: Vec<Drill> = all.iter().copied().filter(|d| !used(d)).collect();
        let pool = if fresh.is_empty() { all } else { fresh };
        seed = mix(seed.wrapping_add(0x9e37_79b9_7f4a_7c15));
        out[a as usize] = (!pool.is_empty()).then(|| pool[(seed % pool.len().max(1) as u64) as usize]);
    }
    out.into_iter().flatten().collect()
}

/// ¿Cuenta un test hecho hoy? Solo si ese día no hay otro. Si el reloj del PC se ha movido, hacia
/// delante o hacia atrás, manda el día que diga ahora: ni se bloquea ni se borra nada.
pub fn counts(me: Option<&Profile>, today: i64) -> bool {
    me.is_none_or(|p| p.fitness.iter().all(|f| f.day() != today))
}

/// El test en marcha y el último resultado.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Checkup {
    /// Asiento de quien lo hace.
    pub seat: usize,
    pub trials: Vec<Drill>,
    /// Notas de las que ya ha acabado.
    pub notes: Vec<f32>,
    /// Veces que se ha repetido hoy: cambian los retos.
    pub round: u32,
    /// Resultado recién sacado, de quién es y si se ha guardado.
    pub result: Option<(String, Fit, bool)>,
}

impl Checkup {
    /// ¿Hay un test a medias?
    pub fn active(&self) -> bool {
        !self.trials.is_empty() && self.result.is_none()
    }

    /// El reto que toca, si queda alguno.
    pub fn next(&self) -> Option<Drill> {
        self.trials.get(self.notes.len()).copied().filter(|_| self.active())
    }

    pub fn begin(&mut self, seat: usize, trials: Vec<Drill>) {
        *self = Self { seat, trials, round: self.round, ..default() };
    }

    /// Se deja a medias, o se cierra el resultado.
    pub fn quit(&mut self) {
        *self = Self { round: self.round, seat: self.seat, ..default() };
    }

    /// Apunta la marca del reto que tocaba. Con el tercero sale el resultado, que va al perfil si hoy
    /// aún no había ninguno.
    pub fn note(&mut self, d: Drill, mark: f32, id: &str, me: &mut Profile, when: u64, today: i64) {
        if self.next() != Some(d) {
            return;
        }
        self.notes.push(grade(d, mark));
        if self.notes.len() < self.trials.len() {
            return;
        }
        let of = |a: Axis| self.trials.iter().position(|d| d.info().axis == a).map_or(0.0, |k| self.notes[k]);
        let fit = Fit { when, day: today, balance: of(Axis::Balance), speed: of(Axis::Speed), stamina: of(Axis::Stamina) };
        let saved = counts(Some(me), today);
        if saved {
            me.fitness.push(fit);
            me.fitness.drain(..me.fitness.len().saturating_sub(KEEP));
        }
        self.round += 1;
        self.result = Some((id.into(), fit, saved));
    }
}

/// Días desde 1970 en la hora de aquí: el «hoy» de quien juega.
pub fn today() -> i64 {
    local_seconds().div_euclid(86_400)
}

/// Segundos desde 1970 tal como los marca el reloj de la pared.
#[cfg(windows)]
fn local_seconds() -> i64 {
    /// Año, mes, día de la semana, día, hora, minuto, segundo y milésimas.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(out: *mut [u16; 8]);
    }
    let mut t = [0u16; 8];
    // SEGURIDAD: `SYSTEMTIME` son ocho enteros de 16 bits seguidos, y el sistema solo escribe ahí.
    unsafe { GetLocalTime(&mut t) };
    let [year, month, _, day, h, m, s, _] = t.map(i64::from);
    days(year, month, day) * 86_400 + h * 3600 + m * 60 + s
}

/// Fuera de Windows, el desfase de la zona horaria lo sabe la biblioteca de C.
#[cfg(unix)]
fn local_seconds() -> i64 {
    /// `struct tm` de Linux y macOS, con holgura.
    #[repr(C)]
    struct Tm {
        parts: [std::ffi::c_int; 9],
        offset: std::ffi::c_long,
        rest: [u64; 4],
    }
    unsafe extern "C" {
        fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
    }
    let now = crate::progress::now() as i64;
    let mut tm = Tm { parts: [0; 9], offset: 0, rest: [0; 4] };
    // SEGURIDAD: los dos punteros son de variables vivas y `Tm` es al menos tan grande como el suyo.
    let done = unsafe { !localtime_r(&now, &mut tm).is_null() };
    now + if done { tm.offset as i64 } else { 0 }
}

#[cfg(not(any(windows, unix)))]
fn local_seconds() -> i64 {
    crate::progress::now() as i64
}

/// Días desde 1970 de una fecha del calendario.
#[cfg(any(windows, test))]
fn days(year: i64, month: i64, day: i64) -> i64 {
    // Años que empiezan en marzo: así el día de más queda al final.
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn grades_go_from_nothing_to_a_hundred() {
        for d in Drill::ALL {
            let m = d.info().medals;
            assert_eq!([0.0, m[0], m[1], m[2], m[3], m[3] * 2.0].map(|v| grade(d, v).round()), [0.0, 35.0, 60.0, 80.0, 100.0, 100.0], "{d:?}");
            let half = grade(d, (m[0] + m[1]) / 2.0);
            assert!((47.0..48.0).contains(&half));
            assert_eq!(grade(d, -50.0), 0.0);
        }
    }

    #[test]
    fn a_neglected_side_costs_a_little() {
        assert_eq!([index([0.0; 3]), index([100.0; 3]), index([60.0; 3])].map(f32::round), [0.0, 100.0, 60.0]);
        assert!(index([90.0, 90.0, 0.0]) < 60.0 && index([90.0, 90.0, 0.0]) > 40.0);
        assert!(index([50.0, 60.0, 70.0]) > index([50.0, 60.0, 60.0]));
    }

    #[test]
    fn three_trials_one_of_each_kind() {
        let mut seen = HashSet::new();
        for day in 0..60 {
            let t = trials("ana", 20_000 + day, 0, &Drill::ALL);
            assert_eq!(t.iter().map(|d| d.info().axis).collect::<Vec<_>>(), Axis::ALL);
            assert_eq!(t.iter().map(|d| d.info().activity.sport()).collect::<HashSet<_>>().len(), 3, "tres deportes distintos");
            assert_eq!(t, trials("ana", 20_000 + day, 0, &Drill::ALL), "el mismo día, los mismos");
            seen.extend(t);
        }
        assert!(seen.len() >= 12, "con los días salen casi todos: {}", seen.len());
        assert!((1..9).any(|r| trials("ana", 20_000, r, &Drill::ALL) != trials("ana", 20_000, 0, &Drill::ALL)));
        // Con pocos hechos, los que haya; sin ninguno, nada.
        assert_eq!(trials("ana", 1, 0, &[Drill::TennisReturn, Drill::Spares, Drill::PowerBowl]).len(), 3);
        assert!(trials("ana", 1, 0, &[]).is_empty());
    }

    /// Un test entero: cuenta una vez al día y repetirlo no cambia el perfil.
    #[test]
    fn only_the_first_of_the_day_is_written_down() {
        let mut me = Profile::default();
        let mut c = Checkup::default();
        let mut whole = |me: &mut Profile, day: i64| {
            c.begin(0, trials("ana", day, c.round, &Drill::ALL));
            while let Some(d) = c.next() {
                // Una marca de otro reto no cuela.
                let other = Drill::ALL.into_iter().find(|o| *o != d).unwrap();
                c.note(other, 1e4, "ana", me, 5, day);
                c.note(d, d.info().medals[1], "ana", me, 5, day);
            }
            assert!(!c.active());
            c.result.clone().unwrap()
        };
        let (id, fit, saved) = whole(&mut me, 100);
        assert_eq!((id.as_str(), saved, fit.index().round(), me.fitness.len()), ("ana", true, 60.0, 1));
        assert!(!whole(&mut me, 100).2 && me.fitness.len() == 1);
        assert!(whole(&mut me, 101).2);
        // El reloj del PC da un salto adelante y luego se corrige.
        assert!(whole(&mut me, 90_000).2 && whole(&mut me, 102).2 && !whole(&mut me, 101).2 && whole(&mut me, 7).2);
        assert_eq!(me.fitness.iter().map(|f| f.day).collect::<Vec<_>>(), [100, 101, 90_000, 102, 7]);
    }

    #[test]
    fn leaving_halfway_leaves_no_trace() {
        let mut me = Profile::default();
        let mut c = Checkup::default();
        c.begin(2, trials("ana", 9, 0, &Drill::ALL));
        c.note(c.next().unwrap(), 10.0, "ana", &mut me, 5, 9);
        assert!(c.active() && c.notes.len() == 1);
        c.quit();
        assert!(!c.active() && c.next().is_none() && me.fitness.is_empty() && c.seat == 2);
    }

    #[test]
    fn the_calendar_is_right() {
        assert_eq!([days(1970, 1, 1), days(2000, 2, 29), days(2026, 12, 29), days(2027, 1, 1)], [0, 11_016, 20_816, 20_819]);
        // Aquí y ahora: como mucho, un día de diferencia con la hora universal.
        assert!((today() - (crate::progress::now() / 86_400) as i64).abs() <= 1);
    }
}
