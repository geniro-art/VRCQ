// The Spout preview: one capture loop while the camera page is visible.
function paintVideoSize(){
 const size=$('#videoSize')
 if(!size)return
 const text=preview?.sourceSize?'Spout '+preview.sourceSize+' → '+preview.frameSize:t('Spout 未受信','No Spout signal')
 if(size.textContent===text)return
 size.textContent=text
 size.title=preview?.sourceSize?t('Spout 受信 {0} → プレビュー {1}','Spout input {0} → Preview {1}',preview.sourceSize,preview.frameSize):text
 const [w,h]=preview?.sourceSize.split('×').map(Number)||[]
 for(const option of select('previewEdge').options){
   const n=+option.value
   option.textContent=!w||!h||w*9===h*16?n+'×'+n*9/16:t('長辺 {0} px','{0} px long edge',n)
 }
}
function resolutionPanel(){
 const {edge,fps}=state.config.cameraPreview
 const previewSize=t('プレビュー解像度の上限','Preview resolution limit')
 const rate=t('更新頻度の上限','Frame rate limit')
 return `<section id="cameraResolution" class="stack">
   ${section(t('解像度','Resolution'),'<small id="videoSize"></small>')}
   <div class="panel">
     <div class="setting">
       <label for="previewEdge">${t('プレビュー','Preview')}</label>
       <select id="previewEdge" title="${previewSize}" aria-label="${previewSize}">
         ${[640,960,1280,1920].map(n=>choice(n,n+'×'+n*9/16,edge)).join('')}
       </select>
       <select id="previewFps" title="${rate}" aria-label="${rate}">
         ${[5,10,15,30].map(n=>choice(n,n+' fps',fps)).join('')}
       </select>
     </div>
   </div>
 </section>`
}
interface VideoPreview {
 receiving:boolean
 image:string
 frameSize:string
 sourceSize:string
 error:string
 timer?:number
}
let preview:VideoPreview|null=null
function previewPanel(){
 return `<section id="viewfinder" aria-label="${t('VRChat のカメラ映像','VRChat camera view')}">
   <div id="previewScreen">
     <img id="cameraImage" alt="${t('カメラ映像','Camera view')}" role="button" aria-describedby="flightHint" draggable="false" hidden>
     <div id="previewEmpty">
       ${icon('camera',34)}
       <small id="previewInfo" role="status"></small>
       ${cameraBtn('startStream',t('ストリームを開始','Start stream'),'',false,'hidden')}
     </div>
   </div>
 </section>`
}

function paintPreview(){
 const screen=$('#viewfinder')
 if(!screen||document.hidden)return
 const output=$<HTMLButtonElement>('[data-action="camera:spout"]')
 const start=$<HTMLButtonElement>('[data-action="camera:startStream"]')
 const enabled=streamOutput()
 output.hidden=state.camera?.Streaming?.schema?.type!=='boolean'
 // VRChat may leave VRCSender1 mapped after Streaming turns off. Release
 // the GPU reader and invalidate any outstanding frame before clearing the UI.
 const receiving=enabled
 if(preview?.receiving!==receiving){
   closePreview()
   preview={receiving,image:'',frameSize:'',sourceSize:'',error:''}
   if(receiving)readPreview(preview)
 }
 const p=preview
 paintVideoSize()
 output.disabled=start.disabled=cameraOffline()||shooting()
 output.setAttribute('aria-pressed',String(enabled))
 const label='Spout '+(enabled?'ON':'OFF')
 if(output.textContent!==label){
   output.textContent=label
   output.title=enabled?t('Spout をオフにする','Turn off Spout'):t('Spout をオンにする','Turn on Spout')
   start.textContent=enabled?t('ストリームを開始','Start stream'):t('Spout をオンにする','Turn on Spout')
   start.title=t('ストリームモードに切り替えて Spout をオンにします','Switch to Stream mode and turn on Spout')
 }
 // OSC cannot open the camera, only change one opened in VRChat.
 const closed=!!state.camera?.Mode&&!state.cameraOpen
 start.hidden=output.hidden||!state.camera?.Mode||closed||!!p.image||!!p.error
 const image=$<HTMLImageElement>('#cameraImage')
 image.hidden=!p.image
 $('#previewEmpty').hidden=!!p.image
 paintFlight(image)
 if(p.image){
   if(image.getAttribute('src')!==p.image){
     image.onerror=()=>previewError(p,t('映像を表示できません。','Could not display the image.'))
     image.src=p.image
   }
   return
 }
 image.removeAttribute('src')
 const info=$('#previewInfo')
 const hint=p.error||(cameraOffline()?t('VRChatの接続を確認してください','Check your VRChat connection')
   :closed?t('カメラはゲームから起動してください。VRChat のクイックメニューで開けます。','Start the camera in the game. Open it from the VRChat Quick Menu.')
   :output.hidden?t('VRChatでストリーム出力をオンにしてください','Turn on stream output in VRChat')
   :!enabled?t('Spout はオフです','Spout is off')
   :t('映像未受信。VRChatのクイックメニューからカメラを開いてください','No video yet. Open the camera from the VRChat Quick Menu.'))
 if(info.textContent!==hint)info.textContent=hint
 info.classList.toggle('danger',!!p?.error)
}

