// The draft lives across page switches, separate from VRChat's last reported
// state. Only an explicit preview-to-live transition can start a sender.
namespace PoseEditor {
 type Key=PoseClips.Key
 type Clip={frame:PoseFrame;keys:Key[];duration_ms:number}
 type Draft={frame:PoseFrame;keys:Key[];time:number;duration:number}
 const camera=new Pose3D.Camera()
 const undo:Draft[]=[],redo:Draft[]=[]
 let view:PoseView|undefined,parts:NonNullable<PoseView['parts']>=[],rest:PoseFrame
 let selected='rightHand',mirror=false,pin=true,shownKey=''
 let scene:Pose3D.Scene|undefined,model:Pose3D.Model|undefined
 let rig:PoseFrame|undefined,look:Pose3D.Look|undefined,shown=''
 let lastRoot:HTMLElement|undefined,loading=false,edition=0
 let revision=-1,scale=1
 let keys:Key[]=[],duration=3000,time=0,playing=0
 let cycle=0
 // The list entry being played, and the session it runs in once sent.
 let current='',sentTo=0,sentAt=0,saved:string[]=[]
 let count=3,height=1.7,trackersReady=false,asked=false,told=false,sync=false,syncAt=0,paintedKeys='',clipTitle='',clipFormat='vrma',creating=false
 // The part under the pointer, in the 3D view or in the list of joints.
 let lit='',pointed:{x:number;y:number}|undefined
 // Moves the body in every pose, in shares of the hip height: right, up and forward.
 // Only VRChat shows it. The figure here stays in the middle.
 let shift:XYZ=[0,0,0],shiftSending=false,shiftSent=0
 let previewQueue:object|undefined,solving:Promise<void>|undefined,sending=false,outgoing:object|undefined

 const armPart=(part:string)=>part.replace(/^(left|right)/,'')
 const sideOf=(part:string)=>part.startsWith('left')?'left':part.startsWith('right')?'right':''
 const paired=(part:string)=>part.replace(/^(left|right)/,s=>s==='left'?'right':'left')
 const iconButton=(action:string,name:SymbolName,label:string,extra='')=>
   btn('pose:'+action,icon(name,16),'ghost pose-icon',`aria-label="${esc(label)}" title="${esc(label)}" ${extra}`)
 const byAction=(name:string)=>$<HTMLButtonElement>(`[data-action="pose:${name}"]`)
 const clamp=(n:number,min:number,max:number)=>Math.min(max,Math.max(min,n))
 const reachable=(p:string)=>['Hand','Foot','Elbow','Knee','hips'].includes(armPart(p))
 const partNames=():Record<string,string>=>({
   hips:t('腰','Hips'),spine:t('背中','Spine'),chest:t('胸','Chest'),neck:t('首','Neck'),head:t('頭','Head'),
   Shoulder:t('肩','Shoulder'),Arm:t('上腕','Upper arm'),Elbow:t('肘','Elbow'),Hand:t('手','Hand'),
   Leg:t('太もも','Thigh'),Knee:t('膝','Knee'),Foot:t('足','Foot')
 })
 // The eyes are in the joint list too, but move with the head.
 const isEye=(part:string)=>['eyes','leftEye','rightEye'].includes(part)
 const jointOf=(part:string)=>isEye(part)?'head':part
 function nameOf(part:string){
   const special:Record<string,string>={eyes:t('両目','Both eyes'),leftEye:t('左目','Left eye'),rightEye:t('右目','Right eye')}
   if(special[part])return special[part]
   const name=partNames()[armPart(part)]
   return !sideOf(part)?name:part.startsWith('right')?t('右{0}','Right {0}',name):t('左{0}','Left {0}',name)
 }
 // From head to toe. A part with two sides has a column for the left, both and the right.
 const JOINT_ROWS=['head','Eye','neck','chest','spine','hips','','Shoulder','Arm','Elbow','Hand','','Leg','Knee','Foot']
 function jointMenu(){
   const pick=(id:string,part:string,text:string,label=text,sides?:number[])=>
     btn('pose:pick:'+id,partIcon(part,sides)+`<span>${text}</span>`,'ghost',`role="menuitemradio" aria-checked="false" aria-label="${label}" title="${label}" data-pick="${id}"`)
   const rows=JOINT_ROWS.map(part=>{
     if(!part)return '<hr>'
     const eye=part==='Eye',name=eye?t('目','Eye'):partNames()[part]
     if(!eye&&/^[a-z]/.test(part))return `<div>${pick(part,part,name)}</div>`
     const [left,both,right]=eye?['leftEye','eyes','rightEye']:['left'+part,'both'+part,'right'+part]
     return `<div>${pick(left,part,name,nameOf(left),[0])}${pick(both,part,name,eye?nameOf(both):t('左右の{0}','{0} (both)',name))}${pick(right,part,name,nameOf(right),[1])}</div>`
   }).join('')
   return `<div id="poseJointMenu" class="pose-menu" popover role="menu"><p aria-hidden="true"><span>${t('左','Left')}</span><span title="${t('片方の手足を動かすと、反対側も同じように動きます。','Moving one arm or leg moves the other side the same way.')}">${t('両方','Both')}</span><span>${t('右','Right')}</span></p>${rows}</div>`
 }
 const isBoth=()=>mirror&&!isEye(selected)&&!!sideOf(selected)
 function paintPicked(){
   const button=$<HTMLButtonElement>('#poseJoint'),picked=isBoth()?'both'+armPart(selected):selected
   button.value=picked
   const entry=document.querySelector(`[data-pick="${picked}"]`)!
   button.querySelector('span')!.innerHTML=entry.querySelector('svg')!.outerHTML+entry.getAttribute('aria-label')
   document.querySelectorAll<HTMLElement>('[data-pick]').forEach(b=>b.setAttribute('aria-checked',String(b.dataset.pick===picked)))
 }
 function pickJoint(id:string){
   $('#poseJointMenu').hidePopover()
   const both=id.startsWith('both')
   if(both||sideOf(id)&&!isEye(id))mirror=both
   selectJoint(both?(sideOf(selected)&&!isEye(selected)?sideOf(selected):'right')+id.slice(4):id)
 }
 // The arrow keys move through the rows and columns.
 function jointKeys(e:KeyboardEvent){
   const step=({ArrowUp:[-1,0],ArrowDown:[1,0],ArrowLeft:[0,-1],ArrowRight:[0,1]} as Record<string,[number,number]>)[e.key]
   const at=(e.target as Element).closest('[data-pick]')
   if(!step||!at)return
   e.preventDefault()
   e.stopPropagation()
   const rows=[...$('#poseJointMenu').querySelectorAll('div')].map(row=>[...row.querySelectorAll('button')])
   const y=rows.findIndex(row=>row.includes(at as HTMLButtonElement)),row=rows[(y+step[0]+rows.length)%rows.length]
   const x=rows[y].length>1?rows[y].indexOf(at as HTMLButtonElement):1
   row[row.length>1?clamp(x+step[1],0,2):0].focus()
 }
 /** The values of a part in order, each with its icon. */
 function rowsOf(part:string):[RowIcon,string][]{
   const bend=t('曲げ','Bend'),twist=t('ひねり','Twist'),pitch=t('前後','Pitch'),lean=t('傾き','Tilt')
   const lift=t('上下','Lift'),swing=t('前後','Swing'),turn=t('向き','Turn')
   switch(armPart(part)){
     case 'Arm':case 'Shoulder':return [['lift',lift],['swing',swing],['twist',twist]]
     case 'Hand':return [['bend',bend],['side',t('左右','Side bend')]]
     case 'Fingers':return [['finger0',t('親指','Thumb')],['finger1',t('人差し指','Index')],['finger2',t('中指','Middle')]]
     case 'Grip':return [['finger3',t('薬指','Ring')],['finger4',t('小指','Little')],['spread',t('開き','Spread')]]
     case 'Toes':return [['bend',t('つま先','Toes')]]
     case 'Leg':return [['swing',swing],['spread',t('開き','Spread')],['twist',twist]]
     case 'Elbow':case 'Knee':return [['bend',bend],['twist',twist]]
     default:return [['bend',pitch],['twist',turn],['side',lean]]
   }
 }
 const sliderRow=(symbol:string,name:string,attrs:string,unit:string)=>
   `<div class="pose-slider"><span>${symbol}${name}</span><input type="range" ${attrs} aria-label="${name}"><input type="number" ${attrs} aria-label="${name} (${unit})"><small>${unit}</small></div>`
 const AXES=['x','y','z'] as const

 // What to press, then what it does.
 const gestures=()=>[
   [t('ドラッグ','Drag'),t('動かす・回転','Move or orbit')],
   ['Shift + '+t('ドラッグ','Drag'),t('前後','Depth')],
   [t('右ドラッグ','Right drag'),t('視点','Pan')],
   [t('ホイール','Scroll'),t('拡大・縮小','Zoom')],
   ['Ctrl + Z',t('元に戻す','Undo')],
   ['W + A + S + D',t('歩く','Walk')]
 ].map(([keys,result])=>`<div><dt>${keys.split(' + ').map(key=>`<kbd>${key}</kbd>`).join(keys.startsWith('W')?'':'+')}</dt><dd>${result}</dd></div>`).join('')

