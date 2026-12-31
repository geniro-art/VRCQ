// Refresh the checked-in artwork. Only this command needs the website checkout.
import {chromium} from 'playwright'
import {existsSync, mkdirSync, readFileSync, writeFileSync, readdirSync} from 'node:fs'
import {resolve} from 'node:path'
import {pathToFileURL} from 'node:url'

const website = resolve(process.argv[2] ?? '../vrcq-website')
const {icon} = await import(pathToFileURL(resolve(website, 'src/icons.mjs')))
const asset = file => readFileSync(resolve(website, 'static', file))
const photo = id => 'data:image/webp;base64,' + asset(`shots/result-${id}.webp`).toString('base64')
const cover = `<!doctype html>
<style>
  body { margin:0; height:100vh; color:white; font-family:'Ubuntu Sans',sans-serif;
    background:radial-gradient(ellipse at 69% 110%,#99501e 0%,transparent 58%),
      linear-gradient(118deg,#181b23 13%,#33271f 56%,#543621) }
  body::before { content:""; position:absolute; inset:0; opacity:.38;
    background:radial-gradient(#ffbd7266 1.2px,transparent 1.6px) 0 0/20px 20px;
    mask-image:linear-gradient(90deg,transparent,#000 49%) }
  header { position:absolute; top:142px; left:66px; display:flex; align-items:center;
    gap:22px; font-weight:800; font-size:116px; letter-spacing:-7px; line-height:1 }
  header svg { width:98px }
  aside { position:absolute; top:280px; left:191px; display:flex; align-items:center;
    color:#ffab4c; font:600 39px 'Ubuntu Sans'; gap:9px }
  .icon { width:36px; fill:none; stroke:currentColor; stroke-width:1.9;
    stroke-linejoin:round; stroke-linecap:round }
  img { position:absolute; border:7px solid #fffaf0; border-radius:22px;
    box-shadow:0 18px 40px #130e0b66 }
  .left { left:574px; top:106px; width:254px; height:234px; object-fit:cover; transform:rotate(-11deg) }
  .right { left:1146px; top:106px; width:246px; height:234px; object-fit:cover; object-position:19%; transform:rotate(10deg) }
  .front { left:761px; top:55px; width:440px }
  nav { position:absolute; top:338px; left:815px; display:flex; padding:10px;
    border:1px solid #ffffff66; border-radius:25px; color:#f5f4f2; background:#23212ae8;
    box-shadow:0 9px 28px #16111270; backdrop-filter:blur(16px) }
  nav svg { padding:12px 22px }
  nav svg:first-child { background:#ff9826; color:#211e20; border-radius:16px }
</style>
<header>${asset('logo.svg')}VRCQ</header>
<aside>vrcq.dev ${icon('external')}</aside>
<img class="left" src="${photo('deck')}">
<img class="right" src="${photo('worlds')}">
<img class="front" src="${photo('expressions')}">
<nav>${['expressions','pose','wardrobe','camera'].map(icon).join('')}</nav>`

// The same banner for the Unity package, with its own windows.
const shot = id => 'data:image/png;base64,' + readFileSync(resolve(website, '../vrcq-for-unity/docs/images', id + '.png')).toString('base64')
const unityCover = lang => cover.replace(/<header>[^]*$/, `<style>
  header { font-size:62px; letter-spacing:-3px; left:56px; top:160px }
  header svg { width:78px }
  aside { top:262px; left:156px; font-size:30px }
  img { width:auto !important; height:auto !important; object-fit:fill !important }
  .left { left:640px !important; top:62px !important; width:380px !important; transform:rotate(-6deg) }
  .right { left:1090px !important; top:58px !important; width:380px !important; transform:rotate(6deg) }
  .front { left:748px; top:122px; width:560px !important }
</style>
<header>${asset('logo.svg')}VRCQ for Unity</header>
<aside>vrcq.dev ${icon('external')}</aside>
<img class="left" src="${shot('shapekey-' + lang)}">
<img class="right" src="${shot('pose-' + lang)}">
<img class="front" src="${shot('overview-' + lang)}">`)

async function renderCover(cover) {
  const browser = await chromium.launch()
  try {
    const page = await browser.newPage({viewport:{width:1440, height:480}})
    await page.setContent(cover)
    await page.evaluate(() => Promise.all([...document.images].map(img => img.decode())))
    return await page.screenshot({type:'jpeg',quality:94})
  } finally {
    await browser.close()
  }
}

// GitHub resolves images from each translation, dooc from the owning manifest.
// Keep the same relative paths in both, including when the guide is offline.
function save(base, name, data) {
  const folder = resolve(base, 'images/site')
  mkdirSync(folder, {recursive:true})
  writeFileSync(resolve(folder, name), data)
}
// The features in the table of the README.
const grid = ['pose','camera','expressions','wardrobe','friends','worlds']
const banner = await renderCover(cover)
for (const base of ['docs','docs/locales/jpn']) {
  save(base, 'cover.jpg', banner)
  save(base, 'osc.svg', asset('art/osc.svg'))
  for (const lang of base === 'docs' ? ['en','ja'] : ['ja']) {
    for (const id of ['objects','shapeKeys','user',...grid])
      save(base, `${id}-${lang}.webp`, asset(`shots/${id}-${lang}.webp`))
    save(base, `unity-panel-${lang}.webp`, asset(`art/unity-panel-${lang}.webp`))
  }
}
for (const locale of readdirSync('locales')) {
  if (!existsSync(`locales/${locale}/README.md`)) continue
  const base = `locales/${locale}/docs`
  const lang = locale === 'jpn' ? 'ja' : 'en'
  save(base, 'cover.jpg', banner)
  for (const id of grid)
    save(base, `${id}-${lang}.webp`, asset(`shots/${id}-${lang}.webp`))
}
for (const lang of ['ja','en'])
  writeFileSync(resolve(website, '../vrcq-for-unity/docs/images', `cover-${lang}.jpg`), await renderCover(unityCover(lang)))
