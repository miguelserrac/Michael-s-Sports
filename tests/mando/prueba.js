// El mando de verdad contra el juego de verdad, con un Chromium de móvil y por cada transporte:
// entrar, jugar una bola con el dedo y otra moviendo el móvil, recargar, abrir otra pestaña y
// quedarse sin red. Uso: node tests/mando/prueba.js [ws] [sse] [rescate]
const fs = require("fs");
const path = require("path");
const { juego, navegador, exige, TELEFONO, RAIZ } = require("./comun");

const texto = (p, s) => p.evaluate(s => (document.querySelector(s) || {}).textContent || "", s);
const espera = async (p, f, que, arg, timeout = 20000) => { await p.waitForFunction(f, arg, { timeout, polling: 50 }).catch(async () => { throw new Error(`No llega: ${que}. En pantalla: ${(await p.evaluate(() => document.body.innerText)).slice(0, 300)}`) }); console.log("  ✓ " + que) };
const conectado = (p, que = "conectado") => espera(p, () => document.querySelector("#pildora").textContent.includes("Conectado"), que);

/// Lo que daría el navegador de un móvil que hiciera el movimiento de una traza. `iphone`: con
/// la aceleración al revés, como Safari.
function sucesos(archivo, iphone) {
  const t = JSON.parse(fs.readFileSync(path.join(RAIZ, "tests/traces", archivo)));
  const G = 180 / Math.PI, s0 = t.samples[0][0], signo = iphone ? -1 : 1;
  const samples = t.samples.map(([s, x, y, z, w, wx, wy, wz, ax, ay, az]) => {
    // De cuaternión a los ángulos Z-X'-Y'' del W3C.
    const m = [[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]];
    const beta = Math.asin(Math.max(-1, Math.min(1, m[2][1]))) * G, alpha = Math.atan2(-m[0][1], m[1][1]) * G, gamma = Math.atan2(-m[2][0], m[2][2]) * G;
    const [gx, gy, gz] = m[2].map(v => v * 9.81);
    return { t: (s - s0) * 1000, o: { alpha: (alpha + 360) % 360, beta, gamma }, r: { alpha: wx * G, beta: wy * G, gamma: wz * G }, a: { x: ax * signo, y: ay * signo, z: az * signo }, g: { x: (ax + gx) * signo, y: (ay + gy) * signo, z: (az + gz) * signo } };
  });
  return { samples, events: t.events.map(([s, e, on]) => ({ t: (s - s0) * 1000, e, on })) };
}

/// Mueve el móvil: `quieto` lo deja en la primera postura hasta que empiece un gesto.
const muevete = p => p.addInitScript(() => {
  const da = m => {
    dispatchEvent(new DeviceOrientationEvent("deviceorientation", m.o));
    dispatchEvent(new DeviceMotionEvent("devicemotion", { rotationRate: m.r, acceleration: m.a, accelerationIncludingGravity: m.g, interval: 16 }));
  };
  window.quieto = l => { clearInterval(window.reposo); window.reposo = setInterval(() => da({ ...l[0], r: { alpha: 0, beta: 0, gamma: 0 } }), 16) };
  // Devuelve cuándo hay que pulsar y soltar.
  window.gesto = l => new Promise(fin => {
    clearInterval(window.reposo);
    const t0 = window.inicio = performance.now(); let k = 0;
    const paso = () => { const t = performance.now() - t0; while (k < l.length && l[k].t <= t) { if (l.length - k < 3 || l[k + 1].t > t) da(l[k]); k++ } if (k < l.length) setTimeout(paso, 5); else { window.quieto(l.slice(-1)); fin() } };
    paso();
  });
});

/// Espera a un momento del gesto con el reloj de la página, que es el que mueve el móvil: con el de
/// Node, y la máquina cargada, el botón se soltaba a destiempo.
const momento = (p, ms) => p.evaluate(ms => new Promise(fin => setTimeout(fin, window.inicio + ms - performance.now())), ms);

const zona = async p => { const b = await p.locator("[data-zona=lanza]").boundingBox(); return { x: b.x + b.width / 2, y: b.y + b.height * .72, u: 360 } };
const toca = async p => espera(p, () => document.querySelector("#vista.pad .mando:not(.espera) [data-zona=lanza]"), "me toca lanzar", null, 60000);
const lanzada = async p => espera(p, () => !document.querySelector("#vista.pad .mando:not(.espera) [data-zona=lanza]"), "la bola ha salido", null, 2500);

