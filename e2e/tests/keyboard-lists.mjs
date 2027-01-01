// Parcours des listes au clavier (issue #665) : J/K, Entrée, actions rapides, séquences G.
import { B, WS, OUT, ok, launch, login, api as call } from '../lib/index.mjs'

const { browser, page: p, errors } = await launch(1400, 950)
await login(p)
const api = (path, method, body) => call(p, path, method, body)
const me = await api('/api/auth/me')
const board = await api(`/api/workspaces/${WS}/boards`, 'POST', { name: 'Clavier', with_default_columns: true })
const col = (await api(`/api/boards/${board.id}`)).columns[0]
const ids = []
for (const title of ['Un', 'Deux', 'Trois']) ids.push((await api(`/api/boards/columns/${col.id}/tasks`, 'POST', { title: `Clavier ${title}`, assignees: [me.user.id] })).id)
const focused = () => p.evaluate(() => document.activeElement?.closest('[data-nav-id]')?.dataset.navId ?? null)
const path = () => new URL(p.url()).pathname
const until = async (fn) => { for (let i = 0; i < 50; i++) { if (await fn()) return true; await p.waitForTimeout(100) } return false }

// --- Mes tâches ---
await p.goto(`${B}/w/${WS}/my-tasks`, { waitUntil: 'networkidle' })
await p.waitForSelector('.mt-row')
const rows = await p.locator('[data-nav-id]').evaluateAll((l) => l.map((x) => x.dataset.navId))
await p.keyboard.press('ArrowDown')
ok('flèche hors de la liste: rien', (await focused()) === null)
await p.keyboard.press('j')
ok('J: première ligne', (await focused()) === rows[0])
await p.keyboard.press('j'); await p.keyboard.press('ArrowDown'); await p.keyboard.press('k')
ok('J, bas, K: deuxième ligne', (await focused()) === rows[1])
const ring = await p.evaluate(() => { const s = getComputedStyle(document.activeElement); return s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) > 0 })
ok('anneau de focus visible', ring)
await p.screenshot({ path: OUT + 'keyboard-my-tasks.png' })
await p.keyboard.press('Enter')
ok('Entrée: panneau de la tâche', await until(async () => new URL(p.url()).searchParams.get('task') === rows[1] && (await p.locator('.panel').count()) === 1))
await p.keyboard.press('j')
ok('J dans le panneau: tâche suivante, une seule', await until(() => new URL(p.url()).searchParams.get('task') === rows[2]))
await p.keyboard.press('Escape')
ok('Échap: panneau fermé', await until(async () => (await p.locator('.panel').count()) === 0))
await p.evaluate(() => document.activeElement?.blur())
await p.keyboard.press('k')
const target = await focused()
ok('K après le panneau: reste dans la liste', rows.includes(target), String(target))
await p.keyboard.press('x')
ok('X: tâche terminée', await until(async () => (await api(`/api/boards/tasks/${target}`)).task.is_completed === true))
ok('X: ligne partie', await until(async () => (await p.locator(`[data-nav-id="${target}"]`).count()) === 0))
await p.keyboard.press('x')
await p.waitForTimeout(400)
ok('X sans ligne: aucune autre tâche touchée', (await Promise.all(ids.filter((i) => i !== target).map((i) => api(`/api/boards/tasks/${i}`)))).every((t) => t.task.is_completed === false))
await p.keyboard.press('j')
ok('J: la liste continue', rows.includes(await focused()) && (await focused()) !== target)

// --- Documents ---
const doc = await api(`/api/workspaces/${WS}/pages`, 'POST', { title: 'Page au clavier' })
await p.keyboard.press('g'); await p.keyboard.press('d')
ok('G D: documents', await until(() => path() === `/w/${WS}/docs`))
await p.waitForSelector('.d-item')
await p.keyboard.press('f')
await p.keyboard.type('au clavier')
ok('F: filtre, J et K se tapent', await until(async () => (await p.locator('.d-item').count()) === 1))
await p.keyboard.press('Tab')
await p.keyboard.press('j')
ok('J: la page filtrée', (await focused()) === doc.id)
await p.keyboard.press('s')
ok('S: favori', await until(async () => (await api(`/api/workspaces/${WS}/pages/${doc.id}`)).is_favorite === true))
await p.keyboard.press('Enter')
ok('Entrée: page ouverte', await until(() => path() === `/w/${WS}/doc/${doc.id}`))

// --- Boîte de réception ---
await p.route('**/api/notifications*', (r) => (r.request().method() === 'GET'
  ? r.fulfill({ json: ['a', 'b'].map((x, i) => ({ id: `n-${x}`, kind: 'comment', target: `page:${doc.id}`, data: { title: `Note ${x}` }, actor_id: null, actor_name: 'Bob', read_at: null, created_at: new Date(Date.now() - i * 1000).toISOString() })) })
  : r.fulfill({ json: {} })))
const marked = []
p.on('request', (r) => { if (r.url().includes('/api/notifications') && r.method() !== 'GET') marked.push(r.url()) })
await p.goto(`${B}/w/${WS}/inbox`, { waitUntil: 'networkidle' })
const seen = await until(async () => (await p.locator('.n-row').count()) === 2)
ok('boîte de réception: deux lignes', seen)
if (seen) {
  await p.keyboard.press('j'); await p.keyboard.press('j')
  ok('J J: deuxième notification', (await focused()) === 'n-b')
  await p.keyboard.press('x')
  ok('X: marquée comme lue', await until(() => marked.length > 0), marked.join(' '))
}
await p.unroute('**/api/notifications*')

// --- Séquences et aide ---
await p.keyboard.press('g'); await p.keyboard.press('c')
ok('G C: calendrier', await until(() => path() === `/w/${WS}/calendar`))
await p.keyboard.press('g'); await p.keyboard.press('p')
ok('G P: projets', await until(() => path() === `/w/${WS}/projects`))
await p.keyboard.press('?')
ok('?: les listes sont documentées', await until(async () => /Lists \(My tasks|Listes \(Mes tâches/.test(await p.locator('[role=dialog]').textContent().catch(() => ''))))
await p.screenshot({ path: OUT + 'keyboard-help.png' })
ok('aucune erreur page', errors.length === 0, errors.join(' / '))
await browser.close()
