// Présentations : retouche d'images (ADR 0023, issue #502). Recadrage au clavier (poignées), masque, filtres,
// remplacement par un autre fichier, retour à l'original, annulation, persistance et export HTML.
import { OUT, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

const t = await start('slides image edit', 1500, 950)
const { alice: p } = t
const deck = await t.mk('Retouche', null, { default_view: 'slides', content: undefined })

await t.open(p, deck.id)
await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click().catch(() => {})
await p.waitForSelector('.deck .rail-item', { timeout: 20000 })
await p.waitForSelector('.deck .frame', { timeout: 20000 })
await p.waitForTimeout(800)

/** Une image PNG unie de la taille voulue (fabriquée dans la page, aucun fichier à ranger). */
const png = async (w, h, color) => Buffer.from((await p.evaluate(({ w, h, color }) => {
  const c = document.createElement('canvas')
  c.width = w; c.height = h
  const g = c.getContext('2d')
  g.fillStyle = color; g.fillRect(0, 0, w, h)
  g.fillStyle = '#ffffff'; g.fillRect(0, 0, w / 2, h / 2)
  return c.toDataURL('image/png').split(',')[1]
}, { w, h, color })), 'base64')

const imgEl = p.locator('.frame .sv-el[data-type="image"]').first()
const box = () => imgEl.evaluate((n) => ({ w: parseFloat(n.style.width), h: parseFloat(n.style.height), x: parseFloat(n.style.left), y: parseFloat(n.style.top) }))
const imgStyle = () => imgEl.locator('img').evaluate((n) => n.getAttribute('style') || '')
const boxStyle = () => imgEl.locator('.sv-imgbox').evaluate((n) => n.getAttribute('style') || '')

// 1. Insertion, puis le groupe Image du panneau.
await p.locator('input[type=file][accept="image/*"]').first().setInputFiles({ name: 'a.png', mimeType: 'image/png', buffer: await png(400, 200, '#2255aa') })
await p.waitForSelector('.frame .sv-el[data-type="image"] img', { timeout: 15000 })
await imgEl.click()
const props = p.locator('[data-image-props]')
await props.waitFor({ timeout: 10000 })
ok('panneau : groupe Image avec Recadrer, Remplacer, masques et six filtres', (await props.locator('[data-image-crop-start]').count()) === 1 && (await props.locator('[data-image-replace]').count()) === 1 && (await props.locator('[data-image-mask]').count()) === 3 && (await props.locator('[data-image-filter]').count()) === 6)
ok('image sans retouche : pas de filtre, pas de recadrage', !/filter|left:/.test(await imgStyle()))
const before = await box()

// 2. Recadrage : poignée de droite, flèche gauche x10 = 10 % de la largeur source en moins.
await props.locator('[data-image-crop-start]').click()
const crop = p.locator('[data-image-crop]')
await crop.waitFor({ timeout: 10000 })
ok('recadrage : 8 poignées, focus sur le groupe', (await crop.locator('[data-crop-handle]').count()) === 8 && await until(() => p.evaluate(() => document.activeElement?.hasAttribute('data-image-crop')), 20, 100))
await crop.locator('[data-crop-handle="e"]').focus()
for (let i = 0; i < 10; i++) await p.keyboard.press('ArrowLeft')
ok('recadrage au clavier : la boîte rétrécit de 10 %', await until(async () => Math.abs((await box()).w - before.w * 0.9) <= 1, 30, 100), JSON.stringify(await box()))
ok('recadrage : annoncé aux lecteurs d’écran', /10/.test((await crop.locator('[data-crop-status]').textContent()) || ''))
await crop.locator('[data-crop-handle="s"]').focus()
await p.keyboard.press('Shift+ArrowUp')
ok('Maj + flèche : 5 % de la hauteur', await until(async () => Math.abs((await box()).h - before.h * 0.95) <= 1, 30, 100), JSON.stringify(await box()))
ok('l’image affichée est décalée et agrandie (les pixels ne bougent pas)', /width: 111/.test(await imgStyle()))
await p.keyboard.press('Escape')
ok('Échap termine le recadrage', await until(async () => (await crop.count()) === 0, 20, 100))
await p.screenshot({ path: `${OUT}slides-image-crop.png` })

// 3. Masque et filtres.
await props.locator('[data-image-mask="circle"]').click()
ok('masque cercle : clip-path', await until(async () => /clip-path:\s*ellipse/.test(await boxStyle()), 20, 100), await boxStyle())
ok('masque : bouton pressé', (await props.locator('[data-image-mask="circle"]').getAttribute('aria-pressed')) === 'true')
await props.locator('[data-image-filter="fSepia"]').fill('60')
await props.locator('[data-image-filter="fBlur"]').fill('2')
ok('filtres : sépia et flou en CSS', await until(async () => { const s = await imgStyle(); return /sepia\(60%\)/.test(s) && /blur\(2px\)/.test(s) }, 20, 100), await imgStyle())
await p.waitForTimeout(3500) // laisse l'état collaboratif partir
await p.screenshot({ path: `${OUT}slides-image-edit.png` })

// 4. Remplacement : masque et filtres restent, le recadrage repart.
await props.locator('[data-image-replace]').click()
const dialog = p.locator('[role=dialog]').filter({ has: p.locator('[data-replace-file]') })
await dialog.waitFor({ timeout: 10000 })
ok('remplacement : l’image de la présentation est proposée', (await dialog.locator('[data-replace-src]').count()) === 1)
const oldSrc = await imgEl.locator('img').getAttribute('src')
await dialog.locator('[data-replace-file]').setInputFiles({ name: 'b.png', mimeType: 'image/png', buffer: await png(300, 300, '#aa3322') })
ok('remplacement : nouvelle source', await until(async () => (await imgEl.locator('img').getAttribute('src')) !== oldSrc, 40, 150))
ok('remplacement : masque et filtres conservés', /ellipse/.test(await boxStyle()) && /sepia\(60%\)/.test(await imgStyle()))
ok('remplacement : recadrage remis à zéro, format de la nouvelle image', !/left:/.test(await imgStyle()) && Math.abs((await box()).w - (await box()).h) <= 2, JSON.stringify(await box()))

// 5. Export HTML : le fichier contient le masque et les filtres.
const menu = p.locator('[data-export-menu]')
const [htmlDl] = await Promise.all([p.waitForEvent('download', { timeout: 60000 }), (async () => { await menu.click(); await p.getByRole('menuitem', { name: /HTML/ }).click() })()])
const html = await (await import('node:fs/promises')).readFile(await htmlDl.path(), 'utf8')
ok('export HTML : masque et filtres présents', /clip-path:\s*(ellipse|circle)/.test(html) && /sepia\((60%|0\.6)\)/.test(html) && /blur\(2px\)/.test(html))

// 6. Retour à l'original, puis annulation.
await imgEl.click()
await props.locator('[data-image-reset]').click()
ok('rétablir : plus de masque ni de filtre', await until(async () => !/ellipse/.test(await boxStyle()) && !/filter/.test(await imgStyle()), 20, 100))
ok('rétablir : le bouton disparaît', (await props.locator('[data-image-reset]').count()) === 0)
await p.locator('.frame').focus()
await p.keyboard.press('Control+z')
ok('annuler : la retouche revient', await until(async () => /ellipse/.test(await boxStyle()), 30, 100))

// 7. La retouche est enregistrée avec la présentation.
await p.waitForTimeout(3500)
await p.reload({ waitUntil: 'networkidle' })
await p.waitForSelector('.deck .frame', { timeout: 20000 })
ok('après rechargement : masque et filtres sont là', await until(async () => /ellipse/.test(await boxStyle()) && /sepia\(60%\)/.test(await imgStyle()), 40, 200))

await t.done()