async function transporte(n, via) {
  console.log(`\n${via === "ws" ? "WebSocket" : "POST + SSE"} por HTTPS`);
  const j = await juego({ PLAY: "bolos-10", SPEED: "3" });
  const iphone = via === "sse", ua = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1";
  const c = await n.newContext({ ...TELEFONO, viewport: { width: 360, height: 640 }, ...(iphone && { userAgent: ua }) }), p = await c.newPage(), malos = [];
  let sockets = 0, posts = 0;
  c.on("page", q => q.on("pageerror", e => malos.push(e.message)));
  p.on("pageerror", e => malos.push(e.message));
  p.on("websocket", () => sockets++);
  p.on("request", r => { if (r.url().includes("/post/")) posts++ });
  await p.addInitScript(() => { const f = fetch; let juntas = 0; window.maximo = 0; window.fetch = (...a) => { maximo = Math.max(maximo, ++juntas); return f(...a).finally(() => juntas--) } });
  await muevete(p);
  // Como en Safari: hay que pedir los dos permisos dentro del mismo toque.
  if (iphone) await p.addInitScript(() => { window.pedidos = []; for (const D of [DeviceMotionEvent, DeviceOrientationEvent]) D.requestPermission = () => { pedidos.push(navigator.userActivation.isActive); return Promise.resolve("granted") } });
  await p.goto(`${j.https}/?via=${via}`);
  await conectado(p);
  exige(via === "ws" ? sockets === 1 && posts === 0 : sockets === 0 && posts > 0, "habla solo por donde se le ha pedido");

  // Tutorial, y con sensores antes del turno: el juego pide centrar.
  await espera(p, () => document.querySelector("#vista.lesson"), "sale el tutorial", null, 30000);
  const bola = sucesos("sintetica-bowl.json", iphone);
  await p.evaluate(l => window.quieto(l), bola.samples);
  if (iphone) {
    exige(await p.evaluate(() => !document.querySelector("#sens").hidden), "ofrece activar los sensores");
    await p.click("#sens");
    exige(await p.evaluate(() => pedidos.length === 2 && pedidos.every(x => x)), "pide movimiento y orientación en el mismo toque");
  }
  await espera(p, () => document.querySelector("#sens").hidden, "la web nota los sensores");
  await p.waitForTimeout(600);
  await p.click("[data-do=begin]");
  await espera(p, () => document.querySelector("#vista.center"), "pide centrar el mando", null, 30000);
  await p.waitForTimeout(400);
  await p.click("#vista [data-act=centra]");

  // Una bola con el dedo…
  await toca(p);
  await p.waitForTimeout(400);
  let z = await zona(p);
  await p.mouse.move(z.x, z.y); await p.mouse.down();
  for (let i = 1; i <= 8; i++) { await p.mouse.move(z.x + i, z.y - i * 28); await p.waitForTimeout(12) }
  await p.mouse.up();
  await lanzada(p);
  // … y otra con el brazo: se pulsa, se balancea y se suelta donde dice la traza.
  await toca(p);
  await p.waitForTimeout(400);
  z = await zona(p);
  const [on, off] = bola.events.filter(e => e.e === "grip").map(e => e.t);
  await p.mouse.move(z.x, z.y);
  const hecho = p.evaluate(l => window.gesto(l), bola.samples);
  await momento(p, on); await p.mouse.down();
  exige((await p.locator(".lema").evaluate(e => (e.getAnimations().forEach(a => a.finish()), getComputedStyle(e).opacity))) === "1", "avisa: «Suelta el botón, no el móvil»");
  await momento(p, off); await p.mouse.up();
  await lanzada(p); await hecho;
  if (via === "sse") exige(await p.evaluate(() => maximo) === 1, `una sola petición a la vez (${posts} en total)`);

  // Recargar: el mismo sitio.
  const sitio = await texto(p, "#hjug");
  await p.reload(); await conectado(p, "vuelve a entrar al recargar");
  exige(await texto(p, "#hjug") === sitio, "con el mismo sitio: " + sitio);
  // Otra pestaña del mismo móvil se queda el mando, y se le puede quitar.
  const q = await c.newPage();
  await q.goto(`${j.https}/?via=${via}`); await conectado(q, "otra pestaña coge el mando");
  exige(await texto(q, "#hjug") === sitio, "y el sitio");
  await espera(p, () => document.querySelector("#red.ver #redt").textContent.includes("otra pestaña"), "la primera sabe por qué se ha quedado sin él");
  await p.bringToFront(); await p.click("#redb"); await conectado(p, "y lo recupera al pedirlo");
  await espera(q, () => document.querySelector("#red.ver"), "la segunda lo suelta");
  await q.close();
  // Sin red: lo dice y vuelve solo.
  await c.setOffline(true);
  await p.evaluate(() => renueva());
  await espera(p, () => !document.querySelector("#pildora").textContent.includes("Conectado"), "nota que no hay red");
  await c.setOffline(false);
  await conectado(p, "vuelve solo al volver la red");
  exige(await texto(p, "#hjug") === sitio, "con el mismo sitio");
  const paginas = malos.join("; ");
  exige(!paginas, "sin errores en la página" + (paginas && ": " + paginas));
  if (process.env.VERBOSO) console.log(j.registro());
  exige(!/panicked/.test(j.registro()), "sin caídas en el juego");
  await c.close(); j.parar();
}

/// Un navegador que no deja abrir el WebSocket, como Safari con el certificado del juego.
async function rescate(n) {
  console.log("\nSin WebSocket: paso automático a POST + SSE");
  const j = await juego();
  for (const [base, como] of [[j.https, "lo cierra en el acto"], [j.https, "se queda mudo"], [j.http, "por HTTP"]]) {
    const c = await n.newContext({ ...TELEFONO, viewport: { width: 390, height: 844 } }), p = await c.newPage();
    await p.routeWebSocket(/\/ws$/, ws => { if (como !== "se queda mudo") ws.close({ code: 1011 }) });
    const t = Date.now();
    await p.goto(base + "/"); await conectado(p, `conecta igual si el WebSocket falla (${como})`);
    exige(Date.now() - t < 6000, `en ${((Date.now() - t) / 1000).toFixed(1)} s`);
    exige(await p.evaluate(() => localStorage.getItem("via")) === "sse", "y lo recuerda para la próxima");
    await c.close();
  }
  j.parar();
}

(async () => {
  const pide = process.argv.slice(2), toca = q => !pide.length || pide.includes(q), n = await navegador();
  if (toca("ws")) await transporte(n, "ws");
  if (toca("sse")) await transporte(n, "sse");
  if (toca("rescate")) await rescate(n);
  await n.close();
  console.log("\nTodo bien");
  process.exit(0);
})().catch(e => { console.error("\n✗ " + e.message); process.exit(1) });
