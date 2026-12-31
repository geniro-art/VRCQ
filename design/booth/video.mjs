// mise run booth:scene <photo project>, then mise run booth:video
import fs from 'node:fs'
import {spawn} from 'node:child_process'
import {once} from 'node:events'
import {withPreview} from '../../tools/preview.ts'
import {preview} from './demo.mjs'
import {record,work} from './record.mjs'
import {artwork} from './film-art.mjs'
import {scenes,fps} from './scenes.mjs'

const lastnote=process.env.LASTNOTE_MOVIE??'../lastnote/local/promo/lastnote_Lapwing_silent.mp4'
const output='build/booth/VRCQ-demo.mp4'
const files=work+'/clips'
const rate=['-framerate',String(fps)]
const codec=['-c:v','libx264','-preset','veryfast','-crf','16','-pix_fmt','yuv420p',
 '-color_primaries','bt709','-color_trc','bt709','-colorspace','bt709']
async function ffmpeg(args,images){
 const job=spawn('ffmpeg',['-loglevel','error','-y',...args],{stdio:['pipe','ignore','inherit']})
 const done=once(job,'close')
 // A broken pipe is reported by the encoder exit status, with its own error.
 job.stdin.on('error',()=>{})
 if(images)for(const data of images){
  if(job.stdin.destroyed)break
  if(!job.stdin.write(data))await once(job.stdin,'drain')
 }
 job.stdin.end()
 const [code]=await done
 if(code)throw Error('FFmpeg failed with code '+code)
}

// Use the captured state until the next change. The pointer still moves at
// the output frame rate even when there is nothing new to paint in the UI.
function* panelFrames(id,events,frames){
 let next=0,buffer
 for(let n=0;n<frames;n++){
  while(next<events.length&&events[next][0]<=n){
   buffer=fs.readFileSync(work+'/ui/'+id+'/'+events[next][1])
   next++
  }
  yield buffer
 }
}
function cursor(points){
 const trail=[[0,410,520,false]]
 for(const point of points){
  const [n,x,y,down]=trail.at(-1)
  if(point[0]-n>18)trail.push([point[0]-17,x,y,down])
  trail.push(point)
 }
 // Piecewise linear interpolation through actual recorded screen coordinates.
 function position(axis){
  let value=String(trail[0][axis]-41)
  for(let i=1;i<trail.length;i++){
   const a=trail[i-1],b=trail[i],diff=b[axis]-a[axis]
   if(diff)value+=`+(${diff})*clip((n-1-${a[0]})/${Math.max(1,b[0]-a[0])},0,1)`
  }
  return value
 }
 const pressed=[]
 for(let i=1;i<trail.length;i++)if(trail[i][3]&&!trail[i-1][3]){
  const up=trail.slice(i+1).find(p=>!p[3])
  pressed.push(`between(n,${trail[i][0]+1},${(up?.[0]??trail[i][0]+6)+1})`)
 }
 return {at:`x='${position(1)}':y='${position(2)}'`,down:pressed.join('+')||'0'}
}

async function sceneVideo({id,frames}){
 const card=id==='intro'||id==='end',flowers=id==='bloom'||id==='garden'
 const {events,pointer,screen}=card?{}:JSON.parse(fs.readFileSync(work+'/ui/'+id+'/capture.json'))
 const art=name=>work+'/art/'+name
 const args=flowers?['-ss',id==='bloom'?'0':'8','-i',lastnote]:[...rate,'-i',work+'/world/'+id+'-%04d.jpg']
 if(card)args.push('-loop','1',...rate,'-i',art(id+'-panel.jpg'))
 else args.push(...rate,'-f','image2pipe','-c:v','mjpeg','-i','pipe:0')
 args.push('-i',art(id+'.png'))
 const graph=[
  `[0:v]crop=1200:1080,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setsar=1${screen?',split[scene][feed]':'[scene]'}`,
  '[1:v]scale=720:1080:flags=lanczos:out_color_matrix=bt709:out_range=tv,setsar=1,format=yuv420p[app]'
 ]
 let left='scene',right='app'
 if(screen){
  // The preview window receives the same camera shot as the large panel.
  const [x,y,w,h]=screen
  graph.push(`[feed]crop=1200:676:0:112,scale=${w+4}:${h+4}[monitor]`,
   `[app][monitor]overlay=${x-2}:${y-2}[live]`)
  right='live'
 }
 graph.push('[scene][2:v]overlay=0:0[caption]')
 left='caption'
 if(!card){
  args.push('-i',art('pointer.png'),'-i',art('pressed.png'))
  const {at,down}=cursor(pointer)
  graph.push(`[${right}][3:v]overlay=${at}:enable='not(${down})'[hover]`,
   `[hover][4:v]overlay=${at}:enable='${down}'[pointed]`)
  right='pointed'
 }
 const message={chat:['message',2.84],afk:['away',1.04],worlds:['invite',3.72]}[id]
 if(message){
  args.push('-i',art(message[0]+'.png'))
  graph.push(`[${left}][5:v]overlay=0:0:enable='gte(t,${message[1]})'[message]`)
  left='message'
 }
 if(id==='camera'){
  graph.push(`[${left}]drawbox=w=iw:h=ih:color=white@0.72:t=fill:enable='between(t,3.48,3.56)'[flash]`)
  left='flash'
 }
 graph.push(`[${left}][${right}]hstack=shortest=1[video]`)
 await ffmpeg([...args,'-filter_complex',graph.join(';'),'-map','[video]','-frames:v',String(frames),'-an',...codec,files+'/'+id+'.mp4'],
  card?null:panelFrames(id,events,frames))
}
async function assemble(){
 let start=0
 const chapters=[';FFMETADATA1','title=VRCQ 機能紹介']
 for(const {id,frames,section} of scenes){
  const name=({intro:'VRCQ',end:'はじめかた',afk:'AFK',chat:'マイクとチャット',bloom:'専用ギミック・一輪',garden:'専用ギミック・花園'})[id]||section
  chapters.push('[CHAPTER]','TIMEBASE=1/'+fps,'START='+start,'END='+(start+frames),'title='+name)
  start+=frames
 }
 fs.writeFileSync(files+'/chapters.txt',chapters.join('\n')+'\n')
 fs.writeFileSync(files+'/list.txt',scenes.map(({id})=>"file '"+id+".mp4'").join('\n')+'\n')
 const temp=files+'/complete.mp4'
 await ffmpeg(['-f','concat','-safe','0','-i',files+'/list.txt','-i',files+'/chapters.txt','-map','0:v','-map_metadata','1',
   '-map_chapters','1','-an','-c:v','copy','-movflags','+faststart',temp])
 fs.mkdirSync('build/booth',{recursive:true})
 fs.renameSync(temp,output)
 console.log(output)
}

fs.mkdirSync(files,{recursive:true})
if(!fs.existsSync(lastnote))throw Error('Set LASTNOTE_MOVIE to the silent 28-second lastnote demo')
if(!fs.existsSync(work+'/world/end-0149.jpg'))throw Error('Run mise run booth:scene <photo project> first')
const cached=process.argv.includes('--reuse-ui')
const selected=process.argv.find(v=>v.startsWith('--only='))?.slice(7).split(',')
await withPreview(preview,async(browser,url)=>{
 if(!cached)await record(browser,url,selected)
 await artwork(browser)
})
for(const scene of scenes){
 if(selected&&!selected.includes(scene.id))continue
 console.log('Encoding '+scene.id)
 await sceneVideo(scene)
}
if(scenes.every(({id})=>fs.existsSync(files+'/'+id+'.mp4')))await assemble()
