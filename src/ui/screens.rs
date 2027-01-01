//! Pantallas de menú y de sala.

use bevy::prelude::*;

use super::anim::Bob;
use super::icons::Icon;
use super::nav::{Focusable, Spring};
use super::overlays::{avatar_tile, qr_code};
use super::scenery::pedestal_spots;
use super::widgets::*;
use super::world::WorldLabel;
use super::{Data, UiAction, padtest, people};
use crate::avatar::Field;
use crate::avatar::spec::BODY_NAMES;
use crate::catalog::Sport;
use crate::geo::*;
use crate::input::KEYS;
use crate::music::Choice;
use crate::play::decimal;
use crate::progress::skill;
use crate::state::*;
use crate::tour::{LENGTHS, Tour};

pub fn draw(p: &mut Ui, screen: Screen, qr: Option<Handle<Image>>, d: &mut Data) {
    match screen {
        Screen::Title => title(p, d),
        Screen::Room => room(p, qr, d),
        Screen::Avatars => avatars(p, d),
        Screen::Sports => sports(p, d),
        Screen::Activities => activities(p, d),
        Screen::Setup => setup(p, d),
        Screen::Tour => tour(p, d),
        Screen::Training => people::training(p, d),
        Screen::Fitness => people::fitness(p, d),
        Screen::Profile => people::profile(p, d),
        Screen::Records => people::records(p, d),
        Screen::Options => options(p, d),
        Screen::PadTest => padtest::draw(p, d),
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
    logo(p, 260.0, 56.0, 1.0);
    // Los quince deportes, flotando en fila al pie: arriba, los lados son de los deportistas.
    for (k, s) in Sport::ALL.into_iter().enumerate() {
        let image = d.photos.icon(Icon::Sport(s));
        p.spawn((at(133.0 + 69.0 * k as f32, 592.0, 54.0, 54.0), Bob { height: 6.0, phase: k as f32 * 0.7 })).with_children(|p| {
            p.spawn((at(0.0, 0.0, 54.0, 54.0), Spring::default())).with_children(|p| medallion(p, 0.0, 0.0, 54.0, image, s.def().color));
        });
    }
    p.spawn((
        Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::MAX, ..centered(at(340.0, 424.0, 600.0, 76.0)) },
        jelly(CORAL),
        BorderColor::all(Color::WHITE),
        bevel(false),
        raised(CORAL, 1.0),
        springy(UiAction::Goto(Screen::Room)),
    ))
    .with_children(|p| {
        reflect(p, BorderRadius::MAX, percent(47.0), 0.7);
        stroked(p, "Pulsa Espacio para empezar", Stroke::light(33.0, darken(CORAL, 0.55)));
        glint(p, 35.0);
    });
    let image = d.photos.icon(Icon::Phone);
    btn(phones_label(d), LAGOON, UiAction::Open(Overlay::Qr), at(480.0, 516.0, 320.0, 56.0)).size(24.0).round().icon(image).spawn(p);
    btn("Salir", GREY, UiAction::Open(Overlay::Quit), at(816.0, 516.0, 124.0, 56.0)).size(24.0).round().spawn(p);
    if let Some(log) = d.crashed.as_ref().map(|c| c.0.clone()) {
        let (text, size) = fit(&format!("La última vez el juego no se cerró bien. El registro es {log}"), 1180.0, 20.0);
        note(p, [30.0, 12.0, 1220.0, 36.0], &text, size);
    }
    note(p, [370.0, 670.0, 540.0, 36.0], &format!("v{} · Software libre, licencia MIT", env!("CARGO_PKG_VERSION")), 20.0);
}

/// Sala: el QR en grande y quién ha llegado.
fn room(p: &mut Ui, qr: Option<Handle<Image>>, d: &mut Data) {
    header(p, &mut d.photos, Icon::Phone, "¿Quién juega hoy?", &d.seats.summary(d.seats.humans()));
    window(p, 52.0, 114.0, 756.0, 498.0, |p| qr_code(p, 22.0, 20.0, 396.0, qr, d));
    window(p, 824.0, 114.0, 404.0, 498.0, |p| {
        for i in 0..MAX_PLAYERS {
            seat(p, 10.0, 9.0 + 60.0 * i as f32, 378.0, i, d);
        }
    });
    back(p);
    note(p, [230.0, 640.0, 640.0, 58.0], "¿Sin móvil? El jugador 1 usa el PC y el 2 pulsa la L.", 22.0);
    btn("Continuar", CORAL, UiAction::Goto(Screen::Avatars), at(904.0, 628.0, 324.0, 78.0)).size(34.0).round().spawn(p);
}

