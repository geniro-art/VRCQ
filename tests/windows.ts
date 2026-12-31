// Every page in a small window of its own: it fits, needs no scrolling where it can, and only grows once used.
import {withPreview} from '../tools/preview.ts'
import {checkWindowEdges} from './window-edges.ts'
import type {Page} from 'playwright'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const [bin,dir=process.env.VRCQ_SCREENSHOTS==='1'?'build/work/screenshots/windows':'']=process.argv.slice(2)
const pages=['avatar','camera','vr','pose','wardrobe','expressions','shapeKeys','objects','deck','parameters','user','friends','worlds','general','appearance','advanced']
if(dir)fs.mkdirSync(dir,{recursive:true})

await withPreview(bin!,async(browser,url)=>{
 const sizes:string[]=[]
 for(const name of pages){
   const p=await browser.newPage({locale:'ja-JP',viewport:{width:400,height:360}})
   p.setDefaultTimeout(8000)
   const errors:string[]=[],actions:string[]=[]
   p.on('pageerror',error=>errors.push(error.message))
   await p.exposeFunction('windowAction',(action:string)=>{actions.push(action)})
   // The desktop answers for the window. The rest goes to the simulator.
   await p.addInitScript(page=>{
     window.vrcqPage=page
     let bridge:Bridge
     Object.defineProperty(window,'vrcqPreview',{get:()=>bridge&&{postMessage(body:string){
       const request=JSON.parse(body)
       if(request.op!=='window')return bridge.postMessage(body)
       ;(window as unknown as {windowAction(action:string):void}).windowAction(request.action)
       setTimeout(()=>window.receive(request.id,{data:null}))
     }},set:value=>{bridge=value}})
     let receive:Window['receive']
     Object.defineProperty(window,'receive',{get:()=>(id:number,reply:{data?:UiState})=>{
       if(reply.data&&typeof reply.data==='object'&&'config' in reply.data)Object.assign(reply.data,{window:{pinned:false,maximized:false,backdrop:false}})
       receive(id,reply)
     },set:value=>{receive=value}})
   },name)
   await p.goto(url)
   await p.locator('#titlebar').waitFor()
   const fits=()=>actions.filter(action=>action.startsWith('fit:'))
   // Follow the content like the desktop does, until it settles.
   for(let still=0,seen=0;still<6;still++){
     await p.waitForTimeout(100)
     if(fits().length===seen)continue
     seen=fits().length
     still=0
     const [,width,height]=fits().at(-1)!.split(':').map(Number)
     await p.setViewportSize({width:width!,height:height!})
     assert.ok(seen<12,name+' keeps changing its size: '+fits())
   }
   sizes.push(name+' '+fits().at(-1)!.slice(4))
   if(dir)await p.screenshot({path:`${dir}/${name}.png`})
   assert.ok(await p.locator('header').isHidden(),name+' has no list')
   assert.equal(await p.evaluate(()=>tab),name)
   assert.ok(await p.locator('#pageTitle').textContent(),name)
   assert.ok(actions.some(action=>action.startsWith('title:')),name)
   assert.ok(await p.locator('[data-action="window:maximize"]').isHidden())
   await checkWindowEdges(p,actions)
   assert.ok(await p.evaluate(()=>$('main').scrollWidth<=$('main').clientWidth+1&&document.body.scrollWidth<=innerWidth),name+' fits its width')
   const over=await p.evaluate(()=>$('main').scrollHeight-$('main').clientHeight)
   if(p.viewportSize()!.height<720)assert.ok(over<=1,name+' fits its height, over by '+over)
   // Links lead to the main window.
   if(name==='friends'){
     await p.locator('#content [data-action="go:vrchat"]').click()
     await p.waitForTimeout(50)
     assert.ok(actions.includes('go:vrchat')&&await p.locator('#linkPanel').isHidden())
   }
   const other=name==='camera'?'pose':'camera'
   await p.evaluate(page=>go(page),other)
   await p.waitForTimeout(50)
   assert.ok(actions.includes('go:'+other),name)
   assert.equal(await p.evaluate(()=>tab),name)
   // Once used it only grows, until a double-click asks for the fitting size again.
   await p.keyboard.press('Shift')
   const before=fits().at(-1)!
   const count=fits().length
   if(name==='expressions'){
     await p.locator('#expressions [data-action]').nth(1).click()
     await p.waitForTimeout(300)
     assert.ok(+fits().at(-1)!.split(':')[2]!>+before.split(':')[2]!,'Opening a folder makes room for it')
   }
   const grown=fits().length
   await p.evaluate(()=>{$('main').style.paddingBottom='0'})
   await p.evaluate(()=>poll())
   await p.waitForTimeout(100)
   assert.equal(fits().length,grown,name+' does not shrink')
   await p.locator('#pageTitle').dblclick()
   await p.waitForTimeout(100)
   assert.ok(actions.includes('refit')&&fits().length>count,name)
   assert.deepEqual(errors,[],name)
   await p.close()
 }
 // A pose goes on in the window that its page moves to, and back.
 const values=(p:Page)=>p.locator('#poseEditor input[type=number]').evaluateAll(all=>all.map(el=>(el as HTMLInputElement).value).join())
 const main=await browser.newPage({locale:'ja-JP',viewport:{width:1100,height:700}})
 await main.goto(url+'#pose')
 await main.locator('#poseEditor .pose-surface').waitFor()
 const standing=await values(main)
 const bend=main.locator('#poseEditor input[type=number]').nth(7)
 await bend.fill('31')
 await bend.press('Enter')
 await main.waitForTimeout(600)
 const posed=await values(main)
 assert.notEqual(posed,standing)
 await main.locator('[data-action="popOut:pose"]').click()
 await main.waitForFunction(()=>tab!=='pose')
 const own=await browser.newPage({locale:'ja-JP',viewport:{width:760,height:640}})
 await own.addInitScript(()=>{window.vrcqPage='pose'})
 await own.goto(url)
 await own.locator('#poseEditor .pose-surface').waitFor()
 // The pose moves along.
 await own.waitForFunction(posed=>[...document.querySelectorAll<HTMLInputElement>('#poseEditor input[type=number]')].map(el=>el.value).join()===posed,posed)
 console.log('PASS page windows',sizes.join(', '))
})
