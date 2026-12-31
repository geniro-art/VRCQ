// Use the recorded VRChat takes, the local preview and the Unity editor.
import fs from 'node:fs'
import {relative,sep} from 'node:path'
import {execFileSync} from 'node:child_process'
import {withPreview} from '../../tools/preview.ts'
import {C,text,symbols,icon,frame,tag,arrow,keycap} from './art.mjs'
import {preview,openApp,requirement,gimmick} from './demo.mjs'
import {mark as logo,still} from './stills.mjs'
import {squareCover} from './thumbnail.mjs'
import {work} from './promo-shots.mjs'

const review='build/work/booth'

const heading=(name,title,sub,size=38)=>`${icon(name,122,132,128,C.ink,2.4)}${text(214,144,92,title)}${text(216,212,size,sub,{weight:size>38?900:700})}${logo(1112,64,112)}`
// What a page needs first, under the heading; the page's content moves down to make room.
const needs=(title,line,content)=>`<rect x="56" y="250" width="1168" height="112" rx="16" fill="#fff" stroke="#000" stroke-width="12"/>
 <path d="M130 270 176 344H84Z" fill="${C.orange}" stroke="#000" stroke-width="10" stroke-linejoin="round"/><path d="M130 294v22" stroke="#000" stroke-width="9" stroke-linecap="round"/><circle cx="130" cy="331" r="5.500"/>
 ${text(204,307,50,title)}${text(206,346,28,line,{weight:700})}<g transform="translate(0 124)">${content}</g>`
const needsUnity=content=>needs('VRCQ for Unity が必要です','Unity で入れて、ビルドしたアバターで使えます',content)
const image=(src,x,y,w,h)=>`<image href="${src}" x="${x}" y="${y}" width="${w}" height="${h}" preserveAspectRatio="xMidYMin slice"/>`
const panel=(x,y,w,h,src,extra='')=>frame([[x,y],[x+w,y],[x+w,y+h],[x,y+h]],'#16191d',image(src,x,y,w,h)+extra)
const editor=()=>'data:image/png;base64,'+fs.readFileSync(review+'/unity/editor.png','base64')
const panelShot=(id,n,rect,view,channel='world',extra='')=>{
 const [x,y,w,h]=rect
 return frame([[x,y],[x+w,y],[x+w,y+h],[x,y+h]],'#171b26',still(id,n,rect,view,channel)+extra)
}
const wear=(i,rect)=>still('wardrobe',145,rect,[207+i*156.5,93,134,100],'ui')
function connect(shots){
 const card=(x,w,title,line,art)=>frame([[x,810],[x+w,810],[x+w,1224],[x,1224]],C.white,art+text(x+w/2,1130,42,title,{anchor:'middle'})+text(x+w/2,1180,27,line,{anchor:'middle',weight:700}))
 return heading('link','VRChat とつながる','いつもの VRChat の横で開く、Windows ソフトです')+
 frame([[56,270],[1224,270],[1224,786],[56,786]],C.sky,
  panel(92,306,420,216,shots.chat)+panel(92,522,420,228,shots.vr)+
  panelShot('chat',139,[768,306,420,444],[369,272,554,586],'world',tag(787,667,'VRChat','globe',32))+
  icon('link',640,500,150,C.white,3)+text(640,640,38,'自動で接続',{anchor:'middle'}))+
 card(56,373,'PC でも VR でも','どちらの遊び方でも使える',icon('desktop',162,944,130,C.ink,2)+
  `<g fill="none" stroke="${C.orange}" stroke-width="11" stroke-linejoin="round" stroke-linecap="round"><path d="M262 906h118q14 0 14 14v52q0 14-14 14h-30l-14-18h-30l-14 18h-30q-14 0-14-14v-52q0-14 14-14ZM274 906q0-34 47-34t47 34"/></g>`)+
 card(453,374,'着替えても OK','今のアバターに自動で対応',wear(0,[453,810,186,256])+wear(1,[641,810,186,256])+'<path d="M640 810v256M453 1066h374" stroke="#000" stroke-width="10"/>'+arrow(604,1010,676,1010,C.orange,16))+
 card(851,373,'画面を並べて','撮影しながらポーズを調整',
  [['heart','フレンド'],['globe','ワールド'],['shirt','着替え'],['camera','カメラ'],['pose','ポーズ'],['eye','目線']].map(([name,label],i)=>{
   const x=918+i%3*120,y=876+(i>2)*118
   return icon(name,x,y,62,i%2?C.orange:C.ink,2.2)+text(x,y+60,25,label,{anchor:'middle',weight:700})}).join(''))
}

