// The page list on the left. It collapses to icons, and its edge sets the width.
interface NavItem {label:string;icon:SymbolName;pages?:Record<string,{label:string;icon:SymbolName}>}
const SIDEBAR={min:140,max:320,initial:168,rail:48}
let sidebarDrag:number|null=null, navSignature=''
// Only the user collapses or expands the list, at any window size.
const sidebarClosed=()=>state.config.sidebar.collapsed
const sidebarWidth=()=>sidebarDrag??state.config.sidebar.width

function navItems():Record<string,NavItem>{
 const names=pageNames()
 return {
   avatars:{label:names.avatars,icon:'avatar',pages:{
     avatar:{label:names.avatar,icon:'chat'},vr:{label:names.vr,icon:'headset'},pose:{label:names.pose,icon:'pose'},wardrobe:{label:names.wardrobe,icon:'shirt'},
     expressions:{label:names.expressions,icon:'smile'},shapeKeys:{label:names.shapeKeys,icon:'box'},deck:{label:names.deck,icon:'bolt'},
     parameters:{label:names.parameters,icon:'sliders'}
   }},
   camera:{label:names.camera,icon:'camera'},
   user:{label:names.user,icon:'user'},
   friends:{label:names.friends,icon:'heart'},
   worlds:{label:names.worlds,icon:'globe'},
   settings:{label:names.settings,icon:'gear',pages:{
     general:{label:t('一般','General'),icon:'windows'},appearance:{label:t('外観','Appearance'),icon:'palette'},
     advanced:{label:t('詳細設定','Advanced'),icon:'dial'}
   }}
 }
}
const AVATAR_PAGES=['avatar','vr','pose','wardrobe','expressions','shapeKeys','deck','parameters']
const parentPage=(page:string)=>isSettings(page)?'settings':AVATAR_PAGES.includes(page)?'avatars':page
function navRow(page:string,label:string,symbol:SymbolName,on:boolean,extra=''){
 return btn('go:'+page,icon(symbol,16)+`<span class="nav-label"><span>${label}</span></span>`+(page==='friends'?'<span class="count" hidden></span>':''),
   '',`title="${label}" `+(on?'aria-current="page"':'')+extra)
}
/** The page itself is a button, so its tick box sits beside it. */
function besideBox(page:string,label:string){
 const name=t('{0} を横に並べる','Show {0} beside',label)
 return `<input type="checkbox" data-beside="${page}" aria-label="${name}" title="${name}">`
}
const pageTitle=(page:string)=>{
 const items=navItems()
 return Object.values(items).map(item=>item.pages?.[page]?.label).find(Boolean)??items[page]?.label??pageNames()[page]
}
const isFolded=(key:string)=>state.config.sidebar.folded.includes(key)
// The title of a panel closes and opens it. The panel carries `data-fold`.
const foldTitle=(id:string,label:string,after='',attributes='')=>
 `<h3 data-fold-head ${attributes}>${btn('fold:'+id,icon('down',13)+`<span>${label}</span>`,'ghost fold','aria-expanded="true"')}${after}</h3>`
