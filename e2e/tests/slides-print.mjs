// Présentations : impression fidèle, une diapositive par page, notes en option (issue #534).
// Le média « print » est émulé : on vérifie la mise en page et le PDF produit par Chromium.
import { B, WS, ok, launch, login, api as call } from '../lib/index.mjs'

const settle = async (fn, tries = 60) => {
  for (let i = 0; i < tries; i++) {
    if (await fn()) return true
    await new Promise((r) => setTimeout(r, 150))
  }
  return false
}
const pdfPages = (buf) => (buf.toString('latin1').match(/\/Type\s*\/Page[^s]/g) || []).length

const alice = await launch(1500, 950)
await login(alice.page)
const p = alice.page
const deck = await call(p, `/api/workspaces/${WS}/pages`, 'POST', { title: 'Impression', default_view: 'slides' })
await p.goto(`${B}/w/${WS}/doc/${deck.id}`, { waitUntil: 'networkidle' })
await p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ }).first().click().catch(() => {})
await p.waitForSelector('.deck .rail-item', { timeout: 20000 })

// Trois diapositives : un rectangle sur chacune, des notes sur la première.
for (let i = 0; i < 3; i++) {
  await p.locator('.bar .tb').nth(1).click()
  await p.waitForSelector('.frame .sv-el[data-type="rect"]')
  if (i < 2) {
    await p.locator('.rail-head .primary').click()
    await settle(async () => (await p.locator('.rail-item').count()) === i + 2)
  }
}
await p.locator('.rail-item .thumb').first().click()
await p.locator('.pp textarea').fill('Dire bonjour\nPuis présenter le plan')
await p.locator('.pp textarea').blur()
await p.waitForTimeout(600)

// Le dialogue d'impression n'existe pas en headless : window.print() est compté.
await p.evaluate(() => { window.__prints = 0; window.print = () => { window.__prints++ } })
const menu = p.locator('[data-export-menu]')
const layout = () => p.evaluate(() => {
  const pages = [...document.querySelectorAll('.pp-root .pp-page')].map((e) => { const r = e.getBoundingClientRect(); return { w: Math.round(r.width), h: Math.round(r.height) } })
  const stage = document.querySelector('.pp-root .sv-stage')
  return { pages, notes: document.querySelectorAll('.pp-root .pp-notes').length, scale: stage ? stage.getBoundingClientRect().width / stage.offsetWidth : 0, bodyNotes: document.querySelector('.pp-root')?.textContent ?? '' }
})

// Sans notes : 3 pages 1280 x 720 (16:9), échelle exacte.
await p.getByRole('button', { name: /^(Print|Imprimer)$/ }).click()
ok('impression : window.print appelé', await settle(async () => (await p.evaluate(() => window.__prints)) === 1))
await p.emulateMedia({ media: 'print' })
let l = await layout()
ok('sans notes : 3 pages', l.pages.length === 3, JSON.stringify(l.pages))
ok('sans notes : chaque page 1280 x 720', l.pages.every((x) => x.w === 1280 && x.h === 720))
ok('sans notes : échelle exacte (1280 / 1920)', Math.abs(l.scale - 1280 / 1920) < 0.002, String(l.scale))
ok('sans notes : aucune zone de notes', l.notes === 0)
let pdf = await p.pdf({ preferCSSPageSize: true, printBackground: true })
ok('sans notes : le PDF a 3 pages', pdfPages(pdf) === 3, String(pdfPages(pdf)))
await p.emulateMedia({ media: 'screen' })
await p.evaluate(() => window.dispatchEvent(new Event('afterprint')))
ok('impression terminée : version imprimable retirée', await settle(async () => (await p.locator('.pp-root').count()) === 0))

// Avec notes : une page par diapositive, les notes sous la diapositive.
await menu.click()
await p.getByRole('menuitem', { name: /with speaker notes|avec les notes/ }).click()
ok('avec notes : window.print appelé', await settle(async () => (await p.evaluate(() => window.__prints)) === 2))
await p.emulateMedia({ media: 'print' })
l = await layout()
ok('avec notes : 3 pages, une zone de notes chacune', l.pages.length === 3 && l.notes === 3, JSON.stringify(l.pages))
ok('avec notes : pages plus hautes, même largeur', l.pages.every((x) => x.w === 1280 && x.h > 720))
ok('avec notes : texte des notes imprimé', l.bodyNotes.includes('Dire bonjour') && l.bodyNotes.includes('Puis présenter le plan'))
pdf = await p.pdf({ preferCSSPageSize: true, printBackground: true })
ok('avec notes : le PDF a 3 pages', pdfPages(pdf) === 3, String(pdfPages(pdf)))
await p.emulateMedia({ media: 'screen' })

ok('aucune erreur page', !alice.errors.length, alice.errors.join(' | '))
await alice.browser.close()