function pose(){
 return heading('pose','3D ポーズ編集','手足をドラッグして、指先や目線まで調整',42)+
  panelShot('pose',151,[56,264,572,808],[7,71,503,711],'ui')+
  panelShot('pose',151,[652,264,572,454],[20,115,785,623],'world',tag(824,638,'VRChat','avatar',32))+
  arrow(584,552,692,552,C.orange,20)+
  panelShot('palm',130,[652,742,286,330],[96,121,291,336],'ui')+
  panelShot('palm',130,[938,742,286,330],[213,100,579,668])+
  tag(684,996,'指の関節','hand',32)+
  frame([[56,1096],[1224,1096],[1224,1224],[56,1224]],C.white,
   icon('box',126,1160,78,C.ink,2.4)+
   text(200,1154,40,requirement)+
   text(202,1200,30,'Runtime Pose で、動かす部位と見える相手を選んでビルドします',{weight:700}))
}

function camera(shots){
 const row=(x,label,name,draw)=>frame([[x,885],[x+572,885],[x+572,1100],[x,1100]],C.sky,[0,1,2].map(k=>
  draw(k,[x+k*190.7,885,191,215])+(k?`<path d="M${x+k*190.7} 885v215" stroke="#000" stroke-width="10"/>`:'')).join('')+tag(x+16,1036,label,name,28))
 const finder='<path d="M92 372v-66h66M686 306h66M752 306v66M752 759v66h-66M158 825H92v-66" fill="none" stroke="#fff" stroke-width="8"/>'
 const photo='data:image/png;base64,'+fs.readFileSync(work+'/takes/camera/photo.png','base64')
 return heading('camera','カメラと表情','プレビューを見ながら Expression Menu を操作',39)+needsUnity(
 frame([[56,270],[788,270],[788,861],[56,861]],C.sky,image(photo,56,270,732,591)+finder+tag(112,742,'VRChat で撮影','camera',34))+
 frame([[812,270],[1224,270],[1224,861],[812,861]],'#16191d',image(shots.menu,812,270,412,591))+
 row(56,'表情','face',(i,rect)=>still('faces',[3,48,156][i],rect,[601,184,513,577]))+
 row(652,'衣装・髪','shirt',wear))
}

// Runtime ShapeKey and Runtime Object share the same setup and visibility choices.
function runtime(unity,controls,demo){
 const bar=(x,label,name)=>`<rect x="${x}" y="530" width="572" height="68"/>${icon(name,x+44,563,40,C.orange,2.4)}${text(x+78,576,34,label,{fill:C.white,weight:700})}`
 const who=(x,name,title,line)=>`<rect x="${x-6}" y="1006" width="584" height="94" rx="16"/>${icon(name,x+80,1053,64,C.orange,2.2)}${text(x+144,1048,38,title,{fill:C.white})}${text(x+145,1085,28,line,{fill:C.white,weight:700})}`
 return frame([[56,270],[628,270],[628,598],[56,598]],'#383838',image(unity,62,276,560,254)+bar(56,'Unity で選んでビルド','box'))+
  controls(bar)+demo+
  who(56,'avatar','Local','自分だけに見える')+who(652,'globe','Global','他の人にも見える')
}

function shapes(shots){
 const bangs=(x,n,label)=>panelShot('hair',n,[x,622,572,362],[41,122,1090,690],'world',tag(x+15,643,label,'',29))
 return heading('sliders','Runtime ShapeKey','前髪の表示をスライダーで調整',42)+needsUnity(
  runtime(shots.shapes,
   bar=>panelShot('hair',78,[652,270,572,328],[45,30,473,271],'ui',bar(652,'VRCQ で動かす','sliders')),
   bangs(56,4,'0%')+bangs(652,78,'100%')+arrow(595,806,685,806,C.orange,17)))
}

function objects(shots){
 const hat=(x,n,label,on)=>frame([[x,622],[x+572,622],[x+572,984],[x,984]],'#14151c',
  text(x+32,689,45,label,{fill:C.white})+
  text(x+532,689,45,on?'ON':'OFF',{fill:on?C.orange:C.white,anchor:'end'})+
  still('objects',n,[x,718,572,266],[191,46,280,130],'ui'))
 return heading('layers','Object','服や小物の表示をクリックで切り替え',42)+
  needsUnity(
   runtime(shots.objects,
    bar=>panelShot('objects',48,[652,270,572,328],[0,39,480,275],'ui',bar(652,'VRCQ で切り替え','layers')),
    hat(56,0,'帽子を非表示',false)+hat(652,48,'帽子を表示',true)+arrow(595,922,685,922,C.orange,15)))
}

