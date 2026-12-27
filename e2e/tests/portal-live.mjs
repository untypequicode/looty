// Portails (ADR 0028) : sites HTML affichés isolés (#613) et notebooks que le visiteur exécute (#614).
import { B, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

const s = await start('PortalLive')
const { browser, alice, a, ws } = s
const portal = await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Travaux', default_view: 'portal' })
const base = `/api/workspaces/${ws}/portals/${portal.id}`
const project = async (title, kind, files) => {
  const page = await a(`/api/workspaces/${ws}/pages`, 'POST', { title, project: { kind, template: 'blank' } })
  const known = (await a(`/api/projects/${page.project_id}`)).files
  for (const [path, content] of Object.entries(files)) {
    const f = known.find((x) => x.path === path)
    if (f) await a(`/api/projects/${page.project_id}/files/${f.id}`, 'PUT', { content })
    else await a(`/api/projects/${page.project_id}/files`, 'POST', { path, content })
  }
  await a(`${base}/nodes`, 'POST', { kind: 'page', target_id: page.id })
  return page
}
// Le code du site et celui du notebook tentent tous deux de se servir de la session du visiteur.
const steal = `let who; try { const r = await fetch('${B}/api/auth/me', { credentials: 'include' }); who = 'read ' + r.status } catch { who = 'blocked' }`
await project('Mini-site', 'site', {
  'index.html': '<!doctype html><link rel="stylesheet" href="css/a.css"><h1>Mon site</h1><p id="js"></p><p id="who"></p><a href="deux.html">Page deux</a><script type="module" src="js/a.js"></script>',
  'css/a.css': 'h1 { color: rgb(1, 2, 3) }',
  'js/b.js': 'export const mot = "module chargé"',
  'js/a.js': `import { mot } from './b.js'; document.querySelector('#js').textContent = mot; ${steal}; let store; try { localStorage.length; store = 'storage' } catch { store = 'no storage' }; document.querySelector('#who').textContent = who + ', ' + store`,
  'deux.html': '<h1>Deux</h1>',
})
const cell = (source) => ({ cell_type: 'code', metadata: {}, execution_count: null, outputs: [], source })
await project('Mesures', 'notebook', {
  'notebook.ipynb': JSON.stringify({ nbformat: 4, nbformat_minor: 5, metadata: { language_info: { name: 'python' } }, cells: [
    { cell_type: 'markdown', metadata: {}, source: '# Mesures\nSoit $x$.' },
    cell('from outils import double\nprint(double(int(open("mesures.csv").read())))'),
    cell(`from js import fetch\ntry:\n    r = await fetch("${B}/api/auth/me")\n    print("read", r.status)\nexcept Exception:\n    print("blocked")`),
  ] }),
  'mesures.csv': '21',
  'outils.py': 'def double(x):\n    return 2 * x',
})
const publish = async () => { const p = await a(`${base}/preview`, 'POST', { exclude: [] }); return (await a(`${base}/publish`, 'POST', { exclude: [], digest: p.digest })).url }

// --- Composition ---
await alice.goto(`${B}/w/${ws}/doc/${portal.id}`)
await alice.locator('.st-row', { hasText: 'Mesures' }).getByRole('button', { name: /Actions/ }).click()
await alice.getByText(/Laisser les visiteurs l’exécuter|Let visitors run it/).click()
ok('running is an option of the notebook', await until(async () => (await a(base)).nodes.some((n) => n.runnable)))
await alice.getByRole('button', { name: /^Publi(er|sh)/ }).first().click()
ok('the preview says what becomes readable', await until(async () => { const x = await alice.locator('.pr').allInnerTexts(); return x.some((l) => /5 (fichiers du site|files of the website)/.test(l)) && x.some((l) => /2 (autres fichiers|other files)/.test(l)) }))
const path = new URL(await publish()).pathname

// --- Site ---
const ctx = await browser.newContext({ viewport: { width: 1360, height: 900 } })
const v = await ctx.newPage()
const errors = []
v.on('pageerror', (e) => errors.push(e.message))
await v.goto(B + path)
await v.waitForSelector('.psite-head h1')
await v.locator('.psite-side').getByRole('link', { name: 'Mini-site' }).click()
const frame = v.frameLocator('[data-testid=portal-site]')
ok('the website shows, with its styles', await until(async () => (await frame.locator('h1').evaluate((e) => getComputedStyle(e).color)) === 'rgb(1, 2, 3)'))
ok('and its modules', await until(async () => (await frame.locator('#js').innerText()) === 'module chargé'))
ok('its code reaches neither Looty nor the browser storage', await until(async () => (await frame.locator('#who').innerText()) === 'blocked, no storage'), await frame.locator('#who').innerText())
await frame.getByRole('link', { name: 'Page deux' }).click()
ok('its links work', await until(async () => (await frame.locator('h1').innerText()) === 'Deux'))

// --- Notebook, lu par quelqu'un de connecté : c'est son compte qui serait à prendre ---
await alice.goto(B + path)
await alice.locator('.psite-side').getByRole('link', { name: 'Mesures' }).click()
await alice.click('[data-testid=portal-run-all]')
const out = alice.locator('.rn-out')
ok('a notebook runs with its other files', await until(async () => (await out.first().innerText()).trim() === '42', 480))
ok('its code cannot use the account of the visitor', await until(async () => (await out.nth(1).innerText()).trim() === 'blocked', 120), await out.nth(1).innerText().catch(() => ''))
await alice.locator('.rn-grow textarea').first().fill('print("modifié")')
await alice.keyboard.press('Shift+Enter')
ok('a cell can be changed and run', await until(async () => (await out.first().innerText()).trim() === 'modifié', 120))
await alice.reload()
ok('nothing is saved', await until(async () => (await alice.locator('.rn-grow textarea').first().inputValue()).startsWith('from outils')))

// --- Téléphone ---
await v.setViewportSize({ width: 360, height: 780 })
for (const name of ['Mini-site', 'Mesures']) {
  await v.goto(B + path)
  await v.waitForSelector('.psite-head h1')
  await v.locator('.psite-bar button').first().click()
  await v.getByRole('link', { name }).first().click()
  await until(async () => (await v.locator('.psite-head h1').innerText()) === name)
  await v.waitForTimeout(500)
  ok(`${name} fits a phone`, await v.evaluate(() => document.documentElement.scrollWidth <= 360))
}
await s.done()
ok('no script error for the visitor', errors.length === 0, errors.join(' | '))
