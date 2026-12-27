// Service worker des portails (ADR 0028) : ne concerne que les pages d'un portail, et ne fait rien tant que le
// visiteur n'en a pas gardé une copie. Le réseau d'abord ; la copie seulement quand le serveur ne répond pas.
// Rempli par `app/utils/portalOffline.ts`, qui décrit ce que contient chaque cache.
const APP = 'looty-portal-app@'
const DATA = 'looty-portal-data@'

self.addEventListener('install', () => self.skipWaiting())
self.addEventListener('activate', (e) => e.waitUntil(self.clients.claim()))

/** Copie terminée du portail (`/meta` est écrit en dernier), ou null. Une copie dont la date de fin est passée est effacée. */
async function copyOf(code) {
  for (const name of await caches.keys()) {
    if (!name.startsWith(`${DATA}${code}@`)) continue
    const cache = await caches.open(name)
    const meta = await cache.match('/meta').then((r) => (r ? r.json() : null))
    if (!meta) continue
    if (meta.closes_at && Date.parse(meta.closes_at) <= Date.now()) { await caches.delete(name); continue }
    return { cache, meta }
  }
  return null
}

async function drop(code) {
  for (const name of await caches.keys()) if (name.startsWith(`${DATA}${code}@`)) await caches.delete(name)
}

async function fromApp(path) {
  for (const name of await caches.keys()) {
    if (!name.startsWith(APP)) continue
    const hit = await (await caches.open(name)).match(path)
    if (hit) return hit
  }
  return null
}

/** Un lecteur vidéo ou PDF demande des morceaux : ils sont découpés dans le fichier gardé. */
async function withRange(request, response) {
  const m = /^bytes=(\d+)-(\d*)$/.exec(request.headers.get('range') || '')
  if (!m) return response
  const blob = await response.blob()
  const from = Number(m[1])
  const to = m[2] ? Math.min(Number(m[2]), blob.size - 1) : blob.size - 1
  if (from >= blob.size || to < from) return new Response(null, { status: 416, headers: { 'content-range': `bytes */${blob.size}` } })
  const headers = new Headers(response.headers)
  headers.set('content-range', `bytes ${from}-${to}/${blob.size}`)
  headers.set('content-length', String(to - from + 1))
  return new Response(blob.slice(from, to + 1), { status: 206, headers })
}

const down = (status) => status === 502 || status === 503 || status === 504

async function portal(request, url) {
  const [, , , code, ...rest] = url.pathname.split('/')
  let failure
  try {
    const r = await fetch(request)
    // Coupé, terminé, renommé ou fermé à cette personne : la copie ne survit pas.
    if (!rest.length && [401, 403, 404].includes(r.status)) await drop(code)
    if (!down(r.status)) return r
    failure = r
  } catch (e) { failure = e }
  const kept = await copyOf(code)
  const hit = kept && await kept.cache.match(url.pathname)
  if (hit) {
    const headers = new Headers(hit.headers)
    headers.set('x-looty-copy', kept.meta.at)
    return withRange(request, new Response(hit.body, { headers }))
  }
  if (failure instanceof Response) return failure
  throw failure
}

async function page(request) {
  let failure
  try {
    const r = await fetch(request)
    if (!down(r.status)) return r
    failure = r
  } catch (e) { failure = e }
  const shell = await fromApp('/shell')
  if (shell) return shell
  if (failure instanceof Response) return failure
  throw failure
}

self.addEventListener('fetch', (event) => {
  const { request } = event
  const url = new URL(request.url)
  if (request.method !== 'GET' || url.origin !== self.location.origin) return
  if (request.mode === 'navigate') event.respondWith(page(request))
  else if (/^\/api\/portals\/[^/]+/.test(url.pathname)) event.respondWith(portal(request, url))
  // Ces fichiers ne changent jamais de contenu : la copie suffit.
  else if (url.pathname.startsWith('/_nuxt/')) event.respondWith(fromApp(url.pathname).then((hit) => hit || fetch(request)))
})
