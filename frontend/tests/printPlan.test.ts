// node --test frontend/tests/printPlan.test.ts
import test from 'node:test'
import assert from 'node:assert/strict'
import { NOTES_H, NOTES_LINES, NOTES_LINE_CHARS, pageCss, printHeight, printPlan, splitNotes, textWidth } from '../app/slides/printPlan.ts'

const deck = [{ id: 'a', notes: 'one' }, { id: 'b', notes: '' }, { id: 'c', notes: 'three\nlines' }]

test('without notes: exactly one page per slide, in order', () => {
  const p = printPlan(deck, false)
  assert.deepEqual(p.map((x) => x.slideId), ['a', 'b', 'c'])
  assert.ok(p.every((x) => x.notes === '' && x.parts === 1))
})

test('with notes: one page per slide when notes are short, empty notes included', () => {
  const p = printPlan(deck, true)
  assert.equal(p.length, 3)
  assert.deepEqual(p.map((x) => x.notes), ['one', '', 'three\nlines'])
})

test('long notes continue on extra pages, nothing is lost', () => {
  const long = Array.from({ length: 40 }, (_, i) => `line ${i}`).join('\n')
  const p = printPlan([{ id: 'x', notes: long }], true)
  assert.ok(p.length > 1)
  assert.deepEqual(p.map((x) => x.part), p.map((_, i) => i + 1))
  assert.ok(p.every((x) => x.parts === p.length && x.index === 0))
  assert.equal(p.map((x) => x.notes).join('\n'), long)
})

test('a single huge paragraph is cut at spaces and fits each page', () => {
  const para = Array.from({ length: 1500 }, (_, i) => `w${i}`).join(' ')
  const chunks = splitNotes(para)
  assert.ok(chunks.length > 1)
  assert.ok(chunks.every((c) => c.length <= NOTES_LINES * NOTES_LINE_CHARS))
  assert.equal(chunks.join(' '), para)
})

test('page css: 16:9 exact, taller with notes', () => {
  assert.equal(printHeight({ w: 1920, h: 1080 }), 720)
  assert.match(pageCss({ w: 1920, h: 1080 }, false), /size: 1280px 720px; margin: 0/)
  assert.match(pageCss({ w: 1920, h: 1080 }, true), new RegExp(`size: 1280px ${720 + NOTES_H}px`))
})
test('wide glyphs count as two columns', () => {
  assert.equal(textWidth('abc'), 3)
  assert.equal(textWidth('日本語'), 6)
  assert.equal(textWidth('Ａ'), 2)
  assert.equal(textWidth('😀'), 2)
})

test('CJK notes split earlier than ASCII notes of the same length', () => {
  const n = NOTES_LINES * NOTES_LINE_CHARS // columns per page
  const ascii = 'a'.repeat(n)
  assert.equal(splitNotes(ascii).length, 1)
  const cjk = '日'.repeat(n) // 2n columns
  const chunks = splitNotes(cjk)
  assert.equal(chunks.length, 2)
  assert.equal(chunks.join(''), cjk)
  for (const c of chunks) assert.ok(textWidth(c) <= n)
})

test('paragraphs of wide glyphs fill fewer lines per page', () => {
  const para = '😀'.repeat(NOTES_LINE_CHARS / 2 * 8) // 8 lines each
  const chunks = splitNotes(`${para}\n${para}`)
  assert.equal(chunks.length, 2)
})
