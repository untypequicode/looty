// Projet Typst : modèle, compilation, aperçu qui suit la frappe et le curseur, double clic vers la source, erreurs,
// paquet manquant, lien public vers le PDF.
import { B, WS, OUT, ok, launch, login, api as call } from '../lib/index.mjs'

const { browser, page: p, errors } = await launch(1440, 950)
await login(p)
const api = (path, method, body) => call(p, path, method, body)

const pg = await api(`/api/workspaces/${WS}/pages`, 'POST', { title: 'Compte rendu', project: { kind: 'typst', template: 'article' } })
ok('page créée avec un projet Typst', pg.project_kind === 'typst', JSON.stringify(pg.project_kind))
const proj = await api(`/api/projects/${pg.project_id}`)
ok('modèle : main.typ', proj.files.some((f) => f.path === 'main.typ'))

await p.goto(`${B}/w/${WS}/projects/${pg.project_id}`, { waitUntil: 'networkidle' })
await p.waitForSelector('.pdf-page canvas', { timeout: 60_000 })
ok('compilé à l’ouverture', await p.locator('.pv-result.ok').isVisible())
ok('ni moteur LaTeX ni PC', (await p.locator('.pv-sel, [data-testid="latex-pc"]').count()) === 0)
await p.screenshot({ path: OUT + 'typst-project.png' })

async function write(text) {
  const done = p.waitForResponse((r) => r.url().endsWith('/compile') && r.request().postData()?.includes(JSON.stringify(text.slice(-20)).slice(1, -1)), { timeout: 30_000 })
  await p.locator('.cm-content').click()
  await p.keyboard.press('ControlOrMeta+a')
  await p.keyboard.insertText(text)
  return (await done).json()
}
const long = `= Début\n\n${Array.from({ length: 120 }, (_, i) => `Paragraphe ${i + 1}.`).join('\n\n')}\n\n= Fin du texte\n`
const r = await write(long)
ok('recompilé pendant la frappe', r.ok && r.positions.length > 100, `${r.duration_ms} ms`)
await p.waitForTimeout(1500)
const scroll = () => p.locator('.pdf-scroll').evaluate((el) => el.scrollTop)
ok('le PDF suit le curseur (fin du texte)', (await scroll()) > 1000, String(await scroll()))
const before = await scroll()
const again = await write(long.replace('Fin du texte', 'Fin du rapport'))
await p.waitForTimeout(1200)
ok('une recompilation ne revient pas en haut', again.ok && Math.abs((await scroll()) - before) < 60, String(await scroll()))
await p.keyboard.press('ControlOrMeta+Home')
await p.waitForTimeout(1200)
ok('le PDF suit le curseur (début)', (await scroll()) < 100, String(await scroll()))

const target = again.positions.filter((x) => x.page === 1)[20]
const box = await p.locator('.pdf-page[data-page="1"]').boundingBox()
const height = 841.89
await p.locator('.pdf-scroll').evaluate((el) => { el.scrollTop = 0 })
await p.mouse.dblclick(box.x + box.width / 2, (await p.locator('.pdf-page[data-page="1"]').boundingBox()).y + ((target.y + 4) / height) * box.height)
await p.waitForTimeout(400)
const line = await p.locator('.cm-activeLineGutter').first().textContent()
ok('double clic dans le PDF : ligne de la source', Number(line) === target.line, `${line} / ${target.line}`)

await write(long + '\n#inconnu')
await p.waitForSelector('.pv-issue.error', { timeout: 5000 })
await p.waitForTimeout(1200)
const end = await scroll()
await p.keyboard.press('ControlOrMeta+Home')
await p.waitForTimeout(1200)
ok('erreur : le dernier PDF suit encore le curseur', end > 1000 && (await scroll()) < 100, `${end} → ${await scroll()}`)

const bad = await write('= Titre\n\n#inconnu')
await p.waitForSelector('.pv-issue.error', { timeout: 5000 })
ok('erreur : fichier et ligne', !bad.ok && (await p.locator('.pv-issue.error').first().textContent()).includes('main.typ:3'))
ok('erreur : le dernier PDF reste', await p.locator('.pdf-page canvas').first().isVisible())
await p.screenshot({ path: OUT + 'typst-errors.png' })

const miss = await write('#import "@preview/paquet-absent:9.9.9": x\nTexte')
await p.waitForSelector('[data-testid="latex-missing"]', { timeout: 5000 })
ok('paquet manquant : proposé', miss.missing[0]?.package === '@preview/paquet-absent:9.9.9' && await p.locator('[data-testid="latex-install"]').isVisible())
await p.screenshot({ path: OUT + 'typst-missing.png' })

await write('= Version publique\n\nTexte.')
const { share_token: token } = await api(`/api/workspaces/${WS}/pages/${pg.id}/share`, 'POST')
const pub = await launch(1100, 900)
await pub.page.goto(`${B}/public/${token}`, { waitUntil: 'networkidle' })
await pub.page.waitForSelector('.pdf-page canvas', { timeout: 20_000 })
ok('lien public : le PDF', true)
const src = await pub.page.request.get(`${B}/api/public/pages/${token}/files/main.typ`)
ok('lien public : jamais les sources', src.status() >= 400, String(src.status()))
await pub.browser.close()

ok('aucune erreur JavaScript', errors.length === 0, errors.join(' | '))
await browser.close()
