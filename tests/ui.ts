// node tests/ui.ts <path to cargo-built preview> [screenshot directory]
import {chromium} from 'playwright'
import {spawn,execFileSync} from 'node:child_process'
import {createInterface} from 'node:readline'
import udp from 'node:dgram'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import {collapseWhenNarrow} from './sidebar.ts'
const screenshots='build/work/screenshots/app'
const [bin,dir=process.env.VRCQ_SCREENSHOTS==='1'?screenshots:'']=process.argv.slice(2)
const html=execFileSync(bin,['html'],{encoding:'utf8'})
assert.match(html,/id="caption" title="VRCQ \d+\.\d+\.\d+"/)
assert.doesNotMatch(html,/X-VRCQ-Ready|connect-src 'self'|\/\*(?:STYLES|VERSION|CODE|OSC_GUIDE|VRCHAT_ICON)\*\//)
if(dir)fs.mkdirSync(dir,{recursive:true})
async function main(){
 const browser=await chromium.launch({executablePath:process.env.CHROME})
 const p=await browser.newPage({locale:'ja-JP',viewport:{width:1008,height:612}})
 const server=spawn(bin,[],{stdio:['pipe','pipe','inherit']})
 const socket=udp.createSocket('udp4')
 type DesktopReply={data:UiState;error?:string}
 let keepAlive:NodeJS.Timeout|undefined
 const errors:string[]=[],packets:Buffer[]=[],q:((reply:DesktopReply)=>void)[]=[]
 try{
 await new Promise<void>(r=>socket.bind(0,'127.0.0.1',r))
 // A set gaze repeats until it is reset. Keep only its changes.
 const gazes=new Map<string,Buffer>()
 let repeats=0
 socket.on('message',m=>{
   const path=m.toString('latin1',0,m.indexOf(0))
   if(path.startsWith('/tracking/eye/')||path==='/tracking/face/v1'){
     if(gazes.get(path)?.equals(m)){repeats++;return}
     gazes.set(path,m)
   }
   packets.push(m)
 })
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
 const launches:number[]=[]
 let account:CloudState|undefined
 const cloudCalls:Record<string,unknown>[]=[]
 await p.exposeFunction('exchange',async (v:{op:string;action:string;version?:string;remember?:boolean;qr?:boolean;cloud?:string;keys?:string[];profile?:number})=>{
   if(v.op==='launchVrchat'){
     launches.push(v.profile!)
     return {data:null}
   }
   if(account&&['cloudAction','wearAvatar','cloudRefresh'].includes(v.op)){
     cloudCalls.push(v)
     return {data:null}
   }
   if(account&&v.op==='cloudImages')return {data:Object.fromEntries((v.keys??[]).map(key=>[key,'data:image/svg+xml,<svg xmlns=%22http://www.w3.org/2000/svg%22 viewBox=%220 0 4 3%22><path fill=%22%2367a%22 d=%22M0 0h4v3H0z%22/></svg>']))}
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
   if(v.op==='state'&&account)reply.data.cloud=v.cloud?{...account,page:v.cloud}:{count:account.count,revision:account.revision}
   return reply
 })
 await p.addInitScript(()=>{window.ipc={postMessage:msg=>{const req=JSON.parse(msg);window.exchange(req).then(r=>window.receive(req.id,r))}}})
 await p.goto('about:blank')
 await p.setContent(html)
 const snap=(key:string)=>dir?p.screenshot({path:dir+'/'+key+'.png'}):undefined
 const {resize,collapse}=collapseWhenNarrow(p)
 const b=(a:string)=>p.locator('[data-action="'+a+'"]').first()
 const click=(a:string)=>b(a).click()
 const linkPanel=p.locator('#linkPanel')
 const openLink=async()=>{if(await linkPanel.isHidden())await b('go:vrchat').click()}
 const getState=async()=> (await call({op:'state'})).data
 const topPages=()=>p.locator('nav [data-action^="go:"]').allTextContents()
 const checkWidth=async (page:string)=>{
   // Every row is on screen, one below the other.
   assert.ok(await p.locator('nav [data-action^="go:"]').evaluateAll(rows=>rows.every((row,i)=>{
     const box=row.getBoundingClientRect()
     return box.right<=$('header').getBoundingClientRect().right&&box.bottom<=innerHeight&&(!i||box.top>=rows[i-1].getBoundingClientRect().bottom-1)
   })),page+' sidebar rows')
   assert.ok(await p.evaluate(()=>$('nav').scrollHeight<=$('nav').clientHeight+1&&$('nav').getBoundingClientRect().bottom<=$('#connection').getBoundingClientRect().top+1),page+' sidebar rows above the connection')
   assert.equal(await p.locator('header > #connection .chain').count(),1)
   assert.equal(await p.locator('[data-action="pause"],[data-action="refresh"]').count(),0)
   assert.ok(await p.evaluate(()=>$('main').scrollWidth<=$('main').clientWidth+1),page+' horizontal overflow')
   assert.ok(await p.evaluate(()=>document.body.scrollWidth<=innerWidth&&[...document.querySelectorAll('header button')].every(b=>b.scrollHeight<=b.clientHeight+1)),page+' header overflow')
 }
 // Pages that need VRChat show only the connection view, under the same navigation.
 const checkOffline=async()=>{
   const tabs=await topPages()
   assert.equal(tabs.length,18)
   await click('go:pose')
   await p.locator('[data-joint="rightHand"]').waitFor()
   assert.equal(await p.locator('#welcome').count(),0)
   await checkWidth('offline pose')
   for(const page of ['avatar','vr','expressions','shapeKeys','camera','parameters','deck']){
     await click('go:'+page)
     assert.equal(await b('go:'+page).getAttribute('aria-current'),'page')
     assert.deepEqual(await p.locator('#content > *').evaluateAll(nodes=>nodes.map(el=>el.id)),['welcome'],page)
     assert.ok(await p.locator('#welcome img').isVisible())
     assert.deepEqual(await topPages(),tabs)
     await checkWidth('offline '+page)
     await checkHeight('offline '+page)
     await snap('Offline-'+page)
   }
 }
 // Dragging, folding and the narrow overlay. The width is saved.
 const checkSidebar=async()=>{
   const size=p.viewportSize()!,bar=p.locator('header'),edge=p.locator('#sidebar-edge')
   const width=async()=>Math.round((await bar.boundingBox())!.width)
   assert.equal(await width(),168)
   const drag=async(to:number)=>{
     const box=(await edge.boundingBox())!
     await p.mouse.move(box.x+3,box.y+200)
     await p.mouse.down()
     await p.mouse.move(to,box.y+200,{steps:4})
     await p.mouse.up()
   }
   await drag(230)
   await p.waitForFunction(()=>snapshot.config.sidebar.width>220&&snapshot.config.sidebar.width<240)
   await edge.focus()
   const before=await width()
   await edge.press('ArrowLeft')
   await p.waitForFunction(n=>snapshot.config.sidebar.width===n,before-12)
   await drag(20)
   await p.waitForFunction(()=>snapshot.config.sidebar.collapsed)
   assert.equal(await width(),48)
   assert.ok(await edge.isHidden())
   await p.mouse.move(600,300)
   const label=b('go:camera').locator('.nav-label')
   assert.equal(await label.evaluate(el=>getComputedStyle(el).opacity),'0')
   await b('go:camera').hover()
   assert.equal(await label.evaluate(el=>getComputedStyle(el).opacity),'1')
   assert.ok(await label.evaluate(el=>{
     const name=el.getBoundingClientRect(),row=el.parentElement!.getBoundingClientRect()
     return name.left>=48&&Math.abs(name.top+name.height/2-row.top-row.height/2)<2&&document.querySelector('nav')!.scrollWidth<=48
   }))
   await snap('SidebarIcons')
   // The VRCQ icon itself expands the list again.
   const icon=(await p.locator('#caption').boundingBox())!
   assert.ok(await b('sidebar').locator('svg').isHidden())
   await p.mouse.click(icon.x+icon.width/2,icon.y+icon.height/2)
   await p.waitForFunction(()=>!snapshot.config.sidebar.collapsed)
   await edge.dblclick()
   await p.waitForFunction(()=>snapshot.config.sidebar.width===168)
   // Branches change only by their arrow, whatever page opens.
   await click('branch:settings')
   await p.waitForFunction(()=>snapshot.config.sidebar.folded.join()==='settings')
   assert.equal(await b('go:advanced').count(),0)
   await click('go:settings')
   assert.equal(await b('go:advanced').count(),0)
   assert.equal(await b('go:settings').getAttribute('aria-current'),'page')
   assert.ok(await b('go:wardrobe').isVisible())
   await click('branch:avatars')
   await p.waitForFunction(()=>snapshot.config.sidebar.folded.length===2)
   await click('go:avatars')
   assert.equal(await p.locator('.nav-pages').count(),0)
   assert.equal(await b('branch:avatars').getAttribute('aria-expanded'),'false')
   await snap('SidebarFolded')
   await click('branch:avatars')
   await click('branch:settings')
   await p.waitForFunction(()=>!snapshot.config.sidebar.folded.length)
   await click('go:camera')
   assert.equal(await p.locator('.nav-pages').count(),2)
   await click('go:deck')
   // The window's size never opens or closes the list.
   for(const collapsed of [false,true]){
     await collapse(collapsed)
     for(const width of [568,1008]){
       await resize({width,height:512})
       await p.waitForTimeout(100)
       assert.equal(await bar.evaluate(el=>el.hasAttribute('data-collapsed')),collapsed)
     }
   }
   await p.setViewportSize(size)
   await click('go:avatars')
   assert.deepEqual(await p.locator('nav [aria-current]').allTextContents(),['アバター','コミュニケーション'])
   await click('go:deck')
 }
 // The desktop answers these from VRChat. Here they are fixed lists.
 const cloudPages=async()=>{
   for(const page of ['user','friends','worlds','wardrobe']){
     await click('go:'+page)
     await p.locator('.empty [data-action="go:vrchat"]').waitFor()
   }
   const location='wrld_a:1~hidden(usr_f)~region(jp)'
   const avatar=(n:number,over={}):CloudAvatar=>({id:'avtr_00000000-0000-4000-8000-00000000000'+n,name:'Avatar '+n,author:'Me',public:false,image:'file_'+n+'/1',platforms:['standalonewindows','android'],rating:'Good',...over})
   cloud={status:'linked',linked:true}
   account={count:2,revision:1,error:null,acting:false,loading:false,outcome:null,worlds:{wrld_a:'<b>Home</b>'},lists:{
     mine:[avatar(1),avatar(2)],favorites:[avatar(2),avatar(3,{public:true}),avatar(4,{name:'Gone'})],
     me:{id:'usr_me',name:'Me',status:'active',message:'hello',location:'',bio:'<b>Hi</b>',pronouns:null,image:'file_7/1',avatarName:'Avatar 1',trust:'known',plus:true,languages:['jpn','ase'],joined:'2020-01-02',login:'2026-12-26T10:00:00Z',platform:'standalonewindows',friends:120,online:8,active:3,badges:['Early <b>'],pastNames:['Old'],links:['https://example.test/me'],history:['前のメッセージ']},
     friends:[{id:'usr_p',name:'Private',status:'ask me',message:'',image:null,location:'',place:'private'},
       {id:'usr_w',name:'Website',status:'active',message:null,image:null,location:'',place:'offline'},
       {id:'usr_f',name:'<img src=x>',status:'join me',message:'Welcome',image:'file_5/1',location,place:'wrld_a'}],
     notifications:[{id:'not_1',type:'friendRequest',user:'usr_n',name:'New',message:null,at:null,location:null,world:null},
       {id:'not_2',type:'invite',user:'usr_f',name:'Friend',message:'Come',at:null,location,world:'Home'}],
     recent:[{id:'wrld_a',name:'Home',author:'Someone',image:'file_6/1',occupants:12}],saved:[]}}
   await click('go:friends')
   await p.locator('#friends .person').first().waitFor()
   assert.equal(await p.locator('nav .count').textContent(),'2')
   assert.deepEqual(await p.locator('#friends b').allTextContents(),['<img src=x>','Private','Website'])
   assert.ok((await p.locator('#friends small').first().textContent())?.startsWith('<b>Home</b> · フレンド+'))
   assert.equal(await p.locator('#friends .person').last().locator('button').count(),1)
   await p.locator('#friends img').first().waitFor()
   await checkWidth('friends')
   await snap('Friends')
   await click('cloud:accept')
   assert.deepEqual([cloudCalls.at(-1)?.action,cloudCalls.at(-1)?.target],['accept','not_1'])
   await p.locator('#friends [data-action="cloud:join"]').click()
   assert.equal(cloudCalls.at(-1)?.location,location)
   account={...account,outcome:{number:1,action:'join',error:null}}
   await p.waitForFunction(()=>!$('#toast').hidden&&$('#toast').textContent!.includes('ゲーム内で承認'))
   await click('go:user')
   await p.locator('#profile img').waitFor()
   const bio=p.locator('#profile-bio'),message=p.locator('#profile-message')
   assert.equal(await bio.inputValue(),'<b>Hi</b>')
   assert.equal(await p.locator('#friends,#notifications').count(),0)
   assert.ok(await b('profileSave').isDisabled())
   await checkWidth('user')
   await snap('User')
   const details=await p.locator('#userInfo').innerText()
   for(const text of ['ゲーム外','Avatar 1','120 人 · ゲーム内 8','2020','PC','Early <b>','Old','https://example.test/me','usr_me'])assert.ok(details.includes(text),text)
   assert.deepEqual((await p.locator('.user-tags .badge').allTextContents()).slice(0,3),['Known User','VRC+','日本語'])
   const sentBefore=cloudCalls.length
   await click('messageUse')
   assert.equal(await message.inputValue(),'前のメッセージ')
   assert.equal(cloudCalls.length,sentBefore)
   // Edited fields survive new data, another page and a failed save.
   await message.fill('撮影中')
   await bio.fill('一行目\n二行目')
   account={...account,revision:2,lists:{...account.lists,me:{...account.lists!.me!,message:'changed',pronouns:'they'}}}
   await p.waitForFunction(()=>state.cloud?.revision===2)
   await click('go:friends')
   await click('go:user')
   assert.equal(await message.inputValue(),'撮影中')
   assert.equal(await bio.inputValue(),'一行目\n二行目')
   assert.equal(await p.locator('#profile-pronouns').inputValue(),'they')
   await click('pick:status:busy')
   assert.equal(await b('pick:status:busy').getAttribute('aria-pressed'),'true')
   await click('profileSave')
   const {action,status:sent,message:said,bio:about,pronouns}=cloudCalls.at(-1)!
   assert.deepEqual([action,sent,said,about,pronouns],['profile','busy','撮影中','一行目\n二行目',undefined])
   account={...account,outcome:{number:2,action:'profile',error:'limited'}}
   await p.waitForFunction(()=>$('#toast').textContent==='通信制限中')
   assert.equal(await message.inputValue(),'撮影中')
   assert.ok(await b('profileSave').isEnabled())
   account={...account,revision:3,outcome:{number:3,action:'profile',error:null},lists:{...account.lists,me:{...account.lists!.me!,status:'busy',message:'撮影中',bio:'一行目\n二行目'}}}
   await p.waitForFunction(()=>$('[data-action=profileSave]').matches(':disabled'))
   // A color and message can be kept and sent again with one press.
   await click('presetAdd')
   await p.waitForFunction(()=>snapshot.config.statusPresets.length===1)
   assert.ok(await b('presetAdd').isDisabled())
   await click('pick:status:join me')
   await message.fill('<b>おいで</b>')
   await click('presetAdd')
   await p.waitForFunction(()=>snapshot.config.statusPresets.length===2)
   assert.equal(await b('presetUse:0').getAttribute('aria-pressed'),'true')
   assert.equal(await b('presetUse:1').textContent(),'<b>おいで</b>')
   await snap('StatusPresets')
   await checkWidth('status presets')
   await click('presetUse:1')
   assert.deepEqual([cloudCalls.at(-1)?.status,cloudCalls.at(-1)?.message,cloudCalls.at(-1)?.bio],['join me','<b>おいで</b>',undefined])
   await click('presetRemove:1')
   await p.waitForFunction(()=>snapshot.config.statusPresets.length===1)
   await message.fill('x')
   await click('profileReset')
   // Text typed for one profile's account never reaches another account.
   await message.fill('for this account')
   const {config}=await getState()
   clients={config:{...config,activeProfile:4,launchProfiles:[...config.launchProfiles,{id:4,name:'',desktop:true}]}} as unknown as Partial<UiState>
   await p.waitForFunction(()=>snapshot.config.activeProfile===4&&!Object.keys(profileDraft).length)
   clients={}
   await p.waitForFunction(()=>snapshot.config.activeProfile===0)
   assert.equal(await message.inputValue(),'撮影中')
   await click('go:worlds')
   await p.locator('#worlds .tile').click()
   assert.equal(await p.locator('dialog :is(select,p:not(#issue))').count(),0)
   await click('pick:access:private+')
   await click('pick:region:eu')
   await snap('OpenWorld')
   await p.locator('dialog button.primary').click()
   await p.locator('dialog').waitFor({state:'hidden'})
   const {world,access,region}=cloudCalls.at(-1)!
   assert.deepEqual([world,access,region],['wrld_a','private+','eu'])
   await checkWidth('worlds')
   await snap('Worlds')
   await click('cloudList:worlds:saved')
   assert.equal(await p.locator('#worlds .tile').count(),0)
   assert.equal(await p.locator('.list-note').count(),1)
   await click('go:avatar')
   await click('go:wardrobe')
   assert.deepEqual(await p.locator('nav [aria-current]').allTextContents(),['アバター','着替え'])
   await p.locator('#wardrobe .tile').first().waitFor()
   await p.locator('#wardrobe img').first().waitFor()
   await snap('Wardrobe')
   await p.locator('#wardrobe .tile').last().click()
   assert.equal(cloudCalls.at(-1)?.avatar,avatar(2).id)
   await click('cloudList:wardrobe:favorites')
   assert.deepEqual(await p.locator('#wardrobe .tile').evaluateAll(all=>all.map(b=>(b as HTMLButtonElement).disabled)),[false,false,true])
   await p.locator('[data-filter=wardrobe]').fill('3')
   assert.equal(await p.locator('#wardrobe .tile').count(),1)
   await p.locator('[data-filter=wardrobe]').fill('')
   const size=p.viewportSize()!
   for(const width of [868,759,638,568]){
     await p.setViewportSize({width,height:512})
     for(const page of ['user','friends','worlds','avatar','wardrobe']){
       await click('go:'+page)
       await checkWidth(page+' '+width)
       if(width===568)await snap('Small-'+page)
     }
   }
   // However wide the window is, only the open page is shown.
   await click('go:avatar')
   await p.setViewportSize({width:1988,height:900})
   await checkWidth('wide')
   assert.ok(await p.evaluate(()=>$('main').getBoundingClientRect().right===innerWidth&&$('#pages').lastElementChild===$('main')))
   // Ticked pages stand beside it, in order, until they are closed.
   const beside=()=>p.locator('#pages>.side:not([data-leaving])').evaluateAll(all=>all.map(el=>(el as HTMLElement).dataset.page))
   const tick=(page:string)=>p.locator(`nav [data-beside="${page}"]`)
   const everyPage=['camera','vr','pose','wardrobe','expressions','shapeKeys','deck','parameters','user','friends','worlds','general','appearance','advanced']
   for(const page of everyPage)await tick(page).check()
   await p.waitForFunction(n=>snapshot.config.sidebar.beside.length===n,everyPage.length)
   assert.deepEqual(await beside(),everyPage)
   await p.locator('.side #wardrobe .tile').first().waitFor()
   await p.locator('.side #friends .person').first().waitFor()
   assert.deepEqual(await p.evaluate(()=>{const ids=[...document.querySelectorAll('[id]')].map(el=>el.id);return ids.filter((id,i)=>ids.indexOf(id)!==i)}),[])
   await p.waitForFunction(()=>!document.querySelector('#pages')!.getAnimations({subtree:true}).some(a=>(a as CSSAnimation).animationName==='side-open'))
   assert.deepEqual(await p.locator('#pages>main').evaluateAll(all=>all.filter(el=>el.clientWidth<390||el.scrollWidth>el.clientWidth+1).map(el=>[(el as HTMLElement).dataset.page,el.clientWidth,el.scrollWidth])),[],'Every column fits its page')
   // Searching survives new data. The name of an open column does not move it.
   await p.locator('[data-filter=wardrobe]').fill('Avatar 2')
   account={...account!,revision:4}
   await p.waitForFunction(()=>state.cloud?.revision===4)
   assert.equal(await p.evaluate(()=>(document.activeElement as HTMLElement).dataset.filter),'wardrobe')
   assert.equal(await p.locator('#wardrobe .tile').count(),1)
   await p.locator('[data-filter=wardrobe]').fill('')
   await click('go:advanced')
   assert.equal(await b('go:avatar').getAttribute('aria-current'),'page')
   await p.locator('.side[data-page=advanced]').evaluate(el=>new Promise<void>(done=>{const wait=()=>el.getBoundingClientRect().right<=innerWidth+1?done():requestAnimationFrame(wait);wait()}))
   for(const page of everyPage.slice(2))await tick(page).uncheck()
   assert.deepEqual(await beside(),['camera','vr'])
   await p.waitForFunction(()=>!document.querySelector('[data-leaving]'))
   assert.ok(await p.evaluate(()=>{const row=$('#pages');row.scrollLeft=99;return !row.scrollLeft&&row.lastElementChild!.getBoundingClientRect().right<=innerWidth+1}),'Columns share the window')
   assert.ok(await p.evaluate(()=>[...document.querySelectorAll<HTMLElement>('#pages>main')].every(el=>Math.abs(el.getBoundingClientRect().width-el.offsetWidth)<1)),'Columns are not scaled')
   assert.equal(await p.locator('.side-title button').count(),0)
   // The line between two columns moves space from one to the other and is saved.
   const line=p.locator('.column-edge').last()
   const spans=()=>p.locator('#pages>main:not([data-leaving])').evaluateAll(all=>all.map(el=>Math.round(el.getBoundingClientRect().width)))
   await p.waitForFunction(()=>!document.querySelector('[data-leaving]'))
   await line.scrollIntoViewIfNeeded()
   const spanned=await spans(),grip=(await line.boundingBox())!
   await p.mouse.move(grip.x+4,300)
   await p.mouse.down()
   await p.mouse.move(grip.x-56,300,{steps:4})
   await p.mouse.up()
   await p.waitForFunction(()=>snapshot.config.sidebar.widths.vr)
   const near=(a:number[],b:number[])=>assert.ok(a.length===b.length&&a.every((n,i)=>Math.abs(n-b[i]!)<=1),a+' near '+b)
   near(await spans(),[spanned[0]!,spanned[1]!-60,spanned[2]!+60])
   await line.press('ArrowRight')
   await p.waitForFunction(n=>Math.abs(snapshot.config.sidebar.widths.vr!-n)<=1,spanned[2]!+36)
   await line.dblclick()
   await p.waitForFunction(()=>!Object.keys(snapshot.config.sidebar.widths).length)
   assert.deepEqual(await spans(),spanned)
   await tick('camera').uncheck()
   assert.ok(!(await tick('camera').isChecked()))
   // The open page keeps its own place when it is ticked, and moves aside for another.
   await click('go:vr')
   await tick('vr').uncheck()
   assert.deepEqual(await beside(),[])
   assert.equal(await p.locator('main .avatar-chat').count(),1)
   await p.waitForFunction(()=>!snapshot.config.sidebar.beside.length&&!document.querySelector('#pages>.side'))
   await p.setViewportSize(size)
   await click('go:avatar')
   cloud={status:'unlinked'}
   await p.locator('.avatar-chat').waitFor()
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
 await p.setViewportSize({width:1248,height:541})
 await checkHeight('wide OSC setup')
 await p.setViewportSize({width:1008,height:612})
 assert.equal(await b('osc').count(),0)
 const link=b('connection')
 const connection=p.locator('#connection')
 assert.equal(await link.getAttribute('aria-label'),'VRChat に接続')
 assert.equal(await link.getAttribute('role'),'switch')
 assert.equal(await link.getAttribute('aria-checked'),'true')
 assert.equal(await connection.getAttribute('data-status'),'waiting')
 assert.equal(await p.locator('#connectionStatus').textContent(),'接続待ち')
 assert.equal(await p.locator('#connectionStatus').evaluate(el=>getComputedStyle(el).clipPath),'inset(50%)')
 assert.equal(await p.locator('header .status,#titlebar #connection').count(),0)
 assert.equal((await link.textContent())?.trim(),'')
 assert.equal((await p.locator('#caption').textContent())?.trim(),'')
 assert.equal(await connection.locator('img').getAttribute('src'),'data:image/png;base64,'+fs.readFileSync('ui/vrchat.png').toString('base64'))
 assert.deepEqual(await p.locator('#caption svg,#connection .destinations :is(svg,img)').evaluateAll(els=>els.map(el=>el.clientWidth)),[20,20,14,20])
 assert.ok(await p.evaluate(()=>{
   const rect=(selector:string)=>$(selector).getBoundingClientRect()
   const bar=rect('header'),chain=rect('#connection .chain svg'),vrc=rect('#connection img')
   return vrc.right<chain.left&&vrc.top===chain.top&&chain.right<bar.right&&bar.bottom-vrc.bottom<20
     &&bar.top===0&&rect('#caption').right<rect('[data-action="sidebar"]').left&&rect('[data-action="sidebar"]').right<bar.right&&rect('#titlebar').left===bar.right&&rect('[data-action="window:pin"]').left>innerWidth/2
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
   assert.ok(await p.locator('#alert').isHidden())
   await snap('Vrc-'+phase)
 }
 clients={}
 // The mark starts the game, connects a running one and never disconnects it.
 for(const place of ['#connection','#welcome']){
   const icon=p.locator(place+' .client-icon')
   clients={runningProfiles:[],startingProfiles:[]}
   await p.locator(place+' .client-icon.inactive').waitFor()
   assert.equal(await icon.getAttribute('title'),'起動 · VRChat #0')
   launches.length=0
   await icon.click()
   await p.waitForFunction(()=>!busy)
   assert.deepEqual(launches,[0],place)
   clients={runningProfiles:[0],startingProfiles:[]}
   await p.locator(place+' .client-icon:not(.inactive)').waitFor()
   await icon.click()
   assert.equal(await link.getAttribute('aria-checked'),'true')
   await link.click()
   await p.waitForFunction(()=>!snapshot.config.osc)
   await icon.click()
   await p.waitForFunction(()=>snapshot.config.osc)
   assert.deepEqual(launches,[0],place)
   assert.ok(await p.locator('#linkMenu').isHidden())
 }
 clients={}
 // Connecting again takes a new port.
 const {receive}=await getState()
 // The name beside either mark opens one menu, only for profiles.
 const menu=p.locator('#linkMenu')
 for(const place of ['#connection','#welcome']){
   await p.locator(place+' .client-pick').click()
   assert.ok(await menu.isVisible())
   assert.deepEqual(await menu.locator('button:not(.tool)').evaluateAll(all=>all.map(el=>(el as HTMLElement).dataset.action)),['useProfile:0','launchEdit'])
   assert.ok(await menu.evaluate(el=>{const r=el.getBoundingClientRect();return r.left>=0&&r.top>=0&&r.right<=innerWidth&&r.bottom<=innerHeight}))
   await snap('LinkMenu'+place.slice(1))
   await p.locator(place+' .client-pick').click()
   assert.ok(await menu.isHidden())
 }
 // The connection opens a panel right above itself. The page stays where it is.
 const shown=await p.locator('nav [aria-current]').allTextContents()
 assert.equal(await p.locator('#connect input').count(),0)
 await openLink()
 assert.deepEqual(await p.locator('nav [aria-current]').allTextContents(),shown)
 assert.ok(await linkPanel.evaluate(el=>{const r=el.getBoundingClientRect(),bar=$('#connection').getBoundingClientRect();return r.left<20&&r.top>=0&&r.right<=innerWidth&&r.bottom<=bar.top&&bar.top-r.bottom<10}))
 await click('go:vrchat')
 assert.ok(await linkPanel.isHidden())
 await openLink()
 await p.keyboard.press('Escape')
 assert.ok(await linkPanel.isHidden())
 await openLink()
 assert.ok(await p.evaluate(()=>{
   const row=$('#connect button').getBoundingClientRect(),below=$('#connection .client-icon').getBoundingClientRect()
   return row.bottom<=below.top&&below.top-row.bottom<8
 }))
 assert.deepEqual(await p.locator('#vrchatLink .link-row h3').allTextContents(),['ゲーム','クラウド'])
 await click('go:deck')
 await p.waitForFunction(()=>!document.querySelector('.client-icon i svg'))
 assert.equal(await p.locator('#stage > header > nav').count(),1)
 assert.deepEqual(await topPages(),['アバター','コミュニケーション','VR','ポーズ','着替え','Expression','ShapeKey','専用ギミック','パラメータ','カメラ','ユーザー','フレンド','ワールド','設定','一般','外観','詳細設定','接続'])
 assert.ok(await p.locator('.nav-label').evaluateAll(all=>all.every(el=>el.scrollWidth<=el.clientWidth)),'Page names fit the sidebar')
 await checkSidebar()
 assert.ok(!(await p.locator('header').textContent()??"").includes('VRCQ'))
 assert.equal(await p.locator('.nav-pages').count(),2)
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
 assert.equal((await getState()).receive,receive)
 assert.deepEqual((await getState()).presets,[{name:'Basic',active:false},{name:'Sample',active:false}])
 await click('go:settings')
 assert.match(await p.locator('.general h3').first().textContent()??'',/^VRCQ \d+\.\d+\.\d+/)
 assert.equal(await p.locator('.general h3').nth(1).textContent(),'表示言語')
 assert.equal(await b('unity').count(),0)
 assert.equal(await b('focusKey').textContent(),'Ctrl + Shift + Q')
 await click('focusKey')
 const focusField=p.locator('#focusRecord')
 await focusField.click()
 assert.ok(await focusField.evaluate(el=>el.classList.contains('recording')))
 await p.keyboard.press('Control+Alt+K')
 assert.equal(await focusField.getAttribute('value'),'Ctrl+Alt+K')
 await p.keyboard.press('F8')
 // Escape ends the recording and leaves the dialog open.
 await p.keyboard.press('Escape')
 assert.ok(!await focusField.evaluate(el=>el.classList.contains('recording')))
 assert.ok(await p.locator('dialog').isVisible())
 await snap('FocusKey')
 await p.locator('#focusSave').click()
 await p.waitForFunction(()=>state.config.focusKey==='F8')
 assert.equal(await b('focusKey').textContent(),'F8')
 await click('focusKey')
 await focusField.click()
 await p.keyboard.press('q')
 assert.ok(await p.locator('#focusSave').isDisabled())
 await click('cancel')
 assert.equal(await b('focusKey').textContent(),'F8')
 await click('focusKey')
 await p.locator('.key-pick').selectOption('')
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
       letter:getComputedStyle(q).stroke,accent:getComputedStyle($('nav [aria-current] svg')).color,ink:getComputedStyle($('#caption')).color}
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
 assert.ok(await p.locator('.choices button').evaluateAll(all=>all.every(b=>b.querySelector('svg,.swatch')?.getClientRects().length&&b.scrollWidth<=b.clientWidth+1)))
 await click('appearance:style:round')
 await click('appearance:effects:liquid-glass')
 await p.waitForFunction(()=>snapshot.config.appearance.effects==='liquid-glass')
 assert.deepEqual((await getState()).config.appearance,{theme:'dark',palette:'neon',accent:'',style:'round',effects:'liquid-glass'})
 const checkBackdrop=async()=>{
   assert.ok(await p.locator('#titlebar,header,.panel,#take').evaluateAll(nodes=>nodes.some(el=>el.matches('.panel'))&&nodes.every(el=>{
     const css=getComputedStyle(el),clear='rgba(0, 0, 0, 0)'
     const lit=!['none',undefined].includes(document.documentElement.dataset.effects)&&el.matches('.panel,#take')
     return css.backgroundColor===clear&&css.backdropFilter==='none'&&(css.backgroundImage!=='none')===lit
       &&(!el.matches('.panel,#take')||(css.borderTopWidth==='1px'&&css.borderTopColor!==clear))
   })),'The window backdrop must show through the header, tabs and outlined cards')
 }
 await checkBackdrop()
 assert.equal(await p.evaluate(()=>getComputedStyle(document.documentElement).getPropertyValue('--accent').trim()),'#43a5ff')
 frame.backdrop=true
 await p.waitForFunction(()=>document.documentElement.hasAttribute('data-backdrop'))
 await p.setViewportSize({width:638,height:893})
 await click('appearance:effects:glass')
 await p.waitForFunction(()=>snapshot.config.appearance.effects==='glass')
 await checkBackdrop()
 assert.ok(await p.evaluate(()=>{
   const root=getComputedStyle(document.documentElement)
   return root.backgroundImage.includes('linear-gradient')&&root.getPropertyValue('--accent').trim()==='#43a5ff'
     &&document.body.getBoundingClientRect().height===innerHeight&&$('main').getBoundingClientRect().bottom===innerHeight
 }),'Glass must continue through the title bar, tabs and resized page')
 await snap('GlassTall')
 await p.setViewportSize({width:1008,height:612})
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
 const hue=()=>p.evaluate(()=>getComputedStyle($('nav [aria-current] svg')).color)
 const firstHue=await hue()
 await p.waitForFunction(color=>getComputedStyle($('nav [aria-current] svg')).color!==color,firstHue)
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
     const outlined=(css:CSSStyleDeclaration)=>css.backgroundImage!=='none'&&css.backgroundColor==='rgba(0, 0, 0, 0)'
       &&css.borderTopWidth!=='0px'&&css.borderTopColor!=='rgba(0, 0, 0, 0)'
     return outlined(getComputedStyle(el))&&(!el.matches('.switch')||outlined(getComputedStyle(el,'::before')))
   })),'Clear controls with a visible outline and the light of the effect: '+selector)
 }
 await checkOutlines('#cameraLinks button:not(.reset),#cameraResolution select')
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
 await click('go:pose')
 await p.locator('#poseFields input').first().waitFor()
 assert.ok(await p.locator('input[type=range]').evaluateAll(nodes=>nodes.length>1&&nodes.every(el=>{
   const css=getComputedStyle(el)
   return css.getPropertyValue('--track-radius').trim()==='0px'&&css.getPropertyValue('--knob-radius').trim()==='0px'
 })))
 await click('go:avatar')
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
 await p.setViewportSize({width:638,height:512})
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
 await p.setViewportSize({width:1008,height:612})
 await snap('Uninstall')
 clients={}
 await b('uninstall').waitFor({state:'detached'})
 assert.equal(await language.inputValue(),'')
 await language.selectOption('en')
 await p.waitForFunction(()=>document.documentElement.lang==='en')
 assert.equal((await getState()).config.locale,'en')
 await click('go:deck')
 await p.setViewportSize({width:638,height:512})
 await checkWidth('English OSC setup')
 await checkHeight('English OSC setup')
 assert.equal(await welcome.locator('.chain').getAttribute('aria-label'),'Connect to VRChat')
 await snap('WaitingEnglishSmall')
 await p.setViewportSize({width:1008,height:612})
 await click('go:settings')
 assert.equal(await b('go:appearance').textContent(),'Appearance')
 assert.equal(await pin.getAttribute('aria-label'),'Always on top')
 await checkPin(true)
 await pin.press('Space')
 await p.waitForFunction(()=>!state.window!.pinned)
 await checkPin(false)
 // The least width follows the open sidebar, and the rest are the title bar's own buttons.
 assert.deepEqual(commands.filter(action=>action.startsWith('least:')),['least:631','least:619','least:568','least:708','least:568','least:708','least:568'])
 assert.deepEqual(commands.filter(action=>!action.startsWith('least:')),['pin','maximize','maximize','minimize','pin'])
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
   assert.equal(await p.locator('nav [aria-current]').first().textContent(),label)
   for(const width of [638,1008]){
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
 assert.equal((await getState()).receive,receive)
 await click('go:advanced')
 assert.equal(await b('go:advanced').textContent(),'詳細設定')
 assert.equal(await b('osc').getAttribute('aria-checked'),'true')
 assert.equal(await b('mcp').getAttribute('aria-label'),'MCP')
 assert.equal(await b('mcp').getAttribute('aria-checked'),'false')
 assert.ok(await p.locator('#mcpPort').isHidden())
 assert.equal(await p.locator('#mcpUrl').textContent(),'http://127.0.0.1:9231/mcp')
 await p.setViewportSize({width:638,height:512})
 await click('mcpEdit')
 assert.ok(await p.locator('#mcpPort').isVisible())
 await checkWidth('MCP inline port editor')
 assert.ok(await p.evaluate(()=>$('#mcpEditor').closest('.setting')!.contains($('[data-action="mcp"]'))))
 await snap('McpEdit')
 await click('mcpCancel')
 await p.setViewportSize({width:1008,height:612})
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
 await p.setViewportSize({width:638,height:512})
 await checkWidth('Japanese OSC setup')
 await checkHeight('Japanese OSC setup')
 await snap('WaitingJapaneseSmall')
 await p.setViewportSize({width:1008,height:612})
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
 const captionLayout=()=>p.evaluate(()=>['#caption','#connection .chain','#connection img','[data-action="window:pin"]'].map(selector=>{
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
 assert.equal(await p.locator('.empty h1').textContent(),'このメニューを使うには、VRCQ for Unity を入れてアバターをビルドしてください')
 await click('go:shapeKeys')
 assert.match(await p.locator('.empty h1').textContent()??'',/Runtime ShapeKey/)
 assert.equal(await p.locator('input[data-shape]').count(),0)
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
 // The slider returns to the value the avatar loaded with.
 const glowReset=b('controlReset:2')
 clients={initial:[null,null,0.25]}
 await p.waitForFunction(()=>state.initial[2]===.25)
 await glowReset.click()
 await p.waitForFunction(()=>state.params['Lantern/Glow']===.25)
 assert.ok(await glowReset.isDisabled())
 clients={}
 await snap('Deck')
 assert.equal(await p.locator('.card').count(),3)
 assert.equal(await p.locator('.profile h2').textContent(),'Lantern')
 assert.equal(await p.locator('.card small').count(),0)
 await click('go:avatar')
 assert.equal(await p.locator('[data-action="go:reload"]').count(),0)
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
 assert.ok(await linkPanel.isHidden())
 await openLink()
 assert.equal(await p.locator('#vrchatLink').count(),1)
 assert.equal(await p.locator('main [data-action^="launch"]').count(),0)
 const linkSection=linkPanel.locator('#vrchatLink')
 assert.equal(await linkSection.locator('h2').textContent(),'接続')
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
 assert.ok(!(await rememberBox.isChecked()))
 assert.ok(await b('linkCloud').isEnabled())
 await snap('CloudLink')
 // Nothing that happens to the account moves the rows.
 const linkRows=()=>p.locator('#vrchatLink .setting').evaluateAll(all=>all.map(el=>{const {top,height}=el.getBoundingClientRect();return [top,height]}))
 const still=await linkRows()
 cloud={status:'limited',qrWait:47}
 await p.waitForFunction(()=>state.hotReload.qrWait===47)
 assert.ok(await b('linkCloud:qr').isDisabled())
 assert.ok(await b('linkCloud').isEnabled())
 assert.ok((await linkSection.textContent())?.includes('約 47 分後'))
 assert.deepEqual(await linkRows(),still)
 cloud={status:'unlinked'}
 await p.waitForFunction(()=>!state.hotReload.qrWait)
 await click('linkCloud:qr')
 await linkSection.locator('.link-qr').waitFor()
 assert.equal(await linkSection.locator('code').textContent(),'TEST-123')
 assert.equal(await b('openCloud').count(),0)
 assert.deepEqual(await linkRows(),still)
 await checkWidth('QR code')
 await snap('CloudQr')
 await click('unlinkCloud')
 await rememberBox.check()
 await click('linkCloud')
 await b('openCloud').waitFor()
 assert.equal(remember,true)
 assert.equal(await rememberBox.count(),0)
 assert.equal(await b('openCloud').getAttribute('aria-label'),'ログイン画面を表示')
 assert.deepEqual(await linkRows(),still)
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
 assert.deepEqual(await linkRows(),still)
 await snap('CloudWatching')
 await click('hotReload')
 await p.waitForFunction(()=>!state.config.hotReload&&state.hotReload.status==='linked')
 assert.ok(await b('unlinkCloud').isEnabled())
 await click('unlinkCloud')
 await b('linkCloud').waitFor()
 await cloudPages()
 cloud=undefined
 account=undefined
 await p.waitForFunction(()=>state.hotReload.status==='preview'&&!state.cloud)
 await openLink()
 await click('reloadAvatar')
 await p.waitForTimeout(100)
 assert.ok(packets.at(-1)!.equals(Buffer.concat([str('/avatar/change'),str(',s'),str(worn)])))
 await click('go:parameters')
 await p.locator('#filter').fill('glow')
 assert.equal(await p.locator('#params .entry').count(),1)
 await p.locator('#filter').fill('')
 // One button adds a control. It offers the avatar's parameters, and saving stays on this page.
 assert.equal(await p.locator('[data-action="param"]').count(),1)
 await click('param')
 const names=await p.locator('#parameterNames option').evaluateAll(all=>all.map(el=>(el as HTMLOptionElement).value))
 assert.ok(names.length>1&&!names.some(name=>name.startsWith('VRCQ/Pose/')))
 await p.fill('#parameter',names[0]!)
 assert.equal(await p.inputValue('#label'),names[0]!.split('/').at(-1))
 assert.equal(await b('go:parameters').getAttribute('aria-current'),'page')
 await p.locator('dialog button.primary').click()
 await p.waitForFunction(()=>!document.querySelector('dialog')!.open)
 assert.equal(await b('go:parameters').getAttribute('aria-current'),'page')
 await click('go:advanced')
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
 // Ctrl+Enter sends. Enter alone, or confirming a conversion, does not.
 await sync.uncheck()
 await text.fill('Line')
 await p.waitForTimeout(1500)
 const beforeKey=packets.length
 await text.press('Enter')
 await text.dispatchEvent('keydown',{key:'Enter',ctrlKey:true,isComposing:true})
 await p.waitForTimeout(120)
 assert.equal(packets.length,beforeKey)
 await text.fill('Keys')
 await text.press('Control+Enter')
 await p.waitForFunction(()=>($('#text') as HTMLTextAreaElement).value==='')
 await p.waitForTimeout(120)
 assert.deepEqual(packets.slice(beforeKey),[Buffer.concat([str('/chatbox/input'),str(',sTF'),str('Keys')])])
 assert.ok(await text.evaluate(el=>el===document.activeElement))
 await sync.check()
 await text.fill('')
 assert.equal(await p.locator('#content > p').count(),0)
 assert.equal(await p.locator('#content select').count(),0)
 const buttonNames=(selector:string)=>p.locator(selector+' [data-hold^="button:"]').evaluateAll(nodes=>
   nodes.map(node=>node.getAttribute('data-hold')!.slice('button:'.length)))
 assert.deepEqual(await buttonNames('#content'),['Voice','AFKToggle','PanicButton'])
 assert.equal(await p.locator('.input-options,.input-pad,#heightBar').count(),0)
 await checkWidth('communication')
 await snap('Communication')
 const tapButton=async(name:string)=>{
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
 for(const name of ['AFKToggle','PanicButton'])await tapButton(name)
 // The button follows VRChat's report, not the click.
 const afk=p.locator('[data-hold="button:AFKToggle"]')
 assert.equal(await afk.getAttribute('aria-pressed'),null)
 for(const [tag,on] of [[',T','true'],[',F','false']]){
   send('/avatar/parameters/AFK',tag)
   await p.waitForFunction(value=>document.querySelector('[data-hold="button:AFKToggle"]')!.getAttribute('aria-pressed')===value,on)
 }
 assert.equal(await p.locator('[data-hold="button:PanicButton"]').getAttribute('aria-pressed'),null)
 // The height, the eyes and the axes stand under the pose.
 await click('go:pose')
 await p.locator('#poseFields input').first().waitFor()
 assert.equal(await p.locator('.input-options').count(),0)
 // The eyes are in the joint list, with the same rows as a joint.
 const eye=(key:string)=>p.locator(`input[type=number][data-eye-field="${key}"]`)
 const pickJoint=async(name:string)=>{
   await p.click('#poseJoint')
   await p.click(`[data-pick=${name}]`)
 }
 const eyeValues=()=>p.locator('input[type=number][data-eye-field]').evaluateAll(all=>all.map(el=>(el as HTMLInputElement).value))
 const distance=p.locator('#gazeDistance')
 assert.equal(await p.locator('.trackers').count(),0)
 assert.equal(await p.locator('.component span,.stick .orientation,.drag-vector[data-angles=false] .orientation').count(),0)
 assert.equal(await p.locator('.height-control button').count(),0)
 assert.ok((await p.locator('#content').textContent()??"").includes('身長'))
 const vrButtons=['ComfortLeft','QuickMenuToggleLeft','GrabLeft','UseLeft','DropLeft','ToggleSitStand','ComfortRight','QuickMenuToggleRight','GrabRight','UseRight','DropRight']
 assert.equal(await p.locator('[data-axis]').count(),0)
 const checkPad=async()=>{
   await checkWidth('avatar inputs')
   assert.ok(await p.evaluate(()=>{
     const rect=(selector:string)=>$(selector).getBoundingClientRect()
     return rect('#heightBar').width>30&&rect('.height-reset').left>rect('#heightValue').right&&rect('.pose-body').bottom<rect('.pose-part').top&&rect('#heightBar').bottom<rect('.pose-body').bottom
   }))
   await checkFields()
 }
 const checkVr=async()=>{
   await checkWidth('VR inputs')
   assert.ok(await p.evaluate(()=>{
     const rect=(selector:string)=>$(selector).getBoundingClientRect()
     const box=(key:string)=>rect('[data-hold="button:'+key+'"],[data-action="latch:'+key+'"]')
     const sit=box('ToggleSitStand'),pad=rect('.input-pad'),trackers=rect('#input-trackers')
     return ['Comfort','Grab','Use'].every(name=>{
         const l=box(name+'Left'),r=box(name+'Right')
         return l.right<sit.left&&r.left>sit.right&&l.top===r.top
       })
       &&box('UseLeft').bottom<rect('.input-options').top
       &&trackers.width>=pad.width-3
       &&['Grab','Use'].every(name=>Math.abs(box(name+'Left').width-box(name+'Right').width)<1)
       &&state.trackers.every(n=>{
         const path='/tracking/trackers/'+n
         const pos=rect('[data-path="'+path+'/position"]'),rot=rect('[data-path="'+path+'/rotation"]')
         return pos.top===rot.top&&pos.right<rot.left&&pos.top>=trackers.top&&rot.bottom<=trackers.bottom
       })
   }))
   await checkFields()
 }
 const checkFields=async()=>{
   assert.ok(await p.evaluate(()=>{
     const rect=(selector:string)=>$(selector).getBoundingClientRect()
     return (!document.querySelector('.input-options')||rect('.input-options').height<=rect('main').height)
       &&[...document.querySelectorAll('.input-fields')].every(el=>el.scrollHeight<=el.clientHeight+1)
       &&[...document.querySelectorAll('.input-heading,.input-fields,.input-utility,.avatar-chat')].every(b=>b.scrollWidth<=b.clientWidth+1)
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
 const floats=(path:string,values:number[])=>{
   const args=Buffer.alloc(values.length*4)
   values.forEach((v,i)=>args.writeFloatBE(v,4*i))
   return Buffer.concat([str(path),str(','+'f'.repeat(values.length)),args])
 }
 const changeMode=(id:string,mode:string)=>click('inputMode:'+id+':'+mode)
 const facePath='/tracking/face/v1'
 // Left pitch, yaw, right pitch, yaw, then the left and right eyelids.
 const eyePacket=([leftPitch,leftYaw,rightPitch,rightYaw,leftLid=0,rightLid=0]:number[])=>{
   const keys=Buffer.alloc(104)
   const angles=[rightYaw,-rightYaw,-rightPitch,rightPitch,-leftYaw,leftYaw,-leftPitch,leftPitch].map(v=>v/45)
   ;[...angles,rightLid,leftLid].forEach((v,i)=>keys[i]=Math.round(Math.max(0,Math.min(1,v))*255))
   return Buffer.concat([str(facePath),str(',b'),Buffer.from([0,0,0,102]),keys])
 }
 const sentPacket=(path:string,values:number[])=>path===facePath?eyePacket(values):floats(path,values)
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
   assert.deepEqual(packets.slice(start),[sentPacket(path,values)])
 }
 const vector=async(path:string,values:number[])=>{
   const input=p.locator('input[data-path="'+path+'"]')
   await input.fill(values.join(', '))
   const start=packets.length
   await p.locator('.vector:has(input[data-path="'+path+'"]) button').click()
   await p.waitForTimeout(100)
   assert.equal(packets.length,start+1)
   assert.deepEqual(packets.at(-1),sentPacket(path,values))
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
 await pickJoint('leftHand')
 // One compass controls a pair. A click off centre applies immediately and
 // every release (including blur and mode changes) must return to neutral.
 const sticks=p.locator('.stick')
 assert.deepEqual(await sticks.evaluateAll(els=>els.map(el=>[el.getAttribute('data-x'),el.getAttribute('data-y')])),[
   ['Horizontal','Vertical'],['LookHorizontal','LookVertical'],['SpinHoldCwCcw','MoveHoldFB']
 ])
 // The first lies on the floor. Its own right and up are the right hand and ahead of the figure.
 const floor=(x:number,y:number)=>sticks.first().evaluate((pad:HTMLElement,[x,y])=>{
   const r=pad.getBoundingClientRect(),at=new DOMMatrix(getComputedStyle(pad).transform).transformPoint({x:x*100,y:-y*100})
   return {x:r.left+r.width/2+at.x,y:r.top+r.height/2+at.y}
 },[x,y])
 const start=await floor(.9,0),end=await floor(.9,.9),middle=await floor(0,0)
 assert.ok(start.x<middle.x-20&&end.y>start.y+5,'Seen from the front, ahead is down and the right hand is on the left')
 const beforeStick=packets.length
 await p.mouse.move(start.x,start.y)
 await p.mouse.down()
 await p.mouse.move(end.x,end.y)
 await p.mouse.up()
 await p.waitForTimeout(100)
 // The outer band runs, and a diagonal is no faster.
 const isRun=(m:Buffer)=>m.includes('/input/Run'),walked=packets.slice(beforeStick)
 assert.deepEqual(walked.filter(m=>!isRun(m)),[floats('/input/Horizontal',[1]),floats('/input/Horizontal',[.71]),floats('/input/Vertical',[.71]),
   floats('/input/Horizontal',[0]),floats('/input/Vertical',[0])])
 assert.deepEqual(walked.filter(isRun).map(m=>m.at(-1)),[1,0])
 // Closer to the center it walks, slower the closer.
 const beforeSlow=packets.length
 for(const far of [.6,.3,.1]){
   const at=await floor(0,far)
   await p.mouse.move(at.x,at.y)
   if(far===.6)await p.mouse.down()
 }
 await p.mouse.up()
 await p.waitForTimeout(100)
 const paces=packets.slice(beforeSlow)
 assert.ok(paces.every(m=>m.includes('/input/Vertical')),'Walking ahead without running')
 const [fast,slow,none]=paces.map(m=>m.readFloatBE(m.length-4))
 assert.ok(fast!<1&&slow!<fast!-.2&&slow!>=.2&&none===0&&paces.length===3,paces.map(m=>m.readFloatBE(m.length-4)).join())
 const beforeArrow=packets.length
 await sticks.nth(2).press('Shift+ArrowDown')
 await sticks.nth(2).focus()
 await p.keyboard.down('ArrowLeft')
 await p.evaluate(()=>window.dispatchEvent(new Event('blur')))
 await p.keyboard.up('ArrowLeft')
 await p.waitForTimeout(100)
 assert.deepEqual(packets.slice(beforeArrow),[floats('/input/MoveHoldFB',[-.1]),floats('/input/MoveHoldFB',[0]),
   floats('/input/SpinHoldCwCcw',[-1]),floats('/input/SpinHoldCwCcw',[0])])
 assert.equal(await p.locator('.stick.down').count(),0)
 const beforePad=packets.length
 await pickJoint('rightEye')
 assert.equal(await distance.count(),0)
 assert.deepEqual(await eyeValues(),['0','0','0'])
 assert.equal(await p.locator('[data-eye]:visible').count(),2)
 assert.equal(packets.length,beforePad,'Choosing an eye sends nothing')
 const setEye=async(key:string,value:string,path:string,values:number[])=>{
   await eye(key).fill(value)
   await p.waitForTimeout(100)
   assert.deepEqual(packets.at(-1),sentPacket(path,values))
 }
 // Only the chosen eye moves. Up is positive in the panel and negative in VRChat.
 await setEye('yaw','20',facePath,[0,0,0,20])
 await setEye('pitch','12',facePath,[0,0,-12,20])
 await setEye('lid','40',facePath,[0,0,-12,20,0,.4])
 await pickJoint('leftEye')
 assert.deepEqual(await eyeValues(),['0','0','0'])
 await setEye('yaw','-15',facePath,[0,-15,-12,20,0,.4])
 await setEye('lid','100',facePath,[0,-15,-12,20,1,.4])
 await snap('EachEye')
 const combined='/tracking/eye/CenterPitchYawDist'
 await pickJoint('eyes')
 assert.equal(await p.locator('[data-eye]:visible').count(),1)
 assert.deepEqual(await eyeValues(),['0','0','0','1'])
 await setEye('yaw','30',combined,[0,30,1])
 await setEye('metres','1.12',combined,[0,30,1.12])
 await distance.click()
 await p.waitForTimeout(100)
 assert.ok(await eye('metres').isDisabled())
 assert.deepEqual(packets.at(-1),floats('/tracking/eye/CenterPitchYaw',[0,30]))
 await setEye('yaw','28','/tracking/eye/CenterPitchYaw',[0,28])
 await distance.click()
 await p.waitForTimeout(100)
 assert.deepEqual(packets.at(-1),floats(combined,[0,28,1.12]))
 // Dragging the point in front of the face moves the eyes and the numbers.
 await click('pose:fit')
 const gazeAt=(await p.locator('[data-eye="0"]').boundingBox())!
 await p.mouse.move(gazeAt.x+gazeAt.width/2,gazeAt.y+gazeAt.height/2)
 await p.mouse.down()
 await p.mouse.move(gazeAt.x+gazeAt.width/2+4,gazeAt.y+gazeAt.height/2-6,{steps:3})
 await p.mouse.up()
 await p.waitForTimeout(100)
 const [side,up]=(await eyeValues()).map(Number)
 // Facing the camera, the avatar's left is on the right of the screen.
 assert.ok(side!<28&&up!>0,`The point leads the eyes: ${side}, ${up}`)
 assert.deepEqual(packets.at(-1),floats(combined,[-up!,side!,1.12]))
 await p.locator('[data-eye="0"]').press('ArrowRight')
 await p.waitForTimeout(100)
 assert.equal(+(await eyeValues())[0]!,+(side!+1).toFixed(1))
 const blink='/tracking/eye/EyesClosedAmount'
 await setEye('lid','25',blink,[.25])
 const beforeRepeat=repeats
 for(let i=0;i<30&&repeats===beforeRepeat;i++)await p.waitForTimeout(100)
 assert.ok(repeats>beforeRepeat,'A set gaze keeps repeating')
 await snap('Gaze')
 // Each choice keeps its own values.
 await pickJoint('leftEye')
 assert.deepEqual(await eyeValues(),['-15','0','100'])
 await pickJoint('eyes')
 // The view compass is independent of the selected joint and its rotation.
 assert.ok(await p.locator('.pose-gimbal').isHidden())
 const look=p.locator('.pose-look'),beforeLook=packets.length
 await look.press('Shift+ArrowDown')
 await pickJoint('head')
 assert.deepEqual(await p.locator('.pose-gimbal g:not([hidden])').evaluateAll(groups=>groups.map(g=>g.getAttribute('data-look'))),['x','y','z'])
 assert.match(await p.locator('#poseHeadHint').innerText(),/Runtime Pose/)
 const angles=()=>p.locator('#poseFields input[type=number][data-part=head]').evaluateAll(fields=>fields.map(f=>(f as HTMLInputElement).valueAsNumber))
 await p.locator('#poseFields input[type=number][data-part=head][data-axis-index="0"]').fill('17')
 await look.focus()
 await p.locator('#poseStage[aria-busy=true]').waitFor({state:'hidden'})
 const compass=(await look.boundingBox())!
 const cx=compass.x+compass.width/2,cy=compass.y+compass.height/2
 // The band around the head turns slowly. Past it, the view turns at full speed.
 await p.mouse.move(cx,cy-compass.height*.42)
 await p.mouse.down()
 await p.mouse.move(cx,cy-compass.height*.7)
 await p.mouse.move(cx+compass.width*.7,cy)
 assert.equal(await p.locator('.pose-look.down').count(),1)
 assert.ok(await p.locator('.pose-halo .lit').getAttribute('d'))
 await snap('ViewCompass')
 await p.mouse.up()
 await p.waitForTimeout(100)
 assert.deepEqual(packets.slice(beforeLook),[
   floats('/input/LookVertical',[-.55]),floats('/input/LookVertical',[0]),
   floats('/input/LookVertical',[.815]),floats('/input/LookVertical',[1]),
   floats('/input/LookHorizontal',[1]),floats('/input/LookVertical',[0]),
   floats('/input/LookHorizontal',[0])
 ])
 assert.deepEqual(await angles(),[17,0,0])
 assert.equal(await p.locator('.pose-halo .lit').getAttribute('d'),'')
 await p.keyboard.press('Control+z')
 await p.waitForFunction(()=>document.querySelector<HTMLInputElement>('#poseFields [data-part=head][type=number]')!.valueAsNumber===0)
 // A receiver needs an active avatar session. Tracker output does not send the head.
 const pose=await p.evaluate(()=>state.pose)
 // Without a receiver or trackers, the 3D view says what the avatar needs.
 const lacks=p.locator('#poseLacks')
 clients={pose:{...pose,avatar:false,trackers:false}}
 await lacks.waitFor()
 assert.match(await lacks.innerText(),/VRCQ for Unity/)
 clients={pose:{...pose,avatar:true,parts:['body']}}
 await lacks.waitFor({state:'hidden'})
 await p.waitForFunction(()=>$('#poseHeadHint').textContent?.includes('この部位'))
 clients={pose:{...pose,avatar:true,parts:['head']}}
 await p.waitForFunction(()=>$('#poseHeadHint').textContent?.includes('VRChatに反映'))
 clients={pose:{...pose,avatar:true,parts:['head'],mode:'avatar'}}
 await p.waitForFunction(()=>$('#poseHeadHint').textContent==='')
 clients={}
 await p.waitForFunction(()=>$('#poseHeadHint').textContent?.includes('Runtime Pose'))
 // Two more past the fingertips of a hand turn what it holds, and leave the pose alone.
 await pickJoint('rightHand')
 assert.equal(await p.locator('.pose-gimbal g:not([hidden])').count(),4)
 const spin=await p.locator('.pose-held').boundingBox()
 const spinBefore=packets.length,bend=await p.locator('#poseFields [type=number][data-part=rightHand]:not([data-xyz])').first().inputValue()
 for(let dx=0;dx<60&&!await p.locator('.pose-gimbal g.near[data-look=SpinHoldLR]').count();dx+=3)await p.mouse.move(spin!.x+spin!.width/2+dx,spin!.y+spin!.height/2)
 const grip=await p.locator('.pose-gimbal g.near[data-look=SpinHoldLR] .hit').count()
 assert.equal(grip,1)
 await p.mouse.down()
 await p.mouse.move(spin!.x-40,spin!.y-40,{steps:3})
 await p.mouse.move(spin!.x+90,spin!.y+90,{steps:3})
 await p.mouse.up()
 await p.waitForTimeout(100)
 const spun=packets.slice(spinBefore)
 assert.ok(spun.length>=2&&spun.every(m=>m.includes('/input/SpinHoldLR')),'Only the held object turns')
 assert.deepEqual(spun.at(-1),floats('/input/SpinHoldLR',[0]))
 assert.equal(await p.locator('#poseFields [type=number][data-part=rightHand]:not([data-xyz])').first().inputValue(),bend)
 await pickJoint('eyes')
 // A panel closes at its title and stays closed.
 assert.equal(await p.locator('.pose-inspector .fold').count(),0)
 const listed=p.locator('[data-action="pose:clip:b-sit"]')
 await click('fold:vrcq')
 await listed.waitFor({state:'hidden'})
 await p.waitForFunction(()=>snapshot.config.sidebar.folded.includes('vrcq'))
 await click('go:avatar')
 await click('go:pose')
 await listed.waitFor({state:'attached'})
 assert.ok(await listed.isHidden())
 await click('fold:vrcq')
 await listed.waitFor()
 await p.waitForFunction(()=>!snapshot.config.sidebar.folded.length)
 await p.mouse.move(0,0)
 await snap('Tracking')
 await p.setViewportSize({width:718,height:760})
 await checkPad()
 await snap('TrackingTall')
 await p.setViewportSize({width:1008,height:612})
 // Resetting looks ahead, opens the eyes and stops repeating them.
 const gazeReset=b('inputReset:eyes')
 await gazeReset.click()
 await p.waitForFunction(()=>!state.gaze)
 await p.waitForTimeout(100)
 assert.deepEqual(await eyeValues(),['0','0','0','1'])
 assert.ok(await distance.isChecked()&&await gazeReset.isDisabled())
 const afterReset=repeats
 await p.waitForTimeout(300)
 assert.equal(repeats,afterReset)
 // Inputs that need VR mode have their own page under Avatar.
 await click('go:vr')
 assert.equal(await b('go:vr').getAttribute('aria-current'),'page')
 assert.deepEqual(await buttonNames('#content'),vrButtons.filter(name=>!/^(Grab|Drop)/.test(name)))
 assert.equal(await p.locator('.vector').count(),18)
 assert.equal(await p.locator('.trackers tbody tr').count(),9)
 assert.equal(await p.locator('.trackers .orientation').count(),9)
 assert.ok(await p.locator('.orientation').evaluateAll(faces=>faces.every(face=>
   [...face.querySelectorAll('text')].map(text=>text.textContent).sort().join('')==='XYZ')))
 await checkVr()
 await snap('VR')
 await tapButton('UseRight')
 // One button grabs, then drops.
 const grab=b('latch:GrabLeft'),beforeGrab=packets.length
 assert.equal(await grab.textContent(),'つかむ')
 await grab.click()
 await p.waitForFunction(()=>$('[data-action="latch:GrabLeft"]').textContent==='離す')
 // The switch survives losing the focus.
 await p.evaluate(()=>window.dispatchEvent(new Event('blur')))
 await p.waitForTimeout(200)
 assert.deepEqual((await getState()).held,['/input/GrabLeft'])
 await grab.click()
 await p.waitForFunction(()=>$('[data-action="latch:GrabLeft"]').textContent==='つかむ'&&!state.held.length)
 assert.deepEqual(packets.slice(beforeGrab),([['Grab',1],['Grab',0],['Drop',1],['Drop',0]] as const).map(([name,v])=>
   Buffer.concat([str('/input/'+name+'Left'),str(',i'),Buffer.from([0,0,0,v])])))
 // Both hands have the same controls.
 assert.equal(await p.locator('[data-axis]').count(),0)
 const position='/tracking/trackers/8/position',rotation='/tracking/trackers/8/rotation'
 const orientation=(path:string,start=0)=>p.locator('[data-path="'+path+'"] [data-plane="'+start+'"] .orientation').innerHTML()
 const neutral=await orientation(rotation)
 await drag(position,'.orbit',24,-12,[0.24,0.12,0])
 await drag(position,'[data-index="2"]',-15,0,[0.24,0.12,-0.15])
 await p.setViewportSize({width:718,height:760})
 await checkVr()
 assert.ok(await p.locator('.trackers .compass').evaluateAll(els=>els.every(el=>{
   const r=el.getBoundingClientRect()
   return r.width>=56&&Math.abs(r.height-r.width)<1
 })))
 await snap('VRTall')
 await p.setViewportSize({width:1008,height:612})
 await changeMode('trackers','number')
 await checkVr()
 assert.equal(await p.locator('.vector input[data-path]').count(),18)
 assert.equal(await p.locator('input[data-path="'+position+'"]').inputValue(),'0.24,0.12,-0.15')
 await vector('/tracking/trackers/1/position',[1,9.3,2])
 await vector(rotation,[10,20,30])
 await snap('VRNumeric')
 await changeMode('trackers','drag')
 assert.equal(await p.locator('[data-path="/tracking/trackers/1/position"] .components').textContent(),'1, 9.3, 2')
 const turned=await orientation(rotation)
 assert.notEqual(turned,neutral)
 await drag(rotation,'.orbit',-10,-30,[-5,15,30])
 const tilted=await orientation(rotation)
 assert.notEqual(tilted,turned)
 await drag(rotation,'[data-index="2"]',12,0,[-5,15,36])
 assert.notEqual(await orientation(rotation),tilted)
 const beforeFine=packets.length
 await p.locator('[data-path="'+position+'"] [data-index="2"]').press('Shift+ArrowLeft')
 await p.waitForTimeout(100)
 assert.deepEqual(packets.slice(beforeFine),[floats(position,[0.24,0.12,-0.151])])
 assert.equal(await p.locator('[data-path="'+position+'"] .components').textContent(),'0.24, 0.12, -0.151')
 await call({op:'pause',value:true})
 await p.waitForFunction(()=>state.paused)
 assert.equal(await p.locator('.input-fields :enabled').count(),0)
 assert.equal(await p.locator('[data-hold]:enabled').count(),0)
 await call({op:'pause',value:false})
 await p.waitForFunction(()=>!state.paused)
 await click('go:avatar')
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
 assert.ok(await sync.isDisabled())
 assert.ok(await b('chat').isDisabled())
 await click('go:pose')
 await p.locator('#poseFields').waitFor()
 assert.ok(await p.locator('#heightBar').isDisabled())
 assert.equal(await p.locator('.stick:enabled').count(),0)
 await call({op:'pause',value:false})
 await p.waitForFunction(()=>!state.paused)
 await p.locator('.pose-walk:enabled').waitFor()
 await p.locator('[data-eye-field=yaw]:enabled').first().waitFor()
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
 await p.setViewportSize({width:638,height:512})
 await checkWidth('Sample')
 await checkHeight('Sample')
 await checkRows()
 await snap('SmallSample')
 await p.setViewportSize({width:1008,height:612})
 sendInt('Sample/Tool',0)
 await p.waitForFunction(()=>state.active.some(a=>a.bindings&&!a.armed))
 assert.equal(packets.at(-1)!.readInt32BE(packets.at(-1)!.length-4),0)
 await click('go:settings')
 await snap('SettingsDark')
 // Remap an integer pulse and a normal hold without arming keyboard input.
 await click('shortcuts')
 const profile=p.locator('#keyProfile')
 await profile.selectOption('Sample')
 const fireKey=p.locator('#keyList .record[data-parameter="Sample/Action"]').nth(1)
 const zoomKey=p.locator('#keyList .record[data-parameter="Sample/Zoom"]')
 assert.equal(await p.locator('#keyList .record[data-parameter=\"Sample/Near\"]').getAttribute('value'),'H')
 assert.equal(await p.locator('#keyList .record[data-parameter=\"Sample/Far\"]').getAttribute('value'),'J')
 assert.equal(await fireKey.getAttribute('value'),'MouseLeft')
 assert.equal(await fireKey.locator('.mouse-key').count(),1)
 await fireKey.click()
 await fireKey.click({button:'right'})
 assert.equal(await fireKey.getAttribute('value'),'MouseRight')
 await p.keyboard.press('F7')
 assert.equal(await fireKey.locator('.keycap text').textContent(),'F7')
 await zoomKey.locator('+ .key-pick').selectOption('')
 assert.ok(!await fireKey.evaluate(el=>el.classList.contains('recording')))
 await snap('KeyBindings')
 await p.setViewportSize({width:638,height:512})
 await snap('KeyBindingsSmall')
 assert.ok(await p.locator('dialog').evaluate(el=>el.scrollWidth<=el.clientWidth+1&&el.scrollHeight<=el.clientHeight+1))
 await p.locator('#saveKeys').click()
 await p.locator('dialog').waitFor({state:'hidden'})
 await click('go:deck')
 assert.equal(await rows.nth(1).locator('kbd text').textContent(),'F7')
 assert.equal(await rows.nth(labels.indexOf('Zoom')).locator('kbd').count(),0)
 await click('go:settings')
 await click('shortcuts')
 await profile.selectOption('Sample')
 assert.equal(await zoomKey.getAttribute('value'),'')
 await click('resetKeys')
 assert.equal(await fireKey.getAttribute('value'),'MouseLeft')
 assert.equal(await zoomKey.getAttribute('value'),'Alt')
 await click('cancel')
 await click('shortcuts')
 await profile.selectOption('Sample')
 assert.equal(await fireKey.getAttribute('value'),'F7')
 await click('resetKeys')
 await p.locator('#saveKeys').click()
 await p.locator('dialog').waitFor({state:'hidden'})
 await p.setViewportSize({width:1008,height:612})
 await checkHeight('settings')
 await click('go:appearance')
 await p.locator('#themeSelect').selectOption('light')
 await p.waitForFunction(()=>document.documentElement.dataset.theme==='light')
 assert.equal(await p.evaluate(()=>getComputedStyle(document.documentElement).backgroundColor),light)
 sendInt('Sample/Tool',2)
 await click('go:deck')
 await p.waitForFunction(()=>state.active.some(a=>a.bindings&&a.armed))
 await p.setViewportSize({width:1003,height:803})
 await checkRows()
 await checkHeight('sample light')
 await snap('SampleLight')
 await p.setViewportSize({width:1008,height:612})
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
 assert.deepEqual(await topPages(),['Avatar','Communication','VR','Pose','Wardrobe','Expression','ShapeKey','Gimmicks','Parameters','Camera','User','Friends','Worlds','Settings','General','Appearance','Advanced','Connect'])
 assert.equal(await link.getAttribute('aria-label'),'Connect to VRChat')
 assert.equal(await b('keys').getAttribute('aria-label'),'Mouse & key bindings')
 await checkWidth('English settings')
 for(const width of [869,868,760,759,638,568]){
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
 await checkWidth('small communication')
 assert.ok(await p.evaluate(()=>$('.input-utility').getBoundingClientRect().bottom<=innerHeight))
 await snap('SmallInput')
 await click('go:pose')
 await p.locator('#poseFields input').first().waitFor()
 await checkPad()
 await snap('SmallTracking')
 await click('go:vr')
 await checkVr()
 await snap('SmallVR')
 await openLink()
 assert.equal(await linkSection.locator('h2').textContent(),'Connect')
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
 // Resizing closes the panel. It fits the smallest window too.
 for(const width of [638,568]){
   await p.setViewportSize({width,height:512})
   await linkPanel.waitFor({state:'hidden'})
   await openLink()
   assert.ok(await linkPanel.evaluate(el=>{const r=el.getBoundingClientRect();return r.top>=0&&r.right<=innerWidth&&el.scrollWidth<=el.clientWidth}))
 }
 await snap('SmallCloudSignIn')
 await click('unlinkCloud')
 cloud=undefined
 await p.keyboard.press('Escape')
 await click('go:settings')
 assert.equal(await b('go:advanced').textContent(),'Advanced')
 await click('go:advanced')
 await checkWidth('small advanced')
 await snap('SmallAdvanced')
 await click('osc')
 await p.waitForFunction(()=>!state.config.osc)
 assert.equal((await getState()).receive,0)
 for(const page of ['settings','advanced','general','appearance','camera','avatar','vr','parameters','deck']){
   await click('go:'+page)
   await checkWidth(page)
 }
 await openLink()
 assert.ok(await b('reloadAvatar').isDisabled())
 await p.keyboard.press('Escape')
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
