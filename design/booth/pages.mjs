// Render the BOOTH thumbnail and guide pages, with an index.html to view them all, to build/booth: mise run booth [number,...]
// The photographs come from Unity: see design/booth/unity/README.md
import {spawn} from 'node:child_process'
import {once} from 'node:events'
import fs from 'node:fs'
import {chromium} from 'playwright'
import {C,text,symbols,icon,frame,tag,arrow,keycap,mouse} from './art.mjs'

const logo=(x,y,s)=>`<g transform="translate(${x} ${y}) scale(${s/64})">${fs.readFileSync('docs/images/icon.svg','utf8').replace(/<\/?svg[^>]*>/g,'')}</g>`
const heading=(name,title,sub,size=38)=>`${icon(name,122,132,128,C.ink,2.4)}${text(214,144,92,title)}${text(216,212,size,sub,{weight:size>38?900:700})}${logo(1112,64,112)}`
const note=(y,name,line)=>`<rect x="50" y="${y}" width="1180" height="100" rx="16"/>${icon(name,112,y+50,54,C.orange,2.4)}${text(162,y+63,36,line,{fill:C.white,weight:700})}`
// What a page needs first, under the heading; the page's content moves down to make room.
const needsUnity=content=>`<rect x="56" y="250" width="1168" height="112" rx="16" fill="#fff" stroke="#000" stroke-width="12"/>
 <path d="M130 270 176 344H84Z" fill="${C.orange}" stroke="#000" stroke-width="10" stroke-linejoin="round"/><path d="M130 294v22" stroke="#000" stroke-width="9" stroke-linecap="round"/><circle cx="130" cy="331" r="5.500"/>
 ${text(204,307,50,'VRCQ for Unity が必要です')}${text(206,346,28,'Unity で入れて、ビルドしたアバターで使えます',{weight:700})}<g transform="translate(0 124)">${content}</g>`
const image=(src,x,y,w,h)=>`<image href="${src}" x="${x}" y="${y}" width="${w}" height="${h}" preserveAspectRatio="xMidYMin slice"/>`
const cache={},photo=name=>cache[name]??='data:image/png;base64,'+fs.readFileSync(`build/booth/unity/${name}.png`,'base64')
// A photograph in a comic frame, with its name in the corner.
const shot=(x,y,w,h,name,label,symbol,extra='',[left,up]=[18,h-78])=>frame([[x,y],[x+w,y],[x+w,y+h],[x,y+h]],C.sky,
 `<image href="${photo(name)}" x="${x}" y="${y}" width="${w}" height="${h}" preserveAspectRatio="xMidYMid slice"/>`+extra+(label?tag(x+left,y+up,label,symbol,34):''))
const speech=(x,y,line,size=40)=>{const w=[...line].length*size+56,h=size*1.9;return `<rect x="${x-w/2}" y="${y}" width="${w}" height="${h}" rx="${h*.3}" fill="#15181dee"/><path d="M${x-14} ${y+h-1}h28l-14 18Z" fill="#15181dee"/>${text(x,y+h/2+size*.36,size,line,{anchor:'middle',fill:C.white,weight:700})}`}
// A big icon over its name, centered in a box.
const tile=(x,y,w,h,name,label,{fill=C.white,color=C.ink,size=Math.min(w,h)*.46,font=38}={})=>frame([[x,y],[x+w,y],[x+w,y+h],[x,y+h]],fill,
 icon(name,x+w/2,y+h/2-font*.62,size,color,2.2)+text(x+w/2,y+h-font*.62,font,label,{anchor:'middle',fill:color}))
const dark={fill:'#000',color:C.orange},blue={fill:C.sky},pale={fill:C.pale}

