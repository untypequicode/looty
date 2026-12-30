// Fichier de projet remplacé pendant qu'il est ouvert (issue #651) : le contenu est exactement celui envoyé, les éditeurs
// ouverts le montrent sans rechargement, un onglet coupé ne ramène pas l'ancien, et les frappes en cours ne se perdent pas.
import { B, WS, api, failed, launch, login, ok } from '../lib/index.mjs'

const { browser, page, errors } = await launch(1280, 900)
await login(page)
const { token } = await api(page, '/api/user/tokens', 'POST', { name: 'Claude', scope: 'mcp', workspace_ids: [WS], include_personal: false })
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
const refused = await call('create_project', { workspace_id: WS, kind: 'website', title: 'x' })
const agreement = /\/agreement\/write\/([\w-]+)/.exec(refused.text)[1]
await api(page, `/api/mcp/agreements/${agreement}/accept`, 'POST', { minutes: 60 })

const site = JSON.parse((await call('create_project', { workspace_id: WS, kind: 'website', title: 'Site ouvert' })).text)
const id = site.project_id
const target = { project_id: id, path: 'index.html' }
const write = (content) => call('write_project_file', { ...target, content })
const read = async () => JSON.parse((await call('read_project_file', target)).text).content
const pause = (ms) => new Promise((r) => setTimeout(r, ms))
// Texte affiché, sans le nom des autres personnes à leur curseur.
const lines = (p, editor) => p.evaluate((editor) => [...document.querySelectorAll(editor)].map((e) => [...e.querySelectorAll('.cm-line')].map((l) => {
  const line = l.cloneNode(true)
  line.querySelectorAll('.cm-ySelectionCaret').forEach((c) => c.remove())
  return line.textContent
}).join('\n')), editor)
const shown = async (p) => (await lines(p, '.code-ed .cm-content'))[0] ?? ''
const until = async (fn, ms = 10000) => { for (const end = Date.now() + ms; Date.now() < end; await pause(100)) if (await fn().catch(() => false)) return true; return false }
const A = '<!doctype html>\n<h1>Page A 🎉</h1>\n<p>premier</p>'
const C = '<!doctype html>\n<h1>Page B 🎈</h1>\n<p>second</p>\n<p>fin</p>'

// --- Deux onglets ouverts, sans rien y taper, dont un dont la connexion au serveur de collaboration peut être coupée ---
const other = await browser.newContext({ viewport: { width: 1280, height: 900 }, storageState: await page.context().storageState() })
const tab = await other.newPage()
let cut = false
const sockets = new Set()
await tab.routeWebSocket(/\/collab/, (ws) => {
  if (cut) { ws.close(); return }
  sockets.add(ws)
  ws.connectToServer()
})
const url = `${B}/w/${WS}/doc/${site.page_id}`
for (const p of [page, tab]) { await p.goto(url); await p.waitForSelector('.code-ed .cm-line') }
await until(async () => (await shown(page)).length > 20 && (await shown(tab)).length > 20)
await page.evaluate(() => { window.__same = true })
await write(A)
ok('a first write shows in both open editors', await until(async () => await shown(page) === A && await shown(tab) === A), JSON.stringify([await shown(page), await shown(tab)]))
await write(C)
ok('so does a second one', await until(async () => await shown(page) === C && await shown(tab) === C), JSON.stringify([await shown(page), await shown(tab)]))
// Reconnexion (2 s) puis enregistrement (3 s) : le moment où l'ancien texte revenait.
await pause(8000)
ok('nothing comes back later', await shown(page) === C && await shown(tab) === C, JSON.stringify([await shown(page), await shown(tab)]))
ok('the saved file is exactly what was sent', await read() === C, await read())
ok('without reloading the page', await page.evaluate(() => window.__same === true))

// --- Frappes pas encore enregistrées -------------------------------------------
const type = async (p, text) => { await p.locator('.code-ed .cm-line').last().click(); await p.keyboard.press('Control+End'); await p.keyboard.type(text) }
await type(page, ' TAPÉ')
await until(async () => (await shown(tab)).endsWith(' TAPÉ'))
await call('edit_project_file', { ...target, old_text: 'second', new_text: 'corrigé' })
const both = `${C.replace('second', 'corrigé')} TAPÉ`
ok('a correction changes only its passage, unsaved typing stays', await until(async () => await shown(page) === both && await shown(tab) === both) && await read() === both, await read())
await type(page, ' ENCORE')
await until(async () => (await shown(tab)).endsWith(' ENCORE'))
await write(A)
ok('a full write replaces unsaved typing too', await until(async () => await shown(page) === A && await shown(tab) === A) && await read() === A, await read())
const versions = await api(page, `/api/projects/${id}/versions`)
ok('which is kept in the versions', versions[0].size === new TextEncoder().encode(`${both} ENCORE`).length, JSON.stringify(versions[0]))

