//! Protocolo JSON entre móvil y PC, el mismo por WebSocket que por `POST` y `EventSource`.

use serde::{Deserialize, Serialize};

use crate::avatar::build::{OutfitLook, outfit_looks};
use crate::avatar::spec::{BOY_CUTS, CUT_NAMES};
use crate::avatar::{AvatarSpec, Field};
use crate::motion::Gesture;
use crate::ui::UiAction;

/// Mensajes del móvil al PC.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ClientMsg {
    /// Primer mensaje. `token` vacío la primera vez; después, el recibido en `welcome`.
    Hello {
        #[serde(default)]
        token: String,
        /// La página no está a la vista: recupera su sitio si está libre, pero no se lo quita
        /// a otra pestaña del mismo móvil.
        #[serde(default)]
        hidden: bool,
        /// Sistema del móvil, para la «Prueba de mando».
        #[serde(default)]
        os: Os,
        /// Número al azar de esta página. Si vuelve la misma tras un corte, el mando sigue
        /// centrado; otra mide los giros desde otro cero. 0: no lo dice.
        #[serde(default)]
        page: u32,
    },
    /// Guardar el avatar editado en el móvil y usarlo.
    Avatar { avatar: AvatarSpec },
    /// Usar un avatar existente de la biblioteca.
    Choose { id: String },
    Nav { dir: NavDir },
    /// Uno de los botones que el PC ha puesto en la pantalla de este móvil.
    Action { id: String },
    /// Reacción rápida: índice en `EMOTES`.
    Emote { id: u8 },
    Ready { ready: bool },
    /// Muestras de los sensores, unas 60 por segundo en lotes pequeños. Cada una:
    /// `[t, qx, qy, qz, qw, wx, wy, wz, ax, ay, az]` — segundos en el reloj del móvil,
    /// orientación (del móvil a la tierra), velocidad angular en rad/s y aceleración sin
    /// gravedad en m/s², en los ejes del W3C.
    Motion { s: Vec<[f64; 11]> },
    /// Un dedo que se ha deslizado y levantado, en anchos de pantalla con arriba positivo.
    /// `v`: anchos por segundo al final. `c`: cuánto se ha curvado, de −1 a 1.
    Swipe {
        x: f32,
        y: f32,
        #[serde(default)]
        v: f32,
        #[serde(default)]
        c: f32,
    },
    /// Dónde va el dedo mientras arrastra, desde donde empezó.
    Drag { x: f32, y: f32 },
    /// Palanca o volante táctil, de −1 a 1.
    Stick { x: f32, y: f32 },
    /// El botón grande, pulsado o suelto. `touch`: el gesto lo dirá después un `swipe`.
    Grip {
        on: bool,
        #[serde(default)]
        touch: bool,
    },
    /// Una de las teclas del mando.
    Key { id: u8 },
    /// Palada, pedalada o puño por un lado, con los botones de la pantalla.
    Stroke { right: bool },
    /// Botón de saltar.
    Hop,
    /// El móvil apunta ahora a la tele.
    Center,
}

/// Sistema de un móvil.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Os {
    Ios,
    Android,
    #[default]
    #[serde(other)]
    Other,
}

