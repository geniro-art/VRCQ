// A draft belongs to the dialog. Cancel and Escape never change saved shortcuts.
interface ShortcutRow {
 id:string
 profile:string
 parameter:string
 label:string
 default:string
 key:string
 changed:boolean
 integer:boolean
}
let shortcuts:ShortcutRow[]=[]
let draftKeys=new Map<string,string|null>()

function shortcutLabel(key:string){
 const names:Record<string,string>={
  '':t('割り当てなし','Unassigned'),MouseLeft:t('左クリック','Left click'),MouseRight:t('右クリック','Right click'),
  MouseMiddle:t('ホイール押し込み','Middle click'),Mouse4:t('マウス 4','Mouse 4'),Mouse5:t('マウス 5','Mouse 5')
 }
 return names[key]??key.replace(/^Digit/,'')
}

function shortcutGlyph(key:string){
 if(!key)return ''
 if(key.startsWith('Mouse')){
   const button:Record<string,string>={
     MouseLeft:'M10 1A7.5 7.5 0 0 0 2.5 8.5v2H10Z',
     MouseRight:'M10 1a7.5 7.5 0 0 1 7.5 7.5v2H10Z',
     Mouse4:'M1 13h2v4H1Z',Mouse5:'M1 7.5h2v4H1Z'
   }
   return `<svg class="mouse-key" aria-hidden="true" width="20" height="24" viewBox="0 0 20 24">
     <rect x="2.5" y="1" width="15" height="22" rx="7.5"/>
     <path d="M2.5 10.5h15M10 1v9.5"/>
     ${button[key]?`<path class="mouse-pressed" d="${button[key]}"/>`:''}
     <rect x="8.5" y="4" width="3" height="5" rx="1.5" class="${key==='MouseMiddle'?'mouse-pressed':'mouse-wheel'}"/>
   </svg>`
 }
 const label=shortcutLabel(key)
 const width=key==='Space'?52:label.length>1?38:24
 return `<svg class="keycap" aria-hidden="true" width="${width}" height="24" viewBox="0 0 ${width} 24">
   <rect class="key-rim" x="1" y="1" width="${width-2}" height="22" rx="4"/>
   <path fill="none" d="M2 2l4 4M2 22l4-4M${width-2} 2l-4 4M${width-2} 22l-4-4"/>
   <rect x="4.5" y="4.5" width="${width-9}" height="15" rx="3"/>
   <text x="50%" y="${key==='Space'?16:16.5}" font-size="${key==='Space'?12:13}" text-anchor="middle">${esc(label)}</text>
 </svg>`
}

function shortcutHint(key:string,hold=false){
 if(!key)return ''
 const label=shortcutLabel(key)
 const hint=hold?t(label+'長押し','Hold '+label):label
 const caption=key.startsWith('Mouse')?hint:hold?t('長押し','Hold'):''
 return `<kbd class="key-hint${state.config.input?'':' inactive'}" role="img" aria-label="${esc(hint)}" title="${esc(hint)}">${esc(caption)}${shortcutGlyph(key)}</kbd>`
}

async function editShortcuts(){
 const rows=await rpc('shortcuts') as ShortcutRow[]
 if(!rows.length)return toast(t('操作設定がありません。自動検出をオンにするか、操作を登録してください。','Enable detection or register a control first.'))
 shortcuts=rows
 draftKeys.clear()
 const profiles=[...new Set(rows.map(r=>r.profile))]
 const current=profiles.find(name=>state.active.some(a=>a.source.endsWith(' · '+name)))??profiles[0]
 $('#fields').innerHTML=`<div class="between"><h2 id="keyTitle">${t('キー割り当て','Key bindings')}</h2>
 <select id="keyProfile" aria-label="${t('操作設定','Profile')}">${profiles.map(name=>choice(name,name,current)).join('')}</select></div>
 <p>${t('変更はこの PC に保存します。配布ファイルは変わりません。','Changes stay on this PC. The original file is unchanged.')}</p>
 <div id="keyList"></div>
 <p id="issue" role="alert" class="danger" hidden></p>
 <div class="between">${btn('resetKeys',t('この設定を初期化','Reset profile'),'ghost')}
 <div class="row">${btn('cancel',t('キャンセル','Cancel'),'ghost')}<button id="saveKeys" class="primary">${t('保存','Save')}</button></div></div>`
 select('keyProfile').onchange=showShortcuts
 $('[data-action="resetKeys"]').onclick=()=>{
   for(const row of shortcuts)if(row.profile===select('keyProfile').value)draftKeys.set(row.id,null)
   showShortcuts()
 }
 dialog().setAttribute('aria-labelledby','keyTitle')
 dialog().onclose=()=>{
   dialog().removeAttribute('aria-labelledby')
   dialog().onclose=null
   $('#fields').replaceChildren()
   shortcuts=[]
   draftKeys.clear()
 }
 showShortcuts()
 dialog().showModal()
}
function showShortcuts(){
 const keys=['','MouseLeft','MouseRight','MouseMiddle','Mouse4','Mouse5','Space','Alt',
   ...'ABCDEFGHIJKLMNOPQRSTUVWXYZ',...Array.from('1234567890',n=>'Digit'+n),...Array.from({length:12},(_,i)=>'F'+(i+1))]
 const selected=select('keyProfile').value
 const list=$('#keyList')
 list.innerHTML=shortcuts.map((r,i)=>{
   if(r.profile!==selected)return ''
   const current=draftKeys.has(r.id)?draftKeys.get(r.id)??r.default:r.key
   const name=esc(r.label)
   return `<div class="keyRow" data-row="${i}">
    <label for="binding${i}" title="${esc(r.parameter)}"><b>${name}</b><small>${t('初期値','Default')} · ${esc(shortcutLabel(r.default))}</small></label>
    <span class="key-preview" aria-hidden="true"></span>
    <select id="binding${i}" aria-label="${name}" data-parameter="${esc(r.parameter)}">${keys.map(k=>choice(k,shortcutLabel(k),current)).join('')}</select>
    <button type="button" class="ghost" title="${t('初期値に戻す','Reset to default')}" aria-label="${name} · ${t('初期値に戻す','Reset')}">↺</button>
   </div>`
 }).join('')
 list.scrollTop=0
 for(const el of list.querySelectorAll<HTMLElement>('.keyRow')){
   const r=shortcuts[Number(el.dataset.row)]
   const field=el.querySelector('select')!
   const reset=el.querySelector('button')!
   const update=()=>{
     el.querySelector('.key-preview')!.innerHTML=shortcutGlyph(field.value)
     const changed=draftKeys.has(r.id)?draftKeys.get(r.id)!==null:r.changed
     reset.disabled=!changed
     el.classList.toggle('custom',changed)
   }
   field.onchange=()=>{
     draftKeys.set(r.id,field.value===r.default?null:field.value)
     update()
   }
   reset.onclick=()=>{field.value=r.default;draftKeys.set(r.id,null);update();field.focus()}
   update()
 }
}
async function saveShortcuts(){
 const issue=$('#issue')
 const save=$<HTMLButtonElement>('#saveKeys')
 save.disabled=true
 try{
   if(draftKeys.size)await rpc('setShortcuts',{value:Object.fromEntries(draftKeys)})
   dialog().close()
   await poll()
   toast(t('キー割り当てを保存しました','Key bindings saved'))
 }catch(error){
   const message=errorText(error)
   issue.textContent=message.includes('different key')?t('同じ整数操作の各ボタンには異なるキーを選んでください。','Choose different keys for actions on the same parameter.'):message
   issue.hidden=false
 }finally{save.disabled=false}
}

