//! Pantallas de menú y de sala.

use bevy::prelude::*;

use super::nav::{Focusable, Spring};
use super::overlays::{avatar_tile, qr_code};
use super::scenery::pedestal_spots;
use super::widgets::*;
use super::world::WorldLabel;
use super::{Data, UiAction};
use crate::avatar::Field;
use crate::avatar::spec::BODY_NAMES;
use crate::catalog::{ActivityId, Sport, Test};
use crate::geo::*;
use crate::input::KEYS;
use crate::play::decimal;
use crate::progress::skill;
use crate::state::*;
use crate::training::Drill;

pub fn draw(p: &mut Ui, screen: Screen, qr: Option<Handle<Image>>, d: &mut Data) {
    match screen {
        Screen::Title => title(p, d),
        Screen::Room => room(p, qr, d),
        Screen::Avatars => avatars(p, d),
        Screen::Sports => sports(p, d),
        Screen::Activities => activities(p, d),
        Screen::Setup => setup(p, d),
        Screen::Training => training(p, d),
        Screen::Fitness => {}
        Screen::Profile => profile(p, d),
        Screen::Records => records(p, d),
        Screen::Options => options(p, d),
        Screen::PadTest => pad_test(p, d),
        Screen::Studio => studio(p, d),
        Screen::Match => {}
    }
}

fn phones_label(d: &Data) -> String {
    match d.seats.online() {
        0 => "Mandos / QR".into(),
        n => format!("Mandos / QR ({n})"),
    }
}

/// Logotipo: «Michael's» con una visera sobre «Plus» de colores.
pub fn logo(p: &mut Ui, x: f32, y: f32, k: f32) {
    let letters = |p: &mut Ui, text: &str, size: f32, colors: &[Color]| {
        p.spawn(Node { align_items: AlignItems::Center, column_gap: px(size * 0.01), ..default() }).with_children(|p| {
            for (i, ch) in text.chars().enumerate() {
                let fill = colors[i % colors.len()];
                stroked(p, &ch.to_string(), Stroke { size, fill, outline: Color::WHITE, width: size * 0.035, shadow: Some(alpha(NIGHT, 0.28)) });
            }
        });
    };
    p.spawn((
        Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..at(x, y, 760.0 * k, 330.0 * k) },
        Spring::from(0.7),
    ))
    .with_children(|p| {
        p.spawn(Node { height: px(112.0 * k), ..default() }).with_children(|p| letters(p, "Michael's", 96.0 * k, &[PLUM]));
        p.spawn(Node { height: px(200.0 * k), ..default() }).with_children(|p| letters(p, "Plus", 214.0 * k, &[TEAL, CORAL, GOLD, SKY]));
        // Un signo más, coral y bien gordo, colgado de la «s».
        p.spawn((at(596.0 * k, 96.0 * k, 110.0 * k, 110.0 * k), UiTransform::from_rotation(Rot2::radians(0.16)))).with_children(|p| {
            for r in [[36.0, 0.0, 38.0, 110.0], [0.0, 36.0, 110.0, 38.0]] {
                let [x, y, w, h] = r.map(|v| v * k);
                p.spawn((Node { border: UiRect::all(px(4.0 * k)), border_radius: BorderRadius::all(px(13.0 * k)), ..at(x, y, w, h) }, BackgroundColor(CORAL), BorderColor::all(Color::WHITE)));
            }
            p.spawn((Node { border_radius: BorderRadius::all(px(9.0 * k)), ..at(40.0 * k, 32.0 * k, 30.0 * k, 46.0 * k) }, BackgroundColor(CORAL)));
        });
    });
}

fn title(p: &mut Ui, d: &mut Data) {
    logo(p, 260.0, 92.0, 1.0);
    p.spawn((
        Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::MAX, ..centered(at(230.0, 516.0, 820.0, 72.0)) },
        vertical(Color::WHITE, hex(0xd5f0ee)),
        BorderColor::all(Color::WHITE),
        bevel(false),
        raised(TEAL, 0.8),
        springy(UiAction::Goto(Screen::Room)),
    ))
    .with_children(|p| {
        reflect(p, BorderRadius::MAX, percent(47.0), 1.2);
        label(p, "Pulsa Espacio para empezar", 30.0, INK);
        glint(p, 33.0);
    });
    btn(phones_label(d), SKY, UiAction::Open(Overlay::Qr), at(480.0, 610.0, 320.0, 56.0)).size(22.0).round().spawn(p);
    p.spawn(centered(at(0.0, 682.0, 1280.0, 28.0)))
        .with_children(|p| label(p, format!("v{} · Software libre, licencia MIT", env!("CARGO_PKG_VERSION")), 20.0, hex(0x4d5674)));
}

