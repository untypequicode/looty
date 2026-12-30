import { test } from 'node:test'
import assert from 'node:assert/strict'
import { announcedHosts, portalHost, portalPath } from '../server/utils/portalHost.ts'

test('on a portal domain, only the portal and what displays it have an address', () => {
  for (const p of ['/', '/abcdefghjk', '/cours-1-abcdefgh23', '/cours-1-abcdefgh23/', '/api/portals/domain', '/api/portals/domain/items/x', '/_nuxt/a.js', '/pyodide/pyodide.mjs', '/portal-sw.js', '/asset-manifest.json', '/favicon.svg']) assert.ok(portalPath(p), p)
  for (const p of ['/login', '/setup', '/w/1', '/p/l2-abcdefgh23', '/p/', '//login', '/api', '/api/', '/api/portals/domainx', '/api/portals/x7Kd9', '/api/auth/me', '/api/portal-host', '/collab', '/dav/', '/uploads/x', '/pages/x', '/sw.js', '/manifest.webmanifest', '/_portal/api', '/_closed', '/x/abcdefgh23']) assert.ok(!portalPath(p), p)
})

test('every announced host counts, and the answer is kept a moment', async (t) => {
  assert.deepEqual(announcedHosts({ host: 'frontend:3000', 'x-forwarded-host': 'a.example, b.example' }), ['frontend:3000', 'a.example', 'b.example'])
  assert.deepEqual(announcedHosts(new Headers({ host: 'a.example' })), ['a.example'])
  const asked: string[] = []
  let up = true
  t.mock.method(globalThis, 'fetch', async (url: string) => {
    asked.push(url)
    if (!up) throw new Error('down')
    return Response.json({ portal: url.endsWith('cours.example'), indexed: false })
  })
  assert.equal(await portalHost({ host: 'localhost:3000' }), null)
  assert.equal(await portalHost({ host: '10.0.0.2:3000', 'x-forwarded-host': '[::1]:3000' }), null)
  assert.equal(asked.length, 0, 'an address or a bare name is never a portal')
  assert.deepEqual(await portalHost({ host: 'frontend:3000', 'x-forwarded-host': 'looty.example, cours.example' }), { host: 'cours.example', indexed: false })
  await portalHost({ host: 'cours.example' })
  assert.equal(asked.length, 2)
  up = false
  assert.equal(await portalHost({ host: 'inconnu.example' }), null)
})
