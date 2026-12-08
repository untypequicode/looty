// node --test frontend/tests/slidesBlocks.test.ts
// Éléments tableau, bloc de code et formule (ADR 0023, issue #494).
import test from 'node:test'
import assert from 'node:assert/strict'
import * as Y from 'yjs'
import {
  INITIAL_SLIDE_ID, MAX_CELL_TEXT, MAX_TABLE_COLS, MAX_TABLE_ROWS, MAX_TEXT, addElement, addTableColumn, addTableRow, createUndo, duplicateElements, initDoc, outline,
  readSlide, readSource, readTable, removeTableColumn, removeTableRow, restoreFrom, setCell, setSource, slideSignature, updateElement,
} from '../app/slides/model.ts'

const sync = (a: Y.Doc, b: Y.Doc) => { Y.applyUpdate(b, Y.encodeStateAsUpdate(a)); Y.applyUpdate(a, Y.encodeStateAsUpdate(b)) }
const S = INITIAL_SLIDE_ID
const box = { x: 0, y: 0, w: 900, h: 300 }

function withTable(rows = 3, cols = 3) {
  const doc = new Y.Doc()
  initDoc(doc)
  const id = addElement(doc, S, { type: 'table', ...box, rows, cols, props: { fontSize: 32, header: true } })!
  return { doc, id }
}

test('a new table has the requested size and empty cells', () => {
  const { doc, id } = withTable(2, 4)
  const t = readTable(doc, S, id)!
  assert.equal(t.rowIds.length, 2)
  assert.equal(t.colIds.length, 4)
  assert.deepEqual(t.cells, [['', '', '', ''], ['', '', '', '']])
  assert.equal(readSlide(doc, S)!.elements[0]!.type, 'table')
})

test('table creation is bounded', () => {
  const { doc, id } = withTable(500, 500)
  const t = readTable(doc, S, id)!
  assert.equal(t.rowIds.length, MAX_TABLE_ROWS)
  assert.equal(t.colIds.length, MAX_TABLE_COLS)
})

test('two people editing different cells of the same table merge', () => {
  const { doc: a, id } = withTable()
  const b = new Y.Doc()
  sync(a, b)
  const t = readTable(a, S, id)!
  setCell(a, S, id, t.rowIds[0]!, t.colIds[0]!, 'Alice')
  setCell(b, S, id, t.rowIds[2]!, t.colIds[1]!, 'Bob')
  sync(a, b)
  for (const d of [a, b]) {
    const r = readTable(d, S, id)!
    assert.equal(r.cells[0]![0], 'Alice')
    assert.equal(r.cells[2]![1], 'Bob')
  }
  assert.deepEqual(readTable(a, S, id), readTable(b, S, id))
})

test('two people typing in the same cell keep both insertions', () => {
  const { doc: a, id } = withTable(1, 1)
  const t = readTable(a, S, id)!
  setCell(a, S, id, t.rowIds[0]!, t.colIds[0]!, 'world')
  const b = new Y.Doc()
  sync(a, b)
  setCell(a, S, id, t.rowIds[0]!, t.colIds[0]!, 'hello world')
  setCell(b, S, id, t.rowIds[0]!, t.colIds[0]!, 'world!')
  sync(a, b)
  assert.equal(readTable(a, S, id)!.cells[0]![0], 'hello world!')
  assert.equal(readTable(b, S, id)!.cells[0]![0], 'hello world!')
})

test('adding a row while someone edits a cell keeps both', () => {
  const { doc: a, id } = withTable(2, 2)
  const b = new Y.Doc()
  sync(a, b)
  const t = readTable(a, S, id)!
  addTableRow(a, S, id)
  setCell(b, S, id, t.rowIds[1]!, t.colIds[1]!, 'kept')
  sync(a, b)
  const r = readTable(b, S, id)!
  assert.equal(r.rowIds.length, 3)
  assert.equal(r.cells[1]![1], 'kept')
  assert.deepEqual(readTable(a, S, id), r)
})

