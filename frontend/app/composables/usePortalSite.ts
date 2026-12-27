import { computed, ref, shallowRef, type Ref } from 'vue'
import type { DiagramStyleSettings } from '~/editor/diagramStyles'
import type { PortalEntry, PortalHome } from '~/utils/portalNav'
import type { AccentId, ThemeId } from '~/utils/appearance'

/** Ce que le serveur dit du portail en ligne (ou en préparation, pour qui le compose). */
export interface PortalSite {
  title: string
  icon: string | null
  nav: PortalEntry[]
  theme: ThemeId
  accent: AccentId
  menu: 'left' | 'top'
  home: PortalHome
  footer: string
  credit: boolean
  logo: string | null
  latex_preamble: string
  diagram_styles?: DiagramStyleSettings
  path: string
  published_at?: string
  draft?: boolean
}

export interface PortalItem {
  key: string
  type: 'page'
  title: string
  icon: string | null
  html?: string
  /** Page ouverte en canevas : son aperçu est un fichier du contenu. */
  canvas?: boolean
  /** Début des adresses des fichiers de cet élément. */
  files: string
}

export type PortalRefusal = 'missing' | 'error'

/** Lecture d'un portail : le menu une fois, chaque document à sa première ouverture. `base` : début des routes. */
export function usePortalSite(base: Ref<string>) {
  const site = shallowRef<PortalSite | null>(null)
  const refusal = ref<PortalRefusal | null>(null)
  const items = new Map<string, PortalItem>()

  async function get<T>(url: string): Promise<T> {
    const r = await fetch(url, { credentials: 'same-origin' })
    if (!r.ok) throw Object.assign(new Error(String(r.status)), { status: r.status })
    return r.json() as Promise<T>
  }
  const refused = (e: unknown): PortalRefusal => ([401, 403, 404].includes((e as { status?: number }).status ?? 0) ? 'missing' : 'error')

  async function load() {
    try {
      items.clear()
      site.value = await get<PortalSite>(base.value)
      refusal.value = null
    } catch (e) { refusal.value = refused(e); site.value = null }
  }
  async function item(key: string): Promise<PortalItem> {
    const known = items.get(key)
    if (known) return known
    const it = await get<PortalItem>(`${base.value}/items/${encodeURIComponent(key)}`)
    items.set(key, it)
    return it
  }
  return { site: computed(() => site.value), refusal, load, item }
}