impl Os {
    pub fn label(self) -> &'static str {
        match self {
            Os::Ios => "iPhone o iPad",
            Os::Android => "Android",
            Os::Other => "Otro",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavDir {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
}

/// Mensajes del PC al móvil.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ServerMsg {
    Welcome {
        seat: usize,
        color: &'static str,
        token: String,
        fields: Vec<FieldInfo>,
        look: LookInfo,
        /// Puerto de la página HTTPS, para pasar a ella y tener sensores.
        #[serde(skip_serializing_if = "Option::is_none")]
        secure: Option<u16>,
        /// Huella de la web de este juego: quien tenga otra abierta la recarga.
        version: &'static str,
    },
    /// Avatar actual del asiento y biblioteca completa para elegir.
    Avatars { mine: AvatarSpec, library: Vec<AvatarSpec> },
    View {
        view: PhoneView,
        /// Atajos del anfitrión durante la partida: pausa, repetir el tutorial…
        #[serde(skip_serializing_if = "Vec::is_empty")]
        tools: Vec<Button>,
    },
    /// Vibración, en milisegundos: vibra, para, vibra… El iPhone no puede: con `kind` elige qué
    /// sonido y qué color dar a cambio.
    Buzz { kind: Haptic, pattern: &'static [u16] },
    /// No quedan asientos.
    Full,
}

impl ServerMsg {
    pub fn json(&self) -> String {
        serde_json::to_string(self).expect("los mensajes propios siempre son serializables")
    }
}

/// Un latido `{"type":"ping","t":…}`. Lo contesta el servidor en su propio hilo, sin pasar por el
/// juego: aunque la partida esté cargando, el móvil sabe que el PC sigue ahí.
pub struct Ping {
    pub reply: String,
    /// Lo que tardó en ir y volver el anterior, en segundos.
    pub rtt: Option<f32>,
}

impl Ping {
    /// `None` si el mensaje es otra cosa.
    pub fn parse(text: &str) -> Option<Self> {
        use serde_json::{Value, json};
        if text.len() > 120 || !text.contains("\"ping\"") {
            return None;
        }
        let v: Value = serde_json::from_str(text).ok()?;
        (v["type"] == "ping" && (v["t"].is_number() || v["t"].is_null())).then(|| Self {
            reply: json!({ "type": "pong", "t": v["t"] }).to_string(),
            rtt: v["rtt"].as_f64().filter(|ms| (0.0..20_000.0).contains(ms)).map(|ms| ms as f32 / 1000.0),
        })
    }
}

/// Reacciones rápidas, en el orden de sus botones.
pub const EMOTES: [&str; 4] = ["😂", "😱", "👏", "🔥"];

/// Motivo por el que vibra un móvil.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Haptic {
    /// Te toca.
    Turn,
    Good,
    Bad,
    /// Impacto: un golpe dado o recibido.
    Hit,
}

impl Haptic {
    pub fn message(self) -> ServerMsg {
        ServerMsg::Buzz { kind: self, pattern: self.pattern() }
    }

    pub fn pattern(self) -> &'static [u16] {
        match self {
            Haptic::Turn => &[45, 60, 45],
            Haptic::Good => &[30],
            Haptic::Bad => &[140],
            Haptic::Hit => &[90, 40, 160],
        }
    }
}

/// Botón de un móvil. Pulsarlo hace lo mismo que su gemelo de la tele.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Button {
    pub id: String,
    pub label: String,
    /// Clase de color de la web: "" (rosa), "coral", "azul", "morado", "verde", "oro", "gris" o "grande".
    pub style: &'static str,
    /// Opción elegida.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub on: bool,
    /// Aún no se puede jugar.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub soon: bool,
    /// Ahora mismo no se puede elegir.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// Lo que hace en el PC. Sin acción, lo resuelve el propio móvil (elegir avatar).
    #[serde(skip)]
    pub action: Option<UiAction>,
}

impl Button {
    pub fn new(id: impl Into<String>, label: impl Into<String>, action: UiAction) -> Self {
        Self { id: id.into(), label: label.into(), style: "", on: false, soon: false, off: false, action: Some(action) }
    }

    /// Abre la elección de avatar del propio móvil.
    pub fn avatar(label: &str) -> Self {
        Self { action: None, style: "azul", ..Self::new("avatar", label, UiAction::Default) }
    }

    pub fn style(mut self, s: &'static str) -> Self {
        self.style = s;
        self
    }

    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    pub fn soon(mut self, soon: bool) -> Self {
        self.soon = soon;
        self
    }

    pub fn off(mut self, off: bool) -> Self {
        self.off = off;
        self
    }
}

/// Botones bajo un mismo título.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Group {
    pub title: String,
    pub buttons: Vec<Button>,
}

/// Datos de dibujo de los avatares 3D que no son rasgos editables.
#[derive(Clone, Debug, Serialize)]
pub struct LookInfo {
    /// Prendas de cada color de ropa.
    outfits: Vec<OutfitLook>,
    /// Prenda que pone cada opción del rasgo `cut`; con la primera decide el color de ropa.
    cuts: [&'static str; CUT_NAMES.len()],
    /// Cuántas de esas opciones, desde la primera, son también para Chico.
    boy_cuts: usize,
}

pub fn look_info() -> LookInfo {
    LookInfo { outfits: outfit_looks(), cuts: ["", "long", "shorts", "skirt", "dress"], boy_cuts: BOY_CUTS }
}

/// Describe un rasgo editable para que el editor del móvil se construya solo.
#[derive(Clone, Debug, Serialize)]
pub struct FieldInfo {
    pub key: &'static str,
    pub label: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub names: Option<&'static [&'static str]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colors: Option<Vec<String>>,
}

pub fn field_infos() -> Vec<FieldInfo> {
    Field::ALL
        .map(|f| FieldInfo {
            key: field_key(f),
            label: f.label(),
            names: f.names(),
            colors: f.palette().map(|p| p.iter().map(|c| format!("#{c:06x}")).collect()),
        })
        .to_vec()
}

