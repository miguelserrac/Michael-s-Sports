//! Resultados: podio y tabla, y después, de dos en dos, lo que ha ganado cada persona: su línea
//! sube o baja, caen las insignias y se celebran los récords y los ascensos.

use bevy::prelude::*;

use super::hail::Banner;
use super::{Match, Phase, decimal, ranking};
use crate::audio::{Sfx, sfx};
use crate::booth::Photos;
use crate::geo::*;
use crate::kit::Kit;
use crate::network::{Button, PhoneView};
use crate::podium;
use crate::progress::skill::rank;
use crate::progress::{Gain, MEDALS, Progress, Records, settle};
use crate::state::*;
use crate::tour::{Row, Tour};
use crate::training::Drill;
use crate::training::checkup::{self, Checkup};
use crate::ui::anim::{Chime, Clock, Leaving, dismiss, entrance};
use crate::ui::icons::Icon;
use crate::ui::nav::Spring;
use crate::ui::people::{METALS, badge_color, capital, chart, counter, rank_color, rank_name};
use crate::ui::scenery::{CameraRig, SceneRoot};
use crate::ui::screens::pager;
use crate::ui::widgets::*;
use crate::ui::{UiAction, UiPrefs, canvas};

/// Lo que se deja ver el final de la jugada antes de la tabla.
const HOLD: f32 = 1.2;
/// Lo que se quedan la tabla y cada página antes de pasar solas a la siguiente.
const TABLE: f32 = 5.0;
const PAGE: f32 = 7.0;
/// Lo que tarda en moverse la línea, y lo que dura: `Clock` de `chart`.
const WAIT: f32 = 0.7;
const LINE: f32 = 1.4;
/// Donde empieza lo de la derecha: por encima están los botones de la esquina.
const TOP: f32 = 70.0;

/// Página que se ve y desde cuándo.
#[derive(Component)]
pub struct Board {
    page: usize,
    t: f32,
    /// Queda por estallar el confeti de un ascenso.
    party: bool,
}

/// Los botones, que no cambian de una página a otra.
#[derive(Component)]
pub struct Foot {
    gala: bool,
}

pub fn plugin(_app: &mut App) {}

/// La tabla y, en las partidas de verdad, dos personas por página.
pub fn pages(game: &Match) -> usize {
    match &game.tour {
        _ if game.drill.is_some() => 1,
        Some(t) if t.gala => 1,
        t => 1 + usize::from(t.is_some()) + game.gains.len().div_ceil(2),
    }
}

/// Quiénes salen en una página, del mejor puesto al peor.
fn cast(game: &Match, page: usize) -> Vec<&Gain> {
    // Antes van la tabla y, en un torneo, la clasificación.
    let first = 1 + usize::from(game.tour.is_some());
    if page < first || game.drill.is_some() {
        return vec![];
    }
    let mut v: Vec<&Gain> = game.gains.iter().collect();
    v.sort_by_key(|g| (game.reports.get(g.player).map_or(9, |r| r.place), g.player));
    v.into_iter().skip((page - first) * 2).take(2).collect()
}

