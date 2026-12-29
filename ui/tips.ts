// The system draws a `title` in its own colors. Show it on a surface of the app
// instead, and take the attribute away meanwhile so that only one appears.
namespace Tips {
 const box=document.createElement('div')
 box.id='tip'
 box.popover='manual'
 box.setAttribute('role','tooltip')
 document.body.append(box)
 let over:Element|undefined,timer=0,text='',named=false,x=0
 const watch=new MutationObserver(()=>{
   if(over?.hasAttribute('title'))take()
 })
 function take(){
   text=over!.getAttribute('title')!
   over!.removeAttribute('title')
   // Some buttons have no other name.
   if(!over!.hasAttribute('aria-label')&&!over!.textContent!.trim()){
     named=true
     over!.setAttribute('aria-label',text)
   }
   watch.takeRecords()
   if(!text)return box.hidePopover()
   box.textContent=text
   place()
 }
 function place(){
   if(!box.matches(':popover-open'))box.showPopover()
   const at=over!.getBoundingClientRect(),{offsetWidth:width,offsetHeight:height}=box
   const middle=at.width>160?x:at.left+at.width/2
   const below=at.bottom+6+height<=innerHeight-4
   box.style.left=Math.max(4,Math.min(middle-width/2,innerWidth-width-4))+'px'
   box.style.top=Math.max(4,below?at.bottom+6:at.top-height-6)+'px'
 }
 function leave(){
   clearTimeout(timer)
   if(!over)return
   watch.disconnect()
   if(box.matches(':popover-open'))box.hidePopover()
   if(text&&!over.hasAttribute('title'))over.setAttribute('title',text)
   if(named)over.removeAttribute('aria-label')
   over=undefined
   text=''
   named=false
 }
 document.addEventListener('pointerover',e=>{
   const target=e.target as Element,found=target.closest('[title]')
   if(over?.contains(target)&&!(found&&over.contains(found)&&found!==over))return
   leave()
   if(!found||e.pointerType==='touch'||e.buttons)return
   over=found
   timer=window.setTimeout(()=>{
     if(!over?.isConnected)return leave()
     if(!over.hasAttribute('title'))return
     take()
     watch.observe(over,{attributes:true,attributeFilter:['title']})
   },400)
 })
 document.addEventListener('pointermove',e=>{x=e.clientX},{passive:true})
 for(const type of ['pointerdown','keydown','wheel'])addEventListener(type,leave,{capture:true,passive:true})
 document.documentElement.addEventListener('pointerleave',leave)
 addEventListener('blur',leave)
}
