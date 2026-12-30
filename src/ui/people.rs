//! Lo que cada uno ha conseguido: entrenamiento, perfiles con su gráfica y su vitrina, récords de
//! la casa y test de forma.

use bevy::prelude::*;

use super::anim::{Clock, Count, Rider, Trace, stretch};
use super::icons::Icon;
use super::screens::{pager, people_here};
use super::widgets::*;
use super::{Data, UiAction};
use crate::booth::Photos;
use crate::catalog::{ActivityId, Badge, Sport, Test};
use crate::geo::*;
use crate::play::decimal;
use crate::progress::skill::{LEGEND, Rank, rank};
use crate::progress::{Fit, MEDALS, Profile, date};
use crate::state::*;
use crate::training::Drill;
use crate::training::checkup::{Axis, counts, today, verdict};

/// Pestañas de los perfiles.
pub const TABS: [(&str, Icon); 3] = [("Habilidad", Icon::Chart), ("Insignias", Icon::Medal), ("Forma", Icon::Body)];

const DIM: Color = hex(0x4a5878);
const START: JustifyContent = JustifyContent::Start;
const MIDDLE: JustifyContent = JustifyContent::Center;
const END: JustifyContent = JustifyContent::End;

/// Color de cada medalla: ninguna, bronce, plata, oro y platino.
pub const METALS: [Color; 5] = [hex(0xb9c2d4), hex(0xc27a42), hex(0x8f9db6), hex(0xeaa911), hex(0x35b4cc)];

pub fn rank_color(r: Rank) -> Color {
    [hex(0x7b8aa6), SKY, CORAL, VIOLET, GOLD][r as usize]
}

/// Nombre del rango, con mayúscula.
pub fn rank_name(r: Rank) -> &'static str {
    ["Principiante", "Aficionado", "PRO", "Aspirante", "Leyenda"][r as usize]
}

pub fn training(p: &mut Ui, d: &mut Data) {
    let here = people_here(&d.seats);
    let trainees = d.lobby.trainees(&d.seats);
    let who = d.seats.0[trainees[0]].spec.clone();
    let me = d.progress.of(&who.id).cloned().unwrap_or_default();
    let won = me.medals.values().filter(|m| **m > 0).count();
    header(p, &mut d.photos, Icon::Dumbbell, "Entrenamiento", &format!("{won} de 15 medallas"));
    let medal_icon = d.photos.icon(Icon::Medal);
    for (k, drill) in Drill::ALL.into_iter().enumerate() {
        let info = drill.info();
        let sport = info.activity.sport();
        let def = sport.def();
        let x = 52.0 + (k / 3) as f32 * 237.0;
        if k % 3 == 0 {
            let icon = d.photos.icon(Icon::Sport(sport));
            p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, ..at(x + 14.0, 117.0, 214.0, 38.0) }, jelly(def.color), BorderColor::all(Color::WHITE), raised(def.color, 0.6)))
                .with_children(|p| line(p, [40.0, 0.0, 164.0, 34.0], def.title, 23.0, on(def.color), START));
            medallion(p, x, 110.0, 52.0, icon, darken(def.color, 0.12));
        }
        let medal = me.medals.get(info.slug).copied().unwrap_or(0).min(4) as usize;
        let icon = d.photos.icon(Icon::drill(drill));
        p.spawn((
            Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(18.0)), ..at(x, 166.0 + (k % 3) as f32 * 151.0, 228.0, 144.0) },
            vertical(Color::WHITE, mix(def.color, Color::WHITE, 0.84)),
            BorderColor::all(Color::WHITE),
            bevel(medal == 4),
            raised(def.color, 0.7),
            springy(UiAction::PickDrill(drill)),
        ))
        .with_children(|p| {
            // El icono del reto, enorme y tenue, detrás de todo.
            p.spawn(at(140.0, 6.0, 78.0, 78.0)).with_children(|p| glyph(p, 78.0, icon, alpha(def.color, 0.16)));
            line(p, [12.0, 6.0, 200.0, 28.0], info.title, 21.0, darken(def.color, 0.45), START);
            p.spawn(at(12.0, 32.0, 202.0, 66.0)).with_children(|p| {
                p.spawn((Text::new(info.text), font(20.0), TextColor(INK), bevy::text::LineHeight::RelativeToFont(1.08), Node { width: px(202.0), ..default() }));
            });
            p.spawn(at(8.0, 101.0, 36.0, 36.0)).with_children(|p| glyph(p, 36.0, medal_icon.clone(), METALS[medal]));
            // Lo que falta para la siguiente medalla.
            let goal = match info.medals.get(medal) {
                _ if !info.ready => "Próximamente".into(),
                Some(m) => format!("{}: {m}", capital(MEDALS[medal + 1])),
                None => "¡Platino!".into(),
            };
            line(p, [50.0, 102.0, 164.0, 34.0], &goal, 21.0, INK, START);
            glint(p, 15.0);
        });
    }
    back(p);
    let body = d.photos.icon(Icon::Body);
    let text = if trainees.len() > 1 { format!("Vais de uno en uno. Se ven las medallas de {}.", who.name) } else { format!("Entrena {}: suyas son las medallas.", who.name) };
    let from = if here.len() > 1 {
        let icon = d.photos.icon(Icon::Person);
        let label = if trainees.len() > 1 { "Todos".to_string() } else { who.name.clone() };
        btn(label, VIOLET, UiAction::NextTrainee, at(230.0, 640.0, 220.0, 58.0)).size(24.0).round().icon(icon).spawn(p);
        466.0
    } else {
        230.0
    };
    note(p, [from, 640.0, 962.0 - from, 58.0], &text, 22.0);
    btn("Test de forma", CORAL, UiAction::Goto(Screen::Fitness), at(978.0, 640.0, 250.0, 58.0)).size(24.0).round().icon(body).spawn(p);
}

