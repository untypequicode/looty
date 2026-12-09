// node --test frontend/tests/slidesConnectors.test.ts
// Formes et connecteurs de diapositives (ADR 0023, issue #500) : géométrie pure, suivi des éléments, détachement, copie.
import test from 'node:test'
import assert from 'node:assert/strict'
import * as Y from 'yjs'
import {
  MIN_BOX, STUB, bestSides, boundsOfPoints, cleanConnectorProps, connectorShape, connectorView, freeDir, liveConnectors, moveFreeEnds, nearestSide, resolveConnector, routePoints, sideDir, sidePoint,
} from '../app/slides/connectors.ts'
import { SHAPE_KINDS, cleanShapeProps, isShapeKind, shapePath, shapePoints } from '../app/slides/shapes.ts'
import { copyElements, decodeClip, encodeClip, pasteElements } from '../app/slides/clipboard.ts'
import { checkSlide } from '../app/slides/a11yCheck.ts'
import { deckToMarkdown } from '../app/slides/markdown.ts'
import {
  INITIAL_SLIDE_ID, SLIDES_SCHEMA, addConnector, addElement, addFreeConnector, attachConnector, deleteElements, duplicateElements, duplicateSlide, initDoc, readSlide, updateElement, updateElements,
} from '../app/slides/model.ts'

const S = INITIAL_SLIDE_ID
const box = { x: 100, y: 100, w: 200, h: 100 }

function deck() {
  const d = new Y.Doc()
  initDoc(d)
  return d
}
function two(d: Y.Doc) {
  const a = addElement(d, S, { type: 'rect', x: 100, y: 100, w: 200, h: 100, props: { fill: 'indigo' } })!
  const b = addElement(d, S, { type: 'shape', x: 600, y: 300, w: 200, h: 100, props: { kind: 'hexagon', fill: 'teal' } })!
  return { a, b }
}
const conn = (d: Y.Doc, id: string) => readSlide(d, S)!.elements.find((e) => e.id === id)!

// --- Formes ---

test('every shape has a closed polygon that fits its box', () => {
  for (const k of SHAPE_KINDS) {
    const pts = shapePoints(k, 400, 300)
    assert.ok(pts.length >= 3, k)
    for (const [x, y] of pts) {
      assert.ok(x >= -0.01 && x <= 400.01 && y >= -0.01 && y <= 300.01, `${k} ${x},${y}`)
    }
    assert.match(shapePath(k, 400, 300), /^M[\d. -]+( L[\d. -]+)+ Z$/, k)
  }
})

test('regular shapes touch the four sides of their box', () => {
  for (const k of ['pentagon', 'star5'] as const) {
    const pts = shapePoints(k, 200, 100)
    assert.equal(Math.min(...pts.map((p) => p[0])), 0)
    assert.equal(Math.max(...pts.map((p) => p[0])), 200)
    assert.equal(Math.min(...pts.map((p) => p[1])), 0)
    assert.equal(Math.max(...pts.map((p) => p[1])), 100)
  }
  assert.equal(shapePoints('star5', 100, 100).length, 10)
})

test('block arrows point the right way', () => {
  const tip = (k: 'arrowRight' | 'arrowLeft' | 'arrowUp' | 'arrowDown') => {
    const pts = shapePoints(k, 300, 300)
    return k === 'arrowRight' ? Math.max(...pts.map((p) => p[0])) : k === 'arrowLeft' ? Math.min(...pts.map((p) => p[0])) : k === 'arrowDown' ? Math.max(...pts.map((p) => p[1])) : Math.min(...pts.map((p) => p[1]))
  }
  assert.equal(tip('arrowRight'), 300)
  assert.equal(tip('arrowLeft'), 0)
  assert.equal(tip('arrowDown'), 300)
  assert.equal(tip('arrowUp'), 0)
  assert.ok(shapePoints('arrowRight', 300, 100).some(([x, y]) => x === 300 && y === 50))
  assert.ok(shapePoints('arrowUp', 100, 300).some(([x, y]) => x === 50 && y === 0))
})

