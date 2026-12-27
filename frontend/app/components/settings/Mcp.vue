<script setup lang="ts">
import { Plug, Plus, Trash2 } from 'lucide-vue-next'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { api } from '~/composables/api'
import { useAuth } from '~/composables/useAuth'
import { useWorkspaces } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'
import { confirmDialog } from '~/composables/useConfirm'
import { toast } from '~/composables/useToast'
import type { McpOverview, McpToken, WriteAgreement } from '~/composables/useMcp'

/** Relier un client MCP (GLOSSARY) : ses jetons, ce qui attend une réponse, les accords en cours, la marche à suivre. */
const { t, relativeTime, formatDate, formatDateTime } = useI18n()
const { user } = useAuth()
const qc = useQueryClient()
const { data: settings } = useQuery({ queryKey: ['public-settings'], queryFn: () => api<{ mcp_enabled?: boolean; demo?: boolean }>('/api/settings', { silent: true }), staleTime: 10 * 60_000 })
const off = computed(() => settings.value?.mcp_enabled === false)
const { data: allTokens } = useQuery({ queryKey: ['me', 'tokens'], queryFn: () => api<McpToken[]>('/api/user/tokens') })
const tokens = computed(() => (allTokens.value ?? []).filter((x) => x.scope === 'mcp'))
// Une demande arrive pendant que la page est ouverte : relue régulièrement.
const { data: overview } = useQuery({ queryKey: ['me', 'mcp'], queryFn: () => api<McpOverview>('/api/mcp/agreements', { silent: true }), refetchInterval: 15_000, enabled: computed(() => settings.value?.demo !== true) })
const waiting = computed(() => (overview.value?.requests.length ?? 0) + (overview.value?.publications.length ?? 0))
const { data: workspaces } = useWorkspaces()
const mine = computed(() => (workspaces.value ?? []).filter((w) => w.role !== 'guest'))
const spaceName = (w: { name: string; personal?: boolean }) => (w.personal ? t('mcp.form.personalSpace') : w.name)

function hint(x: McpToken) {
  const names = (x.workspace_ids ?? []).map((id) => { const w = workspaces.value?.find((y) => y.id === id); return w ? spaceName(w) : null }).filter(Boolean).join(', ')
  return [
    t('mcp.reads', { names: names || '…' }) + (x.include_personal ? ` (${t('mcp.withPersonal')})` : ''),
    x.expires_at ? (new Date(x.expires_at) < new Date() ? t('integ.token.expired') : t('integ.token.expiresOn', { date: formatDate(x.expires_at) })) : null,
    x.last_used_at ? t('settings.security.lastUsed', { time: relativeTime(x.last_used_at) }) : t('settings.security.neverUsed'),
  ].filter(Boolean).join(' · ')
}
function refresh() {
  qc.invalidateQueries({ queryKey: ['me', 'tokens'] })
  qc.invalidateQueries({ queryKey: ['me', 'mcp'] })
}
async function revoke(x: McpToken) {
  if (!(await confirmDialog({ title: t('mcp.revokeTitle', { name: x.name }), message: t('mcp.revokeMessage'), danger: true, confirmLabel: t('common.revoke') }))) return
  await api(`/api/user/tokens/${x.id}`, { method: 'DELETE' })
  refresh()
}
async function stop(a: WriteAgreement) {
  try {
    await api(`/api/mcp/agreements/${a.id}/stop`, { method: 'POST' })
    toast.success(t('mcp.stopped'))
  } finally { refresh() }
}

const open = ref(false)
const created = ref<string | null>(null)
const saving = ref(false)
const form = reactive({ name: '', spaces: [] as string[], personal: false, days: '90' as '30' | '90' | '365' | '0' })
const ready = computed(() => !!form.name.trim() && form.spaces.length > 0)
function start() {
  Object.assign(form, { name: '', spaces: [], personal: false, days: '90' })
  created.value = null
  open.value = true
}
async function create() {
  if (!ready.value || saving.value) return
  saving.value = true
  try {
    const r = await api<{ token: string }>('/api/user/tokens', { method: 'POST', body: { name: form.name.trim(), scope: 'mcp', workspace_ids: form.spaces, include_personal: form.personal, expires_in_days: form.days === '0' ? undefined : Number(form.days) } })
    created.value = r.token
    refresh()
  } finally { saving.value = false }
}
</script>

