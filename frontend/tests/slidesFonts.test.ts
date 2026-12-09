// node --test frontend/tests/slidesFonts.test.ts
// Polices des diapositives (ADR 0023, issue #528) : liste, repli, cohérence avec la validation du serveur.
import test from 'node:test'
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { FONTS, FONT_CATEGORIES, fontFamilyOf, fontsUsed, slideFont } from '../app/slides/fonts.ts'

const server = createRequire(import.meta.url)('../../collaboration/slides.js') as { SLIDE_FONTS: string[]; cleanSlideFont: (v: unknown) => string | null }

test('the list is small, curated and covers sans, serif, display and mono', () => {
  assert.ok(FONTS.length >= 6 && FONTS.length <= 10)
  assert.equal(new Set(FONTS.map((f) => f.id)).size, FONTS.length)
  for (const c of FONT_CATEGORIES) assert.ok(FONTS.some((f) => f.category === c), c)
  for (const f of FONTS) {
    assert.match(f.id, /^[a-z-]+$/)
    assert.ok(f.stack.startsWith(`'${f.family}', `), f.id)
    assert.match(f.stack, /sans-serif|serif|monospace/, 'a system fallback ends every stack')
  }
})

test('the web list and the server list are the same ids in the same order', () => {
  assert.deepEqual(server.SLIDE_FONTS, FONTS.map((f) => f.id))
  for (const f of FONTS) assert.equal(server.cleanSlideFont(f.id), f.id)
})

test('an unknown or malformed font falls back to the theme font', () => {
  for (const v of [undefined, null, '', 'comic-sans', 'INTER', 'inter, evil', 3, {}, ['inter']]) {
    assert.equal(slideFont(v), undefined)
    assert.equal(fontFamilyOf(v), undefined)
  }
  assert.equal(slideFont('newsreader')?.name, 'Newsreader')
  assert.match(fontFamilyOf('plex-mono')!, /^'IBM Plex Mono', /)
})

test('fontsUsed lists each known font once and ignores the rest', () => {
  const els = [{ props: { font: 'inter' } }, { props: { font: 'inter' } }, { props: { font: 'nope' } }, { props: {} }, { props: { font: 'plex-mono' } }]
  assert.deepEqual(fontsUsed(els), ['inter', 'plex-mono'])
})
