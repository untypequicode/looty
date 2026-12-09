import * as Y from 'yjs'
import { chartText } from './chart.ts'
import { embedText } from './embed.ts'
import { bestSides, liveConnectors, moveFreeEnds, resolveConnector, sidePoint, type Side } from './connectors.ts'
import { align as alignBoxes, distribute as distributeBoxes, type AlignMode, type Box } from './geometry.ts'

/**
 * Modèle d'une présentation (ADR 0023) : un document Yjs « slides:<page> ».
 *
 *   meta      Y.Map   schema, width, height
 *   slides    Y.Map   id -> diapositive (Y.Map : id, pos, layout, background, notes, elements)
 *   elements  Y.Map   id -> élément (Y.Map : id, type, x, y, w, h, rotation, z, locked, groupId, alt,
 *                     props (Y.Map de scalaires), et `text` (Y.XmlFragment) pour les zones de texte)
 *
 * Chaque valeur est sa propre clé : deux personnes qui déplacent et recolorent le même élément
 * fusionnent. L'ordre des diapositives est un indice fractionnaire (`pos`), l'empilement un `z`.
 * Tout ce qui écrit passe par `LOCAL` pour que l'annulation ne suive que soi.
 */

/** Version du format : à augmenter avec `SLIDES_SCHEMA` de collaboration/index.js. */
export const SLIDES_SCHEMA = 2
export const SLIDE_W = 1920
export const SLIDE_H = 1080
export const MAX_SLIDES = 300
export const MAX_ELEMENTS = 500
export const MAX_TEXT = 20000
/** Tableau : taille et texte d'une cellule bornés (ADR 0023). */
export const MAX_TABLE_ROWS = 40
export const MAX_TABLE_COLS = 12
export const MAX_CELL_TEXT = 500
export const LOCAL = 'looty-slides-local'
/**
 * Identifiant de la première diapositive d'un document neuf : le même pour tout le monde (et pour le
 * serveur de collaboration, qui initialise les documents vides). Deux personnes qui ouvrent une
 * présentation neuve en même temps écrivent alors la même clé : une seule diapositive subsiste.
 */
export const INITIAL_SLIDE_ID = '00000000-0000-4000-8000-000000000001'

export type ElementType = 'text' | 'rect' | 'ellipse' | 'line' | 'arrow' | 'icon' | 'image' | 'group' | 'table' | 'code' | 'math' | 'embed' | 'shape' | 'connector' | 'chart'
export type PropValue = string | number | boolean
export type Props = Record<string, PropValue>

export interface SlideElement {
  id: string
  type: ElementType
  x: number
  y: number
  w: number
  h: number
  rotation: number
  z: number
  locked: boolean
  groupId: string
  alt: string
  props: Props
}

export interface Slide {
  id: string
  pos: number
  layout: string
  background: string
  notes: string
  /** Titre de la section qui commence à cette diapositive (vide : elle continue la précédente). */
  section: string
  elements: SlideElement[]
}

export interface ElementSpec {
  type: ElementType
  x: number
  y: number
  w: number
  h: number
  rotation?: number
  props?: Props
  alt?: string
  /** Texte initial d'une zone de texte (un paragraphe par ligne) ; source d'un bloc de code ou d'une formule. */
  text?: string
  /** Dimensions initiales d'un tableau (3 x 3 par défaut, bornées). */
  rows?: number
  cols?: number
}

export type ElementPatch = Partial<Pick<SlideElement, 'x' | 'y' | 'w' | 'h' | 'rotation' | 'locked' | 'groupId' | 'alt'>> & { props?: Record<string, PropValue | undefined> }

