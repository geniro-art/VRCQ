// Page routing, polling and the document-wide event handlers.

// User, Friends and Worlds need only the linked account. Every other page but VRChat
// and Settings needs the running game. Until it answers, they all show the
// connection view while the navigation stays the same.
const linked=()=>state.config.osc&&state.connected
const isSettings=(page:string)=>['general','appearance','advanced'].includes(page)

function paint(){
 paintPage(tab)
 sidePages().forEach(paintPage)
}
function paintPage(tab:string){
 if(tab==='appearance')return paintAppearance()
 if(tab==='general'||tab==='advanced')paintSettings()
 if(tab==='vrchat')return paintSettings()
 if(tab==='general')return paintGeneral()
 if(tab==='advanced')return paintMonitor()
 if(tab==='user')return paintUser()
 if(tab==='friends')return paintFriends()
 if(tab==='worlds')return paintWorlds()
 if(tab==='pose')return PoseEditor.paint()
 if(!linked())return
 if(tab==='wardrobe')return paintWardrobe()
 if(isCamera(tab))return paintCamera()
 if(tab==='expressions')return paintExpressions()
 if(tab==='deck')return paintControls()
 if(tab==='avatar'){
   paintMicrophone()
   paintAfk()
   paintHeightReset()
   paintInputResets()
   if(!pressed)paintHeight()
   return
 }
 if(tab==='parameters')return showParams()
}

const pageNames=():Record<string,string>=>({
 avatars:t('アバター','Avatar'),deck:t('専用ギミック','Gimmicks'),avatar:t('操作','Controls'),pose:t('ポーズ','Pose'),wardrobe:t('着替え','Wardrobe'),expressions:'Expression',camera:t('カメラ','Camera'),
 parameters:t('パラメータ','Parameters'),user:t('ユーザー','User'),friends:t('フレンド','Friends'),worlds:t('ワールド','Worlds'),vrchat:t('接続','Connect'),settings:t('設定','Settings')
})

// A wide window shows more pages beside the open one, in the order chosen in Settings. The open
// page keeps at least the first width. Keep both in sync with .side in style.css.
const MAIN_WIDTH=740,SIDE_WIDTH=360
/** The panels switched on that have something to show, whether or not they fit. */
function readyPanels(){
 const available:Record<string,unknown>={
   deck:linked()&&state.active.length,friends:accountLinked(),wardrobe:linked()&&accountLinked(),
   worlds:accountLinked(),parameters:linked(),user:accountLinked()
 }
 return state.config.panels.filter(page=>available[page])
}
function sidePages(){
 if(!state)return []
 return readyPanels().filter(page=>page!==tab)
   .slice(0,Math.max(0,Math.floor((innerWidth-sidebarSpace()-MAIN_WIDTH)/SIDE_WIDTH)))
}
const views:Record<string,()=>string>={
 deck,friends:friendsView,user:userView,worlds:worldsView,wardrobe:wardrobeView,parameters:parametersView,expressions:expressionView
}
function sideView(page:string){
 const name=pageNames()[page]
 return `<h2>${btn('go:'+page,name+icon('chevron',14),'ghost')}</h2>${views[page]()}`
}
/** Rebuilds only what changed, so scrolling and typing in the others survive. */
function renderSides(){
 const root=$('#sides'),pages=sidePages()
 const panes=new Map([...root.querySelectorAll<HTMLElement>('.side')].map(el=>[el.dataset.page!,el]))
 for(const [page,el] of panes)if(!pages.includes(page)){
   if(pressed&&el.contains(pressed.b))endPress()
   el.remove()
 }
 pages.forEach((page,i)=>{
   let el=panes.get(page)
   if(!el){
     el=document.createElement('aside')
     el.className='side'
     el.dataset.page=page
   }
   if(root.children[i]!==el)root.insertBefore(el,root.children[i]??null)
   const key=JSON.stringify([lang,pageLayout(page),state.paused])
   if(el.dataset.key===key||(el.dataset.key&&(pressed||el.querySelector(':is(input:not([data-slider]),select):focus'))))return
   el.dataset.key=key
   el.setAttribute('aria-label',pageNames()[page])
   el.innerHTML=sideView(page)
 })
}

