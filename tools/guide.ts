// Builds the guide that ships with VRCQ: one HTML file that opens in the reader's language.
// dooc shows its language menu only in the live reader and exports one language at a time.
// So each language of docs/dooc.yaml is exported as its own document, with the same menu and ?lang=.
import {spawnSync} from 'node:child_process'
import {gzipSync} from 'node:zlib'
import {homedir,tmpdir} from 'node:os'
import {join,resolve} from 'node:path'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const read=(path:string)=>fs.readFileSync(path,'utf8')
const setting=/default_lang: (\w+)\n  languages: \[(.+)\]/
const [,source,declared]=read('docs/dooc.yaml').match(setting)!
const languages=declared!.split(', ')
const tag:Record<string,string>={eng:'en',jpn:'ja'}
const name=(code:string)=>{
 assert.ok(tag[code],`Add the web language tag of ${code}`)
 return new Intl.DisplayNames(tag[code],{type:'language'}).of(tag[code]!)!
}
// index.dooc.yaml only serves dooc.yaml at the top of the repository.
const manifests=fs.readdirSync('docs').filter(name=>name.endsWith('dooc.yaml')&&name!=='index.dooc.yaml')

function exported(language:string,work:string){
 const folder=language===source?'docs':`docs/locales/${language}`
 for(const name of ['icons','images','themes'])fs.cpSync(`docs/${name}`,join(work,name),{recursive:true})
 for(const name of fs.readdirSync(folder))if(name.endsWith('.md'))fs.copyFileSync(`${folder}/${name}`,join(work,name))
 // A manifest has one title per page, so the translated ones come from titles.json.
 const titles=language===source?null:JSON.parse(read(`${folder}/titles.json`)) as Record<string,string>
 for(const name of manifests){
  const manifest=read(`docs/${name}`)
  assert.match(manifest,setting,name)
  fs.writeFileSync(join(work,name),manifest.replace(setting,`default_lang: ${language}\n  languages: [${language}]`)
   .replace(/title: [^\n{]+(\n\s+url: ([^\n]+?)(?:\.md|\.dooc\.yaml)\n)/g,(line,rest:string,page:string)=>{
    if(!titles)return line
    assert.ok(titles[page],`Add ${page} to ${folder}/titles.json`)
    return `title: ${titles[page]}${rest}`
   }))
 }
 const out=join(work,'out')
 const {status}=spawnSync(resolve('node_modules/.bin/dooc'),['reader','embed',join(work,'dooc.yaml'),out,'--url-preview','embed','--source-url','https://github.com/geniro-art/VRCQ/blob/main/'],{stdio:'inherit'})
 assert.equal(status,0,'dooc could not build the guide')
 const html=read(join(out,'index.html'))
 for(const path of [work,homedir()])assert.ok(!html.includes(path),'The guide contains a local path')
 return html
}

/** The control of dooc's live reader, whose styles and picker are part of every export. */
function menu(current:string){
 const options=languages.map(code=>`<option value="${code}"${code===current?' selected':''}>${name(code)}</option>`).join('')
 return '<label class="pbtn reader-language" title="Change language" data-i18n-title="Change language">'
  +'<svg class="nav-icon" viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><circle cx="10" cy="10" r="7"/><ellipse cx="10" cy="10" rx="3" ry="7"/><path d="M3 10h14"/></svg>'
  +`<select aria-label="Change language" data-i18n-aria-label="Change language">${options}</select></label>`
}
// Earlier site links put English chapters below #/en.
const legacyEnglish=/^#\/en(?:\/|$)/
const change=`<script>addEventListener('change',event=>{
 if(!event.target.closest?.('.reader-language'))return
 event.stopImmediatePropagation()
 const url=new URL(location.href)
 url.searchParams.set('lang',event.target.value)
 location.href=url
},true)
// Changing only the fragment skips the initial language and route selection.
addEventListener('hashchange',event=>{
 if(!${legacyEnglish}.test(location.hash))return
 event.stopImmediatePropagation()
 const url=new URL(location.href)
 url.hash=url.hash.replace(${legacyEnglish},'#/')
 if(!url.searchParams.has('lang'))url.searchParams.set('lang','eng')
 location.replace(url)
},true)</script>`

function localized(html:string,language:string){
 const place='<div id="sidebar-display">'
 assert.equal(html.split(place).length,2,'dooc changed the controls of its sidebar')
 assert.ok(html.includes('.reader-language'),'dooc changed its language menu')
 assert.ok(html.includes('frame-src data: blob:'),'dooc changed its offline frame policy')
 assert.match(html,/^<!doctype html><html lang="\w+"/)
 return html.replace(/<html lang="\w+"/,`<html lang="${tag[language]}"`).replace(place,()=>place+menu(language)).replace('<body',()=>change+'<body')
}

// Runs in the page: picks a language and puts its document in place of the page.
const open=`(async()=>{
 const codes=${JSON.stringify(languages)},tags=${JSON.stringify(tag)},key='vrcq-guide:language'
 const url=new URL(location.href)
 let saved
 try{saved=localStorage.getItem(key)}catch{}
 const old=${legacyEnglish}.test(url.hash)
 if(old)url.hash=url.hash.replace(${legacyEnglish},'#/')
 const asked=url.searchParams.get('lang')
 const wanted=[asked,old&&'eng',saved,...navigator.languages.map(item=>codes.find(code=>tags[code]===item.split('-')[0]))]
 const language=wanted.find(code=>codes.includes(code))??${JSON.stringify(source)}
 if(old)url.searchParams.set('lang',language)
 if(url.href!==location.href)history.replaceState(null,'',url)
 // Only a choice is kept. dooc reads the language of its own controls from the second key.
 try{
  if(asked===language)localStorage.setItem(key,language)
  localStorage.setItem('docs:ui-language',language)
 }catch{}
 const bytes=Uint8Array.from(atob(document.getElementById(language).textContent),letter=>letter.charCodeAt(0))
 let html=await new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'))).text()
 // The homepage permits same-origin framing only. Keep the downloaded guide offline.
 const hosted=location.origin==='https://vrcq.dev'&&window===top
 if(hosted)html=html.replace('frame-src data: blob:',"frame-src 'self' data: blob:")
 document.open()
 document.write(html)
 document.close()
 if(hosted)document.addEventListener('docs:page-shown',()=>{
  if(document.body.dataset.documentPath!=='/website'||!navigator.onLine)return
  const article=document.querySelector('main [data-reading-path="/website"] article, main > article')
  const link=article?.querySelector('a:has(> img)')
  if(!link||link.origin!==location.origin||article.querySelector('iframe'))return
  const frame=document.createElement('iframe')
  frame.title='vrcq.dev'
  frame.src=link.href
  // Use the reader's full width so the desktop demo fits beside its introduction.
  const gutter=getComputedStyle(article.closest('main')).paddingInlineStart
  frame.style.cssText='margin-inline:-'+gutter+';width:calc(100% + 2 * '+gutter+');height:calc(100dvh - 132px);min-height:380px;border:0'
  frame.hidden=true
  frame.onload=()=>{
   if(!frame.contentDocument?.querySelector('main h1'))return
   article.style.maxWidth='none'
   const section=article.closest('.reading-section')
   if(section)section.style.maxWidth='none'
   frame.hidden=false
   link.hidden=true
  }
  link.after(frame)
 })
})()`

const temporary=languages.map(()=>fs.mkdtempSync(join(tmpdir(),'vrcq-guide-')))
try{
 const documents=languages.map((language,i)=>{
  const html=localized(exported(language,temporary[i]!),language)
  return `<script type="application/octet-stream" id="${language}">${gzipSync(html,{level:9}).toString('base64')}</script>`
 })
 fs.mkdirSync('build/docs',{recursive:true})
 fs.writeFileSync('build/docs/index.html',`<!doctype html><html lang="${tag[source!]}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="color-scheme" content="light dark"><title>VRCQ Guide</title></head><body><noscript>Turn on JavaScript to read this guide.</noscript>
${documents.join('\n')}
<script>${open}</script>
</body></html>
`)
}finally{for(const work of temporary)fs.rmSync(work,{recursive:true})}
