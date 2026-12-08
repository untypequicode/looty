// node --test frontend/tests/slidesGeometry.test.ts
import test from 'node:test'
import assert from 'node:assert/strict'
import { align, angleFromCenter, boundsOf, clampToSlide, corners, distribute, fitScale, marquee, normalizeAngle, resizeBox, rotatedBounds, snap } from '../app/slides/geometry.ts'

const slide = { w: 1920, h: 1080 }

test('rotated bounds of a 90 degree box swap width and height around the center', () => {
  const r = rotatedBounds({ x: 100, y: 100, w: 200, h: 100, rotation: 90 })
  assert.deepEqual([Math.round(r.x), Math.round(r.y), Math.round(r.w), Math.round(r.h)], [150, 50, 100, 200])
  assert.equal(boundsOf([]), null)
})

test('resizing from the south-east handle keeps the north-west corner', () => {
  const b = resizeBox({ x: 100, y: 100, w: 200, h: 100 }, 'se', 50, 20)
  assert.deepEqual([b.x, b.y, b.w, b.h], [100, 100, 250, 120])
})

test('resizing from the north-west handle keeps the south-east corner and respects the minimum', () => {
  const b = resizeBox({ x: 100, y: 100, w: 200, h: 100 }, 'nw', -30, -10)
  assert.deepEqual([b.x, b.y, b.w, b.h], [70, 90, 230, 110])
  const tiny = resizeBox({ x: 100, y: 100, w: 200, h: 100 }, 'e', -1000, 0)
  assert.deepEqual([tiny.x, tiny.w], [100, 8])
})

test('keep ratio from a corner and resize from the center', () => {
  const b = resizeBox({ x: 0, y: 0, w: 200, h: 100 }, 'se', 100, 0, { keepRatio: true })
  assert.deepEqual([b.w, b.h], [300, 150])
  const c = resizeBox({ x: 100, y: 100, w: 200, h: 100 }, 'e', 50, 0, { fromCenter: true })
  assert.deepEqual([c.x, c.w], [50, 300])
})

test('resizing a rotated box keeps the opposite side fixed in the canvas', () => {
  const box = { x: 100, y: 100, w: 200, h: 100, rotation: 90 }
  // Rotated 90 degrees, the east handle points down: dragging it down by 50 grows the width by 50.
  const b = resizeBox(box, 'e', 0, 50)
  assert.equal(Math.round(b.w), 250)
  const westTop = (bb: { x: number; y: number; w: number; h: number }) => ({ x: Math.round(bb.x + bb.w / 2), y: Math.round(bb.y + bb.h / 2 - bb.w / 2) })
  assert.deepEqual(westTop(b), westTop(box))
})

test('align to the left, right, center and slide edges', () => {
  const items = [
    { id: 'a', box: { x: 100, y: 0, w: 100, h: 50 } },
    { id: 'b', box: { x: 400, y: 100, w: 200, h: 50 } },
  ]
  assert.equal(align(items, 'left').get('b')!.x, 100)
  assert.equal(align(items, 'right').get('a')!.x, 500)
  assert.equal(align(items, 'center').get('a')!.x, 300)
  assert.equal(align([items[0]!], 'center', slide).get('a')!.x, 910)
  assert.equal(align([items[0]!], 'bottom', slide).get('a')!.y, 1030)
})

test('distribute gives equal gaps and keeps the ends', () => {
  const items = [
    { id: 'a', box: { x: 0, y: 0, w: 100, h: 10 } },
    { id: 'b', box: { x: 130, y: 0, w: 100, h: 10 } },
    { id: 'c', box: { x: 500, y: 0, w: 100, h: 10 } },
  ]
  const p = distribute(items, 'x')
  assert.deepEqual([p.get('a')!.x, p.get('b')!.x, p.get('c')!.x], [0, 250, 500])
  assert.equal(distribute(items.slice(0, 2), 'x').size, 0)
})

