// Présentations : thème de présentation (ADR 0023, issue #526). Choisir un thème et sa variante dans le panneau
// de propriétés (sans sélection) change les couleurs, les polices et les formes de toute la présentation : canevas,
// miniatures, mode présentation. Le thème est une propriété du document : une autre personne le voit à l'identique,
// quel que soit son propre thème d'application, et il survit à un rechargement.
import { B, OUT, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

const t = await start('slides theme', 1500, 950)
const { alice: p } = t
const carol = await t.person('carol-theme@x.io')

const deck = await t.mk('Thème', null, { default_view: 'slides', content: undefined })
await t.open(p, deck.id)
await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click().catch(() => {})
await p.waitForSelector('.deck .rail-item', { timeout: 20000 })
await p.waitForSelector('.deck .frame', { timeout: 20000 })
await p.waitForTimeout(800)

// riso, variante sombre : fond #1a1830 = rgb(26, 24, 48).
const RISO_DARK = 'rgb(26, 24, 48)'
const stageBg = (page, sel) => page.evaluate((s) => { const el = document.querySelector(s); return el ? getComputedStyle(el).backgroundColor : '' }, sel)

const picker = p.locator('[data-slides-theme]')
ok('le sélecteur de thème est dans le panneau de propriétés', (await picker.count()) === 1)
ok('six thèmes proposés', (await picker.locator('[data-theme-id]').count()) >= 6)
const before = await stageBg(p, '.frame .sv-stage')
ok('thème par défaut : variante claire (déterministe)', (await picker.locator('[data-theme-mode="light"]').getAttribute('aria-checked')) === 'true')

await p.locator('.frame .sv-stage').click({ position: { x: 5, y: 5 } }).catch(() => {})
await picker.locator('[data-theme-id="riso"]').click()
await picker.locator('[data-theme-mode="dark"]').click()
ok('le canevas prend le fond du thème choisi', await until(async () => (await stageBg(p, '.frame .sv-stage')) === RISO_DARK, 40, 150), `${before} -> ${await stageBg(p, '.frame .sv-stage')}`)
ok('la miniature du rail aussi', await until(async () => (await stageBg(p, '.rail-item .sv-stage')) === RISO_DARK, 40, 150))
ok('police des titres et rayon du thème exposés sur la diapositive', await p.evaluate(() => {
  const s = getComputedStyle(document.querySelector('.frame .sv-stage'))
  return /Bricolage/.test(s.getPropertyValue('--font-display')) && s.getPropertyValue('--slide-radius').trim() === '28'
}))
ok('le choix est marqué dans le sélecteur', (await picker.locator('[data-theme-id="riso"]').getAttribute('aria-checked')) === 'true')
await p.screenshot({ path: `${OUT}slides-theme-editor.png` })

// Mode présentation.
await p.locator('[data-present-start]').click()
await p.waitForSelector('.ps')
ok('présentation : même fond', await until(async () => (await stageBg(p, '.ps .sv-stage')) === RISO_DARK, 40, 150))
await p.keyboard.press('Escape')
await p.waitForSelector('.deck .frame', { timeout: 15000 })

// Rechargement : le thème est dans le document.
await p.reload({ waitUntil: 'networkidle' })
await p.waitForSelector('.deck .frame', { timeout: 20000 })
ok('après rechargement : le thème est conservé', await until(async () => (await stageBg(p, '.frame .sv-stage')) === RISO_DARK, 40, 150))

// Changer encore de thème : le nouveau remplace l'ancien.
await p.locator('.frame .sv-stage').click({ position: { x: 5, y: 5 } }).catch(() => {})
await picker.locator('[data-theme-id="sumi"]').click()
ok('autre thème : fond sumi sombre', await until(async () => (await stageBg(p, '.frame .sv-stage')) === 'rgb(20, 19, 15)', 40, 150))

// Une autre personne, en lecture, voit le même thème, même avec une préférence de couleur système opposée.
await t.share(deck.id, { user_id: carol.id, role: 'read', inherit: true })
await carol.page.emulateMedia({ colorScheme: 'light' })
await carol.page.goto(`${B}/shared/${deck.id}`, { waitUntil: 'networkidle' })
await carol.page.waitForSelector('.deck .frame', { timeout: 20000 })
ok('lecteur : même thème que l’auteur', await until(async () => (await stageBg(carol.page, '.frame .sv-stage')) === 'rgb(20, 19, 15)', 40, 150))
ok('lecteur : le sélecteur est désactivé', (await carol.page.locator('[data-slides-theme] [data-theme-id]').first().isDisabled()))

await t.done()
