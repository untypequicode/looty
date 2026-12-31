import { computed } from 'vue'
import { useQuery } from '@tanstack/vue-query'
import { SETTINGS_ENTRIES, searchSettings, type SettingsContext } from '~/utils/settingsRegistry'
import { api } from './api'
import { useAuth } from './useAuth'
import { useI18n } from './useI18n'
import { useWorkspace } from './useWorkspace'

/** Réglages accessibles à la personne dans l'espace ouvert. */
export function useSettings() {
  const { workspace, isAdmin } = useWorkspace()
  const { user } = useAuth()
  const { t } = useI18n()
  // Tunnels PC : seulement si l'administrateur a activé la fonction (LOOTY_TUNNELS).
  const { data: tunnels } = useQuery({ queryKey: ['tunnels'], queryFn: () => api<{ enabled: boolean }>('/api/tunnels', { silent: true }), staleTime: 60_000 })
  const context = computed<SettingsContext>(() => ({
    admin: isAdmin.value, superAdmin: !!user.value?.is_super_admin, personal: !!workspace.data.value?.personal, tunnels: !!tunnels.value?.enabled,
  }))
  const entries = computed(() => SETTINGS_ENTRIES.filter((e) => e.when?.(context.value) ?? true))
  const search = (q: string) => searchSettings(q, context.value, t)
  return { context, entries, search, ready: computed(() => !!workspace.data.value) }
}
