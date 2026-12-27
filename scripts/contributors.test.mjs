// node --test scripts/contributors.test.mjs
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { creditAll, credits, isPerson, people, platformsOf, render } from './contributors.mjs'

const user = (login) => ({ login, __typename: 'User' })
const pr = (number, author, files, issues = []) => ({ number, author, files, issues })

test('a pull request counts for each platform it touches', () => {
  assert.deepEqual(platformsOf(['android/app/x.kt', 'fastlane/a.txt']), ['android'])
  assert.deepEqual(platformsOf(['backend/src/a.rs', 'android/x', 'desktop/y']), ['web', 'android', 'desktop'])
  assert.deepEqual(platformsOf(['docs/a.md', '.github/workflows/ci.yml']), ['web'])
  assert.deepEqual(platformsOf(['graphify-out/graph.json']), [])
})

test('the maintainer, bots and assistants are not credited', () => {
  assert.ok(isPerson(user('zoe'), 'owner'))
  for (const a of [user('Owner'), user('claude'), { login: 'dependabot', __typename: 'Bot' }, null]) assert.ok(!isPerson(a, 'owner'))
})

test('a contribution is credited once per platform, and issues are thanked even when the maintainer fixed them', () => {
  const releases = [{ platform: 'web', version: '2.0.0' }, { platform: 'web', version: '1.0.0', contributors: [{ login: 'Zoe', prs: [1] }] }]
  const target = (_, p) => (p === 'web' ? releases[0] : undefined)
  const prs = [pr(1, user('zoe'), ['backend/a']), pr(3, user('zoe'), ['backend/a', 'android/b']), pr(2, user('zoe'), ['docs/a']), pr(4, user('owner'), ['frontend/a'], [{ number: 9, author: user('ben') }])]
  assert.equal(creditAll(releases, prs, 'owner', target).length, 3)
  assert.deepEqual(releases[0].contributors, [{ login: 'zoe', prs: [2, 3] }])
  assert.deepEqual(releases[0].thanks, [{ login: 'ben', issues: [9] }])
  assert.deepEqual(creditAll(releases, prs, 'owner', target), [])
})

test('people are counted once across platforms, most active first', () => {
  const r = [{ contributors: [{ login: 'a', prs: [1] }, { login: 'b', prs: [2, 3] }] }, { contributors: [{ login: 'b', prs: [3] }], thanks: [{ login: 'c', issues: [4] }] }]
  assert.deepEqual(people(r).map((p) => [p.login, p.prs.length, p.issues.length]), [['b', 2, 0], ['a', 1, 0], ['c', 0, 1]])
})

test('release notes name people only when there are some', () => {
  assert.deepEqual(credits({}, 'en'), [])
  assert.deepEqual(credits({ contributors: [{ login: 'zoe', prs: [1, 2] }], thanks: [{ login: 'ben', issues: [9] }] }, 'en'), ['### Contributors', '', '- @zoe (#1, #2)', '- Thanks for the idea or report: @ben (#9)', ''])
})

test('releases.json keeps its layout', () => {
  const text = readFileSync(new URL('../backend/releases.json', import.meta.url), 'utf8')
  const { releases } = JSON.parse(text)
  assert.equal(render(text, releases), text)
  for (const i of [0, releases.length - 1]) { releases[i].contributors = [{ login: 'x-y', prs: [1, 2] }]; releases[i].thanks = [{ login: 'z', issues: [3] }] }
  const next = render(text, releases)
  assert.deepEqual(JSON.parse(next).releases, releases)
  assert.equal(render(next, releases), next)
})