function view(page:string){
 if(page==='pose')return PoseEditor.html()
 if(page==='settings'){
   return tab==='advanced'?advanced():tab==='appearance'?appearancePanel():settings()
 }
 if(page==='vrchat')return `<div class="general vrchat">${vrchatLink()}</div>`
 // Changing avatars needs the game as well as the account.
 if((page==='wardrobe'||!isCloud(page))&&!linked())return welcome
 if(isCloud(page)&&!accountLinked())return linkPrompt()
 return (views[page]??avatarView)()
}
// Preserve the switch under the pointer and any open port fields when a
// setting changes. Only rebuild a page for changes to its structure.
function pageLayout(page:string):unknown[]{
 const s=state,c=s.config
 if(page==='pose')return []
 if(isCloud(page))return [c.osc]
 if(page==='expressions')return [c.osc,c.port,s.avatar]
 if(page==='appearance')return [c.locale]
 if(page==='general')return [c.locale,c.osc,shotBusy(),s.installed,s.packaged]
 if(page==='vrchat')return [c.port,c.launchProfiles,requestedLink(),gameStatus(),clientRunning(c.activeProfile),s.hotReload,!!s.avatar,!!s.window]
 if(page==='advanced')return [c.osc,c.port,c.mcpPort,c.library,s.receive,s.remote]
 return [accountLinked(),c,s.generation,s.unity,s.presets,s.avatar,s.receive,s.remote,isCamera(page)&&cameraSignature()]
}
function render(force=false){
 const s=state, c=s.config
 lang=c.locale||systemLocale()
 applyAppearance()
 paintTitlebar()
 paintConnection()
 PoseEditor.paintLive()
 if(!isCamera(tab)||!linked())closePreview()
 const errs=s.errors.filter(Boolean)
 if(s.mcpError)errs.push(s.mcpError)
 if(isCamera(tab)&&s.timeline?.error)errs.push(s.timeline.error)
 if(c.osc&&!s.simulation&&s.receive&&s.receive!==9001+2*s.sourceProfile&&!s.windowSlot)errs.push(t('受信ポート {0} は使用中です。','Receive port {0} is in use.',9001+2*s.sourceProfile))
 if(s.conflicts.length)errs.push(t('重複した操作を除外しました。','Skipped duplicate addresses. ')+s.conflicts.join(', '))
 const alert=$('#alert'), message=errs.join(' ')
 alert.hidden=!message
 if(alert.textContent!==message)alert.textContent=message
 const key=JSON.stringify([tab,lang,pageLayout(tab),isCloud(tab)&&accountLinked(),s.connected,s.paused,s.hasExpressions])
 renderSidebar()
 // First, so that a page moving to the middle never exists twice.
 renderSides()
 if(force||key!==signature){
   // A focused form field must never hide a recording started from MCP.
   // Without a connection there is nothing left to edit outside Settings.
   const editing=(linked()||isSettings(tab)||tab==='vrchat'||isCloud(tab))&&tab!=='expressions'&&!isCamera(tab)&&$('main :is(input:not([data-slider]),select,textarea):focus-within')
   if(!force&&(pressed||dialog().open||editing))return
   releaseCompass()
   stopTyping()
   if(tab!=='avatar')chatDraft={text:'',sound:false}
   else if(textBox())chatDraft={text:textBox().value,sound:input('sound').checked}
   signature=key
   document.documentElement.lang=lang
   const page=isSettings(tab)?'settings':tab
   PoseEditor.closeScene()
   if(page==='camera'&&linked())renderCamera()
   else $('#content').innerHTML=view(page)
   if($('#welcome'))paintLinks($('#welcome'))
   if(textBox()){textBox().value=chatDraft.text;input('sound').checked=chatDraft.sound}
   if(s.paused)document.querySelectorAll<HTMLInputElement|HTMLButtonElement>('[data-hold],#heightBar,#heightValue,.avatar-chat :is(input,textarea,button)').forEach(el=>el.disabled=true)
 }
 paintCount()
 paint()
 document.querySelectorAll<HTMLInputElement>('input[type=range]').forEach(paintRange)
}
async function poll(){
 if(busy){refreshQueued=true;return}
 busy=true
 try{
   const previous=tab==='expressions'?snapshot?.expressionMenu:undefined
   const read=rpc('state',{monitor:tab==='advanced',camera:needsCameraState(tab),expressions:tab==='expressions',...cloudRequest(),
     knownExpressionIcons:previous?.icons?[snapshot.generation,previous.revision]:undefined})
   const readId=seq
   const next=await read
   if(snapshot?.avatar!==next.avatar)foldedProfiles.clear()
   // Another profile has another account. Nothing typed for one may reach the other.
   if(snapshot&&snapshot.config.activeProfile!==next.config.activeProfile)receiveCloud(null)
   snapshot=next
   if(snapshot.expressionMenu&&previous?.icons)snapshot.expressionMenu.icons??=previous.icons
   receiveCloud(next.cloud)
   displayState(readId)
 }catch(e){fail(e)}finally{
   busy=false
   if(refreshQueued){refreshQueued=false;poll()}
 }
}

