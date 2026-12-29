// Avatar panel, transient inputs and live OSC feedback.
let filter=''
const textBox = () => $<HTMLTextAreaElement>('#text')
// Keeps an unsent message while a lost connection hides the page.
let chatDraft={text:'',sound:false}

const matching=()=>Object.entries(state.params).filter(([name])=>name.toLowerCase().includes(filter.toLowerCase()))
/** The parameter a search narrowed the list to, to start a new control with. */
function soleMatch(){
 const list=matching()
 return list.length===1?list[0][0]:''
}
function showParams(){
 const list=matching()
 const visible=list.slice(0,250)
 const el=$('#params')
 const key=JSON.stringify([visible,list.length])
 if(el.dataset.version===key)return
 el.dataset.version=key
 const rows=visible.map(([name,value])=>{
   const type=typeof value==='boolean'?'Bool':state.floats.includes(name)?'Float':'Int'
   return `<div class="entry"><b class="grow mono">${esc(name)}</b>${pill(type)}<code>${esc(shortVal(value))}</code></div>`
 })
 if(!rows.length)rows.push(`<p class="padded">${t('該当するパラメーターがありません','No matching parameters')}</p>`)
 if(list.length>visible.length)rows.push(`<p class="padded">${visible.length} / ${list.length}</p>`)
 el.innerHTML=rows.join('')
}

let syncTyping=true,typingTimer:number|undefined
function stopTyping(){
 if(typingTimer===undefined)return
 clearTimeout(typingTimer)
 typingTimer=undefined
 rpc('typing',{value:false}).catch(fail)
}
function chatInput(field:HTMLTextAreaElement){
 if(!syncTyping||!field.value||field.disabled||state.paused||!state.config.osc)return stopTyping()
 if(typingTimer===undefined)rpc('typing',{value:true}).catch(error=>{
   clearTimeout(typingTimer)
   typingTimer=undefined
   fail(error)
 })
 clearTimeout(typingTimer)
 typingTimer=setTimeout(stopTyping,2000)
}
function chat(){
 const label=t('チャットボックス','Chatbox message')
 return `<section class="panel" data-fold="chat">${foldTitle('chat',t('チャット','Chat'))}<div class="avatar-chat">
   <textarea id="text" maxlength="144" rows="1" aria-label="${label}" placeholder="${label}"></textarea>
   <div class="row">
     <label class="row"><input type="checkbox" id="sound">${t('通知音','Sound')}</label>
     <label class="row"><input type="checkbox" id="syncTyping" ${syncTyping?'checked':''}>${t('入力中を同期','Sync typing')}</label>
     ${btn('draft',t('下書きを送る','Send draft'))}${btn('chat',t('今すぐ送信','Send now'),'primary','title="Ctrl+Enter" aria-keyshortcuts="Control+Enter"')}
   </div>
 </div></section>`
}
function holdButton(name:string,label:string,symbol:SymbolName|''='',cls='',side=''){
 if(!state.buttons.includes(name))return ''
 const text=(symbol?icon(symbol,16):'')+(name==='Voice'?`<span id="voiceLabel">${esc(label)}</span>`:esc(label))
 const accessible=side?`aria-label="${esc(side+' · '+label)}"`:''
 const hint=name==='Voice'?t('VRChatの設定に応じて、クリックで切り替え、または押している間だけ通話します。','Click to toggle or hold to talk, depending on your VRChat settings.'):
   name==='ToggleSitStand'?t('VRの座位・立位を切り替えます。ワールドの椅子に座る操作には使えません。','Switch seated and standing play in VR. This does not enter a chair in a world.'):
   name==='PanicButton'?t('セーフモードをオンにします。VRChatは状態を通知しないため、確認と解除はクイックメニューで行ってください。','Turns Safe Mode on. VRChat does not report its state, so check it or turn it off in the Quick Menu.'):''
 return btn('',text,cls,`data-hold="button:${esc(name)}" title="${esc(hint?hint+'\n':'')}/input/${esc(name)}" ${accessible}`)
}
// Switches, so that the pointer is free for other controls. The engine keeps
// them on until they are clicked again or everything is released.
const latched=(name:string)=>state.held.includes('/input/'+name)
const latchLabel=(name:string)=>latched(name)?t('離す','Drop'):t('つかむ','Grab')
function latchButton(name:string,side=''){
 if(!state.buttons.includes(name))return ''
 return btn('latch:'+name,latchLabel(name),'',`title="/input/${name}" data-side="${esc(side)}" ${state.paused?'disabled':''}`)
}
function paintLatches(){
 document.querySelectorAll<HTMLButtonElement>('[data-action^="latch:"]').forEach(b=>{
   const name=b.dataset.action!.split(':')[1]!,label=latchLabel(name),side=b.dataset.side
   if(b.textContent!==label)b.textContent=label
   if(side)b.setAttribute('aria-label',side+' · '+label)
   b.classList.toggle('on',latched(name))
 })
}
/** Talking to others: voice, the away state, Safe Mode and chat. */
function communicationView(){
 return `<section class="panel" data-fold="voice">${foldTitle('voice',t('マイク・AFK','Voice & AFK'))}<div class="input-utility">
   ${holdButton('Voice',t('マイク','Voice'),'mic')}
   ${holdButton('AFKToggle','AFK','moon')}
   ${holdButton('PanicButton',t('セーフモードをオン','Enable Safe Mode'),'shield')}
 </div></section>
 ${chat()}`
}
function paintMicrophone(){
 const label=$('#voiceLabel')
 if(!label)return
 const muted=state.micMuted
 const text=muted===true?t('マイク ミュート','Mic muted'):muted===false?t('マイク ON','Mic on'):t('マイク','Voice')
 if(label.textContent!==text)label.textContent=text
 const button=label.parentElement!
 if(typeof muted==='boolean')button.setAttribute('aria-pressed',String(!muted))
 else button.removeAttribute('aria-pressed')
}
// VRChat owns this state. A click only asks it to toggle, and the button
// changes once the avatar reports the result.
function paintAfk(){
 const button=$('[data-hold="button:AFKToggle"]')
 if(typeof state.afk==='boolean')button?.setAttribute('aria-pressed',String(state.afk))
 else button?.removeAttribute('aria-pressed')
}
let heightTimer:number|undefined
function heightControl(label=t('アバターの身長','Avatar height')){
 const title=t('目の高さ (m)','Eye height (m)')
 return `<div class="height-control" title="${title}">
    <label for="heightBar">${label}</label>
    <input id="heightBar" type="range" min="0.1" max="5" step="0.01">
    <input id="heightValue" type="number" min="0.1" max="100" step="any" required aria-label="${title}">
    <span>m</span>
 </div>`
}

