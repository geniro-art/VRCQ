// Use the same source frames as the trailer. The viewport is in camera pixels
// or, for app captures, CSS pixels before display scaling.
import fs from 'node:fs'
import {readTakes} from './promo-ui.mjs'
import {work} from './promo-shots.mjs'

let takes
export function still(id,n,rect,view,channel='world'){
 takes??=readTakes()
 const take=takes[id],file=take[channel][n]
 if(!file)throw Error('Missing '+id+' '+channel+' frame '+n)
 const src='data:image/jpeg;base64,'+fs.readFileSync(work+'/takes/'+id+'/'+channel+'/'+file,'base64')
 const [x,y,w,h]=rect
 const ui=channel==='ui'
 const [width,height]=ui?[take.width,take.height]:[1920,1080]
 const [l,t,sx,sy]=ui?take.bounds:[0,0,1,1]
 const grade=ui||id==='deck'?'':' style="filter:contrast(1.14) saturate(1.28) brightness(1.04)"'
 return `<svg x="${x}" y="${y}" width="${w}" height="${h}" viewBox="${(view??[0,0,width,height]).join(' ')}" preserveAspectRatio="xMidYMid slice" overflow="hidden">
  <image href="${src}" x="${-l*width/sx}" y="${-t*height/sy}" width="${width/sx}" height="${height/sy}" preserveAspectRatio="none"${grade}/></svg>`
}
export const mark=(x,y,size)=>`<g transform="translate(${x} ${y}) scale(${size/64})">${fs.readFileSync('docs/images/icon.svg','utf8').replace(/<\/?svg[^>]*>/g,'')}</g>`
