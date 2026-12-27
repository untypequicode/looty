/** Structure d'un portail en préparation : rangement pur (liste plate, tirée des éléments du serveur). */
import { computeMove, type DropWhere } from '../composables/treeMove.ts'

export interface PortalPlace { id: string; parent_id: string | null; position: number }
export type Placed<T> = T & { depth: number; first: boolean; last: boolean; children: number }

const siblingsOf = <T extends PortalPlace>(all: readonly T[], parent: string | null) => all.filter((n) => (n.parent_id ?? null) === parent).sort((a, b) => a.position - b.position)

/** Lignes affichées, parents avant enfants. */
export function flattenPortal<T extends PortalPlace>(all: readonly T[]): Placed<T>[] {
  const out: Placed<T>[] = []
  const walk = (parent: string | null, depth: number) => {
    const list = siblingsOf(all, parent)
    list.forEach((n, i) => {
      const row = { ...n, depth, first: i === 0, last: i === list.length - 1, children: 0 }
      out.push(row)
      const before = out.length
      walk(n.id, depth + 1)
      row.children = out.length - before
    })
  }
  walk(null, 0)
  return out
}

export type Step = 'up' | 'down' | 'indent' | 'outdent'

/** Rangement au clavier ou au doigt : la nouvelle place, ou `null` si le geste n'a pas de sens ici. */
export function stepMove(all: readonly PortalPlace[], id: string, step: Step): { parentId: string | null; position: number } | null {
  const n = all.find((x) => x.id === id)
  if (!n) return null
  const list = siblingsOf(all, n.parent_id ?? null)
  const i = list.findIndex((x) => x.id === id)
  const target: [string | undefined, DropWhere] = step === 'up' ? [list[i - 1]?.id, 'before']
    : step === 'down' ? [list[i + 1]?.id, 'after']
      : step === 'indent' ? [list[i - 1]?.id, 'inside']
        : [n.parent_id ?? undefined, 'after']
  return target[0] ? computeMove([...all], id, target[0], target[1]) : null
}
