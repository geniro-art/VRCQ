// The draft lives across page switches, separate from VRChat's last reported
// state. Only an explicit preview-to-live transition can start a sender.
namespace PoseEditor {
 type Key={at_ms:number;frame:PoseFrame}
 type Draft={frame:PoseFrame;keys:Key[];time:number;duration:number}
 const camera=new Pose3D.Camera()
 const undo:Draft[]=[],redo:Draft[]=[]
 let view:PoseView|undefined,parts:NonNullable<PoseView['parts']>=[],rest:PoseFrame
 let selected='rightHand',mirror=false,pin=true,handles=true
 let scene:Pose3D.Scene|undefined,model:Pose3D.Model|undefined
 let lastRoot:HTMLElement|undefined,loading=false,edition=0
 let revision=-1,scale=1
 let keys:Key[]=[],duration=3000,time=0,playing=0
 let output:PoseMode='avatar',count=3,height=1.7
 let previewQueue:object|undefined,solving:Promise<void>|undefined,sending=false,outgoing:object|undefined

 const armPart=(part:string)=>part.replace(/^(left|right)/,'')
 const sideOf=(part:string)=>part.startsWith('left')?'left':part.startsWith('right')?'right':''
 const paired=(part:string)=>part.replace(/^(left|right)/,s=>s==='left'?'right':'left')
 const iconButton=(action:string,name:SymbolName,label:string,extra='')=>
   btn('pose:'+action,icon(name,16),'ghost pose-icon',`aria-label="${esc(label)}" title="${esc(label)}" ${extra}`)
 const byAction=(name:string)=>$<HTMLButtonElement>(`[data-action="pose:${name}"]`)
 const clamp=(n:number,min:number,max:number)=>Math.min(max,Math.max(min,n))
 const reachable=(p:string)=>['Hand','Foot','Elbow','Knee','hips'].includes(armPart(p))
 const isHand=()=>armPart(selected)==='Hand'
 const partNames=():Record<string,string>=>({
   hips:t('腰','Hips'),spine:t('背中','Spine'),chest:t('胸','Chest'),neck:t('首','Neck'),head:t('頭','Head'),
   Shoulder:t('肩','Shoulder'),Arm:t('上腕','Upper arm'),Elbow:t('肘','Elbow'),Hand:t('手','Hand'),
   Leg:t('太もも','Thigh'),Knee:t('膝','Knee'),Foot:t('足','Foot')
 })
 function nameOf(part:string){
   const name=partNames()[armPart(part)]
   return !sideOf(part)?name:part.startsWith('right')?t('右{0}','Right {0}',name):t('左{0}','Left {0}',name)
 }
 function labels(part:string){
   const bend=t('曲げ','Bend'),twist=t('ひねり','Twist'),pitch=t('前後','Pitch'),lean=t('傾き','Tilt')
   const lift=t('上下','Lift'),swing=t('前後','Swing'),turn=t('向き','Turn')
   switch(armPart(part)){
     case 'Offset':return ['X','Y','Z']
     case 'Arm':case 'Shoulder':return [lift,swing,twist]
     case 'Hand':return [bend,t('左右','Side bend')]
     case 'Fingers':return [t('親指','Thumb'),t('人差し指','Index'),t('中指','Middle')]
     case 'Grip':return [t('薬指','Ring'),t('小指','Little'),t('開き','Spread')]
     case 'Leg':return [swing,t('開き','Spread'),twist]
     case 'Elbow':case 'Knee':return [bend,twist]
     default:return [pitch,turn,lean]
   }
 }

