// Each column keeps its own input mode and drafts across tab changes.
const numericGroups=new Set<string>()
const trackingValues=new Map<string,string>()
// The Pose page sets the eyes. Both eyes together and each eye keep their own values.
let gazeHeld=false,separateEyes=false
let centerGaze=[0,0],centerLid=0,eachGaze=[0,0,0,0],eachLids=[0,0]
let gazeMetres=1,distanceEnabled=true

function inputColumns(ids:string[]){
 const labels:Record<string,string>={trackers:t('トラッカー','Trackers')}
 return ids.map(id=>{
   const label=labels[id]
   const mode=(value:string,text:string,title:string)=>btn('inputMode:'+id+':'+value,text,'ghost',
     `aria-label="${label} · ${title}" title="${title}" aria-pressed="${numericGroups.has(id)===(value==='number')}" aria-controls="input-${id}"`)
   return `<section class="panel input-column" data-fold="${id}">
     <div class="input-heading" data-fold-head>
       ${foldTitle(id,label,'',`id="heading-${id}"`)}
       <div class="input-modes">
         ${resetButton('inputReset:'+id,label,t('リセット','Reset'))}
         ${mode('drag',icon('compass',16),t('コンパス操作','Compass controls'))}
         ${mode('number','123',t('数値入力','Numeric input'))}
       </div>
     </div>
     <fieldset class="input-fields" id="input-${id}" aria-labelledby="heading-${id}" ${state.paused||!state.config.osc?'disabled':''}>${trackingFields(id)}</fieldset>
   </section>`
 }).join('')
}

function setInputMode(id:string,mode:string,b:HTMLButtonElement){
 if(b.getAttribute('aria-pressed')==='true')return
 releaseCompass()
 if(mode==='number')numericGroups.add(id)
 else numericGroups.delete(id)
 b.parentElement!.querySelectorAll('[aria-pressed]').forEach(el=>el.setAttribute('aria-pressed',String(el===b)))
 showFields(id)
 paintInputResets()
}
function showFields(id:string){
 const fields=$('#input-'+id)
 fields.innerHTML=trackingFields(id)
 fields.querySelectorAll<HTMLInputElement>('input[type=range]').forEach(paintRange)
}

// Eye values stay set until this, a pause, or an avatar change. Show the
// neutral values as soon as they no longer apply.
const inputRoots:Record<string,string>={eyes:'/tracking/eye/',trackers:'/tracking/trackers/'}
const setInputs=(id:string)=>[...trackingValues.keys()].filter(path=>path.startsWith(inputRoots[id]))
function paintInputResets(){
 if(gazeHeld&&!state.gaze&&!pressed&&!$('#poseStage.dragging'))clearInputs('eyes')
 gazeHeld=state.gaze
 for(const id of Object.keys(inputRoots)){
   const b=$<HTMLButtonElement>(`[data-action="inputReset:${id}"]`)
   if(!b)continue
   b.disabled=state.paused||!state.config.osc||!(id==='eyes'?gazeHeld||gazeSet():setInputs(id).length)
 }
}
const gazeSet=()=>[...centerGaze,centerLid,...eachGaze,...eachLids].some(Boolean)||gazeMetres!==1||!distanceEnabled
function clearInputs(id:string){
 setInputs(id).forEach(path=>trackingValues.delete(path))
 if(id==='eyes'){
   centerGaze=[0,0]
   centerLid=0
   eachGaze=[0,0,0,0]
   eachLids=[0,0]
   gazeMetres=1
   distanceEnabled=true
   return PoseEditor.paintGaze()
 }
 showFields(id)
}
// A tracker at zero would pull the body to the floor, so only the eyes get a
// neutral value. VRChat drops a tracker ten seconds after its last message.
async function resetInputs(id:string){
 releaseCompass()
 clearInputs(id)
 if(id==='eyes'){
   gazeHeld=false
   await send('gazeReset')
 }
}

