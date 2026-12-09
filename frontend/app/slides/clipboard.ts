import * as Y from 'yjs'
import {
  LOCAL, MAX_CELL_TEXT, MAX_ELEMENTS, MAX_SLIDES, MAX_TABLE_COLS, MAX_TABLE_ROWS, MAX_TEXT, addElement, createSlide, newId, readSlide, readSource, readTable,
  setCell, setSection, slidesOf, textOf, updateElement, type ElementType, type Props, type SlideElement,
} from './model.ts'
import { safeHref } from './render.ts'
import { cleanChartProps } from './chart.ts'
import { cleanEmbedProps } from './embed.ts'
import { cleanConnectorProps } from './connectors.ts'
import { cleanShapeProps } from './shapes.ts'

/**
 * Presse-papiers des présentations (ADR 0023, issue #495) : copier des éléments ou des diapositives d'une
 * présentation à l'autre. La charge utile est un JSON versionné, écrit dans le presse-papiers système sous un
 * type MIME propre et, pour les navigateurs qui ne gardent que le texte, en `text/plain` précédé d'un marqueur.
 *
 * Tout ce qui vient du presse-papiers est une entrée non fiable : `decodeClip` reconstruit un objet neuf à
 * partir de champs connus (types, nombres bornés, URL d'envoi `/uploads/...` seulement, textes bornés par les
 * limites de l'ADR) et rejette ce qui dépasse. Les identifiants ne sont jamais repris : la collation recrée
 * ceux des éléments, des groupes et des lignes de tableau.
 */

export const CLIP_MIME = 'application/x-looty-slides+json'
export const CLIP_APP = 'looty-slides'
export const CLIP_VERSION = 1
/** Première ligne du repli `text/plain`. */
export const CLIP_MARKER = `LOOTY-SLIDES/${CLIP_VERSION}`
/** Taille maximale du texte d'une charge utile (au-delà : refusée sans être analysée). */
export const MAX_CLIP_CHARS = 8_000_000
/** Nombre maximal d'éléments, toutes diapositives confondues. */
export const MAX_CLIP_ELEMENTS = 3000

/** Passage de texte avec ses marques (gras, italique, souligné, barré, code, lien). */
export interface ClipRun { t: string; b?: 1; i?: 1; u?: 1; s?: 1; c?: 1; l?: string }
export type ClipNode = { n: string; a?: { level?: number; start?: number }; c?: ClipNode[] } | { d: ClipRun[] }

export interface ClipElement {
  type: ElementType
  /** Identifiant d'origine : les connecteurs de la charge utile s'y réfèrent (recréé à la collation). */
  id?: string
  x: number
  y: number
  w: number
  h: number
  rotation: number
  locked: boolean
  /** Groupe d'origine (n'a de sens que dans la charge utile : recréé à la collation). */
  group: string
  alt: string
  props: Props
  text?: ClipNode[]
  source?: string
  cells?: string[][]
}

export interface ClipSlide { background: string; layout: string; notes: string; section: string; elements: ClipElement[] }

export interface ClipPayload {
  app: typeof CLIP_APP
  v: number
  kind: 'elements' | 'slides'
  /** Page et origine de la présentation copiée : décident s'il faut recopier les pièces jointes. */
  page: string
  origin: string
  /** Diapositive d'où viennent les éléments copiés. */
  slide: string
  size: { w: number; h: number }
  elements: ClipElement[]
  slides: ClipSlide[]
}

export type ClipFailure = 'not-looty' | 'invalid' | 'newer' | 'too-large'
export type ClipResult = { ok: true; payload: ClipPayload } | { ok: false; reason: ClipFailure }

