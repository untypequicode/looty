import { centerOf, type Box } from './geometry.ts'

/**
 * Connecteurs des diapositives (ADR 0023, issue #500) : une ligne dont chaque bout est accroché au milieu d'un
 * côté d'un élément et qui le suit. Module pur (ni Vue ni Yjs).
 *
 * Un connecteur est un élément `connector` dont la boîte (x, y, w, h) englobe son tracé. Ses propriétés :
 *   from, to          identifiant de l'élément relié (absent : bout libre, c'est aussi l'état après suppression de l'élément)
 *   fromSide, toSide  côté accroché (top, right, bottom, left)
 *   sx, sy, ex, ey    position des deux bouts sur la diapositive (dernière position connue pour un bout libre)
 *   fromDir, toDir    sens de sortie de chaque bout (côté de l'élément une fois sa rotation appliquée)
 *   route             straight (droit) ou elbow (en équerre)
 *   head              none, end ou both ; stroke et strokeWidth comme une flèche
 */

export type Side = 'top' | 'right' | 'bottom' | 'left'
export const SIDES: readonly Side[] = ['top', 'right', 'bottom', 'left']
export type Route = 'straight' | 'elbow'
export type Head = 'none' | 'end' | 'both'
export interface Pt { x: number; y: number }
export interface Endpoint extends Pt { side: Side }
type PropValue = string | number | boolean

export const isSide = (v: unknown): v is Side => typeof v === 'string' && (SIDES as readonly string[]).includes(v)
/** Longueur du segment qui sort perpendiculairement d'un côté avant le premier virage. */
export const STUB = 28
/** Taille minimale de la boîte d'un connecteur (un tracé droit a une dimension nulle). */
export const MIN_BOX = 8

const VEC: Record<Side, Pt> = { top: { x: 0, y: -1 }, right: { x: 1, y: 0 }, bottom: { x: 0, y: 1 }, left: { x: -1, y: 0 } }
const rad = (deg: number) => (deg * Math.PI) / 180
const r2 = (n: number) => Math.round(n * 100) / 100

/** Milieu d'un côté d'une boîte, rotation comprise. */
export function sidePoint(b: Box, side: Side): Pt {
  const c = centerOf(b)
  const v = VEC[side]
  const lx = (v.x * b.w) / 2
  const ly = (v.y * b.h) / 2
  const a = rad(b.rotation ?? 0)
  return { x: r2(c.x + lx * Math.cos(a) - ly * Math.sin(a)), y: r2(c.y + lx * Math.sin(a) + ly * Math.cos(a)) }
}

/** Sens de sortie d'un côté une fois la boîte tournée, ramené à l'axe le plus proche. */
export function sideDir(side: Side, rotation = 0): Side {
  const v = VEC[side]
  const a = rad(rotation)
  const rx = v.x * Math.cos(a) - v.y * Math.sin(a)
  const ry = v.x * Math.sin(a) + v.y * Math.cos(a)
  if (Math.abs(rx) > Math.abs(ry)) return rx > 0 ? 'right' : 'left'
  return ry > 0 ? 'bottom' : 'top'
}

/** Côté d'une boîte le plus proche d'un point (le point est ramené dans le repère de la boîte). */
export function nearestSide(b: Box, p: Pt): Side {
  const c = centerOf(b)
  const a = rad(-(b.rotation ?? 0))
  const dx = p.x - c.x
  const dy = p.y - c.y
  const lx = (dx * Math.cos(a) - dy * Math.sin(a)) / Math.max(1, b.w / 2)
  const ly = (dx * Math.sin(a) + dy * Math.cos(a)) / Math.max(1, b.h / 2)
  if (Math.abs(lx) > Math.abs(ly)) return lx > 0 ? 'right' : 'left'
  return ly > 0 ? 'bottom' : 'top'
}

/** Côtés qui se font face pour relier deux boîtes (suivant l'axe où elles sont le plus écartées). */
export function bestSides(a: Box, b: Box): { from: Side; to: Side } {
  const ca = centerOf(a)
  const cb = centerOf(b)
  const dx = cb.x - ca.x
  const dy = cb.y - ca.y
  if (Math.abs(dx) >= Math.abs(dy)) return dx >= 0 ? { from: 'right', to: 'left' } : { from: 'left', to: 'right' }
  return dy >= 0 ? { from: 'bottom', to: 'top' } : { from: 'top', to: 'bottom' }
}

