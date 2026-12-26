// Totex's built-in light/dark palette pairs, with VRCQ and Mono. Keep the
// values here so the installed app and browser preview need no external files.
const paletteVars=['--page','--surface','--line','--ink','--muted','--accent','--alt','--danger'] as const
type PaletteHalf = readonly [string,string,string,string,string,string,string,string]
type Palette = {name:string;light:PaletteHalf;dark:PaletteHalf}
const palettes:Record<Appearance['palette'],Palette>={
 'vrcq':{name:'VRCQ',
   light:['#f5f7f9','#ffffff','#d5dae0','#1a1e23','#5a636c','#ff9826','#7383da','#b23c31'],
   dark: ['#16191d','#1b1f24','#2a3037','#f5f6f7','#b4bac0','#ff9826','#8998f7','#ef8075']},
 'neon':{name:'Neon',
   light:['#eef1f7','#ffffff','#d5dcea','#111826','#5a6885','#1f8bff','#a92bff','#ff2d55'],
   dark: ['#070a11','#141a28','#242e44','#e8edf7','#8d9bb5','#43a5ff','#c47dff','#ff5c78']},
 'classic':{name:'Classic',
   light:['#eef1f7','#ffffff','#d5dced','#161d2b','#5d6b87','#2f6fe4','#8d3fd1','#d13a3a'],
   dark: ['#0f1420','#151b2b','#273149','#e6ebf5','#92a0bd','#4f8cff','#b06cf0','#ff6b6b']},
 'catppuccin':{name:'Catppuccin',
   light:['#e6e9ef','#eff1f5','#ccd0da','#4c4f69','#6c6f85','#1e66f5','#8839ef','#d20f39'],
   dark: ['#1e1e2e','#313244','#45475a','#cdd6f4','#a6adc8','#89b4fa','#cba6f7','#f38ba8']},
 'everforest':{name:'Everforest',
   light:['#efebd4','#fdf6e3','#e0dcc7','#5c6a72','#829181','#3a94c5','#df69ba','#f85552'],
   dark: ['#2d353b','#343f44','#4f585e','#d3c6aa','#859289','#7fbbb3','#d699b6','#e67e80']},
 'gruvbox':{name:'Gruvbox',
   light:['#fbf1c7','#f9f5d7','#ebdbb2','#3c3836','#7c6f64','#076678','#8f3f71','#9d0006'],
   dark: ['#282828','#3c3836','#504945','#ebdbb2','#a89984','#83a598','#d3869b','#fb4934']},
 'kanagawa':{name:'Kanagawa',
   light:['#e5ddb0','#f2ecbc','#d5cea3','#545464','#716e61','#4d699b','#624c83','#d7474b'],
   dark: ['#1f1f28','#2a2a37','#363646','#dcd7ba','#938aa9','#7e9cd8','#957fb8','#c34043']},
 'rose-pine':{name:'Rosé Pine',
   light:['#faf4ed','#fffaf3','#dfdad9','#464261','#797593','#286983','#907aa9','#b4637a'],
   dark: ['#232136','#2a273f','#44415a','#e0def4','#908caa','#3e8fb0','#c4a7e7','#eb6f92']},
 'solarized':{name:'Solarized',
   light:['#eee8d5','#fdf6e3','#93a1a1','#073642','#586e75','#268bd2','#6c71c4','#dc322f'],
   dark: ['#002b36','#073642','#586e75','#93a1a1','#839496','#268bd2','#6c71c4','#dc322f']},
 'tokyo-night':{name:'Tokyo Night',
   light:['#e1e2e7','#f0f1f3','#c4c8da','#3760bf','#68709a','#2e7de9','#9854f1','#c47981'],
   dark: ['#1a1b26','#292e42','#3b4261','#c0caf5','#737aa2','#7aa2f7','#bb9af7','#914c54']},
 'mono':{name:'Mono',
   light:['#f4f4f5','#ffffff','#dcdce0','#1a1a1d','#626269','#343438','#85858e','#b02926'],
   dark: ['#131315','#1f1f21','#38383d','#fafafa','#b6b6be','#e8e8ed','#9696a0','#ff9d91']},
 'high-contrast':{name:'High Contrast',
   light:['#f0f0f0','#ffffff','#767676','#000000','#3b3b3b','#0033a0','#6a1b9a','#800040'],
   dark: ['#000000','#121212','#8c8c8c','#ffffff','#d4d4d4','#7cb8ff','#d9a3ff','#ff3d6e']},
}