function go(page:string){
 if(tab==='expressions'&&page!==tab)rpc('closeExpressions').catch(fail)
 $('#toast').hidden=true
 endPress()
 tab=page==='settings'?'general':page==='avatars'?AVATAR_PAGES[0]!:page
 frozen=false
 render(true)
 if(needsCameraState(tab)||tab==='expressions'||isCloud(tab))poll()
 $('main').scrollTop=0
}
async function act(b:HTMLButtonElement){
 const [a,i,mode]=b.dataset.action!.split(':'),index=Number(i)
 const c=state.config
 switch(a){
 case 'window':return send(a,{action:i})
 case 'go':go(i);return
 case 'pose':return PoseEditor.action(i,mode)
 case 'sidebar':return toggleSidebar()
 case 'branch':return toggleBranch(i)
 case 'update':return checkUpdate(i==='apply')
 case 'tracking':return toggleTracking(b)
 case 'inputMode':return setInputMode(i,mode,b)
 case 'gazeMode':return setGazeMode(i)
 case 'connection':return toggleLink()
 case 'useProfile':return selectLink(index,state.config.osc)
 case 'sidePanel':return toggleSidePanel(i)
 case 'linkMenu':return placeLinkMenu(b)
 case 'openClient':return openClient()
 case 'client':return clientClick(index)
 case 'launchEdit':return editLaunchProfile(i===undefined?undefined:index)
 case 'launchRemove':return saveLaunchProfile(true)
 case 'newWindow':return send('newWindow',{profile:index})
 case 'oscHelp':
   return openDialog(oscGuide()+btn('cancel',t('閉じる','Close')))
 case 'stopStudio':return send(a)
 case 'camera':return cameraAction(i,b)
 case 'streamOutput':return setStreamOutput(!streamOutput())
 case 'pauseGimmicksWithCamera':return optimistic('config',a,!c.pauseGimmicksWithCamera,a,{value:!c.pauseGimmicksWithCamera})
 case 'profile':return toggleProfile(b)
 case 'profileSwitch':return switchProfile(b.dataset.profile!)
 case 'appearance':return chooseAppearance(i as LookKey,mode as LookChoice)
 case 'osc':case 'hotReload':case 'mcp':case 'presets':return setting(a)
 case 'linkCloud':return send(a,{remember:rememberCloud,qr:i==='qr'})
 case 'openCloud':case 'unlinkCloud':return send(a)
 case 'reloadAvatar':return send(a,{avatar:state.avatar},t('再読み込みを要求しました','Reload requested'))
 case 'wear':return wear(b)
 case 'profileSave':return saveProfile(b)
 case 'presetAdd':return addPreset(b)
 case 'messageUse':return useMessage(b)
 case 'presetUse':return usePreset(index,b)
 case 'presetRemove':return savePresets(c.statusPresets.filter((_,n)=>n!==index))
 case 'profileReset':return resetProfile(b)
 case 'cloud':return cloudAction(i,b)
 case 'cloudList':return chooseList(i,mode)
 case 'cloudRefresh':return refreshList(i,b)
 case 'pick':return pick(i,mode)
 case 'openWorld':return openWorld(b.dataset.id!)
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
 case 'uninstall':return i==='confirm'?uninstall(b):confirmUninstall()
 case 'startup':{
   if((i==='unity'||i==='vrchat')&&(mode==='off'||mode==='ui'||mode==='background')&&mode!==state.startupModes[i])
     return optimistic('startupModes',i,mode,'startup',{target:i,mode})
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
 case 'controlReset':return resetControl(index)
 case 'axisReset':return resetMenuAxis(b)
 case 'inputReset':return resetInputs(i)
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
 if(b.id==='languageSelect'){b.blur();send('settings',{locale:b.value}).catch(error=>{render(true);fail(error)});return}
 if(b.id==='themeSelect'){chooseAppearance('theme',b.value as Appearance['theme'])?.catch(fail);return}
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
 if((b instanceof HTMLInputElement||b instanceof HTMLTextAreaElement||b instanceof HTMLSelectElement)&&b.dataset.profile)
   return editProfile(b.dataset.profile as ProfileField,b.value)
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
   paintCamera()
 }
 if(b.dataset.lens&&b.type==='range')b.nextElementSibling!.textContent=lensValue(+b.value)
 if(b.dataset.slider!==undefined){
   $('#value'+b.dataset.slider).textContent=shortVal(+b.value)
   rpc('touch',{index:+b.dataset.slider,value:+b.value,generation:state.generation}).catch(fail)
 }
 if(b.dataset.filter)return filterCloud(b.dataset.filter,b.value)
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
 // Enter that confirms a Japanese conversion never sends.
 if((e.target as Element).id==='text'&&e.key==='Enter'&&e.ctrlKey&&!e.isComposing){
   e.preventDefault()
   if(!e.repeat)$('[data-action="chat"]').click()
   return
 }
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
let resizing=0
window.addEventListener('resize',()=>{
 cancelAnimationFrame(resizing)
 resizing=requestAnimationFrame(()=>{
   if(!state)return
   const before=$('#sides').childElementCount
   render()
   if($('#sides').childElementCount>before)poll()
 })
})
poll()
setInterval(()=>{if(!document.hidden)poll()},450)
