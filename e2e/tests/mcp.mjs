// Client MCP (ADR 0027) : relier un outil dans les réglages, demande d'accord ouverte sur un téléphone, écriture
// signée, page rendue dans l'éditeur (formule, diagramme, graphe, tableau, encadré), texte proposé pour une page publique.
import { B, OUT, WS, api, failed, launch, login, ok } from '../lib/index.mjs'

const { browser, page, errors } = await launch(1280, 900)
await login(page)
const me = await api(page, '/api/auth/me')
const name = me.user.name

// --- Relier un outil ---------------------------------------------------------
await page.goto(`${B}/w/${WS}/settings/mcp`)
await page.click('[data-testid="mcp-new"]')
await page.fill('#mcp-name', 'Claude')
ok('no workspace is ticked in advance', await page.locator('[role=dialog] fieldset input:checked').count() === 0)
ok('a workspace is required', await page.locator('[data-testid="mcp-create"]').isDisabled())
await page.locator(`[role=dialog] fieldset input[value="${WS}"]`).check()
await page.screenshot({ path: `${OUT}/mcp-form.png` })
await page.click('[data-testid="mcp-create"]')
await page.waitForSelector('[role=dialog] [data-testid="mcp-config"]')
const token = /looty_\w+/.exec(await page.locator('[role=dialog] [data-testid="mcp-config"]').innerText())?.[0]
ok('the key is shown once, inside the configuration', !!token)
await page.screenshot({ path: `${OUT}/mcp-key.png` })
await page.locator('[role=dialog] .dialog-close').click()
ok('the tool is listed', await page.locator('[data-testid="mcp-token"]').first().isVisible())
await page.goto(`${B}/w/${WS}/settings/security`)
await page.waitForSelector('.ss')
ok('and is not among the access tokens', !(await page.locator('.settings-page').innerText()).includes('Claude'))

let rpc = 0
const call = async (tool, args) => {
  const r = await fetch(`${B}/api/mcp`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Accept: 'application/json, text/event-stream', Authorization: `Bearer ${token}` },
    body: JSON.stringify({ jsonrpc: '2.0', id: ++rpc, method: 'tools/call', params: { name: tool, arguments: args } }),
  })
  const { result } = await r.json()
  return { error: !!result?.isError, text: result?.content?.[0]?.text ?? '' }
}
const linkIn = (text) => /https?:\/\/\S+\/agreement\/\S+/.exec(text)?.[0].replace(/^https?:\/\/[^/]+/, '')

