// Runs in the browser. draw(n) paints one frame of the trailer from the frame number alone,
// so separate pages can render different parts at the same time.
const W=1920,H=1080,ORANGE='#ff9826',INK='#10141d'
const canvas=document.createElement('canvas');canvas.width=W;canvas.height=H
const g=canvas.getContext('2d',{alpha:false})
const clamp=(x,a=0,b=1)=>Math.min(b,Math.max(a,x)),mix=(a,b,k)=>a+(b-a)*k
const ramp=(a,b,t)=>{const k=clamp((t-a)/(b-a));return k*k*(3-2*k)}
const out=k=>1-(1-clamp(k))**4
const spring=t=>t<=0?0:1-Math.exp(-9*t)*Math.cos(11*t)
const cache=new Map()
function picture(src){
 if(!cache.has(src)){
  if(cache.size>24)cache.delete(cache.keys().next().value)
  cache.set(src,(async()=>{const i=new Image();i.src=src;await i.decode();return i})())
 }
 return cache.get(src)
}
const font=(size,weight=700)=>`${weight} ${size}px "Noto Sans CJK JP","Noto Sans JP",sans-serif`
const round=(x,y,w,h,r)=>{g.beginPath();g.roundRect(x,y,w,h,r)}
function text(s,x,y,size,{color='#fff',weight=700,align='left',alpha=1,shadow=0}={}){
 g.save();g.globalAlpha*=alpha;g.font=font(size,weight);g.textAlign=align;g.fillStyle=color
 if(shadow){g.shadowColor='rgba(8,14,28,.55)';g.shadowBlur=shadow;g.shadowOffsetY=3}
 g.fillText(s,x,y);g.restore()
}

