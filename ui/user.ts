// The profile and status of the linked account.
type ProfileField='status'|'message'|'bio'|'pronouns'
const statuses=()=>[['join me',t('だれでもおいで','Join Me')],['active',t('オンライン','Online')],['ask me',t('きいてみてね','Ask Me')],['busy',t('取り込み中','Do Not Disturb')]] as const
// Edited fields only. They stay until VRChat has them or the user undoes them.
let profileDraft:Partial<Record<ProfileField,string>>={}
const ownProfile=(field:ProfileField)=>(cloudLists.me?.[field]??'').replace(/\r\n/g,'\n')

function userView(){
 return `${section(t('自分のプロフィール','My profile'),refreshButton('user'))}
 <div class="panel" id="profile"></div>
 ${section(t('アカウント情報','Account details'))}
 <div class="panel" id="userInfo"></div>`
}
type OwnUser=NonNullable<CloudLists['me']>
function languageName(code:string){
 // VRChat also uses codes of sign languages that browsers may not know.
 try{return new Intl.DisplayNames([lang],{type:'language'}).of(code)??code.toUpperCase()}
 catch{return code.toUpperCase()}
}
function userTags(me:OwnUser){
 // Rank names stay as VRChat writes them.
 const rank:Record<string,string>={trusted:'Trusted User',known:'Known User',user:'User',new:'New User',visitor:'Visitor'}
 return [rank[me.trust??''],me.plus&&'VRC+',me.adult&&'18+',...(me.languages??[]).map(languageName)].filter(tag=>typeof tag==='string'&&!!tag) as string[]
}
function userDate(value:string|null|undefined,time=false){
 const date=new Date(value||NaN)
 return isNaN(+date)?'':time?date.toLocaleString(lang,{dateStyle:'medium',timeStyle:'short'}):date.toLocaleDateString(lang,{dateStyle:'medium'})
}
function userDetails(me:OwnUser){
 const platform:Record<string,string>={standalonewindows:'PC',android:'Android',ios:'iOS',web:'Web'}
 const place=me.location?[cloudWorlds[me.location.split(':')[0]]||t('ワールド','Worlds'),accessLabel(me.location)].join(' · '):''
 const friends=me.friends==null?'':[t('{0} 人','{0} total',me.friends),
   me.online!=null&&t('ゲーム内 {0}','{0} in game',me.online),me.active!=null&&t('Web・アプリ {0}','{0} on website or app',me.active)].filter(Boolean).join(' · ')
 const rows:[string,string|undefined|null,boolean?][]=[
   [t('今いる場所','Current location'),place||t('ゲーム外','Not in game')],
   [t('着用中のアバター','Current avatar'),me.avatarName],
   [t('フレンド','Friends'),friends],
   [t('登録日','Joined'),userDate(me.joined)],
   [t('最終ログイン','Last login'),userDate(me.login,true)],
   [t('最後に使った環境','Last platform'),platform[me.platform??'']??me.platform],
   [t('バッジ','Badges'),me.badges?.join('、'),true],
   [t('以前の表示名','Previous names'),me.pastNames?.join('、'),true],
   [t('リンク','Links'),me.links?.join('\n'),true],
   [t('ユーザー ID','User ID'),me.id,true]
 ]
 return `<dl>${rows.filter(row=>row[1]).map(([name,value,wide])=>
   `<div${wide?' class="wide"':''}><dt>${name}</dt><dd>${esc(value)}</dd></div>`).join('')}</dl>`
}
function profileForm(me:NonNullable<CloudLists['me']>){
 const field=(name:ProfileField,label:string,control:string)=>`<label class="setting" for="profile-${name}"><h3>${label}</h3>${control}</label>`
 const text=(name:ProfileField)=>`<input id="profile-${name}" data-profile="${name}" class="grow" maxlength="32" value="${esc(ownProfile(name))}">`
 return `<div class="entry person">${picture(me.image??null,'user')}<div class="grow"><b>${esc(me.name)}</b>
   <div class="row user-tags">${userTags(me).map(tag=>pill(tag)).join('')}</div></div></div>
 <div class="setting"><h3>${t('ステータス','Status')}</h3>${picker('status',t('ステータス','Status'),
   statuses().map(([value,label])=>[value,dot(value)+label] as const),ownProfile('status'))}</div>
 ${field('message',t('ステータスメッセージ','Status message'),text('message')+btn('presetAdd',t('登録','Keep'),'',`title="${t('この色とメッセージを登録','Keep this color and message')}"`))}
 <div class="setting"><h3>${t('登録したステータス','Saved statuses')}</h3><div id="statusPresets"></div></div>
 ${me.history?.length?`<div class="setting"><h3>${t('最近のメッセージ','Recent messages')}</h3><div class="row status-history">${
   me.history.map(text=>`<button type="button" class="ghost" data-action="messageUse" data-text="${esc(text)}">${esc(text)}</button>`).join('')}</div></div>`:''}
 ${field('pronouns',t('代名詞','Pronouns'),text('pronouns'))}
 ${field('bio',t('自己紹介','Bio'),`<textarea id="profile-bio" data-profile="bio" class="grow" maxlength="512" rows="7"${me.bio==null?' disabled':''}>\n${esc(ownProfile('bio'))}</textarea>`)}
 <div class="entry" id="profileActions"><span class="grow"></span>
   ${btn('profileReset',t('元に戻す','Undo'),'ghost')}${btn('profileSave',t('保存','Save'),'primary')}</div>`
}
function paintUser(){
 const el=$('#profile'),me=cloudLists.me
 if(!el)return
 if(!me){
   fill(el,listNote(null,0))
   fill($('#userInfo'),'')
   return
 }
 fill($('#userInfo'),userDetails(me))
 for(const key of Object.keys(profileDraft) as ProfileField[])if(profileDraft[key]===ownProfile(key))delete profileDraft[key]
 // Never replace a field that is being written.
 if(!el.querySelector(':is(input,textarea):focus')){
   fill(el,profileForm(me))
   pressPick('status',profileDraft.status??ownProfile('status'))
   el.querySelectorAll<HTMLInputElement>('[data-profile]').forEach(b=>{
     const name=b.dataset.profile as ProfileField,value=profileDraft[name]??ownProfile(name)
     if(b.value!==value)b.value=value
   })
 }
 paintPresets()
 paintProfileActions()
 loadPictures()
}
function paintProfileActions(){
 const idle=!Object.keys(profileDraft).length||!!state.cloud?.acting
 document.querySelectorAll<HTMLButtonElement>('#profileActions button').forEach(b=>b.disabled=idle)
 const {status,message}=statusDraft(),presets=state.config.statusPresets
 const add=$<HTMLButtonElement>('[data-action=presetAdd]')
 if(add)add.disabled=presets.length>=24||!statuses().some(([key])=>key===status)||presets.some(p=>p.status===status&&p.message===message)
 document.querySelectorAll<HTMLButtonElement>('[data-action^="presetUse:"]').forEach(b=>b.disabled=!!state.cloud?.acting)
}
function editProfile(name:ProfileField,value:string){
 if(value===ownProfile(name))delete profileDraft[name]
 else profileDraft[name]=value
 paintProfileActions()
}
// Statuses kept on this PC. Pressing one sends its color and message together.
const statusDraft=()=>({status:profileDraft.status??ownProfile('status'),message:(profileDraft.message??ownProfile('message')).trim()})
function paintPresets(){
 const el=$('#statusPresets')
 if(!el)return
 const names=Object.fromEntries(statuses()),status=ownProfile('status'),message=ownProfile('message')
 const remove=t('削除','Remove')
 fill(el,state.config.statusPresets.map((p,i)=>{
   const label=esc(p.message||names[p.status]),title=esc(names[p.status]+(p.message?' · '+p.message:''))
   return `<span class="status-preset">${btn('presetUse:'+i,`${dot(p.status)}<span>${label}</span>`,'',
     `title="${title}" aria-label="${title}" aria-pressed="${p.status===status&&p.message===message}"`)}${
     btn('presetRemove:'+i,icon('cross',11),'',`title="${remove}" aria-label="${remove} ${title}"`)}</span>`
 }).join('')||`<small>${t('色とメッセージを選んで「登録」を押すと、ここから切り替えられます。','Choose a color and a message, then press Keep to switch to them from here.')}</small>`)
}
function savePresets(value:Preferences['statusPresets']){
 return optimistic('config','statusPresets',value,'statusPresets',{value})
}
function addPreset(b:HTMLButtonElement){
 b.blur()
 return savePresets([...state.config.statusPresets,statusDraft()])
}
/** Puts an earlier message in the field. Nothing is sent until it is saved. */
function useMessage(b:HTMLButtonElement){
 const text=b.dataset.text!
 input('profile-message').value=text
 editProfile('message',text)
}
async function usePreset(index:number,b:HTMLButtonElement){
 const preset=state.config.statusPresets[index]
 b.blur()
 delete profileDraft.status
 delete profileDraft.message
 await send('cloudAction',{action:'profile',...preset})
}
async function saveProfile(b:HTMLButtonElement){
 b.blur()
 await send('cloudAction',{action:'profile',...profileDraft})
}
function resetProfile(b:HTMLButtonElement){
 b.blur()
 profileDraft={}
 paintUser()
}
