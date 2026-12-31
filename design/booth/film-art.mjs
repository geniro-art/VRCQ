// Draw only the titles, captions and pointer. Live footage stays in the
// video pipeline, including the small return feed inside the Camera panel.
import fs from 'node:fs'
import {C} from './art.mjs'
import {scenes} from './scenes.mjs'
import {places,work} from './record.mjs'

export async function artwork(browser){
 const page=await browser.newPage()
 const logo='data:image/svg+xml;base64,'+fs.readFileSync('docs/images/icon.svg','base64')
 const layers=await page.evaluate(async({logo,C,scenes,destination})=>{
  const output={}
  const mark=new Image()
  mark.src=logo
  await mark.decode()
  const ink='#131924',orange=C.orange,white='#fff'
  const canvas=document.createElement('canvas'),g=canvas.getContext('2d')
  function size(w,h){canvas.width=w;canvas.height=h}
  function save(name,jpeg=false){
   output[name+(jpeg?'.jpg':'.png')]=canvas.toDataURL(jpeg?'image/jpeg':'image/png',.99).split(',')[1]
  }
  function label(text,x,y,size,color=white,weight=900,max=1120){
   g.font=`${weight} ${size}px "Noto Sans CJK JP","Noto Sans JP",sans-serif`
   g.fillStyle=color
   g.fillText(text,x,y,max)
  }
  function box(x,y,w,h,r,fill){
   g.fillStyle=fill;g.beginPath();g.roundRect(x,y,w,h,r);g.fill()
  }
  function logoAt(x,y,w){
   g.drawImage(mark,x,y,w,w)
   label('VRCQ',x+w*1.15,y+w*.81,w*.95,ink)
  }
  for(const [i,{id,title,section,note}] of scenes.entries()){
   size(1200,1080)
   const gradient=g.createLinearGradient(0,730,0,1080)
   gradient.addColorStop(0,'#0a0d1500');gradient.addColorStop(.43,'#0a0d15a8');gradient.addColorStop(1,'#0a0d15f7')
   box(0,730,1200,350,0,gradient)
   box(40,40,178,60,14,orange)
   logoAt(54,48,43)
   box(230,40,233,60,14,'#111828dd')
   label('Unity 再現映像',251,80,26,white,700)
   if(section){
    box(51,858,67,45,9,orange)
    label(String(i).padStart(2,'0'),65,891,30,ink)
    label(section,138,892,33)
    label(title,48,981,62)
    label(note,52,1040,30,'#f7faff',600,1096)
   }else{
    label(id==='intro'?'VRChat のすぐ横で。':'次の一枚を、みんなで。',50,966,67)
    label(id==='intro'?'アバター操作  /  撮影  /  フレンド  /  ワールド':'VRCQ   ・   Windows 10 / 11   64 bit',53,1039,34,white,700)
   }
   if(id==='bloom'||id==='garden'){
    box(1007,775,140,100,20,ink);box(1015,781,124,80,14,orange)
    label(id==='bloom'?'F8':'F9',1042,842,53,ink)
   }
   if(id==='camera'||id==='side'){
    for(const x of [56,1144])for(const y of [155,779]){
     const sx=x<600?1:-1,sy=y<500?1:-1
     g.beginPath();g.moveTo(x+sx*48,y);g.lineTo(x,y);g.lineTo(x,y+sy*48)
     g.lineWidth=4;g.strokeStyle='#ffffffe0';g.stroke()
    }
   }
   box(1193,0,7,1080,0,ink)
   save(id)
  }
  for(const id of ['intro','end']){
   size(720,1080)
   box(0,0,720,1080,0,orange)
   logoAt(55,83,150)
   if(id==='intro'){
    box(56,303,350,74,14,ink)
    label('機能紹介  /  操作デモ',79,353,32,white)
    label('いつもの',46,537,106,ink)
    label('VRChat を',48,669,105,ink)
    label('もっと手軽に。',48,803,97,ink,900,652)
    box(54,886,609,4,0,ink)
    label('デスクトップ  ＋  VR モード対応',56,967,37,ink,900,615)
   }else{
    label('使い始めるには',48,350,66,ink)
    const row=(i,y,title,lines)=>{
     box(54,y-45,54,55,12,ink);label(i,70,y-4,34,orange)
     label(title,130,y,39,ink,900,542)
     lines.forEach((line,k)=>label(line,130,y+54+k*42,28,ink,700,536))
    }
    row('1',455,'VRChat で OSC をオン',['オプション → OSC → Enabled'])
    row('2',615,'アバターに機能を追加',['ポーズ・Expression・ShapeKey の','機能の利用には VRCQ for Unity が必要です'])
    row('3',818,'アカウントを連携',['着替え・ユーザー・フレンド・ワールド'])
    box(54,954,609,3,0,ink)
    label('VRChat Inc. とは無関係の非公式ツールです',54,1016,28,ink,700,612)
   }
   save(id+'-panel',true)
  }
  size(1200,1080)
  box(386,142,428,97,27,'#102733ed')
  label('一緒に撮ろう！',454,207,42)
  g.fillStyle='#102733ed';g.beginPath();g.moveTo(578,239);g.lineTo(621,239);g.lineTo(600,261);g.fill()
  save('message')
  size(1200,1080)
  box(850,147,269,90,22,'#102733ed')
  label('Z z z',872,206,35,'#75f5fa')
  label('離席中',973,205,34)
  save('away')
  size(1200,1080)
  box(42,124,456,78,20,'#102733ef')
  label(destination+'への招待',95,175,34)
  save('invite')
  for(const down of [false,true]){
   size(100,100)
   box(11,11,60,60,30,down?'#ff982678':'#ff982635')
   if(down){g.strokeStyle=orange;g.lineWidth=4;g.stroke()}
   const path=new Path2D('M41 41 L46 82 L57 72 L65 90 L75 85 L65 68 L81 65 Z')
   g.lineJoin='round';g.strokeStyle='#090b10';g.lineWidth=6;g.stroke(path)
   g.fillStyle=down?orange:white;g.fill(path)
   save(down?'pressed':'pointer')
  }
  return output
 },{logo,C,scenes,destination:places[1].name})
 fs.mkdirSync(work+'/art',{recursive:true})
 for(const [name,data] of Object.entries(layers))fs.writeFileSync(work+'/art/'+name,Buffer.from(data,'base64'))
 await page.close()
}
