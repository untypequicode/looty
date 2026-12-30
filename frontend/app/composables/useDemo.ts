import { computed } from 'vue'
import { useQuery } from '@tanstack/vue-query'
import { api } from './api'
import { translate } from './useI18n'
import { onPortalDomain } from '~/utils/portalDomain'

/**
 * Démo (GLOSSARY : *Démo*) : l'instance publique remplie de données fictives. Les fonctions qui chargent le
 * serveur ou sortent vers l'extérieur y sont visibles mais désactivées, avec la mention « Indisponible dans la démo ».
 */
export function useDemo() {
  // Même requête que `app.vue` : un seul appel à /api/settings.
  const { data, isError, refetch } = useQuery({
    queryKey: ['public-settings'],
    queryFn: () => api<{ app_name: string; demo?: boolean }>('/api/settings', { silent: true }),
    staleTime: 10 * 60_000,
    enabled: !onPortalDomain,
  })
  const isDemo = computed(() => !!data.value?.demo)
  // settingsLoaded / settingsFailed : la page de connexion attend la réponse avant de choisir entre démo et fournisseurs.
  const settingsLoaded = computed(() => data.value !== undefined)
  return { isDemo, settingsLoaded, settingsFailed: isError, refetchSettings: refetch, unavailableLabel: () => translate('demo.unavailable') }
}
