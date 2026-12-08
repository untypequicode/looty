// Menu « … » d'une page de l'arborescence : la suppression passe par la confirmation (le menu se ferme
// en place, sans se redessiner ailleurs), et « + » / « Ajouter un sous-document » / bouton en bas de
// page offrent le même choix que « Nouveau » à la racine, création sous la page parente.
import { B, WS, OUT, ok, launch, login, api } from '../lib/index.mjs'

const N = Date.now() % 100000
const { browser, page: p, errors } = await launch(1440, 950)
await login(p)
await api(p, `/api/workspaces/${WS}/prefs`, 'PATCH', { modes: { docs: 'write', boards: 'write', calendar: 'write' }, modesChosen: true })
const pages = () => api(p, `/api/workspaces/${WS}/pages`)
const mk = (title, parent_id = null) => api(p, `/api/workspaces/${WS}/pages`, 'POST', { title, parent_id })

const parent = await mk(`Parent ${N}`)
const victim = await mk(`A supprimer ${N}`)
await p.goto(`${B}/w/${WS}`, { waitUntil: 'networkidle' })

const row = (title) => p.locator('.tree-row', { hasText: title }).first()
const more = (title) => row(title).getByRole('button', { name: /^(More|Plus)/ })
const menuItem = (re) => p.locator('.ui-menu').getByRole('menuitem', { name: re })
const DELETE = /^(Delete|Supprimer)$/

// --- Suppression : confirmation, sans saut du menu ---
await row(victim.title).hover()
await more(victim.title).click()
await p.locator('.ui-menu').waitFor()
const btn = await more(victim.title).boundingBox()
const box = await p.locator('.ui-menu').boundingBox()
// Ancré au bouton : dessous, ou au-dessus quand la place manque en bas de l'écran.
const touches = !!box && !!btn && (Math.abs(box.y - (btn.y + btn.height)) < 24 || Math.abs(box.y + box.height - btn.y) < 24)
ok('menu : ancré au bouton « … »', touches && Math.abs(box.x - btn.x) < 300, JSON.stringify({ box, btn }))
await menuItem(DELETE).click()
const dialog = p.getByRole('dialog').filter({ hasText: victim.title })
await dialog.waitFor({ timeout: 5000 })
await p.waitForTimeout(400)
ok('suppression : le menu est refermé (pas de second menu)', (await p.locator('.ui-menu').count()) === 0)
ok('suppression : confirmation affichée, page pas encore supprimée', (await pages()).some((x) => x.id === victim.id))
await p.screenshot({ path: OUT + 'page-menu-delete-confirm.png' })
await dialog.getByRole('button', { name: /^(Cancel|Annuler)$/ }).click()
await p.waitForTimeout(300)
ok('annuler garde la page', (await pages()).some((x) => x.id === victim.id))
await row(victim.title).hover()
await more(victim.title).click()
await menuItem(DELETE).click()
await p.getByRole('dialog').filter({ hasText: victim.title }).getByRole('button', { name: DELETE }).click()
await p.waitForTimeout(800)
ok('confirmer met la page à la corbeille', !(await pages()).some((x) => x.id === victim.id))

// --- Sous-document : le choix de la racine, sous la page parente ---
const kidsOf = async () => (await pages()).filter((x) => x.parent_id === parent.id)
const choose = (re) => menuItem(re).click()
const t = (a, b) => new RegExp(`^(${a}|${b})$`)
await p.goto(`${B}/w/${WS}`, { waitUntil: 'networkidle' })

// 1. « + » de la ligne : le choix s'ouvre, sans document personnel.
await row(parent.title).hover()
await row(parent.title).getByRole('button', { name: t('Add sub-document', 'Ajouter un sous-document') }).click()
await p.locator('.ui-menu').waitFor()
const names = (await p.locator('.ui-menu [role=menuitem]').allInnerTexts()).map((n) => n.trim())
const wanted = [t('Document', 'Document'), t('Canvas', 'Canevas'), t('Presentation', 'Présentation'), t('From a template…', 'Depuis un modèle…'), t('LaTeX project', 'Projet LaTeX'), t('Website', 'Site web'), t('Python notebook', 'Notebook Python')]
// Les modèles ne sont proposés que s'il y en a : on exige les types qui existent toujours.
const always = wanted.filter((_, i) => i !== 3)
ok('choix : types de la racine', always.every((re) => names.some((n) => re.test(n))), names.join(' | '))
ok('choix : pas de document personnel sous une page', !names.some((n) => /personal|personnel/i.test(n)))
await p.keyboard.press('ArrowDown')
ok('choix : navigation au clavier', (await p.locator('.ui-menu .menu-item.active').count()) === 1)
await p.screenshot({ path: OUT + 'page-menu-subdoc-chooser.png' })
await choose(t('Canvas', 'Canevas'))
await p.waitForURL(/\/doc\//, { timeout: 8000 })
let kids = await kidsOf()
ok('« + » : un canevas sous la page', kids.length === 1 && kids[0].default_view === 'canvas', JSON.stringify(kids.map((k) => k.default_view)))

// 2. Menu « … » → « Ajouter un sous-document » : présentation.
await p.goto(`${B}/w/${WS}`, { waitUntil: 'networkidle' })
await row(parent.title).hover()
await more(parent.title).click()
await menuItem(t('Add sub-document', 'Ajouter un sous-document')).click()
await p.waitForTimeout(400)
ok('menu « … » : refermé, seul le choix reste ouvert', (await p.locator('.ui-menu').count()) === 1)
await p.locator('.ui-menu').waitFor()
await choose(t('Presentation', 'Présentation'))
await p.waitForURL(/\/doc\//, { timeout: 8000 })
kids = await kidsOf()
ok('menu « … » : une présentation sous la page', kids.some((k) => k.default_view === 'slides'), JSON.stringify(kids.map((k) => k.default_view)))

// 3. Bouton en bas de la page : projet LaTeX, puis document.
await p.goto(`${B}/w/${WS}/doc/${parent.id}`, { waitUntil: 'networkidle' })
await p.locator('.child.new').click()
await choose(t('LaTeX project', 'Projet LaTeX'))
await p.waitForURL((u) => !u.pathname.endsWith(parent.id), { timeout: 8000 })
kids = await kidsOf()
ok('bas de page : un projet LaTeX sous la page', kids.some((k) => k.project_kind === 'latex'), JSON.stringify(kids.map((k) => k.project_kind)))
await p.goto(`${B}/w/${WS}/doc/${parent.id}`, { waitUntil: 'networkidle' })
await p.locator('.child.new').click()
await choose(t('Document', 'Document'))
await p.waitForURL((u) => !u.pathname.endsWith(parent.id), { timeout: 8000 })
kids = await kidsOf()
ok('bas de page : un document sous la page', kids.length === 4, String(kids.length))

// Les sous-documents apparaissent sous la page, dans l'arborescence.
await p.goto(`${B}/w/${WS}/doc/${parent.id}`, { waitUntil: 'networkidle' })
ok('la page liste ses sous-documents', (await p.locator('.child-grid a.child').count()) === 4)

ok('aucune erreur page', !errors.length, errors.join(' | '))
await browser.close()