export function newId(): string {
  const c = globalThis.crypto
  if (c?.randomUUID) return c.randomUUID()
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`
}

export const metaOf = (doc: Y.Doc) => doc.getMap<any>('meta')
export const slidesOf = (doc: Y.Doc) => doc.getMap<Y.Map<any>>('slides')

function slideMap(doc: Y.Doc, id: string): Y.Map<any> | undefined {
  return slidesOf(doc).get(id)
}
function elementsMap(doc: Y.Doc, slideId: string): Y.Map<Y.Map<any>> | undefined {
  return slideMap(doc, slideId)?.get('elements')
}

const num = (v: unknown, d = 0) => (typeof v === 'number' && Number.isFinite(v) ? v : d)
const str = (v: unknown, d = '') => (typeof v === 'string' ? v : d)

function readElement(m: Y.Map<any>): SlideElement {
  const props: Props = {}
  const p = m.get('props')
  if (p instanceof Y.Map) p.forEach((v, k) => { props[k] = v })
  return {
    id: str(m.get('id')),
    type: str(m.get('type'), 'rect') as ElementType,
    x: num(m.get('x')), y: num(m.get('y')), w: num(m.get('w'), 100), h: num(m.get('h'), 100),
    rotation: num(m.get('rotation')), z: num(m.get('z')),
    locked: m.get('locked') === true, groupId: str(m.get('groupId')), alt: str(m.get('alt')),
    props,
  }
}

/** Instantané d'une diapositive (éléments triés du fond vers le dessus). */
export function readSlide(doc: Y.Doc, id: string): Slide | null {
  const s = slideMap(doc, id)
  if (!s) return null
  const els = s.get('elements') as Y.Map<Y.Map<any>> | undefined
  const elements: SlideElement[] = []
  els?.forEach((m) => { if (m instanceof Y.Map) elements.push(readElement(m)) })
  elements.sort((a, b) => a.z - b.z || (a.id < b.id ? -1 : 1))
  const notes = s.get('notes')
  return {
    id, pos: num(s.get('pos')), layout: str(s.get('layout'), 'blank'), background: str(s.get('background'), 'default'),
    notes: notes instanceof Y.Text ? notes.toString() : str(notes), section: str(s.get('section')), elements: liveConnectors(elements),
  }
}

/** Identifiants des diapositives dans l'ordre (indice, puis identifiant pour départager). */
export function slideIds(doc: Y.Doc): string[] {
  const rows: { id: string; pos: number }[] = []
  slidesOf(doc).forEach((s, id) => rows.push({ id, pos: num(s.get('pos')) }))
  rows.sort((a, b) => a.pos - b.pos || (a.id < b.id ? -1 : 1))
  return rows.map((r) => r.id)
}

export function listSlides(doc: Y.Doc): Slide[] {
  return slideIds(doc).map((id) => readSlide(doc, id)!).filter(Boolean)
}

export function slideSize(doc: Y.Doc): { w: number; h: number } {
  const m = metaOf(doc)
  return { w: num(m.get('width'), SLIDE_W), h: num(m.get('height'), SLIDE_H) }
}

export function textOf(doc: Y.Doc, slideId: string, elementId: string): Y.XmlFragment | null {
  const f = elementsMap(doc, slideId)?.get(elementId)?.get('text')
  return f instanceof Y.XmlFragment ? f : null
}

/** Document neuf : méta et une diapositive vide. Sans effet sur un document déjà initialisé. */
export function initDoc(doc: Y.Doc): void {
  doc.transact(() => {
    const meta = metaOf(doc)
    if (!meta.has('schema')) {
      meta.set('schema', SLIDES_SCHEMA)
      meta.set('width', SLIDE_W)
      meta.set('height', SLIDE_H)
      // Seules les présentations neuves reçoivent un thème (même défaut que slides/theme.ts) ; les anciennes suivent l'application.
      meta.set('theme', 'looty')
      meta.set('themeMode', 'light')
    }
    if (slidesOf(doc).size === 0) createSlide(doc, { id: INITIAL_SLIDE_ID })
  }, LOCAL)
}

/** Version du format du document (0 : jamais initialisé). */
export function docSchema(doc: Y.Doc): number {
  return num(metaOf(doc).get('schema'))
}

/** Document écrit par une version plus récente que ce client : à ne pas modifier. */
export function isNewerThanClient(doc: Y.Doc): boolean {
  return docSchema(doc) > SLIDES_SCHEMA
}

/** Point d'entrée des migrations (ADR 0023) : une seule version pour l'instant, rien à convertir. */
export function migrate(_doc: Y.Doc): boolean {
  return false
}

/** Indice entre deux voisins (le premier et le dernier ouvrent la suite). */
export function posBetween(before?: number, after?: number): number {
  if (before === undefined && after === undefined) return 1
  if (before === undefined) return after! - 1
  if (after === undefined) return before + 1
  return (before + after) / 2
}

function renumber(doc: Y.Doc): void {
  slideIds(doc).forEach((id, i) => slideMap(doc, id)!.set('pos', i + 1))
}

/** Les indices se rapprochent après beaucoup d'insertions au même endroit : on renumérote alors. */
function needsRenumber(doc: Y.Doc): boolean {
  const pos = slideIds(doc).map((id) => num(slideMap(doc, id)!.get('pos')))
  return pos.some((p, i) => i > 0 && p - pos[i - 1]! < 1e-6)
}

function insertPos(doc: Y.Doc, afterId?: string | null): number {
  const ids = slideIds(doc)
  // An afterId that is missing (deleted meanwhile) falls back to the end, not to the front.
  const at = afterId && ids.includes(afterId) ? ids.indexOf(afterId) : ids.length - 1
  const before = at >= 0 ? num(slideMap(doc, ids[at]!)!.get('pos')) : undefined
  const next = at >= 0 && at + 1 < ids.length ? num(slideMap(doc, ids[at + 1]!)!.get('pos')) : undefined
  return posBetween(before, next)
}

export interface SlideSpec { background?: string; layout?: string; afterId?: string | null; id?: string }

/** Nouvelle diapositive vide après `afterId` (à la fin par défaut). Renvoie null au-delà de la limite. */
export function createSlide(doc: Y.Doc, spec: SlideSpec = {}): string | null {
  if (slidesOf(doc).size >= MAX_SLIDES) return null
  const id = spec.id ?? newId()
  doc.transact(() => {
    const pos = insertPos(doc, spec.afterId)
    const s = new Y.Map<any>()
    slidesOf(doc).set(id, s)
    s.set('id', id)
    s.set('pos', pos)
    s.set('layout', spec.layout ?? 'blank')
    s.set('background', spec.background ?? 'default')
    s.set('notes', new Y.Text())
    s.set('elements', new Y.Map())
    if (needsRenumber(doc)) renumber(doc)
  }, LOCAL)
  return id
}

function cloneElement(src: Y.Map<any>, id: string, z: number, dx = 0, dy = 0): Y.Map<any> {
  const m = new Y.Map<any>()
  src.forEach((v, k) => m.set(k, cloneDeep(v)))
  m.set('id', id)
  m.set('z', z)
  m.set('x', num(src.get('x')) + dx)
  m.set('y', num(src.get('y')) + dy)
  return m
}

/**
 * Connecteurs copiés (copie de diapositive ou d'éléments) : accrochés aux copies de leurs éléments ; un élément
 * qui n'a pas été copié détache le bout, qui suit le décalage de la copie.
 */
function relinkCopies(els: Y.Map<Y.Map<any>>, copies: ReadonlyMap<string, string>, dx: number, dy: number): void {
  for (const nid of copies.values()) {
    const m = els.get(nid)
    const p = m?.get('props')
    if (!m || !(p instanceof Y.Map) || m.get('type') !== 'connector') continue
    for (const [key, xk, yk] of [['from', 'sx', 'sy'], ['to', 'ex', 'ey']] as const) {
      const old = p.get(key)
      const to = typeof old === 'string' ? copies.get(old) : undefined
      if (to) p.set(key, to)
      else {
        p.delete(key)
        if (dx || dy) { p.set(xk, num(p.get(xk)) + dx); p.set(yk, num(p.get(yk)) + dy) }
      }
    }
  }
}

/** Copie une diapositive juste après elle (nouveaux identifiants, groupes conservés entre eux). */
export function duplicateSlide(doc: Y.Doc, id: string): string | null {
  const src = slideMap(doc, id)
  if (!src || slidesOf(doc).size >= MAX_SLIDES) return null
  const nid = newId()
  doc.transact(() => {
    const pos = insertPos(doc, id)
    const s = new Y.Map<any>()
    slidesOf(doc).set(nid, s)
    s.set('id', nid)
    s.set('pos', pos)
    s.set('layout', str(src.get('layout'), 'blank'))
    s.set('background', str(src.get('background'), 'default'))
    const notes = new Y.Text()
    s.set('notes', notes)
    const sn = src.get('notes')
    const text = sn instanceof Y.Text ? sn.toString() : str(sn)
    if (text) notes.insert(0, text)
    const els = new Y.Map<Y.Map<any>>()
    s.set('elements', els)
    const groupMap = new Map<string, string>()
    const copies = new Map<string, string>()
    ;(src.get('elements') as Y.Map<Y.Map<any>>).forEach((m) => {
      const eid = newId()
      const e = cloneElement(m, eid, num(m.get('z')))
      const g = str(m.get('groupId'))
      if (g) {
        if (!groupMap.has(g)) groupMap.set(g, newId())
        e.set('groupId', groupMap.get(g))
      }
      els.set(eid, e)
      copies.set(str(m.get('id')), eid)
    })
    relinkCopies(els, copies, 0, 0)
    if (needsRenumber(doc)) renumber(doc)
  }, LOCAL)
  return nid
}

/** Supprime une diapositive ; la dernière est remplacée par une diapositive vide. Renvoie celle à afficher ensuite. */
export function deleteSlide(doc: Y.Doc, id: string): string | null {
  const ids = slideIds(doc)
  const at = ids.indexOf(id)
  if (at < 0) return ids[0] ?? null
  let next: string | null = null
  doc.transact(() => {
    // Une section qui commençait ici commence à la diapositive suivante.
    const title = str(slideMap(doc, id)?.get('section'))
    const follower = ids[at + 1] ? slideMap(doc, ids[at + 1]!) : undefined
    if (title && follower && !str(follower.get('section'))) follower.set('section', title)
    slidesOf(doc).delete(id)
    next = ids.length === 1 ? createSlide(doc) : ids[at + 1] ?? ids[at - 1] ?? null
  }, LOCAL)
  return next
}

/** Déplace une diapositive à la position `toIndex` (dans la liste sans elle). */
export function moveSlide(doc: Y.Doc, id: string, toIndex: number): void {
  if (!slideMap(doc, id)) return
  const ids = slideIds(doc).filter((x) => x !== id)
  const at = Math.max(0, Math.min(toIndex, ids.length))
  const before = at > 0 ? num(slideMap(doc, ids[at - 1]!)!.get('pos')) : undefined
  const after = at < ids.length ? num(slideMap(doc, ids[at]!)!.get('pos')) : undefined
  doc.transact(() => {
    slideMap(doc, id)!.set('pos', posBetween(before, after))
    if (needsRenumber(doc)) renumber(doc)
  }, LOCAL)
}

export function setSlideBackground(doc: Y.Doc, id: string, background: string): void {
  doc.transact(() => slideMap(doc, id)?.set('background', background), LOCAL)
}

function topZ(els: Y.Map<Y.Map<any>>): number {
  let z = -1
  els.forEach((m) => { z = Math.max(z, num(m.get('z'))) })
  return z + 1
}

/** Ajoute un élément au-dessus des autres. Renvoie son identifiant, ou null au-delà de la limite. */
export function addElement(doc: Y.Doc, slideId: string, spec: ElementSpec): string | null {
  const els = elementsMap(doc, slideId)
  if (!els || els.size >= MAX_ELEMENTS) return null
  const id = newId()
  doc.transact(() => {
    const m = new Y.Map<any>()
    els.set(id, m)
    m.set('id', id)
    m.set('type', spec.type)
    m.set('x', spec.x); m.set('y', spec.y); m.set('w', spec.w); m.set('h', spec.h)
    m.set('rotation', spec.rotation ?? 0)
    m.set('z', topZ(els))
    m.set('locked', false)
    m.set('groupId', '')
    m.set('alt', spec.alt ?? '')
    const p = new Y.Map<any>()
    m.set('props', p)
    for (const [k, v] of Object.entries(spec.props ?? {})) p.set(k, v)
    if (spec.type === 'text') {
      const f = new Y.XmlFragment()
      m.set('text', f)
      if (spec.text) {
        for (const line of spec.text.slice(0, MAX_TEXT).split('\n')) {
          const para = new Y.XmlElement('paragraph')
          f.push([para])
          if (line) {
            const t = new Y.XmlText()
            para.push([t])
            t.insert(0, line)
          }
        }
      }
    }
    if (spec.type === 'code' || spec.type === 'math') m.set('source', new Y.Text((spec.text ?? '').slice(0, MAX_TEXT)))
    if (spec.type === 'table') m.set('table', newTable(spec.rows ?? 3, spec.cols ?? 3))
  }, LOCAL)
  return id
}

/** Écrit un patch sur un élément (sans recalculer les connecteurs). À appeler dans une transaction. */
function writePatch(m: Y.Map<any>, patch: ElementPatch, raw = false): void {
  if (!raw && str(m.get('type')) === 'connector') {
    // Un connecteur n'a pas de rotation ; déplacé ou redimensionné, seuls ses bouts libres suivent.
    patch = { ...patch }
    delete patch.rotation
    if (patch.x !== undefined || patch.y !== undefined || patch.w !== undefined || patch.h !== undefined) {
      const old = readElement(m)
      const free = moveFreeEnds(old, { x: patch.x ?? old.x, y: patch.y ?? old.y, w: patch.w ?? old.w, h: patch.h ?? old.h })
      patch.props = { ...free, ...patch.props }
    }
  }
  for (const [k, v] of Object.entries(patch)) {
    if (k === 'props' && v) {
      let p = m.get('props')
      if (!(p instanceof Y.Map)) { p = new Y.Map(); m.set('props', p) }
      for (const [pk, pv] of Object.entries(v as Record<string, PropValue | undefined>)) {
        if (pv === undefined || pv === null) p.delete(pk)
        else if (p.get(pk) !== pv) p.set(pk, pv)
      }
    } else if (v !== undefined && m.get(k) !== v) m.set(k, v)
  }
}

/**
 * Remet les connecteurs de la diapositive sur les éléments qu'ils relient (issue #500) : bouts au milieu du côté,
 * boîte ajustée au tracé, bout détaché si l'élément relié a disparu. Dans la transaction de la modification
 * (une seule annulation) ; sans effet s'il n'y a pas de connecteur.
 */
function syncConnectors(doc: Y.Doc, slideId: string): void {
  const els = elementsMap(doc, slideId)
  if (!els) return
  let any = false
  els.forEach((m) => { if (m.get('type') === 'connector') any = true })
  if (!any) return
  const boxes = new Map<string, Box>()
  const conns: { m: Y.Map<any>; e: SlideElement }[] = []
  els.forEach((m) => {
    const e = readElement(m)
    if (e.type === 'connector') conns.push({ m, e })
    else boxes.set(e.id, boxOf(e))
  })
  doc.transact(() => {
    for (const { m, e } of conns) {
      const r = resolveConnector(e, boxes)
      if (r) writePatch(m, { x: r.x, y: r.y, w: r.w, h: r.h, props: r.props }, true)
    }
  }, LOCAL)
}

/** Modifie des champs d'un élément : seules les clés données sont écrites (fusion fine entre personnes). */
export function updateElement(doc: Y.Doc, slideId: string, id: string, patch: ElementPatch): void {
  const m = elementsMap(doc, slideId)?.get(id)
  if (!m) return
  doc.transact(() => { writePatch(m, patch); syncConnectors(doc, slideId) }, LOCAL)
}

/** Applique des modifications à plusieurs éléments en une transaction (une seule annulation). */
export function updateElements(doc: Y.Doc, slideId: string, patches: Map<string, ElementPatch>): void {
  const els = elementsMap(doc, slideId)
  if (!els) return
  doc.transact(() => {
    for (const [id, p] of patches) { const m = els.get(id); if (m) writePatch(m, p) }
    syncConnectors(doc, slideId)
  }, LOCAL)
}

/** Supprime des éléments ; les connecteurs qui leur étaient accrochés restent, détachés, à leur place. */
export function deleteElements(doc: Y.Doc, slideId: string, ids: readonly string[]): void {
  const els = elementsMap(doc, slideId)
  if (!els) return
  doc.transact(() => { for (const id of ids) els.delete(id); syncConnectors(doc, slideId) }, LOCAL)
}

/** Connecteur entre deux éléments (côtés qui se font face, droit par défaut) ; null au-delà de la limite ou si un élément manque. */
export function addConnector(doc: Y.Doc, slideId: string, spec: { from: string; to: string; fromSide?: Side; toSide?: Side; route?: 'straight' | 'elbow' }): string | null {
  const els = elementsMap(doc, slideId)
  const a = els?.get(spec.from)
  const b = els?.get(spec.to)
  if (!els || !a || !b || spec.from === spec.to || a.get('type') === 'connector' || b.get('type') === 'connector') return null
  const best = bestSides(boxOf(readElement(a)), boxOf(readElement(b)))
  let id: string | null = null
  doc.transact(() => {
    id = addElement(doc, slideId, {
      type: 'connector', x: 0, y: 0, w: 8, h: 8, props: {
        from: spec.from, to: spec.to, fromSide: spec.fromSide ?? best.from, toSide: spec.toSide ?? best.to,
        sx: 0, sy: 0, ex: 100, ey: 0, route: spec.route ?? 'straight', head: 'end', stroke: 'default', strokeWidth: 6,
      },
    })
    syncConnectors(doc, slideId)
  }, LOCAL)
  return id
}

/** Connecteur parti d'un côté d'un élément vers un point libre (le bout se pose où l'on a relâché). */
export function addFreeConnector(doc: Y.Doc, slideId: string, spec: { from: string; fromSide: Side; to: { x: number; y: number }; route?: 'straight' | 'elbow' }): string | null {
  const a = elementsMap(doc, slideId)?.get(spec.from)
  if (!a || a.get('type') === 'connector') return null
  const start = sidePoint(boxOf(readElement(a)), spec.fromSide)
  let id: string | null = null
  doc.transact(() => {
    id = addElement(doc, slideId, {
      type: 'connector', x: 0, y: 0, w: 8, h: 8, props: {
        from: spec.from, fromSide: spec.fromSide, sx: start.x, sy: start.y, ex: Math.round(spec.to.x), ey: Math.round(spec.to.y),
        route: spec.route ?? 'straight', head: 'end', stroke: 'default', strokeWidth: 6,
      },
    })
    syncConnectors(doc, slideId)
  }, LOCAL)
  return id
}

/** Réaccroche le bout d'un connecteur au côté d'un élément (le tracé suit aussitôt). */
export function attachConnector(doc: Y.Doc, slideId: string, connectorId: string, end: 'from' | 'to', target: string, side: Side): void {
  const els = elementsMap(doc, slideId)
  const t = els?.get(target)
  if (!t || t.get('type') === 'connector' || els?.get(connectorId)?.get('type') !== 'connector') return
  updateElement(doc, slideId, connectorId, { props: { [end]: target, [`${end}Side`]: side } })
}

/** Copie des éléments (même diapositive ou une autre) décalés ; renvoie les nouveaux identifiants. */
export function duplicateElements(doc: Y.Doc, fromSlide: string, ids: readonly string[], toSlide = fromSlide, dx = 24, dy = 24): string[] {
  const src = elementsMap(doc, fromSlide)
  const dst = elementsMap(doc, toSlide)
  if (!src || !dst) return []
  const out: string[] = []
  doc.transact(() => {
    const groups = new Map<string, string>()
    const copies = new Map<string, string>()
    let z = topZ(dst)
    const ordered = ids.map((i) => src.get(i)).filter((m): m is Y.Map<any> => !!m).sort((a, b) => num(a.get('z')) - num(b.get('z')))
    for (const m of ordered) {
      if (dst.size >= MAX_ELEMENTS) break
      const id = newId()
      const c = cloneElement(m, id, z++, dx, dy)
      const g = str(m.get('groupId'))
      if (g) {
        if (!groups.has(g)) groups.set(g, newId())
        c.set('groupId', groups.get(g))
      }
      dst.set(id, c)
      out.push(id)
      copies.set(str(m.get('id')), id)
    }
    relinkCopies(dst, copies, dx, dy)
    syncConnectors(doc, toSlide)
  }, LOCAL)
  return out
}

export type ZMove = 'front' | 'back' | 'forward' | 'backward'

/** Nouvel ordre des identifiants après un déplacement de la sélection (fonction pure). */
export function reorderIds(order: readonly string[], selected: ReadonlySet<string>, move: ZMove): string[] {
  const rest = order.filter((i) => !selected.has(i))
  const sel = order.filter((i) => selected.has(i))
  if (move === 'front') return [...rest, ...sel]
  if (move === 'back') return [...sel, ...rest]
  const out = [...order]
  if (move === 'forward') {
    for (let i = out.length - 2; i >= 0; i--) if (selected.has(out[i]!) && !selected.has(out[i + 1]!)) [out[i], out[i + 1]] = [out[i + 1]!, out[i]!]
  } else {
    for (let i = 1; i < out.length; i++) if (selected.has(out[i]!) && !selected.has(out[i - 1]!)) [out[i], out[i - 1]] = [out[i - 1]!, out[i]!]
  }
  return out
}

/** Déplace la sélection dans l'empilement et réécrit les rangs en 0..n-1. */
export function moveZ(doc: Y.Doc, slideId: string, ids: readonly string[], move: ZMove): void {
  const s = readSlide(doc, slideId)
  const els = elementsMap(doc, slideId)
  if (!s || !els) return
  const order = reorderIds(s.elements.map((e) => e.id), new Set(ids), move)
  doc.transact(() => order.forEach((id, i) => { const m = els.get(id); if (m && num(m.get('z')) !== i) m.set('z', i) }), LOCAL)
}

/** Ajoute à une sélection tous les éléments des groupes touchés. */
export function expandGroups(elements: readonly SlideElement[], ids: readonly string[]): string[] {
  const groups = new Set(elements.filter((e) => ids.includes(e.id) && e.groupId).map((e) => e.groupId))
  const out = new Set(ids)
  for (const e of elements) if (e.groupId && groups.has(e.groupId)) out.add(e.id)
  return [...out]
}

/** Regroupe deux éléments ou plus ; renvoie l'identifiant du groupe. */
export function groupElements(doc: Y.Doc, slideId: string, ids: readonly string[]): string | null {
  if (ids.length < 2) return null
  const gid = newId()
  updateElements(doc, slideId, new Map(ids.map((i) => [i, { groupId: gid }])))
  return gid
}

export function ungroupElements(doc: Y.Doc, slideId: string, ids: readonly string[]): void {
  const s = readSlide(doc, slideId)
  if (!s) return
  updateElements(doc, slideId, new Map(expandGroups(s.elements, ids).map((i) => [i, { groupId: '' }])))
}

const boxOf = (e: SlideElement): Box => ({ x: e.x, y: e.y, w: e.w, h: e.h, rotation: e.rotation })

export function alignElements(doc: Y.Doc, slideId: string, ids: readonly string[], mode: AlignMode): void {
  const s = readSlide(doc, slideId)
  if (!s) return
  const items = s.elements.filter((e) => ids.includes(e.id) && !e.locked).map((e) => ({ id: e.id, box: boxOf(e) }))
  updateElements(doc, slideId, alignBoxes(items, mode, slideSize(doc)))
}

export function distributeElements(doc: Y.Doc, slideId: string, ids: readonly string[], axis: 'x' | 'y'): void {
  const s = readSlide(doc, slideId)
  if (!s) return
  const items = s.elements.filter((e) => ids.includes(e.id) && !e.locked).map((e) => ({ id: e.id, box: boxOf(e) }))
  updateElements(doc, slideId, distributeBoxes(items, axis))
}

/** Texte brut d'un fragment (paragraphes séparés par des retours à la ligne). */
export function fragmentText(f: Y.XmlFragment): string {
  const out: string[] = []
  const walk = (n: Y.XmlFragment | Y.XmlElement | Y.XmlText | Y.XmlHook) => {
    if (n instanceof Y.XmlText) {
      out.push(n.toDelta().map((d: { insert?: unknown }) => (typeof d.insert === 'string' ? d.insert : '')).join(''))
    } else if (n instanceof Y.XmlElement && (n.nodeName === 'mathInline' || n.nodeName === 'mathBlock')) {
      // Formule : sa source LaTeX, entre $ (en ligne) ou $$ (en bloc), pour la recherche, le plan et la comparaison.
      const src = n.toArray().map((c) => (c instanceof Y.XmlText ? c.toString() : '')).join('')
      if (src) out.push(n.nodeName === 'mathBlock' ? `\n$$${src}$$\n` : `$${src}$`)
    } else if (n instanceof Y.XmlFragment) {
      n.toArray().forEach((c) => walk(c as Y.XmlElement))
      if (n instanceof Y.XmlElement && n.nodeName !== 'text') out.push('\n')
    }
  }
  walk(f)
  return out.join('').replace(/\n{2,}/g, '\n').trim()
}

// --- Tableau, bloc de code et formule (ADR 0023) ---

/**
 * Un tableau est un Y.Map `table` de l'élément : `rows` et `cols` (Y.Array d'identifiants, dans l'ordre) et
 * `cells` (Y.Map `ligne:colonne` -> Y.Text). Chaque cellule est son propre texte : deux personnes qui écrivent
 * dans deux cellules (ou ajoutent une ligne pendant qu'une autre écrit) fusionnent. Supprimer une ligne ou
 * une colonne gagne sur une frappe concurrente dans elle. Un bloc de code et une formule ont leur source
 * dans un Y.Text `source` (langage et taille de police dans `props`).
 */
export interface TableData {
  rowIds: string[]
  colIds: string[]
  /** Texte des cellules, `cells[ligne][colonne]`. */
  cells: string[][]
}

const cellKey = (r: string, c: string) => `${r}:${c}`

function newTable(rows: number, cols: number): Y.Map<any> {
  const nr = Math.max(1, Math.min(MAX_TABLE_ROWS, Math.floor(rows) || 1))
  const nc = Math.max(1, Math.min(MAX_TABLE_COLS, Math.floor(cols) || 1))
  const t = new Y.Map<any>()
  const rowIds = Array.from({ length: nr }, () => newId())
  const colIds = Array.from({ length: nc }, () => newId())
  const r = new Y.Array<string>()
  const c = new Y.Array<string>()
  const cells = new Y.Map<Y.Text>()
  t.set('rows', r)
  t.set('cols', c)
  t.set('cells', cells)
  r.push(rowIds)
  c.push(colIds)
  for (const ri of rowIds) for (const ci of colIds) cells.set(cellKey(ri, ci), new Y.Text())
  return t
}

function tableOf(doc: Y.Doc, slideId: string, elementId: string): { rows: Y.Array<string>; cols: Y.Array<string>; cells: Y.Map<Y.Text> } | null {
  const t = elementsMap(doc, slideId)?.get(elementId)?.get('table')
  if (!(t instanceof Y.Map)) return null
  const rows = t.get('rows')
  const cols = t.get('cols')
  const cells = t.get('cells')
  return rows instanceof Y.Array && cols instanceof Y.Array && cells instanceof Y.Map ? { rows, cols, cells } : null
}

/** Contenu d'un tableau (null si l'élément n'en est pas un). */
export function readTable(doc: Y.Doc, slideId: string, elementId: string): TableData | null {
  const t = tableOf(doc, slideId, elementId)
  if (!t) return null
  const rowIds = t.rows.toArray()
  const colIds = t.cols.toArray()
  return { rowIds, colIds, cells: rowIds.map((r) => colIds.map((c) => t.cells.get(cellKey(r, c))?.toString() ?? '')) }
}

const oneLine = (s: string) => s.replace(/\s*\n\s*/g, ' ')

/** Remplace le contenu d'un Y.Text en n'écrivant que la partie qui change (la frappe concurrente fusionne). */
export function replaceText(t: Y.Text, value: string): void {
  const old = t.toString()
  if (old === value) return
  let a = 0
  while (a < old.length && a < value.length && old[a] === value[a]) a++
  let b = 0
  while (b < old.length - a && b < value.length - a && old[old.length - 1 - b] === value[value.length - 1 - b]) b++
  if (old.length - a - b > 0) t.delete(a, old.length - a - b)
  const ins = value.slice(a, value.length - b)
  if (ins) t.insert(a, ins)
}

/** Source (Y.Text) d'un bloc de code ou d'une formule. */
export function sourceOf(doc: Y.Doc, slideId: string, elementId: string): Y.Text | null {
  const s = elementsMap(doc, slideId)?.get(elementId)?.get('source')
  return s instanceof Y.Text ? s : null
}

export function readSource(doc: Y.Doc, slideId: string, elementId: string): string {
  return sourceOf(doc, slideId, elementId)?.toString() ?? ''
}

/** Écrit la source d'un bloc de code ou d'une formule (bornée à MAX_TEXT, écrite en différence). */
export function setSource(doc: Y.Doc, slideId: string, elementId: string, value: string): void {
  const m = elementsMap(doc, slideId)?.get(elementId)
  if (!m) return
  doc.transact(() => {
    let t = m.get('source')
    if (!(t instanceof Y.Text)) { t = new Y.Text(); m.set('source', t) }
    replaceText(t, value.slice(0, MAX_TEXT))
  }, LOCAL)
}

/** Écrit une cellule (bornée à MAX_CELL_TEXT, sur une ligne). Sans effet si la ligne ou la colonne n'existe plus. */
export function setCell(doc: Y.Doc, slideId: string, elementId: string, rowId: string, colId: string, value: string): void {
  const t = tableOf(doc, slideId, elementId)
  if (!t || !t.rows.toArray().includes(rowId) || !t.cols.toArray().includes(colId)) return
  doc.transact(() => {
    let c = t.cells.get(cellKey(rowId, colId))
    if (!c) { c = new Y.Text(); t.cells.set(cellKey(rowId, colId), c) }
    replaceText(c, oneLine(value).slice(0, MAX_CELL_TEXT))
  }, LOCAL)
}

/** Insère une ligne après `afterId` (à la fin par défaut). Renvoie son identifiant, ou null au-delà de la limite. */
export function addTableRow(doc: Y.Doc, slideId: string, elementId: string, afterId?: string | null): string | null {
  const t = tableOf(doc, slideId, elementId)
  if (!t || t.rows.length >= MAX_TABLE_ROWS) return null
  const id = newId()
  doc.transact(() => {
    const at = afterId ? t.rows.toArray().indexOf(afterId) : -1
    t.rows.insert(at >= 0 ? at + 1 : t.rows.length, [id])
    for (const c of t.cols.toArray()) t.cells.set(cellKey(id, c), new Y.Text())
  }, LOCAL)
  return id
}

/** Insère une colonne après `afterId` (à la fin par défaut). Renvoie son identifiant, ou null au-delà de la limite. */
export function addTableColumn(doc: Y.Doc, slideId: string, elementId: string, afterId?: string | null): string | null {
  const t = tableOf(doc, slideId, elementId)
  if (!t || t.cols.length >= MAX_TABLE_COLS) return null
  const id = newId()
  doc.transact(() => {
    const at = afterId ? t.cols.toArray().indexOf(afterId) : -1
    t.cols.insert(at >= 0 ? at + 1 : t.cols.length, [id])
    for (const r of t.rows.toArray()) t.cells.set(cellKey(r, id), new Y.Text())
  }, LOCAL)
  return id
}

/** Supprime une ligne et ses cellules ; la dernière ligne reste. */
export function removeTableRow(doc: Y.Doc, slideId: string, elementId: string, rowId: string): boolean {
  const t = tableOf(doc, slideId, elementId)
  const at = t ? t.rows.toArray().indexOf(rowId) : -1
  if (!t || at < 0 || t.rows.length <= 1) return false
  doc.transact(() => {
    t.rows.delete(at, 1)
    for (const c of t.cols.toArray()) t.cells.delete(cellKey(rowId, c))
  }, LOCAL)
  return true
}

/** Supprime une colonne et ses cellules ; la dernière colonne reste. */
export function removeTableColumn(doc: Y.Doc, slideId: string, elementId: string, colId: string): boolean {
  const t = tableOf(doc, slideId, elementId)
  const at = t ? t.cols.toArray().indexOf(colId) : -1
  if (!t || at < 0 || t.cols.length <= 1) return false
  doc.transact(() => {
    t.cols.delete(at, 1)
    for (const r of t.rows.toArray()) t.cells.delete(cellKey(r, colId))
  }, LOCAL)
  return true
}

/** Texte d'un élément tableau, code ou formule (comparaison de versions, plan, recherche). */
function elementContent(doc: Y.Doc, slideId: string, e: SlideElement): string {
  if (e.type === 'code' || e.type === 'math') return readSource(doc, slideId, e.id)
  if (e.type === 'embed') return embedText(e)
  if (e.type === 'chart') return chartText(e)
  if (e.type === 'table') {
    const text = readTable(doc, slideId, e.id)?.cells.map((r) => r.join(' | ')).join('\n') ?? ''
    return text.replace(/[\s|]/g, '') ? text.trim() : ''
  }
  return ''
}

/** Plan textuel de la présentation (recherche, graphe, export de compte) : une rubrique par diapositive. */
export function outline(doc: Y.Doc): string {
  return listSlides(doc).map((s, i) => {
    const parts: string[] = []
    for (const e of s.elements) {
      if (e.type === 'text') {
        const f = textOf(doc, s.id, e.id)
        const t = f ? fragmentText(f) : ''
        if (t) parts.push(t)
      } else {
        const t = elementContent(doc, s.id, e)
        if (t) parts.push(t)
      }
      if (e.alt) parts.push(e.alt)
    }
    if (s.notes) parts.push(s.notes)
    return `## ${i + 1}\n${parts.join('\n')}`
  }).join('\n\n')
}

