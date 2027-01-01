// Las actividades de verdad, una por una, con un móvil que solo toca la pantalla: los mandos que
// manda cada deporte se miran a varios tamaños, y con ellos se juega un rato. Es largo: a mano.
// Uso: SOLO=golf,arco node tests/mando/recorrido.js [carpeta de capturas]
const fs = require("fs");
const path = require("path");
const { juego, navegador, TELEFONO, RAIZ, defectos } = require("./comun");

const CAPTURAS = process.argv[2], SOLO = (process.env.SOLO || "").split(",").filter(Boolean), JUGAR = +(process.env.JUGAR || 12);
// La última es la de una letra de sistema muy grande: menos sitio para lo mismo.
const TALLAS = [[360, 640], [390, 664], [390, 844], [844, 390], [300, 533]];
const TODAS = fs.readdirSync(path.join(RAIZ, "src/sports"), { recursive: true }).filter(f => f.endsWith(".rs")).flatMap(f => [...fs.readFileSync(path.join(RAIZ, "src/sports", f), "utf8").matchAll(/id: ActivityId::\w+,\s*slug: "([^"]+)"/g)].map(m => m[1]));

(async () => {
  const j = await juego({ SERVE: "3000" }), n = await navegador();
  if (CAPTURAS) fs.mkdirSync(CAPTURAS, { recursive: true });
  const c = await n.newContext({ ...TELEFONO, viewport: { width: 390, height: 664 } }), p = await c.newPage(), cdp = await c.newCDPSession(p);
  await p.addInitScript(() => localStorage.setItem("dedo", "1"));
  let malas = 0, vistas = [];
  const mal = t => { malas++; console.log("  ✗ " + t) };
  p.on("pageerror", e => mal("error en la página: " + e.message));
  p.on("websocket", ws => ws.on("framereceived", f => { try { const m = JSON.parse(f.payload); if (m.t === "view") vistas.push(m.view) } catch {} }));
  await p.goto(j.http + "/?via=ws");
  await p.waitForFunction(() => dentro && mine);
  const dedo = (type, ...l) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: l.map(([x, y, id = 0]) => ({ x, y, id })) });
  const caja = async s => { const e = p.locator(s).first(), b = await e.boundingBox({ timeout: 500 }).catch(() => null); return b && [b.x + b.width / 2, b.y + b.height / 2, b.width, b.height] };
  const mira = async nombre => {
    for (const [width, height] of TALLAS) {
      await p.setViewportSize({ width, height }); await p.waitForTimeout(260);
      (await p.evaluate(defectos)).forEach(m => mal(`${nombre} a ${width}×${height}: ${m}`));
      if (CAPTURAS) await p.screenshot({ path: path.join(CAPTURAS, `${nombre}-${width}x${height}.png`) });
    }
    await p.setViewportSize({ width: 390, height: 664 });
  };
  const listo = () => p.evaluate(() => !!view && view.screen === "pad" && view.enabled);
  const traza = async (a, b, ms = 12, pasos = 8) => { await dedo("touchStart", a); for (let i = 1; i <= pasos; i++) { await dedo("touchMove", [a[0] + (b[0] - a[0]) * i / pasos, a[1] + (b[1] - a[1]) * i / pasos]); await p.waitForTimeout(ms) } await dedo("touchEnd") };
  /// Un gesto de los de su mando.
  const juega = async k => {
    const g = await p.evaluate(() => view.pad && view.pad.gesture), z = await caja(".zona");
    if (g === "punch" || g === "canoe" || g === "pedal") { const b = await caja(k % 2 ? ".izq" : ".der"); if (b) { await dedo("touchStart", b); await dedo("touchEnd") } }
    else if (g === "board") { const b = await caja(k % 3 ? ".surco" : ".salto"); if (b) await traza(b, [b[0] + (k % 2 ? 90 : -90), b[1]], 30) }
    else if (g === "handlebar" || g === "fly_plane") {
      const b = await caja(".agarre"), v = await caja(g === "handlebar" ? ".volante" : ".palo"); if (!b || !v) return;
      await dedo("touchStart", [...b.slice(0, 2), 0]); await dedo("touchStart", [...b.slice(0, 2), 0], [v[0] + 70, v[1], 1]);
      for (let i = 0; i < 25; i++) { await dedo("touchMove", [...b.slice(0, 2), 0], [v[0] + 70, v[1] + Math.sin(i / 4 + k) * 40, 1]); await p.waitForTimeout(40) }
      await dedo("touchEnd");
    } else if (g === "fly_body") { const v = await caja(".palo"); if (v) await traza(v, [v[0] + (k % 2 ? 60 : -60), v[1] - 30], 60) }
    else if (z && (g === "golf" || g === "bow")) await traza([z[0], z[1] - 50], [z[0], z[1] + 95], 40, 14);
    else if (z) await traza([z[0] + (k % 2 ? 20 : -20), z[1] + 60], [z[0], z[1] - 90]);
  };
  for (const slug of SOLO.length ? SOLO : TODAS) {
    console.log("\n" + slug);
    try {
      vistas = []; j.orden(slug);
      await p.waitForFunction(() => view && view.screen === "lesson", null, { timeout: 40000 }); await p.waitForTimeout(500);
      await mira(slug + "-0tutorial");
      await p.click("[data-do=begin]", { timeout: 5000 });
      await p.waitForFunction(() => view.screen === "pad" && view.enabled, null, { timeout: 60000 }); await p.waitForTimeout(400);
      await mira(slug + "-1mando");
      // El móvil 1 tiene siempre sus tres botones.
      const pie = await p.evaluate(() => tools.map(b => b.id).join()); if (pie !== "pause,again,menu") mal(`${slug}: atajos del móvil 1: «${pie}»`);
      const t0 = Date.now(), teclas = new Set(); let k = 0, turnos = 0; vistas = [];
      while (Date.now() - t0 < JUGAR * 1000) {
        if (!await listo()) { await p.waitForTimeout(150); const s = await p.evaluate(() => view.screen); if (s === "result") break; continue }
        const t = await p.locator(".teclas button:not(:disabled)").all().catch(() => []);
        if (t.length && k % 4 === 3) { const b = t[(k >> 2) % t.length]; teclas.add(await b.textContent({ timeout: 300 }).catch(() => "")); await b.tap({ timeout: 300 }).catch(() => {}) }
        else { await juega(k); turnos++ }
        k++; await p.waitForTimeout(120);
      }
      const textos = [...new Set(vistas.map(v => [v.screen, v.title, v.text].join(" | ")))], usos = [...new Set(vistas.filter(v => v.pad).flatMap(v => [v.pad.hint, "depósito " + (v.pad.gauge != null), "activo " + v.enabled]))];
      console.log(`  ${turnos} gestos, teclas: ${[...teclas].join(", ") || "—"}`);
      textos.slice(0, 14).forEach(t => console.log("    " + t)); console.log("    · " + usos.join(" · "));
      await mira(slug + "-2jugando");
    } catch (e) { mal(`${slug}: ${e.message.split("\n")[0]} — ${await p.evaluate(() => document.body.innerText.slice(0, 200))}`) }
  }
  if (/panicked/.test(j.registro())) mal("el juego se ha caído: " + /panicked[^\n]*\n[^\n]*/.exec(j.registro())[0]);
  await n.close(); j.parar(); console.log(`\n${malas ? malas + " fallos" : "Todo bien"}`); process.exit(malas ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1) });
