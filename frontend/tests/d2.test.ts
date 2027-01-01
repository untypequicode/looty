// Diagrammes D2 avec le vrai moteur : rendu hors ligne, palette du style, et SVG qui ne charge rien d'extérieur.
import test, { after } from 'node:test'
import assert from 'node:assert/strict'
import { JSDOM } from 'jsdom'

const dom = new JSDOM('<!doctype html><html><body></body></html>', { url: 'https://looty.test/' })
Object.defineProperty(globalThis, 'window', { value: dom.window, configurable: true, writable: true })
Object.defineProperty(globalThis, 'document', { value: dom.window.document, configurable: true, writable: true })

const { renderD2, d2Error } = await import('../app/editor/d2.ts')
const { sanitizeD2 } = await import('../app/editor/sanitizeSvg.ts')
const { BUILTIN_STYLES } = await import('../app/editor/diagramStyles.ts')
const style = BUILTIN_STYLES[0]!
const parse = (html: string) => new JSDOM(`<body>${html}</body>`).window.document.body

// Le worker du moteur garderait le processus de test ouvert.
after(() => setTimeout(() => process.exit(), 50).unref())

test('a D2 diagram is drawn with the palette of the style, in both themes', async () => {
  const light = await renderD2('a', 'web -> srv.api: HTTPS\nsrv.db: { shape: cylinder }\nnote: |md\n  # Titre\n|', false, style)
  for (const c of [style.light.text, style.light.border, style.light.edge, style.light.node]) assert.ok(light.svg.includes(c), c)
  assert.match(light.svg, /url\(data:font\/woff2;base64,/)
  assert.equal(light.blocked, false)
  const root = parse(light.svg).querySelector('svg')!
  assert.match(root.getAttribute('style') ?? '', /max-width: \d+px/)
  const dark = await renderD2('b', 'a -> b', true, style)
  assert.ok(dark.svg.includes(style.dark.background) && !dark.svg.includes(style.light.background))
  const sketch = await renderD2('c', 'a -> b', false, BUILTIN_STYLES.find((s) => s.id === 'croquis')!)
  assert.ok(sketch.svg.length > light.svg.length)
})

test('nothing in a D2 diagram reaches another site', async () => {
  const { svg, blocked } = await renderD2('x', 'logo: { shape: image; icon: https://evil.test/p.png }\nlocal: { shape: image; icon: /uploads/u/1/logo.png }\na.link: "https://evil.test/a"\na.tooltip: Bulle', false, style)
  assert.equal(blocked, true)
  const body = parse(svg)
  assert.equal(body.querySelectorAll('a, script, foreignObject img').length, 0)
  assert.deepEqual([...body.querySelectorAll('image')].map((i) => i.getAttribute('href')), ['/uploads/u/1/logo.png'])
  assert.ok(![...body.querySelectorAll('*')].some((el) => [...el.attributes].some((a) => a.name !== 'xmlns' && /evil\.test|javascript:/.test(a.value))))
})

test('a forged font rule cannot load a file', () => {
  const css = '<style>@import url(https://evil.test/a.css);@font-face{font-family:x;src:url(https://evil.test/f.woff2)}@font-face{font-family:y;src:url(data:font/woff2;base64,AAAA),url(https://evil.test/g)}.a{background:url(//evil.test/p)}</style>'
  const { svg } = sanitizeD2(`<svg viewBox="0 0 10 10"><svg class="d2-1 d2-svg">${css}</svg></svg>`, '#123456')
  assert.ok(!svg.includes('evil.test'), svg)
  assert.ok(svg.includes('url(data:font/woff2;base64,AAAA)'))
})

test('attributes cannot load a file either', () => {
  const { svg } = sanitizeD2('<svg viewBox="0 0 10 10"><rect fill="url(https://evil.test/f#x)" filter="url(//evil.test/g)" stroke="url(#own)" clip-path="url(#clip)"/><foreignObject><table background="https://evil.test/b"><tr><td>x</td></tr></table><video src="https://evil.test/v"></video></foreignObject></svg>', '#123456')
  assert.ok(!svg.includes('evil.test'), svg)
  assert.ok(svg.includes('url(#own)') && svg.includes('url(#clip)'))
})

test('compiler errors read as line, column and message', async () => {
  await assert.rejects(renderD2('e', 'a: {', false, style), /^Error: 1:4: maps must be terminated/)
  await assert.rejects(renderD2('f', 'x: @secret', false, style), /failed to import/)
  assert.equal(d2Error('boom'), 'boom')
})