 export function html(){
   const presets=[['rest',t('自然に立つ','Relaxed')],['wave',t('手を振る','Wave')],['reach',t('指さし','Point')],['sit',t('座る','Seated')],['t',t('Tポーズ','T-pose')]]
   const tools=iconButton('undo','undo',t('元に戻す','Undo')+' · Ctrl Z')+iconButton('redo','redo',t('やり直す','Redo')+' · Ctrl Y')
     +iconButton('flip','mirror',t('左右反転','Flip pose'))+iconButton('reset','reset',t('全身をリセット','Reset body'))
   return `<div id="poseEditor">
     <div class="pose-tools">
       <select id="posePreset" aria-label="${t('ポーズ','Pose')}"><option value="" disabled selected>${t('基本ポーズ','Presets')}</option>${presets.map(([v,n])=>choice(v,n,'')).join('')}</select>
       ${tools}<i></i>
       <input id="poseFile" type="file" accept=".json" hidden>
       ${iconButton('open','folderOpen',t('ポーズを開く','Open pose'))}
       ${iconButton('save','save',t('ポーズを保存','Save pose'))}
       <div class="grow"></div>
       ${btn('pose:output',icon('plug')+t('VRChat に送る','Send to VRChat'),'primary')}
       ${btn('pose:stop',icon('pause')+t('送信を停止','Stop sending'),'danger','hidden')}
     </div>
     <div class="pose-work">
       <div id="poseStage" class="panel">
         <canvas class="pose-ground"></canvas><canvas class="pose-surface"></canvas>
         <div class="pose-joints"></div>
         <div class="pose-view">
           <div class="pose-badge"><i></i><span id="poseStatus"></span></div>
           <div id="poseAvatar"></div>
           <div class="grow"></div>
           ${iconButton('handles','pose',t('関節を表示','Show joints'),`aria-pressed="${handles}"`)}
           ${iconButton('focus','clear',t('選択部位を拡大','Focus selection'))}
           ${iconButton('fit','fit',t('全身を表示','Fit body'))}
         </div>
         <div class="pose-views">
           ${btn('pose:view:front',t('正面','Front'),'ghost')}
           ${btn('pose:view:side',t('側面','Side'),'ghost')}
           ${btn('pose:view:top',t('上面','Top'),'ghost')}
         </div>
         <span id="poseZoom"></span>
       </div>
       <section class="pose-inspector panel">
         <div class="line"><select id="poseJoint" class="grow" aria-label="${t('部位','Joint')}"></select>${iconButton('resetPart','reset',t('部位をリセット','Reset joint'))}</div>
         <div class="pose-checks">
           <label><input type="checkbox" id="poseMirror" ${mirror?'checked':''}>${t('左右連動','Mirror edits')}</label>
           <label><input type="checkbox" id="posePin" ${pin?'checked':''}>${t('足を固定','Pin feet')}</label>
         </div>
         <div id="poseFields"></div>
       </section>
     </div>
     <div id="poseTrack" class="panel">
       ${iconButton('play','play',t('再生','Play'))}
       ${iconButton('key','keyframe',t('キーを追加・更新','Set keyframe'))}
       ${iconButton('remove','trash',t('キーを削除','Delete keyframe'))}
       <div class="pose-rail">
         <input id="poseTime" aria-label="${t('再生位置','Playback position')}" type="range" min="0" max="${duration}" step="10" value="${time}">
         <div id="poseKeys"></div>
       </div>
       <output id="poseClock"></output><span>/</span>
       <input id="poseDuration" type="number" min=".1" max="60" step=".1" value="${duration/1000}" aria-label="${t('長さ（秒）','Length (s)')}"><span>s</span>
     </div>
     <div class="pose-foot">
       <small id="poseHint">${t('関節をドラッグで調整。余白で回転、右ドラッグで移動、ホイールで拡大。','Drag joints to pose. Drag empty space to orbit, right-drag to pan and scroll to zoom.')}</small>
       ${btn('pose:help',t('使い方','How to use'),'ghost')}
     </div>
   </div>`
 }

