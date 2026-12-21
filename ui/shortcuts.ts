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
