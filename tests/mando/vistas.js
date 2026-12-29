// Cada pantalla y cada mando a tres tamaños: nada se sale, nada se corta y todo se puede tocar.
// Uso: node tests/mando/vistas.js [carpeta de capturas]. Las vistas se inyectan en la conexión.
const fs = require("fs");
const path = require("path");
const { juego, navegador, exige, TELEFONO } = require("./comun");

const CAPTURAS = process.argv[2], SOLO = process.env.SOLO;
const TALLAS = [[360, 640], [390, 844], [640, 360]];
const b = (id, label, style = "", mas = {}) => ({ id, label, style, ...mas });
const ANFITRION = [b("pause", "Pausa", "gris"), b("again", "Repetir", "gris"), b("menu", "Menú", "gris")];
const teclas = (l, on) => l.map((label, i) => ({ label, on: i === on }));
const MANDOS = {
  bowl: { grip: "Coger la bola" }, racket: {}, paddle: {}, bow: { grip: "Tensar" }, blade: { grip: "Bloquear" },
  golf: { keys: teclas(["Madera", "Hierro", "Wedge", "Putt"], 0) }, disc: { grip: "Coger el disco", keys: teclas(["Rápido", "Medio", "Lento"], 1) },
  hoop: { grip: "Coger el balón" }, bat: {}, pitch: { grip: "Coger la bola", keys: teclas(["Recta", "Curva", "Slider", "Lenta"], 0) },
  punch: { grip: "Cubrirse", gauge: 70 }, canoe: {}, board: {}, handlebar: { grip: "Gas", gauge: 18 }, pedal: { gauge: 82 },
  fly_body: { keys: [{ label: "Abrir paracaídas", color: "coral" }] }, fly_plane: { grip: "Acelerar" },
};
const pasos = [["Mantén pulsado el botón: tienes la bola agarrada.", "Pon el dedo sobre la bola."], ["Balancea el brazo atrás y luego hacia delante, como en la bolera.", "Desliza hacia arriba: cuanto más rápido, más fuerza."], ["Suelta el botón (¡no el móvil!) y gira la muñeca para dar efecto.", "Curva el trazo para que la bola gire."]];
const VISTAS = {
  menu: { screen: "menu", title: "Elige deporte", text: "3 móviles + 2 CPU = 5 jugadores", nav: false, groups: [{ title: "Jugadores", buttons: [1, 2, 3, 4, 5, 6, 7, 8].map(n => b("p" + n, "" + n, "azul", { on: n === 5, off: n < 3 })) }, { title: "Deportes", buttons: ["Bolos", "Tenis", "Tiro con arco", "Esgrima", "Golf", "Baloncesto"].map((t, i) => b("d" + i, t, "", { soon: i === 5, on: i === 0 })) }, { title: "", buttons: [b("go", "¡A jugar!", "grande"), b("back", "Volver", "gris")] }] },
  estudio: { screen: "menu", title: "Estudio de avatares", text: "", nav: true, groups: [{ title: "", buttons: [b("back", "Volver", "gris")] }] },
  espera: { screen: "wait", title: "¡Preparados!", text: "Mira la tele", edit: false },
  dentro: { screen: "wait", title: "¡Estás dentro!", text: "Ana está en la isla de los deportes.", edit: true },
  sala: { screen: "lobby", title: "¡Estás dentro!", text: "Ana está preparando la partida. 3 móviles + 2 CPU = 5 jugadores", ready: false },
  tutorial: { screen: "lesson", title: "Bolos: 10 bolos", steps: pasos, gesture: "bowl", strap: true, buttons: [b("begin", "¡A jugar!", "grande")] },
  centrar: { screen: "center", title: "Centra tu mando", text: "Apunta a la tele y toca el botón." },
  mirar: { screen: "watch", title: "Turno de Ana", text: "Segundo tiro. Le quedan 3 bolos." },
  prueba: { screen: "test", title: "Prueba de mando", text: "La tele copia tu móvil. Muévelo y mira.", buttons: [b("back", "Volver", "gris")] },
  resultado: { screen: "result", title: "¡Victoria!", place: 1, text: "187 puntos · 4 plenos", gains: ["+120 de nivel en Bolos: ya eres Pro", "Nueva marca personal: 187", "Medalla «Cuatro seguidos»"], buttons: [b("again", "Revancha", "grande"), b("exit", "Otro deporte", "azul")] },
};
for (const [gesture, p] of Object.entries(MANDOS)) VISTAS["mando-" + gesture] = { screen: "pad", title: "¡Te toca!", text: "Ronda 3 de 10 · 87 puntos", enabled: true, pad: { gesture, ...p } };

/// Lo que está mal en la pantalla de ahora mismo.
function defectos() {
  const mal = [], W = innerWidth, H = innerHeight, d = document.documentElement;
  if (d.scrollWidth > W || document.body.scrollWidth > W) mal.push(`desborda a lo ancho: ${d.scrollWidth}`);
  const visible = e => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return e.checkVisibility() && r.width > 0 && s.visibility !== "hidden" && s.opacity !== "0" };
  const capa = document.querySelector("#editor.ver") || document.querySelector("#hoja.ver") || document.querySelector("#app");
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
  if (z && z.clientHeight < H * .38) mal.push(`zona de juego baja: ${z.clientHeight}`);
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

(async () => {
  const j = await juego(), n = await navegador();
  if (CAPTURAS) fs.mkdirSync(CAPTURAS, { recursive: true });
  let malas = 0, vistas = 0;
  for (const [width, height] of TALLAS) {
    const c = await n.newContext({ ...TELEFONO, viewport: { width, height } }), p = await c.newPage();
    p.on("pageerror", e => { malas++; console.log("  ✗ error en la página: " + e.message) });
    let movil;
    await p.routeWebSocket(/\/ws$/, ws => { movil = ws; const pc = ws.connectToServer(); pc.onMessage(m => { if (!/^\{"t":"(view|buzz)"/.test(m)) ws.send(m) }) });
    await p.goto(j.http + "/?via=ws");
    await p.waitForFunction(() => document.querySelector("#pildora").textContent.includes("Conectado") && document.querySelector("#cara svg"));
    const mira = async nombre => {
      await p.waitForTimeout(420);
      const mal = await p.evaluate(defectos);
      vistas++; malas += mal.length;
      mal.forEach(m => console.log(`  ✗ ${nombre} a ${width}×${height}: ${m}`));
      if (CAPTURAS) await p.screenshot({ path: path.join(CAPTURAS, `${nombre}-${width}x${height}.png`) });
    };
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
      // Por HTTP, la explicación para pasar a la página segura.
      await p.evaluate(() => Object.defineProperty(window, "isSecureContext", { value: false }));
      await p.click("#sens"); await mira("aviso-sensores");
    }
    await c.close();
  }
  await n.close(); j.parar();
  console.log(`${vistas} vistas miradas`);
  exige(malas === 0, "ninguna pantalla se corta ni se sale");
  process.exit(0);
})().catch(e => { console.error(e); process.exit(1) });