test('snap aligns to the slide center and to a neighbouring edge, with guides', () => {
  const s = snap({ x: 855, y: 300, w: 200, h: 100 }, [], slide)
  assert.deepEqual([s.dx, s.dy], [5, 0])
  assert.deepEqual(s.guides.map((g) => [g.axis, g.pos]), [['x', 960]])
  const t = snap({ x: 303, y: 500, w: 100, h: 50 }, [{ x: 100, y: 100, w: 200, h: 80 }], slide)
  assert.equal(t.dx, -3)
  assert.equal(t.guides[0]!.pos, 300)
  const far = snap({ x: 700, y: 400, w: 100, h: 50 }, [], slide)
  assert.deepEqual([far.dx, far.dy, far.guides.length], [0, 0, 0])
})

test('marquee selects boxes that touch the rectangle, in any drag direction', () => {
  const items = [{ id: 'a', box: { x: 0, y: 0, w: 50, h: 50 } }, { id: 'b', box: { x: 200, y: 200, w: 50, h: 50 } }]
  assert.deepEqual(marquee({ x: 40, y: 40, w: 20, h: 20 }, items), ['a'])
  assert.deepEqual(marquee({ x: 260, y: 260, w: -100, h: -100 }, items), ['b'])
  assert.deepEqual(marquee({ x: 100, y: 100, w: 10, h: 10 }, items), [])
})

test('angles, scale and clamping', () => {
  assert.equal(normalizeAngle(-90), 270)
  assert.equal(normalizeAngle(97, 15), 90)
  assert.equal(Math.round(angleFromCenter({ x: 0, y: 0 }, { x: 0, y: -10 })), 0)
  assert.equal(Math.round(angleFromCenter({ x: 0, y: 0 }, { x: 10, y: 0 })), 90)
  assert.equal(fitScale({ w: 960, h: 1000 }, slide), 0.5)
  const c = clampToSlide({ x: 5000, y: -5000, w: 100, h: 100 }, slide)
  assert.deepEqual([c.x, c.y], [1880, -60])
})

const near = (a: number, b: number, eps = 0.01) => assert.ok(Math.abs(a - b) <= eps, `${a} is not within ${eps} of ${b}`)

test('resizing a rotated box from the north-west handle keeps the south-east corner in place', () => {
  const box = { x: 100, y: 100, w: 200, h: 100, rotation: 30 }
  const b = resizeBox(box, 'nw', -30, -10)
  const before = corners(box)[2]!
  const after = corners(b)[2]!
  near(after.x, before.x)
  near(after.y, before.y)
  assert.equal(b.rotation, 30)
})

test('keep ratio from an edge handle scales the other side with it', () => {
  const b = resizeBox({ x: 0, y: 0, w: 200, h: 100 }, 'n', 0, -50, { keepRatio: true })
  assert.deepEqual([b.w, b.h, b.y], [300, 150, -50])
  const c = resizeBox({ x: 0, y: 0, w: 200, h: 100 }, 'w', -20, 0, { keepRatio: true })
  assert.deepEqual([c.x, c.w, c.h], [-20, 220, 110])
})

test('keep ratio is kept when the minimum size clamps a shrinking box', () => {
  // The smallest box honouring both the minimum and 2:1 is 16x8: the ratio is applied first, then the box is scaled up.
  const b = resizeBox({ x: 0, y: 0, w: 200, h: 100 }, 'e', -195, 0, { keepRatio: true })
  assert.deepEqual([b.w, b.h], [16, 8])
})

test('keep ratio with a corner handle shrunk past the minimum keeps both the minimum and the ratio', () => {
  // Shrinking the south-east corner of a 200x100 box by (-300, -300): the box must stay at least 8 on each side and keep 2:1.
  const b = resizeBox({ x: 0, y: 0, w: 200, h: 100 }, 'se', -300, -300, { keepRatio: true })
  assert.ok(b.w >= 8 && b.h >= 8, `${b.w}x${b.h} is below the minimum`)
  near(b.w / b.h, 2)
})

test('snap guides span both the moving box and the neighbour they line up with', () => {
  const t = snap({ x: 303, y: 500, w: 100, h: 50 }, [{ x: 100, y: 100, w: 200, h: 80 }], slide)
  assert.deepEqual([t.guides[0]!.from, t.guides[0]!.to], [100, 550])
})