fn field_key(f: Field) -> &'static str {
    match f {
        Field::Body => "body",
        Field::EyeColor => "eye_color",
        Field::Detail => "detail",
        Field::Skin => "skin",
        Field::Hair => "hair",
        Field::HairColor => "hair_color",
        Field::Eyes => "eyes",
        Field::Brows => "brows",
        Field::Nose => "nose",
        Field::Mouth => "mouth",
        Field::Hat => "hat",
        Field::Outfit => "outfit",
        Field::Cut => "cut",
        Field::Height => "height",
    }
}

/// Mando de un deporte. El móvil dibuja la zona táctil que corresponde al gesto, el botón de
/// agarrar y las teclas que se le digan.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Pad {
    pub gesture: Gesture,
    /// Texto del botón que se mantiene: «Coger la bola», «Gas»… Vacío: no lo hay.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub grip: String,
    /// Teclas extra, en fila: palos, tipos de bola, abrir el paracaídas…
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<PadKey>,
    /// Una línea de ayuda bajo la zona de juego.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hint: String,
    /// Depósito que se gasta, de 0 a 100: aguante, turbo…
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gauge: Option<u8>,
}

/// Tecla de un mando.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct PadKey {
    pub label: String,
    /// Clase de color de la web, como en `Button::style`.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub color: &'static str,
    /// Es la elegida.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub on: bool,
    /// Ahora no se puede pulsar.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

impl PadKey {
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), ..Self::default() }
    }

    pub fn color(mut self, c: &'static str) -> Self {
        self.color = c;
        self
    }

    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    pub fn off(mut self, off: bool) -> Self {
        self.off = off;
        self
    }
}

impl Pad {
    pub fn new(gesture: Gesture) -> Self {
        Self { gesture, ..Self::default() }
    }

    pub fn grip(mut self, label: impl Into<String>) -> Self {
        self.grip = label.into();
        self
    }

    pub fn keys(mut self, keys: Vec<PadKey>) -> Self {
        self.keys = keys;
        self
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// De 0 a 1.
    pub fn gauge(mut self, v: f32) -> Self {
        self.gauge = Some((v.clamp(0.0, 1.0) * 100.0).round() as u8);
        self
    }

    /// ¿Existe esa tecla y se puede pulsar?
    pub fn accepts(&self, key: u8) -> bool {
        self.keys.get(key as usize).is_some_and(|k| !k.off)
    }

    /// El mismo mando sin lo que cambia a cada instante: el nivel del depósito y la ayuda.
    fn still(&self) -> Pad {
        Pad { gauge: self.gauge.map(|g| u8::from(g > 0)), hint: String::new(), ..self.clone() }
    }
}

/// Qué debe mostrar cada móvil. Se deduce del estado del juego y se envía al cambiar.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "screen", rename_all = "snake_case")]
pub enum PhoneView {
    /// Los botones de la pantalla de la tele, para el anfitrión. `nav` enseña además la
    /// cruceta sin tener que desplegarla.
    Menu { title: String, text: String, groups: Vec<Group>, nav: bool },
    /// A la espera. `edit`: puede cambiar de avatar; `cheer`: ve la partida y puede mandar reacciones.
    Wait {
        title: String,
        text: String,
        edit: bool,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        cheer: bool,
    },
    /// Sala, para quien no es el anfitrión.
    Lobby { title: String, text: String, ready: bool },
    /// Tutorial. Cada paso: con sensores y tocando la pantalla. Se puede practicar el gesto; solo
    /// el anfitrión lleva el botón de empezar. `ready`: si ha dicho que está listo; `None`, no hace
    /// falta decirlo.
    Lesson {
        title: String,
        steps: Vec<[&'static str; 2]>,
        gesture: Gesture,
        strap: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        ready: Option<bool>,
        buttons: Vec<Button>,
    },
    /// Apuntar a la tele y tocar «Centrar».
    Center { title: String, text: String },
    /// Mando de un deporte. Con `enabled` a falso se ve, pero lo que haga no cuenta.
    Pad { title: String, text: String, enabled: bool, pad: Pad },
    /// Juega otro: mirar y mandar reacciones.
    Watch { title: String, text: String },
    /// «Prueba de mando»: manda sensores sin parar y enseña lo que envía.
    Test { title: String, text: String, buttons: Vec<Button> },
    Result { title: String, place: usize, text: String, gains: Vec<String>, buttons: Vec<Button> },
}

impl PhoneView {
    /// Todos los botones que llevan a una acción del PC.
    pub fn buttons(&self) -> Vec<&Button> {
        match self {
            PhoneView::Menu { groups, .. } => groups.iter().flat_map(|g| &g.buttons).collect(),
            PhoneView::Lesson { buttons, .. } | PhoneView::Result { buttons, .. } | PhoneView::Test { buttons, .. } => buttons.iter().collect(),
            _ => vec![],
        }
    }

