// Portails (ADR 0028), étapes 3 et 4 : présentation, notebook et fichier chez le visiteur ; mot de passe et comptes.
import { B, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

const s = await start('PortalAccess')
const { browser, alice, a, ws } = s
const portal = await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Cours', default_view: 'portal' })
const base = `/api/workspaces/${ws}/portals/${portal.id}`
const nb = await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'TP Newton', project: { kind: 'notebook', template: 'starter' } })
const file = (await a(`/api/projects/${nb.project_id}`)).files.find((f) => f.path.endsWith('.ipynb'))
await a(`/api/projects/${nb.project_id}/files/${file.id}`, 'PUT', { content: JSON.stringify({ nbformat: 4, nbformat_minor: 5, metadata: {}, cells: [{ cell_type: 'markdown', metadata: {}, source: ['Soit $x_0$. ![dehors](https://example.com/x.png)'] }, { cell_type: 'code', metadata: {}, execution_count: 1, source: ['1 + 1'], outputs: [{ output_type: 'execute_result', execution_count: 1, metadata: {}, data: { 'text/plain': ['2'] } }] }] }) })
const deck = await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Exposé', default_view: 'slides' })
await alice.goto(`${B}/w/${ws}/doc/${deck.id}`)
await alice.waitForSelector('.rail-item')
// Une présentation n'est enregistrée qu'une fois modifiée.
await alice.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click({ timeout: 3000 }).catch(() => {})
await alice.locator('.rail-head .primary').click()
for (const p of [nb, deck]) await a(`${base}/nodes`, 'POST', { kind: 'page', target_id: p.id })
const keyOf = async () => (await a(`${base}/draft`)).nav.find((e) => e.title === 'Exposé').key
ok('the presentation is saved', await until(async () => !!(await a(`${base}/draft/items/${await keyOf()}`)).state, 60, 500))

// --- Fichier envoyé depuis la composition ---
await alice.goto(`${B}/w/${ws}/doc/${portal.id}`)
await alice.waitForSelector('[data-testid=portal-structure]')
await alice.locator('[data-testid=portal-files]').setInputFiles({ name: 'annales.zip', mimeType: 'application/zip', buffer: Buffer.from('PK annales') })
ok('an uploaded file joins the structure', await until(async () => (await alice.locator('[data-node]').count()) === 3))
const publish = async () => {
  const p = await a(`${base}/preview`, 'POST', { exclude: [] })
  return a(`${base}/publish`, 'POST', { exclude: [], digest: p.digest })
}
const { url } = await publish()
const path = new URL(url).pathname

const anonymous = async () => {
  const page = await (await browser.newContext({ viewport: { width: 390, height: 800 }, hasTouch: true, isMobile: true })).newPage()
  const outside = []
  page.on('request', (r) => { if (!r.url().startsWith(B) && !/^(data|blob):/.test(r.url())) outside.push(r.url()) })
  return { page, outside }
}
const go = async (page, title) => {
  await page.locator('.psite-bar button').first().click()
  await page.locator('.psite-side.open').getByRole('link', { name: title }).click()
  await until(async () => (await page.locator('.psite-head h1').innerText()) === title)
}
const v = await anonymous()
await v.page.goto(B + path)
await v.page.waitForSelector('.psite-head h1')
await go(v.page, 'TP Newton')
ok('the notebook shows its text, code and saved output', await until(async () => (await v.page.locator('[data-testid=nb-viewer] .katex').count()) > 0 && (await v.page.locator('[data-testid=nb-viewer]').innerText()).includes('1 + 1')))
ok('its outside image is not requested', v.outside.length === 0, v.outside.join(' '))
ok('its file is not offered for download', (await v.page.locator('[data-testid=pv-download]').count()) === 0)
await go(v.page, 'Exposé')
ok('the presentation is shown', await until(() => v.page.locator('[data-public-start]').isVisible()))
await go(v.page, 'annales.zip')
const [download] = await Promise.all([v.page.waitForEvent('download'), v.page.locator('.pc-dl').click()])
ok('the file downloads under its name', download.suggestedFilename() === 'annales.zip', download.suggestedFilename())

// --- Mot de passe ---
await alice.goto(`${B}/w/${ws}/doc/${portal.id}?tab=access`)
await alice.waitForSelector('.ac-modes')
await alice.locator('.ac-mode').nth(1).click()
await alice.fill('#ac-pw', 'promo-2026')
await alice.locator('.ac-pw button').click()
ok('the password is set', await until(async () => (await a(base)).access.mode === 'password'))
const p = await anonymous()
await p.page.goto(B + path)
await p.page.waitForSelector('#gt-pw')
ok('the gate says nothing of the portal', !/Cours|TP Newton/.test(await p.page.locator('body').innerText()) && !(await p.page.title()).includes('Cours'))
await p.page.fill('#gt-pw', 'faux-code')
await p.page.keyboard.press('Enter')
ok('a wrong password is refused', await until(() => p.page.locator('.gt-err').isVisible()))
await p.page.fill('#gt-pw', 'promo-2026')
await p.page.keyboard.press('Enter')
ok('the right one opens the portal', await until(() => p.page.locator('.psite-head h1').isVisible()))
await p.page.reload()
ok('and is remembered on this device', await until(() => p.page.locator('.psite-head h1').isVisible()))

// --- Comptes choisis ---
const bob = await s.person('bob-portal@x.io')
const eve = await s.person('eve-portal@x.io')
await a(`${base}/access`, 'PUT', { mode: 'accounts', scope: 'chosen', users: [bob.id], groups: [] })
await p.page.reload()
ok('without an account: sign in', await until(() => p.page.getByRole('button', { name: /Connexion|Sign in|Log in/ }).isVisible()))
await bob.page.goto(B + path)
ok('a chosen person enters', await until(() => bob.page.locator('.psite-head h1').isVisible()))
await eve.page.goto(B + path)
ok('another account does not', await until(() => eve.page.getByText(/Vous n’avez pas accès|do not have access/).isVisible()))
await s.done()
