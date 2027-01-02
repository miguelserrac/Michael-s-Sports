# Michael's Plus — guía del proyecto

Juego deportivo 3D nativo (Rust + **Bevy 0.18.1, versión fijada**) para un PC con Windows conectado a la tele, con los móviles de casa (iPhone y Android) como mandos de movimiento. 15 deportes y 24 actividades en **Isla Brisa**, una isla paradisíaca original. Textos para el jugador en **español de España**; identificadores en inglés y comentarios en español.

El encargo completo está en `docs/ESPECIFICACION.md` y el estado, las decisiones y lo pendiente en `docs/PROGRESO.md`. Con esos dos y este archivo se puede seguir en una sesión nueva.

## Reglas que no se rompen

1. **Un solo ejecutable autónomo.** Modelos, texturas y sonidos por código (`geo.rs`, `textures.rs`, `audio.rs`); web con `include_str!`, fuentes con `include_bytes!`, QR en memoria. **Sin Internet en ningún momento.**
2. **Identidad 100 % propia**: ningún nombre, logotipo, personaje, música, sonido, mapa ni composición de pantalla de juegos comerciales. Ni en el juego, ni en el código, ni en el README.
3. **El repositorio no lleva música.** La carpeta es opcional y la elige el usuario. `rfd` solo en `[target.'cfg(windows)'.dependencies]`.
4. **Todo se puede jugar tocando la pantalla.** Los sensores mejoran, nunca son obligatorios.
5. `N` jugadores totales, `H` móviles humanos: exactamente `N - H` CPU. Un asiento sin móvil lo juega la CPU. **Nada se queda esperando a nadie salvo las instrucciones.**
6. **Ningún botón sin función.** Lo que falte se enseña como «Próximamente» (`ready: false`).
7. **Se suelta un botón de la pantalla, nunca el móvil.** Antes de cada deporte de swing, aviso de correa o funda.
8. El mando se sirve siempre desde el propio juego, nunca desde una web pública.
9. No se migra de versión de Bevy sin preguntar al autor.
10. Nunca se dice que algo funciona en un móvil real o en Windows si no se ha probado ahí.
11. **La tag y la Release las crea el autor**, no la sesión.
12. La base es Michael's Party (`miguelserrac/Michael-s-Party`), de **solo lectura**: ni commits ni push allí.

## Cómo se trabaja

- Directamente en `main`, con commit y push a menudo. `main` compila y es publicable en todo momento. El autor no compila nada: el `.exe` sale de GitHub Actions.
- Antes de cada commit: `cargo clippy --all-targets` sin avisos, `cargo test` en verde y la comprobación cruzada de Windows. Después se mira que Actions termine en verde.
- Las capturas se **miran** antes de dar algo por terminado.
- Varios agentes: cada uno con su worktree y sus archivos; solo quien dirige hace commit en `main`.

```bash
cargo run
cargo test                                    # ONLY=bolos-10,golf cargo test podium
cargo clippy --all-targets
SHOTS=/tmp/fotos ONLY=menu-sports,play-golf AT=3,9 PLAYERS=8 cargo test shots -- --ignored
SERVE=60 PLAY=bolos-10 cargo test serve_phones -- --ignored --nocapture   # servidor de verdad, para probar la web con un navegador
node tests/mando/prueba.js ws                 # partida con Playwright; también sse y rescate, mandos.js y vistas.js <carpeta de capturas>
```

En Linux: `apt install libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev pkg-config` (y `mesa-vulkan-drivers` para las capturas). Comprobación cruzada de Windows, sin enlazar:

```bash
CARGO_FEATURE_PURE=1 CC_x86_64_pc_windows_msvc=clang AR_x86_64_pc_windows_msvc=llvm-lib \
CFLAGS_x86_64_pc_windows_msvc=-I<cabeceras de C mínimas> CARGO_TARGET_DIR=target/win \
cargo check --target x86_64-pc-windows-msvc
```

Las cabeceras pueden ser mínimas (assert, limits, stdint, stdlib, string…), porque no se enlaza: `docs/cabeceras-c.sh carpeta` las escribe.

`crt-static` va en `.cargo/config.toml`: el `.exe` no depende del runtime de Visual C++, y Actions lo comprueba y además arranca el juego.

## Arquitectura

