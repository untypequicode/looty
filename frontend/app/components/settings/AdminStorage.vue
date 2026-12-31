<script setup lang="ts">
import { HardDrive, Database, FolderOpen, Trash2, ExternalLink, FileWarning, Download, FileSymlink } from 'lucide-vue-next'
import { useQuery } from '@tanstack/vue-query'
import { api } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'
import { confirmDialog, promptDialog } from '~/composables/useConfirm'
import { toast } from '~/composables/useToast'

interface Usage { kind: string; label: string; workspace_id?: string | null; target_id?: string | null; board_id?: string | null; in_trash: boolean }
interface FileRow { name: string; size: number; modified?: string | null; file_type: string; usages: Usage[] }
interface Bucket { key: string; bytes: number; count: number }
interface Storage {
  upload_bytes: number; file_count: number; attachments_recorded_bytes: number; unattributed_files?: number; db_bytes: number
  disk?: { total: number; available: number } | null
  by_usage: Bucket[]; by_type: Bucket[]; largest: FileRow[]; orphans: FileRow[]; orphan_count: number; orphan_bytes: number
}

const { t, formatDate } = useI18n()
const { data, isLoading, refetch } = useQuery({ queryKey: ['admin', 'storage'], queryFn: () => api<Storage>('/api/admin/storage') })
const view = ref<'largest' | 'orphans' | 'unattributed'>('largest')
const { data: lost, refetch: refetchLost } = useQuery({ queryKey: ['admin', 'storage', 'unattributed'], queryFn: () => api<{ count: number; bytes: number; files: FileRow[] }>('/api/admin/storage/unattributed') })
const rows = computed(() => (view.value === 'largest' ? data.value?.largest : view.value === 'orphans' ? data.value?.orphans : lost.value?.files) ?? [])

function bytes(n: number) {
  if (!n) return '0 B'
  const u = ['B', 'KB', 'MB', 'GB', 'TB']
  const i = Math.min(u.length - 1, Math.floor(Math.log(n) / Math.log(1024)))
  return `${(n / 1024 ** i).toFixed(i ? 1 : 0)} ${u[i]}`
}
const diskUsed = computed(() => (data.value?.disk ? data.value.disk.total - data.value.disk.available : 0))
const pct = (part: number, whole: number) => (whole ? Math.max(0.5, (part / whole) * 100) : 0)
const maxOf = (b?: Bucket[]) => Math.max(1, ...(b ?? []).map((x) => x.bytes))

function usageLink(u: Usage): string | null {
  if (!u.workspace_id || !u.target_id) return null
  if (u.in_trash) return `/w/${u.workspace_id}/trash`
  if (u.kind === 'page') return `/w/${u.workspace_id}/doc/${u.target_id}`
  return u.board_id ? `/w/${u.workspace_id}/board/${u.board_id}?task=${u.target_id}` : null
}

async function removeFile(f: FileRow) {
  if (!(await confirmDialog({ title: t('storage.deleteTitle', { name: f.name }), message: t('storage.deleteMessage'), danger: true, confirmLabel: t('common.delete') }))) return
  await api(`/api/admin/storage/files/${encodeURIComponent(f.name)}`, { method: 'DELETE' })
  refetch()
  refetchLost()
}
async function assignFile(f: FileRow) {
  const v = await promptDialog({ title: t('storage.assignTitle', { name: f.name }), message: t('storage.assignMessage'), placeholder: t('storage.assignPlaceholder'), maxlength: 300, confirmLabel: t('storage.assign') })
  // Un lien de page contient l'espace puis la page : la page est le dernier identifiant.
  const id = v?.match(/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/gi)?.at(-1)
  if (!v) return
  if (!id) { toast.error(t('storage.assignInvalid')); return }
  try {
    await api(`/api/admin/storage/files/${encodeURIComponent(f.name)}/assign`, { method: 'POST', body: { page_id: id } })
  } catch {
    toast.error(t('storage.assignInvalid'))
    return
  }
  toast.success(t('storage.assigned'))
  refetch()
  refetchLost()
}
async function cleanOrphans() {
  if (!data.value || !(await confirmDialog({ title: t('storage.cleanTitle', { count: data.value.orphan_count }), message: t('storage.cleanMessage', { size: bytes(data.value.orphan_bytes) }), danger: true, confirmLabel: t('storage.clean') }))) return
  const r = await api<{ count: number; bytes: number }>('/api/admin/storage/orphans', { method: 'DELETE' })
  toast.success(t('storage.cleaned', { count: r.count, size: bytes(r.bytes) }))
  refetch()
}
</script>

