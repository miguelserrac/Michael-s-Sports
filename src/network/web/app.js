const $=(s,e=document)=>e.querySelector(s),vista=$("#vista"),ed=$("#editor");
let seat=0,fields=[],look={outfits:[]},tools=[],mine=null,library=[],seguro=0,view=null,draft=null,tab="",modo=null,quieto=0;
const esc=s=>String(s).replace(/[&<>"']/g,c=>"&#"+c.charCodeAt(0)+";");
const limita=(v,a=-1,b=1)=>Math.max(a,Math.min(b,v)),fija=(v,n=3)=>+v.toFixed(n);
const memo={},guarda={get(k){try{return localStorage.getItem(k)||memo[k]}catch{return memo[k]}},set(k,v){memo[k]=v;try{localStorage.setItem(k,v)}catch{}}};
const UA=navigator.userAgent,IOS=/iP(hone|ad|od)/.test(UA)||/Macintosh/.test(UA)&&navigator.maxTouchPoints>1,SISTEMA=IOS?"ios":/Android/.test(UA)?"android":"other";
const BUSCA=new URLSearchParams(location.search),FORZADA=["ws","sse"].includes(BUSCA.get("via"))?BUSCA.get("via"):"";

/* El `player_token` identifica a este móvil: con él se recupera el sitio y el avatar. */
{ // Al pasar a la página segura, el sitio viaja en la propia dirección.
  const t=/^#t=([\w-]{8,64})$/.exec(location.hash);if(t){guarda.set("player_token",t[1]);history.replaceState(null,"",location.pathname+location.search)}
}
const token=()=>guarda.get("player_token")||"";

/* ---------- Enchufes ----------
   Dos formas de hablar con el PC, con los mismos mensajes: WebSocket, o `EventSource` para oír
   y `POST` para hablar. La segunda está por Safari, que no abre un `wss` con el certificado
   propio del juego aunque se haya aceptado la página. */
/* Dónde va el dedo mientras arrastra: solo importa lo último. Soltar, en cambio, se dice siempre. */
const sigueIgual=o=>(o.t==="stick"||o.t==="drag")&&!!(o.x||o.y);
function enchufeWs(oye,cae){
  const s=new WebSocket(`${location.protocol==="https:"?"wss":"ws"}://${location.host}/ws`);
  s.onopen=()=>oye(null);
  s.onmessage=e=>oye(e.data);
  s.onclose=e=>cae(e.code);
  return{
    abierto:()=>s.readyState===1,
    manda(o){if(s.readyState===1&&!(sigueIgual(o)&&s.bufferedAmount>12e3))s.send(JSON.stringify(o))},
    // Con la Wi-Fi atascada, las muestras viejas sobran: esperan aquí y no en la cola del navegador.
    directo:true,
    muestras(l){if(s.readyState!==1||s.bufferedAmount>12e3)return false;s.send(JSON.stringify({t:"motion",s:l}));return true},
    cierra(){s.onopen=s.onmessage=s.onclose=null;try{s.close()}catch{}}
  };
}
function enchufeSse(oye,cae){
  const s=new EventSource("/sse");
  let clave="",n=0,cola=[],moviendo=[],volando=false,muerto=false;
  const fin=c=>{if(muerto)return;cierra();cae(c)},cierra=()=>{muerto=true;s.onmessage=s.onerror=null;s.close()};
  s.onmessage=e=>{
    let m;try{m=JSON.parse(e.data)}catch{return}
    if(m.type==="open"){clave=m.key;oye(null);sube()}else if(m.type==="bye")fin(m.code);else oye(e.data);
  };
  s.onerror=()=>fin(1006);
  /* Una sola petición a la vez, y lo que llegue mientras tanto va junto en la siguiente. Si la
     respuesta se pierde se repite con su mismo número, y el PC no la cuenta dos veces. */
  async function sube(){
    if(volando||muerto||!clave)return;
    volando=true;
    while(!muerto&&(cola.length||moviendo.length)){
      const l=cola.splice(0,40);
      if(moviendo.length)l.push({t:"motion",s:moviendo.splice(0,32)});
      const cuerpo=l.map(o=>JSON.stringify(o)).join("\n");n++;
      for(let i=0;;i++){
        const c=new AbortController(),t=setTimeout(()=>c.abort(),3000);let r=0;
        try{r=(await fetch(`/post/${clave}/${n}`,{method:"POST",body:cuerpo,signal:c.signal,cache:"no-store"})).status}catch{}
        clearTimeout(t);
        if(muerto)return;
        if(r&&r<300||r===413)break;
        if(r===410||r===403||i>2)return fin(1006);
        await new Promise(f=>setTimeout(f,120*(i+1)));
      }
    }
    volando=false;
  }
  return{
    abierto:()=>!!clave&&!muerto,
    // Un mensaje va siempre detrás de las muestras que se tomaron antes que él. Con la Wi-Fi
    // atascada, el dedo que sigue arrastrando pisa lo que aún no ha salido, y nada se acumula.
    manda(o){
      const u=cola[cola.length-1];
      if(u&&u.t===o.t&&sigueIgual(o)&&sigueIgual(u))cola[cola.length-1]=o;
      else{if(moviendo.length)cola.push({t:"motion",s:moviendo.splice(0,32)});cola.push(o)}
      sube();
    },
    muestras(l){moviendo=moviendo.concat(l).slice(-60);sube();return true},
    cierra
  };
}

/* ---------- Conexión ----------
   Hay un solo enchufe vivo, el de la generación `gen`. Antes de abrir otro, al anterior se le
   quitan los avisos y se cierra: ni un cierre que llega tarde estropea la conexión nueva, ni
   quedan enchufes a medias, que en Chrome bloquean los siguientes hasta cerrar la aplicación.
   Si uno no llega a hablar se prueba con el otro en el acto. Nunca se deja de intentar. */
const azar=()=>1+Math.floor(Math.random()*4e9);
let pagina=azar(),apagado=0;
const ESPERAS=[300,600,1200,2000,2500],LATIDO=3000,VIGILA=2000,ZOMBI=8000,MUDO=2600,SONDA=1500;
let red=null,via=FORZADA||guarda.get("via")||"ws",hablado=false,cambios=0,gen=0,dentro=false,intento=0,fallos=0,vuelve=0,sonda=0,nacio=0,ultimo=0,eco=0,ida=null,caida=0,tic=Date.now(),lleno=false,otra=false;
const abierto=()=>!!red&&red.abierto();
const send=o=>{if(!abierto())return false;vacia();red.manda(o);return true};
const late=()=>{if(!abierto())return false;const o={type:"ping",t:Date.now()};if(ida!=null){o.rtt=ida;ida=null}red.manda(o);return true};
function desenchufa(){gen++;clearTimeout(vuelve);clearTimeout(sonda);vuelve=sonda=0;const v=red;red=null;if(v)v.cierra()}
function conecta(){
  desenchufa();otra=hablado=false;nacio=ultimo=Date.now();sinRed();
  const g=gen,oye=d=>{
    if(g!==gen)return;ultimo=Date.now();
    if(d===null){red.manda({t:"hello",token:token(),hidden:document.hidden,os:SISTEMA,page:pagina});return void late()}
    let m;try{m=JSON.parse(d)}catch{return}
    if(!hablado){hablado=true;cambios=0;if(!FORZADA&&(via==="ws"||guarda.get("via")!=="ws"))guarda.set("via",via)}
    if(m.type==="pong"){eco=m.t;ida=Math.max(0,Date.now()-m.t)}else recibe(m);
  },cae=c=>{
    if(g!==gen)return;
    // El sitio lo tiene otra pestaña de este móvil: pelearse por él las cortaría a las dos.
    if(c===4000){desenchufa();otra=true;sinRed()}else if(!hablado)alterna();else reintenta();
  };
  try{red=(via==="ws"?enchufeWs:enchufeSse)(oye,cae)}catch{alterna()}
}
/* Este camino no ha llegado a hablar: al otro sin esperar, pero una vez por intento. */
function alterna(){
  if(!FORZADA)via=via==="ws"?"sse":"ws";
  if(!FORZADA&&cambios++%2===0){fallos++;conecta()}else reintenta();
}
function reintenta(){desenchufa();fallos++;sinRed();vuelve=setTimeout(conecta,lleno?5000:ESPERAS[Math.min(intento++,ESPERAS.length-1)])}
/* El enchufe parece abierto pero no hay nadie: fuera, y otro en el acto. */
function renueva(){fallos++;conecta()}
/* Pregunta al PC y, si no contesta enseguida, renueva la conexión. Vale su respuesta y no
   otro mensaje, que podía venir de camino desde antes. */
function sondea(){
  const t=Date.now(),g=gen;if(sonda||!late())return;
  sonda=setTimeout(()=>{sonda=0;if(g===gen&&eco<t)renueva()},SONDA);
}
function vigila(){
  const t=Date.now(),dormida=t-tic>VIGILA*3;tic=t;
  if(otra)return;
  if(!red){if(!vuelve&&!document.hidden)conecta()}
  else if(!hablado){if(t-nacio>MUDO)alterna()}
  // Con la página congelada no se oía nada: antes de darlo por muerto, se pregunta.
  else if(dormida)sondea();
  else if(t-ultimo>ZOMBI)renueva();
}
/* Con el móvil bloqueado o en otra aplicación no hay quien juegue: a los pocos segundos se suelta
   la conexión, y el PC, pasado su margen, pone a la CPU. Al volver se recupera el sitio. */
const AUSENTE=6000;
function visible(e){
  clearTimeout(apagado);
  if(!document.hidden)return despierta(e);
  // Los sensores paran, y al volver pueden medir desde otro cero.
  pagina=azar();sueltaTodo();apagado=setTimeout(()=>{if(document.hidden){desenchufa();sinRed()}},AUSENTE);
}
/* Entró por el camino largo. Si ahora el WebSocket abre, la próxima vez se empieza por él. */
let tanteo=0;
function tantea(){
  if(tanteo||FORZADA||via!=="sse")return;
  tanteo=setTimeout(()=>{try{
    const s=new WebSocket(`${location.protocol==="https:"?"wss":"ws"}://${location.host}/ws`);
    s.onopen=()=>{guarda.set("via","ws");s.close()};
  }catch{}},5000);
}
/* El juego se ha actualizado con esta página abierta: se recarga, una sola vez. */
function caduca(v){
  if(!v||v===VERSION||guarda.get("version")===v)return false;
  guarda.set("version",v);recarga();return true;
}
/* Al volver a la pestaña, desbloquear el móvil o recuperar la Wi-Fi no se espera a nadie. */
function despierta(e){
  if(document.hidden)return;mantenDespierto();
  if(otra&&e.type==="online")return;
  if(hablado&&abierto())return sondea();
  // Estos avisos llegan a pares: el primero ya la está abriendo.
  if(red&&Date.now()-nacio<SONDA)return;
  intento=0;conecta();
}
function reconecta(){vibra(15);intento=0;conecta()}
/* Página nueva, y con ella otra ocasión de aceptar el certificado. El sitio viaja en la dirección. */
function recarga(){BUSCA.set("r",Date.now());location.replace(`${location.origin}/?${BUSCA}#t=${token()}`)}

/* El gesto de atrás de Android sale de la partida en pleno golpe. Con una página de más debajo, el
   primero solo avisa. Los navegadores piden que se ponga tras un toque. */
function ancla(){if(!IOS&&!(history.state&&history.state.mando))try{history.pushState({mando:1},"")}catch{}}

/* Píldora y aviso. Un microcorte solo cambia la píldora; el aviso grande sale a los 2 s. */
function sinRed(){
  if(dentro||!caida){dentro=false;caida=Date.now();setTimeout(estadoRed,2050);setTimeout(estadoRed,6050)}
  estadoRed();
}
function conRed(){dentro=true;lleno=false;caida=intento=fallos=0;estadoRed()}
function estadoRed(){
  const t=Date.now()-caida,p=$("#pildora"),primera=!mine;
  p.className=dentro?"":otra||t>6000?"no":"casi";
  p.lastChild.textContent=dentro?"Conectado":otra?"En otra pestaña":t>6000?"Reconectar":primera?"Conectando…":"Reconectando…";
  $("#redt").textContent=otra?"Tienes el mando en otra pestaña":lleno?"¡La partida está llena!":primera?"Conectando…":"Reconectando…";
  $("#redp").textContent=otra?"Este móvil solo puede llevar un mando a la vez. Sigue en la otra pestaña o tráetelo aquí.":lleno?"Ya hay 8 móviles conectados. Volveré a probar en un momento.":"Sigo intentándolo. Comprueba que el móvil está en la misma red Wi-Fi que el ordenador y que el juego sigue abierto.";
  $("#redb").textContent=otra?"Usar esta pestaña":"Reconectar";
  $("#cert").hidden=!(location.protocol==="https:"&&!otra&&!lleno&&fallos>4);
  $("#red").classList.toggle("ver",!dentro&&(otra||lleno||t>2000));
}

/* Pantalla encendida mientras se juega. Basta un permiso, que el sistema retira al salir. */
let bloqueo=null,pidiendo=false;
async function mantenDespierto(){
  if(!navigator.wakeLock||pidiendo||document.hidden||(bloqueo&&!bloqueo.released))return;
  pidiendo=true;try{bloqueo=await navigator.wakeLock.request("screen")}catch{}pidiendo=false;
}

/* ---------- Avisos ----------
   Vibración, y donde no la hay (iPhone), un sonido corto y un destello de color. */
const vibra=n=>{try{return!!navigator.vibrate&&navigator.vibrate(n)}catch{return false}};
let audio=null;
function despiertaAudio(){
  try{audio=audio||new(window.AudioContext||window.webkitAudioContext)();if(audio.state!=="running")audio.resume()}catch{}
}
const SONES={tick:[[0,520,.06]],turn:[[0,660,.1],[.13,990,.18]],good:[[0,880,.08],[.08,1320,.14]],bad:[[0,240,.2]],hit:[[0,150,.09],[.05,90,.16]]};
function suena(k){
  if(!audio||audio.state!=="running")return;
  for(const[t,f,d]of SONES[k]||[]){
    const o=audio.createOscillator(),g=audio.createGain(),a=audio.currentTime+t;
    o.type=k==="hit"||k==="bad"?"triangle":"sine";o.frequency.setValueAtTime(f,a);if(k==="hit")o.frequency.exponentialRampToValueAtTime(f*.5,a+d);
    g.gain.setValueAtTime(.0001,a);g.gain.exponentialRampToValueAtTime(.3,a+.012);g.gain.exponentialRampToValueAtTime(.0001,a+d);
    o.connect(g).connect(audio.destination);o.start(a);o.stop(a+d+.02);
  }
}
function avisa(k,patron){
  if(!IOS&&navigator.vibrate){vibra(patron);return}
  suena(k);const d=$("#destello");d.className="";void d.offsetWidth;d.className=SONES[k]?k:"good";
}
function brindis(t){const b=$("#brindis");b.textContent=t;b.className="ver";clearTimeout(brindis.t);brindis.t=setTimeout(()=>b.className="",3000)}

/* ---------- Mensajes ---------- */
function recibe(m){
  if(m.t==="welcome"){
    if(caduca(m.version))return;
    seat=m.seat;fields=m.fields;look=m.look;seguro=m.secure||0;guarda.set("player_token",m.token);
    document.documentElement.style.setProperty("--c",m.color);
    $("#hjug").textContent="Jugador "+(seat+1);conRed();ofreceSensores();setTimeout(ofreceSensores,DUDA+50);vuelveAgarrar();tantea();
  }else if(m.t==="avatars"){mine=m.mine;library=m.library;cabecera();if(modo==="lib")biblioteca();else if(!modo)pinta()}
  else if(m.t==="full"){lleno=true;estadoRed()}
  else if(m.t==="view"){view=m.view;tools=m.tools||[];pinta()}
  else if(m.t==="buzz")avisa(m.kind,m.pattern);
}
function cabecera(){if(!mine)return;$("#cara").innerHTML=dibuja(mine,"cara");$("#hnom").textContent=mine.name}

/* ---------- Pantallas ---------- */
/* Letras de la palabra más larga: con ellas el CSS sabe cuánto puede crecer un texto. */
const letras=t=>Math.max(1,...String(t||"").split(/\s+/).map(p=>[...p].length));
const flecha=(d,c="")=>`<svg viewBox="0 0 24 24" class="${c}"><path transform="rotate(${{u:0,r:90,d:180,l:270}[d]} 12 12)" d="M10.300 4.800a2 2 0 0 1 3.400 0l7.600 12.400a1.900 1.900 0 0 1-1.700 2.900H4.400a1.900 1.900 0 0 1-1.700-2.900z"/></svg>`;
const cruz=()=>`<div class="cruz">${[["up","u","Arriba"],["down","d","Abajo"],["left","l","Izquierda"],["right","r","Derecha"]].map(([n,c,t])=>`<button class="${c}" data-nav="${n}" aria-label="${t}">${flecha(c)}</button>`).join("")}<button class="o" data-nav="ok">OK</button></div>`;
/* Cada botón es el gemelo de uno de la tele: se pide por su identificador. */
function boton(b,elige){
  const cara=b.id.startsWith("face:")&&library.find(a=>"face:"+a.id===b.id),l=`style="--l:${letras(b.label)}"`;
  if(b.off||b.soon)return`<button class="btn" ${l} disabled>${esc(b.label)}${b.soon?"<small>Próximamente</small>":""}</button>`;
  return`<button class="btn ${cara?"carita":elige?"opcion":b.style||"blanco"} ${b.on?"sel":""}" ${l} data-do="${esc(b.id)}" ${elige?`aria-pressed="${!!b.on}"`:""}>${cara?`<span class="redondel">${dibuja(cara,"cara")}</span><span>${esc(b.label)}</span>`:esc(b.label)}</button>`;
}
function grupo(g){
  const l=g.buttons;if(!l.length)return"";
  const elige=l.some(b=>b.on),forma=l.some(b=>b.id.startsWith("face:"))?"caritas":l.length>4&&l.every(b=>b.label.length<3)?"nums":"";
  return`<section class="grupo ${g.title?"con":""}">${g.title?`<h2>${esc(g.title)}</h2>`:""}<div class="rej ${forma}">${l.map(b=>boton(b,elige)).join("")}</div></section>`;
}
const texto=v=>`<div class="txt"><h1 id="tit">${esc(v.title)}</h1><p id="tex">${esc(v.text||"")}</p></div>`;
const botones=l=>l&&l.length?`<div class="pila">${l.map(b=>boton(b)).join("")}</div>`:"";
const figura=()=>mine?`<div class="figura">${dibuja(mine,"todo")}</div>`:"";
const RISAS=["😂","😱","👏","🔥"],NOMBRES=["Risa","Susto","Aplauso","Fuego"];
const risas=()=>`<div class="risas">${RISAS.map((r,i)=>`<button data-emote="${i}" aria-label="${NOMBRES[i]}">${r}</button>`).join("")}</div>`;
const MOVIL=`<svg viewBox="0 0 120 120" class="apuntando"><g class="tele"><rect x="18" y="8" width="84" height="46" rx="7" fill="#242a45"/><rect x="23" y="13" width="74" height="36" rx="3" fill="#7fe0d8"/><circle cx="60" cy="31" r="10" fill="none" stroke="#fff" stroke-width="3"/><circle cx="60" cy="31" r="3" fill="#fa6a63"/></g><g class="ondas" fill="none" stroke="#fa6a63" stroke-width="3" stroke-linecap="round"><path d="M52 66q8-7 16 0"/><path d="M47 60q13-11 26 0"/></g><g class="movil"><path d="M44 74h32l8 40H36z" fill="#fff" stroke="#242a45" stroke-width="3" stroke-linejoin="round"/><path d="M47 79h26l5 27H42z" fill="#14b5ac"/></g></svg>`;
/* Con sensores se lee la primera frase de cada paso; sin ellos, la del dedo. */
const pasos=l=>`<ol class="pasos">${l.map(p=>`<li>${esc(p[vivo()?0:1])}</li>`).join("")}</ol>`;
const CORREA=`<div class="correa"><svg viewBox="0 0 24 24"><path d="M9 2h6a3 3 0 0 1 3 3v11a3 3 0 0 1-3 3H9a3 3 0 0 1-3-3V5a3 3 0 0 1 3-3zm3 17v3m-3-1c1 2 5 2 6 0" fill="none" stroke="currentColor" stroke-width="2.200" stroke-linecap="round"/></svg><span>Ponte la correa o una funda que agarre bien, y deja sitio alrededor.</span></div>`;
const AGARRE={bowl:"Coger la bola",bow:"Tensar",disc:"Coger el disco",hoop:"Coger el balón",pitch:"Coger la bola",blade:"Bloquear",punch:"Cubrirse",handlebar:"Gas",fly_plane:"Acelerar"};
const PANTALLAS={
  menu:v=>`${texto(v)}${v.nav?cruz():""}${v.groups.map(grupo).join("")}${v.nav?"":`<details class="masnav"><summary>Mover el foco de la tele</summary>${cruz()}</details>`}`,
  wait:v=>`${v.cheer?risas():v.edit?figura():`<div class="espera"><i></i><i></i><i></i></div>`}<div class="pila">${texto(v)}${v.edit?`<button class="btn blanco" data-act="lib">Cambiar de avatar</button>`:""}</div>`,
  lobby:v=>`${figura()}<div class="pila">${texto(v)}<button class="btn grande ${v.ready?"verde":"coral"}" data-act="listo">${v.ready?"¡Listo!":"Estoy listo"}</button><div class="fila"><button class="btn blanco" data-act="lib">Elegir avatar</button><button class="btn blanco" data-act="nuevo">Crear el mío</button></div></div>`,
  lesson:v=>`<div class="lado"><div class="txt"><h1 id="tit">${esc(v.title)}</h1></div>${v.strap&&vivo()?CORREA:""}${pasos(v.steps)}${v.ready===undefined?botones(v.buttons):`<div class="fila"><button class="btn ${v.ready?"verde":"coral"}" data-act="listo">${v.ready?"¡Listo!":"Listo"}</button>${v.buttons.map(b=>boton(b)).join("")}</div>`}</div><div class="juego practica">${mando({gesture:v.gesture,grip:/ Disparar/.test(v.steps.join())?"Disparar":AGARRE[v.gesture]||""})}</div>`,
  center:v=>`${texto(v)}${MOVIL}<button class="btn coral grande" data-act="centra">Centrar</button><p class="nota">El borde de arriba del móvil, hacia la tele.</p>`,
  pad:v=>`<div class="lado">${texto(v)}<div class="deposito" hidden><i></i></div><div class="teclas"></div><p class="nota" id="ayuda"></p></div><div class="juego">${mando(v.pad)}</div>`,
  watch:v=>`${texto(v)}${risas()}`,
  test:v=>`${texto(v)}<div class="prueba"><div class="mesa"><div class="cubo" id="cubo"><b>▲</b></div></div><div class="datos">${[["w","Giro"],["a","Impulso"]].map(([k,n])=>`<div>${n}<span class="barra"><i id="b${k}"></i></span></div>`).join("")}<dl><dt>Muestras</dt><dd id="dhz">—</dd><dt>Ida y vuelta</dt><dd id="dms">—</dd><dt>Conexión</dt><dd id="dvia">—</dd></dl></div></div><button class="btn coral" data-act="centra">Centrar</button>${botones(v.buttons)}`,
  result:v=>`${v.place?`<div class="medalla p${Math.min(+v.place,4)}"><b>${+v.place}</b><span>º</span></div>`:""}${texto(v)}${v.gains.length?`<ul class="premios">${v.gains.map((g,i)=>`<li style="--i:${i}">${esc(g)}</li>`).join("")}</ul>`:""}${botones(v.buttons)}`
};
let pintado="",herramientas="";
/* Se rehace solo lo que cambia de forma: un marcador que corre no le quita el mando al dedo. */
function pinta(){
  if(!view)return;const v=view,p=v.pad;
  const clase=JSON.stringify(v.screen==="pad"?[p.gesture,p.grip||""]:["watch","wait","test"].includes(v.screen)?[v.edit,v.cheer,v.buttons,v.edit&&mine]:[v,["lobby","menu"].includes(v.screen)&&[mine,library.length]])+v.screen+(v.screen==="lesson"?vivo():"");
  if(clase!==pintado){
    const y=pintado.endsWith("menu")&&v.screen==="menu"?vista.scrollTop:0;
    if(!clase.endsWith("lesson"+vivo())||!pintado.includes('"lesson"'))sueltaTodo();
    // Un botón que aparece justo bajo un dedo que ya bajaba no se pulsa.
    if(pintado)quieto=Date.now()+280;
    pintado=clase;vista.className=v.screen+(p?" g-"+p.gesture:"");vista.innerHTML=(PANTALLAS[v.screen]||PANTALLAS.wait)(v);vista.scrollTop=y;
  }
  cambia($("#tit"),v.title);cambia($("#tex"),v.text||"");
  if(p)ajustaMando(v);else if(v.screen==="lesson")rotula();
  const h=tools.map(b=>boton(Object.assign({},b,{style:b.style||"blanco"}))).join("");
  if(h!==herramientas){herramientas=h;$("#pie").innerHTML=h;$("#pie").hidden=!h}
  document.body.classList.toggle("jugando",["pad","lesson"].includes(v.screen));ofreceSensores();
}
const cambia=(e,t)=>{if(e&&e.textContent!==t)e.textContent=t};

/* ---------- Sensores ----------
   Del navegador salen la orientación (alpha, beta y gamma), el giro y la aceleración. Se manda ya
   cocinado: cuaternión, rad/s y m/s² en los ejes del W3C, pase lo que pase con la pantalla. El
   iPhone da la aceleración con el signo cambiado: se nota comparándola con la gravedad. */
const G=9.81,RAD=Math.PI/180;
let sensor="",orienta=null,previa=null,signo=IOS?-1:1,pesa=0,vuelca=null,cola=[],pulso=0,agitado=0,hz=0,ultimaMuestra=null,llego=0;
const vivo=()=>sensor==="si"&&performance.now()-llego<1500;
const qpor=(a,b)=>[a[3]*b[0]+a[0]*b[3]+a[1]*b[2]-a[2]*b[1],a[3]*b[1]-a[0]*b[2]+a[1]*b[3]+a[2]*b[0],a[3]*b[2]+a[0]*b[1]-a[1]*b[0]+a[2]*b[3],a[3]*b[3]-a[0]*b[0]-a[1]*b[1]-a[2]*b[2]];
const largo=v=>Math.hypot(...v);
/* Orden Z-X'-Y'' del W3C. */
function cuaternion(alpha,beta,gamma){
  const[cx,cy,cz]=[beta,gamma,alpha].map(v=>Math.cos(v*RAD/2)),[sx,sy,sz]=[beta,gamma,alpha].map(v=>Math.sin(v*RAD/2));
  return[sx*cy*cz-cx*sy*sz,cx*sy*cz+sx*cy*sz,cx*cy*sz+sx*sy*cz,cx*cy*cz-sx*sy*sz];
}
function gira(q,w,dt){const a=largo(w)*dt;if(a<1e-6)return q;const s=Math.sin(a/2)/largo(w);return qpor(q,[w[0]*s,w[1]*s,w[2]*s,Math.cos(a/2)])}
/* Dónde está el cielo, visto desde el móvil. */
const cielo=([x,y,z,w])=>[2*(x*z-w*y),2*(y*z+w*x),1-2*(x*x+y*y)];
/* Orientación a partir de la gravedad sola: sin norte, pero la inclinación vale. */
function tumba(g){const n=largo(g)||1,[x,y,z]=g.map(v=>v/n);if(z<-.9999)return[1,0,0,0];const w=Math.sqrt((1+z)/2);return[y/(2*w),-x/(2*w),0,w]}
/* Un reloj sin saltos: la hora del propio aviso si es de fiar. */
const hora=e=>{const n=performance.now(),t=e.timeStamp;return t>0&&Math.abs(n-t)<400?t:n};
function oyeOrientacion(e){
  if(e.alpha==null&&e.beta==null)return;
  orienta={t:hora(e),q:cuaternion(e.alpha||0,e.beta||0,e.gamma||0)};
  // Hay móviles con orientación y sin giróscopo: el giro se saca de ella.
  if(performance.now()-llego>300)apunta(orienta.t,null,null,null);
}
const terna=v=>v&&v.x!=null&&isFinite(v.x)?[v.x,v.y||0,v.z||0]:null;
function oyeMovimiento(e){
  const r=e.rotationRate,w=r&&r.alpha!=null?[r.alpha*RAD,(r.beta||0)*RAD,(r.gamma||0)*RAD]:null,a=terna(e.acceleration),g=terna(e.accelerationIncludingGravity);
  if(w||a||g)apunta(hora(e),w,a,g);
}
function apunta(t,w,a,g){
  const dt=previa?(t-previa.t)/1000:0;if(previa&&dt<=.002)return;
  let q;
  if(orienta&&t-orienta.t<500)q=w?gira(orienta.q,w,limita((t-orienta.t)/1000,0,.05)):orienta.q;
  else if(g){
    const v=g.map(x=>x*signo);vuelca=vuelca&&dt<.3?vuelca.map((x,i)=>x+(v[i]-x)*Math.min(1,dt*6)):v;
    q=tumba(vuelca);
  }else q=[0,0,0,1];
  const up=cielo(q);
  if(g&&orienta){
    // Lo que pesa en reposo ha de apuntar al cielo; si apunta al suelo, el signo va al revés.
    pesa+=(g[0]*up[0]+g[1]*up[1]+g[2]*up[2]-pesa)*.08;
    if(Math.abs(pesa)>4)signo=Math.sign(pesa);
  }
  if(!w){
    w=[0,0,0];
    if(previa&&dt>0&&dt<.3){const d=qpor([-previa.q[0],-previa.q[1],-previa.q[2],previa.q[3]],q),s=(d[3]<0?-2:2)/dt;w=[d[0]*s,d[1]*s,d[2]*s]}
  }
  const acel=a?a.map(x=>x*signo):g?g.map((x,i)=>x*signo-G*up[i]):[0,0,0];
  if(dt>0&&dt<.3)hz+=(1/dt-hz)*(hz?.05:1);
  previa={t,q};llego=performance.now();
  const ahora=largo(w);agitado=Math.max(ahora,agitado*Math.exp(-dt*3));
  if(sensor!=="si"){sensor="si";brindis("Sensores activados");ofreceSensores();pinta()}
  ultimaMuestra=[fija(t/1000,4),...q.map(x=>fija(x,5)),...w.map(x=>fija(x)),...acel.map(x=>fija(x,2))];
  if(grabando)grabando.samples.push(ultimaMuestra);
  // Fuera del mando basta un pulso, para que el PC sepa que este móvil se mueve.
  if(!flujo()&&t-pulso<400)return;
  pulso=t;cola.push(ultimaMuestra);if(cola.length>60)cola.shift();
  // De dos en dos a 60 Hz: la mitad de mensajes por 16 ms. La raqueta se ve en la tele: cada una, al momento.
  if(seSigue()||cola.length>1&&ultimaMuestra[0]-cola[0][0]>=.014||!flujo())vacia();
}
const flujo=()=>!!view&&["lesson","center","pad","test"].includes(view.screen);
const seSigue=()=>view.screen==="pad"&&view.pad&&view.pad.gesture==="racket"&&red.directo;
function vacia(){if(cola.length&&abierto()&&dentro&&red.muestras(cola.slice(-32)))cola=[]}
const pidePermiso=()=>[window.DeviceMotionEvent,window.DeviceOrientationEvent].filter(D=>D&&D.requestPermission);
function escucha(){
  // Repetirlo no los duplica, y Safari solo atiende a quien escucha después de dar permiso.
  removeEventListener("devicemotion",oyeMovimiento);removeEventListener("deviceorientation",oyeOrientacion);
  addEventListener("devicemotion",oyeMovimiento);addEventListener("deviceorientation",oyeOrientacion);
}
/* La pregunta de entrada: con sensores o con el dedo. Sale si este móvil puede darlos y aún no los da:
   el iPhone, que pide permiso, y la página sin cifrar, que puede pasar a la segura. En Android suelen
   llegar solos, y se les da un momento. Lo de tocar se recuerda; el botón de arriba sigue ahí. */
const DUDA=1500,GIRA=`<svg viewBox="0 0 90 90"><g fill="none" stroke="currentColor" stroke-width="6" stroke-linecap="round"><path d="M15 30a34 34 0 0 1 14-15"/><path d="M75 60a34 34 0 0 1-14 15"/></g><g transform="rotate(24 45 45)"><rect x="29" y="16" width="32" height="58" rx="8" fill="#fff" stroke="#242a45" stroke-width="4"/><rect x="35" y="24" width="20" height="38" rx="3" fill="#14b5ac"/></g></svg>`,TOCA=`<svg viewBox="0 0 90 90"><rect x="20" y="8" width="42" height="74" rx="10" fill="#fff" stroke="#242a45" stroke-width="4"/><rect x="27" y="17" width="28" height="51" rx="4" fill="#d9f4f1"/><circle cx="41" cy="38" r="11" fill="none" stroke="#e14d46" stroke-width="4"/><path d="M36 42a5.500 5.500 0 0 1 11 0v14l17 4a8 8 0 0 1 6 9l-2 13H47L33 66a5.500 5.500 0 0 1 3-9z" fill="#ffcf9f" stroke="#242a45" stroke-width="4" stroke-linejoin="round"/></svg>`;
let elegido=false,jugando=false;
const puede=()=>window.isSecureContext?pidePermiso().length>0&&(IOS||performance.now()>DUDA):seguro>0;
/* En la partida manda el mando: la pregunta se aparta sola y vuelve, si acaso, en los menús. La pausa
   también es un menú, pero sin «Volver». */
function enMenus(){
  if(!view)return false;
  const s=view.screen;
  if(s==="lobby"||s==="wait"&&view.edit||s==="menu"&&(!jugando||view.groups.some(g=>g.buttons.some(b=>b.id==="back"))))jugando=false;
  else jugando=true;
  return!jugando;
}
function ofreceSensores(){
  const falta=sensor!=="si",menus=enMenus(),e=$("#entrada"),sale=falta&&(dentro||e.className==="ver")&&menus&&!elegido&&guarda.get("dedo")!=="1"&&puede();
  $("#sens").hidden=!falta||!dentro;
  if(sale===(e.className==="ver"))return;
  if(sale){
    quieto=Date.now()+280;
    e.innerHTML=`<h1>¿Cómo quieres jugar?</h1><div class="modos"><button class="btn coral" data-act="sensores">${GIRA}<span>Activar sensores<small>Mueves el brazo y el móvil es la raqueta, la bola o la espada.</small></span></button><button class="btn blanco" data-act="dedo">${TOCA}<span>Jugar tocando<small>Juegas con el dedo en la pantalla, sin mover el brazo.</small></span></button></div><p class="nota">Si cambias de idea, tienes «Activar sensores» arriba.</p>`;
  }
  e.className=sale?"ver":"";
}
const abreHoja=h=>{const e=$("#hoja");e.innerHTML=`<div class="carta">${h}</div>`;e.className="ver"},cierraHoja=()=>{$("#hoja").className=""};
async function activaSensores(){
  elegido=true;guarda.set("dedo","");ofreceSensores();
  if(!window.isSecureContext){
    if(!seguro)return sinSensores("Hoy el PC no puede abrir la página segura que hace falta para usarlos.");
    return abreHoja(`<h1>Activar sensores</h1><p>El navegador solo los da en la página segura del juego. No sale de tu Wi-Fi.</p><ol class="pasos"><li>Toca <b>Continuar</b>.</li><li>Verás un aviso de certificado: es el de tu propio PC.</li><li>${IOS?"Toca <b>Mostrar detalles</b> y luego <b>visitar este sitio web</b>.":"Toca <b>Avanzado</b> y luego <b>Continuar</b> (o <b>Acceder al sitio</b>)."}</li></ol><p class="nota">El aviso puede volver a salir si el PC cambia de red.</p><button class="btn coral" data-act="salta">Continuar</button><button class="btn blanco" data-act="dedo">Jugar tocando</button>`);
  }
  // Los dos permisos se piden desde el mismo toque: Safari no deja pedir el segundo más tarde.
  const l=pidePermiso();
  if(l.length){
    const r=await Promise.all(l.map(D=>D.requestPermission().catch(()=>"error")));
    if(!r.includes("granted"))return sinSensores(r.includes("denied")?"Has dicho que no a los sensores. Para cambiarlo, cierra esta pestaña del todo y vuelve a escanear el código.":"El navegador no ha dejado pedir permiso. Prueba a tocar el botón otra vez.");
  }
  escucha();setTimeout(()=>{if(sensor!=="si")sinSensores("Este móvil no da datos de movimiento. Mira que el navegador tenga permiso para los sensores.")},1600);
}
function sinSensores(t){abreHoja(`<h1>Sin sensores</h1><p>${esc(t)}</p><p>No pasa nada: todos los deportes se juegan también con el dedo.</p><button class="btn coral" data-act="hoja">Entendido</button>`)}
let norte=0;
function centra(){
  if(ultimaMuestra){const[x,y,z,w]=ultimaMuestra.slice(1,5);norte=Math.atan2(-2*(x*y-z*w),1-2*(x*x+z*z))}
  vacia();send({t:"center"});vibra(20);brindis("Mando centrado");
}
/* Lo que se ve en la «Prueba de mando». */
function pintaPrueba(){
  if(!view||view.screen!=="test"||!$("#cubo"))return;
  const m=vivo()&&ultimaMuestra;
  if(m){
    // De la tierra (este, norte, arriba) a la pantalla (derecha, abajo, hacia mí), con el norte
    // puesto donde apuntaba el móvil al centrarlo.
    const[x,y,z,w]=qpor([0,0,-Math.sin(norte/2),Math.cos(norte/2)],m.slice(1,5));
    const c=[[1-2*(y*y+z*z),2*(x*y+z*w),2*(x*z-y*w)],[2*(x*y-z*w),1-2*(x*x+z*z),2*(y*z+x*w)],[2*(x*z+y*w),2*(y*z-x*w),1-2*(x*x+y*y)]];
    const v=c.map(([a,b,d],i)=>[a,-d,-b].map(n=>fija(i===1?-n:n,4)));
    $("#cubo").style.transform=`rotateX(-35deg) matrix3d(${v.map(l=>l.join()+",0").join()},0,0,0,1)`;
    $("#bw").style.width=limita(largo(m.slice(5,8))/14,0)*100+"%";$("#ba").style.width=limita(largo(m.slice(8,11))/25,0)*100+"%";
  }
  cambia($("#dhz"),m?Math.round(hz)+" por segundo":"sin sensores");
}
function pintaRed(){if(view&&view.screen==="test"){cambia($("#dms"),ida==null?$("#dms").textContent:Math.round(ida)+" ms");cambia($("#dvia"),(via==="ws"?"WebSocket":"POST + SSE")+(location.protocol==="https:"?" · HTTPS":" · HTTP"))}}

/* ---------- Grabadora de movimientos ----------
   Para quien desarrolla: se abre manteniendo pulsado 2 s el estado de la conexión. El archivo
   que descarga se deja en `tests/traces` y desde entonces es una prueba más. */
const GESTOS={bowl:"Bolos",racket:"Raqueta de tenis",paddle:"Pala de tenis de mesa",bow:"Arco",blade:"Espada",golf:"Palo de golf",disc:"Disco",hoop:"Tiro a canasta",bat:"Bate",pitch:"Lanzar la bola",punch:"Puñetazo",canoe:"Paladas",board:"Salto con la tabla",handlebar:"Manillar",pedal:"Pedales",fly_body:"Cuerpo que cae",fly_plane:"Avión"};
let grabando=null,grabado=null;
function grabadora(){
  if(sensor!=="si")return sinSensores("La grabadora de movimientos necesita los sensores activados.");
  abreHoja(`<h1>Grabar un movimiento</h1><div id="gficha"><label class="ancha">Gesto<select id="ggesto">${Object.entries(GESTOS).map(([k,n])=>`<option value="${k}" ${view&&(view.gesture||view.pad&&view.pad.gesture)===k?"selected":""}>${n}</option>`).join("")}</select></label><label>Veces<input id="gveces" type="number" min="1" max="50" value="1" inputmode="numeric"></label><label>Fuerza<select id="gfuerza"><option value="">Sin decir</option><option value="soft">Floja</option><option value="normal">Normal</option><option value="hard">Fuerte</option></select></label><label>Hacia<select id="glado"><option value="">Sin decir</option><option value="left">Izquierda</option><option value="straight">Recto</option><option value="right">Derecha</option><option value="up">Arriba</option><option value="down">Abajo</option></select></label><label class="ancha" id="gtenis" hidden>Golpe de tenis<select id="ggolpe"><option value="">Sin decir</option><option value="forehand">Derecha</option><option value="backhand">Revés</option><option value="overhead">Por arriba</option></select></label><label class="marca"><input id="gritmo" type="checkbox"> Con señal: tres toques y «¡Ya!»</label><label class="marca"><input id="gnada" type="checkbox"> No debe contar como gesto</label></div><p class="nota" id="gnota">Apunta a la tele y toca Empezar: hay tres segundos para prepararse.</p><button class="btn coral" data-act="graba" id="gboton">Empezar</button><button class="btn blanco" id="gagarra" hidden>Mantener agarrado</button><div class="fila" id="gfin" hidden><button class="btn verde" data-act="baja">Descargar</button><button class="btn blanco" data-act="comparte">Compartir</button></div><button class="btn gris" data-act="hoja">Cerrar</button>`);
  const g=$("#ggesto"),tenis=()=>{$("#gtenis").hidden=g.value!=="racket";$("#gnota").textContent=g.value==="racket"?"«Hacia» es adónde quieres mandar la bola, aunque el brazo cruce al otro lado. Apunta a la tele y toca Empezar.":"Apunta a la tele y toca Empezar: hay tres segundos para prepararse."};
  g.onchange=tenis;tenis();
}
const suceso=(que,si)=>{if(grabando)grabando.events.push([ultimaMuestra[0],que,si])};
function graba(){
  const b=$("#gboton");
  if(grabando&&grabando.samples.length&&grabando.listo){
    grabado=grabando;grabando=null;delete grabado.listo;const s=grabado.samples,d=s[s.length-1][0]-s[0][0];grabado.hz=fija((s.length-1)/(d||1),1);
    b.textContent="Grabar otra vez";$("#gagarra").hidden=true;$("#gficha").hidden=$("#gfin").hidden=false;$("#gnota").textContent=`${s.length} muestras en ${d.toFixed(1)} s, a ${Math.round(grabado.hz)} por segundo.`;return;
  }
  if(grabando)return;
  const m=grabando={formato:"michaels-plus/traza",version:2,gesture:$("#ggesto").value,times:limita(Math.round(+$("#gveces").value||1),1,50),none:$("#gnada").checked,synthetic:false,device:UA.slice(0,200),hz:0,power:$("#gfuerza").value||null,way:$("#glado").value||null,stroke:$("#ggesto").value==="racket"&&$("#ggolpe").value||null,events:[],samples:[]},ritmo=$("#gritmo").checked;
  $("#gficha").hidden=$("#gfin").hidden=true;$("#gagarra").hidden=false;let n=3;
  const paso=()=>{
    if(grabando!==m)return;
    if(n){b.textContent=`${n--}…`;vibra(20);return void setTimeout(paso,1000)}
    m.samples=m.samples.slice(-30);m.listo=true;suceso("center",1);b.textContent="Parar";vibra([40,60,40]);suena("turn");
    if(ritmo)setTimeout(()=>compas(m,m.times),1200);
  };paso();
}
/* Tres toques y, al cuarto, «¡Ya!»: con su hora en la traza se comprueba también el momento. */
function compas(m,quedan,n=3){
  if(grabando!==m||!quedan)return;
  const t=$("#gnota");
  if(n){t.textContent="•".repeat(4-n);vibra(20);suena("tick");return void setTimeout(compas,600,m,quedan,n-1)}
  suceso("cue",1);t.textContent="¡Ya!";vibra(60);suena("turn");setTimeout(compas,2600,m,quedan-1);
}
const archivo=()=>new File([JSON.stringify(grabado)+"\n"],`${grabado.gesture}-${grabado.none?"nada-":""}${Date.now().toString(36)}.json`,{type:"application/json"});
function baja(){const f=archivo(),a=document.createElement("a");a.href=URL.createObjectURL(f);a.download=f.name;a.click();setTimeout(()=>URL.revokeObjectURL(a.href),9e3)}
async function comparte(){
  const f=archivo();
  try{if(navigator.canShare&&navigator.canShare({files:[f]}))return await navigator.share({files:[f]})}catch(e){if(e.name==="AbortError")return}
  baja();
}

/* ---------- Toques ---------- */
const HACE={
  reconecta,recarga,centra,graba,baja,comparte,sensores:activaSensores,lib:biblioteca,nuevo:()=>editor(),cierra:cierraEditor,
  hoja(){grabando=null;cierraHoja()},
  dedo(){elegido=true;guarda.set("dedo","1");vibra(20);cierraHoja();ofreceSensores()},
  salta(){location.href=`https://${location.hostname}:${seguro}/${FORZADA?"?via="+FORZADA:""}#t=${token()}`},
  listo(){vibra(30);send({t:"ready",ready:!view.ready})},
  azar(){fields.forEach(f=>draft[f.key]=Math.floor(Math.random()*(f.names||f.colors).length));encaja();pintaEditor()},
  guarda(){draft.name=($("#nombre").value||"").trim()||"Jugador";mine=draft;send({t:"avatar",avatar:draft});vibra([30,40,30]);cierraEditor();cabecera();pinta()}
};
/* Repetir y Menú cortan la partida de todos, y están al lado de donde se desliza: piden dos toques. */
function dudoso(b){
  if(b.parentNode.id!=="pie"||!["again","menu"].includes(b.dataset.do)||b.dataset.seguro)return false;
  const t=b.textContent;b.dataset.seguro=1;b.textContent="¿Seguro?";b.classList.add("duda");
  setTimeout(()=>{delete b.dataset.seguro;b.textContent=t;b.classList.remove("duda")},2500);return true;
}
function toque(e){
  const b=e.target.closest("button");if(!b||b.disabled)return;const a=b.dataset;
  if(b.id==="pildora"){if(!mantuvo)reconecta();mantuvo=false}
  else if(a.do){if(Date.now()<quieto)return;vibra(15);if(dudoso(b))return;if(a.do==="avatar")biblioteca();else send({t:"action",id:a.do})}
  else if(a.emote){const f=b.parentNode;if(f.classList.contains("frio"))return;f.classList.add("frio");setTimeout(()=>f.classList.remove("frio"),2000);vibra(15);b.classList.remove("salta");void b.offsetWidth;b.classList.add("salta");send({t:"emote",id:+a.emote})}
  else if(a.tab){tab=a.tab;pintaEditor()}
  else if(a.sexo){draft[SEXO]=+a.sexo;encaja();vibra(15);pintaEditor()}
  else if(a.op){draft[tab]=+a.op;pintaEditor()}
  else if(a.id){send({t:"choose",id:a.id});vibra(20);cierraEditor()}
  else if(HACE[a.act]&&(Date.now()>=quieto||!b.closest("#vista,#entrada")))HACE[a.act]();
}
let aguanta=0,mantuvo=false;
function baja0(e){
  despiertaAudio();mantenDespierto();
  const b=e.target.closest("button");
  if(b&&b.id==="pildora"){mantuvo=false;aguanta=setTimeout(()=>{mantuvo=true;vibra(40);grabadora()},2000)}
  if(b&&b.id==="gagarra"){b.classList.add("on");suceso("grip",1);try{b.setPointerCapture(e.pointerId)}catch{}}
  if(b&&b.dataset.nav){e.preventDefault();vibra(12);send({t:"nav",dir:b.dataset.nav})}
  if(b&&b.dataset.tecla&&view.enabled&&!b.disabled){e.preventDefault();vibra(12);send({t:"key",id:+b.dataset.tecla})}
}
function sube0(){clearTimeout(aguanta);const g=$("#gagarra");if(g&&g.classList.contains("on")){g.classList.remove("on");suceso("grip",0)}}
function arranca(){
  setInterval(late,LATIDO);setInterval(vigila,VIGILA/4);setInterval(pintaRed,1000);
  document.addEventListener("visibilitychange",visible);["focus","pageshow","online"].forEach(n=>addEventListener(n,despierta));
  addEventListener("blur",()=>sueltaTodo());
  document.addEventListener("pointerdown",baja0);["pointerup","pointercancel"].forEach(n=>document.addEventListener(n,sube0));
  // Para el sonido y la pantalla encendida, el iPhone no da por bueno el toque hasta que se levanta.
  ["touchend","click"].forEach(n=>document.addEventListener(n,()=>{despiertaAudio();mantenDespierto();ancla()}));
  addEventListener("popstate",()=>{sueltaTodo();brindis("Toca atrás otra vez para salir")});
  // En el borde, Safari toma un arrastre por «volver a la página anterior».
  document.addEventListener("touchstart",e=>{const x=e.changedTouches[0].clientX;if(e.target.closest("[data-zona]")&&(x<30||x>innerWidth-30)&&e.cancelable)e.preventDefault()},{passive:false});
  document.addEventListener("click",toque);document.addEventListener("contextmenu",e=>e.preventDefault());
  // Ni lupa ni zum: aquí los dedos juegan. Safari no hace caso de `user-scalable`.
  ["gesturestart","dblclick"].forEach(n=>document.addEventListener(n,e=>e.preventDefault(),{passive:false}));
  document.addEventListener("touchmove",e=>{if(e.touches.length>1||e.target.closest("[data-zona]"))e.preventDefault()},{passive:false});
  preparaMandos();
  // Salvo el iPhone, casi todos dan los datos sin preguntar.
  if(window.isSecureContext&&!IOS)escucha();
  (function dibujaSiempre(){pintaPrueba();requestAnimationFrame(dibujaSiempre)})();
  conecta();
}
