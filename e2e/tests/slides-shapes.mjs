// Présentations : bibliothèque de formes et connecteurs (ADR 0023, issue #500). Une forme choisie dans la grille,
// deux éléments reliés par le bouton « Relier », un connecteur tiré depuis une poignée de côté, le suivi quand un
// élément bouge, le tracé en équerre, puis le détachement quand un élément relié est supprimé.
import { OUT, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

const t = await start('slides shapes', 1500, 950)
const { alice: p } = t
const deck = await t.mk('Formes et connecteurs', null, { default_view: 'slides', content: undefined })

await t.open(p, deck.id)
await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click().catch(() => {})
await p.waitForSelector('.deck .rail-item', { timeout: 20000 })
await p.waitForSelector('.deck .frame', { timeout: 20000 })
await p.waitForTimeout(800)

const frame = p.locator('.frame')
const els = (type) => frame.locator(`.sv-el[data-type="${type}"]`)
const pathOf = async (loc) => (await loc.locator('path:not(.sv-hit)').first().getAttribute('d')) || ''
/** Sélection au clavier (liste des éléments) : le trait d'un connecteur est trop fin pour un clic fiable. */
const selectConnector = async () => { const id = await els('connector').first().getAttribute('data-el'); await p.locator(`[data-kb="${id}"]`).focus() }
const xInput = p.locator('[data-slides-props] .grid2 input').nth(0)

// 1. Bibliothèque de formes : une grille, au clavier comme à la souris.
const shapeBtn = p.locator('.bar [data-add-shape]')
ok('bouton Formes dans la barre', (await shapeBtn.count()) === 1)
await shapeBtn.click()
const dialog = p.locator('[role=dialog]').filter({ has: p.locator('[data-shape]') })
await dialog.waitFor({ timeout: 10000 })
ok('la grille propose 14 formes', (await dialog.locator('[data-shape]').count()) === 14)
ok('chaque forme a un nom accessible', (await dialog.locator('[data-shape]').evaluateAll((b) => b.every((x) => (x.getAttribute('aria-label') || '').length > 2))))
await dialog.locator('[data-shape="star5"]').click()
await p.waitForSelector('.frame .sv-el[data-type="shape"]', { timeout: 10000 })
ok('étoile insérée comme forme', (await els('shape').count()) === 1)
ok('la forme est un tracé SVG fermé', /Z$/.test(await pathOf(els('shape').first())))
ok('la poignée de connecteur est proposée sur la forme sélectionnée', (await p.locator('.sel [data-connect]').count()) === 4)

// 2. Une seconde forme (hexagone) déplacée à droite, puis les deux sont reliées.
await shapeBtn.click()
await dialog.waitFor({ timeout: 10000 })
await dialog.locator('[data-shape="hexagon"]').click()
await until(async () => (await els('shape').count()) === 2, 40, 100)
await xInput.fill('1300')
await xInput.press('Enter')
await p.waitForTimeout(300)
const connectBtn = p.locator('.bar [data-add-connector]')
ok('« Relier » est désactivé sans deux éléments sélectionnés', await connectBtn.isDisabled())
await els('shape').nth(0).click({ position: { x: 20, y: 20 } }).catch(() => {})
await els('shape').nth(1).click({ modifiers: ['Shift'] })
ok('« Relier » est activé avec deux éléments', await until(async () => !(await connectBtn.isDisabled()), 20, 100))
await connectBtn.click()
await p.waitForSelector('.frame .sv-el[data-type="connector"]', { timeout: 10000 })
ok('un connecteur est créé et sélectionné', (await els('connector').count()) === 1 && (await p.locator('[data-connector-props]').count()) === 1)
const d1 = await pathOf(els('connector').first())
ok('le tracé est une ligne droite', /^M[\d. -]+ L[\d. -]+$/.test(d1), d1)
ok('le connecteur ne laisse pas de poignées de redimensionnement', (await p.locator('.sel .handle:not(.conn)').count()) === 0)
await p.screenshot({ path: `${OUT}slides-shapes-connector.png` })

// 3. Le connecteur suit l'élément quand il bouge (champ X de l'inspecteur).
await els('shape').nth(1).click()
await xInput.fill('1100')
await xInput.press('Enter')
await until(async () => (await pathOf(els('connector').first())) !== d1, 40, 100)
const d2 = await pathOf(els('connector').first())
ok('le tracé change quand l’élément relié bouge', d2 !== d1, `${d1} -> ${d2}`)

// 4. Tracé en équerre : que des segments horizontaux ou verticaux.
await selectConnector()
await p.locator('[data-route="elbow"]').click()
await until(async () => ((await pathOf(els('connector').first())).match(/L/g) || []).length >= 1, 40, 100)
const dz = await pathOf(els('connector').first())
const pts = [...dz.matchAll(/[ML]([\d.-]+) ([\d.-]+)/g)].map((m) => [Number(m[1]), Number(m[2])])
ok('équerre : segments horizontaux ou verticaux', pts.length >= 2 && pts.every((q, i) => i === 0 || q[0] === pts[i - 1][0] || q[1] === pts[i - 1][1]), dz)

// 5. Connecteur tiré depuis la poignée d'un côté vers un autre élément.
await p.locator('.rail-head .primary').click()
await until(async () => (await p.locator('.rail-item').count()) === 2, 40, 150)
await p.locator('.bar [data-add-shape]').click()
await dialog.waitFor({ timeout: 10000 })
await dialog.locator('[data-shape="triangle"]').click()
await p.locator('.bar [data-add-shape]').click()
await dialog.waitFor({ timeout: 10000 })
await dialog.locator('[data-shape="diamond"]').click()
await until(async () => (await els('shape').count()) === 2, 40, 100)
await xInput.fill('1300')
await xInput.press('Enter')
await p.waitForTimeout(300)
await els('shape').nth(0).click({ position: { x: 200, y: 250 } }).catch(() => {})
const handle = p.locator('.sel [data-connect="right"]')
await handle.waitFor({ timeout: 5000 })
const hb = await handle.boundingBox()
const target = await els('shape').nth(1).boundingBox()
await p.mouse.move(hb.x + hb.width / 2, hb.y + hb.height / 2)
await p.mouse.down()
await p.mouse.move(target.x + target.width / 2 - 40, target.y + target.height / 2, { steps: 8 })
ok('pendant le tracé, l’élément visé est mis en évidence', (await p.locator('[data-connect-target]').count()) === 1)
await p.mouse.move(target.x + target.width / 2 - 30, target.y + target.height / 2, { steps: 2 })
await p.mouse.up()
await p.waitForSelector('.frame .sv-el[data-type="connector"]', { timeout: 10000 })
ok('le tirage depuis la poignée crée un connecteur', (await els('connector').count()) === 1)
ok('ses deux bouts sont accrochés', (await p.locator('[data-connector-side]').count()) === 2)

// 6. Supprimer un élément relié détache le connecteur, qui reste en place.
const before = await pathOf(els('connector').first())
await els('shape').nth(1).click()
await p.keyboard.press('Delete')
await until(async () => (await els('shape').count()) === 1, 40, 100)
ok('le connecteur reste après la suppression de l’élément relié', (await els('connector').count()) === 1)
await selectConnector()
ok('le bout sans élément devient libre', await until(async () => (await p.locator('[data-connector-free="to"]').count()) === 1, 30, 100))
ok('le tracé ne bouge pas à la suppression', (await pathOf(els('connector').first())) === before)
await p.screenshot({ path: `${OUT}slides-shapes-detached.png` })

// 7. Annuler rétablit le lien et le connecteur reste cohérent après un rechargement.
await p.keyboard.press('Control+z')
await until(async () => (await els('shape').count()) === 2, 40, 100)
ok('annuler rétablit l’élément', (await els('shape').count()) === 2)
await p.waitForTimeout(3500)
await p.reload({ waitUntil: 'networkidle' })
await p.waitForSelector('.deck .frame', { timeout: 20000 })
await p.waitForTimeout(500)
ok('après rechargement : formes et connecteur conservés', (await els('shape').count()) === 2 && (await els('connector').count()) === 1)

await t.done()