/// Título de las pantallas secundarias.
fn banner(p: &mut Ui, text: &str, color: Color) {
    p.spawn(centered(at(140.0, 14.0, 1000.0, 70.0)))
        .with_children(|p| stroked(p, text, Stroke::title(48.0, color)));
}

/// Sala: el QR en grande y quién ha llegado.
fn room(p: &mut Ui, qr: Option<Handle<Image>>, d: &mut Data) {
    banner(p, "¿Quién juega hoy?", INK);
    window(p, 60.0, 96.0, 700.0, 500.0, |p| {
        qr_code(p, 24.0, 24.0, 356.0, qr, d);
    });
    window(p, 780.0, 96.0, 440.0, 500.0, |p| {
        p.spawn(centered(at(0.0, 10.0, 434.0, 40.0))).with_children(|p| label(p, d.seats.summary(d.seats.humans()), 24.0, PLUM));
        for i in 0..MAX_PLAYERS {
            let seat = &d.seats.0[i];
            let (x, y) = (14.0 + (i % 4) as f32 * 102.0, 60.0 + (i / 4) as f32 * 176.0);
            p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(8.0), ..centered(at(x, y, 100.0, 168.0)) }).with_children(|p| {
                phone(p, 58.0, i, seat.online());
                let (text, c) = if seat.online() {
                    (seat.spec.name.clone(), hex(0x1b62c4))
                } else if d.seats.human(i) {
                    (format!("Tecla {}", KEYS[i].1), hex(0x1b62c4))
                } else {
                    ("Libre".into(), hex(0x69728f))
                };
                label(p, text, 20.0, c);
            });
        }
        p.spawn(centered(at(16.0, 420.0, 402.0, 60.0))).with_children(|p| paragraph(p, "¿Sin móvil? El jugador 1 usa el PC y el 2 pulsa la L.", 20.0, hex(0x555d7c), 400.0));
    });
    back_button(p, 60.0, 608.0, UiAction::Back);
    btn("Continuar", CORAL, UiAction::Goto(Screen::Avatars), at(900.0, 614.0, 320.0, 80.0)).size(33.0).round().spawn(p);
}

fn avatars(p: &mut Ui, d: &mut Data) {
    lobby_header(p, "Vuestros deportistas", "Elegid avatar");
    placards(p, d);
    back_button(p, 112.0, 600.0, UiAction::Back);
    btn("Cambiar avatar", TEAL, UiAction::Open(Overlay::PickAvatar(0)), at(300.0, 610.0, 270.0, 72.0)).size(27.0).round().spawn(p);
    btn("Estudio", VIOLET, UiAction::Goto(Screen::Studio), at(586.0, 610.0, 200.0, 72.0)).size(27.0).round().spawn(p);
    btn("¡A la isla!", CORAL, UiAction::Goto(Screen::Sports), at(836.0, 606.0, 306.0, 80.0)).size(33.0).round().spawn(p);
}

/// Los quince deportes y, debajo, todo lo demás.
fn sports(p: &mut Ui, d: &mut Data) {
    p.spawn(Node { align_items: AlignItems::Center, ..at(52.0, 8.0, 560.0, 56.0) }).with_children(|p| stroked(p, "¿A qué jugamos?", Stroke::title(42.0, INK)));
    p.spawn(Node { align_items: AlignItems::Center, justify_content: JustifyContent::End, ..at(620.0, 8.0, 490.0, 56.0) }).with_children(|p| label(p, d.seats.summary(d.seats.humans()), 22.0, PLUM));
    for (k, s) in Sport::ALL.into_iter().enumerate() {
        let def = s.def();
        let image = d.photos.activity(def.activities[0].id);
        let r = [52.0 + (k % 5) as f32 * 237.0, 70.0 + (k / 5) as f32 * 182.0, 228.0, 174.0];
        let level = best_skill(d, s);
        let badge = (level > 0.0).then(|| format!("{}", level.round()));
        card(p, r, def.title, def.color, image, badge.as_deref(), !def.activities.iter().any(|a| a.ready), UiAction::PickSport(s));
    }
    let row = [("Entrenamiento", MINT, UiAction::Goto(Screen::Training)), ("Perfiles", VIOLET, UiAction::Goto(Screen::Profile)), ("Récords", AMBER, UiAction::Goto(Screen::Records)), ("Opciones", SKY, UiAction::Goto(Screen::Options))];
    back_button(p, 52.0, 624.0, UiAction::Back);
    for (k, (text, c, a)) in row.into_iter().enumerate() {
        btn(text, c, a, at(222.0 + 254.0 * k as f32, 630.0, 242.0, 68.0)).size(26.0).round().spawn(p);
    }
}

/// Mayor habilidad en un deporte entre quienes están en la sala.
fn best_skill(d: &Data, s: Sport) -> f32 {
    (0..MAX_PLAYERS).filter(|i| d.seats.human(*i)).map(|i| d.progress.skill(&d.seats.0[i].spec.id, s)).fold(0.0, f32::max)
}

