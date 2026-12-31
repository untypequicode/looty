// Réglages : recherche jusqu'à la ligne, Ctrl K, onglets, anciennes adresses, portée et thème du compte.
import { B, WS, OUT, ok, launch, login, api } from '../lib/index.mjs'
const { browser, page: p, errors } = await launch(1300, 900)
await login(p)
const at = () => { const u = new URL(p.url()); return u.pathname.split('/settings/')[1] + u.search + u.hash }
const go = async (path) => { await p.goto(`${B}/w/${WS}/settings/${path}`, { waitUntil: 'networkidle' }) }
const look = () => p.evaluate(() => [document.documentElement.dataset.look, document.documentElement.dataset.accent])

await go('profile')
ok('the menu holds fifteen entries for an administrator', await p.locator('.st-group a[href*="/settings/"]').count() === 15, String(await p.locator('.st-group a[href*="/settings/"]').count()))
await p.locator('.st-find input').fill('préambule')
await p.locator('.st-hit').first().click()
await p.locator('#latex.found').waitFor()
ok('search leads to the setting and marks it', at() === 'tools#latex' && await p.locator('#latex').isVisible(), at())
await p.screenshot({ path: OUT + 'settings-found.png' })
await p.locator('.st-find input').fill('zzzz')
ok('a search without result says so', await p.locator('.st-none').isVisible())
await p.locator('.st-find input').fill('2fa')
await p.locator('.st-find input').press('ArrowDown')
ok('the results are reached with the arrows', await p.evaluate(() => document.activeElement?.classList.contains('st-hit')))

await p.goto(`${B}/w/${WS}`, { waitUntil: 'networkidle' })
await p.keyboard.press('Control+k')
await p.locator('[role=dialog] input').fill('fuseau')
await p.locator('.cmd-item', { hasText: /Fuseau|Time ?zone/i }).first().click()
await p.locator('#timezone.found').waitFor()
ok('Ctrl K leads to a setting', at() === 'preferences#timezone', at())

for (const [old, next] of [['members', 'team'], ['roles', 'team?tab=roles'], ['workspace#diagram-styles', 'tools#diagram-styles'], ['security', 'profile#security'], ['admin-status', 'admin?tab=admin-status']]) {
  await go(old)
  ok(`the old address ${old} still leads there`, at() === next, at())
}
await go('team')
await p.locator('.settings-tab', { hasText: /Rôles|Roles/ }).click()
await p.waitForURL(/tab=roles/)
ok('a tab has its own address', await p.locator('.settings-tab[aria-current=page]').count() === 1)

await go('preferences')
ok('a setting whose scope differs from the page says so', await p.locator('#mode .set-scope').isVisible() && !(await p.locator('#language .set-scope').count()))
const before = await look()
await api(p, '/api/user/preferences', 'PUT', { look: 'sumi', accent: 'vert' })
const other = (await api(p, '/api/workspaces', 'POST', { name: 'Other look' })).workspace.id
await p.goto(`${B}/w/${other}`, { waitUntil: 'networkidle' })
ok('the account theme applies to every workspace', JSON.stringify(await look()) === '["sumi","vert"]', JSON.stringify(await look()))
await api(p, `/api/workspaces/${other}/prefs`, 'PATCH', { theme: 'riso' })
await p.reload({ waitUntil: 'networkidle' })
ok('a workspace can differ', JSON.stringify(await look()) === '["riso","vert"]', JSON.stringify(await look()))
const served = (await api(p, '/api/workspaces')).workspaces
const ap = (id) => served.find((w) => w.id === id).appearance
ok('the API gives the same result to every client', ap(other).theme === 'riso' && ap(other).accent === 'vert' && ap(WS).theme === 'sumi', JSON.stringify([ap(other), ap(WS)]))
const refused = await p.evaluate(async () => (await fetch('/api/user/preferences', { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: '{"look":"nope"}' })).status)
ok('an unknown theme is refused', refused === 400 || refused === 422, String(refused))
await api(p, '/api/user/preferences', 'PUT', { look: null, accent: null })
await p.goto(`${B}/w/${WS}`, { waitUntil: 'networkidle' })
ok('without an account theme, the workspace decides again', JSON.stringify(await look()) === JSON.stringify(before), JSON.stringify(await look()))
ok('no page errors', errors.length === 0, errors.join(' | '))
await browser.close()
