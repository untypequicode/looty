// node --test frontend/tests/slidesChart.test.ts
// Graphiques de diapositives (ADR 0023, issue #501) : données bornées, échelle, mise en page, plan, presse-papiers, Markdown, accessibilité.
import test from 'node:test'
import assert from 'node:assert/strict'
import * as Y from 'yjs'
import {
  CHART_COLORS, CHART_DATA_MAX, CHART_MAX_CATEGORIES, CHART_MAX_SERIES, chartCells, chartColor, chartLabel, chartRows, chartText, cleanChartProps, fmt,
  layoutChart, niceScale, normalizeData, parseData, sampleData, serializeData, type ChartData,
} from '../app/slides/chart.ts'
import { checkSlide } from '../app/slides/a11yCheck.ts'
import { copyElements, decodeClip, encodeClip, pasteElements } from '../app/slides/clipboard.ts'
import { deckToMarkdown } from '../app/slides/markdown.ts'
import { INITIAL_SLIDE_ID, SLIDES_SCHEMA, addElement, initDoc, outline, readSlide } from '../app/slides/model.ts'

const S = INITIAL_SLIDE_ID
const box = { x: 100, y: 100, w: 1200, h: 700 }
const two: ChartData = { categories: ['Q1', 'Q2', 'Q3'], series: [{ name: 'Sales', values: [10, 20, 15] }, { name: 'Costs', values: [4, 8, -2] }] }

function deck() {
  const d = new Y.Doc()
  initDoc(d)
  return d
}
const chartProps = (data: ChartData = two, extra: Record<string, string> = {}) => ({ chart: 'bar', data: serializeData(data)!, ...extra })

test('adding a chart does not change the schema version (additive type)', () => {
  // Le schéma est passé à 2 avec les formules en ligne (#554), pas à cause des graphiques.
  assert.equal(SLIDES_SCHEMA, 2)
  const d = deck()
  assert.ok(addElement(d, S, { type: 'chart', ...box, props: chartProps() }))
  assert.equal(readSlide(d, S)!.elements[0]!.type, 'chart')
})

test('data are bounded to 12 categories x 6 series, with finite values and short labels', () => {
  const big = normalizeData({
    categories: Array.from({ length: 30 }, (_, i) => `c${i}`),
    series: Array.from({ length: 10 }, (_, j) => ({ name: 'x'.repeat(100), values: Array.from({ length: 30 }, (_, i) => (i === 0 ? 'abc' : i === 1 ? Infinity : i === 2 ? '1,5' : 1e30)) })),
  })
  assert.equal(big.categories.length, CHART_MAX_CATEGORIES)
  assert.equal(big.series.length, CHART_MAX_SERIES)
  assert.ok(big.series.every((s) => s.values.length === CHART_MAX_CATEGORIES && s.values.every(Number.isFinite)))
  assert.deepEqual(big.series[0]!.values.slice(0, 3), [0, 0, 1.5])
  assert.ok(big.series[0]!.name.length <= 40)
  assert.deepEqual(normalizeData(null), { categories: [], series: [] })
})

test('reading is tolerant: invalid, oversized or non-string data give empty data', () => {
  assert.deepEqual(parseData('{nope'), { categories: [], series: [] })
  assert.deepEqual(parseData(42), { categories: [], series: [] })
  assert.deepEqual(parseData('x'.repeat(CHART_DATA_MAX + 1)), { categories: [], series: [] })
  assert.deepEqual(parseData(serializeData(two)), two)
  assert.deepEqual(parseData(serializeData(sampleData())), sampleData())
})

test('nice scale always includes zero and rounds to 1, 2 or 5 steps', () => {
  const s = niceScale(3, 87)
  assert.equal(s.min, 0)
  assert.ok(s.max >= 87)
  assert.ok([1, 2, 5].includes(s.step / 10 ** Math.floor(Math.log10(s.step))))
  assert.deepEqual(niceScale(0, 0).ticks.length > 1, true)
  const neg = niceScale(-30, 12)
  assert.ok(neg.min <= -30 && neg.max >= 12 && neg.ticks.includes(0))
  assert.equal(fmt(12.345), '12.35')
  assert.equal(fmt(15000), '15k')
})

