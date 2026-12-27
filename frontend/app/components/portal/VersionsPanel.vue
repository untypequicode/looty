<script setup lang="ts">
import { Undo2 } from 'lucide-vue-next'
import { useQuery } from '@tanstack/vue-query'
import { portalKeys, type Portal, type PortalVersion } from '~/composables/usePortal'
import { api } from '~/composables/api'
import { confirmDialog } from '~/composables/useConfirm'
import { toast } from '~/composables/useToast'
import { useI18n } from '~/composables/useI18n'

/** Versions publiées gardées (les cinq dernières), et le retour en arrière. */
const props = defineProps<{ wsId: string; portal: Portal; restore: (id: string) => Promise<unknown> }>()
const { t, formatDateTime } = useI18n()
const { data, refetch } = useQuery({
  queryKey: computed(() => [...portalKeys.one(props.wsId, props.portal.id), 'versions']),
  queryFn: () => api<PortalVersion[]>(`/api/workspaces/${props.wsId}/portals/${props.portal.id}/versions`, { silent: true }),
})
watch(() => props.portal.version, () => void refetch())
const busy = ref<string | null>(null)
async function back(v: PortalVersion) {
  if (!(await confirmDialog({ title: t('portal.versions.confirmTitle', { n: v.number }), message: t('portal.versions.confirmMessage'), confirmLabel: t('portal.versions.restore') }))) return
  busy.value = v.id
  try { await props.restore(v.id); toast.success(t('portal.versions.restored', { n: v.number })) } catch { /* message déjà montré */ } finally { busy.value = null; void refetch() }
}
</script>

<template>
  <div>
    <p class="vs-hint">{{ t('portal.versions.hint') }}</p>
    <ul v-if="data?.length" class="vs">
      <li v-for="v in data" :key="v.id">
        <span class="vs-main"><b>{{ t('portal.versions.name', { n: v.number }) }}</b><small>{{ formatDateTime(v.published_at) }}<template v-if="v.published_by"> · {{ v.published_by }}</template> · {{ t('portal.versions.docs', { count: v.items }) }}</small></span>
        <span v-if="v.current" class="vs-cur">{{ t(portal.online ? 'portal.versions.online' : 'portal.versions.last') }}</span>
        <UiButton v-else-if="portal.can_publish && !portal.must_publish" size="sm" :icon="Undo2" :loading="busy === v.id" @click="back(v)">{{ t('portal.versions.restore') }}</UiButton>
      </li>
    </ul>
    <p v-else-if="data" class="vs-hint">{{ t('portal.versions.none') }}</p>
  </div>
</template>

<style scoped>
.vs-hint { margin: 0 0 14px; color: var(--text-2); max-width: 65ch; }
.vs { list-style: none; margin: 0; padding: 0; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); }
.vs li { display: flex; align-items: center; gap: 12px; min-height: 52px; padding: 8px 14px; }
.vs li + li { border-top: 1px solid var(--border); }
.vs-main { flex: 1; min-width: 0; }
.vs-main b { display: block; font-weight: 600; }
.vs-main small { color: var(--text-2); font-size: var(--fs-sm); }
.vs-cur { flex: none; padding: 2px 8px; border-radius: var(--r-xs); background: var(--green-soft); color: var(--text); font-size: 11.5px; font-weight: 500; }
</style>