// The tiles at the bottom follow the app's sidebar.
function thumbnail(shots){
 return `${logo(56,44,226)}${text(306,232,236,'VRCQ',{extra:'letter-spacing="-8"'})}
  ${frame([[56,300],[1224,300],[1224,446],[56,446]],C.sky,text(640,407,94,'VRChatに便利機能を追加',{anchor:'middle'}))}
  ${frame([[56,470],[660,470],[660,756],[56,756]],C.sky,`<image href="${photo('hero')}" x="56" y="470" width="604" height="286" preserveAspectRatio="xMidYMin slice"/>`)}
  ${frame([[660,470],[1224,470],[1224,756],[660,756]],'#16191d',image(shots.hero,660,470,564,286))}
  ${frame([[56,756],[660,756],[660,1014],[56,1014]],'#1c1d20',flower(56,756,302,258,'bloom','F8','xMinYMid')+flower(358,756,302,258,'garden','F9')+'<path d="M358 756v258" stroke="#000" stroke-width="10"/>')}
  ${frame([[660,756],[1224,756],[1224,1014],[660,1014]],'#16191d',image(shots.gimmick,660,756,564,258))}
  ${[[56,222,'bolt','専用ギミック'],[296,166,'shirt','着替え',dark],[480,206,'smile','Expression'],[704,152,'camera','カメラ',dark],[874,172,'heart','フレンド'],[1064,160,'globe','ワールド',dark]].map(([x,w,n,l,o])=>tile(x,1038,w,186,n,l,{...o,font:32,size:84})).join('')}`
}

function connect(shots){
 const card=(x,w,title,line,art)=>frame([[x,810],[x+w,810],[x+w,1224],[x,1224]],C.white,art+text(x+w/2,1130,42,title,{anchor:'middle'})+text(x+w/2,1180,27,line,{anchor:'middle',weight:700}))
 const wear=(x,name)=>`<image href="${photo(name)}" x="${x}" y="810" width="186" height="256" preserveAspectRatio="xMidYMin slice"/>`
 return heading('link','VRChat とつながる','いつもの VRChat の横で開く、Windows ソフトです')+
 frame([[56,270],[1224,270],[1224,786],[56,786]],C.sky,
  frame([[92,306],[512,306],[512,750],[92,750]],'#16191d',image(shots.window,92,306,420,444)+tag(110,672,'VRCQ','sliders',34))+
  shot(768,306,420,444,'hero-tall','VRChat','globe')+
  icon('link',640,500,150,C.white,3)+text(640,640,38,'自動で接続',{anchor:'middle'}))+
 card(56,373,'PC でも VR でも','どちらの遊び方でも使える',icon('desktop',162,944,130,C.ink,2)+
  `<g fill="none" stroke="${C.orange}" stroke-width="11" stroke-linejoin="round" stroke-linecap="round"><path d="M262 906h118q14 0 14 14v52q0 14-14 14h-30l-14-18h-30l-14 18h-30q-14 0-14-14v-52q0-14 14-14ZM274 906q0-34 47-34t47 34"/></g>`)+
 card(453,374,'着替えても OK','今のアバターに自動で対応',wear(453,'wear-1')+wear(641,'wear-3')+'<path d="M640 810v256M453 1066h374" stroke="#000" stroke-width="10"/>'+arrow(604,1010,676,1010,C.orange,16))+
 card(851,373,'Unity なしで OK','操作とカメラはすぐ使える',icon('avatar',958,944,136,C.ink,2.2)+icon('camera',1118,944,136,C.orange,2.2))
}

function avatars(shots){
 return heading('avatar','アバター操作','VRCQ のボタンで、VRChat のアバターが動きます')+
 frame([[56,270],[664,270],[664,850],[56,850]],'#16191d',image(shots.avatar,56,270,608,580))+
 shot(688,270,536,278,'walk','移動','move','',[18,18])+shot(688,572,536,278,'jump','ジャンプ','jump','',[18,18])+
 shot(56,874,373,350,'chat','チャット','chat',speech(236,896,'こんにちは',34))+shot(453,874,374,350,'height','身長','height','',[204,18])+shot(851,874,373,350,'mic','マイク','mic')
}

