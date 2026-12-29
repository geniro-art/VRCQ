// A draft belongs to the dialog. Cancel and Escape never change saved shortcuts.
interface ShortcutRow {
 id:string
 profile:string
 parameter:string
 label:string
 default:string
 key:string
 changed:boolean
 integer:boolean
}
// The desktop and preview both embed the manifest parser's key table.
declare const virtualKeys: string[]
const bindingKeys=['',...virtualKeys.filter(k=>!k.startsWith('VK_')),...virtualKeys.filter(k=>k.startsWith('VK_'))]
let shortcuts:ShortcutRow[]=[]
let draftKeys=new Map<string,string|null>()

function shortcutLabel(key:string):string{
 if(key.includes('+'))return key.split('+').map(shortcutLabel).join(' + ')
 const names:Record<string,string>={
  '':t('割り当てなし','Unassigned'),MouseLeft:t('左クリック','Left click'),MouseRight:t('右クリック','Right click'),
  MouseMiddle:t('ホイール押し込み','Middle click'),Mouse4:t('マウス 4','Mouse 4'),Mouse5:t('マウス 5','Mouse 5')
 }
 return names[key]??key.replace(/^Digit/,'')
}

function shortcutGlyph(key:string):string{
 if(!key)return ''
 if(key.includes('+'))return `<span class="chord">${key.split('+').map(shortcutGlyph).join('')}</span>`
 if(key.startsWith('Mouse')){
   const button:Record<string,string>={
     MouseLeft:'M10 1A7.5 7.5 0 0 0 2.5 8.5v2H10Z',
     MouseRight:'M10 1a7.5 7.5 0 0 1 7.5 7.5v2H10Z',
     Mouse4:'M1 13h2v4H1Z',Mouse5:'M1 7.5h2v4H1Z'
   }
   return `<svg class="mouse-key" aria-hidden="true" width="20" height="24" viewBox="0 0 20 24">
     <rect x="2.5" y="1" width="15" height="22" rx="7.5"/>
     <path d="M2.5 10.5h15M10 1v9.5"/>
     ${button[key]?`<path class="mouse-pressed" d="${button[key]}"/>`:''}
     <rect x="8.5" y="4" width="3" height="5" rx="1.5" class="${key==='MouseMiddle'?'mouse-pressed':'mouse-wheel'}"/>
   </svg>`
 }
 const label=shortcutLabel(key)
 const width=key==='Space'?52:label.length>1?Math.max(38,16+label.length*9):24
 return `<svg class="keycap" aria-hidden="true" width="${width}" height="24" viewBox="0 0 ${width} 24">
   <rect class="key-rim" x="1" y="1" width="${width-2}" height="22" rx="4"/>
   <path fill="none" d="M2 2l4 4M2 22l4-4M${width-2} 2l-4 4M${width-2} 22l-4-4"/>
   <rect x="4.5" y="4.5" width="${width-9}" height="15" rx="3"/>
   <text x="50%" y="${key==='Space'?16:16.5}" font-size="${key==='Space'?12:13}" text-anchor="middle">${esc(label)}</text>
 </svg>`
}

