import fs from 'node:fs'
import {C,text,arrow} from './art.mjs'
import {work} from './promo-shots.mjs'
import {mark,still} from './stills.mjs'

const ink='#10131d',contrast='filter:contrast(1.18) saturate(1.16)'
function backdrop(w,h){
 return `<defs>
  <linearGradient id="paper" x1=".1" x2=".86" y1="0" y2="1">
   <stop stop-color="#ffb539"/><stop offset=".5" stop-color="${C.orange}"/><stop offset="1" stop-color="#f47517"/>
  </linearGradient>
  <pattern id="dots" width="22" height="22" patternUnits="userSpaceOnUse" patternTransform="rotate(30)">
   <circle cx="5" cy="5" r="3.5" fill="#fff0ae"/>
  </pattern>
  <filter id="lift" x="-30%" y="-50%" width="170%" height="220%">
   <feDropShadow dx="0" dy="16" stdDeviation="16" flood-color="#632206" flood-opacity=".46"/>
  </filter>
 </defs>
 <rect width="${w}" height="${h}" fill="url(#paper)"/>
 <path d="M${w*.84} 0H${w}V${h}H${w*.17}Z" fill="url(#dots)" opacity=".38"/>`
}
function wordmark(x,y,s){
 return `<g transform="translate(${x} ${y}) scale(${s})">
  ${mark(0,0,210)}${text(232,181,230,'VRCQ',{extra:'letter-spacing="-9"'})}
 </g>`
}
function screen(name,x,y,w,h,angle,src){
 const box=`width="${w}" height="${h}" rx="24"`
 return `<g transform="translate(${x} ${y}) rotate(${angle} ${w/2} ${h/2})">
  <rect ${box} y="7" fill="${ink}" stroke="${ink}" stroke-width="19" filter="url(#lift)"/>
  <clipPath id="${name}"><rect ${box}/></clipPath>
  <g clip-path="url(#${name})">${src}</g>
  <rect ${box} stroke="#fff" stroke-width="8" fill="none"/>
 </g>`
}
// The whole app leads. The four examples share the same scale in both formats.
function appWindow(x,y,w){
 const capture=work+'/takes/cover.jpg'
 const [file,type]=fs.existsSync(capture)?[capture,'jpeg']:['docs/images/site/camera-ja.webp','webp']
 const h=w*533/802
 return screen('app',x,y,w,h,-2,
  `<image width="${w}" height="${h}" preserveAspectRatio="xMidYMid slice" href="data:image/${type};base64,${fs.readFileSync(file,'base64')}"/>`)
}
function examples(x,y,scale){
 const panel=(name,i,label,content,size=50)=>screen(name,i*460,0,424,312,0,
  `<rect width="424" height="312" fill="${ink}"/>`+
  text(212,58,size,label,{fill:'#fff',anchor:'middle'})+
  `<g transform="translate(0 80)"><rect width="424" height="232" fill="#302723"/>${content}</g>`)
 const line='<path d="M212 0v232" stroke="#fff" stroke-width="5"/>'
 const label=(y,size,s)=>text(318,y,size,s,{fill:'#fff',anchor:'middle'})
 const expression=panel('expression',0,'Expression',
  `<g style="${contrast}">${still('faces',48,[0,0,212,232],[600,147,523,573])}</g>`+
  label(68,43,'カメラ')+label(119,42,'起動中も')+
  still('faces',48,[226,146,184,39],[107,172,157,33],'ui')+line)
 const pair=[4,78].map((frame,i)=>
  still('hair',frame,[i*212,0,212,207],[232,134,715,697])+
  still('hair',frame,[i*212,207,212,25],[77,173,394,38],'ui')
 ).join('')
 const shape=panel('bangs',1,'Runtime ShapeKey',`<g style="${contrast}">${pair}</g>`+line+
  arrow(190,86,234,86,C.orange,11),41)
 const toggle=(n,y,on)=>text(66,y+41,36,on?'ON':'OFF',{fill:on?C.orange:'#fff',anchor:'middle'})+
  still('objects',n,[123,y,274,55],[233,123,236,47],'ui')
 const object=panel('object',2,'Object',
  text(212,56,35,'服や小物を切り替え',{fill:'#fff',anchor:'middle'})+
  toggle(0,75,false)+toggle(48,145,true))
 const gimmick=panel('lastnote',3,'専用ギミック',
  still('deck',115,[0,0,212,232],[399,37,952,1042])+
  label(95,41,'lastnote')+
  still('deck',115,[223,118,190,44],[319,38,152,35],'ui')+line)
 return `<g transform="translate(${x} ${y}) scale(${scale})">${expression+shape+object+gimmick}</g>`
}
export function squareCover(){
 return backdrop(1280,1280)+wordmark(316,21,.79)+
  `<rect width="1280" height="140" y="222" fill="${ink}"/>`+
  text(640,330,105,'VRChat向け便利ツール',{anchor:'middle',fill:'#fff'})+
  appWindow(210,410,860)+examples(38,1029,.668)
}
export function wideCover(){
 return backdrop(1920,1080)+wordmark(65,70,.916)+
  text(67,434,140,'VRChat向け',{fill:ink})+
  `<g transform="rotate(-2 400 565)">
   <path d="M-18 481H957V673H-18Z" fill="${ink}"/>
   ${text(60,635,156,'便利ツール',{fill:'#fff'})}
  </g>`+
  appWindow(942,56,907)+examples(59,720,1)
}
function cover(){
 return `<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1080" viewBox="0 0 1920 1080">${wideCover()}</svg>`
}
export async function thumbnail(browser,target){
 const page=await browser.newPage({viewport:{width:1920,height:1080},deviceScaleFactor:2})
 fs.mkdirSync(target,{recursive:true})
 try{
  await page.setContent('<style>body{margin:0}svg{display:block}</style>'+cover())
  await page.evaluate(()=>document.fonts.ready)
  await page.screenshot({path:target+'/VRCQ-thumbnail.jpg',type:'jpeg',quality:95})
 }finally{await page.close()}
}
