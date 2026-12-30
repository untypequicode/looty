import { computed, type Ref } from 'vue'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { api } from './api'
import type { PortalType } from '~/utils/portalNav'

/** Portails (GLOSSARY, ADR 0028), côté composition : structure, apparence, publication, retrait. */
export interface PortalNode {
  id: string
  parent_id: string | null
  position: number
  kind: 'section' | 'page' | 'study' | 'file'
  type: PortalType
  /** Titre dans le portail, à la place de celui du document. */
  title: string | null
  icon: string | null
  hidden: boolean
  with_subpages: boolean
  offer_sources: boolean
  /** Notebook que les visiteurs peuvent exécuter. */
  runnable: boolean
  /** Montré sur l'accueil en tuiles. */
  on_home: boolean
  /** Page écrite pour ce portail, rangée sous lui. */
  own: boolean
  /** Espace d'où vient le document, si ce n'est pas celui du portail. */
  workspace?: { id: string; name: string }
  /** Faux : la personne ne peut pas lire ce document ; rien d'autre n'en est dit. */
  readable: boolean
  target_id?: string
  source_title?: string
  can_edit?: boolean
  subpages?: number
  /** Fichier du portail : sa taille. */
  size?: number
}
export interface PortalLook { theme: string; accent: string; menu: 'left' | 'top'; home: 'first' | 'page' | 'tiles'; home_page: string | null; tiles: 'flat' | 'tree'; footer: string; credit: boolean; logo: string | null; css: string }
/** Domaine attribué au portail par un administrateur de l'instance. */
export interface PortalDomain { name: string; url: string; /** Une visite est déjà arrivée par lui. */ live?: boolean; /** L'adresse habituelle y mène les visiteurs. */ redirect?: boolean }
export interface Portal {
  id: string
  title: string
  personal: boolean
  can_edit: boolean
  can_publish: boolean
  can_cut: boolean
  online: boolean
  /** Hors ligne parce que sa date de fin est passée. */
  ended: boolean
  closes_at: string | null
  /** Les visiteurs peuvent en garder une copie. */
  copies: boolean
  /** Les moteurs de recherche peuvent l'indexer. */
  indexed: boolean
  /** Messages des visiteurs : commentaires validés, contributions ; combien attendent. */
  comments: boolean
  contributions: boolean
  messages_pending: number
  /** L'instance admet une feuille de style libre. */
  css_allowed: boolean
  must_publish: boolean
  version: number | null
  published_at: string | null
  published_by: string | null
  cut_at: string | null
  url: string | null
  domain: PortalDomain | null
  /** La personne administre l'instance. */
  can_set_domain: boolean
  /** Détail (`scope`…) : pour qui compose. */
  access: {
    mode: 'link' | 'password' | 'accounts'
    scope?: 'instance' | 'chosen'
    has_password?: boolean
    /** Faux : l'instance n'admet que le mode « comptes ». */
    without_account?: boolean
    people?: { id: string; name: string; email: string; avatar_url: string | null }[]
    groups?: { id: string; name: string; member_count: number }[]
  }
  appearance: PortalLook
  nodes: PortalNode[]
  quota: { used: number; limit: number; can_change: boolean }
}

export interface PortalVisits { days: { day: string; visits: number; reads: number }[]; visits: number; reads: number; top: { key: string; count: number; title: string | null; unreadable?: boolean }[] }
export interface PortalMessage { id: string; kind: 'comment' | 'contribution'; author: string; body: string; at: string; approved: boolean; file: { name: string; size: number } | null; document: string | null }
export interface PortalVersion { id: string; number: number; published_at: string; published_by: string | null; items: number; current: boolean }
export interface AccessChange { mode: 'link' | 'password' | 'accounts'; password?: string; scope?: 'instance' | 'chosen'; users?: string[]; groups?: string[] }

export type EntryStatus = 'new' | 'changed' | 'unchanged' | 'kept' | 'left_out' | 'section'
export interface PreviewNotes { boards: number; agendas: number; mentions: number; links: number; external: number; missing: number; embeds: number; site_files: number; run_files: number; no_pdf?: boolean }
export interface PreviewEntry { key: string; kind: string; type: PortalType; node_id: string | null; title: string; icon: string | null; status: EntryStatus; reason: string | null; notes: PreviewNotes; workspace?: { id: string; name: string }; children: PreviewEntry[] }
export interface PortalPreview {
  entries: PreviewEntry[]
  removed: { key: string; title: string }[]
  counts: Partial<Record<EntryStatus, number>>
  site_changed: boolean
  changes: boolean
  blockers: string[]
  added_bytes: number
  digest: string
}
export interface PortalShowing { id: string; title: string | null; online: boolean; readable: boolean; workspace: { id: string; name: string } | null; url: string | null }

/** Sous `['ws', ws]` : les invalidations d'espace (personnel, corbeille, déplacement…) les rechargent. */
export const portalKeys = {
  one: (ws: string, id: string) => ['ws', ws, 'portal', id] as const,
  preview: (ws: string, id: string) => ['ws', ws, 'portal', id, 'preview'] as const,
  showing: (ws: string, kind: string, id: string) => ['ws', ws, 'portal-showing', kind, id] as const,
}

