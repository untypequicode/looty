// Fermeture des fenêtres : Échap et le clic à côté ne ferment que ce qui est au-dessus.
import { B, WS, OUT, ok, launch, login } from '../lib/index.mjs'
const { browser, page: p, errors } = await launch(1400, 950)
await login(p)

const id = (n) => `99999999-0000-4000-8000-00000000000${n}`
const [BOARD, COL, TASK, PAGE] = [1, 2, 3, 4].map(id)
const now = new Date().toISOString()
const json = (route, body) => route.fulfill({ contentType: 'application/json', body: JSON.stringify(body) })
const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="300" height="200"><rect width="300" height="200" fill="teal"/></svg>'
const task = {
  id: TASK, column_id: COL, title: 'Tâche avec image', position: 0, priority: 0, is_per_person: false, require_all_validations: false,
  is_completed: false, labels: [], assignees: [], validations: [], created_at: now, updated_at: now,
}
const doc = { id: PAGE, workspace_id: WS, title: 'Page à lire', content: '<h2>Un</h2><p>Texte</p><h2>Deux</h2>', position: 0, my_level: 'manage', created_at: now, updated_at: now }
await p.route(`**/api/workspaces/${WS}/prefs`, (r) => json(r, { modes: { docs: 'write', boards: 'write', calendar: 'write' }, modesChosen: true }))
await p.route(`**/api/boards/${BOARD}`, (r) => json(r, { id: BOARD, workspace_id: WS, name: 'Tableau', labels: [], columns: [{ id: COL, board_id: BOARD, name: 'À faire', position: 0, tasks: [task] }] }))
await p.route(`**/api/boards/tasks/${TASK}/attachments`, (r) => json(r, [{ id: 'a1', task_id: TASK, uploaded_by: 'u1', filename: 'schéma.svg', file_path: 'uploads/e2e-image.svg', mime_type: 'image/svg+xml', size_bytes: 200, created_at: now }]))
await p.route('**/uploads/e2e-image.svg', (r) => r.fulfill({ contentType: 'image/svg+xml', body: svg }))
await p.route(`**/api/workspaces/${WS}/drive?*`, (r) => json(r, { items: [{ id: 'f1', folder: '', name: 'notes.bin', is_dir: false, mime: 'application/octet-stream', size: 10, created_at: now, expires_at: null }], folder: '', can_upload: true, can_manage: true, used_bytes: 10, quota_bytes: 1e9, max_days: 30, day_choices: [7, 30], user_id: 'u1' }))
await p.route(`**/api/workspaces/${WS}/pages/${PAGE}`, (r) => json(r, doc))

const gone = (l) => l.waitFor({ state: 'detached', timeout: 3000 }).then(() => true, () => false)
const go = async (path) => { await p.goto(`${B}/w/${WS}/${path}`, { waitUntil: 'networkidle' }); await p.waitForTimeout(800) }

// 1. Image d'une tâche agrandie : le panneau de la tâche reste ouvert.
await go(`board/${BOARD}?task=${TASK}`)
const panel = p.locator('.task-panel')
const image = p.locator('.lb')
const enlarge = async () => { await p.locator('.att-thumb').click(); await image.waitFor(); await p.waitForTimeout(400) }
await enlarge()
await p.screenshot({ path: OUT + 'close-layers-image.png' })
await p.locator('.lb-inner img').click()
await p.waitForTimeout(400)
ok('image: a click on it closes nothing', await image.count() === 1 && await panel.count() === 1)
if (!await panel.count()) await go(`board/${BOARD}?task=${TASK}`)
if (!await image.count()) await enlarge()
await p.mouse.click(20, 500)
ok('image: a click beside closes it', await gone(image))
await p.waitForTimeout(400)
ok('image: the task panel stays open after a click beside', await panel.count() === 1)
if (!await panel.count()) await go(`board/${BOARD}?task=${TASK}`)
await enlarge()
await p.keyboard.press('Escape')
ok('image: Escape closes it', await gone(image))
await p.waitForTimeout(400)
ok('image: the task panel stays open after Escape', await panel.count() === 1)

// 2. Import en cours : Échap ne cache pas la fenêtre.
let release
const held = new Promise((r) => { release = r })
let importing = false
await go('docs')
await p.route(`**/api/workspaces/${WS}/pages`, async (r) => {
  if (r.request().method() !== 'POST') return r.fallback()
  importing = true
  await held
  return r.fulfill({ status: 500, contentType: 'application/json', body: '{"error":"stop"}' })
})
await p.getByRole('button', { name: /^(Importer|Import)/ }).first().click()
const dialog = p.locator('.dialog')
await dialog.locator('input[type=file]').setInputFiles({ name: 'note.md', mimeType: 'text/markdown', buffer: Buffer.from('# Note\n\nTexte') })
await dialog.locator('.dialog-footer button').last().click()
for (let i = 0; i < 50 && !importing; i++) await p.waitForTimeout(100)
await p.keyboard.press('Escape'); await p.waitForTimeout(500)
ok('import: Escape does not hide it while it runs', importing && await dialog.count() === 1)
release()
await p.waitForTimeout(1000)
await p.keyboard.press('Escape')
ok('import: Escape closes it once finished', await gone(dialog))

// 3. Aperçu d'un fichier : les raccourcis de l'app sont inactifs derrière.
await go('drive')
await p.locator('.dv-name').first().click()
const preview = p.locator('.pv')
await preview.waitFor()
await p.keyboard.press('c'); await p.waitForTimeout(500)
ok('file preview: "c" does not open a new task', await p.locator('.dialog').count() === 0)
if (await p.locator('.dialog').count()) await p.keyboard.press('Escape')
await p.keyboard.press('Escape')
ok('file preview: Escape closes it', await gone(preview))

// 4. Mode lecture : un clic dans le texte ferme le sommaire.
await go(`read/${PAGE}`)
const outline = p.locator('.rd-outline')
await p.locator('.rd-bar button').filter({ has: p.locator('svg') }).nth(0).click()
await outline.waitFor(); await p.waitForTimeout(400)
await p.mouse.click(1200, 700)
ok('reader: a click beside closes the outline', await gone(outline))

ok('no page errors', errors.length === 0, errors.join(' | '))
await browser.close()
