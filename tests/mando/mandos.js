// Lo que manda la web con cada mando táctil, con dedos de verdad (toques, no ratón), lo que sale
// de los sensores y la grabadora. Uso: node tests/mando/mandos.js [carpeta de capturas]
const fs = require("fs");
const path = require("path");
const { juego, navegador, espera, exige, elige, TELEFONO } = require("./comun");

const CAPTURAS = process.argv[2];
let ultimo = [];
const cerca = (a, b, m = .02) => Math.abs(a - b) <= m;

(async () => {
  const j = await juego(), n = await navegador();
  if (CAPTURAS) fs.mkdirSync(CAPTURAS, { recursive: true });
  const c = await n.newContext({ ...TELEFONO, viewport: { width: 360, height: 640 }, acceptDownloads: true }), p = await c.newPage(), errores = [];
  p.on("pageerror", e => errores.push(e.message));
  let movil, dicho = [];
  await p.addInitScript(() => { window.ahora = performance.now.bind(performance); window.parado = null; performance.now = () => window.parado ?? window.ahora() });
  const pausa = ms => p.evaluate(ms => new Promise(f => setTimeout(f, ms)), ms);
  await p.routeWebSocket(/\/ws$/, ws => {
    movil = ws; const pc = ws.connectToServer();
    pc.onMessage(m => { if (!/^\{"t":"(view|buzz)"/.test(m)) ws.send(m) });
    ws.onMessage(m => { const o = JSON.parse(m); if (!o.type && o.t !== "hello") { dicho.push(o); ultimo = dicho } else pc.send(m) });
  });
  await p.goto(j.https + "/?via=ws");
  await p.waitForFunction(() => document.querySelector("#pildora")?.textContent.includes("Conectado"));
  const cdp = await c.newCDPSession(p), foto = async f => { if (CAPTURAS) await p.screenshot({ path: path.join(CAPTURAS, f + ".png") }) };
  const dedo = (type, ...l) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: l.map(([x, y, id = 0]) => ({ x, y, id })) });
  const vista = async (view, tools = []) => { movil.send(JSON.stringify({ t: "view", view, tools })); await pausa(380); dicho = [] };
  const mando = (gesture, mas = {}, enabled = true) => vista({ screen: "pad", title: "¡Te toca!", text: "", enabled, pad: { gesture, ...mas } });
  const caja = async s => { const b = await p.locator(s).first().boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2, b.width, b.height] };
  // Con la máquina cargada, 12 ms de Node pueden ser 200: el trazo lleva su propio reloj, a 60 por
  // segundo justos, y todo lo demás espera con el de la página, que ya ha visto lo anterior.
  const reloj = ms => p.evaluate(ms => { window.parado = ms == null ? null : (window.parado ?? window.ahora()) + ms }, ms);
  const arrastra = async (a, b, pasos = 8, curva = 0) => { for (let i = 1; i <= pasos; i++) { const k = i / pasos; await reloj(16); await dedo("touchMove", [a[0] + (b[0] - a[0]) * k + Math.sin(k * Math.PI / 2) * curva * k, a[1] + (b[1] - a[1]) * k]) } };
  // Y al levantar el dedo vuelve el de verdad.
  const levanta = async (tipo = "touchEnd") => { await dedo(tipo); await reloj(null) };
  const de = t => dicho.filter(o => o.t === t), tipos = () => dicho.map(o => o.t).join();

  for (const g of ["bowl", "disc", "hoop", "pitch"]) {
    await mando(g, { grip: "Coger" });
    const [x, y] = await caja(".zona");
    await dedo("touchStart", [x, y + 80]); await foto(g + "-cogida"); await arrastra([x, y + 80], [x, y - 70]); await levanta(); await pausa(60);
    const s = de("swipe")[0];
    exige(tipos() === "grip,grip,swipe" && dicho[0].on && !dicho[1].on && dicho[1].touch && s.y > .3 && cerca(s.x, 0, .03) && s.v > 2, `${g}: coger, soltar y lanzar`);
  }
  await mando("bowl", { grip: "Coger" });
  { // Curva a la derecha, dejar la bola, dedo que se sale de la pantalla y corte del sistema.
    const [x, y] = await caja(".zona");
    await dedo("touchStart", [x, y + 90]);
    for (let i = 1; i <= 12; i++) { const a = i / 12 * 1.1; await dedo("touchMove", [x + 130 * (1 - Math.cos(a)), y + 90 - 130 * Math.sin(a)]); await pausa(12) }
    await dedo("touchEnd"); await pausa(60);
    exige(de("swipe")[0].c > .3, "bowl: curvar el trazo da efecto a la derecha");
    dicho = []; await dedo("touchStart", [x, y]); await dedo("touchEnd"); await pausa(60);
    exige(tipos() === "grip,grip" && !dicho[1].on && !dicho[1].touch, "bowl: soltar sin mover la deja en el sitio");
    dicho = []; await dedo("touchStart", [x, y]); await dedo("touchMove", [x, y - 40]); await dedo("touchCancel"); await pausa(60);
    exige(tipos() === "grip,grip" && !dicho[1].on, "bowl: si el sistema corta el toque, se suelta");
    dicho = []; await dedo("touchStart", [x, y]); await arrastra([x, y], [x, 4], 6); await levanta(); await pausa(60);
    exige(tipos() === "grip,grip,swipe", "bowl: soltar fuera del dibujo también cuenta");
    await dedo("touchStart", [x, y]); dicho = [];
    await vista({ screen: "watch", title: "Turno de Ana", text: "" }); dicho.length || await pausa(50);
    await dedo("touchEnd"); await mando("bowl", { grip: "Coger" });
    exige(await p.evaluate(() => !agarrado && !dedos.size), "bowl: si cambia la pantalla, no queda nada agarrado");
    // Con el dedo puesto antes de que valga: se agarra al empezar.
    await mando("bowl", { grip: "Coger" }, false); await dedo("touchStart", [x, y]); await pausa(60);
    exige(!de("grip").length, "bowl: antes de tiempo no manda nada");
    await mandoYa(); async function mandoYa() { movil.send(JSON.stringify({ t: "view", view: { screen: "pad", title: "¡Ya!", text: "", enabled: true, pad: { gesture: "bowl", grip: "Coger" } } })); await pausa(120) }
    exige(de("grip").length === 1 && de("grip")[0].on, "bowl: y en cuanto vale, ya la tiene cogida"); await dedo("touchEnd");
  }
  for (const g of ["racket", "paddle", "bat", "blade"]) {
    await mando(g); const [x, y] = await caja(".zona");
    await dedo("touchStart", [x + 70, y]); await arrastra([x + 70, y], [x - 80, y - 30], 7); await foto(g + "-golpe"); await levanta(); await pausa(60);
    exige(de("swipe").length === 1 && de("swipe")[0].x < -.2, `${g}: un trazo es un golpe hacia su lado`);
    dicho = []; await dedo("touchStart", [x + 90, y]); await dedo("touchEnd"); await pausa(60);
    exige(de("swipe").length === 1 && de("swipe")[0].x > .1, `${g}: un toque a la derecha manda a la derecha`);
  }
  { // Dos dedos: guardia con la línea que forman. Y el botón.
    await mando("blade", { grip: "Bloquear" }); const [x, y] = await caja(".zona");
    await dedo("touchStart", [x - 60, y, 0]); await dedo("touchStart", [x - 60, y, 0], [x + 60, y, 1]); await dedo("touchMove", [x - 62, y, 0], [x + 62, y + 1, 1]); await pausa(60); await foto("blade-guardia");
    exige(de("grip").length === 1 && de("grip")[0].on && Math.abs(de("drag").pop().x) > .5, "blade: con dos dedos bloquea en horizontal");
    await dedo("touchEnd"); await pausa(60); exige(!de("grip").pop().on, "blade: al levantarlos baja la guardia");
    dicho = []; const [bx, by] = await caja(".agarre"); await dedo("touchStart", [bx, by]); await dedo("touchMove", [bx, by - 200]); await dedo("touchEnd"); await pausa(60);
    exige(tipos() === "grip,grip" && !dicho[1].on, "blade: el botón se suelta aunque el dedo acabe lejos");
  }
  {
    await mando("bow", { grip: "Tensar" }); const [x, y] = await caja(".zona");
    await dedo("touchStart", [x, y - 20]); await arrastra([x, y - 20], [x - 40, y + 125], 10); await reloj(null); await pausa(60); await foto("bow-tensado");
    const d = de("drag").pop(); await levanta(); await pausa(60);
    exige(cerca(d.x, -40 / 360) && cerca(d.y, -145 / 360) && /drag,grip,swipe$/.test(tipos()) && dicho[0].t === "grip", "bow: coger, tensar arrastrando y soltar");
  }
  {
    await mando("golf"); const [x, y] = await caja(".zona");
    await dedo("touchStart", [x, y - 60]); await arrastra([x, y - 60], [x, y + 120], 8); await reloj(null); await pausa(40); await foto("golf-cargado"); await levanta(); await pausa(60);
    exige(de("drag").length > 2 && de("swipe").length === 1 && de("swipe")[0].y < -.35, "golf: arrastrar carga y soltar golpea");
  }
  {
    await mando("punch", { grip: "Cubrirse" }); const [ix, iy] = await caja(".izq"), [dx, dy] = await caja(".der"), [gx, gy] = await caja(".guardia");
    await dedo("touchStart", [ix, iy]); await dedo("touchEnd"); await dedo("touchStart", [dx, dy]); await dedo("touchEnd"); await pausa(60);
    exige(JSON.stringify(dicho) === '[{"t":"stroke","right":false},{"t":"stroke","right":true}]', "punch: un puño a cada lado");
    dicho = []; await dedo("touchStart", [gx, gy]); await pausa(60); await arrastra([gx, gy], [gx + 80, gy], 6); await reloj(null); await pausa(260); await levanta(); await pausa(60);
    exige(dicho[0].t === "grip" && dicho[0].on && !de("grip")[1].on && de("stick").some(s => s.x === 1) && de("stick").length > 3 && de("stick").pop().x === 0, "punch: cubrirse, esquivar y volver al centro");
  }
  for (const g of ["canoe", "pedal"]) {
    await mando(g); const [ix, iy] = await caja(".izq"), [dx, dy] = await caja(".der");
    // Con los dos pulgares: el segundo toque llega antes de levantar el primero.
    await dedo("touchStart", [ix, iy, 0]); await dedo("touchStart", [ix, iy, 0], [dx, dy, 1]); await dedo("touchEnd", [dx, dy, 1]); await dedo("touchEnd"); await pausa(60);
    exige(de("stroke").map(s => s.right).join() === "false,true", `${g}: un lado y el otro, aunque se pisen`);
  }
  for (const g of ["board", "pedal"]) {
    await mando(g); const [x, y, w] = await caja(".surco");
    await dedo("touchStart", [x, y]); await dedo("touchMove", [x + w, y]); await pausa(300); const s = de("stick"); await dedo("touchEnd"); await pausa(60);
    exige(s.length >= 2 && s.pop().x === 1 && de("stick").pop().x === 0, `${g}: el deslizador se mantiene y vuelve al centro`);
  }
  { await mando("board"); const [x, y] = await caja(".salto"); await dedo("touchStart", [x, y]); await dedo("touchEnd"); await pausa(60); exige(tipos() === "hop", "board: saltar"); }
  {
    await mando("handlebar", { grip: "Gas" }); const [x, y] = await caja(".volante"), [bx, by] = await caja(".agarre");
    await dedo("touchStart", [bx, by, 0]); await dedo("touchStart", [bx, by, 0], [x + 90, y, 1]);
    for (let i = 1; i <= 6; i++) { const a = i * .1; await dedo("touchMove", [bx, by, 0], [x + 90 * Math.cos(a), y + 90 * Math.sin(a), 1]); await pausa(30) }
    await foto("handlebar-girado");
    exige(de("grip")[0].on && cerca(de("stick").pop().x, .6 / 1.05, .05), "handlebar: gas con un dedo y giro con otro");
    await dedo("touchEnd"); await pausa(60);
    exige(!de("grip").pop().on && de("stick").pop().x === 0, "handlebar: soltar endereza y corta el gas");
  }
  for (const g of ["fly_body", "fly_plane"]) {
    await mando(g); const [x, y, w] = await caja(".palo");
    await dedo("touchStart", [x, y]); await dedo("touchMove", [x + w, y]); await pausa(60); const a = de("stick").pop(); await dedo("touchMove", [x, y - w]); await pausa(60); await foto(g + "-arriba");
    const b = de("stick").pop(); await dedo("touchEnd"); await pausa(60);
    exige(cerca(a.x, 1) && cerca(b.y, 1) && de("stick").pop().y === 0, `${g}: la palanca llega a tope y vuelve`);
  }
  await mando("golf", { keys: [{ label: "Madera", on: true }, { label: "Putt" }, { label: "Wedge", off: true }] });
  await p.locator(".teclas button").nth(1).tap(); await pausa(60);
  exige(JSON.stringify(de("key")) === '[{"t":"key","id":1}]', "teclas del mando");

  // Dos dedos inclinan el disco; lo lanza el primero.
  await mando("disc", { grip: "Coger el disco" });
  for (const lado of [1, -1]) {
    const [x, y] = await caja(".zona"), cdp = await p.context().newCDPSession(p);
    const dos = (type, ...ps) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: ps.map(([x, y], id) => ({ x, y, id })) });
    dicho = [];
    await dos("touchStart", [x - 50, y + 60]); await dos("touchStart", [x - 50, y + 60], [x + 50, y + 60 + lado * 45]); await pausa(60);
    for (let i = 1; i <= 8; i++) { await dos("touchMove", [x - 50, y + 60 - i * 18], [x + 50, y + 60 + lado * 45 - i * 18]); await pausa(12); if (i === 4) await foto("disc-inclinado" + lado) }
    await dos("touchEnd"); await pausa(80);
    const s = de("swipe");
    exige(s.length === 1 && Math.sign(s[0].c) === lado && Math.abs(s[0].c) > .4 && s[0].y > .2 && de("grip").length === 2, `disco: dos dedos lo inclinan ${lado > 0 ? "a la derecha" : "a la izquierda"}: ${JSON.stringify(s)}`);
  }

  // ---------------------------------------------------------------- sensores
  const mide = async (o, r, a, g, veces = 40) => {
    dicho = [];
    await p.evaluate(async ([o, r, a, g, veces]) => {
      for (let i = 0; i < veces; i++) {
        if (o) dispatchEvent(new DeviceOrientationEvent("deviceorientation", o));
        dispatchEvent(new DeviceMotionEvent("devicemotion", { rotationRate: r || {}, acceleration: a || {}, accelerationIncludingGravity: g, interval: 16 }));
        await new Promise(f => setTimeout(f, 16));
      }
    }, [o, r, a, g, veces]);
    return de("motion").pop().s.pop();
  };
  const xyz = (x, y, z) => ({ x, y, z }), giro = (alpha, beta, gamma) => ({ alpha, beta, gamma }), H = Math.SQRT1_2;
  await vista({ screen: "test", title: "Prueba de mando", text: "Muévelo", buttons: [] });
  let m = await mide(giro(0, 90, 0), giro(0, 0, 0), xyz(1, 2, 3), xyz(1, 11.81, 3));
  exige([H, 0, 0, H].every((v, i) => cerca(m[i + 1], v)) && [1, 2, 3].every((v, i) => cerca(m[i + 8], v)), "de pie: cuaternión y aceleración de Android");
  m = await mide(giro(0, 90, 0), giro(0, 0, 0), xyz(-1, -2, -3), xyz(-1, -11.81, -3), 60);
  exige([1, 2, 3].every((v, i) => cerca(m[i + 8], v)), "de pie: la aceleración del iPhone sale con el mismo signo");
  m = await mide(giro(90, 0, 0), giro(57.2958, 114.5916, 171.8873), null, xyz(0, 0, -9.81));
  exige([1, 2, 3].every((v, i) => cerca(m[i + 5], v)) && [8, 9, 10].every(i => cerca(m[i], 0, .4)) && cerca(m[3], H, .06), "alpha, beta y gamma del giro son x, y, z en rad/s; sin aceleración propia, se resta la gravedad");
  const horas = de("motion").flatMap(o => o.s.map(s => s[0]));
  exige(horas.every((t, i) => !i || t > horas[i - 1]) && de("motion").length < horas.length, "muestras en orden y en lotes");
  await foto("prueba-con-sensores");
  await vista({ screen: "wait", title: "Espera", text: "", edit: false });
  await mide(giro(0, 0, 0), giro(0, 0, 0), xyz(0, 0, 0), xyz(0, 0, -9.81), 60);
  const pulsos = de("motion").flatMap(o => o.s), tiempo = pulsos.length && pulsos[pulsos.length - 1][0] - pulsos[0][0];
  exige(pulsos.length && pulsos.length <= tiempo / .4 + 2, `fuera del mando, solo un pulso (${pulsos.length} muestras en ${tiempo.toFixed(1)} s)`);

  // Girar la pantalla con la bola cogida no la suelta.
  await mando("bowl", { grip: "Coger la bola" });
  { const [x, y] = await caja(".zona"); await dedo("touchStart", [x, y]); await p.setViewportSize({ width: 640, height: 360 }); await pausa(200);
    exige(de("grip").length === 1 && await p.evaluate(() => agarrado), "si la pantalla gira a medio gesto, la bola sigue en la mano");
    await dedo("touchEnd"); await pausa(60); exige(!de("grip").pop().on, "y se suelta al levantar el dedo"); await p.setViewportSize({ width: 360, height: 640 }); }

  // El dedo que se escurre mientras el brazo lanza no es un trazo.
  const quieto = (r = 0) => p.evaluate(r => { clearInterval(window.r0); window.r0 = setInterval(() => { dispatchEvent(new DeviceOrientationEvent("deviceorientation", { alpha: 0, beta: 0, gamma: 0 })); dispatchEvent(new DeviceMotionEvent("devicemotion", { rotationRate: { alpha: r, beta: 0, gamma: 0 }, acceleration: { x: 0, y: 0, z: 0 }, accelerationIncludingGravity: { x: 0, y: 0, z: -9.81 }, interval: 16 })) }, 16) }, r);
  await quieto(); await mando("bowl", { grip: "Coger la bola" });
  { const [x, y] = await caja(".zona"); await dedo("touchStart", [x, y]); await quieto(500); await pausa(120); await arrastra([x, y], [x, y - 90], 8); await foto("bowl-con-sensores"); await levanta(); await pausa(60);
    exige(!de("swipe").length && !de("grip").pop().on && !de("grip").pop().touch, "si se mueve el brazo, manda el brazo"); }
  await quieto();
  await vista({ screen: "lesson", title: "Bolos", steps: [["Mantén pulsado el botón: tienes la bola agarrada.", "Pon el dedo."], ["Balancea el brazo atrás y luego hacia delante, como en la bolera.", "Desliza."], ["Suelta el botón (¡no el móvil!) y gira la muñeca para dar efecto.", "Curva."]], gesture: "bowl", strap: true, buttons: [{ id: "begin", label: "¡A jugar!", style: "grande" }] });
  await foto("tutorial-con-sensores");
  exige(await p.evaluate(() => document.querySelector(".correa") && document.querySelector(".pasos").textContent.includes("Balancea") && document.querySelector(".practica").clientHeight > 110), "con sensores: aviso de la correa y pasos con el móvil");

  // ---------------------------------------------------------------- grabadora
  const [px, py] = await caja("#pildora");
  await dedo("touchStart", [px, py]); await pausa(2200); await dedo("touchEnd"); await pausa(350); await foto("grabadora");
  await p.selectOption("#ggesto", "racket"); await p.selectOption("#ggolpe", "backhand"); await pausa(150); await foto("grabadora-tenis");
  exige(await p.evaluate(() => [...document.querySelectorAll("#gficha .marca")].every(l => l.offsetWidth > 250) && document.querySelector("#gtenis").offsetWidth > 250), "la grabadora pregunta el golpe de tenis, y todo cabe");
  await p.selectOption("#ggesto", "bowl"); await p.fill("#gveces", "2"); await p.click("#gboton");
  await p.waitForFunction(() => document.querySelector("#gboton")?.textContent === "Parar", null, { timeout: 6000 });
  const [ax, ay] = await caja("#gagarra"); await dedo("touchStart", [ax, ay]); await pausa(400); await dedo("touchEnd"); await pausa(200);
  await p.click("#gboton"); await pausa(100); await foto("grabadora-fin");
  const [baja] = await Promise.all([p.waitForEvent("download"), p.click("[data-act=baja]")]);
  const traza = JSON.parse(fs.readFileSync(await baja.path())), modelo = JSON.parse(fs.readFileSync(path.join(__dirname, "../traces/sintetica-bowl.json")));
  exige(Object.keys(modelo).every(k => k in traza) && traza.formato === modelo.formato && traza.version === modelo.version && traza.gesture === "bowl" && traza.times === 2 && traza.samples.every(s => s.length === 11) && traza.events.map(e => e[1] + e[2]).join() === "center1,grip1,grip0", `la grabadora da una traza con el formato de las pruebas (${traza.samples.length} muestras)`);
  // ---------------------------------------------------------------- lo que no es jugar
  await p.click("[data-act=hoja]");
  await mando("bowl", { grip: "Coger" });
  { // El gesto de atrás, en pleno golpe: avisa, no se sale y no deja nada pulsado.
    const [x, y] = await caja(".zona"); await dedo("touchStart", [x, y]); await dedo("touchEnd"); await pausa(60);
    await dedo("touchStart", [x, y]); dicho = []; await p.evaluate(() => history.back()); await pausa(200);
    exige(await p.evaluate(() => document.querySelector("#brindis.ver") && !agarrado) && !de("grip").pop().on, "atrás: avisa y suelta, pero no se va de la partida"); await dedo("touchEnd");
    exige(await p.evaluate(() => history.state && history.state.mando), "atrás: y otro toque lo vuelve a armar");
  }
  { // Cortar la partida de todos pide dos toques.
    await vista({ screen: "watch", title: "Turno de Ana", text: "" }, [{ id: "pause", label: "Pausa", style: "gris" }, { id: "menu", label: "Menú", style: "gris" }]);
    await p.locator("#pie [data-do=menu]").tap(); await pausa(60);
    exige(!de("action").length && await p.evaluate(() => document.querySelector("#pie .duda").textContent === "¿Seguro?"), "menú: el primer toque pregunta");
    await p.locator("#pie [data-do=menu]").tap(); await pausa(60);
    exige(de("action").map(a => a.id).join() === "menu", "menú: y el segundo sale");
  }
  // Sensores negados y sensores que no hay: se dice, y se sigue con el dedo.
  for (const [que, da, texto] of [["negados", "denied", "Has dicho que no"], ["que no dan datos", "granted", "no da datos"]]) {
    const o = await n.newContext({ ...TELEFONO, viewport: { width: 360, height: 640 } }), q = await o.newPage();
    q.on("pageerror", e => errores.push(e.message));
    await q.addInitScript(da => { for (const D of [DeviceMotionEvent, DeviceOrientationEvent]) D.requestPermission = () => Promise.resolve(da); addEventListener("deviceorientation", e => e.stopImmediatePropagation(), true); addEventListener("devicemotion", e => e.stopImmediatePropagation(), true) }, da);
    await q.goto(j.https + "/?via=ws"); await q.waitForFunction(() => dentro);
    await elige(q, "sensores"); await q.waitForFunction(t => document.querySelector("#hoja.ver") && document.querySelector("#hoja").textContent.includes(t), texto, { timeout: 8000 });
    await q.click("#hoja [data-act=hoja]"); exige(await q.evaluate(() => dentro && !document.querySelector("#hoja.ver")), `sensores ${que}: lo dice y sigue con el dedo`);
    await q.waitForTimeout(1800);
    exige(await q.evaluate(() => !document.querySelector("#entrada.ver") && !document.querySelector("#sens").hidden), "no vuelve a preguntar, pero el botón sigue ahí");
    await o.close();
  }
  { // Quien prefiere el dedo no vuelve a ver la pregunta; y si cambia de idea, el botón la olvida.
    const o = await n.newContext({ ...TELEFONO, viewport: { width: 360, height: 640 } }), q = await o.newPage(), entra = () => espera(q, () => dentro && view && performance.now() > 2200, "");
    q.on("pageerror", e => errores.push(e.message));
    await q.goto(j.https + "/?via=ws"); await elige(q, "dedo"); await q.reload(); await entra();
    exige(await q.evaluate(() => !document.querySelector("#entrada.ver") && !document.querySelector("#sens").hidden), "jugar tocando: se recuerda y no vuelve a preguntar");
    await q.click("#sens"); await q.waitForFunction(() => document.querySelector("#hoja.ver")); await q.reload(); await espera(q, () => document.querySelector("#entrada.ver"), "y si se pide activar, se olvida");
    await o.close();
  }
  exige(!errores.length, "sin errores en la página " + errores.join("; "));
  await n.close(); j.parar(); console.log("\nTodo bien"); process.exit(0);
})().catch(e => { console.error("\n✗ " + e.message, JSON.stringify(ultimo).slice(0, 700)); process.exit(1) });
