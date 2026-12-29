// Handles for the camera position. A push only sets the speed. The engine
// moves the camera from the pose VRChat reported, at an even pace.
type Handle='move'|'aim'|'lift'
const MOVE_SPEED=1.5 // metres per second
const TURN_SPEED=60 // degrees per second
let releaseHandle=()=>{}

function viewpointPanel(){
 if(!state.camera?.Mode)return ''
 const help=t('押したまま動かす · Shift で微調整','Hold and move · Shift for fine control')
 const sensitivity=t('感度','Sensitivity')
 const handle=(id:Handle,label:string,axes:string)=>`<div class="compass-control"><span>${label}</span>
   ${btn('',compassFace(),'ghost compass',`data-handle="${id}" aria-label="${label} · ${axes}" title="${label} · ${axes}\n${help}"`)}
   <div class="sensitivity"><span>${sensitivity}</span>
     <input type="range" data-sensitivity="${id}" aria-label="${label} · ${sensitivity}" min="10" max="200" step="10">
     <output class="num"></output>${
     resetButton('camera:resetSensitivity',label+' · '+sensitivity,t('初期値に戻す','Restore default'),`data-key="${id}"`)}</div>
 </div>`
 return `${section(t('位置と向き','Position and angle'),'<small id="viewpoint" class="num"></small>')}
   <div class="panel viewpoint-handles">
     ${handle('move',t('移動','Move'),t('左右・前後','Strafe / Walk'))}
     ${handle('aim',t('向き','Aim'),t('左右・上下','Turn / Tilt'))}
     ${handle('lift',t('高さと傾き','Height and roll'),t('傾き・高さ','Roll / Height'))}
   </div>`
}

function setSensitivity(id:Handle,percent:number){
 const value={...state.config.cameraHandles,[id]:percent}
 return optimistic('config','cameraHandles',value,'cameraHandles',{value})
}
function paintSensitivity(){
 for(const slider of document.querySelectorAll<HTMLInputElement>('[data-sensitivity]')){
   const value=state.config.cameraHandles[slider.dataset.sensitivity as Handle]
   if(slider!==document.activeElement){
     slider.value=String(value)
     paintRange(slider)
     slider.nextElementSibling!.textContent=value+'%'
   }
   slider.parentElement!.querySelector<HTMLButtonElement>('.reset')!.disabled=value===100
 }
}

function handleReady(id:Handle){
 return !!state.viewpoint&&!cameraOffline()&&!shooting()&&state.cameraOpen&&state.camera?.Play?.value!==true&&
   // VRChat aims the camera itself while it follows the user.
   !(id==='aim'&&state.camera?.LookAtMe?.value===true)
}
function paintViewpoint(pose=state.viewpoint){
 const text=$('#viewpoint')
 if(!text)return
 paintSensitivity()
 for(const b of document.querySelectorAll<HTMLButtonElement>('[data-handle]'))b.disabled=!handleReady(b.dataset.handle as Handle)
 const status=!state.cameraOpen||cameraOffline()?''
   :pose?`X ${pose[0].toFixed(2)}　Y ${pose[1].toFixed(2)}　Z ${pose[2].toFixed(2)}`
   :t('ゲーム内でカメラを少し動かすと使えます','Move the camera a little in the game first')
 if(text.textContent!==status)text.textContent=status
}

function holdHandle(b:HTMLButtonElement){
 releaseHandle()
 const id=b.dataset.handle as Handle,generation=state.generation
 let x=0,y=0,held=true,busy=false,changed=false
 const request=(speed:number[])=>rpc('cameraMove',{generation,speed})
 // The engine turns the speed into motion. Repeat it, or the camera stops.
 async function send(){
   changed=true
   if(busy)return
   busy=true
   while(held&&changed){
     changed=false
     if(!b.isConnected||document.hidden||state.generation!==generation||!handleReady(id)){release();break}
     const scale=state.config.cameraHandles[id]/100
     const move=MOVE_SPEED*scale,turn=TURN_SPEED*scale
     try{
       const pose=await request(id==='move'?[x*move,0,y*move,0,0,0]
         :id==='aim'?[0,0,0,-y*turn,x*turn,0]
         :[0,y*move,0,0,0,-x*turn])
       if(held)paintViewpoint(pose as UiState['viewpoint'])
     }catch(e){
       // Letting go already explains a request that arrives too late.
       if(held){release();fail(e)}
     }
   }
   busy=false
 }
 const timer=setInterval(()=>void send(),100)
 const release=releaseHandle=()=>{
   releaseHandle=()=>{}
   held=false
   clearInterval(timer)
   b.onpointermove=b.onlostpointercapture=b.onpointercancel=b.onpointerup=null
   b.onkeydown=b.onkeyup=b.onblur=null
   b.classList.remove('down')
   pointCompass(b,0,0)
   // The engine refuses this only when it has stopped the camera already.
   request([0,0,0,0,0,0]).catch(()=>{})
 }
 b.classList.add('down')
 return (nextX:number,nextY:number,fine:boolean)=>{
   pointCompass(b,nextX,nextY)
   // Small pushes are slower still, for framing.
   const speed=(v:number)=>v*Math.abs(v)*(fine?.1:1)
   x=speed(nextX)
   y=speed(nextY)
   void send()
 }
}

document.addEventListener('input',e=>{
 const slider=e.target
 if(slider instanceof HTMLInputElement&&slider.dataset.sensitivity)slider.nextElementSibling!.textContent=slider.value+'%'
})
document.addEventListener('change',e=>{
 const slider=e.target
 if(!(slider instanceof HTMLInputElement)||!slider.dataset.sensitivity)return
 slider.blur()
 setSensitivity(slider.dataset.sensitivity as Handle,slider.valueAsNumber).catch(fail)
})
document.addEventListener('pointerdown',e=>{
 const b=(e.target as Element).closest<HTMLButtonElement>('[data-handle]')
 if(!b||b.disabled||!e.isPrimary||e.button!==0)return
 e.preventDefault()
 b.focus({preventScroll:true})
 b.setPointerCapture(e.pointerId)
 const push=holdHandle(b)
 b.onpointermove=p=>{
   if(p.pointerId!==e.pointerId)return
   const [x,y]=compassPoint(b,p)
   push(x,y,p.shiftKey)
 }
 b.onlostpointercapture=b.onpointercancel=b.onpointerup=b.onblur=releaseHandle
 b.onpointermove(e)
})
document.addEventListener('keydown',e=>{
 const b=e.target
 if(!(b instanceof HTMLButtonElement)||!b.matches('[data-handle]:enabled')||b.onkeydown||e.repeat||!e.key.startsWith('Arrow'))return
 const push=holdHandle(b),keys=new Set<string>()
 const onKey=(event:KeyboardEvent)=>{
   if(!event.key.startsWith('Arrow'))return
   event.preventDefault()
   if(event.type==='keydown')keys.add(event.key)
   else keys.delete(event.key)
   if(!keys.size)return releaseHandle()
   push(+keys.has('ArrowRight')-+keys.has('ArrowLeft'),+keys.has('ArrowUp')-+keys.has('ArrowDown'),event.shiftKey)
 }
 b.onkeydown=b.onkeyup=onKey
 b.onblur=releaseHandle
 onKey(e)
})
window.addEventListener('blur',()=>releaseHandle())
