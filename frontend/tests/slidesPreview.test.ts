// node --test frontend/tests/slidesPreview.test.ts
// Aperçu de la première diapositive dans les listes (ADR 0023, issue #549) : quand le régénérer, comment l'afficher.
import test from 'node:test'
import assert from 'node:assert/strict'
import * as Y from 'yjs'
import { PREVIEW_MAX, firstSlideSignature, fitPreview, hasContent, previewDue, previewSrc } from '../app/slides/preview.ts'
import { INITIAL_SLIDE_ID, addElement, createSlide, initDoc, textOf, updateElement } from '../app/slides/model.ts'

const S = INITIAL_SLIDE_ID
const box = { x: 100, y: 100, w: 400, h: 200 }

function deck() {
  const d = new Y.Doc()
  initDoc(d)
  return d
}

test('a presentation without slide has no signature and nothing to preview', () => {
  const d = new Y.Doc()
  assert.equal(firstSlideSignature(d), '')
  assert.equal(previewDue('', null), false)
  assert.equal(hasContent(d), false)
})

test('an empty first slide has nothing to show', () => {
  assert.equal(hasContent(deck()), false)
})

test('editing the first slide changes the signature, so the preview is regenerated', () => {
  const d = deck()
  const before = firstSlideSignature(d)
  const id = addElement(d, S, { type: 'rect', ...box, props: { fill: 'indigo' } })!
  assert.equal(hasContent(d), true)
  const added = firstSlideSignature(d)
  assert.notEqual(added, before)
  assert.equal(previewDue(added, before), true)
  updateElement(d, S, id, { x: 300 })
  const moved = firstSlideSignature(d)
  assert.notEqual(moved, added)
  assert.equal(previewDue(moved, added), true)
})

test('text typed in the first slide is part of the signature', () => {
  const d = deck()
  const id = addElement(d, S, { type: 'text', ...box, text: 'Hello', props: { fontSize: 48 } })!
  const a = firstSlideSignature(d)
  const frag = textOf(d, S, id)!
  const p = frag.get(0) as Y.XmlElement
  ;(p.get(0) as Y.XmlText).insert(0, 'Oh, ')
  assert.notEqual(firstSlideSignature(d), a)
})

test('changes on other slides leave the preview alone', () => {
  const d = deck()
  addElement(d, S, { type: 'rect', ...box, props: { fill: 'teal' } })
  const sig = firstSlideSignature(d)
  const second = createSlide(d)!
  addElement(d, second, { type: 'ellipse', ...box, props: { fill: 'red' } })
  assert.equal(firstSlideSignature(d), sig)
  assert.equal(previewDue(firstSlideSignature(d), sig), false)
})

test('a signature that is already saved is not regenerated, an unknown one is', () => {
  assert.equal(previewDue('{"a":1}', '{"a":1}'), false)
  assert.equal(previewDue('{"a":1}', null), true)
  assert.equal(previewDue('{"a":2}', '{"a":1}'), true)
})

test('the preview keeps the first variant that fits and gives up when none does', () => {
  const big = 'x'.repeat(PREVIEW_MAX + 1)
  assert.equal(fitPreview(['<svg/>', big]), '<svg/>')
  assert.equal(fitPreview([big, '<svg>small</svg>']), '<svg>small</svg>')
  assert.equal(fitPreview([big]), '')
  assert.equal(fitPreview([]), '')
})

test('the preview is shown as an image URL, nothing when missing', () => {
  assert.equal(previewSrc(null), '')
  assert.equal(previewSrc(undefined), '')
  assert.equal(previewSrc(''), '')
  const src = previewSrc('<svg xmlns="http://www.w3.org/2000/svg"></svg>')
  assert.ok(src.startsWith('data:image/svg+xml;charset=utf-8,'))
  assert.ok(!src.includes('<'))
})
