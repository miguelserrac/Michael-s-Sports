// Lo que les pasa a los móviles de una casa: ocho a la vez y un noveno, uno que se bloquea, uno que
// se va y vuelve, el WebSocket que deja de ir a media partida y el juego que se cierra y se abre.
// Uso: node tests/mando/caminos.js [ocho] [vaiven] [reinicio]
const { juego, navegador, espera, exige, TELEFONO } = require("./comun");

const conectado = (p, que, timeout) => espera(p, () => document.querySelector("#pildora")?.textContent.includes("Conectado"), que, null, timeout);
const sitio = p => p.evaluate(() => seat);
/// Cambia lo que cree la página de si se la ve: es lo que pasa al bloquear el móvil.
const vista = (p, si) => p.evaluate(si => { Object.defineProperty(document, "hidden", { configurable: true, value: !si }); document.dispatchEvent(new Event("visibilitychange")) }, si);
const dice = async (j, texto, que, ms = 25000) => { for (const t = Date.now(); !j.registro().includes(texto);) { if (Date.now() - t > ms) throw new Error("El juego no dice: " + texto); await new Promise(f => setTimeout(f, 100)) } console.log("  ✓ " + que) };

/// Un botón recién salido no se deja pulsar un instante, para que no lo toque un dedo que ya bajaba.
const empieza = async p => { await p.evaluate(() => new Promise(f => setTimeout(f, 400))); await p.click("[data-do=begin]") };

async function movil(n, url, malos) {
  const c = await n.newContext({ ...TELEFONO, viewport: { width: 390, height: 664 } }), p = await c.newPage();
  p.on("pageerror", e => malos.push(e.message));
  await p.goto(url);
  return p;
}

async function ocho(n) {
  console.log("\nOcho móviles, mitad por cada camino");
  const j = await juego(), malos = [], l = [];
  for (let i = 0; i < 8; i++) { l.push(await movil(n, `${j.https}/?via=${i % 2 ? "sse" : "ws"}`, malos)); await conectado(l[i]) }
  exige((await Promise.all(l.map(sitio))).join() === "0,1,2,3,4,5,6,7", "cada uno, en su sitio");
  const extra = await movil(n, `${j.https}/`, malos);
  await espera(extra, () => document.querySelector("#red.ver #redt")?.textContent.includes("llena"), "al noveno se le dice que no cabe");
  j.orden("bolos-10");
  await Promise.all(l.map(p => espera(p, () => document.querySelector("#vista.lesson"), "", null, 30000)));
  exige(!(await Promise.all(l.map(p => p.evaluate(() => !!document.querySelector("#entrada.ver"))))).some(x => x), "nadie ha elegido cómo jugar, y la pregunta no tapa la partida");
  // Cada uno dice que está listo; con el último empieza, sin que nadie más toque nada.
  await l[0].evaluate(() => new Promise(f => setTimeout(f, 400)));
  for (const p of l.slice(1)) await p.click("[data-act=listo]");
  await espera(l[7], () => view.ready === true, "el botón se queda en «¡Listo!»");
  exige(await l[0].evaluate(() => view.screen === "lesson"), "se espera al que falta");
  await l[0].click("[data-act=listo]");
  await Promise.race(l.map(p => espera(p, () => document.querySelector("#vista.pad .mando:not(.espera)"), "", null, 60000)));
  await Promise.all(l.map(p => espera(p, () => ["pad", "watch"].includes(view.screen), "", null, 20000)));
  exige((await Promise.all(l.map(p => p.evaluate(() => view.screen)))).filter(v => v === "pad").length === 1, "los ocho en la partida: uno tira y siete miran");
  // Todos con los sensores a la vez, que es cuando más se habla.
  const ida = await Promise.all(l.map(p => p.evaluate(async () => {
    const t0 = performance.now(); let k = 0;
    while (performance.now() - t0 < 3000) { red.muestras([[performance.now() / 1000, 0, 0, Math.sin(k++ / 90), Math.cos(k / 90), 0, 0, 0, 0, 0, 0]]); await new Promise(f => setTimeout(f, 25)) }
    const t = Date.now(); late(); while (eco < t && Date.now() - t < 10000) await new Promise(f => setTimeout(f, 5));
    return Date.now() - t;
  })));
  exige(ida.every(t => t < 10000), `y el PC contesta a todos (${ida.join(", ")} ms)`);
  exige((await Promise.all(l.map(p => p.evaluate(() => dentro)))).every(x => x), "sin que se caiga ninguno");
  exige(!malos.length, "sin errores en la página " + malos.join("; "));
  exige(!/panicked/.test(j.registro()), "sin caídas en el juego");
  await Promise.all([...l, extra].map(p => p.context().close())); j.parar();
}

