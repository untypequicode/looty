import type * as Y from 'yjs'
import { fragmentText, readSource, readTable, textOf, type Slide, type SlideElement } from './model.ts'
import { chartLabel } from './chart.ts'
import { slideColor } from './render.ts'

/**
 * Vérificateur d'accessibilité et de lisibilité (ADR 0023, issue #306) : règles locales et pures,
 * sans réseau, qui lisent l'état de la présentation et rendent des avertissements. Jamais bloquants :
 * ils ne changent rien au document. Les couleurs de thème (`var(--text)`...) sont résolues en couleurs
 * concrètes par le `resolve` fourni (le panneau lit les styles calculés, comme l'export).
 */

export type A11yRule = 'noTitle' | 'titleNotFirst' | 'imageAlt' | 'contrast' | 'smallText' | 'tooLong' | 'readingOrder' | 'emptyText' | 'embedTitle' | 'chartTitle'
export type A11ySeverity = 'error' | 'warning'

export interface A11yWarning {
  slideId: string
  /** Vide pour un avertissement qui concerne toute la diapositive. */
  elementId: string
  rule: A11yRule
  severity: A11ySeverity
  /** Paramètres du message (rapport de contraste, taille, nombre de mots...). */
  params: Record<string, number | string>
}

/** Texte plus petit que cela (unités logiques, diapositive de 1920 de large) : illisible de loin. */
export const MIN_FONT = 24
/** À partir de cette taille, le texte est « grand » : WCAG demande 3:1 au lieu de 4.5:1. */
export const LARGE_FONT = 36
/** Un titre : texte non vide d'au moins cette taille (comme l'export Markdown), d'une ligne et court. */
export const TITLE_MIN_SIZE = 56
export const TITLE_MAX_WORDS = 25
export const MAX_WORDS_BOX = 60
export const MAX_WORDS_SLIDE = 150
export const CONTRAST_NORMAL = 4.5
export const CONTRAST_LARGE = 3

export interface A11yOptions {
  /** Couleur CSS (peut contenir `var(--x)`) vers une couleur concrète (`#rrggbb`, `rgb()`), `null` si inconnue. */
  resolve?: (css: string) => string | null
}

type RGB = [number, number, number]

/** `#rgb`, `#rrggbb`, `rgb()` et `rgba()` opaque ; `null` pour le reste (transparent compris). */
export function parseColor(s: string | null | undefined): RGB | null {
  if (!s) return null
  const v = s.trim().toLowerCase()
  let m = /^#([0-9a-f]{3})$/.exec(v)
  if (m) return [...m[1]!].map((c) => parseInt(c + c, 16)) as RGB
  m = /^#([0-9a-f]{6})$/.exec(v)
  if (m) return [0, 2, 4].map((i) => parseInt(m![1]!.slice(i, i + 2), 16)) as RGB
  m = /^rgba?\(\s*(\d+(?:\.\d+)?)[\s,]+(\d+(?:\.\d+)?)[\s,]+(\d+(?:\.\d+)?)(?:\s*[,/]\s*(\d*\.?\d+%?))?\s*\)$/.exec(v)
  if (m) {
    const a = m[4] === undefined ? 1 : m[4].endsWith('%') ? parseFloat(m[4]) / 100 : parseFloat(m[4])
    if (a < 1) return null
    return [Number(m[1]), Number(m[2]), Number(m[3])]
  }
  return null
}

function luminance([r, g, b]: RGB): number {
  const f = (c: number) => { const s = c / 255; return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4 }
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
}

/** Rapport de contraste WCAG entre deux couleurs (de 1 à 21). */
export function contrastRatio(a: RGB, b: RGB): number {
  const la = luminance(a)
  const lb = luminance(b)
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
}

const fontOf = (e: SlideElement, d: number) => (typeof e.props.fontSize === 'number' && Number.isFinite(e.props.fontSize) ? e.props.fontSize : d)
const DEFAULT_FONT: Record<string, number> = { text: 48, table: 32, code: 28, math: 56 }
const words = (s: string) => (s.trim() ? s.trim().split(/\s+/).length : 0)
const FILE_NAME = /\.(png|jpe?g|gif|webp|svg|avif|bmp|heic)$/i

/** Ordre visuel : de haut en bas, puis de gauche à droite (les éléments proches en hauteur forment une ligne). */
export function visualOrder(els: readonly SlideElement[]): SlideElement[] {
  return [...els].sort((a, b) => Math.round(a.y / 40) - Math.round(b.y / 40) || a.x - b.x || a.z - b.z)
}

/** Texte d'un élément, vide pour ceux qui n'en ont pas. */
function contentOf(doc: Y.Doc, slideId: string, e: SlideElement): string {
  if (e.type === 'text') { const f = textOf(doc, slideId, e.id); return f ? fragmentText(f) : '' }
  if (e.type === 'table') return (readTable(doc, slideId, e.id)?.cells ?? []).flat().join(' ').trim()
  if (e.type === 'code' || e.type === 'math') return readSource(doc, slideId, e.id).trim()
  return ''
}

