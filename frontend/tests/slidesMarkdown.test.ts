// node --test frontend/tests/slidesMarkdown.test.ts
// Export et import d'un plan Markdown (ADR 0023, issue #497).
import test from 'node:test'
import assert from 'node:assert/strict'
import * as Y from 'yjs'
import {
  MAX_CELL_TEXT, MAX_SLIDES, MAX_TABLE_COLS, MAX_TABLE_ROWS, MAX_TEXT, SLIDE_H, INITIAL_SLIDE_ID, addElement, initDoc, listSlides, readSource, readTable, textOf, createUndo,
} from '../app/slides/model.ts'
import { deckToMarkdown, escapeInline, hasTruncation, importMarkdown, mathInlineMd, parseInline, parseOutline, tableToMarkdown } from '../app/slides/markdown.ts'

const SAMPLE = `# Introduction

Welcome to **Looty** and its *slides* with \`code\` and a [link](https://example.com).

- First point
- Second point
  - Nested point
1. One
2. Two

> A quote

| Name | Score |
| --- | --- |
| Alice | 12 |
| Bob \\| Co | 7 |

\`\`\`ts
const a: number = 1
# not a heading
\`\`\`

$$
\\frac{a}{b}
$$

<!-- notes:
Say hello.
Second line.
-->

## Second slide

Plain text only.
`

const freshDoc = () => { const d = new Y.Doc(); initDoc(d); return d }
const textOfEl = (doc: Y.Doc, slideId: string, elId: string) => {
  const f = textOf(doc, slideId, elId)!
  return f.toString()
}

test('import creates one slide per level 1 or 2 heading with the right elements', () => {
  const doc = freshDoc()
  const report = importMarkdown(doc, SAMPLE)!
  assert.equal(report.slides, 2)
  assert.equal(hasTruncation(report), false)
  const slides = listSlides(doc)
  // The empty first slide of a new presentation is replaced, not kept.
  assert.equal(slides.length, 2)
  assert.ok(!slides.some((s) => s.id === INITIAL_SLIDE_ID))
  const first = slides[0]!
  assert.deepEqual(first.elements.map((e) => e.type), ['text', 'text', 'table', 'code', 'math'])
  assert.equal(first.notes, 'Say hello.\nSecond line.')
  const table = first.elements.find((e) => e.type === 'table')!
  assert.deepEqual(readTable(doc, first.id, table.id)!.cells, [['Name', 'Score'], ['Alice', '12'], ['Bob | Co', '7']])
  const code = first.elements.find((e) => e.type === 'code')!
  assert.equal(code.props.language, 'ts')
  assert.equal(readSource(doc, first.id, code.id), 'const a: number = 1\n# not a heading')
  const math = first.elements.find((e) => e.type === 'math')!
  assert.equal(readSource(doc, first.id, math.id), '\\frac{a}{b}')
  assert.equal(slides[1]!.elements.length, 2)
})

test('every element stays inside the slide', () => {
  const doc = freshDoc()
  importMarkdown(doc, `# Long\n\n${Array.from({ length: 40 }, (_, i) => `- line ${i} ${'word '.repeat(30)}`).join('\n')}\n\n| a |\n| - |\n| b |`)
  for (const e of listSlides(doc)[0]!.elements) {
    assert.ok(e.y >= 0 && e.y + e.h <= SLIDE_H, `${e.type} at ${e.y}+${e.h}`)
    assert.ok(e.h > 0 && e.w > 0)
  }
})

