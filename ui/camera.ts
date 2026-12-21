'use strict'
// The desktop IPC uses the same validated controls and take as the MCP client.
const isCamera=(page:string)=>page==='camera'
const needsCameraState=(page:string)=>isCamera(page)||page==='general'
const cameraCall=(name:string,args:object={})=>send('camera',{name,args})
const cameraBtn=(action:string,label:string,cls='',disabled=false,extra='')=>
 btn('camera:'+action,label,cls,(disabled?'disabled ':'')+extra)
const cameraOffline=()=>!state.config.osc||!state.connected||state.paused
const shooting=()=>['scheduled','preparing','playing','rehearsing'].includes(state.timeline.phase)
function cameraSignature(){
 const s=state.timeline
 return [Object.keys(state.camera||{}),s.id,s.phase,s.busy,s.recording,s.photo_seconds!=null]
}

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
   seconds(shot.elapsed_ms)+' / '+seconds(shot.duration_ms??0)+' s':''
 bar.querySelector('small')!.textContent=time
 const progress=bar.querySelector('progress')!
 progress.hidden=shot.elapsed_ms==null
 progress.value=(shot.elapsed_ms??0)/(shot.duration_ms||1)
 progress.setAttribute('aria-label',t('再生位置','Playback position'))
 const button=bar.querySelector('button')!
 button.textContent=shot.phase==='scheduled'?t('予約を取り消す','Cancel schedule'):t('停止','Stop')
}


type CameraLabel = [key:string, ja:string, en:string]
function cameraControls(keys:CameraLabel[]){
 const locked=cameraOffline()||shooting()
 let mode='',buttons='',ranges=''
 for(const [key,ja,en] of keys){
   const c=state.camera?.[key]
   if(!c)continue
   const label=t(ja,en),title=`title="${esc(c.tool)}"`
   if(!c.schema){
     buttons+=cameraBtn('press',label,'',locked,`data-key="${key}" ${title}`)
   }else if(key==='Mode'){
     const modes=[t('オフ','Off'),t('写真','Photo'),t('ストリーム','Stream'),t('絵文字','Emoji'),t('マルチレイヤー','Multilayer'),t('プリント','Print'),t('ドローン','Drone')]
     const options=modes.map((name,i)=>cameraBtn('mode',name,'',locked,`data-lens="Mode" value="${i}" aria-pressed="${c.value===i}"`))
     mode=`<div class="setting camera-mode" ${title}>
       <h3 id="modeLabel">${label}</h3>
       <div role="group" aria-labelledby="modeLabel" class="mode-options">${options.join('')}</div>
     </div>`
   }else if(c.schema.type==='boolean'){
     buttons+=cameraBtn('toggle',label,'camera-toggle',locked,`data-lens="${key}" aria-pressed="${c.value===true}" ${title}`)
   }else{
     const {minimum,maximum,type}=c.schema
     ranges+=`<div class="setting lens-row" ${title}><h3 class="grow">${label}</h3>
       <input type="range" data-lens="${key}" aria-label="${esc(label)}" ${locked?'disabled':''} min="${minimum}" max="${maximum}" step="${type==='integer'?1:0.01}" value="${c.value??minimum}">
       <output class="num">${shortVal(c.value)}</output></div>`
   }
 }
 return mode+(buttons?`<div class="setting camera-buttons">${buttons}</div>`:'')+
   (ranges?`<div class="camera-ranges">${ranges}</div>`:'')
}

function noCamera(){
 return `<div class="padded stack"><p>${t('VRChat で OSC を有効にし、送信ポートを自動にして再検出してください。','Enable OSC in VRChat, set the send port to Auto and scan again.')}</p>
   <div class="row">${openAdvanced('')}</div></div>`
}

// Keep the viewfinder mounted while controls or timeline status change.
function renderCamera(){
 const root=$('#content')
 if(!$('#viewfinder')||root.dataset.cameraLocale!==lang){
   root.dataset.cameraLocale=lang
   root.innerHTML=`<div class="camera-top">
     ${previewPanel()}
     <aside class="panel" id="cameraLinks" aria-label="${t('撮影','Capture')}"></aside>
   </div>
   <div id="cameraControls">
     <div id="cameraBasics"></div>
     <div id="cameraSettings"></div>
     <section id="cameraDolly" class="stack"></section>
     <section id="cameraTimeline" class="stack"></section>
   </div>`
 }
 const update=(selector:string,html:string)=>{
   const el=$<HTMLElement & {markup?:string}>(selector)
   if(el.markup===html)return
   // Keep pending edits local to the form. Never move a date or a review
   // to a different shot.
   const samePlan=$('#shotPlan')?.dataset.plan===state.timeline.id
   const preserve=el.querySelectorAll('input#dollyDelay'+
     (samePlan?',#shotStart,#shotPlan pre':''))
   const active=document.activeElement
   el.innerHTML=html
   el.markup=html
   for(const field of preserve){
     const next=el.querySelector(field.id?'#'+field.id:'#shotPlan pre')
     if(!next)continue
     next.replaceWith(field)
     if(field===active&&field instanceof HTMLElement)field.focus({preventScroll:true})
   }
 }
 const adjustments=cameraControls([['Zoom','ズーム','Zoom'],['Exposure','露出','Exposure']])
 update('#cameraLinks',photoPanel()+adjustments+(shooting()?takePanel():'')+closePanel())
 update('#cameraBasics',capturePanel())
 update('#cameraSettings',cameraSettings())
 update('#cameraDolly',dollyPanel())
 update('#cameraTimeline',timelinePanel())
}