 // What the 3D view shows besides the figure. The choice is saved.
 const overlays=():[string,SymbolName,string,string?][]=>[
   ['joints','joints',t('関節','Joints')],
   ['eyes','eye',t('目線','Eyes'),t('オフにすると、目線を送るのもやめます。','Turning it off also stops sending the gaze.')],
   ['held','box',t('持っている物','Held object')],
   ['view','globe',t('視点','Look')],
   ['walk','walk',t('歩く','Walk')],
   ['grid','grid',t('グリッド','Grid')]
 ]
 const isShown=(id:string)=>!state.config.poseHidden.includes(id)
 function paintShown(){
   const hidden=state.config.poseHidden
   shownKey=hidden.join()
   $('#poseStage').dataset.hide=hidden.join(' ')
   for(const [id] of overlays())byAction('show:'+id).setAttribute('aria-pressed',String(isShown(id)))
   document.querySelectorAll<HTMLButtonElement>('[data-pick]').forEach(b=>{if(isEye(b.dataset.pick!))b.disabled=!isShown('eyes')})
   if(isEye(selected)&&!isShown('eyes'))selectJoint('head')
 }
 function toggleShown(id:string){
   const hidden=state.config.poseHidden,value=isShown(id)?[...hidden,id]:hidden.filter(name=>name!==id)
   if(id==='eyes'&&isShown(id)&&state.gaze&&live())resetInputs('eyes').catch(fail)
   return optimistic('config','poseHidden',value,'poseHidden',{value})
 }
 export function html(){
   return `<div id="poseEditor">
     <div class="pose-work">
       <div class="pose-list panel">
         <div id="poseClips" role="group" aria-label="${t('アニメーション','Animations')}"></div>
         <button type="button" id="poseAdd" class="ghost" popovertarget="poseAddMenu" aria-haspopup="menu">${icon('add',15)}<span>${t('追加','Add')}</span></button>
         <div id="poseAddMenu" class="pose-menu" popover role="menu">
           ${btn('pose:new',icon('keyframe',15)+t('新規','New'),'ghost','role="menuitem"')}
           ${btn('pose:open',icon('folderOpen',15)+t('ファイル','File'),'ghost','role="menuitem"')}
         </div>
         <input id="poseFile" type="file" accept=".vrma,.fbx,.bvh,.anim,.glb,.json" hidden>
       </div>
       <div id="poseStage" class="panel">
         <canvas class="pose-ground"></canvas>${walkPad()}
         <svg class="pose-floor" aria-hidden="true">
           <defs><radialGradient id="poseWalk" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1"><stop offset=".1" stop-opacity="0"/><stop offset="1" stop-opacity=".6"/></radialGradient></defs>
           <path class="edge"/>${'<path class="blade"/>'.repeat(4)}<path class="lit"/><path class="front"/>
         </svg><canvas class="pose-surface"></canvas>
         ${lookPad()}<svg class="pose-halo" aria-hidden="true"><path class="rim"/><path class="lit"/></svg>
         <svg class="pose-gimbal" aria-hidden="true">${Object.entries(RINGS).map(([name,axis])=>`<g data-look="${name}" class="axis-${axis}">
           <path class="back"/><path class="front"/><path class="turned"/><path class="hit" data-look="${name}"/></g>`).join('')}</svg>
         ${heldPad()}
         <div class="pose-joints"></div>
         <div class="pose-view">
           ${btn('pose:sync',`<i></i><span class="wide">${t('VRChatに反映','Show in VRChat')}</span><span class="narrow">VRChat</span>`,'pose-badge',`aria-pressed="false" aria-label="${t('VRChatに反映','Show in VRChat')}"`)}
           ${iconButton('trackers','sliders',t('OSCトラッカー','OSC trackers'),'hidden')}
           <div class="grow"></div>
           ${iconButton('flip','mirror',t('左右反転','Flip pose'))}
           ${iconButton('reset','reset',t('全身をリセット','Reset body'))}
           <button type="button" id="poseShow" class="ghost pose-icon" popovertarget="poseShowMenu" aria-label="${t('表示','View')}" title="${t('表示','View')}">${icon('eye',16)}</button>
           ${iconButton('fit','fit',t('全身を表示','Fit body'))}
         </div>
         <div class="pose-compass">
           <svg viewBox="-42 -42 84 84" aria-hidden="true">${['x','y','z'].map(axis=>`<line class="axis-${axis}" data-axis-line="${axis}"/>`).join('')}</svg>
           ${Object.keys(VIEWS).map(id=>{
             const label=t('{0} から見る','View from {0}',id.toUpperCase())
             return `<button type="button" class="axis-${id[1]}" data-view="${id}" aria-label="${label}" title="${label}">${id[0]==='+'?id[1].toUpperCase():''}</button>`
           }).join('')}
         </div>
         <div class="pose-foot"><dl id="poseHint">${gestures()}</dl><p id="poseLacks" role="status" hidden>${icon('info',15)}<span>${cannotReceive()}</span></p></div>
         <span id="poseZoom"></span>
       </div>
       <div id="poseShowMenu" class="pose-menu" popover>
         ${btn('pose:figure',icon('doll',15)+t('人形で表示','Show as doll'),'ghost')}
         ${overlays().map(([id,symbol,name,title])=>btn('pose:show:'+id,icon(symbol,15)+name,'ghost',`aria-pressed="true"${title?` title="${title}"`:''}`)).join('')}
         ${btn('pose:focus',icon('zoomIn',15)+t('選択部位を拡大','Focus selection'),'ghost')}
       </div>
       <section class="pose-inspector">
         <div class="pose-body panel">
           <h3>${t('位置','Position')}${resetButton('pose:center',t('位置','Position'),t('位置をリセット','Reset position'))}</h3>
           <div id="poseShift">${[t('左右','Side'),t('高さ','Lift'),t('前後','Depth')].map((name,i)=>sliderRow(rowIcon(AXES[i],AXES[i]),name,`step=".1" data-shift="${i}"`,'cm')).join('')}</div>
           <div class="pose-size">${heightControl(rowIcon('person')+t('身長','Height'))}${heightResetButton()}</div>
         </div>
         <div class="pose-part panel">
           <h3>${t('部位','Joint')}</h3>
           <button type="button" id="poseJoint" class="ghost" popovertarget="poseJointMenu" aria-haspopup="menu" aria-label="${t('部位','Joint')}"><span></span>${icon('down',15)}</button>
           ${jointMenu()}
           <div id="poseFields"></div>
         </div>
       </section>
     </div>
     <div id="poseTrack" class="panel" ${creating?'':'hidden'}>
       ${iconButton('play','play',t('再生','Play'))}
       ${iconButton('key','keyframe',t('キーを追加・更新','Set keyframe'))}
       ${iconButton('remove','trash',t('キーを削除','Delete keyframe'))}
       <div class="pose-rail">
         <input id="poseTime" aria-label="${t('再生位置','Playback position')}" type="range" min="0" max="${duration}" step="10" value="${time}">
         <div id="poseKeys"></div>
       </div>
       <output id="poseClock"></output><span>/</span>
       <input id="poseDuration" type="number" min=".1" max="60" step=".1" value="${duration/1000}" aria-label="${t('長さ（秒）','Length (s)')}"><span>s</span>
       <input id="poseName" type="text" maxlength="60" placeholder="${t('名前','Name')}" aria-label="${t('名前','Name')}" value="${esc(clipTitle)}">
       <select id="poseFormat" aria-label="${t('ファイル形式','File format')}" title="${t('ファイル形式','File format')}">${choice('vrma','VRMA',clipFormat)}${choice('fbx','FBX',clipFormat)}${choice('bvh','BVH',clipFormat)}${choice('anim','Unity',clipFormat)}</select>
       ${btn('pose:save',icon('save',15)+`<span>${t('保存','Save')}</span>`,'','')}
       ${iconButton('close','cross',t('閉じる','Close'))}
     </div>
   </div>`
 }