test('markdown round trip keeps title, text, list, table, code, math and notes', () => {
  const a = freshDoc()
  importMarkdown(a, SAMPLE)
  const md1 = deckToMarkdown(a)
  const b = freshDoc()
  importMarkdown(b, md1)
  const md2 = deckToMarkdown(b)
  assert.equal(md2, md1)
  assert.match(md1, /^# Introduction$/m)
  assert.match(md1, /\*\*Looty\*\*/)
  assert.match(md1, /^- Second point\n {2}- Nested point$/m)
  assert.match(md1, /^1\. One\n2\. Two$/m)
  assert.match(md1, /^> A quote$/m)
  assert.match(md1, /^\| Name \| Score \|\n\| --- \| --- \|\n\| Alice \| 12 \|\n\| Bob \\\| Co \| 7 \|$/m)
  assert.match(md1, /^```ts\nconst a: number = 1\n# not a heading\n```$/m)
  assert.match(md1, /^\$\$\n\\frac\{a\}\{b\}\n\$\$$/m)
  assert.match(md1, /^<!-- notes:\nSay hello\.\nSecond line\.\n-->$/m)
  assert.equal(listSlides(b).length, 2)
})

test('export of a hand-built slide: the largest first text is the title, order is top to bottom', () => {
  const doc = freshDoc()
  const S = INITIAL_SLIDE_ID
  addElement(doc, S, { type: 'text', x: 100, y: 600, w: 800, h: 100, text: 'Bottom text', props: { fontSize: 40 } })
  addElement(doc, S, { type: 'text', x: 100, y: 50, w: 800, h: 100, text: 'The title', props: { fontSize: 72 } })
  addElement(doc, S, { type: 'rect', x: 0, y: 0, w: 10, h: 10 })
  const t = addElement(doc, S, { type: 'table', x: 100, y: 300, w: 800, h: 200, rows: 2, cols: 2 })!
  const slide = listSlides(doc)[0]!
  assert.ok(t)
  assert.equal(deckToMarkdown(doc), '# The title\n\n|  |  |\n| --- | --- |\n|  |  |\n\nBottom text\n')
  assert.equal(slide.elements.length, 4)
})

test('a heading inside a text box does not start a slide on re-import', () => {
  const doc = freshDoc()
  const S = INITIAL_SLIDE_ID
  const id = addElement(doc, S, { type: 'text', x: 0, y: 300, w: 800, h: 100, props: { fontSize: 40 } })!
  const f = textOf(doc, S, id)!
  const h = new Y.XmlElement('heading')
  h.setAttribute('level', '2' as any)
  f.push([h])
  const t = new Y.XmlText()
  h.push([t])
  t.insert(0, 'Inner heading')
  const md = deckToMarkdown(doc)
  assert.match(md, /^\*\*Inner heading\*\*$/m)
  assert.equal(parseOutline(md).length, 1)
})

test('speaker notes containing a comment terminator survive', () => {
  const doc = freshDoc()
  importMarkdown(doc, '# A\n\n<!-- notes:\nuse --&gt; carefully\n-->\n')
  const md = deckToMarkdown(doc)
  assert.match(md, /use --&gt; carefully/)
  const again = freshDoc()
  importMarkdown(again, md)
  assert.equal(listSlides(again)[0]!.notes, 'use --> carefully')
})

test('plain text with markdown characters is escaped and restored', () => {
  assert.equal(escapeInline('2 * 3 = _6_'), '2 \\* 3 = \\_6\\_')
  const doc = freshDoc()
  const S = INITIAL_SLIDE_ID
  const id = addElement(doc, S, { type: 'text', x: 0, y: 300, w: 800, h: 100, text: '# not a title\n- not a list\n1. nor this\n2 * 3 = _6_', props: { fontSize: 40 } })!
  void id
  const md = deckToMarkdown(doc)
  const back = freshDoc()
  importMarkdown(back, md.replace(/^# \n\n/, '# T\n\n'))
  const s = listSlides(back)[0]!
  assert.equal(s.elements.length, 1)
  const all = textOfEl(back, s.id, s.elements[0]!.id)
  assert.match(all, /# not a title/)
  assert.match(all, /- not a list/)
  assert.match(all, /1\. nor this/)
  assert.match(all, /2 \* 3 = _6_/)
})

test('import appends to a presentation that already has content, and is one undo step', () => {
  const doc = freshDoc()
  addElement(doc, INITIAL_SLIDE_ID, { type: 'text', x: 0, y: 0, w: 100, h: 100, text: 'keep me' })
  const undo = createUndo(doc)
  importMarkdown(doc, '# A\n\n# B\n\n# C')
  assert.equal(listSlides(doc).length, 4)
  assert.equal(listSlides(doc)[0]!.id, INITIAL_SLIDE_ID)
  undo.undo()
  assert.equal(listSlides(doc).length, 1)
})

test('text before the first heading makes a first slide without title; no heading and no text gives nothing', () => {
  const doc = freshDoc()
  const r = importMarkdown(doc, 'Just a paragraph.\n\n## Then a slide\n')!
  assert.equal(r.slides, 2)
  assert.equal(importMarkdown(freshDoc(), ''), null)
  assert.equal(importMarkdown(freshDoc(), '   \n\n  \n'), null)
})

test('limits: slides, table size, cell and text length are cut and reported', () => {
  const many = Array.from({ length: MAX_SLIDES + 5 }, (_, i) => `# Slide ${i}`).join('\n')
  const a = freshDoc()
  const ra = importMarkdown(a, many)!
  assert.equal(listSlides(a).length, MAX_SLIDES)
  assert.equal(ra.slides, MAX_SLIDES)
  assert.ok(ra.skippedSlides >= 5)
  assert.ok(hasTruncation(ra))

  const cols = MAX_TABLE_COLS + 3
  const head = `| ${Array.from({ length: cols }, (_, i) => `h${i}`).join(' | ')} |\n| ${Array.from({ length: cols }, () => '-').join(' | ')} |`
  const rows = Array.from({ length: MAX_TABLE_ROWS + 4 }, () => `| ${Array.from({ length: cols }, () => 'x'.repeat(MAX_CELL_TEXT + 10)).join(' | ')} |`).join('\n')
  const b = freshDoc()
  const rb = importMarkdown(b, `# T\n\n${head}\n${rows}`)!
  assert.equal(rb.truncatedTables, 1)
  const s = listSlides(b)[0]!
  const tab = readTable(b, s.id, s.elements.find((e) => e.type === 'table')!.id)!
  assert.equal(tab.rowIds.length, MAX_TABLE_ROWS)
  assert.equal(tab.colIds.length, MAX_TABLE_COLS)
  assert.equal(tab.cells[1]![0]!.length, MAX_CELL_TEXT)

  const c = freshDoc()
  const rc = importMarkdown(c, `# T\n\n\`\`\`js\n${'a'.repeat(MAX_TEXT + 50)}\n\`\`\``)!
  assert.equal(rc.truncatedTexts, 1)
  const cs = listSlides(c)[0]!
  assert.equal(readSource(c, cs.id, cs.elements.find((e) => e.type === 'code')!.id).length, MAX_TEXT)
})

test('malformed input never throws and keeps what it can read', () => {
  const inputs = [
    '```js\nunclosed fence\n# still code',
    '$$\nunclosed math',
    '<!-- notes: never closed\n# looks like a heading',
    '| a | b |\n| nope\n| c',
    '# \n##\n###### deep',
    '﻿# bom\r\n\r\n- a\r\n- b\r\n',
    '**unclosed bold and *italic and [link](',
    '- \n-\n1.\n',
    '\t- tab list\n\t\t- deeper',
    '|---|---|\n|---|---|',
    '#'.repeat(5000),
  ]
  for (const md of inputs) {
    const doc = freshDoc()
    assert.doesNotThrow(() => importMarkdown(doc, md), md.slice(0, 20))
    assert.doesNotThrow(() => deckToMarkdown(doc))
  }
  const doc = freshDoc()
  importMarkdown(doc, '```js\nunclosed fence\n# still code')
  const s = listSlides(doc)[0]!
  assert.equal(readSource(doc, s.id, s.elements[0]!.id), 'unclosed fence\n# still code')
  const bom = freshDoc()
  importMarkdown(bom, '﻿# bom\r\n\r\n- a\r\n- b\r\n')
  assert.equal(listSlides(bom).length, 1)
})

test('inline marks are parsed and unknown link schemes are dropped', () => {
  assert.deepEqual(parseInline('a **b** *c* ~~d~~ `e`'), [
    { text: 'a ' }, { text: 'b', bold: true }, { text: ' ' }, { text: 'c', italic: true }, { text: ' ' }, { text: 'd', strike: true }, { text: ' ' }, { text: 'e', code: true },
  ])
  assert.ok(parseInline('[x](javascript:alert(1))').every((r) => !r.href))
  assert.deepEqual(parseInline('[x](https://a.b/c)'), [{ text: 'x', href: 'https://a.b/c' }])
  assert.deepEqual(parseInline('snake_case_name'), [{ text: 'snake_case_name' }])
})

test('tables export as GFM and a lone row of dashes is not a table', () => {
  assert.equal(tableToMarkdown([['A', 'B'], ['1', '2\n3']]), '| A | B |\n| --- | --- |\n| 1 | 2 3 |')
  assert.equal(tableToMarkdown([]), '')
  const doc = freshDoc()
  importMarkdown(doc, '# T\n\n---\n\nplain')
  assert.deepEqual(listSlides(doc)[0]!.elements.map((e) => e.type), ['text', 'text'])
})

// --- Formules LaTeX dans le texte (#554) ---

const mathPara = (doc: Y.Doc, slideId: string, id: string) => {
  const f = textOf(doc, slideId, id)!
  const p = f.toArray()[0] as Y.XmlElement
  return p.toArray().map((c) => (c instanceof Y.XmlText ? { text: c.toString() } : { math: ((c as Y.XmlElement).toArray()[0] as Y.XmlText).toString(), node: (c as Y.XmlElement).nodeName }))
}

test('inline formulas are parsed as math runs, escaped dollars and currency stay text', () => {
  assert.deepEqual(parseInline('Energy $E=mc^2$ holds'), [{ text: 'Energy ' }, { text: 'E=mc^2', math: true }, { text: ' holds' }])
  assert.deepEqual(parseInline('**bold $x_1*y*$**'), [{ text: 'bold ', bold: true }, { text: 'x_1*y*', math: true }])
  assert.deepEqual(parseInline('costs \\$5 and \\$6'), [{ text: 'costs $5 and $6' }])
  assert.deepEqual(parseInline('costs $5 and $6'), [{ text: 'costs $5 and $6' }])
  assert.deepEqual(parseInline('$ x$'), [{ text: '$ x$' }])
  assert.deepEqual(parseInline('$\\$ a$'), [{ text: '\\$ a', math: true }])
  assert.deepEqual(parseInline('`$a$`'), [{ text: '$a$', code: true }])
})

test('a slide with inline formulas round trips through Markdown', () => {
  const doc = freshDoc()
  importMarkdown(doc, '# Maths\n\nEnergy $E=mc^2$ and a price of \\$5.\n\n- item $\\frac{a}{b}$\n')
  const slide = listSlides(doc)[0]!
  const body = slide.elements.find((e) => e.type === 'text' && e.y > 200)!
  assert.deepEqual(mathPara(doc, slide.id, body.id), [{ text: 'Energy ' }, { math: 'E=mc^2', node: 'mathInline' }, { text: ' and a price of $5.' }])
  const md = deckToMarkdown(doc)
  assert.match(md, /^Energy \$E=mc\^2\$ and a price of \\\$5\.$/m)
  assert.match(md, /^- item \$\\frac\{a\}\{b\}\$$/m)
  const again = freshDoc()
  importMarkdown(again, md)
  assert.equal(deckToMarkdown(again), md)
})

test('a formula block inside a text box exports as a $$ block', () => {
  const doc = freshDoc()
  const id = addElement(doc, INITIAL_SLIDE_ID, { type: 'text', x: 100, y: 300, w: 800, h: 200, props: { fontSize: 40 } })!
  const f = textOf(doc, INITIAL_SLIDE_ID, id)!
  const block = new Y.XmlElement('mathBlock')
  f.push([block])
  const src = new Y.XmlText()
  block.push([src])
  src.insert(0, '\\int_0^1 x\\,dx')
  assert.match(deckToMarkdown(doc), /^\$\$\n\\int_0\^1 x\\,dx\n\$\$$/m)
})

test('dollars outside formulas are escaped on export so they stay literal', () => {
  assert.equal(escapeInline('a $5 and $6'), 'a \\$5 and \\$6')
  const doc = freshDoc()
  addElement(doc, INITIAL_SLIDE_ID, { type: 'text', x: 100, y: 300, w: 800, h: 100, text: 'pay $5 or $x$ now', props: { fontSize: 40 } })
  const md = deckToMarkdown(doc)
  assert.match(md, /^pay \\\$5 or \\\$x\\\$ now$/m)
  const again = freshDoc()
  importMarkdown(again, md)
  const slide = listSlides(again)[0]!
  const el = slide.elements.find((e) => e.type === 'text')!
  assert.deepEqual(mathPara(again, slide.id, el.id), [{ text: 'pay $5 or $x$ now' }])
})

test('a LaTeX source with a dollar or a trailing backslash still exports as one valid formula', () => {
  assert.equal(mathInlineMd('a $ b'), '$a \\$ b$')
  assert.equal(mathInlineMd('x \\\\'), '$x \\\\$')
  assert.equal(mathInlineMd('x \\'), '$x$')
  assert.equal(mathInlineMd('  '), '')
  assert.equal(mathInlineMd('a\n b'), '$a b$')
})
