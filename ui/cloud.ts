// The VRChat session behind hot reload and the lists, signed in on VRChat's own page.
// VRChat asks tools not to keep sessions, so storing one is the user's choice.
let rememberCloud=false
/** The contents of the panel at the bottom left. */
function vrchatLink(){
 const {avatar,connected,paused,config,hotReload:h}=state
 const profile=config.launchProfiles.find(p=>p.id===config.activeProfile)
 const ready=avatar&&connected&&config.osc&&!paused
 const status:Record<string,string>={
   preview:t('プレビュー','Preview'),unlinked:t('未連携','Not linked'),idle:t('アバター待ち','Waiting for avatar'),
   expired:t('再連携が必要です','Link again'),pending:t('ログイン待ち','Waiting for sign-in'),
   checking:t('確認中','Checking'),waiting:t('次の確認待ち','Waiting for next check'),
   watching:t('通知待ち','Listening'),polling:t('定期確認中','Polling'),sent:t('再読み込みを要求済み','Reload requested'),
   network:t('接続エラー','Connection error'),invalid:t('応答エラー','Invalid response'),
   limited:t('通信制限中','Rate limited'),unavailable:t('アクセスできません','Access unavailable'),
   noWindows:t('Windows 版の準備待ち','Waiting for Windows build'),
   codeExpired:t('QR コードの期限切れ','QR code expired'),
   noWindow:t('ログイン画面を開けません','Could not open the sign-in window'),
   unconfirmed:t('アバターを再確認できません','Could not confirm avatar'),
   noEcho:t('再読み込みを確認できません','Could not confirm reload')
 }
 const label=h.linked?(h.transient?t('今回のみ','This session only'):t('連携済み','Linked')):status[h.status]
 const detail=!config.hotReload?(h.transient?t('未保存','Not saved'):t('この PC に保存済み','Saved on this PC')):
   paused?t('一時停止中','Paused'):status[h.status]
 const cancel=t('キャンセル','Cancel')
 const disabled=h.status==='preview'?'disabled':''
 const tools=h.qr||h.status==='checking'?linkTool('unlinkCloud','cross',cancel)
   : h.signingIn?linkTool('openCloud','external',t('ログイン画面を表示','Show sign-in window'))+linkTool('unlinkCloud','cross',cancel)
   : h.linked?linkTool('unlinkCloud','logout',t('連携解除','Unlink'))
   : `<label class="row"><input id="rememberCloud" type="checkbox" ${rememberCloud?'checked':''} ${disabled}>${t('この PC に保存','Remember on this PC')}</label>${
     linkTool('linkCloud:qr','qr',t('QR コード','QR code'),disabled||(h.qrWait?'disabled':''))}${linkTool('linkCloud','external',t('ログイン','Sign in'),disabled)}`
 // The code floats above its row, so that nothing in the panel moves.
 const qr=h.qr?`<div class="qr-float"><svg class="link-qr" viewBox="-4 -4 ${h.qr.size+8} ${h.qr.size+8}" role="img" aria-label="${t('QR コード','QR code')}" shape-rendering="crispEdges"><path fill="#fff" d="M-4-4h${h.qr.size+8}v${h.qr.size+8}h-${h.qr.size+8}z"/><path d="${esc(h.qr.path)}"/></svg>
   <span class="grow">${t('スマートフォンの VRChat アプリにログインし、カメラで読み取って承認してください。','Sign in to the VRChat mobile app, then scan with your phone’s camera and approve.')}<code>${esc(h.code??'')}</code></span></div>`:''
 const wait=h.qrWait&&!h.linked&&!h.signingIn?t('QR コードは約 {0} 分後','QR code in about {0} min',h.qrWait):''
 const about=[label||'—',h.linked&&detail!==label?detail:'',h.linked&&h.version!=null?'v'+esc(h.version):'',wait].filter(Boolean).join(' · ')
 const manual=linkTool('reloadAvatar','sync',t('着用中のアバターを再読み込み','Reload the current avatar'),ready?'':'disabled')
 return `<section id="vrchatLink">
   ${section(t('接続','Connect')+(profile&&config.launchProfiles.length>1?' · '+esc(linkLabel(profile)):''))}
   <div class="panel">
     ${gameLink()}
     <div class="cloud-link">${linkRow(icon('cloud',20),t('クラウド','Cloud'),about,tools)}${qr}</div>
     ${toggle('hotReload',t('ホットリロード','Hot reload'),config.hotReload,'',manual)}
   </div>
 </section>`
}
