// Lo que comparten las pruebas del mando: arrancar el juego sin ventana y abrir móviles.
const { spawn } = require("child_process");
const path = require("path");
const { chromium } = require("playwright");

const RAIZ = path.join(__dirname, "..", "..");

/// Arranca `serve_phones` y espera a que diga sus puertos.
function juego(entorno = {}) {
  const orden = (process.env.JUEGO || "cargo test --locked serve_phones -- --ignored --nocapture").split(" ");
  const hijo = spawn(orden[0], orden.slice(1), { cwd: RAIZ, env: { ...process.env, SERVE: "240", ...entorno }, detached: true });
  let salida = "";
  const parar = () => { try { process.kill(-hijo.pid) } catch {} };
  process.on("exit", parar);
  return new Promise((bien, mal) => {
    const oye = d => {
      salida += d;
      const m = /MANDO http=(\d+) https=(\d+)/.exec(salida);
      if (m) bien({ http: `http://localhost:${m[1]}`, https: `https://localhost:${m[2]}`, parar, registro: () => salida, orden: s => hijo.stdin.write(s + "\n") });
    };
    hijo.stdout.on("data", oye);
    hijo.stderr.on("data", oye);
    hijo.on("exit", c => mal(new Error(`El juego se ha cerrado (${c}):\n${salida.slice(-3000)}`)));
  });
}

const navegador = () => chromium.launch({ executablePath: process.env.CHROMIUM || undefined });
const TELEFONO = { hasTouch: true, isMobile: true, deviceScaleFactor: 2, ignoreHTTPSErrors: true, locale: "es-ES" };

function exige(vale, que) {
  if (!vale) throw new Error("No se cumple: " + que);
  console.log("  ✓ " + que);
}

/// Espera a que algo se cumpla en la página. Si no llega, cuenta qué se esperaba, qué se ve y el error
/// de verdad: un fallo de la propia condición no puede hacerse pasar por una espera agotada.
async function espera(p, f, que, arg, timeout = 20000) {
  try { await p.waitForFunction(f, arg, { timeout, polling: 50 }) } catch (e) {
    const ve = await p.evaluate(() => document.body.innerText).catch(x => `(no se puede leer: ${x.message})`);
    throw new Error(`No llega: ${que || f}. En pantalla: ${ve.slice(0, 300)}\n  ${e.name}: ${e.message}`, { cause: e });
  }
  if (que) console.log("  ✓ " + que);
}

/// Contesta a la pregunta de entrada: «sensores» o «dedo». Recién salida no se deja pulsar un instante.
async function elige(p, que) {
  await espera(p, () => document.querySelector("#entrada.ver"), "pregunta cómo se quiere jugar");
  await p.evaluate(() => new Promise(f => setTimeout(f, 400)));
  await p.click(`#entrada [data-act=${que}]`);
  await espera(p, () => !document.querySelector("#entrada.ver"), "");
}

/// Lo que está mal en la pantalla de ahora mismo.
function defectos() {
  const mal = [], W = innerWidth, H = innerHeight, d = document.documentElement;
  if (d.scrollWidth > W || document.body.scrollWidth > W) mal.push(`desborda a lo ancho: ${d.scrollWidth}`);
  const visible = e => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return e.checkVisibility() && r.width > 0 && s.visibility !== "hidden" && s.opacity !== "0" };
  const capa = document.querySelector("#editor.ver") || document.querySelector("#hoja.ver") || document.querySelector("#entrada.ver") || document.querySelector("#app");
  for (const e of capa.querySelectorAll("button,h1,h2,p,li,dd,select,input,.zona,.correa,.rotulo")) {
    if (!visible(e)) continue;
    const r = e.getBoundingClientRect(), que = `${e.tagName}.${e.className}#${e.id} «${(e.textContent || "").trim().slice(0, 24)}»`;
    // Dentro de algo que se desplaza vale estar más abajo, pero nunca a un lado.
    let baja = false, lados = false;
    for (let p = e.parentElement; p; p = p.parentElement) { const o = getComputedStyle(p); if (/auto|scroll/.test(o.overflowY) && p.scrollHeight > p.clientHeight + 1) baja = true; if (/auto|scroll/.test(o.overflowX) && p.scrollWidth > p.clientWidth + 1) lados = true }
    if (!lados && (r.left < -1 || r.right > W + 1)) mal.push(`se sale a un lado: ${que}`);
    if (!baja && (r.top < -1 || r.bottom > H + 1)) mal.push(`se sale por arriba o por abajo: ${que}`);
    if (e.tagName === "BUTTON" && (r.width < 40 || r.height < 36)) mal.push(`difícil de tocar (${r.width | 0}×${r.height | 0}): ${que}`);
    if (e.scrollWidth > e.clientWidth + 2 && getComputedStyle(e).overflow !== "visible" && e.id !== "yo" && !e.matches(".zona,.lateral,.guardia")) mal.push(`texto cortado: ${que}`);
    if (!e.children.length && e.textContent.trim() && parseFloat(getComputedStyle(e).fontSize) < 12) mal.push(`letra pequeña: ${que}`);
  }
  const z = document.querySelector(".pad .juego");
  if (z && z.clientHeight < H * .36) mal.push(`zona de juego baja: ${z.clientHeight}`);
  // Los botones no se tapan unos a otros.
  const l = [...capa.querySelectorAll("button")].filter(visible).map(e => {
    let { left, right, top, bottom } = e.getBoundingClientRect();
    // Lo que queda fuera de una lista que se desplaza no se ve.
    for (let p = e.parentElement; p; p = p.parentElement) if (getComputedStyle(p).overflowY !== "visible") { const q = p.getBoundingClientRect(); top = Math.max(top, q.top); bottom = Math.min(bottom, q.bottom) }
    return [e, { left, right, top, bottom }];
  });
  l.forEach(([a, r], i) => l.slice(i + 1).forEach(([c, s]) => { if (!a.contains(c) && !c.contains(a) && Math.min(r.right, s.right) - Math.max(r.left, s.left) > 2 && Math.min(r.bottom, s.bottom) - Math.max(r.top, s.top) > 2 && !a.closest("#vista") === !c.closest("#vista")) mal.push(`se tapan: «${a.textContent.trim()}» y «${c.textContent.trim()}»`) }));
  return mal;
}

module.exports = { juego, navegador, espera, exige, elige, defectos, TELEFONO, RAIZ };