const TYPES = new Set<string>(['text', 'rect', 'ellipse', 'line', 'arrow', 'icon', 'image', 'table', 'code', 'math', 'embed', 'shape', 'connector', 'chart'])
const NODES = new Set(['paragraph', 'bulletList', 'orderedList', 'listItem', 'blockquote', 'hardBreak', 'heading', 'codeBlock', 'mathInline', 'mathBlock'])
const FORBIDDEN_KEYS = new Set(['__proto__', 'constructor', 'prototype'])
const UPLOAD = /^\/uploads\/[A-Za-z0-9._-]+$/
const BACKGROUND = /^(?:#[0-9a-fA-F]{6}|[a-z][a-z0-9-]{0,23})$/
const MAX_COORD = 100_000
const MAX_DEPTH = 8
const MAX_NODES = 2000

// --- Lecture du document (copie) ---

function runsOf(t: Y.XmlText): ClipRun[] {
  const out: ClipRun[] = []
  for (const d of t.toDelta() as { insert?: unknown; attributes?: Record<string, any> }[]) {
    if (typeof d.insert !== 'string' || !d.insert) continue
    const a = d.attributes ?? {}
    const r: ClipRun = { t: d.insert }
    if (a.bold) r.b = 1
    if (a.italic) r.i = 1
    if (a.underline) r.u = 1
    if (a.strike) r.s = 1
    if (a.code) r.c = 1
    const href = a.link ? safeHref(a.link.href ?? a.link) : null
    if (href) r.l = href
    out.push(r)
  }
  return out
}

function nodesOf(parent: Y.XmlFragment | Y.XmlElement): ClipNode[] {
  const out: ClipNode[] = []
  for (const c of parent.toArray()) {
    if (c instanceof Y.XmlText) out.push({ d: runsOf(c) })
    else if (c instanceof Y.XmlElement) {
      const n: { n: string; a?: { level?: number; start?: number }; c: ClipNode[] } = { n: c.nodeName, c: nodesOf(c) }
      const level = Number(c.getAttribute('level'))
      const start = Number(c.getAttribute('start'))
      if (Number.isFinite(level) || Number.isFinite(start)) n.a = { ...(Number.isFinite(level) ? { level } : {}), ...(Number.isFinite(start) ? { start } : {}) }
      out.push(n)
    }
  }
  return out
}

function elementOut(doc: Y.Doc, slideId: string, e: SlideElement): ClipElement {
  const out: ClipElement = { type: e.type, id: e.id, x: e.x, y: e.y, w: e.w, h: e.h, rotation: e.rotation, locked: e.locked, group: e.groupId, alt: e.alt, props: { ...e.props } }
  if (e.type === 'text') { const f = textOf(doc, slideId, e.id); out.text = f ? nodesOf(f) : [] }
  else if (e.type === 'code' || e.type === 'math') out.source = readSource(doc, slideId, e.id)
  else if (e.type === 'table') out.cells = readTable(doc, slideId, e.id)?.cells ?? [['']]
  return out
}

function base(doc: Y.Doc, kind: ClipPayload['kind'], pageId: string, slide: string): ClipPayload {
  const m = doc.getMap<any>('meta')
  const w = Number(m.get('width')) || 1920
  const h = Number(m.get('height')) || 1080
  return { app: CLIP_APP, v: CLIP_VERSION, kind, page: pageId, origin: typeof location === 'undefined' ? '' : location.origin, slide, size: { w, h }, elements: [], slides: [] }
}

/** Éléments à copier (du fond vers le dessus) ; null s'il n'y en a aucun. */
export function copyElements(doc: Y.Doc, slideId: string, ids: readonly string[], pageId: string): ClipPayload | null {
  const s = readSlide(doc, slideId)
  if (!s) return null
  const set = new Set(ids)
  const els = s.elements.filter((e) => set.has(e.id))
  if (!els.length) return null
  const p = base(doc, 'elements', pageId, slideId)
  p.elements = els.map((e) => elementOut(doc, slideId, e))
  return p
}

/** Diapositives à copier, dans l'ordre de la présentation. */
export function copySlides(doc: Y.Doc, slideIds: readonly string[], pageId: string): ClipPayload | null {
  const set = new Set(slideIds)
  const p = base(doc, 'slides', pageId, '')
  for (const id of [...slidesOf(doc).keys()].filter((k) => set.has(k)).sort((a, b) => (slidesOf(doc).get(a)!.get('pos') ?? 0) - (slidesOf(doc).get(b)!.get('pos') ?? 0))) {
    const s = readSlide(doc, id)
    if (s) p.slides.push({ background: s.background, layout: s.layout, notes: s.notes, section: s.section, elements: s.elements.map((e) => elementOut(doc, id, e)) })
  }
  return p.slides.length ? p : null
}

/** Texte à écrire dans le presse-papiers : le JSON seul (type MIME propre) et le repli `text/plain` avec marqueur. Null au-delà de la taille permise. */
export function encodeClip(p: ClipPayload): { json: string; text: string } | null {
  const json = JSON.stringify(p)
  return json.length > MAX_CLIP_CHARS ? null : { json, text: `${CLIP_MARKER}\n${json}` }
}

// --- Lecture du presse-papiers (collage) : entrée non fiable ---

const isObj = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v)
const fin = (v: unknown, min: number, max: number, d: number) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(max, Math.max(min, v)) : d)
const text = (v: unknown, max: number) => (typeof v === 'string' ? v.slice(0, max) : '')

