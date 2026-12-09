import type { Box } from './geometry.ts'
import type { PropValue } from './model.ts'

/**
 * Retouche non destructive d'une image de diapositive (issue #502, ADR 0023). Rien ne touche au
 * fichier : tout vit dans les propriétés de l'élément, que chaque personne relit à l'affichage.
 *
 *   cropT cropR cropB cropL   marges retirées de l'image source, en fraction de sa taille (0 à 0,9)
 *   mask                      'none' | 'circle' | 'rounded' (clip-path)
 *   fGray fSepia              0 à 100 (%), 0 par défaut
 *   fBright fContrast fSat    0 à 200 (%), 100 par défaut
 *   fBlur                     0 à 40 (px de la diapositive), 0 par défaut
 *
 * Une image sans aucune de ces propriétés (toutes celles d'avant) s'affiche exactement comme avant.
 * Les valeurs venues d'ailleurs (autre version, autre client) sont ramenées dans leurs bornes.
 */

export type ImageMask = 'none' | 'circle' | 'rounded'
export const IMAGE_MASKS: readonly ImageMask[] = ['none', 'circle', 'rounded']
export type FilterKey = 'fGray' | 'fSepia' | 'fBright' | 'fContrast' | 'fSat' | 'fBlur'
export type CropSide = 'T' | 'R' | 'B' | 'L'

/** Bornes, valeur neutre et pas de chaque filtre. */
export const FILTERS: Record<FilterKey, { min: number; max: number; neutral: number; step: number }> = {
  fGray: { min: 0, max: 100, neutral: 0, step: 5 },
  fSepia: { min: 0, max: 100, neutral: 0, step: 5 },
  fBright: { min: 0, max: 200, neutral: 100, step: 5 },
  fContrast: { min: 0, max: 200, neutral: 100, step: 5 },
  fSat: { min: 0, max: 200, neutral: 100, step: 5 },
  fBlur: { min: 0, max: 40, neutral: 0, step: 1 },
}
export const FILTER_KEYS = Object.keys(FILTERS) as FilterKey[]
/** Une image garde au moins un dixième de chaque dimension : jamais de recadrage vide. */
export const CROP_MAX = 0.9
export const MIN_VISIBLE = 0.1
/** Rayon du masque « arrondi », en fraction du petit côté. */
export const ROUNDED_RADIUS = 0.12

export interface Insets { T: number; R: number; B: number; L: number }
export interface ImageEdit {
  crop: Insets
  mask: ImageMask
  filters: Record<FilterKey, number>
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v))
const round = (v: number, d = 4) => Math.round(v * 10 ** d) / 10 ** d
const finite = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v)

/** Marges de recadrage lues des propriétés, bornées de façon qu'il reste toujours de quoi voir. */
export function readCrop(p: Record<string, PropValue | undefined>): Insets {
  const c: Insets = { T: 0, R: 0, B: 0, L: 0 }
  for (const s of ['T', 'R', 'B', 'L'] as const) { const v = p[`crop${s}`]; c[s] = finite(v) ? clamp(v, 0, CROP_MAX) : 0 }
  return fitInsets(c)
}

/** Ramène deux marges opposées à un total qui laisse au moins MIN_VISIBLE visible. */
export function fitInsets(c: Insets): Insets {
  const out = { ...c }
  for (const [a, b] of [['L', 'R'], ['T', 'B']] as const) {
    const over = out[a] + out[b] - (1 - MIN_VISIBLE)
    if (over > 0) { const k = (out[a] + out[b] - over) / (out[a] + out[b]); out[a] *= k; out[b] *= k }
  }
  return out
}

export function readImageEdit(p: Record<string, PropValue | undefined>): ImageEdit {
  const filters = {} as Record<FilterKey, number>
  for (const k of FILTER_KEYS) { const v = p[k]; filters[k] = finite(v) ? clamp(v, FILTERS[k].min, FILTERS[k].max) : FILTERS[k].neutral }
  const mask = IMAGE_MASKS.includes(p.mask as ImageMask) ? (p.mask as ImageMask) : 'none'
  return { crop: readCrop(p), mask, filters }
}

export const isCropped = (c: Insets) => c.T > 0 || c.R > 0 || c.B > 0 || c.L > 0
export const hasFilters = (f: Record<FilterKey, number>) => FILTER_KEYS.some((k) => f[k] !== FILTERS[k].neutral)
export const isEdited = (e: ImageEdit) => isCropped(e.crop) || e.mask !== 'none' || hasFilters(e.filters)

/** Valeur CSS `filter` (« none » quand tout est neutre). */
export function filterCss(f: Record<FilterKey, number>): string {
  const parts: string[] = []
  if (f.fGray !== FILTERS.fGray.neutral) parts.push(`grayscale(${f.fGray}%)`)
  if (f.fSepia !== FILTERS.fSepia.neutral) parts.push(`sepia(${f.fSepia}%)`)
  if (f.fBright !== FILTERS.fBright.neutral) parts.push(`brightness(${f.fBright}%)`)
  if (f.fContrast !== FILTERS.fContrast.neutral) parts.push(`contrast(${f.fContrast}%)`)
  if (f.fSat !== FILTERS.fSat.neutral) parts.push(`saturate(${f.fSat}%)`)
  if (f.fBlur !== FILTERS.fBlur.neutral) parts.push(`blur(${f.fBlur}px)`)
  return parts.length ? parts.join(' ') : 'none'
}