pub(crate) fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// Color de cada lado del triángulo.
fn axis_color(a: Axis) -> Color {
    [TEAL, CORAL, AMBER][a as usize]
}

/// Test de forma: antes de empezar, los tres retos que tocan; al acabar, cómo ha ido.
pub fn fitness(p: &mut Ui, d: &mut Data) {
    let seat = d.checkup.seat;
    let spec = d.seats.0[seat].spec.clone();
    header(p, &mut d.photos, Icon::Body, "Test de forma", &spec.name);
    match d.checkup.result.clone() {
        Some((id, fit, saved)) => outcome(p, &id, fit, saved, d),
        None => trials(p, seat, d),
    }
    back(p);
}

fn trials(p: &mut Ui, seat: usize, d: &mut Data) {
    let spec = d.seats.0[seat].spec.clone();
    let me = d.progress.of(&spec.id).cloned();
    for (k, drill) in super::todays(&d.checkup, &d.seats).into_iter().enumerate() {
        let (info, c) = (drill.info(), axis_color(drill.info().axis));
        let icon = d.photos.icon(Icon::drill(drill));
        let sport = d.photos.icon(Icon::Sport(info.activity.sport()));
        window(p, 52.0 + 398.0 * k as f32, 114.0, 380.0, 286.0, |p| {
            p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, ..centered(at(70.0, 16.0, 232.0, 44.0)) }, jelly(c), BorderColor::all(Color::WHITE))).with_children(|p| label(p, info.axis.label(), 26.0, on(c)));
            medallion(p, 20.0, 80.0, 96.0, icon, c);
            line(p, [130.0, 80.0, 234.0, 38.0], info.title, 26.0, INK, START);
            p.spawn(at(130.0, 124.0, 28.0, 28.0)).with_children(|p| glyph(p, 28.0, sport, darken(c, 0.2)));
            line(p, [166.0, 122.0, 200.0, 32.0], info.activity.sport().def().title, 21.0, DIM, START);
            p.spawn(at(22.0, 190.0, 336.0, 76.0)).with_children(|p| paragraph(p, info.text, 22.0, INK, 334.0));
        });
    }
    let face = d.photos.portrait(&spec);
    let radar = me.as_ref().and_then(|m| m.fitness.last()).copied();
    window(p, 52.0, 418.0, 1176.0, 194.0, |p| {
        p.spawn(at(20.0, 22.0, 146.0, 146.0)).with_children(|p| portrait(p, 146.0, PLAYER_COLORS[seat], face));
        let fresh = counts(me.as_ref(), today());
        line(p, [190.0, 16.0, 560.0, 42.0], if fresh { "Tres retos cortos y un número del 0 al 100" } else { "El de hoy ya está hecho" }, 26.0, INK, START);
        let text = if fresh { "Cuenta el primero de cada día." } else { "Puedes repetirlo para practicar: no se guarda." };
        p.spawn(at(190.0, 62.0, 560.0, 64.0)).with_children(|p| paragraph(p, text, 22.0, DIM, 556.0));
        line(p, [190.0, 128.0, 560.0, 32.0], "Es un juego: solo compara tus marcas de unos días y otros.", 20.0, DIM, START);
        if let Some(f) = radar {
            line(p, [752.0, 26.0, 130.0, 28.0], "Tu último", 20.0, DIM, MIDDLE);
            line(p, [752.0, 54.0, 130.0, 74.0], &f.index().round().to_string(), 58.0, darken(LAGOON, 0.25), MIDDLE);
            line(p, [742.0, 128.0, 150.0, 28.0], &date(f.when), 20.0, DIM, MIDDLE);
        }
        btn("¡Empezar!", CORAL, UiAction::Checkup, at(904.0, 24.0, 246.0, 76.0)).size(32.0).round().spawn(p);
        if people_here(&d.seats).len() > 1 {
            btn("Otra persona", VIOLET, UiAction::NextTrainee, at(904.0, 114.0, 246.0, 52.0)).size(23.0).round().spawn(p);
        }
    });
}