pub fn flow(
    mut kit: Kit,
    mut game: ResMut<Match>,
    (session, seats, lobby): (Res<Session>, Res<Seats>, Res<Lobby>),
    (mut progress, mut checkup, mut tour): (ResMut<Progress>, ResMut<Checkup>, ResMut<Tour>),
    mut records: ResMut<Records>,
    mut rig: ResMut<CameraRig>,
    mut prefs: ResMut<UiPrefs>,
    mut photos: Photos,
    time: Res<Time>,
    scene: Query<Entity, (With<SceneRoot>, Without<Banner>)>,
    mut old: Query<(Entity, &mut Board), Without<Leaving>>,
    foot: Query<&Foot>,
) {
    if game.phase != Phase::Results {
        return;
    }
    if !game.settled {
        game.settled = true;
        // A quien se ha ido, y lo ha acabado la CPU, ni se le suma ni se le resta.
        let mut stayed = session.clone();
        (0..session.len()).for_each(|i| stayed.players[i].cpu |= session.automatic(&seats, i));
        game.gains = settle(&game, &stayed, &lobby, seats.humans(), &mut progress, &mut records);
        game.then = trial(&game, &session, &mut checkup, &mut progress);
        if tour.on {
            tour.note(&game.reports);
            game.tour = Some(tour.stage());
            // A media tarde no se aceptan retos: el botón llevaría a otra partida.
            game.gains.iter_mut().for_each(|g| g.dare = None);
        }
        prefs.page = 0;
        sfx(&mut kit.commands, Sfx::Fanfare);
    }
    let gala = game.tour.as_ref().is_some_and(|t| t.gala);
    if game.t < HOLD || game.hail.pending() && !gala {
        return;
    }
    // Empieza la ceremonia: se recoge el podio de la última prueba.
    if foot.iter().any(|f| f.gala != gala) {
        scene.iter().for_each(|e| kit.commands.entity(e).despawn());
        return;
    }
    if foot.is_empty() {
        // En un reto suben al podio quienes lo han hecho.
        let mut order: Vec<usize> = ranking(&game.reports).into_iter().filter(|i| game.drill.is_none() || game.reports[*i].mark.is_some()).collect();
        scene.iter().for_each(|e| kit.commands.entity(e).despawn());
        let root = super::fx::scene_root(&mut kit);
        // Los premios se dan en la bahía; la revancha y los menús ya colocan la isla en su sitio.
        kit.commands.queue(|world: &mut World| crate::island::settle_at(world, crate::island::gala()));
        let mut winners = game.reports.iter().filter(|r| r.place == 1).count();
        if let Some(t) = game.tour.as_ref().filter(|t| t.gala) {
            (order, winners) = (t.rows.iter().map(|r| r.who).filter(|i| *i < session.len()).collect(), t.leaders().len());
            sfx(&mut kit.commands, Sfx::Fanfare);
            for x in [-3.0, 0.0, 3.0] {
                podium::confetti(&mut kit, Vec3::new(x, 1.0, 1.0), 60, true);
            }
        }
        podium::spawn(&mut kit, root, &session, &order, winners, &mut rig);
        let e = canvas(&mut kit.commands, 12, |p| {
            if let Some(text) = game.then {
                btn(text, CORAL, UiAction::Checkup, at(700.0, 632.0, 340.0, 72.0)).size(28.0).round().spawn(p);
                btn("Dejarlo", SKY, UiAction::ExitToMenu, at(1054.0, 632.0, 186.0, 72.0)).size(25.0).round().spawn(p);
                return;
            }
            if let Some(t) = &game.tour {
                let (text, size) = fit(&t.button(), 370.0, 28.0);
                btn(text, CORAL, UiAction::TourGo, at(620.0, 632.0, 420.0, 72.0)).size(size).round().spawn(p);
                btn(if gala { "Menú" } else { "Dejarlo" }, SKY, UiAction::ExitToMenu, at(1054.0, 632.0, 186.0, 72.0)).size(25.0).round().spawn(p);
                return;
            }
            let setup = if game.drill.is_some() { ("Otro reto", Screen::Training) } else { ("Cambiar ajustes", Screen::Setup) };
            btn("Revancha", CORAL, UiAction::Again, at(630.0, 632.0, 214.0, 72.0)).size(29.0).round().spawn(p);
            btn(setup.0, TEAL, UiAction::Goto(setup.1), at(856.0, 632.0, 226.0, 72.0)).size(23.0).round().spawn(p);
            btn("Menú", SKY, UiAction::ExitToMenu, at(1094.0, 632.0, 146.0, 72.0)).size(26.0).round().spawn(p);
        });
        kit.commands.entity(e).insert((Foot { gala }, SceneRoot, DespawnOnExit(Screen::Match)));
    }
    // En la ceremonia, primero el rótulo y luego los puntos.
    if game.hail.pending() {
        return;
    }
    let n = pages(&game);
    let mut from = None;
    if let Ok((e, mut b)) = old.single_mut() {
        b.t += time.delta_secs();
        if b.party && b.t > WAIT + LINE {
            b.party = false;
            for x in [-3.0, 0.0, 3.0] {
                podium::confetti(&mut kit, Vec3::new(x, 1.0, 1.0), 40, false);
            }
        }
        // Avanza sola hasta la última; quien va a mano manda.
        if b.page == prefs.page && b.page + 1 < n && b.t > if b.page == 0 { TABLE } else { PAGE } {
            prefs.page += 1;
        }
        if b.page == prefs.page {
            return;
        }
        from = Some(b.page);
        dismiss(&mut kit.commands, e, if prefs.page > b.page { -1.0 } else { 1.0 });
    }
    let page = prefs.page.min(n - 1);
    let people = cast(&game, page);
    let e = canvas(&mut kit.commands, 12, |p| {
        match game.drill {
            Some(d) if game.gains.len() > 1 => relay(p, d, &game, &session, &mut photos),
            Some(_) => drill(p, &game, &progress, &session, &mut photos),
            None if page == 0 && !gala => table(p, &game, &session, &mut photos),
            None if game.tour.is_some() && people.is_empty() => standings(p, &game, &session, &mut photos),
            None => {
                let mut left = 630.0 - people.iter().map(|g| fuss(g)).sum::<f32>();
                for (k, g) in people.iter().enumerate() {
                    let y = if people.len() == 1 { 166.0 } else { TOP + 275.0 * k as f32 };
                    climb(p, y, g, &game, &session, &progress, &mut photos);
                    party(p, g, &mut left, &session, &mut photos);
                }
            }
        }
        if n > 1 {
            pager(p, 40.0, 639.0, page, n);
        }
    });
    let party = people.iter().any(|g| g.promotion().is_some());
    kit.commands.entity(e).insert((Board { page, t: 0.0, party }, SceneRoot, DespawnOnExit(Screen::Match)));
    entrance(&mut kit.commands, e, if from.is_some_and(|f| f > page) { -1.0 } else { 1.0 });
}

