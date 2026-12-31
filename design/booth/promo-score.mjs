// Mix the public-domain recordings credited at the end of the trailer.
// Keep the original files in the same local workspace as the video takes.
import {execFileSync} from 'node:child_process'
import {work} from './promo-shots.mjs'

const rate=48000
const index=t=>Math.round(rate*t)*2
const limit=v=>Math.max(0,Math.min(v,1))
function decode(name,filters){
 const raw=execFileSync('ffmpeg',['-v','error','-i',work+'/audio/'+name,
  '-af',filters,'-ac','2','-ar',String(rate),'-f','f32le','-'],{maxBuffer:48*1024*1024})
 return new Float32Array(raw.buffer,raw.byteOffset,raw.byteLength/4)
}

export function score(file,{shots,total,fps,takes,shutter}){
 const end=total/fps
 const music=decode('bright-side-street.m4a','highpass=f=40,equalizer=f=3100:width_type=o:width=1.6:g=-2')
 // WSOS gives a sample-aligned repeat point half a second into the file.
 const loop=index(66.206667),start=index(.5)
 if(music.length<loop+start)throw Error('Incomplete Bright Side Street recording')
 const mix=new Float32Array(index(end))
 const photo=shots.find(s=>s.id==='camera').start/fps+shutter+.12
 const credits=shots.find(s=>s.id==='credits').start/fps
 for(let i=0;i<mix.length;i+=2){
  const t=i/(2*rate)
  const j=i<start?i:start+(i-start)%loop
  const dip=1-.47*limit((t-photo+.19)/.16)*limit((photo+.92-t)/.6)
  const gain=.82*dip*limit(t/.009)*(1-.22*limit((t-credits+.32)/.75))*limit((end-t)/3.1)**1.6
  mix[i]=music[j]*gain
  mix[i+1]=music[j+1]*gain
 }
 const sounds=new Map()
 function play(name,t,level,pan=0){
  if(!sounds.has(name)){
   const sample=name==='shutter'
    ?decode('shutter.mp3','atrim=start=0.127:end=0.62,asetpts=PTS-STARTPTS,highpass=f=120,afade=t=in:d=0.006,afade=t=out:st=0.31:d=0.17')
    :decode(name+'.wav','anull')
   let peak=0
   for(const value of sample)peak=Math.max(peak,Math.abs(value))
   if(!peak)throw Error('Silent effect '+name)
   sounds.set(name,{sample,peak})
  }
  const {sample,peak}=sounds.get(name)
  const offset=index(t),gain=10**(level/20)/peak
  for(let i=0;i<sample.length&&offset+i<mix.length;i+=2){
   mix[offset+i]+=sample[i]*gain*(1-pan)
   mix[offset+i+1]+=sample[i+1]*gain*(1+pan)
  }
 }
 play('drop_002',.23,-12)
 for(const {id,start,frames} of shots){
  const t=start/fps,take=takes[id]
  if(['overview','pose','objects','chat','camera','user','general'].includes(id))play('switch_002',t+.04,-14,.08)
  let number=0
  for(const [kind,at] of take.sounds??[]){
   if(kind==='key'){
    play(number++%2?'tick_001':'click_003',t+at,-13,.12)
    continue
   }
   const drag=take.pointer.some(([frame,,,down])=>down&&frame/fps>at+.22&&frame/fps<at+.4)
   play(drag?'click_005':'select_002',t+at,drag?-10:-11,.11)
   if(drag){
    const up=take.pointer.find(([frame,,,down])=>!down&&frame/fps>at+.1)
    if(up&&up[0]<frames)play('click_003',t+up[0]/fps,-14,.1)
   }
  }
  if(id==='chat')play('drop_003',t+3.12,-9,-.17)
  if(id==='friends')play('confirmation_001',t+2.19,-16,.07)
  if(id==='end')play('drop_002',t+.13,-14)
 }
 play('shutter',photo-.014,-5)
 play('confirmation_001',credits+.18,-14)
 execFileSync('ffmpeg',['-v','error','-y','-f','f32le','-ar',String(rate),'-ac','2','-i','-','-c:a','pcm_f32le',file],{input:mix})
}