/// El resultado recién sacado: el índice, el triángulo, cuánto cambia y la evolución.
fn outcome(p: &mut Ui, id: &str, fit: Fit, saved: bool, d: &mut Data) {
    let me = d.progress.of(id).cloned().unwrap_or_default();
    // Con qué se compara: el anterior si este se ha guardado, y si no, el último guardado.
    let old = me.fitness.iter().rev().nth(usize::from(saved)).copied();
    window(p, 52.0, 114.0, 500.0, 498.0, |p| {
        line(p, [16.0, 14.0, 464.0, 40.0], verdict(fit.index()), 32.0, darken(LAGOON, 0.35), MIDDLE);
        triangle(p, 90.0, 72.0, fit.notes(), &mut d.photos);
    });
    window(p, 570.0, 114.0, 658.0, 210.0, |p| {
        line(p, [24.0, 16.0, 200.0, 32.0], "Tu forma de hoy", 23.0, DIM, MIDDLE);
        counter(p, [24.0, 46.0, 200.0, 112.0], old.map_or(0.0, |f| f.index()), fit.index(), 0.6, 96.0, INK);
        line(p, [24.0, 158.0, 200.0, 30.0], "de 100", 22.0, DIM, MIDDLE);
        for (k, a) in Axis::ALL.into_iter().enumerate() {
            let y = 22.0 + 56.0 * k as f32;
            let (c, v) = (axis_color(a), fit.notes()[k]);
            line(p, [250.0, y, 140.0, 40.0], a.label(), 22.0, INK, START);
            meter(p, [392.0, y + 10.0, 150.0, 20.0], v / 100.0, c);
            // Sin otro con que comparar, solo la nota.
            let change = old.map(|o| (v.round() - o.notes()[k].round()) as i32);
            let (text, back) = match change {
                Some(n) if n > 0 => (format!("+{n}"), hex(0x0f8a62)),
                Some(n) if n < 0 => (format!("−{}", -n), hex(0x6a7590)),
                Some(_) => ("Igual".into(), hex(0x6a7590)),
                None => (v.round().to_string(), darken(c, 0.35)),
            };
            p.spawn(centered(at(550.0, y, 92.0, 40.0))).with_children(|p| chip(p, text, 20.0, back, Color::WHITE));
        }
    });
    window(p, 570.0, 340.0, 658.0, 272.0, |p| {
        let text = if saved { "Tu evolución" } else { "Tu evolución (este no cuenta: hoy ya hay uno)" };
        line(p, [20.0, 10.0, 610.0, 32.0], text, 22.0, INK, START);
        evolution(p, [16.0, 46.0, 622.0, 206.0], &me.fitness);
    });
    btn("Repetir", CORAL, UiAction::Checkup, at(812.0, 640.0, 200.0, 62.0)).size(26.0).round().spawn(p);
    btn("Mi perfil", TEAL, UiAction::Goto(Screen::Profile), at(1028.0, 640.0, 200.0, 62.0)).size(25.0).round().spawn(p);
}

/// El triángulo con sus tres notas: 320 de lado y 390 de alto con los rótulos.
fn triangle(p: &mut Ui, x: f32, y: f32, notes: [f32; 3], photos: &mut Photos) {
    let image = photos.radar(notes);
    p.spawn((at(x, y + 32.0, 310.0, 310.0), ImageNode { color: lighten(LAGOON, 0.25), ..ImageNode::new(image) }));
    for (a, (dx, dy)) in Axis::ALL.into_iter().zip([(75.0, 0.0), (182.0, 302.0), (-32.0, 302.0)]) {
        line(p, [x + dx, y + dy, 160.0, 26.0], a.label(), 21.0, darken(axis_color(a), 0.35), MIDDLE);
        line(p, [x + dx, y + dy + 24.0, 160.0, 28.0], &notes[a as usize].round().to_string(), 26.0, INK, MIDDLE);
    }
}

/// Los últimos tests: el índice, en grueso, y los tres lados.
fn evolution(p: &mut Ui, r: [f32; 4], fits: &[Fit]) {
    let [x, y, w, h] = r;
    p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::all(px(16.0)), ..at(x, y, w, h) }, well(hex(0xf1f7fa)))).with_children(|p| {
        let shown = &fits[fits.len().saturating_sub(16)..];
        let n = (shown.len().max(2) - 1) as f32;
        let spot = |k: usize, v: f32| vec2(18.0 + (w - 44.0) * k as f32 / n, h - 24.0 - (h - 44.0) * v / 100.0);
        for v in [25.0, 50.0, 75.0] {
            p.spawn((at(8.0, spot(0, v).y, w - 20.0, 2.0), BackgroundColor(alpha(DIM, 0.14))));
        }
        let sides = Axis::ALL.map(|a| (axis_color(a), 4.0, shown.iter().map(|f| f.notes()[a as usize]).collect::<Vec<_>>()));
        for (c, thick, line) in sides.into_iter().chain([(LAGOON, 9.0, shown.iter().map(|f| f.index()).collect())]) {
            for k in 1..line.len() {
                let (node, turn) = stretch(spot(k - 1, line[k - 1]), spot(k, line[k]), thick);
                p.spawn((node, turn, BackgroundColor(c)));
            }
            if let Some(v) = line.last() {
                let (e, half) = (spot(line.len() - 1, *v), 6.0 + thick / 2.0);
                p.spawn((Node { border: UiRect::all(px(3.0)), border_radius: BorderRadius::MAX, ..at(e.x - half, e.y - half, 2.0 * half, 2.0 * half) }, BackgroundColor(c), BorderColor::all(Color::WHITE)));
            }
        }
    });
}