/// Un asiento de la sala: su color, su nombre y cómo le va al móvil.
fn seat(p: &mut Ui, x: f32, y: f32, w: f32, i: usize, d: &mut Data) {
    let s = d.seats.0[i].clone();
    let (c, human) = (PLAYER_COLORS[i], d.seats.human(i));
    let lost = s.phone.as_ref().is_some_and(|q| q.conn.is_none());
    let (state, icon, ink) = match () {
        _ if s.online() && lost => ("Se ha cortado…".to_string(), Icon::Wifi, CORAL),
        _ if s.online() && s.ready => (if d.touch.0[i] { "¡Listo! Sin sensores" } else { "¡Listo!" }.into(), Icon::Check, MINT),
        _ if s.online() && d.trackers.live(i) => ("Con sensores".into(), Icon::Waves, TEAL),
        _ if d.touch.0[i] => ("Táctil, sin sensores".into(), Icon::Hand, SKY),
        _ if s.online() => ("Conectado".into(), Icon::Phone, TEAL),
        _ if human => (format!("En el PC, tecla {}", KEYS[i].1), Icon::Person, AMBER),
        _ => ("Libre: escanea el QR".into(), Icon::Phone, GREY),
    };
    let image = d.photos.icon(icon);
    let face = human.then(|| d.photos.portrait(&s.spec));
    p.spawn((
        Node { border: UiRect::all(px(1.5)), border_radius: BorderRadius::all(px(17.0)), ..at(x, y, w, 55.0) },
        well(if human { mix(c, Color::WHITE, 0.82) } else { hex(0xeef2f8) }),
    ))
    .with_children(|p| {
        p.spawn(at(8.0, 3.0, 46.0, 46.0)).with_children(|p| match face {
            Some(face) => portrait(p, 46.0, c, face),
            None => { p.spawn((Node { border: UiRect::all(px(3.0)), border_radius: BorderRadius::MAX, ..centered(at(0.0, 0.0, 46.0, 46.0)) }, BorderColor::all(hex(0xc3cbdc)))).with_children(|p| label(p, (i + 1).to_string(), 24.0, hex(0x8b94ab))); }
        });
        if human {
            line(p, [64.0, 1.0, w - 128.0, 27.0], &s.spec.name, 23.0, darken(c, 0.3), JustifyContent::Start);
            line(p, [64.0, 25.0, w - 118.0, 25.0], &state, 20.0, hex(0x4a5878), JustifyContent::Start);
        } else {
            line(p, [64.0, 0.0, w - 128.0, 51.0], &state, 20.0, hex(0x69728f), JustifyContent::Start);
        }
        p.spawn(at(w - 54.0, 6.0, 40.0, 40.0)).with_children(|p| glyph(p, 40.0, image, if human { ink } else { hex(0xb6bfd2) }));
    });
}

fn avatars(p: &mut Ui, d: &mut Data) {
    header(p, &mut d.photos, Icon::Person, "Vuestros deportistas", "Elegid avatar");
    placards(p, d);
    back(p);
    let (change, brush) = (d.photos.icon(Icon::Person), d.photos.icon(Icon::Brush));
    btn("Cambiar avatar", TEAL, UiAction::Open(Overlay::PickAvatar(0)), at(236.0, 636.0, 300.0, 66.0)).size(26.0).round().icon(change).spawn(p);
    btn("Estudio", SKY, UiAction::Goto(Screen::Studio), at(552.0, 636.0, 220.0, 66.0)).size(26.0).round().icon(brush).spawn(p);
    btn("¡A la isla!", CORAL, UiAction::Goto(Screen::Sports), at(904.0, 628.0, 324.0, 78.0)).size(34.0).round().spawn(p);
}

/// Los quince deportes y, debajo, todo lo demás.
fn sports(p: &mut Ui, d: &mut Data) {
    header(p, &mut d.photos, Icon::Trophy, "¿A qué jugamos?", &d.seats.summary(d.seats.humans()));
    for (k, s) in Sport::ALL.into_iter().enumerate() {
        let def = s.def();
        let (image, icon) = (d.photos.activity(def.activities[0].id), d.photos.icon(Icon::Sport(s)));
        let r = [52.0 + (k % 5) as f32 * 237.0, 112.0 + (k / 5) as f32 * 171.0, 228.0, 162.0];
        let level = best_skill(d, s);
        let badge = (level > 0.0).then(|| format!("{}", level.round()));
        card(p, r, def.title, def.color, image, Some(icon), badge.as_deref(), !def.activities.iter().any(|a| a.ready), UiAction::PickSport(s));
    }
    let cup = d.photos.icon(Icon::Trophy);
    btn("Tarde en la isla", CORAL, UiAction::Goto(Screen::Tour), at(222.0, 632.0, 286.0, 74.0)).size(26.0).round().icon(cup).spawn(p);
    let row = [
        ("Entrenar", Icon::Dumbbell, MINT, UiAction::Goto(Screen::Training)),
        ("Perfiles", Icon::Chart, SKY, UiAction::Goto(Screen::Profile)),
        ("Récords", Icon::Medal, AMBER, UiAction::Goto(Screen::Records)),
        ("Opciones", Icon::Gear, LAGOON, UiAction::Goto(Screen::Options)),
    ];
    back(p);
    for (k, (text, icon, c, a)) in row.into_iter().enumerate() {
        let image = d.photos.icon(icon);
        btn(text, c, a, at(517.0 + 180.0 * k as f32, 636.0, 171.0, 66.0)).size(22.0).round().icon(image).spawn(p);
    }
}