// A photograph of lastnote, from its own repository, with the key that starts it.
const flower=(x,y,w,h,name,key,align='xMidYMid')=>{
 const shot=name==='bloom'?still('deck',115,[x,y,w,h],[323,71,1131,797]):
  `<image href="data:image/jpeg;base64,${fs.readFileSync(`${process.env.LASTNOTE_SHOTS??'../lastnote/src/docs/guide/images'}/${name}.jpg`,'base64')}" x="${x}" y="${y}" width="${w}" height="${h}" preserveAspectRatio="${align} slice"/>`
 return shot+keycap(x+22,y+20,key,{w:92,h:78,on:true,size:42})
}

function gimmicks(shots){
 const cell=(x,y,name,key,label,align)=>frame([[x,y],[x+572,y],[x+572,y+403],[x,y+403]],'#1c1d20',flower(x,y,572,403,name,key,align)+tag(x+18,y+325,label,'bolt',34))
 return heading('bolt','専用ギミック','キーやマウスでギミックを直接操作')+needs('対応ギミックが必要です','使用例　lastnote（Unity で撮影）',
 frame([[56,270],[628,270],[628,673],[56,673]],'#16191d',image(shots.gimmicks,56,270,572,403))+
 cell(652,270,'bloom','F8','一輪')+cell(56,697,'garden','F9','花園')+cell(652,697,'rain','F10','花の雨'))
}

function social(){
 const caption=(y,title,line,name)=>icon(name,96,y-13,61,C.ink,2.2)+text(148,y,49,title)+text(445,y-2,31,line,{weight:700})
 return heading('globe','着替えとワールド','VRChat アカウントを連携して使う機能です')+
  caption(312,'着替え','着たいアバターを一覧から選択','shirt')+
  panelShot('wardrobe',145,[56,340,1168,345],[194,80,476,141],'ui')+
  panelShot('wardrobe',145,[56,708,338,76],[195,48,130,29],'ui')+
  text(426,755,28,'着用中のアバターの Windows 版を更新すると自動で再読み込み',{weight:700})+
  caption(850,'ワールド','場所と公開範囲を選んで部屋を作成','globe')+
  panelShot('worlds',0,[56,880,1168,344],[194,47,476,140],'ui')
}

const step=(x,y,n,scale=1)=>`<circle cx="${x}" cy="${y}" r="${40*scale}"/>${text(x,y+18*scale,50*scale,n,{anchor:'middle',fill:C.orange})}`

function start(){
 const guide=fs.readFileSync('ui/osc-guide.svg','utf8').replace('<svg ','<svg color="#fff" x="96" y="640" width="1088" height="305" ')
 return heading('go','はじめかた','最初に 1 回だけ、VRChat の OSC をオンにします')+
 frame([[56,270],[1224,270],[1224,510],[56,510]],C.white,step(116,330,1)+logo(220,318,150)+icon('install',470,392,130,C.ink,2.3)+text(590,384,52,'インストーラーを実行')+text(592,440,34,'Windows 10 / 11（64 ビット）',{weight:700}))+
 frame([[56,534],[1224,534],[1224,970],[56,970]],'#10292c',step(116,594,2).replace('<circle','<circle stroke="#fff" stroke-width="5"')+text(180,608,42,'Options → OSC → Enabled',{fill:C.white})+
  keycap(846,564,'R',{w:58,h:54,size:32})+text(920,602,29,'VRはメニュー長押し',{fill:C.white,weight:700})+guide)+
 frame([[56,994],[1224,994],[1224,1160],[56,1160]],C.sky,step(116,1077,3)+logo(210,1022,112)+icon('link',400,1077,92,C.white,3)+text(480,1096,54,'VRChat')+icon('check',1146,1077,84,C.white,3.4)+text(710,1092,42,'自動でつながる'))+
 text(640,1222,30,'VRChat Inc. とは無関係の非公式ツールです',{anchor:'middle',weight:700})
}