/// Sonido que espera su momento.
fn chime(p: &mut Ui, wait: f32, s: Sfx) {
    p.spawn((Node { display: Display::None, ..default() }, Clock::new(wait, 0.1), Chime(s)));
}

fn table(p: &mut Ui, game: &Match, session: &Session, photos: &mut Photos) {
    let order = ranking(&game.reports);
    let n = order.len();
    // Con muchos, una sola línea por persona.
    let slim = n > 6;
    let h = if slim { 50.0 } else if n > 5 { 68.0 } else { 78.0 };
    let total = 94.0 + n as f32 * (h + 6.0);
    window(p, 700.0, ((620.0 - total) / 2.0).max(TOP), 548.0, total, |p| {
        topbar(p, photos, 548.0, Icon::Sport(game.id.sport()), game.spec().title);
        for (k, &i) in order.iter().enumerate() {
            let (r, c) = (&game.reports[i], PLAYER_COLORS[i]);
            let face = photos.portrait(&session.players[i].spec);
            let first = r.place == 1;
            p.spawn((
                Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(18.0)), ..at(12.0, 82.0 + k as f32 * (h + 6.0), 518.0, h) },
                if first { vertical(hex(0xfff6d2), hex(0xffd873)) } else { vertical(Color::WHITE, mix(c, Color::WHITE, 0.84)) },
                BorderColor::all(Color::WHITE),
                bevel(first),
                raised(if first { GOLD } else { c }, 0.55),
                Spring::pop(0.15 * (n - k) as f32),
            ))
            .with_children(|p| {
                let tall = h - 2.0 * BEVEL;
                line(p, [2.0, 0.0, 56.0, tall], &format!("{}.º", r.place), h * 0.44, if first { hex(0x8f5600) } else { hex(0x56607c) }, JustifyContent::Center);
                p.spawn(at(60.0, 4.0, tall - 8.0, tall - 8.0)).with_children(|p| {
                    portrait(p, tall - 8.0, c, face);
                    if session.aided(i) { help_mark(p, tall - 8.0) }
                });
                let gain = game.gains.iter().find(|g| g.player == i).map(|g| g.short()).unwrap_or_default();
                let (x, w) = (64.0 + tall, 518.0 - tall - 82.0 - if gain.is_empty() { 0.0 } else { 84.0 });
                if slim {
                    line(p, [x, 0.0, w * 0.55, tall], session.name(i), 23.0, darken(c, 0.35), JustifyContent::Start);
                    line(p, [x + w * 0.56, 0.0, w * 0.42, tall], &r.detail, 20.0, INK, JustifyContent::End);
                } else {
                    line(p, [x, 1.0, w, tall / 2.0], session.name(i), 24.0, darken(c, 0.35), JustifyContent::Start);
                    line(p, [x, tall / 2.0 - 1.0, w, tall / 2.0 - 1.0], &r.detail, 20.0, INK, JustifyContent::Start);
                }
                if !gain.is_empty() {
                    let up = !gain.starts_with(['-', '−']);
                    p.spawn(Node { align_items: AlignItems::Center, justify_content: JustifyContent::End, ..at(418.0, 0.0, 84.0, tall) }).with_children(|p| chip(p, gain, 21.0, if up { hex(0x0f8a62) } else { hex(0x6a7590) }, Color::WHITE));
                }
            });
        }
    });
}

