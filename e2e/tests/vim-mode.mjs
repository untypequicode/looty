// Raccourcis Vim (issue #665) : éteints par défaut, allumés dans les préférences, sans casser l'historique partagé.
import { B, WS, OUT, ok, launch, login, api as call } from '../lib/index.mjs'

const { browser, page: p, errors } = await launch(1400, 950)
await login(p)
const api = (path, method, body) => call(p, path, method, body)
await api('/api/user/prefs', 'PATCH', { vim: null })
const until = async (fn) => { for (let i = 0; i < 80; i++) { if (await fn()) return true; await p.waitForTimeout(100) } return false }
const site = await api(`/api/workspaces/${WS}/projects`, 'POST', { kind: 'site', name: 'Vim', template: 'starter' })
const scripts = []
p.on('response', (r) => { if (/\.js/.test(r.url())) scripts.push(r.url()) })
const open = async () => { await p.goto(`${B}/w/${WS}/projects/${site.id}`, { waitUntil: 'networkidle' }); await p.waitForSelector('.code-ed .cm-line') }
const text = () => p.evaluate(() => [...document.querySelectorAll('.code-ed .cm-line')].map((l) => l.textContent).join('\n'))
const vimOn = () => p.locator('.code-ed .cm-vimMode').count()

await open()
await p.waitForTimeout(500)
ok('éteint par défaut', (await vimOn()) === 0)

await p.goto(`${B}/w/${WS}/settings/preferences`, { waitUntil: 'networkidle' })
const toggle = p.getByRole('switch', { name: /Vim/ })
await toggle.click()
ok('réglage enregistré', await until(async () => (await api('/api/auth/me')).user.prefs.vim === true))
await toggle.scrollIntoViewIfNeeded()
await p.screenshot({ path: OUT + 'vim-setting.png' })

await open()
ok('allumé dans l’éditeur de code', await until(async () => (await vimOn()) === 1))
const before = await text()
await p.locator('.code-ed .cm-content').click()
await p.keyboard.press('g'); await p.keyboard.press('g'); await p.keyboard.press('d'); await p.keyboard.press('d')
const cut = before.split('\n').slice(1).join('\n')
ok('gg dd: première ligne coupée', await until(async () => (await text()) === cut), JSON.stringify((await text()).slice(0, 80)))
await p.keyboard.press('u')
ok('u: annulé par l’historique partagé', await until(async () => (await text()) === before))
await p.keyboard.press('Control+r')
ok('Ctrl+R: rétabli', await until(async () => (await text()) === cut))
await p.keyboard.press('u')
await p.keyboard.type('Oabc'); await p.keyboard.press('Escape')
ok('O abc Échap: ligne insérée', await until(async () => (await text()).includes('abc')))
await p.keyboard.type(':w'); await p.keyboard.press('Enter')
await p.waitForTimeout(300)
ok(':w: pas d’erreur affichée', !/Not an editor command/.test(await p.locator('.code-ed').textContent()))
for (const mode of ['light', 'dark']) {
  await p.emulateMedia({ colorScheme: mode })
  await p.waitForTimeout(200)
  await p.screenshot({ path: `${OUT}vim-code-${mode}.png` })
}
const cursor = await p.evaluate(() => { const c = document.querySelector('.code-ed .cm-fat-cursor'); return c ? getComputedStyle(c).backgroundColor : null })
ok('curseur aux couleurs du thème', !!cursor && cursor !== 'rgb(255, 150, 150)', String(cursor))

// Notebook : Échap quitte d'abord l'insertion, puis la cellule.
const nb = await api(`/api/workspaces/${WS}/projects`, 'POST', { kind: 'notebook', name: 'Vim nb', template: 'blank' })
await p.goto(`${B}/w/${WS}/projects/${nb.id}`, { waitUntil: 'networkidle' })
const cell = p.locator('.nb .cell .cm-content').first()
await cell.waitFor({ timeout: 15000 })
await until(async () => (await p.locator('.nb .cm-vimMode, .nb .cm-vim-panel').count()) > 0)
await cell.click()
await p.keyboard.type('ia = 1')
const inCell = () => p.evaluate(() => !!document.activeElement?.closest('.cm-content'))
await p.keyboard.press('Escape')
ok('notebook, 1er Échap: mode normal, toujours dans la cellule', await until(async () => (await p.locator('.nb .cm-focused .cm-fat-cursor').count()) === 1) && await inCell())
await p.keyboard.press('Escape')
ok('notebook, 2e Échap: hors de la cellule', await until(async () => !(await inCell())))
ok('texte de la cellule', (await cell.textContent()) === 'a = 1', await cell.textContent())

await api('/api/user/prefs', 'PATCH', { vim: null })
ok('aucune erreur page', errors.length === 0, errors.join(' / '))
await browser.close()
