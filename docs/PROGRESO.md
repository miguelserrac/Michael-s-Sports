# Progreso

Se actualiza con cada tanda. El encargo está en `ESPECIFICACION.md`; las reglas y la arquitectura, en `../CLAUDE.md`.

## v0.2.0, por fases

| Fase | Qué | Estado |
| --- | --- | --- |
| 0. Verde | Esperas del mando con su error de verdad (20 de 20 en `caminos.js ocho` y en `prueba.js ws`); el `.exe` solo sale si pasan clippy, las pruebas y el mando | Hecha |
| 1. Salón | Retos de campeones que siempre se pueden jugar; reacciones en la tele; una sola copia; pantalla completa recordada, salir, pantalla encendida y registro anterior; entrada con sensores o tocando; límites en la red de casa | En marcha |
| 2. Jugar mejor | Pelota visible, «¡Te toca!», ganador y desempates, tutorial que no se repite, bolos según la gente, ayuda por persona, pistas legibles y más repeticiones | Pendiente |
| 3. Gestos | Trazas con fuerza, dirección y momento; golf y bolos que no se tragan un gesto; deriva; disco con dos dedos | Pendiente |
| 4. Novedades | «Tarde en la isla», carreras con todos a la vista, icono y versión del `.exe`, Actions más corto y tamaño del `.exe` | Pendiente |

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
- Pantalla dividida hasta cuatro personas (`play/views.rs`).
- Interfaz: menús con cabecera de olas sobre la isla, iconos por código, prueba de mando, perfiles, récords, resultados con gráfica, presentación y repeticiones, piezas del marcador y sonidos de los quince deportes.
- Material deportivo (`gear`): 39 piezas con acabado normal, PRO y Leyenda.
- Isla Brisa entera, con 80 lugares por descubrir, los menús sobre ella y la entrega de premios al aire libre.
- **Bolos**: diez entradas, cien bolos, y efecto y obstáculos con diez pistas; física propia.
- **Tenis**: dobles a 1, 3 o 5 juegos, con opción «3, cara a cara» para dos personas en pantalla partida.
- **Tiro con arco**: tres recorridos de cuatro puestos, con viento.
- **Resto de los 15 deportes**: las 24 actividades se juegan, con 1 y con el máximo de personas en `playtest.rs`.
- **Entrenamiento**: 15 retos con medallas, y Test de forma diario.
- **Calidad automática** (`pulse.rs`): mide los fotogramas y ajusta la imagen; `F3` los enseña y quedan en `michaels-plus.log`. En los menús no sube, para no dar vaivenes al entrar en la partida. Jugadores, público y piezas con mucho detalle proyectan la sombra de una malla sencilla.
- **Auditoría de código**: nada se queda esperando aunque nadie toque nada (24 actividades y 15 retos), los archivos dañados o bloqueados no se pisan, y una tarde entera de partidas no acumula memoria.
- **Auditoría de jugabilidad**, con personas simuladas (niño, normal y bueno): los turnos rotan bien, los golpes flojos responden al momento, a quien no hace nada en dos turnos se le espera poco, y los campeones se dejan ganar una de cada tres o cuatro por alguien bueno.
- **Auditoría de aspecto**: menús, 24 actividades, 15 retos y vistas de la isla, de día, al atardecer y de noche.

## Pendiente

- **De fácil a medio hay un salto grande para un niño** en Cortes, Asalto y boxeo (de ganar siempre a ganar poco o nada, con personas simuladas). Si se confirma en el salón, haría falta un nivel intermedio o una ayuda por jugador.
- En difícil, un adulto normal gana poco en el primer recorrido de moto de agua y en el descenso de piragua.
- Un tiro de baloncesto muy exagerado puede contar dos veces; un tirón de tabla muy brusco, no saltar; y un pedaleo muy corto, no contar. Se afina con trazas de verdad.
- Wakeboard de noche: se nota una línea recta en el borde de la estela de la lancha.
- Bolos a diez entradas con ocho personas dura unos 13 o 14 minutos.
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

## Qué debe probar el autor en el salón

Primero, la conexión:

1. **iPhone, entrar**: escanear el QR, pasar el aviso del certificado y tocar «Activar sensores». En «Prueba de mando», mirar que llegan datos y qué pone en «Vía».
2. **iPhone y Android a la vez**: bloquear un móvil 30 segundos a mitad de partida y volver; girarlo durante un golpe.
3. **Windows**: cerrar y abrir el juego (el móvil no debe volver a avisar) y cambiar de Wi-Fi con el juego abierto (hay que escanear el QR nuevo).
4. **Rendimiento**: `F3` enseña los fotogramas por segundo. Mirarlo en Ciclismo y en un deporte a cuatro vistas.
5. **Sonido**: volumen de los golpes, el público y la música.

Luego, jugar:

6. **Bolos y tenis con sensores**: ¿va a la derecha o a la izquierda como se espera?, ¿se nota la fuerza?, ¿responde a un golpe flojo?
7. **Boxeo**: ¿salen puñetazos sin querer al volver a la guardia?
8. **Lluvia de jonrones** con un golpe plano: ¿sale alguno?
9. **Un niño** contra la CPU fácil en tenis, piragua y moto, y en medio en Cortes y boxeo: ¿se divierte o se frustra?
10. **Un móvil conectado y quieto** en Bolos: al tercer turno se le espera poco, y vuelve al tocar.

Si los gestos quedan cortos o largos, en Opciones está la sensibilidad de cada jugador.

## Trazas de movimiento que hacen falta

En el móvil, con los sensores activados: mantener pulsado «Conectado» 2 segundos, elegir el gesto, «Empezar», hacerlo tantas veces como se diga y «Descargar». Los archivos van a `tests/traces/` y se vuelven tests solos. Mejor si las graban un niño y un adulto, y con los dos móviles (iPhone y Android). Por orden de importancia:

| Gesto | Qué grabar |
| --- | --- |
| Raqueta de tenis | 10 flojos y 10 normales, con cada mano |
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
