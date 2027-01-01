//! «¡Gana Ana!»: quién ha ganado, con su cara y bien grande, antes de la tabla. Sale solo al acabar
//! la partida; el deporte que celebra el final a su manera lo pide antes con `Court::hail`, y
//! entonces no se repite.

use bevy::prelude::*;

use super::fx::Shout;
use super::replay::Replay;
use super::{Match, Phase, Report, leaders};
use crate::audio::{Sfx, sfx_with};
use crate::booth::Photos;
use crate::geo::*;
use crate::state::*;
use crate::ui::anim::dismiss;
use crate::ui::canvas;
use crate::ui::nav::Spring;
use crate::ui::scenery::SceneRoot;
use crate::ui::widgets::*;

/// Lo que se queda en pantalla.
pub const STAY: f32 = 2.6;
/// Lo que espera a que se quite otro rótulo.
const WAIT: f32 = 1.2;
/// Caras que caben en un empate multitudinario.
const FACES: usize = 5;

/// Lo anunciado en esta partida.
#[derive(Clone, Debug, Default)]
pub struct Hail {
    /// Quiénes ganan, cuando ya se sabe.
    pub who: Option<Vec<usize>>,
    /// Segundos que lleva en pantalla; antes de salir, `None`.
    pub shown: Option<f32>,
    waited: f32,
}

impl Hail {
    /// Para aclamar a estos.
    pub fn of(who: Vec<usize>) -> Self {
        Self { who: Some(who), ..default() }
    }

    /// ¿Queda por ver? La tabla le espera.
    pub fn pending(&self) -> bool {
        self.who.as_ref().is_some_and(|w| !w.is_empty()) && self.shown.is_none_or(|t| t < STAY)
    }
}

#[derive(Component)]
pub struct Banner;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, show.after(super::MatchSet::Play).before(super::results::flow).run_if(in_state(Screen::Match)));
}

/// A quién se aclama: a nadie en un reto ni a quien juega sin rivales.
fn winners(reports: &[Report], drill: bool) -> Vec<usize> {
    if drill || reports.len() < 2 { vec![] } else { leaders(reports) }
}

/// «Ana», «Ana y Leo», «Ana, Leo y Mar».
fn names(v: &[&str]) -> String {
    match v {
        [] => String::new(),
        [one] => one.to_string(),
        [all @ .., last] => {
            // «y Inés» no: «e Inés».
            let l = last.to_lowercase();
            let and = if ["i", "í", "hi", "hí"].iter().any(|x| l.starts_with(x)) && !l.starts_with("hie") { "e" } else { "y" };
            format!("{} {and} {last}", all.join(", "))
        }
    }
}

/// Lo que se lee: en grande y, si no cabe todo, los nombres debajo.
fn words(who: &[usize], allies: bool, name: impl Fn(usize) -> String) -> (String, String) {
    let mut all: Vec<String> = who.iter().map(|i| name(*i)).collect();
    if all.len() > FACES {
        // Ocho nombres no se leen: los primeros, y cuántos más.
        let more = all.len() - 3;
        all.truncate(3);
        all.push(format!("{more} más"));
    }
    let all = names(&all.iter().map(String::as_str).collect::<Vec<_>>());
    match who.len() {
        1 => (format!("¡Gana {all}!"), String::new()),
        2 if allies => (format!("¡Ganan {all}!"), String::new()),
        _ if allies => ("¡Victoria!".into(), all),
        _ => ("¡Empate!".into(), all),
    }
}

fn show(mut commands: Commands, time: Res<Time>, mut game: ResMut<Match>, session: Res<Session>, replay: Res<Replay>, mut photos: Photos, shouts: Query<(), With<Shout>>, old: Query<Entity, With<Banner>>) {
    if game.phase == Phase::Results && game.hail.who.is_none() {
        let who = winners(&game.reports, game.drill.is_some());
        game.hail.who = Some(who);
    }
    if replay.active() || !game.hail.pending() {
        return;
    }
    let dt = time.delta_secs();
    if let Some(t) = &mut game.hail.shown {
        *t += dt;
        if *t >= STAY {
            old.iter().for_each(|e| dismiss(&mut commands, e, -1.0));
        }
        return;
    }
    game.hail.waited += dt;
    if !shouts.is_empty() && game.hail.waited < WAIT {
        return;
    }
    game.hail.shown = Some(0.0);
    let who = game.hail.who.clone().unwrap_or_default();
    let allies = who.len() > 1 && who.iter().all(|i| *i == who[0] || game.allies(who[0], *i));
    let (mut big, mut small) = words(&who, allies, |i| session.name(i).to_string());
    // En la ceremonia del torneo se gana la tarde entera.
    if game.tour.as_ref().is_some_and(|t| t.gala) {
        match who[..] {
            [one] => big = format!("¡{} gana la tarde!", session.name(one)),
            _ => small = format!("{small} ganan la tarde"),
        }
    }
    let faces: Vec<(Color, Handle<Image>)> = who.iter().take(FACES).map(|i| (PLAYER_COLORS[*i], photos.portrait(&session.players[*i].spec))).collect();
    let tint = if who.len() == 1 || allies { PLAYER_COLORS[who[0]] } else { hex(0x2f7fd0) };
    let e = canvas(&mut commands, 21, |p| draw(p, &big, &small, tint, faces));
    commands.entity(e).insert((Banner, SceneRoot, DespawnOnExit(Screen::Match)));
    sfx_with(&mut commands, Sfx::Gate, 1.2, 0.8);
}