<template>
  <div v-if="isLoading" class="sg-loading"><div class="skeleton" /><div class="skeleton" /></div>
  <template v-else-if="data">
    <SettingsSection :title="t('storage.title')" :description="t('storage.description')">
      <SettingsStat :icon="FolderOpen" :label="t('storage.uploads')" :value="bytes(data.upload_bytes)" :sub="t('storage.files', { count: data.file_count })" />
      <SettingsStat v-if="data.disk" :icon="HardDrive" :label="t('storage.free')" :value="bytes(data.disk.available)">
        <span class="sg-meter" role="meter" :aria-valuenow="diskUsed" :aria-valuemin="0" :aria-valuemax="data.disk.total" :aria-label="t('storage.free')" :title="t('storage.diskTip', { used: bytes(diskUsed), total: bytes(data.disk.total), uploads: bytes(data.upload_bytes) })">
          <span class="sg-meter-other" :style="{ width: pct(diskUsed - data.upload_bytes, data.disk.total) + '%' }" />
          <span class="sg-meter-up" :style="{ width: pct(data.upload_bytes, data.disk.total) + '%' }" />
        </span>
        <span>{{ t('storage.diskOf', { used: bytes(diskUsed), total: bytes(data.disk.total) }) }}</span>
      </SettingsStat>
      <SettingsStat :icon="Database" :label="t('storage.database')" :value="bytes(data.db_bytes)" />
      <SettingsStat :icon="FileWarning" :label="t('storage.orphans')" :value="bytes(data.orphan_bytes)">
        <span>{{ t('storage.files', { count: data.orphan_count }) }}</span>
        <button v-if="data.orphan_count" class="sg-link" @click="cleanOrphans">{{ t('storage.clean') }}</button>
      </SettingsStat>
      <SettingsStat v-if="data.unattributed_files" :icon="FileSymlink" :label="t('storage.unattributed')" :value="data.unattributed_files" data-test="unattributed-tile">
        <button class="sg-link" @click="view = 'unattributed'">{{ t('storage.unattributedReview') }}</button>
      </SettingsStat>
      <p class="sg-note">{{ t('storage.recorded', { recorded: bytes(data.attachments_recorded_bytes), real: bytes(data.upload_bytes) }) }}</p>
    </SettingsSection>

    <SettingsSection :title="t('storage.breakdown')">
      <div class="sg-cols">
        <div>
          <h4 class="sg-h">{{ t('storage.byUsage') }}</h4>
          <div v-for="b in data.by_usage" :key="b.key" class="sg-bar-row" :title="`${t(`storage.usage.${b.key}`)} · ${bytes(b.bytes)} · ${t('storage.files', { count: b.count })}`">
            <span class="sg-bar-lab">{{ t(`storage.usage.${b.key}`) }}</span>
            <span class="sg-bar"><span :style="{ width: pct(b.bytes, maxOf(data.by_usage)) + '%' }" /></span>
            <span class="sg-bar-val tabular">{{ bytes(b.bytes) }}</span>
          </div>
        </div>
        <div>
          <h4 class="sg-h">{{ t('storage.byType') }}</h4>
          <div v-for="b in data.by_type" :key="b.key" class="sg-bar-row" :title="`${t(`storage.type.${b.key}`)} · ${bytes(b.bytes)} · ${t('storage.files', { count: b.count })}`">
            <span class="sg-bar-lab">{{ t(`storage.type.${b.key}`) }}</span>
            <span class="sg-bar"><span :style="{ width: pct(b.bytes, maxOf(data.by_type)) + '%' }" /></span>
            <span class="sg-bar-val tabular">{{ bytes(b.bytes) }}</span>
          </div>
        </div>
      </div>
    </SettingsSection>

    <SettingsSection anchor="storage-files" :title="t('storage.filesTitle')">
      <template #actions>
        <UiSegmented v-model="view" :options="[{ value: 'largest', label: t('storage.largest') }, { value: 'orphans', label: `${t('storage.orphans')} · ${data.orphan_count}` }, { value: 'unattributed', label: `${t('storage.unattributed')} · ${data.unattributed_files ?? 0}` }]" />
      </template>
      <p v-if="view === 'unattributed'" class="sg-note">{{ t('storage.unattributedHint') }}</p>
      <div class="sg-table">
        <div v-for="f in rows" :key="f.name" class="sg-row">
          <div class="sg-file">
            <a :href="`/uploads/${f.name}`" target="_blank" rel="noopener" class="sg-name truncate">{{ f.name }} <ExternalLink :size="11" /></a>
            <div class="sg-uses">
              <template v-if="f.usages.length">
                <component :is="usageLink(u) ? 'NuxtLink' : 'span'" v-for="(u, i) in f.usages.slice(0, 3)" :key="i" :to="usageLink(u) ?? undefined" class="sg-use" :class="{ trash: u.in_trash }">
                  {{ t(`storage.usage.${u.in_trash ? 'trash' : u.kind}`) }} · {{ u.label || t('docs.untitled') }}
                </component>
                <span v-if="f.usages.length > 3" class="sg-more">+{{ f.usages.length - 3 }}</span>
              </template>
              <span v-else class="sg-use orphan">{{ t('storage.unused') }}</span>
            </div>
          </div>
          <span class="sg-type">{{ t(`storage.type.${f.file_type}`) }}</span>
          <span class="sg-date tabular">{{ f.modified ? formatDate(f.modified) : '' }}</span>
          <span class="sg-size tabular">{{ bytes(f.size) }}</span>
          <template v-if="view === 'unattributed'">
            <a :href="`/uploads/${f.name}`" download class="sg-act" :title="t('storage.download')" :aria-label="t('storage.download')"><Download :size="14" /></a>
            <UiButton size="xs" variant="ghost" :icon="FileSymlink" :aria-label="t('storage.assign')" :title="t('storage.assign')" @click="assignFile(f)" />
          </template>
          <UiButton v-if="!f.usages.length" size="xs" variant="ghost" :icon="Trash2" :aria-label="t('common.delete')" @click="removeFile(f)" />
          <span v-else class="sg-spacer" />
        </div>
        <p v-if="!rows.length" class="sg-note">{{ t('storage.none') }}</p>
      </div>
    </SettingsSection>
  </template>