test('rows and columns are inserted after a given one and removed with their cells', () => {
  const { doc, id } = withTable(2, 2)
  const t = readTable(doc, S, id)!
  setCell(doc, S, id, t.rowIds[1]!, t.colIds[0]!, 'last row')
  const mid = addTableRow(doc, S, id, t.rowIds[0])!
  assert.deepEqual(readTable(doc, S, id)!.rowIds, [t.rowIds[0], mid, t.rowIds[1]])
  const col = addTableColumn(doc, S, id, t.colIds[0])!
  assert.deepEqual(readTable(doc, S, id)!.colIds, [t.colIds[0], col, t.colIds[1]])
  assert.equal(removeTableRow(doc, S, id, t.rowIds[1]!), true)
  assert.equal(removeTableColumn(doc, S, id, t.colIds[1]!), true)
  const r = readTable(doc, S, id)!
  assert.equal(r.rowIds.length, 2)
  assert.equal(r.colIds.length, 2)
  assert.ok(!r.cells.flat().includes('last row'))
  // The table never becomes empty.
  assert.equal(removeTableRow(doc, S, id, mid), true)
  assert.equal(removeTableRow(doc, S, id, r.rowIds[0]!), false)
  assert.equal(removeTableColumn(doc, S, id, col), true)
  assert.equal(removeTableColumn(doc, S, id, t.colIds[0]!), false)
})

test('a table cannot grow past its limits and cells are bounded', () => {
  const { doc, id } = withTable(MAX_TABLE_ROWS, MAX_TABLE_COLS)
  assert.equal(addTableRow(doc, S, id), null)
  assert.equal(addTableColumn(doc, S, id), null)
  const t = readTable(doc, S, id)!
  setCell(doc, S, id, t.rowIds[0]!, t.colIds[0]!, 'x'.repeat(MAX_CELL_TEXT + 50))
  assert.equal(readTable(doc, S, id)!.cells[0]![0]!.length, MAX_CELL_TEXT)
  setCell(doc, S, id, t.rowIds[0]!, t.colIds[0]!, 'a\nb')
  assert.equal(readTable(doc, S, id)!.cells[0]![0], 'a b')
  setCell(doc, S, id, 'gone', t.colIds[0]!, 'ignored')
  assert.equal(readTable(doc, S, id)!.rowIds.length, MAX_TABLE_ROWS)
})

test('a deleted row wins over a concurrent edit inside it and the document stays consistent', () => {
  const { doc: a, id } = withTable(2, 2)
  const b = new Y.Doc()
  sync(a, b)
  const t = readTable(a, S, id)!
  removeTableRow(a, S, id, t.rowIds[1]!)
  setCell(b, S, id, t.rowIds[1]!, t.colIds[0]!, 'lost')
  sync(a, b)
  assert.deepEqual(readTable(a, S, id), readTable(b, S, id))
  assert.equal(readTable(a, S, id)!.rowIds.length, 1)
})

test('table edits are undone person by person, in one step per cell edit burst', () => {
  const doc = new Y.Doc()
  initDoc(doc)
  const undo = createUndo(doc)
  undo.stopCapturing()
  const id = addElement(doc, S, { type: 'table', ...box })!
  undo.stopCapturing()
  const t = readTable(doc, S, id)!
  setCell(doc, S, id, t.rowIds[0]!, t.colIds[0]!, 'x')
  undo.stopCapturing()
  addTableRow(doc, S, id)
  assert.equal(readTable(doc, S, id)!.rowIds.length, 4)
  undo.undo()
  assert.equal(readTable(doc, S, id)!.rowIds.length, 3)
  assert.equal(readTable(doc, S, id)!.cells[0]![0], 'x')
  undo.undo()
  assert.equal(readTable(doc, S, id)!.cells[0]![0], '')
  undo.undo()
  assert.equal(readSlide(doc, S)!.elements.length, 0)
})

