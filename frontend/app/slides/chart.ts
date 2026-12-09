/**
 * Graphiques des diapositives (ADR 0023, issue #501) : barres, lignes ou secteurs alimentés par un petit tableau
 * (12 catégories et 6 séries au plus). Module pur (testé sous Node) : il valide les données écrites dans le
 * document, calcule l'échelle et la mise en page ; le rendu SVG est fait à la main par SlideChart.vue, sans bibliothèque.
 *
 * Les données tiennent dans une seule propriété texte (`data`, JSON) : les propriétés d'un élément sont des scalaires.
 * Les couleurs sont des clés de la palette du thème (`--pal-*`), jamais des valeurs écrites en dur.
 */

export type ChartKind = 'bar' | 'line' | 'pie'
export const CHART_KINDS: readonly ChartKind[] = ['bar', 'line', 'pie']

export const CHART_MAX_CATEGORIES = 12
export const CHART_MAX_SERIES = 6
export const CHART_MAX_LABEL = 40
export const CHART_TITLE_MAX = 200
export const CHART_MAX_VALUE = 1e9
/** Taille maximale de la donnée sérialisée (garde-fou du document). */
export const CHART_DATA_MAX = 6000

export interface ChartSeries { name: string; values: number[] }
export interface ChartData { categories: string[]; series: ChartSeries[] }

/** Couleur de chaque série ou secteur : clés de la palette du thème (`--pal-*`), dans un ordre bien contrasté. */
export const CHART_COLORS = ['blue', 'orange', 'green', 'purple', 'red', 'teal', 'yellow', 'pink', 'indigo', 'brown', 'gray'] as const
export const chartColor = (i: number) => `var(--pal-${CHART_COLORS[i % CHART_COLORS.length]})`

export const isChartKind = (v: unknown): v is ChartKind => v === 'bar' || v === 'line' || v === 'pie'

const label = (v: unknown): string => (typeof v === 'string' ? v.replace(/[\u0000-\u001f]/g, ' ').trim().slice(0, CHART_MAX_LABEL) : '')
function num(v: unknown): number {
  const n = typeof v === 'number' ? v : typeof v === 'string' ? Number(v.replace(',', '.').trim()) : NaN
  return Number.isFinite(n) ? Math.max(-CHART_MAX_VALUE, Math.min(CHART_MAX_VALUE, n)) : 0
}

/** Données d'exemple d'un graphique neuf. */
export function sampleData(): ChartData {
  return { categories: ['A', 'B', 'C', 'D'], series: [{ name: '1', values: [4, 7, 5, 9] }] }
}

/** Lecture tolérante : toute entrée donne des données valides (bornes respectées, valeurs finies), au besoin vides. */
export function normalizeData(raw: unknown): ChartData {
  const r = raw && typeof raw === 'object' ? (raw as Record<string, unknown>) : {}
  const categories = (Array.isArray(r.categories) ? r.categories : []).slice(0, CHART_MAX_CATEGORIES).map(label)
  const series = (Array.isArray(r.series) ? r.series : []).slice(0, CHART_MAX_SERIES).map((s): ChartSeries => {
    const o = s && typeof s === 'object' ? (s as Record<string, unknown>) : {}
    const vals = Array.isArray(o.values) ? o.values : []
    return { name: label(o.name), values: categories.map((_, i) => num(vals[i])) }
  })
  return { categories, series }
}

/** Données d'un élément (propriété `data` en JSON) ; vides si la propriété manque ou est illisible. */
export function parseData(raw: unknown): ChartData {
  if (typeof raw !== 'string' || !raw || raw.length > CHART_DATA_MAX) return { categories: [], series: [] }
  try { return normalizeData(JSON.parse(raw)) } catch { return { categories: [], series: [] } }
}

/** Sérialise des données déjà normalisées ; null si elles dépassent la taille admise. */
export function serializeData(d: ChartData): string | null {
  const s = JSON.stringify(normalizeData(d))
  return s.length <= CHART_DATA_MAX ? s : null
}

