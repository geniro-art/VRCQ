// General and Advanced settings.
function streamOutput(){
 const live=state.camera?.Streaming
 return live?.schema?.type==='boolean'&&typeof live.value==='boolean'?live.value:state.config.streamOutput
}
function setStreamOutput(value:boolean){
 return state.camera?.Streaming?.schema?.type==='boolean'
   ?optimistic('camera','Streaming',value,'streamOutput',{value})
   :optimistic('config','streamOutput',value,'streamOutput',{value})
}
function mcpEndpoint(port:number){
 const host='http://127.0.0.1:'
 return `<div id="mcpEndpoint">
   <code id="mcpUrl">${host}${port}/mcp</code>
   ${btn('mcpEdit',t('編集','Edit'),'ghost','aria-controls="mcpEditor"')}
   <div id="mcpEditor" hidden>
     <code>${host}<input id="mcpPort" aria-label="${t('MCP ポート','MCP port')}" type="number" min="1024" max="65535" required value="${port}">/mcp</code>
     ${btn('mcpPort',t('保存','Save'))}${btn('mcpCancel',t('キャンセル','Cancel'),'ghost')}
   </div>
 </div>`
}
function editMcpPort(open:boolean){
 const edit=$<HTMLButtonElement>('[data-action="mcpEdit"]')
 if(!edit)return
 $('#mcpUrl').hidden=edit.hidden=open
 $('#mcpEditor').hidden=!open
 const port=input('mcpPort')
 port.value=String(state.config.mcpPort)
 if(open){port.focus();port.select()}
 else edit.focus()
}
function advanced(){
 const {config:c,receive,remote}=state
 const ports=c.osc?`<small class="mono">127.0.0.1 &nbsp; RX ${receive||'—'} &nbsp; TX ${remote}</small>`:''
 return `${section(t('接続','Connection'),ports)}
 <div class="panel">
   ${toggle('osc',t('OSC 通信','OSC connection'),c.osc,'',btn('oscHelp','?','ghost',`aria-label="${t('OSC の設定方法','OSC setup help')}"`))}
   <div class="entry">
     <h3 class="grow">${t('送信ポート','Send port')}</h3>
     <input id="port" aria-label="OSC port" type="number" min="0" max="65535" placeholder="${t('自動','Auto')}" value="${c.port||''}">${btn('port',t('保存','Save'))}
   </div>
   ${toggle('mcp','MCP',c.mcp,'',mcpEndpoint(c.mcpPort))}
 </div>
 ${profileSettings()}
 ${manualLibrary()}
 ${section(t('通信モニター','Monitor'),`<div class="row">${btn('freeze',frozen?t('再開','Resume'):t('固定','Freeze'))}${btn('clear',t('消去','Clear'))}</div>`)}
 <div class="panel"><div id="stat" class="mono"></div><div id="log"></div></div>`
}
function startupRow(target:'unity'|'vrchat',label:string){
 const modes=[['off',t('オフ','Off')],['ui',t('UIあり','With UI')],['background',t('UIなし','No UI')]] as const
 return `<div class="setting" id="startup-${target}">
   <h3 class="grow" id="launch-${target}">${label}</h3>
   <div class="startup-options" role="group" aria-labelledby="launch-${target}">
     ${modes.map(([mode,name])=>btn('startup:'+target+':'+mode,name,'',`value="${mode}"`)).join('')}
   </div>
 </div>`
}
function settings(){
 const {config}=state
 const languages=[['auto',t('自動','Auto')],['ja','日本語'],['en','English']]
 const languageButtons=languages.map(([code,label])=>{
   const selected=code===(config.locale||'auto')
   return btn('lang:'+code,label,selected?'down':'',`aria-pressed="${selected}" lang="${code==='auto'?lang:code}"`)
 }).join('')
 return `<div class="general">
 <div class="panel">
   ${updatePanel()}
   <div class="setting">
     ${icon('globe',24)}<h3 class="grow" id="language">${t('表示言語','Display language')}</h3>
     <div class="row" role="group" aria-labelledby="language">${languageButtons}</div>
   </div>
   ${toggle('keys',t('マウス・キー操作','Mouse & key bindings'),config.input,'keyboard',
     btn('shortcuts',t('割り当て','Edit keys'),'ghost','aria-haspopup="dialog"'))}
   <div class="setting">
     ${icon('windows',24)}<h3 class="grow" id="focusLabel">${t('ウィンドウ切替','Switch windows')}</h3>
     ${btn('focusKey',focusLabel(config.focusKey),'','aria-haspopup="dialog" aria-labelledby="focusLabel focusKey" id="focusKey"')}
   </div>
   ${toggle('presets',t('対応アバターを自動検出','Detect compatible avatars'),config.presets,'avatar')}
   ${toggle('pauseGimmicksWithCamera',t('VRChatのカメラ使用中は専用ギミックを一時停止','Pause gimmicks while the in-game camera is open'),config.pauseGimmicksWithCamera,'pause')}
   ${toggle('streamOutput',t('ストリーム出力','Stream output'),streamOutput(),'camera')}
 </div>
 <div class="general-links">
   <section>
     ${section(t('自動起動','Automatic startup'))}
     <div class="panel">
       ${startupRow('unity',t('Unity と同時に起動','Launch with Unity'))}
       ${startupRow('vrchat',t('VRChat と同時に起動','Launch with VRChat'))}
     </div>
   </section>
   ${vrchatLink()}
 </div>
 ${state.installed?`<div class="panel"><div class="setting">
   ${icon('trash',24)}<h3 class="grow">${t('VRCQ をアンインストール','Uninstall VRCQ')}</h3>
   ${btn('uninstall',t('アンインストール','Uninstall'),'danger','id="uninstall" aria-haspopup="dialog"')}
 </div></div>`:''}
 </div>`
}
function confirmUninstall(){
 openDialog(`<h2>${t('VRCQ をアンインストールしますか？','Uninstall VRCQ?')}</h2>
 <p>${t('VRCQ を閉じて削除します。自動起動も解除されます。設定と操作プロファイルはこの PC に残ります。','VRCQ will close and be removed, including automatic startup. Your settings and control profiles stay on this PC.')}</p>
 ${issueLine}
 <div class="between">${btn('cancel',t('キャンセル','Cancel'),'ghost','autofocus')}${btn('uninstall:confirm',t('アンインストール','Uninstall'),'danger')}</div>`)
}
async function uninstall(button:HTMLButtonElement){
 button.disabled=true
 try{
   await rpc('uninstall')
 }catch(error){
   const reason=errorText(error)
   showIssue(reason==='shooting'?t('撮影が終わってからアンインストールしてください。','Finish the shot before uninstalling.'):
     reason==='start'?t('アンインストーラーを起動できません。Windows の「インストールされているアプリ」から削除してください。','Could not start the uninstaller. Use Installed apps in Windows.'):reason)
   button.disabled=false
 }
}
function paintSettings(){
 $('#content').querySelectorAll<HTMLButtonElement>('[role=switch]').forEach(button=>{
   const key=button.dataset.action
   if(key==='streamOutput'){
     button.disabled=state.paused||shooting()
     button.setAttribute('aria-checked',String(streamOutput()))
     return
   }
   const on=state.config[key==='keys'?'input':key as SettingKey]
   if(key==='hotReload'){
     button.disabled=!on&&!state.hotReload.linked
     button.title=button.disabled?t('先に VRChat と連携してください','Link to VRChat first'):
       t('アバターの更新を検知したら自動で再読み込み','Automatically reload the avatar when its Windows build changes')
   }
   button.setAttribute('aria-checked',String(on))
 })
}
function paintGeneral(){
 const key=$('#focusKey')
 const blocked=!!state.window?.focusBlocked
 key.textContent=focusLabel(state.config.focusKey)+(blocked?t('（使用中）',' (in use)'):'')
 key.classList.toggle('danger',blocked)
 for(const target of ['unity','vrchat'] as const){
   document.querySelectorAll<HTMLButtonElement>('#startup-'+target+' button').forEach(button=>{
     button.setAttribute('aria-pressed',String(button.value===state.startupModes[target]))
   })
 }
}
function paintMonitor(){
 const count=$('#stat')
 if(count)count.textContent=`OSC RX ${state.rx} / TX ${state.tx} · OSCQuery HTTP ${state.queryRequests??0} (${t('一覧','trees')} ${state.queryTrees??0})`
 if($('#log')&&!frozen)$('#log').innerHTML=state.log?.map(([d,a,v])=>{
   const values=v.map(x=>typeof x==='number'?`<span class="numeric">${shortVal(x)}</span>`:esc(shortVal(x)))
   return `<div class="line">${pill(d,d==='RX')}<code class="grow">${esc(a)}</code><code>${values.join(' ')}</code></div>`
 }).join('')||`<p class="padded">${t('まだ通信がありません。','No messages yet.')}</p>`
}
