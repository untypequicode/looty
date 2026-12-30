import { joinURL } from 'ufo'

/**
 * Relais de `/api/portals/domain/…` vers le backend (`plugins/portalDomain.ts` y mène). Sur le domaine d'un portail, le
 * proxy inverse n'envoie qu'ici : l'adresse du backend est donc lue au démarrage, alors que celle des règles de
 * `nuxt.config.ts` est fixée à la construction (un nom partagé par plusieurs piles Looty mènerait à une autre).
 */
export default defineEventHandler((event) => {
  const backend = process.env.BACKEND_URL || 'http://backend:8080'
  return proxyRequest(event, joinURL(backend, event.path.replace(/^\/_portal\/api/, '/api/portals/domain')), { fetchOptions: { redirect: 'manual' } })
})
