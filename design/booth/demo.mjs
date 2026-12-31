// Use a disposable profile in the simulator for both the PNGs and the video.
export const preview='build/work/cargo/debug/examples/preview'
export const requirement='機能の利用には VRCQ for Unity が必要です'

export async function openApp(browser,url,width,height,scale){
 const app=await browser.newPage({viewport:{width,height},deviceScaleFactor:scale,colorScheme:'dark',locale:'ja-JP',reducedMotion:'reduce'})
 await app.context().route('**/watch/**',route=>route.fulfill({status:204}))
 await app.goto(url)
 await app.waitForFunction(()=>typeof state!=='undefined'&&state?.connected)
 await app.addStyleTag({content:'*{font-family:"Noto Sans JP","Noto Sans CJK JP",sans-serif!important;font-feature-settings:"palt"!important}'})
 await app.evaluate(async()=>{
  for(const [key,value] of Object.entries({theme:'dark',palette:'vrcq',accent:'#ff9826',style:'default',effects:'liquid-glass'}))
   await rpc('appearance',{key,value})
  await poll()
  await document.fonts.ready
 })
 return app
}

// A three-second greeting. Import through the same file picker as a user's own clip.
export async function greeting(app){
 await app.locator('[data-action="go:pose"]').click()
 await app.locator('#poseFields input').first().waitFor()
 const clip=await app.evaluate(async()=>{
  await rpc('poseHidden',{value:['held','view','walk']})
  await poll()
  const {frame:rest}=await rpc('posePreview',{preset:'rest'})
  const lift={...rest,rightArm:[32,9,-86],rightElbow:[22,13,0],rightHand:[-3,-8,0],
   rightFingers:[0,0,0],rightGrip:[0,0,58],head:[0,-5,8],chest:[0,0,3]}
  const wave={...lift,rightElbow:[57,18,0],rightHand:[-2,8,0]}
  const peace={...lift,rightFingers:[85,0,0],rightGrip:[100,100,100]}
  const keys=[[0,rest],[700,lift],[1000,wave],[1300,lift],[1600,wave],[1950,peace],[2350,peace],[3000,rest]]
  return {version:1,frame:rest,duration_ms:3000,keys:keys.map(([at_ms,frame])=>({at_ms,frame}))}
 })
 await app.setInputFiles('#poseFile',{name:'ごあいさつ.pose.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(clip))})
 await app.locator('#poseTrack').waitFor()
 await app.locator('#poseJoint').click()
 await app.locator('[data-pick="rightHand"]').click()
 await seek(app,1000)
 await app.locator('[data-action="pose:fit"]').click()
 await app.mouse.move(0,0)
}

export async function seek(app,ms){
 await app.locator('#poseTime').evaluate((el,ms)=>{
  el.value=String(ms)
  el.dispatchEvent(new Event('input',{bubbles:true}))
 },ms)
 await app.locator('#poseStage[aria-busy=true]').waitFor({state:'hidden'})
}

// The controls of lastnote as a sample gimmick.
export const gimmick={params:{'Geniro/LastNote/HandBloom':true,LastnoteBloomMouseDown:false,'Geniro/LastNote/Garden':true,'Geniro/LastNote/PetalRain':false},controls:[
 {label:'一輪',kind:'toggle',key:'F8',name:'Geniro/LastNote/HandBloom'},{label:'花をつかむ',kind:'hold',key:'MouseLeft',name:'LastnoteBloomMouseDown'},
 {label:'花園',kind:'toggle',key:'F9',name:'Geniro/LastNote/Garden'},{label:'花の雨',kind:'toggle',key:'F10',name:'Geniro/LastNote/PetalRain'}
].map(({name,...control})=>({...control,address:'/avatar/parameters/'+name}))}
