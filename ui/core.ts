const $ = <T extends HTMLElement = HTMLElement>(selector: string) => document.querySelector<T>(selector)!
const input = (id: string) => $<HTMLInputElement>('#'+id)
const select = (id: string) => $<HTMLSelectElement>('#'+id)
const dialog = () => $<HTMLDialogElement>('dialog')

const esc=(x:unknown)=>String(x??'').replace(/[<>&"']/g,c=>({'<':'&lt;','>':'&gt;','&':'&amp;','"':'&quot;',"'":'&#39;'}[c]!))
const PREFIX='/avatar/parameters/'
let lang:Locale, tab='deck', state:UiState, snapshot:UiState, seq=0, signature='', toastTimer:number, busy=false, refreshQueued=false
let frozen=false, pressed:{b:HTMLButtonElement;op:string;data:object}|null=null
const t=(ja:string,en:Phrase,...values:(string|number)[])=>translate(lang,ja,en,phrases[en],values)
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
type EditGroup = 'config' | 'camera' | 'params' | 'eyeHeight' | 'startupModes' | 'appearance' | 'profiles'
type EditValue = Scalar | Preferences['cameraHandles'] | PoseFigure | StartupMode | LookChoice | Preferences['sidebar'] | Preferences['statusPresets'] | string[]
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
    }else if(typeof value==='object'){
      state.config={...state.config,[key]:value}
    }else if(typeof value==='string'){
      state.startupModes={...state.startupModes,[key]:value}
    }else if(group==='camera'){
      if(snapshot.camera?.[key])state.camera={...state.camera,[key]:{...snapshot.camera[key],value}}
    }else if(group==='eyeHeight')state.eyeHeight={...snapshot.eyeHeight,[key]:value}
    else if(group==='params')state.params={...state.params,[key]:value}
    else if(group==='profiles'){
      const others=state.disabledProfiles.filter(name=>name!==key)
      state.disabledProfiles=value?others:[...others,key]
    }else state.config={...state.config,[key]:value}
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

// One dialog at a time. The content goes away with it, so a draft never
// outlives Cancel or Escape. The first heading names the dialog.
interface DialogOptions {
  setup?:()=>void
  submit?:()=>unknown
  closed?:()=>void
}
function openDialog(content:string,{setup,submit,closed}:DialogOptions={}){
  const box=dialog(),fields=$('#fields')
  fields.innerHTML=content
  const title=fields.querySelector<HTMLElement>('h1,h2')
  if(title){
    title.id='dialogTitle'
    box.setAttribute('aria-labelledby',title.id)
  }
  $('#editor').onsubmit=e=>{
    e.preventDefault()
    submit?.()
  }
  box.onclose=()=>{
    if(box.open)return // A late event from the previous dialog.
    box.onclose=null
    box.removeAttribute('aria-labelledby')
    fields.replaceChildren()
    closed?.()
  }
  setup?.()
  box.showModal()
}
const issueLine='<p id="issue" class="danger" role="alert" hidden></p>'
function showIssue(message:string){
  const issue=$('#issue')
  issue.textContent=message
  issue.hidden=!message
}
const dialogActions=(left:string,save:string)=>`<div class="between">${left||'<span></span>'}
 <div class="row">${btn('cancel',t('キャンセル','Cancel'),'ghost')}<button id="${save}" class="primary">${t('保存','Save')}</button></div></div>`
/** Applies a change and closes the dialog, or keeps it open with the reason. */
async function commitDialog(change:()=>Promise<unknown>){
 try{
   await change()
   dialog().close()
   await poll()
   return true
 }catch(error){
   showIssue(errorText(error))
   return false
 }
}
const accountLinked=()=>!!state.hotReload.linked
const setting=(key:SettingKey,value=!state.config[key])=>optimistic('config',key,value,'settings',{[key]:value})
const btn=(a:string,text:string,cls='',extra='')=>`<button type="button" data-action="${a}" class="${cls}" ${extra}>${text}</button>`
const section=(title:string,extra='')=>`<div class="section"><h2>${title}</h2>${extra}</div>`
const pill=(txt:string,on=false)=>`<span class="badge ${on?'on':''}">${esc(txt)}</span>`
const choice=(v:string|number,txt:string,selected:unknown,symbol='')=>`<option value="${esc(v)}" ${v===selected?'selected':''}>${symbol}${esc(txt)}</option>`
/** Every option side by side, one of them pressed. */
const picker=(name:string,title:string,options:readonly (readonly [string,string])[],value:string)=>
 `<div class="choices picker" role="group" aria-label="${title}">${options.map(([key,label])=>
   btn('pick:'+name+':'+key,label,'',`aria-pressed="${key===value}"`)).join('')}</div>`
/** Presses one button of a group whose actions are `group:value`. */
function press(group:string,value:string){
 document.querySelectorAll<HTMLElement>(`[data-action^="${group}:"]`).forEach(b=>
   b.setAttribute('aria-pressed',String(b.dataset.action===group+':'+value)))
}
const toggle=(action:string,title:string,on:boolean,symbol:SymbolName|''='',extra='')=>`<div class="setting">
 ${symbol?icon(symbol,24):''}
 <h3 class="grow">${title}</h3>${extra}
 ${btn(action,'','switch',`role="switch" aria-label="${esc(title)}" aria-checked="${on}"`)}</div>`
const addControl=()=>btn('new',icon('add')+t('操作を追加','Add control'))
const shortVal=(v:unknown)=>typeof v==='number'?String(+v.toFixed(4)):String(v??'—')
function paintRange(field:HTMLInputElement){
 const min=Number(field.min||0),max=Number(field.max||100)
 const fill=(max>min?(field.valueAsNumber-min)/(max-min)*100:0)+'%'
 if(field.style.getPropertyValue('--fill')!==fill)field.style.setProperty('--fill',fill)
}
