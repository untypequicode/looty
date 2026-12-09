// node --test frontend/tests/slidesImageEdit.test.ts
// Retouche d'images de diapositives (ADR 0023, issue #502) : recadrage, masques, filtres, non destructif.
import test from 'node:test'
import assert from 'node:assert/strict'
import * as Y from 'yjs'
import {
  CROP_MAX, MIN_VISIBLE, cropBox, cropProps, filterCss, filterValue, fitBoxToImage, imageStyles, isEdited, maskCss, moveEdge, readCrop, readImageEdit, resetProps,
} from '../app/slides/imageEdit.ts'
import { copyElements, decodeClip, encodeClip, pasteElements } from '../app/slides/clipboard.ts'
import { INITIAL_SLIDE_ID, addElement, initDoc, readSlide, updateElement } from '../app/slides/model.ts'

const S = INITIAL_SLIDE_ID
const img = (props: Record<string, string | number | boolean> = {}) => ({ type: 'image' as const, x: 100, y: 100, w: 800, h: 400, props: { src: '/uploads/a.png', ...props } })

test('an image saved before this feature is neutral and renders as before', () => {
  const e = readImageEdit({ src: '/uploads/a.png' })
  assert.equal(isEdited(e), false)
  assert.equal(filterCss(e.filters), 'none')
  const s = imageStyles({ src: '/uploads/a.png' }, 800, 400)
  assert.deepEqual(s.img, {})
  assert.deepEqual(s.box, { overflow: 'hidden' })
})

test('garbage values are brought back within their bounds', () => {
  const e = readImageEdit({ cropT: -1, cropL: 5, cropR: 'x', mask: 'star', fBright: 900, fBlur: -3, fGray: Number.NaN })
  assert.equal(e.crop.T, 0)
  assert.ok(e.crop.L <= CROP_MAX)
  assert.equal(e.crop.R, 0)
  assert.equal(e.mask, 'none')
  assert.equal(e.filters.fBright, 200)
  assert.equal(e.filters.fBlur, 0)
  assert.equal(e.filters.fGray, 0)
})

test('opposite crop edges always leave something visible', () => {
  const c = readCrop({ cropL: 0.8, cropR: 0.8, cropT: 0.9, cropB: 0.9 })
  assert.ok(1 - c.L - c.R >= MIN_VISIBLE - 1e-9)
  assert.ok(1 - c.T - c.B >= MIN_VISIBLE - 1e-9)
  const moved = moveEdge({ T: 0, R: 0.85, B: 0, L: 0 }, 'L', 0.5)
  assert.ok(1 - moved.L - moved.R >= MIN_VISIBLE - 1e-9)
  assert.equal(moveEdge({ T: 0, R: 0, B: 0, L: 0.02 }, 'L', -0.5).L, 0)
})

test('crop is stored as insets and rendered as an offset, enlarged image', () => {
  const s = imageStyles({ cropL: 0.25, cropR: 0.25 }, 400, 400)
  assert.equal(s.img.width, '200%')
  assert.equal(s.img.height, '100%')
  assert.equal(s.img.left, '-50%')
  assert.equal(s.img.top, '0%')
  assert.equal(s.img.objectFit, 'fill')
})

test('cropping keeps the visible pixels where they are', () => {
  const full = { x: 100, y: 100, w: 800, h: 400, rotation: 0 }
  const zero = { T: 0, R: 0, B: 0, L: 0 }
  const to = { T: 0.25, R: 0, B: 0, L: 0.5 }
  const b = cropBox(full, zero, to)
  assert.deepEqual(b, { x: 500, y: 200, w: 400, h: 300, rotation: 0 })
  // Revenir en arrière retrouve la boîte d'origine.
  assert.deepEqual(cropBox(b, to, zero), full)
})

test('cropping a rotated image moves the box along the rotated axes', () => {
  const b = cropBox({ x: 0, y: 0, w: 400, h: 400, rotation: 90 }, { T: 0, R: 0, B: 0, L: 0 }, { T: 0, R: 0, B: 0, L: 0.5 })
  // Le côté gauche du repère tourné de 90 degrés regarde vers le haut : le centre glisse vers le bas avec le bord conservé.
  assert.equal(b.w, 200)
  assert.equal(b.h, 400)
  assert.equal(Math.round(b.x + b.w / 2), 200)
  assert.equal(Math.round(b.y + b.h / 2), 300)
})