function closePreview(){
 if(!preview)return
 stopFlight()
 modeRequest++
 clearTimeout(preview.timer)
 const receiving=preview.receiving
 preview=null
 $('#cameraImage')?.removeAttribute('src')
 if(receiving&&!state.simulation)rpc('cameraFrame',{active:false}).catch(fail)
}
function previewError(p:VideoPreview,message:string){
 if(preview!==p)return
 clearTimeout(p.timer)
 p.error=message
 p.image=''
 p.frameSize=p.sourceSize=''
 paintPreview()
 p.timer=setTimeout(()=>readPreview(p),2500)
}

// Apply the selected limits before the settings reply. If a frame is in
// flight, let that read finish so there is only ever one capture loop.
function refreshPreview(){
 if(preview?.timer===undefined)return
 clearTimeout(preview.timer)
 readPreview(preview)
}
async function readPreview(p:VideoPreview):Promise<void>{
 if(preview!==p||!p.receiving||document.hidden)return
 p.timer=undefined
 try{
   const edge=+select('previewEdge').value
   const started=performance.now()
   const frame:PreviewReply=state.simulation?testSignal(edge):await rpc('cameraFrame',{active:true,edge})
   if(preview!==p||document.hidden)return
   if(edge!==+select('previewEdge').value)return readPreview(p)
   p.image=frame.image||''
   p.sourceSize=frame.width&&frame.height?`${frame.width}×${frame.height}`:''
   const width=frame.previewWidth??frame.width,height=frame.previewHeight??frame.height
   p.frameSize=width&&height?`${width}×${height}`:''
   if(width&&height){
     const style=$('.camera-top').style,ratio=String(width/height)
     if(style.getPropertyValue('--frame-ratio')!==ratio)style.setProperty('--frame-ratio',ratio)
   }
   p.error=''
   paintPreview()
   const fps=+select('previewFps').value
   const delay=Math.max(0,1000/fps-(performance.now()-started))
   p.timer=setTimeout(()=>readPreview(p),p.image?delay:450)
 }catch(e){previewError(p,errorText(e))}
}

// Generated locally in the isolated preview.
function testSignal(edge:number):PreviewReply{
 const height=edge*9/16
 const x=Math.round(400+275*Math.sin(Date.now()/1000))
 const camera=state.camera
 const green=camera?.GreenScreen?.value===true
 const background=green?`hsl(${camera.Hue?.value??120},${camera.Saturation?.value??100}%,${camera.Lightness?.value??50}%)`:'#11202b'
 const bars=green||camera?.Environment?.value===false?[]:['#dae4e6','#e6c454','#49d4ce','#6eb983','#c070bf','#e46f60','#6379bc','#425276']
 const svg=`<svg xmlns="http://www.w3.org/2000/svg" width="${edge}" height="${height}" viewBox="0 0 800 450">
  <rect width="800" height="450" fill="${background}"/>
  ${bars.map((c,i)=>`<rect fill="${c}" x="${i*100}" y="0" width="100" height="320"/>`).join('')}
  <g fill="none" stroke="white" stroke-width="2"><rect x="40" y="22" width="720" height="406"/>
   <circle cx="400" cy="225" r="104"/><path d="M365 225h70 M400 190v70"/></g>
  <text x="400" y="382" fill="white" text-anchor="middle" font-size="26" font-family="monospace" letter-spacing="6">VRCQ · TEST</text>
  <circle cx="${x}" cy="405" r="7" fill="#71e3c6"/></svg>`
 return {image:'data:image/svg+xml,'+encodeURIComponent(svg),width:1920,height:1080,previewWidth:edge,previewHeight:height}
}
document.addEventListener('visibilitychange',()=>{
 if(document.hidden)closePreview()
 else if(isCamera(tab))paintPreview()
})
