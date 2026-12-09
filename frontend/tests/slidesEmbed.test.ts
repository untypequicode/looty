// node --test frontend/tests/slidesEmbed.test.ts
// Intégrations de diapositives (ADR 0023, issue #496) : adresses admises, propriétés, plan, presse-papiers, Markdown, accessibilité.
import test from 'node:test'
import assert from 'node:assert/strict'
import * as Y from 'yjs'
import {
  cleanEmbedProps, embedLabel, embedLink, embedPage, embedText, embedVideo, pageExcerpt, pageKindOf, pagePath, parseVideo,
} from '../app/slides/embed.ts'
import { checkSlide } from '../app/slides/a11yCheck.ts'
import { copyElements, decodeClip, encodeClip, clipImageSources, pasteElements, remapImages } from '../app/slides/clipboard.ts'
import { deckToMarkdown } from '../app/slides/markdown.ts'
import { INITIAL_SLIDE_ID, SLIDES_SCHEMA, addElement, initDoc, outline, readSlide, updateElement } from '../app/slides/model.ts'

const S = INITIAL_SLIDE_ID
const box = { x: 100, y: 100, w: 960, h: 540 }
const WS = '11111111-1111-4111-8111-111111111111'
const PG = '22222222-2222-4222-8222-222222222222'

function deck() {
  const d = new Y.Doc()
  initDoc(d)
  return d
}

test('adding an embed does not change the schema version (additive type)', () => {
  assert.equal(SLIDES_SCHEMA, 2)
  const d = deck()
  const id = addElement(d, S, { type: 'embed', ...box, props: { kind: 'video', src: '/uploads/a.mp4' } })
  assert.ok(id)
  assert.equal(readSlide(d, S)!.elements[0]!.type, 'embed')
})

test('video addresses: uploaded files, direct links and the two platforms only', () => {
  const ok = (v: string) => { const r = parseVideo(v); assert.ok(r.ok, v); return r.ok ? r.source : null }
  assert.equal(ok('/uploads/abc-123.mp4')!.type, 'file')
  assert.equal(ok('https://example.org/a/talk.webm?x=1')!.type, 'url')
  assert.equal(ok('https://example.org/a/talk.webm?x=1')!.host, 'example.org')
  const yt = ok('https://www.youtube.com/watch?v=dQw4w9WgXcQ')!
  assert.equal(yt.type === 'platform' && yt.embedUrl, 'https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ')
  const vi = ok('https://vimeo.com/123456')!
  assert.equal(vi.type === 'platform' && vi.embedUrl, 'https://player.vimeo.com/video/123456?dnt=1')
  for (const bad of ['', '   ', 'javascript:alert(1)', 'data:video/mp4;base64,AAAA', 'ftp://example.org/a.mp4', 'https://example.org/page.html', '/uploads/../etc/a.mp4', '/uploads/a.png', 'https://evil.example/watch?v=dQw4w9WgXcQ', `https://example.org/${'a'.repeat(600)}.mp4`]) {
    assert.equal(parseVideo(bad).ok, false, bad)
  }
  assert.equal((parseVideo('') as { reason: string }).reason, 'empty')
})

test('embed props are read back only when valid', () => {
  assert.equal(embedVideo({ kind: 'video', src: 'javascript:alert(1)' }), null)
  assert.equal(embedVideo({ kind: 'page', src: '/uploads/a.mp4' }), null)
  assert.deepEqual(embedPage({ kind: 'page', ws: WS, pageId: PG }), { ws: WS, id: PG })
  assert.equal(embedPage({ kind: 'page', ws: 'nope', pageId: PG }), null)
  assert.equal(pagePath({ ws: WS, id: PG }), `/w/${WS}/doc/${PG}`)
  assert.equal(embedLink({ kind: 'video', src: 'https://example.org/a.mp4' }), 'https://example.org/a.mp4')
  assert.equal(embedLink({ kind: 'page', ws: WS, pageId: PG }), `/w/${WS}/doc/${PG}`)
  assert.equal(embedLabel({ props: { kind: 'video', src: '/uploads/clip.mp4' }, alt: '' }), 'clip.mp4')
  assert.equal(embedLabel({ props: { kind: 'video', src: '/uploads/clip.mp4', title: 'Demo' }, alt: '' }), 'Demo')
  assert.equal(embedLabel({ props: { kind: 'video', src: '/uploads/clip.mp4', title: 'Demo' }, alt: 'Alt' }), 'Alt')
})

test('cleaning embed props keeps only the known fields', () => {
  assert.deepEqual(cleanEmbedProps({ kind: 'video', src: '/uploads/a.mp4', title: ' T ', extra: 'x' }), { kind: 'video', src: '/uploads/a.mp4', title: 'T' })
  assert.deepEqual(cleanEmbedProps({ kind: 'page', ws: WS, pageId: PG, src: 'https://evil.example' }), { kind: 'page', ws: WS, pageId: PG })
  assert.equal(cleanEmbedProps({ kind: 'video', src: 'https://evil.example/' }), null)
  assert.equal(cleanEmbedProps({ kind: 'iframe', src: 'https://evil.example/' }), null)
  assert.equal(cleanEmbedProps({ kind: 'page', ws: WS }), null)
})

