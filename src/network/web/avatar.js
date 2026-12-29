/* ---------- Editor ----------
   Los rasgos los dicta el PC. El sexo va siempre a la vista, y a un Chico no se le ofrecen las
   prendas que son solo de Chica. */
const SEXO="body",vale=(f,i)=>f.key!=="cut"||draft[SEXO]===1||i<look.boy_cuts;
function encaja(){fields.forEach(f=>{if(!vale(f,draft[f.key]))draft[f.key]=0})}
function cierraEditor(){modo=null;ed.className="";ed.innerHTML=""}
function biblioteca(){
  const y=modo==="lib"?ed.querySelector(".ops").scrollTop:0;modo="lib";ed.className="ver lib";
  ed.innerHTML=`<h1>Elige avatar</h1><div class="ops">${library.map(a=>`<button data-id="${esc(a.id)}" class="${mine&&a.id===mine.id?"sel":""}">${dibuja(a,"cara")}${esc(a.name)}</button>`).join("")}</div>
  <div class="fila"><button class="btn gris" data-act="cierra">Volver</button><button class="btn morado" data-act="nuevo">Crear el mío</button></div>`;ed.querySelector(".ops").scrollTop=y;
}
function editor(){
  draft=Object.assign({},mine);modo="edit";ed.className="ver";if(!fields.some(f=>f.key===tab))tab=(fields.find(f=>f.key!==SEXO)||{}).key;
  ed.innerHTML=`<div class="sexo"></div><div class="previa"></div><input id="nombre" maxlength="12" autocomplete="off" autocapitalize="words" spellcheck="false" aria-label="Nombre" placeholder="Tu nombre"><div class="tabs"></div><div class="ops"></div>
  <div class="fila"><button class="btn gris" data-act="cierra">Volver</button><button class="btn oro" data-act="azar">Al azar</button><button class="btn verde" data-act="guarda">Guardar</button></div>`;
  $("#nombre").value=draft.name;pintaEditor();
}
const SIGNOS=["M5 14.500a4.800 4.800 0 1 0 9.600 0 4.800 4.800 0 1 0-9.600 0M13.400 11l6-6M14.500 4.500h5v5","M7.200 8.500a4.800 4.800 0 1 0 9.600 0 4.800 4.800 0 1 0-9.600 0M12 13.500V21.500M8.500 17.500h7"];
function pintaEditor(){
  ed.querySelector(".previa").innerHTML=dibuja(draft,"todo");
  const s=fields.find(f=>f.key===SEXO&&f.names),c=ed.querySelector(".sexo");c.hidden=!s;
  if(s)c.innerHTML=`Sexo<div role="group" aria-label="Sexo">${s.names.map((n,i)=>`<button data-sexo="${i}" class="n${i} ${draft[SEXO]===i?"sel vidrio":""}" aria-pressed="${draft[SEXO]===i}"><svg viewBox="0 0 24 24"><path d="${SIGNOS[i]||SIGNOS[0]}"/></svg>${esc(n)}</button>`).join("")}</div>`;
  const tabs=ed.querySelector(".tabs"),x=tabs.scrollLeft;
  tabs.innerHTML=fields.filter(f=>f.key!==SEXO&&(f.names||f.colors)).map(f=>`<button data-tab="${f.key}" class="${f.key===tab?"sel":""}">${esc(f.label)}</button>`).join("");tabs.scrollLeft=x;
  const f=fields.find(f=>f.key===tab),ops=ed.querySelector(".ops");if(!f)return;
  // La altura se enseña de cuerpo entero, y la prenda, de hombros para abajo.
  const parte={height:"todo",cut:"ropa"}[tab]||"cara",y=ops.dataset.tab===tab?ops.scrollTop:0;ops.dataset.tab=tab;ops.classList.toggle("tono",!!f.colors);
  ops.innerHTML=(f.colors||f.names).map((o,i)=>vale(f,i)?`<button data-op="${i}" class="${draft[tab]===i?"sel":""}" ${f.colors?`aria-label="${esc(f.label)} ${i+1}"`:""}>${f.colors?`<i style="background:${esc(o)}"></i>`:dibuja(Object.assign({},draft,tab==="hair"?{hat:0}:parte==="ropa"?{height:2}:{},{[tab]:i}),parte)+esc(o)}</button>`:"").join("");ops.scrollTop=y;
}