/// La clasificación del torneo: lo que suma cada uno y lo que ha ganado en esta prueba.
fn standings(p: &mut Ui, game: &Match, session: &Session, photos: &mut Photos) {
    let Some(t) = &game.tour else { return };
    let rows: Vec<&Row> = t.rows.iter().filter(|r| r.who < session.len()).collect();
    let n = rows.len();
    let h = if n > 6 { 50.0 } else if n > 5 { 68.0 } else { 78.0 };
    let total = 94.0 + n as f32 * (h + 6.0);
    window(p, 700.0, ((620.0 - total) / 2.0).max(TOP), 548.0, total, |p| {
        let title = if t.gala { "Clasificación final".to_string() } else { format!("Tras la prueba {} de {}", t.step.0, t.step.1) };
        topbar(p, photos, 548.0, Icon::Trophy, &title);
        for (k, r) in rows.into_iter().enumerate() {
            let (c, first) = (PLAYER_COLORS[r.who], r.place == 1);
            let face = photos.portrait(&session.players[r.who].spec);
            p.spawn((
                Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(18.0)), ..at(12.0, 82.0 + k as f32 * (h + 6.0), 518.0, h) },
                if first { vertical(hex(0xfff6d2), hex(0xffd873)) } else { vertical(Color::WHITE, mix(c, Color::WHITE, 0.84)) },
                BorderColor::all(Color::WHITE),
                bevel(first),
                raised(if first { GOLD } else { c }, 0.55),
                Spring::pop(0.15 * (n - k) as f32),
            ))
            .with_children(|p| {
                let tall = h - 2.0 * BEVEL;
                line(p, [2.0, 0.0, 56.0, tall], &format!("{}.º", r.place), h * 0.44, if first { hex(0x8f5600) } else { hex(0x56607c) }, JustifyContent::Center);
                p.spawn(at(60.0, 4.0, tall - 8.0, tall - 8.0)).with_children(|p| portrait(p, tall - 8.0, c, face));
                line(p, [64.0 + tall, 0.0, 208.0, tall], session.name(r.who), 24.0, darken(c, 0.35), JustifyContent::Start);
                if t.gala {
                    let won = match r.wins { 0 => String::new(), 1 => "1 ganada".into(), w => format!("{w} ganadas") };
                    line(p, [266.0 + tall, 0.0, 140.0 - (tall - 44.0).max(0.0), tall], &won, 20.0, hex(0x4a5878), JustifyContent::End);
                } else {
                    p.spawn(Node { align_items: AlignItems::Center, justify_content: JustifyContent::End, ..at(330.0, 0.0, 84.0, tall) }).with_children(|p| chip(p, format!("+{}", r.earned), 21.0, hex(0x0f8a62), Color::WHITE));
                }
                // Los puntos suben desde los de antes, a la vista de todos.
                counter(p, [424.0, 0.0, 82.0, tall], if t.gala { 0.0 } else { (r.points - r.earned) as f32 }, r.points as f32, WAIT, h * 0.5, INK);
            });
        }
    });
}

/// Lo que cae en la tarjeta de alguien: icono, color, rótulo y sonido.
fn prizes(g: &Gain) -> Vec<(Icon, Color, String, Sfx)> {
    let mut v = vec![];
    if g.record {
        v.push((Icon::Trophy, GOLD, "¡Récord de la casa!".to_string(), Sfx::Record));
    } else if g.personal {
        v.push((Icon::Star, AMBER, "¡Tu mejor marca!".into(), Sfx::Good));
    }
    for &k in &g.badges {
        let b = &g.activity.spec().badges[k];
        v.push((Icon::badge(&b.test, k), badge_color(&b.test), b.title.into(), Sfx::Badge));
    }
    v
}

