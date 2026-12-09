// Présentations : polices web auto-hébergées (ADR 0023, issue #528). Changer la police d'un texte depuis le panneau de
// propriétés, retour à la police du thème, aucune requête vers un site extérieur (ni CDN de polices), export HTML qui
// incorpore la police en data URL.
import { B, OUT, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

const t = await start('slides fonts', 1500, 950)
const { alice: p } = t
const deck = await t.mk('Polices', null, { default_view: 'slides', content: undefined })

// Toute requête qui ne va pas vers Looty est un échec (CDN de polices compris).
const origin = new URL(B).origin
const external = []
const fontFiles = []
p.on('request', (r) => {
  const u = r.url()
  if (/^(data|blob|about):/.test(u)) return
  if (!u.startsWith(origin)) external.push(u)
  if (/\.woff2?(\?|$)/.test(u)) fontFiles.push(u)
})

await t.open(p, deck.id)
await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click().catch(() => {})
await p.waitForSelector('.deck .frame', { timeout: 20000 })
await p.waitForTimeout(800)

// 1. Un texte, sa police par défaut : celle du thème, aucun fichier de police des diapositives chargé pour rien.
await p.locator('.bar button').filter({ has: p.locator('svg.lucide-type') }).first().click()
// Un texte vide n'a besoin d'aucune police : on écrit quelque chose pour que l'export en incorpore une.
if (await p.locator('.te [contenteditable="true"]').first().waitFor({ timeout: 5000 }).then(() => true, () => false)) {
  await p.keyboard.type('Bonjour la classe')
  await p.keyboard.press('Escape')
  await p.waitForTimeout(500)
}
const text = p.locator('.frame .sv-el[data-type="text"]').first()
await text.waitFor({ timeout: 10000 })
await text.click()
const picker = p.locator('[data-font-picker] select')
await picker.waitFor({ timeout: 10000 })
ok('liste de polices : Police du thème par défaut', (await picker.inputValue()) === '')
ok('liste de polices : au plus 10 familles en 4 groupes', (await picker.locator('option:not([value=""])').count()) <= 10 && (await picker.locator('optgroup').count()) === 4)
const family = () => text.locator('.sv-text, .te').first().evaluate((el) => getComputedStyle(el).fontFamily)
const before = await family()
ok('police du thème : aucune pile de diapositive', !/Newsreader/.test(before), before)

// 2. Choisir une police : le texte la prend, son fichier woff2 vient de Looty.
await picker.selectOption('newsreader')
ok('police choisie : le texte change de pile', await until(async () => /Newsreader Variable/.test(await family()), 40, 100), await family())
ok('police choisie : fichier woff2 servi par Looty', await until(() => fontFiles.some((u) => /newsreader/i.test(u) && u.startsWith(origin)), 60, 150), fontFiles.join(','))
ok('police chargée dans le document', await until(() => p.evaluate(() => [...document.fonts].some((f) => /Newsreader/.test(f.family) && f.status === 'loaded')), 60, 150))
await p.screenshot({ path: `${OUT}slides-fonts-picker.png` })


// 3. Retour à la police du thème.
await picker.selectOption('')
ok('police du thème rétablie', await until(async () => !/Newsreader/.test(await family()), 40, 100), await family())

// 4. Export HTML : la police est incorporée en data URL.
await picker.selectOption('plex-mono')
await until(async () => /IBM Plex Mono/.test(await family()), 40, 100)
await p.waitForTimeout(3500)
const menu = p.locator('[data-export-menu]')
const [dl] = await Promise.all([p.waitForEvent('download', { timeout: 60000 }), (async () => { await menu.click(); await p.getByRole('menuitem', { name: /HTML/ }).click() })()])
const html = await (await import('node:fs/promises')).readFile(await dl.path(), 'utf8')
ok('export HTML : @font-face de la police choisie avec fichier incorporé', /@font-face\{font-family:'?"?IBM Plex Mono/.test(html) && /src:url\(data:font\/woff2;base64,/.test(html))
ok('export HTML : aucune adresse de police extérieure', !/https?:\/\/[^"')\s]*(fonts\.g|fonts\.bunny|cdn)/i.test(html))

ok('aucune requête vers un site extérieur', external.length === 0, external.join(','))

await t.done()