test('code and math elements keep their source as shared text, bounded', () => {
  const doc = new Y.Doc()
  initDoc(doc)
  const code = addElement(doc, S, { type: 'code', ...box, text: 'print(1)', props: { language: 'python', fontSize: 28 } })!
  const math = addElement(doc, S, { type: 'math', ...box, text: 'x^2', props: { fontSize: 56 } })!
  assert.equal(readSource(doc, S, code), 'print(1)')
  assert.equal(readSource(doc, S, math), 'x^2')
  assert.equal(readSlide(doc, S)!.elements.find((e) => e.id === code)!.props.language, 'python')
  setSource(doc, S, code, 'print(2)')
  assert.equal(readSource(doc, S, code), 'print(2)')
  setSource(doc, S, math, 'y'.repeat(MAX_TEXT + 10))
  assert.equal(readSource(doc, S, math).length, MAX_TEXT)
  updateElement(doc, S, code, { props: { language: 'rust' } })
  assert.equal(readSlide(doc, S)!.elements.find((e) => e.id === code)!.props.language, 'rust')
})

test('two people editing the same formula source merge', () => {
  const a = new Y.Doc()
  initDoc(a)
  const id = addElement(a, S, { type: 'math', ...box, text: 'a + b' })!
  const b = new Y.Doc()
  sync(a, b)
  setSource(a, S, id, '\\frac{a + b}')
  setSource(b, S, id, 'a + b + c')
  sync(a, b)
  assert.equal(readSource(a, S, id), readSource(b, S, id))
  assert.match(readSource(a, S, id), /c/)
  assert.match(readSource(a, S, id), /frac/)
})

test('duplicating, restoring and comparing carry the new element types', () => {
  const { doc, id } = withTable(2, 2)
  const t = readTable(doc, S, id)!
  setCell(doc, S, id, t.rowIds[0]!, t.colIds[1]!, 'copy me')
  const code = addElement(doc, S, { type: 'code', ...box, text: 'let a = 1' })!
  const [dupTable, dupCode] = duplicateElements(doc, S, [id, code])
  assert.equal(readTable(doc, S, dupTable!)!.cells[0]![1], 'copy me')
  assert.equal(readSource(doc, S, dupCode!), 'let a = 1')
  // The copy is independent of the original.
  setCell(doc, S, dupTable!, readTable(doc, S, dupTable!)!.rowIds[0]!, readTable(doc, S, dupTable!)!.colIds[1]!, 'changed')
  assert.equal(readTable(doc, S, id)!.cells[0]![1], 'copy me')

  const before = new Y.Doc()
  sync(doc, before)
  const sig = slideSignature(doc, S)
  setSource(doc, S, code, 'let a = 2')
  assert.notEqual(slideSignature(doc, S), sig)
  assert.equal(restoreFrom(doc, before), true)
  assert.equal(readSource(doc, S, code), 'let a = 1')
})

test('the outline includes table cells, code and formulas', () => {
  const { doc, id } = withTable(2, 2)
  const t = readTable(doc, S, id)!
  setCell(doc, S, id, t.rowIds[0]!, t.colIds[0]!, 'Name')
  setCell(doc, S, id, t.rowIds[0]!, t.colIds[1]!, 'Score')
  addElement(doc, S, { type: 'code', ...box, text: 'ls -la' })
  addElement(doc, S, { type: 'math', ...box, text: 'E=mc^2' })
  const text = outline(doc)
  assert.match(text, /Name \| Score/)
  assert.match(text, /ls -la/)
  assert.match(text, /E=mc\^2/)
})

test('an element type this client does not know is preserved when the slide is read', () => {
  const doc = new Y.Doc()
  initDoc(doc)
  const id = addElement(doc, S, { type: 'rect', ...box })!
  const m = (doc.getMap('slides').get(S) as Y.Map<any>).get('elements').get(id) as Y.Map<any>
  m.set('type', 'hologram')
  const el = readSlide(doc, S)!.elements[0]!
  assert.equal(el.type, 'hologram')
  assert.equal(el.w, 900)
})
