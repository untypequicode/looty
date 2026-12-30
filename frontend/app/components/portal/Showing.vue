<script setup lang="ts">
import { PanelsTopLeft } from 'lucide-vue-next'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { api } from '~/composables/api'
import { portalKeys, type PortalShowing } from '~/composables/usePortal'
import { links } from '~/composables/useWorkspace'
import { confirmDialog } from '~/composables/useConfirm'
import { toast } from '~/composables/useToast'
import { useI18n } from '~/composables/useI18n'

/** « Dans 2 portails » : où ce document est montré, pour qui peut le modifier, et le retrait immédiat. */
const props = defineProps<{ wsId: string; kind: 'page' | 'study'; id: string }>()
const { t } = useI18n()
const qc = useQueryClient()
const open = ref(false)
const { data } = useQuery({
  queryKey: computed(() => portalKeys.showing(props.wsId, props.kind, props.id)),
  queryFn: () => api<PortalShowing[]>(`/api/workspaces/${props.wsId}/portals/showing/${props.kind}/${props.id}`, { silent: true }),
  retry: false,
})
async function withdraw(p: PortalShowing) {
  open.value = false
  if (!(await confirmDialog({ title: t('portal.showing.withdrawTitle', { title: p.title || t('portal.untitled') }), message: t('portal.showing.withdrawMessage'), confirmLabel: t('portal.showing.withdraw'), danger: true }))) return
  await api(`/api/workspaces/${props.wsId}/portals/${p.id}/withdraw`, { method: 'POST', body: { kind: props.kind, source_id: props.id } })
  toast.success(t('portal.showing.withdrawn'))
  void qc.invalidateQueries({ queryKey: portalKeys.showing(props.wsId, props.kind, props.id) })
}
</script>

<template>
  <UiPopover v-if="data?.length" v-model:open="open" placement="bottom-end" :width="320">
    <template #trigger><UiButton size="sm" variant="ghost" :icon="PanelsTopLeft" data-testid="portal-showing">{{ t('portal.showing.badge', { count: data.length }) }}</UiButton></template>
    <div class="sh">
      <b>{{ t('portal.showing.title') }}</b>
      <p>{{ t('portal.showing.hint') }}</p>
      <div v-for="p in data" :key="p.id" class="sh-row">
        <span class="sh-main">
          <NuxtLink v-if="p.readable" :to="links.doc(p.workspace?.id ?? wsId, p.id)" class="sh-name">{{ p.title || t('portal.untitled') }}</NuxtLink>
          <span v-else class="sh-name">{{ p.title || t('portal.untitled') }}</span>
          <small>{{ t(p.online ? 'portal.showing.online' : 'portal.showing.kept') }}{{ p.workspace ? ` · ${t('portal.fromSpace', { name: p.workspace.name })}` : '' }}</small>
        </span>
        <UiButton size="sm" variant="danger" @click="withdraw(p)">{{ t('portal.showing.withdraw') }}</UiButton>
      </div>
    </div>
  </UiPopover>
</template>

<style scoped>
.sh { padding: 12px 14px; }
.sh p { margin: 2px 0 8px; color: var(--text-2); }
.sh-row { display: flex; align-items: center; gap: 10px; padding: 8px 0; border-top: 1px solid var(--border); }
.sh-main { flex: 1; min-width: 0; display: flex; flex-direction: column; }
.sh-name { color: var(--text); font-weight: 500; overflow-wrap: anywhere; }
.sh-main small { color: var(--text-2); font-size: var(--fs-sm); }
</style>
