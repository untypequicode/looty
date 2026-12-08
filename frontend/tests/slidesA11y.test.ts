// node --test frontend/tests/slidesA11y.test.ts
import test from 'node:test'
import assert from 'node:assert/strict'
import * as Y from 'yjs'
import { checkDeck, checkSlide, contrastRatio, parseColor, type A11yRule } from '../app/slides/a11yCheck.ts'
import { addElement, initDoc, listSlides, readSlide, slideIds, setSlideBackground, updateElement, type ElementSpec } from '../app/slides/model.ts'

const TOKENS: Record<string, string> = { 'var(--text)': '#111111', 'var(--bg-elevated)': '#ffffff', 'var(--pal-yellow)': '#f2c94c', 'var(--pal-blue)': '#2563eb' }
const resolve = (c: string) => TOKENS[c] ?? c

function deck() {
  const d = new Y.Doc()
  initDoc(d)
  const s = slideIds(d)[0]!
  const add = (spec: Partial<ElementSpec> & { type: ElementSpec['type'] }) => addElement(d, s, { x: 100, y: 100, w: 800, h: 100, ...spec })!
  const run = (opts = { resolve }) => checkSlide(d, readSlide(d, s)!, opts)
  const rules = (opts = { resolve }): A11yRule[] => run(opts).map((w) => w.rule)
  return { d, s, add, run, rules }
}
const title = { type: 'text' as const, y: 40, text: 'A title', props: { fontSize: 64 } }

test('colors parse hex and opaque rgb, reject transparency', () => {
  assert.deepEqual(parseColor('#fff'), [255, 255, 255])
  assert.deepEqual(parseColor('#0a0b0c'), [10, 11, 12])
  assert.deepEqual(parseColor('rgb(1, 2, 3)'), [1, 2, 3])
  assert.deepEqual(parseColor('rgba(1, 2, 3, 1)'), [1, 2, 3])
  assert.equal(parseColor('rgba(1, 2, 3, 0.5)'), null)
  assert.equal(parseColor('transparent'), null)
  assert.equal(parseColor('var(--text)'), null)
})

test('contrast ratio matches WCAG reference values', () => {
  assert.equal(Math.round(contrastRatio([0, 0, 0], [255, 255, 255])), 21)
  assert.equal(contrastRatio([255, 255, 255], [255, 255, 255]), 1)
  assert.equal(contrastRatio([119, 119, 119], [255, 255, 255]).toFixed(2), '4.48')
})

test('a clean slide has no warning', () => {
  const { add, run } = deck()
  add(title)
  add({ type: 'text', y: 300, text: 'Body text', props: { fontSize: 40 } })
  assert.deepEqual(run(), [])
})

test('noTitle: no large short text', () => {
  const { add, run } = deck()
  add({ type: 'text', text: 'Only body', props: { fontSize: 40 } })
  const w = run()
  assert.equal(w.length, 1)
  assert.equal(w[0]!.rule, 'noTitle')
  assert.equal(w[0]!.elementId, '')
})

test('noTitle: a large but long paragraph or an empty box is not a title', () => {
  const { add, rules } = deck()
  add({ type: 'text', text: Array(40).fill('word').join(' '), props: { fontSize: 64 } })
  assert.ok(rules().includes('noTitle'))
})

test('titleNotFirst: the title is read after other content', () => {
  const { add, run } = deck()
  add({ type: 'text', y: 300, text: 'Body text', props: { fontSize: 40 } })
  const t = add(title)
  const w = run().filter((x) => x.rule === 'titleNotFirst')
  assert.equal(w.length, 1)
  assert.equal(w[0]!.elementId, t)
})

test('imageAlt: missing, blank and file-name alt texts', () => {
  const { add, run } = deck()
  add(title)
  const a = add({ type: 'image', y: 300, props: { src: '/uploads/a' } })
  const b = add({ type: 'image', y: 300, x: 1000, alt: '  ', props: { src: '/uploads/b' } })
  const c = add({ type: 'image', y: 300, x: 1300, alt: 'IMG_0042.JPG', props: { src: '/uploads/c' } })
  const ok = add({ type: 'image', y: 300, x: 1500, alt: 'A red bicycle', props: { src: '/uploads/d' } })
  const ids = run().filter((x) => x.rule === 'imageAlt').map((x) => x.elementId)
  assert.deepEqual(ids.sort(), [a, b, c].sort())
  assert.ok(!ids.includes(ok))
  assert.ok(run().filter((x) => x.rule === 'imageAlt').every((x) => x.severity === 'error'))
})

test('contrast: low contrast against the slide background, resolved through tokens', () => {
  const { add, run, d, s } = deck()
  add({ ...title, props: { fontSize: 64, color: 'yellow' } })
  const light = add({ type: 'text', y: 300, text: 'Pale yellow', props: { fontSize: 40, color: 'yellow' } })
  const w = run().filter((x) => x.rule === 'contrast').find((x) => x.elementId === light)!
  assert.equal(w.elementId, light)
  assert.equal(w.params.min, 3)
  assert.ok((w.params.ratio as number) < 3)
  // sur un fond sombre, le même jaune passe
  setSlideBackground(d, s, '#101010')
  assert.ok(!run().some((x) => x.rule === 'contrast'))
})

