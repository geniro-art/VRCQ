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
function rpc(op:'cameraFrame',data:{active:boolean}):Promise<PreviewReply>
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
 contrast:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0ZM12 2v20M15 6v12m3-10v8',
 sun:'M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5',
 droplet:'M12 2C9 6 5 10 5 14.5a7 7 0 1 0 14 0C19 10 15 6 12 2ZM8.5 14.5a3.5 3.5 0 0 0 3.5 3.4',
 timer:'M10 2h4M12 2v3M19 6l2 2M12 9v5l3 2M21 14a9 9 0 1 1-18 0 9 9 0 1 1 18 0Z',
 cross:'M5 5l14 14M5 19 19 5',
 camera:'M3 7h4l2-3h6l2 3h4a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1ZM16 13a4 4 0 1 1-8 0 4 4 0 1 1 8 0Z',
 expand:'M4 9V4h5M15 4h5v5m0 6v5h-5m-6 0H4v-5',
 collapse:'M9 4v5H4M20 9h-5V4M4 15h5v5m6 0v-5h5',
 moon:'M21 13a9 9 0 0 1-10-10 9.1 9.1 0 1 0 10 10Z',
 layers:'M12 3 2 8l10 5 10-5-10-5ZM2 12l10 5 10-5M2 16l10 5 10-5',
 globe:'M2 12a10 10 0 1 0 20 0 10 10 0 1 0-20 0M2 12h20M12 2a16 16 0 0 0 0 20 16 16 0 0 0 0-20Z',
 sliders:'M3 7h3m6 0h9M3 17h9m6 0h3M6 7a3 3 0 1 0 6 0 3 3 0 1 0-6 0m6 10a3 3 0 1 0 6 0 3 3 0 1 0-6 0',
 sync:'M21 3v6h-6M3 21v-6h6M3.5 9a9 9 0 0 1 15-3.3L21 9M3 15l2.5 3.3a9 9 0 0 0 15-3.3',
 avatar:'M8 7a4 4 0 1 0 8 0 4 4 0 1 0-8 0M4 21v-1a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v1',
 arrow:'M12 20V4m-7 7 7-7 7 7',
 down:'m6 9 6 6 6-6',
 mic:'M9 5a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0ZM5 10v1a7 7 0 0 0 14 0v-1M12 18v4',
 shield:'M12 2 4 5v6c0 5 3 8 8 11 5-3 8-6 8-11V5Z',
 keyboard:'M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2ZM6 9h.2M10 9h.2M14 9h.2M18 9h.2M6 12h.2M10 12h.2M14 12h.2M18 12h.2M9 15h6',
 add:'M4 12h16M12 4v16',upload:'M4 15v5h16v-5M12 16V3m-5 5 5-5 5 5',pause:'M8 5v14M16 5v14',
 go:'M6 3v18l14-9Z'
}
type SymbolName=keyof typeof paths
const icon=(name:SymbolName,n=17)=>`<svg aria-hidden="true" width="${n}" height="${n}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="${paths[name]}"/></svg>`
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
   ${openAdvanced('ghost')}
 </section>`
}

function emptyDeck(){
 const title=state.config.osc?t('操作が見つかりません','No matching controls'):t('OSC 通信はオフです','OSC is off')
 return `<div class="empty">${icon('avatar',88)}<h1>${title}</h1><div class="row">${openAdvanced()}</div></div>`
}

function longrunSwitch(){
 const on=state.longrunEnabled
 return btn('longrun',on?'ON':'OFF','longrun-switch',`aria-label="longrun" aria-pressed="${on}"`)
}
function deck(){
 const {config,active}=state
 if(!config.osc)return emptyDeck()
 const guide=state.connected?'':oscGuide()
 if(!active.length)return guide||emptyDeck()
 // Keep the engine's indices when grouping controls by profile.
 const groups=new Map<string,number[]>()
 active.forEach(({source},i)=>{
   if(!groups.has(source))groups.set(source,[])
   groups.get(source)!.push(i)
 })
 const longrun=active.find(a=>a.longrun&&a.bindings)??active.find(a=>a.longrun)
 return [...groups].map(([source,indices])=>{
   const title=source.replace(/^[^·]+ · /,'')
   const first=active[indices[0]]
   const single=indices.length===1&&first.control.label===title
   const switcher=source===longrun?.source
     ? `<div class="row">${title==='longrun'?'':'<small>longrun</small>'}${longrunSwitch()}</div>`:''
   const showTitle=!single||first.bindings||switcher
   const heading=showTitle?`<div class="between">
     <h2 title="${esc(source)}">${icon('layers',20)}${esc(title)}</h2>${switcher}</div>`:''
   const cards=indices.map(i=>card(active[i],i,single&&!!showTitle)).join('')
   return `<section class="profile">${heading}<div class="panel">${cards}</div></section>`
 }).join('')+guide
}

function card({source,control:c,bindings,armed,longrun}:ActiveControl,i:number,hideName:boolean){
 const name=hideName?'':`<h3 title="${esc(source+' · '+c.address)}">${esc(c.label)}</h3>`
 const disabled=state.paused||!armed?'disabled':''
 if(bindings){
   const actions=[bindings.modifier,...bindings.pulses].map((b,n)=>{
     const hint=shortcutLabel(b.key)
     const shortcut=n===0&&b.key?t(hint+'長押し','Hold '+hint):hint
     return btn('action:'+i,`<span>${esc(b.label)}</span><small>${esc(shortcut)}</small>`,'',`aria-label="${esc(b.label)}" data-slot="${n}" ${disabled}`)
   }).join('')
   const release=longrun?'':btn('action:'+i,t('操作を解除','Release'),'ghost',`data-slot="-1" ${disabled}`)
   return `<div class="card shortcuts" id="control${i}">
     ${name||release?`<div class="row">${name}${release}</div>`:''}
     <div class="pads">${actions}</div></div>`
 }
 const key=c.key?pill(shortcutLabel(c.key),state.config.input):''
 const hold=c.kind==='hold'
 const action=hold||c.kind==='toggle'
   ? btn(hold?'':`toggle:${i}`,'','',`id="key${i}" ${disabled} ${hold?`data-hold="touch:${i}"`:''}`)
   : `<input type="range" aria-label="${esc(c.label)}" min="${c.min}" max="${c.max}" step="${c.kind==='int'?1:'any'}" data-slider="${i}" ${disabled}><b class="num" id="value${i}"></b>`
 return `<div class="card row" id="control${i}" role="group" aria-label="${esc(c.label)}">
   <div class="grow">${name}</div>${key}${action}</div>`
}
const shortVal=(v:unknown)=>typeof v==='number'?String(+v.toFixed(4)):String(v??'—')
function paintControls(){
 const longrun=$('[data-action="longrun"]')
 if(longrun){
   longrun.textContent=state.longrunEnabled?'ON':'OFF'
   longrun.setAttribute('aria-pressed',String(state.longrunEnabled))
 }
 state.active.forEach(({control:c,bindings,armed,longrun},i)=>{
  const el=$('#control'+i)
  if(!el)return
  if(longrun){
    armed=armed&&state.longrunEnabled
    el.querySelectorAll<HTMLInputElement|HTMLButtonElement>('button,input').forEach(b=>b.disabled=state.paused||!armed)
  }
  const val=state.params[c.address.slice(PREFIX.length)]
  if(bindings){
    const buttons=el.querySelectorAll('.pads button')
    ;[bindings.modifier,...bindings.pulses].forEach((b,n)=>buttons[n].classList.toggle('down',armed&&(val===b.value||(b.modified!=null&&val===b.modified))))
    buttons[0].setAttribute('aria-pressed',String(armed&&val===bindings.modifier.value))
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
function paint(){
 if(tab==='appearance')return paintAppearance()
 if(tab==='general'||tab==='advanced'){
   document.querySelectorAll<HTMLButtonElement>('[role=switch]').forEach(button=>{
     const key=button.dataset.action
     if(key==='streamOutput'){
       const stream=state.camera?.Streaming
       button.disabled=stream?.schema?.type!=='boolean'||cameraOffline()||shooting()
       button.setAttribute('aria-checked',String(stream?.value===true))
       return
     }
     const on=state.config[key==='keys'?'input':key as SettingKey]
     button.setAttribute('aria-checked',String(on))
   })
   if(tab==='general')for(const target of ['unity','vrchat'] as const){
     document.querySelectorAll<HTMLButtonElement>('#startup-'+target+' button').forEach(button=>{
       button.setAttribute('aria-pressed',String(button.value===state.startupModes[target]))
     })
   }
 }
 if(isCamera(tab))return paintCamera()
 if(tab==='deck'&&state.config.osc)return paintControls()
 if(tab==='avatar'&&!pressed){
   paintHeight()
   return showParams()
 }
 if(tab!=='advanced')return
 const count=$('#stat')
 if(count)count.textContent=`OSC RX ${state.rx} / TX ${state.tx} · OSCQuery HTTP ${state.queryRequests??0} (${t('一覧','trees')} ${state.queryTrees??0})`
 if($('#log')&&!frozen)$('#log').innerHTML=state.log?.map(([d,a,v])=>`<div class="line">${pill(d,d==='RX')}<code class="grow">${esc(a)}</code><code>${esc(v.map(shortVal).join(' '))}</code></div>`).join('')||`<p class="padded">${t('まだ通信がありません。','No messages yet.')}</p>`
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
function advanced(){
 const {config:c,receive,remote}=state
 const ports=c.osc?`<small class="mono">127.0.0.1 &nbsp; RX ${receive||'—'} &nbsp; TX ${remote}</small>`:''
 const options=t('MCP ポート','MCP port')
 return `${section(t('接続','Connection'),ports)}
 <div class="panel">
   ${toggle('osc',t('OSC 通信','OSC connection'),c.osc)}
   <div class="entry">
     <h3 class="grow">${t('送信ポート','Send port')}</h3>
     <input id="port" aria-label="OSC port" type="number" min="0" max="65535" placeholder="${t('自動','Auto')}" value="${c.port||''}">${btn('port',t('保存','Save'))}
   </div>
   ${toggle('mcp','MCP',c.mcp,'',btn('mcpOptions',icon('sliders'),'ghost',`aria-label="${options}" title="${options}" aria-controls="mcpEndpoint" aria-expanded="false"`))}
   <div class="entry" id="mcpEndpoint" hidden>
     <code class="grow">http://127.0.0.1:${c.mcpPort}/mcp</code>
     <input id="mcpPort" aria-label="MCP port" type="number" min="1024" max="65535" value="${c.mcpPort}">${btn('mcpPort',t('保存','Save'))}

   </div>
 </div>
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
   <div class="setting">
     ${icon('globe',24)}<h3 class="grow" id="language">${t('表示言語','Display language')}</h3>
     <div class="row" role="group" aria-labelledby="language">${languageButtons}</div>
   </div>
   ${toggle('keys',t('マウス・キー操作','Mouse & key bindings'),config.input,'keyboard',
     btn('shortcuts',t('割り当て','Edit keys'),'ghost','aria-haspopup="dialog"'))}
   ${toggle('presets',t('対応アバターを自動検出','Detect compatible avatars'),config.presets,'avatar')}
   ${toggle('streamOutput',t('ストリーム出力','Stream output'),state.camera?.Streaming?.value===true,'camera')}
 </div>
 ${section(t('自動起動','Automatic startup'))}
 <div class="panel">
   ${startupRow('unity',t('Unity と同時に起動','Launch with Unity'))}
   ${startupRow('vrchat',t('VRChat と同時に起動','Launch with VRChat'))}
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
$('#caption').onmousedown=e=>{
 if(e.button===0)rpc('window',{action:e.detail===2?'maximize':'drag'}).catch(fail)
}

