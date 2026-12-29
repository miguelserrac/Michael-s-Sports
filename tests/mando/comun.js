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
      if (m) bien({ http: `http://localhost:${m[1]}`, https: `https://localhost:${m[2]}`, parar, registro: () => salida });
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

module.exports = { juego, navegador, exige, TELEFONO, RAIZ };
