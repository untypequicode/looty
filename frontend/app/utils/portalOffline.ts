import type { StudyCorrection } from '../composables/useStudy.ts'
import { onPortalDomain } from './portalDomain.ts'

/**
 * Copie d'un portail gardée dans le navigateur du visiteur (ADR 0028), lue par `public/portal-sw.js` quand le serveur
 * ne répond pas. Deux sortes de caches :
 * - `looty-portal-app@<version>` : l'interface (`/shell`, et les fichiers de `/_nuxt/`), commune à tous les portails ;
 * - `looty-portal-data@<code>@<empreinte>` : un portail. `/meta` y est écrit en dernier : sans lui, la copie n'est pas finie.
 */
const APP = 'looty-portal-app@'
const DATA = 'looty-portal-data@'
/** Pages que lit le service worker : les portails, à l'adresse de Looty ; tout, sur le domaine d'un portail. */
const SCOPE = onPortalDomain ? '/' : '/p/'

export interface CopyMeta { stamp: string; app: string; at: string; closes_at: string | null; size: number }
export interface CopyFiles { size: number; files: { key: string; name: string; size: number }[] }
export interface CopySource { code: string; base: string; stamp: string; closes_at: string | null; items: { key: string; type: string }[] }

export const offlineSupported = () => typeof window !== 'undefined' && window.isSecureContext && 'serviceWorker' in navigator && 'caches' in window
export const encodePath = (p: string) => p.split('/').map(encodeURIComponent).join('/')
/** Fichiers utiles de l'interface : ni variantes compressées, ni anciens formats de police. */
export const appFiles = (all: readonly string[]) => all.filter((f) => !/\.(gz|br|map|woff|ttf)$/.test(f))

async function get(url: string): Promise<Response> {
  const r = await fetch(url, { credentials: 'same-origin', cache: 'no-store' })
  if (!r.ok) throw new Error(`${r.status} ${url}`)
  return r
}
async function each<T>(list: readonly T[], run: (x: T) => Promise<void>, at = 6) {
  let next = 0
  await Promise.all(Array.from({ length: Math.min(at, list.length) }, async () => { while (next < list.length) await run(list[next++]!) }))
}

export async function keptMeta(code: string): Promise<CopyMeta | null> {
  if (!offlineSupported()) return null
  try {
    for (const name of await caches.keys()) {
      if (!name.startsWith(`${DATA}${code}@`)) continue
      const r = await (await caches.open(name)).match('/meta')
      if (r) return (await r.json()) as CopyMeta
    }
  } catch { /* stockage refusé (navigation privée) */ }
  return null
}

/** Interface de la version actuelle ; rien à charger si elle y est déjà. */
async function keepApp(progress: (part: number) => void): Promise<string> {
  const manifest = (await (await get('/asset-manifest.json')).json()) as { version: string; files: string[] }
  const name = `${APP}${manifest.version}`
  const cache = await caches.open(name)
  if (!(await cache.match('/shell'))) {
    const files = appFiles(manifest.files)
    let done = 0
    await each(files, async (f) => {
      if (!(await cache.match(f))) await cache.put(f, await get(f))
      progress(++done / files.length)
    })
    await cache.put('/shell', await get(SCOPE))
  }
  for (const old of await caches.keys()) if (old.startsWith(APP) && old !== name) await caches.delete(old)
  return manifest.version
}

/** Garde le portail tel qu'il est en ligne. L'ancienne copie reste lisible jusqu'à ce que la nouvelle soit complète. */
export async function keepOffline(s: CopySource, progress: (part: number) => void = () => {}): Promise<CopyMeta> {
  await navigator.serviceWorker.register('/portal-sw.js', { scope: SCOPE })
  const app = await keepApp((p) => progress(p * 0.4))
  const list = (await (await get(`${s.base}/copy`)).json()) as CopyFiles
  const name = `${DATA}${s.code}@${s.stamp}`
  await caches.delete(name)
  const cache = await caches.open(name)
  // `copy=1` : remplir une copie n'est pas une visite. Le service worker cherche sans les paramètres.
  const put = async (path: string) => cache.put(path, await get(`${path}?copy=1`))
  try {
    const total = Math.max(1, list.size) + s.items.length * 20_000
    let done = 0
    const step = (n: number) => { done += n; progress(0.4 + 0.6 * Math.min(1, done / total)) }
    await put(s.base)
    await each(s.items, async (i) => {
      await put(`${s.base}/items/${i.key}`)
      // Correction gardée à part : elle ne se lit qu'une fois les réponses données.
      if (i.type === 'study') {
        const r = await fetch(`${s.base}/items/${i.key}/check`, { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: '{"answers":{}}' })
        if (r.ok) await cache.put(`${s.base}/items/${i.key}/answers`, r)
      }
      step(20_000)
    })
    await each(list.files, async (f) => { await put(`${s.base}/items/${f.key}/files/${encodePath(f.name)}`); step(f.size) }, 3)
    const meta: CopyMeta = { stamp: s.stamp, app, at: new Date().toISOString(), closes_at: s.closes_at, size: list.size }
    await cache.put('/meta', Response.json(meta))
    for (const old of await caches.keys()) if (old.startsWith(`${DATA}${s.code}@`) && old !== name) await caches.delete(old)
    void navigator.storage?.persist?.().catch(() => {})
    return meta
  } catch (e) {
    await caches.delete(name)
    throw e
  }
}

/** Efface la copie ; l'interface aussi quand plus aucun portail n'est gardé. */
export async function forgetOffline(code: string) {
  if (!offlineSupported()) return
  for (const name of await caches.keys()) if (name.startsWith(`${DATA}${code}@`)) await caches.delete(name)
  if (!(await caches.keys()).some((n) => n.startsWith(DATA))) for (const name of await caches.keys()) if (name.startsWith(APP)) await caches.delete(name)
}

/** Même règle que le serveur (`fold_answer`, backend/src/study.rs). */
const foldAnswer = (s: string) => s.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '').replace(/[^\p{L}\p{N}]+/gu, ' ').trim()

/** Correction sans serveur (`score_item`, backend/src/study.rs), à partir des réponses attendues gardées avec la copie. */
export function correctOffline(expected: readonly StudyCorrection[], types: Readonly<Record<string, string>>, given: Readonly<Record<string, unknown>>) {
  let score = 0
  let max_score = 0
  const correction = expected.map((e) => {
    const g = given[e.item_id]
    let ok: boolean | null = null
    if (types[e.item_id] === 'single') ok = g === e.answer?.choice
    else if (types[e.item_id] === 'multi') {
      const want = new Set<string>(e.answer?.choices ?? [])
      const got = Array.isArray(g) ? (g as string[]) : []
      ok = got.length === new Set(got).size && got.length === want.size && got.every((x) => want.has(x))
    } else if (types[e.item_id] === 'text' && e.answer?.accepted?.length) {
      const mine = foldAnswer(typeof g === 'string' ? g : '')
      ok = !!mine && (e.answer.accepted as string[]).some((a) => foldAnswer(a) === mine)
    }
    if (ok !== null) max_score++
    if (ok) score++
    return { ...e, correct: ok }
  })
  return { score, max_score, correction }
}
