//! Ventanas superpuestas: QR, elección de avatar, pausa y avisos.

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use qrcode::{Color as Module, EcLevel, QrCode};

use super::icons::Icon;
use super::nav::ModalRoot;
use super::widgets::*;
use super::{Data, UiAction, canvas};
use crate::avatar::AvatarSpec;
use crate::geo::*;
use crate::state::*;

/// Código QR en memoria, con su margen reglamentario y sin suavizado.
pub fn qr_image(url: &str) -> Image {
    let code = QrCode::with_error_correction_level(url, EcLevel::M).expect("una URL corta siempre cabe");
    let n = code.width();
    let size = n + 8;
    let modules = code.to_colors();
    let mut data = vec![255u8; size * size * 4];
    for (i, m) in modules.iter().enumerate() {
        if *m == Module::Dark {
            let k = ((i / n + 4) * size + i % n + 4) * 4;
            data[k..k + 3].copy_from_slice(&[0x35, 0x12, 0x2c]);
        }
    }
    let mut image = Image::new(
        Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    image
}

pub fn draw(commands: &mut Commands, o: Overlay, in_game: bool, qr: Option<Handle<Image>>, d: &mut Data) -> Entity {
    let root = canvas(commands, 50, |p| {
        // Velo que oscurece y bloquea lo de detrás.
        p.spawn((
            Node { position_type: PositionType::Absolute, left: px(-2000.0), top: px(-2000.0), width: px(5280.0), height: px(4720.0), ..default() },
            BackgroundColor(Color::srgba(0.02, 0.13, 0.19, 0.5)),
            Interaction::None,
        ));
        match o {
            Overlay::Qr => qr_window(p, qr, d),
            Overlay::PickAvatar(i) => pick_avatar(p, i, d),
            Overlay::Pause => pause(p, in_game, d),
            Overlay::Soon => soon(p, d),
            Overlay::Music => music(p, d),
            Overlay::MusicPrompt => music_prompt(p, d),
            Overlay::Quit => quit(p, d),
        }
    });
    commands.entity(root).insert(ModalRoot).id()
}

/// El código, su dirección y cómo se conecta. Lo comparten la sala y la ventana del QR.
pub(super) fn qr_code(p: &mut Ui, x: f32, y: f32, side: f32, qr: Option<Handle<Image>>, d: &mut Data) {
    let (Some(image), Some(url)) = (qr, d.net.url()) else {
        let why = if d.net.port.is_some() {
            "Este PC no está en ninguna red. Conéctalo a la Wi-Fi o al cable y el código saldrá aquí solo. Mientras tanto, puedes jugar con el teclado."
        } else {
            "No se ha podido abrir la conexión para móviles. Puedes jugar con el teclado; los detalles están en michaels-plus.log."
        };
        p.spawn(at(x, y + 60.0, 560.0, 200.0)).with_children(|p| paragraph(p, why, 26.0, INK, 560.0));
        return;
    };
    p.spawn((
        Node { border: UiRect::all(px(7.0)), border_radius: BorderRadius::all(px(22.0)), ..at(x, y, side, side) },
        BackgroundColor(Color::WHITE),
        bevel(false),
        raised(TEAL, 0.6),
        ImageNode::new(image),
    ));
    p.spawn((Node { border: UiRect::all(px(1.5)), border_radius: BorderRadius::all(px(16.0)), ..centered(at(x, y + side + 12.0, side, 46.0)) }, well(hex(0xe0f4f2)))).with_children(|p| label(p, url, 22.0, hex(0x0e6f69)));
    let (tx, w) = (x + side + 24.0, 270.0);
    // Cada modo tiene su código: al cambiar, el QR se vuelve a dibujar al instante.
    let secure = d.net.secure();
    for (k, (on, text, color)) in [(true, "Con sensores", TEAL), (false, "Solo táctil", SKY)].into_iter().enumerate() {
        let chosen = secure == on;
        btn(text, if chosen { color } else { lighten(color, 0.35) }, UiAction::SetSecure(on), at(tx, y + 56.0 * k as f32, w, 48.0)).size(22.0).round().selected(chosen).enabled(!on || d.net.secure_port.is_some()).spawn(p);
    }
    let steps = if secure {
        "1. La misma Wi-Fi que el PC.\n2. Escanea el código.\n3. Saldrá un aviso de certificado: entra en «Avanzado» o «Mostrar detalles» y continúa.\n4. Toca «Activar sensores»."
    } else {
        "1. La misma Wi-Fi que el PC.\n2. Escanea el código.\n3. ¡Ya está! Sin avisos ni permisos."
    };
    p.spawn(at(tx, y + 112.0, w, 200.0)).with_children(|p| paragraph(p, steps, 20.0, INK, w));
    // Qué se gana con cada modo.
    let (icon, tale) = if secure { (Icon::Waves, "Juegas moviendo el brazo: el móvil es la raqueta.") } else { (Icon::Hand, "Juegas con el dedo en la pantalla del móvil.") };
    let icon = d.photos.icon(icon);
    p.spawn((Node { border: UiRect::all(px(1.5)), border_radius: BorderRadius::all(px(16.0)), ..at(tx, y + side - 88.0, w, 88.0) }, well(if secure { hex(0xe0f4f2) } else { hex(0xe4eefd) }))).with_children(|p| {
        p.spawn(at(10.0, 20.0, 46.0, 46.0)).with_children(|p| glyph(p, 46.0, icon, if secure { TEAL } else { SKY }));
        p.spawn(Node { align_items: AlignItems::Center, ..at(66.0, 0.0, w - 74.0, 85.0) }).with_children(|p| paragraph(p, tale, 20.0, INK, w - 76.0));
    });
    if d.net.ips.len() > 1 {
        btn("Probar otra red", AMBER, UiAction::NextNetwork, at(tx, y + side + 12.0, w, 46.0)).size(20.0).round().spawn(p);
    }
}

fn qr_window(p: &mut Ui, qr: Option<Handle<Image>>, d: &mut Data) {
    window(p, 150.0, 46.0, 980.0, 616.0, |p| {
        topbar(p, &mut d.photos, 980.0, Icon::Phone, "¡Conecta tu móvil!");
        qr_code(p, 36.0, 98.0, 420.0, qr, d);
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(14.0), row_gap: px(14.0), align_content: AlignContent::Start, justify_content: JustifyContent::Center, ..at(776.0, 98.0, 170.0, 400.0) })
            .with_children(|p| (0..MAX_PLAYERS).for_each(|i| phone(p, 46.0, i, d.seats.0[i].online())));
    });
    btn("Hecho", CORAL, UiAction::CloseOverlay, at(920.0, 584.0, 200.0, 66.0)).size(30.0).round().spawn(p);
}

