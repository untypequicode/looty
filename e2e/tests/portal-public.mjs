// Portails (#618) : référencement choisi, et feuille de style libre permise par l'instance.
import { B, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

const s = await start('PortalPublic')
const { browser, alice, a, ws } = s
const portal = await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Chimie', default_view: 'portal' })
const base = `/api/workspaces/${ws}/portals/${portal.id}`
await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Accueil', content: '<p>Les cours de chimie de la promo.</p>', parent_id: portal.id })
const publish = async () => { const p = await a(`${base}/preview`, 'POST', { exclude: [] }); return (await a(`${base}/publish`, 'POST', { exclude: [], digest: p.digest })).url }
const path = new URL(await publish()).pathname
const v = await (await browser.newContext()).newPage()
const meta = (n) => v.locator(`meta[name=${n}]`).getAttribute('content')
const visit = async () => { await v.goto(B + path); await v.waitForSelector('.psite-head h1, .psite-gate, form') }
await visit()
ok('search engines are asked to stay away', await until(async () => (await meta('robots')) === 'noindex, nofollow'))

await alice.goto(`${B}/w/${ws}/doc/${portal.id}?tab=access`)
await alice.click('[data-testid=portal-indexed]')
await alice.getByRole('dialog').getByRole('button', { name: /Rendre trouvable|Let anyone find it/ }).click()
ok('indexing is a confirmed choice', await until(async () => (await a(base)).indexed === true))
await visit()
ok('the page then welcomes them', await until(async () => (await meta('robots')) === 'index, follow' && (await meta('description')) === 'Les cours de chimie de la promo.' && (await v.locator('link[rel=canonical]').count()) === 1))

await alice.goto(`${B}/w/${ws}/doc/${portal.id}?tab=look`)
await alice.waitForSelector('#pz-foot')
ok('no CSS unless the instance allows it', (await alice.locator('[data-testid=portal-css]').count()) === 0)
const settings = await a('/api/admin/settings')
await a('/api/admin/settings', 'PUT', { ...settings, portals_custom_css: true })
await alice.reload()
const css = alice.locator('[data-testid=portal-css]')
const save = () => alice.locator('.lk-save').click()
// Réseau lent : la saisie ne doit se perdre ni au refus, ni si on corrige pendant le rechargement.
await alice.route(`**${base}`, async (r) => { if (r.request().method() === 'GET') await new Promise((f) => setTimeout(f, 1200)); await r.continue() })
await css.fill("@import url('https://example.org/a.css');")
await save()
ok('a style sheet that loads something is refused, and kept to be corrected', await until(async () => (await alice.locator('body').innerText()).match(/feuille de style est refusée|style sheet is refused/)) && (await css.inputValue()).startsWith('@import'))
await css.fill('.psite-head h1 { color: rgb(1, 2, 3); }')
await alice.waitForTimeout(2000)
ok('a correction typed meanwhile is kept', (await css.inputValue()).includes('rgb(1, 2, 3)'))
await alice.unroute(`**${base}`)
await save()
ok('a sound one is saved', await until(async () => (await a(base)).appearance.css.includes('rgb(1, 2, 3)')))
await publish()
const colour = () => v.locator('.psite-head h1').evaluate((e) => getComputedStyle(e).color)
await visit()
ok('visitors see it', await until(async () => (await colour()) === 'rgb(1, 2, 3)'))
await a(`${base}/access`, 'PUT', { mode: 'password', password: crypto.randomUUID() })
await v.goto(B + path)
ok('never on the password screen', await until(async () => (await v.locator('input').count()) > 0) && !(await v.content()).includes('rgb(1, 2, 3)'))
ok('a closed portal is no longer indexed', (await a(base)).indexed === false && (await meta('robots')) === 'noindex, nofollow')
await a('/api/admin/settings', 'PUT', settings)
await s.done()