/// Mayor habilidad en un deporte entre quienes están en la sala.
fn best_skill(d: &Data, s: Sport) -> f32 {
    (0..MAX_PLAYERS).filter(|i| d.seats.human(*i)).map(|i| d.progress.skill(&d.seats.0[i].spec.id, s)).fold(0.0, f32::max)
}

/// «Tarde en la isla»: a la izquierda, el programa; a la derecha, cuántos sois y los deportes.
fn tour(p: &mut Ui, d: &mut Data) {
    let t = d.tour.clone();
    let people = d.seats.humans();
    header(p, &mut d.photos, Icon::Trophy, "Tarde en la isla", &d.seats.summary(t.players.max(people)));
    window(p, 52.0, 114.0, 404.0, 498.0, |p| {
        line(p, [0.0, 8.0, 398.0, 36.0], "El programa", 27.0, darken(LAGOON, 0.35), JustifyContent::Center);
        for (k, id) in t.stops.iter().enumerate() {
            let (def, on) = (id.sport().def(), k == t.cursor);
            let icon = d.photos.icon(Icon::Sport(id.sport()));
            p.spawn((
                Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(17.0)), ..at(12.0, 48.0 + 62.5 * k as f32, 374.0, 57.0) },
                if on { vertical(hex(0xfff6d2), hex(0xffd873)) } else { vertical(Color::WHITE, mix(def.color, Color::WHITE, 0.84)) },
                BorderColor::all(Color::WHITE),
                bevel(on),
                raised(if on { GOLD } else { def.color }, 0.6),
                springy(UiAction::TourSlot(k)),
            ))
            .with_children(|p| {
                line(p, [2.0, 0.0, 34.0, 51.0], &(k + 1).to_string(), 26.0, hex(0x56607c), JustifyContent::Center);
                medallion(p, 38.0, 4.0, 43.0, icon, def.color);
                // Lo que se va a jugar; el deporte ya lo dice el icono.
                let text = if def.activities.len() > 1 { id.spec().title } else { def.title };
                line(p, [92.0, 0.0, 268.0, 51.0], text, 21.0, INK, JustifyContent::Start);
                glint(p, 14.0);
            });
        }
    });
    window(p, 472.0, 114.0, 756.0, 498.0, |p| {
        let ink = darken(LAGOON, 0.35);
        let (least, most) = Tour::range(people);
        line(p, [20.0, 8.0, 220.0, 32.0], "Pruebas", 24.0, ink, JustifyContent::Start);
        for (k, n) in LENGTHS.into_iter().enumerate() {
            let on = t.stops.len() == n;
            btn(n.to_string(), if on { CORAL } else { TEAL }, UiAction::TourLength(n), at(18.0 + 68.0 * k as f32, 42.0, 62.0, 50.0)).size(25.0).round().selected(on).spawn(p);
        }
        line(p, [246.0, 8.0, 480.0, 32.0], "Participantes", 24.0, ink, JustifyContent::Start);
        for n in 2..=most {
            let on = t.players == n;
            btn(n.to_string(), if on { CORAL } else { TEAL }, UiAction::TourPlayers(n), at(244.0 + 70.0 * (n - 2) as f32, 42.0, 64.0, 50.0)).size(25.0).round().selected(on).enabled(n >= least).spawn(p);
        }
        line(p, [20.0, 98.0, 700.0, 32.0], &format!("¿Qué toca en la prueba {}?", t.cursor + 1), 24.0, ink, JustifyContent::Start);
        for (k, s) in Sport::ALL.into_iter().enumerate() {
            let (def, on) = (s.def(), t.stops.get(t.cursor).is_some_and(|a| a.sport() == s));
            let fits = !t.offers(s, people).is_empty();
            let icon = d.photos.icon(Icon::Sport(s));
            let (x, y) = (16.0 + (k % 5) as f32 * 144.0, 134.0 + (k / 5) as f32 * 92.0);
            let mut tile = p.spawn((
                Node { border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(17.0)), ..at(x, y, 137.0, 86.0) },
                if on { vertical(hex(0xfff6d2), hex(0xffd873)) } else { vertical(Color::WHITE, mix(if fits { def.color } else { GREY }, Color::WHITE, 0.8)) },
                BorderColor::all(Color::WHITE),
                bevel(on),
                raised(if fits { def.color } else { GREY }, 0.6),
            ));
            // Donde no cabe toda la gente no se puede elegir.
            if fits {
                tile.insert(springy(UiAction::TourSport(s)));
            }
            tile.with_children(|p| {
                let ink = if fits { INK } else { hex(0x8b94ab) };
                // Los nombres largos, en dos líneas enteras.
                let (first, rest) = if breadth(def.title, 20.0) > 127.0 { def.title.split_once(' ').unwrap_or((def.title, "")) } else { (def.title, "") };
                let size = if rest.is_empty() { 42.0 } else { 32.0 };
                medallion(p, 66.0 - size * 0.5, 2.0, size, icon, if fits { def.color } else { GREY });
                line(p, [2.0, if rest.is_empty() { 47.0 } else { 34.0 }, 127.0, if rest.is_empty() { 32.0 } else { 23.0 }], first, 20.0, ink, JustifyContent::Center);
                line(p, [2.0, 55.0, 127.0, 23.0], rest, 20.0, ink, JustifyContent::Center);
                glint(p, 14.0);
            });
        }
        let cpu = t.players > people;
        line(p, [20.0, 424.0, 176.0, 52.0], "Nivel de la CPU", 22.0, if cpu { ink } else { GREY }, JustifyContent::Start);
        for (k, x) in Difficulty::ALL.into_iter().enumerate() {
            let on = d.lobby.difficulty == x;
            btn(x.label(), if on { CORAL } else { TEAL }, UiAction::SetDifficulty(x), at(204.0 + 178.0 * k as f32, 424.0, 170.0, 52.0)).size(22.0).round().selected(on).enabled(cpu).spawn(p);
        }
    });
    back(p);
    let dice = d.photos.icon(Icon::Star);
    btn("Al azar", SKY, UiAction::TourShuffle, at(222.0, 636.0, 196.0, 66.0)).size(26.0).round().icon(dice).spawn(p);
    note(p, [434.0, 640.0, 454.0, 58.0], &format!("Unos {} minutos. Cada puesto suma puntos.", t.minutes()), 21.0);
    btn("¡Empezamos!", CORAL, UiAction::TourGo, at(904.0, 628.0, 324.0, 78.0)).size(33.0).round().spawn(p);
}

