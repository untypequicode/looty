// node --test frontend/tests/slidesReloadGuard.test.ts
import test from 'node:test'
import assert from 'node:assert/strict'
import { shouldReloadOnce } from '../app/slides/reloadGuard.ts'

const mem = () => { const m = new Map<string, string>(); return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) } }

test('reloads once per deck', () => {
  const s = mem()
  assert.equal(shouldReloadOnce(s, 'a'), true)
  assert.equal(shouldReloadOnce(s, 'a'), false)
  assert.equal(shouldReloadOnce(s, 'b'), true)
})
test('no storage means no reload', () => assert.equal(shouldReloadOnce(null, 'a'), false))
