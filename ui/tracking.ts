// Each column keeps its own input mode and drafts across tab changes.
const numericGroups=new Set<string>()
const trackingValues=new Map<string,string>()
let trackingOpen=false,gazeHeld=false,separateEyes=false
// Keep the compass positions separate from unsent numeric edits.
let centerGaze=[0,0],eachGaze=[0,0,0,0]
let gazeMetres=1,distanceEnabled=true

function trackingControls(){
 const groups=[['axes',t('軸','Axes')],['eyes',t('目線','Eyes')],['trackers',t('トラッカー','Trackers')]]
 const toggle=btn('tracking',icon('chevron',16)+t('軸・目線・トラッカー','Axes, eyes & trackers'),'ghost input-toggle',
   `aria-expanded="${trackingOpen}" aria-controls="input-options"`)
 return `${toggle}<div class="input-options" id="input-options" ${trackingOpen?'':'hidden'}>${groups.map(([id,label])=>{
   const mode=(value:string,text:string,title:string)=>btn('inputMode:'+id+':'+value,text,'ghost',
     `aria-label="${label} · ${title}" title="${title}" aria-pressed="${numericGroups.has(id)===(value==='number')}" aria-controls="input-${id}"`)
   return `<section class="panel input-column">
     <div class="input-heading">
       <h3 id="heading-${id}">${label}</h3>
       <div class="input-modes">
         ${resetButton('inputReset:'+id,label,t('リセット','Reset'),id==='axes'&&!numericGroups.has(id)?'hidden':'')}
         ${mode('drag',icon('compass',16),t('コンパス操作','Compass controls'))}
         ${mode('number','123',t('数値入力','Numeric input'))}
       </div>
     </div>
     <fieldset class="input-fields" id="input-${id}" aria-labelledby="heading-${id}" ${state.paused||!state.config.osc?'disabled':''}>${trackingFields(id)}</fieldset>
   </section>`
 }).join('')}</div>`
}

