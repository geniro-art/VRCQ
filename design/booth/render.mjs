// Render build/booth/VRCQ-thumbnail.png: node design/booth/render.mjs
// Build the preview first: cargo build --locked --example preview
import {spawn} from 'node:child_process'
import {once} from 'node:events'
import fs from 'node:fs'
import {chromium} from 'playwright'

const server=spawn('build/work/cargo/debug/examples/preview',['serve','0'],{stdio:['pipe','pipe','inherit']})
const browser=await chromium.launch({executablePath:process.env.CHROME})
try{
 const [line]=await once(server.stdout,'data')
 const app=await browser.newPage({viewport:{width:504,height:700},deviceScaleFactor:3,colorScheme:'dark',locale:'ja-JP'})
 await app.goto(String(line).match(/http:\/\/\S+/)[0])
 // The Windows UI font is narrower than the fallback here.
 await app.addStyleTag({content:'*{font-family:"Noto Sans JP","Noto Sans CJK JP",sans-serif!important;font-feature-settings:"palt"!important}'})
 let html=fs.readFileSync('design/booth/index.html','utf8').replace('<!--ICON-->',fs.readFileSync('docs/images/icon.svg','utf8'))
 // Leave out the tab bar, and match each crop to its window in index.html.
 for(const [tab,ready,width,ratio] of [['avatar','.input-pad',504,524/568],['camera','#cameraSettings section',560,788/552],['expressions','main',504,228/568]]){
  await app.setViewportSize({width,height:1000})
  await app.locator(`[data-action="go:${tab}"]`).click()
  await app.locator(ready).first().waitFor()
  await app.waitForTimeout(500)
  const y=await app.locator('main').evaluate(main=>main.getBoundingClientRect().top)
  const shot=await app.screenshot({clip:{x:0,y,width,height:width*ratio}})
  html=html.replace(tab+'.png','data:image/png;base64,'+shot.toString('base64'))
 }
 // Reuse the app's own icons. Install and chat have none there.
 const own=await app.evaluate(()=>Object.fromEntries(['avatar','camera','layers','keyboard'].map(name=>[name,icon(name,72)])))
 const draw=d=>`<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="${d}"/></svg>`
 own.install=draw('M4 15v5h16v-5M12 3v13m-5-5 5 5 5-5')
 own.chat=draw('M4 4h16v12h-8l-5 5v-5H4Z')
 html=html.replace(/(<span data-icon="(\w+)">)/g,(_,tag,name)=>tag+own[name])
 const page=await browser.newPage({viewport:{width:1280,height:1280}})
 await page.setContent(html)
 await page.evaluate(()=>document.fonts.ready)
 fs.mkdirSync('build/booth',{recursive:true})
 await page.screenshot({path:'build/booth/VRCQ-thumbnail.png'})
}finally{
 await browser.close()
 server.kill()
}
