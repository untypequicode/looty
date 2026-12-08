/**
 * Éléments « intégration » des diapositives (ADR 0023, issue #496) : une vidéo (fichier envoyé à Looty,
 * lien direct .mp4/.webm, ou une des deux plateformes autorisées) ou une page / un projet de l'espace.
 * Module pur (testé sous Node) : il valide ce qui est écrit dans le document et ce qui en est lu, sans réseau.
 *
 * Vie privée (PRODUCT.md : pas de tiers au runtime) : rien n'est chargé chez un tiers tant que la personne
 * qui présente n'a pas cliqué ; ni les miniatures, ni le rail, ni les exports ne chargent quoi que ce soit.
 */

export type EmbedKind = 'video' | 'page'

/** Longueur maximale du titre mémorisé et de l'adresse. */
export const EMBED_TITLE_MAX = 200
export const EMBED_URL_MAX = 500

const UPLOAD_VIDEO = /^\/uploads\/[A-Za-z0-9._-]+\.(?:mp4|webm|ogv|m4v)$/i
const DIRECT_VIDEO = /^https?:\/\/[^\s/?#]+\/[^\s?#]*\.(?:mp4|webm|ogv|m4v)(?:\?[^\s#]*)?$/i
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i

export const isUuid = (v: unknown): v is string => typeof v === 'string' && UUID.test(v)

export type VideoSource =
  /** Fichier envoyé à Looty (`/uploads/...`), lu avec les droits de la page. */
  | { type: 'file'; src: string; host: ''; name: string }
  /** Lien direct vers un fichier vidéo hébergé ailleurs : chargé seulement après un clic. */
  | { type: 'url'; src: string; host: string; name: string }
  /** Plateforme autorisée (domaine « sans cookies » quand il existe) : chargée seulement après un clic. */
  | { type: 'platform'; src: string; host: string; name: string; provider: 'YouTube' | 'Vimeo'; embedUrl: string }

export type VideoCheck = { ok: true; source: VideoSource } | { ok: false; reason: 'empty' | 'invalid' }

function lastSegment(path: string): string {
  const seg = path.split('/').filter(Boolean).pop() ?? ''
  try { return decodeURIComponent(seg) } catch { return seg }
}

/** Analyse l'adresse d'une vidéo saisie ou lue dans le document. */
export function parseVideo(input: unknown): VideoCheck {
  const raw = typeof input === 'string' ? input.trim() : ''
  if (!raw) return { ok: false, reason: 'empty' }
  if (raw.length > EMBED_URL_MAX) return { ok: false, reason: 'invalid' }
  if (UPLOAD_VIDEO.test(raw) && !raw.includes('..')) return { ok: true, source: { type: 'file', src: raw, host: '', name: lastSegment(raw) } }
  let url: URL
  try { url = new URL(raw) } catch { return { ok: false, reason: 'invalid' } }
  if (url.protocol !== 'https:' && url.protocol !== 'http:') return { ok: false, reason: 'invalid' }
  const yt = raw.match(/^https:\/\/(?:www\.)?(?:youtube\.com\/watch\?(?:[^#]*&)?v=|youtu\.be\/|youtube\.com\/shorts\/)([\w-]{11})/)
  if (yt) return { ok: true, source: { type: 'platform', provider: 'YouTube', src: raw, host: 'youtube.com', name: 'YouTube', embedUrl: `https://www.youtube-nocookie.com/embed/${yt[1]}` } }
  const vi = raw.match(/^https:\/\/(?:www\.)?vimeo\.com\/(\d+)/)
  if (vi) return { ok: true, source: { type: 'platform', provider: 'Vimeo', src: raw, host: 'vimeo.com', name: 'Vimeo', embedUrl: `https://player.vimeo.com/video/${vi[1]}?dnt=1` } }
  if (DIRECT_VIDEO.test(raw)) return { ok: true, source: { type: 'url', src: raw, host: url.hostname, name: lastSegment(url.pathname) } }
  return { ok: false, reason: 'invalid' }
}

export interface EmbedLike { props: Record<string, unknown>; alt?: string }

export function embedKind(props: Record<string, unknown>): EmbedKind | null {
  return props.kind === 'video' || props.kind === 'page' ? props.kind : null
}

/** Source d'une intégration vidéo, null si l'élément n'est pas une vidéo valide. */
export function embedVideo(props: Record<string, unknown>): VideoSource | null {
  if (embedKind(props) !== 'video') return null
  const r = parseVideo(props.src)
  return r.ok ? r.source : null
}

export interface EmbedPage { ws: string; id: string }

/** Page ou projet visé par une intégration de page, null si les identifiants sont absents ou invalides. */
export function embedPage(props: Record<string, unknown>): EmbedPage | null {
  if (embedKind(props) !== 'page') return null
  return isUuid(props.pageId) && isUuid(props.ws) ? { ws: props.ws, id: props.pageId } : null
}

/** Chemin de la page dans l'application (ouverture au clic en présentation, lien des exports). */
export const pagePath = (p: EmbedPage) => `/w/${p.ws}/doc/${p.id}`

/** Nom lisible d'une intégration : texte alternatif, sinon titre mémorisé, sinon nom du fichier ou de la plateforme. */
export function embedLabel(e: EmbedLike): string {
  const alt = (e.alt ?? '').trim()
  if (alt) return alt
  const title = typeof e.props.title === 'string' ? e.props.title.trim() : ''
  if (title) return title
  return embedVideo(e.props)?.name ?? ''
}

/** Adresse que l'export garde pour mémoire : lien de la vidéo ou chemin de la page. */
export function embedLink(props: Record<string, unknown>): string | null {
  const v = embedVideo(props)
  if (v) return v.src
  const p = embedPage(props)
  return p ? pagePath(p) : null
}

/** Texte d'une intégration pour le plan, la recherche et le graphe : titre et adresse extérieure (pas l'identifiant d'une page). */
export function embedText(e: EmbedLike): string {
  const parts: string[] = []
  const alt = (e.alt ?? '').trim()
  const title = typeof e.props.title === 'string' ? e.props.title.trim() : ''
  if (title && title !== alt) parts.push(title)
  const v = embedVideo(e.props)
  if (v && v.type !== 'file') parts.push(v.src)
  return parts.join('\n')
}

/** Propriétés propres d'une intégration (insertion et collage) ; null si elle n'est pas valide. */
export function cleanEmbedProps(props: Record<string, unknown>): Record<string, string> | null {
  const kind = embedKind(props)
  const title = typeof props.title === 'string' ? props.title.trim().slice(0, EMBED_TITLE_MAX) : ''
  if (kind === 'video') {
    const r = parseVideo(props.src)
    return r.ok ? { kind, src: r.source.src, ...(title ? { title } : {}) } : null
  }
  if (kind === 'page') {
    const p = embedPage(props)
    return p ? { kind, ws: p.ws, pageId: p.id, ...(title ? { title } : {}) } : null
  }
  return null
}

/** Texte brut d'un extrait de page (le contenu est du HTML) : balises retirées, espaces réduits, borné. */
export function pageExcerpt(html: unknown, max = 240): string {
  if (typeof html !== 'string') return ''
  const text = html.replace(/<(script|style)[\s\S]*?<\/\1>/gi, ' ').replace(/<[^>]*>/g, ' ')
    .replace(/&nbsp;/g, ' ').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ').trim()
  return text.length > max ? `${text.slice(0, max - 1).trimEnd()}…` : text
}

export type EmbedPageKind = 'project' | 'slides' | 'canvas' | 'doc'

/** Famille d'une page pour l'icône : un projet (LaTeX, site, notebook), une présentation, un canevas ou un document. */
export function pageKindOf(p: { project_id?: string | null; project_kind?: string | null; default_view?: string | null }): EmbedPageKind {
  if (p.project_id || p.project_kind) return 'project'
  return p.default_view === 'slides' ? 'slides' : p.default_view === 'canvas' ? 'canvas' : 'doc'
}
