// VRChat launch profiles. Each has its own OSC ports, account and settings.
// The menu on the VRChat mark lists, adds and edits them.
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
   // A new profile is the one to set up next.
   await rpc('settings',{launchProfiles:next,...(!remove&&editedProfile==null&&{activeProfile:id})})
   dialog().close()
   await poll()
 }catch(error){
   showIssue(errorText(error))
 }
}
