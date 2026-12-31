/**
 * Barre latérale : place de chaque lien, dans la barre ou dans « Outils » (« Masqués » dans l'ancienne barre).
 * Seuls les écarts avec la place par défaut sont enregistrés : un lien dont le défaut change
 * (Mail une fois un compte connecté) rejoint la barre, sauf si la personne l'en a retiré.
 */
export interface SidebarPrefs { order?: string[]; hidden?: string[]; shown?: string[]; sectionOrder?: string[]; sectionHidden?: string[] }

export const SECTION_KEYS = ['personal', 'favorites', 'boards', 'docs'] as const

export function ordered(keys: string[], order: string[] | undefined) {
  const pos = new Map((order ?? []).map((k, i) => [k, i]))
  return [...keys].sort((a, b) => (pos.get(a) ?? 1000 + keys.indexOf(a)) - (pos.get(b) ?? 1000 + keys.indexOf(b)))
}

export const inBar = (key: string, byDefault: boolean, prefs: SidebarPrefs) =>
  !prefs.hidden?.includes(key) && (byDefault || !!prefs.shown?.includes(key))

/** Déplace un lien dans la barre ou l'en retire, sans toucher au reste. */
export function place(prefs: SidebarPrefs, key: string, bar: boolean, byDefault: boolean): SidebarPrefs {
  const without = (l?: string[]) => (l ?? []).filter((k) => k !== key)
  return {
    ...prefs,
    hidden: bar ? without(prefs.hidden) : [...without(prefs.hidden), key],
    shown: bar && !byDefault ? [...without(prefs.shown), key] : without(prefs.shown),
  }
}

/** Préférences à enregistrer pour ces deux listes. `prev` : un lien déjà retiré le reste. */
export function fromLists(bar: string[], rest: string[], byDefault: (k: string) => boolean, prev: SidebarPrefs): SidebarPrefs {
  return {
    order: [...bar, ...rest],
    hidden: rest.filter((k) => byDefault(k) || prev.hidden?.includes(k)),
    shown: bar.filter((k) => !byDefault(k)),
  }
}

export const USAGES = ['notes', 'projects', 'personal', 'study', 'all'] as const
export type Usage = (typeof USAGES)[number]
const BASE = ['myTasks', 'calendar']
const PRESETS: Record<Exclude<Usage, 'all'>, { bar: string[]; sections: string[] }> = {
  notes: { bar: ['docs', 'canvas', 'graph'], sections: ['favorites', 'docs', 'boards', 'personal'] },
  projects: { bar: ['announcements', ...BASE], sections: ['favorites', 'boards', 'docs', 'personal'] },
  personal: { bar: BASE, sections: ['personal', 'favorites', 'docs', 'boards'] },
  study: { bar: [...BASE, 'study', 'docs'], sections: ['favorites', 'docs', 'boards', 'personal'] },
}

/** Barre adaptée à un ou plusieurs usages : leurs liens s'ajoutent, l'ordre des sections suit le premier. */
export function presetPrefs(usages: Usage[], all: string[]): SidebarPrefs {
  if (usages.includes('all')) return { shown: all }
  const chosen = USAGES.filter((u): u is Exclude<Usage, 'all'> => u !== 'all' && usages.includes(u)).map((u) => PRESETS[u])
  if (!chosen.length) return {}
  const bar = new Set(chosen.flatMap((p) => p.bar))
  return { shown: [...bar].filter((k) => !BASE.includes(k)), hidden: BASE.filter((k) => !bar.has(k)), sectionOrder: chosen[0]!.sections }
}
