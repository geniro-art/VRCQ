// Runtime ShapeKey can stay beside Expression. Searching and folding a mesh
// are local to this page and never open folders in the avatar's menu.
function shapeKeyView(){
 const groups=state.shapeKeys
 if(!groups)return `<p class="padded">${t('読み込み中…','Loading…')}</p>`
 if(!groups.length)return emptyView(t('VRCQ for Unity の Runtime ShapeKey で操作するキーを選び、アバターを再ビルドしてください。','Select keys in Runtime ShapeKey in VRCQ for Unity and rebuild the avatar.'))
 const search=t('シェイプキーを検索','Find a ShapeKey')
 const sections=[false,true].map(global=>{
   const meshes=groups.map(({mesh,keys},group)=>{
     const rows=keys.map((key,index)=>key.global!==global?'':shapeRow(key,
       `data-shape-group="${group}" data-shape-index="${index}" data-generation="${state.generation}"`,
       // With a Local slider of its own, the wearer does not see this one.
       global&&groups.some(g=>g.mesh===mesh&&g.keys.some(k=>!k.global&&k.label===key.label))?t('他の人向け','for others'):'')).join('')
     return rows?`<details open><summary>${icon('chevron',14)}<span>${esc(mesh||'Root')}</span></summary>
       <ul class="tree-list">${rows}</ul></details>`:''
   }).join('')
   if(!meshes)return ''
   const scope=global?t('全員に見える','Visible to everyone'):t('自分だけに見える','Visible only to you')
   return `<section><h3>${icon(global?'globe':'eye',16)}${global?'Global':'Local'}<small>${scope}</small></h3>${meshes}</section>`
 }).join('')
 return `<div id="shapeKeys" class="tree" data-generation="${state.generation}">
   <div class="shape-search"><input type="search" id="shapeSearch" placeholder="${search}" aria-label="${search}"></div>
   ${sections}<p class="padded" hidden>${t('一致する項目がありません','No matches')}</p>
 </div>`
}
function filterShapeKeys(field:HTMLInputElement){
 const query=field.value.trim().toLocaleLowerCase()
 const list=$('#shapeKeys')
 for(const section of list.querySelectorAll('section')){
   for(const mesh of section.querySelectorAll('details')){
     if(query&&mesh.dataset.open===undefined)mesh.dataset.open=String(mesh.open)
     const match=mesh.querySelector('summary')!.textContent!.toLocaleLowerCase().includes(query)
     for(const row of mesh.querySelectorAll<HTMLElement>('.shape-row')){
       row.hidden=!match&&!row.querySelector('label span')!.textContent!.toLocaleLowerCase().includes(query)
     }
     mesh.hidden=!mesh.querySelector('.shape-row:not([hidden])')
     if(query)mesh.open=!mesh.hidden
     else if(mesh.dataset.open!==undefined){
       mesh.open=mesh.dataset.open==='true'
       delete mesh.dataset.open
     }
   }
   section.hidden=!section.querySelector('details:not([hidden])')
 }
 list.querySelector('p')!.hidden=!!list.querySelector('section:not([hidden])')
}
function paintShapeKeys(){
 const list=$('#shapeKeys')
 if(!list||!state.shapeKeys||Number(list.dataset.generation)!==state.generation)return
 for(const slider of list.querySelectorAll<HTMLInputElement>('input[data-shape-index]')){
   const key=state.shapeKeys[+slider.dataset.shapeGroup!].keys[+slider.dataset.shapeIndex!]
   slider.disabled=state.paused||!key.enabled
   slider.closest('li')!.querySelector('button')!.disabled=slider.disabled||atTarget(key.value,key.initial)
   if(slider.matches(':active'))continue
   slider.value=String(key.value??key.initial)
   slider.nextElementSibling!.textContent=shapeValue(key.value)
 }
}
function shapeTarget(node:HTMLInputElement|HTMLButtonElement){
 return {group:+node.dataset.shapeGroup!,index:+node.dataset.shapeIndex!,generation:+node.dataset.generation!}
}
function moveShapeKey(slider:HTMLInputElement){
 if(!slider.isConnected||slider.disabled)return
 const value=slider.valueAsNumber
 slider.nextElementSibling!.textContent=shapeValue(value)
 rpc('shapeKey',{...shapeTarget(slider),action:'set',value}).catch(fail)
}
function resetShapeKey(button:HTMLButtonElement){
 if(!button.isConnected||button.disabled)return
 return send('shapeKey',{...shapeTarget(button),action:'reset'})
}