fn activities(p: &mut Ui, d: &mut Data) {
    let def = d.lobby.sport.def();
    lobby_header(p, def.title, "Elige actividad");
    p.spawn(centered(at(60.0, 122.0, 1160.0, 40.0))).with_children(|p| label(p, def.text, 26.0, INK));
    let n = def.activities.len() as f32;
    let (w, gap) = (360.0, 34.0);
    let left = (1280.0 - n * w - (n - 1.0) * gap) / 2.0;
    for (k, a) in def.activities.iter().enumerate() {
        let x = left + k as f32 * (w + gap);
        let image = d.photos.activity(a.id);
        card(p, [x, 176.0, w, 252.0], a.title, def.color, image, Some(&format!("{} min", a.minutes)), !a.ready, UiAction::PickActivity(a.id));
        p.spawn((Node { border: UiRect::all(px(1.5)), border_radius: BorderRadius::all(px(18.0)), ..at(x, 438.0, w, 160.0) }, well(alpha(Color::WHITE, 0.92)))).with_children(|p| {
            p.spawn(at(16.0, 10.0, w - 34.0, 110.0)).with_children(|p| paragraph(p, a.text, 20.0, INK, w - 36.0));
            p.spawn(at(16.0, 126.0, w - 34.0, 26.0)).with_children(|p| label(p, a.people(), 20.0, darken(def.color, 0.35)));
        });
    }
    back_button(p, 112.0, 612.0, UiAction::Back);
}

fn setup(p: &mut Ui, d: &mut Data) {
    let spec = d.lobby.activity.spec();
    let def = d.lobby.sport.def();
    lobby_header(p, spec.title, "Preparar la partida");
    let image = d.photos.activity(spec.id);
    window(p, 60.0, 130.0, 360.0, 450.0, |p| {
        p.spawn((Node { border_radius: BorderRadius::all(px(16.0)), ..at(12.0, 12.0, 330.0, 206.0) }, cover(image, 330.0, 206.0)));
        p.spawn(at(18.0, 228.0, 322.0, 150.0)).with_children(|p| paragraph(p, spec.text, 20.0, INK, 320.0));
        let best = d.records.best(spec.id).map_or("Récord: aún nadie".into(), |b| format!("Récord: {} {} · {}", decimal(b.value, spec.mark.digits), spec.mark.unit, b.name));
        p.spawn(at(18.0, 404.0, 322.0, 28.0)).with_children(|p| label(p, best, 20.0, darken(def.color, 0.35)));
    });
    let (least, most) = d.lobby.range(&d.seats);
    let cpu = d.lobby.players > d.lobby.people(&d.seats);
    let open = d.champion_open();
    window(p, 440.0, 130.0, 780.0, 450.0, |p| {
        let mut y = 10.0;
        let rows = 2 + usize::from(least < most) + usize::from(!spec.options.list.is_empty());
        let step = 436.0 / rows.max(3) as f32;
        let mut row = |p: &mut Ui, title: &str, options: Vec<(String, bool, bool, UiAction)>| {
            p.spawn(at(28.0, y, 720.0, 32.0)).with_children(|p| label(p, title, 24.0, INK));
            let n = options.len() as f32;
            let w = (718.0 - (n - 1.0) * 14.0) / n;
            for (i, (text, on, enabled, action)) in options.into_iter().enumerate() {
                let size = (w * 1.55 / text.chars().count() as f32).min(24.0);
                btn(text, if on { CORAL } else { TEAL }, action, at(28.0 + i as f32 * (w + 14.0), y + 36.0, w, (step - 48.0).min(64.0))).size(size).selected(on).enabled(enabled).round().spawn(p);
            }
            y += step;
        };
        if least < most {
            row(p, "Participantes", (1..=most.max(2)).map(|n| (n.to_string(), n == d.lobby.players, (least..=most).contains(&n), UiAction::SetPlayers(n))).collect());
        }
        if !spec.options.list.is_empty() {
            row(p, spec.options.title, spec.options.list.iter().enumerate().map(|(k, t)| (t.to_string(), k == d.lobby.option, true, UiAction::SetOption(k))).collect());
        }
        let mut levels: Vec<_> = Difficulty::ALL.map(|x| (x.label().to_string(), d.lobby.difficulty == x && !(open && d.prefs.champion), cpu, UiAction::SetDifficulty(x))).into();
        if open {
            levels.push((def.champion.name.into(), d.prefs.champion, true, UiAction::SetChampion(!d.prefs.champion)));
        }
        row(p, if cpu { "Nivel de la CPU" } else { "Nivel de la CPU (no juega ninguna)" }, levels);
        row(p, "Momento del día", Daytime::ALL.map(|t| (t.label().into(), d.lobby.daytime == t, true, UiAction::SetDaytime(t))).into());
    });
    summary(p, d, 300.0, 616.0, 500.0);
    back_button(p, 112.0, 606.0, UiAction::Back);
    btn("¡A jugar!", CORAL, UiAction::Start, at(876.0, 600.0, 306.0, 88.0)).size(35.0).round().spawn(p);
}

