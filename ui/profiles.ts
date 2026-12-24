// VRChat launch profiles. Each one has its own pair of OSC ports.
function profileSettings(){
 const profiles=state.config.launchProfiles
 const open=t('別ウィンドウで開く','Open in new window')
 const add=btn('launchEdit',icon('add',15)+t('追加','Add'),'ghost',profiles.length>=32?'disabled':'')
 return section(t('VRChat 起動プロフィール','VRChat launch profiles'),add)+
   '<div class="panel launch-list">'+profiles.map(p=>{
     const tx=9000+2*p.id
     const ports='OSC '+(p.id===0&&state.config.port?state.config.port:tx)+' / '+(tx+1)
     return '<div class="entry" data-launch="'+p.id+'"><span class="profile-number">#'+p.id+'</span>'+
       '<h3 class="grow">'+esc(p.name||'VRChat')+'</h3><small>'+ (p.desktop?t('デスクトップ','Desktop')+' · ':'')+ports+'</small>'+
       (state.window?btn('newWindow:'+p.id,icon('external',15),'ghost','title="'+open+'" aria-label="'+open+' #'+p.id+'"'):'')+
       btn('launchEdit:'+p.id,t('編集','Edit'),'ghost')+'</div>'
   }).join('')+'</div>'
}

let editedProfile:number|undefined
function editLaunchProfile(id?:number){
 editedProfile=id
 const profiles=state.config.launchProfiles, current=profiles.find(p=>p.id===id)
 let next=0
 while(profiles.some(p=>p.id===next))next++
 const value=current?.id??next
 openDialog('<h2>'+t('VRChat 起動プロフィール','VRChat launch profile')+'</h2>'+
   '<label>'+t('プロフィール番号','Profile number')+'<input id="profileNumber" type="number" min="0" max="28267" required value="'+value+'"></label>'+
   '<label>'+t('表示名（任意）','Display name (optional)')+'<input id="profileName" maxlength="40" value="'+esc(current?.name||'')+'"></label>'+
   '<label class="row"><input type="checkbox" id="profileDesktop" '+((current?.desktop??value!==0)?'checked':'')+'>'+t('デスクトップモードで起動','Launch in desktop mode')+'</label>'+
   '<small id="launchOptions" class="mono"></small>'+issueLine+
   dialogActions(current&&profiles.length>1?btn('launchRemove',t('削除','Remove'),'ghost danger'):'','saveProfile'),
   {setup:setupLaunchProfile,submit:()=>saveLaunchProfile()})
}
function setupLaunchProfile(){
 const options=()=>{
   const n=input('profileNumber').valueAsNumber
   $('#launchOptions').textContent=input('profileNumber').validity.valid?
     '--profile='+n+(input('profileDesktop').checked?' --no-vr':'')+'   ·   OSC '+(9000+n*2)+' / '+(9001+n*2):''
 }
 input('profileNumber').oninput=input('profileDesktop').oninput=options
 options()
}
async function saveLaunchProfile(remove=false){
 const profiles=state.config.launchProfiles
 const id=input('profileNumber').valueAsNumber
 const profile={id,name:input('profileName').value.trim(),desktop:input('profileDesktop').checked}
 try{
   if(!remove&&profiles.some(p=>p.id!==editedProfile&&p.id===id))throw Error(t('この番号は登録済みです','This profile number is already in use'))
   const next=remove?profiles.filter(p=>p.id!==editedProfile):editedProfile==null?
     [...profiles,profile]:profiles.map(p=>p.id===editedProfile?profile:p)
   await rpc('settings',{launchProfiles:next})
   dialog().close()
   await poll()
 }catch(error){
   showIssue(errorText(error))
 }
}