// A key field records what is pressed until Escape, or takes it from a menu.
// `single` has no modifiers, `window` needs a key besides them, and `taps`
// counts quick presses just as the engine does.
type KeyMode=''|'single'|'window'|'taps'
const TAP=350
const MODIFIERS=['Ctrl','Shift','Alt']
const splitKey=(value:string)=>{const mods=value.split('+'),key=mods.pop()!;return {mods,key}}
const joinKey=(mods:string[],key:string)=>key&&!MODIFIERS.includes(key)?[...MODIFIERS.filter(m=>mods.includes(m)),key].join('+'):key
function keyField(id:string,value:string,label:string,{mode='',taps=1,extra=''}:{mode?:KeyMode;taps?:number;extra?:string}={}){
 const name=esc(label),{mods,key}=splitKey(value)
 const keys=bindingKeys.includes(key)?bindingKeys:[...bindingKeys,key]
 const part=(kind:string,v:string|number,on:boolean,text:string)=>`<button type="button" data-${kind}="${v}" aria-pressed="${on}">${text}</button>`
 const parts=(mode==='taps'||mode==='window'?MODIFIERS.map(m=>part('mod',m,mods.includes(m),m)).join(''):'')+
   (mode==='taps'?'<i></i>'+[1,2,3].map(n=>part('tap',n,n===taps,'×'+n)).join(''):'')
 return `<div class="key-field"><button type="button" class="record" id="${id}" value="${esc(value)}" data-record="${mode}" data-taps="${taps}" data-label="${name}" aria-label="${name}: ${esc(shortcutLabel(value))}" ${extra}>${keyFace(value,taps,false)}</button>
   <select class="key-pick" aria-label="${name} · ${t('一覧から選ぶ','Choose from the list')}" title="${t('一覧から選ぶ','Choose from the list')}">${keys.map(k=>choice(k,shortcutLabel(k),key)).join('')}</select>
   ${parts?`<div class="key-parts">${parts}</div>`:''}</div>`
}
function keyFace(value:string,taps:number,waiting:boolean){
 const face=waiting?`<span>${t('キーを押してください','Press a key')}</span>`:
   !value?`<span>${shortcutLabel('')}</span>`:
   `<span class="key-preview">${shortcutGlyph(value)}</span>`+(value.startsWith('Mouse')?`<span>${shortcutLabel(value)}</span>`:'')
 return `<i></i>${face}${taps>1&&!waiting?`<b>×${taps}</b>`:''}`
}
function setKey(field:HTMLButtonElement,value:string,taps=1,waiting=false){
 field.value=value
 field.dataset.taps=String(taps)
 field.innerHTML=keyFace(value,taps,waiting)
 field.setAttribute('aria-label',field.dataset.label+': '+shortcutLabel(value)+(taps>1?' ×'+taps:''))
 const box=field.parentElement!,{mods,key}=splitKey(value),pick=box.querySelector<HTMLSelectElement>('.key-pick')!
 if(![...pick.options].some(o=>o.value===key))pick.add(new Option(shortcutLabel(key),key))
 pick.value=key
 for(const b of box.querySelectorAll<HTMLElement>('[data-mod]'))b.setAttribute('aria-pressed',String(mods.includes(b.dataset.mod!)))
 for(const b of box.querySelectorAll<HTMLElement>('[data-tap]'))b.setAttribute('aria-pressed',String(Number(b.dataset.tap)===taps))
}
let stopRecording:(()=>void)|undefined
function recordKey(field:HTMLButtonElement){
 stopRecording?.()
 const listeners=new AbortController(),options={capture:true,signal:listeners.signal}
 const old=field.value,oldTaps=+field.dataset.taps!,mode=field.dataset.record as KeyMode
 let pressed=false,last=0,modifier=''
 field.focus()
 field.classList.add('recording')
 field.title=t('Escで終了','Esc to stop')
 setKey(field,old,oldTaps,true)
 stopRecording=()=>{
   listeners.abort()
   stopRecording=undefined
   field.classList.remove('recording')
   field.title=''
   if(!pressed)setKey(field,old,oldTaps)
 }
 const take=(key:string)=>{
   const now=performance.now()
   const taps=mode==='taps'&&key===field.value&&pressed&&now-last<=TAP?Math.min(3,+field.dataset.taps!+1):1
   pressed=true
   last=now
   setKey(field,key,taps)
   field.dispatchEvent(new Event('change',{bubbles:true}))
 }
 const held=(e:KeyboardEvent|MouseEvent,key:string)=>mode==='single'?key:joinKey([e.ctrlKey?'Ctrl':'',e.shiftKey?'Shift':'',e.altKey?'Alt':''],key)
 const swallow=(e:Event)=>{e.preventDefault();e.stopImmediatePropagation()}
 window.addEventListener('keydown',e=>{
   if(!field.isConnected)return stopRecording?.()
   swallow(e)
   if(e.repeat)return
   if(e.key==='Escape')return stopRecording?.()
   // The code table is indexed by Windows' own key codes.
   const key=virtualKeys[e.keyCode-1]
   if(!key||key==='Process'||key==='Packet')return
   // A modifier counts by itself only when it is released alone.
   modifier=MODIFIERS.includes(key)?key:''
   if(!modifier||mode==='single')take(held(e,key))
 },options)
 window.addEventListener('keyup',e=>{
   swallow(e)
   if(modifier&&mode!=='single'&&mode!=='window'&&virtualKeys[e.keyCode-1]===modifier)take(modifier)
   modifier=''
 },options)
 window.addEventListener('mousedown',e=>{
   // Elsewhere, a click ends the recording and does what it always does.
   if(!field.contains(e.target as Node))return stopRecording?.()
   swallow(e)
   modifier=''
   if(mode!=='window')take(held(e,['MouseLeft','MouseMiddle','MouseRight','Mouse4','Mouse5'][e.button]))
 },options)
 for(const type of ['mouseup','click','auxclick','contextmenu'] as const)window.addEventListener(type,e=>{
   if(field.contains(e.target as Node))swallow(e)
 },options)
 window.addEventListener('blur',e=>{if(e.target===window)stopRecording?.()},options)
}
function changeKey(field:HTMLButtonElement,value:string,taps=1){
 setKey(field,value,value?taps:1)
 field.dispatchEvent(new Event('change',{bubbles:true}))
}
document.addEventListener('click',e=>{
 const button=(e.target as Element).closest<HTMLButtonElement>('.key-field button')
 if(!button)return
 const field=button.closest('.key-field')!.querySelector<HTMLButtonElement>('.record')!,taps=+field.dataset.taps!
 if(button===field)return recordKey(field)
 const {mods,key}=splitKey(field.value),{mod,tap}=button.dataset
 if(!key)return
 if(tap)changeKey(field,field.value,Number(tap))
 else if(mod)changeKey(field,joinKey(mods.includes(mod)?mods.filter(m=>m!==mod):[...mods,mod],key),taps)
})
document.addEventListener('change',e=>{
 if(!(e.target instanceof HTMLSelectElement)||!e.target.matches('.key-pick'))return
 const field=e.target.parentElement!.querySelector<HTMLButtonElement>('.record')!
 stopRecording?.()
 changeKey(field,field.dataset.record?joinKey(splitKey(field.value).mods,e.target.value):e.target.value,+field.dataset.taps!)
})

