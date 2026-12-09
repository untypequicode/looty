import * as Y from 'yjs'
import { chartCells, chartLabel, isChartKind, parseData } from './chart.ts'
import { embedLabel, embedLink } from './embed.ts'
import {
  LOCAL, MAX_CELL_TEXT, MAX_ELEMENTS, MAX_TABLE_COLS, MAX_TABLE_ROWS, MAX_TEXT, SLIDE_H, SLIDE_W,
  addElement, createSlide, deleteSlide, listSlides, readSource, readTable, setCell, slideIds, slidesOf, textOf, type Slide, type SlideElement,
} from './model.ts'

/**
 * Markdown d'une présentation (issue #497, ADR 0023) : export et import d'un plan. Conversion pure,
 * sans DOM, testable en Node.
 *
 * Format (le même dans les deux sens) :
 *   - un titre `#` ou `##` commence une diapositive ; à l'export, le titre est `# ...` ;
 *   - le texte devient paragraphes, listes (`-`, `1.`, imbriquées), citations `>` ;
 *   - un tableau est un tableau GFM, un bloc de code un bloc clôturé avec son langage, une formule un bloc `$$` ;
 *   - les notes du présentateur sont un commentaire HTML `<!-- notes: ... -->` (invisible dans un rendu
 *     Markdown, et sans conflit avec les citations du texte) ; `-->` y est écrit `--&gt;`.
 * Un graphique sort en tableau de ses données, précédé de son titre.
 * Les intégrations (vidéo, page) sortent en lien `[titre](adresse)`.
 * Les formes, flèches, connecteurs, icônes et images n'ont pas d'équivalent Markdown : elles sont ignorées à l'export
 * (les images sortent en `![alt](src)` pour mémoire) et l'import ne crée que du texte, des tableaux, du code et des formules.
 */

// ---------------------------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------------------------

