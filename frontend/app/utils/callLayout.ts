/** Disposition des appels : calculs purs (testés dans tests/callLayout.test.ts). */

export interface GridFit { cols: number; width: number; height: number }

/** Grille de `n` tuiles 16:9 : le nombre de colonnes qui donne les plus grandes tuiles dans l'espace disponible. */
export function bestGrid(n: number, w: number, h: number, gap = 12, ratio = 16 / 9): GridFit {
  let best: GridFit = { cols: 1, width: 0, height: 0 }
  for (let cols = 1; cols <= Math.max(1, n); cols++) {
    const rows = Math.ceil(n / cols)
    const width = Math.max(0, Math.min((w - gap * (cols - 1)) / cols, ((h - gap * (rows - 1)) / rows) * ratio))
    if (width > best.width) best = { cols, width: Math.floor(width), height: Math.floor(width / ratio) }
  }
  return best
}

export type Corner = 'tl' | 'tr' | 'bl' | 'br'
export const isCorner = (v: unknown): v is Corner => v === 'tl' || v === 'tr' || v === 'bl' || v === 'br'

/** Coin le plus proche du centre d'une vignette lâchée en (x, y). */
export const nearestCorner = (x: number, y: number, w: number, h: number): Corner => `${y < h / 2 ? 't' : 'b'}${x < w / 2 ? 'l' : 'r'}`

/** Coin atteint avec une flèche du clavier. */
export function moveCorner(c: Corner, key: string): Corner {
  const v = key === 'ArrowUp' ? 't' : key === 'ArrowDown' ? 'b' : c[0]
  const s = key === 'ArrowLeft' ? 'l' : key === 'ArrowRight' ? 'r' : c[1]
  return `${v}${s}` as Corner
}

/** Durée d'appel : 4:07, puis 1:04:07. */
export function callDuration(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000))
  const two = (n: number) => String(n).padStart(2, '0')
  const [h, m] = [Math.floor(s / 3600), Math.floor(s / 60) % 60]
  return h ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`
}

export interface Featured { id: string; speaking: boolean; cam: boolean; share: boolean }
/** Qui montrer dans la vignette : un partage d'écran, sinon la dernière personne qui a parlé, sinon une caméra, sinon la première. */
export function featured(list: Featured[], lastSpeaker: string): string {
  return (list.find((p) => p.share) ?? list.find((p) => p.id === lastSpeaker) ?? list.find((p) => p.cam) ?? list[0])?.id ?? ''
}