export function usePortal(ws: Ref<string>, id: Ref<string>) {
  const qc = useQueryClient()
  const base = computed(() => `/api/workspaces/${ws.value}/portals/${id.value}`)
  const query = useQuery({ queryKey: computed(() => portalKeys.one(ws.value, id.value)), queryFn: () => api<Portal>(base.value, { silent: true }) })
  const portal = computed(() => query.data.value ?? null)
  // Ce qui changerait à la prochaine publication : recalculé par le serveur, après chaque modification.
  const pending = useQuery({
    queryKey: computed(() => portalKeys.preview(ws.value, id.value)),
    queryFn: () => preview([]),
    enabled: computed(() => !!portal.value?.can_edit),
    staleTime: 0,
  })
  const refresh = () => qc.invalidateQueries({ queryKey: portalKeys.one(ws.value, id.value) })
  /** Applique, puis recharge ; en cas d'échec aussi (l'affichage revient à l'état du serveur). */
  async function call<T = void>(path: string, method: 'POST' | 'PATCH' | 'DELETE' | 'PUT', body?: unknown): Promise<T> {
    try { return await api<T>(`${base.value}${path}`, { method, body: body as Record<string, unknown> | undefined }) } finally { await refresh() }
  }
  function preview(exclude: string[]) { return api<PortalPreview>(`${base.value}/preview`, { method: 'POST', body: { exclude }, silent: true }) }

  return {
    query, portal, pending, refresh, preview, base,
    /** Autres espaces dont on peut relier des documents. */
    sources: () => api<{ id: string; name: string }[]>(`${base.value}/sources`, { silent: true }),
    addNode: (body: { kind: PortalNode['kind']; target_id?: string; title?: string; parent_id?: string | null; with_subpages?: boolean }) => call<{ id: string }>('/nodes', 'POST', body),
    updateNode: (node: string, body: Partial<Pick<PortalNode, 'parent_id' | 'position' | 'with_subpages' | 'offer_sources' | 'runnable' | 'hidden' | 'on_home'>> & { title?: string }) => {
      // Tout de suite à l'écran : un rangement ne doit pas revenir en arrière le temps d'une requête.
      qc.setQueryData<Portal>(portalKeys.one(ws.value, id.value), (p) => p && { ...p, nodes: p.nodes.map((n) => (n.id === node ? { ...n, ...body, title: body.title !== undefined ? body.title || null : n.title } : n)) })
      return call(`/nodes/${node}`, 'PATCH', body)
    },
    removeNode: (node: string) => call(`/nodes/${node}`, 'DELETE'),
    setLook: (look: PortalLook) => {
      qc.setQueryData<Portal>(portalKeys.one(ws.value, id.value), (p) => p && { ...p, appearance: look })
      return call('', 'PATCH', { appearance: look })
    },
    /** Sans l'afficher d'avance : le serveur peut refuser la feuille, et le champ garde ce qui y est écrit. */
    saveCss: (css: string) => call('', 'PATCH', { appearance: { ...portal.value!.appearance, css } }),
    putLogo: (file: File) => {
      const form = new FormData()
      form.append('file', file)
      return call('/logo', 'PUT', form)
    },
    removeLogo: () => call('/logo', 'DELETE'),
    publish: (exclude: string[], digest: string) => call<{ version: number; url: string }>('/publish', 'POST', { exclude, digest }),
    addFiles: (files: File[], parent: string | null) => {
      const form = new FormData()
      if (parent) form.append('parent_id', parent)
      for (const x of files) form.append('file', x)
      return call('/files', 'POST', form)
    },
    copyFromDrive: (file: string, parent: string | null) => call('/files/drive', 'POST', { file_id: file, parent_id: parent }),
    setAccess: (a: AccessChange) => call('/access', 'PUT', a),
    setOptions: (o: { closes_at?: string | null; copies?: boolean; indexed?: boolean; comments?: boolean; contributions?: boolean; domain_redirect?: boolean }) => call('/options', 'PUT', o),
    setQuota: async (mb: number) => { await api(`/api/workspaces/${ws.value}/portals/settings`, { method: 'PUT', body: { quota_mb: mb } }); await refresh() },
    restore: (version: string) => call(`/versions/${version}/restore`, 'POST'),
    duplicate: (title: string) => api<{ id: string }>(`${base.value}/duplicate`, { method: 'POST', body: { title } }),
    approveMessage: (m: string) => call(`/messages/${m}/approve`, 'POST'),
    removeMessage: (m: string) => call(`/messages/${m}`, 'DELETE'),
    cut: () => call('/cut', 'POST'),
    resume: () => call('/resume', 'POST'),
    renewAddress: () => call<{ url: string }>('/address', 'POST'),
    withdraw: (body: { kind: string; source_id?: string; key?: string }) => call('/withdraw', 'POST', body),
  }
}
