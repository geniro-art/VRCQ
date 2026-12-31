import assert from 'node:assert/strict'
import type {Page} from 'playwright'

/** Hit the actual edges, including where they overlap the title bar and scrollbar. */
export async function checkWindowEdges(p:Page,commands:string[]){
 const {width:w,height:h}=p.viewportSize()!
 const start=commands.length
 const edges=[
   ['nw',2,2],['n',w/2,2],['ne',w-2,2],['e',w-2,h/2],
   ['se',w-2,h-2],['s',w/2,h-2],['sw',2,h-2],['w',2,h/2]
 ] as const
 for(const [direction,x,y] of edges){
   const cursor=await p.evaluate(([x,y])=>getComputedStyle(document.elementFromPoint(x,y)!).cursor,[x,y] as const)
   assert.equal(cursor,direction+'-resize')
   await p.mouse.click(x,y)
 }
 await p.mouse.click(2,2,{button:'right'})
 await p.evaluate(()=>poll())
 assert.deepEqual(commands.splice(start),edges.map(([direction])=>direction))
 assert.ok(await p.evaluate(()=>!document.elementFromPoint(innerWidth-6,innerHeight/2)?.closest('[data-resize]')))
}
