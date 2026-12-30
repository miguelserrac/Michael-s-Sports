# Michael's Plus

Un juego deportivo 3D para el salón: el PC se conecta a la tele y **los móviles de casa son los mandos**. Quince deportes y veinticuatro actividades en Isla Brisa, para 1 a 8 jugadores. Los sitios vacíos los juega la CPU.

Es software libre (licencia MIT), no necesita Internet y es un solo archivo `.exe`: no se instala nada.

## Descargar y abrir

1. En GitHub, entra en **Releases** y descarga `MichaelsPlus.exe` (o el `.zip`, que lleva lo mismo con estas instrucciones).
2. Ponlo en una carpeta tuya, por ejemplo `Documentos\MichaelsPlus`. Ahí guardará avatares, récords y ajustes.
3. Haz doble clic.

**«Windows protegió su PC».** Es el aviso de SmartScreen para programas nuevos sin firma de pago. Pulsa **Más información** y luego **Ejecutar de todas formas**.

**Permiso del cortafuegos.** La primera vez, Windows pregunta si dejas que el juego use la red. Marca **Redes privadas** y pulsa **Permitir acceso**. Sin ese permiso los móviles no pueden entrar.

Si dijiste que no: Configuración → Privacidad y seguridad → Seguridad de Windows → Firewall y protección de red → Permitir una aplicación a través del firewall → marca `MichaelsPlus.exe` en «Privada».

## Conectar los móviles

El PC y los móviles tienen que estar en la **misma Wi-Fi** (no en la de invitados). En la pantalla de sala sale un código QR con su dirección escrita debajo.

Hay dos modos, y se cambian junto al QR:

- **Con sensores**: juegas moviendo el móvil. El juego usa un certificado propio, así que el navegador avisa la primera vez.
- **Solo táctil**: sin avisos ni sensores. Todo se juega tocando la pantalla.

### iPhone

1. Abre la **Cámara**, apunta al QR y toca el enlace.
2. Safari dirá «Esta conexión no es privada». Toca **Mostrar detalles** y después **visitar este sitio web**, y confirma.
3. Toca **Activar sensores** y luego **Permitir**.

El iPhone no deja que una web lo haga vibrar: responde con sonido y color.

### Android

1. Escanea el QR con la **Cámara** y abre el enlace en Chrome.
2. Verás «La conexión no es privada». Toca **Configuración avanzada** (o «Avanzado») y **Continuar**.
3. Toca **Activar sensores**.

### Si algo no va

- **La página no carga**: revisa la Wi-Fi y el permiso del cortafuegos. Si el PC tiene varias redes, usa «Probar otra red» junto al QR.
- **El móvil se ha dormido o ha perdido la Wi-Fi**: vuelve solo, y si no, toca **Reconectar**. Tu sitio te espera.
- **No nota tus golpes**: en Opciones sube la sensibilidad de ese jugador. En **Prueba de mando** ves si llegan datos y a qué velocidad.
- **Va a tirones**: la calidad de los gráficos es automática y tarda unos segundos en ajustarse. Si no basta, en Opciones elige **Baja**. `F3` enseña los fotogramas por segundo, y `michaels-plus.log` los va anotando.

## Jugar con cuidado

Usa funda y, si tienes, correa. Deja sitio a tu alrededor. En los lanzamientos **se suelta un botón de la pantalla, nunca el móvil**.

## Música

El juego no trae canciones. Si quieres, en Opciones → Música y sonido elige una carpeta tuya con archivos `.mp3`, `.ogg`, `.flac` o `.wav`. Los que empiecen por un número de **tres cifras** suenan en un momento concreto:

| Número | Suena en |
| --- | --- |
| 001 | Portada |
| 002 | Sala y avatares |
| 003 | Menú de deportes |
| 004 | Entrenamiento |
| 005 | Perfiles y récords |
| 006 | Tutoriales |
| 007 y 008 | Victoria y derrota |
| 010 | Cualquier deporte |
| 011 a 025 | Cada deporte, en el orden del menú |

Por ejemplo, `011 mi cancion.mp3` suena en los bolos.

## Sin móviles

También se juega con el teclado: el jugador 1 usa Espacio, flechas y números, y el ratón para los menús. `F11` cambia entre pantalla completa y ventana, y `F3` enseña los fotogramas por segundo.

## Compilar

No hace falta: GitHub Actions compila el `.exe` en cada cambio. Si quieres hacerlo tú, con [Rust](https://rustup.rs) instalado basta `cargo run --release`.

## Licencia

MIT. La letra es [Outfit](assets/fonts/OFL.txt), con licencia OFL.