test('bar layout: one rectangle per value, inside the plot, above or below the zero line', () => {
  const L = layoutChart('bar', two, 1200, 700, 'Revenue')
  assert.equal(L.bars.length, 6)
  for (const b of L.bars) {
    assert.ok(b.x >= L.plot.x - 1 && b.x + b.w <= L.plot.x + L.plot.w + 1, 'inside horizontally')
    assert.ok(b.y >= L.plot.y - 1 && b.y + b.h <= L.plot.y + L.plot.h + 1, 'inside vertically')
    if (b.value >= 0) assert.ok(Math.abs(b.y + b.h - L.zeroY) < 0.05)
    else assert.ok(Math.abs(b.y - L.zeroY) < 0.05)
  }
  const sales = L.bars.filter((b) => b.series === 0)
  assert.ok(sales[1]!.h > sales[0]!.h, 'taller value, taller bar')
  assert.equal(L.catLabels.length, 3)
  assert.equal(L.legend.length, 2, 'legend for several series')
  assert.equal(L.title?.text, 'Revenue')
  assert.equal(layoutChart('bar', { categories: ['a'], series: [{ name: 'only', values: [1] }] }, 800, 500).legend.length, 0, 'no legend for one series')
})

test('line layout: one polyline per series with a point per category, increasing x', () => {
  const L = layoutChart('line', two, 1200, 700)
  assert.equal(L.lines.length, 2)
  for (const l of L.lines) {
    assert.equal(l.points.length, 3)
    assert.ok(l.points[0]!.x < l.points[1]!.x && l.points[1]!.x < l.points[2]!.x)
  }
  assert.ok(L.lines[0]!.points[1]!.y < L.lines[0]!.points[0]!.y, 'higher value, higher on screen')
})

test('pie layout: slices share 100 %, ignore negatives and zeros, and a single value is a full circle', () => {
  const d: ChartData = { categories: ['a', 'b', 'c', 'd'], series: [{ name: 's', values: [1, 3, 0, -5] }] }
  const L = layoutChart('pie', d, 900, 600)
  assert.equal(L.slices.length, 2)
  assert.ok(Math.abs(L.slices.reduce((a, s) => a + s.pct, 0) - 100) < 0.1)
  assert.deepEqual(L.slices.map((s) => s.pct), [25, 75])
  assert.equal(L.legend.length, 4, 'one legend entry per category, with its share')
  assert.match(L.legend[1]!.text, /75/)
  const one = layoutChart('pie', { categories: ['a', 'b'], series: [{ name: 's', values: [5, 0] }] }, 900, 600)
  assert.equal(one.slices.length, 1)
  assert.ok(one.slices[0]!.full)
  assert.equal(layoutChart('pie', { categories: ['a'], series: [{ name: 's', values: [0] }] }, 900, 600).slices.length, 0)
  assert.ok(L.pie && L.pie.r > 0 && L.pie.cx - L.pie.r >= 0 && L.pie.cx + L.pie.r <= 900)
})

test('empty data and tiny boxes do not throw nor produce NaN', () => {
  for (const kind of ['bar', 'line', 'pie'] as const) {
    layoutChart(kind, { categories: [], series: [] }, 40, 40)
    const L = layoutChart(kind, two, 40, 40, 'T')
    assert.ok(JSON.stringify(L).indexOf('NaN') < 0 && JSON.stringify(L).indexOf('null') >= -1)
  }
})

test('colours come from the theme palette tokens, never hard-coded', () => {
  for (let i = 0; i < 14; i++) assert.match(chartColor(i), /^var\(--pal-[a-z]+\)$/)
  assert.ok(CHART_COLORS.length >= CHART_MAX_CATEGORIES - 1)
  assert.notEqual(chartColor(0), chartColor(1))
})

