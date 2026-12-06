// node --test frontend/tests/appearance.test.ts
import test from 'node:test'
import assert from 'node:assert/strict'
import { resolveAppearance, ACCENTS, THEMES } from '../app/utils/appearance.ts'

test('without any choice the built-in look is used', () => {
  assert.deepEqual(resolveAppearance(), { theme: 'nocturne', accent: 'indigo' })
})

test('the closest level wins: person, then workspace, then instance', () => {
  const instance = { theme: 'graphite', accent: 'vert' }
  assert.deepEqual(resolveAppearance(null, null, instance), { theme: 'graphite', accent: 'vert' })
  assert.deepEqual(resolveAppearance(null, { theme: 'nocturne', accent: 'orange' }, instance), { theme: 'nocturne', accent: 'orange' })
  assert.deepEqual(resolveAppearance({ accent: 'theme' }, { theme: 'nocturne', accent: 'orange' }, instance), { theme: 'nocturne', accent: 'theme' })
})

test('unknown values and themes not shipped yet are skipped', () => {
  assert.deepEqual(resolveAppearance({ theme: 'linear', accent: '#ff0000' }, { theme: 'riso' }, { theme: 'graphite' }), { theme: 'graphite', accent: 'indigo' })
})

test('the lists match the server identifiers', () => {
  assert.equal(THEMES.length, 10)
  assert.deepEqual([...ACCENTS], ['theme', 'indigo', 'orange', 'bleu', 'vert', 'jaune', 'noir'])
})
