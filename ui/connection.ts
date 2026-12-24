// The title bar and the offline view reflect the same saved set of destinations.
let pendingLinks:number[]|null=null
const launching=new Set<number>()
function requestedLinks(){
 return pendingLinks??(state.config.osc?state.config.oscTargets:[])
}
function clientRunning(id:number){
 return (state.runningProfiles??state.connectedProfiles).includes(id)||state.connectedProfiles.includes(id)
}
// The avatar's own state wins over the process: a client that already answers
// is no longer starting.
function clientPhase(id:number):''|'starting'|'loading'{
 if(state.loadingProfiles?.includes(id))return 'loading'
 if(state.connectedProfiles.includes(id))return ''
 return launching.has(id)||state.startingProfiles?.includes(id)?'starting':''
}
function phaseLabel(phase:'starting'|'loading'){
 return phase==='starting'?t('起動中','Starting'):t('アバターを読み込み中','Loading avatar')
}
function linkLabel(p:LaunchProfile){
 return (p.name?p.name+' · ':'')+'VRChat #'+p.id
}
function paintLinks(group:HTMLElement){
 const {launchProfiles:profiles}=state.config
 const many=profiles.length>1, wanted=requestedLinks()
 const key=JSON.stringify([lang,profiles])
 const view=JSON.stringify([key,wanted,state.connectedProfiles,state.runningProfiles,state.startingProfiles,state.loadingProfiles,[...launching]])
 if(group.dataset.view===view)return
 group.dataset.view=view
 if(group.dataset.key!==key){
   group.dataset.key=key
   group.classList.toggle('multiple',many)
   const rail=$('#link').innerHTML
   if(group.id!=='connection'){
     group.innerHTML='<div class="brand">'+$('#caption').innerHTML+'</div>'+
       (many?'<span class="trunk"></span>':btn('connection',rail,'chain','role="switch"'))+'<div class="destinations"></div>'
   }
   const image=$('#vrcImage').innerHTML
   group.querySelector('.destinations')!.innerHTML=profiles.map(p=>
     '<div class="branch" data-client="'+p.id+'">'+
     (many&&group.id!=='connection'?btn('route:'+p.id,rail,'chain','role="switch"'):'')+
     btn('client:'+p.id,image+(p.name?'<span>'+esc(p.name)+'</span>':''),'client-icon')+'</div>'
   ).join('')
 }
 const all=group.querySelector<HTMLButtonElement>(':scope > .chain')
 const full=wanted.length===profiles.length
 const active=wanted.some(id=>state.connectedProfiles.includes(id))
 const phase=!wanted.length?'off':active?'connected':'waiting'
 group.dataset.status=phase
 if(all){
   all.dataset.status=phase
   all.setAttribute('aria-label',many?t('すべての接続','All connections'):t('VRChat に接続','Connect to VRChat'))
   all.setAttribute('aria-checked',String(full))
   all.classList.toggle('partial',!full&&wanted.length>0)
 }
 if(group.id==='connection'){
   const status=$('#connectionStatus')
   const busy=wanted.map(clientPhase).find(Boolean)
   const text=many?state.connectedProfiles.length+' / '+profiles.length:
     phase==='off'?t('オフ','Off'):busy?phaseLabel(busy):active?t('接続中','Connected'):t('接続待ち','Waiting for VRChat')
   if(status.textContent!==text)status.textContent=text
 }
 group.querySelectorAll<HTMLElement>('.branch').forEach((branch,i)=>{
   const p=profiles[i], on=wanted.includes(p.id)
   const up=clientRunning(p.id), step=clientPhase(p.id)
   const connected=on&&state.connectedProfiles.includes(p.id)
   const status=!on?'off':connected?'connected':'waiting'
   branch.dataset.status=status
   const label=linkLabel(p)
   const link=branch.querySelector<HTMLButtonElement>('.chain')
   if(link){
     link.dataset.status=status
     link.setAttribute('aria-checked',String(on))
     link.setAttribute('aria-label',label+t(' に接続',' connection'))
     link.title=label
   }
   const mark=branch.querySelector<HTMLButtonElement>('.client-icon')!
   mark.classList.toggle('inactive',!up)
   mark.disabled=step==='starting'&&!up
   if((mark.dataset.phase??'')!==step){
     const image=mark.querySelector('i')!
     image.querySelector('svg')?.remove()
     if(step)image.insertAdjacentHTML('beforeend',$('#vrcLoading').innerHTML)
     mark.dataset.phase=step
   }
   mark.title=(step?phaseLabel(step)+' · ':'')+(mark.disabled?label:
     !up?t('起動','Launch')+' · '+label:(on?t('切断','Disconnect'):t('接続','Connect'))+' · '+label)
   mark.setAttribute('aria-label',mark.title)
   if(up)mark.setAttribute('aria-pressed',String(on))
   else mark.removeAttribute('aria-pressed')
 })
}
function paintConnection(){
 const group=$('#connection')
 if(!state.window&&$('#titlebar').contains(group))$('header').prepend(group)
 paintLinks(group)
 if($('#welcome'))paintLinks($('#welcome'))
}
document.querySelector<HTMLElement>('#connection .destinations')!.onwheel=e=>{
 const strip=e.currentTarget as HTMLElement
 if(!e.deltaY||strip.scrollWidth<=strip.clientWidth)return
 e.preventDefault()
 strip.scrollLeft+=e.deltaY
}
async function selectLinks(next:number[]){
 pendingLinks=next
 paintConnection()
 try{
   await rpc('settings',next.length?{osc:true,oscTargets:next}:{osc:false})
   await poll()
 }finally{
   if(pendingLinks===next){
     pendingLinks=null
     paintConnection()
   }
 }
}
function toggleLink(id?:number){
 const wanted=requestedLinks()
 if(id===undefined){
   const ids=state.config.launchProfiles.map(p=>p.id)
   return selectLinks(wanted.length===ids.length?[]:ids)
 }
 return selectLinks(wanted.includes(id)?wanted.filter(v=>v!==id):[...wanted,id])
}
async function clientClick(id:number){
 if(clientRunning(id))return toggleLink(id)
 if(launching.has(id))return
 launching.add(id)
 paintConnection()
 try{
   await rpc('launchVrchat',{profile:id})
   if(!requestedLinks().includes(id))await toggleLink(id)
   else await poll()
 }catch(e){
   if(errorText(e)==='VRChat launcher not found')throw Error(t('VRChat の launch.exe が見つかりません','VRChat launch.exe was not found'))
   throw e
 }finally{
   launching.delete(id)
   paintConnection()
 }
}