function shortcutHint(key:string,hold=false){
 if(!key)return ''
 const label=shortcutLabel(key)
 const hint=hold?t('{0}長押し','Hold {0}',label):label
 const caption=key.startsWith('Mouse')?hint:hold?t('長押し','Hold'):''
 return `<kbd class="key-hint${state.config.input?'':' inactive'}" role="img" aria-label="${esc(hint)}" title="${esc(hint)}">${esc(caption)}${shortcutGlyph(key)}</kbd>`
}

async function editShortcuts(){
 const rows=await rpc('shortcuts') as ShortcutRow[]
 if(!rows.length)return toast(t('操作設定がありません。自動検出をオンにするか、操作を登録してください。','Enable detection or register a control first.'))
 shortcuts=rows
 draftKeys.clear()
 const profiles=[...new Set(rows.map(r=>r.profile))]
 const current=profiles.find(name=>state.active.some(a=>a.source.endsWith(' · '+name)))??profiles[0]
 openDialog(`<div class="between"><h2>${t('キー割り当て','Key bindings')}</h2>
 <select id="keyProfile" aria-label="${t('操作設定','Profile')}">${profiles.map(name=>choice(name,name,current)).join('')}</select></div>
 <p>${t('枠を押してからキーを押すと記録します。Escで終了します。','Select a field, then press a key. Esc stops recording.')}</p>
 <div id="keyList"></div>
 ${issueLine}
 ${dialogActions(btn('resetKeys',t('この設定を初期化','Reset profile'),'ghost'),'saveKeys')}`,{
   setup(){
     select('keyProfile').onchange=showShortcuts
     $('[data-action="resetKeys"]').onclick=()=>{
       for(const row of shortcuts)if(row.profile===select('keyProfile').value)draftKeys.set(row.id,null)
       showShortcuts()
     }
     showShortcuts()
   },
   submit:saveShortcuts,
   closed(){
     shortcuts=[]
     draftKeys.clear()
   }
 })
}
function showShortcuts(){
 const selected=select('keyProfile').value
 const list=$('#keyList')
 list.innerHTML=shortcuts.map((r,i)=>{
   if(r.profile!==selected)return ''
   const current=draftKeys.has(r.id)?draftKeys.get(r.id)??r.default:r.key
   const name=esc(r.label)
   return `<div class="keyRow" data-row="${i}">
    <label for="binding${i}" title="${esc(r.parameter)}"><b>${name}</b><small>${t('初期値','Default')} · ${esc(shortcutLabel(r.default))}</small></label>
    ${keyField('binding'+i,current,r.label,{extra:`data-parameter="${esc(r.parameter)}"`})}
    <button type="button" class="ghost key-reset" title="${t('初期値に戻す','Reset to default')}" aria-label="${name} · ${t('初期値に戻す','Reset')}">↺</button>
   </div>`
 }).join('')
 list.scrollTop=0
 for(const el of list.querySelectorAll<HTMLElement>('.keyRow')){
   const r=shortcuts[Number(el.dataset.row)]
   const field=el.querySelector<HTMLButtonElement>('.record')!
   const reset=el.querySelector<HTMLButtonElement>('.key-reset')!
   const update=()=>{
     const changed=draftKeys.has(r.id)?draftKeys.get(r.id)!==null:r.changed
     reset.disabled=!changed
     el.classList.toggle('custom',changed)
   }
   field.onchange=()=>{
     draftKeys.set(r.id,field.value===r.default?null:field.value)
     update()
   }
   reset.onclick=()=>{setKey(field,r.default);draftKeys.set(r.id,null);update();field.focus()}
   update()
 }
}
async function saveShortcuts(){
 const save=$<HTMLButtonElement>('#saveKeys')
 save.disabled=true
 try{
   if(draftKeys.size)await rpc('setShortcuts',{value:Object.fromEntries(draftKeys)})
   dialog().close()
   await poll()
   toast(t('キー割り当てを保存しました','Key bindings saved'))
 }catch(error){
   const message=errorText(error)
   showIssue(message.includes('different key')?t('同じ整数操作の各ボタンには異なるキーを選んでください。','Choose different keys for actions on the same parameter.'):message)
 }finally{save.disabled=false}
}

