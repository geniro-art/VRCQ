// Checks every document: links, page trees, and that translations match their English source.
import {spawnSync} from 'node:child_process'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const read=(path:string)=>fs.readFileSync(path,'utf8')
const files=(folder:string)=>fs.readdirSync(folder).sort()
const [en,ja]=['docs','docs/locales/jpn'] as const

const pages=files(en).filter(name=>name.endsWith('.md'))
assert.deepEqual(files(ja).filter(name=>name.endsWith('.md')),pages,'Both languages need the same pages')
assert.deepEqual(Object.keys(JSON.parse(read(`${ja}/titles.json`))).sort(),pages.map(name=>name.slice(0,-3)).sort(),'titles.json needs every page')
for(const folder of ['images','themes/dark/images'])
 assert.deepEqual(files(`${en}/${folder}/ui-ja`),files(`${en}/${folder}/ui`),`Both languages need the same files in ${folder}`)
// GitHub resolves images from the page, and dooc from docs/.
assert.deepEqual(files(`${ja}/images/ui-ja`),files(`${en}/images/ui-ja`))
for(const name of files(`${en}/images/ui-ja`))
 assert.ok(fs.readFileSync(`${ja}/images/ui-ja/${name}`).equals(fs.readFileSync(`${en}/images/ui-ja/${name}`)),`Copy images/ui-ja/${name} to ${ja}`)

// Everything that does not depend on the language has to agree.
const shape=(text:string)=>({
 headings:[...text.matchAll(/^#+(?= )/gm)].map(match=>match[0]),
 blocks:[...text.matchAll(/^```\w+/gm)].map(match=>match[0]),
 images:[...text.matchAll(/^!\[.+\]\((.+)\)$/gm)].map(match=>match[1]!.replace('images/ui-ja/','images/ui/')),
 rows:[...text.matchAll(/^\|/gm)].length,
 links:[...new Set([...text.matchAll(/(?<!!)\[[^\]]+\]\(([^)]+)\)/g)].map(match=>match[1]))].sort()
})
for(const page of pages)assert.deepEqual(shape(read(`${ja}/${page}`)),shape(read(`${en}/${page}`)),`${page} differs between languages`)

// READMEs link to other languages, so compare only their structure.
const outline=(text:string)=>{const {headings,rows}=shape(text);return {headings,rows,pictures:[...text.matchAll(/<img /g)].length}}
for(const language of files('locales'))
 assert.deepEqual(outline(read(`locales/${language}/README.md`)),outline(read('README.md')),`README.md differs in ${language}`)

// Both trees list the same chapters, after the overview.
const chapters=(manifest:string)=>[...read(manifest).matchAll(/url: (?:docs\/)?(\S+)\.dooc\.yaml/g)].map(match=>match[1]!)
assert.deepEqual(chapters('dooc.yaml'),['index',...chapters('docs/dooc.yaml')],'dooc.yaml and docs/dooc.yaml need the same chapters')

for(const manifest of ['dooc.yaml','docs/dooc.yaml']){
 const {stdout}=spawnSync('node_modules/.bin/dooc',['check',manifest,'--ignore','language'],{encoding:'utf8'})
 const problems=JSON.parse(stdout).diagnostics.filter((item:{severity:string})=>item.severity!=='info')
 assert.deepEqual(problems,[],`Fix the problems in ${manifest}`)
}
console.log('PASS documents and translations',pages.length,'pages')
