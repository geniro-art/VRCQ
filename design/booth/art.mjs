// Drawing kit for the BOOTH images. Everything returns SVG text.
export const C={orange:'#ff9826',ink:'#000',white:'#fff',sky:'#8998f7',pale:'#d3daff',night:'#272c5c'}
const FONT="'Noto Sans CJK JP','Noto Sans JP',sans-serif"
let id=0

export const text=(x,y,size,s,{fill=C.ink,anchor='start',weight=900,extra=''}={})=>
 `<text x="${x}" y="${y}" font-size="${size}" fill="${fill}" text-anchor="${anchor}" font-weight="${weight}" font-family="${FONT}" ${extra}>${s}</text>`

// Icons drawn on the app's 24-unit grid. App icons are passed in by pages.mjs.
export const symbols={
 chat:'M4 4h16v12h-8l-5 5v-5H4Z',
 move:'M12 2v20M2 12h20M9 5l3-3 3 3m0 14-3 3-3-3M5 9l-3 3 3 3m14 0 3-3-3-3',
 height:'M12 3v18M8 7l4-4 4 4M8 17l4 4 4-4M4 3h3M4 21h3M17 3h3M17 21h3',
 jump:'M12 15V3m-5 5 5-5 5 5M4 21h16',
 install:'M4 15v5h16v-5M12 3v13m-5-5 5 5 5-5',
 link:'M10 13a5 5 0 0 0 7.5.5l3-3a5 5 0 0 0-7-7L12 5M14 11a5 5 0 0 0-7.500-.5l-3 3a5 5 0 0 0 7 7L12 19',
 mouse:'M6 9a6 6 0 0 1 12 0v6a6 6 0 0 1-12 0ZM12 3v7M6 10h12',
 zoom:'M4 11a7 7 0 1 0 14 0 7 7 0 1 0-14 0M16 16l5 5M11 8v6M8 11h6',
 aperture:'M2 12a10 10 0 1 0 20 0 10 10 0 1 0-20 0M14.300 8l5.700 10M9.700 8h11.500M7.400 12l5.700-9.900M9.700 16 4 6.100M14.300 16H2.800M16.600 12l-5.700 9.900',
 pin:'M12 17v5M9 10.800a2 2 0 0 1-1.100 1.800l-1.800.9A2 2 0 0 0 5 15.200V17h14v-1.800a2 2 0 0 0-1.100-1.700l-1.800-.9a2 2 0 0 1-1.100-1.800V7h1a2 2 0 0 0 0-4H8a2 2 0 0 0 0 4h1Z',
 run:'M3 8h7M2 12h6M3 16h7M12 5l7 7-7 7',
 tracker:'M5 12a7 7 0 1 0 14 0 7 7 0 1 0-14 0M12 2v3M3.300 17l2.600-1.500M20.700 17l-2.600-1.500M12 12h.1',
 desktop:'M3 4h18v12H3ZM12 16v5M8 21h8',
 power:'M12 2v10M18.400 6.600a9 9 0 1 1-12.800 0',
}
export const icon=(name,x,y,size,color=C.ink,width=2)=>
 `<path transform="translate(${x-size/2} ${y-size/2}) scale(${size/24})" d="${symbols[name]}" fill="none" stroke="${color}" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round"/>`

// A comic frame. Points are the corners; art is clipped to them.
export function frame(points,fill,art){
 const d='M'+points.map(p=>p.join(' ')).join('L')+'Z',n='f'+id++
 return `<clipPath id="${n}"><path d="${d}"/></clipPath><path d="${d}" fill="${fill}"/><g clip-path="url(#${n})">${art}</g>
  <path d="${d}" fill="none" stroke="#000" stroke-width="12" stroke-linejoin="round"/>`
}
// Rough text width is enough for a tag: full-width 1, Latin .62.
const wide=s=>[...s].reduce((n,c)=>n+(c.charCodeAt(0)<256?.62:1),0)
export function tag(x,y,label,name,size=40){
 const pad=name?size*1.9:size*.6,w=pad+wide(label)*size+size*.6,h=size*1.7
 return `<g transform="translate(${x} ${y})"><rect width="${w}" height="${h}" rx="${h*.2}"/>
  ${name?icon(name,size*1.05,h/2,size*1.1,C.orange,2.4):''}${text(pad,h/2+size*.36,size,label,{fill:C.white,weight:700})}</g>`
}
export const arrow=(x1,y1,x2,y2,color=C.orange,w=20)=>{
 const a=Math.atan2(y2-y1,x2-x1),r=w*1.9,p=t=>`${x2-r*Math.cos(a+t)} ${y2-r*Math.sin(a+t)}`
 const d=`M${x1} ${y1}L${x2} ${y2}M${p(.75)}L${x2} ${y2}L${p(-.75)}`
 return ['#000',color].map((c,i)=>`<path d="${d}" fill="none" stroke="${c}" stroke-width="${i?w:w+18}" stroke-linecap="round" stroke-linejoin="round"/>`).join('')
}
export function keycap(x,y,label,{w=110,h=110,on=false,size=52}={}){
 return `<g transform="translate(${x} ${y})"><rect y="12" width="${w}" height="${h}" rx="20" stroke="#000" stroke-width="10"/>
  <rect width="${w}" height="${h}" rx="20" fill="${on?C.orange:C.white}" stroke="#000" stroke-width="10"/>${text(w/2,h/2+size*.36,size,label,{anchor:'middle',weight:700})}</g>`
}
export function mouse(x,y,s=1,press=''){
 return `<g transform="translate(${x} ${y}) scale(${s})" stroke="#000" stroke-width="10" stroke-linejoin="round"><rect x="-62" y="-95" width="124" height="190" rx="62" fill="#fff"/>
  ${press==='left'?`<path d="M0-95A62 62 0 0 0-62-33V-15H0Z" fill="${C.orange}"/>`:''}${press==='right'?`<path d="M0-95A62 62 0 0 1 62-33V-15H0Z" fill="${C.orange}"/>`:''}
  <path d="M-62-15H62M0-95V-15" fill="none"/><rect x="-11" y="-72" width="22" height="42" rx="11" fill="#fff"/></g>`
}