/// Tarjeta de una persona: su línea, su número y lo que se lleva.
fn climb(p: &mut Ui, y: f32, g: &Gain, game: &Match, session: &Session, progress: &Progress, photos: &mut Photos) {
    let (c, def) = (PLAYER_COLORS[g.player], g.sport.def());
    let spec = &session.players[g.player].spec;
    let face = photos.portrait(spec);
    let line_ = progress.of(&spec.id).map_or(vec![g.after], |me| me.line(g.sport).to_vec());
    let d = (g.after.round() - g.before.round()) as i32;
    let ink = if d >= 0 { hex(0x0b7a56) } else { hex(0xb3323c) };
    window(p, 700.0, y, 548.0, 270.0, |p| {
        p.spawn(at(12.0, 8.0, 56.0, 56.0)).with_children(|p| portrait(p, 56.0, c, face));
        line(p, [78.0, 6.0, 246.0, 32.0], &spec.name, 26.0, darken(c, 0.35), JustifyContent::Start);
        let place = game.reports.get(g.player).map_or(0, |r| r.place);
        line(p, [78.0, 37.0, 246.0, 28.0], &format!("{place}.º en {}", def.title), 20.0, hex(0x4a5878), JustifyContent::Start);
        p.spawn(Node { align_items: AlignItems::Center, justify_content: JustifyContent::End, ..at(300.0, 8.0, 104.0, 56.0) }).with_children(|p| chip(p, if d == 0 { "Igual".into() } else { g.short() }, 24.0, if d == 0 { hex(0x5d6883) } else { ink }, Color::WHITE));
        counter(p, [412.0, 4.0, 122.0, 62.0], g.before, g.after, WAIT, 42.0, INK);
        chart(p, [12.0, 68.0, 518.0, 126.0], &line_, def.color, Some(WAIT));
        let all = prizes(g);
        if all.is_empty() {
            let r = rank(g.after);
            let text = match r.next() {
                Some(n) => format!("A {} puntos de ser {}.", (n.from() - g.after).ceil(), rank_name(n)),
                None => "¡Leyenda de Isla Brisa!".into(),
            };
            p.spawn((Node { border: UiRect::all(px(1.5)), border_radius: BorderRadius::all(px(14.0)), ..at(12.0, 201.0, 518.0, 56.0) }, well(hex(0xeaf4f6)))).with_children(|p| line(p, [10.0, 0.0, 495.0, 53.0], &text, 23.0, INK, JustifyContent::Center));
            return;
        }
        let shown = if all.len() > 3 { 2 } else { all.len() };
        let more = all.len() - shown;
        let slots = shown + usize::from(more > 0);
        let w = (518.0 - 8.0 * (slots - 1) as f32) / slots as f32;
        for (k, (icon, color, text, sound)) in all.into_iter().take(shown).enumerate() {
            let wait = WAIT + LINE + 0.35 * k as f32;
            let icon = photos.icon(icon);
            p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::all(px(16.0)), ..at(12.0 + (w + 8.0) * k as f32, 195.0, w, 66.0) }, vertical(Color::WHITE, mix(color, Color::WHITE, 0.72)), BorderColor::all(color), Spring::enter(wait, vec2(0.0, -260.0)))).with_children(|p| {
                medallion(p, 3.0, 8.0, 46.0, icon, color);
                p.spawn(Node { align_items: AlignItems::Center, overflow: Overflow::clip(), ..at(54.0, 0.0, w - 58.0, 62.0) }).with_children(|p| {
                    if slots < 3 {
                        let (t, size) = fit(&text, w - 66.0, 23.0);
                        label(p, t, size, INK);
                    } else {
                        p.spawn((Text::new(text), bold(20.0), TextColor(INK), bevy::text::LineHeight::RelativeToFont(0.95), Node { max_width: px(w - 58.0), ..default() }));
                    }
                });
            });
            chime(p, wait + 0.12, sound);
        }
        if more > 0 {
            line(p, [12.0 + (w + 8.0) * shown as f32, 199.0, w, 60.0], &format!("y {more} más"), 23.0, INK, JustifyContent::Center);
        }
    });
}

/// Alto del cartel de un ascenso y del de un reto, con su hueco.
const RISE: f32 = 92.0;
const DARE: f32 = 142.0;

/// Lo que ocupan los carteles de una persona.
fn fuss(g: &Gain) -> f32 {
    RISE * f32::from(g.promotion().is_some()) + DARE * f32::from(g.dare.is_some())
}

