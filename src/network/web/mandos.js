/* ---------- Mandos táctiles ----------
   Uno a medida para cada gesto. Todos hacen lo mismo que los sensores y siguen ahí aunque estén
   encendidos. Las distancias van en lados cortos de pantalla, con arriba positivo. */
const escena=(d,c="")=>`<svg class="escena ${c}" viewBox="0 0 300 300" preserveAspectRatio="xMidYMin slice" aria-hidden="true">${d}</svg>`;
const cosa=(d,c="")=>`<div class="cosa ${c}"><svg viewBox="0 0 100 100" aria-hidden="true">${d}</svg></div>`;
const RASTRO=`<svg class="rastro" aria-hidden="true"><path/></svg>`;
const nubes=`<g fill="#fff" opacity=".85"><path d="M30 62q4-16 20-13 8-15 24-7 18-4 18 12 12 2 9 12H26q-6-2 4-4z"/><path d="M206 40q3-12 15-10 7-11 19-4 14-2 14 9 9 2 7 9h-59q-3-2 4-4z"/></g>`;
const ESCENAS={
  bowl:escena(`<rect width="300" height="300" fill="#c9efec"/><path d="M0 0h300v40H0z" fill="#0f9d95"/><path d="M96 40h108l86 260H10z" fill="#f3cf98"/><path d="M96 40 10 300M204 40l86 260" stroke="#fff" stroke-width="7"/><path d="M117.500 40 66 300M139 40l-17 260M161 40l17 260M182.500 40 234 300" stroke="#dfb378" stroke-width="2"/><g fill="#fa6a63"><path d="m150 150 8 17h-16zM112 170l7 16h-15zM188 170l8 16h-15zM78 192l5 15H69zM222 192l9 15h-14z"/></g><g fill="#fff" stroke="#d5dbe8" stroke-width="1.500">${[[126,20],[142,20],[158,20],[174,20],[134,26],[150,26],[166,26],[142,32],[158,32],[150,38]].map(([x,y])=>`<path d="M${x} ${y+17}c-7 0-7-12-4-18 1-3 0-5 0-8a4 4 0 0 1 8 0c0 3-1 5 0 8 3 6 3 18-4 18z"/>`).join("")}</g><g stroke="#fa6a63" stroke-width="2.500">${[[126,20],[142,20],[158,20],[174,20],[134,26],[150,26],[166,26],[142,32],[158,32],[150,38]].map(([x,y])=>`<path d="M${x-2.500} ${y-1}h5"/>`).join("")}</g>`),
  racket:escena(`<rect width="300" height="300" fill="#8fd8f5"/><rect y="70" width="300" height="230" fill="#2f9e8f"/><path d="M70 84h160l64 216H6z" fill="#e8745a"/><path d="M70 84h160l64 216M70 84 6 300M150 84v216M40 186h220" fill="none" stroke="#fff" stroke-width="4"/><g><path d="M0 96h300v40H0z" fill="#fff" opacity=".35"/><path d="M0 96h300" stroke="#fff" stroke-width="7"/><path d="M0 106h300M0 116h300M0 126h300${[...Array(24)].map((_,i)=>`M${i*13} 98v38`).join("")}" stroke="#fff" stroke-width="1" opacity=".8"/></g>`),
  paddle:escena(`<rect width="300" height="300" fill="#d9f4f1"/><path d="M0 64q150-26 300 0v24H0z" fill="#b9e6e1"/><path d="M62 88h176l54 212H8z" fill="#1577c9"/><path d="M62 88h176l54 212M62 88 8 300M150 88v212" fill="none" stroke="#fff" stroke-width="5"/><path d="M28 176h244v28H28z" fill="#fff" opacity=".5"/><path d="M26 176h248" stroke="#fff" stroke-width="5"/>`),
  bow:escena(`<rect width="300" height="300" fill="#bfe8ff"/>${nubes}<path d="M0 128q70-34 150-12t150-8v192H0z" fill="#8fd48a"/><path d="M0 180q90-30 300-6v126H0z" fill="#6fc37a"/><g class="diana" transform="translate(150 98)"><path d="M-24 34-34 78M24 34l10 44" stroke="#a9713f" stroke-width="7" stroke-linecap="round"/><circle r="46" fill="#fff" stroke="#d5dbe8" stroke-width="2"/><circle r="37" fill="#2c84f2"/><circle r="28" fill="#fff"/><circle r="19" fill="#fa6a63"/><circle r="9" fill="#f6b21b"/></g>`),
  blade:escena(`<rect width="300" height="300" fill="#ece6ff"/><path d="M0 0h300v96H0z" fill="#dcd3ff"/><g fill="#cbbffb">${[20,85,150,215,280].map(x=>`<path d="M${x-22} 96V40a22 22 0 0 1 44 0v56z"/>`).join("")}</g><ellipse cx="150" cy="222" rx="176" ry="92" fill="#fff"/><ellipse cx="150" cy="222" rx="146" ry="74" fill="none" stroke="#14b5ac" stroke-width="6"/><ellipse cx="150" cy="222" rx="104" ry="52" fill="none" stroke="#fa6a63" stroke-width="3" stroke-dasharray="10 9"/>`),
  golf:escena(`<rect width="300" height="300" fill="#bfe8ff"/>${nubes}<path d="M0 104q80-34 160-8t140-10v214H0z" fill="#7ecb74"/><path d="M104 300q14-120 34-172 12-18 34 0 26 60 30 172z" fill="#a4e08f"/><ellipse cx="158" cy="118" rx="38" ry="11" fill="#c6f0b2"/><path d="M160 118V62" stroke="#fff" stroke-width="4" stroke-linecap="round"/><path d="m162 62 32 11-32 11z" fill="#fa6a63"/><ellipse cx="234" cy="164" rx="28" ry="9" fill="#f8e3ae"/>`),
  disc:escena(`<rect width="300" height="300" fill="#bfe8ff"/>${nubes}<path d="M0 116q100-26 300-4v188H0z" fill="#8fd48a"/><path d="M0 190q130-34 300-4v114H0z" fill="#74c67d"/><g fill="#4fae74"><circle cx="36" cy="112" r="30"/><circle cx="66" cy="126" r="22"/><circle cx="268" cy="116" r="32"/></g><g stroke="#5c6484" stroke-width="4" fill="none" transform="translate(-8 0)"><path d="M158 176V88"/><path d="M140 90h36M137 140h42" stroke="#f6b21b" stroke-width="7" stroke-linecap="round"/><path d="m143 92 8 44m22-44-8 44m-7-44v44" stroke-width="1.800"/></g>`),
  hoop:escena(`<rect width="300" height="300" fill="#ffe3cf"/><path d="M0 196h300v104H0z" fill="#e9a566"/><path d="M0 196h300M60 300l28-104M240 300l-28-104" stroke="#fff" stroke-width="4" fill="none"/><path d="M144 300h12V96h-12z" fill="#8b93b3" opacity=".6"/><rect x="82" y="22" width="136" height="88" rx="9" fill="#fff" stroke="#fa6a63" stroke-width="7"/><rect x="122" y="52" width="56" height="38" fill="none" stroke="#fa6a63" stroke-width="5"/><ellipse cx="150" cy="108" rx="33" ry="8" fill="none" stroke="#f1592a" stroke-width="7"/><path d="m120 112 10 38h40l10-38m-48 2 12 36m12-36-6 36m-18-36 24 36m2-36-24 36" fill="none" stroke="#fff" stroke-width="2.500"/>`),
  bat:escena(`<rect width="300" height="300" fill="#bfe8ff"/>${nubes}<path d="M0 92q150-34 300 0v208H0z" fill="#74c67d"/><path d="M150 120 18 300h264z" fill="#e7b277"/><path d="m150 152 84 148H66z" fill="#8fd48a"/><circle cx="150" cy="212" r="17" fill="#e7b277"/><path d="M150 120 18 300M150 120l132 180" stroke="#fff" stroke-width="4"/>`),
  pitch:escena(`<rect width="300" height="300" fill="#bfe8ff"/><path d="M0 84q150-24 300 0v216H0z" fill="#74c67d"/><path d="M96 84h108l70 216H26z" fill="#e7b277"/><path d="M126 118h48l-6 14-18 9-18-9z" fill="#fff"/><g transform="translate(150 74)"><path d="M-30 4c-6-22 6-34 14-28 2-14 14-14 17-3 6-9 17-6 16 5 10-3 15 7 12 18C24 22 12 32-4 30S-26 18-30 4z" fill="#a9582f"/><path d="M-12 6c8-10 20-10 26 0" fill="none" stroke="#7a3b1c" stroke-width="4" stroke-linecap="round"/></g><rect x="112" y="40" width="76" height="76" rx="6" fill="none" stroke="#fff" stroke-width="3" stroke-dasharray="8 7"/>`),
  punch:escena(`<rect width="300" height="300" fill="#ffdcd8"/><path d="M0 150h300v150H0z" fill="#fff4f1"/><g stroke-width="7" stroke-linecap="round"><path d="M0 60h300" stroke="#fa6a63"/><path d="M0 92h300" stroke="#fff"/><path d="M0 124h300" stroke="#14b5ac"/></g>`),
  agua:escena(`<rect width="300" height="300" fill="#c8f1ff"/><path d="M0 56h300v244H0z" fill="#49bfe0"/><path d="M0 40q60-22 120 0t180-4v24H0z" fill="#8fd48a"/><g fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" opacity=".6"><path d="M16 96q14-10 28 0t28 0M196 88q14-10 28 0t28 0M96 134q14-10 28 0t28 0M224 166q14-10 28 0t28 0M10 190q14-10 28 0t28 0M130 226q14-10 28 0t28 0M30 270q14-10 28 0t28 0M214 262q14-10 28 0t28 0"/></g>`),
  calle:escena(`<rect width="300" height="300" fill="#bfe8ff"/>${nubes}<path d="M0 100q90-30 300-4v204H0z" fill="#8fd48a"/><path d="M134 96h32l110 204H24z" fill="#8a91ab"/><path d="M150 100v18m0 16v26m0 22v36m0 26v56" stroke="#fff" stroke-width="7"/>`),
  cielo:escena(`<rect width="300" height="300" fill="#a9dcff"/>${nubes}<g fill="#fff" opacity=".6"><path d="M10 232q8-26 34-20 16-24 42-8 30-6 30 20 18 4 12 20H4q-10-4 6-12zM196 210q6-18 24-14 12-18 32-6 22-4 22 14 14 4 10 14h-94q-4-2 6-8z"/></g>`)
};
const COSAS={
  bowl:cosa(`<defs><radialGradient id="gb" cx=".35" cy=".28" r=".85"><stop offset="0" stop-color="#ff9d97"/><stop offset=".5" stop-color="#fa6a63"/><stop offset="1" stop-color="#b93a35"/></radialGradient></defs><circle cx="50" cy="50" r="48" fill="url(#gb)"/><g fill="#7c2320"><circle cx="42" cy="28" r="5.500"/><circle cx="58" cy="27" r="5.500"/><circle cx="51" cy="42" r="6.500"/></g><ellipse cx="30" cy="25" rx="11" ry="7" fill="#fff" opacity=".5" transform="rotate(-35 30 25)"/>`),
  disc:cosa(`<ellipse cx="50" cy="58" rx="48" ry="27" fill="#b88308"/><ellipse cx="50" cy="51" rx="48" ry="27" fill="#f6b21b"/><ellipse cx="50" cy="48" rx="33" ry="17" fill="#ffcb52"/><path d="M50 37v22m-14-11h28" stroke="#fff" stroke-width="7" stroke-linecap="round"/>`,"ancha"),
  hoop:cosa(`<circle cx="50" cy="50" r="48" fill="#f0762c"/><path d="M50 2v96M2 50h96M17 15c19 20 19 50 0 70M83 15c-19 20-19 50 0 70" fill="none" stroke="#7d3510" stroke-width="3.500"/><ellipse cx="32" cy="24" rx="12" ry="7" fill="#fff" opacity=".35" transform="rotate(-35 32 24)"/>`),
  pitch:cosa(`<circle cx="50" cy="50" r="48" fill="#fff"/><circle cx="50" cy="50" r="46.500" fill="none" stroke="#d5dbe8" stroke-width="3"/><path d="M22 14c18 22 18 50 0 72M78 14c-18 22-18 50 0 72" fill="none" stroke="#e14d46" stroke-width="4" stroke-dasharray="6 5"/>`),
  racket:cosa(`<path d="M46 62h8v34a4 4 0 0 1-8 0z" fill="#242a45"/><path d="M40 54l8 14h4l8-14" fill="none" stroke="#e14d46" stroke-width="5"/><ellipse cx="50" cy="31" rx="24" ry="29" fill="#fff" fill-opacity=".55" stroke="#e14d46" stroke-width="6"/><path d="M36 10v42M43 5v52M50 4v54M57 5v52M64 10v42M28 20h44M27 28h46M27 36h46M30 44h40" stroke="#fff" stroke-width="1.600"/>`,"larga"),
  paddle:cosa(`<path d="M44 60h12l2 32a4 4 0 0 1-4 5h-8a4 4 0 0 1-4-5z" fill="#c98b4e"/><path d="M50 3c22 0 34 14 34 31 0 16-13 28-24 32H40C29 62 16 50 16 34 16 17 28 3 50 3z" fill="#e14d46"/><path d="M40 66h20l-3 8H43z" fill="#a9713f"/><ellipse cx="38" cy="22" rx="11" ry="7" fill="#fff" opacity=".28" transform="rotate(-30 38 22)"/>`,"larga"),
  bat:cosa(`<path d="M44 97c-3-28-5-50-5-68 0-16 4-26 11-26s11 10 11 26c0 18-2 40-5 68z" fill="#d99b57"/><path d="M45 70h10l-1 26h-8z" fill="#242a45"/><path d="M45 8c-3 8-3 22-2 40" fill="none" stroke="#fff" stroke-width="3" stroke-linecap="round" opacity=".45"/><ellipse cx="50" cy="97" rx="9" ry="3" fill="#b87b3b"/>`,"larga"),
  blade:cosa(`<path d="M50 2l7 12v52H43V14z" fill="#e9edf8" stroke="#aab2cd" stroke-width="2"/><path d="M50 4v62" stroke="#c4cbe0" stroke-width="2"/><rect x="28" y="65" width="44" height="8" rx="4" fill="#f6b21b"/><rect x="45" y="72" width="10" height="20" rx="4" fill="#0e8f88"/><circle cx="50" cy="94" r="5" fill="#f6b21b"/>`,"larga")
};
const GUANTE=`<svg viewBox="0 0 100 100"><path d="M24 74c-14-12-18-34-8-48C26 10 58 6 74 18c10 8 12 22 8 34 8 2 10 14 2 18-6 3-12 2-16-1v9H26z" fill="#fa6a63"/><path d="M26 78h42v12a6 6 0 0 1-6 6H32a6 6 0 0 1-6-6z" fill="#fff"/><path d="M80 52c-10-4-24 0-30-8" fill="none" stroke="#b93a35" stroke-width="5" stroke-linecap="round"/><ellipse cx="36" cy="28" rx="13" ry="8" fill="#fff" opacity=".35" transform="rotate(-25 36 28)"/></svg>`;
const REMO=`<svg viewBox="0 0 100 100"><path d="M58 4 44 60" stroke="#b87b3b" stroke-width="8" stroke-linecap="round"/><path d="M36 58c10-6 20 0 18 12-1 12-8 26-18 26S24 82 27 71c1-6 4-10 9-13z" fill="#fa6a63"/><path d="M38 64c-6 6-8 16-6 24" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" opacity=".55"/></svg>`;
const PEDAL=`<svg viewBox="0 0 100 100"><circle cx="50" cy="50" r="34" fill="none" stroke="#5c6484" stroke-width="6" stroke-dasharray="7 5"/><path d="M50 50V18" stroke="#8b93b3" stroke-width="10" stroke-linecap="round"/><circle cx="50" cy="50" r="11" fill="#5c6484"/><rect x="26" y="6" width="48" height="18" rx="7" fill="#242a45"/><path d="M34 15h32" stroke="#14b5ac" stroke-width="5" stroke-linecap="round" stroke-dasharray="2 8"/></svg>`;
const MANILLAR=`<svg viewBox="0 0 200 110"><path d="M22 62C44 30 74 40 100 40s56-10 78 22" fill="none" stroke="#5c6484" stroke-width="13" stroke-linecap="round"/><path d="M14 74 30 50M186 74l-16-24" stroke="#242a45" stroke-width="21" stroke-linecap="round"/><path d="M70 26h60l12 40-22 26H80L58 66z" fill="#14b5ac"/><path d="M78 34h44l8 26H70z" fill="#fff"/><path d="M100 57V42" stroke="#fa6a63" stroke-width="5" stroke-linecap="round"/></svg>`;
const AVION=`<svg viewBox="0 0 100 100"><path d="M50 8c5 0 7 8 7 18l35 22v10L57 50l-2 26 13 10v6l-18-5-18 5v-6l13-10-2-26L8 58V48l35-22c0-10 2-18 7-18z" fill="#fff" stroke="#242a45" stroke-width="3" stroke-linejoin="round"/><path d="M50 14c3 2 3 8 3 13h-6c0-5 0-11 3-13z" fill="#2c84f2"/><path d="m57 50 35 8v-4L57 40zM43 50 8 58v-4l35-14z" fill="#fa6a63"/></svg>`;
const CUERPO=`<svg viewBox="0 0 100 100"><path d="M50 40 18 18M50 40l32-22M44 62 28 92M56 62l16 30" stroke="#fa6a63" stroke-width="13" stroke-linecap="round"/><rect x="36" y="32" width="28" height="36" rx="11" fill="#fa6a63"/><rect x="41" y="40" width="18" height="22" rx="6" fill="#14b5ac"/><circle cx="50" cy="20" r="14" fill="#ffd9b8"/><path d="M37 17a13.500 13.500 0 0 1 26 0z" fill="#242a45"/></svg>`;
const TABLA=`<svg viewBox="0 0 100 100"><path d="M12 62c-4-8 4-16 14-18l54-14c9-2 14 6 8 13-9 10-58 32-68 29-4-1-7-6-8-10z" fill="#fa6a63"/><path d="M24 58 80 36" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-dasharray="12 9"/></svg>`;
const ESCUDO=`<svg viewBox="0 0 24 24"><path d="M12 2.500 20 5.500V11c0 5.200-3.400 9-8 10.500C7.400 20 4 16.200 4 11V5.500z" fill="currentColor"/></svg>`;

