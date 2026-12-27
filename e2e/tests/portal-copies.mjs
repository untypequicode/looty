// Portails (ADR 0028) : date de fin, visites, archive à télécharger et lecture hors ligne.
import { createRequire } from 'node:module'
import { readFileSync, mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { mkdirSync, writeFileSync } from 'node:fs'
import { B, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'
const JSZip = createRequire(new URL('../../frontend/package.json', import.meta.url))('jszip')

const s = await start('PortalCopies')
const { browser, alice, a, ws } = s
const portal = await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Physique', default_view: 'portal' })
const base = `/api/workspaces/${ws}/portals/${portal.id}`
const home = await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Accueil', content: '<h2>Ondes</h2><p>La célérité vaut <span data-type="math-inline" latex="c = \\lambda f"></span></p><div data-type="mermaid"><pre>graph TD\n  A[Source] --&gt; B[Onde]</pre></div>', parent_id: portal.id })
await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Suite : optique ?', content: `<p>Voir <a href="/w/${ws}/doc/${home.id}">l’accueil</a></p>`, parent_id: portal.id })
await a(base) // range les pages propres avant ce qui suit
const qcm = await a('/api/study/sets', 'POST', { title: 'QCM', kind: 'qcm', workspace_id: ws, items: [{ type: 'single', prompt: 'Unité de f ?', choices: [{ id: 'a', text: 'Hertz' }, { id: 'b', text: 'Mètre' }], answer: { choice: 'a' }, explanation: 'Un cycle par seconde.' }] })
await a(`${base}/nodes`, 'POST', { kind: 'study', target_id: qcm.id })
await alice.evaluate(async (u) => { const f = new FormData(); f.append('file', new File(['mesures;1;2'], 'mesures.csv')); await fetch(u, { method: 'POST', body: f, credentials: 'include' }) }, `${base}/files`)
const p = await a(`${base}/preview`, 'POST', { exclude: [] })
const { url } = await a(`${base}/publish`, 'POST', { exclude: [], digest: p.digest })
const path = new URL(url).pathname

const ctx = await browser.newContext({ viewport: { width: 1360, height: 900 }, acceptDownloads: true })
const v = await ctx.newPage()
const errors = []
v.on('pageerror', (e) => errors.push(e.message))
await v.goto(B + path)
await v.waitForSelector('.psite-head h1')
ok('no copy is offered by default', (await v.locator('[data-testid=portal-copy]').count()) === 0)

// --- Options, depuis l'interface ---
await alice.goto(`${B}/w/${ws}/doc/${portal.id}?tab=access`)
await alice.click('[data-testid=portal-copies]')
ok('copies can be allowed', await until(async () => (await a(base)).copies === true))
await alice.fill('[data-testid=portal-end]', '2099-06-30T18:00')
await alice.locator('.ac-end button[type=submit]').click()
ok('an end date can be set', await until(async () => !!(await a(base)).closes_at))
ok('and is shown', await until(async () => /2099/.test(await alice.locator('.pz-state').innerText())))

// --- Archive ---
await v.reload()
await v.click('[data-testid=portal-copy]')
const [dl] = await Promise.all([v.waitForEvent('download'), v.click('[data-testid=portal-zip]')])
const zip = await JSZip.loadAsync(readFileSync(await dl.path()))
const names = Object.keys(zip.files)
const text = (n) => zip.file(names.find((x) => x.includes(n)))?.async('string')
ok('the archive holds each document and the files', ['index.html', 'documents/1 Accueil.html', 'documents/2 Suite optique.html', 'mesures.csv'].every((n) => names.some((x) => x.endsWith(n))), names.filter((n) => !n.includes('fonts')).join(', '))
ok('formulas and diagrams are drawn', /class="katex/.test(await text('1 Accueil.html')) && /<svg/.test(await text('1 Accueil.html')))
ok('links lead to the other files of the archive', (await text('2 Suite optique')).includes('href="1%20Accueil.html"'))
ok('a training keeps its answers folded', /<details><summary>[^<]+<\/summary>[\s\S]*Hertz[\s\S]*Un cycle par seconde/.test(await text('QCM.html')))
ok('the archive does not depend on this server', !(await Promise.all(names.filter((n) => n.endsWith('.html')).map((n) => zip.file(n).async('string')))).some((h) => h.includes(new URL(B).host)))
const dir = mkdtempSync(join(tmpdir(), 'portal-'))
for (const [n, f] of Object.entries(zip.files)) if (!f.dir) { mkdirSync(join(dir, n, '..'), { recursive: true }); writeFileSync(join(dir, n), await f.async('nodebuffer')) }
const off = await (await browser.newContext({ offline: true })).newPage()
await off.goto(pathToFileURL(join(dir, 'index.html')).href)
await off.getByRole('link', { name: 'Accueil' }).click()
ok('it opens without a connection', (await off.locator('h1').innerText()) === 'Accueil' && await off.evaluate(() => document.fonts.load('16px KaTeX_Math').then((f) => f.length > 0)))

// --- Hors ligne ---
await v.click('[data-testid=portal-offline]')
ok('the portal is kept in the browser', await until(async () => (await v.locator('.cp').innerText()).match(/Gardé dans ce navigateur|Kept in this browser/), 240))
await ctx.setOffline(true)
await v.goto(B + path)
ok('it opens offline, and says so', await until(async () => (await v.locator('.psite-offline').count()) === 1 && (await v.locator('.psite-head h1').innerText()) === 'Accueil'))
ok('formulas still show', await until(async () => (await v.locator('.psite-body .katex').count()) > 0))
await v.locator('.psite-side').getByRole('link', { name: 'QCM' }).click()
await v.locator('.pl-choice').first().click()
await v.locator('.pl-actions button').click()
ok('a training is corrected offline', await until(async () => /1\/1/.test(await v.locator('.pl-score').innerText())))
await v.keyboard.press('Control+k')
await v.locator('.sr-in input').fill('celerite')
ok('search works offline', await until(async () => (await v.locator('.sr-list mark').innerText()) === 'célérité'))
await v.keyboard.press('Escape')

// --- Visites ---
await ctx.setOffline(false)
const visits = await a(`${base}/visits?days=7`)
ok('visits are counted, not copies', visits.visits === 2 && visits.reads === 2, JSON.stringify(visits))
await alice.goto(`${B}/w/${ws}/doc/${portal.id}?tab=visits`)
ok('and shown to whoever composes', await until(async () => (await alice.locator('.vi-top li').count()) === 1))

// --- Coupure : la copie ne survit pas au retour du réseau ---
await a(`${base}/cut`, 'POST')
await v.goto(B + path)
ok('a portal taken offline says it is not available', await until(async () => (await v.locator('.psite-gate, .gt, h1').first().innerText()).length > 0 && (await v.locator('.psite-article').count()) === 0))
ok('and its copy is erased', await until(() => v.evaluate(async () => !(await caches.keys()).some((n) => n.startsWith('looty-portal-data@')))))
await s.done()
ok('no script error for the visitor', errors.length === 0, errors.join(' | '))