// ALCOM 1.1.10 with a sample project, and the Unity editor. Crops are in the picture's own pixels.
function unity(){
 const alcom=name=>'data:image/png;base64,'+fs.readFileSync(`design/booth/alcom/${name}.png`,'base64')
 const crop=(src,[x,y,w,h],[cx,cy,cw,ch],marks)=>`<svg x="${x}" y="${y}" width="${w}" height="${h}" viewBox="${cx} ${cy} ${cw} ${ch}" preserveAspectRatio="xMidYMin slice"><image href="${src}"/>${marks}</svg>`
 const ring=(x,y,w,h,line)=>`<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${line*2.500}" fill="none" stroke="${C.orange}" stroke-width="${line}"/>`
 const side=(y,n,[a,b],note,fill,art)=>frame([[56,y],[1224,y],[1224,y+300],[56,y+300]],fill,step(116,y+62,n)+text(82,y+168,46,a)+text(82,y+224,46,b)+text(84,y+268,28,note,{weight:700})+
  art+`<path d="M464 ${y}v300" stroke="#000" stroke-width="10"/>`)
 return heading('box','VRCQ for Unity','ポーズ・表情・ShapeKey・Object を設定する無料パッケージ',34)+
 side(262,1,['配布ページから','ALCOM に追加'],'VCC でも使えます',C.white,crop(alcom('add'),[469,268,749,288],[0,0,1340,515],ring(946,323,372,104,11)))+
 frame([[56,586],[1224,586],[1224,886],[56,886]],C.white,step(116,628,2,.8)+text(166,644,42,'プロジェクトの「管理」で検索して ＋ を押す')+'<path d="M56 670H1224" stroke="#000" stroke-width="10"/>'+
  crop(alcom('package'),[62,675,1156,205],[0,0,1768,314],ring(1542,218,84,84,11)))+
 side(910,3,['Geniro → VRCQ','で機能を選択'],'Windows 向けにビルド',C.sky,crop(editor(),[469,916,749,288],[8,31,882,339],
  // The signed-in Unity account.
  '<rect x="14" y="55" width="92" height="22" fill="#191919"/>'+ring(459,33,76,17,3)))+
 text(640,1256,28,'リンクは商品紹介文にあります',{anchor:'middle',weight:700})
}

// Number the product images in upload order, starting with the cover.
const pages=[
 ['thumbnail','サムネイル',squareCover],['connect','つながる',connect],['pose','3D ポーズ編集',pose],
 ['camera','カメラと Expression Menu',camera],['shapekey','Runtime ShapeKey',shapes],
 ['object','Object',objects],['gimmicks','専用ギミック',gimmicks],['social','着替えとワールド',social],['start','はじめかた',start],['unity','VRCQ for Unity の導入',unity]
].map(([name,title,draw],i)=>({number:String(i+1),file:`${String(i+1).padStart(2,'0')}-${name}.png`,title,draw}))

// Keep the review sheet outside the upload folder. Link to the original PNGs.
function gallery(images){
 fs.mkdirSync(review,{recursive:true})
 const src=relative(review,images).split(sep).join('/')
 const ready=pages.filter(({file})=>fs.existsSync(images+'/'+file))
 const items=ready.map(({file,title,number})=>
  `<li><button><img src="${src}/${file}" alt="${title}" width="1280" height="1280"></button><p>${number}. ${title}</p></li>`)
 fs.writeFileSync(review+'/index.html',`<!DOCTYPE html>
<html lang="ja"><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>VRCQ BOOTH 画像一覧</title>
<style>
body{margin:0;padding:24px;background:#16191d;color:#fff;font:700 15px 'Noto Sans JP','Yu Gothic UI',sans-serif}
ul{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(280px,100%),1fr));gap:24px;margin:0;padding:0;list-style:none}
button{display:block;width:100%;padding:0;border:0;background:none;cursor:zoom-in}
button:focus-visible{outline:4px solid #8998f7;outline-offset:4px}
img{display:block;width:100%;height:auto}
p{margin:8px 0 0}
dialog{margin:auto;padding:0;border:0;background:none;max-width:none;max-height:none;cursor:zoom-out;outline:0}
dialog img{width:min(96vw,96vh)}
dialog::backdrop{background:#000c}
</style>
<ul>${items.join('\n')}</ul>
<dialog aria-label="拡大表示"><img alt=""></dialog>
<script>
const all=[...document.querySelectorAll('li img')],box=document.querySelector('dialog'),big=box.querySelector('img')
let at=0
const show=i=>{at=(i+all.length)%all.length;big.src=all[at].src;big.alt=all[at].alt}
all.forEach((img,i)=>img.parentNode.onclick=()=>{show(i);box.showModal()})
box.onclick=()=>box.close()
box.onkeydown=e=>{const step={ArrowLeft:-1,ArrowRight:1}[e.key];if(step)show(at+step)}
</script>
</html>
`)
 const columns=Math.min(5,ready.length),rows=Math.ceil(ready.length/columns)
 const input=Buffer.concat(ready.map(({file})=>fs.readFileSync(images+'/'+file)))
 execFileSync('ffmpeg',['-v','error','-y','-f','image2pipe','-c:v','png','-i','pipe:0',
  '-vf',`scale=520:520:flags=lanczos,tile=${columns}x${rows}:padding=8:margin=8:color=0x181c25`,'-frames:v','1',review+'/overview.png'],{input})
}

