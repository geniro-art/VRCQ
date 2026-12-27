// Avatar gimmicks: one group per profile, painted in place between rebuilds.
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
const emptyView=(title:string,action='')=>
 `<div class="empty">${welcome}<h1>${title}</h1>${action?`<div class="row">${action}</div>`:''}</div>`
function emptyDeck(){
 const discover=state.hasExpressions?btn('go:expressions',t('Expression Menuを開く','Open Expression Menu'),'primary'):''
 return emptyView(t('操作が見つかりません','No matching controls'),discover)
}

const profileOn=(name:string)=>!state.disabledProfiles.includes(name)
function profileSwitch(name:string){
 const on=profileOn(name)
 return btn('profileSwitch',on?'ON':'OFF','profile-switch',`data-profile="${esc(name)}" aria-label="${esc(name)}" aria-pressed="${on}"`)
}
function switchProfile(name:string){
 const value=!profileOn(name)
 return optimistic('profiles',name,value,'profile',{name,value})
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
 const {active}=state
 if(!active.length)return emptyDeck()
 // Keep the engine's indices when grouping controls by profile.
 const groups=new Map<string,number[]>()
 active.forEach(({source},i)=>{
   if(!groups.has(source))groups.set(source,[])
   groups.get(source)!.push(i)
 })
 const paused=t('VRChatのカメラ使用中は専用ギミックを一時停止します。','Gimmicks are paused while the in-game camera is open.')
 const notice=`<span class="camera-pause" role="img" title="${paused}" aria-label="${paused}" ${state.gimmicksPausedByCamera?'':'hidden'}>${icon('pause',16)}</span>`
 return [...groups].map(([source,indices])=>{
   const first=active[indices[0]]
   const title=first.profile
   const single=indices.length===1&&first.control.label===title
   const showTitle=!single||first.bindings
   const folded=showTitle&&foldedProfiles.has(source)
   const id='profile'+indices[0]
   const heading=showTitle?`<div class="profile-head">
     <h2 class="grow">${btn('profile',esc(title),'ghost',`title="${esc(source)}" data-profile="${esc(source)}" aria-controls="${id}" aria-expanded="${!folded}"`)}</h2>
     <div class="row">${notice}${profileSwitch(title)}</div></div>`:''
   const cards=indices.map(i=>{
     const a=active[i]
     const redundant=!!showTitle&&a.control.label===title&&(single||!!a.bindings)
     return card(a,i,redundant)
   }).join('')
   return `<section class="profile tree">${heading}<div id="${id}" class="profile-list${showTitle?' tree-list':''}" ${folded?'hidden':''}>${cards}</div></section>`
 }).join('')
}

function card({source,control:c,bindings,armed}:ActiveControl,i:number,hideName:boolean){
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
   return `<div class="shortcuts tree-list" id="control${i}">
     ${label?`<div class="entry">${name(label)}</div>`:''}${actions}</div>`
 }
 const hold=c.kind==='hold'
 const action=hold||c.kind==='toggle'
   ? btn(hold?'':`toggle:${i}`,'','',`id="key${i}" ${disabled} ${hold?`data-hold="touch:${i}"`:''}`)
   : `<input type="range" aria-label="${esc(c.label)}" min="${c.min}" max="${c.max}" step="${c.kind==='int'?1:'any'}" data-slider="${i}" ${disabled}><b class="num" id="value${i}"></b>${
     resetButton('controlReset:'+i,c.label,initialLabel())}`
 return row(label,shortcutHint(c.key),action,`id="control${i}"`)
}
const initialLabel=()=>t('読み込み時の値に戻す','Restore initial value')
function resetButton(action:string,label:string,title:string,extra=''){
 return btn(action,icon('reset',15),'ghost reset',`title="${title}" aria-label="${esc(label)} · ${title}" disabled ${extra}`)
}
/** Nothing to do without a known target, or when the value is already there. */
const atTarget=(value:unknown,target?:number|null)=>target==null||typeof value==='number'&&Math.abs(value-target)<1e-4
function resetControl(i:number){
 const c=state.active[i]?.control,target=state.initial[i]
 if(!c||target==null)return
 const value=Math.max(c.min,Math.min(c.max,target)),slider=$('#control'+i).querySelector('input')!
 slider.value=String(value)
 paintRange(slider)
 $('#value'+i).textContent=shortVal(value)
 return send('touch',{index:i,value,generation:state.generation})
}
function modifierOn(bindings:NonNullable<ActiveControl['bindings']>,value:Scalar){
 return value===bindings.modifier.value||bindings.pulses.some(p=>p.modified!=null&&p.modified===value)
}
function paintControls(){
 document.querySelectorAll<HTMLElement>('.camera-pause').forEach(el=>el.hidden=!state.gimmicksPausedByCamera)
 document.querySelectorAll<HTMLButtonElement>('[data-action="profileSwitch"]').forEach(b=>{
   const on=profileOn(b.dataset.profile!)
   b.textContent=on?'ON':'OFF'
   b.setAttribute('aria-pressed',String(on))
 })
 state.active.forEach(({control:c,bindings,armed,profile},i)=>{
  const el=$('#control'+i)
  if(!el)return
  armed=armed&&profileOn(profile)&&!state.gimmicksPausedByCamera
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
    if(atTarget(val,state.initial[i]))el.querySelector<HTMLButtonElement>('.reset')!.disabled=true
  }
 })
}