function trackingFields(id:string){
 const numeric=numericGroups.has(id)
 const position=t('位置 (m)','Position (m)'),rotation=t('回転 (°)','Rotation (°)')
 return `<table class="trackers">
   <thead><tr><th scope="col">ID</th><th scope="col">${position}</th><th scope="col">${rotation}</th></tr></thead>
   <tbody>${state.trackers.map(n=>{
     const row=n==='head'?t('頭','Head'):n
     const label=n==='head'?row:t('トラッカー {0}','Tracker {0}',n)
     const cell=(coord:string,title:string)=>vectorControl('/tracking/trackers/'+n+'/'+coord,label+' '+title,['x','y','z'],numeric)
     return `<tr><th scope="row">${row}</th><td>${cell('position',position)}</td><td>${cell('rotation',rotation)}</td></tr>`
   }).join('')}</tbody>
 </table>`
}

// VRChat's face tracking input has separate values for each eye and eyelid.
const facePath='/tracking/face/v1'
const centerAddress=()=>distanceEnabled?'CenterPitchYawDist':'CenterPitchYaw'
// Selecting the eyes in the joint list decides which input they use. The engine
// restores what it last sent there, and nothing if the eyes were never moved.
function setGazeMode(separate:boolean){
 if(separate===separateEyes)return
 separateEyes=separate
 if(!state.paused&&linked())rpc('gazeMode',{value:separate,generation:state.generation}).catch(fail)
}

const gazeLimit=45
const gazePath=()=>separateEyes?facePath:inputRoots.eyes+centerAddress()

function parseVector(raw:string,count:number){
 const values=raw.trim().split(/[\s,]+/)
 if(values.length===count&&values.every(x=>x&&Number.isFinite(+x)))return values.map(Number)
}

function axisTip(label:string,value:number){
 return label+' = '+value+' · '+t('左右にドラッグ。Shift で微調整','Drag horizontally. Hold Shift for fine control')
}

function vectorControl(path:string,label:string,fields:string[],numeric:boolean){
 const raw=trackingValues.get(path)??''
 const count=fields.length
 const defaults=fields.map(()=>0)
 if(numeric){
   const send=t('送信','Send')
   return `<div class="vector" data-readout="${esc(raw)}">
     <input data-path="${path}" data-count="${count}" aria-label="${label}" title="${path}" placeholder="${defaults.join(',')}" value="${esc(raw)}">
     ${btn('vector',send,'',`aria-label="${label} ${send}"`)}</div>`
 }
 const values=parseVector(raw,count)??defaults
 const rotation=path.endsWith('/rotation')
 const pair=rotation?t('左右でヨー、上下でピッチ','Horizontal yaw, vertical pitch'):t('左右で X、上下で Y','Horizontal X, vertical Y')
   const help=t('クリックで一歩ずつ、ドラッグで連続調整','Click to step, drag to adjust')
   const face=rotation?angleFace(values[0],values[1],values[2]):compassFace()
   const compass=btn('',face,'ghost compass orbit'+(rotation?' angular':''),`data-plane="0" aria-label="${label} ${pair}" title="${pair} · ${help}"`)
   const axes=fields.map((axis,index)=>{
     const step=rotation?0.5:0.01
     const field=label+' '+axis.toUpperCase()
     return `<button type="button" class="ghost component" data-index="${index}" data-step="${step}" value="${values[index]}"
       aria-label="${field}" title="${axisTip(field,values[index])}"><output>${shortVal(values[index])}</output></button>`
   })
 return `<div class="vector drag-vector" data-path="${path}" data-angles="${rotation}">
   <div class="drag-pad">${compass}<div class="components">${axes.join(', ')}</div></div>
 </div>`
}

function showComponents(axes:HTMLButtonElement[],value:number[]){
 axes.forEach((b,i)=>{
   if(Number(b.value)===value[i])return
   b.value=String(value[i])
   b.title=axisTip(b.getAttribute('aria-label')!,value[i])
   b.querySelector('output')!.textContent=shortVal(value[i])
 })
}
function moveVector(name:string,value:number[],generation:number){
 trackingValues.set(name,value.join(','))
 rpc('direct',{name,value,generation}).catch(fail)
}
/** Keeps and sends a gaze: pitch and yaw for both eyes, or for the left and then the right. */
function moveGaze(angles:number[]){
 if(separateEyes)eachGaze=angles
 else centerGaze=angles
 const value=separateEyes?[...angles,...eachLids]:distanceEnabled?[...angles,gazeMetres]:angles
 PoseEditor.paintGaze()
 rpc('direct',{name:gazePath(),value,generation:state.generation}).catch(fail)
}

