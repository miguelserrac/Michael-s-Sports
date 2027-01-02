# Progreso

Se actualiza con cada tanda. El encargo está en `ESPECIFICACION.md`; las reglas y la arquitectura, en `../CLAUDE.md`.

## v0.3.0: Isla Brisa, un mundo abierto

| Fase | Qué | Estado |
| --- | --- | --- |
| 0. Punto de partida | Capturas fijas y medidas de la isla de la 0.2.0 | Hecha |
| 1. Vegetación | 18 especies de árbol con siluetas propias, 10 zonas, sotobosque, hierba y viento | Hecha |
| 2. Terreno, pueblo y vida | | En marcha |
| 3. Las sedes dentro de la isla | | Pendiente |
| 4. Moverse por la isla | | Pendiente |
| 5. El coche | | Pendiente |
| 6. Mapa y teletransporte | | Pendiente |
| 7. Motivos para pasear | | Pendiente |
| 8. Auditoría | | Pendiente |

### El listón (fase 0)

Las vistas fijas son `fija-aire-*` y `fija-pie-*` en `shots.rs`: 19 sitios y las 15 sedes, de día, al atardecer y de noche (`TIME=0|1|2`). Así se repiten:

```bash
SHOTS=/tmp/fotos ONLY=fija TIME=0 cargo test shots -- --ignored
SHOTS=/tmp/fotos ONLY=isla-coste PLAYERS=1 PEOPLE=1 VISTAS=pie-faro,pie-selva,play-tenis@4 cargo test shots -- --ignored --nocapture
```

Medido aquí, con Vulkan **por software**, a 1280×720 y calidad media: sirve para comparar una versión con otra, no para saber los FPS de una tele. La primera vista de cada tanda solo calienta y no cuenta.

| Vista | Procesador | Triángulos en la imagen | En las sombras |
| --- | --- | --- | --- |
| Aire, desde arriba | 2853 ms | 1044k | 119k |
| Aire, este | 2313 ms | 327k | 516k |
| A pie, prado | 1652 ms | 244k | 484k |
| A pie, cascada | 1655 ms | 214k | 526k |
| A pie, bosque | 1902 ms | 176k | 573k |
| A pie, pueblo | 2287 ms | 731k | 931k |
| A pie, terrazas | 1420 ms | 391k | 708k |
| A pie, tenis | 1913 ms | 483k | 655k |
| Golf | 1292 ms | 205k | 401k |
| Disco | 1522 ms | 359k | 558k |
| Boxeo | 1430 ms | 254k | 637k |
| Bolos | 3107 ms | 545k | 798k |
| Tenis | 2675 ms | 510k | 672k |
| Tiro con arco | 4337 ms | 828k | 809k |
| Wakeboard | 2275 ms | 746k | 606k |
| Moto de agua | 1690 ms | 538k | 734k |
| Piragua | 2727 ms | 437k | 806k |
| Sobrevuelo | 2643 ms | 600k | 577k |
| Tenis de mesa | 1780 ms | 325k | 864k |
| Béisbol | 3890 ms | 642k | 840k |
| Esgrima | 2215 ms | 465k | 592k |
| Baloncesto | 2323 ms | 343k | 700k |
| **Ciclismo, una persona** (tope para explorar) | 1715 ms | 514k | 1394k |
| Ciclismo, cuatro y ocho vistas | 3915 y 4057 ms | | |
| Moto de agua, cuatro y ocho vistas | 3620 y 4857 ms | | |
| Piragua, cuatro vistas | 5440 ms | | |

- Arranque (programa de pruebas, hasta la primera imagen): 6,3 s y 950 MB. En la máquina Windows de Actions, unos 3,4 s hasta crear la ventana.
- Memoria tras recorrer las vistas: entre 1,9 y 2,3 GB, con la tarjeta gráfica simulada dentro.
- `MichaelsPlus.exe`: 68.531.712 bytes (65,4 MiB); el zip, 24.575.856.

### Vegetación (fase 1)