/** Annulation propre à la personne : ne suit que ses transactions (locales et frappe dans les zones de texte). */
export function createUndo(doc: Y.Doc, extraOrigins: unknown[] = []): Y.UndoManager {
  return new Y.UndoManager([slidesOf(doc), metaOf(doc)], { trackedOrigins: new Set<unknown>([LOCAL, ...extraOrigins]), captureTimeout: 400 })
}

// --- Sections du rail : des groupes nommés de diapositives consécutives ---

export interface SlideGroup {
  /** Première diapositive de la section (null : diapositives avant la première section). */
  start: string | null
  title: string
  ids: string[]
}

/** Découpe l'ordre des diapositives en sections : une section commence à une diapositive qui porte un titre. */
export function groupSlides(slides: readonly { id: string; section: string }[]): SlideGroup[] {
  const out: SlideGroup[] = []
  for (const s of slides) {
    if (s.section || !out.length) out.push({ start: s.section ? s.id : null, title: s.section, ids: [] })
    out[out.length - 1]!.ids.push(s.id)
  }
  return out
}

/** Titre de section posé sur une diapositive (vide : la retire, la diapositive rejoint la section précédente). */
export function setSection(doc: Y.Doc, slideId: string, title: string): void {
  const s = slideMap(doc, slideId)
  if (!s) return
  const clean = title.trim().slice(0, 80)
  if (str(s.get('section')) !== clean) doc.transact(() => s.set('section', clean), LOCAL)
}

