// The desktop owns the release URL, signatures and installer. The WebView
// can request only a check or the exact version the user chose.
interface UpdateInfo { version:string|null; portable:boolean }
let updateInfo:UpdateInfo|undefined
let updateProgress:''|'checking'|'installing'=''
let updateError=''
function shotBusy(){
  return state.timeline?.busy||state.timeline?.photo_seconds!=null
}
function updatePanel(){
  const target=updateInfo?.version
  const status:Record<string,string>={
    checking:t('更新を確認中…','Checking for updates…'),
    installing:t('ダウンロードと署名の検証中…','Downloading and verifying…'),
    network:t('配布先に接続できません。','Unable to reach the release server.'),
    signature:t('署名を確認できないため更新を中止しました。','Signature check failed. Update cancelled.'),
    invalid:t('更新情報を読み取れません。','Invalid update information.'),
    changed:t('配布版が変わりました。もう一度確認してください。','Release changed. Check again.'),
    write:t('インストーラーを保存できません。','Cannot save the installer.'),
    start:t('インストーラーを起動できません。','Could not start the installer.'),
    shooting:t('撮影が終わってから更新してください。','Finish the shot before updating.'),
    preview:t('プレビューでは更新を確認しません。','Updates are disabled in the preview.')
  }
  const reason=updateProgress||updateError||(target&&shotBusy()?'shooting':'')
  const message=reason?status[reason]||t('更新できませんでした。','Update failed.'):
    target?t('利用可能なバージョン','Available version')+' '+target:
    updateInfo?t('最新版です','Up to date'):''
  const apply=updateInfo?.portable?t('インストールして再起動','Install and restart'):t('更新して再起動','Update and restart')
  if(state.packaged)return `<div class="setting" id="updates">
    ${icon('sync',24)}
    <h3>${esc($('#caption').title)}</h3>
    <span class="grow">${t('Microsoft Store 版は Windows が自動で更新します。GitHub の MSIX 版は新しいファイルを開いて更新します。','Windows updates the Microsoft Store edition. For the MSIX from GitHub, open the newer file.')}</span>
  </div>`
  return `<div class="setting" id="updates">
    ${icon('sync',24)}
    <h3>${esc($('#caption').title)}</h3>
    <span class="grow" role="status">${esc(message)}</span>
    ${btn('update:check',t('更新を確認','Check for updates'),'',updateProgress?'disabled':'')}
  </div>${target?`<div class="setting">
    <p class="grow">${updateInfo?.portable?t('スタートメニューに新版を追加します。現在のフォルダーは残ります。','Installs to the Start menu and keeps the current folder.'):t('VRCQ を開き直します。MCP は一時的に切断されます。','VRCQ will reopen. MCP will briefly disconnect.')}</p>
    ${btn('update:apply',apply,'primary',updateProgress||shotBusy()?'disabled':'')}
  </div>`:''}`
}
async function checkUpdate(apply=false){
  if(updateProgress)return
  if(window.vrcqPreview){updateError='preview';render(true);return}
  const version=apply?updateInfo?.version:undefined
  if(apply&&(!version||shotBusy()))return
  updateError=''
  updateProgress=apply?'installing':'checking'
  render(true)
  try{
    updateInfo=await rpc('update',{version}) as UpdateInfo
  }catch(error){
    updateError=errorText(error)
    updateInfo=undefined
  }finally{
    updateProgress=''
    if(tab==='general')render(true)
  }
}