| Módulo | Qué hace |
| --- | --- |
| `main.rs` | Arranque, ventana, registro en `michaels-plus.log`, F11. `build(app, carpeta)` monta los plugins; las pruebas lo usan sin guardar nada |
| `state.rs` | `Screen`, `Modal`, `Lobby` (deporte, actividad, participantes, nivel, momento del día), `Seats` (8 asientos: personas y CPU), `Session` (jugadores de la partida) |
| `catalog.rs` | Tipos `Sport` (15), `ActivityId` (24), `SportDef`, `Spec`, `Badge`, `Champion`. Las fichas están en cada deporte |
| `sports/<deporte>/` | Un deporte: su ficha (`DEF`), sus reglas puras con tests, su escena y su juego. **Nada de fuera de la carpeta sabe cómo es por dentro** |
| `play/` | El marco común (ver abajo): `mod` (fases), `court` (`Court`), `views` (pantalla dividida: `Cameras`), `hud`, `tutorial`, `intro` (presentación), `results`, `replay`, `crowd`, `fx`, `movers`, `ball` (pelota visible de lejos), `cue` (pistas y carteles por delante de todo), `call` («¡Te toca!»), `hail` (quién gana), `cheers` (reacciones del móvil) |
| `motion/` | Gestos: `mod` (tipos y ejes), `detect` (funciones puras de muestras a `Act`; `Tracker::now` es el móvil en este instante), `touch` (lo mismo desde el dedo y el teclado), `lag` (lo que tarda la raqueta en moverse) |
| `island/` | Isla Brisa: un solo mundo en metros; `venue(deporte)` da la sede y `settle` coloca la isla para que esa sede quede en el origen, mirando a −Z |
| `island/trees`, `shrubs`, `meadow`, `flora`, `zones` | La vegetación: formas de cada especie, matas, la alfombra de alrededor de la cámara, dónde crece cada cosa y las zonas |
| `pulse.rs` | Calidad automática: mide los fotogramas y decide `Picture` (calidad, resolución del 3D y vistas), que leen cielo, cámaras y público; registro y rótulo de `F3` |
| `progress/` | Habilidad, insignias, récords: `skill` y `badges` son fórmulas puras |
| `training/` | Los 15 retos con medalla (`Drill`) |
| `tour.rs` | «Tarde en la isla»: el torneo de 3, 5 o 7 pruebas |
| `desktop.rs`, `build.rs` | Lo de Windows: una sola copia, pantalla encendida y aviso de error; icono y versión del `.exe` |
| `input.rs` | Teclado y ratón → `Nav` (menús) y `Move`/`Controls` (juego) |
| `storage.rs` | `avatars.json`, `progress.json`, `records.json` y `settings.json` junto al ejecutable; escritura atómica y tolerante a archivos viejos o rotos |
| `audio.rs`, `music.rs`, `deck.rs` | Efectos sintetizados (`Sfx`), banda sonora de la carpeta del usuario (`Cue`) y tocadiscos con fundidos |
| `geo.rs`, `textures.rs`, `surface.rs` + `shaders/`, `kit.rs` | Mallas por código (`Geo`), texturas procedurales (`Tex`), material mate y agua, y `Kit` para crear cosas |
| `sky.rs`, `decor.rs`, `props.rs` | Sol, bruma y nubes (`Look`); agua, muros, gradas y piezas de decorado; objetos sueltos |
| `booth.rs`, `podium.rs` | Retratos, iconos y fotos de las tarjetas; podio y confeti |
| `avatar/` | `spec` (rasgos), `rig` (23 huesos), `body`, `hair`, `build`, `face`, `anim` |
| `network/` | `server` (axum + tokio en su hilo, HTTP y HTTPS), `tls`, `protocol`, `outbox`, `limits` (topes por IP y por móvil), `menu` (botones de cada pantalla para el móvil 1), `sync` (asientos, vistas, gestos), `web/` (el mando: `index.html` es el esqueleto y `server::PAGE` le mete dentro `estilo.css`, `avatar.js`, `mandos.js` con el dibujo y el tacto de cada gesto, y `app.js`) |
| `ui/` | `mod` (acciones y flujo), `screens`, `people` (entrenamiento, perfiles, récords), `padtest`, `overlays`, `icons` (dibujados por código), `anim` (entradas, salidas, gráficas y sonidos a su tiempo), `widgets`, `nav`, `corner`, `morph`, `scenery` (cámara y fondos), `world` (rótulos sobre el 3D) |
| `playtest.rs` | Partidas enteras sin ventana, con 1 y con el máximo de jugadores |
| `shots.rs` | Capturas |

Flujo: Título → Sala (QR) → Avatares → Deportes (+ Entrenamiento, Perfiles, Récords, Opciones) → Actividad → Preparar → **Partida** [tutorial → presentación y centrar → 3, 2, 1 → juego → resultados] → revancha o menú.

### El contrato de una actividad

Un deporte declara `DEF: SportDef` en `sports/<deporte>/mod.rs`. Cada `Spec` lleva textos, jugadores, gesto, mandos, opciones, marca, umbrales y **5 insignias**. En su `plugin`:

```rust
play::install(app, ActivityId::Golf, setup, play);
```