// Size and centre line of each recording. Example screens share one window.
const sizes={chat:[792,469],faces:[800,487],height:[732,478],pose:[770,491],palm:[956,516],dance:[842,494],hair:[830,463],deck:[805,460],camera:[850,483]}
const edge=1856
const grade='contrast(1.14) saturate(1.28) brightness(1.04)'
const source=(id,channel,f,folder=id)=>picture('/takes/'+folder+'/'+channel+'/'+DATA.takes[id][channel][f])
function pointer(take,f){
 const pts=[[-20,take.width*.25,take.height*.65,false],...take.pointer]
 let i=0
 while(i+1<pts.length&&pts[i+1][0]<=f)i++
 const a=pts[i],b=pts[i+1]
 if(!b)return a.slice(1)
 const from=a[3]?a[0]:Math.max(a[0],b[0]-15)
 const k=clamp((f-from)/Math.max(.1,b[0]-from)),e=b[0]-from>5?k*k*(3-2*k):k
 return [mix(a[1],b[1],e),mix(a[2],b[2],e),a[3]]
}
function rect(id){
 const take=DATA.takes[id],[w,cy]=sizes[id]??[1038,535],h=take.height*w/take.width
 return [edge-w,cy-h/2,w,h]
}
function paintUI(id,img,x,y,w,h){
 const [l,t,u,v]=DATA.takes[id].bounds
 g.drawImage(img,l*img.width,t*img.height,u*img.width,v*img.height,x,y,w,h)
}
function clickCursor(take,f,x,y,scale){
 const [px,py,down]=pointer(take,f)
 g.save()
 for(const [type,t] of take.sounds){
  const age=(f-t*DATA.fps)/14
  if(type!=='click'||age<0||age>=1)continue
  const [u,v]=pointer(take,t*DATA.fps)
  g.beginPath();g.arc(x+u*scale,y+v*scale,14+40*out(age),0,7)
  g.strokeStyle=ORANGE;g.globalAlpha=1-age;g.lineWidth=6;g.stroke()
 }
 if(take===DATA.takes.camera){
  // Zoom is sent on release. Mark that instant on the recorded control.
  const age=(f-DATA.zoomEnd*DATA.fps)/12
  if(age>=0&&age<1){
   const [u,v]=pointer(take,DATA.zoomEnd*DATA.fps)
   g.beginPath();g.arc(x+u*scale,y+v*scale,12+33*out(age),0,7)
   g.strokeStyle='#fff';g.globalAlpha=1-age;g.lineWidth=5;g.stroke()
  }
 }
 g.translate(x+px*scale,y+py*scale)
 g.globalAlpha=1
 const z=down?.88:1
 g.scale(z,z)
 const arrow=new Path2D('M0 0 L5 41 L16 31 L24 49 L34 44 L24 27 L40 24 Z')
 g.lineJoin='round';g.shadowColor='rgba(0,0,0,.55)';g.shadowBlur=10
 g.strokeStyle='#0a0d14';g.lineWidth=7;g.stroke(arrow);g.shadowBlur=0
 g.fillStyle=down?ORANGE:'#fff';g.fill(arrow);g.restore()
}
// A neutral, empty view of the location stays behind the UI demonstrations.
// All moving detail comes from the current VRCQ image.
let backdrop
async function exampleBackground(){
 if(!backdrop){
  const photo=await source('credits','world',0,'cafe')
  backdrop=document.createElement('canvas')
  backdrop.width=W;backdrop.height=H
  const ctx=backdrop.getContext('2d')
  ctx.filter='blur(15px) saturate(1.16)'
  ctx.drawImage(photo,-55,-50,W+110,H+100)
  ctx.filter='none'
  const shade=ctx.createLinearGradient(0,0,0,H)
  shade.addColorStop(0,'rgba(7,15,29,.52)')
  shade.addColorStop(.65,'rgba(7,15,29,.75)')
  shade.addColorStop(1,'rgba(7,15,29,.94)')
  ctx.fillStyle=shade;ctx.fillRect(0,0,W,H)
 }
 g.drawImage(backdrop,0,0)
}
function detailView(take,img,f){
 const [label,u,v,du,dv]=take.details[take.ui[f]]
 const [l,t,sw,sh]=take.bounds,sx=sw*img.width/take.width,sy=sh*img.height/take.height
 const scale=Math.min(3.5,661/du,409/dv),w=du*scale,h=dv*scale
 const top=-h/2
 const click=take.sounds.findLast(([kind,time])=>kind==='click'&&time*DATA.fps<=f)
 const age=click?(f-click[1]*DATA.fps)/DATA.fps:1
 const pulse=1-ramp(.04,.45,age)
 g.save()
 g.translate(408,482+28*(1-out(f/11)))
 g.globalAlpha=ramp(0,6,f)
 const z=.97+.03*out(f/11)+.012*pulse+.012*ramp(0,115,f)
 g.scale(z,z)
 // Keep the pointer on the full window. The enlarged inset reveals the response.
 g.font=font(36)
 const x=-g.measureText(label).width/2-28,y=top-68
 g.strokeStyle='#ffae4d';g.lineWidth=4.5;g.lineCap='round'
 g.beginPath();g.arc(x-7,y-4,14,0,Math.PI*2);g.moveTo(x+3,y+6);g.lineTo(x+15,y+18);g.stroke()
 text(label,x+36,y+13,36,{shadow:14})
 round(-w/2,top,w,h,19)
 g.save()
 g.shadowColor='rgba(4,8,18,.68)';g.shadowBlur=44;g.shadowOffsetY=15
 g.fillStyle=INK;g.fill();g.restore()
 g.save();g.clip();g.imageSmoothingQuality='high'
 g.drawImage(img,l*img.width+u*sx,t*img.height+v*sy,du*sx,dv*sy,-w/2,top,w,h)
 g.restore()
 g.strokeStyle='rgba(255,255,255,.35)';g.lineWidth=2;g.stroke()
 if(pulse){g.strokeStyle=ORANGE;g.globalAlpha*=pulse;g.lineWidth=4;g.stroke()}
 g.restore()
}
async function drawWindow(id,f){
 const take=DATA.takes[id],[x,y,w,h]=rect(id)
 const focus=id==='dance'?1-ramp(1.04,1.74,f/DATA.fps):0
 const inset=focus*117
 // Hold a clean frame until the pointer leaves the sidebar tooltip.
 const img=await source(id,'ui',id==='chat'?Math.max(f,12):f)
 if(take.details)detailView(take,img,f)
 g.save();g.translate(inset,0)
 g.save();g.shadowColor='rgba(4,8,18,.56)';g.shadowBlur=58;g.shadowOffsetY=22
 g.fillStyle='#171b26';round(x,y,w-inset,h,19);g.fill();g.restore()
 g.save();round(x,y,w-inset,h,19);g.clip();g.imageSmoothingQuality='high'
 // Start on the preset list and pull back to show the moving figure.
 const zoom=1+1.675*focus,dy=h*.491*(zoom-1)
 paintUI(id,img,x,y-dy,w*zoom,h*zoom)
 g.restore()
 g.strokeStyle='rgba(255,255,255,.32)';g.lineWidth=2;round(x,y,w-inset,h,19);g.stroke()
 clickCursor(take,f,x,y-dy,w*zoom/take.width)
 g.restore()
}
function rising(line,x,y,px,t){
 g.font=font(px,900)
 for(const [i,c] of [...line].entries()){
  const k=out((t-i*.026)/.4)
  text(c,x,y+(1-k)*px*.58,px,{weight:900,alpha:clamp(k*1.3),shadow:20})
  x+=g.measureText(c).width
 }
}
function caption(shot,t){
 const {page,parent,example,id,unity}=shot
 let {action,note}=shot
 const age=t*DATA.fps
 const opacity=ramp(0,.21,t)*(1-ramp(shot.frames-5,shot.frames,age))
 if(id==='camera'&&t>DATA.shutter+.1)return
 if(id==='camera'&&t>=DATA.zoomStart-.3)
  action=t<DATA.zoomEnd+.35?'スライダーを離してズームを反映':'撮影ボタンで写真を保存'
 if(id==='wardrobe'&&t>=DATA.takes[id].reloadAt){
  action='ホットリロードをオンにする'
  note='Windows 版の更新を検知して自動で再読み込み'
 }
 const shade=g.createLinearGradient(0,unity?710:625,0,H)
 shade.addColorStop(0,'rgba(7,14,24,0)');shade.addColorStop(.55,'rgba(7,14,24,.76)');shade.addColorStop(1,'rgba(7,14,24,.94)')
 g.fillStyle=shade;g.fillRect(0,625,W,H-625)
 g.save()
 g.globalAlpha=opacity
 const x=74,y=(note?856:893)+25*(1-out(t/.31))
 let tx=x
 if(parent){
  text(parent,x,y-5,36,{color:'#ffb356',weight:900})
  g.font=font(36,900);tx+=g.measureText(parent).width+26
  g.beginPath();g.moveTo(tx,y-37);g.lineTo(tx+10,y-25);g.lineTo(tx,y-13)
  g.lineWidth=4;g.strokeStyle='#ffb356';g.lineCap='round';g.stroke()
  tx+=38
 }
 text(page,tx,y,69,{weight:900,shadow:14})
 g.font=font(41)
 const space=example?710:855
 const size=Math.min(41,Math.floor(41*space/g.measureText(action).width))
 text(action,x,y+82,size,{shadow:8,alpha:ramp(.08,.32,t)})
 if(note)text(note,x+1,y+146,27,{color:'#e5ebef',weight:500,alpha:ramp(.2,.43,t)})
 if(example||unity){
  const w=unity?198:147,left=unity?edge-w:249
  round(left,48,w,62,16);g.fillStyle='rgba(12,20,32,.86)';g.fill()
  text(unity?'Unity 収録':'操作例',left+w/2,91,31,{align:'center'})
 }
 g.restore()
}
function badge(alpha){
 g.save();g.globalAlpha=alpha
 round(54,48,180,62,16);g.fillStyle=ORANGE;g.fill()
 g.drawImage(DATA.mark,67,57,44,44);text('VRCQ',120,93,38,{color:INK,weight:900})
 g.restore()
}

