/**
 * Cette page est servie par le domaine d'un portail (ADR 0028) : il n'y a ni session, ni reste de Looty.
 * L'attribut est posé par le serveur de l'interface (`server/plugins/portalDomain.ts`).
 */
export const onPortalDomain = typeof document !== 'undefined' && document.documentElement.hasAttribute('data-portal-domain')