async function vaiven(n) {
  console.log("\nUno que se va y vuelve");
  const j = await juego({ PLAY: "moto-agua" }), malos = [];
  const c = await n.newContext({ ...TELEFONO, viewport: { width: 390, height: 664 } }), a = await c.newPage(), b = await movil(n, `${j.http}/?via=sse`, malos);
  let roto = false, tubo = null;
  await a.routeWebSocket(/\/ws$/, ws => { if (roto) return ws.close({ code: 1011 }); ws.connectToServer(); tubo = ws });
  a.on("pageerror", e => malos.push(e.message));
  await a.goto(j.https + "/"); await conectado(a, "conectado por WebSocket"); await conectado(b);
  const suyo = await sitio(a), otro = await sitio(b), jefe = suyo ? b : a;
  await espera(jefe, () => document.querySelector("#vista.lesson"), "empieza la partida", null, 30000);
  await empieza(jefe);
  const mando = (p, que) => espera(p, () => document.querySelector("#vista.pad .mando:not(.espera)"), que, null, 60000);
  await mando(a); await mando(b, "los dos con su mando");
  // A media partida el WebSocket se corta y no vuelve a abrir.
  roto = true; await tubo.close({ code: 1011 });
  await espera(a, () => dentro && via === "sse", "si el WebSocket deja de ir a media partida, sigue por el otro camino");
  await mando(a); exige(await sitio(a) === suyo, "con su sitio y su mando");
  roto = false;
  await espera(a, () => localStorage.getItem("via") === "ws", "y si el WebSocket vuelve a ir, lo apunta para la próxima");
  // Bloqueado un momento: nada. Un rato: la CPU, y al volver, todo como estaba.
  await vista(b, false); await b.waitForTimeout(1500); await vista(b, true);
  exige(await b.evaluate(() => dentro), "bloquear y desbloquear enseguida no corta nada");
  await vista(b, false);
  await dice(j, `Jugador ${otro + 1} desconectado`, "bloqueado un rato, juega la CPU por él", 40000);
  await vista(b, true); await conectado(b, "al desbloquearlo entra solo", 5000);
  exige(await sitio(b) === otro, "en su sitio"); await mando(b, "y con su mando");
  exige(!malos.length, "sin errores en la página " + malos.join("; "));
  await c.close(); await b.context().close(); j.parar();
}

async function reinicio(n) {
  console.log("\nEl juego se cierra y se vuelve a abrir");
  const casa = { PORT: "27878" }, j = await juego(casa), malos = [], l = [await movil(n, `${j.http}/?via=ws`, malos), await movil(n, `${j.http}/?via=sse`, malos)];
  for (const p of l) await conectado(p);
  const fichas = await Promise.all(l.map(p => p.evaluate(() => token())));
  j.parar();
  await Promise.all(l.map(p => espera(p, () => document.querySelector("#red.ver"), "")));
  console.log("  ✓ los móviles lo notan y lo dicen");
  const k = await juego(casa);
  exige(k.http === j.http, "el juego vuelve a la misma dirección");
  await Promise.all(l.map(p => conectado(p, "", 15000)));
  exige((await Promise.all(l.map(p => p.evaluate(() => token())))).join() === fichas.join(), "vuelven solos, sin tocar nada y con su identidad");
  exige((await Promise.all(l.map(sitio))).sort().join() === "0,1", "cada uno en un sitio");
  exige(!malos.length, "sin errores en la página " + malos.join("; "));
  await Promise.all(l.map(p => p.context().close())); k.parar();
}

(async () => {
  const pide = process.argv.slice(2), n = await navegador();
  for (const f of [ocho, vaiven, reinicio]) if (!pide.length || pide.includes(f.name)) await f(n);
  await n.close();
  console.log("\nTodo bien");
  process.exit(0);
})().catch(e => { console.error("\n✗ " + e.message); process.exit(1) });