/// Ascensos y retos, a la izquierda y apoyados abajo, sobre los cajones del podio: encima, a la vista,
/// quien lo celebra. `y` es donde va el siguiente.
fn party(p: &mut Ui, g: &Gain, y: &mut f32, session: &Session, photos: &mut Photos) {
    let name = session.name(g.player).to_string();
    let wait = WAIT + LINE + 0.1;
    if let Some(r) = g.promotion() {
        let (c, icon) = (rank_color(r), photos.icon(Icon::Crown));
        p.spawn((
            Node { border: UiRect::all(px(4.0)), border_radius: BorderRadius::all(px(26.0)), ..at(36.0, *y, 630.0, RISE - 8.0) },
            vertical(lighten(c, 0.18), darken(c, 0.22)),
            BorderColor::all(Color::WHITE),
            raised(c, 1.4),
            Spring::enter(wait, vec2(0.0, 300.0)),
        ))
        .with_children(|p| {
            medallion(p, 8.0, 7.0, 62.0, icon, darken(c, 0.3));
            line(p, [84.0, 0.0, 280.0, 76.0], &format!("¡{name} asciende!"), 25.0, on(c), JustifyContent::Start);
            p.spawn(centered(at(364.0, 0.0, 246.0, 76.0))).with_children(|p| {
                let (t, size) = fit(rank_name(r), 240.0, 46.0);
                stroked(p, &t, Stroke::light(size, darken(c, 0.6)));
            });
        });
        chime(p, wait, Sfx::RankUp);
        *y += RISE;
    }
    if g.dare.is_some() {
        let who = &g.sport.def().champion;
        let face = photos.portrait(&(who.look)());
        p.spawn((at(36.0, *y, 630.0, DARE - 8.0), Spring::enter(wait + 0.9, vec2(-600.0, 0.0)))).with_children(|p| {
            window(p, 0.0, 0.0, 630.0, DARE - 8.0, |p| {
                p.spawn(at(10.0, 11.0, 106.0, 106.0)).with_children(|p| portrait(p, 106.0, GOLD, face));
                line(p, [130.0, 4.0, 484.0, 38.0], &format!("¡{} te reta!", who.name), 28.0, INK, JustifyContent::Start);
                p.spawn(at(130.0, 42.0, 270.0, 82.0)).with_children(|p| paragraph(p, who.line, 20.0, hex(0x3d4a68), 270.0));
                btn("¡Acepto el reto!", CORAL, UiAction::Challenge, at(408.0, 56.0, 204.0, 56.0)).size(22.0).round().spawn(p);
            });
        });
        chime(p, wait + 0.9, Sfx::Challenge);
        *y += DARE;
    }
}

/// Si el reto era del test de forma, apunta su nota. Devuelve qué toca ahora.
fn trial(game: &Match, session: &Session, checkup: &mut ResMut<Checkup>, progress: &mut Progress) -> Option<&'static str> {
    let d = game.drill.filter(|_| checkup.active())?;
    let mark = game.gains.iter().find(|g| g.player == checkup.seat).and_then(|g| game.reports[g.player].mark);
    // Quien se ha quedado sin móvil a medias puede repetir ese reto.
    let Some(mark) = mark else { return Some("Repetir la prueba") };
    let id = session.players[checkup.seat].spec.id.clone();
    let me = progress.profiles.entry(id.clone()).or_default();
    checkup.note(d, mark, &id, me, crate::progress::now(), checkup::today());
    Some(if checkup.active() { "Siguiente prueba" } else { "Ver mi forma" })
}

/// Un reto hecho por varias personas: la marca y la medalla de cada una.
fn relay(p: &mut Ui, d: Drill, game: &Match, session: &Session, photos: &mut Photos) {
    let mut order: Vec<&Gain> = game.gains.iter().collect();
    order.sort_by_key(|g| (game.reports[g.player].place, g.player));
    let h = if order.len() > 6 { 52.0 } else { 74.0 };
    let total = 94.0 + order.len() as f32 * (h + 6.0);
    let icon = photos.icon(Icon::Medal);
    window(p, 700.0, ((620.0 - total) / 2.0).max(TOP), 548.0, total, |p| {
        topbar(p, photos, 548.0, Icon::drill(d), d.info().title);
        for (k, g) in order.into_iter().enumerate() {
            let (r, c) = (&game.reports[g.player], PLAYER_COLORS[g.player]);
            let (medal, better) = g.drill.map_or((0, false), |d| (d.1 as usize, d.2));
            let face = photos.portrait(&session.players[g.player].spec);
            p.spawn((
                Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(18.0)), ..at(12.0, 82.0 + k as f32 * (h + 6.0), 518.0, h) },
                vertical(Color::WHITE, mix(c, Color::WHITE, 0.84)),
                BorderColor::all(Color::WHITE),
                bevel(r.place == 1),
                raised(c, 0.55),
                Spring::pop(0.15 * k as f32),
            ))
            .with_children(|p| {
                let tall = h - 2.0 * BEVEL;
                line(p, [2.0, 0.0, 56.0, tall], &format!("{}.º", r.place), h * 0.44, hex(0x56607c), JustifyContent::Center);
                p.spawn(at(60.0, 4.0, tall - 8.0, tall - 8.0)).with_children(|p| portrait(p, tall - 8.0, c, face));
                line(p, [64.0 + tall, 0.0, 178.0, tall], session.name(g.player), 23.0, darken(c, 0.35), JustifyContent::Start);
                line(p, [250.0 + tall, 0.0, 188.0 - tall, tall], &r.detail, 20.0, INK, JustifyContent::End);
                p.spawn(at(448.0, (tall - 44.0) / 2.0, 44.0, 44.0)).with_children(|p| glyph(p, 44.0, icon.clone(), METALS[medal]));
                if better {
                    chime(p, 0.3 + 0.2 * k as f32, Sfx::Badge);
                }
            });
        }
    });
}

