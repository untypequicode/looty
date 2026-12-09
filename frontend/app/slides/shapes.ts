/**
 * Bibliothèque de formes des diapositives (ADR 0023, issue #500) : chaque forme est un polygone calculé dans
 * sa boîte (w x h), sans dépendance à Vue ni à Yjs. Le type d'élément est `shape`, la forme est `props.kind`.
 */

export const SHAPE_KINDS = [
  'triangle', 'rtriangle', 'diamond', 'pentagon', 'hexagon', 'star5', 'callout', 'calloutRound',
  'arrowRight', 'arrowLeft', 'arrowUp', 'arrowDown', 'arrowDouble', 'chevron',
] as const
export type ShapeKind = typeof SHAPE_KINDS[number]
export type Pt = [number, number]

export const isShapeKind = (v: unknown): v is ShapeKind => typeof v === 'string' && (SHAPE_KINDS as readonly string[]).includes(v)

/** Taille proposée à l'insertion. */
export const SHAPE_SIZE: Record<ShapeKind, { w: number; h: number }> = {
  triangle: { w: 400, h: 360 }, rtriangle: { w: 400, h: 360 }, diamond: { w: 400, h: 400 }, pentagon: { w: 400, h: 380 },
  hexagon: { w: 440, h: 380 }, star5: { w: 400, h: 380 }, callout: { w: 480, h: 300 }, calloutRound: { w: 480, h: 320 },
  arrowRight: { w: 480, h: 240 }, arrowLeft: { w: 480, h: 240 }, arrowUp: { w: 240, h: 480 }, arrowDown: { w: 240, h: 480 },
  arrowDouble: { w: 520, h: 240 }, chevron: { w: 400, h: 280 },
}

const round = (n: number) => Math.round(n * 100) / 100

/** Polygone de rayon 1, mis à l'échelle pour remplir exactement la boîte. */
function fit(raw: Pt[], w: number, h: number): Pt[] {
  const xs = raw.map((p) => p[0])
  const ys = raw.map((p) => p[1])
  const x0 = Math.min(...xs)
  const y0 = Math.min(...ys)
  const sx = w / (Math.max(...xs) - x0 || 1)
  const sy = h / (Math.max(...ys) - y0 || 1)
  return raw.map(([x, y]) => [round((x - x0) * sx), round((y - y0) * sy)])
}

/** Polygone régulier à n sommets, ou étoile (rayon intérieur `inner`). */
function ring(n: number, inner?: number): Pt[] {
  const out: Pt[] = []
  const count = inner ? n * 2 : n
  for (let i = 0; i < count; i++) {
    const a = -Math.PI / 2 + (i * 2 * Math.PI) / count
    const r = inner && i % 2 ? inner : 1
    out.push([Math.cos(a) * r, Math.sin(a) * r])
  }
  return out
}

/** Flèche pleine vers la droite ; les autres sens en sont déduits. */
function blockRight(w: number, h: number): Pt[] {
  const hl = Math.min(w * 0.45, h * 0.6)
  return [[0, h * 0.25], [w - hl, h * 0.25], [w - hl, 0], [w, h / 2], [w - hl, h], [w - hl, h * 0.75], [0, h * 0.75]]
}

/** Bulle rectangulaire : le rectangle occupe 80 % de la hauteur, le bec le reste. */
function rectCallout(w: number, h: number): Pt[] {
  const bh = h * 0.8
  return [[0, 0], [w, 0], [w, bh], [w * 0.4, bh], [w * 0.2, h], [w * 0.25, bh], [0, bh]]
}

function roundCallout(w: number, h: number): Pt[] {
  const cx = w / 2
  const cy = h * 0.4
  const rx = w / 2
  const ry = h * 0.4
  const out: Pt[] = []
  let tail = false
  for (let deg = 0; deg < 360; deg += 10) {
    // Le bec remplace l'arc entre 100 et 140 degrés (en bas à gauche, y vers le bas).
    if (deg >= 100 && deg <= 140) {
      if (!tail) { out.push([w * 0.2, h]); tail = true }
      continue
    }
    const a = (deg * Math.PI) / 180
    out.push([cx + Math.cos(a) * rx, cy + Math.sin(a) * ry])
  }
  return out
}

/** Sommets d'une forme dans sa boîte (w x h). */
export function shapePoints(kind: ShapeKind, w: number, h: number): Pt[] {
  w = Math.max(1, w)
  h = Math.max(1, h)
  switch (kind) {
    case 'triangle': return [[w / 2, 0], [w, h], [0, h]]
    case 'rtriangle': return [[0, 0], [w, h], [0, h]]
    case 'diamond': return [[w / 2, 0], [w, h / 2], [w / 2, h], [0, h / 2]]
    case 'pentagon': return fit(ring(5), w, h)
    case 'hexagon': return [[w * 0.25, 0], [w * 0.75, 0], [w, h / 2], [w * 0.75, h], [w * 0.25, h], [0, h / 2]]
    case 'star5': return fit(ring(5, 0.382), w, h)
    case 'callout': return rectCallout(w, h)
    case 'calloutRound': return roundCallout(w, h)
    case 'arrowRight': return blockRight(w, h)
    case 'arrowLeft': return blockRight(w, h).map(([x, y]) => [w - x, y])
    case 'arrowDown': return blockRight(h, w).map(([x, y]) => [y, x])
    case 'arrowUp': return blockRight(h, w).map(([x, y]) => [y, h - x])
    case 'arrowDouble': {
      const hl = Math.min(w * 0.3, h * 0.6)
      return [[0, h / 2], [hl, 0], [hl, h * 0.25], [w - hl, h * 0.25], [w - hl, 0], [w, h / 2], [w - hl, h], [w - hl, h * 0.75], [hl, h * 0.75], [hl, h]]
    }
    case 'chevron': {
      const t = Math.min(w * 0.35, h * 0.5)
      return [[0, 0], [w - t, 0], [w, h / 2], [w - t, h], [0, h], [t, h / 2]]
    }
  }
}

/** Tracé SVG d'une forme (polygone fermé). */
export function shapePath(kind: ShapeKind, w: number, h: number): string {
  return `${shapePoints(kind, w, h).map(([x, y], i) => `${i ? 'L' : 'M'}${round(x)} ${round(y)}`).join(' ')} Z`
}

/** Propriétés d'une forme revalidées (presse-papiers, import) ; null si la forme est inconnue. */
export function cleanShapeProps(props: Record<string, string | number | boolean>): Record<string, string | number | boolean> | null {
  if (!isShapeKind(props.kind)) return null
  const out: Record<string, string | number | boolean> = { kind: props.kind }
  for (const k of ['fill', 'stroke'] as const) if (typeof props[k] === 'string') out[k] = props[k]
  if (typeof props.strokeWidth === 'number' && Number.isFinite(props.strokeWidth)) out.strokeWidth = Math.min(60, Math.max(0, props.strokeWidth))
  return out
}
