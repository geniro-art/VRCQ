// Controls registered by hand or imported from a file.
function manualLibrary(){
 const {config}=state
 const opts=[['auto',t('自動','Auto')],['always',t('常に優先','Override')],['off',t('無効','Off')]]
 const manual=config.library.map(({mode,manifest:m},i)=>`<div class="entry">
   <div class="grow"><h3>${esc(m.name)}</h3><small>${m.controls.length} · ${esc(m.avatar||m.requires.join(' + ')||t('全アバター','All avatars'))}</small></div>
   <select data-mode="${i}" aria-label="${esc(m.name)}">${opts.map(([v,label])=>choice(v,label,mode)).join('')}</select>
   ${btn('export:'+i,t('書き出し','Export'),'ghost')}${btn('remove:'+i,t('削除','Remove'),'ghost danger')}</div>`).join('')
 return `${section(t('手動登録','Manual registration'),`<div class="row">${btn('import',icon('upload')+t('読み込む','Import'))}${addControl()}</div>`)}
 ${manual?`<div class="panel">${manual}</div>`:''}`
}
const field=(id:string,label:string,v='')=>`<label>${label}<input id="${id}" required maxlength="100" value="${esc(v)}"></label>`
function create(name=''){
 // A profile can only declare these. Other keys are local overrides.
 const keys=['',...mouseKeys,'Space','Alt','Q','E','T','H','J','Digit1','Digit2','Digit3',...functionKeys(12)]
 const val=state.params[name]
 const kind=typeof val==='number'?(state.floats.includes(name)?'float':'int'):'toggle'
 const kinds=[['hold',t('押している間','Hold')],['toggle',t('切り替え','Toggle')],['float',t('小数','Float')],['int',t('整数','Int')]]
 const avatar=state.avatar
 openDialog(`<h2>${t('操作を作成','New control')}</h2>
 ${field('parameter',t('アバターのパラメーター名','Avatar parameter name'),name)}
 ${field('label',t('表示名','Display name'),name.split('/').at(-1))}
 <label>${t('操作','Control')}<select id="kind">${kinds.map(([k,l])=>choice(k,l,kind)).join('')}</select></label>
 <label id="shortcut">${t('ショートカット','Shortcut')}<select id="key">${keys.map(k=>choice(k,k||t('なし','None'), '')).join('')}</select></label>
 <div class="line" id="limits"><label class="grow">Min<input id="min" type="number" step="any" value="0"></label><label class="grow">Max<input id="max" type="number" step="any" value="1"></label></div>
 <label>${t('対象','Match')}<select id="match">
 ${state.avatar?choice('avatar',t('このアバターだけ','Only this avatar'),'avatar'):''}
 ${choice('params',t('このパラメーターを検出','When this parameter exists'),state.avatar?'':'params')}
 ${choice('all',t('すべてのアバター','Any avatar'),'')}</select></label>
 <div class="between">${btn('cancel',t('キャンセル','Cancel'),'ghost')}<button class="primary">${t('登録','Save control')}</button></div>${issueLine}`,{setup:setupControl,submit:()=>saveControl(avatar)})
}
function setupControl(){
 input('label').maxLength=64
 input('parameter').maxLength=240
 const updateKind=()=>{
  const k=select('kind').value,slider=['float','int'].includes(k)
  $('#shortcut').hidden=slider
  $('#limits').hidden=!slider
  input('max').value=k==='int'?'255':'1'
 }
 select('kind').onchange=updateKind
 updateKind()
}
async function saveControl(avatar:string){
 const data=(id:string)=>$<HTMLInputElement|HTMLSelectElement>('#'+id).value.trim()
 const p=data('parameter').replace(/^\/avatar\/parameters\//,'')
 const c:Partial<PanelControl>={label:data('label'),kind:data('kind') as PanelControl['kind'],address:PREFIX+p}
 if(!$('#limits').hidden){c.min=Number(data('min'));c.max=Number(data('max'))}else c.key=data('key')
 const m:{name?:string;version:number;controls:Partial<PanelControl>[];avatar?:string;requires?:string[]}={name:c.label,version:1,controls:[c]}
 if(data('match')==='avatar')m.avatar=avatar
 if(data('match')==='params')m.requires=[p]
 try{
   await rpc('import',{value:m})
   dialog().close()
   await poll()
   go('advanced')
 }catch(error){showIssue(errorText(error))}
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
