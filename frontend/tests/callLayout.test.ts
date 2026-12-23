import { test } from 'node:test'
import assert from 'node:assert/strict'
import { bestGrid, callDuration, featured, moveCorner, nearestCorner } from '../app/utils/callLayout.ts'

test('tiles fill the space and never overflow it', () => {
  for (const n of [1, 2, 3, 4, 6, 9, 12]) for (const [w, h] of [[1200, 700], [390, 640], [800, 300]] as const) {
    const g = bestGrid(n, w, h)
    const rows = Math.ceil(n / g.cols)
    assert.ok(g.width > 0 && g.cols * g.width + (g.cols - 1) * 12 <= w && rows * g.height + (rows - 1) * 12 <= h, `${n} in ${w}x${h}: ${JSON.stringify(g)}`)
  }
  assert.equal(bestGrid(4, 1200, 700).cols, 2)
  assert.equal(bestGrid(2, 1200, 500).cols, 2)
  assert.equal(bestGrid(2, 390, 640).cols, 1)
})

test('the thumbnail snaps to a corner and follows the arrow keys', () => {
  assert.equal(nearestCorner(100, 100, 1000, 800), 'tl')
  assert.equal(nearestCorner(900, 700, 1000, 800), 'br')
  assert.equal(moveCorner('br', 'ArrowLeft'), 'bl')
  assert.equal(moveCorner('bl', 'ArrowUp'), 'tl')
  assert.equal(moveCorner('tl', 'Enter'), 'tl')
})

test('duration', () => {
  assert.equal(callDuration(0), '0:00')
  assert.equal(callDuration(247_000), '4:07')
  assert.equal(callDuration(3_847_000), '1:04:07')
})

test('the thumbnail shows a shared screen first, then whoever spoke last', () => {
  const p = (id: string, o = {}) => ({ id, speaking: false, cam: false, share: false, ...o })
  assert.equal(featured([p('a'), p('b', { share: true })], 'a'), 'b')
  assert.equal(featured([p('a'), p('b')], 'b'), 'b')
  assert.equal(featured([p('a'), p('b', { cam: true })], 'gone'), 'b')
  assert.equal(featured([p('a')], ''), 'a')
  assert.equal(featured([], ''), '')
})