- `setup` corre al entrar, con la isla ya colocada en su sede: **el origen es la sede y se juega hacia −Z**. Monta la escena bajo `fx::scene_root` e inserta su recurso con el estado inicial (todo desde cero: también sirve para la revancha).
- `play` corre en cada fotograma de la fase `Play`, nunca durante una repetición. Pide un `Court`:
  - `court.moves()` son los gestos de las personas (`Grab`, `Drop`, `Throw(Swing)`, `Swing(Swing)`, `Stroke`, `Hop`, `Key`), ya iguales vengan de sensores, dedo o teclado. `court.control(i)` es el estado continuo (`aim`, `lean`, `wheel`, `blade`, `grip`, `held`, `draw`). `court.hand(i)` es la orientación del móvil sin esperas, para lo que se ve moverse con la mano (la raqueta de tenis: `AvatarAnim::racket`).
  - `court.pad(i, título, texto, activo, Pad::new(gesto).grip("…").keys(…).hint(…).gauge(…))` pone el mando en cada fotograma; `court.watch` para quien mira. Solo llegan gestos de quien tiene el mando **activo**.
  - `court.bot(i)` dice si lo lleva la CPU ahora mismo; `court.prowess(i)` lo bien que juega (0–1; el campeón, 1).
  - Por turnos: `court.begin_turn(i)`, luego `court.ready()` hasta que diga que sí (pide centrar el mando), y `court.turn_time()`. **Todo turno tiene un tope de tiempo**: si la persona no hace nada, se tira solo.
  - `court.hud` (`scores`, `notes`, `clock`, `subtitle`, `facts`, `gauges`, `hint`) es el marcador, y `court.hud.pin(nombre, k, vista, esquina, Piece::…)` pone piezas hechas (reloj, viento, mapa, vueltas, golf, béisbol, asaltos…) que se apartan solas y respetan la pantalla dividida; lo que no quepa se dibuja con `ui::canvas`.
  - `court.stat(i, "strikes", 1.0)` y `court.best(...)` juntan los datos de las insignias; los nombres son los de `Badge::test`.
  - `court.finish(rank(&marcas, menos_es_mejor, |i| detalle))` acaba. El marco pone podio, récord, habilidad, insignias y revancha.
- Reglas en funciones puras con tests, aparte de la escena.
- `poster` es la foto de la tarjeta y `venue` las instalaciones fijas que se ven también desde el aire.
- Está terminada cuando la juega `playtest.rs` con 1 y con el máximo, tiene tests de reglas y de gestos, y sus capturas están revisadas. Entonces `ready: true`.

### Gestos y ejes

El móvil solo envía datos (~60 Hz, en lotes): marca de tiempo, cuaternión, velocidad angular y aceleración. **Los gestos se detectan en el PC**, en `motion/detect.rs`. Los ejes del W3C (x este, y norte, z arriba) pasan a la escena como (x, z, −y): identidad = móvil tumbado boca arriba con el borde superior hacia la tele. El eje largo del móvil es −Z. «Centrar» guarda solo el giro horizontal como cero. `rotationRate` da alpha, beta y gamma sobre x, y, z, y el iPhone da la aceleración con el signo contrario: la web lo iguala y `tests/mando/mandos.js` lo comprueba.

Las trazas van en `tests/traces/*.json` y se vuelven tests solas (`motion/trials.rs`); las `sintetica-*` salen de un brazo simulado. **Para grabar una de verdad**: en el móvil, con los sensores activados, mantener pulsado «Conectado» 2 segundos, elegir el gesto y, si se sabe, la fuerza y hacia dónde (en el tenis, adónde se quiere mandar la bola), «Empezar», hacerlo tantas veces como se haya dicho y «Descargar».

### Detalles que conviene saber

