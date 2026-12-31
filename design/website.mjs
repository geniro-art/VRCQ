// Refresh the linked homepage previews without making guide builds depend on the network.
import {chromium} from 'playwright'
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs'
import {join} from 'node:path'
import assert from 'node:assert/strict'

const browser = await chromium.launch()
try {
  for (const lang of ['en','ja']) {
    const locale = lang === 'ja' ? 'locales/jpn' : '.'
    const source = readFileSync(join('docs', locale, 'website.md'), 'utf8')
    const url = lang === 'ja' ? 'https://vrcq.dev/' : 'https://vrcq.dev/en/'
    const page = await browser.newPage({
      locale: lang, viewport: {width:1280, height:1040}, colorScheme:'light', reducedMotion:'reduce'
    })
    const response = await page.goto(url)
    assert.ok(response.ok() && page.url() === url, url)
    await page.locator('main h1').first().waitFor()
    await page.evaluate(() => Promise.all([...document.querySelectorAll('main section:first-child img[src]')].map(i => i.decode())))
    const {y} = await page.locator('#features').boundingBox()
    const image = await page.screenshot({type:'jpeg', quality:91, animations:'disabled',
      clip:{x:0, y:0, width:1280, height:Math.round(y)}})
    await page.close()

    // The repository and guide manifests resolve paths from different roots.
    writeFileSync(join(locale, 'website.md'), source.replace('src="images/', 'src="docs/images/'))
    for (const base of new Set(['docs',join('docs',locale),join(locale,'docs')])) {
      const folder = join(base,'images/site')
      mkdirSync(folder, {recursive:true})
      writeFileSync(join(folder,`home-${lang}.jpg`), image)
    }
  }
} finally {
  await browser.close()
}