function cleanRuns(raw: unknown, budget: { chars: number }): ClipRun[] {
  const out: ClipRun[] = []
  if (!Array.isArray(raw)) return out
  for (const r of raw.slice(0, 500)) {
    if (!isObj(r) || typeof r.t !== 'string' || !r.t || budget.chars <= 0) continue
    const t = r.t.slice(0, budget.chars)
    budget.chars -= t.length
    const run: ClipRun = { t }
    if (r.b) run.b = 1
    if (r.i) run.i = 1
    if (r.u) run.u = 1
    if (r.s) run.s = 1
    if (r.c) run.c = 1
    const href = typeof r.l === 'string' ? safeHref(r.l.slice(0, 2000)) : null
    if (href) run.l = href
    out.push(run)
  }
  return out
}

function cleanNodes(raw: unknown, budget: { nodes: number; chars: number }, depth: number): ClipNode[] {
  const out: ClipNode[] = []
  if (!Array.isArray(raw) || depth > MAX_DEPTH) return out
  for (const c of raw.slice(0, 500)) {
    if (!isObj(c) || budget.nodes <= 0) continue
    budget.nodes--
    if (Array.isArray(c.d)) out.push({ d: cleanRuns(c.d, budget) })
    else if (typeof c.n === 'string' && NODES.has(c.n)) {
      const n: { n: string; a?: { level?: number; start?: number }; c: ClipNode[] } = { n: c.n, c: cleanNodes(c.c, budget, depth + 1) }
      const a = isObj(c.a) ? c.a : {}
      const level = typeof a.level === 'number' && Number.isFinite(a.level) ? Math.min(3, Math.max(1, Math.round(a.level))) : undefined
      const start = typeof a.start === 'number' && Number.isFinite(a.start) ? Math.min(100000, Math.max(0, Math.round(a.start))) : undefined
      if (level !== undefined || start !== undefined) n.a = { ...(level !== undefined ? { level } : {}), ...(start !== undefined ? { start } : {}) }
      out.push(n)
    }
  }
  return out
}

function cleanProps(raw: unknown): Props {
  const out: Props = {}
  if (!isObj(raw)) return out
  let n = 0
  for (const [k, v] of Object.entries(raw)) {
    if (n >= 32) break
    if (!/^[A-Za-z][A-Za-z0-9_]{0,31}$/.test(k) || FORBIDDEN_KEYS.has(k)) continue
    if (typeof v === 'string') out[k] = v.slice(0, 500)
    else if (typeof v === 'number' && Number.isFinite(v)) out[k] = v
    else if (typeof v === 'boolean') out[k] = v
    else continue
    n++
  }
  return out
}