 // Where the camera stands for each end of the compass: yaw and tilt.
 const VIEWS:Record<string,[number,number]>={'+x':[Math.PI/2,0],'-x':[-Math.PI/2,0],'+y':[0,Math.PI/2],'-y':[0,-Math.PI/2],'+z':[0,0],'-z':[Math.PI,0]}
 function lookFrom(id:string){
   [camera.yaw,camera.tilt]=VIEWS[id]
   draw()
 }
 function paintCompass(){
   const compass=$('.pose-compass'),{right,up,eye}=camera
   for(const id of Object.keys(VIEWS)){
     const axis:XYZ=[0,0,0]
     axis['xyz'.indexOf(id[1])]=id[0]==='+'?1:-1
     const x=Pose3D.dot(axis,right)*30,y=-Pose3D.dot(axis,up)*30,depth=Pose3D.dot(axis,eye)
     const button=compass.querySelector<HTMLElement>(`[data-view="${id}"]`)!
     button.style.translate=`${x}px ${y}px`
     button.style.zIndex=String(2+Math.round(depth*2))
     if(id[0]==='-')continue
     const line=compass.querySelector(`[data-axis-line="${id[1]}"]`)!
     line.setAttribute('x2',String(x))
     line.setAttribute('y2',String(y))
   }
 }
 function fingerFields(side:string){
   const presets=[['fist','fist',t('グー','Fist')],['peace','peace',t('チョキ','Peace')],['open','hand',t('パー','Open hand')]] as const
   return `<h3 class="pose-fingers"><span>${t('指','Fingers')}</span>${presets.map(([id,symbol,name])=>iconButton('hand:'+side+'-'+id,symbol,name)).join('')}</h3>
     ${sliders(side+'Fingers')}${sliders(side+'Grip')}
     <div class="pose-digit"><i></i><select id="poseDigit" aria-label="${t('指','Fingers')}">${Pose3D.digits.map((name,i)=>choice(name,fingerNames()[i],digit,rowIcon(`finger${i as 0|1|2|3|4}`))).join('')}</select></div>
     <div class="pose-digit-rows">${[0,1,2,3].map(digitRow).join('')}</div>`
 }
 // One finger at a time has a row for each joint. They show where the joint
 // really is, while the pose keeps the difference from the curl.
 let digit='Index'
 const fingerNames=()=>[...rowsOf('Fingers'),...rowsOf('Grip').slice(0,2)].map(([,name])=>name)
 const digitRow=(joint:number)=>{
   const name=joint===3?t('開き','Spread'):t('第{0}関節','Joint {0}',joint+1)
   const attrs=`data-digit-row="${joint}" min="${joint===3?-100:0}" max="100" step="1"`
   return sliderRow(rowIcon((['joint0','joint1','joint2','spread'] as const)[joint]),name,attrs,'%')
 }
 const percents=(muscles:number[])=>muscles.map((m,j)=>j===3?m*100:(1-m)*50)
 const digitAt=(frame:PoseFrame,name=digit)=>percents(Pose3D.fingerMuscles(frame,sideOf(selected),Pose3D.digits.indexOf(name)).own)
 function digitEdit(frame:PoseFrame,joint:number,value:number,name=digit):PoseFrame{
   const side=sideOf(selected),i=Pose3D.digits.indexOf(name)
   const curled=percents(Pose3D.fingerMuscles(frame,side,i).curl)[joint]
   const part=side+(joint<3?name:i<3?'Spread':'SpreadEnd'),values:XYZ=[...frame[part]]
   values[joint<3?joint:i%3]=+clamp(joint<3?value-curled:(value-curled)/2,-100,100).toFixed(2)
   return {[part]:values}
 }
 function paintDigit(all=false){
   if(!view||!lastRoot||isEye(selected)||armPart(selected)!=='Hand')return
   select('poseDigit').value=digit
   $('.pose-digit i').innerHTML=rowIcon(`finger${Pose3D.digits.indexOf(digit) as 0|1|2|3|4}`)
   const values=digitAt(view.frame)
   lastRoot.querySelectorAll<HTMLInputElement>('[data-digit-row]').forEach(field=>{
     if(!all&&field===document.activeElement&&field.type==='number')return
     field.value=String(Math.round(values[+field.dataset.digitRow!]))
     if(field.type==='range')paintRange(field)
   })
 }
 // The bones of the selected hand, over the figure.
 function paintFingers(){
   const layer=$('.pose-digits'),shown=!isEye(selected)&&armPart(selected)==='Hand'
   layer.toggleAttribute('hidden',!shown)
   const dots=document.querySelectorAll<HTMLButtonElement>('[data-digit]')
   dots.forEach(dot=>{dot.hidden=!shown})
   if(!shown)return
   const side=sideOf(selected),bones=Pose3D.posed(model!,view!),names=fingerNames()
   const at=(key:string)=>camera.project(bones[side+key].p)
   layer.querySelectorAll('polyline').forEach((line,i)=>{
     const name=Pose3D.digits[i]
     line.setAttribute('points',['Hand',...[0,1,2,3].map(j=>name+j)].map(key=>at(key).slice(0,2).map(n=>n.toFixed(1)).join()).join(' '))
     line.classList.toggle('on',name===digit)
   })
   $('.pose-joints').style.setProperty('--digit',clamp(camera.scale*.022,8,18).toFixed(1)+'px')
   dots.forEach(dot=>{
     const name=dot.dataset.digit!,[x,y,depth]=at(name),joint=+name.at(-1)!
     const label=names[Pose3D.digits.indexOf(name.slice(0,-1))]+' · '+t('第{0}関節','Joint {0}',joint+1)
     dot.title=label
     dot.setAttribute('aria-label',label)
     dot.setAttribute('aria-pressed',String(name.slice(0,-1)===digit))
     dot.style.left=x+'px'
     dot.style.top=y+'px'
     dot.style.zIndex=String(21+Math.round(depth*10))
   })
 }
 function pickDigit(name:string){
   digit=name
   paintDigit(true)
   draw()
 }
 // Pull a joint the way its fingertip goes as it bends.
 function bendDigit(id:string){
   const name=id.slice(0,-1),joint=+id.at(-1)!,base=view!,side=sideOf(selected)
   pickDigit(name)
   const from=digitAt(base.frame)[joint],step=from>50?-20:20
   const tip=(frame:PoseFrame)=>camera.project(Pose3D.posed(model!,{...base,frame})[side+name+3].p)
   const [x0,y0]=tip(base.frame),[x1,y1]=tip({...base.frame,...digitEdit(base.frame,joint,from+step)})
   const u=(x1-x0)/step,v=(y1-y0)/step,length=Math.hypot(u,v)
   // A finger seen from its end hardly moves, so pull it down instead.
   const [a,b]=length>.02?[u/length,v/length]:[0,1],pace=Math.max(length,.7)
   let moved=false
   return (dx:number,dy:number,fine:boolean)=>{
     if(!moved){
       if(Math.hypot(dx,dy)<2)return
       moved=true
       beginEdit()
     }
     edit(base,selected,digitEdit(base.frame,joint,clamp(Math.round(from+(dx*a+dy*b)/pace*(fine?.1:1)),0,100),name))
   }
 }
 /** The eyes have the same rows as a joint. Up is positive here, unlike in VRChat's pitch. */
 function eyeFields(){
   const row=(symbol:RowIcon,key:string,name:string,min:number,max:number,unit:string,step=1)=>
     sliderRow(rowIcon(symbol),name,`data-eye-field="${key}" min="${min}" max="${max}" step="${step}"`,unit)
   const reset=resetButton('inputReset:eyes',t('目線','Eyes'),t('リセット','Reset'),'')
   const distance=t('距離','Distance')
   return `<h3 class="pose-eye-title"${separateEyes?` title="${t('片目ずつ閉じるには、アバターの Eyelids Type を Face Tracking にします。','To close one eye, set Eyelids Type on the avatar to Face Tracking.')}"`:''}><span>${t('目線','Eyes')}</span>${reset}</h3>
     ${row('x','yaw',t('左右','Side'),-gazeLimit,gazeLimit,'°')}${row('y','pitch',t('上下','Lift'),-gazeLimit,gazeLimit,'°')}
     ${row('eyelid','lid',t('まばたき','Blink'),0,100,'%')}
     ${separateEyes?'':`${row('z','metres',distance,.1,5,'m',.01)}
     <label class="pose-distance"><input type="checkbox" id="gazeDistance">${t('距離を指定','Set distance')}</label>`}`
 }
 const eyeStart=()=>selected==='rightEye'?2:0
 function paintEyes(){
   if(!lastRoot||!isEye(selected))return
   const start=eyeStart(),gaze=gazeOf(),off=!live()
   const values:Record<string,number>={yaw:gaze[start+1],pitch:-gaze[start],lid:(separateEyes?eachLids[start/2]:centerLid)*100,metres:gazeMetres}
   lastRoot.querySelectorAll<HTMLInputElement>('[data-eye-field]').forEach(field=>{
     const key=field.dataset.eyeField!
     field.disabled=off||key==='metres'&&!distanceEnabled
     if(field===document.activeElement&&field.type==='number')return
     field.value=String(+values[key].toFixed(2))
     if(field.type==='range')paintRange(field)
   })
   const box=lastRoot.querySelector<HTMLInputElement>('#gazeDistance')
   if(box){
     box.disabled=off
     box.checked=distanceEnabled
   }
   paintInputResets()
 }
 function setEye(field:HTMLInputElement){
   if(!live())return
   const start=eyeStart(),gaze=[...gazeOf()]
   if(field.id==='gazeDistance'){
     distanceEnabled=field.checked
     return moveGaze(gaze)
   }
   if(!Number.isFinite(field.valueAsNumber))return
   const value=clamp(field.valueAsNumber,+field.min,+field.max)
   switch(field.dataset.eyeField){
     case 'yaw':gaze[start+1]=value;break
     case 'pitch':gaze[start]=value?-value:0;break
     case 'metres':gazeMetres=value;break
     default:
       if(!separateEyes){
         centerLid=value/100
         paintEyes()
         rpc('direct',{name:'/tracking/eye/EyesClosedAmount',value:[centerLid],generation:state.generation}).catch(fail)
         return
       }
       eachLids[start/2]=value/100
   }
   moveGaze(gaze)
 }

