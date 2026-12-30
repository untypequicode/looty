// Portails (ADR 0028) : nom de domaine d'un portail. « *.localhost » mène à cette machine, dans un contexte sûr.
import http from 'node:http'
import { mkdirSync } from 'node:fs'
import { B, OUT, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

mkdirSync(OUT, { recursive: true })
const s = await start('PortalDomain')
const { browser, alice, a, ws } = s
const usual = new URL(B)
const name = `cours${Date.now()}.localhost`
const D = `${usual.protocol}//${name}${usual.port ? `:${usual.port}` : ''}`
/** Requête arrivée par le domaine, sans dépendre du DNS de cette machine. */
const at = (path, { method = 'GET', headers = {} } = {}) => new Promise((resolve, reject) => {
  const r = http.request({ host: usual.hostname, port: usual.port || 80, path, method, headers: { host: new URL(D).host, ...headers } }, (res) => {
    let body = ''
    res.on('data', (d) => { body += d })
    res.on('end', () => resolve({ status: res.statusCode, headers: res.headers, body }))
  })
  r.on('error', reject)
  r.end()
})

const portal = await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Physique', default_view: 'portal' })
const base = `/api/workspaces/${ws}/portals/${portal.id}`
const home = await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Accueil', content: '<p>Bonjour</p>', parent_id: portal.id })
await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Optique', content: `<p>Voir <a href="/w/${ws}/doc/${home.id}">l’accueil</a></p>`, parent_id: portal.id })
const p = await a(`${base}/preview`, 'POST', { exclude: [] })
const code = new URL((await a(`${base}/publish`, 'POST', { exclude: [], digest: p.digest })).url).pathname.split('-').pop()

// --- Attribution, depuis l'interface ---
await alice.goto(`${B}/w/${ws}/doc/${portal.id}?tab=access`)
await alice.fill('[data-testid=portal-domain]', usual.hostname === 'localhost' ? 'localhost' : usual.hostname)
const save = async () => {
  await alice.locator('.pdom button[type=submit]').click()
  await alice.getByRole('button', { name: /^(Donner ce domaine|Give this domain)$/ }).click()
}
await save()
ok('the address of Looty itself is refused', await until(async () => (await alice.locator('body').innerText()).match(/nom de domaine complet|full domain name|adresse est celle de Looty|address of Looty itself/)) && !(await a(base)).domain)
await alice.fill('[data-testid=portal-domain]', `https://${name}/`)
await save()
ok('an administrator gives the portal a domain', await until(async () => (await a(base)).domain?.name === name))
ok('the screen says the address is not secret', await until(async () => /n’est pas secrète|not secret/.test(await alice.locator('[data-testid=portal-domain-public]').innerText())))
await alice.locator('.pdom').screenshot({ path: `${OUT}portal-domain-access.png` })

// --- Le portail répond, à la racine du domaine ---
const visitor = async () => {
  const page = await (await browser.newContext({ viewport: { width: 1300, height: 900 } })).newPage()
  const asked = []
  page.on('request', (r) => { if (r.url().includes('/api/')) asked.push(r.url()) })
  return { page, asked }
}
// Le serveur de l'interface garde sa réponse dix secondes : le domaine vient d'être donné.
ok('the domain answers', await until(async () => (await at('/')).body.includes('data-portal-domain')))
const { page: v, asked } = await visitor()
const errors = []
v.on('pageerror', (e) => errors.push(e.message))
await v.goto(D)
ok('it shows the portal', await until(async () => (await v.locator('.psite-head h1').innerText()) === 'Accueil'))
await v.locator('.psite-side').getByRole('link', { name: 'Optique' }).click()
ok('documents have short addresses', await until(async () => /^\/optique-[a-z0-9]{10}$/.test(new URL(v.url()).pathname) && (await v.locator('.psite-head h1').innerText()) === 'Optique'), v.url())
await v.reload()
ok('which open directly', await until(async () => (await v.locator('.psite-head h1').innerText()) === 'Optique'))
await v.locator('.psite-body a', { hasText: 'accueil' }).click()
ok('links stay on the domain', await until(async () => v.url().startsWith(`${D}/accueil-`) && (await v.locator('.psite-head h1').innerText()) === 'Accueil'), v.url())
ok('only the portal is asked for', asked.length > 0 && asked.every((u) => new URL(u).pathname.startsWith('/api/portals/domain')), [...new Set(asked)].join(' '))
ok('the secret code never appears', !(await v.content()).includes(code) && !asked.some((u) => u.includes(code)))
ok('search engines are asked to ignore it', (await at('/')).headers['x-robots-tag'] === 'noindex, nofollow')

// --- Rien d'autre de Looty ---
const session = (await alice.context().cookies()).map((c) => `${c.name}=${c.value}`).join('; ')
const paths = ['/login', '/setup', `/w/${ws}`, `/p/physique-${code}`, '/agreement/x/y', '/manifest.webmanifest', '/sw.js', '/_portal/x', '/api/auth/me', '/api/auth/providers', '/api/settings', '/api/workspaces', `/api/portals/${code}`, '/api/portals/domain/../../auth/me', '/api/mcp', '/api/ws', '/api/health', '/collab', '/uploads/x.png', '/pages/x/', '/dav/', '/.well-known/caldav']
const answers = await Promise.all(paths.map(async (x) => [x, (await at(x, { headers: { cookie: session } })).status]))
ok('nothing else answers, even with a session', answers.every(([, st]) => [404, 426].includes(st)), answers.filter(([, st]) => st !== 404).join(' '))
ok('nor to other methods', (await Promise.all(['/api/auth/local/login', '/api/hooks/x', '/api/github/webhook', '/api/mcp'].map((x) => at(x, { method: 'POST' })))).every((r) => r.status === 404))
const control = await fetch(`${B}/api/workspaces`, { headers: { cookie: session } })
ok('while the usual address still does', control.status === 200)
/** Un WebSocket ouvert par ce nom d'hôte, avec la session d'Alice : reçoit-il quelque chose ? */
const socket = (host, path) => new Promise((resolve) => {
  const r = http.request({ host: usual.hostname, port: usual.port || 80, path, headers: { host, cookie: session, connection: 'Upgrade', upgrade: 'websocket', 'sec-websocket-version': '13', 'sec-websocket-key': 'dGhlIHNhbXBsZSBub25jZQ==' } })
  const end = (x) => { clearTimeout(timer); r.destroy(); resolve(x) }
  const timer = setTimeout(() => end('open'), 3000)
  r.on('upgrade', (_, sock) => { sock.on('data', (d) => end((d[0] & 15) === 8 ? 'closed' : 'data')); sock.on('close', () => end('closed')); sock.on('error', () => end('closed')) })
  r.on('response', (res) => end(`refused ${res.statusCode}`))
  r.on('error', () => end('closed'))
})
const [live, there] = [await socket(usual.host, `/api/ws?workspace_id=${ws}`), await socket(new URL(D).host, `/api/ws?workspace_id=${ws}`)]
ok('live updates are refused on the domain', there === 'closed' || there.startsWith('refused'), `usual: ${live}, domain: ${there}`)

// --- L'ancien lien mène au domaine, au même document ; pas les membres, ni si on le refuse ---
const optique = (await a(`${base}/draft`)).nav.find((e) => e.title === 'Optique').key
const old = (await visitor()).page
await old.goto(`${B}/p/physique-${code}/optique-${optique}`)
ok('the old link leads to the same document on the domain', await until(async () => old.url() === `${D}/optique-${optique}` && (await old.locator('.psite-head h1').innerText()) === 'Optique'), old.url())
await alice.goto(`${B}/p/physique-${code}`)
ok('a member stays at the usual address', await until(async () => (await alice.locator('.psite-head h1').innerText()) === 'Accueil') && alice.url().startsWith(`${B}/p/`))
await alice.goto(`${B}/w/${ws}/doc/${portal.id}?tab=access`)
await alice.click('[data-testid=portal-redirect]')
ok('the redirection can be turned off', await until(async () => (await a(base)).domain.redirect === false))
await old.goto(`${B}/p/physique-${code}`)
ok('the old link then shows the portal itself', await until(async () => (await old.locator('.psite-head h1').innerText()) === 'Accueil') && old.url().startsWith(`${B}/p/`))
await a(`${base}/options`, 'PUT', { domain_redirect: true })

// --- Mot de passe ---
const word = `mot-${Date.now()}`
await a(`${base}/access`, 'PUT', { mode: 'password', password: word })
const w = (await visitor()).page
await w.goto(`${B}/p/physique-${code}`)
ok('the password is asked on the domain', await until(async () => new URL(w.url()).origin === D && (await w.locator('#gt-pw').count()) === 1), w.url())
await w.fill('#gt-pw', word)
await w.keyboard.press('Enter')
ok('the password opens it', await until(async () => (await w.locator('.psite-head h1').innerText()) === 'Accueil'))
await w.reload()
ok('and is not asked again', await until(async () => (await w.locator('.psite-head h1').innerText()) === 'Accueil'))

// --- Comptes : vers l'adresse habituelle, au même document ---
const doc = (await a(`${base}/draft`)).nav.find((e) => e.title === 'Optique').key
await a(`${base}/access`, 'PUT', { mode: 'accounts', scope: 'instance' })
await w.goto(`${D}/optique-${doc}`)
ok('accounts are sent to the usual address', await until(async () => w.url() === `${B}/p/${code}/optique-${doc}`), w.url())
await w.goto(`${B}/api/auth/dev-login?email=bob@x.io&redirect=${encodeURIComponent(new URL(w.url()).pathname)}`)
ok('where signing in opens the document', await until(async () => (await w.locator('.psite-head h1').innerText()) === 'Optique'))
await a(`${base}/access`, 'PUT', { mode: 'link' })

// --- Hors ligne, sur le domaine ---
await a(`${base}/options`, 'PUT', { copies: true })
await v.goto(D)
await v.click('[data-testid=portal-copy]')
await v.click('[data-testid=portal-offline]')
ok('the portal is kept in the browser', await until(async () => (await v.locator('.cp').innerText()).match(/Gardé dans ce navigateur|Kept in this browser/), 240))
await v.context().setOffline(true)
await v.goto(`${D}/optique-${doc}`)
ok('and opens there without a connection', await until(async () => (await v.locator('.psite-offline').count()) === 1 && (await v.locator('.psite-head h1').innerText()) === 'Optique'))
await v.context().setOffline(false)

// --- Coupé, puis domaine retiré : ni portail, ni Looty ---
await a(`${base}/cut`, 'POST')
await w.goto(D)
ok('offline, the domain says so and shows nothing', await until(async () => /pas disponible|not available/.test(await w.locator('.gt').innerText())))
await a(`${base}/resume`, 'POST')
await alice.goto(`${B}/w/${ws}/settings/admin-links`)
const row = alice.locator('.lk', { has: alice.getByRole('link', { name, exact: true }) })
await row.getByRole('button', { name: /^(Retirer le domaine|Remove the domain)$/ }).click()
await alice.locator('[role=dialog], [role=alertdialog]').getByRole('button', { name: /^(Retirer le domaine|Remove the domain)$/ }).click()
ok('the administration can take the domain back', await until(async () => !(await a(base)).domain))
ok('a domain taken back does not show Looty', (await at('/api/settings')).status === 404 && (await at('/login')).status === 404)
ok('no JavaScript error', errors.length === 0, errors.join(' | '))
await s.done()
