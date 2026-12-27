// Notifications and friends who are online.
function friendsView(){
 return `<section id="notifications" class="stack" hidden>${section(t('通知','Notifications'))}<div class="panel"></div></section>
 ${section(t('オンラインのフレンド','Friends online'),refreshButton('friends'))}
 <div class="panel" id="friends"></div>`
}
function accessLabel(location:string){
 if(location.includes('~group('))return t('グループ','Group')
 if(location.includes('~private('))return location.includes('~canRequestInvite')?t('インバイト+','Invite+'):t('インバイト','Invite')
 if(location.includes('~hidden('))return t('フレンド+','Friends+')
 return location.includes('~friends(')?t('フレンド','Friends'):t('パブリック','Public')
}
const worldPlace=(world:string,location:string)=>[cloudWorlds[world]||t('ワールド','Worlds'),accessLabel(location)].join(' · ')
function friendPlace(friend:CloudFriend){
 if(friend.location)return worldPlace(friend.place,friend.location)
 if(friend.place==='traveling')return t('移動中','Travelling')
 return friend.place==='private'?t('プライベート','Private world'):t('Web・アプリ','Website or app')
}
const dot=(status:string|null)=>`<i class="status-dot" data-user-status="${esc(status)}"></i>`
function friendRow(friend:CloudFriend){
 const inGame=friend.location||['private','traveling'].includes(friend.place)
 const action=(name:string,label:string,location='')=>btn('cloud:'+name,label,'',
   `data-id="${esc(friend.id)}" ${location?`data-location="${esc(location)}"`:''}`)
 return `<div class="entry person">
   ${picture(friend.image,'avatar')}
   <div class="grow"><b>${dot(friend.status)}${esc(friend.name)}</b>
     <small>${esc([friendPlace(friend),friend.message].filter(Boolean).join(' — '))}</small></div>
   ${friend.location?action('join',t('参加','Join'),friend.location):inGame?action('requestInvite',t('参加をリクエスト','Request invite')):''}
   ${action('invite',t('招待','Invite'))}
 </div>`
}
function notificationRow(n:CloudNotification){
 const text:Record<string,string>={
   friendRequest:t('フレンドリクエスト','Friend request'),
   invite:t('招待','Invite'),
   requestInvite:t('招待のリクエスト','Asks for an invite'),
   inviteResponse:t('招待への返信','Reply to your invite'),
   requestInviteResponse:t('リクエストへの返信','Reply to your request')
 }
 const id=`data-id="${esc(n.id)}"`
 const answer=n.type==='friendRequest'?btn('cloud:accept',t('承認','Accept'),'primary',id):
   n.type==='invite'&&n.location?btn('cloud:join',t('参加','Join'),'primary',`data-location="${esc(n.location)}"`):
   n.type==='requestInvite'&&n.user?btn('cloud:invite',t('招待','Invite'),'primary',`data-id="${esc(n.user)}"`):''
 return `<div class="entry person">
   <div class="grow"><b>${esc(n.name)}</b>
     <small>${esc([text[n.type??'']??n.type,n.world,n.message].filter(Boolean).join(' — '))}</small></div>
   ${answer}${btn('cloud:dismiss',t('消去','Clear'),'ghost',id)}
 </div>`
}
function paintFriends(){
 if(!$('#friends'))return
 const notes=cloudLists.notifications??[]
 $('#notifications').hidden=!notes.length
 fill($('#notifications .panel'),notes.map(notificationRow).join(''))
 const rank=(f:CloudFriend)=>f.location?0:['private','traveling'].includes(f.place)?1:2
 const friends=[...cloudLists.friends??[]].sort((a,b)=>rank(a)-rank(b)||(a.name??'').localeCompare(b.name??''))
 fill($('#friends'),listNote(cloudLists.friends,friends.length)+friends.map(friendRow).join(''))
 paintActing()
 loadPictures()
}
