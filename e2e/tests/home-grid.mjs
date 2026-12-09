import http from 'node:http'
import { B, WS, OUT, ok, launch, login, api as call } from '../lib/index.mjs'
const { browser, page: p, errors } = await launch(1400, 950)
await login(p)
const api = (path, method, body) => call(p, path, method, body)
const dash = async () => (await api(`/api/workspaces/${WS}/prefs`)).dashboard
// Ancienne disposition (liste + tailles) : convertie à la lecture.
await api(`/api/workspaces/${WS}/prefs`, 'PATCH', { dashboard: { saved: true, knowsClasses: true, widgets: [{ id: 'greeting', size: 'full' }, { id: 'agenda', size: 'half' }, { id: 'myTasks', size: 'half' }, { id: 'boards', size: 'full' }] } })
await p.goto(`${B}/w/${WS}`, { waitUntil: 'networkidle' }); await p.waitForTimeout(1500)
ok('legacy: 3 panels + greeting', (await p.locator('.gp-head h3').count()) === 3 && (await p.locator('.hero').count()) === 1)
await p.screenshot({ path: OUT + 'k4-legacy.png' })
// Régression : le panneau « cours » (autoH) grandit avec ses documents liés ; ceux du dessous doivent être repoussés, pas recouverts.
// Le cours démarre 20 s après le chargement : ses documents n’apparaissent qu’une fois la grille posée (l’horloge de l’accueil bat toutes les 30 s).
const now = Date.now(); const stamp = (t) => new Date(t).toISOString().replace(/[-:]|\.\d+/g, '')
const ics = ['BEGIN:VCALENDAR', 'VERSION:2.0', 'PRODID:-//e2e//EN', 'BEGIN:VEVENT', 'UID:e2e-grid@x', `DTSTAMP:${stamp(now)}`, `DTSTART:${stamp(now + 20000)}`, `DTEND:${stamp(now + 7200000)}`, 'SUMMARY:Algebre e2e', 'END:VEVENT', 'END:VCALENDAR'].join('\r\n')
const feed = http.createServer((_, r) => { r.setHeader('Content-Type', 'text/calendar'); r.end(ics) })
await new Promise((r) => feed.listen(18310, '127.0.0.1', r))
const cal = await api(`/api/workspaces/${WS}/calendars`, 'POST', { scope: 'workspace', name: 'Cours e2e', kind: 'ics', url: 'http://127.0.0.1:18310/c.ics' })
const root = await api(`/api/workspaces/${WS}/pages`, 'POST', { title: 'Cours algebre', content: '<p>x</p>' })
for (let i = 1; i <= 8; i++) await api(`/api/workspaces/${WS}/pages`, 'POST', { title: `Chapitre ${i}`, parent_id: root.id, content: '<p>x</p>' })
await api(`/api/workspaces/${WS}/class-links`, 'POST', { calendar_id: cal.id, pattern: 'Algebre', page_id: root.id, include_subpages: true })
await api(`/api/workspaces/${WS}/prefs`, 'PATCH', { dashboard: { saved: true, grid: true, knowsClasses: true, widgets: [
  { i: 'greeting', x: 0, y: 0, w: 12, h: 3 }, { i: 'classes', x: 0, y: 3, w: 12, h: 8 }, { i: 'stats', x: 0, y: 11, w: 12, h: 2 },
  { i: 'agenda', x: 0, y: 13, w: 6, h: 8 }, { i: 'myTasks', x: 6, y: 13, w: 6, h: 8 }] } })
