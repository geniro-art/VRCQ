// Exercise the same gesture -> Rust IK -> viewport -> UDP path as the WebView.
// withPreview uses a disposable profile and a private OSC sink.
import {withPreview} from '../tools/preview.ts'
import {collapseWhenNarrow} from './sidebar.ts'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'

await withPreview(process.argv[2]!,async(browser,url)=>{
 const p=await browser.newPage({viewport:{width:1060,height:720}})
 p.setDefaultTimeout(10000)
 const errors:string[]=[]
 p.on('pageerror',e=>errors.push(e.message))
 const {resize}=collapseWhenNarrow(p)
 const action=(id:string)=>p.locator(`[data-action="pose:${id}"]`)
 const click=(id:string)=>action(id).click()
 const hand=p.locator('[data-joint=rightHand]')
 const show=async(id:string)=>{
   await p.click('#poseShow')
   await click(id)
   await p.keyboard.press('Escape')
 }
 const xyz=(axis:number)=>p.locator(`input[type=number][data-xyz][data-axis-index="${axis}"]`)
 const waitField=(part:string,axis:number,value:number)=>p.waitForFunction(({part,axis,value})=>
   document.querySelector<HTMLInputElement>(`input[type=number][data-part="${part}"][data-axis-index="${axis}"]`)?.valueAsNumber===value,
   {part,axis,value})
 const seek=async(ms:number)=>p.locator('#poseTime').evaluate((el:HTMLInputElement,n)=>{
   el.value=String(n)
   el.dispatchEvent(new Event('input',{bubbles:true}))
 },ms)
 await p.addInitScript(()=>{
   window.frames3d=0
   const draw=WebGL2RenderingContext.prototype.drawElements
   WebGL2RenderingContext.prototype.drawElements=function(...args){window.frames3d!++;draw.apply(this,args)}
 })
 await p.goto(url+'#pose')
 await hand.waitFor()
 assert.equal(await p.locator('[data-pick]').count(),5+3*8)
 const pick=async(id:string)=>{
   await p.click('#poseJoint')
   await p.click(`[data-pick=${id}]`)
 }
 assert.equal(await p.locator('#poseAvatar,[data-action="pose:help"]').count(),0)
 assert.equal(await p.locator('[data-action="pose:undo"],[data-action="pose:redo"]').count(),0)
 const initial=await p.evaluate(()=>state.tx)
 const old=+await xyz(1).inputValue()
 const box=(await hand.boundingBox())!
 await p.mouse.move(box.x+box.width/2,box.y+box.height/2)
 await p.mouse.down()
 await p.mouse.move(box.x+box.width/2-25,box.y+box.height/2-62,{steps:5})
 await p.mouse.up()
 await p.locator('#poseStage[aria-busy=true]').waitFor({state:'hidden'})
 await p.waitForFunction(v=>document.querySelector<HTMLInputElement>('input[type=number][data-xyz][data-axis-index="1"]')!.valueAsNumber>v+14,old)
 const moved=+await xyz(1).inputValue()
 // Position sliders end where the arm does, and so does a typed number.
 const reach=await xyz(0).evaluate((el:HTMLInputElement)=>[+el.min,+el.max,el.valueAsNumber])
 assert.ok(reach[1]!-reach[0]!<140&&reach[0]!<=reach[2]!&&reach[2]!<=reach[1]!,`Arm's reach: ${reach}`)
 await p.locator('#poseFields [data-part=rightHand]:not([data-xyz])[type=number]').first().fill('900')
 await p.keyboard.press('Enter')
 await p.waitForFunction(()=>{
   const field=document.querySelector<HTMLInputElement>('#poseFields [data-part=rightHand]:not([data-xyz])[type=number]')!
   return field.value===field.max
 })
 await p.locator('#poseStage').focus().catch(()=>{})
 await p.evaluate(()=>(document.activeElement as HTMLElement).blur())
 await p.locator('#poseStage[aria-busy=true]').waitFor({state:'hidden'})
 await p.keyboard.press('Control+z')
 await p.waitForTimeout(150)
 await p.keyboard.press('Control+z')
 await waitField('rightHand',1,old)
 await p.keyboard.press('Control+y')
 await waitField('rightHand',1,moved)
 // The middle column moves both sides.
 await pick('bothHand')
 assert.equal(await p.locator('[data-joint=leftHand][aria-pressed=true],[data-joint=rightHand][aria-pressed=true]').count(),2)
 await click('hand:right-peace')
 await waitField('rightFingers',0,85)
 await pick('leftHand')
 await waitField('leftGrip',2,100)
 // In wrist space the open thumb sticks out past the index finger. Closing
 // it brings the tip across the palm, even with the other fingers spread.
 const thumbs=await p.evaluate(async()=>{
   const view=await rpc('posePreview',{info:true})
   const model=Pose3D.figure('doll',view.rig!,Pose3D.look())
   return ['left','right'].map(side=>{
     view.bones[side+'Hand']={p:[0,0,0],q:[0,0,0,1]}
     const tip=(curl:number,spread:number)=>{
       view.frame[side+'Fingers']=[curl,0,0]
       view.frame[side+'Grip']=[100,100,spread]
       const bones=Pose3D.posed(model,view)
       return bones[side+'Thumb3']!.p[2]-bones[side+'Index0']!.p[2]
     }
     return {open:tip(0,42),peace:tip(85,100),closed:tip(100,0)}
   })
 })
 for(const {open,peace,closed} of thumbs)assert.ok(open>0&&peace<0&&closed<0)
 await click('reset')
 await waitField('leftFingers',0,20)
 await pick('rightHand')
 // The timeline appears with Add and starts from the pose on screen.
 const track=p.locator('#poseTrack')
 assert.ok(await track.isHidden())
 await p.click('#poseAdd')
 await click('new')
 assert.ok(await track.isVisible())
 await waitField('rightFingers',0,20)
 await click('key')
 await seek(1000)
 await click('hand:right-fist')
 await waitField('rightFingers',0,100)
 await click('key')
 await seek(500)
 await waitField('rightFingers',0,60)
 await p.fill('#poseName','Hello')
 await click('save')
 await p.waitForFunction(()=>$('#toast').textContent?.endsWith('.vrma'))
 assert.ok(await track.isHidden(),'Saving closes the timeline')
 const path=await p.locator('#toast').innerText()
 // A binary glTF file with the VRM extension.
 const file=readFileSync(path)
 assert.equal(file.toString('latin1',0,4),'glTF')
 const gltf=JSON.parse(file.toString('utf8',20,20+file.readUInt32LE(12)))
 assert.equal(gltf.extensions.VRMC_vrm_animation.specVersion,'1.0')
 const clip=await p.evaluate(()=>rpc('poseClip',{name:'Hello.vrma'})) as {keys:{at_ms:number}[];duration_ms:number}
 assert.deepEqual([clip.keys[0].at_ms,clip.duration_ms],[0,3000])
 assert.deepEqual(await p.locator('.pose-group').evaluateAll(all=>all.map(g=>[g.querySelector('h3')!.textContent,g.querySelectorAll('.pose-entry').length])),[['標準',8],['VRCQ',11],['カスタム',1]])
 // A file is added to the list and opened. New clears the timeline again.
 await p.click('#poseAdd')
 assert.deepEqual(await p.locator('#poseAddMenu button').evaluateAll(all=>all.map(b=>(b as HTMLElement).dataset.action)),['pose:new','pose:open'])
 await click('new')
 assert.equal(await p.inputValue('#poseName'),'')
 await waitField('rightFingers',0,60)
 assert.ok(await action('play').isDisabled())
 await click('reset')
 await waitField('rightFingers',0,20)
 // The older format opens as before, and is saved as VRMA.
 const poses=await p.evaluate(async()=>{
   const at=async(rightFingers:XYZ)=>(await rpc('posePreview',{edit:{rightFingers}})).frame
   return {middle:await at([60,57,60]),rest:await at([20,14,20]),fist:await at([100,100,100])}
 })
 const older={version:1,duration_ms:3000,frame:poses.middle,keys:[{at_ms:0,frame:poses.rest},{at_ms:1000,frame:poses.fist}]}
 await p.setInputFiles('#poseFile',{name:'Hello.pose.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(older))})
 await waitField('rightFingers',0,60)
 assert.ok(await action('play').isEnabled())
 await p.fill('#poseDuration','1')
 await p.locator('#poseDuration').press('Enter')
 await click('play')
 await waitField('rightFingers',0,100)
 await p.waitForFunction(()=>$('#poseClock').textContent==='1.00')
 await p.setInputFiles('#poseFile',{name:'bad.json',mimeType:'application/json',buffer:Buffer.from('{"version":1,"mode":"avatar"}')})
 await p.waitForFunction(()=>$('#toast').textContent?.includes('field'))
 await pick('head')
 // The part under the pointer lights up, and so does one pointed at in the list.
 const lights=(part:string)=>p.waitForFunction(part=>[...document.querySelectorAll<HTMLElement>('[data-joint].lit')].map(b=>b.dataset.joint).join()===part,part)
 const at=async(part:string)=>{
   const box=(await p.locator(`[data-joint=${part}]`).boundingBox())!
   return {x:box.x+box.width/2,y:box.y+box.height/2}
 }
 await click('fit')
 const unlit=await p.locator('.pose-surface').evaluate((c:HTMLCanvasElement)=>{PoseEditor.restyle();return c.toDataURL()})
 const knee=await at('rightKnee'),foot=await at('rightFoot')
 await p.mouse.move((knee.x+foot.x)/2,(knee.y+foot.y)/2)
 await lights('rightKnee')
 assert.notEqual(await p.locator('.pose-surface').evaluate((c:HTMLCanvasElement)=>{PoseEditor.restyle();return c.toDataURL()}),unlit)
 if(process.env.VRCQ_POSE_SHOT)await p.screenshot({path:process.env.VRCQ_POSE_SHOT.replace('.png','-lit.png')})
 const top=await at('head')
 await p.mouse.move(top.x,top.y-16)
 await lights('head')
 await p.mouse.move(5,5)
 await lights('')
 await p.click('#poseJoint')
 await p.locator('[data-pick=leftElbow]').hover()
 await lights('leftElbow')
 await p.locator('[data-pick=leftElbow]').focus()
 await p.keyboard.press('ArrowRight')
 await p.keyboard.press('ArrowDown')
 assert.equal(await p.evaluate(()=>(document.activeElement as HTMLElement).dataset.pick),'bothHand')
 await p.keyboard.press('Escape')
 await lights('')
 // Keeping the feet in place belongs to the hips, and the choice outlasts a selection.
 assert.equal(await p.locator('#posePin').count(),0)
 await pick('hips')
 await p.locator('#posePin').uncheck()
 await pick('head')
 await pick('hips')
 assert.equal(await p.locator('#posePin').isChecked(),false)
 await p.locator('#posePin').check()
 // A hand has its fingers with it.
 await pick('leftHand')
 assert.equal(await p.locator('#poseFields input[type=number][data-part$=Fingers],#poseFields input[type=number][data-part$=Grip]').count(),6)
 await p.locator('[data-joint=leftHand][aria-pressed=true]').waitFor()
 // A foot has two rings and its toes. They bend the figure and undo together.
 await pick('leftFoot')
 assert.deepEqual(await p.locator('.pose-gimbal g:not([hidden])').evaluateAll(all=>all.map(g=>(g as SVGElement).dataset.look)),['x','z'])
 await p.locator('#poseFields input[type=number][data-part=leftToes]').fill('30')
 await waitField('leftToes',0,30)
 await p.keyboard.press('Control+z')
 // A hand shows its finger bones. One joint bends without the others.
 await pick('leftHand')
 assert.equal(await p.locator('[data-digit]:visible').count(),15)
 const joints=()=>p.locator('[data-digit-row][type=number]').evaluateAll(all=>all.map(f=>(f as HTMLInputElement).valueAsNumber))
 const relaxed=await joints()
 await p.locator('[data-digit-row="1"][type=number]').fill('90')
 await p.waitForFunction(()=>document.querySelector<HTMLInputElement>('[data-digit-row="1"][type=range]')!.value==='90')
 assert.deepEqual(await joints(),[relaxed[0],90,relaxed[2],relaxed[3]])
 await p.selectOption('#poseDigit','Ring')
 assert.notEqual((await joints())[1],90,'Every finger has its own values')
 await p.locator('[data-digit=Index1]').press('ArrowDown')
 assert.equal(await p.locator('#poseDigit').inputValue(),'Index')
 await p.waitForFunction(()=>document.querySelector<HTMLInputElement>('[data-digit-row="1"][type=range]')!.value==='95')
 // The curl still moves the whole finger, and a preset starts over.
 await p.locator('#poseFields input[type=number][data-part=leftFingers][data-axis-index="1"]').fill('100')
 await p.waitForFunction(()=>document.querySelector<HTMLInputElement>('[data-digit-row="0"][type=range]')!.value==='100')
 await click('hand:left-open')
 await p.waitForFunction(()=>+document.querySelector<HTMLInputElement>('[data-digit-row="1"][type=range]')!.value<20)
 for(let i=0;i<4;i++)await p.keyboard.press('Control+z')
 await p.waitForFunction(value=>+document.querySelector<HTMLInputElement>('[data-digit-row="1"][type=range]')!.value===value,relaxed[1])
 await pick('leftFoot')
 assert.equal(await p.locator('[data-digit]:visible').count(),0)
 // Rings around a joint turn it. The wrist has two, as the forearm does the twist.
 for(const [joint,name,part,axis] of [
   ['leftHand','z','leftHand',0],['leftHand','y','leftHand',1],['leftElbow','x','leftElbow',1],
   ['rightArm','z','rightArm',0],['leftLeg','x','leftLeg',0],['rightKnee','x','rightKnee',0],['chest','y','chest',1],['hips','z','hips',2],
   ['head','x','head',0],['head','y','head',1],['head','z','head',2]
 ] as const){
   await pick(joint)
   // Each one has a spot of its own, even where others cover it.
   const spots=await p.locator(`.pose-gimbal g[data-look=${name}] .hit`).evaluate((path:SVGPathElement)=>{
     const length=path.getTotalLength(),on=(n:number)=>path.getPointAtLength(length*n%length).matrixTransform(path.getScreenCTM()!)
     return [...Array(40).keys()].map(i=>[on(i/40),on(i/40+.02)]).filter(([at])=>document.elementFromPoint(at.x,at.y)?.matches('.hit'))
       .map(([at,next])=>({x:at.x,y:at.y,dx:next.x-at.x,dy:next.y-at.y})).filter(({dx,dy})=>Math.hypot(dx,dy)>1.5)
   })
   let spot:typeof spots[0]|undefined
   for(const at of spots){
     await p.mouse.move(at.x,at.y)
     if(await p.locator(`.pose-gimbal g.near[data-look=${name}]`).count()){spot=at;break}
   }
   assert.ok(spot,joint+' '+name+' can be grabbed')
   const field=p.locator(`#poseFields input[type=number]:not([data-xyz])[data-part=${part}][data-axis-index="${axis}"]`),before=Number(await field.inputValue())
   const far=12/Math.hypot(spot.dx,spot.dy)
   await p.mouse.move(spot.x,spot.y)
   await p.mouse.down()
   await p.mouse.move(spot.x+spot.dx*far,spot.y+spot.dy*far,{steps:3})
   await p.waitForFunction(([part,axis,before])=>Number(document.querySelector<HTMLInputElement>(`#poseFields input[type=number]:not([data-xyz])[data-part=${part}][data-axis-index="${axis}"]`)!.value)>Number(before)+4,[part,axis,before] as const)
   await p.mouse.up()
   await p.keyboard.press('Control+z')
   await p.waitForFunction(([part,axis,before])=>Number(document.querySelector<HTMLInputElement>(`#poseFields input[type=number]:not([data-xyz])[data-part=${part}][data-axis-index="${axis}"]`)!.value)===before,[part,axis,before] as const)
 }
 await pick('leftHand')
 // Orbiting the preview and using the in-game compass are separate controls.
 const lookPad=p.locator('.pose-look')
 assert.ok(await lookPad.isVisible())
 assert.ok(await p.evaluate(()=>state.cameraOpen))
 await lookPad.press('ArrowUp')
 await p.waitForFunction(()=>$('#toast').textContent?.includes('カメラを閉じてください'))
 assert.equal(await p.evaluate(async()=>(await rpc('state')).tx),initial)
 const place=()=>p.evaluate(()=>[...document.querySelectorAll<HTMLElement>('[data-joint]')].map(b=>b.style.left).join())
 const facing=await place()
 await p.locator('[data-view="-x"]').click()
 const sideways=await place()
 assert.notEqual(sideways,facing)
 // The figure is remembered, and the 3D view follows the theme while open.
 const picture=()=>p.locator('.pose-surface').evaluate((canvas:HTMLCanvasElement)=>new Promise<string>(done=>requestAnimationFrame(()=>{
   PoseEditor.restyle()
   done(canvas.toDataURL())
 })))
 const wooden=await picture()
 await show('figure')
 await p.waitForFunction(()=>snapshot.config.poseFigure==='sticks')
 assert.equal(await action('figure').getAttribute('aria-pressed'),'false')
 const sticks=await picture()
 assert.notEqual(sticks,wooden)
 const theme=(value:string)=>p.evaluate(value=>rpc('appearance',{key:'theme',value}).then(()=>poll()),value)
 for(const value of ['dark','light']){
   const drawn=await p.evaluate(()=>window.frames3d!)
   await theme(value)
   await p.waitForFunction(value=>document.documentElement.dataset.theme===value,value)
   assert.ok(await p.evaluate(()=>window.frames3d!)>drawn,'The 3D view redraws in a '+value+' theme')
   if(value==='dark')assert.notEqual(await picture(),sticks)
 }
 await show('figure')
 await p.waitForFunction(()=>snapshot.config.poseFigure==='doll')
 // Every effect gives the figure its own material and lets the window through.
 const effects=(key:string,value:string)=>p.evaluate(({key,value})=>rpc('appearance',{key,value}).then(()=>poll()),{key,value})
 const materials=new Set<string>()
 for(const value of ['liquid-glass','glass','mica','transparent','wave','crt','none']){
   await effects('effects',value)
   await p.waitForFunction(value=>document.documentElement.dataset.effects===value,value)
   materials.add(await picture())
 }
 assert.equal(materials.size,7)
 // The gaming accent keeps moving in the 3D view.
 await effects('accent','gaming')
 const colorful=await p.evaluate(()=>window.frames3d!)
 await p.waitForFunction(n=>window.frames3d!>n+4,colorful)
 await effects('accent','')
 assert.equal(await place(),sideways)
 await pick('rightHand')

 // The position is for VRChat alone. The figure and its pose stay as they are.
 await click('fit')
 const still=await place(),height=await xyz(1).count()?await xyz(1).inputValue():''
 await p.locator('input[type=number][data-shift="1"]').fill('20')
 await p.waitForFunction(()=>state.pose.shift[1]>.1)
 assert.equal(await xyz(1).count()?await xyz(1).inputValue():'',height)
 // One button brings it back.
 await p.locator('input[type=number][data-shift="0"]').fill('30')
 await p.locator('input[type=number][data-shift="2"]').fill('-10')
 await p.waitForFunction(()=>state.pose.shift[0]>.2&&state.pose.shift[2]<-.05&&state.pose.shift[1]>.1)
 assert.equal(await place(),still,'The figure stays in the middle')
 await click('center')
 await p.waitForFunction(()=>state.pose.shift.every(n=>n===0))
 assert.ok(await action('center').isDisabled())
 // The actions stay left of the 3D view and the controls right of it, at any width.
 for(const width of [588,760,1060,1500]){
   await p.setViewportSize({width,height:720})
   assert.ok(await lookPad.evaluate(pad=>{
     const b=pad.getBoundingClientRect()
     const grab=([x,y]:number[])=>document.elementFromPoint(b.left+b.width*x!,b.top+b.height*y!)===pad
     return [[.5,.08],[.92,.5],[.08,.5]].every(grab)&&!grab([.5,.5])
   }),'The arrows around the head can be grabbed and leave the head free at '+width)
   const [left,middle,right]=await Promise.all(['.pose-list','#poseStage','.pose-inspector'].map(async selector=>(await p.locator(selector).boundingBox())!))
   assert.ok(left!.x+left!.width<=middle!.x&&middle!.x+middle!.width<=right!.x&&Math.abs(left!.height-middle!.height)<1&&Math.abs(right!.height-middle!.height)<1,'Three columns at '+width)
   assert.equal(await p.locator('.pose-entry').evaluateAll(all=>new Set(all.map(el=>Math.round(el.getBoundingClientRect().left))).size),1,'One column of animations at '+width)
   assert.ok(await p.evaluate(()=>['.pose-list','#poseClips','.pose-inspector','.pose-view'].every(s=>$(s).scrollWidth<=$(s).clientWidth+1)),'Nothing is cut off at '+width)
 }
 await p.setViewportSize({width:1060,height:720})
 // A title appears on the app's own surface, and comes back once the pointer leaves.
 const title=await action('sync').getAttribute('title')
 await action('sync').hover()
 await p.locator('#tip:popover-open').waitFor()
 assert.equal(await p.locator('#tip').textContent(),title)
 assert.equal(await action('sync').getAttribute('title'),null,'The system shows no second one')
 await p.mouse.move(5,5)
 await p.locator('#tip').waitFor({state:'hidden'})
 assert.equal(await action('sync').getAttribute('title'),title)
 // The lines beside the 3D view size its neighbors, which reach the bottom and stay as left.
 const boxes=()=>Promise.all(['.pose-list','#poseStage','.pose-inspector','.pose-part'].map(async selector=>(await p.locator(selector).boundingBox())!))
 const pull=async(edge:string,by:number)=>{
   const line=(await p.locator('.column-edge.'+edge).boundingBox())!,x=line.x+line.width/2,y=line.y+200
   await p.mouse.move(x,y)
   await p.mouse.down()
   await p.mouse.move(x+by,y,{steps:4})
   await p.mouse.up()
 }
 const shows=(selector:string)=>p.locator(selector).first().isVisible()
 await pick('head')
 const [list,stage,controls,part]=await boxes()
 assert.ok(Math.abs(part!.y+part!.height-stage!.y-stage!.height)<1,'The controls reach the bottom')
 await pull('poseList',50)
 await pull('poseInspector',-40)
 await p.waitForFunction(n=>Math.abs(snapshot.config.sidebar.widths.poseInspector!-n)<=1,controls!.width+40)
 const [wider,narrow,wide]=await boxes()
 assert.ok(Math.abs(wider!.width-list!.width-50)<=1&&Math.abs(wide!.width-controls!.width-40)<=1&&Math.abs(stage!.width-narrow!.width-90)<=2)
 // A column stops at its least width and never closes.
 await pull('poseInspector',500)
 await p.waitForFunction(()=>snapshot.config.sidebar.widths.poseInspector===206)
 assert.ok(await shows('.pose-inspector'))
 await pull('poseList',900)
 assert.ok((await boxes())[1]!.width>=169,'The 3D view keeps its least width')
 for(const edge of ['poseList','poseInspector'])await p.locator('.column-edge.'+edge).dblclick()
 await p.waitForFunction(()=>!Object.keys(snapshot.config.sidebar.widths).length)
 assert.ok(Math.abs((await boxes())[0]!.width-list!.width)<=1)
 await pick('rightHand')
 // The groups that need the Unity package say so. The built-in one does not.
 assert.equal(await p.locator('.pose-info').count(),2)
 assert.ok((await p.locator('.pose-info').first().boundingBox())!.width<24,'The mark is only as wide as its icon')
 await p.locator('.pose-info').first().click()
 assert.equal(await p.locator('.pose-needs:popover-open').innerText(),'VRCQ for Unity が必要な機能です')
 if(process.env.VRCQ_POSE_SHOT)await p.screenshot({path:process.env.VRCQ_POSE_SHOT})
 await p.keyboard.press('Escape')
 // Sync is the only control for sending.
 assert.equal(await action('output').count()+await p.locator('#poseEditor [data-action="pose:stop"]').count(),0)
 assert.equal(await p.evaluate(async()=>(await rpc('state')).tx),initial)
 // The first animation asks how to send. Declining leaves only the preview.
 const playing=()=>p.locator('#poseClips [aria-pressed=true]').evaluateAll(list=>list.map(b=>(b as HTMLElement).dataset.action))
 await click('clip:b-wave')
 await p.locator('#poseCount').waitFor()
 await p.locator('dialog [data-action=cancel]').click()
 assert.deepEqual(await playing(),['pose:clip:b-wave'])
 const swing=await xyz(0).inputValue()
 await p.waitForFunction(v=>document.querySelector<HTMLInputElement>('input[type=number][data-xyz][data-axis-index="0"]')!.value!==v,swing)
 await click('clip:b-wave')
 assert.deepEqual(await playing(),[])
 assert.equal(await p.evaluate(async()=>(await rpc('state')).tx),initial)
 await click('sync')
 await p.selectOption('#poseCount','3')
 await p.click('#poseStart')
 await p.waitForFunction(()=>state.pose.mode==='trackers')
 assert.equal(await action('sync').getAttribute('aria-pressed'),'true')
 // New tracker settings restart the output with them.
 const session=await p.evaluate(()=>state.pose.session!)
 await click('trackers')
 await p.selectOption('#poseCount','6')
 await p.click('#poseStart')
 await p.waitForFunction(n=>state.pose.mode==='trackers'&&state.pose.session!>n,session)
 await click('clip:b-sit')
 await p.waitForFunction(()=>state.pose.clip==='b-sit'&&state.pose.mode==='trackers')
 await p.click('[data-action="go:camera"]')
 // No other page offers to stop it. Sync does.
 assert.equal(await p.locator('[data-action="pose:stop"]').count(),0)
 await p.waitForTimeout(300)
 assert.equal(await p.evaluate(()=>state.pose.mode),'trackers')
 await p.click('[data-action="go:pose"]')
 await hand.waitFor()
 // Each control over the figure can be turned off, and stays off.
 await pick('eyes')
 await p.evaluate(()=>rpc('direct',{name:'/tracking/eye/CenterPitchYaw',value:[5,5],generation:state.generation}))
 await p.waitForFunction(()=>state.gaze)
 await show('show:eyes')
 await p.waitForFunction(()=>!state.gaze)
 assert.equal(await p.locator('#poseJoint').getAttribute('value'),'head')
 assert.ok(!await shows('[data-eye="0"]')&&await shows('[data-joint=head]'))
 await pick('rightHand')
 assert.ok(await shows('.pose-held'))
 for(const id of ['held','view','walk'])await show('show:'+id)
 await p.waitForFunction(()=>snapshot.config.poseHidden.join()==='eyes,held,view,walk')
 for(const selector of ['.pose-held','.pose-look','.pose-walk'])assert.ok(!await shows(selector),selector)
 assert.equal(await p.locator('.pose-gimbal g:not([hidden])').count(),2)
 for(const id of ['eyes','held','view','walk'])await show('show:'+id)
 await p.waitForFunction(()=>!snapshot.config.poseHidden.length)
 assert.ok(await shows('.pose-held')&&await shows('[data-eye="0"]'))
 await p.keyboard.press('Escape')
 // W, A, S and D walk while this page is open, but not while a name is typed.
 const held=(path:string,down:boolean)=>p.waitForFunction(async([path,down])=>(await rpc('state')).held.includes(path as string)===down,[path,down] as const)
 await hand.focus()
 await p.keyboard.down('w')
 await held('/input/MoveForward',true)
 await p.keyboard.up('w')
 await held('/input/MoveForward',false)
 await click('sync')
 await p.waitForFunction(()=>state.pose.mode===null)
 // Stopping turns Sync off. Its button starts again, and a stopped clip leaves it on.
 await p.waitForTimeout(1700)
 assert.equal(await p.evaluate(()=>state.pose.mode),null)
 await p.click('[data-action="go:pose"]')
 await hand.waitFor()
 await click('sync')
 await p.waitForFunction(()=>state.pose.mode==='trackers')
 await click('clip:b-nod')
 await p.waitForFunction(()=>state.pose.clip==='b-nod')
 // VRChat can restore an emote independently of the synchronized pose.
 const synced=await p.evaluate(()=>state.pose.session)
 await p.evaluate(()=>rpc('direct',{name:'/avatar/parameters/VRCEmote',value:[6],generation:state.generation}))
 await p.locator('[data-action="pose:clip:e-6"][aria-pressed=true]').waitFor()
 assert.deepEqual(await playing(),['pose:clip:e-6','pose:clip:b-nod'])
 await click('clip:e-6')
 await p.waitForFunction(()=>state.params.VRCEmote===0)
 assert.equal(await p.evaluate(()=>state.pose.session),synced)
 assert.deepEqual(await playing(),['pose:clip:b-nod'])
 await click('clip:b-nod')
 await p.waitForFunction(()=>!state.pose.clip&&state.pose.mode==='trackers')
 await click('sync')
 await p.waitForFunction(()=>state.pose.mode===null)
 // Another click starts it normally, and a second one stops it.
 await click('clip:e-6')
 await p.waitForFunction(()=>state.pose.clip==='e-6'&&state.params.VRCEmote===6)
 await click('clip:e-6')
 await p.waitForFunction(()=>state.pose.mode===null&&state.params.VRCEmote===0)
 assert.deepEqual(await playing(),[])
 await p.click('[data-action="go:pose"]')
 await hand.waitFor()
 // From then on a single click sends, and another one switches or stops.
 const live=(name:string|null)=>p.waitForFunction(name=>state.pose.clip===name,name)
 for(const name of ['b-dance','b-clap']){
   await click('clip:'+name)
   await live(name)
   assert.deepEqual(await playing(),['pose:clip:'+name])
   assert.equal(await p.evaluate(()=>state.pose.mode),'trackers')
 }
 // The clip goes on while another page is open, and is picked up again.
 await p.click('[data-action="go:camera"]')
 await p.waitForTimeout(1700)
 assert.equal(await p.evaluate(async()=>(await rpc('state')).pose.clip),'b-clap')
 await p.click('[data-action="go:pose"]')
 await hand.waitFor()
 await p.locator('[data-action="pose:clip:b-clap"][aria-pressed=true]').waitFor()
 await p.waitForFunction(()=>+document.querySelector<HTMLInputElement>('#poseTime')!.value>0)
 // Editing takes over from the clip without ending the output.
 await click('reset')
 await live(null)
 assert.equal(await p.evaluate(()=>state.pose.mode),'trackers')
 assert.deepEqual(await playing(),[])
 // Saved poses are in the list too.
 await click('clip:s-0')
 await live('Hello 2.vrma')
 await click('clip:s-0')
 await live(null)
 assert.equal(await p.evaluate(()=>state.pose.mode),null)
 // A key moves to the last animation that asks for it.
 const keyOf=(id:string)=>action('bind:'+id)
 await keyOf('b-wave').click()
 // An animation without a key records at once. Two quick presses count as two.
 await p.locator('#poseKey.recording').waitFor()
 await p.keyboard.press('a')
 await p.keyboard.press('Space')
 await p.keyboard.press('Space')
 await p.keyboard.press('Escape')
 // It repeats until the next press, or plays a set number of times.
 assert.ok(await p.locator('#poseKeyTimes').isDisabled())
 await p.selectOption('#poseKeyMode','times')
 await p.fill('#poseKeyTimes','3')
 assert.deepEqual(await p.locator('#poseKey').evaluate((el:HTMLButtonElement)=>[el.value,el.dataset.taps]),['Space','2'])
 await p.click('#poseKeySave')
 await p.waitForFunction(()=>state.config.poseKeys[0]?.taps===2&&state.config.poseKeys[0].times===3&&state.config.input)
 assert.equal(await keyOf('b-wave').innerText(),'␣×2')
 await keyOf('b-bow').click()
 await p.locator('#poseKey.recording').waitFor()
 await p.keyboard.press('Space')
 await p.keyboard.press('Space')
 assert.match(await p.locator('#poseKeyNote').innerText(),/Wave|手を振る/)
 await p.click('#poseKeySave')
 await p.waitForFunction(()=>state.config.poseKeys.length===1&&state.config.poseKeys[0].clip==='b-bow')
 assert.equal(await keyOf('b-wave').innerText(),'')
 // Something else, such as a key in VRChat, can start a clip too.
 await p.evaluate(async()=>{const clip=await rpc('poseClip',{name:'b-nod'});await rpc('posePlay',{name:'b-nod',generation:state.generation,mode:'trackers',count:3,clip})})
 await p.locator('[data-action="pose:clip:b-nod"][aria-pressed=true]').waitFor()
 await click('clip:b-nod')
 await live(null)
 await p.locator('#poseStage[aria-busy=true]').waitFor({state:'hidden'})
 const before=+await xyz(1).inputValue()
 await p.evaluate(async()=>{await rpc('direct',{name:'/avatar/eyeheight',value:[.8],generation:state.generation})})
 await p.waitForFunction(()=>Math.abs((state.pose.eyeHeight??0)-.8)<.001)
 await p.waitForTimeout(100)
 assert.ok(Math.abs(+await xyz(1).inputValue()-before/2)<.1,'runtime eye height rescales wrist coordinates')
 for(const width of [568,759,760,1008,1700]){
   await p.setViewportSize({width,height:512})
   assert.ok(await p.evaluate(()=>$('main').scrollWidth<=$('main').clientWidth+1),'pose layout at '+width)
 }
 // The window never gets narrower than this with the sidebar open.
 await resize({width:708,height:480})
 assert.ok(await p.evaluate(()=>$('main').scrollWidth<=$('main').clientWidth+1))
 assert.deepEqual(errors,[])
 await p.close()
})