test('summary rows, outline text and Markdown table', () => {
  assert.deepEqual(chartRows('bar', two), ['Q1 : Sales 10, Costs 4', 'Q2 : Sales 20, Costs 8', 'Q3 : Sales 15, Costs -2'])
  assert.deepEqual(chartRows('pie', two), ['Q1 : Sales 10', 'Q2 : Sales 20', 'Q3 : Sales 15'])
  assert.equal(chartText({ props: chartProps(two, { title: 'Revenue' }), alt: 'Revenue' }).split('\n')[0], 'Q1 : Sales 10, Costs 4')
  assert.equal(chartText({ props: chartProps(two, { title: 'Revenue' }), alt: '' }).split('\n')[0], 'Revenue')
  assert.deepEqual(chartCells('bar', two)[0], ['', 'Sales', 'Costs'])
  assert.deepEqual(chartCells('bar', { categories: [], series: [] }), [])
  const d = deck()
  addElement(d, S, { type: 'chart', ...box, props: chartProps(two, { title: 'Revenue' }) })
  const out = outline(d)
  assert.ok(JSON.stringify(out).includes('Q2 : Sales 20, Costs 8'))
  const md = deckToMarkdown(d)
  assert.ok(md.includes('**Revenue**'))
  assert.ok(md.includes('| Q1 | 10 | 4 |'))
  assert.ok(md.includes('|  | Sales | Costs |'))
})

test('clipboard keeps a valid chart, bounds its data and refuses an unknown type', () => {
  assert.equal(cleanChartProps({ chart: 'radar', data: serializeData(two) }), null)
  const clean = cleanChartProps({ chart: 'line', title: '  Hello \u0000 ', data: JSON.stringify({ categories: Array.from({ length: 20 }, () => 'a'), series: [{ name: 'x', values: [] }], evil: '<script>' }), extra: 'x' })!
  assert.deepEqual(Object.keys(clean).sort(), ['chart', 'data', 'title'])
  assert.equal(parseData(clean.data).categories.length, CHART_MAX_CATEGORIES)
  assert.equal(clean.title, 'Hello')
  const d = deck()
  const id = addElement(d, S, { type: 'chart', ...box, props: chartProps(two, { title: 'Revenue' }) })!
  const enc = encodeClip(copyElements(d, S, [id], 'p1')!)!
  const r = decodeClip(enc.json)
  assert.ok(r.ok)
  if (!r.ok) return
  const target = deck()
  const ids = pasteElements(target, S, r.payload)
  assert.equal(ids.length, 1)
  const pasted = readSlide(target, S)!.elements.find((e) => e.id === ids[0])!
  assert.equal(pasted.type, 'chart')
  assert.deepEqual(parseData(pasted.props.data), two)
  // Charge utile falsifiée : type de graphique inconnu, l'élément est écarté.
  const forged = JSON.parse(enc.json)
  forged.elements[0].props.chart = 'radar'
  const bad = decodeClip(JSON.stringify(forged))
  assert.ok(!bad.ok || bad.payload.elements.length === 0)
})

test('accessibility: a chart without title or alt text is an error, with a title it is fine', () => {
  const d = deck()
  const id = addElement(d, S, { type: 'chart', ...box, props: chartProps() })!
  const warn = () => checkSlide(d, readSlide(d, S)!).filter((w) => w.rule === 'chartTitle')
  assert.equal(warn().length, 1)
  assert.equal(warn()[0]!.elementId, id)
  assert.equal(warn()[0]!.severity, 'error')
  const d2 = deck()
  addElement(d2, S, { type: 'chart', ...box, props: chartProps(two, { title: 'Revenue' }) })
  assert.equal(checkSlide(d2, readSlide(d2, S)!).filter((w) => w.rule === 'chartTitle').length, 0)
  const d3 = deck()
  addElement(d3, S, { type: 'chart', ...box, alt: 'Revenue by quarter', props: chartProps() })
  assert.equal(checkSlide(d3, readSlide(d3, S)!).filter((w) => w.rule === 'chartTitle').length, 0)
  assert.equal(chartLabel({ props: { title: ' T ' }, alt: '' }), 'T')
})