/// Color y nombre de cada medalla.
pub const MEDALS: [(Color, &str); 5] = [(hex(0xaab2c8), "Sin medalla"), (hex(0xc9824a), "Bronce"), (hex(0xaeb9cc), "Plata"), (hex(0xf3b821), "Oro"), (hex(0x6fd6e6), "Platino")];

fn training(p: &mut Ui, d: &mut Data) {
    banner(p, "Entrenamiento", INK);
    let who = d.seats.0[0].spec.clone();
    for (k, drill) in Drill::ALL.into_iter().enumerate() {
        let info = drill.info();
        let def = info.activity.sport().def();
        let (cx, cy) = ((k / 3) as f32, (k % 3) as f32);
        let x = 52.0 + cx * 237.0;
        if k % 3 == 0 {
            p.spawn((Node { border_radius: BorderRadius::MAX, ..centered(at(x, 94.0, 228.0, 38.0)) }, jelly(def.color))).with_children(|p| stroked(p, def.title, Stroke::light(22.0, darken(def.color, 0.5))));
        }
        let medal = d.progress.of(&who.id).and_then(|m| m.medals.get(info.slug)).copied().unwrap_or(0).min(4) as usize;
        p.spawn((
            Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(18.0)), ..at(x, 142.0 + cy * 156.0, 228.0, 148.0) },
            pearl(1.0),
            BorderColor::all(Color::WHITE),
            bevel(false),
            raised(def.color, 0.7),
            springy(UiAction::PickDrill(drill)),
        ))
        .with_children(|p| {
            p.spawn(at(12.0, 8.0, 200.0, 26.0)).with_children(|p| label(p, info.title, 21.0, INK));
            p.spawn(at(12.0, 36.0, 200.0, 70.0)).with_children(|p| paragraph(p, info.text, 20.0, hex(0x555d7c), 200.0));
            p.spawn(Node { column_gap: px(8.0), align_items: AlignItems::Center, ..at(12.0, 110.0, 200.0, 28.0) }).with_children(|p| {
                p.spawn((Node { width: px(24.0), height: px(24.0), border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, ..default() }, jelly(MEDALS[medal].0), BorderColor::all(Color::WHITE)));
                label(p, if info.ready { MEDALS[medal].1 } else { "Próximamente" }, 20.0, INK);
            });
            glint(p, 15.0);
        });
    }
    back_button(p, 52.0, 624.0, UiAction::Back);
    p.spawn(centered(at(230.0, 630.0, 960.0, 60.0))).with_children(|p| label(p, format!("Entrena {}: las medallas son suyas.", who.name), 24.0, PLUM));
}

/// Perfiles que se pueden mirar: las personas de la sala.
fn people_here(seats: &Seats) -> Vec<usize> {
    (0..MAX_PLAYERS).filter(|i| seats.human(*i)).collect()
}

fn profile(p: &mut Ui, d: &mut Data) {
    let who = people_here(&d.seats);
    let seat = who[d.prefs.page % who.len()];
    let spec = d.seats.0[seat].spec.clone();
    let me = d.progress.of(&spec.id).cloned().unwrap_or_default();
    banner(p, &spec.name, INK);
    let face = d.photos.portrait(&spec);
    window(p, 52.0, 96.0, 330.0, 510.0, |p| {
        p.spawn(at(62.0, 18.0, 200.0, 200.0)).with_children(|p| portrait(p, 200.0, PLAYER_COLORS[seat], face));
        let done = me.badges.len();
        for (k, (a, b)) in [("Partidas", me.played.to_string()), ("Victorias", me.won.to_string()), ("Insignias", format!("{done} de 120")), ("Rincones de la isla", format!("{} de 80", me.sights.len()))].into_iter().enumerate() {
            let y = 236.0 + 64.0 * k as f32;
            p.spawn((Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, padding: UiRect::horizontal(px(14.0)), border: UiRect::all(px(1.5)), border_radius: BorderRadius::all(px(14.0)), ..at(16.0, y, 292.0, 54.0) }, well(hex(0xeef4fb)))).with_children(|p| {
                label(p, a, 20.0, hex(0x555d7c));
                label(p, b, 24.0, INK);
            });
        }
    });
    window(p, 400.0, 96.0, 828.0, 510.0, |p| {
        for (k, s) in Sport::ALL.into_iter().enumerate() {
            let def = s.def();
            let (x, y) = (20.0 + (k % 2) as f32 * 402.0, 12.0 + (k / 2) as f32 * 61.0);
            let v = me.skill(s);
            let got = def.activities.iter().flat_map(|a| (0..5).map(move |b| (a.id, b))).filter(|(a, b)| me.has(*a, *b)).count();
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..at(x, y, 384.0, 26.0) }).with_children(|p| {
                label(p, def.title, 20.0, INK);
                label(p, format!("{} · {got}/{} insignias", v.round(), def.activities.len() * 5), 20.0, darken(def.color, 0.35));
            });
            let c = match skill::rank(v) {
                skill::Rank::Legend => GOLD,
                skill::Rank::Pro | skill::Rank::Champion => CORAL,
                _ => def.color,
            };
            meter(p, [x, y + 28.0, 384.0, 22.0], v / skill::LEGEND, c);
        }
    });
    back_button(p, 52.0, 624.0, UiAction::Back);
    if who.len() > 1 {
        pager(p, 720.0, 640.0, d.prefs.page % who.len(), who.len(), INK);
    }
}

