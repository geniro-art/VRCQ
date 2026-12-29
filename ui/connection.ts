// The one VRChat client this window controls, at the bottom of the sidebar and
// in the offline view. Starting another one switches the window to it.
let pendingLink:{id:number;osc:boolean}|null=null
const launching=new Set<number>()
const requestedLink=()=>pendingLink??{id:state.config.activeProfile,osc:state.config.osc}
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
 const {id:active,osc}=requestedLink(),side=group.id==='connection'
 const p=state.config.launchProfiles.find(p=>p.id===active)!
 const connected=osc&&state.connectedProfiles.includes(active)
 const up=clientRunning(active),step=clientPhase(active)
 const view=JSON.stringify([lang,p,osc,connected,up,step])
 if(group.dataset.view===view)return
 group.dataset.view=view
 const key=JSON.stringify([lang,p])
 if(group.dataset.key!==key){
   group.dataset.key=key
   const chain=btn('connection',$('#chain').innerHTML,'chain','role="switch"')
   const pick=t('VRChat 起動プロフィール','VRChat launch profiles')+' · '+esc(linkLabel(p))
   const mark=btn('openClient',$('#vrcImage').innerHTML,'client-icon')+
     btn('linkMenu',(side||p.name?`<span>${esc(p.name||'VRChat')}</span>`:'')+icon('down',14),'client-pick',`popovertarget="linkMenu" aria-haspopup="menu" title="${pick}" aria-label="${pick}"`)
   const focused=group.contains(document.activeElement)?(document.activeElement as HTMLElement).dataset.action:undefined
   if(side)group.querySelector('.destinations')!.innerHTML=mark+chain
   else group.innerHTML=`<div class="brand">${$('#caption').innerHTML}</div>${chain}<div class="destinations">${mark}</div>`
   if(focused)group.querySelector<HTMLElement>(`[data-action="${focused}"]`)?.focus()
 }
 const status=!osc?'off':connected?'connected':'waiting'
 group.dataset.status=status
 const chain=group.querySelector<HTMLButtonElement>('.chain')!
 chain.dataset.status=status
 chain.title=osc?t('切断','Disconnect'):t('接続','Connect')
 chain.setAttribute('aria-label',t('VRChat に接続','Connect to VRChat'))
 chain.setAttribute('aria-checked',String(osc))
 if(side){
   const el=$('#connectionStatus'),text=gameStatus()
   if(el.textContent!==text)el.textContent=text
 }
 const mark=group.querySelector<HTMLButtonElement>('.client-icon')!
 mark.classList.toggle('inactive',!up)
 if((mark.dataset.phase??'')!==step){
   const image=mark.querySelector('i')!
   image.querySelector('svg')?.remove()
   if(step)image.insertAdjacentHTML('beforeend',$('#vrcLoading').innerHTML)
   mark.dataset.phase=step
 }
 mark.title=(step?phaseLabel(step)+' · ':up?'':t('起動','Launch')+' · ')+linkLabel(p)
 mark.setAttribute('aria-label',mark.title)
}
function gameStatus(){
 const {id,osc}=requestedLink(),busy=osc&&clientPhase(id)
 return !osc?t('オフ','Off'):busy?phaseLabel(busy):state.connectedProfiles.includes(id)?t('接続中','Connected'):t('接続待ち','Waiting for VRChat')
}

/** The game in the connection panel. Its one button starts, connects or disconnects it. */
function gameLink(){
 const {id,osc}=requestedLink(),step=clientPhase(id),up=clientRunning(id)
 const [symbol,name]:[SymbolName,string]=!up&&!step?['play',t('起動','Launch')]:osc?['unlink',t('切断','Disconnect')]:['link',t('接続','Connect')]
 return linkRow($('#vrcImage').innerHTML,t('ゲーム','Game'),gameStatus(),linkTool('client:'+id,symbol,name,!up&&step&&osc?'disabled':''))
}
const linkRow=(image:string,name:string,status:string,tools:string)=>
 `<div class="setting link-row"><i>${image}</i><div class="grow"><h3>${name}</h3><small title="${status}">${status}</small></div>${tools}</div>`
const linkTool=(action:string,symbol:SymbolName,name:string,extra='')=>btn(action,icon(symbol,17),'tool',`title="${name}" aria-label="${name}" ${extra}`)