fn activities(p: &mut Ui, d: &mut Data) {
    let def = d.lobby.sport.def();
    header(p, &mut d.photos, Icon::Sport(d.lobby.sport), def.title, "Elegid actividad");
    note(p, [160.0, 116.0, 960.0, 44.0], def.text, 24.0);
    let n = def.activities.len() as f32;
    let (w, gap) = (374.0, 27.0);
    let left = (1280.0 - n * w - (n - 1.0) * gap) / 2.0;
    let (clock, person) = (d.photos.icon(Icon::Clock), d.photos.icon(Icon::Person));
    for (k, a) in def.activities.iter().enumerate() {
        let x = left + k as f32 * (w + gap);
        let image = d.photos.activity(a.id);
        card(p, [x, 172.0, w, 234.0], a.title, def.color, image, None, None, !a.ready, UiAction::PickActivity(a.id));
        window(p, x, 416.0, w, 198.0, |p| {
            p.spawn(at(18.0, 10.0, w - 42.0, 130.0)).with_children(|p| paragraph(p, a.text, 20.0, INK, w - 42.0));
            let ink = darken(def.color, 0.4);
            p.spawn((at(14.0, 150.0, w - 34.0, 1.5), BackgroundColor(hex(0xd3dbea))));
            p.spawn(Node { align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..at(16.0, 154.0, w - 38.0, 36.0) }).with_children(|p| {
                for (icon, text) in [(&person, a.people()), (&clock, format!("{} min", a.minutes))] {
                    p.spawn(Node { align_items: AlignItems::Center, column_gap: px(6.0), ..default() }).with_children(|p| {
                        glyph(p, 24.0, icon.clone(), ink);
                        label(p, text, 20.0, ink);
                    });
                }
            });
        });
    }
    back(p);
}

