import type { RouterConfig } from '@nuxt/schema'
import { onPortalDomain } from '~/utils/portalDomain'

/** Sur le domaine d'un portail, aucune page de Looty n'existe : l'accueil du portail et ses documents. */
export default <RouterConfig>{
  routes: (routes) => (onPortalDomain ? [{ name: 'portal-domain', path: '/:item?', component: () => import('~/components/portal/SiteDomain.vue'), meta: { layout: false, keepalive: false } }] : routes),
}
