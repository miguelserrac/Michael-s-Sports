// Cada pantalla y cada mando a seis tamaños: nada se sale, nada se corta y todo se puede tocar.
// Uso: node tests/mando/vistas.js [carpeta de capturas]. Las vistas se inyectan en la conexión.
const fs = require("fs");
const path = require("path");
const { juego, navegador, exige, elige, defectos, TELEFONO } = require("./comun");

const CAPTURAS = process.argv[2], SOLO = process.env.SOLO;
// Alto, bajo, apaisado; el iPhone con sus barras puestas y con la muesca a los lados; y una letra
// de sistema enorme, que deja menos sitio para lo mismo.
const TALLAS = [[360, 640], [390, 844], [640, 360], [390, 664, { top: 0, bottom: 34 }], [844, 340, { left: 47, right: 47, bottom: 21 }], [300, 533]];
const b = (id, label, style = "", mas = {}) => ({ id, label, style, ...mas });
const ANFITRION = [b("pause", "Pausa", "gris"), b("again", "Repetir", "gris"), b("menu", "Menú", "gris")];
const teclas = (l, on) => l.map((label, i) => ({ label, on: i === on }));
const MANDOS = {
  bowl: { grip: "Coger la bola" }, racket: {}, paddle: {}, bow: { grip: "Tensar" }, blade: { grip: "Bloquear" },
  golf: { grip: "Dar a la bola", keys: teclas(["Madera", "Hierro", "Cuña", "Putter", "Izquierda", "Derecha"], 0) }, disc: { grip: "Coger el disco", keys: teclas(["Rápido", "Medio", "Lento"], 1) },
  hoop: { grip: "Coger el balón" }, bat: {}, pitch: { grip: "Coger la bola", keys: teclas(["Recta", "Curva", "Slider", "Lenta"], 0) },
  punch: { grip: "Cubrirse", gauge: 70 }, canoe: {}, board: { gauge: 60, keys: teclas(["Agarre", "Giro", "Mortal", "Saludar"]) }, handlebar: { grip: "Gas", gauge: 18 }, pedal: { gauge: 82 },
  fly_body: { keys: [{ label: "Abrir paracaídas", color: "coral" }] }, fly_plane: { grip: "Acelerar", keys: teclas(["Frenar"]) },
};
const pasos = [["Mantén pulsado el botón: tienes la bola agarrada.", "Pon el dedo sobre la bola."], ["Balancea el brazo atrás y luego hacia delante, como en la bolera.", "Desliza hacia arriba: cuanto más rápido, más fuerza."], ["Suelta el botón (¡no el móvil!) y gira la muñeca para dar efecto.", "Curva el trazo para que la bola gire."]];
const VISTAS = {
  menu: { screen: "menu", title: "Elige deporte", text: "3 móviles + 2 CPU = 5 jugadores", nav: false, groups: [{ title: "Jugadores", buttons: [1, 2, 3, 4, 5, 6, 7, 8].map(n => b("p" + n, "" + n, "azul", { on: n === 5, off: n < 3 })) }, { title: "Deportes", buttons: ["Bolos", "Tenis", "Tiro con arco", "Esgrima", "Golf", "Baloncesto"].map((t, i) => b("d" + i, t, "", { soon: i === 5, on: i === 0 })) }, { title: "", buttons: [b("go", "¡A jugar!", "grande"), b("back", "Volver", "gris")] }] },
  estudio: { screen: "menu", title: "Estudio de avatares", text: "", nav: true, groups: [{ title: "", buttons: [b("back", "Volver", "gris")] }] },
  espera: { screen: "wait", title: "¡Preparados!", text: "Mira la tele", edit: false },
  dentro: { screen: "wait", title: "¡Estás dentro!", text: "Ana está en la isla de los deportes.", edit: true },
  animar: { screen: "wait", title: "¡Partida en marcha!", text: "Entrarás en la próxima. Mientras tanto, ¡anima!", edit: true, cheer: true },
  sala: { screen: "lobby", title: "¡Estás dentro!", text: "Ana está preparando la partida. 3 móviles + 2 CPU = 5 jugadores", ready: false },
  tutorialvarios: { screen: "lesson", title: "Bolos: 10 bolos", steps: pasos, gesture: "bowl", strap: true, ready: false, buttons: [b("begin", "Empezar ya", "blanco")] },
  tutoriallisto: { screen: "lesson", title: "Bolos: 10 bolos", steps: pasos, gesture: "bowl", strap: true, ready: true, buttons: [] },
  tutorial: { screen: "lesson", title: "Bolos: 10 bolos", steps: pasos, gesture: "bowl", strap: true, buttons: [b("begin", "¡A jugar!", "grande")] },
  centrar: { screen: "center", title: "Centra tu mando", text: "Apunta a la tele y toca el botón." },
  mirar: { screen: "watch", title: "Turno de Ana", text: "Segundo tiro. Le quedan 3 bolos." },
  prueba: { screen: "test", title: "Prueba de mando", text: "La tele copia tu móvil. Muévelo y mira.", buttons: [b("back", "Volver", "gris")] },
  resultado: { screen: "result", title: "¡Victoria!", place: 1, text: "187 puntos · 4 plenos", gains: ["+120 de nivel en Bolos: ya eres Pro", "Nueva marca personal: 187", "Medalla «Cuatro seguidos»"], buttons: [b("again", "Revancha", "grande"), b("exit", "Otro deporte", "azul")] },
};
for (const [gesture, p] of Object.entries(MANDOS)) VISTAS["mando-" + gesture] = { screen: "pad", title: "¡Te toca!", text: "Ronda 3 de 10 · 87 puntos", enabled: true, pad: { gesture, ...p } };