test('masks use clip-path', () => {
  assert.equal(maskCss('none', 100, 100), 'none')
  assert.equal(maskCss('circle', 300, 200), 'ellipse(50% 50% at 50% 50%)')
  assert.match(maskCss('rounded', 300, 200), /^inset\(0 round \d+px\)$/)
  assert.equal(imageStyles({ mask: 'circle' }, 10, 10).box.clipPath, 'ellipse(50% 50% at 50% 50%)')
})

test('filters become one CSS filter value, neutral values are left out', () => {
  const e = readImageEdit({ fGray: 100, fSepia: 40, fBright: 120, fContrast: 80, fSat: 150, fBlur: 4 })
  assert.equal(filterCss(e.filters), 'grayscale(100%) sepia(40%) brightness(120%) contrast(80%) saturate(150%) blur(4px)')
  assert.equal(filterCss(readImageEdit({ fBright: 100 }).filters), 'none')
  assert.equal(filterValue('fBright', 100), undefined)
  assert.equal(filterValue('fBright', 120), 120)
  assert.equal(filterValue('fBlur', 99), 40)
})

test('crop props drop zero insets and are valid when read back', () => {
  assert.deepEqual(cropProps({ T: 0, R: 0.1, B: 0, L: 0 }), { cropT: undefined, cropR: 0.1, cropB: undefined, cropL: undefined })
  assert.equal(Object.values(resetProps()).every((v) => v === undefined), true)
})

test('edits are element properties: the source never changes, reset restores it', () => {
  const d = new Y.Doc()
  initDoc(d)
  const id = addElement(d, S, img())!
  updateElement(d, S, id, { props: { mask: 'circle', fSepia: 60, ...cropProps({ T: 0.1, R: 0, B: 0, L: 0.2 }) } })
  let el = readSlide(d, S)!.elements.find((e) => e.id === id)!
  assert.equal(el.props.src, '/uploads/a.png')
  assert.equal(el.props.mask, 'circle')
  assert.equal(el.props.cropL, 0.2)
  assert.equal(isEdited(readImageEdit(el.props)), true)
  updateElement(d, S, id, { props: resetProps() })
  el = readSlide(d, S)!.elements.find((e) => e.id === id)!
  assert.deepEqual(el.props, { src: '/uploads/a.png' })
})

test('replacing the source keeps mask and filters', () => {
  const d = new Y.Doc()
  initDoc(d)
  const id = addElement(d, S, img({ mask: 'rounded', fGray: 100 }))!
  updateElement(d, S, id, { props: { src: '/uploads/b.png', cropT: undefined } })
  const el = readSlide(d, S)!.elements.find((e) => e.id === id)!
  assert.equal(el.props.src, '/uploads/b.png')
  assert.equal(el.props.mask, 'rounded')
  assert.equal(el.props.fGray, 100)
})

test('copy and paste carry the edits', () => {
  const d = new Y.Doc()
  initDoc(d)
  const id = addElement(d, S, img({ mask: 'circle', fBlur: 3, cropL: 0.1 }))!
  const payload = decodeClip(encodeClip(copyElements(d, S, [id], 'page-1')!)!.json)
  assert.ok(payload.ok && payload.payload)
  const ids = pasteElements(d, S, (payload as { payload: any }).payload)
  const el = readSlide(d, S)!.elements.find((e) => e.id === ids[0])!
  assert.deepEqual([el.props.mask, el.props.fBlur, el.props.cropL], ['circle', 3, 0.1])
})

test('fitBoxToImage: a stretched box takes the image ratio around the same centre before cropping', () => {
  const fit = fitBoxToImage({ x: 100, y: 100, w: 800, h: 400, rotation: 0 }, readCrop({}), { w: 1000, h: 1000 })!
  assert.equal(fit.w, 400)
  assert.equal(fit.h, 400)
  assert.equal(fit.x + fit.w / 2, 500)
  assert.equal(fit.y + fit.h / 2, 300)
  // With an existing crop the window ratio follows the kept part.
  const c = readCrop({ cropL: 0.5 })
  const f2 = fitBoxToImage({ x: 0, y: 0, w: 800, h: 400, rotation: 0 }, c, { w: 1000, h: 1000 })!
  assert.equal(f2.w / f2.h, 0.5)
})

test('fitBoxToImage: a box already at the image ratio is left alone', () => {
  assert.equal(fitBoxToImage({ x: 0, y: 0, w: 800, h: 400 }, readCrop({}), { w: 2000, h: 1000 }), null)
})