test('shape properties are revalidated', () => {
  assert.equal(cleanShapeProps({ kind: 'nope' }), null)
  assert.equal(isShapeKind('star5'), true)
  assert.deepEqual(cleanShapeProps({ kind: 'star5', fill: 'red', strokeWidth: 999, extra: 'x' }), { kind: 'star5', fill: 'red', strokeWidth: 60 })
})

// --- Géométrie des connecteurs ---

test('side midpoints follow the box, including its rotation', () => {
  assert.deepEqual(sidePoint(box, 'right'), { x: 300, y: 150 })
  assert.deepEqual(sidePoint(box, 'top'), { x: 200, y: 100 })
  assert.deepEqual(sidePoint(box, 'left'), { x: 100, y: 150 })
  assert.deepEqual(sidePoint(box, 'bottom'), { x: 200, y: 200 })
  // Une boîte tournée d'un quart de tour : son côté droit regarde vers le bas.
  const p = sidePoint({ ...box, rotation: 90 }, 'right')
  assert.deepEqual(p, { x: 200, y: 250 })
  assert.equal(sideDir('right', 90), 'bottom')
  assert.equal(sideDir('top', 180), 'bottom')
  assert.equal(sideDir('left', 0), 'left')
})

test('the nearest side and the facing sides are picked from positions', () => {
  assert.equal(nearestSide(box, { x: 290, y: 150 }), 'right')
  assert.equal(nearestSide(box, { x: 200, y: 110 }), 'top')
  assert.equal(nearestSide(box, { x: 110, y: 160 }), 'left')
  assert.equal(nearestSide(box, { x: 200, y: 400 }), 'bottom')
  const far = { x: 700, y: 100, w: 100, h: 100 }
  assert.deepEqual(bestSides(box, far), { from: 'right', to: 'left' })
  assert.deepEqual(bestSides(far, box), { from: 'left', to: 'right' })
  assert.deepEqual(bestSides(box, { x: 100, y: 600, w: 200, h: 100 }), { from: 'bottom', to: 'top' })
  assert.deepEqual(bestSides({ x: 100, y: 600, w: 200, h: 100 }, box), { from: 'top', to: 'bottom' })
  assert.equal(freeDir({ x: 0, y: 0 }, { x: 10, y: 50 }), 'bottom')
})

const horizontalOrVertical = (pts: { x: number; y: number }[]) => pts.every((p, i) => i === 0 || p.x === pts[i - 1]!.x || p.y === pts[i - 1]!.y)

test('a straight route is the segment between the ends', () => {
  assert.deepEqual(routePoints({ x: 0, y: 0, side: 'right' }, { x: 100, y: 50, side: 'left' }, 'straight'), [{ x: 0, y: 0 }, { x: 100, y: 50 }])
})

test('an elbow route uses only horizontal and vertical segments, for every pair of sides', () => {
  const sides = ['top', 'right', 'bottom', 'left'] as const
  const spots = [{ x: 300, y: 200 }, { x: 40, y: 20 }, { x: 320, y: 20 }, { x: 10, y: 205 }, { x: 0, y: 200 }]
  for (const a of sides) for (const b of sides) for (const to of spots) {
    const pts = routePoints({ x: 0, y: 0, side: a }, { ...to, side: b }, 'elbow')
    assert.deepEqual(pts[0], { x: 0, y: 0 }, `${a}-${b}`)
    assert.deepEqual(pts[pts.length - 1], to, `${a}-${b}`)
    assert.ok(horizontalOrVertical(pts), `${a}-${b} ${JSON.stringify(pts)}`)
  }
})

