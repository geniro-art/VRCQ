'use strict'
// Screen directions are shared by momentary input axes and relative tracking.
// Keep the dot and the pointer in the same coordinate system. Up is positive.
const compassFace=`<svg aria-hidden="true" viewBox="0 0 64 64" fill="none">
 <path class="cross" d="M7 32h50M32 7v50"/>
 <path class="directions" d="m27 11 5-5 5 5M27 53l5 5 5-5M11 27l-5 5 5 5M53 27l5 5-5 5"/>
 <circle class="cursor" cx="32" cy="32" r="5"/>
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

function compassPoint(b:HTMLButtonElement,e:PointerEvent){
 const r=b.getBoundingClientRect()
 const x=(e.clientX-r.left)/r.width*2-1,y=1-(e.clientY-r.top)/r.height*2
 // Leave a centre dead zone and forgiving horizontal and vertical lanes.
 const axis=(a:number,other:number)=>Math.abs(a)<Math.max(.13,Math.abs(other)*.22)?0:
   Math.sign(a)*Math.min(1,Math.round(Math.abs(a)*125)/100)
 return [axis(x,y),axis(y,x)]
}

function pointCompass(b:HTMLButtonElement,x:number,y:number){
 if(b.classList.contains('angular')){
   // Stick inputs are speeds, so show deflection only while held.
   b.innerHTML=angleFace(-y*40,x*40)
   return
 }
 const scale=20/Math.max(1,Math.hypot(x,y))
 const dot=b.querySelector('.cursor')!
 dot.setAttribute('cx',String(32+x*scale))
 dot.setAttribute('cy',String(32-y*scale))
}

function compassAxes(){
 const pads=[
   ['Horizontal','Vertical',t('移動','Move'),t('左右・前後','Strafe / Walk')],
   ['LookHorizontal','LookVertical',t('視点','Look'),t('左右・上下','Turn / Tilt')],
   ['SpinHoldLR','SpinHoldUD',t('物を回す','Rotate'),t('左右・上下','Turn / Tilt')],
   ['SpinHoldCwCcw','MoveHoldFB',t('物を動かす','Object'),t('ひねり・前後','Roll / Depth')]
 ]
 const paired=new Set<string>()
 const buttons=pads.map(([x,y,label,axes])=>{
   if(!state.axes.includes(x)||!state.axes.includes(y))return ''
   paired.add(x)
   paired.add(y)
   const angular=x==='LookHorizontal'||x==='SpinHoldLR'
   const tip=label+' · '+axes+'\n↔ '+x+'\n↕ '+y+'\n'+t('押したまま動かす · Shift で微調整','Hold and move · Shift for fine control')
   return `<div class="compass-control"><span>${label}</span>
     ${btn('',angular?angleFace():compassFace,'ghost compass stick'+(angular?' angular':''),`data-x="${x}" data-y="${y}" aria-label="${label} · ${axes}" title="${tip}"`)}
   </div>`
 }).join('')
 const triggers=state.axes.filter(name=>!paired.has(name)).map(name=>{
   const label=name==='UseAxisRight'?t('使う（右手）','Use (right)'):name==='GrabAxisRight'?t('掴む（右手）','Grab (right)'):name
   return `<div class="entry axis-row" title="/input/${name}"><span>${label}</span>
     −1<input type="range" min="-1" max="1" value="0" step="0.01" data-axis="${name}" aria-label="${name}">1</div>`
 }).join('')
 return `<div class="compass-grid">${buttons}</div>${triggers}`
}

// Never leave a held movement behind when the view, input mode or focus changes.
let releaseCompass=()=>{}
function holdCompass(button:HTMLButtonElement){
 releaseCompass()
 const names=[button.dataset.x!,button.dataset.y!]
 const previous=[0,0],generation=state.generation
 function update(x:number,y:number){
   pointCompass(button,x,y)
   const values=[x,y]
   values.forEach((value,i)=>{
     if(previous[i]===value)return
     previous[i]=value
     rpc('axis',{name:names[i],value}).catch(fail)
   })
 }
 button.classList.add('down')
 releaseCompass=()=>{
   releaseCompass=()=>{}
   button.onpointermove=button.onlostpointercapture=button.onpointercancel=button.onpointerup=null
   button.onblur=button.onkeyup=button.onkeydown=null
   button.classList.remove('down')
   update(0,0)
 }
 return (x:number,y:number,fine:boolean)=>{
   if(!button.isConnected||button.matches(':disabled')||state.paused||!state.config.osc||state.generation!==generation){
     releaseCompass()
     return
   }
   update(fine?x/10:x,fine?y/10:y)
 }
}

document.addEventListener('pointerdown',e=>{
 const b=(e.target as Element).closest<HTMLButtonElement>('.stick')
 if(!b||b.matches(':disabled')||!e.isPrimary||e.button!==0)return
 e.preventDefault()
 b.setPointerCapture(e.pointerId)
 const move=holdCompass(b)
 b.onpointermove=p=>{
   if(p.pointerId!==e.pointerId)return
   const [x,y]=compassPoint(b,p)
   move(x,y,p.shiftKey)
 }
 b.onlostpointercapture=b.onpointercancel=b.onpointerup=releaseCompass
 b.onpointermove(e)
})

document.addEventListener('keydown',e=>{
 const b=e.target
 if(!(b instanceof HTMLButtonElement)||!b.matches('.stick:enabled')||b.onkeydown||e.repeat||!e.key.startsWith('Arrow'))return
 const move=holdCompass(b),keys=new Set<string>()
 const onKey=(event:KeyboardEvent)=>{
   if(!event.key.startsWith('Arrow'))return
   event.preventDefault()
   if(event.type==='keydown')keys.add(event.key)
   else keys.delete(event.key)
   if(!keys.size)return releaseCompass()
   move(+keys.has('ArrowRight')-+keys.has('ArrowLeft'),+keys.has('ArrowUp')-+keys.has('ArrowDown'),event.shiftKey)
 }
 b.onkeydown=b.onkeyup=onKey
 b.onblur=releaseCompass
 onKey(e)
})
window.addEventListener('blur',()=>releaseCompass())
