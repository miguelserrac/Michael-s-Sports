//! Progresión de cada perfil: habilidad por deporte, insignias, récords y totales.
//!
//! Un perfil es un avatar: su clave es `AvatarSpec::id`. Las fórmulas están en `skill.rs` y
//! `badges.rs`, sin nada de Bevy. Las CPU no guardan progreso.

pub mod badges;
pub mod skill;

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::avatar::AvatarSpec;
use crate::catalog::{ActivityId, Sport};
use crate::play::Match;
use crate::state::{Lobby, Session};
use crate::training::Drill;

/// Puntos de evolución que se recuerdan por deporte.
const HISTORY: usize = 60;

#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub profiles: BTreeMap<String, Profile>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// Último nombre que llevaba.
    pub name: String,
    pub played: u32,
    pub won: u32,
    /// Por deporte (`SportDef::slug`): habilidad actual, de 0 a 2000, y las anteriores.
    pub skill: BTreeMap<String, Vec<f32>>,
    /// Insignias conseguidas: `actividad/índice`.
    pub badges: Vec<String>,
    /// Datos sumados entre partidas: `actividad/dato`.
    pub totals: BTreeMap<String, f32>,
    /// Medallas de entrenamiento, de 1 (bronce) a 4 (platino), por `Drill::slug`.
    pub medals: BTreeMap<String, u8>,
    /// Puntos de interés de la isla ya descubiertos.
    pub sights: Vec<u16>,
    /// Mejor marca propia y cuándo se hizo (segundos Unix), por `Spec::slug` o `Drill::slug`.
    pub bests: BTreeMap<String, (f32, u64)>,
    /// Tests de forma hechos, del más antiguo al último.
    pub fitness: Vec<Fit>,
    /// Tutoriales ya vistos, por `Spec::slug` o `Drill::slug`.
    pub lessons: Vec<String>,
}

/// Resultado de un test de forma: tres notas de 0 a 100.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fit {
    /// Segundos Unix.
    pub when: u64,
    /// Días desde 1970 en la hora de casa: el test cuenta una vez por día.
    pub day: i64,
    pub balance: f32,
    pub speed: f32,
    pub stamina: f32,
}

impl Fit {
    pub fn notes(&self) -> [f32; 3] {
        [self.balance, self.speed, self.stamina]
    }

    /// De 0 a 100.
    pub fn index(&self) -> f32 {
        crate::training::checkup::index(self.notes())
    }

    pub fn day(&self) -> i64 {
        if self.day == 0 { (self.when / 86_400) as i64 } else { self.day }
    }
}

impl Profile {
    pub fn skill(&self, s: Sport) -> f32 {
        self.skill.get(s.def().slug).and_then(|v| v.last()).copied().unwrap_or(0.0)
    }

    pub fn has(&self, id: ActivityId, badge: usize) -> bool {
        self.badges.contains(&badge_key(id, badge))
    }

    /// Mejor marca propia en una actividad, y cuándo.
    pub fn best(&self, id: ActivityId) -> Option<(f32, u64)> {
        self.bests.get(id.spec().slug).copied()
    }

    /// Evolución en un deporte, de la más antigua a la actual.
    pub fn line(&self, s: Sport) -> &[f32] {
        self.skill.get(s.def().slug).map_or(&[], Vec::as_slice)
    }

    /// Apunta una marca propia si mejora la que había.
    fn mark(&mut self, slug: &str, value: f32, lower: bool, when: u64) {
        let better = self.bests.get(slug).is_none_or(|b| if lower { value < b.0 } else { value > b.0 });
        if better && value.is_finite() {
            self.bests.insert(slug.into(), (value, when));
        }
    }

    pub fn total(&self, id: ActivityId, stat: &str) -> f32 {
        self.totals.get(&format!("{}/{stat}", id.spec().slug)).copied().unwrap_or(0.0)
    }
}

pub fn badge_key(id: ActivityId, badge: usize) -> String {
    format!("{}/{badge}", id.spec().slug)
}

