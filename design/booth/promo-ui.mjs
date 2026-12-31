import fs from 'node:fs'
import {fps,shots,work} from './promo-shots.mjs'

// The Spout feed and VRCQ window are stamped separately on the same PC.
function sequence(dir,start,frames){
 const stamps=fs.readdirSync(dir).filter(name=>/^\d+\.jpg$/.test(name)).map(name=>parseInt(name,10)).sort((a,b)=>a-b)
 let i=0
 return Array.from({length:frames},(_,frame)=>{
  const at=start+1000*frame/fps
  while(i+1<stamps.length&&Math.abs(stamps[i+1]-at)<Math.abs(stamps[i]-at))i++
  if(!stamps.length||Math.abs(stamps[i]-at)>100)throw Error(`Missing footage in ${dir} at frame ${frame}`)
  return stamps[i]+'.jpg'
 })
}

// The offline demo captures a fresh frame at each change of state.
function examples(take,dir,events,frames,details){
 if(events?.[0]!==0||events.some((ms,i)=>!Number.isInteger(ms)||(i&&ms<=events[i-1])||ms*fps>=frames*1000||!fs.existsSync(dir+'/'+ms+'.jpg')))
  throw Error('Missing example capture in '+dir)
 take.ui=Array.from({length:frames},(_,frame)=>events.findLast(ms=>ms*fps<=1000*frame)+'.jpg')
 if(!details)return
 take.details={}
 for(const [index,label,x,y,w,h] of details){
  if(events[index]==null||x<0||y<0||w<=0||h<=0||x+w>take.width||y+h>take.height)
   throw Error('Invalid detail for event '+index+' in '+dir)
 }
 // Use the same key for both views, even if a click has a delayed response.
 for(const [index,ms] of events.entries()){
  const detail=details.findLast(([first])=>first<=index)
  if(!detail)throw Error('Missing initial detail in '+dir)
  take.details[ms+'.jpg']=detail.slice(1)
 }
}

// In the 30 fps Unity take the stem first appears at frame 10.
// Line it up with the frame immediately after 「一輪」 changes to ON.
function bloom(dir,ui){
 const on=ui.findIndex(image=>image!==ui[0])
 if(on<0)throw Error('Missing lastnote ON in '+dir)
 return ui.map((_,frame)=>{
  const name=Math.max(0,frame-(on+1)+10)+'.jpg'
  if(!fs.existsSync(dir+'/'+name))throw Error('Missing Unity frame '+dir+'/'+name)
  return name
 })
}

export function readTakes(){
 const takes={}
 for(const {id,world,frames,window,example,unity} of shots){
  const dir=work+'/takes/'+(world??id)
  const {start,width,height,events,clip=[],pointer=[],sounds=[]}=JSON.parse(fs.readFileSync(dir+'/take.json','utf8'))
  const take=takes[id]={}
  if(!example&&!unity){
   if(!Number.isSafeInteger(start))throw Error('Invalid start timestamp in '+dir)
   take.world=sequence(dir+'/world',start,frames)
  }
  if(!window)continue
  // Pointer positions and the crop are in CSS pixels, independent of display scaling.
  const [x=0,y=0,w=width-x,h=height-y]=clip
  if(!(x>=0&&y>=0&&w>0&&h>0&&x+w<=width&&y+h<=height))throw Error('Invalid crop in '+dir)
  take.bounds=[x/width,y/height,w/width,h/height]
  take.width=w
  take.height=h
  if(example||unity)examples(take,dir+'/ui',events,frames,example)
  else take.ui=sequence(dir+'/ui',start,frames)
  if(unity)take.world=bloom(dir+'/world',take.ui)
  if(id==='wardrobe')take.reloadAt=events[3]/1000
  take.pointer=pointer.map(([ms,u,v,down])=>[ms*fps/1000,u-x,v-y,down])
  take.sounds=sounds.filter(([,ms])=>ms>=0&&ms*fps<frames*1000).map(([kind,ms])=>[kind,ms/1000])
 }
 return takes
}
