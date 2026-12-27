// Each column keeps its own input mode and drafts across tab changes.
const numericGroups=new Set<string>()
const trackingValues=new Map<string,string>()
let trackingOpen=false,gazeHeld=false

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
 const eyeLabels:Record<string,string>={
   EyesClosedAmount:t('まばたき','Blink'),CenterPitchYaw:t('目線の角度','Gaze angles'),
   CenterPitchYawDist:t('角度と距離','Angles & dist.'),CenterVec:t('目線の方向','Direction'),
   CenterVecFull:t('注視点','Gaze target'),LeftRightPitchYaw:t('左右の角度','Angles per eye'),
   LeftRightVec:t('左右の方向','Direction per eye')
 }
 if(id==='eyes')return state.eyes.map(([name,fields])=>{
   const path='/tracking/eye/'+name
   const label=`<span title="${path}">${numeric?name:eyeLabels[name]??name}</span>`
   return `<div class="entry eye-row">${label}${vectorControl(path,name,fields,numeric)}</div>`
 }).join('')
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
 const values=parseVector(raw,count)??defaults
 const blink=Math.max(0,Math.min(1,values[0]))
 if(count===1)return `<div class="vector blink">
   <input type="range" data-path="${path}" min="0" max="1" step="0.01" value="${blink}" aria-label="${label}">
   <output>${Math.round(blink*100)}%</output></div>`
 const rotation=path.endsWith('/rotation')
 const angles=rotation||fields[0].endsWith('pitch')
 const names=fields.map(key=>key.split('_').pop()!)
 const pair=angles?t('左右でヨー、上下でピッチ','Horizontal yaw, vertical pitch'):t('左右で X、上下で Y','Horizontal X, vertical Y')
 const pad=(start:number,size:number,side='')=>{
   const name=side?label+' '+side:label
   const help=t('クリックで一歩ずつ、ドラッグで連続調整','Click to step, drag to adjust')
   const face=angles?angleFace(values[start],values[start+1],rotation?values[start+2]:0):compassFace
   const compass=btn('',face,'ghost compass orbit'+(angles?' angular':''),`data-plane="${start}" aria-label="${name} ${pair}" title="${pair} · ${help}"`)
   const axes=names.slice(start,start+size).map((axis,i)=>{
     const index=start+i
     const step=rotation||axis==='yaw'||axis==='pitch'?0.5:0.01
     const field=name+' '+axis.toUpperCase()
     return `<button type="button" class="ghost component" data-index="${index}" data-step="${step}" value="${values[index]}"
       aria-label="${field}" title="${axisTip(field,values[index])}"><output>${shortVal(values[index])}</output></button>`
   }).join(', ')
   return `<div class="drag-pad">${side?`<b>${side}</b>`:''}${compass}
     <div class="components">${axes}</div></div>`
 }
 return `<div class="vector drag-vector" data-path="${path}" data-angles="${angles}">
   ${count>3?pad(0,count/2,t('左','L'))+pad(count/2,count/2,t('右','R')):pad(0,count)}
 </div>`
}

function sendVector(b:HTMLButtonElement){
 const field=b.closest('.vector')!.querySelector('input')!
 const {path,count}=field.dataset
 const value=parseVector(field.value,Number(count))
 if(!value)throw new Error(t('数値を {0} 個入力してください','Expected {0} numeric value(s)',count!))
 return send('direct',{name:path,value},t('送信しました','Sent'))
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
 const {path,angles}=group.dataset
 const compass=button.closest('.drag-pad')!.querySelector<HTMLButtonElement>('.orbit')!
 const first=Number(compass.dataset.plane)
 const generation=state.generation
 return (dx:number,dy:number,fine:boolean)=>{
   if(!group.isConnected||button.matches(':disabled')||state.paused||!state.config.osc||state.generation!==generation)return
   const value=[...start]
   const adjust=(index:number,delta:number)=>{
     const step=Number(axes[index].dataset.step)*(fine?0.1:1)
     if(delta)value[index]=+(start[index]+delta*step).toFixed(4)
   }
   if(button.dataset.index!==undefined)adjust(Number(button.dataset.index),dx)
   else{
     adjust(first,angles==='true'?dy:dx)
     adjust(first+1,angles==='true'?dx:-dy)
   }
   if(value.every((v,i)=>v===Number(axes[i].value)))return
   if(angles==='true')compass.innerHTML=angleFace(value[first],value[first+1],path!.endsWith('/rotation')?value[first+2]:0)
   axes.forEach((b,i)=>{
     if(Number(b.value)===value[i])return
     b.value=String(value[i])
     b.title=axisTip(b.getAttribute('aria-label')!,value[i])
     b.querySelector('output')!.textContent=shortVal(value[i])
   })
   trackingValues.set(path!,value.join(','))
   rpc('direct',{name:path,value,generation}).catch(fail)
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