function heightResetButton(){
 const label=t('身長をリセット','Reset Height')
 return btn('heightReset',icon('reset',16),'ghost height-reset',`disabled title="${label}" aria-label="${label}"`)
}
function paintHeightReset(){
 const {adjustable,defaultMetres}=state.eyeHeight
 $<HTMLButtonElement>('[data-action=heightReset]').disabled=state.paused||!state.config.osc||!adjustable||defaultMetres==null
}

function paintHeight(){
 const bar=input('heightBar'),field=input('heightValue')
 if(!bar)return
 const height=state.eyeHeight
 const low=Math.max(0.1,+(height?.min??0.1).toFixed(3))
 const high=Math.min(100,+(height?.max??100).toFixed(3))
 bar.min=field.min=String(low<high?low:0.1)
 field.max=String(low<high?high:100)
 const metres=+(height?.metres??1.6).toFixed(3)
 if(field!==document.activeElement)field.value=String(metres)
 const value=heightTimer!==undefined&&field.validity.valid?field.valueAsNumber:metres
 bar.max=String(height?.max!=null&&low<high?high:Math.min(100,Math.max(5,value,low+0.01)))
 bar.value=String(value)
 paintRange(bar)
}
/** The size and the eyes stand on the pose page, which also works offline. */
function paintBody(){
 if(!$('#poseEditor'))return
 const off=state.paused||!linked()
 for(const field of document.querySelectorAll<HTMLInputElement>('.pose-size input'))field.disabled=off
 paintHeightReset()
 paintInputResets()
 if(!pressed)paintHeight()
 PoseEditor.paintGaze()
}
function syncHeight(field:HTMLInputElement,generation:number){
 clearTimeout(heightTimer)
 heightTimer=undefined
 if(!field.isConnected||field.disabled||!field.validity.valid||generation!==state.generation||state.paused||!state.config.osc)return
 const metres=Math.fround(field.valueAsNumber)
 if(metres===state.eyeHeight?.metres)return
 optimistic('eyeHeight','metres',metres,'direct',{name:'/avatar/eyeheight',value:[metres],generation}).catch(fail)
}

function parametersView(){
 const title=t('パラメータ','Parameters')
 return `<section class="avatar-params stack">
     ${section(title,`<input id="filter" type="search" aria-label="${title}" value="${esc(filter)}" placeholder="${t('名前で検索','Search by name')}">${btn('param',icon('add',15)+`<span>${t('追加','Add')}</span>`,'',`title="${t('操作を追加','Add control')}"`)}`)}
     <div class="panel" id="params"></div>
   </section>`
}

async function sendChat(immediate:boolean){
 stopTyping()
 const value=textBox().value
 await send('chat',{value,immediate,sound:input('sound').checked},t('送信しました','Sent'))
 if(textBox()?.value===value)textBox().value=''
}

function avatarChange(b:HTMLInputElement|HTMLSelectElement){
 if(b.id==='heightValue'&&heightTimer!==undefined)syncHeight(input('heightValue'),state.generation)
 if(b instanceof HTMLInputElement&&b.id==='syncTyping'){
   syncTyping=b.checked
   if(!syncTyping)stopTyping()
 }
}

function avatarInput(b:HTMLInputElement){
 if(b.id==='filter'){filter=b.value;showParams()}
 if(b.id==='heightBar'){
   const field=input('heightValue')
   field.value=b.value
   syncHeight(field,state.generation)
 }
 if(b.id==='heightValue'){
   clearTimeout(heightTimer)
   const generation=state.generation
   heightTimer=setTimeout(()=>syncHeight(b,generation),300)
   paintHeight()
 }
 if(b.dataset.path)trackingInput(b)
}