/** Sens d'un bout libre : vers l'autre bout, sur l'axe dominant. */
export function freeDir(from: Pt, toward: Pt): Side {
  const dx = toward.x - from.x
  const dy = toward.y - from.y
  if (Math.abs(dx) >= Math.abs(dy)) return dx >= 0 ? 'right' : 'left'
  return dy >= 0 ? 'bottom' : 'top'
}

const horizontal = (s: Side) => s === 'left' || s === 'right'

/** Retire les doublons et les points alignés. */
function simplify(pts: Pt[]): Pt[] {
  const out: Pt[] = []
  for (const p of pts) {
    const last = out[out.length - 1]
    if (last && last.x === p.x && last.y === p.y) continue
    out.push(p)
  }
  for (let i = out.length - 2; i > 0; i--) {
    const a = out[i - 1]!
    const b = out[i]!
    const c = out[i + 1]!
    if ((a.x === b.x && b.x === c.x) || (a.y === b.y && b.y === c.y)) out.splice(i, 1)
  }
  return out
}

/** Sommets du tracé d'un bout à l'autre ; en équerre, uniquement des segments horizontaux et verticaux. */
export function routePoints(a: Endpoint, b: Endpoint, route: Route): Pt[] {
  const p1: Pt = { x: a.x, y: a.y }
  const p2: Pt = { x: b.x, y: b.y }
  if (route === 'straight') return simplify([p1, p2])
  const d1 = VEC[a.side]
  const d2 = VEC[b.side]
  const s: Pt = { x: p1.x + d1.x * STUB, y: p1.y + d1.y * STUB }
  const e: Pt = { x: p2.x + d2.x * STUB, y: p2.y + d2.y * STUB }
  let pts: Pt[]
  if (horizontal(a.side) && horizontal(b.side)) {
    const facing = d1.x !== d2.x && (p2.x - p1.x) * d1.x >= STUB * 2
    if (facing) {
      const mx = (p1.x + p2.x) / 2
      pts = [p1, { x: mx, y: p1.y }, { x: mx, y: p2.y }, p2]
    } else if (d1.x !== d2.x) {
      // Côtés opposés sans place entre eux (cible derrière la source) : sortie par les deux talons, puis
      // un passage horizontal au milieu de l'écart vertical, pour ne jamais entrer par le corps de la cible.
      const my = (p1.y + p2.y) / 2
      pts = [p1, s, { x: s.x, y: my }, { x: e.x, y: my }, e, p2]
    } else {
      const mx = d1.x > 0 ? Math.max(s.x, e.x) : Math.min(s.x, e.x)
      pts = [p1, { x: mx, y: p1.y }, { x: mx, y: p2.y }, p2]
    }
  } else if (!horizontal(a.side) && !horizontal(b.side)) {
    const facing = d1.y !== d2.y && (p2.y - p1.y) * d1.y >= STUB * 2
    if (facing) {
      const my = (p1.y + p2.y) / 2
      pts = [p1, { x: p1.x, y: my }, { x: p2.x, y: my }, p2]
    } else if (d1.y !== d2.y) {
      const mx = (p1.x + p2.x) / 2
      pts = [p1, s, { x: mx, y: s.y }, { x: mx, y: e.y }, e, p2]
    } else {
      const my = d1.y > 0 ? Math.max(s.y, e.y) : Math.min(s.y, e.y)
      pts = [p1, { x: p1.x, y: my }, { x: p2.x, y: my }, p2]
    }
  } else if (horizontal(a.side)) {
    // Départ horizontal, arrivée verticale : un seul virage si les deux bouts regardent l'un vers l'autre.
    const corner: Pt = { x: p2.x, y: p1.y }
    pts = (p2.x - p1.x) * d1.x > 0 && (p1.y - p2.y) * d2.y > 0 ? [p1, corner, p2] : [p1, s, { x: s.x, y: e.y }, e, p2]
  } else {
    const corner: Pt = { x: p1.x, y: p2.y }
    pts = (p2.y - p1.y) * d1.y > 0 && (p1.x - p2.x) * d2.x > 0 ? [p1, corner, p2] : [p1, s, { x: e.x, y: s.y }, e, p2]
  }
  return simplify(pts)
}

const num = (v: unknown, d = 0) => (typeof v === 'number' && Number.isFinite(v) ? v : d)
const id = (v: unknown) => (typeof v === 'string' ? v : '')

export interface ConnectorView { a: Endpoint; b: Endpoint; route: Route; head: Head; attachedA: boolean; attachedB: boolean }