- La interfaz se maqueta en un lienzo de **1280×720** y `UiScale` lo ajusta. Textos de 20 px o más.
- Toda acción pasa por `Activate(UiAction)`, venga del ratón, del teclado o del móvil. El primer botón de cada pantalla en `network/menu.rs` es el principal.
- Lo de una escena lleva `SceneRoot` (`fx::loose`) y desaparece al salir **y en la revancha** (`DespawnOnExit` solo no basta: de `Match` a `Match` no actúa). `Ttl(segundos)` borra algo pasado un tiempo.
- `Geo::tex(Tex::…)` elige la textura de lo que se añada después. En terreno y mar, el color de vértice son pesos de mezcla.
- Toda `Camera3d` lleva su `Tonemapping` explícito.
- Lo elegido en Opciones es `Settings::quality` (`Choice`); lo que se dibuja, `pulse::Picture`. Con el 3D reducido o la pantalla dividida, cada vista va a su imagen y la interfaz se pinta encima a resolución completa (`play/views.rs`).
- `island/far.rs` simplifica solo las mallas pesadas cuando se ven de lejos: las de cada `venue` y las de la partida, jugadores y equipo incluidos (con tres o cuatro vistas, antes). Lo brillante (`mats.gold`) no pasa por ahí: hazlo ligero al crearlo.
- **Plantas**: el `MeshTag` lleva el viento y el tono (`flora::tag`); la cuenta del tono está repetida en `flora::toned` y en el sombreador. Lo recortado (`Tex::Sprig` y las siguientes) va en `mats.leaf`, sin sombra propia.
- `surface.wgsl` compila una versión por `Kind`: lo de un tipo va en su `#ifdef`, y las lecturas de textura, solo donde se vean. Para medir: `ONLY=isla-coste` (ver `shots.rs::cost`).
- **Nada de mallas ni materiales nuevos en cada golpe**: `kit.cached`, `kit.cached_kind` o `kit.material`. Una sola luz con sombras: el sol.
- **Sombras baratas**: lo que se repite mucho o tiene mucho detalle lleva `NotShadowCaster` y, aparte, una malla sencilla con el material `mats.shade`, que solo da sombra. `island/far.rs` se lo pone solo a los jugadores y a lo que tiene muchos polígonos. Que la sombra se vea hay que mirarlo en una captura.
- `Kit` tiene `ResMut<Assets<Image>>`: no pidas ese recurso en el mismo sistema.
- **Un panel abierto se retoca, no se rehace** (`ui/morph.rs`). Tocar un recurso cada fotograma sin cambiarlo redibuja toda la interfaz: compara antes de escribir.
- Con una ventana abierta en partida `Time<Virtual>` se para: esa es la pausa. La interfaz y el sonido usan `Time<Real>`.
- Las piezas de `Geo` llevan menos lados cuanto más finas son; para lo menudo que se repite, `stem` y `slat`.
- En la capa `Tex::Water`, el verde y el azul son la inclinación de los rizos, no color (`textures::lean`).
- `Geo::build` comprueba en las pruebas que no haya `NaN`. En `Geo::surface` la cara visible la da du × dv.
- La letra del juego no tiene flechas, corazones, estrellas ni círculos: con palabras o dibujados.
- Un avatar mide 1,8 y mira hacia +Z en reposo; para que mire a la pista, gíralo.
- El servidor no toca el mundo de Bevy: manda `NetEvent` por un canal y `sync` los aplica.
- `clippy` avisa del código sin usar: se borra. Lo que solo usan las pruebas lleva `#[cfg(test)]`.

## Estilo visual

- PBR **mate** (rugosidad desde 0,72 salvo agua y metal), texturas procedurales ricas, agua animada con espuma, sol con sombras reales, cielo con nubes y bruma. 60 FPS a 1080p en una integrada moderna, con ajuste de calidad; instancing para vegetación y público.
- Avatares estilizados de proporción humana, con ropa deportiva lisa.
- **Animación por código en todo**: anticipación y seguimiento en cada golpe, celebraciones y decepciones, público, cámaras de presentación, repeticiones, muelles, partículas. Nada se teletransporta ni se queda rígido.
- Menús luminosos con bisel, degradado suave y reflejo superior: turquesa, coral y blanco. Nada plano ni genérico.
- Tipografía Outfit (Medium y ExtraBold), en la tele y en el móvil.
- Colores de jugador: azul, rojo, verde, amarillo, morado, naranja, turquesa y rosa, siempre con nombre o número.
- Móvil en tema claro, `box-sizing: border-box`, `safe-area-inset`, nada cortado a 360×640. El móvil 1 tiene menú, pausa y repetir a mano.

## Conexión de los móviles

- HTTP en **7878** y HTTPS en **7443** (o los siguientes libres), con la misma web y el mismo protocolo JSON (campo `t`; fuente: `network/protocol.rs`). El QR lleva por defecto al modo con sensores (HTTPS).
- `conn_id` generacional, `player_token` en `localStorage`, latido cada 3 s del móvil y 5 s del servidor, reconexión infinita, buzón (`Outbox`) que guarda solo lo último y no desconecta a nadie por lento, WakeLock y «Reconectar».
- El eco del latido lo da el hilo del servidor, **nunca Bevy**.
- La web tiene **una sola** conexión a la vez.
- **Certificado persistente** en `%LOCALAPPDATA%\MichaelsPlus\` (nunca en la carpeta portable), de menos de 825 días; se regenera si cambia la IP.
- Si el WebSocket no abre, la web pasa sola a **POST por HTTPS + Server-Sent Events**, con el mismo protocolo y el mismo `player_token`.
- CA local opcional, nunca por defecto y limitada con *name constraints* a redes privadas.
- `requestPermission()` de movimiento y orientación, desde el mismo toque de «Activar sensores».
- El iPhone no vibra desde la web: responde con sonido y color.
- Todo lo que llega de un móvil se valida: nombres limpios, rasgos dentro de rango y mensajes de tamaño limitado.