 function sliders(id:string,xyz=false,only?:number){
   const spec=parts.find(p=>p.id===id)!
   const rows=xyz?AXES.map(axis=>[axis,axis.toUpperCase()] as [RowIcon,string]):rowsOf(id)
   const turns=xyz||id!==selected?[]:TURNS[armPart(id)]??TURNS.body
   const unit=xyz||id==='offset'?'cm':['Fingers','Grip'].includes(armPart(id))?'%':'°'
   return rows.map(([symbol,name],i)=>{
     const min=xyz?-250:spec.min[i],max=xyz?350:spec.max[i]
     if(min===max||(only!==undefined&&i!==only))return ''
     const attrs=`data-part="${id}" data-axis-index="${i}" min="${min}" max="${max}" step="${unit==='cm'?.1:1}" ${xyz?'data-xyz':''}`
     const axis=xyz?AXES[i]:turns.find(([index])=>index===i)?.[1]
     return sliderRow(rowIcon(symbol,axis),name,attrs,unit)
   }).join('')
 }
 // Only moving the hips can take the feet along.
 const pinBox=()=>`<div class="pose-checks"><label title="${t('腰を動かしても、足はその場に残ります。オフにすると、足も一緒に動きます。','Feet stay where they are when you move the hips. When off, they move along.')}"><input type="checkbox" id="posePin" ${pin?'checked':''}>${t('足の位置を保つ','Keep feet in place')}</label></div>`
 function inspect(){
   const fields=$('#poseFields')
   fields.classList.toggle('pose-left',sideOf(selected)==='left')
   const side=isEye(selected)?'':sideOf(selected)
   fields.innerHTML=isEye(selected)?eyeFields():`${reachable(selected)?`<h3>${t('位置','Position')}</h3>${sliders(selected,true)}${selected==='hips'?pinBox():''}`:''}
     <h3>${t('回転','Rotation')}</h3>${sliders(selected)}${armPart(selected)==='Foot'?sliders(side+'Toes'):''}${armPart(selected)==='Hand'?sliders(side+'Elbow',false,1)+fingerFields(side):''}`
   if(!isEye(selected)){
     fields.insertAdjacentHTML('beforeend','<small id="poseHeadHint" role="status"></small>')
     paintHeadHint()
   }
   paintPicked()
   if(selected==='hips')input('posePin').onchange=()=>{pin=input('posePin').checked}
   updateFields()
 }
 // How far a joint can go along one axis while the other two stay: the limb is
 // as long as its bones. Rotation limits can stop it a little earlier.
 function reachOf(id:string,axis:number):[number,number]{
   const {bones,frame}=view!,here=bones[id].p
   if(id==='hips'){
     const spec=parts.find(p=>p.id==='offset')!,rest=here[axis]-frame.offset[axis]/100
     return [rest+spec.min[axis]/100,rest+spec.max[axis]/100]
   }
   const side=sideOf(id),arm=['Elbow','Hand'].includes(armPart(id))
   const [root,middle,end]=(arm?['Arm','Elbow','Hand']:['Leg','Knee','Foot']).map(name=>bones[side+name].p)
   const far=(a:XYZ,b:XYZ)=>Math.hypot(...Pose3D.sub(a,b))
   const length=far(root,middle)+(id===side+(arm?'Elbow':'Knee')?0:far(middle,end))
   const aside=Pose3D.sub(here,root).filter((_,i)=>i!==axis)
   const room=Math.sqrt(Math.max(0,length*length-aside[0]**2-aside[1]**2))
   return [root[axis]-room,root[axis]+room]
 }
 function updateFields(){
   if(!view||!lastRoot)return
   const {frame,bones}=view
   lastRoot.querySelectorAll<HTMLInputElement>('#poseFields [data-part]').forEach(field=>{
     if(field===document.activeElement&&field.type==='number')return
     const i=+field.dataset.axisIndex!,id=field.dataset.part!
     const val=field.hasAttribute('data-xyz')?bones[id].p[i]*100*scale:frame[id][i]
     // Keep the scale still under a slider that is being dragged.
     if(field.hasAttribute('data-xyz')&&field!==document.activeElement){
       const [low,high]=reachOf(id,i).map(v=>v*100*scale)
       field.min=String(Math.floor(Math.min(low,val)*10)/10)
       field.max=String(Math.ceil(Math.max(high,val)*10)/10)
     }
     field.value=String(+val.toFixed(1))
     if(field.type==='range')paintRange(field)
   })
   paintDigit()
   paintEyes()
 }
 // Rebuild the figure only when it, the rig or a color it is made of changes.
 function build(){
   if(!rig)return
   const kind=state.config.poseFigure
   look=Pose3D.look()
   const key=JSON.stringify([kind,rig,kind==='sticks'&&[look.ink,look.muted]])
   if(key===shown)return
   shown=key
   model=Pose3D.figure(kind,rig,look)
 }
 function paintFigure(){
   byAction('figure').setAttribute('aria-pressed',String(state.config.poseFigure==='doll'))
   build()
   draw()
 }
 /** The 3D view cannot follow the stylesheet by itself. */
 export function restyle(){
   if(!scene)return
   paintFigure()
   clearInterval(cycle)
   // The gaming accent moves in the stylesheet, so follow it at the same pace.
   if(document.documentElement.hasAttribute('data-gaming')&&!matchMedia('(prefers-reduced-motion:reduce)').matches)cycle=window.setInterval(()=>{
     if(document.hidden||!scene||!model||!view)return
     look=Pose3D.look()
     scene.draw(model,view,look,lit)
   },100)
 }
 function draw(){
   if(!scene||!model||!view||!look)return
   scene.grid=isShown('grid')
   scene.draw(model,view,look,lit)
   paintCompass()
   paintSight()
   paintWalk()
   paintHalo()
   document.querySelectorAll<HTMLElement>('[data-joint]').forEach(b=>b.setAttribute('aria-pressed',String(!isEye(selected)&&(b.dataset.joint===selected||isBoth()&&b.dataset.joint===paired(selected)))))
   $('#poseZoom').textContent=Math.round(camera.zoom*100)+'%'
 }
 // The eyes: a point in front of the face that they look at, or one for each.
 const SIGHT=.32
 const live=()=>linked()&&!state.paused
 // An avatar without the receiver cannot follow the pose. Its values arrive shortly after
 // a change of avatar, so wait a little before saying so.
 let lackedAt=0
 function paintLacks(){
   const lacks=live()&&!!state.avatar&&!state.pose.avatar&&!state.pose.trackers
   lackedAt=lacks?lackedAt||performance.now():0
   $('#poseLacks').hidden=!lacks||performance.now()-lackedAt<1500
 }
 // A pending Sync or a tracker session leaves head tracking to VRChat.
 function paintHeadHint(){
   const hint=$('#poseHeadHint')
   if(!hint)return
   const kind=armPart(selected)
   const group={Arm:'Arm',Shoulder:'Arm',Elbow:'Arm',Hand:'Arm',Leg:'Leg',Knee:'Leg',Foot:'Leg',head:'head',neck:'head'}[kind]??'body'
   const sides=isBoth()?['left','right']:[sideOf(selected)]
   const groups=(kind==='Hand'?[group,'Fingers']:[group]).flatMap(name=>/^[A-Z]/.test(name)?sides.map(side=>side+name):name)
   const missing=groups.some(name=>!state.pose.parts.includes(name))
   const message=!live()?''
     :state.pose.avatar&&missing?t('このアバターでは、この部位の一部または全部を動かせません。範囲は VRCQ for Unity の Runtime Pose で選べます。','This avatar does not let VRCQ move all of this part. Choose the parts under Runtime Pose in VRCQ for Unity.')
     :kind==='Hand'&&state.pose.trackers&&!state.pose.avatar?t('指を動かすには、VRCQ for Unity で Runtime Pose をオンにして、アバターをアップロードし直してください。','To move the fingers, turn on Runtime Pose in VRCQ for Unity and upload the avatar again.')
     :state.pose.avatar&&groups.some(name=>state.pose.hidden.includes(name))?t('この部位の一部または全部は、他の人には見えません。範囲は VRCQ for Unity の Runtime Pose で選べます。','Others do not see all of this part move. Choose the parts under Runtime Pose in VRCQ for Unity.')
     :kind==='Hand'&&state.pose.avatar&&!state.pose.joints?t('他の人には、指は1本ずつまとめた曲げで見えます。','Others see one bend for each finger.')
     :selected!=='head'||state.pose.mode==='avatar'?''
     :!state.pose.avatar?t('頭と視点を別々に動かすには、VRCQ for Unity で Runtime Pose を有効にしてアバターを再ビルドしてください。','To move the head independently of your view, enable Runtime Pose in VRCQ for Unity and rebuild the avatar.')
     :t('「VRChatに反映」をオンにすると、視点とは別に頭の角度を送れます。','Turn on Show in VRChat to send head angles independently of your view.')
   if(hint.textContent!==message)hint.textContent=message
 }
 const gazeOf=()=>separateEyes?eachGaze:centerGaze
 function eyeAt(start:number):XYZ{
   const {p,q}=view!.bones.head
   return Pose3D.add(p,Pose3D.rotate(q,[separateEyes?(start?.032:-.032):0,.115,.08]))
 }
 function sightOf(start:number):XYZ{
   const [pitch,yaw]=gazeOf().slice(start,start+2).map(angle=>angle*Math.PI/180)
   return Pose3D.rotate(view!.bones.head.q,[Math.sin(yaw)*Math.cos(pitch)*SIGHT,-Math.sin(pitch)*SIGHT,Math.cos(yaw)*Math.cos(pitch)*SIGHT])
 }
 function paintSight(){
   const lines=document.querySelectorAll('.pose-sight line')
   document.querySelectorAll<HTMLButtonElement>('[data-eye]').forEach((b,i)=>{
     const start=+b.dataset.eye!,used=separateEyes||!start
     b.hidden=!used
     lines[i].toggleAttribute('hidden',!used)
     if(!used)return
     const eye=eyeAt(start),[x,y]=camera.project(eye),[u,v,depth]=camera.project(Pose3D.add(eye,sightOf(start)))
     const name=separateEyes?(start?t('右目','Right eye'):t('左目','Left eye')):t('両目','Both eyes')
     const label=t('目線','Eyes')+' · '+name
     b.disabled=!live()
     b.title=label
     b.setAttribute('aria-label',label)
     b.setAttribute('aria-pressed',String(isEye(selected)&&(!separateEyes||start===eyeStart())))
     b.style.left=u+'px'
     b.style.top=v+'px'
     b.style.zIndex=String(21+Math.round(depth*10))
     Object.entries({x1:x,y1:y,x2:u,y2:v}).forEach(([key,value])=>lines[i].setAttribute(key,String(value)))
   })
   paintGimbal()
   paintFingers()
 }
 export function paintGaze(){
   if(!scene||!view||!lastRoot)return
   paintSight()
   paintEyes()
 }
 // The point follows the pointer over a sphere around the eye.
 function lookAt(start:number){
   const base=[...gazeOf()],from=sightOf(start),[x,y,z,w]=view!.bones.head.q,generation=state.generation,separate=separateEyes
   return (dx:number,dy:number,fine:boolean)=>{
     if(!live()||state.generation!==generation||separate!==separateEyes)return
     const at=Pose3D.add(from,camera.delta(dx*(fine?.1:1),dy*(fine?.1:1))),towards=camera.eye
     const b=Pose3D.dot(at,towards),room=b*b-Pose3D.dot(at,at)+SIGHT*SIGHT
     const depth=room<0?-b:-b+Math.sign(b||1)*Math.sqrt(room)
     const [i,j,k]=Pose3D.rotate([-x,-y,-z,w],Pose3D.add(at,towards.map(v=>v*depth) as XYZ))
     const limit=(angle:number)=>+clamp(angle*180/Math.PI,-gazeLimit,gazeLimit).toFixed(1)
     const value=[...base]
     value[start]=limit(-Math.atan2(j,Math.hypot(i,k)))
     value[start+1]=limit(Math.atan2(i,k))
     moveGaze(value)
   }
 }

