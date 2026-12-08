// Présentations : vérificateur d'accessibilité et de lisibilité (ADR 0023, issue #306) : une diapositive
// avec des problèmes, le panneau « Vérifier », un clic sélectionne l'élément, le texte alternatif se
// corrige sur place, la vérification se désactive par personne.
import { B, WS, ok, launch, login, api as call } from '../lib/index.mjs'

const settle = async (loc, n, tries = 60) => {
  for (let i = 0; i < tries; i++) {
    if ((await loc.count()) === n) return true
    await new Promise((r) => setTimeout(r, 150))
  }
  return false
}
// PNG 1 x 1 : suffit pour une image envoyée comme pièce jointe.
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==', 'base64')

const alice = await launch(1500, 950)
await login(alice.page)
const p = alice.page
const api = (path, method, body) => call(p, path, method, body)
await api('/api/user/prefs', 'PATCH', { slidesCheck: null })
const deck = await api(`/api/workspaces/${WS}/pages`, 'POST', { title: 'Accessibilité', default_view: 'slides' })
await p.goto(`${B}/w/${WS}/doc/${deck.id}`, { waitUntil: 'networkidle' })
await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click().catch(() => {})
await p.waitForSelector('.deck .frame', { timeout: 20000 })
await p.waitForSelector('.deck .rail-item', { timeout: 20000 })
await p.waitForTimeout(1000)

// Une image (son texte alternatif est le nom du fichier) et une zone de texte vide, sans titre.
await p.locator('.deck input[type="file"][accept="image/*"]').setInputFiles({ name: 'photo.png', mimeType: 'image/png', buffer: PNG })
ok('image ajoutée', await settle(p.locator('.frame .sv-el[data-type="image"]'), 1))
await p.getByRole('button', { name: /^(Text|Texte)$/ }).first().click()
await p.keyboard.press('Escape')

const panel = p.locator('[data-a11y-panel]')
ok('panneau Vérifier affiché', await settle(panel, 1))
const rule = (r) => p.locator(`[data-a11y-warning][data-rule="${r}"]`)
ok('avertissement : diapositive sans titre', await settle(rule('noTitle'), 1))
ok('avertissement : image sans texte alternatif (nom de fichier)', await settle(rule('imageAlt'), 1))
const count = async () => Number((await p.locator('[data-a11y-count]').textContent()).trim())
ok('pastille : au moins deux avertissements', (await count()) >= 2, String(await count()))

// Un clic sélectionne l'élément : le panneau de propriétés montre son texte alternatif.
await p.locator('.frame').click({ position: { x: 5, y: 5 } })
await rule('imageAlt').locator('button.go').click()
ok('clic : image sélectionnée', await settle(p.locator('.ins .alt input'), 1))
ok('clic : texte alternatif actuel affiché', (await p.locator('.ins .alt input').inputValue()) === 'photo.png')

// Correction sur place : l'avertissement disparaît et le texte alternatif est enregistré.
await p.locator('[data-a11y-alt]').fill('Un vélo rouge contre un mur')
await p.locator('[data-a11y-alt]').press('Enter')
ok('texte alternatif corrigé : avertissement disparu', await settle(rule('imageAlt'), 0))
ok('texte alternatif écrit dans l’élément', (await p.locator('.ins .alt input').inputValue()) === 'Un vélo rouge contre un mur')

// Désactivation par personne : plus d'avertissement, et le choix survit au rechargement.
await p.locator('[data-a11y-toggle]').uncheck()
ok('désactivé : plus de pastille ni d’avertissement', (await settle(p.locator('[data-a11y-count]'), 0)) && (await settle(p.locator('[data-a11y-warning]'), 0)))
await p.waitForTimeout(500)
await p.reload({ waitUntil: 'networkidle' })
await p.waitForSelector('[data-a11y-toggle]', { timeout: 20000 })
ok('désactivé : le choix est gardé après rechargement', !(await p.locator('[data-a11y-toggle]').isChecked()))
await p.locator('[data-a11y-toggle]').check()
ok('réactivé : les avertissements reviennent', await settle(rule('noTitle'), 1))

await api('/api/user/prefs', 'PATCH', { slidesCheck: null })
ok('aucune erreur page', !alice.errors.length, alice.errors.join(' | '))
await alice.browser.close()