function paintFolds(){
 document.querySelectorAll<HTMLElement>('[data-fold]').forEach(panel=>{
   const id=panel.dataset.fold!,closed=isFolded(id)
   panel.toggleAttribute('data-folded',closed)
   panel.querySelector(`[data-action="fold:${id}"]`)?.setAttribute('aria-expanded',String(!closed))
 })
}
function navigation(){
 const current=parentPage(tab)
 const rows=Object.entries(navItems()).map(([key,{label,icon:symbol,pages}])=>{
   if(!pages)return `<div class="nav-row">${navRow(key,label,symbol,key===current)}${besideBox(key,label)}</div>`
   // Only the arrow opens and closes a branch. Changing pages never does.
   const open=!isFolded(key),name=open?t('{0}を閉じる','Collapse {0}',label):t('{0}を開く','Expand {0}',label)
   return `<div class="nav-row">${navRow(key,label,symbol,key===current,open?' data-open':'')}${
     btn('branch:'+key,icon(open?'down':'chevron',14),'nav-fold',`aria-expanded="${open}" aria-label="${name}" title="${name}"`)}</div>`+
     (open?`<div class="nav-pages" role="group" aria-label="${label}">${
       Object.entries(pages).map(([page,item])=>navRow(page,item.label,item.icon,page===tab)+besideBox(page,item.label)).join('')}</div>`:'')
 })
 return rows.join('')
}
function renderSidebar(){
 const bar=$('header'),closed=sidebarClosed(),width=sidebarWidth()
 bar.toggleAttribute('data-collapsed',closed)
 document.documentElement.style.setProperty('--sidebar',width+'px')
 const edge=$('#sidebar-edge')
 edge.hidden=closed
 edge.setAttribute('aria-valuenow',String(width))
 const key=JSON.stringify([tab,lang,closed,state.config.sidebar.folded])
 if(key!==navSignature)buildNavigation(key,closed)
 for(const box of bar.querySelectorAll<HTMLInputElement>('[data-beside]'))box.checked=state.config.sidebar.beside.includes(box.dataset.beside!)
}
/** A name too long for the list gets narrower letters instead of an ellipsis. */
function fitLabels(){
 const texts=[...document.querySelectorAll<HTMLElement>('nav .nav-label>span')]
 const sizes=texts.map(el=>[el.offsetWidth,el.parentElement!.clientWidth] as const)
 texts.forEach((el,i)=>{
   const [text,room]=sizes[i]!,scale=sidebarClosed()||text<=room?1:Math.max(.6,(room-.5)/text)
   el.style.transform=scale<1?`scaleX(${scale})`:''
   el.style.marginRight=scale<1?(scale-1)*text+'px':''
 })
}
new ResizeObserver(()=>{if(snapshot)fitLabels()}).observe($('nav'))
function buildNavigation(key:string,closed:boolean){
 navSignature=key
 const edge=$('#sidebar-edge')
 const active=document.activeElement?.closest<HTMLElement>('nav [data-action],nav [data-beside]')?.dataset
 const focused=active&&(active.beside?`[data-beside="${active.beside}"]`:`[data-action="${active.action}"]`)
 const nav=$('nav')
 nav.innerHTML=navigation()
 nav.style.setProperty('--parents',String(nav.querySelectorAll('.nav-row').length))
 nav.style.setProperty('--rows',String(nav.querySelectorAll('[data-action^="go:"]').length))
 fitLabels()
 // Not a page: it opens a small panel above itself.
 $('#connect').innerHTML=navRow('vrchat',t('接続','Connect'),'plug',false,'popovertarget="linkPanel"')
 if(focused)$('nav '+focused)?.focus()
 const button=$('[data-action="sidebar"]'),name=closed?t('サイドバーを開く','Expand sidebar'):t('サイドバーを閉じる','Collapse sidebar')
 button.innerHTML=icon('panel',18)
 button.title=name
 button.setAttribute('aria-label',name)
 button.setAttribute('aria-expanded',String(!closed))
 edge.setAttribute('aria-label',t('サイドバーの幅','Sidebar width'))
}
function saveSidebar(value:Preferences['sidebar']){
 return optimistic('config','sidebar',value,'sidebar',{value})
}
function toggleSidebar(){
 return saveSidebar({...state.config.sidebar,collapsed:!state.config.sidebar.collapsed})
}
function toggleBranch(key:string){
 const {sidebar}=state.config
 return saveSidebar({...sidebar,folded:isFolded(key)?sidebar.folded.filter(name=>name!==key):[...sidebar.folded,key]})
}
const clampSidebar=(x:number)=>Math.round(Math.min(SIDEBAR.max,Math.max(SIDEBAR.min,x)))
const sidebarEdge=$('#sidebar-edge')
sidebarEdge.onpointerdown=e=>{
 if(e.button!==0||!e.isPrimary)return
 e.preventDefault()
 sidebarEdge.setPointerCapture(e.pointerId)
 const start=e.clientX-sidebarWidth()
 let folded=false
 sidebarEdge.onpointermove=move=>{
   const x=move.clientX-start
   // Pulled well past the narrowest width, the list folds on release.
   folded=x<SIDEBAR.min/2
   sidebarDrag=clampSidebar(x)
   render()
 }
 sidebarEdge.onlostpointercapture=()=>{
   sidebarEdge.onpointermove=sidebarEdge.onlostpointercapture=null
   const width=sidebarDrag
   sidebarDrag=null
   if(width===null)return
   saveSidebar(folded?{...state.config.sidebar,collapsed:true}:{...state.config.sidebar,collapsed:false,width}).catch(fail)
 }
}
sidebarEdge.ondblclick=()=>saveSidebar({...state.config.sidebar,collapsed:false,width:SIDEBAR.initial}).catch(fail)
sidebarEdge.onkeydown=e=>{
 const step={ArrowLeft:-12,ArrowRight:12}[e.key]
 if(!step)return
 e.preventDefault()
 saveSidebar({...state.config.sidebar,collapsed:false,width:clampSidebar(sidebarWidth()+step)}).catch(fail)
}