 // Joint rings always edit the pose. Only the rings past the fingertips
 // send inputs to turn a held object.
 const RINGS:Record<string,string>={SpinHoldLR:'y',SpinHoldUD:'x',x:'x',y:'y',z:'z'}
 const ringTitle=(name:string,{part,index}:Ring)=>{
   switch(name){
     case 'SpinHoldLR':return t('持っている物を左右に回す','Turn the held object')
     case 'SpinHoldUD':return t('持っている物を上下に回す','Tilt the held object')
     default:return rowsOf(part)[index][1]
   }
 }
 // Each turn of a joint in order: the value, the axis and its direction. An S
 // is mirrored on the left. This has to match `limb` and `bones` in src/pose/mod.rs.
 const TURNS:Record<string,[number,'x'|'y'|'z','+'|'-'|'S'|'-S'][]>={
   body:[[1,'y','+'],[0,'x','+'],[2,'z','+']],
   Shoulder:[[0,'z','S'],[1,'y','-S']],
   Arm:[[0,'z','S'],[1,'y','-S'],[2,'x','+']],
   Elbow:[[0,'y','-S'],[1,'x','+']],
   Hand:[[0,'z','-S'],[1,'y','-S']],
   Leg:[[0,'x','-'],[1,'z','S'],[2,'y','S']],
   Knee:[[0,'x','+'],[1,'y','S']],
   Foot:[[1,'y','S'],[0,'x','+'],[2,'z','S']]
 }
 const PARENT:Record<string,string>={spine:'hips',chest:'spine',neck:'chest',head:'neck',Shoulder:'chest',Arm:'Shoulder',Elbow:'Arm',Hand:'Elbow',Leg:'hips',Knee:'Leg',Foot:'Knee'}
 // In metres, to clear the body at that joint.
 const RING_SIZE:Record<string,number>={head:.21,hips:.21,spine:.18,chest:.2,neck:.11,Shoulder:.1,Leg:.13}
 // `input` names what VRChat turns, in place of the joint.
 interface Ring {part:string;index:number;u:XYZ;w:XYZ;centre:XYZ;size:number;input?:boolean}
 // Two directions across each ring. Its angle grows from the first to the
 // second, and with it the value that the ring changes.
 function ringsOf(id:string):Record<string,Ring>{
   if(isEye(id))return {}
   const {bones,frame}=view!,side=sideOf(id),kind=armPart(id),rings:Record<string,Ring>={}
   // Never too small to grab.
   const size=Math.max(RING_SIZE[kind]??.1,(id==='head'?38:30)/camera.scale)
   const near=(away:XYZ)=>Pose3D.add(bones[id].p,Pose3D.rotate(bones[id].q,away))
   const centre=id==='head'?near([0,.104,0]):bones[id].p
   if(kind==='Hand'&&isShown('held')){
     const held=Math.max(.07,26/camera.scale)
     const at=near([(side==='left'?-1:1)*(Math.max(.2,size)+held+.02),0,0])
     const ring={part:id,index:0,u:[0,0,1] as XYZ,centre:at,size:held,input:true}
     rings.SpinHoldLR={...ring,w:[1,0,0]}
     rings.SpinHoldUD={...ring,w:[0,1,0]}
   }
   const add=(part:string,index:number,axis:string,sign:number,q:Rotation)=>{
     const i='xyz'.indexOf(axis),u:XYZ=[0,0,0],w:XYZ=[0,0,0]
     u[(i+1)%3]=1
     w[(i+2)%3]=sign
     rings[axis]={part,index,centre,size,u:Pose3D.rotate(q,u),w:Pose3D.rotate(q,w)}
     const about:XYZ=[0,0,0]
     about[i]=sign
     return Pose3D.compose(q,Pose3D.turn(frame[part][index]*Math.PI/180,about))
   }
   const up=PARENT[kind]
   let q:Rotation=up?bones[/^[a-z]/.test(up)?up:side+up].q:[0,0,0,1]
   for(const [index,axis,sign] of TURNS[kind]??TURNS.body)
     q=add(id,index,axis,(sign.startsWith('-')?-1:1)*(sign.endsWith('S')&&side==='left'?-1:1),q)
   // Only the shin turns a foot sideways.
   if(kind==='Foot')delete rings.y
   return rings
 }
 let turning:{name:string;from:number;value:number}|undefined
 function ringPoint({u,w,centre,size}:Ring,angle:number){
   return camera.project(centre.map((c,i)=>c+(u[i]*Math.cos(angle)+w[i]*Math.sin(angle))*size) as XYZ)
 }
 // The walking compass is drawn on the floor around the feet. Inside the line you
 // walk, outside it you run, and the light reaches as far as the
 // pull. The button below takes the pointer. Seen from the edge, it keeps some
 // depth to pull.
 const FLOOR=.47
 let pull={x:0,y:0,run:false},gazing={x:0,y:0}
 type Spot=(angle:number,r:number,side?:number)=>string
 // Each direction has a thin arc that tapers off and a small arrowhead outside it.
 function paintBlades(svg:Element,at:Spot,towards?:number){
   svg.querySelectorAll('.blade').forEach((path,i)=>{
     const middle=i*Math.PI/2,half=.6,steps=28
     const side=(way:number)=>Array.from({length:steps+1},(_,n)=>{
       const a=(n/steps*2-1)*half
       return at(middle+a,.8+way*(.013*(1-(a/half)**2)+.002))
     })
     const head=[[-.075,.87],[0,.985],[.075,.87],[0,.895]].map(([across,r])=>at(middle,r,across))
     path.setAttribute('d','M'+[...side(1),...side(-1).reverse()].join('L')+'ZM'+head.join('L')+'Z')
     path.classList.toggle('on',towards!==undefined&&Math.cos(towards-middle)>.7)
   })
 }
 // A plain rim around the head turns the view. Like the rim of a gyroscope, it tilts
 // the way it is pulled, and that side lights up. It clears the rings of the head.
 function paintHalo(){
   const {p,q}=view!.bones.head,size=Math.max(Pose3D.HALO,54/camera.scale)*camera.scale
   const [x,y]=camera.project(Pose3D.add(p,Pose3D.rotate(q,[0,.104,0])))
   $('.pose-look').style.transform=`translate(${x.toFixed(1)}px,${y.toFixed(1)}px) scale(${(size/100).toFixed(4)})`
   const svg=$('.pose-halo'),pace=Math.min(1,Math.hypot(gazing.x,gazing.y)),towards=Math.atan2(gazing.x,gazing.y)
   const [u,v]=[Math.sin(towards),Math.cos(towards)],flat=1-Math.cos(pace*.75)
   const arc=(a:number,b:number,steps:number)=>'M'+Array.from({length:steps+1},(_,i)=>{
     const angle=a+(b-a)*i/steps,across=Math.sin(angle),up=Math.cos(angle),along=(across*u+up*v)*flat
     return [x+(across-along*u)*RIM*size,y-(up-along*v)*RIM*size].map(n=>n.toFixed(1)).join(' ')
   }).join('L')
   svg.querySelector('.rim')!.setAttribute('d',arc(0,2*Math.PI,72)+'Z')
   svg.querySelector('.lit')!.setAttribute('d',pace?arc(towards-.7,towards+.7,28):'')
 }
 function paintWalk(){
   const pad=$<HTMLButtonElement>('.pose-walk'),{right,yaw,tilt,scale}=camera
   const [x,y]=camera.project([0,0,0]),size=FLOOR*2*scale/200
   const depth=(tilt<0?-1:1)*Math.max(.12,Math.abs(Math.sin(tilt)))
   pad.style.left=x+'px'
   pad.style.top=y+'px'
   pad.style.transform=`matrix(${[right[0],Math.sin(yaw)*depth,-right[2],-Math.cos(yaw)*depth].map(n=>(n*size).toFixed(5)).join()},0,0)`

   const svg=$('.pose-floor'),[from,to]=WALK_ZONE
   const at:Spot=(angle,r,side=0)=>camera.project([(Math.sin(angle)*r+Math.cos(angle)*side)*FLOOR,0,(Math.cos(angle)*r-Math.sin(angle)*side)*FLOOR]).slice(0,2).map(n=>n.toFixed(1)).join(' ')
   const arc=(a:number,b:number,r:number,steps:number)=>Array.from({length:steps+1},(_,i)=>at(a+(b-a)*i/steps,r)).join('L')
   const pace=Math.min(1,Math.hypot(pull.x,pull.y)),towards=Math.atan2(pull.x,pull.y)
   const reach=pull.run?.8:pace&&from+Math.max(0,(pace-SLOWEST)/(1-SLOWEST))*(to-from)
   paintBlades(svg,at,reach?towards:undefined)
   const [a,b]=[towards-.4,towards+.4],inner=Math.max(0,reach-.025)
   const shapes:Record<string,string>={
     edge:'M'+arc(0,2*Math.PI,to,72)+'Z',
     lit:reach?`M${at(0,0)}L${arc(a,b,reach,20)}Z`:'',
     front:reach?`M${arc(a,b,reach,20)}L${arc(b,a,inner,20)}Z`:''
   }
   for(const [name,d] of Object.entries(shapes))svg.querySelector('.'+name)!.setAttribute('d',d)
   const far=FLOOR*scale*Math.max(reach,.01)
   svg.querySelector('#poseWalk')!.setAttribute('gradientTransform',`matrix(${[right[0]*far,Math.sin(yaw)*depth*far,-right[2]*far,-Math.cos(yaw)*depth*far,x,y].map(n=>n.toFixed(3)).join()})`)
   svg.toggleAttribute('data-run',pull.run)
 }
 function paintGimbal(){
   const svg=$('.pose-gimbal'),shown=ringsOf(selected)
   // Stands for whatever is in the hand.
   const held=shown.SpinHoldLR,object=$<HTMLButtonElement>('.pose-held')
   object.hidden=!held
   object.disabled=!held||!live()||!state.axes.includes('SpinHoldCwCcw')||!state.axes.includes('MoveHoldFB')
   if(held){
     const [x,y]=camera.project(held.centre)
     object.style.left=x+'px'
     object.style.top=y+'px'
     object.style.setProperty('--size',(held.size*camera.scale*.8).toFixed(1)+'px')
   }
   svg.toggleAttribute('hidden',isEye(selected))
   if(isEye(selected))return
   const steps=72
   for(const name of Object.keys(RINGS)){
     const group=svg.querySelector(`g[data-look=${name}]`)!,ring=shown[name]
     group.toggleAttribute('hidden',!ring)
     if(!ring)continue
     group.querySelector('.hit')!.setAttribute('title',ringTitle(name,ring))
     group.toggleAttribute('data-off',!!ring.input&&(!live()||!state.axes.includes(name)))
     const middle=camera.project(ring.centre)[2]
     const points=Array.from({length:steps+1},(_,i)=>ringPoint(ring,i/steps*2*Math.PI))
     const at=([x,y]:XYZ)=>x.toFixed(1)+' '+y.toFixed(1)
     let front='',back=''
     for(let i=0;i<steps;i++){
       const line=`M${at(points[i])}L${at(points[i+1])}`
       if((points[i][2]+points[i+1][2])/2<middle)back+=line
       else front+=line
     }
     const pulled=turning?.name===name?Array.from({length:13},(_,i)=>at(ringPoint(ring,turning!.from+turning!.value*i/12))):[]
     const shapes:Record<string,string>={front,back,hit:'M'+points.map(at).join('L'),turned:pulled.length?'M'+pulled.join('L'):''}
     for(const [kind,d] of Object.entries(shapes))group.querySelector('.'+kind)!.setAttribute('d',d)
   }
 }
 // The joint follows the pointer around the ring, up to its limits.
 function turnJoint(name:string,{part,index:axis,size}:Ring,from:number,along:[number,number]){
   const base=view!,spec=parts.find(p=>p.id===part)!
   const start=base.frame[part][axis],reach=size*camera.scale
   let moved=false
   releaseRing=()=>{
     releaseRing=()=>{}
     turning=undefined
     draw()
   }
   return (dx:number,dy:number,fine:boolean)=>{
     if(!moved){
       if(Math.hypot(dx,dy)<2)return
       moved=true
       beginEdit()
     }
     const pull=(dx*along[0]+dy*along[1])/reach*180/Math.PI*(fine?.1:1)
     const angles:XYZ=[...base.frame[part]]
     angles[axis]=clamp(Math.round(start+pull),spec.min[axis],spec.max[axis])
     turning={name,from,value:(angles[axis]-start)*Math.PI/180}
     edit(base,part,{[part]:angles})
   }
 }
 function nearRing(ring:Ring,x:number,y:number){
   let angle=0,far=Infinity
   for(let i=0;i<72;i++){
     const [u,v,depth]=ringPoint(ring,i/36*Math.PI),away=Math.hypot(u-x,v-y)-depth*4
     if(away<far){far=away;angle=i/36*Math.PI}
   }
   return {angle,far}
 }
 // Rings cross and cover each other, so the closest line counts, not the top one.
 function ringAt(x:number,y:number){
   const rings=ringsOf(selected),far=(name:string)=>nearRing(rings[name],x,y).far
   return Object.keys(rings).reduce((a,b)=>far(b)<far(a)?b:a)
 }
 function markRing(name=''){
   document.querySelectorAll<HTMLElement>('.pose-gimbal g').forEach(g=>g.classList.toggle('near',g.dataset.look===name))
 }
 function holdRing(name:string,x:number,y:number){
   const ring=ringsOf(selected)[name]
   if(!ring||ring.input&&(!live()||!state.axes.includes(name)))return
   releaseRing()
   // Pull along the ring at the point that was grabbed, the nearer one if two overlap.
   const {angle:from}=nearRing(ring,x,y)
   const [u0,v0]=ringPoint(ring,from-.05),[u1,v1]=ringPoint(ring,from+.05)
   const length=Math.hypot(u1-u0,v1-v0)
   // Seen from its edge, a ring has no direction on the screen.
   const along=length>ring.size*camera.scale*.02?[(u1-u0)/length,(v1-v0)/length]:ring.w[0]===1?[camera.right[0]<0?-1:1,0]:[0,-1]
   if(!ring.input)return turnJoint(name,ring,from,along as [number,number])
   const generation=state.generation
   let previous=0,held=true
   const turn=(value:number)=>{
     if(value===previous)return
     previous=value
     rpc('axis',{name,value}).catch(fail)
   }
   turning={name,from,value:0}
   releaseRing=()=>{
     releaseRing=()=>{}
     held=false
     turning=undefined
     turn(0)
     paintGaze()
   }
   paintGaze()
   return (dx:number,dy:number,fine:boolean)=>{
     if(!held)return
     if(!live()||state.generation!==generation)return releaseRing()
     const pull=(dx*along[0]+dy*along[1])/90
     const value=Math.abs(pull)<.05?0:+clamp(pull*(fine?.1:1),-1,1).toFixed(2)
     turning={name,from,value}
     turn(value)
     paintGaze()
   }
 }
 function light(part:string){
   if(part===lit)return
   lit=part
   draw()
 }
 function selectJoint(part:string){
   selected=part
   if(isEye(part))setGazeMode(part!=='eyes')
   inspect()
   draw()
 }
 function fit(part?:string){
   if(!view||!model)return
   const h=model.bind.head[1]+.175
   camera.center=part?view.bones[part].p:[0,h/2,0]
   camera.zoom=(part?2.8:1)*1.7/h
   camera.tilt=Pose3D.TILT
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
   const handles=names.filter(name=>!['Shoulder','neck','spine','Leg'].includes(armPart(name)))
   $('.pose-joints').innerHTML=handles.map(name=>`<button type="button" data-joint="${name}" title="${nameOf(name)}" aria-label="${nameOf(name)}"></button>`).join('')
   $('.pose-joints').insertAdjacentHTML('beforeend',`<svg class="pose-sight" aria-hidden="true"><line/><line/></svg><svg class="pose-digits" aria-hidden="true">${'<polyline/>'.repeat(5)}</svg>${Pose3D.digits.flatMap(name=>[0,1,2].map(j=>`<button type="button" data-digit="${name}${j}"></button>`)).join('')}${[0,2].map(start=>`<button type="button" data-eye="${start}"></button>`).join('')}`)
   const menu=$('#poseJointMenu')
   const listed=(e:Event)=>light(jointOf((e.target as Element).closest<HTMLElement>('[data-pick]')?.dataset.pick?.replace('both','right')??''))
   for(const type of ['pointerover','focusin'])menu.addEventListener(type,listed)
   for(const type of ['pointerleave','focusout','toggle'])menu.addEventListener(type,()=>light(''))
   menu.addEventListener('keydown',jointKeys)
   menu.addEventListener('toggle',e=>{if((e as ToggleEvent).newState==='open')menu.querySelector<HTMLElement>('[aria-checked=true]')?.focus()})
   pull={x:0,y:0,run:false}
   gazing={x:0,y:0}
   $('.pose-look').addEventListener('pull',e=>{
     gazing=(e as CustomEvent<typeof gazing>).detail
     paintHalo()
   })
   $('.pose-walk').addEventListener('pull',e=>{
     pull=(e as CustomEvent<typeof pull>).detail
     paintWalk()
   })
   pointer(stage)
   fieldEvents($('#poseFields'))
   shiftEvents()
   timeline()
   files()
   paneEdges()
   sizePanes()
   inspect()
   paintShown()
   paintFigure()
   paintTrack()
   paintClips()
   refreshSaved()
   paintOutput()
   restyle()
   resume()
   takeOver().catch(fail)
 }
 /** Leaves the pose and its connection to the window that shows this page next. */
 export async function handOver(){
   if(!view)return
   pause()
   await rpc('poseDraft',{value:{...snapshotPose(),sync}})
   sync=false
   sentTo=0
   current=''
 }
 async function takeOver(){
   const draft=await rpc('poseDraft') as Draft&{sync:boolean}|null
   if(!draft||!lastRoot)return
   sync=draft.sync
   restore(draft)
 }