/// La medalla de una marca, la haga quien la haga: la CPU no la gana, pero se enseña.
fn reached(game: &Match, d: Drill, i: usize) -> u8 {
    game.reports.get(i).and_then(|r| r.mark).map_or(0, |m| d.medal(m))
}

/// Un reto de entrenamiento: la medalla y lo que falta para la siguiente.
fn drill(p: &mut Ui, game: &Match, progress: &Progress, session: &Session, photos: &mut Photos) {
    let Some((d, medal, better)) = game.gains.first().and_then(|g| g.drill).or(game.drill.map(|d| (d, reached(game, d, 0), false))) else { return };
    let info = d.info();
    let who = game.gains.first().map_or(0, |g| g.player);
    let mark = game.reports.get(who).and_then(|r| r.mark);
    let icons = [Icon::Medal, Icon::Check, Icon::Star].map(|i| photos.icon(i));
    window(p, 700.0, TOP, 548.0, 546.0, |p| {
        topbar(p, photos, 548.0, Icon::drill(d), info.title);
        let m = medal as usize;
        p.spawn((at(30.0, 92.0, 150.0, 150.0), Spring::enter(0.5, vec2(0.0, -300.0)))).with_children(|p| medallion(p, 0.0, 0.0, 150.0, icons[0].clone(), METALS[m]));
        chime(p, 0.6, if m > 0 { Sfx::Badge } else { Sfx::Good });
        line(p, [200.0, 96.0, 326.0, 46.0], &if m > 0 { format!("¡{}!", capital(MEDALS[m])) } else { "¡Casi!".into() }, 40.0, INK, JustifyContent::Start);
        line(p, [200.0, 144.0, 326.0, 36.0], game.reports.get(who).map_or("", |r| r.detail.as_str()), 25.0, darken(LAGOON, 0.35), JustifyContent::Start);
        let old = session.players.get(who).and_then(|q| progress.of(&q.spec.id)).and_then(|me| me.bests.get(info.slug)).map(|b| b.0);
        let text = match old {
            _ if better => "¡Medalla nueva!".into(),
            _ if game.gains.first().is_some_and(|g| g.personal) => "¡Tu mejor marca!".into(),
            Some(b) => format!("Tu mejor marca: {}", decimal(b, 0)),
            None => String::new(),
        };
        if !text.is_empty() {
            p.spawn(at(200.0, 188.0, 34.0, 34.0)).with_children(|p| glyph(p, 34.0, icons[2].clone(), GOLD));
            line(p, [242.0, 186.0, 290.0, 38.0], &text, 23.0, INK, JustifyContent::Start);
        }
        for (k, goal) in info.medals.iter().enumerate() {
            let won = mark.is_some_and(|v| v >= *goal);
            let c = METALS[k + 1];
            p.spawn((Node { border: UiRect::all(px(1.5)), border_radius: BorderRadius::all(px(16.0)), ..at(18.0, 258.0 + 69.0 * k as f32, 506.0, 62.0) }, well(if won { mix(c, Color::WHITE, 0.72) } else { hex(0xf1f5fa) }), Spring::pop(0.12 * k as f32))).with_children(|p| {
                p.spawn(at(12.0, 9.0, 42.0, 42.0)).with_children(|p| glyph(p, 42.0, icons[0].clone(), c));
                line(p, [68.0, 0.0, 180.0, 59.0], &capital(MEDALS[k + 1]), 25.0, INK, JustifyContent::Start);
                line(p, [250.0, 0.0, 186.0, 59.0], &goal.to_string(), 27.0, INK, JustifyContent::End);
                if won {
                    p.spawn(at(452.0, 13.0, 34.0, 34.0)).with_children(|p| glyph(p, 34.0, icons[1].clone(), hex(0x0f8a62)));
                }
            });
        }
    });
}

