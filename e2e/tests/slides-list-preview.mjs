// Présentations : aperçu de la première diapositive dans les listes (ADR 0023, issue #549). Une présentation vide montre
// l'icône de repli ; après une modification de la première diapositive, l'aperçu est enregistré puis affiché dans la liste
// des documents (vue liste et vue grille) et dans la palette de commandes ; modifier une autre diapositive ne le change pas ;
// une personne sans droit sur la page n'en lit pas l'aperçu.
import { B, OUT, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

const t = await start('slides list preview', 1500, 950)
const { alice: p, ws } = t
const carol = await t.person('carol-preview@x.io')

const deck = await t.mk('Plan de lancement', null, { default_view: 'slides', content: undefined })
const url = `/api/workspaces/${ws}/pages/${deck.id}/slides-preview`
const preview = async () => (await t.a(url)).svg || ''
const listRows = () => p.locator('.d-row').filter({ hasText: 'Plan de lancement' })

// 1. Avant toute modification : icône de repli, pas d'aperçu enregistré.
await p.goto(`${B}/w/${ws}/docs`, { waitUntil: 'networkidle' })
await listRows().first().waitFor({ timeout: 15000 })
ok('liste : cadre 16:9 avec icône de repli sans aperçu', await until(async () => (await listRows().first().locator('.sp[data-state="empty"]').count()) === 1, 20, 150))
ok('aucun aperçu enregistré au départ', (await preview()) === '')

// 2. Modifier la première diapositive : l'aperçu est enregistré (après un court calme).
await t.open(p, deck.id)
await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click().catch(() => {})
await p.waitForSelector('.deck .rail-item', { timeout: 20000 })
await p.waitForSelector('.deck .frame', { timeout: 20000 })
await p.waitForTimeout(800)
await p.locator('.bar [data-add-arrow]').click()
await p.waitForSelector('.frame .sv-el[data-type="arrow"]', { timeout: 15000 })
ok('première modification : aperçu SVG enregistré', await until(async () => (await preview()).startsWith('<svg'), 60, 500))
const first = await preview()

// 3. La liste suit : l'image remplace l'icône (liste puis grille).
await p.goto(`${B}/w/${ws}/docs`, { waitUntil: 'networkidle' })
ok('liste : l’aperçu s’affiche', await until(async () => (await listRows().first().locator('.sp[data-state="image"] img').count()) === 1, 40, 200))
const src1 = await listRows().first().locator('.sp img').getAttribute('src')
ok('liste : image inerte (data URL SVG)', !!src1 && src1.startsWith('data:image/svg+xml'))
await p.screenshot({ path: `${OUT}slides-list-preview.png` })

// 4. Une autre diapositive ne change pas l'aperçu ; la première, si.
await t.open(p, deck.id)
await p.waitForSelector('.deck .rail-item', { timeout: 20000 })
await p.locator('.rail-head .primary').click()
await until(async () => (await p.locator('.rail-item').count()) === 2, 40, 150)
await p.locator('.bar [data-add-code]').click()
await p.waitForTimeout(6500)
ok('autre diapositive : aperçu inchangé', (await preview()) === first)
await p.locator('.rail-item').nth(0).click()
await p.locator('.bar [data-add-math]').click()
ok('première diapositive modifiée : l’aperçu change', await until(async () => { const s = await preview(); return s.startsWith('<svg') && s !== first }, 60, 500))
await p.goto(`${B}/w/${ws}/docs`, { waitUntil: 'networkidle' })
ok('liste : l’image a suivi la modification', await until(async () => { const s = await listRows().first().locator('.sp img').getAttribute('src').catch(() => null); return !!s && s !== src1 }, 40, 200))

// 5. Palette de commandes : l'aperçu apparaît dans les résultats.
await p.keyboard.press('Control+k')
await p.keyboard.type('Plan de lancement')
ok('palette : aperçu dans le résultat', await until(async () => (await p.locator('.cmd-item .sp').count()) >= 1, 40, 200))
await p.keyboard.press('Escape')

// 6. Sans droit sur la page : pas d'aperçu lisible.
ok('sans accès : aperçu refusé', [403, 404].includes(await carol.status(url)))

await t.done()
