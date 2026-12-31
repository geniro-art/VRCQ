// The bridge supplies ordered menu levels. Only item indices go back to the
// engine, so labels, duplicated parameter names and HTTP-like text stay inert.
function expressionView(){
 if(!state.hasExpressions)return emptyView(t('このメニューを使うには、VRCQ for Unity を入れてアバターをビルドしてください','To use this menu, build your avatar with VRCQ for Unity'))
 return `<div class="tree" id="expressions"><p class="padded">${t('読み込み中…','Loading…')}</p></div>`
}
type MenuExpansion='leaf'|'more'|'all'
function menuBranch(button:string,label:string,path:number[],open:boolean,children:MenuExpansion,enabled=true){
 const action=!open?'level':children==='more'?'all':'collapse'
 const title=!open?t('1段','One level'):children==='more'?t('全段','Expand all'):t('閉じる','Collapse')
 const glyph=!open?'chevron':children==='all'?'doubleDown':'down'
 return `<div class="menu-branch">${button}
   <div class="menu-tools" role="group" aria-label="${label}">
     ${btn('menuExpand:'+action,icon(glyph,16),'ghost',
       `data-branch="${path.join('.')}" data-generation="${state.generation}" title="${title}" aria-label="${title}" aria-expanded="${open}" ${state.paused||(!open&&!enabled)?'disabled':''}`)}
   </div>
 </div>`
}
function quickActions(){
 const local=t('VRChat 内で操作','Use in VRChat')
 const native:[SymbolName,string][]=[
   ['external',t('ポーズを解除','Release Poses')],
   ['avatar',t('アバターをリセット','Reset Avatar')],
   ['hand','Legacy Fingers']
 ]
 return `<ul class="tree-list menu-quick">
   <li>${heightControl()}</li>
   <li>${btn('heightReset',icon('reset',18)+t('身長をリセット','Reset Height'),'menu-row','disabled')}</li>
   ${native.map(([symbol,label])=>`<li class="menu-native">${icon(symbol,16)}<span class="grow">${label}</span><small>${local}</small></li>`).join('')}
 </ul>`
}
function paintQuickActions(){
 if(!input('heightBar'))return
 paintHeight()
 const disabled=state.paused||!state.eyeHeight.adjustable
 input('heightBar').disabled=input('heightValue').disabled=disabled
 paintHeightReset()
}
function resetHeight(){
 const metres=state.eyeHeight.defaultMetres
 if(state.paused||!state.eyeHeight.adjustable||metres==null)return
 return optimistic('eyeHeight','metres',Math.fround(metres),'direct',{name:'/avatar/eyeheight',value:[metres],generation:state.generation})
}
function menuLabel(text:string){
 return esc(text.replace(/<\/?(?:b|i|u|s|size|color|material|font|align|alpha|voffset|space)(?:=[^>]*)?>/gi,'').trim()||'—')
}
// The Unity exporter can omit artwork to fit the avatar's parameter budget.
// Match full labels only, leaving custom names to the control-type icons.
const menuAliases:[SymbolName,string[]][]=[
 ['face',['表情','顔','face','expressions','expression','facial expressions']],
 ['smile',['笑顔','にっこり','smile','happy']],
 ['grin',['笑い','大笑い','grin','laugh']],
 ['wink',['ウィンク','ウインク','wink']],
 ['surprise',['驚き','びっくり','surprise','surprised']],
 ['angry',['怒り','angry']],['frown',['悲しい','悲しみ','sad','frown']],
 ['neutral',['無表情','真顔','neutral']],
 ['eye',['目','目の開き','視線','目線','eye','eyes','gaze','eye tracking']],
 ['eyeClosed',['目閉じ','まばたき','blink','eyes closed']],
 ['shirt',['衣装','服','衣装・アクセサリー','ジャケット','clothes','clothing','outfit','outfits','jacket','shirt']],
 ['gem',['アクセサリー','アクセ','accessories','accessory']],
 ['glasses',['メガネ','眼鏡','めがね','glasses']],
 ['headphones',['ヘッドホン','ヘッドフォン','headphones']],
 ['sparkles',['エフェクト','きらめき','effects','effect','fx','sparkle','sparkles']],
 ['palette',['カラー','色','color','colors','colour','colours']],
 ['sun',['明るさ','brightness']],['heart',['ハート','heart','love']],
 ['hand',['手','ハンドサイン','ジェスチャー','hand','hands','gestures']],
 ['shapeKey',['シェイプキー','shapekeys','shape keys','runtime shapekey for local','runtime shapekey for global']],
 ['camera',['カメラ','camera']],['avatar',['体','身体','body','アバター','avatar']]
]
const menuSymbols=new Map(menuAliases.flatMap(([symbol,labels])=>labels.map(label=>[label,symbol] as const)))
const controlSymbols:Record<ExpressionItem['kind'],SymbolName>={
 SubMenu:'folder',QuickActions:'bolt',Toggle:'layers',Button:'go',ShapeKey:'sliders',
 RadialPuppet:'dial',TwoAxisPuppet:'compass',FourAxisPuppet:'compass'
}
function menuPicture(item:ExpressionItem,label:string){
 const fallback=item.kind==='SubMenu'&&item.open?'folderOpen':controlSymbols[item.kind]
 const symbol=menuSymbols.get(label.toLowerCase())??fallback
 if(item.icon==null)return `<span class="menu-symbol">${icon(symbol,16)}</span>`
 return `<span class="menu-symbol" data-icon="${item.icon}" data-fallback="${symbol}"></span>`
}
function shapeValue(value:number|null){
 return value==null?'—':Number((100*value).toFixed(1))+'%'
}
function shapeRow(item:ExpressionItem|ShapeKey,attr:string,note=''){
 const label=esc(item.label)
 const disabled=state.paused||!item.enabled?'disabled':''
 const reset=t('初期値に戻す','Restore default')
 return `<li class="shape-row">
   ${'icon' in item&&item.icon!=null?menuPicture(item,label):''}
   <label><span title="${label}">${label}${note?` <small>${note}</small>`:''}</span>
     <input type="range" ${attr} data-shape data-axis-index="0" min="0" max="1" step="0.001" aria-label="${label}" ${disabled}>
     <output></output>
   </label>
   ${btn('shapeReset',icon('reset',16),'ghost',`${attr} title="${reset}" aria-label="${label} ${reset}" ${disabled}`)}
 </li>`
}
function menuSliders(item:ExpressionItem,attr:string){
 const [up,right,down,left]=item.labels.map(menuLabel)
 const directions=item.kind==='TwoAxisPuppet'
   ? [left&&right?left+' ↔ '+right:t('横','Horizontal'),down&&up?down+' ↔ '+up:t('縦','Vertical')]
   : item.kind==='RadialPuppet'?[menuLabel(item.label)]:[up||t('上','Up'),right||t('右','Right'),down||t('下','Down'),left||t('左','Left')]
 return `<div class="tree-list menu-axes">${item.axes.map(a=>
   `<div class="axis-line"><label><span>${directions[a.axis]}</span>
    <input type="range" ${attr} data-axis-index="${a.axis}" min="${a.min}" max="1" step="${a.integer?1:0.001}"
       ${state.paused||!a.enabled?'disabled':''}><output></output></label>${
       resetButton('axisReset',directions[a.axis],initialLabel(),`${attr} data-axis-index="${a.axis}"`)}</div>`
 ).join('')}</div>`
}
function menuTree(menu:ExpressionMenu){
 const open=menu.levels.length>0
 // A double chevron means every nested branch is open. A folder containing
 // only leaves always uses the single chevron when open.
 const expansion:MenuExpansion[]=[]
 for(let level=menu.levels.length-1;level>=0;level--){
   const branches=menu.levels[level].filter(item=>item.enabled&&(item.branch||item.kind!=='ShapeKey'&&item.axes.length>0))
   expansion[level]=!branches.length?'leaf':branches.some(item=>!item.open||
     item.children!=null&&expansion[item.children]==='more')?'more':'all'
 }
 const title='Expression Menu'
 const button=btn('menuExpand:'+(open?'collapse':'level'),
   `<span class="menu-symbol">${icon('layers',18)}</span><span class="grow">${title}</span>`,'menu-row',
   `data-branch="" data-generation="${state.generation}" aria-expanded="${open}" ${state.paused?'disabled':''}`)
 return menuBranch(button,title,[],open,expansion[0]??'leaf')+(open?menuList(menu,expansion):'')
}
function menuList(menu:ExpressionMenu,expansion:MenuExpansion[],level=0,prefix:number[]=[]):string{
 const items=menu.levels[level]
 if(!items?.length)return `<p class="padded">${t('項目がありません','Empty menu')}</p>`
 const rows:string[]=[],toggles:string[]=[]
 // Group adjacent toggles without moving controls across folders or sliders.
 function flushToggles(){
   if(!toggles.length)return
   const controls=toggles.join('')
   rows.push(toggles.length===1?`<li>${controls}</li>`:
     `<li><div class="menu-toggles" role="group">${controls}</div></li>`)
   toggles.length=0
 }
 for(const [index,item] of items.entries()){
   const path=[...prefix,index]
   const attr=`data-node="${path.join('.')}" data-level="${level}" data-generation="${state.generation}"`
   if(item.kind==='ShapeKey'){
     flushToggles()
     rows.push(shapeRow(item,attr))
     continue
   }
   const toggle=item.kind==='Toggle', pulse=item.kind==='Button'
   const quick=item.kind==='QuickActions'
   const label=menuLabel(item.label)
   const picture=menuPicture(item,label)
   const detail=toggle?`<span class="menu-check">${icon('check',16)}</span>`:
     pulse||item.branch?'':`<span class="menu-chevron">${icon('chevron',16)}</span>`
   const aria=toggle?'role="switch" aria-checked="false"':pulse?'':`aria-expanded="${item.open}"`
   const unavailable=item.enabled?'':`title="${t('利用不可','Unavailable')}"`
   const button=btn('expression',picture+`<span class="grow">${label}</span>`+detail,'menu-row',
     `${attr} ${aria} aria-label="${label}" ${unavailable} ${!item.enabled||state.paused?'disabled':''}`)
   if(toggle){
     toggles.push(button)
     continue
   }
   flushToggles()
   const children=item.children!=null?expansion[item.children]:'leaf'
   const row=item.branch?menuBranch(button,label,path,item.open,children,item.enabled):button
   const child=item.children!=null?menuList(menu,expansion,item.children,path):!item.open?'':quick?quickActions():menuSliders(item,attr)
   rows.push(`<li class="tree-item">${row}${child}</li>`)
 }
 flushToggles()
 const filter=items.length>8&&items.every(item=>item.kind==='ShapeKey')
   ?`<li class="shape-search"><input type="search" data-shape-filter placeholder="${t('シェイプキーを検索','Find a ShapeKey')}" aria-label="${t('シェイプキーを検索','Find a ShapeKey')}"></li>`:''
 return '<ul class="tree-list">'+filter+rows.join('')+'</ul>'
}