// --- Accord d'écriture, sur un téléphone ---------------------------------------
const MD = `# Cours

Soit $x^2$ ici.

$$
\\int_0^1 x\\,dx
$$

\`\`\`mermaid
graph TD
A-->B
\`\`\`

\`\`\`looty-graph
s -> t : 3/5
\`\`\`

| a | b |
| --- | --- |
| 1 | 2 |

:::warning
attention
:::`
const refused = await call('create_page', { workspace_id: WS, title: 'Page MCP', markdown: MD })
ok('writing is refused with a link', refused.error && !!linkIn(refused.text), refused.text.slice(0, 80))
const phone = await browser.newContext({ viewport: { width: 375, height: 760 }, storageState: await page.context().storageState(), hasTouch: true, isMobile: true })
const p = await phone.newPage()
await p.goto(B + linkIn(refused.text))
await p.waitForSelector('[data-testid="agree"]')
ok('the request names the tool', (await p.locator('h1').innerText()).includes('Claude'))
ok('one hour is chosen', await p.locator('.ag-duration input:checked').inputValue() === '60')
ok('no sideways scroll on a phone', await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
await p.screenshot({ path: `${OUT}/mcp-agreement.png`, fullPage: true })
await p.click('[data-testid="agree"]')
await p.waitForSelector('.ag-icon.ok')
await p.screenshot({ path: `${OUT}/mcp-agreed.png`, fullPage: true })

const made = await call('create_page', { workspace_id: WS, title: 'Page MCP', markdown: MD })
ok('the same call now writes', !made.error, made.text.slice(0, 120))
const pageId = JSON.parse(made.text).page_id

// --- La page dans l'éditeur ---------------------------------------------------
await page.goto(`${B}/w/${WS}/doc/${pageId}`)
await page.waitForSelector('.doc-prose .katex')
await page.waitForFunction(() => document.querySelectorAll('.doc-prose svg').length >= 2, null, { timeout: 20000 }).catch(() => {})
const seen = await page.evaluate(() => {
  const d = document.querySelector('.doc-prose')
  return { formulas: d.querySelectorAll('.katex').length, table: d.querySelectorAll('table td, table th').length, callout: !!d.querySelector('.callout'), text: d.innerText, svg: d.querySelectorAll('svg').length }
})
ok('formulas, table and callout are drawn', seen.formulas >= 2 && seen.table === 4 && seen.callout, JSON.stringify({ ...seen, text: undefined }))
ok('no raw syntax left', !/looty-graph|:::|\$\$|graph TD/.test(seen.text), seen.text.slice(0, 200))
await page.screenshot({ path: `${OUT}/mcp-page.png`, fullPage: true })

// Ajout pendant que la page est ouverte : il arrive en direct, et l'historique est signé.
const added = await call('append_to_page', { page_id: pageId, markdown: 'Ajout du client' })
ok('text is added', !added.error, added.text.slice(0, 120))
await page.waitForFunction(() => document.querySelector('.doc-prose')?.innerText.includes('Ajout du client'), null, { timeout: 10000 }).then(() => ok('it shows in the open editor', true), () => ok('it shows in the open editor', false))
// Bloc repliable : fermé à l'arrivée, son contenu se montre d'un clic ; un lien mène à une autre page.
await call('append_to_page', { page_id: pageId, markdown: `:::details Correction\nLa réponse est $42$.\n\n:::tip\nune astuce\n:::\n:::\n\nVoir [la même page](/w/${WS}/doc/${pageId})` })
const fold = page.locator('.doc-prose .toggle-node')
await fold.waitFor({ timeout: 10000 })
const hidden = fold.locator('[data-type=toggle-content]')
ok('a folded block arrives closed', (await fold.innerText()).includes('Correction') && !(await hidden.isVisible()))
await fold.locator('.toggle-btn').click()
ok('and opens on a click, with what it holds', (await hidden.isVisible()) && (await hidden.locator('.katex').count()) === 1 && (await hidden.locator('.callout').count()) === 1)
ok('a link to a page is a link', (await page.locator(`.doc-prose a[href="/w/${WS}/doc/${pageId}"]`).count()) === 1)
// Image déposée à l'adresse à usage unique : elle s'affiche dans la page ouverte.
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==', 'base64')
const slot = JSON.parse((await call('add_image_to_page', { page_id: pageId, description: 'Un point', after_text: 'Ajout du client' })).text)
const sent = await fetch(B + new URL(slot.upload_url).pathname, { method: 'PUT', body: PNG })
ok('an image is sent apart', sent.status === 201, String(sent.status))
ok('and shows in the open page', await page.waitForFunction(() => { const i = document.querySelector('.doc-prose img[alt="Un point"]'); return i?.complete && i.naturalWidth > 0 }, null, { timeout: 10000 }).then(() => true, () => false))
await call('edit_page', { page_id: pageId, old_text: 'Ajout du client', new_text: 'Ajout corrigé' })
ok('a correction shows in the open editor, once', await page.waitForFunction(() => { const t = document.querySelector('.doc-prose')?.innerText ?? ''; return t.includes('Ajout corrigé') && !t.includes('Ajout du client') }, null, { timeout: 10000 }).then(() => true, () => false))
const revs = await api(page, `/api/pages/${pageId}/revisions`)
ok('the version before is kept, and signed', revs.some((r) => r.kind === 'restore' && r.via === 'Claude'), JSON.stringify(revs.map((r) => [r.kind, r.via])))
await page.goto(`${B}/w/${WS}/activity`)
await page.waitForSelector('.af-row')
ok('the activity says who and through what', (await page.locator('.af').innerText()).includes(`${name}, via Claude`))

// --- Page publique --------------------------------------------------------------
await api(page, `/api/workspaces/${WS}/pages/${pageId}/share`, 'POST')
const proposed = await call('append_to_page', { page_id: pageId, markdown: 'Voir [le site](https://example.org/x) et $y^2$.' })
ok('text for a public page is only proposed', !proposed.error && linkIn(proposed.text)?.includes('/publish/'), proposed.text.slice(0, 100))
await p.goto(B + linkIn(proposed.text))
await p.waitForSelector('[data-testid="publish"]')
await p.waitForSelector('[data-testid="proposed-text"] .katex')
ok('the page is said to be public', await p.locator('.ag-public.warn').isVisible())
await p.screenshot({ path: `${OUT}/mcp-publish.png`, fullPage: true })
await p.locator('.ag-view button').nth(1).click()
ok('the exact text can be read', (await p.locator('[data-testid="proposed-text"] pre').innerText()) === 'Voir [le site](https://example.org/x) et $y^2$.')
ok('nothing is written before the answer', !(await call('read_page', { page_id: pageId })).text.includes('Voir [le site]'))
await p.click('[data-testid="publish"]')
await p.waitForSelector('.ag-icon.ok')
ok('it is written once accepted', (await call('read_page', { page_id: pageId })).text.includes('Voir [le site](https://example.org/x) et $y^2$.'))

// Correction d'une page publique : l'ancien passage et le nouveau, puis l'accord.
const fix = await call('edit_page', { page_id: pageId, old_text: 'Ajout corrigé', new_text: 'Ajout **relu**' })
await p.goto(B + linkIn(fix.text))
await p.waitForSelector('[data-testid="publish"]')
ok('a correction shows what it removes', (await p.locator('.ag-before').innerText()) === 'Ajout corrigé' && (await p.locator('[data-testid="proposed-text"]').innerText()).includes('relu'))
await p.screenshot({ path: `${OUT}/mcp-edit.png`, fullPage: true })
await p.click('[data-testid="publish"]')
await p.waitForSelector('.ag-icon.ok')
ok('and is made once accepted', (await call('read_page', { page_id: pageId })).text.includes('Ajout **relu**'))

// --- Projet : un notebook écrit par l'outil, puis une version d'avant restaurée ------------------
const nb = JSON.parse((await call('create_project', { workspace_id: WS, kind: 'notebook', title: 'TP MCP' })).text)
await call('write_notebook', { project_id: nb.project_id, cells: [{ type: 'text', source: '# TP optique' }, { type: 'code', source: 'print("un")' }] })
await page.goto(`${B}/w/${WS}/doc/${nb.page_id}`)
ok('the notebook opens with its cells', await page.getByText('TP optique').first().waitFor({ timeout: 15000 }).then(() => true, () => false))
await call('edit_project_file', { project_id: nb.project_id, path: 'notebook.ipynb', old_text: 'optique', new_text: 'ondes' })
await page.reload()
ok('a correction of the tool is there', await page.getByText('TP ondes').first().waitFor({ timeout: 15000 }).then(() => true, () => false))
await page.locator('.pj-bar').getByRole('button', { name: /Plus|More/ }).click()
await page.getByText(/Versions avant un outil|Versions before an AI tool/).click()
await page.screenshot({ path: `${OUT}/mcp-versions.png` })
await page.locator('[role=dialog] .pv li button').first().click()
ok('the earlier version comes back', await (async () => { for (let i = 0; i < 40; i++) { if ((await call('read_project_file', { project_id: nb.project_id, path: 'notebook.ipynb' })).text.includes('TP optique')) return true; await new Promise((r) => setTimeout(r, 250)) } return false })())
await page.keyboard.press('Escape')
const gone = await call('trash_page', { page_id: nb.page_id })
ok('a page goes to the trash', !gone.error && (await call('read_page', { page_id: nb.page_id })).error, gone.text)

// --- Portail (ADR 0028) : l'outil le prépare, la personne le publie ----------------------
const portal = JSON.parse((await call('create_portal', { workspace_id: WS, title: 'Promo MCP' })).text)
await call('create_page', { workspace_id: WS, title: 'Accueil', markdown: 'Bienvenue à tous', parent_page_id: portal.portal_id })
const withSection = JSON.parse((await call('add_portal_section', { portal_id: portal.portal_id, title: 'Semestre 1' })).text)
const linked = JSON.parse((await call('link_page_to_portal', { portal_id: portal.portal_id, page_id: pageId, title: 'Cours', inside_item_id: withSection.item.item_id })).text)
ok('a short answer: the item touched only', linked.item?.title === 'Cours' && !linked.items, JSON.stringify(linked))
const arranged = JSON.parse((await call('read_portal', { portal_id: portal.portal_id })).text)
ok('the tool prepares a portal', arranged.items.map((i) => i.title).join('>') === 'Accueil>Semestre 1>Cours' && !arranged.online, JSON.stringify(arranged.items))
const asked = await call('propose_portal_publication', { portal_id: portal.portal_id })
ok('it can only ask to publish', !asked.error && linkIn(asked.text)?.includes('/publish/'), asked.text.slice(0, 80))
await page.goto(`${B}/w/${WS}/settings/mcp`)
ok('the request is listed in the settings', await page.getByText('Promo MCP').first().waitFor({ timeout: 8000 }).then(() => true, () => false))
await page.screenshot({ path: `${OUT}/mcp-settings-portal.png` })
await p.goto(B + linkIn(asked.text))
await p.waitForSelector('[data-testid="portal-preview"]')
const listed = await p.locator('[data-testid="portal-preview"]').innerText()
ok('the ordinary preview is shown', ['Accueil', 'Semestre 1', 'Cours'].every((x) => listed.includes(x)), listed)
ok('no sideways scroll on a phone', await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
await p.screenshot({ path: `${OUT}/mcp-portal.png`, fullPage: true })
// Une page ajoutée pendant que la personne lit ne part pas avec son clic.
await call('create_page', { workspace_id: WS, title: 'Glissée', markdown: 'x', parent_page_id: portal.portal_id })
await p.click('[data-testid="publish"]')
await p.waitForFunction(() => document.querySelector('[data-testid="portal-preview"]')?.innerText.includes('Glissée'), null, { timeout: 10000 }).catch(() => {})
ok('a change made meanwhile is shown instead of published', (await p.locator('[data-testid="portal-preview"]').innerText()).includes('Glissée') && !(await api(page, `/api/workspaces/${WS}/portals/${portal.portal_id}`)).online)
await p.locator('[data-testid="portal-preview"] li', { hasText: 'Glissée' }).locator('input').uncheck()
await p.waitForFunction(() => !document.querySelector('[data-testid="publish"]').disabled && !document.querySelector('.pd-list.dim'))
await p.click('[data-testid="publish"]')
await p.waitForSelector('.ag-icon.ok')
await p.screenshot({ path: `${OUT}/mcp-portal-done.png`, fullPage: true })
const live = await api(page, `/api/workspaces/${WS}/portals/${portal.portal_id}`)
const nav = JSON.stringify((await (await fetch(`${B}/api/portals/${new URL(live.url).pathname.split('-').pop()}`)).json()).nav)
ok('it is online, without the unticked page', live.online && nav.includes('Accueil') && nav.includes('Cours') && !nav.includes('Glissée'), nav)
ok('the tool never learns the secret address', !(await call('read_portal', { portal_id: portal.portal_id })).text.includes(new URL(live.url).pathname))

// --- Arrêter --------------------------------------------------------------------
await page.goto(`${B}/w/${WS}/settings/mcp`)
await page.waitForSelector('[data-testid="mcp-active"]')
await page.screenshot({ path: `${OUT}/mcp-settings.png`, fullPage: true })
await page.locator('[data-testid="mcp-active"] button').click()
await page.waitForSelector('[data-testid="mcp-active"]', { state: 'detached' })
ok('a stopped agreement blocks the next write', (await call('create_page', { workspace_id: WS, title: 'x', markdown: 'x' })).error)
ok('no page error', errors.length === 0, errors.join(' | '))
await browser.close()
process.exit(failed() ? 1 : 0)