function focusLabel(value:string){
 return value?shortcutLabel(value):t('オフ','Off')
}

function editFocusKey(){
 const label=t('ウィンドウ切替','Switch windows')
 openDialog(`<h2>${label}</h2>
   <p>${t('VRChat から VRCQ を開き、もう一度押すと VRChat に戻ります。','Bring VRCQ forward from VRChat. Press again to return to VRChat.')}</p>
   <p>${t('枠を押してからキーを押すと記録します。Escで終了します。','Select a field, then press a key. Esc stops recording.')}</p>
   ${keyField('focusRecord',state.config.focusKey,label,{mode:'window'})}
   ${issueLine}
   ${dialogActions(btn('focusDefault',t('初期値に戻す','Restore default'),'ghost'),'focusSave')}`,{setup:setupFocusKey,submit:saveFocusKey})
}
function setupFocusKey(){
 const field=$<HTMLButtonElement>('#focusRecord')
 const update=()=>{
   const parts=field.value.split('+'),key=parts.pop()!
   const modified=parts.includes('Ctrl')||parts.includes('Alt')
   const issue=!key?'':parts.includes('Alt')&&key==='F4'?t('Alt + F4 は使用できません。','Alt + F4 is unavailable.'):
     !/^(Space|Digit\d|[A-Z]|F([1-9]|1[01]))$/.test(key)?t('英数字、Space、F1〜F11 を使ってください。','Use a letter, digit, Space or F1–F11.'):
     !modified&&!/^F\d+$/.test(key)?t('Ctrl または Alt を選択してください。F キーは単独でも使えます。','Include Ctrl or Alt, or choose a function key.'):''
   showIssue(issue)
   $<HTMLButtonElement>('#focusSave').disabled=!!issue
 }
 field.onchange=update
 $('[data-action="focusDefault"]').onclick=()=>{setKey(field,'Ctrl+Shift+Q');update()}
 update()
}

async function saveFocusKey(){
 const focusKey=$<HTMLButtonElement>('#focusRecord').value
 await commitDialog(()=>rpc('settings',{focusKey}))
}
