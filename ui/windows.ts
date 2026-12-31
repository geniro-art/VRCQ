// Pages in small windows of their own. Such a window runs this same document
// for one page, without the list on the left, and follows the size of its content.
const ownPage=window.vrcqPage??''
if(ownPage){
 tab=ownPage
 document.documentElement.dataset.page=ownPage
}
/** Width of a page's window, and the height of those that fill whatever they get. */
const PAGE_SIZE:Record<string,{width:number;height?:number}>={
 pose:{width:760,height:640},camera:{width:560,height:720},wardrobe:{width:480},worlds:{width:480},friends:{width:420},
 parameters:{width:480},general:{width:480},appearance:{width:480},advanced:{width:520}
}
const TALLEST=720
async function togglePageWindow(page:string){
 const {pageWindows}=state.config,open=!pageWindows.includes(page)
 // The window goes on with the pose made here.
 if(open&&page==='pose'&&tab==='pose')await PoseEditor.handOver()
 return optimistic('config','pageWindows',open?[...pageWindows,page]:pageWindows.filter(name=>name!==page),'pageWindow',{page,open})
}
/** A page is never in two windows. The main one moves on when its page gets its own. */
function leaveWindowedPage(){
 const open=state.config.pageWindows
 if(ownPage||!open.includes(tab))return
 tab=['deck',...AVATAR_PAGES,'avatar','camera','user','friends','worlds','general','appearance','advanced'].find(page=>!open.includes(page))??tab
 $('main').scrollTop=0
}

// The main window cannot get narrower than its page and the list need.
const SINGLE=400,POSE=540
let leastWindow=SIDEBAR.initial+SINGLE,windowTitle=''
function sizeWindow(){
 if(!state.window)return
 if(ownPage){
   const title=pageTitle(ownPage)
   if(title!==windowTitle)rpc('window',{action:'title:'+(windowTitle=title)}).catch(fail)
   return fitWindow()
 }
 // The sidebar keeps its room while it is collapsed, so it can always open again.
 const least=state.config.sidebar.width+(tab==='pose'?POSE:SINGLE)
 if(least===leastWindow)return
 leastWindow=least
 rpc('window',{action:'least:'+least}).catch(fail)
}
// The window follows its content while that loads. Once it is used it only grows,
// so that nothing moves away under the pointer.
let used=false,fitted='',fittedFor='',tall=0
function fitWindow(){
 const about=JSON.stringify([state.avatar,linked(),accountLinked(),lang])
 if(about!==fittedFor){
   fittedFor=about
   used=false
 }
 const main=$('main')
 if(!main)return
 const {width=400,height}=PAGE_SIZE[ownPage]??{}
 const style=getComputedStyle(main),content=$('#content')
 const edges=parseFloat(style.paddingTop)+parseFloat(style.paddingBottom)
 // The page stretches to the window, so measure to the end of its last part.
 const top=content.getBoundingClientRect().top
 const end=Math.max(0,...[...content.children].map(el=>el.getBoundingClientRect().bottom-top))
 const alert=$('#alert').offsetHeight
 const filled=height&&(ownPage==='pose'||linked())
 const needed=filled?height:Math.min(TALLEST,Math.max(120,Math.ceil(end+edges+alert+$('#titlebar').offsetHeight)))
 const size=`${width}:${needed}`
 if(size===fitted||used&&needed<=tall)return
 tall=needed
 fitted=size
 rpc('window',{action:'fit:'+size}).catch(fail)
}
if(ownPage){
 for(const type of ['pointerdown','keydown'])document.addEventListener(type,()=>{used=true},true)
 new ResizeObserver(()=>{if(snapshot&&state.window)fitWindow()}).observe($('#content'))
}
/** Back to the size of the content, after the user chose another. */
async function refitWindow(){
 await rpc('window',{action:'refit'})
 used=false
 fitted=''
 fitWindow()
}
