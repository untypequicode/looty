<script setup lang="ts">
import { Users, Eye, PencilLine, ListChecks, MessageSquare, UserPlus, FileText, Table2, BarChart3, Clock } from 'lucide-vue-next'
import { useQuery } from '@tanstack/vue-query'
import { api } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'

/**
 * Statistiques d'usage (instance ou espace) : chiffres clés, activité dans le temps,
 * heures d'activité, pages les plus consultées, personnes les plus actives.
 */
const props = defineProps<{ endpoint: string; instance?: boolean }>()
const { t, relativeTime, dateLocale } = useI18n()
interface Data {
  days: number
  totals: { members: number; guests?: number; active_guests?: number; active_users: number; views: number; edits: number; task_actions: number; comments: number; sessions: number; new_users: number }
  daily: { day: string; active: number; views: number; actions: number }[]
  heatmap: number[][]
  timezone: string
  top_pages: { id: string; title: string; icon: string | null; workspace_id: string; workspace_name: string; views: number; viewers: number }[]
  top_users: { id: string; name: string; avatar_url: string | null; views: number; actions: number; active_days: number; last_active: string | null; guest?: boolean }[]
  workspaces: { id: string; name: string; members: number; active: number; views: number; actions: number }[]
}
const days = ref<'7' | '30' | '90'>('30')
const { data, isLoading } = useQuery({
  queryKey: computed(() => ['insights', props.endpoint, days.value]),
  queryFn: () => api<Data>(`${props.endpoint}?days=${days.value}`),
  staleTime: 60_000,
})
const metric = ref<'active' | 'views' | 'actions'>('active')
const series = computed(() => (data.value?.daily ?? []).map((d) => ({ day: d.day, value: d[metric.value] })))
const metricLabel = computed(() => t(`insights.metrics.${metric.value}`))
const tiles = computed(() => {
  const s = data.value?.totals
  return [
    { key: 'active', icon: Users, value: s?.active_users, sub: s ? (s.guests ? t('insights.ofMembersGuests', { n: s.members, g: s.guests, a: s.active_guests ?? 0 }) : t('insights.ofMembers', { n: s.members })) : '' },
    { key: 'views', icon: Eye, value: s?.views },
    { key: 'edits', icon: PencilLine, value: s?.edits },
    { key: 'tasks', icon: ListChecks, value: s?.task_actions },
    { key: 'comments', icon: MessageSquare, value: s?.comments },
    { key: 'newUsers', icon: UserPlus, value: s?.new_users },
  ]
})
const weekdays = computed(() => Array.from({ length: 7 }, (_, i) => new Date(2024, 0, 1 + i).toLocaleDateString(dateLocale.value, { weekday: 'short' })))
const maxViews = computed(() => Math.max(1, ...(data.value?.top_pages ?? []).map((p) => p.views)))
const showTable = ref(false)
</script>