// A single-color SVG can be a mask even when its original strokes are colored.
// Keep multicolor artwork, opaque thumbnails and colored PNG textures intact.
let iconGeneration=-1
const monoIcons=new Map<number,boolean>()
function monochrome(img:HTMLImageElement,svg:boolean){
 const canvas=document.createElement('canvas')
 canvas.width=canvas.height=64
 const context=canvas.getContext('2d')
 if(!context||!img.naturalWidth)return false
 context.drawImage(img,0,0,64,64)
 const pixels=context.getImageData(0,0,64,64).data
 let visible=0,colored=0,first=-1
 for(let i=0;i<pixels.length;i+=4){
   if(pixels[i+3]<70)continue
   visible++
   const r=pixels[i],g=pixels[i+1],b=pixels[i+2]
   if(svg){
     // Allow small rounding differences along antialiased edges.
     if(first<0)first=i
     if(Math.abs(r-pixels[first])>12||Math.abs(g-pixels[first+1])>12||Math.abs(b-pixels[first+2])>12)return false
   }else if(Math.max(r,g,b)-Math.min(r,g,b)>16)colored++
 }
 return visible>0&&visible<64*64*.9&&colored<visible*.02
}
function loadMenuIcons(list:HTMLElement,menu:ExpressionMenu){
 if(iconGeneration!==state.generation){
   monoIcons.clear()
   iconGeneration=state.generation
 }
 for(const picture of list.querySelectorAll<HTMLElement>('.menu-symbol[data-icon]')){
   const id=Number(picture.dataset.icon)
   const data=menu.icons?.[id]
   const fallback=()=>{picture.innerHTML=icon(picture.dataset.fallback as SymbolName,16)}
   if(!data){fallback();continue}
   // Only built-in symbols use inline markup. Keep avatar SVGs in image resources.
   const format=data.startsWith('iVBORw0KGgo')?'png':'svg+xml'
   const img=document.createElement('img')
   img.alt=''
   img.addEventListener('error',fallback,{once:true})
   img.addEventListener('load',()=>{
     if(!picture.isConnected)return
     if(!img.naturalWidth){fallback();return}
     if(!monoIcons.has(id))monoIcons.set(id,monochrome(img,format==='svg+xml'))
     picture.replaceChildren(img)
     if(monoIcons.get(id)){
       picture.classList.add('monochrome')
       picture.style.maskImage=`url("${img.src}")`
     }
   },{once:true})
   img.src=`data:image/${format};base64,${data}`
 }
}
function paintExpressions(){
 const list=$('#expressions'), menu=state.expressionMenu
 if(!list||!menu)return
 const key=JSON.stringify([state.generation,menu.revision,menu.levels.map(level=>level.map(i=>i.enabled))])
 if(list.dataset.version!==key){
   const active=document.activeElement instanceof HTMLButtonElement?document.activeElement:undefined
   list.innerHTML=menuTree(menu)
   list.dataset.version=key
   loadMenuIcons(list,menu)
   if(active&&active.dataset.node!==undefined){
     list.querySelector<HTMLButtonElement>(`button[data-node="${active.dataset.node}"]`)?.focus({preventScroll:true})
   }else if(active&&active.dataset.branch!==undefined){
     const path=active.dataset.branch
     const same=list.querySelector<HTMLButtonElement>(`.menu-tools button[data-branch="${path}"]:enabled`)
     const row=list.querySelector<HTMLButtonElement>(path?`button[data-node="${path}"]`:'.menu-row')
     ;(same??row)?.focus({preventScroll:true})
   }
 }
 paintQuickActions()
 for(const node of list.querySelectorAll<HTMLButtonElement|HTMLInputElement>('[data-node]')){
   const index=Number(node.dataset.node!.split('.').at(-1))
   const item=menu.levels[Number(node.dataset.level)][index]
   if(node instanceof HTMLInputElement){
     const axis=item.axes[Number(node.dataset.axisIndex)]
     node.disabled=state.paused||!axis.enabled
     if(!node.matches(':active')){
       node.value=String(axis.value??0)
       node.nextElementSibling!.textContent=item.kind==='ShapeKey'?shapeValue(axis.value):shortVal(axis.value)
     }
   }else if(node.dataset.action==='axisReset'){
     const axis=item.axes[Number(node.dataset.axisIndex)]
     node.disabled=state.paused||!axis.enabled||atTarget(axis.value,axis.initial)
   }else if(item.kind==='Toggle'){
     node.setAttribute('aria-checked',String(item.on))
   }else if(item.kind==='Button'){
     node.classList.toggle('down',item.on)
   }
 }
}
function expressionTarget(node:HTMLButtonElement|HTMLInputElement){
 return {path:node.dataset.node!.split('.').map(Number),generation:Number(node.dataset.generation)}
}
function menuExpand(b:HTMLButtonElement,action:string){
 if(!b.isConnected||b.disabled)return
 const path=b.dataset.branch?b.dataset.branch.split('.').map(Number):[]
 return send('expression',{path,action,generation:Number(b.dataset.generation)})
}
function menuAction(b:HTMLButtonElement,action='activate'){
 if(!b.isConnected||b.disabled)return
 return send('expression',{...expressionTarget(b),action})
}
function resetMenuAxis(b:HTMLButtonElement){
 const {path,generation}=expressionTarget(b),axis=Number(b.dataset.axisIndex)
 const target=state.expressionMenu?.levels[Number(b.dataset.level)]?.[path.at(-1)!]?.axes[axis]
 if(target?.initial==null)return
 return send('expression',{path,generation,action:'axis',axis,value:Math.max(target.min,Math.min(1,target.initial))})
}
function filterShapes(b:HTMLInputElement){
 const query=b.value.trim().toLocaleLowerCase()
 for(const row of b.closest('ul')!.querySelectorAll<HTMLElement>('.shape-row')){
   row.hidden=!row.querySelector('label span')!.textContent!.toLocaleLowerCase().includes(query)
 }
}
function menuAxis(b:HTMLInputElement){
 if(!b.isConnected||b.disabled)return
 b.nextElementSibling!.textContent=b.hasAttribute('data-shape')?shapeValue(b.valueAsNumber):shortVal(b.valueAsNumber)
 rpc('expression',{...expressionTarget(b),action:'axis',axis:Number(b.dataset.axisIndex),value:b.valueAsNumber}).catch(fail)
}