- **Árboles** (`island/trees.rs`): 18 especies con 2 a 5 formas cada una. Cada árbol son dos mallas, la maciza (tronco y corazón oscuro) y la de hojas recortadas, más una tercera muy sencilla que solo da sombra. Dos vecinos nunca comparten forma, tamaño y tono: lo comprueba una prueba.
- **De lejos**: los árboles de cada parcela de 60 m son una sola malla. Ya no hay puntitos: la versión de lejos entra escondida dentro del árbol de verdad, que encoge un poco al irse (`MeshTag`, en `flora.rs` y `surface.wgsl`).
- **Zonas** (`island/zones.rs`): selva, pinar, playa, manglar, pueblo, ruinas, terrazas, prado, volcán y bosque claro, cada una con sus árboles, sus arbustos y su hierba.
- **Alfombra** (`island/meadow.rs`): hierba, flores, helechos, setas, hojas y piedras alrededor de cada cámara que esté a ras de suelo. No se guarda: sale siempre igual en el mismo sitio.
- El golf y el disco siguen usando los árboles como obstáculos, con sus calles despejadas.
- Coste, las dos versiones medidas una detrás de otra: golf −4 %, boxeo +5 %, tenis +2 %, disco −17 %, piragua +9 %; arranque +3 %.
- Para mirarla: `ONLY=especie` (cada especie en fila) y `ONLY=ojo OJOS="x,alto,z,mx,malto,mz,campo …"` (cualquier encuadre; `TIME` y `CALIDAD` eligen hora y calidad).

## v0.2.0, por fases

| Fase | Qué | Estado |
| --- | --- | --- |
| 0. Verde | Esperas del mando con su error de verdad (20 de 20 en `caminos.js ocho` y en `prueba.js ws`); el `.exe` solo sale si pasan clippy, las pruebas y el mando | Hecha |
| 1. Salón | Retos de campeones que siempre se pueden jugar; reacciones en la tele; una sola copia; pantalla completa recordada, salir, pantalla encendida y registro anterior; entrada con sensores o tocando; límites en la red de casa | Hecha |
| **Tenis con el móvil** (prioridad) | La raqueta de la tele copia el móvil y la bola va hacia donde se lleva el golpe. Ver «El movimiento del tenis» | Hecha; a la espera de que el autor la pruebe. Hasta entonces no se lleva a otros deportes |
| 2. Jugar mejor | Pelota visible (20 px como mínimo a 1080p), «¡Te toca!», ganador y desempates, tutorial que no se repite, bolos a 3, 5 o 10 entradas, ayuda por persona, pistas de 28 px con contorno por delante de los personajes, y repeticiones de jonrón, última canasta, salto de wakeboard, atrapada de Kiko, aterrizaje y llegadas | Hecha |
| 3. Gestos | Trazas con fuerza, dirección y momento; golf y bolos que no se tragan un gesto; deriva; disco con dos dedos | Hecha con trazas sintéticas |
| 4. Novedades | «Tarde en la isla», carreras con todos a la vista (hasta ocho vistas), icono y versión del `.exe`, capturas de Actions repartidas y tamaño del `.exe` | Hecha |

## El movimiento del tenis

Antes, el móvil solo decía «ahora» y «con cuánta fuerza»: la raqueta hacía una animación fija y el lado lo decidía llegar pronto o tarde. Ahora, para quien juega moviendo el móvil:

- **La raqueta está siempre como el móvil**, en el mismo fotograma en que llega el dato, sin filtros. Se adelanta con la velocidad de giro lo que ha tardado la red (hasta 0,06 s). La mano, el brazo y el tronco la acompañan; cerca de la bola, el brazo se estira y el tenista da un paso para que el cordaje pase por ella.
- **La dirección la da el golpe**: por dónde iba el barrido en lo más rápido, comparado con un golpe recto (`SQUARE` y `CORNER`, en `motion/detect.rs`). El momento solo la desvía un poco.
- **Derecha o revés**, según el lado al que se lleve la raqueta, si al tenista le da tiempo a colocarse. Armar el brazo no cuenta como golpe.
- El aro se cierra casi con la bola encima (`QUICK`, 0,07 s), y la web manda cada muestra en cuanto la tiene.
- Con el dedo, el teclado y la CPU, todo sigue como estaba.

Medido aquí, **con un brazo simulado y sin dibujar**; en un móvil y una tele de verdad está por ver:

