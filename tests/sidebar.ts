import type {Page} from 'playwright'

/** The compact layouts are measured with the list collapsed by hand. */
export function collapseWhenNarrow(page:Page){
 const resize=page.setViewportSize.bind(page)
 const collapse=(on:boolean)=>page.evaluate(async on=>{
   if(typeof state==='undefined'||!state||state.config.sidebar.collapsed===on)return
   await rpc('sidebar',{value:{...state.config.sidebar,collapsed:on}})
   await poll()
 },on)
 page.setViewportSize=async size=>{
   await resize(size)
   await collapse(size.width<760)
   await page.waitForFunction(on=>!state||$('header').hasAttribute('data-collapsed')===on,size.width<760)
 }
 return {resize,collapse}
}