fn setup(p: &mut Ui, d: &mut Data) {
    let spec = d.lobby.activity.spec();
    let def = d.lobby.sport.def();
    header(p, &mut d.photos, Icon::Sport(d.lobby.sport), spec.title, "Preparar la partida");
    let image = d.photos.activity(spec.id);
    let (medal, crown) = (d.photos.icon(Icon::Medal), d.photos.icon(Icon::Crown));
    let (open, champion) = (d.champion_open(), d.champion_on());
    // Con la sala llena, o donde solo juega uno, no hay reto que anunciar.
    let fits = spec.champion_fits(d.lobby.people(&d.seats));
    window(p, 52.0, 114.0, 370.0, 498.0, |p| {
        p.spawn((Node { border_radius: BorderRadius::all(px(16.0)), ..at(12.0, 12.0, 340.0, 212.0) }, cover(image, 340.0, 212.0)));
        p.spawn(at(18.0, 234.0, 330.0, 130.0)).with_children(|p| paragraph(p, spec.text, 20.0, INK, 328.0));
        let best = d.records.best(spec.id).map_or("Récord: ¡estrénalo!".into(), |b| format!("{} {}, {}", decimal(b.value, spec.mark.digits), spec.mark.unit, b.name));
        let rival = if open { format!("{} te reta", def.champion.name) } else { format!("{}, desde {}", def.champion.name, skill::RIVAL) };
        for (k, (icon, c, text)) in [Some((medal, AMBER, best)), fits.then_some((crown, if open { CORAL } else { GREY }, rival))].into_iter().flatten().enumerate() {
            let y = 384.0 + 52.0 * k as f32;
            p.spawn((Node { border: UiRect::all(px(1.5)), border_radius: BorderRadius::all(px(14.0)), ..at(12.0, y, 340.0, 46.0) }, well(hex(0xeaf4f6)))).with_children(|p| {
                p.spawn(at(8.0, 6.0, 32.0, 32.0)).with_children(|p| glyph(p, 32.0, icon, c));
                line(p, [48.0, 0.0, 280.0, 43.0], &text, 20.0, INK, JustifyContent::Start);
            });
        }
    });
    let (least, most) = d.lobby.range(&d.seats);
    let cpu = d.lobby.players > d.lobby.people(&d.seats);
    let skies = [Icon::Sun, Icon::Sunset, Icon::Moon].map(|i| d.photos.icon(i));
    window(p, 438.0, 114.0, 790.0, 498.0, |p| {
        let mut y = 12.0;
        let rows = 2 + usize::from(least < most) + usize::from(!spec.options.list.is_empty());
        let step = 480.0 / rows.max(3) as f32;
        type Choice = (String, bool, bool, UiAction, Option<Handle<Image>>);
        let mut row = |p: &mut Ui, title: &str, options: Vec<Choice>| {
            p.spawn(at(28.0, y, 726.0, 32.0)).with_children(|p| label(p, title, 24.0, darken(LAGOON, 0.35)));
            let n = options.len() as f32;
            let w = (726.0 - (n - 1.0) * 12.0) / n;
            for (i, (text, on, enabled, action, icon)) in options.into_iter().enumerate() {
                let room = w - if icon.is_some() { 64.0 } else { 24.0 };
                let size = (24.0 * (room / breadth(&text, 24.0)).min(1.0)).max(18.0);
                let mut b = btn(text, if on { CORAL } else { TEAL }, action, at(28.0 + i as f32 * (w + 12.0), y + 35.0, w, (step - 48.0).min(66.0))).size(size).selected(on).enabled(enabled).round();
                b.icon = icon;
                b.spawn(p);
            }
            y += step;
        };
        if least < most {
            row(p, "Participantes", (1..=most.max(2)).map(|n| (n.to_string(), n == d.lobby.players, (least..=most).contains(&n), UiAction::SetPlayers(n), None)).collect());
        }
        if !spec.options.list.is_empty() {
            row(p, spec.options.title, spec.options.list.iter().enumerate().map(|(k, t)| (t.to_string(), k == d.lobby.option, true, UiAction::SetOption(k), None)).collect());
        }
        let mut levels: Vec<Choice> = Difficulty::ALL.map(|x| (x.label().to_string(), d.lobby.difficulty == x && !champion, cpu, UiAction::SetDifficulty(x), None)).into();
        if open {
            levels.push((def.champion.name.into(), champion, true, UiAction::SetChampion(!champion), None));
        }
        row(p, if cpu { "Nivel de la CPU" } else { "Nivel de la CPU (no juega ninguna)" }, levels);
        row(p, "Momento del día", Daytime::ALL.into_iter().zip(skies).map(|(t, i)| (t.label().into(), d.lobby.daytime == t, true, UiAction::SetDaytime(t), Some(i))).collect());
    });
    back(p);
    summary(p, d, 236.0, 644.0, 640.0);
    btn("¡A jugar!", CORAL, UiAction::Start, at(904.0, 628.0, 324.0, 78.0)).size(35.0).round().spawn(p);
}

/// Perfiles que se pueden mirar: las personas de la sala.
pub(super) fn people_here(seats: &Seats) -> Vec<usize> {
    (0..MAX_PLAYERS).filter(|i| seats.human(*i)).collect()
}