// ---------------------------------------------------------------- Perfiles

/// El deporte que mejor se le da; los bolos mientras no haya jugado a nada.
pub fn strongest(me: &Profile) -> Sport {
    Sport::ALL.into_iter().rev().max_by(|a, b| me.skill(*a).total_cmp(&me.skill(*b))).unwrap_or(Sport::Bowling)
}

pub fn profile(p: &mut Ui, d: &mut Data) {
    let who = people_here(&d.seats);
    let page = d.prefs.page % who.len();
    let seat = who[page];
    let spec = d.seats.0[seat].spec.clone();
    let me = d.progress.of(&spec.id).cloned().unwrap_or_default();
    header(p, &mut d.photos, Icon::Person, &spec.name, "Perfiles");
    let c = PLAYER_COLORS[seat];
    let face = d.photos.portrait(&spec);
    let best = strongest(&me);
    let icons = [Icon::Flag, Icon::Trophy, Icon::Medal, Icon::Star].map(|i| d.photos.icon(i));
    window(p, 52.0, 114.0, 300.0, 498.0, |p| {
        p.spawn(at(72.0, 16.0, 150.0, 150.0)).with_children(|p| portrait(p, 150.0, c, face));
        let top = rank(me.skill(best));
        p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, ..centered(at(47.0, 176.0, 200.0, 38.0)) }, jelly(rank_color(top)), BorderColor::all(Color::WHITE))).with_children(|p| label(p, rank_name(top), 23.0, on(rank_color(top))));
        let v = me.skill(best);
        let text = if v > 0.0 { format!("Lo suyo: {}", best.def().title) } else { "¡Todo por estrenar!".into() };
        line(p, [10.0, 218.0, 274.0, 32.0], &text, 21.0, DIM, MIDDLE);
        let rows = [("Partidas", me.played.to_string()), ("Victorias", me.won.to_string()), ("Insignias", format!("{} de 120", me.badges.len())), ("Rincones", format!("{} de 80", me.sights.len()))];
        for (k, ((a, b), icon)) in rows.into_iter().zip(icons).enumerate() {
            p.spawn((Node { border: UiRect::all(px(1.5)), border_radius: BorderRadius::all(px(14.0)), ..at(14.0, 256.0 + 58.0 * k as f32, 266.0, 51.0) }, well(hex(0xeaf4f6)))).with_children(|p| {
                p.spawn(at(8.0, 9.0, 30.0, 30.0)).with_children(|p| glyph(p, 30.0, icon, c));
                line(p, [46.0, 0.0, 100.0, 48.0], a, 20.0, DIM, START);
                line(p, [130.0, 0.0, 122.0, 48.0], &b, 24.0, INK, END);
            });
        }
    });
    let sport = d.prefs.sport.unwrap_or(best);
    window(p, 368.0, 114.0, 860.0, 498.0, |p| {
        for (k, (text, icon)) in TABS.into_iter().enumerate() {
            let on = d.prefs.tab as usize == k;
            let icon = d.photos.icon(icon);
            btn(text, if on { CORAL } else { TEAL }, UiAction::Tab(k as u8), at(14.0 + 277.0 * k as f32, 10.0, 268.0, 50.0)).size(24.0).round().selected(on).icon(icon).spawn(p);
        }
        match d.prefs.tab {
            0 => skills(p, &me, sport, d),
            1 => showcase(p, &me, sport, d),
            _ => shape(p, &me, d),
        }
    });
    back(p);
    if who.len() > 1 {
        pager(p, 978.0, 640.0, page, who.len());
    }
}

