// Render the paired live takes. No VRChat or VRCQ connection is needed in the edit.
import fs from 'node:fs'
import {dirname} from 'node:path'
import {spawn,execFileSync} from 'node:child_process'
import {once} from 'node:events'
import {readTakes} from './promo-ui.mjs'
import {score} from './promo-score.mjs'
import {shots,total,fps,work} from './promo-shots.mjs'

const photo='takes/camera/photo.png'
function footage(){
 const takes=readTakes()
 if(!fs.existsSync(work+'/'+photo))throw Error('Missing VRChat photo: '+photo)
 const clicks=takes.camera.sounds.filter(([kind])=>kind==='click')
 const zoomStart=clicks.at(-2)?.[1],shutter=clicks.at(-1)?.[1]
 const zoomEnd=takes.camera.pointer.find(([f,,,down])=>!down&&f>zoomStart*fps)?.[0]/fps
 if(!(zoomStart<zoomEnd&&zoomEnd<shutter))throw Error('Include the zoom drag and shutter click in the camera take')
 return {shots,total,fps,takes,photo,shutter,zoomStart,zoomEnd}
}

const logo='data:image/svg+xml;base64,'+fs.readFileSync('docs/images/icon.svg','base64')

async function open(browser,data){
 const page=await browser.newPage()
 page.on('pageerror',e=>console.error(e.message))
 await page.route('http://promo.test/**',route=>{
  const path=new URL(route.request().url()).pathname
  if(path==='/')return route.fulfill({contentType:'text/html',body:'<!doctype html>'})
  if(path!=='/'+photo&&!/^\/takes\/[a-z]+\/(world|ui)\/\d+\.jpg$/.test(path))return route.abort()
  return route.fulfill({path:work+path})
 })
 await page.goto('http://promo.test/')
 await page.addScriptTag({path:'design/booth/promo-page.js'})
 await page.evaluate(async([data,logo])=>{
  globalThis.DATA=data
  data.mark=await picture(logo)
  await document.fonts.load('900 60px "Noto Sans CJK JP"')
 },[data,logo])
 return page
}
async function frame(page,n){
 if(!Number.isInteger(n)||n<0||n>=total)throw Error('Invalid frame '+n)
 return Buffer.from(await page.evaluate(n=>draw(n),n),'base64')
}

async function part(page,{start,end,file},videoOptions){
 const temp=work+'/'+file+'.partial.mp4'
 const job=spawn('ffmpeg',['-loglevel','error','-y','-f','image2pipe','-c:v','mjpeg','-framerate',String(fps),'-i','pipe:0',
  '-vf','scale=in_color_matrix=bt601:out_color_matrix=bt709:out_range=tv,format=yuv420p','-c:v','libx264','-preset','medium','-threads','3',...videoOptions,
  '-color_primaries','bt709','-color_trc','bt709','-colorspace','bt709',temp],{stdio:['pipe','ignore','inherit']})
 const done=once(job,'close')
 try{
  for(let n=start;n<end;n++){
   if(!job.stdin.write(await frame(page,n)))await once(job.stdin,'drain')
  }
  job.stdin.end()
  if((await done)[0])throw Error('FFmpeg failed at frame '+start)
  fs.renameSync(temp,work+'/'+file)
  console.log('Rendered',file)
 }finally{
  if(job.exitCode===null)job.kill()
 }
}

// Only complete segments get their final name. Use --resume for an unchanged, interrupted edit.
async function render(browser,data,chunks,resume,youtube){
 const jobs=4
 const videoOptions=youtube
  ?['-profile:v','high','-crf','16','-g',String(fps/2),'-bf','2','-x264-params','open-gop=0:scenecut=0:b-adapt=0']
  :['-crf','17','-g','60']
 const queue=chunks.filter(({file})=>!resume||!fs.existsSync(work+'/'+file))
 async function worker(){
  const page=await open(browser,data)
  try{
   while(queue.length)await part(page,queue.shift(),videoOptions)
  }finally{await page.close()}
 }
 await Promise.all(Array.from({length:Math.min(queue.length,jobs)},worker))
}

function writeChapters(path){
 const chapters=shots.filter((s,i)=>!s.page||s.page!==shots[i-1]?.page)
 const markers=chapters.map((s,i)=>{
  const end=chapters[i+1]?.start??total
  const name=s.page||(s.id==='credits'?'クレジット':'VRCQ')
  return ['[CHAPTER]','TIMEBASE=1/'+fps,'START='+s.start,'END='+end,'title='+(s.parent?s.parent+' / ':'')+name].join('\n')
 })
 fs.writeFileSync(path,';FFMETADATA1\n'+markers.join('\n')+'\n')
}

export async function renderPromo(browser,output,{youtube,resume,music,stills}){
 const data=footage()
 if(stills!==undefined){
  if(!/^\d+(,\d+)*$/.test(stills))throw Error('Expected frame numbers such as --stills=60,900')
  const page=await open(browser,data)
  fs.mkdirSync(work+'/stills',{recursive:true})
  for(const n of stills.split(',').map(Number)){
   fs.writeFileSync(`${work}/stills/${String(n).padStart(4,'0')}.jpg`,await frame(page,n))
  }
  return
 }
 const parts=youtube?'youtube-parts':'parts',size=5*fps
 const chunks=Array.from({length:Math.ceil(total/size)},(_,i)=>{
  const start=i*size,end=Math.min(total,start+size)
  return {start,end,file:`${parts}/${start}-${end}.mp4`}
 })
 fs.mkdirSync(work+'/'+parts,{recursive:true})
 if(!music)await render(browser,data,chunks,resume,youtube)
 // Keep complete video segments for --resume and --music. Each mux owns its scratch files.
 const stage=fs.mkdtempSync(work+'/mux-')
 try{
  const mix=stage+'/audio.wav',list=stage+'/parts.txt',temp=stage+'/movie.mp4'
  const chapters=stage+'/chapters.txt'
  if(!youtube)writeChapters(chapters)
  score(mix,data)
  fs.writeFileSync(list,chunks.map(({file})=>`file '../${file}'\n`).join(''))
  fs.mkdirSync(dirname(output),{recursive:true})
  // The upload has no chapter track or edit list. Drop the negative-time AAC
  // priming packet so the first audio sample stays aligned with frame zero.
  const mux=youtube
   ?['-map_chapters','-1','-b:a','384k','-bsf:a','noise=drop=lt(pts\\,0)','-movflags','+faststart+negative_cts_offsets','-use_editlist','0','-avoid_negative_ts','disabled']
   :['-map_chapters','2','-b:a','256k','-movflags','+faststart']
  execFileSync('ffmpeg',['-loglevel','error','-y','-f','concat','-safe','0','-i',list,'-i',mix,...(youtube?[]:['-i',chapters]),
   '-map','0:v','-map','1:a','-c:v','copy','-af','loudnorm=I=-15:TP=-1.5:LRA=9','-ar','48000','-c:a','aac',...mux,
   '-metadata','title=VRCQ 機能紹介',temp])
  fs.renameSync(temp,output)
 }finally{
  fs.rmSync(stage,{recursive:true,force:true})
 }
 console.log(output)
}