/** Les deux bouts d'un connecteur d'après ses propriétés (un bout libre regarde vers l'autre). */
export function connectorView(props: Readonly<Record<string, PropValue>>): ConnectorView {
  const pa: Pt = { x: num(props.sx), y: num(props.sy) }
  const pb: Pt = { x: num(props.ex, 100), y: num(props.ey) }
  const attachedA = !!id(props.from)
  const attachedB = !!id(props.to)
  const route: Route = props.route === 'elbow' ? 'elbow' : 'straight'
  const head: Head = props.head === 'none' || props.head === 'both' ? props.head : 'end'
  return {
    a: { ...pa, side: attachedA && isSide(props.fromDir) ? props.fromDir : freeDir(pa, pb) },
    b: { ...pb, side: attachedB && isSide(props.toDir) ? props.toDir : freeDir(pb, pa) },
    route, head, attachedA, attachedB,
  }
}

/** Boîte englobant un tracé (au moins MIN_BOX dans chaque sens, centrée sur le tracé). */
export function boundsOfPoints(pts: readonly Pt[]): { x: number; y: number; w: number; h: number } {
  const xs = pts.map((p) => p.x)
  const ys = pts.map((p) => p.y)
  const x0 = Math.min(...xs)
  const y0 = Math.min(...ys)
  const w = Math.max(...xs) - x0
  const h = Math.max(...ys) - y0
  return { x: r2(x0 - Math.max(0, MIN_BOX - w) / 2), y: r2(y0 - Math.max(0, MIN_BOX - h) / 2), w: r2(Math.max(MIN_BOX, w)), h: r2(Math.max(MIN_BOX, h)) }
}

export interface ConnectorShape { d: string; heads: string[] }

/** Longueur de la pointe pour une épaisseur de trait. */
export const headLength = (sw: number) => Math.max(20, Math.max(1, sw) * 3.5)

function headPoly(tip: Pt, from: Pt, hl: number, ox: number, oy: number): { points: string; base: Pt } {
  const dx = tip.x - from.x
  const dy = tip.y - from.y
  const len = Math.hypot(dx, dy) || 1
  const ux = dx / len
  const uy = dy / len
  const base = { x: tip.x - ux * hl, y: tip.y - uy * hl }
  const hw = hl * 0.55
  const pt = (p: Pt) => `${r2(p.x - ox)},${r2(p.y - oy)}`
  return { points: [tip, { x: base.x - uy * hw, y: base.y + ux * hw }, { x: base.x + uy * hw, y: base.y - ux * hw }].map(pt).join(' '), base }
}

/** Tracé SVG et pointes d'un connecteur, dans le repère de sa boîte (origine ox, oy). */
export function connectorShape(props: Readonly<Record<string, PropValue>>, ox: number, oy: number): ConnectorShape {
  const v = connectorView(props)
  const pts = routePoints(v.a, v.b, v.route).map((p) => ({ ...p }))
  const hl = headLength(num(props.strokeWidth, 6))
  const heads: string[] = []
  const n = pts.length
  const room = (i: number, j: number) => Math.hypot(pts[i]!.x - pts[j]!.x, pts[i]!.y - pts[j]!.y)
  if (n >= 2 && v.head !== 'none' && room(n - 1, n - 2) > 1) {
    const h = headPoly(pts[n - 1]!, pts[n - 2]!, Math.min(hl, room(n - 1, n - 2)), ox, oy)
    heads.push(h.points)
    pts[n - 1] = h.base
  }
  if (n >= 2 && v.head === 'both' && room(0, 1) > 1) {
    const h = headPoly(pts[0]!, pts[1]!, Math.min(hl, room(0, 1)), ox, oy)
    heads.push(h.points)
    pts[0] = h.base
  }
  return { d: pts.map((p, i) => `${i ? 'L' : 'M'}${r2(p.x - ox)} ${r2(p.y - oy)}`).join(' '), heads }
}

export interface ConnectorEl { x: number; y: number; w: number; h: number; props: Readonly<Record<string, PropValue>> }
export interface ConnectorPatch { x: number; y: number; w: number; h: number; props: Record<string, PropValue | undefined> }

/**
 * Recalcule un connecteur d'après les boîtes des éléments qu'il relie : bouts accrochés au milieu du côté,
 * boîte ajustée au tracé. Un élément relié qui n'existe plus détache le bout (il reste où il était).
 * Renvoie null quand rien ne change.
 */