const navButton=(page:string,label:string,current:string)=>btn('go:'+page,label,'',page===current?'aria-current="page"':'')
const headerButton=(action:string,symbol:SymbolName,label:string,cls='')=>btn(action,icon(symbol)+`<span>${label}</span>`,cls,`aria-label="${label}" title="${label}"`)
function navigation(page:string){
 const {config,connected,paused}=state
 $('nav').innerHTML=
   navButton('deck',t('ギミック操作','Gimmicks'),page)+
   navButton('avatar',t('アバター操作','Avatar'),page)+
   navButton('camera',t('カメラ操作','Camera'),page)+
   navButton('settings',t('設定','Settings'),page)
 const status=!config.osc?t('OSC オフ','OSC off'):paused?t('一時停止中','Paused'):connected?t('接続中','Connected'):t('接続待ち','Waiting')
 const scan=headerButton('refresh','sync',t('再検出','Scan again'))
 const pause=paused?headerButton('pause','go',t('再開','Resume'),'primary'):headerButton('pause','pause',t('一時停止','Pause'))
 $('#connection').innerHTML=`<span class="status ${config.osc&&!paused&&connected?'online':''}">${status}</span>${scan}${config.osc?pause:''}`
}

function subnav(pages:Record<string,string>){
 return `<div class="subnav">${Object.entries(pages).map(([page,label])=>navButton(page,label,tab)).join('')}</div>`
}
function view(page:string){
 if(page==='deck')return deck()
 if(page==='settings'){
   return subnav({general:t('一般','General'),appearance:t('外観','Appearance'),reload:t('ホットリロード','Hot reload'),advanced:t('詳細設定','Advanced'),updates:t('更新','Updates')})+
     (tab==='updates'?updatePanel():tab==='advanced'?advanced():tab==='reload'?hotReload():tab==='appearance'?appearancePanel():settings())
 }
 return (state.config.osc?'':openAdvanced())+avatarView()
}
function hotReload(){
 const {avatar,connected,paused,config,hotReload:h={status:'preview'}}=state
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
 const link=h.code
   ? `<code class="device-code">${esc(h.code)}</code>${btn('openCloud',t('VRChat で承認','Approve in VRChat'),'primary')}${btn('unlinkCloud',t('キャンセル','Cancel'),'ghost')}`
   : h.linked?btn('unlinkCloud',t('連携解除','Unlink'),'ghost')
   : ['preview','checking'].includes(h.status)?'':btn('linkCloud',t('VRChat と連携','Link VRChat'),'primary')
 return `<div class="panel">
   <div class="entry">
     <h3 class="grow">${t('着用中のアバター','Current avatar')}</h3>
     ${btn('reloadAvatar',icon('sync')+t('再読み込み','Reload'),'',ready?'':'disabled')}
   </div>
 </div>
 <div class="panel">
   ${toggle('hotReload',t('Cloud 更新時に自動で再読み込み','Reload on cloud updates'),config.hotReload)}
   ${config.hotReload?`<div class="entry">
     <div class="grow"><h3>VRChat Cloud${h.version!=null?' · v'+esc(h.version):''}</h3></div>
     ${pill(paused&&h.linked?t('一時停止中','Paused'):status[h.status]||'—',h.status==='watching')}
     ${h.linked&&h.transient?pill(t('今回のみ','This session only')):''}
     ${link}
   </div>`:''}
 </div>`
}
function render(force=false){
 const s=state, c=s.config
 lang=c.locale||(navigator.language.startsWith('ja')?'ja':'en')
 applyAppearance()
 paintTitlebar()
 if(!isCamera(tab))closePreview()
 const errs=s.errors.filter(Boolean)
 if(s.mcpError)errs.push(s.mcpError)
 if(isCamera(tab)&&s.timeline?.error)errs.push(s.timeline.error)
 if(c.osc&&!s.simulation&&s.receive&&s.receive!==9001)errs.push(t('受信ポート 9001 を使用できません。9001 を使っているアプリを閉じ、設定 → 詳細設定で OSC 通信を入れ直してください。','Port 9001 is unavailable. Close the app using it and restart OSC in Settings → Advanced.'))
 if(s.conflicts.length)errs.push(t('重複した操作を除外しました。','Skipped duplicate addresses. ')+s.conflicts.join(', '))
 const alert=$('#alert'), message=errs.join(' ')
 alert.hidden=!message
 if(alert.textContent!==message)alert.textContent=message
 // Preserve the switch under the pointer and any open port fields when a
 // setting changes. Only rebuild a page for changes to its structure.
 const layout=tab==='updates'?[shotBusy()]:tab==='appearance'?[c.locale]:tab==='general'?[c.locale,c.osc]:
   tab==='advanced'?[c.osc,c.port,c.mcpPort,c.library,s.receive,s.remote]:
   [c,s.generation,s.unity,s.presets,s.avatar,s.receive,s.remote,tab==='reload'&&s.hotReload,isCamera(tab)&&cameraSignature()]
 const key=JSON.stringify([tab,lang,layout,s.connected,s.paused])
 if(force||key!==signature){
   // A focused form field must never hide a recording started from MCP.
   const editing=!isCamera(tab)&&$('main :is(input:not([data-slider]),select,textarea):focus')
   if(!force&&(pressed||dialog().open||editing))return
   stopTyping()
   const draft=textBox()?.value, sound=input('sound')?.checked
   signature=key
   document.documentElement.lang=lang
   const page=isCamera(tab)?'camera':tab==='deck'?'deck':['general','appearance','advanced','reload','updates'].includes(tab)?'settings':'avatar'
   navigation(page)
   if(page==='camera')renderCamera()
   else $('#content').innerHTML=view(page)
   if(tab==='avatar'){textBox().value=draft||'';input('sound').checked=!!sound}
   if(!c.osc||s.paused)document.querySelectorAll<HTMLInputElement|HTMLButtonElement>('[data-hold],[data-axis],#heightBar,#heightValue,.avatar-chat :is(input,textarea,button),[data-action="vector"]').forEach(el=>el.disabled=true)
 }
 paint()
 document.querySelectorAll<HTMLInputElement>('input[type=range]').forEach(paintRange)
}
async function poll(){
 if(busy){refreshQueued=true;return}
 busy=true
 try{
   const read=rpc('state',{monitor:tab==='advanced',camera:needsCameraState(tab)})
   const readId=seq
   snapshot=await read
   displayState(readId)
 }catch(e){fail(e)}finally{
   busy=false
   if(refreshQueued){refreshQueued=false;poll()}
 }
}