// The name beside either VRChat mark opens the same menu. It only handles profiles.
function linkMenu(){
 const {id}=requestedLink(),profiles=state.config.launchProfiles
 const edit=t('編集','Edit'),open=t('別ウィンドウで開く','Open in new window')
 const tool=(action:string,symbol:SymbolName,name:string)=>btn(action,icon(symbol,15),'tool',`role="menuitem" title="${name}" aria-label="${name}"`)
 return `<div role="group" aria-label="${t('VRChat 起動プロフィール','VRChat launch profiles')}">${profiles.map(p=>
   `<div class="profile-row">${btn('useProfile:'+p.id,`${p.id===id?icon('check',15):'<i></i>'}<span class="grow">${esc(p.name||'VRChat')}</span><small>#${p.id}</small>`,'',
     `role="menuitemradio" aria-checked="${p.id===id}"`)}${
     state.window?tool('newWindow:'+p.id,'external',open+' #'+p.id):''}${tool('launchEdit:'+p.id,'edit',edit+' #'+p.id)}</div>`).join('')}${
   btn('launchEdit',icon('add',15)+t('プロフィールを追加','Add profile'),'',`role="menuitem" ${profiles.length>=32?'disabled':''}`)}</div>`
}
function paintLinkMenu(){
 const menu=$('#linkMenu')
 if(!menu.matches(':popover-open'))return
 const html=linkMenu()
 if(menu.dataset.version===html)return
 const focused=menu.contains(document.activeElement)?(document.activeElement as HTMLElement).dataset.action:undefined
 fill(menu,html)
 if(focused)menu.querySelector<HTMLElement>(`[data-action="${focused}"]`)?.focus()
}
/** The browser opens the menu after this click. */
function placeLinkMenu(b:HTMLElement){
 const box=b.closest('.destinations')!.getBoundingClientRect(),menu=$('#linkMenu'),side=!!b.closest('#connection')
 const width=Math.min(250,innerWidth-16),left=side?box.left+6:box.left+box.width/2-width/2
 fill(menu,linkMenu())
 menu.style.width=width+'px'
 menu.style.left=Math.max(8,Math.min(left,innerWidth-width-8))+'px'
 menu.style.top=side?'auto':box.bottom+6+'px'
 menu.style.bottom=side?innerHeight-box.top+6+'px':'auto'
}
$('#linkMenu').addEventListener('click',e=>{
 if((e.target as Element).closest('button'))$('#linkMenu').hidePopover()
})
$('#linkMenu').onkeydown=e=>{
 if(e.key!=='ArrowDown'&&e.key!=='ArrowUp')return
 e.preventDefault()
 const items=[...$('#linkMenu').querySelectorAll<HTMLButtonElement>('button:enabled')]
 const at=items.indexOf(document.activeElement as HTMLButtonElement)
 items[(at+(e.key==='ArrowDown'?1:at<0?0:-1)+items.length)%items.length]?.focus()
}
/** The browser opens the panel after this click, always at the bottom left. */
function placeLinkPanel(){
 const box=$('#connection').getBoundingClientRect(),panel=$('#linkPanel')
 fillLinkPanel()
 panel.style.left=box.left+6+'px'
 panel.style.bottom=innerHeight-box.top+6+'px'
}
function fillLinkPanel(){
 const panel=$('#linkPanel'),html=vrchatLink()
 if(panel.dataset.version!==html){
   const active=panel.contains(document.activeElement)?document.activeElement as HTMLElement:null
   const focused=active&&(active.id?'#'+active.id:`[data-action="${active.dataset.action}"]`)
   fill(panel,html)
   if(focused)panel.querySelector<HTMLElement>(focused)?.focus()
 }
 paintSettings()
}
$('#linkPanel').addEventListener('toggle',e=>{if((e as ToggleEvent).newState==='closed')fill($('#linkPanel'),'')})
addEventListener('resize',()=>{for(const el of [$('#linkMenu'),$('#linkPanel')])if(el.matches(':popover-open'))el.hidePopover()})
function paintConnection(){
 paintLinks($('#connection'))
 document.querySelectorAll<HTMLElement>(':is(#welcome,.welcome)').forEach(paintLinks)
 paintLinkMenu()
 if($('#linkPanel').matches(':popover-open'))fillLinkPanel()
}
async function selectLink(id:number,osc:boolean){
 const next=pendingLink={id,osc}
 paintConnection()
 try{
   await rpc('settings',{osc,activeProfile:id})
   await poll()
 }finally{
   if(pendingLink===next){
     pendingLink=null
     paintConnection()
   }
 }
}
function toggleLink(){
 const {id,osc}=requestedLink()
 return selectLink(id,!osc)
}
/** The VRChat mark starts the game. It never disconnects one that is running. */
async function openClient(){
 const {id,osc}=requestedLink()
 if(osc&&(clientRunning(id)||clientPhase(id)))return
 return clientClick(id)
}
async function clientClick(id:number){
 const current=requestedLink()
 if(clientRunning(id)||clientPhase(id))return selectLink(id,id===current.id?!current.osc:true)
 launching.add(id)
 paintConnection()
 try{
   await rpc('launchVrchat',{profile:id})
   await selectLink(id,true)
 }catch(e){
   if(errorText(e)==='VRChat launcher not found')throw Error(t('VRChat の launch.exe が見つかりません','VRChat launch.exe was not found'))
   throw e
 }finally{
   launching.delete(id)
   paintConnection()
 }
}