test('an elbow between facing sides bends once in the middle and keeps its stub when it must loop', () => {
  const facing = routePoints({ x: 0, y: 0, side: 'right' }, { x: 200, y: 100, side: 'left' }, 'elbow')
  assert.deepEqual(facing, [{ x: 0, y: 0 }, { x: 100, y: 0 }, { x: 100, y: 100 }, { x: 200, y: 100 }])
  const corner = routePoints({ x: 0, y: 0, side: 'right' }, { x: 200, y: 100, side: 'top' }, 'elbow')
  assert.deepEqual(corner, [{ x: 0, y: 0 }, { x: 200, y: 0 }, { x: 200, y: 100 }])
  // Deux côtés droits : le tracé contourne par la droite des deux.
  const loop = routePoints({ x: 100, y: 0, side: 'right' }, { x: 50, y: 100, side: 'right' }, 'elbow')
  assert.equal(Math.max(...loop.map((p) => p.x)), 100 + STUB)
  assert.ok(horizontalOrVertical(loop))
})

test('the box of a path is padded to a minimum size', () => {
  assert.deepEqual(boundsOfPoints([{ x: 10, y: 50 }, { x: 110, y: 50 }]), { x: 10, y: 50 - (MIN_BOX / 2), w: 100, h: MIN_BOX })
  assert.deepEqual(boundsOfPoints([{ x: 0, y: 0 }, { x: 30, y: 40 }]), { x: 0, y: 0, w: 30, h: 40 })
})

test('an arrowhead is drawn at the end and the line stops at its base', () => {
  const g = connectorShape({ sx: 0, sy: 0, ex: 200, ey: 0, from: 'a', to: 'b', fromDir: 'right', toDir: 'left', route: 'straight', head: 'end', strokeWidth: 6 }, 0, 0)
  assert.equal(g.heads.length, 1)
  assert.match(g.heads[0]!, /^200,0 /)
  assert.equal(g.d, 'M0 0 L179 0')
  assert.equal(connectorShape({ sx: 0, sy: 0, ex: 200, ey: 0, head: 'none' }, 0, 0).heads.length, 0)
  assert.equal(connectorShape({ sx: 0, sy: 0, ex: 200, ey: 0, head: 'both' }, 0, 0).heads.length, 2)
})

test('connector properties are revalidated', () => {
  const p = cleanConnectorProps({ from: 'a', fromSide: 'right', toSide: 'diagonal', sx: 5, sy: Number.NaN, route: 'weird', head: 'both', strokeWidth: 500, junk: 'x' })
  assert.equal(p.from, 'a')
  assert.equal(p.fromSide, 'right')
  assert.equal(p.toSide, undefined)
  assert.equal(p.sy, 0)
  assert.equal(p.route, 'straight')
  assert.equal(p.head, 'both')
  assert.equal(p.strokeWidth, 60)
  assert.equal('junk' in p, false)
})

test('resolving a connector sets its ends on the side midpoints and is idempotent', () => {
  const boxes = new Map([['a', { x: 0, y: 0, w: 100, h: 100 }], ['b', { x: 300, y: 200, w: 100, h: 100 }]])
  const c = { x: 0, y: 0, w: 8, h: 8, props: { from: 'a', to: 'b', fromSide: 'right', toSide: 'left', route: 'straight', head: 'end', strokeWidth: 6, sx: 0, sy: 0, ex: 100, ey: 0 } }
  const r = resolveConnector(c, boxes)!
  assert.equal(r.props.sx, 100)
  assert.equal(r.props.sy, 50)
  assert.equal(r.props.ex, 300)
  assert.equal(r.props.ey, 250)
  assert.deepEqual([r.x, r.y, r.w, r.h], [100, 50, 200, 200])
  const settled = { x: r.x, y: r.y, w: r.w, h: r.h, props: { ...c.props, ...r.props } as Record<string, string | number | boolean> }
  assert.equal(resolveConnector(settled, boxes), null)
})

test('a connector whose element is gone detaches that end and keeps its position', () => {
  const boxes = new Map([['a', { x: 0, y: 0, w: 100, h: 100 }]])
  const c = { x: 100, y: 50, w: 200, h: 200, props: { from: 'a', to: 'gone', fromSide: 'right', toSide: 'left', sx: 100, sy: 50, ex: 300, ey: 250, fromDir: 'right', toDir: 'left' } }
  const r = resolveConnector(c, boxes)!
  assert.equal(r.props.to, undefined)
  assert.ok('to' in r.props)
  assert.equal(r.props.ex, undefined)
  const v = connectorView({ ...c.props, to: '' })
  assert.equal(v.attachedB, false)
  assert.deepEqual([v.b.x, v.b.y], [300, 250])
})