</template>

<style scoped>
.sg-loading { display: grid; gap: 20px; }
.sg-loading .skeleton { height: 220px; border-radius: var(--r-md); }
.sg-link { color: var(--accent-text); font-size: var(--fs-sm); font-weight: 500; }
.sg-link:hover { text-decoration: underline; text-underline-offset: 2px; }
.sg-meter { display: inline-flex; gap: 2px; width: 140px; height: 6px; border-radius: 3px; background: var(--bg-active); overflow: hidden; }
.sg-meter-other { background: var(--text-3); border-radius: 3px; }
.sg-meter-up { background: var(--accent); border-radius: 3px; }
.sg-note { margin: 0; padding: 10px 16px 12px; border-top: 1px solid var(--border); color: var(--text-2); font-size: var(--fs-sm); }
.sg-cols { display: grid; grid-template-columns: 1fr 1fr; gap: 28px; padding: 12px 16px 14px; }
.sg-h { margin: 0 0 6px; font-family: var(--font-display); font-size: var(--fs-lg); font-weight: 600; color: var(--text); }
.sg-bar-row { display: grid; grid-template-columns: 110px 1fr 74px; align-items: center; gap: 10px; height: 28px; }
.sg-bar-lab { font-size: var(--fs-md); color: var(--text); }
.sg-bar { height: 6px; border-radius: 3px; background: var(--bg-active); overflow: hidden; }
.sg-bar span { display: block; height: 100%; border-radius: 3px; background: var(--viz-blue, var(--accent)); }
.sg-bar-val { font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text-2); text-align: right; }
.sg-table { display: flex; flex-direction: column; }
.sg-row { display: flex; align-items: center; gap: 12px; padding: 10px 16px; transition: background var(--dur-fast) var(--ease); }
.sg-row:hover { background: var(--bg-hover); }
.sg-file { flex: 1; min-width: 0; }
.sg-name { display: inline-flex; align-items: center; gap: 4px; max-width: 100%; font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text); }
.sg-name:hover { color: var(--accent-text); }
.sg-uses { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 4px; }
.sg-use { font-size: 11px; padding: 1px 7px; border-radius: var(--r-full); border: 1px solid var(--border); color: var(--text-2); max-width: 260px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
a.sg-use:hover { color: var(--text); border-color: var(--border-strong); }
.sg-use.trash { color: var(--orange); }
.sg-use.orphan { color: var(--text-2); border-style: dashed; }
.sg-more { font-size: 11px; color: var(--text-2); }
.sg-type, .sg-date { font-size: var(--fs-sm); color: var(--text-2); flex: none; }
.sg-type { width: 70px; }
.sg-date { width: 90px; font-family: var(--font-mono); }
.sg-size { font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text); width: 72px; text-align: right; flex: none; }
.sg-spacer { width: 22px; flex: none; }
.sg-act { display: inline-flex; align-items: center; justify-content: center; width: 22px; height: 22px; border-radius: var(--r-xs); color: var(--text-2); flex: none; }
.sg-act:hover { color: var(--text); background: var(--bg-active); }
.sg-row + .sg-row, .sg-note + .sg-table { border-top: 1px solid var(--border); }
.sg-note:first-child, .sg-table .sg-note { border-top: 0; }
.sg-table .sg-note { padding: 14px 16px; }
.sg-row + .sg-note { border-top: 1px solid var(--border); }
@media (max-width: 720px) { .sg-cols { grid-template-columns: 1fr; } .sg-type, .sg-date { display: none; } }
</style>