function camera(shots){
 const y=892,h=248,box=(x,art)=>frame([[x,y],[x+274,y],[x+274,y+h],[x,y+h]],'#00d640',art),im=(x,name,extra='')=>`<image href="${photo(name)}" x="${x}" y="${y}" width="274" height="${h}" preserveAspectRatio="xMidYMid slice" ${extra}/>`
 const caption=(x,name,label)=>icon(name,x+30,1190,52,C.ink,2.4)+text(x+68,1204,label.length>5?29:38,label,{weight:700})
 return heading('camera','カメラ','カメラをみながらメニューを操作！',50)+
 frame([[56,270],[1224,270],[1224,862],[56,862]],'#16191d',image(shots.camera,56,270,1168,592)+tag(106,624,'カメラ','camera',34)+tag(910,516,'メニュー','sliders',30))+
 box(56,im(56,'photo-zoom'))+caption(56,'zoom','ズーム')+
 `<filter id="blur" x="-10%" width="120%" y="-10%" height="120%"><feGaussianBlur stdDeviation="7"/></filter>`+box(354,im(354,'photo-back','filter="url(#blur)"')+im(354,'photo-cut'))+caption(354,'aperture','ボケ')+
 box(652,im(652,'photo-square')+`<rect x="652" y="${y}" width="137" height="${h}" fill="#05071c" opacity=".62"/><path d="M789 ${y}v${h}" stroke="#fff" stroke-width="6"/>`)+caption(652,'sun','明るさ')+
 box(950,im(950,'photo-cut'))+caption(950,'contrast','グリーンバック')
}

function menu(shots){
 return heading('layers','Expression Menu','アバターのメニューを、一覧からすぐ選べます')+needsUnity(
 frame([[56,270],[640,270],[640,1090],[56,1090]],'#16191d',image(shots.menu,56,270,584,820))+
 [['表情','face',['face-happy','face-wink','face-surprise']],['衣装・髪','shirt',['wear-1','wear-2','wear-3']]].map(([label,name,shots],i)=>{
  const y=i?604:270,h=i?486:310
  return frame([[664,y],[1224,y],[1224,y+h],[664,y+h]],C.sky,shots.map((n,k)=>`<image href="${photo(n)}" x="${664+k*186.700}" y="${y}" width="187" height="${h}" preserveAspectRatio="xMidYMid slice"/>${k?`<path d="M${664+k*186.700} ${y}v${h}" stroke="#000" stroke-width="10"/>`:''}`).join('')+tag(682,y+h-78,label,name,34))
 }).join(''))
}

function shapes(shots){
 const pair=(x,w,key,label)=>frame([[x,714],[x+w,714],[x+w,966],[x,966]],C.sky,[0,1].map(on=>`<image href="${photo(`key-${key}-${on}`)}" x="${x+on*w/2}" y="714" width="${w/2}" height="252" preserveAspectRatio="xMidYMid slice"/>`).join('')+
  `<path d="M${x+w/2} 714V966" stroke="#000" stroke-width="10"/>`+arrow(x+w/2-32,926,x+w/2+32,926,C.orange,14)+tag(x+16,730,label,'sliders',28))
 const bar=(x,label,name)=>`<rect x="${x}" y="622" width="572" height="68"/>${icon(name,x+44,652,40,C.orange,2.4)}${text(x+78,664,34,label,{fill:C.white,weight:700})}`
 const who=(x,w,name,title,line)=>`<rect x="${x-6}" y="990" width="${w+12}" height="110" rx="16"/>${icon(name,x+80,1045,72,C.orange,2.2)}${text(x+150,1038,42,title,{fill:C.white})}${text(x+150,1080,30,line,{fill:C.white,weight:700})}`
 return heading('sliders','Runtime ShapeKey','ゲームの中で、シェイプキーを動かせます')+needsUnity(
 frame([[56,270],[628,270],[628,690],[56,690]],'#383838',image(shots.unity,62,276,560,346)+bar(56,'Unity で選んでビルド','box'))+
 frame([[652,270],[1224,270],[1224,690],[652,690]],'#16191d',image(shots.shapes,652,276,572,346)+bar(652,'VRCQ で動かす','sliders'))+
 pair(56,373,'length','前髪')+pair(453,374,'ribbon_hide','リボン')+pair(851,373,'pupilScale','瞳孔')+
 who(56,572,'avatar','Local','自分だけに見える')+who(652,572,'globe','Global','他の人にも見える'))
}

