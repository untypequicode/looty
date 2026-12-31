import test from 'node:test'
import assert from 'node:assert/strict'
import { fromLists, inBar, place, presetPrefs } from '../app/utils/sidebarLayout.ts'

test('a link left alone in Tools joins the bar once its default changes', () => {
  const saved = fromLists(['home'], ['mail'], (k) => k === 'home', {})
  assert.equal(inBar('mail', false, saved), false)
  assert.equal(inBar('mail', true, saved), true)
})

test('a link the person removed stays out, even after its default changed', () => {
  const removed = place({}, 'mail', false, true)
  assert.equal(inBar('mail', true, removed), false)
  assert.equal(inBar('mail', true, fromLists(['home'], ['mail'], () => false, removed)), false)
})

test('pinning then removing leaves no trace of the pin', () => {
  const pinned = place({}, 'drive', true, false)
  assert.equal(inBar('drive', false, pinned), true)
  assert.deepEqual(place(pinned, 'drive', false, false), { hidden: ['drive'], shown: [] })
})

test('usages add up', () => {
  const p = presetPrefs(['notes', 'projects'], [])
  for (const k of ['docs', 'announcements']) assert.equal(inBar(k, false, p), true, k)
  for (const k of ['myTasks', 'calendar', 'home']) assert.equal(inBar(k, true, p), true, k)
  assert.equal(inBar('calendar', true, presetPrefs(['notes'], [])), false)
  assert.equal(inBar('graph', false, presetPrefs(['all', 'notes'], ['graph'])), true)
  assert.deepEqual(presetPrefs([], ['graph']), {})
})
