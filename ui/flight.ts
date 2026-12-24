'use strict'

// The engine owns Flying and the OSC axes. The view sends a heartbeat only
// while the user has explicitly focused an active camera preview.
interface CameraFlight {
 image:HTMLImageElement
 generation:number
 keys:Set<string>
 dx:number
 dy:number
 ready:boolean
 timer?:number
}
let flight:CameraFlight|null=null
function flightAvailable(image:HTMLImageElement){
 return !image.hidden&&isCamera(tab)&&!document.hidden&&!cameraOffline()&&state.cameraOpen&&
   !shooting()&&state.camera?.Play?.value!==true&&typeof state.camera?.Flying?.value==='boolean'
}
function paintFlight(image:HTMLImageElement){
 const available=flightAvailable(image)
 if(flight&&(!available||image!==flight.image||state.generation!==flight.generation))stopFlight()
 image.tabIndex=available?0:-1
 image.setAttribute('aria-disabled',String(!available))
 image.setAttribute('aria-pressed',String(!!flight))
 const hint=$('#flightHint')
 hint.hidden=!flight
 const status=!flight?''
   :flight.ready?t('操作中　Esc で解除','Controlling · Esc to exit')
   :t('飛行モードを確認中…','Waiting for flight mode…')
 if(hint.textContent!==status)hint.textContent=status
}

function stopFlight(){
 const f=flight
 if(!f)return
 flight=null
 clearInterval(f.timer)
 if(document.pointerLockElement===f.image)document.exitPointerLock()
 rpc('cameraFlight',{action:'stop'}).catch(fail)
 if(f.image.isConnected)paintFlight(f.image)
}

function beginFlight(image:HTMLImageElement){
 if(flight){stopFlight();return}
 if(!flightAvailable(image))return
 image.focus({preventScroll:true})
 const f:CameraFlight={image,generation:state.generation,keys:new Set(),dx:0,dy:0,ready:false}
 flight=f
 paintFlight(image)
 // Prefer raw motion without OS acceleration. If it's unavailable, movement
 // over the focused image still works without capturing the pointer.
 image.requestPointerLock?.({unadjustedMovement:true})?.catch(()=>{})
 let pending=false,last=0,previous:number[]=[]
 async function update(action:'start'|'move'){
   if(f!==flight||pending)return
   if(!image.isConnected||document.activeElement!==image||!flightAvailable(image))return stopFlight()
   const now=performance.now()
   const held=(code:string)=>Number(f.keys.has(code))
   const look=(delta:number)=>Math.max(-1,Math.min(1,delta/16))
   const axes=[held('KeyW')-held('KeyS'),held('KeyD')-held('KeyA'),look(f.dx),look(-f.dy)]
   if(now-last<100&&axes.every((value,i)=>value===previous[i]))return
   previous=axes
   f.dx=f.dy=0
   last=now
   pending=true
   try{
     const ready=await rpc('cameraFlight',{action,generation:f.generation,axes})
     if(f===flight&&ready!==f.ready){
       f.ready=ready===true
       paintFlight(image)
     }
   }catch{
     if(f===flight){
       stopFlight()
       toast(t('カメラ操作を停止しました。VRChat のカメラと飛行モードを確認してください。','Camera control stopped. Check the VRChat camera and Flying mode.'))
     }
   }finally{pending=false}
 }
 f.timer=setInterval(()=>update('move'),16)
 void update('start')
}

document.addEventListener('click',event=>{
 if(event.target instanceof HTMLImageElement&&event.target.id==='cameraImage')beginFlight(event.target)
})
document.addEventListener('pointerdown',event=>{
 if(flight&&event.target!==flight.image)stopFlight()
})
document.addEventListener('pointerlockchange',()=>{
 const locked=document.pointerLockElement
 if(!locked)stopFlight()
 else if(locked.id==='cameraImage'&&locked!==flight?.image)document.exitPointerLock()
})
document.addEventListener('mousemove',event=>{
 if(!flight||!flight.ready||event.target!==flight.image)return
 flight.dx+=event.movementX
 flight.dy+=event.movementY
})
document.addEventListener('keydown',event=>{
 if(event.target instanceof HTMLImageElement&&event.target.id==='cameraImage'&&
    (event.key==='Enter'||event.key===' ')){
   event.preventDefault()
   if(!event.repeat)beginFlight(event.target)
   return
 }
 if(!flight)return
 if(event.key==='Escape'){stopFlight();return}
 if(event.altKey||event.ctrlKey||event.metaKey||!['KeyW','KeyA','KeyS','KeyD'].includes(event.code))return
 event.preventDefault()
 if(!event.repeat)flight.keys.add(event.code)
})
document.addEventListener('keyup',event=>flight?.keys.delete(event.code))
document.addEventListener('focusout',event=>{if(event.target===flight?.image)stopFlight()})
window.addEventListener('blur',stopFlight)
window.addEventListener('pagehide',stopFlight)
