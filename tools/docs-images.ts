// Screenshots for docs/, taken from the UI simulator in both languages and themes.
// node tools/docs-images.ts <path to cargo-built preview>
import {type Browser,type Page,type Route} from 'playwright'
import {dirname} from 'node:path'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import {withPreview} from './preview.ts'

const picture=(a:string,b:string)=>'data:image/svg+xml,'+encodeURIComponent(
 `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 3"><linearGradient id="g" x2="1" y2="1"><stop stop-color="${a}"/><stop offset="1" stop-color="${b}"/></linearGradient><path fill="url(#g)" d="M0 0h4v3H0z"/></svg>`)
const colors=[['#5b8def','#9ad0f5'],['#e58fb1','#f7d6bf'],['#4aa587','#c5e8b7'],['#8b6fd6','#e0b8f0'],['#d98a4b','#f5dc9a'],['#4d6a8f','#a9c1d9']]
const id=(kind:string,n:number)=>`${kind}_00000000-0000-4000-8000-00000000000${n}`

/** Invented people, avatars and worlds. Nothing here comes from VRChat. */
function account(ja:boolean):CloudState{
 const text=(a:string,b:string)=>ja?a:b
 const avatar=(n:number,name:string,over={}):CloudAvatar=>({id:id('avtr',n),name,author:'You',public:false,image:`${n}`,platforms:['standalonewindows','android'],rating:'Good',...over})
 const world=(n:number,name:string,occupants:number):CloudWorld=>({id:id('wrld',n),name,author:'Sample',image:`${n}`,occupants})
 const here=(n:number,access='')=>`${id('wrld',n)}:1${access}~region(jp)`
 const worlds=[world(1,text('湖畔のロッジ','Lakeside Lodge'),12),world(2,text('星見の丘','Stargazer Hill'),8),world(3,text('雨のカフェ','Rainy Café'),23),world(4,text('撮影スタジオ','Photo Studio'),2)]
 return {count:2,revision:1,error:null,acting:false,loading:false,outcome:null,
   worlds:Object.fromEntries(worlds.map(w=>[w.id,w.name!])),lists:{
   mine:[avatar(1,text('冬コート','Winter Coat')),avatar(2,text('普段着','Everyday')),avatar(3,text('浴衣','Yukata')),avatar(4,text('撮影用','For photos'),{platforms:['standalonewindows'],rating:'Medium'}),avatar(5,text('軽量版','Light')),avatar(6,text('テスト','Test'),{platforms:['standalonewindows']})],
   favorites:[],me:{id:id('usr',0),name:'You',status:'active',message:text('撮影中','Taking photos'),location:''},
   friends:[
     {id:id('usr',1),name:'Aoi',status:'join me',message:text('お気軽にどうぞ','Come say hi'),image:'1',location:here(1,'~hidden(x)'),place:worlds[0]!.id},
     {id:id('usr',2),name:'Ren',status:'active',message:null,image:'2',location:here(3),place:worlds[2]!.id},
     {id:id('usr',3),name:'Mio',status:'ask me',message:null,image:'4',location:'',place:'private'},
     {id:id('usr',4),name:'Sora',status:'busy',message:null,image:'5',location:'',place:'offline'}],
   notifications:[
     {id:'not_1',type:'invite',user:id('usr',1),name:'Aoi',message:null,at:null,location:here(1),world:worlds[0]!.name},
     {id:'not_2',type:'friendRequest',user:id('usr',5),name:'Haru',message:null,at:null,location:null,world:null}],
   recent:worlds,saved:[]}}
}

async function selectHand(page:Page){
 await page.locator('#poseFields input').first().waitFor()
 await page.click('#poseJoint')
 await page.click('[data-pick=rightHand]')
 await page.locator('[data-digit]').first().waitFor()
}