function cleanElement(raw: unknown): ClipElement | null {
  if (!isObj(raw) || typeof raw.type !== 'string' || !TYPES.has(raw.type)) return null
  const type = raw.type as ElementType
  let props = cleanProps(raw.props)
  // Seul un fichier envoyé à Looty est accepté : pas d'adresse extérieure ni de schéma exotique.
  if (type === 'image') {
    const src = props.src
    if (typeof src !== 'string' || !UPLOAD.test(src) || src.includes('..')) return null
  }
  // Une intégration est revalidée (vidéo admise ou identifiants de page) : le reste de ses propriétés est écarté.
  if (type === 'embed') {
    const clean = cleanEmbedProps(props)
    if (!clean) return null
    props = clean
  }
  // Un graphique est revalidé : type, titre et données bornées (12 catégories, 6 séries).
  if (type === 'chart') {
    const clean = cleanChartProps(props)
    if (!clean) return null
    props = clean
  }
  // Forme et connecteur : propriétés revalidées (forme connue, côtés, tracé).
  if (type === 'shape') {
    const clean = cleanShapeProps(props)
    if (!clean) return null
    props = clean
  }
  if (type === 'connector') props = cleanConnectorProps(props)
  const e: ClipElement = {
    type, ...(typeof raw.id === 'string' && raw.id ? { id: text(raw.id, 100) } : {}), x: fin(raw.x, -MAX_COORD, MAX_COORD, 0), y: fin(raw.y, -MAX_COORD, MAX_COORD, 0), w: fin(raw.w, 1, MAX_COORD, 100), h: fin(raw.h, 1, MAX_COORD, 100),
    rotation: fin(raw.rotation, -360, 360, 0), locked: raw.locked === true, group: text(raw.group, 100), alt: text(raw.alt, 500), props,
  }
  if (type === 'text') {
    const nodes = cleanNodes(raw.text, { nodes: MAX_NODES, chars: MAX_TEXT }, 0)
    e.text = nodes
  } else if (type === 'code' || type === 'math') e.source = text(raw.source, MAX_TEXT)
  else if (type === 'table') {
    const rows = Array.isArray(raw.cells) ? raw.cells.filter(Array.isArray).slice(0, MAX_TABLE_ROWS) as unknown[][] : []
    const cols = Math.min(MAX_TABLE_COLS, Math.max(1, ...rows.map((r) => r.length)))
    const cells = rows.map((r) => Array.from({ length: cols }, (_, i) => text(r[i], MAX_CELL_TEXT)))
    e.cells = cells.length ? cells : [['']]
  }
  return e
}

function cleanElements(raw: unknown): ClipElement[] | 'too-large' {
  if (!Array.isArray(raw)) return []
  if (raw.length > MAX_ELEMENTS) return 'too-large'
  return raw.map(cleanElement).filter((e): e is ClipElement => !!e)
}

/**
 * Analyse le contenu du presse-papiers. `raw` est soit le JSON (type MIME propre), soit le repli `text/plain`
 * (marqueur puis JSON). Tout autre texte donne `not-looty` : c'est alors un collage venu de l'extérieur.
 */
export function decodeClip(raw: string): ClipResult {
  if (typeof raw !== 'string') return { ok: false, reason: 'not-looty' }
  let body = raw.trimStart()
  let marked = false
  if (body.startsWith('LOOTY-SLIDES/')) {
    const nl = body.indexOf('\n')
    const ver = Number(/^LOOTY-SLIDES\/(\d+)$/.exec(nl < 0 ? body : body.slice(0, nl).trim())?.[1])
    if (!Number.isFinite(ver)) return { ok: false, reason: 'invalid' }
    if (ver > CLIP_VERSION) return { ok: false, reason: 'newer' }
    body = nl < 0 ? '' : body.slice(nl + 1)
    marked = true
  }
  if (!marked && !body.startsWith('{')) return { ok: false, reason: 'not-looty' }
  if (body.length > MAX_CLIP_CHARS) return { ok: false, reason: 'too-large' }
  let o: unknown
  try { o = JSON.parse(body) } catch { return { ok: false, reason: marked ? 'invalid' : 'not-looty' } }
  if (!isObj(o) || o.app !== CLIP_APP) return { ok: false, reason: marked ? 'invalid' : 'not-looty' }
  if (typeof o.v !== 'number' || !Number.isInteger(o.v) || o.v < 1) return { ok: false, reason: 'invalid' }
  if (o.v > CLIP_VERSION) return { ok: false, reason: 'newer' }
  if (o.kind !== 'elements' && o.kind !== 'slides') return { ok: false, reason: 'invalid' }
  const size = isObj(o.size) ? o.size : {}
  const p: ClipPayload = {
    app: CLIP_APP, v: o.v, kind: o.kind, page: text(o.page, 64), origin: text(o.origin, 300), slide: text(o.slide, 64),
    size: { w: fin(size.w, 1, MAX_COORD, 1920), h: fin(size.h, 1, MAX_COORD, 1080) }, elements: [], slides: [],
  }
  let total = 0
  if (o.kind === 'elements') {
    const els = cleanElements(o.elements)
    if (els === 'too-large') return { ok: false, reason: 'too-large' }
    p.elements = els
    total = els.length
  } else {
    if (!Array.isArray(o.slides)) return { ok: false, reason: 'invalid' }
    if (o.slides.length > MAX_SLIDES) return { ok: false, reason: 'too-large' }
    for (const s of o.slides) {
      if (!isObj(s)) continue
      const els = cleanElements(s.elements)
      if (els === 'too-large') return { ok: false, reason: 'too-large' }
      total += els.length
      if (total > MAX_CLIP_ELEMENTS) return { ok: false, reason: 'too-large' }
      const bg = typeof s.background === 'string' && BACKGROUND.test(s.background) ? s.background : 'default'
      const layout = typeof s.layout === 'string' && /^[a-z][a-z0-9-]{0,23}$/.test(s.layout) ? s.layout : 'blank'
      p.slides.push({ background: bg, layout, notes: text(s.notes, MAX_TEXT), section: text(s.section, 200), elements: els })
    }
  }
  if (total > MAX_CLIP_ELEMENTS) return { ok: false, reason: 'too-large' }
  if (!(o.kind === 'elements' ? p.elements.length : p.slides.length)) return { ok: false, reason: 'invalid' }
  return { ok: true, payload: p }
}

