// @ts-nocheck
// Glow & Bean: Glowtune's notch buddy, a tiny planet with a turning face, a
// hula-hoop ring and a moon pet. Drawn on a 2D canvas in units where the body
// radius is about 1 (scale the context by pixels-per-unit before draw()).
//
//   const g = new Glow(lod, seed, "idle");   // lod 0 = big, 1 = 56 px, 2 = 24 px
//   g.set("dance" | "sleep" | "think" | "confused" | "alert" | "ask" | "happy" | "hover" | "idle");
//   g.update(dt); g.draw(ctx, pxPerUnit);     // fixed steps of 1/120 s read best
//   g.down(x, y) / g.move(x, y) / g.up()      // pointer, in body units
//
// Generated from the Glow design playground; not meant for hand edits.
"use strict";
const {sin,cos,abs,min,max,sqrt,atan2,hypot,PI,floor,pow,exp,sign}=Math,TAU=PI*2;
const cl=(x,a=0,b=1)=>x<a?a:x>b?b:x,lerp=(a,b,t)=>a+(b-a)*t,sm=(a,b,x)=>{x=cl((x-a)/(b-a));return x*x*(3-2*x)};
function rng(s){return()=>{s=s+0x6D2B79F5|0;let t=Math.imul(s^s>>>15,1|s);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296}}
let BPM=120,RM=typeof matchMedia!="undefined"&&matchMedia("(prefers-reduced-motion: reduce)").matches,PAL={c1:[255,122,89],c2:[123,77,255],c3:[255,211,110]};
const hx=h=>{h=h.trim().replace("#","");if(h.length==3)h=h.replace(/./g,"$&$&");const v=parseInt(h,16);return[v>>16&255,v>>8&255,v&255]};
const mix=(a,b,t)=>[lerp(a[0],b[0],t),lerp(a[1],b[1],t),lerp(a[2],b[2],t)];
const lum=c=>(.2126*c[0]+.7152*c[1]+.0722*c[2])/255;
const lift=(c,m)=>{const l=lum(c);return l>=m?c:mix(c,[246,238,255],cl((m-l)/(.97-l)))};
const rgba=(c,a=1)=>`rgba(${c[0]|0},${c[1]|0},${c[2]|0},${a})`;
const WH=[255,255,255],BK=[0,0,0],INK=[30,16,40];
/** The song's colours (hex), lifted so the face always reads. */
export function setPalette(c1,c2,c3){PAL={c1:lift(hx(c1),.42),c2:lift(hx(c2),.16),c3:lift(hx(c3),.62)}}
/** Dance tempo, beats per minute. */
export function setBPM(b){if(b>=40&&b<=240)BPM=b}
export function setReducedMotion(on){RM=!!on}

// ── Engine ────────────────────────────────────────────────────────────────
// Adapted from Coucou (c) 2026 Louis Raillé, MIT License.
// Live values ease toward targets every frame (frame-rate independent); short
// tween chains lock a value while they run; timers run on the sim clock.
const E={out:t=>1-pow(1-t,3),io:t=>t<.5?4*t*t*t:1-pow(-2*t+2,3)/2,
 back:t=>1+2.7*pow(t-1,3)+1.7*pow(t-1,2),lin:t=>t};
class Live{
 constructor(init,rates){this.v={...init};this.g={...init};this.rates=rates||{};this.tw={};this.q=[];this.T=0;this.tok=0}
 anim(k,keys,done){this.tw[k]={keys,i:0,f:this.v[k],t0:this.T,done}}
 later(d,f,keep){const tk=this.tok;this.q.push([this.T+d,()=>{if(keep||tk==this.tok)f()}])}
 hush(keepTw){this.tok++;for(const k in this.tw)if(!keepTw||!keepTw.includes(k))delete this.tw[k]}
 tick(dt){
  this.T+=dt;const q=this.q;this.q=[];for(const e of q)(e[0]<=this.T?e[1]():this.q.push(e));
  for(const k in this.tw){const w=this.tw[k],[to,ms,e]=w.keys[w.i],p=min(1,(this.T-w.t0)*1000/ms);
   this.v[k]=w.f+(to-w.f)*e(p);if(p>=1){w.f=to;w.i++;w.t0=this.T;if(w.i>=w.keys.length){delete this.tw[k];w.done&&w.done()}}}
  const kg=1-pow(.0008,dt);
  for(const k in this.g)if(!this.tw[k]){const r=this.rates[k];this.v[k]+=(this.g[k]-this.v[k])*(r?1-pow(r,dt):kg)}
 }
}
// damped spring for soft parts (value, velocity)
const spr=(s,t,k,d,dt)=>{s[1]+=(k*(t-s[0])-d*s[1])*dt;s[0]+=s[1]*dt};

