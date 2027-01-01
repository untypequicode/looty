// Après une mise à jour de D2 ou de Lezer : node scripts/third-party-notices.mjs
import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

test('the third-party notices are those of the installed versions', () => {
  const notices = readFileSync(new URL('../public/third-party-notices.txt', import.meta.url), 'utf8')
  const lock = JSON.parse(readFileSync(new URL('../package-lock.json', import.meta.url), 'utf8'))
  for (const name of ['@d2lang/d2', '@lezer/highlight']) assert.ok(notices.includes(`\n${name} ${lock.packages[`node_modules/${name}`].version} | `), name)
})