 function sliders(id:string,xyz=false){
   const spec=parts.find(p=>p.id===id)!
   const names=xyz?['X','Y','Z']:labels(id)
   const unit=xyz||id==='offset'?'cm':['Fingers','Grip'].includes(armPart(id))?'%':'°'
   return names.map((name,i)=>{
     const min=xyz?-250:spec.min[i],max=xyz?350:spec.max[i]
     if(min===max)return ''
     const attrs=`data-part="${id}" data-axis-index="${i}" min="${min}" max="${max}" step="${unit==='cm'?.1:1}" ${xyz?'data-xyz':''}`
     return `<div class="pose-slider"><span>${name}</span><input type="range" ${attrs} aria-label="${name}"><input type="number" ${attrs} aria-label="${name} (${unit})"><small>${unit}</small></div>`
   }).join('')
 }
 function inspect(){
   const fields=$('#poseFields')
   const side=sideOf(selected)
   const alternate=isHand()?`<h3>${t('指','Fingers')}</h3>
     <div class="choices pose-fingers">${btn('pose:hand:open',t('パー','Open hand'))}${btn('pose:hand:fist',t('グー','Fist'))}${btn('pose:hand:peace',t('ピース','Peace'))}</div>
     ${sliders(side+'Fingers')}${sliders(side+'Grip')}`:''
   fields.innerHTML=`${reachable(selected)?`<h3>${t('位置','Position')}</h3>${sliders(selected,true)}`:''}
     <h3>${t('回転','Rotation')}</h3>${sliders(selected)}${alternate}`
   select('poseJoint').value=selected
   input('poseMirror').disabled=!side
   $('.pose-inspector').scrollTop=0
   updateFields()
 }
 function updateFields(){
   if(!view||!lastRoot)return
   const {frame,bones}=view
   lastRoot.querySelectorAll<HTMLInputElement>('#poseFields input').forEach(field=>{
     if(field===document.activeElement&&field.type==='number')return
     const i=+field.dataset.axisIndex!,id=field.dataset.part!
     const val=field.hasAttribute('data-xyz')?bones[id].p[i]*100*scale:frame[id][i]
     if(field.hasAttribute('data-xyz')){
       field.min=String(-250*scale)
       field.max=String(350*scale)
     }
     field.value=String(+val.toFixed(1))
     if(field.type==='range')paintRange(field)
   })
 }
 function draw(){
   if(!scene||!model||!view)return
   scene.draw(model,view)
   $('.pose-joints').hidden=!handles
   document.querySelectorAll<HTMLElement>('[data-joint]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.joint===selected)))
   $('#poseZoom').textContent=Math.round(camera.zoom*100)+'%'
 }
 function selectJoint(part:string){
   selected=part
   inspect()
   draw()
 }
 function fit(part?:string){
   if(!view||!model)return
   const h=model.bind.head[1]+.175
   camera.center=part?view.bones[part].p:[0,h/2,0]
   camera.zoom=(part?2.8:1)*1.7/h
   camera.tilt=.105
   camera.yaw=.23
   if(!part)camera.fit(model,view)
   draw()
 }
 function mount(root:HTMLElement){
   if(!view||!model||!rest)return
   lastRoot=root
   const stage=$('#poseStage')
   scene=new Pose3D.Scene(stage,camera,draw)
   const names=Object.keys(view.bones)
   select('poseJoint').innerHTML=names.map(name=>choice(name,nameOf(name),selected)).join('')
   const handles=names.filter(name=>!['Shoulder','neck','spine','Leg'].includes(armPart(name)))
   $('.pose-joints').innerHTML=handles.map(name=>`<button type="button" data-joint="${name}" title="${nameOf(name)}" aria-label="${nameOf(name)}"></button>`).join('')
   select('poseJoint').onchange=()=>selectJoint(select('poseJoint').value)
   select('posePreset').onchange=()=>{
     const preset=select('posePreset')
     beginEdit()
     solve({preset:preset.value})
     preset.value=''
   }
   input('posePin').onchange=()=>{pin=input('posePin').checked}
   input('poseMirror').onchange=()=>{mirror=input('poseMirror').checked}
   pointer(stage)
   fieldEvents($('#poseFields'))
   timeline()
   files()
   inspect()
   draw()
   paintTrack()
   paintOutput()
 }

 export function closeScene(){
   if(!scene)return
   pause()
   scene.dispose()
   scene=undefined
   lastRoot=undefined
 }
 export function paint(){
   const root=$('#poseEditor')
   if(!root)return
   if(root===lastRoot){paintOutput();return}
   if(view){mount(root);return}
   if(!loading)refreshRig()
 }

 // Replace the rig only on an actual change of the measured pivots. The
 // draft, timeline and history are joint values and survive a wardrobe change.
 async function refreshRig(){
   loading=true
   pause()
   edition++
   previewQueue=undefined
   try{
     const result=await preview({info:true,frame:view?.frame})
     if(!view)rest=result.frame
     revision=result.rigRevision!
     parts=result.parts!
     model=Pose3D.mannequin(result.rig!)
     view=result
     const root=$('#poseEditor')
     if(root){
       if(root!==lastRoot){
         mount(root)
         if(state.pose.calibrated)fit()
       }
       else {fit();updateFields()}
     }
   }catch(error){fail(error)}finally{loading=false}
 }
 const preview=(data:object)=>rpc('posePreview',data) as Promise<PoseView>
 function snapshotPose():Draft{return {frame:view!.frame,keys,time,duration}}
 function beginEdit(){
   pause()
   undo.push(snapshotPose())
   if(undo.length>80)undo.shift()
   redo.length=0
   paintTrack()
 }
 function restore(draft:Draft){
   keys=draft.keys
   duration=draft.duration
   time=draft.time
   solve({frame:draft.frame})
   paintTrack()
 }

 // Keep only the newest pending drag sample. Finish the last one even if
 // the user releases the mouse before the worker replies.
 function solve(data:object){
   previewQueue=data
   if(!solving)solving=drain()
 }
 async function drain(){
   const stage=lastRoot?.querySelector('#poseStage')
   stage?.setAttribute('aria-busy','true')
   try{
     while(previewQueue){
       const request=previewQueue,epoch=edition,live=state.pose
       previewQueue=undefined
       const next=await preview(request)
       if(epoch!==edition)continue
       view=next
       if(model&&'preset' in request)camera.fit(model,view)
       draw()
       updateFields()
       if(live?.session&&!live.remote&&live.mode!=='emote'&&state.pose?.session===live.session){
         outgoing={session:live.session,frame:view.frame}
         if(!sending)transmit()
       }
     }
   }catch(e){fail(e)}finally{
     solving=undefined
     stage?.removeAttribute('aria-busy')
   }
 }
 async function transmit(){
   sending=true
   try{
     while(outgoing){
       const request=outgoing
       outgoing=undefined
       await rpc('poseUpdate',request)
     }
   }catch(e){outgoing=undefined;fail(e);poll()}finally{sending=false}
 }

 function edit(base:PoseView,id:string,changes:PoseFrame){
   if(mirror&&sideOf(id)){
     for(const [key,value] of Object.entries(changes))changes[paired(key)]=value
   }
   solve({frame:base.frame,edit:changes,pin})
 }
 function move(base:PoseView,part:string,delta:XYZ){
   solve({frame:base.frame,part,target:Pose3D.add(base.bones[part].p,delta),mirror,pin})
 }
 function pointer(stage:HTMLElement){
   type Drag={id:number;x:number;y:number;depth:number;part?:string;base:PoseView;center:XYZ;yaw:number;tilt:number;pan:boolean;moved:boolean}
   let drag:Drag|undefined
   stage.oncontextmenu=e=>e.preventDefault()
   stage.onpointerdown=e=>{
     const target=e.target as HTMLElement
     if(!e.isPrimary||drag||target.closest('.pose-view,.pose-views'))return
     const part=e.button===0?target.dataset.joint:undefined
     if(part)selectJoint(part)
     drag={id:e.pointerId,x:e.clientX,y:e.clientY,depth:0,base:view!,part,center:camera.center,
       yaw:camera.yaw,tilt:camera.tilt,pan:e.button!==0,moved:false}
     stage.setPointerCapture(e.pointerId)
     stage.classList.add('dragging')
     e.preventDefault()
   }
   function change(x:number,y:number,depth:boolean){
     if(!drag)return
     const {part,base,pan}=drag
     const dx=x-drag.x,dy=y-drag.y
     if(!drag.moved){
       if(Math.hypot(dx,dy,drag.depth)<2)return
       drag.moved=true
       if(part)beginEdit()
     }
     if(!part){
       if(pan)camera.center=Pose3D.sub(drag.center,camera.delta(dx,dy))
       else{
         camera.yaw=drag.yaw+dx*.009
         camera.tilt=clamp(drag.tilt+dy*.009,-1.54,1.54)
       }
       draw()
     }else if(reachable(part)){
       move(base,part,camera.delta(dx,depth?0:dy,drag.depth-(depth?dy:0)))
     }else{
       const limits=parts.find(p=>p.id===part)!
       const sign=part.startsWith('left')?-1:1
       const angles=base.frame[part].map((v,i)=>clamp(v+[-dy,-sign*dx,0][i]*.45,limits.min[i],limits.max[i])) as XYZ
       edit(base,part,{[part]:angles})
     }
   }
   stage.onpointermove=e=>{if(drag?.id===e.pointerId)change(e.clientX,e.clientY,e.shiftKey)}
   stage.onlostpointercapture=e=>{
     if(drag?.id===e.pointerId){drag=undefined;stage.classList.remove('dragging')}
   }
   stage.onwheel=e=>{
     e.preventDefault()
     const step=clamp(e.deltaY*(e.deltaMode===0?1:16),-240,240)
     if(drag?.part&&reachable(drag.part)){
       drag.depth-=step*.18
       change(e.clientX,e.clientY,e.shiftKey)
     }else if(!drag){
       const r=stage.getBoundingClientRect(),x=e.clientX-r.left-r.width/2,y=e.clientY-r.top-r.height/2
       const before=camera.delta(x,y)
       camera.zoom=clamp(camera.zoom*Math.exp(-step*.0018),.22,20)
       camera.center=Pose3D.add(camera.center,Pose3D.sub(before,camera.delta(x,y)))
       draw()
     }
   }
   stage.onkeydown=e=>{
     const part=(e.target as HTMLElement).dataset.joint
     if(!part)return
     if(e.key==='Enter'||e.key===' '){e.preventDefault();selectJoint(part);return}
     if(!reachable(part)||!e.key.startsWith('Arrow'))return
     e.preventDefault()
     selectJoint(part)
     beginEdit()
     const dx=+(e.key==='ArrowRight')-+(e.key==='ArrowLeft')
     const dy=+(e.key==='ArrowDown')-+(e.key==='ArrowUp')
     move(view!,part,camera.delta(dx*3,e.shiftKey?0:dy*3,e.shiftKey?-dy*3:0))
   }
 }

 function fieldEvents(fields:HTMLElement){
   let base:PoseView|undefined
   fields.oninput=e=>{
     const field=e.target as HTMLInputElement
     if(!Number.isFinite(field.valueAsNumber))return
     if(!base){base=view!;beginEdit()}
     const part=field.dataset.part!,axis=Number(field.dataset.axisIndex)
     const value=clamp(field.valueAsNumber,+field.min,+field.max)
     if(field.hasAttribute('data-xyz')){
       const target:XYZ=[...base.bones[part].p]
       target[axis]=value/(100*scale)
       solve({frame:base.frame,part,target,mirror,pin})
     }else{
       const angles:XYZ=[...base.frame[part]]
       angles[axis]=value
       edit(base,part,{[part]:angles})
     }
   }
   fields.onchange=()=>{base=undefined}
   fields.addEventListener('focusout',()=>{base=undefined;queueMicrotask(updateFields)})
 }

 // Keyframes are immutable snapshots, including the individual fingers.
 function paintTrack(){
   if(!lastRoot)return
   byAction('undo').disabled=!undo.length
   byAction('redo').disabled=!redo.length
   byAction('remove').disabled=!keys.some(k=>k.at_ms===time)
   byAction('key').disabled=keys.length>=60&&byAction('remove').disabled
   byAction('play').disabled=keys.length<2
   input('poseTime').max=String(duration)
   input('poseDuration').min=String(Math.max(.1,(keys.at(-1)?.at_ms??0)/1000))
   if(document.activeElement!==input('poseDuration'))input('poseDuration').value=String(duration/1000)
   $('#poseKeys').innerHTML=keys.map(k=>btn('pose:seek:'+k.at_ms,'','',
     `style="left:${k.at_ms*100/duration}%" aria-label="${k.at_ms/1000} s" aria-pressed="${k.at_ms===time}"`)).join('')
   paintTime()
 }
 function paintTime(){
   if(!lastRoot)return
   const bar=input('poseTime')
   bar.value=String(time)
   paintRange(bar)
   $('#poseClock').textContent=(time/1000).toFixed(2)
 }
 function seek(ms:number){
   time=clamp(ms,0,duration)
   paintTime()
   if(!keys.length)return
   const after=keys.find(k=>k.at_ms>=time)
   const before=[...keys].reverse().find(k=>k.at_ms<=time)
   if(!after||!before||after===before)solve({frame:(after??before)!.frame})
   else solve({frame:before.frame,next:after.frame,blend:(time-before.at_ms)/(after.at_ms-before.at_ms)})
 }
 function pause(){
   if(!playing)return
   cancelAnimationFrame(playing)
   playing=0
   if(lastRoot){
     byAction('play').innerHTML=icon('play',16)
     byAction('play').ariaLabel=byAction('play').title=t('再生','Play')
     paintTrack()
   }
 }
 function play(){
   if(playing)return pause()
   if(keys.length<2)return
   const from=performance.now()-(time>=duration?0:time)
   byAction('play').innerHTML=icon('pause',16)
   byAction('play').ariaLabel=byAction('play').title=t('一時停止','Pause')
   const tick=(now:number)=>{
     seek(Math.round((now-from)/10)*10)
     if(time>=duration)pause()
     else playing=requestAnimationFrame(tick)
   }
   playing=requestAnimationFrame(tick)
 }
 function timeline(){
   input('poseTime').oninput=()=>{pause();seek(+input('poseTime').value);paintTrack()}
   input('poseDuration').onchange=()=>{
     const inputLength=input('poseDuration')
     const length=Math.max(Math.ceil(+inputLength.min*1000),Math.round(clamp(+inputLength.value,.1,60)*100)*10)
     if(length!==duration){
       beginEdit()
       duration=length
       time=Math.min(time,duration)
     }
     inputLength.value=String(duration/1000)
     paintTrack()
   }
 }


 function modeName(mode:PoseMode){
   switch(mode){
     case 'avatar':return t('全身・指（ローカル）','Body and fingers (local)')
     case 'trackers':return t('OSCトラッカー','OSC trackers')
     case 'emote':return t('既存のエモート','Existing emote')
   }
 }
 export function paintLive(){
   const bar=$('#poseLive')
   const live=state.pose
   bar.hidden=!live?.mode||tab==='pose'
   if(bar.hidden){bar.replaceChildren();return}
   const label=(live.remote?'MCP · ':'')+modeName(live.mode!)
   if(bar.firstElementChild?.textContent!==label){
     bar.innerHTML=btn('go:pose',icon('pose')+label,'ghost')+btn('pose:stop',icon('pause')+t('送信を停止','Stop sending'),'danger')
   }
 }
 function paintOutput(){
   const live=state.pose
   const status=$('#poseStatus')
   const info=$('#poseAvatar'),eye=live.eyeHeight
   const name=live.name||(live.id?'…'+live.id.slice(-8):'')
   info.textContent=[name,live.calibrated?t('体格補正中','Avatar calibrated'):'',eye?Math.round(eye*100)+' cm':''].filter(Boolean).join(' · ')
   info.title=[live.id,eye?t('目の高さ','Eye height')+' '+Math.round(eye*100)+' cm':''].filter(Boolean).join(' · ')
   info.hidden=!info.textContent
   if(!loading&&revision!==live.rigRevision)refreshRig()
   if(scale!==live.scale){
     scale=live.scale
     updateFields()
   }
   status.textContent=live.mode?(live.remote?'MCP · ':'')+modeName(live.mode):t('プレビュー','Preview')
   status.parentElement!.classList.toggle('sending',!!live.mode)
   byAction('output').hidden=!!live.mode
   byAction('stop').hidden=!live.mode
   byAction('open').disabled=!!live.mode
 }
 const trackerNote=()=>t('VRでTポーズを選んで送信を開始し、VRChatでFBTを調整します。腰・両足、次に胸、両膝、両肘の順で追加します。頭・手首・指は送信されません。','In VR, select T-pose, start sending and calibrate FBT in VRChat. Start with hips and feet, then add chest, knees and elbows. Head, wrists and fingers are excluded.')
 const receiverNote=()=>t('VRCQ for Unity の Geniro → VRCQ → Runtime Pose でローカル制御をオンにして、Windows 向けに再ビルドします。ポーズは自分の画面にだけ反映されます。','In VRCQ for Unity, enable Local in Geniro → VRCQ → Runtime Pose and rebuild for Windows. Poses are local to you.')
 function sendDialog(){
   const generation=state.generation,available=state.pose
   if(!available[output])output=available.avatar?'avatar':available.trackers?'trackers':available.emote?'emote':'avatar'
   const modes:PoseMode[]=['avatar','trackers','emote']
   const numbers=(choices:number[],value:number)=>choices.map(n=>choice(n,String(n),value)).join('')
   const message=!linked()?t('VRChatとOSCを接続してください。','Connect to VRChat via OSC.')
     :state.paused?t('OSCを再開してください。','Resume OSC first.')
     :state.timeline.busy?t('タイムラインを停止してください。','Stop the timeline first.'):''
   function changeMode(){
     output=select('poseMode').value as PoseMode
     for(const mode of modes)$('#pose-'+mode).hidden=mode!==output
     const unavailable=output==='avatar'?t('対応アバターが見つかりません。','No compatible avatar detected.')
       :output==='trackers'?t('VRモードが必要です。','VR mode required.'):t('書き込み可能なVRCEmoteがありません。','No writable VRCEmote.')
     const reason=message||(!available[output]?unavailable:'')
     showIssue(reason)
     $<HTMLButtonElement>('#poseStart').disabled=!!reason
   }
   openDialog(`<h2>${t('VRChat に送る','Send to VRChat')}</h2>
     <select id="poseMode">${modes.map(v=>choice(v,modeName(v),output)).join('')}</select>
     <div id="pose-trackers">
       <p>${trackerNote()}</p>
       <div class="row"><label>${t('トラッカー数','Tracker count')} <select id="poseCount">${numbers([3,4,6,8],count)}</select></label>
         <label>${t('身長','Height')}<span><input id="poseHeight" type="number" value="${Math.round(height*100)}" min="50" max="300" step="1"> cm</span></label></div>
     </div>
     <div id="pose-avatar"><p>${receiverNote()}</p></div>
     <div id="pose-emote">
       <p>${t('VRCEmoteに番号を送ります。編集中の姿勢は使いません。','Send a VRCEmote number. The draft pose is ignored.')}</p>
       <label>VRCEmote <select id="poseEmote">${numbers([1,2,3,4,5,6,7,8],1)}</select></label>
     </div>
     ${issueLine}
     <div class="row end">${btn('cancel',t('キャンセル','Cancel'),'ghost')}<button class="primary" id="poseStart">${t('送信開始','Start sending')}</button></div>`,{
     setup:()=>{
       select('poseMode').onchange=changeMode
       changeMode()
     },
     submit:()=>commitDialog(async()=>{
       if(output==='trackers'){
         count=+select('poseCount').value
         height=+input('poseHeight').value/100
       }
       const live=await rpc('poseStart',{generation,frame:view!.frame,mode:output,count,height,emote:+select('poseEmote').value}) as PoseOutput
       state.pose=live
       paintOutput()
     })
   })
 }
 function help(){
   openDialog(`<h2>${t('ポーズ','Pose')}</h2>
     <p>${t('手足をドラッグすると肘・膝が追従します。ドラッグ中のホイールかShiftで奥行きを調整できます。','Drag a hand or foot to bend the limb. Scroll or hold Shift while dragging to change depth.')}</p>
     <p>${t('◇で現在位置にキーを置き、時間を進めて別の姿勢を記録すると再生できます。','Use ◇ to set a keyframe. Move forward in time and set another pose to enable playback.')}</p>
     <h3>${modeName('trackers')}</h3><p>${trackerNote()}</p>
     <h3>${modeName('avatar')}</h3><p>${receiverNote()}</p>
     <div class="between">${btn('cancel',t('閉じる','Close'),'primary')}</div>`)
 }

 function files(){
   const field=input('poseFile')
   field.onchange=async()=>{
     const file=field.files?.[0]
     field.value=''
     if(!file||state.pose.mode)return
     try{
       if(file.size>262144)throw new Error(t('ポーズファイルが大きすぎます。','Pose file is too large.'))
       const clip=await rpc('poseImport',{clip:JSON.parse(await file.text())}) as {frame:PoseFrame;keys:Key[];duration_ms:number}
       if(!lastRoot||state.pose.mode)return
       beginEdit()
       restore({...clip,duration:clip.duration_ms,time:0})
     }catch(error){fail(error)}
   }
 }
 export async function action(name:string,value:string){
   if(name==='stop'){
     outgoing=undefined
     return send('poseStop')
   }
   if(!view)return
   // Snapshot the end of the gesture, including the last in-flight IK
   // sample. Stop and camera controls always respond immediately.
   if(solving&&['undo','redo','key','remove','save','flip','reset','resetPart','hand','output'].includes(name)){
     pause()
     await solving
     if(!lastRoot)return
   }
   switch(name){
     case 'undo':case 'redo':{
       const [from,to]=name==='undo'?[undo,redo]:[redo,undo]
       if(!from.length)return
       pause()
       to.push(snapshotPose())
       return restore(from.pop()!)
     }
     case 'flip':beginEdit();return solve({frame:view.frame,mirror:true})
     case 'reset':beginEdit();return solve({preset:'rest'})
     case 'resetPart':{
       beginEdit()
       const ids=[selected]
       if(isHand())ids.push(sideOf(selected)+'Fingers',sideOf(selected)+'Grip')
       if(selected==='hips')ids.push('offset')
       return edit(view,selected,Object.fromEntries(ids.map(k=>[k,rest[k]])))
     }
     case 'hand':{
       beginEdit()
       const side=sideOf(selected)
       const open=value==='open',peace=value==='peace'
       return edit(view,selected,{
         [side+'Fingers']:open?[0,0,0]:peace?[85,0,0]:[100,100,100],
         [side+'Grip']:open?[0,0,42]:[100,100,peace?100:0]
       })
     }
     case 'fit':return fit()
     case 'focus':return fit(selected)
     case 'view':
       camera.yaw=value==='side'?Math.PI/2:0
       camera.tilt=value==='top'?Math.PI/2:0
       return draw()
     case 'handles':
       handles=!handles
       byAction('handles').setAttribute('aria-pressed',String(handles))
       return draw()
     case 'play':return play()
     case 'seek':pause();seek(+value);return paintTrack()
     case 'key':case 'remove':
       beginEdit()
       keys=keys.filter(k=>k.at_ms!==time)
       if(name==='key')keys.push({at_ms:time,frame:view.frame})
       keys.sort((a,b)=>a.at_ms-b.at_ms)
       return paintTrack()
     case 'open':return input('poseFile').click()
     case 'save':
       return toast(String(await rpc('poseExport',{clip:{version:1,frame:view.frame,keys,duration_ms:duration}})))
     case 'output':return sendDialog()
     case 'help':return help()
   }
 }
 document.addEventListener('keydown',e=>{
   if(!lastRoot||dialog().open||e.isComposing||e.target instanceof HTMLInputElement)return
   if(!e.ctrlKey&&!e.metaKey)return
   const key=e.key.toLowerCase()
   if(!['z','y','s'].includes(key))return
   e.preventDefault()
   byAction(key==='s'?'save':key==='z'&&!e.shiftKey?'undo':'redo').click()
 })
}
