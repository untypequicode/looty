// Portails (ADR 0028), étapes 5 et 6 : entraînement sans compte, recherche, tuiles, menu en haut, retour en arrière, duplication.
import { B, ok } from '../lib/index.mjs'
import { start, until } from '../lib/access.mjs'

const s = await start('PortalComfort')
const { browser, alice, a, ws } = s
const portal = await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Révisions', default_view: 'portal' })
const base = `/api/workspaces/${ws}/portals/${portal.id}`
const home = await a(`/api/workspaces/${ws}/pages`, 'POST', { title: 'Accueil', content: '<p>Le théorème de Rolle</p>', parent_id: portal.id })
const qcm = await a('/api/study/sets', 'POST', { title: 'QCM', kind: 'qcm', workspace_id: ws, items: [{ type: 'single', prompt: '1 + 1 ?', choices: [{ id: 'a', text: '2' }, { id: 'b', text: '3' }], answer: { choice: 'a' }, explanation: 'Car 1 + 1 = 2.' }] })
const cards = await a('/api/study/sets', 'POST', { title: 'Fiches', kind: 'flashcards', workspace_id: ws, items: [{ type: 'flashcard', prompt: 'Recto un', answer: { back: 'Verso un' } }, { type: 'flashcard', prompt: 'Recto deux', answer: { back: 'Verso deux' } }] })
const section = await a(`${base}/nodes`, 'POST', { kind: 'section', title: 'S’entraîner' })

// --- Relier un entraînement depuis l'interface ---
await alice.goto(`${B}/w/${ws}/doc/${portal.id}`)
await alice.waitForSelector('[data-testid=portal-structure]')
await alice.getByRole('button', { name: /Relier un document|Link a document/ }).first().click()
await alice.getByRole('checkbox', { name: 'QCM' }).click()
await alice.click('[data-testid=portal-link-submit]')
ok('a training can be linked', await until(async () => (await a(base)).nodes.some((n) => n.kind === 'study')))
await a(`${base}/nodes`, 'POST', { kind: 'study', target_id: cards.id, parent_id: section.id })
const publish = async () => {
  const p = await a(`${base}/preview`, 'POST', { exclude: [] })
  return a(`${base}/publish`, 'POST', { exclude: [], digest: p.digest })
}
const { url } = await publish()
const path = new URL(url).pathname

const ctx = await browser.newContext({ viewport: { width: 1360, height: 900 } })
const v = await ctx.newPage()
const errors = []
v.on('pageerror', (e) => errors.push(e.message))
const title = () => v.locator('.psite-main h1').first().innerText()
const open = async (name) => { await v.locator('.psite-side').getByRole('link', { name }).click(); await until(async () => (await title()) === name) }
await v.goto(B + path)
await v.waitForSelector('.psite-head h1')

// --- Entraînement ---
await open('QCM')
ok('answers are not sent with the questions', !(await (await fetch(`${B}/api/portals/${path.split('-').pop()}/items/${(await v.url()).split('-').pop()}`)).text()).includes('Car 1'))
await v.locator('.pl-choice').first().click()
await v.locator('.pl-actions button').click()
ok('the correction and the score are shown', await until(async () => /1\/1/.test(await v.locator('.pl-score').innerText()) && (await v.locator('.pl-fix').innerText()).includes('Car 1 + 1 = 2.')))
await v.reload()
ok('the last result is remembered in this browser', await until(async () => /1 (sur|out of) 1/.test(await v.locator('.sy-note').innerText())))
await open('Fiches')
await v.locator('.cd-card').click()
await v.locator('.cd-actions button').nth(2).click()
ok('a reviewed card leaves the list', await until(async () => (await v.locator('.cd-text').innerText()).includes('Recto deux')))
await v.reload()
ok('and stays reviewed after a reload', await until(async () => (await v.locator('.cd-text').innerText()).includes('Recto deux')))
const kept = await a(`/api/study/sets/${qcm.id}/attempts`)
ok('nothing was recorded on the server', Array.isArray(kept) && kept.length === 0)

// --- Recherche ---
await v.keyboard.press('Control+k')
await v.locator('.sr-in input').fill('theoreme')
ok('search ignores accents', await until(async () => (await v.locator('.sr-list mark').innerText()) === 'théorème'))
await v.keyboard.press('Enter')
ok('and opens the document', await until(async () => (await title()) === 'Accueil'))

// --- Tuiles et menu en haut ---
const look = (await a(base)).appearance
await a(base, 'PATCH', { appearance: { ...look, home: 'tiles', menu: 'top' } })
await publish()
await v.goto(B + path)
ok('the home page shows a tile per section', await until(async () => (await v.locator('.tl-grid section').count()) === 1 && (await v.locator('.tl-grid h2').innerText()) === 'S’entraîner'))
ok('sections are at the top', await v.locator('.psite-tabs a').count() === 3)
await v.locator('.psite-tabs').getByRole('link', { name: 'S’entraîner' }).click()
ok('a section opens on its index page', await until(async () => (await title()) === 'S’entraîner' && (await v.locator('.psec').getByRole('link', { name: 'Fiches' }).count()) === 1))
ok('which has its own address', /\/s-?entrainer-[^/]+$/.test(new URL(v.url()).pathname))
await v.locator('.psec').getByRole('link', { name: 'Fiches' }).click()
ok('the index leads to the documents', await until(async () => (await title()) === 'Fiches'))
await v.setViewportSize({ width: 360, height: 740 })
await v.goto(B + path)
await v.waitForSelector('.tl h1')
ok('nothing sticks out at 360 px', await v.evaluate(() => document.querySelector('.psite-main').scrollWidth <= document.querySelector('.psite-main').clientWidth && document.documentElement.scrollWidth <= innerWidth))

// --- Retour en arrière ---
await a(`/api/workspaces/${ws}/pages/${home.id}`, 'PUT', { content: '<p>Texte récrit</p>' })
await publish()
await alice.goto(`${B}/w/${ws}/doc/${portal.id}?tab=versions`)
await alice.waitForSelector('.vs li')
ok('the versions are listed', (await alice.locator('.vs li').count()) === 3)
await alice.locator('.vs li').nth(1).getByRole('button').click()
await alice.locator('.dialog').getByRole('button', { name: /Revenir|Go back/ }).click()
ok('going back changes what visitors read', await until(async () => (await (await fetch(`${B}/api/portals/${path.split('-').pop()}/search?q=rolle`)).json()).length === 1))
await s.done()
ok('no script error for the visitor', errors.length === 0, errors.join(' | '))