// ── Glow ──────────────────────────────────────────────────────────────────
const BEH=["yawn","hum","moonloop","sneeze","twirl","stretch","peek","showoff"];
export class Glow extends Live{
 constructor(lod,seed,state){
  super({yaw:0,pitch:0,roll:0,ox:0,oy:0,sx:1,sy:1,sc:1,open:1,es:1,lid:1,lan:0,asy:0,pup:1,
   by:0,ba:0,bq:0,mw:.26,mo:.02,mc:.55,wav:0,blush:.3,red:0,dim:0,rt:.3,ra:-.14,wave:0,spin:.12,flip:0,lx:0,ly:0,orb:1,mspd:.6,glint:0},
   {yaw:.0025,pitch:.0025,red:.02,dim:.06,blush:.02,lx:.004,ly:.004,mspd:.05,orb:.02});
  this.lod=lod;this.R=rng(seed);this.eye="open";this.st="";this.stT=0;
  this.N=20;this.r=new Float32Array(20).fill(1);this.rv=new Float32Array(20);
  this.se=[0,0];this.sa=0;this.ring=[0,0];this.ringY=[0,0];this.rw=[0,0];this.fl=[0,0];this.mx=[1.7,0];this.my=[0,0];this.mz=1;this.th=.4;
  this.mEye="open";this.mYawn=0;this.parts=[];this.prev=null;this.surf=0;
  this.dl=0;this.dancing=false;this.mode=null;this.taps=[];this.lastTap=-9;this.dizzyEnd=-9;
  this.nextBlink=1.2+this.R()*2;this.nextBeh=2.5+this.R()*2;this.lastBeh="";this.nextGlance=0;this.glance=[0,0];
  this.cur=null;this.drag=null;this.fling=0;this.fv=[0,0];this.amb=0;this.hov=false;this.beatN=-1;
  this.P={...this.v,hx:0,hy:0};this.set(state||"idle");
 }
 // ---- eye shape family: swapped mid-blink so the change is hidden
 setEye(s,moon){if(moon){this.mEye=s;return}if(s==this.eye)return;this.blink();this.later(.07,()=>this.eye=s,1)}
 blink(){if(this.tw.open)return;this.anim("open",[[.05,70,E.io],[1,130,E.out]])}
 squash(a=1){a*=RM?0:1;this.anim("sy",[[1-.22*a,70,E.out],[1+.1*a,130,E.out],[1,170,E.io]]);this.anim("sx",[[1+.16*a,70,E.out],[1-.05*a,130,E.out],[1,170,E.io]])}
 kick(v){v*=RM?.1:1;this.rw[1]+=v;this.ring[1]+=v*.3}
 emit(type,n=1,x=0,y=-1.1,o={}){for(let i=0;i<n;i++){const R=this.R;this.parts.push({type,x:x+(R()-.5)*(o.sx??.6),y:y+(R()-.5)*(o.sy??.2),
  vx:(o.vx??0)+(R()-.5)*(o.jx??.5),vy:(o.vy??-.6)-R()*.3,g:o.g??0,age:-i*(o.gap??.12),life:o.life??1.5,rot:R()*TAU,vr:(R()-.5)*6,size:o.size??.18,c:R()})}}
 set(s){
  if(s==this.st)return;const was=this.st;this.st=s;this.stT=0;this.dancing=s=="dance";
  if(this.mode&&this.mode!="drag"){this.mode=null}
  this.hush(["open"]);const v=this.v;
  switch(s){
   case "sleep":this.setEye("closed");this.anim("sy",[[.9,500,E.io],[1,700,E.io]]);break;
   case "think":this.setEye("open");break;
   case "confused":this.setEye("open");this.anim("ox",[[.12,60,E.out],[-.12,80,E.io],[.07,80,E.io],[0,110,E.out]]);this.emit("q",1,.95,-1.15,{vy:-.25,jx:0,life:1.6});break;
   case "alert":this.setEye("wide");this.anim("oy",[[-.42,150,E.out],[0,320,E.back]]);this.squash(.8);this.emit("bang",1,.9,-1.1,{vy:-.3,jx:0,life:1.4});break;
   case "ask":this.setEye("sparkle");this.anim("oy",[[.12,200,E.out],[.04,400,E.back]]);break;
   case "happy":this.setEye("happy");this.celebrate();break;
   case "hover":this.setEye("wide");this.anim("oy",[[-.16,140,E.out],[0,380,E.back]]);this.anim("es",[[1.22,120,E.out],[1,520,E.io]]);this.later(.55,()=>this.setEye("open"));this.cur=this.cur||[2,-1.3];break;
   case "pull":this.setEye("wide");this.squash(.5);break;
   default:this.setEye("open");
  }
  if(was=="sleep"){this.anim("oy",[[-.2,160,E.out],[0,360,E.back]]);this.blink()}
 }
 celebrate(){const a=RM?.25:1;
  this.anim("sy",[[.78,180,E.out],[1.22,160,E.out],[1.22,240,E.lin],[.8,90,E.out],[1.06,150,E.out],[1,200,E.io]]);
  this.anim("sx",[[1.18,180,E.out],[.85,160,E.out],[.85,240,E.lin],[1.2,90,E.out],[.97,150,E.out],[1,200,E.io]]);
  this.anim("oy",[[.1*a,180,E.out],[-.85*a,300,E.out],[-.85*a,60,E.lin],[0,240,E.io],[0,10,E.lin]]);
  this.anim("flip",[[0,180,E.lin],[TAU,700,E.io]],()=>this.v.flip=0);
  this.later(.5,()=>{this.emit("conf",14,0,-1.25,{vy:-1.6,jx:2.6,g:2.6,life:1.6,gap:0,size:.12,sx:1});this.emit("spark",4,0,-1,{vy:-.8,jx:1.4,life:1,gap:.05})});
  this.later(.8,()=>{this.ring[1]+=1.2;this.rw[1]+=3})}
 // ---- input
 hit(x,y){return hypot(x-this.P.ox,y-this.P.oy)<1.3*this.v.sc}
 down(x,y){if(!this.hit(x,y))return false;this.drag={x,y,x0:x,y0:y,t:this.T,moved:false,hist:[[x,y,this.T]]};return true}
 move(x,y){this.cur=[x,y];const d=this.drag;if(!d)return;d.x=x;d.y=y;d.hist.push([x,y,this.T]);if(d.hist.length>6)d.hist.shift();
  if(!d.moved&&hypot(x-d.x0,y-d.y0)>.18){d.moved=true;this.mode="drag";this.hush(["open"]);this.fling=0;this.setEye("wide")}}
 up(){const d=this.drag;if(!d)return;this.drag=null;
  if(!d.moved){this.tap(d.x0,d.y0);return}
  const h=d.hist,a=h[0],b=h[h.length-1],dt=max(.016,b[2]-a[2]);let vx=(b[0]-a[0])/dt,vy=(b[1]-a[1])/dt;
  this.mode=null;this.setEye("open");
  // snap back: the stretched side springs home and wobbles
  const P=this.P,sx=(d.x-P.ox),sy=(d.y-P.oy),L=hypot(sx,sy);
  for(let i=0;i<this.N;i++){const an=i/this.N*TAU-this.v.roll;this.rv[i]-=max(0,cos(an-atan2(sy,sx)))*L*4}
  this.squash(.9);this.kick(2);
  if(hypot(vx,vy)>3&&!RM){this.fling=2.2;this.fv=[cl(vx,-14,14),cl(vy,-14,14)];this.setEye("happy");this.later(1.6,()=>this.setEye("open"),1)}
 }
 tap(x,y){const T=this.T;this.lastTap=T;this.taps=this.taps.filter(t=>T-t<2);this.taps.push(T);
  const an=atan2(y-this.P.oy,x-this.P.ox)-this.v.roll;for(let i=0;i<this.N;i++)this.rv[i]-=2.2*pow(max(0,cos(i/this.N*TAU-an)),4);
  this.fl[1]+=(this.R()<.5?-1:1)*3;this.kick(1.4);this.mx[1]+=(this.R()-.5)*3;this.my[1]-=1.5;
  const m=this.mode;
  if(m=="annoyed"||m=="sulk"||m=="peek"||m=="dizzy"||m=="spin"||(T-this.dizzyEnd<2.2)){this.annoy();return}
  if(this.taps.length>=4){this.taps=[];this.spinOut();return}
  this.squash();this.setEye("happy");this.mode="squish";this.hush(["open","sy","sx"]);
  this.anim("mo",[[.32,90,E.out],[.32,300,E.lin],[.05,260,E.io]]);this.anim("mc",[[1,90,E.out],[1,300,E.lin],[.6,260,E.io]]);
  this.anim("oy",[[-.22,120,E.out],[0,320,E.back]]);this.emit("spark",2,(x-this.P.ox)*.6,-1,{vy:-.6,life:.8,gap:0,size:.12});
  this.later(.75,()=>{if(this.mode=="squish"){this.mode=null;this.setEye(this.baseEye())}})}
 spinOut(){this.mode="spin";this.hush(["open"]);this.setEye("wide");const a=RM?0:1;
  this.anim("sx",[[1.14,90,E.out],[1.3,250,E.io],[1.3,520,E.lin],[1,220,E.back]]);this.anim("sy",[[.86,90,E.out],[.8,250,E.io],[.8,520,E.lin],[1,220,E.back]]);
  this.anim("yaw",[[this.v.yaw+TAU*3*a,1000,E.io]],()=>{this.v.yaw=0});
  this.anim("oy",[[-.3*a,300,E.out],[-.3*a,450,E.lin],[0,260,E.back]]);
  this.later(.12,()=>this.orbKick=1,1);
  this.later(1.0,()=>{if(this.mode!="spin")return;this.mode="dizzy";this.setEye("spiral");this.setEye("spiral",1);this.squash(.7);
   this.later(2.4,()=>{if(this.mode=="dizzy"){this.mode=null;this.dizzyEnd=this.T;this.setEye(this.baseEye());this.setEye("open",1)}},1)},1)}
 annoy(){const was=this.mode;this.lastTap=this.T;
  if(was=="sulk"||was=="annoyed"){ // "hmph!": puff again, steam, stay turned away
   this.anim("sc",[[.95,80,E.out],[1.16,160,E.back],[1,400,E.io]]);this.v.red=1;this.squash(.6);
   this.emit("steam",3,.55,-1.05,{vy:-.9,jx:.6,life:1,gap:.06,size:.22});return}
  this.mode="annoyed";this.hush(["open"]);this.setEye("angry");this.setEye("open",1);
  this.anim("yaw",[[0,140,E.out]]);this.anim("sc",[[.92,110,E.out],[1.2,200,E.back],[1.14,600,E.lin],[1.02,300,E.io]]);
  this.later(.2,()=>this.emit("steam",4,.4,-1.1,{vy:-1,jx:.8,life:1.1,gap:.1,size:.24}),1);
  this.later(1.15,()=>{if(this.mode!="annoyed")return;this.mode="sulk";this.anim("yaw",[[-.25,120,E.out],[2.75,520,E.io]]);this.squash(.5)},1)}
 baseEye(){return{sleep:"closed",ask:"sparkle",happy:"happy",alert:"wide",pull:"wide"}[this.st]||"open"}
 // ---- per-frame
 update(dt){
  const v=this.v,g=this.g,T=this.T+dt,R=this.R;this.stT+=dt;const st=this.st,m=this.mode;
  // base targets
  Object.assign(g,{yaw:0,pitch:0,roll:0,ox:0,oy:0,sx:1,sy:1,sc:1,es:1,lid:1,lan:0,asy:0,pup:1,by:0,ba:0,bq:0,mw:.26,mo:.02,mc:.55,wav:0,
   blush:.3,red:0,dim:0,rt:.3,ra:-.14,wave:0,spin:.12,orb:1,mspd:.6,glint:0});
  let look=null,moonT=null,mEye="open";
  // look: cursor, else random glances (0.5–2 s)
  if(this.cur){look=[cl(this.cur[0]/3.2,-1,1),cl(-this.cur[1]/2.6,-1,1)]}
  else{if(T>this.nextGlance){this.glance=[(R()-.5)*1.6,(R()-.4)*.9];this.nextGlance=T+.5+R()*1.5}look=this.glance}
  const br=sin(T*1.8);g.sy=1+br*.025;g.sx=1-br*.025*.57;
  switch(st){
   case "sleep":look=[0,-.2];Object.assign(g,{dim:1,mw:.1,mo:.06+.03*br,mc:.2,blush:.45,sc:.96,roll:.12,rt:.22,ra:-.06,spin:.03});
    g.sy=1+br*.045;g.sx=1-br*.045*.57;moonT=[.42,-1.13,1];mEye="closed";
    if(T-this.amb>1.4){this.amb=T;this.emit("z",1,.55,-1.0,{vx:.25,vy:-.45,jx:.15,life:2.4,size:.2})}break;
   case "think":look=[look[0]*.3+.55,look[1]*.3+.55];Object.assign(g,{bq:.7,mw:.13,mo:.02,mc:.05,wav:.25,mspd:3.4,orb:.82,spin:.5});
    g.roll=.06*sin(T*1.3);break;
   case "confused":Object.assign(g,{roll:.2+.04*sin(T*1.7),asy:.28,bq:.9,ba:-.1,mw:.2,mo:.05,mc:-.25,wav:1,ra:.35,rt:.45,mspd:-1.3});
    look=[-.35+.1*sin(T*.9),.3];if(this.stT%2.6<dt&&this.stT>1)this.emit("q",1,.95,-1.15,{vy:-.25,jx:0,life:1.6});break;
   case "alert":{Object.assign(g,{es:1.08,pup:.72,by:.16,mw:.24,mo:.34,mc:.2,wave:1,sc:1.05,mspd:3.6,orb:1.12});
    g.oy=-abs(sin(T*5.2))*.14;look=[.5*sin(T*2.6),.2];if(this.stT%1.8<dt&&this.stT>1)this.emit("bang",1,.9,-1.1,{vy:-.3,jx:0,life:1.4});break}
   case "ask":look=[look[0]*.25,-.05];Object.assign(g,{sc:1.1,oy:.04,pitch:-.05,es:1.12,by:.12,ba:-.38,mw:.17,mo:.05,mc:.5,blush:.75,glint:1});
    g.roll=.05*sin(T*1.6);moonT=[1.02,-.42,-.25+.15*sin(T*2)];mEye="sparkle";
    if(this.stT%2.7<dt&&this.stT>1){this.anim("oy",[[-.1,160,E.out],[.04,300,E.back]]);this.squash(.35)}break;
   case "happy":Object.assign(g,{mw:.36,mo:.22,mc:1,blush:.8,mspd:4.5});mEye="happy";
    if(this.stT%2.8<dt&&this.stT>1)this.celebrate();break;
   case "hover":break;
   case "pull":{const k=this.bh||0;Object.assign(g,{es:1.1+.06*k,pup:.78,by:.14,ba:-.1,mw:.15-.03*k,mo:.16+.3*k,mc:0,sc:1.03+.05*k,mspd:1.6+6*k,orb:1-.42*k,blush:.55,spin:.3+2.2*k});g.roll=.04*k*sin(T*11);g.oy=.03*k*sin(T*13);break}
  }
  // hover: notices the cursor, leans toward it
  const near=this.cur&&hypot(this.cur[0]-v.ox,this.cur[1]-v.oy)<2.6&&!this.drag;
  if(st=="idle"&&near&&!this.hov&&!m){this.hov=true;this.hush(["open"]);this.setEye("wide");this.anim("oy",[[-.14,140,E.out],[0,380,E.back]]);this.later(.5,()=>this.setEye("open"))}
  if(!near)this.hov=false;
  if((this.hov||st=="hover")&&this.cur&&!m){const c=this.cur,d=hypot(c[0],c[1])||1;Object.assign(g,{ox:c[0]/d*.14,roll:c[0]/d*.08,by:.1,bq:.25,mo:.07,mc:.7,mw:.2,blush:.5});
   moonT=[c[0]/d*1.45,c[1]/d*1.1-.2,.6];look=[cl(c[0]/2.4,-1,1),cl(-c[1]/2,-1,1)]}
  // idle life
  if(st=="idle"&&!m&&!this.hov&&T>this.nextBeh){let b;do b=BEH[floor(R()*BEH.length)];while(b==this.lastBeh);this.behave(b)}
  if(this.beh&&T>this.behEnd)this.beh=null;
  if(this.beh=="moonloop"||this.beh=="showoff"){const mp=[this.mx[0]-v.ox,this.my[0]-v.oy];if(this.beh=="moonloop")look=[cl(mp[0]/1.6,-1,1),cl(-mp[1]/1.2,-1,1)];g.mspd=this.beh=="moonloop"?5:.6}
  if(this.beh=="hum"){g.roll=.08*sin(T*4.2);g.ox=.04*sin(T*4.2)}
  if(this.beh=="twirl"){look=[.25*sin(T*5),-.6]}
  // tap story overlays
  if(m=="dizzy"){Object.assign(g,{roll:.15*sin(T*5),ox:.07*sin(T*2.5),mw:.2,mo:.13,mc:.15,wav:1,blush:.5,ra:.3*sin(T*3)});look=[.3*sin(T*9),.1];mEye="spiral"}
  if(m=="annoyed"||m=="sulk"){Object.assign(g,{red:m=="sulk"?.5:1,ba:.55,lan:.45,mw:.17,mo:.03,mc:-.7,blush:0,roll:m=="sulk"?-.08:0,oy:m=="sulk"?.05:0,sc:m=="sulk"?.97:1});
   if(m=="sulk"){g.yaw=2.75;look=null;moonT=[-1.3,-.5,.6];mEye="open";if(this.T-this.lastTap>2.2)this.forgive()}}
  if(m=="peek"){g.yaw=1.22;look=[-1,.05];Object.assign(g,{red:.25,mc:.2,mw:.16,by:.1})}
  if(m=="forgive"){Object.assign(g,{mw:.36,mo:.2,mc:1,blush:1})}
  if(m=="drag"){const d=this.drag,P=this.P;look=[cl((d.x-P.ox)/1.5,-1,1),cl(-(d.y-P.oy)/1.5,-1,1)];Object.assign(g,{mw:.24,mo:.3,mc:.5,by:.15,es:1.1});
   g.ox=d.x*.38;g.oy=d.y*.38}
  if(look&&!(m=="sulk")){g.yaw+=look[0]*.55;g.pitch+=look[1]*.42;g.lx=look[0];g.ly=-look[1]}
  if(m=="spin"){g.spin=6}
  // dance level fades in over 0.3 s, out over 0.5 s
  this.dl=this.dancing&&!m?min(1,this.dl+dt/.3):max(0,this.dl-dt/.5);
  if(this.dl>0){const b=T*BPM/60,n=floor(b),bar=floor(n/4)%2;if(bar)Object.assign(g,{mo:.12+.12*abs(sin(PI*b)),mc:.9,mw:.24});
   if(n!=this.beatN){this.beatN=n;if(this.dancing){if(n%2==0)this.emit("note",1,(n%4?-1:1)*.9,-.9,{vy:-.7,life:1.2});
    if(n%16==12&&!m)this.anim("yaw",[[this.v.yaw+TAU,60000/BPM,E.io]],()=>this.v.yaw=0)}}
   this.danceEye=bar?"happy":"open"}
  // eye shape follows mood
  if(!m&&!this.drag&&!this.tw.open){const want=this.dl>.5&&st=="idle"||this.dancing?this.danceEye||"open":this.baseEye();if(st!="hover"&&!this.hov&&(this.dancing||want!="open"||this.eye=="happy"&&!this.beh))this.setEye(want)}
  // tick values
  if(m=="drag"){const k=1-pow(.0002,dt);v.ox+=(g.ox-v.ox)*k;v.oy+=(g.oy-v.oy)*k}
  if(this.fling>0){this.fling-=dt;this.flingStep(dt)}
  this.tick(dt);this.T=T;
  // blinks: 70 ms close, 130 ms open, every 2.2–5.4 s, 22 % double
  if(T>this.nextBlink){if(this.eye!="closed"&&this.eye!="spiral"){this.blink();if(R()<.22)this.later(.23,()=>this.blink())}this.nextBlink=T+2.2+R()*3.2}
  // pose = live values + beat-locked dance
  const P=this.P={...v};
  const ks=this.lod>1?.5:this.lod?.8:1;P.ox*=ks;P.oy*=ks;
  if(this.dl>0){const L=this.dl*(RM?0:1),b=T*BPM/60,hop=abs(sin(PI*b)),land=pow(1-hop,6),s=sin(PI*b);
   P.ox+=.1*s*L;P.oy-=.24*hop*L;P.roll+=.1*s*L;P.sx*=1+.1*land*L;P.sy*=1-.13*land*L;P.yaw+=.42*s*L;
   P.hx=.2*cos(PI*b)*L;P.hy=.06*sin(PI*b)*L}else{P.hx=P.hy=0}
  // soft parts pushed by how the body moved
  const pv=this.prev||P,dox=(P.ox-pv.ox)/dt,doy=(P.oy-pv.oy)/dt,dro=(P.roll-pv.roll)/dt,dya=(P.yaw-pv.yaw)/dt;this.prev=P;
  this.ring[1]-=dox*.9*dt*60*.05;this.ringY[1]-=doy*.05*60*dt;spr(this.ring,0,120,7,dt);spr(this.ringY,0,120,7,dt);
  this.rw[1]+=(doy*.5+dro*.4)*dt*6;spr(this.rw,0,90,3.5,dt);
  this.fl[1]+=(-dox*.6-dro*1.2-dya*.05)*dt*14;spr(this.fl,v.wave?.6*sin(T*11):0,v.wave?300:70,v.wave?14:3.2,dt);
  // the moon: a lagging pet on a spring
  this.th+=(v.mspd+(this.orbKick||0)*8)*dt;this.orbKick=max(0,(this.orbKick||0)-dt*1.2);
  const A=(this.lod>1?1.25:1.72)*v.orb*(1+(this.orbKick||0)*.5),Bm=A*.32,ca=cos(v.ra),sa=sin(v.ra);
  let tx,ty,tz;if(moonT&&(!m||m=="sulk")){[tx,ty,tz]=moonT;if(this.lod>1){tx*=.85;ty*=.85}tx+=P.ox;ty+=P.oy}
  else if(this.lod>1){tx=P.ox+.95+cos(this.th)*.1;ty=P.oy-.8+sin(this.th)*.08;tz=1}
  else{const ox=cos(this.th)*A,oy=sin(this.th)*Bm;tx=P.ox+ox*ca-oy*sa;ty=P.oy+.25+ox*sa+oy*ca;tz=sin(this.th)}
  if(m=="dizzy"){tx+=.2*sin(T*7);ty+=.15*cos(T*5)}
  if(this.dl>0){const b=T*BPM/60-.5,h=abs(sin(PI*b))*this.dl;ty-=.35*h}
  spr(this.mx,tx,45,7,dt);spr(this.my,ty,45,7,dt);this.mz+=(tz-this.mz)*(1-pow(.002,dt));this.mEye=mEye;
  {const d=this.drag;let te=0;if(d&&m=="drag"){const dx=d.x-P.ox,dy=d.y-P.oy;this.sa=atan2(dy,dx);te=min(.42,max(0,hypot(dx,dy)-.35)*.3)}spr(this.se,te,d?400:230,d?30:7,dt)}
  // soft-body outline
  const N=this.N,r=this.r,rv=this.rv,d=this.drag&&m=="drag"?this.drag:null;let sa2=0,sl=0;
  if(d){sa2=atan2(d.y-P.oy,d.x-P.ox)-P.roll;sl=min(1.6,hypot(d.x-P.ox,d.y-P.oy)/P.sc)}
  for(let i=0;i<N;i++){const an=i/N*TAU;let t=1;if(d){const c=cos(an-sa2);t+=c>0?pow(c,2.2)*max(0,sl-.5)*.5:c*.08*sl}
   rv[i]+=(260*(t-r[i])-9*rv[i]+90*(r[(i+1)%N]+r[(i+N-1)%N]-2*r[i]))*dt;}
  for(let i=0;i<N;i++)r[i]+=rv[i]*dt;
  this.surf+=v.spin*dt;
  // particles
  for(const p of this.parts){p.age+=dt;if(p.age>0){p.x+=p.vx*dt;p.y+=p.vy*dt;p.vy+=p.g*dt;p.rot+=p.vr*dt}}
  this.parts=this.parts.filter(p=>p.age<p.life);
 }
 flingStep(dt){const v=this.v,f=this.fv,W=this.W||5,H=this.H||2.2;f[1]+=16*dt;v.ox+=f[0]*dt;v.oy+=f[1]*dt;
  const bx=W-1.25,top=-H-.2,bot=this.Hb||1.15;let hit=0;
  if(v.ox>bx){v.ox=bx;f[0]*=-.62;hit=1}if(v.ox<-bx){v.ox=-bx;f[0]*=-.62;hit=1}
  if(v.oy>bot){v.oy=bot;f[1]*=-.58;f[0]*=.85;hit=abs(f[1])>1.2?2:0}if(v.oy<top){v.oy=top;f[1]*=-.5;hit=1}
  if(hit){this.squash(hit==2?min(1,abs(f[1])/6):.5);this.kick(1.5);this.fl[1]+=4}
  if(this.fling<=.6){this.fling=0}}
 behave(b){const R=this.R,T=this.T;this.lastBeh=b;this.beh=b;let d=3;
  switch(b){
   case "yawn":d=2.8;this.anim("sy",[[1.13,500,E.io],[1.13,700,E.lin],[.94,180,E.out],[1,300,E.io]]);this.anim("sx",[[.92,500,E.io],[.92,700,E.lin],[1.05,180,E.out],[1,300,E.io]]);
    this.anim("mo",[[.5,520,E.io],[.5,700,E.lin],[.02,260,E.io]]);this.anim("mw",[[.17,500,E.io],[.17,700,E.lin],[.26,300,E.io]]);this.anim("mc",[[0,400,E.io],[0,800,E.lin],[.55,300,E.io]]);
    this.later(.3,()=>this.setEye("closed"));this.later(1.5,()=>this.setEye("open"));this.later(1.55,()=>this.anim("roll",[[.1,60,E.out],[-.1,90,E.io],[.06,90,E.io],[0,120,E.out]]));
    this.later(.7,()=>{this.mYawn=1;this.later(1,()=>this.mYawn=0)});break;
   case "hum":d=3.4;this.setEye("happy");for(let i=0;i<4;i++)this.later(.2+i*.75,()=>this.emit("note",1,.75,-.9,{vx:.3,vy:-.6,life:1.4}));
    this.anim("mo",[[.12,200,E.out],[.04,300,E.io],[.12,300,E.io],[.04,300,E.io],[.12,300,E.io],[.04,300,E.io],[.12,300,E.io],[.02,300,E.io]]);this.anim("mw",[[.13,200,E.out],[.13,2600,E.lin],[.26,300,E.io]]);
    this.later(3.1,()=>this.setEye("open"));break;
   case "moonloop":d=2.6;this.later(2.1,()=>{this.my[1]+=3;this.squash(.6);this.anim("oy",[[.1,80,E.out],[0,300,E.back]]);this.setEye("happy");this.later(.6,()=>this.setEye("open"))});break;
   case "sneeze":d=2.7;this.anim("pitch",[[.25,350,E.io],[.18,150,E.io],[.35,300,E.io],[-.3,80,E.out],[0,400,E.io]]);this.setEye("lid");
    this.anim("mo",[[.22,350,E.io],[.12,150,E.io],[.3,300,E.io],[.02,80,E.out],[.02,600,E.lin],[.04,200,E.io]]);this.anim("sy",[[1.1,350,E.io],[1.05,150,E.io],[1.16,300,E.io],[.72,80,E.out],[1.08,160,E.out],[1,220,E.io]]);
    this.anim("sx",[[.95,800,E.io],[1.24,80,E.out],[.96,160,E.out],[1,220,E.io]]);
    this.later(.82,()=>{this.setEye("closed");this.mx[1]+=9;this.my[1]-=5;this.kick(3);this.fl[1]+=6;this.emit("puff",5,0,.05,{vy:.2,jx:2,life:.7,gap:0,size:.16,sx:.4})});
    this.later(1.3,()=>{this.setEye("open");this.anim("blush",[[1,200,E.out],[1,900,E.lin],[.3,500,E.io]]);this.anim("lx",[[-.8,200,E.out],[-.8,900,E.lin],[0,300,E.io]])});break;
   case "twirl":d=2.6;this.rw[1]+=7;this.ring[1]+=1;this.later(.9,()=>this.rw[1]-=5);this.later(1.7,()=>this.rw[1]+=4);break;
   case "stretch":d=2.6;this.setEye("happy");this.anim("sx",[[1.2,450,E.io],[1.2,300,E.lin],[.86,450,E.io],[.86,350,E.lin],[1,500,E.back]]);this.anim("sy",[[.84,450,E.io],[.84,300,E.lin],[1.2,450,E.io],[1.2,350,E.lin],[1,500,E.back]]);
    this.anim("mo",[[.04,450,E.io],[.18,700,E.io],[.18,350,E.lin],[.02,300,E.io]]);this.later(2.1,()=>this.setEye("open"));break;
   case "peek":d=2.8;if(this.cur){this.anim("ox",[[cl(this.cur[0],-1,1)*.25,400,E.io],[cl(this.cur[0],-1,1)*.25,1600,E.lin],[0,500,E.io]]);this.anim("bq",[[.8,300,E.out],[.8,1800,E.lin],[0,400,E.io]])}
    else{this.anim("lx",[[-1,300,E.out],[-1,900,E.lin],[1,350,E.io],[1,700,E.lin],[0,300,E.io]]);this.anim("yaw",[[-.7,320,E.out],[-.7,880,E.lin],[.7,350,E.io],[.7,700,E.lin],[0,300,E.io]]);
     this.anim("by",[[.1,300,E.out],[.1,1800,E.lin],[.25,200,E.out],[0,300,E.io]])}break;
   case "showoff":d=2.4;this.anim("yaw",[[-.3,250,E.out],[TAU,1300,E.io]],()=>this.v.yaw=0);this.anim("oy",[[.06,250,E.out],[-.2,500,E.out],[0,500,E.back]]);this.later(1.6,()=>{this.setEye("happy");this.later(.6,()=>this.setEye("open"))});break;
  }
  this.behEnd=T+d;this.nextBeh=T+d+1.5+R()*3}
 forgive(){this.mode="peek";this.setEye("open");this.later(1.1,()=>{if(this.mode!="peek")return;this.mode="forgive";
  this.anim("yaw",[[0,420,E.back]]);this.setEye("happy");this.anim("oy",[[-.3,160,E.out],[0,360,E.back]]);this.squash(.6);
  this.emit("heart",2,.2,-1.05,{vy:-.7,jx:.6,life:1.3,gap:.18,size:.2});
  this.later(1.4,()=>{if(this.mode=="forgive"){this.mode=null;this.setEye(this.baseEye())}},1)},1)}
 // ---- colours (mood tints ease in through red / dim)
 cols(){const v=this.v,{c1,c2,c3}=PAL,RED=[255,58,52],NIGHT=[34,30,70];
  let a=mix(mix(c3,WH,.42),RED,v.red*.35),b=mix(c1,RED,v.red*.7),c=mix(mix(c2,BK,.25),[150,20,40],v.red*.5);
  const dm=v.dim*.55;return{hi:mix(a,NIGHT,dm),mid:mix(b,NIGHT,dm),lo:mix(c,[10,8,30],dm),rim:mix(mix(c3,WH,.35),RED,v.red*.4),glow:mix(c1,RED,v.red*.6)}}
 draw(c,px){
  const v=this.v,P=this.P||(this.update(0),this.P),L=this.lod,T=this.T,C=this.cols();this.px=px;
  const sx=P.sx*P.sc,sy=P.sy*P.sc,bx=P.ox,by=P.oy;
  // halo
  let gr=c.createRadialGradient(bx,by,.2,bx,by,L>1?1.7:2.4);gr.addColorStop(0,rgba(C.glow,(L>1?.5:.32)*(1-.5*v.dim)));gr.addColorStop(1,rgba(C.glow,0));
  c.fillStyle=gr;c.fillRect(bx-3,by-3,6,6);
  const mFront=this.mz>=0;if(!mFront)this.drawMoon(c);
  // ring geometry
  const rx=(L>1?1.36:1.58)*P.sc,flip=v.flip,tilt=(v.rt+this.rw[0]*.12)*cos(flip),ry=rx*tilt,ra=v.ra+P.roll*.7+this.rw[0]*.05;
  const rcx=bx+this.ring[0]+P.hx,rcy=by+.34*sy+this.ringY[0]+P.hy;
  this.drawRing(c,rcx,rcy,rx,ry,ra,true);
  if(L<2)this.drawFlag(c,P);
  // body
  c.save();this.bodyT(c,P);
  const path=new Path2D(),N=this.N,pts=[];for(let i=0;i<N;i++){const an=i/N*TAU;pts.push([cos(an)*this.r[i],sin(an)*this.r[i]])}
  for(let i=0;i<N;i++){const p0=pts[(i+N-1)%N],p1=pts[i],p2=pts[(i+1)%N],p3=pts[(i+2)%N];if(!i)path.moveTo(p1[0],p1[1]);
   path.bezierCurveTo(p1[0]+(p2[0]-p0[0])/6,p1[1]+(p2[1]-p0[1])/6,p2[0]-(p3[0]-p1[0])/6,p2[1]-(p3[1]-p1[1])/6,p2[0],p2[1])}
  gr=c.createRadialGradient(-.38,-.45,.04,-.12,-.1,1.2);gr.addColorStop(0,rgba(C.hi));gr.addColorStop(.45,rgba(C.mid));gr.addColorStop(1,rgba(C.lo));
  c.fillStyle=gr;c.fill(path);
  c.save();c.clip(path);
  this.drawSurface(c,C);
  this.drawFace(c,C);
  // night side: a slow terminator sweeps over while asleep
  if(v.dim>.02){gr=c.createLinearGradient(-1.2,-.4,1,.4);gr.addColorStop(0,"rgba(10,8,34,0)");gr.addColorStop(.35,rgba([10,8,34],.25*v.dim));gr.addColorStop(1,rgba([8,6,26],.72*v.dim));c.fillStyle=gr;c.fillRect(-1.5,-1.5,3,3);
   for(let i=0;i<9;i++){const lo=i*.7+this.surf*2,la=((i*37)%10)/10-.5,z=cos(lo)*cos(la);if(z<.1)continue;const x=sin(lo)*cos(la),y=-sin(la)*.9;if(x<-.1)continue;
    c.fillStyle=rgba([255,214,140],v.dim*z*(.5+.5*sin(T*3+i*2)));c.beginPath();c.arc(x,y,L>1?.07:.035,0,TAU);c.fill()}
   this.drawFace(c,C,true)}
  c.restore();
  // rim light (atmosphere)
  c.lineWidth=L>1?.1:.05;c.strokeStyle=rgba(C.rim,.55*(1-.4*v.dim));c.stroke(path);
  c.restore();
  this.drawRing(c,rcx,rcy,rx,ry,ra,false);
  if(mFront)this.drawMoon(c);
  this.drawFx(c,C,P);
 }
 drawRing(c,x,y,rx,ry,ra,back){const v=this.v,a0=(ry>=0)==back?PI:0;
  c.save();c.translate(x,y);c.rotate(ra);c.lineCap="round";
  const col=mix(PAL.c3,WH,.25),w=this.lod>1?.17:.1;
  const fade=1-.9*(this.bh||0);c.strokeStyle=rgba(col,(back?.7:.95)*fade);c.lineWidth=w;c.beginPath();c.ellipse(0,0,rx,abs(ry)+.001,0,a0,a0+PI);c.stroke();
  if(this.lod<2){c.strokeStyle=rgba(mix(PAL.c1,WH,.3),(back?.35:.6)*fade);c.lineWidth=.035;c.beginPath();c.ellipse(0,0,rx*.86,abs(ry)*.86+.001,0,a0,a0+PI);c.stroke()}
  // spinner sparks run round the ring while thinking
  if(this.st=="think"&&!this.mode){for(let i=0;i<3;i++){const an=this.T*5-i*.32,s=sin(an);if((s<0)!=(back!=(ry<0)))continue;
   c.fillStyle=rgba(WH,.95-i*.25);c.beginPath();c.arc(cos(an)*rx,s*abs(ry),(this.lod>1?.13:.07)*(1-i*.2),0,TAU);c.fill()}}
  c.restore()}
 drawFlag(c,P){const a=-PI/2+.42,bx=P.ox,by=P.oy;
  c.save();this.bodyT(c,P);c.translate(cos(a)*.93,sin(a)*.93);c.rotate(a+PI/2+this.fl[0]*.5);
  c.strokeStyle="rgba(255,255,255,.8)";c.lineWidth=.035;c.lineCap="round";c.beginPath();c.moveTo(0,.1);c.lineTo(0,-.5);c.stroke();
  const T=this.T,f=this.fl[0],w=(s)=>sin(T*9-s*5)*.05*(1+abs(f));c.fillStyle=rgba(mix(PAL.c3,WH,.35));c.beginPath();c.moveTo(0,-.5);
  for(let s=0;s<=1;s+=.25)c.lineTo(s*.34-f*.12*s,-.5+w(s)*s+s*.04);for(let s=1;s>=0;s-=.25)c.lineTo(s*.34-f*.12*s,-.5+w(s)*s+.2-s*.13);c.fill();c.restore()}
 bodyT(c,P){const e=1+this.se[0];c.translate(P.ox,P.oy);c.rotate(this.sa);c.scale(e,1/e);c.rotate(P.roll-this.sa);c.scale(P.sx*P.sc,P.sy*P.sc)}
 proj(lo,la){const v=this.v,L=lo+v.yaw,A=la+v.pitch;return[sin(L)*cos(A),-sin(A),cos(L)*cos(A),cos(L),cos(A)]}
 drawSurface(c,C){if(this.lod>1)return;const v=this.v;
  c.fillStyle=rgba(C.lo,.28);
  for(const[lo,la,s]of[[.9,.5,.2],[2.4,-.3,.3],[3.7,.25,.22],[5.1,-.55,.16],[5.9,.1,.1]]){const p=this.proj(lo+this.surf,la);if(p[2]<.02)continue;
   c.beginPath();c.ellipse(p[0],p[1],s*max(.1,p[3]),s*.75*max(.1,p[4]),0,0,TAU);c.fill()}
  c.strokeStyle=rgba(C.hi,.18);c.lineWidth=.08;for(const la of[.62,-.66]){const A=la+v.pitch*.6;c.beginPath();c.ellipse(0,-sin(A),cos(A),cos(A)*.16,0,0,PI);c.stroke()}}
 drawFace(c,C,night){const v=this.v,L=this.lod,T=this.T,ek=L>1?1.5:L?1.18:1,ink=night?rgba(mix(INK,[255,226,190],v.dim*.9)):rgba(INK);
  const smear=this.mode=="spin"?[0,-.35,-.7]:[0];
  for(const so of smear){c.globalAlpha=so?.28+so*.15:1;
  if(!night&&v.blush>.02)for(const sd of[-1,1]){const p=this.proj(sd*.62+so,-.12);if(p[2]<.05)continue;c.fillStyle=`rgba(255,105,140,${.45*v.blush*min(1,p[2]*2)})`;c.beginPath();c.ellipse(p[0],p[1],.16*p[3]*ek,.09*ek,0,0,TAU);c.fill()}
  for(const sd of[-1,1]){const p=this.proj(sd*.36*(L>1?1.1:1)+so,.13);if(p[2]<.04)continue;
   c.save();c.translate(p[0],p[1]);c.scale(max(.15,p[3]),max(.2,p[4]));this.drawEye(c,sd,ek,ink,night);c.restore()}
  if(!night&&(L<2||v.ba>.3)){c.strokeStyle=ink;c.lineCap="round";c.lineWidth=L>1?.12:.065;
   for(const sd of[-1,1]){const p=this.proj(sd*.36+so,.44+v.by*.6+(sd>0?v.bq*.13:-v.bq*.02)+(this.eye=="wide"?.05:0));if(p[2]<.1)continue;
    const an=sd*v.ba*.7+(sd>0?-v.bq*.25:0);c.save();c.translate(p[0],p[1]);c.scale(p[3],1);c.rotate(an);c.beginPath();c.moveTo(-.12*ek,.02);c.quadraticCurveTo(0,-.04,.12*ek,.02);c.stroke();c.restore()}}
  const p=this.proj(so,-.24);if(p[2]>.06){c.save();c.translate(p[0],p[1]);c.scale(max(.15,p[3]),1);this.drawMouth(c,ek,ink,night);c.restore()}}
  c.globalAlpha=1}
 drawEye(c,sd,k,ink,night){const v=this.v,T=this.T;let o=v.open*v.lid*(1+sd*v.asy),s=this.eye;
  const w=.17*k*v.es,h=.21*k*v.es;c.lineCap="round";c.lineJoin="round";
  if(night&&s!="closed")return;
  if(s=="happy"||s=="closed"||o<.16){c.strokeStyle=ink;c.lineWidth=.07*k;c.beginPath();
   if(s=="happy")c.arc(0,h*.35,w*.95,PI*1.15,PI*1.85);else c.arc(0,-h*.25,w*.95,PI*.18,PI*.82);c.stroke();return}
  if(night)return;
  const wide=s=="wide",ew=w*(wide?1.12:1),eh=h*(wide?1.14:1);
  c.save();c.beginPath();c.ellipse(0,0,ew,eh,0,0,TAU);c.fillStyle="#fffaf4";c.fill();c.clip();
  if(s=="spiral"){c.strokeStyle=ink;c.lineWidth=.035*k;c.beginPath();for(let a=0;a<4.2*PI;a+=.25){const r=.012+a*.0105*k,aa=a+T*9*sd;c.lineTo(cos(aa)*r,sin(aa)*r)}c.stroke()}
  else{const pr=.12*k*v.pup*(wide?.85:1)*(s=="sparkle"?1.25:1),px=v.lx*.07*k,py=v.ly*.07*k+.01;
   c.fillStyle=rgba(mix(PAL.c2,INK,.35));c.beginPath();c.arc(px,py,pr,0,TAU);c.fill();
   c.fillStyle=rgba(INK);c.beginPath();c.arc(px,py,pr*.55,0,TAU);c.fill();
   c.fillStyle="#fff";c.beginPath();c.arc(px-pr*.35,py-pr*.4,pr*.32,0,TAU);c.fill();
   if(s=="sparkle"||v.glint>.1){c.beginPath();c.arc(px+pr*.38,py+pr*.3,pr*.16,0,TAU);c.fill()}}
  // lids: top lid comes down; slant makes it cross (angry) or soft
  const lidY=-eh+(1-min(1,o))*2*eh,sl=(s=="angry"?.5:0)+v.lan,ls=s=="lid"?.45:1;
  const ly=lidY+(1-ls)*eh*1.2;c.fillStyle=rgba(this.cols().mid);
  c.beginPath();c.moveTo(-ew*1.2,-eh*1.3);c.lineTo(ew*1.2,-eh*1.3);c.lineTo(ew*1.2,ly+(s=="angry"||v.lan>.05?sd*-sl*ew*1.2:0));c.lineTo(-ew*1.2,ly+(s=="angry"||v.lan>.05?sd*sl*ew*1.2:0));c.fill();
  c.restore();
  c.strokeStyle=ink;c.lineWidth=.035*k;c.beginPath();c.ellipse(0,0,ew,eh,0,0,TAU);c.stroke()}
 drawMouth(c,k,ink,night){const v=this.v,T=this.T,w=v.mw*k*(this.lod>1?1.1:1),o=v.mo*k,cu=v.mc,wa=v.wav;
  const yb=x=>cu*.07*(1-x*x)-cu*.035+wa*.022*sin(x*7+T*7),up=[],lo=[];
  for(let i=0;i<=8;i++){const x=i/4-1;up.push([x*w/2,yb(x)-o*.15*(1-x*x)]);lo.push([x*w/2,yb(x)+o*.55*pow(1-x*x,.8)])}
  c.beginPath();up.forEach((p,i)=>i?c.lineTo(p[0],p[1]):c.moveTo(p[0],p[1]));for(let i=8;i>=0;i--)c.lineTo(lo[i][0],lo[i][1]);c.closePath();
  c.fillStyle=night?ink:"#3a0f24";c.strokeStyle=ink;c.lineWidth=(this.lod>1?.1:.055);c.lineJoin=c.lineCap="round";c.fill();
  if(o>.08&&!night){c.save();c.clip();c.fillStyle="#ff6f8e";c.beginPath();c.ellipse(0,lo[4][1],w*.32,o*.28,0,0,TAU);c.fill();c.restore()}c.stroke()}
 drawMoon(c){const L=this.lod,x=this.mx[0],y=this.my[0],z=this.mz,s=(L>1?.36:.27)*(1+.12*z),T=this.T,e=this.mEye;
  c.save();c.translate(x,y);const sq=1+cl(this.my[1]*.02,-.15,.15);c.scale(1/sq,sq);
  let gr=c.createRadialGradient(-s*.35,-s*.4,s*.1,0,0,s);gr.addColorStop(0,"#fffaf0");gr.addColorStop(1,rgba(mix([190,182,214],PAL.c3,.15)));
  c.fillStyle=gr;c.beginPath();c.arc(0,0,s,0,TAU);c.fill();
  if(L<2){c.fillStyle="rgba(120,110,150,.25)";c.beginPath();c.arc(s*.45,-s*.35,s*.2,0,TAU);c.arc(-s*.5,s*.4,s*.14,0,TAU);c.fill()}
  c.strokeStyle=c.fillStyle=rgba(INK);c.lineWidth=s*.13;c.lineCap="round";const lx=this.mx[1]*.004,ey=-s*.05;
  for(const sd of[-1,1]){const ex=sd*s*.34+cl(lx,-.05,.05);c.beginPath();
   if(e=="closed"||this.mYawn)c.arc(ex,ey-s*.08,s*.15,PI*.2,PI*.8);else if(e=="happy")c.arc(ex,ey+s*.08,s*.15,PI*1.2,PI*1.8);
   else if(e=="spiral"){c.arc(ex,ey,s*.13,T*9,T*9+4)}else{c.ellipse(ex,ey,s*.1,s*.14*(e=="sparkle"?1.2:1),0,0,TAU);c.fill();continue}c.stroke()}
  c.beginPath();if(this.mYawn)c.ellipse(0,s*.35,s*.12,s*.18,0,0,TAU);else c.arc(0,s*.22,s*.12,PI*.15,PI*.85);this.mYawn?c.fill():c.stroke();
  c.fillStyle="rgba(255,110,140,.4)";c.beginPath();c.ellipse(-s*.6,s*.2,s*.15,s*.08,0,0,TAU);c.ellipse(s*.6,s*.2,s*.15,s*.08,0,0,TAU);c.fill();
  c.restore()}
 drawFx(c,C,P){const T=this.T,m=this.mode,L=this.lod,k=L>1?1.5:1;
  // dizzy stars orbit the head
  if(m=="dizzy"){for(let i=0;i<3;i++){const a=T*4+i*TAU/3,x=P.ox+cos(a)*.95,y=P.oy-1.12+sin(a)*.2;star(c,x,y,(.13+.04*sin(a))*k,"#ffd86e",a)}}
  // spin smear arcs
  if(m=="spin"){c.strokeStyle="rgba(255,255,255,.35)";c.lineWidth=.05;c.lineCap="round";for(let i=0;i<3;i++){const a=T*14+i*2.1;c.beginPath();c.ellipse(P.ox,P.oy,1.45*P.sx,1.2,0,a,a+1.1);c.stroke()}}
  // anger mark
  if(this.v.red>.4&&L<2||m=="annoyed"&&L>1){const s=(.18+.03*sin(T*14))*k,x=P.ox+.78*P.sc,y=P.oy-.78*P.sc;c.save();c.translate(x,y);c.strokeStyle=rgba([255,70,70],cl(this.v.red*1.4));c.lineWidth=.07*k;c.lineCap="round";
   for(let i=0;i<4;i++){c.rotate(PI/2);c.beginPath();c.moveTo(s*.25,-s);c.quadraticCurveTo(s*.25,-s*.25,s,-s*.25);c.stroke()}c.restore()}
  // thinking dots
  if(this.st=="think"&&!m){for(let i=0;i<3;i++){const ph=(T*1.6-i*.25)%1.6;const a=cl(ph*3)*(1-sm(1.1,1.5,ph));c.fillStyle=rgba(WH,.9*a);c.beginPath();c.arc(P.ox+.95+i*.25,P.oy-1.15-i*.12,(.06+i*.02)*k,0,TAU);c.fill()}}
  for(const p of this.parts){if(p.age<=0)continue;const u=p.age/p.life,a=u<.15?u/.15:1-sm(.6,1,u),s=p.size*k*(L>1&&p.type!="conf"?1.3:1);
   c.save();c.globalAlpha=a;c.translate(p.x+P.ox*.0,p.y);c.rotate(p.type=="conf"||p.type=="spark"?p.rot:0);
   switch(p.type){
    case "z":c.strokeStyle="rgba(214,222,255,.9)";c.lineWidth=s*.22;c.lineJoin="round";c.beginPath();c.moveTo(-s*.5,-s*.5);c.lineTo(s*.5,-s*.5);c.lineTo(-s*.5,s*.5);c.lineTo(s*.5,s*.5);c.stroke();break;
    case "note":c.fillStyle=c.strokeStyle=rgba(mix(PAL.c3,WH,.3));c.lineWidth=s*.16;c.beginPath();c.ellipse(-s*.15,s*.4,s*.28,s*.2,-.4,0,TAU);c.fill();c.beginPath();c.moveTo(s*.1,s*.35);c.lineTo(s*.1,-s*.6);c.quadraticCurveTo(s*.3,-s*.2,s*.55,-s*.2);c.stroke();break;
    case "spark":star(c,0,0,s,"#fff",0);break;
    case "conf":c.fillStyle=rgba([PAL.c1,PAL.c3,mix(PAL.c2,WH,.4)][floor(p.c*3)]);c.fillRect(-s*.5,-s*.25,s,s*.5);break;
    case "steam":case "puff":c.fillStyle=p.type=="steam"?"rgba(255,235,235,.75)":"rgba(255,255,255,.6)";c.beginPath();c.arc(0,0,s*(.6+u),0,TAU);c.fill();break;
    case "heart":c.fillStyle="#ff6f91";c.beginPath();c.moveTo(0,s*.4);c.bezierCurveTo(-s*1.1,-s*.2,-s*.5,-s,0,-s*.4);c.bezierCurveTo(s*.5,-s,s*1.1,-s*.2,0,s*.4);c.fill();break;
    case "q":case "bang":{const pop=E.back(cl(p.age/.3));c.scale(pop,pop);c.fillStyle=p.type=="q"?"#bfe3ff":"#ffd35e";c.beginPath();c.arc(0,0,.26*k,0,TAU);c.fill();
     c.strokeStyle=c.fillStyle="#1e1028";c.lineWidth=.06*k;c.lineCap="round";c.beginPath();
     if(p.type=="q"){c.arc(0,-.05*k,.08*k,PI*1.1,PI*2.35);c.lineTo(0,.05*k);c.stroke()}else{c.moveTo(0,-.13*k);c.lineTo(0,.04*k);c.stroke()}
     c.beginPath();c.arc(0,.13*k,.035*k,0,TAU);c.fill();break}
   }c.restore()}}
}
function star(c,x,y,r,col,rot){c.save();c.translate(x,y);c.rotate(rot);c.fillStyle=col;c.beginPath();for(let i=0;i<8;i++){const rr=i%2?r*.38:r,a=i*PI/4;c.lineTo(cos(a)*rr,sin(a)*rr)}c.fill();c.restore()}
/** Headphones over the body while focusing (draw after draw(), same transform). */
export function drawPhones(c,ch){const P=ch.P,L=ch.lod;c.save();c.translate(P.ox,P.oy);c.rotate(P.roll||0);c.scale(P.sx*P.sc,P.sy*P.sc);
 c.lineCap="round";c.strokeStyle="#241c30";c.lineWidth=L>1?.3:.2;c.beginPath();c.arc(0,-.02,1.13,PI*1.13,PI*1.87);c.stroke();
 c.strokeStyle=rgba(mix(PAL.c3,WH,.45));c.lineWidth=L>1?.16:.1;c.beginPath();c.arc(0,-.02,1.13,PI*1.13,PI*1.87);c.stroke();
 c.strokeStyle="rgba(255,255,255,.5)";c.lineWidth=.035;c.beginPath();c.arc(0,-.07,1.13,PI*1.22,PI*1.5);c.stroke();
 for(const sd of[-1,1]){const g=c.createLinearGradient(0,-.3,0,.3);g.addColorStop(0,rgba(PAL.c3));g.addColorStop(1,rgba(PAL.c1));
  c.fillStyle=g;c.strokeStyle="#241c30";c.lineWidth=.07;c.beginPath();c.roundRect(sd*1.1-.18,-.3,.36,.58,.15);c.fill();c.stroke()}
 c.restore()}