fn pick_avatar(p: &mut Ui, seat: usize, d: &mut Data) {
    window(p, 120.0, 40.0, 1040.0, 624.0, |p| {
        topbar(p, &mut d.photos, 1040.0, Icon::Person, "Elige avatar");
        // Pestañas para saltar de jugador en jugador.
        let total = d.seats.span().max(1);
        p.spawn(Node { column_gap: px(8.0), justify_content: JustifyContent::Center, ..at(0.0, 82.0, 1034.0, 50.0) })
            .with_children(|p| {
                for i in 0..total {
                    btn(d.seats.label(i), PLAYER_COLORS[i], UiAction::Open(Overlay::PickAvatar(i)), Node { width: px(100.0), height: px(46.0), ..default() })
                        .size(20.0)
                        .round()
                        .selected(i == seat)
                        .spawn(p);
                }
            });
        let current = d.seats.0[seat].spec.id.clone();
        let avatars: Vec<AvatarSpec> = d.library.avatars.clone();
        // La rejilla encoge para que quepa toda la biblioteca.
        let cols = if avatars.len() <= 18 { 6 } else if avatars.len() <= 24 { 8 } else { 12 };
        let w = 1000.0 / cols as f32 - 8.0;
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(8.0), row_gap: px(8.0), align_content: AlignContent::Start, overflow: Overflow::visible(), ..at(20.0, 140.0, 1004.0, 380.0) })
            .with_children(|p| {
                for a in avatars.iter().take(cols * if cols == 12 { 5 } else { 3 }) {
                    avatar_tile(p, a, w, *a.id == current, UiAction::SeatAvatar(seat, a.id.clone()), d);
                }
            });
        btn("Crear uno nuevo", TEAL, UiAction::EditFor(seat), at(560.0, 536.0, 230.0, 60.0)).size(23.0).round().spawn(p);
        btn("Hecho", CORAL, UiAction::CloseOverlay, at(806.0, 536.0, 200.0, 60.0)).size(26.0).round().spawn(p);
    });
}

