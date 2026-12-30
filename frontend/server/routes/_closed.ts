/** Réponse à tout ce qui n'est pas le portail, sur son domaine (`plugins/portalDomain.ts`). */
export default defineEventHandler((event) => {
  setResponseStatus(event, 404)
  setResponseHeaders(event, { 'content-type': 'text/plain; charset=utf-8', 'cache-control': 'no-store', 'x-robots-tag': 'noindex, nofollow' })
  return 'Not found'
})
