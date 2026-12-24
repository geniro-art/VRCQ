'use strict'
// Page routing, polling and the document-wide event handlers.

function paint(){
 if(tab==='appearance')return paintAppearance()
 if(tab==='general'||tab==='advanced')paintSettings()
 if(tab==='general')return paintGeneral()
 if(tab==='advanced')return paintMonitor()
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
 const layout=tab==='expressions'?[c.osc,c.port,s.avatar]:tab==='appearance'?[c.locale]:tab==='general'?[c.locale,c.osc,shotBusy(),s.hotReload,!!s.avatar,s.installed]:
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
 case 'uninstall':return i==='confirm'?uninstall(b):confirmUninstall()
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