pub(super) fn avatar_tile(p: &mut Ui, a: &AvatarSpec, w: f32, selected: bool, action: UiAction, d: &mut Data) {
    let image = d.photos.portrait(a);
    // En una casilla pequeña el nombre no se leería: solo la cara.
    let small = w < 100.0;
    let (tall, face) = if small { (0.98, 0.86) } else if w > 140.0 { (0.77, 0.55) } else { (0.98, 0.67) };
    let (name, size) = fit(&a.name, w - 14.0, (w * 0.165).min(22.0));
    p.spawn((
        Node {
            width: px(w),
            height: px(w * tall),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            border: UiRect::all(px(3.0)),
            border_radius: BorderRadius::all(px(w * 0.17)),
            ..default()
        },
        if selected { vertical(hex(0xfff0e6), hex(0xffc0a4)) } else { vertical(Color::WHITE, hex(0xd6def3)) },
        BorderColor::all(if selected { CORAL } else { Color::WHITE }),
        // Lo elegido se ve por el color del marco, no por el bisel de plata.
        if selected { BorderGradient::from(LinearGradient::to_bottom(vec![ColorStop::auto(lighten(CORAL, 0.3)), ColorStop::auto(darken(CORAL, 0.12))])) } else { bevel(false) },
        raised(if selected { CORAL } else { TEAL }, 0.55),
        springy(action),
    ))
    .with_children(|p| {
        reflect(p, BorderRadius::all(px(w * 0.13)), percent(40.0), 0.8);
        let side = w * face;
        p.spawn((Node { width: px(side), height: px(side), ..default() }, ImageNode::new(image)));
        if small {
            glint(p, w * 0.17 - 3.0);
            return;
        }
        label(p, name, size, INK);
        glint(p, w * 0.17 - 3.0);
    });
}

fn pause(p: &mut Ui, in_game: bool, d: &mut Data) {
    let mut list = vec![("Seguir jugando", CORAL, Icon::Flag, UiAction::CloseOverlay), ("Mandos / QR", LAGOON, Icon::Phone, UiAction::Open(Overlay::Qr)), ("Música y sonido", SKY, Icon::Note, UiAction::Open(Overlay::Music))];
    if in_game {
        list.extend([("Ver el tutorial", MINT, Icon::Hand, UiAction::Lesson), ("Empezar de nuevo", AMBER, Icon::Clock, UiAction::Again), ("Dejar la partida", GREY, Icon::Cross, UiAction::ExitToMenu)]);
    }
    let h = 122.0 + 76.0 * list.len() as f32;
    window(p, 370.0, (720.0 - h) / 2.0, 540.0, h, |p| {
        topbar(p, &mut d.photos, 540.0, Icon::Clock, "Pausa");
        for (k, (text, c, icon, a)) in list.into_iter().enumerate() {
            let icon = d.photos.icon(icon);
            btn(text, c, a, at(46.0, 92.0 + 76.0 * k as f32, 442.0, 66.0)).size(28.0).round().icon(icon).spawn(p);
        }
    });
}