// --- Versions d'une présentation : comparaison et restauration ---

/** Empreinte du contenu visible d'une diapositive (champs, éléments triés, texte) pour comparer deux versions. */
export function slideSignature(doc: Y.Doc, slideId: string): string {
  const s = readSlide(doc, slideId)
  if (!s) return ''
  return JSON.stringify([
    s.layout, s.background, s.notes, s.section,
    s.elements.map((e) => [
      e.id, e.type, e.x, e.y, e.w, e.h, e.rotation, e.z, e.locked, e.groupId, e.alt,
      Object.entries(e.props).sort(([a], [b]) => (a < b ? -1 : 1)),
      e.type === 'text' ? fragmentText(textOf(doc, slideId, e.id) ?? new Y.XmlFragment()) : elementContent(doc, slideId, e),
    ]),
  ])
}

export type SlideChange = 'added' | 'removed' | 'changed'

/** Ce qui sépare deux états : diapositives présentes seulement dans `after` (added), seulement dans `before` (removed), modifiées. */
export function diffSlides(before: Y.Doc, after: Y.Doc): Map<string, SlideChange> {
  const out = new Map<string, SlideChange>()
  const a = new Set(slideIds(before))
  const b = new Set(slideIds(after))
  for (const id of b) {
    if (!a.has(id)) out.set(id, 'added')
    else if (slideSignature(before, id) !== slideSignature(after, id)) out.set(id, 'changed')
  }
  for (const id of a) if (!b.has(id)) out.set(id, 'removed')
  return out
}

