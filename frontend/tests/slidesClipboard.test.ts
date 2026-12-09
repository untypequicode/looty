// node --test frontend/tests/slidesClipboard.test.ts
// Presse-papiers des présentations (ADR 0023, issue #495) : aller-retour, identifiants recréés, limites, version, entrée malveillante.
import test from 'node:test'
import assert from 'node:assert/strict'
import * as Y from 'yjs'
import {
  CLIP_MARKER, MAX_CLIP_CHARS, clipImageSources, copyElements, copySlides, decodeClip, encodeClip, pasteElements, pasteSlides, remapImages, type ClipPayload,
} from '../app/slides/clipboard.ts'
import {
  INITIAL_SLIDE_ID, MAX_ELEMENTS, MAX_SLIDES, MAX_TEXT, addElement, fragmentText, groupElements, initDoc, listSlides, readSlide, readSource, readTable, setCell, slidesOf, textOf, updateElement,
} from '../app/slides/model.ts'

const S = INITIAL_SLIDE_ID
const box = { x: 10, y: 20, w: 300, h: 120 }

function deck() {
  const doc = new Y.Doc()
  initDoc(doc)
  return doc
}

/** Une diapositive avec un texte, un tableau, un code, une formule, une image et deux formes groupées. */
function filled() {
  const doc = deck()
  const text = addElement(doc, S, { type: 'text', ...box, text: 'Bonjour\nle monde', props: { fontSize: 40 }, alt: 'Titre' })!
  const table = addElement(doc, S, { type: 'table', ...box, rows: 2, cols: 2, props: { header: true } })!
  const t = readTable(doc, S, table)!
  setCell(doc, S, table, t.rowIds[0]!, t.colIds[1]!, 'Note')
  const code = addElement(doc, S, { type: 'code', ...box, text: 'const a = 1', props: { language: 'javascript' } })!
  const math = addElement(doc, S, { type: 'math', ...box, text: '\\frac{a}{b}', props: {} })!
  const image = addElement(doc, S, { type: 'image', ...box, alt: 'Un chat', props: { src: '/uploads/abc-123.png' } })!
  const r1 = addElement(doc, S, { type: 'rect', ...box, props: { fill: 'indigo' } })!
  const r2 = addElement(doc, S, { type: 'ellipse', ...box, props: { fill: 'teal' } })!
  const gid = groupElements(doc, S, [r1, r2])!
  return { doc, ids: { text, table, code, math, image, r1, r2 }, gid }
}

const roundTrip = (p: ClipPayload) => {
  const enc = encodeClip(p)!
  const viaMime = decodeClip(enc.json)
  const viaText = decodeClip(enc.text)
  assert.ok(viaMime.ok && viaText.ok)
  assert.deepEqual(viaMime.payload, viaText.payload)
  return viaMime.payload
}

test('elements survive a round trip into another presentation with new ids', () => {
  const { doc, ids } = filled()
  const all = Object.values(ids)
  const payload = roundTrip(copyElements(doc, S, all, 'page-a')!)
  const other = deck()
  const made = pasteElements(other, S, payload)
  assert.equal(made.length, all.length)
  const src = readSlide(doc, S)!.elements
  const dst = readSlide(other, S)!.elements
  assert.equal(dst.length, src.length)
  for (const e of dst) assert.ok(!all.includes(e.id), 'ids are recreated')
  assert.deepEqual(dst.map((e) => e.type), src.map((e) => e.type), 'stacking order kept')
  const by = (type: string) => dst.find((e) => e.type === type)!
  assert.equal(fragmentText(textOf(other, S, by('text').id)!), 'Bonjour\nle monde')
  assert.equal(by('text').alt, 'Titre')
  assert.equal(by('text').props.fontSize, 40)
  assert.equal(readTable(other, S, by('table').id)!.cells[0]![1], 'Note')
  assert.equal(readSource(other, S, by('code').id), 'const a = 1')
  assert.equal(by('code').props.language, 'javascript')
  assert.equal(readSource(other, S, by('math').id), '\\frac{a}{b}')
  assert.equal(by('image').props.src, '/uploads/abc-123.png')
})

