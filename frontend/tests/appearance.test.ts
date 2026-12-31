// node --test frontend/tests/appearance.test.ts
import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { resolveAppearance, ACCENTS, THEMES } from '../app/utils/appearance.ts'

// Les mêmes cas vérifient le serveur (backend/src/theme.rs) et l'application Android (AppearanceTest.kt).
const cases = JSON.parse(readFileSync(new URL('./fixtures/appearance-cases.json', import.meta.url), 'utf8'))
for (const c of cases) {
  test(c.why, () => {
    const [member, account, workspace, instance] = c.levels
    assert.deepEqual(resolveAppearance(member, account, workspace, instance), { theme: c.theme, accent: c.accent })
  })
}

test('the lists match the server identifiers', () => {
  assert.equal(THEMES.length, 10)
  assert.deepEqual([...ACCENTS], ['theme', 'indigo', 'orange', 'bleu', 'vert', 'jaune', 'noir'])
})
