// The simulator has a disposable profile and its own OSC sink. Provide a
// fictional account here so no invites or profile edits can leave the preview.
import fs from 'node:fs'
import {openApp,gimmick,greeting,seek} from './demo.mjs'
import {scenes,fps} from './scenes.mjs'

const photo=name=>'data:image/png;base64,'+fs.readFileSync('build/booth/unity/'+name+'.png','base64')
const id=(kind,n)=>kind+'_00000000-0000-4000-8000-00000000000'+n
function account(){
 const recent=['海辺のテラス','夕暮れデッキ','木漏れ日の広場','花の庭'].map((name,i)=>({id:id('wrld',i+1),name,author:'Sample',image:'world'+i,occupants:[12,8,31,9][i]}))
 const here=n=>recent[n].id+':1~region(jp)'
 const mine=['いつもの服','ボレロ','白い髪','撮影用'].map((name,i)=>({id:id('avtr',i+1),name,author:'You',public:false,image:'wear'+i,platforms:['standalonewindows'],rating:'Good'}))
 return {count:2,revision:1,error:null,loading:false,acting:false,outcome:null,worlds:Object.fromEntries(recent.map(w=>[w.id,w.name])),
  lists:{mine,favorites:mine.slice(1,3),me:{id:id('usr',0),name:'Nagi',status:'active',message:'のんびり過ごしてます',location:here(0),bio:'写真とワールド巡りが好きです。',pronouns:'',history:['撮影中','お散歩中']},
   friends:['Aoi','Ren','Mio','Sora'].map((name,i)=>({id:id('usr',i+1),name,status:['join me','active','ask me','active'][i],
    message:['一緒に撮ろう！','海を見ています','お散歩中','写真撮影中'][i],image:'friend'+i,location:here(i),place:recent[i].id})),
   notifications:[{id:'not_1',type:'invite',user:id('usr',1),name:'Aoi',message:null,at:null,location:here(0),world:recent[0].name},
    {id:'not_2',type:'friendRequest',user:id('usr',5),name:'Haru',message:null,at:null,location:null,world:null}],
   recent,saved:recent.slice(0,2)}}
}
export async function filmApp(browser,url,scale=1.5){
 const app=await openApp(browser,url,480,720,scale)
 const cloud=account(),shots={}
 for(const [kind,list] of Object.entries({wear:['wear-2','wear-1','wear-3','photo-square'],friend:['face-happy','face-wink','face-kirakira','face-surprise'],world:['photo-back','lantern-3','walk','height']}))
  list.forEach((name,i)=>shots[kind+i]=photo(name))
 for(const [name,frame] of Object.entries({wear0:'wardrobe-0005',wear1:'wardrobe-0125',world1:'worlds-0000'}))
  shots[name]='data:image/jpeg;base64,'+fs.readFileSync(work+'/world/'+frame+'.jpg','base64')
 const demo={deck:false,params:{...gimmick.params,'Geniro/LastNote/HandBloom':false,'Geniro/LastNote/Garden':false}}
 await app.route('**/ipc',async route=>{
  const req=route.request().postDataJSON()
  const reply=data=>route.fulfill({json:{data}})
  if(req.op==='cloudImages')return reply(Object.fromEntries(req.keys.map(key=>[key,shots[key]])))
  if(req.op==='wearAvatar'){demo.avatar=req.avatar;return reply(null)}
  if(req.op==='settings'&&'hotReload' in req){demo.hotReload=req.hotReload;return reply(null)}
  if(req.op==='cloudAction'){
   cloud.revision++
   cloud.outcome={number:cloud.revision,action:req.action,error:null}
   return reply(null)
  }
  const response=await route.fetch().catch(()=>null)
  if(!response)return route.abort().catch(()=>{})
  if(req.op!=='state')return route.fulfill({response}).catch(()=>{})
  const body=await response.json(),data=body.data
  if(data){
   data.hotReload={status:'linked',linked:true,transient:false}
   data.config.hotReload=!!demo.hotReload
   data.cloud=req.cloud?{...cloud,page:req.cloud}:{count:cloud.count,revision:cloud.revision}
   if(demo.avatar)data.avatar=demo.avatar
   if(demo.deck){
    data.gimmicksPausedByCamera=false
    data.active=data.active.filter(item=>item.profile==='lastnote')
    Object.assign(data.params,demo.params)
    for(const {control} of data.active)control.key=gimmick.controls.find(c=>c.address===control.address)?.key??''
   }
  }
  return route.fulfill({response,json:body}).catch(()=>{})
 })
 app.setDefaultTimeout(9000)
 app.on('pageerror',e=>console.error(e.message))
 await app.evaluate(async controls=>{
  await rpc('camera',{name:'vrc_camera_mode',args:{value:0}})
  await rpc('import',{value:{version:1,name:'lastnote',avatar:state.avatar,controls}})
  await poll()
 },gimmick.controls)
 return {app,demo}
}

