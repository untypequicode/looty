// Présentations : export PNG, SVG, Markdown, HTML et import d'un plan Markdown (ADR 0023, issue #497).
import { readFile } from 'node:fs/promises'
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
const deck = await call(p, `/api/workspaces/${WS}/pages`, 'POST', { title: 'Export', default_view: 'slides' })
await p.goto(`${B}/w/${WS}/doc/${deck.id}`, { waitUntil: 'networkidle' })
await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click().catch(() => {})
await p.waitForSelector('.deck .frame', { timeout: 20000 })
await p.waitForSelector('.deck .rail-item', { timeout: 20000 })
await p.waitForTimeout(1000)

// Import d'un plan : un titre # ou ## par diapositive, tableau, code, formule, notes.
const outline = `# Plan\n\n- un\n- deux\n\n| A | B |\n| - | - |\n| 1 | 2 |\n\n\`\`\`js\nconst a = 1\n\`\`\`\n\n$$\n\\frac{a}{b}\n$$\n\n<!-- notes:\nà dire\n-->\n\n## Suite\n\ntexte\n\n# Fin\n`
await p.locator('[data-import-outline]').setInputFiles({ name: 'plan.md', mimeType: 'text/markdown', buffer: Buffer.from(outline) })
ok('import : trois diapositives (la vide est remplacée)', await settle(p.locator('.rail-item'), 3))
ok('import : tableau, code et formule rendus', await settle(p.locator('.frame .sv-el[data-type="table"], .frame .sv-el[data-type="code"], .frame .sv-el[data-type="math"]'), 3))
ok('import : formule KaTeX', await settle(p.locator('.frame .sv-el[data-type="math"] .katex'), 1))

// Export PNG de la diapositive affichée : un vrai PNG non vide, 1920 x 1080.
const menu = p.locator('[data-export-menu]')
const png = async (label) => {
  const [dl] = await Promise.all([p.waitForEvent('download', { timeout: 30000 }), (async () => { await menu.click(); await p.getByRole('menuitem', { name: label }).click() })()])
  return dl
}
const dl = await png(/^(This slide as PNG|Cette diapositive en PNG)$/)
const path = await dl.path()
const bytes = await readFile(path)
ok('png : nom en .png', dl.suggestedFilename().endsWith('.png'), dl.suggestedFilename())
ok('png : signature PNG et non vide', bytes.length > 2000 && bytes.subarray(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])), String(bytes.length))
ok('png : 1920 x 1080', bytes.readUInt32BE(16) === 1920 && bytes.readUInt32BE(20) === 1080)

// Export Markdown : retrouve titres, tableau, code, formule et notes.
const [mdDl] = await Promise.all([p.waitForEvent('download', { timeout: 30000 }), (async () => { await menu.click(); await p.getByRole('menuitem', { name: /Markdown/ }).click() })()])
const md = await readFile(await mdDl.path(), 'utf8')
ok('markdown : titres', /^# Plan$/m.test(md) && /^# Suite$/m.test(md) && /^# Fin$/m.test(md))
ok('markdown : tableau, code, formule, notes', /\| A \| B \|/.test(md) && /```js\nconst a = 1\n```/.test(md) && /\$\$\n\\frac\{a\}\{b\}\n\$\$/.test(md) && /<!-- notes:\nà dire\n-->/.test(md))

// Export HTML autonome : toutes les diapositives, sans notes.
const [htmlDl] = await Promise.all([p.waitForEvent('download', { timeout: 60000 }), (async () => { await menu.click(); await p.getByRole('menuitem', { name: /HTML/ }).click() })()])
const html = await readFile(await htmlDl.path(), 'utf8')
ok('html : trois diapositives, sans notes', (html.match(/class="slide"/g) || []).length === 3 && !html.includes('à dire'))

ok('aucune erreur page', !alice.errors.length, alice.errors.join(' | '))
await alice.browser.close()