// --- Pièces jointes ---

/** Fichiers envoyés (`/uploads/...`) utilisés par les images de la charge utile. */
export function clipImageSources(p: ClipPayload): string[] {
  const out = new Set<string>()
  const scan = (els: readonly ClipElement[]) => { for (const e of els) if ((e.type === 'image' || (e.type === 'embed' && e.props.kind === 'video')) && typeof e.props.src === 'string' && UPLOAD.test(e.props.src)) out.add(e.props.src) }
  scan(p.elements)
  for (const s of p.slides) scan(s.elements)
  return [...out]
}

/**
 * Remplace l'adresse des images (`map`) ; une image dont l'adresse est associée à `null` est retirée.
 * Les adresses absentes de `map` sont conservées. Renvoie une charge utile neuve.
 */
export function remapImages(p: ClipPayload, map: ReadonlyMap<string, string | null>): ClipPayload {
  const fix = (els: ClipElement[]) => els.flatMap((e): ClipElement[] => {
    if ((e.type !== 'image' && !(e.type === 'embed' && e.props.kind === 'video')) || typeof e.props.src !== 'string' || !map.has(e.props.src)) return [e]
    const to = map.get(e.props.src)
    return to ? [{ ...e, props: { ...e.props, src: to } }] : []
  })
  return { ...p, elements: fix(p.elements), slides: p.slides.map((s) => ({ ...s, elements: fix(s.elements) })) }
}

// --- Collage dans le document ---

function fill(parent: Y.XmlFragment | Y.XmlElement, nodes: readonly ClipNode[]) {
  for (const c of nodes) {
    if ('d' in c) {
      const t = new Y.XmlText()
      parent.push([t])
      let at = 0
      for (const r of c.d) {
        const attrs: Record<string, unknown> = {}
        if (r.b) attrs.bold = {}
        if (r.i) attrs.italic = {}
        if (r.u) attrs.underline = {}
        if (r.s) attrs.strike = {}
        if (r.c) attrs.code = {}
        if (r.l) attrs.link = { href: r.l }
        t.insert(at, r.t, Object.keys(attrs).length ? attrs : undefined)
        at += r.t.length
      }
    } else {
      const el = new Y.XmlElement(c.n)
      parent.push([el])
      for (const [k, v] of Object.entries(c.a ?? {})) (el as unknown as { setAttribute(k: string, v: unknown): void }).setAttribute(k, v)
      fill(el, c.c ?? [])
    }
  }
}

