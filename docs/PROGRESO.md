# Progreso de la v0.1.0

Se actualiza con cada tanda. El encargo está en `ESPECIFICACION.md`; las reglas y la arquitectura, en `../CLAUDE.md`.

## Plan

| Ola | Qué | Estado |
| --- | --- | --- |
| 1. Base | Copia y limpieza de Michael's Party, contrato común, protocolo de sensores, menús, `release.yml` | Hecha |
| 2. Cimientos | Red y sensores · Isla Brisa y gráficos · Avatares y animación · Interfaz y progresión | Hecha |
| 3. Primeros deportes | Bolos (3 actividades), Tenis y Tiro con arco | Hecha |
| 4. Resto | Raqueta y combate · Campo · Equipo · Agua · Ruta y aire | Hecha |
| 5. Extras | Entrenamiento, test de forma, insignias, público | Hecha |
| 6. Auditoría | Código, capturas, jugabilidad, reconexión; corregir y repetir | En marcha: código y conexión, terminadas; aspecto y jugabilidad, a medias |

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

## Pendiente

- Terminar las auditorías de aspecto y jugabilidad.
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

Se completa al final.
