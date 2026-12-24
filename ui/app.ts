'use strict'
const $ = <T extends HTMLElement = HTMLElement>(selector: string) => document.querySelector<T>(selector)!
const input = (id: string) => $<HTMLInputElement>('#'+id)
const select = (id: string) => $<HTMLSelectElement>('#'+id)
const dialog = () => $<HTMLDialogElement>('dialog')

const esc=(x:unknown)=>String(x??'').replace(/[<>&"']/g,c=>({'<':'&lt;','>':'&gt;','&':'&amp;','"':'&quot;',"'":'&#39;'}[c]!))
const PREFIX='/avatar/parameters/'
let lang:Locale, tab='deck', state:UiState, snapshot:UiState, seq=0, signature='', toastTimer:number, busy=false, refreshQueued=false
let frozen=false, pressed:{b:HTMLButtonElement;op:string;data:object}|null=null
const t=(ja:string,en:string)=>lang==='ja'?ja:en
const bridge=window.vrcqPreview??window.ipc!
const pending=new Map<number,{resolve:(value:unknown)=>void;reject:(error:Error)=>void}>()
function rpc(op:'state',data?:object):Promise<UiState>
function rpc(op:'cameraFrame',data:{active:boolean;edge?:number}):Promise<PreviewReply>
function rpc(op:string,data?:object):Promise<unknown>
function rpc(op:string,data:object={}):Promise<unknown>{
  const id=++seq
  return new Promise((resolve,reject)=>{
    pending.set(id,{resolve,reject})
    bridge.postMessage(JSON.stringify({...data,op,id}))
  })
}
window.receive=(id,v)=>{
  const q=pending.get(id)
  if(!q)return
  pending.delete(id)
  if(v.error)q.reject(new Error(v.error))
  else q.resolve(v.data)
}
function toast(s:string){
  clearTimeout(toastTimer)
  $('#toast').textContent=s
  $('#toast').hidden=false
  toastTimer=setTimeout(()=>$('#toast').hidden=true,3400)
}
const errorText=(e:unknown)=>e instanceof Error?e.message:String(e)
function fail(e:unknown){toast(errorText(e))}
async function send(op:string,data:object={},message=''){
  const result=await rpc(op,data)
  if(message)toast(message)
  if(op==='export')toast(String(result))
  await poll()
  return result
}

// Keep the last snapshot intact so a rejected change can be undone without
// reverting other controls. Clicks always use the currently displayed value.
type EditGroup = '' | 'config' | 'camera' | 'params' | 'eyeHeight' | 'startupModes' | 'appearance'
type EditValue = Scalar | StartupMode | LookChoice
interface Edit {
  group: EditGroup
  key: string
  value: EditValue
  generation?: number
  after: number
  expires: number
}
const edits=new Map<string,Edit>()
function displayState(readId=0){
  state={...snapshot}
  for(const [id,edit] of edits){
    const {group,key,value,generation}=edit
    const height=group==='eyeHeight'
    const current=height?snapshot.eyeHeight?.metres:snapshot.camera?.[key]?.value
    const waiting=(height||group==='camera')&&current!==value&&
      (Date.now()<edit.expires||(height&&current==null))
    if((generation!==undefined&&generation!==snapshot.generation)
      ||(readId>edit.after&&!waiting)){
      edits.delete(id)
      continue
    }
    if(group==='appearance'){
      state.config={...state.config,appearance:{...state.config.appearance,[key]:value}}
    }else if(typeof value==='string'){
      state.startupModes={...state.startupModes,[key]:value}
    }else if(group==='camera'){
      if(snapshot.camera?.[key])state.camera={...state.camera,[key]:{...snapshot.camera[key],value}}
    }else if(group==='eyeHeight')state.eyeHeight={...snapshot.eyeHeight,[key]:value}
    else if(group==='params')state.params={...state.params,[key]:value}
    else if(group==='config')state.config={...state.config,[key]:value}
    else Object.assign(state,{[key]:value})
  }
  render()
}
async function optimistic(group:EditGroup,key:string,value:EditValue,op:string,body:object){
  const id=group+':'+key
  const generation=['params','camera','eyeHeight'].includes(group)?state.generation:undefined
  const edit:Edit={group,key,value,generation,after:Infinity,expires:Infinity}
  edits.set(id,edit)
  displayState()
  try{
    await rpc(op,body)
  }catch(error){
    if(edits.get(id)===edit){
      edits.delete(id)
      displayState()
      poll()
      throw error
    }
    return
  }
  if(edits.get(id)!==edit)return
  // Only reads started after this reply can confirm it. OSC feedback may lag
  // behind the local UDP send. Some avatars never report their height.
  edit.after=seq
  edit.expires=Date.now()+1500
  if(group==='eyeHeight')return // Use the regular poll while dragging.
  return poll()
}
const setting=(key:SettingKey,value=!state.config[key])=>optimistic('config',key,value,'settings',{[key]:value})
const paths={
 // Lucide 9cb3934, adapted to share our SVG stroke and path renderer.
 // See ui/lucide-LICENSE.txt. Wink and surprise are variants of the smile.
 wink:'M14 10q1.5-2 3 0M16.472 15a6 6 0 01-8.943 0M9 10V9M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z',
 surprise:'M15 10V9M10 16a2 2 0 1 0 4 0a2 2 0 1 0-4 0ZM9 10V9M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z',
 smile:'M15 10V9M16.472 15a6 6 0 01-8.943 0M9 10V9M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z',
 grin:'M15 10V9M7.084 14.302a5.12 5.12 0 009.833 0 .24.24 0 00-.235-.302H7.32a.24.24 0 00-.235.302M9 10V9M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z',
 angry:'M15 12v-1.584M17 10a5 5 0 00-3 1M7 10a5 5 0 013 1M9 12v-1.584M9 17a5 5 0 016.001 0M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z',
 frown:'M15 10V9M9 10V9M9 16a5 5 0 016 0M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z',
 neutral:'M15 10V9M8 16h8M9 10V9M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z',
 face:'M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2M8 14s1.5 2 4 2 4-2 4-2M9 9h.01M15 9h.01',
 eye:'M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0Z',
 eyeClosed:'M15 18l-.722-3.25M2 8a10.645 10.645 0 0 0 20 0M20 15l-1.726-2.05M4 15l1.726-2.05M9 18l.722-3.25',
 shirt:'M20.38 3.46 16 2a4 4 0 0 1-8 0L3.62 3.46a2 2 0 0 0-1.34 2.23l.58 3.47a1 1 0 0 0 .99.84H6v10c0 1.1.9 2 2 2h8a2 2 0 0 0 2-2V10h2.15a1 1 0 0 0 .99-.84l.58-3.47a2 2 0 0 0-1.34-2.23z',
 glasses:'M2 15a4 4 0 1 0 8 0a4 4 0 1 0 -8 0ZM14 15a4 4 0 1 0 8 0a4 4 0 1 0 -8 0ZM14 15a2 2 0 0 0-2-2 2 2 0 0 0-2 2M2.5 13 5 7c.7-1.3 1.4-2 3-2M21.5 13 19 7c-.7-1.3-1.5-2-3-2',
 gem:'M10.5 3 8 9l4 13 4-13-2.5-6M17 3a2 2 0 0 1 1.6.8l3 4a2 2 0 0 1 .013 2.382l-7.99 10.986a2 2 0 0 1-3.247 0l-7.99-10.986A2 2 0 0 1 2.4 7.8l2.998-3.997A2 2 0 0 1 7 3zM2 9h20',
 palette:'M12 22a1 1 0 0 1 0-20 10 9 0 0 1 10 9 5 5 0 0 1-5 5h-2.25a1.75 1.75 0 0 0-1.4 2.8l.3.4a1.75 1.75 0 0 1-1.4 2.8zM13 6.5a.5 .5 0 1 0 1 0a.5 .5 0 1 0 -1 0ZM17 10.5a.5 .5 0 1 0 1 0a.5 .5 0 1 0 -1 0ZM6 12.5a.5 .5 0 1 0 1 0a.5 .5 0 1 0 -1 0ZM8 7.5a.5 .5 0 1 0 1 0a.5 .5 0 1 0 -1 0Z',
 sparkles:'M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594zM20 2v4M22 4h-4M2 20a2 2 0 1 0 4 0a2 2 0 1 0 -4 0Z',
 hand:'M18 11V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2M14 10V4a2 2 0 0 0-2-2a2 2 0 0 0-2 2v2M10 10.5V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2v8M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15',
 headphones:'M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3',
 heart:'M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5',
 box:'M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16ZM3.3 7l8.7 5 8.7-5M12 22V12',
 folderOpen:'m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2',
 contrast:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0ZM12 2v20M15 6v12m3-10v8',
 sun:'M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5',
 droplet:'M12 2C9 6 5 10 5 14.5a7 7 0 1 0 14 0C19 10 15 6 12 2ZM8.5 14.5a3.5 3.5 0 0 0 3.5 3.4',
 timer:'M10 2h4M12 2v3M19 6l2 2M12 9v5l3 2M21 14a9 9 0 1 1-18 0 9 9 0 1 1 18 0Z',
 cross:'M5 5l14 14M5 19 19 5',
 camera:'M3 7h4l2-3h6l2 3h4a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1ZM16 13a4 4 0 1 1-8 0 4 4 0 1 1 8 0Z',
 expand:'M4 9V4h5M15 4h5v5m0 6v5h-5m-6 0H4v-5',
 collapse:'M9 4v5H4M20 9h-5V4M4 15h5v5m6 0v-5h5',
 moon:'M21 13a9 9 0 0 1-10-10 9.1 9.1 0 1 0 10 10Z',
 folder:'M3 6a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2ZM3 10h18',
 chevron:'m9 6 6 6-6 6',
 dial:'M4 19a10 10 0 1 1 16 0M12 14l5-6M12 16a2 2 0 1 1 0-4 2 2 0 0 1 0 4',
 layers:'M12 3 2 8l10 5 10-5-10-5ZM2 12l10 5 10-5M2 16l10 5 10-5',
 globe:'M2 12a10 10 0 1 0 20 0 10 10 0 1 0-20 0M2 12h20M12 2a16 16 0 0 0 0 20 16 16 0 0 0 0-20Z',
 compass:'M12 2v20M2 12h20M9 5l3-3 3 3m0 14-3 3-3-3M5 9l-3 3 3 3m14 0 3-3-3-3',
 sliders:'M3 7h3m6 0h9M3 17h9m6 0h3M6 7a3 3 0 1 0 6 0 3 3 0 1 0-6 0m6 10a3 3 0 1 0 6 0 3 3 0 1 0-6 0',
 sync:'M21 3v6h-6M3 21v-6h6M3.5 9a9 9 0 0 1 15-3.3L21 9M3 15l2.5 3.3a9 9 0 0 0 15-3.3',
 avatar:'M8 7a4 4 0 1 0 8 0 4 4 0 1 0-8 0M4 21v-1a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v1',
 arrow:'M12 20V4m-7 7 7-7 7 7',
 down:'m6 9 6 6 6-6',
 bolt:'M14 2 4 14h7l-1 8 10-12h-7Z',
 reset:'M3 4v6h6M4 10a8.5 8.5 0 1 1 1 8',
 external:'M10 5H4v15h15v-6M14 4h6v6M20 4 9 15',
 doubleDown:'m6 5 6 6 6-6M6 13l6 6 6-6',
 check:'m5 12 5 5L20 7',
 stop:'M5 5h14v14H5Z',
 pause:'M6 5h4v14H6ZM14 5h4v14h-4Z',
 play:'M6 5v14l14-7Z',
 windows:'M9 7V4h12v12h-3M3 9h12v12H3Z',
 mic:'M9 5a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0ZM5 10v1a7 7 0 0 0 14 0v-1M12 18v4',
 shield:'M12 2 4 5v6c0 5 3 8 8 11 5-3 8-6 8-11V5Z',
 keyboard:'M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2ZM6 9h.2M10 9h.2M14 9h.2M18 9h.2M6 12h.2M10 12h.2M14 12h.2M18 12h.2M9 15h6',
 add:'M4 12h16M12 4v16',upload:'M4 15v5h16v-5M12 16V3m-5 5 5-5 5 5',
 go:'M6 3v18l14-9Z'
}
type SymbolName=keyof typeof paths
const icon=(name:SymbolName,n=17)=>`<svg aria-hidden="true" width="${n}" height="${n}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="${paths[name]}"/></svg>`
const btn=(a:string,text:string,cls='',extra='')=>`<button type="button" data-action="${a}" class="${cls}" ${extra}>${text}</button>`
const section=(title:string,extra='')=>`<div class="section"><h2>${title}</h2>${extra}</div>`
const pill=(txt:string,on=false)=>`<span class="badge ${on?'on':''}">${esc(txt)}</span>`
const choice=(v:string|number,txt:string,selected:unknown)=>`<option value="${esc(v)}" ${v===selected?'selected':''}>${esc(txt)}</option>`
const toggle=(action:string,title:string,on:boolean,symbol:SymbolName|''='',extra='')=>`<div class="setting">
 ${symbol?icon(symbol,24):''}
 <h3 class="grow">${title}</h3>${extra}
 ${btn(action,'','switch',`role="switch" aria-label="${esc(title)}" aria-checked="${on}"`)}</div>`
const addControl=()=>btn('new',icon('add')+t('操作を追加','Add control'))
const openAdvanced=(cls='primary')=>btn('go:advanced',icon('sliders')+t('詳細設定を開く','Open Advanced'),cls)

function oscGuide(){
 const steps=[t('オプション','Options'),'OSC',t('Enabled をオン','Turn on Enabled')]
 return `<section class="osc-guide">
   <h1>${t('VRChat で OSC を有効にする','Enable OSC in VRChat')}</h1>
   <p>${t('デスクトップ <kbd>R</kbd>　 ·　 VR メニューボタン長押し','Desktop <kbd>R</kbd>　 ·　 VR Hold the menu button')}</p>
   <div class="osc-route">
     ${$('#osc-menus').innerHTML}
     <ol>${steps.map((label,i)=>`<li><span aria-hidden="true">${i+1}</span>${label}</li>`).join('')}</ol>
   </div>
 </section>`
}

const welcome='<div id="welcome" class="links"></div>'
function emptyDeck(){
 const title=t('操作が見つかりません','No matching controls')
 const discover=state.hasExpressions?btn('go:expressions',t('Expression Menuを開く','Open Expression Menu'),'primary'):''
 return `<div class="empty">${welcome}<h1>${title}</h1>${discover?`<div class="row">${discover}</div>`:''}</div>`
}

function longrunSwitch(){
 const on=state.longrunEnabled
 return btn('longrun',on?'ON':'OFF','longrun-switch',`aria-label="longrun" aria-pressed="${on}"`)
}
const foldedProfiles=new Set<string>()
function toggleProfile(b:HTMLButtonElement){
 const list=document.getElementById(b.getAttribute('aria-controls')!)!
 const source=b.dataset.profile!
 if(list.hidden)foldedProfiles.delete(source)
 else foldedProfiles.add(source)
 list.hidden=!list.hidden
 b.setAttribute('aria-expanded',String(!list.hidden))
}
function deck(){
 const {config,active}=state
 if(!config.osc||!state.connected)return welcome
 if(!active.length)return emptyDeck()
 // Keep the engine's indices when grouping controls by profile.
 const groups=new Map<string,number[]>()
 active.forEach(({source},i)=>{
   if(!groups.has(source))groups.set(source,[])
   groups.get(source)!.push(i)
 })
 const longrun=active.find(a=>a.longrun&&a.bindings)??active.find(a=>a.longrun)
 const notice=`<small id="cameraPause" role="status" ${state.gimmicksPausedByCamera?'':'hidden'}>${t('VRChatのカメラ使用中は専用ギミックを一時停止します。','Gimmicks are paused while the in-game camera is open.')}</small>`
 return notice+[...groups].map(([source,indices])=>{
   const title=source.replace(/^[^·]+ · /,'')
   const first=active[indices[0]]
   const single=indices.length===1&&first.control.label===title
   const switcher=source===longrun?.source
     ? `<div class="row">${title==='longrun'?'':'<small>longrun</small>'}${longrunSwitch()}</div>`:''
   const showTitle=!single||first.bindings||switcher
   const folded=showTitle&&foldedProfiles.has(source)
   const id='profile'+indices[0]
   const heading=showTitle?`<div class="profile-head">
     <h2 class="grow">${btn('profile',esc(title),'ghost',`title="${esc(source)}" data-profile="${esc(source)}" aria-controls="${id}" aria-expanded="${!folded}"`)}</h2>
     ${switcher}</div>`:''
   const cards=indices.map(i=>{
     const a=active[i]
     const redundant=!!showTitle&&a.control.label===title&&(single||!!a.bindings)
     return card(a,i,redundant)
   }).join('')
   return `<section class="profile tree">${heading}<div id="${id}" class="profile-list${showTitle?' tree-list':''}" ${folded?'hidden':''}>${cards}</div></section>`
 }).join('')
}

function card({source,control:c,bindings,armed,longrun}:ActiveControl,i:number,hideName:boolean){
 const title=esc(source+' · '+c.address)
 const disabled=state.paused||state.gimmicksPausedByCamera||!armed?'disabled':''
 const name=(label:string)=>label?`<h3 title="${title}">${esc(label)}</h3>`:''
 const row=(label:string,shortcut:string,action:string,id='')=>`<div class="card row" ${id} role="group" aria-label="${esc(label||c.label)}">
   <div class="grow">${name(label)}</div>${shortcut}${action}</div>`
 const label=hideName?'':c.label
 if(bindings){
   // The rows share one engine index. Only the slot selects the action.
   const actions=[bindings.modifier,...bindings.pulses].map((b,n)=>{
     const action=btn('action:'+i,n===0?'OFF':t('押す','Press'),'',`aria-label="${esc(b.label)}" data-slot="${n}" ${disabled}`)
     return row(b.label,shortcutHint(b.key,n===0),action)
   }).join('')
   const release=longrun?'':btn('action:'+i,t('操作を解除','Release'),'ghost',`data-slot="-1" ${disabled}`)
   return `<div class="shortcuts tree-list" id="control${i}">
     ${label||release?`<div class="entry">${name(label)}${release}</div>`:''}${actions}</div>`
 }
 const hold=c.kind==='hold'
 const action=hold||c.kind==='toggle'
   ? btn(hold?'':`toggle:${i}`,'','',`id="key${i}" ${disabled} ${hold?`data-hold="touch:${i}"`:''}`)
   : `<input type="range" aria-label="${esc(c.label)}" min="${c.min}" max="${c.max}" step="${c.kind==='int'?1:'any'}" data-slider="${i}" ${disabled}><b class="num" id="value${i}"></b>`
 return row(label,shortcutHint(c.key),action,`id="control${i}"`)
}
function modifierOn(bindings:NonNullable<ActiveControl['bindings']>,value:Scalar){
 return value===bindings.modifier.value||bindings.pulses.some(p=>p.modified!=null&&p.modified===value)
}
const shortVal=(v:unknown)=>typeof v==='number'?String(+v.toFixed(4)):String(v??'—')
function paintControls(){
 const notice=$('#cameraPause')
 if(notice)notice.hidden=!state.gimmicksPausedByCamera
 const longrun=$('[data-action="longrun"]')
 if(longrun){
   longrun.textContent=state.longrunEnabled?'ON':'OFF'
   longrun.setAttribute('aria-pressed',String(state.longrunEnabled))
 }
 state.active.forEach(({control:c,bindings,armed,longrun},i)=>{
  const el=$('#control'+i)
  if(!el)return
  armed=armed&&(!longrun||state.longrunEnabled)&&!state.gimmicksPausedByCamera
  el.querySelectorAll<HTMLInputElement|HTMLButtonElement>('button,input').forEach(b=>b.disabled=state.paused||!armed)
  const val=state.params[c.address.slice(PREFIX.length)]
  if(bindings){
    const buttons=el.querySelectorAll('.card button')
    const on=armed&&modifierOn(bindings,val)
    buttons[0].classList.toggle('down',on)
    buttons[0].setAttribute('aria-pressed',String(on))
    buttons[0].textContent=on?'ON':'OFF'
    bindings.pulses.forEach((b,n)=>buttons[n+1].classList.toggle('down',armed&&(val===b.value||(b.modified!=null&&val===b.modified))))
    return
  }
  const key=$('#key'+i)
  if(key){
    const on=armed&&(state.held.includes(c.address)||val===true)
    key.classList.toggle('down',on)
    if(c.kind==='toggle')key.setAttribute('aria-pressed',String(on))
    key.textContent=c.kind==='hold'?(on?t('押下中','Held'):t('長押し','Hold')):on?'ON':'OFF'
  }else{
    $('#value'+i).textContent=shortVal(val)
    const slider=el.querySelector('input')!
    if(slider!==document.activeElement)slider.value=String(val??c.min)
  }
 })
}
function paintRange(field:HTMLInputElement){
 const min=Number(field.min||0),max=Number(field.max||100)
 const fill=(max>min?(field.valueAsNumber-min)/(max-min)*100:0)+'%'
 if(field.style.getPropertyValue('--fill')!==fill)field.style.setProperty('--fill',fill)
}
function streamOutput(){
 const live=state.camera?.Streaming
 return live?.schema?.type==='boolean'&&typeof live.value==='boolean'?live.value:state.config.streamOutput
}
function setStreamOutput(value:boolean){
 return state.camera?.Streaming?.schema?.type==='boolean'
   ?optimistic('camera','Streaming',value,'streamOutput',{value})
   :optimistic('config','streamOutput',value,'streamOutput',{value})
}
function paint(){
 if(tab==='appearance')return paintAppearance()
 if(tab==='general'||tab==='advanced'){
   $('#content').querySelectorAll<HTMLButtonElement>('[role=switch]').forEach(button=>{
     const key=button.dataset.action
     if(key==='streamOutput'){
       button.disabled=state.paused||shooting()
       button.setAttribute('aria-checked',String(streamOutput()))
       return
     }
     const on=state.config[key==='keys'?'input':key as SettingKey]
     if(key==='hotReload'){
       button.disabled=!on&&!state.hotReload.linked
       button.title=button.disabled?t('先に VRChat と連携してください','Link to VRChat first'):
         t('アバターの更新を検知したら自動で再読み込み','Automatically reload the avatar when its Windows build changes')
     }
     button.setAttribute('aria-checked',String(on))
   })
   if(tab==='general'){
     const key=$('#focusKey')
     const blocked=!!state.window?.focusBlocked
     key.textContent=focusLabel(state.config.focusKey)+(blocked?t('（使用中）',' (in use)'):'')
     key.classList.toggle('danger',blocked)
   }
   if(tab==='general')for(const target of ['unity','vrchat'] as const){
     document.querySelectorAll<HTMLButtonElement>('#startup-'+target+' button').forEach(button=>{
       button.setAttribute('aria-pressed',String(button.value===state.startupModes[target]))
     })
   }
 }
 if(isCamera(tab))return paintCamera()
 if(tab==='expressions')return paintExpressions()
 if(tab==='deck'&&state.config.osc&&state.connected)return paintControls()
 if(tab==='avatar'){
   paintMicrophone()
   paintAfk()
   paintHeightReset()
   if(!pressed)paintHeight()
   return
 }
 if(tab==='parameters')return showParams()
 if(tab!=='advanced')return
 const count=$('#stat')
 if(count)count.textContent=`OSC RX ${state.rx} / TX ${state.tx} · OSCQuery HTTP ${state.queryRequests??0} (${t('一覧','trees')} ${state.queryTrees??0})`
 if($('#log')&&!frozen)$('#log').innerHTML=state.log?.map(([d,a,v])=>{
   const values=v.map(x=>typeof x==='number'?`<span class="numeric">${shortVal(x)}</span>`:esc(shortVal(x)))
   return `<div class="line">${pill(d,d==='RX')}<code class="grow">${esc(a)}</code><code>${values.join(' ')}</code></div>`
 }).join('')||`<p class="padded">${t('まだ通信がありません。','No messages yet.')}</p>`
}

function manualLibrary(){
 const {config}=state
 const opts=[['auto',t('自動','Auto')],['always',t('常に優先','Override')],['off',t('無効','Off')]]
 const manual=config.library.map(({mode,manifest:m},i)=>`<div class="entry">
   <div class="grow"><h3>${esc(m.name)}</h3><small>${m.controls.length} · ${esc(m.avatar||m.requires.join(' + ')||t('全アバター','All avatars'))}</small></div>
   <select data-mode="${i}" aria-label="${esc(m.name)}">${opts.map(([v,label])=>choice(v,label,mode)).join('')}</select>
   ${btn('export:'+i,t('書き出し','Export'),'ghost')}${btn('remove:'+i,t('削除','Remove'),'ghost danger')}</div>`).join('')
 return `${section(t('手動登録','Manual registration'),`<div class="row">${btn('import',icon('upload')+t('読み込む','Import'))}${addControl()}</div>`)}
 ${manual?`<div class="panel">${manual}</div>`:''}`
}
function mcpEndpoint(port:number){
 const host='http://127.0.0.1:'
 return `<div id="mcpEndpoint">
   <code id="mcpUrl">${host}${port}/mcp</code>
   ${btn('mcpEdit',t('編集','Edit'),'ghost','aria-controls="mcpEditor"')}
   <div id="mcpEditor" hidden>
     <code>${host}<input id="mcpPort" aria-label="${t('MCP ポート','MCP port')}" type="number" min="1024" max="65535" required value="${port}">/mcp</code>
     ${btn('mcpPort',t('保存','Save'))}${btn('mcpCancel',t('キャンセル','Cancel'),'ghost')}
   </div>
 </div>`
}
function editMcpPort(open:boolean){
 const edit=$<HTMLButtonElement>('[data-action="mcpEdit"]')
 if(!edit)return
 $('#mcpUrl').hidden=edit.hidden=open
 $('#mcpEditor').hidden=!open
 const port=input('mcpPort')
 port.value=String(state.config.mcpPort)
 if(open){port.focus();port.select()}
 else edit.focus()
}
function advanced(){
 const {config:c,receive,remote}=state
 const ports=c.osc?`<small class="mono">127.0.0.1 &nbsp; RX ${receive||'—'} &nbsp; TX ${remote}</small>`:''
 return `${section(t('接続','Connection'),ports)}
 <div class="panel">
   ${toggle('osc',t('OSC 通信','OSC connection'),c.osc,'',btn('oscHelp','?','ghost',`aria-label="${t('OSC の設定方法','OSC setup help')}"`))}
   <div class="entry">
     <h3 class="grow">${t('送信ポート','Send port')}</h3>
     <input id="port" aria-label="OSC port" type="number" min="0" max="65535" placeholder="${t('自動','Auto')}" value="${c.port||''}">${btn('port',t('保存','Save'))}
   </div>
   ${toggle('mcp','MCP',c.mcp,'',mcpEndpoint(c.mcpPort))}
 </div>
 ${profileSettings()}
 ${manualLibrary()}
 ${section(t('通信モニター','Monitor'),`<div class="row">${btn('freeze',frozen?t('再開','Resume'):t('固定','Freeze'))}${btn('clear',t('消去','Clear'))}</div>`)}
 <div class="panel"><div id="stat" class="mono"></div><div id="log"></div></div>`
}
function startupRow(target:'unity'|'vrchat',label:string){
 const modes=[['off',t('オフ','Off')],['ui',t('UIあり','With UI')],['background',t('UIなし','No UI')]] as const
 return `<div class="setting" id="startup-${target}">
   <h3 class="grow" id="launch-${target}">${label}</h3>
   <div class="startup-options" role="group" aria-labelledby="launch-${target}">
     ${modes.map(([mode,name])=>btn('startup:'+target+':'+mode,name,'',`value="${mode}"`)).join('')}
   </div>
 </div>`
}
function settings(){
 const {config}=state
 const languages=[['auto',t('自動','Auto')],['ja','日本語'],['en','English']]
 const languageButtons=languages.map(([code,label])=>{
   const selected=code===(config.locale||'auto')
   return btn('lang:'+code,label,selected?'down':'',`aria-pressed="${selected}" lang="${code==='auto'?lang:code}"`)
 }).join('')
 return `<div class="general">
 <div class="panel">
   ${updatePanel()}
   <div class="setting">
     ${icon('globe',24)}<h3 class="grow" id="language">${t('表示言語','Display language')}</h3>
     <div class="row" role="group" aria-labelledby="language">${languageButtons}</div>
   </div>
   ${toggle('keys',t('マウス・キー操作','Mouse & key bindings'),config.input,'keyboard',
     btn('shortcuts',t('割り当て','Edit keys'),'ghost','aria-haspopup="dialog"'))}
   <div class="setting">
     ${icon('windows',24)}<h3 class="grow" id="focusLabel">${t('ウィンドウ切替','Switch windows')}</h3>
     ${btn('focusKey',focusLabel(config.focusKey),'','aria-haspopup="dialog" aria-labelledby="focusLabel focusKey" id="focusKey"')}
   </div>
   ${toggle('presets',t('対応アバターを自動検出','Detect compatible avatars'),config.presets,'avatar')}
   ${toggle('pauseGimmicksWithCamera',t('VRChatのカメラ使用中は専用ギミックを一時停止','Pause gimmicks while the in-game camera is open'),config.pauseGimmicksWithCamera,'pause')}
   ${toggle('streamOutput',t('ストリーム出力','Stream output'),streamOutput(),'camera')}
 </div>
 <div class="general-links">
   <section>
     ${section(t('自動起動','Automatic startup'))}
     <div class="panel">
       ${startupRow('unity',t('Unity と同時に起動','Launch with Unity'))}
       ${startupRow('vrchat',t('VRChat と同時に起動','Launch with VRChat'))}
     </div>
   </section>
   ${vrchatLink()}
 </div>
 </div>`
}

// The browser preview has its own frame. Only the Windows host sends window state.
let titlebarKey=''
function paintTitlebar(){
 if(!state.window)return
 const {pinned,maximized}=state.window
 const key=[lang,pinned,maximized].join()
 if(key===titlebarKey)return
 titlebarKey=key
 const bar=$('#titlebar')
 bar.hidden=false
 bar.toggleAttribute('data-maximized',maximized)
 function label(action:string,name:string){
   const b=bar.querySelector<HTMLButtonElement>(`[data-action="window:${action}"]`)!
   b.title=name
   b.setAttribute('aria-label',name)
   return b
 }
 const pin=label('pin',t('常に前面に表示','Always on top'))
 pin.setAttribute('aria-pressed',String(pinned))
 if(pinned)pin.title=t('前面固定を解除','Turn off always on top')
 label('minimize',t('最小化','Minimize'))
 label('maximize',maximized?t('元に戻す','Restore'):t('最大化','Maximize'))
 label('close',t('閉じる','Close'))
}
$('#top-edge').onpointerdown=e=>{
 if(e.button===0&&e.isPrimary)rpc('window',{action:(e.target as HTMLElement).dataset.resize}).catch(fail)
}
// Older WebView2 runtimes pass title-bar clicks through instead of handling app-region.
$('#titlebar').onmousedown=e=>{
 if(e.target instanceof Element&&e.target.closest('button,#top-edge'))return
 if(e.button===0)rpc('window',{action:e.detail===2?'maximize':'drag'}).catch(fail)
}

const navButton=(page:string,label:string,current:string)=>btn('go:'+page,label,'',page===current?'aria-current="page"':'')
function navigation(page:string){
 $('nav').innerHTML=
   navButton('deck',t('専用ギミック','Gimmicks'),page)+
   navButton('avatar',t('アバター','Avatar'),page)+
   (state.hasExpressions?navButton('expressions','Expression Menu',page):'')+
   navButton('camera',t('カメラ','Camera'),page)+
   navButton('parameters',t('パラメータ','Parameters'),page)+
   navButton('settings',t('設定','Settings'),page)
}

function subnav(pages:Record<string,string>){
 return `<div class="subnav">${Object.entries(pages).map(([page,label])=>navButton(page,label,tab)).join('')}</div>`
}
function view(page:string){
 if(page==='deck')return deck()
 if(page==='expressions')return expressionView()
 if(page==='settings'){
   return subnav({general:t('一般','General'),appearance:t('外観','Appearance'),advanced:t('詳細設定','Advanced')})+
     (tab==='advanced'?advanced():tab==='appearance'?appearancePanel():settings())
 }
 return (state.config.osc?'':openAdvanced())+(page==='parameters'?parametersView():avatarView())
}
let rememberCloud=true
function vrchatLink(){
 const {avatar,connected,paused,config,hotReload:h}=state
 const ready=avatar&&connected&&config.osc&&!paused
 const status:Record<string,string>={
   preview:t('プレビュー','Preview'),unlinked:t('未連携','Not linked'),idle:t('アバター待ち','Waiting for avatar'),
   expired:t('再連携が必要です','Link again'),pending:t('承認待ち','Awaiting approval'),
   checking:t('確認中','Checking'),waiting:t('次の確認待ち','Waiting for next check'),
   watching:t('通知待ち','Listening'),polling:t('定期確認中','Polling'),sent:t('再読み込みを要求済み','Reload requested'),
   network:t('接続エラー','Connection error'),invalid:t('応答エラー','Invalid response'),
   limited:t('通信制限中','Rate limited'),unavailable:t('アクセスできません','Access unavailable'),
   noWindows:t('Windows 版の準備待ち','Waiting for Windows build'),
   codeExpired:t('コードが無効です','Invalid or expired code'),
   unconfirmed:t('アバターを再確認できません','Could not confirm avatar')
 }
 const label=h.linked?(h.transient?t('今回のみ','This session only'):t('連携済み','Linked')):status[h.status]
 const detail=!config.hotReload?(h.transient?t('未保存','Not saved'):t('この PC に保存済み','Saved on this PC')):
   paused?t('一時停止中','Paused'):status[h.status]
 const cancel=t('キャンセル','Cancel')
 const disabled=h.status==='preview'?'disabled':''
 const link=h.code
   ? `<code class="device-code grow">${esc(h.code)}</code>${btn('openCloud',t('ブラウザーで承認','Approve in browser'),'primary')}${btn('unlinkCloud',icon('cross'),'ghost',`aria-label="${cancel}" title="${cancel}"`)}`
   : h.linked?`<span class="grow">${detail||'—'}${h.version!=null?' · v'+esc(h.version):''}</span>${btn('unlinkCloud',t('連携解除','Unlink'),'ghost')}`
   : h.status==='checking'?btn('unlinkCloud',cancel,'ghost')
   : `<label class="row grow"><input id="rememberCloud" type="checkbox" ${rememberCloud?'checked':''} ${disabled}>${t('この PC に保存','Remember on this PC')}</label>
       ${btn('linkCloud',t('連携する','Link'),'primary',disabled)}`
 const manual=btn('reloadAvatar',icon('sync')+t('再読み込み','Reload'),'',
   `title="${t('着用中のアバターを再読み込み','Reload the current avatar')}" ${ready?'':'disabled'}`)
 return `<section id="vrchatLink">
   ${section(t('VRChat と連携','Link to VRChat'),pill(label||'—',!!h.linked))}
   <div class="panel">
     <div class="setting">${link}</div>
     ${h.code?`<p class="entry">${t('vrchat.com でコードの一致を確認してから承認してください。','Check that the code matches on vrchat.com before approving.')}</p>`:''}
     ${toggle('hotReload',t('ホットリロード','Hot reload'),config.hotReload,'',manual)}
   </div>
 </section>`
}
function render(force=false){
 const s=state, c=s.config
 if(tab==='expressions'&&!s.hasExpressions)tab='deck'
 lang=c.locale||(navigator.language.startsWith('ja')?'ja':'en')
 applyAppearance()
 paintTitlebar()
 paintConnection()
 if(!isCamera(tab))closePreview()
 const errs=s.errors.filter(Boolean)
 if(s.mcpError)errs.push(s.mcpError)
 if(isCamera(tab)&&s.timeline?.error)errs.push(s.timeline.error)
 if(c.osc&&!s.simulation&&s.receive&&s.receive!==9001+2*s.sourceProfile&&!s.windowSlot)errs.push(t('受信ポート '+(9001+2*s.sourceProfile)+' は使用中です。','Receive port '+(9001+2*s.sourceProfile)+' is in use.'))
 if(s.conflicts.length)errs.push(t('重複した操作を除外しました。','Skipped duplicate addresses. ')+s.conflicts.join(', '))
 const alert=$('#alert'), message=errs.join(' ')
 alert.hidden=!message
 if(alert.textContent!==message)alert.textContent=message
 // Preserve the switch under the pointer and any open port fields when a
 // setting changes. Only rebuild a page for changes to its structure.
 const layout=tab==='expressions'?[c.osc,c.port,s.avatar]:tab==='appearance'?[c.locale]:tab==='general'?[c.locale,c.osc,shotBusy(),s.hotReload,!!s.avatar]:
   tab==='advanced'?[c.osc,c.port,c.mcpPort,c.library,c.launchProfiles,s.receive,s.remote]:
   [c,s.generation,s.unity,s.presets,s.avatar,s.receive,s.remote,isCamera(tab)&&cameraSignature()]
 const key=JSON.stringify([tab,lang,layout,s.connected,s.paused,s.hasExpressions])
 if(force||key!==signature){
   // A focused form field must never hide a recording started from MCP.
   const editing=tab!=='expressions'&&!isCamera(tab)&&$('main :is(input:not([data-slider]),select,textarea):focus')
   if(!force&&(pressed||dialog().open||editing))return
   releaseCompass()
   stopTyping()
   const draft=textBox()?.value, sound=input('sound')?.checked
   signature=key
   document.documentElement.lang=lang
   const page=['general','appearance','advanced'].includes(tab)?'settings':tab
   navigation(page)
   if(page==='camera')renderCamera()
   else $('#content').innerHTML=view(page)
   if($('#welcome'))paintLinks($('#welcome'))
   if(tab==='avatar'){textBox().value=draft||'';input('sound').checked=!!sound}
   if(!c.osc||s.paused)document.querySelectorAll<HTMLInputElement|HTMLButtonElement>('[data-hold],#heightBar,#heightValue,.avatar-chat :is(input,textarea,button)').forEach(el=>el.disabled=true)
 }
 paint()
 document.querySelectorAll<HTMLInputElement>('input[type=range]').forEach(paintRange)
}
async function poll(){
 if(busy){refreshQueued=true;return}
 busy=true
 try{
   const previous=tab==='expressions'?snapshot?.expressionMenu:undefined
   const read=rpc('state',{monitor:tab==='advanced',camera:needsCameraState(tab),expressions:tab==='expressions',
     knownExpressionIcons:previous?.icons?[snapshot.generation,previous.revision]:undefined})
   const readId=seq
   const next=await read
   if(snapshot?.avatar!==next.avatar)foldedProfiles.clear()
   snapshot=next
   if(snapshot.expressionMenu&&previous?.icons)snapshot.expressionMenu.icons??=previous.icons
   displayState(readId)
 }catch(e){fail(e)}finally{
   busy=false
   if(refreshQueued){refreshQueued=false;poll()}
 }
}

function go(page:string){
 if(page==='expressions'&&!state.hasExpressions)return
 if(tab==='expressions'&&page!==tab)rpc('closeExpressions').catch(fail)
 $('#toast').hidden=true
 endPress()
 tab=page==='settings'?'general':page
 frozen=false
 render(true)
 if(needsCameraState(tab)||tab==='expressions')poll()
 $('main').scrollTop=0
}
const field=(id:string,label:string,v='')=>`<label>${label}<input id="${id}" required maxlength="100" value="${esc(v)}"></label>`
function create(name=''){
 const keys=['','MouseLeft','MouseRight','MouseMiddle','Mouse4','Mouse5','Space','Alt','Q','E','Digit1','Digit2','Digit3',...Array.from({length:12},(_,i)=>'F'+(i+1))]
 const val=state.params[name]
 const kind=typeof val==='number'?(state.floats.includes(name)?'float':'int'):'toggle'
 const kinds=[['hold',t('押している間','Hold')],['toggle',t('切り替え','Toggle')],['float',t('小数','Float')],['int',t('整数','Int')]]
 $('#fields').innerHTML=`<h2>${t('操作を作成','New control')}</h2>
 ${field('parameter',t('アバターのパラメーター名','Avatar parameter name'),name)}
 ${field('label',t('表示名','Display name'),name.split('/').at(-1))}
 <label>${t('操作','Control')}<select id="kind">${kinds.map(([k,l])=>choice(k,l,kind)).join('')}</select></label>
 <label id="shortcut">${t('ショートカット','Shortcut')}<select id="key">${keys.map(k=>choice(k,k||t('なし','None'), '')).join('')}</select></label>
 <div class="line" id="limits"><label class="grow">Min<input id="min" type="number" step="any" value="0"></label><label class="grow">Max<input id="max" type="number" step="any" value="1"></label></div>
 <label>${t('対象','Match')}<select id="match">
 ${state.avatar?choice('avatar',t('このアバターだけ','Only this avatar'),'avatar'):''}
 ${choice('params',t('このパラメーターを検出','When this parameter exists'),state.avatar?'':'params')}
 ${choice('all',t('すべてのアバター','Any avatar'),'')}</select></label>
 <div class="between">${btn('cancel',t('キャンセル','Cancel'),'ghost')}<button class="primary">${t('登録','Save control')}</button></div><p id="issue" class="danger"></p>`
 $('#editor').dataset.avatar=state.avatar
 input('label').maxLength=64
 input('parameter').maxLength=240
 const updateKind=()=>{
  const k=select('kind').value,slider=['float','int'].includes(k)
  $('#shortcut').hidden=slider
  $('#limits').hidden=!slider
  input('max').value=k==='int'?'255':'1'
 }
 select('kind').onchange=updateKind
 updateKind()
 dialog().showModal()
}
$('#editor').onsubmit=async e=>{
 e.preventDefault()
 if($('#profileNumber'))return saveLaunchProfile()
 if($('#keyList'))return saveShortcuts()
 if($('#focusSelect'))return saveFocusKey()
 const data=(id:string)=>$<HTMLInputElement|HTMLSelectElement>('#'+id).value.trim()
 const p=data('parameter').replace(/^\/avatar\/parameters\//,'')
 const c:Partial<PanelControl>={label:data('label'),kind:data('kind') as PanelControl['kind'],address:PREFIX+p}
 if(!$('#limits').hidden){c.min=Number(data('min'));c.max=Number(data('max'))}else c.key=data('key')
 const m:{name?:string;version:number;controls:Partial<PanelControl>[];avatar?:string;requires?:string[]}={name:c.label,version:1,controls:[c]}
 if(data('match')==='avatar')m.avatar=$('#editor').dataset.avatar
 if(data('match')==='params')m.requires=[p]
 try{
   await rpc('import',{value:m})
   dialog().close()
   await poll()
   go('advanced')
 }catch(error){$('#issue').textContent=errorText(error)}
}
input('file').onchange=async()=>{
 const file=input('file').files?.[0]
 if(!file)return
 try{
   if(file.size>524288)throw new Error('512 KiB max')
   const m=JSON.parse(await file.text())
   await send('import',{value:m},t('登録しました','Imported'))
 }catch(error){fail(error)}
 input('file').value=''
}
async function act(b:HTMLButtonElement){
 const [a,i,mode]=b.dataset.action!.split(':'),index=Number(i)
 const c=state.config
 switch(a){
 case 'window':return send(a,{action:i})
 case 'go':go(i);return
 case 'update':return checkUpdate(i==='apply')
 case 'tracking':return toggleTracking(b)
 case 'inputMode':return setInputMode(i,mode,b)
 case 'connection':return toggleLink()
 case 'route':return toggleLink(index)
 case 'client':return clientClick(index)
 case 'launchEdit':return editLaunchProfile(i===undefined?undefined:index)
 case 'launchRemove':return saveLaunchProfile(true)
 case 'newWindow':return send('newWindow',{profile:index})
 case 'oscHelp':
   $('#fields').innerHTML=oscGuide()+btn('cancel',t('閉じる','Close'))
   dialog().showModal()
   return
 case 'stopStudio':return send(a)
 case 'camera':return cameraAction(i,b)
 case 'streamOutput':return setStreamOutput(!streamOutput())
 case 'pauseGimmicksWithCamera':return optimistic('config',a,!c.pauseGimmicksWithCamera,a,{value:!c.pauseGimmicksWithCamera})
 case 'profile':return toggleProfile(b)
 case 'longrun':return optimistic('','longrunEnabled',!state.longrunEnabled,a,{value:!state.longrunEnabled})
 case 'appearance':return chooseAppearance(i as LookKey,mode as LookChoice)
 case 'osc':case 'hotReload':case 'mcp':case 'presets':return setting(a)
 case 'linkCloud':return send(a,{remember:rememberCloud})
 case 'openCloud':case 'unlinkCloud':return send(a)
 case 'reloadAvatar':return send(a,{avatar:state.avatar},t('再読み込みを要求しました','Reload requested'))
 case 'mcpEdit':return editMcpPort(true)
 case 'mcpCancel':return editMcpPort(false)
 case 'mcpPort':{
   const port=input('mcpPort')
   if(!port.reportValidity())return
   port.blur()
   if(port.valueAsNumber!==c.mcpPort)await send('settings',{mcpPort:port.valueAsNumber},t('保存しました','Saved'))
   if(tab==='advanced')editMcpPort(false)
   return
 }
 case 'port':return send('settings',{port:Number(input(a).value)},t('保存しました','Saved'))
 case 'keys':return setting('input')
 case 'shortcuts':return editShortcuts()
 case 'focusKey':return editFocusKey()
 case 'startup':{
   if((i==='unity'||i==='vrchat')&&(mode==='off'||mode==='ui'||mode==='background')&&mode!==state.startupModes[i])
     return optimistic('startupModes',i,mode,'startup',{target:i,mode})
   return
 }
 case 'lang':{
   const locale=i==='auto'?'':i
   if(locale!==c.locale)return send('settings',{locale})
   return
 }
 case 'toggle':{
   const key=state.active[index].control.address.slice(PREFIX.length)
   const value=state.params[key]!==true
   return optimistic('params',key,value,'toggle',{index,generation:state.generation,value})
 }
 case 'expression':return menuAction(b)
 case 'shapeReset':return menuAction(b,'reset')
 case 'menuExpand':return menuExpand(b,i)
 case 'heightReset':return resetHeight()
 case 'action':{
   const value=Number(b.dataset.slot)
   const data={index,generation:state.generation,value}
   if(value>0)return send('touch',data)
   const {control,bindings}=state.active[index]
   if(!bindings)return
   const key=control.address.slice(PREFIX.length)
   const on=modifierOn(bindings,state.params[key])
   const target=value===-1?0:on?bindings.rest:bindings.modifier.value
   return optimistic('params',key,target,'touch',data)
 }
 case 'new':create();return
 case 'param':go('advanced');create(b.dataset.name);return
 case 'cancel':dialog().close();return
 case 'import':input('file').click();return
 case 'remove':
  if(confirm(t('この登録を削除しますか？','Remove this registration?')))return send('delete',{index})
  return
 case 'export':return send(a,{index})
 case 'draft':case 'chat':return sendChat(a==='chat')
 case 'freeze':frozen=!frozen;b.textContent=frozen?t('再開','Resume'):t('固定','Freeze');return
 case 'clear':frozen=false;signature='';return send(a)
 case 'vector':return sendVector(b)
 }
}
document.addEventListener('click',e=>{
 const b=(e.target as Element).closest<HTMLButtonElement>('[data-action]')
 if(b?.dataset.action)act(b).catch(fail)
})
document.addEventListener('change',e=>{
 const b=e.target
 if(!(b instanceof HTMLInputElement||b instanceof HTMLSelectElement))return
 if(b instanceof HTMLInputElement&&b.id==='rememberCloud'){rememberCloud=b.checked;return}
 if(b instanceof HTMLInputElement&&(b.id==='accentPicker'||b.id==='accentHex')){
   commitAccent(b)?.catch(fail)
   return
 }
 if(isCamera(tab))cameraChange(b).catch(fail)
 if(b.dataset.mode!==undefined){b.blur();send('mode',{index:+b.dataset.mode,value:b.value}).catch(fail)}
 avatarChange(b)
})
document.addEventListener('focusout',e=>{
 if(e.target===textBox())stopTyping()
 if(e.target===input('heightValue'))paintHeight()
 if(e.target===input('accentPicker'))applyAccent(state.config.appearance.accent)
 if(e.target===input('accentHex'))input('accentHex').value=currentAccent().toUpperCase()
})
document.addEventListener('input',e=>{
 const b=e.target
 if(b instanceof HTMLTextAreaElement&&b.id==='text')return chatInput(b)
 if(!(b instanceof HTMLInputElement))return
 if(b.type==='range')paintRange(b)
 if(b.hasAttribute('data-shape-filter'))return filterShapes(b)
 if(b.dataset.node)return menuAxis(b)
 if(b.id==='accentPicker'){
   applyAccent(b.value)
   input('accentHex').value=b.value.toUpperCase()
 }
 if(b.id==='photoDelay'){
   photoDelay=b.valueAsNumber
   $('.photo-controls output').textContent=photoTime(photoDelay)
 }
 if(b.dataset.lens&&b.type==='range')b.nextElementSibling!.textContent=shortVal(+b.value)
 if(b.dataset.slider!==undefined){
   $('#value'+b.dataset.slider).textContent=shortVal(+b.value)
   rpc('touch',{index:+b.dataset.slider,value:+b.value,generation:state.generation}).catch(fail)
 }
 avatarInput(b)
})
function startPress(b:HTMLButtonElement){
 if(!b||b.matches(':disabled')||pressed)return
 const [op,id]=b.dataset.hold!.split(':')
 const axis=op==='axis'?b.parentElement!.querySelector('input'):null
 if(axis&&!axis.reportValidity())return
 const data=op==='touch'?{index:+id,generation:state.generation}:{name:id}
 pressed={b,op,data}
 b.classList.add('down')
 rpc(op,{...data,value:axis?.valueAsNumber??true}).catch(fail)
}
function endPress(){
 if(!pressed)return
 const {b,op,data}=pressed
 pressed=null
 b.classList.remove('down')
 rpc(op,{...data,value:op==='axis'?0:false}).catch(fail)
}
document.addEventListener('pointerdown',e=>{
 const b=(e.target as Element).closest<HTMLButtonElement>('[data-hold]')
 if(!b||b.matches(':disabled')||e.button!==0||!e.isPrimary)return
 e.preventDefault()
 b.setPointerCapture(e.pointerId)
 startPress(b)
})
for(const evt of ['pointerup','pointercancel','lostpointercapture'] as const){
 document.addEventListener(evt,e=>{
   if(e.isPrimary)endPress()
   if(e.target instanceof HTMLInputElement&&e.target.dataset.axis&&+e.target.value!==0)resetAxis(e.target)
 })
}
document.addEventListener('keydown',e=>{
 if(e.target===input('mcpPort')&&['Enter','Escape'].includes(e.key)){
   e.preventDefault()
   if(e.key==='Escape')editMcpPort(false)
   else $('[data-action="mcpPort"]').click()
   return
 }
 if(e.target instanceof HTMLInputElement&&e.target.id==='accentHex'&&['Enter','Escape'].includes(e.key)){
   if(e.key==='Escape')e.target.value=currentAccent().toUpperCase()
   e.target.blur()
   return
 }
 if(e.target instanceof HTMLButtonElement&&e.target.dataset.hold&&[' ','Enter'].includes(e.key)){e.preventDefault();if(!e.repeat)startPress(e.target)}
})
document.addEventListener('keyup',e=>{if([' ','Enter'].includes(e.key))endPress()})
// Moving focus between WebView2 controls can briefly blur the entire document.
// End momentary presses immediately, but allow focus to return inside the app.
let pendingBlur:number
function releasePanel(){
 clearTimeout(pendingBlur)
 releaseCompass()
 stopTyping()
 endPress()
 document.querySelectorAll<HTMLInputElement>('[data-axis]').forEach(b=>{b.value='0';paintRange(b)})
 rpc('blur').catch(fail)
}
window.addEventListener('blur',()=>{
 endPress()
 clearTimeout(pendingBlur)
 pendingBlur=setTimeout(releasePanel,60)
})
window.addEventListener('focus',()=>clearTimeout(pendingBlur))
document.addEventListener('visibilitychange',()=>{if(document.hidden)releasePanel()})
poll()
setInterval(()=>{if(!document.hidden)poll()},450)
