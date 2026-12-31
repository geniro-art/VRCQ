// Run against a disposable UI copy so the open development preview stays untouched.
import {withPreview} from '../tools/preview.ts'
import {collapseWhenNarrow} from './sidebar.ts'
import {once} from 'node:events'
import {createServer} from 'node:net'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import fs from 'node:fs'
import assert from 'node:assert/strict'

async function main(){
 const root=fs.mkdtempSync(join(tmpdir(),'vrcq-ui-'))
 const ui=join(root,'ui')
 fs.cpSync('ui',ui,{recursive:true})
 try{
 await withPreview(process.argv[2]!,async(browser,url)=>{
   const page=await browser.newPage()
   page.setDefaultTimeout(5000)
   collapseWhenNarrow(page)
   const errors:string[]=[]
   page.on('pageerror',error=>errors.push(error.message))
   // Embedded previews can run inside another WebView with its own IPC.
   await page.addInitScript(()=>{
     Object.defineProperty(window,'ipc',{value:{postMessage(){throw new Error('Called the host IPC')}}})
   })
   await page.goto(url+'#parameters')
   await page.locator('#params .entry').first().waitFor()
   assert.deepEqual(await page.locator('nav [data-action^="go:"]').allTextContents(),['アバター','Expression','ポーズ','ShapeKey','Object','専用ギミック','着替え','VR','パラメータ','コミュニケーション','カメラ','ユーザー','フレンド','ワールド','設定','一般','外観','詳細設定','接続'])
   assert.equal(await page.locator('header .nav-pages [aria-current]').textContent(),'パラメータ')
   for(const width of [568,638,759,760,1008]){
     await page.setViewportSize({width,height:512})
     assert.ok(await page.evaluate(()=>document.body.scrollWidth<=innerWidth),'header with Expression Menu at '+width)
   }
   await page.setViewportSize({width:1240,height:720})
   assert.ok(await page.locator('#titlebar').isHidden())
   const parameters=page.locator('#params .entry')
   assert.equal(await parameters.count(),23)
   assert.equal(await parameters.filter({hasText:'VRCEmote'}).count(),1)
   await page.locator('[data-action="go:deck"]').click()
   assert.deepEqual(await page.locator('.profile h2').allTextContents(),['Basic','Sample'])
   assert.equal(await page.locator('.profile :is(svg,img):not(kbd svg,.camera-pause svg)').count(),0)
   assert.equal(await page.locator('.profile .shortcuts kbd .mouse-key').count(),2)
   assert.equal(await page.locator('.profile .shortcuts kbd .keycap text').textContent(),'T')
   assert.equal(await page.locator('.profile .card').first().evaluate(el=>getComputedStyle(el,'::before').borderLeftWidth),'2px')
   assert.ok(await page.locator('.profile .card').evaluateAll(rows=>rows.every(row=>row.getBoundingClientRect().height<=34)))
   assert.ok(await page.locator('nav [aria-current],.profile :is(h2,h3,button)').evaluateAll(nodes=>
     nodes.every(node=>getComputedStyle(node).fontWeight==='400')))
   assert.equal(await page.locator('.profile').first().locator('[data-hold="touch:0"]').count(),1)
   assert.ok(await page.locator('.camera-pause').first().isVisible())
   assert.ok(await page.locator('[data-hold="touch:0"]').isDisabled())
   const places=()=>page.locator('.profile .card').evaluateAll(all=>all.filter(el=>el.getClientRects().length).map(el=>el.getBoundingClientRect().top))
   const gimmick=page.locator('.profile').last()
   const heading=gimmick.locator('h2 button')
   const actions=gimmick.locator('[data-action="action:1"]')
   assert.equal(await actions.count(),3)
   await heading.press('Enter')
   assert.equal(await heading.getAttribute('aria-expanded'),'false')
   assert.ok(await actions.first().isHidden())
   assert.ok(await page.locator('[data-hold="touch:0"]').isVisible())
   await gimmick.locator('[data-action="profileSwitch"]').click()
   await page.waitForFunction(()=>state.disabledProfiles.includes('Sample'))
   const still=await places()
   const click=(action:string)=>page.locator('[data-action="'+action+'"]').first().click()
   const pauseWithCamera=page.locator('[data-action="pauseGimmicksWithCamera"]')
   await click('go:settings')
   assert.equal(await pauseWithCamera.getAttribute('aria-checked'),'true')
   await pauseWithCamera.click()
   await page.waitForFunction(()=>snapshot.cameraOpen&&!snapshot.config.pauseGimmicksWithCamera&&!snapshot.gimmicksPausedByCamera)
   await click('go:deck')
   assert.ok(await page.locator('.camera-pause').first().isHidden())
   assert.ok(await page.locator('[data-hold="touch:0"]').isEnabled())
   assert.deepEqual(await places(),still,'The camera must not move the gimmicks')
   await click('go:settings')
   assert.equal(await pauseWithCamera.getAttribute('aria-checked'),'false')
   await pauseWithCamera.click()
   await page.waitForFunction(()=>snapshot.cameraOpen&&snapshot.gimmicksPausedByCamera)
   await click('go:deck')
   assert.ok(await page.locator('.camera-pause').first().isVisible())
   assert.ok(await page.locator('[data-hold="touch:0"]').isDisabled())
   await click('go:avatar')
   await click('go:deck')
   assert.ok(await actions.first().isHidden())
   await heading.click()
   assert.equal(await heading.getAttribute('aria-expanded'),'true')
   assert.ok(await actions.first().isVisible())
   assert.equal(await gimmick.locator('[data-action="profileSwitch"]').getAttribute('aria-pressed'),'false')
   await click('go:expressions')
   const menu=page.locator('#expressions')
   const row=(name:string)=>menu.locator('button[aria-label="'+name+'"]')
   await row('表情').waitFor()
   const artwork=(name:string)=>row(name).locator('.menu-symbol img')
   await artwork('表情').waitFor({state:'attached'})
   assert.ok(await artwork('表情').evaluate(img=>img.getAttribute('src')!.startsWith('data:image/svg+xml;base64,')
     &&getComputedStyle(img.parentElement!).maskImage!=='none'))
   assert.equal(await row('表情').locator('svg').count(),0)
   const symbol=(name:string)=>row(name).locator('.menu-symbol svg path').getAttribute('d')
   assert.notEqual(await symbol('衣装・アクセサリー'),await symbol('エフェクト'))
   // The fixture's single-color SVG is teal. Its mask and the built-in
   // symbols must use the same accent, including after a theme change.
   const checkSymbolColor=async()=>{
     await artwork('表情').waitFor({state:'attached'})
     const tint=await artwork('表情').evaluate(img=>getComputedStyle(img.parentElement!).backgroundColor)
     assert.equal(tint,await row('衣装・アクセサリー').locator('.menu-symbol svg').evaluate(svg=>getComputedStyle(svg).stroke))
     return tint
   }
   const originalTint=await checkSymbolColor()
   for(const accent of ['#ec4899','']){
     await click('go:settings')
     await click('go:appearance')
     await click('appearance:accent:'+accent)
     await page.waitForFunction(value=>state.config.appearance.accent===value,accent)
     await click('go:expressions')
     assert.equal((await checkSymbolColor())===originalTint,accent==='')
   }
   assert.ok(await menu.locator('.menu-row').evaluateAll(rows=>rows.every(row=>
     getComputedStyle(row).fontWeight==='400'&&row.getBoundingClientRect().height<=34)))
   assert.equal(await page.locator('header .nav-pages [aria-current]').textContent(),'Expression')
   assert.equal(await page.locator('#content h2').count(),0)
   const branch=(name:string)=>menu.locator('.menu-tools[aria-label="'+name+'"]')
   const tool=(name:string,action:string)=>branch(name).locator('[data-action="menuExpand:'+action+'"]')
   const rootName='Expression Menu'
   assert.equal(await page.locator('#content > .menu-tools').count(),0)
   assert.equal(await menu.getByRole('button',{name:rootName,exact:true}).getAttribute('aria-expanded'),'true')
   for(const label of [rootName,'表情','衣装・アクセサリー','エフェクト','Quick Actions']){
     const buttons=branch(label).locator('button')
     assert.deepEqual(await buttons.allTextContents(),[''])
     assert.deepEqual(await buttons.evaluateAll(nodes=>nodes.map(b=>b.getAttribute('aria-label'))),[label===rootName?'全段':'1段'])
     assert.equal(await buttons.locator('svg:visible').count(),1)
     assert.ok(await buttons.evaluate(button=>[button,button.parentElement!].every(el=>{
       const css=getComputedStyle(el)
       return css.borderTopWidth==='0px'&&css.boxShadow==='none'&&css.backgroundColor==='rgba(0, 0, 0, 0)'
     })))
   }
   assert.equal(await page.getByText('VRCQ for Unity',{exact:true}).count(),0)
   assert.equal(await page.locator('[data-action="param"]').count(),0)
   assert.equal(await row('笑顔').count(),0)
   const tx=await page.evaluate(()=>snapshot.tx)
   await tool('表情','level').click()
   await row('笑顔').waitFor()
   await artwork('笑顔').waitFor()
   assert.equal(await artwork('笑顔').evaluate(img=>getComputedStyle(img.parentElement!).maskImage),'none')
   assert.notEqual(await symbol('ウィンク'),await symbol('驚き'))
   assert.equal(await row('ジャケット').count(),0)
   assert.equal(await menu.getByRole('slider').count(),0)
   const outfit='衣装・アクセサリー'
   const slot=await tool(outfit,'level').boundingBox()
   const arrow=()=>branch(outfit).locator('svg path').getAttribute('d')
   const closedArrow=await arrow()
   await tool(outfit,'level').click()
   await tool(outfit,'all').waitFor()
   assert.deepEqual(await tool(outfit,'all').boundingBox(),slot)
   const openArrow=await arrow()
   await tool(outfit,'all').click()
   await tool(outfit,'collapse').waitFor()
   assert.deepEqual(await tool(outfit,'collapse').boundingBox(),slot)
   assert.equal(new Set([closedArrow,openArrow,await arrow()]).size,3)
   assert.equal(await tool('アクセサリー','collapse').locator('svg path').getAttribute('d'),openArrow)
   await row('メガネ').waitFor()
   assert.equal(await menu.getByRole('slider').count(),0)
   await tool('アクセサリー','collapse').click()
   await row('メガネ').waitFor({state:'detached'})
   assert.equal(await arrow(),openArrow)
   assert.ok(await row('ジャケット').isVisible())
   assert.ok(await row('笑顔').isVisible())
   await menu.getByRole('button',{name:rootName,exact:true}).click()
   await row('表情').waitFor({state:'detached'})
   await tool(rootName,'level').click()
   await row('表情').waitFor()
   assert.equal(await row('笑顔').count(),0)
   await tool(rootName,'all').click()
   await row('笑顔').waitFor()
   await row('メガネ').waitFor()
   assert.ok(await menu.locator('#heightBar').isEnabled())
   assert.equal(await menu.locator('.menu-native').count(),3)
   assert.ok(await menu.locator('[data-action=heightReset]').isDisabled())
   await tool(rootName,'collapse').waitFor()
   assert.equal(await menu.locator('.menu-axes input').count(),8)
   assert.equal(await menu.locator('.badge').count(),0)
   assert.doesNotMatch(await menu.innerText(),/ON|OFF|2軸|4軸|回転|押す/)
   assert.equal(await page.evaluate(()=>snapshot.tx),tx)
   assert.ok(await tool(rootName,'collapse').isEnabled())
   // Every menu slider returns to its value when the avatar loaded.
   const axis=menu.locator('.axis-line').first(),start=await axis.locator('input').inputValue()
   assert.ok(await axis.locator('.reset').isDisabled())
   await axis.locator('input').press(start==='1'?'Home':'End')
   await axis.locator('.reset:enabled').click()
   await page.waitForFunction(value=>document.querySelector<HTMLInputElement>('.axis-line input')!.value===value,start)
   await axis.locator('.reset:disabled').waitFor()
   assert.equal(await menu.locator('.shape-row').count(),0)
   assert.doesNotMatch(await menu.innerText(),/Runtime ShapeKey/)
   await page.locator('[data-action="go:shapeKeys"]').click()
   const shapes=page.locator('#shapeKeys')
   const hair=shapes.getByRole('slider',{name:'前髪の長さ'})
   await hair.waitFor()
   assert.equal(await hair.inputValue(),'0.25')
   assert.equal(await shapes.locator('section').count(),2)
   const revision=await page.evaluate(()=>snapshot.expressionMenu?.revision)
   await hair.fill('0.75')
   await page.waitForFunction(()=>snapshot.params.VRCQ_SK_L_0123456789abcdef===0.75)
   assert.equal(await hair.evaluate(el=>el.nextElementSibling?.textContent),'75%')
   const resetHair=shapes.getByRole('button',{name:'前髪の長さ 初期値に戻す'})
   await resetHair.click()
   await page.waitForFunction(()=>snapshot.params.VRCQ_SK_L_0123456789abcdef===0.25)
   assert.ok(await resetHair.isDisabled())
   const ears=shapes.getByRole('slider',{name:'耳の角度'})
   await ears.press('End')
   await page.waitForFunction(()=>snapshot.params.VRCQ_SK_G_fedcba9876543210===1)
   await shapes.locator('summary',{hasText:'Body'}).click()
   assert.ok(await ears.isHidden())
   // A key with a slider for each side says which one others see.
   assert.equal(await page.evaluate(()=>{
     const key=(label:string,global:boolean)=>({label,global,enabled:true,initial:0,value:0}),before=state.shapeKeys
     state.shapeKeys=[{mesh:'Hair',keys:[key('A',false)]},{mesh:'Hair',keys:[key('A',true),key('B',true)]},{mesh:'Body',keys:[key('A',true)]}]
     const html=shapeKeyView()
     state.shapeKeys=before
     return html.match(/他の人向け/g)?.length
   }),1)
   const search=shapes.getByRole('searchbox')
   await search.fill('耳')
   assert.ok(await ears.isVisible()&&await hair.isHidden())
   await search.fill('hair')
   assert.ok(await hair.isVisible()&&await ears.isHidden())
   await search.fill('NoSuchMesh')
   assert.ok(await shapes.locator('p').isVisible())
   await search.fill('')
   assert.ok(await hair.isVisible()&&await ears.isHidden())
   assert.equal(await page.evaluate(()=>snapshot.expressionMenu?.revision),revision)
   await page.locator('[data-action="go:expressions"]').click()
   await shapes.waitFor({state:'detached'})
   // The menu folds when its page closes.
   await tool(rootName,'all').click()
   await row('笑顔').waitFor()
   await menu.locator('#heightBar').fill('1.73')
   await page.waitForFunction(()=>snapshot.eyeHeight.metres===Math.fround(1.73))
   await page.evaluate(()=>{
     state.eyeHeight={...state.eyeHeight,defaultMetres:1.35}
     paintQuickActions()
     document.querySelector<HTMLButtonElement>('[data-action=heightReset]')!.click()
   })
   await page.waitForFunction(()=>snapshot.eyeHeight.metres===Math.fround(1.35))
   await tool(rootName,'collapse').click()
   await row('メガネ').waitFor({state:'detached'})
   await tool(rootName,'level').click()
   await row('表情').click()
   await row('ウィンク').click()
   await page.waitForFunction(()=>snapshot.params.Expression===3)
   assert.equal(await row('ウィンク').getAttribute('aria-checked'),'true')
   // The guide to a hovered item stays unbroken beside each open folder above it.
   const nested=row('ウィンク')
   await nested.hover()
   assert.ok(await nested.evaluate(el=>{
     const items=[]
     for(let item=el.closest('.tree-item');item;item=item.parentElement!.closest('.tree-item'))items.push(item)
     return items.length>0&&items.every(item=>{
       const css=getComputedStyle(item.firstElementChild!,'::before')
       return css.borderLeftWidth==='2px'&&css.borderLeftColor===css.borderBottomColor
     })
   }))
   await row('目の開き').click()
   const radial=menu.getByRole('slider',{name:'目の開き'})
   await radial.press('End')
   await page.waitForFunction(()=>snapshot.params.EyesMood===1)
   assert.ok(await page.evaluate(()=>state.floats.includes('EyesMood')))
   await page.setViewportSize({width:1008,height:704})
   const menuToggles=menu.locator('.menu-toggles').first()
   assert.deepEqual(await menuToggles.getByRole('switch').allTextContents(),['笑顔','ウィンク','驚き'])
   assert.equal(await menuToggles.locator('.menu-check:visible').count(),1)
   const gridColumns=()=>menuToggles.getByRole('switch').evaluateAll(nodes=>
     new Set(nodes.map(button=>button.getBoundingClientRect().left)).size)
   assert.equal(await gridColumns(),3)
   const checkIndent=async()=>{
     const parent=await menu.locator(':scope > .menu-branch').boundingBox()
     const folder=await row('表情').boundingBox()
     const card=await menuToggles.boundingBox()
     const quick=await row('Quick Actions').boundingBox()
     assert.ok(parent&&folder&&card&&quick&&parent.x<folder.x&&folder.x<card.x&&quick.x===folder.x)
   }
   await checkIndent()
   if(process.env.VRCQ_SCREENSHOTS==='1'){
     fs.mkdirSync('build/work/screenshots/app',{recursive:true})
     await page.screenshot({path:'build/work/screenshots/app/Expressions.png'})
   }
   await page.setViewportSize({width:468,height:512})
   assert.equal(await gridColumns(),2)
   assert.ok(await menuToggles.evaluate(el=>el.scrollWidth<=el.clientWidth))
   assert.ok(await page.evaluate(()=>document.body.scrollWidth<=innerWidth))
   await page.setViewportSize({width:638,height:512})
   assert.equal(await gridColumns(),3)
   await checkIndent()
   assert.equal(await branch(rootName).locator('svg:visible').count(),1)
   assert.ok(await page.evaluate(()=>$('main').scrollWidth<=$('main').clientWidth&&document.body.scrollWidth<=innerWidth))
   await row('笑顔').click()
   await page.waitForFunction(()=>snapshot.params.Expression===1)
   assert.equal(await row('ウィンク').getAttribute('aria-checked'),'false')
   await row('笑顔').click()
   await page.waitForFunction(()=>snapshot.params.Expression===0)
   await row('視線').click()
   await menu.getByRole('slider',{name:'左 ↔ 右'}).press('Home')
   await page.waitForFunction(()=>snapshot.params['Face/X']===-1)
   await row('衣装・アクセサリー').click()
   await row('アクセサリー').click()
   await row('メガネ').click()
   await page.waitForFunction(()=>snapshot.params['Accessories/Glasses']===true)
   assert.ok(await row('笑顔').isVisible())
   await row('衣装に戻る').click()
   await row('メガネ').waitFor({state:'detached'})
   assert.ok(await row('笑顔').isVisible())
   await row('表情').click()
   await row('エフェクト').click()
   await row('カラー').click()
   await menu.getByRole('slider',{name:'青'}).press('End')
   await page.waitForFunction(()=>snapshot.params['Fx/Down']===1)
   assert.equal(await menu.getByRole('slider').count(),4)
   assert.ok(await row('未対応').isDisabled())
   await row('きらめき').click()
   await page.waitForFunction(()=>snapshot.params['FX/Sparkle']===true)
   await page.waitForFunction(()=>snapshot.params['FX/Sparkle']===false)
   await page.evaluate(()=>rpc('pause',{value:true}))
   await page.waitForFunction(()=>state.paused)
   assert.equal(await page.locator('#expressions :is(input,button):enabled').count(),0)
   await page.evaluate(()=>rpc('pause',{value:false}))
   await page.waitForFunction(()=>!state.paused)
   assert.equal(await page.evaluate(()=>state.config.library.length),0)
   const link=page.locator('header #connection .chain')
   await link.click()
   await page.waitForFunction(()=>!snapshot.config.osc&&snapshot.receive===0&&!snapshot.hasExpressions)
   assert.equal(await link.getAttribute('aria-checked'),'false')
   assert.equal(await page.locator('#expressions').count(),0)
   await link.click()
   await page.waitForFunction(()=>snapshot.config.osc&&snapshot.connected&&snapshot.hasExpressions)
   assert.equal(await link.getAttribute('aria-checked'),'true')
   await click('go:shapeKeys')
   await hair.waitFor()
   assert.equal(await page.locator('#expressions').count(),0)
   // Reconnecting to the simulator reloads the avatar's values.
   assert.equal(await ears.inputValue(),'0')
   await ears.press('End')
   await page.waitForFunction(()=>snapshot.params.VRCQ_SK_G_fedcba9876543210===1)
   assert.ok(await page.evaluate(()=>$('main').scrollWidth<=$('main').clientWidth))
   await hair.press('End')
   await page.waitForFunction(()=>snapshot.params.VRCQ_SK_L_0123456789abcdef===1&&!snapshot.expressionMenu)
   await resetHair.click()
   await page.waitForFunction(()=>snapshot.params.VRCQ_SK_L_0123456789abcdef===0.25)
   await page.setViewportSize({width:1240,height:720})
   if(process.env.VRCQ_SCREENSHOTS==='1'){
     await page.screenshot({path:'build/work/screenshots/app/ShapeKeys.png'})
   }
   await click('go:objects')
   const objects=page.locator('#objects'),costume=objects.getByRole('switch',{name:'Costume'}).first(),hat=objects.getByRole('switch',{name:'Hat'})
   await costume.waitFor()
   assert.deepEqual(await objects.getByRole('switch').evaluateAll(all=>all.map(el=>el.getAttribute('aria-checked'))),['true','false','true'])
   assert.equal(await objects.locator('section').count(),2)
   assert.equal(await objects.locator('.tree-item .tree-item').count(),1)
   // The Costume has a switch for each side.
   assert.deepEqual(await objects.locator('small').allTextContents(),['自分だけに見える','全員に見える','他の人向け'])
   await hat.click()
   await page.waitForFunction(()=>snapshot.params.VRCQ_OB_L_1123456789abcdef===true)
   // The tree guides must stop at the outlined parent and child switches.
   assert.ok(await costume.evaluate(el=>parseFloat(getComputedStyle(el,'::after').top)>=el.clientHeight))
   assert.ok(await hat.evaluate(el=>{
     const elbow=getComputedStyle(el,'::before')
     return parseFloat(elbow.left)+parseFloat(elbow.width)<=0
   }))
   await costume.click()
   await page.waitForFunction(()=>snapshot.params.VRCQ_OB_L_0123456789abcdef===false)
   await page.waitForFunction(()=>document.querySelector('#objects [role=switch]')!.getAttribute('aria-checked')==='false')
   assert.equal(await hat.getAttribute('aria-checked'),'true')
   const find=objects.getByRole('searchbox')
   await find.fill('hat')
   assert.ok(await hat.isVisible()&&await costume.isVisible()&&await objects.locator('section').nth(1).isHidden())
   await find.fill('nothing like this')
   assert.ok(await hat.isHidden()&&await objects.locator('p').isVisible())
   await find.fill('')
   assert.equal(await objects.getByRole('switch').count(),3)
   if(process.env.VRCQ_SCREENSHOTS==='1')await page.screenshot({path:'build/work/screenshots/app/Objects.png'})
   // The pose page has the same reset beside its height slider.
   await click('go:pose')
   await page.locator('.pose-size').waitFor()
   await page.evaluate(()=>{
     state.eyeHeight={...state.eyeHeight,defaultMetres:1.45}
     paintHeightReset()
     document.querySelector<HTMLButtonElement>('.pose-size .height-reset')!.click()
   })
   await page.waitForFunction(()=>snapshot.eyeHeight.metres===Math.fround(1.45))
   console.log('PASS Unity expression tree, shared Int values, nested menus, cycles, puppets and auto reset')
   const sample=(name:string)=>JSON.parse(fs.readFileSync(join(import.meta.dirname,'../examples/Studio',name+'.json'),'utf8'))
   await click('go:camera')
   await page.locator('.mode-options').waitFor()
   assert.equal(await page.locator('main nav').count(),0)
   assert.ok(await page.locator('header #connection[data-status=connected] .chain').isVisible())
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
   assert.deepEqual(await page.locator('#cameraLinks button:not(.reset),input#photoDelay,#cameraLinks [data-lens]').evaluateAll(nodes=>nodes.map(node=>node.getAttribute('data-key')||node.getAttribute('data-lens')||node.id)),['Capture','photoDelay','Zoom','Exposure','Streaming','Close'])
   assert.equal(await page.locator('[data-action="camera:wide"],#viewfinder [data-action="camera:spout"]').count(),0)
   assert.equal(await page.locator('[data-action="camera:photo"]').textContent(),'撮影')
   assert.ok((await page.locator('.photo-controls label').textContent())?.includes('タイマー'))
   assert.equal(await page.locator('[data-lens="Streaming"]').count(),0)
   const waitForVideo=()=>page.waitForFunction(()=>document.querySelector<HTMLImageElement>('#cameraImage')?.naturalWidth===640)
   await waitForVideo()
   assert.equal(await page.locator('[data-action="camera:resolution"],dialog[open]').count(),0)
   assert.equal(await page.locator('#cameraSettings #cameraResolution h2').textContent(),'解像度')
   const videoSize=page.locator('#videoSize')
   assert.equal(await videoSize.textContent(),'Spout 1920×1080 → 640×360')
   assert.deepEqual(await page.locator('#cameraResolution :is(select,input,button)').evaluateAll(nodes=>nodes.map(el=>el.id)),['previewEdge','previewFps'])
   assert.equal(await page.locator('#previewFps').inputValue(),'10')
   // Even a slow settings write must not delay the first frame at the new size.
   assert.equal(await page.evaluate(()=>{
     const edge=document.querySelector<HTMLSelectElement>('#previewEdge')!
     edge.value='960'
     edge.dispatchEvent(new Event('change',{bubbles:true}))
     return $('#videoSize').textContent
   }),'Spout 1920×1080 → 960×540')
   await page.waitForFunction(()=>snapshot.config.cameraPreview.edge===960)
   await page.locator('#previewEdge').selectOption('1280')
   await page.waitForFunction(()=>document.querySelector<HTMLImageElement>('#cameraImage')?.naturalWidth===1280)
   assert.equal(await videoSize.textContent(),'Spout 1920×1080 → 1280×720')
   await page.locator('#previewFps').selectOption('15')
   await page.waitForFunction(()=>snapshot.config.cameraPreview.fps===15)
   await click('go:deck')
   await click('go:camera')
   assert.equal(await page.locator('#previewEdge').inputValue(),'1280')
   assert.equal(await page.locator('#previewFps').inputValue(),'15')
   await page.locator('#previewEdge').selectOption('640')
   await waitForVideo()
   await page.locator('#previewFps').selectOption('10')
   await page.waitForFunction(()=>snapshot.config.cameraPreview.fps===10)
   const spout=page.locator('[data-action="camera:spout"]')
   const cameraButton=page.locator('#cameraLinks [data-action="camera:spout"] + button')
   assert.equal(await cameraButton.textContent(),'カメラを閉じる')
   const previewHeight=(await page.locator('#viewfinder').boundingBox())!.height
   // Change the sender's proportions without resizing the window. A portrait
   // frame must fit above the settings, and a wider one should fill its column.
   for(const [width,height] of [[480,360],[360,640],[630,270]]){
     const layout=await page.evaluate(async([width,height])=>{
       const post=bridge.postMessage
       closePreview()
       try{
         bridge.postMessage=body=>{
           const req=JSON.parse(body)
           if(req.op!=='cameraFrame')return post(body)
           const image='data:image/svg+xml,'+encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}"/>`)
           window.receive(req.id,{data:req.active?{image,width,height,previewWidth:width,previewHeight:height}:{}})
         }
         state.simulation=false
         paintPreview()
         await Promise.resolve()
         const view=$('#viewfinder').getBoundingClientRect()
         const controls=$('#cameraControls').getBoundingClientRect()
         return {width:view.width,height:view.height,above:view.bottom<=controls.top&&controls.bottom<=innerHeight}
       }finally{
         closePreview()
         state.simulation=true
         bridge.postMessage=post
         paintPreview()
       }
     },[width,height])
     assert.ok(layout.width>0&&Math.abs(layout.height-layout.width*height/width)<1&&layout.above)
   }
   // A Windows sender may outlive Streaming=false. A pending GPU frame
   // must not put the last picture back after the reader was released.
   const lateFrame=await page.evaluate(async()=>{
     const post=bridge.postMessage,frames:{id:number;active:boolean}[]=[]
     const image=$('#cameraImage') as HTMLImageElement
     const last=image.src
     closePreview()
     try{
       bridge.postMessage=body=>{
         const req=JSON.parse(body)
         if(req.op!=='cameraFrame')return post(body)
         frames.push(req)
         if(!req.active)window.receive(req.id,{data:{}})
       }
       state.simulation=false
       paintPreview()
       state.camera!.Streaming.value=false
       paintPreview()
       window.receive(frames[0].id,{data:{image:last}})
       await Promise.resolve()
       return {calls:frames.map(r=>r.active),hidden:image.hidden,src:image.getAttribute('src')}
     }finally{
       closePreview()
       bridge.postMessage=post
       state.simulation=true
       state.camera!.Streaming.value=true
       paintPreview()
     }
   })
   assert.deepEqual(lateFrame,{calls:[true,false],hidden:true,src:null})
   assert.equal(await spout.getAttribute('aria-pressed'),'true')
   await spout.click()
   await page.waitForFunction(()=>!snapshot.config.streamOutput&&snapshot.camera?.Streaming.value===false)
   await page.locator('#previewEmpty').waitFor()
   assert.equal(await page.locator('#cameraImage').getAttribute('src'),null)
   assert.equal((await page.locator('#viewfinder').boundingBox())!.height,previewHeight)
   assert.equal(await videoSize.textContent(),'Spout 未受信')
   assert.equal(await spout.getAttribute('aria-pressed'),'false')
   const startStream=page.locator('[data-action="camera:startStream"]')
   assert.equal(await startStream.textContent(),'Spout をオンにする')
   await page.locator('[data-lens="Mode"][value="0"]').click()
   await page.waitForFunction(()=>!snapshot.cameraOpen)
   // Only VRChat opens the camera. VRCQ offers no control that pretends to.
   assert.equal(await cameraButton.textContent(),'カメラを閉じる')
   assert.ok(await cameraButton.isDisabled())
   assert.ok(await page.locator('.mode-options button').evaluateAll(all=>all.every(el=>(el as HTMLButtonElement).disabled)))
   assert.ok(await startStream.isHidden())
   assert.ok(await page.locator('[data-key="Capture"]').isDisabled())
   assert.match((await page.locator('#previewInfo').textContent())!,/クイックメニュー/)
   const openInGame=(value:number)=>page.evaluate(value=>rpc('camera',{name:'vrc_camera_mode',args:{value}}),value)
   await openInGame(2)
   await page.waitForFunction(()=>snapshot.cameraOpen&&snapshot.camera?.Mode.value===2)
   assert.ok(await cameraButton.isEnabled())
   assert.ok(await page.locator('[data-key="Capture"]').isEnabled())
   assert.equal(await cameraButton.textContent(),'カメラを閉じる')
   assert.equal(await spout.getAttribute('aria-pressed'),'false')
   await cameraButton.click()
   await page.waitForFunction(()=>!snapshot.cameraOpen&&snapshot.camera?.Mode.value===0)
   const modeWrites=await page.evaluate(async()=>{
     const {log}=await rpc('state',{monitor:true})
     return log!.filter(([dir,path])=>dir==='TX'&&['/usercamera/Mode','/usercamera/Close'].includes(path))
       .slice(0,3).reverse()
   })
   assert.deepEqual(modeWrites,[0,2,0].map(value=>['TX','/usercamera/Mode',[value]]))
   await openInGame(1)
   await page.waitForFunction(()=>snapshot.cameraOpen&&snapshot.camera?.Mode.value===1)
   // Simulate a successful UDP send with no corresponding change in VRChat.
   // The UI must keep the confirmed mode, allow retries and leave Spout off.
   const ignoredMode=await page.evaluate(async()=>{
     const post=bridge.postMessage,writes:string[]=[]
     try{
       bridge.postMessage=body=>{
         const req=JSON.parse(body)
         if(req.op==='camera'||req.op==='streamOutput'){
           writes.push(req.name??req.op)
           return window.receive(req.id,{data:{status:'sent'}})
         }
         if(req.op==='refresh')writes.push('refresh')
         post(body)
       }
       $('[data-lens="Mode"][value="3"]').click()
       $('[data-action="camera:startStream"]').click()
       const selected=$('.mode-options [aria-pressed="true"]').textContent
       const start=performance.now()
       while($('#toast').hidden&&performance.now()-start<3500)await new Promise(resolve=>requestAnimationFrame(resolve))
       return {selected,writes,notice:$('#toast').textContent}
     }finally{bridge.postMessage=post}
   })
   assert.equal(ignoredMode.selected,'写真')
   assert.deepEqual(ignoredMode.writes,['vrc_camera_mode','vrc_camera_mode','refresh'])
   assert.match(ignoredMode.notice??'',/モードの変更/)
   await cameraButton.click()
   await page.waitForFunction(()=>!snapshot.cameraOpen)
   await spout.click()
   await page.waitForFunction(()=>snapshot.config.streamOutput&&snapshot.camera?.Streaming.value===true)
   assert.equal(await selectedMode.textContent(),'オフ','Spout alone should keep the camera mode')
   assert.ok(await cameraButton.isDisabled())
   await spout.click()
   await page.waitForFunction(()=>!snapshot.config.streamOutput&&snapshot.camera?.Streaming.value===false)
   await click('go:deck')
   assert.ok(await page.locator('.camera-pause').first().isHidden())
   assert.ok(await page.locator('[data-hold="touch:0"]').isEnabled())
   await click('go:camera')
   await openInGame(1)
   await click('camera:startStream')
   await page.waitForFunction(()=>snapshot.cameraOpen&&snapshot.config.streamOutput&&snapshot.camera?.Mode.value===2&&snapshot.camera?.Streaming.value===true)
   await waitForVideo()
   assert.equal(await videoSize.textContent(),'Spout 1920×1080 → 640×360')
   // Hold all replies, including a state read already in flight. Success
   // and failure of older clicks must not overwrite a more recent value.
   const toggles=await page.evaluate(async()=>{
     // Wait in the same task that takes over the bridge, so the next poll
     // cannot start between a Playwright readiness check and the interception.
     while(busy||edits.size)await new Promise(resolve=>requestAnimationFrame(resolve))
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
   await waitForVideo()
   assert.equal(await page.evaluate(()=>state.mcpRunning),false)
   const firstFrame=await page.locator('#cameraImage').getAttribute('src')
   await page.waitForFunction(prev=>document.querySelector<HTMLImageElement>('#cameraImage')!.src!==prev,firstFrame)
   assert.ok(await page.locator('#cameraImage').isVisible())
   const zoomReset=page.locator('[data-action="camera:reset"][data-key="Zoom"]')
   await zoomReset.click()
   await page.waitForFunction(()=>snapshot.camera?.Zoom?.value===45)
   assert.ok(await zoomReset.isDisabled())
   assert.deepEqual(await page.evaluate(()=>Object.entries(state.camera??{}).filter(([,c])=>c.schema&&c.schema.type!=='boolean'&&c.default==null).map(([key])=>key)),['Mode','PlayDelayed'])
   await page.locator('[data-lens="Zoom"]').fill('112.56')
   await page.locator('[data-lens="Exposure"]').fill('-9.87')
   await page.waitForFunction(()=>document.querySelector('[data-lens="Zoom"]+output')?.textContent==='112.56')
   assert.ok(await page.locator('[data-lens="Zoom"]').evaluate(slider=>{
     slider.focus()
     const css=getComputedStyle(slider)
     return css.outlineStyle==='none'&&css.borderTopWidth==='0px'&&css.boxShadow==='none'
   }))
   for(const size of [{width:568,height:512},{width:613,height:909},{width:638,height:512},{width:1008,height:612},{width:1202,height:720},{width:1248,height:720}]){
     await page.setViewportSize(size)
     // Measure every readout with both fonts/label widths, independent of
     // the current OSC values. Restoring the text is synchronous with the check.
     assert.ok(await page.evaluate(()=>{
       const original=document.documentElement.lang
       try{
         for(const language of ['ja','en','ko','zh','es','pt']){
           document.documentElement.lang=language
           for(const output of document.querySelectorAll<HTMLOutputElement>('.lens-row output,.photo-controls output')){
             const slider=output.previousElementSibling!, text=output.textContent
             const before=slider.getBoundingClientRect()
             try{
               for(const sample of (slider.id==='photoDelay'?['0','10秒','10 s']:['0','112.56','-24.99','359.99'])){
                 output.textContent=sample
                 const after=slider.getBoundingClientRect()
                 const range=document.createRange()
                 range.selectNodeContents(output)
                 if(range.getClientRects().length!==1||output.scrollWidth>output.clientWidth+1||
                    before.x!==after.x||before.width!==after.width||before.y!==after.y)return false
               }
             }finally{output.textContent=text}
           }
         }
         return true
       }finally{document.documentElement.lang=original}
     }),'numeric camera readouts stay on one line without moving the sliders at '+size.width)
     if(process.env.VRCQ_SCREENSHOTS==='1'&&[638,1202].includes(size.width))
       await page.screenshot({path:'build/work/screenshots/app/CameraNumbers'+size.width+'.png'})
     const view=await page.locator('#viewfinder').boundingBox()
     const links=await page.locator('#cameraLinks').boundingBox()
     const controls=await page.locator('#cameraControls').boundingBox()
     assert.ok(view&&links&&controls)
     assert.ok(view.x+view.width<=links.x&&links.width<view.width)
     assert.ok(Math.abs(view.height-view.width*9/16)<1)
     // At the minimum width the capture buttons are taller than the picture, which stays centred beside them.
     if(size.width<613)assert.ok(links.height>view.height&&Math.abs(view.y+view.height/2-links.y-links.height/2)<1)
     else assert.ok(links.y===view.y&&Math.abs(view.height-links.height)<1)
     assert.ok(Math.abs(view.width+links.width+8-(await page.locator('.camera-top').boundingBox())!.width)<1)
     assert.ok(await page.locator('#cameraLinks').evaluate(el=>el.scrollHeight<=el.clientHeight+1))
     assert.ok(view.y+view.height<=controls.y&&controls.y+controls.height<=size.height)
     assert.ok(await page.evaluate(()=>{
       const modes=[...document.querySelectorAll('.mode-options button')].map(b=>b.getBoundingClientRect())
       const cards=[...document.querySelectorAll('#cameraSettings .camera-buttons')]
       const widths=cards.flatMap(card=>[...card.querySelectorAll('button')].map(button=>button.getBoundingClientRect().width))
       return modes.every((box,i)=>!i||Math.abs(box.left-modes[i-1].right)<=1)
         &&Math.max(...widths)-Math.min(...widths)<1
         &&cards[0].getBoundingClientRect().right<cards[cards.length-1].getBoundingClientRect().left
     }),'camera toggle layout at '+size.width)
     const shutter=(await page.locator('[data-key="Capture"]').boundingBox())!.height
     assert.ok(size.width<=638?shutter>=28&&shutter<48:shutter===48)
     for(const group of ['.mode-options','#cameraBasics .camera-buttons']){
       const rows=await page.locator(group+' button').evaluateAll(nodes=>new Set(nodes.map(node=>node.getBoundingClientRect().top)).size)
       assert.equal(rows,1,group+' at '+size.width)
     }
     assert.ok(await page.evaluate(()=>{
       const resolution=$('#cameraResolution').getBoundingClientRect()
       const visibility=$('#cameraImageSettings section').getBoundingClientRect()
       return resolution.left>visibility.right&&Math.abs(resolution.top-visibility.top)<1&&
         Math.abs(resolution.width-visibility.width)<1
     }),'resolution and visibility share the same grid at '+size.width)
     assert.ok(await page.evaluate(()=>['main','#cameraControls','#cameraLinks','.mode-options','#cameraResolution .panel','#cameraResolution .section'].every(selector=>{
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
   const viewpoint=()=>page.evaluate(async()=>{await poll();return snapshot.viewpoint!})
   const near=(actual:number[],expected:number[],message:string)=>
     assert.ok(actual.every((v,i)=>Math.abs(v-expected[i])<.01),message+': '+actual)
   const origin=await viewpoint()
   const aim=page.locator('[data-handle="aim"]')
   assert.ok(await aim.isDisabled(),'VRChat aims while it follows the user')
   await page.locator('[data-lens="LookAtMe"]').click()
   await page.waitForFunction(()=>state.camera!.LookAtMe.value===false)
   assert.ok(await aim.isEnabled())
   await aim.scrollIntoViewIfNeeded()
   const slider=page.locator('[data-sensitivity="aim"]')
   await slider.fill('200')
   await page.waitForFunction(()=>snapshot.config.cameraHandles.aim===200)
   assert.equal(await slider.locator('+ output').textContent(),'200%')
   await page.locator('[data-action="camera:resetSensitivity"][data-key="aim"]').click()
   await page.waitForFunction(()=>snapshot.config.cameraHandles.aim===100)
   assert.equal(await slider.inputValue(),'100')
   const pad=(await aim.boundingBox())!
   await page.mouse.move(pad.x+pad.width*.9,pad.y+pad.height/2)
   await page.mouse.down()
   await page.waitForFunction(yaw=>poll().then(()=>snapshot.viewpoint![4]>yaw+3),origin[4])
   await page.mouse.up()
   // Let go, the camera eases to a stop.
   await page.waitForTimeout(700)
   const turned=await viewpoint()
   near([...turned.slice(0,4),turned[5]],[...origin.slice(0,4),origin[5]],'aiming sideways only changes the yaw')
   await page.waitForTimeout(150)
   near(await viewpoint(),turned,'the camera rests once the handle is released')
   await page.locator('[data-handle="lift"]').focus()
   await page.keyboard.down('ArrowUp')
   await page.waitForFunction(y=>poll().then(()=>snapshot.viewpoint![1]>y+.1),origin[1])
   await page.keyboard.up('ArrowUp')
   assert.equal(await page.locator('.viewpoint-handles .down').count(),0)
   await page.locator('#cameraControls').evaluate(el=>el.scrollTop=0)
   const image=page.locator('#cameraImage')
   assert.equal((await page.locator('#cameraLinks').boundingBox())?.width,206)
   const frame=(await image.boundingBox())!
   assert.ok(Math.abs(frame.height-frame.width*9/16)<1)
   const flightHint=page.locator('#flightHint')
   assert.ok(await flightHint.isHidden())
   await image.click()
   await page.waitForFunction(()=>snapshot.camera?.Flying.value===true)
   await page.waitForFunction(()=>$('#flightHint').textContent?.includes('Esc'))
   assert.ok(!(await flightHint.innerText()).includes('WASD'))
   await page.keyboard.down('w')
   await page.keyboard.down('a')
   await page.waitForFunction(()=>snapshot.held.includes('/input/Vertical')&&snapshot.held.includes('/input/Horizontal'))
   await page.keyboard.up('a')
   await page.waitForFunction(()=>!snapshot.held.includes('/input/Horizontal'))
   const look=await page.evaluate(async()=>{
     const post=bridge.postMessage, sent:number[][]=[]
     try{
       bridge.postMessage=body=>{
         const req=JSON.parse(body)
         if(req.op==='cameraFlight'&&req.action==='move')sent.push(req.axes)
         post(body)
       }
       $('#cameraImage').dispatchEvent(new MouseEvent('mousemove',{movementX:8,movementY:-4,bubbles:true}))
       const start=performance.now()
       while(performance.now()-start<1000&&!sent.some((v,i)=>i>0&&!v[2]&&!v[3]))await new Promise(resolve=>requestAnimationFrame(resolve))
       return sent
     }finally{bridge.postMessage=post}
   })
   assert.ok(look.some(v=>v[0]===1&&v[2]>0&&v[3]>0))
   assert.deepEqual(look.at(-1),[1,0,0,0])
   await page.keyboard.press('Escape')
   await page.keyboard.up('w')
   await page.waitForFunction(()=>!snapshot.held.length&&snapshot.camera?.Flying.value===false)
   assert.equal(await image.getAttribute('aria-pressed'),'false')
   assert.ok(await flightHint.isHidden())
   await page.keyboard.down('d')
   await page.evaluate(()=>poll())
   assert.ok(await page.evaluate(()=>!snapshot.held.length&&snapshot.camera?.Flying.value===false))
   await page.keyboard.up('d')
   await image.click()
   await page.waitForFunction(()=>snapshot.camera?.Flying.value===true)
   await page.evaluate(()=>window.dispatchEvent(new Event('blur')))
   await page.waitForFunction(()=>snapshot.camera?.Flying.value===false)
   const delay=page.locator('#photoDelay')
   const initial=await page.evaluate(()=>state.tx)
   await delay.fill('10')
   assert.equal(await delay.evaluate(el=>getComputedStyle(el).getPropertyValue('--fill').trim()),'100%')
   assert.equal(await page.locator('.photo-controls output').textContent(),'10秒')
   await page.locator('[data-action="camera:resetDelay"]').click()
   assert.equal(await delay.inputValue(),'0')
   assert.ok(await page.locator('[data-action="camera:resetDelay"]').isDisabled())
   await delay.fill('10')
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
   assert.equal(await stream.getAttribute('aria-checked'),'true')
   await stream.click()
   await page.waitForFunction(()=>!snapshot.config.streamOutput&&snapshot.camera!.Streaming.value===false)
   await click('go:camera')
   await page.locator('#previewEmpty').waitFor()
   await click('go:settings')
   await stream.click()
   await page.waitForFunction(()=>snapshot.config.streamOutput&&snapshot.camera!.Streaming.value===true)
   await click('go:camera')
   await waitForVideo()
   if(process.env.VRCQ_CAMERA_SCREENSHOT)await page.screenshot({path:process.env.VRCQ_CAMERA_SCREENSHOT})
   await page.locator('[data-lens="Mode"][value="1"]').click()
   await page.waitForFunction(()=>snapshot.camera!.Mode.value===1)
   assert.equal(await selectedMode.textContent(),'写真')
   await cameraButton.click()
   await page.waitForFunction(()=>!snapshot.cameraOpen)
   assert.ok(await cameraButton.isDisabled())
   await openInGame(1)
   await page.waitForFunction(()=>snapshot.cameraOpen&&snapshot.camera!.Mode.value===1)
   assert.equal(await selectedMode.textContent(),'写真')
   assert.equal(await spout.getAttribute('aria-pressed'),'true')
   await page.locator('[data-lens="Lock"]').click()
   await page.waitForFunction(()=>state.camera!.Lock.value===true)
   await page.locator('[data-lens="Zoom"]').press('Home')
   await page.waitForFunction(()=>state.camera!.Zoom.value===20)
   assert.equal(await settingCount(),33)
   const green=page.locator('[data-lens="GreenScreen"]')
   const environment=page.locator('[data-lens="Environment"]')
   const backgrounds=()=>page.evaluate(async()=>{
     const {log}=await rpc('state',{monitor:true})
     return log!.filter(([dir,path])=>dir==='TX'&&['/usercamera/GreenScreen','/usercamera/Environment'].includes(path))
       .map(([,path,[value]])=>[path,value]).reverse()
   })
   await green.click()
   await page.waitForFunction(()=>snapshot.camera!.GreenScreen.value&&!snapshot.camera!.Environment.value)
   await page.waitForFunction(()=>decodeURIComponent($('#cameraImage').getAttribute('src')!).includes('hsl(120,100%,50%)'))
   assert.equal(await environment.getAttribute('aria-pressed'),'false')
   // A second click must restore the world on the preview and in VRChat.
   await green.click()
   await page.waitForFunction(()=>!snapshot.camera!.GreenScreen.value&&snapshot.camera!.Environment.value)
   await page.waitForFunction(()=>decodeURIComponent($('#cameraImage').getAttribute('src')!).includes('#dae4e6'))
   assert.equal(await green.getAttribute('aria-pressed'),'false')
   assert.equal(await environment.getAttribute('aria-pressed'),'true')
   // Environment can still be hidden independently.
   await environment.click()
   await page.waitForFunction(()=>!snapshot.camera!.GreenScreen.value&&!snapshot.camera!.Environment.value)
   await green.click()
   await page.waitForFunction(()=>snapshot.camera!.GreenScreen.value&&!snapshot.camera!.Environment.value)
   await environment.click()
   await page.waitForFunction(()=>snapshot.camera!.Environment.value&&!snapshot.camera!.GreenScreen.value)
   await page.waitForFunction(()=>decodeURIComponent($('#cameraImage').getAttribute('src')!).includes('#dae4e6'))
   assert.deepEqual(await backgrounds(),[
     ['/usercamera/Environment',false],['/usercamera/GreenScreen',true],
     ['/usercamera/GreenScreen',false],['/usercamera/Environment',true],
     ['/usercamera/Environment',false],
     ['/usercamera/Environment',false],['/usercamera/GreenScreen',true],
     ['/usercamera/GreenScreen',false],['/usercamera/Environment',true]
   ])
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
       const theme=document.querySelector<HTMLSelectElement>('#themeSelect')!
       const status=()=>[theme.value,document.documentElement.dataset.theme]
       const states=[]
       for(const mode of ['dark','light','dark']){
         theme.value=mode
         theme.dispatchEvent(new Event('change',{bubbles:true}))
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
   assert.deepEqual(rollback,[['dark','dark'],['light','light'],['dark','dark'],['dark','dark'],['system','light']])
   await page.waitForFunction(()=>document.querySelector('#toast')!.textContent==='save failed')
   console.log('PASS optimistic switches, rapid clicks, delayed OSC, queued poll and rollback')
   await page.locator('#themeSelect').selectOption('dark')
   await page.waitForFunction(()=>state.config.appearance.theme==='dark')
   await click('go:general')
   await page.locator('#languageSelect').selectOption('en')
   await page.waitForFunction(()=>state.config.locale==='en')
   await click('go:parameters')
   await page.locator('#filter').fill('Sample/')
   await page.evaluate(()=>window.beforeStyleEdit=true)
   fs.appendFileSync(join(ui,'style.css'),'\n:root{--test-reload:yes}')
   await page.waitForFunction(()=>getComputedStyle(document.documentElement).getPropertyValue('--test-reload')==='yes')
   assert.equal(await page.evaluate(()=>window.beforeStyleEdit),true)
   fs.appendFileSync(join(ui,'dist','app.js'),'\nwindow.newScript=true\n')
   await page.waitForFunction(()=>window.newScript && document.querySelector<HTMLInputElement>('#filter')?.value==='Sample/')
   const html=join(ui,'index.html')
   fs.writeFileSync(html,fs.readFileSync(html,'utf8').replace('<main>','<main id="updated">'))
   await page.locator('#updated #params .entry').first().waitFor()
   assert.equal(await page.locator('#params .entry').count(),3)
   assert.equal(await page.locator('html').getAttribute('lang'),'en')
   assert.equal(await page.locator('html').getAttribute('data-theme'),'dark')
   assert.equal(await page.locator('[data-action="go:settings"]').textContent(),'Settings')
   assert.deepEqual(await page.evaluate(()=>state.disabledProfiles),['Sample'])
   await page.locator('[data-action="go:settings"]').click()
   await page.locator('[data-action="go:advanced"]').click()
   const mcp=page.locator('[data-action="mcp"]')
   assert.equal(await mcp.getAttribute('aria-checked'),'false')
   assert.equal(await mcp.getAttribute('aria-label'),'MCP')
   assert.ok(await page.locator('#mcpPort').isHidden())
   assert.equal(await page.locator('#mcpUrl').textContent(),'http://127.0.0.1:9231/mcp')
   assert.equal(await page.locator('[data-action="mcpEdit"]').textContent(),'Edit')
   await click('mcpEdit')
   await page.locator('#mcpPort').fill('0')
   await page.locator('#mcpPort').press('Enter')
   assert.ok(await page.locator('#mcpPort').isVisible())
   await page.locator('#mcpPort').press('Escape')
   assert.ok(await page.locator('#mcpUrl').isVisible())
   await click('mcpEdit')
   assert.equal(await page.locator('#mcpPort').inputValue(),'9231')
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
   assert.equal(await page.locator('#mcpUrl').textContent(),'http://127.0.0.1:'+port+'/mcp')
   assert.ok(await page.locator('#mcpPort').isHidden())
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
   const {id}=await call('timeline_create',{...sample('portrait'),recording:'dolly'})
   assert.equal((await call('timeline_preview',{id})).dolly.length,4)
   assert.equal((await call('vrc_state')).tx,before.tx)
   await page.waitForFunction(id=>state.timeline.id===id,id)
   await page.locator('#shotStart').fill(await page.evaluate(()=>{
     const date=new Date(Date.now()+2300)
     // datetime-local normalizes an exact minute to HH:mm before Playwright verifies the value.
     return new Date(date.getTime()-date.getTimezoneOffset()*60000).toISOString().slice(0,19).replace(/:00$/,'')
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
   const mark=page.locator('#connection .client-pick'),linkMenu=page.locator('#linkMenu')
   const choose=async(action:string)=>{await mark.click();await linkMenu.locator(`[data-action="${action}"]`).click()}
   await choose('launchEdit')
   assert.equal(await page.locator('#profileNumber').inputValue(),'1')
   await page.locator('#profileName').fill('Side <2>')
   await page.locator('#profileNumber').fill('0')
   await page.locator('#saveProfile').click()
   assert.ok(await page.locator('#issue').isVisible())
   await page.locator('#profileNumber').fill('2')
   await page.locator('#saveProfile').click()
   await page.waitForFunction(()=>snapshot.config.launchProfiles.length===2)
   // One client at a time: starting or choosing another switches to it.
   const active=(id:number)=>page.waitForFunction(id=>snapshot.config.osc&&snapshot.config.activeProfile===id&&snapshot.connectedProfiles.join()===String(id),id)
   // A new profile is in use at once, with its own copy of the settings.
   await page.waitForFunction(()=>snapshot.config.activeProfile===2)
   const palette=(name:string)=>page.waitForFunction(name=>snapshot.config.appearance.palette===name,name)
   await page.evaluate(()=>rpc('appearance',{key:'palette',value:'mono'}))
   await palette('mono')
   await click('go:vrchat')
   await page.locator('#vrchatLink [data-action="client:2"]').click()
   await active(2)
   assert.equal((await mark.textContent())?.trim(),'Side <2>')
   assert.equal(await page.locator('#connection .chain').count(),1)
   assert.ok((await page.locator('#vrchatLink h2').textContent())!.includes('Side <2>'))
   await mark.click()
   if(process.env.VRCQ_LINKS_SCREENSHOT)await page.screenshot({path:process.env.VRCQ_LINKS_SCREENSHOT})
   assert.equal(await linkMenu.locator('[aria-checked=true]').count(),1)
   await page.keyboard.press('Escape')
   assert.ok(await linkMenu.isHidden())
   await choose('useProfile:0')
   await active(0)
   await palette('vrcq')
   await choose('useProfile:2')
   await active(2)
   await palette('mono')
   await link.click()
   await page.waitForFunction(()=>!snapshot.config.osc&&snapshot.config.activeProfile===2)
   await click('go:deck')
   assert.equal(await page.locator('#welcome .client-icon').count(),1)
   assert.equal(await page.locator('#welcome .client-pick').count(),1)
   assert.equal(await page.locator('main .osc-guide, main h1').count(),0)
   await page.locator('#welcome .chain').click()
   await active(2)
   assert.equal(await page.locator('#welcome').count(),0)
   await choose('launchEdit:2')
   await click('launchRemove')
   await page.waitForFunction(()=>snapshot.config.launchProfiles.length===1&&!snapshot.config.osc)
   console.log('PASS separate launch profiles, optional names, one at a time and disconnect')
   assert.deepEqual(errors,[])
   console.log('PASS preview reload, tab, filter, runtime state, MCP settings and authentication')
 },{cwd:root,env:{...process.env,TMPDIR:root,TMP:root,TEMP:root}})
 }finally{
   fs.rmSync(root,{recursive:true,force:true})
 }
}
main().catch(error=>{console.error(error);process.exitCode=1})
