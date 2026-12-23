import { test } from 'node:test'
import assert from 'node:assert/strict'
import { doneFor, awaitedOn, togglesOnlyMine } from '../app/utils/taskState.ts'

const task = (o: Record<string, unknown> = {}) => ({ id: 't', is_completed: false, is_per_person: false, assignees: [], validations: [], wont_do: [], ...o }) as any
const sub = (o: Record<string, unknown> = {}) => task({ is_per_person: true, assignees: ['a', 'b'], ...o })

test('a per-person subtask is done for me as soon as I validated it', () => {
  assert.equal(doneFor(sub({ validations: ['a'] }), 'a'), true)
  assert.equal(doneFor(sub({ validations: ['a'] }), 'b'), false)
  assert.equal(doneFor(sub({ validations: ['a'], wont_do: ['a'] }), 'a'), false)
  assert.equal(doneFor(sub({ is_completed: true }), 'b'), true)
  assert.equal(doneFor(sub({ validations: ['a'] }), undefined), false)
})

test('awaited people are those who did not answer on open per-person subtasks', () => {
  assert.deepEqual(awaitedOn([sub({ validations: ['a'] }), sub({ assignees: ['c'], validations: [] }), sub({ is_completed: true })]), ['b', 'c'])
})

test('the parent is validated for me only when my parts are done and others are awaited', () => {
  const mine = sub({ validations: ['a'] })
  assert.equal(togglesOnlyMine(task(), [mine], 'a'), true)
  assert.equal(togglesOnlyMine(task(), [mine], 'b'), false)
  assert.equal(togglesOnlyMine(task(), [mine, sub()], 'a'), false)
  assert.equal(togglesOnlyMine(task(), [mine, task()], 'a'), false, 'an open shared subtask blocks')
  assert.equal(togglesOnlyMine(task(), [sub({ is_completed: true })], 'a'), false, 'nothing awaited: done for everyone')
  assert.equal(togglesOnlyMine(task({ validations: ['a'] }), [sub()], 'a'), true, 'undo my validation')
})
