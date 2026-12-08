// Tâches : je marque une tâche « Je ne ferai pas », puis je la retrouve avec le filtre du tableau
// (combiné à la recherche, retiré par sa pastille) et avec le tri « Je ne ferai pas ».
import { B, WS, OUT, ok, launch, login, api as call } from '../lib/index.mjs'
const { browser, page: p, errors } = await launch(1400, 950)
await login(p)
const api = (path, method, body) => call(p, path, method, body)
const me = await api('/api/auth/me')
const uid = me.user?.id ?? me.id
const board = await api(`/api/workspaces/${WS}/boards`, 'POST', { name: 'Refus', with_default_columns: true })
const col = (await api(`/api/boards/${board.id}`)).columns[0]
const mk = async (title) => {
  const t = await api(`/api/boards/columns/${col.id}/tasks`, 'POST', { title, assignees: [uid], is_per_person: true })
  return t.task?.id ?? t.id
}
const a = await mk('Garder A'), b = await mk('Refusée B'), c = await mk('Refusée C')
await api(`/api/boards/tasks/${b}/toggle_wont_do`, 'PUT')
await api(`/api/boards/tasks/${c}/toggle_wont_do`, 'PUT')

const cards = () => p.locator('[data-task-id]')
const titles = async () => (await cards().allInnerTexts()).join('|')
await p.goto(`${B}/w/${WS}/board/${board.id}`, { waitUntil: 'networkidle' })
await p.waitForTimeout(600)
ok('sans filtre : 3 cartes', (await cards().count()) === 3)

// Filtre
await p.getByRole('button', { name: /^(Filter|Filtrer)/ }).first().click()
await p.locator('.fm-tab', { hasText: /Je ne ferai pas|I won't do this/ }).click()
await p.locator('[data-filter="wontdo"]').click()
await p.waitForTimeout(400)
ok('filtre : seulement mes refus', (await cards().count()) === 2 && !(await titles()).includes('Garder A'), await titles())
ok('filtre : ?wont=1 dans l’adresse', new URL(p.url()).searchParams.get('wont') === '1')
await p.screenshot({ path: OUT + 'wont-do-filter.png' })
await p.keyboard.press('Escape')

// Combiné avec la recherche
await p.goto(`${B}/w/${WS}/board/${board.id}?wont=1&q=C`, { waitUntil: 'networkidle' })
await p.waitForTimeout(500)
ok('combiné à la recherche : une carte', (await cards().count()) === 1 && (await titles()).includes('Refusée C'), await titles())

// Retrait par la pastille
await p.goto(`${B}/w/${WS}/board/${board.id}?wont=1`, { waitUntil: 'networkidle' })
await p.waitForTimeout(500)
await p.locator('.tb-chip button').first().click()
await p.waitForTimeout(400)
ok('pastille retirée : 3 cartes', (await cards().count()) === 3 && !new URL(p.url()).searchParams.has('wont'))

// Tri : mes refus d’abord
await p.goto(`${B}/w/${WS}/board/${board.id}?sort=wontdo`, { waitUntil: 'networkidle' })
await p.waitForTimeout(500)
const order = await titles()
ok('tri : refus en premier', order.indexOf('Refusée B') < order.indexOf('Garder A') && order.indexOf('Refusée C') < order.indexOf('Garder A'), order)

// Revenir dessus : ouvrir la tâche et annuler le refus
await p.goto(`${B}/w/${WS}/board/${board.id}?wont=1`, { waitUntil: 'networkidle' })
await p.waitForTimeout(500)
await p.locator(`[data-task-id="${b}"]`).first().click()
await p.waitForTimeout(600)
ok('panneau ouvert sur la tâche refusée', new URL(p.url()).searchParams.get('task') === b)
await api(`/api/boards/tasks/${b}/toggle_wont_do`, 'PUT')
const after = (await api(`/api/boards/${board.id}`)).columns[0].tasks.find((t) => t.id === b)
ok('refus annulé', !after.wont_do.includes(uid))
ok('aucune erreur page', !errors.length, errors.join(' | '))
await browser.close()