/// Los quince deportes con su número y, a la derecha, la evolución del elegido.
fn skills(p: &mut Ui, me: &Profile, sport: Sport, d: &mut Data) {
    for (k, s) in Sport::ALL.into_iter().enumerate() {
        let (c, v, on) = (s.def().color, me.skill(s), s == sport);
        let icon = d.photos.icon(Icon::Sport(s));
        p.spawn((
            Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(15.0)), ..at(14.0 + 101.0 * (k % 3) as f32, 70.0 + 83.0 * (k / 3) as f32, 95.0, 77.0) },
            if on { jelly(c) } else { vertical(Color::WHITE, mix(c, Color::WHITE, 0.8)) },
            BorderColor::all(Color::WHITE),
            bevel(on),
            raised(c, if on { 0.9 } else { 0.4 }),
            springy(UiAction::ShowSport(s)),
        ))
        .with_children(|p| {
            p.spawn(at(24.5, 3.0, 40.0, 40.0)).with_children(|p| glyph(p, 40.0, icon, if on { crate::ui::widgets::on(c) } else { darken(c, 0.15) }));
            let ink = if on { crate::ui::widgets::on(c) } else { INK };
            line(p, [0.0, 43.0, 89.0, 27.0], &if v > 0.0 { v.round().to_string() } else { "–".into() }, 23.0, ink, MIDDLE);
            glint(p, 12.0);
        });
    }
    let (def, v) = (sport.def(), me.skill(sport));
    let r = rank(v);
    line(p, [328.0, 66.0, 300.0, 40.0], def.title, 28.0, darken(def.color, 0.45), START);
    p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, ..centered(at(650.0, 68.0, 188.0, 36.0)) }, jelly(rank_color(r)), BorderColor::all(Color::WHITE))).with_children(|p| label(p, rank_name(r), 22.0, on(rank_color(r))));
    chart(p, [328.0, 112.0, 510.0, 190.0], me.line(sport), def.color, None);
    let next = match r.next() {
        _ if v <= 0.0 => "Juega tu primera partida para empezar la línea.".into(),
        Some(n) => format!("{} de 2000. Te faltan {} para ser {}.", v.round(), (n.from() - v).ceil(), rank_name(n)),
        None => "2000 de 2000. ¡Más arriba no hay nadie!".into(),
    };
    line(p, [328.0, 306.0, 510.0, 32.0], &next, 20.0, INK, START);
    // Mejores marcas propias en ese deporte.
    let star = d.photos.icon(Icon::Star);
    for (k, a) in def.activities.iter().enumerate() {
        p.spawn((Node { border: UiRect::all(px(1.5)), border_radius: BorderRadius::all(px(13.0)), ..at(328.0, 342.0 + 48.0 * k as f32, 510.0, 43.0) }, well(hex(0xeaf4f6)))).with_children(|p| {
            let best = me.best(a.id);
            p.spawn(at(8.0, 6.0, 28.0, 28.0)).with_children(|p| glyph(p, 28.0, star.clone(), if best.is_some() { GOLD } else { hex(0xc3cbdc) }));
            line(p, [44.0, 0.0, 180.0, 40.0], a.title, 20.0, INK, START);
            let text = best.map_or("Sin marca todavía".into(), |(m, when)| format!("{} {} · {}", decimal(m, a.mark.digits), a.mark.unit, date(when)));
            line(p, [228.0, 0.0, 268.0, 40.0], &text, 20.0, if best.is_some() { darken(def.color, 0.45) } else { DIM }, END);
        });
    }
}

/// Entre qué valores se dibuja una gráfica: del escalón de debajo al de encima de lo que enseña.
fn span(line: &[f32]) -> (f32, f32) {
    let (lo, hi) = line.iter().fold((LEGEND, 0.0f32), |(a, b), v| (a.min(*v), b.max(*v)));
    let steps = Rank::ALL.map(Rank::from);
    let bottom = steps.iter().rev().find(|s| **s <= lo.min(hi)).copied().unwrap_or(0.0);
    let top = steps.iter().find(|s| **s > hi).copied().unwrap_or(LEGEND);
    (bottom, top.max(bottom + 500.0))
}

fn caption(g: Rank) -> String {
    format!("{} {}", rank_name(g), g.from())
}

/// Dónde va el rótulo de cada raya sin que lo tape la línea ni otro rótulo: encima o debajo, y a
/// la izquierda, a la derecha o en medio. Los primeros de la lista eligen antes; el que no
/// encuentra sitio no sale.
fn captions(path: &[Vec2], steps: &[Rank], y: impl Fn(Rank) -> f32, size: Vec2) -> Vec<(Rank, Rect)> {
    let clear = |r: Rect| path.windows(2).all(|p| (0..=40).all(|k| !r.inflate(6.0).contains(p[0].lerp(p[1], k as f32 / 40.0))));
    let mut out: Vec<(Rank, Rect)> = vec![];
    for &g in steps.iter().filter(|g| g.from() > 0.0) {
        let (w, h) = (breadth(&caption(g), 20.0) * 1.12 + 6.0, 24.0);
        let spots = [12.0, size.x - w - 12.0, (size.x - w) / 2.0].into_iter().flat_map(|x| [y(g) - 26.0, y(g) + 2.0].map(|y| Rect::new(x, y, x + w, y + h)));
        let free = spots.into_iter().find(|r| r.min.y >= 0.0 && r.max.y <= size.y && clear(*r) && out.iter().all(|o| o.1.intersect(*r).is_empty()) && steps.iter().all(|s| *s == g || !(r.min.y + 3.0..r.max.y - 3.0).contains(&y(*s))));
        out.extend(free.map(|r| (g, r)));
    }
    out
}