/// Flechas para pasar de página, con el número en medio, sobre su cristal.
pub fn pager(p: &mut Ui, x: f32, y: f32, page: usize, pages: usize) {
    note(p, [x, y, 250.0, 58.0], "", 20.0);
    arrow_button(p, x + 8.0, y + 8.0, true, UiAction::Page(-1));
    line(p, [x + 56.0, y, 138.0, 58.0], &format!("{} de {pages}", page + 1), 24.0, INK, JustifyContent::Center);
    arrow_button(p, x + 200.0, y + 8.0, false, UiAction::Page(1));
}

/// Cuántas páginas tiene lo que se está viendo.
pub fn pages(screen: Screen, seats: &Seats) -> usize {
    match screen {
        Screen::Records => people::record_pages(),
        Screen::Profile => people_here(seats).len(),
        _ => 1,
    }
}

fn options(p: &mut Ui, d: &mut Data) {
    header(p, &mut d.photos, Icon::Gear, "Opciones", "");
    let list = [
        ("Música y sonido", Icon::Note, SKY, UiAction::Open(Overlay::Music)),
        ("Mandos / QR", Icon::Phone, LAGOON, UiAction::Open(Overlay::Qr)),
        ("Prueba de mando", Icon::Waves, MINT, UiAction::Goto(Screen::PadTest)),
        ("Estudio de avatares", Icon::Brush, AMBER, UiAction::Goto(Screen::Studio)),
    ]
    .map(|(t, i, c, a)| (t, d.photos.icon(i), c, a));
    window(p, 52.0, 114.0, 520.0, 498.0, |p| {
        line(p, [0.0, 12.0, 514.0, 38.0], "El juego", 28.0, darken(LAGOON, 0.35), JustifyContent::Center);
        for (k, (text, icon, c, a)) in list.into_iter().enumerate() {
            btn(text, c, a, at(32.0, 56.0 + 68.0 * k as f32, 450.0, 60.0)).size(26.0).round().icon(icon).spawn(p);
        }
        line(p, [32.0, 330.0, 450.0, 32.0], "Calidad de la imagen", 24.0, INK, JustifyContent::Start);
        let mut x = 32.0;
        for q in Choice::ALL {
            let (on, w) = (d.settings.quality == q, if q == Choice::Auto { 156.0 } else { 91.0 });
            btn(q.label(), if on { CORAL } else { TEAL }, UiAction::SetQuality(q), at(x, 364.0, w, 52.0)).size(22.0).round().selected(on).spawn(p);
            x += w + 7.0;
        }
        line(p, [32.0, 430.0, 250.0, 52.0], "Pantalla completa", 24.0, INK, JustifyContent::Start);
        for (k, (on, text)) in [(true, "Sí"), (false, "No")].into_iter().enumerate() {
            let chosen = d.settings.fullscreen == on;
            btn(text, if chosen { CORAL } else { TEAL }, UiAction::SetFullscreen(on), at(286.0 + 101.0 * k as f32, 430.0, 94.0, 52.0)).size(22.0).round().selected(chosen).spawn(p);
        }
    });
    window(p, 588.0, 114.0, 640.0, 498.0, |p| {
        line(p, [0.0, 12.0, 634.0, 38.0], "Sensibilidad y ayuda", 28.0, darken(LAGOON, 0.35), JustifyContent::Center);
        // Con pocos, cada uno en dos alturas y a lo grande; así el panel no se queda a medias.
        let here = people_here(&d.seats);
        let big = here.len() <= 4;
        let slot = if big { 428.0 / here.len().max(1) as f32 } else { 53.0 };
        for (k, i) in here.into_iter().enumerate() {
            let y = 60.0 + slot * k as f32;
            let spec = d.seats.0[i].spec.clone();
            let c = PLAYER_COLORS[i];
            let v = d.settings.sensitivity(&spec.id);
            let face = d.photos.portrait(&spec);
            let (lo, hi) = crate::music::SENSITIVITY;
            let (less, more) = (UiAction::Sensitivity(i, -1), UiAction::Sensitivity(i, 1));
            let percent = format!("{} %", (v * 100.0).round());
            let help = d.settings.helped(&spec.id);
            let aid = |w: f32, x: f32, y: f32, h: f32| btn("Con ayuda", if help { CORAL } else { TEAL }, UiAction::Help(i), at(x, y, w, h)).size(21.0).round().selected(help);
            if big {
                let y = y + (slot - 100.0) * 0.5;
                p.spawn(at(26.0, y + 2.0, 96.0, 96.0)).with_children(|p| {
                    portrait(p, 96.0, c, face);
                    if help { help_mark(p, 96.0) }
                });
                line(p, [144.0, y, 226.0, 42.0], &spec.name, 28.0, darken(c, 0.3), JustifyContent::Start);
                line(p, [374.0, y, 82.0, 42.0], &percent, 24.0, INK, JustifyContent::End);
                aid(142.0, 466.0, y - 4.0, 46.0).spawn(p);
                btn("−", c, less, at(144.0, y + 46.0, 72.0, 54.0)).size(34.0).round().enabled(v > lo).spawn(p);
                meter(p, [230.0, y + 60.0, 292.0, 26.0], (v - lo) / (hi - lo), c);
                btn("+", c, more, at(536.0, y + 46.0, 72.0, 54.0)).size(34.0).round().enabled(v < hi).spawn(p);
                continue;
            }
            p.spawn(at(20.0, y, 46.0, 46.0)).with_children(|p| {
                portrait(p, 46.0, c, face);
                if help { help_mark(p, 46.0) }
            });
            line(p, [78.0, y, 176.0, 48.0], &spec.name, 23.0, darken(c, 0.3), JustifyContent::Start);
            btn("−", c, less, at(262.0, y, 56.0, 47.0)).size(30.0).round().enabled(v > lo).spawn(p);
            line(p, [320.0, y, 78.0, 48.0], &percent, 21.0, INK, JustifyContent::Center);
            btn("+", c, more, at(400.0, y, 56.0, 47.0)).size(30.0).round().enabled(v < hi).spawn(p);
            aid(142.0, 478.0, y, 47.0).spawn(p);
        }
    });
    back(p);
    btn("Salir del juego", GREY, UiAction::Open(Overlay::Quit), at(974.0, 636.0, 254.0, 66.0)).size(25.0).round().spawn(p);
    note(p, [230.0, 636.0, 728.0, 66.0], "¿No nota tus golpes? Sube la sensibilidad. La ayuda da más margen y mejor puntería a los pequeños.", 20.0);
}

