import { computed, ref, shallowRef, type Ref } from 'vue'
import { setDiagramStyleSettings, type DiagramStyleSettings } from '~/editor/diagramStyles'
import { workspacePreamble } from '~/editor/mathScope'
import { readingOrder, type PortalEntry, type PortalHome } from '~/utils/portalNav'
import { fold } from '~/utils/fold'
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
  /** Contenu des tuiles de l'accueil (absent : `flat`). */
  tiles?: 'flat' | 'tree'
  footer: string
  credit: boolean
  logo: string | null
  latex_preamble: string
  diagram_styles?: DiagramStyleSettings
  path: string
  published_at?: string
  /** Moment où il cessera de répondre. */
  closes_at?: string | null
  /** Le visiteur peut le télécharger et le garder hors ligne. */
  copies?: boolean
  /** Les moteurs de recherche peuvent l'indexer. */
  indexed?: boolean
  /** Domaine du portail indexé : l'adresse de référence, même lu ailleurs. */
  canonical?: string | null
  /** Domaine du portail, où continuer la visite. */
  redirect?: string | null
  /** Les visiteurs peuvent commenter un document, ou envoyer un message ou un fichier. */
  comments?: boolean
  contributions?: boolean
  /** Feuille de style libre. */
  css?: string | null
  /** Change avec le contenu en ligne. */
  stamp?: string
  draft?: boolean
}

export interface PortalItem {
  key: string
  type: 'page' | 'latex' | 'typst' | 'notebook' | 'site' | 'slides' | 'file' | 'study'
  title: string
  icon: string | null
  html?: string
  /** Page ouverte en canevas : son aperçu est un fichier du contenu. */
  canvas?: boolean
  /** Projet LaTeX, Typst ou notebook porté par la page. */
  project?: {
    kind: 'latex' | 'typst' | 'notebook' | 'site'; main: string | null; notebooks: string[]; images?: string[]; has_pdf: boolean; sources: boolean
    /** Notebook que le visiteur peut exécuter : fichiers que son code peut lire. */
    run?: { path: string; name: string; size: number; hash: string }[]
  }
  /** Site : adresse de sa page d'entrée, isolée. */
  site?: string | null
  /** Présentation : état Yjs (base64). */
  state?: string | null
  /** Fichier déposé. */
  name?: string
  mime?: string
  size?: number
  /** Entraînement : réponses attendues absentes, elles viennent avec la correction. */
  kind?: StudyKind
  items?: StudyItem[]
  /** Document d'un autre espace : ses réglages de rendu, s'ils diffèrent de ceux du portail. */
  latex_preamble?: string
  diagram_styles?: DiagramStyleSettings
  /** Début des adresses des fichiers de cet élément. */
  files: string
}

/** Formules et diagrammes rendus avec les réglages du document, ou à défaut ceux du portail. */
export function useRendering(site: PortalSite, item?: PortalItem | null) {
  workspacePreamble.value = item?.latex_preamble ?? site.latex_preamble ?? ''
  setDiagramStyleSettings(item?.diagram_styles ?? site.diagram_styles)
}

export interface PortalHit { key: string; title: string; path: string | null; before?: string; match?: string; after?: string }

/** `password`, `signin`, `noaccess` : le portail existe, mais il faut dire qui l'on est. */
export type PortalRefusal = 'missing' | 'error' | 'password' | 'signin' | 'noaccess'
const CLOSED: Record<string, PortalRefusal> = { portal_password: 'password', portal_sign_in: 'signin', portal_no_access: 'noaccess' }

const plainText = (html?: string) => (html ? new DOMParser().parseFromString(html, 'text/html').body.textContent ?? '' : '').replace(/\s+/g, ' ')

/**
 * Lecture d'un portail : le menu une fois, chaque document à sa première ouverture. `base` : début des routes ;
 * `leave` : le serveur demande de continuer sur le domaine du portail.
 */
export function usePortalSite(base: Ref<string>, leave: (to: string) => void = () => {}) {
  const site = shallowRef<PortalSite | null>(null)
  const refusal = ref<PortalRefusal | null>(null)
  const items = new Map<string, PortalItem>()
  /** Le serveur ne répond pas : c'est la copie gardée sur cet appareil qui est lue (service worker). */
  const offline = ref(false)

  async function get<T>(url: string, seen?: (r: Response) => void): Promise<T> {
    const r = await fetch(url, { credentials: 'same-origin' })
    seen?.(r)
    if (!r.ok) throw Object.assign(new Error(String(r.status)), { status: r.status, body: await r.json().catch(() => null) })
    return r.json() as Promise<T>
  }
  /** Apparence de l'écran d'entrée d'un portail fermé. */
  const gateLook = ref<{ theme: string; accent: string } | null>(null)
  /** Mode « comptes » sur le domaine du portail : l'adresse habituelle, où se trouve la session. */
  const gateAddress = ref<string | null>(null)
  function refused(e: unknown): PortalRefusal {
    const { status, body } = e as { status?: number; body?: { error?: string; look?: { theme: string; accent: string }; address?: string } | null }
    const closed = CLOSED[body?.error ?? '']
    if (closed) { gateLook.value = body?.look ?? null; gateAddress.value = body?.address ?? null; return closed }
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
      const got = await get<PortalSite>(base.value, (res) => { offline.value = res.headers.has('x-looty-copy') })
      if (got.redirect) return leave(got.redirect)
      site.value = got
      refusal.value = null
    } catch (e) {
      const to = (e as { body?: { redirect?: string | null } | null }).body?.redirect
      if (to) return leave(to)
      refusal.value = refused(e)
      site.value = null
    }
  }
  async function item(key: string): Promise<PortalItem> {
    const known = items.get(key)
    if (known) return known
    const it = await get<PortalItem>(`${base.value}/items/${encodeURIComponent(key)}`)
    items.set(key, it)
    return it
  }
  const search = (q: string) => (offline.value ? searchKept(q) : get<PortalHit[]>(`${base.value}/search?q=${encodeURIComponent(q)}`))
  /** Sans serveur : titres et textes des documents gardés, même règle que lui (tous les mots, sans accents). */
  async function searchKept(q: string): Promise<PortalHit[]> {
    const words = fold(q).split(/\s+/).filter(Boolean)
    const hits: PortalHit[] = []
    for (const e of readingOrder(site.value?.nav ?? [])) {
      const text = plainText((await item(e.key).catch(() => null))?.html)
      const all = fold(`${e.title} ${text}`)
      if (!words.every((w) => all.includes(w))) continue
      const at = Math.min(...words.map((w) => fold(text).indexOf(w)).filter((i) => i >= 0))
      const len = words.find((w) => fold(text).startsWith(w, at))?.length ?? 0
      hits.push({ key: e.key, title: e.title, path: e.path, ...(Number.isFinite(at) ? { before: text.slice(Math.max(0, at - 60), at), match: text.slice(at, at + len), after: text.slice(at + len, at + len + 140) } : {}) })
    }
    return hits.slice(0, 30)
  }
  return { search, offline: computed(() => offline.value), site: computed(() => site.value), refusal, gateLook, gateAddress, load, item, unlock, closedNow }
}
