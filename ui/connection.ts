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
     link.setAttribute('aria-label',t('{0} に接続','{0} connection',label))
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
