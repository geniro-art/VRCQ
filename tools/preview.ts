import {chromium,type Browser} from 'playwright'
import {spawn} from 'node:child_process'
import {once} from 'node:events'
import {resolve} from 'node:path'
import assert from 'node:assert/strict'

/** Runs the UI simulator on a free port with a browser, then closes both. */
export async function withPreview(bin:string,run:(browser:Browser,url:string)=>Promise<void>,options:{cwd?:string;env?:NodeJS.ProcessEnv}={}){
 const browser=await chromium.launch({executablePath:process.env.CHROME})
 try{
   const server=spawn(resolve(bin),['serve','0'],{...options,stdio:['ignore','pipe','inherit']})
   const closed=once(server,'close')
   try{
     const [line]=await Promise.race([once(server.stdout,'data'),closed])
     const url=String(line).match(/http:\/\/127\.0\.0\.1:\d+\//)?.[0]
     assert.ok(url,'preview did not announce a URL')
     await run(browser,url)
   }finally{
     server.kill()
     await closed
   }
 }finally{await browser.close()}
}
