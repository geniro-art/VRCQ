// Builds the guide that ships with VRCQ: one HTML file with both languages.
// dooc exports only the source language, so Japanese and English become two parts of one document.
import {spawnSync} from 'node:child_process'
import {tmpdir} from 'node:os'
import {join,resolve} from 'node:path'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const ja='docs/locales/jpn'
const titles=JSON.parse(fs.readFileSync(`${ja}/titles.json`,'utf8')) as Record<string,string>
// index.dooc.yaml only serves dooc.yaml at the top of the repository.
const manifests=fs.readdirSync('docs').filter(name=>name.endsWith('dooc.yaml')&&name!=='index.dooc.yaml')
const pages=(folder:string)=>fs.readdirSync(folder).filter(name=>name.endsWith('.md'))
const languages=(text:string,code:string)=>{
 assert.match(text,/default_lang: eng\n  languages: .+/)
 return text.replace(/default_lang: eng\n  languages: .+/,`default_lang: ${code}\n  languages: [${code}]`)
}

// Outside the repository, whose ignore rules cover build/.
const work=fs.mkdtempSync(join(tmpdir(),'vrcq-guide-'))
try{
 for(const [folder,source] of [[work,ja],[join(work,'en'),'docs']] as const){
  fs.mkdirSync(folder,{recursive:true})
  for(const name of ['icons','images','themes'])fs.cpSync(`docs/${name}`,join(folder,name),{recursive:true})
  for(const name of pages(source))fs.copyFileSync(`${source}/${name}`,join(folder,name))
 }
 for(const name of manifests){
  const manifest=fs.readFileSync(`docs/${name}`,'utf8')
  fs.writeFileSync(join(work,'en',name),languages(manifest,'eng'))
  const japanese=languages(manifest,'jpn').replace(/title: [^\n{]+(\n\s+url: ([^\n]+?)(?:\.md|\.dooc\.yaml)\n)/g,(_,rest:string,page:string)=>{
   assert.ok(titles[page],`Add ${page} to ${ja}/titles.json`)
   return `title: ${titles[page]}${rest}`
  })
  const english='    - document:\n        title: English\n        url: en/dooc.yaml\n        icon: icons/worlds.svg\n'
  fs.writeFileSync(join(work,name),name==='dooc.yaml'?japanese.trimEnd()+'\n'+english:japanese)
 }
 fs.mkdirSync('build/docs',{recursive:true})
 const {status}=spawnSync(resolve('node_modules/.bin/dooc'),['reader','embed',join(work,'dooc.yaml'),resolve('build/docs'),'--url-preview','embed'],{stdio:'inherit'})
 assert.equal(status,0,'dooc could not build the guide')
 assert.ok(!fs.readFileSync('build/docs/index.html','utf8').includes(work),'The guide contains a local path')
}finally{fs.rmSync(work,{recursive:true})}
