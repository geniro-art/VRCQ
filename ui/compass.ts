// Screen directions are shared by momentary input axes and relative tracking.
// Keep the dot and the pointer in the same coordinate system. Up is positive.
function compassDot(x:number,y:number):[number,number]{
 const scale=20/Math.max(1,Math.hypot(x,y))
 return [32+x*scale,32-y*scale]
}
const compassFace=([cx,cy]=[32,32])=>`<svg aria-hidden="true" viewBox="0 0 64 64" fill="none">
 <path class="cross" d="M7 32h50M32 7v50"/>
 <path class="directions" d="m27 11 5-5 5 5M27 53l5 5 5-5M11 27l-5 5 5 5M53 27l5 5-5 5"/>
 <circle class="cursor" cx="${cx}" cy="${cy}" r="5"/>
</svg>`

// Rotate the three unit vectors in VRChat's Z, X, Y Euler order, then
// project from the positive octant. Keep the letters upright as the axes turn.
function angleFace(pitch=0,yaw=0,roll=0){
 const radians=Math.PI/180
 const cx=Math.cos(pitch*radians),sx=Math.sin(pitch*radians)
 const cy=Math.cos(yaw*radians),sy=Math.sin(yaw*radians)
 const cz=Math.cos(roll*radians),sz=Math.sin(roll*radians)
 const axes=[[cz,sz,0],[-sz,cz,0],[0,0,1]].map(([a,b,c],i)=>{
   const y=b*cx-c*sx,z1=b*sx+c*cx
   const x=a*cy+z1*sy,z=z1*cy-a*sy
   const u=22*(x-z)/Math.SQRT2,v=22*(x+z-2*y)/Math.sqrt(6)
   return {axis:'XYZ'[i],u,v,depth:x+y+z}
 }).sort((a,b)=>a.depth-b.depth)
 const spokes=axes.map(({axis,u,v})=>`<line class="axis-${axis}" x1="${-u*.8}" y1="${-v*.8}" x2="${u}" y2="${v}"/>`).join('')
 const labels=axes.map(({axis,u,v})=>`<g class="axis-${axis}">
   <circle cx="${u}" cy="${v}" r="7.5"/>
   <text x="${u}" y="${v}" dy=".35em">${axis}</text>
 </g>`).join('')
 return `<svg class="orientation" viewBox="-32 -32 64 64" aria-hidden="true">
   ${spokes}<circle r="3" fill="currentColor"/>${labels}
 </svg>`
}

// Where the pointer is on a pad, from -1 to 1 inside it.
// The held object is small, so a pull reaches past it.
function padPoint(b:HTMLButtonElement,e:PointerEvent){
 const r=b.getBoundingClientRect(),half=b.offsetWidth/2*(b.matches('.pose-held')?4:1)
 // The bounds already include the pad's translation. Transform the offset
 // as a vector so only rotation and scale are undone.
 const at=new DOMMatrix(getComputedStyle(b).transform).inverse().transformPoint({x:e.clientX-r.left-r.width/2,y:e.clientY-r.top-r.height/2,w:0})
 return [at.x/half,-at.y/half]
}
// The distance sets the pace. Near an axis, go straight.
function pacePoint(b:HTMLButtonElement,e:PointerEvent):[number,number,boolean]{
 const walking=b.matches('.pose-walk'),[x,y]=padPoint(b,e),far=Math.hypot(x,y),[from,to]=walking?WALK_ZONE:LOOK_ZONE
 if(far<from)return [0,0,false]
 const pace=Math.min(1,SLOWEST+(far-from)/(to-from)*(1-SLOWEST))
 const straight=(a:number,other:number)=>Math.abs(a)<Math.abs(other)*.22?0:a
 const u=straight(x,y),v=straight(y,x),length=Math.hypot(u,v)
 return [+(u/length*pace).toFixed(2),+(v/length*pace).toFixed(2),walking&&far>to]
}
function compassPoint(b:HTMLButtonElement,e:PointerEvent){
 const [x,y]=padPoint(b,e)
 // Leave a centre dead zone and forgiving horizontal and vertical lanes.
 const axis=(a:number,other:number)=>Math.abs(a)<Math.max(.13,Math.abs(other)*.22)?0:
   Math.sign(a)*Math.min(1,Math.round(Math.abs(a)*125)/100)
 return [axis(x,y),axis(y,x)]
}

function pointCompass(b:HTMLButtonElement,x:number,y:number,run=false){
 b.dispatchEvent(new CustomEvent('pull',{detail:{x,y,run}}))
 const [cx,cy]=compassDot(x,y),dot=b.querySelector('.cursor')
 if(!dot)return
 dot.setAttribute('cx',String(cx))
 dot.setAttribute('cy',String(cy))
}

