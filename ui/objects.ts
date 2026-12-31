// The objects chosen in Runtime Object, as a tree of switches. Searching is
// local to this page.
function objectView(){
 const objects=state.objects
 if(!objects)return `<p class="padded">${t('読み込み中…','Loading…')}</p>`
 if(!objects.length)return emptyView(t('VRCQ for Unity の Runtime Object で切り替えるものを選び、アバターを再ビルドしてください。','Select objects in Runtime Object in VRCQ for Unity and rebuild the avatar.'))
 const search=t('オブジェクトを検索','Find an object')
 // With a Local switch of its own, the wearer does not see the Global one.
 const places=objectPlaces(objects),own=new Set(places.filter((_,i)=>!objects[i].global))
 const sections=[false,true].map(global=>{
   const rows=objectRows(objects,global,i=>global&&own.has(places[i])?t('他の人向け','for others'):'')
   const scope=global?t('全員に見える','Visible to everyone'):t('自分だけに見える','Visible only to you')
   return rows&&`<section><h3>${icon(global?'globe':'eye',16)}${global?'Global':'Local'}<small>${scope}</small></h3>${rows}</section>`
 }).join('')
 return `<div id="objects" class="tree" data-generation="${state.generation}">
   <div class="shape-search"><input type="search" id="objectSearch" placeholder="${search}" aria-label="${search}"></div>
   ${sections}<p class="padded" hidden>${t('一致する項目がありません','No matches')}</p>
 </div>`
}
/** Where each object is, to find the same one in both lists. */
function objectPlaces(objects:AvatarObject[]){
 const path:string[]=[]
 return objects.map(o=>{
   path.length=o.depth
   path.push(o.label)
   return path.join('\n')
 })
}
function objectRows(objects:AvatarObject[],global:boolean,note:(index:number)=>string){
 let html='',open=-1
 for(const [i,o] of objects.entries()){
   if(o.global!==global)continue
   if(o.depth>open)html+='<ul class="tree-list">'
   else html+='</li>'+'</ul></li>'.repeat(open-o.depth)
   open=o.depth
   const label=esc(o.label),extra=note(i)
   html+=`<li class="tree-item">${btn('object',
     `<span class="grow">${label}${extra?` <small>${extra}</small>`:''}</span><span class="menu-check">${icon('check',16)}</span>`,'menu-row',
     `data-object="${i}" data-generation="${state.generation}" role="switch" aria-checked="${o.on}" aria-label="${label}" ${state.paused||!o.enabled?'disabled':''}`)}`
 }
 return open<0?'':html+'</li></ul>'.repeat(open+1)
}
function filterObjects(field:HTMLInputElement){
 const query=field.value.trim().toLocaleLowerCase(),list=$('#objects')
 // A parent stays while anything inside it matches, and shows everything inside when it matches itself.
 const show=(item:HTMLElement,all:boolean):boolean=>{
   all||=item.querySelector('button')!.getAttribute('aria-label')!.toLocaleLowerCase().includes(query)
   let found=all
   for(const child of item.querySelectorAll<HTMLElement>(':scope > ul > li'))found=show(child,all)||found
   item.hidden=!found
   return found
 }
 for(const section of list.querySelectorAll('section')){
   let found=false
   for(const item of section.querySelectorAll<HTMLElement>(':scope > ul > li'))found=show(item,false)||found
   section.hidden=!found
 }
 list.querySelector('p')!.hidden=!!list.querySelector('section:not([hidden])')
}
function paintObjects(){
 const list=$('#objects')
 if(!list||!state.objects||Number(list.dataset.generation)!==state.generation)return
 for(const button of list.querySelectorAll<HTMLButtonElement>('[data-object]')){
   const object=state.objects[+button.dataset.object!]
   button.disabled=state.paused||!object.enabled
   button.setAttribute('aria-checked',String(object.on))
 }
}
function switchObject(b:HTMLButtonElement){
 if(!b.isConnected||b.disabled)return
 return send('object',{index:+b.dataset.object!,generation:+b.dataset.generation!,value:b.getAttribute('aria-checked')!=='true'})
}
