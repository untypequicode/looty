import test from 'node:test'
import assert from 'node:assert/strict'
import { appFiles, correctOffline, encodePath } from '../app/utils/portalOffline.ts'

test('une correction hors ligne suit les règles du serveur', () => {
  const expected = [
    { item_id: 'a', correct: null, answer: { choice: 'x' }, explanation: 'e' },
    { item_id: 'b', correct: null, answer: { choices: ['x', 'y'] }, explanation: '' },
    { item_id: 'c', correct: null, answer: { accepted: ['Énergie cinétique'] }, explanation: '' },
    { item_id: 'd', correct: null, answer: { accepted: [] }, explanation: '' },
  ]
  const types = { a: 'single', b: 'multi', c: 'text', d: 'text' }
  const run = (given: Record<string, unknown>) => { const r = correctOffline(expected, types, given); return [r.score, r.max_score, r.correction.map((c) => c.correct)] }
  assert.deepEqual(run({ a: 'x', b: ['y', 'x'], c: '  energie  CINETIQUE !', d: 'libre' }), [3, 3, [true, true, true, null]])
  assert.deepEqual(run({ a: 'z', b: ['x'], c: '' }), [0, 3, [false, false, false, null]])
  assert.deepEqual(run({ b: ['x', 'x', 'y'] })[2], [false, false, false, null])
})

test('seuls les fichiers utiles de l’interface sont gardés', () => {
  assert.deepEqual(appFiles(['/_nuxt/a.js', '/_nuxt/a.js.gz', '/_nuxt/a.js.br', '/_nuxt/f.woff', '/_nuxt/f.woff2']), ['/_nuxt/a.js', '/_nuxt/f.woff2'])
  assert.equal(encodePath('nb/Été 1.ipynb'), 'nb/%C3%89t%C3%A9%201.ipynb')
})
