<script setup lang="ts">
import { Users, Building2, Activity, Database, FolderOpen, HardDrive, Archive, CircleAlert, CircleCheck, ExternalLink, Gauge } from 'lucide-vue-next'
import { useQuery } from '@tanstack/vue-query'
import { api } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'
import { useReleases } from '~/composables/useReleases'

/** État de l'instance : espace utilisé, comptes, tâches de fond, sauvegarde, version (GET /api/admin/status). */
interface Job { name: string; runs: number; errors: number; last_run: string | null; last_ok: string | null; last_error: string | null; last_error_at: string | null }
interface Status {
  version: string
  update: { checked: boolean; latest?: string; available?: boolean; url?: string; error?: boolean }
  counts: { accounts: number; accounts_suspended: number; accounts_active_30d: number; accounts_pending_deletion: number; workspaces: number; personal_spaces: number; sessions: number }
  storage: { db_bytes: number; upload_bytes: number; upload_files: number; disk: { total: number; available: number } | null; spaces: { id: string; name: string; bytes: number }[]; personal_bytes: number }
  jobs: Job[]
  backup: { last_at: string | null; schedule: 'off' | 'daily' | 'weekly' }
  metrics_enabled: boolean
}
const { t, relativeTime, formatDateTime, locale } = useI18n()
const { data: releases } = useReleases()
const howTo = computed(() => `${releases.value?.site || 'https://looty.untypequicode.fr'}${locale.value === 'fr' ? '/fr' : ''}/docs/host/operate/updates/`)
const { data, isLoading } = useQuery({ queryKey: ['admin', 'status'], queryFn: () => api<Status>('/api/admin/status'), refetchInterval: 30_000 })

function bytes(n: number) {
  if (!n) return '0 B'
  const u = ['B', 'KB', 'MB', 'GB', 'TB']
  const i = Math.min(u.length - 1, Math.floor(Math.log(n) / Math.log(1024)))
  return `${(n / 1024 ** i).toFixed(i ? 1 : 0)} ${u[i]}`
}
const pct = (part: number, whole: number) => (whole ? Math.max(0.5, (part / whole) * 100) : 0)
const diskUsed = computed(() => (data.value?.storage.disk ? data.value.storage.disk.total - data.value.storage.disk.available : 0))
const maxSpace = computed(() => Math.max(1, data.value?.storage.personal_bytes ?? 0, ...(data.value?.storage.spaces ?? []).map((s) => s.bytes)))
const jobName = (n: string) => {
  const key = `adminStatus.jobNames.${n}`
  const label = t(key)
  return label === key ? n : label
}
/** Une sauvegarde de plus de huit jours (ou jamais faite) alors qu'elles sont programmées. */
const backupStale = computed(() => {
  const b = data.value?.backup
  if (!b || b.schedule === 'off') return false
  return !b.last_at || Date.now() - new Date(b.last_at).getTime() > 8 * 86400_000
})
</script>

