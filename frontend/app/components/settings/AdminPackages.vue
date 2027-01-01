<script setup lang="ts">
import { Trash2 } from 'lucide-vue-next'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { api } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'
import { toast } from '~/composables/useToast'
import { confirmDialog } from '~/composables/useConfirm'

/** Paquets LaTeX (ADR 0025) ou Typst (ADR 0036) de l'instance : ajoutés depuis les projets, retirés ici. */
const props = defineProps<{ kind: 'latex' | 'typst' }>()
interface Package { name: string; version?: string; installed_at: string; installed_by_name: string | null; project_name: string | null; last_used_at: string; unused: boolean; size: number }
const { t, formatDate, dateLocale } = useI18n()
const qc = useQueryClient()
const queryKey = ['admin', `${props.kind}-packages`]
const { data } = useQuery({ queryKey, queryFn: () => api<{ packages: Package[]; unused_days: number }>(`/api/admin/${props.kind}-packages`) })
const total = computed(() => (data.value?.packages ?? []).reduce((n, p) => n + p.size, 0))
const unused = computed(() => data.value?.packages.filter((p) => p.unused) ?? [])
const packages = computed(() => [...unused.value, ...(data.value?.packages.filter((p) => !p.unused) ?? [])])
const label = (p: Package) => (p.version ? `${p.name}:${p.version}` : p.name)
const size = (n: number) => {
  const mega = n >= 1e6
  return new Intl.NumberFormat(dateLocale.value, { style: 'unit', unit: mega ? 'megabyte' : 'kilobyte', maximumFractionDigits: mega ? 1 : 0 }).format(mega ? n / 1e6 : Math.ceil(n / 1e3))
}
const origin = (p: Package) => [p.project_name, p.installed_by_name, formatDate(p.installed_at)].filter(Boolean).join(' · ')

const busy = ref<string | null>(null)
async function run(name: string, path: string) {
  busy.value = name
  try { return await api<{ removed: number } | undefined>(path, { method: 'DELETE' }) } finally {
    busy.value = null
    qc.invalidateQueries({ queryKey })
  }
}
async function remove(p: Package) {
  const name = label(p)
  if (!(await confirmDialog({ title: t('settings.instance.latexRemoveTitle', { name }), message: t('settings.instance.latexRemoveMessage'), confirmLabel: t('settings.instance.latexRemove'), danger: true }))) return
  await run(name, `/api/admin/${props.kind}-packages/${[p.name, p.version].filter((x): x is string => !!x).map(encodeURIComponent).join('/')}`)
}
async function clean() {
  const names = unused.value.map(label).join(', ')
  if (!(await confirmDialog({ title: t('settings.instance.unusedTitle', { count: unused.value.length }), message: t('settings.instance.unusedMessage', { names, days: data.value!.unused_days }), confirmLabel: t('settings.instance.latexRemove'), danger: true }))) return
  const r = await run('*', `/api/admin/unused-packages/${props.kind}`)
  toast.success(t('settings.instance.unusedDone', { count: r?.removed ?? 0 }))
}
</script>

<template>
  <SettingsRow :label="t('settings.instance.latexPackages')" :hint="data?.packages.length ? t('settings.instance.packagesHint', { count: data.packages.length, size: size(total), days: data.unused_days }) : t('settings.instance.latexNone')" :stacked="!!data?.packages.length">
    <div v-if="data?.packages.length" class="packages">
      <ul class="list" :data-testid="`${kind}-packages`">
        <li v-for="p in packages" :key="label(p)">
          <div class="text">
            <code>{{ label(p) }}</code>
            <span class="meta">{{ t(p.unused ? 'settings.instance.packageUnused' : 'settings.instance.packageUsed', { date: formatDate(p.last_used_at) }) }} · {{ size(p.size) }}</span>
            <span class="meta origin">{{ t('settings.instance.packageAdded', { origin: origin(p) }) }}</span>
          </div>
          <UiButton size="xs" variant="ghost" :icon="Trash2" :aria-label="`${t('settings.instance.latexRemove')} ${label(p)}`" :loading="busy === label(p)" :disabled="!!busy" @click="remove(p)" />
        </li>
      </ul>
      <UiButton size="sm" :icon="Trash2" :loading="busy === '*'" :disabled="!unused.length || !!busy" :data-testid="`${kind}-packages-clean`" @click="clean">{{ unused.length ? t('settings.instance.unusedRemove', { count: unused.length }) : t('settings.instance.unusedNone') }}</UiButton>
    </div>
  </SettingsRow>
</template>

<style scoped>
.packages { display: flex; flex-direction: column; align-items: flex-start; gap: 12px; width: 100%; min-width: 0; }
.list { margin: 0; padding: 0; list-style: none; width: 100%; max-height: 360px; overflow-y: auto; }
.list li { display: flex; align-items: center; gap: 8px; padding: 6px 0; }
.list li + li { border-top: 1px solid var(--border); }
.text { flex: 1; min-width: 0; display: flex; flex-wrap: wrap; align-items: baseline; gap: 2px 12px; }
.text code { font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text); overflow-wrap: anywhere; }
.meta { font-size: var(--fs-xs); color: var(--text-2); }
.origin { flex-basis: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
