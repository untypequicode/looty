// node --test frontend/tests/taskWontDo.test.ts
import test from 'node:test'
import assert from 'node:assert/strict'
import { isMyWontDo, sortTasks, TASK_SORT_KEYS, type TaskSortNames } from '../app/utils/taskSort.ts'

const mk = (id: string, position: number, over: Record<string, unknown> = {}) =>
  ({ id, title: id, position, is_per_person: true, wont_do: [], validations: [], assignees: [], labels: [], ...over }) as any

const names: TaskSortNames = { member: () => undefined, group: () => undefined, me: 'me' }

test('isMyWontDo : seulement mon refus, sur une tâche à validation par personne', () => {
  assert.equal(isMyWontDo(mk('a', 1, { wont_do: ['me'] }), 'me'), true)
  assert.equal(isMyWontDo(mk('a', 1, { wont_do: ['other'] }), 'me'), false)
  assert.equal(isMyWontDo(mk('a', 1, { wont_do: ['me'], is_per_person: false }), 'me'), false)
  assert.equal(isMyWontDo(mk('a', 1, { wont_do: undefined }), 'me'), false)
  assert.equal(isMyWontDo(mk('a', 1, { wont_do: ['me'] }), undefined), false)
})

test('tri « wontdo » : mes refus d’abord, ordre manuel conservé dans chaque groupe', () => {
  const tasks = [mk('a', 1), mk('b', 2, { wont_do: ['me'] }), mk('c', 3, { wont_do: ['other'] }), mk('d', 4, { wont_do: ['me'] })]
  assert.deepEqual(sortTasks(tasks, 'wontdo', 'asc', names).map((t) => t.id), ['b', 'd', 'a', 'c'])
  assert.deepEqual(sortTasks(tasks, 'wontdo', 'desc', names).map((t) => t.id), ['a', 'c', 'b', 'd'])
})

test('tri « wontdo » : sans personne connectée, rien ne bouge', () => {
  const tasks = [mk('a', 1), mk('b', 2, { wont_do: ['me'] })]
  assert.deepEqual(sortTasks(tasks, 'wontdo', 'asc', { ...names, me: undefined }).map((t) => t.id), ['a', 'b'])
})

test('la clé de tri est proposée', () => {
  assert.ok(TASK_SORT_KEYS.includes('wontdo'))
})
