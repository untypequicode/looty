// Portails (#618) : commentaires affichés après validation, contributions lues par qui compose.
import { B, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

const s = await start('PortalMessages')
const { browser, alice, a, ws } = s
const portal = await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Biologie', default_view: 'portal' })
const base = `/api/workspaces/${ws}/portals/${portal.id}`
await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Accueil', content: '<p>Les cours.</p>', parent_id: portal.id })
const p = await a(`${base}/preview`, 'POST', { exclude: [] })
const path = new URL((await a(`${base}/publish`, 'POST', { exclude: [], digest: p.digest })).url).pathname
const v = await (await browser.newContext({ viewport: { width: 1200, height: 850 } })).newPage()
const errors = []
v.on('pageerror', (e) => errors.push(e.message))
const visit = async () => { await v.goto(B + path); await v.waitForSelector('.psite-head h1') }
await visit()
ok('nothing can be sent by default', (await v.locator('[data-testid=portal-comment-list], [data-testid=portal-contribute]').count()) === 0)

await alice.goto(`${B}/w/${ws}/doc/${portal.id}?tab=messages`)
await alice.click('[data-testid=portal-comments]')
await until(async () => (await a(base)).comments)
await alice.click('[data-testid=portal-contributions]')
ok('both are options', await until(async () => { const x = await a(base); return x.comments && x.contributions }))

await visit()
await v.getByRole('button', { name: /Écrire un commentaire|Write a comment/ }).click()
await v.locator('.sc input[type=text]').first().fill('Zoé')
await v.locator('.sc textarea').fill('Merci <b>beaucoup</b>')
await v.locator('.sc button[type=submit]').click()
ok('a comment is sent, and said to wait', await until(async () => (await v.locator('.sf-ok').count()) === 1))
await visit()
ok('it does not show yet', !(await v.locator('.sc').innerText()).includes('beaucoup'))

await v.click('[data-testid=portal-contribute]')
const dialog = v.getByRole('dialog')
await dialog.locator('textarea').fill('Mes fiches de révision')
await dialog.locator('[data-testid=portal-form-file]').setInputFiles({ name: 'fiches.txt', mimeType: 'text/plain', buffer: Buffer.from('ATP') })
await dialog.locator('button[type=submit]').click()
ok('a contribution is sent with its file', await until(async () => (await dialog.locator('.sf-ok').count()) === 1))

const rows = alice.locator('[data-testid=portal-message]')
ok('both arrive live, counted in the tab', await until(async () => (await rows.count()) === 2 && (await alice.locator('.pz-tabs').innerText()).includes('(2)')))
await rows.filter({ hasText: 'Zoé' }).getByRole('button', { name: /^(Afficher|Show)$/ }).click()
await until(async () => (await a(base)).messages_pending === 1)
await rows.filter({ hasText: 'fiches.txt' }).getByRole('button', { name: /Ajouter au portail|Add to the portal/ }).click()
ok('the file joins the content', await until(async () => (await a(base)).nodes.some((n) => n.kind === 'file')))
await visit()
ok('the approved comment shows, as plain text', await until(async () => (await v.locator('.sc-body').innerText()) === 'Merci <b>beaucoup</b>'))
ok('the file is not online before publishing', !(await v.locator('.psite-side').innerText()).includes('fiches'))
await alice.goto(`${B}/w/${ws}/inbox`)
ok('whoever published is told', await until(async () => /Biologie/.test(await alice.locator('body').innerText())))
await v.setViewportSize({ width: 360, height: 780 })
await v.getByRole('button', { name: /Écrire un commentaire|Write a comment/ }).click()
ok('it fits a phone', await v.evaluate(() => document.documentElement.scrollWidth <= 360))
await s.done()
ok('no script error for the visitor', errors.length === 0, errors.join(' | '))