/// Evolución de una habilidad, con las rayas de cada rango. Con `live`, el último tramo se dibuja
/// solo pasados esos segundos, y un número cuenta hasta el valor nuevo.
pub fn chart(p: &mut Ui, r: [f32; 4], line_: &[f32], color: Color, live: Option<f32>) {
    let [x, y, w, h] = r;
    let (lo, hi) = span(line_);
    p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::all(px(16.0)), overflow: Overflow::clip(), ..at(x, y, w, h) }, well(hex(0xf1f7fa)))).with_children(|p| {
        let (left, top, wide, high) = (18.0, 32.0, w - 44.0, h - 50.0);
        let spot = |k: f32, v: f32| vec2(left + wide * k, top + high * (1.0 - (v - lo) / (hi - lo)));
        // Las rayas de los rangos. Si no caben todos los rótulos, van los más cercanos a lo de ahora.
        let now = line_.last().copied().unwrap_or(0.0);
        let mut steps: Vec<Rank> = Rank::ALL.into_iter().filter(|g| (lo..=hi).contains(&g.from())).collect();
        steps.sort_by(|a, b| (a.from() - now).abs().total_cmp(&(b.from() - now).abs()));
        for &g in &steps {
            let yy = spot(0.0, g.from()).y;
            p.spawn((at(8.0, yy - 1.0, w - 20.0, 2.0), BackgroundColor(alpha(rank_color(g), 0.55))));
        }
        // La línea empieza en cero: antes de la primera partida no se sabía nada.
        let shown = &line_[line_.len().saturating_sub(24)..];
        let mut pts: Vec<f32> = shown.to_vec();
        if pts.len() < 2 {
            pts.insert(0, if lo > 0.0 { lo } else { 0.0 });
        }
        if line_.is_empty() {
            return;
        }
        let n = pts.len() - 1;
        let at_ = |k: usize| spot(k as f32 / n as f32, pts[k]);
        let path: Vec<Vec2> = (0..=n).map(at_).collect();
        for (g, r) in captions(&path, &steps, |g| spot(0.0, g.from()).y, vec2(w - 4.0, h - 4.0)) {
            line(p, [r.min.x, r.min.y, r.width(), r.height()], &caption(g), 20.0, darken(rank_color(g), 0.2), START);
        }
        for k in 0..n {
            let (a, b) = (at_(k), at_(k + 1));
            let (node, turn) = stretch(a, b, 6.0);
            let mut e = p.spawn((node, turn, BackgroundColor(color)));
            if let Some(wait) = live && k + 1 == n {
                let (node, turn) = stretch(a, a, 6.0);
                e.insert((node, turn, Trace { a, b, width: 6.0 }, Clock::new(wait, 1.4)));
            }
        }
        // Dónde se está ahora.
        let (a, b) = (at_(n - 1), at_(n));
        let from = if live.is_some() { a } else { b };
        let mut e = p.spawn((Node { border: UiRect::all(px(4.0)), border_radius: BorderRadius::MAX, ..at(from.x - 11.0, from.y - 11.0, 22.0, 22.0) }, BackgroundColor(color), BorderColor::all(Color::WHITE), BoxShadow::new(alpha(NIGHT, 0.4), px(0.0), px(2.0), px(0.0), px(5.0))));
        if let Some(wait) = live {
            e.insert((Rider { a, b, half: 11.0 }, Clock::new(wait, 1.4)));
        }
    });
}

/// Número que cuenta de un valor a otro.
pub fn counter(p: &mut Ui, r: [f32; 4], from: f32, to: f32, wait: f32, size: f32, color: Color) {
    p.spawn(centered(at(r[0], r[1], r[2], r[3]))).with_children(|p| {
        p.spawn((Text::new(from.round().to_string()), bold(size), TextColor(color), Count { from, to }, Clock::new(wait, 1.4)));
    });
}

/// Color de una insignia según cómo se gana.
pub fn badge_color(t: &Test) -> Color {
    match t {
        Test::Mark(_) => TEAL,
        Test::Stat(..) => CORAL,
        Test::Total(..) => SKY,
        Test::Champion => GOLD,
        Test::Secret(..) => VIOLET,
    }
}

/// Medallón de una insignia: apagado si falta y con candado si además es secreta.
pub fn badge(p: &mut Ui, x: f32, y: f32, s: f32, b: &Badge, k: usize, got: bool, photos: &mut Photos) {
    let icon = if b.secret() && !got { Icon::Lock } else { Icon::badge(&b.test, k) };
    let image = photos.icon(icon);
    if got {
        medallion(p, x, y, s, image, badge_color(&b.test));
    } else {
        p.spawn((Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, ..centered(at(x, y, s, s)) }, well(hex(0xdbe2ee)))).with_children(|p| glyph(p, s * 0.6, image, hex(0xaab5ca)));
    }
}