/// Insignias y marcas que caben en una página de récords.
const MARKS: usize = 12;

fn records(p: &mut Ui, d: &mut Data) {
    banner(p, "Récords de la casa", INK);
    let total = pages(Screen::Records, &d.seats);
    let page = d.prefs.page.min(total - 1);
    let badges: Vec<&crate::progress::Profile> = people_here(&d.seats).into_iter().filter_map(|i| d.progress.of(&d.seats.0[i].spec.id)).collect();
    for (i, id) in ActivityId::ALL.into_iter().skip(page * MARKS).take(MARKS).enumerate() {
        let (spec, def) = (id.spec(), id.sport().def());
        let (x, y) = (52.0 + (i % 2) as f32 * 594.0, 94.0 + (i / 2) as f32 * 86.0);
        p.spawn((
            Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(18.0)), ..at(x, y, 582.0, 78.0) },
            pearl(0.98),
            BorderColor::all(Color::WHITE),
            bevel(false),
            raised(def.color, 0.55),
        ))
        .with_children(|p| {
            p.spawn((Node { border_radius: BorderRadius::all(px(12.0)), ..at(8.0, 8.0, 10.0, 56.0) }, jelly(def.color)));
            p.spawn(at(30.0, 6.0, 330.0, 30.0)).with_children(|p| label(p, spec.title, 22.0, INK));
            // Cinco insignias: las que tiene alguien de la sala, encendidas.
            p.spawn(Node { column_gap: px(7.0), ..at(30.0, 40.0, 200.0, 26.0) }).with_children(|p| {
                for (b, badge) in spec.badges.iter().enumerate() {
                    let on = badges.iter().any(|q| q.has(id, b));
                    let c = if !on { hex(0xd3d9e8) } else if matches!(badge.test, Test::Champion) { GOLD } else if badge.secret() { VIOLET } else { TEAL };
                    p.spawn((Node { width: px(22.0), height: px(22.0), border: UiRect::all(px(2.0)), border_radius: BorderRadius::all(px(7.0)), ..default() }, BackgroundColor(c), BorderColor::all(Color::WHITE)));
                }
            });
            let (value, who) = match d.records.best(id) {
                Some(b) => (format!("{} {}", decimal(b.value, spec.mark.digits), spec.mark.unit), b.name.clone()),
                None => ("—".into(), "Sin récord".into()),
            };
            p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::End, ..at(300.0, 4.0, 262.0, 62.0) }).with_children(|p| {
                label(p, value, 26.0, CORAL);
                label(p, who, 20.0, hex(0x555d7c));
            });
        });
    }
    back_button(p, 52.0, 624.0, UiAction::Back);
    pager(p, 530.0, 640.0, page, total, INK);
}

/// Flechas para pasar de página, con el número en medio.
fn pager(p: &mut Ui, x: f32, y: f32, page: usize, pages: usize, ink: Color) {
    arrow_button(p, x, y, true, UiAction::Page(-1));
    p.spawn(centered(at(x + 50.0, y, 120.0, 46.0))).with_children(|p| label(p, format!("{} de {pages}", page + 1), 24.0, ink));
    arrow_button(p, x + 174.0, y, false, UiAction::Page(1));
}

/// Cuántas páginas tiene lo que se está viendo.
pub fn pages(screen: Screen, seats: &Seats) -> usize {
    match screen {
        Screen::Records => ActivityId::ALL.len().div_ceil(MARKS),
        Screen::Profile => people_here(seats).len(),
        _ => 1,
    }
}

