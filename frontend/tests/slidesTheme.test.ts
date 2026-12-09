// node --test frontend/tests/slidesTheme.test.ts
import test from 'node:test'
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import * as Y from 'yjs'
import { contrastRatio, parseColor } from '../app/slides/a11yCheck.ts'
import { PALETTE_KEYS } from '../app/slides/render.ts'
import { addElement, createUndo, initDoc, listSlides, restoreFrom, slideIds } from '../app/slides/model.ts'
import { DEFAULT_MODE, DEFAULT_THEME, THEMES, THEME_IDS, normalizeThemeId, normalizeThemeMode, readTheme, setTheme, themeOf, themeRadius, themeVars } from '../app/slides/theme.ts'

const rgb = (c: string) => parseColor(c)!
const fresh = () => { const d = new Y.Doc(); initDoc(d); return d }

test('there are about six built-in themes with unique ids and a 11-colour palette in both variants', () => {
  assert.ok(THEMES.length >= 6)
  assert.equal(new Set(THEME_IDS).size, THEMES.length)
  for (const t of THEMES) for (const m of ['light', 'dark'] as const) assert.equal(t[m].pal.length, PALETTE_KEYS.length, `${t.id} ${m}`)
})

test('every theme keeps text at 4.5:1 or more on its backgrounds, in light and dark', () => {
  for (const t of THEMES) {
    for (const m of ['light', 'dark'] as const) {
      const v = t[m]
      const at = (name: string, fg: string, bg: string, min = 4.5) => {
        const r = contrastRatio(rgb(fg), rgb(bg))
        assert.ok(r >= min, `${t.id}/${m}: ${name} ${fg} on ${bg} is ${r.toFixed(2)}:1 (< ${min})`)
      }
      for (const bg of [v.bg, v.surface]) {
        at('text', v.text, bg)
        at('text2', v.text2, bg)
        at('accentText', v.accentText, bg)
        PALETTE_KEYS.forEach((k, i) => at(`pal-${k}`, v.pal[i]!, bg))
      }
      at('onAccent', v.onAccent, v.accent)
      // L'arrière-plan et la surface restent distincts, mais proches : pas de bande de couleur criarde.
      assert.ok(contrastRatio(rgb(v.bg), rgb(v.surface)) < 1.6, `${t.id}/${m}: surface too far from bg`)
    }
  }
})

test('the collaboration server knows the same theme ids as the interface', () => {
  const server = createRequire(import.meta.url)('../../collaboration/slides.js')
  assert.deepEqual([...server.THEME_IDS], [...THEME_IDS])
})

test('light and dark variants are really different', () => {
  for (const t of THEMES) assert.ok(contrastRatio(rgb(t.light.bg), rgb(t.dark.bg)) > 8, t.id)
})

test('unknown ids and modes fall back to the default', () => {
  assert.equal(normalizeThemeId('nope'), DEFAULT_THEME)
  assert.equal(normalizeThemeId(42), DEFAULT_THEME)
  assert.equal(normalizeThemeId('sumi'), 'sumi')
  assert.equal(normalizeThemeMode('sepia'), DEFAULT_MODE)
  assert.equal(normalizeThemeMode('dark'), 'dark')
  assert.equal(themeOf('???').id, DEFAULT_THEME)
})

test('a new deck has the default theme; setting and reading round-trips; unknown values are refused', () => {
  const d = fresh()
  assert.deepEqual(readTheme(d), { id: DEFAULT_THEME, mode: DEFAULT_MODE })
  setTheme(d, { id: 'riso', mode: 'dark' })
  assert.deepEqual(readTheme(d), { id: 'riso', mode: 'dark' })
  setTheme(d, { id: 'bogus' as string, mode: 'sepia' as 'dark' })
  assert.deepEqual(readTheme(d), { id: 'riso', mode: 'dark' })
  d.getMap('meta').set('theme', 'written-by-a-newer-version')
  assert.equal(readTheme(d).id, DEFAULT_THEME)
})