/// Vitrina: las cinco insignias de una actividad, con lo que hay que hacer.
fn showcase(p: &mut Ui, me: &Profile, sport: Sport, d: &mut Data) {
    for (k, s) in Sport::ALL.into_iter().enumerate() {
        let (c, on) = (s.def().color, s == sport);
        let icon = d.photos.icon(Icon::Sport(s));
        p.spawn((
            Node { border: UiRect::all(px(2.0)), border_radius: BorderRadius::all(px(14.0)), ..centered(at(14.0 + 55.4 * k as f32, 68.0, 50.0, 50.0)) },
            if on { jelly(c) } else { vertical(Color::WHITE, mix(c, Color::WHITE, 0.78)) },
            BorderColor::all(if on { GOLD } else { Color::WHITE }),
            raised(c, if on { 0.9 } else { 0.4 }),
            springy(UiAction::ShowSport(s)),
        ))
        .with_children(|p| glyph(p, 34.0, icon, if on { crate::ui::widgets::on(c) } else { darken(c, 0.15) }));
    }
    let def = sport.def();
    let k = d.prefs.activity.min(def.activities.len() - 1);
    let w = (826.0 - 10.0 * (def.activities.len() - 1) as f32) / def.activities.len() as f32;
    for (j, a) in def.activities.iter().enumerate() {
        let got = (0..5).filter(|b| me.has(a.id, *b)).count();
        btn(format!("{} ({got}/5)", a.title), if j == k { def.color } else { mix(def.color, hex(0x9fb4c8), 0.65) }, UiAction::ShowActivity(j), at(14.0 + (w + 10.0) * j as f32, 126.0, w, 42.0)).size(21.0).radius(14.0).selected(j == k).spawn(p);
    }
    let spec = &def.activities[k];
    for (j, b) in spec.badges.iter().enumerate() {
        let got = me.has(spec.id, j);
        let hidden = b.secret() && !got;
        p.spawn((Node { border: UiRect::all(px(1.5)), border_radius: BorderRadius::all(px(16.0)), ..at(14.0, 175.0 + 63.0 * j as f32, 826.0, 58.0) }, well(if got { mix(badge_color(&b.test), Color::WHITE, 0.86) } else { hex(0xf1f5fa) }))).with_children(|p| {
            badge(p, 7.0, 3.0, 48.0, b, j, got, &mut d.photos);
            line(p, [68.0, 1.0, 460.0, 28.0], if hidden { "Insignia secreta" } else { b.title }, 23.0, if got { darken(badge_color(&b.test), 0.5) } else { INK }, START);
            line(p, [68.0, 27.0, 600.0, 26.0], if hidden { "Sigue jugando: un día saldrá sin buscarla." } else { b.text }, 20.0, DIM, START);
            match b.test {
                _ if got => line(p, [670.0, 0.0, 140.0, 55.0], "¡Tuya!", 22.0, darken(badge_color(&b.test), 0.3), END),
                Test::Total(name, goal) => {
                    let v = me.total(spec.id, name).min(goal);
                    line(p, [600.0, 1.0, 210.0, 28.0], &format!("{} de {goal}", v.floor()), 20.0, INK, END);
                    meter(p, [680.0, 31.0, 130.0, 16.0], v / goal, badge_color(&b.test));
                }
                _ => {}
            }
        });
    }
}

/// Test de forma: el triángulo del último y cómo ha ido cambiando.
fn shape(p: &mut Ui, me: &Profile, d: &mut Data) {
    let last = me.fitness.last().copied();
    triangle(p, 50.0, 72.0, last.unwrap_or_default().notes(), &mut d.photos);
    match last {
        None => {
            p.spawn(at(440.0, 140.0, 390.0, 200.0)).with_children(|p| paragraph(p, "El test de forma son tres retos cortos: equilibrio, velocidad y resistencia. Hazlo de vez en cuando y verás aquí cómo cambian tus marcas.", 23.0, INK, 390.0));
        }
        Some(f) => {
            line(p, [430.0, 72.0, 260.0, 30.0], &format!("Último: {}", date(f.when)), 21.0, DIM, START);
            line(p, [640.0, 66.0, 200.0, 40.0], &format!("Forma: {}", f.index().round()), 28.0, darken(LAGOON, 0.3), END);
            evolution(p, [430.0, 110.0, 410.0, 270.0], &me.fitness);
        }
    }
    btn("Hacer el test", CORAL, UiAction::Goto(Screen::Fitness), at(500.0, 400.0, 280.0, 66.0)).size(27.0).round().spawn(p);
}

// ---------------------------------------------------------------- Récords

