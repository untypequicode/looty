/** Dernière ligne atteinte au clavier : son rang sert encore quand elle a quitté la liste (tâche terminée…). */
export interface LastRow { id: string; index: number }

/**
 * Rang de la ligne à atteindre avec J/K, ou `null` si la liste est vide.
 * La ligne partie est remplacée par celle qui a pris sa place.
 */
export function nextRow(ids: string[], last: LastRow | null, dir: 1 | -1): number | null {
  if (!ids.length) return null
  if (!last) return 0
  const at = ids.indexOf(last.id)
  const target = at !== -1 ? at + dir : dir === 1 ? last.index : last.index - 1
  return Math.max(0, Math.min(ids.length - 1, target))
}
