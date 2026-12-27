import { computed, ref, shallowRef, type Ref } from 'vue'
import type { DiagramStyleSettings } from '~/editor/diagramStyles'
import type { PortalEntry, PortalHome } from '~/utils/portalNav'
import type { StudyItem, StudyKind } from './useStudy'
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
  type: 'page' | 'latex' | 'notebook' | 'slides' | 'file' | 'study'
  title: string
  icon: string | null
  html?: string
  /** Page ouverte en canevas : son aperçu est un fichier du contenu. */
  canvas?: boolean
  /** Projet LaTeX ou notebook porté par la page. */
  project?: { kind: 'latex' | 'notebook'; main: string | null; notebooks: string[]; images?: string[]; has_pdf: boolean; sources: boolean }
  /** Présentation : état Yjs (base64). */
  state?: string | null
  /** Fichier déposé. */
  name?: string
  mime?: string
  size?: number
  /** Entraînement : réponses attendues absentes, elles viennent avec la correction. */
  kind?: StudyKind
  items?: StudyItem[]
  /** Début des adresses des fichiers de cet élément. */
  files: string
}

export interface PortalHit { key: string; title: string; path: string | null; before?: string; match?: string; after?: string }

/** `password`, `signin`, `noaccess` : le portail existe, mais il faut dire qui l'on est. */
export type PortalRefusal = 'missing' | 'error' | 'password' | 'signin' | 'noaccess'
const CLOSED: Record<string, PortalRefusal> = { portal_password: 'password', portal_sign_in: 'signin', portal_no_access: 'noaccess' }

/** Lecture d'un portail : le menu une fois, chaque document à sa première ouverture. `base` : début des routes. */
export function usePortalSite(base: Ref<string>) {
  const site = shallowRef<PortalSite | null>(null)
  const refusal = ref<PortalRefusal | null>(null)
  const items = new Map<string, PortalItem>()

  async function get<T>(url: string): Promise<T> {
    const r = await fetch(url, { credentials: 'same-origin' })
    if (!r.ok) throw Object.assign(new Error(String(r.status)), { status: r.status, body: await r.json().catch(() => null) })
    return r.json() as Promise<T>
  }
  /** Apparence de l'écran d'entrée d'un portail fermé. */
  const gateLook = ref<{ theme: string; accent: string } | null>(null)
  function refused(e: unknown): PortalRefusal {
    const { status, body } = e as { status?: number; body?: { error?: string; look?: { theme: string; accent: string } } | null }
    const closed = CLOSED[body?.error ?? '']
    if (closed) { gateLook.value = body?.look ?? null; return closed }
    return [401, 403, 404].includes(status ?? 0) ? 'missing' : 'error'
  }
  /** Un document refusé alors que le menu est affiché : le portail a pu se fermer entre-temps. */
  function closedNow(e: unknown): boolean {
    const r = refused(e)
    if (r === 'missing' || r === 'error') return false
    site.value = null
    refusal.value = r
    return true
  }
  async function unlock(password: string): Promise<'ok' | 'wrong' | 'wait' | 'error'> {
    try {
      const r = await fetch(`${base.value}/unlock`, { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ password }) })
      if (r.ok) { await load(); return 'ok' }
      const code = (await r.json().catch(() => null))?.error
      return code === 'portal_wrong_password' ? 'wrong' : code === 'too_many_attempts' ? 'wait' : 'error'
    } catch { return 'error' }
  }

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
  const search = (q: string) => get<PortalHit[]>(`${base.value}/search?q=${encodeURIComponent(q)}`)
  return { search, site: computed(() => site.value), refusal, gateLook, load, item, unlock, closedNow }
}