fn draw(p: &mut Ui, big: &str, small: &str, c: Color, faces: Vec<(Color, Handle<Image>)>) {
    const TOP: f32 = 138.0;
    const TALL: f32 = 176.0;
    let n = faces.len() as f32;
    let s = match faces.len() { 1 => 196.0, 2 => 168.0, _ => 132.0 };
    let step = s * 0.66;
    let crowd = s + step * (n - 1.0);
    let room = 1180.0 - crowd;
    let (big, size) = fit(big, room, 118.0);
    let (small, little) = fit(small, room, 42.0);
    let wide = crowd + 34.0 + breadth(&big, size).max(if small.is_empty() { 0.0 } else { breadth(&small, little) }).min(room);
    // De lado a lado de la tele, para que se lea desde la otra punta del salón.
    p.spawn((
        Node { border: UiRect::vertical(px(6.0)), ..at(-20.0, TOP, CANVAS.x + 40.0, TALL) },
        vertical(lighten(c, 0.1), darken(c, 0.3)),
        BorderColor::all(Color::WHITE),
        soft_shadow(0.4),
        Spring::enter(0.0, vec2(-1300.0, 0.0)),
    ))
    .with_children(|p| reflect(p, BorderRadius::ZERO, percent(46.0), 0.26));
    let x = (CANVAS.x - wide) / 2.0;
    for (k, (c, face)) in faces.into_iter().enumerate() {
        p.spawn((at(x + step * k as f32, TOP + (TALL - s) / 2.0, s, s), Spring::pop(0.16 + 0.07 * k as f32))).with_children(|p| portrait(p, s, c, face));
    }
    let split = if small.is_empty() { TALL } else { 118.0 };
    let text = |r: [f32; 4]| Node { align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..at(r[0], r[1], r[2], r[3]) };
    let (left, w) = (x + crowd + 22.0, wide - crowd - 12.0);
    p.spawn((text([left, TOP, w, split]), Spring::pop(0.24))).with_children(|p| stroked(p, &big, Stroke { width: 4.0, outline: darken(c, 0.6), ..Stroke::light(size, darken(c, 0.65)) }));
    if !small.is_empty() {
        p.spawn((text([left, TOP + split - 8.0, w, TALL - split]), Spring::pop(0.34))).with_children(|p| stroked(p, &small, Stroke { width: 2.5, outline: darken(c, 0.6), ..Stroke::light(little, darken(c, 0.65)) }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sign_says_who_wins() {
        let name = |i: usize| ["Ana", "Leo", "Inés", "Hielo"][i].to_string();
        let say = |who: &[usize], allies| words(who, allies, name);
        assert_eq!(say(&[1], false).0, "¡Gana Leo!");
        assert_eq!(say(&[0, 2], true).0, "¡Ganan Ana e Inés!");
        assert_eq!(say(&[0, 1, 3], true), ("¡Victoria!".into(), "Ana, Leo y Hielo".into()));
        assert_eq!(say(&[0, 1], false), ("¡Empate!".into(), "Ana y Leo".into()));
        assert_eq!(say(&[0, 1, 3, 0, 1, 3, 0], false).1, "Ana, Leo, Hielo y 4 más");
    }

    #[test]
    fn nobody_is_hailed_without_rivals_or_in_a_drill() {
        let r = |place| Report { place, ..default() };
        assert_eq!(winners(&[r(2), r(1), r(3)], false), [1]);
        assert_eq!(winners(&[r(1), r(1), r(3)], false), [0, 1]);
        assert!(winners(&[r(1)], false).is_empty());
        assert!(winners(&[r(1), r(2)], true).is_empty());
    }
}
