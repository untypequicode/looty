import type { AlignMode } from './geometry.ts'
import type { ZMove } from './model.ts'

/**
 * Raccourcis clavier de l'éditeur de diapositives (issue #495) : les décisions pures (quelle touche fait quoi,
 * quel élément est le suivant), séparées du composant pour être testées sans navigateur.
 */

export type KeyAction =
  | { kind: 'z'; move: ZMove }
  | { kind: 'align'; mode: AlignMode }

interface KeyLike { key: string; code?: string; ctrlKey?: boolean; metaKey?: boolean; altKey?: boolean; shiftKey?: boolean }

/**
 * Ordre d'empilement : Ctrl+] avance d'un cran, Ctrl+[ recule d'un cran, avec Maj au premier plan ou à l'arrière-plan.
 * Alignement : Alt+Maj+flèche gauche, droite, haut, bas ; Alt+Maj+H centre à l'horizontale, Alt+Maj+V au milieu.
 */
export function keyAction(e: KeyLike): KeyAction | null {
  const mod = !!(e.ctrlKey || e.metaKey)
  if (mod && !e.altKey) {
    const right = e.key === ']' || e.key === '}' || e.code === 'BracketRight'
    const left = e.key === '[' || e.key === '{' || e.code === 'BracketLeft'
    if (right) return { kind: 'z', move: e.shiftKey ? 'front' : 'forward' }
    if (left) return { kind: 'z', move: e.shiftKey ? 'back' : 'backward' }
    return null
  }
  if (e.altKey && e.shiftKey && !mod) {
    const arrows: Record<string, AlignMode> = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'top', ArrowDown: 'bottom' }
    const mode = arrows[e.key] ?? (e.code === 'KeyH' ? 'center' : e.code === 'KeyV' ? 'middle' : undefined)
    if (mode) return { kind: 'align', mode }
  }
  return null
}

/** Pas d'une flèche : 1 unité, 10 avec Maj. */
export function nudgeOf(key: string, shift: boolean): { dx: number; dy: number } | null {
  const step = shift ? 10 : 1
  if (key === 'ArrowLeft') return { dx: -step, dy: 0 }
  if (key === 'ArrowRight') return { dx: step, dy: 0 }
  if (key === 'ArrowUp') return { dx: 0, dy: -step }
  if (key === 'ArrowDown') return { dx: 0, dy: step }
  return null
}

/**
 * Élément suivant (`dir` 1) ou précédent (-1) de la diapositive, dans l'ordre d'empilement, pour Tab et Maj+Tab.
 * Les autres membres du groupe de l'élément courant sont sautés (ils sont déjà sélectionnés avec lui). Renvoie
 * null en bout de liste : la touche reprend alors son rôle normal et le focus quitte le canevas.
 */
export function nextElementId(elements: readonly { id: string; groupId: string }[], current: string | null, dir: 1 | -1): string | null {
  if (!elements.length) return null
  const at = current === null ? -1 : elements.findIndex((e) => e.id === current)
  if (at < 0) return dir === 1 ? elements[0]!.id : null
  const group = elements[at]!.groupId
  let i = at + dir
  while (group && elements[i]?.groupId === group) i += dir
  return elements[i]?.id ?? null
}
