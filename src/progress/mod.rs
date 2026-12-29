//! Progresión de cada perfil: habilidad por deporte, insignias, récords y totales.
//!
//! Un perfil es un avatar: su clave es `AvatarSpec::id`. Las fórmulas están en `skill.rs` y
//! `badges.rs`, sin nada de Bevy. Las CPU no guardan progreso.

pub mod badges;
pub mod skill;

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::catalog::{ActivityId, Sport};
use crate::play::Match;
use crate::state::{Lobby, Session};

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
}

impl Profile {
    pub fn skill(&self, s: Sport) -> f32 {
        self.skill.get(s.def().slug).and_then(|v| v.last()).copied().unwrap_or(0.0)
    }

    pub fn has(&self, id: ActivityId, badge: usize) -> bool {
        self.badges.contains(&badge_key(id, badge))
    }

    pub fn total(&self, id: ActivityId, stat: &str) -> f32 {
        self.totals.get(&format!("{}/{stat}", id.spec().slug)).copied().unwrap_or(0.0)
    }
}

pub fn badge_key(id: ActivityId, badge: usize) -> String {
    format!("{}/{badge}", id.spec().slug)
}

impl Progress {
    pub fn of(&self, id: &str) -> Option<&Profile> {
        self.profiles.get(id)
    }

    pub fn skill(&self, id: &str, s: Sport) -> f32 {
        self.of(id).map_or(0.0, |p| p.skill(s))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Best {
    pub name: String,
    pub value: f32,
}

/// Mejores marcas de la casa.
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Records {
    /// Por actividad (`Spec::slug`).
    pub marks: BTreeMap<String, Best>,
}

impl Records {
    pub fn best(&self, id: ActivityId) -> Option<&Best> {
        self.marks.get(id.spec().slug)
    }

    /// Apunta una marca si mejora la que había.
    pub fn mark(&mut self, id: ActivityId, name: &str, value: f32) -> bool {
        let spec = id.spec();
        let better = self.best(id).is_none_or(|b| if spec.mark.lower { value < b.value } else { value > b.value });
        if better && value.is_finite() {
            self.marks.insert(spec.slug.into(), Best { name: name.into(), value });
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
}

impl Gain {
    /// Para la tabla de la tele.
    pub fn short(&self) -> String {
        let d = (self.after - self.before).round() as i32;
        if d == 0 { String::new() } else { format!("{d:+}") }
    }

    /// Para el móvil.
    pub fn long(&self) -> Vec<String> {
        let mut v = vec![format!("{}: {} → {}", self.sport.def().title, self.before.round(), self.after.round())];
        if skill::rank(self.after) > skill::rank(self.before) {
            v.push(format!("¡Ahora eres {}!", skill::rank(self.after).label()));
        }
        if self.record {
            v.push("¡Nuevo récord de la casa!".into());
        }
        v.extend(self.badges.iter().map(|b| format!("Insignia: {}", self.activity.spec().badges[*b].title)));
        v
    }
}

/// Anota una partida acabada. Los entrenamientos no tocan la habilidad: dan medallas.
pub fn settle(game: &Match, session: &Session, lobby: &Lobby, progress: &mut Progress, records: &mut Records) -> Vec<Gain> {
    if game.drill.is_some() {
        return vec![];
    }
    let (id, spec) = (game.id, game.spec());
    let sport = id.sport();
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
        let after = if rivals.is_empty() { skill::solo(before, r.mark, spec.solo, spec.mark.lower) } else { skill::versus(before, &rivals) };
        let record = r.mark.is_some_and(|m| records.mark(id, &p.spec.name, m));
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
        for (k, v) in &r.stats {
            *me.totals.entry(format!("{}/{k}", spec.slug)).or_insert(0.0) += v;
        }
        let new: Vec<usize> = (0..spec.badges.len()).filter(|b| !me.has(id, *b) && badges::earned(&spec.badges[*b].test, spec, r, beat, |s| me.total(id, s))).collect();
        me.badges.extend(new.iter().map(|b| badge_key(id, *b)));
        gains.push(Gain { player: i, sport, before, after, badges: new, activity: id, record });
    }
    gains
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::avatar::AvatarSpec;
    use crate::play::{Report, rank};
    use crate::state::Player;

    fn table(cpu: usize) -> Session {
        let who = |id: &str, cpu| Player { spec: AvatarSpec { id: id.into(), name: id.into(), ..default() }, cpu };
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
        let g = settle(&play(&[150.0, 90.0]), &table(1), &Lobby::default(), &mut p, &mut r);
        assert_eq!((g.len(), p.profiles.len()), (1, 1));
        assert!(g[0].after > g[0].before && g[0].record);
        let me = p.of("ana").unwrap();
        assert_eq!((me.played, me.won), (1, 1));
        assert_eq!(me.skill(Sport::Bowling), g[0].after);
        assert_eq!(r.best(ActivityId::TenFrames).unwrap().value, 150.0);
        // Una marca peor no es récord.
        let g = settle(&play(&[100.0, 120.0]), &table(1), &Lobby::default(), &mut p, &mut r);
        assert!(!g[0].record);
        assert_eq!(p.of("ana").unwrap().won, 1);
    }

    #[test]
    fn totals_add_up_between_matches() {
        let (mut p, mut r) = (Progress::default(), Records::default());
        for _ in 0..3 {
            let mut m = play(&[80.0]);
            m.reports[0].stats.insert("strikes", 2.0);
            settle(&m, &table(0), &Lobby::default(), &mut p, &mut r);
        }
        assert_eq!(p.of("ana").unwrap().total(ActivityId::TenFrames, "strikes"), 6.0);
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