/* ---------- Dibujo 2D del avatar ----------
   Mismas medidas que el modelo 3D de la tele (100 = 1 unidad, pies en y=0) y mismos trazos
   de cara. Paletas, prendas e iris llegan del PC: aquí no hay ninguna lista de avatares. */
const color=(k,i)=>{const f=fields.find(f=>f.key===k);return f?f.colors[i]||f.colors[0]:"#cccccc"};
const mezcla=(a,b,t)=>"#"+[1,3,5].map(i=>Math.round(parseInt(a.substr(i,2),16)*(1-t)+parseInt(b.substr(i,2),16)*t).toString(16).padStart(2,"0")).join("");
const oscuro=(h,t)=>mezcla(h,"#000000",t),claro=(h,t)=>mezcla(h,"#ffffff",t);
function dibuja(a,parte){
  const s=color("skin",a.skin),h=color("hair_color",a.hair_color),tapado=!look.outfits[a.outfit],o=tapado?"#262732":color("outfit",a.outfit),r=look.outfits[a.outfit]||{top:"tee",bottom:"long",girl:"long",accent:"#262732",pants:"#3c4358",shoes:"#ffffff",bow:"#ff4f6d",frame:"#33384d"};
  const I="#2b1d20",hd=oscuro(h,.14),hc=claro(h,.12),ceja=oscuro(h,.32),labio=mezcla(s,"#9b2438",a.body===1?.76:.62),vello=mezcla(oscuro(h,.2),s,.12),nar=mezcla(s,"#c8553d",.22),sombra=mezcla(s,"#a8452f",.3);
  const n=x=>+x.toFixed(2),E=(x,y,rx,ry,f,e="")=>`<ellipse cx="${n(x)}" cy="${n(y)}" rx="${rx}" ry="${ry}" fill="${f}" ${e}/>`,
   P=(d,f,e="")=>`<path d="${d}" fill="${f}" ${e}/>`,L=(d,w,c=I,e="")=>`<path d="${d}" fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round" ${e}/>`;
  const dos=f=>f(-1)+f(1),tapa=a.hat>0&&a.hat<4||a.hat===8,id="c"+(dibuja.n=(dibuja.n||0)+1);
  const craneo="M-20.500 -1C-20.500-14-11.500-24 0-24S20.500-14 20.500-1C20.500 12 11 23.300 0 23.300S-20.500 12-20.500-1z";
  let atras="",pelo="",g="";
  /* Pelo */
  const gorro=(y=-13,l=-1)=>P(`M-22 ${l}C-24.500-17-13-26.500 0-26.500S24.500-17 22 ${l}C20-5 19-8 16.500-10 11 ${y} 5 ${y-1} 0 ${y-1}S-11 ${y}-16.500-10C-19-8-20-5-22 ${l}z`,h);
  const mechon=(d,c=h,w=4.6)=>L(d,w,c);
  switch(a.hair){
    case 1:pelo=gorro(-12.5)+(a.hat===2?"":mechon("M9-22Q-4-20-13-12",hd,5)+mechon("M12-21Q3-19-5-12.500",h,5)+mechon("M15-19Q9-17 4-13",hc,4.500)+mechon("M18-15Q15-14 12-12.500",hd,4))+(tapa?"":mechon("M-8-24Q-3-29 3-27",h,4.500)+mechon("M1-26Q7-29 12-24",hc,4));break;
    case 2:pelo=gorro(-14,3)+(a.hat===2?"":mechon("M12-22Q-8-22-19-5",h,6)+mechon("M13-21Q-3-19-12-8",hd,6)+mechon("M14-20Q3-17-4-10",hc,5.500)+mechon("M16-18Q10-15 6-11.500",h,5)+mechon("M18-15Q15-12 13-10",hd,4.500))+dos(d=>mechon(`M${d*20.5}-9Q${d*22.5}-2 ${d*21} 6`,hd,3.600));break;
    case 3:pelo=gorro()+(tapa?"":P("M-21-8-27-17-19.500-17.500-23-27-14-23.500-13-33-5.500-26-1-36 4-26.500 12-34 13-24 22.500-28 19.500-17.500 27-18 21-8Q0-22-21-8z",h)+P("M-10-22-9-29-3-24z M4-24 9-30 10-22z M-17-15-20-21-13-19z M14-19 19-23 18-15z",hc)+P("M-14-14-13-19-8-15z M-2-15 1-20 5-15z M9-15 14-18 14-13z",h));break;
    case 4:pelo=gorro(-13)+[[-22,2],[-24,-5],[-23,-12],[-19,-18],[-13,-23],[-6,-26.500],[2,-27.500],[10,-25.500],[16,-21],[21,-15],[24,-8],[23.500,-1],[22,4],[-15,-14],[-9,-16.500],[-2,-17.500],[5,-17],[11,-15.500],[16,-11.500],[-8,-22],[1,-22.500],[9,-20.500]].filter(p=>!(tapa&&p[1]<-9)).map((p,i)=>E(p[0],p[1],4.600,4.600,[h,hd,hc][i%3])+L(`M${p[0]-2} ${p[1]}a2 2 0 1 1 2 2`,1,[hd,oscuro(h,.3),h][i%3])).join("");break;
    case 5:atras=P("M-23-6C-26-20-13-27 0-27S26-20 23-6L25 22C26 34 20 37 15 35L-15 35C-20 37-26 34-25 22z",h)+L("M-20 0Q-24 18-20 33M20 0Q24 18 20 33",1.500,hd)+L("M-15 24V34M15 24V34",1.200,hc);pelo=P("M0-23C-9-21-17-13-19.500 6L-23.500 4C-26-18-13-27 0-27S26-18 23.500 4L19.500 6C17-13 9-21 0-23z",h)+L("M0-26V-22",1,hd)+L("M-3-24Q-16-20-21-4M3-24Q16-20 21-4",1.300,hc);break;
    case 6:atras=dos(d=>P(`M${d*22}-6C${d*31}-11 ${d*37} 2 ${d*34} 14 ${d*32.500} 21 ${d*28} 24 ${d*26} 22 ${d*29} 12 ${d*24} 4 ${d*22}-1z`,h)+L(`M${d*25}-4Q${d*32} 2 ${d*29} 18`,1.400,hd))+dos(d=>E(d*23,-4,3.400,3.900,o));pelo=P("M0-20C-9-18.500-16-12-20.500-2L-22.500-3C-24-18-13-26.500 0-26.500S24-18 22.500-3L20.500-2C16-12 9-18.500 0-20z",h)+L("M0-26V-20",1,hd)+L("M-4-23Q-14-18-20-8M4-23Q14-18 20-8",1.300,hc);break;
    case 7:atras=tapa?"":E(0,-35,8.600,8.200,h)+L("M-5-38Q0-43 5-38M-6-34Q0-29 6-34",1.500,hd)+E(0,-28,5.500,2.400,o);pelo=gorro(-12)+L("M-15-11Q-9-20-2-25M15-11Q9-20 2-25M-7-13Q-4-20-1-25M7-13Q4-20 1-25",1.300,hd);break;
    case 8:pelo=P("M-20.500-6C-20-17-11-24.300 0-24.300S20-17 20.500-6C16-13 9-15.500 0-15.500S-16-13-20.500-6z",hd,'opacity=".75"')+(tapa?"":P("M-5-15C-7-24-7-33-3-41L0-36 3-41C7-33 7-24 5-15Q0-18-5-15z",h)+L("M-2-19V-33M2-19V-33",1.200,hc));break;
    case 9:pelo=P("M-20.500-3C-21.500-14-17-21-10-22.500H10C17-21 21.500-14 20.500-3L18.500-9Q17-14 13-15H-13Q-17-14-18.500-9z",hd)+(tapa?"":P("M-15.500-14C-21-24-14-37 1-38 14-39 22-30 17.500-20 16-15.500 13-14.500 10-15Q0-18-15.500-14z",h)+L("M-12-17Q-13-30 2-34M-5-17.500Q-5-28 9-32M3-17.500Q4-26 14-27.500",1.300,hc)+L("M-15-16Q-18-27-8-33",1.200,hd));break;
    case 10:atras=P("M-23-6C-26-21-13-27.500 0-27.500S26-21 23-6L25.500 12C26 22 20 25 15 23H-15C-20 25-26 22-25.500 12z",h)+L("M-21 0Q-24 12-20 21M21 0Q24 12 20 21",1.400,hd);pelo=P("M-23.500 6C-26-19-13-27.500 0-27.500S26-19 23.500 6L20 7C20-2 18.500-8 14-13.500 4-10-8-9-16.500-9.500-19-6-20 0-20 7z",h)+L("M13-21Q2-14-15-12M15-18Q8-14-2-12.500",1.300,hc);break;
    case 11:atras=(tapa?"":P("M4-26C16-36 29-24 27-6 26 8 21 18 15 24 17 10 17-6 10-17z",h)+L("M10-25Q24-20 21 6M9-22Q19-12 18 8",1.300,hc)+E(7,-25,4.400,3.400,o));pelo=gorro(-12)+L("M-15-11Q-9-20 3-25M15-11Q13-20 6-25M-7-13Q-3-20 4-25M7-13Q7-20 5-25",1.300,hd);break;
    case 12:atras=[...Array(18)].map((_,i)=>{const t=(i/17*1.34-.17)*Math.PI;return E(-Math.cos(t)*25,-9-Math.sin(t)*23,8.200,8.200,[h,hd,hc][i%3])}).filter((_,i)=>!tapa||i<4||i>13).join("");pelo=gorro(-13,2)+[[-20,-9],[-15,-15],[-8,-18],[0,-19],[8,-18],[15,-15],[20,-9],[-11,-23],[0,-26],[11,-23]].filter(p=>!(tapa&&p[1]<-14)).map((p,i)=>E(p[0],p[1],5.800,5.800,[hd,h,hc][i%3])).join("");break;
    case 13:atras=P("M-23-6C-27-21-13-28 0-28S27-21 23-6C29 2 22 8 27 16 30 24 26 32 18 35 14 31 15 28 13 24H-13C-15 28-14 31-18 35-26 32-30 24-27 16-22 8-29 2-23-6z",h)+L("M-23 2Q-19 9-23 16T-20 31M23 2Q19 9 23 16T20 31",1.500,hd)+L("M-19 4Q-15 12-18 20M19 4Q15 12 18 20",1.200,hc);pelo=P("M4-24C-8-22-17-14-19.500 6L-23.500 5C-27-18-13-28 0-28S27-18 23.500 5L19.500 6C19-6 13-18 4-24z",h)+L("M1-25Q-17-20-21.500-2M6-24Q18-18 21.500-2",1.300,hc);break;
    case 14:atras=P("M-20-8Q-23 8-17 18H17Q23 8 20-8z",hd)+P("M17-6Q28-2 27 8L20 4z",oscuro(o,.12));pelo=P("M-19-8Q-9-17 4-13 13-16 19-8 10-10 0-10-10-9-19-8z",h)+P("M-22.500-7C-24-20-13-27.500 0-27.500S24-20 22.500-7Q12-16.500 0-16.500T-22.500-7z",o)+[[-14,-17],[-7,-22],[0,-19.500],[7,-23],[14,-17.500],[-17,-11.500],[17,-12]].map(p=>E(p[0],p[1],1.150,1.150,"#fff",'opacity=".9"')).join("");break;
    case 15:pelo=P("M-20.500 2C-22-6-20-12-16-14H16C20-12 22-6 20.500 2Q19-7 14-10 5-8-14-10-19-7-20.500 2z",h)+P("M-21.500-13C-21-24-12-31 0-31S21-24 21.500-13z",o)+L("M-10-15Q-10-25-3-30M10-15Q10-25 3-30M0-15V-30",1,oscuro(o,.16))+L("M-20-13H20",7.500,oscuro(o,.12))+(tapa?"":E(0,-33,5.500,5.300,"#fdf6e8"));break;
    case 16:pelo=P("M-20.600-4C-20-17-11-24.300 0-24.300S20-17 20.600-4C19-10 15-15 9-15.500H-9C-15-15-19-10-20.600-4z",mezcla(hd,s,.3));break;
  }
  /* Cara: mismas coordenadas que `face.rs`, por 100 */
  g+=dos(d=>E(d*20.700,1.200,2.600,5,s)+E(d*21.100,1,1.400,3,mezcla(s,"#c8553d",.25)))+P(craneo,s)+E(0,20,9,4,"#a8452f",'opacity=".10"');
  g+=dos(d=>E(d*12.500,5.400,4.600,3.800,"#ff5a5a",'opacity=".20"'));
  g+=dos(d=>{
    const x=d*8.300,y=-.4;
    if(a.eyes===3)return L(`M${n(x-4.200)} ${y+1.200}Q${n(x)} ${y-4.600} ${n(x+4.200)} ${y+1.200}`,1.300);
    const[rx,ry,m]=[[4.100,4.700,3.100],[3.400,5.300,2.900],[4.700,5.700,3.700],0,[4.200,4.400,2.600],[4.500,5.600,3.600]][a.eyes]||[4.100,4.700,3.100],iris=color("eye_color",a.eye_color),ix=x-d*.5,iy=y+.3,q=id+(d>0?"r":"l");
    let e=E(x,y,rx+.4,ry+.4,sombra)+E(x,y,rx,ry,"#fffdf8")+`<clipPath id="${q}">${E(x,y,rx,ry,"#000")}</clipPath><g clip-path="url(#${q})">${E(ix,iy,m,m,oscuro(iris,.45))+E(ix,iy,m*.88,m*.88,iris)+E(ix,iy,m*.7,m*.7,claro(iris,.16))+E(ix,iy+m*.36,m*.46,m*.46,claro(iris,.4))+E(ix,iy,m*.52,m*.52,"#140c12")}<rect x="${n(x-rx)}" y="${n(y-ry)}" width="${2*rx}" height="${n(ry*.38)}" fill="#5a3a52" opacity=".22"/>${a.eyes===4?`<rect x="${n(x-rx-1)}" y="${n(y-ry-1)}" width="${2*rx+2}" height="${n(ry+.6)}" fill="${mezcla(s,"#c8553d",.12)}"/>`:""}</g>`;
    if(a.eyes===4)e+=L(`M${n(x-rx*1.080)} ${y-.6}h${n(rx*2.160)}`,1.200);
    else{e+=L(`M${n(x-rx*.95)} ${n(y-ry*.31)}A${rx} ${ry} 0 0 1 ${n(x+rx*.95)} ${n(y-ry*.31)}`,1.100)+L(`M${n(x+d*rx*.93)} ${n(y-ry*.42)}l${d*1.300}-.9`,.8);
      if(a.body===1)e+=L(`M${n(x+d*rx*.98)} ${n(y-ry*.34)}l${d*2}-1M${n(x+d*rx*.82)} ${n(y-ry*.66)}l${d*1.800}-1.700M${n(x+d*rx*.52)} ${n(y-ry*.92)}l${d*1.200}-2`,.85);else if(a.eyes===5)e+=L(`M${n(x+d*rx*.75)} ${n(y-ry*.72)}l${d*1.100}-1.400M${n(x+d*rx*.45)} ${n(y-ry*.93)}l${d*1.100}-1.400`,.7)}
    return e+E(ix+1,iy-1.300,m*.3,m*.3,"#fff")+E(ix-.9,iy+1.200,m*.15,m*.15,"#fff",'opacity=".85"')});
  /* Vello facial, pecas, colorete o lunar */
  if(a.detail===1||a.detail===7)g+=dos(d=>[[6.2,4,.42],[8,5.3,.5],[9.8,3.8,.44],[11.2,5.5,.4],[9,7,.36],[6.6,6.3,.34]].map(q=>E(d*q[0],q[1],q[2],q[2],mezcla(s,"#8a3f22",.5),'opacity=".8"')).join(""));
  if(a.detail===2||a.detail===7)g+=dos(d=>E(d*11.8,5.5,4.4,3.2,"#ff4f74",'opacity=".25"')+E(d*11.8,5.5,2.600,1.900,"#ff4f74",'opacity=".25"'));
  if(a.detail===4)g+=P("M-20.300-1C-20 13-11 23.500 0 23.500S20 13 20.300-1C17.500 5 14 8.500 9.500 9.500L8 6.600Q0 5.400-8 6.600L-9.500 9.500C-14 8.500-17.500 5-20.300-1z",vello,'opacity=".93"')+E(0,a.mouth===1?12:10.500,7,a.mouth===1?4.200:2.600,s);
  if(a.detail===5)g+=E(0,17.400,3.600,3.700,vello);
  if(a.detail===6)g+=E(8.800,7.800,.65,.65,"#3a2018");
  g+=dos(d=>{const[i,u,c,w]=[[7.900,7.400,1.300,1.200],[8,8,.2,1.400],[6.800,9.300,.7,1.600],[9.500,7,.6,1.300],[8.200,7.600,1.100,2.200]][a.brows]||[8,7.400,1.300,1.200];return L(`M${d*4.500} ${-i}Q${d*8.400} ${n(-(i+u)/2-c*2)} ${d*12.300} ${-u}`,a.body===1?w*.8:w,ceja)});
  g+=[E(0,4.300,1.900,1.600,nar),E(0,4.500,3.100,2.600,nar),L("M0 0V4",2,nar)+E(0,4.500,2,1.900,nar),E(0,4.800,3.800,1.700,nar)][a.nose]||"";
  g+=E(-.5,3.600,.7,.5,"#fff",'opacity=".35"');
  const cuenco=(ry,f)=>P(`M-6 9.200Q0 8.200 6 9.200Q6 ${n(9+ry)} 0 ${n(9+ry)}T-6 9.200z`,f,`stroke="${I}" stroke-width=".9" stroke-linejoin="round"`);
  g+=[L("M-5.700 9.400Q0 14.200 5.700 9.400",1.200,labio),cuenco(6,"#7a1f2e")+E(0,13.300,3.200,1.500,"#f2747f")+P("M-5.300 9.300Q0 8.500 5.300 9.300L4.900 10.500H-4.900z","#fffdf6"),L("M-1.500 11.300Q3.500 12.500 6.400 9.200",1.200,labio)+L("M6.500 7.400Q8 8.400 7.300 9.700",.7,labio),L("M-3.600 10Q0 11.500 3.600 10",1.100,labio),E(0,11.200,2.400,3.100,labio)+E(0,11.300,1.800,2.500,"#5c1523")+E(0,12.600,1.200,.9,"#f2747f"),cuenco(4.200,"#fffdf6")+L("M-5.300 10.200Q0 11.800 5.300 10.200",.35,"#c9c1c4")][a.mouth]||"";
  if(a.detail===3)g+=dos(d=>P(`M0 6.400Q${d*4} 6 ${d*8.600} 7Q${d*5.500} 10.200 0 8.400z`,oscuro(h,.12)));
  g+=pelo;
  /* Complementos */
  switch(a.hat){
    case 1:g+=`<g transform="translate(2-13) rotate(6)">${P("M-17 0-18.500-28Q0-32 18.500-28L17 0z","#2b2a3a")+P("M-16.500-2-16.800-8Q0-10 16.800-8L16.500-2Q0-4-16.500-2z",o)+E(0,0,27.500,4.200,"#2b2a3a")+E(0,-.8,26,3,"#3b3a4e")}</g>`;break;
    case 2:g+=P("M-23.500-8C-24-21-13-28 0-28S24-21 23.500-8Q0-14-23.500-8z",o)+L("M0-27.500V-12",.6,oscuro(o,.2))+L("M-13-24Q-9-17-10-11M13-24Q9-17 10-11",.6,oscuro(o,.2))+P("M-17-10Q0-15 17-10 19-5.500 13-5.500 0-9-13-5.500-19-5.500-17-10z",oscuro(o,.12))+E(0,-28,1.900,1.300,"#fff");break;
    case 3:g+=P("M-16-15-19-29-11-22-8-33-2.500-23 0-34 2.500-23 8-33 11-22 19-29 16-15Q0-11.500-16-15z","#ffc93a")+L("M-16-16Q0-12.500 16-16",1.400,"#e09a10")+[[-19,-29.500],[-8,-33.500],[0,-34.500],[8,-33.500],[19,-29.500]].map(p=>E(p[0],p[1],1.700,1.700,"#ff5f7e")).join("")+[-9,0,9].map(x=>E(x,-17.500,1.200,1.200,"#49b8ff")).join("");break;
    case 4:g+=dos(d=>E(d*7.900,.2,6.100,6.300,"#dff3ff",`fill-opacity=".28" stroke="${r.frame}" stroke-width="1.200"`)+L(`M${d*14}-1.200L${d*20.500}-1.600`,1,r.frame))+L("M-2-1.200Q0-2.300 2-1.200",1,r.frame);break;
    case 5:g+=`<g transform="translate(8-24) rotate(17)">${dos(d=>E(d*6.500,-.8,7,5.500,r.bow,`transform="rotate(${-d*20} ${d*6.500} 0)"`)+L(`M${d*3}-.5L${d*8}-2`,.8,oscuro(r.bow,.2)))+E(0,0,3,3.200,oscuro(r.bow,.12))}</g>`;break;
    case 6:g+=L("M-23.800-1C-25-39 25-39 23.800-1",3.200,"#3a3f58")+dos(d=>E(d*22.800,.6,4,8,"#3a3f58")+E(d*24.800,.6,2.600,5.600,o));break;
    case 7:g+=dos(d=>E(d*7.900,.4,6.500,5.500,"#1c2136",`stroke="${r.frame}" stroke-width="1.300"`)+L(`M${d*5}-2.200Q${d*7}-3.600 ${d*9.500}-3.300`,1,"#ffffff66")+L(`M${d*14.300}-1.200L${d*20.500}-1.600`,1.200,r.frame))+L("M-2-1Q0-2.200 2-1",1.300,r.frame);break;
    case 8:g+=P("M-17-13C-17-27-10-31 0-31S17-27 17-13z","#e8c57a")+P("M-17.600-13-17.300-18.500Q0-21.500 17.300-18.500L17.600-13z",o)+E(0,-12,34,5,"#e8c57a")+E(0,-13,31,3.200,"#d9b265");break;
    case 9:g+=L("M-22-3C-22.500-28 22.500-28 22-3",3.600,o)+L("M-18-13Q-10-23 0-23",1,"#ffffff66");break;
  }
  // Ropa que el PC no cuenta (los tapados de Emparejados): hombros negros bajo la cara.
  if(parte==="cara"&&tapado)return`<svg viewBox="-39 -47 78 86">${atras+P("M-8 18H8V27Q27 28 33 40H-33Q-27 28-8 27z",oscuro(s,.1))+P("M-9 27Q0 32 9 27 28 28 34 41H-34Q-28 28-9 27z",o)+g}</svg>`;
  if(parte==="cara")return`<svg viewBox="-34 -45 68 74">${atras+g}</svg>`;
  /* Cuerpo: Chico, hombros anchos y torso recto; Chica, hombros finos y cintura entallada. */
  const ella=a.body===1,prenda=queLleva(a,r),larga=r.top==="hoodie"||r.top==="jacket",borde=oscuro(o,.14),hx=ella?16.6:19.4,mx=ella?20.4:23;
  const torso=ella?"M-15.800-76.500C-15.600-82-12.200-87-12.100-93S-15.800-104-16.400-109.500-13.500-119-7-121.500H7C13.500-119 17-115 16.400-109.500S12.200-99 12.100-93 15.600-82 15.800-76.500Q0-73.500-15.800-76.500z"
   :"M-17.200-76.500C-17-82-16.800-86-17.200-92S-20.200-103-20.600-109.500-16-119.800-7.600-121.500H7.600C16-119.800 21.200-116 20.600-109.500S17.600-98 17.200-92 17-82 17.200-76.500Q0-73.500-17.200-76.500z";
  const zapato=d=>P(`M${n(d*9.200-6)} 0V-5Q${n(d*9.200-5)}-10.500 ${n(d*9.200)}-10.500T${n(d*9.200+6)}-5V0Q${n(d*9.200)} 1.500 ${n(d*9.200-6)} 0z`,r.shoes,`stroke="${oscuro(r.shoes,.14)}" stroke-width=".7"`)+L(`M${n(d*9.200-5.600)}-1h11.200`,1.500,"#ffffffcc");
  const pierna=d=>{const x=d*9.200,g=ella?.92:1;return(prenda==="long"?L(`M${n(x*.95)}-74V-14`,15*g,r.pants)+L(`M${n(x)}-12h.01`,13.600*g,claro(r.pants,.12)):
    L(`M${n(x*.95)}-70V-14`,10.500*g,s)+L(`M${n(x)}-19V-13`,9.600,"#f6f4ef")+(prenda==="shorts"?P(`M${n(x*.95-8.500)}-76h17l${n(d*.5-.7)} 28.500q-8 2.200-16 0z`,r.pants)+L(`M${n(x-6.800)}-49.500q7 1.800 14 0`,1.500,claro(r.pants,.2)):""))+zapato(d)};
  const brazo=d=>{const x=d*(hx-.7),co=[d*(mx-1),-91.500],ma=[d*(mx+.6),-68],g=ella?.88:1;return larga?L(`M${x}-112.500L${co}L${n(ma[0]-d*.3)} -74`,11.600*g,o)+L(`M${n(ma[0]-d*.4)}-72.500h.01`,9*g,borde)+E(ma[0],ma[1]+2,4,5.600,s):
    L(`M${x}-111L${co}L${ma}`,8.800*g,s)+E(ma[0],ma[1]+2,4*g,5.600,s)+L(`M${x}-112.500L${n(d*(mx-2))}-101`,13.400*g,o)+L(`M${n(d*(mx-1.600)-6*g)} ${n(-97.500+d*1)}L${n(d*(mx-1.600)+6*g)} ${n(-97.500-d*1)}`,1.500,r.top==="tee"?borde:r.accent)};
  let ropa=P(torso,o);
  const cp=id+"t",corte=x=>`<clipPath id="${cp}"><path d="${torso}"/></clipPath><g clip-path="url(#${cp})">${x}</g>`;
  if(r.top==="band")ropa+=corte(`<rect x="-24" y="-106.500" width="48" height="8" fill="${r.accent}"/>`);
  if(r.top==="stripes")ropa+=corte([0,1,2,3,4,5].map(i=>`<rect x="-24" y="${n(-79.500-i*6.450)}" width="48" height="2.900" fill="${r.accent}"/>`).join(""));
  if(r.top==="jacket")ropa+=corte(P("M-3-76-7.500-122H7.500L3-76z",r.accent)+L("M-7-121-3-76M7-121 3-76",2.400,borde));
  if(r.top==="hoodie")ropa+=(ella?P("M-7.600-90H7.600L9-81H-9z",oscuro(o,.1)):P("M-9.200-90H9.200L10-81H-10z",oscuro(o,.1)))+L("M-3-117V-107M3-117V-107",1.100,r.accent);
  if(r.top==="tee")ropa+=`<rect x="5" y="-106.500" width="6.500" height="6.500" rx="1.500" fill="${r.accent}"/>`;
  const cuello=r.top==="hoodie"?L("M-9.500-120Q0-114.500 9.500-120",6,borde):L("M-7.600-121Q0-116.500 7.600-121",2.400,r.top==="tee"?borde:r.accent);
  // El vestido es del color de la ropa y baja desde la cintura; la falda, del de los pantalones.
  const vuelo=(c,y,w,b)=>P(`M-12.500-91H12.500L${w} ${y}Q0 ${y+6}-${w} ${y}z`,c)+L(`M-6-86-${n(w*.5)} ${y+2}M0-86V${y+3}M6-86 ${n(w*.5)} ${y+2}`,.9,oscuro(c,.13))+L(`M${n(-w+.6)} ${y-.6}Q0 ${n(y+5.400)} ${n(w-.6)} ${y-.6}`,2,b);
  const falda=prenda==="skirt"?P("M-15.500-80H15.500L25-55Q0-49.500-25-55z",r.pants)+L("M-9-78-14-54M0-78V-53M9-78 14-54",.9,oscuro(r.pants,.16))+L("M-24.500-55.500Q0-50.500 24.500-55.500",1.800,claro(r.pants,.25)):prenda==="dress"?"":P("M-16-79H16L17.500-69Q0-64-17.500-69z",r.pants);
  const vestido=prenda==="dress"?vuelo(o,-47,27.500,r.accent)+L("M-12.200-91.500Q0-89 12.200-91.500",3.4,r.accent):"";
  const k=.84+.08*a.height;
  return`<svg viewBox="${parte==="ropa"?"-46 -128 92 134":"-54 -215 108 223"}"><ellipse cx="0" cy="1" rx="27" ry="4" fill="#0002"/><g transform="scale(${k})"><g transform="translate(0-152)">${atras}</g>${dos(pierna)+falda+L("M0-119V-131",ella?11:13,oscuro(s,.07))+ropa+vestido+dos(brazo)+cuello}<g transform="translate(0-152)">${g}</g></g></svg>`;
}
/* Lo que se lleva de cintura para abajo: lo que diga la prenda y, si va «a juego», la ropa. */
const queLleva=(a,r)=>look.cuts[a.cut]||(a.body===1?r.girl:r.bottom);