<template>
  <div v-if="isLoading" class="st-loading"><div class="skeleton" /><div class="skeleton" /></div>
  <template v-else-if="data">
    <SettingsSection :title="t('adminStatus.title')" :description="t('adminStatus.description')">
      <SettingsStat :icon="Gauge" :label="t('adminStatus.version')" :value="data.version" :tone="data.update.checked && data.update.available ? 'warn' : undefined">
        <span v-if="data.update.checked && data.update.available" class="warn">
          {{ t('adminStatus.updateAvailable', { version: data.update.latest }) }}
          <a v-if="data.update.url" :href="data.update.url" target="_blank" rel="noopener" :aria-label="data.update.latest"><ExternalLink :size="12" /></a>
          <a :href="howTo" target="_blank" rel="noopener" class="st-how">{{ t('updateCheck.howTo') }}</a>
        </span>
        <span v-else-if="data.update.checked && data.update.error">{{ t('adminStatus.updateError') }}</span>
        <span v-else-if="data.update.checked" class="ok">{{ t('adminStatus.upToDate') }}</span>
        <span v-else>{{ t('adminStatus.updateOff') }}</span>
      </SettingsStat>
      <SettingsStat :icon="Users" :label="t('adminStatus.accounts')" :value="data.counts.accounts">
        <span>{{ t('adminStatus.active30', { count: data.counts.accounts_active_30d }) }}</span>
        <span v-if="data.counts.accounts_suspended">{{ t('adminStatus.accountsOf', { count: data.counts.accounts_suspended }) }}</span>
        <span v-if="data.counts.accounts_pending_deletion" class="warn">{{ t('adminStatus.pendingDeletion', { count: data.counts.accounts_pending_deletion }) }}</span>
      </SettingsStat>
      <SettingsStat :icon="Building2" :label="t('adminStatus.workspaces')" :value="data.counts.workspaces" :sub="t('adminStatus.personalSpaces', { count: data.counts.personal_spaces })" />
      <SettingsStat :icon="Activity" :label="t('adminStatus.sessions')" :value="data.counts.sessions" />
      <SettingsStat :icon="Archive" :label="t('adminStatus.backup')" :value="data.backup.last_at ? relativeTime(data.backup.last_at) : '—'" :tone="data.backup.schedule !== 'off' && (!data.backup.last_at || backupStale) ? 'warn' : undefined">
        <span v-if="data.backup.schedule === 'off'">{{ t('adminStatus.backupOff') }}</span>
        <span v-else-if="!data.backup.last_at" class="warn">{{ t('adminStatus.backupNever') }}</span>
        <span v-else-if="backupStale" class="warn">{{ t('adminStatus.backupWarn', { days: 8 }) }}</span>
        <span v-else>{{ formatDateTime(data.backup.last_at) }}</span>
      </SettingsStat>
    </SettingsSection>

    <SettingsSection :title="t('adminStatus.storage')">
      <SettingsStat :icon="Database" :label="t('adminStatus.database')" :value="bytes(data.storage.db_bytes)" />
      <SettingsStat :icon="FolderOpen" :label="t('adminStatus.files')" :value="bytes(data.storage.upload_bytes)" :sub="t('adminStatus.filesCount', { count: data.storage.upload_files })" />
      <SettingsStat v-if="data.storage.disk" :icon="HardDrive" :label="t('adminStatus.diskFree')" :value="bytes(data.storage.disk.available)">
        <span class="st-meter" role="meter" :aria-valuenow="diskUsed" :aria-valuemin="0" :aria-valuemax="data.storage.disk.total" :aria-label="t('adminStatus.diskFree')"><span :style="{ width: pct(diskUsed, data.storage.disk.total) + '%' }" /></span>
        <span>{{ t('adminStatus.diskOf', { used: bytes(diskUsed), total: bytes(data.storage.disk.total) }) }}</span>
      </SettingsStat>
      <h4 class="st-h">{{ t('adminStatus.bySpace') }}</h4>
      <div class="st-bars">
        <div v-for="s in data.storage.spaces" :key="s.id" class="st-bar-row">
          <span class="st-bar-lab truncate" :title="s.name">{{ s.name }}</span>
          <span class="st-bar"><span :style="{ width: pct(s.bytes, maxSpace) + '%' }" /></span>
          <span class="st-bar-val">{{ bytes(s.bytes) }}</span>
        </div>
        <div class="st-bar-row">
          <span class="st-bar-lab truncate muted">{{ t('adminStatus.personalFiles') }}</span>
          <span class="st-bar"><span class="alt" :style="{ width: pct(data.storage.personal_bytes, maxSpace) + '%' }" /></span>
          <span class="st-bar-val">{{ bytes(data.storage.personal_bytes) }}</span>
        </div>
      </div>
    </SettingsSection>

    <SettingsSection :title="t('adminStatus.jobs')" :description="t('adminStatus.jobsHint')">
      <p v-if="!data.jobs.length" class="st-empty">{{ t('adminStatus.noJobs') }}</p>
      <div v-for="j in data.jobs" :key="j.name" class="st-job">
        <component :is="j.last_error && (!j.last_ok || (j.last_error_at ?? '') > j.last_ok) ? CircleAlert : CircleCheck" :size="15" :class="j.last_error && (!j.last_ok || (j.last_error_at ?? '') > j.last_ok) ? 'bad' : 'ok'" />
        <div class="st-job-body">
          <div class="st-job-name">{{ jobName(j.name) }}</div>
          <div class="st-sub">{{ t('adminStatus.lastRun') }} : {{ j.last_run ? relativeTime(j.last_run) : t('adminStatus.noRunYet') }} · {{ t('adminStatus.processed') }} : {{ j.runs }} · {{ t('adminStatus.failed') }} : {{ j.errors }}</div>
          <div v-if="j.last_error" class="st-sub bad">{{ t('adminStatus.lastError') }} ({{ j.last_error_at ? relativeTime(j.last_error_at) : '' }}) : {{ j.last_error }}</div>
        </div>
      </div>
    </SettingsSection>

    <SettingsSection :title="t('adminStatus.metrics')">
      <p class="st-empty">{{ data.metrics_enabled ? t('adminStatus.metricsOn') : t('adminStatus.metricsOff') }}</p>
    </SettingsSection>
  </template>
</template>

<style scoped>
.st-how { color: var(--accent-text); text-decoration: underline; }
.st-loading { display: grid; gap: 20px; }
.st-loading .skeleton { height: 220px; border-radius: var(--r-md); }
.warn { color: var(--orange); }
.ok { color: var(--green); }
.bad { color: var(--red); }
.st-meter { display: inline-block; width: 120px; height: 6px; border-radius: 3px; background: var(--bg-active); overflow: hidden; }
.st-meter span { display: block; height: 100%; background: var(--accent); }
.st-h { margin: 0; padding: 12px 16px 6px; border-top: 1px solid var(--border); font-family: var(--font-display); font-size: var(--fs-lg); font-weight: 600; color: var(--text); }
.st-bars { padding: 0 16px 12px; }
.st-bar-row { display: grid; grid-template-columns: 180px 1fr 84px; align-items: center; gap: 12px; height: 30px; }
.st-bar-lab { font-size: var(--fs-md); color: var(--text); }
.st-bar-lab.muted { color: var(--text-2); }
.st-bar { height: 6px; border-radius: 3px; background: var(--bg-active); overflow: hidden; }
.st-bar span { display: block; height: 100%; border-radius: 3px; background: var(--viz-blue, var(--accent)); }
.st-bar span.alt { background: var(--text-3); }
.st-bar-val { font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text-2); text-align: right; font-variant-numeric: tabular-nums; }
.st-empty { margin: 0; padding: 12px 16px; font-size: var(--fs-md); color: var(--text-2); }
.st-job { display: flex; gap: 10px; padding: 10px 16px; align-items: flex-start; }
.st-job + .st-job { border-top: 1px solid var(--border); }
.st-job > svg { margin-top: 2px; flex: none; }
.st-job-body { min-width: 0; flex: 1; }
.st-job-name { font-size: var(--fs-md); font-weight: 500; }
.st-sub { margin-top: 1px; font-size: var(--fs-sm); color: var(--text-2); overflow-wrap: anywhere; }
.st-sub.bad { color: var(--red); }
@media (max-width: 639px) { .st-bar-row { grid-template-columns: 110px 1fr 70px; } }
</style>
