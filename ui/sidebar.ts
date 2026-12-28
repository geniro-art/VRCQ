// The page list on the left. It collapses to icons, and its edge sets the width.
interface NavItem {label:string;icon:SymbolName;pages?:Record<string,{label:string;icon:SymbolName}>}
const SIDEBAR={min:140,max:320,initial:168,rail:48}
let sidebarDrag:number|null=null, navSignature=''
// Only the user collapses or expands the list, at any window size.
const sidebarClosed=()=>state.config.sidebar.collapsed
const sidebarWidth=()=>sidebarDrag??state.config.sidebar.width
/** The part of the window that the list takes away from the pages. */
const sidebarSpace=()=>sidebarClosed()?SIDEBAR.rail:sidebarWidth()

function navItems():Record<string,NavItem>{
 const names=pageNames()
 return {
   avatars:{label:names.avatars,icon:'avatar',pages:{
     avatar:{label:names.avatar,icon:'hand'},pose:{label:names.pose,icon:'pose'},wardrobe:{label:names.wardrobe,icon:'shirt'},
     expressions:{label:names.expressions,icon:'smile'},deck:{label:names.deck,icon:'bolt'},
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
const AVATAR_PAGES=['avatar','pose','wardrobe','expressions','deck','parameters']
const parentPage=(page:string)=>isSettings(page)?'settings':AVATAR_PAGES.includes(page)?'avatars':page
function navRow(page:string,label:string,symbol:SymbolName,on:boolean,extra=''){
 return btn('go:'+page,icon(symbol,16)+`<span class="nav-label">${label}</span>`+(page==='friends'?'<span class="count" hidden></span>':''),
   '',(on?'aria-current="page"':'')+extra)
}
const isFolded=(key:string)=>state.config.sidebar.folded.includes(key)
function navigation(){
 const current=parentPage(tab)
 const rows=Object.entries(navItems()).map(([key,{label,icon:symbol,pages}])=>{
   if(!pages)return navRow(key,label,symbol,key===current)
   // Only the arrow opens and closes a branch. Changing pages never does.
   const open=!isFolded(key),name=open?t('{0}を閉じる','Collapse {0}',label):t('{0}を開く','Expand {0}',label)
   return `<div class="nav-row">${navRow(key,label,symbol,key===current,open?' data-open':'')}${
     btn('branch:'+key,icon(open?'down':'chevron',14),'nav-fold',`aria-expanded="${open}" aria-label="${name}" title="${name}"`)}</div>`+
     (open?`<div class="nav-pages" role="group" aria-label="${label}">${
       Object.entries(pages).map(([page,item])=>navRow(page,item.label,item.icon,page===tab)).join('')}</div>`:'')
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
 if(key===navSignature)return
 navSignature=key
 const focused=document.activeElement?.closest<HTMLElement>('nav [data-action]')?.dataset.action
 $('nav').innerHTML=navigation()
 $('#connect').innerHTML=navRow('vrchat',pageNames().vrchat,'plug',tab==='vrchat')
 if(focused)$(`nav [data-action="${focused}"]`)?.focus()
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
