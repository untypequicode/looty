import { computed, watchEffect } from 'vue'
import { useQuery } from '@tanstack/vue-query'
import type { Workspace } from '~/types'
import { api } from './api'
import { useAuth } from './useAuth'
import { useMemberPrefs } from './usePrefs'
import { applyDefaultMode, setAppearance, type ThemeMode } from './useTheme'
import { wsKeys, useWorkspaceId } from './useWorkspace'
import { resolveAppearance } from '~/utils/appearance'
import { onPortalDomain } from '~/utils/portalDomain'

export interface InstanceAppearance { theme?: string; accent?: string; mode?: ThemeMode; themes?: string[]; accents?: string[] }

/** Réglages publics de l'instance (partagés avec app.vue par la même clé de requête). */
export function usePublicSettings() {
  return useQuery({
    queryKey: ['public-settings'],
    queryFn: () => api<{ app_name: string; favicon_url?: string | null; umami_website_id?: string | null; umami_script_url?: string | null; appearance?: InstanceAppearance }>('/api/settings', { silent: true }),
    staleTime: 10 * 60_000,
    enabled: !onPortalDomain,
  })
}

/**
 * Tient le thème et l'accent de <html> à jour pour l'espace ouvert :
 * choix de la personne dans l'espace › pour tous ses espaces › choix de l'espace › défaut de l'instance.
 * À appeler une fois, dans app.vue.
 */
export function useAppearance() {
  const { data: settings } = usePublicSettings()
  const { me } = useAuth()
  const wsId = useWorkspaceId()
  const signedIn = computed(() => !!me.value?.user)
  const { data: workspace } = useQuery({
    queryKey: computed(() => wsKeys.one(wsId.value)),
    queryFn: () => api<Workspace>(`/api/workspaces/${wsId.value}`, { silent: true }),
    enabled: computed(() => !!wsId.value && signedIn.value),
  })
  const { prefs } = useMemberPrefs<{ theme?: string; accent?: string }>(computed(() => (signedIn.value ? wsId.value : '')))

  watchEffect(() => {
    const inst = settings.value?.appearance
    const ws = wsId.value ? workspace.value : null
    const member = wsId.value ? prefs.value : null
    const mine = me.value?.user
    const r = resolveAppearance(member, mine && { theme: mine.look, accent: mine.accent }, ws, inst)
    setAppearance(r.theme, r.accent)
    // Le mode : choix de l'appareil, sinon celui du compte (auth.global), sinon l'instance.
    const account = me.value?.user?.theme
    if (!account && inst?.mode) applyDefaultMode(inst.mode)
  })
}
