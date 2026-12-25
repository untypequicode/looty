<script setup lang="ts">
import { Check, ExternalLink, Trash2 } from 'lucide-vue-next'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { api } from '~/composables/api'
import { connectGithub, createGithubApp, githubMeKey, installLink, useGithubMe } from '~/composables/useGithub'
import { useUi } from '~/composables/useUi'
import { links, useWorkspace } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'
import { confirmDialog } from '~/composables/useConfirm'

interface Status {
  app: { name: string; html_url: string; owner: string | null; webhook: boolean; last_webhook_at: string | null } | null
  reachable: boolean
  accounts: number
  boards: number
}
const { t, relativeTime } = useI18n()
const qc = useQueryClient()
const key = ['admin', 'github']
const { data } = useQuery({ queryKey: key, queryFn: () => api<Status>('/api/admin/github') })

const hasApp = computed(() => !!data.value?.app)
const { data: me } = useGithubMe(() => hasApp.value)
const installs = useQuery({ queryKey: [...key, 'installations'], queryFn: () => api<{ accounts: string[]; missing_events: string[]; events_url: string | null }>('/api/admin/github/installations', { silent: true }), enabled: hasApp, refetchOnWindowFocus: true, retry: false })
const installed = computed(() => !!installs.data.value?.accounts.length)
const connected = computed(() => !!me.value?.account && !me.value.account.broken)
const steps = computed(() => [
  { id: 'install', done: installed.value, hint: installed.value ? installs.data.value!.accounts.join(', ') : t('github.step.installHint') },
  { id: 'connect', done: connected.value, hint: connected.value ? `@${me.value!.account!.login}` : t('github.scope') },
  { id: 'board', done: !!data.value?.boards, hint: t('github.step.boardHint') },
] as const)
const finished = computed(() => steps.value.every((s) => s.done))
const nextStep = computed(() => steps.value.find((s) => !s.done)?.id)

// Noms affichés par GitHub, qui n'est pas traduit.
const EVENT_NAMES: Record<string, string> = { issues: 'Issues', sub_issues: 'Sub issues', issue_comment: 'Issue comment' }
const missing = computed(() => (installs.data.value?.missing_events ?? []).map((e) => EVENT_NAMES[e] ?? e).join(', '))

const { wsId } = useWorkspace()
const { createBoardOpen, createBoardGithub } = useUi()
async function newBoard() {
  await navigateTo(links.home(wsId.value))
  createBoardGithub.value = true
  createBoardOpen.value = true
}
const connecting = ref(false)
async function connect() {
  connecting.value = true
  try { await connectGithub() } catch { connecting.value = false }
}

const org = ref('')
const busy = ref(false)
async function create() {
  busy.value = true
  try { await createGithubApp(org.value.trim()) } catch { busy.value = false }
}
const webhookHint = computed(() => {
  const a = data.value?.app
  if (!a?.webhook) return t('github.noWebhook')
  if (a.last_webhook_at) return t('github.webhookSeen', { time: relativeTime(a.last_webhook_at) })
  return installed.value ? t('github.webhookSilent', { path: '/api/github/webhook' }) : t('github.webhookWaiting')
})
async function forget() {
  const ok = await confirmDialog({ title: t('github.forgetTitle'), message: t('github.forgetMessage', { accounts: data.value?.accounts ?? 0, boards: data.value?.boards ?? 0 }), confirmLabel: t('github.forget'), danger: true })
  if (!ok) return
  await api('/api/admin/github', { method: 'DELETE' })
  qc.invalidateQueries({ queryKey: key })
  qc.invalidateQueries({ queryKey: githubMeKey })
}
</script>

<template>
  <SettingsSection v-if="data && !data.app" :title="t('github.appTitle')" :description="t('github.appHint')">
    <SettingsRow :label="t('github.organization')" :hint="t('github.organizationHint')">
      <UiInput v-model="org" size="sm" :aria-label="t('github.organization')" :placeholder="t('github.organizationPlaceholder')" @keydown.enter.prevent="create" />
      <UiButton size="sm" variant="primary" :loading="busy" @click="create">{{ t('github.createApp') }}</UiButton>
    </SettingsRow>
    <p class="note">{{ data.reachable ? t('github.publicNote') : t('github.unreachableNote') }}</p>
  </SettingsSection>

  <SettingsSection v-if="data?.app && me && !installs.isLoading.value && !finished" :title="t('github.stepsTitle')">
    <SettingsRow v-for="s in steps" :key="s.id">
      <template #text><div class="step" :class="{ done: s.done }"><Check v-if="s.done" :size="14" :aria-label="t('github.step.done')" /><span v-else class="dot" aria-hidden="true" />{{ t(`github.step.${s.id}`) }}</div><p class="hint">{{ s.hint }}</p></template>
      <template v-if="!s.done">
        <UiButton v-if="s.id === 'install'" size="sm" :variant="nextStep === s.id ? 'primary' : undefined" :to="installLink(me!.install_url!)">{{ t('github.step.installAction') }}</UiButton>
        <UiButton v-else-if="s.id === 'connect'" size="sm" :variant="nextStep === s.id ? 'primary' : undefined" :loading="connecting" @click="connect">{{ t('github.connect') }}</UiButton>
        <UiButton v-else size="sm" :variant="nextStep === s.id ? 'primary' : undefined" :disabled="!installed || !connected" @click="newBoard">{{ t('board.new') }}</UiButton>
      </template>
    </SettingsRow>
  </SettingsSection>

  <SettingsSection v-if="data?.app" :title="data.app.name" :description="t('github.appReady')">
    <template #actions><a class="out" :href="data.app.html_url" target="_blank" rel="noopener">{{ t('github.openOnGithub') }} <ExternalLink :size="13" aria-hidden="true" /></a></template>
    <SettingsRow v-if="data.app.owner" :label="t('github.owner')"><span class="muted">{{ data.app.owner }}</span></SettingsRow>
    <SettingsRow :label="t('github.updates')" :hint="webhookHint" />
    <SettingsRow v-if="missing" :label="t('github.missingEvents')" :hint="t('github.missingEventsHint', { events: missing })">
      <a v-if="installs.data.value?.events_url" class="out" :href="installs.data.value.events_url" target="_blank" rel="noopener">{{ t('github.openOnGithub') }} <ExternalLink :size="13" aria-hidden="true" /></a>
    </SettingsRow>
    <SettingsRow :label="t('github.usage')" :hint="t('github.usageHint', { accounts: data.accounts, boards: data.boards })">
      <UiButton size="sm" variant="ghost" :icon="Trash2" @click="forget">{{ t('github.forget') }}</UiButton>
    </SettingsRow>
  </SettingsSection>
</template>

<style scoped>
.note { margin: 0; padding: 12px 16px; border-top: 1px solid var(--border); color: var(--text-2); font-size: var(--fs-sm); line-height: 1.5; }
.step { display: flex; align-items: center; gap: 8px; font-weight: 500; }
.step svg { flex: none; color: var(--green); }
.hint { margin: 2px 0 0 22px; color: var(--text-2); font-size: var(--fs-sm); line-height: 1.45; }
.dot { flex: none; width: 14px; height: 14px; border: 1.5px solid var(--text-3); border-radius: 50%; }
.out { display: inline-flex; align-items: center; gap: 5px; color: var(--accent-text, var(--accent)); font-size: var(--fs-sm); }
.out:hover { text-decoration: underline; }
</style>