test('page excerpts are plain text, bounded', () => {
  assert.equal(pageExcerpt('<h1>Plan</h1><p>Hello&nbsp;&amp; <b>bye</b></p><script>alert(1)</script>'), 'Plan Hello & bye')
  assert.equal(pageExcerpt(null), '')
  assert.ok(pageExcerpt('x'.repeat(1000)).length <= 240)
  assert.equal(pageKindOf({ project_id: 'p', default_view: 'doc' }), 'project')
  assert.equal(pageKindOf({ default_view: 'slides' }), 'slides')
  assert.equal(pageKindOf({ default_view: 'canvas' }), 'canvas')
  assert.equal(pageKindOf({}), 'doc')
})

test('the outline carries the title and the external address, never a page id or an upload name', () => {
  const d = deck()
  addElement(d, S, { type: 'embed', ...box, alt: 'Recording', props: { kind: 'video', src: 'https://example.org/talk.mp4', title: 'Opening talk' } })
  addElement(d, S, { type: 'embed', ...box, props: { kind: 'video', src: '/uploads/secret-name.mp4' } })
  addElement(d, S, { type: 'embed', ...box, props: { kind: 'page', ws: WS, pageId: PG, title: 'Budget' } })
  const text = outline(d)
  assert.equal(text, '## 1\nOpening talk\nhttps://example.org/talk.mp4\nRecording\nBudget')
  assert.equal(embedText({ props: { kind: 'video', src: '/uploads/a.mp4' }, alt: '' }), '')
})

test('clipboard: embeds survive a copy and paste, invalid ones are dropped, uploaded videos are listed for re-hosting', () => {
  const d = deck()
  const v = addElement(d, S, { type: 'embed', ...box, alt: 'Clip', props: { kind: 'video', src: '/uploads/a.mp4', title: 'Clip' } })!
  const p = addElement(d, S, { type: 'embed', ...box, props: { kind: 'page', ws: WS, pageId: PG, title: 'Budget' } })!
  const payload = copyElements(d, S, [v, p], 'page-1')!
  const enc = encodeClip(payload)!
  const dec = decodeClip(enc.json)
  assert.ok(dec.ok)
  if (!dec.ok) return
  assert.equal(dec.payload.elements.length, 2)
  assert.deepEqual(clipImageSources(dec.payload), ['/uploads/a.mp4'])
  const remapped = remapImages(dec.payload, new Map([['/uploads/a.mp4', '/uploads/b.mp4']]))
  const d2 = deck()
  const ids = pasteElements(d2, S, remapped)
  assert.equal(ids.length, 2)
  const els = readSlide(d2, S)!.elements
  assert.equal(els.find((e) => e.props.kind === 'video')!.props.src, '/uploads/b.mp4')
  assert.equal(els.find((e) => e.props.kind === 'page')!.props.pageId, PG)
  // Un élément dont le téléversement a échoué disparaît.
  assert.equal(remapImages(dec.payload, new Map([['/uploads/a.mp4', null]])).elements.length, 1)

  const forged = JSON.parse(enc.json)
  forged.elements[0].props = { kind: 'video', src: 'https://evil.example/page', onload: 'x' }
  const bad = decodeClip(JSON.stringify(forged))
  assert.ok(bad.ok && bad.payload.elements.length === 1 && bad.payload.elements[0]!.type === 'embed' && bad.payload.elements[0]!.props.kind === 'page')
})

test('markdown export writes an embed as a link', () => {
  const d = deck()
  addElement(d, S, { type: 'embed', ...box, alt: 'Demo [1]', props: { kind: 'video', src: 'https://example.org/demo.mp4' } })
  addElement(d, S, { type: 'embed', ...box, props: { kind: 'page', ws: WS, pageId: PG, title: 'Budget' } })
  const md = deckToMarkdown(d)
  assert.match(md, /\[Demo 1\]\(https:\/\/example\.org\/demo\.mp4\)/)
  assert.match(md, new RegExp(`\\[Budget\\]\\(/w/${WS}/doc/${PG}\\)`))
})

test('accessibility: a video without a title is an error, a titled one and a page are fine', () => {
  const d = deck()
  const v = addElement(d, S, { type: 'embed', ...box, props: { kind: 'video', src: '/uploads/a.mp4' } })!
  addElement(d, S, { type: 'embed', ...box, y: 700, props: { kind: 'page', ws: WS, pageId: PG } })
  const rules = () => checkSlide(d, readSlide(d, S)!).filter((w) => w.rule === 'embedTitle')
  assert.equal(rules().length, 1)
  assert.equal(rules()[0]!.elementId, v)
  updateElement(d, S, v, { alt: 'Opening talk' })
  assert.equal(rules().length, 0)
})
