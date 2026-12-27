import test from 'node:test'
import assert from 'node:assert/strict'
import { addResult, nextReview, readProgress } from '../app/utils/studyLocal.ts'

test('the browser applies the same spaced repetition as the server', () => {
  // Mêmes attentes que `spaced_repetition_moves_the_due_date` (backend/src/study.rs).
  const now = Date.UTC(2026, 0, 1)
  const a = nextReview(undefined, 'good', now)
  assert.deepEqual([a.ease, a.interval_days], [2.5, 1])
  assert.equal(nextReview(a, 'good', now).interval_days, 3)
  const again = nextReview({ ease: 2.5, interval_days: 6 }, 'again', now)
  assert.equal(again.interval_days, 0)
  assert.equal(Date.parse(again.due_at) - now, 600_000)
  assert.deepEqual([nextReview({ ease: 3.45, interval_days: 1 }, 'easy', now).ease, nextReview({ ease: 1.35, interval_days: 5 }, 'hard', now).ease], [3.5, 1.3])
})

test('damaged or missing progress starts over instead of failing', () => {
  for (const raw of [null, '', 'x', 'null', '[]', '{"cards":{"a":null,"b":{"ease":"x"}},"results":[null,{"score":1}]}']) assert.deepEqual(readProgress(raw), { cards: {}, results: [] })
  const ok = { cards: { a: { ease: 2.5, interval_days: 1, due_at: '2026-01-02T00:00:00.000Z' } }, results: [{ at: 'x', score: 1, max: 2 }] }
  assert.deepEqual(readProgress(JSON.stringify(ok)), ok)
})

test('only the latest results are kept', () => {
  let p = readProgress(null)
  for (let i = 0; i < 30; i++) p = addResult(p, { at: '', score: i, max: 30 })
  assert.deepEqual([p.results.length, p.results[0]!.score], [20, 29])
})
