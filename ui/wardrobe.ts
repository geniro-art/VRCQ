// Change avatars. The list comes from the account, the change goes over OSC.
function wardrobeView(){
 const bar=listBar('wardrobe',{mine:t('自分のアバター','My avatars'),favorites:t('お気に入り','Favorites')})
 return `${bar}
   <label class="row wardrobe-reload" title="${t('アバターの更新を検知したら自動で再読み込み','Automatically reload the avatar when its Windows build changes')}">
     <input type="checkbox" id="wardrobeHotReload">${t('ホットリロード','Hot reload')}
   </label>
   <div id="wardrobe" class="gallery"></div>`
}
const platformNames:Record<string,string>={standalonewindows:'PC',android:'Android',ios:'iOS',web:'Web'}
function avatarCard(avatar:CloudAvatar,mine:Set<string>){
 const worn=avatar.id===state.avatar
 const available=avatar.public||mine.has(avatar.id)
 const facts=[avatar.platforms.map(p=>platformNames[p]??p).join(' · '),avatar.rating??''].filter(Boolean).join(' / ')
 const title=available?avatar.name??'':t('非公開になったアバターです','This avatar is no longer public')
 return `<button type="button" class="tile" data-action="wear" data-id="${esc(avatar.id)}" aria-pressed="${worn}" title="${esc(title)}" ${available&&!state.paused?'':'disabled'}>
   ${picture(avatar.image,'shirt')}
   <b>${esc(avatar.name)}</b>
   <small>${esc(facts)}</small>
 </button>`
}
function paintWardrobe(){
 const el=$('#wardrobe')
 if(!el)return
 input('wardrobeHotReload').checked=state.config.hotReload
 const items=chosenList.wardrobe==='favorites'?cloudLists.favorites:cloudLists.mine
 const mine=new Set(cloudLists.mine?.map(a=>a.id))
 const shown=(items??[]).filter(a=>matches('wardrobe',a.name))
 fill(el,listNote(items,shown.length)+shown.map(a=>avatarCard(a,mine)).join(''))
 loadPictures()
}
async function wear(b:HTMLButtonElement){
 if(b.dataset.id===state.avatar)return
 // The tile lights up once VRChat reports the new avatar.
 await send('wearAvatar',{avatar:b.dataset.id},t('着替えを要求しました','Avatar change requested'))
}