function toggleTracking(b:HTMLButtonElement){
 trackingOpen=!trackingOpen
 if(!trackingOpen)releaseCompass()
 b.setAttribute('aria-expanded',String(trackingOpen))
 const options=$('#input-options')
 options.hidden=!trackingOpen
 if(trackingOpen)b.scrollIntoView({block:'start'})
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
const inputRoots:Record<string,string>={axes:'/input/',eyes:'/tracking/eye/',trackers:'/tracking/trackers/'}
const setInputs=(id:string)=>[...trackingValues.keys()].filter(path=>path.startsWith(inputRoots[id]))
function paintInputResets(){
 if(gazeHeld&&!state.gaze&&!$('#input-eyes .down'))clearInputs('eyes')
 gazeHeld=state.gaze
 for(const id of Object.keys(inputRoots)){
   const b=$<HTMLButtonElement>(`[data-action="inputReset:${id}"]`)
   // The compass axes return to the center by themselves.
   b.hidden=id==='axes'&&!numericGroups.has(id)
   b.disabled=state.paused||!state.config.osc||!setInputs(id).length&&!(id==='eyes'&&gazeHeld)
 }
}
function clearInputs(id:string){
 setInputs(id).forEach(path=>trackingValues.delete(path))
 if(id==='eyes'){
   centerGaze=[0,0]
   eachGaze=[0,0,0,0]
   gazeMetres=1
   distanceEnabled=true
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
 if(id==='axes'&&!numeric)return compassAxes()
 if(id==='axes')return state.axes.map(name=>{
   const path='/input/'+name
   return `<div class="entry axis-row" title="${path}"><span>${name}</span>
     <input type="number" min="-1" max="1" step="any" required data-path="${path}" value="${esc(trackingValues.get(path)??0)}" aria-label="${name}">
     ${btn('',t('長押し','Hold'),'',`data-hold="axis:${name}" aria-label="${name} · ${t('長押し','Hold')}"`)}</div>`
 }).join('')
 if(id==='eyes'){
   const mode=t('モード','Mode')
   const option=(value:string,label:string)=>btn('gazeMode:'+value,label,'',
     `aria-pressed="${separateEyes===(value==='each')}" aria-controls="gaze-fields"`)
   return `${eyeRow('EyesClosedAmount',['value'],t('まばたき','Blink'),numeric)}
     <div class="gaze-mode">
       <span>${mode}</span>
       <div class="choices" role="group" aria-label="${t('目線','Eyes')} · ${mode}">
         ${option('both',t('両目','Both'))}${option('each',t('片目','Each eye'))}
       </div>
     </div>
     <div id="gaze-fields">${gazeFields()}</div>`
 }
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

function eyeRow(name:string,fields:string[],label:string,numeric:boolean){
 const path=inputRoots.eyes+name
 const control=vectorControl(path,numeric?name:label,fields,numeric)
 if(!numeric&&fields.length>1)return control
 return `<div class="entry eye-row"><span title="${path}">${numeric?name:label}</span>${control}</div>`
}

const centerAddress=()=>distanceEnabled?'CenterPitchYawDist':'CenterPitchYaw'
function gazeFields(){
 const numeric=numericGroups.has('eyes')
 const compass=separateEyes?'LeftRightPitchYaw':centerAddress()
 // The vector addresses set the same gaze in another format, so only numeric input lists them.
 return state.eyes.filter(([name])=>numeric?name!=='EyesClosedAmount'&&name.startsWith('LeftRight')===separateEyes:name===compass)
   .map(([name,fields])=>eyeRow(name,fields,t('両目','Both eyes'),numeric)).join('')
}

function gazeDistanceControl(){
 const label=t('距離を指定','Set distance')
 return `<div class="gaze-distance">
   <label class="row"><input id="gazeDistance" type="checkbox" ${distanceEnabled?'checked':''}>${label}</label>
   <output for="gazeDistanceBar">${shortVal(gazeMetres)} m</output>
   <input id="gazeDistanceBar" type="range" min="0.1" max="${Math.max(5,gazeMetres)}" step="0.01" value="${gazeMetres}"
     aria-label="${label} (m)" ${distanceEnabled?'':'disabled'}>
 </div>`
}

function showGazeFields(){
 const fields=$('#gaze-fields')
 fields.innerHTML=gazeFields()
 fields.querySelectorAll<HTMLInputElement>('input[type=range]').forEach(paintRange)
}

function setGazeDistance(field:HTMLInputElement){
 if(field.type==='checkbox'){
   distanceEnabled=field.checked
   showGazeFields()
   input('gazeDistance').focus({preventScroll:true})
 }else{
   gazeMetres=field.valueAsNumber
   $('.gaze-distance output').textContent=shortVal(gazeMetres)+' m'
 }
 moveVector(inputRoots.eyes+centerAddress(),centerGaze,state.generation)
}

async function setGazeMode(mode:string){
 const separate=mode==='each'
 if(separate===separateEyes||state.paused||!state.config.osc)return
 await rpc('gazeMode',{value:separate,generation:state.generation})
 separateEyes=separate
 if(!$('#gaze-fields'))return
 press('gazeMode',mode)
 showGazeFields()
}

// The dot stays where the eyes look.
const gazeLimit=45
const gazePoint=(pitch:number,yaw:number)=>[yaw,-pitch].map(angle=>Math.max(-1,Math.min(1,angle/gazeLimit))) as [number,number]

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
 // Point the eyes forward at one metre until the user supplies a vector.
 const defaults=fields.map(key=>path.startsWith('/tracking/eye/')&&(key.endsWith('z')||key==='distance')?1:0)
 if(numeric){
   const send=t('送信','Send')
   return `<div class="vector" data-readout="${esc(raw)}">
     <input data-path="${path}" data-count="${count}" aria-label="${label}" title="${path}" placeholder="${defaults.join(',')}" value="${esc(raw)}">
     ${btn('vector',send,'',`aria-label="${label} ${send}"`)}</div>`
 }
 const gaze=fields[0].endsWith('pitch')
 const values=gaze?(count===4?eachGaze:centerGaze):parseVector(raw,count)??defaults
 const blink=Math.max(0,Math.min(1,values[0]))
 if(count===1)return `<div class="vector blink">
   <input type="range" data-path="${path}" min="0" max="1" step="0.01" value="${blink}" aria-label="${label}">
   <output>${Math.round(blink*100)}%</output></div>`
 const rotation=path.endsWith('/rotation')
 const angles=rotation||gaze
 const names=fields.map(key=>key.split('_').pop()!)
 const pair=angles?t('左右でヨー、上下でピッチ','Horizontal yaw, vertical pitch'):t('左右で X、上下で Y','Horizontal X, vertical Y')
 const pad=(start:number,size:number,side='')=>{
   const name=side||label
   const help=t('クリックで一歩ずつ、ドラッグで連続調整','Click to step, drag to adjust')
   const face=rotation?angleFace(values[0],values[1],values[2])
     :gaze?compassFace(compassDot(...gazePoint(values[start],values[start+1]))):compassFace()
   const compass=btn('',face,'ghost compass orbit'+(rotation?' angular':''),`data-plane="${start}" aria-label="${name} ${pair}" title="${pair} · ${help}"`)
   const axes=names.slice(start,start+size).map((axis,i)=>{
     const index=start+i
     const step=rotation?0.5:axis==='yaw'||axis==='pitch'?1:0.01
     const field=name+' '+axis.toUpperCase()
     return `<button type="button" class="ghost component" data-index="${index}" data-step="${step}" value="${values[index]}"
       aria-label="${field}" title="${axisTip(field,values[index])}"><output>${shortVal(values[index])}</output></button>`
   })
   return `<div class="drag-pad">${gaze?`<b title="${path}">${name}</b>`:''}${compass}
     <div class="components">${axes.join(', ')}</div>${gaze&&!side?gazeDistanceControl():''}</div>`
 }
 return `<div class="vector drag-vector" data-path="${path}" data-angles="${angles}" ${gaze?'data-gaze':''}>
   ${count>3?pad(0,count/2,t('左目','Left eye'))+pad(count/2,count/2,t('右目','Right eye')):pad(0,gaze?2:count)}
 </div>`
}

function rememberGaze(path:string,value:number[]){
 if(path.startsWith(inputRoots.eyes+'CenterPitchYaw')){
   centerGaze=value.slice(0,2)
   distanceEnabled=value.length===3
   if(distanceEnabled)gazeMetres=value[2]
 }
 if(path===inputRoots.eyes+'LeftRightPitchYaw')eachGaze=value
}

function moveVector(name:string,axes:number[],generation:number){
 const value=name===inputRoots.eyes+'CenterPitchYawDist'?[...axes,gazeMetres]:axes
 trackingValues.set(name,value.join(','))
 rememberGaze(name,value)
 rpc('direct',{name,value,generation}).catch(fail)
}

async function sendVector(b:HTMLButtonElement){
 const field=b.closest('.vector')!.querySelector('input')!
 const {path,count}=field.dataset
 const value=parseVector(field.value,Number(count))
 if(!value)throw new Error(t('数値を {0} 個入力してください','Expected {0} numeric value(s)',count!))
 await send('direct',{name:path,value},t('送信しました','Sent'))
 rememberGaze(path!,value)
}

function trackingInput(b:HTMLInputElement){
 const name=b.dataset.path!
 trackingValues.set(name,b.value)
 if(b.dataset.count)b.parentElement!.dataset.readout=b.value
 if(b.type==='range'){
   b.nextElementSibling!.textContent=Math.round(b.valueAsNumber*100)+'%'
   rpc('direct',{name,value:[b.valueAsNumber]}).catch(fail)
 }
}

// Measure from the start of the gesture so the first movement never snaps to
// the pointer position. The other eye and the untouched axes keep their values.
function vectorGesture(button:HTMLButtonElement){
 const group=button.closest<HTMLElement>('.drag-vector')!
 const axes=[...group.querySelectorAll<HTMLButtonElement>('.component')]
 const start=axes.map(b=>Number(b.value))
 const {path,angles}=group.dataset,gaze=group.dataset.gaze!==undefined
 const compass=button.closest('.drag-pad')!.querySelector<HTMLButtonElement>('.orbit')!
 const first=Number(compass.dataset.plane)
 const generation=state.generation
 return (dx:number,dy:number,fine:boolean)=>{
   if(!group.isConnected||button.matches(':disabled')||state.paused||!state.config.osc||state.generation!==generation)return
   const value=[...start]
   const adjust=(index:number,delta:number)=>{
     const step=Number(axes[index].dataset.step)*(fine?0.1:1)
     if(!delta)return
     const next=start[index]+delta*step
     const limited=gaze?Math.max(-gazeLimit,Math.min(gazeLimit,next)):next
     value[index]=+limited.toFixed(4)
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
   if(gaze)pointCompass(compass,...gazePoint(value[first],value[first+1]))
   axes.forEach((b,i)=>{
     if(Number(b.value)===value[i])return
     b.value=String(value[i])
     b.title=axisTip(b.getAttribute('aria-label')!,value[i])
     b.querySelector('output')!.textContent=shortVal(value[i])
   })
   moveVector(path!,value,generation)
 }
}

document.addEventListener('pointerdown',e=>{
 const b=(e.target as Element).closest<HTMLButtonElement>('.drag-pad button')
 if(!b||b.matches(':disabled')||!e.isPrimary||e.button!==0)return
 e.preventDefault()
 const move=vectorGesture(b)
 const compass=b.dataset.plane!==undefined
 const gaze=compass&&!!b.closest('[data-gaze]')
 const showPointer=compass&&!gaze&&!b.classList.contains('angular')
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
   // One degree would be too little to see.
   const click=gaze?5:1
   if(compass&&!dragged)move(Math.sign(x)*click,-Math.sign(y)*click,e.shiftKey)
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