/// Segundos Unix de ahora mismo.
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// «3 ene 2027». Vacío si no se sabe: los récords de versiones anteriores no llevaban fecha.
pub fn date(when: u64) -> String {
    if when == 0 {
        return String::new();
    }
    // Calendario civil a partir de los días desde 1970, con años que empiezan en marzo.
    let z = (when / 86_400) as i64 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, (mp + 2) % 12);
    let year = yoe + era * 400 + i64::from(month < 2);
    let name = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"][month as usize];
    format!("{day} {name} {year}")
}

impl Progress {
    /// Pone en su sitio lo que venga raro de un archivo tocado a mano.
    pub fn sanitize(&mut self) {
        for p in self.profiles.values_mut() {
            for line in p.skill.values_mut() {
                line.retain(|v| v.is_finite());
                line.iter_mut().for_each(|v| *v = v.clamp(0.0, skill::LEGEND));
                line.drain(..line.len().saturating_sub(HISTORY));
            }
            p.totals.retain(|_, v| v.is_finite());
            p.bests.retain(|_, v| v.0.is_finite());
            p.fitness.retain(|f| f.notes().iter().all(|v| v.is_finite()));
            p.fitness.iter_mut().for_each(|f| [&mut f.balance, &mut f.speed, &mut f.stamina].into_iter().for_each(|v| *v = v.clamp(0.0, 100.0)));
            p.medals.values_mut().for_each(|m| *m = (*m).min(4));
            let mut seen = std::collections::HashSet::new();
            p.badges.retain(|b| seen.insert(b.clone()));
            seen.clear();
            p.lessons.retain(|l| seen.insert(l.clone()));
        }
    }

    /// ¿Ha visto ya este avatar este tutorial?
    pub fn knows(&self, id: &str, lesson: &str) -> bool {
        self.of(id).is_some_and(|p| p.lessons.iter().any(|l| l == lesson))
    }

    /// Apunta que lo ha visto.
    pub fn learn(&mut self, who: &AvatarSpec, lesson: &str) {
        if !self.knows(&who.id, lesson) {
            let me = self.profiles.entry(who.id.clone()).or_default();
            me.name = who.name.clone();
            me.lessons.push(lesson.into());
        }
    }

    pub fn of(&self, id: &str) -> Option<&Profile> {
        self.profiles.get(id)
    }