function profileSettings(){
 const profiles=state.config.launchProfiles
 const open=t('別ウィンドウで開く','Open in new window')
 const add=btn('launchEdit',icon('add',15)+t('追加','Add'),'ghost',profiles.length>=32?'disabled':'')
 return section(t('VRChat 起動プロフィール','VRChat launch profiles'),add)+
   '<div class="panel launch-list">'+profiles.map(p=>{
     const tx=9000+2*p.id
     const ports='OSC '+(p.id===0&&state.config.port?state.config.port:tx)+' / '+(tx+1)
     return '<div class="entry" data-launch="'+p.id+'"><span class="profile-number">#'+p.id+'</span>'+
       '<h3 class="grow">'+esc(p.name||'VRChat')+'</h3><small>'+ (p.desktop?t('デスクトップ','Desktop')+' · ':'')+ports+'</small>'+
       (state.window?btn('newWindow:'+p.id,icon('external',15),'ghost','title="'+open+'" aria-label="'+open+' #'+p.id+'"'):'')+
       btn('launchEdit:'+p.id,t('編集','Edit'),'ghost')+'</div>'
   }).join('')+'</div>'
}

let editedProfile:number|undefined
function editLaunchProfile(id?:number){
 editedProfile=id
 const profiles=state.config.launchProfiles, current=profiles.find(p=>p.id===id)
 let next=0
 while(profiles.some(p=>p.id===next))next++
 const value=current?.id??next
 $('#fields').innerHTML='<h2>'+t('VRChat 起動プロフィール','VRChat launch profile')+'</h2>'+
   '<label>'+t('プロフィール番号','Profile number')+'<input id="profileNumber" type="number" min="0" max="28267" required value="'+value+'"></label>'+
   '<label>'+t('表示名（任意）','Display name (optional)')+'<input id="profileName" maxlength="40" value="'+esc(current?.name||'')+'"></label>'+
   '<label class="row"><input type="checkbox" id="profileDesktop" '+((current?.desktop??value!==0)?'checked':'')+'>'+t('デスクトップモードで起動','Launch in desktop mode')+'</label>'+
   '<small id="launchOptions" class="mono"></small><p id="issue" class="danger" role="alert" hidden></p>'+
   '<div class="between">'+(current&&profiles.length>1?btn('launchRemove',t('削除','Remove'),'ghost danger'):'<span></span>')+
   '<div class="row">'+btn('cancel',t('キャンセル','Cancel'),'ghost')+'<button class="primary" id="saveProfile">'+t('保存','Save')+'</button></div></div>'
 const options=()=>{
   const n=input('profileNumber').valueAsNumber
   $('#launchOptions').textContent=input('profileNumber').validity.valid?
     '--profile='+n+(input('profileDesktop').checked?' --no-vr':'')+'   ·   OSC '+(9000+n*2)+' / '+(9001+n*2):''
 }
 input('profileNumber').oninput=input('profileDesktop').oninput=options
 options()
 dialog().showModal()
}
async function saveLaunchProfile(remove=false){
 const profiles=state.config.launchProfiles
 const id=input('profileNumber').valueAsNumber
 const profile={id,name:input('profileName').value.trim(),desktop:input('profileDesktop').checked}
 try{
   if(!remove&&profiles.some(p=>p.id!==editedProfile&&p.id===id))throw Error(t('この番号は登録済みです','This profile number is already in use'))
   const next=remove?profiles.filter(p=>p.id!==editedProfile):editedProfile==null?
     [...profiles,profile]:profiles.map(p=>p.id===editedProfile?profile:p)
   await rpc('settings',{launchProfiles:next})
   dialog().close()
   await poll()
 }catch(error){
   $('#issue').hidden=false
   $('#issue').textContent=errorText(error)
 }
}