test('rich text marks and headings are kept', () => {
  const doc = deck()
  const id = addElement(doc, S, { type: 'text', ...box })!
  const f = textOf(doc, S, id)!
  const h = new Y.XmlElement('heading')
  f.push([h])
  h.setAttribute('level', 2 as any)
  const tx = new Y.XmlText()
  h.push([tx])
  tx.insert(0, 'Gras', { bold: {} })
  tx.insert(4, ' lien', { link: { href: 'https://looty.example/x' } })
  const other = deck()
  pasteElements(other, S, roundTrip(copyElements(doc, S, [id], 'p')!))
  const el = readSlide(other, S)!.elements[0]!
  const heading = textOf(other, S, el.id)!.toArray()[0] as Y.XmlElement
  assert.equal(heading.nodeName, 'heading')
  assert.equal(Number(heading.getAttribute('level')), 2)
  const delta = (heading.toArray()[0] as Y.XmlText).toDelta()
  assert.equal(delta[0].insert, 'Gras')
  assert.ok(delta[0].attributes.bold)
  assert.equal(delta[1].attributes.link.href, 'https://looty.example/x')
})

test('formulas in a text box keep their LaTeX source through copy and paste (#554)', () => {
  const doc = deck()
  const id = addElement(doc, S, { type: 'text', ...box })!
  const f = textOf(doc, S, id)!
  const p = new Y.XmlElement('paragraph')
  f.push([p])
  const a = new Y.XmlText()
  const m = new Y.XmlElement('mathInline')
  p.push([a, m])
  a.insert(0, 'Energy ')
  const src = new Y.XmlText()
  m.push([src])
  src.insert(0, 'E=mc^2')
  const block = new Y.XmlElement('mathBlock')
  f.push([block])
  const bs = new Y.XmlText()
  block.push([bs])
  bs.insert(0, '\\frac{a}{b}')
  const other = deck()
  pasteElements(other, S, roundTrip(copyElements(doc, S, [id], 'p')!))
  const el = readSlide(other, S)!.elements[0]!
  const pasted = textOf(other, S, el.id)!
  assert.equal(fragmentText(pasted), 'Energy $E=mc^2$\n$$\\frac{a}{b}$$')
  const inline = (pasted.toArray()[0] as Y.XmlElement).toArray()[1] as Y.XmlElement
  assert.equal(inline.nodeName, 'mathInline')
  assert.equal((pasted.toArray()[1] as Y.XmlElement).nodeName, 'mathBlock')
})

test('a group is recreated with a new group id, locked elements stay locked', () => {
  const { doc, ids, gid } = filled()
  updateElement(doc, S, ids.r1, { locked: true })
  const other = deck()
  pasteElements(other, S, roundTrip(copyElements(doc, S, [ids.r1, ids.r2], 'p')!))
  const els = readSlide(other, S)!.elements
  assert.equal(els.length, 2)
  assert.ok(els[0]!.groupId && els[0]!.groupId === els[1]!.groupId)
  assert.notEqual(els[0]!.groupId, gid)
  assert.equal(els.filter((e) => e.locked).length, 1)
})

test('pasting on the same slide with an offset moves the copies', () => {
  const { doc, ids } = filled()
  const made = pasteElements(doc, S, roundTrip(copyElements(doc, S, [ids.r1], 'p')!), 24, 24)
  const e = readSlide(doc, S)!.elements.find((x) => x.id === made[0])!
  assert.equal(e.x, box.x + 24)
  assert.equal(e.y, box.y + 24)
})

test('whole slides round trip with background, notes and elements', () => {
  const { doc } = filled()
  slidesOf(doc).get(S)!.set('background', '#112233')
  ;(slidesOf(doc).get(S)!.get('notes') as Y.Text).insert(0, 'Mes notes')
  const other = deck()
  const made = pasteSlides(other, S, roundTrip(copySlides(doc, [S], 'p')!))
  assert.equal(made.length, 1)
  const slides = listSlides(other)
  assert.equal(slides.length, 2)
  assert.equal(slides[1]!.id, made[0])
  assert.equal(slides[1]!.background, '#112233')
  assert.equal(slides[1]!.notes, 'Mes notes')
  assert.equal(slides[1]!.elements.length, 7)
})