const PUNCT = /[!-/:-@[-`{-~]/
/** Échappe ce que Markdown lirait comme une mise en forme dans un texte brut. */
export function escapeInline(s: string): string {
  let out = s.replace(/([\\`*_[\]~$])/g, '\\$1')
  // Début de ligne : ce qui ouvrirait un titre, une liste, une citation, un tableau ou une formule.
  out = out.replace(/^(\s*)([#>|+-]|\$\$|(\d{1,9})([.)]))/, (_m, sp: string, tok: string, num?: string, dot?: string) => (num ? `${sp}${num}\\${dot}` : `${sp}\\${tok}`))
  return out
}

function wrapMark(s: string, mark: string): string {
  const m = /^(\s*)([\s\S]*?)(\s*)$/.exec(s)!
  return m[2] ? `${m[1]}${mark}${m[2]}${mark}${m[3]}` : s
}

type Delta = { insert?: unknown; attributes?: Record<string, any> }

function runMd(d: Delta): string {
  if (typeof d.insert !== 'string') return ''
  const a = d.attributes ?? {}
  if (a.code && !d.insert.includes('`')) return wrapMark(d.insert, '`')
  let s = escapeInline(d.insert)
  if (a.strike) s = wrapMark(s, '~~')
  if (a.italic) s = wrapMark(s, '*')
  if (a.bold) s = wrapMark(s, '**')
  const href = a.link ? (typeof a.link === 'string' ? a.link : a.link.href) : null
  if (typeof href === 'string' && /^(https?:\/\/|mailto:|\/|#)/i.test(href)) s = `[${s}](${href.replace(/ /g, '%20').replace(/\)/g, '%29')})`
  return s
}

const sourceOf = (n: Y.XmlElement) => n.toArray().map((x) => (x instanceof Y.XmlText ? x.toString() : '')).join('')

/** Formule en ligne : `$source$` ; un `$` de la source est échappé, la source tient sur une ligne et ne commence ni ne finit par une espace. */
export function mathInlineMd(src: string): string {
  let s = src.replace(/\s*\n\s*/g, ' ').trim().replace(/\\[\s\S]|\$/g, (m) => (m === '$' ? '\\$' : m))
  if (!s) return ''
  // Une barre oblique inverse finale isolée (LaTeX invalide) échapperait le $ fermant : elle est omise.
  if (/(?:^|[^\\])(?:\\\\)*\\$/.test(s)) s = s.slice(0, -1).trimEnd()
  return s ? `$${s}$` : ''
}

function inlineMd(node: Y.XmlElement | Y.XmlFragment): string {
  return node.toArray().map((c) => {
    if (c instanceof Y.XmlText) return c.toDelta().map(runMd).join('')
    if (c instanceof Y.XmlElement && c.nodeName === 'mathInline') return mathInlineMd(sourceOf(c))
    if (c instanceof Y.XmlElement && c.nodeName === 'hardBreak') return ' '
    if (c instanceof Y.XmlElement) return inlineMd(c)
    return ''
  }).join('').trim()
}

function fenceFor(src: string): string {
  const longest = Math.max(0, ...(src.match(/`+/g) ?? []).map((r) => r.length))
  return '`'.repeat(Math.max(3, longest + 1))
}
const codeMd = (src: string, lang: string) => {
  const f = fenceFor(src)
  const l = /^[\w+#.-]{1,32}$/.test(lang) && lang !== 'plaintext' ? lang : ''
  return `${f}${l}\n${src}\n${f}`
}
const mathMd = (src: string) => `$$\n${src.trim()}\n$$`

function listMd(list: Y.XmlElement, ordered: boolean, indent: string): string[] {
  const out: string[] = []
  let n = 0
  for (const item of list.toArray()) {
    if (!(item instanceof Y.XmlElement)) continue
    n++
    const marker = ordered ? `${n}.` : '-'
    const pad = ' '.repeat(marker.length + 1)
    let first = true
    for (const c of item.toArray()) {
      if (!(c instanceof Y.XmlElement)) continue
      if (c.nodeName === 'bulletList' || c.nodeName === 'orderedList') {
        out.push(...listMd(c, c.nodeName === 'orderedList', indent + pad))
        continue
      }
      const t = inlineMd(c)
      if (first) { out.push(`${indent}${marker} ${t}`); first = false } else if (t) out.push(`${indent}${pad}${t}`)
    }
    if (first) out.push(`${indent}${marker}`)
  }
  return out
}

/** Blocs d'un texte de diapositive en Markdown (une chaîne par bloc). */
export function fragmentToMarkdown(f: Y.XmlFragment): string[] {
  const blocks: string[] = []
  for (const c of f.toArray()) {
    if (!(c instanceof Y.XmlElement)) continue
    const name = c.nodeName
    if (name === 'paragraph') { const t = inlineMd(c); if (t) blocks.push(t) }
    // Un titre de la zone de texte ne doit pas ouvrir une diapositive à l'import : il devient du gras.
    else if (name === 'heading') { const t = inlineMd(c); if (t) blocks.push(wrapMark(t, '**')) }
    else if (name === 'bulletList' || name === 'orderedList') blocks.push(listMd(c, name === 'orderedList', '').join('\n'))
    else if (name === 'blockquote') {
      const lines = c.toArray().map((p) => (p instanceof Y.XmlElement ? inlineMd(p) : '')).filter(Boolean)
      if (lines.length) blocks.push(lines.map((l) => `> ${l}`).join('\n'))
    } else if (name === 'mathBlock') {
      const src = sourceOf(c)
      if (src.trim()) blocks.push(mathMd(src))
    } else if (name === 'codeBlock') {
      const src = c.toArray().map((x) => (x instanceof Y.XmlText ? x.toString() : '')).join('')
      if (src) blocks.push(codeMd(src, ''))
    }
  }
  return blocks
}

const cellMd = (s: string) => s.replace(/\s*\n\s*/g, ' ').replace(/\|/g, '\\|').trim()
export function tableToMarkdown(cells: string[][]): string {
  if (!cells.length || !cells[0]!.length) return ''
  const row = (r: string[]) => `| ${r.map(cellMd).join(' | ')} |`
  return [row(cells[0]!), `| ${cells[0]!.map(() => '---').join(' | ')} |`, ...cells.slice(1).map(row)].join('\n')
}

const fontSizeOf = (e: SlideElement, d: number) => (typeof e.props.fontSize === 'number' ? e.props.fontSize : d)
const TITLE_MIN_SIZE = 56
/** Lecture de haut en bas, puis de gauche à droite (les éléments proches en hauteur forment une ligne). */
function readingOrder(els: readonly SlideElement[]): SlideElement[] {
  return [...els].sort((a, b) => Math.round(a.y / 40) - Math.round(b.y / 40) || a.x - b.x || a.z - b.z)
}

/** Markdown d'une diapositive : titre, contenu dans l'ordre de lecture, notes. */
export function slideToMarkdown(doc: Y.Doc, slide: Slide): string {
  const parts: string[] = []
  let title: string | null = null
  for (const e of readingOrder(slide.elements)) {
    if (e.type === 'text') {
      const f = textOf(doc, slide.id, e.id)
      const blocks = f ? fragmentToMarkdown(f) : []
      if (!blocks.length) continue
      if (title === null && blocks.length === 1 && !blocks[0]!.includes('\n') && fontSizeOf(e, 48) >= TITLE_MIN_SIZE && !/^([-*]|\d+\.) /.test(blocks[0]!)) { title = blocks[0]!; continue }
      parts.push(blocks.join('\n\n'))
    } else if (e.type === 'table') {
      const t = readTable(doc, slide.id, e.id)
      const md = t ? tableToMarkdown(t.cells) : ''
      if (md) parts.push(md)
    } else if (e.type === 'code') {
      const src = readSource(doc, slide.id, e.id)
      if (src) parts.push(codeMd(src, typeof e.props.language === 'string' ? e.props.language : ''))
    } else if (e.type === 'math') {
      const src = readSource(doc, slide.id, e.id)
      if (src.trim()) parts.push(mathMd(src))
    } else if (e.type === 'chart') {
      // Un graphique : son titre puis un tableau des données (le dessin n'a pas d'équivalent Markdown).
      const md = tableToMarkdown(chartCells(isChartKind(e.props.chart) ? e.props.chart : 'bar', parseData(e.props.data)))
      const name = chartLabel(e).replace(/\s*\n\s*/g, ' ')
      if (md) parts.push(name ? `**${name.replace(/\*/g, '')}**\n\n${md}` : md)
    } else if (e.type === 'embed') {
      // Une vidéo ou une page : un lien (jamais de contenu chargé), avec son titre pour nom.
      const link = embedLink(e.props)
      if (link) parts.push(`[${(embedLabel(e) || link).replace(/[[\]]/g, '')}](${link.replace(/ /g, '%20').replace(/\)/g, '%29')})`)
    } else if (e.type === 'image' && typeof e.props.src === 'string') {
      parts.push(`![${e.alt.replace(/[[\]]/g, '')}](${e.props.src.replace(/ /g, '%20').replace(/\)/g, '%29')})`)
    }
  }
  const out = [`# ${title ?? ''}`.trimEnd(), ...parts]
  if (slide.notes.trim()) out.push(`<!-- notes:\n${slide.notes.trim().replace(/-->/g, '--&gt;')}\n-->`)
  return out.join('\n\n')
}

/** Markdown de toute la présentation (une diapositive après l'autre). */
export function deckToMarkdown(doc: Y.Doc): string {
  return `${listSlides(doc).map((s) => slideToMarkdown(doc, s)).join('\n\n')}\n`
}

// ---------------------------------------------------------------------------------------------
// Import
// ---------------------------------------------------------------------------------------------

/** `math` : `text` est la source LaTeX d'une formule en ligne (`$…$`), sans mise en forme. */
export interface Run { text: string; bold?: boolean; italic?: boolean; strike?: boolean; code?: boolean; href?: string; math?: boolean }
export interface ListItem { runs: Run[]; children: ListNode[] }
export interface ListNode { ordered: boolean; items: ListItem[] }
export type TextBlock = { t: 'p'; runs: Run[] } | { t: 'quote'; runs: Run[] } | { t: 'list'; list: ListNode }
export type OutlineItem =
  | { kind: 'text'; blocks: TextBlock[] }
  | { kind: 'code'; language: string; source: string }
  | { kind: 'math'; source: string }
  | { kind: 'table'; rows: string[][] }
export interface OutlineSlide { title: Run[]; notes: string; items: OutlineItem[] }

/** Mise en forme en ligne : **gras**, *italique*, ~~barré~~, `code`, [lien](url) ; `\x` échappe x. */
export function parseInline(s: string): Run[] {
  const out: Run[] = []
  const push = (text: string, m: Omit<Run, 'text'>) => {
    if (!text) return
    const last = out[out.length - 1]
    if (last && !last.math && !m.math && last.bold === m.bold && last.italic === m.italic && last.strike === m.strike && last.code === m.code && last.href === m.href) last.text += text
    else out.push({ text, ...m })
  }
  const walk = (src: string, m: Omit<Run, 'text'>) => {
    let i = 0
    let buf = ''
    const flush = () => { push(buf, m); buf = '' }
    while (i < src.length) {
      const ch = src[i]!
      if (ch === '\\' && i + 1 < src.length && PUNCT.test(src[i + 1]!)) { buf += src[i + 1]; i += 2; continue }
      if (ch === '`') {
        const end = src.indexOf('`', i + 1)
        if (end > i + 1) { flush(); push(src.slice(i + 1, end), { ...m, code: true }); i = end + 1; continue }
      }
      const pair = src.startsWith('**', i) ? '**' : src.startsWith('~~', i) ? '~~' : ''
      if (pair) {
        const end = src.indexOf(pair, i + 2)
        if (end > i + 2) { flush(); walk(src.slice(i + 2, end), pair === '**' ? { ...m, bold: true } : { ...m, strike: true }); i = end + 2; continue }
      }
      if ((ch === '*' || ch === '_') && src[i + 1] !== ch) {
        let end = src.indexOf(ch, i + 1)
        while (end > 0 && (src[end - 1] === '\\' || src[end + 1] === ch)) end = src.indexOf(ch, end + (src[end + 1] === ch ? 2 : 1))
        const intra = ch === '_' && i > 0 && /\w/.test(src[i - 1]!)
        if (end > i + 1 && !intra && !/\s/.test(src[i + 1]!)) { flush(); walk(src.slice(i + 1, end), { ...m, italic: true }); i = end + 1; continue }
      }
      if (ch === '[') {
        const mm = /^\[((?:\\.|[^\]\\])*)\]\(([^)\s]*)\)/.exec(src.slice(i))
        if (mm) {
          const href = mm[2]!.trim()
          flush()
          if (/^(https?:\/\/|mailto:|\/|#)/i.test(href)) walk(mm[1]!, { ...m, href })
          else walk(mm[1]!, m)
          i += mm[0].length
          continue
        }
      }
      if (ch === '$') {
        // Formule en ligne : ni espace après le $ ouvrant ni avant le fermant, pas de chiffre juste après (« 5 $ et 6 $ »).
        const mm = /^\$(?!\s)((?:\\.|[^$\\\n])+?)(?<!\s)\$(?!\d)/.exec(src.slice(i))
        if (mm) { flush(); push(mm[1]!, { math: true }); i += mm[0].length; continue }
      }
      buf += ch
      i++
    }
    flush()
  }
  walk(s, {})
  return out
}

const plain = (runs: Run[]) => runs.map((r) => r.text).join('')
const FENCE = /^\s*(`{3,}|~{3,})\s*([^`]*)$/
const LIST = /^(\s*)([-*+]|\d{1,9}[.)])\s+(.*)$/
const DELIM = /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/
const widthOf = (s: string) => s.replace(/\t/g, '    ').length

function splitRow(line: string): string[] {
  let s = line.trim()
  if (s.startsWith('|')) s = s.slice(1)
  if (s.endsWith('|') && !s.endsWith('\\|')) s = s.slice(0, -1)
  const cells: string[] = []
  let cur = ''
  for (let i = 0; i < s.length; i++) {
    if (s[i] === '\\' && s[i + 1] === '|') { cur += '|'; i++ } else if (s[i] === '|') { cells.push(cur.trim()); cur = '' } else cur += s[i]
  }
  cells.push(cur.trim())
  return cells.map((c) => c.replace(/<br\s*\/?>/gi, ' '))
}

function buildList(flat: { indent: number; ordered: boolean; runs: Run[] }[]): ListNode {
  const root: ListNode = { ordered: flat[0]!.ordered, items: [] }
  const stack: { indent: number; node: ListNode }[] = [{ indent: flat[0]!.indent, node: root }]
  for (const it of flat) {
    while (stack.length > 1 && it.indent < stack[stack.length - 1]!.indent) stack.pop()
    let top = stack[stack.length - 1]!
    if (it.indent > top.indent) {
      const parent = top.node.items[top.node.items.length - 1]
      if (parent) {
        const node: ListNode = { ordered: it.ordered, items: [] }
        parent.children.push(node)
        top = { indent: it.indent, node }
        stack.push(top)
      }
    }
    top.node.items.push({ runs: it.runs, children: [] })
  }
  return root
}

/** Lit un plan Markdown : chaque titre `#` ou `##` ouvre une diapositive. */
export function parseOutline(md: string): OutlineSlide[] {
  const lines = md.replace(/^﻿/, '').replace(/\r\n?/g, '\n').split('\n')
  const slides: OutlineSlide[] = []
  let cur: OutlineSlide | null = null
  let blocks: TextBlock[] = []
  let flat: { indent: number; ordered: boolean; runs: Run[] }[] = []
  const newSlide = (): OutlineSlide => { const s: OutlineSlide = { title: [], notes: '', items: [] }; slides.push(s); return s }
  const flushList = () => { if (flat.length) { blocks.push({ t: 'list', list: buildList(flat) }); flat = [] } }
  const flushText = () => {
    flushList()
    if (blocks.length) { (cur ??= newSlide()).items.push({ kind: 'text', blocks }); blocks = [] }
  }
  const add = (item: OutlineItem) => { flushText(); (cur ??= newSlide()).items.push(item) }

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!
    const trimmed = line.trim()
    if (!trimmed) { flushList(); continue }

    const fence = FENCE.exec(line)
    if (fence) {
      const mark = fence[1]!
      const src: string[] = []
      i++
      while (i < lines.length) {
        const t = lines[i]!.trim()
        if (/^(`+|~+)$/.test(t) && t[0] === mark[0] && t.length >= mark.length) break
        src.push(lines[i]!)
        i++
      }
      add({ kind: 'code', language: (fence[2]!.trim().split(/\s+/)[0] ?? '').replace(/^\{?\.?|\}$/g, ''), source: src.join('\n') })
      continue
    }

    if (trimmed.startsWith('$$')) {
      let body = trimmed.slice(2)
      if (body.endsWith('$$')) body = body.slice(0, -2)
      else {
        const src = [body]
        i++
        while (i < lines.length) {
          const t = lines[i]!.trim()
          if (t.endsWith('$$')) { src.push(t.slice(0, -2)); break }
          src.push(lines[i]!)
          i++
        }
        body = src.join('\n')
      }
      add({ kind: 'math', source: body.trim() })
      continue
    }

    if (trimmed.startsWith('<!--')) {
      const src: string[] = []
      let first = trimmed.slice(4)
      while (!first.includes('-->') && i + 1 < lines.length) { src.push(first); i++; first = lines[i]!.trimEnd() }
      src.push(first.split('-->')[0]!)
      const body = src.join('\n').trim()
      if (/^notes:/i.test(body)) {
        flushText()
        const s = (cur ??= newSlide())
        s.notes = (s.notes ? `${s.notes}\n` : '') + body.replace(/^notes:\s*/i, '').replace(/--&gt;/g, '-->').trim()
      }
      continue
    }

    const h = /^\s{0,3}(#{1,6})(?:\s+(.*?))?\s*#*\s*$/.exec(line)
    if (h) {
      if (h[1]!.length <= 2) {
        flushText()
        cur = newSlide()
        cur.title = parseInline(h[2] ?? '')
      } else {
        flushList()
        blocks.push({ t: 'p', runs: parseInline(h[2] ?? '').map((r) => ({ ...r, bold: true })) })
      }
      continue
    }

    if (trimmed.includes('|') && i + 1 < lines.length && DELIM.test(lines[i + 1]!) && lines[i + 1]!.includes('-') && (lines[i + 1]!.includes('|') || trimmed.startsWith('|'))) {
      const header = splitRow(line)
      const rows = [header]
      i += 2
      while (i < lines.length && lines[i]!.trim() && lines[i]!.includes('|')) {
        const r = splitRow(lines[i]!)
        rows.push(header.map((_, c) => r[c] ?? ''))
        i++
      }
      i--
      add({ kind: 'table', rows })
      continue
    }

    if (/^\s{0,3}([-*_])(\s*\1){2,}\s*$/.test(line)) { flushList(); continue }
    if (/^\s*!\[[^\]]*\]\([^)]*\)\s*$/.test(line)) { flushList(); continue }

    const li = LIST.exec(line)
    if (li) {
      if (flat.length && widthOf(li[1]!) === flat[0]!.indent && /\d/.test(li[2]!) !== flat[0]!.ordered) flushList()
      flat.push({ indent: widthOf(li[1]!), ordered: /\d/.test(li[2]!), runs: parseInline(li[3]!) })
      continue
    }
    if (flat.length && /^\s+\S/.test(line)) {
      flat[flat.length - 1]!.runs.push(...parseInline(` ${trimmed}`))
      continue
    }
    flushList()
    if (/^\s{0,3}>/.test(line)) blocks.push({ t: 'quote', runs: parseInline(line.replace(/^\s{0,3}>\s?/, '')) })
    else blocks.push({ t: 'p', runs: parseInline(trimmed) })
  }
  flushText()
  return slides
}

// --- Écriture dans le document ---

export interface ImportReport {
  /** Diapositives créées. */
  slides: number
  /** Diapositives du plan ignorées faute de place (limite de diapositives). */
  skippedSlides: number
  /** Textes, formules ou blocs de code raccourcis à la limite de taille. */
  truncatedTexts: number
  /** Tableaux dont des lignes, colonnes ou cellules ont été coupées. */
  truncatedTables: number
  /** Éléments ignorés faute de place sur la diapositive (limite d'éléments). */
  skippedElements: number
}
export const hasTruncation = (r: ImportReport) => r.skippedSlides + r.truncatedTexts + r.truncatedTables + r.skippedElements > 0

const MARGIN_X = 120
const BODY_W = SLIDE_W - 2 * MARGIN_X
const GAP = 28
const BODY_TOP = 250
const BOTTOM = SLIDE_H - 60
const TEXT_SIZE = 40
const TITLE_SIZE = 64

function textHeight(blocks: TextBlock[], size: number, width: number): number {
  const lineCount = (runs: Run[], inset: number) => Math.max(1, Math.ceil((plain(runs).length * size * 0.52) / Math.max(1, width - inset)))
  let lines = 0
  let paras = 0
  const walkList = (l: ListNode, depth: number) => {
    for (const it of l.items) { lines += lineCount(it.runs, 56 + depth * 56); paras++; it.children.forEach((c) => walkList(c, depth + 1)) }
  }
  for (const b of blocks) {
    if (b.t === 'list') walkList(b.list, 0)
    else { lines += lineCount(b.runs, b.t === 'quote' ? 40 : 0); paras++ }
  }
  return Math.ceil(lines * size * 1.2 + paras * size * 0.35) + 8
}

function fillPara(para: Y.XmlElement, runs: Run[]): void {
  let t: Y.XmlText | null = null
  let at = 0
  for (const r of runs) {
    if (r.math) {
      // Formule en ligne : un nœud `mathInline` dont le texte est la source LaTeX (comme dans une page).
      const el = new Y.XmlElement('mathInline')
      para.push([el])
      const src = new Y.XmlText()
      el.push([src])
      src.insert(0, r.text)
      t = null
      continue
    }
    if (!t) { t = new Y.XmlText(); para.push([t]); at = 0 }
    // Les marques absentes sont écrites à null : sans cela le texte hériterait de celles du précédent.
    t.insert(at, r.text, { bold: r.bold ? {} : null, italic: r.italic ? {} : null, strike: r.strike ? {} : null, code: r.code ? {} : null, link: r.href ? { href: r.href } : null })
    at += r.text.length
  }
  if (!runs.length) para.push([new Y.XmlText()])
}
function fillRuns(parent: Y.XmlElement, runs: Run[]): void {
  const para = new Y.XmlElement('paragraph')
  parent.push([para])
  fillPara(para, runs)
}
function fillList(parent: Y.XmlFragment | Y.XmlElement, list: ListNode): void {
  const ul = new Y.XmlElement(list.ordered ? 'orderedList' : 'bulletList')
  parent.push([ul])
  for (const it of list.items) {
    const li = new Y.XmlElement('listItem')
    ul.push([li])
    fillRuns(li, it.runs)
    for (const c of it.children) fillList(li, c)
  }
}

/** Coupe les runs au-delà de `budget.left` caractères (limite de texte) ; renvoie true si quelque chose a été coupé. */
function clipRuns(runs: Run[], budget: { left: number }): boolean {
  let cut = false
  for (const r of runs) {
    if (r.text.length > budget.left) { r.text = r.text.slice(0, Math.max(0, budget.left)); cut = true }
    budget.left -= r.text.length
  }
  return cut
}
function clipBlocks(blocks: TextBlock[]): boolean {
  const budget = { left: MAX_TEXT }
  let cut = false
  const walk = (l: ListNode) => { for (const it of l.items) { cut = clipRuns(it.runs, budget) || cut; it.children.forEach(walk) } }
  for (const b of blocks) { if (b.t === 'list') walk(b.list); else cut = clipRuns(b.runs, budget) || cut }
  return cut
}

/**
 * Crée les diapositives d'un plan à la suite de celles du document, en une seule transaction (une seule
 * annulation). Une présentation neuve (une seule diapositive vide) est remplacée plutôt que complétée.
 * Les limites de l'ADR 0023 sont respectées ; ce qui dépasse est compté dans le rapport.
 */
export function applyOutline(doc: Y.Doc, outline: readonly OutlineSlide[]): ImportReport {
  const report: ImportReport = { slides: 0, skippedSlides: 0, truncatedTexts: 0, truncatedTables: 0, skippedElements: 0 }
  doc.transact(() => {
    const before = listSlides(doc)
    const fresh = before.length === 1 && before[0]!.elements.length === 0 && !before[0]!.notes
    let after: string | null = slideIds(doc).pop() ?? null
    for (const s of outline) {
      const id = createSlide(doc, { afterId: after })
      if (!id) { report.skippedSlides++; continue }
      after = id
      // La diapositive vide d'une présentation neuve cède sa place dès la première créée (elle compte dans la limite).
      if (fresh && report.slides === 0) deleteSlide(doc, before[0]!.id)
      report.slides++
      writeSlide(doc, id, s, report)
    }
  }, LOCAL)
  return report
}

function writeSlide(doc: Y.Doc, id: string, s: OutlineSlide, report: ImportReport): void {
  let count = 0
  const room = () => count < MAX_ELEMENTS || (report.skippedElements++, false)
  let y = BODY_TOP
  if (s.notes) {
    const notes = slidesOf(doc).get(id)!.get('notes') as Y.Text
    notes.insert(0, s.notes.slice(0, MAX_TEXT))
    if (s.notes.length > MAX_TEXT) report.truncatedTexts++
  }
  const title = s.title.filter((r) => r.text)
  if (title.length && room()) {
    count++
    if (clipRuns(title, { left: MAX_TEXT })) report.truncatedTexts++
    const eid = addElement(doc, id, { type: 'text', x: MARGIN_X, y: 70, w: BODY_W, h: 150, props: { fontSize: TITLE_SIZE } })
    const f = eid ? textOf(doc, id, eid) : null
    if (f) { const p = new Y.XmlElement('paragraph'); f.push([p]); fillPara(p, title) }
  }
  const place = (h: number) => {
    const top = Math.min(y, BOTTOM - 80)
    const height = Math.max(80, Math.min(h, BOTTOM - top))
    y = top + height + GAP
    return { x: MARGIN_X, y: top, w: BODY_W, h: height }
  }
  for (const item of s.items) {
    if (!room()) continue
    count++
    if (item.kind === 'text') {
      if (clipBlocks(item.blocks)) report.truncatedTexts++
      const eid = addElement(doc, id, { type: 'text', ...place(textHeight(item.blocks, TEXT_SIZE, BODY_W)), props: { fontSize: TEXT_SIZE } })
      const f = eid ? textOf(doc, id, eid) : null
      if (!f) continue
      for (const b of item.blocks) {
        if (b.t === 'list') fillList(f, b.list)
        else if (b.t === 'quote') { const q = new Y.XmlElement('blockquote'); f.push([q]); fillRuns(q, b.runs) } else { const p = new Y.XmlElement('paragraph'); f.push([p]); fillPara(p, b.runs) }
      }
    } else if (item.kind === 'code') {
      const lines = item.source.split('\n').length
      if (item.source.length > MAX_TEXT) report.truncatedTexts++
      const lang = /^[\w+#.-]{1,32}$/.test(item.language) ? item.language.toLowerCase() : 'plaintext'
      addElement(doc, id, { type: 'code', ...place(Math.ceil(lines * 28 * 1.45 + 56)), props: { fontSize: 28, language: lang }, text: item.source })
    } else if (item.kind === 'math') {
      if (item.source.length > MAX_TEXT) report.truncatedTexts++
      addElement(doc, id, { type: 'math', ...place(Math.max(140, 150 * item.source.split('\n').length)), props: { fontSize: 56 }, text: item.source })
    } else {
      let cut = item.rows.length > MAX_TABLE_ROWS || (item.rows[0]?.length ?? 0) > MAX_TABLE_COLS
      const rows = item.rows.slice(0, MAX_TABLE_ROWS).map((r) => r.slice(0, MAX_TABLE_COLS).map((c) => { if (c.length > MAX_CELL_TEXT) cut = true; return c.slice(0, MAX_CELL_TEXT) }))
      if (cut) report.truncatedTables++
      const eid = addElement(doc, id, { type: 'table', ...place(rows.length * 68 + 8), rows: rows.length, cols: rows[0]?.length ?? 1, props: { fontSize: 32, header: true } })
      const t = eid ? readTable(doc, id, eid) : null
      if (eid && t) rows.forEach((r, ri) => r.forEach((c, ci) => { if (c) setCell(doc, id, eid, t.rowIds[ri]!, t.colIds[ci]!, c) }))
    }
  }
}

/** Importe un texte Markdown dans le document ; null si le texte ne contient aucune diapositive. */
export function importMarkdown(doc: Y.Doc, md: string): ImportReport | null {
  const outline = parseOutline(md)
  return outline.length ? applyOutline(doc, outline) : null
}