// A photograph of lastnote, from its own repository, with the key that starts it.
const flower=(x,y,w,h,name,key,align='xMidYMid')=>`<image href="data:image/jpeg;base64,${fs.readFileSync(`${process.env.LASTNOTE_SHOTS??'../lastnote/src/docs/guide/images'}/${name}.jpg`,'base64')}" x="${x}" y="${y}" width="${w}" height="${h}" preserveAspectRatio="${align} slice"/>`+keycap(x+22,y+20,key,{w:92,h:78,on:true,size:42})

function gimmicks(shots){
 const cell=(x,y,name,key,label,align)=>frame([[x,y],[x+572,y],[x+572,y+403],[x,y+403]],'#1c1d20',flower(x,y,572,403,name,key,align)+tag(x+18,y+325,label,'bolt',34))
 return heading('bolt','専用ギミック','キーやマウスで、アバターのギミックを操作')+
 frame([[56,270],[628,270],[628,673],[56,673]],'#16191d',image(shots.gimmicks,56,270,572,403))+
 cell(652,270,'bloom','F8','一輪')+cell(56,697,'garden','F9','花園')+cell(652,697,'rain','F10','花の雨')+
 note(1124,'keyboard','対応ギミック向けの機能です')
}

function start(){
 const guide=fs.readFileSync('ui/osc-guide.svg','utf8').replace('<svg ','<svg color="#fff" x="96" y="640" width="1088" height="305" ')
 const step=(x,y,n)=>`<circle cx="${x}" cy="${y}" r="40"/>${text(x,y+18,50,n,{anchor:'middle',fill:C.orange})}`
 return heading('go','はじめかた','最初に 1 回だけ、VRChat の OSC をオンにします')+
 frame([[56,270],[1224,270],[1224,510],[56,510]],C.white,step(116,330,1)+logo(220,318,150)+icon('install',470,392,130,C.ink,2.3)+text(590,384,52,'インストーラーを実行')+text(592,440,34,'Windows 64 bit',{weight:700}))+
 frame([[56,534],[1224,534],[1224,970],[56,970]],'#10292c',step(116,594,2).replace('<circle','<circle stroke="#fff" stroke-width="5"')+text(180,608,42,'Options → OSC → Enabled',{fill:C.white})+
  keycap(846,564,'R',{w:58,h:54,size:32})+text(920,602,29,'VRはメニュー長押し',{fill:C.white,weight:700})+guide)+
 frame([[56,994],[1224,994],[1224,1160],[56,1160]],C.sky,step(116,1077,3)+logo(210,1022,112)+icon('link',400,1077,92,C.white,3)+text(480,1096,54,'VRChat')+icon('check',1146,1077,84,C.white,3.4)+text(710,1092,42,'自動でつながる'))+
 text(640,1222,30,'VRChat Inc. とは無関係の非公式ツールです',{anchor:'middle',weight:700})
}