function cloneDeep(v: unknown): unknown {
  if (v instanceof Y.Map) {
    const m = new Y.Map<any>()
    v.forEach((x, k) => m.set(k, cloneDeep(x)))
    return m
  }
  if (v instanceof Y.Array) {
    const a = new Y.Array<any>()
    a.push(v.toArray().map(cloneDeep))
    return a
  }
  if (v instanceof Y.XmlFragment) return v.clone()
  if (v instanceof Y.Text) return new Y.Text(v.toString())
  return v
}

/**
 * Remplace le contenu de `doc` par celui d'une version `snapshot` : une transaction normale (les autres
 * personnes la voient arriver en direct, la personne qui restaure peut l'annuler). Les diapositives
 * identiques restent intactes (aucune modification concurrente écrasée pour rien). Renvoie false pour
 * une version écrite par un format plus récent que ce client.
 */
export function restoreFrom(doc: Y.Doc, snapshot: Y.Doc): boolean {
  if (docSchema(snapshot) > SLIDES_SCHEMA) return false
  doc.transact(() => {
    const live = slidesOf(doc)
    const wanted = slidesOf(snapshot)
    for (const id of [...live.keys()]) if (!wanted.has(id)) live.delete(id)
    wanted.forEach((s, id) => {
      const mine = live.get(id)
      if (mine && slideSignature(doc, id) === slideSignature(snapshot, id) && num(mine.get('pos')) === num(s.get('pos'))) return
      live.set(id, cloneDeep(s) as Y.Map<any>)
    })
    const meta = metaOf(doc)
    const sm = metaOf(snapshot)
    for (const k of ['width', 'height', 'theme', 'themeMode']) if (sm.has(k) && meta.get(k) !== sm.get(k)) meta.set(k, sm.get(k))
    // Une version d'avant les thèmes n'en avait pas : on n'en invente pas, la présentation suit de nouveau l'application.
    if (!sm.has('theme') && meta.has('theme')) meta.delete('theme')
    // Une version sans aucune diapositive : on garde au moins une diapositive vide.
    if (live.size === 0) createSlide(doc, { id: INITIAL_SLIDE_ID })
  }, LOCAL)
  return true
}

/** Document Yjs reconstruit depuis l'état d'une version (base64, tel que renvoyé par l'API). */
export function decodeState(b64: string): Y.Doc {
  const d = new Y.Doc()
  Y.applyUpdate(d, Uint8Array.from(atob(b64), (c) => c.charCodeAt(0)))
  return d
}