const lanza=g=>()=>`<div class="zona" data-zona="lanza">${ESCENAS[g]}${RASTRO}<svg class="guia" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true"><path d="M50 82Q50 50 50 30"/></svg>${COSAS[g]}<b class="rotulo"></b></div>`;
const golpea=g=>()=>`<div class="zona" data-zona="golpe">${ESCENAS[g]}${RASTRO}${COSAS[g]}<b class="rotulo"></b></div>`;
const lado=(d,t,s)=>`<button class="lateral ${d?"der":"izq"}" data-zona="lado" data-lado="${d}">${s}<b>${t}</b></button>`;
const palanca=(s,c)=>`<div class="zona" data-zona="palanca">${ESCENAS[c]}<div class="palo"><i></i><div class="cosa">${s}</div></div></div>`;
const deslizador=`<div class="carril" data-zona="guia">${flecha("l")}<div class="surco"><i></i></div>${flecha("r")}</div>`;
const MANDOS={
  bowl:lanza("bowl"),disc:lanza("disc"),hoop:lanza("hoop"),pitch:lanza("pitch"),
  racket:golpea("racket"),paddle:golpea("paddle"),bat:golpea("bat"),blade:golpea("blade"),
  bow:()=>`<div class="zona" data-zona="arco">${ESCENAS.bow}<svg class="arco" aria-hidden="true"><path class="madera"/><path class="cuerda"/><path class="flecha"/></svg><div class="mira"></div><b class="rotulo"></b></div>`,
  golf:()=>`<div class="zona" data-zona="palo">${ESCENAS.golf}<div class="fuerza"><i></i><u></u><u></u><u></u></div><div class="tee"><svg viewBox="0 0 100 100" class="club"><path d="M50-52V80" stroke="#5c6484" stroke-width="5" stroke-linecap="round"/><path d="M50-60v26" stroke="#242a45" stroke-width="9" stroke-linecap="round"/><path d="M47 78c-14-2-28 4-28 13 0 5 8 6 16 6h16V78z" fill="#242a45"/></svg><svg viewBox="0 0 40 40" class="bola"><circle cx="20" cy="20" r="18" fill="#fff" stroke="#cdd4e6" stroke-width="2"/><g fill="#d9dfee"><circle cx="14" cy="14" r="2.200"/><circle cx="21" cy="12" r="2.200"/><circle cx="17" cy="21" r="2.200"/><circle cx="25" cy="19" r="2.200"/><circle cx="22" cy="27" r="2.200"/></g></svg></div><b class="rotulo"></b></div>`,
  punch:()=>`<div class="ring">${ESCENAS.punch}${lado(0,"Izquierda",GUANTE)}<div class="guardia" data-zona="guardia"><div class="cosa">${ESCUDO}</div><b>Mantén para cubrirte</b><small>${flecha("l")} desliza para esquivar ${flecha("r")}</small></div>${lado(1,"Derecha",GUANTE)}</div>`,
  canoe:()=>`<div class="duo">${ESCENAS.agua}${lado(0,"Izquierda",REMO)}${lado(1,"Derecha",REMO)}</div>`,
  pedal:()=>`<div class="duo alta">${ESCENAS.calle}${lado(0,"Izquierda",PEDAL)}${lado(1,"Derecha",PEDAL)}</div>${deslizador}`,
  board:()=>`<div class="duo alta una">${ESCENAS.agua}<button class="lateral salto" data-zona="salto">${TABLA}<b>Saltar</b></button></div>${deslizador}`,
  handlebar:()=>`<div class="zona" data-zona="volante">${ESCENAS.agua}<div class="cosa volante">${MANILLAR}</div><b class="rotulo"></b></div>`,
  fly_body:()=>palanca(CUERPO,"cielo"),
  fly_plane:()=>palanca(AVION,"cielo")
};
/* Qué hacer, con el móvil y con el dedo. */
const AYUDAS={
  bowl:["Mantén pulsado, balancea el brazo y suelta el botón.","Desliza la bola hacia arriba. Con curva, gira."],
  disc:["Mantén pulsado, gesto plano y suelta el botón.","Desliza hacia arriba. Con otro dedo lo inclinas."],
  hoop:["Mantén pulsado, tira hacia arriba y suelta el botón.","Desliza el balón hacia la canasta."],
  pitch:["Mantén pulsado, lanza por encima del hombro y suelta el botón.","Desliza la bola hacia el guante."],
  racket:["Golpea con el brazo cuando llegue la bola.","Desliza el dedo cuando llegue la bola."],
  paddle:["Golpes cortos, justo cuando suba la bola.","Toca o desliza hacia donde quieras mandarla."],
  bat:["Batea cuando la bola llegue al plato.","Desliza cuando la bola llegue al plato."],
  blade:["Mueve el móvil como la espada.","Desliza para cortar. Con dos dedos, bloqueas."],
  bow:["Apunta con el móvil, mantén para tensar y suelta.","Arrastra hacia abajo, apunta y levanta el dedo."],
  golf:["Móvil hacia el suelo: atrás y golpea.","Arrastra hacia abajo y suelta."],
  punch:["Puñetazo al frente. Inclínate para esquivar.","Un guante a cada lado."],
  canoe:["Rema a un lado y al otro.","Toca un lado y luego el otro."],
  board:["Inclina para cruzar y tirón arriba para saltar.","Desliza para cruzar."],
  handlebar:["Móvil apaisado, como un manillar.","Gira el manillar con el dedo."],
  pedal:["Balancea el móvil al ritmo e inclina para girar.","Alterna los pedales."],
  fly_body:["Móvil plano: tu cuerpo hace lo mismo.","Mueve la palanca para inclinarte."],
  fly_plane:["El móvil es el avión: inclínalo.","La palanca es el timón."]
};
const LANZA=["bowl","disc","hoop","pitch","bow"],PROPIO=[...LANZA,"punch"];
let mandoDe="",rotuloDe="";
function mando(p){
  mandoDe=p.gesture;rotuloDe=p.grip||AGARRE[p.gesture]||"";
  const boton=p.grip&&!PROPIO.includes(p.gesture)?`<button class="agarre" data-zona="agarre"><b>${esc(p.grip)}</b></button>`:"";
  return`<div class="mando m-${p.gesture} ${boton?"con-agarre":""} ${vivo()?"sensores":""}">${(MANDOS[p.gesture]||MANDOS.bowl)()}${boton}<button class="recentra" data-act="centra" aria-label="Centrar el mando" hidden><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="7" fill="none" stroke="currentColor" stroke-width="2.400"/><circle cx="12" cy="12" r="2.400" fill="currentColor"/><path d="M12 1v5M12 18v5M1 12h5M18 12h5" stroke="currentColor" stroke-width="2.400" stroke-linecap="round"/></svg>Centrar</button><div class="lema">Suelta el botón, <b>no el móvil</b></div></div>`;
}
const activo=()=>!!view&&(view.screen==="lesson"||view.screen==="pad"&&view.enabled);
function rotula(){
  const s=vivo(),r=$(".rotulo",vista);if(r)cambia(r,LANZA.includes(mandoDe)?rotuloDe:s?"Mueve el móvil o desliza":mandoDe==="golf"?"Arrastra hacia abajo":"Desliza aquí");
  const c=$(".recentra",vista);if(c)c.hidden=!s;
}
let teclado="",encendido=null;
function ajustaMando(v){
  const p=v.pad,k=JSON.stringify([p.keys||[],v.enabled]);
  if(k!==teclado||!$(".teclas",vista).firstChild){
    teclado=k;$(".teclas",vista).innerHTML=(p.keys||[]).map((t,i)=>`<button class="btn ${t.color||"blanco"} ${t.on?"sel":""}" style="--l:${letras(t.label)}" data-tecla="${i}" ${t.off||!v.enabled?"disabled":""} aria-pressed="${!!t.on}">${esc(t.label)}</button>`).join("");
  }
  const d=$(".deposito",vista);d.hidden=p.gauge==null;if(p.gauge!=null){d.firstChild.style.width=p.gauge+"%";d.classList.toggle("poco",p.gauge<25)}
  cambia($("#ayuda"),p.hint||(AYUDAS[p.gesture]||[])[vivo()?0:1]||"");
  $(".mando",vista).classList.toggle("espera",!v.enabled);rotula();
  // Quien ya tenía el dedo puesto antes de «¡Ya!» no tiene que levantarlo.
  if(v.enabled&&encendido===false)vuelveAgarrar();
  encendido=v.enabled;
}