 export function closeScene(){
   if(!scene)return
   // A sent clip goes on in VRChat. Only its preview ends with the page.
   if(sentTo)halt()
   else pause()
   clearInterval(cycle)
   scene.dispose()
   scene=undefined
   lastRoot=undefined
   lit=''
   pointed=undefined
 }
 // The columns beside the 3D view have widths of their own, once dragged. The view takes the rest.
 const PANES={poseList:{least:112,at:'.pose-list'},poseInspector:{least:206,at:'.pose-inspector'}} as const
 type Pane=keyof typeof PANES
 const paneIds=Object.keys(PANES) as Pane[]
 let paneDrag:Record<string,number>|undefined,panesKey=''
 function sizePanes(){
   const {widths}=state.config.sidebar
   for(const id of paneIds){
     const width=(paneDrag??widths)[id]
     $('.pose-work').style.setProperty('--'+id,width?`minmax(${PANES[id].least}px,${width}px)`:'')
   }
   panesKey=JSON.stringify(widths)
 }
 function paneEdges(){
   for(const id of paneIds){
     let room=0
     const {least}=PANES[id],edge=dragEdge({
       measure:()=>{
         room=Math.max(0,Math.floor($('#poseStage').getBoundingClientRect().width)-170)
         return Object.fromEntries(paneIds.map(id=>[id,Math.round($(PANES[id].at).getBoundingClientRect().width)]))
       },
       move:(from,by)=>{
         const width=from[id]+Math.round(id==='poseList'?by:-by)
         return {...from,[id]:Math.max(least,Math.min(width,from[id]+room))}
       },
       show:widths=>{paneDrag=widths;sizePanes()},
       save:sizes=>saveSidebar({...state.config.sidebar,widths:{...state.config.sidebar.widths,...sizes}}),
       reset:()=>resetColumns([id])
     })
     edge.classList.add(id)
     edge.setAttribute('aria-label',t('{0}の幅','{0} width',id==='poseList'?t('リスト','List'):t('操作パネル','Controls')))
     $('.pose-work').append(edge)
   }
 }
 export function paint(){
   const root=$('#poseEditor')
   if(!root)return
   if(root===lastRoot&&panesKey!==JSON.stringify(state.config.sidebar.widths))sizePanes()
   if(root===lastRoot){
     paintOutput()
     if(!shown.startsWith(`["${state.config.poseFigure}"`))paintFigure()
     if(shownKey!==state.config.poseHidden.join()){paintShown();draw()}
     return
   }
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
     rig=result.rig!
     build()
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
   remember()
 }
 function remember(){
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
       if(live?.session&&!live.remote&&live.mode!=='emote'&&!current&&state.pose?.session===live.session){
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
   type Drag={id:number;x:number;y:number;depth:number;part?:string;base:PoseView;center:XYZ;yaw:number;tilt:number;pan:boolean;moved:boolean;view?:string;act?:(dx:number,dy:number,fine:boolean)=>void}
   let drag:Drag|undefined
   stage.oncontextmenu=e=>e.preventDefault()
   stage.onpointerdown=e=>{
     const target=e.target as HTMLElement
     if(!e.isPrimary||drag||target.closest('.pose-view,.stick'))return
     const part=e.button===0?target.dataset.joint:undefined
     const from=e.button===0?target.dataset.view:undefined
     const {eye,look:ring,digit:finger}=e.button===0?target.dataset:{} as DOMStringMap,r=stage.getBoundingClientRect()
     const x=e.clientX-r.left-stage.clientLeft,y=e.clientY-r.top-stage.clientTop
     const act=finger?bendDigit(finger):eye?lookAt(+eye):ring?holdRing(ringAt(x,y),x,y)??(()=>{}):undefined
     if(part)selectJoint(part)
     if(eye)selectJoint(!separateEyes?'eyes':+eye?'rightEye':'leftEye')
     drag={act,id:e.pointerId,x:e.clientX,y:e.clientY,depth:0,base:view!,part,center:camera.center,
       yaw:camera.yaw,tilt:camera.tilt,pan:e.button!==0,moved:false,view:from}
     pointed=undefined
     light(part??'')
     stage.setPointerCapture(e.pointerId)
     stage.classList.add('dragging')
     e.preventDefault()
   }
   function change(x:number,y:number,depth:boolean){
     if(!drag)return
     const {part,base,pan}=drag
     const dx=x-drag.x,dy=y-drag.y
     if(drag.act)return drag.act(dx,dy,depth)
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
   // Light the part under the pointer, once per frame at most.
   function point(e:PointerEvent){
     const target=e.target as HTMLElement
     const r=stage.getBoundingClientRect(),x=e.clientX-r.left-stage.clientLeft,y=e.clientY-r.top-stage.clientTop
     markRing(target.dataset.look?ringAt(x,y):'')
     if(target!==stage){
       pointed=undefined
       return light(target.dataset.look?selected:target.dataset.joint??'')
     }
     const queued=!!pointed
     pointed={x,y}
     if(!queued)requestAnimationFrame(()=>{
       const at=pointed
       pointed=undefined
       if(at&&scene&&model&&view)light(scene.pick(model,view,at.x,at.y))
     })
   }
   stage.onpointermove=e=>{
     if(drag?.id===e.pointerId)change(e.clientX,e.clientY,e.shiftKey)
     else if(!drag)point(e)
   }
   stage.onpointerleave=()=>{
     pointed=undefined
     if(!drag){
       light('')
       markRing()
     }
   }
   stage.onlostpointercapture=e=>{
     if(drag?.id!==e.pointerId)return
     // A click on the compass turns to that side. A drag orbits as usual.
     if(drag.view&&!drag.moved)lookFrom(drag.view)
     if(drag.act)releaseRing()
     drag=undefined
     stage.classList.remove('dragging')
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
     const {joint:part,view:from,eye,digit:finger}=(e.target as HTMLElement).dataset
     if(finger&&['ArrowUp','ArrowDown'].includes(e.key)){
       e.preventDefault()
       const name=finger.slice(0,-1),joint=+finger.at(-1)!
       pickDigit(name)
       beginEdit()
       return edit(view!,selected,digitEdit(view!.frame,joint,clamp(digitAt(view!.frame)[joint]+(e.key==='ArrowDown'?1:-1)*(e.shiftKey?1:5),0,100)))
     }
     if(eye&&e.key.startsWith('Arrow')){
       e.preventDefault()
       const value=[...gazeOf()],step=e.shiftKey?.1:1
       const turn=(i:number,by:number)=>{value[+eye+i]=+clamp(value[+eye+i]+by*step,-gazeLimit,gazeLimit).toFixed(1)}
       turn(0,+(e.key==='ArrowDown')-+(e.key==='ArrowUp'))
       turn(1,+(e.key==='ArrowRight')-+(e.key==='ArrowLeft'))
       return moveGaze(value)
     }
     if(from&&(e.key==='Enter'||e.key===' ')){e.preventDefault();lookFrom(from)}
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
     if(field.id==='poseDigit')return pickDigit(field.value)
     if(field.dataset.eyeField||field.id==='gazeDistance')return setEye(field)
     if(!Number.isFinite(field.valueAsNumber))return
     if(!base){base=view!;beginEdit()}
     if(field.dataset.digitRow)return edit(base,selected,digitEdit(base.frame,+field.dataset.digitRow,clamp(field.valueAsNumber,+field.min,+field.max)))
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
   fields.onchange=e=>{
     base=undefined
     // A number past the range counts as its end, so show that.
     const field=e.target as HTMLInputElement
     if(field.type==='number'&&Number.isFinite(field.valueAsNumber))field.value=String(clamp(field.valueAsNumber,+field.min,+field.max))
   }
   fields.addEventListener('focusout',()=>{base=undefined;queueMicrotask(updateFields)})
 }

 function shiftEvents(){
   const rows=$('#poseShift')
   rows.oninput=e=>{
     const field=e.target as HTMLInputElement
     if(!Number.isFinite(field.valueAsNumber)||!model)return
     const max=state.pose.maxShift,next:XYZ=[...shift]
     next[+field.dataset.shift!]=clamp(field.valueAsNumber/(100*scale*model.bind.hips[1]),-max,max)
     setShift(next)
   }
   rows.addEventListener('focusout',()=>queueMicrotask(paintShift))
 }
 function setShift(next:XYZ){
   shift=next
   paintShift()
   sendShift()
 }
 async function sendShift(){
   if(shiftSending)return
   shiftSending=true
   try{
     for(let sent:XYZ|undefined;sent!==shift;){
       sent=shift
       await rpc('poseShift',{value:sent})
     }
   }catch(e){fail(e);shift=state.pose.shift}finally{
     // A state read before this must not bring back the old place.
     shiftSent=performance.now()
     shiftSending=false
   }
 }
 function paintShift(){
   if(!lastRoot||!model)return
   const cm=model.bind.hips[1]*100*scale,max=(state.pose.maxShift*cm).toFixed(1)
   const trackers=state.pose.mode==='trackers',rows=$('#poseShift')
   rows.title=trackers?t('OSCトラッカーでは使えません。','Not available with OSC trackers.')
     :state.pose.avatar&&!state.pose.view?t('視点も動かすには、最新の VRCQ for Unity でアバターを再ビルドします。','To move the viewpoint too, rebuild the avatar with the latest VRCQ for Unity.')
     :t('体と視点の位置。どのポーズでも保たれます。','Position of the body and the viewpoint. It stays the same in every pose.')
   byAction('center').disabled=trackers||!shift.some(Boolean)
   rows.querySelectorAll<HTMLInputElement>('input').forEach(field=>{
     field.disabled=trackers
     field.min='-'+max
     field.max=max
     if(field===document.activeElement&&field.type==='number')return
     field.value=String(+(shift[+field.dataset.shift!]*cm).toFixed(1))
     if(field.type==='range')paintRange(field)
   })
 }

 // Keyframes are immutable snapshots, including the individual fingers.
 function paintTrack(){
   if(!lastRoot)return
   byAction('remove').disabled=!keys.some(k=>k.at_ms===time)
   byAction('key').disabled=keys.length>=500&&byAction('remove').disabled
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
 // Pausing or editing takes a sent clip over at the pose now shown.
 function pause(){
   sentAt=performance.now()
   const taken=current&&sentTo&&view&&state.pose.mode!=='emote'
   current=''
   sentTo=0
   halt()
   pressClip()
   if(taken)solve({frame:view!.frame})
 }
 function halt(){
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
   run(time>=duration?0:time)
 }
 function run(start:number){
   halt()
   const from=performance.now()-start
   byAction('play').innerHTML=icon('pause',16)
   byAction('play').ariaLabel=byAction('play').title=t('一時停止','Pause')
   const tick=(now:number)=>{
     const elapsed=Math.max(0,Math.round((now-from)/10)*10)
     seek(current?elapsed%duration:elapsed)
     if(!current&&time>=duration)pause()
     else playing=requestAnimationFrame(tick)
   }
   playing=requestAnimationFrame(tick)
 }
 // One click plays a list entry here and in VRChat. A second click stops it.
 function pressClip(){
   lastRoot?.querySelectorAll<HTMLButtonElement>('#poseClips [data-action^="pose:clip:"]:not([data-emote])').forEach(b=>
     b.setAttribute('aria-pressed',String(!!current&&b.dataset.action==='pose:clip:'+current)))
   paintEmotes()
 }
 function paintClips(){
   paintedKeys=JSON.stringify(state.config.poseKeys)
   $('#poseClips').innerHTML=PoseClips.list(saved)
   paintFolds()
   pressClip()
 }
 // Without a receiver or trackers, some entries fall back to an emote and the
 // others only play here.
 const bodyOutput=()=>!!state.pose.avatar||!!state.pose.trackers
 const fallback=(id:string)=>!bodyOutput()&&state.pose.emote?PoseClips.EMOTES[id]:undefined
 function paintEmotes(){
   const limited=linked()&&!state.paused&&!bodyOutput()
   lastRoot?.querySelectorAll<HTMLButtonElement>('#poseClips [data-action^="pose:clip:"]:not([data-emote])').forEach(b=>{
     const id=b.dataset.action!.slice(10),label=b.innerText
     b.classList.toggle('local',limited&&!fallback(id))
     b.title=!limited?label:fallback(id)?label+' · VRCEmote '+fallback(id):label+' · '+t('このアバターでは画面内だけ','On screen only with this avatar')
   })
   lastRoot?.querySelectorAll<HTMLButtonElement>('[data-emote]').forEach(b=>{
     const on=b.dataset.action==='pose:clip:'+current||b.dataset.action==='pose:clip:e-'+state.pose.externalEmote
     b.setAttribute('aria-pressed',String(on))
     b.disabled=!state.pose.emote
     b.title=!state.pose.emote?t('書き込み可能なVRCEmoteがありません。','No writable VRCEmote.')
       :on?b.innerText+' · '+t('もう一度押すと止まります。','Press it again to stop.'):b.innerText
   })
 }
 async function refreshSaved(){
   const files=await rpc('poseClips') as string[]
   if(JSON.stringify(files)===JSON.stringify(saved))return
   // Rows are numbered, so keep the playing one pointing at its file.
   const file=current.startsWith('s-')?saved[+current.slice(2)]:''
   saved=files
   if(file)current=files.includes(file)?'s-'+files.indexOf(file):current
   if(lastRoot)paintClips()
 }
 const clipName=(id:string)=>id.startsWith('s-')?saved[+id.slice(2)]:id
 async function loadClip(id:string):Promise<Clip>{
   return await rpc('poseClip',{name:clipName(id)}) as Clip
 }
 // Zoom out for a clip that raises the hands above the head.
 async function frameClip(clip:Clip){
   const step=Math.max(1,Math.ceil(clip.keys.length/8))
   const poses=await Promise.all(clip.keys.filter((_,i)=>i%step===0).map(k=>preview({frame:k.frame})))
   const reach=(v:PoseView)=>Math.max(v.bones.leftHand.p[1],v.bones.rightHand.p[1])
   const top=poses.sort((a,b)=>reach(b)-reach(a))[0]
   if(!top||!model||keys!==clip.keys||reach(top)<model.bind.head[1]+.1)return
   camera.fit(model,top)
   draw()
 }
 function showClip(clip:Clip,position=0){
   if(!clip.keys.length){
     // A held pose leaves the keyframes alone, so it can become one of them.
     halt()
     solve({frame:clip.frame,preset:'fit'})
     return
   }
   frameClip(clip).catch(fail)
   keys=clip.keys
   duration=clip.duration_ms
   time=position
   paintTrack()
   if(keys.length>1)run(position)
   else solve({frame:keys[0].frame})
 }
 // Back on this page, pick up what VRChat is playing.
 async function resume(){
   const live=state.pose
   if(!live.clip||live.remote)return
   const id=live.mode==='emote'||live.clip.startsWith('b-')?live.clip:'s-'+saved.indexOf(live.clip)
   if(id==='s--1')return
   if(!current)remember()
   current=id
   sentTo=live.session!
   pressClip()
   if(live.mode!=='emote'){
     const clip=await loadClip(id)
     if(current===id&&lastRoot)showClip(clip,(live.position??0)%clip.duration_ms)
   }
 }
 async function sendClip(id:string,mode:PoseMode,clip?:Clip){
   outgoing=undefined
   const request={name:clipName(id),generation:state.generation,mode,count,height,keep:sync}
   const live=await rpc('posePlay',mode==='emote'?{...request,emote:PoseClips.EMOTES[id]??+id.slice(2)}
     :{...request,clip:{version:1,frame:clip!.frame,keys:clip!.keys,duration_ms:clip!.duration_ms}}) as PoseOutput
   state.pose=live
   sentTo=live.session!
   sentAt=performance.now()
   current=id
   pressClip()
   paintOutput()
 }
 async function stopClip(){
   // Sync goes on with the pose now shown.
   if(sync&&sentTo&&state.pose.mode!=='emote')return pause()
   current=''
   sentTo=0
   halt()
   pressClip()
   outgoing=undefined
   await send('poseStop')
 }
 const cannotReceive=()=>t('このアバターから体の値を取得できないため、ポーズを反映できません。VRCQ for Unity で Runtime Pose をオンにして、アバターをアップロードし直してください。','VRCQ cannot read the body of this avatar, so it cannot pose it. Turn on Runtime Pose in VRCQ for Unity and upload the avatar again.')
 // Sync keeps VRChat at the pose shown here, across avatar changes too.
 async function startSync(clicked=false){
   const live=state.pose
   if(!sync||live.mode||!view||sending||(!clicked&&(performance.now()-syncAt<1500||dialog().open)))return
   syncAt=performance.now()
   if(!linked()||state.paused){
     if(clicked)toast(t('VRChatに接続すると送信を始めます。','Sending starts once VRChat is connected.'))
     return
   }
   const mode=live.avatar?'avatar':live.trackers?'trackers':undefined
   if(!mode){
     if(clicked)toast(cannotReceive())
     return
   }
   if(mode==='trackers'&&!trackersReady){
     // Trackers need the count and height first. The dialog turns sync on.
     sync=false
     paintOutput()
     return trackerDialog(resumeSync)
   }
   try{
     state.pose=await rpc('poseStart',{generation:state.generation,frame:view.frame,mode,count,height,keep:true}) as PoseOutput
   }catch(error){if(clicked)throw error}
   if(lastRoot)paintOutput()
 }
 const resumeSync=()=>{
   sync=true
   return startSync(true)
 }
 async function toggleSync(){
   if(sync||state.pose.mode)return stopSending()
   sync=true
   paintOutput()
   await startSync(true)
 }
 function stopSending(){
   sync=false
   return stopClip()
 }
 // VRChat has to see an emote return to zero before the next one. A body pose
 // hides the Action layer as it ends, and would hide an emote started right then.
 async function clearForEmote(){
   const running=state.pose.mode==='emote'||state.pose.mode==='avatar'
   if(current)await stopClip()
   if(!running)return
   // With Sync on, the clip stopped but the output did not. Do not restart it in between.
   syncAt=performance.now()
   if(state.pose.mode)await send('poseStop')
   await new Promise(done=>setTimeout(done,200))
 }
 async function playClip(id:string){
   // A state read before this click must not bring back the old clip.
   sentAt=performance.now()
   const emote=id.startsWith('e-')?+id.slice(2):fallback(id)
   if(emote&&state.pose.externalEmote===emote){
     // Reset only the selected emote, even while Sync is sending a body pose.
     return send('poseStop',{generation:state.generation,emote})
   }
   if(id===current)return stopClip()
   if(state.pose.remote)throw new Error(t('MCPからの送信を停止してください。','Stop the pose sent from MCP first.'))
   if(fallback(id)){
     // Show the closest thing here while VRChat plays its own emote.
     const clip=await loadClip(id)
     if(!lastRoot)return
     await clearForEmote()
     if(linked()&&!state.paused)await sendClip(id,'emote')
     showClip(clip)
     return
   }
   if(id.startsWith('e-')){
     await clearForEmote()
     return sendClip(id,'emote')
   }
   const clip=await loadClip(id)
   if(!lastRoot)return
   if(!current)remember()
   current=id
   sentTo=0
   pressClip()
   showClip(clip)
   const available=state.pose
   const mode=available.mode&&available.mode!=='emote'?available.mode:!available.avatar&&trackersReady&&available.trackers?'trackers':'avatar'
   // Explain a preview without sending once, not on every click.
   const inform=(text:string)=>{
     if(!told)toast(text)
     told=true
   }
   if(!linked()||state.paused)return inform(t('プレビューのみ再生中です。VRChatに接続すると送信できます。','Playing the preview only. Connect to VRChat to send it.'))
   if(available[mode])return sendClip(id,mode,clip)
   // Trackers need calibration in the game first, so explain that once.
   if(available.trackers){
     if(asked)return
     asked=true
     return trackerDialog(()=>sendClip(id,'trackers',clip))
   }
   if(available.mode)await send('poseStop')
   toast(cannotReceive())
 }
 function timeline(){
   input('poseName').oninput=()=>{clipTitle=input('poseName').value}
   select('poseFormat').onchange=()=>{clipFormat=select('poseFormat').value}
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
     case 'avatar':return state.pose.shared?t('全身・指（全員に見える）','Body and fingers (global)'):t('全身・指（ローカル）','Body and fingers (local)')
     case 'trackers':return t('OSCトラッカー','OSC trackers')
     case 'emote':return t('既存のエモート','Existing emote')
   }
 }
 export function keepSync(){startSync().catch(fail)}
 function paintOutput(){
   const live=state.pose
   paintLacks()
   paintHeadHint()
   for(const pad of document.querySelectorAll<HTMLButtonElement>('.pose-walk,.pose-look')){
     pad.disabled=!linked()||state.paused||!state.axes.includes(pad.dataset.x!)||!state.axes.includes(pad.dataset.y!)
     pad.toggleAttribute('data-blocked',state.cameraOpen)
     if((pad.disabled||state.cameraOpen)&&pad.classList.contains('down'))releaseStick()
   }
   if(!loading&&revision!==live.rigRevision)refreshRig()
   if(scale!==live.scale){
     scale=live.scale
     updateFields()
   }
   if(!shiftSending&&performance.now()-shiftSent>1200&&shift.some((n,i)=>n!==live.shift[i])){
     shift=live.shift
   }
   paintShift()
   const button=byAction('sync')
   button.classList.toggle('sending',!!live.mode)
   button.setAttribute('aria-pressed',String(sync||!!live.mode))
   button.title=live.mode?(live.remote?'MCP · ':'')+modeName(live.mode)
     :sync?t('送信できるようになると始めます','Starts as soon as it can send'):t('今はこの画面だけの姿勢です。オンにすると、VRChatのアバターも同じ姿勢になります。','Only this page shows the pose now. Turn it on to put your avatar in VRChat in the same pose.')
   // The session can end in VRChat or by itself. Skip a state read before the click.
   if(sentTo&&live.session!==sentTo&&performance.now()-sentAt>1200){
     current=''
     sentTo=0
     halt()
     pressClip()
   }
   // A key pressed in VRChat can start one as well.
   if(live.clip&&!live.remote&&live.session!==sentTo&&performance.now()-sentAt>1200)resume().catch(fail)
   const bound=JSON.stringify(state.config.poseKeys)
   if(bound!==paintedKeys)paintClips()
   paintEmotes()
   byAction('trackers').hidden=!linked()||!live.trackers||live.avatar
 }
 const trackerNote=()=>t('VRでTポーズを選んで送信を開始し、VRChatでFBTを調整します。腰・両足、次に胸、両膝、両肘の順で追加します。頭・手首・指は送信されません。','In VR, select T-pose, start sending and calibrate FBT in VRChat. Start with hips and feet, then add chest, knees and elbows. Head, wrists and fingers are excluded.')
 /** Asks for the count and height. Without anything to start, it only keeps them. */
 function trackerDialog(start?:()=>Promise<unknown>){
   const numbers=[3,4,6,8].map(n=>choice(n,String(n),count)).join('')
   openDialog(`<h2>${t('OSCトラッカー','OSC trackers')}</h2>
     <p>${trackerNote()}</p>
     <div class="row"><label>${t('トラッカー数','Tracker count')} <select id="poseCount">${numbers}</select></label>
       <label>${t('身長','Height')}<span><input id="poseHeight" type="number" value="${Math.round(height*100)}" min="50" max="300" step="1"> cm</span></label></div>
     ${issueLine}
     <div class="row end">${btn('cancel',t('キャンセル','Cancel'),'ghost')}<button class="primary" id="poseStart">${start?t('送信開始','Start sending'):t('保存','Save')}</button></div>`,{
     submit:()=>commitDialog(async()=>{
       count=+select('poseCount').value
       height=+input('poseHeight').value/100
       trackersReady=true
       if(start)return start()
       if(state.pose.mode!=='trackers'||state.pose.remote)return
       // The new values need a new session.
       await stopSending()
       await resumeSync()
     })
   })
 }

 /** The timeline is only there while an animation is being made. */
 function create(on:boolean){
   creating=on
   $('#poseTrack').hidden=!on
 }
 const base64=(file:File)=>new Promise<string>((done,fail)=>{
   const reader=new FileReader()
   reader.onload=()=>done(String(reader.result).split(',')[1]??'')
   reader.onerror=()=>fail(reader.error)
   reader.readAsDataURL(file)
 })
 function files(){
   const field=input('poseFile')
   field.onchange=async()=>{
     const file=field.files?.[0]
     field.value=''
     if(!file)return
     try{
       if(file.size>32*1024*1024)throw new Error(t('ポーズファイルが大きすぎます。','Pose file is too large.'))
       const clip=await rpc('poseImport',{name:file.name,data:await base64(file)}) as Clip
       // The file joins the list and opens here. Only a click or Sync sends it.
       const name=file.name.replace(/\.(pose\.json|json|vrma|fbx|bvh|anim|glb)$/i,'')
       await rpc('poseExport',{clip:{version:1,frame:clip.frame,keys:clip.keys,duration_ms:clip.duration_ms},name})
       await refreshSaved()
       if(!lastRoot)return
       beginEdit()
       create(true)
       clipTitle=input('poseName').value=name
       restore({...clip,duration:clip.duration_ms,time:0})
     }catch(error){fail(error)}
   }
 }
 export async function action(name:string,value:string){
   if(name==='sync')return toggleSync()
   if(name==='trackers')return trackerDialog()
   if(!view)return
   // Snapshot the end of the gesture, including the last in-flight IK
   // sample. Stop and camera controls always respond immediately.
   if(solving&&['undo','redo','key','remove','save','flip','reset','hand'].includes(name)){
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
     case 'hand':{
       beginEdit()
       const [side,shape]=value.split('-')
       const open=shape==='open',peace=shape==='peace'
       return edit(view,side+'Hand',{
         ...Object.fromEntries([...Pose3D.digits,'Spread','SpreadEnd'].map(name=>[side+name,[0,0,0]])),
         [side+'Fingers']:open?[0,0,0]:peace?[85,0,0]:[100,100,100],
         [side+'Grip']:open?[0,0,42]:[100,100,peace?100:0]
       })
     }
     case 'clip':return playClip(value)
     case 'bind':return PoseClips.editKey(clipName(value),saved,()=>{if(lastRoot)paintClips()})
     case 'fit':return fit()
     case 'center':return setShift([0,0,0])
     case 'focus':
       $('#poseShowMenu').hidePopover()
       return fit(jointOf(selected))
     case 'figure':{
       const next=state.config.poseFigure==='doll'?'sticks':'doll'
       return optimistic('config','poseFigure',next,'poseFigure',{value:next})
     }
     case 'show':return toggleShown(value)
     case 'pick':return pickJoint(value)
     case 'play':return play()
     case 'seek':pause();seek(+value);return paintTrack()
     case 'key':case 'remove':
       beginEdit()
       keys=keys.filter(k=>k.at_ms!==time)
       if(name==='key')keys.push({at_ms:time,frame:view.frame})
       keys.sort((a,b)=>a.at_ms-b.at_ms)
       return paintTrack()
     case 'open':
       $('#poseAddMenu').hidePopover()
       return input('poseFile').click()
     case 'new':
       // Start from the pose on screen with an empty timeline.
       $('#poseAddMenu').hidePopover()
       beginEdit()
       clipTitle=input('poseName').value=''
       restore({frame:view.frame,keys:[],duration:3000,time:0})
       create(true)
       return input('poseName').focus()
     case 'save':{
       const path=await rpc('poseExport',{clip:{version:1,frame:view.frame,keys,duration_ms:duration},name:clipTitle,format:clipFormat}) as string
       await refreshSaved()
       if(lastRoot)create(false)
       return toast(path)
     }
     case 'close':
       pause()
       return create(false)
   }
 }
 // The avatar walks with the same keys as in the game while this page is open.
 const WALK:Record<string,string>={KeyW:'MoveForward',KeyA:'MoveLeft',KeyS:'MoveBackward',KeyD:'MoveRight'}
 const steps=new Set<string>()
 function step(code:string,down:boolean){
   if(down===steps.has(code))return
   if(down)steps.add(code)
   else steps.delete(code)
   rpc('button',{name:WALK[code],value:down}).catch(fail)
 }
 const stand=()=>[...steps].forEach(code=>step(code,false))
 document.addEventListener('keydown',e=>{
   if(!lastRoot||!WALK[e.code]||e.ctrlKey||e.altKey||e.metaKey||e.isComposing||flight||dialog().open)return
   if((e.target as Element).closest('textarea,input:not([type=range],[type=checkbox],[type=number])'))return
   if(!linked()||state.paused)return
   e.preventDefault()
   if(!e.repeat)cameraBlocks('Vertical')
   step(e.code,true)
 })
 document.addEventListener('keyup',e=>step(e.code,false))
 // A click inside the page can blur it for a moment.
 let blurred=0
 window.addEventListener('blur',()=>{blurred=window.setTimeout(stand,60)})
 window.addEventListener('focus',()=>clearTimeout(blurred))
 window.addEventListener('pagehide',stand)
 document.addEventListener('keydown',e=>{
   if(!lastRoot||dialog().open||e.isComposing||e.target instanceof HTMLInputElement)return
   if(!e.ctrlKey&&!e.metaKey)return
   const key=e.key.toLowerCase()
   if(!['z','y','s'].includes(key))return
   e.preventDefault()
   if(key==='s'&&!creating)return
   action(key==='s'?'save':key==='z'&&!e.shiftKey?'undo':'redo','').catch(fail)
 })
}
