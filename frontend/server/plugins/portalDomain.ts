/**
 * Domaine d'un portail (ADR 0028) : l'interface n'y sert que le portail. Le backend refuse le reste de son côté ; il a
 * besoin pour cela du nom d'hôte, que le relais de `/api` ne transmet pas : il est ajouté ici.
 */
const API = '/api/portals/domain'

export default defineNitroPlugin((nitro) => {
  // Avant tout le reste (le crochet `request` arrive trop tard pour changer de chemin : h3 l'a déjà lu).
  const handler = nitro.h3App.handler
  nitro.h3App.handler = defineEventHandler(async (event) => {
    const headers = event.node.req.headers
    const portal = await portalHost(headers)
    if (!portal) {
      headers['x-forwarded-host'] ??= headers.host
      return handler(event)
    }
    headers['x-forwarded-host'] = portal.host
    event.context.portal = portal
    const go = (path: string) => { event.node.req.url = path }
    const path = event.path
    if (!portalPath(path.split('?')[0]!)) go('/_closed')
    else if (path.startsWith(API)) go('/_portal/api' + path.slice(API.length))
    return handler(event)
  })

  // La page dit au navigateur qu'il est sur ce domaine (`utils/portalDomain.ts`) : ses adresses y sont celles du portail.
  nitro.hooks.hook('render:html', (html, { event }) => {
    const portal = event.context.portal as PortalHost | undefined
    if (!portal) return
    html.htmlAttrs.push('data-portal-domain')
    // Ni l'application Looty à installer, ni son nom.
    html.head = html.head.map((h) => h.replace(/<link rel="manifest"[^>]*>|<meta name="(?:apple-mobile-web-app-title|(?:apple-)?mobile-web-app-capable)"[^>]*>/g, ''))
    if (!portal.indexed) setResponseHeader(event, 'x-robots-tag', 'noindex, nofollow')
  })
})