const systemDark=matchMedia('(prefers-color-scheme: dark)')
let appearanceSignature=''
// Keep the chosen color for highlights. Adjust text and small controls only
// if that color would disappear into the active palette.
function readableAccent(color:string,surface:string,dark:boolean){
 const rgb=(hex:string)=>[1,3,5].map(i=>parseInt(hex.slice(i,i+2),16))
 const luminance=(channels:number[])=>channels.reduce((sum,channel,i)=>{
   const n=channel/255
   return sum+[0.2126,0.7152,0.0722][i]*(n<=0.04045?n/12.92:((n+0.055)/1.055)**2.4)
 },0)
 const background=luminance(rgb(surface))+0.05
 const original=rgb(color)
 for(let step=0;step<=20;step++){
   const adjusted=original.map(channel=>Math.round(channel+((dark?255:0)-channel)*step/20))
   const ink=luminance(adjusted)+0.05
   if((dark?ink/background:background/ink)>=4.5)return '#'+adjusted.map(n=>n.toString(16).padStart(2,'0')).join('')
 }
 return dark?'#ffffff':'#000000'
}
function applyAccent(accent:string){
 const root=document.documentElement
 const dark=root.dataset.theme==='dark'
 const palette=palettes[state.config.appearance.palette][dark?'dark':'light']
 const gaming=accent==='gaming'
 root.toggleAttribute('data-gaming',gaming)
 root.toggleAttribute('data-custom-accent',!!accent)
 root.style.setProperty('--alt',palette[6])
 if(gaming){
   // The stylesheet cycles these colors.
   for(const name of ['--accent','--accent-ink','--alt'])root.style.removeProperty(name)
   return
 }
 root.style.setProperty('--accent',accent||palette[5])
 if(accent)root.style.setProperty('--accent-ink',readableAccent(accent,palette[1],dark))
 else root.style.removeProperty('--accent-ink')
}
function applyAppearance(){
 const {theme,palette,accent,style,effects}=state.config.appearance
 const half=theme==='system'?(systemDark.matches?'dark':'light'):theme
 const backdrop=state.window?.backdrop===true
 const key=[half,palette,accent,style,effects,backdrop].join('/')
 if(key===appearanceSignature)return
 appearanceSignature=key
 const root=document.documentElement
 Object.assign(root.dataset,{theme:half,palette,style,effects})
 root.toggleAttribute('data-backdrop',backdrop)
 const colors=palettes[palette][half]
 paletteVars.forEach((name,i)=>root.style.setProperty(name,colors[i]))
 applyAccent(accent)
}
systemDark.addEventListener('change',()=>{
 if(state?.config.appearance.theme==='system'){
   applyAppearance()
   if(tab==='appearance')paintAppearance()
 }
})

