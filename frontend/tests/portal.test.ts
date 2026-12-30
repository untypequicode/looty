import test from 'node:test'
import assert from 'node:assert/strict'
import { codeOf, homeEntry, isPortalDoc, neighbours, readingOrder, homeTree, tileGroups, trail, type PortalEntry } from '../app/utils/portalNav.ts'
import { flattenPortal, stepMove } from '../app/utils/portalTree.ts'

const e = (key: string, children: PortalEntry[] = [], section = false): PortalEntry => ({ key, type: section ? 'section' : 'page', title: key, icon: null, path: section ? null : `/p/x/${key}`, children })
const nav = [e('home'), e('s1', [e('a', [e('a1'), e('a2')]), e('b')], true), e('s2', [e('c')], true)]

test('the code and the key are what follows the last dash', () => {
  assert.equal(codeOf('l2-info-promo-2026-x7Kd9'), 'x7Kd9')
  assert.equal(codeOf('x7Kd9'), 'x7Kd9')
})

test('reading order goes through sub-pages and skips sections', () => {
  assert.deepEqual(readingOrder(nav).map((x) => x.key), ['home', 'a', 'a1', 'a2', 'b', 'c'])
  assert.equal(neighbours(nav, 'home').prev, null)
  assert.equal(neighbours(nav, 'home').next?.key, 'a')
  assert.equal(neighbours(nav, 'c').prev?.key, 'b')
  assert.deepEqual(neighbours(nav, 'gone'), { prev: null, next: null })
  assert.deepEqual(trail(nav, 'a2').map((x) => x.key), ['s1', 'a', 'a2'])
})

test('the home page falls back to the first document', () => {
  assert.equal(homeEntry(nav, { type: 'page', key: 'b' })?.key, 'b')
  assert.equal(homeEntry(nav, { type: 'page', key: 'gone' })?.key, 'home')
  assert.equal(homeEntry([], { type: 'first', key: null }), null)
})

test('a tile lists the shallowest documents, sub-sections as headings', () => {
  const year = e('L1', [e('S1', [e('info', [e('cours', [e('ch1')], true)]), e('maths')], true), e('intro'), e('S2', [e('algebre', [e('fiche')])], true)], true)
  assert.deepEqual(tileGroups(year).map((g) => [g.title, g.docs.map((d) => d.key)]), [[null, ['intro']], ['S1', ['info', 'maths']], ['S2', ['algebre']]])
  // Portail plat : la section seule, sans intertitre.
  assert.deepEqual(tileGroups(nav[1]!).map((g) => [g.title, g.docs.map((d) => d.key)]), [[null, ['a', 'b']]])
  assert.deepEqual(tileGroups(e('empty', [e('sub', [], true)], true)), [])
})

test('items kept off the home page leave the tiles with what they hold', () => {
  const off = (x: PortalEntry): PortalEntry => ({ ...x, home: false })
  const year = e('L1', [e('S1', [off(e('info', [e('ch1')])), e('maths', [off(e('ch2')), e('ch3')])], true), off(e('S2', [e('algebre')], true)), e('S3', [off(e('x'))], true)], true)
  const shown = homeTree([year, off(e('L2', [e('y')], true))])
  assert.deepEqual(shown.map((x) => x.key), ['L1'])
  assert.deepEqual(readingOrder(shown), readingOrder([e('maths', [e('ch3')])]).map((x) => ({ ...x, children: x.key === 'maths' ? [e('ch3')] : [] })))
  assert.deepEqual(tileGroups(shown[0]!).map((g) => [g.title, g.docs.map((d) => d.key)]), [['S1', ['maths']]])
})

const n = (id: string, parent_id: string | null, position: number) => ({ id, parent_id, position })
const nodes = [n('s', null, 1), n('x', 's', 1), n('y', 's', 2), n('t', null, 2), n('z', null, 3)]

test('structure rows come in display order with their depth', () => {
  assert.deepEqual(flattenPortal(nodes).map((r) => [r.id, r.depth, r.children]), [['s', 0, 2], ['x', 1, 0], ['y', 1, 0], ['t', 0, 0], ['z', 0, 0]])
})

test('keyboard steps move an item and refuse impossible moves', () => {
  const apply = (id: string, step: 'up' | 'down' | 'indent' | 'outdent') => {
    const m = stepMove(nodes, id, step)
    return m && flattenPortal(nodes.map((x) => (x.id === id ? { ...x, parent_id: m.parentId, position: m.position } : x))).map((r) => r.id).join('')
  }
  assert.equal(apply('z', 'up'), 'sxyzt')
  assert.equal(apply('x', 'down'), 'syxtz')
  assert.equal(apply('t', 'indent'), 'sxytz')
  assert.equal(stepMove(nodes, 't', 'indent')?.parentId, 's')
  assert.equal(apply('x', 'outdent'), 'syxtz')
  assert.equal(stepMove(nodes, 'x', 'outdent')?.parentId, null)
  for (const [id, step] of [['s', 'up'], ['z', 'down'], ['s', 'indent'], ['s', 'outdent']] as const) assert.equal(stepMove(nodes, id, step), null)
})

test('a link of the portal is told apart, at its usual address and at the root of its domain', () => {
  assert.ok(isPortalDoc('/p/l2-x7Kd9', '/p/l2-x7Kd9/analyse-ab3d'))
  assert.ok(isPortalDoc('/', '/analyse-ab3d'))
  for (const [root, path] of [['/p/l2-x7Kd9', '/p/l2-x7Kd9'], ['/p/l2-x7Kd9', '/p/autre/analyse-ab3d'], ['/', '/'], ['/', '/api/portals/domain/items/ab3d/files/u/x.png']]) assert.ok(!isPortalDoc(root!, path!), path)
})
