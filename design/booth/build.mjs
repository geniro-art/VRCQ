// Both targets use the same footage. Keep review files out of the upload folders.
import fs from 'node:fs'
import {execFileSync} from 'node:child_process'
import {parseArgs} from 'node:util'
import {chromium} from 'playwright'
import {buildPages} from './pages.mjs'
import {renderPromo} from './promo.mjs'
import {thumbnail} from './thumbnail.mjs'
import {uploadText} from './youtube.mjs'

const [task,...args]=process.argv.slice(2)
if(!['booth','youtube','promo'].includes(task))throw Error('Choose booth, youtube or promo')
const flag={type:'boolean'}
const options={resume:flag,music:flag,stills:{type:'string'}}
if(task!=='promo')options.thumbnail=flag
if(task==='booth')Object.assign(options,{images:flag,installer:flag})
const {positionals,values}=parseArgs({args,options,allowPositionals:task==='booth'})
if(positionals.length+Object.keys(values).length>1)throw Error('Choose one option or a list of page numbers such as 2,4')

const [numbers]=positionals
const youtube=task==='youtube'
const folder=youtube?'build/youtube':'build/booth'
const movie=folder+(youtube?'/VRCQ-YouTube.mp4':'/VRCQ-promo.mp4')
const imagesOnly=values.images||values.thumbnail||numbers!==undefined
const video=!imagesOnly&&!values.installer
if(task==='booth'&&!values.music&&values.stills===undefined){
 if(!imagesOnly)execFileSync('python3',['tools/booth.py'],{stdio:'inherit'})
 if(!values.installer)await buildPages(folder,values.thumbnail?'1':numbers)
 fs.copyFileSync('design/booth/description.txt',folder+'/description.txt')
}
if(youtube||video){
 const browser=values.music?null:await chromium.launch({executablePath:process.env.CHROME})
 try{
  if(video)await renderPromo(browser,movie,{...values,youtube})
  if(youtube&&values.stills===undefined){
   if(!values.music)await thumbnail(browser,folder)
   uploadText(folder)
  }
 }finally{await browser?.close()}
}
if(values.stills===undefined)console.log(folder+'/')