fn options(p: &mut Ui, d: &mut Data) {
    banner(p, "Opciones", INK);
    window(p, 52.0, 100.0, 560.0, 500.0, |p| {
        p.spawn(centered(at(0.0, 10.0, 554.0, 40.0))).with_children(|p| label(p, "El juego", 28.0, PLUM));
        btn("Música y sonido", VIOLET, UiAction::Open(Overlay::Music), at(40.0, 66.0, 474.0, 84.0)).size(28.0).round().spawn(p);
        btn("Mandos / QR", SKY, UiAction::Open(Overlay::Qr), at(40.0, 168.0, 474.0, 84.0)).size(28.0).round().spawn(p);
        btn("Prueba de mando", TEAL, UiAction::Goto(Screen::PadTest), at(40.0, 270.0, 474.0, 84.0)).size(28.0).round().spawn(p);
        btn("Estudio de avatares", CORAL, UiAction::Goto(Screen::Studio), at(40.0, 372.0, 474.0, 84.0)).size(28.0).round().spawn(p);
    });
    window(p, 632.0, 100.0, 596.0, 500.0, |p| {
        p.spawn(centered(at(0.0, 10.0, 590.0, 40.0))).with_children(|p| label(p, "Sensibilidad de los gestos", 28.0, PLUM));
        for (k, i) in people_here(&d.seats).into_iter().enumerate() {
            let y = 60.0 + 53.0 * k as f32;
            let spec = &d.seats.0[i].spec;
            let v = d.settings.sensitivity(&spec.id);
            p.spawn(Node { align_items: AlignItems::Center, ..at(24.0, y, 210.0, 48.0) }).with_children(|p| label(p, spec.name.clone(), 23.0, darken(PLAYER_COLORS[i], 0.25)));
            btn("−", PLAYER_COLORS[i], UiAction::Sensitivity(i, -1), at(236.0, y, 56.0, 48.0)).size(30.0).round().enabled(v > crate::music::SENSITIVITY.0).spawn(p);
            let (lo, hi) = crate::music::SENSITIVITY;
            meter(p, [304.0, y + 12.0, 130.0, 24.0], (v - lo) / (hi - lo), PLAYER_COLORS[i]);
            btn("+", PLAYER_COLORS[i], UiAction::Sensitivity(i, 1), at(446.0, y, 56.0, 48.0)).size(30.0).round().enabled(v < hi).spawn(p);
            p.spawn(Node { align_items: AlignItems::Center, ..at(514.0, y, 70.0, 48.0) }).with_children(|p| label(p, format!("{} %", (v * 100.0).round()), 20.0, INK));
        }
    });
    back_button(p, 52.0, 624.0, UiAction::Back);
    p.spawn(centered(at(230.0, 624.0, 998.0, 70.0))).with_children(|p| paragraph(p, "Si el juego no nota tus golpes, sube la sensibilidad. Si salta con cualquier gesto, bájala.", 22.0, INK, 980.0));
}

/// Qué llega de cada móvil: así se sabe dónde está el fallo.
fn pad_test(p: &mut Ui, d: &mut Data) {
    banner(p, "Prueba de mando", INK);
    let here: Vec<usize> = (0..MAX_PLAYERS).filter(|i| d.seats.0[*i].online()).collect();
    if here.is_empty() {
        window(p, 290.0, 220.0, 700.0, 240.0, |p| {
            p.spawn(at(40.0, 40.0, 620.0, 90.0)).with_children(|p| paragraph(p, "No hay ningún móvil conectado. Escanea el QR con el modo de sensores.", 27.0, INK, 610.0));
            btn("Mostrar QR", SKY, UiAction::Open(Overlay::Qr), at(210.0, 146.0, 270.0, 66.0)).size(27.0).round().spawn(p);
        });
    }
    for (k, i) in here.iter().take(MAX_PLAYERS).enumerate() {
        let (x, y) = (52.0 + (k % 4) as f32 * 297.0, 100.0 + (k / 4) as f32 * 256.0);
        let s = d.trackers.0[*i].signal;
        let live = d.trackers.live(*i);
        window(p, x, y, 286.0, 246.0, |p| {
            p.spawn(centered(at(0.0, 8.0, 280.0, 34.0))).with_children(|p| label(p, d.seats.0[*i].spec.name.clone(), 25.0, darken(PLAYER_COLORS[*i], 0.25)));
            let rows = [
                ("Sensores", if live { "llegan".to_string() } else { "no llegan".into() }),
                ("Muestras", format!("{} por segundo", s.rate.round())),
                ("Giro", format!("{} rad/s", decimal(s.spin.length(), 1))),
                ("Centrado", if s.centered { "sí".into() } else { "aún no".into() }),
            ];
            for (r, (a, b)) in rows.into_iter().enumerate() {
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..at(18.0, 50.0 + 38.0 * r as f32, 244.0, 34.0) }).with_children(|p| {
                    label(p, a, 20.0, hex(0x555d7c));
                    label(p, b, 20.0, if r == 0 { if live { hex(0x14805c) } else { hex(0xc0303a) } } else { INK });
                });
            }
            meter(p, [18.0, 208.0, 244.0, 22.0], s.spin.length() / 14.0, PLAYER_COLORS[*i]);
        });
    }
    back_button(p, 52.0, 624.0, UiAction::Back);
}

