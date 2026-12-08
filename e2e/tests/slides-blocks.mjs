// Présentations, éléments tableau, bloc de code et formule LaTeX (ADR 0023, issue #494) : ajouter chacun,
// saisir, ajouter une ligne, rendu identique dans la miniature, annuler.
import { B, WS, ok, launch, login, api as call } from '../lib/index.mjs'

const settle = async (loc, n, tries = 60) => {
  for (let i = 0; i < tries; i++) {
    if ((await loc.count()) === n) return true
    await new Promise((r) => setTimeout(r, 150))
  }
  return false
}

const alice = await launch(1500, 950)
await login(alice.page)
const p = alice.page
const api = (path, method, body) => call(p, path, method, body)
const deck = await api(`/api/workspaces/${WS}/pages`, 'POST', { title: 'Blocs', default_view: 'slides' })
await p.goto(`${B}/w/${WS}/doc/${deck.id}`, { waitUntil: 'networkidle' })
await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click().catch(() => {})
await p.waitForSelector('.deck .frame', { timeout: 20000 })
await p.waitForSelector('.deck .rail-item', { timeout: 20000 })
await p.waitForTimeout(1000)

// Tableau : ajout (édition ouverte), saisie dans deux cellules, nouvelle ligne.
await p.locator('[data-add-table]').click()
await p.waitForSelector('.frame .ee-table input[data-cell="0:0"]')
await p.keyboard.type('Nom')
await p.locator('.frame .ee-table input[data-cell="0:1"]').click()
await p.keyboard.type('Note')
await p.locator('[data-table-op="addRow"]').click()
ok('tableau : 4 lignes après ajout', await settle(p.locator('.frame .ee-table tr'), 4))
await p.keyboard.press('Escape')
await p.locator('.frame').click({ position: { x: 5, y: 5 } })
ok('tableau rendu avec ses cellules', await settle(p.locator('.frame .sv-el[data-type="table"] th'), 3))
ok('tableau : texte saisi', (await p.locator('.frame .sv-el[data-type="table"]').textContent()).includes('Nom'))

// Bloc de code colorié.
await p.locator('[data-add-code]').click()
await p.waitForSelector('.frame .ee-src')
await p.keyboard.type('const a = 1')
await p.locator('[data-code-language]').selectOption('javascript')
await p.locator('.frame').click({ position: { x: 5, y: 5 } })
ok('code : rendu', await settle(p.locator('.frame .sv-el[data-type="code"] pre'), 1))
ok('code : coloration comme dans les pages', await settle(p.locator('.frame .sv-el[data-type="code"] .hljs-keyword'), 1))

// Formule LaTeX rendue par KaTeX.
await p.locator('[data-add-math]').click()
await p.waitForSelector('.frame .ee-src')
await p.locator('.frame .ee-src').fill('\\frac{a}{b}')
await p.locator('.frame').click({ position: { x: 5, y: 5 } })
ok('formule : rendu KaTeX', await settle(p.locator('.frame .sv-el[data-type="math"] .katex'), 1))

// Miniature : le rendu est le même (tableau, code et formule).
ok('miniature : tableau, code et formule', await settle(p.locator('.rail-item .sv-el[data-type="table"], .rail-item .sv-el[data-type="code"], .rail-item .sv-el[data-type="math"]'), 3))

// Annuler : la formule, puis le code, puis le tableau disparaissent.
const undo = p.getByRole('button', { name: /^(Undo|Annuler)$/ })
for (let i = 0; i < 12; i++) await undo.click().catch(() => {})
ok('annuler : plus aucun élément', await settle(p.locator('.frame .sv-el'), 0, 80))

ok('aucune erreur page', !alice.errors.length, alice.errors.join(' | '))
await alice.browser.close()
