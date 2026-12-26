// Lists of the linked VRChat account, shared by Wardrobe, User, Friends and Worlds.
const isCloud=(page:string)=>['wardrobe','user','friends','worlds'].includes(page)
let cloudLists:CloudLists={},cloudWorlds:Record<string,string>={}
let cloudShown:{page:string;revision:number}|undefined
let cloudOutcome:number|undefined
const cloudFilter:Record<string,string>={}
const chosenList:Record<string,string>={wardrobe:'mine',worlds:'recent'}

function cloudRequest(){
 const page=[tab,...sidePages()].filter(isCloud).join()
 return page?{cloud:page,cloudKnown:cloudShown?.page===page?cloudShown.revision:undefined}:{}
}
function receiveCloud(cloud:CloudState|null|undefined){
 if(!cloud){
   cloudLists={}
   profileDraft={}
   // A focused field is never repainted, so it would keep the old text.
   document.querySelector<HTMLElement>('[data-profile]:focus')?.blur()
   cloudShown=undefined
   pictures.clear()
   return
 }
 if(cloud.lists&&cloud.page){
   cloudLists=cloud.lists
   cloudWorlds=cloud.worlds??cloudWorlds
   cloudShown={page:cloud.page,revision:cloud.revision}
 }
 if(!cloud.page)return
 const outcome=cloud.outcome
 if(outcome&&cloudOutcome!==undefined&&outcome.number!==cloudOutcome)toast(outcomeText(outcome.action,outcome.error))
 cloudOutcome=outcome?.number??0
}
function outcomeText(action:string,error:string|null){
 if(error)return ({
   nowhere:t('ワールドに入ってから招待してください。','Enter a world before inviting others.'),
   unavailable:t('VRChat に拒否されました。','VRChat refused the request.'),
   limited:t('通信制限中','Rate limited')
 } as Record<string,string>)[error]??t('VRChat に送信できませんでした。','Could not send it to VRChat.')
 return ({
   join:t('自分に招待を送りました。ゲーム内で承認してください。','Invited yourself. Accept it in the game.'),
   open:t('自分に招待を送りました。ゲーム内で承認してください。','Invited yourself. Accept it in the game.'),
   profile:t('保存しました','Saved')
 } as Record<string,string>)[action]??t('送信しました','Sent')
}

function linkPrompt(){
 return `<div class="empty"><h1>${t('先に VRChat と連携してください','Link to VRChat first')}</h1>
   <div class="row">${btn('go:vrchat',t('VRChat と連携','Link to VRChat'),'primary')}</div></div>`
}
function listBar(page:string,choices:Record<string,string>){
 const search=t('名前で検索','Search by name')
 return `<div class="list-bar row">
   <div class="choices row" role="group">${Object.entries(choices).map(([key,label])=>btn('cloudList:'+page+':'+key,label,'',`aria-pressed="${chosenList[page]===key}"`)).join('')}</div>
   <input data-filter="${page}" class="grow" type="search" aria-label="${search}" placeholder="${search}" value="${esc(cloudFilter[page])}">
   ${refreshButton(page)}
 </div>`
}
function refreshButton(page:string){
 const label=t('更新','Refresh')
 return btn('cloudRefresh:'+page,icon('sync'),'ghost',`title="${label}" aria-label="${label}"`)
}
async function refreshList(page:string,b:HTMLButtonElement){
 b.blur()
 await send('cloudRefresh',{page})
}
function chooseList(page:string,name:string){
 chosenList[page]=name
 document.querySelectorAll<HTMLButtonElement>(`[data-action^="cloudList:${page}:"]`).forEach(b=>
   b.setAttribute('aria-pressed',String(b.dataset.action==='cloudList:'+page+':'+name)))
 paintPage(page)
}
function filterCloud(page:string,value:string){
 cloudFilter[page]=value
 paintPage(page)
}
const matches=(page:string,name:string|null)=>(name??'').toLowerCase().includes((cloudFilter[page]??'').trim().toLowerCase())

/** Why a list is empty, or nothing while it has items. */
function listNote(items:unknown[]|null|undefined,shown:number){
 const error=state.cloud?.error
 const problem=error&&({limited:t('通信制限中','Rate limited'),unavailable:t('アクセスできません','Access unavailable'),
   network:t('接続エラー','Connection error')}[error]??t('応答エラー','Invalid response'))
 if(problem)return `<p class="padded list-note">${problem}</p>`
 if(!items)return `<p class="padded list-note">${t('読み込み中…','Loading…')}</p>`
 return shown?'':`<p class="padded list-note">${items.length?t('一致する項目がありません','No matches'):t('まだ何もありません','Nothing here yet')}</p>`
}
/** Replaces the content only when it differs, so hover, focus and pictures stay. */
function fill(el:HTMLElement,html:string){
 if(el.dataset.version===html)return
 el.dataset.version=html
 el.innerHTML=html
}

// The page cannot load addresses. The desktop returns small pictures by key.
const pictures=new Map<string,string>()
let pictureRequest=false
const picture=(key:string|null,symbol:SymbolName)=>`<span class="picture" ${key?`data-picture="${esc(key)}"`:''}>${icon(symbol,22)}</span>`
async function loadPictures(){
 const missing=new Set<string>()
 for(const el of document.querySelectorAll<HTMLElement>('[data-picture]')){
   const key=el.dataset.picture!,url=pictures.get(key)
   if(url!==undefined){
     if(url)el.innerHTML=`<img alt="" draggable="false" src="${esc(url)}">`
     el.removeAttribute('data-picture')
   }else{
     const box=el.getBoundingClientRect()
     if(box.bottom>-200&&box.top<innerHeight+200)missing.add(key)
   }
 }
 if(!missing.size||pictureRequest)return
 pictureRequest=true
 try{
   const found=await rpc('cloudImages',{keys:[...missing].slice(0,60)}) as Record<string,string>
   for(const [key,url] of Object.entries(found))pictures.set(key,url)
   if(Object.keys(found).length)requestAnimationFrame(loadPictures)
 }catch{
   // The next poll asks again.
 }finally{
   pictureRequest=false
 }
}

/** Something the user asked VRChat for. It is sent now or refused, never later. */
async function sendCloud(data:object){
 try{await send('cloudAction',data)}
 catch(error){
   if(errorText(error)==='VRChat is limiting requests')throw Error(outcomeText('','limited'))
   throw error
 }
}
async function cloudAction(action:string,b:HTMLButtonElement){
 const {id,location}=b.dataset
 await sendCloud({action,target:id,location})
}
function paintCount(){
 const badge=$('nav .count')
 if(!badge)return
 const count=state.cloud?.count??0
 const text=count>99?'99+':String(count)
 badge.hidden=!count
 if(badge.textContent!==(count?text:''))badge.textContent=count?text:''
}
/** One request at a time. VRChat may take a moment to answer. */
function paintActing(){
 document.querySelectorAll<HTMLButtonElement>('[data-action^="cloud:"],[data-action=openWorld]').forEach(b=>b.disabled=!!state.cloud?.acting)
}
