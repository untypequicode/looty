// Présentations : copier-coller entre deux présentations (presse-papiers système), raccourcis clavier,
// navigation au clavier annoncée, double-clic sur tableau, code et formule (ADR 0023, issue #495).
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
const mod = process.platform === 'darwin' ? 'Meta' : 'Control'

async function openDeck(title) {
  const deck = await api(`/api/workspaces/${WS}/pages`, 'POST', { title, default_view: 'slides' })
  await p.goto(`${B}/w/${WS}/doc/${deck.id}`, { waitUntil: 'networkidle' })
  await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click().catch(() => {})
  await p.waitForSelector('.deck .frame', { timeout: 20000 })
  await p.waitForSelector('.deck .rail-item', { timeout: 20000 })
  await p.waitForTimeout(1000)
  return deck
}
// Les changements passent par Yjs puis le rendu : on attend la valeur au lieu de la lire tout de suite.
const until = async (read, want, tries = 30) => {
  let v
  for (let i = 0; i < tries; i++) {
    v = await read()
    if (want(v)) return true
    await new Promise((r) => setTimeout(r, 100))
  }
  return false
}
const blank = () => p.locator('.frame').click({ position: { x: 5, y: 5 } })
const els = () => p.locator('.frame .sv-el')

// --- Présentation source : un tableau, un bloc de code et une formule.
await openDeck('Source copie')
await p.locator('[data-add-table]').click()
await p.waitForSelector('.frame .ee-table input[data-cell="0:0"]')
await p.keyboard.type('Nom')
await p.keyboard.press('Escape')
await p.locator('[data-add-code]').click()
await p.waitForSelector('.frame .ee-src')
await p.keyboard.type('const a = 1')
await p.keyboard.press('Escape')
await p.locator('[data-add-math]').click()
await p.waitForSelector('.frame .ee-src')
await p.locator('.frame .ee-src').fill('\\frac{a}{b}')
await p.keyboard.press('Escape')
await blank()
ok('source : 3 éléments', await settle(els(), 3))

// Copier tous les éléments (Ctrl+A puis Ctrl+C).
await p.keyboard.press(`${mod}+a`)
await p.keyboard.press(`${mod}+c`)
// L'annonce arrive après l'écriture dans le presse-papiers : on l'attend.
let live = ''
for (let i = 0; i < 20 && !live; i++) {
  live = await p.evaluate(() => document.querySelector('[data-live]')?.textContent ?? '')
  if (!live) await p.waitForTimeout(150)
}
ok('copie annoncée aux lecteurs d’écran', live.length > 0, live)

// --- Autre présentation : coller les éléments.
await openDeck('Cible collage')
await blank()
await p.keyboard.press(`${mod}+v`)
ok('collé : 3 éléments dans l’autre présentation', await settle(els(), 3))
ok('collé : le tableau garde son texte', (await p.locator('.frame .sv-el[data-type="table"]').textContent()).includes('Nom'))
ok('collé : le code est rendu', await settle(p.locator('.frame .sv-el[data-type="code"] pre'), 1))
ok('collé : la formule est rendue', await settle(p.locator('.frame .sv-el[data-type="math"] .katex'), 1))

// Annuler retire tout le collage d'un coup.
await p.keyboard.press(`${mod}+z`)
ok('annuler : un seul geste pour tout le collage', await settle(els(), 0))
await p.keyboard.press(`${mod}+Shift+z`)
ok('rétablir', await settle(els(), 3))

// --- Double-clic : entre en édition (tableau, code, formule).
// Les trois éléments sont créés au centre et se chevauchent : on les écarte avec les raccourcis d'alignement
// (Tab les sélectionne dans l'ordre : tableau, code, formule), pour que chaque double-clic tombe sur le bon.
await blank()
await p.locator('.frame').focus()
for (const keys of [['Alt+Shift+ArrowUp', 'Alt+Shift+ArrowLeft'], ['Alt+Shift+ArrowDown', 'Alt+Shift+ArrowLeft'], ['Alt+Shift+ArrowDown', 'Alt+Shift+ArrowRight']]) {
  await p.keyboard.press('Tab')
  for (const k of keys) await p.keyboard.press(k)
}
await p.keyboard.press('Escape')
await blank()
await p.locator('.frame .sv-el[data-type="table"]').dblclick()
ok('double-clic : tableau en édition', await settle(p.locator('.frame .ee-table'), 1))
await p.keyboard.press('Escape')
await blank()
await p.locator('.frame .sv-el[data-type="code"]').dblclick()
ok('double-clic : code en édition', await settle(p.locator('.frame .ee-src'), 1))
await p.keyboard.press('Escape')
await blank()
await p.locator('.frame .sv-el[data-type="math"]').dblclick()
ok('double-clic : formule en édition', await settle(p.locator('.frame .ee-src'), 1))
await p.keyboard.press('Escape')
ok('Échap : le focus revient au canevas', await until(() => p.evaluate(() => document.activeElement?.classList.contains('frame') ?? false), (v) => v))
await blank()

// --- Navigation au clavier : Tab sélectionne l'élément suivant, annoncé avec son type ; focus visible.
await p.keyboard.press('Escape')
await p.locator('.frame').focus()
await p.keyboard.press('Tab')
const announced = () => p.evaluate(() => document.querySelector('[data-live]')?.textContent ?? '')
ok('Tab : le premier élément est annoncé avec son type et sa position', await until(announced, (t) => /1/.test(t) && /3/.test(t)), await announced())
ok('Tab : focus clavier visible sur l’élément', await settle(p.locator('[data-kb-ring]'), 1))
await p.keyboard.press('Tab')
ok('Tab : le suivant est sélectionné', (await p.locator('.kb button[aria-pressed="true"]').count()) === 1)
await p.keyboard.press('Shift+Tab')
ok('Maj+Tab : revient au précédent', (await p.locator('.kb button[aria-pressed="true"]').first().getAttribute('data-kb')) !== null)

// --- Déplacement d'1 et de 10 unités, duplication.
const code = p.locator('.frame .sv-el[data-type="code"]')
await blank()
await code.click()
const left = async () => parseFloat(await code.evaluate((n) => n.style.left))
const x0 = await left()
await p.keyboard.press('ArrowRight')
ok('flèche : 1 unité', await until(left, (x) => x === x0 + 1))
await p.keyboard.press('Shift+ArrowRight')
ok('Maj + flèche : 10 unités', await until(left, (x) => x === x0 + 11))
await p.keyboard.press('Alt+Shift+ArrowLeft')
ok('Alt+Maj+gauche : aligné à gauche de la diapositive', await until(left, (x) => x === 0))
await p.keyboard.press(`${mod}+d`)
ok('Ctrl+D : duplique', await settle(els(), 4))
await p.keyboard.press(`${mod}+g`)
await p.keyboard.press(`${mod}+Shift+g`)
await p.keyboard.press(`${mod}+]`)
await p.keyboard.press(`${mod}+Shift+[`)
ok('groupe, dégroupe et ordre sans erreur', (await els().count()) === 4)

// --- Copier une diapositive entière dans une troisième présentation.
await p.keyboard.press('Escape')
await p.locator('.rail-item .thumb').first().focus()
await p.keyboard.press(`${mod}+c`)
await openDeck('Cible diapositive')
await blank()
await p.keyboard.press(`${mod}+v`)
ok('diapositive collée : 2 diapositives', await settle(p.locator('.rail-item'), 2))
ok('diapositive collée : ses éléments suivent', await settle(p.locator('.frame .sv-el'), 4))

ok('aucune erreur page', !alice.errors.length, alice.errors.join(' | '))
await alice.browser.close()