/// Qué ve cada móvil en los resultados: lo suyo.
pub fn phone(game: &Match, i: usize, host: bool) -> PhoneView {
    let r = game.reports.get(i).cloned().unwrap_or_default();
    let mine: Vec<&Gain> = game.gains.iter().filter(|g| g.player == i).collect();
    let mut buttons = vec![];
    if let Some(text) = game.then.filter(|_| host) {
        buttons.push(Button::new("next", text, UiAction::Checkup).style("grande"));
        buttons.push(Button::new("exit", "Dejarlo", UiAction::ExitToMenu).style("gris"));
    } else if let Some(t) = game.tour.as_ref().filter(|_| host) {
        buttons.push(Button::new("next", t.button(), UiAction::TourGo).style("grande"));
        if pages(game) > 1 {
            buttons.push(Button::new("page", "Ver lo siguiente", UiAction::Page(1)).style("azul"));
        }
        buttons.push(Button::new("exit", if t.gala { "Menú" } else { "Dejar el torneo" }, UiAction::ExitToMenu).style("gris"));
    } else if host {
        buttons.push(Button::new("again", "Revancha", UiAction::Again).style("grande"));
        if game.gains.iter().any(|g| g.dare.is_some()) {
            buttons.push(Button::new("challenge", "Aceptar el reto", UiAction::Challenge).style("verde"));
        }
        let (text, to) = if game.drill.is_some() { ("Otro reto", Screen::Training) } else { ("Cambiar ajustes", Screen::Setup) };
        buttons.push(Button::new("setup", text, UiAction::Goto(to)).style("azul"));
        if pages(game) > 1 {
            buttons.push(Button::new("next", "Ver lo siguiente", UiAction::Page(1)).style("azul"));
        }
        buttons.push(Button::new("exit", "Menú", UiAction::ExitToMenu).style("gris"));
    }
    // En un torneo, lo que cuenta es la suma.
    if let Some((t, r)) = game.tour.as_ref().and_then(|t| Some((t, t.rows.iter().find(|r| r.who == i)?))) {
        return PhoneView::Result {
            title: if !t.gala { format!("{}.º puesto", game.reports.get(i).map_or(r.place, |r| r.place)) } else if r.place == 1 { "¡Ganas la tarde!".into() } else { format!("{}.º de la tarde", r.place) },
            place: if t.gala { r.place } else { game.reports.get(i).map_or(r.place, |r| r.place) },
            text: if t.gala { format!("{} puntos", r.points) } else { format!("+{} · llevas {} puntos y vas {}.º", r.earned, r.points, r.place) },
            gains: if t.gala { vec![] } else { mine.iter().flat_map(|g| g.long()).collect() },
            buttons,
        };
    }
    PhoneView::Result {
        title: if game.drill.is_some() { "¡Reto terminado!".into() } else if r.place == 1 { "¡Victoria!".into() } else { format!("{}.º puesto", r.place) },
        place: r.place,
        text: r.detail,
        gains: mine.iter().flat_map(|g| g.long()).collect(),
        buttons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{ActivityId, Sport};

    fn gain(player: usize, before: f32, after: f32) -> Gain {
        Gain { player, sport: Sport::Bowling, before, after, badges: vec![], activity: ActivityId::TenFrames, record: false, personal: false, drill: None, dare: (before < 1500.0 && after >= 1500.0).then_some(ActivityId::TenFrames) }
    }

    #[test]
    fn everyone_gets_a_page_and_the_best_go_first() {
        let mut g = Match::new(ActivityId::TenFrames, 0);
        g.reports = [2, 1, 3].map(|place| super::super::Report { place, ..default() }).into();
        g.gains = (0..3).map(|i| gain(i, 100.0, 140.0)).collect();
        assert_eq!(pages(&g), 3);
        let who = |k| cast(&g, k).iter().map(|g| g.player).collect::<Vec<_>>();
        assert_eq!((who(0), who(1), who(2)), (vec![], vec![1, 0], vec![2]));
    }

    #[test]
    fn the_phone_that_leads_can_do_what_the_tv_offers() {
        let mut g = Match::new(ActivityId::TenFrames, 0);
        g.reports = vec![super::super::Report { place: 1, ..default() }];
        g.gains = vec![gain(0, 1490.0, 1510.0)];
        let ids = |v: PhoneView| v.buttons().iter().map(|b| b.id.to_string()).collect::<Vec<_>>();
        assert_eq!(ids(phone(&g, 0, true)), ["again", "challenge", "setup", "next", "exit"]);
        assert!(ids(phone(&g, 0, false)).is_empty());
    }
}
