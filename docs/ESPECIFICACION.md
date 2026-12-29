# Michael's Plus v0.1.0

Vas a crear **Michael's Plus**: un juego deportivo 3D de código abierto (MIT), en Rust nativo con Bevy, para un PC con Windows conectado a la tele del salón, usando los móviles de casa (iPhone y Android) como mandos de movimiento. Todo ocurre en **Isla Brisa**, una isla paradisíaca original. Textos para el jugador en español de España; identificadores en inglés y comentarios en español.

Yo no compilo nada en mi PC: todo sale de GitHub Actions como `.exe` portable. Trabaja directamente en `main`.

## 0. El encargo (léelo primero)

Quiero **de una sola tirada** una primera versión extremadamente completa, la **v0.1.0**: los 15 deportes y las 24 actividades jugables, con muy buenos gráficos y animaciones, conexión de los móviles por QR y todo listo para que yo solo tenga que ir a GitHub → Releases, crear una nueva con la tag `v0.1.0`, publicarla y que aparezca el `.exe` para Windows.

- **No pares a pedirme confirmación ni a que pruebe nada.** Toma tú las decisiones, apúntalas en `docs/PROGRESO.md` y sigue hasta terminar. Esto incluye el plan: escríbelo y continúa.
- **Monta un equipo de agentes** (equipos de agentes si tu entorno los tiene; si no, subagentes en paralelo) como describe el apartado 9. Te autorizo a usar todos los que hagan falta.
- En el primer commit crea `CLAUDE.md` (reglas y arquitectura de este prompt, sin perder ninguna), `docs/ESPECIFICACION.md` (este prompt entero) y `docs/PROGRESO.md` (hecho, pendiente, decisiones y qué debo probar). Una sesión nueva debe poder seguir solo con esos tres archivos.
- Haz commit y push a menudo. `main` debe compilar y ser publicable en todo momento.
- **Nada a medias.** El objetivo es que las 24 actividades se jueguen. Si de verdad no llegas a alguna, muéstrala como «Próximamente» y dímelo claramente. Ningún botón sin función.
- Antes de cada commit en `main`: `cargo clippy --all-targets` sin avisos, `cargo test` en verde y comprobación cruzada de Windows. Después, revisa que GitHub Actions termine en verde y arregla lo que falle.
- Nunca digas que algo funciona en un móvil real o en Windows si no se ha probado ahí. Di qué has verificado y qué debo probar yo.

## 1. Base de partida: Michael's Party

Clona `https://github.com/miguelserrac/Michael-s-Party` en una carpeta fuera de este repositorio. Es mío y es MIT. **Solo lectura: no hagas commits ni push allí.** Lee su `CLAUDE.md` antes de escribir código.

Cópialo y adáptalo como base:

| Qué | Dónde está allí |
| --- | --- |
| Servidor, TLS, protocolo, buzón, reconexión y latidos | `src/network/` |
| Arranque, estados, asientos humanos y CPU, entrada | `main.rs`, `state.rs`, `input.rs` |
| Avatares, estudio en el móvil, `avatars.json` | `src/avatar/`, `storage.rs` |
| Audio, música del usuario y fundidos | `audio.rs`, `music.rs`, `deck.rs` |
| Materiales, texturas, geometría, cielo | `surface.rs`, `shaders/`, `textures.rs`, `geo.rs`, `sky.rs`, `kit.rs` |
| Interfaz de cristal con bisel, foco y ventanas | `src/ui/` |
| Capturas y partidas completas sin ventana | `shots.rs`, `playtest.rs` |
| Fuente Outfit (con su `OFL.txt`), CI y `crt-static` | `assets/fonts/`, `.github/`, `.cargo/` |

No copies minijuegos, tablero ni modos de fiesta. Puedes mirar `giant_bowling.rs`, `coop_triple_shots.rs` y `lightning_pong.rs` como referencia.

Mantén la **misma versión de Bevy que la base (0.18.1, fijada)**. No migres de versión sin preguntarme. Cambia nombre, puertos si hace falta, archivo de registro y textos. Sube `Cargo.lock`.

## 2. Reglas que no se rompen

1. Un solo ejecutable autónomo. Modelos, texturas y sonidos por código; web y fuentes incrustadas; QR en memoria. Sin Internet en ningún momento.
2. Identidad 100 % propia: ningún nombre, logotipo, personaje, música, sonido, mapa ni composición de pantalla de juegos comerciales. Ni en el juego, ni en el código, ni en el README.
3. El repositorio no lleva música. La carpeta es opcional y la elige el usuario. `rfd` solo en `[target.'cfg(windows)'.dependencies]`.
4. Todo se puede jugar tocando la pantalla. Los sensores mejoran, nunca son obligatorios.
5. `N` jugadores totales, `H` móviles humanos: exactamente `N - H` CPU. Un asiento sin móvil lo juega la CPU. Nada se queda esperando a nadie salvo las instrucciones.