fn arrow_button(p: &mut Ui, x: f32, y: f32, left: bool, action: UiAction) {
    let s = 42.0;
    p.spawn((
        Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::MAX, ..at(x, y, s, s) },
        vertical(Color::WHITE, hex(0xc6d0ea)),
        BorderColor::all(Color::WHITE),
        bevel(false),
        raised(VIOLET, 0.6),
        springy(action),
    ))
    .with_children(|p| {
        reflect(p, BorderRadius::MAX, percent(46.0), 1.0);
        let side = if left { -1.0 } else { 1.0 };
        for up in [-1.0f32, 1.0] {
            p.spawn((
                Node { border_radius: BorderRadius::MAX, ..at(10.0 + side * 0.5, 15.5 + up * 4.6, 16.0, 5.0) },
                BackgroundColor(PLUM),
                UiTransform::from_rotation(Rot2::radians(side * -up * 0.78)),
            ));
        }
    });
}

fn studio(p: &mut Ui, d: &mut Data) {
    banner(p, "Estudio de Avatares", INK);
    // Izquierda: biblioteca.
    let draft = d.studio.draft.clone();
    window(p, 40.0, 100.0, 340.0, 440.0, |p| {
        p.spawn(centered(at(0.0, 6.0, 334.0, 40.0))).with_children(|p| label(p, "Tus avatares", 24.0, PLUM));
        let list = d.library.avatars.clone();
        let cols = if list.len() <= 12 { 3 } else if list.len() <= 20 { 4 } else { 6 };
        let w = 312.0 / cols as f32 - 6.0;
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(6.0), row_gap: px(6.0), align_content: AlignContent::Start, ..at(13.0, 48.0, 314.0, 380.0) })
            .with_children(|p| {
                for a in list.iter().rev().take(cols * (376.0 / (w + 6.0)) as usize) {
                    avatar_tile(p, a, w, a.id == draft.id, UiAction::StudioPick(a.id.clone()), d);
                }
            });
    });
    // Derecha: el sexo, con sus dos botones, y debajo los demás rasgos.
    window(p, 860.0, 72.0, 384.0, 636.0, |p| {
        p.spawn(centered(at(12.0, 5.0, 354.0, 18.0))).with_children(|p| label(p, Field::Body.label(), 15.0, hex(0x6d7492)));
        for (k, name) in BODY_NAMES.into_iter().enumerate() {
            let on = draft.body as usize == k;
            let color = if !on { hex(0xaab2cc) } else if k == 0 { SKY } else { PINK };
            btn(name, color, UiAction::StudioSet(Field::Body, k as u8), at(12.0 + 181.0 * k as f32, 25.0, 173.0, 46.0)).size(24.0).round().selected(on).spawn(p);
        }
        for (i, f) in Field::ALL.into_iter().filter(|f| *f != Field::Body).enumerate() {
            let y = 80.0 + i as f32 * 42.2;
            for (x, left) in [(12.0, true), (318.0, false)] {
                p.spawn((at(x, y - 1.0, 42.0, 42.0), UiTransform::from_scale(Vec2::splat(0.86)))).with_children(|p| arrow_button(p, 0.0, 0.0, left, UiAction::StudioStep(f, if left { -1 } else { 1 })));
            }
            let v = draft.field(f) as usize;
            p.spawn(Node { flex_direction: FlexDirection::Column, ..centered(at(62.0, y, 252.0, 40.0)) }).with_children(|p| {
                label(p, f.label(), 13.0, hex(0x6d7492));
                if let Some(c) = f.palette() {
                    p.spawn(Node { column_gap: px(3.0), align_items: AlignItems::Center, height: px(24.0), ..default() }).with_children(|p| {
                        for (k, col) in c.iter().enumerate() {
                            let s = if k == v { 23.0 } else { 14.0 };
                            p.spawn((
                                Node { width: px(s), height: px(s), border: UiRect::all(px(if k == v { 3.0 } else { 1.0 })), border_radius: BorderRadius::MAX, ..default() },
                                BackgroundColor(hex(*col)),
                                BorderColor::all(if k == v { PINK } else { hex(0xd5d9e8) }),
                            ));
                        }
                    });
                } else if let Some(n) = f.names() {
                    label(p, n[v], 20.0, INK);
                }
            });
        }
    });
    // Centro: nombre bajo el avatar.
    let shown = if d.studio.naming { format!("{}|", draft.name) } else { draft.name.clone() };
    btn(shown, if d.studio.naming { PINK } else { SKY }, UiAction::StudioName, at(470.0, 560.0, 300.0, 58.0)).size(29.0).round().selected(d.studio.naming).spawn(p);
    let hint = if d.studio.naming { "Escribe el nombre y pulsa Intro" } else if d.studio.message.is_empty() { "Pulsa el nombre para cambiarlo" } else { d.studio.message };
    p.spawn(centered(at(420.0, 620.0, 400.0, 26.0))).with_children(|p| label(p, hint, 17.0, hex(0x555d7c)));
    btn("Nuevo", VIOLET, UiAction::StudioNew, at(172.0, 556.0, 100.0, 50.0)).size(20.0).round().spawn(p);
    btn("Al azar", GOLD, UiAction::StudioRandom, at(280.0, 556.0, 106.0, 50.0)).size(20.0).round().spawn(p);
    let own = !draft.id.starts_with("pre-") && d.library.avatars.iter().any(|a| a.id == draft.id);
    btn("Borrar", GREY, UiAction::StudioDelete, at(172.0, 616.0, 214.0, 46.0)).size(20.0).round().enabled(own).spawn(p);
    btn("Guardar", MINT, UiAction::StudioSave, at(520.0, 650.0, 200.0, 58.0)).size(28.0).round().spawn(p);
    back_button(p, 44.0, 552.0, UiAction::Back);
}

