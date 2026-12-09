// Présentations : formules LaTeX dans le texte (ADR 0023, issue #554). `$…$` et `$$…$$` seul sur une ligne dans une
// zone de texte, bouton Σ, saisie avec l'aide LaTeX des pages, rendu dans le canevas, le rail, la présentation,
// l'export (PNG, HTML, Markdown) ; un `\$` reste un signe dollar ; la formule reste du LaTeX dans le document.
import { readFile } from 'node:fs/promises'
import { B, WS, OUT, ok, launch, login, api as call } from '../lib/index.mjs'
import { until } from '../lib/access.mjs'

const alice = await launch(1500, 950)
await login(alice.page)
const p = alice.page
const deck = await call(p, `/api/workspaces/${WS}/pages`, 'POST', { title: 'Formules dans le texte', default_view: 'slides' })
await p.goto(`${B}/w/${WS}/doc/${deck.id}`, { waitUntil: 'networkidle' })
await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click().catch(() => {})
await p.waitForSelector('.deck .frame', { timeout: 20000 })
await p.waitForSelector('.deck .rail-item', { timeout: 20000 })
await p.waitForTimeout(800)

const addText = async () => {
  await p.locator('.bar .tb').first().click()
  await p.waitForSelector('.te [contenteditable="true"]')
  await p.waitForTimeout(300)
}
const endEdit = async () => { await p.keyboard.press('Escape'); await p.waitForTimeout(500) }

// 1. Formule en ligne tapée : $E=mc^2$ devient une formule, le texte continue après.
await addText()
await p.keyboard.type('Energie $E=mc^2$ et')
ok('saisie : $…$ devient une formule en ligne dans le texte', await until(async () => (await p.locator('.te .math-inline').count()) === 1, 30, 100))
await p.keyboard.type(' le reste')
await p.keyboard.press('Enter')

// 2. $$…$$ seul sur une ligne : formule en bloc.
await p.keyboard.type('$$\\frac{a}{b}$$')
ok('saisie : $$…$$ seul sur une ligne devient une formule en bloc', await until(async () => (await p.locator('.te .math-block').count()) === 1, 30, 100))
await endEdit()
ok('canevas : la formule en ligne est rendue par KaTeX', await until(async () => (await p.locator('.frame .sv-text .katex').count()) >= 2, 40, 150))
const frameText = await p.locator('.frame .sv-text').first().textContent()
ok('canevas : le texte autour reste', /Energie/.test(frameText) && /et/.test(frameText) && /le reste/.test(frameText), frameText)
ok('canevas : la formule en bloc est centrée dans son bloc', (await p.locator('.frame .sv-text .sm-display .katex').count()) === 1)
ok('rail : la miniature montre aussi la formule', await until(async () => (await p.locator('.rail-item .katex').count()) >= 1, 40, 150))

// 3. Rouvrir la formule en ligne au clavier et la modifier avec l'aide LaTeX des pages.
await p.locator('.bar .tb').first().click() // nouvelle zone de texte
await p.waitForSelector('.te [contenteditable="true"]')
await p.waitForTimeout(300)
await p.keyboard.type('Somme ')
await p.locator('[data-insert-formula]').click()
ok('bouton Σ : le champ de formule s’ouvre avec le focus', await until(() => p.evaluate(() => document.activeElement?.closest('.mi-edit') !== null && document.activeElement?.tagName === 'INPUT'), 30, 100))
await p.keyboard.type('\\sum_{i=1}^{n} i')
ok('saisie LaTeX : les accolades se ferment toutes seules', (await p.locator('.mi-edit input').inputValue()) === '\\sum_{i=1}^{n} i')
ok('le champ de formule n’achève pas la modification du texte', (await p.locator('.te [contenteditable="true"]').count()) === 1)
await p.keyboard.press('Enter')
await p.keyboard.type(' fin')
await endEdit()
ok('formule insérée par Σ rendue', await until(async () => (await p.locator('.frame .sv-el[data-type="text"] .katex').count()) >= 3, 40, 150))

// 4. Un dollar échappé ou un prix reste du texte.
await p.locator('.bar .tb').first().click()
await p.waitForSelector('.te [contenteditable="true"]')
await p.waitForTimeout(300)
await p.keyboard.type('Prix \\$5 et $6 en tout $')
await p.waitForTimeout(300)
ok('un dollar échappé ou un prix ne devient pas une formule', (await p.locator('.te .math-inline').count()) === 0)
await endEdit()
const priceText = await p.locator('.frame .sv-el[data-type="text"]').last().textContent()
ok('le texte garde ses signes dollar', priceText.includes('$5') && priceText.includes('$6'), priceText)

// 5. La formule reste du LaTeX dans le document : rechargement, Markdown.
await p.waitForTimeout(3500) // laisse l'état collaboratif partir
await p.reload({ waitUntil: 'networkidle' })
await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click().catch(() => {})
await p.waitForSelector('.deck .frame', { timeout: 20000 })
ok('après rechargement : les formules sont toujours rendues', await until(async () => (await p.locator('.frame .sv-text .katex').count()) >= 2, 60, 150))
await p.screenshot({ path: `${OUT}slides-latex-edit.png` })

const menu = p.locator('[data-export-menu]')
const [mdDl] = await Promise.all([p.waitForEvent('download', { timeout: 30000 }), (async () => { await menu.click(); await p.getByRole('menuitem', { name: /Markdown/ }).click() })()])
const md = await readFile(await mdDl.path(), 'utf8')
ok('markdown : $…$ en ligne', md.includes('$E=mc^2$'), md)
ok('markdown : formule en bloc entre lignes $$', /\$\$\n\\frac\{a\}\{b\}\n\$\$/.test(md))
ok('markdown : un dollar ordinaire est échappé', md.includes('Prix \\\\\\$5 et \\\$6'), md)

const [pngDl] = await Promise.all([p.waitForEvent('download', { timeout: 30000 }), (async () => { await menu.click(); await p.getByRole('menuitem', { name: /^(This slide as PNG|Cette diapositive en PNG)$/ }).click() })()])
const png = await readFile(await pngDl.path())
ok('png : image non vide de 1920 x 1080', png.length > 3000 && png.readUInt32BE(16) === 1920 && png.readUInt32BE(20) === 1080, String(png.length))
const [svgDl] = await Promise.all([p.waitForEvent('download', { timeout: 30000 }), (async () => { await menu.click(); await p.getByRole('menuitem', { name: /^(This slide as SVG|Cette diapositive en SVG)$/ }).click() })()])
const svg = await readFile(await svgDl.path(), 'utf8')
ok('svg : la formule est rendue (KaTeX), pas sa source', svg.includes('KaTeX_') && !svg.includes('sm-pending'))
const [htmlDl] = await Promise.all([p.waitForEvent('download', { timeout: 60000 }), (async () => { await menu.click(); await p.getByRole('menuitem', { name: /HTML/ }).click() })()])
const html = await readFile(await htmlDl.path(), 'utf8')
ok('html : la formule est rendue (KaTeX)', html.includes('KaTeX_') && !html.includes('sm-pending'))

// 6. Présentation : la formule est rendue plein écran.
await p.locator('[data-present-start]').click()
await p.waitForSelector('.ps')
await p.keyboard.press('Home')
ok('présentation : la formule est rendue', await until(async () => (await p.locator('.ps .katex').count()) >= 1, 40, 150))
await p.screenshot({ path: `${OUT}slides-latex-present.png` })
await p.keyboard.press('Escape')

ok('aucune erreur page', !alice.errors.length, alice.errors.join(' | '))
await alice.browser.close()