function focusLabel(value:string){
 return value?value.split('+').map(shortcutLabel).join(' + '):t('オフ','Off')
}

function editFocusKey(){
 const parts=state.config.focusKey.split('+')
 const current=parts.pop()!
 const keys=['',...'ABCDEFGHIJKLMNOPQRSTUVWXYZ',...Array.from('1234567890',n=>'Digit'+n),'Space',
   ...Array.from({length:11},(_,i)=>'F'+(i+1))]
 const label=t('ウィンドウ切替','Switch windows')
 $('#fields').innerHTML=`<h2 id="focusTitle">${label}</h2>
   <p>${t('VRChat から VRCQ を開き、もう一度押すと VRChat に戻ります。','Bring VRCQ forward from VRChat. Press again to return to VRChat.')}</p>
   <div id="focusModifiers" role="group" aria-label="${label}">
     ${['Ctrl','Shift','Alt'].map(m=>`<button type="button" value="${m}" aria-pressed="${parts.includes(m)}">${m}</button>`).join('')}
     <select id="focusSelect" aria-label="${t('キー','Key')}">${keys.map(k=>choice(k,focusLabel(k),current)).join('')}</select>
   </div>
   <p id="issue" role="alert" class="danger" hidden></p>
   <div class="between">${btn('focusDefault',t('初期値に戻す','Restore default'),'ghost')}
   <div class="row">${btn('cancel',t('キャンセル','Cancel'),'ghost')}<button id="focusSave" class="primary">${t('保存','Save')}</button></div></div>`
 const key=select('focusSelect')
 const mods=document.querySelectorAll<HTMLButtonElement>('#focusModifiers button')
 function update(){
   for(const b of mods)b.disabled=!key.value
   const [ctrl,,alt]=[...mods].map(b=>b.getAttribute('aria-pressed')==='true')
   const issue=$('#issue')
   const invalid=key.value&&!ctrl&&!alt&&!/^F\d+$/.test(key.value)
   const reserved=alt&&key.value==='F4'
   issue.textContent=reserved?t('Alt + F4 は使用できません。','Alt + F4 is unavailable.'):
     t('Ctrl または Alt を選択してください。F キーは単独でも使えます。','Include Ctrl or Alt, or choose a function key.')
   issue.hidden=!invalid&&!reserved
   $<HTMLButtonElement>('#focusSave').disabled=!issue.hidden
 }
 for(const b of mods)b.onclick=()=>{
   b.setAttribute('aria-pressed',String(b.getAttribute('aria-pressed')!=='true'))
   update()
 }
 key.onchange=update
 $('[data-action="focusDefault"]').onclick=()=>{
   key.value='Q'
   for(const b of mods)b.setAttribute('aria-pressed',String(b.value!=='Alt'))
   update()
 }
 dialog().setAttribute('aria-labelledby','focusTitle')
 dialog().onclose=()=>{
   dialog().removeAttribute('aria-labelledby')
   dialog().onclose=null
   $('#fields').replaceChildren()
 }
 update()
 dialog().showModal()
}

async function saveFocusKey(){
 const key=select('focusSelect').value
 const mods=[...document.querySelectorAll<HTMLButtonElement>('#focusModifiers button[aria-pressed=true]')].map(b=>b.value)
 const focusKey=key?[...mods,key].join('+'):''
 try{
   await rpc('settings',{focusKey})
   dialog().close()
   await poll()
 }catch(e){
   $('#issue').textContent=errorText(e)
   $('#issue').hidden=false
 }
}
