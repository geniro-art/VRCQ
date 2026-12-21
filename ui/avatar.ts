'use strict'
// Avatar panel, transient inputs and live OSC feedback.
let filter=''
const textBox = () => $<HTMLTextAreaElement>('#text')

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
   const add=btn('param',icon('add',15)+t('追加','Add'),'',`data-name="${esc(name)}"`)
   return `<div class="entry"><b class="grow mono">${esc(name)}</b>${pill(type)}<code>${esc(shortVal(value))}</code>${add}</div>`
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
     ${btn('draft',t('下書きを送る','Send draft'))}${btn('chat',t('今すぐ送信','Send now'),'primary')}
   </div>
 </div>`
}
const vectors=new Map<string,string>()
function vectorRow(path:string,label:string,count:number,example=Array(count).fill('0').join(', ')){
 const send=t('送信','Send')
 return `<div class="entry vector">
   <label title="${path}"><span>${label}</span><input data-path="${path}" data-count="${count}" placeholder="${example}" value="${esc(vectors.get(path))}"></label>
   ${btn('vector',send,'',`aria-label="${label} ${send}"`)}</div>`
}
function inputButtons(){
 const remaining=new Set(state.buttons)
 const hold=(name:string,label:string,symbol:SymbolName|''='',cls='',side='')=>{
   if(!remaining.delete(name))return ''
   const text=(symbol?icon(symbol,16):'')+esc(label)
   const accessible=side?`aria-label="${esc(side+' · '+label)}"`:''
   return btn('',text,cls,`data-hold="button:${esc(name)}" title="/input/${esc(name)}" ${accessible}`)
 }
 const side=(key:'Left'|'Right')=>{
   const ja=key==='Left'?'左':'右',en=key.toLowerCase()
   const title=t(ja,key)
   const hand=(action:string,label:string)=>hold(action+key,label,'','',title)
   return `<section class="input-side">
     <h3>${title}</h3>
     ${hold('Look'+key,t(ja+'を向く','Turn '+en))}
     ${hold('Comfort'+key,t(ja+'にスナップ','Snap '+en))}
     ${hand('Grab',t('つかむ','Grab'))}
     ${hand('Use',t('使う','Use'))}
     ${hand('Drop',t('離す','Drop'))}
     ${hand('QuickMenuToggle',t('メニュー','Quick menu'))}
   </section>`
 }
 const utility=hold('AFKToggle','AFK','moon')+hold('PanicButton',t('セーフモード','Safe mode'),'shield')
 const pad=`<div class="panel input-pad">
   ${side('Left')}
   <section class="input-motion">
     <h3>${t('全身・移動','Motion')}</h3>
     ${hold('Voice',t('マイク','Voice'),'mic')}
     ${hold('ToggleSitStand',t('座る・立つ','Sit / stand'))}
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
const closedInputGroups=new Set<string>()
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

function inputs(){
 const {pad,utility}=inputButtons()
 const trackers=state.trackers.map(n=>{
   const label=n==='head'?t('頭','Head'):t('トラッカー ','Tracker ')+n
   const base='/tracking/trackers/'+n
   return vectorRow(base+'/position',label+t(' 位置 (m)',' position (m)'),3)+
     vectorRow(base+'/rotation',label+t(' 回転 (°)',' rotation (°)'),3)
 }).join('')
 const groups=[
   ['axes',t('軸','Axes'),state.axes.map(n=>`<label class="entry axis-row" title="/input/${n}"><span>${n}</span>−1<input type="range" min="-1" max="1" value="0" step="0.01" data-axis="${n}">1</label>`).join('')],
   ['eyes',t('目線','Eyes'),state.eyes.map(([name,fields])=>vectorRow('/tracking/eye/'+name,name,fields.length)).join('')],
   ['trackers',t('トラッカー','Trackers'),trackers]
 ]
 return `${pad}
 <div class="panel input-utility">${utility}${heightControl()}</div>
 ${chat()}
 <div class="input-options">
   ${groups.map(([id,label,body])=>{
     const open=!closedInputGroups.has(id)
     return `<section class="panel input-column">
       ${btn('inputGroup:'+id,label+icon('down',14),'ghost',`aria-expanded="${open}" aria-controls="input-${id}"`)}
       <div class="input-fields" id="input-${id}" ${open?'':'hidden'}>${body}</div>
     </section>`
   }).join('')}
 </div>`
}

function avatarView(){
 const title=t('パラメーター','Parameters')
 return `${inputs()}
   <section class="avatar-params stack">
     ${section(title,`<input id="filter" type="search" aria-label="${title}" value="${esc(filter)}" placeholder="${t('名前で検索','Search by name')}">`)}
     <div class="panel" id="params"></div>
   </section>`
}

function toggleInputGroup(id:string,button:HTMLButtonElement){
 const fields=$('#input-'+id)
 fields.hidden=!fields.hidden
 if(fields.hidden)closedInputGroups.add(id)
 else closedInputGroups.delete(id)
 button.setAttribute('aria-expanded',String(!fields.hidden))
}

async function sendChat(immediate:boolean){
 stopTyping()
 const value=textBox().value
 await send('chat',{value,immediate,sound:input('sound').checked},t('送信しました','Sent'))
 if(textBox()?.value===value)textBox().value=''
}

function sendVector(b:HTMLButtonElement){
 const field=b.closest('.vector')!.querySelector('input')!
 const {path,count}=field.dataset
 const v=field.value.trim().split(/[\s,]+/)
 if(v.length!==Number(count)||v.some(x=>!x||!Number.isFinite(+x)))throw new Error(t('数値を '+count+' 個入力してください','Expected '+count+' numeric value(s)'))
 return send('direct',{name:path,value:v.map(Number)},t('送信しました','Sent'))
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
 if(b.dataset.path)vectors.set(b.dataset.path,b.value)
}