const shots:[name:string,tab:string,size?:[number,number],prepare?:(page:Page)=>Promise<unknown>][]=[
 ['deck','deck'],['avatar','avatar'],['vr','vr'],
 ['pose','pose',[1300,860],selectHand],
 ['motion','pose',[1300,860],async page=>{
   await selectHand(page)
   await page.click('#poseAdd')
   await page.click('[data-action="pose:new"]')
   // The two keyframes in motion.md, one at each end of the timeline.
   for(const [key,shape,curl] of [['Home','open',0],['End','fist',100]] as const){
     await page.locator('#poseTime').press(key)
     await page.click(`[data-action="pose:hand:right-${shape}"]`)
     await page.waitForFunction(n=>document.querySelector<HTMLInputElement>('input[type=number][data-part="rightFingers"]')?.valueAsNumber===n,curl)
     await page.click('[data-action="pose:key"]')
   }
   await page.fill('#poseName','Grip')
   await page.locator('#poseName').blur()
   await page.mouse.move(0,0)
 }],
 ['expressions','expressions',,async page=>{
   if(await page.locator('.menu-tools').count()<2)await page.locator('.menu-tools button').first().click()
   await page.locator('.menu-tools').nth(1).waitFor()
 }],
 ['camera','camera',[1008,700]],['parameters','parameters'],
 ['wardrobe','wardrobe'],['friends','friends'],['worlds','worlds'],
 ['world-open','worlds',,page=>page.locator('#worlds .tile').first().click()],
 ['vrchat','user',,page=>page.locator('[data-action="go:vrchat"]').first().click()],['general','general',[1008,780]],['appearance','appearance',[1008,780]],['advanced','advanced',[1008,780]],
 ['keys','general',,page=>page.locator('[data-action="shortcuts"]').click()]
]

async function capture(browser:Browser,url:string,ja:boolean,theme:'light'|'dark'){
 const context=await browser.newContext({locale:ja?'ja-JP':'en-US',colorScheme:theme,reducedMotion:'reduce'})
 const cloud=account(ja)
 // The page polls, so a request can still be open when its page closes.
 await context.route('**/ipc',route=>answer(route).catch(()=>{}))
 async function answer(route:Route){
   const request=route.request().postDataJSON()
   if(request.op==='cloudImages')return route.fulfill({json:{data:Object.fromEntries(request.keys.map((key:string)=>
     [key,picture(...colors[(Number(key)-1)%colors.length]! as [string,string])]))}})
   const response=await route.fetch()
   const reply=await response.json()
   if(request.op==='state'){
     const data=reply.data as UiState
     data.config.locale=ja?'ja':'en'
     data.config.appearance={theme,palette:'vrcq',accent:'#ff9826',style:'default',effects:'liquid-glass'}
     data.hotReload={status:'linked',linked:true,transient:false}
     data.window={pinned:false,maximized:false,backdrop:false}
     data.installed=true
     data.gimmicksPausedByCamera=false
     data.cloud=request.cloud?{...cloud,page:request.cloud}:{count:cloud.count,revision:cloud.revision}
   }
   return route.fulfill({json:reply})
 }
 const errors:string[]=[]
 await Promise.all(shots.map(async ([name,tab,[width,height]=[1008,612],prepare])=>{
   const page=await context.newPage()
   page.setDefaultTimeout(8000)
   page.on('pageerror',error=>errors.push(name+': '+error.message))
   await page.setViewportSize({width,height})
   await page.goto(url)
   await page.waitForFunction(()=>typeof state!=='undefined'&&state?.window)
   await page.evaluate(tab=>go(tab),tab)
   await page.locator('#content > :not([hidden])').first().waitFor()
   await prepare?.(page)
   await page.waitForTimeout(900)
   const png=(await page.screenshot({animations:'disabled'})).toString('base64')
   const webp=await page.evaluate(async data=>{
     const image=await createImageBitmap(new Blob([Uint8Array.from(atob(data),c=>c.charCodeAt(0))]))
     const canvas=document.createElement('canvas')
     canvas.width=image.width;canvas.height=image.height
     canvas.getContext('2d')!.drawImage(image,0,0)
     return canvas.toDataURL('image/webp',.86)
   },png)
   assert.ok(webp.startsWith('data:image/webp'),name+' was not encoded')
   const folder=ja?'images/ui-ja':'images/ui'
   const paths=[`docs/${theme==='dark'?'themes/dark/':''}${folder}/${name}.webp`]
   // GitHub resolves images from the translated page, and dooc from docs/.
   if(ja&&theme==='light')paths.push(`docs/locales/jpn/${folder}/${name}.webp`)
   for(const path of paths){
     fs.mkdirSync(dirname(path),{recursive:true})
     fs.writeFileSync(path,Buffer.from(webp.split(',')[1]!,'base64'))
   }
   await page.close()
 }))
 assert.deepEqual(errors,[])
 await context.close()
}

await withPreview(process.argv[2]!,async(browser,url)=>{
 // One at a time: every page shares the preview's Expression Menu.
 for(const theme of ['light','dark'] as const)for(const ja of [true,false])await capture(browser,url,ja,theme)
})