/* ---------- Dedos ---------- */
const dedos=new Map(),lado0=()=>Math.min(innerWidth,innerHeight);
let agarrado=false;
/* Soltar se manda siempre, esté como esté la pantalla: nadie se queda con la bola pegada. */
function agarra(si,dedo){
  if(si===agarrado)return;agarrado=si;
  const m=$(".mando",vista);if(m)m.classList.toggle("agarrado",si);
  if(grabando)suceso("grip",+si);
  if(!si||activo())send({t:"grip",on:si,touch:!!dedo});
}
function vuelveAgarrar(){
  if(!activo())return;
  if(agarrado)send({t:"grip",on:true,touch:!vivo()});
  dedos.forEach(d=>d.palo&&send(d.palo));
}
const mueve=d=>{const u=lado0();return{x:(d.x-d.x0)/u,y:(d.y0-d.y)/u}};
/* El móvil se está moviendo de verdad: el dedo solo se ha escurrido por la pantalla. */
const conBrazo=()=>vivo()&&agitado>2.500;
/* Vector, velocidad al final y curva (positiva hacia la derecha) de un trazo. */
function trazo(p,desde){
  const u=lado0(),l=p.slice(desde),a=l[0],z=l[l.length-1],m=l[l.length>>1];
  let v=0;
  for(let i=l.length-1,j=i;i>0;i--){while(j>0&&l[i].t-l[j].t<45)j--;v=Math.max(v,Math.hypot(l[i].x-l[j].x,l[i].y-l[j].y)/Math.max(25,l[i].t-l[j].t));if(z.t-l[i].t>220)break}
  const a1=Math.atan2(m.x-a.x,a.y-m.y),a2=Math.atan2(z.x-m.x,m.y-z.y),c=Math.atan2(Math.sin(a2-a1),Math.cos(a2-a1));
  return{t:"swipe",x:fija((z.x-a.x)/u),y:fija((a.y-z.y)/u),v:fija(v*1000/u),c:l.length>4&&Math.abs(c)<2.200?fija(limita(c/.9)):0};
}
/* Un lanzamiento cuenta desde lo más abajo que ha estado el dedo: antes solo cogía impulso. */
function impulso(p){let k=0;p.forEach((q,i)=>{if(q.y>=p[k].y-2&&p[p.length-1].t-q.t>40)k=i});return Math.min(k,p.length-2)}
function dibujaRastro(d){
  const r=$(".rastro path",d.z);if(!r)return;const b=d.z.getBoundingClientRect(),l=d.p.filter(q=>d.t-q.t<260);
  r.setAttribute("d",l.length>1?"M"+l.map(q=>`${(q.x-b.left).toFixed(1)} ${(q.y-b.top).toFixed(1)}`).join("L"):"");
}
const borraRastro=z=>setTimeout(()=>{const r=$(".rastro path",z);if(r&&![...dedos.values()].some(d=>d.z===z))r.setAttribute("d","")},180);
function lleva(d,x,y,giro=0){const c=$(".cosa",d.z);if(c)c.style.transform=`translate(${x}px,${y}px) rotate(${giro}deg)`}
/* Al soltar, la cosa sale volando y vuelve a su sitio con un muelle. */
function vuela(d,o){
  const c=$(".cosa",d.z);if(!c)return;
  if(o){c.style.transition="transform .34s cubic-bezier(.3,.6,.6,1),opacity .34s";c.style.transform=`translate(${o.x*lado0()*2.200}px,${-o.y*lado0()*2.200}px) scale(.35)`;c.style.opacity=0;setTimeout(()=>{c.style.transition="none";c.style.transform="scale(.2)";void c.offsetWidth;c.style.transition=c.style.opacity="";c.style.transform=""},360)}
  else c.style.transform="";
}
function palo(d,x,y){const o={t:"stick",x:fija(limita(x)),y:fija(limita(y))};d.palo=o;if(activo())manda(d,o)}
/* Lo que cambia sin parar va como mucho 40 veces por segundo; lo último sale siempre. */
function manda(d,o){
  const n=performance.now();d.cola=o;
  if(n-(d.salio||0)>=25){d.salio=n;d.cola=null;send(o)}else if(!d.reloj)d.reloj=setTimeout(()=>{d.reloj=0;if(d.cola)manda(d,d.cola)},26);
}
const calla=d=>{clearTimeout(d.reloj);d.reloj=0;d.cola=null};
/* Inclinación entre dos dedos, de -1 a 1: la línea que los une, con 40 grados a tope. */
const ANCLA=40;
function ladea(d){
  const a=d.ayuda?d.par:d,[i,r]=d.x<d.par.x?[d,d.par]:[d.par,d];
  a.ladeo=limita(Math.atan2(r.y-i.y,Math.max(1,r.x-i.x))/RAD/ANCLA);
  const m=mueve(a),u=lado0();lleva(a,m.x*u,-m.y*u,a.ladeo*ANCLA);
}
const TIPOS={
  lanza:{
    // Un segundo dedo en el disco no lanza: lo inclina, y se curva hacia el lado que baja.
    abajo(d){
      const otro=mandoDe==="disc"&&[...dedos.values()].find(x=>x!==d&&x.tipo==="lanza"&&!x.par);
      if(otro){d.par=otro;otro.par=d;d.ayuda=true;ladea(d);return vibra(18)}
      agarra(true,false);vibra(18);
    },
    mueve(d){if(d.par)ladea(d);if(d.ayuda)return;const m=mueve(d),u=lado0();lleva(d,m.x*u,-m.y*u,(d.ladeo||0)*ANCLA);dibujaRastro(d)},
    arriba(d,roto){
      const par=d.par;if(par)par.par=d.par=null;
      if(d.ayuda)return;
      // Lo lanza el primer dedo; el otro ya no pinta nada.
      if(par)par.ayuda=true;
      const k=impulso(d.p),o=d.p.length>1&&trazo(d.p,Math.max(0,k)),dedo=!roto&&o&&Math.hypot(o.x,o.y)>.07&&!conBrazo();
      agarra(false,dedo);
      if(dedo&&d.ladeo!=null)o.c=fija(d.ladeo);
      if(dedo&&activo())send(o);
      if(dedo&&o.y>.05||conBrazo()){vuela(d,dedo?o:{x:0,y:.5});vibra([25,30,45])}else vuela(d);
      borraRastro(d.z);
    }
  },
  golpe:{
    abajo(d){
      d.desde=0;const otro=[...dedos.values()].find(x=>x!==d&&x.tipo==="golpe");
      if(mandoDe==="blade"&&otro){d.par=otro;otro.par=d;agarra(true,true);vibra(18)}
    },
    mueve(d){
      const b=d.z.getBoundingClientRect(),m=mueve(d),u=lado0();
      if(d.par){
        // La guardia sigue la línea de los dos dedos.
        const dx=d.x-d.par.x,dy=d.par.y-d.y,n=Math.hypot(dx,dy)||1,s=dy<0?-1:1;manda(d,{t:"drag",x:fija(dx/n*s*.6),y:fija(dy/n*s*.6)});
        return lleva(d,0,0,Math.atan2(dx*s,dy*s)/RAD);
      }
      lleva(d,limita(m.x*u,-b.width*.26,b.width*.26),limita(-m.y*u,-b.height*.3,b.height*.08),limita(m.x*130,-55,55));dibujaRastro(d);
      const o=trazo(d.p,d.desde);
      d.pico=Math.max(d.pico||0,o.v);
      // El golpe sale en cuanto el dedo frena, sin esperar a que se levante.
      if(Math.hypot(o.x,o.y)>.2&&d.pico>.9&&veloz(d)<d.pico*.45)golpeDe(d,o);
    },
    arriba(d,roto){
      if(d.par){d.par.par=null;d.par.desde=d.par.p.length-1;d.par=null;agarra(false,true)}
      else if(!roto&&!conBrazo()){
        const o=d.p.length>1&&trazo(d.p,Math.min(d.desde,d.p.length-2));
        if(o&&Math.hypot(o.x,o.y)>(d.dado?.25:.05))golpeDe(d,o);
        else if(!d.dado){const b=d.z.getBoundingClientRect(),x=(d.x-b.left)/b.width*2-1;golpeDe(d,{t:"swipe",x:fija(x*.35),y:.3,v:2.200,c:0})}
      }
      vuela(d);borraRastro(d.z);
    }
  },
  arco:{
    abajo(d){d.dedo=!vivo();agarra(true,d.dedo);vibra(18);tensa(d)},
    mueve(d){const m=mueve(d);if(!d.dedo&&Math.hypot(m.x,m.y)>.12)d.dedo=true;tensa(d);if(d.dedo&&activo())manda(d,{t:"drag",x:fija(m.x),y:fija(m.y)});d.palo=d.dedo?{t:"drag",x:fija(m.x),y:fija(m.y)}:null},
    arriba(d,roto){
      const m=mueve(d);agarra(false,d.dedo);
      // Si el sistema corta el gesto, un trazo de nada: la flecha se queda en el arco.
      if(d.dedo&&activo()){if(roto)send({t:"drag",x:0,y:0});send({t:"swipe",x:roto?0:fija(m.x),y:roto?0:fija(m.y),v:0,c:0})}
      vibra([15,20,40]);tensa(null,d.z);
    }
  },
  palo:{
    // Con la barra entera se llega a tope, quepa lo que quepa en esta pantalla.
    abajo(d){d.k=.7/Math.min(.7,d.z.clientHeight*.62/lado0());vibra(12)},
    mueve(d){const m=mueve(d),f=limita(-m.y*d.k/.7,0);carga(d.z,f);d.palo={t:"drag",x:fija(m.x),y:fija(Math.min(0,m.y*d.k))};if(activo())manda(d,d.palo)},
    arriba(d,roto){
      const m=mueve(d),o={t:"swipe",x:fija(m.x),y:fija(m.y*d.k),v:1,c:0};
      if(!roto&&m.y<-.05&&!conBrazo()&&activo()){send(o);vibra([20,30,50]);const z=d.z;z.classList.add("golpea");setTimeout(()=>z.classList.remove("golpea"),600)}else send({t:"drag",x:0,y:0});
      carga(d.z,0);
    }
  },
  lado:{abajo(d){if(!activo())return;d.z.classList.remove("da");void d.z.offsetWidth;d.z.classList.add("da");vibra(mandoDe==="punch"?28:14);send({t:"stroke",right:d.z.dataset.lado==="1"})},mueve(){},arriba(){}},
  salto:{abajo(d){if(!activo())return;d.z.classList.remove("da");void d.z.offsetWidth;d.z.classList.add("da");vibra(28);send({t:"hop"})},mueve(){},arriba(){}},
  agarre:{abajo(){agarra(true,!vivo());vibra(18)},mueve(){},arriba(){agarra(false,!vivo())}},
  guardia:{
    abajo(){agarra(true,!vivo());vibra(18)},
    mueve(d){const m=mueve(d);if(!d.va&&Math.abs(m.x)>.06){d.va=true;agarra(false,!vivo())}if(d.va){palo(d,m.x/.22,0);lleva(d,limita(m.x*lado0(),-60,60),0,limita(m.x*90,-25,25))}},
    arriba(d){agarra(false,!vivo());if(d.va)send({t:"stick",x:0,y:0});vuela(d)}
  },
  palanca:{
    abajo(d){this.mueve(d)},
    mueve(d){const[r,x,y]=centro(d,".palo"),n=Math.hypot(x,y)/r,k=n>1?1/n:1;palo(d,x*k/r,-y*k/r);inclinaPalo(d.z,x*k/r,y*k/r)},
    arriba(d){send({t:"stick",x:0,y:0});inclinaPalo(d.z,0,0)}
  },
  volante:{
    abajo(d){const[,x,y]=centro(d,".volante");d.a=Math.atan2(y,x);d.g=0},
    mueve(d){const[,x,y]=centro(d,".volante"),a=Math.atan2(y,x),s=a-d.a;d.a=a;d.g=limita(d.g+Math.atan2(Math.sin(s),Math.cos(s)),-1.500,1.500);palo(d,d.g/1.050,0);lleva(d,0,0,limita(d.g/RAD,-62,62))},
    arriba(d){send({t:"stick",x:0,y:0});vuela(d)}
  },
  guia:{
    abajo(d){this.mueve(d)},
    mueve(d){const b=$(".surco",d.z).getBoundingClientRect(),x=limita((d.x-b.left-b.width/2)/(b.width/2-26));palo(d,x,0);$("i",d.z).style.transform=`translateX(${x*(b.width/2-26)}px)`},
    arriba(d){send({t:"stick",x:0,y:0});$("i",d.z).style.transform=""}
  }
};
const centro=(d,s)=>{const b=$(s,d.z).getBoundingClientRect(),r=Math.min(b.width,b.height)/2;return[r*.72,d.x-b.left-b.width/2,d.y-b.top-b.height/2]};
const veloz=d=>{const z=d.p[d.p.length-1],a=d.p.find(q=>z.t-q.t<50)||z;return a===z?0:Math.hypot(z.x-a.x,z.y-a.y)/(z.t-a.t)*1000/lado0()};
function golpeDe(d,o){
  d.desde=d.p.length-1;d.pico=0;d.dado=true;if(!activo()||conBrazo())return;
  send(o);vibra(28);d.z.classList.remove("da");void d.z.offsetWidth;d.z.classList.add("da");
}
function inclinaPalo(z,x,y){
  const p=$(".palo",z);if(!p)return;const r=p.clientWidth*.3;
  $(".cosa",z).style.transform=`translate(${x*r}px,${y*r}px) rotate(${x*28}deg)`;
}
function carga(z,f){z.style.setProperty("--f",f);const r=$(".rotulo",z);if(r)cambia(r,f>0?Math.round(f*100)+" %":vivo()?"Mueve el móvil o arrastra":"Arrastra hacia abajo")}
/* Arco, cuerda y flecha: la cuerda sigue al dedo y la flecha sale hacia el otro lado. */
function tensa(d,z){
  z=z||d.z;const s=$(".arco",z),w=z.clientWidth,h=z.clientHeight;if(!s||!w)return;
  const cx=w/2,cy=h*.6,r=Math.min(w,h)*.34,ty=h*.27,R=Math.min(w*.2,h*.2);
  // La diana, siempre entera por encima del arco, sea la pantalla alta o apaisada.
  $(".diana",z).setAttribute("transform",`translate(150 ${ty/Math.max(w,h)*300}) scale(${R/46/Math.max(w,h)*300})`);let px=cx,py=cy,f=0;
  if(d){
    const m=mueve(d),u=lado0(),n=Math.hypot(m.x,m.y);f=d.dedo?limita(n/.42,0):limita((performance.now()-d.t0)/900,0);
    const k=Math.min(1,.42/(n||1))*u*Math.min(1,h*.27/(u*.42));px=cx+(d.dedo?m.x*k:0);py=cy+(d.dedo?-m.y*k:f*h*.2);
  }
  const a=Math.atan2(cx-px,py-cy||1),gx=Math.sin(a),gy=-Math.cos(a),nx=-gy,ny=gx,q=(t,e)=>[cx+nx*t+gx*e,cy+ny*t+gy*e].map(v=>v.toFixed(1)).join(" ");
  $(".madera",s).setAttribute("d",`M${q(-r,-r*.16-f*r*.12)}Q${q(-r*.66,r*.3)} ${q(0,r*.26)}Q${q(r*.66,r*.3)} ${q(r,-r*.16-f*r*.12)}`);
  $(".cuerda",s).setAttribute("d",`M${q(-r,-r*.16-f*r*.12)}L${px.toFixed(1)} ${py.toFixed(1)}L${q(r,-r*.16-f*r*.12)}`);
  const L=Math.max(r*.8,Math.hypot(px-cx,py-cy)+r*.4),ex=px+gx*L,ey=py+gy*L,p=(t,e)=>`${(ex+nx*t+gx*e).toFixed(1)} ${(ey+ny*t+gy*e).toFixed(1)}`;
  $(".flecha",s).setAttribute("d",`M${px.toFixed(1)} ${py.toFixed(1)}L${p(0,0)}M${p(-8,-11)}L${p(0,3)}L${p(8,-11)}`);
  z.style.setProperty("--f",f);
  const o=$(".mira",z),t=d&&d.dedo&&f>.25;o.classList.toggle("ver",!!t);
  if(t){const m=mueve(d);o.style.transform=`translate(${limita(-m.x/.34)*w*.36}px,${ty-limita((-m.y-.42)/.34)*h*.2}px)`}
}
/* Sin dedo, el dibujo copia lo que hace el móvil. */
function reflejo(){
  if(!vivo()||!activo()||dedos.size||!ultimaMuestra)return;const z=$(".zona",vista);if(!z)return;const up=cielo(ultimaMuestra.slice(1,5));
  if(z.dataset.zona==="palanca"&&up[2]>.35)inclinaPalo(z,limita(-up[0]*1.700),limita(up[1]*1.700));
  else if(z.dataset.zona==="volante"){const a=Math.atan2(up[0],up[1]),g=Math.hypot(up[0],up[1])>.35&&Math.abs(up[0])>.5?-(a-Math.sign(a)*Math.PI/2)/RAD:-up[0]*50;$(".cosa",z).style.transform=`rotate(${limita(g,-62,62)}deg)`}
}
function empieza(e){
  const z=e.target.closest("[data-zona]");if(!z||!view||e.button>0)return;
  e.preventDefault();const tipo=z.dataset.zona,ya=[...dedos.values()].filter(d=>d.z===z).length;
  // Solo los golpes y el disco usan más de un dedo.
  if((tipo!=="golpe"&&ya>=(mandoDe==="disc"?2:1))||dedos.has(e.pointerId))return;
  // Con la captura, el dedo es suyo aunque se salga del dibujo o de la pantalla.
  try{z.setPointerCapture(e.pointerId)}catch{}
  const d={z,tipo,x0:e.clientX,y0:e.clientY,x:e.clientX,y:e.clientY,t0:performance.now(),t:performance.now(),p:[{x:e.clientX,y:e.clientY,t:performance.now()}]};
  dedos.set(e.pointerId,d);z.classList.add("on");TIPOS[tipo].abajo(d);
}
function sigue(e){
  const d=dedos.get(e.pointerId);if(!d)return;
  d.x=e.clientX;d.y=e.clientY;d.t=performance.now();d.p.push({x:d.x,y:d.y,t:d.t});if(d.p.length>240){d.p.shift();if(d.desde)d.desde--}
  TIPOS[d.tipo].mueve(d);
}
function acaba(id,roto){
  const d=dedos.get(id);if(!d)return;
  dedos.delete(id);calla(d);d.palo=null;if(![...dedos.values()].some(o=>o.z===d.z))d.z.classList.remove("on");TIPOS[d.tipo].arriba(d,roto);
}
function sueltaTodo(){[...dedos.keys()].forEach(id=>acaba(id,true));agarra(false,false)}
function preparaMandos(){
  document.addEventListener("pointerdown",empieza,{passive:false});
  document.addEventListener("pointermove",sigue);
  document.addEventListener("pointerup",e=>acaba(e.pointerId,false));
  ["pointercancel","lostpointercapture"].forEach(n=>document.addEventListener(n,e=>acaba(e.pointerId,true)));
  // El PC olvida el dedo si calla medio segundo: quieto también se manda.
  setInterval(()=>dedos.forEach(d=>{if(d.palo&&activo()&&performance.now()-(d.salio||0)>180){d.salio=performance.now();send(d.palo)}}),100);
  setInterval(()=>{const m=$(".mando",vista);if(m){m.classList.toggle("sensores",vivo());rotulaSuave()}},400);
  addEventListener("resize",()=>{const z=$(".m-bow .zona",vista);if(z)tensa(null,z)});
  (function copia(){reflejo();const z=$(".m-bow .zona",vista);if(z){const d=[...dedos.values()].find(x=>x.z===z);if(d||!$(".cuerda",z).getAttribute("d"))tensa(d,z)}requestAnimationFrame(copia)})();
}
/* Los sensores se encienden y se apagan solos: los textos les siguen. */
let antes=null;
function rotulaSuave(){const s=vivo();if(s!==antes){antes=s;if(view&&(view.screen==="pad"||view.screen==="lesson")&&!dedos.size)pinta();rotula()}}