async function filming(shot,f,t){
 const {id,world,unity}=shot
 const img=await source(id,'world',f,world)
 const push=ramp(0,6,t)
 let z=1,dx=0,dy=0
 // Crop the camera controls out of the chat take. The typing and text are in the footage.
 if(id==='chat'){z=1.8+.1*ramp(2.6,4,t);dx=.34*z-.305;dy=.32*z-.084}
 if(id==='faces'){z=1.36+.1*push;dx=.445*z-.286;dy=.37*z-.357}
 if(id==='palm'){z=1.08+.04*push;dx=.04;dy=.069}
 if(id==='hair'){z=1.1+.035*push;dx=.303*z-.267;dy=.165*z-.087}
 if(unity){z=.79;dx=.105}
 if(id==='pose'){
  const k=ramp(3.15,4.16,t)
  z=1.03+.42*k;dx=0;dy=.03+.135*k
 }
 if(id==='dance'){z=1.24-.1*push;dx=.01;dy=.08}
 if(id==='height'){z=1.04;dx=.034;dy=.025}
 if(id==='camera'){z=.8;dx=.134}
 g.save()
 g.fillStyle=INK;g.fillRect(0,0,W,H)
 g.filter=unity?'none':grade
 g.drawImage(img,-dx*W,-dy*H,W*z,H*z)
 g.restore()
 if(id==='camera'||unity){
  const bottom=unity?740:670
  const bg=g.createLinearGradient(970,0,unity?1300:1260,0)
  bg.addColorStop(0,'rgba(16,20,29,0)');bg.addColorStop(1,INK)
  g.fillStyle=bg;g.fillRect(970,0,W-970,H)
  const floor=g.createLinearGradient(0,bottom,0,unity?850:852)
  floor.addColorStop(0,'rgba(16,20,29,0)');floor.addColorStop(1,INK)
  g.fillStyle=floor;g.fillRect(0,bottom,W,H-bottom)
 }
}
function wordmark(x,y,scale){
 g.save();g.translate(x,y);g.scale(scale,scale)
 round(-382,-128,764,236,44);g.fillStyle=ORANGE;g.fill()
 g.drawImage(DATA.mark,-338,-96,172,172)
 text('VRCQ',-140,70,168,{color:INK,weight:900})
 g.restore()
}
function intro(t){
 g.save();g.globalAlpha=ramp(.08,.6,t)*(1-ramp(3.71,4.1,t))
 const bg=g.createLinearGradient(760,0,W,0)
 bg.addColorStop(0,'rgba(4,14,30,0)');bg.addColorStop(.55,'rgba(4,14,30,.58)');bg.addColorStop(1,'rgba(4,14,30,.74)')
 g.fillStyle=bg;g.fillRect(760,0,W-760,H)
 wordmark(1434,462,.77+.13*spring(t-.11))
 rising('VRChat を、もっと便利に。',1054,673,57,t-.49)
 g.restore()
}
async function printPhoto(t){
 const age=t-DATA.shutter-.12
 if(age<0)return
 const photo=await picture('/'+DATA.photo)
 const k=out(age/.46),a=ramp(0,.18,age)
 g.save()
 g.fillStyle=`rgba(12,16,26,${.79*a})`;g.fillRect(0,0,W,H)
 g.translate(W/2,540-(1-k)*75);g.rotate(mix(-.072,-.018,k))
 const z=.83+.17*k+.017*age;g.scale(z,z);g.globalAlpha=a
 g.shadowColor='rgba(3,8,24,.55)';g.shadowBlur=62;g.shadowOffsetY=27
 g.fillStyle='#fffdf9';g.fillRect(-697,-444,1394,888);g.shadowColor='transparent'
 g.save();g.filter=grade;g.drawImage(photo,-672,-419,1344,756);g.restore()
 text('Café Floréal',-666,407,45,{color:'#222940',weight:900})
 text('VRChat  /  VRCQ',666,404,29,{color:'#616672',align:'right'})
 g.restore()
 if(age<.32){g.fillStyle=`rgba(255,255,255,${(1-age/.32)**2})`;g.fillRect(0,0,W,H)}
}
function credits(t){
 g.fillStyle='rgba(6,12,22,.78)';g.fillRect(0,0,W,H)
 g.save();g.globalAlpha=ramp(.03,.46,t);g.translate(0,24*(1-out(t/.47)))
 wordmark(419,437,.70)
 text('Windows 10 / 11（64 ビット）',419,617,34,{weight:700,align:'center'})
 text('デスクトップ・VR 対応',419,681,34,{weight:700,align:'center'})
 g.fillStyle='rgba(255,255,255,.22)';g.fillRect(790,156,2,691)
 text('クレジット',892,205,52,{weight:900})
 const rows=[
  ['撮影ワールド','Café Floréal','澤村さん'],
  ['アバター','Lapwing','©kuji'],
  ['販売元','久（BOOTH）','kujishift.booth.pm'],
  ['撮影・操作','VRChat','VRCQ / VRCQ for Unity'],
  ['専用ギミック','lastnote','Unity 収録'],
  ['BGM','Bright Side Street','WSOS'],
  ['操作音','Interface Sounds','Kenney'],
  ['シャッター音','Camera Shutter','phatcorns']
 ]
 for(const [i,[role,work,creator]] of rows.entries()){
  const y=293+i*70
  text(role,892,y,30,{weight:700,color:'#ffb356'})
  text(work,1140,y,34,{weight:700})
  text(creator,1790,y,28,{weight:500,align:'right',color:'#f1f3f8'})
 }
 text('BGM・効果音はすべて CC0 1.0 の音源を使用',892,861,27,{weight:500,color:'#d7dfe8'})
 text('VRCQ は VRChat Inc. とは無関係の非公式ツールです',W/2,1000,26,{align:'center',weight:500,alpha:.92})
 g.restore()
}
async function draw(n){
 const s=DATA.shots.findLast(shot=>shot.start<=n),f=n-s.start,t=f/DATA.fps,id=s.id
 if(s.example)await exampleBackground()
 else await filming(s,f,t)
 if(id==='open')intro(t)
 else if(id==='credits')credits(t)
 else if(id==='end')badge(1-ramp(2,2.8,t))
 else{
  caption(s,t)
  badge(1)
  await drawWindow(id,f)
  if(id==='camera')await printPhoto(t)
 }
 const dark=Math.max(0,1-n/10,1-(DATA.total-1-n)/15)
 if(dark){g.fillStyle=`rgba(6,9,16,${dark})`;g.fillRect(0,0,W,H)}
 return canvas.toDataURL('image/jpeg',.96).slice(23)
}
