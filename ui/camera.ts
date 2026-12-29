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

/** Two decimals, like the slider steps, leave room for the slider. */
const lensValue=(v:unknown)=>typeof v==='number'?String(+v.toFixed(2)):'—'
type CameraLabel = [key:string, ja:string, en:Phrase]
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
     const options=modes.map((name,i)=>cameraBtn('mode',name,'',locked||!state.cameraOpen,`data-lens="Mode" value="${i}" aria-pressed="${c.value===i}"`))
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
       <output class="num">${lensValue(c.value)}</output>${
       resetButton('camera:reset',label,t('初期値に戻す','Restore default'),`data-key="${key}"`)}</div>`
   }
 }
 return mode+(buttons?`<div class="setting camera-buttons">${buttons}</div>`:'')+
   (ranges?`<div class="camera-ranges">${ranges}</div>`:'')
}

function noCamera(){
 return `<p class="padded">${t('VRChat で OSC を有効にし、送信ポートを自動にして再検出してください。','Enable OSC in VRChat, set the send port to Auto and scan again.')}</p>`
}

// Keep the viewfinder mounted while controls or timeline status change.
function renderCamera(root:HTMLElement){
 if(!root.querySelector('#viewfinder')||root.dataset.cameraLocale!==lang){
   root.dataset.cameraLocale=lang
   root.innerHTML=`<div class="camera-top">
     ${previewPanel()}
     <aside class="panel" id="cameraLinks" aria-label="${t('撮影','Capture')}">
       <div class="capture-controls"></div>
     </aside>
   </div>
   <div id="cameraControls">
     <div id="cameraBasics"></div>
     <section id="cameraViewpoint" class="stack"></section>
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
 update('#cameraViewpoint',viewpointPanel())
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
 return t('{0}秒','{0} s',seconds)
}
function photoPanel(){
 const controls=state.camera
 // VRChat takes no photo while its camera is closed.
 const lock=cameraOffline()||shooting()||(!!controls?.Mode&&!state.cameraOpen)
 const counting=state.timeline.photo_seconds!=null
 const label=counting?t('取り消す','Cancel'):t('撮影','Take photo')
 const timer=t('タイマー','Timer')
 if(!controls?.Capture&&controls?.CaptureDelayed){
   return cameraBtn('press',icon('timer',18)+t('タイマー撮影','Timed photo'),'primary',lock,'data-key="CaptureDelayed"')
 }
 return `<div class="photo-controls">
   ${cameraBtn('photo',icon(counting?'cross':'camera',20)+label,counting?'danger':'primary',!counting&&(lock||!controls?.Capture),'data-key="Capture"')}
   <div class="photo-delay"><label for="photoDelay">${timer}<input type="range" id="photoDelay" aria-label="${timer}" min="0" max="10" step="1" value="${photoDelay}" ${lock||counting||!controls?.Capture?'disabled':''}>
     <output for="photoDelay">${photoTime(photoDelay)}</output>
   </label>${resetButton('camera:resetDelay',timer,t('リセット','Reset'))}</div>
 </div>`
}
function cameraFooter(){
 const locked=cameraOffline()||shooting()
 // VRChat echoes a mode sent while its camera is closed, but shows no camera.
 const button=cameraBtn('close',icon('cross',15)+t('カメラを閉じる','Close camera'),'',
   locked||!state.cameraOpen||!(state.camera?.Mode||state.camera?.Close),'data-key="Close"')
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

function paintCamera(){
 paintTake()
 paintPreview()
 paintViewpoint()
 const locked=cameraOffline()||shooting()
 document.querySelectorAll<HTMLButtonElement>('.lens-row .reset').forEach(b=>{
   const c=state.camera?.[b.dataset.key!]
   b.disabled=locked||atTarget(c?.value,c?.default)
 })
 const timer=$('.photo-controls output')
 if(timer){
   timer.textContent=photoTime(state.timeline.photo_seconds??photoDelay)
   $<HTMLButtonElement>('.photo-controls .reset').disabled=input('photoDelay').disabled||!photoDelay
 }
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
     el.nextElementSibling!.textContent=lensValue(value)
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

// Close can leave the stream camera open. Set Mode to 0 instead, and
// keep the controls on VRChat's reported mode until the change is confirmed.
let modeRequest=0
async function setCameraMode(mode:number,startOutput=false){
 const camera=state.camera
 if(!camera||cameraOffline()||shooting())return
 const request=++modeRequest, generation=state.generation
 const current=()=>request===modeRequest&&generation===state.generation&&!cameraOffline()&&!shooting()&&isShown('camera')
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
 case 'mode':{
   const mode=Number(b.value)
   return setCameraMode(mode,mode===2&&!!controls.Streaming&&streamOutput())
 }
 case 'spout':
   modeRequest++
   return setStreamOutput(!streamOutput())
 case 'startStream':return setCameraMode(2,true)
 case 'toggle':return toggleCameraValue(b.dataset.lens!)
 case 'resetDelay':{
   const slider=input('photoDelay')
   slider.value='0'
   return slider.dispatchEvent(new Event('input',{bubbles:true}))
 }
 case 'resetSensitivity':return setSensitivity(b.dataset.key as Handle,100)
 case 'reset':{
   const key=b.dataset.key!,c=controls[key]
   if(c?.default==null)return
   return optimistic('camera',key,c.default,'camera',{name:c.tool,args:{value:c.default}})
 }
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