fn soon(p: &mut Ui, d: &mut Data) {
    let face = d.photos.portrait(&AvatarSpec::michael());
    window(p, 270.0, 190.0, 740.0, 320.0, |p| {
        p.spawn(at(34.0, 44.0, 210.0, 210.0)).with_children(|p| portrait(p, 210.0, TEAL, face));
        line(p, [276.0, 34.0, 430.0, 60.0], "Próximamente", 42.0, INK, JustifyContent::Start);
        p.spawn(at(276.0, 108.0, 430.0, 110.0)).with_children(|p| paragraph(p, "Aún estamos preparando la pista. ¡Prueba otra cosa mientras tanto!", 24.0, INK, 430.0));
        btn("¡Vale!", CORAL, UiAction::CloseOverlay, at(486.0, 236.0, 210.0, 60.0)).size(27.0).round().spawn(p);
    });
}

fn quit(p: &mut Ui, d: &mut Data) {
    let face = d.photos.portrait(&AvatarSpec::michael());
    window(p, 270.0, 190.0, 740.0, 320.0, |p| {
        p.spawn(at(34.0, 44.0, 210.0, 210.0)).with_children(|p| portrait(p, 210.0, TEAL, face));
        line(p, [276.0, 34.0, 430.0, 60.0], "¿Salir del juego?", 40.0, INK, JustifyContent::Start);
        p.spawn(at(276.0, 108.0, 430.0, 110.0)).with_children(|p| paragraph(p, "Todo lo conseguido está guardado. ¡La isla os espera!", 24.0, INK, 430.0));
        btn("Salir", GREY, UiAction::Quit, at(276.0, 236.0, 170.0, 60.0)).size(27.0).round().spawn(p);
        btn("Seguir jugando", CORAL, UiAction::CloseOverlay, at(462.0, 236.0, 244.0, 60.0)).size(26.0).round().spawn(p);
    });
}

