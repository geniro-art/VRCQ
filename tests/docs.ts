// Checks the guide: links, page tree, and that the English edition matches the Japanese one.
import {spawnSync} from 'node:child_process'
import assert from 'node:assert/strict'
import fs from 'node:fs'

const read=(path:string)=>fs.readFileSync(path,'utf8')
const files=(folder:string)=>fs.readdirSync(folder).sort()
const [ja,en]=['docs','docs/en'] as const

const pages=files(ja).filter(name=>name.endsWith('.md'))
assert.deepEqual(files(en).filter(name=>name.endsWith('.md')),pages,'Both editions need the same pages')
for(const folder of ['icons','images/ui','themes/dark/images/ui'])
 assert.deepEqual(files(`${en}/${folder}`),files(`${ja}/${folder}`),`Both editions need the same files in ${folder}`)
for(const name of files(`${ja}/icons`))
 assert.equal(read(`${en}/icons/${name}`),read(`${ja}/icons/${name}`),`Copy icons/${name} to docs/en`)

// Everything that does not depend on the language has to agree.
const shape=(text:string)=>({
 headings:[...text.matchAll(/^#+(?= )/gm)].map(match=>match[0]),
 blocks:[...text.matchAll(/^```\w+/gm)].map(match=>match[0]),
 images:[...text.matchAll(/^!\[.+\]\((.+)\)$/gm)].map(match=>match[1]),
 rows:[...text.matchAll(/^\|/gm)].length,
 links:[...new Set([...text.matchAll(/(?<!!)\[[^\]]+\]\(([^)]+)\)/g)].map(match=>match[1]))].sort()
})
for(const page of pages)assert.deepEqual(shape(read(`${en}/${page}`)),shape(read(`${ja}/${page}`)),`${page} differs between editions`)

for(const folder of [ja,en]){
 const {stdout}=spawnSync('node_modules/.bin/dooc',['check',`${folder}/dooc.yaml`,'--ignore','language'],{encoding:'utf8'})
 assert.deepEqual(JSON.parse(stdout).diagnostics,[],`Fix the problems in ${folder}`)
}
console.log('PASS guide links and editions',pages.length,'pages')