test('moving a connector moves only its free ends', () => {
  const old = { x: 100, y: 100, w: 200, h: 100, props: { from: 'a', sx: 100, sy: 150, ex: 300, ey: 150 } }
  assert.deepEqual(moveFreeEnds(old, { x: 150, y: 120, w: 200, h: 100 }), { ex: 350, ey: 170 })
  assert.deepEqual(moveFreeEnds({ ...old, props: { sx: 100, sy: 150, ex: 300, ey: 150 } }, { x: 100, y: 100, w: 400, h: 100 }), { sx: 100, sy: 150, ex: 500, ey: 150 })
})

// --- Document ---

test('adding shapes and connectors does not change the schema version (additive types)', () => {
  const d = deck()
  const { a, b } = two(d)
  addConnector(d, S, { from: a, to: b })
  assert.equal(d.getMap('meta').get('schema'), SLIDES_SCHEMA)
})

test('a connector links two elements on facing sides and gets a box around its path', () => {
  const d = deck()
  const { a, b } = two(d)
  const id = addConnector(d, S, { from: a, to: b })!
  const c = conn(d, id)
  assert.equal(c.type, 'connector')
  assert.equal(c.props.fromSide, 'right')
  assert.equal(c.props.toSide, 'left')
  assert.deepEqual([c.props.sx, c.props.sy, c.props.ex, c.props.ey], [300, 150, 600, 350])
  assert.deepEqual([c.x, c.y, c.w, c.h], [300, 150, 300, 200])
})

test('a connector refuses itself, a missing element and another connector', () => {
  const d = deck()
  const { a, b } = two(d)
  assert.equal(addConnector(d, S, { from: a, to: a }), null)
  assert.equal(addConnector(d, S, { from: a, to: 'nope' }), null)
  const id = addConnector(d, S, { from: a, to: b })!
  assert.equal(addConnector(d, S, { from: a, to: id }), null)
})

test('a connector follows its elements when they move or are resized', () => {
  const d = deck()
  const { a, b } = two(d)
  const id = addConnector(d, S, { from: a, to: b })!
  updateElement(d, S, b, { x: 700, y: 500 })
  assert.deepEqual([conn(d, id).props.ex, conn(d, id).props.ey], [700, 550])
  updateElement(d, S, a, { w: 300 })
  assert.equal(conn(d, id).props.sx, 400)
  updateElements(d, S, new Map([[a, { x: 0, y: 0 }], [b, { x: 1000, y: 0 }]]))
  const c = conn(d, id)
  assert.deepEqual([c.props.sx, c.props.sy, c.props.ex, c.props.ey], [300, 50, 1000, 50])
  assert.deepEqual([c.x, c.y, c.w, c.h], [300, 46, 700, 8])
})

test('a rotated element keeps the connector on its side midpoint', () => {
  const d = deck()
  const { a, b } = two(d)
  const id = addConnector(d, S, { from: a, to: b })!
  updateElement(d, S, a, { rotation: 90 })
  const c = conn(d, id)
  assert.deepEqual([c.props.sx, c.props.sy], [200, 250])
  assert.equal(c.props.fromDir, 'bottom')
})

test('the elbow route and the chosen sides are re-routed', () => {
  const d = deck()
  const { a, b } = two(d)
  const id = addConnector(d, S, { from: a, to: b, route: 'elbow' })!
  assert.ok(conn(d, id).w > 8 && conn(d, id).h > 8)
  updateElement(d, S, id, { props: { fromSide: 'bottom' } })
  assert.deepEqual([conn(d, id).props.sx, conn(d, id).props.sy], [200, 200])
  updateElement(d, S, id, { props: { route: 'straight' } })
  assert.equal(conn(d, id).props.route, 'straight')
})