/** Crée les éléments dans une diapositive (nouveaux identifiants, groupes recréés) ; s'arrête à la limite. À appeler dans une transaction. */
function pasteInto(doc: Y.Doc, slideId: string, elements: readonly ClipElement[], dx: number, dy: number): string[] {
  const out: string[] = []
  const sizes = new Map<string, number>()
  for (const e of elements) if (e.group) sizes.set(e.group, (sizes.get(e.group) ?? 0) + 1)
  const groups = new Map<string, string>()
  const created = new Map<string, string>()
  const links: { id: string; e: ClipElement }[] = []
  for (const e of elements) {
    // Un connecteur est créé détaché puis réaccroché aux copies de ses éléments, une fois tous créés.
    const props = e.type === 'connector' ? Object.fromEntries(Object.entries(e.props).filter(([k]) => k !== 'from' && k !== 'to')) : e.props
    const id = addElement(doc, slideId, {
      type: e.type, x: e.x + dx, y: e.y + dy, w: e.w, h: e.h, rotation: e.type === 'connector' ? 0 : e.rotation, props, alt: e.alt,
      text: e.type === 'code' || e.type === 'math' ? e.source : undefined, rows: e.cells?.length, cols: e.cells?.[0]?.length,
    })
    if (!id) break
    out.push(id)
    if (e.id) created.set(e.id, id)
    if (e.type === 'connector') links.push({ id, e })
    if (e.type === 'text') {
      const f = textOf(doc, slideId, id)
      if (f) {
        fill(f, e.text?.length ? e.text : [{ n: 'paragraph', c: [] }])
      }
    } else if (e.type === 'table' && e.cells) {
      const t = readTable(doc, slideId, id)
      if (t) e.cells.forEach((row, r) => row.forEach((v, c) => { if (v && t.rowIds[r] && t.colIds[c]) setCell(doc, slideId, id, t.rowIds[r]!, t.colIds[c]!, v) }))
    }
    let group = ''
    if (e.group && (sizes.get(e.group) ?? 0) > 1) {
      if (!groups.has(e.group)) groups.set(e.group, newId())
      group = groups.get(e.group)!
    }
    if (group || e.locked) updateElement(doc, slideId, id, { ...(group ? { groupId: group } : {}), ...(e.locked ? { locked: true } : {}) })
  }
  for (const { id, e } of links) {
    const from = typeof e.props.from === 'string' ? created.get(e.props.from) : undefined
    const to = typeof e.props.to === 'string' ? created.get(e.props.to) : undefined
    const p = e.props
    const num = (v: unknown) => (typeof v === 'number' ? v : 0)
    // Un bout dont l'élément n'a pas été collé reste libre, décalé comme la copie.
    updateElement(doc, slideId, id, {
      props: {
        ...(from ? { from } : { sx: num(p.sx) + dx, sy: num(p.sy) + dy }),
        ...(to ? { to } : { ex: num(p.ex) + dx, ey: num(p.ey) + dy }),
      },
    })
  }
  return out
}

/** Colle des éléments dans une diapositive, décalés de (dx, dy). Une seule transaction (une seule annulation). */
export function pasteElements(doc: Y.Doc, slideId: string, p: ClipPayload, dx = 0, dy = 0): string[] {
  let ids: string[] = []
  doc.transact(() => { ids = pasteInto(doc, slideId, p.elements, dx, dy) }, LOCAL)
  return ids
}

/** Colle des diapositives après `afterId`. Renvoie leurs identifiants ; s'arrête à la limite de diapositives. */
export function pasteSlides(doc: Y.Doc, afterId: string | null, p: ClipPayload): string[] {
  const out: string[] = []
  doc.transact(() => {
    let prev = afterId
    for (const s of p.slides) {
      const id = createSlide(doc, { afterId: prev, background: s.background, layout: s.layout })
      if (!id) break
      out.push(id)
      prev = id
      const notes = slidesOf(doc).get(id)?.get('notes')
      if (notes instanceof Y.Text && s.notes) notes.insert(0, s.notes)
      if (s.section) setSection(doc, id, s.section)
      pasteInto(doc, id, s.elements, 0, 0)
    }
  }, LOCAL)
  return out
}