function capturePanel(){
 const basic=cameraControls([
   ['Mode','モード','Mode'],
   ['LookAtMe','自分を追う','Look at me'],['Lock','つかみをロック','Lock pickup']
 ])
 return basic?`<div class="panel">${basic}</div>`:noCamera()
}

let photoDelay=0
function photoTime(seconds:number){
 return seconds+t('秒',' s')
}
function photoPanel(){
 const controls=state.camera
 const lock=cameraOffline()||shooting()
 const counting=state.timeline.photo_seconds!=null
 const label=counting?t('取り消す','Cancel'):t('撮影','Take photo')
 const timer=t('タイマー','Timer')
 if(!controls?.Capture&&controls?.CaptureDelayed){
   return cameraBtn('press',icon('timer',18)+t('タイマー撮影','Timed photo'),'primary',lock,'data-key="CaptureDelayed"')
 }
 return `<div class="photo-controls">
   ${cameraBtn('photo',icon(counting?'cross':'camera',20)+label,counting?'danger':'primary',!counting&&(lock||!controls?.Capture),'data-key="Capture"')}
   <label for="photoDelay">${timer}<input type="range" id="photoDelay" aria-label="${timer}" min="0" max="10" step="1" value="${photoDelay}" ${lock||counting||!controls?.Capture?'disabled':''}>
     <output for="photoDelay">${photoTime(photoDelay)}</output>
   </label>
 </div>`
}
function closePanel(){
 return cameraBtn('press',icon('cross',15)+t('カメラを閉じる','Close camera'),'close-camera',cameraOffline()||shooting()||!state.camera?.Close,'data-key="Close"')
}

function cameraSettings(){
 const groups:[string,CameraLabel[]][]=[
   [t('レンズと色','Lens and color'),[
     ['FocalDistance','焦点距離','Focal distance'],['Aperture','絞り','Aperture'],['ShowFocus','焦点を表示','Show focus'],
     ['Hue','色相','Hue'],['Saturation','彩度','Saturation'],['Lightness','明度','Lightness']]],
   [t('映り込みと音声','Visibility and audio'),[
     ['LocalPlayer','自分','Self'],['RemotePlayer','ほかのプレイヤー','Other players'],['Environment','環境','Environment'],
     ['GreenScreen','グリーンバック','Green screen'],['ShowUIInCamera','UI を表示','Include UI'],['AudioFromCamera','カメラ位置の音声','Camera audio']]],
   [t('移動と追従','Motion and tracking'),[
     ['SmoothMovement','スムーズ移動','Smooth movement'],['SmoothingStrength','滑らかさ','Smoothing'],
     ['LookAtMeXOffset','追従位置 X','Tracking offset X'],['LookAtMeYOffset','追従位置 Y','Tracking offset Y'],
     ['AutoLevelRoll','ロールを補正','Auto level roll'],['AutoLevelPitch','ピッチを補正','Auto level pitch'],
     ['Flying','飛行','Flying'],['RollWhileFlying','飛行中のロール','Roll while flying'],['FlySpeed','飛行速度','Fly speed'],['TurnSpeed','旋回速度','Turn speed']]],
   [t('撮影オプション','Capture options'),[
     ['OrientationIsLandscape','横向き','Landscape'],['TriggerTakesPhotos','トリガーで撮影','Trigger takes photos'],
     ['FlingToClose','投げて閉じる','Fling to close']]]
 ]
 const [lens,visibility,motion,options]=groups.map(([title,keys])=>{
   const rows=cameraControls(keys)
   return rows?`<section class="stack">${section(title)}<div class="panel">${rows}</div></section>`:''
 })
 const columns=[visibility+lens,motion+options].filter(Boolean)
 return columns.length?`<div class="capture-grid">${columns.map(content=>`<div class="stack">${content}</div>`).join('')}</div>`:''
}