test('contrast: large text needs 3:1, normal text 4.5:1', () => {
  // gris #767676 sur blanc : 4.54 ; #8a8a8a : 3.45
  const { add, run } = deck()
  add(title)
  const mid = add({ type: 'text', y: 300, text: 'Mid grey', props: { fontSize: 30, color: '#8a8a8a' } })
  const big = add({ type: 'text', y: 500, text: 'Mid grey', props: { fontSize: 40, color: '#8a8a8a' } })
  const ids = run().filter((x) => x.rule === 'contrast').map((x) => x.elementId)
  assert.deepEqual(ids, [mid])
  assert.ok(!ids.includes(big))
})

test('contrast: a filled shape under the text is its background', () => {
  const { add, run } = deck()
  add(title)
  add({ type: 'rect', x: 0, y: 280, w: 1920, h: 300, props: { fill: 'yellow' } })
  const t = add({ type: 'text', y: 300, text: 'Dark on yellow', props: { fontSize: 40 } })
  assert.ok(!run().some((x) => x.rule === 'contrast'))
  add({ type: 'text', y: 400, text: 'White on yellow', props: { fontSize: 40, color: '#ffffff' } })
  const w = run().filter((x) => x.rule === 'contrast')
  assert.equal(w.length, 1)
  assert.notEqual(w[0]!.elementId, t)
})

test('contrast: unresolved colors are skipped, never guessed', () => {
  const { add, rules } = deck()
  add(title)
  add({ type: 'text', y: 300, text: 'x', props: { fontSize: 40 } })
  assert.ok(!rules({ resolve: () => null }).includes('contrast'))
})

test('smallText: below the minimum readable size, per element type', () => {
  const { add, run } = deck()
  add(title)
  const small = add({ type: 'text', y: 300, text: 'tiny', props: { fontSize: 18 } })
  const edge = add({ type: 'text', y: 400, text: 'ok', props: { fontSize: 24 } })
  const w = run().filter((x) => x.rule === 'smallText')
  assert.deepEqual(w.map((x) => x.elementId), [small])
  assert.equal(w[0]!.params.size, 18)
  assert.ok(!w.some((x) => x.elementId === edge))
})

test('tooLong: a text box and a whole slide', () => {
  const { add, run } = deck()
  add(title)
  const long = add({ type: 'text', y: 300, text: Array(61).fill('mot').join(' '), props: { fontSize: 40 } })
  const w = run().filter((x) => x.rule === 'tooLong')
  assert.deepEqual(w.map((x) => x.elementId), [long])
  add({ type: 'text', y: 500, text: Array(50).fill('mot').join(' '), props: { fontSize: 40 } })
  add({ type: 'text', y: 700, text: Array(50).fill('mot').join(' '), props: { fontSize: 40 } })
  const all = run().filter((x) => x.rule === 'tooLong')
  assert.ok(all.some((x) => x.elementId === ''))
  assert.equal(all.length, 2)
})

test('readingOrder: element order differs from the visual order', () => {
  const { add, run, rules } = deck()
  add(title)
  const low = add({ type: 'text', y: 700, text: 'Bottom', props: { fontSize: 40 } })
  const high = add({ type: 'text', y: 300, text: 'Top', props: { fontSize: 40 } })
  const w = run().filter((x) => x.rule === 'readingOrder')
  assert.equal(w.length, 1)
  assert.equal(w[0]!.elementId, high)
  assert.notEqual(w[0]!.elementId, low)
  // dans l'ordre : rien
  const ok = deck()
  ok.add(title)
  ok.add({ type: 'text', y: 300, text: 'Top', props: { fontSize: 40 } })
  ok.add({ type: 'text', y: 700, text: 'Bottom', props: { fontSize: 40 } })
  assert.ok(!ok.rules().includes('readingOrder'))
  void rules
})

test('readingOrder: same row reads left to right, decorations are ignored', () => {
  const { add, rules } = deck()
  add(title)
  add({ type: 'rect', x: 0, y: 900, w: 10, h: 10 })
  add({ type: 'text', x: 100, y: 300, text: 'Left', props: { fontSize: 40 } })
  add({ type: 'text', x: 1000, y: 310, text: 'Right', props: { fontSize: 40 } })
  assert.ok(!rules().includes('readingOrder'))
})

test('emptyText: a text box without text', () => {
  const { add, run } = deck()
  add(title)
  const e = add({ type: 'text', y: 300, text: '', props: { fontSize: 40 } })
  const w = run().filter((x) => x.rule === 'emptyText')
  assert.deepEqual(w.map((x) => x.elementId), [e])
})

test('warnings carry the slide id and fix text edits remove them; checkDeck covers every slide', () => {
  const { d, s, add } = deck()
  add(title)
  const img = add({ type: 'image', y: 300, props: { src: '/uploads/a' } })
  const slides = listSlides(d)
  const w = checkDeck(d, slides, { resolve })
  assert.equal(w.length, 1)
  assert.equal(w[0]!.slideId, s)
  assert.equal(w[0]!.elementId, img)
  updateElement(d, s, img, { alt: 'A diagram of the water cycle' })
  assert.deepEqual(checkDeck(d, listSlides(d), { resolve }), [])
})
