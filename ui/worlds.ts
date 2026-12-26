// Recent and favorite worlds. Opening one creates an instance and invites the
// user to it, because VRChat has no way to move the player from outside.
let instanceAccess='private',instanceRegion=''
function worldsView(){
 return listBar('worlds',{recent:t('最近','Recent'),saved:t('お気に入り','Favorites')})+'<div id="worlds" class="gallery"></div>'
}
const worldItems=()=>chosenList.worlds==='saved'?cloudLists.saved:cloudLists.recent
function paintWorlds(){
 const el=$('#worlds')
 if(!el)return
 const items=worldItems()
 const shown=(items??[]).filter(w=>matches('worlds',w.name))
 fill(el,listNote(items,shown.length)+shown.map(world=>`<button type="button" class="tile" data-action="openWorld" data-id="${esc(world.id)}" title="${esc(world.name)}" aria-haspopup="dialog">
   ${picture(world.image,'globe')}
   <b>${esc(world.name)}</b>
   <small>${esc([world.author,world.occupants!=null?t('{0} 人','{0} online',world.occupants):''].filter(Boolean).join(' · '))}</small>
 </button>`).join(''))
 paintActing()
 loadPictures()
}
function openWorld(id:string){
 const world=worldItems()?.find(w=>w.id===id)
 if(!world)return
 instanceRegion||=['ja','ko','zh'].includes(lang)?'jp':'us'
 const access=[['private',t('インバイト','Invite')],['private+',t('インバイト+','Invite+')],['friends',t('フレンド','Friends')],
   ['hidden',t('フレンド+','Friends+')],['public',t('パブリック','Public')]] as const
 const regions=[['jp',t('日本','Japan')],['us',t('米国西部','US West')],['use',t('米国東部','US East')],['eu',t('ヨーロッパ','Europe')]] as const
 openDialog(`<h2>${esc(world.name)}</h2>
 <div class="stack"><h3>${t('公開範囲','Who can join')}</h3>${picker('access',t('公開範囲','Who can join'),access,instanceAccess)}</div>
 <div class="stack"><h3>${t('地域','Region')}</h3>${picker('region',t('地域','Region'),regions,instanceRegion)}</div>
 ${issueLine}
 <div class="between">${btn('cancel',t('キャンセル','Cancel'),'ghost')}<button class="primary">${t('作成','Create')}</button></div>`,{
   submit:async()=>{
     try{
       await send('cloudAction',{action:'open',world:id,access:instanceAccess,region:instanceRegion})
       dialog().close()
     }catch(error){showIssue(errorText(error))}
   }
 })
}
function pick(name:string,value:string){
 if(name==='access')instanceAccess=value
 else if(name==='region')instanceRegion=value
 else editProfile('status',value)
 pressPick(name,value)
}