// Dragging the line between two columns moves space from one to the other.
// Together they fill the window, which cannot get narrower than they need.
/** The narrowest width a page is laid out for. */
const leastWidth=(page:string)=>({camera:500,pose:540} as Record<string,number>)[page]??400
// The window starts with the least for a single page beside the initial sidebar.
const SINGLE=400
let leastWindow=SIDEBAR.initial+SINGLE
const columnEdges=new WeakMap<Element,HTMLElement>()
let columnDrag:Record<string,number>|null=null
const columns=()=>[...document.querySelectorAll<HTMLElement>('#pages>main:not([data-leaving])')]
const columnPage=(el:HTMLElement)=>el.dataset.page??tab
function sizeColumns(){
 const all=columns(),widths=columnDrag??state.config.sidebar.widths
 const shares=all.map(el=>widths[columnPage(el)]??(['camera','pose'].includes(columnPage(el))?640:400))
 const total=shares.reduce((sum,n)=>sum+n,0)
 all.forEach((el,i)=>{
   const flex=all.length>1?`${shares[i]} 1 ${(shares[i]!/total*100).toFixed(4)}%`:''
   if(el.dataset.flex===flex)return
   el.style.flex=el.dataset.flex=flex
   el.style.minWidth=flex&&leastWidth(columnPage(el))+'px'
 })
 if(!state.window)return
 // The sidebar keeps its room while it is collapsed, so it can always open again.
 const least=state.config.sidebar.width+(all.length<2&&tab!=='pose'?SINGLE:all.reduce((sum,el)=>sum+leastWidth(columnPage(el)),0))
 if(least===leastWindow)return
 leastWindow=least
 rpc('window',{action:'least:'+least}).catch(fail)
}
new ResizeObserver(()=>{if(snapshot)sizeColumns()}).observe($('#pages'))
/** Every width as it is now, so only the two beside the line change. */
const measureColumns=()=>Object.fromEntries(columns().map(el=>[columnPage(el),Math.max(40,Math.round(el.getBoundingClientRect().width))]))
function moveEdge(right:HTMLElement,from:Record<string,number>,by:number){
 const all=columns(),b=columnPage(right),a=columnPage(all[all.indexOf(right)-1])
 const both=from[a]+from[b]
 const left=Math.min(both-leastWidth(b),Math.max(leastWidth(a),from[a]+Math.round(by)))
 return {...from,[a]:left,[b]:both-left}
}
const saveColumns=(widths:Record<string,number>)=>saveSidebar({...state.config.sidebar,widths:{...state.config.sidebar.widths,...widths}})
function resetColumns(ids:string[]){
 const widths={...state.config.sidebar.widths}
 for(const id of ids)delete widths[id]
 return saveSidebar({...state.config.sidebar,widths})
}
type Widths=Record<string,number>
/** A line between two columns: drag it, press the arrow keys, or double-click to reset. */
function dragEdge({measure,move,show,save,reset}:{
 measure:()=>Widths
 move:(from:Widths,by:number)=>Widths
 show:(widths?:Widths)=>void
 save:(widths:Widths)=>Promise<unknown>
 reset:()=>Promise<unknown>
}){
 const edge=document.createElement('div')
 edge.className='column-edge'
 edge.tabIndex=0
 edge.setAttribute('role','separator')
 edge.setAttribute('aria-orientation','vertical')
 edge.onpointerdown=e=>{
   if(e.button!==0||!e.isPrimary)return
   e.preventDefault()
   edge.setPointerCapture(e.pointerId)
   const start=e.clientX,from=measure()
   let widths:Widths|undefined
   edge.onpointermove=to=>{
     if(edge.isConnected)show(widths=move(from,to.clientX-start))
   }
   edge.onlostpointercapture=()=>{
     edge.onpointermove=edge.onlostpointercapture=null
     if(!widths)return
     const saving=save(widths)
     show()
     saving.catch(fail)
   }
 }
 edge.ondblclick=()=>{reset().catch(fail)}
 edge.onkeydown=e=>{
   const step={ArrowLeft:-24,ArrowRight:24}[e.key]
   if(!step)return
   e.preventDefault()
   save(move(measure(),step)).catch(fail)
 }
 return edge
}
const columnEdge=(right:HTMLElement)=>dragEdge({
 measure:measureColumns,
 move:(from,by)=>right.isConnected?moveEdge(right,from,by):from,
 show:widths=>{columnDrag=widths??null;sizeColumns()},
 save:saveColumns,
 // Every column goes back to an even share.
 reset:()=>resetColumns(columns().map(columnPage))
})