test('snap can correct both axes at once, with one guide per axis', () => {
  // Centre x 957 is 3 from the slide centre 960; centre y 542 is 2 from 540.
  const s = snap({ x: 857, y: 492, w: 200, h: 100 }, [], slide)
  assert.deepEqual([s.dx, s.dy], [3, -2])
  assert.deepEqual(s.guides.map((g) => g.axis).sort(), ['x', 'y'])
})

test('snap ignores a neighbour that is further than the threshold', () => {
  const s = snap({ x: 100, y: 100, w: 100, h: 50 }, [{ x: 0, y: 0, w: 50, h: 50 }], slide, 2)
  assert.deepEqual([s.dx, s.dy, s.guides.length], [0, 0, 0])
})

test('marquee selects a rotated box by its rotated bounds', () => {
  const items = [{ id: 'r', box: { x: 0, y: 0, w: 100, h: 10, rotation: 90 } }]
  // Rotated 90 degrees the box stands vertically around (50, 5): its bounds are x 45..55, y -45..55.
  assert.deepEqual(marquee({ x: 50, y: -40, w: 1, h: 1 }, items), ['r'])
  assert.deepEqual(marquee({ x: 60, y: -40, w: 1, h: 1 }, items), [])
})

test('align top, middle and bottom use the shared bounds of several boxes', () => {
  const items = [
    { id: 'a', box: { x: 0, y: 0, w: 100, h: 50 } },
    { id: 'b', box: { x: 200, y: 100, w: 100, h: 200 } },
  ]
  assert.deepEqual([align(items, 'top').get('a')!.y, align(items, 'top').get('b')!.y], [0, 0])
  assert.deepEqual([align(items, 'bottom').get('a')!.y, align(items, 'bottom').get('b')!.y], [250, 100])
  assert.deepEqual([align(items, 'middle').get('a')!.y, align(items, 'middle').get('b')!.y], [125, 50])
})

test('align right keeps a rotated box flush on its rotated bounds', () => {
  const items = [
    { id: 'a', box: { x: 0, y: 0, w: 200, h: 100, rotation: 90 } },
    { id: 'b', box: { x: 300, y: 0, w: 100, h: 100 } },
  ]
  // Rotated, a spans x 50..150 (its box x is 0). b ends at 400, so a's rotated bounds must end at 400:
  // a moves right by 250 and its box x becomes 250 (bounds 300..400).
  assert.equal(align(items, 'right').get('a')!.x, 250)
})

test('distribute on the y axis and with unequal sizes gives equal gaps', () => {
  const vertical = [
    { id: 'a', box: { x: 0, y: 0, w: 10, h: 100 } },
    { id: 'b', box: { x: 0, y: 130, w: 10, h: 100 } },
    { id: 'c', box: { x: 0, y: 500, w: 10, h: 100 } },
  ]
  const v = distribute(vertical, 'y')
  assert.deepEqual([v.get('a')!.y, v.get('b')!.y, v.get('c')!.y], [0, 250, 500])
  const widths = [
    { id: 'a', box: { x: 0, y: 0, w: 100, h: 10 } },
    { id: 'b', box: { x: 200, y: 0, w: 50, h: 10 } },
    { id: 'c', box: { x: 600, y: 0, w: 100, h: 10 } },
  ]
  const p = distribute(widths, 'x')
  assert.deepEqual([p.get('a')!.x, p.get('b')!.x, p.get('c')!.x], [0, 325, 600])
})

test('empty selections give empty results', () => {
  assert.equal(align([], 'left').size, 0)
  assert.equal(distribute([], 'x').size, 0)
  assert.equal(boundsOf([]), null)
})

test('angles wrap into [0, 360) and fit scale honours its margin', () => {
  assert.equal(normalizeAngle(-450), 270)
  assert.equal(normalizeAngle(359, 15), 0)
  assert.equal(fitScale({ w: 1000, h: 1000 }, slide, 50), 900 / 1920)
  assert.equal(fitScale({ w: 0, h: 0 }, slide), 0.01)
})