pub(super) fn arrow_button(p: &mut Ui, x: f32, y: f32, left: bool, action: UiAction) {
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
    header(p, &mut d.photos, Icon::Brush, "Estudio de avatares", "");
    // Izquierda: biblioteca.
    let draft = d.studio.draft.clone();
    window(p, 40.0, 114.0, 340.0, 438.0, |p| {
        line(p, [0.0, 6.0, 334.0, 38.0], "Tus avatares", 24.0, darken(LAGOON, 0.35), JustifyContent::Center);
        let list = d.library.avatars.clone();
        let cols = if list.len() <= 12 { 3 } else if list.len() <= 20 { 4 } else { 6 };
        let w = 312.0 / cols as f32 - 6.0;
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(6.0), row_gap: px(6.0), align_content: AlignContent::Start, ..at(13.0, 46.0, 314.0, 380.0) })
            .with_children(|p| {
                for a in list.iter().rev().take(cols * (376.0 / (w + 6.0)) as usize) {
                    avatar_tile(p, a, w, a.id == draft.id, UiAction::StudioPick(a.id.clone()), d);
                }
            });
    });
    // Derecha: el sexo, con sus dos botones, y debajo los demás rasgos.
    window(p, 806.0, 114.0, 440.0, 594.0, |p| {
        line(p, [16.0, 10.0, 90.0, 46.0], Field::Body.label(), 21.0, hex(0x4a5878), JustifyContent::Start);
        for (k, name) in BODY_NAMES.into_iter().enumerate() {
            let on = draft.body as usize == k;
            btn(name, if on { CORAL } else { hex(0x9fb4c8) }, UiAction::StudioSet(Field::Body, k as u8), at(112.0 + 158.0 * k as f32, 10.0, 150.0, 46.0)).size(23.0).round().selected(on).spawn(p);
        }
        for (i, f) in Field::ALL.into_iter().filter(|f| *f != Field::Body).enumerate() {
            let y = 63.0 + i as f32 * 40.4;
            let v = draft.field(f) as usize;
            // Dos paletas largas necesitan más sitio que un nombre.
            let from = if f.palette().is_some() { 146.0 } else { 156.0 };
            line(p, [12.0, y, from - 16.0, 38.0], f.label(), 20.0, hex(0x4a5878), JustifyContent::Start);
            for (x, left) in [(from, true), (390.0, false)] {
                p.spawn((at(x, y - 1.0, 42.0, 42.0), UiTransform::from_scale(Vec2::splat(0.84)))).with_children(|p| arrow_button(p, 0.0, 0.0, left, UiAction::StudioStep(f, if left { -1 } else { 1 })));
            }
            let (x, w) = (from + 42.0, 390.0 - from - 42.0);
            if let Some(c) = f.palette() {
                let small = ((w - 24.0) / (c.len() - 1) as f32 - 2.0).clamp(8.0, 16.0);
                p.spawn(Node { column_gap: px(2.0), ..centered(at(x, y, w, 40.0)) }).with_children(|p| {
                    for (k, col) in c.iter().enumerate() {
                        let s = if k == v { 24.0 } else { small };
                        p.spawn((
                            Node { width: px(s), height: px(s), flex_shrink: 0.0, border: UiRect::all(px(if k == v { 3.0 } else { 1.0 })), border_radius: BorderRadius::MAX, ..default() },
                            BackgroundColor(hex(*col)),
                            BorderColor::all(if k == v { CORAL } else { hex(0xc3cbdc) }),
                        ));
                    }
                });
            } else if let Some(n) = f.names() {
                line(p, [x, y, w, 40.0], n[v], 21.0, INK, JustifyContent::Center);
            }
        }
    });
    // Centro: nombre bajo el avatar.
    let shown = if d.studio.naming { format!("{}|", draft.name) } else { draft.name.clone() };
    btn(shown, if d.studio.naming { CORAL } else { SKY }, UiAction::StudioName, at(496.0, 548.0, 296.0, 56.0)).size(29.0).round().selected(d.studio.naming).spawn(p);
    let hint = if d.studio.naming { "Escribe el nombre y pulsa Intro" } else if d.studio.message.is_empty() { "Pulsa el nombre y cámbialo" } else { d.studio.message };
    note(p, [478.0, 610.0, 316.0, 36.0], hint, 20.0);
    btn("Nuevo", LAGOON, UiAction::StudioNew, at(40.0, 566.0, 104.0, 54.0)).size(22.0).round().spawn(p);
    btn("Al azar", AMBER, UiAction::StudioRandom, at(154.0, 566.0, 112.0, 54.0)).size(22.0).round().spawn(p);
    let own = !draft.id.starts_with("pre-") && d.library.avatars.iter().any(|a| a.id == draft.id);
    btn("Borrar", GREY, UiAction::StudioDelete, at(276.0, 566.0, 104.0, 54.0)).size(22.0).round().enabled(own).spawn(p);
    btn("Guardar", MINT, UiAction::StudioSave, at(534.0, 654.0, 220.0, 56.0)).size(28.0).round().spawn(p);
    back(p);
}

