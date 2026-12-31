// Gestes sur place : cocher et reporter une tâche depuis l'accueil, ouvrir à côté depuis les menus.
import { B, WS, OUT, ok, launch, login, api as call } from '../lib/index.mjs'
const { browser, page: p, errors } = await launch(1400, 950)
await login(p)
const api = (path, method, body) => call(p, path, method, body)
const uid = await api('/api/auth/me').then((m) => m.user?.id ?? m.id)
await api(`/api/workspaces/${WS}/prefs`, 'PATCH', { dashboard: null, modes: { boards: 'write' }, modesChosen: true })
const stamp = Date.now().toString(36)
const board = await api(`/api/workspaces/${WS}/boards`, 'POST', { name: `Gestes ${stamp}`, with_default_columns: true })
const col = (await api(`/api/boards/${board.id}`)).columns[0]
const mk = async (title, days) => {
  const t = await api(`/api/boards/columns/${col.id}/tasks`, 'POST', { title, assignees: [uid], due_date: new Date(Date.now() + days * 86400000).toISOString() })
  return t.task?.id ?? t.id
}
// Très en retard : en tête des listes, quoi que contienne l'espace de test.
const late = `Retard ${stamp}`, other = `Autre ${stamp}`
const t1 = await mk(late, -4000), t2 = await mk(other, -3999)
const task = async (id) => (await api(`/api/boards/tasks/${id}`)).task
const until = async (f) => { for (let i = 0; i < 40; i++) { if (await f()) return true; await p.waitForTimeout(150) } return false }
const home = async () => { await p.goto(`${B}/w/${WS}`, { waitUntil: 'networkidle' }); await p.locator('.srow', { hasText: late }).first().waitFor() }
const row = (title) => p.locator('.spanel', { hasText: /My tasks|Mes tâches/ }).locator('.srow', { hasText: title })
const lateRow = (title) => p.locator('.home-today .srow', { hasText: title })
const at = () => new URL(p.url()).pathname

await home()
await p.screenshot({ path: OUT + 'quick-task.png' })
await row(late).locator('.qc').click()
ok('a tick completes the task', await until(async () => (await task(t1)).is_completed))
ok('the row leaves both panels', await until(async () => !(await row(late).count()) && !(await lateRow(late).count())))
ok('ticking stays on the home page', at() === `/w/${WS}`)
await p.locator('.toast', { hasText: late }).getByRole('button', { name: /Undo|Annuler/ }).click()
ok('undo reopens it', await until(async () => !(await task(t1)).is_completed))
ok('the row comes back unticked', await until(async () => await row(late).count() === 1) && !(await row(late).locator('.qc.on').count()))

await row(other).locator('.qd-btn').click()
await p.locator('.dp-q').nth(1).waitFor()
await p.screenshot({ path: OUT + 'quick-task-due.png' })
const before = (await task(t2)).due_date
await p.locator('.dp-q').nth(1).click()
ok('tomorrow postpones the task', await until(async () => +new Date((await task(t2)).due_date) > Date.now()))
ok('it is no longer late', await until(async () => !(await lateRow(other).count())))
await p.locator('.toast').filter({ hasText: /Due date moved|Échéance déplacée/ }).getByRole('button', { name: /Undo|Annuler/ }).click()
ok('undo gives the date back', await until(async () => (await task(t2)).due_date === before))
ok('postponing stays on the home page', at() === `/w/${WS}`)

// Clavier : la case et l'échéance sont des boutons ; la ligne ouvre la tâche.
await home()
await lateRow(late).locator('.qc').focus()
await p.keyboard.press('Space')
ok('the keyboard ticks too', await until(async () => (await task(t1)).is_completed) && at() === `/w/${WS}`)
await row(other).locator('.stitle').click()
await p.waitForURL(/\/board\//)
ok('the rest of the row opens the task', at().includes(board.id))

// Tableau en lecture : les deux gestes restent ; verrouillé : la case seule.
await api(`/api/workspaces/${WS}/prefs`, 'PATCH', { modes: { boards: 'read' } })
await p.goto(`${B}/w/${WS}`, { waitUntil: 'networkidle' }); await row(other).waitFor()
await row(other).locator('.qd-btn').click()
await p.locator('.dp-q').nth(1).click()
ok('postponing works while reading', await until(async () => +new Date((await task(t2)).due_date) > Date.now()))
await api(`/api/boards/tasks/${t2}`, 'PUT', { due_date: before })
await api(`/api/workspaces/${WS}/prefs`, 'PATCH', { modes: { boards: 'restricted' } })
await p.goto(`${B}/w/${WS}`, { waitUntil: 'networkidle' }); await row(other).waitFor()
ok('locked boards keep the tick only', await row(other).locator('button.qc').count() === 1 && await row(other).locator('.qd-btn').count() === 0)
await api(`/api/workspaces/${WS}/prefs`, 'PATCH', { modes: { boards: 'write' } })

// Ouvrir à côté.
const side = /^(Open to the side|Ouvrir sur le côté)$/
await p.goto(`${B}/w/${WS}/board/${board.id}`, { waitUntil: 'networkidle' })
await p.locator(`[data-task-id="${t2}"]`).first().click({ button: 'right' })
ok('a card offers a tab and the side', await p.locator('.menu').getByText(side).count() === 1)
await p.keyboard.press('Escape'); await p.locator('.menu').waitFor({ state: 'detached' })
await p.locator('.sb-item, aside a', { hasText: /My tasks|Mes tâches/ }).first().click({ button: 'right' })
await p.locator('.menu').getByText(side).click()
const split = await until(() => p.evaluate((ws) => { const s = JSON.parse(localStorage.getItem(`looty.tabs.${ws}`)); return s.tabs.find((t) => t.id === s.split)?.path.endsWith('/my-tasks') }, WS))
ok('the sidebar opens a screen to the side', split && at().includes(board.id))
await p.waitForTimeout(1200)
await p.screenshot({ path: OUT + 'open-aside.png' })
await api(`/api/workspaces/${WS}/prefs`, 'PATCH', { modes: { boards: 'read' } })
ok('no page error', errors.length === 0, errors.join(' / '))
await browser.close()