/// Quién juega, de un vistazo: tantos móviles y tantas CPU.
fn summary(p: &mut Ui, d: &Data, x: f32, y: f32, w: f32) {
    let total = d.lobby.players;
    let people = d.lobby.people(&d.seats);
    p.spawn((
        Node { border: UiRect::all(px(RIM)), border_radius: BorderRadius::MAX, column_gap: px(9.0), ..centered(at(x, y, w, 50.0)) },
        BackgroundColor(alpha(Color::WHITE, 0.92)),
        BorderColor::all(Color::WHITE),
        soft_shadow(0.25),
    ))
    .with_children(|p| {
        for i in 0..total {
            if d.seats.human(i) && i < people { phone(p, 17.0, i, true) } else { robot(p, 25.0, hex(0x8f93a8)) }
        }
        label(p, d.seats.summary(total), if people > 4 { 20.0 } else { 22.0 }, PLUM);
    });
}

/// Placas con nombre y color delante de cada pedestal.
fn placards(p: &mut Ui, d: &mut Data) {
    let total = d.seats.span();
    let w = if total > 5 { 138.0 } else { 190.0 };
    for (i, spot) in pedestal_spots(total).into_iter().enumerate() {
        let seat = &d.seats.0[i];
        let human = d.seats.human(i);
        let color = if human { PLAYER_COLORS[i] } else { hex(0x8f93a8) };
        let info = match (human, seat.online()) {
            (true, false) => format!("J{} · {}", i + 1, KEYS[i].1),
            _ => d.seats.label(i),
        };
        // Los rótulos viven en coordenadas de mundo: fuera del lienzo centrado.
        let mut e = p.spawn((
            Node { position_type: PositionType::Absolute, width: px(w), height: px(72.0), border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(16.0)), ..default() },
            vertical(Color::WHITE, hex(0xdde4f6)),
            BorderColor::all(Color::WHITE),
            bevel(false),
            raised(color, 0.8),
            WorldLabel::point(spot + Vec3::new(-0.055 * spot.x, if total > 5 { 0.2 } else { 0.42 }, 0.8)),
            Visibility::Hidden,
            Spring::default(),
            Outline::new(px(4.0), px(1.0), Color::NONE),
        ));
        e.insert((Focusable::new(UiAction::Open(Overlay::PickAvatar(i))), Interaction::None));
        let name = seat.spec.name.clone();
        let ready = seat.ready && seat.online();
        e.with_children(|p| {
            p.spawn((
                Node { border_radius: BorderRadius::px(13.0, 13.0, 0.0, 0.0), ..centered(at(0.0, 0.0, w - 6.0, 40.0)) },
                jelly(color),
            ))
            .with_children(|p| {
                reflect(p, BorderRadius::px(11.0, 11.0, 8.0, 8.0), percent(46.0), 0.7);
                let size = (w * 1.5 / name.chars().count().max(6) as f32).min(26.0);
                stroked(p, &name, Stroke::light(size, darken(color, 0.5)));
            });
            p.spawn(Node { column_gap: px(7.0), ..centered(at(0.0, 40.0, w - 6.0, 26.0)) }).with_children(|p| {
                if human { phone(p, 12.0, i, seat.online()) } else { robot(p, 19.0, color) }
                label(p, info, 17.0, INK);
            });
            if ready {
                check(p, w - 22.0, -16.0, 36.0);
            }
        });
    }
}

