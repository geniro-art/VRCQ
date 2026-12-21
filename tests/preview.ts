// Run against a disposable UI copy so the open development preview stays untouched.
import {chromium} from 'playwright'
import {spawn} from 'node:child_process'
import {once} from 'node:events'
import {createServer} from 'node:net'
import {tmpdir} from 'node:os'
import {join,resolve} from 'node:path'
import fs from 'node:fs'
import assert from 'node:assert/strict'

async function main(){
 const browser=await chromium.launch({executablePath:process.env.CHROME})
 const root=fs.mkdtempSync(join(tmpdir(),'vrcq-ui-'))
 const ui=join(root,'ui')
 fs.cpSync('ui',ui,{recursive:true})
 const server=spawn(resolve(process.argv[2]),['serve','0'],{
   cwd:root,env:{...process.env,TMPDIR:root,TMP:root,TEMP:root},stdio:['ignore','pipe','inherit']
 })
 const closed=once(server,'close')
 try{
   const [line]=await Promise.race([once(server.stdout,'data'),closed])
   const url=String(line).match(/http:\/\/127\.0\.0\.1:\d+\//)?.[0]
   assert.ok(url,'preview did not announce a URL')
   const page=await browser.newPage()
   page.setDefaultTimeout(5000)
   const errors:string[]=[]
   page.on('pageerror',error=>errors.push(error.message))
   // Embedded previews can run inside another WebView with its own IPC.
   await page.addInitScript(()=>{
     Object.defineProperty(window,'ipc',{value:{postMessage(){throw new Error('Called the host IPC')}}})
   })
   await page.goto(url+'#parameters')
   await page.locator('#params .entry').first().waitFor()
   assert.ok(await page.locator('#titlebar').isHidden())
   assert.equal(await page.locator('#params .entry').count(),4)
   await page.locator('[data-action="go:deck"]').click()
   assert.deepEqual(await page.locator('.profile h2').allTextContents(),['Bloom','longrun'])
   assert.equal(await page.locator('.profile').first().locator('[data-hold="touch:0"]').count(),1)
   assert.equal(await page.locator('.profile').last().locator('[data-action="action:1"]').count(),3)
   await page.locator('[data-action="longrun"]').click()
   await page.waitForFunction(()=>!state.longrunEnabled)
   const click=(action:string)=>page.locator('[data-action="'+action+'"]').first().click()
   const sample=(name:string)=>JSON.parse(fs.readFileSync(join(import.meta.dirname,'../examples/Studio',name+'.json'),'utf8'))
   await click('go:camera')
   await page.locator('.mode-options').waitFor()
   assert.equal(await page.locator('main .subnav').count(),0)
   assert.ok(await page.locator('header #connection .status').isVisible())
   assert.equal(await page.locator('#cameraLinks .status,#previewSource,#obsPassword,#obsPort').count(),0)
   assert.ok(await page.locator('#viewfinder').isVisible())
   assert.ok(await page.locator('#cameraImage').isVisible())
   const settings=page.locator('main [data-lens]')
   const settingCount=()=>settings.evaluateAll(nodes=>new Set(nodes.map(node=>node.getAttribute('data-lens'))).size)
   assert.equal(await settingCount(),33)
   const options=page.locator('#cameraSettings section').filter({hasText:'撮影オプション'})
   assert.deepEqual(await options.locator('[data-lens]').evaluateAll(nodes=>nodes.map(node=>node.getAttribute('data-lens'))),
     ['OrientationIsLandscape','TriggerTakesPhotos','FlingToClose'])
   const dolly=page.locator('#cameraDolly')
   assert.deepEqual(await dolly.locator('[data-lens]').evaluateAll(nodes=>nodes.map(node=>node.getAttribute('data-lens'))),
     ['DollyPathsStayVisible','PhotoRate','Duration'])
   assert.deepEqual(await dolly.locator('input[data-lens]').evaluateAll(nodes=>
     nodes.map(node=>[node.getAttribute('data-lens'),node.getAttribute('min'),node.getAttribute('max')])
   ),[['PhotoRate','0.1','2'],['Duration','0.1','60']])
   assert.deepEqual(await page.locator('.mode-options button').allTextContents(),['オフ','写真','ストリーム','絵文字','マルチレイヤー','プリント','ドローン'])
   const selectedMode=page.locator('.mode-options [aria-pressed="true"]')
   assert.equal(await selectedMode.textContent(),'ストリーム')
   const basics=page.locator('#cameraBasics .panel .camera-buttons')
   assert.deepEqual(await basics.locator('[aria-pressed]').evaluateAll(nodes=>nodes.map(node=>node.getAttribute('data-lens'))),['LookAtMe','Lock'])
   assert.deepEqual(await page.locator('#cameraLinks button,input#photoDelay,#cameraLinks [data-lens]').evaluateAll(nodes=>nodes.map(node=>node.getAttribute('data-key')||node.getAttribute('data-lens')||node.id)),['Capture','photoDelay','Zoom','Exposure','Close'])
   assert.equal(await page.locator('[data-action="camera:photo"]').textContent(),'撮影')
   assert.ok((await page.locator('.photo-controls label').textContent())?.includes('タイマー'))
   assert.equal(await page.locator('[data-lens="Streaming"]').count(),0)
   // Hold all replies, including a state read already in flight. Success
   // and failure of older clicks must not overwrite a more recent value.
   await page.waitForFunction(()=>!busy&&edits.size===0)
   const toggles=await page.evaluate(async()=>{
     const post=bridge.postMessage,requests:{id:number;op:string;args:{value:boolean}}[]=[],values:(string|null)[]=[]
     const lens=()=>document.querySelector<HTMLButtonElement>('[data-lens="Lock"]')!
     const value=()=>values.push(lens().getAttribute('aria-pressed'))
     try{
       bridge.postMessage=body=>requests.push(JSON.parse(body))
       const pendingRead=poll()
       for(let i=0;i<3;i++){lens().click();value()}
       const [read,first,second,third]=requests
       window.receive(second.id,{error:'obsolete'})
       window.receive(first.id,{data:null})
       window.receive(third.id,{data:null})
       await Promise.resolve()
       window.receive(read.id,{data:snapshot})
       await pendingRead
       value()
       const next=requests.at(-1)!
       window.receive(next.id,{data:snapshot})
       await Promise.resolve()
       value()
       return {values,targets:[first,second,third].map(r=>r.args.value),retried:next.op==='state'&&next.id!==read.id}
     }finally{bridge.postMessage=post}
   })
   assert.deepEqual(toggles,{values:['true','false','true','true','true'],targets:[true,false,true],retried:true})
   await page.waitForFunction(()=>state.camera!.Lock.value===false)
   assert.ok(await page.locator('#toast').isHidden())
   const waitForVideo=()=>page.waitForFunction(()=>document.querySelector<HTMLImageElement>('#cameraImage')?.naturalWidth===800)
   await waitForVideo()
   assert.equal(await page.evaluate(()=>state.mcpRunning),false)
   const firstFrame=await page.locator('#cameraImage').getAttribute('src')
   await page.waitForFunction(prev=>document.querySelector<HTMLImageElement>('#cameraImage')!.src!==prev,firstFrame)
   assert.ok(await page.locator('#cameraImage').isVisible())
   for(const size of [{width:590,height:512},{width:840,height:612},{width:1080,height:720}]){
     await page.setViewportSize(size)
     const view=await page.locator('#viewfinder').boundingBox()
     const links=await page.locator('#cameraLinks').boundingBox()
     const controls=await page.locator('#cameraControls').boundingBox()
     assert.ok(view&&links&&controls)
     assert.ok(view.x+view.width<=links.x&&links.y===view.y&&links.width<view.width)
     assert.ok(view.y+view.height<=controls.y&&controls.y+controls.height<=size.height)
     assert.ok(await page.evaluate(()=>{
       const modes=[...document.querySelectorAll('.mode-options button')].map(b=>b.getBoundingClientRect())
       const cards=[...document.querySelectorAll('#cameraSettings .camera-buttons')]
       const widths=cards.flatMap(card=>[...card.querySelectorAll('button')].map(button=>button.getBoundingClientRect().width))
       return modes.every((box,i)=>!i||Math.abs(box.left-modes[i-1].right)<=1)
         &&Math.max(...widths)-Math.min(...widths)<1
         &&cards[0].getBoundingClientRect().right<cards[2].getBoundingClientRect().left
     }),'camera toggle layout at '+size.width)
     assert.equal((await page.locator('[data-key="Capture"]').boundingBox())?.height,48)
     for(const group of ['.mode-options','#cameraBasics .camera-buttons']){
       const rows=await page.locator(group+' button').evaluateAll(nodes=>new Set(nodes.map(node=>node.getBoundingClientRect().top)).size)
       assert.equal(rows,1,group+' at '+size.width)
     }
     assert.ok(await page.evaluate(()=>['main','#cameraControls','#cameraLinks','.mode-options'].every(selector=>{
       const el=document.querySelector(selector)!
       return el.scrollWidth<=el.clientWidth+1
     })))
   }
   await page.locator('[data-lens="ShowFocus"]').click()
   await page.waitForFunction(()=>state.camera!.ShowFocus.value)
   await page.locator('#cameraTimeline [data-action="camera:load"]').scrollIntoViewIfNeeded()
   assert.ok(await page.evaluate(()=>$('#cameraControls').scrollTop>0&&$('main').scrollTop===0))
   assert.ok(await page.locator('#cameraImage').isVisible())
   await page.waitForFunction(prev=>document.querySelector<HTMLImageElement>('#cameraImage')!.src!==prev,await page.locator('#cameraImage').getAttribute('src'))
   await page.locator('#cameraControls').evaluate(el=>el.scrollTop=0)
   await click('camera:wide')
   assert.ok(await page.locator('.camera-top.wide').isVisible())
   await click('camera:wide')
   const delay=page.locator('#photoDelay')
   const initial=await page.evaluate(()=>state.tx)
   await delay.fill('10')
   assert.equal(await delay.evaluate(el=>getComputedStyle(el).getPropertyValue('--fill').trim()),'100%')
   assert.equal(await page.locator('.photo-controls output').textContent(),'10秒')
   await click('camera:photo')
   await page.waitForFunction(()=>state.timeline.photo_seconds!=null)
   await click('camera:photo')
   await page.waitForFunction(()=>state.timeline.photo_seconds==null)
   assert.equal(await page.evaluate(()=>state.tx),initial)
   await delay.fill('1')
   assert.equal(await delay.evaluate(el=>getComputedStyle(el).getPropertyValue('--fill').trim()),'10%')
   await click('camera:photo')
   await page.waitForFunction(()=>state.timeline.photo_seconds===1)
   await page.waitForFunction(tx=>state.tx===tx+2&&state.timeline.photo_seconds==null,initial)
   await click('go:settings')
   assert.equal(await page.evaluate(()=>preview==null),true)
   const stream=page.locator('[data-action="streamOutput"]')
   await stream.click()
   await page.waitForFunction(()=>state.camera!.Streaming.value===false)
   await click('go:camera')
   await page.locator('#previewEmpty').waitFor()
   await click('go:settings')
   await stream.click()
   await page.waitForFunction(()=>state.camera!.Streaming.value===true)
   await click('go:camera')
   await waitForVideo()
   if(process.env.VRCQ_CAMERA_SCREENSHOT)await page.screenshot({path:process.env.VRCQ_CAMERA_SCREENSHOT})
   await page.locator('[data-lens="Mode"][value="1"]').click()
   assert.equal(await selectedMode.textContent(),'写真')
   await page.waitForFunction(()=>state.camera!.Mode.value===1)
   await page.locator('[data-lens="Lock"]').click()
   await page.waitForFunction(()=>state.camera!.Lock.value===true)
   await page.locator('[data-lens="Zoom"]').press('Home')
   await page.waitForFunction(()=>state.camera!.Zoom.value===20)
   assert.equal(await settingCount(),33)
   await page.locator('[data-lens="GreenScreen"]').click()
   await page.waitForFunction(()=>state.camera!.GreenScreen.value)
   await dolly.locator('[data-lens="DollyPathsStayVisible"]').click()
   await page.waitForFunction(()=>state.camera!.DollyPathsStayVisible.value)
   await dolly.locator('[data-lens="PhotoRate"]').press('End')
   await page.waitForFunction(()=>state.camera!.PhotoRate.value===2)
   await dolly.locator('[data-lens="Duration"]').press('End')
   await page.waitForFunction(()=>state.camera!.Duration.value===60)
   await click('camera:playDolly')
   await page.waitForFunction(()=>state.camera!.Play.value)
   await click('camera:stopDolly')
   await page.waitForFunction(()=>!state.camera!.Play.value)
   const initialTx=await page.evaluate(()=>state.tx)
   await page.locator('#shotFile').setInputFiles(join(import.meta.dirname,'../examples/Studio/portrait.json'))
   await page.waitForFunction(()=>state.timeline.phase==='ready')
   await click('camera:review')
   await page.locator('#shotPlan pre').waitFor()
   assert.deepEqual(JSON.parse(await page.locator('#shotPlan pre').textContent()??''),sample('portrait'))
   const originalId=await page.evaluate(()=>state.timeline.id)
   await page.locator('#shotRecording').selectOption('dolly')
   await page.waitForFunction(id=>state.timeline.id!==id&&state.timeline.recording==='dolly',originalId)
   assert.ok(await page.locator('[data-action="camera:play"]').isEnabled())
   assert.equal(await page.evaluate(()=>state.tx),initialTx)
   await click('camera:rehearse')
   await page.waitForFunction(()=>state.timeline.phase==='rehearsing')
   assert.equal(await page.locator('.mode-options :enabled,.camera-buttons :enabled').count(),0)
   await click('stopStudio')
   await page.waitForFunction(()=>!state.timeline.busy)
   console.log('PASS Camera controls, Spout display, shutter timer, JSON review and rehearsal with MCP disabled')
   await page.locator('[data-action="go:settings"]').click()
   await click('go:appearance')
   await page.waitForFunction(()=>!busy&&edits.size===0)
   const rollback=await page.evaluate(async()=>{
     const post=bridge.postMessage,writes:{id:number}[]=[]
     try{
       bridge.postMessage=body=>JSON.parse(body).op==='appearance'?writes.push(JSON.parse(body)):post(body)
       const theme=(mode:string)=>document.querySelector<HTMLButtonElement>('[data-action="appearance:theme:'+mode+'"]')!
       const status=()=>[theme('dark').getAttribute('aria-pressed'),document.documentElement.dataset.theme]
       const states=[]
       for(const mode of ['dark','light','dark']){
         theme(mode).click()
         states.push(status())
       }
       await poll()
       states.push(status())
       window.receive(writes[0].id,{data:null})
       window.receive(writes[1].id,{data:null})
       window.receive(writes[2].id,{error:'save failed'})
       await Promise.resolve()
       states.push(status())
       return states
     }finally{bridge.postMessage=post}
   })
   assert.deepEqual(rollback,[['true','dark'],['false','light'],['true','dark'],['true','dark'],['false','light']])
   await page.waitForFunction(()=>document.querySelector('#toast')!.textContent==='save failed')
   console.log('PASS optimistic switches, rapid clicks, delayed OSC, queued poll and rollback')
   await click('appearance:theme:dark')
   await page.waitForFunction(()=>state.config.appearance.theme==='dark')
   await click('go:general')
   await page.locator('[data-action="lang:en"]').click()
   await page.waitForFunction(()=>state.config.locale==='en')
   await page.locator('[data-action="go:avatar"]').click()
   await page.locator('#filter').fill('LR_')
   await page.evaluate(()=>window.beforeStyleEdit=true)
   fs.appendFileSync(join(ui,'style.css'),'\n:root{--test-reload:yes}')
   await page.waitForFunction(()=>getComputedStyle(document.documentElement).getPropertyValue('--test-reload')==='yes')
   assert.equal(await page.evaluate(()=>window.beforeStyleEdit),true)
   fs.appendFileSync(join(ui,'dist','app.js'),'\nwindow.newScript=true\n')
   await page.waitForFunction(()=>window.newScript && document.querySelector<HTMLInputElement>('#filter')?.value==='LR_')
   const html=join(ui,'index.html')
   fs.writeFileSync(html,fs.readFileSync(html,'utf8').replace('<main>','<main id="updated">'))
   await page.locator('#updated #params .entry').first().waitFor()
   assert.equal(await page.locator('#params .entry').count(),2)
   assert.equal(await page.locator('html').getAttribute('lang'),'en')
   assert.equal(await page.locator('html').getAttribute('data-theme'),'dark')
   assert.equal(await page.locator('[data-action="go:settings"]').textContent(),'Settings')
   assert.equal(await page.evaluate(()=>state.longrunEnabled),false)
   await page.locator('[data-action="go:settings"]').click()
   await page.locator('[data-action="go:advanced"]').click()
   const mcp=page.locator('[data-action="mcp"]')
   assert.equal(await mcp.getAttribute('aria-checked'),'false')
   assert.equal(await mcp.getAttribute('aria-label'),'MCP')
   assert.ok(await page.locator('#mcpPort').isHidden())
   await page.locator('[data-action="mcpOptions"]').click()
   // Reserve a private port, without touching a running desktop server.
   const listener=createServer().listen(0,'127.0.0.1')
   await once(listener,'listening')
   const address=listener.address()
   assert.ok(address&&typeof address==='object')
   const port=address.port
   listener.close()
   await once(listener,'close')
   await page.locator('#mcpPort').fill(String(port))
   await page.locator('[data-action="mcpPort"]').click()
   await page.waitForFunction(port=>state.config.mcpPort===port,port)
   await mcp.click()
   await page.waitForFunction(()=>state.mcpRunning)
   assert.equal((await fetch('http://127.0.0.1:'+port+'/events')).status,401)
   assert.equal(await page.evaluate(()=>JSON.stringify(state).includes('mcp.token')),false)
   const profile=fs.readdirSync(root).find(s=>s.startsWith('vrcq-demo-'))
   assert.ok(profile)
   const token=fs.readFileSync(join(root,profile,'VRCQ','mcp.token'),'utf8')
   const call=async (name:string,args:object={})=>{
     const response=await fetch('http://127.0.0.1:'+port+'/mcp',{
       method:'POST',headers:{'Content-Type':'application/json',Authorization:'Bearer '+token},
       body:JSON.stringify({jsonrpc:'2.0',method:'tools/call',params:{name,arguments:args},id:1})
     })
     const reply=await response.json()
     assert.equal(reply.result?.isError,false,JSON.stringify(reply))
     return reply.result.structuredContent
   }
   const before=await call('vrc_state')
   assert.equal(before.simulation,true)
   await click('go:camera')
   assert.equal((await call('animation_create',sample('bow'))).parameter,'VRCQ_Bow')
   const {id}=await call('timeline_create',{...sample('portrait'),recording:'dolly'})
   assert.equal((await call('timeline_preview',{id})).dolly.length,4)
   assert.equal((await call('vrc_state')).tx,before.tx)
   await page.waitForFunction(id=>state.timeline.id===id,id)
   await page.locator('#shotStart').fill(await page.evaluate(()=>{
     const date=new Date(Date.now()+2300)
     return new Date(date.getTime()-date.getTimezoneOffset()*60000).toISOString().slice(0,19)
   }))
   await click('camera:schedule')
   assert.equal((await call('timeline_status')).phase,'scheduled')
   const stop=page.locator('[data-action="stopStudio"]')
   await page.waitForFunction(()=>state.timeline.phase==='scheduled')
   assert.equal(await stop.textContent(),'Cancel schedule')
   await page.waitForFunction(()=>state.timeline.phase==='playing')
   assert.ok(await page.locator('#take progress').isVisible())
   assert.equal(await page.locator('main #take').count(),1)
   await click('go:settings')
   assert.equal(await page.locator('#take').count(),0)
   await click('go:camera')
   await page.locator('main #take progress').waitFor()
   assert.equal((await call('timeline_status')).recording,'dolly')
   if(process.env.VRCQ_SHOT_SCREENSHOT)await page.screenshot({path:process.env.VRCQ_SHOT_SCREENSHOT})
   await stop.click()
   await page.waitForFunction(()=>!state.timeline.busy)
   assert.equal((await call('timeline_status')).phase,'stopped')
   assert.ok(await page.locator('#take').isHidden())
   console.log('PASS timeline preview, scheduled simulation, animation and desktop stop')
   await click('go:settings')
   await click('go:advanced')
   await mcp.click()
   await page.waitForFunction(()=>!state.mcpRunning)
   assert.deepEqual(errors,[])
   console.log('PASS preview reload, tab, filter, runtime state, MCP settings and authentication')
 }finally{
   server.kill()
   await closed
   await browser.close()
   fs.rmSync(root,{recursive:true,force:true})
 }
}
main().catch(error=>{console.error(error);process.exitCode=1})
