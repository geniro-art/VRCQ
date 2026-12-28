// Avatar panel, transient inputs and live OSC feedback.
let filter=''
const textBox = () => $<HTMLTextAreaElement>('#text')
// Keeps an unsent message while a lost connection hides the page.
let chatDraft={text:'',sound:false}

function addParameter(name:string){
 if(name.startsWith('VRCQ/Pose/'))return ''
 const label=t('追加','Add')
 return btn('param',icon('add',15)+label,'',`data-name="${esc(name)}" aria-label="${label} · ${esc(name)}"`)
}

function showParams(){
 const query=filter.toLowerCase()
 const list=Object.entries(state.params).filter(([name])=>name.toLowerCase().includes(query))
 const visible=list.slice(0,250)
 const el=$('#params')
 const key=JSON.stringify([visible,list.length])
 if(el.dataset.version===key)return
 el.dataset.version=key
 const rows=visible.map(([name,value])=>{
   const type=typeof value==='boolean'?'Bool':state.floats.includes(name)?'Float':'Int'
   return `<div class="entry"><b class="grow mono">${esc(name)}</b>${pill(type)}<code>${esc(shortVal(value))}</code>${addParameter(name)}</div>`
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
 return `<div class="panel avatar-chat">
   <textarea id="text" maxlength="144" rows="1" aria-label="${label}" placeholder="${label}"></textarea>
   <div class="row">
     <label class="row"><input type="checkbox" id="sound">${t('通知音','Sound')}</label>
     <label class="row"><input type="checkbox" id="syncTyping" ${syncTyping?'checked':''}>${t('入力中を同期','Sync typing')}</label>
     ${btn('draft',t('下書きを送る','Send draft'))}${btn('chat',t('今すぐ送信','Send now'),'primary','title="Ctrl+Enter" aria-keyshortcuts="Control+Enter"')}
   </div>
 </div>`
}
function inputButtons(){
 const remaining=new Set(state.buttons)
 const hold=(name:string,label:string,symbol:SymbolName|''='',cls='',side='')=>{
   if(!remaining.delete(name))return ''
   const text=(symbol?icon(symbol,16):'')+(name==='Voice'?`<span id="voiceLabel">${esc(label)}</span>`:esc(label))
   const accessible=side?`aria-label="${esc(side+' · '+label)}"`:''
   const hint=name==='Voice'?t('VRChatの設定に応じて、クリックで切り替え、または押している間だけ通話します。','Click to toggle or hold to talk, depending on your VRChat settings.'):
     name==='ToggleSitStand'?t('VRの座位・立位を切り替えます。ワールドの椅子に座る操作には使えません。','Switch seated and standing play in VR. This does not enter a chair in a world.'):
     name==='PanicButton'?t('セーフモードをオンにします。VRChatは状態を通知しないため、確認と解除はクイックメニューで行ってください。','Turns Safe Mode on. VRChat does not report its state, so check it or turn it off in the Quick Menu.'):''
   return btn('',text,cls,`data-hold="button:${esc(name)}" title="${esc(hint?hint+'\n':'')}/input/${esc(name)}" ${accessible}`)
 }
 const side=(key:'Left'|'Right')=>{
   const left=key==='Left'
   const title=left?t('左','Left'):t('右','Right')
   const hand=(action:string,label:string)=>hold(action+key,label,'','',title)
   return `<section class="input-side">
     <h3>${title}</h3>
     ${hold('Look'+key,left?t('左を向く','Turn left'):t('右を向く','Turn right'))}
     ${hold('Comfort'+key,left?t('左にスナップ','Snap left'):t('右にスナップ','Snap right'))}
     ${hand('Grab',t('つかむ','Grab'))}
     ${hand('Use',t('使う','Use'))}
     ${hand('Drop',t('離す','Drop'))}
     ${hand('QuickMenuToggle',t('メニュー','Quick menu'))}
   </section>`
 }
 const utility=hold('AFKToggle','AFK','moon')+hold('PanicButton',t('セーフモードをオン','Enable Safe Mode'),'shield')
 const pad=`<div class="panel input-pad">
   ${side('Left')}
   <section class="input-motion">
     <h3>${t('全身・移動','Motion')}</h3>
     ${hold('Voice',t('マイク','Voice'),'mic')}
     ${hold('ToggleSitStand',t('座位・立位（VR）','Sit / stand (VR)'))}
     <div class="input-body">
       ${hold('Run',t('走る','Run'))}
       ${hold('Jump',t('ジャンプ','Jump'))}
     </div>
     <div class="input-move">
       ${hold('MoveForward',t('前進','Forward'),'arrow','forward')}
       ${hold('MoveLeft',t('左移動','Left'),'arrow','left')}
       ${icon('avatar',22)}
       ${hold('MoveRight',t('右移動','Right'),'arrow','right')}
       ${hold('MoveBackward',t('後退','Back'),'arrow','back')}
     </div>
   </section>
   ${side('Right')}
 </div>`
 const extra=[...remaining].map(name=>hold(name,name.replace(/([a-z])([A-Z])/g,'$1 $2'))).join('')
 return {pad:pad+(extra?`<div class="pads">${extra}</div>`:''),utility}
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
function heightControl(){
 const label=t('アバターの身長','Avatar height')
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
function syncHeight(field:HTMLInputElement,generation:number){
 clearTimeout(heightTimer)
 heightTimer=undefined
 if(!field.isConnected||field.disabled||!field.validity.valid||generation!==state.generation||state.paused||!state.config.osc)return
 const metres=Math.fround(field.valueAsNumber)
 if(metres===state.eyeHeight?.metres)return
 optimistic('eyeHeight','metres',metres,'direct',{name:'/avatar/eyeheight',value:[metres],generation}).catch(fail)
}

function avatarView(){
 const {pad,utility}=inputButtons()
 return `${pad}
 <div class="panel input-utility">${utility}${heightControl()}${heightResetButton()}</div>
 ${chat()}
 ${trackingControls()}`
}

function parametersView(){
 const title=t('パラメータ','Parameters')
 return `<section class="avatar-params stack">
     ${section(title,`<input id="filter" type="search" aria-label="${title}" value="${esc(filter)}" placeholder="${t('名前で検索','Search by name')}">`)}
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
 if(b.dataset.axis)resetAxis(b)
 if(b.id==='heightValue'&&heightTimer!==undefined)syncHeight(input('heightValue'),state.generation)
 if(b instanceof HTMLInputElement&&b.id==='syncTyping'){
   syncTyping=b.checked
   if(!syncTyping)stopTyping()
 }
}

function resetAxis(b:HTMLInputElement|HTMLSelectElement){
 b.value='0'
 if(b instanceof HTMLInputElement)paintRange(b)
 rpc('axis',{name:b.dataset.axis,value:0}).catch(fail)
}

function avatarInput(b:HTMLInputElement){
 if(b.id==='gazeDistance'||b.id==='gazeDistanceBar')setGazeDistance(b)
 if(b.dataset.axis)rpc('axis',{name:b.dataset.axis,value:+b.value}).catch(fail)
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