/// Quién juega, de un vistazo: tantos móviles y tantas CPU.
fn summary(p: &mut Ui, d: &mut Data, x: f32, y: f32, w: f32) {
    let total = d.lobby.players;
    let people = d.lobby.people(&d.seats);
    let hand = d.photos.icon(Icon::Hand);
    p.spawn((
        Node { border: UiRect::all(px(RIM)), border_radius: BorderRadius::MAX, column_gap: px(9.0), ..centered(at(x, y, w, 54.0)) },
        BackgroundColor(alpha(Color::WHITE, 0.92)),
        BorderColor::all(Color::WHITE),
        soft_shadow(0.25),
    ))
    .with_children(|p| {
        for i in 0..total {
            if !d.seats.human(i) || i >= people {
                robot(p, 25.0, hex(0x8f93a8));
            } else if d.touch.0[i] {
                // Con la mano encima: juega con el dedo.
                p.spawn(Node { width: px(33.0), height: px(46.0), flex_shrink: 0.0, ..default() }).with_children(|p| {
                    p.spawn(at(0.0, 5.0, 17.0, 32.0)).with_children(|p| phone(p, 17.0, i, true));
                    touch_badge(p, 7.0, 18.0, 27.0, hand.clone());
                });
            } else {
                phone(p, 17.0, i, true);
            }
        }
        label(p, d.seats.summary(total), if people > 4 { 20.0 } else { 22.0 }, INK);
    });
}

/// Placas con nombre y color delante de cada pedestal.
fn placards(p: &mut Ui, d: &mut Data) {
    let total = d.seats.span();
    let w = if total > 5 { 138.0 } else { 190.0 };
    let hand = d.photos.icon(Icon::Hand);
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
            Node { position_type: PositionType::Absolute, width: px(w), height: px(76.0), border: UiRect::all(px(BEVEL)), border_radius: BorderRadius::all(px(16.0)), ..default() },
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
            p.spawn(Node { column_gap: px(7.0), ..centered(at(0.0, 41.0, w - 6.0, 28.0)) }).with_children(|p| {
                if human { phone(p, 12.0, i, seat.online()) } else { robot(p, 19.0, color) }
                label(p, info, 20.0, INK);
            });
            if d.touch.0[i] {
                touch_badge(p, w - 40.0, 39.0, 30.0, hand.clone());
            }
            if ready {
                check(p, w - 22.0, -16.0, 36.0);
            }
        });
    }
}

