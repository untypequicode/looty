// Présentations : graphiques (ADR 0023, issue #501). Insertion par le bouton « Graphique », édition du petit tableau de
// données, trois types (barres, lignes, secteurs), limites 12 x 6, couleurs de la palette du thème, accessibilité
// (titre et résumé pour les lecteurs d'écran, avertissement sans titre), modification au double-clic, export Markdown.
import { OUT, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

const t = await start('slides chart', 1500, 950)
const { alice: p } = t
const deck = await t.mk('Graphiques', null, { default_view: 'slides', content: undefined })

await t.open(p, deck.id)
await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click().catch(() => {})
await p.waitForSelector('.deck .rail-item', { timeout: 20000 })
await p.waitForSelector('.deck .frame', { timeout: 20000 })
await p.waitForTimeout(800)
const addBtn = p.locator('.bar [data-add-chart]')
ok('bouton Graphique dans la barre', (await addBtn.count()) === 1)
const dialog = p.locator('[data-chart-dialog]')
const chartEl = p.locator('.frame .sv-el[data-type="chart"]')

// 1. Insertion d'un graphique en barres avec ses données.
await addBtn.click()
await dialog.waitFor({ timeout: 10000 })
ok('dialogue : trois types', (await dialog.getByRole('tab').count()) === 3)
ok('dialogue : tableau de données prérempli', (await dialog.locator('[data-chart-cat]').count()) === 4)
await dialog.locator('[data-chart-title]').fill('Ventes par trimestre')
await dialog.locator('[data-chart-cat="0"]').fill('T1')
await dialog.locator('[data-chart-cell="0:0"]').fill('12,5')
await dialog.locator('[data-chart-series="0"]').fill('Ventes')
await dialog.locator('[data-chart-add-col]').click()
await dialog.locator('[data-chart-cell="0:1"]').fill('3')
await dialog.locator('[data-chart-save]').click()
await chartEl.first().waitFor({ timeout: 15000 })
ok('barres : un rectangle par valeur', await until(async () => (await chartEl.locator('rect.sc-bar, svg[data-chart="bar"] rect[fill^="var(--pal-"]').count()) >= 8, 30, 150))
ok('barres : les couleurs sont des jetons de la palette', await chartEl.first().evaluate((el) => [...el.querySelectorAll('svg [fill]')].every((n) => /^(var\(--pal-[a-z]+\)|none|currentColor)$/.test(n.getAttribute('fill') || ''))))
const label = await chartEl.first().locator('svg').getAttribute('role')
ok('accessibilité : image avec titre et résumé', label === 'img' && (await chartEl.first().locator('svg > title').textContent()) === 'Ventes par trimestre' && /T1 : Ventes 12\.5, 2 3/.test((await chartEl.first().locator('svg > desc').textContent()) || ''))
ok('aucun avertissement « sans titre » pour un graphique titré', (await p.locator('[data-a11y-panel] [data-a11y-alt]').count()) === 0)

// 2. Modification au double-clic : passage en secteurs (la deuxième colonne n'est plus utilisée).
await chartEl.first().dblclick()
await dialog.waitFor({ timeout: 10000 })
ok('édition : le titre est repris', (await dialog.locator('input[data-chart-title]').inputValue()) === 'Ventes par trimestre')
await dialog.getByRole('tab', { name: /secteurs|pie/i }).click()
ok('secteurs : une seule colonne de données', (await dialog.locator('[data-chart-series]').count()) === 1)
await dialog.locator('[data-chart-save]').click()
await p.waitForSelector('.frame svg[data-chart="pie"]', { timeout: 15000 })
ok('secteurs : un secteur par catégorie non nulle', await until(async () => (await chartEl.first().locator('path.sc-slice').count()) === 4, 30, 150))

// 3. Limites : 12 lignes et 6 colonnes au plus.
await chartEl.first().dblclick()
await dialog.waitFor({ timeout: 10000 })
for (let i = 0; i < 10; i++) { if (await dialog.locator('[data-chart-add-row]').isEnabled()) await dialog.locator('[data-chart-add-row]').click() }
ok('limite : 12 lignes', (await dialog.locator('[data-chart-cat]').count()) === 12 && (await dialog.locator('[data-chart-add-row]').isDisabled()))
await dialog.locator('[data-chart-cell="0:0"]').fill('abc')
await dialog.locator('[data-chart-save]').click()
ok('valeur non numérique refusée', (await dialog.locator('[data-chart-error]').count()) === 1)
await dialog.locator('[data-chart-cell="0:0"]').fill('7')
await dialog.locator('[data-chart-save]').click()
await dialog.waitFor({ state: 'hidden', timeout: 10000 })

// 4. Panneau de propriétés : modifier les données d'un graphique sélectionné.
await chartEl.first().click()
await p.locator('[data-chart-edit]').click()
await dialog.waitFor({ timeout: 10000 })
ok('panneau : « Modifier les données » ouvre le dialogue', (await dialog.locator('[data-chart-cat]').count()) === 12)
await dialog.locator('[data-chart-save]').click()
await dialog.waitFor({ state: 'hidden', timeout: 10000 })

// 5. Un graphique sans titre ni texte alternatif est signalé.
await addBtn.click()
await dialog.waitFor({ timeout: 10000 })
await dialog.locator('[data-chart-save]').click()
await until(async () => (await chartEl.count()) === 2, 30, 150)
ok('sans titre : avertissement d’accessibilité avec champ de correction', await until(async () => (await p.locator('[data-a11y-panel] [data-a11y-alt]').count()) >= 1, 40, 200))
await p.waitForTimeout(3500) // laisse l'état collaboratif partir
await p.screenshot({ path: `${OUT}slides-chart-edit.png` })

// 6. Présentation : le graphique est un dessin (pas d'animation, pas de réseau), texte lisible.
await p.locator('[data-present-start]').click()
await p.waitForSelector('.ps')
ok('présentation : le graphique est affiché', (await p.locator('.ps svg[data-chart]').count()) >= 1)
await p.screenshot({ path: `${OUT}slides-chart-present.png` })
await p.keyboard.press('Escape')

// 7. Export Markdown : titre puis tableau des données.
const menu = p.locator('[data-export-menu]')
const [mdDl] = await Promise.all([p.waitForEvent('download', { timeout: 30000 }), (async () => { await menu.click(); await p.getByRole('menuitem', { name: /Markdown/ }).click() })()])
const md = await (await import('node:fs/promises')).readFile(await mdDl.path(), 'utf8')
ok('markdown : titre et tableau des données', md.includes('**Ventes par trimestre**') && /\| *\| *Ventes *\|/.test(md) && md.includes('| T1 |'), md)

await t.done()