test('deleting a linked element detaches the connector, which stays where it was', () => {
  const d = deck()
  const { a, b } = two(d)
  const id = addConnector(d, S, { from: a, to: b })!
  const before = conn(d, id)
  deleteElements(d, S, [b])
  const c = conn(d, id)
  assert.equal(c.props.from, a)
  assert.equal(c.props.to, undefined)
  assert.deepEqual([c.props.ex, c.props.ey], [before.props.ex, before.props.ey])
  // L'autre bout suit toujours son élément, le bout libre ne bouge plus.
  updateElement(d, S, a, { x: 0 })
  assert.deepEqual([conn(d, id).props.sx, conn(d, id).props.ex], [200, 600])
  deleteElements(d, S, [a])
  assert.equal(conn(d, id).props.from, undefined)
  assert.equal(readSlide(d, S)!.elements.length, 1)
})

test('moving a free connector moves its ends; an attached end stays on its element', () => {
  const d = deck()
  const { a } = two(d)
  const id = addFreeConnector(d, S, { from: a, fromSide: 'right', to: { x: 500, y: 150 } })!
  assert.equal(conn(d, id).props.to, undefined)
  assert.deepEqual([conn(d, id).x, conn(d, id).w], [300, 200])
  updateElement(d, S, id, { x: 400, y: 200 })
  const c = conn(d, id)
  assert.deepEqual([c.props.sx, c.props.sy], [300, 150])
  assert.deepEqual([c.props.ex, c.props.ey], [600, 204])
  updateElement(d, S, id, { rotation: 45 })
  assert.equal(conn(d, id).rotation, 0)
})

test('an end can be attached again to an element', () => {
  const d = deck()
  const { a, b } = two(d)
  const id = addFreeConnector(d, S, { from: a, fromSide: 'right', to: { x: 500, y: 150 } })!
  attachConnector(d, S, id, 'to', b, 'top')
  const c = conn(d, id)
  assert.equal(c.props.to, b)
  assert.deepEqual([c.props.ex, c.props.ey], [700, 300])
})

test('a connector does not link to another connector or detach through its own id', () => {
  const d = deck()
  const { a, b } = two(d)
  const id = addConnector(d, S, { from: a, to: b })!
  attachConnector(d, S, id, 'to', id, 'top')
  assert.equal(conn(d, id).props.to, b)
})

test('duplicating elements together keeps the connector on the copies; alone it detaches and follows the offset', () => {
  const d = deck()
  const { a, b } = two(d)
  const id = addConnector(d, S, { from: a, to: b })!
  const all = duplicateElements(d, S, [a, b, id], S, 50, 60)
  const els = readSlide(d, S)!.elements
  const copy = els.find((e) => e.type === 'connector' && e.id !== id)!
  assert.ok(all.includes(copy.id))
  const [ca, cb] = [els.find((e) => e.id === copy.props.from)!, els.find((e) => e.id === copy.props.to)!]
  assert.ok(ca && cb && ca.id !== a && cb.id !== b)
  assert.deepEqual([copy.props.sx, copy.props.sy], [350, 210])
  const alone = duplicateElements(d, S, [id], S, 10, 20)[0]!
  const c = conn(d, alone)
  assert.equal(c.props.from, undefined)
  assert.equal(c.props.to, undefined)
  assert.deepEqual([c.props.sx, c.props.sy], [310, 170])
  // L'original n'a pas bougé.
  assert.equal(conn(d, id).props.from, a)
})

test('duplicating a slide relinks the connectors to the copied elements', () => {
  const d = deck()
  const { a, b } = two(d)
  addConnector(d, S, { from: a, to: b })
  const copy = duplicateSlide(d, S)!
  const els = readSlide(d, copy)!.elements
  const c = els.find((e) => e.type === 'connector')!
  assert.ok(els.some((e) => e.id === c.props.from) && els.some((e) => e.id === c.props.to))
  assert.notEqual(c.props.from, a)
})

// --- Presse-papiers, Markdown, accessibilité ---