test('changing the theme is one undoable step that leaves the slides untouched', () => {
  const d = fresh()
  const s = slideIds(d)[0]!
  addElement(d, s, { type: 'rect', x: 0, y: 0, w: 100, h: 100, props: { fill: 'blue' } })
  const before = JSON.stringify(listSlides(d))
  const u = createUndo(d)
  setTheme(d, { id: 'sumi' })
  assert.equal(JSON.stringify(listSlides(d)), before)
  u.undo()
  assert.equal(readTheme(d).id, DEFAULT_THEME)
})

test('two people changing the theme and the variant at once both win', () => {
  const a = fresh()
  const b = new Y.Doc()
  Y.applyUpdate(b, Y.encodeStateAsUpdate(a))
  setTheme(a, { id: 'edition' })
  setTheme(b, { mode: 'dark' })
  Y.applyUpdate(a, Y.encodeStateAsUpdate(b))
  Y.applyUpdate(b, Y.encodeStateAsUpdate(a))
  assert.deepEqual(readTheme(a), { id: 'edition', mode: 'dark' })
  assert.deepEqual(readTheme(b), readTheme(a))
})

test('restoring a version brings its theme back', () => {
  const d = fresh()
  setTheme(d, { id: 'grille', mode: 'dark' })
  const snap = new Y.Doc()
  Y.applyUpdate(snap, Y.encodeStateAsUpdate(d))
  setTheme(d, { id: 'sumi', mode: 'light' })
  restoreFrom(d, snap)
  assert.deepEqual(readTheme(d), { id: 'grille', mode: 'dark' })
})

test('theme variables redefine text, background, fonts, shapes and the whole palette, from the deck theme only', () => {
  const v = themeVars('edition', 'dark')
  const t = themeOf('edition')
  assert.equal(v['--text'], t.dark.text)
  assert.equal(v['--bg-elevated'], t.dark.bg)
  assert.equal(v['--font-display'], t.fontDisplay)
  assert.equal(v['--slide-radius'], String(t.radius))
  for (const [i, k] of PALETTE_KEYS.entries()) assert.equal(v[`--pal-${k}`], t.dark.pal[i])
  // Même résultat quel que soit l'environnement : aucune lecture du thème de l'application.
  assert.deepEqual(themeVars('edition', 'dark'), v)
  assert.notEqual(themeVars('edition', 'light')['--bg-elevated'], v['--bg-elevated'])
  assert.equal(themeVars('nope', 'nope')['--text'], themeOf(DEFAULT_THEME)[DEFAULT_MODE].text)
})

test('a deck without a stored theme follows the app: no theme variables and square rectangles; restoring never invents one', () => {
  const old = new Y.Doc()
  old.transact(() => { const m = old.getMap('meta'); m.set('schema', 1); m.set('width', 1920); m.set('height', 1080) })
  assert.equal(readTheme(old).id, null)
  assert.deepEqual(themeVars(readTheme(old).id, readTheme(old).mode), {})
  assert.equal(themeRadius(null), 0)
  assert.equal(themeRadius('looty'), 8)
  assert.equal(old.getMap('meta').has('theme'), false)
  initDoc(old) // déjà initialisé : n'ajoute pas de thème
  assert.equal(old.getMap('meta').has('theme'), false)
  const snap = new Y.Doc()
  Y.applyUpdate(snap, Y.encodeStateAsUpdate(old))
  restoreFrom(old, snap)
  assert.equal(readTheme(old).id, null)
  // On peut choisir un thème, puis revenir à « suivre l'application ».
  setTheme(old, { id: 'riso' })
  assert.equal(readTheme(old).id, 'riso')
  setTheme(old, { id: null })
  assert.equal(readTheme(old).id, null)
})

test('a new deck stores the default theme', () => {
  const d = fresh()
  assert.equal(d.getMap('meta').get('theme'), DEFAULT_THEME)
  assert.equal(d.getMap('meta').get('themeMode'), DEFAULT_MODE)
})