// --- Version restaurée, fichier envoyé, contenu écrit par l'API ----------------
await api(page, `/api/projects/${id}/versions/${versions[0].id}/restore`, 'POST', {})
ok('a restored version replaces the open file', await until(async () => await shown(page) === `${both} ENCORE` && await shown(tab) === `${both} ENCORE`), await shown(page))
await page.evaluate(async ([project, text]) => {
  const f = new FormData()
  f.append('file', new File([text], 'index.html'))
  await fetch(`/api/projects/${project}/upload`, { method: 'POST', body: f })
}, [id, C])
ok('so does an uploaded file', await until(async () => await shown(page) === C && await shown(tab) === C), await shown(page))
const file = (await api(page, `/api/projects/${id}`)).files.find((f) => f.path === 'index.html')
await api(page, `/api/projects/${id}/files/${file.id}`, 'PUT', { content: A })
ok('and the content set through the API', await until(async () => await shown(page) === A && await shown(tab) === A), await shown(page))
await pause(6000)
ok('still exact once saved', await read() === A && await shown(page) === A, await read())

// --- Onglet hors ligne pendant deux écritures ------------------------------------
cut = true
for (const ws of sockets) await ws.close()
await pause(500)
await type(tab, ' HORS-LIGNE')
await write('<p>pendant</p>')
await write(C)
await until(async () => await shown(page) === C)
await pause(4000)
ok('the tab was really cut off', (await shown(tab)).includes('Page A'), await shown(tab))
cut = false
const back = await until(async () => (await shown(tab)).includes('Page B') && (await shown(page)).includes('HORS-LIGNE'), 45000)
await pause(5000)
const [a, b, saved] = [await shown(page), await shown(tab), await read()]
ok('coming back, it receives the new text and only adds what it typed', back && a === b && a === saved && a.replace(' HORS-LIGNE', '') === C, JSON.stringify([a, b, saved]))

// --- Notebook ouvert ----------------------------------------------------------
const nb = JSON.parse((await call('create_project', { workspace_id: WS, kind: 'notebook', title: 'TP ouvert' })).text)
const cells = (list) => call('write_notebook', { project_id: nb.project_id, cells: list })
const sources = async () => JSON.parse(JSON.parse((await call('read_project_file', { project_id: nb.project_id, path: 'notebook.ipynb' })).text).content).map((c) => c.source)
const onScreen = () => lines(page, '[data-cell] .cm-content')
const is = async (get, want) => JSON.stringify(await get()) === JSON.stringify(want)
await page.goto(`${B}/w/${WS}/doc/${nb.page_id}`)
await page.waitForSelector('[data-cell] .cm-content')
await cells([{ type: 'code', source: 'a = 1' }, { type: 'code', source: 'print(a)' }])
ok('an open notebook shows the cells written', await until(() => is(onScreen, ['a = 1', 'print(a)'])), JSON.stringify(await onScreen()))
await cells([{ type: 'code', source: 'print(a)' }, { type: 'code', source: 'a = 1' }, { type: 'code', source: 'b = 2' }])
ok('then the next ones, in their new order', await until(() => is(onScreen, ['print(a)', 'a = 1', 'b = 2'])), JSON.stringify(await onScreen()))
// La cellule déplacée reste celle du fichier : ce qu'on y tape est enregistré.
await page.locator('[data-cell] .cm-content').nth(1).click()
await page.keyboard.press('End')
await page.keyboard.type(' + 1')
await call('edit_project_file', { project_id: nb.project_id, path: 'notebook.ipynb', old_text: 'b = 2', new_text: 'b = 3' })
const last = ['print(a)', 'a = 1 + 1', 'b = 3']
ok('a corrected cell leaves typing in another one', await until(() => is(onScreen, last)) && await is(sources, last), JSON.stringify([await onScreen(), await sources()]))
await pause(6000)
ok('no cell is doubled once saved', await is(onScreen, last) && await is(sources, last), JSON.stringify([await onScreen(), await sources()]))

// mcp.mjs compte les accords de la même personne.
await api(page, `/api/mcp/agreements/${agreement}/stop`, 'POST')
ok('no page error', errors.length === 0, errors.join(' | '))
await browser.close()
process.exit(failed() ? 1 : 0)