<template>
  <div class="ins">
    <div class="ins-bar">
      <UiSegmented v-model="days" size="md" :options="[{ value: '7', label: t('insights.days', { n: 7 }) }, { value: '30', label: t('insights.days', { n: 30 }) }, { value: '90', label: t('insights.days', { n: 90 }) }]" />
    </div>
    <div v-if="isLoading" class="ins-loading" aria-busy="true">
      <div class="skeleton ins-sk" /><div class="skeleton ins-sk tall" />
    </div>
    <template v-else-if="data">
      <section class="card ins-figures">
        <div v-for="tl in tiles" :key="tl.key" class="ins-fig">
          <component :is="tl.icon" :size="15" class="ins-fig-icon" />
          <span class="ins-fig-label">{{ t(`insights.tiles.${tl.key}`) }}<span v-if="tl.sub" class="ins-fig-sub"> · {{ tl.sub }}</span></span>
          <span class="ins-fig-value">{{ tl.value ?? 0 }}</span>
        </div>
      </section>

      <section class="card">
        <header class="card-head">
          <BarChart3 :size="16" class="card-icon" /><h3>{{ t('insights.overTime') }}</h3>
          <div class="card-actions">
            <UiSegmented v-model="metric" :options="[{ value: 'active', label: t('insights.metrics.active') }, { value: 'views', label: t('insights.metrics.views') }, { value: 'actions', label: t('insights.metrics.actions') }]" />
            <UiButton size="xs" variant="ghost" :icon="showTable ? BarChart3 : Table2" :aria-label="showTable ? t('insights.showChart') : t('insights.showTable')" :title="showTable ? t('insights.showChart') : t('insights.showTable')" @click="showTable = !showTable" />
          </div>
        </header>
        <AdminAreaChart v-if="!showTable" :points="series" :label="metricLabel" :locale="dateLocale" />
        <div v-else class="tbl-wrap">
          <table class="tbl">
            <thead><tr><th>{{ t('insights.day') }}</th><th>{{ t('insights.metrics.active') }}</th><th>{{ t('insights.metrics.views') }}</th><th>{{ t('insights.metrics.actions') }}</th></tr></thead>
            <tbody><tr v-for="d in [...data.daily].reverse()" :key="d.day"><td>{{ new Date(`${d.day}T12:00:00`).toLocaleDateString(dateLocale) }}</td><td>{{ d.active }}</td><td>{{ d.views }}</td><td>{{ d.actions }}</td></tr></tbody>
          </table>
        </div>
      </section>

      <section class="card">
        <header class="card-head"><Clock :size="16" class="card-icon" /><h3>{{ t('insights.whenActive') }}</h3><span class="mono small tz">{{ data.timezone }}</span></header>
        <AdminHeatmap :data="data.heatmap" :days="weekdays" :label="t('insights.heatmapLabel')" :unit="t('insights.actionsUnit')" />
      </section>

      <div class="two">
        <section class="card">
          <header class="card-head"><FileText :size="16" class="card-icon" /><h3>{{ t('insights.topPages') }}</h3></header>
          <p v-if="!data.top_pages.length" class="empty">{{ t('insights.noViews') }}</p>
          <div v-for="p in data.top_pages" :key="p.id" class="bar-row">
            <NuxtLink :to="`/w/${p.workspace_id}/doc/${p.id}`" class="bar-label truncate">
              <span class="bar-icon">{{ p.icon || '' }}<FileText v-if="!p.icon" :size="13" /></span>{{ p.title || t('docs.untitled') }}
              <span v-if="instance" class="dim"> · {{ p.workspace_name }}</span>
            </NuxtLink>
            <span class="bar-track"><span class="bar-fill" :style="{ width: `${(p.views / maxViews) * 100}%` }" /></span>
            <span class="bar-val" :title="t('insights.viewers', { n: p.viewers })">{{ p.views }}</span>
          </div>
        </section>
        <section class="card">
          <header class="card-head"><Users :size="16" class="card-icon" /><h3>{{ t('insights.topUsers') }}</h3></header>
          <p v-if="!data.top_users.length" class="empty">{{ t('insights.noActivity') }}</p>
          <table v-else class="tbl">
            <thead><tr><th>{{ t('insights.person') }}</th><th>{{ t('insights.metrics.actions') }}</th><th>{{ t('insights.metrics.views') }}</th><th>{{ t('insights.activeDays') }}</th><th>{{ t('insights.lastActive') }}</th></tr></thead>
            <tbody>
              <tr v-for="u in data.top_users" :key="u.id">
                <td><span class="who"><UiAvatar :name="u.name" :src="u.avatar_url" :size="20" /><span class="truncate">{{ u.name }}</span><span v-if="u.guest" class="guest">{{ t('pagePerms.guest') }}</span></span></td>
                <td class="num">{{ u.actions }}</td><td class="num">{{ u.views }}</td><td class="num">{{ u.active_days }}</td>
                <td class="num dim">{{ relativeTime(u.last_active) }}</td>
              </tr>
            </tbody>
          </table>
        </section>
      </div>

      <section v-if="instance && data.workspaces.length" class="card">
        <header class="card-head"><Table2 :size="16" class="card-icon" /><h3>{{ t('insights.workspaces') }}</h3></header>
        <table class="tbl">
          <thead><tr><th>{{ t('insights.workspace') }}</th><th>{{ t('insights.members') }}</th><th>{{ t('insights.metrics.active') }}</th><th>{{ t('insights.metrics.views') }}</th><th>{{ t('insights.metrics.actions') }}</th></tr></thead>
          <tbody><tr v-for="w in data.workspaces" :key="w.id"><td>{{ w.name }}</td><td class="num">{{ w.members }}</td><td class="num">{{ w.active }}</td><td class="num">{{ w.views }}</td><td class="num">{{ w.actions }}</td></tr></tbody>
        </table>
      </section>
    </template>
  </div>