test('slides pasted keep their order and cannot exceed the slide limit', () => {
  const doc = deck()
  const p = copySlides(doc, [S], 'p')!
  p.slides = Array.from({ length: 3 }, (_, i) => ({ ...p.slides[0]!, notes: `n${i}` }))
  const made = pasteSlides(doc, S, p)
  assert.deepEqual(listSlides(doc).map((s) => s.notes), ['', 'n0', 'n1', 'n2'])
  assert.equal(made.length, 3)
  const big = copySlides(doc, [S], 'p')!
  big.slides = Array.from({ length: MAX_SLIDES + 5 }, () => big.slides[0]!)
  assert.equal(pasteSlides(deck(), S, big).length, MAX_SLIDES - 1)
})

test('pasting stops at the element limit of the slide', () => {
  const doc = deck()
  for (let i = 0; i < MAX_ELEMENTS - 1; i++) addElement(doc, S, { type: 'rect', ...box })
  const { doc: src, ids } = filled()
  const made = pasteElements(doc, S, copyElements(src, S, Object.values(ids), 'p')!)
  assert.equal(made.length, 1)
  assert.equal(readSlide(doc, S)!.elements.length, MAX_ELEMENTS)
})

test('the plain text fallback starts with the marker', () => {
  const { doc, ids } = filled()
  const enc = encodeClip(copyElements(doc, S, [ids.text], 'p')!)!
  assert.ok(enc.text.startsWith(`${CLIP_MARKER}\n{`))
  assert.ok(enc.json.startsWith('{'))
})

test('text that is not a Looty payload is reported as such', () => {
  for (const raw of ['', 'hello', 'a,b\n1,2', '[1,2,3]', '{"foo":1}', '{ "app": "other" }']) {
    const r = decodeClip(raw)
    assert.equal(r.ok, false, raw)
    assert.equal((r as { reason: string }).reason, 'not-looty', raw)
  }
})

test('a newer version is refused, an invalid one too', () => {
  const { doc, ids } = filled()
  const p = copyElements(doc, S, [ids.text], 'p')!
  assert.deepEqual(decodeClip(JSON.stringify({ ...p, v: 2 })), { ok: false, reason: 'newer' })
  assert.deepEqual(decodeClip(`LOOTY-SLIDES/9\n{}`), { ok: false, reason: 'newer' })
  assert.deepEqual(decodeClip(JSON.stringify({ ...p, v: 0 })), { ok: false, reason: 'invalid' })
  assert.deepEqual(decodeClip(JSON.stringify({ ...p, kind: 'other' })), { ok: false, reason: 'invalid' })
  assert.deepEqual(decodeClip(`${CLIP_MARKER}\n{not json`), { ok: false, reason: 'invalid' })
  assert.deepEqual(decodeClip(JSON.stringify({ ...p, elements: [] })), { ok: false, reason: 'invalid' })
})

test('an oversized payload is rejected before parsing', () => {
  assert.deepEqual(decodeClip(`${CLIP_MARKER}\n{"app":"looty-slides","pad":"${'x'.repeat(MAX_CLIP_CHARS)}"}`), { ok: false, reason: 'too-large' })
})

test('limits of the decision are enforced on decode', () => {
  const { doc, ids } = filled()
  const p = copyElements(doc, S, [ids.text], 'p')!
  const tooMany = { ...p, elements: Array.from({ length: MAX_ELEMENTS + 1 }, () => p.elements[0]) }
  assert.deepEqual(decodeClip(JSON.stringify(tooMany)), { ok: false, reason: 'too-large' })
  const slides = { ...p, kind: 'slides', elements: [], slides: Array.from({ length: MAX_SLIDES + 1 }, () => ({ background: 'default', layout: 'blank', notes: '', section: '', elements: [] })) }
  assert.deepEqual(decodeClip(JSON.stringify(slides)), { ok: false, reason: 'too-large' })
  const manyEls = { ...p, kind: 'slides', elements: [], slides: Array.from({ length: 8 }, () => ({ background: 'default', layout: 'blank', notes: '', section: '', elements: Array.from({ length: 450 }, () => p.elements[0]) })) }
  assert.deepEqual(decodeClip(JSON.stringify(manyEls)), { ok: false, reason: 'too-large' })
  const long = decodeClip(JSON.stringify({ ...p, elements: [{ type: 'code', x: 0, y: 0, w: 5, h: 5, source: 'x'.repeat(MAX_TEXT * 3) }] }))
  assert.ok(long.ok && long.payload.elements[0]!.source!.length === MAX_TEXT)
  const table = decodeClip(JSON.stringify({ ...p, elements: [{ type: 'table', x: 0, y: 0, w: 5, h: 5, cells: Array.from({ length: 100 }, () => Array.from({ length: 50 }, () => 'y'.repeat(900))) }] }))
  assert.ok(table.ok)
  const cells = table.payload.elements[0]!.cells!
  assert.equal(cells.length, 40)
  assert.equal(cells[0]!.length, 12)
  assert.equal(cells[0]![0]!.length, 500)
})

