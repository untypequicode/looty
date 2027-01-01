// Diagrammes D2 : insertion par « / », rendu avec le style de l'espace en clair et en sombre, passage à Mermaid, aucune
// requête vers un autre site.
import { B, WS, OUT, ok, launch, login, api as call } from '../lib/index.mjs'

const { browser, page: p, errors } = await launch(1440, 1000)
await login(p)
const api = (path, method, body) => call(p, path, method, body)
const outside = []
p.on('request', (r) => { if (/^https?:/.test(r.url()) && !r.url().startsWith(B)) outside.push(r.url()) })

const source = 'web: Navigateur\nsrv: Serveur {\n  api: API\n  db: Base { shape: cylinder }\n  api -> db: SQL\n}\nweb -> srv.api: HTTPS\nlogo: { shape: image; icon: https://icons.example.org/x.svg }\nnote: |md\n  # Titre\n  Un **mot** en gras\n|'
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
const pg = await api(`/api/workspaces/${WS}/pages`, 'POST', { title: 'Architecture', content: `<p>Schéma</p><div data-type="mermaid" data-engine="d2" data-style="sobre"><pre>${esc(source)}</pre></div><p></p>` })

const dark = async (on) => { await p.evaluate((d) => localStorage.setItem('looty.theme', d ? 'dark' : 'light'), on); await p.goto(`${B}/w/${WS}/doc/${pg.id}`, { waitUntil: 'networkidle' }); await p.waitForSelector('.mmd-svg svg', { timeout: 30_000 }) }
await dark(false)
const box = await p.locator('.mmd-svg > svg').boundingBox()
ok('d2 : affiché à sa taille', box && box.width > 300, `${box?.width}px`)
ok('d2 : couleurs du style (clair)', (await p.locator('.mmd-svg').innerHTML()).includes('#71717a'))
ok('d2 : texte lisible', (await p.locator('.mmd-svg').textContent()).includes('Navigateur'))
await p.locator('.mmd').screenshot({ path: OUT + 'd2-light.png' })
await dark(true)
ok('d2 : couleurs du style (sombre)', (await p.locator('.mmd-svg').innerHTML()).includes('#27272a'))
await p.locator('.mmd').screenshot({ path: OUT + 'd2-dark.png' })

await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click()
await p.waitForTimeout(600)
ok('d2 : image d’un autre site signalée', await p.locator('.mmd-note').isVisible())
await p.locator('.mmd-bar [role="tab"], .mmd-bar button').nth(await p.locator('.mmd-bar button').count() - 2).click()
const code = p.locator('.mmd-code')
await code.fill('a: {')
await p.waitForTimeout(1200)
await code.fill('client -> serveur')
await p.waitForTimeout(1200)
ok('d2 : redessiné pendant la frappe', (await p.locator('.mmd-svg').textContent()).includes('serveur'))
await p.locator('.mmd').screenshot({ path: OUT + 'd2-edit.png' })
await p.waitForTimeout(2500)
const content = (await api(`/api/workspaces/${WS}/pages/${pg.id}`))?.content ?? ''
ok('d2 : langage et source enregistrés', content.includes('data-engine="d2"') && content.includes('client -&gt; serveur'), content.slice(0, 300))
await code.fill('graph LR\n  A --> B')
await p.locator('[data-testid="diagram-engine"]').getByText('Mermaid').click()
await p.waitForSelector('.mmd-svg svg[id^="mmd-"]', { timeout: 20_000 })
ok('d2 : passage à Mermaid', true)

ok('aucune requête vers un autre site', outside.length === 0, outside.join(' '))
ok('aucune erreur page', !errors.length, errors.join(' | '))
await browser.close()
