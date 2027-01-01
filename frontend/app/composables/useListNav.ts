import type { Ref } from 'vue'
import { useShortcuts, type Shortcut } from './useShortcuts'
import { nextRow, type LastRow } from '~/utils/listNav'

/**
 * Parcours d'une liste au clavier : J/K (et ↑/↓ une fois dans la liste) déplacent le focus d'une ligne
 * `[data-nav-id]` à l'autre, Entrée ouvre. C'est le vrai focus de la page : l'anneau de focus des thèmes
 * et les lecteurs d'écran suivent.
 */
export function useListNav(root: Ref<HTMLElement | null>, opts: {
  /** Raccourcis de la ligne atteinte. */
  actions?: Record<string, (id: string, row: HTMLElement) => unknown>
  /** `false` : un panneau ouvert par-dessus a la main. */
  enabled?: () => boolean
} = {}) {
  let last: LastRow | null = null
  const rows = () => [...(root.value?.querySelectorAll<HTMLElement>('[data-nav-id]') ?? [])]
  const focusedRow = () => {
    const row = (document.activeElement as HTMLElement | null)?.closest<HTMLElement>('[data-nav-id]')
    return row && root.value?.contains(row) ? row : null
  }
  /** Ligne atteinte ; après la fermeture d'un panneau, le focus est revenu à la page mais la ligne reste la même. */
  const current = () => {
    const row = focusedRow()
    if (row) return row
    const free = !document.activeElement || document.activeElement === document.body
    return free && last ? rows().find((r) => r.dataset.navId === last!.id) ?? null : null
  }
  function move(dir: 1 | -1) {
    const list = rows()
    const row = focusedRow()
    if (row) last = { id: row.dataset.navId!, index: list.indexOf(row) }
    const index = nextRow(list.map((r) => r.dataset.navId!), last, dir)
    if (index === null) return false
    const target = list[index]!
    last = { id: target.dataset.navId!, index }
    target.focus({ preventScroll: true })
    target.scrollIntoView({ block: 'nearest' })
  }
  const on = (fn: () => unknown) => () => (opts.enabled?.() === false ? false : fn())
  const shortcuts: Shortcut[] = [
    { keys: 'j', handler: on(() => move(1)) },
    { keys: 'k', handler: on(() => move(-1)) },
    // Hors de la liste, les flèches font défiler la page.
    { keys: 'arrowdown', handler: on(() => (current() ? move(1) : false)) },
    { keys: 'arrowup', handler: on(() => (current() ? move(-1) : false)) },
    // Le navigateur ouvre déjà l'élément qui a le focus.
    { keys: 'enter', handler: on(() => { if (focusedRow()) return false; const row = current(); if (!row) return false; row.click() }) },
  ]
  for (const [keys, run] of Object.entries(opts.actions ?? {})) {
    shortcuts.push({ keys, handler: on(() => {
      const row = current()
      if (!row) return false
      last = { id: row.dataset.navId!, index: rows().indexOf(row) }
      run(row.dataset.navId!, row)
    }) })
  }
  useShortcuts(shortcuts)
}