/** Valeur CSS `clip-path` du masque, dans la boîte de l'élément (w x h). */
export function maskCss(mask: ImageMask, w: number, h: number): string {
  if (mask === 'circle') return 'ellipse(50% 50% at 50% 50%)'
  if (mask === 'rounded') return `inset(0 round ${Math.round(Math.min(w, h) * ROUNDED_RADIUS)}px)`
  return 'none'
}

/**
 * Styles de l'image. La boîte de l'élément montre la partie conservée ; l'image entière est
 * agrandie et décalée dans cette boîte (pourcentages de la boîte), le reste est coupé par `overflow`.
 * Sans recadrage, l'image reste contenue dans sa boîte comme avant.
 */
export function imageStyles(p: Record<string, PropValue | undefined>, w: number, h: number): { box: Record<string, string>; img: Record<string, string> } {
  const e = readImageEdit(p)
  const c = e.crop
  const clip = maskCss(e.mask, w, h)
  const box: Record<string, string> = { overflow: 'hidden' }
  if (clip !== 'none') box.clipPath = clip
  const img: Record<string, string> = {}
  const f = filterCss(e.filters)
  if (f !== 'none') img.filter = f
  if (isCropped(c)) {
    const vw = 1 - c.L - c.R
    const vh = 1 - c.T - c.B
    Object.assign(img, {
      position: 'absolute', maxWidth: 'none', objectFit: 'fill',
      width: `${round(100 / vw, 3)}%`, height: `${round(100 / vh, 3)}%`,
      left: `${round((-c.L / vw) * 100, 3)}%`, top: `${round((-c.T / vh) * 100, 3)}%`,
    })
  }
  return { box, img }
}

/**
 * Nouvelle boîte et nouvelles marges quand on change le recadrage : l'image ne bouge pas à l'écran,
 * seule la fenêtre se resserre ou s'élargit (rotation comprise : le centre se déplace dans le repère tourné).
 */
export function cropBox(box: Box, from: Insets, to: Insets): Box {
  const rot = box.rotation ?? 0
  const vwFrom = 1 - from.L - from.R
  const vhFrom = 1 - from.T - from.B
  const vwTo = 1 - to.L - to.R
  const vhTo = 1 - to.T - to.B
  const sx = box.w / vwFrom
  const sy = box.h / vhFrom
  const w = sx * vwTo
  const h = sy * vhTo
  // Décalage du centre dans le repère de l'élément, puis dans celui de la diapositive.
  const dx = (to.L - from.L) * sx + w / 2 - box.w / 2
  const dy = (to.T - from.T) * sy + h / 2 - box.h / 2
  const a = (rot * Math.PI) / 180
  const cx = box.x + box.w / 2 + dx * Math.cos(a) - dy * Math.sin(a)
  const cy = box.y + box.h / 2 + dx * Math.sin(a) + dy * Math.cos(a)
  return { x: Math.round(cx - w / 2), y: Math.round(cy - h / 2), w: Math.max(8, Math.round(w)), h: Math.max(8, Math.round(h)), rotation: rot }
}

/** Propriétés à écrire pour des marges données : les marges nulles sont retirées (valeur `undefined`). */
export function cropProps(c: Insets): Record<string, number | undefined> {
  const f = fitInsets(c)
  const v = (n: number) => (n > 0.0005 ? round(n) : undefined)
  return { cropT: v(f.T), cropR: v(f.R), cropB: v(f.B), cropL: v(f.L) }
}

/** Propriétés qui ramènent tout à l'original (le fichier n'a jamais changé). */
export function resetProps(): Record<string, undefined> {
  const o: Record<string, undefined> = { cropT: undefined, cropR: undefined, cropB: undefined, cropL: undefined, mask: undefined }
  for (const k of FILTER_KEYS) o[k] = undefined
  return o
}

/** Valeur d'un filtre à écrire : la valeur neutre est retirée. */
export function filterValue(k: FilterKey, v: number): number | undefined {
  const x = clamp(Math.round(v), FILTERS[k].min, FILTERS[k].max)
  return x === FILTERS[k].neutral ? undefined : x
}

/** Déplace un bord de la fenêtre de recadrage de `d` (fraction de l'image source) sans passer sous MIN_VISIBLE. */
export function moveEdge(c: Insets, side: CropSide, d: number): Insets {
  const opposite = { T: 'B', B: 'T', L: 'R', R: 'L' }[side] as CropSide
  const v = clamp(c[side] + d, 0, Math.min(CROP_MAX, 1 - MIN_VISIBLE - c[opposite]))
  return { ...c, [side]: v }
}

/**
 * Boîte à adopter au début du recadrage : la fenêtre conservée prend le format de l'image d'origine
 * (la boîte peut avoir été étirée à l'inspecteur), le centre reste en place. Sinon `null` (rien à changer).
 */
export function fitBoxToImage(box: Box, crop: Insets, natural: { w: number; h: number }): Box | null {
  const vw = 1 - crop.L - crop.R
  const vh = 1 - crop.T - crop.B
  const target = (natural.w * vw) / (natural.h * vh)
  if (!(target > 0) || !Number.isFinite(target)) return null
  if (Math.abs(box.w / box.h - target) / target < 0.005) return null
  const k = Math.min(box.w / target, box.h)
  const w = Math.max(8, Math.round(k * target))
  const h = Math.max(8, Math.round(k))
  return { x: Math.round(box.x + (box.w - w) / 2), y: Math.round(box.y + (box.h - h) / 2), w, h, rotation: box.rotation }
}