| Qué | Cuánto |
| --- | --- |
| De llegar el dato al PC a moverse la raqueta, con la tele a 60 | 12,8 ms de media; el 95 %, en menos de 22,3 ms (3,2 ms son cálculo; el resto, esperar al fotograma) |
| Cuánto se aparta la raqueta de la mano en pleno golpe, con 8, 20 y 40 ms de red | 1,2, 2,6 y 6,3 grados (sin adelantarla, 7,9, 11,7 y 19,3) |
| Dirección, en 480 golpes sintéticos variados | 458 aciertos; los 22 fallos son golpes rectos que salen algo ladeados, y ninguno va al lado contrario |
| Dirección, en un partido entero simulado | 25 de 25 (los 4 saques cuentan por el lado que pide el brazo, no por dónde bota la bola) |

Los aciertos dicen que el cálculo hace lo que se pretendía, no que acierte con una persona: qué es un golpe «recto» es una suposición, y lo tienen que decir las trazas del autor. Al retraso hay que sumar lo que tarden el móvil, la Wi-Fi, la tarjeta gráfica y la tele (su modo juego se nota mucho). En el salón, `F3` enseña los milisegundos de la raqueta y `michaels-plus.log` los va apuntando. Para ver la dirección de cada traza grabada: `cargo test recorded_traces -- --nocapture`.

## Plan de la v0.1.0

| Ola | Qué | Estado |
| --- | --- | --- |
| 1. Base | Copia y limpieza de Michael's Party, contrato común, protocolo de sensores, menús, `release.yml` | Hecha |
| 2. Cimientos | Red y sensores · Isla Brisa y gráficos · Avatares y animación · Interfaz y progresión | Hecha |
| 3. Primeros deportes | Bolos (3 actividades), Tenis y Tiro con arco | Hecha |
| 4. Resto | Raqueta y combate · Campo · Equipo · Agua · Ruta y aire | Hecha |
| 5. Extras | Entrenamiento, test de forma, insignias, público | Hecha |
| 6. Auditoría | Código, capturas, jugabilidad, reconexión, rendimiento; corregir y repetir | Hecha |

## Hecho

- Base limpia de Michael's Party (sin minijuegos, tablero ni modos de fiesta) con otro nombre, archivos y textos.
- Contrato común (`play/`): tutorial, centrar, cuenta atrás, juego, resultados, revancha, repeticiones, marcador, podio.
- Gestos detectados en el PC con tests de trazas sintéticas; mando táctil y teclado dan los mismos gestos.
- Fichas de los 15 deportes y las 24 actividades, con sus 120 insignias y 15 campeones; 15 retos de entrenamiento.
- Habilidad, insignias y récords, con sus fórmulas en módulos puros con tests.
- Menús nuevos en la tele y en el móvil 1.
- Red y sensores: certificado persistente, WebSocket y POST + SSE con paso automático, 17 mandos táctiles a medida, grabadora de gestos y prueba con navegador en CI por cada transporte.
- Pantalla dividida (`play/views.rs`) hasta cuatro personas, y hasta ocho en Ciclismo, Moto de agua y Piragüismo. Con más vistas no se dibujan más puntos; a cambio, menos plantas, sombras más cortas y mallas ligeras antes. Aquí, con ocho vistas, el procesador gasta entre un 2 y un 17 % más que con cuatro.
- Interfaz: menús con cabecera de olas sobre la isla, iconos por código, prueba de mando, perfiles, récords, resultados con gráfica, presentación y repeticiones, piezas del marcador y sonidos de los quince deportes.
- Material deportivo (`gear`): 39 piezas con acabado normal, PRO y Leyenda.
- Isla Brisa entera, con 80 lugares por descubrir, los menús sobre ella y la entrega de premios al aire libre.
- **Bolos**: 3, 5 o 10 entradas según la gente, cien bolos, y efecto y obstáculos con diez pistas; física propia.
- **Tenis**: dobles a 1, 3 o 5 juegos, con opción «3, cara a cara» para dos personas en pantalla partida.
- **Tiro con arco**: tres recorridos de cuatro puestos, con viento.
- **Resto de los 15 deportes**: las 24 actividades se juegan, con 1 y con el máximo de personas en `playtest.rs`.
- **Entrenamiento**: 15 retos con medallas, y Test de forma diario.
- **«Tarde en la isla»** (`tour.rs`): 3, 5 o 7 pruebas elegidas o al azar, con puntos por puesto, clasificación tras cada una y ceremonia final. Todo desde el móvil 1.
- **Calidad automática** (`pulse.rs`): mide los fotogramas y ajusta la imagen; `F3` los enseña y quedan en `michaels-plus.log`. En los menús no sube, para no dar vaivenes al entrar en la partida. Jugadores, público y piezas con mucho detalle proyectan la sombra de una malla sencilla.
- **Auditoría de código**: nada se queda esperando aunque nadie toque nada (24 actividades y 15 retos), los archivos dañados o bloqueados no se pisan, y una tarde entera de partidas no acumula memoria.
- **Auditoría de jugabilidad**, con personas simuladas (niño, normal y bueno): los turnos rotan bien, los golpes flojos responden al momento, a quien no hace nada en dos turnos se le espera poco, y los campeones se dejan ganar una de cada tres o cuatro por alguien bueno.
- **Auditoría de aspecto**: menús, 24 actividades, 15 retos y vistas de la isla, de día, al atardecer y de noche.

