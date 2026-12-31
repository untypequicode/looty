// Extensions d'un tableau : onglet des paramètres, module non configuré grisé avec sa raison, activation qui ouvre sa
// page (tâches par mail), confirmations de désactivation (mail, GitHub).
import { B, WS, OUT, ok, failed, launch, login, api as call } from '../lib/index.mjs'
const { browser, page: p, errors } = await launch()
p.setDefaultTimeout(8000)
await login(p)
const board = await call(p, `/api/workspaces/${WS}/boards`, 'POST', { name: 'Extensions', with_default_columns: true })
const url = `${B}/w/${WS}/board/${board.id}`
const openTab = async () => {
  await p.goto(url, { waitUntil: 'networkidle' })
  const edit = p.getByRole('button', { name: /^(Modifier|Edit)$/ })
  if (await edit.count()) await edit.click()
  await p.locator('header button:has(svg.lucide-ellipsis)').first().click()
  await p.getByText(/^(Paramètres du tableau|Board settings)$/).click()
  await p.getByRole('dialog').getByRole('tab', { name: /^Extensions/ }).click()
}
const ext = (key) => p.locator(`[data-extension="${key}"]`)
const shot = async (name) => { for (const s of ['light', 'dark']) { await p.emulateMedia({ colorScheme: s }); await p.waitForTimeout(300); await p.screenshot({ path: `${OUT}board-extensions-${name}-${s}.png` }) } }

// Serveur réel : rien n'est configuré sur l'instance de test.
await p.goto(url, { waitUntil: 'networkidle' })
const filter = p.locator('button:has(svg.lucide-list-filter)').first()
await filter.click()
await p.getByText(/^(Priorité|Priority)$/).first().waitFor()
ok('aucune extension : pas de filtre Origine', (await p.getByText(/^(Origine|Origin)$/).count()) === 0)
await openTab()
await ext('email').waitFor()
ok('raison affichée quand l’instance n’est pas configurée', /Pas encore configurée|Not set up/.test(await ext('email').innerText()))
ok('interrupteur grisé', await ext('email').getByRole('switch').isDisabled())
const setUp = ext('email').getByRole('link', { name: /^(Configurer|Set up)$/ })
// Le mail est le premier onglet de « Services » : son adresse est celle de l’entrée.
ok('le bouton mène aux réglages des mails', /\/settings\/admin-services$/.test(await setUp.getAttribute('href')))
await shot('unavailable')
const refused = await call(p, `/api/boards/${board.id}/extensions/email`, 'PUT', { active: true })
ok('le serveur refuse aussi', refused?.status === 400, JSON.stringify(refused))

// Instance configurée, simulée.
const state = { github: true, email: false }
const calls = []
await p.route((u) => u.pathname.startsWith(`/api/boards/${board.id}/extensions`), (route) => {
  const key = new URL(route.request().url()).pathname.split('/')[5]
  if (route.request().method() === 'PUT') { state[key] = route.request().postDataJSON().active; calls.push(`${key}:${state[key]}`) }
  return route.fulfill({ json: ['github', 'email'].map((k) => ({ key: k, active: state[k] })) })
})
await p.route((u) => u.pathname === `/api/boards/${board.id}/mail`, (route) => route.fulfill({ json: state.email ? { enabled: true, address: 'looty+extensions@asso.test', column_id: null } : { enabled: false } }))
const link = { repo_id: 1, repo: 'acme/site', label: null, private: false, new_tasks: false, imported: true, last_sync_at: new Date().toISOString(), last_error: null }
await p.route((u) => u.pathname === `/api/boards/${board.id}/github`, (route) => route.fulfill({ json: { available: true, install_url: '', account: null, links: state.github ? [link] : [] } }))
await p.route((u) => u.pathname === `/api/boards/${board.id}`, async (route) => {
  const r = await route.fetch()
  return route.fulfill({ response: r, json: { ...(await r.json()), ...(state.github ? { github: [link] } : {}) } })
})
await openTab()
ok('inactive : ses réglages restent cachés', (await ext('email').locator('code').count()) === 0)
await ext('email').getByRole('switch').click()
await ext('email').locator('code').waitFor()
ok('active : sa page s’ouvre avec l’adresse du tableau', (await ext('email').locator('code').innerText()) === 'looty+extensions@asso.test')
await shot('active')
await p.getByRole('button', { name: /^Extensions$/ }).click()
await ext('github').getByRole('switch').click()
const dialog = p.getByRole('dialog').filter({ hasText: /Désactiver GitHub \?|Turn off GitHub\?/ })
await dialog.waitFor()
ok('GitHub : confirmation qui nomme le dépôt', (await dialog.innerText()).includes('acme/site'))
await dialog.getByRole('button', { name: /Annuler|Cancel/ }).click()
await p.waitForTimeout(300)
ok('annuler ne délie rien', calls.join() === 'email:true' && (await ext('github').getByRole('switch').getAttribute('aria-checked')) === 'true', calls.join())
await ext('github').getByRole('switch').click()
await dialog.getByRole('button', { name: /^\s*Désactiver|Turn off/ }).click()
await p.waitForTimeout(300)
ok('GitHub désactivé après confirmation', calls.at(-1) === 'github:false', calls.join())

// Mails actifs alors que l'instance n'est plus configurée : le bouton de réglage reste.
await p.route((u) => u.pathname === `/api/boards/${board.id}/extensions`, (route) => route.fulfill({ json: [{ key: 'email', active: true, blocked: 'not_configured' }] }))
await openTab()
await ext('email').waitFor()
ok('active mais plus configurée : le bouton de réglage reste', (await ext('email').getByRole('link', { name: /^(Configurer|Set up)$/ }).count()) === 1)

ok('aucune erreur dans la page', errors.length === 0, errors.join(' | '))
await browser.close()
process.exit(failed() ? 1 : 0)