    pub fn skill(&self, id: &str, s: Sport) -> f32 {
        self.of(id).map_or(0.0, |p| p.skill(s))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Best {
    pub name: String,
    pub value: f32,
    /// Cuándo se hizo, en segundos Unix; 0 si no se sabe.
    pub when: u64,
    /// Avatar de quien lo hizo, para enseñar su cara.
    pub avatar: String,
}

/// Mejores marcas de la casa.
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Records {
    /// Por actividad (`Spec::slug`).
    pub marks: BTreeMap<String, Best>,
}

impl Records {
    /// Quita las marcas imposibles de un archivo tocado a mano: nadie podría superarlas.
    pub fn sanitize(&mut self) {
        self.marks.retain(|_, b| b.value.is_finite());
    }

    pub fn best(&self, id: ActivityId) -> Option<&Best> {
        self.marks.get(id.spec().slug)
    }

    /// Apunta una marca si mejora la que había.
    #[cfg(test)]
    pub fn mark(&mut self, id: ActivityId, name: &str, value: f32) -> bool {
        self.mark_by(id, name, "", value)
    }

    fn mark_by(&mut self, id: ActivityId, name: &str, avatar: &str, value: f32) -> bool {
        let spec = id.spec();
        let better = self.best(id).is_none_or(|b| if spec.mark.lower { value < b.value } else { value > b.value });
        if better && value.is_finite() {
            self.marks.insert(spec.slug.into(), Best { name: name.into(), value, when: now(), avatar: avatar.into() });
        }
        better && value.is_finite()
    }
}

/// Lo que se ha llevado un jugador de una partida.
#[derive(Clone, Debug, PartialEq)]
pub struct Gain {
    pub player: usize,
    pub sport: Sport,
    /// Habilidad antes y después.
    pub before: f32,
    pub after: f32,
    /// Índices de insignias nuevas.
    pub badges: Vec<usize>,
    pub activity: ActivityId,
    pub record: bool,
    /// Marca propia mejorada, aunque no sea récord de la casa.
    pub personal: bool,
    /// Reto de entrenamiento, con su medalla (0 ninguna, 4 platino) y si es mejor que la que tenía.
    pub drill: Option<(Drill, u8, bool)>,
    /// Acaba de ganarse que el campeón lo rete, y dónde se le puede aceptar. Si con la gente que hay
    /// no cabe en ninguna actividad, no se anuncia.
    pub dare: Option<ActivityId>,
}

/// Nombre de cada medalla de entrenamiento.
pub const MEDALS: [&str; 5] = ["sin medalla", "bronce", "plata", "oro", "platino"];

impl Gain {
    /// Rango nuevo, si ha subido.
    pub fn promotion(&self) -> Option<skill::Rank> {
        (skill::rank(self.after) > skill::rank(self.before)).then(|| skill::rank(self.after))
    }

    /// Para la tabla de la tele.
    pub fn short(&self) -> String {
        let d = (self.after - self.before).round() as i32;
        if d == 0 { String::new() } else { format!("{d:+}") }
    }

    /// Para el móvil.
    pub fn long(&self) -> Vec<String> {
        if let Some((_, medal, better)) = self.drill {
            let mut v = vec![match medal {
                0 => "Esta vez sin medalla. ¡Otra!".into(),
                m => format!("Medalla de {}{}", MEDALS[m as usize], if better { ". ¡Nueva!" } else { "" }),
            }];
            if self.personal {
                v.push("¡Tu mejor marca!".into());
            }
            return v;
        }
        let (a, b) = (self.before.round(), self.after.round());
        let mut v = vec![if a == b { format!("{}: sigues en {b}", self.sport.def().title) } else { format!("{}: de {a} a {b}", self.sport.def().title) }];
        if let Some(r) = self.promotion() {
            v.push(format!("¡Ahora eres {}!", r.label()));
        }
        if self.dare.is_some() {
            v.push(format!("¡{} te reta!", self.sport.def().champion.name));
        }
        if self.record {
            v.push("¡Nuevo récord de la casa!".into());
        } else if self.personal {
            v.push("¡Tu mejor marca!".into());
        }
        v.extend(self.badges.iter().map(|b| format!("Insignia: {}", self.activity.spec().badges[*b].title)));
        v
    }
}

/// Anota una partida acabada. Los entrenamientos no tocan la habilidad: dan medallas. `room`: las
/// personas que hay en la sala, también las que solo miraban.
pub fn settle(game: &Match, session: &Session, lobby: &Lobby, room: usize, progress: &mut Progress, records: &mut Records) -> Vec<Gain> {
    let (id, spec) = (game.id, game.spec());
    let sport = id.sport();
    let when = now();
    if let Some(d) = game.drill {
        return game
            .reports
            .iter()
            .zip(&session.players)
            .enumerate()
            // Ni la CPU ni quien solo miraba, que no tiene marca.
            .filter(|(_, (r, p))| !p.cpu && r.mark.is_some())
            .map(|(player, (r, p))| {
                let me = progress.profiles.entry(p.spec.id.clone()).or_default();
                me.name = p.spec.name.clone();
                let (medal, slug) = (r.mark.map_or(0, |m| d.medal(m)), d.info().slug);
                let old = me.medals.get(slug).copied().unwrap_or(0);
                if medal > old {
                    me.medals.insert(slug.into(), medal);
                }
                let before = me.bests.get(slug).copied();
                if let Some(m) = r.mark {
                    me.mark(slug, m, false, when);
                }
                let skill = me.skill(sport);
                Gain { player, sport, before: skill, after: skill, badges: vec![], activity: id, record: false, personal: me.bests.get(slug).copied() != before, drill: Some((d, medal, medal > old)), dare: None }
            })
            .collect();
    }
    let ratings: Vec<f32> = (0..session.len())
        .map(|i| match &session.players[i] {
            _ if game.champion == Some(i) => skill::CHAMPION,
            p if p.cpu => lobby.difficulty.pick(300.0, 800.0, 1300.0),
            p => progress.skill(&p.spec.id, sport),
        })
        .collect();
    let mut gains = vec![];
    for (i, r) in game.reports.iter().enumerate() {
        let p = &session.players[i];
        if p.cpu {
            continue;
        }
        let before = ratings[i];
        let rivals: Vec<(f32, f32)> = game
            .reports
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i && !game.allies(i, *j))
            .map(|(j, o)| (ratings[j], if r.place < o.place { 1.0 } else if r.place == o.place { 0.5 } else { 0.0 }))
            .collect();
        let after = if rivals.is_empty() { skill::solo(before, r.mark.map(|m| m / game.part.unwrap_or(1.0)), spec.solo, spec.mark.lower) } else { skill::versus(before, &rivals) };
        // Con una partida corta no se bate ninguna marca.
        let mark = r.mark.filter(|_| game.part.is_none());
        // Con ayuda, la marca es propia, pero no de la casa.
        let record = mark.filter(|_| !p.aid).is_some_and(|m| records.mark_by(id, &p.spec.name, &p.spec.id, m));
        let beat = game.champion.is_some_and(|c| game.reports.get(c).is_some_and(|o| r.place < o.place));
        let me = progress.profiles.entry(p.spec.id.clone()).or_default();
        me.name = p.spec.name.clone();
        me.played += 1;
        me.won += u32::from(r.place == 1 && !rivals.is_empty());
        let line = me.skill.entry(sport.def().slug.into()).or_default();
        line.push(after);
        if line.len() > HISTORY {
            line.remove(0);
        }
        let dare = (before < skill::RIVAL && after >= skill::RIVAL).then(|| sport.arena(id, i, room)).flatten();
        let old = me.best(id);
        if let Some(m) = mark {
            me.mark(spec.slug, m, spec.mark.lower, when);
        }
        // La primera marca no es ninguna hazaña.
        let personal = old.is_some() && me.best(id) != old;
        for (k, v) in r.stats.iter().filter(|s| s.1.is_finite()) {
            *me.totals.entry(format!("{}/{k}", spec.slug)).or_insert(0.0) += v;
        }
        let new: Vec<usize> = (0..spec.badges.len()).filter(|b| !me.has(id, *b) && badges::earned(&spec.badges[*b].test, spec, mark, r, beat, |s| me.total(id, s))).collect();
        me.badges.extend(new.iter().map(|b| badge_key(id, *b)));
        gains.push(Gain { player: i, sport, before, after, badges: new, activity: id, record, personal, drill: None, dare });
    }
    gains
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::{Report, rank};
    use crate::state::Player;

    fn table(cpu: usize) -> Session {
        let who = |id: &str, cpu| Player { spec: AvatarSpec { id: id.into(), name: id.into(), ..default() }, cpu, aid: false };
        Session { players: std::iter::once(who("ana", false)).chain((0..cpu).map(|k| who(&format!("cpu{k}"), true))).collect() }
    }

    fn play(marks: &[f32]) -> Match {
        let mut m = Match::new(ActivityId::TenFrames, 0);
        let marks: Vec<_> = marks.iter().map(|v| Some(*v)).collect();
        m.finish(rank(&marks, false, |_| String::new()));
        m
    }

    #[test]
    fn a_match_is_written_down_for_people_only() {
        let (mut p, mut r) = (Progress::default(), Records::default());
        let g = settle(&play(&[150.0, 90.0]), &table(1), &Lobby::default(), 1, &mut p, &mut r);
        assert_eq!((g.len(), p.profiles.len()), (1, 1));
        assert!(g[0].after > g[0].before && g[0].record);
        let me = p.of("ana").unwrap();
        assert_eq!((me.played, me.won), (1, 1));
        assert_eq!(me.skill(Sport::Bowling), g[0].after);
        assert_eq!(r.best(ActivityId::TenFrames).unwrap().value, 150.0);
        // Una marca peor no es récord.
        let g = settle(&play(&[100.0, 120.0]), &table(1), &Lobby::default(), 1, &mut p, &mut r);
        assert!(!g[0].record);
        assert_eq!(p.of("ana").unwrap().won, 1);
    }

    /// A tres entradas no se baten récords de diez, pero la habilidad cuenta a proporción.
    #[test]
    fn a_short_game_breaks_no_records() {
        let (mut p, mut r) = (Progress::default(), Records::default());
        let mut m = play(&[60.0]);
        m.part = Some(0.3);
        let g = settle(&m, &table(0), &Lobby::default(), 1, &mut p, &mut r);
        assert!(!g[0].record && !g[0].personal && r.marks.is_empty() && p.of("ana").unwrap().bests.is_empty());
        // 60 en tres entradas vale lo que 200 en diez.
        let (mut q, mut s) = (Progress::default(), Records::default());
        let whole = settle(&play(&[200.0]), &table(0), &Lobby::default(), 1, &mut q, &mut s);
        assert!((whole[0].after - g[0].after).abs() < 0.5);
        assert!(whole[0].badges.contains(&0) && !g[0].badges.contains(&0));
    }

    #[test]
    fn totals_add_up_between_matches() {
        let (mut p, mut r) = (Progress::default(), Records::default());
        for _ in 0..3 {
            let mut m = play(&[80.0]);
            m.reports[0].stats.insert("strikes", 2.0);
            settle(&m, &table(0), &Lobby::default(), 1, &mut p, &mut r);
        }
        assert_eq!(p.of("ana").unwrap().total(ActivityId::TenFrames, "strikes"), 6.0);
    }

    /// Los retos dan medalla y marca propia, y no tocan la habilidad ni los récords de la casa.
    #[test]
    fn drills_give_medals_and_nothing_else() {
        let (mut p, mut r) = (Progress::default(), Records::default());
        let mut go = |mark: f32| {
            let mut m = play(&[mark]);
            m.drill = Some(Drill::Spares);
            settle(&m, &table(0), &Lobby::default(), 1, &mut p, &mut r)[0].clone()
        };
        let [bronze, silver, ..] = Drill::Spares.info().medals;
        assert_eq!(go(silver).drill, Some((Drill::Spares, 2, true)));
        let worse = go(bronze);
        assert_eq!((worse.drill, worse.personal), (Some((Drill::Spares, 1, false)), false));
        assert!(go(silver + 1.0).personal);
        let me = p.of("ana").unwrap();
        assert_eq!((me.medals[Drill::Spares.info().slug], me.bests[Drill::Spares.info().slug].0, me.played), (2, silver + 1.0, 0));
        assert!(me.skill.is_empty() && r.marks.is_empty());
    }

    #[test]
    fn personal_bests_are_kept_with_their_date() {
        let (mut p, mut r) = (Progress::default(), Records::default());
        let mut go = |mark: f32| settle(&play(&[mark]), &table(0), &Lobby::default(), 1, &mut p, &mut r)[0].personal;
        assert_eq!([go(80.0), go(70.0), go(95.0)], [false, false, true]);
        let (v, when) = p.of("ana").unwrap().best(ActivityId::TenFrames).unwrap();
        assert!(v == 95.0 && when > 1_700_000_000);
        assert_eq!(r.best(ActivityId::TenFrames).unwrap().avatar, "ana");
    }

    #[test]
    fn dates_read_like_a_calendar() {
        assert_eq!([0, 86_400 * 59, 951_782_400, 1_798_502_400, 1_798_761_600].map(date), ["", "1 mar 1970", "29 feb 2000", "29 dic 2026", "1 ene 2027"]);
    }

    #[test]
    fn strange_profiles_are_put_in_order() {
        let mut p = Progress::default();
        let me = p.profiles.entry("ana".into()).or_default();
        me.skill.insert("bolos".into(), vec![5_000.0; 200]);
        me.badges = vec!["a/1".into(), "a/1".into()];
        me.lessons = vec!["golf".into(), "golf".into()];
        me.medals.insert("x".into(), 9);
        p.sanitize();
        let me = p.of("ana").unwrap();
        assert_eq!((me.skill["bolos"].len(), me.skill["bolos"][0], me.badges.len(), me.medals["x"], me.lessons.len()), (HISTORY, 2000.0, 1, 4, 1));
    }

    #[test]
    fn unfinished_marks_never_become_records() {
        let mut r = Records::default();
        assert!(!r.mark(ActivityId::TenFrames, "Ana", f32::NAN));
        assert!(!r.mark(ActivityId::TenFrames, "Ana", f32::INFINITY));
        assert!(r.marks.is_empty());
        let _ = Report::default();
    }
}