## Pendiente

- **Umbrales que esperan trazas de verdad** (no se han tocado a ciegas): los *putts* de menos de 0,28 rad, el golf que se arma de golpe y se para, y el meneo del palo, que se parece a un *putt* suave. En el tenis, qué es un golpe «recto».
- En el tenis no hay opción para zurdos: la raqueta va siempre en la mano derecha del avatar. La dirección vale igual con las dos manos.
- **Carreras de 5 a 8**: cuando van muy pegados se tapan a ratos, y en los eslálones las piraguas llegan a atravesarse. Falta medir los FPS con ocho vistas en una gráfica de verdad.
- Bolos a ocho acabó empatado en 1 de 6 partidas simuladas: a 3 entradas solo desempatan los plenos.
- En difícil, un adulto normal gana poco en el primer recorrido de moto de agua y en el descenso de piragua.
- Un tiro de baloncesto muy exagerado puede contar dos veces; un tirón de tabla muy brusco, no saltar; y un pedaleo muy corto, no contar. Se afina con trazas de verdad.
- Wakeboard de noche: se nota una línea recta en el borde de la estela de la lancha.
- Con el modo «Solo táctil» (HTTP) el navegador no deja mantener la pantalla encendida: puede apagarse entre turnos.
- Sin medir en una gráfica de verdad: los 60 FPS a 1080p.
- Sin escuchar: los sonidos, que solo tienen tests numéricos.
- Sin probar en móviles reales ni, jugando, en Windows: los umbrales de los gestos salen de trazas sintéticas.

## Pruebas del mando con navegador

En `tests/mando/`, con el servidor de verdad: `prueba.js ws|sse|rescate` (una partida por cada camino), `caminos.js` (cortes, bloqueo, vuelta), `mandos.js` (los gestos), `vistas.js <carpeta>` (cada pantalla a seis tamaños) y `recorrido.js` (a mano: las 24 actividades reales). Las cuatro primeras corren en Actions.

## Decisiones

1. **24 actividades, no 27.** La tabla del encargo suma 24 si Piragüismo, Moto de agua y Ciclismo cuentan como una actividad cada uno, con «velocidad/ruta/eslalon» o «versus» como opción dentro de ella. Así salen las 24 actividades y las 120 insignias que se piden.
2. **Se trabaja en `main`**, como pide el encargo.
3. **La isla es un solo mundo en metros.** Para jugar, se mueve la isla de modo que la sede quede en el origen, mirando a −Z: cada deporte se programa sin saber dónde está.
4. **Perfil = avatar.** La habilidad, las insignias y las medallas son del avatar que se usa.
5. **Habilidad**: rivales CPU de 300, 800 y 1300 puntos; el campeón, 1850, y aparece a partir de 1500. Las actividades en solitario puntúan por umbrales (500, 1000 y 2000). Los retos de entrenamiento dan medallas, no habilidad.
6. **Puertos** 7878 (HTTP) y 7443 (HTTPS), como la base.
7. **Actions arranca el `.exe`** en Windows y comprueba que sirve la página del mando: compilar no basta.
8. **Sin CA local en la v0.1.0.** El certificado se conserva entre arranques y, si Safari rechaza el WebSocket, el mando pasa solo a POST + SSE por HTTPS. Instalar una CA añade riesgo y pasos; se hará solo si un iPhone real demuestra que hace falta.
9. **Ejes de `rotationRate`**: alpha, beta y gamma giran sobre x, y, z (W3C, WebKit y Chromium). El iPhone da la aceleración con el signo contrario y la web lo iguala.
10. **Dos personas no llevan el mismo avatar**, porque sus partidas irían al mismo perfil: si alguien elige el de otro, se los cambian.
11. **Repeticiones cortas** (de 2,3 a 2,9 s), que se saltan con cualquier botón; las que se repiten mucho (jonrón, Triples, Kiko y wakeboard), una por minuto como mucho.
12. **`lto = "fat"` y una sola unidad de código.** Medido en Actions: el `.exe` baja de 71,9 a 64,6 MB (un 10 %), las partidas de prueba van un 7 % más rápidas y arranca igual; a cambio, compilar en Windows pasa de 12 a 24 minutos.
13. **Las partidas de bolos cortas y las marcas con ayuda no son récord de la casa**, y la ayuda no actúa en los retos ni en las pistas con obstáculos.