export function resolveConnector(c: ConnectorEl, boxes: ReadonlyMap<string, Box>): ConnectorPatch | null {
  const p = c.props
  const props: Record<string, PropValue | undefined> = {}
  const set = (k: string, v: PropValue | undefined) => { if (p[k] !== v) props[k] = v }
  const end = (idKey: 'from' | 'to', sideKey: 'fromSide' | 'toSide', dirKey: 'fromDir' | 'toDir', xKey: string, yKey: string) => {
    const target = id(p[idKey])
    if (!target) return
    const box = boxes.get(target)
    if (!box) { set(idKey, undefined); return }
    const side = isSide(p[sideKey]) ? (p[sideKey] as Side) : 'right'
    const pt = sidePoint(box, side)
    set(xKey, pt.x)
    set(yKey, pt.y)
    set(dirKey, sideDir(side, box.rotation ?? 0))
  }
  end('from', 'fromSide', 'fromDir', 'sx', 'sy')
  end('to', 'toSide', 'toDir', 'ex', 'ey')
  const next: Record<string, PropValue> = { ...p }
  for (const [k, v] of Object.entries(props)) { if (v === undefined) delete next[k]; else next[k] = v }
  const v = connectorView(next)
  const box = boundsOfPoints(routePoints(v.a, v.b, v.route))
  const same = box.x === c.x && box.y === c.y && box.w === c.w && box.h === c.h
  if (same && !Object.keys(props).length) return null
  return { ...box, props }
}

/**
 * Connecteurs tels qu'on les dessine : les bouts accrochés sont recalculés d'après les boîtes ACTUELLES des
 * éléments reliés (les valeurs stockées ne sont qu'un cache, périmé après des modifications concurrentes ou
 * faites par un ancien client) ; un bout libre, ou dont l'élément a disparu, garde ses coordonnées stockées.
 */
export function liveConnectors<T extends ConnectorEl & { id: string; type: string; rotation: number }>(els: readonly T[]): T[] {
  if (!els.some((e) => e.type === 'connector')) return els as T[]
  const boxes = new Map<string, Box>()
  for (const e of els) if (e.type !== 'connector') boxes.set(e.id, { x: e.x, y: e.y, w: e.w, h: e.h, rotation: e.rotation })
  return els.map((e) => {
    if (e.type !== 'connector') return e
    const r = resolveConnector(e, boxes)
    if (!r) return e
    const props: Record<string, PropValue> = { ...e.props }
    for (const [k, v] of Object.entries(r.props)) { if (v === undefined) delete props[k]; else props[k] = v }
    return { ...e, x: r.x, y: r.y, w: r.w, h: r.h, props }
  })
}

/**
 * Déplacement ou redimensionnement direct d'un connecteur : seuls ses bouts libres suivent la nouvelle boîte
 * (les bouts accrochés restent sur leur élément). Renvoie les propriétés à écrire.
 */
export function moveFreeEnds(old: ConnectorEl, next: { x: number; y: number; w: number; h: number }): Record<string, number> {
  const p = old.props
  const kx = next.w / Math.max(1, old.w)
  const ky = next.h / Math.max(1, old.h)
  const map = (x: number, y: number) => ({ x: r2(next.x + (x - old.x) * kx), y: r2(next.y + (y - old.y) * ky) })
  const out: Record<string, number> = {}
  if (!id(p.from)) { const m = map(num(p.sx), num(p.sy)); out.sx = m.x; out.sy = m.y }
  if (!id(p.to)) { const m = map(num(p.ex, 100), num(p.ey)); out.ex = m.x; out.ey = m.y }
  return out
}

/** Propriétés d'un connecteur revalidées (presse-papiers, import). */
export function cleanConnectorProps(props: Readonly<Record<string, PropValue>>): Record<string, PropValue> {
  const out: Record<string, PropValue> = {}
  const coord = (k: string, d: number) => { out[k] = Math.min(100000, Math.max(-100000, num(props[k], d))) }
  coord('sx', 0); coord('sy', 0); coord('ex', 100); coord('ey', 0)
  for (const k of ['from', 'to'] as const) if (typeof props[k] === 'string' && props[k]) out[k] = (props[k] as string).slice(0, 100)
  for (const k of ['fromSide', 'toSide', 'fromDir', 'toDir'] as const) if (isSide(props[k])) out[k] = props[k] as Side
  out.route = props.route === 'elbow' ? 'elbow' : 'straight'
  out.head = props.head === 'none' || props.head === 'both' ? props.head : 'end'
  if (typeof props.stroke === 'string') out.stroke = props.stroke
  out.strokeWidth = Math.min(60, Math.max(1, num(props.strokeWidth, 6)))
  return out
}
