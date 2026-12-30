import type { IncomingHttpHeaders } from 'node:http'

/** Domaine d'un portail (ADR 0028) : `indexed`, les moteurs de recherche peuvent l'indexer. */
export interface PortalHost { host: string; indexed: boolean }

const TTL = 10_000
const MAX = 500
const known = new Map<string, { until: number; value: { portal: boolean; indexed: boolean } }>()

/** Noms d'hôte annoncés par la requête et par le proxy inverse, comme les lit le backend (`portals/domain.rs`). */
export function announcedHosts(headers: IncomingHttpHeaders | Headers): string[] {
  const get = (n: string) => (headers instanceof Headers ? headers.get(n) : [headers[n]].flat().join(',')) ?? ''
  return [...new Set(`${get('host')},${get('x-forwarded-host')}`.split(',').map((h) => h.trim()).filter(Boolean))]
}

/** Adresse IP ou nom sans point : jamais le domaine d'un portail, rien à demander. */
const possible = (h: string) => /^[^[\]]*\.[^[\]]*$/.test(h) && !/^[\d.]+(:\d+)?$/.test(h)

async function ask(host: string) {
  const hit = known.get(host)
  if (hit && hit.until > Date.now()) return hit.value
  try {
    const r = await fetch(`${process.env.BACKEND_URL || 'http://backend:8080'}/api/portal-host?host=${encodeURIComponent(host)}`, { signal: AbortSignal.timeout(3000) })
    if (!r.ok) throw new Error(String(r.status))
    const value = await r.json() as { portal: boolean; indexed: boolean }
    if (known.size >= MAX) known.clear()
    known.set(host, { until: Date.now() + TTL, value })
    return value
  } catch {
    // Backend muet : ce qu'on savait. Sinon l'interface vide est servie, mais aucune donnée ne l'est (le backend refuse).
    return hit?.value ?? { portal: false, indexed: false }
  }
}

/** Le domaine de portail par lequel arrive la requête, s'il y en a un parmi les noms annoncés. */
export async function portalHost(headers: IncomingHttpHeaders): Promise<PortalHost | null> {
  for (const host of announcedHosts(headers).filter(possible)) {
    const v = await ask(host)
    if (v.portal) return { host, indexed: v.indexed }
  }
  return null
}

/** Seuls ces chemins répondent sur le domaine d'un portail : le portail, ses documents (`<nom>-<clé>`) et l'interface qui les lit. */
export const portalPath = (path: string) =>
  /^\/(?:[^/]*-)?[a-km-np-z2-9]{10}\/?$/.test(path)
  || /^\/(?:api\/portals\/domain(?:\/.*)?|_nuxt\/.*|pyodide\/.*|notebook-worker\.js|notebook-deps\.js|portal-sw\.js|asset-manifest\.json|favicon\.svg)?$/.test(path)
