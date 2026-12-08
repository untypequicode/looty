// Images d'aperçu pour les réseaux sociaux (1200×630, PNG) : site/web/public/og-<langue>.png
//   CHROMIUM=<chemin> node site/tools/og.mjs
// Thème Nocturne (sombre), la marque fixe de Looty et une vraie capture de l'app (site/web/src/og/app-<langue>.png,
// la même que celle des images /og/<page>.png, voir site/web/src/pages/og/[...slug].png.ts).
import { chromium } from 'playwright-core'
import fs from 'node:fs'
const pub = new URL('../web/public/', import.meta.url).pathname
const shot = (lang) => 'data:image/png;base64,' + fs.readFileSync(new URL(`../web/src/og/app-${lang}.png`, import.meta.url)).toString('base64')
// Police Inter (paquet du site) : même rendu que les pages.
const inter = 'data:font/woff2;base64,' + fs.readFileSync(new URL('../web/node_modules/@fontsource-variable/inter/files/inter-latin-wght-normal.woff2', import.meta.url)).toString('base64')
// Marque fixe de Looty : l'astérisque dans sa tuile (le même dessin que l'icône du bureau), jamais recolorée par un thème.
const logo = 'data:image/svg+xml;base64,' + fs.readFileSync(`${pub}favicon.svg`).toString('base64')
const text = {
  en: ['Tasks, documents and calendar', 'for your team, in one calm place.', 'Free and self-hosted, with apps for Android, Linux and Windows'],
  fr: ['Tâches, documents et agenda', 'pour votre équipe, au même endroit.', 'Libre et auto-hébergé, avec des applications Android, Linux et Windows'],
}
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM, args: ['--no-sandbox'] })
const page = await browser.newPage({ viewport: { width: 1200, height: 630 } })
for (const lang of ['en', 'fr']) {
  const [l1, l2, foot] = text[lang]
  await page.setContent(`<!doctype html><html><head><style>
    /* Jetons de Nocturne (sombre), voir DESIGN.md : fond, texte, texte secondaire, accent lisible sur fond sombre. */
    :root { --bg: #0c0d10; --text: #edeef2; --text-2: #a3a6b3; --accent-text: #a3a7ff; --line: rgba(255,255,255,.12); }
    @font-face { font-family: 'Inter'; src: url(${inter}) format('woff2'); font-weight: 100 900; }
    body { margin: 0; width: 1200px; height: 630px; overflow: hidden; background: var(--bg); color: var(--text); font-family: 'Inter', system-ui, sans-serif; position: relative; }
    .copy { position: absolute; left: 72px; top: 64px; width: 540px; }
    .brand { display: flex; align-items: center; gap: 16px; font-size: 36px; font-weight: 650; letter-spacing: -.02em; } .brand img { width: 56px; height: 56px; }
    h1 { font-size: 58px; line-height: 1.06; letter-spacing: -.035em; margin: 52px 0 0; font-weight: 700; }
    h1 em { font-style: normal; color: var(--accent-text); }
    p { position: absolute; left: 72px; bottom: 60px; width: 520px; margin: 0; color: var(--text-2); font-size: 24px; line-height: 1.4; font-weight: 450; }
    .shot { position: absolute; left: 660px; top: 98px; width: 760px; border-radius: 14px 0 0 14px; border: 1px solid var(--line); box-shadow: 0 30px 80px -20px rgba(0,0,0,.8); display: block; }
  </style></head><body>
    <div class="copy"><div class="brand"><img src="${logo}">Looty</div><h1>${l1}<br><em>${l2}</em></h1></div>
    <p>${foot}</p><img class="shot" src="${shot(lang)}"></body></html>`)
  await page.evaluate(() => document.fonts.ready)
  await page.screenshot({ path: `${pub}og-${lang}.png` })
  console.log(`${pub}og-${lang}.png`)
}
await browser.close()