export const hasData = (d: ChartData) => d.categories.length > 0 && d.series.length > 0

/** Propriétés propres d'un graphique (insertion et collage) ; null s'il n'est pas valide. */
export function cleanChartProps(props: Record<string, unknown>): Record<string, string> | null {
  if (!isChartKind(props.chart)) return null
  const data = serializeData(parseData(props.data))
  if (!data) return null
  const title = typeof props.title === 'string' ? props.title.replace(/[\u0000-\u001f]/g, ' ').trim().slice(0, CHART_TITLE_MAX) : ''
  return { chart: props.chart, data, ...(title ? { title } : {}) }
}

interface ChartLike { props: Record<string, unknown>; alt?: string }

/** Nom lisible d'un graphique : texte alternatif, sinon titre. */
export function chartLabel(e: ChartLike): string {
  const alt = (e.alt ?? '').trim()
  if (alt) return alt
  return typeof e.props.title === 'string' ? e.props.title.trim() : ''
}

/** Résumé de lecture : une ligne par catégorie (« Catégorie : série valeur, … »), ou par secteur pour un graphique en secteurs. */
export function chartRows(kind: ChartKind, d: ChartData): string[] {
  const ser = kind === 'pie' ? d.series.slice(0, 1) : d.series
  return d.categories.map((c, i) => `${c || String(i + 1)} : ${ser.map((s) => `${s.name ? `${s.name} ` : ''}${fmt(s.values[i] ?? 0)}`).join(', ')}`)
}

/** Texte d'un graphique pour le plan, la recherche et le graphe : titre et données. */
export function chartText(e: ChartLike): string {
  const d = parseData(e.props.data)
  const title = typeof e.props.title === 'string' ? e.props.title.trim() : ''
  const alt = (e.alt ?? '').trim()
  const kind = isChartKind(e.props.chart) ? e.props.chart : 'bar'
  return [title && title !== alt ? title : '', ...chartRows(kind, d)].filter(Boolean).join('\n')
}

/** Tableau de cellules (en-tête puis une ligne par catégorie) pour l'export Markdown. */
export function chartCells(kind: ChartKind, d: ChartData): string[][] {
  if (!hasData(d)) return []
  const ser = kind === 'pie' ? d.series.slice(0, 1) : d.series
  return [['', ...ser.map((s, i) => s.name || String(i + 1))], ...d.categories.map((c, i) => [c, ...ser.map((s) => fmt(s.values[i] ?? 0))])]
}

/** Nombre court et lisible (pas d'exposant, au plus 2 décimales). */
export function fmt(n: number): string {
  if (!Number.isFinite(n)) return '0'
  const a = Math.abs(n)
  const s = a >= 1e6 ? `${+(n / 1e6).toFixed(2)}M` : a >= 1e4 ? `${+(n / 1e3).toFixed(1)}k` : `${+n.toFixed(2)}`
  return s
}

export interface Scale { min: number; max: number; step: number; ticks: number[] }

/** Échelle « ronde » (1, 2, 5 × 10^n) incluant toujours zéro, d'environ `count` graduations. */
export function niceScale(lo: number, hi: number, count = 5): Scale {
  let min = Math.min(0, lo)
  let max = Math.max(0, hi)
  if (min === max) max = min + 1
  const raw = (max - min) / Math.max(1, count)
  const mag = 10 ** Math.floor(Math.log10(raw))
  const f = raw / mag
  const step = (f <= 1 ? 1 : f <= 2 ? 2 : f <= 5 ? 5 : 10) * mag
  min = Math.floor(min / step + 1e-9) * step
  max = Math.ceil(max / step - 1e-9) * step
  const ticks: number[] = []
  for (let v = min, i = 0; v <= max + step / 2 && i < 50; v += step, i++) ticks.push(+v.toPrecision(12))
  return { min, max, step, ticks }
}