test('clipboard: shapes and connectors survive copy and paste, relinked to the pasted elements', () => {
  const d = deck()
  const { a, b } = two(d)
  const id = addConnector(d, S, { from: a, to: b, route: 'elbow' })!
  const payload = copyElements(d, S, [a, b, id], 'p')!
  const enc = encodeClip(payload)!
  const r = decodeClip(enc.json)
  assert.equal(r.ok, true)
  if (!r.ok) return
  assert.deepEqual(r.payload.elements.map((e) => e.type), ['rect', 'shape', 'connector'])
  const target = deck()
  const ids = pasteElements(target, S, r.payload, 30, 40)
  assert.equal(ids.length, 3)
  const els = readSlide(target, S)!.elements
  const c = els.find((e) => e.type === 'connector')!
  assert.equal(c.props.route, 'elbow')
  assert.ok(ids.includes(String(c.props.from)) && ids.includes(String(c.props.to)))
  assert.notEqual(c.props.from, a)
  // Le connecteur collé suit les copies.
  const pa = els.find((e) => e.id === c.props.from)!
  assert.deepEqual([c.props.sx, c.props.sy], [pa.x + pa.w, pa.y + pa.h / 2])
})

test('clipboard: a connector pasted without its elements has free ends, shifted like the paste', () => {
  const d = deck()
  const { a, b } = two(d)
  const id = addConnector(d, S, { from: a, to: b })!
  const r = decodeClip(encodeClip(copyElements(d, S, [id], 'p')!)!.json)
  if (!r.ok) throw new Error('decode')
  const target = deck()
  const [nid] = pasteElements(target, S, r.payload, 10, 10)
  const c = conn(target, nid!)
  assert.equal(c.props.from, undefined)
  assert.deepEqual([c.props.sx, c.props.sy, c.props.ex, c.props.ey], [310, 160, 610, 360])
})

test('clipboard: an unknown shape is dropped and a forged connector is cleaned', () => {
  const d = deck()
  const { a, b } = two(d)
  const json = encodeClip(copyElements(d, S, [a, b], 'p')!)!.json
  const forged = JSON.parse(json)
  forged.elements[1].props.kind = 'not-a-shape'
  const r = decodeClip(JSON.stringify(forged))
  assert.equal(r.ok, true)
  if (r.ok) assert.deepEqual(r.payload.elements.map((e) => e.type), ['rect'])
  const forged2 = JSON.parse(json)
  forged2.elements.push({ type: 'connector', x: 0, y: 0, w: 10, h: 10, props: { from: 'x', route: 'zigzag', strokeWidth: 9999, onclick: 'x' } })
  const r2 = decodeClip(JSON.stringify(forged2))
  if (!r2.ok) throw new Error('decode')
  const c = r2.payload.elements[2]!
  assert.equal(c.props.route, 'straight')
  assert.equal(c.props.strokeWidth, 60)
  assert.equal('onclick' in c.props, false)
})

test('markdown export ignores shapes and connectors', () => {
  const d = deck()
  const { a, b } = two(d)
  addConnector(d, S, { from: a, to: b })
  addElement(d, S, { type: 'text', x: 0, y: 0, w: 500, h: 100, text: 'Hello', props: {} })
  const md = deckToMarkdown(d)
  assert.ok(md.includes('Hello'))
  assert.ok(!/hexagon|connector|shape/i.test(md))
})

test('a text over a shape is checked against the shape fill', () => {
  const d = deck()
  addElement(d, S, { type: 'shape', x: 0, y: 0, w: 1000, h: 600, props: { kind: 'diamond', fill: '#ffff00' } })
  addElement(d, S, { type: 'text', x: 200, y: 200, w: 500, h: 100, text: 'Pale on yellow', props: { fontSize: 48, color: '#ffffff' } })
  const warnings = checkSlide(d, readSlide(d, S)!)
  assert.ok(warnings.some((w) => w.rule === 'contrast'))
})

// --- Modifications concurrentes (rendu d'après les boîtes actuelles) ---

