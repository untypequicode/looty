// node --test frontend/tests/slidesKeyboard.test.ts
// Raccourcis clavier de l'éditeur de diapositives (issue #495) : décisions pures.
import test from 'node:test'
import assert from 'node:assert/strict'
import { keyAction, nextElementId, nudgeOf } from '../app/slides/keyboard.ts'

test('z-order shortcuts', () => {
  assert.deepEqual(keyAction({ key: ']', ctrlKey: true }), { kind: 'z', move: 'forward' })
  assert.deepEqual(keyAction({ key: '[', ctrlKey: true }), { kind: 'z', move: 'backward' })
  assert.deepEqual(keyAction({ key: '}', ctrlKey: true, shiftKey: true }), { kind: 'z', move: 'front' })
  assert.deepEqual(keyAction({ key: '{', metaKey: true, shiftKey: true }), { kind: 'z', move: 'back' })
  assert.deepEqual(keyAction({ key: '$', code: 'BracketRight', ctrlKey: true }), { kind: 'z', move: 'forward' })
  assert.equal(keyAction({ key: ']' }), null)
})

test('align shortcuts', () => {
  assert.deepEqual(keyAction({ key: 'ArrowLeft', altKey: true, shiftKey: true }), { kind: 'align', mode: 'left' })
  assert.deepEqual(keyAction({ key: 'ArrowRight', altKey: true, shiftKey: true }), { kind: 'align', mode: 'right' })
  assert.deepEqual(keyAction({ key: 'ArrowUp', altKey: true, shiftKey: true }), { kind: 'align', mode: 'top' })
  assert.deepEqual(keyAction({ key: 'ArrowDown', altKey: true, shiftKey: true }), { kind: 'align', mode: 'bottom' })
  assert.deepEqual(keyAction({ key: 'H', code: 'KeyH', altKey: true, shiftKey: true }), { kind: 'align', mode: 'center' })
  assert.deepEqual(keyAction({ key: 'V', code: 'KeyV', altKey: true, shiftKey: true }), { kind: 'align', mode: 'middle' })
  // Alt + flèche seul est réservé aux miniatures du rail (déplacer la diapositive).
  assert.equal(keyAction({ key: 'ArrowUp', altKey: true }), null)
  assert.equal(keyAction({ key: 'ArrowUp', shiftKey: true }), null)
})

test('nudge is 1 unit, 10 with Shift', () => {
  assert.deepEqual(nudgeOf('ArrowLeft', false), { dx: -1, dy: 0 })
  assert.deepEqual(nudgeOf('ArrowRight', true), { dx: 10, dy: 0 })
  assert.deepEqual(nudgeOf('ArrowUp', false), { dx: 0, dy: -1 })
  assert.deepEqual(nudgeOf('ArrowDown', true), { dx: 0, dy: 10 })
  assert.equal(nudgeOf('a', false), null)
})

test('Tab walks the elements in stacking order and leaves at both ends', () => {
  const els = [{ id: 'a', groupId: '' }, { id: 'b', groupId: '' }, { id: 'c', groupId: '' }]
  assert.equal(nextElementId(els, null, 1), 'a')
  assert.equal(nextElementId(els, null, -1), null)
  assert.equal(nextElementId(els, 'a', 1), 'b')
  assert.equal(nextElementId(els, 'b', -1), 'a')
  assert.equal(nextElementId(els, 'c', 1), null)
  assert.equal(nextElementId(els, 'a', -1), null)
  assert.equal(nextElementId([], null, 1), null)
  assert.equal(nextElementId(els, 'gone', 1), 'a')
})

test('Tab skips the other members of the current group', () => {
  const els = [{ id: 'a', groupId: '' }, { id: 'b', groupId: 'g' }, { id: 'c', groupId: 'g' }, { id: 'd', groupId: 'g' }, { id: 'e', groupId: '' }]
  assert.equal(nextElementId(els, 'a', 1), 'b')
  assert.equal(nextElementId(els, 'b', 1), 'e')
  assert.equal(nextElementId(els, 'd', -1), 'a')
  assert.equal(nextElementId(els, 'e', -1), 'd')
})