/// Carpeta de música y los dos volúmenes.
fn music(p: &mut Ui, d: &mut Data) {
    window(p, 240.0, 56.0, 800.0, 604.0, |p| {
        topbar(p, &mut d.photos, 800.0, Icon::Note, "Música y sonido");
        // Qué carpeta hay y cuántas canciones trae.
        let writing = d.music.typing.clone();
        p.spawn((
            Node { flex_direction: FlexDirection::Column, row_gap: px(6.0), border: UiRect::all(px(3.0)), border_radius: BorderRadius::all(px(18.0)), overflow: Overflow::clip(), ..centered(at(32.0, 88.0, 730.0, 112.0)) },
            BackgroundColor(Color::WHITE),
            BorderColor::all(if writing.is_some() { CORAL } else { hex(0xc3cce6) }),
            Sheen,
        ))
        .with_children(|p| {
            // De una ruta larga se ve el final, que es lo que la distingue.
            let tail = |s: &str| if s.chars().count() > 52 { format!("…{}", s.chars().skip(s.chars().count() - 51).collect::<String>()) } else { s.to_string() };
            match &writing {
                Some(text) => {
                    label(p, "Escribe la ruta de la carpeta y pulsa Intro", 22.0, GREY);
                    label(p, format!("{}|", tail(text)), 24.0, INK);
                }
                None => {
                    label(p, d.music.status(), 30.0, darken(LAGOON, 0.3));
                    let path = d.music.folder().map_or("Tus canciones deben empezar por su número: 001, 002…".into(), |f| tail(&f.to_string_lossy()));
                    label(p, path, 20.0, INK);
                }
            }
        });
        let some = d.music.folder().is_some();
        btn("Seleccionar carpeta…", SKY, UiAction::PickMusicFolder, at(32.0, 212.0, 358.0, 60.0)).size(25.0).round().spawn(p);
        btn(if writing.is_some() { "Usar esta ruta" } else { "Escribir la ruta" }, SKY, UiAction::TypeMusicFolder, at(404.0, 212.0, 358.0, 60.0)).size(25.0).round().spawn(p);
        btn("Volver a buscar", MINT, UiAction::RescanMusic, at(32.0, 284.0, 358.0, 56.0)).size(24.0).round().enabled(some).spawn(p);
        btn("Quitar carpeta", GREY, UiAction::ForgetMusic, at(404.0, 284.0, 358.0, 56.0)).size(24.0).round().enabled(some).spawn(p);
        let rows = [("Volumen Música", d.settings.music_volume, UiAction::MusicVolume as fn(i8) -> UiAction, TEAL), ("Volumen Efectos (SFX)", d.settings.sfx_volume, UiAction::SfxVolume, AMBER)];
        for (k, (title, value, action, color)) in rows.into_iter().enumerate() {
            let y = 356.0 + 74.0 * k as f32;
            p.spawn(Node { align_items: AlignItems::Center, ..at(36.0, y, 270.0, 62.0) }).with_children(|p| label(p, title, 24.0, INK));
            btn("−", color, action(-1), at(300.0, y + 3.0, 62.0, 56.0)).size(34.0).round().enabled(value > 0.0).spawn(p);
            meter(p, [376.0, y + 17.0, 236.0, 28.0], value, color);
            btn("+", color, action(1), at(626.0, y + 3.0, 62.0, 56.0)).size(34.0).round().enabled(value < 1.0).spawn(p);
            p.spawn(Node { align_items: AlignItems::Center, ..at(698.0, y, 80.0, 62.0) }).with_children(|p| label(p, format!("{} %", (value * 100.0).round()), 22.0, INK));
        }
        btn(format!("Sonido: {}", d.settings.sound.label()), GREY, UiAction::CycleVolume, at(32.0, 516.0, 358.0, 64.0)).size(25.0).round().spawn(p);
        btn("Hecho", CORAL, UiAction::CloseOverlay, at(404.0, 516.0, 358.0, 64.0)).size(29.0).round().spawn(p);
    });
}

/// La primera vez que se abre el juego.
fn music_prompt(p: &mut Ui, d: &mut Data) {
    let face = d.photos.portrait(&AvatarSpec::michael());
    window(p, 230.0, 150.0, 820.0, 420.0, |p| {
        p.spawn(at(34.0, 40.0, 200.0, 200.0)).with_children(|p| portrait(p, 200.0, LAGOON, face));
        p.spawn(at(262.0, 30.0, 520.0, 130.0)).with_children(|p| paragraph(p, "¿Quieres añadir una carpeta de música personalizada?", 34.0, INK, 520.0));
        p.spawn(at(262.0, 146.0, 520.0, 120.0)).with_children(|p| {
            paragraph(p, "El juego no trae canciones, pero puede poner las tuyas en cada pantalla. Solo hace falta que empiecen por su número (001, 002…).", 23.0, INK, 520.0)
        });
        btn("Seleccionar carpeta…", SKY, UiAction::PickMusicFolder, at(34.0, 276.0, 746.0, 60.0)).size(28.0).round().spawn(p);
        btn("Jugar sin música (configurar más tarde)", GREY, UiAction::CloseOverlay, at(34.0, 346.0, 746.0, 52.0)).size(23.0).round().spawn(p);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_has_quiet_zone_and_finder_patterns() {
        let img = qr_image("http://192.168.1.20:7878");
        let w = img.width() as usize;
        let data = img.data.as_ref().unwrap();
        let dark = |x: usize, y: usize| data[(y * w + x) * 4] < 128;
        assert!((0..w).all(|i| !dark(i, 0) && !dark(0, i) && !dark(i, 3) && !dark(w - 1, i)));
        // Esquina superior izquierda: marco 7×7 con anillo blanco.
        assert!((4..11).all(|i| dark(i, 4) && dark(4, i)));
        assert!(!dark(5, 5) && dark(6, 6));
    }
}
