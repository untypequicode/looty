import assert from 'node:assert/strict'
import test from 'node:test'
import { typstLanguage, typstModeAt, typstParser } from '../app/editor/typstLang.ts'

function tokens(doc: string): [string, string][] {
  const out: [string, string][] = []
  typstLanguage.parser.parse(doc).iterate({ enter: (n) => { if (n.name !== 'Document') out.push([n.name, doc.slice(n.from, n.to)]) } })
  return out
}
const has = (doc: string, name: string, text: string) => assert.ok(tokens(doc).some(([n, x]) => n === name && x === text), `${name} « ${text} » : ${JSON.stringify(tokens(doc))}`)

test('typst source is highlighted by mode', () => {
  has('= Intro\nTexte *gras*', 'heading', '=')
  has('#set text(size: 11pt)', 'keyword', '#set')
  has('#set text(size: 11pt)', 'number', '11pt')
  has('#set text(size: 11pt)\nsize', 'propertyName', 'size')
  has('Voir https://example.org/a //note', 'link', 'https://example.org/a')
  has('Voir https://example.org/a //note', 'comment', '//note')
  has('@fig et <fig>', 'labelName', '<fig>')
  has('$ alpha + 2 $', 'macroName', 'alpha')
  has('/* a\n/* b */ c\n*/ #let x = 1', 'keyword', '#let')
})

test('the mode at the cursor follows nesting', () => {
  assert.equal(typstModeAt('Texte '), 'markup')
  assert.equal(typstModeAt('#set '), 'code')
  assert.equal(typstModeAt('#set text(red)\n'), 'markup')
  assert.equal(typstModeAt('#let f(x) = {\n  let y = '), 'code')
  assert.equal(typstModeAt('#figure(image("a.png"), caption: [Un '), 'markup')
  assert.equal(typstModeAt('#figure(image("a.png"), caption: [Un], '), 'code')
  assert.equal(typstModeAt('Soit $x + '), 'math')
  assert.equal(typstModeAt('Soit $x$ et '), 'markup')
  assert.equal(typstModeAt('#f(1)[a].b et '), 'markup')
  assert.equal(typstModeAt('[#set text(red)] '), 'markup')
  assert.equal(typstModeAt('prix : 3 #sym.euro. Puis '), 'markup')
})

test('every token advances', () => {
  for (const doc of ['#', '#{', '``', '```', '$#', '\\', '#a.', '#(', '#let', '] ) }', '#set [', '<', '@', '"', '#"a" b']) assert.equal(typeof typstModeAt(doc), 'string', doc)
  assert.equal(typstParser.name, 'typst')
})
