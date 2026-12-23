// Panneau de tâche resté ouvert sur une page gardée en mémoire (autre onglet) : un clic ou Échap sur la page affichée
// ne le ferme pas, donc ne touche pas à l'adresse. Avant, un clic dans le code d'un projet LaTeX fermait le fichier.
import { B, WS, ok, launch, login, api, failed } from '../lib/index.mjs'

const { browser, page: p, errors } = await launch(1400, 900)
await login(p)
const board = await api(p, `/api/workspaces/${WS}/boards`, 'POST', { name: `Fond ${Date.now()}` })
const full = await api(p, `/api/boards/${board.id}`)
const task = await api(p, `/api/boards/columns/${full.columns[0].id}/tasks`, 'POST', { title: 'Tâche ouverte en fond' })
const doc = await api(p, `/api/workspaces/${WS}/pages`, 'POST', { title: 'Rapport LaTeX' })
const pr = await api(p, `/api/workspaces/${WS}/pages/${doc.id}/project`, 'POST', { kind: 'latex', template: 'article' })

const panel = p.locator('.task-panel')
await p.goto(`${B}/w/${WS}/board/${board.id}?task=${task.id}`, { waitUntil: 'networkidle' })
await panel.waitFor({ timeout: 15000 })
ok('panneau de tâche ouvert', true)

// Nouvel onglet (la page du tableau reste en mémoire), puis le projet LaTeX sans recharger l'application.
await p.keyboard.press('Alt+t')
await p.waitForURL((u) => !u.pathname.includes('/board/'))
await p.evaluate((to) => window.useNuxtApp().$router.push(to), `/w/${WS}/projects/${pr.project_id}`)
await p.locator('.cm-line').first().waitFor({ timeout: 20000 })
await p.waitForURL(/file=/)
const file = new URL(p.url()).searchParams.get('file')
const kept = async () => new URL(p.url()).searchParams.get('file') === file && (await p.locator('.cm-line').count()) > 0
await p.locator('.cm-line').nth(3).click()
await p.waitForTimeout(600)
ok('un clic dans le code garde le fichier ouvert', await kept(), p.url())
await p.keyboard.press('Escape')
await p.waitForTimeout(600)
ok('Échap garde le fichier ouvert', await kept(), p.url())

// De retour sur le tableau : le panneau est toujours là et se ferme encore d'un clic à côté.
await p.evaluate((to) => window.useNuxtApp().$router.push(to), `/w/${WS}/board/${board.id}?task=${task.id}`)
await panel.waitFor({ timeout: 10000 })
await p.keyboard.press('Escape')
ok('Échap ferme le panneau affiché', await panel.waitFor({ state: 'detached', timeout: 5000 }).then(() => true, () => false))

ok('aucune erreur page', !errors.length, errors.join(' | '))
await browser.close()
process.exit(failed() ? 1 : 0)
