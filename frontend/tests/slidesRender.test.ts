// node --test frontend/tests/slidesRender.test.ts
import test from 'node:test'
import assert from 'node:assert/strict'
import * as Y from 'yjs'
import { fragmentHtml, safeHref, slideColor } from '../app/slides/render.ts'
import { addElement, fragmentText, initDoc, outline, slideIds, textOf } from '../app/slides/model.ts'
import { BLOCK_TYPED, INLINE_PASTED, INLINE_TYPED } from '../app/slides/mathSyntax.ts'

// --- Formules LaTeX dans le texte (#554) ---

function withFormulas() {
  const d = new Y.Doc()
  initDoc(d)
  const s = slideIds(d)[0]!
  const id = addElement(d, s, { type: 'text', x: 0, y: 0, w: 10, h: 10 })!
  const f = textOf(d, s, id)!
  const p = new Y.XmlElement('paragraph')
  f.push([p])
  const a = new Y.XmlText()
  const m = new Y.XmlElement('mathInline')
  const b = new Y.XmlText()
  p.push([a, m, b])
  a.insert(0, 'Energy ')
  const src = new Y.XmlText()
  m.push([src])
  src.insert(0, 'a<b & \\frac{1}{2}')
  b.insert(0, ' holds')
  const block = new Y.XmlElement('mathBlock')
  f.push([block])
  const bs = new Y.XmlText()
  block.push([bs])
  bs.insert(0, '\\int_0^1 x\\,dx')
  f.push([new Y.XmlElement('mathInline')])
  return { d, f, s, id }
}

test('formulas render through the given renderer, with their LaTeX source escaped by default', () => {
  const { f } = withFormulas()
  assert.equal(
    fragmentHtml(f),
    '<p>Energy <span class="sm-src">$a&lt;b &amp; \\frac{1}{2}$</span> holds</p><div class="sm-src">$$\\int_0^1 x\\,dx$$</div>',
  )
  const calls: [string, boolean][] = []
  const html = fragmentHtml(f, (src, display) => { calls.push([src, display]); return display ? '<div>B</div>' : '<i>I</i>' })
  assert.equal(html, '<p>Energy <i>I</i> holds</p><div>B</div>')
  assert.deepEqual(calls, [['a<b & \\frac{1}{2}', false], ['\\int_0^1 x\\,dx', true]])
})

test('the text of a slide keeps the LaTeX source of formulas', () => {
  const { d, f } = withFormulas()
  assert.equal(fragmentText(f), 'Energy $a<b & \\frac{1}{2}$ holds\n$$\\int_0^1 x\\,dx$$')
  assert.match(outline(d), /Energy \$a<b & \\frac\{1\}\{2\}\$ holds\n\$\$\\int_0\^1 x\\,dx\$\$/)
})

test('typing and pasting rules only turn real formulas into formula nodes', () => {
  const typed = (s: string) => INLINE_TYPED.exec(s)?.[1]
  assert.equal(typed('Energy $E=mc^2$'), 'E=mc^2')
  assert.equal(typed('$x$'), 'x')
  assert.equal(typed('costs $5 and $'), undefined, 'a space before the closing dollar')
  assert.equal(typed('costs $ 5$'), undefined, 'a space after the opening dollar')
  assert.equal(typed('costs \\$5 and 6$'), undefined, 'an escaped dollar stays a dollar')
  assert.equal(typed('$$x$'), undefined)
  assert.equal(BLOCK_TYPED.exec('$$\\frac{a}{b}$$')?.[1], '\\frac{a}{b}')
  assert.equal(BLOCK_TYPED.exec('a $$x$$'), null)
  const pasted = [...'a $x$ b \\$5 and $6 c $y_1$'.matchAll(INLINE_PASTED)].map((m) => m[1])
  assert.deepEqual(pasted, ['x', 'y_1'])
})

test('colors resolve palette keys, hex values and fall back for anything else', () => {
  assert.equal(slideColor('blue', 'x'), 'var(--pal-blue)')
  assert.equal(slideColor('#12ab9F', 'x'), '#12ab9F')
  assert.equal(slideColor('none', 'x'), 'transparent')
  assert.equal(slideColor('default', 'fb'), 'fb')
  assert.equal(slideColor('url(javascript:1)', 'fb'), 'fb')
  assert.equal(slideColor(undefined, 'fb'), 'fb')
})

test('links keep http, mailto and relative targets only', () => {
  assert.equal(safeHref('https://a.org'), 'https://a.org')
  assert.equal(safeHref('/doc/1'), '/doc/1')
  assert.equal(safeHref('javascript:alert(1)'), null)
  assert.equal(safeHref(3), null)
})

test('rich text becomes escaped html with marks, headings and lists', () => {
  const d = new Y.Doc()
  initDoc(d)
  const s = slideIds(d)[0]!
  const id = addElement(d, s, { type: 'text', x: 0, y: 0, w: 10, h: 10, text: 'a <b> & "c"\n' })!
  const f = textOf(d, s, id)!
  assert.equal(fragmentHtml(f), '<p>a &lt;b&gt; &amp; &quot;c&quot;</p><p><br></p>')
  const h = new Y.XmlElement('heading')
  h.setAttribute('level', '2')
  const t = new Y.XmlText()
  f.push([h])
  h.push([t])
  t.insert(0, 'Title', { bold: {}, link: { href: 'javascript:x' } })
  assert.match(fragmentHtml(f), /<h2><strong>Title<\/strong><\/h2>$/)
  const ul = new Y.XmlElement('bulletList')
  const li = new Y.XmlElement('listItem')
  const p = new Y.XmlElement('paragraph')
  f.push([ul])
  ul.push([li])
  li.push([p])
  const x = new Y.XmlText()
  p.push([x])
  x.insert(0, 'item', { italic: {}, link: { href: 'https://ok.org' } })
  assert.match(fragmentHtml(f), /<ul><li><p><a href="https:\/\/ok.org" rel="noopener noreferrer nofollow"><em>item<\/em><\/a><\/p><\/li><\/ul>$/)
})