(async () => {
  const j = await juego(), n = await navegador();
  if (CAPTURAS) fs.mkdirSync(CAPTURAS, { recursive: true });
  let malas = 0, vistas = 0;
  for (const [width, height, muesca] of TALLAS) {
    const c = await n.newContext({ ...TELEFONO, viewport: { width, height } }), p = await c.newPage();
    p.on("pageerror", e => { malas++; console.log("  ✗ error en la página: " + e.message) });
    if (muesca) await (await c.newCDPSession(p)).send("Emulation.setSafeAreaInsetsOverride", { insets: muesca });
    let movil;
    await p.routeWebSocket(/\/ws$/, ws => { movil = ws; const pc = ws.connectToServer(); pc.onMessage(m => { if (!/^\{"t":"(view|buzz)"/.test(m)) ws.send(m) }) });
    await p.goto(j.http + "/?via=ws");
    await p.waitForFunction(() => document.querySelector("#pildora")?.textContent.includes("Conectado") && document.querySelector("#cara svg"));
    const mira = async nombre => {
      // Con el reloj de la página y sin esperar a las animaciones: lo que se mira es cómo queda.
      await p.evaluate(async () => { const paso = () => new Promise(f => setTimeout(f, 40)); await paso(); document.getAnimations().forEach(a => { try { a.finish() } catch {} }); await paso() });
      const mal = await p.evaluate(defectos);
      vistas++; malas += mal.length;
      mal.forEach(m => console.log(`  ✗ ${nombre} a ${width}×${height}: ${m}`));
      if (CAPTURAS) await p.screenshot({ path: path.join(CAPTURAS, `${nombre}-${width}x${height}.png`) });
    };
    // Por HTTP, la pregunta de entrada sale sin esperar; después ya no estorba a las demás.
    await p.evaluate(() => Object.defineProperty(window, "isSecureContext", { value: false }));
    movil.send(JSON.stringify({ t: "view", view: VISTAS.sala, tools: [] }));
    await p.waitForFunction(() => document.querySelector("#entrada.ver"));
    if (!SOLO || SOLO === "sensores") await mira("entrada-sensores");
    // Si empieza la partida sin haber contestado, se aparta; ni en la pausa vuelve, solo en los menús.
    const pausa = { screen: "menu", title: "Pausa", text: "", nav: false, groups: [{ title: "", buttons: [b("resume", "Seguir jugando", "grande")] }] };
    for (const [view, sale] of [[VISTAS["mando-golf"], false], [pausa, false], [VISTAS.menu, true], [VISTAS.mirar, false], [VISTAS.sala, true]]) {
      movil.send(JSON.stringify({ t: "view", view, tools: [] }));
      await p.waitForFunction(t => view.title === t, view.title);
      if (await p.evaluate(() => !!document.querySelector("#entrada.ver")) !== sale) { malas++; console.log(`  ✗ la pregunta de entrada ${sale ? "no sale" : "tapa"} en «${view.title}»`) }
    }
    await elige(p, "dedo");
    for (const [nombre, view] of Object.entries(VISTAS)) {
      if (SOLO && !nombre.includes(SOLO)) continue;
      movil.send(JSON.stringify({ t: "view", view, tools: ["menu", "estudio", "resultado", "tutorial", "prueba"].includes(nombre) ? [] : ANFITRION }));
      await mira(nombre);
    }
    if (!SOLO || SOLO === "avatar") {
      await p.click("#yo"); await mira("avatar-biblioteca");
      await p.click("#editor [data-act=nuevo]"); await mira("avatar-editor");
      await p.click("#editor [data-act=cierra]");
    }
    if (!SOLO || SOLO === "sensores") {
      // La explicación para pasar a la página segura.
      await p.click("#sens"); await mira("aviso-sensores");
    }
    await c.close();
  }
  await n.close(); j.parar();
  console.log(`${vistas} vistas miradas`);
  exige(malas === 0, "ninguna pantalla se corta ni se sale");
  process.exit(0);
})().catch(e => { console.error(e); process.exit(1) });