async function sendVector(b:HTMLButtonElement){
 const field=b.closest('.vector')!.querySelector('input')!
 const {path,count}=field.dataset
 const value=parseVector(field.value,Number(count))
 if(!value)throw new Error(t('数値を {0} 個入力してください','Expected {0} numeric value(s)',count!))
 await send('direct',{name:path,value},t('送信しました','Sent'))
}

function trackingInput(b:HTMLInputElement){
 trackingValues.set(b.dataset.path!,b.value)
 if(b.dataset.count)b.parentElement!.dataset.readout=b.value
}

// Measure from the start of the gesture so the first movement never snaps to
// the pointer position. The other eye and the untouched axes keep their values.
function vectorGesture(button:HTMLButtonElement){
 const group=button.closest<HTMLElement>('.drag-vector')!
 const axes=[...group.querySelectorAll<HTMLButtonElement>('.component')]
 const start=axes.map(b=>Number(b.value))
 const {path,angles}=group.dataset
 const compass=button.closest('.drag-pad')!.querySelector<HTMLButtonElement>('.orbit')!
 const first=Number(compass.dataset.plane)
 const generation=state.generation
 return (dx:number,dy:number,fine:boolean)=>{
   if(!group.isConnected||button.matches(':disabled')||state.paused||!state.config.osc||state.generation!==generation)return
   const value=[...start]
   const adjust=(index:number,delta:number)=>{
     const step=Number(axes[index].dataset.step)*(fine?0.1:1)
     if(!delta)return
     value[index]=+(start[index]+delta*step).toFixed(4)
   }
   if(button.dataset.index!==undefined)adjust(Number(button.dataset.index),dx)
   else{
     // A nearly straight drag leaves the other axis alone.
     const x=Math.abs(dx)<Math.abs(dy)*.22?0:dx,y=Math.abs(dy)<Math.abs(dx)*.22?0:dy
     adjust(first,angles==='true'?y:x)
     adjust(first+1,angles==='true'?x:-y)
   }
   if(value.every((v,i)=>v===Number(axes[i].value)))return
   if(path!.endsWith('/rotation'))compass.innerHTML=angleFace(value[0],value[1],value[2])
   showComponents(axes,value)
   moveVector(path!,value,generation)
 }
}

document.addEventListener('pointerdown',e=>{
 const b=(e.target as Element).closest<HTMLButtonElement>('.drag-pad button')
 if(!b||b.matches(':disabled')||!e.isPrimary||e.button!==0)return
 e.preventDefault()
 const move=vectorGesture(b)
 const compass=b.dataset.plane!==undefined
 const showPointer=compass&&!b.classList.contains('angular')
 let dragged=false
 b.setPointerCapture(e.pointerId)
 b.classList.add('down')
 b.onpointermove=p=>{
   if(p.pointerId!==e.pointerId)return
   const dx=p.clientX-e.clientX,dy=p.clientY-e.clientY
   if(compass&&!dragged&&Math.hypot(dx,dy)<3)return
   dragged=true
   if(showPointer)pointCompass(b,dx,-dy)
   move(dx,dy,e.shiftKey)
 }
 const [x,y]=compass?compassPoint(b,e):[0,0]
 if(showPointer)pointCompass(b,x,y)
 const finish=()=>{
   if(showPointer)pointCompass(b,0,0)
   b.onpointermove=b.onlostpointercapture=b.onpointercancel=b.onpointerup=null
   b.classList.remove('down')
   window.removeEventListener('blur',finish)
 }
 b.onlostpointercapture=b.onpointercancel=finish
 b.onpointerup=()=>{
   if(compass&&!dragged)move(Math.sign(x),-Math.sign(y),e.shiftKey)
   finish()
 }
 window.addEventListener('blur',finish)
})

document.addEventListener('keydown',e=>{
 const b=e.target
 if(!(b instanceof HTMLButtonElement)||!b.matches('.drag-pad button'))return
 const horizontal=Number(e.key==='ArrowRight')-Number(e.key==='ArrowLeft')
 const vertical=Number(e.key==='ArrowDown')-Number(e.key==='ArrowUp')
 if(!horizontal&&!vertical)return
 e.preventDefault()
 vectorGesture(b)(b.dataset.index!==undefined?horizontal-vertical:horizontal,vertical,e.shiftKey)
})