const CONTENT: ReadonlySet<string> = new Set(['text', 'image', 'embed', 'chart', 'table', 'code', 'math'])

/** Fond réel d'un texte : la forme pleine la plus haute qui le couvre en son centre, sinon l'arrière-plan. */
function backgroundOf(e: SlideElement, els: readonly SlideElement[], slide: Slide, color: (c: string) => RGB | null): RGB | null {
  const cx = e.x + e.w / 2
  const cy = e.y + e.h / 2
  for (let i = els.length - 1; i >= 0; i--) {
    const s = els[i]!
    if (s.z >= e.z || (s.type !== 'rect' && s.type !== 'ellipse' && s.type !== 'shape')) continue
    const fill = slideColor(s.props.fill, 'none')
    if (fill === 'none' || fill === 'transparent') continue
    if (cx >= s.x && cx <= s.x + s.w && cy >= s.y && cy <= s.y + s.h) return color(fill)
  }
  return color(slideColor(slide.background, 'var(--bg-elevated)'))
}

/** Avertissements d'une diapositive. */
export function checkSlide(doc: Y.Doc, slide: Slide, opts: A11yOptions = {}): A11yWarning[] {
  const out: A11yWarning[] = []
  const warn = (elementId: string, rule: A11yRule, severity: A11ySeverity, params: A11yWarning['params'] = {}) => out.push({ slideId: slide.id, elementId, rule, severity, params })
  const resolve = opts.resolve ?? ((c: string) => c)
  const color = (css: string) => parseColor(resolve(css))
  const els = slide.elements // ordre du DOM = ordre de lecture des lecteurs d'écran (du fond vers le dessus)
  const text = new Map<string, string>()
  for (const e of els) text.set(e.id, contentOf(doc, slide.id, e))

  // Titre : premier texte, dans l'ordre visuel, d'assez grande taille et court.
  const isTitle = (e: SlideElement) => {
    if (e.type !== 'text') return false
    const t = text.get(e.id) ?? ''
    return !!t && !t.includes('\n') && fontOf(e, 48) >= TITLE_MIN_SIZE && words(t) <= TITLE_MAX_WORDS
  }
  const title = visualOrder(els).find((e) => isTitle(e))
  const reading = els.filter((e) => CONTENT.has(e.type) && (e.type === 'image' || e.type === 'embed' || e.type === 'chart' || !!text.get(e.id)))
  if (!title) warn('', 'noTitle', 'warning')
  else if (reading[0] && reading[0].id !== title.id) warn(title.id, 'titleNotFirst', 'warning')

  // Ordre de lecture : on compare l'ordre du DOM à l'ordre visuel, titre mis à part.
  const dom = reading.filter((e) => e.id !== title?.id)
  const vis = visualOrder(dom)
  const bad = vis.findIndex((e, i) => e.id !== dom[i]!.id)
  if (bad >= 0) warn(vis[bad]!.id, 'readingOrder', 'warning')

  let total = 0
  for (const e of els) {
    const t = text.get(e.id) ?? ''
    if (e.type === 'image' && (!e.alt.trim() || FILE_NAME.test(e.alt.trim()))) warn(e.id, 'imageAlt', 'error', { alt: e.alt.trim() })
    if (e.type === 'embed' && e.props.kind === 'video' && !e.alt.trim()) warn(e.id, 'embedTitle', 'error')
    if (e.type === 'chart' && !chartLabel(e)) warn(e.id, 'chartTitle', 'error')
    if (e.type === 'text' && !t) { warn(e.id, 'emptyText', 'warning'); continue }
    if (!t || !(e.type in DEFAULT_FONT)) continue
    const size = fontOf(e, DEFAULT_FONT[e.type]!)
    if (size < MIN_FONT) warn(e.id, 'smallText', 'warning', { size: Math.round(size), min: MIN_FONT })
    if (e.type === 'text') {
      const n = words(t)
      total += n
      if (n > MAX_WORDS_BOX) warn(e.id, 'tooLong', 'warning', { words: n, max: MAX_WORDS_BOX })
    }
    if (e.type === 'text' || e.type === 'table' || e.type === 'math') {
      const fg = color(slideColor(e.props.color, 'var(--text)'))
      const bg = backgroundOf(e, els, slide, color)
      if (fg && bg) {
        const ratio = contrastRatio(fg, bg)
        const need = size >= LARGE_FONT ? CONTRAST_LARGE : CONTRAST_NORMAL
        if (ratio < need) warn(e.id, 'contrast', 'error', { ratio: Math.round(ratio * 10) / 10, min: need })
      }
    }
  }
  if (total > MAX_WORDS_SLIDE) warn('', 'tooLong', 'warning', { words: total, max: MAX_WORDS_SLIDE })
  return out
}

/** Avertissements de toute la présentation, diapositive par diapositive. */
export function checkDeck(doc: Y.Doc, slides: readonly Slide[], opts: A11yOptions = {}): A11yWarning[] {
  return slides.flatMap((s) => checkSlide(doc, s, opts))
}