async function drawPages(browser,url,selected,images){
 const app=await openApp(browser,url,1380,838,2)
 Object.assign(symbols,await app.evaluate(own=>Object.fromEntries(Object.entries(paths).filter(([name])=>!own.includes(name))),Object.keys(symbols)))
 const needsShot=draw=>selected.some(page=>page.draw===draw)
 const shots={}
 // The page beside the sidebar, whose width is added to every window.
 const side=await app.locator('header').evaluate(el=>el.getBoundingClientRect().width)
 // Render each page at its natural width, then take just the part that fits the panel.
 const snap=async(width,ratio,from='main',above=0)=>{
  await app.setViewportSize({width:width+side,height:800})
  await app.mouse.move(0,0)
  await app.waitForTimeout(400)
  const box=await app.locator(from).first().boundingBox()
  return 'data:image/png;base64,'+(await app.screenshot({clip:{x:side,y:box.y-above,width,height:width*ratio}})).toString('base64')
 }
 const go=name=>app.locator(`[data-action="go:${name}"]`).click()
 if(needsShot(connect)){
  await go('avatar')
  await app.fill('#text','一緒に撮ろう！')
  await app.locator('#text').blur()
  shots.chat=await snap(440,216/420)
  await go('vr')
  shots.vr=await snap(456,228/420)
 }
 if(needsShot(camera)){
  await go('expressions')
  for(const name of ['表情','衣装・アクセサリー','アクセサリー'])
   await app.locator(`.menu-tools[aria-label="${name}"] [data-action="menuExpand:level"]`).click()
  shots.menu=await snap(350,591/412)
 }
 const unityPanel=(name,path)=>'data:image/png;base64,'+fs.readFileSync(path??`../vrcq-for-unity/docs/images/${name}-ja.png`,'base64')
 if(needsShot(shapes))shots.shapes=unityPanel('shapekey',process.env.SHAPEKEY_SHOT)
 if(needsShot(objects))shots.objects=unityPanel('object',process.env.OBJECT_SHOT)
 if(needsShot(gimmicks)){
  await app.evaluate(async controls=>{
   await rpc('import',{value:{version:1,name:'lastnote',avatar:state.avatar,controls}})
   await poll()
  },gimmick.controls)
  // The preview avatar has no lastnote and its camera is open, which pauses gimmicks.
  // Report its parameters and shortcuts, and only its profile.
  await app.route('**/ipc',async route=>{
   const response=await route.fetch().catch(()=>null)
   if(!response)return route.abort().catch(()=>{})
   const body=await response.json()
   if(body.data?.active){
    Object.assign(body.data.params,gimmick.params)
    body.data.gimmicksPausedByCamera=false
    body.data.active=body.data.active.filter(a=>a.profile==='lastnote')
    for(const {control} of body.data.active)control.key=gimmick.controls.find(c=>c.address===control.address).key??''
   }
   await route.fulfill({response,json:body}).catch(()=>{})
  })
  await app.waitForFunction(()=>state.active.length===4)
  await go('deck')
  shots.gimmicks=await snap(340,403/572,'.profile',10)
 }
 const page=await browser.newPage({viewport:{width:1280,height:1280}})
 const rendered=new Map()
 for(const {file,draw} of selected){
  await page.setContent(`<style>body{margin:0;background:${C.orange}}svg{display:block}</style><svg xmlns="http://www.w3.org/2000/svg" width="1280" height="1280" viewBox="0 0 1280 1280">${draw(shots)}</svg>`)
  await page.evaluate(()=>document.fonts.ready)
  rendered.set(file,await page.screenshot())
 }
 // Publish only after all selected pages have rendered.
 fs.mkdirSync(images,{recursive:true})
 for(const [file,png] of rendered)fs.writeFileSync(images+'/'+file,png)
}

export async function buildPages(folder,numbers){
 const images=folder+'/images'
 const only=numbers===undefined?null:new Set(numbers.split(',').map(n=>n.replace(/^0(?=\d$)/,'')))
 const selected=only?pages.filter(p=>only.has(p.number)):pages
 if(only&&selected.length!==only.size)throw Error('Expected BOOTH page numbers from 1 to '+pages.length)
 await withPreview(preview,(browser,url)=>drawPages(browser,url,selected,images))
 if(!only)for(const file of fs.readdirSync(images)){
  if(/^\d+-[a-z]+\.png$/.test(file)&&!pages.some(p=>p.file===file))fs.rmSync(images+'/'+file)
 }
 gallery(images)
}