</template>

<style scoped>
.guest { flex: none; padding: 0 6px; border-radius: var(--r-full); background: var(--bg-hover); color: var(--text-2); font-size: var(--fs-xs); }
.ins { display: flex; flex-direction: column; gap: 14px; }
.ins-bar { display: flex; justify-content: flex-end; }
.ins-loading { display: flex; flex-direction: column; gap: 14px; }
.ins-sk { height: 120px; border-radius: var(--r-md); }
.ins-sk.tall { height: 260px; }
.card { padding: 0 0 16px; border-radius: var(--r-md); background: var(--bg-card); border: 1px solid var(--border); box-shadow: var(--shadow-card); min-width: 0; overflow: hidden; }
.card > :deep(.ac), .card > :deep(.hm) { margin: 0 16px; }
.card:has(> .tbl), .card:has(> .tbl-wrap), .card:has(> .bar-row), .card:has(> .empty), .ins-figures { padding-bottom: 0; }
.card-head { display: flex; align-items: center; gap: 8px; padding: 14px 16px 10px; flex-wrap: wrap; }
.card-icon { color: var(--text-2); flex: none; }
.card-head h3 { margin: 0; font-family: var(--font-display); font-size: 16px; font-weight: 600; color: var(--text); }
.card-head h3 ~ * { margin-left: auto; }
.card-head h3 ~ .card-icon { margin-left: 0; }
.card-actions { display: flex; align-items: center; gap: 6px; }
.tz { color: var(--text-2); }
.mono { font-family: var(--font-mono); }
.num { font-family: var(--font-mono); font-variant-numeric: tabular-nums; }
.dim { color: var(--text-2); }
.ins-figures { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); }
.ins-fig { display: flex; align-items: center; gap: 10px; padding: 10px 16px; border-top: 1px solid var(--border); font-size: var(--fs-md); min-width: 0; }
.ins-fig-icon { color: var(--text-2); flex: none; }
.ins-fig-label { flex: 1; min-width: 0; color: var(--text); }
.ins-fig-sub { color: var(--text-2); font-size: var(--fs-sm); }
.ins-fig-value { font-family: var(--font-mono); font-variant-numeric: tabular-nums; font-weight: 600; color: var(--text); }
.two { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
.bar-row { display: grid; grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr) 44px; align-items: center; gap: 10px; padding: 10px 16px; border-top: 1px solid var(--border); }
.bar-label { font-size: var(--fs-md); color: var(--text); display: flex; align-items: center; gap: 6px; min-width: 0; }
.bar-label:hover { color: var(--accent-text); }
.bar-label:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; border-radius: var(--r-xs); }
.bar-icon { color: var(--text-2); display: inline-grid; place-items: center; width: 16px; }
.bar-track { height: 8px; }
.bar-fill { display: block; height: 100%; border-radius: 0 var(--r-xs) var(--r-xs) 0; background: var(--viz-blue); min-width: 2px; }
.bar-val { text-align: right; font-family: var(--font-mono); font-variant-numeric: tabular-nums; font-size: var(--fs-sm); color: var(--text-2); }
.tbl-wrap { max-height: 280px; overflow-y: auto; }
.tbl { width: 100%; border-collapse: collapse; font-size: var(--fs-md); }
.tbl th { text-align: left; font-weight: 500; font-size: var(--fs-sm); color: var(--text-2); padding: 8px 16px; border-top: 1px solid var(--border); }
.tbl td { padding: 10px 16px; border-top: 1px solid var(--border); color: var(--text); }
.tbl th:not(:first-child), .tbl td.num { text-align: right; }
.tbl td.num.dim { white-space: nowrap; }
.tbl tbody tr:hover td { background: var(--bg-hover); }
.who { display: flex; align-items: center; gap: 8px; min-width: 0; }
.empty { margin: 0; padding: 14px 16px; border-top: 1px solid var(--border); font-size: var(--fs-md); color: var(--text-2); }
.small { font-size: var(--fs-xs); }
@media (max-width: 900px) { .two { grid-template-columns: 1fr; } }
</style>