export interface Pt { x: number; y: number }
export interface BarRect { x: number; y: number; w: number; h: number; series: number; cat: number; value: number }
export interface LineShape { series: number; points: Pt[] }
export interface Slice { cat: number; d: string; pct: number; value: number; full: boolean }
export interface Tick { value: number; y: number; text: string }
export interface CatLabel { x: number; y: number; text: string }
export interface LegendItem { color: number; text: string; x: number; y: number }
export interface ChartLayout {
  font: number
  title: { x: number; y: number; text: string } | null
  plot: { x: number; y: number; w: number; h: number }
  ticks: Tick[]
  zeroY: number
  catLabels: CatLabel[]
  bars: BarRect[]
  lines: LineShape[]
  slices: Slice[]
  pie: { cx: number; cy: number; r: number } | null
  legend: LegendItem[]
}

const round = (n: number) => Math.round(n * 100) / 100

/** Rend le texte d'une étiquette au plus `max` caractères (points de suspension). */
export const clip = (s: string, max: number) => (s.length > max ? `${s.slice(0, Math.max(1, max - 1))}…` : s)

/**
 * Met en page un graphique dans une boîte de `w` × `h` unités (le repère logique de l'élément). Tout est calculé
 * ici : positions des barres, points des lignes, arcs des secteurs, graduations et légende.
 */
