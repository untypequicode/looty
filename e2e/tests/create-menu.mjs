// Bouton « + » : tout se crée depuis n'importe quel écran, même quand le domaine est en lecture.
import { B, WS, OUT, ok, launch, login, api } from '../lib/index.mjs'
const { browser, page: p, errors } = await launch(1400, 950)
await login(p)
await p.goto(`${B}/w/${WS}/my-tasks`, { waitUntil: 'networkidle' })

const menu = p.locator('.ui-menu')
const pick = async (label) => { await p.locator('.sb-create').click(); await menu.locator('.menu-item', { hasText: label }).click() }
const dialog = p.locator('[role=dialog]').last()

await p.locator('.sb-create').click()
ok('task, document, board, event and import', await menu.locator('.menu-item').count() === 5)
await p.screenshot({ path: OUT + 'create-menu.png' })
await p.keyboard.press('Escape')

const title = `Point ${Date.now()}`
await pick(/événement|event/i)
const start = await dialog.locator('input[type=date]').first().inputValue()
ok('the event form starts filled in', /^\d{4}-\d\d-\d\d$/.test(start), start)
await dialog.locator('.evf-title input, input.evf-title').first().fill(title)
await dialog.locator('.evf-title input, input.evf-title').first().press('Enter')
await dialog.waitFor({ state: 'detached' })
const from = new Date(Date.now() - 86400000).toISOString(), to = new Date(Date.now() + 3 * 86400000).toISOString()
const cal = await api(p, `/api/workspaces/${WS}/calendars/events?from=${from}&to=${to}`)
ok('the event is saved without leaving the page', JSON.stringify(cal).includes(title) && p.url().endsWith('/my-tasks'), JSON.stringify(cal).slice(0, 80))

await pick(/Importer|Import/)
ok('the import window opens', await p.locator('.tf-drop').isVisible())
await p.keyboard.press('Escape')

await pick(/Nouveau document|New document/)
await p.waitForURL(/\/doc\//)
await p.locator('.ProseMirror[contenteditable=true]').first().waitFor()
ok('a new document is ready to write in', true)

ok('no page errors', errors.length === 0, errors.join(' | '))
await browser.close()