function go(page:string){
 $('#toast').hidden=true
 endPress()
 tab=page==='settings'?'general':page
 frozen=false
 render(true)
 if(needsCameraState(tab))poll()
 if(tab==='updates')void checkUpdate()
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
 if($('#keyList'))return saveShortcuts()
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
 case 'inputGroup':return toggleInputGroup(i,b)
 case 'pause':return optimistic('','paused',!state.paused,a,{value:!state.paused})
 case 'stopStudio':return send(a)
 case 'camera':return cameraAction(i,b)
 case 'streamOutput':return chooseCameraValue('Streaming')
 case 'longrun':return optimistic('','longrunEnabled',!state.longrunEnabled,a,{value:!state.longrunEnabled})
 case 'appearance':return chooseAppearance(i as LookKey,mode as LookChoice)
 case 'osc':case 'hotReload':case 'mcp':case 'presets':return setting(a)
 case 'linkCloud':case 'openCloud':case 'unlinkCloud':return send(a)
 case 'reloadAvatar':return send(a,{avatar:state.avatar},t('再読み込みを要求しました','Reload requested'))
 case 'mcpOptions':{
  const row=$('#mcpEndpoint')
  row.hidden=!row.hidden
  b.setAttribute('aria-expanded',String(!row.hidden))
  return
 }
 case 'mcpPort':case 'port':return send('settings',{[a]:Number(input(a).value)},t('保存しました','Saved'))
 case 'keys':return setting('input')
 case 'shortcuts':return editShortcuts()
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
 case 'action':{
   const value=Number(b.dataset.slot)
   const data={index,generation:state.generation,value}
   if(value>0)return send('touch',data)
   const {control,bindings}=state.active[index]
   if(!bindings)return
   const key=control.address.slice(PREFIX.length)
   const current=state.params[key]
   const on=current===bindings.modifier.value||bindings.pulses.some(p=>p.modified!=null&&p.modified===current)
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
 case 'refresh':return send(a,{},c.osc?t('再検出しています','Scanning'):t('登録を再読み込みしました','Registrations reloaded'))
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
 if(!b||b.disabled||pressed)return
 const [op,id]=b.dataset.hold!.split(':')
 const data=op==='touch'?{index:+id,generation:state.generation}:{name:id}
 pressed={b,op,data}
 b.classList.add('down')
 rpc(op,{...data,value:true}).catch(fail)
}
function endPress(){
 if(!pressed)return
 const {b,op,data}=pressed
 pressed=null
 b.classList.remove('down')
 rpc(op,{...data,value:false}).catch(fail)
}
document.addEventListener('pointerdown',e=>{
 const b=(e.target as Element).closest<HTMLButtonElement>('[data-hold]')
 if(!b||b.disabled||e.button!==0||!e.isPrimary)return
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
