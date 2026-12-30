import type { QueryClient } from '@tanstack/vue-query'
import { ME_KEY, fetchMe } from '~/composables/useAuth'
import { setLocale } from '~/composables/useI18n'
import { setTheme } from '~/composables/useTheme'
import { checkSetup } from '~/composables/useSetup'
import { wsKeys } from '~/composables/useWorkspace'
import { api } from '~/composables/api'
import type { Workspace, Page } from '~/types'
import { onPortalDomain } from '~/utils/portalDomain'

const PUBLIC_PREFIXES = ['/login', '/public/', '/p/']
let prefsApplied = false

export default defineNuxtRouteMiddleware(async (to) => {
  // Domaine d'un portail : personne n'y est connecté, et rien d'autre que le portail ne s'y ouvre.
  if (onPortalDomain) return
  const isPublic = PUBLIC_PREFIXES.some((p) => to.path.startsWith(p))
  const qc = useNuxtApp().$queryClient as QueryClient
  // Requêtes lancées en parallèle de « me » (mêmes clés que useWorkspace, erreurs ignorées : la requête réelle reprend à l'affichage).
  const ws = typeof to.params.ws === 'string' ? to.params.ws : ''
  if (ws && !isPublic) {
    void qc.prefetchQuery({ queryKey: wsKeys.one(ws), queryFn: () => api<Workspace>(`/api/workspaces/${ws}`, { silent: true }) })
    void qc.prefetchQuery({ queryKey: wsKeys.pages(ws), queryFn: () => api<Page[]>(`/api/workspaces/${ws}/pages`, { silent: true }) })
  }
  let me
  try {
    me = await qc.fetchQuery({ queryKey: ME_KEY, queryFn: fetchMe, staleTime: 5 * 60_000 })
  } catch {
    me = { authenticated: false }
  }

  if (me.authenticated && me.user && !prefsApplied) {
    prefsApplied = true
    if (me.user.locale === 'fr' || me.user.locale === 'en') setLocale(me.user.locale)
    if (me.user.theme && !localStorage.getItem('looty.theme')) setTheme(me.user.theme)
  }

  if (!me.authenticated && !isPublic) {
    return navigateTo({ path: '/login', query: to.fullPath !== '/' ? { redirect: to.fullPath } : {} })
  }
  // Première visite d'un administrateur sur une instance neuve : l'assistant de premier lancement.
  if (me.authenticated && me.user?.is_super_admin && to.path !== '/setup' && await checkSetup()) {
    return navigateTo('/setup')
  }
  if (me.authenticated && to.path === '/login') {
    const r = to.query.redirect
    return navigateTo(typeof r === 'string' && r.startsWith('/') && !r.startsWith('//') ? r : '/')
  }
})
