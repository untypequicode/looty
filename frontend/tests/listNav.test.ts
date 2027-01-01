import { test } from 'node:test'
import assert from 'node:assert/strict'
import { nextRow } from '../app/utils/listNav.ts'

const IDS = ['a', 'b', 'c']

test('the first key press reaches the first row, in either direction', () => {
  assert.equal(nextRow(IDS, null, 1), 0)
  assert.equal(nextRow(IDS, null, -1), 0)
  assert.equal(nextRow([], null, 1), null)
})

test('moves stop at both ends', () => {
  assert.equal(nextRow(IDS, { id: 'a', index: 0 }, 1), 1)
  assert.equal(nextRow(IDS, { id: 'c', index: 2 }, 1), 2)
  assert.equal(nextRow(IDS, { id: 'a', index: 0 }, -1), 0)
})

test('the rank follows the row when the list is sorted again', () => {
  assert.equal(nextRow(IDS, { id: 'c', index: 0 }, -1), 1)
})

test('a row that left the list is replaced by the one that took its place', () => {
  assert.equal(nextRow(IDS, { id: 'gone', index: 1 }, 1), 1)
  assert.equal(nextRow(IDS, { id: 'gone', index: 1 }, -1), 0)
  assert.equal(nextRow(IDS, { id: 'gone', index: 3 }, 1), 2)
  assert.equal(nextRow(IDS, { id: 'gone', index: 0 }, -1), 0)
})