function accentControls(){
 const colors:[string,string,Phrase][]=[
   ['#009688','ティール','Teal'],['#36b865','グリーン','Green'],['#23b9dd','シアン','Cyan'],
   ['#377dff','ブルー','Blue'],['#9858ed','パープル','Purple'],['#ec4899','ピンク','Pink'],
   ['#f44359','レッド','Red'],['#ff9826','オレンジ','Orange'],['#ffffff','ホワイト','White'],
   ['gaming','ゲーミング','Gaming']
 ]
 return `<div class="setting">
   <h3 id="look-accent">${t('アクセント','Accent')}</h3>
   <div id="accentControls" data-layer="accent" role="group" aria-labelledby="look-accent">
     ${btn('appearance:accent:',t('自動','Auto'),'','value=""')}
     ${colors.map(([color,ja,en])=>btn('appearance:accent:'+color,'','accent-choice',
       `value="${color}"${color==='gaming'?'':` style="--sample:${color}"`} aria-label="${t(ja,en)}" title="${t(ja,en)}"`)).join('')}
     <div class="accent-custom">
       <input id="accentPicker" type="color" aria-label="${t('アクセントカラーを選択','Pick an accent color')}">
       <input id="accentHex" class="mono" aria-label="${t('カラーコード','Hex color')}" maxlength="7" spellcheck="false" autocomplete="off">
     </div>
   </div>
 </div>`
}
function currentAccent(){
 const {palette,accent}=state.config.appearance
 return accent&&accent!=='gaming'?accent:palettes[palette][document.documentElement.dataset.theme==='dark'?'dark':'light'][5]
}
function commitAccent(field:HTMLInputElement){
 const hex=field.value.trim().replace(/^#/,'').toLowerCase()
 const code=hex.length===3?hex.replace(/./g,'$&$&'):hex
 if(!/^[0-9a-f]{6}$/.test(code)){
   field.value=currentAccent().toUpperCase()
   toast(t('色は #FF8800 の形式で入力してください','Enter a color such as #FF8800'))
   return
 }
 return chooseAppearance('accent',`#${code}`)
}

type LookKey=keyof Appearance
type LookChoice=Appearance[LookKey]
type LookOption=[LookChoice,string,string?]
function appearancePanel(){
 const row=(key:LookKey,label:string,options:LookOption[])=>`<div class="setting">
   <h3 id="look-${key}">${label}</h3>
   <div class="choices" data-layer="${key}" role="group" aria-labelledby="look-${key}">
   ${options.map(([value,name,sample])=>btn('appearance:'+key+':'+value,(sample||'')+esc(name),'',`value="${value}"`)).join('')}
   </div></div>`
 const swatches=(Object.keys(palettes) as Appearance['palette'][]).map((id):LookOption=>{
   const {light,dark,name}=palettes[id]
   return [id,name,`<span aria-hidden="true" class="swatch" style="--a:${light[5]};--b:${light[6]};--c:${dark[5]};--d:${dark[6]}"></span>`]
 })
 const {theme}=state.config.appearance
 const themes:[Appearance['theme'],string,SymbolName][]=[
   ['system',t('システム','System'),'contrast'],['light',t('ライト','Light'),'sun'],['dark',t('ダーク','Dark'),'moon']
 ]
 const panels:[string,SymbolName][]=[['deck','bolt'],['friends','heart'],['wardrobe','shirt'],['worlds','globe'],['parameters','sliders'],['user','user']]
 return `<section id="appearance" class="panel">
   <div class="setting">
     <h3 id="look-theme">${t('テーマ','Theme')}</h3>
     <select id="themeSelect" aria-labelledby="look-theme">${themes.map(([value,name,symbol])=>choice(value,name,theme,icon(symbol,16))).join('')}</select>
   </div>
   ${row('palette',t('配色','Palette'),swatches)}
   ${accentControls()}
   ${row('style',t('スタイル','Style'),[
     ['default',t('標準','Default'),icon('cornerDefault')],['sharp',t('シャープ','Sharp'),icon('cornerSharp')],['round',t('ラウンド','Round'),icon('cornerRound')]
   ])}
   ${row('effects',t('効果','Effects'),[
     ['none',t('なし','None'),icon('none')],['liquid-glass','Liquid Glass',icon('droplet')],['glass','Glass',icon('glass')],
     ['mica','Mica',icon('layers')],['transparent',t('透明','Transparent'),icon('clear')],['wave','Wave',icon('wave')],['crt','CRT',icon('screen')]
   ])}
 </section>
 <section>
   ${section(t('横に並べるパネル','Side panels'))}
   <div class="panel"><div class="setting"><div id="sidePanels" class="choices" role="group" aria-label="${t('横に並べるパネル','Side panels')}">
     ${panels.map(([page,symbol])=>btn('sidePanel:'+page,icon(symbol,16)+pageNames()[page]+'<span class="order"></span>')).join('')}
   </div></div></div>
 </section>`
}
/** Panels open in the order they were switched on. */
function toggleSidePanel(page:string){
 const {panels}=state.config
 const value=panels.includes(page)?panels.filter(name=>name!==page):[...panels,page]
 return optimistic('config','panels',value,'panels',{value})
}
function paintAppearance(){
 const ready=readyPanels(),shown=sidePages()
 for(const button of document.querySelectorAll<HTMLElement>('#sidePanels button')){
   const page=button.dataset.action!.split(':')[1],place=state.config.panels.indexOf(page)
   const waiting=place>=0&&!shown.includes(page)
   button.toggleAttribute('data-waiting',waiting)
   button.title=!waiting?'':ready.includes(page)?t('ウィンドウを広げると表示されます','Widen the window to show it')
     :page!=='deck'&&page!=='parameters'&&!accountLinked()?t('先に VRChat と連携してください','Link to VRChat first')
     :page==='deck'&&linked()?t('操作が見つかりません','No matching controls'):t('VRChatの接続を確認してください','Check your VRChat connection')
   button.setAttribute('aria-pressed',String(place>=0))
   button.querySelector('.order')!.textContent=place<0?'':String(place+1)
 }
 for(const group of document.querySelectorAll<HTMLElement>('#appearance [data-layer]')){
   const chosen=state.config.appearance[group.dataset.layer as LookKey]??''
   for(const button of group.querySelectorAll('button'))button.setAttribute('aria-pressed',String(button.value===chosen))
 }
 const theme=select('themeSelect')
 if(theme.value!==state.config.appearance.theme)theme.value=state.config.appearance.theme
 const picker=input('accentPicker'),hex=input('accentHex')
 if(document.activeElement!==picker)picker.value=currentAccent()
 if(document.activeElement!==hex)hex.value=currentAccent().toUpperCase()
}
function chooseAppearance(key:LookKey,value:LookChoice){
 if(state.config.appearance[key]!==value)return optimistic('appearance',key,value,'appearance',{key,value})
}
