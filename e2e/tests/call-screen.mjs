// Écran d'appel de l'application Android (/w/…/call/…) : la page ne contient que l'appel, rejoint la salle toute seule, se
// réduit à une tuile dans une petite fenêtre et rend la main quand on raccroche. L'application est simulée (window.LootyApp).
// Les écrans natifs lisent les présents par /api/calls/…/people.
import { chromium } from 'playwright-core'
import { B, WS, ok, login, api, failed } from '../lib/index.mjs'

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM || undefined,
  args: ['--no-sandbox', '--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream'],
})
const ctx = await browser.newContext({ viewport: { width: 390, height: 800 }, permissions: ['microphone', 'camera'] })
const p = await ctx.newPage()
const errors = []
p.on('pageerror', (e) => errors.push(e.message))
await login(p)
const page = await api(p, `/api/workspaces/${WS}/pages`, 'POST', { title: `Écran d’appel ${Date.now()}` })
const people = () => api(p, `/api/calls/page/${page.id}/people`)
const until = async (fn) => { for (let i = 0; i < 30; i++) { if (await fn()) return true; await p.waitForTimeout(200) } return false }
ok('personne avant l’appel', (await people()).people?.length === 0)
ok('page inconnue : refusée', (await api(p, '/api/calls/page/00000000-0000-4000-8000-000000000000/people')).status === 404)

const phone = await ctx.newPage()
phone.on('pageerror', (e) => errors.push(e.message))
await phone.addInitScript(() => {
  window.__lootyNative = true
  window.__lootyCaps = { screenShare: false }
  window.__posts = []
  window.LootyApp = { postMessage: (m) => window.__posts.push(JSON.parse(m)) }
})
const posted = (type) => phone.evaluate((t) => window.__posts.filter((m) => m.type === t), type)
await phone.goto(`${B}/w/${WS}/call/page/${page.id}?title=${encodeURIComponent('Point du lundi')}`)
ok('la page rejoint l’appel toute seule', await phone.locator('.cw').waitFor({ timeout: 20000 }).then(() => true, () => false))
ok('titre de la salle', (await phone.locator('.cw-head h1').innerText()) === 'Point du lundi')
ok('présent pour les écrans natifs', await until(async () => (await people()).people?.length === 1), JSON.stringify(await people()))
ok('l’application sait que l’appel est actif', await until(async () => (await posted('call')).some((m) => m.active)))

await phone.getByRole('button', { name: /^\s*(Minimize|Réduire)\s*$/ }).click()
ok('« Réduire » rend la main à l’application', (await posted('callMinimize')).length === 1 && (await phone.locator('.cw').count()) === 1)
await phone.setViewportSize({ width: 240, height: 135 })
ok('petite fenêtre : une seule tuile', await until(async () => (await phone.locator('.ct').count()) === 1 && !(await phone.locator('.cw').count())))
await phone.setViewportSize({ width: 390, height: 800 })
await phone.evaluate(() => window.dispatchEvent(new CustomEvent('looty:call-mute')))
ok('micro coupé depuis la notification', await until(async () => (await posted('call')).at(-1).muted === true))
await phone.evaluate(() => window.dispatchEvent(new CustomEvent('looty:call-hangup')))
ok('raccrocher ferme l’écran d’appel', await until(async () => (await posted('callClosed')).length === 1))
ok('plus personne après l’appel', await until(async () => (await people()).people?.length === 0))

// Bouton d'appel d'une page web ouverte dans l'application : c'est l'écran d'appel qui prend l'appel.
await phone.addInitScript(() => { window.__lootyCaps = { screenShare: false, callScreen: true } })
await phone.setViewportSize({ width: 1200, height: 800 })
await phone.goto(`${B}/w/${WS}/doc/${page.id}`, { waitUntil: 'networkidle' })
await phone.locator('.call-btn').click()
const [open] = await posted('openCall')
ok('le bouton d’une page web ouvre l’écran d’appel', open?.kind === 'page' && open.id === page.id && open.ws === WS && !(await phone.locator('.callbar').count()), JSON.stringify(open))

ok('aucune erreur page', !errors.length, errors.join(' | '))
await browser.close()
process.exit(failed() ? 1 : 0)
