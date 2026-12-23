// Sous-tâches « par personne » : cochées pour moi dès que j'ai validé ma part ; la parente se valide alors pour moi, et se
// termine pour l'équipe quand la dernière personne attendue a validé. Puis #568 : Échap pendant le chargement d'un dialogue.
import { B, WS, ok, launch, login, api, failed } from '../lib/index.mjs'

const { browser, page: a, errors } = await launch(1400, 900)
await login(a)
const ctxB = await browser.newContext({ viewport: { width: 1400, height: 900 } })
const b = await ctxB.newPage()
await login(b, 'bob@x.io')
const invite = await api(a, `/api/workspaces/${WS}/invites`, 'POST', { role: 'member', expires_in_days: 1 })
await api(b, `/api/invites/${invite.token}/accept`, 'POST')
// Compte neuf de cette instance : la fenêtre « Nouveautés » couvrirait le tableau.
await api(b, '/api/user/releases/seen', 'PUT', { version: (await api(b, '/api/releases')).server_version })
await api(b, `/api/workspaces/${WS}/prefs`, 'PATCH', { modes: { docs: 'write', boards: 'write', calendar: 'write' }, modesChosen: true })
await api(a, `/api/workspaces/${WS}/prefs`, 'PATCH', { modes: { docs: 'write', boards: 'write', calendar: 'write' }, modesChosen: true })
const [alice, bob] = [(await api(a, '/api/auth/me')).user.id, (await api(b, '/api/auth/me')).user.id]
const board = await api(a, `/api/workspaces/${WS}/boards`, 'POST', { name: `Parts ${Date.now()}` })
const full = await api(a, `/api/boards/${board.id}`)
const parent = await api(a, `/api/boards/columns/${full.columns[0].id}/tasks`, 'POST', { title: 'Rendre le rapport' })
const sub = await api(a, `/api/boards/tasks/${parent.id}/subtasks`, 'POST', { title: 'Relire sa partie' })
await api(a, `/api/boards/tasks/${sub.id}`, 'PUT', { is_per_person: true })
for (const u of [alice, bob]) await api(a, `/api/boards/tasks/${sub.id}/assignees/${u}`, 'POST')
const state = (p) => api(p, `/api/boards/tasks/${parent.id}`)
const got = await api(a, `/api/boards/tasks/${sub.id}`)
ok('préparation : sous-tâche assignée à deux personnes', (got.task ?? got).assignees?.length === 2, JSON.stringify((got.task ?? got).assignees))

const open = async (p) => { await p.goto(`${B}/w/${WS}/board/${board.id}?task=${parent.id}`, { waitUntil: 'networkidle' }); await p.locator('.st-row').first().waitFor() }
const count = (p) => p.locator('.st-count').innerText()
const until = async (p, fn) => { for (let i = 0; i < 25; i++) { if (await fn()) return true; await p.waitForTimeout(200) } return false }
await open(a); await open(b)
await a.locator('.task-panel .big-check').click()
ok('ma part n’est pas faite : la parente reste ouverte', await until(a, async () => !(await a.locator('.task-panel .big-check.on').count())) && !(await a.locator('.mine-note').count()))
await a.locator('.st-check').first().click()
ok('ma part validée : 1/1 pour moi', await until(a, async () => (await count(a)) === '1/1'), await count(a))
ok('Bob la voit encore ouverte', await until(b, async () => (await count(b)) === '0/1'), await count(b))
await a.locator('.task-panel .big-check').click()
ok('parente validée pour moi, avec qui on attend', await a.locator('.mine-note').waitFor({ timeout: 5000 }).then(() => true, () => false), await a.locator('.mine-note').innerText().catch(() => ''))
let p = await state(a)
ok('l’équipe la voit toujours ouverte', (p.task ?? p).is_completed === false)
await b.locator('.st-check').first().click()
ok('dernière part validée : la parente se termine pour tout le monde', await until(b, async () => { const r = await state(b); return (r.task ?? r).is_completed }))

// --- #568 : « c » puis Échap avant que le code du dialogue soit chargé ---
const ctxC = await browser.newContext({ viewport: { width: 1400, height: 900 }, storageState: await a.context().storageState(), serviceWorkers: 'block' })
const c = await ctxC.newPage()
await c.goto(`${B}/w/${WS}/docs`, { waitUntil: 'networkidle' })
let held = 0
await c.route(/\/_nuxt\/.*\.js/, async (r) => { held++; await new Promise((z) => setTimeout(z, 1200)); await r.continue() })
await c.keyboard.press('c')
await c.waitForTimeout(100)
await c.keyboard.press('Escape')
await c.waitForTimeout(3000)
ok('Échap pendant le chargement : aucun dialogue ne reste ouvert', held > 0 && !(await c.locator('[role=dialog]').count()), `fichiers retenus : ${held}`)
await c.keyboard.press('c')
ok('le dialogue s’ouvre toujours ensuite', await c.locator('[role=dialog]').waitFor({ timeout: 8000 }).then(() => true, () => false))
await c.waitForTimeout(500)
await c.keyboard.press('Escape')
ok('Échap le ferme', await c.locator('[role=dialog]').waitFor({ state: 'detached', timeout: 5000 }).then(() => true, () => false))

// Le refus « sous-tâches ouvertes » (409) est attendu une fois.
const other = errors.filter((e) => !/toggle_validation.*409/.test(e))
ok('aucune autre erreur page', !other.length, other.join(' | '))
await browser.close()
process.exit(failed() ? 1 : 0)
