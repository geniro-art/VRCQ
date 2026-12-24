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
 return [Object.keys(state.camera||{}),state.cameraOpen,s.id,s.phase,s.busy,s.recording,s.photo_seconds!=null]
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
   seconds(shot.elapsed_ms)+' / '+seconds(shot.duration_ms??0)+'\u00a0s':''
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
     <aside class="panel" id="cameraLinks" aria-label="${t('撮影','Capture')}">
       <div class="capture-controls"></div>
     </aside>
   </div>
   <div id="cameraControls">
     <div id="cameraBasics"></div>
     <div id="cameraSettings" class="capture-grid">
       <div id="cameraImageSettings" class="stack"></div>
       <div class="stack">
         ${resolutionPanel()}
         <div id="cameraMotion" class="stack"></div>
       </div>
     </div>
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
 update('.capture-controls',photoPanel()+adjustments+(shooting()?takePanel():'')+cameraFooter())
 update('#cameraBasics',capturePanel())
 const {image,motion}=cameraSettings()
 update('#cameraImageSettings',image)
 update('#cameraMotion',motion)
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
function cameraFooter(){
 const locked=cameraOffline()||shooting()
 const button=state.cameraOpen
   ?cameraBtn('close',icon('cross',15)+t('カメラを閉じる','Close camera'),'',locked||!(state.camera?.Mode||state.camera?.Close),'data-key="Close"')
   :cameraBtn('open',icon('camera',15)+t('カメラを開く','Open camera'),'',locked||!state.camera?.Mode,'data-key="Open"')
 return `<div class="camera-footer">
   <small id="flightHint" hidden></small>
   ${cameraBtn('spout','Spout','',false,`data-key="Streaming" aria-label="${t('Spout 出力','Spout output')}" hidden`)}
   ${button}
 </div>`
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
 return {image:visibility+lens+options,motion}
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

let lastCameraMode:number|undefined
function paintCamera(){
 // Remember only a mode reported by VRChat, never an unconfirmed click.
 const mode=snapshot.camera?.Mode?.value
 if(typeof mode==='number'&&Number.isInteger(mode)&&mode>=1&&mode<=6)lastCameraMode=mode
 paintTake()
 paintPreview()
 const timer=$('.photo-controls output')
 if(timer)timer.textContent=photoTime(state.timeline.photo_seconds??photoDelay)
 for(const el of document.querySelectorAll<HTMLInputElement|HTMLButtonElement>('[data-lens]')){
   const value=state.camera?.[el.dataset.lens!]?.value
   if(el instanceof HTMLButtonElement){
     const on=el.dataset.lens==='Mode'?value===Number(el.value):value===true
     el.setAttribute('aria-pressed',String(on))
     if(el.dataset.lens==='GreenScreen'&&state.camera?.Environment?.schema?.type==='boolean'){
       el.title=on?t('オフにすると環境が映ります','Turning this off shows the environment')
         :t('環境を隠してグリーンバックを表示','Hide the environment and show the green screen')
     }
   }else if(el!==document.activeElement){
     el.nextElementSibling!.textContent=shortVal(value)
     if(value!=null)el.value=String(value)
   }
 }
}

function toggleCameraValue(key:string){
 const camera=state.camera
 const control=camera?.[key]
 if(!control)return
 const value=control.value!==true
 const set=(name:string,value:boolean)=>
   optimistic('camera',name,value,'camera',{name:camera[name].tool,args:{value}})
 // GreenScreen and Environment are separate masks. Explicitly turn off
 // the old background before restoring the other, even if OSC says it is off.
 if(key==='GreenScreen'||key==='Environment'){
   if(camera.Mode&&!state.cameraOpen){
     toast(t('VRChatのクイックメニューからカメラを開いてください。','Open the camera from the VRChat Quick Menu.'))
     return
   }
   if(camera.Environment?.schema?.type==='boolean'&&camera.GreenScreen?.schema?.type==='boolean'){
     if(key==='GreenScreen'&&value)return Promise.all([set('Environment',false),set('GreenScreen',true)])
     if(key==='GreenScreen'||value)return Promise.all([set('GreenScreen',false),set('Environment',true)])
   }
 }
 return set(key,value)
}

// Close can leave the stream camera open. Use Mode for both directions and
// keep the controls on VRChat's reported mode until the change is confirmed.
let modeRequest=0
async function setCameraMode(mode:number,startOutput=false){
 const camera=state.camera
 if(!camera||cameraOffline()||shooting())return
 const request=++modeRequest, generation=state.generation
 const current=()=>request===modeRequest&&generation===state.generation&&!cameraOffline()&&!shooting()&&isCamera(tab)
 const confirmed=()=>mode===0?!snapshot.cameraOpen:snapshot.cameraOpen&&snapshot.camera?.Mode?.value===mode
 if(camera.Mode)await cameraCall(camera.Mode.tool,{value:mode})
 else if(mode===0&&camera.Close)await cameraCall(camera.Close.tool)
 else return
 if(!current()||(!startOutput&&confirmed()))return
 // Give VRChat a frame to apply the mode before enabling Spout.
 await new Promise(resolve=>setTimeout(resolve,250))
 if(!current())return
 await poll()
 if(current()&&!confirmed()){
   // Re-read OSCQuery once if the UDP feedback was missed.
   await rpc('refresh')
   await new Promise(resolve=>setTimeout(resolve,1200))
   if(current())await poll()
 }
 if(!current())return
 if(!confirmed()){
   toast(mode===0?t('VRChatでカメラの終了を確認できませんでした。','Could not confirm that VRChat closed the camera.')
     :!snapshot.cameraOpen?t('VRChatのクイックメニューからカメラを開いてください。','Open the camera from the VRChat Quick Menu.')
     :t('VRChatでモードの変更を確認できませんでした。','Could not confirm the camera mode in VRChat.'))
   return
 }
 if(startOutput&&state.camera?.Streaming)return setStreamOutput(true)
}

async function cameraAction(action:string,b:HTMLButtonElement){
 const controls=state.camera||{}
 const id=b.closest<HTMLElement>('#shotPlan')?.dataset.plan
 switch(action){
 case 'photo':return send('photoTimer',{value:state.timeline.photo_seconds!=null?null:photoDelay})
 case 'press':return cameraCall(controls[b.dataset.key!].tool)
 case 'close':return setCameraMode(0)
 case 'open':case 'mode':{
   const stream=!!controls.Streaming&&streamOutput()
   const mode=action==='open'?lastCameraMode??(stream?2:1):Number(b.value)
   return setCameraMode(mode,mode===2&&stream)
 }
 case 'spout':
   modeRequest++
   return setStreamOutput(!streamOutput())
 case 'startStream':return setCameraMode(2,true)
 case 'toggle':return toggleCameraValue(b.dataset.lens!)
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
 if(el.id==='previewEdge'||el.id==='previewFps'){
   const edge=select('previewEdge'),fps=select('previewFps')
   const value={edge:+edge.value,fps:+fps.value}
   refreshPreview()
   try{await send('cameraPreview',{value})}
   catch(error){
     if(el.isConnected&&+edge.value===value.edge&&+fps.value===value.fps){
       edge.value=String(state.config.cameraPreview.edge)
       fps.value=String(state.config.cameraPreview.fps)
       refreshPreview()
     }
     throw error
   }
   return
 }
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

function paintVideoSize(){
 const size=$('#videoSize')
 if(!size)return
 const text=preview?.sourceSize?'Spout '+preview.sourceSize+' → '+preview.frameSize:t('Spout 未受信','No Spout signal')
 if(size.textContent===text)return
 size.textContent=text
 size.title=preview?.sourceSize?t('Spout 受信 ','Spout input ')+preview.sourceSize+' → '+t('プレビュー ','Preview ')+preview.frameSize:text
 const [w,h]=preview?.sourceSize.split('×').map(Number)||[]
 for(const option of select('previewEdge').options){
   const n=+option.value
   option.textContent=!w||!h||w*9===h*16?n+'×'+n*9/16:t('長辺 '+n+' px',n+' px long edge')
 }
}
function resolutionPanel(){
 const {edge,fps}=state.config.cameraPreview
 const previewSize=t('プレビュー解像度の上限','Preview resolution limit')
 const rate=t('更新頻度の上限','Frame rate limit')
 return `<section id="cameraResolution" class="stack">
   ${section(t('解像度','Resolution'),'<small id="videoSize"></small>')}
   <div class="panel">
     <div class="setting">
       <label for="previewEdge">${t('プレビュー','Preview')}</label>
       <select id="previewEdge" title="${previewSize}" aria-label="${previewSize}">
         ${[640,960,1280,1920].map(n=>choice(n,n+'×'+n*9/16,edge)).join('')}
       </select>
       <select id="previewFps" title="${rate}" aria-label="${rate}">
         ${[5,10,15,30].map(n=>choice(n,n+' fps',fps)).join('')}
       </select>
     </div>
   </div>
 </section>`
}
interface VideoPreview {
 receiving:boolean
 image:string
 frameSize:string
 sourceSize:string
 error:string
 timer?:number
}
let preview:VideoPreview|null=null
function previewPanel(){
 return `<section id="viewfinder" aria-label="${t('VRChat のカメラ映像','VRChat camera view')}">
   <div id="previewScreen">
     <img id="cameraImage" alt="${t('カメラ映像','Camera view')}" role="button" aria-describedby="flightHint" draggable="false" hidden>
     <div id="previewEmpty">
       ${icon('camera',34)}
       <small id="previewInfo" role="status"></small>
       ${cameraBtn('startStream',t('ストリームを開始','Start stream'),'',false,'hidden')}
     </div>
   </div>
 </section>`
}

function paintPreview(){
 const screen=$('#viewfinder')
 if(!screen||document.hidden)return
 const output=$<HTMLButtonElement>('[data-action="camera:spout"]')
 const start=$<HTMLButtonElement>('[data-action="camera:startStream"]')
 const enabled=streamOutput()
 output.hidden=state.camera?.Streaming?.schema?.type!=='boolean'
 // VRChat may leave VRCSender1 mapped after Streaming turns off. Release
 // the GPU reader and invalidate any outstanding frame before clearing the UI.
 const receiving=enabled
 if(preview?.receiving!==receiving){
   closePreview()
   preview={receiving,image:'',frameSize:'',sourceSize:'',error:''}
   if(receiving)readPreview(preview)
 }
 const p=preview
 paintVideoSize()
 output.disabled=start.disabled=cameraOffline()||shooting()
 output.setAttribute('aria-pressed',String(enabled))
 const label='Spout '+(enabled?'ON':'OFF')
 if(output.textContent!==label){
   output.textContent=label
   output.title=enabled?t('Spout をオフにする','Turn off Spout'):t('Spout をオンにする','Turn on Spout')
   start.textContent=enabled?t('ストリームを開始','Start stream'):t('Spout をオンにする','Turn on Spout')
   start.title=t('ストリームモードに切り替えて Spout をオンにします','Switch to Stream mode and turn on Spout')
 }
 start.hidden=output.hidden||!state.camera?.Mode||!!p.image||!!p.error
 const image=$<HTMLImageElement>('#cameraImage')
 image.hidden=!p.image
 $('#previewEmpty').hidden=!!p.image
 paintFlight(image)
 if(p.image){
   if(image.getAttribute('src')!==p.image){
     image.onerror=()=>previewError(p,t('映像を表示できません。','Could not display the image.'))
     image.src=p.image
   }
   return
 }
 image.removeAttribute('src')
 const info=$('#previewInfo')
 const hint=p.error||(cameraOffline()?t('VRChatの接続を確認してください','Check your VRChat connection')
   :output.hidden?t('VRChatでストリーム出力をオンにしてください','Turn on stream output in VRChat')
   :!enabled?t('Spout はオフです','Spout is off')
   :t('映像未受信。VRChatのクイックメニューからカメラを開いてください','No video yet. Open the camera from the VRChat Quick Menu.'))
 if(info.textContent!==hint)info.textContent=hint
 info.classList.toggle('danger',!!p?.error)
}

function closePreview(){
 if(!preview)return
 stopFlight()
 modeRequest++
 clearTimeout(preview.timer)
 const receiving=preview.receiving
 preview=null
 $('#cameraImage')?.removeAttribute('src')
 if(receiving&&!state.simulation)rpc('cameraFrame',{active:false}).catch(fail)
}
function previewError(p:VideoPreview,message:string){
 if(preview!==p)return
 clearTimeout(p.timer)
 p.error=message
 p.image=''
 p.frameSize=p.sourceSize=''
 paintPreview()
 p.timer=setTimeout(()=>readPreview(p),2500)
}

// Apply the selected limits before the settings reply. If a frame is in
// flight, let that read finish so there is only ever one capture loop.
function refreshPreview(){
 if(preview?.timer===undefined)return
 clearTimeout(preview.timer)
 readPreview(preview)
}
async function readPreview(p:VideoPreview):Promise<void>{
 if(preview!==p||!p.receiving||document.hidden)return
 p.timer=undefined
 try{
   const edge=+select('previewEdge').value
   const started=performance.now()
   const frame:PreviewReply=state.simulation?testSignal(edge):await rpc('cameraFrame',{active:true,edge})
   if(preview!==p||document.hidden)return
   if(edge!==+select('previewEdge').value)return readPreview(p)
   p.image=frame.image||''
   p.sourceSize=frame.width&&frame.height?`${frame.width}×${frame.height}`:''
   const width=frame.previewWidth??frame.width,height=frame.previewHeight??frame.height
   p.frameSize=width&&height?`${width}×${height}`:''
   if(width&&height){
     const style=$('.camera-top').style,ratio=String(width/height)
     if(style.getPropertyValue('--frame-ratio')!==ratio)style.setProperty('--frame-ratio',ratio)
   }
   p.error=''
   paintPreview()
   const fps=+select('previewFps').value
   const delay=Math.max(0,1000/fps-(performance.now()-started))
   p.timer=setTimeout(()=>readPreview(p),p.image?delay:450)
 }catch(e){previewError(p,errorText(e))}
}

// Generated locally in the isolated preview.
function testSignal(edge:number):PreviewReply{
 const height=edge*9/16
 const x=Math.round(400+275*Math.sin(Date.now()/1000))
 const camera=state.camera
 const green=camera?.GreenScreen?.value===true
 const background=green?`hsl(${camera.Hue?.value??120},${camera.Saturation?.value??100}%,${camera.Lightness?.value??50}%)`:'#11202b'
 const bars=green||camera?.Environment?.value===false?[]:['#dae4e6','#e6c454','#49d4ce','#6eb983','#c070bf','#e46f60','#6379bc','#425276']
 const svg=`<svg xmlns="http://www.w3.org/2000/svg" width="${edge}" height="${height}" viewBox="0 0 800 450">
  <rect width="800" height="450" fill="${background}"/>
  ${bars.map((c,i)=>`<rect fill="${c}" x="${i*100}" y="0" width="100" height="320"/>`).join('')}
  <g fill="none" stroke="white" stroke-width="2"><rect x="40" y="22" width="720" height="406"/>
   <circle cx="400" cy="225" r="104"/><path d="M365 225h70 M400 190v70"/></g>
  <text x="400" y="382" fill="white" text-anchor="middle" font-size="26" font-family="monospace" letter-spacing="6">VRCQ · TEST</text>
  <circle cx="${x}" cy="405" r="7" fill="#71e3c6"/></svg>`
 return {image:'data:image/svg+xml,'+encodeURIComponent(svg),width:1920,height:1080,previewWidth:edge,previewHeight:height}
}
document.addEventListener('visibilitychange',()=>{
 if(document.hidden)closePreview()
 else if(isCamera(tab))paintPreview()
})
