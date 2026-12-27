// Portails (ADR 0028) : composer, publier, lire sans compte sur PC et téléphone, retirer, couper.
import { B, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

const s = await start('Portal')
const { browser, alice, a, ws } = s
const make = (title, content, parent_id = null, extra = {}) => a(`/api/workspaces/${ws}/pages`, 'POST', { title, content, parent_id, ...extra })
const course = await make('Analyse', '<p>Le cours</p>')
const wide = Array.from({ length: 9 }, (_, i) => `<td><p>Colonne numéro ${i}</p></td>`).join('')
const secret = await make('Notes du jury', '<p>Interne</p>')
const chapter = await make('Suites', `<h2 id="x">Définition</h2><p>Une suite <span data-type="math-inline" latex="u_n"></span>.</p><div data-type="math-block" latex="${'\\\\sum_{k=0}^{n} k + '.repeat(12)}1"></div><table><tbody><tr>${wide}</tr></tbody></table><h2>Schéma</h2><div data-type="mermaid"><pre>flowchart LR\n  A --&gt; B</pre></div><h2>Suite</h2><p><a href="/w/${ws}/doc/${secret.id}">barème</a></p><div data-type="embed" data-src="https://www.youtube.com/watch?v=dQw4w9WgXcQ"></div>`, course.id)

// --- Composer dans l'interface ---
const portal = await make('Promo 2026', '', null, { default_view: 'portal' })
await make('Bienvenue', `<p>Bonjour, voir <a href="/w/${ws}/doc/${chapter.id}">les suites</a>.</p>`, portal.id)
await alice.goto(`${B}/w/${ws}/doc/${portal.id}`)
await alice.waitForSelector('[data-testid=portal-structure]')
ok('the portal opens on its composition', (await alice.locator('[data-node]').count()) === 1)
await alice.getByRole('button', { name: /Relier un document|Link a document/ }).first().click()
await alice.getByRole('checkbox', { name: /Analyse/ }).click()
await alice.click('[data-testid=portal-link-submit]')
ok('a linked document joins the structure', await until(async () => (await alice.locator('[data-node]').count()) === 2))
await alice.click('[data-testid=portal-publish]')
await alice.waitForSelector('[data-testid=portal-preview]')
const preview = await alice.locator('[data-testid=portal-preview]').innerText()
ok('the preview lists the sub-page and what changes for visitors', /Suites/.test(preview) && /lien vers un document absent|link to a missing document/.test(preview) && !/Notes du jury/.test(preview), preview)
await alice.click('[data-testid=portal-publish-confirm]')
await alice.waitForSelector('.pd-url code')
const url = await alice.locator('.pd-url code').innerText()
ok('the address is shown', /\/p\/promo-2026-[A-Za-z0-9]{24}$/.test(url), url)

// --- Lire, sans compte ---
const visitor = async (opts) => {
  const ctx = await browser.newContext(opts)
  const page = await ctx.newPage()
  const errors = []
  const outside = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('request', (r) => { if (!r.url().startsWith(B) && !/^(data|blob):/.test(r.url())) outside.push(r.url()) })
  return { page, errors, outside }
}
/** Rien ne dépasse de l'écran, hors des cadres qui défilent. */
const overflow = (page) => page.evaluate(() => Math.max(document.documentElement.scrollWidth, document.querySelector('.psite-main').scrollWidth - document.querySelector('.psite-main').clientWidth + innerWidth) - innerWidth)
const path = new URL(url).pathname
for (const [name, opts] of [['desktop', { viewport: { width: 1360, height: 900 } }], ['phone 360', { viewport: { width: 360, height: 740 }, hasTouch: true, isMobile: true, colorScheme: 'dark' }]]) {
  const v = await visitor(opts)
  await v.page.goto(B + path)
  await v.page.waitForSelector('.psite-head h1')
  ok(`${name}: the home page is the first document`, (await v.page.locator('.psite-head h1').innerText()) === 'Bienvenue')
  ok(`${name}: not indexed`, (await v.page.locator('meta[name=robots]').getAttribute('content'))?.includes('noindex'))
  await v.page.getByRole('link', { name: 'les suites' }).click()
  ok(`${name}: an internal link leads inside the portal`, await until(async () => (await v.page.locator('.psite-head h1').innerText()) === 'Suites'))
  ok(`${name}: formula and diagram are drawn`, await until(async () => (await v.page.locator('.psite-body .katex').count()) > 1 && (await v.page.locator('.psite-body svg').count()) > 0))
  ok(`${name}: a link to a document left out is plain text`, (await v.page.locator('.psite-body a', { hasText: 'barème' }).count()) === 0 && (await v.page.locator('.psite-body').innerText()).includes('barème'))
  await v.page.waitForTimeout(600)
  ok(`${name}: nothing sticks out of the page`, (await overflow(v.page)) <= 1, String(await overflow(v.page)))
  ok(`${name}: the outside video waits for a click`, (await v.page.locator('iframe').count()) === 0 && v.outside.length === 0, v.outside.join(' '))
  if (name !== 'desktop') {
    await v.page.locator('.psite-bar button').first().click()
    ok(`${name}: the menu opens as a drawer`, await until(() => v.page.locator('.psite-side.open').isVisible()))
    await v.page.locator('.psite-side').getByRole('link', { name: 'Analyse' }).click()
    ok(`${name}: choosing a document closes it`, await until(async () => (await v.page.locator('.psite-head h1').innerText()) === 'Analyse' && (await v.page.locator('.psite-side.open').count()) === 0))
  }
  ok(`${name}: no script error`, v.errors.length === 0, v.errors.join(' | '))
}

// --- Modifier l'espace ne change rien en ligne ; retirer et couper sont immédiats ---
await a(`/api/workspaces/${ws}/pages/${course.id}`, 'PUT', { content: '<p>Réécrit</p>' })
const code = path.split('-').pop()
const site = await (await fetch(`${B}/api/portals/${code}`)).json()
const find = (l, t) => l.flatMap((e) => [e, ...find(e.children, t)]).filter((e) => e.title === t)
const key = find(site.nav, 'Analyse')[0].key
const text = async () => (await (await fetch(`${B}/api/portals/${code}/items/${key}`)).json()).html
ok('an edit waits for the next publication', (await text()).includes('Le cours'))
await alice.goto(`${B}/w/${ws}/doc/${course.id}`)
await alice.click('[data-testid=portal-showing]')
await alice.locator('.sh').getByRole('button', { name: /Retirer|Withdraw/ }).click()
await alice.locator('.dialog').getByRole('button', { name: /Retirer|Withdraw/ }).click()
ok('withdrawn from the document itself, at once', await until(async () => (await fetch(`${B}/api/portals/${code}/items/${key}`)).status === 404))
await a(`/api/workspaces/${ws}/portals/${portal.id}/cut`, 'POST')
const v = await visitor({ viewport: { width: 1200, height: 800 } })
await v.page.goto(B + path)
ok('a portal taken offline says so', await until(() => v.page.getByText(/n’est pas disponible|not available/).isVisible()))
await s.done()