## Qué debe probar el autor en el salón

Primero, la conexión:

1. **iPhone, entrar**: escanear el QR, pasar el aviso del certificado y tocar «Activar sensores». En «Prueba de mando», mirar que llegan datos y qué pone en «Vía».
2. **iPhone y Android a la vez**: bloquear un móvil 30 segundos a mitad de partida y volver; girarlo durante un golpe.
3. **Windows**: cerrar y abrir el juego (el móvil no debe volver a avisar) y cambiar de Wi-Fi con el juego abierto (hay que escanear el QR nuevo).
4. **Rendimiento**: `F3` enseña los fotogramas por segundo. Mirarlo en Ciclismo con cuatro y con ocho personas (o todas las que haya): ¿va fluido?, ¿se encuentra cada una en su ventana?
5. **Sonido**: volumen de los golpes, el público y la música.

Luego, jugar:

6. **Tenis con sensores, lo primero**: ¿la raqueta hace lo que hace la mano?, ¿va la bola hacia donde se lleva el golpe?, ¿cuenta alguna vez el gesto de armar el brazo?, ¿elige bien derecha o revés? Con `F3`, apuntar los milisegundos de la raqueta.
   **Bolos con sensores**: ¿se nota la fuerza?, ¿responde a un lanzamiento flojo?
7. **Boxeo**: ¿salen puñetazos sin querer al volver a la guardia?
8. **Lluvia de jonrones** con un golpe plano: ¿sale alguno?
9. **Un niño** contra la CPU fácil en tenis, piragua y moto, y en medio en Cortes y boxeo: ¿se divierte o se frustra?
10. **Un móvil conectado y quieto** en Bolos: al tercer turno se le espera poco, y vuelve al tocar.

11. **Desde el sofá, a 3 metros**: ¿se ve la pelota en tenis, tenis de mesa y béisbol?, ¿da tiempo a leer «Esquiva» y «¡Por un pelo!»?, ¿cansan las repeticiones?
12. **Una «Tarde en la isla»** entera, manejada solo desde el móvil 1.

Si los gestos quedan cortos o largos, en Opciones está la sensibilidad de cada jugador.

## Trazas de movimiento que hacen falta

En el móvil, con los sensores activados: mantener pulsado «Conectado» 2 segundos, elegir el gesto, «Empezar», hacerlo tantas veces como se diga y «Descargar». Los archivos van a `tests/traces/` y se vuelven tests solos. Mejor si las graban un niño y un adulto, y con los dos móviles (iPhone y Android). Por orden de importancia:

| Gesto | Qué grabar |
| --- | --- |
| Raqueta de tenis | En «Golpe de tenis» y en «Hacia» (adónde se quiere mandar la bola): 5 derechas y 5 reveses a cada sitio (izquierda, recto y derecha), 5 saques, y 5 derechas flojas |
| Puñetazo | 10 cortos y 10 fuertes, con cada mano |
| Bate | 10 planos y 10 hacia arriba |
| Bolos | 10 suaves y 10 fuertes, con cada mano |
| Pala de tenis de mesa | 10 de derecha y 10 de revés, flojos |
| Tiro de baloncesto | 10 normales y 5 exagerados |
| Golf | 10 *putts* cortos y 5 golpes largos |
| Espada | 8 cortes, uno por dirección, y 5 guardias mantenidas |
| Tirón de wakeboard | 10, cinco de ellos bruscos |
| Pedaleo y paladas | 20 segundos suaves y 20 fuertes de cada uno |
| Disco y lanzamiento de béisbol | 10 de cada uno, cinco flojos |
