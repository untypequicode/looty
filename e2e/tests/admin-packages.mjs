// Administration : paquets LaTeX et Typst de l'instance, dernière utilisation, taille, retrait des inutilisés.
// Listes simulées : un vrai paquet demanderait internet et 90 jours.
import { B, WS, OUT, ok, launch, login } from '../lib/index.mjs'

const { browser, page: p, errors } = await launch(1200, 950)
await login(p)
const day = (n) => new Date(Date.now() - n * 86_400_000).toISOString()
const pkg = (name, used, more = {}) => ({ name, installed_at: day(200), installed_by_name: 'Alice', project_name: 'Mémoire', last_used_at: day(used), unused: used > 90, size: 2_400_000, ...more })
const lists = { latex: [pkg('moderncv', 2), pkg('ieeetran', 120, { size: 840_000 })], typst: [pkg('cetz', 1, { version: '0.3.4' })] }
const deleted = []
for (const kind of ['latex', 'typst']) {
  await p.route(`**/api/admin/${kind}-packages`, (r) => r.fulfill({ json: { available: true, packages: lists[kind], unused_days: 90 } }))
  await p.route(`**/api/admin/unused-packages/${kind}`, (r) => {
    deleted.push(`${r.request().method()} ${kind}`)
    const before = lists[kind].length
    lists[kind] = lists[kind].filter((x) => !x.unused)
    return r.fulfill({ json: { removed: before - lists[kind].length } })
  })
}
await p.goto(`${B}/w/${WS}/settings/admin-instance`, { waitUntil: 'networkidle' })
const list = p.locator('[data-testid="latex-packages"]')
await list.scrollIntoViewIfNeeded()
ok('deux paquets, avec leur taille', (await list.locator('li').count()) === 2 && /2[.,]4/.test(await list.textContent()), await list.textContent())
ok('rien à retirer côté Typst', await p.locator('[data-testid="typst-packages-clean"]').isDisabled())
await p.screenshot({ path: OUT + 'admin-packages.png' })

await p.locator('[data-testid="latex-packages-clean"]').click()
const dialog = p.locator('[role="alertdialog"], [role="dialog"]').last()
await dialog.waitFor()
const text = await dialog.textContent()
ok('la confirmation nomme les paquets retirés', text.includes('ieeetran') && !text.includes('moderncv'), text)
await p.screenshot({ path: OUT + 'admin-packages-confirm.png' })
await dialog.locator('button').last().click()
await p.waitForFunction(() => document.querySelectorAll('[data-testid="latex-packages"] li').length === 1, null, { timeout: 5000 })
ok('seuls les inutilisés sont retirés', deleted.join() === 'DELETE latex' && (await list.textContent()).includes('moderncv'), deleted.join())
ok('le bouton n’a plus rien à faire', await p.locator('[data-testid="latex-packages-clean"]').isDisabled())

ok('aucune erreur JavaScript', errors.length === 0, errors.join(' | '))
await browser.close()
