// Captures d'écran de l'application pour le site (WebP, clair et sombre, français et anglais), sur l'espace
// « Looty Démo » régénéré à chaque lancement par la commande backend `seed-demo` (dates du jour).
//   CHROMIUM=<chemin> node site/tools/screenshots.mjs [dossier-de-sortie] [fr|en] [dark|light] [écran…]
// LOOTY : adresse de Looty (défaut http://localhost:13095), avec LOOTY_DEV_LOGIN=true côté backend.
// Écrans : home, board, doc, calendar, announcements, notebook, et les écrans téléphone phone-home, phone-tasks, phone-doc,
// phone-board (fenêtre de 360 x 800 : l'app Android est cette même interface dans une WebView).
// LOOTY_DEMO=1 : entre par le mode démo du serveur (voir demo-mode.mjs) au lieu de seed-demo.
// LOOK : thème(s), séparés par des virgules, ou « all » pour les dix thèmes du site (THEME_IDS de site/web/src/themeCss.ts) ;
// défaut nocturne. Nocturne garde les noms historiques (board-dark-fr.webp), les autres : board-sumi-dark-fr.webp.
// SEED : commande qui génère le jeu de données (défaut : backend/target/debug/backend seed-demo, lancé depuis
// backend/ avec DATABASE_URL), par exemple « docker exec looty-backend /app/backend seed-demo ».
import { chromium } from 'playwright-core'
import { execSync } from 'node:child_process'
import fs from 'node:fs'
import { fileURLToPath } from 'node:url'
import { DEMO_MODE, appearanceScript, hideDemoBanner, enterDemo, firstBoard } from './demo-mode.mjs'
const { CHROMIUM } = process.env
const B = process.env.LOOTY || 'http://localhost:13095'
const out = process.argv[2] || 'site/web/public/shots'
const langs = (process.argv[3] || 'en,fr').split(','), themes = (process.argv[4] || 'dark,light').split(',')
const only = process.argv.slice(5)
const backendDir = fileURLToPath(new URL('../../backend/', import.meta.url))
const seed = process.env.SEED || `${backendDir}target/debug/backend seed-demo`
const NO_COLLAB = !!process.env.NO_COLLAB
const allLooks = [...fs.readFileSync(new URL('../web/src/themeCss.ts', import.meta.url), 'utf8').match(/THEME_IDS = \[([^\]]+)\]/)[1].matchAll(/'(\w+)'/g)].map((m) => m[1])
const looks = (process.env.LOOK || 'nocturne') === 'all' ? allLooks : (process.env.LOOK || 'nocturne').split(',')
const demo = DEMO_MODE ? null : JSON.parse(execSync(`${seed} ${langs.join(' ')}`, { cwd: backendDir, env: process.env }).toString())
const screens = ({ workspace, board, launch }) => ({
  home: `/w/${workspace}`,
  board: `/w/${workspace}/board/${board}`,
  // NO_COLLAB=1 : pas de serveur de collaboration derrière le Looty capturé, l'éditeur resterait « hors ligne » : le
  // document est alors montré dans sa vue de lecture (même contenu, mêmes polices du thème).
  doc: `/w/${workspace}/${NO_COLLAB ? 'read' : 'doc'}/${launch}`,
  calendar: `/w/${workspace}/calendar`,
  announcements: `/w/${workspace}/announcements`,
  'phone-home': `/w/${workspace}`,
  'phone-tasks': `/w/${workspace}/my-tasks`,
  'phone-doc': `/w/${workspace}/${NO_COLLAB ? 'read' : 'doc'}/${launch}`,
  'phone-board': `/w/${workspace}/board/${board}`,
  notebook: async (page) => {
    // Le notebook Pyodide du jeu de données, avec ses sorties (exécutées avant la capture).
    const list = await page.evaluate(async (w) => (await fetch(`/api/workspaces/${w}/projects`)).json(), workspace)
    return `/w/${workspace}/projects/${(Array.isArray(list) ? list : list.projects).find((p) => p.kind === 'notebook').id}`
  },
})
fs.mkdirSync(out, { recursive: true })
const browser = await chromium.launch({ executablePath: CHROMIUM, args: ['--no-sandbox'] })
async function toWebp(page, png, width, quality) {
  return page.evaluate(async ({ b64, width, quality }) => {
    const img = new Image(); img.src = 'data:image/png;base64,' + b64; await img.decode()
    const w = Math.min(width, img.width), h = Math.round(img.height * (w / img.width))
    const c = document.createElement('canvas'); c.width = w; c.height = h
    const g = c.getContext('2d'); g.imageSmoothingQuality = 'high'; g.drawImage(img, 0, 0, w, h)
    return c.toDataURL('image/webp', quality).split(',')[1]
  }, { b64: png.toString('base64'), width, quality })
}
for (const look of looks) for (const lang of langs) for (const theme of themes) {
  const admin = DEMO_MODE ? null : demo[lang].characters.find((c) => c.role === 'admin')
  for (const phone of [false, true]) {
  if (only.length && !only.some((n) => n.startsWith('phone-') === phone)) continue
  const ctx = await browser.newContext({ viewport: phone ? { width: 360, height: 800 } : { width: 1560, height: 960 }, deviceScaleFactor: 1.5, locale: lang === 'fr' ? 'fr-FR' : 'en-US', timezoneId: 'Europe/Paris', isMobile: phone, hasTouch: phone })
  await ctx.addInitScript(appearanceScript, [lang, theme, look])
  if (DEMO_MODE) await ctx.addInitScript(hideDemoBanner)
  const page = await ctx.newPage()
  // Profil, langue et modes d'affichage : déjà réglés par seed-demo (ou par le mode démo).
  let ids = demo && demo[lang]
  if (DEMO_MODE) { ids = await enterDemo(page, B, 'maya', lang); ids.board = await firstBoard(page, B, ids.workspace) }
  else { await page.goto(`${B}/api/auth/dev-login?email=${encodeURIComponent(admin.email)}&redirect=/`); await page.waitForTimeout(800) }
  // Fenêtre « Nouveautés » masquée pour la version du serveur capturé (qui peut différer de celle de SEED).
  await page.evaluate(async () => {
    const { version } = await (await fetch('/api/health')).json()
    await fetch('/api/user/releases/seen', { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ version }) })
  })
  for (const [name, target] of Object.entries(screens(ids))) {
    if ((only.length && !only.includes(name)) || name.startsWith('phone-') !== phone) continue
    const path = typeof target === 'function' ? await target(page) : target
    await page.goto(B + path, { waitUntil: 'load' }); await page.waitForTimeout(name === 'doc' ? 5000 : name === 'calendar' ? 6000 : 3500)
    if (name === 'notebook') {
      for (const i of [1, 2, 3]) {
        const cell = page.locator('.nb .cell').nth(i)
        await cell.locator('.cm-content').click(); await page.keyboard.press('Shift+Enter')
        await cell.locator('.cell-prompt', { hasText: /\d/ }).waitFor({ timeout: 180000 })
      }
      await page.waitForTimeout(1500)
    }
    if (!NO_COLLAB && (name === 'doc' || name === 'phone-doc')) await page.waitForFunction(() => !/Connecting|Connexion/.test(document.body.innerText) && (document.querySelector('.ProseMirror')?.innerText.length || 0) > 40, null, { timeout: 60000 }).then(() => page.waitForTimeout(1200)).catch(() => console.warn('document non synchronisé :', lang, theme))
    // Première visite de l’accueil : fenêtre « Personnaliser » à valider.
    const keep = page.getByRole('button', { name: /Save my home|Enregistrer mon accueil|Enregistrer/ })
    if (name === 'home' && await keep.count()) { await keep.first().click(); await page.waitForTimeout(1200) }
    // Le thème est forcé après le chargement (le profil du serveur peut en choisir un autre) : jetons, polices et classe clair/sombre.
    await page.evaluate(async ([look, mode]) => {
      const d = document.documentElement
      d.dataset.look = look; d.dataset.accent = 'theme'
      d.classList.toggle('dark', mode === 'dark'); d.classList.toggle('light', mode === 'light')
      await document.fonts.ready
    }, [look, theme])
    await page.waitForTimeout(700)
    const png = await page.screenshot({ type: 'png' })
    const webp = await toWebp(page, png, phone ? 540 : 1800, 0.82)
    const tag = look === 'nocturne' ? '' : `${look}-`
    const file = name.startsWith('phone-') ? `${out}/phone-${name.slice(6)}-${tag}${theme}-${lang}.webp` : `${out}/${name}-${tag}${theme}-${lang}.webp`
    fs.writeFileSync(file, Buffer.from(webp, 'base64'))
    console.log(file, Math.round(fs.statSync(file).size / 1024) + ' KB')
    // Version 900 px (srcset) des écrans de bureau.
    if (!phone && /^(board|calendar|doc|home)$/.test(name)) fs.writeFileSync(file.replace('.webp', '-900.webp'), Buffer.from(await toWebp(page, png, 900, 0.8), 'base64'))
  }
  await ctx.close()
  }
}
await browser.close()