/// Actividades que caben en una página de récords.
const MARKS: usize = 12;

pub fn record_pages() -> usize {
    ActivityId::ALL.len().div_ceil(MARKS)
}

pub fn records(p: &mut Ui, d: &mut Data) {
    let page = d.prefs.page.min(record_pages() - 1);
    let done = ActivityId::ALL.iter().filter(|a| d.records.best(**a).is_some()).count();
    header(p, &mut d.photos, Icon::Trophy, "Récords de la casa", &format!("{done} de 24"));
    let people: Vec<Profile> = people_here(&d.seats).into_iter().filter_map(|i| d.progress.of(&d.seats.0[i].spec.id).cloned()).collect();
    for (i, id) in ActivityId::ALL.into_iter().skip(page * MARKS).take(MARKS).enumerate() {
        let (spec, sport) = (id.spec(), id.sport());
        let c = sport.def().color;
        let best = d.records.best(id).cloned();
        // La cara de quien lo hizo, si su avatar sigue en la casa.
        let face = best.as_ref().and_then(|b| d.library.avatars.iter().find(|a| a.id == b.avatar).cloned()).map(|a| d.photos.portrait(&a));
        let icon = d.photos.icon(Icon::Sport(sport));
        let (x, y) = (52.0 + (i % 2) as f32 * 594.0, 113.0 + (i / 2) as f32 * 84.0);
        p.spawn((
            Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(20.0)), ..at(x, y, 582.0, 77.0) },
            if best.is_some() { vertical(Color::WHITE, mix(c, Color::WHITE, 0.82)) } else { vertical(alpha(Color::WHITE, 0.95), alpha(hex(0xe6ecf5), 0.95)) },
            BorderColor::all(Color::WHITE),
            bevel(false),
            raised(c, 0.55),
            super::nav::Spring::default(),
        ))
        .with_children(|p| {
            medallion(p, 9.0, 7.0, 57.0, icon, if best.is_some() { c } else { mix(c, GREY, 0.5) });
            line(p, [76.0, 5.0, 230.0, 32.0], spec.title, 23.0, INK, START);
            // Cinco insignias: las que tiene alguien de la sala, encendidas.
            for (k, b) in spec.badges.iter().enumerate() {
                let got = people.iter().any(|q| q.has(id, k));
                badge(p, 76.0 + 32.0 * k as f32, 38.0, 27.0, b, k, got, &mut d.photos);
            }
            match best {
                Some(b) => {
                    let w = if face.is_some() { 190.0 } else { 250.0 };
                    line(p, [310.0, 5.0, w, 34.0], &format!("{} {}", decimal(b.value, spec.mark.digits), spec.mark.unit), 26.0, darken(c, 0.4), END);
                    let when = date(b.when);
                    line(p, [250.0, 38.0, w + 60.0, 27.0], &if when.is_empty() { b.name.clone() } else { format!("{} · {when}", b.name) }, 20.0, DIM, END);
                    if let Some(face) = face {
                        p.spawn(at(510.0, 6.0, 58.0, 58.0)).with_children(|p| portrait(p, 58.0, c, face));
                    }
                }
                None => line(p, [310.0, 0.0, 250.0, 71.0], if spec.ready { "¡Estrénalo!" } else { "Próximamente" }, 23.0, if spec.ready { CORAL } else { hex(0x7c86a0) }, END),
            }
        });
    }
    back(p);
    pager(p, 515.0, 640.0, page, record_pages());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ningún rótulo queda bajo la línea ni encima de otro.
    #[test]
    fn captions_keep_clear_of_the_line() {
        let y = |g: Rank| 170.0 - g.from() * 0.07;
        for start in [0.0, 400.0, 900.0, 1450.0] {
            let path: Vec<Vec2> = (0..12).map(|k| vec2(18.0 + 42.0 * k as f32, 170.0 - (start + 45.0 * k as f32) * 0.07)).collect();
            let list = captions(&path, &Rank::ALL, y, vec2(506.0, 186.0));
            assert!(list.len() >= 2, "{start}: {list:?}");
            for (k, (_, r)) in list.iter().enumerate() {
                assert!(path.iter().all(|p| !r.contains(*p)));
                assert!(list.iter().skip(k + 1).all(|o| o.1.intersect(*r).is_empty()));
            }
        }
    }

    /// La gráfica siempre enseña un escalón al que llegar.
    #[test]
    fn charts_show_the_next_goal() {
        assert_eq!(span(&[]), (0.0, 500.0));
        assert_eq!(span(&[120.0, 340.0]), (0.0, 500.0));
        assert_eq!(span(&[620.0, 940.0]), (500.0, 1000.0));
        assert_eq!(span(&[940.0, 1040.0]), (500.0, 1500.0));
        assert_eq!(span(&[1990.0, 2000.0]), (1500.0, 2000.0));
        assert_eq!(span(&[2000.0]), (2000.0, 2500.0));
    }
}
