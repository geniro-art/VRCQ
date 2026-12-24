// The staged shot and its playback status.
const takePanel=()=>`<aside id="take" hidden>
  <div class="grow"><strong></strong><small></small></div>
  <progress max="1" value="0"></progress>
  <button class="danger" data-action="stopStudio"></button>
</aside>`
function paintTake(){
 const shot=state.timeline, bar=$('#take')
 if(!bar)return
 bar.hidden=!shot?.busy
 if(bar.hidden)return
 const label:Record<string,string>={
   scheduled:t('撮影予約','Scheduled'),preparing:t('撮影準備中','Preparing'),
   rehearsing:t('リハーサル','Rehearsal'),playing:t('タイムライン再生中','Playing timeline')
 }
 bar.querySelector('strong')!.textContent=label[shot.phase]
 const seconds=(ms:number)=>(ms/1000).toFixed(1)
 const time=shot.start_at?new Date(shot.start_at).toLocaleString(lang):shot.elapsed_ms!=null?
   seconds(shot.elapsed_ms)+' / '+seconds(shot.duration_ms??0)+'\u00a0s':''
 bar.querySelector('small')!.textContent=time
 const progress=bar.querySelector('progress')!
 progress.hidden=shot.elapsed_ms==null
 progress.value=(shot.elapsed_ms??0)/(shot.duration_ms||1)
 progress.setAttribute('aria-label',t('再生位置','Playback position'))
 const button=bar.querySelector('button')!
 button.textContent=shot.phase==='scheduled'?t('予約を取り消す','Cancel schedule'):t('停止','Stop')
}

function timelinePanel(){
 const s=state.timeline
 const locked=cameraOffline()||s.busy||s.generation!==state.generation
 const recording:Record<string,string>={none:t('録画なし','No recording'),dolly:'Dolly Video'}
 const id=s.id?`data-plan="${esc(s.id)}"`:''
 const plan=s.id?`<div class="panel" id="shotPlan" ${id}>
   <div class="entry">
    <div class="grow"><h3>${(s.duration_ms??0)/1000} s　·　${s.events} ${t('操作','events')} ${s.camera?' + Dolly':''}</h3>
      <code>${esc(s.id)}</code></div>
    <select id="shotRecording" aria-label="${t('録画方法','Recording mode')}" ${s.busy||s.generation!==state.generation?'disabled':''}>
     ${['none',...(s.camera&&(s.duration_ms??0)<=60000?['dolly']:[])].map(mode=>choice(mode,recording[mode],s.recording)).join('')}
    </select>
    ${cameraBtn('review',t('内容を確認','Review'))}
   </div>
   <pre class="mono" hidden></pre>
   <div class="entry">
    <div class="grow"><small>${t('リハーサルも実際に動きます。Capture は None にしてください。','Rehearsal moves the camera and avatar. Set Capture to None.')}</small></div>
    ${cameraBtn('rehearse',t('リハーサル','Rehearse'),'',locked)}
    ${cameraBtn('play',s.recording==='none'?t('今すぐ再生','Play now'):t('録画して再生','Record & play'),'primary',locked)}
   </div>
   <div class="entry">
    <label class="grow" for="shotStart">${t('開始日時（現地時間）','Start time (local)')}</label>
    <input id="shotStart" type="datetime-local" step="1" required>
    ${cameraBtn('schedule',t('予約','Schedule'),'',locked)}
   </div>
   ${s.generation!==state.generation?`<p class="entry">${t('操作が変わりました。計画を読み込み直してください。','Controls changed. Load the plan again.')}</p>`:''}
  </div>`:''
 const phases:Record<string,string>={ready:t('準備完了','Ready'),completed:t('完了','Completed'),stopped:t('停止済み','Stopped'),error:t('エラー','Error')}
 const phase=phases[s.phase]
 return `${section(t('撮影計画','Shot plan'),`<div class="row">${phase?pill(phase):''}
    <input type="file" id="shotFile" accept=".json,application/json" hidden>
    ${cameraBtn('load',icon('upload')+t('JSON を開く','Open JSON'),'',s.busy)}</div>`)}
   ${plan}`
}