function axisPad(x:string,y:string,label:string,axes:string,style:string,face='',note=''){
 const tip=label+' · '+axes+'\n↔ '+x+'\n↕ '+y+'\n'+t('押したまま動かす · Shift で微調整','Hold and move · Shift for fine control')+note
 return btn('',face,style+' stick',`data-x="${x}" data-y="${y}" aria-label="${label} · ${axes}" title="${tip}"`)
}
/** Turns the view in VRChat. It lies around the head and faces the screen, so it
* stays aligned with the first-person view as the preview orbits. */
const lookPad=()=>axisPad('LookHorizontal','LookVertical','VRChat · '+t('視点','Look'),t('左右・上下','Turn / Tilt'),'ghost pose-look')
// Shares of the radius: nothing happens inside the first, and past the second you run.
const WALK_ZONE=[.16,.66] as const,SLOWEST=.2
// Only the band around the head takes the pointer. Pull past it to turn faster.
const LOOK_ZONE=[.3,1.3] as const,RIM=.84
/** Walks in VRChat. It lies on the floor of the Pose page, not in the panel. */
const walkPad=()=>axisPad('Horizontal','Vertical',t('移動','Move'),t('左右・前後','Strafe / Walk'),'ghost pose-walk','',
 '\n'+t('中心の近くはゆっくり、外側の帯は走る','Slow near the center, run on the outer band'))
/** Moves what a hand holds. It stands for the object, past the fingertips. */
const heldPad=()=>axisPad('SpinHoldCwCcw','MoveHoldFB',t('持っている物を動かす','Move the held object'),t('ひねり・前後','Roll / Depth'),'ghost pose-held')

// VRChat ignores the lower half of the look axes. Spread a pull over the rest.
const axisInput=(name:string,value:number)=>
 name.startsWith('Look')&&value?+(Math.sign(value)*(.5+Math.abs(value)/2)).toFixed(3):value
/** VRChat neither walks nor turns while its camera is open. Says so and returns true. */
function cameraBlocks(name:string){
 if(!state.cameraOpen||!/^(Look)?(Horizontal|Vertical)$/.test(name))return false
 toast(name.startsWith('Look')?t('VRChatのカメラを開いている間は視点を動かせません。カメラを閉じてください。','You cannot turn the view while the VRChat camera is open. Close the camera first.')
   :t('VRChatのカメラを開いている間は歩けません。カメラを閉じてください。','You cannot walk while the VRChat camera is open. Close the camera first.'))
 return true
}
// A keyboard look can stay held while the pointer edits a joint.
let releaseStick=()=>{},releaseRing=()=>{}
function releaseCompass(){
 releaseStick()
 releaseRing()
}
function holdCompass(button:HTMLButtonElement){
 releaseStick()
 const names=[button.dataset.x!,button.dataset.y!]
 if(cameraBlocks(names[0]))return
 const previous=[0,0],generation=state.generation
 let running=false
 function update(x:number,y:number,run=false){
   pointCompass(button,x,y,run)
   if(run!==running){
     running=run
     rpc('button',{name:'Run',value:run}).catch(fail)
   }
   const values=[x,y]
   values.forEach((value,i)=>{
     if(previous[i]===value)return
     previous[i]=value
     rpc('axis',{name:names[i],value:axisInput(names[i],value)}).catch(fail)
   })
 }
 button.classList.add('down')
 releaseStick=()=>{
   releaseStick=()=>{}
   button.onpointermove=button.onlostpointercapture=button.onpointercancel=button.onpointerup=null
   button.onblur=button.onkeyup=button.onkeydown=null
   button.classList.remove('down')
   update(0,0)
 }
 return (x:number,y:number,fine:boolean,run=false)=>{
   if(!button.isConnected||button.matches(':disabled')||state.paused||!state.config.osc||state.generation!==generation){
     releaseStick()
     return
   }
   update(fine?x/10:x,fine?y/10:y,run&&!fine)
 }
}

document.addEventListener('pointerdown',e=>{
 const b=(e.target as Element).closest<HTMLButtonElement>('.stick')
 if(!b||b.matches(':disabled')||!e.isPrimary||e.button!==0)return
 e.preventDefault()
 const move=holdCompass(b)
 if(!move)return
 b.setPointerCapture(e.pointerId)
 b.onpointermove=p=>{
   if(p.pointerId!==e.pointerId)return
   const [x,y,run]=b.matches('.pose-walk,.pose-look')?pacePoint(b,p):[...compassPoint(b,p),false] as [number,number,boolean]
   move(x,y,p.shiftKey,run)
 }
 b.onlostpointercapture=b.onpointercancel=b.onpointerup=releaseStick
 b.onpointermove(e)
})

document.addEventListener('keydown',e=>{
 const b=e.target
 if(!(b instanceof HTMLButtonElement)||!b.matches('.stick:enabled')||b.onkeydown||e.repeat||!e.key.startsWith('Arrow'))return
 e.preventDefault()
 const move=holdCompass(b),keys=new Set<string>()
 if(!move)return
 const onKey=(event:KeyboardEvent)=>{
   if(!event.key.startsWith('Arrow'))return
   event.preventDefault()
   if(event.type==='keydown')keys.add(event.key)
   else keys.delete(event.key)
   if(!keys.size)return releaseStick()
   move(+keys.has('ArrowRight')-+keys.has('ArrowLeft'),+keys.has('ArrowUp')-+keys.has('ArrowDown'),event.shiftKey)
 }
 b.onkeydown=b.onkeyup=onKey
 b.onblur=releaseStick
 onKey(e)
})
window.addEventListener('blur',()=>releaseCompass())