    /// ¿Tiene ahora mismo esa tecla y se puede pulsar?
    pub fn accepts(&self, key: u8) -> bool {
        matches!(self, PhoneView::Pad { pad, enabled: true, .. } if pad.accepts(key))
    }

    /// ¿Se ve a otro jugar?
    pub fn cheers(&self) -> bool {
        matches!(self, PhoneView::Watch { .. } | PhoneView::Wait { cheer: true, .. })
    }

    /// ¿Solo ha cambiado el texto de un mando? Un marcador que corre puede esperar un instante;
    /// lo demás (otra pantalla, encender un botón, una tecla nueva) sale en el acto.
    pub fn only_text_changed(&self, old: &PhoneView) -> bool {
        use PhoneView::{Pad, Watch};
        match (self, old) {
            (Pad { title: a, enabled: b, pad: c, .. }, Pad { title, enabled, pad, .. }) => (a, b) == (title, enabled) && c.still() == pad.still(),
            (Watch { title: a, .. }, Watch { title, .. }) => a == title,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> ClientMsg {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn client_messages_parse() {
        assert_eq!(parse(r#"{"t":"hello"}"#), ClientMsg::Hello { token: "".into(), hidden: false, os: Os::Other, page: 0 });
        assert_eq!(parse(r#"{"t":"hello","token":"a","hidden":true,"os":"ios"}"#), ClientMsg::Hello { token: "a".into(), hidden: true, os: Os::Ios, page: 0 });
        assert_eq!(parse(r#"{"t":"hello","os":"nokia"}"#), ClientMsg::Hello { token: "".into(), hidden: false, os: Os::Other, page: 0 });
        assert_eq!(parse(r#"{"t":"nav","dir":"left"}"#), ClientMsg::Nav { dir: NavDir::Left });
        assert_eq!(parse(r#"{"t":"key","id":3}"#), ClientMsg::Key { id: 3 });
        assert_eq!(parse(r#"{"t":"motion","s":[[1.5,0,0,0,1,0.1,0.2,0.3,1,2,3]]}"#), ClientMsg::Motion { s: vec![[1.5, 0.0, 0.0, 0.0, 1.0, 0.1, 0.2, 0.3, 1.0, 2.0, 3.0]] });
        // El mando táctil manda solo lo que tiene.
        assert_eq!(parse(r#"{"t":"swipe","x":0.1,"y":0.6}"#), ClientMsg::Swipe { x: 0.1, y: 0.6, v: 0.0, c: 0.0 });
        assert_eq!(parse(r#"{"t":"grip","on":true}"#), ClientMsg::Grip { on: true, touch: false });
        assert_eq!(parse(r#"{"t":"stick","x":0.5,"y":-1}"#), ClientMsg::Stick { x: 0.5, y: -1.0 });
        assert_eq!(parse(r#"{"t":"stroke","right":true}"#), ClientMsg::Stroke { right: true });
        assert_eq!((parse(r#"{"t":"hop"}"#), parse(r#"{"t":"center"}"#)), (ClientMsg::Hop, ClientMsg::Center));
        let ClientMsg::Avatar { avatar } = parse(r#"{"t":"avatar","avatar":{"name":"Eva","hair":3}}"#) else {
            panic!()
        };
        assert_eq!((avatar.name.as_str(), avatar.hair), ("Eva", 3));
    }

    #[test]
    fn bad_messages_are_errors_not_panics() {
        for s in ["", "{}", "[]", r#"{"t":"rm"}"#, r#"{"t":"nav","dir":"x"}"#, r#"{"t":"key","id":-1}"#, r#"{"t":"key","id":300}"#, r#"{"t":"motion","s":[[1,2]]}"#, r#"{"t":"avatar","avatar":{"skin":999}}"#] {
            assert!(serde_json::from_str::<ClientMsg>(s).is_err(), "{s}");
        }
    }

    #[test]
    fn pings_are_echoed_and_nothing_else_is() {
        let ping = |s: &str| Ping::parse(s).map(|p| (p.reply, p.rtt));
        assert_eq!(ping(r#"{ "type": "ping", "t": 1766900000123 }"#).unwrap(), (r#"{"t":1766900000123,"type":"pong"}"#.into(), None));
        assert_eq!(ping(r#"{"type":"ping","t":1,"rtt":40}"#).unwrap().1, Some(0.04));
        assert_eq!(ping(r#"{"type":"ping","t":1,"rtt":-3}"#).unwrap().1, None);
        for s in ["", "[]", "\"ping\"", r#"{"t":"press"}"#, r#"{"type":"pong","t":1}"#, r#"{"t":"action","id":"ping"}"#, r#"{"type":"ping","t":[[[]]]}"#] {
            assert!(ping(s).is_none(), "{s}");
        }
    }

    #[test]
    fn new_client_messages_parse() {
        assert_eq!(parse(r#"{"t":"action","id":"begin"}"#), ClientMsg::Action { id: "begin".into() });
        assert_eq!(parse(r#"{"t":"emote","id":3}"#), ClientMsg::Emote { id: 3 });
        assert!(serde_json::from_str::<ClientMsg>(r#"{"t":"emote","id":-1}"#).is_err());
    }

    #[test]
    fn server_messages_have_stable_shape() {
        let v = |view, tools| ServerMsg::View { view, tools }.json();
        let lobby = PhoneView::Lobby { title: "Sala".into(), text: "".into(), ready: true };
        assert_eq!(v(lobby, vec![]), r#"{"t":"view","view":{"screen":"lobby","title":"Sala","text":"","ready":true}}"#);
        // La acción se queda en el PC: al móvil solo le llega con qué identificador pedirla.
        let menu = PhoneView::Menu {
            title: "Sala".into(),
            text: "".into(),
            nav: false,
            groups: vec![Group { title: "Jugadores".into(), buttons: vec![Button::new("n:2", "2", UiAction::SetPlayers(2)).on(true)] }],
        };
        let json = v(menu, vec![]);
        assert!(json.contains(r#""groups":[{"title":"Jugadores","buttons":[{"id":"n:2","label":"2","style":"","on":true}]}]"#), "{json}");
        assert_eq!(Haptic::Turn.message().json(), r#"{"t":"buzz","kind":"turn","pattern":[45,60,45]}"#);
        assert_eq!(ServerMsg::Full.json(), r#"{"t":"full"}"#);
    }

    #[test]
    fn pads_have_stable_shape_and_know_their_keys() {
        let v = |pad| serde_json::to_string(&PhoneView::Pad { title: "T".into(), text: "".into(), enabled: true, pad }).unwrap();
        assert_eq!(v(Pad::new(Gesture::Bowl).grip("Coger")), r#"{"screen":"pad","title":"T","text":"","enabled":true,"pad":{"gesture":"bowl","grip":"Coger"}}"#);
        let clubs = Pad::new(Gesture::Golf).keys(vec![PadKey::new("Madera").on(true), PadKey::new("Hierro").color("azul"), PadKey::new("Putt").off(true)]);
        assert_eq!([0, 1, 2, 3].map(|k| clubs.accepts(k)), [true, true, false, false]);
        assert!(v(clubs).contains(r#""keys":[{"label":"Madera","on":true},{"label":"Hierro","color":"azul"},{"label":"Putt","off":true}]"#));
        assert!(v(Pad::new(Gesture::Pedal).gauge(0.456)).contains(r#""gesture":"pedal","gauge":46"#));
    }

    #[test]
    fn running_numbers_can_wait_but_new_controls_cannot() {
        let v = |text: &str, enabled, pad| PhoneView::Pad { title: "T".into(), text: text.into(), enabled, pad };
        let p = |g| Pad::new(Gesture::Pedal).gauge(g);
        assert!(v("1", true, p(0.5)).only_text_changed(&v("2", true, p(0.4))));
        assert!(!v("1", true, p(0.5)).only_text_changed(&v("1", true, p(0.0))), "vacío es otra cosa");
        assert!(!v("1", true, p(0.5)).only_text_changed(&v("1", false, p(0.5))));
        assert!(!v("1", true, p(0.5)).only_text_changed(&v("1", true, Pad::new(Gesture::Bowl))));
    }

    #[test]
    fn look_covers_every_trait() {
        assert_eq!(look_info().outfits.len(), Field::Outfit.count());
        assert_eq!(field_infos().len(), Field::ALL.len());
    }

    #[test]
    fn field_keys_match_the_avatar_json() {
        let json = serde_json::to_value(AvatarSpec::default()).unwrap();
        for f in field_infos() {
            assert!(json.get(f.key).is_some(), "{}", f.key);
            assert!(f.names.is_some() != f.colors.is_some());
        }
    }
}
