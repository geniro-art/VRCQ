// node tests/ui.ts <path to cargo-built preview> [screenshot directory]
import {chromium} from 'playwright'
import {spawn,execFileSync} from 'node:child_process'
import {createInterface} from 'node:readline'
import udp from 'node:dgram'
import assert from 'node:assert/strict'
import fs from 'node:fs'
const screenshots='build/work/screenshots/app'
const [bin,dir=process.env.VRCQ_SCREENSHOTS==='1'?screenshots:'']=process.argv.slice(2)
const html=execFileSync(bin,['html'],{encoding:'utf8'})
assert.match(html,/id="caption" title="VRCQ \d+\.\d+\.\d+"/)
assert.doesNotMatch(html,/X-VRCQ-Ready|connect-src 'self'|\/\*(?:STYLES|VERSION|CODE|OSC_GUIDE|VRCHAT_ICON)\*\//)
if(dir)fs.mkdirSync(dir,{recursive:true})
async function main(){
 const browser=await chromium.launch({executablePath:process.env.CHROME})
 const p=await browser.newPage({locale:'ja-JP',viewport:{width:840,height:612}})
 const server=spawn(bin,[],{stdio:['pipe','pipe','inherit']})
 const socket=udp.createSocket('udp4')
 type DesktopReply={data:UiState;error?:string}
 let keepAlive:NodeJS.Timeout|undefined
 const errors:string[]=[],packets:Buffer[]=[],q:((reply:DesktopReply)=>void)[]=[]
 try{
 await new Promise<void>(r=>socket.bind(0,'127.0.0.1',r))
 socket.on('message',m=>packets.push(m))
 p.on('pageerror',e=>errors.push(e.message))
 p.setDefaultTimeout(3200)
 createInterface({input:server.stdout}).on('line',line=>q.shift()!(JSON.parse(line)))
 const call=(v:object)=>new Promise<DesktopReply>(r=>{q.push(r);server.stdin.write(JSON.stringify(v)+'\n')})
 // Simulate window actions here. Startup uses the engine's isolated test profile.
 const frame={pinned:false,maximized:false,backdrop:false}
 const commands:string[]=[]
 const updates:(string|undefined)[]=[]
 let uninstalls=0
 let cloud:UiState['hotReload']|undefined
 let remember:boolean|undefined
 let clients:Partial<UiState>={}
 await p.exposeFunction('exchange',async (v:{op:string;action:string;version?:string;remember?:boolean;qr?:boolean})=>{
   if(cloud&&v.op==='linkCloud'){
     remember=v.remember
     if(v.qr){
       cloud={status:'pending',code:'TEST-123',qr:{size:21,path:'M0 0h7v7h-7zM14 0h7v7h-7zM0 14h7v7h-7z'}}
       return {data:null}
     }
     cloud={status:'pending',signingIn:true}
     return {data:null}
   }
   if(cloud&&v.op==='openCloud'){
     cloud={status:'linked',linked:true,transient:!remember}
     return {data:null}
   }
   if(cloud&&v.op==='unlinkCloud'){
     cloud={status:'unlinked'}
     return {data:null}
   }
   if(v.op==='update'){
     updates.push(v.version)
     if(v.version)return {error:'signature'}
     return {data:{version:'1.2.3',portable:false}}
   }
   if(v.op==='uninstall')return {error:++uninstalls===1?'shooting':'start'}
   if(v.op==='window'){
     commands.push(v.action)
     if(v.action==='pin')frame.pinned=!frame.pinned
     if(v.action==='maximize')frame.maximized=!frame.maximized
     return {data:null}
   }
   const reply=await call(v)
   if(v.op==='state')Object.assign(reply.data,{window:frame},clients)
   if(v.op==='state'&&cloud)reply.data.hotReload=cloud.linked&&reply.data.config.hotReload
     ? {...cloud,status:'watching',version:42}:cloud
   return reply
 })
 await p.addInitScript(()=>{window.ipc={postMessage:msg=>{const req=JSON.parse(msg);window.exchange(req).then(r=>window.receive(req.id,r))}}})
 await p.goto('about:blank')
 await p.setContent(html)
 const snap=(key:string)=>dir?p.screenshot({path:dir+'/'+key+'.png'}):undefined
 const b=(a:string)=>p.locator('[data-action="'+a+'"]').first()
 const click=(a:string)=>b(a).click()
 const getState=async()=> (await call({op:'state'})).data
 const checkWidth=async (page:string)=>{
   assert.equal(await p.locator('#titlebar #connection > .chain').count(),1)
   assert.equal(await p.locator('[data-action="pause"],[data-action="refresh"]').count(),0)
   assert.ok(await p.evaluate(()=>$('main').scrollWidth<=$('main').clientWidth+1),page+' horizontal overflow')
   assert.ok(await p.evaluate(()=>document.body.scrollWidth<=innerWidth&&[...document.querySelectorAll('header button')].every(b=>b.scrollHeight<=b.clientHeight+1)),page+' header overflow')
 }
 // Pages that need VRChat show only the connection view, under the same navigation.
 const checkOffline=async()=>{
   const tabs=await p.locator('header nav button').allTextContents()
   assert.equal(tabs.length,6)
   for(const page of ['avatar','expressions','camera','parameters','deck']){
     await click('go:'+page)
     assert.equal(await b('go:'+page).getAttribute('aria-current'),'page')
     assert.deepEqual(await p.locator('#content > *').evaluateAll(nodes=>nodes.map(el=>el.id)),['welcome'],page)
     assert.ok(await p.locator('#welcome img').isVisible())
     assert.deepEqual(await p.locator('header nav button').allTextContents(),tabs)
     await checkWidth('offline '+page)
     await checkHeight('offline '+page)
     await snap('Offline-'+page)
   }
 }
 const checkHeight=async (page:string)=>{
   assert.ok(await p.evaluate(()=>$('main').scrollHeight<=$('main').clientHeight+1),page+' vertical overflow')
 }
 const welcome=p.locator('#welcome')
 await welcome.waitFor()
 const guide=p.locator('.osc-guide:visible')
 const initial=await getState()
 assert.equal(initial.config.osc,true)
 assert.equal(initial.config.hotReload,false)
 assert.ok(initial.receive>0)
 assert.equal(initial.connected,false)
 assert.equal(initial.tx,0)
 assert.equal(await guide.count(),0)
 assert.equal((await welcome.textContent())?.trim(),'')
 assert.ok(await welcome.locator('img').evaluate(e=>e.clientWidth>40))
 await checkWidth('OSC setup')
 await checkHeight('OSC setup')
 await p.setViewportSize({width:1080,height:541})
 await checkHeight('wide OSC setup')
 await p.setViewportSize({width:840,height:612})
 assert.equal(await b('osc').count(),0)
 const link=b('connection')
 const connection=p.locator('#connection')
 assert.equal(await link.getAttribute('aria-label'),'VRChat に接続')
 assert.equal(await link.getAttribute('role'),'switch')
 assert.equal(await link.getAttribute('aria-checked'),'true')
 assert.equal(await connection.getAttribute('data-status'),'waiting')
 assert.equal(await p.locator('#connectionStatus').textContent(),'接続待ち')
 assert.equal(await p.locator('#connectionStatus').evaluate(el=>getComputedStyle(el).clipPath),'inset(50%)')
 assert.equal(await p.locator('header .status,header #connection').count(),0)
 assert.equal((await link.textContent())?.trim(),'')
 assert.equal((await p.locator('#caption').textContent())?.trim(),'')
 assert.equal(await connection.locator('img').getAttribute('src'),'data:image/png;base64,'+fs.readFileSync('ui/vrchat.png').toString('base64'))
 assert.deepEqual(await connection.locator('svg,img').evaluateAll(els=>els.map(el=>[el.clientWidth,el.clientHeight])),[[20,20],[20,20],[20,20]])
 assert.ok(await p.evaluate(()=>{
   const rect=(selector:string)=>$(selector).getBoundingClientRect()
   const q=rect('#caption'),chain=rect('#link svg'),vrc=rect('#connection img')
   return q.right<chain.left&&chain.left-q.right===vrc.left-chain.right&&q.top===vrc.top
     &&vrc.right<innerWidth/2&&rect('[data-action="window:pin"]').left>innerWidth/2
 }))
 // The VRChat mark shows the game starting, then its avatar loading.
 const mark=connection.locator('.client-icon')
 for(const [phase,title,next] of [
   ['starting','起動中',{runningProfiles:[],startingProfiles:[0]}],
   ['loading','アバターを読み込み中',{runningProfiles:[0],startingProfiles:[0],loadingProfiles:[0]}]
 ] as const){
   clients=next as unknown as Partial<UiState>
   await p.locator('#connection .client-icon[data-phase='+phase+']').waitFor()
   assert.ok((await mark.getAttribute('title'))!.startsWith(title))
   assert.equal(await p.locator('#connectionStatus').textContent(),title)
   assert.equal(await mark.locator('circle').count(),3)
   assert.equal(await mark.isDisabled(),phase==='starting')
   assert.ok(await p.locator('#alert').isHidden())
   await snap('Vrc-'+phase)
 }
 clients={}
 await p.waitForFunction(()=>!document.querySelector('.client-icon svg'))
 assert.equal(await p.locator('header > nav:first-child').count(),1)
 assert.deepEqual(await p.locator('header nav button').allTextContents(),['専用ギミック','アバター','Expression Menu','カメラ','パラメータ','設定'])
 assert.ok(!(await p.locator('header').textContent()??"").includes('VRCQ'))
 assert.equal(await p.locator('.subnav').count(),0)
 assert.equal(await b('go:deck').getAttribute('aria-current'),'page')
 assert.equal(await b('go:library').count(),0)
 assert.equal(await p.locator('.profile').count(),0)
 assert.equal(await b('keys').count(),0)
 await snap('Home')
 await checkOffline()
 const pin=b('window:pin')
 const checkPin=async (on:boolean)=>{
   assert.equal(await pin.getAttribute('aria-pressed'),String(on))
   const style=await pin.evaluate(button=>{
     const {backgroundColor,outlineStyle}=getComputedStyle(button)
     const {fill,stroke}=getComputedStyle(button.querySelector('svg')!)
     return {backgroundColor,outlineStyle,fill,stroke}
   })
   assert.equal(style.backgroundColor,'rgba(0, 0, 0, 0)')
   assert.equal(style.outlineStyle,'none')
   assert.equal(style.fill,on?style.stroke:'none')
 }
 assert.equal(await pin.getAttribute('title'),'常に前面に表示')
 await checkPin(false)
 const rect=await pin.boundingBox(), min=await b('window:minimize').boundingBox()
 assert.ok(rect&&min)
 assert.equal(rect.x+rect.width,min.x)
 assert.equal(rect.y,min.y)
 await click('window:pin')
 await p.waitForFunction(()=>state.window!.pinned)
 await checkPin(true)
 await p.mouse.move(200,100)
 await snap('Pinned')
 await click('window:maximize')
 await p.waitForFunction(()=>state.window!.maximized)
 assert.equal(await b('window:maximize').getAttribute('aria-label'),'元に戻す')
 assert.ok(await p.locator('#top-edge').isHidden())
 await click('window:maximize')
 await p.waitForFunction(()=>!state.window!.maximized)
 await click('window:minimize')
 assert.equal((await getState()).receive,initial.receive)
 assert.deepEqual((await getState()).presets,[{name:'Basic',active:false},{name:'Sample',active:false}])
 await click('go:settings')
 assert.match(await p.locator('.general h3').first().textContent()??'',/^VRCQ \d+\.\d+\.\d+/)
 assert.equal(await p.locator('.general h3').nth(1).textContent(),'表示言語')
 assert.equal(await b('unity').count(),0)
 assert.equal(await b('focusKey').textContent(),'Ctrl + Shift + Q')
 await click('focusKey')
 await p.locator('#focusSelect').selectOption('F8')
 await p.locator('#focusModifiers button').getByText('Ctrl').click()
 await p.locator('#focusModifiers button').getByText('Shift').click()
 await snap('FocusKey')
 await p.locator('#focusSave').click()
 await p.waitForFunction(()=>state.config.focusKey==='F8')
 assert.equal(await b('focusKey').textContent(),'F8')
 await click('focusKey')
 await p.locator('#focusSelect').selectOption('Q')
 assert.ok(await p.locator('#focusSave').isDisabled())
 await click('cancel')
 assert.equal(await b('focusKey').textContent(),'F8')
 await click('focusKey')
 await p.locator('#focusSelect').selectOption('')
 await p.locator('#focusSave').click()
 await p.waitForFunction(()=>state.config.focusKey==='')
 assert.equal(await b('focusKey').textContent(),'オフ')
 await click('focusKey')
 await click('focusDefault')
 await p.locator('#focusSave').click()
 await p.waitForFunction(()=>state.config.focusKey==='Ctrl+Shift+Q')
 await click('go:appearance')
 assert.deepEqual(await p.locator('#themeSelect option').allTextContents(),['システム','ライト','ダーク'])
 const language=p.locator('#languageSelect')
 const checkEffectSizes=async()=>assert.ok(await p.locator('[data-layer="effects"] button').evaluateAll(buttons=>{
   const boxes=buttons.map(b=>b.getBoundingClientRect())
   return boxes.length>0&&boxes.every(r=>Math.abs(r.width-boxes[0].width)<1&&r.height===boxes[0].height)
 }),'All appearance effects should use the same button size')
 await checkEffectSizes()
 assert.equal(await b('appearance:effects:none').getAttribute('aria-pressed'),'true')
 assert.equal(await p.locator('#accentPicker').inputValue(),'#ff9826')
 assert.equal(await p.locator('#themeSelect').inputValue(),'system')
 assert.equal(await p.locator('.swatch').count(),12)
 const captionIcon=async()=>{
   const icon=await p.locator('#caption svg').evaluate(svg=>{
     const [outline,inset,q]=svg.querySelectorAll('path')
     return {edge:getComputedStyle(outline).fill,background:getComputedStyle(inset).fill,
       letter:getComputedStyle(q).stroke,accent:getComputedStyle($('nav [aria-current]')).color,ink:getComputedStyle($('#caption')).color}
   })
   assert.equal(icon.edge,icon.accent)
   assert.equal(icon.letter,icon.ink)
   return icon.background
 }
 const lightIcon=await captionIcon()
 const light=await p.evaluate(()=>getComputedStyle(document.documentElement).backgroundColor)
 await p.emulateMedia({colorScheme:'dark'})
 await p.waitForFunction(()=>document.documentElement.dataset.theme==='dark')
 assert.notEqual(await captionIcon(),lightIcon)
 await p.emulateMedia({colorScheme:'light'})
 await p.waitForFunction(()=>document.documentElement.dataset.theme==='light')
 assert.equal(await captionIcon(),lightIcon)
 await p.locator('#themeSelect').selectOption('dark')
 await p.waitForFunction(()=>document.documentElement.dataset.theme==='dark')
 assert.notEqual(await p.evaluate(()=>getComputedStyle(document.documentElement).backgroundColor),light)
 assert.equal(await p.locator('#themeSelect').inputValue(),'dark')
 await click('appearance:palette:neon')
 await click('appearance:style:round')
 await click('appearance:effects:liquid-glass')
 await p.waitForFunction(()=>snapshot.config.appearance.effects==='liquid-glass')
 assert.deepEqual((await getState()).config.appearance,{theme:'dark',palette:'neon',accent:'',style:'round',effects:'liquid-glass'})
 const checkBackdrop=async()=>{
   assert.ok(await p.locator('#titlebar,header,.panel,.subnav,#take').evaluateAll(nodes=>nodes.some(el=>el.matches('.panel'))&&nodes.every(el=>{
     const css=getComputedStyle(el),clear='rgba(0, 0, 0, 0)'
     return css.backgroundColor===clear&&css.backgroundImage==='none'&&css.backdropFilter==='none'&&css.boxShadow==='none'
       &&(!el.matches('.panel,.subnav,#take')||(css.borderTopWidth==='1px'&&css.borderTopColor!==clear))
   })),'The window backdrop must show through the header, tabs and outlined cards')
 }
 await checkBackdrop()
 assert.equal(await p.evaluate(()=>getComputedStyle(document.documentElement).getPropertyValue('--accent').trim()),'#43a5ff')
 frame.backdrop=true
 await p.waitForFunction(()=>document.documentElement.hasAttribute('data-backdrop'))
 await p.setViewportSize({width:590,height:893})
 await click('appearance:effects:glass')
 await p.waitForFunction(()=>snapshot.config.appearance.effects==='glass')
 await checkBackdrop()
 assert.ok(await p.evaluate(()=>{
   const root=getComputedStyle(document.documentElement)
   return root.backgroundImage.includes('linear-gradient')&&root.getPropertyValue('--accent').trim()==='#43a5ff'
     &&document.body.getBoundingClientRect().height===innerHeight&&$('main').getBoundingClientRect().bottom===innerHeight
 }),'Glass must continue through the title bar, tabs and resized page')
 await snap('GlassTall')
 await p.setViewportSize({width:840,height:612})
 frame.backdrop=false
 await click('appearance:effects:liquid-glass')
 await p.waitForFunction(()=>!document.documentElement.hasAttribute('data-backdrop'))
 const hex=p.locator('#accentHex'),picker=p.locator('#accentPicker')
 const pressAccent=async(color:string)=>{
   await click('appearance:accent:'+color)
   await p.waitForFunction(value=>snapshot.config.appearance.accent===value,color)
 }
 const neonIcon=await captionIcon()
 await pressAccent('#ec4899')
 assert.notEqual(await captionIcon(),neonIcon)
 assert.equal(await picker.inputValue(),'#ec4899')
 await click('appearance:palette:classic')
 await p.waitForFunction(()=>snapshot.config.appearance.palette==='classic')
 assert.equal(await hex.inputValue(),'#EC4899')
 await hex.fill('#123ABC')
 await hex.press('Enter')
 await p.waitForFunction(()=>snapshot.config.appearance.accent==='#123abc')
 assert.equal(await picker.inputValue(),'#123abc')
 await picker.fill('#000000')
 await p.waitForFunction(()=>snapshot.config.appearance.accent==='#000000')
 assert.notEqual(await p.evaluate(()=>getComputedStyle(document.documentElement).getPropertyValue('--accent-ink').trim()),'#000000')
 await pressAccent('#ffffff')
 assert.equal(await picker.inputValue(),'#ffffff')
 await pressAccent('gaming')
 const hue=()=>p.evaluate(()=>getComputedStyle($('nav [aria-current]')).color)
 const firstHue=await hue()
 await p.waitForFunction(color=>getComputedStyle($('nav [aria-current]')).color!==color,firstHue)
 await p.emulateMedia({reducedMotion:'reduce'})
 assert.equal(await p.evaluate(()=>getComputedStyle(document.documentElement).animationName),'none')
 await p.emulateMedia({reducedMotion:null})
 await click('appearance:palette:neon')
 await pressAccent('')
 assert.equal(await p.locator('html').getAttribute('data-gaming'),null)
 assert.equal(await captionIcon(),neonIcon)
 assert.equal(await picker.inputValue(),'#43a5ff')
 assert.equal(await p.locator('html').getAttribute('data-custom-accent'),null)
 clients={connected:true}
 await p.waitForFunction(()=>state.connected)
 await click('go:camera')
 await checkBackdrop()
 const checkOutlines=async(selector:string)=>{
   assert.ok(await p.locator(selector).evaluateAll(nodes=>nodes.length>0&&nodes.every(el=>{
     const outlined=(css:CSSStyleDeclaration)=>css.backgroundImage==='none'&&css.backgroundColor==='rgba(0, 0, 0, 0)'
       &&css.borderTopWidth!=='0px'&&css.borderTopColor!=='rgba(0, 0, 0, 0)'
     return outlined(getComputedStyle(el))&&(!el.matches('.switch')||outlined(getComputedStyle(el,'::before')))
   })),'Transparent controls with visible outlines: '+selector)
 }
 await checkOutlines('#cameraLinks button,#cameraResolution select')
 assert.ok(await b('camera:photo').evaluate(el=>{
   const css=getComputedStyle(el)
   return css.borderTopColor===css.color&&css.color===getComputedStyle(el.querySelector('svg')!).stroke
 }),'Take photo has a matching accent outline, label and icon')
 assert.ok(await p.locator('#photoDelay').evaluate(el=>{
   const style=getComputedStyle(el)
   return style.getPropertyValue('--knob-radius').trim()==='50%'&&
     style.getPropertyValue('--thumb-edge').includes('2px solid')&&
     style.getPropertyValue('--thumb-shadow').trim()!=='none'&&style.getPropertyValue('--rail').includes('color-mix')
 }),'Liquid Glass lights the slider outline and track')
 await click('go:settings')
 await click('go:appearance')
 await click('appearance:style:sharp')
 await click('go:avatar')
 assert.ok(await p.locator('input[type=range]').evaluateAll(nodes=>nodes.length>1&&nodes.every(el=>{
   const css=getComputedStyle(el)
   return css.getPropertyValue('--track-radius').trim()==='0px'&&css.getPropertyValue('--knob-radius').trim()==='0px'
 })))
 clients={}
 await p.waitForFunction(()=>!state.connected)
 await welcome.waitFor()
 await click('go:settings')
 await checkOutlines('.general .switch,#focusKey')
 assert.deepEqual(await b('keys').evaluate(el=>{
   const r=el.getBoundingClientRect(),knob=getComputedStyle(el,':before')
   const hit=[[r.left-3,r.top+10],[r.right+3,r.top+10],[r.left+18,r.top-2],[r.left+18,r.bottom+2]]
   return [r.width,r.height,knob.width,knob.borderTopLeftRadius,hit.every(([x,y])=>document.elementFromPoint(x,y)===el)]
 }),[36,20,'14px','0px',true])
 await click('go:appearance')
 await click('appearance:style:round')
 await snap('Appearance')
 await p.setViewportSize({width:590,height:512})
 await checkWidth('small appearance')
 await checkHeight('small appearance')
 await checkEffectSizes()
 await snap('AppearanceSmall')
 for(const layer of ['palette','style','effects']){
   for(const button of await p.locator('[data-layer="'+layer+'"] button').all()){
     await button.click()
     assert.equal(await button.getAttribute('aria-pressed'),'true')
     if(layer==='effects'){
       await checkBackdrop()
       const image=await p.locator('html').evaluate(el=>getComputedStyle(el).backgroundImage)
       const effect=await button.getAttribute('value')
       if(effect==='none')assert.equal(image,'none')
       else assert.ok(image.includes(effect==='crt'?'repeating-linear-gradient':'gradient'),'Window effect '+effect)
     }
   }
 }
 await click('appearance:palette:vrcq')
 await click('appearance:style:default')
 await click('appearance:effects:none')
 await click('go:general')
 assert.equal(await b('keys').evaluate(el=>getComputedStyle(el).backgroundImage),'none')
 await checkWidth('small settings')
 await checkHeight('small settings')
 await snap('SettingsDarkSmall')
 assert.equal(await b('go:updates').count(),0)
 assert.equal(await p.locator('.general>.panel:first-child>.setting:first-child').getAttribute('id'),'updates')
 assert.deepEqual(updates,[])
 const checkRow=await p.locator('#updates').evaluate(el=>[el.parentElement!.children.length,el.getBoundingClientRect().height])
 await click('update:check')
 // The update replaces the check button in the same row.
 await p.locator('#updates [data-action="update:apply"]').waitFor()
 assert.equal(await b('update:check').count(),0)
 assert.deepEqual(await p.locator('#updates').evaluate(el=>[el.parentElement!.children.length,el.getBoundingClientRect().height]),checkRow)
 assert.deepEqual(updates,[undefined])
 assert.match(await p.locator('main').innerText(),/1\.2\.3/)
 await checkWidth('updates')
 await checkHeight('updates')
 await snap('Updates')
 await click('update:apply')
 await p.waitForFunction(()=>document.querySelector('main')!.textContent!.includes('署名'))
 assert.deepEqual(updates,[undefined,'1.2.3'])
 assert.equal(await b('update:apply').count(),0)
 await click('go:general')
 // Windows updates and removes the MSIX editions.
 clients={packaged:true}
 await b('update:check').waitFor({state:'detached'})
 assert.match(await p.locator('#updates').innerText(),/Microsoft Store/)
 assert.equal(await b('uninstall').count(),0)
 await checkWidth('packaged updates')
 await checkHeight('packaged updates')
 clients={}
 await b('update:check').waitFor()
 // The portable edition has nothing to uninstall.
 assert.equal(await b('uninstall').count(),0)
 clients={installed:true}
 await b('uninstall').waitFor()
 assert.equal(await p.locator('.general>:last-child #uninstall').count(),1)
 await checkWidth('uninstall small')
 await b('uninstall').scrollIntoViewIfNeeded()
 await snap('UninstallSmall')
 await click('uninstall')
 await click('cancel')
 await p.locator('dialog').waitFor({state:'hidden'})
 assert.equal(uninstalls,0)
 await click('uninstall')
 await snap('UninstallConfirm')
 await click('uninstall:confirm')
 await p.waitForFunction(()=>document.querySelector('#issue')!.textContent!.includes('撮影'))
 await click('uninstall:confirm')
 await p.waitForFunction(()=>document.querySelector('#issue')!.textContent!.includes('インストールされているアプリ'))
 assert.equal(uninstalls,2)
 await click('cancel')
 await p.setViewportSize({width:840,height:612})
 await snap('Uninstall')
 clients={}
 await b('uninstall').waitFor({state:'detached'})
 await p.setViewportSize({width:840,height:612})
 assert.equal(await language.inputValue(),'')
 await language.selectOption('en')
 await p.waitForFunction(()=>document.documentElement.lang==='en')
 assert.equal((await getState()).config.locale,'en')
 await click('go:deck')
 await p.setViewportSize({width:590,height:512})
 await checkWidth('English OSC setup')
 await checkHeight('English OSC setup')
 assert.equal(await welcome.locator('.chain').getAttribute('aria-label'),'Connect to VRChat')
 await snap('WaitingEnglishSmall')
 await p.setViewportSize({width:840,height:612})
 await click('go:settings')
 assert.equal(await b('go:appearance').textContent(),'Appearance')
 assert.equal(await pin.getAttribute('aria-label'),'Always on top')
 await checkPin(true)
 await pin.press('Space')
 await p.waitForFunction(()=>!state.window!.pinned)
 await checkPin(false)
 assert.deepEqual(commands,['pin','maximize','maximize','minimize','pin'])
 assert.equal((await getState()).config.appearance.theme,'dark')
 assert.equal(await language.inputValue(),'en')
 await language.selectOption('')
 await p.waitForFunction(()=>document.documentElement.lang==='ja')
 assert.equal((await getState()).config.locale,'')
 await language.selectOption('ja')
 await p.waitForFunction(()=>state.config.locale==='ja')
 assert.equal(await language.inputValue(),'ja')
 // Every language fits both settings pages, and its picker follows the palette.
 for(const [code,label] of [['ko','설정'],['zh','设置'],['es','Ajustes'],['pt','Ajustes']]){
   await language.selectOption(code)
   await p.waitForFunction(code=>document.documentElement.lang===code,code)
   assert.equal(await p.locator('nav [aria-current]').textContent(),label)
   for(const width of [590,840]){
     await p.setViewportSize({width,height:612})
     await checkWidth('settings '+code+' '+width)
   }
   await snap('Settings-'+code)
   await click('go:appearance')
   await checkWidth('appearance '+code)
   await snap('Appearance-'+code)
   await click('go:general')
 }
 await language.selectOption('ja')
 await p.waitForFunction(()=>document.documentElement.lang==='ja')
 await language.click()
 assert.equal(await language.evaluate(el=>getComputedStyle(el,'::picker(select)').backgroundColor),
   await p.evaluate(()=>{
     const probe=document.body.appendChild(document.createElement('i'))
     probe.style.background='var(--surface)'
     const color=getComputedStyle(probe).backgroundColor
     probe.remove()
     return color
   }))
 await snap('LanguagePicker')
 await p.keyboard.press('Escape')
 assert.equal(await b('keys').getAttribute('aria-checked'),'false')
 assert.equal(await p.locator('.general p,.general small').count(),0)
 assert.equal(await p.locator('#port,#log,[data-action="osc"]').count(),0)
 const checkStartup=async(unity:StartupMode,vrchat:StartupMode)=>{
   const modes={unity,vrchat}
   await p.waitForFunction(m=>snapshot.startupModes.unity===m.unity&&snapshot.startupModes.vrchat===m.vrchat,modes)
   assert.deepEqual((await getState()).startupModes,modes)
   assert.deepEqual(await p.locator('.startup-options [aria-pressed=true]').evaluateAll(items=>items.map(el=>el.getAttribute('value'))),[unity,vrchat])
 }
 for(const app of ['unity','vrchat']){
   assert.deepEqual(await p.locator('#startup-'+app+' button').allTextContents(),['オフ','UIあり','UIなし'])
 }
 await checkStartup('off','off')
 await click('startup:unity:background')
 await checkStartup('background','off')
 await click('startup:vrchat:ui')
 await checkStartup('background','ui')
 await snap('Startup')
 await click('startup:vrchat:background')
 await checkStartup('background','background')
 await click('startup:vrchat:off')
 await checkStartup('background','off')
 assert.equal(await b('unity').count(),0)
 assert.equal((await getState()).receive,initial.receive)
 await click('go:advanced')
 assert.equal(await b('go:advanced').textContent(),'詳細設定')
 assert.equal(await b('osc').getAttribute('aria-checked'),'true')
 assert.equal(await b('mcp').getAttribute('aria-label'),'MCP')
 assert.equal(await b('mcp').getAttribute('aria-checked'),'false')
 assert.ok(await p.locator('#mcpPort').isHidden())
 assert.equal(await p.locator('#mcpUrl').textContent(),'http://127.0.0.1:9231/mcp')
 await p.setViewportSize({width:590,height:512})
 await click('mcpEdit')
 assert.ok(await p.locator('#mcpPort').isVisible())
 await checkWidth('MCP inline port editor')
 assert.ok(await p.evaluate(()=>$('#mcpEditor').closest('.setting')!.contains($('[data-action="mcp"]'))))
 await snap('McpEdit')
 await click('mcpCancel')
 await p.setViewportSize({width:840,height:612})
 assert.equal(await p.locator('.setting p').count(),0)
 await snap('Connections')
 await click('oscHelp')
 assert.equal(await guide.locator('svg[role="img"]').getAttribute('aria-label'),'Action Menu → Options → OSC → Enabled')
 assert.deepEqual(await guide.locator('li').allTextContents(),['1オプション','2OSC','3Enabled をオン'])
 assert.equal(await guide.locator('kbd').textContent(),'R')
 await p.locator('dialog [data-action=cancel]').click()
 await click('osc')
 await p.waitForFunction(()=>!state.config.osc)
 assert.equal(await link.getAttribute('aria-checked'),'false')
 assert.equal(await connection.getAttribute('data-status'),'off')
 await click('go:deck')
 assert.equal(await guide.count(),0)
 assert.equal((await welcome.textContent())?.trim(),'')
 await click('go:settings')
 await click('go:advanced')
 assert.equal(await b('keys').count(),0)
 assert.equal(await b('go:settings').getAttribute('aria-current'),'page')
 assert.equal(await b('go:advanced').getAttribute('aria-current'),'page')
 assert.equal(await b('mdns').count(),0)
 await p.locator('#port').fill(''+socket.address().port)
 await click('port')
 await p.waitForFunction(port=>state.config.port===port,socket.address().port)
 await click('go:deck')
 await click('go:settings')
 await click('go:advanced')
 assert.equal((await getState()).receive,0)
 await link.press('Space')
 await p.waitForFunction(()=>snapshot.config.osc&&snapshot.receive>0)
 assert.equal(await b('osc').getAttribute('aria-checked'),'true')
 assert.equal(await connection.getAttribute('data-status'),'waiting')
 await click('go:deck')
 await welcome.waitFor()
 await p.setViewportSize({width:590,height:512})
 await checkWidth('Japanese OSC setup')
 await checkHeight('Japanese OSC setup')
 await snap('WaitingJapaneseSmall')
 await p.setViewportSize({width:840,height:612})
 await snap('Waiting')
 assert.ok(!('mdns' in (await getState()).config))
 let rx=(await getState()).receive
 assert.notEqual(rx,0)
 const str=(s:string)=>{const b=Buffer.alloc((Buffer.byteLength(s)+4)&~3);b.write(s);return b}
 const send=(...args:string[])=>socket.send(Buffer.concat(args.map(str)),rx,'127.0.0.1')
 send('/avatar/parameters/Basic/Hold',',F')
 await p.waitForFunction(()=>state.presets[0]?.active)
 assert.deepEqual((await getState()).config.library,[])
 assert.equal(packets.length,0)
 await p.locator('#key0').waitFor()
 assert.equal(await guide.count(),0)
 await snap('Matched')
 assert.equal(await p.locator('.profile h2').textContent(),'Basic')
 assert.equal((await p.locator('#content').textContent()??"").split('Basic').length,2)
 assert.equal(await b('import').count(),0)
 assert.equal(await b('keys').count(),0)
 await click('go:settings')
 await click('keys')
 await p.waitForFunction(()=>state.config.input)
 await click('go:deck')
 assert.equal(await b('keys').count(),0)
 await click('go:settings')
 assert.equal(await b('keys').getAttribute('aria-checked'),'true')
 await click('keys')
 await p.waitForFunction(()=>!state.config.input)
 await click('go:deck')
 const captionLayout=()=>p.evaluate(()=>['#caption','#link','#connection img','[data-action="window:pin"]'].map(selector=>{
   const {x,y,width,height}=$(selector).getBoundingClientRect()
   return [x,y,width,height]
 }))
 const running=await captionLayout()
 assert.equal(await connection.getAttribute('data-status'),'connected')
 await link.click()
 await p.waitForFunction(()=>!snapshot.config.osc&&!snapshot.connected&&snapshot.receive===0)
 assert.equal(await p.locator('#key0').count(),0)
 assert.equal(await link.getAttribute('aria-checked'),'false')
 assert.equal(await connection.getAttribute('data-status'),'off')
 assert.deepEqual(await captionLayout(),running)
 await p.mouse.move(0,0)
 await snap('Stopped')
 await link.click()
 await p.waitForFunction(()=>snapshot.config.osc&&snapshot.receive>0)
 assert.equal(await connection.getAttribute('data-status'),'waiting')
 assert.equal(await link.getAttribute('aria-checked'),'true')
 rx=(await getState()).receive
 send('/avatar/parameters/Basic/Hold',',F')
 await p.waitForFunction(()=>snapshot.connected&&snapshot.presets[0]?.active)
 // Without OSCQuery the engine treats eight quiet seconds as a disconnect.
 keepAlive=setInterval(()=>send('/keepalive',','),2000)
 assert.equal(await connection.getAttribute('data-status'),'connected')
 assert.deepEqual(await captionLayout(),running)
 assert.ok(await p.locator('#key0').isEnabled())
 await click('go:settings')
 assert.equal(await b('unity').count(),0)
 await click('presets')
 await p.waitForFunction(()=>!state.presets.length&&!state.active.length)
 await click('presets')
 await p.waitForFunction(()=>state.presets[0]?.active)
 await click('go:advanced')
 assert.ok(await b('import').isVisible())
 assert.ok(await b('new').isVisible())
 send('/avatar/change',',s','avtr_00000000-0000-4000-8000-000000000002')
 await p.waitForFunction(()=>!state.active.length)
 assert.equal((await getState()).connected,true)
 await p.locator('#file').setInputFiles('examples/Lantern.vrcq.json')
 await b('export:0').waitFor()
 await click('go:deck')
 assert.equal(await guide.count(),0)
 assert.equal(await p.locator('.card').count(),0)
 assert.equal(await p.locator('.profile').count(),0)
 await snap('NoMatch')
 assert.equal(await p.locator('main [data-action="go:expressions"]').count(),0)
 assert.equal((await getState()).hasExpressions,false)
 await click('go:expressions')
 assert.equal(await p.locator('.empty h1').textContent(),'このアバターには Expression Menu がありません')
 await click('go:deck')
 // Actual OSC, no VRChat or personal data.
 send('/avatar/change',',s','avtr_00000000-0000-4000-8000-000000000001')
 send('/avatar/parameters/Lantern/Light',',F')
 await b('toggle:0').waitFor()
 const shortcutLabels=()=>p.locator('.profile kbd').evaluateAll(keys=>keys.map(key=>key.getAttribute('aria-label')))
 assert.deepEqual(await shortcutLabels(),['F8'])
 await click('toggle:0')
 await p.waitForFunction(()=>document.querySelector('#key0')?.textContent==='ON')
 assert.ok(packets.at(-1)!.equals(Buffer.concat([str('/avatar/parameters/Lantern/Light'),str(',T')])))
 await p.locator('#key1').hover()
 await p.mouse.down()
 await p.waitForTimeout(100)
 await p.mouse.up()
 await p.waitForTimeout(100)
 assert.ok(packets.at(-1)!.equals(Buffer.concat([str('/avatar/parameters/Lantern/Lift'),str(',F')])))
 assert.deepEqual(await shortcutLabels(),['F8'])
 send('/avatar/parameters/Lantern/Lift',',F')
 await p.waitForFunction(()=>state.active[1]?.control.key==='MouseLeft')
 assert.deepEqual(await shortcutLabels(),['F8','左クリック'])
 assert.equal(await b('compact').count(),0)
 await p.locator('[data-slider="2"]').click()
 await p.waitForFunction(()=>Number(state.params['Lantern/Glow'])>0)
 assert.ok(packets.at(-1)!.includes(Buffer.from('/avatar/parameters/Lantern/Glow')))
 await snap('Deck')
 assert.equal(await p.locator('.card').count(),3)
 assert.equal(await p.locator('.profile h2').textContent(),'Lantern')
 assert.equal(await p.locator('.card small').count(),0)
 await click('go:avatar')
 assert.equal(await p.locator('.subnav,[data-action="go:reload"]').count(),0)
 assert.equal(await b('go:avatar').getAttribute('aria-current'),'page')
 assert.equal(await p.locator('#params,#filter').count(),0)
 await click('go:parameters')
 assert.equal(await b('go:parameters').getAttribute('aria-current'),'page')
 assert.equal(await p.locator('.input-options,.input-pad,.avatar-chat').count(),0)
 assert.ok(await p.locator('#filter').isVisible())
 assert.equal(await p.locator('#port,#log,[data-action="osc"]').count(),0)
 const worn=(await getState()).avatar
 assert.ok(worn)
 assert.ok(!(await p.locator('#content').textContent()??'').includes(worn))
 await snap('Parameters')
 await click('go:settings')
 assert.equal(await b('go:settings').getAttribute('aria-current'),'page')
 assert.equal(await b('go:general').getAttribute('aria-current'),'page')
 assert.equal(await b('go:reload').count(),0)
 const linkSection=p.locator('.general #vrchatLink')
 assert.equal(await linkSection.locator('h2').textContent(),'VRChat と連携')
 assert.equal(await linkSection.locator('[data-action=hotReload]').getAttribute('aria-label'),'ホットリロード')
 assert.ok(!(await p.locator('#content').textContent()??'').includes(worn))
 assert.equal(await b('hotReload').getAttribute('aria-checked'),'false')
 assert.ok(await b('hotReload').isDisabled())
 assert.ok(await b('linkCloud').isDisabled())
 await checkWidth('hot reload')
 await snap('HotReload')
 // Simulate the Windows-only approval flow without opening a browser or signing in.
 cloud={status:'unlinked'}
 await p.waitForFunction(()=>state.hotReload.status==='unlinked')
 const rememberBox=linkSection.locator('#rememberCloud')
 assert.ok(await rememberBox.isChecked())
 assert.ok(await b('linkCloud').isEnabled())
 await snap('CloudLink')
 cloud={status:'limited',qrWait:47}
 await p.waitForFunction(()=>state.hotReload.qrWait===47)
 assert.ok(await b('linkCloud:qr').isDisabled())
 assert.ok(await b('linkCloud').isEnabled())
 assert.ok((await linkSection.textContent())?.includes('約 47 分後'))
 cloud={status:'unlinked'}
 await p.waitForFunction(()=>!state.hotReload.qrWait)
 await click('linkCloud:qr')
 await linkSection.locator('.link-qr').waitFor()
 assert.equal(await linkSection.locator('code').textContent(),'TEST-123')
 assert.equal(await b('openCloud').count(),0)
 await checkWidth('QR code')
 await snap('CloudQr')
 await click('unlinkCloud')
 await click('linkCloud')
 await b('openCloud').waitFor()
 assert.equal(remember,true)
 assert.equal(await rememberBox.count(),0)
 assert.equal(await b('openCloud').textContent(),'ログイン画面を表示')
 await checkWidth('sign-in')
 await snap('CloudSignIn')
 await click('unlinkCloud')
 await rememberBox.uncheck()
 await click('linkCloud')
 await click('openCloud')
 await p.waitForFunction(()=>state.hotReload.linked)
 assert.equal(remember,false)
 assert.equal(await b('openCloud').count(),0)
 assert.ok((await linkSection.textContent())?.includes('今回のみ'))
 assert.equal(await b('hotReload').getAttribute('aria-checked'),'false')
 await click('hotReload')
 await p.waitForFunction(()=>state.config.hotReload&&state.hotReload.status==='watching')
 assert.ok((await linkSection.textContent())?.includes('通知待ち · v42'))
 await snap('CloudWatching')
 await click('hotReload')
 await p.waitForFunction(()=>!state.config.hotReload&&state.hotReload.status==='linked')
 assert.ok(await b('unlinkCloud').isEnabled())
 await click('unlinkCloud')
 await b('linkCloud').waitFor()
 cloud=undefined
 await p.waitForFunction(()=>state.hotReload.status==='preview')
 await click('reloadAvatar')
 await p.waitForTimeout(100)
 assert.ok(packets.at(-1)!.equals(Buffer.concat([str('/avatar/change'),str(',s'),str(worn)])))
 await click('go:parameters')
 await p.locator('#filter').fill('glow')
 assert.equal(await p.locator('#params .entry').count(),1)
 await p.locator('#filter').fill('')
 await p.locator('[data-action="param"]').first().click()
 await p.locator('dialog button.primary').click()
 await b('export:1').waitFor()
 await click('go:avatar')
 assert.equal(await b('go:avatar').getAttribute('aria-current'),'page')
 const text=p.locator('#text'),sync=p.locator('#syncTyping')
 assert.ok(await sync.isChecked())
 assert.equal(await b('draft').textContent(),'下書きを送る')
 assert.equal(await p.locator('[data-hold="typing"]').count(),0)
 const typing=(flag:boolean)=>Buffer.concat([str('/chatbox/typing'),str(flag?',T':',F')])
 const beforeChat=packets.length
 await text.fill('Hel')
 await text.fill('Hello')
 await p.waitForFunction(()=>state.held.includes('/chatbox/typing'))
 assert.deepEqual(packets.slice(beforeChat),[typing(true)])
 assert.deepEqual(await text.evaluate(el=>{
   const style=getComputedStyle(el)
   return [style.outlineStyle,style.borderTopWidth]
 }),['none','1px'])
 await click('draft')
 await p.waitForTimeout(120)
 assert.deepEqual(packets.slice(beforeChat),[typing(true),typing(false),Buffer.concat([str('/chatbox/input'),str(',sFF'),str('Hello')])])
 await sync.uncheck()
 await text.fill('local')
 await text.fill('')
 await sync.check()
 const afterDraft=packets.length
 assert.equal(afterDraft,beforeChat+3)
 await text.fill('typing')
 await p.waitForFunction(()=>state.held.includes('/chatbox/typing'))
 await p.waitForFunction(()=>!state.held.includes('/chatbox/typing'))
 assert.deepEqual(packets.slice(afterDraft),[typing(true),typing(false)])
 await text.fill('')
 assert.equal(await p.locator('#content > p').count(),0)
 assert.equal(await p.locator('#content select').count(),0)
 assert.equal(await b('tracking').getAttribute('aria-expanded'),'false')
 assert.ok(await p.locator('.input-options').isHidden())
 await click('tracking')
 assert.equal(await b('tracking').getAttribute('aria-expanded'),'true')
 assert.ok(await p.locator('.input-options').isVisible())
 assert.equal(await p.locator('.input-modes [aria-pressed=true] svg').count(),3)
 assert.equal(await p.locator('.vector').count(),25)
 assert.equal(await p.locator('.trackers tbody tr').count(),9)
 assert.equal(await p.locator('.component span,.drag-vector[data-angles=false] .orientation').count(),0)
 assert.equal(await p.locator('.trackers .orientation').count(),9)
 assert.equal(await p.locator('#input-eyes .orientation').count(),4)
 assert.ok(await p.locator('.orientation').evaluateAll(faces=>faces.every(face=>
   [...face.querySelectorAll('text')].map(text=>text.textContent).sort().join('')==='XYZ')))
 assert.equal(await p.locator('.height-control button').count(),0)
 assert.ok((await p.locator('#content').textContent()??"").includes('アバターの身長'))
 const buttonNames=(selector:string)=>p.locator(selector+' [data-hold^="button:"]').evaluateAll(nodes=>
   nodes.map(node=>node.getAttribute('data-hold')!.slice('button:'.length)))
 assert.deepEqual((await buttonNames('#content')).sort(),(await getState()).buttons.sort())
 assert.deepEqual(await buttonNames('#content > .input-utility'),['AFKToggle','PanicButton'])
 const checkPad=async()=>{
   await checkWidth('avatar inputs')
   assert.ok(await p.evaluate(()=>{
     const box=(key:string)=>$('[data-hold="button:'+key+'"]').getBoundingClientRect()
     const left=box('MoveLeft'),right=box('MoveRight'),up=box('MoveForward'),down=box('MoveBackward')
     const rect=(selector:string)=>$(selector).getBoundingClientRect()
     const utility=rect('.input-utility'),chat=rect('.avatar-chat'),bar=rect('#heightBar')
     const [axes,eyes,trackers]=['#input-axes','#input-eyes','#input-trackers'].map(rect)
     return left.right<up.left&&up.right<right.left&&up.bottom<left.top&&left.bottom<down.top&&left.top===right.top
       &&up.height===down.height
       &&['Look','Comfort','Grab','Use','Drop','QuickMenuToggle'].every(name=>{
         const l=box(name+'Left'),r=box(name+'Right')
         return l.right<left.left&&r.left>right.right&&l.top===r.top
       })
       &&box('LookLeft').top<box('GrabLeft').top&&box('GrabLeft').top<left.top
       &&box('QuickMenuToggleLeft').bottom<utility.top&&utility.bottom<chat.top&&chat.bottom<rect('.input-options').top
       &&box('AFKToggle').right<box('PanicButton').left&&box('PanicButton').right<bar.left
       &&bar.width>0&&rect('.height-reset').left>rect('#heightValue').right&&utility.top<bar.top&&bar.bottom<utility.bottom
       &&axes.top===eyes.top&&eyes.top===trackers.top&&axes.right<eyes.left&&eyes.right<trackers.left
       &&rect('.input-options').height<=rect('main').height
       &&[...document.querySelectorAll('.input-fields')].every(el=>el.scrollHeight<=el.clientHeight+1)
       &&state.trackers.every(n=>{
         const path='/tracking/trackers/'+n
         const pos=rect('[data-path="'+path+'/position"]'),rot=rect('[data-path="'+path+'/rotation"]')
         return pos.top===rot.top&&pos.right<rot.left&&pos.top>=trackers.top&&rot.bottom<=trackers.bottom
       })
       &&[...document.querySelectorAll('.input-fields,.input-utility,.avatar-chat')].every(b=>b.scrollWidth<=b.clientWidth+1)
       &&[...document.querySelectorAll('.drag-pad')].every(pad=>{
         const face=pad.querySelector('.orbit')!.getBoundingClientRect()
         const values=pad.querySelector('.components')!
         const row=values.getBoundingClientRect()
         const outputs=[...values.querySelectorAll('output')]
         return values.textContent===outputs.map(el=>el.textContent).join(', ')
           &&Math.abs(row.left+row.width/2-face.left-face.width/2)<1
           &&row.top>=face.bottom-3&&row.right<=pad.getBoundingClientRect().right+1
           &&outputs.every(el=>el.getBoundingClientRect().top===outputs[0].getBoundingClientRect().top)
       })
       &&[...document.querySelectorAll('.component output')].every(el=>
         el.getBoundingClientRect().width<=el.parentElement!.getBoundingClientRect().width+.1&&
         el.scrollWidth<=el.clientWidth&&getComputedStyle(el).whiteSpace==='nowrap')
       &&[...document.querySelectorAll('[data-hold]')].every(b=>b.scrollWidth<=b.clientWidth+1)
   }))
 }
 await checkPad()
 await p.evaluate(()=>{$('main').scrollTop=0})
 await snap('Input')
 for(const name of ['GrabLeft','Jump','GrabRight','AFKToggle','PanicButton']){
   const start:number=packets.length
   await p.locator('[data-hold="button:'+name+'"]').click()
   // Short taps are held for a frame or more. The engine here only ticks on a request.
   for(let i=0;i<10&&packets.length<start+2;i++){
     await p.waitForTimeout(60)
     await getState()
   }
   await p.waitForTimeout(40)
   assert.deepEqual(packets.slice(start),[1,0].map(v=>Buffer.concat([str('/input/'+name),str(',i'),Buffer.from([0,0,0,v])])))
 }
 // The button follows VRChat's report, not the click.
 const afk=p.locator('[data-hold="button:AFKToggle"]')
 assert.equal(await afk.getAttribute('aria-pressed'),null)
 for(const [tag,on] of [[',T','true'],[',F','false']]){
   send('/avatar/parameters/AFK',tag)
   await p.waitForFunction(value=>document.querySelector('[data-hold="button:AFKToggle"]')!.getAttribute('aria-pressed')===value,on)
 }
 assert.equal(await p.locator('[data-hold="button:PanicButton"]').getAttribute('aria-pressed'),null)
 const floats=(path:string,values:number[])=>{
   const args=Buffer.alloc(values.length*4)
   values.forEach((v,i)=>args.writeFloatBE(v,4*i))
   return Buffer.concat([str(path),str(','+'f'.repeat(values.length)),args])
 }
 const changeMode=(id:string,mode:string)=>click('inputMode:'+id+':'+mode)
 const changeAll=async(mode:string)=>{
   for(const group of ['axes','eyes','trackers'])await changeMode(group,mode)
 }
 const drag=async(path:string,selector:string,dx:number,dy:number,values:number[])=>{
   const target=p.locator('[data-path="'+path+'"] '+selector)
   await target.scrollIntoViewIfNeeded()
   const rect=await target.boundingBox()
   assert.ok(rect)
   const x=Math.round(rect.x+rect.width/2),y=Math.round(rect.y+rect.height/2)
   const start=packets.length
   await p.mouse.move(x,y)
   await p.mouse.down()
   await p.mouse.move(x+dx,y+dy)
   await p.mouse.up()
   await p.waitForTimeout(100)
   assert.deepEqual(packets.slice(start),[floats(path,values)])
 }
 const vector=async(path:string,values:number[])=>{
   const input=p.locator('input[data-path="'+path+'"]')
   await input.fill(values.join(', '))
   const start=packets.length
   await p.locator('.vector:has(input[data-path="'+path+'"]) button').click()
   await p.waitForTimeout(100)
   assert.equal(packets.length,start+1)
   assert.deepEqual(packets.at(-1),floats(path,values))
 }
 const eyeHeight=(metres:number)=>{
   const height=Buffer.alloc(4)
   height.writeFloatBE(metres)
   return Buffer.concat([str('/avatar/eyeheight'),str(',f'),height])
 }
 const beforeHeight=packets.length
 socket.send(eyeHeight(1.55),rx,'127.0.0.1')
 await p.waitForFunction(()=>document.querySelector<HTMLInputElement>('#heightValue')?.value==='1.55')
 assert.equal(await p.locator('#heightBar').inputValue(),'1.55')
 await p.locator('#heightBar').fill('1.64')
 assert.equal(await p.locator('#heightValue').inputValue(),'1.64')
 await p.waitForFunction(()=>snapshot.eyeHeight.metres===Math.fround(1.64))
 assert.deepEqual(packets.slice(beforeHeight),[eyeHeight(1.64)])
 await p.locator('#heightValue').fill('1')
 await p.locator('#heightValue').fill('1.65')
 assert.equal(await p.locator('#heightBar').inputValue(),'1.65')
 await p.waitForFunction(()=>snapshot.eyeHeight.metres===Math.fround(1.65))
 await p.locator('#heightValue').blur()
 socket.send(eyeHeight(1.7),rx,'127.0.0.1')
 await p.waitForFunction(()=>document.querySelector<HTMLInputElement>('#heightValue')?.value==='1.7')
 assert.equal(await p.locator('#heightBar').inputValue(),'1.7')
 assert.deepEqual(packets.slice(beforeHeight),[eyeHeight(1.64),eyeHeight(1.65)])
 assert.ok(await b('heightReset').isDisabled())
 await p.locator('.input-options').evaluate(el=>el.scrollIntoView())
 // One compass controls a pair. A click off centre applies immediately and
 // every release (including blur and mode changes) must return to neutral.
 const sticks=p.locator('#input-axes .stick')
 assert.deepEqual(await sticks.evaluateAll(els=>els.map(e=>!!e.querySelector('.orientation'))),[false,true,true,false])
 assert.deepEqual(await sticks.evaluateAll(els=>els.map(el=>[el.getAttribute('data-x'),el.getAttribute('data-y')])),[
   ['Horizontal','Vertical'],['LookHorizontal','LookVertical'],
   ['SpinHoldLR','SpinHoldUD'],['SpinHoldCwCcw','MoveHoldFB']
 ])
 const compassBox=await sticks.first().boundingBox()
 assert.ok(compassBox&&compassBox.width>40&&Math.abs(compassBox.width-compassBox.height)<1)
 const {x:cx,y:cy,width:diameter}=compassBox
 const beforeStick=packets.length
 await p.mouse.move(cx+diameter*.95,cy+diameter*.5)
 await p.mouse.down()
 await p.mouse.move(cx+diameter*.95,cy+diameter*.05)
 await p.mouse.up()
 await p.waitForTimeout(100)
 assert.deepEqual(packets.slice(beforeStick),[floats('/input/Horizontal',[1]),floats('/input/Vertical',[1]),
   floats('/input/Horizontal',[0]),floats('/input/Vertical',[0])])
 const beforeArrow=packets.length
 await sticks.nth(1).press('Shift+ArrowDown')
 await sticks.nth(2).focus()
 await p.keyboard.down('ArrowLeft')
 await p.evaluate(()=>window.dispatchEvent(new Event('blur')))
 await p.keyboard.up('ArrowLeft')
 await p.waitForTimeout(100)
 assert.deepEqual(packets.slice(beforeArrow),[floats('/input/LookVertical',[-.1]),floats('/input/LookVertical',[0]),
   floats('/input/SpinHoldLR',[-1]),floats('/input/SpinHoldLR',[0])])
 assert.equal(await p.locator('.stick.down').count(),0)
 const beforePad=packets.length
 const face=p.locator('[data-path="/tracking/eye/LeftRightVec"] [data-plane="3"]')
 const size=await face.boundingBox()
 assert.ok(size)
 await face.click({position:{x:size.width*.5,y:size.height*.12}})
 await face.click({position:{x:size.width*.5,y:size.height*.88}})
 await p.waitForTimeout(100)
 assert.deepEqual(packets.slice(beforePad),[floats('/tracking/eye/LeftRightVec',[0,0,1,0,.01,1]),floats('/tracking/eye/LeftRightVec',[0,0,1,0,0,1])])
 const position='/tracking/trackers/8/position',rotation='/tracking/trackers/8/rotation'
 const orientation=(path:string,start=0)=>p.locator('[data-path="'+path+'"] [data-plane="'+start+'"] .orientation').innerHTML()
 const neutral=await orientation(rotation)
 await drag(position,'.orbit',24,-12,[0.24,0.12,0])
 await drag(position,'[data-index="2"]',-15,0,[0.24,0.12,-0.15])
 await drag('/tracking/eye/LeftRightPitchYaw','[data-plane="2"]',20,-12,[0,0,-6,10])
 assert.equal(await orientation('/tracking/eye/LeftRightPitchYaw'),neutral)
 assert.notEqual(await orientation('/tracking/eye/LeftRightPitchYaw',2),neutral)
 await drag('/tracking/eye/CenterPitchYawDist','[data-index="2"]',12,0,[0,0,1.12])
 assert.equal(await orientation('/tracking/eye/CenterPitchYawDist'),neutral)
 const blink='/tracking/eye/EyesClosedAmount'
 const beforeBlink=packets.length
 await p.locator('input[data-path="'+blink+'"]').fill('0.25')
 await p.waitForTimeout(100)
 assert.deepEqual(packets.slice(beforeBlink),[floats(blink,[0.25])])
 assert.equal(await p.locator('.blink output').textContent(),'25%')
 await p.mouse.move(0,0)
 await p.locator('.blink input').blur()
 await snap('Tracking')
 await p.setViewportSize({width:670,height:760})
 await p.locator('.input-options').evaluate(el=>el.scrollIntoView())
 await checkPad()
 assert.ok(await p.locator('.trackers .compass').evaluateAll(els=>els.every(el=>{
   const r=el.getBoundingClientRect()
   return r.width>=56&&Math.abs(r.height-r.width)<1
 })))
 await snap('TrackingTall')
 await p.setViewportSize({width:840,height:612})
 const beforeNumber=packets.length
 await changeMode('axes','number')
 assert.ok(await p.locator('#input-trackers .orbit').first().isVisible())
 await p.locator('[data-path="/input/Vertical"]').fill('-0.4')
 await p.locator('[data-hold="axis:Vertical"]').click()
 await p.waitForTimeout(100)
 assert.deepEqual(packets.slice(beforeNumber),[floats('/input/Vertical',[-0.4]),floats('/input/Vertical',[0])])
 await changeMode('eyes','number')
 await changeMode('trackers','number')
 await checkPad()
 assert.equal(await p.locator('.vector input[data-path]').count(),25)
 assert.equal(await p.locator('input[data-path="'+position+'"]').inputValue(),'0.24,0.12,-0.15')
 assert.equal(await p.locator('input[data-path="'+blink+'"]').inputValue(),'0.25')
 await snap('TrackingNumeric')
 await vector('/tracking/eye/LeftRightVec',[0,1,0,0,0,1])
 await vector('/tracking/trackers/1/position',[1,9.3,2])
 await vector(rotation,[10,20,30])
 const beforeMode=packets.length
 await changeAll('drag')
 assert.equal(packets.length,beforeMode)
 assert.equal(await p.locator('[data-path="/tracking/trackers/1/position"] .components').textContent(),'1, 9.3, 2')
 const turned=await orientation(rotation)
 assert.notEqual(turned,neutral)
 await drag(rotation,'.orbit',-10,-30,[-5,15,30])
 const tilted=await orientation(rotation)
 assert.notEqual(tilted,turned)
 await drag(rotation,'[data-index="2"]',12,0,[-5,15,36])
 assert.notEqual(await orientation(rotation),tilted)
 await drag('/tracking/eye/LeftRightVec','[data-index="3"]',20,0,[0,1,0,0.2,0,1])
 const beforeFine=packets.length
 await p.locator('[data-path="'+position+'"] [data-index="2"]').press('Shift+ArrowLeft')
 await p.waitForTimeout(100)
 assert.deepEqual(packets.slice(beforeFine),[floats(position,[0.24,0.12,-0.151])])
 assert.equal(await p.locator('[data-path="'+position+'"] .components').textContent(),'0.24, 0.12, -0.151')
 // A lost connection replaces the page even while typing, and keeps the message.
 await text.fill('unsent')
 clients={connected:false}
 await welcome.waitFor()
 assert.equal(await text.count(),0)
 clients={}
 await text.waitFor()
 assert.equal(await text.inputValue(),'unsent')
 await text.fill('')
 await text.blur()
 await call({op:'pause',value:true})
 await p.waitForFunction(()=>state.paused)
 assert.equal(await p.locator('.input-fields :enabled').count(),0)
 assert.equal(await p.locator('[data-hold]:enabled').count(),0)
 assert.ok(await p.locator('#heightBar').isDisabled())
 assert.ok(await sync.isDisabled())
 assert.ok(await b('chat').isDisabled())
 await call({op:'pause',value:false})
 await p.waitForFunction(()=>!state.paused)
 assert.ok(await p.locator('#input-trackers .orbit').first().isEnabled())
 await click('go:settings')
 await click('go:advanced')
 await p.locator('#log code').first().waitFor()
 await checkWidth('advanced')
 assert.ok((await p.locator('#stat').textContent()??"").includes('OSCQuery HTTP'))
 await snap('Advanced')
 send('/avatar/change',',s','avtr_00000000-0000-4000-8000-000000000003')
 // A connected avatar without registered controls keeps the connection view.
 await click('go:deck')
 await p.locator('.empty #welcome .client-icon').waitFor()
 assert.equal(await p.locator('.empty h1').textContent(),'操作が見つかりません')
 assert.equal(await p.locator('main [data-action="go:advanced"]').count(),0)
 await checkWidth('no matching controls')
 await checkHeight('no matching controls')
 const sendInt=(name:string,n:number)=>{
   const a=Buffer.alloc(4)
   a.writeInt32BE(n)
   socket.send(Buffer.concat([str('/avatar/parameters/'+name),str(',i'),a]),rx,'127.0.0.1')
 }
 send('/avatar/parameters/Sample/On',',T')
 sendInt('Sample/Action',0)
 sendInt('Sample/Tool',0)
 await click('go:deck')
 const action=(i:number)=>p.locator('.shortcuts [data-slot="'+i+'"]')
 await action(0).waitFor()
 assert.equal(await b('profileSwitch').textContent(),'ON')
 assert.equal(await p.locator('.profile h2').textContent(),'Sample')
 const rows=p.locator('.profile .card')
 const labels=['Raise','Use','Refill','First tool','Second tool','Put away','Lean left','Lean right','Zoom','Nearer','Farther']
 assert.deepEqual(await rows.locator('h3').allTextContents(),labels.slice(0,3))
 assert.equal(await action(-1).count(),0)
 assert.deepEqual(await shortcutLabels(),['右クリック長押し','左クリック','T'])
 const mouseKeys=rows.locator('.mouse-key .mouse-pressed')
 assert.equal(await mouseKeys.count(),2)
 assert.notEqual(await mouseKeys.first().getAttribute('d'),await mouseKeys.last().getAttribute('d'))
 assert.ok(await action(1).isDisabled())
 // The first three rows share one OSC parameter. Each subsequent row has its own.
 for(const name of ['Sample/First','Sample/Second','Sample/Away','Sample/Left','Sample/Right','Sample/Zoom','Sample/Near','Sample/Far'])send('/avatar/parameters/'+name,',F')
 await p.waitForFunction(()=>state.active.length===9)
 const checkRows=async()=>{
   assert.deepEqual(await p.locator('.profile h3').allTextContents(),labels)
   const bounds=await rows.locator('button').evaluateAll(buttons=>buttons.map(button=>{
     const {x,y,width}=button.getBoundingClientRect()
     return {x,y,width}
   }))
   assert.equal(bounds.length,labels.length)
   assert.ok(bounds.every(({x,y,width},i)=>x===bounds[0].x&&width===bounds[0].width&&(!i||y>bounds[i-1].y)))
 }
 await checkRows()
 // The grouped shortcuts share the same guide as the rows below them.
 // Overlapping strokes show up as dark bands on translucent themes.
 assert.equal(await p.locator('.shortcuts').evaluate(el=>getComputedStyle(el,'::after').content),'none')
 assert.ok(await rows.evaluateAll(cards=>cards.every((card,i)=>{
   const elbow=getComputedStyle(card,'::before'),tail=getComputedStyle(card,'::after')
   return i===cards.length-1?tail.content==='none':tail.top===elbow.height
 })))
 // Hovering a row lights the guide from the heading down to it, and no further.
 const lit=(target:number)=>rows.evaluateAll((cards,n)=>{
   const heading=getComputedStyle(document.querySelector('.profile-head')!,'::after').borderLeftColor
   const accent=getComputedStyle(cards[n],'::before').borderBottomColor
   return heading===accent&&cards.every((card,i)=>{
     const elbow=getComputedStyle(card,'::before'),tail=getComputedStyle(card,'::after')
     return (elbow.borderLeftColor===accent)===(i<=n)&&(elbow.borderBottomColor===accent)===(i===n)
       &&(i===cards.length-1||(tail.borderLeftColor===accent)===(i<n))
   })
 },target)
 for(const target of [0,2,3,8,labels.length-1]){
   await rows.nth(target).locator('h3').hover()
   assert.ok(await lit(target),'tree guide to '+labels[target])
 }
 await p.mouse.move(0,0)
 const keycaps=rows.locator('.keycap text')
 assert.deepEqual(await keycaps.allTextContents(),['T','1','2','3','Q','E','Alt'])
 assert.ok(await rows.locator('.keycap').evaluateAll(keys=>keys.every(key=>{
   const [rim,face]=key.querySelectorAll('rect')
   const outer=rim.getBoundingClientRect(),inner=face.getBoundingClientRect()
   return getComputedStyle(rim).fill!==getComputedStyle(face).fill&&
     inner.top-outer.top===outer.bottom-inner.bottom&&inner.left-outer.left===outer.right-inner.right
 })))
 assert.ok(await rows.locator('kbd svg').evaluateAll(keys=>{
   const positions=keys.map(k=>k.getBoundingClientRect())
   return positions.every(r=>r.height===24&&r.x+r.width/2===positions[0].x+positions[0].width/2)
 }))
 assert.deepEqual(await rows.locator('button').allTextContents(),['OFF','押す','押す',...Array(labels.length-3).fill('長押し')])
 const rifle=rows.nth(3).locator('button')
 const beforeHold=packets.length
 await rifle.hover()
 await p.mouse.down()
 await p.waitForFunction(()=>state.held.includes('/avatar/parameters/Sample/First'))
 assert.equal(await rifle.textContent(),'押下中')
 await p.mouse.up()
 await p.waitForFunction(()=>!state.held.length)
 assert.deepEqual(packets.slice(beforeHold),[',T',',F'].map(type=>Buffer.concat([str('/avatar/parameters/Sample/First'),str(type)])))
 sendInt('Sample/Tool',2)
 await p.waitForFunction(()=>state.active.some(a=>a.bindings&&a.armed))
 assert.deepEqual(await keycaps.allTextContents(),['T','1','2','3','Q','E','Alt','H','J'])
 const verify=async(i:number|'Sample',...values:number[])=>{
   const start=packets.length
   if(i==='Sample')await click('profileSwitch')
   else await action(i).click()
   await p.waitForTimeout(140)
   await getState()
   await p.waitForTimeout(30)
   assert.deepEqual(packets.slice(start),values.map(n=>Buffer.concat([str('/avatar/parameters/Sample/Action'),str(',i'),Buffer.from([0,0,0,n])])))
 }
 await verify(0,2)
 assert.equal(await action(0).textContent(),'ON')
 await p.evaluate(()=>{
   window.dispatchEvent(new Event('blur'))
   window.dispatchEvent(new Event('focus'))
 })
 await p.waitForTimeout(90)
 assert.deepEqual((await getState()).held,['/avatar/parameters/Sample/Action'])
 await snap('Sample')
 await verify(1,4,2)
 await verify(2,5,2)
 await verify('Sample',0)
 assert.equal(await b('profileSwitch').textContent(),'OFF')
 assert.equal(await rows.locator('button:disabled').count(),labels.length)
 await checkRows()
 await call({op:'refresh'})
 assert.deepEqual((await getState()).disabledProfiles,['Sample'])
 await verify('Sample')
 assert.ok(await action(0).isEnabled())
 await verify(0,2)
 await p.evaluate(()=>window.dispatchEvent(new Event('blur')))
 await p.waitForFunction(()=>!state.held.length)
 assert.equal(packets.at(-1)!.readInt32BE(packets.at(-1)!.length-4),0)
 await verify(1,3,1)
 await p.setViewportSize({width:590,height:512})
 await checkWidth('Sample')
 await checkHeight('Sample')
 await checkRows()
 await snap('SmallSample')
 await p.setViewportSize({width:840,height:612})
 sendInt('Sample/Tool',0)
 await p.waitForFunction(()=>state.active.some(a=>a.bindings&&!a.armed))
 assert.equal(packets.at(-1)!.readInt32BE(packets.at(-1)!.length-4),0)
 await click('go:settings')
 await snap('SettingsDark')
 // Remap an integer pulse and a normal hold without arming keyboard input.
 await click('shortcuts')
 const profile=p.locator('#keyProfile')
 await profile.selectOption('Sample')
 const fireKey=p.locator('#keyList select[data-parameter="Sample/Action"]').nth(1)
 const zoomKey=p.locator('#keyList select[data-parameter="Sample/Zoom"]')
 assert.equal(await p.locator('#keyList select[data-parameter="Sample/Near"]').inputValue(),'H')
 assert.equal(await p.locator('#keyList select[data-parameter="Sample/Far"]').inputValue(),'J')
 assert.equal(await fireKey.inputValue(),'MouseLeft')
 const firePreview=p.locator('#keyList .key-preview:has(+ select[data-parameter="Sample/Action"])').nth(1)
 assert.equal(await firePreview.locator('.mouse-key').count(),1)
 await fireKey.selectOption('F7')
 assert.equal(await firePreview.locator('.keycap text').textContent(),'F7')
 await zoomKey.selectOption('')
 await snap('KeyBindings')
 await p.setViewportSize({width:590,height:512})
 await snap('KeyBindingsSmall')
 assert.ok(await p.locator('dialog').evaluate(el=>el.scrollWidth<=el.clientWidth+1&&el.scrollHeight<=el.clientHeight+1))
 await p.locator('#saveKeys').click()
 await p.locator('dialog').waitFor({state:'hidden'})
 await click('go:deck')
 assert.equal(await rows.nth(1).locator('kbd text').textContent(),'F7')
 assert.equal(await rows.nth(labels.indexOf('Rifle 4x / 8x')).locator('kbd').count(),0)
 await click('go:settings')
 await click('shortcuts')
 await profile.selectOption('Sample')
 assert.equal(await zoomKey.inputValue(),'')
 await click('resetKeys')
 assert.equal(await fireKey.inputValue(),'MouseLeft')
 assert.equal(await zoomKey.inputValue(),'Alt')
 await click('cancel')
 await click('shortcuts')
 await profile.selectOption('Sample')
 assert.equal(await fireKey.inputValue(),'F7')
 await click('resetKeys')
 await p.locator('#saveKeys').click()
 await p.locator('dialog').waitFor({state:'hidden'})
 await p.setViewportSize({width:840,height:612})
 await checkHeight('settings')
 await click('go:appearance')
 await p.locator('#themeSelect').selectOption('light')
 await p.waitForFunction(()=>document.documentElement.dataset.theme==='light')
 assert.equal(await p.evaluate(()=>getComputedStyle(document.documentElement).backgroundColor),light)
 sendInt('Sample/Tool',2)
 await click('go:deck')
 await p.waitForFunction(()=>state.active.some(a=>a.bindings&&a.armed))
 await p.setViewportSize({width:835,height:803})
 await checkRows()
 await checkHeight('sample light')
 await snap('SampleLight')
 await p.setViewportSize({width:840,height:612})
 await click('go:settings')
 await snap('Settings')
 await language.selectOption('en')
 await p.waitForFunction(()=>document.documentElement.lang==='en')
 assert.equal(await p.locator('#language').textContent(),'Display language')
 assert.deepEqual(await p.locator('#startup-unity button').allTextContents(),['Off','With UI','No UI'])
 await checkStartup('background','off')
 await click('startup:unity:ui')
 await checkStartup('ui','off')
 await snap('SettingsEnglish')
 assert.deepEqual(await p.locator('header nav button').allTextContents(),['Gimmicks','Avatar','Expression Menu','Camera','Parameters','Settings'])
 assert.equal(await link.getAttribute('aria-label'),'Connect to VRChat')
 assert.equal(await b('keys').getAttribute('aria-label'),'Mouse & key bindings')
 await checkWidth('English settings')
 for(const width of [821,820,741,740,590,520]){
   await p.setViewportSize({width,height:512})
   await checkWidth('connected '+width)
 }
 await click('go:deck')
 await checkWidth('connected deck')
 await snap('SmallEnglish')
 await click('go:parameters')
 await checkWidth('connected parameters')
 await snap('SmallParameters')
 await click('go:avatar')
 await checkPad()
 assert.ok(await p.evaluate(()=>$('.input-utility').getBoundingClientRect().bottom<=innerHeight))
 await snap('SmallInput')
 await p.locator('.input-options').evaluate(el=>el.scrollIntoView())
 await snap('SmallTracking')
 await changeAll('number')
 await checkPad()
 await snap('SmallTrackingNumeric')
 await click('go:settings')
 assert.equal(await linkSection.locator('h2').textContent(),'Link to VRChat')
 assert.equal(await b('hotReload').getAttribute('aria-label'),'Hot reload')
 await checkWidth('small hot reload')
 await snap('SmallHotReload')
 cloud={status:'unlinked'}
 await b('linkCloud:qr').waitFor()
 await checkWidth('small link choices')
 await snap('SmallCloudLink')
 await click('linkCloud:qr')
 await linkSection.locator('.link-qr').waitFor()
 await checkWidth('small QR code')
 await snap('SmallCloudQr')
 await click('unlinkCloud')
 await click('linkCloud')
 await b('openCloud').waitFor()
 await checkWidth('small sign-in')
 // Below 590 px the two settings columns stack and the page scrolls.
 await p.setViewportSize({width:590,height:512})
 await checkHeight('small sign-in')
 await p.setViewportSize({width:520,height:512})
 await snap('SmallCloudSignIn')
 await click('unlinkCloud')
 cloud=undefined
 assert.equal(await b('go:advanced').textContent(),'Advanced')
 await click('go:advanced')
 await checkWidth('small advanced')
 await snap('SmallAdvanced')
 await click('osc')
 await p.waitForFunction(()=>!state.config.osc)
 assert.equal((await getState()).receive,0)
 for(const page of ['settings','advanced','general','appearance','camera','avatar','parameters','deck']){
   await click('go:'+page)
   await checkWidth(page)
   if(page==='general')assert.ok(await b('reloadAvatar').isDisabled())
 }
 await checkOffline()
 await checkHeight('small deck')
 await snap('Small')
 assert.deepEqual(errors,[])
 console.log('PASS local UI, both languages, import, avatar detection, panel, chat, inputs, monitor, OSC off. UDP packets',packets.length)
 }catch(e){
   console.error(errors,e)
   await p.screenshot({path:(dir||screenshots)+'/Failure.png'}).catch(()=>{})
   throw e
 }
 finally{clearInterval(keepAlive);socket.close();server.stdin.end();await browser.close()}
}
main().catch(e=>{console.error(e);process.exitCode=1})
