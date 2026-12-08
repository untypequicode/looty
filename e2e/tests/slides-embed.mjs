// Présentations : intégrations (ADR 0023, issue #496). Une vidéo envoyée à Looty, une vidéo par adresse directe
// (chargée seulement après un clic) et une page de l'espace : insertion par le bouton « Intégrer », rendu inerte dans
// le rail, lecteur et clic en présentation, ouverture de la page, « Pas d'accès » pour une personne sans droit.
import { B, OUT, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

const t = await start('slides embed', 1500, 950)
const { alice: p, ws } = t
const carol = await t.person('carol-embed@x.io')

const target = await t.mk('Budget 2027', null, { content: '<p>Le plan de dépenses pour l’année prochaine.</p>' })
const deck = await t.mk('Intégrations', null, { default_view: 'slides', content: undefined })

// Requêtes vers un tiers : aucune avant le clic « Charger la vidéo ».
const thirdParty = []
p.on('request', (r) => { if (/example\.org/.test(r.url())) thirdParty.push(r.url()) })

await t.open(p, deck.id)
await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click().catch(() => {})
await p.waitForSelector('.deck .rail-item', { timeout: 20000 })
await p.waitForSelector('.deck .frame', { timeout: 20000 })
await p.waitForTimeout(800)
const embedBtn = p.locator('.bar [data-add-embed]')
ok('bouton Intégrer dans la barre', (await embedBtn.count()) === 1)
const newSlide = async (n) => {
  await p.locator('.rail-head .primary').click()
  await until(async () => (await p.locator('.rail-item').count()) === n, 40, 150)
}
const dialog = p.locator('[role=dialog]').filter({ has: p.locator('[data-embed-url]') })

// 1. Vidéo envoyée.
await embedBtn.click()
await dialog.waitFor({ timeout: 10000 })
ok('dialogue : deux onglets Vidéo et Page', (await dialog.getByRole('tab').count()) === 2)
ok('dialogue : le champ adresse a le focus', await until(() => p.evaluate(() => document.activeElement?.hasAttribute('data-embed-url')), 20, 100))
await dialog.locator('[data-embed-file]').setInputFiles({ name: 'demo.mp4', mimeType: 'video/mp4', buffer: Buffer.from('not a real video, only bytes') })
await p.waitForSelector('.frame .sv-el[data-type="embed"]', { timeout: 15000 })
ok('vidéo envoyée : cadre inerte dans le canevas (pas de lecteur)', (await p.locator('.frame .sv-el[data-type="embed"] video, .frame .sv-el[data-type="embed"] iframe').count()) === 0)
const videoUpload = await p.evaluate(() => document.querySelector('.frame .sv-el[data-type="embed"]')?.textContent || '')
ok('vidéo envoyée : titre repris du nom du fichier', /demo/.test(videoUpload), videoUpload)

// 2. Vidéo par adresse : refus d'une plateforme inconnue, puis acceptation d'un lien direct.
await newSlide(2)
await embedBtn.click()
await dialog.waitFor({ timeout: 10000 })
await dialog.locator('input[data-embed-url]').fill('https://www.dailymotion.com/video/x8abc')
await dialog.locator('[data-embed-add]').click()
ok('adresse d’une autre plateforme refusée', (await dialog.locator('[data-embed-error]').count()) === 1)
await dialog.locator('input[data-embed-url]').fill('https://example.org/talk.mp4')
await dialog.locator('input[data-embed-title]').fill('Exposé d’ouverture')
await dialog.locator('input[data-embed-url]').press('Enter')
await p.waitForSelector('.frame .sv-el[data-type="embed"]', { timeout: 15000 })
ok('lien direct : élément inséré avec son titre', (await p.locator('.frame .sv-el[data-type="embed"]').first().textContent())?.includes('Exposé d’ouverture'))

// 3. Page de l'espace (onglet Page, recherche, clavier).
await newSlide(3)
await embedBtn.click()
await dialog.waitFor({ timeout: 10000 })
await dialog.getByRole('tab', { name: /^(Page)$/ }).click()
await dialog.locator('[data-embed-search]').fill('Budget')
await dialog.locator(`button[data-page-id="${target.id}"]`).click()
await p.waitForSelector('.frame [data-embed-page]', { timeout: 15000 })
ok('page : aperçu vivant (titre et extrait)', await until(async () => { const x = (await p.locator('.frame [data-embed-page]').textContent()) || ''; return x.includes('Budget 2027') && x.includes('plan de dépenses') }, 40, 150))
ok('page : l’aperçu du rail est inerte et ne contient pas l’extrait', (await p.locator('.rail-item').nth(2).textContent())?.includes('plan de dépenses') === false)
ok('aucune requête vers un tiers pendant l’édition', thirdParty.length === 0, thirdParty.join(','))
await p.waitForTimeout(3500) // laisse l'état collaboratif partir avant de présenter
await p.screenshot({ path: `${OUT}slides-embed-edit.png` })

// 4. Présentation : lecteur du fichier, clic pour l'adresse extérieure, page qui s'ouvre.
await p.locator('[data-present-start]').click()
await p.waitForSelector('.ps')
await p.keyboard.press('Home')
await until(async () => (await p.locator('.ps video').count()) === 1, 40, 150)
ok('présentation : le fichier envoyé a son lecteur', (await p.locator('.ps video[controls]').count()) === 1)
await p.keyboard.press('ArrowRight')
await p.waitForSelector('.ps [data-embed-load]', { timeout: 10000 })
ok('adresse extérieure : rien n’est chargé avant le clic', (await p.locator('.ps video, .ps iframe').count()) === 0 && thirdParty.length === 0)
await p.locator('.ps [data-embed-load]').focus()
await p.keyboard.press('Enter')
ok('adresse extérieure : après le clic, le lecteur apparaît', await until(async () => (await p.locator('.ps video[controls]').count()) === 1, 30, 100))
ok('adresse extérieure : la diapositive n’a pas avancé', (await p.locator('.ps-sr').textContent().catch(() => ''))?.includes('2') ?? true)
await p.keyboard.press('PageDown')
await p.waitForSelector('.ps [data-embed-page]', { timeout: 10000 })
ok('présentation : la page est un lien', (await p.locator('.ps a[data-embed-page]').count()) === 1)
const [popup] = await Promise.all([p.context().waitForEvent('page', { timeout: 15000 }), p.locator('.ps a[data-embed-page]').click()])
await popup.waitForLoadState('domcontentloaded')
ok('clic sur la page : elle s’ouvre', popup.url().includes(`/doc/${target.id}`), popup.url())
await popup.close()
await p.screenshot({ path: `${OUT}slides-embed-present.png` })
await p.keyboard.press('Escape')

// 5. Exports : un lien Markdown, aucun lecteur dans le HTML.
const menu = p.locator('[data-export-menu]')
const [mdDl] = await Promise.all([p.waitForEvent('download', { timeout: 30000 }), (async () => { await menu.click(); await p.getByRole('menuitem', { name: /Markdown/ }).click() })()])
const md = await (await import('node:fs/promises')).readFile(await mdDl.path(), 'utf8')
ok('markdown : liens de la vidéo et de la page', md.includes('(https://example.org/talk.mp4)') && md.includes(`/doc/${target.id})`), md)
const [htmlDl] = await Promise.all([p.waitForEvent('download', { timeout: 60000 }), (async () => { await menu.click(); await p.getByRole('menuitem', { name: /HTML/ }).click() })()])
const html = await (await import('node:fs/promises')).readFile(await htmlDl.path(), 'utf8')
ok('html : aucun lecteur ni cadre extérieur', !/<video|<iframe/.test(html))

// 6. Personne sans accès à la page intégrée : la présentation lui est partagée, pas la page.
await t.share(deck.id, { user_id: carol.id, role: 'read', inherit: true })
ok('carol n’a pas accès à la page intégrée', (await carol.read(target.id)).status === 404)
await carol.page.goto(`${B}/shared/${deck.id}`, { waitUntil: 'networkidle' })
await carol.page.waitForSelector('.deck .rail-item', { timeout: 20000 })
await carol.page.locator('.rail-item').nth(2).click()
await carol.page.waitForSelector('.frame .sv-el[data-type="embed"]', { timeout: 15000 })
ok('éditeur : « Pas d’accès » sans contenu', await until(async () => { const x = (await carol.page.locator('.frame .sv-el[data-type="embed"]').textContent()) || ''; return /No access|Pas d.accès/.test(x) && !x.includes('plan de dépenses') && !x.includes('Budget 2027') }, 40, 150))
await carol.page.locator('[data-present-start]').click()
await carol.page.waitForSelector('.ps')
await carol.page.keyboard.press('End')
await carol.page.waitForSelector('.ps [data-embed-denied]', { timeout: 15000 })
const shown = (await carol.page.locator('.ps').textContent()) || ''
ok('présentation : « Pas d’accès », ni titre ni extrait', /No access|Pas d.accès/.test(shown) && !shown.includes('plan de dépenses') && !shown.includes('Budget 2027'), shown)
ok('présentation : la page n’est pas un lien', (await carol.page.locator('.ps a[data-embed-page]').count()) === 0)
await carol.page.screenshot({ path: `${OUT}slides-embed-noaccess.png` })

// Une fois la page partagée, l'aperçu vivant apparaît.
await t.share(target.id, { user_id: carol.id, role: 'read', inherit: true })
await carol.page.keyboard.press('Escape')
await carol.page.reload({ waitUntil: 'networkidle' })
await carol.page.waitForSelector('.deck .rail-item', { timeout: 20000 })
await carol.page.locator('.rail-item').nth(2).click()
ok('avec accès : l’aperçu vivant remplace « Pas d’accès »', await until(async () => ((await carol.page.locator('.frame [data-embed-page]').textContent().catch(() => '')) || '').includes('Budget 2027'), 60, 200))

await t.done()
