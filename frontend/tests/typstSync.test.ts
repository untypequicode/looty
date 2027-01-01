import assert from 'node:assert/strict'
import test from 'node:test'
import { lineAtPlace, placeOfLine, type TypstPosition } from '../app/utils/typstSync.ts'

const at = (file: string, line: number, page: number, y: number): TypstPosition => ({ file, line, page, y })
const positions = [at('main.typ', 5, 1, 40), at('main.typ', 1, 1, 90), at('a.typ', 2, 1, 200), at('main.typ', 5, 2, 60), at('main.typ', 9, 2, 300)]

test('a source line finds its place in the PDF', () => {
  assert.deepEqual(placeOfLine(positions, 'main.typ', 9), at('main.typ', 9, 2, 300))
  // Ligne sans texte : celle d'avant ; le titre repris dans le sommaire renvoie au titre.
  assert.deepEqual(placeOfLine(positions, 'main.typ', 7), at('main.typ', 5, 2, 60))
  assert.deepEqual(placeOfLine(positions, 'a.typ', 1), at('a.typ', 2, 1, 200))
  assert.equal(placeOfLine(positions, 'refs.bib', 1), null)
})

test('a place in the PDF finds its source line', () => {
  assert.equal(lineAtPlace(positions, 1, 250)?.file, 'a.typ')
  assert.equal(lineAtPlace(positions, 1, 95)?.line, 1)
  assert.equal(lineAtPlace(positions, 2, 10)?.line, 5)
  assert.equal(lineAtPlace(positions, 3, 10), null)
})