## 3. Móviles: conexión y sensores

Conserva de la base: `conn_id` generacional, `player_token` en `localStorage`, ping y pong (3 s y 5 s), reconexión infinita, buzón que no se desconecta por lentitud, WakeLock y botón «Reconectar».

Cambios obligatorios:

- **Certificado persistente.** La base lo genera en memoria en cada arranque y el móvil vuelve a avisar. Guárdalo en `%LOCALAPPDATA%\MichaelsPlus\` (nunca dentro de la carpeta portable). Si cambia la IP, regenera el certificado. Vigencia menor de 825 días.
- **iPhone.** Safari puede aceptar la página con certificado autofirmado y rechazar el `wss`. Sirve HTTPS y WSS en el mismo puerto y, si el WebSocket no abre, pasa solo a **POST por HTTPS + Server-Sent Events**, con el mismo protocolo y el mismo `player_token`. Pruébalo en CI forzando cada transporte.
- **CA local opcional**, solo si lo anterior no basta: CA limitada por *name constraints* a redes privadas, con instrucciones en el móvil para instalarla y para quitarla. Nunca por defecto.
- El mando se sirve siempre desde el propio juego, nunca desde una web pública.
- **QR en la tele** en la pantalla de sala y accesible desde la pausa. Por defecto lleva al modo con sensores (HTTPS), con la dirección escrita debajo, la opción de modo estándar (HTTP, solo táctil) y un selector de red si el PC tiene varias.
- Pantalla «Prueba de mando» en la tele: muestra si llegan datos, a qué frecuencia, por qué transporte y un móvil 3D que copia al real. Será mi forma de diagnosticar un fallo.
- En Opciones, sensibilidad de los gestos por jugador: los umbrales saldrán sin afinar con móviles reales.
- Botón «Activar sensores» que llama a `DeviceMotionEvent.requestPermission()` y a la de orientación si existen, desde el mismo toque.
- **Flujo de movimiento:** orientación como cuaternión, velocidad angular, aceleración y marca de tiempo del móvil, a unos 60 Hz en lotes pequeños, solo cuando el deporte lo pide. Normaliza signos de ejes entre iOS y Android. La base envía inclinación a 25 Hz: no basta.
- **Los gestos se detectan en el PC**, en funciones puras con tests. El móvil solo envía datos.
- **Centrar mando:** un toque guarda la orientación actual como cero (apuntando a la tele). Se repite antes de cada turno.
- **Grabadora de movimientos:** pantalla oculta del mando que graba un gesto con su etiqueta y lo descarga como JSON. Las trazas que yo suba van a `tests/traces/` y se convierten en tests.
- El mando no debe depender de la orientación de pantalla (gira al hacer un swing). El iPhone no vibra desde la web: responde con sonido y color.
- Seguridad: antes de cada deporte de swing, aviso de correa o funda. **Se suelta un botón de la pantalla, nunca el móvil.**
- Móvil en tema claro, `box-sizing: border-box`, `safe-area-inset`, sin nada cortado a 360×640. El móvil 1 tiene botones directos de menú, pausa y repetir.

## 4. Gráficos

- PBR **mate** (rugosidad desde 0,72 salvo agua y metal), texturas procedurales ricas (hierba, arena, roca, madera, pista, tablones barnizados de bolera), agua animada con espuma, sol con sombras reales, cielo 3D con nubes y bruma.
- Mallas y materiales compartidos; instancing para vegetación y público. **60 FPS a 1080p** en una gráfica integrada moderna, con ajuste de calidad.
- Avatares estilizados de proporción humana (Chico y Chica), ropa deportiva lisa, peinados y color de ojos, creados desde el móvil.
- **Animaciones** por código en todo: avatares con anticipación y seguimiento en cada golpe, celebraciones y decepciones, público, cámaras de presentación y repeticiones de las mejores jugadas, transiciones de menú con muelle, partículas e impactos. Nada se teletransporta ni se queda rígido.
- Menús luminosos con bisel, degradado suave y reflejo superior. Turquesa, coral y blanco. Nada plano ni genérico. Textos de 20 px o más sobre un lienzo de 1280×720.
- Capturas: cada pantalla y cada deporte tienen su toma en `shots.rs`. Genéralas en la sesión y en CI (Vulkan por software, `mesa-vulkan-drivers`), súbelas como artefacto y **míralas** antes de dar algo por terminado.

## 5. Isla Brisa

Isla en forma de herradura alrededor de una bahía, casi cerrada por un gran puente. Un solo mundo que comparten todos los deportes y que se puede sobrevolar.

| Zona | Deportes |
| --- | --- |
| Volcán dormido y cascada (norte) | Paracaidismo |
| Río | Piragüismo |
| Terrazas | Golf y disco |
| Paseo marítimo | Bolera y tenis de mesa |
| Polideportivo | Tenis, baloncesto, boxeo y béisbol |
| Ruinas | Esgrima y tiro con arco |
| Bahía | Moto de agua y wakeboard |
| Puente y carretera costera | Ciclismo |
| Faro (punta este) | Mirador |

Reparte 80 puntos de interés descubribles desde el aire, algunos solo de día, al atardecer o de noche.

## 6. Flujo y marco común

Título → Sala con QR → Avatares → Menú de deportes (con Entrenamiento, Récords y Opciones) → Actividad → Jugadores y nivel CPU → Tutorial → Centrar mando → Partida → Resultados → Revancha o menú.

Cada actividad implementa el mismo contrato: ficha, tutorial animado de unos 10 s (un móvil 3D haciendo el gesto, con intento de práctica, saltable y repetible desde la pausa), mando de sensores, mando táctil, CPU con 3 niveles, HUD, resultados, récord, puntos de habilidad y 5 insignias.

## 7. Actividades

| # | Deporte y actividades | Jugadores | Gesto con sensores | Táctil | HUD |
| --- | --- | --- | --- | --- | --- |
| 1 | **Bolos**: 10 entradas · 100 bolos · efecto y obstáculos | 1–8, turnos | Mantener botón, balancear atrás y adelante, soltar; la muñeca da el efecto | Deslizar; curva = efecto | Hoja, turno, velocidad, efecto |
| 2 | **Tenis**: dobles a 1, 3 o 5 juegos | 1–4 | Swing; el momento decide la dirección; el juego mueve al avatar | Deslizar a tiempo | Marcador, saque |
| 3 | **Tenis de mesa**: partido · reto de devoluciones | 1–2 | Golpe corto; girar la muñeca da efecto | Toque y dirección | Marcador, racha |
| 4 | **Tiro con arco**: recorrido de dianas con viento | 1–8, turnos | Apuntar con giroscopio; mantener para tensar, soltar | Arrastrar y soltar | Flechas, viento, puntos |
| 5 | **Esgrima**: duelo en plataforma sobre el agua · cortes en la dirección pedida · asalto por oleadas | 1–2; asalto 1 | La hoja copia la orientación; botón para bloquear en ángulo | Deslizar y mantener | Aguante, asalto |
| 6 | **Golf**: 3, 9 o 18 hoyos | 1–8, turnos | Swing atrás y adelante; el giro da efecto | Arrastrar atrás y soltar | Hoyo, par, viento, palo, fuerza |
| 7 | **Disco**: con perro a dianas · golf con disco | 1–8, turnos | Mantener, gesto plano, soltar; la inclinación curva | Deslizar; dos dedos inclinan | Viento, distancia, tiros |
| 8 | **Baloncesto**: triples · 3 contra 3 | 1–8 turnos; 1–4 | Coger con botón, tiro hacia arriba, soltar | Deslizar arriba | Puntos, reloj, balones |
| 9 | **Béisbol**: 3 entradas, bateo y lanzamiento | 1–4 en 2 equipos | Swing para batear; gesto y botón de tipo para lanzar | Toque; deslizar | Entradas, strikes, bolas, outs, bases |
| 10 | **Boxeo**: 3 asaltos | 1–2 | Puñetazo con el móvil (un puño por gesto, alternos); inclinar esquiva | Botones | Vida, aguante, asalto |
| 11 | **Piragüismo**: velocidad · versus | 1–4 | Paladas alternas a cada lado | Dos botones | Tiempo, puesto |
| 12 | **Wakeboard**: saltos y trucos | 1–8, turnos | Inclinar para cruzar la estela; tirón arriba para saltar | Deslizador y botón | Puntos, combo |
| 13 | **Moto de agua**: eslalon · versus | 1–4 | Móvil horizontal como manillar; botón de gas | Volante | Tiempo, boyas, minimapa |
| 14 | **Ciclismo**: ruta · versus | 1–4 | Balancear al ritmo para pedalear, inclinar para girar; aguante limitado | Toques alternos | Puesto, aguante, minimapa |
| 15 | **Aire**: paracaidismo · sobrevuelo libre · combate de globos | 1–4 | El móvil es el cuerpo o el avión | Joystick | Altura, puntos descubiertos |

Con varios jugadores simultáneos usa pantalla dividida (hasta 4) cuando la vista común no baste. Los demás miran y reaccionan.

**Entrenamiento:** 15 retos cortos con medallas de bronce a platino, 3 por cada uno de estos: tenis (devolver, sincronizar, puntería), béisbol (jonrones, control, bateo), bolos (semiplenos, potencia, efecto), golf (putt, llegar al green, puntería) y boxeo (saco, esquivar, golpear).

**Test de forma:** 3 retos al azar, una vez al día por perfil; índice de 0 a 100 con triángulo de equilibrio, velocidad y resistencia, y gráfica de evolución. Sin afirmaciones médicas.

## 8. Progresión

- Habilidad por deporte y perfil, de 0 a 2000, según resultado y nivel del rival. **PRO** a 1000 y **Leyenda** a 2000, con aspecto especial del material. Las actividades en solitario puntúan por umbrales.
- Gráfico de evolución animado después de cada partida.
- Un campeón CPU con nombre propio por deporte a partir de 1500.
- 5 insignias originales por actividad (120): puntuación, partida perfecta, racha, gesto concreto, campeón, acumulado o secreto.
- Récords por actividad. Público que crece con el rango.
- Fórmulas en módulos puros con tests. JSON junto al ejecutable, con escritura atómica y tolerante a archivos antiguos o dañados.

## 9. Equipo de agentes

Tú eres el director: defines contratos, repartes, integras y eres el único que hace commit en `main`. Cada agente recibe este documento, sus archivos propios y un criterio de terminado. Evita que dos agentes editen el mismo archivo (o usa worktrees) y no lances varias compilaciones pesadas a la vez: el disco y la CPU de la sesión son limitados.

| Ola | Quién | Qué |
| --- | --- | --- |
| 1. Base | Tú solo | Copia y limpieza, contrato común de las actividades, protocolo de sensores, `release.yml`, primer `.exe` en verde |
| 2. Cimientos | Agentes de red y sensores; isla y gráficos; avatares y animación; interfaz y progresión | Certificado, dos transportes, gestos, Isla Brisa, menús, tutoriales |
| 3. Primeros deportes | Un agente por deporte | Bolos, Tenis y Tiro con arco como referencia de calidad. Intégralos antes de seguir |
| 4. Resto | Un agente por grupo | Raqueta y combate (tenis de mesa, esgrima, boxeo); campo (golf, disco); equipo (baloncesto, béisbol); agua (piragua, wakeboard, moto); ruta y aire (ciclismo, aire) |
| 5. Extras | Un agente | Entrenamiento, test de forma, insignias, público |
| 6. Auditoría | Agentes distintos de los autores | Código y errores; capturas (aspecto, recortes, legibilidad desde el sofá); jugabilidad de cada actividad; reconexión y ambos transportes. Corrige y vuelve a auditar |

Una actividad está terminada cuando cumple el apartado 6 entero, la juega `playtest.rs` con 1 y con el máximo de jugadores, tiene tests de reglas y de gestos (con trazas sintéticas), y sus capturas están revisadas.

## 10. CI y publicación de la v0.1.0

- Versión `0.1.0` en `Cargo.toml`, `Cargo.lock` subido y `LICENSE` MIT.
- `.github/workflows/release.yml`, con `permissions: contents: write`: en cada push a `main`, tests en Linux y compilación en Windows con `--locked`, comprobando que el `.exe` no depende del runtime de Visual C++, y artefacto descargable. **Al publicar una Release**, compila y adjunta `MichaelsPlus.exe` y también `michaels-plus-windows-x86_64.zip` (con el `.exe` y el README). No crees tú la tag ni la Release: lo hago yo.
- En la sesión Linux instala `libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev pkg-config`. Para la comprobación cruzada de Windows sigue las órdenes del `CLAUDE.md` de Michael's Party.
- README en español: descargar, aviso de SmartScreen, permiso del cortafuegos (red privada), escanear el QR en iPhone y Android, y música.

**No des el trabajo por acabado** hasta que el último commit de `main` esté en verde en Actions y el artefacto contenga el `.exe`. Entonces dime: que ya puedo crear la Release `v0.1.0`, qué está completo y qué no, una lista corta de cosas que probar en el salón y qué trazas de movimiento necesitas que grabe.

Empieza ya por la ola 1.
