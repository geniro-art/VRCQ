// The browser-approved VRChat session behind hot reload.
let rememberCloud=true
function vrchatLink(){
 const {avatar,connected,paused,config,hotReload:h}=state
 const ready=avatar&&connected&&config.osc&&!paused
 const status:Record<string,string>={
   preview:t('プレビュー','Preview'),unlinked:t('未連携','Not linked'),idle:t('アバター待ち','Waiting for avatar'),
   expired:t('再連携が必要です','Link again'),pending:t('承認待ち','Awaiting approval'),
   checking:t('確認中','Checking'),waiting:t('次の確認待ち','Waiting for next check'),
   watching:t('通知待ち','Listening'),polling:t('定期確認中','Polling'),sent:t('再読み込みを要求済み','Reload requested'),
   network:t('接続エラー','Connection error'),invalid:t('応答エラー','Invalid response'),
   limited:t('通信制限中','Rate limited'),unavailable:t('アクセスできません','Access unavailable'),
   noWindows:t('Windows 版の準備待ち','Waiting for Windows build'),
   codeExpired:t('コードが無効です','Invalid or expired code'),
   unconfirmed:t('アバターを再確認できません','Could not confirm avatar')
 }
 const label=h.linked?(h.transient?t('今回のみ','This session only'):t('連携済み','Linked')):status[h.status]
 const detail=!config.hotReload?(h.transient?t('未保存','Not saved'):t('この PC に保存済み','Saved on this PC')):
   paused?t('一時停止中','Paused'):status[h.status]
 const cancel=t('キャンセル','Cancel')
 const disabled=h.status==='preview'?'disabled':''
 const link=h.code
   ? `<code class="device-code grow">${esc(h.code)}</code>${btn('openCloud',t('ブラウザーで承認','Approve in browser'),'primary')}${btn('unlinkCloud',icon('cross'),'ghost',`aria-label="${cancel}" title="${cancel}"`)}`
   : h.linked?`<span class="grow">${detail||'—'}${h.version!=null?' · v'+esc(h.version):''}</span>${btn('unlinkCloud',t('連携解除','Unlink'),'ghost')}`
   : h.status==='checking'?btn('unlinkCloud',cancel,'ghost')
   : `<label class="row grow"><input id="rememberCloud" type="checkbox" ${rememberCloud?'checked':''} ${disabled}>${t('この PC に保存','Remember on this PC')}</label>
       ${btn('linkCloud',t('連携する','Link'),'primary',disabled)}`
 const manual=btn('reloadAvatar',icon('sync')+t('再読み込み','Reload'),'',
   `title="${t('着用中のアバターを再読み込み','Reload the current avatar')}" ${ready?'':'disabled'}`)
 return `<section id="vrchatLink">
   ${section(t('VRChat と連携','Link to VRChat'),pill(label||'—',!!h.linked))}
   <div class="panel">
     <div class="setting">${link}</div>
     ${h.code?`<p class="entry">${t('vrchat.com でコードの一致を確認してから承認してください。','Check that the code matches on vrchat.com before approving.')}</p>`:''}
     ${toggle('hotReload',t('ホットリロード','Hot reload'),config.hotReload,'',manual)}
   </div>
 </section>`
}