// Every page on one sheet, with the images inlined so the file works anywhere.
function gallery(names){
 const titles=['サムネイル','つながる','アバター操作','カメラ','Expression Menu','Runtime ShapeKey','専用ギミック','はじめかた']
 const items=names.map((name,i)=>[name,titles[i]]).filter(([name])=>fs.existsSync(`build/booth/pages/${name}.png`)).map(([name,title])=>
  `<li><button><img src="data:image/png;base64,${fs.readFileSync(`build/booth/pages/${name}.png`,'base64')}" alt="${title}" width="1280" height="1280"></button><p>${name.split('-')[0]}. ${title}</p></li>`)
 fs.writeFileSync('build/booth/index.html',`<!DOCTYPE html>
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
}

// The look of the app in every screenshot, and the controls of lastnote as a gimmick.
const appearance={theme:'dark',palette:'vrcq',accent:'#ff9826',style:'default',effects:'liquid-glass'}
const gimmick={params:{'Geniro/LastNote/HandBloom':true,LastnoteBloomMouseDown:false,'Geniro/LastNote/Garden':true,'Geniro/LastNote/PetalRain':false},controls:[
 {label:'一輪',kind:'toggle',key:'F8',name:'Geniro/LastNote/HandBloom'},{label:'花をつかむ',kind:'hold',key:'MouseLeft',name:'LastnoteBloomMouseDown'},
 {label:'花園',kind:'toggle',key:'F9',name:'Geniro/LastNote/Garden'},{label:'花の雨',kind:'toggle',key:'F10',name:'Geniro/LastNote/PetalRain'}
].map(({name,...control})=>({...control,address:'/avatar/parameters/'+name}))}

const server=spawn('build/work/cargo/debug/examples/preview',['serve','0'],{stdio:['pipe','pipe','inherit']})
const browser=await chromium.launch({executablePath:process.env.CHROME})
try{
 const [line]=await once(server.stdout,'data')
 const app=await browser.newPage({viewport:{width:504,height:1000},deviceScaleFactor:3,colorScheme:'dark',locale:'ja-JP'})
 // Edits to the interface must not reload the page halfway through.
 await app.context().route('**/watch/**',route=>route.fulfill({status:204}))
 await app.goto(String(line).match(/http:\/\/\S+/)[0])
 // The Windows UI font is narrower than the fallback here.
 await app.addStyleTag({content:'*{font-family:"Noto Sans JP","Noto Sans CJK JP",sans-serif!important;font-feature-settings:"palt"!important}'})
 Object.assign(symbols,await app.evaluate(own=>Object.fromEntries(Object.entries(paths).filter(([name])=>!own.includes(name))),Object.keys(symbols)))
 await app.evaluate(async({appearance,controls})=>{
  for(const [key,value] of Object.entries(appearance))await rpc('appearance',{key,value})
  await rpc('import',{value:{version:1,name:'lastnote',avatar:state.avatar,controls}})
  await poll()
 },{appearance,controls:gimmick.controls})
 // The page beside the sidebar, whose width is added to every window.
 const side=await app.locator('header').evaluate(el=>el.getBoundingClientRect().width)
 // Screenshot the page, or from an element, at the ratio of the frame it fills.
 // The window ends with the picture so that the whole background is in it,
 // except for the camera, whose video shrinks with the window.
 const snap=async(width,ratio,from='main',above=0,fit=true)=>{
  const top=()=>app.locator(from).first().evaluate((el,above)=>el.getBoundingClientRect().top-above,above)
  await app.setViewportSize({width:width+side,height:1000});await app.mouse.move(0,0);await app.waitForTimeout(400)
  if(fit)await app.setViewportSize({width:width+side,height:Math.ceil(await top()+width*ratio)});await app.waitForTimeout(400)
  const y=await top()
  return 'data:image/png;base64,'+(await app.screenshot({clip:{x:side,y,width,height:width*ratio}})).toString('base64')
 }
 const shots={}
 await app.locator('[data-action="go:expressions"]').click()
 await app.locator('.menu-tools[aria-label="表情"] [data-action="menuExpand:level"]').click()
 shots.menu=await snap(330,820/584)
 // Name the preview's example ShapeKeys after the ones in the photographs.
 await app.route('**/ipc',async route=>{
  const response=await route.fetch().catch(()=>null)
  if(!response)return route.abort().catch(()=>{})
  const rename=value=>{
   if(Array.isArray(value)){
    const at=value.findIndex(item=>item?.label==='前髪の長さ')
    if(at>=0){const key=(label,amount)=>({...value[at],label,axes:[{...value[at].axes[0],value:amount}]});value.splice(at,1,key('length',.6),key('ribbon_hide',1))}
    value.forEach(rename)
   }else if(value&&typeof value==='object'){if(value.label==='耳の角度')value.label='browShort';Object.values(value).forEach(rename)}
   return value
  }
  const body=await response.text();let changed=body
  try{changed=JSON.stringify(rename(JSON.parse(body)))}catch{}
  await route.fulfill({response,body:changed}).catch(()=>{})
 })
 for(const name of ['Runtime ShapeKey for Local','Hair','Runtime ShapeKey for Global','Body'])await app.locator(`.menu-tools[aria-label="${name}"] [data-action="menuExpand:level"]`).click()
 await app.setViewportSize({width:440+side,height:1000});await app.mouse.move(0,0);await app.waitForTimeout(600)
 const top=await app.locator('.menu-tools[aria-label="Runtime ShapeKey for Local"]').evaluate(el=>el.closest('li').getBoundingClientRect().top)
 shots.shapes='data:image/png;base64,'+(await app.screenshot({clip:{x:side,y:top-8,width:440,height:440*346/572}})).toString('base64')
 // The key picker of VRCQ for Unity, from its own repository.
 shots.unity='data:image/png;base64,'+fs.readFileSync(process.env.SHAPEKEY_SHOT??'../vrcq-for-unity/docs/images/shapekey-ja.png','base64')
 await app.unrouteAll({behavior:'ignoreErrors'})
 await app.locator('[data-action="go:avatar"]').click()
 shots.avatar=await snap(540,580/608)
 shots.hero=await snap(504,286/564)
 shots.window=await snap(504,428/348)
 // The preview avatar has no lastnote and its camera is open, which pauses gimmicks.
 // Report its parameters and shortcuts, and only its profile.
 await app.route('**/ipc',async route=>{
  const response=await route.fetch().catch(()=>null)
  if(!response)return route.abort().catch(()=>{})
  const body=await response.json()
  if(body.data?.active){
   Object.assign(body.data.params,gimmick.params)
   body.data.gimmicksPausedByCamera=false
   body.data.config.input=true
   body.data.active=body.data.active.filter(a=>a.profile==='lastnote')
   for(const {control} of body.data.active)control.key=gimmick.controls.find(c=>c.address===control.address).key??''
  }
  await route.fulfill({response,json:body}).catch(()=>{})
 })
 await app.waitForFunction(()=>state.active.length===4)
 await app.locator('[data-action="go:deck"]').click()
 shots.gimmick=await snap(400,258/564,'.profile',8)
 shots.gimmicks=await snap(340,403/572,'.profile',10)
 await app.unrouteAll({behavior:'ignoreErrors'})
 // Show a photograph in place of the preview's test pattern.
 await app.locator('[data-action="go:camera"]').click()
 await app.locator('#cameraSettings section').first().waitFor()
 await app.evaluate(src=>new MutationObserver((_,o)=>{const image=document.querySelector('#cameraImage');if(image&&image.src!==src)image.src=src}).observe(document.documentElement,{subtree:true,childList:true,attributes:true,attributeFilter:['src']}),photo('photo'))
 await app.evaluate(src=>{document.querySelector('#cameraImage').src=src},photo('photo'))
 shots.camera=await snap(660,592/1168,'main',0,false)
 const page=await browser.newPage({viewport:{width:1280,height:1280}})
 const pages=[['thumbnail',thumbnail],['connect',connect],['avatar',avatars],['camera',camera],['menu',menu],['shapekey',shapes],['gimmicks',gimmicks],['start',start]]
 const only=process.argv[2]?.split(',')
 fs.mkdirSync('build/booth/pages',{recursive:true})
 for(const [i,[name,draw]] of pages.entries()){
  if(only&&!only.includes(String(i+1)))continue
  await page.setContent(`<style>body{margin:0;background:${C.orange}}svg{display:block}</style><svg xmlns="http://www.w3.org/2000/svg" width="1280" height="1280" viewBox="0 0 1280 1280">${draw(shots)}</svg>`)
  await page.evaluate(()=>document.fonts.ready)
  await page.screenshot({path:`build/booth/pages/${i+1}-${name}.png`})
 }
 gallery(pages.map(([name],i)=>`${i+1}-${name}`))
}finally{
 await browser.close()
 server.kill()
}