export const work='build/work/film'
const smooth=t=>t*t*(3-2*t)
const tick=t=>Math.round(t*fps)

export async function record(browser,url,only){
 const {app,demo}=await filmApp(browser,url)
 const action=name=>app.locator(`[data-action="${name}"]`).first()
 const pose=name=>action('pose:'+name)
 const rest=ms=>app.waitForTimeout(ms)
 const centre=async loc=>{
  await loc.waitFor()
  const {x,y,width,height}=await loc.boundingBox()
  return [x+width/2,y+height/2]
 }
 const tab=async(name,width=480,collapsed=true)=>{
  await app.setViewportSize({width,height:width*1.5})
  await app.evaluate(async({name,collapsed})=>{
   if(state.config.sidebar.collapsed!==collapsed)await rpc('sidebar',{value:{...state.config.sidebar,collapsed}})
   await poll()
   go(name)
  },{name,collapsed})
  await rest(360)
 }
 const menu=async()=>{
  if(!await app.locator('button[aria-label="ウィンク"]').count())await app.click('.menu-tools[aria-label="表情"] [data-action="menuExpand:level"]')
 }
 const pick=async name=>{
  await app.click('#poseJoint')
  await app.click(`[data-pick="${name}"]`)
 }
 const solved=()=>app.locator('#poseStage[aria-busy=true]').waitFor({state:'hidden'})
 const camera=async value=>{
  await app.evaluate(async value=>{await rpc('camera',{name:'vrc_camera_mode',args:{value}});await poll()},value)
  await app.waitForFunction(on=>state.cameraOpen===on,!!value)
 }
 let clip,events,pointer,folder,screen
 const xy=([x,y])=>[Math.round((x-clip.x)*720/clip.width),Math.round((y-clip.y)*1080/clip.height)]
 function mark(t,point,pressed=false){
  const [x,y]=xy(point)
  pointer.push([tick(t),x,y,pressed])
 }
 async function snap(t){
  const name=tick(t)+'.jpg'
  await app.screenshot({clip,path:folder+'/'+name,type:'jpeg',quality:97,animations:'disabled'})
  events.push([tick(t),name])
 }
 async function start(width=app.viewportSize().width,x=0,y=0){
  clip={x,y,width,height:width*1.5}
  await app.mouse.move(0,0)
  await rest(200)
  if(await app.locator('#cameraImage:visible').count()){
   const b=await app.locator('#cameraImage').boundingBox()
   const [left,top]=xy([b.x,b.y]),[right,bottom]=xy([b.x+b.width,b.y+b.height])
   screen=[left,top,right-left,bottom-top]
  }
  await snap(0)
 }
 async function click(t,loc,change){
  const pt=await centre(loc)
  mark(t-.18,pt);mark(t,pt,true)
  if(change)await change()
  else await loc.click()
  await rest(145)
  await snap(t+.04)
  mark(t+.22,pt)
 }
 async function type(t,loc,text,pace=.12){
  await click(t,loc)
  for(let i=0;i<text.length;i++){
   await loc.fill(text.slice(0,i+1))
   await snap(t+(i+1)*pace)
  }
 }
 // Capture intermediate editor states rather than tweening the screenshots.
 async function slide(from,to,a,b,steps=24){
  mark(from-.12,a);await app.mouse.move(...a);await app.mouse.down()
  for(let i=0;i<=steps;i++){
   const point=a.map((n,k)=>n+(b[k]-n)*smooth(i/steps)),t=from+(to-from)*i/steps
   await app.mouse.move(...point)
   await solved()
   await snap(t)
   mark(t,point,true)
  }
  await app.mouse.up()
  await rest(160)
  await snap(to+.08);mark(to+.08,b)
 }
 async function slider(loc,from,to,value){
  const {x,y,width,height}=await loc.boundingBox()
  const [min,max,v]=await loc.evaluate(el=>[+el.min,+el.max,+el.value])
  const at=n=>[x+7+(width-14)*(n-min)/(max-min),y+height/2]
  await slide(from,to,at(v),at(value))
 }
 const hand=async()=>{
  await tab('pose',760)
  await app.setViewportSize({width:980,height:1134})
  await app.locator('#poseFields input').first().waitFor()
  await app.evaluate(async()=>{await rpc('poseHidden',{value:['held','view','walk']});await poll()})
  await pick('rightHand')
  await pose('fit').click()
 }
 const expression=label=>app.locator(`button[aria-label="${label}"]`).first()
 const shoulder=app.locator('[data-joint=rightHand]')
 const chapters={
  async connect(){
   await tab('avatar',560,false)
   await start()
   const at=await centre(app.locator('#connection [data-action=connection]'))
   mark(1.25,at)
   await click(2.1,app.locator('#connection [data-action=linkMenu]'))
   await app.keyboard.press('Escape');await snap(3.35)
  },
  async chat(){
   await tab('avatar',480,false)
   await start()
   await click(.87,app.locator('[data-hold="button:Voice"]'))
   await type(1.35,app.locator('#text'),'一緒に撮ろう！',.145)
   await click(2.84,action('chat'))
  },
  async afk(){
   await tab('avatar',480,false)
   await start();await click(.94,app.locator('[data-hold="button:AFKToggle"]'))
   await app.click('[data-hold="button:AFKToggle"]')
  },
  async walk(){
   await tab('pose',760)
   await app.setViewportSize({width:1200,height:780})
   await app.locator('#poseFields input').first().waitFor()
   await app.evaluate(async()=>{await rpc('poseHidden',{value:['held','view']});await poll()})
   await pose('fit').click()
   const panel=await app.locator('#poseStage').boundingBox()
   await start(504,Math.round(panel.x+(panel.width-504)/2),12)
   const pad=app.locator('.pose-walk'),a=await centre(pad)
   const b=[a[0]-32,a[1]-10]
   mark(.56,a);mark(.7,a,true)
   await app.mouse.move(...a);await app.mouse.down()
   for(let i=1;i<=9;i++){
    const p=[a[0]-32*i/9,a[1]-10*i/9]
    await app.mouse.move(...p);mark(.7+i/24,p,true);await snap(.7+i/24)
   }
   mark(3.45,b,true);await app.mouse.up();await rest(85);mark(3.6,b);await snap(3.6)
  },
  async vr(){
   await tab('vr')
   await start()
   await click(1.16,action('latch:GrabRight'))
   await click(2.7,app.locator('[data-hold="button:UseRight"]'))
   await action('latch:GrabRight').click()
  },
  async account(){
   await tab('avatar',552,false)
   await start()
   await click(.68,action('go:vrchat'))
   await click(2.08,action('hotReload'))
   await app.evaluate(()=>poll())
   await snap(2.5)
   await app.keyboard.press('Escape')
  },
  async wardrobe(){
   await tab('wardrobe')
   const tile=app.locator('#wardrobe .tile').nth(1)
   await tile.waitFor()
   await start()
   await click(1.65,tile)
   await app.evaluate(()=>poll())
   await snap(2)
   demo.avatar=null
  },
  async height(){
   await hand()
   const bar=app.locator('#heightBar')
   await start(756,224)
   const value=+await bar.inputValue()
   await slider(bar,.94,2.15,value*.73)
   await slider(bar,2.95,3.33,value,7)
  },
  async expression(){
   await tab('expressions')
   await menu()
   await start()
   await click(.88,expression('笑顔'))
   await click(2.52,expression('ウィンク'))
  },
  async shape(){
   await tab('shapeKeys')
   const bar=app.getByRole('slider',{name:'前髪の長さ'})
   await bar.waitFor()
   await start()
   await slider(bar,1.14,3.45,.97)
  },
  async pose(){
   await hand()
   await pose('reset').click();await solved()
   await app.setViewportSize({width:1200,height:780})
   await pose('fit').click()
   const panel=await app.locator('#poseStage').boundingBox()
   await start(504,Math.round(panel.x+(panel.width-504)/2),12)
   const a=await centre(shoulder)
   await slide(1.12,3.45,a,[a[0]-84,a[1]-248],34)
  },
  async hand(){
   await hand()
   await greeting(app)
   await seek(app,700)
   await pose('close').click()
   await pose('hand:right-open').click()
   await app.click('#poseShow')
   await pose('focus').click()
   const stage=app.locator('#poseStage')
   await app.mouse.move(...await centre(stage))
   await app.mouse.wheel(0,154)
   await start(756,224)
   await click(1.28,pose('hand:right-peace'))
   await solved();await snap(1.64)
  },
  async eyes(){
   await hand()
   await pick('eyes')
   await app.click('#poseShow')
   await pose('focus').click()
   const bar=app.locator('[type=range][data-eye-field=yaw]')
   await bar.fill('16')
   await start(756,224)
   await slider(bar,1.21,2.94,0)
  },
  async orbit(){
   await camera(1)
   await tab('camera',560)
   await app.locator('#cameraImage').waitFor()
   await start()
   const a=await centre(app.locator('[data-handle="move"]'))
   const b=[a[0]+18,a[1]]
   mark(.68,a);mark(.81,a,true);await app.mouse.move(...a);await app.mouse.down()
   await app.mouse.move(...b,{steps:6});mark(1.15,b,true);await snap(1)
   mark(3.35,b,true);await app.mouse.up();mark(3.4,b);await snap(3.4)
  },
  async camera(){
   await camera(1)
   await tab('camera',560)
   await app.locator('#cameraImage').waitFor()
   await start()
   const zoom=app.locator('input[data-lens="Zoom"]').first()
   await slider(zoom,1.1,2.75,36)
   await click(3.48,action('camera:photo'))
   await rest(400);await snap(4.21)
  },
  async green(){
   await camera(1)
   await tab('camera',560)
   await app.locator('#cameraImage').waitFor()
   await start()
   const key=app.locator('[data-lens="GreenScreen"]')
   await click(1.08,key)
   await app.waitForFunction(()=>state.camera.GreenScreen.value)
   await click(3.37,key)
  },
  async side(){
   await camera(1)
   await tab('camera',1088,false)
   await app.locator('nav [data-beside="expressions"]').check()
   await app.evaluate(async()=>{await rpc('sidebar',{value:{...state.config.sidebar,collapsed:true}});await poll()})
   await menu()
   await app.locator('#cameraImage').waitFor()
   await start()
   if(!screen||screen[0]<0)throw Error('Camera preview is out of frame')
   await click(1.4,expression('笑顔'))
   await click(3.04,expression('ウィンク'))
   await app.evaluate(async()=>{await rpc('sidebar',{value:{...state.config.sidebar,beside:[]}});await poll()})
   await camera(0)
  },
  async bloom(){await flower('HandBloom','一輪')},
  async garden(){await flower('Garden','花園')},
  async parameters(){
   demo.deck=false
   await tab('parameters')
   await start()
   await type(.78,app.locator('#filter'),'Face/X',.17)
   await click(2.58,action('param'))
   await app.keyboard.press('Escape')
  },
  async user(){
   await tab('user',544)
   await app.locator('#profile-message').waitFor()
   await start()
   await type(.82,app.locator('#profile-message'),'海辺で撮影中',.2)
   await click(2.74,action('presetAdd'))
  },
  async friends(){
   await tab('friends',536)
   const invite=app.locator('#friends [data-action="cloud:invite"]').first()
   await invite.waitFor();await start()
   mark(1,await centre(app.locator('#notifications [data-action="cloud:join"]')))
   await click(2.3,invite)
  },
  async worlds(){
   await tab('worlds')
   const place=app.locator('#worlds .tile').nth(1)
   await place.waitFor();await start()
   await click(.97,place)
   await click(2.12,action('pick:access:friends'))
   await click(3.63,app.locator('dialog[open] button.primary'))
  },
  async general(){
   await tab('general',540)
   await start();await click(1.4,action('shortcuts'))
   await app.keyboard.press('Escape')
  },
  async appearance(){
   await tab('appearance',504)
   await start()
   await click(1.12,action('appearance:palette:neon'))
   await click(2.54,action('appearance:palette:everforest'))
   await action('appearance:palette:vrcq').click()
  },
  async advanced(){
   await tab('advanced',536)
   await start()
   await click(1.32,action('oscHelp'))
  }
 }
 async function flower(name,label){
  demo.deck=true
  demo.params['Geniro/LastNote/HandBloom']=false
  demo.params['Geniro/LastNote/Garden']=false
  await tab('deck',520,false)
  await app.waitForFunction(()=>state.active.length===4)
  await app.evaluate(()=>go('deck'))
  await rest(200)
  const loc=app.locator(`.card[aria-label="${label}"] button`).last()
  await start()
  await click(.42,loc,async()=>{demo.params['Geniro/LastNote/'+name]=true;await app.evaluate(()=>poll())})
 }
 const errors=[]
 for(const {id} of scenes){
  if(!chapters[id]||only&&!only.includes(id))continue
  folder=work+'/ui/'+id;fs.mkdirSync(folder,{recursive:true})
  events=[];pointer=[];screen=null
  try{
   console.log('Recording '+id)
   await chapters[id]()
   fs.writeFileSync(folder+'/capture.json',JSON.stringify({events,pointer,screen}))
  }catch(e){
   console.error(id,e.message.slice(0,390))
   errors.push(id)
   await app.screenshot({path:folder+'/error.png'})
   await app.mouse.up()
   await app.keyboard.press('Escape')
  }
 }
 await app.close()
 if(errors.length)throw Error('Failed to capture '+errors.join(', '))
}