await p.goto(`${B}/w/${WS}`, { waitUntil: 'networkidle' }); await p.locator('.cls-doc').first().waitFor({ timeout: 60000 }); await p.waitForTimeout(1500)
const boxes = await p.locator('.vgl-item:not(.vgl-item--placeholder)').evaluateAll((els) => els.map((e) => { const r = e.getBoundingClientRect(); return { l: r.left, r: r.right, t: r.top, b: r.bottom, c: !!e.querySelector('.home-classes') } }))
const overlaps = boxes.filter((a, i) => boxes.some((c, j) => j > i && a.l < c.r - 1 && c.l < a.r - 1 && a.t < c.b - 1 && c.t < a.b - 1))
const cls = boxes.find((x) => x.c)
const under = cls && boxes.filter((x) => !x.c && x.t >= cls.t && x.l < cls.r && cls.l < x.r).sort((x, y) => x.t - y.t)[0]
await p.screenshot({ path: OUT + 'k4-classes-grow.png' })
ok('classes panel grew past its default height', cls && cls.b - cls.t > 8 * 28 + 7 * 14 + 20, cls && String(Math.round(cls.b - cls.t)))
ok('grid items never overlap', boxes.length >= 4 && overlaps.length === 0, JSON.stringify(overlaps))
ok('item under classes starts below it', under && under.t >= cls.b - 1, under && `${Math.round(under.t)} vs ${Math.round(cls.b)}`)
feed.close()
// Défaut
await api(`/api/workspaces/${WS}/prefs`, 'PATCH', { dashboard: null })
await p.goto(`${B}/w/${WS}`, { waitUntil: 'networkidle' }); await p.waitForTimeout(1500)
ok('default: no forced dialog', (await p.locator('[role=dialog]').count()) === 0)
await p.screenshot({ path: OUT + 'k4-default.png' })
// Sans personnalisation : la disposition de la maquette validée (quatre panneaux fixes, pas de grille).
ok('default: approved layout', (await p.locator('.sim .spanel').count()) === 4 && (await p.locator('.gp-head').count()) === 0)
// Personnaliser (ajouter un widget) passe à la grille, enregistrée.
await p.locator('.page-header, header').getByRole('button', { name: /Personnaliser|Customize/ }).first().click(); await p.waitForTimeout(500)
await p.locator('.hc-row', { hasText: /Favoris|Favorites/ }).first().locator('.hc-toggle').click(); await p.waitForTimeout(1200)
await p.keyboard.press('Escape'); await p.waitForTimeout(400)
ok('customize switches to the grid', (await p.locator('.gp-head').count()) > 0 && (await dash())?.saved === true)
// Déplacer « Documents » par son en-tête
const head = p.locator('.gp-head', { hasText: /Documents|Docs/ }).first()
let b = await head.boundingBox()
await p.mouse.move(b.x + 80, b.y + 12); await p.mouse.down()
for (let i = 1; i <= 20; i++) await p.mouse.move(b.x + 80 - i * 20, b.y + 12 + i * 4)
await p.mouse.up(); await p.waitForTimeout(1200)
const d = await dash()
ok('drag saved', d?.grid && d.saved, JSON.stringify(d?.widgets?.find((w) => w.i === 'docs')))
// Retirer puis rajouter via Personnaliser
const n0 = await p.locator('.gp-head h3').count()
await p.locator('.gp', { hasText: /Documents|Docs/ }).first().locator('.gp-head button').last().click(); await p.waitForTimeout(300)
await p.getByText(/Retirer le panneau|Remove the panel/).click(); await p.waitForTimeout(1200)
ok('remove', (await p.locator('.gp-head h3').count()) === n0 - 1)
await p.locator('.page-header, header').getByRole('button', { name: /Personnaliser|Customize/ }).first().click(); await p.waitForTimeout(500)
await p.screenshot({ path: OUT + 'k4-customize.png' })
await p.locator('.hc-row', { hasText: /Documents/ }).first().locator('.hc-toggle').click(); await p.waitForTimeout(1200)
await p.keyboard.press('Escape'); await p.waitForTimeout(400)
ok('re-add', (await p.locator('.gp-head h3').count()) === n0)
// Réinitialiser
await p.locator('.page-header, header').getByRole('button', { name: /Personnaliser|Customize/ }).first().click(); await p.waitForTimeout(400)
await p.getByRole('button', { name: /Réinitialiser|Reset/ }).click(); await p.waitForTimeout(1200)
ok('reset', !(await dash()))
// Étroit
await p.keyboard.press('Escape')
await p.setViewportSize({ width: 600, height: 900 }); await p.waitForTimeout(800)
await p.screenshot({ path: OUT + 'k4-narrow.png' })
ok('no page errors', errors.length === 0, errors.join('|'))
await browser.close()