function dollyPanel(){
 const controls=state.camera||{},locked=cameraOffline()||shooting()
 const path=cameraControls([['DollyPathsStayVisible','ドリー経路を常に表示','Keep Dolly paths visible']])
 const ranges=cameraControls([['PhotoRate','撮影レート','Photo rate'],['Duration','撮影時間','Duration']])
 const play=controls.Play?`
   ${cameraBtn('playDolly',t('再生','Play'),'',locked)}${cameraBtn('stopDolly',t('停止','Stop'),'',locked)}
   ${controls.PlayDelayed?`<input id="dollyDelay" aria-label="PlayDelayed" type="number" min="0" max="${controls.PlayDelayed.schema?.maximum}" value="3" required>
     ${cameraBtn('delayDolly',t('遅延再生','Play delayed'),'',locked)}`:''}`:''
 if(!path&&!play&&!ranges)return ''
 return `${section('VRChat · Camera Dolly',pill('VRC+'))}
   <div class="panel">
     ${path||play?`<div class="entry">${path}${play}</div>`:''}
     ${ranges}
   </div>`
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

function paintCamera(){
 paintTake()
 paintPreview()
 const timer=$('.photo-controls output')
 if(timer)timer.textContent=photoTime(state.timeline.photo_seconds??photoDelay)
 for(const el of document.querySelectorAll<HTMLInputElement|HTMLButtonElement>('[data-lens]')){
   const value=state.camera?.[el.dataset.lens!]?.value
   if(el instanceof HTMLButtonElement){
     const on=el.dataset.lens==='Mode'?value===Number(el.value):value===true
     el.setAttribute('aria-pressed',String(on))
   }else if(el!==document.activeElement){
     el.nextElementSibling!.textContent=shortVal(value)
     if(value!=null)el.value=String(value)
   }
 }
}

function chooseCameraValue(key:string,mode?:number){
 const control=state.camera?.[key]
 if(!control)return
 const value=mode??(control.value!==true)
 if(control.value===value)return
 return optimistic('camera',key,value,'camera',{name:control.tool,args:{value}})
}

async function cameraAction(action:string,b:HTMLButtonElement){
 const controls=state.camera||{}
 const id=b.closest<HTMLElement>('#shotPlan')?.dataset.plan
 switch(action){
 case 'wide':return widenPreview()
 case 'photo':return send('photoTimer',{value:state.timeline.photo_seconds!=null?null:photoDelay})
 case 'press':return cameraCall(controls[b.dataset.key!].tool)
 case 'mode':return chooseCameraValue(b.dataset.lens!,Number(b.value))
 case 'toggle':return chooseCameraValue(b.dataset.lens!)
 case 'load':return $('#shotFile').click()
 case 'review':{
   const pre=$('#shotPlan pre')
   if(pre.hidden){
     const result=await cameraCall('timeline_preview',{id}) as {plan:unknown}
     pre.textContent=JSON.stringify(result.plan,null,2)
   }
   pre.hidden=!pre.hidden
   return
 }
 case 'play':return cameraCall('timeline_play',{id})
 case 'rehearse':return cameraCall('timeline_preview',{id,live:true})
 case 'schedule':{
   const date=input('shotStart')
   if(!date.reportValidity())return
   return cameraCall('timeline_schedule',{id,start_at:new Date(date.value).toISOString()})
 }
 case 'playDolly':case 'stopDolly':return cameraCall(controls.Play.tool,{value:action==='playDolly'})
 case 'delayDolly':{
   const delay=input('dollyDelay')
   if(delay.reportValidity())return cameraCall(controls.PlayDelayed.tool,{value:+delay.value})
 }
 }
}

async function cameraChange(el:HTMLInputElement|HTMLSelectElement){
 if(el.id==='shotRecording'){
   const id=el.closest<HTMLElement>('#shotPlan')!.dataset.plan
   el.blur()
   try{return await cameraCall('timeline_set_recording',{id,recording:el.value})}
   catch(e){el.value=state.timeline.recording??'none';throw e}
 }
 if(el.dataset.lens&&el.value!==''){
   const c=state.camera?.[el.dataset.lens]
   if(!c)return
   el.blur()
   const value=+el.value
   return optimistic('camera',el.dataset.lens,value,'camera',{name:c.tool,args:{value}})
 }
 if(el.id==='shotFile'&&el instanceof HTMLInputElement&&el.files?.length){
   const file=el.files[0]
   el.value=''
   if(file.size>262144)throw new Error(t('撮影計画は 256 KB 以内にしてください','Shot JSON exceeds 256 KB'))
   const plan=JSON.parse(await file.text())
   await cameraCall('timeline_create',plan)
   toast(t('撮影計画を読み込みました','Shot loaded'))
 }
}

interface VideoPreview {
 wide:boolean
 image:string
 error:string
 timer?:number
}
let preview:VideoPreview|null=null
function previewPanel(){
 return `<section id="viewfinder" aria-label="${t('VRChat のカメラ映像','VRChat camera view')}">
   <div id="previewScreen">
     <img id="cameraImage" alt="${t('カメラ映像','Camera view')}" hidden>
     <div id="previewEmpty">
       ${icon('camera',34)}
       <small id="previewInfo" role="status"></small>
     </div>
   </div>
   ${cameraBtn('wide',icon('expand',18),'ghost',false,'hidden')}
 </section>`
}

function paintPreview(){
 const screen=$('#viewfinder')
 if(!screen||document.hidden)return
 if(!preview){
   preview={wide:false,image:'',error:''}
   readPreview(preview)
 }
 const p=preview
 const wide=$<HTMLButtonElement>('[data-action="camera:wide"]')
 wide.hidden=!p?.image
 if(wide.getAttribute('aria-expanded')!==String(!!p?.wide)){
   wide.innerHTML=icon(p?.wide?'collapse':'expand',18)
   wide.setAttribute('aria-expanded',String(!!p?.wide))
   wide.setAttribute('aria-label',p?.wide?t('縮小','Collapse'):t('拡大','Expand'))
   $('.camera-top').classList.toggle('wide',!!p?.wide)
 }
 const image=$<HTMLImageElement>('#cameraImage')
 image.hidden=!p?.image
 $('#previewEmpty').hidden=!!p?.image
 if(p?.image){
   if(image.getAttribute('src')!==p.image){
     image.onerror=()=>previewError(p,t('映像を表示できません。','Could not display the image.'))
     image.src=p.image
   }
   return
 }
 image.removeAttribute('src')
 const info=$('#previewInfo')
 const hint=p.error||(state.camera?.Streaming?.value===false?
   t('「設定 → 一般」でストリーム出力をオンにしてください','Enable Stream output in Settings → General'):
   t('VRChatのストリーム出力を待っています','Waiting for the VRChat Spout stream'))
 if(info.textContent!==hint)info.textContent=hint
 info.classList.toggle('danger',!!p?.error)
}

function closePreview(){
 if(!preview)return
 clearTimeout(preview.timer)
 preview=null
 $('#cameraImage')?.removeAttribute('src')
 if(!state.simulation)rpc('cameraFrame',{active:false}).catch(fail)
}
function widenPreview(){
 if(!preview?.image)return
 preview.wide=!preview.wide
 paintPreview()
}
function previewError(p:VideoPreview,message:string){
 if(preview!==p)return
 clearTimeout(p.timer)
 p.wide=false
 p.error=message
 p.image=''
 paintPreview()
 p.timer=setTimeout(()=>readPreview(p),2500)
}

async function readPreview(p:VideoPreview){
 if(preview!==p||document.hidden)return
 try{
   const frame=state.simulation?(state.camera?.Streaming?.value===false?'':testSignal()):(await rpc('cameraFrame',{active:true})).image
   if(preview!==p||document.hidden)return
   p.image=frame||''
   if(!p.image)p.wide=false
   p.error=''
   paintPreview()
   p.timer=setTimeout(()=>readPreview(p),p.image?100:450)
 }catch(e){previewError(p,errorText(e))}
}

// Generated locally in the isolated preview.
function testSignal(){
 const x=Math.round(400+275*Math.sin(Date.now()/1000))
 const bars=['#dae4e6','#e6c454','#49d4ce','#6eb983','#c070bf','#e46f60','#6379bc','#425276']
 const svg=`<svg xmlns="http://www.w3.org/2000/svg" width="800" height="450">
  <rect width="800" height="450" fill="#11202b"/>
  ${bars.map((c,i)=>`<rect fill="${c}" x="${i*100}" y="0" width="100" height="320"/>`).join('')}
  <g fill="none" stroke="white" stroke-width="2"><rect x="40" y="22" width="720" height="406"/>
   <circle cx="400" cy="225" r="104"/><path d="M365 225h70 M400 190v70"/></g>
  <text x="400" y="382" fill="white" text-anchor="middle" font-size="26" font-family="monospace" letter-spacing="6">VRCQ · TEST</text>
  <circle cx="${x}" cy="405" r="7" fill="#71e3c6"/></svg>`
 return 'data:image/svg+xml,'+encodeURIComponent(svg)
}
document.addEventListener('visibilitychange',()=>{
 if(document.hidden)closePreview()
 else if(isCamera(tab))paintPreview()
})
