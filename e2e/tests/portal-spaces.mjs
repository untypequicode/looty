// Portails (ADR 0028, #615) : relier un document d'un autre espace, ce qu'en voient les membres qui ne peuvent pas le
// lire, et son retrait depuis l'espace d'origine.
import { B, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

const s = await start('Promo')
const { alice, a, ws } = s
const lab = (await a('/api/workspaces', 'POST', { name: `Labo ${Date.now()}` })).workspace
await a(`/api/workspaces/${lab.id}/prefs`, 'PATCH', { modes: { docs: 'write', boards: 'write', calendar: 'write' }, modesChosen: true })
await a(`/api/workspaces/${lab.id}/latex`, 'PUT', { preamble: '\\newcommand{\\reel}{\\mathbb{R}}' })
const make = (space, title, content, parent_id = null, extra = {}) => a(`/api/workspaces/${space}/pages`, 'POST', { title, content, parent_id, ...extra })
const report = await make(lab.id, 'Rapport confidentiel', '<p>Dans <span data-type="math-inline" latex="\\reel"></span>.</p>')
const portal = await make(ws, 'Vitrine', '', null, { default_view: 'portal' })
await make(ws, 'Bienvenue', '<p>Bonjour</p>', portal.id)

await alice.goto(`${B}/w/${ws}/doc/${portal.id}`)
await alice.waitForSelector('[data-testid=portal-structure]')
await alice.getByRole('button', { name: /Relier un document|Link a document/ }).first().click()
await alice.click('[data-testid=portal-link-from]')
await alice.locator('.combo-item', { hasText: lab.name }).click()
await alice.getByRole('checkbox', { name: /Rapport confidentiel/ }).click()
await alice.click('[data-testid=portal-link-submit]')
ok('a document of another workspace joins the portal, with its workspace', await until(async () => (await alice.locator('[data-node]', { hasText: 'Rapport confidentiel' }).innerText()).includes(lab.name)))
await alice.click('[data-testid=portal-publish]')
await alice.waitForSelector('[data-testid=portal-preview]')
ok('the publication preview says where it comes from', (await alice.locator('[data-testid=portal-preview]').innerText()).includes(lab.name))
await alice.click('[data-testid=portal-publish-confirm]')
await alice.waitForSelector('.pd-url code')
const url = await alice.locator('.pd-url code').innerText()

const visitor = await (await s.browser.newContext()).newPage()
await visitor.goto(B + new URL(url).pathname)
await visitor.getByRole('link', { name: 'Rapport confidentiel' }).first().click()
ok('its own LaTeX commands are used', await until(async () => (await visitor.locator('.psite-body .katex .mathbb, .psite-body .katex .amsrm').count()) > 0 && (await visitor.locator('.psite-body .katex-error').count()) === 0))

// Membre de l'espace du portail, sans accès au Labo : une ligne sans titre.
const bob = await s.person(`bob-${Date.now()}@x.io`)
const invite = await a(`/api/workspaces/${ws}/invites`, 'POST', { role: 'member', max_uses: 1 })
await bob.api(`/api/invites/${invite.token}/accept`, 'POST')
await bob.api(`/api/workspaces/${ws}/prefs`, 'PATCH', { modes: { docs: 'write', boards: 'write', calendar: 'write' }, modesChosen: true })
await bob.page.goto(`${B}/w/${ws}/doc/${portal.id}`)
await bob.page.waitForSelector('[data-testid=portal-structure]')
ok('a member who cannot read it sees a line without its title', await until(() => bob.page.getByText(/auquel vous n’avez pas accès|you cannot access/).first().isVisible()))
ok('nothing on the page names it', !(await bob.page.content()).includes('confidentiel'))

// Dans l'espace d'origine : la liste de l'administration, puis le retrait depuis le document.
await alice.goto(`${B}/w/${lab.id}/settings/space-overview`)
await alice.locator('.so-tabs').getByRole('button', { name: /Liens publics|Public links/ }).or(alice.locator('.so-tabs').getByRole('radio', { name: /Liens publics|Public links/ })).or(alice.locator('.so-tabs').getByRole('tab', { name: /Liens publics|Public links/ })).first().click()
await alice.waitForSelector('[data-testid=shown-elsewhere]')
ok('administrators of its workspace see it online elsewhere', /Vitrine/.test(await alice.locator('[data-testid=shown-elsewhere]').innerText()))
await alice.goto(`${B}/w/${lab.id}/doc/${report.id}`)
await alice.click('[data-testid=portal-showing]')
await alice.locator('.sh').getByRole('button', { name: /Retirer|Withdraw/ }).click()
await alice.locator('.dialog').getByRole('button', { name: /Retirer|Withdraw/ }).click()
const code = url.split('-').pop()
ok('withdrawn at once from its own workspace', await until(async () => !JSON.stringify(await (await fetch(`${B}/api/portals/${code}`)).json()).includes('confidentiel')))
await s.done()
