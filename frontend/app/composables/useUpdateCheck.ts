import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { api } from './api'
import { useAuth } from './useAuth'

/** Vérification des nouvelles versions de Looty (réglage d'instance, super-administrateurs). */
export interface UpdateCheck {
  enabled: boolean
  /** Fixée par LOOTY_UPDATE_CHECK sur le serveur. */
  locked: boolean
  /** Personne n'a encore choisi. */
  ask: boolean
  email_available: boolean
}
const KEY = ['admin', 'updates']

export function useUpdateCheck() {
  const qc = useQueryClient()
  const { user } = useAuth()
  const { data } = useQuery({
    queryKey: KEY,
    queryFn: () => api<UpdateCheck>('/api/admin/updates', { silent: true }),
    enabled: computed(() => !!user.value?.is_super_admin),
    staleTime: 10 * 60_000,
  })
  async function choose(enabled: boolean) {
    qc.setQueryData(KEY, await api<UpdateCheck>('/api/admin/updates', { method: 'PUT', body: { enabled } }))
    qc.invalidateQueries({ queryKey: ['admin', 'status'] })
  }
  return { data, choose }
}