<template>
  <p v-if="off" class="off" role="status">{{ t('mcp.adminOff') }}</p>

  <SettingsSection v-if="waiting" :title="t('mcp.waiting')">
    <SettingsRow v-for="r in overview!.requests" :key="r.id" :label="t('mcp.waitingWrite', { client: r.client, workspace: r.workspace })" :hint="relativeTime(r.requested_at)">
      <UiButton size="sm" variant="primary" :to="`/agreement/write/${r.id}`">{{ t('mcp.answer') }}</UiButton>
    </SettingsRow>
    <SettingsRow v-for="p in overview!.publications" :key="p.id" :label="t(p.kind === 'portal' ? 'mcp.waitingPortal' : 'mcp.waitingPublish', { client: p.client, page: p.title || t('docs.untitled') })" :hint="relativeTime(p.created_at)">
      <UiButton size="sm" variant="primary" :to="`/agreement/publish/${p.id}`">{{ t('mcp.answer') }}</UiButton>
    </SettingsRow>
  </SettingsSection>

  <SettingsSection v-if="overview?.active.length" :title="t('mcp.active')">
    <SettingsRow v-for="a in overview.active" :key="a.id" :label="t('mcp.activeRow', { client: a.client, workspace: a.workspace })" :hint="t('mcp.until', { time: formatDateTime(a.expires_at) })" data-testid="mcp-active">
      <UiButton size="sm" @click="stop(a)">{{ t('mcp.stop') }}</UiButton>
    </SettingsRow>
  </SettingsSection>

  <SettingsSection :title="t('mcp.clients')" :description="`${t('mcp.intro')} ${t('mcp.clientsHint')}`">
    <template #actions><UiButton size="sm" variant="primary" :icon="Plus" :disabled="off" data-testid="mcp-new" @click="start">{{ t('mcp.new') }}</UiButton></template>
    <SettingsRow v-for="x in tokens" :key="x.id" :label="x.name" :hint="hint(x)" data-testid="mcp-token">
      <UiButton size="sm" variant="ghost" :icon="Trash2" @click="revoke(x)">{{ t('common.revoke') }}</UiButton>
    </SettingsRow>
    <div v-if="allTokens && !tokens.length" class="empty"><Plug :size="16" aria-hidden="true" /> {{ t('mcp.none') }}</div>
  </SettingsSection>

  <SettingsSection :title="t('mcp.how')" :description="t('mcp.howHint')">
    <div class="how"><SettingsMcpConfig /></div>
  </SettingsSection>

  <UiDialog v-model:open="open" :title="created ? t('mcp.form.created') : t('mcp.form.title')" :width="560">
    <template v-if="created">
      <p class="once">{{ t('mcp.form.once') }}</p>
      <SettingsMcpConfig :token="created" />
    </template>
    <form v-else class="form" @submit.prevent="create">
      <div>
        <label class="field-label" for="mcp-name">{{ t('mcp.form.name') }}</label>
        <UiInput id="mcp-name" v-model="form.name" :placeholder="t('mcp.form.namePlaceholder')" maxlength="80" autofocus />
        <p class="hint">{{ t('mcp.form.nameHint', { user: user?.name ?? '', client: form.name.trim() || t('mcp.form.namePlaceholder') }) }}</p>
      </div>
      <fieldset>
        <legend class="field-label">{{ t('mcp.form.spaces') }}</legend>
        <label v-for="w in mine" :key="w.id" class="check"><input v-model="form.spaces" type="checkbox" :value="w.id"> {{ spaceName(w) }}</label>
        <p class="hint">{{ t('mcp.form.spacesHint') }}</p>
      </fieldset>
      <div>
        <label class="check"><input v-model="form.personal" type="checkbox"> {{ t('mcp.form.personal') }}</label>
        <p class="hint">{{ t('mcp.form.personalHint') }}</p>
      </div>
      <div>
        <span class="field-label">{{ t('mcp.form.expiry') }}</span>
        <select v-model="form.days" class="set-select" :aria-label="t('mcp.form.expiry')">
          <option value="30">{{ t('mcp.form.d30') }}</option>
          <option value="90">{{ t('mcp.form.d90') }}</option>
          <option value="365">{{ t('mcp.form.d365') }}</option>
          <option value="0">{{ t('mcp.form.never') }}</option>
        </select>
      </div>
    </form>
    <template #footer>
      <UiButton v-if="created" variant="primary" @click="open = false">{{ t('common.done') }}</UiButton>
      <template v-else>
        <UiButton variant="ghost" @click="open = false">{{ t('common.cancel') }}</UiButton>
        <UiButton variant="primary" :disabled="!ready" :loading="saving" data-testid="mcp-create" @click="create">{{ t('mcp.form.create') }}</UiButton>
      </template>
    </template>
  </UiDialog>
</template>

<style scoped>
.off { margin: 0 0 20px; padding: 12px 16px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); color: var(--text-2); font-size: var(--fs-md); }
.empty { display: flex; align-items: center; gap: 8px; padding: 18px 16px; color: var(--text-2); }
.how { padding: 16px; }
.form { display: flex; flex-direction: column; gap: 18px; }
.form fieldset { min-width: 0; margin: 0; padding: 0; border: 0; }
.hint { margin: 4px 0 0; max-width: 62ch; color: var(--text-2); font-size: var(--fs-sm); line-height: 1.45; }
.check { display: flex; align-items: center; gap: 8px; min-height: 28px; cursor: pointer; overflow-wrap: anywhere; }
.check input { flex: none; width: 16px; height: 16px; accent-color: var(--accent); }
.once { margin: 0 0 14px; color: var(--text); font-size: var(--fs-md); line-height: 1.5; }
@media (max-width: 639px) { .check { min-height: 44px; } }
</style>