test('malicious content is dropped or neutralised', () => {
  const evil = JSON.stringify({
    app: 'looty-slides', v: 1, kind: 'elements', page: 'x', slide: 'y', size: { w: 1, h: 1 }, slides: [],
    elements: [
      { type: 'image', x: 0, y: 0, w: 10, h: 10, props: { src: 'https://evil.example/a.png' } },
      { type: 'image', x: 0, y: 0, w: 10, h: 10, props: { src: 'javascript:alert(1)' } },
      { type: 'image', x: 0, y: 0, w: 10, h: 10, props: { src: '/uploads/../../etc/passwd' } },
      { type: 'script', x: 0, y: 0, w: 10, h: 10 },
      { type: 'group', x: 0, y: 0, w: 10, h: 10 },
      JSON.parse('{"type":"rect","x":1e308,"y":"NaN","w":-5,"h":"a","rotation":99999,"props":{"__proto__":{"polluted":true},"constructor":"x","fill":"indigo","a b":1,"nested":{"a":1}}}'),
      { type: 'text', x: 0, y: 0, w: 10, h: 10, text: [{ n: 'script', c: [{ d: [{ t: 'x' }] }] }, { n: 'paragraph', c: [{ d: [{ t: 'ok', l: 'javascript:alert(1)', b: 1 }] }] }] },
      'string', null, 42,
    ],
  })
  const r = decodeClip(evil)
  assert.ok(r.ok)
  const els = r.payload.elements
  assert.equal(els.length, 2)
  const rect = els[0]!
  assert.equal(rect.type, 'rect')
  assert.equal(rect.x, 100000)
  assert.equal(rect.y, 0)
  assert.equal(rect.w, 1)
  assert.equal(rect.rotation, 360)
  assert.deepEqual(rect.props, { fill: 'indigo' })
  assert.equal(({} as any).polluted, undefined)
  const text = els[1]!.text!
  assert.equal(text.length, 1)
  const run = ((text[0] as any).c[0] as any).d[0]
  assert.deepEqual(run, { t: 'ok', b: 1 })
  // Les éléments collés n'ont que des noeuds connus.
  const doc = deck()
  pasteElements(doc, S, r.payload)
  assert.equal(readSlide(doc, S)!.elements.length, 2)
})

test('text nesting and size are bounded', () => {
  let node: any = { d: [{ t: 'deep' }] }
  for (let i = 0; i < 50; i++) node = { n: 'blockquote', c: [node] }
  const r = decodeClip(JSON.stringify({ app: 'looty-slides', v: 1, kind: 'elements', elements: [{ type: 'text', x: 0, y: 0, w: 5, h: 5, text: [node, { n: 'paragraph', c: [{ d: [{ t: 'y'.repeat(MAX_TEXT * 2) }] }] }] }] }))
  assert.ok(r.ok)
  let depth = 0
  for (let n: any = r.payload.elements[0]!.text![0]; n?.c?.length; n = n.c[0]) depth++
  assert.ok(depth <= 9)
  const total = JSON.stringify(r.payload.elements[0]!.text).match(/y+/)?.[0].length ?? 0
  assert.ok(total <= MAX_TEXT)
})

test('attachments: image sources are listed and remapped, failed ones dropped', () => {
  const { doc, ids } = filled()
  const p = roundTrip(copyElements(doc, S, [ids.image, ids.r1], 'a')!)
  assert.deepEqual(clipImageSources(p), ['/uploads/abc-123.png'])
  const moved = remapImages(p, new Map([['/uploads/abc-123.png', '/uploads/new-456.png']]))
  assert.equal(moved.elements.find((e) => e.type === 'image')!.props.src, '/uploads/new-456.png')
  assert.equal(p.elements.find((e) => e.type === 'image')!.props.src, '/uploads/abc-123.png', 'the input is not mutated')
  const dropped = remapImages(p, new Map([['/uploads/abc-123.png', null]]))
  assert.equal(dropped.elements.length, 1)
  assert.equal(remapImages(p, new Map()).elements.length, 2)
})