export function layoutChart(kind: ChartKind, d: ChartData, w: number, h: number, title = ''): ChartLayout {
  const font = Math.max(14, Math.min(36, Math.round(Math.min(w, h * 1.6) * 0.045)))
  const pad = font * 0.6
  const out: ChartLayout = { font, title: null, plot: { x: 0, y: 0, w, h }, ticks: [], zeroY: 0, catLabels: [], bars: [], lines: [], slices: [], pie: null, legend: [] }
  let top = pad
  if (title) { out.title = { x: w / 2, y: pad + font * 0.9, text: clip(title, Math.max(8, Math.floor(w / (font * 0.62)))) }; top = pad + font * 1.8 }
  if (!hasData(d)) { out.plot = { x: pad, y: top, w: w - 2 * pad, h: h - top - pad }; return out }

  const cw = font * 0.58
  const pieVals = (d.series[0]?.values ?? []).map((v) => Math.max(0, v))
  const pieTotal = pieVals.reduce((a, b) => a + b, 0)
  // Un secteur ne porte pas de texte (le contraste dépend du thème) : son pourcentage est dans la légende.
  const names = kind === 'pie' ? d.categories.map((c, i) => `${c || String(i + 1)}${pieTotal > 0 ? ` ${Math.round(((pieVals[i] ?? 0) / pieTotal) * 100)} %` : ''}`) : d.series.map((s, i) => s.name || String(i + 1))
  const showLegend = kind === 'pie' || d.series.length > 1
  // Légende : une ligne de pastilles, qui passe à la ligne suivante quand elle ne tient pas.
  let legendH = 0
  if (showLegend) {
    const row = font * 1.5
    let x = pad
    let y = h - pad - row / 2
    const items: { text: string; w: number }[] = names.map((n) => { const text = clip(n, 24); return { text, w: font + font * 0.5 + text.length * cw + font } })
    const rows: LegendItem[][] = [[]]
    for (let i = 0; i < items.length; i++) {
      if (x + items[i]!.w > w - pad && rows[rows.length - 1]!.length) { rows.push([]); x = pad }
      rows[rows.length - 1]!.push({ color: i, text: items[i]!.text, x, y: 0 })
      x += items[i]!.w
    }
    // Les lignes sont posées de bas en haut, centrées.
    for (let r = rows.length - 1; r >= 0; r--, y -= row) {
      const last = rows[r]![rows[r]!.length - 1]!
      const total = last.x + items[last.color]!.w - font - pad
      const shift = Math.max(0, (w - 2 * pad - total) / 2)
      for (const it of rows[r]!) out.legend.push({ ...it, x: round(it.x + shift), y: round(y) })
    }
    legendH = rows.length * row + pad * 0.5
  }
  const bottom = h - pad - legendH

  if (kind === 'pie') {
    const vals = pieVals
    const total = pieTotal
    const size = Math.max(10, Math.min(w - 2 * pad, bottom - top))
    const r = size / 2
    const cx = w / 2
    const cy = top + (bottom - top) / 2
    out.plot = { x: cx - r, y: cy - r, w: size, h: size }
    out.pie = { cx: round(cx), cy: round(cy), r: round(r) }
    if (total <= 0) return out
    let a0 = -Math.PI / 2
    const nonZero = vals.filter((v) => v > 0).length
    vals.forEach((v, i) => {
      if (v <= 0) return
      const sweep = (v / total) * Math.PI * 2
      const a1 = a0 + sweep
      const full = nonZero === 1
      const p = (a: number, rr = r): Pt => ({ x: cx + Math.cos(a) * rr, y: cy + Math.sin(a) * rr })
      const s = p(a0)
      const e = p(a1)
      const d2 = full
        ? `M ${round(cx - r)} ${round(cy)} A ${round(r)} ${round(r)} 0 1 0 ${round(cx + r)} ${round(cy)} A ${round(r)} ${round(r)} 0 1 0 ${round(cx - r)} ${round(cy)} Z`
        : `M ${round(cx)} ${round(cy)} L ${round(s.x)} ${round(s.y)} A ${round(r)} ${round(r)} 0 ${sweep > Math.PI ? 1 : 0} 1 ${round(e.x)} ${round(e.y)} Z`
      const pct = (v / total) * 100
      out.slices.push({ cat: i, d: d2, pct: round(pct), value: v, full })
      a0 = a1
    })
    return out
  }

  // Barres et lignes : axe des valeurs à gauche, catégories en bas.
  const all = d.series.flatMap((s) => s.values)
  const scale = niceScale(Math.min(...all), Math.max(...all))
  const tickW = Math.max(...scale.ticks.map((t) => fmt(t).length)) * cw + pad
  const labelH = font * 1.6
  const plot = { x: pad + tickW, y: top + font * 0.5, w: w - 2 * pad - tickW, h: bottom - top - font * 0.5 - labelH }
  if (plot.w < 20 || plot.h < 20) { out.plot = plot; return out }
  out.plot = plot
  const yOf = (v: number) => plot.y + plot.h - ((v - scale.min) / (scale.max - scale.min)) * plot.h
  out.zeroY = round(yOf(0))
  out.ticks = scale.ticks.map((t) => ({ value: t, y: round(yOf(t)), text: fmt(t) }))
  const n = d.categories.length
  const band = plot.w / n
  const maxChars = Math.max(2, Math.floor(band / cw) - 1)
  d.categories.forEach((c, i) => out.catLabels.push({ x: round(plot.x + band * (i + 0.5)), y: round(plot.y + plot.h + font * 1.15), text: clip(c || String(i + 1), maxChars) }))
  if (kind === 'bar') {
    const m = d.series.length
    const inner = band * 0.78
    const bw = Math.min(inner / m, font * 4)
    d.series.forEach((s, j) => s.values.forEach((v, i) => {
      const x = plot.x + band * (i + 0.5) - (bw * m) / 2 + bw * j
      const y0 = yOf(0)
      const y1 = yOf(v)
      out.bars.push({ x: round(x), y: round(Math.min(y0, y1)), w: round(Math.max(1, bw - 2)), h: round(Math.abs(y0 - y1)), series: j, cat: i, value: v })
    }))
  } else {
    d.series.forEach((s, j) => out.lines.push({ series: j, points: s.values.map((v, i) => ({ x: round(plot.x + band * (i + 0.5)), y: round(yOf(v)) })) }))
  }
  return out
}
