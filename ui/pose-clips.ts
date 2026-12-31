// The animation list. The engine holds the frames, so a key can play them too.
namespace PoseClips {
 export type Key={at_ms:number;frame:PoseFrame}
 const clips=():Record<string,[label:string,symbol:SymbolName]>=>({
   t:[t('Tポーズ','T-pose'),'pose'],sit:[t('座る','Seated'),'pose'],point:[t('指さし','Point'),'pose'],
   idle:[t('待機','Idle'),'avatar'],wave:[t('手を振る','Wave'),'hand'],nod:[t('うなずく','Nod'),'check'],
   refuse:[t('首を振る','Shake head'),'cross'],bow:[t('お辞儀','Bow'),'down'],clap:[t('拍手','Clap'),'sparkles'],
   cheer:[t('応援','Cheer'),'surprise'],dance:[t('ダンス','Dance'),'wave']
 })

 // The numbers of VRChat's standard emotes. An avatar can replace them.
 const emotes=()=>[t('手を振る','Wave'),t('拍手','Clap'),t('指さし','Point'),t('応援','Cheer'),t('ダンス','Dance'),t('バク転','Backflip'),t('悲しむ','Sadness'),t('倒れる','Die')]
 const savedName=(file:string)=>{
   const name=file.replace(/\.(pose\.json|vrma|fbx|bvh|anim|glb)$/i,''),stamp=name.match(/^VRCQ-(\d{13})$/)
   return stamp?new Date(+stamp[1]).toLocaleString(lang,{month:'numeric',day:'numeric',hour:'2-digit',minute:'2-digit'}):name
 }
 /** The standard emote closest to an entry, for an avatar without a body
  * receiver. Keep in sync with `emote` in src/pose/library.rs. */
 export const EMOTES:Record<string,number>={'b-wave':1,'b-clap':2,'b-point':3,'b-cheer':4,'b-dance':5}
 // `name` identifies an entry in the engine and settings. Rows of files are numbered.
 function entries(saved:string[]){
   return [
     ...emotes().map((label,i)=>({id:'e-'+(i+1),name:'e-'+(i+1),label:(i+1)+' '+label,symbol:'bolt' as SymbolName})),
     ...Object.entries(clips()).map(([id,[label,symbol]])=>({id:'b-'+id,name:'b-'+id,label,symbol})),
     ...saved.map((file,i)=>({id:'s-'+i,name:file,label:savedName(file),symbol:'save' as SymbolName}))
   ]
 }
 export const labelOf=(name:string,saved:string[])=>entries(saved).find(e=>e.name===name)?.label??savedName(name)
 const bound=(name:string)=>state.config.poseKeys.find(k=>k.clip===name)
 export function list(saved:string[]){
   // What an avatar needs differs, so each kind has its own heading.
   const all=entries(saved)
   const groups=[['e',t('標準','Built-in')],['b','VRCQ'],['s',t('カスタム','Custom')]]
   return groups.map(([kind,title])=>`<div class="pose-group" role="group" aria-label="${title}" data-fold="${FOLDS[kind!]}">${kind==='e'?foldTitle('emotes',title!):marked(title!,kind!)}${rows(all.filter(e=>e.id.startsWith(kind+'-')))}</div>`).join('')
 }
 const FOLDS:Record<string,string>={e:'emotes',b:'vrcq',s:'custom'}
 /** A heading whose mark says what the group needs, on hover and when pressed. */
 function marked(title:string,kind:string){
   const text=t('VRCQ for Unity が必要な機能です','Requires VRCQ for Unity'),id='poseNeeds-'+kind
   return `${foldTitle(FOLDS[kind],title,`<button type="button" class="pose-info" style="anchor-name:--${id}" popovertarget="${id}" title="${text}" aria-label="${text}">${icon('info',13)}</button>`)}<span id="${id}" class="pose-needs" popover style="position-anchor:--${id}">${text}</span>`
 }
 function rows(list:ReturnType<typeof entries>){
   return list.map(({id,name,label,symbol})=>{
     const key=bound(name),text=key?shortcutLabel(key.key)+(key.taps>1?' ×'+key.taps:''):''
     const hint=t('{0} のキー','Key for {0}',label)+(text?': '+text:'')
     return `<div class="pose-entry">${
       btn('pose:clip:'+id,icon(symbol,15)+`<span>${esc(label)}</span>`,'ghost',`aria-pressed="false" title="${esc(label)}"${id.startsWith('e-')?' data-emote':''}`)}${
       btn('pose:bind:'+id,text?esc(text.replace('Space','␣').replaceAll(' + ','+').replace(' ×','×')):icon('keyboard',15),'ghost pose-key'+(text?' bound':''),`aria-label="${esc(hint)}" title="${esc(hint)}"`)}</div>`
   }).join('')
 }
 export function editKey(name:string,saved:string[],done:()=>void){
   const label=labelOf(name,saved),old=bound(name),emote=name.startsWith('e-')
   openDialog(`<h2>${t('{0} のキー','Key for {0}',esc(label))}</h2>
     <p>${t('枠を押してからキーを押すと記録します。Escで終了します。','Select a field, then press a key. Esc stops recording.')} ${t('続けて3回まで押せます。','Press it up to three times in a row.')}</p>
     ${keyField('poseKey',old?.key??'',t('キー','Key'),{mode:'taps',taps:old?.taps})}
     ${emote?'':`<div class="row pose-key-mode"><label class="grow">${t('再生のしかた','Playback')}<select id="poseKeyMode">${
       choice('toggle',t('もう一度押すまで繰り返す','Repeat until pressed again'),old?.times?'times':'toggle')}${
       choice('times',t('決めた回数だけ再生','Play a set number of times'),old?.times?'times':'toggle')}</select></label>
       <label>${t('回数','Times')}<input id="poseKeyTimes" type="number" min="1" max="99" step="1" required value="${old?.times||1}"></label></div>`}
     <p>${t('VRChat の画面で押すと再生します。VRChat にも同じキーが届きます。','Press it in VRChat to play. VRChat receives the key too.')}${emote?' '+t('もう一度押すと止まります。','Press it again to stop.'):''}</p>
     <p id="poseKeyNote" role="status">\u00a0</p>
     ${state.config.input?'':`<label class="row"><input type="checkbox" id="poseKeyInput" checked> ${t('マウス・キー操作をオンにする','Turn on Mouse & key bindings')}</label>`}
     ${issueLine}
     ${dialogActions('','poseKeySave')}`,{
     setup(){
       const field=$<HTMLButtonElement>('#poseKey')
       field.onchange=()=>{
         const other=field.value&&state.config.poseKeys.find(k=>k.clip!==name&&k.key===field.value&&k.taps===+field.dataset.taps!)
         $('#poseKeyNote').textContent=other?t('「{0}」のキーを付け替えます。','Takes this key from {0}.',labelOf(other.clip,saved)):'\u00a0'
       }
       if(!emote){
         const times=()=>{input('poseKeyTimes').disabled=select('poseKeyMode').value==='toggle'}
         select('poseKeyMode').onchange=times
         times()
       }
       // Nothing to look at yet, so record right away.
       if(!old)requestAnimationFrame(()=>{if(field.isConnected)recordKey(field)})
     },
     async submit(){
       const field=$<HTMLButtonElement>('#poseKey'),key=field.value,taps=+field.dataset.taps!
       const times=!emote&&select('poseKeyMode').value==='times'?input('poseKeyTimes').valueAsNumber:0
       const enable=!!key&&!!document.querySelector<HTMLInputElement>('#poseKeyInput')?.checked
       if(await commitDialog(async()=>{
         await rpc('poseKey',{value:{clip:name,key,taps,times}})
         if(enable)await rpc('settings',{input:true})
       }))done()
     }
   })
 }
}