test('concurrent moves of two linked elements still render the connector on both of them after the merge', () => {
  const d1 = deck()
  const { a, b } = two(d1)
  const id = addConnector(d1, S, { from: a, to: b })!
  const d2 = new Y.Doc()
  Y.applyUpdate(d2, Y.encodeStateAsUpdate(d1))
  // Chaque personne déplace un élément relié, hors ligne.
  updateElement(d1, S, a, { x: 20, y: 400 })
  updateElement(d2, S, b, { x: 1200, y: 50 })
  Y.applyUpdate(d1, Y.encodeStateAsUpdate(d2))
  Y.applyUpdate(d2, Y.encodeStateAsUpdate(d1))
  for (const d of [d1, d2]) {
    const s = readSlide(d, S)!
    const ea = s.elements.find((e) => e.id === a)!
    const eb = s.elements.find((e) => e.id === b)!
    assert.equal(ea.x, 20)
    assert.equal(eb.x, 1200)
    const c = s.elements.find((e) => e.id === id)!
    const v = connectorView(c.props)
    const pa = sidePoint(ea, c.props.fromSide as 'right')
    const pb = sidePoint(eb, c.props.toSide as 'left')
    assert.deepEqual({ x: v.a.x, y: v.a.y }, pa)
    assert.deepEqual({ x: v.b.x, y: v.b.y }, pb)
    const bounds = boundsOfPoints(routePoints(v.a, v.b, v.route))
    assert.deepEqual({ x: c.x, y: c.y, w: c.w, h: c.h }, bounds)
  }
  assert.deepEqual(readSlide(d1, S)!.elements, readSlide(d2, S)!.elements)
})

test('a connector with stale stored values (older client) is drawn from the current boxes; free and missing ends keep stored values', () => {
  const stale = { x: 0, y: 0, w: 10, h: 10, props: { from: 'a', to: 'gone', fromSide: 'right', toSide: 'left', fromDir: 'right', toDir: 'left', sx: 1, sy: 1, ex: 500, ey: 300, route: 'straight', head: 'end' } }
  const els = [
    { id: 'a', type: 'rect', x: 100, y: 100, w: 200, h: 100, rotation: 0, props: {} },
    { id: 'c', type: 'connector', rotation: 0, ...stale },
  ]
  const [, c] = liveConnectors(els)
  assert.equal(c!.props.sx, 300)
  assert.equal(c!.props.sy, 150)
  assert.equal(c!.props.to, undefined) // cible disparue : bout détaché
  assert.equal(c!.props.ex, 500)
  assert.equal(c!.props.ey, 300)
  assert.deepEqual({ x: c!.x, y: c!.y, w: c!.w, h: c!.h }, boundsOfPoints([{ x: 300, y: 150 }, { x: 500, y: 300 }]))
  assert.equal(els[1]!.props.sx, 1) // l'entrée n'est pas modifiée
})

test('an elbow between opposite sides with the target behind the source loops through both stubs, never through the target body', () => {
  // Source à droite de sa boîte en (500, 100), cible dont le côté gauche est en (100, 300) : elle est derrière.
  const pts = routePoints({ x: 500, y: 100, side: 'right' }, { x: 100, y: 300, side: 'left' }, 'elbow')
  assert.ok(horizontalOrVertical(pts))
  assert.deepEqual(pts[0], { x: 500, y: 100 })
  assert.deepEqual(pts[pts.length - 1], { x: 100, y: 300 })
  assert.deepEqual(pts[pts.length - 2], { x: 100 - STUB, y: 300 })
  assert.deepEqual(pts[1], { x: 500 + STUB, y: 100 })
  // Même cas à la verticale.
  const v = routePoints({ x: 100, y: 500, side: 'bottom' }, { x: 300, y: 100, side: 'top' }, 'elbow')
  assert.ok(horizontalOrVertical(v))
  assert.deepEqual(v[v.length - 2], { x: 300, y: 100 - STUB })
  assert.deepEqual(v[1], { x: 100, y: 500 + STUB })
})
